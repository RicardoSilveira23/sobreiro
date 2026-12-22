//! The status of a limit, as a word under its figure.
use chrono::{DateTime, TimeDelta, Utc};

use super::{ClockFormat, PaceDays, Zone, pace, when};
use crate::limits::Limit;

/// What a limit's status badge says, in kind: how the limit stands against its reset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusKind {
    OnTrack,
    RunsOut,
    UsedUp,
    NotUsedYet,
    TooEarly,
    Resetting,
}

/// The badge of a limit: its kind and the words on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LimitStatus {
    pub kind: StatusKind,
    pub text: String,
}

/// Under this far from the reset, a limit that is not yet reset reads "Resetting".
pub const RESETTING_WITHIN: TimeDelta = TimeDelta::seconds(30);

/// Below this percentage there is no pace to judge: the limit reads "Not used yet" while it shows
/// 0%, and "Just started" once it shows more.
pub const NOT_USED_BELOW: f64 = 2.0;

/// From this forecast on (the projected used percentage, as [`forecast_percent`] rounds it), an
/// On track limit reads "Close to limit".
pub const NEAR_END_FROM: u32 = 90;

/// The projected used percentage as the forecast shows it: rounded half away from zero and kept
/// within 0 to 100, or none when it is not a number.
pub fn forecast_percent(projected: f64) -> Option<u32> {
    // `f64::round` goes half away from zero.
    (!projected.is_nan()).then(|| projected.round().clamp(0.0, 100.0) as u32)
}

fn status(kind: StatusKind, text: &str) -> Option<LimitStatus> {
    Some(LimitStatus {
        kind,
        text: text.to_string(),
    })
}

/// The badge for a limit, or none when it has no reset time or window length.
pub fn for_limit(
    limit: &Limit,
    now: DateTime<Utc>,
    zone: &Zone,
    clock: &ClockFormat,
    days: PaceDays,
) -> Option<LimitStatus> {
    let resets_at = limit.resets_at?;
    let window = limit.window?;
    if window <= TimeDelta::zero() {
        return None;
    }
    if !limit.is_reset && resets_at.signed_duration_since(now) < RESETTING_WITHIN {
        return status(StatusKind::Resetting, "Resetting");
    }
    // Under 1 shows as 0%. A figure that is not a number is not under it.
    if limit.is_reset || limit.percent < 1.0 {
        return status(StatusKind::NotUsedYet, "Not used yet");
    }
    if limit.percent < NOT_USED_BELOW {
        return status(StatusKind::NotUsedYet, "Just started");
    }
    if limit.percent >= 100.0 {
        return status(StatusKind::UsedUp, "Used up");
    }

    let Some(projection) = pace::project(limit, days, zone) else {
        return status(StatusKind::TooEarly, "Too early");
    };
    if let Some(at) = projection.runs_out_at {
        return if at <= now {
            status(StatusKind::RunsOut, "Likely used up")
        } else {
            status(
                StatusKind::RunsOut,
                &format!("Runs out {}", when::format(at, now, zone, clock)),
            )
        };
    }
    let near_end = forecast_percent(projection.projected_percent)
        .is_some_and(|percent| percent >= NEAR_END_FROM);
    status(
        StatusKind::OnTrack,
        if near_end {
            "Close to limit"
        } else {
            "On track"
        },
    )
}
