use rust_desktop_ui_controls::{
    ChartCandle, ChartCandleSeries, ChartError, ChartModel, ChartPointKey, ChartRange, ChartScale,
    ChartSettings, ChartView, Controls, MAX_CHART_COLUMNS, Theme,
    printing::{ChartPrintOptions, export_pdf, from_chart},
};
use rust_desktop_ui_core::{
    InputEvent, Key, LayoutStyle, Length, Point, PointerButton, Rect, Size,
};
use rust_desktop_ui_text::TextEngine;
use std::sync::Arc;

fn key(point: i64) -> ChartPointKey {
    ChartPointKey { series: 7, point }
}
fn bar(time: i64) -> ChartCandle {
    let v = time.rem_euclid(59) as f64;
    ChartCandle {
        time,
        open: 10. + v,
        high: 15. + v,
        low: 4. + v,
        close: 12. + v,
        volume: time.unsigned_abs(),
    }
}
fn range(minimum: f64, maximum: f64) -> ChartRange {
    ChartRange { minimum, maximum }
}
fn settings() -> ChartSettings {
    ChartSettings {
        view: ChartView::Candlestick,
        x_scale: ChartScale::UtcMilliseconds,
        ..Default::default()
    }
}
fn series(bars: Vec<ChartCandle>) -> ChartCandleSeries {
    ChartCandleSeries::new(7, "Prices", bars).unwrap()
}
fn model(bars: Vec<ChartCandle>) -> ChartModel {
    ChartModel::from_candles(series(bars), settings()).unwrap()
}
fn plot() -> Rect {
    Rect::new(33., 21., 800., 350.)
}
fn center(r: Rect) -> Point {
    Point::new(r.x + r.width / 2., r.y + r.height / 2.)
}

#[test]
fn indexed_ranges_are_exact_including_partial_edges_and_large_volumes() {
    let data = series(
        (0..40077)
            .map(|i| ChartCandle {
                volume: u64::MAX - i as u64,
                ..bar(i)
            })
            .collect(),
    );
    for start in [0, 1, 18, 31, 32, 33, 255, 256, 257, 2016, 2048, 23197] {
        for len in [
            1,
            2,
            31,
            32,
            33,
            64,
            256,
            1009,
            2048,
            4097,
            16384,
            40077 - start,
        ] {
            let r = start..start + len;
            let a = data.aggregate(r.clone()).unwrap();
            let raw = &data.bars()[r];
            let last = raw.last().unwrap();
            assert_eq!(
                (a.open, a.close, a.first_time, a.last_time, a.count),
                (raw[0].open, last.close, raw[0].time, last.time, len)
            );
            assert_eq!(
                a.volume,
                raw.iter().map(|b| u128::from(b.volume)).sum::<u128>()
            );
            assert_eq!(
                a.high,
                raw.iter().map(|c| c.high).fold(f64::NEG_INFINITY, f64::max)
            );
            assert_eq!(
                a.low,
                raw.iter().map(|c| c.low).fold(f64::INFINITY, f64::min)
            );
        }
    }
    assert!(data.aggregate(4..4).is_none());
    assert!(data.aggregate(0..40078).is_none());
}

