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

pub const TRAY_CLASS_PREFIX: &str = "SystemTray.";

fn is_tray(class_name: &str) -> bool {
    class_name.starts_with(TRAY_CLASS_PREFIX)
}

fn has_area(rect: PixelRect) -> bool {
    rect.width() > 0 && rect.height() > 0
}

/// Turns UI Automation rectangles into anchors. `items` are the children of the taskbar's
/// InputSite pane and the tray buttons among the frame's (class name, rectangle, process id),
/// `buttons` the other children of Taskbar.TaskbarFrameAutomationPeer. Items of `own_process_id` are ignored. None when there are
/// no tray items.
pub fn anchors<'a>(
    taskbar: PixelRect,
    items: impl IntoIterator<Item = (&'a str, PixelRect, u32)>,
    buttons: impl IntoIterator<Item = PixelRect>,
    own_process_id: u32,
) -> Option<TaskbarAnchors> {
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
    let tray_left = tray.iter().map(|r| r.left).reduce(min)?;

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
    Some(TaskbarAnchors {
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
/// beside the frame. A frame child of `own_process_id` is neither.
pub fn anchors_from_tree(
    taskbar: PixelRect,
    level1: &[Element],
    own_process_id: u32,
) -> Option<TaskbarAnchors> {
    let mut items: Vec<(&str, PixelRect, u32)> = Vec::new();
    let mut buttons: Vec<PixelRect> = Vec::new();
    for child in level1.iter().flat_map(|parent| &parent.children) {
        items.push((&child.class_name, child.rect, child.process_id));
        if child.class_name != FRAME_CLASS {
            continue;
        }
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
    anchors(taskbar, items, buttons, own_process_id)
}
