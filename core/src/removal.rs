//! Remove Sobreiro: the words of its boxes, whether the status line still needs the data
//! folder, and the deletion of the files Sobreiro makes there.
//!
//! Deleting cannot be undone, and the data folder may be any folder (`SOBREIRO_DATA_DIR`), so
//! only files with the exact names Sobreiro writes are deleted, nothing is followed out of the
//! folder, and the folder itself goes only when nothing is left in it.
use std::fs;
use std::io;
use std::path::Path;
use std::time::{Duration, Instant};

use crate::connect::bridge_command::is_bridge;
use crate::connect::settings_json::{SettingsError, command_or_error, read_status_line};
use crate::io::atomic_file;

/// The menu item.
pub const MENU_TITLE: &str = "Remove Sobreiro\u{2026}";

/// The title of the question and of the box after.
pub const TITLE: &str = "Remove Sobreiro";

/// The longest a file that is held, a bridge still running say, is waited for, all files
/// together.
pub const DELETE_WAIT: Duration = Duration::from_secs(2);

/// Said when Remove Sobreiro is chosen while a flow that edits `settings.json` is open.
pub const FLOW_OPEN: &str = "Connect, Disconnect or Remove Sobreiro is already open.\n\n\
Finish or close its box, then try again.";

/// Said when Remove Sobreiro is chosen while Claude Code is signing in or out.
pub const SIGN_IN_OPEN: &str = "Sobreiro is signing Claude Code in or out.\n\n\
Finish there or close Claude Code's window, then choose Remove Sobreiro again.";

const DELETE_RETRY: Duration = Duration::from_millis(100);

/// The files that are written whole, through `atomic_file`, so each may have left a temporary
/// file: the settings, the figures, the alerts' marks and the bridge.
const REPLACED: [&str; 4] = [
    "config.json",
    "usage.json",
    "alerts.json",
    "sobreiro-bridge.exe",
];

/// The files that are appended to: the log and the one it rolls to.
const APPENDED: [&str; 2] = ["log.txt", "log.1.txt"];

/// True for the name of a file Sobreiro makes in its data folder, letter for letter.
pub fn is_ours(name: &str) -> bool {
    APPENDED.contains(&name)
        || REPLACED
            .iter()
            .any(|file| name == *file || atomic_file::is_temp_of(name, file))
}

/// What became of the data folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Folder {
    /// It is gone, or was never there.
    Removed,
    /// It holds what Sobreiro did not make.
    HoldsOtherFiles,
    /// It could not be removed, though nothing else is in it.
    NotRemoved,
    /// It is a link or a junction, so nothing in it was touched.
    Link,
    /// It could not be listed, so nothing in it was touched.
    Unreadable,
    /// Sobreiro had not finished saving, so nothing in it was touched.
    StillSaving,
}

/// What a deletion came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deletion {
    /// The names of Sobreiro's files that could not be deleted.
    pub left: Vec<String>,
    pub folder: Folder,
}

impl Deletion {
    fn untouched(folder: Folder) -> Deletion {
        Deletion {
            left: Vec::new(),
            folder,
        }
    }
}

/// True for a symbolic link, a junction and every other kind of reparse point.
#[cfg(windows)]
fn is_link(about: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const REPARSE_POINT: u32 = 0x400;
    about.file_type().is_symlink() || about.file_attributes() & REPARSE_POINT != 0
}

#[cfg(not(windows))]
fn is_link(about: &fs::Metadata) -> bool {
    about.file_type().is_symlink()
}

/// The data folder held open: while it is, no one can move it away and put a link in its place.
struct Held {
    #[cfg(windows)]
    _folder: fs::File,
}

/// Holds `folder`. The error is what became of it when it is no folder to delete in.
#[cfg(windows)]
fn hold(folder: &Path) -> Result<Held, Folder> {
    use std::os::windows::fs::OpenOptionsExt;
    const SHARE_READ_AND_WRITE: u32 = 0x3;
    // FILE_FLAG_BACKUP_SEMANTICS, to open a folder, and FILE_FLAG_OPEN_REPARSE_POINT, to open a
    // link and not what it leads to.
    const FOLDER_OR_LINK: u32 = 0x0200_0000 | 0x0020_0000;
    let opened = fs::File::options()
        .read(true)
        .share_mode(SHARE_READ_AND_WRITE)
        .custom_flags(FOLDER_OR_LINK)
        .open(folder);
    let file = opened.map_err(|error| missing_or_unreadable(&error))?;
    let about = file
        .metadata()
        .map_err(|error| missing_or_unreadable(&error))?;
    folder_or_link(&about)?;
    Ok(Held { _folder: file })
}

