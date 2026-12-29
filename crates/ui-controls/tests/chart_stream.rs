use rust_desktop_ui_controls::{
    ChartDataSeries, ChartError, ChartModel, ChartPoint, ChartPointKey, ChartRange, ChartScale,
    ChartSeries, ChartSettings, ChartStream, ChartView, Controls, MAX_CHART_RUNS,
    MAX_CHART_SAMPLES, Theme,
};
use rust_desktop_ui_core::{
    InputEvent, Key, LayoutStyle, Length, Modifiers, Point, PointerButton, Rect, Size,
};
use std::sync::Arc;

fn point(i: i64) -> ChartPoint {
    ChartPoint {
        id: i,
        x: i as f64,
        y: Some((i % 13) as f64),
    }
}
fn key(i: i64) -> ChartPointKey {
    ChartPointKey {
        series: 3,
        point: i,
    }
}
fn batch(first: i64, n: usize) -> Vec<ChartPoint> {
    (0..n).map(|i| point(first + i as i64)).collect()
}
fn feed(capacity: usize) -> ChartStream {
    ChartStream::new(3, "Input", capacity).unwrap()
}
fn model(s: &ChartStream) -> ChartModel {
    ChartModel::from_data_series(s.snapshot(), ChartSettings::default()).unwrap()
}
fn plot() -> Rect {
    Rect::new(15., 25., 108., 201.)
}
fn range(minimum: f64, maximum: f64) -> ChartRange {
    ChartRange { minimum, maximum }
}

#[test]
fn coalesces_wakes_and_never_partially_commits_a_batch() {
    assert_eq!(
        ChartStream::new(1, "A", 0).unwrap_err(),
        ChartError::Capacity
    );
    assert_eq!(
        ChartStream::new(1, "A", MAX_CHART_SAMPLES + 1).unwrap_err(),
        ChartError::Capacity
    );
    let s = feed(4);
    assert!(s.take_pending().is_none());
    assert!(!s.append(&[]).unwrap().request_frame);
    let initial = s.append(&batch(1, 3)).unwrap();
    assert_eq!(
        (
            initial.revision,
            initial.retained,
            initial.evicted,
            initial.request_frame
        ),
        (1, 3, 0, true)
    );
    for (bad, expected) in [
        (batch(4, 5), ChartError::Capacity),
        (vec![point(4), point(4)], ChartError::DuplicateIdentity),
        (vec![point(4), point(2)], ChartError::InvalidTopology),
        (
            vec![point(4), ChartPoint { x: 3., ..point(5) }],
            ChartError::InvalidTopology,
        ),
        (
            vec![
                point(4),
                ChartPoint {
                    x: f64::NAN,
                    ..point(5)
                },
            ],
            ChartError::NonFinite,
        ),
        (
            vec![
                point(4),
                ChartPoint {
                    y: Some(f64::INFINITY),
                    ..point(5)
                },
            ],
            ChartError::NonFinite,
        ),
    ] {
        assert_eq!(s.append(&bad), Err(expected));
        assert_eq!(s.snapshot().stream_revision(), Some(1));
        assert_eq!(s.snapshot().sample(key(1)), Some(point(1)));
        assert_eq!(s.snapshot().sample(key(4)), None);
    }
    let old = s.snapshot();
    let next = s.append(&batch(4, 3)).unwrap();
    assert_eq!(
        (
            next.revision,
            next.evicted,
            next.retained,
            next.request_frame
        ),
        (2, 2, 4, false)
    );
    let frame = s.take_pending().unwrap();
    assert_eq!(frame.stream_revision(), Some(2));
    assert_eq!(frame.stream_capacity(), Some(4));
    assert!(s.take_pending().is_none());
    assert!(s.append(&batch(7, 4)).unwrap().request_frame);
    assert_eq!(old.sample(key(2)), Some(point(2)));
    assert_eq!(frame.sample(key(2)), None);
    assert_eq!(frame.sample(key(3)), Some(point(3)));
    assert_eq!(s.snapshot().sample(key(3)), None);
    assert_eq!(s.append(&[point(10)]), Err(ChartError::DuplicateIdentity));
    assert_eq!(s.take_pending().unwrap().stream_revision(), Some(3));
}

