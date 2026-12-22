//! The flyout's window: the card in a borderless, transparent window of its own, opened beside the
//! pill (or a tray icon) and closed on Esc, on loss of focus (another window takes the foreground)
//! and on a second click on the pill.
//!
//! The window is made once, on the first open, and then only shown and hidden through the toolkit
//! (a window hidden and shown behind the toolkit's back is never painted again; see
//! `tooltip_window`). It is born off screen, as a tool window with no owner that may be activated
//! (`born::show_focusable`): no taskbar button and not in Alt+Tab, and, unlike the pill's windows,
//! it takes the focus, which is how it learns to close: from the window's deactivation, and from the
//! pill host's foreground hook (`on_foreground_changed`), which catches the cases where the
//! deactivation did not come. It is not owned by the taskbar: activating a window the taskbar owns
//! carries the taskbar up and the pill loses its owner.
//!
//! It is placed with Core's `flyout_placement::place` at the size the card has in pixels at the
//! DPI of the monitor it opens on. A repeating timer, while it is open, compares the window's DPI
//! and pixel size with what it saw after the last placement, and places it again when they
//! changed (the scale changed, or the window landed on a monitor at another scale).
//!
//! The card draws a snapshot's `flyout()` view (`pill_feed`). Each redraw hands its snapshot in;
//! the flyout takes the newest one handed in when its turn comes, so a step that had to wait never
//! puts back an older one, and draws it only while open. Every open asks both pollers and for a
//! redraw (`app_host::flyout_opened`): it opens on the last snapshot, the fresh one follows once the
//! files were read, and the polls' answers redraw it again.
//!
//! The state lives in a value of the UI thread. A call that comes while it is busy runs a turn of
//! the event loop later.
use super::face::flyout_data;
use super::toggle::{Click, Toggle};
use crate::pill_feed::Snapshot;
use crate::ui::{FlyoutData, FlyoutWindow};
use crate::win::{born, monitor, taskbar};
use slint::{
    ComponentHandle, Model, ModelRc, PhysicalPosition, PhysicalSize, Timer, TimerMode, VecModel,
};
use sobreiro_core::colours::NightPalette;
use sobreiro_core::display::flyout_placement::place;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// Where the window is made, off every screen.
const OFF_SCREEN: i32 = -32000;
/// How often a new window is looked for, and how often the flyout waits for `born`.
const FIND_POLL: Duration = Duration::from_millis(15);
/// How many times an open waits for `born` to finish another window, at one try every `FIND_POLL`.
const BORN_TRIES: u32 = 100;
/// How many times a show waits for the window to take the target monitor's scale, at one try
/// every `FIND_POLL`, before it is placed anyway.
const SCALE_TRIES: u32 = 20;
/// How many times a refused activation is tried again, at one try every `FIND_POLL`.
const FOCUS_RETRIES: u32 = 3;
/// How long a window may be on its way before it is given up.
const GIVE_UP: Duration = Duration::from_secs(2);
/// How often an open flyout looks for a change of DPI or size.
const WATCH: Duration = Duration::from_millis(100);
/// The gap kept to the work area, in units.
const MARGIN_UNITS: f64 = 12.0;

thread_local! {
    static FLYOUT: RefCell<Option<Flyout>> = const { RefCell::new(None) };
    /// The newest snapshot handed in by a redraw and not taken by the flyout yet: apart from the
    /// flyout's value, so a redraw hands it in also while the flyout is busy.
    static INCOMING: RefCell<Option<Rc<Snapshot>>> = const { RefCell::new(None) };
}

/// The newest snapshot handed in and not taken yet.
fn take_incoming() -> Option<Rc<Snapshot>> {
    INCOMING
        .try_with(|cell| cell.try_borrow_mut().ok().and_then(|mut slot| slot.take()))
        .ok()
        .flatten()
}

/// What was seen of the window after it was placed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Seen {
    dpi: u32,
    width: u32,
    height: u32,
    /// The size the card wants in pixels at the window's DPI; it moves when the card's own height
    /// does.
    wanted: (i32, i32),
}

