//! What gets written to the flashed image.

use bb_config::config;

use crate::img::BoardImage;

#[derive(Clone, Debug)]
pub enum FlashingCustomization {
    NoneSd,
    LinuxSdSysconfig(bb_imager_persistence::SdSysconfCustomization),
    LinuxSdCloudInit(bb_imager_persistence::SdSysconfCustomization),
    Bcf,
    Msp430,
    Zepto,
}

impl FlashingCustomization {
    pub fn new(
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
    pub fn modifications(&self) -> Box<[&'static str]> {
        match self {
            Self::LinuxSdSysconfig(x) => x.modifications().into(),
            Self::LinuxSdCloudInit(x) => x.common_modifications().into(),
            // Nothing is written for these, so there is nothing to report.
            Self::NoneSd | Self::Msp430 | Self::Bcf | Self::Zepto => Box::default(),
        }
    }

    #[cfg(feature = "sd")]
    pub fn sd_customization(self) -> bb_flasher::sd::FlashingSdLinuxConfig {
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

/// Return customization enum variant for cases where no customization is present
pub fn no_customization(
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
