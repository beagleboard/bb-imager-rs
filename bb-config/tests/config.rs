//! Integration tests for the public `bb_config` parsing/serialization API.
//!
//! The checked-in `config.json` fixture has an empty `os_list`, so the crate's
//! inline `basic` test never exercises `OsImage`/`OsListItem` deserialization,
//! the `serde`/`rusqlite` round-trips, or the untagged-enum disambiguation.
//! These tests cover those paths using self-contained JSON literals.

use bb_config::config::{Config, Flasher, InitFormat, OsListItem};

/// A minimal but complete `OsImage` JSON object (all required fields present).
const OS_IMAGE_JSON: &str = r#"{
    "name": "Test Image",
    "description": "an image",
    "icon": "https://example.com/icon.png",
    "url": "https://example.com/image.img.xz",
    "sbom": "https://example.com/image.sbom.spdx.json",
    "image_download_size": 4096,
    "image_download_sha256": "0000000000000000000000000000000000000000000000000000000000000000",
    "extract_size": 8192,
    "release_date": "2024-01-02",
    "devices": ["board-a", "board-b"],
    "init_format": "sysconf"
}"#;

/// A `OsSubList` JSON object: has `subitems`, no `subitems_url`.
const OS_SUBLIST_JSON: &str = r#"{
    "name": "Testing",
    "description": "nested list",
    "icon": "https://example.com/sub.png",
    "subitems": []
}"#;

/// A `OsRemoteSubList` JSON object: has `devices` + `subitems_url`, no `subitems`.
const OS_REMOTE_SUBLIST_JSON: &str = r#"{
    "name": "Remote",
    "description": "remote list",
    "icon": "https://example.com/remote.png",
    "devices": ["board-a"],
    "subitems_url": "https://example.com/remote.json"
}"#;

fn config_with_os_list(items_json: &str) -> Config {
    let doc = format!(r#"{{ "imager": {{}}, "os_list": {items_json} }}"#);
    serde_json::from_str(&doc).expect("config should deserialize")
}

#[test]
fn full_config_round_trip() {
    // Deserialize a rich document, then serialize -> deserialize again and
    // assert equality. This exercises both `Serialize` and `Deserialize` for
    // `Config` and every nested type without needing manual construction.
    let doc = format!(
        r#"{{
            "imager": {{
                "remote_configs": ["https://example.com/extra.json"],
                "devices": [{{
                    "name": "Board A",
                    "tags": ["a", "b"],
                    "icon": "https://example.com/board.png",
                    "description": "a board",
                    "flasher": "SdCard",
                    "documentation": "https://docs.example.com/",
                    "instructions": "hold the button",
                    "specification": {{ "ram": "4GB", "cpu": "arm" }},
                    "oshw": "OSHW-1"
                }}]
            }},
            "os_list": [{OS_IMAGE_JSON}, {OS_SUBLIST_JSON}, {OS_REMOTE_SUBLIST_JSON}]
        }}"#
    );

    let first: Config = serde_json::from_str(&doc).expect("first parse");
    let serialized = serde_json::to_string(&first).expect("serialize");
    let second: Config = serde_json::from_str(&serialized).expect("re-parse");

    assert_eq!(
        first, second,
        "config should survive a serialize round-trip"
    );

    // Spot-check that the interesting fields actually populated.
    assert_eq!(first.os_list.len(), 3);
    assert_eq!(first.imager.devices.len(), 1);
    let device = &first.imager.devices[0];
    assert_eq!(device.flasher, Flasher::SdCard);
    // `specification` is (de)serialized as a map via `serde_with::Map`, preserving insertion order.
    assert_eq!(
        device.specification,
        vec![("ram".into(), "4GB".into()), ("cpu".into(), "arm".into()),]
    );
}

#[test]
fn os_list_item_untagged_disambiguation() {
    // The untagged enum must pick the right variant purely from field shape.
    match &config_with_os_list(&format!("[{OS_IMAGE_JSON}]")).os_list[0] {
        OsListItem::Image(img) => {
            assert_eq!(img.name.as_ref(), "Test Image");
            assert_eq!(img.extract_size, 8192);
            assert_eq!(img.init_format, InitFormat::Sysconf);
            assert_eq!(
                img.sbom.as_ref().map(url::Url::as_str),
                Some("https://example.com/image.sbom.spdx.json")
            );
            // Legacy configs without `sboms` must still parse.
            assert!(img.sboms.is_empty());
        }
        other => panic!("expected Image, got {other:?}"),
    }

    match &config_with_os_list(&format!("[{OS_SUBLIST_JSON}]")).os_list[0] {
        OsListItem::SubList(sub) => assert_eq!(sub.name.as_ref(), "Testing"),
        other => panic!("expected SubList, got {other:?}"),
    }

    match &config_with_os_list(&format!("[{OS_REMOTE_SUBLIST_JSON}]")).os_list[0] {
        OsListItem::RemoteSubList(remote) => assert_eq!(remote.name.as_ref(), "Remote"),
        other => panic!("expected RemoteSubList, got {other:?}"),
    }
}

