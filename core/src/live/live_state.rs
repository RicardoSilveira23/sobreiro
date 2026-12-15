//! The sentence the flyout shows when Live usage is on and not working.
use crate::diagnostics::catalogue;
use crate::polling::ProviderState;

/// The sentence at the foot of the flyout for `state`, ending with the state's code in
/// parentheses. `None` for `Off` and `Ok`, which need none.
pub fn footer(state: ProviderState) -> Option<String> {
    let sentence = sentence(state)?;
    let code = catalogue::claude_state(state)?.code;
    Some(format!("{sentence} ({code})"))
}

fn sentence(state: ProviderState) -> Option<&'static str> {
    match state {
        ProviderState::Off | ProviderState::Ok => None,
        ProviderState::Expired => Some(
            "Claude Code's sign-in has expired. Right-click Sobreiro and choose Sign in to Claude Code.",
        ),
        ProviderState::NoSignIn => Some(
            "Claude Code isn't signed in on this PC. Right-click Sobreiro and choose Sign in to Claude Code.",
        ),
        ProviderState::Refused => Some(
            "Anthropic didn't accept Claude Code's sign-in. Right-click Sobreiro and choose Sign in to Claude Code.",
        ),
        ProviderState::RateLimited => {
            Some("Anthropic asked Sobreiro to wait. Nothing to do: it asks again by itself.")
        }
        ProviderState::Offline => Some(
            "Sobreiro can't reach Anthropic. Check the connection; it tries again every 2 minutes.",
        ),
        ProviderState::BadAnswer => Some(
            "Anthropic's usage address refused the request, or answered in a way this Sobreiro doesn't understand. If it keeps happening, look for a newer Sobreiro.",
        ),
    }
}
