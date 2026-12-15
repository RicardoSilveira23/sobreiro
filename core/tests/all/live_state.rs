//! Ported from `tests/Sobreiro.Tests/LiveStateTests.cs`.
use sobreiro_core::live::{live_state, live_usage_message};
use sobreiro_core::polling::ProviderState;

#[test]
fn each_problem_has_a_sentence() {
    let rows = [
        (
            ProviderState::Expired,
            "Claude Code's sign-in has expired. Right-click Sobreiro and choose Sign in to Claude Code. (C101)",
        ),
        (
            ProviderState::NoSignIn,
            "Claude Code isn't signed in on this PC. Right-click Sobreiro and choose Sign in to Claude Code. (C102)",
        ),
        (
            ProviderState::Refused,
            "Anthropic didn't accept Claude Code's sign-in. Right-click Sobreiro and choose Sign in to Claude Code. (C103)",
        ),
        (
            ProviderState::RateLimited,
            "Anthropic asked Sobreiro to wait. Nothing to do: it asks again by itself. (C104)",
        ),
        (
            ProviderState::Offline,
            "Sobreiro can't reach Anthropic. Check the connection; it tries again every 2 minutes. (C105)",
        ),
        (
            ProviderState::BadAnswer,
            "Anthropic's usage address refused the request, or answered in a way this Sobreiro doesn't understand. If it keeps happening, look for a newer Sobreiro. (C106)",
        ),
    ];
    for (state, text) in rows {
        assert_eq!(
            live_state::footer(state).as_deref(),
            Some(text),
            "{state:?}"
        );
    }
}

#[test]
fn off_and_ok_have_none() {
    for state in [ProviderState::Off, ProviderState::Ok] {
        assert_eq!(live_state::footer(state), None, "{state:?}");
    }
}

#[test]
fn the_about_line_is_fixed() {
    assert_eq!(
        live_usage_message::ABOUT_LINE,
        "It asks Anthropic and GitHub for your usage every 5 minutes, with the sign-ins Claude Code and GitHub already have, and makes no other network calls."
    );
}
