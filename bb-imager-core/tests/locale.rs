use bb_imager_core::locale::{default_user, timezone, timezones};

#[test]
fn timezone_resolves_known_names() {
    assert_eq!(timezone("UTC"), Some("UTC"));
    assert_eq!(timezone("Asia/Kolkata"), Some("Asia/Kolkata"));
    assert!(!timezones().is_empty());
}

/// [`timezone`] uses `binary_search`, so the table must stay byte-sorted.
#[test]
fn timezones_sorted() {
    assert!(timezones().is_sorted());
}

#[test]
fn timezone_rejects_unknown_names() {
    assert_eq!(timezone("Bogus/Zone"), None);
    assert_eq!(timezone(""), None);
}

#[test]
fn default_user_is_never_empty() {
    assert!(!default_user().is_empty());
}

#[cfg(feature = "sd")]
#[test]
fn system_keymap_is_never_empty() {
    // Falls back to "us" when the locale cannot be resolved.
    assert!(!bb_imager_core::locale::system_keymap().is_empty());
}
