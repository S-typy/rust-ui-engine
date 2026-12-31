use rust_desktop_ui_controls::{
    ChartCandle, ChartCandleSeries, ChartCandleStream, ChartCursorMode, ChartCursorSettings,
    ChartError, ChartIndicators, ChartModel, ChartPointKey, ChartRange, ChartScale, ChartSettings,
    ChartView, Controls, Theme,
    printing::{ChartPrintOptions, export_pdf, from_chart},
};
use rust_desktop_ui_core::{InputEvent, LayoutStyle, Length, Point, Rect, Size};
use rust_desktop_ui_text::TextEngine;
use std::sync::Arc;

fn candle(i: usize) -> ChartCandle {
    let v = 120. + (i as f64 * 0.13).sin() * 7. + ((i * 37) % 17) as f64;
    ChartCandle {
        time: (i as i64 - 100) * 60000,
        open: v - 0.1,
        high: v + 1.,
        low: v - 1.,
        close: v,
        volume: i as u64 + 1,
    }
}
fn key(i: usize) -> ChartPointKey {
    ChartPointKey {
        series: 7,
        point: candle(i).time,
    }
}
fn source(n: usize) -> ChartCandleSeries {
    ChartCandleSeries::new(7, "OHLC", (0..n).map(candle).collect()).unwrap()
}
fn model(bars: ChartCandleSeries) -> ChartModel {
    let mut m = ChartModel::from_candles(
        bars,
        ChartSettings {
            view: ChartView::Candlestick,
            x_scale: ChartScale::UtcMilliseconds,
            ..Default::default()
        },
    )
    .unwrap();
    m.set_indicators(Some(ChartIndicators::default())).unwrap();
    m
}
fn viewport(a: usize, b: usize) -> ChartRange {
    ChartRange {
        minimum: candle(a).time as f64 - 30000.,
        maximum: candle(b).time as f64 + 30000.,
    }
}
fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-8, "{a} != {b}");
}
fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len() as f64
}
fn smoothed(y: &[f64], n: usize, weight: f64) -> Vec<f64> {
    let mut out = vec![mean(&y[..n])];
    for v in &y[n..] {
        out.push(out.last().unwrap() * (1. - weight) + weight * v);
    }
    out
}

#[test]
fn raw_closes_match_independent_window_and_recurrence_calculations() {
    let m = model(source(1049));
    let y = (0..1049).map(|i| candle(i).close).collect::<Vec<_>>();
    let ema = smoothed(&y, 20, 2. / 21.);
    let fast = smoothed(&y, 12, 2. / 13.);
    let slow = smoothed(&y, 26, 2. / 27.);
    let macd = fast[14..]
        .iter()
        .zip(slow)
        .map(|(a, b)| a - b)
        .collect::<Vec<_>>();
    let signal = smoothed(&macd, 9, 0.2);
    let changes = y.windows(2).map(|p| p[1] - p[0]).collect::<Vec<_>>();
    let gains = smoothed(
        &changes.iter().map(|d| d.max(0.)).collect::<Vec<_>>(),
        14,
        1. / 14.,
    );
    let losses = smoothed(
        &changes.iter().map(|d| (-d).max(0.)).collect::<Vec<_>>(),
        14,
        1. / 14.,
    );
    for i in 0..y.len() {
        let v = m.indicators_at(key(i)).unwrap();
        assert_eq!(v.time, key(i).point);
        if i >= 19 {
            let w = &y[i + 1 - 20..=i];
            let avg = mean(w);
            let sd = (w.iter().map(|v| (v - avg).powi(2)).sum::<f64>() / 20.).sqrt();
            close(v.sma.unwrap(), avg);
            close(v.ema.unwrap(), ema[i - 19]);
            close(v.middle.unwrap(), avg);
            close(v.upper.unwrap(), avg + 2. * sd);
            close(v.lower.unwrap(), avg - 2. * sd);
        } else {
            assert_eq!(
                (v.sma, v.ema, v.middle, v.upper, v.lower),
                (None, None, None, None, None)
            );
        }
        if i >= 14 {
            let j = i - 14;
            close(v.rsi.unwrap(), 100. * gains[j] / (gains[j] + losses[j]));
        } else {
            assert!(v.rsi.is_none());
        }
        if i >= 25 {
            close(v.macd.unwrap(), macd[i - 25]);
        } else {
            assert!(v.macd.is_none());
        }
        if i >= 33 {
            close(v.signal.unwrap(), signal[i - 33]);
            close(v.histogram.unwrap(), macd[i - 25] - signal[i - 33]);
        } else {
            assert!(v.signal.is_none() && v.histogram.is_none());
        }
    }
    assert!(m.indicators_at(key(1049)).is_none());
}

