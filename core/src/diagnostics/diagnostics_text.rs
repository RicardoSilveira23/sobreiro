//! The text "Copy diagnostics" puts on the clipboard: what a maintainer needs to read a failure,
//! and nothing that names a person, a machine or an account.
//!
//! The shell gives a snapshot of what it knows. The text holds the version, the Windows build,
//! the display scale and theme, the taskbar probe and placement outcome with its code, each
//! service's state with its code, and the last log lines that are safe to show. No figure of
//! usage, no path and no name goes in: the snapshot has no field for one, and the log lines are
//! let through only when they have the shape of a line Sobreiro writes and hold nothing that
//! looks like a path, an email address, a token or one of the words the shell says are private.
//! A GitHub login or any other name is kept out of the log by its fixed-word rule (no log line
//! writes one), not by this filter: only the words the shell lists are matched by name.
use super::catalogue::{self, ErrorCode};
use crate::polling::ProviderState;
use crate::taskbar::pill_placement::PillHidden;
use crate::taskbar::taskbar_layout::MissingPart;

/// How many log lines the text holds, the newest.
pub const MAX_LOG_LINES: usize = 50;

/// What stands in the place of a log line that was left out.
pub const LEFT_OUT: &str = "(a line was left out)";

/// The `instance=` value of a copy that runs on the default data folder.
const DEFAULT_INSTANCE: &str = "Sobreiro";

/// What the taskbar probe has told so far.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeOutcome {
    /// The taskbar has not been asked yet.
    NotAsked,
    /// The probe found the taskbar's buttons and tray icons.
    Found,
    /// The probe answered, and found no buttons or no tray icons: the part it missed, when it
    /// could say which.
    NotFound(Option<MissingPart>),
}

/// Where the pill stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placement {
    /// It has not been placed yet.
    Unknown,
    Shown,
    Hidden(PillHidden),
}

/// What the shell knows, for the text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagnosticsSnapshot {
    pub version: String,
    /// The Windows build number, when it could be read.
    pub windows_build: Option<String>,
    /// The taskbar's display scale, in percent, when known.
    pub scale_percent: Option<u32>,
    /// Whether the taskbar's theme is light, when known.
    pub light_theme: Option<bool>,
    pub probe: ProbeOutcome,
    pub placement: Placement,
    pub claude: ProviderState,
    pub copilot: ProviderState,
    /// The log's lines, oldest first, as the file holds them.
    pub log_lines: Vec<String>,
    /// Words that must not appear in the text, in any case: the user's name and the PC's name.
    pub private_words: Vec<String>,
}

/// The text to copy.
pub fn build(snapshot: &DiagnosticsSnapshot) -> String {
    let mut text = String::from("Sobreiro diagnostics\n");
    line(&mut text, "Version", &plain(&snapshot.version));
    let build = snapshot
        .windows_build
        .as_deref()
        .filter(|build| !build.is_empty() && build.bytes().all(|b| b.is_ascii_digit()))
        .unwrap_or("unknown");
    line(&mut text, "Windows build", build);
    let scale = snapshot
        .scale_percent
        .map_or("unknown".to_string(), |percent| format!("{percent}%"));
    line(&mut text, "Display scale", &scale);
    let theme = match snapshot.light_theme {
        Some(true) => "light",
        Some(false) => "dark",
        None => "unknown",
    };
    line(&mut text, "Theme", theme);
    let probe = match snapshot.probe {
        ProbeOutcome::NotAsked => "not asked yet".to_string(),
        ProbeOutcome::Found => "found the taskbar's buttons and tray icons".to_string(),
        ProbeOutcome::NotFound(None) => {
            "did not find the taskbar's buttons or tray icons".to_string()
        }
        ProbeOutcome::NotFound(Some(part)) => format!(
            "did not find the taskbar's buttons or tray icons ({} not found)",
            part.word()
        ),
    };
    line(&mut text, "Taskbar probe", &probe);
    let placement = match snapshot.placement {
        Placement::Unknown => "not placed yet".to_string(),
        Placement::Shown => "shown".to_string(),
        Placement::Hidden(why) => {
            format!("hidden {}", coded(Some(catalogue::pill_hidden(why))))
        }
    };
    line(&mut text, "Pill", &placement);
    line(&mut text, "Claude Code", &state(snapshot.claude, true));
    line(&mut text, "GitHub Copilot", &state(snapshot.copilot, false));

    let skip = snapshot.log_lines.len().saturating_sub(MAX_LOG_LINES);
    let tail = &snapshot.log_lines[skip..];
    text.push_str(&format!("\nLog, last {} lines:\n", tail.len()));
    for raw in tail {
        match safe_line(raw, &snapshot.private_words) {
            Some(kept) => text.push_str(&kept),
            None => text.push_str(LEFT_OUT),
        }
        text.push('\n');
    }
    text
}

