//! From Core's `FlyoutModel` and the Night palette to what `ui/flyout.slint` draws. The .slint
//! file only draws; every decision about what it draws (which colour a bar takes, whether a pace
//! tick shows, what a badge says and in which colours) is made here, where it is tested.
use crate::ui::{BarData, CardColours, FlyoutData};
use slint::{Color, SharedString};
use sobreiro_core::colours::{NightPalette, Rgb};
use sobreiro_core::display::FlyoutStyle;
use sobreiro_core::display::flyout_model::{CopilotSection, FlyoutModel, LimitView};
use sobreiro_core::display::glyph_fill::GlyphFill;
use sobreiro_core::display::limit_status::StatusKind;
use sobreiro_core::limits::providers::COPILOT;

fn colour(rgb: Rgb) -> Color {
    Color::from_rgb_u8(rgb.r, rgb.g, rgb.b)
}

fn text(value: Option<&String>) -> SharedString {
    SharedString::from(value.map_or("", String::as_str))
}

/// How full a meter is, from 0 to 1; a number that is not one fills nothing.
fn fraction(value: f64) -> f32 {
    if value.is_nan() {
        0.0
    } else {
        value.clamp(0.0, 1.0) as f32
    }
}

/// The limit as one line for a screen reader, from the texts its row draws in the order drawn:
/// label, figure with its unit ("used" in the Bars style and in spend and credits, "left" in the
/// glyph styles, where `left` is true), the badge, the resets-in text, the forecast (always as
/// the used percent, "about 86% by then"), the detail. With no
/// reading the card draws a dash and "No reading yet"; the line says so in the same words as the
/// ticket. Copilot's note is an item of its own.
pub fn spoken(limit: &LimitView, left: bool) -> String {
    if !limit.has_data {
        return format!("{}, no reading yet", limit.label);
    }
    let figure = if left {
        format!("{} left", limit.left_figure)
    } else {
        format!("{} used", limit.used_figure)
    };
    let badge = limit.status.as_ref().map(|status| status.text.as_str());
    let forecast = limit
        .forecast
        .as_ref()
        .map(|forecast| format!("about {}% by then", forecast.percent));
    let parts = [
        Some(limit.label),
        Some(figure.as_str()),
        badge,
        limit.resets_in.as_deref(),
        forecast.as_deref(),
        limit.detail.as_deref(),
    ];
    parts
        .into_iter()
        .flatten()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

/// A badge's two lines, the wording over the time: "Runs out" and "9:15 PM". A badge with no
/// time ("Likely used up", "On track") has the wording only.
pub fn badge_lines(text: &str) -> (&str, &str) {
    text.strip_prefix("Runs out ")
        .map_or((text, ""), |time| ("Runs out", time))
}

/// One limit's row. `fill` is the colour of the bars below 70%: the level's own colour is
/// Core's to pick, from the palette. The tick shows only where the pace ends before the reset.
fn bar(
    limit: &LimitView,
    note: Option<&String>,
    palette: &NightPalette,
    fill: Rgb,
    left: bool,
) -> BarData {
    let glyph = GlyphFill::from(limit);
    let mut data = BarData {
        has_data: limit.has_data,
        left_figure: SharedString::from(limit.left_figure.as_str()),
        left_cells: glyph.left_cells,
        soon_cells: glyph.soon_cells,
        left_percent: glyph.left_percent as f32,
        soon_percent: glyph.soon_percent as f32,
        marker_cells: glyph.marker_cells.unwrap_or(-1),
        marker_percent: glyph.marker_percent.map_or(-1.0, |percent| percent as f32),
        label: SharedString::from(limit.label),
        figure: SharedString::from(limit.used_figure.as_str()),
        fraction: fraction(limit.used_fraction),
        tick: -1.0,
        fill: colour(palette.level_colour(limit.level, fill)),
        resets: text(limit.resets_in.as_ref()),
        detail: text(limit.detail.as_ref()),
        note: text(note),
        spoken: SharedString::from(spoken(limit, left)),
        ..BarData::default()
    };
    if let Some(projected) = limit.projected_fraction
        && projected < 1.0
    {
        data.tick = fraction(projected);
    }
    data.pace = colour(palette.pace);
    if let Some(forecast) = &limit.forecast {
        data.forecast = SharedString::from(if left {
            forecast.left_words.as_str()
        } else {
            forecast.used_words.as_str()
        });
        data.forecast_colour = colour(if forecast.near_end {
            palette.warning
        } else {
            palette.soft
        });
    }
    // With no reading there is no badge, only the words for it.
    if limit.has_data
        && let Some(status) = &limit.status
    {
        let badge = palette.badge(status.kind);
        data.badge = SharedString::from(status.text.as_str());
        // In a glyph column a long badge breaks, the wording over the time.
        let (lead, time) = badge_lines(&status.text);
        data.badge_lead = SharedString::from(lead);
        data.badge_time = SharedString::from(time);
        data.badge_fill = colour(badge.fill);
        data.badge_ink = colour(badge.text);
        let near_end = limit
            .forecast
            .as_ref()
            .is_some_and(|forecast| forecast.near_end);
        let on_colour = if palette.is_dark {
            palette.ground
        } else {
            Rgb::new(0xff, 0xff, 0xff)
        };
        let (kind, shown, words) = match status.kind {
            StatusKind::OnTrack => (
                1,
                if near_end {
                    palette.warning
                } else {
                    badge.fill
                },
                palette.soft,
            ),
            StatusKind::Ends => (2, palette.warning, palette.warning),
            StatusKind::UsedUp => (3, palette.error, on_colour),
            StatusKind::NotUsedYet | StatusKind::TooEarly | StatusKind::Resetting => {
                (4, badge.fill, badge.text)
            }
        };
        data.badge_kind = kind;
        data.badge_colour = colour(shown);
        data.badge_text = colour(words);
        data.mark = match status.kind {
            StatusKind::OnTrack => 1,
            StatusKind::Ends => 2,
            _ => 0,
        };
    }
    data
}

/// The card's data. `style` is how session and weekly are drawn; spend and credits stay bars.
pub fn flyout_data(
    model: &FlyoutModel,
    style: FlyoutStyle,
    palette: &NightPalette,
    fill: Rgb,
) -> FlyoutData {
    let left = style != FlyoutStyle::Bars;
    let row = |limit: &LimitView, left: bool| bar(limit, None, palette, fill, left);
    let mut data = FlyoutData {
        style: match style {
            FlyoutStyle::Bars => 0,
            FlyoutStyle::Battery => 1,
            FlyoutStyle::Thermometer => 2,
        },
        show_claude: model.show_claude,
        show_spend: model.spend.is_some(),
        show_copilot: model.copilot.is_some(),
        claude_title: SharedString::from(model.title),
        copilot_title: SharedString::from(COPILOT),
        session: row(&model.session, left),
        weekly: row(&model.weekly, left),
        footer: SharedString::from(model.footer.as_str()),
        colours: CardColours {
            ground: colour(palette.ground),
            line: colour(palette.line),
            ink: colour(palette.ink),
            soft: colour(palette.soft),
            track: colour(palette.track),
        },
        ..FlyoutData::default()
    };
    if let Some(spend) = &model.spend {
        data.spend = row(spend, false);
    }
    if let Some(CopilotSection { credits, note }) = &model.copilot {
        data.credits = bar(credits, note.as_ref(), palette, fill, false);
    }
    data
}

#[cfg(test)]
// A test fails by panicking.
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::states::states;
    use super::*;
    use sobreiro_core::colours::bar_colour::pick;
    use sobreiro_core::colours::{BarColourOption, WINDOWS_BLUE};

    fn data(state: &str, dark: bool) -> FlyoutData {
        let model = states()
            .into_iter()
            .find(|(name, _)| *name == state)
            .unwrap()
            .1;
        let fill = pick(BarColourOption::Purple, None, dark).colour;
        flyout_data(
            &model,
            FlyoutStyle::Bars,
            &NightPalette::for_dark(dark),
            fill,
        )
    }

    #[test]
    fn what_the_model_shows_is_what_the_card_shows() {
        let both = data("both", true);
        assert!(both.show_claude && both.show_copilot && !both.show_spend);
        assert_eq!(both.claude_title, "Claude Code");
        assert_eq!(both.copilot_title, "GitHub Copilot");
        assert_eq!(both.footer, "Updated 1 min ago");

        let only = data("copilot-only", true);
        assert!(!only.show_claude && only.show_copilot);
        assert!(data("claude-only", true).show_claude);
        assert!(!data("claude-only", true).show_copilot);
        assert!(data("with-spend", true).show_spend);
        assert_eq!(
            data("with-spend", true).spend.detail,
            "$21.00 of $50.00 this month"
        );
    }

    #[test]
    fn a_row_carries_core_s_words() {
        let session = data("claude-only", true).session;
        assert_eq!(session.label, "Session");
        assert_eq!(session.figure, "15%");
        assert_eq!(session.badge, "On track");
        assert_eq!(session.resets, "resets in 2h 21m");
        let credits = data("both", true).credits;
        assert_eq!(credits.detail, "2,550 of 15,000 credits");
        assert_eq!(credits.note, "");
        assert_eq!(
            data("copilot-note", true).credits.note,
            "From the Copilot CLI, as of 09:25."
        );
    }

    #[test]
    fn the_seven_badges_say_what_core_says_in_the_palette_s_colours() {
        let words = [
            ("badge-on-track", "On track"),
            ("badge-ends", "Runs out 9:15 PM"),
            ("badge-likely-used-up", "Likely used up"),
            ("badge-used-up", "Used up"),
            ("badge-not-used-yet", "Not used yet"),
            ("badge-too-early", "Too early"),
            ("badge-resetting", "Resetting"),
        ];
        let palette = NightPalette::for_dark(true);
        for (state, said) in words {
            let session = data(state, true).session;
            assert_eq!(session.badge, said, "{state}");
        }
        let ends = data("badge-ends", true).session;
        assert_eq!(ends.badge_fill, colour(palette.warning));
        assert_eq!(ends.badge_ink, colour(palette.ground));
        let used = data("badge-used-up", false).session;
        assert_eq!(used.badge_fill, colour(NightPalette::for_dark(false).error));
    }

    #[test]
    fn no_reading_is_a_dash_and_words_with_no_badge() {
        let session = data("no-reading", true).session;
        assert_eq!(session.figure, "–");
        assert_eq!(session.badge, "");
        assert_eq!(session.resets, "No reading yet");
        assert_eq!(session.fraction, 0.0);
        assert!(session.tick < 0.0);
    }

    #[test]
    fn the_tick_shows_where_the_pace_ends_before_the_reset() {
        let session = data("claude-only", true).session;
        assert!((session.tick - 0.28).abs() < 0.01, "{}", session.tick);
        // At 70% of the session after 3 of 5 hours the pace is past the end: no tick.
        assert!(data("badge-ends", true).session.tick < 0.0);
        assert!((session.fraction - 0.15).abs() < 1e-6);
    }

    #[test]
    fn the_fill_is_the_level_s_colour_and_below_70_the_bar_colour() {
        let palette = NightPalette::for_dark(true);
        let purple = colour(palette.purple);
        assert_eq!(data("claude-only", true).session.fill, purple);
        let accent = pick(BarColourOption::Accent, Some(&WINDOWS_BLUE), true).colour;
        let model = states().into_iter().next().unwrap().1;
        let blue = flyout_data(&model, FlyoutStyle::Bars, &palette, accent);
        assert_eq!(blue.session.fill, colour(accent));
        assert_eq!(
            data("badge-used-up", true).session.fill,
            colour(palette.error)
        );
        assert_eq!(
            data("badge-likely-used-up", true).session.fill,
            colour(palette.error)
        );
    }

    #[test]
    fn a_glyph_is_filled_as_core_s_glyph_fill_says() {
        // 45% used, on track: 5 cells left, no shade, and the marker where the 80% forecast
        // leaves 2 cells (20%).
        let weekly = data("claude-only", true).weekly;
        assert_eq!(weekly.left_figure, "55%");
        assert!(weekly.has_data);
        assert_eq!((weekly.left_cells, weekly.soon_cells), (5, 0));
        assert!((weekly.left_percent - 55.0).abs() < 1e-3);
        assert_eq!(weekly.soon_percent, 0.0);
        assert_eq!(weekly.marker_cells, 2);
        assert!((weekly.marker_percent - 20.0).abs() < 1e-3);
        // 70% used, the pace running out: the whole of the 3 cells left is shaded, no marker.
        let ends = data("badge-ends", true).session;
        assert_eq!((ends.left_cells, ends.soon_cells), (3, 3));
        assert!((ends.soon_percent - 30.0).abs() < 1e-3);
        assert_eq!((ends.marker_cells, ends.marker_percent), (-1, -1.0));
        // With no reading nothing is lit and the figure is a dash.
        let none = data("no-reading", true).session;
        assert!(!none.has_data);
        assert_eq!(
            (none.left_figure.as_str(), none.left_cells, none.soon_cells),
            ("–", 0, 0)
        );
        assert_eq!(none.left_percent, 0.0);
    }

    #[test]
    fn a_badge_breaks_into_the_wording_and_the_time() {
        assert_eq!(badge_lines("Runs out 9:15 PM"), ("Runs out", "9:15 PM"));
        assert_eq!(
            badge_lines("Runs out 3 Dec 12:00 PM"),
            ("Runs out", "3 Dec 12:00 PM")
        );
        assert_eq!(badge_lines("Likely used up"), ("Likely used up", ""));
        assert_eq!(badge_lines("On track"), ("On track", ""));
        let (ends, _) = row("runs-out-24h", true, FlyoutStyle::Battery);
        assert_eq!(ends.badge, "Runs out 21:15");
        assert_eq!(
            (ends.badge_lead.as_str(), ends.badge_time.as_str()),
            ("Runs out", "21:15")
        );
        let (_, dated) = row("runs-out-dated", true, FlyoutStyle::Thermometer);
        assert!(dated.badge.starts_with("Runs out "), "{}", dated.badge);
        assert_eq!(dated.badge_lead, "Runs out");
        assert!(
            !dated.badge_time.contains("Mon") && dated.badge_time.contains("23 Nov"),
            "{}",
            dated.badge_time
        );
        assert_eq!(dated.badge_kind, 2);
    }

    #[test]
    fn an_on_track_limit_has_its_marker_and_forecast_line_and_no_shade() {
        let palette = NightPalette::for_dark(true);
        for style in [FlyoutStyle::Battery, FlyoutStyle::Thermometer] {
            let (session, weekly) = row("near-end", true, style);
            // 15% used, forecast 28%: 7 cells (72%) left by then.
            assert_eq!((session.soon_cells, session.soon_percent), (0, 0.0));
            assert_eq!(session.marker_cells, 7);
            assert!((session.marker_percent - 72.0).abs() < 1e-3);
            assert_eq!(session.forecast, "~72% left by then");
            assert_eq!(session.pace, colour(palette.pace));
            // 62% used, forecast 93%: near the end, the line takes the warning colour.
            assert_eq!(weekly.marker_cells, 1);
            assert!((weekly.marker_percent - 7.0).abs() < 1e-3);
            assert_eq!(weekly.forecast, "~7% left by then");
            assert_eq!(weekly.forecast_colour, colour(palette.warning));
        }
    }

    #[test]
    fn a_limit_that_runs_out_has_no_marker_and_no_forecast_line() {
        for state in [
            "badge-ends",
            "badge-likely-used-up",
            "badge-used-up",
            "no-reading",
        ] {
            let (session, _) = row(state, true, FlyoutStyle::Battery);
            assert_eq!(
                (session.marker_cells, session.marker_percent),
                (-1, -1.0),
                "{state}"
            );
            assert_eq!(session.forecast, "", "{state}");
        }
    }

    fn lines(state: &str, style: FlyoutStyle) -> [String; 4] {
        let model = states()
            .into_iter()
            .find(|(name, _)| *name == state)
            .unwrap()
            .1;
        let palette = NightPalette::for_dark(true);
        let data = flyout_data(&model, style, &palette, palette.purple);
        [data.session, data.weekly, data.spend, data.credits].map(|bar| bar.spoken.to_string())
    }

    #[test]
    fn a_limit_is_read_as_one_line() {
        let both = lines("copilot-only", FlyoutStyle::Bars);
        assert_eq!(both[0], "Session, no reading yet");
        assert_eq!(both[1], "Weekly, no reading yet");
        assert_eq!(both[2], "");
        assert_eq!(
            both[3],
            "AI credits, 17% used, On track, resets in 20d 10h, about 53% by then, 2,550 of 15,000 credits"
        );
        let calm = lines("claude-only", FlyoutStyle::Bars);
        assert_eq!(
            calm[0],
            "Session, 15% used, On track, resets in 2h 21m, about 28% by then"
        );
        assert_eq!(
            calm[1],
            "Weekly, 45% used, On track, resets in 3d 2h, about 80% by then"
        );
        assert_eq!(
            lines("with-spend", FlyoutStyle::Bars)[2],
            "Spend, 42% used, On track, resets in 12d, about 70% by then, $21.00 of $50.00 this month"
        );
        assert_eq!(
            lines("spend-no-reset", FlyoutStyle::Bars)[2],
            "Spend, 42% used, $21.00 of $50.00 this month"
        );
        assert_eq!(
            lines("badge-ends", FlyoutStyle::Bars)[0],
            "Session, 70% used, Runs out 9:15 PM, resets in 2h"
        );
        assert_eq!(
            lines("badge-used-up", FlyoutStyle::Bars)[0],
            "Session, 100% used, Used up, resets in 2h"
        );
        assert_eq!(
            lines("far-ends", FlyoutStyle::Bars)[3],
            "AI credits, 41% used, Runs out 3 Dec 12:00 PM, resets in 18d 10h, 6,150 of 15,000 credits"
        );
    }

    fn row(state: &str, dark: bool, style: FlyoutStyle) -> (BarData, BarData) {
        let model = states()
            .into_iter()
            .find(|(name, _)| *name == state)
            .unwrap()
            .1;
        let palette = NightPalette::for_dark(dark);
        let data = flyout_data(&model, style, &palette, palette.purple);
        (data.session, data.weekly)
    }

    #[test]
    fn each_badge_has_its_kind_and_colours_in_both_themes() {
        for dark in [true, false] {
            let palette = NightPalette::for_dark(dark);
            let on_colour = if dark {
                palette.ground
            } else {
                Rgb::new(0xff, 0xff, 0xff)
            };
            let green = colour(palette.badge(StatusKind::OnTrack).fill);
            let (calm, _) = row("badge-on-track", dark, FlyoutStyle::Bars);
            assert_eq!(calm.badge_kind, 1);
            assert_eq!(calm.badge_colour, green);
            assert_eq!(calm.badge_text, colour(palette.soft));
            assert_eq!(calm.mark, 1);
            for state in ["badge-ends", "badge-likely-used-up"] {
                let (ends, _) = row(state, dark, FlyoutStyle::Bars);
                assert_eq!(ends.badge_kind, 2, "{state}");
                assert_eq!(ends.badge_colour, colour(palette.warning));
                assert_eq!(ends.badge_text, colour(palette.warning));
            }
            assert_eq!(row("badge-ends", dark, FlyoutStyle::Bars).0.mark, 2);
            let (used, _) = row("badge-used-up", dark, FlyoutStyle::Bars);
            assert_eq!(used.badge_kind, 3);
            assert_eq!(used.badge_colour, colour(palette.error));
            assert_eq!(used.badge_text, colour(on_colour));
            assert_eq!(used.mark, 0);
            for state in ["badge-not-used-yet", "badge-too-early", "badge-resetting"] {
                let (grey, _) = row(state, dark, FlyoutStyle::Bars);
                assert_eq!(grey.badge_kind, 4, "{state}");
                assert_eq!(grey.badge_colour, colour(palette.track));
                assert_eq!(grey.badge_text, colour(palette.ink));
                assert_eq!(grey.mark, 0);
            }
            let (none, _) = row("no-reading", dark, FlyoutStyle::Bars);
            assert_eq!((none.badge_kind, none.mark), (0, 0));
            assert_eq!(none.forecast, "");
            assert_eq!(none.pace, colour(palette.pace));
        }
    }

    #[test]
    fn the_pace_grey_is_the_palette_s() {
        let (_, light) = row("claude-only", false, FlyoutStyle::Bars);
        assert_eq!(light.pace, Color::from_rgb_u8(0x63, 0x63, 0x63));
        let (_, dark) = row("claude-only", true, FlyoutStyle::Bars);
        assert_eq!(dark.pace, Color::from_rgb_u8(0x8d, 0x8d, 0x8d));
    }

    #[test]
    fn the_forecast_is_soft_and_takes_the_warning_colour_near_the_end() {
        for dark in [true, false] {
            let palette = NightPalette::for_dark(dark);
            let (_, calm) = row("claude-only", dark, FlyoutStyle::Bars);
            assert_eq!(calm.forecast, "~80% by then");
            assert_eq!(calm.forecast_colour, colour(palette.soft));
            assert_eq!(
                calm.badge_colour,
                colour(palette.badge(StatusKind::OnTrack).fill)
            );
            let (_, near) = row("near-end", dark, FlyoutStyle::Bars);
            assert_eq!(near.forecast, "~93% by then");
            assert_eq!(near.forecast_colour, colour(palette.warning));
            assert_eq!(near.badge_colour, colour(palette.warning));
            assert_eq!(near.badge_text, colour(palette.soft));
            assert_eq!(near.badge, "On track");
            let (_, glyph) = row("near-end", dark, FlyoutStyle::Battery);
            assert_eq!(glyph.forecast, "~7% left by then");
            // Only On track carries a forecast.
            assert_eq!(row("badge-ends", dark, FlyoutStyle::Bars).0.forecast, "");
            assert_eq!(row("badge-used-up", dark, FlyoutStyle::Bars).0.forecast, "");
        }
    }

    #[test]
    fn the_forecast_is_read_after_the_resets_in_text_as_a_used_percent_in_every_style() {
        for style in [
            FlyoutStyle::Bars,
            FlyoutStyle::Battery,
            FlyoutStyle::Thermometer,
        ] {
            let weekly = &lines("near-end", style)[1];
            let figure = if style == FlyoutStyle::Bars {
                "62% used"
            } else {
                "38% left"
            };
            assert_eq!(
                *weekly,
                format!("Weekly, {figure}, On track, resets in 2d 8h, about 93% by then")
            );
        }
        assert_eq!(
            lines("with-spend", FlyoutStyle::Bars)[2],
            "Spend, 42% used, On track, resets in 12d, about 70% by then, $21.00 of $50.00 this month"
        );
    }

    #[test]
    fn a_limit_with_no_reading_says_so_in_every_style() {
        for style in [
            FlyoutStyle::Bars,
            FlyoutStyle::Battery,
            FlyoutStyle::Thermometer,
        ] {
            let none = lines("no-reading", style);
            assert_eq!(none[0], "Session, no reading yet");
            assert_eq!(none[1], "Weekly, no reading yet");
        }
    }

    #[test]
    fn the_glyph_styles_read_what_is_left_and_spend_and_credits_stay_as_they_are() {
        for style in [FlyoutStyle::Battery, FlyoutStyle::Thermometer] {
            let calm = lines("claude-only", style);
            assert_eq!(
                calm[0],
                "Session, 85% left, On track, resets in 2h 21m, about 28% by then"
            );
            assert_eq!(
                calm[1],
                "Weekly, 55% left, On track, resets in 3d 2h, about 80% by then"
            );
            assert_eq!(
                lines("with-spend", style)[2],
                "Spend, 42% used, On track, resets in 12d, about 70% by then, $21.00 of $50.00 this month"
            );
            assert_eq!(
                lines("empty-and-full", style)[1],
                "Weekly, 0% left, Used up, resets in 3d 2h"
            );
        }
    }

    #[test]
    fn the_style_is_what_the_card_is_told() {
        let model = states().into_iter().next().unwrap().1;
        let palette = NightPalette::for_dark(true);
        let fill = palette.purple;
        let style = |style| flyout_data(&model, style, &palette, fill).style;
        assert_eq!(style(FlyoutStyle::Bars), 0);
        assert_eq!(style(FlyoutStyle::Battery), 1);
        assert_eq!(style(FlyoutStyle::Thermometer), 2);
    }
}
