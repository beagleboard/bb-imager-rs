use std::path::PathBuf;

use bb_config::config;
use bb_imager_core::customization::FlashingCustomization;
use bb_imager_persistence::{GuiConfiguration, SdSysconfCustomization};

mod common;

use common::local_image;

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
