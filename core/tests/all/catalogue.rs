//! The error catalogue: its rules, its lookup and the entry of every state and pill outcome.
use sobreiro_core::diagnostics::catalogue::{
    ALL, Level, claude_state, copilot_state, lookup, pill_hidden,
};
use sobreiro_core::polling::ProviderState;
use sobreiro_core::taskbar::pill_placement::PillHidden;

fn in_pattern(code: &str) -> bool {
    let bytes = code.as_bytes();
    // The letter is one of the areas: Claude, Copilot, bridge, pill, files, start.
    bytes.len() == 4 && b"CGBPFS".contains(&bytes[0]) && bytes[1..].iter().all(u8::is_ascii_digit)
}

#[test]
fn catalogue_has_no_duplicate_code() {
    for (i, a) in ALL.iter().enumerate() {
        for b in &ALL[i + 1..] {
            assert_ne!(a.code, b.code, "duplicate code {}", a.code);
        }
    }
}

#[test]
fn catalogue_codes_are_a_capital_and_three_digits() {
    for entry in ALL {
        assert!(
            in_pattern(entry.code),
            "{} is outside the pattern",
            entry.code
        );
    }
}

#[test]
fn catalogue_codes_are_sorted() {
    let codes: Vec<&str> = ALL.iter().map(|entry| entry.code).collect();
    let mut sorted = codes.clone();
    sorted.sort_unstable();
    assert_eq!(codes, sorted);
}

#[test]
fn catalogue_cause_and_fix_are_one_sentence() {
    for entry in ALL {
        for (name, text) in [("cause", entry.cause), ("fix", entry.fix)] {
            assert!(
                !text.trim().is_empty(),
                "{} has an empty {name}",
                entry.code
            );
            assert!(
                text.ends_with('.'),
                "{} {name} has no full stop",
                entry.code
            );
            assert!(
                !text[..text.len() - 1].contains(". "),
                "{} {name} is more than one sentence",
                entry.code
            );
        }
    }
}

#[test]
fn catalogue_lookup_ignores_case() {
    for text in ["P103", "p103"] {
        let entry = lookup(text).unwrap();
        assert_eq!(entry.code, "P103");
    }
    assert_eq!(lookup("g105").unwrap().code, "G105");
}

#[test]
fn catalogue_lookup_of_an_unknown_code_is_none() {
    for text in ["Z999", "", "P10", "P1033", " P103"] {
        assert!(lookup(text).is_none(), "{text:?} should be unknown");
    }
}

#[test]
fn catalogue_has_an_entry_for_every_failed_provider_state() {
    let failed = [
        ProviderState::Expired,
        ProviderState::NoSignIn,
        ProviderState::Refused,
        ProviderState::RateLimited,
        ProviderState::Offline,
        ProviderState::BadAnswer,
    ];
    for (n, state) in failed.into_iter().enumerate() {
        let claude = claude_state(state).unwrap();
        let copilot = copilot_state(state).unwrap();
        assert_eq!(claude.code, format!("C{}", 101 + n));
        assert_eq!(copilot.code, format!("G{}", 101 + n));
        assert!(ALL.contains(&claude) && ALL.contains(&copilot));
    }
    for state in [
        ProviderState::Off,
        ProviderState::Ok,
        ProviderState::NoBudget,
    ] {
        assert!(claude_state(state).is_none());
        assert!(copilot_state(state).is_none());
    }
}

#[test]
fn catalogue_has_an_entry_for_every_pill_outcome() {
    let outcomes = [
        PillHidden::NoAnchors,
        PillHidden::NotAtBottom,
        PillHidden::NoRoom,
        PillHidden::OffScreen,
    ];
    for (n, why) in outcomes.into_iter().enumerate() {
        let entry = pill_hidden(why);
        assert_eq!(entry.code, format!("P{}", 101 + n));
        assert_eq!(entry.level, Level::Warn);
        assert!(ALL.contains(&entry));
    }
}
