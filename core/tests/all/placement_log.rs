//! The pill's placement is written only once the probe has answered for the anchors held.
use sobreiro_core::diagnostics::placement_log::{Placed, PlacementLog};
use sobreiro_core::taskbar::pill_placement::PillHidden;

#[test]
fn placement_log_is_silent_while_the_probe_has_not_answered() {
    let mut log = PlacementLog::new();
    // Anchors are none while the first question is in flight: the placement says no anchors.
    assert_eq!(log.note(Some(PillHidden::NoAnchors)), None);
    assert_eq!(log.note(Some(PillHidden::NoAnchors)), None);
}

#[test]
fn placement_log_writes_the_hide_after_a_real_none_answer() {
    let mut log = PlacementLog::new();
    assert_eq!(log.note(Some(PillHidden::NoAnchors)), None);
    log.probe_answered();
    assert_eq!(
        log.note(Some(PillHidden::NoAnchors)),
        Some(Placed::Hidden(PillHidden::NoAnchors))
    );
    assert_eq!(log.note(Some(PillHidden::NoAnchors)), None);
}

#[test]
fn placement_log_says_shown_again_after_a_written_hide() {
    let mut log = PlacementLog::new();
    log.probe_answered();
    assert_eq!(
        log.note(Some(PillHidden::NoAnchors)),
        Some(Placed::Hidden(PillHidden::NoAnchors))
    );
    // Anchors arrive.
    assert_eq!(log.note(None), Some(Placed::Shown));
    assert_eq!(log.note(None), None);
}

#[test]
fn placement_log_does_not_write_the_first_show_at_start() {
    let mut log = PlacementLog::new();
    assert_eq!(log.note(Some(PillHidden::NoAnchors)), None);
    log.probe_answered();
    assert_eq!(log.note(None), None);
}

#[test]
fn placement_log_is_silent_again_after_the_anchors_are_dropped() {
    let mut log = PlacementLog::new();
    log.probe_answered();
    assert_eq!(log.note(None), None);
    // A scale change drops the anchors and hides the pill until the probe answers.
    log.anchors_dropped();
    assert_eq!(log.note(Some(PillHidden::NoAnchors)), None);
    log.probe_answered();
    assert_eq!(log.note(None), None);
}

#[test]
fn the_hidden_line_names_the_missing_part_with_a_fixed_word() {
    use sobreiro_core::diagnostics::placement_log::hidden_words;
    use sobreiro_core::taskbar::taskbar_layout::MissingPart;
    assert_eq!(
        hidden_words(PillHidden::NoAnchors, Some(MissingPart::Band)),
        "the pill is hidden: no anchors (band not found)"
    );
    assert_eq!(
        hidden_words(PillHidden::NoAnchors, Some(MissingPart::Buttons)),
        "the pill is hidden: no anchors (buttons not found)"
    );
    assert_eq!(
        hidden_words(PillHidden::NoAnchors, None),
        "the pill is hidden"
    );
    assert_eq!(
        hidden_words(PillHidden::NoRoom, Some(MissingPart::Tray)),
        "the pill is hidden"
    );
}
