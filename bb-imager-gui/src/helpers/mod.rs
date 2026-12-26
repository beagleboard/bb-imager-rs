use crate::BBImagerMessage;
use bb_config::config;
use bb_flasher::{BBFlasherTarget, Destination};
use bb_helper::fmt::pretty_bytes;
use bb_imager_core::customization::FlashingCustomization;
use bb_imager_core::img::BoardImage;
use std::sync::Arc;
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

/// The picked image as the flash path needs it.
pub(crate) fn board_image(value: bb_imager_gui_ui::image_selection::ImageDetails) -> BoardImage {
    match value {
        bb_imager_gui_ui::image_selection::ImageDetails::Local {
            flasher,
            path,
            init_format,
            ..
        } => BoardImage::Local {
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
        } => BoardImage::Remote {
            id,
            name: title,
            file_name,
            flasher,
            init_format,
            info_text,
        },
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

/// Persisted values back into the page's `&'static str` tables; unknown
/// timezone/keymap names read as unset.
fn cloud_init_page(
    value: bb_imager_persistence::SdSysconfCustomization,
) -> bb_imager_gui_ui::configuration::CloudInit {
    bb_imager_gui_ui::configuration::CloudInit {
        hostname: value.hostname,
        timezone: value
            .timezone
            .as_deref()
            .and_then(bb_imager_core::locale::timezone),
        keymap: value
            .keymap
            .as_deref()
            .and_then(bb_flasher::sd::keymap_layout),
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

/// The Customize page's state as what gets written to the image.
pub(crate) fn flashing_customization(
    value: &bb_imager_gui_ui::configuration::Customization,
) -> FlashingCustomization {
    match value {
        bb_imager_gui_ui::configuration::Customization::SysConfig(x) => {
            FlashingCustomization::LinuxSdSysconfig(bb_imager_persistence::SdSysconfCustomization {
                usb_enable_dhcp: Some(x.usb_enable_dhcp),
                ..cloud_init_persisted(&x.common)
            })
        }
        bb_imager_gui_ui::configuration::Customization::CloudInit(x) => {
            FlashingCustomization::LinuxSdCloudInit(cloud_init_persisted(x))
        }
    }
}

/// What gets written to the image, as the Customize page shows it.
pub(crate) fn customization_page(
    value: FlashingCustomization,
) -> bb_imager_gui_ui::configuration::Customization {
    use bb_imager_gui_ui::configuration::Customization;

    match value {
        FlashingCustomization::LinuxSdSysconfig(x) => {
            Customization::SysConfig(bb_imager_gui_ui::configuration::SysConfig {
                usb_enable_dhcp: x.usb_enable_dhcp.unwrap_or_default(),
                common: cloud_init_page(x),
            })
        }
        FlashingCustomization::LinuxSdCloudInit(x) => Customization::CloudInit(cloud_init_page(x)),
        // [`no_customization`] answers `Some` for these, so the Customize
        // page is skipped entirely and never has to render them.
        FlashingCustomization::NoneSd
        | FlashingCustomization::Bcf
        | FlashingCustomization::Msp430
        | FlashingCustomization::Zepto => panic!("No customization"),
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
