use std::io;
use std::{path::PathBuf, sync::LazyLock};

use crate::img::RemoteSource;
use crate::{BBImagerMessage, PACKAGE_QUALIFIER};
use bb_config::config;
#[cfg(feature = "sd")]
use bb_flasher::img::OsArchive;
use bb_flasher::img::OsImage;
use bb_flasher::{BBFlasherTarget, Destination, DownloadFlashingStatus};
use bb_helper::fmt::pretty_bytes;
use std::sync::{Arc, mpsc};
use url::Url;

#[cfg(test)]
mod tests;

#[derive(Debug)]
pub(crate) struct SelectedBoard {
    pub(crate) id: i64,
    pub(crate) flasher: bb_config::config::Flasher,
    pub(crate) instructions: Option<Box<str>>,
    pub(crate) name: Box<str>,
}

impl From<bb_imager_gui_ui::board_selection::BoardDetails> for SelectedBoard {
    fn from(value: bb_imager_gui_ui::board_selection::BoardDetails) -> Self {
        Self {
            id: value.id,
            flasher: value.flasher,
            instructions: value.instructions,
            name: value.name,
        }
    }
}

#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)]
pub(crate) enum BoardImage {
    Local {
        img: bb_flasher::LocalImage,
        flasher: config::Flasher,
        init_format: config::InitFormat,
    },
    /// A catalog image. Only what the pages render is kept; the download url,
    /// checksum, sizes and bmap are read back from the db by [`flash`].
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
    pub(crate) const fn flasher(&self) -> config::Flasher {
        match self {
            BoardImage::Local { flasher, .. } | BoardImage::Remote { flasher, .. } => *flasher,
        }
    }

    pub(crate) const fn init_format(&self) -> config::InitFormat {
        match self {
            BoardImage::Local { init_format, .. } | BoardImage::Remote { init_format, .. } => {
                *init_format
            }
        }
    }

    pub(crate) fn info_text(&self) -> Option<&str> {
        match self {
            BoardImage::Remote { info_text, .. } => info_text.as_deref(),
            BoardImage::Local { .. } => None,
        }
    }

    pub(crate) fn file_name(&self) -> Option<String> {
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

impl From<bb_imager_gui_ui::image_selection::ImageDetails> for BoardImage {
    fn from(value: bb_imager_gui_ui::image_selection::ImageDetails) -> Self {
        match value {
            bb_imager_gui_ui::image_selection::ImageDetails::Local {
                flasher,
                path,
                init_format,
                ..
            } => Self::Local {
                img: bb_flasher::LocalImage::new(path),
                flasher,
                init_format,
            },
            bb_imager_gui_ui::image_selection::ImageDetails::Remote {
                id,
                title,
                file_name,
                flasher,
                init_format,
                info_text,
                ..
            } => Self::Remote {
                id,
                name: title,
                file_name,
                flasher,
                init_format,
                info_text,
            },
        }
    }
}

/// IANA zone names from the tz database, sorted in byte order.
///
/// Built once: on Linux, listing the database walks the system zoneinfo
/// directory. jiff hands out owned names; each is leaked exactly once here
/// (it would live in this static for the whole run anyway) so the table can be
/// `&'static str`, like [`bb_flasher::sd::KEYMAP_LAYOUTS`].
pub(crate) fn timezones() -> &'static [&'static str] {
    static TIMEZONES: LazyLock<Box<[&'static str]>> = LazyLock::new(|| {
        let mut tzs: Vec<&'static str> = jiff::tz::db()
            .available()
            .map(|name| &*Box::leak(Box::<str>::from(name.as_str())))
            .collect();
        tzs.sort_unstable();
        tzs.into_boxed_slice()
    });
    &TIMEZONES
}

/// Resolve a zone name to its entry in [`timezones`].
///
/// Customization carries zones as `&'static str` borrowed from the table, while
/// the persisted config stores a plain `String`. Returns `None` for a name the
/// database does not know, which a hand-edited config file can contain.
pub(crate) fn timezone(name: &str) -> Option<&'static str> {
    let tzs = timezones();
    tzs.binary_search(&name).ok().map(|i| tzs[i])
}

