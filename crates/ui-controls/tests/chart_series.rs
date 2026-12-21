use rust_desktop_ui_controls::{
    ChartDataSeries, ChartError, ChartMarkerMode, ChartModel, ChartPoint, ChartPointKey,
    ChartRange, ChartScale, ChartSeries, ChartSettings, ChartView, Controls, MAX_CHART_COLUMNS,
    MAX_CHART_POINTS, MAX_CHART_RUNS, Theme,
    printing::{ChartPrintOptions, from_chart},
};
use rust_desktop_ui_core::{InputEvent, Key, LayoutStyle, Length, PointerButton, Rect, Size};
use rust_desktop_ui_text::TextEngine;
use std::sync::Arc;

fn key(point: i64) -> ChartPointKey {
    ChartPointKey { series: 7, point }
}
fn point(id: i64, x: f64, y: Option<f64>) -> ChartPoint {
    ChartPoint { id, x, y }
}
fn xy(points: Vec<ChartPoint>) -> ChartSeries {
    ChartSeries {
        id: 7,
        label: "Values".into(),
        points,
    }
}
fn range(minimum: f64, maximum: f64) -> ChartRange {
    ChartRange { minimum, maximum }
}
fn uniform(n: usize) -> ChartModel {
    let data = ChartDataSeries::uniform(7, "Signal", 0, 0., 1., (0..n).map(|i| i as f64).collect())
        .unwrap();
    ChartModel::from_data_series(data, ChartSettings::default()).unwrap()
}
fn plot(width: f32) -> Rect {
    Rect::new(0., 0., width, 200.)
}
#[test]
fn raw_snapshot_is_shared_until_valid_view_or_data_change() {
    let mut m = uniform(20_000);
    let g = m.shared_geometry(plot(51.)).unwrap();
    let mut copy = m.clone();
    copy.set_marker_mode(ChartMarkerMode::Selected);
    copy.select(Some(key(400))).unwrap();
    assert_eq!(copy.sample(key(400)).unwrap().x, 400.);
    assert_eq!(copy.selected(), Some(key(400)));
    assert_eq!(m.selected(), None);
    assert!(Arc::ptr_eq(&g, &copy.shared_geometry(plot(51.)).unwrap()));
    assert_eq!(
        copy.set_pixel_scale(f32::NAN),
        Err(ChartError::InvalidViewport)
    );
    assert_eq!(
        copy.set_view_ranges(Some(range(0., 1e-14)), None),
        Err(ChartError::CoordinateOverflow)
    );
    assert!(Arc::ptr_eq(&g, &copy.shared_geometry(plot(51.)).unwrap()));
    copy.set_pixel_scale(2.).unwrap();
    let scaled = copy.shared_geometry(plot(51.)).unwrap();
    assert!(scaled.points.len() > g.points.len());
    copy.set_view_ranges(Some(range(399., 404.)), None).unwrap();
    assert_eq!(copy.shared_geometry(plot(51.)).unwrap().points.len(), 6);
    assert!(Arc::ptr_eq(&g, &m.shared_geometry(plot(51.)).unwrap()));
    let replacement = ChartDataSeries::uniform(7, "New", 399, 0., 1., vec![5., 3.]).unwrap();
    assert_eq!(
        copy.replace_data_series(
            replacement.clone(),
            ChartSettings {
                view: ChartView::Bar,
                ..Default::default()
            }
        ),
        Err(ChartError::InvalidView)
    );
    assert_eq!(copy.describe(key(400)), Some("Signal: X 400, Y 400".into()));
    copy.replace_data_series(replacement, ChartSettings::default())
        .unwrap();
    assert_eq!(copy.selected(), Some(key(400)));
    assert_eq!(copy.point(key(400)), Some(&copy.series()[0].points[1]));
    assert_eq!(copy.marker_mode(), ChartMarkerMode::Selected);
    assert_eq!(copy.pixel_scale(), 2.);
    copy.replace_data_series(
        ChartDataSeries::new(vec![]).unwrap(),
        ChartSettings::default(),
    )
    .unwrap();
    assert_eq!(copy.selected(), None);
    m.pan(0.1, 0.).unwrap();
    assert!(g.mark(key(0)).is_some());
    assert!(m.shared_geometry(plot(51.)).unwrap().mark(key(0)).is_none());
}

