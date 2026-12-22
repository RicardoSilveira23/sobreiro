//! The flyout's card, drawn by `Sobreiro.exe --flyout-pictures`: each state at the size 1.1's card
//! has, in the colours Core gives, with a row's label, figure and unit on one baseline and a far
//! runs-out badge's resets-in text on a line of its own.
// A test fails by panicking, in the helpers below as in the tests themselves.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sobreiro_core::colours::bar_colour::pick;
use sobreiro_core::colours::{BarColourOption, NightPalette, Rgb, WINDOWS_BLUE};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

const EXE: &str = env!("CARGO_BIN_EXE_Sobreiro");
const SCALES: [(&str, f32); 3] = [("1", 1.0), ("1.5", 1.5), ("2", 2.0)];
const STATES: [&str; 25] = [
    "claude-only",
    "copilot-only",
    "both",
    "with-spend",
    "no-reading",
    "empty-and-full",
    "badge-on-track",
    "badge-runs-out",
    "badge-likely-used-up",
    "badge-used-up",
    "badge-not-used-yet",
    "badge-just-started",
    "badge-too-early",
    "badge-resetting",
    "far-runs-out",
    "long-footer",
    "long-note",
    "spend-no-reset",
    "copilot-note",
    "near-end",
    "week-75",
    "week-93",
    "on-track-100",
    "per-model",
    "long-model",
];
const THEMES: [(&str, bool); 2] = [("light", false), ("dark", true)];
const COLOURS: [&str; 2] = ["purple", "accent"];

/// The line of forecast words a row on track carries under its badge: 20 DIPs, the only change to
/// the card's size from 1.1.
const FORECAST: u32 = 20;

/// The card's size in DIPs for the states that 1.1 has stills of
/// (`media/stills/details/*-bars-*@1x.png`), with a forecast line for each row on track: the two
/// of Claude's limits, and Copilot's credits.
const CLAUDE_ONLY: (u32, u32) = (330, 289 + 2 * FORECAST);
const COPILOT_ONLY: (u32, u32) = (330, 219 + FORECAST);
const BOTH: (u32, u32) = (330, 452 + 3 * FORECAST);
/// Claude's two rows and a model's under them, 94 DIPs with no forecast line: it runs out.
const PER_MODEL: (u32, u32) = (330, CLAUDE_ONLY.1 + 94);
/// A row of the card is 94 DIPs tall, the first starts at 54 and its meter lies 42 under its top.
const FIRST_ROW: f32 = 54.0;

struct Picture {
    width: usize,
    height: usize,
    rgba: Vec<u8>,
}

impl Picture {
    fn pixel(&self, x: usize, y: usize) -> [u8; 3] {
        let at = (y * self.width + x) * 4;
        [self.rgba[at], self.rgba[at + 1], self.rgba[at + 2]]
    }

    /// The pixel at a point in DIPs.
    fn at(&self, scale: f32, x: f32, y: f32) -> [u8; 3] {
        self.pixel((x * scale) as usize, (y * scale) as usize)
    }

    /// Whether a pixel of the rectangle (in DIPs) is `want` within `room` on each channel.
    fn has(&self, scale: f32, x: (f32, f32), y: (f32, f32), want: Rgb, room: u8) -> bool {
        let columns = (x.0 * scale) as usize..((x.1 * scale) as usize).min(self.width);
        ((y.0 * scale) as usize..((y.1 * scale) as usize).min(self.height)).any(|row| {
            columns.clone().any(|column| {
                let [r, g, b] = self.pixel(column, row);
                r.abs_diff(want.r) <= room
                    && g.abs_diff(want.g) <= room
                    && b.abs_diff(want.b) <= room
            })
        })
    }

    /// Whether any pixel of the rectangle (in pixels) is not `ground` by more than `room`.
    fn differs(&self, x: (usize, usize), y: (usize, usize), ground: Rgb, room: u8) -> bool {
        (y.0..y.1.min(self.height)).any(|row| {
            (x.0..x.1.min(self.width)).any(|column| {
                let [r, g, b] = self.pixel(column, row);
                r.abs_diff(ground.r) > room
                    || g.abs_diff(ground.g) > room
                    || b.abs_diff(ground.b) > room
            })
        })
    }

    /// The rows of the rectangle (in DIPs) with a pixel that is not `ground`, as runs of
    /// consecutive rows: the lines of text in it.
    fn runs(&self, scale: f32, x: (f32, f32), y: (f32, f32), ground: Rgb) -> Vec<(usize, usize)> {
        let columns = ((x.0 * scale) as usize, (x.1 * scale) as usize);
        let mut runs: Vec<(usize, usize)> = Vec::new();
        for row in (y.0 * scale) as usize..((y.1 * scale) as usize).min(self.height) {
            let ink = self.differs(columns, (row, row + 1), ground, 40);
            match runs.last_mut() {
                Some(last) if ink && last.1 + 1 == row => last.1 = row,
                _ if ink => runs.push((row, row)),
                _ => {}
            }
        }
        runs
    }

    /// The row (in pixels) most glyph columns of the rectangle (in DIPs) end on, a column ending
    /// on its lowest pixel at least four fifths of the way from `ground` to `ink`: the baseline, where the flat
    /// feet of stems and serifs stand, and not the faint dip of a round glyph below it.
    fn baseline(&self, scale: f32, x: (f32, f32), y: (f32, f32), ground: Rgb, ink: Rgb) -> usize {
        let mut feet = std::collections::BTreeMap::new();
        for column in (x.0 * scale) as usize..((x.1 * scale) as usize).min(self.width) {
            let lowest = ((y.0 * scale) as usize..((y.1 * scale) as usize).min(self.height))
                .rev()
                .find(|&row| self.inked(column, row, ground, ink));
            if let Some(row) = lowest {
                *feet.entry(row).or_insert(0) += 1;
            }
        }
        feet.into_iter()
            .max_by_key(|&(row, count)| (count, row))
            .unwrap()
            .0
    }