pub(crate) fn system_timezone() -> Option<&'static str> {
    // `iana_name()` is `None` when `/etc/localtime` is a plain copy rather than
    // a symlink; iana-time-zone could not name it either.
    static SYSTEM_TIMEZONE: LazyLock<Option<&'static str>> =
        LazyLock::new(|| timezone(jiff::tz::TimeZone::try_system().ok()?.iana_name()?));
    *SYSTEM_TIMEZONE
}

pub(crate) fn system_keymap() -> &'static str {
    static SYSTEM_KEYMAP: LazyLock<Option<&'static str>> = LazyLock::new(|| {
        let lang = whoami::lang_prefs().ok()?.message_langs().next()?;
        let lang_str = lang.to_string();

        let base = lang_str.split('.').next().unwrap_or(&lang_str);
        let mut parts = base.split(['-', '_', '/']);

        parts.next();
        if let Some(region) = parts.next() {
            let region = region.split('@').next().unwrap_or(region).trim();
            if !region.is_empty()
                && let Some(&canon) = bb_flasher::sd::KEYMAP_LAYOUTS
                    .iter()
                    .find(|k| k.eq_ignore_ascii_case(region))
            {
                return Some(canon);
            }
        }

        None
    });
    (*SYSTEM_KEYMAP).unwrap_or("us")
}

/// Username to pre-fill the customization page with.
///
/// Falls back to "beagle" rather than an empty name: an empty username is not a
/// valid account, and nothing downstream rejects one, so it would be written to
/// the image as-is.
pub(crate) fn default_user() -> &'static str {
    static USER: LazyLock<Option<String>> = LazyLock::new(|| whoami::username().ok());

    match &*USER {
        Some(x) => x,
        None => "beagle",
    }
}

#[derive(Debug, Clone)]
pub(crate) enum SelectedImage {
    LocalImage(bb_flasher::LocalImage),
    RemoteImage(RemoteSource),
}

impl SelectedImage {
    #[cfg(feature = "sd")]
    fn into_archive_fn(
        self,
        tx: Option<mpsc::SyncSender<f32>>,
    ) -> Box<dyn FnOnce() -> io::Result<OsArchive>> {
        match self {
            SelectedImage::LocalImage(x) => Box::new(x.into_archive_fn(tx)),
            SelectedImage::RemoteImage(x) => Box::new(x.into_archive_fn(tx)),
        }
    }