#[derive(Default)]
struct Flyout {
    toggle: Toggle,
    component: Option<FlyoutWindow>,
    /// The window's handle, once the toolkit has made it.
    window: Option<isize>,
    made_at: Option<Instant>,
    /// Where it opens, in physical pixels.
    point: (i32, i32),
    seen: Option<Seen>,
    watch: Timer,
    /// Hidden to take a new scale and not focused again yet: a loss of focus then is its own doing.
    rescaling: bool,
    /// The monitor's DPI it was last hidden and shown again for, so it is done once per change.
    rescaled_for: Option<u32>,
    /// The latest snapshot, kept while closed too so an open starts with the figures.
    latest: Option<Rc<Snapshot>>,
}

/// Runs `step` on the flyout now, or a turn of the event loop later if it is busy.
fn with_flyout(step: impl FnOnce(&mut Flyout) + 'static) {
    let busy = FLYOUT.try_with(|cell| match cell.try_borrow_mut() {
        Ok(mut flyout) => {
            step(flyout.get_or_insert_with(Flyout::default));
            None
        }
        Err(_) => Some(step),
    });
    if let Ok(Some(step)) = busy {
        Timer::single_shot(Duration::ZERO, move || with_flyout(step));
    }
}

/// The card's size in pixels at `dpi`, from its size in units: rounded up, so no edge is cut.
fn pixels_at(units: f32, dpi: u32) -> i32 {
    // Less a hair: a whole number of pixels held as f32 units can come out just over.
    (f64::from(units) * f64::from(dpi) / 96.0 - 0.001).ceil() as i32
}

/// The margin to the work area in pixels at `dpi`, rounded as 1.1 rounds it (halves to even).
fn margin_at(dpi: u32) -> i32 {
    (MARGIN_UNITS * f64::from(dpi) / 96.0).round_ties_even() as i32
}

/// The card's data with as many of the models' rows as `room` holds, at the height in pixels that
/// `height` gives it. The last go first: the rows and the words around them matter more, and the
/// pill's tooltip has the models too.
fn fitted(mut data: FlyoutData, room: i32, height: impl Fn(&FlyoutData) -> i32) -> FlyoutData {
    while data.models.row_count() > 0 && height(&data) > room {
        let fewer = data.models.row_count() - 1;
        let rows: Vec<_> = data.models.iter().take(fewer).collect();
        data.models = ModelRc::new(VecModel::from(rows));
    }
    data
}

impl Flyout {
    /// Gives the card its newest data, cut to what the monitor it opens on has room for.
    fn fill(&mut self) {
        let data = self.data();
        let Some(component) = &self.component else {
            return;
        };
        let (x, y) = self.point;
        let Some(screen) = monitor::at_point(x, y) else {
            component.set_data(data);
            return;
        };
        let room = screen.work_area.height() - 2 * margin_at(screen.dpi);
        let data = fitted(data, room, |data| {
            component.set_data(data.clone());
            pixels_at(component.get_card_height(), screen.dpi)
        });
        component.set_data(data);
    }

    /// The card's data from the newest snapshot; the default until the first one.
    fn data(&mut self) -> FlyoutData {
        if let Some(snapshot) = take_incoming() {
            self.latest = Some(snapshot);
        }
        match &self.latest {
            Some(snapshot) => {
                let view = snapshot.flyout();
                flyout_data(&view.model, &NightPalette::for_dark(view.dark), view.fill)
            }
            None => FlyoutData::default(),
        }
    }

    /// The flyout is to be open at the point; makes the window if it is not made. Every open asks
    /// both pollers, so a reading over a minute old is fetched at once.
    fn open(&mut self, x: i32, y: i32) {
        self.point = (x, y);
        self.rescaled_for = None;
        self.toggle.opened();
        crate::app_host::flyout_opened();
        self.start(BORN_TRIES);
    }

