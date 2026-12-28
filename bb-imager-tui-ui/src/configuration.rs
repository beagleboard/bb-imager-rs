use ratatui::crossterm::event;
use ratatui::prelude::{Buffer, Line, Rect, Span, Stylize};
use ratatui::widgets::Widget;
use ratatui::{layout, widgets};

use crate::helpers::{HeaderEntry, page_type1};

const TOGGLE_HINTS: [&str; 6] = [
    "↵ continue",
    "↑/↓ move",
    "space toggle",
    "C-r reset",
    "⌫ back",
    "C-c exit",
];
const CHOOSE_HINTS: [&str; 6] = [
    "↵ continue",
    "↑/↓ move",
    "space choose",
    "C-r reset",
    "⌫ back",
    "C-c exit",
];
// No "⌫ back": on a text row it deletes a character.
const TEXT_HINTS: [&str; 5] = [
    "↵ continue",
    "↑/↓ move",
    "type to edit",
    "C-r reset",
    "C-c exit",
];
const PICKER_HINTS: [&str; 4] = ["↵ pick", "↑/↓ move", "type to search", "esc cancel"];

/// Field labels are padded to this, so their values line up.
const LABEL_WIDTH: usize = 18;

/// Customization shared by every Linux SD card image, regardless of the init
/// format writing it out.
#[derive(Default, Debug, Clone)]
pub struct CloudInit {
    pub hostname: Option<String>,
    pub timezone: Option<&'static str>,
    pub keymap: Option<&'static str>,
    pub user: Option<(String, String)>,
    pub wifi: Option<(String, String)>,
    pub ssh: String,
}

impl CloudInit {
    fn is_invalid(&self) -> bool {
        self.hostname.as_ref().is_some_and(|x| x.is_empty())
            || self
                .user
                .as_ref()
                .is_some_and(|(uname, pass)| is_uname_invalid(uname) || pass.is_empty())
            || self
                .wifi
                .as_ref()
                .is_some_and(|(ssid, pass)| ssid.is_empty() || pass.is_empty())
    }
}

/// [`CloudInit`], plus the extras only `sysconf` can express.
#[derive(Default, Debug, Clone)]
pub struct SysConfig {
    pub common: CloudInit,
    pub usb_enable_dhcp: bool,
}

#[derive(Debug, Clone)]
pub enum Customization {
    SysConfig(SysConfig),
    CloudInit(CloudInit),
}

impl Customization {
    /// Whether some enabled field holds a value that cannot be written.
    pub fn is_invalid(&self) -> bool {
        match self {
            Self::SysConfig(x) => x.common.is_invalid(),
            Self::CloudInit(x) => x.is_invalid(),
        }
    }
}

/// A line of the form; which ones show depends on the toggles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    User,
    Username,
    UserPassword,
    Wifi,
    Ssid,
    WifiPassword,
    Timezone,
    TimezoneValue,
    Hostname,
    HostnameValue,
    Keymap,
    KeymapValue,
    Ssh,
    UsbDhcp,
}

/// The searchable list opened on a timezone or keymap row.
pub struct Picker {
    /// [`Row::TimezoneValue`] or [`Row::KeymapValue`].
    pub row: Row,
    pub search: String,
    pub state: widgets::ListState,
}

