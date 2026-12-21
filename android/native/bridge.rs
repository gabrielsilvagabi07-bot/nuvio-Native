//! Keep stream parsing and badge rules shared with the TV.
#[path = "../../rust-modules/stremio/src/classify.rs"]
pub mod classify;
#[path = "../../rust-modules/stremio/src/lenient.rs"]
pub mod lenient;
#[path = "../../rust-modules/stremio/src/model.rs"]
pub mod model;

use jni::{
    objects::{JClass, JString},
    sys::jstring,
    JNIEnv,
};
use serde_json::{json, Value};

fn enrich(payload: &str) -> Option<String> {
    let mut streams: Vec<Value> = serde_json::from_str(payload).ok()?;
    for row in &mut streams {
        if !row.is_object() {
            continue;
        }
        row["_badges"] = Value::Null;
        if let Some(stream) = lenient::decode::<model::Stream>(row.clone()) {
            let info = classify::classify_stream(&stream, None);
            row["_badges"] = json!({
                "resolution": info.resolution_label(), "hdr": info.hdr.label(),
                "video": info.video_codec, "audio": info.audio_codec,
                "cached": info.cached, "atmos": info.atmos, "container": info.container,
                "size": info.size_bytes, "seeds": info.seeders, "source": info.source
            });
        }
    }
    serde_json::to_string(&streams).ok()
}

#[no_mangle]
pub extern "system" fn Java_app_nuvio_nativeplayer_Api_enrich(
    mut env: JNIEnv,
    _: JClass,
    input: JString,
) -> jstring {
    let Ok(raw) = env.get_string(&input) else {
        return std::ptr::null_mut();
    };
    let payload: String = raw.into();
    std::panic::catch_unwind(|| enrich(&payload))
        .ok()
        .flatten()
        .and_then(|s| env.new_string(s).ok())
        .map_or(std::ptr::null_mut(), |s| s.into_raw())
}

#[test]
fn android_badges() {
    let data = r#"[{"name":"[RD+] 4K HEVC HDR10","url":"https://example.org/movie.mp4"}]"#;
    let parsed: Value = serde_json::from_str(&enrich(data).unwrap()).unwrap();
    assert_eq!(parsed[0]["_badges"]["resolution"], "4K");
    assert_eq!(parsed[0]["_badges"]["video"], "hevc");
}
