use bb_config::config;

mod common;

use common::local_image;

#[test]
fn board_image_local_reads_file_metadata() {
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), b"0123456789").unwrap();

    let img = local_image(
        file.path().to_path_buf(),
        config::Flasher::BeagleConnectFreedom,
    );
    assert_eq!(img.flasher(), config::Flasher::BeagleConnectFreedom);
    assert_eq!(img.init_format(), config::InitFormat::None);
    assert!(img.file_name().is_some_and(|n| !n.is_empty()));
}

/// `SdCardNoBootloader` is an SD flasher in every respect except the bootfs
/// archive, so it must offer the same destinations and file types. These
/// matches end in a catch-all, so a missed variant panics at runtime rather
/// than failing to compile.
#[cfg(feature = "sd")]
#[test]
fn no_bootloader_flasher_behaves_like_sd_card() {
    assert_eq!(
        bb_imager_core::img::file_filter(config::Flasher::SdCardNoBootloader),
        bb_imager_core::img::file_filter(config::Flasher::SdCard)
    );
    // Enumeration hits the same catch-all; the call itself is the assertion.
    let _ =
        bb_imager_core::flash::destinations(config::Flasher::SdCardNoBootloader, false, "".into());
}
