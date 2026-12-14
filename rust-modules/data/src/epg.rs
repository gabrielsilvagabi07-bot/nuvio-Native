//! Bounded XMLTV parsing and UTC programme windows. Network and cache I/O live in the caller.

use std::collections::BTreeMap;
use std::fmt;

use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;

const DOCUMENT_BYTES: usize = 32 * 1024 * 1024;
const PROGRAMME_LIMIT: usize = 250_000;
const CHANNEL_LIMIT: usize = 25_000;
const FIELD_BYTES: usize = 16 * 1024;
const XML_DEPTH: usize = 64;

/// An airing's times are seconds since the Unix epoch in UTC.
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub struct EpgProgramme {
    pub channel_id: String,
    pub title: String,
    pub description: Option<String>,
    pub start: i64,
    pub end: i64,
    pub category: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum XmltvError {
    Malformed,
    TooLarge,
}

impl fmt::Display for XmltvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Malformed => "Invalid XMLTV guide",
            Self::TooLarge => "XMLTV guide exceeds the import limit",
        })
    }
}

impl std::error::Error for XmltvError {}

#[derive(Debug, Default)]
struct Timeline {
    programmes: Vec<EpgProgramme>,
    furthest_end: Vec<i64>,
}

#[derive(Debug, Default)]
pub struct Guide {
    timelines: BTreeMap<String, Timeline>,
    ids_by_name: BTreeMap<String, Option<String>>,
    count: usize,
}

impl Guide {
    pub fn programme_count(&self) -> usize {
        self.count
    }

    /// Resolve an explicit TVG id first. A name can be used only when uniquely mapped.
    pub fn channel_id(&self, tvg_id: Option<&str>, tvg_name: Option<&str>) -> Option<&str> {
        if let Some((known, _)) = tvg_id
            .map(str::trim)
            .and_then(|id| self.timelines.get_key_value(id))
        {
            return Some(known);
        }
        self.ids_by_name
            .get(&tvg_name?.trim().to_lowercase())?
            .as_deref()
    }

    /// Overlap with the half-open requested window. This also includes programmes in progress
    /// when the window opens, even when a feed contains overlapping programmes on one channel.
    pub fn window(
        &self,
        channel_id: &str,
        start: i64,
        end: i64,
    ) -> impl Iterator<Item = &EpgProgramme> {
        self.timelines
            .get(channel_id)
            .filter(move |_| start < end)
            .into_iter()
            .flat_map(move |timeline| {
                let first = timeline.furthest_end.partition_point(|&stop| stop <= start);
                let last = timeline.programmes.partition_point(|row| row.start < end);
                timeline.programmes[first.min(last)..last]
                    .iter()
                    .filter(move |row| row.end > start)
            })
    }

    fn finish(&mut self) {
        for timeline in self.timelines.values_mut() {
            timeline
                .programmes
                .sort_by(|a, b| (a.start, a.end, &a.title).cmp(&(b.start, b.end, &b.title)));
            timeline
                .programmes
                .dedup_by(|a, b| (a.start, a.end, &a.title) == (b.start, b.end, &b.title));
            self.count += timeline.programmes.len();
            let mut furthest = i64::MIN;
            timeline
                .furthest_end
                .extend(timeline.programmes.iter().map(|row| {
                    furthest = furthest.max(row.end);
                    furthest
                }));
        }
    }
}

enum Record {
    Channel(String),
    Programme(EpgProgramme),
}

fn attribute(tag: &BytesStart<'_>, name: &[u8]) -> Result<Option<String>, XmltvError> {
    tag.try_get_attribute(name)
        .map_err(|_| XmltvError::Malformed)?
        .map(|value| {
            let decoded = value.unescape_value().map_err(|_| XmltvError::Malformed)?;
            if decoded.len() > FIELD_BYTES {
                return Err(XmltvError::TooLarge);
            }
            Ok(decoded.into_owned())
        })
        .transpose()
}

