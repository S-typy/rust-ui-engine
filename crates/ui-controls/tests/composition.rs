use rust_desktop_ui_controls::{
    Controls, Theme, dashboard::*, media::*, report_designer::*, reports::*,
};
use rust_desktop_ui_core::*;
use rust_desktop_ui_data::*;
use std::{
    collections::BTreeMap,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};
fn table() -> DataTable {
    DataTable::new(
        TableSchema::new(vec![
            FieldSchema::new("id", FieldType::Integer),
            FieldSchema::new("group", FieldType::Text),
            FieldSchema::new("amount", FieldType::Integer),
        ])
        .unwrap(),
        (1..=4)
            .map(|i| {
                DataRow::new(
                    i,
                    vec![
                        CellValue::Integer(i),
                        CellValue::Text(if i % 2 == 0 { "even" } else { "odd" }.into()),
                        CellValue::Integer(i * 10),
                    ],
                )
            })
            .collect(),
    )
    .unwrap()
}
fn report() -> ReportDesignerSession {
    let d = ReportDefinition {
        detail: ReportBand {
            height: 32.0,
            items: vec![ReportItem::Text {
                x: 0.0,
                y: 0.0,
                width: 200.0,
                font_size: 16.0,
                bold: false,
                color: Color::rgb(0, 0, 0),
                value: ReportValue::Expression(QueryExpression::field("amount")),
            }],
        },
        ..Default::default()
    };
    ReportDesignerSession::new(d, table(), BTreeMap::new()).unwrap()
}
#[test]
fn report_configuration_parameters_undo_and_invalid_candidate_are_atomic() {
    let mut s = report();
    let original = s.save().unwrap();
    let mut d = s.definition().clone();
    d.parameters
        .push(FieldSchema::new("caption", FieldType::Text));
    if let ReportItem::Text { value, bold, .. } = &mut d.detail.items[0] {
        *value = ReportValue::Parameter("caption".into());
        *bold = true;
    }
    s.replace_configuration(
        s.revision(),
        d.clone(),
        BTreeMap::from([("caption".into(), CellValue::Text("日本語".into()))]),
    )
    .unwrap();
    let accepted = s.save().unwrap();
    let revision = s.revision();
    d.page_size.width = -1.0;
    assert!(
        s.replace_configuration(revision, d, BTreeMap::new())
            .is_err()
    );
    assert_eq!(s.revision(), revision);
    assert_eq!(s.save().unwrap(), accepted);
    assert_eq!(s.parameters()["caption"], CellValue::Text("日本語".into()));
    s.undo().unwrap();
    assert_eq!(s.save().unwrap(), original);
    assert!(s.parameters().is_empty());
    s.redo().unwrap();
    assert_eq!(s.save().unwrap(), accepted);
    assert_eq!(s.parameters()["caption"], CellValue::Text("日本語".into()));
}
fn designer() -> (Controls, ReportDesigner) {
    let mut ui = Controls::new(Theme::FluentLight).unwrap();
    let root = ui.root();
    let mut v = ReportDesigner::mount(
        &mut ui,
        root,
        report(),
        LayoutStyle {
            width: Length::Percent(1.0),
            height: Length::Percent(1.0),
            ..Default::default()
        },
    )
    .unwrap();
    for _ in 0..3 {
        ui.update(Size::new(1100.0, 900.0)).unwrap();
        v.refresh(&mut ui).unwrap();
    }
    (ui, v)
}
#[test]
fn report_inspector_uses_typed_grid_and_preserves_invalid_draft() {
    let (mut ui, mut v) = designer();
    v.session_mut()
        .select(Some(ReportSelection {
            band: ReportBandKind::Detail,
            item: 0,
        }))
        .unwrap();
    v.activate(&mut ui, v.action_widget("settings").unwrap())
        .unwrap();
    let set = |v: &mut ReportDesigner, ui: &mut Controls, name: &str, value| {
        let grid = v.property_grid_mut().unwrap();
        grid.begin_edit(ui, name).unwrap();
        grid.set_draft(ui, name, value).unwrap();
    };
    set(&mut v, &mut ui, "width", CellValue::Real(-10.0));
    let saved = v.session().save().unwrap();
    assert!(
        v.activate(&mut ui, v.action_widget("settings_apply").unwrap())
            .is_err()
    );
    assert_eq!(v.session().save().unwrap(), saved);
    assert!(v.property_grid().is_some());
    set(&mut v, &mut ui, "width", CellValue::Real(640.0));
    set(&mut v, &mut ui, "bold", CellValue::Bool(true));
    set(&mut v, &mut ui, "band3", CellValue::Real(48.0));
    set(&mut v, &mut ui, "new_name", CellValue::Text("limit".into()));
    set(
        &mut v,
        &mut ui,
        "new_type",
        CellValue::Text("Integer".into()),
    );
    set(&mut v, &mut ui, "new_value", CellValue::Text("42".into()));
    v.activate(&mut ui, v.action_widget("settings_apply").unwrap())
        .unwrap();
    assert!(v.property_grid().is_none());
    assert_eq!(v.session().definition().page_size.width, 640.0);
    assert_eq!(v.session().definition().detail.height, 48.0);
    assert!(matches!(
        v.session().definition().detail.items[0],
        ReportItem::Text { bold: true, .. }
    ));
    assert_eq!(v.session().parameters()["limit"], CellValue::Integer(42));
    v.session_mut().undo().unwrap();
    assert_eq!(v.session().save().unwrap(), saved);
}
#[test]
fn report_canvas_items_focus_capture_cancel_and_composition_keep_document() {
    let (mut ui, mut v) = designer();
    let id = v.item_widgets()[0].1;
    let r = ui.runtime.bounds(id).unwrap();
    let p = Point::new(r.x + r.width * 0.5, r.y + r.height * 0.5);
    let saved = v.session().save().unwrap();
    let press = InputEvent::PointerDown {
        position: p,
        button: PointerButton::Primary,
        modifiers: Default::default(),
    };
    assert!(v.input(&mut ui, &press).unwrap());
    assert_eq!(ui.runtime.captured(), Some(v.canvas));
    v.input(
        &mut ui,
        &InputEvent::PointerMoved {
            position: Point::new(p.x + 40.0, p.y + 10.0),
        },
    )
    .unwrap();
    assert_eq!(v.session().save().unwrap(), saved);
    v.cancel_interaction(&mut ui).unwrap();
    assert_eq!(ui.runtime.captured(), None);
    assert_eq!(v.session().save().unwrap(), saved);
    ui.perform_action(
        v.properties[4],
        rust_desktop_ui_controls::SemanticAction::Focus,
        None,
    )
    .unwrap();
    ui.ime_preedit("にほん", Some((0, 9))).unwrap();
    assert!(
        v.activate(&mut ui, v.action_widget("apply").unwrap())
            .is_err()
    );
    assert_eq!(v.session().save().unwrap(), saved);
    ui.cancel_preedit();
    for size in [Size::new(700.0, 620.0), Size::new(1500.0, 1100.0)] {
        for _ in 0..3 {
            ui.update(size).unwrap();
            v.refresh(&mut ui).unwrap();
        }
        assert_eq!(v.item_widgets()[0].1, id);
        assert!(
            ui.semantics()
                .iter()
                .any(|s| s.id == id && s.label.contains("элемент 1"))
        );
    }
}
#[test]
fn report_property_roundtrip_preserves_literal_prefixes_and_computed_values() {
    let (mut ui, mut v) = designer();
    v.session_mut()
        .select(Some(ReportSelection {
            band: ReportBandKind::Detail,
            item: 0,
        }))
        .unwrap();
    for value in [
        ReportValue::Literal("=amount".into()),
        ReportValue::Literal("@name".into()),
        ReportValue::Literal("#номер".into()),
        ReportValue::Literal("'цитата".into()),
        ReportValue::PageNumber,
        ReportValue::PageCount,
    ] {
        let mut item = v.session().definition().detail.items[0].clone();
        if let ReportItem::Text { value: target, .. } = &mut item {
            *target = value;
        }
        v.session_mut().replace_selected(item).unwrap();
        v.refresh(&mut ui).unwrap();
        let before = v.session().save().unwrap();
        v.activate(&mut ui, v.action_widget("apply").unwrap())
            .unwrap();
        assert_eq!(v.session().save().unwrap(), before);
    }
}
#[test]
fn report_inspector_preserves_nullable_read_only_parameter() {
    let (mut ui, mut v) = designer();
    let mut definition = v.session().definition().clone();
    let mut parameter = FieldSchema::new("caption", FieldType::Text);
    parameter.nullable = true;
    parameter.read_only = true;
    definition.parameters.push(parameter);
    let revision = v.session().revision();
    v.session_mut()
        .replace_configuration(
            revision,
            definition,
            BTreeMap::from([("caption".into(), CellValue::Null)]),
        )
        .unwrap();
    v.activate(&mut ui, v.action_widget("settings").unwrap())
        .unwrap();
    let field = v
        .property_grid()
        .unwrap()
        .property_editor("parameter0")
        .unwrap();
    assert!(!ui.is_text_editable(field));
    v.activate(&mut ui, v.action_widget("settings_apply").unwrap())
        .unwrap();
    assert_eq!(v.session().parameters()["caption"], CellValue::Null);
}
fn dashboard() -> DashboardSession {
    let q = QueryRequest {
        aggregates: vec![Aggregate {
            function: AggregateFunction::Sum,
            expression: Some(QueryExpression::field("amount")),
        }],
        ..Default::default()
    };
    DashboardSession::new(
        DashboardDefinition {
            title: "Sales".into(),
            columns: 2,
            parameters: vec![],
            items: vec![
                DashboardItem {
                    id: "grid".into(),
                    title: "Rows".into(),
                    source: "s".into(),
                    widget: DashboardWidget::Grid,
                    placement: DashboardPlacement {
                        row: 0,
                        column: 0,
                        row_span: 1,
                        column_span: 1,
                    },
                    query: q.clone(),
                },
                DashboardItem {
                    id: "chart".into(),
                    title: "Chart".into(),
                    source: "s".into(),
                    widget: DashboardWidget::Chart {
                        x: "id".into(),
                        y: "amount".into(),
                    },
                    placement: DashboardPlacement {
                        row: 0,
                        column: 1,
                        row_span: 1,
                        column_span: 1,
                    },
                    query: q,
                },
            ],
        },
        BTreeMap::from([("s".into(), table())]),
    )
    .unwrap()
}
#[test]
fn report_edit_history_preview_and_codec_share_one_definition() {
    let mut s = report();
    let before = s.save().unwrap();
    let rev = s.revision();
    s.select(Some(ReportSelection {
        band: ReportBandKind::Detail,
        item: 0,
    }))
    .unwrap();
    s.move_selected(13.0, 1.0, Some(8.0)).unwrap();
    assert!(matches!(
        s.definition().detail.items[0],
        ReportItem::Text {
            x: 16.0,
            y: 0.0,
            ..
        }
    ));
    assert_ne!(s.revision(), rev);
    assert_eq!(s.preview().row_keys, vec![1, 2, 3, 4]);
    let json = s.save().unwrap();
    s.undo().unwrap();
    assert_eq!(s.save().unwrap(), before);
    s.redo().unwrap();
    assert_eq!(s.save().unwrap(), json);
    assert!(s.restore(rev, &before).is_err());
    s.restore(s.revision(), &before).unwrap();
    assert_eq!(s.save().unwrap(), before);
    let loaded = ReportDefinition::from_json(&json, table().schema()).unwrap();
    assert_eq!(loaded.to_json().unwrap(), json);
}
#[test]
fn report_bad_binding_unknown_item_and_invalid_geometry_are_atomic() {
    let mut s = report();
    s.select(Some(ReportSelection {
        band: ReportBandKind::Detail,
        item: 0,
    }))
    .unwrap();
    let before = s.save().unwrap();
    let rev = s.revision();
    let rows = s.preview().row_keys.clone();
    let mut d = s.definition().clone();
    if let ReportItem::Text { value, .. } = &mut d.detail.items[0] {
        *value = ReportValue::Expression(QueryExpression::field("missing"));
    }
    assert!(s.replace(rev, d).is_err());
    assert!(s.move_selected(f32::NAN, 0.0, None).is_err());
    assert!(s.move_selected(-200.0, 0.0, None).is_err());
    assert!(
        s.restore(
            rev,
            &before.replace("\"kind\": \"Text\"", "\"kind\": \"Unknown\"")
        )
        .is_err()
    );
    assert!(
        s.restore(rev, &before.replace("\"version\": 1", "\"version\": 9"))
            .is_err()
    );
    assert_eq!(s.save().unwrap(), before);
    assert_eq!(s.revision(), rev);
    assert_eq!(s.preview().row_keys, rows);
    assert!(!s.can_undo());
}
#[test]
fn report_roundtrips_images_query_parameters_and_bands() {
    let mut d = report().definition().clone();
    d.parameters = vec![FieldSchema::new("g", FieldType::Text)];
    d.parameter_filters = vec![ReportParameterFilter {
        parameter: "g".into(),
        field: "group".into(),
        operator: ComparisonOperator::Equal,
    }];
    d.query.group_by = vec![QueryExpression::field("group")];
    d.query.order_by = vec![QueryOrder {
        expression: QueryExpression::field("amount"),
        direction: SortDirection::Descending,
    }];
    d.query.aggregates = vec![Aggregate {
        function: AggregateFunction::Sum,
        expression: Some(QueryExpression::field("amount")),
    }];
    d.report_header = ReportBand {
        height: 24.0,
        items: vec![ReportItem::Image {
            bounds: Rect::new(0.0, 0.0, 20.0, 20.0),
            bitmap: Bitmap::new_rgba8(1, 1, vec![8, 9, 10, 255]).unwrap(),
        }],
    };
    let params = BTreeMap::from([("g".into(), CellValue::Text("even".into()))]);
    let s = ReportDesignerSession::new(d, table(), params.clone()).unwrap();
    let loaded = ReportDefinition::from_json(&s.save().unwrap(), table().schema()).unwrap();
    let restored = ReportDesignerSession::new(loaded, table(), params).unwrap();
    assert_eq!(restored.preview().row_keys, vec![4, 2]);
    assert_eq!(restored.preview().totals, vec![CellValue::Integer(60)]);
    assert_eq!(restored.save().unwrap(), s.save().unwrap());
}
#[test]
fn dashboard_cross_filter_is_typed_idempotent_and_does_not_filter_origin() {
    let mut s = dashboard();
    let revision = s.revision();
    let filter = DashboardFilter {
        field: "group".into(),
        values: vec![CellValue::Text("even".into())],
    };
    assert!(
        s.set_filter(revision, "grid", Some(filter.clone()))
            .unwrap()
    );
    assert_eq!(s.results()["grid"].rows, vec![1, 2, 3, 4]);
    assert_eq!(s.results()["chart"].rows, vec![2, 4]);
    assert_eq!(s.results()["chart"].totals, vec![CellValue::Integer(60)]);
    let current = s.revision();
    assert!(!s.set_filter(current, "grid", Some(filter)).unwrap());
    assert_eq!(s.revision(), current);
    assert!(s.set_filter(revision, "grid", None).is_err());
    assert!(
        s.set_filter(
            current,
            "grid",
            Some(DashboardFilter {
                field: "amount".into(),
                values: vec![CellValue::Text("20".into())]
            })
        )
        .is_err()
    );
    assert_eq!(s.revision(), current);
    assert_eq!(s.results()["chart"].rows, vec![2, 4]);
    s.clear_filters().unwrap();
    assert_eq!(s.results()["chart"].rows, vec![1, 2, 3, 4]);
}
#[test]
fn dashboard_layout_history_missing_widget_and_parameters_roundtrip() {
    let mut s = dashboard();
    let mut d = s.definition().clone();
    d.items[1].widget = DashboardWidget::Missing {
        name: "custom-map".into(),
        payload: serde_json::json!({"center":[10,20]}),
    };
    d.parameters.push(DashboardParameter {
        name: "region".into(),
        source: "s".into(),
        field: "group".into(),
        value: CellValue::Text("odd".into()),
    });
    s.replace(s.revision(), d).unwrap();
    assert_eq!(s.results()["grid"].rows, vec![1, 3]);
    assert!(s.results()["chart"].diagnostic.is_some());
    let json = s.save().unwrap();
    s.undo().unwrap();
    assert!(matches!(
        s.definition().items[1].widget,
        DashboardWidget::Chart { .. }
    ));
    s.redo().unwrap();
    assert_eq!(json, s.save().unwrap());
    s.restore(s.revision(), &json).unwrap();
    assert_eq!(json, s.save().unwrap());
    let mut invalid = s.definition().clone();
    invalid.items[1].placement = invalid.items[0].placement;
    let revision = s.revision();
    assert!(s.replace(revision, invalid).is_err());
    assert_eq!(s.revision(), revision);
    assert!(s.set_parameter("region", CellValue::Integer(3)).is_err());
    assert_eq!(s.save().unwrap(), json);
}
#[test]
fn dashboard_null_empty_filter_and_source_refresh_are_transactional() {
    let mut s = dashboard();
    s.set_filter(
        s.revision(),
        "grid",
        Some(DashboardFilter {
            field: "group".into(),
            values: vec![],
        }),
    )
    .unwrap();
    assert!(s.results()["chart"].rows.is_empty());
    let before = s.revision();
    assert!(s.refresh_sources(before, BTreeMap::new()).is_err());
    assert_eq!(s.revision(), before);
    s.refresh_sources(before, BTreeMap::from([("s".into(), table())]))
        .unwrap();
    assert!(s.refresh_sources(before, BTreeMap::new()).is_err());
}
fn bitmap(v: u8) -> Bitmap {
    Bitmap::new_rgba8(2, 2, vec![v; 16]).unwrap()
}
fn wait_until(mut check: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !check() {
        assert!(Instant::now() < deadline, "worker timed out");
        std::thread::sleep(Duration::from_millis(2));
    }
}
#[test]
fn media_sequence_play_seek_pause_capture_stop_and_replay() {
    let frames = vec![bitmap(10), bitmap(20), bitmap(30)];
    let f: MediaFactory = Arc::new(move |_| {
        Ok(Box::new(ImageSequenceProvider::new(
            "sequence",
            frames.clone(),
            Duration::from_millis(100),
        )?))
    });
    let mut s = MediaSession::default();
    s.open(f).unwrap();
    wait_until(|| {
        s.poll(Instant::now()).unwrap();
        s.frame().is_some()
    });
    assert_eq!(s.state(), MediaState::Paused);
    assert_eq!(s.capture().unwrap().pixels()[0], 10);
    s.seek(Duration::from_millis(200), Instant::now()).unwrap();
    wait_until(|| {
        s.poll(Instant::now()).unwrap();
        s.frame().unwrap().position == Duration::from_millis(200)
    });
    assert_eq!(s.capture().unwrap().pixels()[0], 30);
    let start = Instant::now();
    s.play(start).unwrap();
    s.pause(start + Duration::from_millis(25)).unwrap();
    assert_eq!(s.position(), Duration::from_millis(225));
    assert_eq!(s.state(), MediaState::Paused);
    assert!(s.set_volume(0.5).is_err());
    assert!(s.seek(Duration::from_secs(2), start).is_err());
    s.stop();
    assert!(s.frame().is_none());
    assert_eq!(s.state(), MediaState::Stopped);
    wait_until(|| s.play(Instant::now()).is_ok());
    wait_until(|| {
        s.poll(Instant::now()).unwrap();
        s.frame().is_some()
    });
    assert_eq!(s.state(), MediaState::Playing);
    s.close();
    assert!(s.info().is_none());
    assert_eq!(s.state(), MediaState::Empty);
}
struct Probe {
    drop_count: Arc<AtomicUsize>,
    gate: Arc<AtomicBool>,
    calls: Arc<AtomicUsize>,
    fail: bool,
}
impl Drop for Probe {
    fn drop(&mut self) {
        self.drop_count.fetch_add(1, Ordering::SeqCst);
    }
}
impl MediaProvider for Probe {
    fn info(&self) -> MediaInfo {
        MediaInfo {
            title: "probe".into(),
            duration: Some(Duration::from_secs(5)),
            capabilities: MediaCapabilities {
                seek: true,
                capture: true,
                ..Default::default()
            },
        }
    }
    fn frame_at(
        &mut self,
        p: Duration,
        cancel: &AtomicBool,
    ) -> Result<Option<MediaFrame>, MediaError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        while !self.gate.load(Ordering::SeqCst) && !cancel.load(Ordering::Acquire) {
            std::thread::sleep(Duration::from_millis(1));
        }
        if self.fail {
            return Err(MediaError("decoder failure".into()));
        }
        Ok(Some(MediaFrame {
            position: p,
            bitmap: bitmap(p.as_secs() as u8),
        }))
    }
}
fn probe(
    fail: bool,
) -> (
    MediaFactory,
    Arc<AtomicUsize>,
    Arc<AtomicBool>,
    Arc<AtomicUsize>,
) {
    let drops = Arc::new(AtomicUsize::new(0));
    let gate = Arc::new(AtomicBool::new(false));
    let calls = Arc::new(AtomicUsize::new(0));
    let (d, g, c) = (drops.clone(), gate.clone(), calls.clone());
    (
        Arc::new(move |_| {
            Ok(Box::new(Probe {
                drop_count: d.clone(),
                gate: g.clone(),
                calls: c.clone(),
                fail,
            }))
        }),
        drops,
        gate,
        calls,
    )
}
#[test]
fn media_superseded_frame_never_overwrites_seek_and_ui_does_not_wait() {
    let (f, drops, gate, calls) = probe(false);
    let mut s = MediaSession::default();
    s.open(f).unwrap();
    wait_until(|| {
        s.poll(Instant::now()).unwrap();
        calls.load(Ordering::SeqCst) > 0
    });
    let start = Instant::now();
    for n in 1..=4 {
        s.seek(Duration::from_secs(n), Instant::now()).unwrap();
    }
    assert!(start.elapsed() < Duration::from_millis(100));
    gate.store(true, Ordering::SeqCst);
    wait_until(|| {
        s.poll(Instant::now()).unwrap();
        s.frame().is_some()
    });
    assert_eq!(s.frame().unwrap().position, Duration::from_secs(4));
    assert!(calls.load(Ordering::SeqCst) <= 2);
    s.stop();
    wait_until(|| drops.load(Ordering::SeqCst) == 1);
}
#[test]
fn media_error_stop_and_owner_drop_release_provider_even_after_new_request() {
    for mode in 0..3 {
        let (f, drops, gate, calls) = probe(mode == 0);
        let mut s = MediaSession::default();
        s.open(f).unwrap();
        wait_until(|| {
            s.poll(Instant::now()).unwrap();
            calls.load(Ordering::SeqCst) > 0
        });
        if mode == 0 {
            s.seek(Duration::from_secs(3), Instant::now()).unwrap();
            gate.store(true, Ordering::SeqCst);
            wait_until(|| {
                s.poll(Instant::now()).unwrap();
                s.state() == MediaState::Error
            });
            assert_eq!(s.error().unwrap().0, "decoder failure");
            assert!(s.frame().is_none());
        } else if mode == 1 {
            s.stop();
        } else {
            drop(s);
        }
        wait_until(|| drops.load(Ordering::SeqCst) == 1);
    }
}