    fn into_image_fn(self) -> Box<dyn FnOnce() -> io::Result<(OsImage, u64)> + Send> {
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

/// Flash every destination, reporting each one's progress on `chan`, tagged with its index in
/// `dsts`.
///
/// A remote image is downloaded once, with every destination streaming from the same download.
/// Its download details are looked up in `db` here rather than carried through the pages.
///
/// Returns each destination that failed, with its error. If the image cannot be opened, every
/// destination fails with that error.
#[expect(clippy::too_many_arguments)]
pub(crate) async fn flash(
    board: i64,
    img: BoardImage,
    customization: FlashingCustomization,
    dsts: Box<[Destination]>,
    db: bb_imager_db::Db,
    downloader: bb_downloader::Downloader,
    chan: mpsc::SyncSender<(usize, DownloadFlashingStatus)>,
    cancel_sync: bb_helper::cancel::CancellationToken,
) -> Vec<(Destination, Box<str>)> {
    let flasher = img.flasher();

    let opened = async {
        // Every SD flash is handed the board's archive; only images that carry no bootloader of
        // their own may have it written over their boot partition.
        #[cfg(feature = "sd")]
        let bootfs = if flasher == config::Flasher::SdCardNoBootloader {
            let db = db.clone();
            let downloader = downloader.clone();
            let bootfs = blocking_future(move || {
                let bootfs = db
                    .board_by_id(board)?
                    .bootfs
                    .ok_or(anyhow::anyhow!("No bootloader available for this board"))?;
                Ok::<_, anyhow::Error>(RemoteSource::new(
                    bootfs.url,
                    bootfs.image_download_sha256,
                    bootfs.image_download_size,
                    downloader,
                ))
            })
            .await?;
            Some(bootfs)
        } else {
            None
        };

        let (img, bmap) = match img {
            BoardImage::Local { img, .. } => (SelectedImage::from(img), None),
            BoardImage::Remote { id, .. } => {
                blocking_future(move || {
                    let image = db.os_image_by_id(id)?;
                    let img = RemoteSource::from_img(&image, downloader.clone(), flasher);
                    #[cfg(feature = "sd")]
                    let bmap = image
                        .bmap
                        .map(|url| crate::img::Bmap::new(*url, downloader));
                    #[cfg(not(feature = "sd"))]
                    let bmap = None;

                    Ok::<(_, _), bb_imager_db::Error>((img.into(), bmap))
                })
                .await?
            }
        };

        Ok::<_, anyhow::Error>((bootfs, img, bmap))
    }
    .await;

    let (bootfs, img, bmap) = match opened {
        Ok(x) => x,
        Err(e) => {
            tracing::error!("Failed to open the image: {e:#?}");
            let e: Box<str> = e.to_string().into();
            return dsts.into_iter().map(|d| (d, e.clone())).collect();
        }
    };
    #[cfg(not(feature = "sd"))]
    let _: Option<()> = bmap;

    let mut set = tokio::task::JoinSet::new();
    for (i, dst) in dsts.into_iter().enumerate() {
        let (tx, rx) = mpsc::sync_channel(2);
        let chan = chan.clone();
        // Tags this destination's progress; ends once its flash drops `tx`.
        tokio::task::spawn_blocking(move || {
            while let Ok(x) = rx.recv() {
                let _ = chan.try_send((i, x));
            }
        });

        let img = img.clone();
        let customization = customization.clone();
        let bootfs = bootfs.clone();
        let bmap = bmap.clone();
        let cancel_sync = cancel_sync.clone();

        set.spawn_blocking(move || {
            let res = flash_inner(
                img,
                customization,
                dst.clone(),
                flasher,
                bootfs,
                bmap,
                tx,
                cancel_sync,
            );
            (dst, res)
        });
    }

    let mut failures = Vec::new();

    while let Some(res) = set.join_next().await {
        let (d, res) = res.unwrap();
        if let Err(e) = res {
            tracing::error!("Flashing {} failed with error: {e:#?}", d.label());
            failures.push((d, e.to_string().into()));
        }
    }

    failures
}

#[expect(clippy::too_many_arguments)]
fn flash_inner(
    img: SelectedImage,
    customization: FlashingCustomization,
    dst: Destination,
    flasher: config::Flasher,
    bootfs: Option<RemoteSource>,
    bmap: Option<crate::img::Bmap>,
    chan: mpsc::SyncSender<DownloadFlashingStatus>,
    cancel_sync: bb_helper::cancel::CancellationToken,
) -> anyhow::Result<()> {
    match (img, customization, dst) {
        #[cfg(feature = "sd")]
        (img, customization, Destination::LocalFile(f))
            if matches!(
                flasher,
                config::Flasher::SdCard | config::Flasher::SdCardNoBootloader
            ) =>
        {
            bb_flasher::sd::Flasher::with_file_dest(
                img.into_image_fn(),
                bootfs.map(|x| x.into_archive_fn(None)),
                bmap.map(|x| x.into_fn()),
                f.into(),
                customization.sd_customization(),
            )
            .flash(Some(chan), Some(cancel_sync))
            .map_err(Into::into)
        }
        #[cfg(feature = "sd")]
        (img, customization, Destination::SdCard(t))
            if matches!(
                flasher,
                config::Flasher::SdCard | config::Flasher::SdCardNoBootloader
            ) =>
        {
            bb_flasher::sd::Flasher::new(
                img.into_image_fn(),
                bootfs.map(|x| x.into_archive_fn(None)),
                bmap.map(|x| x.into_fn()),
                t,
                customization.sd_customization(),
                // TODO: Impl properly
                false,
            )
            .flash(Some(chan), Some(cancel_sync))
            .map_err(Into::into)
        }
        #[cfg(feature = "sd")]
        (img, _, Destination::SdCard(t)) if flasher == config::Flasher::SdCardBootfs => {
            let (tx, rx) = std::sync::mpsc::sync_channel(4);
            std::thread::spawn(move || {
                while let Ok(msg) = rx.recv() {
                    let _ = chan.try_send(DownloadFlashingStatus::Writing(msg));
                }
            });
            bb_flasher::sd::UpdateBootFlasher::new(
                img.into_archive_fn(Some(tx)),
                t,
                Some(cancel_sync),
            )
            .flash()
            .map_err(Into::into)
        }
        #[cfg(feature = "sd")]
        (img, _, Destination::LocalFile(t)) if flasher == config::Flasher::SdCardBootfs => {
            let (tx, rx) = std::sync::mpsc::sync_channel(4);
            std::thread::spawn(move || {
                while let Ok(msg) = rx.recv() {
                    let _ = chan.try_send(DownloadFlashingStatus::Writing(msg));
                }
            });
            bb_flasher::sd::UpdateBootFlasher::with_file_dest(
                img.into_archive_fn(Some(tx)),
                t.into(),
                Some(cancel_sync),
            )
            .flash()
            .map_err(Into::into)
        }
        #[cfg(feature = "bcf_cc1352p7")]
        (img, FlashingCustomization::Bcf, Destination::BeagleConnectFreedom(t)) => {
            bb_flasher::bcf::cc1352p7::Flasher::new(img.into_image_fn(), t, true, Some(cancel_sync))
                .flash(Some(chan))
                .map_err(Into::into)
        }
        #[cfg(feature = "bcf_msp430")]
        (img, FlashingCustomization::Msp430, Destination::Msp430(t)) => {
            bb_flasher::bcf::msp430::Flasher::new(img.into_image_fn(), t)
                .flash(Some(chan))
                .map_err(Into::into)
        }
        #[cfg(any(feature = "zepto_uart", feature = "zepto_i2c"))]
        (img, FlashingCustomization::Zepto, Destination::Mspm0(t)) => {
            bb_flasher::mspm0::Flasher::no_prep(img.into_image_fn(), t, true, Some(cancel_sync))
                .flash(Some(chan))
                .map_err(Into::into)
        }
        (img, _, Destination::LocalFile(t)) => {
            let cb = img.into_image_fn();
            let (img, size) = cb()?;
            let mut dest = std::fs::File::create(t)?;

            let (tx, rx) = mpsc::sync_channel(4);
            std::thread::spawn(move || {
                while let Ok(msg) = rx.recv() {
                    let _ = chan.try_send(DownloadFlashingStatus::Writing(msg));
                }
            });

            let mut img_reader =
                bb_helper::reader_progress::ReaderWithProgress::new(img, size, Some(tx));

            std::io::copy(&mut img_reader, &mut dest)?;
            dest.sync_all().map_err(Into::into)
        }
        _ => unimplemented!(),
    }
}

pub(crate) fn destinations(
    flasher: config::Flasher,
    filter: bool,
    search: Arc<str>,
) -> Box<[Destination]> {
    let filter_func = move |t: &Destination| {
        search.is_empty() || t.to_string().to_lowercase().contains(search.as_ref())
    };

    match flasher {
        #[cfg(feature = "sd")]
        config::Flasher::SdCard
        | config::Flasher::SdCardBootfs
        | config::Flasher::SdCardNoBootloader => bb_flasher::sd::Target::destinations(filter)
            .map(Destination::SdCard)
            .filter(filter_func)
            .collect(),
        #[cfg(feature = "bcf_cc1352p7")]
        config::Flasher::BeagleConnectFreedom => {
            bb_flasher::bcf::cc1352p7::Target::destinations(filter)
                .map(Destination::BeagleConnectFreedom)
                .filter(filter_func)
                .collect()
        }
        #[cfg(feature = "bcf_msp430")]
        config::Flasher::Msp430Usb => bb_flasher::bcf::msp430::Target::destinations(filter)
            .map(Destination::Msp430)
            .filter(filter_func)
            .collect(),
        #[cfg(any(feature = "zepto_uart", feature = "zepto_i2c"))]
        config::Flasher::Mspm0 => bb_flasher::mspm0::Target::destinations(filter)
            .map(Destination::Mspm0)
            .filter(filter_func)
            .collect(),
        _ => unimplemented!(),
    }
}

/// SD cards that can be formatted, matching `search` like [`destinations`].
#[cfg(feature = "sd")]
pub(crate) fn format_destinations(filter: bool, search: Arc<str>) -> Box<[bb_flasher::sd::Target]> {
    bb_flasher::sd::Target::destinations(filter)
        .filter(|t| search.is_empty() || t.to_string().to_lowercase().contains(search.as_ref()))
        .collect()
}

pub(crate) fn file_filter(flasher: config::Flasher) -> &'static [&'static str] {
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

pub(crate) const fn flasher_supported(flasher: config::Flasher) -> bool {
    match flasher {
        #[cfg(feature = "sd")]
        config::Flasher::SdCard
        | config::Flasher::SdCardBootfs
        | config::Flasher::SdCardNoBootloader => true,
        #[cfg(feature = "bcf_cc1352p7")]
        config::Flasher::BeagleConnectFreedom => true,
        #[cfg(feature = "bcf_msp430")]
        config::Flasher::Msp430Usb => true,
        #[cfg(any(feature = "zepto_uart", feature = "zepto_i2c"))]
        config::Flasher::Mspm0 => true,
        _ => false,
    }
}

#[derive(Clone, Debug)]
pub(crate) enum FlashingCustomization {
    NoneSd,
    LinuxSdSysconfig(bb_imager_persistence::SdSysconfCustomization),
    LinuxSdCloudInit(bb_imager_persistence::SdSysconfCustomization),
    Bcf,
    Msp430,
    Zepto,
}

impl FlashingCustomization {
    pub(crate) fn new(
        flasher: config::Flasher,
        img: &BoardImage,
        app_config: &bb_imager_persistence::GuiConfiguration,
    ) -> Self {
        match flasher {
            config::Flasher::SdCard | config::Flasher::SdCardNoBootloader
                if img.init_format() == config::InitFormat::Sysconf =>
            {
                Self::LinuxSdSysconfig(app_config.sd_customization.sysconf.clone())
            }
            config::Flasher::SdCard | config::Flasher::SdCardNoBootloader
                if img.init_format() == config::InitFormat::CloudInit =>
            {
                Self::LinuxSdCloudInit(app_config.sd_customization.sysconf.clone())
            }
            config::Flasher::SdCard
            | config::Flasher::SdCardBootfs
            | config::Flasher::SdCardNoBootloader => Self::NoneSd,
            config::Flasher::BeagleConnectFreedom => Self::Bcf,
            config::Flasher::Msp430Usb => Self::Msp430,
            config::Flasher::Mspm0 => Self::Zepto,
            _ => unimplemented!(),
        }
    }

    /// What this customization will change on the flashed image.
    pub(crate) fn modifications(&self) -> Box<[&'static str]> {
        match self {
            Self::LinuxSdSysconfig(x) => {
                let mut ans = sd_modifications_common(x);
                if x.usb_enable_dhcp == Some(true) {
                    ans.push("USB DHCP enabled");
                }

                ans.into()
            }
            Self::LinuxSdCloudInit(x) => sd_modifications_common(x).into(),
            // Nothing is written for these, so there is nothing to report.
            Self::NoneSd | Self::Msp430 | Self::Bcf | Self::Zepto => Box::default(),
        }
    }

    #[cfg(feature = "sd")]
    fn sd_customization(self) -> bb_flasher::sd::FlashingSdLinuxConfig {
        match self {
            FlashingCustomization::LinuxSdSysconfig(c) => {
                bb_flasher::sd::FlashingSdLinuxConfig::sysconfig(
                    c.hostname.as_deref(),
                    c.timezone.as_deref(),
                    c.keymap.as_deref(),
                    c.user
                        .as_ref()
                        .map(|x| (x.username.as_ref(), x.password.as_ref())),
                    c.wifi
                        .as_ref()
                        .map(|x| (x.ssid.as_ref(), x.password.as_ref())),
                    c.ssh.as_deref(),
                    c.usb_enable_dhcp,
                )
            }
            FlashingCustomization::LinuxSdCloudInit(c) => {
                bb_flasher::sd::FlashingSdLinuxConfig::cloud_init(
                    c.hostname.as_deref(),
                    c.timezone.as_deref(),
                    c.keymap.as_deref(),
                    c.user
                        .as_ref()
                        .map(|x| (x.username.as_ref(), x.password.as_ref())),
                    c.wifi
                        .as_ref()
                        .map(|x| (x.ssid.as_ref(), x.password.as_ref())),
                    c.ssh.as_deref(),
                )
            }
            FlashingCustomization::NoneSd => bb_flasher::sd::FlashingSdLinuxConfig::none(),
            FlashingCustomization::Bcf
            | FlashingCustomization::Msp430
            | FlashingCustomization::Zepto => unreachable!(),
        }
    }
}

/// Persisted values back into the page's `&'static str` tables; unknown
/// timezone/keymap names read as unset.
fn cloud_init_page(
    value: bb_imager_persistence::SdSysconfCustomization,
) -> bb_imager_gui_ui::configuration::CloudInit {
    bb_imager_gui_ui::configuration::CloudInit {
        hostname: value.hostname,
        timezone: value.timezone.as_deref().and_then(timezone),
        keymap: value
            .keymap
            .as_deref()
            .and_then(crate::constants::keymap_layout),
        user: value.user.map(|u| (u.username, u.password)),
        wifi: value.wifi.map(|w| (w.ssid, w.password)),
        ssh: value.ssh.unwrap_or_default(),
    }
}

fn cloud_init_persisted(
    value: &bb_imager_gui_ui::configuration::CloudInit,
) -> bb_imager_persistence::SdSysconfCustomization {
    bb_imager_persistence::SdSysconfCustomization {
        hostname: value.hostname.clone(),
        timezone: value.timezone.map(Into::into),
        keymap: value.keymap.map(Into::into),
        user: value.user.clone().map(|(username, password)| {
            bb_imager_persistence::SdCustomizationUser { username, password }
        }),
        wifi: value
            .wifi
            .clone()
            .map(|(ssid, password)| bb_imager_persistence::SdCustomizationWifi { ssid, password }),
        // An unset SSH key is the empty string in the page, but absent here.
        ssh: (!value.ssh.is_empty()).then(|| value.ssh.clone()),
        // Cloud-init has no USB DHCP toggle, so that field keeps the platform default.
        ..Default::default()
    }
}

impl From<&bb_imager_gui_ui::configuration::Customization> for FlashingCustomization {
    fn from(value: &bb_imager_gui_ui::configuration::Customization) -> Self {
        match value {
            bb_imager_gui_ui::configuration::Customization::SysConfig(x) => {
                Self::LinuxSdSysconfig(bb_imager_persistence::SdSysconfCustomization {
                    usb_enable_dhcp: Some(x.usb_enable_dhcp),
                    ..cloud_init_persisted(&x.common)
                })
            }
            bb_imager_gui_ui::configuration::Customization::CloudInit(x) => {
                Self::LinuxSdCloudInit(cloud_init_persisted(x))
            }
        }
    }
}

impl From<FlashingCustomization> for bb_imager_gui_ui::configuration::Customization {
    fn from(value: FlashingCustomization) -> Self {
        match value {
            FlashingCustomization::LinuxSdSysconfig(x) => {
                Self::SysConfig(bb_imager_gui_ui::configuration::SysConfig {
                    usb_enable_dhcp: x.usb_enable_dhcp.unwrap_or_default(),
                    common: cloud_init_page(x),
                })
            }
            FlashingCustomization::LinuxSdCloudInit(x) => Self::CloudInit(cloud_init_page(x)),
            // [`no_customization`] answers `Some` for these, so the Customize
            // page is skipped entirely and never has to render them.
            FlashingCustomization::NoneSd
            | FlashingCustomization::Bcf
            | FlashingCustomization::Msp430
            | FlashingCustomization::Zepto => panic!("No customization"),
        }
    }
}

/// One row of the destination list, as the page renders it.
pub(crate) fn dest_item(
    value: &Destination,
) -> bb_imager_gui_ui::destination_selection::DestinationItem {
    bb_imager_gui_ui::destination_selection::DestinationItem {
        id: value.identifier().into(),
        label: value.to_string().into(),
        subtitle: value.size().map(pretty_bytes),
    }
}

#[cfg(target_os = "linux")]
async fn show_notification_xdg_portal(body: &str) -> ashpd::Result<()> {
    let proxy = ashpd::desktop::notification::NotificationProxy::new().await?;

    let app_id = "org.beagleboard.imagingutility";
    proxy
        .add_notification(
            app_id,
            ashpd::desktop::notification::Notification::new("BeagleBoard Imager").body(body),
        )
        .await
}

pub(crate) async fn show_notification(body: String) -> anyhow::Result<()> {
    #[cfg(target_os = "linux")]
    if show_notification_xdg_portal(&body).await.is_ok() {
        return Ok(());
    }

    #[cfg(feature = "notify-rust")]
    if tokio::task::spawn_blocking(move || {
        notify_rust::Notification::new()
            .appname("BeagleBoard Imager")
            .body(&body)
            .finalize()
            .show()
    })
    .await
    .unwrap()
    .is_ok()
    {
        return Ok(());
    };

    Err(anyhow::anyhow!("Failed to send notification"))
}

pub(crate) fn project_dirs() -> Option<directories::ProjectDirs> {
    directories::ProjectDirs::from(
        crate::constants::PACKAGE_QUALIFIER.0,
        crate::constants::PACKAGE_QUALIFIER.1,
        crate::constants::PACKAGE_QUALIFIER.2,
    )
}

pub(crate) fn config_path() -> Option<PathBuf> {
    Some(project_dirs()?.config_local_dir().join("config.json"))
}

pub(crate) fn log_file_path() -> PathBuf {
    let dirs = project_dirs().unwrap();
    dirs.cache_dir().with_file_name(format!(
        "{}.{}.{}.log",
        PACKAGE_QUALIFIER.0, PACKAGE_QUALIFIER.1, PACKAGE_QUALIFIER.2
    ))
}

/// The session log, for the fail pages. On error, a line saying why it could not be read.
pub(crate) async fn read_logs() -> Box<str> {
    let path = log_file_path();
    tokio::fs::read(&path).await.map_or_else(
        |e| {
            tracing::warn!("Failed to read logs at {}: {e}", path.display());
            format!("Failed to read the log file {}: {e}", path.display()).into()
        },
        |x| String::from_utf8_lossy(&x).into(),
    )
}

/// Return customization enum variant for cases where no customization is present
pub(crate) fn no_customization(
    flasher: config::Flasher,
    img: &BoardImage,
) -> Option<FlashingCustomization> {
    match flasher {
        config::Flasher::SdCard | config::Flasher::SdCardNoBootloader
            if img.init_format() == config::InitFormat::Sysconf
                || img.init_format() == config::InitFormat::CloudInit =>
        {
            None
        }
        config::Flasher::SdCard
        | config::Flasher::SdCardBootfs
        | config::Flasher::SdCardNoBootloader => Some(FlashingCustomization::NoneSd),
        config::Flasher::Msp430Usb => Some(FlashingCustomization::Msp430),
        config::Flasher::BeagleConnectFreedom => Some(FlashingCustomization::Bcf),
        config::Flasher::Mspm0 => Some(FlashingCustomization::Zepto),
        _ => None,
    }
}

pub(crate) fn normalize_file_dest(name: &str) -> String {
    const SUFFIX: [&str; 2] = [".zip", ".xz"];

    for s in SUFFIX {
        if let Some(stripped) = name.strip_suffix(s) {
            return stripped.to_string();
        }
    }

    name.to_string()
}

/// Convert db image rows into image-selection page rows.
pub(crate) fn image_items(
    imgs: Vec<bb_imager_db::ImageItem>,
) -> Vec<bb_imager_gui_ui::image_selection::ImageItem> {
    use bb_imager_gui_ui::image_selection::{ImageId, ImageItem};

    imgs.into_iter()
        .map(|x| ImageItem {
            id: match x.id {
                bb_imager_db::ImageId::OsImage(id) => ImageId::OsImage(id),
                bb_imager_db::ImageId::OsSublist(s) => ImageId::OsSublist(s),
            },
            icon: x.icon,
            label: x.label,
        })
        .collect()
}

pub(crate) fn fetch_images(
    downloader: &bb_downloader::Downloader,
    iter: impl IntoIterator<Item = Arc<Url>>,
) -> iced::Task<BBImagerMessage> {
    let tasks = iter.into_iter().map(|icon| {
        let downloader = downloader.clone();
        let key = icon.clone();
        // The downloader takes an owned `Url` (reqwest's `IntoUrl`), so this one
        // clone stays; the cache key is shared rather than cloned.
        let target = Url::clone(&icon);
        iced::Task::perform(
            async move { downloader.download(target).await },
            move |p| match p {
                Ok(p) => BBImagerMessage::UiState(bb_imager_gui_ui::Message::ResolveImage(key, p)),
                Err(_) => {
                    tracing::warn!("Failed to fetch image {}", icon);
                    BBImagerMessage::Null
                }
            },
        )
    });

    iced::Task::batch(tasks)
}

pub(crate) fn fetch_remote_subitems(
    items: impl IntoIterator<Item = (i64, Url)>,
    downloader: bb_downloader::Downloader,
) -> iced::Task<BBImagerMessage> {
    let temp = items.into_iter().map(move |(id, url)| {
        let url_clone = url.clone();
        let dl = downloader.clone();
        iced::Task::perform(
            async move { dl.download_json_no_cache(url_clone).await },
            move |x| match x {
                Ok(json) => BBImagerMessage::ResolveRemoteSubitemItem {
                    item: json,
                    target: id,
                },
                Err(e) => {
                    tracing::error!("Failed to get remote item {}: {e}", url.as_str());
                    BBImagerMessage::Null
                }
            },
        )
    });

    iced::Task::batch(temp)
}

pub(crate) fn sd_modifications_common(
    x: &bb_imager_persistence::SdSysconfCustomization,
) -> Vec<&'static str> {
    let mut ans = Vec::with_capacity(6);

    if x.user.is_some() {
        ans.push("User account configured");
    }
    if x.wifi.is_some() {
        ans.push("Wifi configured");
    }
    if x.hostname.is_some() {
        ans.push("Hostname configured");
    }
    if x.keymap.is_some() {
        ans.push("Keymap configured");
    }
    if x.timezone.is_some() {
        ans.push("Timezone configured");
    }
    if x.ssh.is_some() {
        ans.push("SSH Key configured");
    }

    ans
}

pub(crate) async fn blocking_future<F, T>(f: F) -> T
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    tokio::task::spawn_blocking(f).await.unwrap()
}

pub(crate) fn sd_card_label(x: &bb_flasher::sd::Target) -> Box<str> {
    format!("{} ({})", x, pretty_bytes(x.size())).into()
}