#[test]
#[should_panic]
fn vec_panic_error_drops_malformed_items() {
    config_with_os_list(&format!(r#"[{OS_IMAGE_JSON}, {{"garbage": true}}]"#));
}

#[test]
fn init_format_serde_strings() {
    // Documents the *live* serde representation (distinct from the unused
    // Display impl, which renders Sysconf as "sysconfig").
    let cases = [
        (InitFormat::None, "\"none\""),
        (InitFormat::Sysconf, "\"sysconf\""),
        (InitFormat::Armbian, "\"armbian\""),
        (InitFormat::CloudInit, "\"cloudinit\""),
    ];
    for (variant, expected) in cases {
        assert_eq!(serde_json::to_string(&variant).unwrap(), expected);
        assert_eq!(
            serde_json::from_str::<InitFormat>(expected).unwrap(),
            variant
        );
    }
}

#[test]
fn flasher_serde_strings() {
    // Flasher has no rename attribute: it serializes as the variant identifier.
    let cases = [
        (Flasher::SdCard, "\"SdCard\""),
        (Flasher::SdCardBootfs, "\"SdCardBootfs\""),
        (Flasher::BeagleConnectFreedom, "\"BeagleConnectFreedom\""),
        (Flasher::Msp430Usb, "\"Msp430Usb\""),
        (Flasher::Pb2Mspm0, "\"Pb2Mspm0\""),
        (Flasher::Mspm0, "\"Mspm0\""),
    ];
    for (variant, expected) in cases {
        assert_eq!(serde_json::to_string(&variant).unwrap(), expected);
        assert_eq!(serde_json::from_str::<Flasher>(expected).unwrap(), variant);
    }
}

#[test]
#[cfg(feature = "rusqlite")]
fn flasher_sqlite_round_trip() {
    let conn = rusqlite::Connection::open_in_memory().unwrap();
    conn.execute("CREATE TABLE t (id INTEGER, f)", []).unwrap();

    let variants = [
        Flasher::SdCard,
        Flasher::SdCardBootfs,
        Flasher::BeagleConnectFreedom,
        Flasher::Msp430Usb,
        Flasher::Pb2Mspm0,
        Flasher::Mspm0,
    ];
    for (i, variant) in variants.iter().enumerate() {
        conn.execute(
            "INSERT INTO t (id, f) VALUES (?1, ?2)",
            rusqlite::params![i as i64, variant],
        )
        .unwrap();
    }

    let mut stmt = conn.prepare("SELECT f FROM t ORDER BY id").unwrap();
    let got: Vec<Flasher> = stmt
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(got, variants);
}

#[test]
#[cfg(feature = "rusqlite")]
fn init_format_sqlite_round_trip() {
    let conn = rusqlite::Connection::open_in_memory().unwrap();
    conn.execute("CREATE TABLE t (id INTEGER, f)", []).unwrap();

    let variants = [
        InitFormat::None,
        InitFormat::Sysconf,
        InitFormat::Armbian,
        InitFormat::CloudInit,
    ];
    for (i, variant) in variants.iter().enumerate() {
        conn.execute(
            "INSERT INTO t (id, f) VALUES (?1, ?2)",
            rusqlite::params![i as i64, variant],
        )
        .unwrap();
    }

    let mut stmt = conn.prepare("SELECT f FROM t ORDER BY id").unwrap();
    let got: Vec<InitFormat> = stmt
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(got, variants);
}

#[test]
#[cfg(feature = "rusqlite")]
fn sqlite_invalid_discriminant_errors() {
    let conn = rusqlite::Connection::open_in_memory().unwrap();
    conn.execute("CREATE TABLE t (f)", []).unwrap();
    // 99 maps to no valid variant for either enum.
    conn.execute("INSERT INTO t (f) VALUES (99)", []).unwrap();

    let flasher: rusqlite::Result<Flasher> =
        conn.query_row("SELECT f FROM t", [], |row| row.get(0));
    assert!(
        flasher.is_err(),
        "an out-of-range discriminant must fail FromSql for Flasher"
    );

    let init: rusqlite::Result<InitFormat> =
        conn.query_row("SELECT f FROM t", [], |row| row.get(0));
    assert!(
        init.is_err(),
        "an out-of-range discriminant must fail FromSql for InitFormat"
    );
}

#[test]
fn os_image_sboms_map_round_trip() {
    // `sboms` is a JSON object keyed by format; order must be preserved.
    let json = OS_IMAGE_JSON.replacen(
        "{",
        r#"{
    "sboms": {
        "spdx-json": "https://example.com/image.spdx.json.xz",
        "cyclonedx-json": "https://example.com/image.cdx.json.xz"
    },"#,
        1,
    );
    let img: bb_config::config::OsImage = serde_json::from_str(&json).unwrap();
    let sboms: Vec<(&str, &str)> = img
        .sboms
        .iter()
        .map(|(k, v)| (k.as_ref(), v.as_str()))
        .collect();
    assert_eq!(
        sboms,
        [
            ("spdx-json", "https://example.com/image.spdx.json.xz"),
            ("cyclonedx-json", "https://example.com/image.cdx.json.xz"),
        ]
    );

    // Round-trip through a string: `serde_json::Value` would sort the keys.
    let out = serde_json::to_string(&img).unwrap();
    assert!(out.contains(r#""sboms":{"spdx-json":"#));
    let back: bb_config::config::OsImage = serde_json::from_str(&out).unwrap();
    assert_eq!(back, img);

    // Empty `sboms` is not serialized at all.
    let legacy: bb_config::config::OsImage = serde_json::from_str(OS_IMAGE_JSON).unwrap();
    assert!(
        serde_json::to_value(&legacy)
            .unwrap()
            .get("sboms")
            .is_none()
    );
}
