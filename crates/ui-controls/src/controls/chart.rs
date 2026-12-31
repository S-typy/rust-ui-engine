//! Read-only chart data with independent pointer/keyboard point selection.
use super::*;
#[path = "chart_cursor.rs"]
mod cursor;
#[path = "chart_navigation_view.rs"]
mod navigation;
pub use cursor::{ChartCursor, ChartCursorMode, ChartCursorSettings};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChartDisplayStatus {
    Full,
    Compact,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChartSelectionChange {
    pub control: WidgetId,
    pub previous: Option<ChartPointKey>,
    pub selected: Option<ChartPointKey>,
}
pub(super) struct ChartState {
    pub model: ChartModel,
    pub cursor: ChartCursorSettings,
    pub summary: String,
    pub event: Option<ChartSelectionChange>,
}
#[derive(Clone, Copy)]
pub(super) struct ChartPress {
    owner: WidgetId,
    key: Option<ChartPointKey>,
    pan: Option<ChartPan>,
    resize: Option<ChartResize>,
}
#[derive(Clone, Copy)]
struct ChartResize {
    plot: Rect,
    start: f32,
    divider: ChartPanelDivider,
}
#[derive(Clone, Copy)]
struct ChartPan {
    start: Point,
    plot: Rect,
    x: ChartRange,
    y: ChartRange,
    original_x: Option<ChartRange>,
    original_y: Option<ChartRange>,
}
fn error(e: impl std::fmt::Display) -> ControlError {
    ControlError::Invalid(e.to_string())
}
impl Controls {
    fn chart_summary(model: &ChartModel) -> String {
        if let Some(key) = model.selected() {
            model.describe(key).unwrap()
        } else if let Some(data) = model.candle_series() {
            format!("{} · Записей {}", data.label(), data.len())
        } else if model.family().is_some() {
            "Элемент не выбран".into()
        } else {
            format!("Точка не выбрана. Серий: {}", model.headers().len())
        }
    }
    fn preflight_chart(
        &mut self,
        model: &ChartModel,
        style: &LayoutStyle,
        bounds: Rect,
    ) -> Result<String, ControlError> {
        let summary = Self::chart_summary(model);
        self.preflight_new_editor_text(&format!("Компактная диаграмма. {summary}"), style, false)?;
        let titles = model.axis_titles();
        for value in std::iter::once(summary.as_str())
            .chain(model.headers().iter().map(|s| s.label.as_str()))
            .chain([titles[0].as_str(), titles[1].as_str()])
        {
            if value.contains(['\u{2028}', '\u{2029}']) {
                return Err(error("Chart labels must be single-line"));
            }
            self.preflight_new_editor_text(value, style, false)?;
        }
        for series in model.headers() {
            self.preflight_new_editor_text(
                &format!(
                    "Компактная диаграмма. {}: X -1.797e308, Y -1.797e308; интервал -1.797e308 … -1.797e308",
                    series.label
                ),
                style,
                false,
            )?;
        }
        if let Some(family) = model.family() {
            for label in family.labels() {
                self.preflight_new_editor_text(label, style, false)?;
            }
        }
        for value in model.x_ticks().map_err(error)? {
            self.preflight_new_editor_text(
                &model.x_tick_label(value).map_err(error)?,
                style,
                false,
            )?;
        }
        for value in model.y_ticks().map_err(error)? {
            self.preflight_new_editor_text(
                &model.y_tick_label(value).map_err(error)?,
                style,
                false,
            )?;
        }
        if let Some(plot) = chart_paint::plot(model, bounds) {
            model.shared_geometry(plot).map_err(error)?;
        }
        Ok(summary)
    }
    pub fn chart(
        &mut self,
        parent: WidgetId,
        model: ChartModel,
        mut style: LayoutStyle,
    ) -> Result<WidgetId, ControlError> {
        if style.width == Length::Auto {
            style.width = Length::Px(640.0)
        }
        if style.height == Length::Auto {
            style.height = Length::Px(if model.settings().view == ChartView::Sparkline {
                80.0
            } else {
                400.0
            })
        }
        style.padding = Edges::all(0.0);
        let summary = self.preflight_chart(&model, &style, Rect::new(0.0, 0.0, 640.0, 400.0))?;
        let id = self.transparent_panel(parent, style)?;
        self.set_role(id, Role::Group);
        self.edit_props(id, |p| p.focusable = true)?;
        self.controls.get_mut(&id).unwrap().label = "Диаграмма".into();
        self.charts.insert(
            id,
            ChartState {
                cursor: ChartCursorSettings::default(),
                model,
                summary,
                event: None,
            },
        );
        self.scene_dirty = true;
        Ok(id)
    }
    pub(super) fn chart_accessible_description(&self, id: WidgetId) -> Option<String> {
        let mut value = self.chart_semantic_value(id).map(str::to_owned);
        if self
            .chart_model(id)
            .is_some_and(|m| m.is_indexed_scatter() || m.candle_series().is_some())
            && let Ok(Some(geometry)) = self.chart_shared_geometry(id)
            && let Some(description) = geometry
                .scatter_description()
                .or_else(|| geometry.candle_description())
            && let Some(value) = &mut value
        {
            value.push_str(&format!(". {description}"));
        }
        if let Some(m) = self.chart_model(id)
            && let Some(key) = m.selected()
            && let Some(row) = m.indicators_at(key)
            && let Some(value) = &mut value
        {
            for (name, number) in row.entries() {
                if let Some(n) = number {
                    value.push_str(&format!(". {name} {}", ChartModel::format_number(n)));
                }
            }
        }
        if let Some(range) = self.chart_view_description(id)
            && let Some(value) = &mut value
        {
            value.push_str(&format!(". {range}"));
        }
        match (value, self.badge_description(id)) {
            (Some(a), Some(b)) => Some(format!("{a}. {b}")),
            (Some(a), None) => Some(a),
            (None, b) => b,
        }
    }
    /// Readable manual viewport bounds and axis scale context, separate
    /// from the selected raw observation.
    pub fn chart_view_description(&self, id: WidgetId) -> Option<String> {
        let model = self.chart_model(id)?;
        let settings = model.settings();
        let scales = [("X", settings.x_scale), ("Y", settings.y_scale)]
            .into_iter()
            .filter_map(|(name, scale)| (scale == ChartScale::Log10).then_some(name))
            .collect::<Vec<_>>();
        let mut context = if scales.is_empty() {
            String::new()
        } else {
            format!(
                "Логарифмическая шкала (основание 10): {}",
                scales.join(", ")
            )
        };
        let times = [("X", settings.x_scale), ("Y", settings.y_scale)]
            .into_iter()
            .filter_map(|(name, scale)| (scale == ChartScale::UtcMilliseconds).then_some(name))
            .collect::<Vec<_>>();
        if !times.is_empty() {
            if !context.is_empty() {
                context.push_str(". ");
            }
            context.push_str(&format!(
                "Временная шкала UTC, миллисекунды: {}",
                times.join(", ")
            ));
        }
        if settings.x_range.is_none() && settings.y_range.is_none() {
            return (!context.is_empty()).then_some(context);
        }
        let suffix = if context.is_empty() {
            context
        } else {
            format!(". {context}")
        };
        let x = model.x_range();
        let y = model.y_range();
        Some(format!(
            "Видимый диапазон: X {} … {}; Y {} … {}{suffix}",
            settings.x_scale.format_value(x.minimum).ok()?,
            settings.x_scale.format_value(x.maximum).ok()?,
            settings.y_scale.format_value(y.minimum).ok()?,
            settings.y_scale.format_value(y.maximum).ok()?,
        ))
    }
    pub fn chart_model(&self, id: WidgetId) -> Option<&ChartModel> {
        self.charts.get(&id).map(|s| &s.model)
    }
    pub fn chart_semantic_value(&self, id: WidgetId) -> Option<&str> {
        self.charts.get(&id).map(|s| s.summary.as_str())
    }
    pub fn chart_display_status(&self, id: WidgetId) -> Option<ChartDisplayStatus> {
        Some(
            if chart_paint::plot(self.chart_model(id)?, self.runtime.bounds(id)?).is_some() {
                ChartDisplayStatus::Full
            } else {
                ChartDisplayStatus::Compact
            },
        )
    }
    pub fn chart_geometry(&self, id: WidgetId) -> Result<Option<ChartGeometry>, ControlError> {
        Ok(self.chart_shared_geometry(id)?.map(|g| (*g).clone()))
    }
    /// Reuse the same view snapshot used by the painter and pointer input.
    pub fn chart_shared_geometry(
        &self,
        id: WidgetId,
    ) -> Result<Option<std::sync::Arc<ChartGeometry>>, ControlError> {
        let m = self.chart_model(id).ok_or_else(|| error("Not a Chart"))?;
        let Some(bounds) = self.runtime.bounds(id) else {
            return Ok(None);
        };
        chart_paint::plot(m, bounds)
            .map(|p| m.shared_geometry(p).map_err(error))
            .transpose()
    }
    /// Notify the chart when the host device scale changes.
    pub fn set_chart_pixel_scale(
        &mut self,
        id: WidgetId,
        scale: f32,
    ) -> Result<bool, ControlError> {
        let entry = self
            .charts
            .get_mut(&id)
            .ok_or_else(|| error("Not a Chart"))?;
        let changed = entry.model.set_pixel_scale(scale).map_err(error)?;
        self.scene_dirty |= changed;
        Ok(changed)
    }
    /// Apply the latest complete OHLC snapshot from the same stream.
    pub fn update_chart_candles(
        &mut self,
        id: WidgetId,
        data: ChartCandleSeries,
    ) -> Result<bool, ControlError> {
        let mut next = self
            .chart_model(id)
            .ok_or_else(|| error("Not a Chart"))?
            .clone();
        if !next.update_candle_stream(data).map_err(error)? {
            return Ok(false);
        }
        self.publish_chart_view(id, next, false)?;
        Ok(true)
    }
    /// Apply a coalesced stream frame, retaining the current gesture and view.
    pub fn update_chart_stream(
        &mut self,
        id: WidgetId,
        data: ChartDataSeries,
    ) -> Result<bool, ControlError> {
        let mut next = self
            .chart_model(id)
            .ok_or_else(|| error("Not a Chart"))?
            .clone();
        if !next.update_stream(data).map_err(error)? {
            return Ok(false);
        }
        self.publish_chart_view(id, next, false)?;
        let entry = self.charts.get_mut(&id).unwrap();
        if entry
            .event
            .is_some_and(|e| e.selected != entry.model.selected())
        {
            entry.event = None;
        }
        Ok(true)
    }
    /// Return the X viewport to the newest samples and cancel any captured gesture.
    pub fn follow_chart_latest(
        &mut self,
        id: WidgetId,
        count: usize,
    ) -> Result<bool, ControlError> {
        let mut next = self
            .chart_model(id)
            .ok_or_else(|| error("Not a Chart"))?
            .clone();
        if !next.follow_latest(count).map_err(error)? {
            return Ok(false);
        }
        self.publish_chart_view(id, next, true)?;
        Ok(true)
    }
    pub fn set_chart_model(&mut self, id: WidgetId, model: ChartModel) -> Result<(), ControlError> {
        if !self.charts.contains_key(&id) {
            return Err(error("Not a Chart"));
        }
        let style = self
            .runtime
            .tree()
            .node(id)
            .ok_or_else(|| error("Removed Chart"))?
            .props
            .style
            .clone();
        let summary = self.preflight_chart(
            &model,
            &style,
            self.runtime
                .bounds(id)
                .unwrap_or(Rect::new(0.0, 0.0, 640.0, 400.0)),
        )?;
        self.cancel_chart_owner(id)?;
        self.charts.insert(
            id,
            ChartState {
                cursor: self.charts[&id].cursor,
                model,
                summary,
                event: None,
            },
        );
        self.scene_dirty = true;
        Ok(())
    }
    pub fn set_chart_selected(
        &mut self,
        id: WidgetId,
        key: Option<ChartPointKey>,
    ) -> Result<(), ControlError> {
        self.select_chart(id, key, false)
    }
    fn select_chart(
        &mut self,
        id: WidgetId,
        key: Option<ChartPointKey>,
        user: bool,
    ) -> Result<(), ControlError> {
        let entry = self.charts.get(&id).ok_or_else(|| error("Not a Chart"))?;
        let previous = entry.model.selected();
        if previous == key {
            if !user {
                self.cancel_chart_owner(id)?;
            }
            return Ok(());
        }
        let mut model = entry.model.clone();
        if !user
            && let Some(resize) = self
                .chart_press
                .filter(|p| p.owner == id)
                .and_then(|p| p.resize)
        {
            model
                .set_panel_layout(resize.divider.layout_after(0.))
                .map_err(error)?;
        }
        if !user
            && let Some(pan) = self
                .chart_press
                .filter(|p| p.owner == id)
                .and_then(|p| p.pan)
        {
            model
                .set_view_ranges(pan.original_x, pan.original_y)
                .map_err(error)?;
        }
        model.select(key).map_err(error)?;
        let summary = Self::chart_summary(&model);
        self.measure_text(&summary, 4096.0, false)?;
        self.measure_text(&format!("Компактная диаграмма. {summary}"), 4096.0, false)?;
        if !user {
            self.cancel_chart_owner(id)?;
        }
        let entry = self.charts.get_mut(&id).unwrap();
        entry.model = model;
        entry.summary = summary;
        if user {
            let previous = entry.event.map(|e| e.previous).unwrap_or(previous);
            entry.event = (previous != key).then_some(ChartSelectionChange {
                control: id,
                previous,
                selected: key,
            });
        } else {
            entry.event = None
        }
        self.scene_dirty = true;
        Ok(())
    }
    pub fn take_chart_selection_changes(&mut self) -> Vec<ChartSelectionChange> {
        self.charts
            .values_mut()
            .filter_map(|s| s.event.take())
            .collect()
    }
    pub(super) fn resizing_chart(&self, id: WidgetId) -> Option<ChartPanelDivider> {
        self.chart_press
            .filter(|p| p.owner == id)?
            .resize
            .map(|r| r.divider)
    }

    fn cancel_chart_owner(&mut self, id: WidgetId) -> Result<(), ControlError> {
        if self.chart_press.is_some_and(|p| p.owner == id) {
            self.cancel_chart_interaction()?;
        }
        Ok(())
    }
    pub(super) fn cancel_chart_interaction(&mut self) -> Result<(), ControlError> {
        if let Some(p) = self.chart_press.take() {
            if self.runtime.captured() == Some(p.owner) {
                self.runtime.apply(Mutation::CapturePointer(None))?;
            }
            if let Some(resize) = p.resize
                && self.runtime.tree().contains(p.owner)
                && let Some(model) = self.chart_model(p.owner)
            {
                let mut next = model.clone();
                next.set_panel_layout(resize.divider.layout_after(0.))
                    .map_err(error)?;
                self.publish_chart_view(p.owner, next, false)?;
            }
            if let Some(pan) = p.pan
                && self.runtime.tree().contains(p.owner)
                && let Some(model) = self.chart_model(p.owner)
            {
                let mut next = model.clone();
                next.set_view_ranges(pan.original_x, pan.original_y)
                    .map_err(error)?;
                self.publish_chart_view(p.owner, next, false)?;
            }
        }
        Ok(())
    }
    pub(super) fn sync_charts(&mut self) -> Result<(), ControlError> {
        self.prune_chart_cursor();
        if let Some(p) = self.chart_press
            && (!self.is_enabled(p.owner)
                || self.runtime.captured() != Some(p.owner)
                || p.resize
                    .is_some_and(|r| self.chart_plot(p.owner) != Some(r.plot))
                || p.pan
                    .is_some_and(|pan| self.chart_plot(p.owner) != Some(pan.plot)))
        {
            self.cancel_chart_interaction()?;
        }
        self.charts
            .retain(|id, _| self.runtime.tree().node(*id).is_some());
        Ok(())
    }
    pub(super) fn chart_before_input(&mut self, event: &InputEvent) -> Result<bool, ControlError> {
        if matches!(
            event,
            InputEvent::WindowFocused(false)
                | InputEvent::KeyDown {
                    key: Key::Escape,
                    ..
                }
        ) && self.chart_press.is_some()
        {
            self.cancel_chart_interaction()?;
            return Ok(matches!(event, InputEvent::KeyDown { .. }));
        }
        self.sync_charts()?;
        if self.popup.is_some() && matches!(event, InputEvent::KeyDown { .. }) {
            return Ok(false);
        }
        if let InputEvent::PointerDown { position, .. } = event
            && self.popup.is_some()
            && self
                .runtime
                .hit_test(*position)
                .is_some_and(|id| self.charts.contains_key(&id))
        {
            self.popup_pointer_down(*position)?;
            self.update(self.viewport)?;
        }
        if self.chart_navigation_input(event)? {
            return Ok(true);
        }
        if let Some(p) = self.chart_press {
            match event {
                InputEvent::PointerUp {
                    position,
                    button: PointerButton::Primary,
                    ..
                } => {
                    self.cancel_chart_interaction()?;
                    if self.runtime.hit_test(*position) == Some(p.owner)
                        && self.is_enabled(p.owner)
                        && self
                            .runtime
                            .bounds(p.owner)
                            .zip(self.runtime.clip(p.owner))
                            .and_then(|(b, c)| b.intersection(c))
                            .is_some_and(|r| r.contains(position.x, position.y))
                    {
                        let hit = self
                            .chart_shared_geometry(p.owner)?
                            .and_then(|g| g.hit_test(*position, 10.0));
                        if hit == p.key {
                            self.select_chart(p.owner, hit, true)?;
                        }
                    }
                    return Ok(true);
                }
                InputEvent::PointerMoved { .. } => return Ok(true),
                _ => {}
            }
        }
        match event {
            InputEvent::PointerDown {
                position,
                button: PointerButton::Primary,
                ..
            } => {
                let id = self
                    .runtime
                    .hit_test(*position)
                    .filter(|id| self.charts.contains_key(id) && self.is_enabled(*id));
                if let Some(id) = id {
                    if self.chart_display_status(id) == Some(ChartDisplayStatus::Compact) {
                        return Ok(false);
                    }
                    let key = self
                        .chart_shared_geometry(id)?
                        .and_then(|g| g.hit_test(*position, 10.0));
                    if !self.try_popup_focus(id)? {
                        return Ok(false);
                    }
                    self.synchronize_editor_focus()?;
                    self.runtime.apply(Mutation::CapturePointer(Some(id)))?;
                    self.chart_press = Some(ChartPress {
                        owner: id,
                        key,
                        pan: None,
                        resize: None,
                    });
                    return Ok(true);
                }
            }
            InputEvent::KeyDown { key, modifiers, .. }
                if !modifiers.alt && !modifiers.control && !modifiers.super_key =>
            {
                if let Some(id) = self
                    .runtime
                    .focused()
                    .filter(|id| self.charts.contains_key(id) && self.is_enabled(*id))
                {
                    let model = self.chart_model(id).unwrap();
                    let geometry = self.chart_shared_geometry(id)?;
                    let selected = match key {
                        Key::Escape => Some(None),
                        Key::Home | Key::End => Some(
                            geometry
                                .as_ref()
                                .and_then(|g| g.navigate(None, *key == Key::End)),
                        ),
                        Key::ArrowRight | Key::ArrowDown | Key::ArrowLeft | Key::ArrowUp => {
                            let back = matches!(key, Key::ArrowLeft | Key::ArrowUp)
                                && model.selected().is_some();
                            Some(
                                geometry
                                    .as_ref()
                                    .and_then(|g| g.navigate(model.selected(), back)),
                            )
                        }
                        _ => None,
                    };
                    if let Some(selected) = selected {
                        self.select_chart(id, selected, true)?;
                        return Ok(true);
                    }
                }
            }
            _ => {}
        }
        Ok(false)
    }
}
