use rust_desktop_ui_controls::{
    ChartError, ChartModel, ChartPoint, ChartPointKey, ChartRange, ChartScale, ChartSeries,
    ChartSettings, ChartView, Controls, MAX_CHART_DENSITY_CELLS, MAX_CHART_POINTS, Theme,
    printing::{ChartPrintOptions, export_pdf, from_chart},
};
use rust_desktop_ui_core::{
    InputEvent, Key, LayoutStyle, Length, Point, PointerButton, Rect, Size,
};
use rust_desktop_ui_text::TextEngine;
use std::sync::Arc;

fn point(id: i64, x: f64, y: f64) -> ChartPoint {
    ChartPoint { id, x, y: Some(y) }
}
fn key(point: i64) -> ChartPointKey {
    ChartPointKey { series: 7, point }
}
fn series(points: Vec<ChartPoint>) -> ChartSeries {
    ChartSeries {
        id: 7,
        label: "Cloud".into(),
        points,
    }
}
fn settings() -> ChartSettings {
    ChartSettings {
        view: ChartView::Scatter,
        ..Default::default()
    }
}
fn range(minimum: f64, maximum: f64) -> ChartRange {
    ChartRange { minimum, maximum }
}
fn plot() -> Rect {
    Rect::new(1.25, 4.75, 795., 411.)
}

#[test]
fn rejects_bad_input_and_replaces_data_atomically() {
    let source = series(vec![point(17, 2., 4.), point(-3, 1., 2.)]);
    let new = |p| ChartModel::from_scatter(series(p), settings()).unwrap_err();
    assert_eq!(
        ChartModel::from_scatter(source.clone(), ChartSettings::default()).unwrap_err(),
        ChartError::InvalidView
    );
    assert_eq!(new(vec![point(1, 1., f64::NAN)]), ChartError::NonFinite);
    assert_eq!(
        new(vec![point(1, f64::INFINITY, 0.)]),
        ChartError::NonFinite
    );
    assert_eq!(
        new(vec![point(1, 1., 2.), point(1, 2., 3.)]),
        ChartError::DuplicateIdentity
    );
    let mut m = ChartModel::from_scatter(source, settings()).unwrap();
    m.select(Some(key(-3))).unwrap();
    m.set_pixel_scale(1.5).unwrap();
    let before = m.shared_geometry(plot()).unwrap();
    for scale in [ChartScale::Log10, ChartScale::UtcMilliseconds] {
        let bad = series(vec![point(1, -1.25, 0.)]);
        assert_eq!(
            m.replace_scatter(
                bad,
                ChartSettings {
                    x_scale: scale,
                    x_range: Some(range(1., 10.)),
                    ..settings()
                }
            ),
            Err(ChartError::InvalidRange)
        );
        assert!(Arc::ptr_eq(&before, &m.shared_geometry(plot()).unwrap()));
    }
    m.replace_scatter(series(vec![point(-3, 4., 5.)]), settings())
        .unwrap();
    assert_eq!(m.selected(), Some(key(-3)));
    assert_eq!(m.describe(key(-3)).unwrap(), "Cloud: X 4, Y 5");
    assert_eq!(m.pixel_scale(), 1.5);
    assert_eq!(before.points[0].key, key(17));
    m.replace_scatter(
        series(vec![ChartPoint {
            id: -3,
            x: 1.,
            y: None,
        }]),
        settings(),
    )
    .unwrap();
    assert!(m.selected().is_none());
    assert!(m.sample(key(-3)).unwrap().y.is_none());
    assert_eq!(m.select(Some(key(-3))), Err(ChartError::UnknownPoint));
    let g = m.geometry(plot()).unwrap();
    assert!(g.density.is_empty() && g.points.is_empty());
    assert_eq!(g.hit_test(Point::new(44., 24.), 1000.), None);
}

