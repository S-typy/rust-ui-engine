use super::*;
#[path = "chart_indicator_paint.rs"]
mod indicator_paint;
use rust_desktop_ui_core::StrokeSegment;
// Inline settings may leave a narrow preview beside the editor. Preserve
// the financial panels and drop the legend before falling back to text.
fn show_legend(model: &ChartModel, bounds: Rect) -> bool {
    model.settings().legend && (model.candle_series().is_none() || bounds.width >= 520.)
}
pub(crate) fn plot(model: &ChartModel, b: Rect) -> Option<Rect> {
    if model.settings().view == ChartView::Sparkline {
        return (b.width >= 32.0 && b.height >= 24.0)
            .then(|| Rect::new(b.x + 8.0, b.y + 8.0, b.width - 16.0, b.height - 16.0));
    }
    let rows = if show_legend(model, b) {
        model.legend_labels().len().div_ceil(4)
    } else {
        0
    };
    let top = 36.0 + rows as f32 * 26.0;
    let min_width = if model.candle_series().is_some() {
        260.
    } else {
        520.
    };
    (b.width >= min_width && b.height >= 240.0 + rows as f32 * 26.0).then(|| {
        if model.family().is_some() && model.settings().view != ChartView::Heatmap {
            return Rect::new(b.x + 20.0, b.y + top, b.width - 40.0, b.height - top - 38.0);
        }
        let left = if model.settings().y_scale == ChartScale::UtcMilliseconds {
            112.0
        } else {
            82.0
        };
        Rect::new(
            b.x + left,
            b.y + top,
            b.width - left - 24.0,
            b.height - top - 84.0,
        )
    })
}
fn color(theme: Theme, index: usize) -> Color {
    if theme.is_high_contrast() {
        return theme.tokens().text;
    }
    let light = [
        Color::rgb(26, 105, 204),
        Color::rgb(205, 91, 24),
        Color::rgb(9, 137, 119),
        Color::rgb(129, 58, 179),
        Color::rgb(180, 35, 90),
        Color::rgb(55, 95, 115),
    ];
    let dark = [
        Color::rgb(92, 183, 255),
        Color::rgb(255, 167, 92),
        Color::rgb(88, 212, 168),
        Color::rgb(199, 152, 255),
        Color::rgb(255, 133, 176),
        Color::rgb(156, 202, 218),
    ];
    if theme.is_dark() {
        dark[index % dark.len()]
    } else {
        light[index % light.len()]
    }
}
fn price_ink(theme: Theme, rising: bool) -> Color {
    if theme.is_high_contrast() {
        return theme.tokens().text;
    }
    match (theme.is_dark(), rising) {
        (false, true) => Color::rgb(0, 122, 105),
        (false, false) => Color::rgb(200, 62, 70),
        (true, true) => Color::rgb(66, 214, 177),
        (true, false) => Color::rgb(255, 123, 128),
    }
}
fn paint_candles(scene: &mut Scene, theme: Theme, panel: &ChartCandlePlot, clip: Rect) {
    let tokens = theme.tokens();
    let mut fill = |r: Rect, c: Color| {
        if let Some(r) = r.intersection(clip) {
            scene.fill(r, c);
        }
    };
    let v = panel.volume;
    fill(
        Rect::new(v.x, v.y - 1., v.width, 1.),
        theme.chrome().divider,
    );
    fill(
        Rect::new(v.x, v.y + v.height - 1., v.width, 1.),
        theme.chrome().divider,
    );
    for g in &panel.glyphs {
        let rising = g.bucket.close > g.bucket.open;
        let ink = if g.bucket.close == g.bucket.open {
            tokens.muted
        } else {
            price_ink(theme, rising)
        };
        for rect in [g.wick, g.open_tick, g.close_tick].into_iter().flatten() {
            fill(rect, ink);
        }
        if let Some(r) = g.body {
            fill(r, ink);
            if rising && r.width >= 4. && r.height >= 4. {
                fill(
                    Rect::new(r.x + 1.4, r.y + 1.4, r.width - 2.8, r.height - 2.8),
                    tokens.surface,
                );
            }
        }
        if let Some(r) = g.volume {
            fill(
                r,
                Color {
                    a: if theme.is_high_contrast() { 1. } else { 0.58 },
                    ..ink
                },
            );
        }
    }
}

// A logarithmic ramp keeps sparse tails visible alongside concentrated peaks.
fn density_color(theme: Theme, t: f32) -> Color {
    let stops = if theme.is_high_contrast() {
        let c = theme.tokens();
        [c.surface, c.text, c.text, c.text]
    } else if theme.is_dark() {
        [
            Color::rgb(38, 63, 106),
            Color::rgb(42, 120, 204),
            Color::rgb(49, 203, 194),
            Color::rgb(255, 230, 121),
        ]
    } else {
        [
            Color::rgb(203, 232, 248),
            Color::rgb(81, 186, 202),
            Color::rgb(29, 109, 187),
            Color::rgb(49, 31, 114),
        ]
    };
    let f = if theme.is_high_contrast() {
        0.35 + 0.65 * t
    } else {
        t * 3.
    };
    let i = (f as usize).min(2);
    let mix = |a: f32, b: f32| a + (b - a) * (f - i as f32);
    let (a, b) = (stops[i], stops[i + 1]);
    Color {
        r: mix(a.r, b.r),
        g: mix(a.g, b.g),
        b: mix(a.b, b.b),
        a: 1.,
    }
}

