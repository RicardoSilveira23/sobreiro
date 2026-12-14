//! The manual's "Error codes" section is written from the catalogue, between two markers in
//! `site/manual/index.html`. When the committed section differs from what the catalogue gives,
//! this test writes the right one and fails; run it again and it passes.
use sobreiro_core::connect::connect_message;
use sobreiro_core::diagnostics::catalogue::{ALL, ErrorCode, Level};
use sobreiro_core::live::claude_sign_in::{SIGN_IN_TITLE, SIGN_OUT_TITLE};

const START: &str = "<!-- error-codes:start -->";
const END: &str = "<!-- error-codes:end -->";

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// The menu's labels the catalogue's words may name, from core, which holds them.
fn menu_names() -> Vec<&'static str> {
    vec![
        connect_message::title(true),
        connect_message::title(false),
        connect_message::RECONNECT_TITLE,
        SIGN_IN_TITLE,
        SIGN_OUT_TITLE,
    ]
}

/// The commands and file names the words may name, set in `<code>`.
const CODE_NAMES: &[&str] = &[
    "claude auth logout",
    "gh auth login",
    "claude",
    "config.json",
    "usage.json",
    "gh",
];

/// How a recognised piece of text is wrapped.
#[derive(Clone, Copy)]
enum Style {
    Ui,
    Code,
    Number,
}

impl Style {
    fn class(self) -> &'static str {
        match self {
            Style::Ui => "<span class=\"ui\">",
            Style::Code => "<code>",
            Style::Number => "<span class=\"n\">",
        }
    }

    fn close(self) -> &'static str {
        match self {
            Style::Code => "</code>",
            _ => "</span>",
        }
    }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Wraps menu names in `ui`, commands and file names in `code` and bare numbers in `n`, in text
/// that is already escaped. Names are tried longest first and match whole words only, so
/// "C105" and "gh" inside "through" stay as they are.
fn style(escaped: &str) -> String {
    let mut names: Vec<(String, Style)> = menu_names()
        .into_iter()
        .map(|name| (escape(name), Style::Ui))
        .chain(CODE_NAMES.iter().map(|name| (escape(name), Style::Code)))
        .collect();
    names.sort_by_key(|(name, _)| std::cmp::Reverse(name.len()));

    let mut out = String::new();
    let mut before: Option<char> = None;
    let mut rest = escaped;
    while let Some(first) = rest.chars().next() {
        // A name never starts inside a word or a path ("through", ".claude").
        let boundary = !before.is_some_and(|c| is_word(c) || c == '.' || c == '\\' || c == '/');
        let named = names.iter().find(|(name, _)| {
            boundary
                && rest.starts_with(name.as_str())
                && !rest[name.len()..].chars().next().is_some_and(is_word)
        });
        let hit = match named {
            Some((name, style)) => Some((name.len(), *style)),
            None if boundary && first.is_ascii_digit() => {
                // Digits, with a decimal part when a dot is followed by a digit ("2.0").
                let digits = |s: &str| s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
                let mut len = digits(rest);
                if rest[len..].starts_with('.')
                    && rest[len + 1..].starts_with(|c: char| c.is_ascii_digit())
                {
                    len += 1 + digits(&rest[len + 1..]);
                }
                (!rest[len..].chars().next().is_some_and(is_word)).then_some((len, Style::Number))
            }
            None => None,
        };
        let len = match hit {
            Some((len, style)) => {
                out.push_str(style.class());
                out.push_str(&rest[..len]);
                out.push_str(style.close());
                len
            }
            None => {
                out.push(first);
                first.len_utf8()
            }
        };
        before = rest[..len].chars().last();
        rest = &rest[len..];
    }
    out
}

/// The text of a cause or a fix: escaped, then styled.
fn words(text: &str) -> String {
    style(&escape(text))
}

/// The level as the manual shows it: the style that colours it and its label.
fn level(level: Level) -> (&'static str, &'static str) {
    match level {
        Level::Warn => ("lvl-warn", "Warning"),
        Level::Error => ("lvl-err", "Error"),
    }
}

