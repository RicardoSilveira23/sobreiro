//! When the pill is followed, and when UI Automation is asked about the taskbar: not while there
//! is no pill to see. The shell tells what it hears; the rules are here.

/// A reason the pill is not seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unseen {
    /// The settings keep the pill off.
    Off,
    /// The session is locked.
    Locked,
    /// The display is off.
    DisplayOff,
    /// A full-screen app hides the pill.
    FullScreen,
}

/// The reasons that hold now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PillWatch {
    off: bool,
    locked: bool,
    display_off: bool,
    full_screen: bool,
}

impl PillWatch {
    /// Notes whether a reason holds. True when questions were held back until now and may be
    /// asked again: one is owed at once, as the taskbar may have changed meanwhile.
    pub fn set(&mut self, reason: Unseen, holds: bool) -> bool {
        let asked = self.asks();
        *match reason {
            Unseen::Off => &mut self.off,
            Unseen::Locked => &mut self.locked,
            Unseen::DisplayOff => &mut self.display_off,
            Unseen::FullScreen => &mut self.full_screen,
        } = holds;
        !asked && self.asks()
    }

    pub fn holds(&self, reason: Unseen) -> bool {
        match reason {
            Unseen::Off => self.off,
            Unseen::Locked => self.locked,
            Unseen::DisplayOff => self.display_off,
            Unseen::FullScreen => self.full_screen,
        }
    }

    /// Whether UI Automation may be asked.
    pub fn asks(&self) -> bool {
        self.ticks() && !self.full_screen
    }

    /// Whether the short tick runs. It goes on under a full-screen app: the tick is what notices
    /// that the app is gone when no foreground change says so.
    pub fn ticks(&self) -> bool {
        !self.off && !self.locked && !self.display_off
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Unseen; 4] = [
        Unseen::Off,
        Unseen::Locked,
        Unseen::DisplayOff,
        Unseen::FullScreen,
    ];

    #[test]
    fn nothing_is_asked_while_the_pill_is_not_seen() {
        for reason in ALL {
            let mut watch = PillWatch::default();
            assert!(watch.asks() && watch.ticks());
            assert!(!watch.set(reason, true), "{reason:?}");
            assert!(!watch.asks(), "{reason:?}");
            assert_eq!(watch.ticks(), reason == Unseen::FullScreen, "{reason:?}");
        }
    }

    #[test]
    fn a_question_is_owed_once_when_the_last_reason_ends() {
        for reason in ALL {
            let mut watch = PillWatch::default();
            watch.set(reason, true);
            assert!(watch.set(reason, false), "{reason:?}");
            assert!(!watch.set(reason, false), "{reason:?}");
        }
        let mut watch = PillWatch::default();
        watch.set(Unseen::Locked, true);
        watch.set(Unseen::DisplayOff, true);
        assert!(!watch.set(Unseen::DisplayOff, false));
        assert!(watch.set(Unseen::Locked, false));
    }
}
