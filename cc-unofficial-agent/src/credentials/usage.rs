//! How much of a subscription is used, as a run reports it.

use serde::Serialize;

use crate::response::rate_limit_event::RateLimitInfo;

/// How much of a subscription is used: one fraction, and when it
/// resets.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Usage {
    /// The fraction used, `0` to `1`.
    pub used: f64,
    /// When it resets, epoch seconds, where the record said.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resets_at: Option<f64>,
}

/// The usage a rate-limit record reports, or none where it reports no
/// fraction at all.
///
/// A subscription has several limits, each a window of its own with
/// its own fraction and reset. Which of them a record reports depends
/// on the model the run is on. They are not told apart here: what is
/// kept is the FULLEST one the record reports, with its own reset,
/// since the fullest is the one that will refuse first. Claude Code
/// has reported the fraction in two places, the record's own
/// `utilization` and, since, a block for each window; both are read.
pub fn fullest(info: &RateLimitInfo) -> Option<Usage> {
    let own = info.utilization.map(|used| Usage { used, resets_at: info.resets_at });
    let windows = info.unified_windows.iter().flat_map(|windows| windows.values()).filter_map(|window| {
        window.utilization.map(|used| Usage { used, resets_at: window.resets_at })
    });
    own.into_iter().chain(windows).max_by(|left, right| left.used.total_cmp(&right.used))
}
