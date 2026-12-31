//! Indicator overlays and oscillator panels, shared by live scenes and print.
use super::*;

fn series_ink(theme: Theme, colors: ChartIndicatorColors, index: usize) -> Color {
    let c = match index {
        0 => colors.sma,
        1 => colors.ema,
        2..=4 => colors.bollinger,
        5 => colors.rsi,
        6 => colors.macd,
        7 => colors.signal,
        _ => None,
    };
    c.filter(|_| !theme.is_high_contrast())
        .map(Color::from)
        .unwrap_or_else(|| color(theme, [0, 1, 3, 3, 3, 3, 0, 1, 5][index]))
}

impl ChartIndicatorColors {
    /// Effective SMA, EMA, Bollinger, RSI, MACD and signal swatches, in order.
    pub fn resolved(self, theme: Theme) -> [Srgba8; 6] {
        [0, 1, 2, 5, 6, 7].map(|i| {
            let c = series_ink(theme, self, i);
            let channel = |v: f32| (v * 255.).round() as u8;
            Srgba8::new(channel(c.r), channel(c.g), channel(c.b), channel(c.a))
        })
    }
}

fn axis_y(axis: ChartIndicatorPanel, value: f64) -> f32 {
    let f = (axis.range.maximum - value) / (axis.range.maximum - axis.range.minimum);
    axis.bounds.y + axis.bounds.height * f as f32
}

