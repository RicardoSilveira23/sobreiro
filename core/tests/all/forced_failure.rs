//! A failure forced at the HTTP edge comes out as one code in three places: the state's catalogue
//! entry, the log line a poll writes, and the end of the flyout's sentence. Nothing here reaches
//! the network: the answers are fake, and the tokens and the files are made up.
//!
//! The log line is made as the shell makes it: the catalogue entry for the state, its level, and
//! `log_entry::format` over the words the poll handed back.
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use chrono::{DateTime, FixedOffset, TimeDelta, Utc};
use sobreiro_core::copilot::copilot_provider::CopilotProvider;
use sobreiro_core::copilot::copilot_sign_in::{CopilotSignIn, CopilotSourceKind, TokenSearch};
use sobreiro_core::copilot::copilot_state_text;
use sobreiro_core::copilot::copilot_usage_client::CopilotUsageClient;
use sobreiro_core::copilot::{CopilotReading, CopilotSource, GitHubToken};
use sobreiro_core::diagnostics::catalogue::{self, ErrorCode};
use sobreiro_core::diagnostics::log_entry;
use sobreiro_core::display::Zone;
use sobreiro_core::display::flyout_model::{FlyoutModel, FlyoutOptions};
use sobreiro_core::io::http::{Answer, NoAnswer};
use sobreiro_core::live::claude_provider::ClaudeProvider;
use sobreiro_core::live::live_schedule::LiveSchedule;
use sobreiro_core::live::live_usage_client::LiveUsageClient;
use sobreiro_core::polling::{Provider, ProviderPoll, ProviderState, Trace};

use crate::{FakeSender, TestFolder, en_us, time};

fn now() -> DateTime<Utc> {
    time("2026-11-09T12:00:00Z")
}

/// The line the app writes for a poll that ended in `state` with `words`: the shell asks the
/// catalogue for the entry and formats it with the entry's own level.
fn log_line(entry: &ErrorCode, words: &str) -> String {
    let at: DateTime<FixedOffset> = now().fixed_offset();
    log_entry::format(at, 7, entry.level.into(), Some(entry.code), words, None)
}

fn status(code: u16) -> Arc<FakeSender> {
    Arc::new(FakeSender::new(move || {
        Ok::<Answer, NoAnswer>(Answer {
            status: code,
            retry_after: None,
            body: Vec::new(),
        })
    }))
}

fn nothing_traced() -> Option<Trace> {
    Some(Arc::new(|_, _: &str| {}))
}

#[test]
fn forced_failure_a_401_to_live_usage_shows_c103_in_the_log_and_the_flyout() {
    let folder = TestFolder::new("forced_failure-claude");
    folder.create();
    let credentials = folder.file(".credentials.json");
    // Good for another ten hours, so the 401 is Anthropic's, not the clock's.
    std::fs::write(
        &credentials,
        "{\"claudeAiOauth\":{\"accessToken\":\"sk-ant-oat01-SECRETVALUE\",\"refreshToken\":\"r\",\"expiresAt\":1794261600000}}",
    )
    .unwrap();
    let sender = status(401);
    let provider = ClaudeProvider::new(
        LiveUsageClient::new(sender.clone(), "Sobreiro/0.3.0"),
        &credentials,
        &folder.file("usage.json"),
        nothing_traced(),
    );

    let poll = provider
        .poll(&LiveSchedule::start(now()), now(), &AtomicBool::new(false))
        .unwrap();

    assert_eq!(sender.seen().len(), 1);
    assert_eq!(poll.state, ProviderState::Refused);
    let entry = catalogue::claude_state(poll.state).unwrap();
    assert_eq!(entry.code, "C103");
    let line = log_line(entry, &poll.log);
    assert_eq!(
        line,
        "2026-11-09T12:00:00.000+00:00 pid=7 ERROR [C103] Live usage Unauthorized\n"
    );
    assert!(!line.contains("SECRETVALUE"));

    let model = FlyoutModel::from(
        &[],
        now(),
        &Zone::utc(),
        &en_us(),
        &FlyoutOptions {
            live: poll.state,
            ..FlyoutOptions::default()
        },
    );
    assert!(
        model.footer.ends_with(
            "Anthropic didn't accept Claude Code's sign-in. Right-click Sobreiro and choose Sign in to Claude Code. (C103)"
        ),
        "{}",
        model.footer
    );
}

/// A place that gives a made-up token.
fn env_with_token() -> CopilotSignIn {
    CopilotSignIn {
        kind: CopilotSourceKind::Env,
        tokens: Box::new(|| {
            Ok(TokenSearch {
                tokens: vec![GitHubToken::new("ghp_SECRETVALUE".to_string())],
                entry_found: false,
            })
        }),
    }
}

#[test]
fn forced_failure_a_401_to_copilot_shows_g103_in_the_log_and_the_flyout() {
    let folder = TestFolder::new("forced_failure-copilot");
    folder.create();
    let sender = status(401);
    let told = Arc::new(Mutex::new(Vec::<String>::new()));
    let log: Trace = {
        let told = told.clone();
        Arc::new(move |_, line: &str| told.lock().unwrap().push(line.to_string()))
    };
    let provider = CopilotProvider::new(
        CopilotUsageClient::new(sender.clone(), "Sobreiro/0.7.0"),
        vec![env_with_token()],
        &folder.file("cache.json"),
        log,
    );

    let poll: ProviderPoll = provider
        .poll(&LiveSchedule::start(now()), now(), &AtomicBool::new(false))
        .unwrap();

    assert_eq!(sender.seen().len(), 1);
    assert_eq!(poll.state, ProviderState::Refused);
    let entry = catalogue::copilot_state(poll.state).unwrap();
    assert_eq!(entry.code, "G103");
    let line = log_line(entry, &poll.log);
    assert!(
        line.starts_with("2026-11-09T12:00:00.000+00:00 pid=7 ERROR [G103] copilot Refused"),
        "{line}"
    );
    assert!(!line.contains("SECRETVALUE"));

    // A reading from a moment ago, as the flyout shows one beside the problem.
    let reading = CopilotReading {
        budget: 15000.0,
        used: 2645.0,
        resets_at: Some(now() + TimeDelta::days(18)),
        observed_at: now(),
        source: CopilotSource::Live,
    };
    let note = copilot_state_text::line(poll.state, &reading, now(), &Zone::utc(), &en_us());
    assert_eq!(
        note.as_deref(),
        Some("GitHub didn't accept the sign-in. Sign in again with the Copilot CLI or gh. (G103)")
    );
}
