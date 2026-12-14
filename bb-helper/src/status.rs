//! Progress reported by the flashers.

use std::{cmp::Ordering, sync::mpsc::SyncSender, time::Duration};

/// Flashing status.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default)]
pub enum Status {
    /// Preparing the destination for flashing.
    #[default]
    Preparing,
    /// The image is being written. Progress is in `0.0..=1.0`.
    Writing(f32),
    /// Verifying the written image.
    Verifying,
    /// Applying post-install customization.
    Customizing,
}

impl Status {
    /// Estimate the remaining flashing time from this status and how much time has
    /// `elapsed` since the first progress update.
    ///
    /// Only [`Status::Writing`] past 2% (with `elapsed` known) and [`Status::Customizing`]
    /// have an estimate.
    pub fn time_remaining(self, elapsed: Option<Duration>) -> Option<Duration> {
        const THRESHOLD: f32 = 0.02;

        match self {
            Status::Writing(x) => {
                if x < THRESHOLD {
                    None
                } else {
                    let t = elapsed?;
                    let x = x.clamp(0.0, 1.0);
                    let scale = (1.0 - x) / x;
                    Some(t.mul_f32(scale))
                }
            }
            Status::Customizing => Some(Duration::from_secs(1)),
            _ => None,
        }
    }
}

/// Report `msg` on `chan` without blocking.
///
/// Progress is lossy by design: if the receiver is slow or gone, the message is dropped
/// rather than stalling the flash.
pub fn send(chan: Option<&SyncSender<Status>>, msg: Status) {
    if let Some(c) = chan {
        let _ = c.try_send(msg);
    }
}

/// Estimate the remaining time for the whole run. Every destination shares
/// `elapsed`, so the least-progressed one is also the slowest.
pub fn time_remaining(
    destinations: &[(Box<str>, Status)],
    elapsed: Option<Duration>,
) -> Option<Duration> {
    destinations
        .iter()
        .map(|(_, progress)| *progress)
        // `Progress` holds an `f32`, so no `Ord` for `min`; only NaN is unordered.
        .min_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal))
        .and_then(|least| least.time_remaining(elapsed))
}