#[test]
fn ordered_data_validation_and_exact_legacy_contract() {
    let new = |points| ChartDataSeries::new(vec![xy(points)]);
    let unordered = vec![point(1, 2., Some(1.)), point(2, 1., Some(2.))];
    assert!(ChartModel::new(vec![xy(unordered.clone())], ChartSettings::default()).is_ok());
    assert_eq!(new(unordered).unwrap_err(), ChartError::InvalidTopology);
    assert_eq!(
        new(vec![point(1, 2., None), point(1, 2., Some(2.))]).unwrap_err(),
        ChartError::DuplicateIdentity
    );
    assert_eq!(
        ChartDataSeries::new(vec![xy(vec![]), xy(vec![])]).unwrap_err(),
        ChartError::DuplicateIdentity
    );
    assert_eq!(
        ChartDataSeries::uniform(7, "A", i64::MAX, 0., 1., vec![1., 2.]).unwrap_err(),
        ChartError::InvalidRange
    );
    assert_eq!(
        ChartDataSeries::uniform(7, "A", 0, 0., 1., vec![f64::NAN]).unwrap_err(),
        ChartError::NonFinite
    );
    assert_eq!(
        ChartDataSeries::uniform(7, "A", 0, 0., 0., vec![]).unwrap_err(),
        ChartError::InvalidRange
    );
    let gaps = (0..=2 * MAX_CHART_RUNS)
        .map(|i| point(i as i64, i as f64, (i % 2 == 0).then_some(1.)))
        .collect();
    assert_eq!(new(gaps).unwrap_err(), ChartError::Capacity);
    let many: Vec<_> = (0..=MAX_CHART_POINTS)
        .map(|i| point(i as i64, i as f64, Some(0.)))
        .collect();
    assert_eq!(
        ChartModel::new(vec![xy(many)], ChartSettings::default()).unwrap_err(),
        ChartError::Capacity
    );
    let fractional = new(vec![
        point(3, 0., None),
        point(1, 1.5, Some(1.)),
        point(2, 3., Some(3.)),
    ])
    .unwrap();
    for x_scale in [ChartScale::Log10, ChartScale::UtcMilliseconds] {
        assert_eq!(
            ChartModel::from_data_series(
                fractional.clone(),
                ChartSettings {
                    x_scale,
                    x_range: Some(range(2., 3.)),
                    ..Default::default()
                }
            )
            .unwrap_err(),
            ChartError::InvalidRange
        );
    }
}

#[test]
fn neighbors_clip_crossings_but_never_join_runs() {
    let make = |points| {
        ChartModel::from_data_series(
            ChartDataSeries::new(vec![xy(points)]).unwrap(),
            ChartSettings {
                x_range: Some(range(3., 7.)),
                ..Default::default()
            },
        )
        .unwrap()
        .geometry(plot(40.))
        .unwrap()
    };
    let a = point(17, 0., Some(1.));
    let b = point(-4, 10., Some(3.));
    let g = make(vec![a, b]);
    assert!(g.points.is_empty());
    assert_eq!(g.segments.len(), 1);
    assert_eq!((g.segments[0].start.x, g.segments[0].end.x), (0., 40.));
    for x in [0., 1., 5., 8., 10.] {
        assert!(make(vec![a, point(0, x, None), b]).segments.is_empty());
    }
    let g = make(vec![
        point(9, 3., Some(0.)),
        point(-7, 3., Some(0.)),
        point(2, 7., Some(1.)),
    ]);
    assert_eq!(g.hit_test(g.points[0].position, 0.), Some(key(9)));
    assert_eq!(g.mark(key(-7)).unwrap(), g.points[1]);
}

