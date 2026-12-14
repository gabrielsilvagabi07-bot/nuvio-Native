//! Bounded literal source templates. Formatting does not execute addon code.
use serde::Deserialize;
use serde_json::Value;
use crate::shim_media::Classified;

pub const DEFAULT_TEMPLATE: &str = r#"{"name":"{quality} · {videoCodec} · {audioCodec}","description":"{name}\n{description}\n{size} · {addon}"}"#;
const FIELDS: &[&str] = &["quality", "videoCodec", "audioCodec", "name", "description", "size", "addon", "seeders", "label"];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Template {
    pub name: String,
    pub description: String,
}

pub fn parse(text: &str) -> Result<Template, String> {
    if text.len() > 4096 { return Err("template too long".into()); }
    let template: Template = serde_json::from_str(text).map_err(|_| "invalid JSON".to_string())?;
    if template.name.trim().is_empty() { return Err("empty name".into()); }
    for field in [&template.name, &template.description] {
        let mut rest = field.as_str();
        while let Some((before, after)) = rest.split_once('{') {
            if before.contains('}') { return Err("invalid placeholder".into()); }
            let (key, tail) = after.split_once('}').ok_or("invalid placeholder")?;
            if !FIELDS.contains(&key) { return Err("unknown placeholder".into()); }
            rest = tail;
        }
        if rest.contains('}') { return Err("invalid placeholder".into()); }
    }
    Ok(template)
}

fn render(text: &str, values: &[(&str, String)]) -> String {
    let mut result = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('{') {
        result.push_str(before);
        let Some((key, tail)) = after.split_once('}') else { break };
        if let Some((_, value)) = values.iter().find(|(name, _)| *name == key) {
            result.extend(value.chars().filter(|c| *c == '\n' || !c.is_control()).take(1024));
        }
        rest = tail;
    }
    result.push_str(rest);
    result.chars().take(4096).collect()
}

pub fn apply(row: &mut Value, source: &Classified, mode: &str, template: Option<&Template>) {
    let name = source.stream.name.as_deref().unwrap_or("").trim();
    let description = source.stream.description.as_deref().or(source.stream.title.as_deref()).unwrap_or("").trim();
    let (title, detail) = match mode {
        "addon" if !name.is_empty() || !description.is_empty() => {
            let title = if name.is_empty() { &source.info.label } else { name };
            (title.to_string(), description.to_string())
        }
        "custom" => {
            let Some(template) = template else { return };
            let values = [
                ("name", name.to_owned()), ("description", description.to_owned()),
                ("label", source.info.label.clone()),
                ("quality", source.info.height.map(|height| format!("{height}p")).unwrap_or_default()),
                ("videoCodec", source.info.video_codec.clone().unwrap_or_default().to_uppercase()),
                ("audioCodec", source.info.audio_codec.clone().unwrap_or_default().to_uppercase()),
                ("size", source.info.size_bytes.map(|size| format!("{:.1} GB", size as f64 / 1e9)).unwrap_or_default()),
                ("addon", source.stream.addon_name.clone()),
                ("seeders", source.info.seeders.map(|count| count.to_string()).unwrap_or_default()),
            ];
            (render(&template.name, &values), render(&template.description, &values))
        }
        _ => return,
    };
    let mut lines = title.lines().chain(detail.lines())
        .map(str::trim).filter(|line| !line.is_empty());
    let Some(title) = lines.next() else { return };
    row["formattedTitle"] = Value::String(title.chars().filter(|c| !c.is_control()).take(256).collect());
    row["formattedDetail"] = Value::String(lines.take(5).map(|line| line.chars()
        .filter(|c| !c.is_control()).take(512).collect::<String>()).collect::<Vec<_>>().join("\n"));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shim_media;
    use plx_stremio::model::Stream;

    fn source() -> Classified {
        let stream = Stream {
            name: Some("Provider 1080p".into()),
            description: Some("Release
Audio PT
10 GB".into()),
            url: Some("https://example.invalid/film.mkv".into()),
            ..Default::default()
        };
        let info = shim_media::classify(&stream, None);
        Classified { stream, info, index: 0, url: "https://example.invalid/film.mkv".into() }
    }

    #[test]
    fn modes_preserve_native_and_show_original_addon_lines() {
        let source = source();
        let mut native = shim_media::summary_json(2, &source);
        let before = native.clone();
        apply(&mut native, &source, "native", None);
        assert_eq!(native, before);
        apply(&mut native, &source, "addon", None);
        assert_eq!(native["formattedTitle"], "Provider 1080p");
        assert_eq!(native["formattedDetail"], "Release
Audio PT
10 GB");
        assert_eq!(native["index"], 2);
    }

    #[test]
    fn template_values_are_literal_and_invalid_templates_are_rejected() {
        let mut source = source();
        source.stream.name = Some("{size}".into());
        let template = parse(r#"{"name":"{name}","description":"{description}"}"#).unwrap();
        let mut row = shim_media::summary_json(1, &source);
        apply(&mut row, &source, "custom", Some(&template));
        assert_eq!(row["formattedTitle"], "{size}");
        assert!(parse(r#"{"name":"{unknown}","description":""}"#).is_err());
        assert!(parse(r#"{"name":"","description":""}"#).is_err());
        assert!(parse(&"x".repeat(4097)).is_err());
        assert!(parse(DEFAULT_TEMPLATE).is_ok());
    }
}