#[allow(clippy::too_many_arguments)]
fn text(
    scene: &mut Scene,
    engine: &mut TextEngine,
    value: &str,
    bounds: Rect,
    clip: Rect,
    color: Color,
    size: f32,
    align: TextAlign,
) -> Result<(), ControlError> {
    if bounds.width <= 0.0 || bounds.height < 14.0 {
        return Ok(());
    }
    let mut run = TextRun::new(value, bounds, color, size);
    run.align = align;
    run.clip = clip;
    let mut fitted = engine
        .fit_text(
            &run,
            &[],
            rust_desktop_ui_core::TextTrimming::CharacterEllipsis,
            Some(1),
        )
        .map_err(|e| ControlError::Text(e.to_string()))?;
    let height = engine
        .prepare(&fitted.run, 1.0)
        .map_err(|e| ControlError::Text(e.to_string()))?
        .height;
    fitted.run.bounds.y += (bounds.height - height).max(0.0) * 0.5;
    scene.text(fitted.run);
    Ok(())
}
impl Controls {
    pub(super) fn paint_chart(
        &mut self,
        id: WidgetId,
        bounds: Rect,
        clip: Rect,
    ) -> Result<bool, ControlError> {
        let Some(entry) = self.charts.get(&id) else {
            return Ok(false);
        };
        let cursor = self.chart_cursor(id)?;
        let resizing = self.resizing_chart(id);
        let hover = self.chart_hover.filter(|(owner, _)| *owner == id);
        let geometry = if entry.model.candle_series().is_some() {
            self.chart_shared_geometry(id)?
        } else {
            None
        };
        let mut painter = ChartPainter {
            scene: &mut self.scene,
            engine: &mut self.engine,
            theme: self.theme,
        };
        painter.paint(
            &entry.model,
            bounds,
            clip,
            &entry.summary,
            self.runtime.focused() == Some(id),
        )?;
        if let Some(panel) = geometry.as_ref().and_then(|g| g.candle_plot()) {
            for divider in &panel.dividers {
                let b = divider.bounds;
                let active = resizing.is_some_and(|d| divider.same_pair(d))
                    || hover.is_some_and(|(_, p)| b.contains(p.x, p.y));
                let ink = if active {
                    color(self.theme, 0)
                } else {
                    self.theme.chrome().divider
                };
                let y = b.y + b.height * 0.5;
                if active {
                    painter
                        .scene
                        .rounded_fill(Rect::new(b.x, y - 0.5, b.width, 1.), clip, 0., ink);
                }
                painter.scene.rounded_fill(
                    Rect::new(b.x + b.width * 0.5 - 17., y - 1.5, 34., 3.),
                    clip,
                    1.5,
                    ink,
                );
            }
        }
        if let Some(cursor) = cursor
            && let Some(area) = plot(&entry.model, bounds)
        {
            painter.paint_cursor(
                &entry.model,
                &cursor,
                area,
                clip,
                entry.cursor.tooltip && id == cursor.source,
            )?;
        }
        Ok(true)
    }
}

pub(crate) fn paint_snapshot(
    scene: &mut Scene,
    engine: &mut TextEngine,
    theme: Theme,
    model: &ChartModel,
    bounds: Rect,
    summary: &str,
) -> Result<(), ControlError> {
    ChartPainter {
        scene,
        engine,
        theme,
    }
    .paint(model, bounds, bounds, summary, false)?;
    Ok(())
}

// A bar group is centered on its observation, not on the padded range endpoints.
// Use actual X values only if each label fits its own slot. Continuous axes
// and dense data keep the ticks supplied by the scale.
fn bar_labels(model: &ChartModel, plot: Rect) -> Option<Vec<(f64, f32)>> {
    if !matches!(
        model.settings().view,
        ChartView::Bar | ChartView::StackedBar
    ) {
        return None;
    }
    let range = model.x_range();
    let mut values: Vec<_> = model
        .series()
        .iter()
        .flat_map(|s| &s.points)
        .map(|p| p.x)
        .filter(|x| *x >= range.minimum && *x <= range.maximum)
        .collect();
    values.sort_by(f64::total_cmp);
    values.dedup();
    if values.is_empty() || values.len() as f32 * 32. > plot.width {
        return None;
    }
    let mut result = Vec::with_capacity(values.len());
    let mut edge = plot.x;
    for value in values {
        let center = plot.x + model.x_fraction(value).ok()? as f32 * plot.width;
        let width = (model.x_tick_label(value).ok()?.chars().count() as f32 * 8. + 12.).max(32.);
        if center - width * 0.5 < edge || center + width * 0.5 > plot.x + plot.width {
            return None;
        }
        result.push((value, width));
        edge = center + width * 0.5;
    }
    Some(result)
}

