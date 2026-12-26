#![cfg(feature = "sd")]

use bb_config::config;
use bb_flasher::Destination;
use bb_imager_core::customization::FlashingCustomization;
use bb_imager_core::flash::{flash, flasher_supported};
use std::sync::mpsc;

mod common;

use common::local_image;

/// A local image flashed to a file, so the flash needs no SD card and no
/// elevated permissions. The database is left empty, so any board lookup
/// fails.
async fn flash_local_image(
    flasher: config::Flasher,
) -> (
    Vec<(Destination, Box<str>)>,
    tempfile::NamedTempFile,
    Vec<u8>,
) {
    use std::io::Write;

    let data: Vec<u8> = (0..4096u32).map(|x| (x % 251) as u8).collect();
    let mut src = tempfile::NamedTempFile::new().unwrap();
    src.write_all(&data).unwrap();
    src.flush().unwrap();

    let dst = tempfile::NamedTempFile::new().unwrap();
    let cache = tempfile::tempdir().unwrap();
    let failures = flash(
        0,
        local_image(src.path().to_path_buf(), flasher),
        FlashingCustomization::NoneSd,
        [Destination::LocalFile(dst.path().into())].into(),
        bb_imager_db::Db::new(|_| true).unwrap(),
        bb_downloader::Downloader::new(cache.path()).unwrap(),
        mpsc::sync_channel(8).0,
        bb_helper::cancel::CancellationToken::default(),
    )
    .await;

    (failures, dst, data)
}

/// One flash writes every destination in full.
#[tokio::test]
async fn flash_writes_every_destination() {
    use std::io::Write;

    let data: Vec<u8> = (0..4096u32).map(|x| (x % 251) as u8).collect();
    let mut src = tempfile::NamedTempFile::new().unwrap();
    src.write_all(&data).unwrap();
    src.flush().unwrap();

    let dsts = [
        tempfile::NamedTempFile::new().unwrap(),
        tempfile::NamedTempFile::new().unwrap(),
    ];
    let cache = tempfile::tempdir().unwrap();
    let failures = flash(
        0,
        local_image(src.path().to_path_buf(), config::Flasher::SdCard),
        FlashingCustomization::NoneSd,
        dsts.iter()
            .map(|x| Destination::LocalFile(x.path().into()))
            .collect(),
        bb_imager_db::Db::new(|_| true).unwrap(),
        bb_downloader::Downloader::new(cache.path()).unwrap(),
        mpsc::sync_channel(8).0,
        bb_helper::cancel::CancellationToken::default(),
    )
    .await;
    assert!(failures.is_empty());

    for dst in &dsts {
        assert_eq!(std::fs::read(dst.path()).unwrap(), data);
    }
}

/// Only the flasher type decides whether the board's archive is looked up.
/// The board here is not in the database, so looking its bootfs up for a
/// plain SD image would fail the flash.
#[tokio::test]
async fn plain_sd_image_ignores_the_boards_bootfs() {
    let (failures, dst, data) = flash_local_image(config::Flasher::SdCard).await;

    assert!(
        failures.is_empty(),
        "a plain SD image must not pick up the board's bootfs: {failures:?}"
    );
    assert_eq!(std::fs::read(dst.path()).unwrap(), data);
}

#[test]
fn flasher_supported_matches_enabled_features() {
    // const fn whose arms are feature-gated; compare against cfg! so the
    // assertion holds under any feature set the suite is compiled with.
    assert_eq!(
        flasher_supported(config::Flasher::SdCard),
        cfg!(feature = "sd")
    );
    assert_eq!(
        flasher_supported(config::Flasher::SdCardBootfs),
        cfg!(feature = "sd")
    );
    assert_eq!(
        flasher_supported(config::Flasher::SdCardNoBootloader),
        cfg!(feature = "sd")
    );
    assert_eq!(
        flasher_supported(config::Flasher::BeagleConnectFreedom),
        cfg!(feature = "bcf_cc1352p7")
    );
    assert_eq!(
        flasher_supported(config::Flasher::Msp430Usb),
        cfg!(feature = "bcf_msp430")
    );
    assert_eq!(
        flasher_supported(config::Flasher::Mspm0),
        cfg!(any(feature = "zepto_uart", feature = "zepto_i2c"))
    );
}
