//! Persisted configuration of the BeagleBoard Imaging Utility GUI.

use std::io::Write;
use std::path::Path;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

/// Configuration for GUI that should be presisted
#[derive(Default, Debug, Clone, Serialize, Deserialize)]
pub struct GuiConfiguration {
    #[serde(default)]
    pub sd_customization: SdCustomization,
    /// Whether the sandbox udev notice has been shown, so it only appears once.
    #[serde(default)]
    pub udev_notice_shown: bool,
}

impl GuiConfiguration {
    pub fn load(config_p: &Path) -> std::io::Result<Self> {
        let data = std::fs::read(config_p)?;
        // `serde_json::Error` converts into `io::Error` (as `InvalidData`).
        Ok(serde_json::from_slice(&data)?)
    }

    pub fn save(&self, config_p: &Path) -> std::io::Result<()> {
        let data = serde_json::to_string_pretty(self).unwrap();
        tracing::info!("Configuration Path: {:?}", config_p);
        std::fs::create_dir_all(config_p.parent().unwrap())?;

        let mut config = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(config_p)?;

        config.write_all(data.as_bytes())?;

        Ok(())
    }
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct SdCustomization {
    #[serde(default)]
    pub sysconf: SdSysconfCustomization,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SdSysconfCustomization {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hostname: Option<Arc<str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timezone: Option<Arc<str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keymap: Option<Arc<str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user: Option<SdCustomizationUser>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wifi: Option<SdCustomizationWifi>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ssh: Option<Arc<str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usb_enable_dhcp: Option<bool>,
}

impl Default for SdSysconfCustomization {
    fn default() -> Self {
        Self {
            hostname: None,
            timezone: None,
            keymap: None,
            user: None,
            wifi: None,
            ssh: None,
            usb_enable_dhcp: if cfg!(target_os = "macos") {
                Some(true)
            } else {
                None
            },
        }
    }
}

impl SdSysconfCustomization {
    pub fn common_modifications(&self) -> Vec<&'static str> {
        let mut ans = Vec::with_capacity(7);

        if self.user.is_some() {
            ans.push("User account configured");
        }
        if self.wifi.is_some() {
            ans.push("Wifi configured");
        }
        if self.hostname.is_some() {
            ans.push("Hostname configured");
        }
        if self.keymap.is_some() {
            ans.push("Keymap configured");
        }
        if self.timezone.is_some() {
            ans.push("Timezone configured");
        }
        if self.ssh.is_some() {
            ans.push("SSH Key configured");
        }

        ans
    }

    pub fn modifications(&self) -> Vec<&'static str> {
        let mut ans = self.common_modifications();
        if self.usb_enable_dhcp == Some(true) {
            ans.push("USB DHCP enabled");
        }

        ans
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SdCustomizationUser {
    pub username: Arc<str>,
    pub password: Arc<str>,
}

#[derive(Default, Debug, Clone, Serialize, Deserialize)]
pub struct SdCustomizationWifi {
    pub ssid: Arc<str>,
    pub password: Arc<str>,
}
