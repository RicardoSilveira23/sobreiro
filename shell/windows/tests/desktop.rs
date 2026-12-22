//! Desktop tests: the real exe on the real, interactive desktop, driven with real input. Every
//! test is `#[ignore]`, so `cargo test --workspace` skips them; a maintainer runs them on an idle
//! desktop with
//! `cargo test -p sobreiro --test desktop -- --ignored --test-threads=1`.
//!
//! The harness refuses to start while another `Sobreiro*.exe` runs (it never stops one) or while
//! the user is using the desktop, sends a click only after `WindowFromPoint` at the point names the
//! expected window, sends a key only while the expected window is the foreground one, and ends
//! every process it started, on a pass or a failure.
// The tests call Windows and fail by panicking.
#![allow(unsafe_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, POINT, RECT};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::System::WindowsProgramming::QueryProcessCycleTime;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetLastInputInfo, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_KEYUP,
    LASTINPUTINFO, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_RIGHTDOWN,
    MOUSEEVENTF_RIGHTUP, MOUSEINPUT, SendInput, VIRTUAL_KEY, VK_ESCAPE, VK_LWIN, VK_RETURN, VK_UP,
};
use windows::Win32::UI::Shell::{NOTIFYICONIDENTIFIER, Shell_NotifyIconGetRect};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, FindWindowW, GA_ROOT, GW_OWNER, GetAncestor, GetClassNameW,
    GetForegroundWindow, GetWindow, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId,
    IsChild, IsWindowVisible, SetCursorPos, WindowFromPoint,
};
use windows::core::{BOOL, PCWSTR, w};

const EXE: &str = env!("CARGO_BIN_EXE_Sobreiro");

/// How long the desktop must have had no input, and how long the run waits for that.
const IDLE_FOR: Duration = Duration::from_secs(10);
const IDLE_LIMIT: Duration = Duration::from_secs(60);
/// The ids the exe adds its tray icons with (`win/notify_icon.rs`): Claude Code's and Copilot's.
const TRAY_IDS: [u32; 2] = [1, 2];
/// The class of the window the exe's tray icons hang on, which is also the menu's owner.
const MESSAGE_CLASS: &str = "SobreiroPillMessages";
/// The class Windows gives a popup menu.
const MENU_CLASS: &str = "#32768";
/// The title the pill's and the flyout's windows both have (`pill.slint`, `flyout-window.slint`).
/// The tooltip's is "Sobreiro tooltip", so an exact match leaves it out.
const FACE_TITLE: &str = "Sobreiro";
/// The title of the window of its own that a test starts in another process.
const OTHER_TITLE: &str = "Desktop test window";
/// The processor cycles, in millions, a debug build's hidden pill may take in ten seconds.
const HIDDEN_LIMIT: u64 = 150;

// ---- Looking at processes and windows ------------------------------------------------------