#[test]
fn cells_count_only_visible_originals_and_zoom_restores_markers() {
    let points = (0..100_000)
        .map(|i| {
            let mut p = point(100_000 - i, (i * 751 % 1000) as f64, (i / 1000) as f64);
            if i % 19 == 0 {
                p.y = None;
            }
            p
        })
        .collect::<Vec<_>>();
    assert_eq!(
        ChartModel::new(vec![series(points.clone())], settings()).unwrap_err(),
        ChartError::Capacity
    );
    let mut m = ChartModel::from_scatter(series(points), settings()).unwrap();
    let visible = |p: &&ChartPoint| {
        (47.0..=832.).contains(&p.x) && p.y.is_some_and(|y| (12.0..=83.).contains(&y))
    };
    let expected = m.series()[0].points.iter().filter(visible).count();
    let target = m.series()[0].points.iter().find(visible).unwrap().id;
    m.select(Some(key(target))).unwrap();
    m.set_view_ranges(Some(range(47., 832.)), Some(range(12., 83.)))
        .unwrap();
    for scale in [1., 1.25, 1.5, 1.75, 2.] {
        m.set_pixel_scale(scale).unwrap();
        for width in [1., 414., 1100., 100000.] {
            let g = m.shared_geometry(Rect { width, ..plot() }).unwrap();
            assert!(g.points.is_empty() && g.density.len() <= MAX_CHART_DENSITY_CELLS);
            assert_eq!(
                g.density.iter().map(|c| c.count as usize).sum::<usize>(),
                expected
            );
            for c in &g.density {
                assert!(c.count > 0 && c.bounds.width > 0. && c.bounds.height > 0.);
                assert!(c.bounds.x >= g.plot.x && c.bounds.y >= g.plot.y);
                assert!(c.bounds.x + c.bounds.width <= g.plot.x + width + 0.01);
                assert!(c.bounds.y + c.bounds.height <= g.plot.y + g.plot.height + 0.01);
            }
            let p = g.mark(key(target)).unwrap().position;
            assert_eq!(g.hit_test(p, 0.), Some(key(target)));
        }
    }
    m.set_view_ranges(Some(range(900., 980.)), Some(range(45., 50.)))
        .unwrap();
    let g = m.geometry(plot()).unwrap();
    assert!(g.density.is_empty() && !g.points.is_empty());
    assert_eq!(g.mark(key(target)), None);
    let original = m.series()[0]
        .points
        .iter()
        .filter(|p| (900.0..=980.).contains(&p.x) && p.y.is_some_and(|y| (45.0..=50.).contains(&y)))
        .copied()
        .collect();
    let other = ChartModel::new(vec![series(original)], m.settings().clone()).unwrap();
    assert_eq!(g.points, other.geometry(plot()).unwrap().points);
    m.set_view_ranges(None, None).unwrap();
    assert_eq!(m.selected(), Some(key(target)));
    assert!(m.geometry(plot()).unwrap().mark(key(target)).is_some());
}

#[test]
fn nearest_matches_exhaustive_search_in_projected_screen_space() {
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
        let points = (0..12000)
            .map(|i| {
                point(
                    -i,
                    start + (i * 313 % 12001) as f64,
                    1. + (i * 827 % 12001) as f64,
                )
            })
            .collect();
        let m = ChartModel::from_scatter(
            series(points),
            ChartSettings {
                x_scale: scale,
                y_scale: ChartScale::Log10,
                x_range: Some(range(start + 61., start + 11512.)),
                y_range: Some(range(7., 11619.)),
                ..settings()
            },
        )
        .unwrap();
        let g = m.geometry(plot()).unwrap();
        assert!(!g.density.is_empty());
        let marks = m.series()[0]
            .points
            .iter()
            .filter_map(|p| g.mark(key(p.id)))
            .collect::<Vec<_>>();
        assert_eq!(
            marks.len(),
            g.density.iter().map(|c| c.count as usize).sum::<usize>()
        );
        for i in 0..45 {
            let q = Point::new(2. + (i * 237 % 785) as f32, 6. + (i * 71 % 404) as f32);
            let d = |p: Point| {
                (f64::from(p.x) - f64::from(q.x)).powi(2)
                    + (f64::from(p.y) - f64::from(q.y)).powi(2)
            };
            let best = marks
                .iter()
                .min_by(|a, b| d(a.position).total_cmp(&d(b.position)))
                .unwrap();
            for r in [0., 9., 1000.] {
                assert_eq!(
                    g.hit_test(q, r),
                    (d(best.position) <= f64::from(r).powi(2)).then_some(best.key)
                );
            }
        }
        assert_eq!(g.hit_test(Point::new(0., 0.), 100.), None);
        assert_eq!(g.hit_test(Point::new(20., 40.), f32::NAN), None);
    }
}

#[test]
fn collapsed_cloud_preserves_first_input_identity_at_exact_threshold() {
    for n in [MAX_CHART_POINTS, MAX_CHART_POINTS + 1, 60_000] {
        let points = (0..n).map(|i| point(-(i as i64), 7., 8.)).collect();
        let m = ChartModel::from_scatter(series(points), settings()).unwrap();
        let g = m.geometry(plot()).unwrap();
        let q = g.mark(key(-19)).unwrap().position;
        assert_eq!(g.hit_test(q, 0.), Some(key(0)));
        if n > MAX_CHART_POINTS {
            assert_eq!(g.density.len(), 1);
            assert_eq!(g.density[0].count as usize, n);
        } else {
            assert_eq!(g.points.len(), n);
        }
    }
}

