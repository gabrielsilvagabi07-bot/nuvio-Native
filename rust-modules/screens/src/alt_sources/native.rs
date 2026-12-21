use plx_plex::plex::nuvio::StreamChoice as Source;
use plx_ui::table::{ReleaseCard, Row};
fn brazil(c: &Source) -> bool {
    c.languages.iter().any(|l| {
        matches!(
            l.to_ascii_lowercase().as_str(),
            "pt-br" | "pt_br" | "ptbr" | "pob"
        )
    }) || [
        c.name.as_deref(),
        c.filename.as_deref(),
        c.description.as_deref(),
        Some(&c.label),
    ]
    .into_iter()
    .flatten()
    .any(|s| {
        let t = s.to_ascii_lowercase();
        (t.contains("pt-br") || t.contains("ptbr") || t.contains("dublado brasil"))
            && !t.contains("legendado")
            && !t.contains("subtitles")
    })
}
pub(super) fn releases(mut list: Vec<&Source>, native: bool) -> Vec<Vec<&Source>> {
    if !native {
        return list.into_iter().map(|c| vec![c]).collect();
    }
    list.sort_by_cached_key(|c| {
        let h = c.height.unwrap_or_default();
        let n = c.seeders.unwrap_or_default();
        let first = match c.picker_mode.as_str() {
            "quality" => h,
            "instant" => c.cached as u32,
            "seeds" => n,
            _ => 0,
        };
        std::cmp::Reverse((first, brazil(c), c.cached, h, n))
    });
    let mut seen = std::collections::HashMap::new();
    let mut out: Vec<Vec<&Source>> = vec![];
    for c in list {
        if let (Some(f), Some(bytes)) = (
            c.filename
                .as_deref()
                .map(str::trim)
                .filter(|f| !f.is_empty()),
            c.size_bytes.filter(|v| *v > 0),
        ) {
            let i = *seen.entry((f, bytes)).or_insert(out.len());
            if i < out.len() {
                out[i].push(c);
                continue;
            }
        }
        out.push(vec![c])
    }
    out
}
fn clean(v: &str) -> String {
    v.chars()
        .filter(|c| !c.is_control() && (*c as u32) < 0x1800)
        .take(256)
        .collect::<String>()
        .trim()
        .to_string()
}
pub(super) fn native_card(group: &[&Source], selected: usize, best: bool) -> Row {
    let c = group[selected];
    let file = c.filename.as_deref().unwrap_or("");
    let text = format!(
        "{} {} {}",
        file,
        c.label,
        c.description.as_deref().unwrap_or("")
    )
    .to_ascii_uppercase();
    let kind = if text.contains("REMUX") {
        "REMUX"
    } else if text.contains("BLURAY") || text.contains("BLU-RAY") {
        "BluRay"
    } else if text.contains("WEB-DL") || text.contains("WEBDL") {
        "WEB-DL"
    } else {
        &c.container
    };
    let quality = match c.height {
        Some(2160) => "4K".into(),
        Some(h) => format!("{h}p"),
        None => String::new(),
    };
    let mut title = [
        quality,
        if kind == c.container {
            clean(kind).to_uppercase()
        } else {
            clean(kind)
        },
        clean(c.video_codec.as_deref().unwrap_or("")).to_uppercase(),
    ]
    .into_iter()
    .filter(|v| !v.is_empty())
    .collect::<Vec<_>>()
    .join(" • ");
    if title.is_empty() {
        title = clean(&c.label)
    }
    let mut row = Row::new(title).server_label();
    row.playback_card = true;
    let mut facts = vec![];
    if text.contains("BLURAY") || text.contains("BLU-RAY") || text.contains("BDREMUX") {
        facts.push("Blu-ray".into());
    }
    match c.hdr.as_str() {
        "Sdr" | "SDR" | "None" | "" => {}
        h if h.starts_with("DolbyVision") => {
            facts.push("Dolby Vision".into());
            if text.contains("HDR10+") || text.contains("HDR10PLUS") {
                facts.push("HDR10+".into());
            } else if text.contains("HDR10") {
                facts.push("HDR10".into());
            }
        }
        "Hdr10Plus" => facts.push("HDR10+".into()),
        h => facts.push(h.to_uppercase()),
    }
    if let Some(a) = &c.audio_codec {
        facts.push(clean(a).to_uppercase())
    }
    if c.atmos || text.contains("ATMOS") {
        facts.push("Atmos".into());
    }
    if let Some(ch) = text
        .split(|ch: char| !ch.is_ascii_digit() && ch != '.')
        .flat_map(|v| v.trim_matches('.').split(".."))
        .find(|v| matches!(*v, "7.1" | "5.1" | "2.0"))
    {
        facts.push(ch.into());
    }
    for token in text.split(|ch: char| !ch.is_alphanumeric()) {
        let label = match token {
            "HDCAM" | "CAMRIP" | "GRAVAÇÃO" | "GRAVAçãO" | "GRAVACAO" | "RECORDING" => "Gravação",
            "INDEXES" | "INDEXER" | "INDEXADOR" => "Indexes",
            _ => continue,
        };
        if !facts.iter().any(|fact| fact == label) && row.label != label {
            facts.push(label.into());
        }
    }
    let lang = if brazil(c) {
        "Dublado PT-BR".into()
    } else {
        clean(&c.languages.join(" / ")).to_uppercase()
    };
    row.detail = clean(file.rsplit(" • ").next().unwrap_or(file));
    row.release = Some(Box::new(ReleaseCard {
        best,
        facts: facts.join("   "),
        lang,
        stats: [
            c.size_bytes.map(|v| format!("{:.2} GB", v as f64 / 1e9)),
            c.seeders.map(|v| format!("{v} seeds")),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("   "),
        indices: group.iter().map(|s| s.index).collect(),
        providers: group
            .iter()
            .map(|s| (clean(s.addon.as_deref().unwrap_or(&s.transport)), s.cached))
            .collect(),
        selected,
    }));
    row
}

#[test]
fn provider_indices_survive_grouping_and_ranking() {
    let mut list: Vec<_> = (0..205)
        .map(|index| Source {
            index,
            filename: Some(format!("{index}.mkv")),
            size_bytes: Some(100),
            ..Default::default()
        })
        .collect();
    list[100].filename = Some("42.mkv".into());
    list[100].cached = true;
    list[42].languages = vec!["pt-BR".into()];
    list[27].filename = Some("42.mkv".into());
    list[27].size_bytes = Some(90);
    let grouped = releases(list.iter().collect(), true);
    assert_eq!(grouped.len(), 204);
    assert_eq!((grouped[0][0].index, grouped[0][1].index), (42, 100));
    assert_eq!(releases(list.iter().collect(), false).len(), 205);
}

#[test]
fn native_badges_follow_selected_provider_and_detect_hybrids() {
    let a = Source {
        filename: Some("Example.2160p.BluRay.DV.HDR10+.TrueHD.7.1.mkv".into()),
        height: Some(2160),
        hdr: "DolbyVision { with_hdr10_fallback: true }".into(),
        atmos: true,
        addon: Some("FenixFlix".into()),
        cached: true,
        ..Default::default()
    };
    let b = Source {
        addon: Some("Torrentio".into()),
        ..Default::default()
    };
    let row = native_card(&[&a, &b], 0, true);
    assert_eq!(row.label, "4K • BluRay");
    let first = row.release.unwrap();
    assert_eq!(first.facts, "Blu-ray   Dolby Vision   HDR10+   Atmos   7.1");
    let second = native_card(&[&a, &b], 1, false).release.unwrap();
    assert!(second.facts.is_empty());
    assert!(!second.providers[second.selected].1);
}