/// Every process whose exe name starts with `Sobreiro`, any case: its name and pid.
fn sobreiro_processes() -> Vec<(String, u32)> {
    let mut found = Vec::new();
    // SAFETY: a snapshot of the process list is read entry by entry, and its handle is closed.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).unwrap();
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut more = Process32FirstW(snapshot, &mut entry).is_ok();
        while more {
            let length = entry
                .szExeFile
                .iter()
                .position(|unit| *unit == 0)
                .unwrap_or(entry.szExeFile.len());
            let name = String::from_utf16_lossy(&entry.szExeFile[..length]);
            if name.to_lowercase().starts_with("sobreiro") {
                found.push((name, entry.th32ProcessID));
            }
            more = Process32NextW(snapshot, &mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
    }
    found
}

fn process_exists(pid: u32) -> bool {
    // SAFETY: lists every process, as above; only pids are compared. Any exe name will do here,
    // so the list is read in full.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).unwrap();
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut more = Process32FirstW(snapshot, &mut entry).is_ok();
        let mut found = false;
        while more && !found {
            found = entry.th32ProcessID == pid;
            more = Process32NextW(snapshot, &mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
        found
    }
}

unsafe extern "system" fn collect(window: HWND, list: LPARAM) -> BOOL {
    // SAFETY: `list` is the address of the `Vec` that `all_windows` holds for the whole call.
    let windows = unsafe { &mut *(list.0 as *mut Vec<HWND>) };
    windows.push(window);
    true.into()
}

/// Every top-level window, visible or not. `EnumWindows` lists only desktop apps' windows: while
/// the Start menu is open the shell moves the taskbar, and the windows it owns (the pill), into a
/// band it leaves out. Walking the desktop's children with `FindWindowExW` still finds them, so
/// that walk adds what `EnumWindows` missed.
fn all_windows() -> Vec<HWND> {
    let mut windows: Vec<HWND> = Vec::new();
    // SAFETY: the callback only pushes onto the vector, which outlives the call.
    unsafe {
        let _ = EnumWindows(
            Some(collect),
            LPARAM(&mut windows as *mut Vec<HWND> as isize),
        );
    }
    let mut previous: Option<HWND> = None;
    // A window closed mid-walk ends it early; what `EnumWindows` listed stays.
    // SAFETY: asks Windows for the desktop's next top-level window; any handle is allowed.
    while let Ok(next) = unsafe { FindWindowExW(None, previous, PCWSTR::null(), PCWSTR::null()) } {
        if next.0.is_null() {
            break;
        }
        if !windows.contains(&next) {
            windows.push(next);
        }
        previous = Some(next);
    }
    windows
}

fn pid_of(window: HWND) -> u32 {
    let mut pid = 0u32;
    // SAFETY: reads which process a window belongs to; a window that is gone gives 0.
    unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
    pid
}

/// The top-level windows of the process with this pid.
fn windows_of(pid: u32) -> Vec<HWND> {
    all_windows()
        .into_iter()
        .filter(|window| pid_of(*window) == pid)
        .collect()
}

fn class_of(window: HWND) -> String {
    let mut name = [0u16; 128];
    // SAFETY: fills a buffer of ours with the window's class name.
    let length = unsafe { GetClassNameW(window, &mut name) };
    String::from_utf16_lossy(&name[..usize::try_from(length).unwrap_or(0)])
}

/// A window of the process with this pid that has this class, shown or not.
fn window_of_class(pid: u32, class: &str) -> Option<HWND> {
    windows_of(pid)
        .into_iter()
        .find(|window| class_of(*window) == class)
}

/// The tray icons of the process with this pid: the window each hangs on, its id and where the
/// shell has it. Read from outside with `Shell_NotifyIconGetRect`, by the window and ids the exe
/// adds them with.
fn tray_icons_of(pid: u32) -> Vec<(HWND, u32, RECT)> {
    let mut icons = Vec::new();
    for window in windows_of(pid) {
        for id in TRAY_IDS {
            if let Some(rect) = tray_icon_rect(window, id) {
                icons.push((window, id, rect));
            }
        }
    }
    icons
}

fn tray_icon_rect(window: HWND, id: u32) -> Option<RECT> {
    let identifier = NOTIFYICONIDENTIFIER {
        cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32,
        hWnd: window,
        uID: id,
        ..Default::default()
    };
    // SAFETY: `identifier` is alive for the call; a window or icon that does not exist is an error.
    unsafe { Shell_NotifyIconGetRect(&identifier) }.ok()
}

fn centre(rect: RECT) -> POINT {
    POINT {
        x: (rect.left + rect.right) / 2,
        y: (rect.top + rect.bottom) / 2,
    }
}

fn contains(outer: RECT, point: POINT) -> bool {
    point.x >= outer.left && point.x < outer.right && point.y >= outer.top && point.y < outer.bottom
}

/// The window that must be under a tray icon's rectangle, which the shell reports: the taskbar
/// when the icon is in its notification area, the overflow window when it is in the overflow.
fn tray_host(rect: RECT) -> HWND {
    // SAFETY: looks windows up by constant class names and reads one's rectangle.
    unsafe {
        let taskbar = FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()).unwrap_or_default();
        let mut area = RECT::default();
        if !taskbar.0.is_null()
            && GetWindowRect(taskbar, &mut area).is_ok()
            && contains(area, centre(rect))
        {
            return taskbar;
        }
        FindWindowW(w!("NotifyIconOverflowWindow"), PCWSTR::null()).unwrap_or_default()
    }
}

/// Whether `window` is `expected`, or a child or an owned window of it, or of its root.
fn belongs_to(window: HWND, expected: HWND) -> bool {
    if window.0.is_null() || expected.0.is_null() {
        return false;
    }
    // SAFETY: asks Windows about window handles only.
    unsafe {
        let root = GetAncestor(window, GA_ROOT);
        window == expected
            || root == expected
            || IsChild(expected, window).as_bool()
            || GetWindow(window, GW_OWNER).ok() == Some(expected)
            || GetWindow(root, GW_OWNER).ok() == Some(expected)
    }
}

// ---- Real input, checked first -------------------------------------------------------------

/// Which mouse button a click uses.
#[derive(Clone, Copy)]
enum Button {
    Left,
    Right,
}

/// A click at the centre of `rect`, which must come from the system (`GetWindowRect`,
/// `Shell_NotifyIconGetRect`). The click is sent only when the window at that point is `expected`
/// or belongs to it; otherwise nothing is sent and this panics.
fn click(expected: HWND, rect: RECT) {
    press(expected, rect, Button::Left);
}

/// `click`, with the right button.
fn right_click(expected: HWND, rect: RECT) {
    press(expected, rect, Button::Right);
}

fn press(expected: HWND, rect: RECT, button: Button) {
    let point = centre(rect);
    // SAFETY: asks which window is at a point.
    let under = unsafe { WindowFromPoint(point) };
    assert!(
        belongs_to(under, expected),
        "no click sent: at {},{} is a {} window ({under:?}), not {expected:?} or its own",
        point.x,
        point.y,
        class_of(under)
    );
    // SAFETY: moves the pointer, then looks again: the window under it must be the same, and only
    // then the button goes down and up where the pointer stands.
    unsafe {
        SetCursorPos(point.x, point.y).unwrap();
        let again = WindowFromPoint(point);
        assert!(
            belongs_to(again, expected),
            "no click sent: the window at the point changed to {again:?}"
        );
        let (down, up) = match button {
            Button::Left => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP),
            Button::Right => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP),
        };
        let event = |flags| INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dwFlags: flags,
                    ..Default::default()
                },
            },
        };
        let sent = SendInput(&[event(down), event(up)], size_of::<INPUT>() as i32);
        assert_eq!(sent, 2, "Windows took {sent} of the 2 mouse events");
    }
}

/// A key press, sent only while `expected_foreground` is the foreground window; otherwise nothing
/// is sent and this panics.
fn key(expected_foreground: HWND, vk: VIRTUAL_KEY) {
    // SAFETY: reads the foreground window, and sends one key down and up.
    unsafe {
        let foreground = GetForegroundWindow();
        assert_eq!(
            foreground, expected_foreground,
            "no key sent: the foreground window is {foreground:?}, not {expected_foreground:?}"
        );
        let event = |flags| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    dwFlags: flags,
                    ..Default::default()
                },
            },
        };
        let sent = SendInput(
            &[event(Default::default()), event(KEYEVENTF_KEYUP)],
            size_of::<INPUT>() as i32,
        );
        assert_eq!(sent, 2, "Windows took {sent} of the 2 key events");
    }
}

// ---- Preflight and set-up ------------------------------------------------------------------

/// Fails if another `Sobreiro*.exe` runs; it is never stopped.
fn no_other_sobreiro() {
    let running = sobreiro_processes();
    assert!(
        running.is_empty(),
        "another Sobreiro is running, so the desktop tests do not start: {}",
        running
            .iter()
            .map(|(name, pid)| format!("{name} (pid {pid})"))
            .collect::<Vec<_>>()
            .join(", ")
    );
}

/// How long the desktop has had no user input.
fn idle_time() -> Duration {
    let mut info = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: fills a structure of ours; the tick count is the 32-bit one the call's time is in.
    let now = unsafe {
        GetLastInputInfo(&mut info).unwrap();
        GetTickCount()
    };
    Duration::from_millis(u64::from(now.wrapping_sub(info.dwTime)))
}

/// Waits until the desktop has had no input for `IDLE_FOR`; fails after `IDLE_LIMIT`.
fn wait_for_idle_desktop() {
    let end = Instant::now() + IDLE_LIMIT;
    while idle_time() < IDLE_FOR {
        assert!(
            Instant::now() < end,
            "the desktop had input within the last {IDLE_FOR:?} for {IDLE_LIMIT:?}: leave it alone and run again"
        );
        std::thread::sleep(Duration::from_millis(250));
    }
}

