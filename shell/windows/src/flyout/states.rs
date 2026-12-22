//! The states of the flyout's card the pictures and their tests draw: fixed limits at a fixed
//! clock in the UTC zone, so the badges and the resets-in text are Core's and never change.
use chrono::{DateTime, TimeDelta, Utc};
use sobreiro_core::display::flyout_model::{FlyoutModel, FlyoutOptions};
use sobreiro_core::display::{ClockFormat, Zone};
use sobreiro_core::limits::providers::{CLAUDE, COPILOT};
use sobreiro_core::limits::{Limit, LimitKind};
use sobreiro_core::polling::ProviderState;

/// Monday 16 November 2026, 20:00 UTC.
const NOW: i64 = 1_794_859_200;

fn now() -> DateTime<Utc> {
    DateTime::from_timestamp(NOW, 0).unwrap_or_default()
}

fn clock() -> ClockFormat {
    ClockFormat {
        pattern: "h:mm tt".to_string(),
        am: "AM".to_string(),
        pm: "PM".to_string(),
    }
}

/// A limit read a minute ago that resets `resets_in` from now, in a window of `window`.
fn limit(
    kind: LimitKind,
    label: &'static str,
    percent: f64,
    resets_in: TimeDelta,
    window: TimeDelta,
) -> Limit {
    let provider = if kind == LimitKind::Credits {
        COPILOT
    } else {
        CLAUDE
    };
    let mut limit = Limit::new(
        provider,
        kind,
        label,
        percent,
        Some(now() + resets_in),
        now() - TimeDelta::minutes(1),
        false,
    );
    limit.window = Some(window);
    limit
}

fn session(percent: f64, resets_in: TimeDelta) -> Limit {
    limit(
        LimitKind::Session,
        "Session",
        percent,
        resets_in,
        TimeDelta::hours(5),
    )
}

fn weekly(percent: f64, resets_in: TimeDelta) -> Limit {
    limit(
        LimitKind::Weekly,
        "Weekly",
        percent,
        resets_in,
        TimeDelta::days(7),
    )
}

/// One model's weekly limit.
fn model_week(name: &str, percent: f64, resets_in: TimeDelta) -> Limit {
    let mut limit = limit(
        LimitKind::ModelWeekly,
        "Weekly",
        percent,
        resets_in,
        TimeDelta::days(7),
    );
    limit.label = format!("Weekly · {name}").into();
    limit
}

/// The AI credits at a percent of a budget of 15,000 in a 30 day month, with the figures for the
/// detail line.
fn credits(percent: f64, resets_in: TimeDelta) -> Limit {
    let mut credits = limit(
        LimitKind::Credits,
        "AI credits",
        percent,
        resets_in,
        TimeDelta::days(30),
    );
    credits.credit_budget = Some(15_000.0);
    credits.used_credits = Some(15_000.0 * percent / 100.0);
    credits
}

fn spend() -> Limit {
    let mut spend = limit(
        LimitKind::Spend,
        "Spend",
        42.0,
        TimeDelta::days(12),
        TimeDelta::days(30),
    );
    spend.used_usd = Some(21.0);
    spend.limit_usd = Some(50.0);
    spend.period = Some("monthly".to_string());
    spend
}

fn calm() -> Vec<Limit> {
    vec![
        session(15.0, TimeDelta::minutes(141)),
        weekly(45.0, TimeDelta::hours(74)),
    ]
}

fn model(limits: &[Limit], show_claude: bool, note: Option<&str>) -> FlyoutModel {
    let options = FlyoutOptions {
        show_claude,
        copilot_note: note.map(str::to_string),
        ..FlyoutOptions::default()
    };
    built(limits, &options)
}

fn built(limits: &[Limit], options: &FlyoutOptions) -> FlyoutModel {
    FlyoutModel::from(limits, now(), &Zone::utc(), &clock(), options)
}

/// Core's longest sentences: Live usage's when Anthropic's answer is not understood, which the
/// footer takes after its age, and Copilot's likewise as the note.
const LONG_NOTE: &str = "GitHub's usage address refused the request, or sent an answer this Sobreiro can't read. If it keeps happening, get a newer Sobreiro.";

