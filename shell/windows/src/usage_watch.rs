//! Redraws at once when the bridge writes `usage.json`, instead of at the next 30 s refresh, as
//! 1.1 does. The watch runs on its own thread; changes are gathered for 250 ms, then the app host
//! redraws once on the UI thread, unless the file still holds what was drawn last, as after a poll
//! of the app's own saved it. A watch that fails is opened again after 30 seconds; only the first
//! failure is told.
use crate::app_host;
use crate::diagnostics::Diagnostics;
use crate::win::dir_watch::{DirWatch, Event, StopEvent};
use sobreiro_core::diagnostics::catalogue;
use std::cell::RefCell;
use std::path::Path;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// How long the file must stay quiet before the redraw, as 1.1's debounce.
const QUIET: Duration = Duration::from_millis(250);

/// How long after a failure the watch is opened again.
const REOPEN: Duration = Duration::from_secs(30);

/// The file the bridge writes, by name: the data folder holds other files, the log among them.
const USAGE_FILE: &str = "usage.json";

/// Gathers changes into one redraw. It never reads a clock: the caller says what time it is.
struct Debounce {
    last: Option<Instant>,
}

impl Debounce {
    fn new() -> Debounce {
        Debounce { last: None }
    }

    /// A change at `now`. It restarts the quiet time.
    fn changed(&mut self, now: Instant) {
        self.last = Some(now);
    }

    /// True once, when the quiet time after the last change is over.
    fn due(&mut self, now: Instant) -> bool {
        match self.last {
            Some(last) if now.saturating_duration_since(last) >= QUIET => {
                self.last = None;
                true
            }
            _ => false,
        }
    }

    /// How long until `due` can be true; None with no change waiting.
    fn wait(&self, now: Instant) -> Option<Duration> {
        self.last
            .map(|last| (last + QUIET).saturating_duration_since(now))
    }
}

struct Running {
    stop: Arc<StopEvent>,
    thread: JoinHandle<()>,
}

thread_local! {
    static WATCH: RefCell<Option<Running>> = const { RefCell::new(None) };
}

/// Starts watching `data_directory`, which is made when it is missing. Call it from the event
/// loop's first turn: the redraws are handed back with `invoke_from_event_loop`. A watch that
/// cannot be set is logged once and tried again, and the periodic redraw carries on. `is_news` says,
/// on the watch's thread, whether the file holds something not drawn yet.
pub fn start(
    data_directory: &Path,
    diagnostics: Arc<Diagnostics>,
    is_news: impl Fn() -> bool + Send + 'static,
) {
    let unmade = std::fs::create_dir_all(data_directory).is_err();
    if unmade {
        diagnostics.warn(
            &catalogue::F104,
            "the data folder could not be made for the usage watch",
        );
    }
    let Some(stop) = StopEvent::new().map(Arc::new) else {
        diagnostics.warn(&catalogue::F105, "the usage watch could not be set up");
        return;
    };
    let directory = data_directory.to_path_buf();
    let for_thread = stop.clone();
    let log = diagnostics.clone();
    let started = std::thread::Builder::new()
        .name("usage-watch".to_string())
        .spawn(move || {
            let redraw = || !is_news() || slint::invoke_from_event_loop(app_host::redraw).is_ok();
            run(&directory, &for_thread, &log, unmade, REOPEN, redraw);
        });
    match started {
        Ok(thread) => {
            let _ = WATCH.try_with(|cell| cell.replace(Some(Running { stop, thread })));
        }
        Err(_) => {
            diagnostics.warn(
                &catalogue::S102,
                "a thread for the usage watch could not start",
            );
        }
    }
}

/// Stops the watch and waits for its thread. Nothing to do when it never started.
pub fn stop() {
    let running = WATCH
        .try_with(|cell| {
            cell.try_borrow_mut()
                .ok()
                .and_then(|mut watch| watch.take())
        })
        .ok()
        .flatten();
    if let Some(running) = running {
        // A set that fails leaves the thread waiting; joining it would hang the quit.
        if running.stop.set() {
            let _ = running.thread.join();
        }
    }
}