/// What each code's letter stands for, in the catalogue's order.
const GROUPS: &[(char, &str)] = &[
    ('B', "the bridge and Connect"),
    ('C', "Claude Code's Live usage"),
    ('F', "files in the data folder"),
    ('G', "GitHub Copilot"),
    ('P', "the pill and the taskbar"),
    ('S', "starting and the shell"),
];

fn group_name(letter: char) -> &'static str {
    GROUPS
        .iter()
        .find(|(l, _)| *l == letter)
        .map(|(_, name)| *name)
        .unwrap_or_else(|| panic!("no group name for the letter {letter}: add it to GROUPS"))
}

/// The section for `codes`, in the manual's own pattern: a line of links to each letter's group,
/// then a table with one row group per letter, headed by the letter and what it stands for, and
/// one row per code: the code and its level as the row's head, then the cause and the fix.
fn section(codes: &[&ErrorCode]) -> String {
    let mut letters: Vec<char> = Vec::new();
    for code in codes {
        let letter = code.code.chars().next().unwrap();
        if letters.last() != Some(&letter) {
            letters.push(letter);
        }
    }
    let index: Vec<String> = letters
        .iter()
        .map(|l| {
            format!(
                "<a href=\"#codes-{}\" aria-label=\"{l}: {}\">{l}</a>",
                l.to_ascii_lowercase(),
                group_name(*l)
            )
        })
        .collect();
    let mut out = format!(
        "      <p class=\"code-index\">By letter: {}</p>\n      <table class=\"codes\">\n        <caption class=\"vh\">Error codes: what happened and what to do</caption>\n        <thead><tr><th scope=\"col\">Code</th><th scope=\"col\">What happened</th><th scope=\"col\">What to do</th></tr></thead>\n",
        index.join(" ")
    );
    let mut open: Option<char> = None;
    for code in codes {
        let letter = code.code.chars().next().unwrap();
        if open != Some(letter) {
            if open.is_some() {
                out.push_str("        </tbody>\n");
            }
            out.push_str(&format!(
                "        <tbody>\n          <tr class=\"grp\"><th scope=\"rowgroup\" colspan=\"3\" id=\"codes-{}\" tabindex=\"-1\"><span class=\"grp-l\">{letter}</span> {}</th></tr>\n",
                letter.to_ascii_lowercase(),
                escape(group_name(letter))
            ));
            open = Some(letter);
        }
        let id = escape(code.code);
        let (class, label) = level(code.level);
        out.push_str(&format!(
            "          <tr id=\"{id}\" tabindex=\"-1\"><th scope=\"row\"><span class=\"code-id\">{id}</span> <span class=\"lvl {class}\">{label}</span></th><td>{}</td><td>{}</td></tr>\n",
            words(code.cause),
            words(code.fix),
        ));
    }
    out.push_str("        </tbody>\n      </table>");
    out
}

/// The ids of the rows in a section, in order.
fn ids(text: &str) -> Vec<String> {
    text.split("<tr id=\"")
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
        .map(str::to_string)
        .collect()
}

fn page_path() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../site/manual/index.html")
}

#[test]
fn the_manual_lists_every_code_of_the_catalogue() {
    let path = page_path();
    let page = std::fs::read_to_string(&path)
        .unwrap()
        .replace("\r\n", "\n");
    let start = page.find(START).expect("the start marker is missing") + START.len();
    let end = page.find(END).expect("the end marker is missing");
    assert!(start <= end, "the markers are the wrong way round");

    let wanted = format!("\n{}\n      ", section(ALL));
    let committed = &page[start..end];
    if committed == wanted {
        return;
    }

    let have = ids(committed);
    let missing: Vec<&str> = ALL
        .iter()
        .map(|code| code.code)
        .filter(|code| !have.iter().any(|id| id == code))
        .collect();
    let extra: Vec<&String> = have
        .iter()
        .filter(|id| !ALL.iter().any(|code| code.code == id.as_str()))
        .collect();
    let written = format!("{}{wanted}{}", &page[..start], &page[end..]);
    std::fs::write(&path, written).unwrap();
    panic!(
        "the manual's Error codes section was out of date (missing {missing:?}, not in the \
         catalogue {extra:?}); it is written now, so run the test again and commit \
         site/manual/index.html"
    );
}

