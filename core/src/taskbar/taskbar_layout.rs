//! Turns the rectangles UI Automation gives into the anchors the pill is placed by. Sums and
//! differences wrap around at the ends of an `i32`, as the C# of 1.x does.
use std::cmp::{max, min};

use crate::display::flyout_placement::PixelRect;

/// Offsets in physical pixels from the taskbar window's left (`tray_left`, `buttons_right`) and
/// top (`band_top`, `band_bottom`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TaskbarAnchors {
    pub tray_left: i32,
    pub buttons_right: i32,
    pub band_top: i32,
    pub band_bottom: i32,
}

/// The part of the taskbar the probe did not find, so the pill has no anchors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissingPart {
    /// Nothing at all was read from the taskbar: its band is not there.
    Band,
    /// The frame that holds the task buttons was not found.
    Buttons,
    /// The frame was found, or items were, but none of them is a tray icon.
    Tray,
}

impl MissingPart {
    /// The fixed word the log carries for this part. Never text read from UI Automation.
    pub fn word(self) -> &'static str {
        match self {
            MissingPart::Band => "band",
            MissingPart::Buttons => "buttons",
            MissingPart::Tray => "tray",
        }
    }
}

pub const TRAY_CLASS_PREFIX: &str = "SystemTray.";

fn is_tray(class_name: &str) -> bool {
    class_name.starts_with(TRAY_CLASS_PREFIX)
}

fn has_area(rect: PixelRect) -> bool {
    rect.width() > 0 && rect.height() > 0
}

/// Turns UI Automation rectangles into anchors. `items` are the children of the taskbar's
/// InputSite pane and the tray buttons among the frame's (class name, rectangle, process id),
/// `buttons` the other children of Taskbar.TaskbarFrameAutomationPeer. Items of `own_process_id` are ignored. Err when there
/// are no tray items: [`MissingPart::Band`] when there are no items and no buttons, else
/// [`MissingPart::Tray`].
pub fn anchors<'a>(
    taskbar: PixelRect,
    items: impl IntoIterator<Item = (&'a str, PixelRect, u32)>,
    buttons: impl IntoIterator<Item = PixelRect>,
    own_process_id: u32,
) -> Result<TaskbarAnchors, MissingPart> {
    // Our own windows (the pill, which the taskbar owns, so UI Automation lists it) are never
    // tray items or obstacles.
    let all: Vec<(&str, PixelRect)> = items
        .into_iter()
        .filter(|(_, _, process_id)| *process_id != own_process_id)
        .map(|(class_name, rect, _)| (class_name, rect))
        .collect();
    let tray: Vec<PixelRect> = all
        .iter()
        .filter(|(class_name, rect)| is_tray(class_name) && has_area(*rect))
        .map(|(_, rect)| *rect)
        .collect();
    let buttons: Vec<PixelRect> = buttons.into_iter().collect();
    let Some(tray_left) = tray.iter().map(|r| r.left).reduce(min) else {
        return Err(if all.is_empty() && buttons.is_empty() {
            MissingPart::Band
        } else {
            MissingPart::Tray
        });
    };

    let mut buttons_right = 0;
    for b in buttons {
        if has_area(b) {
            buttons_right = max(buttons_right, b.right.wrapping_sub(taskbar.left));
        }
    }

    // Other items (a Widgets button, an input indicator) left of the tray are obstacles too;
    // panes that reach past the tray's left edge (the whole-taskbar InputSite, the tray's own
    // pane) are not.
    for (class_name, rect) in &all {
        if !is_tray(class_name) && has_area(*rect) && rect.right <= tray_left {
            buttons_right = max(buttons_right, rect.right.wrapping_sub(taskbar.left));
        }
    }

    let band_top = tray.iter().map(|r| r.top).fold(i32::MAX, min);
    let band_bottom = tray.iter().map(|r| r.bottom).fold(i32::MIN, max);
    Ok(TaskbarAnchors {
        tray_left: tray_left.wrapping_sub(taskbar.left),
        buttons_right,
        band_top: band_top.wrapping_sub(taskbar.top),
        band_bottom: band_bottom.wrapping_sub(taskbar.top),
    })
}

/// The class of the element whose children are the task buttons and, since the 2026-12 security
/// update, the tray buttons.
pub const FRAME_CLASS: &str = "Taskbar.TaskbarFrameAutomationPeer";

/// An element of the taskbar's UI Automation tree (its control view), as the probe reads it: its
/// class name, rectangle, process id, and the children it was read with (none when they were not
/// read).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element {
    pub class_name: String,
    pub rect: PixelRect,
    pub process_id: u32,
    pub children: Vec<Element>,
}

/// Anchors from the taskbar's tree: `level1` are the children of the taskbar's element, each read
/// with its own children. Those children are the items, and the frame's children are the task
/// buttons, except its tray buttons, which are items: since the 2026-12 security update (build
/// 26300.10251) the tray buttons are inside the frame, after Start and the task buttons, not
/// beside the frame. A frame child of `own_process_id` is neither. Err names the part that was
/// not found: the band when the taskbar has no children, the buttons when it has no frame, else
/// the tray.
pub fn anchors_from_tree(
    taskbar: PixelRect,
    level1: &[Element],
    own_process_id: u32,
) -> Result<TaskbarAnchors, MissingPart> {
    let mut items: Vec<(&str, PixelRect, u32)> = Vec::new();
    let mut buttons: Vec<PixelRect> = Vec::new();
    let mut frame_found = false;
    for child in level1.iter().flat_map(|parent| &parent.children) {
        items.push((&child.class_name, child.rect, child.process_id));
        if child.class_name != FRAME_CLASS {
            continue;
        }
        frame_found = true;
        for button in &child.children {
            if button.process_id == own_process_id {
                continue;
            }
            if is_tray(&button.class_name) {
                items.push((&button.class_name, button.rect, button.process_id));
            } else {
                buttons.push(button.rect);
            }
        }
    }
    anchors(taskbar, items, buttons, own_process_id).map_err(|_| {
        if level1.iter().all(|parent| parent.children.is_empty()) {
            MissingPart::Band
        } else if !frame_found {
            MissingPart::Buttons
        } else {
            MissingPart::Tray
        }
    })
}
