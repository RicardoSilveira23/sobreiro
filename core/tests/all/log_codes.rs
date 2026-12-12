//! The code a log line carries is in the catalogue. Callers pass typed entries, so a free code
//! string does not compile; this reads the source to see that every entry named in it exists, that
//! a `warn` names a warn entry and an `error` an error entry, and that no `say(` call is left.
use std::path::{Path, PathBuf};

use sobreiro_core::diagnostics::catalogue::{ALL, Level};

/// Every `.rs` file under the shell's and Core's source.
fn sources() -> Vec<(PathBuf, String)> {
    let core = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut found = Vec::new();
    let mut folders = vec![core.join("src"), core.join("../shell/windows/src")];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                let text = std::fs::read_to_string(&path).unwrap();
                found.push((path, text));
            }
        }
    }
    assert!(found.len() > 50, "the sources were not found");
    found
}

/// Each `catalogue::<code>` in `text`, with the text before it.
fn entries_named(text: &str) -> Vec<(&str, &str)> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(at) = text[from..].find("catalogue::") {
        let start = from + at + "catalogue::".len();
        let code: &str = text[start..]
            .split(|c: char| !c.is_ascii_alphanumeric())
            .next()
            .unwrap();
        let first = code.as_bytes().first().copied().unwrap_or(0);
        if code.len() == 4
            && first.is_ascii_uppercase()
            && code[1..].bytes().all(|b| b.is_ascii_digit())
        {
            found.push((code, &text[..from + at]));
        }
        from = start;
    }
    found
}

#[test]
fn log_codes_every_entry_the_source_names_is_in_the_catalogue() {
    for (path, text) in sources() {
        for (code, _) in entries_named(&text) {
            assert!(
                ALL.iter().any(|entry| entry.code == code),
                "{} names {code}, which is not in the catalogue",
                path.display()
            );
        }
    }
}

#[test]
fn log_codes_a_warn_names_a_warn_entry_and_an_error_an_error_entry() {
    for (path, text) in sources() {
        for (code, before) in entries_named(&text) {
            // The call this entry is the first argument of: `warn(&` or `error(&` just before.
            let call = before.trim_end().strip_suffix('&').map(str::trim_end);
            let want = match call {
                Some(call) if call.ends_with("warn(") => Level::Warn,
                Some(call) if call.ends_with("error(") || call.ends_with("error_with_kind(") => {
                    Level::Error
                }
                _ => continue,
            };
            let entry = ALL.iter().find(|entry| entry.code == code).unwrap();
            assert_eq!(
                entry.level,
                want,
                "{} writes {code} at the wrong level",
                path.display()
            );
        }
    }
}

#[test]
fn log_codes_no_say_call_is_left() {
    for (path, text) in sources() {
        for (n, line) in text.lines().enumerate() {
            let mut rest = line;
            while let Some(at) = rest.find("say") {
                let before = rest[..at].chars().next_back();
                let after = &rest[at + 3..];
                let word_before = before.is_some_and(|c| c.is_alphanumeric() || c == '_');
                let called = after.starts_with('(')
                    || after.starts_with("_written(")
                    || after.starts_with("_with_kind(");
                assert!(
                    word_before || !called,
                    "{}:{} still calls say",
                    path.display(),
                    n + 1
                );
                rest = after;
            }
        }
    }
}
