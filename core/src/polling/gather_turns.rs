//! Whose turn it is to gather what a redraw draws from. The files are read away from the thread
//! that draws: at most one gather is under way, and the asks that come meanwhile share the next.
//!
//! A gather starts only once the one before it was taken, so an older one never draws over a
//! newer one, and what is on the disk at an ask is in a gather that started after it.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GatherTurns {
    under_way: bool,
    owed: bool,
}

impl GatherTurns {
    /// A redraw is asked for. True when a gather is to start now; else one is owed, and
    /// [`GatherTurns::taken`] says when.
    #[must_use = "a gather that is due has to be started, and taken when it comes back"]
    pub fn ask(&mut self) -> bool {
        self.owed = self.under_way;
        !std::mem::replace(&mut self.under_way, true)
    }

    /// The gather under way came back and is drawn. True when the owed one is to start now.
    #[must_use = "a gather that is due has to be started, and taken when it comes back"]
    pub fn taken(&mut self) -> bool {
        self.under_way = std::mem::take(&mut self.owed);
        self.under_way
    }
}

#[cfg(test)]
mod tests {
    use super::GatherTurns;

    #[test]
    fn an_ask_with_nothing_under_way_starts_at_once() {
        let mut turns = GatherTurns::default();
        assert!(turns.ask());
        assert!(!turns.taken());
        assert!(turns.ask());
    }

    #[test]
    fn asks_during_a_gather_share_one_that_starts_after_it() {
        let mut turns = GatherTurns::default();
        assert!(turns.ask());
        for _ in 0..5 {
            assert!(!turns.ask());
        }
        assert!(turns.taken());
        assert!(!turns.taken());
    }

    #[test]
    fn an_ask_during_the_owed_gather_is_owed_again() {
        let mut turns = GatherTurns::default();
        assert!(turns.ask());
        assert!(!turns.ask());
        assert!(turns.taken());
        assert!(!turns.ask());
        assert!(turns.taken());
        assert!(!turns.taken());
    }

    /// Every order of asks and returns: one gather at a time, and each ask is followed by a
    /// gather that starts after it.
    #[test]
    fn whatever_the_order_the_last_ask_is_answered_by_a_later_gather() {
        for walk in 0..1u32 << 12 {
            let mut turns = GatherTurns::default();
            let (mut under_way, mut last_ask, mut last_start) = (false, 0, 0);
            for step in 1..=12 {
                if walk >> (step - 1) & 1 == 1 {
                    last_ask = step;
                    if turns.ask() {
                        assert!(!under_way);
                        (under_way, last_start) = (true, step);
                    }
                } else if under_way {
                    under_way = turns.taken();
                    if under_way {
                        last_start = step;
                    }
                }
            }
            while under_way {
                under_way = turns.taken();
                if under_way {
                    last_start = 13;
                }
            }
            assert!(last_start >= last_ask, "walk {walk:b}");
        }
    }
}