#[cfg(not(windows))]
fn hold(folder: &Path) -> Result<Held, Folder> {
    let about = fs::symlink_metadata(folder).map_err(|error| missing_or_unreadable(&error))?;
    folder_or_link(&about)?;
    Ok(Held {})
}

fn missing_or_unreadable(error: &io::Error) -> Folder {
    if error.kind() == io::ErrorKind::NotFound {
        Folder::Removed
    } else {
        Folder::Unreadable
    }
}

fn folder_or_link(about: &fs::Metadata) -> Result<(), Folder> {
    if is_link(about) {
        Err(Folder::Link)
    } else if about.is_dir() {
        Ok(())
    } else {
        Err(Folder::Unreadable)
    }
}

/// What is in `folder` now: Sobreiro's regular files, and whether there is anything else.
fn list(folder: &Path) -> io::Result<(Vec<String>, bool)> {
    let mut ours = Vec::new();
    let mut others = false;
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let about = match fs::symlink_metadata(entry.path()) {
            Ok(about) => Some(about),
            // It went meanwhile.
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(_) => None,
        };
        let file = about.is_none_or(|about| about.is_file() && !is_link(&about));
        match entry.file_name().into_string() {
            Ok(name) if file && is_ours(&name) => ours.push(name),
            _ => others = true,
        }
    }
    Ok((ours, others))
}

/// Deletes Sobreiro's files in `folder` once, and gives what is there after.
fn clear(folder: &Path) -> Result<(Vec<String>, bool), Folder> {
    let _held = hold(folder)?;
    let (ours, _) = list(folder).map_err(|_| Folder::Unreadable)?;
    for name in ours {
        let _ = fs::remove_file(folder.join(name));
    }
    list(folder).map_err(|_| Folder::Unreadable)
}

/// Deletes Sobreiro's files in `folder`, then the folder when it is empty. Never goes into a
/// folder inside it and never follows a link. The folder is held and listed anew on each pass,
/// as a bridge still running may write a file again; what is in use is tried again. All of it
/// goes on for `wait` at most.
pub fn delete_data(folder: &Path, wait: Duration) -> Deletion {
    let end = Instant::now() + wait;
    // What the pass before left.
    let mut before: Option<Vec<String>> = None;
    loop {
        let last = Instant::now() >= end;
        let (left, others) = match clear(folder) {
            Ok(after) => after,
            // Another program may have the folder open for itself just now.
            Err(Folder::Unreadable) if !last => {
                std::thread::sleep(DELETE_RETRY);
                continue;
            }
            Err(state) => {
                return match before {
                    Some(left) if state != Folder::Removed => Deletion {
                        left,
                        folder: Folder::NotRemoved,
                    },
                    _ => Deletion::untouched(state),
                };
            }
        };
        // `remove_dir` removes an empty folder only, and of a link the link only.
        if left.is_empty() && !others && fs::remove_dir(folder).is_ok() {
            return Deletion::untouched(Folder::Removed);
        }
        if last || (left.is_empty() && others) {
            let folder = if others {
                Folder::HoldsOtherFiles
            } else {
                Folder::NotRemoved
            };
            return Deletion { left, folder };
        }
        before = Some(left);
        std::thread::sleep(DELETE_RETRY);
    }
}

/// True when the status line in `settings_text` names a Sobreiro bridge, in whatever way and
/// wherever it lies: every bridge reads and writes this data folder, and the user's own status
/// line behind it is in `config.json`. An error when the text cannot be read.
pub fn names_a_bridge(settings_text: &str) -> Result<bool, SettingsError> {
    let command = command_or_error(read_status_line(settings_text)?)?;
    Ok(is_bridge(command.as_deref()))
}