#[test]
fn media_volume_confirmation_is_independent_of_superseding_frame_requests() {
    struct VolumeProbe(Probe);
    impl MediaProvider for VolumeProbe {
        fn info(&self) -> MediaInfo {
            let mut i = self.0.info();
            i.capabilities.volume = true;
            i
        }
        fn frame_at(
            &mut self,
            p: Duration,
            c: &AtomicBool,
        ) -> Result<Option<MediaFrame>, MediaError> {
            self.0.frame_at(p, c)
        }
        fn set_volume(&mut self, _v: f32) -> Result<(), MediaError> {
            Ok(())
        }
    }
    let drops = Arc::new(AtomicUsize::new(0));
    let gate = Arc::new(AtomicBool::new(false));
    let calls = Arc::new(AtomicUsize::new(0));
    let (d, g, c) = (drops.clone(), gate.clone(), calls.clone());
    let f: MediaFactory = Arc::new(move |_| {
        Ok(Box::new(VolumeProbe(Probe {
            drop_count: d.clone(),
            gate: g.clone(),
            calls: c.clone(),
            fail: false,
        })))
    });
    let mut s = MediaSession::default();
    s.open(f).unwrap();
    wait_until(|| {
        s.poll(Instant::now()).unwrap();
        calls.load(Ordering::SeqCst) > 0
    });
    s.set_volume(0.25).unwrap();
    assert_eq!(s.volume(), 1.0);
    s.seek(Duration::from_secs(2), Instant::now()).unwrap();
    gate.store(true, Ordering::SeqCst);
    wait_until(|| {
        s.poll(Instant::now()).unwrap();
        s.frame()
            .is_some_and(|f| f.position == Duration::from_secs(2))
            && s.volume() == 0.25
    });
    s.close();
    wait_until(|| drops.load(Ordering::SeqCst) == 1);
}