#[test]
fn constant_rising_falling_and_custom_periods_are_well_defined() {
    for (delta, rsi) in [(0., 50.), (1., 100.), (-1., 0.)] {
        let bars = (0..150)
            .map(|i| {
                let v = 1e9 + delta * i as f64;
                ChartCandle {
                    open: v,
                    low: v,
                    high: v,
                    close: v,
                    ..candle(i)
                }
            })
            .collect();
        let mut m = model(ChartCandleSeries::new(7, "Test", bars).unwrap());
        m.set_indicators(Some(ChartIndicators {
            sma: Some(1),
            ema: Some(3),
            bollinger: Some((3, 1.)),
            rsi: Some(2),
            macd: Some((2, 4, 1)),
        }))
        .unwrap();
        let v = m.indicators_at(key(148)).unwrap();
        assert_eq!(v.sma, Some(1e9 + 148. * delta));
        assert_eq!(v.ema, Some(1e9 + 147. * delta));
        assert_eq!(v.rsi, Some(rsi));
        assert_eq!(v.histogram, Some(0.));
        assert_eq!(
            v.upper,
            Some(1e9 + 147. * delta + delta.abs() * (2f64 / 3.).sqrt())
        );
    }
}

#[test]
fn invalid_options_and_disabled_studies_leave_chart_data_intact() {
    let mut m = model(source(80));
    let area = Rect::new(0., 0., 720., 420.);
    let original = m.shared_geometry(area).unwrap();
    let default = ChartIndicators::default();
    for invalid in [
        ChartIndicators {
            ema: Some(0),
            ..default
        },
        ChartIndicators {
            bollinger: Some((2, f64::NAN)),
            ..default
        },
        ChartIndicators {
            macd: Some((26, 12, 9)),
            ..default
        },
        ChartIndicators {
            rsi: Some(usize::MAX),
            ..default
        },
    ] {
        assert_eq!(
            m.set_indicators(Some(invalid)),
            Err(ChartError::InvalidRange)
        );
        assert!(Arc::ptr_eq(&original, &m.shared_geometry(area).unwrap()));
    }
    assert!(!m.set_indicators(Some(default)).unwrap());
    assert!(
        m.set_indicators(Some(ChartIndicators {
            rsi: None,
            macd: None,
            ..default
        }))
        .unwrap()
    );
    let g = m.shared_geometry(area).unwrap();
    assert!(g.candle_plot().unwrap().rsi.is_none() && g.candle_plot().unwrap().macd.is_none());
    assert!(m.set_indicators(None).unwrap());
    assert_eq!(m.indicators_at(key(50)), None);
    assert_eq!(m.candle(key(50)), Some(&candle(50)));
    assert_eq!(
        ChartModel::new(vec![], Default::default())
            .unwrap()
            .set_indicators(Some(default)),
        Err(ChartError::InvalidView)
    );
}

