//! The toasts at 80% and 95% of a limit, once per reset period, from the tray icon of the
//! service the limit belongs to: Claude Code's from its icon and Copilot's credits from its own.
//!
//! On every redraw Core's rule runs on the limits shown, whether or not the pill is. A service's
//! toast is marked as shown only once it was: one that cannot be shown (its icon is not there yet,
//! the shell refuses it) is tried again at the next redraws, and given up after ten tries. The
//! state (`alerts.json`, read as 1.x wrote it) is loaded at start and kept in memory before it is
//! saved, so a save that fails never makes a toast come back every 30 seconds. The data step below
//! touches no window and writes no file; the functions after it keep it in a value of the UI
//! thread, hand its toasts to the tray icons and its saves to the files' thread, in order.
use crate::diagnostics::Diagnostics;
use crate::disk_worker;
use crate::pill_feed::{Service, Snapshot};
use crate::tray_icons;
use chrono::{DateTime, Utc};
use sobreiro_core::alerts::alert_balloon::for_alerts;
use sobreiro_core::alerts::alert_policy::{Alert, check};
use sobreiro_core::alerts::alert_state::AlertState;
use sobreiro_core::diagnostics::catalogue::{self, ErrorCode};
use sobreiro_core::display::{ClockFormat, PaceDays, Zone};
use sobreiro_core::limits::{Limit, LimitKind};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

thread_local! {
    static ALERTS: RefCell<Option<Running>> = const { RefCell::new(None) };
}

/// How many times a toast is tried before it is given up.
const MOST_TRIES: u32 = 10;

struct Running {
    step: Step,
    diagnostics: Arc<Diagnostics>,
}

/// One toast to show: from which service's icon, and its title and text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Toast {
    pub service: Service,
    pub title: String,
    pub text: String,
    /// The limits it speaks for.
    kinds: Vec<LimitKind>,
}

/// The tries of one service's toast that was not shown yet.
#[derive(Default)]
struct Tries {
    /// The limits and thresholds it is for: another toast starts at the first try.
    of: Vec<(LimitKind, i32)>,
    count: u32,
}

/// What a step looks at: the limits of both services, and what the texts are made from.
pub struct Figures<'a> {
    pub claude: &'a [Limit],
    pub copilot: &'a [Limit],
    /// Whether Claude Code's limits are shown; if not they raise no toast.
    pub show_claude: bool,
    pub now: DateTime<Utc>,
    pub zone: &'a Zone,
    pub clock: &'a ClockFormat,
    pub days: PaceDays,
}

/// The state of the alerts and the file it is kept in.
pub struct Step {
    state: AlertState,
    /// The state once every toast of the last run is shown.
    next: AlertState,
    tries: [Tries; 2],
    file: Arc<StateFile>,
}

/// The file the state is kept in.
struct StateFile {
    path: PathBuf,
    /// The last save failed, and none has worked since: told once.
    told: AtomicBool,
}

/// A state to be saved, away from the UI thread. Saves are written in the order they were made.
pub struct Save {
    state: AlertState,
    file: Arc<StateFile>,
}

impl Save {
    /// Writes the file. A failure is told through `warn`, once until a save works, with the file's
    /// name and nothing else.
    pub fn write(self, warn: &dyn Fn(&ErrorCode, &str)) {
        let failed = self.state.save(&self.file.path).is_err();
        if failed && !self.file.told.load(Ordering::Relaxed) {
            let name = self
                .file
                .path
                .file_name()
                .map_or_else(|| "alerts.json".into(), |n| n.to_string_lossy());
            warn(&catalogue::F103, &format!("{name} could not be saved"));
        }
        self.file.told.store(failed, Ordering::Relaxed);
    }
}

impl Step {
    /// Loads the state from the file; a missing or unreadable file gives an empty one.
    pub fn load(path: PathBuf) -> Step {
        Step {
            state: AlertState::load(&path),
            next: AlertState::empty(),
            tries: Default::default(),
            file: Arc::new(StateFile {
                path,
                told: AtomicBool::new(false),
            }),
        }
    }

    /// Runs Core's rule on the limits shown and returns the toasts: at most one for each service.
    /// What came of each is handed to `settle`; until then it comes back at every run.
    pub fn run(&mut self, figures: &Figures) -> Vec<Toast> {
        let mut shown: Vec<Limit> = Vec::new();
        if figures.show_claude {
            shown.extend_from_slice(figures.claude);
        }
        shown.extend_from_slice(figures.copilot);
        let (alerts, next) = check(
            &shown,
            &self.state,
            figures.now,
            figures.zone,
            figures.clock,
            figures.days,
        );
        self.next = next.unwrap_or_default();
        let toasts = toasts(alerts);
        for service in [Service::Claude, Service::Copilot] {
            if toasts.iter().all(|toast| toast.service != service) {
                self.tries[service as usize] = Tries::default();
            }
        }
        toasts
    }

