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

pub const B101: ErrorCode = entry(
    "B101",
    Level::Warn,
    "Connect, Disconnect or Remove Sobreiro was not started, because one of them is open, Claude Code is signing in or out, or its thread did not start.",
    "Finish or close what is open, then try again.",
);
pub const B102: ErrorCode = entry(
    "B102",
    Level::Warn,
    "The bridge in the data folder could not be checked or brought up to date.",
    "Choose Reconnect to Claude Code, or Disconnect from Claude Code and Connect to Claude Code again.",
);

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
    "Anthropic's usage address refused the request, or sent an answer this Sobreiro can't read.",
    "If it keeps happening, install a newer Sobreiro.",
);
pub const C107: ErrorCode = entry(
    "C107",
    Level::Warn,
    "Sobreiro could not find the folders it needs to start Claude Code's sign-in.",
    "Restart Sobreiro, and if it keeps happening, report it with the diagnostics.",
);
pub const C108: ErrorCode = entry(
    "C108",
    Level::Warn,
    "A Claude Code sign-in or sign-out, or Remove Sobreiro, is already open.",
    "Finish the one that is open, then try again.",
);
pub const C109: ErrorCode = entry(
    "C109",
    Level::Warn,
    "Sobreiro could not find Claude Code to sign in with.",
    "Install Claude Code, or run it once from a terminal so Sobreiro can find it.",
);
pub const C110: ErrorCode = entry(
    "C110",
    Level::Warn,
    "Sobreiro could not start Claude Code.",
    "Run claude from a terminal to sign in, then Sobreiro will see it.",
);
pub const C111: ErrorCode = entry(
    "C111",
    Level::Warn,
    "Claude Code's sign-in window could not be shown, so the sign-in was ended.",
    "Run claude from a terminal to sign in.",
);
pub const C112: ErrorCode = entry(
    "C112",
    Level::Warn,
    "Claude Code's sign-in ended without a new sign-in.",
    "Choose Sign in to Claude Code again and finish it in the window that opens.",
);
pub const C113: ErrorCode = entry(
    "C113",
    Level::Warn,
    "Claude Code did not sign out, or did not finish in time.",
    "Run claude auth logout in a terminal.",
);

pub const F101: ErrorCode = entry(
    "F101",
    Level::Warn,
    "The data folder could not be opened in Explorer.",
    "Open the data folder by hand in Explorer.",
);
pub const F102: ErrorCode = entry(
    "F102",
    Level::Warn,
    "config.json could not be read or saved.",
    "Check that config.json is not open elsewhere or read-only, or delete it to start from the defaults.",
);
pub const F103: ErrorCode = entry(
    "F103",
    Level::Warn,
    "The alert state file could not be saved, so a toast may show again.",
    "Check that the data folder can be written to.",
);
pub const F104: ErrorCode = entry(
    "F104",
    Level::Warn,
    "The data folder could not be made for the watch on usage.json.",
    "Check that the data folder can be created and written to.",
);
pub const F105: ErrorCode = entry(
    "F105",
    Level::Warn,
    "The watch on usage.json could not be set up or stopped, so figures wait for the next refresh.",
    "Restart Sobreiro, and if it keeps happening, report it with the diagnostics.",
);
pub const F106: ErrorCode = entry(
    "F106",
    Level::Warn,
    "usage.json was held by another program, so a Live usage reading was not saved.",
    "Nothing: the next reading is saved by itself.",
);
pub const F107: ErrorCode = entry(
    "F107",
    Level::Warn,
    "usage.json could not be written, so a Live usage reading was not saved.",
    "Check that the data folder can be written to.",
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
    "GitHub's usage address refused the request, or sent an answer this Sobreiro can't read.",
    "If it keeps happening, install a newer Sobreiro.",
);

