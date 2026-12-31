//! Presentation and proportional sizing of financial chart panels.
use super::*;
use rust_desktop_ui_core::Srgba8;

/// Per-line overrides. None follows the current theme. High contrast takes
/// precedence over custom colors. All Bollinger lines share one override.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChartIndicatorColors {
    pub sma: Option<Srgba8>,
    pub ema: Option<Srgba8>,
    pub bollinger: Option<Srgba8>,
    pub rsi: Option<Srgba8>,
    pub macd: Option<Srgba8>,
    pub signal: Option<Srgba8>,
}

/// Relative shares of the drawable height, in price, volume, RSI and MACD
/// order. Hidden oscillators retain their shares for later use.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChartPanelLayout([f32; 4]);

impl Default for ChartPanelLayout {
    fn default() -> Self {
        Self([0.47, 0.11, 0.20, 0.22])
    }
}
const MINIMUM: [f32; 4] = [0.20, 0.08, 0.10, 0.10];

impl ChartPanelLayout {
    /// Shares must sum to one. Minimums are 20%, 8%, 10% and 10%.
    pub fn new(shares: [f32; 4]) -> Result<Self, ChartError> {
        if shares
            .iter()
            .zip(MINIMUM)
            .any(|(&n, min)| !n.is_finite() || n < min)
            || (shares.iter().sum::<f32>() - 1.).abs() > 0.00001
        {
            return Err(ChartError::InvalidRange);
        }
        Ok(Self(shares))
    }
    pub fn shares(self) -> [f32; 4] {
        self.0
    }

    pub(super) fn arrange(
        self,
        plot: Rect,
        rsi: bool,
        macd: bool,
    ) -> ([Rect; 4], Vec<ChartPanelDivider>) {
        let visible = [true, true, rsi, macd];
        let count = visible.iter().filter(|v| **v).count();
        let sum: f32 = self
            .0
            .iter()
            .zip(visible)
            .filter_map(|(n, show)| show.then_some(n))
            .sum();
        let gap = (plot.height * 0.03).clamp(7., 14.).min(plot.height / 12.);
        let unit = (plot.height - (count - 1) as f32 * gap) / sum;
        let mut sections = [Rect::new(0., 0., 0., 0.); 4];
        let mut dividers = Vec::with_capacity(count - 1);
        let mut y = plot.y;
        let mut previous = None;
        for (i, show) in visible.into_iter().enumerate() {
            if !show {
                continue;
            }
            if let Some(above) = previous {
                dividers.push(ChartPanelDivider {
                    bounds: Rect::new(plot.x, y, plot.width, gap),
                    above,
                    below: i,
                    unit,
                    original: self,
                });
                y += gap;
            }
            let height = self.0[i] * unit;
            sections[i] = Rect::new(plot.x, y, plot.width, height);
            y += height;
            previous = Some(i);
        }
        (sections, dividers)
    }
}

/// A drag snapshot between two visible neighbors. Displacement is relative to
/// the original press, in logical pixels, independent of the number of moves.
#[derive(Clone, Copy, Debug)]
pub struct ChartPanelDivider {
    pub bounds: Rect,
    above: usize,
    below: usize,
    unit: f32,
    original: ChartPanelLayout,
}
impl ChartPanelDivider {
    pub(crate) fn same_pair(&self, other: Self) -> bool {
        self.above == other.above && self.below == other.below
    }
    pub fn layout_after(self, dy: f32) -> ChartPanelLayout {
        if !dy.is_finite() || dy == 0. || self.unit <= 0. {
            return self.original;
        }
        let mut shares = self.original.0;
        let total = shares[self.above] + shares[self.below];
        let upper = (shares[self.above] + dy / self.unit).clamp(
            MINIMUM[self.above],
            (total - MINIMUM[self.below]).max(MINIMUM[self.above]),
        );
        shares[self.above] = upper;
        shares[self.below] = (total - upper).max(MINIMUM[self.below]);
        ChartPanelLayout(shares)
    }
}

impl ChartModel {
    pub fn panel_layout(&self) -> ChartPanelLayout {
        self.panels
    }
    pub fn indicator_colors(&self) -> ChartIndicatorColors {
        self.inks
    }

    /// Update geometry without rebuilding indicator history.
    pub fn set_panel_layout(&mut self, layout: ChartPanelLayout) -> Result<bool, ChartError> {
        if self.candles.is_none() {
            return Err(ChartError::InvalidView);
        }
        if self.panels == layout {
            return Ok(false);
        }
        self.panels = layout;
        self.cache = Arc::default();
        Ok(true)
    }
    /// Recolor the lines, legend, and cursor values. Geometry remains shared.
    pub fn set_indicator_colors(
        &mut self,
        colors: ChartIndicatorColors,
    ) -> Result<bool, ChartError> {
        if self.candles.is_none() {
            return Err(ChartError::InvalidView);
        }
        let changed = self.inks != colors;
        self.inks = colors;
        Ok(changed)
    }
}