    /// Takes what came of a toast of the last run. A toast that was shown, or that was tried for
    /// the last time, is marked, so it does not come again in this period. The changed state is
    /// kept first and handed to `save` after. True when the toast is given up here.
    pub fn settle(&mut self, toast: &Toast, shown: bool, save: &dyn Fn(Save)) -> bool {
        let tries = &mut self.tries[toast.service as usize];
        if !shown {
            let mut of: Vec<(LimitKind, i32)> = self
                .next
                .marks
                .iter()
                .filter(|(kind, _)| toast.kinds.contains(kind))
                .map(|(kind, mark)| (*kind, mark.threshold))
                .collect();
            if toast.kinds.contains(&LimitKind::ModelWeekly) {
                let models = self.next.models.values();
                of.extend(models.map(|mark| (LimitKind::ModelWeekly, mark.threshold)));
            }
            if tries.of != of {
                *tries = Tries { of, count: 0 };
            }
            tries.count += 1;
            if tries.count < MOST_TRIES {
                return false;
            }
        }
        *tries = Tries::default();
        self.state = self.state.with_marks_of(&self.next, &toast.kinds);
        save(Save {
            state: self.state.clone(),
            file: self.file.clone(),
        });
        !shown
    }
}

/// The alerts of Copilot's credits make one toast and every other kind's another.
fn toasts(alerts: Vec<Alert>) -> Vec<Toast> {
    let (copilot, claude): (Vec<Alert>, Vec<Alert>) = alerts
        .into_iter()
        .partition(|alert| alert.kind == LimitKind::Credits);
    [(Service::Claude, claude), (Service::Copilot, copilot)]
        .into_iter()
        .filter_map(|(service, alerts)| {
            let (title, text) = for_alerts(&alerts)?;
            Some(Toast {
                service,
                title,
                text,
                kinds: alerts.iter().map(|alert| alert.kind).collect(),
            })
        })
        .collect()
}

/// Loads the state from `path`. Called once, on the UI thread, before the first redraw.
pub fn start(path: PathBuf, diagnostics: Arc<Diagnostics>) {
    let running = Running {
        step: Step::load(path),
        diagnostics,
    };
    let _ = ALERTS.try_with(|cell| cell.replace(Some(running)));
}

/// Takes a redraw's snapshot, and shows the toasts it raises from the tray icons.
pub fn show(snapshot: Rc<Snapshot>) {
    let figures = Figures {
        claude: &snapshot.claude,
        copilot: &snapshot.copilot,
        show_claude: snapshot.show_claude,
        now: snapshot.now,
        zone: &snapshot.zone,
        clock: &snapshot.clock,
        days: snapshot.config.pace_days,
    };
    // The balloons are shown after the state is let go of.
    let toasts = with_running(|running| running.step.run(&figures)).unwrap_or_default();
    for toast in toasts {
        let outcome = tray_icons::balloon(toast.service, &toast.title, &toast.text);
        let given_up = with_running(|running| {
            let diagnostics = &running.diagnostics;
            running.step.settle(&toast, outcome.is_ok(), &|save| {
                let diagnostics = diagnostics.clone();
                disk_worker::save(move || {
                    save.write(&|entry, line| {
                        diagnostics.warn(entry, line);
                    });
                });
            })
        });
        if let (Some(true), Err(why)) = (given_up, outcome) {
            tray_icons::tell_let_go(toast.service, why);
        }
    }
}

/// Runs `step` on the alerts; none before `start`.
fn with_running<T>(step: impl FnOnce(&mut Running) -> T) -> Option<T> {
    ALERTS
        .try_with(|cell| cell.try_borrow_mut().ok()?.as_mut().map(step))
        .ok()
        .flatten()
}

#[cfg(test)]
mod tests {
    // A test fails by panicking, in the helpers below as in the tests themselves.
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;
    use chrono::TimeDelta;
    use sobreiro_core::limits::providers;
    use std::cell::RefCell;
    use std::path::Path;

    fn now() -> DateTime<Utc> {
        DateTime::parse_from_rfc3339("2026-11-16T12:00:00Z")
            .unwrap()
            .with_timezone(&Utc)
    }

    fn resets() -> DateTime<Utc> {
        now() + TimeDelta::hours(2)
    }

    fn clock() -> ClockFormat {
        ClockFormat {
            pattern: "H:mm".to_string(),
            am: "AM".to_string(),
            pm: "PM".to_string(),
        }
    }