#[test]
fn stream_composes_across_threads_and_consumers_share_one_snapshot() {
    let s = feed(1025);
    let producer = s.clone();
    let mut a = model(&s);
    let mut b = ChartModel::from_data_series(
        s.snapshot(),
        ChartSettings {
            view: ChartView::Sparkline,
            ..Default::default()
        },
    )
    .unwrap();
    let wakes = std::thread::spawn(move || {
        (0..1000)
            .filter(|i| producer.append(&batch(i * 8, 8)).unwrap().request_frame)
            .count()
    })
    .join()
    .unwrap();
    assert_eq!(wakes, 1);
    let frame = s.take_pending().unwrap();
    assert_eq!(frame.stream_revision(), Some(1000));
    a.update_stream(frame.clone()).unwrap();
    b.update_stream(frame).unwrap();
    assert_eq!(a.x_range(), range(6975., 7999.));
    assert_eq!(
        a.geometry(plot()).unwrap().points,
        b.geometry(plot()).unwrap().points
    );
    assert!(s.append(&[point(8000)]).unwrap().request_frame);
}

#[test]
fn wrapped_tree_matches_rebuilding_plain_xy_for_extrema_gaps_and_ties() {
    for capacity in [1, 17, 255, 256, 257, 511, 1025, 4099] {
        let s = feed(capacity);
        let mut m = model(&s);
        let mut reference = Vec::new();
        let mut seq = 1i64;
        for step in 0..55 {
            let n = [1, 33, 499, 9, 1537, 257, 63, 3][step % 8].min(capacity);
            let mut rows = Vec::new();
            for id in seq..seq + n as i64 {
                let y = match id % 431 {
                    4 | 5 => None,
                    80 => Some(98.),
                    81 => Some(-99.),
                    _ => Some((id * 59 % 17) as f64),
                };
                rows.push(ChartPoint {
                    id: id * 7 - 5000,
                    x: (id / 3) as f64,
                    y,
                });
            }
            seq += n as i64;
            s.append(&rows).unwrap();
            reference.extend(rows);
            reference.drain(..reference.len().saturating_sub(capacity));
            let next = s.take_pending().unwrap();
            assert!(m.update_stream(next).unwrap());
            let expected = ChartModel::from_data_series(
                ChartDataSeries::new(vec![ChartSeries {
                    id: 3,
                    label: "Input".into(),
                    points: reference.clone(),
                }])
                .unwrap(),
                ChartSettings::default(),
            )
            .unwrap();
            assert_eq!(m.x_range(), expected.x_range());
            assert_eq!(m.y_range(), expected.y_range());
            for width in [1., 9., 115.] {
                let area = Rect { width, ..plot() };
                let g = m.shared_geometry(area).unwrap();
                let original = expected.shared_geometry(area).unwrap();
                assert_eq!(g.points, original.points, "capacity {capacity} step {step}");
                assert_eq!(g.segments, original.segments);
                if let Some(mark) = original.points.first() {
                    assert_eq!(m.sample(mark.key), expected.sample(mark.key));
                    assert_eq!(
                        g.hit_test(mark.position, 0.),
                        original.hit_test(mark.position, 0.)
                    );
                }
            }
        }
        assert_eq!(m.series()[0].points, reference);
        let last = reference.last().unwrap();
        assert_eq!(m.point(key(last.id)), Some(last));
    }
}

