//! Ported from `tests/Sobreiro.Tests/LimitStatusTests.cs`, with the tests of the badge's colours
//! that the file also holds. The last test walks rows that the C# of 1.x wrote out itself.
use chrono::{DateTime, TimeDelta, Utc};
use sobreiro_core::colours::{NightPalette, contrast};
use sobreiro_core::display::limit_status::{self, LimitStatus, StatusKind};
use sobreiro_core::display::{PaceDays, Zone};
use sobreiro_core::limits::{Limit, LimitKind};

use crate::{NONE, at_ticks, en_gb, en_us, maybe_at, oracle_zone, span, time};

fn now() -> DateTime<Utc> {
    time("2026-11-09T10:00:00Z")
}

fn five() -> TimeDelta {
    TimeDelta::hours(5)
}

fn make(
    percent: f64,
    window: Option<TimeDelta>,
    resets_in: Option<TimeDelta>,
    is_reset: bool,
) -> Limit {
    let mut limit = Limit::new(
        "Claude Code",
        LimitKind::Session,
        "Session",
        percent,
        resets_in.map(|resets_in| now() + resets_in),
        now(),
        is_reset,
    );
    limit.window = window;
    limit
}

fn status(kind: StatusKind, text: &str) -> Option<LimitStatus> {
    Some(LimitStatus {
        kind,
        text: text.to_string(),
    })
}

fn for_limit(limit: &Limit) -> Option<LimitStatus> {
    limit_status::for_limit(limit, now(), &Zone::utc(), &en_us(), PaceDays::EveryDay)
}

fn kind_of(limit: &Limit) -> StatusKind {
    for_limit(limit).unwrap().kind
}

#[test]
fn on_track() {
    let s = for_limit(&make(
        27.0,
        Some(five()),
        Some(TimeDelta::minutes(191)),
        false,
    ))
    .unwrap();
    assert_eq!(s.kind, StatusKind::OnTrack);
    assert_eq!(s.text, "On track");
}

#[test]
fn weekly_runs_out_with_day_name() {
    let s = for_limit(&make(
        74.0,
        Some(TimeDelta::days(7)),
        Some(TimeDelta::hours(85)),
        false,
    ))
    .unwrap();
    assert_eq!(s.kind, StatusKind::RunsOut);
    assert_eq!(s.text, "Runs out Tue 3:09 PM");
}

#[test]
fn session_runs_out_today_without_day_name() {
    let s = for_limit(&make(
        83.0,
        Some(five()),
        Some(five() - TimeDelta::minutes(150)),
        false,
    ))
    .unwrap();
    assert_eq!(s.kind, StatusKind::RunsOut);
    assert_eq!(s.text, "Runs out 10:30 AM");
}

#[test]
fn used_up() {
    assert_eq!(
        for_limit(&make(100.0, Some(five()), Some(TimeDelta::hours(2)), false)),
        status(StatusKind::UsedUp, "Used up")
    );
}

#[test]
fn not_used_yet_under_two_percent() {
    assert_eq!(
        for_limit(&make(1.0, Some(five()), Some(TimeDelta::hours(2)), false)),
        status(StatusKind::NotUsedYet, "Just started")
    );
}

#[test]
fn not_used_yet_after_a_reset() {
    assert_eq!(
        kind_of(&make(0.0, Some(five()), Some(TimeDelta::hours(-1)), true)),
        StatusKind::NotUsedYet
    );
}

#[test]
fn too_early() {
    assert_eq!(
        for_limit(&make(
            5.0,
            Some(five()),
            Some(five() - TimeDelta::minutes(12)),
            false
        )),
        status(StatusKind::TooEarly, "Too early")
    );
}

#[test]
fn resetting_when_reset_is_seconds_away() {
    assert_eq!(
        for_limit(&make(
            90.0,
            Some(five()),
            Some(TimeDelta::seconds(20)),
            false
        )),
        status(StatusKind::Resetting, "Resetting")
    );
}

#[test]
fn stale_reading_whose_run_out_has_passed_is_likely_used_up() {
    // Observed 2 h ago, 2 h into the window, at 83%: runs out about 25 min after the reading,
    // long before now.
    let mut l = make(83.0, Some(five()), Some(TimeDelta::hours(1)), false);
    l.observed_at = now() - TimeDelta::hours(2);
    assert_eq!(for_limit(&l), status(StatusKind::RunsOut, "Likely used up"));
}

#[test]
fn exactly_two_percent_is_not_not_used_yet() {
    assert_ne!(
        kind_of(&make(2.0, Some(five()), Some(TimeDelta::hours(2)), false)),
        StatusKind::NotUsedYet
    );
}

#[test]
fn just_under_a_hundred_is_not_used_up() {
    assert_ne!(
        kind_of(&make(99.9, Some(five()), Some(TimeDelta::hours(2)), false)),
        StatusKind::UsedUp
    );
}

#[test]
fn exactly_a_hundred_is_used_up() {
    assert_eq!(
        kind_of(&make(100.0, Some(five()), Some(TimeDelta::hours(2)), false)),
        StatusKind::UsedUp
    );
}

#[test]
fn reset_exactly_thirty_seconds_away_is_not_resetting() {
    assert_ne!(
        kind_of(&make(
            90.0,
            Some(five()),
            Some(TimeDelta::seconds(30)),
            false
        )),
        StatusKind::Resetting
    );
}

#[test]
fn reset_twenty_seconds_away_is_resetting() {
    assert_eq!(
        kind_of(&make(
            90.0,
            Some(five()),
            Some(TimeDelta::seconds(20)),
            false
        )),
        StatusKind::Resetting
    );
}

#[test]
fn is_reset_never_reads_resetting() {
    assert_eq!(
        kind_of(&make(0.0, Some(five()), Some(TimeDelta::seconds(10)), true)),
        StatusKind::NotUsedYet
    );
}

#[test]
fn no_window_gives_no_badge() {
    assert_eq!(
        for_limit(&make(30.0, None, Some(TimeDelta::hours(2)), false)),
        None
    );
}

#[test]
fn no_reset_time_gives_no_badge() {
    assert_eq!(for_limit(&make(30.0, Some(five()), None, false)), None);
}