    fn session(percent: f64, resets_at: DateTime<Utc>) -> Vec<Limit> {
        vec![Limit::new(
            providers::CLAUDE,
            LimitKind::Session,
            "Session",
            percent,
            Some(resets_at),
            now(),
            false,
        )]
    }

    fn credits(percent: f64, resets_at: DateTime<Utc>) -> Vec<Limit> {
        vec![Limit::new(
            providers::COPILOT,
            LimitKind::Credits,
            "AI credits",
            percent,
            Some(resets_at),
            now(),
            false,
        )]
    }

    /// A folder of the test's own, empty.
    fn folder(name: &str) -> PathBuf {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/tmp")
            .join(format!("alerts-{name}"));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// Saves where it stands.
    fn write(save: Save) {
        save.write(&|_, _| {});
    }

    /// A run whose toasts are all shown.
    fn run(step: &mut Step, claude: &[Limit], copilot: &[Limit], show_claude: bool) -> Vec<Toast> {
        let toasts = ask(step, claude, copilot, show_claude);
        for toast in &toasts {
            assert!(!step.settle(toast, true, &write));
        }
        toasts
    }

    /// A run whose toasts are not settled yet.
    fn ask(step: &mut Step, claude: &[Limit], copilot: &[Limit], show_claude: bool) -> Vec<Toast> {
        let zone = Zone::utc();
        let clock = clock();
        let figures = Figures {
            claude,
            copilot,
            show_claude,
            now: now(),
            zone: &zone,
            clock: &clock,
            days: PaceDays::EveryDay,
        };
        step.run(&figures)
    }

    #[test]
    fn a_toast_that_was_not_shown_comes_again_until_it_is() {
        let path = folder("retry").join("alerts.json");
        let mut step = Step::load(path.clone());
        let limits = session(82.0, resets());
        for _ in 0..3 {
            let toasts = ask(&mut step, &limits, &[], true);
            assert_eq!(toasts.len(), 1);
            assert!(!step.settle(&toasts[0], false, &write));
            assert!(!path.exists(), "marked before it was shown");
        }
        assert_eq!(run(&mut step, &limits, &[], true).len(), 1);
        assert!(ask(&mut step, &limits, &[], true).is_empty());
        assert!(ask(&mut Step::load(path), &limits, &[], true).is_empty());
    }

    #[test]
    fn a_toast_is_given_up_once_after_ten_tries() {
        let path = folder("given-up").join("alerts.json");
        let mut step = Step::load(path);
        let limits = session(82.0, resets());
        for n in 1..=10 {
            let toasts = ask(&mut step, &limits, &[], true);
            assert_eq!(toasts.len(), 1, "{n}");
            assert_eq!(step.settle(&toasts[0], false, &write), n == 10, "{n}");
        }
        assert!(ask(&mut step, &limits, &[], true).is_empty());
        // The next threshold is a toast of its own, with ten tries.
        let toasts = ask(&mut step, &session(96.0, resets()), &[], true);
        assert_eq!(toasts.len(), 1);
        assert!(!step.settle(&toasts[0], false, &write));
    }

    #[test]
    fn one_services_toast_does_not_wait_for_the_others() {
        let path = folder("apart").join("alerts.json");
        let mut step = Step::load(path);
        let (claude, copilot) = (session(82.0, resets()), credits(82.0, resets()));
        let toasts = ask(&mut step, &claude, &copilot, true);
        step.settle(&toasts[0], true, &write);
        step.settle(&toasts[1], false, &write);
        let again = ask(&mut step, &claude, &copilot, true);
        assert_eq!(again.len(), 1);
        assert_eq!(again[0].service, Service::Copilot);
    }

    #[test]
    fn claude_toasts_come_once_at_80_and_once_at_95() {
        let path = folder("claude").join("alerts.json");
        let mut step = Step::load(path);
        assert!(run(&mut step, &session(79.0, resets()), &[], true).is_empty());
        let at_80 = run(&mut step, &session(82.0, resets()), &[], true);
        assert_eq!(at_80.len(), 1);
        assert_eq!(at_80[0].service, Service::Claude);
        assert!(at_80[0].title.contains("82%"), "{}", at_80[0].title);
        assert!(run(&mut step, &session(83.0, resets()), &[], true).is_empty());
        let at_95 = run(&mut step, &session(96.0, resets()), &[], true);
        assert_eq!(at_95.len(), 1);
        assert!(at_95[0].title.contains("96%"), "{}", at_95[0].title);
        assert!(run(&mut step, &session(97.0, resets()), &[], true).is_empty());
    }

    #[test]
    fn copilot_toasts_come_from_the_copilot_icon() {
        let path = folder("copilot").join("alerts.json");
        let mut step = Step::load(path);
        assert!(run(&mut step, &[], &credits(79.0, resets()), true).is_empty());
        let at_80 = run(&mut step, &[], &credits(82.0, resets()), true);
        assert_eq!(at_80.len(), 1);
        assert_eq!(at_80[0].service, Service::Copilot);
        assert!(at_80[0].title.starts_with("Copilot "), "{}", at_80[0].title);
        let at_95 = run(&mut step, &[], &credits(96.0, resets()), true);
        assert_eq!(at_95.len(), 1);
        assert_eq!(at_95[0].service, Service::Copilot);
    }

    #[test]
    fn each_service_has_its_own_toast() {
        let path = folder("both").join("alerts.json");
        let mut step = Step::load(path);
        let toasts = run(
            &mut step,
            &session(82.0, resets()),
            &credits(82.0, resets()),
            true,
        );
        let services: Vec<Service> = toasts.iter().map(|t| t.service).collect();
        assert_eq!(services, [Service::Claude, Service::Copilot]);
    }

    #[test]
    fn a_restart_with_the_same_file_asks_for_no_toast() {
        let path = folder("restart").join("alerts.json");
        let mut step = Step::load(path.clone());
        assert_eq!(run(&mut step, &session(96.0, resets()), &[], true).len(), 1);
        let mut again = Step::load(path);
        assert!(run(&mut again, &session(96.0, resets()), &[], true).is_empty());
    }

    #[test]
    fn a_new_period_raises_the_toast_again() {
        let path = folder("reset").join("alerts.json");
        let mut step = Step::load(path);
        assert_eq!(run(&mut step, &session(96.0, resets()), &[], true).len(), 1);
        let later = resets() + TimeDelta::hours(5);
        let toasts = run(&mut step, &session(82.0, later), &[], true);
        assert_eq!(toasts.len(), 1);
        assert!(toasts[0].title.contains("82%"), "{}", toasts[0].title);
    }

    #[test]
    fn claude_is_ignored_when_it_is_not_shown() {
        let path = folder("hidden").join("alerts.json");
        let mut step = Step::load(path);
        assert!(run(&mut step, &session(96.0, resets()), &[], false).is_empty());
        let toasts = run(
            &mut step,
            &session(96.0, resets()),
            &credits(96.0, resets()),
            false,
        );
        assert_eq!(toasts.len(), 1);
        assert_eq!(toasts[0].service, Service::Copilot);
    }

    #[test]
    fn a_file_written_by_1x_is_read() {
        let path = folder("one-x").join("alerts.json");
        let file = format!(
            "{{\r\n  \"session\": {{\r\n    \"resets_at\": {},\r\n    \"threshold\": 80\r\n  }}\r\n}}",
            resets().timestamp()
        );
        std::fs::write(&path, file).unwrap();
        let mut step = Step::load(path);
        assert!(run(&mut step, &session(82.0, resets()), &[], true).is_empty());
        let toasts = run(&mut step, &session(96.0, resets()), &[], true);
        assert_eq!(toasts.len(), 1);
        assert!(toasts[0].title.contains("96%"), "{}", toasts[0].title);
    }

    #[test]
    fn a_failed_save_keeps_the_state_and_is_told_once() {
        // The save makes its folder, so the folder's place is taken by a file.
        let blocker = folder("unsaved").join("blocker");
        std::fs::write(&blocker, "x").unwrap();
        let path = blocker.join("alerts.json");
        let mut step = Step::load(path);
        let lines = RefCell::new(Vec::new());
        let say = |_entry: &ErrorCode, line: &str| lines.borrow_mut().push(line.to_string());
        let zone = Zone::utc();
        let clock = clock();
        let limits = session(82.0, resets());
        let figures = Figures {
            claude: &limits,
            copilot: &[],
            show_claude: true,
            now: now(),
            zone: &zone,
            clock: &clock,
            days: PaceDays::EveryDay,
        };
        let shown = |step: &mut Step, figures: &Figures| {
            let toasts = step.run(figures);
            for toast in &toasts {
                step.settle(toast, true, &|save| save.write(&say));
            }
            toasts.len()
        };
        assert_eq!(shown(&mut step, &figures), 1);
        assert_eq!(shown(&mut step, &figures), 0);
        let higher = session(96.0, resets());
        let figures = Figures {
            claude: &higher,
            ..figures
        };
        assert_eq!(shown(&mut step, &figures), 1);
        let lines = lines.into_inner();
        assert_eq!(lines, ["alerts.json could not be saved"]);
    }
}
