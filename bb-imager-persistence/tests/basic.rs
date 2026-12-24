use bb_imager_persistence::*;

#[test]
fn sysconf_default_usb_dhcp_is_platform_specific() {
    let default = SdSysconfCustomization::default();
    if cfg!(target_os = "macos") {
        assert_eq!(default.usb_enable_dhcp, Some(true));
    } else {
        assert_eq!(default.usb_enable_dhcp, None);
    }
}

#[test]
fn gui_configuration_round_trips_through_json() {
    let gui = GuiConfiguration {
        sd_customization: SdCustomization {
            sysconf: SdSysconfCustomization {
                hostname: Some("host".into()),
                ..Default::default()
            },
        },
        udev_notice_shown: true,
    };

    let json = serde_json::to_string(&gui).unwrap();
    let back: GuiConfiguration = serde_json::from_str(&json).unwrap();

    assert_eq!(
        back.sd_customization.sysconf.hostname.as_deref(),
        Some("host")
    );
    assert!(back.udev_notice_shown);
}

#[test]
fn udev_notice_shown_defaults_to_false() {
    // A config written before the field existed must load as "not shown".
    let back: GuiConfiguration = serde_json::from_str("{}").unwrap();
    assert!(!back.udev_notice_shown);
}

#[test]
fn common_modifications_lists_configured_fields() {
    assert!(
        SdSysconfCustomization::default()
            .common_modifications()
            .is_empty()
    );

    let full = SdSysconfCustomization {
        hostname: Some("h".into()),
        timezone: Some("UTC".into()),
        keymap: Some("us".into()),
        ssh: Some("k".into()),
        user: Some(SdCustomizationUser {
            username: "u".into(),
            password: "p".into(),
        }),
        wifi: Some(SdCustomizationWifi::default()),
        ..Default::default()
    };
    let mods = full.common_modifications();
    assert_eq!(mods.len(), 6);
    assert!(mods.contains(&"User account configured"));
    assert!(mods.contains(&"Wifi configured"));
    assert!(mods.contains(&"SSH Key configured"));
}
