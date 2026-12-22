//! Remove Sobreiro…: asks, puts Claude Code's status line back, turns Start with Windows off,
//! ends the app and deletes what Sobreiro made in the data folder (`sobreiro_core::removal`).
//! The exe is left for the user to delete.
//!
//! The first part (`run`) has a thread of its own. It takes the connect flow's one place and the
//! sign-in's, and never gives them back once it goes ahead. A status line that could not be put back, or
//! may still run the bridge here, ends it with nothing deleted.
//!
//! The deletion (`finish`) is the last thing the process does, so that nothing writes a file
//! again afterwards. By then the event loop has ended: no poll or redraw starts any more, the
//! usage watch is joined, the disk worker has done its saves, the tray icons, pill and alerts
//! are gone, and the bridge's refresh at start is joined. A sign-in cannot start, as its place
//! is taken. A poll still under way is told to
//! save nothing (`ClaudeProvider::stop_saving`), and the log is silenced, the exit line at
//! quit included.
use crate::about;
use crate::auto_start;
use crate::carried_bridge;
use crate::claude_sign_in::{self, Slot};
use crate::clock;
use crate::connect_flow::{self, Gate};
use crate::diagnostics;
use crate::pill_menu::config_writer;
use crate::providers::Locations;
use crate::win::{local_zone, message_box};
use chrono::NaiveDateTime;
use sobreiro_core::config::AppConfig;
use sobreiro_core::connect::connection::{
    self, ConnectError, ConnectionPlan, ConnectionState, SettingsSnapshot,
};
use sobreiro_core::connect::settings_json::read_status_line;
use sobreiro_core::removal::{self, AutoStart, DELETE_WAIT, Deletion, Folder, TITLE};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

const NO_FOLDERS: &str = "Windows did not name the folders Sobreiro needs, so nothing was changed.";

/// The files and places a removal works on.
struct Files {
    settings: PathBuf,
    config: PathBuf,
    /// The data folder.
    folder: PathBuf,
    /// The bridge this copy owns; None when there is none.
    own_bridge: Option<PathBuf>,
    log: PathBuf,
    run_key: String,
    exe: PathBuf,
}

/// The boxes the removal shows.
trait Boxes {
    /// A Yes/No question, No the default; true on Yes.
    fn ask(&self, title: &str, text: &str) -> bool;
    fn tell(&self, title: &str, text: &str);
    fn error(&self, text: &str);
}

/// Windows' own boxes.
struct Native;

impl Boxes for Native {
    fn ask(&self, title: &str, text: &str) -> bool {
        message_box::ask_default_no(title, text)
    }
    fn tell(&self, title: &str, text: &str) {
        message_box::tell(title, text);
    }
    fn error(&self, text: &str) {
        message_box::error(text);
    }
}

/// A removal that was agreed to and went through: what is left to do as the process ends.
pub struct Removal {
    files: Files,
    /// There when the status line was put back: the backup made, if there was a file.
    status_line: Option<Option<PathBuf>>,
    auto_start: AutoStart,
}

static PENDING: Mutex<Option<Removal>> = Mutex::new(None);
static STILL_SAVING: AtomicBool = AtomicBool::new(false);

fn pending() -> MutexGuard<'static, Option<Removal>> {
    PENDING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The removal to finish, if one was agreed to.
pub fn take_pending() -> Option<Removal> {
    pending().take()
}

/// Whether the saves handed in were all done when the app ended. If not, nothing may be
/// deleted.
pub fn saves_finished(all: bool) {
    STILL_SAVING.store(!all, Ordering::Release);
}

/// The two places a removal holds: none of the flows that edit `settings.json`, and no sign-in
/// or sign-out, may run beside it. The error is what to tell the user.
fn claim<'a>(
    flows: &'a Gate,
    sign_ins: &'a Slot,
) -> Result<(connect_flow::Guard<'a>, claude_sign_in::Running<'a>), &'static str> {
    let flow = flows.take().ok_or(removal::FLOW_OPEN)?;
    let sign_in = sign_ins.take_for_removal().ok_or(removal::SIGN_IN_OPEN)?;
    Ok((flow, sign_in))
}