#[test]
fn corrected_open_bar_and_coalesced_growth_match_rebuilds_across_checkpoint_edges() {
    let stream = ChartCandleStream::new(source(0));
    let mut m = model(stream.snapshot());
    for end in [1, 33, 127, 128, 129, 255, 256, 257, 513, 640, 1024, 32770] {
        let start = stream.snapshot().len();
        let old = m.clone();
        let previous = old.indicators_at(key(start.saturating_sub(1)));
        if start > 0 {
            let mut last = candle(start - 1);
            last.close = last.low;
            stream.publish(&[last]).unwrap();
        }
        stream
            .publish(&(start..end).map(candle).collect::<Vec<_>>())
            .unwrap();
        let next = stream.take_pending().unwrap();
        assert!(m.update_candle_stream(next.clone()).unwrap());
        let check = model(next);
        for i in [start.saturating_sub(1), start, end - 1] {
            assert_eq!(m.indicators_at(key(i)), check.indicators_at(key(i)));
        }
        assert_eq!(old.indicators_at(key(start.saturating_sub(1))), previous);
        assert_eq!(m.y_range(), check.y_range());
    }
}

#[test]
fn aggregation_uses_the_last_source_time_and_zoom_keeps_prior_history() {
    let mut m = model(source(20000));
    let area = Rect::new(0., 0., 840., 500.);
    let full = m.shared_geometry(area).unwrap();
    let p = full.candle_plot().unwrap();
    assert!(p.glyphs.len() < 200);
    for g in &p.glyphs {
        assert_eq!(g.indicators.unwrap().time, g.bucket.last_time);
        assert_eq!(
            g.indicators,
            m.indicators_at(ChartPointKey {
                series: 7,
                point: g.bucket.last_time
            })
        );
    }
    let before = m.indicators_at(key(19000));
    m.set_view_ranges(Some(viewport(19000, 19070)), None)
        .unwrap();
    let detail = m.shared_geometry(area).unwrap();
    let p = detail.candle_plot().unwrap();
    assert_eq!(p.glyphs[0].indicators, before);
    for g in &p.glyphs {
        let v = g.indicators.unwrap();
        assert!(v.upper.unwrap() <= m.y_range().maximum && v.lower.unwrap() >= m.y_range().minimum);
    }
    let mut s = m.settings().clone();
    s.view = ChartView::Ohlc;
    m.replace_candles(m.candle_series().unwrap().clone(), s)
        .unwrap();
    assert_eq!(m.indicators_at(key(19000)), before);
    assert!(m.indicators().is_some());
}

#[test]
fn separate_panel_scales_share_time_pointer_selection_and_print_geometry() {
    let mut m = model(source(220));
    m.set_view_ranges(Some(viewport(150, 219)), None).unwrap();
    let mut ui = Controls::new(Theme::FluentDark).unwrap();
    let id = ui
        .chart(
            ui.root(),
            m,
            LayoutStyle {
                width: Length::Percent(1.),
                height: Length::Percent(1.),
                ..Default::default()
            },
        )
        .unwrap();
    let size = Size::new(1100., 760.);
    ui.update(size).unwrap();
    let geo = ui.chart_shared_geometry(id).unwrap().unwrap();
    let p = geo.candle_plot().unwrap();
    let rsi = p.rsi.unwrap();
    let macd = p.macd.unwrap();
    assert!(p.price.y + p.price.height < p.volume.y);
    assert!(p.volume.y + p.volume.height < rsi.bounds.y);
    assert!(rsi.bounds.y + rsi.bounds.height < macd.bounds.y);
    let g = &p.glyphs[23];
    for (name, axis, mid) in [("RSI", rsi, 50.), ("MACD", macd, 0.)] {
        let position = Point::new(g.center, axis.bounds.y + axis.bounds.height * 0.5);
        assert_eq!(geo.hit_test(position, 4.), Some(key(173)));
        ui.set_chart_cursor(
            id,
            ChartCursorSettings {
                mode: ChartCursorMode::Crosshair,
                ..Default::default()
            },
        )
        .unwrap();
        ui.dispatch(InputEvent::PointerMoved { position }).unwrap();
        let cursor = ui.chart_cursor(id).unwrap().unwrap();
        let (label, value) = cursor.oscillator.unwrap();
        assert_eq!(name, label);
        assert!((value - mid).abs() < 0.0001);
        assert!(cursor.y.is_none() && cursor.volume.is_none());
        ui.set_chart_cursor(
            id,
            ChartCursorSettings {
                mode: ChartCursorMode::Rollover,
                ..Default::default()
            },
        )
        .unwrap();
        let cursor = ui.chart_cursor(id).unwrap().unwrap();
        assert_eq!(cursor.indicators, g.indicators);
        assert_eq!(cursor.x, g.bucket.last_time as f64);
        ui.update(size).unwrap();
    }
    assert!(ui.take_chart_selection_changes().is_empty());
    ui.set_chart_selected(id, Some(key(173))).unwrap();
    ui.update(size).unwrap();
    let desc = ui
        .semantics()
        .into_iter()
        .find(|n| n.id == id)
        .unwrap()
        .description
        .unwrap();
    assert!(desc.contains("MACD") && desc.contains("RSI"));
    let mut text = TextEngine::new();
    let pages = from_chart(
        ui.chart_model(id).unwrap(),
        &mut text,
        "Indicators",
        ChartPrintOptions::default(),
        || false,
    )
    .unwrap();
    assert!(
        pages.pages()[0]
            .scene
            .texts
            .iter()
            .any(|r| r.text.contains("RSI"))
    );
    assert!(
        export_pdf(&pages, &mut text, || false)
            .unwrap()
            .starts_with(b"%PDF")
    );
}

