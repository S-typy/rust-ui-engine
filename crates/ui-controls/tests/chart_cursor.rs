use rust_desktop_ui_controls::{
    ChartCandle, ChartCandleSeries, ChartCandleStream, ChartCursorMode, ChartCursorSettings,
    ChartDataSeries, ChartError, ChartModel, ChartPoint, ChartPointKey, ChartRange, ChartScale,
    ChartSeries, ChartSettings, ChartView, Controls, Theme,
};
use rust_desktop_ui_core::{InputEvent, LayoutStyle, Length, Point, PointerButton, Size, WidgetId};
use std::sync::Arc;

fn bar(time: i64) -> ChartCandle {
    let v = 10. + time.rem_euclid(43) as f64;
    ChartCandle {
        time,
        open: v,
        low: v - 1.,
        high: v + 2.,
        close: v + 1.,
        volume: time.unsigned_abs() + 50,
    }
}
fn stream(bars: Vec<ChartCandle>) -> ChartCandleStream {
    ChartCandleStream::new(ChartCandleSeries::new(7, "Prices", bars).unwrap())
}
fn prices(data: ChartCandleSeries) -> ChartModel {
    ChartModel::from_candles(
        data,
        ChartSettings {
            view: ChartView::Candlestick,
            x_scale: ChartScale::UtcMilliseconds,
            ..Default::default()
        },
    )
    .unwrap()
}
fn key(point: i64) -> ChartPointKey {
    ChartPointKey { series: 7, point }
}
fn window(minimum: f64, maximum: f64) -> Option<ChartRange> {
    Some(ChartRange { minimum, maximum })
}

#[test]
fn corrections_are_atomic_coalesced_and_do_not_mutate_old_snapshots() {
    let spike = ChartCandle {
        high: 1000.,
        low: 1.,
        volume: u64::MAX,
        ..bar(32)
    };
    let feed = stream((0..32).map(bar).chain([spike]).collect());
    let first = feed.snapshot();
    let mut m = prices(first.clone());
    let range = m.y_range();
    assert!(feed.take_pending().is_none());
    assert!(!feed.publish(&[]).unwrap().request_frame);
    assert!(feed.publish(&[bar(32)]).unwrap().request_frame);
    let next = feed.snapshot();
    assert_eq!(next.stream_revision(), Some(1));
    assert_ne!(first.bars()[32], next.bars()[32]);
    assert_eq!(first.get(32), Some(&spike));
    assert!(m.update_candle_stream(next.clone()).unwrap());
    assert!(m.y_range().maximum < range.maximum && m.y_range().minimum > range.minimum);
    assert!(!m.update_candle_stream(next.clone()).unwrap());
    let other = ChartCandleStream::new(next.clone());
    assert_eq!(
        m.update_candle_stream(other.snapshot()),
        Err(ChartError::StreamMismatch)
    );
    assert_eq!(
        m.update_candle_stream(first),
        Err(ChartError::StaleSnapshot)
    );
    assert_eq!(
        feed.publish(&[bar(33), bar(31)]).unwrap_err(),
        ChartError::StaleSnapshot
    );
    assert!(
        feed.publish(&[
            bar(33),
            ChartCandle {
                low: f64::NAN,
                ..bar(34)
            }
        ])
        .is_err()
    );
    assert_eq!(feed.snapshot().len(), 33);
    let other_thread = feed.clone();
    let event = std::thread::spawn(move || {
        other_thread
            .publish(&[
                bar(33),
                ChartCandle {
                    volume: 8,
                    ..bar(33)
                },
            ])
            .unwrap()
    })
    .join()
    .unwrap();
    assert!(!event.request_frame);
    let frame = feed.take_pending().unwrap();
    assert_eq!(frame.stream_revision(), Some(2));
    assert!(feed.take_pending().is_none());
    assert_eq!(frame.aggregate(32..34).unwrap().volume, 90);
    assert_eq!(next.get(33), None);
    assert!(feed.publish(&[bar(34)]).unwrap().request_frame);
}