fn weekly(percent: f64, resets: &str, observed: &str) -> Limit {
    let mut limit = Limit::new(
        "Claude Code",
        LimitKind::Weekly,
        "Weekly",
        percent,
        Some(time(resets)),
        time(observed),
        false,
    );
    limit.window = Some(TimeDelta::days(7));
    limit
}

fn at(limit: &Limit, now: &str, days: PaceDays) -> LimitStatus {
    limit_status::for_limit(limit, time(now), &Zone::utc(), &en_us(), days).unwrap()
}

#[test]
fn weekdays_turn_a_midweek_alarm_into_on_track() {
    let l = weekly(58.0, "2026-11-16T09:00:00Z", "2026-11-12T09:00:00Z");
    let now = "2026-11-12T09:00:00Z";
    assert_eq!(at(&l, now, PaceDays::EveryDay).kind, StatusKind::RunsOut);
    assert_eq!(at(&l, now, PaceDays::Weekdays).text, "Close to limit");
}

#[test]
fn weekdays_show_a_run_out_on_a_working_day() {
    // Reset Fri 09:00, read Mon 09:00 at 40%: 24 weekday hours gone, 36 more to run out.
    let l = weekly(40.0, "2026-11-13T09:00:00Z", "2026-11-09T09:00:00Z");
    let now = "2026-11-09T09:00:00Z";
    assert_eq!(at(&l, now, PaceDays::EveryDay).text, "Close to limit");
    assert_eq!(at(&l, now, PaceDays::Weekdays).text, "Runs out Tue 9:00 PM");
}

#[test]
fn a_stale_reading_past_its_weekday_run_out_is_likely_used_up() {
    let l = weekly(40.0, "2026-11-13T09:00:00Z", "2026-11-09T09:00:00Z");
    assert_eq!(
        at(&l, "2026-11-12T09:00:00Z", PaceDays::Weekdays).text,
        "Likely used up"
    );
}

#[test]
fn weekdays_read_too_early_after_a_weekend_reset_until_monday() {
    // Reset 14 Nov 10:00, so the next is 21 Nov 10:00; 10% used.
    let sunday = weekly(10.0, "2026-11-21T10:00:00Z", "2026-11-15T12:00:00Z");
    let now = "2026-11-15T12:00:00Z";
    assert_eq!(
        at(&sunday, now, PaceDays::EveryDay).kind,
        StatusKind::OnTrack
    );
    assert_eq!(at(&sunday, now, PaceDays::Weekdays).text, "Too early");
    let monday = weekly(10.0, "2026-11-21T10:00:00Z", "2026-11-16T12:00:00Z");
    let now = "2026-11-16T12:00:00Z";
    assert_eq!(
        at(&monday, now, PaceDays::Weekdays).kind,
        StatusKind::OnTrack
    );
}

#[test]
fn weekdays_leave_the_session_limit_as_it_is() {
    // A session read on a Saturday, 2 of its 5 hours gone at 70%: it runs out either way.
    let mut session = Limit::new(
        "Claude Code",
        LimitKind::Session,
        "Session",
        70.0,
        Some(time("2026-11-14T13:00:00Z")),
        time("2026-11-14T10:00:00Z"),
        false,
    );
    session.window = Some(five());
    let now = "2026-11-14T10:00:00Z";
    let every_day = at(&session, now, PaceDays::EveryDay);
    assert_eq!(every_day.kind, StatusKind::RunsOut);
    assert_eq!(at(&session, now, PaceDays::Weekdays), every_day);
}

#[test]
fn badge_colour_values() {
    // Whether the theme is dark, the kind of status, and the fill and the text of its badge.
    let rows = [
        (true, StatusKind::OnTrack, "#1A7F37", "#FFFFFF"),
        (false, StatusKind::OnTrack, "#1A7F37", "#FFFFFF"),
        (true, StatusKind::RunsOut, "#FFB020", "#0B0B0B"),
        (false, StatusKind::RunsOut, "#A35F00", "#FFFFFF"),
        (true, StatusKind::UsedUp, "#FF6B6B", "#0B0B0B"),
        (false, StatusKind::UsedUp, "#C4262E", "#FFFFFF"),
        (true, StatusKind::NotUsedYet, "#262626", "#F4F4F4"),
        (true, StatusKind::TooEarly, "#262626", "#F4F4F4"),
        (true, StatusKind::Resetting, "#262626", "#F4F4F4"),
        (false, StatusKind::NotUsedYet, "#E4E4E4", "#0D0D0D"),
        (false, StatusKind::TooEarly, "#E4E4E4", "#0D0D0D"),
        (false, StatusKind::Resetting, "#E4E4E4", "#0D0D0D"),
    ];
    for (dark, kind, fill, text) in rows {
        let badge = NightPalette::for_dark(dark).badge(kind);
        assert_eq!(badge.fill.to_hex(), fill, "{kind:?} dark={dark}");
        assert_eq!(badge.text.to_hex(), text, "{kind:?} dark={dark}");
    }
}

#[test]
fn badge_text_on_fill_is_readable_in_both_palettes() {
    for dark in [true, false] {
        for kind in [
            StatusKind::OnTrack,
            StatusKind::RunsOut,
            StatusKind::UsedUp,
            StatusKind::NotUsedYet,
            StatusKind::TooEarly,
            StatusKind::Resetting,
        ] {
            let badge = NightPalette::for_dark(dark).badge(kind);
            assert!(
                contrast::ratio(badge.text, badge.fill) >= 4.5,
                "{kind:?} dark={dark}"
            );
        }
    }
}

#[test]
fn the_pace_grey_is_the_same_in_every_use_and_readable_on_its_ground() {
    assert_eq!(NightPalette::for_dark(false).pace.to_hex(), "#636363");
    assert_eq!(NightPalette::for_dark(true).pace.to_hex(), "#8D8D8D");
    for dark in [true, false] {
        let palette = NightPalette::for_dark(dark);
        assert!(
            contrast::ratio(palette.pace, palette.ground) >= 4.5,
            "dark={dark}"
        );
    }
}

/// What the rows below hold, in this order: a zone, a culture ("en-US" or "en-GB"), the days
/// that count ("every" or "weekdays"), the moment it is, the percentage, the window in ticks
/// (`NONE` for none), the reset moment (`NONE` for none), the moment of the reading, whether the
/// limit is marked reset, and what the C# answered: no badge, or the kind and the text. Moments
/// are ticks from noon on 2026-11-09 (UTC).
type Row = (
    &'static str,
    &'static str,
    &'static str,
    i64,
    f64,
    i64,
    i64,
    i64,
    bool,
    Option<(&'static str, &'static str)>,
);