impl ChartPainter<'_> {
    pub(super) fn study_rows(
        &self,
        rows: &mut Vec<(String, String, Color)>,
        v: ChartIndicatorValues,
        colors: ChartIndicatorColors,
    ) {
        for (i, (name, n)) in v.entries().into_iter().enumerate() {
            if i == 3 && v.middle == v.sma {
                continue;
            }
            if let Some(n) = n {
                rows.push((
                    name.into(),
                    ChartModel::format_number(n),
                    series_ink(self.theme, colors, i),
                ));
            }
        }
    }

    pub(super) fn paint_indicators(
        &mut self,
        model: &ChartModel,
        panel: &ChartCandlePlot,
        bounds: Rect,
        clip: Rect,
    ) -> Result<(), ControlError> {
        let Some(cfg) = model.indicators() else {
            return Ok(());
        };
        let colors = model.indicator_colors();
        let tokens = self.theme.tokens();
        let divider = self.theme.chrome().divider;
        if show_legend(model, bounds) {
            let width = ((bounds.width - 32.) / 4.).min(186.);
            let mut x = bounds.x + 16. + width;
            let y = bounds.y + 28.;
            for (name, i) in [
                (cfg.sma.map(|n| format!("SMA {n}")), 0),
                (cfg.ema.map(|n| format!("EMA {n}")), 1),
                (
                    cfg.bollinger
                        .map(|(n, k)| format!("BB {n} · {}σ", ChartModel::format_number(k))),
                    2,
                ),
            ] {
                if let Some(name) = name {
                    self.scene.rounded_fill(
                        Rect::new(x, y + 12., 18., 2.),
                        clip,
                        1.,
                        series_ink(self.theme, colors, i),
                    );
                    text(
                        self.scene,
                        self.engine,
                        &name,
                        Rect::new(x + 24., y, width - 28., 26.),
                        clip,
                        tokens.text,
                        13.,
                        TextAlign::Start,
                    )?;
                    x += width;
                }
            }
        }
        let mut axis_label = |scene: &mut Scene, s: &str, y: f32, ink: Color| {
            text(
                scene,
                self.engine,
                s,
                Rect::new(bounds.x + 2., y - 9., panel.price.x - bounds.x - 10., 18.),
                clip,
                ink,
                11.,
                TextAlign::End,
            )
        };
        if let (Some(axis), Some(n)) = (panel.rsi, cfg.rsi) {
            let r = axis.bounds;
            let y1 = axis_y(axis, 70.);
            let y2 = axis_y(axis, 30.);
            self.scene.rounded_fill(
                Rect::new(r.x, y1, r.width, y2 - y1),
                clip,
                0.,
                Color {
                    a: 0.07 * series_ink(self.theme, colors, 5).a,
                    ..series_ink(self.theme, colors, 5)
                },
            );
            for y in [y1, y2] {
                self.scene
                    .rounded_fill(Rect::new(r.x, y - 0.5, r.width, 1.), clip, 0., divider);
            }
            if r.height >= 66. {
                axis_label(self.scene, "70", y1, tokens.muted)?;
                axis_label(self.scene, "30", y2, tokens.muted)?;
            }
            axis_label(
                self.scene,
                &format!("RSI {n}"),
                r.y + r.height * 0.5,
                series_ink(self.theme, colors, 5),
            )?;
        }
        if let (Some(axis), Some((fast, slow, signal))) = (panel.macd, cfg.macd) {
            let r = axis.bounds;
            let baseline = axis_y(axis, 0.);
            self.scene.rounded_fill(
                Rect::new(r.x, baseline - 0.5, r.width, 1.),
                clip,
                0.,
                divider,
            );
            let name = if r.height >= 65. {
                format!("{fast} / {slow} / {signal}")
            } else {
                String::from("MACD")
            };
            if r.height >= 65. {
                axis_label(self.scene, "MACD", baseline - 8., tokens.text)?;
            }
            axis_label(
                self.scene,
                &name,
                baseline + if r.height >= 65. { 8. } else { 0. },
                tokens.muted,
            )?;
            if r.height >= 55. {
                let m = ChartModel::format_number(axis.range.maximum);
                axis_label(self.scene, &m, r.y + 6., tokens.muted)?;
                axis_label(
                    self.scene,
                    &format!("−{m}"),
                    r.y + r.height - 6.,
                    tokens.muted,
                )?;
            }
            let width = (r.width / panel.glyphs.len().max(1) as f32 * 0.58).clamp(1., 16.);
            for (i, g) in panel.glyphs.iter().enumerate() {
                if let Some(v) = g.indicators.and_then(|v| v.histogram) {
                    let y = axis_y(axis, v);
                    let mut w = width;
                    if i > 0 {
                        w = w.min(g.center - panel.glyphs[i - 1].center);
                    }
                    if let Some(next) = panel.glyphs.get(i + 1) {
                        w = w.min(next.center - g.center);
                    }
                    if let Some(bar) = r.intersection(Rect::new(
                        g.center - w * 0.5,
                        baseline.min(y),
                        w,
                        (baseline - y).abs(),
                    )) && let Some(bar) = bar.intersection(clip)
                    {
                        self.scene.fill(
                            bar,
                            Color {
                                a: 0.60,
                                ..price_ink(self.theme, v > 0.)
                            },
                        );
                    }
                }
            }
        }
        let mut segments = Vec::with_capacity(panel.glyphs.len());
        for i in [2, 3, 4, 0, 1, 5, 6, 7] {
            if i == 3 && cfg.sma == cfg.bollinger.map(|(n, _)| n) {
                continue;
            }
            let axis = match i {
                5 => panel.rsi,
                6 | 7 => panel.macd,
                _ => None,
            };
            let area = axis.map_or(panel.price, |a| a.bounds);
            let Some(clip) = area.intersection(clip) else {
                continue;
            };
            let mut previous = None;
            segments.clear();
            for g in &panel.glyphs {
                let point = g.indicators.and_then(|v| v.entries()[i].1).and_then(|v| {
                    let y = if let Some(axis) = axis {
                        axis_y(axis, v)
                    } else {
                        let f = model.y_fraction(v).ok()?;
                        area.y + area.height * (1. - f.clamp(-2., 3.) as f32)
                    };
                    Some(Point::new(g.center, y))
                });
                if let (Some((start, time)), Some(end)) = (previous, point)
                    && g.bucket.first_time - time <= panel.interval_ms * 2
                {
                    segments.push(StrokeSegment { start, end });
                }
                previous = point.map(|p| (p, g.bucket.last_time));
            }
            let mut ink = series_ink(self.theme, colors, i);
            let width = if (2..=4).contains(&i) {
                if !self.theme.is_high_contrast() {
                    ink.a *= 0.64;
                }
                1.15
            } else {
                1.8
            };
            for chunk in segments.chunks(rust_desktop_ui_core::MAX_STROKE_SEGMENTS) {
                self.scene.stroke_path(chunk, clip, width, ink);
            }
        }
        Ok(())
    }
}