pub const P101: ErrorCode = entry(
    "P101",
    Level::Warn,
    "Sobreiro could not find the taskbar's buttons or tray icons, so the pill has no place.",
    "Restart Explorer or Sobreiro, and if it keeps happening, report it with the diagnostics.",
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
pub const P105: ErrorCode = entry(
    "P105",
    Level::Warn,
    "The foreground window hook could not be set, so the pill may not follow other windows.",
    "Restart Sobreiro, and if it keeps happening, report it with the diagnostics.",
);
pub const P106: ErrorCode = entry(
    "P106",
    Level::Warn,
    "The pill's picture could not be made, so there is no pill.",
    "Restart Sobreiro, and if it keeps happening, report it with the diagnostics.",
);
pub const P107: ErrorCode = entry(
    "P107",
    Level::Warn,
    "The pill's window could not be shown, so there is no pill.",
    "Restart Sobreiro, and if it keeps happening, report it with the diagnostics.",
);
pub const P108: ErrorCode = entry(
    "P108",
    Level::Warn,
    "The pill's tooltip window did not appear, or could not be created.",
    "Restart Sobreiro, and if it keeps happening, report it with the diagnostics.",
);
pub const P109: ErrorCode = entry(
    "P109",
    Level::Warn,
    "The pill's menu has no window of Sobreiro's to open from.",
    "Restart Sobreiro, and if it keeps happening, report it with the diagnostics.",
);
pub const P110: ErrorCode = entry(
    "P110",
    Level::Warn,
    "A tray icon could not be drawn.",
    "Restart Sobreiro, and if it keeps happening, report it with the diagnostics.",
);
pub const P111: ErrorCode = entry(
    "P111",
    Level::Warn,
    "A tray icon could not be added to the taskbar or changed.",
    "Restart Explorer or Sobreiro, and if it keeps happening, report it with the diagnostics.",
);
pub const P112: ErrorCode = entry(
    "P112",
    Level::Warn,
    "A toast from a tray icon was not shown, because its icon is not in the taskbar or Windows refused it.",
    "Check that notifications are on in Windows, and that the icon is shown in the taskbar.",
);

pub const S101: ErrorCode = entry(
    "S101",
    Level::Error,
    "Sobreiro's hidden message window could not be made, so Sobreiro stopped.",
    "Start Sobreiro again, and if it keeps happening, report it with the diagnostics.",
);
pub const S102: ErrorCode = entry(
    "S102",
    Level::Warn,
    "A background thread could not start, so one of Sobreiro's tasks did not run.",
    "Close other programs to free memory, or restart Sobreiro.",
);
pub const S103: ErrorCode = entry(
    "S103",
    Level::Warn,
    "Sobreiro could not check whether it is already running, so a second copy may have started.",
    "Quit the extra copy from the tray menu.",
);
pub const S104: ErrorCode = entry(
    "S104",
    Level::Warn,
    "The request that makes a running Sobreiro show its details could not be made, sent or heard.",
    "Open the details from the tray icon instead.",
);
pub const S105: ErrorCode = entry(
    "S105",
    Level::Error,
    "Sobreiro could not start.",
    "Start Sobreiro again, and if it keeps happening, report it with the diagnostics.",
);
pub const S106: ErrorCode = entry(
    "S106",
    Level::Error,
    "Sobreiro met an unexpected failure and stopped.",
    "Start Sobreiro again, and if it keeps happening, report it with the diagnostics.",
);
pub const S107: ErrorCode = entry(
    "S107",
    Level::Warn,
    "The diagnostics could not be copied to the clipboard.",
    "Try again, and if it keeps happening, close the program that holds the clipboard.",
);

/// Every entry, in the order of its code.
pub const ALL: &[&ErrorCode] = &[
    &B101, &B102, &C101, &C102, &C103, &C104, &C105, &C106, &C107, &C108, &C109, &C110, &C111,
    &C112, &C113, &F101, &F102, &F103, &F104, &F105, &F106, &F107, &G101, &G102, &G103, &G104,
    &G105, &G106, &P101, &P102, &P103, &P104, &P105, &P106, &P107, &P108, &P109, &P110, &P111,
    &P112, &S101, &S102, &S103, &S104, &S105, &S106, &S107,
];

/// The entry for `code`, whatever its case. `None` when the catalogue has no such code.
pub fn lookup(code: &str) -> Option<&'static ErrorCode> {
    ALL.iter()
        .copied()
        .find(|entry| entry.code.eq_ignore_ascii_case(code))
}

/// The entry for a Claude Live usage state that is a failure. `None` for `Off`, `Ok` and
/// `NoBudget`.
pub fn claude_state(state: ProviderState) -> Option<&'static ErrorCode> {
    match state {
        ProviderState::Off | ProviderState::Ok | ProviderState::NoBudget => None,
        ProviderState::Expired => Some(&C101),
        ProviderState::NoSignIn => Some(&C102),
        ProviderState::Refused => Some(&C103),
        ProviderState::RateLimited => Some(&C104),
        ProviderState::Offline => Some(&C105),
        ProviderState::BadAnswer => Some(&C106),
    }
}

/// The entry for a Copilot state that is a failure. `None` for `Off`, `Ok` and `NoBudget`, a
/// plan with nothing to show.
pub fn copilot_state(state: ProviderState) -> Option<&'static ErrorCode> {
    match state {
        ProviderState::Off | ProviderState::Ok | ProviderState::NoBudget => None,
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
