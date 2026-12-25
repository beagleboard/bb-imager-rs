//! Locale defaults for the customization pages: timezones, keymap and username.

use std::sync::LazyLock;

/// IANA zone names from the tz database, sorted in byte order.
///
/// Built once: on Linux, listing the database walks the system zoneinfo
/// directory. jiff hands out owned names; each is leaked exactly once here
/// (it would live in this static for the whole run anyway) so the table can be
/// `&'static str`, like [`bb_flasher::sd::KEYMAP_LAYOUTS`].
pub fn timezones() -> &'static [&'static str] {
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
pub fn timezone(name: &str) -> Option<&'static str> {
    let tzs = timezones();
    tzs.binary_search(&name).ok().map(|i| tzs[i])
}

pub fn system_timezone() -> Option<&'static str> {
    // `iana_name()` is `None` when `/etc/localtime` is a plain copy rather than
    // a symlink; iana-time-zone could not name it either.
    static SYSTEM_TIMEZONE: LazyLock<Option<&'static str>> =
        LazyLock::new(|| timezone(jiff::tz::TimeZone::try_system().ok()?.iana_name()?));
    *SYSTEM_TIMEZONE
}

#[cfg(feature = "sd")]
pub fn system_keymap() -> &'static str {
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
pub fn default_user() -> &'static str {
    static USER: LazyLock<Option<String>> = LazyLock::new(|| whoami::username().ok());

    match &*USER {
        Some(x) => x,
        None => "beagle",
    }
}