#[test]
fn proportional_layout_reserves_hidden_panels_and_clamps_neighbors() {
    use rust_desktop_ui_controls::ChartPanelLayout;
    for invalid in [
        [0.1, 0.3, 0.3, 0.3],
        [0.2, 0.1, 0.1, 0.1],
        [f32::NAN, 0.2, 0.3, 0.2],
        [0.7, -0.1, 0.2, 0.2],
    ] {
        assert_eq!(
            ChartPanelLayout::new(invalid),
            Err(ChartError::InvalidRange)
        );
    }
    let mut m = model(source(200));
    let area = Rect::new(0., 0., 950., 500.);
    let original = ChartPanelLayout::new([0.4, 0.18, 0.2, 0.22]).unwrap();
    m.set_panel_layout(original).unwrap();
    for rsi in [false, true] {
        for macd in [false, true] {
            m.set_indicators(Some(ChartIndicators {
                rsi: rsi.then_some(12),
                macd: macd.then_some((7, 13, 5)),
                ..Default::default()
            }))
            .unwrap();
            let g = m.shared_geometry(area).unwrap();
            let p = g.candle_plot().unwrap();
            assert_eq!(p.dividers.len(), 1 + usize::from(rsi) + usize::from(macd));
            for d in &p.dividers {
                assert_eq!(d.layout_after(0.), original);
                assert_eq!(d.layout_after(f32::NAN), original);
                for dy in [-1e6, 1e6] {
                    let n = d.layout_after(dy).shares();
                    ChartPanelLayout::new(n).unwrap();
                    assert_eq!(
                        n.into_iter()
                            .zip(original.shares())
                            .filter(|(a, b)| a != b)
                            .count(),
                        2
                    );
                    if !rsi {
                        assert_eq!(n[2], 0.2);
                    }
                    if !macd {
                        assert_eq!(n[3], 0.22);
                    }
                }
            }
        }
    }
}

#[test]
fn palette_keeps_geometry_and_follows_theme_contrast_and_replacement() {
    use rust_desktop_ui_controls::{ChartIndicatorColors, Srgba8};
    let mut m = model(source(200));
    let area = Rect::new(0., 0., 950., 500.);
    let g = m.shared_geometry(area).unwrap();
    let ink = Srgba8::rgb(154, 65, 41);
    let colors = ChartIndicatorColors {
        sma: Some(ink),
        ..Default::default()
    };
    assert!(m.set_indicator_colors(colors).unwrap());
    assert!(!m.set_indicator_colors(colors).unwrap());
    assert!(Arc::ptr_eq(&g, &m.shared_geometry(area).unwrap()));
    assert_eq!(colors.resolved(Theme::FluentDark)[0], ink);
    assert_ne!(
        colors.resolved(Theme::FluentDark)[1],
        colors.resolved(Theme::FluentLight)[1]
    );
    let hc = Theme::HighContrastDark;
    assert_eq!(
        colors.resolved(hc),
        ChartIndicatorColors::default().resolved(hc)
    );
    let layout = g.candle_plot().unwrap().dividers[1].layout_after(25.);
    m.set_panel_layout(layout).unwrap();
    assert!(!Arc::ptr_eq(&g, &m.shared_geometry(area).unwrap()));
    let mut settings = m.settings().clone();
    settings.view = ChartView::Ohlc;
    m.replace_candles(source(210), settings).unwrap();
    assert_eq!(m.indicator_colors(), colors);
    assert_eq!(m.panel_layout(), layout);
}

