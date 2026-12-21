//! The menu's Copy diagnostics: gathers what the shell knows, lets Core make the text, and puts it
//! on the clipboard. The log is read, never written; no file is made and nothing is sent. It runs on
//! a thread of its own: another program may hold the clipboard for a while.
use crate::diagnostics::Diagnostics;
use crate::win::{clipboard, registry};
use sobreiro_core::diagnostics::catalogue;
use sobreiro_core::diagnostics::diagnostics_text::{
    self, DiagnosticsSnapshot, MAX_LOG_LINES, Placement, ProbeOutcome,
};
use sobreiro_core::polling::ProviderState;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::Arc;

/// The most bytes read from the end of a log file: far more than 50 lines.
const READ_LIMIT: u64 = 65_536;

/// What the pill's host knows, which the log does not say.
pub struct Facts {
    pub scale_percent: Option<u32>,
    pub light_theme: Option<bool>,
    pub probe: ProbeOutcome,
    pub placement: Placement,
    pub claude: ProviderState,
    pub copilot: ProviderState,
}

/// Copies the diagnostics to the clipboard, owned by the window `owner`, without waiting for it. A
/// failure writes one warn line and changes nothing else.
pub fn start(owner: isize, facts: Facts, diagnostics: Arc<Diagnostics>) {
    let log = diagnostics.clone();
    let started = std::thread::Builder::new()
        .name("copy-diagnostics".to_string())
        .spawn(move || {
            let text = diagnostics_text::build(&snapshot(&facts, log.path()));
            if !clipboard::set_text(owner, &text) {
                tell_failed(&log);
            }
        });
    if started.is_err() {
        tell_failed(&diagnostics);
    }
}

fn tell_failed(diagnostics: &Diagnostics) {
    diagnostics.warn(
        &catalogue::S107,
        "the diagnostics could not be copied to the clipboard",
    );
}

fn snapshot(facts: &Facts, log: &Path) -> DiagnosticsSnapshot {
    let previous = {
        let mut name = log.file_stem().unwrap_or_default().to_os_string();
        name.push(".1");
        if let Some(extension) = log.extension() {
            name.push(".");
            name.push(extension);
        }
        log.with_file_name(name)
    };
    DiagnosticsSnapshot {
        version: env!("CARGO_PKG_VERSION").to_string(),
        windows_build: registry::windows_build(),
        scale_percent: facts.scale_percent,
        light_theme: facts.light_theme,
        probe: facts.probe,
        placement: facts.placement,
        claude: facts.claude,
        copilot: facts.copilot,
        log_lines: tail(&[&previous, log]),
        private_words: ["USERNAME", "COMPUTERNAME"]
            .iter()
            .filter_map(|name| std::env::var(name).ok())
            .collect(),
    }
}

/// The last lines of the files, oldest first: `files` run from the oldest to the newest.
fn tail(files: &[&Path]) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for file in files {
        lines.extend(read_end(file).lines().map(str::to_string));
    }
    let skip = lines.len().saturating_sub(MAX_LOG_LINES);
    lines.drain(..skip);
    lines
}

/// The end of a file as text, from the first whole line in its last `READ_LIMIT` bytes. Empty when
/// the file is missing or cannot be read.
fn read_end(path: &Path) -> String {
    let Ok(mut file) = File::open(path) else {
        return String::new();
    };
    let Ok(size) = file.metadata().map(|meta| meta.len()) else {
        return String::new();
    };
    let start = size.saturating_sub(READ_LIMIT);
    let mut bytes = Vec::new();
    if file.seek(SeekFrom::Start(start)).is_err() || file.read_to_end(&mut bytes).is_err() {
        return String::new();
    }
    if start > 0 {
        // The first line is cut: it is let go.
        let first = bytes
            .iter()
            .position(|b| *b == b'\n')
            .map_or(bytes.len(), |at| at + 1);
        bytes.drain(..first);
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("sobreiro-copy-diag-{name}"));
        let _ = std::fs::remove_dir_all(&folder);
        assert!(std::fs::create_dir_all(&folder).is_ok());
        folder
    }

    #[test]
    fn the_tail_is_the_last_50_lines_across_two_files() {
        let folder = folder("tail");
        let old = folder.join("log.1.txt");
        let new = folder.join("log.txt");
        let numbered = |from: u32, to: u32| {
            (from..to)
                .map(|n| format!("line {n}\n"))
                .collect::<String>()
        };
        assert!(std::fs::write(&old, numbered(0, 40)).is_ok());
        assert!(std::fs::write(&new, numbered(40, 60)).is_ok());
        let lines = tail(&[&old, &new]);
        assert_eq!(lines.len(), 50);
        assert_eq!(lines.first().map(String::as_str), Some("line 10"));
        assert_eq!(lines.last().map(String::as_str), Some("line 59"));
        assert!(tail(&[&folder.join("none.txt")]).is_empty());
        let _ = std::fs::remove_dir_all(&folder);
    }
}
