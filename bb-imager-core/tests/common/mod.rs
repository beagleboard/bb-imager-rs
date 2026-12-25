use std::path::PathBuf;

use bb_config::config;
use bb_imager_core::img::BoardImage;

/// A local image with no customization.
pub fn local_image(path: PathBuf, flasher: config::Flasher) -> BoardImage {
    BoardImage::Local {
        img: bb_flasher::LocalImage::new(path.into()),
        flasher,
        init_format: config::InitFormat::None,
    }
}
