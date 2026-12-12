//! A healthy run is quiet: a source writes a state once, and again only after it changed.
use sobreiro_core::diagnostics::catalogue::{claude_state, pill_hidden};
use sobreiro_core::diagnostics::log_quiet::LogQuiet;
use sobreiro_core::polling::ProviderState;
use sobreiro_core::taskbar::pill_placement::PillHidden;

/// How many of `states` a source writes.
fn written<State: PartialEq + Copy>(
    quiet: &mut LogQuiet<State>,
    states: impl IntoIterator<Item = State>,
) -> usize {
    states
        .into_iter()
        .filter(|state| quiet.changed(*state))
        .count()
}

#[test]
fn log_quiet_writes_the_first_state() {
    let mut quiet = LogQuiet::new();
    assert!(quiet.changed(ProviderState::Ok));
}

#[test]
fn log_quiet_does_not_write_a_repeat() {
    let mut quiet = LogQuiet::new();
    assert!(quiet.changed(ProviderState::Offline));
    assert!(!quiet.changed(ProviderState::Offline));
    assert!(!quiet.changed(ProviderState::Offline));
}

#[test]
fn log_quiet_writes_again_after_a_change() {
    let mut quiet = LogQuiet::new();
    assert!(quiet.changed(ProviderState::Offline));
    assert!(quiet.changed(ProviderState::Ok));
    assert!(quiet.changed(ProviderState::Offline));
}

#[test]
fn log_quiet_an_hour_of_ok_polls_adds_no_line() {
    // A poll every five minutes for an hour, after the one that brought the service up.
    let mut quiet = LogQuiet::new();
    assert!(quiet.changed(ProviderState::Ok));
    let polls = (0..12).map(|_| ProviderState::Ok);
    assert_eq!(written(&mut quiet, polls), 0);
}

#[test]
fn log_quiet_a_source_that_starts_at_a_state_is_quiet_until_it_changes() {
    let mut quiet = LogQuiet::starting_at(None::<PillHidden>);
    assert!(!quiet.changed(None));
    assert!(quiet.changed(Some(PillHidden::NoRoom)));
    assert!(!quiet.changed(Some(PillHidden::NoRoom)));
    // Hidden for another reason is another state, and has its own code.
    assert!(quiet.changed(Some(PillHidden::NotAtBottom)));
    // Shown again.
    assert!(quiet.changed(None));
}

#[test]
fn log_quiet_a_failure_that_comes_back_is_written_each_time_it_comes() {
    let mut quiet = LogQuiet::new();
    let states = [
        ProviderState::Ok,
        ProviderState::Offline,
        ProviderState::Offline,
        ProviderState::Ok,
        ProviderState::Offline,
    ];
    assert_eq!(written(&mut quiet, states), 4);
}

#[test]
fn log_quiet_keys_on_the_state_and_so_on_its_code() {
    // Two different states never share a code, so a change of state is a change of code.
    let a = claude_state(ProviderState::Offline).unwrap().code;
    let b = claude_state(ProviderState::RateLimited).unwrap().code;
    assert_ne!(a, b);
    assert_ne!(
        pill_hidden(PillHidden::NoRoom).code,
        pill_hidden(PillHidden::NoAnchors).code
    );
}