#[test]
fn indexed_buckets_match_direct_scan_in_original_order_on_all_x_scales() {
    let n = 24_009;
    for scale in [
        ChartScale::Linear,
        ChartScale::UtcMilliseconds,
        ChartScale::Log10,
    ] {
        let start = if scale == ChartScale::UtcMilliseconds {
            1_800_000_000_000.
        } else {
            1.
        };
        let points: Vec<_> = (0..n)
            .map(|i| {
                let x = start + ((i / 3) * (i / 3)) as f64;
                let y = match i {
                    0 | 1847 | 1848 | 16000 | 24008 => None,
                    7501 => Some(87.),
                    7502 => Some(-73.),
                    _ => Some(((i * 19) % 37) as f64),
                };
                point(50_000 - i as i64, x, y)
            })
            .collect();
        let data = ChartDataSeries::new(vec![xy(points.clone())]).unwrap();
        let mut m = ChartModel::from_data_series(
            data,
            ChartSettings {
                x_scale: scale,
                ..Default::default()
            },
        )
        .unwrap();
        let project = |x: f64| {
            if scale == ChartScale::Log10 {
                x.log10()
            } else {
                x
            }
        };
        for (lo, hi) in [(0, n - 1), (61, 21_977), (7037, 8193)] {
            let x = range(points[lo].x, points[hi].x);
            m.set_view_ranges(Some(x), None).unwrap();
            for w in [1, 5, 64, 127, 2048, 5000] {
                let g = m.geometry(plot(w as f32)).unwrap();
                let columns = w.min(MAX_CHART_COLUMNS);
                let visible: Vec<_> = points
                    .iter()
                    .filter(|p| (x.minimum..=x.maximum).contains(&p.x))
                    .copied()
                    .collect();
                let column = |p: &ChartPoint| {
                    (((project(p.x) - project(x.minimum))
                        / (project(x.maximum) - project(x.minimum))
                        * columns as f64) as usize)
                        .min(columns - 1)
                };
                let mut expected = Vec::new();
                for run in visible.split(|p| p.y.is_none()) {
                    for bucket in run.chunk_by(|a, b| column(a) == column(b)) {
                        let mut min = 0;
                        let mut max = 0;
                        for (i, p) in bucket.iter().enumerate() {
                            if p.y < bucket[min].y {
                                min = i;
                            }
                            if p.y > bucket[max].y {
                                max = i;
                            }
                        }
                        for (i, p) in bucket.iter().enumerate() {
                            if visible.len() <= 4 * columns
                                || bucket.len() <= 4
                                || [0, min, max, bucket.len() - 1].contains(&i)
                            {
                                expected.push(p.id);
                            }
                        }
                    }
                }
                assert_eq!(
                    g.points.iter().map(|p| p.key.point).collect::<Vec<_>>(),
                    expected,
                    "{scale:?} {w}"
                );
                assert!(g.segments.len() <= 4 * (columns + 4));
                assert!(g.points.iter().any(|m| m.key == key(50_000 - 7501)));
                assert!(g.points.iter().any(|m| m.key == key(50_000 - 7502)));
                for i in [1847, 16000] {
                    let gap = points[i].x;
                    if gap > x.minimum && gap < x.maximum {
                        let at = ((project(gap) - project(x.minimum))
                            / (project(x.maximum) - project(x.minimum))
                            * w as f64) as f32;
                        assert!(!g.segments.iter().any(|s| s.start.x < at && at < s.end.x));
                    }
                }
            }
        }
    }
}