#[test]
fn selection_uses_raw_order_and_pdf_keeps_vector_cells() {
    let mut ui = Controls::new(Theme::HighContrastDark).unwrap();
    let mut points = (0..20000)
        .map(|i| point(i, (i * 397 % 20000) as f64, (i * 113 % 20000) as f64))
        .collect::<Vec<_>>();
    for p in &mut points[1001..1150] {
        p.y = None;
    }
    let model = ChartModel::from_scatter(series(points), settings()).unwrap();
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
    let position = g.mark(key(1000)).unwrap().position;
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
    assert_eq!(ui.chart_model(id).unwrap().selected(), Some(key(1000)));
    for (k, i) in [
        (Key::ArrowRight, 1150),
        (Key::ArrowLeft, 1000),
        (Key::End, 19999),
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
        "Cloud",
        ChartPrintOptions {
            include_selection: true,
            ..Default::default()
        },
        || false,
    )
    .unwrap();
    let count = page.pages()[0].scene.rectangles.len();
    assert!(count > 1000);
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
fn tiny_cluster_beside_an_outlier_uses_real_coordinates_for_every_cell() {
    let mut points = (0..10000)
        .map(|id| point(id, (id % 100) as f64 + 0.5, (id / 100) as f64 + 0.5))
        .collect::<Vec<_>>();
    points.push(point(10000, 1e9, 1e9));
    let mut m = ChartModel::from_scatter(
        series(points),
        ChartSettings {
            x_range: Some(range(0., 100.)),
            y_range: Some(range(0., 100.)),
            ..settings()
        },
    )
    .unwrap();
    let g = m.shared_geometry(Rect::new(0., 0., 500., 500.)).unwrap();
    assert_eq!(g.scatter_count(), Some(10000));
    let mut sum = 0;
    for cell in &g.density {
        let r = cell.bounds;
        let inside = |start: f32, size: f32| {
            (0..100)
                .filter(|i| {
                    let at = (*i as f32 + 0.5) * 5.;
                    at >= start && at < start + size
                })
                .count()
        };
        assert_eq!(
            cell.count as usize,
            // The lower raw Y edge is inclusive. Screen Y grows downwards.
            inside(r.x, r.width) * inside(500. - (r.y + r.height), r.height)
        );
        sum += cell.count;
    }
    assert_eq!(sum, 10000);
    m.zoom_at(100., (0.5, 0.5)).unwrap();
    let g = m.shared_geometry(plot()).unwrap();
    assert_eq!(
        g.points.iter().map(|p| p.key.point).collect::<Vec<_>>(),
        [4949, 4950, 5049, 5050]
    );
    assert_eq!(g.scatter_count(), Some(4));
}

#[test]
fn overview_frontier_matches_direct_counts_through_partial_edges() {
    // All coordinates lie at exact cell centres on an integral screen grid.
    let mut points: Vec<_> = (0..300_000)
        .map(|id| point(id, (id % 128) as f64 + 0.5, ((id / 128) % 64) as f64 + 0.5))
        .collect();
    // Add extrema to make the grid boundaries exact.
    points.extend([point(300_000, 0., 0.), point(300_001, 128., 64.)]);
    let mut m = ChartModel::from_scatter(series(points), settings()).unwrap();
    for shift in [0., 0.25, 0.5, 0.75, 1.] {
        let x = range(3. + shift, 123. + shift);
        let y = range(5. - shift, 61. - shift);
        m.set_view_ranges(Some(x), Some(y)).unwrap();
        let g = m.shared_geometry(Rect::new(0., 0., 600., 280.)).unwrap();
        let mut counts = [[0u32; 128]; 64];
        for p in &m.series()[0].points {
            if (x.minimum..=x.maximum).contains(&p.x)
                && (y.minimum..=y.maximum).contains(&p.y.unwrap())
            {
                counts[p.y.unwrap() as usize][p.x as usize] += 1;
            }
        }
        let mut total = 0;
        for c in &g.density {
            let r = c.bounds;
            let col = (x.minimum + f64::from(r.x + r.width * 0.5) / 5.) as usize;
            let row = (y.maximum - f64::from(r.y + r.height * 0.5) / 5.) as usize;
            assert_eq!(std::mem::take(&mut counts[row][col]), c.count);
            total += c.count;
        }
        assert!(counts.into_iter().flatten().all(|n| n == 0));
        assert_eq!(g.scatter_count(), Some(total as usize));
    }
}
