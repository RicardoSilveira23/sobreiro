//! When the pill is followed, and when UI Automation is asked about the taskbar: not while there
//! is no pill to see. The shell tells what it hears; the rules are here.

use chrono::TimeDelta;

/// How long the session counts as locked while Windows cannot say whether it is.
pub const UNKNOWN_LIMIT: TimeDelta = TimeDelta::minutes(5);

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

/// Whether a session noted as locked still is, when Windows is asked: the message of an unlock may
/// have been missed. Moments are spans since some start.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LockCheck {
    unknown_since: Option<TimeDelta>,
}

impl LockCheck {
    /// Takes Windows' answer at `now`, None when it could not say. An unknown answer leaves the
    /// session locked until there was nothing else for [`UNKNOWN_LIMIT`]: a pill that is followed
    /// for nothing is better than one that is dead.
    pub fn still_locked(&mut self, answer: Option<bool>, now: TimeDelta) -> bool {
        let since = match answer {
            Some(_) => None,
            None => Some(self.unknown_since.unwrap_or(now)),
        };
        let locked = answer.unwrap_or_else(|| {
            since
                .and_then(|since| now.checked_sub(&since))
                .is_some_and(|unknown| unknown < UNKNOWN_LIMIT)
        });
        // The next lock starts afresh.
        self.unknown_since = since.filter(|_| locked);
        locked
    }

    /// The session was locked or unlocked by a message.
    pub fn told(&mut self) {
        self.unknown_since = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lock_holds_through_unknown_answers_for_a_while() {
        let s = TimeDelta::seconds;
        let mut check = LockCheck::default();
        assert!(check.still_locked(Some(true), s(0)));
        assert!(check.still_locked(None, s(30)));
        assert!(check.still_locked(None, s(329)));
        assert!(!check.still_locked(None, s(330)));
        // Locked again: the while starts again.
        assert!(check.still_locked(None, s(400)));
        assert!(check.still_locked(Some(true), s(690)));
        assert!(check.still_locked(None, s(720)));
        assert!(!check.still_locked(Some(false), s(750)));
        assert!(check.still_locked(None, s(800)));
        check.told();
        assert!(check.still_locked(None, s(1200)));
    }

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
