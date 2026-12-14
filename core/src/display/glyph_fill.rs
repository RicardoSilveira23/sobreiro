//! What the battery and thermometer show for a limit: what is left now, how much of that the pace
//! will use by the reset (drawn shaded, only when the forecast runs out), and where an on track
//! limit is heading (a marker).
use super::flyout_model::LimitView;
use super::limit_status::StatusKind;

/// What the battery and thermometer show for a limit. The battery counts tenths, rounded half
/// away from zero.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlyphFill {
    pub left_cells: i32,
    pub soon_cells: i32,
    pub left_percent: f64,
    pub soon_percent: f64,
    /// Where an on track limit is forecast to end, as the cells left then (0 to 10): the marker
    /// sits in the gap after that many cells. None for any other status.
    pub marker_cells: Option<i32>,
    /// The same as a percent of the glyph that is left then (0 to 100).
    pub marker_percent: Option<f64>,
}

/// How many cells the battery has.
pub const CELLS: i32 = 10;

impl GlyphFill {
    pub fn from(view: &LimitView) -> GlyphFill {
        if !view.has_data {
            return GlyphFill {
                left_cells: 0,
                soon_cells: 0,
                left_percent: 0.0,
                soon_percent: 0.0,
                marker_cells: None,
                marker_percent: None,
            };
        }

        let used = view.used_fraction * 100.0;
        let left = CELLS - round(used / 10.0);
        let left_percent = 100.0 - used;
        // The forecast of an on track limit, as what is left when the reset comes.
        let forecast = view
            .forecast
            .as_ref()
            .map(|forecast| forecast.percent.min(100));
        let marker_cells = forecast.map(|percent| CELLS - round(f64::from(percent) / 10.0));
        let marker_percent = forecast.map(|percent| 100.0 - f64::from(percent));
        let runs_out = view
            .status
            .as_ref()
            .is_some_and(|status| status.kind == StatusKind::Ends);
        let projected = view.projected_fraction.filter(|_| runs_out);
        let Some(fraction) = projected else {
            return GlyphFill {
                left_cells: left,
                soon_cells: 0,
                left_percent,
                soon_percent: 0.0,
                marker_cells,
                marker_percent,
            };
        };

        let gain = fraction * 100.0 - used;
        // Written out, as `Math.Clamp` is in the C#, so that nothing in here can panic.
        let soon_percent = if gain < 0.0 {
            0.0
        } else if gain > left_percent {
            left_percent
        } else {
            gain
        };
        GlyphFill {
            left_cells: left,
            soon_cells: left.min(round(gain / 10.0).max(0)),
            left_percent,
            soon_percent,
            marker_cells,
            marker_percent,
        }
    }
}

fn round(value: f64) -> i32 {
    value.round() as i32
}
