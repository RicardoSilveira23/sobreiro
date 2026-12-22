//! Remove Sobreiro. No C# test file is behind this one.
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use sobreiro_core::app_paths::AppPaths;
use sobreiro_core::connect::bridge_command::{command_for, status_line_json};
use sobreiro_core::io::atomic_file;
use sobreiro_core::removal::{
    AutoStart, Deletion, Folder, closing, delete_data, is_ours, names_a_bridge, question,
};

/// A folder of the test's own, removed when it ends.
struct Sandbox(PathBuf);

impl Sandbox {
    fn new(name: &str) -> Sandbox {
        let root =
            std::env::temp_dir().join(format!("sobreiro-removal-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        Sandbox(root)
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn put(folder: &Path, name: &str) {
    fs::create_dir_all(folder).unwrap();
    fs::write(folder.join(name), name).unwrap();
}

fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

/// A junction at `link` to `target`: no privilege is needed for one.
fn junction(link: &Path, target: &Path) {
    let made = Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(link)
        .arg(target)
        .output()
        .unwrap();
    assert!(made.status.success(), "{made:?}");
}

const OURS: [&str; 10] = [
    "config.json",
    "usage.json",
    "alerts.json",
    "log.txt",
    "log.1.txt",
    "sobreiro-bridge.exe",
    "config.json.0000abcd1234567890ef0001.tmp",
    "usage.json.0000abcd1234567890ef0002.tmp",
    "alerts.json.0000abcd1234567890ef0003.tmp",
    "sobreiro-bridge.exe.0000abcd1234567890ef0004.tmp",
];

const OTHERS: [&str; 11] = [
    "notes.txt",
    "Config.json",
    "config.json.bak",
    "config.json.tmp",
    "config.json.0000abcd1234567890ef000.tmp",
    "config.json.0000abcd1234567890ef00012.tmp",
    "config.json.0000ABCD1234567890EF0001.tmp",
    "log.txt.0000abcd1234567890ef0001.tmp",
    "log.2.txt",
    "settings.json",
    "Sobreiro.exe",
];

#[test]
fn only_the_names_sobreiro_writes_are_its_own() {
    for name in OURS {
        assert!(is_ours(name), "{name}");
    }
    for name in OTHERS {
        assert!(!is_ours(name), "{name}");
    }
    // The names the app's paths give are among them.
    let paths = AppPaths::new(None, Path::new(r"C:\Local"));
    for file in [
        paths.config_file(),
        paths.usage_file(),
        paths.alerts_file(),
        paths.log_file(),
        paths.bridge_file(),
    ] {
        assert!(is_ours(file.file_name().unwrap().to_str().unwrap()));
    }
}

#[test]
fn a_folder_with_only_our_files_goes_and_a_missing_one_counts_as_gone() {
    let sandbox = Sandbox::new("ours");
    let data = sandbox.0.join("data");
    for name in OURS {
        put(&data, name);
    }
    let gone = Deletion {
        left: Vec::new(),
        folder: Folder::Removed,
    };
    assert_eq!(delete_data(&data, Duration::ZERO), gone);
    assert!(!data.exists());
    assert_eq!(delete_data(&data, Duration::ZERO), gone);
}

#[test]
fn other_files_and_folders_survive_with_the_folder() {
    let sandbox = Sandbox::new("others");
    let data = sandbox.0.join("data");
    for name in ["notes.txt", "config.json.bak", "usage.json"] {
        put(&data, name);
    }
    put(&data.join("sub"), "config.json");
    // A folder that has one of our names.
    put(&data.join("alerts.json"), "keep");
    let result = delete_data(&data, Duration::ZERO);
    assert_eq!(result.folder, Folder::HoldsOtherFiles);
    assert!(result.left.is_empty());
    assert_eq!(
        names(&data),
        ["alerts.json", "config.json.bak", "notes.txt", "sub"]
    );
    assert_eq!(names(&data.join("sub")), ["config.json"]);
    assert_eq!(names(&data.join("alerts.json")), ["keep"]);
}

#[test]
fn a_junction_is_not_followed() {
    let sandbox = Sandbox::new("junction");
    let data = sandbox.0.join("data");
    let outside = sandbox.0.join("outside");
    put(&outside, "config.json");
    put(&data, "usage.json");
    junction(&data.join("linked"), &outside);
    junction(&data.join("log.txt"), &outside);
    assert_eq!(
        delete_data(&data, Duration::ZERO).folder,
        Folder::HoldsOtherFiles
    );
    assert_eq!(names(&data), ["linked", "log.txt"]);
    assert_eq!(names(&outside), ["config.json"]);

    // The data folder itself as a junction: nothing in it is touched.
    let link = sandbox.0.join("link");
    junction(&link, &outside);
    assert_eq!(delete_data(&link, Duration::ZERO).folder, Folder::Link);
    assert_eq!(names(&outside), ["config.json"]);
    assert!(link.exists());
}

#[cfg(windows)]
#[test]
fn a_held_file_is_reported_and_one_let_go_in_time_is_deleted() {
    use std::os::windows::fs::OpenOptionsExt;
    let sandbox = Sandbox::new("held");
    let data = sandbox.0.join("data");
    put(&data, "sobreiro-bridge.exe");
    put(&data, "config.json");
    let hold = || {
        fs::File::options()
            .read(true)
            .share_mode(0)
            .open(data.join("sobreiro-bridge.exe"))
            .unwrap()
    };
    let held = hold();
    let result = delete_data(&data, Duration::from_millis(200));
    assert_eq!(result.left, ["sobreiro-bridge.exe"]);
    assert_eq!(result.folder, Folder::NotRemoved);
    assert_eq!(names(&data), ["sobreiro-bridge.exe"]);
    drop(held);

    let held = hold();
    let let_go = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        drop(held);
    });
    assert_eq!(
        delete_data(&data, Duration::from_secs(10)).folder,
        Folder::Removed
    );
    let_go.join().unwrap();
}

fn running(command: &str) -> String {
    format!(
        "{{\"statusLine\":{}}}",
        status_line_json(command, None).unwrap()
    )
}

#[test]
fn any_status_line_that_names_a_bridge_needs_the_data_folder() {
    let bridge = Path::new(r"C:\Users\A B\AppData\Local\Sobreiro\sobreiro-bridge.exe");
    for command in [
        command_for(bridge).unwrap().as_str(),
        r"C:/Users/A\ B/AppData/Local/Sobreiro/sobreiro-bridge.exe",
        r#"cd "C:/Users/A B/AppData/Local" && Sobreiro/sobreiro-bridge.exe"#,
        r"%LOCALAPPDATA%\Sobreiro\Sobreiro-Bridge.exe | more",
        r#""C:/other/sobreiro-bridge.exe""#,
        "sobreiro-bridge",
    ] {
        assert!(names_a_bridge(&running(command)).unwrap(), "{command}");
    }
    for text in ["", "{}", running("echo mine").as_str()] {
        assert!(!names_a_bridge(text).unwrap(), "{text}");
    }
    assert!(names_a_bridge("not json").is_err());
}

/// Swapping the folder for a link while the deletion waits must not lead it elsewhere.
#[cfg(windows)]
#[test]
fn a_folder_swapped_for_a_link_meanwhile_is_not_followed() {
    use std::os::windows::fs::OpenOptionsExt;
    let sandbox = Sandbox::new("swapped");
    let data = sandbox.0.join("data");
    let outside = sandbox.0.join("outside");
    put(&outside, "config.json");
    put(&data, "sobreiro-bridge.exe");
    put(&data, "usage.json");
    // A running exe, as Windows holds it: read and delete are shared, but it stays.
    let program = data.join("sobreiro-bridge.exe");
    fs::copy(r"C:\Windows\System32\PING.EXE", &program).unwrap();
    let mut running = Command::new(&program)
        .args(["-n", "30", "127.0.0.1"])
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let (moved, from, to) = (sandbox.0.join("moved"), data.clone(), outside.clone());
    let swapper = std::thread::spawn(move || {
        while from.join("usage.json").exists() {
            std::thread::sleep(Duration::from_millis(5));
        }
        let swapped = (0..200).any(|_| {
            std::thread::sleep(Duration::from_millis(2));
            fs::rename(&from, &moved).is_ok()
        });
        if swapped {
            junction(&from, &to);
        }
        swapped
    });
    let result = delete_data(&data, Duration::from_millis(1500));
    let swapped = swapper.join().unwrap();
    running.kill().unwrap();
    running.wait().unwrap();
    assert_eq!(names(&outside), ["config.json"]);
    assert!(swapped);
    assert_eq!(result.left, ["sobreiro-bridge.exe"]);
    assert_eq!(result.folder, Folder::NotRemoved);

    // While it is held, it cannot be moved.
    let held = fs::File::options()
        .read(true)
        .share_mode(3)
        .custom_flags(0x0220_0000)
        .open(&outside)
        .unwrap();
    assert!(fs::rename(&outside, sandbox.0.join("away")).is_err());
    drop(held);
}

#[cfg(windows)]
#[test]
fn a_folder_in_use_is_waited_for() {
    use std::os::windows::fs::OpenOptionsExt;
    let sandbox = Sandbox::new("in-use");
    let data = sandbox.0.join("data");
    const SHARE_READ_AND_WRITE: u32 = 3;
    // As a program that works in the folder holds it, and as one that keeps it for itself.
    for share in [SHARE_READ_AND_WRITE, 0] {
        put(&data, "usage.json");
        let held = fs::File::options()
            .read(true)
            .share_mode(share)
            .custom_flags(0x0200_0000)
            .open(&data)
            .unwrap();
        let kept = delete_data(&data, Duration::ZERO).folder;
        let expected = if share == 0 {
            Folder::Unreadable
        } else {
            Folder::NotRemoved
        };
        assert_eq!(kept, expected);
        let let_go = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            drop(held);
        });
        let result = delete_data(&data, Duration::from_secs(10));
        let_go.join().unwrap();
        assert_eq!(result.folder, Folder::Removed);
        assert!(!data.exists());
    }
}

