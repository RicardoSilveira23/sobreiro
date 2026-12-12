//! Keeps a healthy run quiet: one source does not write the same state twice in a row.

/// What one source last wrote, so that it writes again only after its state changed. A source is
/// a service's poll, the pill's placement, or one failure that is told once.
///
/// The key is the state, not the words: a line that differs only in its words (a place a token
/// was looked for, a figure) is the same state and stays quiet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogQuiet<State> {
    last: Option<State>,
}

impl<State: PartialEq> LogQuiet<State> {
    /// A source that has written nothing: its first state is written.
    pub fn new() -> LogQuiet<State> {
        LogQuiet { last: None }
    }

    /// A source whose state `state` is already known and needs no line: only a change from it is
    /// written.
    pub fn starting_at(state: State) -> LogQuiet<State> {
        LogQuiet { last: Some(state) }
    }

    /// Whether `state` is to be written: when it is not the one written last. It is remembered
    /// either way.
    pub fn changed(&mut self, state: State) -> bool {
        if self.last.as_ref() == Some(&state) {
            return false;
        }
        self.last = Some(state);
        true
    }
}

impl<State: PartialEq> Default for LogQuiet<State> {
    fn default() -> LogQuiet<State> {
        LogQuiet::new()
    }
}
