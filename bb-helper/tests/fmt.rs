#![cfg(feature = "fmt")]

use std::time::Duration;

use bb_helper::fmt::{pretty_bytes, pretty_duration};

#[test]
fn pretty_bytes_scales_units() {
    assert_eq!(&*pretty_bytes(0), "0 B");
    assert_eq!(&*pretty_bytes(512), "512 B");
    assert_eq!(&*pretty_bytes(1024), "1.00 KiB");
    assert_eq!(&*pretty_bytes(1536), "1.50 KiB");
    assert_eq!(&*pretty_bytes(1024 * 1024), "1.00 MiB");
    assert_eq!(&*pretty_bytes(1024 * 1024 * 1024), "1.00 GiB");
}

#[test]
fn pretty_duration_formats_minutes_and_seconds() {
    assert_eq!(pretty_duration(Duration::from_secs(0)), "0s");
    assert_eq!(pretty_duration(Duration::from_secs(45)), "45s");
    assert_eq!(pretty_duration(Duration::from_secs(60)), "1:00");
    assert_eq!(pretty_duration(Duration::from_secs(125)), "2:05");
}
