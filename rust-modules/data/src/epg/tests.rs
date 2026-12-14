use super::*;

#[test]
fn normalizes_utc_when_a_programme_crosses_midnight() {
    let guide = parse_xmltv(
        r#"<?xml version="1.0"?>
        <!DOCTYPE tv SYSTEM "xmltv.dtd">
        <tv><channel id="sports"><display-name>Canal Esporte</display-name></channel>
        <programme channel="sports" start="20261213233000 -0300" stop="20261214001500 -0300">
          <title>Esporte &amp; notícias &#x26BD;</title>
          <desc><![CDATA[Prévia <especial>]]></desc>
          <category>Esportes</category>
        </programme></tv>"#,
    )
    .unwrap();
    let start = timestamp("20261214023000 +0000").unwrap();
    let end = timestamp("20261214031500 +0000").unwrap();
    let id = guide.channel_id(None, Some(" canal esporte ")).unwrap();
    let programme = guide.window(id, start + 1, end).next().unwrap();
    assert_eq!(programme.title, "Esporte & notícias ⚽");
    assert_eq!(programme.description.as_deref(), Some("Prévia <especial>"));
    assert_eq!(programme.category.as_deref(), Some("Esportes"));
    assert_eq!((programme.start, programme.end), (start, end));
    assert_eq!(guide.window(id, end, end + 60).count(), 0);
}

#[test]
fn skips_incomplete_programmes_and_never_guesses_ambiguous_names() {
    let guide = parse_xmltv(r#"<tv>
        <channel id="a"><display-name>Local</display-name></channel>
        <channel id="b"><display-name> local </display-name></channel>
        <programme start="202612142300" stop="202612150000"><title>Sem canal</title></programme>
        <programme channel="a" start="202612142300 BRT" stop="202612150000"><title>Fuso inválido</title></programme>
        <programme channel="a" start="202612142300" stop="202612150000"><title>Local News</title></programme>
        <programme channel="a" start="202612142300" stop="202612150000"><title>Local News</title></programme>
        </tv>"#).unwrap();
    assert_eq!(guide.programme_count(), 1);
    assert_eq!(guide.channel_id(None, Some("local")), None);
    assert_eq!(guide.channel_id(Some("a"), Some("local")), Some("a"));
    assert_eq!(guide.channel_id(Some("b"), None), Some("b"));
    assert_eq!(guide.channel_id(Some("c"), None), None);
}

#[test]
fn retains_an_earlier_overlapping_programme_after_shorter_rows() {
    let guide = parse_xmltv(r#"<tv>
        <programme channel="a" start="202612140010" stop="202612140020"><title>Curto</title></programme>
        <programme channel="a" start="202612140000" stop="202612140100"><title>Longo</title></programme>
        </tv>"#).unwrap();
    let start = timestamp("202612140025").unwrap();
    let got: Vec<_> = guide
        .window("a", start, start + 60)
        .map(|p| p.title.as_str())
        .collect();
    assert_eq!(got, ["Longo"]);
    assert_eq!(guide.window("a", start, start).count(), 0);
}

#[test]
fn rejects_malformed_xml_and_enforces_bounds() {
    for xml in [
        "<tv><programme></tv>",
        "<tv/> <tv/>",
        "<tv>",
        "<root/>",
        "<tv/>more",
        "<tv>&external;</tv>",
    ] {
        assert_eq!(
            parse_xmltv(xml).unwrap_err(),
            XmltvError::Malformed,
            "{xml}"
        );
    }
    let deep = format!(
        "<tv>{}{}</tv>",
        "<node>".repeat(XML_DEPTH),
        "</node>".repeat(XML_DEPTH)
    );
    assert_eq!(parse_xmltv(&deep).unwrap_err(), XmltvError::TooLarge);
    let huge = " ".repeat(DOCUMENT_BYTES + 1);
    assert_eq!(parse_xmltv(&huge).unwrap_err(), XmltvError::TooLarge);
}

#[test]
fn validates_civil_time_and_handles_dates_before_the_epoch() {
    assert_eq!(timestamp("19700101000000 +0000"), Some(0));
    assert_eq!(timestamp("19700101000000 +0100"), Some(-3600));
    assert_eq!(timestamp("19691231235959"), Some(-1));
    assert!(timestamp("20000229000000").is_some());
    for invalid in [
        "19000229000000",
        "202612142400",
        "202612142360",
        "202612142359 +2400",
        "202612142359 +0060",
        "202612142359 ççç",
    ] {
        assert_eq!(timestamp(invalid), None, "{invalid}");
    }
}
