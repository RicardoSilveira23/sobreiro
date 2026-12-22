//! One copy per data folder. A launch that finds another copy running asks it to show its details
//! and ends; the first copy waits for that ask off the UI thread.
use crate::diagnostics::Diagnostics;
use crate::providers::Locations;
use crate::win::named_objects::{self, NamedEvent, NamedMutex, Taken};
use slint::Timer;
use sobreiro_core::diagnostics::catalogue;
use std::sync::Arc;
use std::time::Duration;

/// What this launch is.
pub enum Start {
    /// Another copy runs on this data folder and has been asked to show its details.
    Second,
    /// This launch runs; the guard keeps the place until it is dropped.
    First(Guard),
}

/// The first copy's place: the mutex, and the event the others ask on.
pub struct Guard {
    // Held for its drop: the mutex is released when the guard is.
    _mutex: Option<NamedMutex>,
    event: Option<NamedEvent>,
    diagnostics: Option<Arc<Diagnostics>>,
}

/// The mutex's name. 1.x's, so that a copy of it still running is found.
fn mutex_name(id: &str) -> String {
    format!("Local\\{id}.Tray")
}

/// The show event's name. 1.x's, as above.
fn event_name(id: &str) -> String {
    format!("Local\\{id}.Show")
}

/// Takes the place of the first copy, or asks the first copy to show and says so.
pub fn start() -> Start {
    let Some(places) = Locations::find() else {
        // `app_host::run` fails right after on its own.
        return Start::First(Guard {
            _mutex: None,
            event: None,
            diagnostics: None,
        });
    };
    let diagnostics = Arc::new(Diagnostics::new(&places.app.log_file()));
    crate::diagnostics::install(diagnostics.clone());
    let id = places.app.instance_id();
    // The event first, so it exists whenever a first copy does: a launch that comes while the first
    // is still starting leaves it set, and the first shows once it is ready.
    let event = NamedEvent::create(&event_name(&id));
    if event.is_none() {
        diagnostics.warn(&catalogue::S104, "show-event-failed");
    }
    match NamedMutex::take(&mutex_name(&id)) {
        Taken::Held => {
            // No folder: the first copy is removing Sobreiro, and a log line would make it anew.
            if !places.app.data_directory().is_dir() {
                crate::diagnostics::silence(&places.app.log_file());
            }
            named_objects::allow_any_foreground();
            if let Some(event) = &event
                && !event.set()
            {
                diagnostics.warn(&catalogue::S104, "show-request-failed");
            }
            drop(event);
            diagnostics.info("already-running");
            Start::Second
        }
        Taken::Failed => {
            diagnostics.warn(&catalogue::S103, "one-copy-failed");
            diagnostics.info(&start_line(&id));
            Start::First(Guard {
                _mutex: None,
                event,
                diagnostics: Some(diagnostics),
            })
        }
        Taken::First(mutex) => {
            diagnostics.info(&start_line(&id));
            Start::First(Guard {
                _mutex: Some(mutex),
                event,
                diagnostics: Some(diagnostics),
            })
        }
    }
}

/// The first entry of a run that goes on, the words of 1.1's.
fn start_line(id: &str) -> String {
    format!("start version={} instance={id}", env!("CARGO_PKG_VERSION"))
}

impl Guard {
    /// Starts waiting for the ask to show. The thread starts on the event loop's first turn: until
    /// the toolkit's backend exists (`app_host::run` makes it), `invoke_from_event_loop` has no
    /// loop to answer to. Timers need no backend, so one set now fires then.
    pub fn listen(&mut self) {
        // Both are there together: neither is made without the data folder.
        let (Some(event), Some(diagnostics)) = (self.event.take(), self.diagnostics.clone()) else {
            return;
        };
        Timer::single_shot(Duration::ZERO, move || {
            let waiting = diagnostics.clone();
            let started = std::thread::Builder::new()
                .name("show-wait".to_string())
                .spawn(move || {
                    while event.wait() {
                        let heard = waiting.clone();
                        let shown = slint::invoke_from_event_loop(move || {
                            // Info: a second copy's start, heard by this one.
                            heard.info("show-asked");
                            show_by_tray();
                        });
                        // An Err means the loop has ended: nothing is left to show.
                        if shown.is_err() {
                            return;
                        }
                    }
                    waiting.warn(&catalogue::S104, "the show wait failed");
                });
            if started.is_err() {
                diagnostics.warn(&catalogue::S102, "the show wait could not start");
            }
        });
    }
}

/// Opens the details by the tray (the bottom-right corner of the primary monitor's work area), as
/// 1.1's `ShowFlyoutByTray`.
fn show_by_tray() {
    crate::flyout::window::open_by_tray();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_start_line_is_1x() {
        assert_eq!(
            start_line("Sobreiro"),
            format!(
                "start version={} instance=Sobreiro",
                env!("CARGO_PKG_VERSION")
            )
        );
    }

    #[test]
    fn the_names_are_1x() {
        assert_eq!(mutex_name("Sobreiro"), "Local\\Sobreiro.Tray");
        assert_eq!(event_name("Sobreiro"), "Local\\Sobreiro.Show");
        assert_eq!(
            mutex_name("Sobreiro.0a1b2c3d"),
            "Local\\Sobreiro.0a1b2c3d.Tray"
        );
    }
}