#[test]
fn report_history_budget_and_data_failure_preserve_preview() {
    let mut s = report();
    for n in 0..70 {
        let mut d = s.definition().clone();
        d.title = format!("Revision {n}");
        s.replace(s.revision(), d).unwrap();
    }
    let mut count = 0;
    while s.undo().unwrap() {
        count += 1;
    }
    assert_eq!(count, 64);
    let before = s.save().unwrap();
    let revision = s.revision();
    let invalid = DataTable::new(
        TableSchema::new(vec![FieldSchema::new("other", FieldType::Text)]).unwrap(),
        vec![],
    )
    .unwrap();
    assert!(s.set_data(invalid, BTreeMap::new()).is_err());
    assert_eq!(s.revision(), revision);
    assert_eq!(s.save().unwrap(), before);
    assert_eq!(s.preview().row_keys, vec![1, 2, 3, 4]);
}
#[test]
fn report_canvas_and_dashboard_retain_editors_across_resize_and_filter() {
    let mut ui = Controls::new(Theme::FluentLight).unwrap();
    let root = ui.root();
    ui.runtime
        .apply(Mutation::SetStyle {
            node: root,
            style: LayoutStyle {
                kind: LayoutKind::Grid,
                grid_columns: vec![GridTrack::Fr(1.0)],
                grid_rows: vec![GridTrack::Fr(1.0)],
                ..Default::default()
            },
        })
        .unwrap();
    let mut report = ReportDesigner::mount(
        &mut ui,
        root,
        report(),
        LayoutStyle {
            width: Length::Percent(1.0),
            height: Length::Percent(1.0),
            ..Default::default()
        },
    )
    .unwrap();
    report
        .session_mut()
        .select(Some(ReportSelection {
            band: ReportBandKind::Detail,
            item: 0,
        }))
        .unwrap();
    ui.update(Size::new(1000.0, 700.0)).unwrap();
    report.refresh(&mut ui).unwrap();
    ui.update(Size::new(1000.0, 700.0)).unwrap();
    let editor = report.properties[4];
    ui.set_text(editor, "draft binding").unwrap();
    ui.update(Size::new(850.0, 600.0)).unwrap();
    report.refresh(&mut ui).unwrap();
    assert_eq!(ui.document(editor).unwrap().text(), "draft binding");
    assert!(
        ui.runtime.bounds(report.canvas).unwrap().height > 300.0,
        "canvas={:?}, root={:?}",
        ui.runtime.bounds(report.canvas),
        ui.runtime.bounds(report.root)
    );
    ui.remove(report.root).unwrap();
    let mut dashboard = Dashboard::mount(
        &mut ui,
        root,
        dashboard(),
        LayoutStyle {
            width: Length::Percent(1.0),
            height: Length::Percent(1.0),
            ..Default::default()
        },
    )
    .unwrap();
    ui.update(Size::new(1000.0, 700.0)).unwrap();
    dashboard.refresh(&mut ui).unwrap();
    ui.update(Size::new(1000.0, 700.0)).unwrap();
    let grid = dashboard.widget("grid").unwrap();
    let chart = dashboard.widget("chart").unwrap();
    ui.set_grid_selected_key(grid, Some(2)).unwrap();
    assert!(dashboard.selection_changed(&ui).unwrap());
    dashboard.refresh(&mut ui).unwrap();
    ui.update(Size::new(850.0, 600.0)).unwrap();
    assert!(
        !dashboard.selection_changed(&ui).unwrap(),
        "refresh emitted a filter loop"
    );
    assert_eq!(dashboard.widget("grid"), Some(grid));
    assert_eq!(dashboard.widget("chart"), Some(chart));
    assert_eq!(dashboard.session().results()["chart"].rows, vec![2]);
}

