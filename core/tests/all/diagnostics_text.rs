//! The text Copy diagnostics copies: what it holds, and what can never get into it. Not ported
//! from the C#: 2.0's own.
use sobreiro_core::diagnostics::diagnostics_text::{
    DiagnosticsSnapshot, LEFT_OUT, MAX_LOG_LINES, Placement, ProbeOutcome, build,
};
use sobreiro_core::polling::ProviderState;
use sobreiro_core::taskbar::pill_placement::PillHidden;
use sobreiro_core::taskbar::taskbar_layout::MissingPart;

const TOKEN: &str = "ghp_16C7e42F292c6912E7710c838347Ae178B4a";
const USER: &str = "tavi";
const MACHINE: &str = "WORKBOX-7Q";
const LOGIN: &str = "octocat-tavi";

/// An email address, made at run time.
fn email() -> String {
    format!("tavi{}example.org", '@')
}

/// A path in the user's folder, made at run time.
fn path_text() -> String {
    ["C:", "Users", USER, "Documents", "Sobreiro"].join("\\")
}

fn snapshot(lines: Vec<String>) -> DiagnosticsSnapshot {
    DiagnosticsSnapshot {
        version: "2.0.0".to_string(),
        windows_build: Some("26300".to_string()),
        scale_percent: Some(150),
        light_theme: Some(false),
        probe: ProbeOutcome::Found,
        placement: Placement::Shown,
        claude: ProviderState::Ok,
        copilot: ProviderState::Off,
        log_lines: lines,
        private_words: vec![USER.to_string(), MACHINE.to_string()],
    }
}

fn stamp(n: usize, words: &str) -> String {
    format!("2026-11-09T14:03:{:02}.345+01:00 pid=1234 {words}", n % 60)
}

#[test]
fn diagnostics_text_holds_the_facts_and_the_codes() {
    let mut snap = snapshot(vec![stamp(1, "INFO start version=2.0.0 instance=Sobreiro")]);
    snap.probe = ProbeOutcome::NotFound(Some(MissingPart::Tray));
    snap.placement = Placement::Hidden(PillHidden::NoAnchors);
    snap.claude = ProviderState::Expired;
    snap.copilot = ProviderState::Offline;
    let text = build(&snap);
    for expected in [
        "Version: 2.0.0\n",
        "Windows build: 26300\n",
        "Display scale: 150%\n",
        "Theme: dark\n",
        "Taskbar probe: did not find the taskbar's buttons or tray icons (tray not found)\n",
        "Pill: hidden (P101)\n",
        "Claude Code: sign-in expired (C101)\n",
        "GitHub Copilot: offline (G105)\n",
        "start version=2.0.0 instance=Sobreiro\n",
    ] {
        assert!(text.contains(expected), "missing {expected:?} in\n{text}");
    }
}

#[test]
fn diagnostics_text_says_unknown_for_what_the_shell_does_not_know() {
    let mut snap = snapshot(Vec::new());
    snap.windows_build = Some(r"C:\evil".to_string());
    snap.scale_percent = None;
    snap.light_theme = None;
    snap.probe = ProbeOutcome::NotAsked;
    snap.placement = Placement::Unknown;
    let text = build(&snap);
    assert!(text.contains("Windows build: unknown\n"));
    assert!(text.contains("Display scale: unknown\n"));
    assert!(text.contains("Theme: unknown\n"));
    assert!(text.contains("Taskbar probe: not asked yet\n"));
    assert!(text.contains("Pill: not placed yet\n"));
    assert!(text.contains("Log, last 0 lines:\n"));
}

#[test]
fn diagnostics_text_never_holds_a_planted_secret() {
    let lines = vec![
        stamp(1, &format!("INFO token {TOKEN}")),
        stamp(2, &format!("INFO of the user {USER}")),
        stamp(
            3,
            &format!("INFO on the machine {}", MACHINE.to_lowercase()),
        ),
        stamp(4, &format!("WARN [F102] config at {}", path_text())),
        stamp(
            5,
            &format!("WARN [F102] config at {}", path_text().replace('\\', "/")),
        ),
        stamp(6, &format!("INFO repo github.com/{LOGIN}")),
        stamp(7, &format!("INFO mail {}", email())),
        stamp(8, &format!("INFO login {LOGIN} {}", email())),
        stamp(9, "INFO bad Bearer abcdefghij-0123456789"),
        stamp(10, "INFO caf\u{e9} not ascii"),
        format!("  kind in {}", path_text()),
        "a line with no log shape and some words".to_string(),
        stamp(11, "INFO fine and quiet"),
    ];
    let text = build(&snapshot(lines));
    // A failure names the planted value by its place in this list, never by its text.
    for (place, secret) in [
        TOKEN,
        "16C7e42F",
        USER,
        MACHINE,
        &MACHINE.to_lowercase(),
        "Documents",
        "Users",
        LOGIN,
        &email(),
        "example.org",
        "abcdefghij",
        "caf\u{e9}",
        "no log shape",
    ]
    .into_iter()
    .enumerate()
    {
        assert!(
            !text.contains(secret),
            "planted value {place} is in the text"
        );
    }
    assert_eq!(text.matches(LEFT_OUT).count(), 12);
    assert!(text.contains("INFO fine and quiet"));
}

