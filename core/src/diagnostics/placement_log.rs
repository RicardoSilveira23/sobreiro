//! When the pill's placement is worth a line: only once the taskbar has been asked where the tray
//! icons are, and only when the outcome changed.
use super::log_quiet::LogQuiet;
use crate::taskbar::pill_placement::PillHidden;
use crate::taskbar::taskbar_layout::MissingPart;

/// What a change of the pill's placement says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placed {
    /// The pill is hidden, and why.
    Hidden(PillHidden),
    /// The pill is shown again after a hide that was written.
    Shown,
}

/// The words of the log line for a hidden pill. Without anchors they name the part of the taskbar
/// that was not found, as a fixed word, when the probe said which.
pub fn hidden_words(why: PillHidden, missing: Option<MissingPart>) -> String {
    match (why, missing) {
        (PillHidden::NoAnchors, Some(part)) => {
            format!("the pill is hidden: no anchors ({} not found)", part.word())
        }
        _ => "the pill is hidden".to_string(),
    }
}

/// Decides which placements are written. Before the probe has answered for the anchors now held,
/// a placement without anchors says nothing about the taskbar, so it is not written and not
/// remembered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlacementLog {
    quiet: LogQuiet<Option<PillHidden>>,
    answered: bool,
}

impl PlacementLog {
    /// Nothing written yet, and the pill taken as shown: a first show at start has no line.
    pub fn new() -> PlacementLog {
        PlacementLog {
            quiet: LogQuiet::starting_at(None),
            answered: false,
        }
    }

    /// The probe answered for the anchors now held (an answer of none counts).
    pub fn probe_answered(&mut self) {
        self.answered = true;
    }

    /// The anchors were dropped (a scale change, a new taskbar): placements say nothing until the
    /// probe answers again.
    pub fn anchors_dropped(&mut self) {
        self.answered = false;
    }

    /// What to write for a placement whose outcome is `hidden`, if anything.
    pub fn note(&mut self, hidden: Option<PillHidden>) -> Option<Placed> {
        if !self.answered || !self.quiet.changed(hidden) {
            return None;
        }
        Some(match hidden {
            Some(why) => Placed::Hidden(why),
            None => Placed::Shown,
        })
    }
}

impl Default for PlacementLog {
    fn default() -> PlacementLog {
        PlacementLog::new()
    }
}