#[test]
fn dragging_dividers_preserves_selection_and_rollback_keeps_stream_updates() {
    use rust_desktop_ui_core::{Key, PointerButton};
    let feed = ChartCandleStream::new(source(200));
    let m = model(feed.snapshot());
    let original = m.panel_layout();
    let mut ui = Controls::new(Theme::FluentLight).unwrap();
    let id = ui
        .chart(
            ui.root(),
            m,
            LayoutStyle {
                width: Length::Percent(1.),
                height: Length::Percent(1.),
                ..Default::default()
            },
        )
        .unwrap();
    ui.set_chart_selected(id, Some(key(151))).unwrap();
    ui.set_chart_cursor(
        id,
        ChartCursorSettings {
            mode: ChartCursorMode::Rollover,
            ..Default::default()
        },
    )
    .unwrap();
    let size = Size::new(1100., 760.);
    ui.update(size).unwrap();
    let g = ui.chart_shared_geometry(id).unwrap().unwrap();
    let d = g.candle_plot().unwrap().dividers[1];
    let position = Point::new(
        d.bounds.x + d.bounds.width * 0.5,
        d.bounds.y + d.bounds.height * 0.5,
    );
    let down = InputEvent::PointerDown {
        position,
        button: PointerButton::Primary,
        modifiers: Default::default(),
    };
    let moved = Point::new(position.x + 25., position.y + 32.);
    ui.dispatch(InputEvent::PointerMoved { position }).unwrap();
    assert!(ui.chart_cursor(id).unwrap().is_none());
    assert_eq!(g.hit_test(position, 10.), None);
    for mode in 0..4 {
        ui.dispatch(down.clone()).unwrap();
        assert_eq!(ui.runtime.captured(), Some(id));
        ui.dispatch(InputEvent::PointerMoved { position: moved })
            .unwrap();
        ui.update(size).unwrap();
        assert_eq!(
            ui.chart_model(id).unwrap().panel_layout(),
            d.layout_after(32.)
        );
        if mode == 0 {
            feed.publish(&[candle(200)]).unwrap();
            ui.update_chart_candles(id, feed.take_pending().unwrap())
                .unwrap();
        }
        match mode {
            0 => {
                ui.dispatch(InputEvent::KeyDown {
                    key: Key::Escape,
                    modifiers: Default::default(),
                    repeat: false,
                })
                .unwrap();
            }
            1 => {
                ui.cancel_pointer_interaction().unwrap();
            }
            2 => {
                ui.dispatch(InputEvent::WindowFocused(false)).unwrap();
                ui.dispatch(InputEvent::WindowFocused(true)).unwrap();
            }
            _ => {
                ui.dispatch(InputEvent::PointerUp {
                    position: moved,
                    button: PointerButton::Primary,
                    modifiers: Default::default(),
                })
                .unwrap();
            }
        }
        ui.update(size).unwrap();
        assert_eq!(ui.runtime.captured(), None);
        let m = ui.chart_model(id).unwrap();
        assert_eq!(
            m.panel_layout(),
            if mode == 3 {
                d.layout_after(32.)
            } else {
                original
            }
        );
        assert_eq!(m.selected(), Some(key(151)));
        assert_eq!(m.candle(key(200)), Some(&candle(200)));
        assert!(ui.take_chart_selection_changes().is_empty());
    }
}
