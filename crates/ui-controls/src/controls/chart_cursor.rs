//! Transient chart readout. Pointer motion never takes focus or commits selection.
use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChartCursorMode {
    #[default]
    Off,
    /// Free vertical and horizontal guides, with inverse-projected coordinates.
    Crosshair,
    /// Snap to a plotted time or X and show values at that observation.
    Rollover,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChartCursorSettings {
    pub mode: ChartCursorMode,
    /// Within one Controls instance, share X in data units across this group.
    pub group: Option<u64>,
    pub tooltip: bool,
}
impl Default for ChartCursorSettings {
    fn default() -> Self {
        Self {
            mode: ChartCursorMode::Off,
            group: None,
            tooltip: true,
        }
    }
}

/// A transient cursor in the target plot. Linked plots only receive the X guide.
#[derive(Clone, Debug, PartialEq)]
pub struct ChartCursor {
    pub source: WidgetId,
    pub mode: ChartCursorMode,
    pub x: f64,
    pub screen_x: f32,
    pub screen_y: Option<f32>,
    pub y: Option<f64>,
    pub volume: Option<f64>,
    pub marks: Vec<ChartMark>,
    pub candle: Option<ChartCandleBucket>,
    /// Original close values sampled at the end of the hovered bucket.
    pub indicators: Option<ChartIndicatorValues>,
    /// Crosshair readout in the active oscillator's own units.
    pub oscillator: Option<(&'static str, f64)>,
}

impl Controls {
    pub fn set_chart_cursor(
        &mut self,
        id: WidgetId,
        settings: ChartCursorSettings,
    ) -> Result<(), ControlError> {
        let state = self
            .charts
            .get_mut(&id)
            .ok_or_else(|| error("Not a Chart"))?;
        if state.cursor != settings {
            state.cursor = settings;
            if settings.mode == ChartCursorMode::Off
                && self.chart_hover.is_some_and(|(source, _)| source == id)
            {
                self.chart_hover = None;
            }
            self.scene_dirty = true;
        }
        Ok(())
    }
    pub fn chart_cursor_settings(&self, id: WidgetId) -> Option<ChartCursorSettings> {
        Some(self.charts.get(&id)?.cursor)
    }
    pub(in super::super) fn track_chart_cursor(&mut self, event: &InputEvent) {
        if self.charts.is_empty() && self.chart_hover.is_none() {
            return;
        }
        let hover = match event {
            InputEvent::PointerMoved { position: p }
                if p.x.is_finite()
                    && p.y.is_finite()
                    && self.popup.is_none()
                    && self.runtime.captured().is_none()
                    && self.runtime.drag_session().is_none() =>
            {
                self.runtime
                    .hit_test(*p)
                    .filter(|id| {
                        self.cursor_enabled(*id)
                            && self.chart_plot(*id).is_some_and(|r| r.contains(p.x, p.y))
                    })
                    .map(|id| (id, *p))
            }
            InputEvent::KeyUp { .. } | InputEvent::WindowFocused(true) => return,
            _ => None,
        };
        if self.chart_hover != hover {
            self.chart_hover = hover;
            self.scene_dirty = true;
        }
    }
    pub(super) fn prune_chart_cursor(&mut self) {
        if let Some((id, p)) = self.chart_hover
            && (!self.cursor_enabled(id)
                || self.popup.is_some()
                || self.runtime.captured().is_some()
                || !self.chart_plot(id).is_some_and(|r| r.contains(p.x, p.y))
                || self.runtime.hit_test(p) != Some(id))
        {
            self.chart_hover = None;
            self.scene_dirty = true;
        }
    }
    fn cursor_enabled(&self, id: WidgetId) -> bool {
        self.charts
            .get(&id)
            .is_some_and(|s| s.cursor.mode != ChartCursorMode::Off && s.model.family().is_none())
            && self.is_enabled(id)
    }
    /// Recompute against the current data and viewport, including while the
    /// pointer is stationary and new stream frames arrive.
    pub fn chart_cursor(&self, id: WidgetId) -> Result<Option<ChartCursor>, ControlError> {
        let Some((source, p)) = self.chart_hover else {
            return Ok(None);
        };
        if !self.cursor_enabled(source)
            || !self.cursor_enabled(id)
            || self.runtime.captured().is_some()
            || self.popup.is_some()
            || self.runtime.hit_test(p) != Some(source)
            || !self
                .runtime
                .clip(source)
                .is_some_and(|r| r.contains(p.x, p.y))
        {
            return Ok(None);
        }
        let owner = &self.charts[&source];
        let target = &self.charts[&id];
        if source != id
            && (owner.cursor.group.is_none()
                || owner.cursor.group != target.cursor.group
                || (owner.model.settings().x_scale == ChartScale::UtcMilliseconds)
                    != (target.model.settings().x_scale == ChartScale::UtcMilliseconds))
        {
            return Ok(None);
        }
        let Some(g) = self.chart_shared_geometry(source)? else {
            return Ok(None);
        };
        if !g.plot.contains(p.x, p.y)
            || g.candle_plot()
                .is_some_and(|c| c.dividers.iter().any(|d| d.bounds.contains(p.x, p.y)))
        {
            return Ok(None);
        }
        let Some(mut cursor) = resolve(source, owner, &g, p).map_err(error)? else {
            return Ok(None);
        };
        if source != id {
            let Some(plot) = self.chart_plot(id) else {
                return Ok(None);
            };
            let range = target.model.x_range();
            if !(range.minimum..=range.maximum).contains(&cursor.x) {
                return Ok(None);
            }
            cursor.screen_x =
                plot.x + plot.width * target.model.x_fraction(cursor.x).map_err(error)? as f32;
            cursor.screen_y = None;
            cursor.y = None;
            cursor.volume = None;
            cursor.marks.clear();
            cursor.candle = None;
            cursor.indicators = None;
            cursor.oscillator = None;
        }
        Ok(Some(cursor))
    }
}

fn resolve(
    source: WidgetId,
    state: &ChartState,
    g: &ChartGeometry,
    p: Point,
) -> Result<Option<ChartCursor>, ChartError> {
    let m = &state.model;
    let plot = g.plot;
    let fraction = f64::from(p.x - plot.x) / f64::from(plot.width);
    let mut c = ChartCursor {
        source,
        mode: state.cursor.mode,
        x: m.cursor_coordinate(true, fraction)?,
        screen_x: p.x,
        screen_y: None,
        y: None,
        volume: None,
        marks: vec![],
        candle: None,
        indicators: None,
        oscillator: None,
    };
    if state.cursor.mode == ChartCursorMode::Crosshair {
        let price = g.candle_plot().map_or(plot, |panel| panel.price);
        if price.contains(p.x, p.y) {
            let frac = 1. - f64::from(p.y - price.y) / f64::from(price.height);
            c.y = Some(m.cursor_coordinate(false, frac)?);
            c.screen_y = Some(p.y);
        } else if let Some(panel) = g.candle_plot()
            && panel.volume.contains(p.x, p.y)
            && panel.max_volume > 0
        {
            c.volume = Some(
                (1. - f64::from(p.y - panel.volume.y) / f64::from(panel.volume.height))
                    .clamp(0., 1.)
                    * panel.max_volume as f64,
            );
            c.screen_y = Some(p.y);
        } else if let Some(panel) = g.candle_plot() {
            for (name, axis) in [("RSI", panel.rsi), ("MACD", panel.macd)] {
                if let Some(axis) = axis
                    && axis.bounds.contains(p.x, p.y)
                {
                    c.oscillator = Some((name, axis.value_at(p.y)));
                    c.screen_y = Some(p.y);
                }
            }
        }
        return Ok(Some(c));
    }
    if let Some(panel) = g.candle_plot() {
        let n = panel.glyphs.partition_point(|g| g.center < p.x);
        let Some(glyph) = panel.glyphs[n.saturating_sub(1)..(n + 1).min(panel.glyphs.len())]
            .iter()
            .min_by(|a, b| (a.center - p.x).abs().total_cmp(&(b.center - p.x).abs()))
        else {
            return Ok(None);
        };
        c.screen_x = glyph.center;
        c.x = (glyph.bucket.first_time + glyph.bucket.last_time) as f64 * 0.5;
        c.candle = Some(glyph.bucket);
        c.indicators = glyph.indicators;
        return Ok(Some(c));
    }
    if m.is_indexed_scatter() {
        let Some(mark) = g.hit_test(p, 10.).and_then(|key| g.mark(key)) else {
            return Ok(None);
        };
        c.screen_x = mark.position.x;
        c.x = m.sample(mark.key).unwrap().x;
        c.marks.push(mark);
        return Ok(Some(c));
    }
    // Ordinary geometry is bounded. Look up original X by key once for all
    // series, without walking a series again for each mark.
    let mut values = Vec::new();
    if let Some(candidates) = g.indexed_rollover(c.x) {
        for mark in candidates {
            if let Some(point) = m.sample(mark.key) {
                values.push((point.x, mark));
            }
        }
    } else {
        let marks: std::collections::HashMap<_, _> = g.points.iter().map(|m| (m.key, *m)).collect();
        for row in m.headers() {
            for point in &row.points {
                let key = ChartPointKey {
                    series: row.id,
                    point: point.id,
                };
                if let Some(mark) = marks.get(&key) {
                    values.push((point.x, *mark));
                }
            }
        }
    }
    let mut best = f64::INFINITY;
    for &(x, _) in &values {
        let distance = (m.x_fraction(x)? - fraction).abs();
        if distance < best || (distance == best && x < c.x) {
            best = distance;
            c.x = x;
        }
    }
    if !best.is_finite() {
        return Ok(None);
    }
    c.screen_x = plot.x + plot.width * m.x_fraction(c.x)? as f32;
    for (x, mark) in values {
        if x == c.x && !c.marks.iter().any(|m| m.key.series == mark.key.series) {
            c.marks.push(mark);
        }
    }
    Ok(Some(c))
}
