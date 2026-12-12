//! The edges of the clock pattern: specials that end the pattern or come twice in a row.
use chrono::NaiveTime;

use crate::clock;

fn at_1420(pattern: &str) -> String {
    let time = NaiveTime::from_hms_opt(14, 20, 0).unwrap();
    clock(pattern, "AM", "PM").format(time)
}

#[test]
fn a_trailing_backslash_is_copied() {
    assert_eq!(at_1420("H:mm\\"), "14:20\\");
}

#[test]
fn a_lone_percent_is_copied() {
    assert_eq!(at_1420("%"), "%");
}

#[test]
fn a_doubled_percent_is_copied_twice() {
    assert_eq!(at_1420("%%"), "%%");
}