#[test]
fn diagnostics_text_checks_the_value_of_a_name_value_word_not_its_name() {
    let lines = vec![
        stamp(
            1,
            "ERROR [G103] copilot Refused env=none credential-manager=none gh=no-budget",
        ),
        stamp(2, &format!("INFO env={TOKEN}")),
    ];
    let text = build(&snapshot(lines));
    assert!(text.contains("credential-manager=none gh=no-budget"));
    assert!(!text.contains(TOKEN));
    assert_eq!(text.matches(LEFT_OUT).count(), 1);
}

#[test]
fn diagnostics_text_keeps_a_line_with_a_time_and_a_kind_line() {
    let lines = vec![
        stamp(1, "ERROR [S106] stopped"),
        "  sobreiro::panic".to_string(),
    ];
    let text = build(&snapshot(lines.clone()));
    for line in lines {
        assert!(text.contains(&format!("{line}\n")), "{line}");
    }
    assert!(!text.contains(LEFT_OUT));
}

#[test]
fn diagnostics_text_keeps_a_crash_place_with_a_long_file_name() {
    let lines = vec![
        stamp(1, "ERROR [S106] unhandled-exception terminating=true"),
        "  copy_diagnostics_window.rs:1234:56".to_string(),
    ];
    let text = build(&snapshot(lines.clone()));
    for line in lines {
        assert!(text.contains(&format!("{line}\n")), "{line}");
    }
    assert!(!text.contains(LEFT_OUT));
}

#[test]
fn diagnostics_text_turns_a_hashed_instance_into_custom() {
    let lines = vec![
        stamp(1, "INFO start version=2.0.0 instance=Sobreiro.1a2b3c4d"),
        stamp(2, "INFO start version=2.0.0 instance=Sobreiro"),
        stamp(3, "INFO start version=2.0.0 instance=x"),
    ];
    let text = build(&snapshot(lines));
    assert!(text.contains("instance=custom\n"));
    assert!(!text.contains("1a2b3c4d"));
    assert!(!text.contains("instance=x"));
    assert!(text.contains("instance=Sobreiro\n"));
    assert_eq!(text.matches("instance=custom").count(), 2);
}

#[test]
fn diagnostics_text_holds_at_most_50_log_lines_the_newest() {
    let lines: Vec<String> = (0..120)
        .map(|n| stamp(n, &format!("INFO line number {n}")))
        .collect();
    let text = build(&snapshot(lines));
    let kept = text.lines().filter(|l| l.contains(" pid=1234 ")).count();
    assert_eq!(kept, MAX_LOG_LINES);
    assert!(text.contains("Log, last 50 lines:"));
    assert!(text.contains("line number 119\n"));
    assert!(text.contains("line number 70\n"));
    assert!(!text.contains("line number 69\n"));
}

#[test]
fn diagnostics_text_has_no_usage_figure_path_or_name_without_a_log() {
    let text = build(&snapshot(Vec::new()));
    assert!(!text.contains(['\\', '/', '@']));
    assert!(text.is_ascii());
}

#[test]
fn diagnostics_text_a_short_private_word_does_not_wipe_the_log() {
    let mut snap = snapshot(vec![
        stamp(1, "INFO an ordinary line"),
        stamp(2, "INFO as jo"),
    ]);
    snap.private_words = vec!["jo".to_string(), "  ".to_string(), String::new()];
    let text = build(&snap);
    assert!(text.contains("an ordinary line"));
    assert!(!text.contains("as jo"));
}