#[test]
fn growth_from_empty_or_full_blocks_matches_a_fresh_index_across_segments() {
    let expected = (0..65794).map(bar).collect::<Vec<_>>();
    let reference = ChartCandleSeries::new(7, "Prices", expected.clone()).unwrap();
    for initial in [0, 32, 256] {
        let feed = stream(expected[..initial].to_vec());
        let before = feed.snapshot();
        for batch in expected[initial..].chunks(271) {
            feed.publish(batch).unwrap();
            let frame = feed.take_pending().unwrap();
            let n = frame.len();
            assert_eq!(frame.get(n - 1), batch.last());
            for start in [0, 1, 31, 32, n - 1] {
                assert_eq!(frame.aggregate(start..n), reference.aggregate(start..n));
            }
        }
        assert_eq!(feed.snapshot().bars(), expected);
        assert_eq!(before.bars(), &expected[..initial]);
    }
}
fn panel(ui: &mut Controls, model: ChartModel) -> WidgetId {
    ui.chart(
        ui.root(),
        model,
        LayoutStyle {
            width: Length::Percent(1.),
            height: Length::Px(342.),
            ..Default::default()
        },
    )
    .unwrap()
}
fn config(mode: ChartCursorMode) -> ChartCursorSettings {
    ChartCursorSettings {
        mode,
        group: Some(27),
        tooltip: true,
    }
}
fn line(log: bool) -> ChartModel {
    let scale = if log {
        ChartScale::Log10
    } else {
        ChartScale::Linear
    };
    let rows = (7..9)
        .map(|id| ChartSeries {
            id,
            label: format!("Series {id}"),
            points: [1., 10., 100.]
                .into_iter()
                .enumerate()
                .map(|(i, x)| ChartPoint {
                    id: i as i64,
                    x,
                    y: Some(x * if id == 7 { 1. } else { 0.75 }),
                })
                .collect(),
        })
        .collect();
    ChartModel::new(
        rows,
        ChartSettings {
            x_scale: scale,
            y_scale: scale,
            x_range: window(1., 100.),
            y_range: window(1., 100.),
            ..Default::default()
        },
    )
    .unwrap()
}
fn hover(ui: &mut Controls, id: WidgetId, fx: f32, fy: f32) -> Point {
    let r = ui.chart_shared_geometry(id).unwrap().unwrap().plot;
    let position = Point::new(r.x + r.width * fx, r.y + r.height * fy);
    ui.dispatch(InputEvent::PointerMoved { position }).unwrap();
    position
}

#[test]
fn linked_guides_project_data_coordinates_without_taking_selection_or_focus() {
    let mut ui = Controls::new(Theme::FluentLight).unwrap();
    let id = panel(&mut ui, line(true));
    let second = panel(&mut ui, line(false));
    ui.set_chart_selected(id, Some(key(2))).unwrap();
    let size = Size::new(900., 720.);
    ui.update(size).unwrap();
    hover(&mut ui, id, 0.5, 0.5);
    assert!(ui.chart_cursor(id).unwrap().is_none());
    let mode = config(ChartCursorMode::Crosshair);
    for plot in [id, second] {
        ui.set_chart_cursor(plot, mode).unwrap();
    }
    let geo = ui.chart_shared_geometry(second).unwrap().unwrap();
    let position = hover(&mut ui, id, 0.5, 0.5);
    ui.update(size).unwrap();
    let c = ui.chart_cursor(id).unwrap().unwrap();
    assert!((c.x - 10.).abs() < 1e-4);
    assert!((c.y.unwrap() - 10.).abs() < 1e-4);
    let p = ui.chart_cursor(second).unwrap().unwrap();
    assert_eq!(p.x, c.x);
    assert_eq!(p.screen_y, None);
    assert!((p.screen_x - geo.plot.x - geo.plot.width * 9. / 99.).abs() < 0.001);
    ui.set_chart_cursor(id, config(ChartCursorMode::Rollover))
        .unwrap();
    let c = ui.chart_cursor(id).unwrap().unwrap();
    assert_eq!(c.x, 10.);
    assert_eq!(c.marks.len(), 2);
    assert_eq!(c.marks[0].key, key(1));
    assert!(ui.chart_cursor(second).unwrap().unwrap().marks.is_empty());
    assert_eq!(ui.chart_model(id).unwrap().selected(), Some(key(2)));
    assert!(ui.take_chart_selection_changes().is_empty());
    assert_eq!(ui.runtime.focused(), None);
    ui.set_chart_cursor(
        second,
        ChartCursorSettings {
            group: Some(31),
            ..mode
        },
    )
    .unwrap();
    assert!(ui.chart_cursor(second).unwrap().is_none());
    ui.set_chart_cursor(second, mode).unwrap();
    ui.set_chart_model(
        second,
        prices(stream((0..50).map(bar).collect()).snapshot()),
    )
    .unwrap();
    assert!(ui.chart_cursor(second).unwrap().is_none());
    for ev in [
        InputEvent::PointerLeft,
        InputEvent::WindowFocused(false),
        InputEvent::PointerDown {
            position,
            button: PointerButton::Primary,
            modifiers: Default::default(),
        },
    ] {
        ui.dispatch(InputEvent::PointerMoved { position }).unwrap();
        assert!(ui.chart_cursor(id).unwrap().is_some());
        ui.dispatch(ev).unwrap();
        assert!(ui.chart_cursor(id).unwrap().is_none());
    }
}