#[test]
fn invalid_data_and_ranges_are_atomic_and_compatible_reads_use_closes() {
    let bad = |bars| ChartCandleSeries::new(7, "Prices", bars).unwrap_err();
    assert_eq!(bad(vec![bar(2), bar(2)]), ChartError::DuplicateIdentity);
    assert_eq!(bad(vec![bar(1), bar(0)]), ChartError::InvalidRange);
    assert_eq!(bad(vec![bar(i64::MAX)]), ChartError::InvalidRange);
    for c in [
        ChartCandle {
            high: 11.,
            ..bar(0)
        },
        ChartCandle { low: 11., ..bar(0) },
        ChartCandle {
            open: 22.,
            ..bar(0)
        },
    ] {
        assert_eq!(bad(vec![c]), ChartError::InvalidRange);
    }
    assert_eq!(
        bad(vec![ChartCandle {
            close: f64::NAN,
            ..bar(0)
        }]),
        ChartError::NonFinite
    );
    assert_eq!(
        ChartModel::new(vec![], settings()).unwrap_err(),
        ChartError::InvalidView
    );
    let mut m = model(vec![bar(-1), bar(0), bar(1)]);
    m.select(Some(key(1))).unwrap();
    let before = m.shared_geometry(plot()).unwrap();
    for s in [
        ChartSettings {
            view: ChartView::Line,
            ..settings()
        },
        ChartSettings {
            x_scale: ChartScale::Linear,
            ..settings()
        },
        ChartSettings {
            y_scale: ChartScale::UtcMilliseconds,
            ..settings()
        },
    ] {
        assert_eq!(
            m.replace_candles(series(vec![]), s),
            Err(ChartError::InvalidView)
        );
    }
    assert!(
        m.replace_candles(
            series(vec![ChartCandle { low: -1., ..bar(0) }]),
            ChartSettings {
                y_scale: ChartScale::Log10,
                ..settings()
            }
        )
        .is_err()
    );
    assert!(m.set_view_ranges(Some(range(-2., -1.5)), None).is_err());
    assert!(Arc::ptr_eq(&before, &m.shared_geometry(plot()).unwrap()));
    assert_eq!(m.sample(key(1)).unwrap().y, Some(13.));
    assert_eq!(m.point(key(1)), Some(&m.series()[0].points[2]));
    assert_eq!(m.candle(key(1)), Some(&bar(1)));
    assert!(
        m.describe(key(1))
            .unwrap()
            .contains("O 11  H 16  L 5  C 13  V 1")
    );
    m.replace_candles(
        series(vec![bar(1)]),
        ChartSettings {
            view: ChartView::Ohlc,
            ..settings()
        },
    )
    .unwrap();
    assert_eq!(m.selected(), Some(key(1)));
    m.replace_candles(series(vec![]), settings()).unwrap();
    assert_eq!(m.selected(), None);
    assert!(
        m.geometry(plot())
            .unwrap()
            .candle_plot()
            .unwrap()
            .glyphs
            .is_empty()
    );
}

#[test]
fn fixed_utc_intervals_preserve_gaps_exclude_offscreen_bars_and_resolve_raw_keys() {
    let mut m = model(
        [-111, -100, -10, -1, 0, 1, 10, 90, 100, 105, 999]
            .into_iter()
            .map(bar)
            .collect(),
    );
    m.set_view_ranges(Some(range(-100., 100.)), None).unwrap();
    let g = m.geometry(Rect::new(0., 0., 16., 160.)).unwrap();
    let p = g.candle_plot().unwrap();
    assert_eq!(p.interval_ms, 100);
    assert_eq!(p.visible_count(), 8);
    assert_eq!(
        p.glyphs.iter().map(|g| g.bucket.count).collect::<Vec<_>>(),
        [3, 4, 1]
    );
    let first = &p.glyphs[0];
    assert_eq!(
        first.bucket,
        m.candle_series().unwrap().aggregate(1..4).unwrap()
    );
    assert_eq!(p.max_volume, 111);
    assert_eq!(
        g.hit_test(center(first.volume.unwrap()), 0.),
        Some(key(-10))
    );
    assert!(g.mark(key(-111)).is_none());
    assert!(g.mark(key(-1)).is_some());
    let mut gap = model(vec![bar(0), bar(1), bar(1000), bar(1001)]);
    gap.set_view_ranges(Some(range(-2., 1003.)), None).unwrap();
    let g = gap.geometry(plot()).unwrap();
    let p = g.candle_plot().unwrap();
    assert_eq!(p.glyphs.len(), 2);
    assert!(p.glyphs[1].center - p.glyphs[0].center > 780.);
    assert_eq!(g.hit_test(center(plot()), 4.), None);
}

