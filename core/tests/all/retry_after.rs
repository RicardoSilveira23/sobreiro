//! The zone offset of a `Retry-After` date. The seconds and the zone names are held by
//! `live_usage_client::retry_after_answers_as_the_csharp_did`.
use chrono::TimeDelta;
use sobreiro_core::io::retry_after::retry_after;

use crate::time;

#[test]
fn a_zone_offset_of_fifty_nine_minutes_is_allowed() {
    let now = time("2026-11-09T10:00:00Z");

    let wait = retry_after(Some("Mon, 09 Nov 2026 12:03:00 +0159"), now);

    assert_eq!(wait, Some(TimeDelta::minutes(4)));
}

#[test]
fn the_minutes_of_a_zone_offset_count_in_its_direction() {
    let ahead = retry_after(
        Some("Mon, 09 Nov 2026 12:03:00 +0130"),
        time("2026-11-09T10:00:00Z"),
    );
    let behind = retry_after(
        Some("Mon, 09 Nov 2026 12:03:00 -0530"),
        time("2026-11-09T17:00:00Z"),
    );

    assert_eq!(ahead, Some(TimeDelta::minutes(33)));
    assert_eq!(behind, Some(TimeDelta::minutes(33)));
}