/// Asks and, on Yes, does the first part on a thread of its own, then calls `quit` there. False,
/// and nothing done, when it may not start now, which the user is told, or when its thread
/// cannot start.
pub fn start(quit: impl FnOnce() + Send + 'static) -> bool {
    let (flow, sign_in) = match claim(&connect_flow::OPEN, claude_sign_in::slot()) {
        Ok(places) => places,
        Err(why) => {
            refuse(why);
            return false;
        }
    };
    std::thread::Builder::new()
        .name("remove-flow".into())
        .spawn(move || {
            if let Some(removal) = run_on_this_thread() {
                *pending() = Some(removal);
                // No Connect or sign-in from here on: one would point the status line at a
                // deleted bridge, the other make the data folder again.
                std::mem::forget((flow, sign_in));
                quit();
            }
        })
        .is_ok()
}

/// Says why the removal does not start, on a thread of its own so the event loop goes on.
fn refuse(why: &'static str) {
    let _ = std::thread::Builder::new()
        .name("remove-refused".into())
        .spawn(move || message_box::tell(TITLE, why));
}

fn run_on_this_thread() -> Option<Removal> {
    let (Some(places), Ok(exe)) = (Locations::find(), auto_start::this_exe()) else {
        Native.error(NO_FOLDERS);
        return None;
    };
    let files = Files {
        settings: places.claude.settings_file(),
        config: places.app.config_file(),
        folder: places.app.data_directory().to_path_buf(),
        own_bridge: carried_bridge::own(&places.app),
        log: places.app.log_file(),
        run_key: auto_start::RUN_KEY.to_string(),
        exe,
    };
    let now = clock::now();
    // Offset 0 when Windows will not say, as the connect flow does.
    let local_now = match local_zone::offset_at(now) {
        Some(offset) => now.with_timezone(&offset).naive_local(),
        None => now.naive_utc(),
    };
    run(files, &Native, local_now)
}

/// Why the removal stopped before anything was deleted.
enum Stop {
    /// The status line could not be read or put back.
    Status(ConnectError),
    /// It was put back, but what comes with that could not be saved.
    Disconnected(ConnectError),
    /// It runs a bridge that is not this copy's plain one.
    StillConnected,
}

impl<E: Into<ConnectError>> From<E> for Stop {
    fn from(error: E) -> Stop {
        Stop::Status(error.into())
    }
}

/// `settings.json`, which must be one whose status line can be told.
fn settings_of(files: &Files) -> Result<SettingsSnapshot, Stop> {
    let settings = connection::read_settings(&files.settings)?;
    read_status_line(&settings.text)?;
    Ok(settings)
}

/// The plan to disconnect, only when the status line runs this copy's bridge.
fn disconnection(files: &Files) -> Result<Option<ConnectionPlan>, Stop> {
    let settings = settings_of(files)?;
    let connected = files.own_bridge.as_deref().is_some_and(|own| {
        connection::state(&settings.text, Some(own)) == ConnectionState::Connected
    });
    if !connected {
        return Ok(None);
    }
    let config = AppConfig::load(&files.config)?;
    Ok(Some(connection::plan_disconnect(&settings, &config)?))
}

/// The first part. None, after a No or an error box, when the app is to go on.
fn run(files: Files, boxes: &dyn Boxes, local_now: NaiveDateTime) -> Option<Removal> {
    match attempt(&files, boxes, local_now) {
        Ok(Some((status_line, auto_start))) => Some(Removal {
            files,
            status_line,
            auto_start,
        }),
        Ok(None) => None,
        Err(Stop::Status(error)) => {
            boxes.error(&removal::not_disconnected(&error.to_string()));
            None
        }
        Err(Stop::Disconnected(error)) => {
            boxes.error(&removal::disconnected_only(&error.to_string()));
            None
        }
        Err(Stop::StillConnected) => {
            boxes.error(&removal::still_connected(&files.settings));
            None
        }
    }
}

type Outcome = (Option<Option<PathBuf>>, AutoStart);

