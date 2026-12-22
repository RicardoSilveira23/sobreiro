//! From Core's `FlyoutModel` and the Night palette to what `ui/flyout.slint` draws. The .slint
//! file only draws; every decision about what it draws (which colour a bar takes, whether a pace
//! tick shows, what a badge says and in which colours) is made here, where it is tested.
use crate::ui::{BarData, CardColours, FlyoutData};
use slint::{Color, ModelRc, SharedString, VecModel};
use sobreiro_core::colours::{NightPalette, Rgb};
use sobreiro_core::display::flyout_model::{CopilotSection, FlyoutModel, LimitView};
use sobreiro_core::display::limit_status::StatusKind;
use sobreiro_core::limits::providers::COPILOT;
use sobreiro_core::live::usage_api_json::MOST_MODELS;

// flyout.slint holds a static row for each.
const _: () = assert!(MOST_MODELS == 4);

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
/// label, figure with its unit ("used"), the badge, the resets-in text, the forecast (as the used
/// percent, "about 86% by then"), the detail. With no reading the card draws a dash and "No
/// reading yet"; the line says so in the same words as the ticket. Copilot's note is an item of
/// its own.
pub fn spoken(limit: &LimitView) -> String {
    if !limit.has_data {
        return format!("{}, no reading yet", limit.label);
    }
    let figure = format!("{} used", limit.used_figure);
    let badge = limit.status.as_ref().map(|status| status.text.as_str());
    let forecast = limit
        .forecast
        .as_ref()
        .map(|forecast| format!("about {}% by then", forecast.percent));
    let parts = [
        Some(limit.label.as_ref()),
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

/// One limit's row. `fill` is the colour of the bars below 70%: the level's own colour is
/// Core's to pick, from the palette. The tick shows on an On track row, where the pace ends, up to
/// the bar's end at 100%.
fn bar(limit: &LimitView, note: Option<&String>, palette: &NightPalette, fill: Rgb) -> BarData {
    let mut data = BarData {
        label: SharedString::from(limit.label.as_ref()),
        figure: SharedString::from(limit.used_figure.as_str()),
        fraction: fraction(limit.used_fraction),
        tick: -1.0,
        fill: colour(palette.level_colour(limit.level, fill)),
        resets: text(limit.resets_in.as_ref()),
        detail: text(limit.detail.as_ref()),
        note: text(note),
        spoken: SharedString::from(spoken(limit)),
        ..BarData::default()
    };
    let on_track = limit
        .status
        .as_ref()
        .is_some_and(|status| status.kind == StatusKind::OnTrack);
    if let Some(projected) = limit.projected_fraction
        && on_track
    {
        data.tick = fraction(projected);
    }
    data.pace = colour(palette.pace);
    if let Some(forecast) = &limit.forecast {
        data.forecast = SharedString::from(forecast.used_words.as_str());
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
            StatusKind::RunsOut => (2, palette.warning, palette.warning),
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
            StatusKind::RunsOut => 2,
            _ => 0,
        };
    }
    data
}

/// The card's data.
pub fn flyout_data(model: &FlyoutModel, palette: &NightPalette, fill: Rgb) -> FlyoutData {
    let row = |limit: &LimitView| bar(limit, None, palette, fill);
    let mut data = FlyoutData {
        show_claude: model.show_claude,
        show_spend: model.spend.is_some(),
        show_copilot: model.copilot.is_some(),
        claude_title: SharedString::from(model.title),
        copilot_title: SharedString::from(COPILOT),
        session: row(&model.session),
        weekly: row(&model.weekly),
        models: ModelRc::new(VecModel::from(
            model.models.iter().map(row).collect::<Vec<_>>(),
        )),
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
        data.spend = row(spend);
    }
    if let Some(CopilotSection { credits, note }) = &model.copilot {
        data.credits = bar(credits, note.as_ref(), palette, fill);
    }
    data
}

#[cfg(test)]
// A test fails by panicking.
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::states::states;
    use super::*;
    use slint::Model;
    use sobreiro_core::colours::bar_colour::pick;
    use sobreiro_core::colours::{BarColourOption, WINDOWS_BLUE};

    fn data(state: &str, dark: bool) -> FlyoutData {
        let model = states()
            .into_iter()
            .find(|(name, _)| *name == state)
            .unwrap()
            .1;
        let fill = pick(BarColourOption::Purple, None, dark).colour;
        flyout_data(&model, &NightPalette::for_dark(dark), fill)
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
            "From the Copilot CLI, as of 9:25 AM."
        );
    }

    #[test]
    fn the_badges_say_what_core_says_in_the_palette_s_colours() {
        let words = [
            ("badge-on-track", "On track"),
            ("badge-runs-out", "Runs out 9:15 PM"),
            ("badge-likely-used-up", "Likely used up"),
            ("badge-used-up", "Used up"),
            ("badge-not-used-yet", "Not used yet"),
            ("badge-just-started", "Just started"),
            ("badge-too-early", "Too early"),
            ("badge-resetting", "Resetting"),
        ];
        let palette = NightPalette::for_dark(true);
        for (state, said) in words {
            let session = data(state, true).session;
            assert_eq!(session.badge, said, "{state}");
        }
        let runs_out = data("badge-runs-out", true).session;
        assert_eq!(runs_out.badge_colour, colour(palette.warning));
        assert_eq!(runs_out.badge_text, colour(palette.warning));
        let used = data("badge-used-up", false).session;
        assert_eq!(
            used.badge_colour,
            colour(NightPalette::for_dark(false).error)
        );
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
    fn the_tick_shows_where_the_pace_ends_on_an_on_track_row() {
        let session = data("claude-only", true).session;
        assert!((session.tick - 0.28).abs() < 0.01, "{}", session.tick);
        // At 70% of the session after 3 of 5 hours it runs out: the end marker, no tick.
        assert!(data("badge-runs-out", true).session.tick < 0.0);
        assert!((session.fraction - 0.15).abs() < 1e-6);
    }

    #[test]
    fn the_fill_is_the_level_s_colour_and_below_70_the_bar_colour() {
        let palette = NightPalette::for_dark(true);
        let purple = colour(palette.purple);
        assert_eq!(data("claude-only", true).session.fill, purple);
        let accent = pick(BarColourOption::Accent, Some(&WINDOWS_BLUE), true).colour;
        let model = states().into_iter().next().unwrap().1;
        let blue = flyout_data(&model, &palette, accent);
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

    fn lines(state: &str) -> [String; 4] {
        let model = states()
            .into_iter()
            .find(|(name, _)| *name == state)
            .unwrap()
            .1;
        let palette = NightPalette::for_dark(true);
        let data = flyout_data(&model, &palette, palette.purple);
        [data.session, data.weekly, data.spend, data.credits].map(|bar| bar.spoken.to_string())
    }

    #[test]
    fn a_limit_is_read_as_one_line() {
        let both = lines("copilot-only");
        assert_eq!(both[0], "Session, no reading yet");
        assert_eq!(both[1], "Weekly, no reading yet");
        assert_eq!(both[2], "");
        assert_eq!(
            both[3],
            "AI credits, 17% used, On track, resets in 20d 10h, about 53% by then, 2,550 of 15,000 credits"
        );
        let calm = lines("claude-only");
        assert_eq!(
            calm[0],
            "Session, 15% used, On track, resets in 2h 21m, about 28% by then"
        );
        assert_eq!(
            calm[1],
            "Weekly, 45% used, On track, resets in 3d 2h, about 80% by then"
        );
        assert_eq!(
            lines("with-spend")[2],
            "Spend, 42% used, On track, resets in 12d, about 70% by then, $21.00 of $50.00 this month"
        );
        assert_eq!(
            lines("spend-no-reset")[2],
            "Spend, 42% used, $21.00 of $50.00 this month"
        );
        assert_eq!(
            lines("badge-runs-out")[0],
            "Session, 70% used, Runs out 9:15 PM, resets in 2h"
        );
        assert_eq!(
            lines("badge-used-up")[0],
            "Session, 100% used, Used up, resets in 2h"
        );
        assert_eq!(
            lines("far-runs-out")[3],
            "AI credits, 41% used, Runs out 3 Dec 12:00 PM, resets in 18d 10h, 6,150 of 15,000 credits"
        );
    }

    fn row(state: &str, dark: bool) -> (BarData, BarData) {
        let model = states()
            .into_iter()
            .find(|(name, _)| *name == state)
            .unwrap()
            .1;
        let palette = NightPalette::for_dark(dark);
        let data = flyout_data(&model, &palette, palette.purple);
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
            let (calm, _) = row("badge-on-track", dark);
            assert_eq!(calm.badge_kind, 1);
            assert_eq!(calm.badge_colour, green);
            assert_eq!(calm.badge_text, colour(palette.soft));
            assert_eq!(calm.mark, 1);
            for state in ["badge-runs-out", "badge-likely-used-up"] {
                let (ends, _) = row(state, dark);
                assert_eq!(ends.badge_kind, 2, "{state}");
                assert_eq!(ends.badge_colour, colour(palette.warning));
                assert_eq!(ends.badge_text, colour(palette.warning));
            }
            assert_eq!(row("badge-runs-out", dark).0.mark, 2);
            let (used, _) = row("badge-used-up", dark);
            assert_eq!(used.badge_kind, 3);
            assert_eq!(used.badge_colour, colour(palette.error));
            assert_eq!(used.badge_text, colour(on_colour));
            assert_eq!(used.mark, 0);
            for state in [
                "badge-not-used-yet",
                "badge-just-started",
                "badge-too-early",
                "badge-resetting",
            ] {
                let (grey, _) = row(state, dark);
                assert_eq!(grey.badge_kind, 4, "{state}");
                assert_eq!(grey.badge_colour, colour(palette.track));
                assert_eq!(grey.badge_text, colour(palette.ink));
                assert_eq!(grey.mark, 0);
            }
            let (none, _) = row("no-reading", dark);
            assert_eq!((none.badge_kind, none.mark), (0, 0));
            assert_eq!(none.forecast, "");
            assert_eq!(none.pace, colour(palette.pace));
        }
    }

    #[test]
    fn the_week_states_draw_the_tick_and_say_where_the_pace_ends() {
        for dark in [true, false] {
            let palette = NightPalette::for_dark(dark);
            let (_, at_75) = row("week-75", dark);
            assert_eq!((at_75.mark, at_75.badge_kind), (1, 1));
            assert!(at_75.tick > 0.0 && at_75.tick < 1.0);
            assert_eq!(at_75.forecast_colour, colour(palette.soft));
            let (_, at_93) = row("week-93", dark);
            assert_eq!((at_93.mark, at_93.badge_kind), (1, 1));
            assert_eq!(at_93.forecast_colour, colour(palette.warning));
            assert_eq!(at_93.badge_colour, colour(palette.warning));
            // Runs out: the end marker instead of the tick.
            let (ends, _) = row("badge-runs-out", dark);
            assert_eq!((ends.mark, ends.tick < 0.0), (2, true));
        }
    }

    #[test]
    fn on_track_to_exactly_100_percent_draws_the_tick_at_the_end() {
        for dark in [true, false] {
            let (full, _) = row("on-track-100", dark);
            assert_eq!(full.badge, "Close to limit");
            assert_eq!(full.forecast, "~100% by then");
            assert_eq!((full.mark, full.badge_kind), (1, 1));
            assert!((full.tick - 1.0).abs() < 1e-6, "{}", full.tick);
        }
    }

    #[test]
    fn the_pace_grey_is_the_palette_s() {
        let (_, light) = row("claude-only", false);
        assert_eq!(light.pace, Color::from_rgb_u8(0x63, 0x63, 0x63));
        let (_, dark) = row("claude-only", true);
        assert_eq!(dark.pace, Color::from_rgb_u8(0x8d, 0x8d, 0x8d));
    }

    #[test]
    fn the_forecast_is_soft_and_takes_the_warning_colour_near_the_end() {
        for dark in [true, false] {
            let palette = NightPalette::for_dark(dark);
            let (_, calm) = row("claude-only", dark);
            assert_eq!(calm.forecast, "~80% by then");
            assert_eq!(calm.forecast_colour, colour(palette.soft));
            assert_eq!(
                calm.badge_colour,
                colour(palette.badge(StatusKind::OnTrack).fill)
            );
            let (_, near) = row("near-end", dark);
            assert_eq!(near.forecast, "~93% by then");
            assert_eq!(near.forecast_colour, colour(palette.warning));
            assert_eq!(near.badge_colour, colour(palette.warning));
            assert_eq!(near.badge_text, colour(palette.soft));
            assert_eq!(near.badge, "Close to limit");
            // Only an On track limit, "Close to limit" among them, carries a forecast.
            assert_eq!(row("badge-runs-out", dark).0.forecast, "");
            assert_eq!(row("badge-used-up", dark).0.forecast, "");
        }
    }

    #[test]
    fn each_model_s_week_is_a_row_of_its_own() {
        let card = data("per-model", true);
        assert_eq!(card.weekly.label, "Weekly");
        assert_eq!(card.models.row_count(), 1);
        let row = card.models.row_data(0).unwrap();
        assert_eq!(row.label, "Weekly · Fable");
        assert_eq!(row.figure, "72%");
        assert!(
            row.spoken
                .starts_with("Weekly · Fable, 72% used, Runs out ")
        );
        assert_eq!(data("claude-only", true).models.row_count(), 0);
    }

    #[test]
    fn the_forecast_is_read_after_the_resets_in_text_as_a_used_percent() {
        assert_eq!(
            lines("near-end")[1],
            "Weekly, 62% used, Close to limit, resets in 2d 8h, about 93% by then"
        );
        assert_eq!(
            lines("with-spend")[2],
            "Spend, 42% used, On track, resets in 12d, about 70% by then, $21.00 of $50.00 this month"
        );
    }

    #[test]
    fn a_limit_with_no_reading_says_so() {
        let none = lines("no-reading");
        assert_eq!(none[0], "Session, no reading yet");
        assert_eq!(none[1], "Weekly, no reading yet");
    }
}
