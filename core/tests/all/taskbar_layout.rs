//! Ported from `tests/Sobreiro.Tests/TaskbarLayoutTests.cs`, with tests of its own since.
use sobreiro_core::display::flyout_placement::PixelRect;
use sobreiro_core::taskbar::taskbar_layout::{
    Element, FRAME_CLASS, MissingPart, TaskbarAnchors, anchors, anchors_from_tree,
};

const BAR: PixelRect = rect(0, 1392, 2560, 1440);
const EXPLORER: u32 = 4556;
const OWN: u32 = 444;

const fn rect(left: i32, top: i32, right: i32, bottom: i32) -> PixelRect {
    PixelRect {
        left,
        top,
        right,
        bottom,
    }
}

const fn expected(
    tray_left: i32,
    buttons_right: i32,
    band_top: i32,
    band_bottom: i32,
) -> TaskbarAnchors {
    TaskbarAnchors {
        tray_left,
        buttons_right,
        band_top,
        band_bottom,
    }
}

#[test]
fn anchors_from_the_spike() {
    let items = [
        (
            "SystemTray.NormalButton",
            rect(2314, 1392, 2346, 1440),
            EXPLORER,
        ),
        (
            "SystemTray.OmniButton",
            rect(2474, 1392, 2544, 1440),
            EXPLORER,
        ),
        (
            "Taskbar.TaskbarFrameAutomationPeer",
            rect(0, 1392, 2560, 1440),
            EXPLORER,
        ),
    ];
    let buttons = [rect(972, 1392, 1017, 1440), rect(1545, 1392, 1589, 1440)];
    assert_eq!(
        anchors(BAR, items, buttons, OWN),
        Ok(expected(2314, 1589, 0, 48))
    );
}

#[test]
fn anchors_without_tray_items_names_the_tray() {
    assert_eq!(
        anchors(
            BAR,
            [("Taskbar.TaskbarFrameAutomationPeer", BAR, EXPLORER)],
            [],
            OWN
        ),
        Err(MissingPart::Tray)
    );
}

#[test]
fn empty_tray_items_are_skipped() {
    assert_eq!(
        anchors(
            BAR,
            [(
                "SystemTray.NormalButton",
                rect(2314, 1392, 2314, 1440),
                EXPLORER
            )],
            [],
            OWN
        ),
        Err(MissingPart::Tray)
    );
}

#[test]
fn no_buttons_means_the_taskbars_left_edge() {
    let found = anchors(
        BAR,
        [(
            "SystemTray.OmniButton",
            rect(2474, 1392, 2544, 1440),
            EXPLORER,
        )],
        [],
        OWN,
    );
    assert_eq!(found.unwrap().buttons_right, 0);
}

#[test]
fn anchors_are_offsets_from_the_taskbar() {
    assert_eq!(
        anchors(
            rect(2000, 1392, 4560, 1440),
            [(
                "SystemTray.NormalButton",
                rect(2314, 1392, 2346, 1440),
                EXPLORER
            )],
            [rect(2050, 1392, 2089, 1440)],
            OWN
        ),
        Ok(expected(314, 89, 0, 48))
    );
}

#[test]
fn an_unknown_item_left_of_the_tray_is_an_obstacle() {
    let found = anchors(
        BAR,
        [
            (
                "SystemTray.NormalButton",
                rect(2314, 1392, 2346, 1440),
                EXPLORER,
            ),
            ("ToggleButton", rect(2200, 1392, 2250, 1440), EXPLORER),
        ],
        [rect(972, 1392, 1017, 1440)],
        OWN,
    );
    assert_eq!(found.unwrap().buttons_right, 2250);
}

#[test]
fn a_pane_spanning_the_whole_taskbar_is_not_an_obstacle() {
    let found = anchors(
        BAR,
        [
            (
                "SystemTray.NormalButton",
                rect(2314, 1392, 2346, 1440),
                EXPLORER,
            ),
            ("Windows.UI.Input.InputSite.WindowClass", BAR, EXPLORER),
        ],
        [rect(972, 1392, 1017, 1440)],
        OWN,
    );
    assert_eq!(found.unwrap().buttons_right, 1017);
}

#[test]
fn own_windows_are_not_obstacles() {
    let found = anchors(
        BAR,
        [
            (
                "SystemTray.NormalButton",
                rect(2314, 1392, 2346, 1440),
                EXPLORER,
            ),
            ("Window", rect(2200, 1392, 2300, 1440), OWN),
        ],
        [rect(972, 1392, 1017, 1440)],
        OWN,
    );
    assert_eq!(found.unwrap().buttons_right, 1017);
}

#[test]
fn an_own_tray_item_is_not_a_tray_item() {
    assert_eq!(
        anchors(
            BAR,
            [("SystemTray.NormalButton", rect(2314, 1392, 2346, 1440), OWN)],
            [],
            OWN
        ),
        Err(MissingPart::Band)
    );
}

#[test]
fn offsets_wrap_around_at_the_ends_of_an_i32() {
    // The taskbar's left is as far left as an i32 goes: 2314 - i32::MIN wraps to i32::MIN + 2314.
    let bar = rect(i32::MIN, 1392, 2560, 1440);
    let found = anchors(
        bar,
        [(
            "SystemTray.NormalButton",
            rect(2314, 1392, 2346, 1440),
            EXPLORER,
        )],
        [rect(0, 1392, 100, 1440)],
        OWN,
    );
    let found = found.unwrap();
    assert_eq!(found.tray_left, i32::MIN.wrapping_add(2314));
    // 100 - i32::MIN wraps to a negative offset, which the 0 of "no buttons" outranks.
    assert_eq!(found.buttons_right, 0);
    assert_eq!((found.band_top, found.band_bottom), (0, 48));
}