/// Claude's card with the session limit as given, the weekly one on track.
fn badge(percent: f64, resets_in: TimeDelta) -> FlyoutModel {
    model(
        &[
            session(percent, resets_in),
            weekly(45.0, TimeDelta::hours(74)),
        ],
        true,
        None,
    )
}

/// Every state, by the name its pictures carry.
pub fn states() -> Vec<(&'static str, FlyoutModel)> {
    let two_hours = TimeDelta::hours(2);
    let copilot = credits(17.0, TimeDelta::hours(490));
    let mut both = calm();
    both.push(copilot.clone());
    let mut per_model = calm();
    per_model.push(model_week("Fable", 72.0, TimeDelta::hours(74)));
    let mut long_model = calm();
    long_model.push(model_week(&"W".repeat(24), 72.0, TimeDelta::hours(74)));
    let mut with_spend = calm();
    with_spend.push(spend());
    // A spend reading that has no reset time: no badge and no resets-in line above the detail.
    let mut no_reset = spend();
    no_reset.resets_at = None;
    let mut spend_alone = calm();
    spend_alone.push(no_reset);
    vec![
        ("claude-only", model(&calm(), true, None)),
        (
            "copilot-only",
            model(std::slice::from_ref(&copilot), false, None),
        ),
        ("both", model(&both, true, None)),
        ("with-spend", model(&with_spend, true, None)),
        ("per-model", model(&per_model, true, None)),
        // The longest name a model's row can carry, in the widest letter.
        ("long-model", model(&long_model, true, None)),
        ("no-reading", model(&[], true, None)),
        // Nothing used and everything used: the bars empty and full.
        (
            "empty-and-full",
            model(
                &[
                    session(0.0, TimeDelta::minutes(141)),
                    weekly(100.0, TimeDelta::hours(74)),
                ],
                true,
                None,
            ),
        ),
        ("badge-on-track", badge(15.0, TimeDelta::minutes(141))),
        // The weekly limit at 62% with 56 h left of 7 days: on track, forecast 93%, near the end.
        (
            "near-end",
            model(
                &[
                    session(15.0, TimeDelta::minutes(141)),
                    weekly(62.0, TimeDelta::hours(56)),
                ],
                true,
                None,
            ),
        ),
        // The weekly limit at 75% and at 93% used with a day and 8 h left: on track, forecast about
        // 88% and 98%, the second near the end.
        (
            "week-75",
            model(
                &[
                    session(15.0, TimeDelta::minutes(141)),
                    weekly(75.0, TimeDelta::hours(24)),
                ],
                true,
                None,
            ),
        ),
        (
            "week-93",
            model(
                &[
                    session(15.0, TimeDelta::minutes(141)),
                    weekly(93.0, TimeDelta::hours(8)),
                ],
                true,
                None,
            ),
        ),
        // Half the session used, read at half way through it: on track, forecast exactly 100%.
        ("on-track-100", badge(50.0, TimeDelta::minutes(149))),
        ("badge-runs-out", badge(70.0, two_hours)),
        ("badge-likely-used-up", badge(99.5, two_hours)),
        ("badge-used-up", badge(100.0, two_hours)),
        ("badge-not-used-yet", badge(0.0, TimeDelta::minutes(141))),
        ("badge-just-started", badge(1.0, TimeDelta::minutes(141))),
        ("badge-too-early", badge(30.0, TimeDelta::minutes(290))),
        ("badge-resetting", badge(30.0, TimeDelta::seconds(20))),
        // 41% at 11 of 30 days runs out in the first days of December, over 17 days on: the
        // badge is long and the resets-in text no longer fits beside it.
        (
            "far-runs-out",
            model(&[credits(41.0, TimeDelta::hours(442))], false, None),
        ),
        (
            "long-footer",
            built(
                &calm(),
                &FlyoutOptions {
                    live: ProviderState::BadAnswer,
                    ..FlyoutOptions::default()
                },
            ),
        ),
        (
            "long-note",
            model(std::slice::from_ref(&copilot), false, Some(LONG_NOTE)),
        ),
        ("spend-no-reset", model(&spend_alone, true, None)),
        (
            "copilot-note",
            model(
                &[copilot],
                false,
                Some("From the Copilot CLI, as of 9:25 AM."),
            ),
        ),
    ]
}
