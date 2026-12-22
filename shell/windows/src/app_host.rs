//! Runs what the app needs besides the taskbar: the places, the diagnostics log, the feed and its
//! polls (each on a thread of its own, whose answer comes back through the event loop), the early
//! read of Copilot's cache, the 30 second refresh, and the broadcasts of the message window.
//!
//! A redraw first gathers what it draws from (`config.json`, `usage.json`, the theme and the rest)
//! on the files' thread (`disk_worker`), one gather at a time, and draws when it comes back; until
//! then the last picture stays. Only the first, before the event loop, gathers where it stands.
//!
//! Each redraw makes one snapshot (`pill_feed::Snapshot`) and hands it to each part in turn: for
//! now the pill (`pill_host`, which keeps the taskbar work), the tray icons (`tray_icons`), the
//! flyout (`flyout::window`, drawn only while open) and the toasts (`alerts`). The snapshot is made
//! whatever Show says, so a part that is not the pill has the figures also when the pill is off.
//! A part takes the snapshot on its own and handles its own failures, keeping what it last drew,
//! so one part's failure never stops the next, as 1.1's `Guard` does. (A panic is not caught:
//! the release build aborts on one.)
//!
//! Redraws come at the start, every 30 seconds, when a poll answers, when Copilot's cache is
//! read early, after the menu changes a setting, when the flyout opens, and when Windows says
//! a setting, a display or the time changed.
//!
//! Windows calls back with no data of ours, so the host lives in a value of the UI thread. A
//! callback that comes while the host is busy runs a turn of the event loop later.
use crate::alerts;
use crate::carried_bridge;
use crate::clock;
use crate::diagnostics::Diagnostics;
use crate::disk_worker;
use crate::pill_feed::{self, ClaudeRead, Feed, Run, Service, Snapshot, Surroundings};
use crate::pill_host;
use crate::providers::{self, Locations};
use crate::remove_flow;
use crate::theme::Theme;
use crate::tray_icons;
use crate::usage_watch;
use crate::win::local_zone::ZoneCache;
use crate::win::taskbar::{self, Broadcast, MessageWindow};
use crate::win::{locale, registry};
use slint::{Timer, TimerMode};
use sobreiro_core::config::AppConfig;
use sobreiro_core::connect::connection;
use sobreiro_core::copilot::copilot_provider::CopilotProvider;
use sobreiro_core::diagnostics::catalogue;
use sobreiro_core::display::ClockFormat;
use sobreiro_core::io::bounded_read;
use sobreiro_core::live::claude_provider::ClaudeProvider;
use sobreiro_core::polling::Provider;
use sobreiro_core::polling::gather_turns::GatherTurns;
use sobreiro_core::polling::provider_poller::Finished;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::process::ExitCode;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

/// How often the figures and the theme are read again, as 1.1 redraws.
const REFRESH: Duration = Duration::from_secs(30);

thread_local! {
    static HOST: RefCell<Option<Host>> = const { RefCell::new(None) };
}

/// Runs the app with live figures until the process ends.
pub fn run() -> Result<ExitCode, &'static str> {
    let Some(places) = Locations::find() else {
        return Err("PlacesNotFound");
    };
    let diagnostics = Arc::new(Diagnostics::new(&places.app.log_file()));
    let made = providers::make(&places, &diagnostics);
    disk_worker::start(&diagnostics);
    let claude = made.claude.clone();
    let saver = made.claude.clone();
    let copilot = made.copilot.clone();
    let feed = Feed::new(made.claude, made.copilot);
    taskbar::become_dpi_aware();
    // Made before the first pill: while `born` has a window pending it takes the next top-level
    // window this thread makes.
    let messages = MessageWindow::create(on_broadcast, tray_icons::on_event);
    if messages.is_none() {
        diagnostics.error(&catalogue::S101, "the message window could not be made");
        // Without it there are no tray icons, no menu and no session end: no way to quit.
        return Err("MessageWindowNotMade");
    }
    tray_icons::start(
        messages.as_ref().map(MessageWindow::handle),
        diagnostics.clone(),
    );
    alerts::start(places.app.alerts_file(), diagnostics.clone());
    let setup = pill_host::Setup {
        messages: messages.as_ref().map(MessageWindow::handle),
        diagnostics: diagnostics.clone(),
        config_file: places.app.config_file(),
    };
    let host = Host {
        places: Arc::new(places),
        diagnostics,
        feed,
        claude,
        copilot,
        turns: GatherTurns::default(),
        config_unreadable: false,
        zone: ZoneCache::default(),
        refresh_timer: Timer::default(),
        _messages: messages,
    };
    if HOST.try_with(|cell| cell.replace(Some(host))).is_err() {
        return Err("HostNotKept");
    }
    if !pill_host::start(setup) {
        tray_icons::stop();
        return Err("PillNotStarted");
    }
    with_host(|host| {
        // Drawn once with what is there, as 1.1 does: a gather's answer needs the event loop, which
        // is not there yet.
        let gathered = Gathered::now(&host.places, host.feed.claude().as_ref());
        host.draw(gathered);
        host.refresh_timer
            .start(TimerMode::Repeated, REFRESH, || with_host(Host::refresh));
    });
    // The polls start from the loop's first turn: a poll that answers at once hands its answer
    // back with `invoke_from_event_loop`, which fails until the toolkit has an event loop.
    Timer::single_shot(Duration::ZERO, || with_host(Host::start_polls));
    // Runs until asked to quit: the pill's window can be destroyed under it (Explorer restarts).
    let ended = slint::run_event_loop_until_quit();
    // The pill and its hooks go first, then the tray icons, then this host with the message window
    // the icons and the pill's menu belong to, here on the UI thread, before the thread's values
    // are torn down.
    pill_host::stop();
    tray_icons::stop();
    usage_watch::stop();
    let saved = disk_worker::finish_saves();
    // Remove Sobreiro may delete the data folder next (`main` decides): from here no reading is
    // saved, and whether the other saves finished is kept.
    saver.stop_saving();
    remove_flow::saves_finished(saved);
    let host = HOST
        .try_with(|cell| cell.try_borrow_mut().map(|mut host| host.take()))
        .ok()
        .and_then(Result::ok)
        .flatten();
    drop(host);
    Ok(match ended {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    })
}