    /// Makes the window when it does not exist, waiting for `born` if it is busy, then shows it.
    fn start(&mut self, tries: u32) {
        if !self.toggle.is_open() {
            return;
        }
        if self.component.is_none() {
            if born::is_pending() {
                if tries == 0 {
                    self.toggle.closed();
                    return;
                }
                Timer::single_shot(FIND_POLL, move || {
                    with_flyout(move |flyout| flyout.start(tries - 1));
                });
                return;
            }
            if self.create().is_err() {
                self.toggle.closed();
                return;
            }
            self.made_at = Some(Instant::now());
        }
        self.present(SCALE_TRIES);
    }

    fn create(&mut self) -> Result<(), String> {
        let component = FlyoutWindow::new().map_err(|error| error.to_string())?;
        component.set_data(self.data());
        component.on_escape(close);
        component
            .window()
            .set_position(PhysicalPosition::new(OFF_SCREEN, OFF_SCREEN));
        born::on_deactivated(deactivated);
        born::show_focusable(component.window())?;
        self.component = Some(component);
        Ok(())
    }

    /// Shows the window once the toolkit has made it; looks again shortly until then. A window
    /// that is not shown is first moved, hidden, to its place until it has the target monitor's
    /// scale (a window shown at another scale is drawn once at the wrong size), as the tooltip is.
    fn present(&mut self, scale_tries: u32) {
        if !self.toggle.is_open() {
            return;
        }
        if self.window.is_none() {
            self.window = born::focusable_window();
            if self.window.is_some() {
                // Hidden through the toolkit, so the first open shows like every later one.
                self.hide();
            }
        }
        let Some(window) = self.window else {
            let late = self.made_at.is_none_or(|at| at.elapsed() >= GIVE_UP);
            if late {
                self.abandon();
            } else {
                Timer::single_shot(FIND_POLL, || {
                    with_flyout(|flyout| flyout.present(SCALE_TRIES))
                });
            }
            return;
        };
        if !born::is_window(window) {
            self.abandon();
            return;
        }
        let Some(target) = self.target() else {
            self.close();
            return;
        };
        self.fill();
        let Some(component) = &self.component else {
            return;
        };
        if !component.window().is_visible() {
            if scale_tries > 0 && taskbar::dpi_of(window) != target.dpi {
                taskbar::move_hidden(window, target.left, target.top);
                Timer::single_shot(FIND_POLL, move || {
                    with_flyout(move |flyout| flyout.present(scale_tries - 1));
                });
                return;
            }
            self.place(window);
            let shown = self.component.as_ref().is_some_and(|c| c.show().is_ok());
            if !shown {
                self.close();
                return;
            }
        } else {
            self.place(window);
        }
        if let Some(component) = &self.component {
            component.window().request_redraw();
        }
        self.watch
            .start(TimerMode::Repeated, WATCH, || with_flyout(Flyout::check));
        self.focus(FOCUS_RETRIES);
    }

    /// Gives the window the focus. Windows may refuse; it is tried again a few times, and then the
    /// flyout closes, so it is never left open, unfocused and deaf to Esc and to focus loss.
    fn focus(&mut self, retries: u32) {
        let Some(window) = self.window.filter(|_| self.toggle.is_open()) else {
            return;
        };
        if let Some(component) = &self.component {
            component.invoke_take_focus();
        }
        if born::activate(window) {
            self.toggle.focused();
            self.rescaling = false;
            return;
        }
        if retries == 0 {
            self.close();
            return;
        }
        Timer::single_shot(FIND_POLL, move || {
            with_flyout(move |flyout| flyout.focus(retries - 1));
        });
    }

    /// Where the window goes and at what size, for the monitor under the point.
    fn target(&self) -> Option<Target> {
        let component = self.component.as_ref()?;
        let (x, y) = self.point;
        let screen = monitor::at_point(x, y)?;
        let width = pixels_at(component.get_card_width(), screen.dpi);
        let height = pixels_at(component.get_card_height(), screen.dpi);
        let (left, top) = place(
            screen.monitor,
            screen.work_area,
            x,
            y,
            width,
            height,
            margin_at(screen.dpi),
        );
        Some(Target {
            dpi: screen.dpi,
            width,
            height,
            left,
            top,
        })
    }

