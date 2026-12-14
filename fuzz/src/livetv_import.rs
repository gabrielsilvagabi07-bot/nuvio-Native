//! Shared assertions for libFuzzer and a deterministic mutation smoke test.

use plx_data::epg::parse_xmltv;
use plx_data::livetv::iptv::{parse_m3u, parse_xtream, Playlist};
use std::collections::HashSet;

const ORIGIN: &str = "https://example.test/playlist/channels.m3u";

pub fn check(data: &[u8]) {
    let Some((&selector, payload)) = data.split_first() else {
        return;
    };
    let Ok(text) = std::str::from_utf8(payload) else {
        return;
    };
    match selector % 3 {
        0 => {
            if let Ok(playlist) = parse_m3u(text, ORIGIN) {
                check_channels(&playlist);
                let mut urls = HashSet::new();
                assert!(playlist
                    .channels
                    .iter()
                    .all(|row| urls.insert(&row.stream_url)));
            }
        }
        1 => {
            if let Some((channels, categories)) = text.split_once('\0') {
                if let Ok(playlist) = parse_xtream(
                    channels,
                    categories,
                    "https://example.test",
                    "viewer",
                    "pass",
                ) {
                    check_channels(&playlist);
                }
            }
        }
        _ => {
            if let Ok(guide) = parse_xmltv(text) {
                let rows: Vec<_> = guide.window("news", i64::MIN, i64::MAX).collect();
                assert!(rows.len() <= guide.programme_count());
                assert!(rows.iter().all(|row| {
                    row.start < row.end && !row.title.is_empty() && row.channel_id == "news"
                }));
                assert!(rows.windows(2).all(|pair| pair[0].start <= pair[1].start));
                for row in rows.iter().take(8) {
                    assert!(guide
                        .window("news", row.start, row.start + 1)
                        .any(|candidate| candidate == *row));
                }
            }
        }
    }
}

fn check_channels(playlist: &Playlist) {
    assert!(!playlist.channels.is_empty());
    let mut ids = HashSet::new();
    for row in &playlist.channels {
        assert!(!row.id.is_empty() && !row.name.is_empty());
        assert!(ids.insert(&row.id));
        assert_http(&row.stream_url);
        if let Some(logo) = &row.logo {
            assert_http(logo);
        }
    }
    if let Some(epg) = &playlist.epg_url {
        assert_http(epg);
    }
}

fn assert_http(url: &str) {
    assert!(url.starts_with("https://") || url.starts_with("http://"));
    assert!(!url
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || c == '\\'));
}

#[cfg(test)]
mod tests {
    use super::{check, parse_m3u, parse_xmltv, ORIGIN};
    use std::fmt::Write;

    #[test]
    fn truncation_insertion_and_byte_replacement_do_not_panic() {
        let seeds: &[&[u8]] = &[
            b"\x00\xef\xbb\xbf#EXTM3U x-tvg-url=\"../epg.xml\"\r\n#EXTINF:-1 tvg-id=\"news\" group-title=\"News, World\",News #1\r\n../news.m3u8\r\n",
            b"\x01[{\"stream_id\":1,\"name\":\"News\",\"category_id\":\"1\",\"epg_channel_id\":\"news\"}]\0[{\"category_id\":1,\"category_name\":\"News\"}]",
            b"\x02<?xml version=\"1.0\"?><tv><channel id=\"news\"><display-name>News</display-name></channel><programme channel=\"news\" start=\"20261214233000 -0300\" stop=\"20261215004500 -0300\"><title>News &amp; Weather</title><desc><![CDATA[live <now>]]></desc></programme></tv>",
        ];
        for &seed in seeds {
            check(seed);
            for position in 1..seed.len() {
                check(&seed[..position]);
                let mut deleted = seed.to_vec();
                deleted.remove(position);
                check(&deleted);
                for byte in [0, b'\n', b'&', b'<', b'=', b'"', 0xff] {
                    let mut replaced = seed.to_vec();
                    replaced[position] = byte;
                    check(&replaced);
                    let mut added = seed.to_vec();
                    added.insert(position, byte);
                    check(&added);
                }
            }
        }
    }
    #[test]
    fn guide_matches_thousand_channel_playlist_through_its_last_entry() {
        let mut m3u = String::from("#EXTM3U x-tvg-url=\"epg.xml\"\n");
        let mut xmltv = String::from("<tv>");
        for i in 0..1_000 {
            writeln!(
                m3u,
                "#EXTINF:-1 tvg-id=\"channel-{i}\" group-title=\"News\",Channel {i}"
            )
            .unwrap();
            writeln!(m3u, "channel-{i}.m3u8").unwrap();
            write!(
                xmltv,
                "<channel id=\"channel-{i}\"><display-name>Channel {i}</display-name></channel>"
            )
            .unwrap();
        }
        for hour in 0..10 {
            for i in 0..1_000 {
                write!(
                    xmltv,
                    "<programme channel=\"channel-{i}\" start=\"20261214{hour:02}0000 +0000\""
                )
                .unwrap();
                write!(
                    xmltv,
                    " stop=\"20261214{:02}0000 +0000\"><title>News {hour}</title></programme>",
                    hour + 1
                )
                .unwrap();
            }
        }
        xmltv.push_str("</tv>");
        let playlist = parse_m3u(&m3u, ORIGIN).unwrap();
        let guide = parse_xmltv(&xmltv).unwrap();
        assert_eq!(playlist.channels.len(), 1_000);
        assert_eq!(guide.programme_count(), 10_000);
        for channel in playlist.channels {
            let id = guide.channel_id(channel.tvg_id.as_deref(), None).unwrap();
            assert_eq!(guide.window(id, i64::MIN, i64::MAX).count(), 10);
        }
    }
}
