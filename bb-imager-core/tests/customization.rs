use std::path::PathBuf;

use bb_config::config;
use bb_imager_core::customization::{FlashingCustomization, no_customization};
use bb_imager_core::img::BoardImage;
use bb_imager_persistence::{GuiConfiguration, SdSysconfCustomization};

mod common;

use common::local_image;

/// A remote SD image with the given init format.
fn remote_sd_image(flasher: config::Flasher, init_format: config::InitFormat) -> BoardImage {
    BoardImage::Remote {
        id: 1,
        name: "test-image".into(),
        init_format,
        flasher,
        info_text: None,
        file_name: "os.img.xz".into(),
    }
}

/// Both SD flashers are the same as far as customization goes; only the
/// bootfs archive differs.
const SD_FLASHERS: [config::Flasher; 2] =
    [config::Flasher::SdCard, config::Flasher::SdCardNoBootloader];

/// Returning `Some` for a customizable image skips the Customize page and
/// writes an empty config, so the user silently loses hostname, user, wifi
/// and SSH key.
///
/// The two formats are checked by separate guards, so it is possible to fix
/// or break one without touching the other.
#[test]
fn customizable_init_formats_reach_the_customization_page() {
    for flasher in SD_FLASHERS {
        for format in [config::InitFormat::Sysconf, config::InitFormat::CloudInit] {
            let img = remote_sd_image(flasher, format);
            assert!(
                no_customization(flasher, &img).is_none(),
                "{format:?} images must be customizable on {flasher:?}"
            );
        }
    }
}

/// The counterpart: formats we cannot write skip the page rather than
/// showing one that would do nothing.
#[test]
fn unwritable_init_formats_skip_the_customization_page() {
    for flasher in SD_FLASHERS {
        for format in [config::InitFormat::None, config::InitFormat::Armbian] {
            let img = remote_sd_image(flasher, format);
            assert!(
                matches!(
                    no_customization(flasher, &img),
                    Some(FlashingCustomization::NoneSd)
                ),
                "{format:?} images have no customization we can apply on {flasher:?}"
            );
        }
    }
}

#[test]
fn no_customization_covers_non_configurable_flashers() {
    let img = local_image(PathBuf::from("/tmp/os.img"), config::Flasher::SdCard);
    assert!(matches!(
        no_customization(config::Flasher::SdCard, &img),
        Some(FlashingCustomization::NoneSd)
    ));
    assert!(matches!(
        no_customization(config::Flasher::SdCardBootfs, &img),
        Some(FlashingCustomization::NoneSd)
    ));
    assert!(matches!(
        no_customization(config::Flasher::SdCardNoBootloader, &img),
        Some(FlashingCustomization::NoneSd)
    ));
    assert!(matches!(
        no_customization(config::Flasher::Msp430Usb, &img),
        Some(FlashingCustomization::Msp430)
    ));
    // BCF and MSPM0 have no customization of their own, so they skip the page.
    assert!(matches!(
        no_customization(config::Flasher::BeagleConnectFreedom, &img),
        Some(FlashingCustomization::Bcf)
    ));
    assert!(matches!(
        no_customization(config::Flasher::Mspm0, &img),
        Some(FlashingCustomization::Zepto)
    ));
}

#[test]
fn modifications_reports_only_what_gets_written() {
    // Nothing is applied for these, so the review page shows no list.
    for c in [
        FlashingCustomization::NoneSd,
        FlashingCustomization::Msp430,
        FlashingCustomization::Bcf,
        FlashingCustomization::Zepto,
    ] {
        assert!(c.modifications().is_empty());
    }

    let hostname = SdSysconfCustomization {
        hostname: Some("h".into()),
        ..Default::default()
    };
    assert_eq!(
        FlashingCustomization::LinuxSdCloudInit(hostname.clone()).modifications(),
        ["Hostname configured"].into()
    );

    // USB DHCP is sysconf-only: cloud-init has no such field to write.
    let dhcp = SdSysconfCustomization {
        usb_enable_dhcp: Some(true),
        ..hostname.clone()
    };
    assert_eq!(
        FlashingCustomization::LinuxSdSysconfig(dhcp.clone()).modifications(),
        ["Hostname configured", "USB DHCP enabled"].into()
    );
    assert_eq!(
        FlashingCustomization::LinuxSdCloudInit(dhcp).modifications(),
        ["Hostname configured"].into()
    );
}

#[test]
fn flashing_customization_new_selects_variant_by_flasher() {
    // A local image has init_format None, so SD falls through to NoneSd.
    let img = local_image(PathBuf::from("/tmp/os.img"), config::Flasher::SdCard);
    let cfg = GuiConfiguration::default();

    assert!(matches!(
        FlashingCustomization::new(config::Flasher::SdCard, &img, &cfg),
        FlashingCustomization::NoneSd
    ));
    assert!(matches!(
        FlashingCustomization::new(config::Flasher::SdCardNoBootloader, &img, &cfg),
        FlashingCustomization::NoneSd
    ));
    assert!(matches!(
        FlashingCustomization::new(config::Flasher::BeagleConnectFreedom, &img, &cfg),
        FlashingCustomization::Bcf
    ));
    assert!(matches!(
        FlashingCustomization::new(config::Flasher::Msp430Usb, &img, &cfg),
        FlashingCustomization::Msp430
    ));
    assert!(matches!(
        FlashingCustomization::new(config::Flasher::Mspm0, &img, &cfg),
        FlashingCustomization::Zepto
    ));
}

#[cfg(feature = "sd")]
#[test]
fn sd_customization_converts_to_flasher_configs_without_panicking() {
    use bb_imager_persistence::{SdCustomizationUser, SdCustomizationWifi};

    let base = SdSysconfCustomization {
        hostname: Some("beagle".into()),
        user: Some(SdCustomizationUser {
            username: "beagle".into(),
            password: "pw".into(),
        }),
        wifi: Some(SdCustomizationWifi {
            ssid: "net".into(),
            password: "pw".into(),
        }),
        ..Default::default()
    };
    let _ = FlashingCustomization::LinuxSdSysconfig(base.clone()).sd_customization();
    let _ = FlashingCustomization::LinuxSdCloudInit(base).sd_customization();
}
