//! The error catalogue: every failure Sobreiro can name has a code, a level, a cause and a fix.
//!
//! A code is a capital letter and three digits. The letter is the area: `C` Claude Live usage,
//! `G` Copilot, `B` bridge and Connect, `P` pill and taskbar, `F` files in the data folder, `S`
//! start and the shell. A code is never reused for another cause once it has been released.
use crate::polling::ProviderState;
use crate::taskbar::pill_placement::PillHidden;

/// How serious a failure is: `Warn` for what mends itself or only hides something, `Error` for
/// what stops figures or the app until the user acts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Warn,
    Error,
}

impl Level {
    /// The level as it is printed.
    pub fn name(self) -> &'static str {
        match self {
            Level::Warn => "warn",
            Level::Error => "error",
        }
    }
}

/// One entry of the catalogue.
#[derive(Debug, PartialEq, Eq)]
pub struct ErrorCode {
    /// The code: a capital letter and three digits.
    pub code: &'static str,
    pub level: Level,
    /// What went wrong, in one sentence.
    pub cause: &'static str,
    /// What to do about it, in one sentence.
    pub fix: &'static str,
}

const fn entry(
    code: &'static str,
    level: Level,
    cause: &'static str,
    fix: &'static str,
) -> ErrorCode {
    ErrorCode {
        code,
        level,
        cause,
        fix,
    }
}

pub const C101: ErrorCode = entry(
    "C101",
    Level::Error,
    "Claude Code's sign-in has expired.",
    "Right-click Sobreiro and choose Sign in to Claude Code.",
);
pub const C102: ErrorCode = entry(
    "C102",
    Level::Error,
    "Claude Code isn't signed in on this PC, or its sign-in can't be read.",
    "Right-click Sobreiro and choose Sign in to Claude Code.",
);
pub const C103: ErrorCode = entry(
    "C103",
    Level::Error,
    "Anthropic didn't accept Claude Code's sign-in.",
    "Right-click Sobreiro and choose Sign in to Claude Code.",
);
pub const C104: ErrorCode = entry(
    "C104",
    Level::Warn,
    "Anthropic asked Sobreiro to wait before asking again.",
    "Nothing: Sobreiro asks again by itself.",
);
pub const C105: ErrorCode = entry(
    "C105",
    Level::Warn,
    "Sobreiro can't reach Anthropic.",
    "Check the internet connection; Sobreiro tries again every 2 minutes.",
);
pub const C106: ErrorCode = entry(
    "C106",
    Level::Error,
    "Anthropic's usage address refused, or answered in a way this Sobreiro doesn't understand.",
    "If it lasts, install a newer Sobreiro.",
);

pub const G101: ErrorCode = entry(
    "G101",
    Level::Error,
    "The GitHub sign-in has expired.",
    "Sign in again with the Copilot CLI or gh.",
);
pub const G102: ErrorCode = entry(
    "G102",
    Level::Error,
    "There is no GitHub sign-in on this PC that Sobreiro can use.",
    "Sign in with the Copilot CLI or gh.",
);
pub const G103: ErrorCode = entry(
    "G103",
    Level::Error,
    "GitHub didn't accept the sign-in.",
    "Sign in again with the Copilot CLI or gh.",
);
pub const G104: ErrorCode = entry(
    "G104",
    Level::Warn,
    "GitHub asked Sobreiro to wait before asking again.",
    "Nothing: Sobreiro asks again by itself.",
);
pub const G105: ErrorCode = entry(
    "G105",
    Level::Warn,
    "Sobreiro can't reach GitHub.",
    "Check the internet connection; Sobreiro tries again every 2 minutes.",
);
pub const G106: ErrorCode = entry(
    "G106",
    Level::Error,
    "GitHub's usage address refused, or answered in a way this Sobreiro doesn't understand.",
    "If it lasts, install a newer Sobreiro.",
);

pub const P101: ErrorCode = entry(
    "P101",
    Level::Warn,
    "Sobreiro could not find the taskbar's buttons or tray icons, so the pill has no place.",
    "Restart Explorer or Sobreiro, and if it lasts, report it with the diagnostics.",
);
pub const P102: ErrorCode = entry(
    "P102",
    Level::Warn,
    "The taskbar is not along the bottom of the screen, where the pill is drawn.",
    "Move the taskbar to the bottom of the screen.",
);
pub const P103: ErrorCode = entry(
    "P103",
    Level::Warn,
    "There is no room for the pill between the taskbar's buttons and its tray icons.",
    "Close some taskbar buttons, or hide some tray icons in the taskbar settings.",
);
pub const P104: ErrorCode = entry(
    "P104",
    Level::Warn,
    "The pill's place falls outside the screen it belongs to.",
    "Move the taskbar back onto a screen that is connected.",
);

/// Every entry, in the order of its code.
pub const ALL: &[&ErrorCode] = &[
    &C101, &C102, &C103, &C104, &C105, &C106, &G101, &G102, &G103, &G104, &G105, &G106, &P101,
    &P102, &P103, &P104,
];

/// The entry for `code`, whatever its case. `None` when the catalogue has no such code.
pub fn lookup(code: &str) -> Option<&'static ErrorCode> {
    ALL.iter()
        .copied()
        .find(|entry| entry.code.eq_ignore_ascii_case(code))
}

/// The entry for a Claude Live usage state that is a failure. `None` for `Off` and `Ok`.
pub fn claude_state(state: ProviderState) -> Option<&'static ErrorCode> {
    match state {
        ProviderState::Off | ProviderState::Ok => None,
        ProviderState::Expired => Some(&C101),
        ProviderState::NoSignIn => Some(&C102),
        ProviderState::Refused => Some(&C103),
        ProviderState::RateLimited => Some(&C104),
        ProviderState::Offline => Some(&C105),
        ProviderState::BadAnswer => Some(&C106),
    }
}

/// The entry for a Copilot state that is a failure. `None` for `Off` and `Ok`.
pub fn copilot_state(state: ProviderState) -> Option<&'static ErrorCode> {
    match state {
        ProviderState::Off | ProviderState::Ok => None,
        ProviderState::Expired => Some(&G101),
        ProviderState::NoSignIn => Some(&G102),
        ProviderState::Refused => Some(&G103),
        ProviderState::RateLimited => Some(&G104),
        ProviderState::Offline => Some(&G105),
        ProviderState::BadAnswer => Some(&G106),
    }
}

/// The entry for the reason the pill is hidden.
pub fn pill_hidden(why: PillHidden) -> &'static ErrorCode {
    match why {
        PillHidden::NoAnchors => &P101,
        PillHidden::NotAtBottom => &P102,
        PillHidden::NoRoom => &P103,
        PillHidden::OffScreen => &P104,
    }
}