    /// Sizes the window for the monitor under the point and moves it to its place.
    fn place(&mut self, window: isize) {
        let Some(target) = self.target() else {
            self.close();
            return;
        };
        let Some(component) = &self.component else {
            return;
        };
        let handle = component.window();
        handle.set_size(PhysicalSize::new(
            target.width.max(1) as u32,
            target.height.max(1) as u32,
        ));
        handle.set_position(PhysicalPosition::new(target.left, target.top));
        self.seen = Some(observe(window, component));
    }

    /// Places the window again when its DPI or pixel size is not what was seen after the last
    /// placement. When its monitor's scale changed and the window was not told (Windows tells a
    /// shown window of the shell only when it is shown again), it is hidden and shown afresh, once
    /// per change.
    fn check(&mut self) {
        let Some(window) = self.window.filter(|_| self.toggle.is_open()) else {
            self.watch.stop();
            return;
        };
        if let Some(target) = self.target()
            && target.dpi != taskbar::dpi_of(window)
            && self.rescaled_for != Some(target.dpi)
        {
            self.rescaled_for = Some(target.dpi);
            self.rescaling = true;
            self.hide();
            self.present(SCALE_TRIES);
            return;
        }
        let Some(component) = &self.component else {
            return;
        };
        let now = observe(window, component);
        if now.dpi != 0 && Some(now) != self.seen {
            self.place(window);
        }
    }

    fn hide(&mut self) {
        self.watch.stop();
        if let Some(component) = &self.component {
            let _ = component.hide();
        }
    }

    /// Closes it when it is open.
    fn close(&mut self) {
        self.rescaling = false;
        if self.toggle.closed() {
            self.hide();
        }
    }

    /// Lets the window go: it did not come in time, or is gone.
    fn abandon(&mut self) {
        if self.window.is_none() {
            born::cancel_pending_focusable();
        }
        self.hide();
        self.component = None;
        self.window = None;
        self.made_at = None;
        self.seen = None;
        self.toggle.closed();
    }
}

/// Where the window goes, and at what size, in pixels.
struct Target {
    dpi: u32,
    width: i32,
    height: i32,
    left: i32,
    top: i32,
}

fn observe(window: isize, component: &FlyoutWindow) -> Seen {
    let size = component.window().size();
    let dpi = taskbar::dpi_of(window);
    Seen {
        dpi,
        width: size.width,
        height: size.height,
        wanted: (
            pixels_at(component.get_card_width(), dpi),
            pixels_at(component.get_card_height(), dpi),
        ),
    }
}

/// Told by `born`, inside the window's procedure, that a focusable window lost the activation.
/// Hiding the window deactivates it synchronously, so the work is left to a later turn. By then
/// the flyout may have the focus again (hidden on its first open, then shown and focused in the
/// same turn): a loss that no longer holds closes nothing, nor does one while it is hidden to take
/// a new scale.
fn deactivated(window: isize) {
    Timer::single_shot(Duration::ZERO, move || {
        with_flyout(move |flyout| {
            if flyout.window == Some(window)
                && !flyout.rescaling
                && !born::is_foreground(window)
                && flyout.toggle.focus_lost(Instant::now())
            {
                flyout.hide();
            }
        });
    });
}

/// Told by the pill host that the foreground window changed. Closes the flyout as a focus loss when
/// it is open, has had the focus since it opened, is not hidden to take a new scale and is no
/// longer the foreground window. The deactivation path stays; this one covers a loss it missed.
pub fn on_foreground_changed() {
    with_flyout(|flyout| {
        let Some(window) = flyout.window else {
            return;
        };
        if !flyout.rescaling
            && !born::is_foreground(window)
            && flyout.toggle.foreground_moved(Instant::now())
        {
            flyout.hide();
        }
    });
}