pub struct State {
    pub customization: Customization,
    /// Username filled in when the user toggle is switched on.
    pub default_username: &'static str,
    /// Timezone filled in when the timezone toggle is switched on.
    pub default_timezone: Option<&'static str>,
    /// Keymap filled in when the keymap toggle is switched on.
    pub default_keymap: &'static str,
    pub timezones: Box<[&'static str]>,
    pub keymaps: Box<[&'static str]>,
    pub picker: Option<Picker>,
    pub state: widgets::ListState,
}

impl State {
    pub fn new(
        customization: Customization,
        default_username: &'static str,
        default_timezone: Option<&'static str>,
        default_keymap: &'static str,
        timezones: Box<[&'static str]>,
        keymaps: Box<[&'static str]>,
    ) -> Self {
        Self {
            customization,
            default_username,
            default_timezone,
            default_keymap,
            timezones,
            keymaps,
            picker: None,
            state: widgets::ListState::default().with_selected(Some(0)),
        }
    }

    const fn common(&self) -> &CloudInit {
        match &self.customization {
            Customization::SysConfig(x) => &x.common,
            Customization::CloudInit(x) => x,
        }
    }

    const fn common_mut(&mut self) -> &mut CloudInit {
        match &mut self.customization {
            Customization::SysConfig(x) => &mut x.common,
            Customization::CloudInit(x) => x,
        }
    }

    /// The visible rows in order. A toggle's fields show only while it is on.
    ///
    /// Items are owned, so `view` can still borrow `self.state` mutably.
    fn rows(&self) -> Vec<(Row, widgets::ListItem<'static>)> {
        let c = self.common();
        let mut rows = vec![(
            Row::User,
            toggle("Configure Username and Password", c.user.is_some()),
        )];
        if let Some((u, p)) = &c.user {
            rows.push((
                Row::Username,
                field(true, "Username", u, "username", is_uname_invalid(u)),
            ));
            rows.push((
                Row::UserPassword,
                field(true, "Password", p, "password", p.is_empty()),
            ));
        }
        rows.push((
            Row::Wifi,
            toggle("Configure Wireless LAN", c.wifi.is_some()),
        ));
        if let Some((s, p)) = &c.wifi {
            rows.push((Row::Ssid, field(true, "SSID", s, "SSID", s.is_empty())));
            rows.push((
                Row::WifiPassword,
                field(true, "Password", p, "password", p.is_empty()),
            ));
        }
        rows.push((Row::Timezone, toggle("Set Timezone", c.timezone.is_some())));
        if let Some(tz) = c.timezone {
            rows.push((
                Row::TimezoneValue,
                field(true, "Timezone", &format!("{tz} ▾"), "", false),
            ));
        }
        rows.push((Row::Hostname, toggle("Set Hostname", c.hostname.is_some())));
        if let Some(h) = &c.hostname {
            rows.push((
                Row::HostnameValue,
                field(true, "Hostname", h, "beagle", h.is_empty()),
            ));
        }
        rows.push((Row::Keymap, toggle("Set Keymap", c.keymap.is_some())));
        if let Some(k) = c.keymap {
            rows.push((
                Row::KeymapValue,
                field(true, "Keymap", &format!("{k} ▾"), "", false),
            ));
        }
        // Always present, as in the GUI: an empty key adds none.
        rows.push((
            Row::Ssh,
            field(false, "SSH public key", &c.ssh, "authorized key", false),
        ));
        if let Customization::SysConfig(x) = &self.customization {
            rows.push((Row::UsbDhcp, toggle("Enable USB DHCP", x.usb_enable_dhcp)));
        }
        rows
    }

    pub fn focused(&self) -> Option<Row> {
        self.rows().get(self.state.selected()?).map(|(r, _)| *r)
    }

    /// `space` on the focused row: flip a toggle, filling in the same defaults
    /// as the GUI, or open the picker of a timezone or keymap row.
    pub fn activate(&mut self) {
        let Some(row) = self.focused() else { return };
        let default_username = self.default_username;
        // `Tz::default()` was UTC; keep that fallback.
        let default_timezone = self.default_timezone.unwrap_or("UTC");
        let default_keymap = self.default_keymap;
        let c = self.common_mut();
        match row {
            Row::User => {
                c.user = match c.user {
                    Some(_) => None,
                    None => Some((default_username.into(), String::new())),
                }
            }
            Row::Wifi => {
                c.wifi = match c.wifi {
                    Some(_) => None,
                    None => Some((String::new(), String::new())),
                }
            }
            Row::Timezone => {
                c.timezone = match c.timezone {
                    Some(_) => None,
                    None => Some(default_timezone),
                }
            }
            Row::Hostname => {
                c.hostname = match c.hostname {
                    Some(_) => None,
                    None => Some(String::new()),
                }
            }
            Row::Keymap => {
                c.keymap = match c.keymap {
                    Some(_) => None,
                    None => Some(default_keymap),
                }
            }
            Row::UsbDhcp => {
                if let Customization::SysConfig(x) = &mut self.customization {
                    x.usb_enable_dhcp = !x.usb_enable_dhcp;
                }
            }
            Row::TimezoneValue | Row::KeymapValue => {
                self.picker = Some(Picker {
                    row,
                    search: String::new(),
                    state: widgets::ListState::default().with_selected(Some(0)),
                });
            }
            // Text rows: space is typed instead.
            Row::Username
            | Row::UserPassword
            | Row::Ssid
            | Row::WifiPassword
            | Row::HostnameValue
            | Row::Ssh => {}
        }
    }

    /// The text the focused row edits, if it is a text row.
    pub fn text_mut(&mut self) -> Option<&mut String> {
        let row = self.focused()?;
        let c = self.common_mut();
        match row {
            Row::Username => c.user.as_mut().map(|(u, _)| u),
            Row::UserPassword => c.user.as_mut().map(|(_, p)| p),
            Row::Ssid => c.wifi.as_mut().map(|(s, _)| s),
            Row::WifiPassword => c.wifi.as_mut().map(|(_, p)| p),
            Row::HostnameValue => c.hostname.as_mut(),
            Row::Ssh => Some(&mut c.ssh),
            _ => None,
        }
    }

    /// The picker's options matching its search, ignoring case.
    fn picker_options(&self, picker: &Picker) -> Vec<&'static str> {
        let all = match picker.row {
            Row::KeymapValue => &self.keymaps,
            _ => &self.timezones,
        };
        let q = picker.search.to_lowercase();
        all.iter()
            .copied()
            .filter(|x| x.to_lowercase().contains(&q))
            .collect()
    }

    /// Sets the option under the picker's cursor and closes it. With no match
    /// the picker stays open.
    pub fn pick(&mut self) {
        let Some(p) = &self.picker else { return };
        let Some(v) = p
            .state
            .selected()
            .and_then(|i| self.picker_options(p).get(i).copied())
        else {
            return;
        };
        let row = p.row;
        self.picker = None;
        let c = self.common_mut();
        match row {
            Row::KeymapValue => c.keymap = Some(v),
            _ => c.timezone = Some(v),
        }
    }

    pub fn view(&mut self, area: Rect, buf: &mut Buffer) {
        let body = match self.focused() {
            _ if self.picker.is_some() => page_type1(area, buf, PICKER_HINTS, HeaderEntry::Modify),
            Some(
                Row::Username
                | Row::UserPassword
                | Row::Ssid
                | Row::WifiPassword
                | Row::HostnameValue
                | Row::Ssh,
            ) => page_type1(area, buf, TEXT_HINTS, HeaderEntry::Modify),
            Some(Row::TimezoneValue | Row::KeymapValue) => {
                page_type1(area, buf, CHOOSE_HINTS, HeaderEntry::Modify)
            }
            _ => page_type1(area, buf, TOGGLE_HINTS, HeaderEntry::Modify),
        };

        let info = self
            .customization
            .is_invalid()
            .then(|| "fix the fields in red".to_owned());
        let items = self.rows().into_iter().map(|(_, item)| item);
        crate::helpers::list_with_search(items, None, info, body, buf, &mut self.state);

        let options = self.picker.as_ref().map(|p| self.picker_options(p));
        if let (Some(p), Some(options)) = (&mut self.picker, options) {
            let name = match p.row {
                Row::KeymapValue => "Keymap",
                _ => "Timezone",
            };
            let area = body.centered(
                layout::Constraint::Length(40),
                layout::Constraint::Percentage(80),
            );
            widgets::Clear.render(area, buf);
            crate::helpers::list_with_search(
                options,
                Some(&p.search),
                Some(name.to_owned()),
                area,
                buf,
                &mut p.state,
            );
        }
    }

    pub fn handle_input(&mut self, evt: event::Event) -> Option<crate::Message> {
        if let Some(p) = &mut self.picker {
            match evt {
                event::Event::Key(event::KeyEvent {
                    code: event::KeyCode::Up,
                    modifiers: event::KeyModifiers::NONE,
                    kind: event::KeyEventKind::Press,
                    ..
                }) => p.state.select_previous(),
                event::Event::Key(event::KeyEvent {
                    code: event::KeyCode::Down,
                    modifiers: event::KeyModifiers::NONE,
                    kind: event::KeyEventKind::Press,
                    ..
                }) => p.state.select_next(),
                event::Event::Key(event::KeyEvent {
                    code: event::KeyCode::Enter,
                    modifiers: event::KeyModifiers::NONE,
                    kind: event::KeyEventKind::Press,
                    ..
                }) => self.pick(),
                event::Event::Key(event::KeyEvent {
                    code: event::KeyCode::Esc,
                    modifiers: event::KeyModifiers::NONE,
                    kind: event::KeyEventKind::Press,
                    ..
                }) => self.picker = None,
                event::Event::Key(event::KeyEvent {
                    code: event::KeyCode::Backspace,
                    modifiers: event::KeyModifiers::NONE,
                    kind: event::KeyEventKind::Press,
                    ..
                }) => {
                    p.search.pop();
                    p.state.select_first();
                }
                event::Event::Key(event::KeyEvent {
                    code: event::KeyCode::Char(c),
                    modifiers: event::KeyModifiers::NONE | event::KeyModifiers::SHIFT,
                    kind: event::KeyEventKind::Press,
                    ..
                }) => {
                    p.search.push(c);
                    p.state.select_first();
                }
                _ => return crate::helpers::common_input(evt),
            }
            return None;
        }

        match evt {
            event::Event::Key(event::KeyEvent {
                code: event::KeyCode::Char('r'),
                modifiers: event::KeyModifiers::CONTROL,
                kind: event::KeyEventKind::Press,
                ..
            }) => {
                self.customization = match &self.customization {
                    Customization::SysConfig(_) => Customization::SysConfig(Default::default()),
                    Customization::CloudInit(_) => Customization::CloudInit(Default::default()),
                };
            }
            event::Event::Key(event::KeyEvent {
                code: event::KeyCode::Up,
                modifiers: event::KeyModifiers::NONE,
                kind: event::KeyEventKind::Press,
                ..
            }) => self.state.select_previous(),
            event::Event::Key(event::KeyEvent {
                code: event::KeyCode::Down,
                modifiers: event::KeyModifiers::NONE,
                kind: event::KeyEventKind::Press,
                ..
            }) => self.state.select_next(),
            // Text rows first, so Backspace and space edit instead of going
            // back or activating.
            event::Event::Key(event::KeyEvent {
                code: event::KeyCode::Backspace,
                modifiers: event::KeyModifiers::NONE,
                kind: event::KeyEventKind::Press,
                ..
            }) if let Some(s) = self.text_mut() => {
                s.pop();
            }
            event::Event::Key(event::KeyEvent {
                code: event::KeyCode::Char(c),
                modifiers: event::KeyModifiers::NONE | event::KeyModifiers::SHIFT,
                kind: event::KeyEventKind::Press,
                ..
            }) if let Some(s) = self.text_mut() => s.push(c),
            event::Event::Key(event::KeyEvent {
                code: event::KeyCode::Char(' '),
                modifiers: event::KeyModifiers::NONE,
                kind: event::KeyEventKind::Press,
                ..
            }) => self.activate(),
            _ => return crate::helpers::common_input(evt),
        }
        None
    }
}

/// `[x] label`, green when on.
fn toggle(label: &'static str, on: bool) -> widgets::ListItem<'static> {
    let check = if on {
        Span::from("[x] ").green()
    } else {
        Span::from("[ ] ")
    };
    widgets::ListItem::new(Line::from(vec![check, Span::from(label)]))
}

/// `label  value`, nested under its toggle. An empty value shows its
/// placeholder dimmed. Invalid values are red.
fn field(
    nested: bool,
    label: &str,
    value: &str,
    placeholder: &str,
    invalid: bool,
) -> widgets::ListItem<'static> {
    // Indent and label are padded together, so nested and top-level values
    // share one column.
    let label = if nested {
        format!("  {label}")
    } else {
        label.to_owned()
    };
    let label = Span::from(format!("    {label:<LABEL_WIDTH$}"));
    let value = if value.is_empty() {
        Span::from(placeholder.to_owned()).dim()
    } else {
        Span::from(value.to_owned())
    };
    let value = if invalid { value.red() } else { value };
    widgets::ListItem::new(Line::from(vec![label, value]))
}

fn is_uname_invalid(uname: &str) -> bool {
    uname == "root"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_customization_is_valid() {
        assert!(!Customization::CloudInit(Default::default()).is_invalid());
        assert!(!Customization::SysConfig(Default::default()).is_invalid());
    }

    #[test]
    fn root_username_is_invalid() {
        let c = CloudInit {
            user: Some(("root".into(), "pw".into())),
            ..Default::default()
        };
        assert!(c.is_invalid());
    }

    #[test]
    fn empty_required_fields_are_invalid() {
        let empty_hostname = CloudInit {
            hostname: Some("".into()),
            ..Default::default()
        };
        assert!(empty_hostname.is_invalid());

        let empty_password = CloudInit {
            user: Some(("beagle".into(), "".into())),
            ..Default::default()
        };
        assert!(empty_password.is_invalid());

        let empty_ssid = CloudInit {
            wifi: Some(("".into(), "pw".into())),
            ..Default::default()
        };
        assert!(empty_ssid.is_invalid());

        let empty_wifi_password = CloudInit {
            wifi: Some(("net".into(), "".into())),
            ..Default::default()
        };
        assert!(empty_wifi_password.is_invalid());
    }

    #[test]
    fn fully_configured_customization_is_valid() {
        let c = CloudInit {
            hostname: Some("beagle".into()),
            timezone: Some("UTC"),
            keymap: Some("us"),
            user: Some(("beagle".into(), "pw".into())),
            wifi: Some(("net".into(), "pw".into())),
            ssh: "".into(),
        };
        assert!(!c.is_invalid());
    }

    /// An unset SSH key is the empty string, so it must not gate NEXT.
    #[test]
    fn empty_ssh_key_is_valid() {
        assert!(!CloudInit::default().is_invalid());
    }
}
