//! The wait for UI Automation's answer: one question at a time, and a question that never comes
//! back is given up with the worker it hangs on, so another can be asked. A moment here is a span
//! since some start, as in [`super::taskbar_query_schedule`].
use chrono::TimeDelta;

/// How long an answer may take before its worker is given up.
pub const ANSWER_LIMIT: TimeDelta = TimeDelta::seconds(10);

/// The most workers given up at a time: each may hold a thread for good. After that the last one
/// is waited for. One that answers after all makes room for another.
pub const MOST_GIVEN_UP: usize = 3;

/// The question that is out, if one is.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ProbeWait {
    question: u64,
    asked_at: Option<TimeDelta>,
    /// The questions the given-up workers hang on.
    given_up: [Option<u64>; MOST_GIVEN_UP],
}

impl ProbeWait {
    pub fn is_out(&self) -> bool {
        self.asked_at.is_some()
    }

    /// A question goes out at `now`. Gives its number, which its answer comes back with.
    pub fn asked(&mut self, now: TimeDelta) -> u64 {
        self.question = self.question.wrapping_add(1);
        self.asked_at = Some(now);
        self.question
    }

    /// The answer to question `question` came, or it could not be sent. False when it is not the
    /// one waited for: the late answer of a worker that was given up, which ends now.
    pub fn answered(&mut self, question: u64) -> bool {
        let waited_for = self.is_out() && question == self.question;
        if waited_for {
            self.asked_at = None;
        }
        for hung in &mut self.given_up {
            hung.take_if(|hung| *hung == question);
        }
        waited_for
    }

    /// Gives up the question that is out when its answer is overdue at `now`. True when it did:
    /// its worker is to be let go.
    pub fn give_up(&mut self, now: TimeDelta) -> bool {
        let overdue = self
            .asked_at
            .and_then(|at| now.checked_sub(&at))
            .is_some_and(|waited| waited >= ANSWER_LIMIT);
        let free = self.given_up.iter_mut().find(|hung| hung.is_none());
        let (true, Some(free)) = (overdue, free) else {
            return false;
        };
        *free = Some(self.question);
        self.asked_at = None;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(seconds: i64) -> TimeDelta {
        TimeDelta::seconds(seconds)
    }

    #[test]
    fn an_answer_in_time_ends_the_wait() {
        let mut wait = ProbeWait::default();
        let question = wait.asked(s(0));
        assert!(wait.is_out());
        assert!(!wait.give_up(s(9)));
        assert!(wait.answered(question));
        assert!(!wait.is_out());
        assert!(!wait.give_up(s(60)));
    }

    #[test]
    fn a_question_with_no_answer_is_given_up_and_its_late_answer_ignored() {
        let mut wait = ProbeWait::default();
        let lost = wait.asked(s(0));
        assert!(wait.give_up(s(10)));
        assert!(!wait.is_out());
        assert!(!wait.answered(lost));
        let next = wait.asked(s(10));
        assert!(!wait.answered(lost));
        assert!(wait.is_out());
        assert!(wait.answered(next));
    }

    #[test]
    fn three_workers_are_given_up_and_the_fourth_is_waited_for() {
        let mut wait = ProbeWait::default();
        for n in 0..3 {
            wait.asked(s(n * 10));
            assert!(wait.give_up(s(n * 10 + 10)), "{n}");
        }
        let last = wait.asked(s(30));
        assert!(!wait.give_up(s(3600)));
        assert!(wait.answered(last));
    }

    #[test]
    fn a_given_up_worker_that_answers_late_gives_its_place_back_once() {
        let mut wait = ProbeWait::default();
        let hung: Vec<u64> = (0..3)
            .map(|n| {
                let question = wait.asked(s(n * 10));
                assert!(wait.give_up(s(n * 10 + 10)));
                question
            })
            .collect();
        wait.asked(s(30));
        assert!(!wait.give_up(s(40)));
        assert!(!wait.answered(hung[1]));
        assert!(!wait.answered(hung[1]));
        assert!(wait.is_out());
        assert!(wait.give_up(s(40)));
        wait.asked(s(40));
        assert!(!wait.give_up(s(60)));
    }
}