#[test]
fn dashboard_tile_headings_do_not_overlap_content_after_theme_and_size_changes() {
    let mut session = dashboard();
    let mut definition = session.definition().clone();
    for (column, (id, widget)) in [
        ("metric", DashboardWidget::Metric { aggregate: 0 }),
        (
            "missing",
            DashboardWidget::Missing {
                name: "Plugin".into(),
                payload: serde_json::json!({"retained": true}),
            },
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let mut item = definition.items[0].clone();
        item.id = id.into();
        item.title = id.into();
        item.widget = widget;
        item.placement.row = 1;
        item.placement.column = column;
        definition.items.push(item);
    }
    session.replace(session.revision(), definition).unwrap();
    let mut ui = Controls::new(Theme::FluentLight).unwrap();
    let root = ui.root();
    let mut dashboard = Dashboard::mount(
        &mut ui,
        root,
        session,
        LayoutStyle {
            width: Length::Percent(1.0),
            height: Length::Percent(1.0),
            ..Default::default()
        },
    )
    .unwrap();
    for theme in [Theme::FluentLight, Theme::FluentDark] {
        ui.set_theme(theme).unwrap();
        for size in [Size::new(1280.0, 900.0), Size::new(850.0, 700.0)] {
            ui.update(size).unwrap();
            dashboard.refresh(&mut ui).unwrap();
            ui.update(size).unwrap();
            for id in ["grid", "chart", "metric", "missing"] {
                let content = dashboard.widget(id).unwrap();
                let tile = ui.runtime.tree().parent(content).unwrap();
                let heading = ui.runtime.tree().children(tile).unwrap()[0];
                let header = ui.runtime.bounds(heading).unwrap();
                let body = ui.runtime.bounds(content).unwrap();
                let bounds = ui.runtime.bounds(tile).unwrap();
                assert!(header.height >= 36.0);
                assert!(
                    header.y + header.height <= body.y,
                    "{id}: heading {header:?} overlaps content {body:?}"
                );
                assert!(body.y + body.height <= bounds.y + bounds.height - 5.0 + 0.01);
                let edge = Point::new(
                    header.x + header.width * 0.5,
                    header.y + header.height - 0.5,
                );
                if ui.runtime.clip(heading).unwrap().contains(edge.x, edge.y) {
                    assert_eq!(ui.runtime.hit_test(edge), Some(heading));
                }
            }
        }
    }
}

#[test]
fn report_preview_navigates_accepted_pages_without_mutating_the_draft() {
    let (mut ui, mut v) = designer();
    let mut definition = v.session().definition().clone();
    definition.detail.height = 560.;
    let rev = v.session().revision();
    v.session_mut().replace(rev, definition).unwrap();
    v.refresh(&mut ui).unwrap();
    let item = v.item_widgets()[0].1;
    v.activate(&mut ui, item).unwrap();
    ui.set_text(v.properties[4], "черновик").unwrap();
    let toggle = v.action_widget("preview").unwrap();
    let delete = v.action_widget("delete").unwrap();
    v.activate(&mut ui, toggle).unwrap();
    let size = Size::new(1080., 800.);
    for _ in 0..2 {
        ui.update(size).unwrap();
        v.refresh(&mut ui).unwrap();
    }
    let viewer = v.preview_viewer().unwrap();
    let root = viewer.parts.root;
    assert!(viewer.document().pages().len() > 1);
    let number = viewer.parts.page_number;
    ui.perform_action(
        number,
        rust_desktop_ui_controls::SemanticAction::Focus,
        None,
    )
    .unwrap();
    ui.set_text(number, "2").unwrap();
    assert!(v.input(&mut ui, &key_down(Key::Enter)).unwrap());
    assert_eq!(v.preview_viewer().unwrap().page(), 1);
    assert!(ui.runtime.tree().node(delete).unwrap().props.collapsed);
    assert!(!v.activate(&mut ui, delete).unwrap());
    assert_eq!(v.session().definition().detail.items.len(), 1);
    v.activate(&mut ui, toggle).unwrap();
    ui.update(size).unwrap();
    v.refresh(&mut ui).unwrap();
    assert!(ui.runtime.tree().node(root).is_none());
    assert_eq!(v.item_widgets()[0].1, item);
    assert_eq!(ui.document(v.properties[4]).unwrap().text(), "черновик");
    assert!(!ui.runtime.tree().node(delete).unwrap().props.collapsed);
    v.set_preview(true);
    v.prepare_layout(&mut ui).unwrap();
    let old = v.preview_viewer().unwrap().parts.root;
    v.session_mut().undo().unwrap();
    v.prepare_layout(&mut ui).unwrap();
    assert!(ui.runtime.tree().node(old).is_none());
    assert_eq!(v.preview_viewer().unwrap().document().pages().len(), 1);
}

fn key_down(key: Key) -> InputEvent {
    InputEvent::KeyDown {
        key,
        modifiers: Default::default(),
        repeat: false,
    }
}

#[test]
fn dashboard_title_draft_and_history_keep_grid_identity_and_manual_width() {
    let mut ui = Controls::new(Theme::FluentLight).unwrap();
    let root = ui.root();
    let mut v = Dashboard::mount(
        &mut ui,
        root,
        dashboard(),
        LayoutStyle {
            width: Length::Percent(1.),
            height: Length::Percent(1.),
            ..Default::default()
        },
    )
    .unwrap();
    v.set_designer(true);
    let size = Size::new(1000., 700.);
    for _ in 0..3 {
        ui.update(size).unwrap();
        v.refresh(&mut ui).unwrap();
    }
    let grid = v.widget("grid").unwrap();
    let chart = v.widget("chart").unwrap();
    let mut layout = ui.grid_arrangement(grid).unwrap();
    layout[0].width = 113.;
    ui.arrange_grid_columns(grid, layout.clone()).unwrap();
    let heading = |id| {
        ui.runtime
            .tree()
            .children(ui.runtime.tree().parent(id).unwrap())
            .unwrap()[0]
    };
    let rows = heading(grid);
    let other = heading(chart);
    assert!(v.activate(&mut ui, rows).unwrap());
    ui.update(size).unwrap();
    assert!(ui.runtime.bounds(v.title_editor).unwrap().y < ui.runtime.bounds(rows).unwrap().y);
    let focus = |ui: &mut Controls| {
        ui.perform_action(
            v.title_editor,
            rust_desktop_ui_controls::SemanticAction::Focus,
            None,
        )
        .unwrap()
    };
    focus(&mut ui);
    ui.set_text(v.title_editor, "Черновик").unwrap();
    ui.set_grid_selected_key(grid, Some(2)).unwrap();
    assert!(v.selection_changed(&ui).unwrap());
    v.refresh(&mut ui).unwrap();
    assert!(v.activate(&mut ui, other).is_err());
    assert!(
        v.activate(&mut ui, v.action_widget("mode").unwrap())
            .is_err()
    );
    assert_eq!(ui.document(v.title_editor).unwrap().text(), "Черновик");
    assert!(v.input(&mut ui, &key_down(Key::Escape)).unwrap());
    assert_eq!(ui.document(v.title_editor).unwrap().text(), "Rows");
    ui.set_text(v.title_editor, "Продажи").unwrap();
    ui.ime_preedit("に", Some((0, 3))).unwrap();
    assert!(!v.input(&mut ui, &key_down(Key::Enter)).unwrap());
    assert!(
        v.activate(&mut ui, v.action_widget("title").unwrap())
            .is_err()
    );
    ui.cancel_preedit();
    assert!(v.input(&mut ui, &key_down(Key::Enter)).unwrap());
    for (action, expected) in [("", "Продажи"), ("undo", "Rows"), ("redo", "Продажи")]
    {
        if !action.is_empty() {
            v.activate(&mut ui, v.action_widget(action).unwrap())
                .unwrap();
        }
        ui.update(size).unwrap();
        v.refresh(&mut ui).unwrap();
        assert_eq!(ui.document(v.title_editor).unwrap().text(), expected);
        assert!(
            ui.semantics()
                .iter()
                .any(|n| n.id == rows && n.label == expected)
        );
        assert_eq!(v.widget("grid"), Some(grid));
        assert_eq!(v.widget("chart"), Some(chart));
        assert_eq!(ui.grid_arrangement(grid).as_ref(), Some(&layout));
    }
}

#[test]
fn report_section_button_and_resize_grip_share_canvas_geometry() {
    let (mut ui, mut v) = designer();
    let size = Size::new(1100., 900.);
    let first = ui
        .semantics()
        .iter()
        .find(|node| node.label.starts_with("Заголовок отчёта"))
        .unwrap()
        .id;
    let original = v.session().save().unwrap();
    assert!(v.activate(&mut ui, first).unwrap());
    v.activate(&mut ui, v.action_widget("text").unwrap())
        .unwrap();
    assert_eq!(
        v.session().selection().unwrap().band,
        ReportBandKind::ReportHeader
    );
    for _ in 0..2 {
        ui.update(size).unwrap();
        v.refresh(&mut ui).unwrap();
    }
    // Mounted nodes keep their identity when an item is inserted above them.
    let bounds = |band| {
        let id = v
            .item_widgets()
            .iter()
            .find(|(s, _)| s.band == band)
            .unwrap()
            .1;
        ui.runtime.bounds(id).unwrap()
    };
    let r = bounds(ReportBandKind::ReportHeader);
    assert!(r.height > 0. && r.y + r.height <= bounds(ReportBandKind::Detail).y);
    let point = Point::new(r.x + r.width - 3., r.y + r.height - 3.);
    let drag = |ui: &mut Controls, v: &mut ReportDesigner, dx: f32| {
        assert!(
            v.input(
                ui,
                &InputEvent::PointerDown {
                    position: point,
                    button: PointerButton::Primary,
                    modifiers: Default::default()
                }
            )
            .unwrap()
        );
        assert!(
            v.input(
                ui,
                &InputEvent::PointerUp {
                    position: Point::new(point.x + dx, point.y),
                    button: PointerButton::Primary,
                    modifiers: Default::default()
                }
            )
            .unwrap()
        );
        assert!(ui.runtime.captured().is_none());
    };
    let rev = v.session().revision();
    drag(&mut ui, &mut v, 0.);
    assert_eq!(v.session().revision(), rev);
    drag(&mut ui, &mut v, 24.);
    let ReportItem::Text { x, width, .. } = v.session().definition().report_header.items[0] else {
        panic!()
    };
    assert_eq!(x, 8.);
    assert!(width > 180.);
    v.activate(&mut ui, v.action_widget("undo").unwrap())
        .unwrap();
    v.activate(&mut ui, v.action_widget("undo").unwrap())
        .unwrap();
    assert_eq!(v.session().save().unwrap(), original);
}

fn player() -> (Controls, MediaView) {
    let mut ui = Controls::new(Theme::FluentLight).unwrap();
    let root = ui.root();
    let mut view = MediaView::mount(
        &mut ui,
        root,
        LayoutStyle {
            width: Length::Percent(1.),
            height: Length::Percent(1.),
            ..Default::default()
        },
    )
    .unwrap();
    view.session_mut()
        .open(Arc::new(|_| {
            Ok(Box::new(ImageSequenceProvider::new(
                "Film",
                (1..=6).map(bitmap).collect(),
                Duration::from_secs(1),
            )?))
        }))
        .unwrap();
    settle_player(&mut ui, &mut view);
    for _ in 0..3 {
        ui.update(Size::new(900., 600.)).unwrap();
        view.refresh(&mut ui, Instant::now()).unwrap();
    }
    (ui, view)
}

fn settle_player(ui: &mut Controls, view: &mut MediaView) {
    wait_until(|| {
        view.refresh(ui, Instant::now()).unwrap();
        !view.session().needs_poll()
    });
    assert_eq!(view.session().state(), MediaState::Paused);
    assert!(view.session().frame().is_some());
}

#[test]
fn media_draft_accepts_clock_and_decimal_comma_and_survives_relayout_and_ime() {
    use rust_desktop_ui_controls::SemanticAction;
    let (mut ui, mut view) = player();
    let id = view.seek_editor;
    ui.perform_action(id, SemanticAction::Focus, None).unwrap();
    ui.set_text(id, "00:00:03,75").unwrap();
    for width in [640., 885., 1280.] {
        ui.update(Size::new(width, 480.)).unwrap();
        view.refresh(&mut ui, Instant::now()).unwrap();
        ui.update(Size::new(width, 480.)).unwrap();
        assert_eq!(ui.runtime.focused(), Some(id));
        assert_eq!(ui.document(id).unwrap().text(), "00:00:03,75");
        let status = ui.runtime.bounds(view.status).unwrap();
        let editor = ui.runtime.bounds(id).unwrap();
        assert!(status.height >= 18. && status.width > 130.);
        assert!(status.intersection(editor).is_none());
    }
    assert!(view.input(&ui, &key_down(Key::Enter)).unwrap());
    settle_player(&mut ui, &mut view);
    assert_eq!(view.session().position(), Duration::from_millis(3750));
    assert_eq!(ui.slider_value(view.timeline), Some(3.75));
    for bad in ["-1", "NaN", "inf", "0:60", "0:00:01:00", "6"] {
        ui.set_text(id, bad).unwrap();
        assert!(view.input(&ui, &key_down(Key::Enter)).is_err());
        assert_eq!(view.session().position(), Duration::from_millis(3750));
        view.refresh(&mut ui, Instant::now()).unwrap();
        assert_eq!(ui.document(id).unwrap().text(), bad);
    }
    view.input(&ui, &key_down(Key::Escape)).unwrap();
    view.refresh(&mut ui, Instant::now()).unwrap();
    assert_eq!(ui.document(id).unwrap().text(), "3,75");
    ui.ime_preedit("に", Some((0, 3))).unwrap();
    assert!(!view.input(&ui, &key_down(Key::Enter)).unwrap());
    assert!(
        view.activate(&ui, view.action_widget("seek").unwrap())
            .is_err()
    );
    view.refresh(&mut ui, Instant::now()).unwrap();
    assert!(ui.document(id).unwrap().composition().is_some());
}

#[test]
fn media_short_clip_timeline_clamps_seeks_and_capture_uses_displayed_frame() {
    use rust_desktop_ui_controls::SemanticAction;
    let (mut ui, mut view) = player();
    assert!(!ui.is_enabled(view.volume_slider));
    let play = view.action_widget("play").unwrap();
    ui.perform_action(view.canvas, SemanticAction::Focus, None)
        .unwrap();
    for (key, ms) in [
        (Key::ArrowRight, 5000),
        (Key::ArrowRight, 5999),
        (Key::ArrowLeft, 999),
        (Key::Home, 0),
        (Key::End, 5999),
    ] {
        assert!(view.input(&ui, &key_down(key)).unwrap());
        assert_eq!(view.session().position(), Duration::from_millis(ms));
    }
    settle_player(&mut ui, &mut view);
    let snap = view.action_widget("capture").unwrap();
    view.activate(&ui, snap).unwrap();
    assert_eq!(view.take_capture().unwrap().pixels()[0], 6);
    assert!(view.take_capture().is_none());
    view.activate(&ui, view.action_widget("back").unwrap())
        .unwrap();
    settle_player(&mut ui, &mut view);
    assert_eq!(view.session().frame().unwrap().bitmap.pixels()[0], 1);
    ui.set_slider_value(view.timeline, 6.).unwrap();
    settle_player(&mut ui, &mut view);
    assert_eq!(view.session().position(), Duration::from_millis(5999));
    assert!(view.input(&ui, &key_down(Key::Home)).unwrap());
    assert!(view.input(&ui, &key_down(Key::Space)).unwrap());
    assert!(view.session().needs_poll());
    view.refresh(&mut ui, Instant::now()).unwrap();
    assert_eq!(view.action_widget("play"), Some(play));
    view.activate(&ui, play).unwrap();
    settle_player(&mut ui, &mut view);
    view.activate(&ui, view.action_widget("stop").unwrap())
        .unwrap();
    view.refresh(&mut ui, Instant::now()).unwrap();
    assert!(!view.session().needs_poll());
    assert!(!ui.is_enabled(snap));
    assert!(!ui.is_enabled(view.timeline));
    assert!(ui.is_enabled(play));
}

#[test]
fn media_slider_pointer_ownership_survives_frame_updates() {
    let (mut ui, mut view) = player();
    let slider = view.timeline;
    let b = ui.runtime.bounds(slider).unwrap();
    let point = |fraction: f32| Point::new(b.x + b.width * fraction, b.y + b.height * 0.5);
    ui.dispatch(InputEvent::PointerDown {
        position: point(0.25),
        button: PointerButton::Primary,
        modifiers: Default::default(),
    })
    .unwrap();
    for fraction in [0.35, 0.7, 1.] {
        ui.dispatch(InputEvent::PointerMoved {
            position: point(fraction),
        })
        .unwrap();
        settle_player(&mut ui, &mut view);
        assert_eq!(ui.runtime.captured(), Some(slider));
        assert!((view.session().position().as_secs_f64() - 6. * fraction as f64).abs() < 0.2);
    }
    ui.dispatch(InputEvent::PointerUp {
        position: point(1.),
        button: PointerButton::Primary,
        modifiers: Default::default(),
    })
    .unwrap();
    settle_player(&mut ui, &mut view);
    assert_eq!(ui.runtime.captured(), None);
    assert_eq!(view.session().position(), Duration::from_millis(5999));
}

#[test]
fn media_live_volume_waits_for_last_ack_mutes_and_forgets_the_old_source() {
    struct Live;
    impl MediaProvider for Live {
        fn info(&self) -> MediaInfo {
            MediaInfo {
                title: "Broadcast".into(),
                duration: None,
                capabilities: MediaCapabilities {
                    live: true,
                    volume: true,
                    ..Default::default()
                },
            }
        }
        fn frame_at(
            &mut self,
            position: Duration,
            _: &AtomicBool,
        ) -> Result<Option<MediaFrame>, MediaError> {
            Ok(Some(MediaFrame {
                position,
                bitmap: bitmap(8),
            }))
        }
        fn set_volume(&mut self, _: f32) -> Result<(), MediaError> {
            Ok(())
        }
    }
    let (mut ui, mut view) = player();
    ui.set_text(view.seek_editor, "2,35").unwrap();
    view.session_mut()
        .open(Arc::new(|_| Ok(Box::new(Live))))
        .unwrap();
    settle_player(&mut ui, &mut view);
    assert!(!ui.is_enabled(view.timeline));
    assert!(!ui.is_enabled(view.seek_editor));
    assert!(
        ui.runtime
            .tree()
            .node(view.seek_editor)
            .unwrap()
            .props
            .collapsed
    );
    assert_eq!(ui.document(view.seek_editor).unwrap().text(), "0");
    assert!(ui.is_enabled(view.volume_slider));
    let mute = view.action_widget("mute").unwrap();
    ui.set_slider_value(view.volume_slider, 60.).unwrap();
    view.refresh(&mut ui, Instant::now()).unwrap();
    assert!(view.session().needs_poll());
    assert_eq!(view.session().volume(), 1.);
    view.activate(&ui, mute).unwrap();
    settle_player(&mut ui, &mut view);
    assert_eq!(view.session().volume(), 0.);
    view.activate(&ui, mute).unwrap();
    settle_player(&mut ui, &mut view);
    assert_eq!(view.session().volume(), 0.6);
    ui.set_text(view.volume_editor, "0,25").unwrap();
    view.activate(&ui, view.action_widget("volume").unwrap())
        .unwrap();
    settle_player(&mut ui, &mut view);
    assert_eq!(view.session().volume(), 0.25);
    assert_eq!(ui.slider_value(view.volume_slider), Some(25.));
    view.session_mut().close();
    view.refresh(&mut ui, Instant::now()).unwrap();
    assert!(!view.session().needs_poll());
    assert!(!ui.is_enabled(mute));
    assert!(!ui.is_enabled(view.volume_editor));
}