    fn inked(&self, column: usize, row: usize, ground: Rgb, ink: Rgb) -> bool {
        let span = |a: u8, b: u8| i32::from(a).abs_diff(i32::from(b)) as i32;
        let whole = span(ground.r, ink.r) + span(ground.g, ink.g) + span(ground.b, ink.b);
        let [r, g, b] = self.pixel(column, row);
        let away = span(r, ground.r) + span(g, ground.g) + span(b, ground.b);
        away * 5 >= whole * 4
    }

    fn ink_rows(
        &self,
        scale: f32,
        x: (f32, f32),
        y: (f32, f32),
        ground: Rgb,
        ink: Rgb,
    ) -> Vec<usize> {
        let columns = (x.0 * scale) as usize..((x.1 * scale) as usize).min(self.width);
        ((y.0 * scale) as usize..((y.1 * scale) as usize).min(self.height))
            .filter(|&row| {
                columns
                    .clone()
                    .any(|column| self.inked(column, row, ground, ink))
            })
            .collect()
    }
}

fn decode(path: &Path) -> Picture {
    let decoder = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).unwrap()));
    let mut reader = decoder.read_info().unwrap();
    let mut rgba = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut rgba).unwrap();
    assert_eq!(info.color_type, png::ColorType::Rgba);
    Picture {
        width: info.width as usize,
        height: info.height as usize,
        rgba,
    }
}

fn name(state: &str, theme: &str, colour: &str, scale: &str) -> String {
    format!("flyout-{state}-{theme}-{colour}-{scale}x.png")
}