fn element(class_name: &str, rect: PixelRect, process_id: u32, children: Vec<Element>) -> Element {
    Element {
        class_name: class_name.to_string(),
        rect,
        process_id,
        children,
    }
}

fn leaf(class_name: &str, rect: PixelRect) -> Element {
    element(class_name, rect, EXPLORER, Vec::new())
}

/// The control view of a 2560x1440 taskbar at 100% after the 2026-12 security update (build
/// 26300.10251): the tray buttons are children of the frame, after Start and the task buttons.
fn after_the_update(frame_extra: Vec<Element>) -> Vec<Element> {
    let mut frame_children = vec![
        leaf("ToggleButton", rect(994, 1392, 1039, 1440)),
        leaf("ToggleButton", rect(1039, 1392, 1083, 1440)),
    ];
    for i in 0..11 {
        let left = 1083 + 44 * i;
        frame_children.push(leaf(
            "Taskbar.TaskListButtonAutomationPeer",
            rect(left, 1392, left + 44, 1440),
        ));
    }
    frame_children.extend([
        leaf("SystemTray.NormalButton", rect(2378, 1392, 2410, 1440)),
        leaf("SystemTray.AccentButton", rect(2414, 1392, 2438, 1440)),
        leaf("SystemTray.OmniButtonRight", rect(2442, 1392, 2466, 1440)),
        leaf("SystemTray.OmniButton", rect(2474, 1392, 2544, 1440)),
        leaf("SystemTray.ShowDesktopButton", rect(2548, 1392, 2560, 1440)),
    ]);
    frame_children.extend(frame_extra);
    vec![
        element(
            "Windows.UI.Input.InputSite.WindowClass",
            BAR,
            EXPLORER,
            vec![element(FRAME_CLASS, BAR, EXPLORER, frame_children)],
        ),
        leaf("TrayNotifyWnd", rect(2378, 1392, 2560, 1440)),
        element(
            "ReBarWindow32",
            rect(1039, 1392, 1391, 1440),
            EXPLORER,
            vec![leaf("MSTaskSwWClass", rect(1039, 1392, 1391, 1440))],
        ),
    ]
}

#[test]
fn tray_buttons_inside_the_frame_are_the_tray_not_task_buttons() {
    assert_eq!(
        anchors_from_tree(BAR, &after_the_update(Vec::new()), OWN),
        Ok(expected(2378, 1567, 0, 48))
    );
}

#[test]
fn own_windows_inside_the_frame_are_ignored() {
    let pill = element("Window", rect(2196, 1392, 2370, 1440), OWN, Vec::new());
    assert_eq!(
        anchors_from_tree(BAR, &after_the_update(vec![pill]), OWN),
        Ok(expected(2378, 1567, 0, 48))
    );
}

#[test]
fn tray_buttons_beside_the_frame_still_give_the_spike_anchors() {
    let tree = vec![element(
        "Windows.UI.Input.InputSite.WindowClass",
        BAR,
        EXPLORER,
        vec![
            leaf("SystemTray.NormalButton", rect(2314, 1392, 2346, 1440)),
            leaf("SystemTray.OmniButton", rect(2474, 1392, 2544, 1440)),
            element(
                FRAME_CLASS,
                BAR,
                EXPLORER,
                vec![
                    leaf("ToggleButton", rect(972, 1392, 1017, 1440)),
                    leaf(
                        "Taskbar.TaskListButtonAutomationPeer",
                        rect(1545, 1392, 1589, 1440),
                    ),
                ],
            ),
        ],
    )];
    assert_eq!(
        anchors_from_tree(BAR, &tree, OWN),
        Ok(expected(2314, 1589, 0, 48))
    );
}

#[test]
fn a_taskbar_with_nothing_in_it_is_missing_its_band() {
    assert_eq!(anchors_from_tree(BAR, &[], OWN), Err(MissingPart::Band));
    assert_eq!(
        anchors_from_tree(BAR, &[leaf("Pane", BAR)], OWN),
        Err(MissingPart::Band)
    );
    assert_eq!(anchors(BAR, [], [], OWN), Err(MissingPart::Band));
}

#[test]
fn a_taskbar_without_its_frame_is_missing_its_buttons() {
    let tree = vec![element(
        "Windows.UI.Input.InputSite.WindowClass",
        BAR,
        EXPLORER,
        vec![leaf("Pane", rect(0, 1392, 100, 1440))],
    )];
    assert_eq!(
        anchors_from_tree(BAR, &tree, OWN),
        Err(MissingPart::Buttons)
    );
}

#[test]
fn a_frame_without_tray_items_is_missing_its_tray() {
    let tree = vec![element(
        "Windows.UI.Input.InputSite.WindowClass",
        BAR,
        EXPLORER,
        vec![element(
            FRAME_CLASS,
            BAR,
            EXPLORER,
            vec![leaf("ToggleButton", rect(994, 1392, 1039, 1440))],
        )],
    )];
    assert_eq!(anchors_from_tree(BAR, &tree, OWN), Err(MissingPart::Tray));
}

#[test]
fn the_part_is_a_fixed_word() {
    assert_eq!(MissingPart::Band.word(), "band");
    assert_eq!(MissingPart::Buttons.word(), "buttons");
    assert_eq!(MissingPart::Tray.word(), "tray");
}

#[test]
fn a_tray_item_with_no_height_is_ignored() {
    let items = [(
        "SystemTray.NormalButton",
        rect(2314, 1392, 2324, 1392),
        EXPLORER,
    )];
    assert_eq!(anchors(BAR, items, [], OWN), Err(MissingPart::Tray));
}