fn attempt(
    files: &Files,
    boxes: &dyn Boxes,
    local_now: NaiveDateTime,
) -> Result<Option<Outcome>, Stop> {
    let plan = disconnection(files)?;
    if plan.is_none() && removal::names_a_bridge(&settings_of(files)?.text)? {
        return Err(Stop::StillConnected);
    }
    let after = plan.as_ref().map(|plan| plan.after.as_deref());
    let auto_start = auto_start::is_on(&files.run_key, &files.exe);
    if !boxes.ask(TITLE, &removal::question(after, auto_start, &files.folder)) {
        return Ok(None);
    }
    // Read again: it may have changed while the box was open.
    let status_line = match disconnection(files)? {
        Some(plan) => {
            let _writer = config_writer();
            match connection::apply(&plan, &files.config, local_now) {
                Ok(backup) => Some(backup),
                // `settings.json` is written first, so the error may have come after it.
                Err(error) => {
                    let written = connection::read_settings(&files.settings)
                        .is_ok_and(|now| now.text == plan.new_settings_text);
                    return Err(if written {
                        Stop::Disconnected(error)
                    } else {
                        Stop::Status(error)
                    });
                }
            }
        }
        None => None,
    };
    if removal::names_a_bridge(&settings_of(files)?.text)? {
        return Err(Stop::StillConnected);
    }
    let auto_start = if !auto_start::is_on(&files.run_key, &files.exe) {
        AutoStart::WasOff
    } else {
        match auto_start::set(&files.run_key, &files.exe, false) {
            Ok(()) => AutoStart::TurnedOff,
            Err(reason) => AutoStart::Failed(reason),
        }
    };
    Ok(Some((status_line, auto_start)))
}

/// The end of a removal, on the main thread once the app has stopped: deletes, says what was
/// done, and shows the exe in Explorer.
pub fn finish(removal: Removal) {
    let saved = !STILL_SAVING.load(Ordering::Acquire);
    delete_and_tell(&removal, saved, &Native, &|exe| {
        let _ = about::show_file(exe);
    });
}

fn delete_and_tell(removal: &Removal, saved: bool, boxes: &dyn Boxes, show: &dyn Fn(&Path)) {
    let files = &removal.files;
    diagnostics::silence(&files.log);
    let deletion = if saved {
        removal::delete_data(&files.folder, DELETE_WAIT)
    } else {
        Deletion {
            left: Vec::new(),
            folder: Folder::StillSaving,
        }
    };
    let status_line = removal.status_line.as_ref().map(Option::as_deref);
    boxes.tell(
        TITLE,
        &removal::closing(status_line, &removal.auto_start, &deletion, &files.folder),
    );
    show(&files.exe);
}

#[cfg(test)]
mod tests {
    // A test fails by panicking.
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
    use super::*;
    use crate::diagnostics::Diagnostics;
    use crate::win::run_key;
    use sobreiro_core::connect::bridge_command::{command_for, status_line_json};
    use sobreiro_core::startup::auto_start_command::VALUE_NAME;
    use std::cell::RefCell;
    use std::fs;

    const OLD: &str = "{\n  \"theme\": \"dark\",\n  \"statusLine\": {\n    \"type\": \"command\",\n    \"command\": \"echo old\"\n  }\n}\n";

    /// Boxes that answer, and record each call as (kind, text).
    struct Fake {
        answer: bool,
        calls: RefCell<Vec<(&'static str, String)>>,
    }

    impl Fake {
        fn new(answer: bool) -> Fake {
            Fake {
                answer,
                calls: RefCell::new(Vec::new()),
            }
        }
        fn kinds(&self) -> Vec<&'static str> {
            self.calls.borrow().iter().map(|call| call.0).collect()
        }
        fn text(&self, at: usize) -> String {
            self.calls.borrow()[at].1.clone()
        }
    }

    impl Boxes for Fake {
        fn ask(&self, _: &str, text: &str) -> bool {
            self.calls.borrow_mut().push(("ask", text.into()));
            self.answer
        }
        fn tell(&self, _: &str, text: &str) {
            self.calls.borrow_mut().push(("tell", text.into()));
        }
        fn error(&self, text: &str) {
            self.calls.borrow_mut().push(("error", text.into()));
        }
    }

    /// A folder and a Run key of the test's own, both removed when it ends.
    struct Sandbox {
        root: PathBuf,
        run_key: String,
    }