#[test]
fn raw_hit_keyboard_selection_and_print_survive_reduction() {
    let mut ui = Controls::new(Theme::HighContrastDark).unwrap();
    let id = ui
        .chart(
            ui.root(),
            uniform(100_000),
            LayoutStyle {
                width: Length::Percent(1.),
                height: Length::Percent(1.),
                ..Default::default()
            },
        )
        .unwrap();
    let size = Size::new(800., 480.);
    ui.update(size).unwrap();
    let g = ui.chart_shared_geometry(id).unwrap().unwrap();
    let target = (51000..52000)
        .map(key)
        .find(|k| !g.points.iter().any(|m| m.key == *k))
        .unwrap();
    let position = g.mark(target).unwrap().position;
    assert_eq!(g.hit_test(position, 0.), Some(target));
    let before = ui.scene().rounded_rectangles.len();
    ui.dispatch(InputEvent::PointerDown {
        position,
        button: PointerButton::Primary,
        modifiers: Default::default(),
    })
    .unwrap();
    ui.dispatch(InputEvent::PointerUp {
        position,
        button: PointerButton::Primary,
        modifiers: Default::default(),
    })
    .unwrap();
    ui.update(size).unwrap();
    assert!(Arc::ptr_eq(
        &g,
        &ui.chart_shared_geometry(id).unwrap().unwrap()
    ));
    assert_eq!(ui.chart_model(id).unwrap().selected(), Some(target));
    assert_eq!(ui.take_chart_selection_changes().len(), 1);
    assert!(ui.scene().rounded_rectangles.len() >= before + 3);
    for (k, expected) in [
        (Key::ArrowRight, target.point + 1),
        (Key::ArrowLeft, target.point),
        (Key::End, 99999),
        (Key::Home, 0),
    ] {
        ui.dispatch(InputEvent::KeyDown {
            key: k,
            modifiers: Default::default(),
            repeat: false,
        })
        .unwrap();
        assert_eq!(ui.chart_model(id).unwrap().selected(), Some(key(expected)));
        assert!(
            ui.chart_semantic_value(id)
                .unwrap()
                .contains(&expected.to_string())
        );
    }
    ui.set_chart_selected(id, Some(target)).unwrap();
    let mut model = ui.chart_model(id).unwrap().clone();
    model.set_pixel_scale(2.).unwrap();
    let snapshot = |model: &ChartModel, include_selection: bool| {
        from_chart(
            model,
            &mut TextEngine::new(),
            "Signal",
            ChartPrintOptions {
                include_selection,
                ..Default::default()
            },
            || false,
        )
        .unwrap()
    };
    let page = snapshot(&model, true);
    let plain = snapshot(&model, false);
    assert!(
        page.pages()[0].scene.rounded_rectangles.len()
            > plain.pages()[0].scene.rounded_rectangles.len()
    );
    assert_eq!(model.selected(), Some(target));
    assert_eq!(model.pixel_scale(), 2.);
    model.set_pixel_scale(1.).unwrap();
    assert_eq!(
        page.pages()[0].scene.stroke_paths,
        snapshot(&model, true).pages()[0].scene.stroke_paths
    );
}

#[test]
fn geometry_and_marker_budgets_are_shared_across_series() {
    let rows = (0..16)
        .map(|id| ChartSeries {
            id,
            label: format!("Line {id}"),
            points: (0..4000)
                .map(|i| point(i, i as f64, Some((i % 97) as f64)))
                .collect(),
        })
        .collect();
    let mut model = ChartModel::from_data_series(
        ChartDataSeries::new(rows).unwrap(),
        ChartSettings {
            view: ChartView::Sparkline,
            ..Default::default()
        },
    )
    .unwrap();
    let g = model.geometry(plot(9000.)).unwrap();
    assert!(g.points.len() <= 4 * MAX_CHART_COLUMNS);
    assert_eq!(g.segments.len() + 16, g.points.len());
    let mut ui = Controls::new(Theme::FluentLight).unwrap();
    let id = ui
        .chart(
            ui.root(),
            model.clone(),
            LayoutStyle {
                width: Length::Percent(1.),
                height: Length::Percent(1.),
                ..Default::default()
            },
        )
        .unwrap();
    let size = Size::new(550., 220.);
    let mut counts = Vec::new();
    for mode in [
        ChartMarkerMode::Auto,
        ChartMarkerMode::Selected,
        ChartMarkerMode::All,
    ] {
        model.set_marker_mode(mode);
        ui.set_chart_model(id, model.clone()).unwrap();
        ui.update(size).unwrap();
        counts.push(ui.scene().rounded_rectangles.len());
    }
    assert_eq!(counts[0], counts[1]);
    let g = ui.chart_shared_geometry(id).unwrap().unwrap();
    assert_eq!(counts[2] - counts[1], g.points.len());
    assert_eq!(g.hit_test(g.points[0].position, 0.).unwrap().series, 0);
}