/// Asks for a redraw: the files are read on their own thread, and when they were the host makes a
/// snapshot and hands it to each part.
pub fn redraw() {
    with_host(Host::redraw);
}

/// The flyout was opened: both pollers are asked, and each answer redraws the open flyout.
pub fn flyout_opened() {
    with_host(Host::flyout_opened);
}

/// The menu's Sign in or Sign out changed Claude Code's sign-in: Claude's poll runs at once.
/// `signed_out`: the sign-in file is gone.
pub fn claude_sign_in_changed(signed_out: bool) {
    with_host(move |host| {
        let runs = host.feed.claude_sign_in_changed(clock::now(), signed_out);
        host.spawn(runs);
        host.redraw();
    });
}

/// Runs `step` on the host now, or a turn of the event loop later if it is busy.
fn with_host(step: impl FnOnce(&mut Host) + 'static) {
    let busy = HOST.try_with(|cell| match cell.try_borrow_mut() {
        Ok(mut host) => {
            if let Some(host) = host.as_mut() {
                step(host);
            }
            None
        }
        Err(_) => Some(step),
    });
    if let Ok(Some(step)) = busy {
        Timer::single_shot(Duration::ZERO, move || with_host(step));
    }
}

fn on_broadcast(broadcast: Broadcast) {
    // A broadcast is sent to every top-level window, and its sender may wait on the answer. Work
    // done inside it (hiding and dropping the old pill, making a new one) can block on the
    // sender, so it runs a turn of the event loop later, once the message has been answered.
    Timer::single_shot(Duration::ZERO, move || {
        // The taskbar work first, so the pill is placed before it is drawn again.
        if matches!(
            broadcast,
            Broadcast::TaskbarCreated
                | Broadcast::DisplayChanged
                | Broadcast::Locked(_)
                | Broadcast::DisplayOff(_)
        ) {
            pill_host::on_broadcast(broadcast);
        }
        if broadcast == Broadcast::TaskbarCreated {
            tray_icons::on_taskbar_created();
        }
        if matches!(
            broadcast,
            Broadcast::SettingChanged | Broadcast::TimeChanged
        ) {
            with_host(|host| host.zone.forget());
        }
        if matches!(
            broadcast,
            Broadcast::TaskbarCreated
                | Broadcast::SettingChanged
                | Broadcast::DisplayChanged
                | Broadcast::TimeChanged
        ) {
            redraw();
        }
    });
}

/// What a redraw reads from files and from Windows' settings, away from the UI thread.
struct Gathered {
    config: AppConfig,
    /// `config.json` could not be read, so `config` is the default.
    config_unreadable: bool,
    theme: Theme,
    clock: ClockFormat,
    credentials_file_exists: bool,
    claude: ClaudeRead,
}

impl Gathered {
    /// `config.json` is only read, and a file that cannot be read draws as the default.
    fn now(places: &Locations, claude: &dyn Provider) -> Gathered {
        let (config, config_unreadable) = pill_feed::config_for_display(&places.app.config_file());
        Gathered {
            config,
            config_unreadable,
            theme: registry::theme(),
            clock: locale::clock_format(),
            credentials_file_exists: places.claude.credentials_file().is_file(),
            claude: ClaudeRead::new(claude, clock::now(), || {
                // A file over the cap, like one that is no UTF-8, counts as no settings.
                let text = bounded_read::read_file(&places.claude.settings_file())
                    .ok()
                    .and_then(|bytes| String::from_utf8(bytes).ok())
                    .unwrap_or_default();
                connection::state(&text, carried_bridge::own(&places.app).as_deref())
            }),
        }
    }
}