    impl Sandbox {
        fn new(name: &str) -> Sandbox {
            let root =
                std::env::temp_dir().join(format!("sobreiro-remove-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(root.join("claude")).unwrap();
            fs::create_dir_all(root.join("data")).unwrap();
            let run_key = format!(
                r"Software\SobreiroTest-remove-{name}-{}",
                std::process::id()
            );
            run_key::delete_key(&run_key);
            Sandbox { root, run_key }
        }

        fn files(&self) -> Files {
            let data = self.root.join("data");
            Files {
                settings: self.root.join("claude").join("settings.json"),
                config: data.join("config.json"),
                own_bridge: Some(data.join("sobreiro-bridge.exe")),
                log: data.join("log.txt"),
                folder: data,
                run_key: self.run_key.clone(),
                exe: self.root.join("app").join("Sobreiro.exe"),
            }
        }

        /// The data folder as a run leaves it, with the status line connected from [`OLD`].
        fn connected(&self) -> Files {
            let files = self.files();
            fs::write(&files.settings, OLD).unwrap();
            let settings = connection::read_settings(&files.settings).unwrap();
            let plan =
                connection::plan_connect(&settings, &AppConfig::default(), &data_bridge(&files))
                    .unwrap();
            connection::apply(&plan, &files.config, when(1)).unwrap();
            for name in [
                "sobreiro-bridge.exe",
                "usage.json",
                "alerts.json",
                "log.txt",
            ] {
                fs::write(files.folder.join(name), "x").unwrap();
            }
            files
        }

        fn claude(&self) -> Vec<String> {
            let mut names: Vec<String> = fs::read_dir(self.root.join("claude"))
                .unwrap()
                .map(|entry| entry.unwrap().file_name().into_string().unwrap())
                .collect();
            names.sort();
            names
        }
    }

    impl Drop for Sandbox {
        fn drop(&mut self) {
            run_key::delete_key(&self.run_key);
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    fn when(minute: u32) -> NaiveDateTime {
        chrono::NaiveDate::from_ymd_opt(2026, 11, 16)
            .unwrap()
            .and_hms_opt(12, minute, 0)
            .unwrap()
    }

    /// Both parts, as the app runs them. True when the removal went ahead.
    fn remove(files: Files, boxes: &dyn Boxes) -> bool {
        let Some(removal) = run(files, boxes, when(2)) else {
            return false;
        };
        let shown = RefCell::new(Vec::new());
        delete_and_tell(&removal, true, boxes, &|exe| {
            shown.borrow_mut().push(exe.to_path_buf());
        });
        assert_eq!(shown.into_inner(), std::slice::from_ref(&removal.files.exe));
        true
    }

    /// Every file under the sandbox with its bytes.
    fn everything(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let mut all = Vec::new();
        for entry in fs::read_dir(root).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                all.extend(everything(&path));
            } else {
                all.push((path.clone(), fs::read(&path).unwrap_or_default()));
            }
        }
        all.sort();
        all
    }

    fn run_value(key: &str) -> Option<String> {
        run_key::read_string(key, VALUE_NAME).unwrap()
    }

    fn running(command: &str) -> String {
        format!(
            "{{\"statusLine\":{}}}",
            status_line_json(command, None).unwrap()
        )
    }

    #[test]
    fn no_changes_nothing() {
        let sandbox = Sandbox::new("no");
        let files = sandbox.connected();
        auto_start::set(&files.run_key, &files.exe, true).unwrap();
        let before = everything(&sandbox.root);
        let (key, exe) = (files.run_key.clone(), files.exe.clone());
        let boxes = Fake::new(false);
        assert!(!remove(files, &boxes));

        assert_eq!(everything(&sandbox.root), before);
        assert!(auto_start::is_on(&key, &exe));
        assert_eq!(boxes.kinds(), ["ask"]);
        assert!(boxes.text(0).contains("statusLine after: {"));
        assert!(boxes.text(0).contains("echo old"));
        assert!(boxes.text(0).contains("Start with Windows is turned off."));
    }

    #[test]
    fn yes_puts_the_status_line_back_and_leaves_nothing_behind() {
        let sandbox = Sandbox::new("yes");
        let files = sandbox.connected();
        auto_start::set(&files.run_key, &files.exe, true).unwrap();
        let (settings, folder, key, log) = (
            files.settings.clone(),
            files.folder.clone(),
            files.run_key.clone(),
            files.log.clone(),
        );
        let connected = fs::read(&settings).unwrap();
        let boxes = Fake::new(true);
        assert!(remove(files, &boxes));

        assert_eq!(fs::read(&settings).unwrap(), OLD.as_bytes());
        assert!(!folder.exists());
        assert_eq!(run_value(&key), None);
        // The backup the removal made holds what it replaced.
        let backup = sandbox
            .claude()
            .into_iter()
            .find(|name| name.contains("120200"))
            .unwrap();
        assert_eq!(
            fs::read(sandbox.root.join("claude").join(&backup)).unwrap(),
            connected
        );
        assert_eq!(boxes.kinds(), ["ask", "tell"]);
        assert!(boxes.text(1).starts_with("Sobreiro is removed. "));
        assert!(boxes.text(1).contains(&backup));
        // A line logged afterwards, the exit's say, makes nothing again.
        assert!(!Diagnostics::new(&log).last_info("exit code=0"));
        assert!(!folder.exists());
    }

    #[test]
    fn not_connected_leaves_claude_code_alone() {
        for (name, settings) in [("plain", Some(OLD)), ("absent", None)] {
            let sandbox = Sandbox::new(name);
            let files = sandbox.files();
            if let Some(settings) = settings {
                fs::write(&files.settings, settings).unwrap();
            }
            fs::write(&files.config, "not even JSON").unwrap();
            let folder = files.folder.clone();
            let before = everything(&sandbox.root.join("claude"));
            let boxes = Fake::new(true);
            assert!(remove(files, &boxes));

            assert_eq!(everything(&sandbox.root.join("claude")), before);
            assert!(!folder.exists());
            assert!(!boxes.text(0).contains("status line"));
            assert!(!boxes.text(0).contains("Start with Windows"));
        }
    }

    #[test]
    fn another_copys_run_value_stays() {
        let sandbox = Sandbox::new("other");
        let files = sandbox.files();
        let other_exe = sandbox.root.join("other").join("Sobreiro.exe");
        auto_start::set(&files.run_key, &other_exe, true).unwrap();
        let (folder, key) = (files.folder.clone(), files.run_key.clone());
        assert!(remove(files, &Fake::new(true)));

        assert!(auto_start::is_on(&key, &other_exe));
        assert!(!folder.exists());
    }

    /// The removal stops with an error box, and nothing anywhere changes.
    fn refused(sandbox: &Sandbox, files: Files, expected: &[&str]) {
        auto_start::set(&files.run_key, &files.exe, true).unwrap();
        let (key, exe) = (files.run_key.clone(), files.exe.clone());
        let data = everything(&files.folder);
        let settings = fs::read(&files.settings).unwrap();
        let boxes = Fake::new(true);
        assert!(!remove(files, &boxes));

        assert_eq!(everything(&sandbox.root.join("data")), data);
        assert_eq!(
            fs::read(sandbox.root.join("claude").join("settings.json")).unwrap(),
            settings
        );
        assert!(auto_start::is_on(&key, &exe));
        assert_eq!(boxes.kinds(), expected);
        let last = boxes.text(expected.len() - 1);
        assert!(last.contains("nothing was deleted"));
        assert!(!last.contains("was put back"));
    }

    #[test]
    fn settings_that_cannot_be_read_delete_nothing() {
        let sandbox = Sandbox::new("unreadable");
        let files = sandbox.connected();
        fs::write(&files.settings, "{ not json").unwrap();
        refused(&sandbox, files, &["error"]);
    }

    #[test]
    fn a_read_only_settings_json_deletes_nothing() {
        let sandbox = Sandbox::new("read-only");
        let files = sandbox.connected();
        let settings = files.settings.clone();
        let set_read_only = |on: bool| {
            let mut permissions = fs::metadata(&settings).unwrap().permissions();
            #[allow(clippy::permissions_set_readonly_false)]
            permissions.set_readonly(on);
            fs::set_permissions(&settings, permissions).unwrap();
        };
        set_read_only(true);
        refused(&sandbox, files, &["ask", "error"]);
        set_read_only(false);
    }

    #[test]
    fn a_status_line_that_still_runs_our_bridge_deletes_nothing() {
        let sandbox = Sandbox::new("wrapped");
        let files = sandbox.files();
        let wrapped = format!("{} | more", command_for(&data_bridge(&files)).unwrap());
        fs::write(&files.settings, running(&wrapped)).unwrap();
        fs::write(data_bridge(&files), "x").unwrap();
        refused(&sandbox, files, &["error"]);
    }

    #[test]
    fn another_copys_bridge_still_needs_the_data_folder() {
        let sandbox = Sandbox::new("elsewhere");
        let files = sandbox.files();
        let other = sandbox.root.join("other").join("sobreiro-bridge.exe");
        fs::write(&files.settings, running(&command_for(&other).unwrap())).unwrap();
        fs::write(&files.config, "{}").unwrap();
        refused(&sandbox, files, &["error"]);
    }

    fn data_bridge(files: &Files) -> PathBuf {
        files.folder.join("sobreiro-bridge.exe")
    }

    /// Boxes whose Yes comes after `settings.json` was rewritten.
    struct ChangedMeanwhile {
        inner: Fake,
        settings: PathBuf,
        text: String,
    }

    impl Boxes for ChangedMeanwhile {
        fn ask(&self, title: &str, text: &str) -> bool {
            fs::write(&self.settings, &self.text).unwrap();
            self.inner.ask(title, text)
        }
        fn tell(&self, title: &str, text: &str) {
            self.inner.tell(title, text);
        }
        fn error(&self, text: &str) {
            self.inner.error(text);
        }
    }

    #[test]
    fn the_status_line_is_read_again_after_the_yes() {
        let sandbox = Sandbox::new("meanwhile");
        let files = sandbox.connected();
        let settings = files.settings.clone();
        let boxes = ChangedMeanwhile {
            inner: Fake::new(true),
            settings: settings.clone(),
            text: "{}\n".to_string(),
        };
        let folder = files.folder.clone();
        assert!(remove(files, &boxes));

        assert_eq!(fs::read_to_string(&settings).unwrap(), "{}\n");
        assert!(!folder.exists());
        assert!(!boxes.inner.text(1).contains("status line"));
    }

    #[test]
    fn a_config_that_cannot_be_saved_says_the_status_line_was_put_back() {
        let sandbox = Sandbox::new("config-read-only");
        let files = sandbox.connected();
        let (settings, config) = (files.settings.clone(), files.config.clone());
        let set_read_only = |on: bool| {
            let mut permissions = fs::metadata(&config).unwrap().permissions();
            #[allow(clippy::permissions_set_readonly_false)]
            permissions.set_readonly(on);
            fs::set_permissions(&config, permissions).unwrap();
        };
        set_read_only(true);
        let data = everything(&files.folder);
        let boxes = Fake::new(true);
        assert!(!remove(files, &boxes));
        set_read_only(false);

        assert_eq!(fs::read(&settings).unwrap(), OLD.as_bytes());
        assert_eq!(everything(&sandbox.root.join("data")), data);
        assert_eq!(boxes.kinds(), ["ask", "error"]);
        assert!(boxes.text(1).contains("status line was put back"));
        assert!(boxes.text(1).contains("nothing was deleted"));
    }

    #[test]
    fn a_removal_waits_for_the_other_flows_and_keeps_sign_ins_out() {
        let (flows, sign_ins) = (Gate::new(), Slot::new());
        let connect = flows.take();
        assert_eq!(claim(&flows, &sign_ins).err(), Some(removal::FLOW_OPEN));
        drop(connect);
        let signing = sign_ins.take_for_removal();
        assert_eq!(claim(&flows, &sign_ins).err(), Some(removal::SIGN_IN_OPEN));
        drop(signing);
        let held = claim(&flows, &sign_ins);
        assert!(held.is_ok());
        assert!(sign_ins.take_for_removal().is_none());
        assert!(flows.take().is_none());
        drop(held);
        assert!(claim(&flows, &sign_ins).is_ok());
    }

    /// The one test of the two statics: what `app_host` records holds for a removal that
    /// becomes pending after it, and `take_pending` gives it once.
    #[test]
    fn a_removal_pending_after_the_run_ended_still_knows_of_the_saves() {
        let sandbox = Sandbox::new("late");
        saves_finished(false);
        *pending() = run(sandbox.files(), &Fake::new(true), when(2));
        assert!(take_pending().is_some());
        assert!(take_pending().is_none());
        assert!(STILL_SAVING.load(Ordering::Acquire));
        saves_finished(true);
        assert!(!STILL_SAVING.load(Ordering::Acquire));
    }

    #[test]
    fn saves_still_to_be_done_delete_nothing() {
        let sandbox = Sandbox::new("saving");
        let files = sandbox.files();
        fs::write(&files.config, "{}").unwrap();
        let config = files.config.clone();
        let removal = run(files, &Fake::new(true), when(2)).unwrap();
        let boxes = Fake::new(true);
        delete_and_tell(&removal, false, &boxes, &|_| {});

        assert!(config.is_file());
        assert!(boxes.text(0).contains("was still saving"));
    }
}