#[test]
fn follow_history_selection_and_source_switch_are_independent() {
    let s = feed(8);
    let mut m = model(&s);
    assert_eq!(m.follow_latest(0), Err(ChartError::Capacity));
    assert_eq!(m.follow_latest(9), Err(ChartError::Capacity));
    assert!(m.follow_latest(4).unwrap());
    assert!(m.is_following_latest());
    s.append(&batch(0, 8)).unwrap();
    let old = s.take_pending().unwrap();
    m.update_stream(old.clone()).unwrap();
    assert_eq!(m.x_range(), range(4., 7.));
    m.select(Some(key(4))).unwrap();
    let frozen = m.shared_geometry(plot()).unwrap();
    m.pan(-1., 0.).unwrap();
    let history = m.x_range();
    assert!(!m.is_following_latest());
    s.append(&batch(8, 3)).unwrap();
    let latest = s.take_pending().unwrap();
    assert!(m.update_stream(latest.clone()).unwrap());
    assert_eq!(m.x_range(), history);
    assert_eq!(m.selected(), Some(key(4)));
    let cache = m.shared_geometry(plot()).unwrap();
    assert!(!m.update_stream(latest).unwrap());
    assert_eq!(m.update_stream(old), Err(ChartError::StaleSnapshot));
    assert_eq!(
        m.update_stream(feed(8).snapshot()),
        Err(ChartError::StreamMismatch)
    );
    assert!(Arc::ptr_eq(&cache, &m.shared_geometry(plot()).unwrap()));
    s.append(&batch(11, 2)).unwrap();
    m.update_stream(s.take_pending().unwrap()).unwrap();
    assert_eq!(m.selected(), None);
    assert_eq!(m.x_range(), history);
    assert!(m.geometry(plot()).unwrap().points.is_empty());
    assert!(frozen.mark(key(4)).is_some());
    assert!(m.follow_latest(4).unwrap());
    assert_eq!(m.x_range(), range(9., 12.));
    m.zoom_at(2., (0.5, 0.5)).unwrap();
    s.append(&batch(13, 2)).unwrap();
    m.update_stream(s.snapshot()).unwrap();
    m.set_view_ranges(None, None).unwrap();
    assert_eq!(m.x_range(), range(11., 14.));
    let other = feed(8);
    other.append(&batch(25, 4)).unwrap();
    m.replace_data_series(other.snapshot(), ChartSettings::default())
        .unwrap();
    assert_eq!(
        m.update_stream(s.snapshot()),
        Err(ChartError::StreamMismatch)
    );
    assert_eq!(m.x_range(), range(25., 28.));
}

#[test]
fn rejected_projection_and_gaps_recover_after_eviction() {
    let s = feed(3);
    let mut m = ChartModel::from_data_series(
        s.snapshot(),
        ChartSettings {
            x_scale: ChartScale::UtcMilliseconds,
            y_scale: ChartScale::Log10,
            ..Default::default()
        },
    )
    .unwrap();
    m.follow_latest(2).unwrap();
    s.append(&batch(1, 3)).unwrap();
    m.update_stream(s.snapshot()).unwrap();
    m.select(Some(key(3))).unwrap();
    let before = m.shared_geometry(plot()).unwrap();
    s.append(&[ChartPoint { x: 4.5, ..point(4) }, point(5), point(6)])
        .unwrap();
    assert_eq!(m.update_stream(s.snapshot()), Err(ChartError::InvalidRange));
    assert!(Arc::ptr_eq(&before, &m.shared_geometry(plot()).unwrap()));
    assert_eq!(m.selected(), Some(key(3)));
    s.append(&[point(7)]).unwrap();
    m.update_stream(s.snapshot()).unwrap();
    assert_eq!(m.selected(), None);
    assert_eq!(m.x_range(), range(6., 7.));
    s.append(&[ChartPoint {
        y: Some(0.),
        ..point(8)
    }])
    .unwrap();
    assert_eq!(m.update_stream(s.snapshot()), Err(ChartError::InvalidRange));
    let gaps = feed(MAX_CHART_RUNS * 2 + 1);
    let mut alternating = batch(1, MAX_CHART_RUNS * 2);
    for p in alternating.iter_mut().skip(1).step_by(2) {
        p.y = None;
    }
    gaps.append(&alternating).unwrap();
    let id = alternating.last().unwrap().id + 1;
    assert_eq!(gaps.append(&[point(id)]), Err(ChartError::Capacity));
    gaps.append(&[
        ChartPoint {
            y: None,
            ..point(id)
        },
        point(id + 1),
    ])
    .unwrap();
    assert_eq!(gaps.snapshot().stream_revision(), Some(2));
}

