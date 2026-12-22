//! The weekly limits of single models, from Live usage: how they are read, listed, drawn and
//! told, and that no file keeps them but the alerts' marks.
use std::sync::atomic::AtomicBool;

use chrono::{DateTime, TimeDelta, Utc};
use sobreiro_core::alerts::alert_policy;
use sobreiro_core::alerts::alert_state::{AlertMark, AlertState};
use sobreiro_core::display::flyout_model::{FlyoutModel, FlyoutOptions};
use sobreiro_core::display::{PaceDays, Zone, tooltip_text};
use sobreiro_core::limits::{Limit, LimitKind, limit_list};
use sobreiro_core::live::claude_provider::ClaudeProvider;
use sobreiro_core::live::live_poll::{LivePollResult, PollOutcome};
use sobreiro_core::live::live_schedule::LiveSchedule;
use sobreiro_core::live::usage_api_json::{self, ModelLimit};
use sobreiro_core::polling::{Provider, ProviderState};
use sobreiro_core::usage::{LimitWindow, RateLimits};

use crate::{TestFolder, en_gb, time};

fn now() -> DateTime<Utc> {
    time("2026-11-09T12:00:00Z")
}

/// One entry of the `limits` list, for one model, with `scope` as written.
fn scoped(scope: &str, percent: u32) -> String {
    format!(
        "{{\"group\":\"weekly\",\"percent\":{percent},\
         \"resets_at\":\"2026-11-12T12:00:00Z\",\"scope\":{scope}}}"
    )
}

fn reply_of(entries: &[String]) -> String {
    format!("{{\"limits\":[{}]}}", entries.join(","))
}

fn names(models: &[ModelLimit]) -> Vec<&str> {
    models.iter().map(|model| model.model.as_str()).collect()
}

fn model(name: &str, percent: f64) -> ModelLimit {
    ModelLimit {
        model: name.to_string(),
        window: LimitWindow {
            used_percentage: percent,
            resets_at: Some(now() + TimeDelta::days(3)),
            observed_at: None,
        },
    }
}

fn readings() -> RateLimits {
    let window = |percent| LimitWindow {
        used_percentage: percent,
        resets_at: Some(now() + TimeDelta::days(3)),
        observed_at: Some(now()),
    };
    RateLimits {
        five_hour: Some(window(15.0)),
        seven_day: Some(window(45.0)),
        spend: None,
    }
}

/// Session and weekly, and these models.
fn listed(models: &[ModelLimit]) -> Vec<Limit> {
    let mut list = vec![
        claude(LimitKind::Session, "Session", 15.0),
        claude(LimitKind::Weekly, "Weekly", 45.0),
    ];
    limit_list::add_models(&mut list, models, now(), now());
    list
}

fn claude(kind: LimitKind, label: &'static str, percent: f64) -> Limit {
    Limit::new(
        "Claude Code",
        kind,
        label,
        percent,
        Some(now() + TimeDelta::hours(2)),
        now(),
        false,
    )
}

#[test]
fn a_model_is_read_from_a_text_or_from_its_display_name() {
    let json = reply_of(&[
        scoped("{\"model\":\"Fable\"}", 72),
        scoped("{\"model\":{\"id\":\"x\",\"display_name\":\"Opus\"}}", 10),
    ]);
    let models = usage_api_json::models(&json);
    assert_eq!(names(&models), ["Fable", "Opus"]);
    assert_eq!(models[0].window.used_percentage, 72.0);
    assert_eq!(
        models[0].window.resets_at,
        Some(time("2026-11-12T12:00:00Z"))
    );
}

#[test]
fn other_scopes_and_groups_are_ignored() {
    let session = scoped("{\"model\":\"A\"}", 1).replace("weekly", "session");
    let json = reply_of(&[
        session,
        scoped("{\"surface\":\"web\"}", 2),
        scoped("{\"model\":{\"id\":\"x\"}}", 3),
        scoped("{\"model\":7}", 4),
        scoped("\"Fable\"", 5),
        scoped("null", 6),
        "{\"group\":\"weekly\",\"scope\":{\"model\":\"NoPercent\"}}".to_string(),
    ]);
    assert!(usage_api_json::models(&json).is_empty());
}