#[test]
fn auto_price_tracks_visible_extrema_and_explicit_log_ranges_clip_both_views() {
    let mut m = model(vec![
        ChartCandle {
            high: 999.,
            ..bar(0)
        },
        bar(60),
        bar(120),
        bar(180),
    ]);
    m.set_view_ranges(Some(range(30., 150.)), None).unwrap();
    assert!(m.y_range().minimum < 5. && m.y_range().maximum > 17. && m.y_range().maximum < 20.);
    m.zoom_at(1.1, (0.5, 0.5)).unwrap();
    assert!(m.settings().y_range.is_none());
    m.pan(-0.5, 0.7).unwrap();
    assert!(m.y_range().maximum > 999.);
    assert!(m.settings().y_range.is_none());
    let data = m.candle_series().unwrap().clone();
    for view in [ChartView::Candlestick, ChartView::Ohlc] {
        m.replace_candles(
            data.clone(),
            ChartSettings {
                view,
                y_scale: ChartScale::Log10,
                y_range: Some(range(12., 17.)),
                ..settings()
            },
        )
        .unwrap();
        let g = m.geometry(plot()).unwrap();
        let p = g.candle_plot().unwrap();
        let glyph = &p.glyphs[1];
        assert_eq!(glyph.body.is_some(), view == ChartView::Candlestick);
        assert!(glyph.open_tick.is_none());
        assert_eq!(glyph.close_tick.is_some(), view == ChartView::Ohlc);
        assert_eq!(g.hit_test(center(glyph.wick.unwrap()), 0.), Some(key(60)));
        assert!(p.glyphs[0].volume.is_none());
        m.set_view_ranges(None, Some(range(1001., 2000.))).unwrap();
        let g = m.geometry(plot()).unwrap();
        assert!(
            g.candle_plot()
                .unwrap()
                .glyphs
                .iter()
                .all(|c| c.wick.is_none()
                    && c.body.is_none()
                    && c.open_tick.is_none()
                    && c.close_tick.is_none())
        );
    }
}

#[test]
fn flat_prices_zero_volume_and_million_bar_history_have_bounded_geometry() {
    let m = model(vec![ChartCandle {
        open: 1.,
        high: 1.,
        low: 1.,
        close: 1.,
        ..bar(0)
    }]);
    let g = m.geometry(plot()).unwrap();
    let p = g.candle_plot().unwrap();
    assert_eq!(p.max_volume, 0);
    assert_eq!(
        g.hit_test(center(p.glyphs[0].body.unwrap()), 0.),
        Some(key(0))
    );
    let mut m = model((0..1_000_000).map(|i| bar(i * 60_000)).collect());
    for width in [1., 768., 1280., 1000000.] {
        let g = m.geometry(Rect::new(0., 0., width, 520.)).unwrap();
        let p = g.candle_plot().unwrap();
        assert!(p.glyphs.len() <= MAX_CHART_COLUMNS);
        assert_eq!(
            p.glyphs.iter().map(|g| g.bucket.count).sum::<usize>(),
            1_000_000
        );
        assert_eq!(
            p.glyphs.iter().map(|g| g.bucket.volume).sum::<u128>(),
            m.candle_series()
                .unwrap()
                .aggregate(0..1_000_000)
                .unwrap()
                .volume
        );
    }
    m.zoom_at(20000., (0.5, 0.5)).unwrap();
    let g = m.geometry(plot()).unwrap();
    let p = g.candle_plot().unwrap();
    assert_eq!(p.visible_count(), 50);
    assert!(p.glyphs.iter().all(|g| g.bucket.count == 1));
}