#[test]
fn captured_pan_during_updates_can_be_cancelled_to_the_new_tail() {
    let stream = feed(500);
    stream.append(&batch(0, 500)).unwrap();
    let mut m = model(&stream);
    m.follow_latest(120).unwrap();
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
    let size = Size::new(840., 540.);
    ui.update(size).unwrap();
    let p = ui.chart_shared_geometry(id).unwrap().unwrap().plot;
    let position = Point::new(p.x + p.width * 0.5, p.y + p.height * 0.5);
    ui.dispatch(InputEvent::PointerDown {
        position,
        button: PointerButton::Primary,
        modifiers: Modifiers {
            control: true,
            ..Default::default()
        },
    })
    .unwrap();
    ui.dispatch(InputEvent::PointerMoved {
        position: Point::new(position.x + 71., position.y),
    })
    .unwrap();
    let fixed = ui.chart_model(id).unwrap().x_range();
    stream.append(&batch(500, 11)).unwrap();
    ui.update_chart_stream(id, stream.take_pending().unwrap())
        .unwrap();
    ui.update(size).unwrap();
    assert_eq!(ui.runtime.captured(), Some(id));
    assert_eq!(ui.chart_model(id).unwrap().x_range(), fixed);
    ui.dispatch(InputEvent::KeyDown {
        key: Key::Escape,
        modifiers: Default::default(),
        repeat: false,
    })
    .unwrap();
    assert_eq!(ui.runtime.captured(), None);
    assert_eq!(ui.chart_model(id).unwrap().x_range(), range(391., 510.));
    assert!(ui.chart_model(id).unwrap().is_following_latest());
    assert!(ui.take_chart_selection_changes().is_empty());
}

#[test]
fn multi_level_history_crosses_index_boundaries_without_losing_tied_extrema() {
    // Partial final leaf, a partial group, and more than 32 * 32 leaves.
    let capacity = 262_403;
    let stream = feed(capacity);
    let mut samples = batch(0, capacity + 8201);
    for p in &mut samples {
        p.x = (p.id / 13) as f64;
        p.y = match p.id {
            8192 | 9000 | 262_401 | 262_433 => None,
            16_383 | 262_404 => Some(1_000.),
            16_384 | 262_405 => Some(-1_000.),
            _ => p.y,
        };
    }
    stream.append(&samples[..capacity]).unwrap();
    let mut live = model(&stream);
    let saved = live.clone();
    stream.append(&samples[capacity..]).unwrap();
    live.update_stream(stream.take_pending().unwrap()).unwrap();
    assert_eq!(saved.sample(key(0)), Some(samples[0]));
    assert_eq!(live.sample(key(0)), None);
    for (model, src) in [(&saved, &samples[..capacity]), (&live, &samples[8201..])] {
        let data = ChartDataSeries::new(vec![ChartSeries {
            id: 3,
            label: "Input".into(),
            points: src.to_vec(),
        }])
        .unwrap();
        let other = ChartModel::from_data_series(data, ChartSettings::default()).unwrap();
        for width in [1., 127., 1280., 2048.] {
            let rect = Rect { width, ..plot() };
            let actual = model.shared_geometry(rect).unwrap();
            let expected = other.shared_geometry(rect).unwrap();
            assert_eq!(actual.points, expected.points);
            assert_eq!(actual.segments, expected.segments);
        }
    }
}

#[test]
fn vector_page_keeps_its_segments_after_the_ring_is_overwritten() {
    use rust_desktop_ui_controls::printing::{ChartPrintOptions, export_pdf, from_chart};
    use rust_desktop_ui_text::TextEngine;

    let stream = feed(32_768);
    stream.append(&batch(1, 32_768)).unwrap();
    stream.append(&batch(32_769, 97)).unwrap();
    let mut live = model(&stream);
    let mut engine = TextEngine::new();
    let snapshot = from_chart(
        &live,
        &mut engine,
        "History",
        ChartPrintOptions::default(),
        || false,
    )
    .unwrap();
    let paths = &snapshot.pages()[0].scene.stroke_paths;
    let counts = paths.iter().map(|p| p.segments.len()).collect::<Vec<_>>();
    assert!(counts.len() > 50);
    stream.append(&batch(40_000, 32_768)).unwrap();
    live.update_stream(stream.take_pending().unwrap()).unwrap();
    assert!(live.sample(key(98)).is_none());

    let pdf = export_pdf(&snapshot, &mut engine, || false).unwrap();
    let parsed = lopdf::Document::load_mem(&pdf).unwrap();
    let page = *parsed.get_pages().values().next().unwrap();
    let content = lopdf::content::Content::decode(&parsed.get_page_content(page)).unwrap();
    let mut strokes = Vec::new();
    for (i, op) in content.operations.iter().enumerate() {
        if op.operator == "S" {
            let count = content.operations[..i]
                .iter()
                .rev()
                .take_while(|item| matches!(item.operator.as_str(), "m" | "l"))
                .count();
            assert!(count.is_multiple_of(2));
            strokes.push(count / 2);
        }
    }
    assert_eq!(strokes, counts);
}