/// A window's title.
fn title_of(window: HWND) -> String {
    let mut text = [0u16; 128];
    // SAFETY: fills a buffer of ours with the window's title.
    let length = unsafe { GetWindowTextW(window, &mut text) };
    String::from_utf16_lossy(&text[..usize::try_from(length).unwrap_or(0)])
}

fn rect_of(window: HWND) -> RECT {
    let mut rect = RECT::default();
    // SAFETY: fills a rectangle of ours; a window that is gone leaves it empty.
    let _ = unsafe { GetWindowRect(window, &mut rect) };
    rect
}

fn visible(window: HWND) -> bool {
    // SAFETY: asks Windows about a window handle; a window that is gone is not visible.
    unsafe { IsWindowVisible(window) }.as_bool()
}

fn foreground() -> HWND {
    // SAFETY: reads the foreground window.
    unsafe { GetForegroundWindow() }
}

fn taskbar_rect() -> RECT {
    // SAFETY: looks the taskbar up by its class.
    let taskbar = unsafe { FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) }.unwrap();
    rect_of(taskbar)
}

fn rect_inside(inner: RECT, outer: RECT) -> bool {
    inner.left >= outer.left
        && inner.top >= outer.top
        && inner.right <= outer.right
        && inner.bottom <= outer.bottom
        && inner.right > inner.left
        && inner.bottom > inner.top
}

/// The visible windows of the process that carry the pill's and the flyout's title.
fn face_windows(pid: u32) -> Vec<HWND> {
    windows_of(pid)
        .into_iter()
        .filter(|window| visible(*window) && title_of(*window) == FACE_TITLE)
        .collect()
}

/// The pill: the visible titled window whose rectangle lies inside the taskbar's.
fn pill_of(pid: u32) -> Option<HWND> {
    let taskbar = taskbar_rect();
    face_windows(pid)
        .into_iter()
        .find(|window| rect_inside(rect_of(*window), taskbar))
}

/// The flyout: the visible titled window that is not on the taskbar. Its window is only hidden
/// when it closes, so a closed flyout is not found. A window still parked off screen (where it is
/// made, at -32000) is not open yet: a person sees nothing until it is moved into place.
fn flyout_of(pid: u32) -> Option<HWND> {
    let taskbar = taskbar_rect();
    face_windows(pid).into_iter().find(|window| {
        let rect = rect_of(*window);
        !rect_inside(rect, taskbar) && rect.left > -30000 && rect.top > -30000
    })
}

