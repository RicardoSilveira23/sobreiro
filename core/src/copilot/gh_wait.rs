//! How long `gh` is left alone after it gave nothing to show. Asking it starts a program, so one
//! that had no token, or a token GitHub would not show a budget for, is not started again at each
//! poll while nothing about its sign-in changed. What is kept is the word for what it came to,
//! never a token.
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::SystemTime;

use chrono::{DateTime, TimeDelta, Utc};

/// The longest a sign-in that leaves no trace in the stamp goes unnoticed, and so does a change
/// on GitHub's side, such as a plan that gained a budget.
const WAIT: TimeDelta = TimeDelta::minutes(30);

/// The longest between two "none" answers that count together. Over [`WAIT`], so that the
/// answer after a wait still follows the one before it.
const PAIR: TimeDelta = TimeDelta::minutes(60);

/// What tells cheaply that a sign-in with `gh` may have changed: where `gh` is, and when its
/// file of signed-in accounts was last written. See [`gh_cli::stamp`](super::gh_cli::stamp).
pub type Stamp = (Option<PathBuf>, Option<SystemTime>);

struct Known {
    word: &'static str,
    stamp: Stamp,
    at: DateTime<Utc>,
    /// Stands for asking again. A first "none" does not: see [`GhWait::keep`].
    holds: bool,
}

/// What is to be done about `gh` now.
pub(super) enum Recall {
    /// The word it came to before stands for asking it.
    Stands(&'static str),
    /// It is to be asked. `none_before` says that the last time it had no token.
    Ask { none_before: bool },
}

/// What `gh` came to the last time it was asked, when that gave nothing to show.
pub struct GhWait {
    stamp: Box<dyn Fn() -> Stamp + Send + Sync>,
    known: Mutex<Option<Known>>,
}

impl GhWait {
    /// `stamp` reads the files' times now.
    pub fn new(stamp: impl Fn() -> Stamp + Send + Sync + 'static) -> GhWait {
        GhWait {
            stamp: Box::new(stamp),
            known: Mutex::new(None),
        }
    }

    fn known(&self) -> MutexGuard<'_, Option<Known>> {
        match self.known.lock() {
            Ok(known) => known,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    pub(super) fn stamp(&self) -> Stamp {
        (self.stamp)()
    }

    /// Whether `gh` is to be asked now: what is held is then forgotten.
    pub(super) fn recall(&self, stamp: &Stamp, now: DateTime<Utc>) -> Recall {
        let mut known = self.known();
        let Some(held) = known.take() else {
            return Recall::Ask { none_before: false };
        };
        let word = held.word;
        let age = now.signed_duration_since(held.at);
        // A clock set back ends the wait.
        if !held.holds || held.stamp != *stamp || age < TimeDelta::zero() || age >= WAIT {
            // Two answers count together only when they are about one sign-in and close in time.
            return Recall::Ask {
                none_before: word == "none"
                    && held.stamp == *stamp
                    && age >= TimeDelta::zero()
                    && age < PAIR,
            };
        }
        *known = Some(held);
        Recall::Stands(word)
    }

    /// Takes in what asking `gh` came to. `stamp` is the one read before it was asked, so a
    /// sign-in made meanwhile is seen at the next poll. False when the answer is in doubt: `gh`
    /// ends the same way with no sign-in and when it could not read the one it has, so one that is
    /// there has to say "none" twice in a row, and is asked again at the next poll until then.
    pub(super) fn keep(
        &self,
        word: &'static str,
        stamp: Stamp,
        now: DateTime<Utc>,
        none_before: bool,
    ) -> bool {
        let sure = word != "none" || none_before || stamp.0.is_none();
        if matches!(word, "none" | "no-token" | "refused" | "no-budget") {
            *self.known() = Some(Known {
                word,
                stamp,
                at: now,
                holds: sure,
            });
        }
        sure
    }
}