fn line(text: &mut String, name: &str, value: &str) {
    text.push_str(name);
    text.push_str(": ");
    text.push_str(value);
    text.push('\n');
}

/// `value` with anything that is not a plain printable character taken out.
fn plain(value: &str) -> String {
    value
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+'))
        .collect()
}

fn coded(entry: Option<&ErrorCode>) -> String {
    entry.map_or(String::new(), |entry| format!("({})", entry.code))
}

fn state(state: ProviderState, claude: bool) -> String {
    let word = match state {
        ProviderState::Off => "off",
        ProviderState::Ok => "ok",
        ProviderState::Expired => "sign-in expired",
        ProviderState::NoSignIn => "no sign-in",
        ProviderState::Refused => "sign-in refused",
        ProviderState::NoBudget => "no credit budget",
        ProviderState::RateLimited => "asked to wait",
        ProviderState::Offline => "offline",
        ProviderState::BadAnswer => "answer not understood",
    };
    let entry = if claude {
        catalogue::claude_state(state)
    } else {
        catalogue::copilot_state(state)
    };
    match entry {
        Some(entry) => format!("{word} ({})", entry.code),
        None => word.to_string(),
    }
}

/// The log line as it may be shown, or none when it may not.
fn safe_line(raw: &str, private_words: &[String]) -> Option<String> {
    let raw = raw.trim_end_matches(['\r', '\n']);
    if !has_log_shape(raw) || !raw.chars().all(|c| matches!(c, ' '..='~')) {
        return None;
    }
    if raw.contains(['\\', '/', '@']) {
        return None;
    }
    let lower = raw.to_ascii_lowercase();
    if private_words.iter().any(|word| mentions(&lower, word)) {
        return None;
    }
    let mut out = String::new();
    let mut words = raw.split(' ').peekable();
    let mut first = true;
    while let Some(word) = words.next() {
        let shown = if let Some(value) = word.strip_prefix("instance=") {
            // A value that is not the default one comes from the data folder's path.
            if value == DEFAULT_INSTANCE {
                word.to_string()
            } else {
                "instance=custom".to_string()
            }
        } else if (first && is_timestamp(word)) || word.is_empty() {
            word.to_string()
        } else if looks_like_token(word) {
            return None;
        } else {
            word.to_string()
        };
        first = false;
        out.push_str(&shown);
        if words.peek().is_some() {
            out.push(' ');
        }
    }
    Some(out)
}

/// A log line starts with its time, or is indented (a kind name under a line).
fn has_log_shape(line: &str) -> bool {
    match line.split(' ').next() {
        Some("") => line.starts_with("  ") && line.trim().len() > 1,
        Some(first) => is_timestamp(first),
        None => false,
    }
}

/// `2026-11-09T14:03:12.345+01:00`.
fn is_timestamp(word: &str) -> bool {
    let bytes = word.as_bytes();
    bytes.len() >= 19
        && bytes[..4].iter().all(u8::is_ascii_digit)
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes[10] == b'T'
        && bytes[13] == b':'
        && bytes[16] == b':'
        && word
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'-' | b':' | b'.' | b'+' | b'T' | b'Z'))
}

/// A long word with a digit, a dash or a dot in it, or any word of 32 characters or more, may be a
/// token. For a `name=value` word the name is Sobreiro's own fixed word, and the whole value is
/// looked at, `=` padding included. A crash's place, `<file>.rs:<line>:<col>`, is not one.
fn looks_like_token(word: &str) -> bool {
    if is_source_place(word) {
        return false;
    }
    let word = match word.split_once('=') {
        Some((name, value))
            if !name.is_empty()
                && name.len() <= 24
                && name
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b == b'-' || b == b'_') =>
        {
            value
        }
        _ => word,
    };
    let long = word.len() >= 20
        && word
            .bytes()
            .any(|b| b.is_ascii_digit() || b == b'-' || b == b'.');
    long || word.len() >= 32
}

/// `word` is a source file's place as a crash line gives it: a lower-case file name ending in
/// `.rs`, then a line and a column, e.g. `connect_flow.rs:123:45`.
fn is_source_place(word: &str) -> bool {
    let mut parts = word.split(':');
    let (Some(file), Some(line), Some(column), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    let digits = |s: &str| !s.is_empty() && s.len() <= 6 && s.bytes().all(|b| b.is_ascii_digit());
    let Some(stem) = file.strip_suffix(".rs") else {
        return false;
    };
    !stem.is_empty()
        && stem.len() <= 40
        && stem
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        && digits(line)
        && digits(column)
}

/// `lower` (a line in lower case) holds `word`: as a part of a word when it is three letters or
/// more, and as a whole word when it is shorter, so that a short name does not wipe the log.
fn mentions(lower: &str, word: &str) -> bool {
    let word = word.trim().to_ascii_lowercase();
    if word.is_empty() {
        return false;
    }
    if word.len() >= 3 {
        return lower.contains(&word);
    }
    lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|part| part == word)
}
