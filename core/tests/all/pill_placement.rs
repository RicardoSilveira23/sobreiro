//! Ported from `tests/Sobreiro.Tests/PillPlacementTests.cs`. The last two tests are new.
use sobreiro_core::display::flyout_placement::PixelRect;
use sobreiro_core::taskbar::pill_placement::{PillHidden, PillPlace, place};
use sobreiro_core::taskbar::taskbar_layout::TaskbarAnchors;

const MONITOR: PixelRect = rect(0, 0, 2560, 1440);
const AT_100: TaskbarAnchors = anchors(2314, 1589, 0, 48);

const fn rect(left: i32, top: i32, right: i32, bottom: i32) -> PixelRect {
    PixelRect {
        left,
        top,
        right,
        bottom,
    }
}

const fn anchors(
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

fn shown(x: i32, y: i32, band_top: i32) -> PillPlace {
    PillPlace {
        x,
        y,
        hidden: None,
        band_top,
    }
}

#[test]
fn places_left_of_the_tray_at_100_percent() {
    assert_eq!(
        place(MONITOR, rect(0, 1392, 2560, 1440), Some(AT_100), 88, 38, 4),
        shown(2222, 1397, 1392)
    );
}

#[test]
fn places_left_of_the_tray_at_125_percent() {
    assert_eq!(
        place(
            MONITOR,
            rect(0, 1380, 2560, 1440),
            Some(anchors(2253, 1693, 0, 60)),
            110,
            47,
            5
        ),
        shown(2138, 1386, 1380)
    );
}

#[test]
fn places_on_a_monitor_not_at_the_origin() {
    assert_eq!(
        place(
            rect(-2560, 0, 0, 1440),
            rect(-2560, 1392, 0, 1440),
            Some(AT_100),
            88,
            38,
            4
        ),
        shown(-338, 1397, 1392)
    );
}

#[test]
fn no_anchors_hides() {
    assert_eq!(
        place(MONITOR, rect(0, 1392, 2560, 1440), None, 88, 38, 4).hidden,
        Some(PillHidden::NoAnchors)
    );
}

#[test]
fn a_taskbar_partly_off_the_monitor_hides() {
    // sliding away, then auto-hidden
    for top in [1404, 1438] {
        assert_eq!(
            place(
                MONITOR,
                rect(0, top, 2560, top + 48),
                Some(AT_100),
                88,
                38,
                4
            )
            .hidden,
            Some(PillHidden::OffScreen),
            "top {top}"
        );
    }
}

#[test]
fn hides_when_the_pill_is_taller_than_the_band() {
    assert_eq!(
        place(MONITOR, rect(0, 1392, 2560, 1440), Some(AT_100), 88, 50, 4).hidden,
        Some(PillHidden::NoRoom)
    );
}

#[test]
fn hides_when_it_would_cover_the_app_buttons() {
    let anchors = TaskbarAnchors {
        buttons_right: 2230,
        ..AT_100
    };
    assert_eq!(
        place(MONITOR, rect(0, 1392, 2560, 1440), Some(anchors), 88, 38, 4).hidden,
        Some(PillHidden::NoRoom)
    );
}

#[test]
fn just_enough_room_shows() {
    // x 2222 == buttons 2218 + gap 4
    let anchors = TaskbarAnchors {
        buttons_right: 2218,
        ..AT_100
    };
    assert!(place(MONITOR, rect(0, 1392, 2560, 1440), Some(anchors), 88, 38, 4).is_shown());
}

#[test]
fn a_taskbar_at_the_top_hides() {
    let anchors = TaskbarAnchors {
        band_top: 0,
        band_bottom: 48,
        ..AT_100
    };
    assert_eq!(
        place(MONITOR, rect(0, 0, 2560, 48), Some(anchors), 88, 38, 4).hidden,
        Some(PillHidden::NotAtBottom)
    );
}

#[test]
fn a_taskbar_on_the_side_hides() {
    assert_eq!(
        place(MONITOR, rect(2512, 0, 2560, 1440), Some(AT_100), 88, 38, 4).hidden,
        Some(PillHidden::NotAtBottom)
    );
}

#[test]
fn a_hidden_pill_has_no_place() {
    let hidden = place(MONITOR, rect(0, 1392, 2560, 1440), Some(AT_100), 88, 50, 4);
    assert_eq!((hidden.x, hidden.y, hidden.band_top), (0, 0, 0));
    assert!(!hidden.is_shown());
}

#[test]
fn a_width_whose_sum_wraps_around_an_i32_is_placed_as_the_csharp_would() {
    // 2314 - 4 - i32::MIN wraps to a large negative x: the pill is left of the app buttons.
    assert_eq!(
        place(
            MONITOR,
            rect(0, 1392, 2560, 1440),
            Some(AT_100),
            i32::MIN,
            38,
            4
        )
        .hidden,
        Some(PillHidden::NoRoom)
    );
}

const BAR: PixelRect = rect(0, 1392, 2560, 1440);

#[test]
fn a_taskbar_whose_top_is_the_middle_of_the_monitor_is_at_the_bottom() {
    // The pill is as high as the band, so it fills it.
    assert_eq!(
        place(
            MONITOR,
            rect(0, 720, 2560, 768),
            Some(anchors(2314, 1589, 0, 48)),
            88,
            48,
            4
        ),
        shown(2222, 720, 720)
    );
}

#[test]
fn a_pill_filling_a_band_that_ends_at_the_monitor_bottom_is_placed() {
    assert_eq!(
        place(MONITOR, BAR, Some(anchors(2314, 1589, 0, 48)), 88, 48, 4),
        shown(2222, 1392, 1392)
    );
}

#[test]
fn a_pill_higher_than_the_band_hides() {
    assert_eq!(
        place(MONITOR, BAR, Some(anchors(2314, 1589, 0, 48)), 88, 49, 4).hidden,
        Some(PillHidden::NoRoom)
    );
}

#[test]
fn a_pill_at_the_left_edge_of_the_monitor_is_placed() {
    assert_eq!(
        place(MONITOR, BAR, Some(anchors(88, 0, 0, 48)), 88, 38, 0),
        shown(0, 1397, 1392)
    );
}

#[test]
fn a_pill_ending_at_the_right_edge_of_the_monitor_is_placed() {
    assert_eq!(
        place(MONITOR, BAR, Some(anchors(2560, 100, 0, 48)), 88, 38, 0),
        shown(2472, 1397, 1392)
    );
}

#[test]
fn a_pill_left_of_the_monitor_is_off_screen() {
    // Only x is out: the taskbar rectangle starts 100 pixels left of the monitor.
    assert_eq!(
        place(
            MONITOR,
            rect(-100, 1392, 2460, 1440),
            Some(anchors(100, 0, 0, 48)),
            88,
            38,
            0
        )
        .hidden,
        Some(PillHidden::OffScreen)
    );
}

#[test]
fn a_pill_right_of_the_monitor_is_off_screen() {
    // Only the right end is out: the tray starts beyond the monitor.
    assert_eq!(
        place(MONITOR, BAR, Some(anchors(2600, 100, 0, 48)), 88, 38, 0).hidden,
        Some(PillHidden::OffScreen)
    );
}

#[test]
fn a_pill_above_the_monitor_is_off_screen() {
    // A band above the taskbar's top, by a negative offset, puts y at -77.
    assert_eq!(
        place(
            MONITOR,
            BAR,
            Some(anchors(2314, 1589, -1500, -1400)),
            88,
            38,
            4
        )
        .hidden,
        Some(PillHidden::OffScreen)
    );
}

#[test]
fn a_pill_at_the_top_edge_of_the_monitor_is_placed() {
    // y is exactly 0: 1392 - 1423 + (100 - 38) / 2.
    assert_eq!(
        place(
            MONITOR,
            BAR,
            Some(anchors(2314, 1589, -1423, -1323)),
            88,
            38,
            4
        ),
        shown(2222, 0, -31)
    );
}