fn record(tag: &BytesStart<'_>) -> Result<Option<Record>, XmltvError> {
    Ok(match tag.name().as_ref() {
        b"channel" => attribute(tag, b"id")?
            .filter(|id| !id.is_empty())
            .map(Record::Channel),
        b"programme" => {
            let channel = attribute(tag, b"channel")?;
            let start = attribute(tag, b"start")?.as_deref().and_then(timestamp);
            let end = attribute(tag, b"stop")?.as_deref().and_then(timestamp);
            match (channel, start, end) {
                (Some(channel_id), Some(start), Some(end))
                    if !channel_id.is_empty() && end > start =>
                {
                    Some(Record::Programme(EpgProgramme {
                        channel_id,
                        title: String::new(),
                        description: None,
                        start,
                        end,
                        category: None,
                    }))
                }
                _ => None,
            }
        }
        _ => None,
    })
}

#[derive(Clone, Copy)]
enum Field {
    Name,
    Title,
    Description,
    Category,
}

impl Field {
    fn of(tag: &[u8], record: Option<&Record>) -> Option<Self> {
        match (tag, record?) {
            (b"display-name", Record::Channel(_)) => Some(Self::Name),
            (b"title", Record::Programme(row)) if row.title.is_empty() => Some(Self::Title),
            (b"desc", Record::Programme(row)) if row.description.is_none() => {
                Some(Self::Description)
            }
            (b"category", Record::Programme(row)) if row.category.is_none() => Some(Self::Category),
            _ => None,
        }
    }

    fn finish(self, text: &str, current: Option<&mut Record>, guide: &mut Guide) {
        if text.is_empty() {
            return;
        }
        match (self, current) {
            (Self::Name, Some(Record::Channel(id))) => {
                guide
                    .ids_by_name
                    .entry(text.to_lowercase())
                    .and_modify(|known| {
                        if known.as_ref() != Some(id) {
                            *known = None;
                        }
                    })
                    .or_insert_with(|| Some(id.clone()));
            }
            (Self::Title, Some(Record::Programme(row))) => row.title = text.into(),
            (Self::Description, Some(Record::Programme(row))) => {
                row.description = Some(text.into())
            }
            (Self::Category, Some(Record::Programme(row))) => row.category = Some(text.into()),
            _ => {}
        }
    }
}

fn append(text: &mut String, content: &str) -> Result<(), XmltvError> {
    if text.len() + content.len() > FIELD_BYTES {
        return Err(XmltvError::TooLarge);
    }
    text.push_str(content);
    Ok(())
}