#[test]
fn models_are_capped_in_number_and_in_length_and_cleaned() {
    let long = "é".repeat(40);
    let entries: Vec<String> = [
        "  ",
        "\\u0007\\u202e",
        "A\\nB\\u202eC",
        "A\\nB\\u202eC",
        long.as_str(),
        "D",
        "E",
        "F",
    ]
    .iter()
    .map(|name| scoped(&format!("{{\"model\":\"{name}\"}}"), 1))
    .collect();
    let models = usage_api_json::models(&reply_of(&entries));
    assert_eq!(names(&models), ["ABC", &"é".repeat(24), "D", "E"]);
}

#[test]
fn a_name_of_unseen_characters_is_no_name() {
    let unseen = "\\u2060\\u00ad\\u061c\\ufeff\\u200b\\u180e";
    let entries = [
        scoped(&format!("{{\"model\":\"{unseen}\"}}"), 1),
        scoped("{\"model\":\"Fable\"}", 2),
        scoped(&format!("{{\"model\":\"Fa{unseen}ble\"}}"), 3),
    ];
    let models = usage_api_json::models(&reply_of(&entries));
    assert_eq!(names(&models), ["Fable"]);
}

#[test]
fn they_stand_under_weekly_and_above_spend_in_the_order_given() {
    let mut list = vec![
        claude(LimitKind::Weekly, "Weekly", 45.0),
        claude(LimitKind::Spend, "Spend", 5.0),
    ];
    limit_list::add_models(
        &mut list,
        &[model("Zed", 1.0), model("Ada", 2.0)],
        now(),
        now(),
    );
    let labels: Vec<&str> = list.iter().map(|limit| limit.label.as_ref()).collect();
    assert_eq!(labels, ["Weekly", "Weekly · Zed", "Weekly · Ada", "Spend"]);
    assert_eq!(list[1].window, Some(TimeDelta::days(7)));
}

#[test]
fn the_flyout_has_a_row_for_each_and_weekly_is_never_one_of_them() {
    let list = listed(&[model("Fable", 72.0)]);
    let flyout = |limits: &[Limit]| {
        FlyoutModel::from(
            limits,
            now(),
            &Zone::utc(),
            &en_gb(),
            &FlyoutOptions::default(),
        )
    };
    let shown = flyout(&list);
    assert_eq!(shown.weekly.used_figure, "45%");
    assert_eq!(shown.models.len(), 1);
    assert_eq!(shown.models[0].label, "Weekly · Fable");
    assert_eq!(shown.models[0].used_figure, "72%");
    assert!(shown.models[0].status.is_some());
    // With no weekly reading, a model's does not take its place.
    let only = flyout(&list[2..]);
    assert!(!only.weekly.has_data);
    assert_eq!(only.models.len(), 1);
}

#[test]
fn the_tooltip_lists_them_under_weekly() {
    let text = tooltip_text::render(
        &listed(&[model("Fable", 72.0)]),
        now(),
        &Zone::utc(),
        &en_gb(),
    );
    let lines: Vec<&str> = text.lines().collect();
    assert!(lines[2].starts_with("Weekly · Fable 72%"), "{text}");
    assert!(lines[3].starts_with("as of "), "{text}");
}

#[test]
fn the_tooltip_leaves_out_the_models_that_do_not_fit_and_keeps_the_rest_whole() {
    let models: Vec<ModelLimit> = ["A", "B", "C", "D"]
        .iter()
        .map(|name| model(&name.repeat(24), 72.0))
        .collect();
    let render = |models: &[ModelLimit]| {
        tooltip_text::render(&listed(models), now(), &Zone::utc(), &en_gb())
    };
    let all = render(&models);
    assert!(
        all.encode_utf16().count() <= tooltip_text::MAX_LENGTH,
        "{all}"
    );
    let shown = all.lines().filter(|line| line.contains(" · ")).count();
    assert!((1..4).contains(&shown), "{all}");
    // What is shown is as it would be without the others.
    assert_eq!(all, render(&models[..shown]));
}

#[test]
fn a_model_s_mark_goes_once_its_week_is_over() {
    let mark = |resets_at| AlertMark {
        resets_at: Some(resets_at),
        threshold: 95,
    };
    let mut state = AlertState::empty();
    let models = &mut state.models;
    models.insert("Weekly · Gone".into(), mark(now() - TimeDelta::days(1)));
    models.insert("Weekly · Just".into(), mark(now() - TimeDelta::minutes(59)));
    models.insert("Weekly · Kept".into(), mark(now() + TimeDelta::days(1)));
    let (_, next) = alert_policy::check(
        &listed(&[model("Fable", 85.0)]),
        &state,
        now(),
        &Zone::utc(),
        &en_gb(),
        PaceDays::EveryDay,
    );
    let saved = state.with_marks_of(&next.unwrap(), &[LimitKind::ModelWeekly]);
    let names: Vec<&str> = saved.models.keys().map(String::as_str).collect();
    assert_eq!(names, ["Weekly · Fable", "Weekly · Just", "Weekly · Kept"]);
}