/// A redraw: hands the snapshot in. The flyout takes the newest one handed in, now or a turn later
/// if it is busy, and draws it when it is open and its card exists; a step that finds nothing new
/// (an open or an earlier step took it) does nothing. A closed flyout is not drawn. The watch timer
/// places the window again if the card's height moved.
pub fn show(snapshot: Rc<Snapshot>) {
    let _ = INCOMING.try_with(|cell| {
        if let Ok(mut slot) = cell.try_borrow_mut() {
            *slot = Some(snapshot);
        }
    });
    with_flyout(|flyout| {
        let Some(snapshot) = take_incoming() else {
            return;
        };
        flyout.latest = Some(snapshot);
        if !flyout.toggle.is_open() {
            return;
        }
        flyout.fill();
        if let Some(component) = &flyout.component {
            component.window().request_redraw();
        }
    });
}

/// A left click on the pill: closes the flyout when it is open, else opens it at the pointer.
pub fn on_pill_click() {
    with_flyout(|flyout| match flyout.toggle.click() {
        Click::Close => flyout.close(),
        Click::Open => {
            if let Some((x, y)) = monitor::cursor() {
                flyout.open(x, y);
            }
        }
    });
}

/// Opens the flyout beside the point (physical pixels). Open already: placed again there and
/// given the focus again.
pub fn open_at(x: i32, y: i32) {
    with_flyout(move |flyout| flyout.open(x, y));
}

/// Opens the flyout at the bottom right corner of the primary monitor's work area, where the tray
/// is; at the pointer when the monitor cannot be read.
pub fn open_by_tray() {
    let corner = monitor::primary()
        .map(|screen| (screen.work_area.right - 1, screen.work_area.bottom - 1))
        .or_else(monitor::cursor);
    if let Some((x, y)) = corner {
        open_at(x, y);
    }
}

/// Closes the flyout when it is open.
pub fn close() {
    with_flyout(Flyout::close);
}

/// A select on a tray icon, with its anchor point in physical pixels: closes the flyout when it is
/// open, else opens it at the point, unless the click only closed it on focus loss or repeats the
/// select that opened it (see `Toggle::tray_click`). Decided and done in one step.
pub fn on_tray_click(x: i32, y: i32) {
    with_flyout(
        move |flyout| match flyout.toggle.tray_click(Instant::now()) {
            Some(Click::Close) => flyout.close(),
            Some(Click::Open) => flyout.open(x, y),
            None => {}
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::BarData;

    #[test]
    fn the_last_models_go_when_the_monitor_has_no_room() {
        let named = |label: &str| BarData {
            label: label.into(),
            ..BarData::default()
        };
        let card = FlyoutData {
            models: ModelRc::new(VecModel::from(vec![named("a"), named("b"), named("c")])),
            ..FlyoutData::default()
        };
        // 500 of card and 100 for each model.
        let height = |data: &FlyoutData| 500 + 100 * data.models.row_count() as i32;
        let left = |room: i32| -> Vec<String> {
            let data = fitted(card.clone(), room, height);
            data.models.iter().map(|row| row.label.into()).collect()
        };
        assert_eq!(left(800), ["a", "b", "c"]);
        assert_eq!(left(799), ["a", "b"]);
        assert_eq!(left(600), ["a"]);
        assert!(left(599).is_empty());
        assert!(left(100).is_empty());
    }

    #[test]
    fn the_card_is_rounded_up_to_whole_pixels() {
        assert_eq!(pixels_at(330.0, 96), 330);
        assert_eq!(pixels_at(330.0, 144), 495);
        assert_eq!(pixels_at(100.5, 96), 101);
        assert_eq!(pixels_at(100.0, 120), 125);
    }

    #[test]
    fn the_margin_rounds_halves_to_even() {
        assert_eq!(margin_at(96), 12);
        assert_eq!(margin_at(144), 18);
        assert_eq!(margin_at(120), 15);
        // 12 * 100 / 96 = 12.5, which goes to the even 12.
        assert_eq!(margin_at(100), 12);
    }
}
