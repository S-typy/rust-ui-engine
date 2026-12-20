use super::*;
use rust_desktop_ui_core::StrokeSegment;

pub(super) fn status(settings: &GaugeSettings, bounds: Rect, clip: Rect) -> GaugeDisplayStatus {
    let (width, height) = match settings.view {
        GaugeView::Circular => (220.0, 220.0),
        GaugeView::Linear => (240.0, 140.0),
        GaugeView::Digital | GaugeView::State => (160.0, 80.0),
    };
    if bounds.width >= width
        && bounds.height >= height
        && bounds.x >= clip.x - 0.01
        && bounds.y >= clip.y - 0.01
        && bounds.x + bounds.width <= clip.x + clip.width + 0.01
        && bounds.y + bounds.height <= clip.y + clip.height + 0.01
    {
        GaugeDisplayStatus::Full
    } else {
        GaugeDisplayStatus::Compact
    }
}
#[allow(clippy::too_many_arguments)]
fn text(
    scene: &mut Scene,
    engine: &mut TextEngine,
    text: &str,
    bounds: Rect,
    clip: Rect,
    color: Color,
    size: f32,
) -> Result<(), ControlError> {
    if bounds.width <= 0.0 || bounds.height < 12.0 {
        return Ok(());
    }
    let mut run = TextRun::new(text, bounds, color, size.min(bounds.height / 1.35));
    run.clip = clip;
    run.align = TextAlign::Center;
    if size >= 20. {
        run.weight = 600;
    }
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
fn polar(center: Point, radius: f32, fraction: f64) -> Point {
    let angle = (135.0 + fraction * 270.0).to_radians();
    Point::new(
        center.x + radius * angle.cos() as f32,
        center.y + radius * angle.sin() as f32,
    )
}
#[allow(clippy::too_many_arguments)]
fn arc(
    scene: &mut Scene,
    center: Point,
    radius: f32,
    from: f64,
    to: f64,
    width: f32,
    clip: Rect,
    color: Color,
) {
    let count = ((to - from) * 64.0).ceil().max(1.0) as usize;
    let segments: Vec<_> = (0..count)
        .map(|i| StrokeSegment {
            start: polar(center, radius, from + (to - from) * i as f64 / count as f64),
            end: polar(
                center,
                radius,
                from + (to - from) * (i + 1) as f64 / count as f64,
            ),
        })
        .collect();
    for chunk in segments.chunks(rust_desktop_ui_core::MAX_STROKE_SEGMENTS) {
        scene.stroke_path(chunk, clip, width, color);
    }
}
fn state_caption(
    engine: &mut TextEngine,
    content: &str,
    area: Rect,
    color: Color,
    size: f32,
    weight: u16,
) -> Result<(TextRun, f32), ControlError> {
    let mut run = TextRun::new(content, area, color, size);
    run.weight = weight;
    run.wrap = false;
    let fitted = engine
        .fit_text(
            &run,
            &[],
            rust_desktop_ui_core::TextTrimming::CharacterEllipsis,
            Some(1),
        )
        .map_err(|e| ControlError::Text(e.to_string()))?;
    let mut run = fitted.run;
    run.bounds.y += (area.height - fitted.measured.height).max(0.) * 0.5;
    Ok((run, fitted.measured.width.min(area.width)))
}

// The value and the state travel as a unit when the host changes height.
fn state_badge(
    scene: &mut Scene,
    engine: &mut TextEngine,
    label: &str,
    area: Rect,
    clip: Rect,
    ink: Color,
    theme: Theme,
) -> Result<(), ControlError> {
    let (mut run, width) = state_caption(
        engine,
        label,
        Rect::new(0., area.y, area.width - 22., area.height),
        ink,
        13.,
        600,
    )?;
    let pill_width = (width.ceil() + 22.).min(area.width);
    let pill = Rect::new(
        area.x + (area.width - pill_width) * 0.5,
        area.y,
        pill_width,
        area.height,
    );
    if theme.is_high_contrast() {
        scene.rounded_stroke(pill, clip, area.height * 0.5, 1., ink);
    } else {
        scene.rounded_fill(
            pill,
            clip,
            area.height * 0.5,
            Color {
                a: if theme.is_dark() { 0.16 } else { 0.09 },
                ..ink
            },
        );
    }
    run.bounds.x = pill.x + 11.;
    run.bounds.width = pill_width - 22.;
    run.clip = clip;
    scene.text(run);
    Ok(())
}

impl Controls {
    fn gauge_color(&self, tone: GaugeTone) -> Color {
        if self.theme.is_high_contrast() {
            return self.theme.tokens().text;
        }
        let colors = self.theme.indicator_colors();
        match tone {
            GaugeTone::Neutral => self.theme.tokens().muted,
            GaugeTone::Accent => self.theme.tokens().focus,
            GaugeTone::Good => colors.success,
            GaugeTone::Warning => colors.warning,
            GaugeTone::Danger => colors.danger,
        }
    }
    pub(super) fn paint_gauge(
        &mut self,
        id: WidgetId,
        bounds: Rect,
        clip: Rect,
    ) -> Result<bool, ControlError> {
        let Some(state) = self.gauges.get(&id) else {
            return Ok(false);
        };
        let Some(clip) = clip.intersection(bounds) else {
            return Ok(true);
        };
        let s = &state.settings;
        let fg = self.theme.tokens().text;
        let muted = self.theme.tokens().muted;
        let accent = self.theme.tokens().focus;
        let tone = self.gauge_color(s.active_range().map_or(GaugeTone::Neutral, |r| r.tone));
        if status(s, bounds, clip) == GaugeDisplayStatus::Compact {
            text(
                &mut self.scene,
                &mut self.engine,
                &state.semantic_value,
                clip,
                clip,
                fg,
                13.0,
            )?;
            return Ok(true);
        }
        let pointer = if s.active_range().is_some() {
            tone
        } else {
            accent
        };
        match s.view {
            GaugeView::Digital => {
                let middle = bounds.y + bounds.height * 0.5;
                let h = (bounds.height - 34.).min(60.);
                text(
                    &mut self.scene,
                    &mut self.engine,
                    &state.value_text,
                    Rect::new(
                        bounds.x + 8.,
                        middle - (h + 30.) * 0.5,
                        bounds.width - 16.,
                        h,
                    ),
                    clip,
                    fg,
                    40.,
                )?;
                state_badge(
                    &mut self.scene,
                    &mut self.engine,
                    s.state_label(),
                    Rect::new(
                        bounds.x + 8.,
                        middle + (h - 18.) * 0.5,
                        bounds.width - 16.,
                        24.,
                    ),
                    clip,
                    tone,
                    self.theme,
                )?;
            }
            GaugeView::State
                if self.theme.uses_fluent_shades() || self.theme.is_high_contrast() =>
            {
                let enabled = self.is_enabled(id);
                let chrome = self.theme.chrome();
                let center = bounds.y + bounds.height * 0.5;
                let area = Rect::new(0., center - 24., bounds.width - 64., 24.);
                let (mut label, label_width) = state_caption(
                    &mut self.engine,
                    s.state_label(),
                    area,
                    if enabled { fg } else { chrome.disabled_text },
                    16.,
                    600,
                )?;
                let (mut value, value_width) = state_caption(
                    &mut self.engine,
                    &state.value_text,
                    Rect::new(0., center, area.width, 24.),
                    if enabled { muted } else { chrome.disabled_text },
                    14.,
                    400,
                )?;
                // Center the glyph and both baselines as a single unit.
                let width = label_width.max(value_width).ceil().min(area.width);
                let x = bounds.x + (bounds.width - 48. - width) * 0.5;
                let mark = Rect::new(x, center - 18., 36., 36.);
                let fill = if enabled || self.theme.is_high_contrast() {
                    tone
                } else {
                    chrome.divider
                };
                let ink = if self.theme.is_high_contrast() {
                    self.theme.tokens().surface
                } else if enabled {
                    Theme::on_fill(fill)
                } else {
                    muted
                };
                self.scene.rounded_fill(mark, clip, 18., fill);
                let symbol = match s.active_range().map_or(GaugeTone::Neutral, |r| r.tone) {
                    GaugeTone::Neutral => appearance::StatusMark::Neutral,
                    GaugeTone::Accent => appearance::StatusMark::Accent,
                    GaugeTone::Good => appearance::StatusMark::Good,
                    GaugeTone::Warning => appearance::StatusMark::Warning,
                    GaugeTone::Danger => appearance::StatusMark::Danger,
                };
                appearance::state_symbol(
                    &mut self.scene,
                    symbol,
                    Rect::new(x + 8., center - 10., 20., 20.),
                    clip,
                    ink,
                );
                for run in [&mut label, &mut value] {
                    run.bounds.x = x + 48.;
                    run.bounds.width = width;
                    run.clip = clip;
                }
                self.scene.text(label);
                self.scene.text(value);
            }
            GaugeView::State => {
                self.scene.rounded_fill(
                    Rect::new(
                        bounds.x + 16.0,
                        bounds.y + bounds.height * 0.5 - 12.0,
                        24.0,
                        24.0,
                    ),
                    clip,
                    12.0,
                    tone,
                );
                text(
                    &mut self.scene,
                    &mut self.engine,
                    &state.value_text,
                    Rect::new(
                        bounds.x + 52.0,
                        bounds.y + 8.0,
                        bounds.width - 64.0,
                        bounds.height * 0.5 - 8.0,
                    ),
                    clip,
                    fg,
                    20.0,
                )?;
                text(
                    &mut self.scene,
                    &mut self.engine,
                    s.state_label(),
                    Rect::new(
                        bounds.x + 52.0,
                        bounds.y + bounds.height * 0.5,
                        bounds.width - 64.0,
                        bounds.height * 0.5 - 8.0,
                    ),
                    clip,
                    fg,
                    14.0,
                )?;
            }
            GaugeView::Linear => {
                let x = bounds.x + 30.;
                let width = bounds.width - 60.;
                let y = bounds.y + bounds.height * 0.44;
                let marker = x + width * s.fraction(s.value) as f32;
                // Keep both ends visible at the scale limits and align all ticks
                // with the same mapping as the live marker.
                self.scene.rounded_fill(
                    Rect::new(x - 4., y - 4., width + 8., 8.),
                    clip,
                    4.,
                    self.theme.chrome().divider,
                );
                for range in &s.ranges {
                    let left = x + width * s.fraction(range.start) as f32;
                    let right = x + width * s.fraction(range.end) as f32;
                    let gap = ((right - left) * 0.1).min(1.5);
                    self.scene.rounded_fill(
                        Rect::new(left + gap, y - 4., right - left - gap * 2., 8.),
                        clip,
                        2.,
                        self.gauge_color(range.tone),
                    );
                }
                let ticks = s.ticks();
                let intervals = ticks.iter().filter(|t| t.1).count().saturating_sub(1);
                let spacing = width / intervals.max(1) as f32;
                let stride = (51. / spacing).ceil().max(1.) as usize;
                let mut major = 0;
                for (value, is_major) in ticks {
                    let tx = x + width * s.fraction(value) as f32;
                    self.scene.stroke_path(
                        &[StrokeSegment {
                            start: Point::new(tx, y + 14.),
                            end: Point::new(tx, y + if is_major { 22. } else { 18. }),
                        }],
                        clip,
                        1.,
                        if is_major {
                            muted
                        } else {
                            self.theme.chrome().control_border
                        },
                    );
                    if is_major {
                        if major == intervals || (major % stride == 0 && tx <= x + width - 51.) {
                            let w = (spacing * stride as f32 - 2.).min(60.);
                            text(
                                &mut self.scene,
                                &mut self.engine,
                                &s.format_number(value),
                                Rect::new(tx - w * 0.5, y + 24., w, 18.),
                                clip,
                                muted,
                                12.,
                            )?;
                        }
                        major += 1;
                    }
                }
                for (r, brush) in [(10., fg), (8.5, self.theme.tokens().surface), (5., pointer)] {
                    self.scene.ellipse(
                        Rect::new(marker - r, y - r, 2. * r, 2. * r),
                        clip,
                        None,
                        brush,
                    );
                }
                let h = (bounds.height * 0.19).min(38.);
                let (mut value, measured) = state_caption(
                    &mut self.engine,
                    &state.value_text,
                    Rect::new(0., y - h - 14., width, h),
                    fg,
                    (h * 0.69).min(24.),
                    600,
                )?;
                let w = measured.ceil().min(width);
                value.bounds.x =
                    (marker - w * 0.5).clamp(bounds.x + 8., bounds.x + bounds.width - w - 8.);
                value.bounds.width = w;
                value.clip = clip;
                self.scene.text(value);
                let bottom = (y + 42. + bounds.y + bounds.height - 24.) * 0.5;
                state_badge(
                    &mut self.scene,
                    &mut self.engine,
                    s.state_label(),
                    Rect::new(bounds.x + 8., bottom, bounds.width - 16., 24.),
                    clip,
                    tone,
                    self.theme,
                )?;
            }
            GaugeView::Circular => {
                let radius = ((bounds.width - 100.) * 0.5).min((bounds.height - 94.) * 0.5);
                let center = Point::new(
                    bounds.x + bounds.width * 0.5,
                    bounds.y + (bounds.height - 50. - radius * 1.71) * 0.5 + radius,
                );
                let ticks = s.ticks();
                let intervals = ticks.iter().filter(|t| t.1).count().saturating_sub(1);
                let stride = intervals.div_ceil(5).max(1);
                let mut major = 0;
                arc(
                    &mut self.scene,
                    center,
                    radius,
                    0.,
                    1.,
                    8.,
                    clip,
                    self.theme.chrome().divider,
                );
                for range in &s.ranges {
                    let start = s.fraction(range.start);
                    let end = s.fraction(range.end);
                    let gap = (1.1 / f64::from(radius)).min((end - start) * 0.2);
                    let color = self.gauge_color(range.tone);
                    arc(
                        &mut self.scene,
                        center,
                        radius,
                        start + gap,
                        end - gap,
                        8.,
                        clip,
                        color,
                    );
                }
                for (value, is_major) in ticks {
                    let f = s.fraction(value);
                    self.scene.stroke_path(
                        &[StrokeSegment {
                            start: polar(center, radius - 9., f),
                            end: polar(center, radius - if is_major { 17. } else { 13. }, f),
                        }],
                        clip,
                        if is_major { 1.6 } else { 1. },
                        muted,
                    );
                    if is_major {
                        if major == intervals
                            || (major % stride == 0 && intervals - major >= stride)
                        {
                            let p = polar(center, radius + 19., f);
                            text(
                                &mut self.scene,
                                &mut self.engine,
                                &s.format_number(value),
                                Rect::new(p.x - 28., p.y - 9., 56., 18.),
                                clip,
                                muted,
                                12.,
                            )?;
                        }
                        major += 1;
                    }
                }
                let f = s.fraction(s.value);
                let tip = polar(center, radius - 7., f);
                self.scene.stroke_path(
                    &[StrokeSegment {
                        start: polar(center, -9., f),
                        end: tip,
                    }],
                    clip,
                    3.,
                    pointer,
                );
                for (r, brush) in [
                    (8., self.theme.tokens().surface),
                    (6., pointer),
                    (2.2, self.theme.tokens().surface),
                ] {
                    self.scene.ellipse(
                        Rect::new(center.x - r, center.y - r, r * 2., r * 2.),
                        clip,
                        None,
                        brush,
                    );
                }
                text(
                    &mut self.scene,
                    &mut self.engine,
                    &state.value_text,
                    Rect::new(
                        bounds.x + 6.,
                        bounds.y + bounds.height - 62.,
                        bounds.width - 12.,
                        34.,
                    ),
                    clip,
                    fg,
                    24.,
                )?;
                state_badge(
                    &mut self.scene,
                    &mut self.engine,
                    s.state_label(),
                    Rect::new(
                        bounds.x + 8.,
                        bounds.y + bounds.height - 26.,
                        bounds.width - 16.,
                        24.,
                    ),
                    clip,
                    tone,
                    self.theme,
                )?;
            }
        }
        Ok(true)
    }
}
