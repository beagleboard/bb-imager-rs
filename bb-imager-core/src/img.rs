use bb_config::config;
use bb_flasher::BBFlasherTarget;
#[cfg(feature = "sd")]
use bb_flasher::img::OsArchive;
use bb_flasher::img::OsImage;
use bb_helper::file_stream::ReaderFileStream;
use std::sync::LazyLock;
use std::{io, sync::Arc};
use tokio_util::task::AbortOnDropHandle;

type BmapFetch = Box<dyn FnOnce() -> Option<Box<str>> + Send>;

#[derive(Debug, Clone)]
pub struct Bmap(Arc<LazyLock<Option<Box<str>>, BmapFetch>>);

impl Bmap {
    pub fn new(url: url::Url, downloader: bb_downloader::Downloader) -> Self {
        let rt = tokio::runtime::Handle::current();
        Self(Arc::new(LazyLock::new(Box::new(move || {
            rt.block_on(async move { downloader.download(url).await })
                .and_then(std::fs::read_to_string)
                .map(Into::into)
                .ok()
        }))))
    }

    pub fn into_fn(self) -> impl FnOnce() -> io::Result<Box<str>> {
        move || {
            LazyLock::force(&self.0)
                .clone()
                .ok_or(io::Error::other("Failed to download bmap"))
        }
    }
}

#[derive(Debug, Clone)]
pub enum RemoteSource {
    File {
        path: Arc<std::path::Path>,
        size: u64,
    },
    Pipe {
        task: Arc<AbortOnDropHandle<io::Result<()>>>,
        rx: ReaderFileStream,
        size: u64,
    },
}

impl RemoteSource {
    pub fn from_img(
        img: &bb_imager_db::OsImage,
        downloader: bb_downloader::Downloader,
        flasher: bb_config::config::Flasher,
    ) -> Self {
        let size = if matches!(flasher, bb_config::config::Flasher::SdCardBootfs) {
            img.image_download_size
        } else {
            img.extract_size
        };

        Self::new(
            *img.url.clone(),
            img.image_download_sha256,
            size as u64,
            downloader,
        )
    }

    pub fn new(
        url: url::Url,
        sha256: [u8; 32],
        size: u64,
        downloader: bb_downloader::Downloader,
    ) -> Self {
        let rt = tokio::runtime::Handle::current();

        let cache = downloader.check_cache_from_sha(sha256);
        if let Some(path) = cache {
            tracing::info!("Found the remote image in cache");
            return Self::File {
                path: path.into(),
                size,
            };
        }

        tracing::info!("Remote image not found in cache. Downloading");
        let (tx_stream, rx) =
            bb_helper::file_stream::file_stream(crate::app::project_dirs().unwrap().cache_dir())
                .unwrap();

        let t: tokio::task::JoinHandle<io::Result<()>> = rt.spawn(async move {
            downloader
                .download_to_stream(url, sha256, tx_stream)
                .await
                .map_err(|e| {
                    let msg = format!("Error while downloading Os Image: {e}");
                    tracing::error!("{}", &msg);
                    io::Error::other(msg)
                })?;
            tracing::info!("Image download finished");
            Ok(())
        });

        Self::Pipe {
            task: Arc::new(AbortOnDropHandle::new(t)),
            rx,
            size,
        }
    }

    #[cfg(feature = "sd")]
    pub fn into_archive_fn(
        self,
        tx: Option<std::sync::mpsc::SyncSender<f32>>,
    ) -> impl FnOnce() -> io::Result<OsArchive> {
        move || match self {
            RemoteSource::File { path, .. } => OsArchive::from_path(&path, tx),
            RemoteSource::Pipe { task, rx, size } => OsArchive::from_piped(rx, task, size, tx),
        }
    }

    pub fn into_image_fn(self) -> impl FnOnce() -> io::Result<(OsImage, u64)> {
        move || match self {
            RemoteSource::File { path, size } => Ok((OsImage::from_path(&path)?, size)),
            RemoteSource::Pipe { task, rx, size } => {
                let img = OsImage::from_piped(rx, task, size)?;
                Ok((img, size))
            }
        }
    }
}

