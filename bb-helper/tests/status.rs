#![cfg(feature = "status")]

use std::{sync::mpsc, time::Duration};

use bb_helper::status::{Status, send, time_remaining};

#[test]
fn send_delivers_when_there_is_room() {
    let (tx, rx) = mpsc::sync_channel(1);
    send(Some(&tx), Status::Writing(0.5));
    assert_eq!(rx.try_recv(), Ok(Status::Writing(0.5)));
}

#[test]
fn send_drops_instead_of_blocking() {
    let (tx, rx) = mpsc::sync_channel(1);
    send(Some(&tx), Status::Preparing);
    // The channel is full: dropped, and must not block.
    send(Some(&tx), Status::Verifying);
    assert_eq!(rx.try_recv(), Ok(Status::Preparing));
    assert!(rx.try_recv().is_err());

    drop(rx);
    // Disconnected and absent channels are no-ops too.
    send(Some(&tx), Status::Customizing);
    send(None, Status::Customizing);
}

#[test]
fn eta_scales_linearly_with_remaining_fraction() {
    // At 50% after 10s, the remaining half should take another ~10s.
    assert_eq!(
        Status::Writing(0.5).time_remaining(Some(Duration::from_secs(10))),
        Some(Duration::from_secs(10))
    );
    // At 25% after 10s, the remaining 75% extrapolates to 30s.
    assert_eq!(
        Status::Writing(0.25).time_remaining(Some(Duration::from_secs(10))),
        Some(Duration::from_secs(30))
    );
}

#[test]
fn eta_suppressed_below_threshold() {
    // Below 2% the estimate is too noisy, so no ETA is reported.
    assert_eq!(
        Status::Writing(0.01).time_remaining(Some(Duration::from_secs(10))),
        None
    );
}

#[test]
fn eta_requires_a_start_timestamp() {
    // Past the threshold but with no elapsed time recorded yet.
    assert_eq!(Status::Writing(0.5).time_remaining(None), None);
}

#[test]
fn eta_clamps_progress_above_one() {
    // A progress value >1.0 clamps to 1.0, yielding a zero remainder.
    assert_eq!(
        Status::Writing(1.5).time_remaining(Some(Duration::from_secs(10))),
        Some(Duration::ZERO)
    );
}

#[test]
fn customizing_reports_fixed_estimate() {
    assert_eq!(
        Status::Customizing.time_remaining(None),
        Some(Duration::from_secs(1))
    );
}

#[test]
fn non_progress_states_have_no_eta() {
    assert_eq!(
        Status::Preparing.time_remaining(Some(Duration::from_secs(5))),
        None
    );
    assert_eq!(
        Status::Verifying.time_remaining(Some(Duration::from_secs(5))),
        None
    );
}

#[test]
fn eta_follows_slowest_destination() {
    let dests = [
        ("A".into(), Status::Writing(0.5)),
        ("B".into(), Status::Writing(0.25)),
    ];
    assert_eq!(
        time_remaining(&dests, Some(Duration::from_secs(10))),
        Some(Duration::from_secs(30))
    );
}

#[test]
fn eta_waits_for_every_destination() {
    // One destination still preparing means the run has no estimate yet.
    let dests = [
        ("A".into(), Status::Writing(0.5)),
        ("B".into(), Status::Preparing),
    ];
    assert_eq!(time_remaining(&dests, Some(Duration::from_secs(10))), None);
}

#[test]
fn eta_ignores_destinations_further_along() {
    // Verifying has no estimate of its own; the one still writing decides.
    let dests = [
        ("A".into(), Status::Writing(0.5)),
        ("B".into(), Status::Verifying),
    ];
    assert_eq!(
        time_remaining(&dests, Some(Duration::from_secs(10))),
        Some(Duration::from_secs(10))
    );
}
