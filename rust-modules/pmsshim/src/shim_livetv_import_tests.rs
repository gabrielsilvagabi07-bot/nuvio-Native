use super::{channels, grid, import_playlist, Request, Response, Shim};
use crate::shim_core::Config;
use crate::{shim_http, AddonBackend};
use serde_json::Value;
use std::net::TcpListener;
use std::path::Path;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;

fn open_shim(path: &Path) -> Arc<Shim> {
    let store = plx_nuvio_store::Store::open_at(path).expect("open test state");
    Arc::new(Shim::new(
        Arc::new(AddonBackend::new(Default::default())),
        Config {
            store: Some(store),
            ..Config::default()
        },
    ))
}

fn titles(shim: &Arc<Shim>) -> Vec<String> {
    let response = channels(shim);
    assert_eq!(response.status, 200);
    let value: Value = serde_json::from_slice(&response.body).expect("lineup JSON");
    let mut titles: Vec<_> = value["MediaContainer"]["Channel"]
        .as_array()
        .expect("lineup rows")
        .iter()
        .map(|row| row["title"].as_str().expect("channel title").to_owned())
        .collect();
    titles.sort();
    titles
}

#[test]
fn imported_playlist_and_epg_survive_reopen_and_failed_replacement() {
    assert!(
        plx_net::net::global_init(),
        "initialize test HTTP transport"
    );
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind playlist fixture");
    let addr = listener.local_addr().expect("fixture address");
    let mode = Arc::new(AtomicU8::new(0));
    let fixture_mode = Arc::clone(&mode);
    let server = shim_http::serve_handle(
        listener,
        Arc::new(move |req| {
            let text = match req.path.as_str() {
                "/first.m3u" => match fixture_mode.load(Ordering::Relaxed) {
                    0 => "#EXTM3U x-tvg-url=\"/guide.xml\"\n#EXTINF:-1 tvg-id=\"news\",Local News\n/news.m3u8\n",
                    1 => "#EXTM3U x-tvg-url=\"/guide.xml\"\n#EXTINF:-1 tvg-id=\"news\",Renamed News\n/news.m3u8\n",
                    _ => "invalid M3U",
                },
                "/second.m3u" => "#EXTM3U\n#EXTINF:-1,Local Sports\n/sports.m3u8\n",
                "/guide.xml" => concat!(
                    "<tv><channel id=\"news\"><display-name>Local News</display-name></channel>",
                    "<programme start=\"20200101000000 +0000\" stop=\"20991231235959 +0000\" channel=\"news\">",
                    "<title>News &amp; weather</title><desc>Local headlines</desc></programme></tv>"
                ),
                _ => return Response::not_found(),
            };
            Response::bytes(200, "text/plain", text.as_bytes().to_vec())
        }),
    )
    .expect("serve playlist fixture");
    let first = format!("http://{addr}/first.m3u");
    let second = format!("http://{addr}/second.m3u");
    let path = plx_base::testscratch::process_dir("livetv-import").join("state.redb");
    let shim = open_shim(&path);
    assert_eq!(
        import_playlist(&shim, &first).expect("import first playlist"),
        1
    );
    assert_eq!(
        import_playlist(&shim, &second).expect("import second playlist"),
        1
    );
    assert_eq!(titles(&shim), ["Local News", "Local Sports"]);

    mode.store(1, Ordering::Relaxed);
    assert_eq!(
        import_playlist(&shim, &first).expect("replace first playlist"),
        1
    );
    assert_eq!(titles(&shim), ["Local Sports", "Renamed News"]);

    mode.store(2, Ordering::Relaxed);
    assert!(import_playlist(&shim, &first).is_err());
    assert_eq!(titles(&shim), ["Local Sports", "Renamed News"]);
    server.shutdown();
    drop(shim);

    // No origin server is running. The lineup and guide must come from the reopened store.
    let shim = open_shim(&path);
    assert_eq!(titles(&shim), ["Local Sports", "Renamed News"]);
    let req = Request {
        method: "GET".into(),
        path: format!("/{}/grid", super::PROVIDER),
        query: Default::default(),
        headers: Default::default(),
        body: Vec::new(),
    };
    let response = grid(&shim, &req);
    assert_eq!(response.status, 200);
    let guide: Value = serde_json::from_slice(&response.body).expect("guide JSON");
    let programmes = guide["MediaContainer"]["Metadata"]
        .as_array()
        .expect("guide rows");
    assert!(programmes.iter().any(|row| {
        row["title"] == "News & weather"
            && row["summary"] == "Local headlines"
            && row["Media"][0]["onAir"] == true
    }));
}