#[cfg(windows)]
#[test]
fn a_file_written_again_while_the_bridge_is_held_goes_too() {
    use std::os::windows::fs::OpenOptionsExt;
    const SHARE_READ_AND_WRITE: u32 = 3;
    let sandbox = Sandbox::new("again");
    let data = sandbox.0.join("data");
    put(&data, "sobreiro-bridge.exe");
    put(&data, "usage.json");
    let held = fs::File::options()
        .read(true)
        .share_mode(SHARE_READ_AND_WRITE)
        .open(data.join("sobreiro-bridge.exe"))
        .unwrap();
    let usage = data.join("usage.json");
    let writer = std::thread::spawn(move || {
        // Gone on the first pass, then written as a running bridge would.
        while usage.exists() {
            std::thread::sleep(Duration::from_millis(5));
        }
        atomic_file::write_all_text(&usage, "{}").unwrap();
        std::thread::sleep(Duration::from_millis(200));
        drop(held);
    });
    let result = delete_data(&data, Duration::from_secs(10));
    writer.join().unwrap();
    assert_eq!(
        result,
        Deletion {
            left: Vec::new(),
            folder: Folder::Removed
        }
    );
    assert!(!data.exists());
}

const AFTER_REMOVED: &str = "Remove Sobreiro from this PC?\n\n\
Claude Code's status line is put back as it was.\nstatusLine after: removed\n\n\
Start with Windows is turned off.\n\n\
Sobreiro's settings, figures and log are deleted from D:\\data.\n\n\
Claude Code's settings backups stay, and so does Sobreiro.exe, which you delete yourself.";