#[test]
fn volume_click_keyboard_and_vector_pdf_share_the_same_geometry() {
    let mut ui = Controls::new(Theme::HighContrastDark).unwrap();
    let model = model((0..60).map(bar).collect());
    let id = ui
        .chart(
            ui.root(),
            model,
            LayoutStyle {
                width: Length::Percent(1.),
                height: Length::Percent(1.),
                ..Default::default()
            },
        )
        .unwrap();
    let size = Size::new(1000., 660.);
    ui.update(size).unwrap();
    let g = ui.chart_shared_geometry(id).unwrap().unwrap();
    let position = center(g.candle_plot().unwrap().glyphs[10].volume.unwrap());
    for event in [
        InputEvent::PointerDown {
            position,
            button: PointerButton::Primary,
            modifiers: Default::default(),
        },
        InputEvent::PointerUp {
            position,
            button: PointerButton::Primary,
            modifiers: Default::default(),
        },
    ] {
        ui.dispatch(event).unwrap();
    }
    ui.update(size).unwrap();
    assert!(Arc::ptr_eq(
        &g,
        &ui.chart_shared_geometry(id).unwrap().unwrap()
    ));
    assert_eq!(ui.chart_model(id).unwrap().selected(), Some(key(10)));
    for (k, i) in [
        (Key::ArrowRight, 11),
        (Key::ArrowLeft, 10),
        (Key::End, 59),
        (Key::Home, 0),
    ] {
        ui.dispatch(InputEvent::KeyDown {
            key: k,
            modifiers: Default::default(),
            repeat: false,
        })
        .unwrap();
        assert_eq!(ui.chart_model(id).unwrap().selected(), Some(key(i)));
    }
    let m = ui.chart_model(id).unwrap();
    let mut text = TextEngine::new();
    let page = from_chart(
        m,
        &mut text,
        "Prices",
        ChartPrintOptions {
            include_selection: true,
            ..Default::default()
        },
        || false,
    )
    .unwrap();
    let count = page.pages()[0].scene.rectangles.len();
    assert!(count >= 180);
    let bytes = export_pdf(&page, &mut text, || false).unwrap();
    let pdf = lopdf::Document::load_mem(&bytes).unwrap();
    let page = *pdf.get_pages().values().next().unwrap();
    let ops = lopdf::content::Content::decode(&pdf.get_page_content(page)).unwrap();
    assert!(
        ops.operations
            .iter()
            .filter(|op| op.operator == "re")
            .count()
            >= count
    );
}

#[test]
fn dragging_time_keeps_auto_price_and_cancel_restores_the_original_view() {
    let mut ui = Controls::new(Theme::FluentLight).unwrap();
    let mut m = model((0..400).map(bar).collect());
    m.set_view_ranges(Some(range(1., 24.)), None).unwrap();
    let before = m.y_range();
    assert_eq!(m.y_ticks().unwrap(), [10., 20., 30., 40.]);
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
    ui.update(Size::new(900., 620.)).unwrap();
    let area = ui.chart_shared_geometry(id).unwrap().unwrap().plot;
    let position = center(area);
    ui.dispatch(InputEvent::PointerDown {
        position,
        button: PointerButton::Primary,
        modifiers: rust_desktop_ui_core::Modifiers {
            control: true,
            ..Default::default()
        },
    })
    .unwrap();
    ui.dispatch(InputEvent::PointerMoved {
        position: Point::new(position.x - area.width * 0.4, position.y + 32.),
    })
    .unwrap();
    let current = ui.chart_model(id).unwrap();
    assert!(current.settings().y_range.is_none());
    assert!(current.y_range().minimum > before.minimum);
    ui.dispatch(InputEvent::KeyDown {
        key: Key::Escape,
        modifiers: Default::default(),
        repeat: false,
    })
    .unwrap();
    let restored = ui.chart_model(id).unwrap();
    assert_eq!(restored.settings().x_range, Some(range(1., 24.)));
    assert_eq!(restored.y_range(), before);
    assert!(restored.settings().y_range.is_none());
    let description = ui
        .semantics()
        .into_iter()
        .find(|n| n.id == id)
        .unwrap()
        .description
        .unwrap();
    assert!(description.contains("Видно записей 24"));
    assert!(description.contains("UTC"));
}