const ROWS: &[Row] = &[
    (
        "UTC",
        "en-GB",
        "every",
        0,
        90.0,
        180000000000,
        299999999,
        -36000000000,
        false,
        Some(("Resetting", "Resetting")),
    ),
    (
        "UTC",
        "en-GB",
        "every",
        0,
        0.0,
        180000000000,
        299999999,
        -36000000000,
        true,
        Some(("NotUsedYet", "Not used yet")),
    ),
    (
        "UTC",
        "en-US",
        "every",
        0,
        1.9,
        180000000000,
        300000000,
        -36000000000,
        false,
        Some(("NotUsedYet", "Just started")),
    ),
    (
        "UTC",
        "en-US",
        "every",
        0,
        0.0,
        180000000000,
        300000000,
        -36000000000,
        true,
        Some(("NotUsedYet", "Not used yet")),
    ),
    (
        "UTC",
        "en-GB",
        "every",
        0,
        50.0,
        180000000000,
        300000001,
        -36000000000,
        false,
        Some(("OnTrack", "On track")),
    ),
    (
        "UTC",
        "en-GB",
        "every",
        0,
        0.0,
        180000000000,
        300000001,
        -36000000000,
        true,
        Some(("NotUsedYet", "Not used yet")),
    ),
    (
        "UTC",
        "en-US",
        "every",
        0,
        90.0,
        180000000000,
        0,
        -36000000000,
        false,
        Some(("Resetting", "Resetting")),
    ),
    (
        "UTC",
        "en-US",
        "every",
        0,
        0.0,
        180000000000,
        0,
        -36000000000,
        true,
        Some(("NotUsedYet", "Not used yet")),
    ),
    (
        "UTC",
        "en-GB",
        "every",
        0,
        1.9,
        180000000000,
        1,
        -36000000000,
        false,
        Some(("Resetting", "Resetting")),
    ),
    (
        "UTC",
        "en-GB",
        "every",
        0,
        0.0,
        180000000000,
        1,
        -36000000000,
        true,
        Some(("NotUsedYet", "Not used yet")),
    ),
    (
        "UTC",
        "en-US",
        "every",
        0,
        50.0,
        180000000000,
        -10000000,
        -36000000000,
        false,
        Some(("Resetting", "Resetting")),
    ),
    (
        "UTC",
        "en-US",
        "every",
        0,
        0.0,
        180000000000,
        -10000000,
        -36000000000,
        true,
        Some(("NotUsedYet", "Not used yet")),
    ),
    (
        "UTC",
        "en-GB",
        "every",
        0,
        90.0,
        180000000000,
        200000000,
        -36000000000,
        false,
        Some(("Resetting", "Resetting")),
    ),
    (
        "UTC",
        "en-GB",
        "every",
        0,
        0.0,
        180000000000,
        200000000,
        -36000000000,
        true,
        Some(("NotUsedYet", "Not used yet")),
    ),
    (
        "UTC",
        "en-US",
        "every",
        0,
        1.9,
        180000000000,
        600000000,
        -36000000000,
        false,
        Some(("NotUsedYet", "Just started")),
    ),
    (
        "UTC",
        "en-US",
        "every",
        0,
        0.0,
        180000000000,
        600000000,
        -36000000000,
        true,
        Some(("NotUsedYet", "Not used yet")),
    ),
    (
        "UTC",
        "en-US",
        "every",
        0,
        0.0,
        180000000000,
        72000000000,
        -36000000000,
        false,
        Some(("NotUsedYet", "Not used yet")),
    ),
    (
        "UTC",
        "en-US",
        "every",
        0,
        1.0,
        180000000000,
        72000000000,
        -36000000000,
        false,
        Some(("NotUsedYet", "Just started")),
    ),
    (
        "UTC",
        "en-US",
        "every",
        0,
        1.9999999,
        180000000000,
        72000000000,
        -36000000000,
        false,
        Some(("NotUsedYet", "Just started")),
    ),
    (
        "UTC",
        "en-US",
        "every",
        0,
        2.0,
        180000000000,
        72000000000,
        -36000000000,
        false,
        Some(("OnTrack", "On track")),
    ),
    (
        "UTC",
        "en-US",
        "every",
        0,
        2.0000001,
        180000000000,
        72000000000,
        -36000000000,
        false,
        Some(("OnTrack", "On track")),
    ),
    (
        "UTC",
        "en-US",
        "every",
        0,
        5.0,
        180000000000,
        72000000000,
        -36000000000,
        false,
        Some(("OnTrack", "On track")),
    ),
    (
        "UTC",
        "en-US",
        "every",
        0,
        99.9,
        180000000000,
        72000000000,
        -36000000000,
        false,
        Some(("RunsOut", "Likely used up")),
    ),
    (
        "UTC",
        "en-US",
        "every",
        0,
        99.9999999,
        180000000000,
        72000000000,
        -36000000000,
        false,
        Some(("RunsOut", "Likely used up")),
    ),
    (
        "UTC",
        "en-US",
        "every",
        0,
        100.0,
        180000000000,
        72000000000,
        -36000000000,
        false,
        Some(("UsedUp", "Used up")),
    ),
    (
        "UTC",
        "en-US",
        "every",
        0,
        120.0,
        180000000000,
        72000000000,
        -36000000000,
        false,
        Some(("UsedUp", "Used up")),
    ),
    (
        "UTC",
        "en-US",
        "every",
        0,
        -3.0,
        180000000000,
        72000000000,
        -36000000000,
        false,
        Some(("NotUsedYet", "Not used yet")),
    ),
    (
        "UTC",
        "en-US",
        "every",
        0,
        30.0,
        180000000000,
        NONE,
        0,
        false,
        None,
    ),
    (
        "UTC",
        "en-US",
        "every",
        0,
        30.0,
        NONE,
        72000000000,
        0,
        false,
        None,
    ),
    (
        "UTC",
        "en-US",
        "every",
        0,
        30.0,
        0,
        72000000000,
        0,
        false,
        None,
    ),
    (
        "UTC",
        "en-US",
        "every",
        0,
        30.0,
        -36000000000,
        72000000000,
        0,
        false,
        None,
    ),
    (
        "UTC",
        "en-GB",
        "weekdays",
        19621400048027,
        22.19,
        25920000000000,
        27438844436647,
        17029400048027,
        false,
        Some(("OnTrack", "On track")),
    ),
    (
        "UTC",
        "en-US",
        "every",
        1841710157020,
        56.0,
        6048000000000,
        7285671712278,
        1841710157020,
        false,
        Some(("RunsOut", "Runs out Thu 4:20 AM")),
    ),
    (
        "UTC",
        "en-GB",
        "weekdays",
        23580953043655,
        74.4,
        26784000000000,
        24786449302436,
        23580953043655,
        false,
        Some(("OnTrack", "On track")),
    ),
    (
        "UTC",
        "en-US",
        "every",
        22605415632647,
        9.0,
        25920000000000,
        28299269841941,
        20013415632647,
        false,
        Some(("OnTrack", "On track")),
    ),
    (
        "UTC",
        "en-US",
        "every",
        -1017017629905,
        27.0,
        180000000000,
        -984828928642,
        -1017017629905,
        false,
        Some(("OnTrack", "On track")),
    ),
    (
        "UTC",
        "en-GB",
        "every",
        -39630882319,
        9.0,
        180000000000,
        -30797038847,
        -39630882319,
        false,
        Some(("OnTrack", "On track")),
    ),
    (
        "UTC",
        "en-GB",
        "every",
        9229166004689,
        102.0,
        26784000000000,
        27022289173341,
        8961326004689,
        false,
        Some(("UsedUp", "Used up")),
    ),
    (
        "UTC",
        "en-GB",
        "every",
        6166197714471,
        62.0,
        6048000000000,
        8248318562094,
        6105717714471,
        false,
        Some(("OnTrack", "Close to limit")),
    ),
    (
        "UTC",
        "en-GB",
        "every",
        2204045308968,
        93.0,
        864000000000,
        3041261753044,
        2204045308968,
        false,
        Some(("TooEarly", "Too early")),
    ),
    (
        "UTC",
        "en-US",
        "every",
        1471902475660,
        64.0,
        6048000000000,
        3948111676922,
        -1552097524340,
        false,
        Some(("RunsOut", "Likely used up")),
    ),
    (
        "UTC",
        "en-GB",
        "weekdays",
        -1940703422335,
        73.1,
        180000000000,
        -1894505820629,
        -1942503422335,
        false,
        Some(("OnTrack", "Close to limit")),
    ),
    (
        "UTC",
        "en-US",
        "every",
        -2275273166102,
        0.0,
        180000000000,
        -2353445427696,
        -2365273166102,
        true,
        Some(("NotUsedYet", "Not used yet")),
    ),
    (
        "UTC",
        "en-GB",
        "weekdays",
        18773927863711,
        40.8,
        25920000000000,
        25586986066152,
        18773927863711,
        false,
        Some(("OnTrack", "On track")),
    ),
    (
        "UTC",
        "en-GB",
        "weekdays",
        680160054012,
        70.0,
        180000000000,
        782806239096,
        662160054012,
        false,
        Some(("RunsOut", "Runs out 07:05")),
    ),
    (
        "UTC",
        "en-US",
        "every",
        22643710752816,
        0.2,
        26784000000000,
        26435845464558,
        19965310752816,
        false,
        Some(("NotUsedYet", "Not used yet")),
    ),
    (
        "UTC",
        "en-GB",
        "every",
        4892937728932,
        93.16,
        26784000000000,
        24255822271962,
        2214537728932,
        false,
        Some(("RunsOut", "Likely used up")),
    ),
    (
        "UTC",
        "en-GB",
        "every",
        -409533009923,
        32.6,
        180000000000,
        -291815008281,
        -409533009923,
        false,
        Some(("OnTrack", "Close to limit")),
    ),
    (
        "UTC",
        "en-GB",
        "weekdays",
        2809845874994,
        43.87,
        864000000000,
        3390181903665,
        2809845874994,
        false,
        Some(("RunsOut", "Runs out Fri 04:07")),
    ),
    (
        "UTC",
        "en-GB",
        "every",
        -1224209456341,
        85.0,
        864000000000,
        -880044853255,
        -1224209456341,
        false,
        Some(("RunsOut", "Runs out 04:32")),
    ),
    (
        "UTC",
        "en-GB",
        "every",
        -1127775314200,
        0.0,
        180000000000,
        -1206928907515,
        -1217775314200,
        true,
        Some(("NotUsedYet", "Not used yet")),
    ),
    (
        "UTC",
        "en-GB",
        "weekdays",
        4313461078274,
        21.8,
        26784000000000,
        27914666311895,
        4313461078274,
        false,
        Some(("RunsOut", "Runs out 1 Dec 10:44")),
    ),
    (
        "UTC",
        "en-US",
        "every",
        14995386587345,
        69.2,
        26784000000000,
        26377397530642,
        14995386587345,
        false,
        Some(("RunsOut", "Runs out 4 Dec 6:57 PM")),
    ),
    (
        "UTC",
        "en-US",
        "weekdays",
        2634295973065,
        86.0,
        6048000000000,
        4536974886640,
        2634295973065,
        false,
        Some(("RunsOut", "Runs out Fri 3:02 AM")),
    ),
    (
        "UTC",
        "en-GB",
        "weekdays",
        -1891240493941,
        71.0,
        864000000000,
        -1637442423187,
        -1977640493941,
        false,
        Some(("RunsOut", "Runs out 11:00")),
    ),
    (
        "UTC",
        "en-US",
        "weekdays",
        18264604688329,
        96.42,
        26784000000000,
        25605936969714,
        15586204688329,
        false,
        Some(("RunsOut", "Likely used up")),
    ),
    (
        "UTC",
        "en-GB",
        "weekdays",
        -1533784638556,
        73.0,
        864000000000,
        -1236019625359,
        -1542424638556,
        false,
        Some(("RunsOut", "Runs out 22:53")),
    ),
    (
        "UTC",
        "en-GB",
        "weekdays",
        1367876418033,
        5.46,
        864000000000,
        2071191560984,
        1367876418033,
        false,
        Some(("OnTrack", "On track")),
    ),
    (
        "UTC",
        "en-GB",
        "weekdays",
        2357886438189,
        7.0,
        864000000000,
        2770462610782,
        2357886438189,
        false,
        Some(("OnTrack", "On track")),
    ),
    (
        "UTC",
        "en-US",
        "every",
        6798621058735,
        0.0,
        6048000000000,
        5433640069238,
        3774621058735,
        true,
        Some(("NotUsedYet", "Not used yet")),
    ),
    (
        "UTC",
        "en-GB",
        "every",
        3739601177052,
        30.32,
        6048000000000,
        6932155599426,
        3739601177052,
        false,
        Some(("OnTrack", "On track")),
    ),
    (
        "UTC",
        "en-US",
        "every",
        2909535652988,
        89.0,
        26784000000000,
        26317167409069,
        2909535652988,
        false,
        Some(("RunsOut", "Runs out Fri 8:24 AM")),
    ),
    (
        "UTC",
        "en-GB",
        "every",
        1471974982871,
        73.71,
        864000000000,
        1940236057411,
        1471974982871,
        false,
        Some(("RunsOut", "Runs out 08:48")),
    ),
    (
        "UTC",
        "en-GB",
        "every",
        10803858678626,
        21.0,
        26784000000000,
        28528708940446,
        8125458678626,
        false,
        Some(("OnTrack", "On track")),
    ),
    (
        "UTC",
        "en-GB",
        "weekdays",
        2897831188781,
        64.7,
        6048000000000,
        3697874650686,
        2837351188781,
        false,
        Some(("OnTrack", "On track")),
    ),
    (
        "UTC",
        "en-US",
        "weekdays",
        26079437271197,
        0.0,
        25920000000000,
        25569521161937,
        13119437271197,
        true,
        Some(("NotUsedYet", "Not used yet")),
    ),
    (
        "UTC",
        "en-US",
        "weekdays",
        -2015887243095,
        10.0,
        864000000000,
        -1579653096838,
        -2102287243095,
        false,
        Some(("OnTrack", "On track")),
    ),
    (
        "UTC",
        "en-US",
        "every",
        1348568866758,
        84.4,
        864000000000,
        1622627058400,
        916568866758,
        false,
        Some(("RunsOut", "Likely used up")),
    ),
    (
        "UTC",
        "en-GB",
        "weekdays",
        7946437615289,
        0.0,
        6048000000000,
        5205421819691,
        4922437615289,
        true,
        Some(("NotUsedYet", "Not used yet")),
    ),
    (
        "UTC",
        "en-GB",
        "weekdays",
        12503275698022,
        27.4,
        25920000000000,
        26404239673440,
        12503275698022,
        false,
        Some(("OnTrack", "On track")),
    ),
    (
        "UTC",
        "en-US",
        "every",
        19066929732336,
        54.2,
        25920000000000,
        24384360507516,
        16474929732336,
        false,
        Some(("OnTrack", "On track")),
    ),
    (
        "UTC",
        "en-GB",
        "every",
        -1922263476956,
        66.5,
        180000000000,
        -1780486783263,
        -1924063476956,
        false,
        Some(("RunsOut", "Runs out 07:03")),
    ),
    (
        "UTC",
        "en-GB",
        "weekdays",
        1392055396742,
        55.0,
        180000000000,
        1433899981266,
        1392055396742,
        false,
        Some(("OnTrack", "On track")),
    ),
    (
        "UTC",
        "en-GB",
        "weekdays",
        2674261332093,
        62.5,
        864000000000,
        3060287350288,
        2674261332093,
        false,
        Some(("RunsOut", "Runs out 22:15")),
    ),
    (
        "UTC",
        "en-GB",
        "every",
        18955773103987,
        86.0,
        25920000000000,
        24635134243304,
        18955773103987,
        false,
        Some(("RunsOut", "Runs out Sat 06:04")),
    ),
    (
        "UTC",
        "en-US",
        "every",
        1239098697669,
        4.2,
        864000000000,
        1536244771157,
        1239098697669,
        false,
        Some(("OnTrack", "On track")),
    ),
    (
        "UTC",
        "en-US",
        "every",
        -500592725586,
        97.09,
        180000000000,
        -449039430585,
        -502392725586,
        false,
        Some(("RunsOut", "Runs out 10:09 PM")),
    ),
    (
        "UTC",
        "en-GB",
        "every",
        4839646309451,
        91.09,
        6048000000000,
        8067944781175,
        4839646309451,
        false,
        Some(("RunsOut", "Runs out 10:05")),
    ),
    (
        "UTC",
        "en-US",
        "weekdays",
        6001283165769,
        22.9,
        25920000000000,
        25781029427531,
        6001283165769,
        false,
        Some(("OnTrack", "Close to limit")),
    ),
    (
        "UTC",
        "en-GB",
        "every",
        1566080479050,
        0.0,
        864000000000,
        1537558150332,
        1134080479050,
        true,
        Some(("NotUsedYet", "Not used yet")),
    ),
    (
        "UTC",
        "en-GB",
        "weekdays",
        178236003832,
        84.0,
        864000000000,
        666966697540,
        178236003832,
        false,
        Some(("RunsOut", "Runs out 18:56")),
    ),
    (
        "UTC",
        "en-GB",
        "every",
        16761888869139,
        103.32,
        26784000000000,
        27087005165388,
        14083488869139,
        false,
        Some(("UsedUp", "Used up")),
    ),
    (
        "UTC",
        "en-US",
        "weekdays",
        -2113783920532,
        64.0,
        864000000000,
        -1401935948286,
        -2113783920532,
        false,
        Some(("RunsOut", "Runs out 3:39 AM")),
    ),
    (
        "UTC",
        "en-GB",
        "weekdays",
        26234617408514,
        74.0,
        25920000000000,
        28039683961488,
        25975417408514,
        false,
        Some(("OnTrack", "On track")),
    ),
    (
        "UTC",
        "en-US",
        "every",
        804307861772,
        104.0,
        864000000000,
        1121743250389,
        804307861772,
        false,
        Some(("UsedUp", "Used up")),
    ),
    (
        "UTC",
        "en-US",
        "every",
        20828113448310,
        48.0,
        25920000000000,
        26713371868511,
        18236113448310,
        false,
        Some(("OnTrack", "On track")),
    ),
    (
        "UTC",
        "en-GB",
        "weekdays",
        442992140241,
        43.3,
        26784000000000,
        24253211715869,
        442992140241,
        false,
        Some(("RunsOut", "Runs out Wed 21:37")),
    ),
    (
        "UTC",
        "en-US",
        "every",
        468662094067,
        23.9,
        864000000000,
        831720556652,
        36662094067,
        false,
        Some(("RunsOut", "Likely used up")),
    ),
    (
        "UTC",
        "en-GB",
        "every",
        19121564336995,
        14.0,
        26784000000000,
        29017999419195,
        5729564336995,
        false,
        Some(("RunsOut", "Runs out 10 Dec 23:37")),
    ),
    (
        "UTC",
        "en-GB",
        "every",
        3518823238470,
        41.0,
        25920000000000,
        23650410510640,
        3259623238470,
        false,
        Some(("RunsOut", "Runs out 22 Nov 11:33")),
    ),
    (
        "UTC",
        "en-US",
        "weekdays",
        4068872982579,
        94.0,
        6048000000000,
        5237403456995,
        4008392982579,
        false,
        Some(("OnTrack", "Close to limit")),
    ),
    (
        "Australia/Lord_Howe",
        "en-GB",
        "weekdays",
        12893400816481,
        51.6,
        26784000000000,
        24711705196753,
        12893400816481,
        false,
        Some(("OnTrack", "Close to limit")),
    ),
    (
        "+05:45",
        "en-GB",
        "every",
        425882357868,
        39.0,
        864000000000,
        642047522963,
        425882357868,
        false,
        Some(("OnTrack", "On track")),
    ),
    (
        "America/Havana",
        "en-US",
        "weekdays",
        -2064215551146,
        0.0,
        180000000000,
        -2081055386540,
        -2154215551146,
        true,
        Some(("NotUsedYet", "Not used yet")),
    ),
    (
        "America/Santiago",
        "en-US",
        "weekdays",
        21758723658570,
        31.9,
        26784000000000,
        26265890113418,
        21490883658570,
        false,
        Some(("OnTrack", "On track")),
    ),
    (
        "America/Santiago",
        "en-GB",
        "every",
        4918159011545,
        37.0,
        6048000000000,
        6605842368995,
        4918159011545,
        false,
        Some(("OnTrack", "On track")),
    ),
    (
        "+09:00",
        "en-US",
        "weekdays",
        -543616015250,
        81.8,
        26784000000000,
        25058774565035,
        -543616015250,
        false,
        Some(("TooEarly", "Too early")),
    ),
    (
        "+05:45",
        "en-GB",
        "every",
        31656057633028,
        0.0,
        26784000000000,
        25255211367247,
        18264057633028,
        true,
        Some(("NotUsedYet", "Not used yet")),
    ),
    (
        "+05:45",
        "en-US",
        "weekdays",
        4985029902421,
        55.31,
        6048000000000,
        6421058944699,
        4380229902421,
        false,
        Some(("OnTrack", "On track")),
    ),
    (
        "America/Santiago",
        "en-GB",
        "every",
        7720788319496,
        0.0,
        6048000000000,
        4995391206045,
        4696788319496,
        true,
        Some(("NotUsedYet", "Not used yet")),
    ),
    (
        "Australia/Lord_Howe",
        "en-GB",
        "every",
        4578990463402,
        81.88,
        25920000000000,
        25749262882017,
        4578990463402,
        false,
        Some(("RunsOut", "Runs out Mon 11:23")),
    ),
    (
        "America/Santiago",
        "en-US",
        "every",
        32027398589709,
        0.0,
        25920000000000,
        25822846932243,
        19067398589709,
        true,
        Some(("NotUsedYet", "Not used yet")),
    ),
    (
        "Australia/Lord_Howe",
        "en-US",
        "every",
        1882813594937,
        102.0,
        864000000000,
        2232749466959,
        1882813594937,
        false,
        Some(("UsedUp", "Used up")),
    ),
    (
        "Australia/Lord_Howe",
        "en-US",
        "weekdays",
        5282061869220,
        98.67,
        26784000000000,
        26786919700697,
        5014221869220,
        false,
        Some(("RunsOut", "Likely used up")),
    ),
    (
        "+05:45",
        "en-US",
        "weekdays",
        13462004408221,
        45.0,
        26784000000000,
        28136021025159,
        13462004408221,
        false,
        Some(("RunsOut", "Runs out 11 Dec 1:30 PM")),
    ),
    (
        "Australia/Lord_Howe",
        "en-US",
        "every",
        19390041765759,
        88.9,
        26784000000000,
        24513345386168,
        19390041765759,
        false,
        Some(("RunsOut", "Runs out Sat 12:44 PM")),
    ),
    (
        "Europe/Lisbon",
        "en-US",
        "weekdays",
        13484428544305,
        91.0,
        25920000000000,
        25088035159482,
        13484428544305,
        false,
        Some(("RunsOut", "Runs out Thu 7:18 AM")),
    ),
    (
        "America/Havana",
        "en-US",
        "every",
        2001016511012,
        89.84,
        864000000000,
        2721967050655,
        1992376511012,
        false,
        Some(("RunsOut", "Runs out 3:45 PM")),
    ),
    (
        "Europe/Lisbon",
        "en-GB",
        "every",
        14977265603798,
        13.62,
        26784000000000,
        26310642837217,
        14977265603798,
        false,
        Some(("OnTrack", "On track")),
    ),
    (
        "UTC",
        "en-US",
        "weekdays",
        1946717637524,
        64.8,
        25920000000000,
        25957255044474,
        1946717637524,
        false,
        Some(("RunsOut", "Runs out Thu 10:53 PM")),
    ),
    (
        "+09:00",
        "en-US",
        "weekdays",
        -235477224241,
        83.3,
        180000000000,
        -73782259620,
        -235477224241,
        false,
        Some(("RunsOut", "Runs out 2:33 PM")),
    ),
    (
        "America/Santiago",
        "en-US",
        "weekdays",
        3919651782806,
        90.3,
        6048000000000,
        5022125481280,
        895651782806,
        false,
        Some(("RunsOut", "Likely used up")),
    ),
    (
        "America/Santiago",
        "en-GB",
        "weekdays",
        -564149237946,
        69.0,
        864000000000,
        -361533400878,
        -996149237946,
        false,
        Some(("RunsOut", "Likely used up")),
    ),
    (
        "Australia/Lord_Howe",
        "en-GB",
        "weekdays",
        8732021447748,
        89.0,
        26784000000000,
        27487576310738,
        8732021447748,
        false,
        Some(("RunsOut", "Runs out 23:11")),
    ),
    (
        "Australia/Lord_Howe",
        "en-GB",
        "weekdays",
        10257264436313,
        0.0,
        6048000000000,
        7338446731983,
        7233264436313,
        true,
        Some(("NotUsedYet", "Not used yet")),
    ),
    (
        "UTC",
        "en-US",
        "weekdays",
        23719972119543,
        19.0,
        25920000000000,
        28054524049229,
        23719972119543,
        false,
        Some(("OnTrack", "On track")),
    ),
    (
        "Australia/Lord_Howe",
        "en-GB",
        "weekdays",
        21564996847871,
        97.6,
        26784000000000,
        27734431592550,
        8172996847871,
        false,
        Some(("RunsOut", "Likely used up")),
    ),
    (
        "-05:00",
        "en-US",
        "weekdays",
        18433175241231,
        84.96,
        25920000000000,
        24086997725697,
        18173975241231,
        false,
        Some(("RunsOut", "Runs out Thu 12:56 AM")),
    ),
    (
        "America/Santiago",
        "en-US",
        "weekdays",
        340493766087,
        63.6,
        26784000000000,
        24229308714123,
        72653766087,
        false,
        Some(("TooEarly", "Too early")),
    ),
    (
        "UTC",
        "en-US",
        "every",
        23866993328172,
        29.6,
        26784000000000,
        25202401010542,
        23866993328172,
        false,
        Some(("OnTrack", "On track")),
    ),
    (
        "America/Santiago",
        "en-US",
        "weekdays",
        14092277521551,
        44.6,
        26784000000000,
        26247718587862,
        14092277521551,
        false,
        Some(("OnTrack", "On track")),
    ),
    (
        "UTC",
        "en-US",
        "every",
        1706400000000,
        40.0,
        6048000000000,
        5940000000000,
        1706400000000,
        false,
        Some(("RunsOut", "Runs out Sat 3:00 PM")),
    ),
    (
        "+09:00",
        "en-GB",
        "weekdays",
        -11495400000000,
        47.0,
        25920000000000,
        6120000000000,
        -11505600000000,
        false,
        Some(("RunsOut", "Runs out 5 Nov 22:53")),
    ),
    (
        "-05:00",
        "en-US",
        "weekdays",
        2328720000000,
        54.0,
        6048000000000,
        6300000000000,
        2308320000000,
        false,
        Some(("RunsOut", "Runs out Fri 11:46 PM")),
    ),
    (
        "+05:45",
        "en-GB",
        "every",
        -10078200000000,
        61.0,
        25920000000000,
        6480000000000,
        -10108800000000,
        false,
        Some(("RunsOut", "Runs out Wed 22:40")),
    ),
    (
        "Europe/Lisbon",
        "en-US",
        "weekdays",
        2951040000000,
        68.0,
        6048000000000,
        6660000000000,
        2910240000000,
        false,
        Some(("RunsOut", "Runs out Mon 2:52 AM")),
    ),
    (
        "America/Santiago",
        "en-GB",
        "weekdays",
        -8661000000000,
        75.0,
        25920000000000,
        6840000000000,
        -8712000000000,
        false,
        Some(("RunsOut", "Runs out Wed 09:20")),
    ),
    (
        "America/Havana",
        "en-US",
        "every",
        3573360000000,
        82.0,
        6048000000000,
        7020000000000,
        3512160000000,
        false,
        Some(("RunsOut", "Runs out Sat 1:02 AM")),
    ),
    (
        "Australia/Lord_Howe",
        "en-GB",
        "weekdays",
        -7243800000000,
        89.0,
        25920000000000,
        7200000000000,
        -7315200000000,
        false,
        Some(("RunsOut", "Runs out Tue 04:47")),
    ),
    (
        "UTC",
        "en-US",
        "weekdays",
        4195680000000,
        41.0,
        6048000000000,
        7380000000000,
        4114080000000,
        false,
        Some(("OnTrack", "On track")),
    ),
    (
        "+09:00",
        "en-GB",
        "every",
        -5826600000000,
        48.0,
        25920000000000,
        7560000000000,
        -5918400000000,
        false,
        Some(("OnTrack", "Close to limit")),
    ),
    (
        "-05:00",
        "en-US",
        "weekdays",
        4818000000000,
        55.0,
        6048000000000,
        7740000000000,
        4716000000000,
        false,
        Some(("OnTrack", "Close to limit")),
    ),
    (
        "+05:45",
        "en-GB",
        "weekdays",
        -4409400000000,
        62.0,
        25920000000000,
        7920000000000,
        -4521600000000,
        false,
        Some(("RunsOut", "Runs out 13 Nov 14:46")),
    ),
    (
        "Europe/Lisbon",
        "en-US",
        "every",
        5440320000000,
        69.0,
        6048000000000,
        8100000000000,
        5317920000000,
        false,
        Some(("RunsOut", "Runs out Tue 8:28 AM")),
    ),
    (
        "America/Santiago",
        "en-GB",
        "weekdays",
        -2992200000000,
        76.0,
        25920000000000,
        8280000000000,
        -3124800000000,
        false,
        Some(("RunsOut", "Runs out Wed 19:12")),
    ),
    (
        "America/Havana",
        "en-US",
        "weekdays",
        6062640000000,
        83.0,
        6048000000000,
        8460000000000,
        5919840000000,
        false,
        Some(("RunsOut", "Runs out 2:33 PM")),
    ),
    (
        "Australia/Lord_Howe",
        "en-GB",
        "every",
        -1575000000000,
        90.0,
        25920000000000,
        8640000000000,
        -1728000000000,
        false,
        Some(("RunsOut", "Runs out Mon 23:00")),
    ),
    (
        "UTC",
        "en-US",
        "weekdays",
        6684960000000,
        42.0,
        6048000000000,
        8820000000000,
        6521760000000,
        false,
        Some(("OnTrack", "Close to limit")),
    ),
    (
        "+09:00",
        "en-GB",
        "weekdays",
        -157800000000,
        49.0,
        25920000000000,
        9000000000000,
        -331200000000,
        false,
        Some(("OnTrack", "On track")),
    ),
    (
        "-05:00",
        "en-US",
        "every",
        7307280000000,
        56.0,
        6048000000000,
        9180000000000,
        7123680000000,
        false,
        Some(("OnTrack", "On track")),
    ),
    (
        "+05:45",
        "en-GB",
        "weekdays",
        1259400000000,
        63.0,
        25920000000000,
        9360000000000,
        1065600000000,
        false,
        Some(("OnTrack", "Close to limit")),
    ),
    (
        "Europe/Lisbon",
        "en-US",
        "weekdays",
        5510400000000,
        70.0,
        6048000000000,
        9540000000000,
        5306400000000,
        false,
        Some(("RunsOut", "Runs out Mon 4:42 AM")),
    ),
    (
        "America/Santiago",
        "en-GB",
        "every",
        -7691400000000,
        77.0,
        25920000000000,
        9720000000000,
        -7905600000000,
        false,
        Some(("RunsOut", "Runs out Tue 02:13")),
    ),
    (
        "America/Havana",
        "en-US",
        "weekdays",
        6132720000000,
        84.0,
        6048000000000,
        9900000000000,
        5908320000000,
        false,
        Some(("RunsOut", "Likely used up")),
    ),
    (
        "Australia/Lord_Howe",
        "en-GB",
        "weekdays",
        -6274200000000,
        91.0,
        25920000000000,
        10080000000000,
        -6508800000000,
        false,
        Some(("RunsOut", "Runs out Tue 02:20")),
    ),
    (
        "UTC",
        "en-US",
        "every",
        6755040000000,
        43.0,
        6048000000000,
        10260000000000,
        6510240000000,
        false,
        Some(("RunsOut", "Runs out Fri 1:27 PM")),
    ),
    (
        "+09:00",
        "en-GB",
        "weekdays",
        -4857000000000,
        50.0,
        25920000000000,
        10440000000000,
        -5112000000000,
        false,
        Some(("RunsOut", "Runs out 13 Nov 23:00")),
    ),
    (
        "-05:00",
        "en-US",
        "weekdays",
        7377360000000,
        57.0,
        6048000000000,
        10620000000000,
        7112160000000,
        false,
        Some(("RunsOut", "Runs out Wed 4:08 PM")),
    ),
    (
        "+05:45",
        "en-GB",
        "every",
        -3439800000000,
        64.0,
        25920000000000,
        10800000000000,
        -3715200000000,
        false,
        Some(("RunsOut", "Runs out 12 Nov 20:45")),
    ),
    (
        "Europe/Lisbon",
        "en-US",
        "weekdays",
        7999680000000,
        71.0,
        6048000000000,
        10980000000000,
        7714080000000,
        false,
        Some(("RunsOut", "Runs out Thu 10:05 AM")),
    ),
    (
        "America/Santiago",
        "en-GB",
        "weekdays",
        -2022600000000,
        78.0,
        25920000000000,
        11160000000000,
        -2318400000000,
        false,
        Some(("RunsOut", "Runs out Wed 15:00")),
    ),
];