/// The thread: watches until the stop, opening the watch again `reopen` after each failure. A
/// failure is told unless one was `told`. `redraw` is false once the event loop has ended.
fn run(
    directory: &Path,
    stop: &StopEvent,
    diagnostics: &Diagnostics,
    mut told: bool,
    reopen: Duration,
    redraw: impl Fn() -> bool,
) {
    let mut debounce = Debounce::new();
    while let Err(words) = watch(directory, stop, &mut debounce, &redraw) {
        if !told {
            told = true;
            diagnostics.warn(&catalogue::F105, words);
        }
        if stop.wait(reopen) {
            return;
        }
        let _ = std::fs::create_dir_all(directory);
        // What was written meanwhile was not seen.
        debounce.changed(Instant::now());
    }
}

/// Waits for changes, debounces them, asks for a redraw. Ok when it is to end, or what failed.
fn watch(
    directory: &Path,
    stop: &StopEvent,
    debounce: &mut Debounce,
    redraw: &impl Fn() -> bool,
) -> Result<(), &'static str> {
    let Some(mut watch) = DirWatch::open(directory, USAGE_FILE) else {
        return Err("the data folder could not be watched");
    };
    loop {
        match watch.wait(stop, debounce.wait(Instant::now())) {
            Event::Changed => debounce.changed(Instant::now()),
            Event::Other | Event::Timeout => {}
            Event::Stopped => return Ok(()),
            Event::Failed => return Err("the usage watch failed"),
        }
        if debounce.due(Instant::now()) && !redraw() {
            // The loop has ended: nothing is left to redraw.
            return Ok(());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How many redraws the debounce asks for, given changes at these offsets and a check at
    /// each offset in `checks`, in order.
    fn redraws(changes: &[u64], checks: &[u64]) -> usize {
        let base = Instant::now();
        let at = |millis: u64| base + Duration::from_millis(millis);
        let mut debounce = Debounce::new();
        let mut events: Vec<(u64, bool)> = changes.iter().map(|&t| (t, true)).collect();
        events.extend(checks.iter().map(|&t| (t, false)));
        events.sort_by_key(|&(t, is_change)| (t, !is_change));
        let mut count = 0;
        for (time, is_change) in events {
            if is_change {
                debounce.changed(at(time));
            } else if debounce.due(at(time)) {
                count += 1;
            }
        }
        count
    }

    #[test]
    fn a_watch_that_failed_is_opened_again_and_told_once() {
        let folder = std::env::temp_dir().join(format!("sobreiro-reopen-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let log = Diagnostics::new(&folder.join("log.txt"));
        // A file where the watched folder belongs: it can be neither made nor opened.
        let data = folder.join("data");
        std::fs::write(&data, "x").unwrap();
        let stop = StopEvent::new().unwrap();
        let (sender, redraws) = std::sync::mpsc::channel();
        std::thread::scope(|scope| {
            scope.spawn(|| {
                let redraw = move || sender.send(()).is_ok();
                run(&data, &stop, &log, false, Duration::from_millis(20), redraw);
            });
            std::thread::sleep(Duration::from_millis(200));
            assert!(redraws.try_recv().is_err());
            std::fs::remove_file(&data).unwrap();
            // One redraw for what was missed, then one for a write.
            let limit = Duration::from_secs(10);
            let missed = redraws.recv_timeout(limit);
            std::fs::write(data.join(USAGE_FILE), "{}").unwrap();
            let written = redraws.recv_timeout(limit);
            assert!(stop.set());
            assert!(missed.is_ok() && written.is_ok());
        });
        let text = std::fs::read_to_string(log.path()).unwrap();
        assert_eq!(text.matches("F105").count(), 1, "{text}");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn changes_within_the_quiet_time_give_one_redraw() {
        // Each change restarts the wait, so the checks before the end of the last find nothing.
        assert_eq!(redraws(&[0, 100, 200], &[240, 449, 450, 700]), 1);
    }

    #[test]
    fn a_change_a_quiet_time_after_the_last_gives_a_second() {
        assert_eq!(redraws(&[0, 500], &[250, 750, 1000]), 2);
    }

    #[test]
    fn no_change_gives_no_redraw() {
        assert_eq!(redraws(&[], &[0, 250, 1000]), 0);
        assert_eq!(Debounce::new().wait(Instant::now()), None);
    }

    #[test]
    fn the_wait_is_what_is_left_of_the_quiet_time() {
        let base = Instant::now();
        let mut debounce = Debounce::new();
        debounce.changed(base);
        assert_eq!(
            debounce.wait(base + Duration::from_millis(100)),
            Some(Duration::from_millis(150))
        );
        assert_eq!(
            debounce.wait(base + Duration::from_millis(400)),
            Some(Duration::ZERO)
        );
    }
}