/// What the process's windows are, for a message when one is not found.
fn describe_windows(pid: u32) -> String {
    windows_of(pid)
        .into_iter()
        .map(|window| {
            let r = rect_of(window);
            format!(
                "[{} {:?} visible={} {},{} {}x{}]",
                class_of(window),
                title_of(window),
                visible(window),
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top
            )
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// A `usage.json` as the bridge writes it, with a reading and reset times ahead, so the pill has
/// something to show.
fn seed_usage(data: &Path) {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let json = format!(
        "{{\"observed_at\":{now},\"rate_limits\":{{\"five_hour\":{{\"used_percentage\":23.5,\"resets_at\":{}}},\"seven_day\":{{\"used_percentage\":41,\"resets_at\":{}}}}}}}",
        now + 3 * 3600,
        now + 3 * 86400
    );
    std::fs::write(data.join("usage.json"), json).unwrap();
}

/// Removes a folder of an earlier run, if it can be, and makes it new.
fn fresh_folder(path: &Path) -> PathBuf {
    let _ = std::fs::remove_dir_all(path);
    std::fs::create_dir_all(path).unwrap();
    path.to_path_buf()
}

/// What a run holds: the processes it started, ended when it is dropped, on a pass or a panic.
struct Run {
    exe: PathBuf,
    data: PathBuf,
    claude: PathBuf,
    children: Vec<Child>,
}

impl Run {
    /// The preflight, then the exe copied to its one fixed path (the tray promotes icons by exe
    /// path) and fresh data and Claude config folders, as full paths.
    fn new() -> Run {
        // Aware of the display's scale, so the rectangles Windows reports and the points the
        // input goes to are in the same physical pixels. A refusal is ignored.
        // SAFETY: sets this process's awareness, before any window is looked at.
        let _ =
            unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        no_other_sobreiro();
        wait_for_idle_desktop();
        // Idle takes seconds: another one may have started meanwhile.
        no_other_sobreiro();
        // One path for every checkout and build: the tray keeps an icon's place by the exe's
        // path, so the copy's icons stay where a person once put them.
        let base = std::env::temp_dir().join("sobreiro-desktop-test");
        let folder = base.join("app");
        std::fs::create_dir_all(&folder).unwrap();
        let exe = folder.join("Sobreiro.exe");
        std::fs::copy(EXE, &exe).unwrap();
        Run {
            exe,
            data: fresh_folder(&base.join("data")),
            claude: fresh_folder(&base.join("claude")),
            children: Vec::new(),
        }
    }

    /// Starts the exe with the run's folders; its pid is the child's.
    fn start(&mut self) -> u32 {
        let child = Command::new(&self.exe)
            .current_dir(self.exe.parent().unwrap())
            .env("SOBREIRO_DATA_DIR", &self.data)
            .env("CLAUDE_CONFIG_DIR", &self.claude)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let pid = child.id();
        self.children.push(child);
        pid
    }

    /// Starts a window of its own in another process (PowerShell with a small WinForms form with a
    /// known title, at the top left of the screen, on top); its pid is the child's. It is ended
    /// with the run's other children.
    fn start_other_window(&mut self) -> u32 {
        self.start_window(
            "$f.StartPosition = 'Manual'; \
             $f.Location = New-Object System.Drawing.Point(40, 40); \
             $f.Size = New-Object System.Drawing.Size(320, 200); $f.TopMost = $true",
        )
    }

    /// Starts such a window with the shape that `shape` gives the form `$f`.
    fn start_window(&mut self, shape: &str) -> u32 {
        const NO_WINDOW: u32 = 0x0800_0000;
        let script = format!(
            "Add-Type -AssemblyName System.Windows.Forms; \
             $f = New-Object System.Windows.Forms.Form; $f.Text = '{OTHER_TITLE}'; \
             {shape}; \
             [System.Windows.Forms.Application]::Run($f)"
        );
        let child = Command::new("powershell")
            .args(["-NoProfile", "-Command", &script])
            .creation_flags(NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let pid = child.id();
        self.children.push(child);
        pid
    }

    /// Ends the child with this pid.
    fn end(&mut self, pid: u32) {
        let child = self.children.iter_mut().find(|child| child.id() == pid);
        child.unwrap().kill().unwrap();
    }

    /// Whether the child with this pid has ended.
    fn ended(&mut self, pid: u32) -> bool {
        self.children
            .iter_mut()
            .find(|child| child.id() == pid)
            .is_none_or(|child| child.try_wait().ok().flatten().is_some())
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        for child in &mut self.children {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// Polls `look` every 50 ms until it gives a value, or `limit` passes.
fn wait_for<T>(limit: Duration, mut look: impl FnMut() -> Option<T>) -> Option<T> {
    let end = Instant::now() + limit;
    loop {
        if let Some(value) = look() {
            return Some(value);
        }
        if Instant::now() >= end {
            return None;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

// ---- The tests -----------------------------------------------------------------------------

/// R15: a quit from the tray menu leaves nothing behind. The tray icon is found by its rectangle,
/// right-clicked to open the menu, and Quit is chosen with the keyboard: the menu is Windows' own,
/// built without access keys, and Up from no selection lands on its last item, which is Quit. The
/// keys go only while the menu's owner (a window of the exe) is the foreground window.
#[test]
#[ignore = "drives the real desktop; run with --ignored --test-threads=1 on an idle desktop"]
fn quit_from_the_tray_menu_leaves_nothing_behind() {
    let mut run = Run::new();
    let pid = run.start();

    let (window, id, rect) = wait_for(Duration::from_secs(10), || {
        tray_icons_of(pid).into_iter().next()
    })
    .expect("no tray icon of the exe within 10 s");
    let all_icons: Vec<(HWND, u32)> = TRAY_IDS.iter().map(|id| (window, *id)).collect();
    assert!(
        window_of_class(pid, MESSAGE_CLASS).is_some(),
        "no message window"
    );

    right_click(tray_host(rect), rect);
    let menu = wait_for(Duration::from_secs(5), || {
        windows_of(pid)
            .into_iter()
            .find(|w| class_of(*w) == MENU_CLASS && unsafe { IsWindowVisible(*w) }.as_bool())
    });
    assert!(
        menu.is_some(),
        "the tray menu (icon {id}) did not open within 5 s"
    );

    // The menu's owner is made the foreground window before the menu opens.
    let owner = wait_for(Duration::from_secs(3), || {
        // SAFETY: reads the foreground window.
        let foreground = unsafe { GetForegroundWindow() };
        (pid_of(foreground) == pid).then_some(foreground)
    })
    .expect("no window of the exe took the foreground for the menu");
    // Up from no selection selects the last item: Quit.
    key(owner, VK_UP);
    std::thread::sleep(Duration::from_millis(150));
    key(owner, VK_RETURN);

    let gone = wait_for(Duration::from_secs(5), || {
        (run.ended(pid) && !process_exists(pid) && windows_of(pid).is_empty()).then_some(())
    });
    let left_windows = windows_of(pid);
    let left_icons: Vec<u32> = all_icons
        .iter()
        .filter(|(window, id)| tray_icon_rect(*window, *id).is_some())
        .map(|(_, id)| *id)
        .collect();
    assert!(!process_exists(pid), "the process {pid} is still there");
    assert!(
        left_windows.is_empty(),
        "windows of the exe remain: {:?}",
        left_windows
            .iter()
            .map(|w| class_of(*w))
            .collect::<Vec<_>>()
    );
    assert!(
        left_icons.is_empty(),
        "tray icons remain, ids {left_icons:?}"
    );
    assert!(gone.is_some(), "the exe had not ended within 5 s");
}

// ---- The pill and the flyout ---------------------------------------------------------------

/// A run with a reading to show, started, with the pill on the taskbar: the run, the exe's pid and
/// the pill's window. The pill takes a moment after the start (it waits for the pointer to rest,
/// and for the taskbar to answer), so it is waited for 15 s.
fn start_with_pill() -> (Run, u32, HWND) {
    let mut run = Run::new();
    seed_usage(&run.data);
    let pid = run.start();
    let pill = wait_for(Duration::from_secs(15), || pill_of(pid)).unwrap_or_else(|| {
        panic!(
            "no pill on the taskbar within 15 s; the exe's windows: {}",
            describe_windows(pid)
        )
    });
    (run, pid, pill)
}

/// A left click on the pill, which is clicked at the centre of its own rectangle.
fn click_pill(pill: HWND) {
    click(pill, rect_of(pill));
}

/// Opens the flyout with a click on the pill; it must show within 2 s. Returns its window.
fn open_flyout(pid: u32, pill: HWND) -> HWND {
    click_pill(pill);
    wait_for(Duration::from_secs(2), || flyout_of(pid)).unwrap_or_else(|| {
        panic!(
            "the flyout did not open within 2 s of a click on the pill; the exe's windows: {}",
            describe_windows(pid)
        )
    })
}

/// Starts the window of another process and waits for it.
fn open_other_window(run: &mut Run) -> HWND {
    let other = run.start_other_window();
    other_window(other)
}

/// The window of the other process with this pid, once it shows.
fn other_window(other: u32) -> HWND {
    wait_for(Duration::from_secs(20), || {
        windows_of(other)
            .into_iter()
            .find(|window| visible(*window) && title_of(*window) == OTHER_TITLE)
    })
    .expect("the test's other window did not show within 20 s")
}

/// Clicks the other window, which is on top at the top left, and waits for it to be the foreground
/// window.
fn take_foreground(other: HWND) {
    click(other, rect_of(other));
    assert!(
        wait_for(Duration::from_secs(3), || (foreground() == other)
            .then_some(()))
        .is_some(),
        "the test's other window did not take the foreground when clicked"
    );
}

/// Waits until `window` is the foreground window; fails after 3 s.
fn wait_foreground(window: HWND, what: &str) {
    assert!(
        wait_for(Duration::from_secs(3), || (foreground() == window)
            .then_some(()))
        .is_some(),
        "{what} did not become the foreground window within 3 s"
    );
}

/// R10's check: 2 s after `after`, the pill is visible and its rectangle lies inside the taskbar's.
fn assert_pill_on_taskbar_after(pid: u32, after: &str) {
    std::thread::sleep(Duration::from_secs(2));
    if let Err(windows) = pill_on_taskbar(pid) {
        panic!("the pill is not visible inside the taskbar 2 s after {after}; {windows}");
    }
}

/// Whether the pill is visible with its rectangle inside the taskbar's; when not, the taskbar and
/// the exe's windows, for the message.
fn pill_on_taskbar(pid: u32) -> Result<(), String> {
    let taskbar = taskbar_rect();
    if face_windows(pid)
        .iter()
        .any(|w| rect_inside(rect_of(*w), taskbar))
    {
        return Ok(());
    }
    Err(format!(
        "taskbar {},{} {},{}; windows: {}",
        taskbar.left,
        taskbar.top,
        taskbar.right,
        taskbar.bottom,
        describe_windows(pid)
    ))
}

/// Opens the Start menu with the Windows key while `own` is the foreground window, checks the pill
/// 2 s later, closes it with Esc (sent while the Start menu is the foreground window) and checks the
/// pill 2 s after that.
fn start_menu_open_and_close(own: HWND, pid: u32) {
    key(own, VK_LWIN);
    let start = wait_for(Duration::from_secs(3), || {
        let now = foreground();
        (!now.0.is_null() && now != own).then_some(now)
    })
    .expect("the Start menu did not take the foreground within 3 s of the Windows key");
    // What the pill is 2 s after the menu opened is only noted here: the check comes after the menu
    // is closed, so a failing check never leaves it open.
    std::thread::sleep(Duration::from_secs(2));
    let while_open = pill_on_taskbar(pid);
    // Esc goes to whichever window the Start menu has made the foreground one; `key` checks it
    // still is, at the moment of sending.
    key(start, VK_ESCAPE);
    if let Err(windows) = while_open {
        panic!(
            "the pill is not visible inside the taskbar 2 s after the Start menu opened; {windows}"
        );
    }
    assert_pill_on_taskbar_after(pid, "the Start menu closed");
}

/// R7: a click on the pill opens the flyout within 2 s.
#[test]
#[ignore = "drives the real desktop; run with --ignored --test-threads=1 on an idle desktop"]
fn a_click_on_the_pill_opens_the_flyout() {
    let (_run, pid, pill) = start_with_pill();
    assert!(
        flyout_of(pid).is_none(),
        "the flyout is open before any click"
    );
    let flyout = open_flyout(pid, pill);
    assert!(visible(flyout));
}

/// R8: the open flyout closes within 1 s after a window of another process is clicked.
#[test]
#[ignore = "drives the real desktop; run with --ignored --test-threads=1 on an idle desktop"]
fn the_flyout_closes_when_another_window_is_clicked() {
    let (mut run, pid, pill) = start_with_pill();
    let other = open_other_window(&mut run);
    let flyout = open_flyout(pid, pill);
    click(other, rect_of(other));
    let closed = wait_for(Duration::from_secs(1), || (!visible(flyout)).then_some(()));
    assert!(
        closed.is_some(),
        "the flyout was still open 1 s after another window was clicked"
    );
}

/// R9: Esc closes the open flyout within 1 s.
#[test]
#[ignore = "drives the real desktop; run with --ignored --test-threads=1 on an idle desktop"]
fn esc_closes_the_flyout() {
    let (_run, pid, pill) = start_with_pill();
    let flyout = open_flyout(pid, pill);
    wait_foreground(flyout, "the flyout");
    key(flyout, VK_ESCAPE);
    let closed = wait_for(Duration::from_secs(1), || (!visible(flyout)).then_some(()));
    assert!(closed.is_some(), "the flyout was still open 1 s after Esc");
}

/// R10: the pill stays visible on the taskbar after the test's window takes the foreground, after
/// the flyout closes, and after the Start menu opens and closes.
#[test]
#[ignore = "drives the real desktop; run with --ignored --test-threads=1 on an idle desktop"]
fn the_pill_stays_on_the_taskbar() {
    let (mut run, pid, _pill) = start_with_pill();
    let other = open_other_window(&mut run);

    take_foreground(other);
    assert_pill_on_taskbar_after(pid, "another window took the foreground");

    let flyout = open_flyout(pid, pill_of(pid).expect("the pill is gone"));
    wait_foreground(flyout, "the flyout");
    key(flyout, VK_ESCAPE);
    assert!(
        wait_for(Duration::from_secs(1), || (!visible(flyout)).then_some(())).is_some(),
        "the flyout did not close on Esc"
    );
    assert_pill_on_taskbar_after(pid, "the flyout closed");

    take_foreground(other);
    start_menu_open_and_close(other, pid);
}

/// The processor cycles a process has used so far. Its times are no use here: Windows counts them
/// by the clock tick, and wake-ups this short fall between two ticks.
fn cycles(pid: u32) -> u64 {
    let mut cycles = 0;
    // SAFETY: opens a process this run started, to read its count into a value of ours.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).unwrap();
        let read = QueryProcessCycleTime(process, &mut cycles);
        let _ = CloseHandle(process);
        read.unwrap();
    }
    cycles
}

/// A pill hidden for want of room rests, also after its figures changed: a change to a hidden
/// window once had the toolkit ask for a drawing at every frame. A second copy, on data of its
/// own, finds the slot taken and hides. Once the first copy ends, it comes back whole.
#[test]
#[ignore = "drives the real desktop; run with --ignored --test-threads=1 on an idle desktop"]
fn a_hidden_pill_rests_after_its_figures_change() {
    let (mut run, holder, pill) = start_with_pill();
    let first = rect_of(pill);
    run.data = fresh_folder(&run.data.with_file_name("data-hidden"));
    let pid = run.start();
    let log = run.data.join("log.txt");
    let logged = |words: &str| {
        std::fs::read_to_string(&log)
            .is_ok_and(|text| text.contains(words))
            .then_some(())
    };
    std::thread::sleep(Duration::from_secs(3));
    seed_usage(&run.data);
    wait_for(Duration::from_secs(20), || logged("the pill is hidden"))
        .expect("the second copy's pill found room");
    std::thread::sleep(Duration::from_secs(3));

    // A change while it is hidden, then ten seconds with nothing to do.
    let usage = run.data.join("usage.json");
    let text = std::fs::read_to_string(&usage).unwrap();
    std::fs::write(&usage, text.replace("23.5", "100")).unwrap();
    std::thread::sleep(Duration::from_secs(3));
    let before = cycles(pid);
    std::thread::sleep(Duration::from_secs(10));
    let used = (cycles(pid) - before) / 1_000_000;
    println!("a hidden pill used {used} million cycles in 10 s");
    assert!(
        used < HIDDEN_LIMIT,
        "a hidden pill used {used} million cycles in 10 s, over {HIDDEN_LIMIT}"
    );

    run.end(holder);
    let back = wait_for(Duration::from_secs(25), || pill_of(pid))
        .expect("the pill did not come back within 25 s");
    assert_whole_and_wider(first, rect_of(back));
}

/// The pill at 100% of the session, where it was at 23%: as high, and wider for the third digit.
fn assert_whole_and_wider(before: RECT, after: RECT) {
    let size = |rect: RECT| (rect.right - rect.left, rect.bottom - rect.top);
    let ((old_width, old_height), (width, height)) = (size(before), size(after));
    assert_eq!(height, old_height, "the pill came back cut");
    assert!(
        width > old_width,
        "the pill came back {width} wide, as before its figures changed"
    );
}

/// A figure that changes under a full-screen app leaves the taskbar under it, and is on the pill
/// once the app is gone.
#[test]
#[ignore = "drives the real desktop; run with --ignored --test-threads=1 on an idle desktop"]
fn a_full_screen_app_stays_over_the_taskbar_when_figures_change() {
    let (mut run, pid, pill) = start_with_pill();
    let first = rect_of(pill);
    let app = run.start_window("$f.FormBorderStyle = 'None'; $f.WindowState = 'Maximized'");
    let other = other_window(app);
    take_foreground(other);
    wait_for(Duration::from_secs(20), || (!visible(pill)).then_some(()))
        .expect("the pill did not hide under a full-screen app");

    let usage = run.data.join("usage.json");
    let text = std::fs::read_to_string(&usage).unwrap();
    std::fs::write(&usage, text.replace("23.5", "100")).unwrap();
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        // SAFETY: asks which window is at a point.
        let on_top = unsafe { WindowFromPoint(centre(taskbar_rect())) };
        assert!(
            belongs_to(on_top, other),
            "a {} window came over the full-screen app",
            class_of(on_top)
        );
        std::thread::sleep(Duration::from_millis(20));
    }

    run.end(app);
    let back = wait_for(Duration::from_secs(25), || pill_of(pid))
        .expect("the pill did not come back within 25 s");
    assert_whole_and_wider(first, rect_of(back));
}

// ---- Other apps stay untouched -------------------------------------------------------------

use std::collections::BTreeMap;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation, TreeScope_Descendants};

/// The Run key, read with `reg query` (read only; this key is never written).
const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

/// One element of the taskbar's or the overflow window's UI Automation tree.
struct Item {
    /// What names it across snapshots: its automation id when it has one (the clock's text
    /// changes, its id does not), else its class and name.
    key: String,
    name: String,
    class: String,
    id: String,
    rect: (i32, i32, i32, i32),
}

/// Every descendant of the taskbar and of the tray overflow window (a taskbar button, a tray icon,
/// the clock, ...) with its rectangle in physical pixels (the run is per-monitor DPI aware). Items
/// whose name holds "Sobreiro" are Sobreiro's own icons and are left out. A repeated key gets an
/// occurrence number, so two items alike are kept apart.
fn taskbar_items() -> Vec<Item> {
    let mut items: Vec<Item> = Vec::new();
    // SAFETY: COM calls on interfaces this thread makes and drops before `CoUninitialize`; window
    // handles are only read by UI Automation, which fails on one that is no window.
    unsafe {
        let started = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        {
            let automation: IUIAutomation =
                CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
                    .expect("UI Automation is not available");
            let condition = automation.CreateTrueCondition().unwrap();
            for class in [w!("Shell_TrayWnd"), w!("NotifyIconOverflowWindow")] {
                let Ok(window) = FindWindowW(class, PCWSTR::null()) else {
                    continue;
                };
                let Ok(root) = automation.ElementFromHandle(window) else {
                    continue;
                };
                let Ok(found) = root.FindAll(TreeScope_Descendants, &condition) else {
                    continue;
                };
                for index in 0..found.Length().unwrap_or(0) {
                    let Ok(element) = found.GetElement(index) else {
                        continue;
                    };
                    let name = element
                        .CurrentName()
                        .map(|n| n.to_string())
                        .unwrap_or_default();
                    if name.to_lowercase().contains("sobreiro") {
                        continue;
                    }
                    let class_name = element
                        .CurrentClassName()
                        .map(|n| n.to_string())
                        .unwrap_or_default();
                    let id = element
                        .CurrentAutomationId()
                        .map(|n| n.to_string())
                        .unwrap_or_default();
                    let rect = element.CurrentBoundingRectangle().unwrap_or_default();
                    let base = if id.is_empty() {
                        format!("{class_name} {name:?}")
                    } else {
                        format!("{class_name} id {id:?}")
                    };
                    let seen = items.iter().filter(|i| i.key.starts_with(&base)).count();
                    items.push(Item {
                        key: format!("{base} #{seen}"),
                        name,
                        class: class_name,
                        id,
                        rect: (rect.left, rect.top, rect.right, rect.bottom),
                    });
                }
            }
        }
        if started {
            CoUninitialize();
        }
    }
    items
}

/// A folder as `relative path -> contents` (`None` for a folder), every file and folder below it.
fn folder_snapshot(root: &Path) -> BTreeMap<String, Option<Vec<u8>>> {
    fn walk(dir: &Path, root: &Path, into: &mut BTreeMap<String, Option<Vec<u8>>>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let relative = path.strip_prefix(root).unwrap().display().to_string();
            if path.is_dir() {
                into.insert(relative, None);
                walk(&path, root, into);
            } else {
                into.insert(relative, Some(std::fs::read(&path).unwrap()));
            }
        }
    }
    let mut files = BTreeMap::new();
    walk(root, root, &mut files);
    files
}

/// Every value of the Run key, as `reg query` prints it (name, type and data); "absent" when the
/// key does not exist.
fn run_key_values() -> String {
    let output = Command::new("reg")
        .args(["query", RUN_KEY])
        .creation_flags(0x0800_0000)
        .output()
        .expect("reg.exe did not start");
    if output.status.success() {
        String::from_utf8_lossy(&output.stdout).into_owned()
    } else {
        "absent".to_string()
    }
}

/// What a run must leave alone, taken at one moment.
struct Untouched {
    foreground: HWND,
    items: Vec<Item>,
    claude: BTreeMap<String, Option<Vec<u8>>>,
    exe_folder: BTreeMap<String, Option<Vec<u8>>>,
    run_key: String,
}

impl Untouched {
    fn take(run: &Run) -> Untouched {
        Untouched {
            foreground: foreground(),
            items: taskbar_items(),
            claude: folder_snapshot(&run.claude),
            exe_folder: folder_snapshot(run.exe.parent().unwrap()),
            run_key: run_key_values(),
        }
    }

    /// The tray area's rectangle in this snapshot: the notification area's own element.
    fn tray_area(&self) -> Option<(i32, i32, i32, i32)> {
        self.items
            .iter()
            .find(|item| item.key.starts_with("TrayNotifyWnd "))
            .map(|item| item.rect)
    }

    /// What differs between this snapshot (the first) and `now`, one line each; empty when nothing.
    /// While the exe runs (`running`), its own tray icon takes room in the tray area, which then
    /// grows and moves what it holds: items inside the first snapshot's tray area are only checked
    /// to be there. Once it has quit, every item must be back where it was.
    fn differences(&self, now: &Untouched, running: bool) -> Vec<String> {
        let tray = self.tray_area();
        let in_tray = |rect: (i32, i32, i32, i32)| {
            tray.is_some_and(|t| rect.0 >= t.0 && rect.1 >= t.1 && rect.2 <= t.2 && rect.3 <= t.3)
        };
        let mut out = Vec::new();
        // After a start the foreground must not have moved. A quit is picked from the tray menu,
        // and that right-click gives the taskbar the foreground, where Windows leaves it: after a
        // quit the foreground must be the taskbar's, never nothing and never one of the exe's.
        let quit_moved_it_to_the_taskbar = !running && class_of(now.foreground) == "Shell_TrayWnd";
        if self.foreground != now.foreground && !quit_moved_it_to_the_taskbar {
            out.push(format!(
                "R12: the foreground window changed from {:?} ({:?}) to {:?} ({:?})",
                self.foreground,
                title_of(self.foreground),
                now.foreground,
                title_of(now.foreground)
            ));
        }
        // Items of `now` that the first snapshot lacks are Sobreiro's own (or a new app's), and are
        // not compared; every item of the first must be there, where it was.
        let after: BTreeMap<&str, &Item> = now.items.iter().map(|i| (i.key.as_str(), i)).collect();
        for item in &self.items {
            match after.get(item.key.as_str()) {
                None => out.push(format!(
                    "R13: {} ({:?}) was at {:?} and is gone",
                    item.key, item.name, item.rect
                )),
                Some(moved) if moved.rect != item.rect && !(running && in_tray(item.rect)) => out
                    .push(format!(
                        "R13: {} ({:?}) moved from {:?} to {:?} (left, top, right, bottom)",
                        item.key, item.name, item.rect, moved.rect
                    )),
                Some(_) => {}
            }
        }
        for (label, before, after) in [
            ("the Claude config folder", &self.claude, &now.claude),
            ("the exe's folder", &self.exe_folder, &now.exe_folder),
        ] {
            for (path, content) in before {
                match after.get(path) {
                    None => out.push(format!("R14: {label}: {path} was removed")),
                    Some(other) if other != content => {
                        out.push(format!("R14: {label}: {path} changed"));
                    }
                    Some(_) => {}
                }
            }
            for path in after.keys().filter(|path| !before.contains_key(*path)) {
                out.push(format!("R14: {label}: {path} was added"));
            }
        }
        if self.run_key != now.run_key {
            out.push(format!(
                "R14: the Run key changed from:\n{}\nto:\n{}",
                self.run_key, now.run_key
            ));
        }
        out
    }
}

/// Quits the exe with this pid from its tray menu (as R15's test does) and waits for it to end.
fn quit_through_tray_menu(run: &mut Run, pid: u32) {
    let (_, _, rect) = wait_for(Duration::from_secs(10), || {
        tray_icons_of(pid).into_iter().next()
    })
    .expect("no tray icon of the exe within 10 s");
    right_click(tray_host(rect), rect);
    assert!(
        wait_for(Duration::from_secs(5), || windows_of(pid)
            .into_iter()
            .find(|w| class_of(*w) == MENU_CLASS && visible(*w)))
        .is_some(),
        "the tray menu did not open within 5 s"
    );
    let owner = wait_for(Duration::from_secs(3), || {
        let now = foreground();
        (pid_of(now) == pid).then_some(now)
    })
    .expect("no window of the exe took the foreground for the menu");
    key(owner, VK_UP);
    std::thread::sleep(Duration::from_millis(150));
    key(owner, VK_RETURN);
    assert!(
        wait_for(Duration::from_secs(5), || (run.ended(pid)
            && !process_exists(pid))
        .then_some(()))
        .is_some(),
        "the exe had not ended within 5 s of Quit"
    );
}

/// Compares the desktop with the first snapshot after a step, once the shell has settled; fails
/// with every difference found.
fn assert_untouched(first: &Untouched, run: &Run, after: &str, running: bool) {
    std::thread::sleep(Duration::from_secs(2));
    let differences = first.differences(&Untouched::take(run), running);
    assert!(
        differences.is_empty(),
        "after {after}, what the run must leave alone changed:\n{}",
        differences.join("\n")
    );
}

/// R12, R13, R14: across a start, a quit from the tray menu, a second start and a second quit, the
/// foreground window, every other tray icon's and taskbar button's rectangle, the Claude config
/// folder, the exe's folder and the Run key stay as they were before the first start.
#[test]
#[ignore = "drives the real desktop; run with --ignored --test-threads=1 on an idle desktop"]
fn other_apps_stay_untouched_across_quit_and_restart() {
    let mut run = Run::new();
    seed_usage(&run.data);
    std::fs::write(
        run.claude.join("settings.json"),
        "{\"theme\":\"dark\",\"model\":\"sample\"}",
    )
    .unwrap();
    let exe_folder: Vec<String> = folder_snapshot(run.exe.parent().unwrap())
        .into_keys()
        .collect();
    assert_eq!(
        exe_folder,
        ["Sobreiro.exe"],
        "the exe's folder must hold only Sobreiro.exe before the run"
    );
    // A foreground that is known and stable: a window of this test's own, in another process.
    let other = open_other_window(&mut run);
    take_foreground(other);
    std::thread::sleep(Duration::from_secs(1));
    let first = Untouched::take(&run);
    assert_eq!(
        first.foreground, other,
        "the foreground moved before the start"
    );
    println!(
        "snapshot: {} taskbar items, {} files in the Claude folder, Run key {} bytes",
        first.items.len(),
        first.claude.len(),
        first.run_key.len()
    );

    for round in ["first", "second"] {
        // The quit's right-click left the foreground on the taskbar: the test's window takes it
        // back, as a person would, so each start is measured from the same foreground.
        take_foreground(other);
        std::thread::sleep(Duration::from_millis(500));
        let pid = run.start();
        wait_for(Duration::from_secs(15), || pill_of(pid)).unwrap_or_else(|| {
            panic!(
                "no pill within 15 s of the {round} start; the exe's windows: {}",
                describe_windows(pid)
            )
        });
        assert_untouched(&first, &run, &format!("the {round} start"), true);
        quit_through_tray_menu(&mut run, pid);
        assert_untouched(&first, &run, &format!("the {round} quit"), false);
    }
}

// ---- Placement at the desktop's scale and theme --------------------------------------------

use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;

/// The theme the desktop has, read with `reg query` (read only): the taskbar's and the system's
/// `SystemUsesLightTheme`.
const PERSONALIZE_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

/// "light" or "dark", from `SystemUsesLightTheme` (0x0 is dark); "unknown" when it is not set.
fn theme_name() -> &'static str {
    let output = Command::new("reg")
        .args(["query", PERSONALIZE_KEY, "/v", "SystemUsesLightTheme"])
        .creation_flags(0x0800_0000)
        .output()
        .expect("reg.exe did not start");
    let text = String::from_utf8_lossy(&output.stdout);
    match text.split_whitespace().last() {
        Some("0x0") => "dark",
        Some("0x1") => "light",
        _ => "unknown",
    }
}

/// Whether two rectangles share any area.
fn overlap(a: RECT, b: RECT) -> bool {
    a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom
}

fn as_rect(rect: (i32, i32, i32, i32)) -> RECT {
    RECT {
        left: rect.0,
        top: rect.1,
        right: rect.2,
        bottom: rect.3,
    }
}

/// Whether a taskbar element is a button of the taskbar's left side: an app's button (class
/// `Taskbar.TaskListButtonAutomationPeer`), or one of the shell's own (Start, Task View, Search,
/// Widgets, Chat, Copilot), which are `ToggleButton` or `Button` elements whose id ends in
/// `Button`. The tray's buttons have another class (`SystemTray.*`) and are covered by the
/// `TrayNotifyWnd` element.
fn is_taskbar_button(item: &Item) -> bool {
    item.class == "Taskbar.TaskListButtonAutomationPeer"
        || ((item.class == "ToggleButton" || item.class == "Button") && item.id.ends_with("Button"))
}

/// R11: at the scale and theme the desktop has, the pill lies inside the taskbar and overlaps
/// neither the tray nor a taskbar button, and the open flyout lies inside the work area of the
/// pill's monitor. Prints the scale and theme it ran under; the scale and theme are switched
/// between runs with `scripts/desktop/scale.ps1` and `theme.ps1`, never by this test.
#[test]
#[ignore = "drives the real desktop; run with --ignored --test-threads=1 on an idle desktop"]
fn the_pill_and_flyout_are_placed_inside_the_taskbar_and_work_area() {
    let (_run, pid, pill) = start_with_pill();

    // SAFETY: looks the taskbar up by its class and reads its DPI.
    let taskbar = unsafe { FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) }.unwrap();
    // SAFETY: reads the DPI of a window handle.
    let scale = unsafe { GetDpiForWindow(taskbar) } * 100 / 96;
    println!("ran under: scale {scale}%, theme {}", theme_name());

    let pill_rect = rect_of(pill);
    let taskbar_rect = rect_of(taskbar);
    assert!(
        rect_inside(pill_rect, taskbar_rect),
        "the pill {pill_rect:?} is not inside the taskbar {taskbar_rect:?}"
    );

    let items = taskbar_items();
    let tray: Vec<&Item> = items
        .iter()
        .filter(|i| i.class == "TrayNotifyWnd")
        .collect();
    assert_eq!(
        tray.len(),
        1,
        "expected one TrayNotifyWnd element, found {}",
        tray.len()
    );
    let tray_rect = as_rect(tray[0].rect);
    assert!(
        !overlap(pill_rect, tray_rect),
        "the pill {pill_rect:?} overlaps the tray area {tray_rect:?}"
    );
    let buttons: Vec<&Item> = items.iter().filter(|i| is_taskbar_button(i)).collect();
    assert!(
        !buttons.is_empty(),
        "no taskbar button was found; the elements: {:?}",
        items.iter().map(|i| (&i.class, &i.id)).collect::<Vec<_>>()
    );
    for button in &buttons {
        let rect = as_rect(button.rect);
        assert!(
            !overlap(pill_rect, rect),
            "the pill {pill_rect:?} overlaps the taskbar button {:?} {rect:?}",
            button.name
        );
    }

    let flyout = open_flyout(pid, pill);
    let flyout_rect = rect_of(flyout);
    // SAFETY: asks Windows for the monitor of a window and its work area, into a struct of ours.
    let work = unsafe {
        let monitor = MonitorFromWindow(pill, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: u32::try_from(std::mem::size_of::<MONITORINFO>()).unwrap(),
            ..Default::default()
        };
        assert!(
            GetMonitorInfoW(monitor, &mut info).as_bool(),
            "the pill's monitor did not answer"
        );
        info.rcWork
    };
    assert!(
        rect_inside(flyout_rect, work),
        "the flyout {flyout_rect:?} is not inside the work area {work:?}"
    );
}