#[test]
fn for_limit_answers_as_the_csharp_did() {
    for (zone, culture, days, now, percent, window, resets, observed, is_reset, expected) in ROWS {
        let clock = match *culture {
            "en-US" => en_us(),
            _ => en_gb(),
        };
        let days = match *days {
            "every" => PaceDays::EveryDay,
            _ => PaceDays::Weekdays,
        };
        let mut limit = Limit::new(
            "Claude Code",
            LimitKind::Weekly,
            "Weekly",
            *percent,
            maybe_at(*resets),
            at_ticks(*observed),
            *is_reset,
        );
        limit.window = (*window != NONE).then(|| span(*window));
        let actual =
            limit_status::for_limit(&limit, at_ticks(*now), &oracle_zone(zone), &clock, days)
                .map(|status| (format!("{:?}", status.kind), status.text));
        let expected = expected.map(|(kind, text)| (kind.to_string(), text.to_string()));
        assert_eq!(
            actual, expected,
            "{zone} {culture} {days:?} at {now}: {percent}% window {window} resets {resets} observed {observed} reset {is_reset}"
        );
    }
}

#[test]
fn the_rows_hold_every_kind_of_badge_and_none() {
    for kind in [
        "OnTrack",
        "RunsOut",
        "UsedUp",
        "NotUsedYet",
        "TooEarly",
        "Resetting",
    ] {
        assert!(
            ROWS.iter()
                .any(|row| row.9.is_some_and(|answer| answer.0 == kind)),
            "{kind}"
        );
    }
    assert!(ROWS.iter().any(|row| row.9.is_none()));
    assert!(
        ROWS.iter()
            .any(|row| row.9.is_some_and(|answer| answer.1 == "Likely used up"))
    );
}

#[test]
fn under_two_percent_says_just_started_once_one_percent_shows() {
    let said = |percent, is_reset| {
        let limit = make(percent, Some(five()), Some(TimeDelta::hours(2)), is_reset);
        for_limit(&limit).unwrap()
    };
    for (percent, is_reset, words) in [
        (0.0, false, "Not used yet"),
        (0.9, false, "Not used yet"),
        (1.0, false, "Just started"),
        (1.99, false, "Just started"),
        (1.0, true, "Not used yet"),
    ] {
        assert_eq!(
            Some(said(percent, is_reset)),
            status(StatusKind::NotUsedYet, words),
            "{percent} {is_reset}"
        );
    }
}

#[test]
fn a_forecast_of_90_or_more_is_close_to_limit() {
    // Half way through the window, so the forecast is twice what is used.
    let said = |percent| {
        let limit = make(percent, Some(five()), Some(TimeDelta::minutes(150)), false);
        for_limit(&limit).unwrap()
    };
    for (percent, words) in [
        (44.7, "On track"),
        (44.75, "Close to limit"),
        (50.0, "Close to limit"),
    ] {
        assert_eq!(
            Some(said(percent)),
            status(StatusKind::OnTrack, words),
            "{percent}"
        );
    }
}