struct Host {
    places: Arc<Locations>,
    diagnostics: Arc<Diagnostics>,
    feed: Feed,
    /// Kept to tell the usage watch what is news.
    claude: Arc<ClaudeProvider>,
    turns: GatherTurns,
    /// Kept to read its cache ahead of the first poll.
    copilot: Arc<CopilotProvider>,
    /// `config.json` could not be read at the last redraw, so it is told once.
    config_unreadable: bool,
    zone: ZoneCache,
    refresh_timer: Timer,
    /// The hidden window the broadcasts are heard on and the pill's menu is owned by; kept for as
    /// long as the host lives.
    _messages: Option<MessageWindow>,
}

impl Host {
    /// Switches both providers on, and reads Copilot's cache file ahead of the first poll.
    fn start_polls(&mut self) {
        let claude = self.claude.clone();
        usage_watch::start(
            self.places.app.data_directory(),
            self.diagnostics.clone(),
            move || claude.is_news(),
        );
        let runs = self.feed.start(clock::now());
        self.spawn(runs);
        let copilot = self.copilot.clone();
        let read = std::thread::Builder::new()
            .name("copilot-cache".to_string())
            .spawn(move || {
                if let Some(cache) = copilot.read_cache() {
                    // As below: the loop exists, or has ended.
                    let _ = slint::invoke_from_event_loop(move || {
                        with_host(move |host| {
                            host.copilot.take_early(cache);
                            host.redraw();
                        });
                    });
                }
            });
        if read.is_err() {
            self.diagnostics.warn(
                &catalogue::S102,
                "a thread for the Copilot cache could not start",
            );
        }
    }

    /// Every 30 seconds: polls that are due start, and everything is drawn again.
    fn refresh(&mut self) {
        let runs = self.feed.tick(clock::now());
        self.spawn(runs);
        self.redraw();
    }

    /// As 1.1's `OpenFlyout`: a reading over a minute old is fetched at once, and everything is
    /// drawn again. The flyout opens on its last snapshot, and the fresh one follows.
    fn flyout_opened(&mut self) {
        let runs = self.feed.flyout_opened(clock::now());
        self.spawn(runs);
        self.redraw();
    }

    /// Each poll runs on a thread of its own, which may wait ten seconds for the network and a
    /// moment for the file its reading is kept in. Its answer is handled on this thread again.
    /// A poll whose thread cannot start is handed back as failed, so the next one is due after the
    /// wait of a failure.
    fn spawn(&mut self, runs: Vec<Run>) {
        let mut left = VecDeque::from(runs);
        while let Some(Run { service, poll }) = left.pop_front() {
            let not_started = poll.if_not_started();
            let started = std::thread::Builder::new()
                .name("poll".to_string())
                .spawn(move || {
                    let finished = poll.run().keep(clock::now());
                    // Runs from the loop's first turn (see `run`), so the toolkit has its event
                    // loop and this fails only when the loop has ended: nothing is left to draw.
                    let _ = slint::invoke_from_event_loop(move || {
                        with_host(move |host| host.on_poll_done(service, finished));
                    });
                });
            if started.is_err() {
                self.diagnostics
                    .warn(&catalogue::S102, "a thread for a poll could not start");
                left.extend(self.feed.done(service, not_started, clock::now()).runs);
            }
        }
    }

    fn on_poll_done(&mut self, service: Service, finished: Finished) {
        let handled = self.feed.done(service, finished, clock::now());
        // Copilot's provider writes its own line, with the cache word, through the trace.
        if service == Service::Claude
            && let Some(line) = handled.log
        {
            self.diagnostics.trace(line.code, &line.words);
        }
        self.spawn(handled.runs);
        self.redraw();
    }

    /// Starts a gather, or leaves it to the one under way to be followed by another.
    fn redraw(&mut self) {
        if self.turns.ask() {
            self.gather();
        }
    }

    fn gather(&self) {
        let places = self.places.clone();
        let claude = self.feed.claude();
        disk_worker::run(move || {
            let gathered = Gathered::now(&places, claude.as_ref());
            // Fails only when the event loop has ended: nothing is left to draw.
            let _ = slint::invoke_from_event_loop(move || {
                with_host(move |host| {
                    host.draw(gathered);
                    if host.turns.taken() {
                        host.gather();
                    }
                });
            });
        });
    }

    /// Makes the snapshot from what was gathered and hands it to each part.
    fn draw(&mut self, gathered: Gathered) {
        let now = clock::now();
        if gathered.config_unreadable && !self.config_unreadable {
            self.diagnostics.warn(
                &catalogue::F102,
                "config.json could not be read, so the defaults draw",
            );
        }
        self.config_unreadable = gathered.config_unreadable;
        let around = Surroundings {
            theme: gathered.theme,
            config: gathered.config,
            zone: self.zone.local(now),
            clock: gathered.clock,
            credentials_file_exists: gathered.credentials_file_exists,
            copilot_reading: self.copilot.shown(),
        };
        let snapshot = Rc::new(self.feed.snapshot(now, around, gathered.claude));
        // Each part takes the snapshot on its own and answers for its own failures.
        let parts: [fn(Rc<Snapshot>); 4] = [
            pill_host::show,
            tray_icons::show,
            crate::flyout::window::show,
            alerts::show,
        ];
        for part in parts {
            part(snapshot.clone());
        }
    }
}