#[test]
fn rollover_finds_an_original_sample_and_reuses_reduced_geometry() {
    let dense = ChartDataSeries::uniform(7, "Uniform", 0, 0., 1., vec![1.; 1_000_001]).unwrap();
    let mut ui = Controls::new(Theme::FluentDark).unwrap();
    let id = panel(
        &mut ui,
        ChartModel::from_data_series(dense, ChartSettings::default()).unwrap(),
    );
    ui.set_chart_cursor(id, config(ChartCursorMode::Rollover))
        .unwrap();
    let size = Size::new(900., 720.);
    ui.update(size).unwrap();
    let old = ui.chart_shared_geometry(id).unwrap().unwrap();
    hover(&mut ui, id, 0.371123, 0.88);
    let cursor = ui.chart_cursor(id).unwrap().unwrap();
    assert_eq!(cursor.marks[0].key, key(371123));
    assert_eq!(cursor.x, 371123.);
    assert!(old.points.len() < 5000);
    assert!(!old.points.iter().any(|m| m.key == key(371123)));
    ui.update(size).unwrap();
    assert!(Arc::ptr_eq(
        &old,
        &ui.chart_shared_geometry(id).unwrap().unwrap()
    ));
}

#[test]
fn stationary_cursor_observes_live_correction_and_volume_without_changing_view() {
    let feed = stream((0..400).map(bar).collect());
    let mut model = prices(feed.snapshot());
    let range = window(320.5, 399.5);
    model.set_view_ranges(range, None).unwrap();
    let mut ui = Controls::new(Theme::FluentDark).unwrap();
    let id = panel(&mut ui, model);
    ui.set_chart_selected(id, Some(key(398))).unwrap();
    ui.set_chart_cursor(id, config(ChartCursorMode::Rollover))
        .unwrap();
    let size = Size::new(920., 720.);
    ui.update(size).unwrap();
    hover(&mut ui, id, 0.995, 0.9);
    let read = |ui: &Controls| ui.chart_cursor(id).unwrap().unwrap().candle.unwrap();
    let old = read(&ui);
    assert_eq!(old.first_time, 399);
    let corrected = ChartCandle {
        volume: 8,
        close: old.high,
        ..bar(399)
    };
    feed.publish(&[corrected, bar(400)]).unwrap();
    let frame = feed.take_pending().unwrap();
    assert!(ui.update_chart_candles(id, frame.clone()).unwrap());
    assert!(!ui.update_chart_candles(id, frame).unwrap());
    ui.update(size).unwrap();
    assert_eq!(read(&ui).close, corrected.close);
    assert_eq!(read(&ui).volume, 8);
    assert_eq!(ui.chart_model(id).unwrap().settings().x_range, range);
    assert_eq!(ui.chart_model(id).unwrap().selected(), Some(key(398)));
    assert!(ui.take_chart_selection_changes().is_empty());
    ui.set_chart_cursor(id, config(ChartCursorMode::Crosshair))
        .unwrap();
    let c = ui.chart_cursor(id).unwrap().unwrap();
    assert!(c.volume.is_some() && c.y.is_none());
    hover(&mut ui, id, 0.5, 0.25);
    let c = ui.chart_cursor(id).unwrap().unwrap();
    assert!(c.volume.is_none() && c.y.is_some());
}

#[test]
fn aggregate_readout_reports_the_whole_displayed_bucket() {
    let feed = stream((0..100_000).map(bar).collect());
    let mut ui = Controls::new(Theme::FluentLight).unwrap();
    let id = panel(&mut ui, prices(feed.snapshot()));
    ui.set_chart_cursor(id, config(ChartCursorMode::Rollover))
        .unwrap();
    ui.update(Size::new(900., 720.)).unwrap();
    hover(&mut ui, id, 0.5, 0.5);
    let c = ui.chart_cursor(id).unwrap().unwrap();
    let b = c.candle.unwrap();
    assert!(b.count > 1);
    assert_eq!(
        Some(b),
        feed.snapshot()
            .aggregate(b.first_time as usize..b.last_time as usize + 1)
    );
}