#[test]
fn the_question_lists_only_what_applies() {
    let folder = Path::new(r"D:\data");
    assert_eq!(question(Some(None), true, folder), AFTER_REMOVED);
    let back = question(Some(Some("  {\"command\": \"x\"} ")), false, folder);
    assert!(back.contains("statusLine after: {\"command\": \"x\"}\n\n"));
    assert!(!back.contains("Start with Windows"));
    let neither = question(None, false, folder);
    assert_eq!(
        neither,
        "Remove Sobreiro from this PC?\n\n\
         Sobreiro's settings, figures and log are deleted from D:\\data.\n\n\
         Claude Code's settings backups stay, and so does Sobreiro.exe, which you delete yourself."
    );
    let auto_start = question(None, true, folder);
    assert!(auto_start.contains("Start with Windows is turned off."));
    assert!(!auto_start.contains("status line"));
}

#[test]
fn the_closing_box_says_what_was_done_and_what_was_not() {
    let folder = Path::new(r"D:\data");
    let with = |left: &[&str], kind: Folder| Deletion {
        left: left.iter().map(|name| name.to_string()).collect(),
        folder: kind,
    };
    let clean = closing(
        Some(Some(Path::new(r"D:\c\settings.json.bak"))),
        &AutoStart::TurnedOff,
        &with(&[], Folder::Removed),
        folder,
    );
    assert_eq!(
        clean,
        "Sobreiro is removed. Delete Sobreiro.exe to finish: Explorer shows it next.\n\n\
         Claude Code's status line is back as it was.\nBackup: D:\\c\\settings.json.bak\n\n\
         Start with Windows is off.\n\n\
         Sobreiro's files and the folder D:\\data are deleted."
    );
    let nothing = closing(
        None,
        &AutoStart::WasOff,
        &with(&[], Folder::Removed),
        folder,
    );
    assert!(!nothing.contains("status line") && !nothing.contains("Start with Windows"));

    let failed = closing(
        None,
        &AutoStart::Failed("no access".to_string()),
        &with(&["log.txt", "usage.json"], Folder::NotRemoved),
        folder,
    );
    assert!(failed.starts_with("Sobreiro is removed, apart from what is said below."));
    assert!(failed.contains("Start with Windows could not be turned off: no access"));
    assert!(failed.contains("These files could not be deleted: log.txt, usage.json."));
    assert!(failed.contains("The folder D:\\data could not be removed."));

    for (kind, words) in [
        (
            Folder::HoldsOtherFiles,
            "was kept because it holds other files.",
        ),
        (Folder::Link, "is a link, so nothing in it was deleted."),
        (Folder::Unreadable, "could not be read"),
        (Folder::StillSaving, "was still saving"),
    ] {
        let text = closing(None, &AutoStart::WasOff, &with(&[], kind), folder);
        assert!(text.contains(words), "{text}");
        assert!(text.starts_with("Sobreiro is removed, apart"));
    }
}