/// What the box that asks says. `status_line_after` is there when the status line is to be put
/// back: the `statusLine` it gets, none when it is removed.
pub fn question(
    status_line_after: Option<Option<&str>>,
    auto_start: bool,
    folder: &Path,
) -> String {
    let mut paragraphs = vec!["Remove Sobreiro from this PC?".to_string()];
    if let Some(after) = status_line_after {
        let after = after.map_or("removed", str::trim);
        paragraphs.push(format!(
            "Claude Code's status line is put back as it was.\nstatusLine after: {after}"
        ));
    }
    if auto_start {
        paragraphs.push("Start with Windows is turned off.".to_string());
    }
    paragraphs.push(format!(
        "Sobreiro's settings, figures and log are deleted from {}.",
        folder.display()
    ));
    paragraphs.push(
        "Claude Code's settings backups stay, and so does Sobreiro.exe, which you delete yourself."
            .to_string(),
    );
    paragraphs.join("\n\n")
}

/// What became of Start with Windows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AutoStart {
    /// It was not on for this exe.
    WasOff,
    TurnedOff,
    /// It could not be turned off, and why.
    Failed(String),
}

/// What the box after says. `status_line` is there when the status line was put back: the
/// backup made, when there was a file to back up.
pub fn closing(
    status_line: Option<Option<&Path>>,
    auto_start: &AutoStart,
    deletion: &Deletion,
    folder: &Path,
) -> String {
    let clean = !matches!(auto_start, AutoStart::Failed(_))
        && deletion.folder == Folder::Removed
        && deletion.left.is_empty();
    let head = if clean {
        "Sobreiro is removed."
    } else {
        "Sobreiro is removed, apart from what is said below."
    };
    let mut paragraphs = vec![format!(
        "{head} Delete Sobreiro.exe to finish: Explorer shows it next."
    )];
    if let Some(backup) = status_line {
        let mut text = "Claude Code's status line is back as it was.".to_string();
        if let Some(backup) = backup {
            text.push_str(&format!("\nBackup: {}", backup.display()));
        }
        paragraphs.push(text);
    }
    match auto_start {
        AutoStart::WasOff => {}
        AutoStart::TurnedOff => paragraphs.push("Start with Windows is off.".to_string()),
        AutoStart::Failed(reason) => paragraphs.push(format!(
            "Start with Windows could not be turned off: {reason}"
        )),
    }
    if !deletion.left.is_empty() {
        paragraphs.push(format!(
            "These files could not be deleted: {}.",
            deletion.left.join(", ")
        ));
    }
    let folder = folder.display();
    paragraphs.push(match deletion.folder {
        Folder::Removed => format!("Sobreiro's files and the folder {folder} are deleted."),
        Folder::HoldsOtherFiles => {
            format!("The folder {folder} was kept because it holds other files.")
        }
        Folder::NotRemoved => format!("The folder {folder} could not be removed."),
        Folder::Link => format!("{folder} is a link, so nothing in it was deleted."),
        Folder::Unreadable => format!("{folder} could not be read, so nothing in it was deleted."),
        Folder::StillSaving => {
            format!("Sobreiro was still saving, so nothing in {folder} was deleted.")
        }
    });
    paragraphs.join("\n\n")
}

/// What the error box says when the status line could not be put back.
pub fn not_disconnected(reason: &str) -> String {
    format!("{reason}\n\nSobreiro was not removed, and nothing was deleted.")
}

/// What the error box says when the status line was put back and the removal stopped there.
pub fn disconnected_only(reason: &str) -> String {
    format!(
        "{reason}\n\nClaude Code's status line was put back, but Sobreiro was not removed and \
         nothing was deleted."
    )
}

/// What the error box says when the status line runs a bridge that Remove Sobreiro does not
/// disconnect itself.
pub fn still_connected(settings: &Path) -> String {
    format!(
        "Claude Code's status line still runs a Sobreiro bridge, which needs Sobreiro's files, so \
         nothing was deleted.\n\n\
         Choose Disconnect from Claude Code in the menu, or take it out of statusLine in {}. \
         Then choose Remove Sobreiro again.",
        settings.display()
    )
}
