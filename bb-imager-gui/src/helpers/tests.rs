use std::path::PathBuf;

use super::*;
use bb_imager_persistence::{SdCustomizationUser, SdSysconfCustomization};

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

#[test]
fn flashing_customization_round_trips_through_the_page_types() {
    let sysconf = SdSysconfCustomization {
        hostname: Some("beagle".into()),
        keymap: Some("us".into()),
        user: Some(SdCustomizationUser {
            username: "beagle".into(),
            password: "pw".into(),
        }),
        usb_enable_dhcp: Some(true),
        ..Default::default()
    };

    let orig = FlashingCustomization::LinuxSdSysconfig(sysconf);
    let page = customization_page(orig.clone());
    let back = flashing_customization(&page);

    match (orig, back) {
        (
            FlashingCustomization::LinuxSdSysconfig(before),
            FlashingCustomization::LinuxSdSysconfig(after),
        ) => {
            assert_eq!(before.hostname, after.hostname);
            assert_eq!(before.keymap, after.keymap);
            assert_eq!(before.usb_enable_dhcp, after.usb_enable_dhcp);
            assert_eq!(
                before.user.map(|u| u.username),
                after.user.map(|u| u.username)
            );
        }
        _ => panic!("variant should be preserved"),
    }

    // Cloud-init has no USB DHCP toggle to round-trip, so the field is left at
    // whatever the platform defaults to rather than being carried across.
    let cloudinit = FlashingCustomization::LinuxSdCloudInit(SdSysconfCustomization {
        hostname: Some("beagle".into()),
        ..Default::default()
    });
    let page = customization_page(cloudinit);
    match flashing_customization(&page) {
        FlashingCustomization::LinuxSdCloudInit(c) => {
            assert_eq!(c.hostname.as_deref(), Some("beagle"));
            assert_eq!(
                c.usb_enable_dhcp,
                SdSysconfCustomization::default().usb_enable_dhcp
            );
        }
        _ => panic!("variant should be preserved"),
    }
}

#[test]
fn dest_item_projects_a_row() {
    let dst = Destination::LocalFile(PathBuf::from("/tmp/os.img").into());
    let item = dest_item(&dst);

    assert_eq!(item.label.as_ref(), "Save To File");
    // LocalFile has no size, so no subtitle line.
    assert!(item.subtitle.is_none());
    assert_eq!(
        item.id.as_ref(),
        "/tmp/os.img",
        "a row is keyed by the destination's identifier"
    );
}

/// `SdCardNoBootloader` is an SD flasher in every respect except the bootfs
/// archive, so it must offer the same destinations and file types. These
/// matches end in a catch-all, so a missed variant panics at runtime rather
/// than failing to compile.
#[cfg(feature = "sd")]
#[test]
fn no_bootloader_flasher_behaves_like_sd_card() {
    assert_eq!(
        file_filter(config::Flasher::SdCardNoBootloader),
        file_filter(config::Flasher::SdCard)
    );
    // Enumeration hits the same catch-all; the call itself is the assertion.
    let _ = destinations(config::Flasher::SdCardNoBootloader, false, "".into());
}
