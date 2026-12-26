use bb_downloader::Downloader;
use bb_imager_core::catalog::{add_remote_config, resolve_remote_sublist};
use bb_imager_db::Db;
use httpmock::{Method::GET, MockServer};
use serde_json::json;
use tempfile::TempDir;
use url::Url;

fn setup() -> (Db, Downloader, TempDir, MockServer) {
    let db = Db::new(|_| true).unwrap();
    db.init().unwrap();
    let tmp = TempDir::new().unwrap();
    let downloader = Downloader::new(tmp.path()).unwrap();
    (db, downloader, tmp, MockServer::start())
}

/// The id of unfetched remote config `url`, if any.
fn remote_config_id(db: &Db, url: &Url) -> Option<i64> {
    db.remote_configs()
        .unwrap()
        .into_iter()
        .find_map(|(i, u)| (&u == url).then_some(i))
}

/// Add a config listing `url` as a remote config, and return its id.
fn add_remote_config_entry(db: &Db, url: &Url) -> i64 {
    let cfg = json!({ "imager": { "remote_configs": [url] }, "os_list": [] });
    db.add_config(serde_json::from_value(cfg).unwrap(), None)
        .unwrap();
    remote_config_id(db, url).unwrap()
}

/// Add a board tagged `catalog-test` and a remote sublist for it at `url`, and return the
/// board id.
fn add_remote_sublist(db: &Db, url: &str) -> i64 {
    let cfg = json!({
        "imager": { "devices": [{
            "name": "Catalog Test Board", "tags": ["catalog-test"],
            "description": "", "flasher": "SdCard"
        }]},
        "os_list": [{
            "name": "Remote", "description": "", "icon": "https://example.com/icon.png",
            "devices": ["catalog-test"], "subitems_url": url
        }]
    });
    db.add_config(serde_json::from_value(cfg).unwrap(), None)
        .unwrap();
    db.board_list("Catalog Test Board").unwrap()[0].id
}

/// The only remote sublist of `board`.
fn only_remote_sublist(db: &Db, board: i64) -> (i64, Url) {
    let mut sublists = db.os_remote_sublists_by_board(board).unwrap();
    assert_eq!(sublists.len(), 1);
    sublists.pop().unwrap()
}

#[tokio::test]
async fn add_remote_config_merges_and_marks_fetched() {
    let (db, downloader, _tmp, server) = setup();
    server.mock(|when, then| {
        when.method(GET).path("/remote.json");
        then.status(200).body(r#"{"os_list": []}"#);
    });
    let url = Url::parse(&server.url("/remote.json")).unwrap();
    let id = add_remote_config_entry(&db, &url);

    add_remote_config(db.clone(), downloader, id, url.clone())
        .await
        .unwrap();

    assert_eq!(remote_config_id(&db, &url), None);
}

#[tokio::test]
async fn add_remote_config_reports_a_failed_download() {
    let (db, downloader, _tmp, server) = setup();
    server.mock(|when, then| {
        when.method(GET).path("/remote.json");
        then.status(404);
    });
    let url = Url::parse(&server.url("/remote.json")).unwrap();
    let id = add_remote_config_entry(&db, &url);

    let res = add_remote_config(db.clone(), downloader, id, url.clone()).await;

    assert!(res.is_err());
    assert_eq!(remote_config_id(&db, &url), Some(id));
}

#[tokio::test]
async fn resolve_remote_sublist_stores_items() {
    let (db, downloader, _tmp, server) = setup();
    server.mock(|when, then| {
        when.method(GET).path("/sublist.json");
        then.status(200).body("[]");
    });
    let board = add_remote_sublist(&db, &server.url("/sublist.json"));
    let (id, url) = only_remote_sublist(&db, board);

    resolve_remote_sublist(db.clone(), downloader, id, url)
        .await
        .unwrap();

    assert!(db.os_remote_sublists_by_board(board).unwrap().is_empty());
}

#[tokio::test]
async fn resolve_remote_sublist_reports_a_failed_download() {
    let (db, downloader, _tmp, server) = setup();
    server.mock(|when, then| {
        when.method(GET).path("/sublist.json");
        then.status(404);
    });
    let board = add_remote_sublist(&db, &server.url("/sublist.json"));
    let (id, url) = only_remote_sublist(&db, board);

    let res = resolve_remote_sublist(db.clone(), downloader, id, url.clone()).await;

    assert!(res.is_err());
    assert_eq!(only_remote_sublist(&db, board), (id, url));
}
