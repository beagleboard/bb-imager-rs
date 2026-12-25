use std::path::PathBuf;

use bb_config::config;
use bb_imager_core::img::BoardImage;

/// A local image with no customization.
fn local_image(path: PathBuf, flasher: config::Flasher) -> BoardImage {
    BoardImage::Local {
        img: bb_flasher::LocalImage::new(path.into()),
        flasher,
        init_format: config::InitFormat::None,
    }
}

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