#[test]
fn diagnostics_text_drops_a_padded_base64_word_and_a_very_long_plain_word() {
    let lines = vec![
        stamp(1, "INFO key QWxhZGRpbjpvcGVuIHNlc2FtZQ=="),
        stamp(2, "INFO key=QWxhZGRpbjpvcGVuIHNlc2FtZQ=="),
        stamp(3, "INFO word abcdefghijklmnopqrstuvwxyzabcdef"),
        stamp(4, "INFO word_with_underscores_and_letters_only_zz"),
        stamp(5, "INFO a short quiet line"),
    ];
    let text = build(&snapshot(lines));
    assert!(!text.contains("QWxhZGRpbjpv"));
    assert!(!text.contains("abcdefghijklmnop"));
    assert!(!text.contains("word_with_underscores"));
    assert_eq!(text.matches(LEFT_OUT).count(), 4);
    assert!(text.contains("a short quiet line"));
}

#[test]
fn diagnostics_text_drops_a_bare_login_only_when_it_is_listed() {
    // Logins are kept out of the log by its fixed words (R19), and the shell cannot know one to
    // list it: a bare login that is not listed has no shape to catch. Listed, it is dropped.
    let line = stamp(1, "INFO signed in as octocatmira");
    let mut snap = snapshot(vec![line]);
    assert!(build(&snap).contains("octocatmira"));
    snap.private_words.push("octocatmira".to_string());
    assert!(!build(&snap).contains("octocatmira"));
}

const TIME: &str = "2026-11-09T14:03:12.345+01:00";

/// Whether `build` shows `line` once, whole.
fn shows(line: &str) -> bool {
    let text = build(&snapshot(vec![line.to_string()]));
    let shown = text.contains(&format!("{line}\n"));
    assert_eq!(text.contains(LEFT_OUT), !shown, "{line}");
    shown
}

fn assert_dropped(lines: &[&str]) {
    for line in lines {
        assert!(!shows(line), "kept: {line}");
    }
}

fn assert_kept(lines: &[&str]) {
    for line in lines {
        assert!(shows(line), "dropped: {line}");
    }
}

#[test]
fn diagnostics_text_drops_a_time_shaped_word_after_the_first() {
    assert_dropped(&[&format!("{TIME} INFO again {TIME}")]);
    assert_kept(&[&format!("{TIME} INFO fine")]);
}

#[test]
fn diagnostics_text_drops_a_line_that_does_not_start_with_a_time_or_two_spaces() {
    assert_dropped(&[" hello", "  x", "123456 text", "hello"]);
    assert_kept(&["  xy"]);
}

#[test]
fn diagnostics_text_judges_a_name_value_word_by_its_value_only_for_a_fixed_name() {
    // An upper-case name is not a fixed word: the whole word, 23 characters with a digit, counts.
    // A name over 24 characters is not one either.
    assert_dropped(&[
        &format!("{TIME} INFO Name1Name1Name1Name1=ab"),
        &format!("{TIME} INFO abcdefghijklmnopqrstuvwxy-z=ab"),
    ]);
    // A name with dashes and underscores is one, so a short value is kept.
    assert_kept(&[
        &format!("{TIME} INFO some-long-name-here=ab"),
        &format!("{TIME} INFO some_long_name_here=ab"),
    ]);
}

#[test]
fn diagnostics_text_a_long_word_is_a_token_only_with_a_digit_a_dash_or_a_dot() {
    assert_kept(&[&format!("{TIME} INFO unconditionallyreasonable")]);
    assert_dropped(&[
        &format!("{TIME} INFO unconditionally-reasonable"),
        &format!("{TIME} INFO unconditionally.reasonable"),
        &format!("{TIME} INFO unconditionally1reasonable"),
    ]);
}

#[test]
fn diagnostics_text_a_crash_place_needs_a_file_name_a_line_and_a_column() {
    assert_kept(&[
        &format!("{TIME} ERROR at some_long_file_name_here.rs:12:45"),
        &format!("{TIME} ERROR at some_long_file_name_here.rs:123456:45"),
    ]);
    assert_dropped(&[
        &format!("{TIME} ERROR at some_long_file_name_here.rs::45"),
        &format!("{TIME} ERROR at some_long_file_name_here.rs:12345678:45"),
        &format!("{TIME} ERROR at some_long_file_name_here.rs:45:"),
        &format!("{TIME} ERROR at Some_Long_Name_File_1.rs:ab:cd"),
        &format!("{TIME} ERROR at Bad-File-Name.rs:12:34"),
        &format!("{TIME} ERROR at Bad-File-Name-Of-Something.rs:12:34"),
        &format!("{TIME} ERROR at long_file_name_here_x1.rs:abc:45"),
        &format!("{TIME} ERROR at {}.rs:12:34", "a".repeat(41)),
        &format!("{TIME} ERROR at .rs:12:34 xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx"),
    ]);
}