struct ChartPainter<'a> {
    scene: &'a mut Scene,
    engine: &'a mut TextEngine,
    theme: Theme,
}
impl ChartPainter<'_> {
    fn paint_cursor(
        &mut self,
        model: &ChartModel,
        cursor: &ChartCursor,
        area: Rect,
        clip: Rect,
        tooltip: bool,
    ) -> Result<(), ControlError> {
        let Some(clip) = clip.intersection(area) else {
            return Ok(());
        };
        let tokens = self.theme.tokens();
        let ink = if self.theme.is_high_contrast() {
            tokens.text
        } else {
            tokens.focus
        };
        let x = cursor.screen_x;
        let mut lines = vec![StrokeSegment {
            start: Point::new(x, area.y),
            end: Point::new(x, area.y + area.height),
        }];
        if let Some(y) = cursor.screen_y {
            lines.push(StrokeSegment {
                start: Point::new(area.x, y),
                end: Point::new(area.x + area.width, y),
            });
        }
        self.scene.stroke_path(&lines, clip, 1.2, ink);
        if cursor.screen_y.is_none()
            && cursor.marks.is_empty()
            && cursor.candle.is_none()
            && !tooltip
        {
            return Ok(());
        }
        let mut rows = Vec::new();
        let fmt = ChartModel::format_number;
        let timestamp = |x| {
            model
                .settings()
                .x_scale
                .format_value(x)
                .map_err(|e| ControlError::Invalid(e.to_string()))
        };
        let mut title = if model.settings().x_scale == ChartScale::UtcMilliseconds {
            timestamp(cursor.x)?
        } else {
            format!("X   {}", timestamp(cursor.x)?)
        };
        let dot = |scene: &mut Scene, p: Point, color| {
            scene.rounded_fill(
                Rect::new(p.x - 5., p.y - 5., 10., 10.),
                clip,
                5.,
                tokens.surface,
            );
            scene.rounded_fill(Rect::new(p.x - 3.5, p.y - 3.5, 7., 7.), clip, 3.5, color);
        };
        if let Some(y) = cursor.screen_y {
            dot(self.scene, Point::new(x, y), ink);
            if let Some(value) = cursor.y {
                rows.push((
                    "Y".to_owned(),
                    model
                        .settings()
                        .y_scale
                        .format_value(value)
                        .map_err(|e| ControlError::Invalid(e.to_string()))?,
                    ink,
                ));
            } else if let Some((name, value)) = cursor.oscillator {
                rows.push((name.into(), fmt(value), ink));
            } else if let Some(value) = cursor.volume {
                rows.push(("Объём".to_owned(), fmt(value), ink));
            }
        }
        if let Some(b) = cursor.candle {
            let color = price_ink(self.theme, b.close >= b.open);
            if b.count > 1 {
                title = format!(
                    "{} — {}",
                    &timestamp(b.first_time as f64)?[..19],
                    &timestamp(b.last_time as f64)?[..19]
                );
            }
            rows.extend([
                ("Открытие".into(), fmt(b.open), color),
                ("Максимум".into(), fmt(b.high), color),
                ("Минимум".into(), fmt(b.low), color),
                ("Закрытие".into(), fmt(b.close), color),
                ("Объём".into(), b.volume.to_string(), tokens.muted),
            ]);
            if b.count > 1 {
                rows.push(("Записей".into(), b.count.to_string(), tokens.muted));
            }
            if let Some(values) = cursor.indicators {
                self.study_rows(&mut rows, values, model.indicator_colors());
            }
            let geometry = model
                .shared_geometry(area)
                .map_err(|e| ControlError::Invalid(e.to_string()))?;
            let price_height = geometry.candle_plot().unwrap().price.height;
            if let Ok(f) = model.y_fraction(b.close)
                && (0.0..=1.0).contains(&f)
            {
                dot(
                    self.scene,
                    Point::new(x, area.y + price_height * (1. - f as f32)),
                    color,
                );
            }
        }
        for mark in &cursor.marks {
            let Some((i, series)) = model
                .headers()
                .iter()
                .enumerate()
                .find(|(_, s)| s.id == mark.key.series)
            else {
                continue;
            };
            let source = color(self.theme, i);
            dot(self.scene, mark.position, source);
            if let Some(y) = model.sample(mark.key).and_then(|p| p.y) {
                rows.push((
                    series.label.clone(),
                    model
                        .settings()
                        .y_scale
                        .format_value(y)
                        .map_err(|e| ControlError::Invalid(e.to_string()))?,
                    source,
                ));
            }
        }
        if !tooltip || clip.height < 58. || clip.width < 144. {
            return Ok(());
        }
        let limit = (((clip.height - 44.) / 21.).floor() as usize).max(1);
        if rows.len() > limit {
            let hidden = rows.len() + 1 - limit;
            rows.truncate(limit - 1);
            rows.push(("Ещё".into(), hidden.to_string(), tokens.muted));
        }
        let wide = cursor.candle.is_some_and(|b| b.count > 1);
        let width = (if wide {
            294_f32
        } else if model.settings().x_scale == ChartScale::UtcMilliseconds {
            232.
        } else {
            205.
        })
        .min(clip.width - 8.);
        let height = 36. + rows.len() as f32 * 21.;
        let left = if x + 14. + width <= clip.x + clip.width - 4. {
            x + 14.
        } else {
            x - 14. - width
        };
        let top = cursor.screen_y.map_or(clip.y + 9., |y| y - height * 0.5);
        let popup = Rect::new(
            left.clamp(
                clip.x + 4.,
                (clip.x + clip.width - width - 4.).max(clip.x + 4.),
            ),
            top.clamp(
                clip.y + 1.,
                (clip.y + clip.height - height - 1.).max(clip.y + 1.),
            ),
            width,
            height,
        );
        let x = popup.x;
        let y = popup.y;
        let radius = 7.;
        if !self.theme.is_high_contrast() {
            self.scene.rounded_fill(
                Rect::new(x - 2., y + 2., width + 4., height + 3.),
                clip,
                radius + 2.,
                Color {
                    r: 0.,
                    g: 0.,
                    b: 0.,
                    a: 0.11,
                },
            );
        }
        self.scene.rounded_fill(popup, clip, radius, tokens.surface);
        self.scene
            .rounded_stroke(popup, clip, radius, 1., self.theme.chrome().control_border);
        self.scene.rounded_fill(
            Rect::new(x + 10., y + 28., width - 20., 1.),
            clip,
            0.,
            self.theme.chrome().divider,
        );
        text(
            self.scene,
            self.engine,
            &title,
            Rect::new(x + 11., y + 3., width - 22., 23.),
            clip,
            tokens.text,
            12.,
            TextAlign::Start,
        )?;
        for (i, (label, value, source)) in rows.into_iter().enumerate() {
            let row = y + 31. + 21. * i as f32;
            self.scene
                .rounded_fill(Rect::new(x + 11., row + 7., 7., 7.), clip, 3.5, source);
            let split = if cursor.mode == ChartCursorMode::Crosshair && cursor.y.is_some() {
                40.
            } else {
                width * 0.53
            };
            text(
                self.scene,
                self.engine,
                &label,
                Rect::new(x + 25., row, split - 27., 21.),
                clip,
                tokens.muted,
                12.,
                TextAlign::Start,
            )?;
            text(
                self.scene,
                self.engine,
                &value,
                Rect::new(x + split, row, width - split - 11., 21.),
                clip,
                tokens.text,
                12.,
                TextAlign::End,
            )?;
        }
        Ok(())
    }
    fn paint(
        &mut self,
        model: &ChartModel,
        bounds: Rect,
        clip: Rect,
        summary: &str,
        focused: bool,
    ) -> Result<bool, ControlError> {
        let tokens = self.theme.tokens();
        let chrome = self.theme.chrome();
        let radius = self.theme.metrics().control_radius + 3.;
        self.scene
            .rounded_fill(bounds, clip, radius, tokens.surface);
        self.scene.rounded_stroke(
            bounds,
            clip,
            radius,
            if focused { 2. } else { 1. },
            if focused {
                tokens.focus
            } else {
                chrome.surface_border
            },
        );
        let Some(plot) = plot(model, bounds) else {
            text(
                self.scene,
                self.engine,
                &format!("Компактная диаграмма. {summary}"),
                Rect::new(
                    bounds.x + 8.0,
                    bounds.y + 4.0,
                    (bounds.width - 16.0).max(0.0),
                    (bounds.height - 8.0).max(0.0),
                ),
                clip,
                tokens.text,
                13.0,
                TextAlign::Start,
            )?;
            return Ok(true);
        };
        let geometry = model
            .shared_geometry(plot)
            .map_err(|e| ControlError::Invalid(e.to_string()))?;
        let plot_clip = clip
            .intersection(plot)
            .unwrap_or(Rect::new(plot.x, plot.y, 0.0, 0.0));
        let spark = model.settings().view == ChartView::Sparkline;
        if !spark {
            let price_height = geometry
                .candle_plot()
                .map_or(plot.height, |p| p.price.height);
            let mut rows = geometry.y_ticks.clone();
            let yr = model.y_range();
            if model.family().is_none()
                && model.settings().y_scale == ChartScale::Linear
                && yr.minimum < 0.
                && yr.maximum > 0.
                && !rows.contains(&0.)
            {
                let separation = (yr.maximum - yr.minimum) * 22. / f64::from(price_height);
                if yr.minimum.abs().min(yr.maximum) >= separation {
                    rows.retain(|v| v.abs() >= separation);
                    rows.push(0.);
                    rows.sort_by(f64::total_cmp);
                }
            }
            if model.candle_series().is_some() && rows.len() > 2 {
                let every = (((rows.len() - 1) as f32 * 23. / price_height).ceil() as usize).max(1);
                rows = rows.into_iter().step_by(every).collect();
            }
            for value in &rows {
                let fraction = model
                    .y_fraction(*value)
                    .map_err(|e| ControlError::Invalid(e.to_string()))?;
                let y = plot.y + (1.0 - fraction) as f32 * price_height;
                self.scene.stroke_path(
                    &[StrokeSegment {
                        start: Point::new(plot.x, y),
                        end: Point::new(plot.x + plot.width, y),
                    }],
                    clip,
                    1.0,
                    if *value == 0. {
                        chrome.control_border
                    } else {
                        chrome.divider
                    },
                );
                text(
                    self.scene,
                    self.engine,
                    &model
                        .y_tick_label(*value)
                        .map_err(|e| ControlError::Invalid(e.to_string()))?,
                    Rect::new(bounds.x + 2.0, y - 10.0, plot.x - bounds.x - 10.0, 20.0),
                    clip,
                    tokens.muted,
                    12.0,
                    TextAlign::End,
                )?;
            }
            let default_width = if model.settings().x_scale == ChartScale::UtcMilliseconds {
                100.
            } else {
                72.
            };
            let labels = bar_labels(model, plot).unwrap_or_else(|| {
                geometry
                    .x_ticks
                    .iter()
                    .map(|x| (*x, default_width))
                    .collect()
            });
            let mut last_end = f32::NEG_INFINITY;
            for (value, width) in labels {
                let fraction = model
                    .x_fraction(value)
                    .map_err(|e| ControlError::Invalid(e.to_string()))?;
                let x = plot.x + fraction as f32 * plot.width;
                let label_x =
                    (x - width * 0.5).clamp(bounds.x + 4., bounds.x + bounds.width - width - 4.);
                if model.candle_series().is_some() && label_x < last_end {
                    continue;
                }
                last_end = label_x + width;
                self.scene.stroke_path(
                    &[StrokeSegment {
                        start: Point::new(x, plot.y + plot.height),
                        end: Point::new(x, plot.y + plot.height + 4.0),
                    }],
                    clip,
                    1.0,
                    tokens.border,
                );
                text(
                    self.scene,
                    self.engine,
                    &model
                        .x_tick_label(value)
                        .map_err(|e| ControlError::Invalid(e.to_string()))?,
                    Rect::new(label_x, plot.y + plot.height + 6.0, width, 20.0),
                    clip,
                    tokens.muted,
                    12.0,
                    TextAlign::Center,
                )?;
            }
            text(
                self.scene,
                self.engine,
                &model.axis_titles()[1],
                Rect::new(bounds.x + 16., bounds.y + 5.0, bounds.width - 32., 24.0),
                clip,
                tokens.text,
                14.0,
                TextAlign::Start,
            )?;
            text(
                self.scene,
                self.engine,
                &model.axis_titles()[0],
                Rect::new(plot.x, plot.y + plot.height + 26.0, plot.width, 22.0),
                clip,
                tokens.text,
                13.0,
                TextAlign::Center,
            )?;
            if show_legend(model, bounds) {
                let labels = model.legend_labels();
                let columns = if model.indicators().is_some() {
                    4
                } else {
                    labels.len().clamp(1, 4)
                };
                let width = ((bounds.width - 32.) / columns as f32).min(186.);
                for (i, label) in labels.iter().enumerate() {
                    let x = bounds.x + 16.0 + (i % 4) as f32 * width;
                    let y = bounds.y + 28. + (i / 4) as f32 * 26.;
                    let ink = color(self.theme, i);
                    if geometry.candle_plot().is_some() {
                        for (offset, up) in [(0., true), (10., false)] {
                            let ink = price_ink(self.theme, up);
                            self.scene.rounded_fill(
                                Rect::new(x + offset + 3., y + 4., 1.4, 18.),
                                clip,
                                0.,
                                ink,
                            );
                            self.scene.rounded_fill(
                                Rect::new(x + offset, y + 7. + offset * 0.3, 7.4, 9.),
                                clip,
                                0.,
                                ink,
                            );
                        }
                    } else if matches!(
                        model.settings().view,
                        ChartView::Line | ChartView::Area | ChartView::StackedArea
                    ) {
                        self.scene
                            .rounded_fill(Rect::new(x, y + 12., 20., 2.), clip, 1., ink);
                        self.scene
                            .rounded_fill(Rect::new(x + 6., y + 9., 8., 8.), clip, 4., ink);
                    } else {
                        self.scene.rounded_fill(
                            Rect::new(x + 2., y + 7., 12., 12.),
                            clip,
                            if model.settings().view == ChartView::Bar {
                                3.
                            } else {
                                6.
                            },
                            ink,
                        );
                    }
                    text(
                        self.scene,
                        self.engine,
                        label,
                        Rect::new(x + 26., y, width - 32., 26.),
                        clip,
                        tokens.text,
                        13.0,
                        TextAlign::Start,
                    )?;
                }
            }
            self.scene.rounded_fill(
                Rect::new(
                    bounds.x + 14.,
                    bounds.y + bounds.height - 31.,
                    bounds.width - 28.,
                    1.,
                ),
                clip,
                0.,
                chrome.divider,
            );
            let info = geometry
                .scatter_description()
                .or_else(|| geometry.candle_description());
            let caption = if model.selected().is_none() {
                info.as_deref().unwrap_or(summary)
            } else {
                summary
            };
            text(
                self.scene,
                self.engine,
                caption,
                Rect::new(
                    bounds.x + 16.0,
                    bounds.y + bounds.height - 26.0,
                    bounds.width - 32.0,
                    22.0,
                ),
                clip,
                tokens.muted,
                12.0,
                TextAlign::Start,
            )?;
        }
        if let Some(panel) = geometry.candle_plot() {
            paint_candles(self.scene, self.theme, panel, plot_clip);
            self.paint_indicators(model, panel, bounds, clip)?;
            let area = panel.volume;
            if area.height >= 56. && panel.max_volume > 0 {
                let max = ChartModel::format_number(panel.max_volume as f64);
                for (value, y) in [(max.as_str(), area.y), ("0", area.y + area.height - 1.)] {
                    text(
                        self.scene,
                        self.engine,
                        value,
                        Rect::new(bounds.x + 2., y - 10., plot.x - bounds.x - 10., 20.),
                        clip,
                        tokens.muted,
                        11.,
                        TextAlign::End,
                    )?;
                }
            }
            let name = if area.height >= 34. {
                "Объём"
            } else {
                "V"
            };
            text(
                self.scene,
                self.engine,
                name,
                Rect::new(
                    bounds.x + 2.,
                    area.y + (area.height - 20.) * 0.5,
                    plot.x - bounds.x - 10.,
                    20.,
                ),
                clip,
                tokens.muted,
                12.,
                TextAlign::End,
            )?;
        }
        if model.family().is_some() {
            paint_regions(self.scene, self.engine, model, &geometry, clip, self.theme)?;
        }
        if let Some(peak) = geometry.density.iter().map(|cell| cell.count).max() {
            let log_peak = (peak.max(2) as f32).ln();
            for cell in &geometry.density {
                if let Some(rect) = cell.bounds.intersection(plot_clip) {
                    self.scene.fill(
                        rect,
                        density_color(self.theme, (cell.count as f32).ln() / log_peak),
                    );
                }
            }
            if show_legend(model, bounds) {
                let x = bounds.x + bounds.width - 293.;
                let y = bounds.y + 28.;
                text(
                    self.scene,
                    self.engine,
                    "Точек в ячейке",
                    Rect::new(x, y, 104., 26.),
                    clip,
                    tokens.muted,
                    12.,
                    TextAlign::Start,
                )?;
                text(
                    self.scene,
                    self.engine,
                    "1",
                    Rect::new(x + 104., y, 14., 26.),
                    clip,
                    tokens.text,
                    12.,
                    TextAlign::End,
                )?;
                for step in 0..28 {
                    let t = if peak == 1 { 0. } else { step as f32 / 27. };
                    if let Some(r) =
                        Rect::new(x + 124. + 3. * step as f32, y + 8., 3., 10.).intersection(clip)
                    {
                        self.scene.fill(r, density_color(self.theme, t));
                    }
                }
                text(
                    self.scene,
                    self.engine,
                    &peak.to_string(),
                    Rect::new(x + 214., y, 69., 26.),
                    clip,
                    tokens.text,
                    12.,
                    TextAlign::Start,
                )?;
            }
        }
        // Fill all series before drawing lines/markers, so selection anchors
        // remain visible even where independent areas overlap.
        for (i, series) in model.headers().iter().enumerate() {
            let source = color(self.theme, i);
            let weight = if self.theme.is_high_contrast() {
                0.22
            } else {
                0.30
            };
            let brush = Color {
                r: tokens.surface.r + (source.r - tokens.surface.r) * weight,
                g: tokens.surface.g + (source.g - tokens.surface.g) * weight,
                b: tokens.surface.b + (source.b - tokens.surface.b) * weight,
                a: 1.0,
            };
            let mut contours = Vec::new();
            let mut edges = 0;
            for area in geometry
                .areas
                .iter()
                .filter(|a| a.start.series == series.id)
            {
                if edges + area.contour.len() > rust_desktop_ui_core::MAX_FILL_EDGES {
                    self.scene
                        .fill_path(rust_desktop_ui_core::FillPath {
                            contours: std::mem::take(&mut contours),
                            clip: plot_clip,
                            rule: rust_desktop_ui_core::FillRule::NonZero,
                            color: brush,
                        })
                        .map_err(|e| ControlError::Invalid(e.into()))?;
                    edges = 0;
                }
                edges += area.contour.len();
                contours.push(area.contour.clone());
            }
            if !contours.is_empty() {
                self.scene
                    .fill_path(rust_desktop_ui_core::FillPath {
                        contours,
                        clip: plot_clip,
                        rule: rust_desktop_ui_core::FillRule::NonZero,
                        color: brush,
                    })
                    .map_err(|e| ControlError::Invalid(e.into()))?;
            }
        }
        // Complete all stacked spans before drawing any selection marker.
        // Otherwise a later segment can cover the marker on their shared edge.
        for (i, series) in model.headers().iter().enumerate() {
            for bar in geometry.bars.iter().filter(|v| v.key.series == series.id) {
                self.scene.rounded_fill(
                    bar.bounds,
                    plot_clip,
                    if model.settings().view == ChartView::Bar {
                        3.
                    } else {
                        0.
                    },
                    color(self.theme, i),
                );
            }
        }
        let selected = model.selected().and_then(|key| geometry.mark(key));
        if let Some(p) = selected
            && !spark
        {
            let ink = if self.theme.is_high_contrast() {
                tokens.text
            } else {
                Color {
                    a: 0.65,
                    ..tokens.muted
                }
            };
            let dashes: Vec<_> = (0..((plot.height / 9.).ceil() as usize).min(1024))
                .map(|index| {
                    let y = plot.y + index as f32 * 9.;
                    StrokeSegment {
                        start: Point::new(p.position.x, y),
                        end: Point::new(p.position.x, y + 3.),
                    }
                })
                .collect();
            for chunk in dashes.chunks(rust_desktop_ui_core::MAX_STROKE_SEGMENTS) {
                self.scene.stroke_path(chunk, plot_clip, 1., ink);
            }
        }
        // Lines are grouped by series during layout. Stacked areas are emitted
        // in category order, so only that view needs a gather pass.
        let mut segments = geometry.segments.as_slice();
        let mut lines = Vec::new();
        for (i, s) in model.headers().iter().enumerate() {
            let color = color(self.theme, i);
            lines.clear();
            let stroke = |v: &ChartLine| StrokeSegment {
                start: v.start,
                end: v.end,
            };
            if model.settings().view == ChartView::StackedArea {
                lines.extend(segments.iter().filter(|v| v.series == s.id).map(stroke));
            } else {
                let end = segments.partition_point(|v| v.series == s.id);
                lines.extend(segments[..end].iter().map(stroke));
                segments = &segments[end..];
            }
            for chunk in lines.chunks(rust_desktop_ui_core::MAX_STROKE_SEGMENTS) {
                self.scene
                    .stroke_path(chunk, plot_clip, if spark { 2. } else { 2.6 }, color)
            }
        }
        // Paint selected points last, including when observations coincide.
        let bars = matches!(
            model.settings().view,
            ChartView::Bar | ChartView::StackedBar
        );
        let roomy =
            !spark && geometry.points.len() as f32 * 7. < plot.width * model.headers().len() as f32;
        let line = matches!(
            model.settings().view,
            ChartView::Line | ChartView::Sparkline
        );
        let isolated = &geometry.isolated;
        let marks = geometry
            .points
            .chunk_by(|a, b| a.key.series == b.key.series)
            .flat_map(|group| {
                let show = !line
                    || match model.marker_mode() {
                        ChartMarkerMode::All => true,
                        ChartMarkerMode::Auto => group.len() as f32 * 7. < plot.width,
                        ChartMarkerMode::Selected => false,
                    };
                let i = model
                    .headers()
                    .iter()
                    .position(|s| s.id == group[0].key.series);
                group.iter().filter_map(move |p| {
                    let single =
                        model.marker_mode() == ChartMarkerMode::Auto && isolated.contains(&p.key);
                    (Some(p.key) != model.selected() && !bars && (show || single))
                        .then_some((i?, *p))
                })
            });
        let active = selected.and_then(|m| {
            let i = model.headers().iter().position(|s| s.id == m.key.series)?;
            Some((i, m))
        });
        for (i, mark) in marks.chain(active) {
            let ink = color(self.theme, i);
            let p = mark.position;
            let circle = |radius| Rect::new(p.x - radius, p.y - radius, radius * 2., radius * 2.);
            if Some(mark.key) == model.selected() {
                self.scene.rounded_fill(circle(7.), clip, 7., tokens.text);
                self.scene
                    .rounded_fill(circle(5.5), clip, 5.5, tokens.surface);
            } else if roomy {
                self.scene.ellipse(circle(5.), clip, None, tokens.surface);
            }
            let radius = if roomy || bars {
                3.6
            } else if spark {
                2.4
            } else {
                3.
            };
            self.scene.rounded_fill(circle(radius), clip, radius, ink);
        }
        Ok(true)
    }
}

