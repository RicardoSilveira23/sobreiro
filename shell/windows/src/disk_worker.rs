//! The thread that reads and saves files for the UI thread, which must never wait on the disk.
//! There is one, for as long as the app runs, and it takes its jobs in the order they were handed
//! in: a gather asked for after a save reads what was saved, and of two saves the last one wins.
//! When the thread cannot start, a job runs where it is handed in.
use crate::diagnostics::Diagnostics;
use sobreiro_core::diagnostics::catalogue;
use std::sync::mpsc::{self, SendError, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

/// The longest the end of the app waits for saves, in all.
const LAST_WAIT: Duration = Duration::from_secs(1);

type Job = Box<dyn FnOnce() + Send>;

static WORKER: OnceLock<DiskWorker> = OnceLock::new();

/// The saves handed in and not done yet.
#[derive(Default)]
struct Saves {
    waiting: Mutex<usize>,
    done: Condvar,
}

impl Saves {
    /// The count is whole whatever happened to a thread that held it.
    fn waiting(&self) -> MutexGuard<'_, usize> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

struct DiskWorker {
    /// None when the thread could not start.
    jobs: Option<Sender<Job>>,
    saves: Arc<Saves>,
    /// What is left of the wait at the end.
    wait_left: Mutex<Duration>,
}

impl DiskWorker {
    fn new(wait: Duration) -> DiskWorker {
        let (sender, jobs) = mpsc::channel::<Job>();
        let started = std::thread::Builder::new()
            .name("disk".to_string())
            .spawn(move || {
                for job in jobs {
                    job();
                }
            });
        DiskWorker {
            jobs: started.is_ok().then_some(sender),
            saves: Arc::default(),
            wait_left: Mutex::new(wait),
        }
    }

    fn run(&self, job: Job) {
        let left = match &self.jobs {
            Some(jobs) => jobs.send(job).err().map(|SendError(job)| job),
            None => Some(job),
        };
        if let Some(job) = left {
            job();
        }
    }

    fn save(&self, job: impl FnOnce() + Send + 'static) {
        *self.saves.waiting() += 1;
        let saves = self.saves.clone();
        self.run(Box::new(move || {
            job();
            *saves.waiting() -= 1;
            saves.done.notify_all();
        }));
    }

    fn finish_saves(&self) -> bool {
        let mut left = self
            .wait_left
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let since = Instant::now();
        let waiting = self.saves.waiting();
        let (waiting, _) = self
            .saves
            .done
            .wait_timeout_while(waiting, *left, |waiting| *waiting > 0)
            .unwrap_or_else(PoisonError::into_inner);
        *left = left.saturating_sub(since.elapsed());
        *waiting == 0
    }
}

fn worker() -> &'static DiskWorker {
    WORKER.get_or_init(|| DiskWorker::new(LAST_WAIT))
}

/// Starts the thread, and tells when it cannot.
pub fn start(diagnostics: &Diagnostics) {
    if worker().jobs.is_none() {
        diagnostics.warn(
            &catalogue::S102,
            "the thread for the files could not start, so they are read where they are drawn",
        );
    }
}

/// Runs `job` after those handed in before it.
pub fn run(job: impl FnOnce() + Send + 'static) {
    worker().run(Box::new(job));
}

/// As [`run`], for a job that writes a file: [`finish_saves`] waits for it.
pub fn save(job: impl FnOnce() + Send + 'static) {
    worker().save(job);
}

/// Waits for the saves handed in, a second at most over all calls. For the end of the app only.
/// False when some are still to be done.
pub fn finish_saves() -> bool {
    WORKER.get().is_none_or(DiskWorker::finish_saves)
}

#[cfg(test)]
mod tests {
    // A test fails by panicking.
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;

    /// A job that waits until the sender it comes with is dropped or used.
    fn held() -> (Sender<()>, impl FnOnce() + Send + 'static) {
        let (go_on, wait) = mpsc::channel::<()>();
        (go_on, move || {
            let _ = wait.recv();
        })
    }

    #[test]
    fn jobs_run_in_the_order_they_were_handed_in() {
        let worker = DiskWorker::new(Duration::from_secs(10));
        let seen = Arc::new(Mutex::new(Vec::new()));
        let note = |n: u32| {
            let seen = seen.clone();
            move || seen.lock().unwrap().push(n)
        };
        for n in 0..50 {
            if n % 2 == 0 {
                worker.save(note(n));
            } else {
                worker.run(Box::new(note(n)));
            }
        }
        worker.save(|| {});
        assert!(worker.finish_saves());
        assert_eq!(*seen.lock().unwrap(), (0..50).collect::<Vec<_>>());
    }

    #[test]
    fn menu_changes_land_in_order_and_a_read_after_them_sees_them() {
        use crate::pill_menu::{ConfigChange, change_config};
        use sobreiro_core::colours::BarColourOption;
        use sobreiro_core::config::AppConfig;
        use sobreiro_core::display::PaceDays;
        let folder = std::env::temp_dir().join(format!("sobreiro-disk-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let path = folder.join("config.json");
        let worker = DiskWorker::new(Duration::from_secs(10));
        for change in [
            ConfigChange::Pace(PaceDays::Weekdays),
            ConfigChange::BarColour(BarColourOption::Accent),
            ConfigChange::Pace(PaceDays::EveryDay),
            ConfigChange::Pace(PaceDays::Weekdays),
        ] {
            let path = path.clone();
            worker.save(move || assert!(matches!(change_config(&path, change), Ok(true))));
        }
        let (sender, read) = mpsc::channel();
        worker.run(Box::new(move || {
            let _ = sender.send(AppConfig::load(&path));
        }));
        let config = read.recv().unwrap().unwrap();
        assert_eq!(config.pace_days, PaceDays::Weekdays);
        assert_eq!(config.bar_colour, BarColourOption::Accent);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_end_waits_for_a_save_but_not_past_its_limit() {
        let worker = DiskWorker::new(Duration::from_millis(100));
        let (go_on, job) = held();
        worker.save(job);
        let since = Instant::now();
        assert!(!worker.finish_saves());
        assert!(since.elapsed() >= Duration::from_millis(100));
        // The limit is for all the waits together.
        assert_eq!(*worker.wait_left.lock().unwrap(), Duration::ZERO);
        assert!(!worker.finish_saves());
        drop(go_on);
    }

    #[test]
    fn the_end_does_not_wait_for_a_job_that_saves_nothing() {
        let worker = DiskWorker::new(Duration::from_secs(60));
        let (go_on, job) = held();
        worker.run(Box::new(job));
        assert!(worker.finish_saves());
        drop(go_on);
    }

    #[test]
    fn with_no_thread_a_job_runs_where_it_is_handed_in() {
        let worker = DiskWorker {
            jobs: None,
            saves: Arc::default(),
            wait_left: Mutex::new(Duration::ZERO),
        };
        let ran_on = Arc::new(Mutex::new(None));
        let note = ran_on.clone();
        worker.save(move || *note.lock().unwrap() = Some(std::thread::current().id()));
        assert_eq!(*ran_on.lock().unwrap(), Some(std::thread::current().id()));
        assert!(worker.finish_saves());
    }
}