/// Runs a copy of the exe that sits alone in a new folder, with a data folder and a Claude config
/// folder of its own, and returns the folder it wrote the pictures to. Once for all the tests.
fn pictures() -> &'static Path {
    static FOLDER: OnceLock<PathBuf> = OnceLock::new();
    FOLDER.get_or_init(|| {
        let folder = fresh_folder("flyout");
        draw(&folder, &["--flyout-pictures", "pictures"]);
        let left: std::collections::BTreeSet<_> = std::fs::read_dir(&folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            left,
            std::collections::BTreeSet::from(["Sobreiro.exe".to_string(), "pictures".to_string()]),
            "the run left files beside the exe"
        );
        let written: std::collections::BTreeSet<_> = std::fs::read_dir(folder.join("pictures"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        let mut expected = std::collections::BTreeSet::new();
        for state in STATES {
            for (theme, _) in THEMES {
                for colour in COLOURS {
                    for (scale, _) in SCALES {
                        expected.insert(name(state, theme, colour, scale));
                    }
                }
            }
        }
        assert_eq!(expected.len(), STATES.len() * 2 * 2 * 3);
        assert_eq!(
            written, expected,
            "the run wrote other pictures than states x 2 x 2 x 3"
        );
        folder.join("pictures")
    })
}

fn picture(state: &str, theme: &str, colour: &str, scale: &str) -> Picture {
    decode(&pictures().join(name(state, theme, colour, scale)))
}

fn near(have: [u8; 3], want: Rgb) -> bool {
    have.iter()
        .zip([want.r, want.g, want.b])
        .all(|(a, b)| a.abs_diff(b) <= 2)
}

fn fill(colour: &str, dark: bool) -> Rgb {
    let option = if colour == "purple" {
        BarColourOption::Purple
    } else {
        BarColourOption::Accent
    };
    pick(option, (colour == "accent").then_some(&WINDOWS_BLUE), dark).colour
}

#[test]
fn each_state_is_the_size_of_1_1s_card_at_every_scale() {
    for (state, (width, height)) in [
        ("claude-only", CLAUDE_ONLY),
        ("copilot-only", COPILOT_ONLY),
        ("both", BOTH),
        ("per-model", PER_MODEL),
    ] {
        for (theme, _) in THEMES {
            for colour in COLOURS {
                for (scale, factor) in SCALES {
                    let card = picture(state, theme, colour, scale);
                    // 1.1's size times the scale, a pixel for the rounding up of a half.
                    let (w, h) = (width as f32 * factor, height as f32 * factor);
                    let label = format!("{state} {theme} {colour} {scale}x");
                    assert!(
                        (card.width as f32 - w).abs() <= 1.0,
                        "{label}: {}",
                        card.width
                    );
                    assert!(
                        (card.height as f32 - h).abs() <= 1.0,
                        "{label}: {}",
                        card.height
                    );
                }
            }
        }
    }
}

#[test]
fn the_card_carries_the_palette_s_colours() {
    for (theme, dark) in THEMES {
        let palette = NightPalette::for_dark(dark);
        for colour in COLOURS {
            for (scale, factor) in SCALES {
                let card = picture("claude-only", theme, colour, scale);
                let at = |x: f32, y: f32| card.at(factor, x, y);
                let meter = FIRST_ROW + 45.0;
                let label = format!("{theme} {colour} {scale}x");
                // The border on the middle of the top edge, the ground inside it.
                assert!(near(at(165.0, 0.4), palette.line), "border {label}");
                assert!(near(at(165.0, 8.0), palette.ground), "ground {label}");
                // Session is 15% of the meter: the bar colour to its left, the track past it.
                assert!(near(at(30.0, meter), fill(colour, dark)), "fill {label}");
                assert!(near(at(300.0, meter), palette.track), "track {label}");
                // "On track" is a 6 DIP dot in the green, where the badge's padding was, with no fill.
                let on_track =
                    palette.badge(sobreiro_core::display::limit_status::StatusKind::OnTrack);
                assert!(
                    near(at(23.0, FIRST_ROW + 69.0), on_track.fill),
                    "on track dot {label}"
                );

                // 70% of the session is the warning colour in the bar and in the badge.
                let warm = picture("badge-runs-out", theme, colour, scale);
                let at = |x: f32, y: f32| warm.at(factor, x, y);
                assert!(
                    near(at(30.0, meter), palette.warning),
                    "warning bar {label}"
                );
                // "Runs out" is outlined: the warning colour on the 1 DIP border along the badge's
                // top edge (59 under the row's top; its left edge is a curve, blurred at 1x), the
                // ground inside it where the fill was.
                assert!(
                    warm.has(
                        factor,
                        (40.0, 60.0),
                        (FIRST_ROW + 59.0, FIRST_ROW + 60.0),
                        palette.warning,
                        // The strip is the border's straight top edge, drawn in the warning
                        // colour itself at every scale.
                        12
                    ),
                    "warning badge outline {label}"
                );
                assert!(
                    near(at(23.0, FIRST_ROW + 69.0), palette.ground),
                    "no warning badge fill {label}"
                );
                let used = picture("badge-used-up", theme, colour, scale);
                assert!(
                    near(used.at(factor, 30.0, meter), palette.error),
                    "error bar {label}"
                );
            }
        }
    }
}

#[test]
fn the_label_the_figure_and_the_unit_share_a_baseline() {
    for (theme, dark) in THEMES {
        let palette = NightPalette::for_dark(dark);
        for (scale, factor) in SCALES {
            let card = picture("claude-only", theme, "purple", scale);
            let rows = (FIRST_ROW + 8.0, FIRST_ROW + 38.0);
            // "Session" and "used" have no descender; the figure's "%" and digits sit on the line.
            let label = card.baseline(factor, (19.0, 75.0), rows, palette.ground, palette.ink);
            let figure = card.baseline(factor, (215.0, 272.0), rows, palette.ground, palette.ink);
            let unit = card.baseline(factor, (278.0, 311.0), rows, palette.ground, palette.soft);
            assert_eq!(label, figure, "label and figure {theme} {scale}x");
            assert_eq!(unit, figure, "unit and figure {theme} {scale}x");
        }
    }
}

#[test]
fn the_badge_text_and_the_resets_in_text_share_a_baseline() {
    for (theme, dark) in THEMES {
        let palette = NightPalette::for_dark(dark);
        for (scale, factor) in SCALES {
            let card = picture("claude-only", theme, "purple", scale);
            let rows = (FIRST_ROW + 60.0, FIRST_ROW + 78.0);
            // "On track" is soft words on the ground, after the dot.
            let on_track = card.baseline(factor, (30.0, 80.0), rows, palette.ground, palette.soft);
            let resets = card.baseline(factor, (100.0, 210.0), rows, palette.ground, palette.soft);
            assert_eq!(
                on_track, resets,
                "badge and resets-in text {theme} {scale}x"
            );
        }
    }
}

/// The runs of blank columns (in pixels) between the words of the rectangle (in DIPs) that holds
/// `words` words, left to right: the `words - 1` widest runs between two columns with ink.
fn word_gaps(
    card: &Picture,
    scale: f32,
    x: (f32, f32),
    y: (f32, f32),
    ground: Rgb,
    words: usize,
) -> Vec<usize> {
    let rows = ((y.0 * scale) as usize, (y.1 * scale) as usize);
    let inked: Vec<usize> = ((x.0 * scale) as usize..((x.1 * scale) as usize).min(card.width))
        .filter(|&column| card.differs((column, column + 1), rows, ground, 40))
        .collect();
    // (where it starts, how wide) for each blank run between two inked columns.
    let mut gaps: Vec<(usize, usize)> = inked
        .windows(2)
        .filter(|pair| pair[1] > pair[0] + 1)
        .map(|pair| (pair[0], pair[1] - pair[0] - 1))
        .collect();
    gaps.sort_by_key(|&(at, width)| (std::cmp::Reverse(width), at));
    gaps.truncate(words - 1);
    gaps.sort();
    gaps.into_iter().map(|(_, width)| width).collect()
}

#[test]
fn on_track_and_the_resets_in_text_are_one_word_space_apart() {
    // "On track resets in 2h 21m" reads as one line of words: the space after On track is as wide
    // as the one between "resets" and "in", not a pill's gap.
    for (theme, dark) in THEMES {
        let ground = NightPalette::for_dark(dark).ground;
        for (scale, factor) in SCALES {
            let card = picture("claude-only", theme, "purple", scale);
            // From after the dot to the row's end, on the badge's line.
            let gaps = word_gaps(
                &card,
                factor,
                (29.0, 311.0),
                (FIRST_ROW + 60.0, FIRST_ROW + 78.0),
                ground,
                6,
            );
            let (after_badge, resets_in) = (gaps[1], gaps[2]);
            assert!(
                after_badge.abs_diff(resets_in) <= 1,
                "{theme} {scale}x: {after_badge} px after On track, {resets_in} px in the resets-in text ({gaps:?})"
            );
        }
    }
}

/// The first and the last column (in pixels) of the rectangle (in pixels) with a pixel that is not
/// `ground` by more than 40 on a channel.
fn ink_columns(
    card: &Picture,
    x: (usize, usize),
    y: (usize, usize),
    ground: Rgb,
) -> (usize, usize) {
    let inked: Vec<usize> = (x.0..x.1.min(card.width))
        .filter(|&column| card.differs((column, column + 1), y, ground, 40))
        .collect();
    (*inked.first().unwrap(), *inked.last().unwrap())
}

#[test]
fn the_figures_and_the_resets_in_text_are_where_1_1_puts_them() {
    // The tabular copies of the fonts put the digits' left edges within a pixel of 1.1's, where the
    // proportional ones were up to four off. 1.1's still of the same state, dark, at 100%.
    let still = decode(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../media/stills/details/both-bars-dark@1x.png"),
    );
    let card = picture("both", "dark", "purple", "1");
    // 1.1's card with a forecast line for each of the three rows.
    assert_eq!(
        (card.width, card.height),
        (still.width, still.height + 3 * FORECAST as usize)
    );
    let ground = NightPalette::for_dark(true).ground;
    // The figures' lines, with the meter's tick below them left out, each 20 DIPs lower for
    // each forecast line above it; and the first row's resets-in line, right of its badge.
    let line = FORECAST as usize;
    for (label, rows) in [
        ("session", (64, 92)),
        ("weekly", (158, 186)),
        ("copilot", (298, 326)),
    ] {
        let shift = match label {
            "session" => 0,
            "weekly" => line,
            _ => 2 * line,
        };
        let ours_rows = (rows.0 + shift, rows.1 + shift);
        let ours = ink_columns(&card, (195, 276), ours_rows, ground).0;
        let theirs = ink_columns(&still, (195, 276), rows, ground).0;
        assert!(
            ours.abs_diff(theirs) <= 1,
            "the {label} figure starts at {ours}, 1.1's at {theirs}"
        );
    }
    let ours = ink_columns(&card, (100, 270), (114, 134), ground).1;
    let theirs = ink_columns(&still, (100, 270), (114, 134), ground).1;
    // On track is the words after a 6 DIP dot (12 DIPs in), not a pill with 10 DIPs of padding on
    // each side: the badge is 8 DIPs narrower, and a word space (4 DIPs at 14) follows it in place
    // of the 8 DIP gap, so the text beside it starts 12 DIPs sooner.
    assert!(
        ours.abs_diff(theirs - 12) <= 1,
        "the resets-in text ends at {ours}, 1.1's at {theirs}, less 12"
    );
}

#[test]
fn the_colon_in_a_time_is_raised_off_the_baseline() {
    // Inter's `calt` raises a colon between digits; a colon of the tabular copy that no rule
    // matched would stand on the baseline.
    for (theme, dark) in THEMES {
        let palette = NightPalette::for_dark(dark);
        // "Runs out" is outlined: its words are the warning colour on the ground.
        let (fill, words) = (palette.ground, palette.warning);
        let card = picture("badge-runs-out", theme, "purple", "2");
        let (x, y) = ((60, 235), (228, 264));
        let baseline = card.baseline(2.0, (30.0, 118.0), (114.0, 132.0), fill, words);
        // The glyphs of the text as runs of columns with ink; the colon is the one that is the
        // least tall.
        let ink = |column: usize| card.differs((column, column + 1), y, fill, 60);
        let mut glyphs: Vec<(usize, usize)> = Vec::new();
        for column in x.0..x.1 {
            match glyphs.last_mut() {
                Some(last) if ink(column) && last.1 + 1 == column => last.1 = column,
                _ if ink(column) => glyphs.push((column, column)),
                _ => {}
            }
        }
        // The colon is the narrow glyph of two dots: two separate runs of rows with ink.
        let colon = glyphs
            .iter()
            .filter(|glyph| glyph.1 - glyph.0 <= 6)
            .filter_map(|glyph| {
                let rows: Vec<usize> = (y.0..y.1)
                    .filter(|&row| card.differs((glyph.0, glyph.1 + 1), (row, row + 1), fill, 60))
                    .collect();
                let runs = rows
                    .windows(2)
                    .filter(|pair| pair[1] != pair[0] + 1)
                    .count()
                    + 1;
                (runs == 2).then(|| (rows[0], *rows.last().unwrap()))
            })
            .next()
            .expect("a colon in the time");
        assert!(
            colon.1 + 2 <= baseline,
            "{theme}: the colon ends on row {}, the digits' baseline is row {baseline}",
            colon.1
        );
    }
}

#[test]
fn a_far_ends_badge_puts_the_resets_in_text_on_a_second_line() {
    for (theme, dark) in THEMES {
        let palette = NightPalette::for_dark(dark);
        let (soft, ground) = (palette.soft, palette.ground);
        for (scale, factor) in SCALES {
            let far = picture("far-runs-out", theme, "purple", scale);
            let near_badge = picture("copilot-only", theme, "purple", scale);
            let label = format!("{theme} {scale}x");
            // The badge's line is 59 to 79 under the row's top; its text starts at the badge's end
            // when it fits, and under the badge's left edge when it does not.
            let line = (FIRST_ROW + 60.0, FIRST_ROW + 78.0);
            let under = (FIRST_ROW + 82.0, FIRST_ROW + 100.0);
            let rows = |picture: &Picture, x, y| picture.ink_rows(factor, x, y, ground, soft).len();
            assert!(
                rows(&far, (19.0, 60.0), under) as f32 > 5.0 * factor,
                "{label}"
            );
            assert_eq!(rows(&far, (230.0, 311.0), line), 0, "{label}");
            assert!(
                rows(&near_badge, (100.0, 200.0), line) as f32 > 5.0 * factor,
                "{label}"
            );
            // A line more: 23 DIPs, the 20 of the line and its 4 of space less the 1 the badge no
            // longer drops to meet the baseline. The near badge's row is on track and carries a
            // forecast line that the far one, which runs out, has not: 20 DIPs the less.
            let more = far.height as f32 - near_badge.height as f32;
            let want = (23.0 - FORECAST as f32) * factor;
            assert!((more - want).abs() <= 1.0, "{label}: {more}");
        }
    }
}

#[test]
fn no_ink_lies_right_of_a_row_s_edge() {
    // A row ends 1 + 18 + 292 DIPs in. The border and the rounded corners are left out.
    for state in STATES {
        for (theme, dark) in THEMES {
            let ground = NightPalette::for_dark(dark).ground;
            for (scale, factor) in SCALES {
                let card = picture(state, theme, "purple", scale);
                let from = (311.0 * factor).ceil() as usize + 1;
                let to = card.width - factor.ceil() as usize - 1;
                let corner = (11.0 * factor) as usize;
                let rows = (corner, card.height - corner);
                let stray = card.differs((from, to), rows, ground, 8);
                assert!(!stray, "{state} {theme} {scale}x has ink right of the row");
            }
        }
    }
}

#[test]
fn wrapped_lines_stack_at_1_45_times_the_size() {
    for (theme, dark) in THEMES {
        let ground = NightPalette::for_dark(dark).ground;
        for (scale, factor) in SCALES {
            // The note is in 14 DIP type: four lines, 20.3 DIPs apart whatever the scale.
            let card = picture("long-note", theme, "purple", scale);
            // Under the credits row's forecast line, 20 DIPs below where 1.1 had it.
            let note = (FIRST_ROW + 104.0 + 20.0, FIRST_ROW + 190.0 + 20.0);
            let lines = card.runs(factor, (19.0, 311.0), note, ground);
            assert_eq!(lines.len(), 4, "{theme} {scale}x: {lines:?}");
            // The tops of the lines differ by a pixel with their first letter (an ascender or a
            // capital), so the pitch is read over the first line to the last: three of them.
            let pitch = (lines[3].0 as f32 - lines[0].0 as f32) / factor / 3.0;
            assert!((pitch - 20.3).abs() <= 0.5, "{theme} {scale}x: {pitch}");
            let footer = picture("long-footer", theme, "purple", scale);
            let end = footer.height as f32 / factor;
            let lines = footer.runs(factor, (19.0, 311.0), (end - 100.0, end - 12.0), ground);
            assert_eq!(lines.len(), 4, "{theme} {scale}x: {lines:?}");
        }
    }
}

#[test]
fn the_text_is_in_its_colours() {
    for (theme, dark) in THEMES {
        let palette = NightPalette::for_dark(dark);
        for (scale, factor) in SCALES {
            let card = picture("claude-only", theme, "purple", scale);
            let label = format!("{theme} {scale}x");
            let meter = FIRST_ROW + 45.0;
            let heading = ((19.0, 110.0), (19.0, 38.0));
            assert!(
                card.has(factor, heading.0, heading.1, palette.soft, 12),
                "heading {label}"
            );
            assert!(
                !card.has(factor, heading.0, heading.1, palette.ink, 12),
                "heading in ink {label}"
            );
            let session = ((19.0, 75.0), (FIRST_ROW + 12.0, FIRST_ROW + 38.0));
            assert!(
                card.has(factor, session.0, session.1, palette.ink, 12),
                "label {label}"
            );
            assert!(
                near(card.at(factor, 100.0, 53.7), palette.ink),
                "heading rule {label}"
            );
            // The tick is 28% of the way along the meter, 3 above it, in the pace grey.
            let tick = 19.0 + 292.0 * 0.28;
            let above = (meter - 5.0, meter - 3.0);
            assert!(
                card.has(factor, (tick - 3.0, tick + 3.0), above, palette.pace, 2),
                "tick {label}"
            );
            let used = picture("badge-used-up", theme, "purple", scale);
            assert!(
                near(used.at(factor, 23.0, FIRST_ROW + 69.0), palette.error),
                "error badge {label}"
            );
        }
    }
}

#[test]
fn the_pace_tick_is_2_dips_wide_at_every_scale_and_theme() {
    // Measured on the shapes pictures, along a row above the meter, where only the tick is.
    for (theme, dark) in THEMES {
        let palette = NightPalette::for_dark(dark);
        for (scale, factor) in SCALES {
            let card = decode(&shapes().join(name("claude-only", theme, "purple", scale)));
            let row = ((FIRST_ROW + 41.0) * factor) as usize;
            let width = (0..card.width)
                .filter(|column| near(card.pixel(*column, row), palette.pace))
                .count();
            assert_eq!(width, (2.0 * factor).round() as usize, "{theme} {scale}x");
        }
    }
}

#[test]
fn an_on_track_row_at_100_percent_draws_its_tick_at_the_bar_s_end() {
    // "on-track-100": the session on track to exactly 100%. The tick is the last 2 DIPs of the
    // meter, inside it, in the pace grey.
    for (theme, dark) in THEMES {
        let palette = NightPalette::for_dark(dark);
        for (scale, factor) in SCALES {
            let card = decode(&shapes().join(name("on-track-100", theme, "purple", scale)));
            let row = ((FIRST_ROW + 41.0) * factor) as usize;
            let columns: Vec<usize> = (0..card.width)
                .filter(|column| near(card.pixel(*column, row), palette.pace))
                .collect();
            let end = (311.0 * factor).round() as usize;
            let wide = (2.0 * factor).round() as usize;
            assert_eq!(columns.len(), wide, "{theme} {scale}x: {columns:?}");
            assert_eq!(
                columns.last(),
                Some(&(end - 1)),
                "{theme} {scale}x: {columns:?}"
            );
        }
    }
}

#[test]
fn a_detail_with_no_line_above_it_has_no_gap_above_it() {
    // A spend reading with no reset time has no badge and no resets-in line: its row is 93 DIPs
    // (14, the 22 line, 6 and the meter's 6 and 10, the 20 detail, 14 and the hairline), not 97.
    for (theme, _) in THEMES {
        let spend = picture("spend-no-reset", theme, "purple", "1");
        let claude = picture("claude-only", theme, "purple", "1");
        assert_eq!(spend.height, claude.height + 93, "{theme}");
    }
}

#[test]
fn a_detail_line_is_where_1_1_puts_it() {
    // 1.1's spend detail under the third row's badge line: ink on rows 329 to 342 at 1x and 658
    // to 685 at 2x (the 2x top row depends on the dollar sign's overshoot, so only its bottom is
    // held to the row). Each of the three rows now has a forecast line of 20 DIPs above it.
    let ground = NightPalette::for_dark(true).ground;
    let more = 3 * FORECAST as usize;
    for (scale, factor, top, bottom) in [
        ("1", 1.0, 329 + more, 342 + more),
        ("2", 2.0, 658 + 2 * more, 685 + 2 * more),
    ] {
        let card = picture("with-spend", "dark", "purple", scale);
        let runs = card.runs(
            factor,
            (19.0, 311.0),
            (326.0 + more as f32, 346.0 + more as f32),
            ground,
        );
        assert_eq!(runs.len(), 1, "one line at {scale}x: {runs:?}");
        let (first, last) = runs[0];
        assert!(
            first.abs_diff(top) <= if scale == "2" { 2 } else { 0 },
            "top {first} of {top} at {scale}x"
        );
        assert_eq!(last, bottom, "bottom at {scale}x");
    }
}

/// How long one drawing run may take. A debug build draws every picture in about 100 s when it
/// runs alone; a run past this is stuck, and it is stopped so that no copy outlives the test.
const DRAW_LIMIT: Duration = Duration::from_secs(600);

/// A new folder for this run under the target's temporary folder, named `<name>-<pid>`. The
/// folders of earlier runs are removed when they can be; one that a stuck copy still holds is
/// left, and does not stop this run.
fn fresh_folder(name: &str) -> PathBuf {
    let base = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let prefix = format!("{name}-");
    if let Ok(entries) = std::fs::read_dir(base) {
        for entry in entries.flatten() {
            let old = entry.file_name().to_string_lossy().into_owned();
            let earlier = old == name
                || old
                    .strip_prefix(&prefix)
                    .is_some_and(|pid| !pid.is_empty() && pid.bytes().all(|b| b.is_ascii_digit()));
            if earlier {
                let _ = std::fs::remove_dir_all(entry.path());
            }
        }
    }
    let folder = base.join(format!("{name}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// Copies the exe into `folder` and runs it there with `args`, with a data folder and a Claude
/// config folder of its own. It waits at most `DRAW_LIMIT`: a run past it is stopped, and fails.
fn draw(folder: &Path, args: &[&str]) {
    let exe = folder.join("Sobreiro.exe");
    std::fs::copy(EXE, &exe).unwrap();
    let mut child = Command::new(&exe)
        .args(args)
        .current_dir(folder)
        .env("SOBREIRO_DATA_DIR", folder.join("data"))
        .env("CLAUDE_CONFIG_DIR", folder.join("claude"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stderr = child.stderr.take().unwrap();
    let errors = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = std::io::Read::read_to_string(&mut stderr, &mut text);
        text
    });
    let end = Instant::now() + DRAW_LIMIT;
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if Instant::now() >= end {
            let _ = child.kill();
            let _ = child.wait();
            panic!("the drawing run took over {DRAW_LIMIT:?} and was stopped");
        }
        std::thread::sleep(Duration::from_millis(200));
    };
    let errors = errors.join().unwrap();
    assert!(status.success(), "{errors}");
}

/// Like `pictures()`, with `--shapes`: the card drawn with no text, in a folder of its own.
fn shapes() -> &'static Path {
    static FOLDER: OnceLock<PathBuf> = OnceLock::new();
    FOLDER.get_or_init(|| {
        let folder = fresh_folder("flyout-shapes");
        draw(&folder, &["--flyout-pictures", "pictures", "--shapes"]);
        folder.join("pictures")
    })
}

#[test]
fn a_long_model_name_stops_before_the_figure() {
    let card = picture("long-model", "light", "purple", "1");
    let palette = NightPalette::for_dark(false);
    // The model's label band: the name on the left, then the gap before "72%".
    assert!(card.differs((150, 195), (297, 312), palette.ground, 2));
    assert!(!card.differs((205, 210), (297, 312), palette.ground, 2));
}

#[test]
fn a_shapes_picture_has_no_text() {
    let palette = NightPalette::for_dark(false);
    let card = decode(&shapes().join(name("claude-only", "light", "purple", "1")));
    // The heading's band, clear of the rounded corners, is all ground where the picture with text has its title.
    assert!(!card.differs((12, 318), (2, 33), palette.ground, 2));
    let with_text = picture("claude-only", "light", "purple", "1");
    assert!(with_text.differs((12, 318), (2, 33), palette.ground, 2));
}

/// The text ink of a picture: its distance from the shapes picture `shapes` (the card with no
/// text), summed over the pixels that are opaque and have the same colour all round in the shapes
/// picture, which leaves out every shape's edges.
fn flyout_ink(picture: &Picture, shapes: &Picture) -> u64 {
    flyout_ink_in(picture, shapes, (0, picture.width), (0, picture.height))
}

/// `flyout_ink` over the pixels of the rectangle `x` by `y` alone.
fn flyout_ink_in(picture: &Picture, shapes: &Picture, x: (usize, usize), y: (usize, usize)) -> u64 {
    assert_eq!(
        (picture.width, picture.height),
        (shapes.width, shapes.height)
    );
    let rgba = |of: &Picture, x: usize, y: usize| {
        let at = (y * of.width + x) * 4;
        [
            of.rgba[at],
            of.rgba[at + 1],
            of.rgba[at + 2],
            of.rgba[at + 3],
        ]
    };
    let mut sum = 0;
    for y in y.0.max(1)..y.1.min(picture.height - 1) {
        for x in x.0.max(1)..x.1.min(picture.width - 1) {
            let ground = rgba(shapes, x, y);
            if ground[3] != 255 {
                continue;
            }
            let flat = (y - 1..=y + 1)
                .all(|row| (x - 1..=x + 1).all(|column| rgba(shapes, column, row) == ground));
            if flat {
                let have = rgba(picture, x, y);
                sum += (0..3)
                    .map(|channel| u64::from(have[channel].abs_diff(ground[channel])))
                    .sum::<u64>();
            }
        }
    }
    sum
}

/// The text ink of each state's picture, purple bar colour, per theme at 100%, 150% and 200%, as
/// (the whole card, the first row's figure line): `flyout_ink` of the card, and of the band from
/// 150 to 311 DIPs across and 8 to 38 down the row, which holds the figure and its unit. Measured
/// on the 2.3.0 card, its text drawn twice by `FlyoutPass`.
/// A state, a theme, and the card's and the figure line's ink at each scale.
type Ink = (&'static str, &'static str, [(u64, u64); 3]);

#[rustfmt::skip]
const INK: [Ink; 50] = [
    ("claude-only", "light", [(2_101_926, 428_214), (4_684_611, 970_068), (8_048_712, 1_641_006)]),
    ("claude-only", "dark", [(1_953_579, 404_829), (4_386_075, 920_616), (7_543_941, 1_557_279)]),
    ("copilot-only", "light", [(1_424_184, 393_669), (3_155_505, 891_603), (5_441_817, 1_509_633)]),
    ("copilot-only", "dark", [(1_315_743, 372_054), (2_939_703, 846_054), (5_077_860, 1_432_266)]),
    ("both", "light", [(3_359_424, 428_214), (7_467_258, 970_068), (12_859_239, 1_641_006)]),
    ("both", "dark", [(3_117_495, 404_829), (6_982_536, 920_616), (12_039_132, 1_557_279)]),
    ("with-spend", "light", [(3_212_106, 428_214), (7_167_657, 970_068), (12_300_936, 1_641_006)]),
    ("with-spend", "dark", [(2_984_067, 404_829), (6_707_085, 920_616), (11_524_281, 1_557_279)]),
    ("no-reading", "light", [(1_388_001, 77_835), (3_072_879, 173_061), (5_298_069, 297_384)]),
    ("no-reading", "dark", [(1_275_573, 71_982), (2_850_237, 161_502), (4_924_482, 278_043)]),
    ("empty-and-full", "light", [(1_988_376, 325_575), (4_425_956, 742_518), (7_638_281, 1_254_801)]),
    ("empty-and-full", "dark", [(1_855_018, 307_200), (4_154_548, 703_923), (7_175_295, 1_189_542)]),
    ("badge-on-track", "light", [(2_101_926, 428_214), (4_684_611, 970_068), (8_048_712, 1_641_006)]),
    ("badge-on-track", "dark", [(1_953_579, 404_829), (4_386_075, 920_616), (7_543_941, 1_557_279)]),
    ("badge-runs-out", "light", [(2_056_983, 418_377), (4_573_608, 953_079), (7_885_563, 1_610_508)]),
    ("badge-runs-out", "dark", [(1_896_277, 395_385), (4_248_120, 904_641), (7_327_480, 1_528_074)]),
    ("badge-likely-used-up", "light", [(2_071_469, 468_921), (4_610_544, 1_064_385), (7_939_039, 1_801_881)]),
    ("badge-likely-used-up", "dark", [(1_914_369, 443_379), (4_291_615, 1_010_235), (7_394_183, 1_709_919)]),
    ("badge-used-up", "light", [(2_079_744, 545_808), (4_646_453, 1_243_887), (7_982_627, 2_107_272)]),
    ("badge-used-up", "dark", [(1_939_180, 516_723), (4_358_977, 1_181_409), (7_493_847, 2_001_363)]),
    ("badge-not-used-yet", "light", [(1_988_229, 325_575), (4_420_518, 742_518), (7_622_415, 1_254_801)]),
    ("badge-not-used-yet", "dark", [(1_849_509, 307_200), (4_142_691, 703_923), (7_151_121, 1_189_542)]),
    ("badge-just-started", "light", [(1_952_076, 301_200), (4_340_253, 684_063), (7_477_116, 1_153_914)]),
    ("badge-just-started", "dark", [(1_815_330, 284_139), (4_066_557, 648_348), (7_013_448, 1_093_629)]),
    ("badge-too-early", "light", [(2_060_949, 446_025), (4_596_843, 1_015_605), (7_900_638, 1_718_325)]),
    ("badge-too-early", "dark", [(1_919_424, 421_647), (4_311_549, 963_798), (7_417_770, 1_630_482)]),
    ("badge-resetting", "light", [(2_100_549, 446_025), (4_678_959, 1_015_605), (8_051_481, 1_718_325)]),
    ("badge-resetting", "dark", [(1_956_261, 421_647), (4_388_391, 963_798), (7_559_319, 1_630_482)]),
    ("far-runs-out", "light", [(1_523_290, 412_926), (3_360_749, 938_931), (5_826_674, 1_586_514)]),
    ("far-runs-out", "dark", [(1_384_841, 390_363), (3_080_583, 891_066), (5_345_616, 1_505_655)]),
    ("long-footer", "light", [(3_318_210, 428_214), (7_413_660, 970_068), (12_661_335, 1_641_006)]),
    ("long-footer", "dark", [(3_061_806, 404_829), (6_898_173, 920_616), (11_799_891, 1_557_279)]),
    ("long-note", "light", [(2_549_172, 393_669), (5_676_537, 891_603), (9_719_193, 1_509_633)]),
    ("long-note", "dark", [(2_340_186, 372_054), (5_259_519, 846_054), (9_024_804, 1_432_266)]),
    ("spend-no-reset", "light", [(2_919_957, 428_214), (6_520_161, 970_068), (11_185_017, 1_641_006)]),
    ("spend-no-reset", "dark", [(2_717_889, 404_829), (6_110_919, 920_616), (10_494_549, 1_557_279)]),
    ("copilot-note", "light", [(1_720_872, 393_669), (3_824_997, 891_603), (6_573_474, 1_509_633)]),
    ("copilot-note", "dark", [(1_585_881, 372_054), (3_556_131, 846_054), (6_122_526, 1_432_266)]),
    ("near-end", "light", [(2_182_550, 428_214), (4_860_975, 970_068), (8_361_952, 1_641_006)]),
    ("near-end", "dark", [(2_015_687, 404_829), (4_520_990, 920_616), (7_786_338, 1_557_279)]),
    ("week-75", "light", [(2_057_649, 428_214), (4_584_897, 970_068), (7_878_546, 1_641_006)]),
    ("week-75", "dark", [(1_912_458, 404_829), (4_292_886, 920_616), (7_384_635, 1_557_279)]),
    ("week-93", "light", [(2_160_519, 428_214), (4_813_124, 970_068), (8_276_564, 1_641_006)]),
    ("week-93", "dark", [(1_995_060, 404_829), (4_476_052, 920_616), (7_705_965, 1_557_279)]),
    ("on-track-100", "light", [(2_209_897, 452_649), (4_932_714, 1_032_465), (8_467_040, 1_741_986)]),
    ("on-track-100", "dark", [(2_039_754, 427_956), (4_585_759, 980_073), (7_880_420, 1_653_228)]),
    ("per-model", "light", [(3_152_028, 428_214), (7_002_668, 970_068), (12_082_434, 1_641_006)]),
    ("per-model", "dark", [(2_911_766, 404_829), (6_515_437, 920_616), (11_248_388, 1_557_279)]),
    ("long-model", "light", [(3_359_493, 428_214), (7_446_608, 970_068), (12_878_859, 1_641_006)]),
    ("long-model", "dark", [(3_107_651, 404_829), (6_936_151, 920_616), (12_003_899, 1_557_279)]),
];

#[test]
fn the_text_keeps_its_weight_in_every_state_at_every_scale() {
    // The second pass only darkens a glyph's partly covered edge pixels, so a factor of
    // `FlyoutPass` moved by 0.08 shifts the ink by a few tenths of a percent; the pictures are drawn
    // the same in debug and release, so each sum is held to 0.1%. A change of font or weight moves
    // it by far more.
    assert_eq!(INK.len(), STATES.len() * THEMES.len());
    for (state, theme, want) in INK {
        assert!(STATES.contains(&state), "{state} is not drawn");
        for ((label, factor), (card, figure)) in SCALES.into_iter().zip(want) {
            let file = name(state, theme, "purple", label);
            let picture = decode(&pictures().join(&file));
            let shapes = decode(&shapes().join(&file));
            let dips = |at: f32| (at * factor) as usize;
            let have = [
                flyout_ink(&picture, &shapes),
                flyout_ink_in(
                    &picture,
                    &shapes,
                    (dips(150.0), dips(311.0)),
                    (dips(FIRST_ROW + 8.0), dips(FIRST_ROW + 38.0)),
                ),
            ];
            for (part, have, want) in [("card", have[0], card), ("figure", have[1], figure)] {
                let ratio = have as f64 / want as f64;
                assert!(
                    (0.999..=1.001).contains(&ratio),
                    "{state} {theme} {label}x {part}: the text's ink is {ratio:.4} of the baseline"
                );
            }
        }
    }
}