#[test]
fn each_model_has_its_own_alert_mark_which_the_file_keeps() {
    let check = |state: &AlertState, limits: &[Limit]| {
        alert_policy::check(
            limits,
            state,
            now(),
            &Zone::utc(),
            &en_gb(),
            PaceDays::EveryDay,
        )
    };
    let list = listed(&[model("Fable", 85.0), model("A \"b\"", 96.0)]);
    let (alerts, next) = check(&AlertState::empty(), &list);
    let titles: Vec<&str> = alerts.iter().map(|alert| alert.title.as_str()).collect();
    assert_eq!(
        titles,
        ["Weekly · A \"b\" 96% used", "Weekly · Fable 85% used"]
    );
    let next = next.unwrap();
    assert!(next.marks.is_empty());

    let folder = TestFolder::new("model_limits-marks");
    folder.create();
    let path = folder.file("alerts.json");
    next.save(&path).unwrap();
    let loaded = AlertState::load(&path);
    assert_eq!(loaded, next);
    assert!(check(&loaded, &list).0.is_empty());
}

#[test]
fn a_file_without_model_marks_still_loads() {
    let folder = TestFolder::new("model_limits-old-marks");
    folder.create();
    let path = folder.file("alerts.json");
    std::fs::write(&path, "{\"weekly\":{\"resets_at\":null,\"threshold\":80}}").unwrap();
    let loaded = AlertState::load(&path);
    assert_eq!(
        loaded.marks.get(&LimitKind::Weekly),
        Some(&AlertMark {
            resets_at: None,
            threshold: 80
        })
    );
    assert!(loaded.models.is_empty());
}

#[test]
fn they_are_held_in_memory_only_and_replaced_by_each_answer() {
    let folder = TestFolder::new("model_limits-memory");
    folder.create();
    let usage = folder.file("usage.json");
    let answer = |outcome, limits: Option<RateLimits>, models: Vec<ModelLimit>| LivePollResult {
        schedule: LiveSchedule::start(now()),
        state: ProviderState::Ok,
        limits,
        models,
        outcome,
    };
    let next = std::sync::Arc::new(std::sync::Mutex::new(answer(
        PollOutcome::Ok,
        Some(readings()),
        vec![model("Fable", 72.0)],
    )));
    let given = next.clone();
    let provider = ClaudeProvider::with_poll(
        move |_, _, _| Ok(given.lock().unwrap().clone()),
        &usage,
        None,
    );
    let poll = || {
        let mut poll = provider
            .poll(&LiveSchedule::start(now()), now(), &AtomicBool::new(false))
            .unwrap();
        if let Some(keep) = poll.keep.take() {
            keep(now());
        }
        provider
            .limits(now())
            .iter()
            .filter(|limit| limit.kind == LimitKind::ModelWeekly)
            .count()
    };

    assert_eq!(poll(), 1);
    assert!(!std::fs::read_to_string(&usage).unwrap().contains("Fable"));
    // A poll with no reading leaves them.
    *next.lock().unwrap() = answer(PollOutcome::Unreachable, None, Vec::new());
    assert_eq!(poll(), 1);
    // An answer without any takes them away.
    *next.lock().unwrap() = answer(PollOutcome::Ok, Some(readings()), Vec::new());
    assert_eq!(poll(), 0);
    // And so does a sign-out.
    *next.lock().unwrap() = answer(
        PollOutcome::Ok,
        Some(readings()),
        vec![model("Fable", 72.0)],
    );
    assert_eq!(poll(), 1);
    *next.lock().unwrap() = answer(PollOutcome::Missing, None, Vec::new());
    assert_eq!(poll(), 0);
    // Also one that leaves the file, with no sign-in for Claude Code in it.
    *next.lock().unwrap() = answer(
        PollOutcome::Ok,
        Some(readings()),
        vec![model("Fable", 72.0)],
    );
    assert_eq!(poll(), 1);
    *next.lock().unwrap() = answer(PollOutcome::Unreadable, None, Vec::new());
    assert_eq!(poll(), 0);
}