#[test]
fn the_section_has_one_anchored_row_per_code() {
    let text = section(ALL);
    assert_eq!(
        ids(&text),
        ALL.iter().map(|code| code.code).collect::<Vec<_>>()
    );
}

#[test]
fn what_the_catalogue_says_is_escaped() {
    let tricky = ErrorCode {
        code: "B1\"9",
        level: Level::Warn,
        cause: "a <b> & c",
        fix: "say \"no\"",
    };
    let text = section(&[&tricky]);
    assert!(text.contains("a &lt;b&gt; &amp; c"));
    assert!(text.contains("say &quot;no&quot;"));
    assert!(text.contains("id=\"B1&quot;9\""));
    assert!(!text.contains("<b>"));
}

#[test]
fn every_level_has_its_label_and_style() {
    assert_eq!(level(Level::Warn), ("lvl-warn", "Warning"));
    assert_eq!(level(Level::Error), ("lvl-err", "Error"));
}

#[test]
fn a_menu_name_inside_a_longer_phrase_is_wrapped() {
    assert_eq!(
        words("Right-click Sobreiro and choose Sign in to Claude Code."),
        "Right-click Sobreiro and choose <span class=\"ui\">Sign in to Claude Code</span>."
    );
    assert_eq!(
        words(
            "Choose Reconnect to Claude Code, or Disconnect from Claude Code and Connect to Claude Code again."
        ),
        "Choose <span class=\"ui\">Reconnect to Claude Code</span>, or <span class=\"ui\">Disconnect from Claude Code</span> and <span class=\"ui\">Connect to Claude Code</span> again."
    );
    assert_eq!(
        words("Claude Code's sign-in has expired."),
        "Claude Code's sign-in has expired."
    );
}

#[test]
fn every_menu_name_is_a_real_menu_label() {
    // The labels come from core, which the shell's menu reads too; the shell's tests pin them.
    let mut names = menu_names();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "Connect to Claude Code",
            "Disconnect from Claude Code",
            "Reconnect to Claude Code",
            "Sign in to Claude Code",
            "Sign out of Claude Code",
        ]
    );
}

#[test]
fn commands_and_file_names_are_wrapped_longest_first() {
    assert_eq!(
        words("Run claude auth logout in a terminal."),
        "Run <code>claude auth logout</code> in a terminal."
    );
    assert_eq!(
        words("Run claude from a terminal."),
        "Run <code>claude</code> from a terminal."
    );
    assert_eq!(
        words("config.json or gh, not through."),
        "<code>config.json</code> or <code>gh</code>, not through."
    );
}

#[test]
fn a_bare_number_is_wrapped_and_one_inside_a_word_is_not() {
    assert_eq!(
        words("every 2 minutes"),
        "every <span class=\"n\">2</span> minutes"
    );
    assert_eq!(words("see C105 and 3x and x3"), "see C105 and 3x and x3");
}

#[test]
fn escaped_text_is_wrapped_after_escaping() {
    assert_eq!(
        words("a <b> & claude 2"),
        "a &lt;b&gt; &amp; <code>claude</code> <span class=\"n\">2</span>"
    );
}

#[test]
fn a_decimal_is_one_number() {
    assert_eq!(
        words("install 2.1 or later."),
        "install <span class=\"n\">2.1</span> or later."
    );
}

#[test]
fn a_whole_command_is_wrapped_and_a_name_in_a_path_is_not() {
    assert_eq!(
        words("run gh auth login, then .claude and x/gh stay"),
        "run <code>gh auth login</code>, then .claude and x/gh stay"
    );
}