#[derive(Debug, Clone)]
pub enum SelectedImage {
    LocalImage(bb_flasher::LocalImage),
    RemoteImage(RemoteSource),
}

impl SelectedImage {
    #[cfg(feature = "sd")]
    pub fn into_archive_fn(
        self,
        tx: Option<std::sync::mpsc::SyncSender<f32>>,
    ) -> Box<dyn FnOnce() -> io::Result<OsArchive>> {
        match self {
            SelectedImage::LocalImage(x) => Box::new(x.into_archive_fn(tx)),
            SelectedImage::RemoteImage(x) => Box::new(x.into_archive_fn(tx)),
        }
    }

    pub fn into_image_fn(self) -> Box<dyn FnOnce() -> io::Result<(OsImage, u64)> + Send> {
        match self {
            SelectedImage::LocalImage(x) => Box::new(x.into_image_fn()),
            SelectedImage::RemoteImage(x) => Box::new(x.into_image_fn()),
        }
    }
}

impl From<RemoteSource> for SelectedImage {
    fn from(value: RemoteSource) -> Self {
        Self::RemoteImage(value)
    }
}

impl From<bb_flasher::LocalImage> for SelectedImage {
    fn from(value: bb_flasher::LocalImage) -> Self {
        Self::LocalImage(value)
    }
}

#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)]
pub enum BoardImage {
    Local {
        img: bb_flasher::LocalImage,
        flasher: config::Flasher,
        init_format: config::InitFormat,
    },
    /// A catalog image. Only what the pages render is kept; the download url,
    /// checksum, sizes and bmap are read back from the db by `flash`.
    Remote {
        id: i64,
        name: Box<str>,
        file_name: Box<str>,
        flasher: config::Flasher,
        init_format: config::InitFormat,
        info_text: Option<Arc<str>>,
    },
}

impl BoardImage {
    pub const fn flasher(&self) -> config::Flasher {
        match self {
            BoardImage::Local { flasher, .. } | BoardImage::Remote { flasher, .. } => *flasher,
        }
    }

    pub const fn init_format(&self) -> config::InitFormat {
        match self {
            BoardImage::Local { init_format, .. } | BoardImage::Remote { init_format, .. } => {
                *init_format
            }
        }
    }

    pub fn info_text(&self) -> Option<&str> {
        match self {
            BoardImage::Remote { info_text, .. } => info_text.as_deref(),
            BoardImage::Local { .. } => None,
        }
    }

    pub fn file_name(&self) -> Option<String> {
        match self {
            Self::Local { img, .. } => img.file_name().map(|x| x.to_string_lossy().to_string()),
            Self::Remote { file_name, .. } => Some(file_name.to_string()),
        }
    }
}

impl std::fmt::Display for BoardImage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BoardImage::Local { img, .. } => img.fmt(f),
            BoardImage::Remote { name, .. } => name.fmt(f),
        }
    }
}

pub const fn file_filter(flasher: config::Flasher) -> &'static [&'static str] {
    match flasher {
        #[cfg(feature = "sd")]
        config::Flasher::SdCard
        | config::Flasher::SdCardBootfs
        | config::Flasher::SdCardNoBootloader => bb_flasher::sd::Target::FILE_TYPES,
        #[cfg(feature = "bcf_cc1352p7")]
        config::Flasher::BeagleConnectFreedom => bb_flasher::bcf::cc1352p7::Target::FILE_TYPES,
        #[cfg(feature = "bcf_msp430")]
        config::Flasher::Msp430Usb => bb_flasher::bcf::msp430::Target::FILE_TYPES,
        #[cfg(any(feature = "zepto_uart", feature = "zepto_i2c"))]
        config::Flasher::Mspm0 => bb_flasher::mspm0::Target::FILE_TYPES,
        _ => unimplemented!(),
    }
}