fn paint_regions(
    scene: &mut Scene,
    engine: &mut TextEngine,
    model: &ChartModel,
    geometry: &ChartGeometry,
    clip: Rect,
    theme: Theme,
) -> Result<(), ControlError> {
    let tokens = theme.tokens();
    let Some(plot_clip) = clip.intersection(geometry.plot) else {
        return Ok(());
    };
    let pie = match model.family() {
        Some(ChartFamily::Pie(slices)) => {
            Some((slices, slices.iter().map(|s| s.value).sum::<f64>()))
        }
        _ => None,
    };
    for region in &geometry.regions {
        let mut brush = color(theme, region.color_index);
        let hierarchy = matches!(
            model.settings().view,
            ChartView::Treemap | ChartView::Sunburst
        );
        let flow_link = model.settings().view == ChartView::Sankey && region.key.series == 1;
        if hierarchy || flow_link {
            let t = if flow_link {
                0.27
            } else {
                match region.depth {
                    0 => 0.16,
                    1 => 0.56,
                    depth => (0.86 - (depth - 2) as f32 * 0.06).max(0.56),
                }
            };
            brush = Color {
                r: tokens.surface.r + (brush.r - tokens.surface.r) * t,
                g: tokens.surface.g + (brush.g - tokens.surface.g) * t,
                b: tokens.surface.b + (brush.b - tokens.surface.b) * t,
                a: 1.0,
            };
        }
        if let Some(intensity) = region.intensity {
            // Opaque interpolation avoids seams where adjacent cells meet.
            let t = 0.12 + intensity * 0.88;
            brush = Color {
                r: tokens.surface.r + (brush.r - tokens.surface.r) * t,
                g: tokens.surface.g + (brush.g - tokens.surface.g) * t,
                b: tokens.surface.b + (brush.b - tokens.surface.b) * t,
                a: 1.0,
            };
        }
        match &region.shape {
            ChartRegionShape::Rectangle(bounds) => {
                scene.rounded_fill(*bounds, plot_clip, 0.0, brush);
                if region.intensity.is_some() || hierarchy {
                    scene.rounded_stroke(*bounds, plot_clip, 0.0, 0.5, tokens.surface);
                }
                if bounds.width >= 38.0 && bounds.height >= 22.0 {
                    let label_bounds = Rect::new(
                        bounds.x + 3.0,
                        region.anchor.y - 11.0,
                        bounds.width - 6.0,
                        22.0,
                    );
                    let ink = Theme::on_fill(brush);
                    text(
                        scene,
                        engine,
                        &region.label,
                        label_bounds,
                        plot_clip,
                        ink,
                        12.0,
                        TextAlign::Center,
                    )?;
                }
            }
            ChartRegionShape::Polygon(points) => {
                scene
                    .fill_path(region.path(points, plot_clip, brush))
                    .map_err(|e| ControlError::Invalid(e.into()))?;
                if let Some((slices, total)) = pie {
                    // Label only sectors that can contain the complete percentage.
                    let share = slices[region.color_index].value / total;
                    let p = region.anchor;
                    if share >= 0.08
                        && [(-24., -12.), (24., -12.), (24., 12.), (-24., 12.)]
                            .into_iter()
                            .all(|(dx, dy)| {
                                region.contains(Point::new(p.x + dx, p.y + dy), geometry.plot)
                            })
                    {
                        text(
                            scene,
                            engine,
                            &format!("{:.0} %", share * 100.),
                            Rect::new(p.x - 24., p.y - 12., 48., 24.),
                            plot_clip,
                            Theme::on_fill(brush),
                            14.,
                            TextAlign::Center,
                        )?;
                    }
                }
                if matches!(model.settings().view, ChartView::Sunburst | ChartView::Pie) {
                    let edges: Vec<_> = points
                        .iter()
                        .copied()
                        .zip(points.iter().copied().cycle().skip(1))
                        .map(|(start, end)| StrokeSegment { start, end })
                        .collect();
                    for chunk in edges.chunks(rust_desktop_ui_core::MAX_STROKE_SEGMENTS) {
                        scene.stroke_path(chunk, plot_clip, 1.0, tokens.surface);
                    }
                }
            }
        }
    }
    if let Some(region) = geometry
        .regions
        .iter()
        .find(|r| Some(r.key) == model.selected())
    {
        if let ChartRegionShape::Rectangle(bounds) = region.shape {
            scene.rounded_stroke(bounds, plot_clip, 0.0, 2.0, tokens.text);
        } else {
            let mut p = region.anchor;
            if pie.is_some() {
                let plot = geometry.plot;
                p.x += (p.x - plot.x - plot.width * 0.5) * 0.68;
                p.y += (p.y - plot.y - plot.height * 0.5) * 0.68;
            }
            scene.rounded_fill(
                Rect::new(p.x - 7.0, p.y - 7.0, 14.0, 14.0),
                plot_clip,
                7.0,
                tokens.text,
            );
            scene.rounded_fill(
                Rect::new(p.x - 4.0, p.y - 4.0, 8.0, 8.0),
                plot_clip,
                4.0,
                tokens.surface,
            );
        }
    }
    if let Some(ChartFamily::Heatmap {
        columns,
        rows,
        cells,
    }) = model.family()
    {
        let p = geometry.plot;
        if model.settings().legend {
            let lo = cells.iter().filter_map(|c| c.value).reduce(f64::min);
            let hi = cells.iter().filter_map(|c| c.value).reduce(f64::max);
            if let (Some(lo), Some(hi)) = (lo, hi) {
                let base = color(theme, 0);
                for i in 0..8 {
                    let mix = 0.12 + 0.88 * i as f32 / 7.;
                    let swatch = Color {
                        r: tokens.surface.r + (base.r - tokens.surface.r) * mix,
                        g: tokens.surface.g + (base.g - tokens.surface.g) * mix,
                        b: tokens.surface.b + (base.b - tokens.surface.b) * mix,
                        a: 1.,
                    };
                    scene.rounded_fill(
                        Rect::new(p.x + i as f32 * 12., p.y - 22., 11., 11.),
                        clip,
                        2.,
                        swatch,
                    );
                }
                text(
                    scene,
                    engine,
                    &format!(
                        "Значение: {} … {}",
                        ChartModel::format_number(lo),
                        ChartModel::format_number(hi)
                    ),
                    Rect::new(p.x + 106., p.y - 28.0, p.width - 106., 22.0),
                    clip,
                    tokens.text,
                    13.0,
                    TextAlign::Start,
                )?;
            }
        }
        for (i, row) in rows.iter().enumerate() {
            let height = p.height / rows.len() as f32;
            if height >= 18.0 {
                text(
                    scene,
                    engine,
                    &row.label,
                    Rect::new(p.x - 78.0, p.y + i as f32 * height, 72.0, height),
                    clip,
                    tokens.text,
                    12.0,
                    TextAlign::End,
                )?;
            }
        }
        for (i, column) in columns.iter().enumerate() {
            let width = p.width / columns.len() as f32;
            if width >= 28.0 {
                text(
                    scene,
                    engine,
                    &column.label,
                    Rect::new(p.x + i as f32 * width, p.y + p.height + 4.0, width, 22.0),
                    clip,
                    tokens.text,
                    12.0,
                    TextAlign::Center,
                )?;
            }
        }
    }
    if let Some(ChartFamily::Flow { nodes, .. }) = model.family() {
        let p = geometry.plot;
        for region in geometry.regions.iter().filter(|r| r.key.series == 0) {
            let ChartRegionShape::Rectangle(bounds) = region.shape else {
                continue;
            };
            let label = &nodes
                .iter()
                .find(|n| n.id == region.key.point)
                .unwrap()
                .label;
            let right_side = bounds.x < p.x + p.width * 0.5;
            let width = 110.0f32.min((p.width / 8.0).max(36.0));
            let x = if right_side {
                bounds.x + bounds.width + 4.0
            } else {
                bounds.x - width - 4.0
            };
            if bounds.height >= 18.0 {
                text(
                    scene,
                    engine,
                    label,
                    Rect::new(x, region.anchor.y - 11.0, width, 22.0),
                    plot_clip,
                    tokens.text,
                    12.0,
                    if right_side {
                        TextAlign::Start
                    } else {
                        TextAlign::End
                    },
                )?;
            }
        }
    }
    Ok(())
}