/// Parse a UTF-8 XMLTV feed. An incomplete or invalid programme is skipped. Malformed XML and
/// documents above the import bounds return an error, so a caller can retain its last valid guide.
///
/// Absent timezone follows the XMLTV UTC convention. A supplied offset must be numeric or UTC.
pub fn parse_xmltv(xml: &str) -> Result<Guide, XmltvError> {
    if xml.len() > DOCUMENT_BYTES {
        return Err(XmltvError::TooLarge);
    }
    let mut reader = Reader::from_str(xml);
    reader.config_mut().expand_empty_elements = true;
    reader.config_mut().check_comments = true;
    let mut guide = Guide::default();
    let mut depth = 0;
    let mut root_seen = false;
    let mut programme_count = 0;
    let mut channel_count = 0;
    let mut current = None;
    let mut field = None;
    let mut text = String::new();
    loop {
        match reader.read_event().map_err(|_| XmltvError::Malformed)? {
            Event::Start(tag) => {
                depth += 1;
                if depth > XML_DEPTH {
                    return Err(XmltvError::TooLarge);
                }
                match depth {
                    1 if !root_seen && tag.name().as_ref() == b"tv" => root_seen = true,
                    1 => return Err(XmltvError::Malformed),
                    2 => {
                        match tag.name().as_ref() {
                            b"programme" => programme_count += 1,
                            b"channel" => channel_count += 1,
                            _ => {}
                        }
                        if programme_count > PROGRAMME_LIMIT || channel_count > CHANNEL_LIMIT {
                            return Err(XmltvError::TooLarge);
                        }
                        current = record(&tag)?;
                    }
                    3 => {
                        field = Field::of(tag.name().as_ref(), current.as_ref());
                        text.clear();
                    }
                    _ => {}
                }
            }
            Event::End(_) => {
                if depth == 3 {
                    if let Some(field) = field.take() {
                        field.finish(text.trim(), current.as_mut(), &mut guide);
                    }
                } else if depth == 2 {
                    match current.take() {
                        Some(Record::Channel(id)) => {
                            guide.timelines.entry(id).or_default();
                        }
                        Some(Record::Programme(row)) if !row.title.is_empty() => {
                            guide
                                .timelines
                                .entry(row.channel_id.clone())
                                .or_default()
                                .programmes
                                .push(row);
                        }
                        _ => {}
                    }
                }
                depth = depth.checked_sub(1).ok_or(XmltvError::Malformed)?;
            }
            Event::Text(chunk) => {
                let chunk = chunk.xml_content().map_err(|_| XmltvError::Malformed)?;
                if depth == 0 && !chunk.trim().is_empty() {
                    return Err(XmltvError::Malformed);
                }
                if field.is_some() {
                    append(&mut text, &chunk)?;
                }
            }
            Event::CData(chunk) if field.is_some() => {
                append(
                    &mut text,
                    &chunk.xml_content().map_err(|_| XmltvError::Malformed)?,
                )?;
            }
            Event::GeneralRef(entity) if depth != 0 => {
                let entity = entity.decode().map_err(|_| XmltvError::Malformed)?;
                // Resolve only the predefined and numeric entities. External DTDs are never read.
                let reference = format!("&{entity};");
                let decoded =
                    quick_xml::escape::unescape(&reference).map_err(|_| XmltvError::Malformed)?;
                if field.is_some() {
                    append(&mut text, &decoded)?;
                }
            }
            Event::Eof if depth == 0 && root_seen => break,
            Event::Eof | Event::Empty(_) | Event::GeneralRef(_) => {
                return Err(XmltvError::Malformed)
            }
            Event::Decl(_)
            | Event::DocType(_)
            | Event::PI(_)
            | Event::Comment(_)
            | Event::CData(_) => {}
        }
    }
    guide.finish();
    Ok(guide)
}

fn digits(bytes: &[u8]) -> Option<i64> {
    bytes.iter().try_fold(0, |n, b| {
        b.is_ascii_digit().then(|| n * 10 + i64::from(*b - b'0'))
    })
}

fn offset(zone: &str) -> Option<i64> {
    if zone.eq_ignore_ascii_case("utc") || zone.eq_ignore_ascii_case("z") {
        return Some(0);
    }
    let [sign @ (b'+' | b'-'), h1, h2, m1, m2] = *zone.as_bytes() else {
        return None;
    };
    let hours = digits(&[h1, h2])?;
    let minutes = digits(&[m1, m2])?;
    if hours > 23 || minutes > 59 {
        return None;
    }
    Some((hours * 3600 + minutes * 60) * if sign == b'+' { 1 } else { -1 })
}

fn timestamp(value: &str) -> Option<i64> {
    let mut pieces = value.split_ascii_whitespace();
    let date = pieces.next()?.as_bytes();
    let zone = match pieces.next() {
        Some(zone) => offset(zone)?,
        None => 0,
    };
    if !matches!(date.len(), 12 | 14) || pieces.next().is_some() {
        return None;
    }
    let year = digits(&date[..4])?;
    let month = digits(&date[4..6])?;
    let day = digits(&date[6..8])?;
    let hour = digits(&date[8..10])?;
    let minute = digits(&date[10..12])?;
    let second = digits(&date[12..])?;
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let month_days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => 28 + i64::from(leap),
        _ => return None,
    };
    if year == 0 || !(1..=month_days).contains(&day) || hour > 23 || minute > 59 || second > 59 {
        return None;
    }

    // Howard Hinnant's days_from_civil. Shift January and February to the end of the civil year.
    let year = year - i64::from(month <= 2);
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let month = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * month + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days = era * 146_097 + day_of_era - 719_468;
    Some(days * 86_400 + hour * 3600 + minute * 60 + second - zone)
}

#[cfg(test)]
mod tests;
