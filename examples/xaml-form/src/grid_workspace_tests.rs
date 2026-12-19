use super::*;
use rust_desktop_ui_controls::Theme;
use rust_desktop_ui_core::Size;
use rust_desktop_ui_data::CellValue;

/// Render the compiled forms to textures without a window or system input.
#[test]
#[ignore = "requires a hardware GPU adapter"]
fn render_table_visual_states() {
    use rust_desktop_ui_images::encode_bitmap_png;
    use rust_desktop_ui_platform_winit::DesktopApp;
    use rust_desktop_ui_render_wgpu::OffscreenRenderer;
    use rust_desktop_ui_xaml::Theme as WindowTheme;
    let mut gpu = pollster::block_on(OffscreenRenderer::new()).unwrap();
    eprintln!("GPU {:?}", gpu.adapter_info());
    for (mode, variant) in [(WindowTheme::Light, "light"), (WindowTheme::Dark, "dark")] {
        let mut definition = crate::generated_grid_workspace::window_definition();
        definition.theme = mode;
        let mut grid =
            crate::form::Form::new_with_model(definition, false, Some(demo::model().unwrap()))
                .unwrap();
        let mut properties = crate::generated_property_editors::window_definition();
        properties.theme = mode;
        let mut inspector = crate::form::Form::new(properties, false).unwrap();
        for (form, name, size, sample_x) in [
            (&mut grid, "grid", Size::new(1360., 900.), 572.),
            (&mut inspector, "inspector", Size::new(660., 525.), 230.),
        ] {
            for scale in [1., 1.25, 1.5, 1.75, 2.] {
                form.update(size, scale).unwrap();
                form.update(size, scale).unwrap();
                let bitmap = gpu
                    .render(
                        form.ui.scene(),
                        [
                            (size.width * scale).round() as u32,
                            (size.height * scale).round() as u32,
                        ],
                        scale,
                    )
                    .unwrap();
                let table = form.ui.theme().table();
                let color = if name == "inspector" {
                    table.inspector_line
                } else {
                    table.line
                };
                let rgb = [color.r, color.g, color.b].map(|v| (v * 255.).round() as u8);
                let x = (sample_x * scale).round() as u32;
                let mut rules = Vec::new();
                let mut previous = false;
                for y in 0..bitmap.height() {
                    let offset = ((y * bitmap.width() + x) * 4) as usize;
                    let matches = bitmap.pixels()[offset..offset + 3]
                        .iter()
                        .zip(rgb)
                        .all(|(value, expected)| value.abs_diff(expected) <= 1);
                    assert!(
                        !matches || !previous,
                        "double rule in {name} {variant} at {scale}x, y={y}"
                    );
                    if matches {
                        rules.push(y);
                    }
                    previous = matches;
                }
                if name == "grid" {
                    let frame = form
                        .ui
                        .grid_frame(form.view.find_name("WorkspaceGrid").unwrap())
                        .unwrap();
                    // Group, 18 full records with typed fields, then a clipped record.
                    let rows = &frame.semantics.rows;
                    assert_eq!(rows.len(), 20);
                    assert_eq!(rows[0].bounds.height, 24.);
                    for row in &rows[1..19] {
                        assert_eq!(row.bounds.height, 32.);
                        if !row.selected {
                            // A pixel centred on a shared edge belongs to the next row.
                            let edge = (row.bounds.y + row.bounds.height) * scale;
                            let bottom = (edge - 0.5).ceil() as u32;
                            assert!(rules.contains(&(bottom - 1)), "missing rule at {bottom}");
                        }
                    }
                    assert!(rows[19].bounds.height < 32.);
                }
                eprintln!("{name} {variant} {scale}x: {} single pixels", rules.len());
                assert_eq!(
                    rules.len(),
                    if name == "inspector" { 13 } else { 24 },
                    "missing rules in {name} {variant} at {scale}x"
                );
                // Sample across a blank strip of a row, below the text baseline.
                let y = ((if name == "grid" { 267. } else { 106. }) * scale).round() as u32;
                let mut vertical = 0;
                let mut previous = false;
                for x in 0..bitmap.width() {
                    let offset = ((y * bitmap.width() + x) * 4) as usize;
                    let matches = bitmap.pixels()[offset..offset + 3]
                        .iter()
                        .zip(rgb)
                        .all(|(value, expected)| value.abs_diff(expected) <= 1);
                    assert!(
                        !matches || !previous,
                        "double vertical rule in {name} {variant} at {scale}x, x={x}"
                    );
                    vertical += usize::from(matches);
                    previous = matches;
                }
                assert!(
                    vertical >= if name == "grid" { 9 } else { 1 },
                    "only {vertical} vertical rules in {name} {variant} at {scale}x"
                );
                if let Some(dir) = std::env::var_os("UI_VISUAL_FRAME_DIR") {
                    std::fs::create_dir_all(&dir).unwrap();
                    let file = format!("{name}-{variant}-{}.png", (scale * 100.) as u32);
                    std::fs::write(
                        std::path::Path::new(&dir).join(file),
                        encode_bitmap_png(&bitmap).unwrap(),
                    )
                    .unwrap();
                }
                crate::visual_tests::render_hover(
                    &mut gpu,
                    form,
                    name,
                    variant,
                    size,
                    scale,
                    bitmap.pixels(),
                );
            }
        }
        let size = Size::new(1360., 900.);
        let scale = 1.25;
        grid.update(size, scale).unwrap();
        let id = grid.view.find_name("WorkspaceGrid").unwrap();
        let filter = grid.ui.grid_frame(id).unwrap().header_filters[1].1;
        grid.ui
            .dispatch(rust_desktop_ui_core::InputEvent::PointerMoved {
                position: rust_desktop_ui_core::Point::new(
                    filter.x + filter.width / 2.,
                    filter.y + filter.height / 2.,
                ),
            })
            .unwrap();
        grid.update(size, scale).unwrap();
        assert!(
            grid.ui
                .grid_frame(id)
                .unwrap()
                .scene
                .stroke_paths
                .iter()
                .any(|p| p.clip == filter)
        );
        let bitmap = gpu.render(grid.ui.scene(), [1700, 1125], scale).unwrap();
        if let Some(dir) = std::env::var_os("UI_VISUAL_FRAME_DIR") {
            std::fs::write(
                std::path::Path::new(&dir).join(format!("hover-{variant}.png")),
                encode_bitmap_png(&bitmap).unwrap(),
            )
            .unwrap();
        }
        grid.ui
            .dispatch(rust_desktop_ui_core::InputEvent::PointerLeft)
            .unwrap();
        grid.update(size, scale).unwrap();
        let title = "Рабочая станция";
        let title_run = |form: &crate::form::Form| {
            form.ui
                .scene()
                .texts
                .iter()
                .rev()
                .find(|r| r.text == title)
                .unwrap()
                .clone()
        };
        let before = title_run(&grid);
        grid.ui.begin_grid_edit(id, i64::MIN, "Title").unwrap();
        grid.update(size, scale).unwrap();
        let editor = grid.ui.grid_editor(id).unwrap();
        grid.ui
            .set_editor_selection(editor, 0, "Рабочая".len())
            .unwrap();
        grid.update(size, scale).unwrap();
        let after = title_run(&grid);
        assert_eq!(before.font_size, after.font_size);
        assert!(
            (before.bounds.x - after.bounds.x).abs() < 0.5
                && (before.bounds.y - after.bounds.y).abs() < 0.5,
            "title moved: {:?} -> {:?}",
            before.bounds,
            after.bounds
        );
        assert_eq!(grid.ui.document(editor).unwrap().selected_text(), "Рабочая");
        assert!(
            grid.ui
                .scene()
                .rectangles
                .iter()
                .any(|r| r.color == grid.ui.theme().tokens().selected
                    && r.bounds.intersection(after.clip).is_some()
                    && r.bounds.width < after.clip.width)
        );
        let bitmap = gpu.render(grid.ui.scene(), [1700, 1125], scale).unwrap();
        if let Some(dir) = std::env::var_os("UI_VISUAL_FRAME_DIR") {
            std::fs::write(
                std::path::Path::new(&dir).join(format!("edit-{variant}.png")),
                encode_bitmap_png(&bitmap).unwrap(),
            )
            .unwrap();
        }
        grid.ui.cancel_grid_edit(id).unwrap();
        grid.update(size, scale).unwrap();
        assert_eq!(title_run(&grid).bounds, before.bounds);
        grid.ui.begin_grid_edit(id, i64::MIN, "Quantity").unwrap();
        let quantity = grid.ui.grid_editor(id).unwrap();
        grid.ui.set_text(quantity, "abc").unwrap();
        assert!(!grid.ui.commit_grid_edit(id).unwrap());
        grid.update(size, scale).unwrap();
        assert_eq!(grid.ui.document(quantity).unwrap().text(), "abc");
        assert!(grid.ui.grid_error(id).is_some());
        let bitmap = gpu.render(grid.ui.scene(), [1700, 1125], scale).unwrap();
        if let Some(dir) = std::env::var_os("UI_VISUAL_FRAME_DIR") {
            std::fs::write(
                std::path::Path::new(&dir).join(format!("invalid-{variant}.png")),
                encode_bitmap_png(&bitmap).unwrap(),
            )
            .unwrap();
        }
        grid.ui.cancel_grid_edit(id).unwrap();
    }
}

#[test]
fn workspace_table_exposes_the_data_and_switches_views_from_its_menu() {
    use rust_desktop_ui_controls::{GridViewMode, Role};
    use rust_desktop_ui_core::{InputEvent, Point, PointerButton, Rect, TextAlign};
    use rust_desktop_ui_platform_winit::{DesktopApp, PlatformEvent};
    use rust_desktop_ui_treegrid::{ColumnId, RowKey};

    let mut form = crate::form::Form::new_with_model(
        crate::generated_grid_workspace::window_definition(),
        false,
        Some(demo::model().unwrap()),
    )
    .unwrap();
    let grid = form.view.find_name("WorkspaceGrid").unwrap();
    let size = Size::new(1360., 900.);
    form.update(size, 1.25).unwrap();
    let bounds = form.ui.runtime.bounds(grid).unwrap();
    assert!(bounds.height > size.height * 0.7);
    let first = RowKey(i64::MIN as u64);
    let frame = form.ui.grid_frame(grid).unwrap();
    assert!(
        frame
            .semantics
            .rows
            .iter()
            .filter(|r| r.bounds.height >= 31.)
            .count()
            >= 16
    );
    let quantity = frame.cell_bounds(first, ColumnId(3)).unwrap();
    let price = frame.cell_bounds(first, ColumnId(4)).unwrap();
    assert_eq!(quantity.y, price.y);
    assert!(quantity.x < price.x);
    assert!(
        frame
            .scene
            .texts
            .iter()
            .any(|run| run.align == TextAlign::End && run.text.starts_with("Записей: 3 334"))
    );
    let numeric = frame.cell_bounds(first, ColumnId(4)).unwrap();
    assert!(
        frame
            .scene
            .texts
            .iter()
            .any(|t| t.clip == numeric && t.text == "1\u{a0}250,25 ₽" && t.align == TextAlign::End)
    );
    let flag = frame.cell_bounds(first, ColumnId(7)).unwrap();
    assert!(
        frame
            .scene
            .rounded_rectangles
            .iter()
            .any(|r| r.clip.intersection(flag) == Some(r.clip)
                && r.bounds.width == 8.
                && r.bounds.height == 2.),
        "NULL has a visible dash without a text run"
    );
    // With less width the toolbar still leaves room to open each command menu.
    let size = Size::new(760., 720.);
    form.update(size, 1.).unwrap();
    let frame = form.ui.grid_frame(grid).unwrap();
    let pinned = frame.cell_bounds(first, ColumnId(7)).unwrap();
    let seam = Point::new(pinned.x - 0.5, pinned.y + 6.);
    let line = frame
        .scene
        .rectangles
        .iter()
        .rev()
        .find(|r| r.bounds.contains(seam.x, seam.y))
        .unwrap();
    assert_eq!(line.color, form.ui.theme().table().selected_line);
    let click = |form: &mut crate::form::Form, r: Rect| {
        let position = Point::new(r.x + r.width / 2., r.y + r.height / 2.);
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
            form.event(PlatformEvent::Input(event)).unwrap();
            form.update(size, 1.).unwrap();
        }
    };
    for (label, mode) in [
        ("Подробная таблица", GridViewMode::Table),
        ("Карточки", GridViewMode::Cards),
        ("Таблица", GridViewMode::Table),
    ] {
        let menu = form.view.find_name("WorkspaceViewMenu").unwrap();
        let r = form.ui.runtime.bounds(menu).unwrap();
        click(&mut form, r);
        let item = form
            .ui
            .semantics()
            .into_iter()
            .find(|n| n.role == Role::MenuItem && n.label == label)
            .unwrap();
        click(&mut form, item.bounds);
        assert_eq!(form.ui.grid_presentation(grid).unwrap().view, mode);
        assert_eq!(form.ui.grid_selected_key(grid), Some(i64::MIN));
        if mode == GridViewMode::Table {
            form.update(Size::new(1360., 900.), 1.).unwrap();
            let frame = form.ui.grid_frame(grid).unwrap();
            let quantity = frame.cell_bounds(first, ColumnId(3)).unwrap();
            let price = frame.cell_bounds(first, ColumnId(4)).unwrap();
            let stacked = label == "Подробная таблица";
            assert_eq!(price.y > quantity.y, stacked);
            assert_eq!(price.x == quantity.x, stacked);
            assert_eq!(
                form.ui.grid_presentation(grid).unwrap().band_rows.len(),
                usize::from(stacked)
            );
            form.update(size, 1.).unwrap();
        }
    }
}

#[test]
fn compiled_workspace_clicks_mount_editors_in_their_cells_and_write_through() {
    use rust_desktop_ui_controls::GridRowKind;
    use rust_desktop_ui_core::{InputEvent, Key, Point, PointerButton};
    use rust_desktop_ui_treegrid::ColumnId;

    let mut ui = Controls::new(Theme::FluentLight).unwrap();
    ui.commands_mut().register("Light", "Light");
    ui.commands_mut().register("Dark", "Dark");
    let sources = demo::register(&mut ui).unwrap();
    let root = ui.root();
    let view = MountedView::mount_with_context(
        &mut ui,
        root,
        &crate::generated_grid_workspace::window_definition().content,
        demo::model().unwrap(),
    )
    .unwrap();
    let _state = demo::State::install(&mut ui, &view, sources.clone())
        .unwrap()
        .unwrap();
    let grid = view.find_name("WorkspaceGrid").unwrap();
    let size = Size::new(1640., 920.);
    ui.update(size).unwrap();
    let frame = ui.grid_frame(grid).unwrap();
    let row = frame
        .semantics
        .rows
        .iter()
        .find(|r| {
            matches!(ui.grid_row_kind(grid, r.key), Some(GridRowKind::Record(_)))
                && frame
                    .cell_bounds(r.key, ColumnId(3))
                    .is_some_and(|b| b.height >= 22.)
        })
        .unwrap()
        .key;
    let GridRowKind::Record(record) = ui.grid_row_kind(grid, row).unwrap() else {
        unreachable!()
    };
    let click = |ui: &mut Controls, position| {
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
            ui.update(size).unwrap();
        }
    };
    let click_column = |ui: &mut Controls, column| {
        let b = ui
            .grid_frame(grid)
            .unwrap()
            .cell_bounds(row, ColumnId(column))
            .unwrap();
        let position = Point::new(b.x + b.width / 2., b.y + b.height / 2.);
        click(ui, position);
    };
    let key = |ui: &mut Controls, key| {
        ui.dispatch(InputEvent::KeyDown {
            key,
            modifiers: Default::default(),
            repeat: false,
        })
        .unwrap();
        ui.update(size).unwrap();
    };
    for column in [0, 5] {
        click_column(&mut ui, column);
        assert!(ui.grid_editor(grid).is_none());
    }
    for column in [1, 2, 3, 4, 6, 7] {
        click_column(&mut ui, column);
        let editor = ui.grid_editor(grid).expect("one click opens a cell editor");
        let mut host = editor;
        while let Some(parent) = ui.runtime.tree().parent(host) {
            if parent == grid {
                break;
            }
            host = parent;
        }
        let b = ui.runtime.bounds(host).unwrap();
        let cell = ui
            .grid_frame(grid)
            .unwrap()
            .cell_bounds(row, ColumnId(column))
            .unwrap();
        assert!(
            (b.x - cell.x).abs() < 1.
                && (b.y - cell.y).abs() < 1.
                && (b.width - cell.width).abs() < 1.
                && (b.height - cell.height).abs() < 1.,
            "column {column}: host {b:?}, cell {cell:?}"
        );
        if column == 7 {
            assert!(ui.check_state(editor).is_some());
        } else {
            assert!(ui.document(editor).is_some());
        }
        key(&mut ui, Key::Escape);
        assert!(ui.grid_editor(grid).is_none());
    }
    click_column(&mut ui, 4);
    key(&mut ui, Key::Tab);
    assert_eq!(
        ui.grid_focused_column(grid),
        Some(ColumnId(6)),
        "skip the calculated total"
    );
    assert!(ui.grid_editor(grid).is_some());
    key(&mut ui, Key::Escape);

    click_column(&mut ui, 3);
    let editor = ui.grid_editor(grid).unwrap();
    ui.set_text(editor, "704").unwrap();
    click_column(&mut ui, 2);
    assert_eq!(
        sources.master.borrow().value(record, "Quantity"),
        Some(&CellValue::Integer(704))
    );
    assert_eq!(ui.grid_focused_column(grid), Some(ColumnId(2)));
    let editor = ui.grid_editor(grid).unwrap();
    ui.set_text(editor, "Проверка строки").unwrap();
    key(&mut ui, Key::Enter);
    assert_eq!(
        sources.master.borrow().value(record, "Title"),
        Some(&CellValue::Text("Проверка строки".into()))
    );
    for (column, label, field, expected) in [
        (
            6,
            "23",
            "Due",
            CellValue::Date(rust_desktop_ui_data::DateValue::new(2026, 10, 23).unwrap()),
        ),
        (1, "Поставка", "Category", CellValue::Text("SUP".into())),
    ] {
        click_column(&mut ui, column);
        let b = ui
            .grid_frame(grid)
            .unwrap()
            .cell_bounds(row, ColumnId(column))
            .unwrap();
        click(
            &mut ui,
            Point::new(b.x + b.width - 14., b.y + b.height / 2.),
        );
        let bounds = ui
            .scene()
            .texts
            .iter()
            .rev()
            .find(|t| t.text == label)
            .expect("visible popup option")
            .bounds;
        click(
            &mut ui,
            Point::new(bounds.x + 4., bounds.y + bounds.height / 2.),
        );
        assert!(
            ui.grid_editor(grid).is_some(),
            "selecting an option keeps the grid session"
        );
        key(&mut ui, Key::Enter);
        assert_eq!(
            sources.master.borrow().value(record, field),
            Some(&expected)
        );
    }
}

#[test]
fn grid_workspace_demo_modes_recipes_conflict_and_binding_preserve_logical_key() {
    let definition =
        rust_desktop_ui_xaml::parse(include_str!("../GridWorkspaceWindow.xaml")).unwrap();
    let mut ui = Controls::new(Theme::FluentLight).unwrap();
    ui.commands_mut().register("Light", "Light");
    ui.commands_mut().register("Dark", "Dark");
    let sources = demo::register(&mut ui).unwrap();
    let context = demo::model().unwrap();
    let root = ui.root();
    let mut view =
        MountedView::mount_with_context(&mut ui, root, &definition.content, context.clone())
            .unwrap();
    let mut state = demo::State::install(&mut ui, &view, sources.clone())
        .unwrap()
        .unwrap();
    let grid = view.find_name("WorkspaceGrid").unwrap();
    ui.update(Size::new(1640., 920.)).unwrap();
    let frame = ui.grid_frame(grid).unwrap();
    let bounds_of = |id| frame.columns.iter().find(|c| c.id.0 == id).unwrap().clip;
    let due = bounds_of(6);
    let active = bounds_of(7);
    assert!((due.x + due.width - active.x).abs() < 0.01);
    for title in ["Документ", "Состояние"] {
        assert_eq!(
            ui.scene()
                .texts
                .iter()
                .filter(|run| run.text == title)
                .count(),
            1
        );
    }
    ui.update(Size::new(1320.0, 820.0)).unwrap();
    assert_eq!(ui.grid_selected_key(grid), Some(i64::MIN));
    assert!(ui.grid_frame(grid).unwrap().semantics.rows.len() < 40);
    let size = Size::new(1320., 820.);
    for cmd in ["AddFormat", "RaiseFormat", "ToggleFormat"] {
        state
            .command(&mut ui, &format!("GridWorkspace{cmd}"))
            .unwrap();
    }
    let rules = &ui.grid_presentation(grid).unwrap().format_rules;
    assert_eq!(rules.len(), 4);
    assert!(!rules[2].enabled);
    state.command(&mut ui, "GridWorkspaceRemoveFormat").unwrap();
    assert_eq!(ui.grid_presentation(grid).unwrap().format_rules.len(), 3);
    // Build and mount the same preview used by the form without printing a job.
    state.command(&mut ui, "GridWorkspacePreview").unwrap();
    assert!(
        ui.label_text(view.find_name("WorkspaceStatus").unwrap())
            .unwrap()
            .contains("Предпросмотр")
    );
    let before = ui.grid_summaries(grid).unwrap().to_vec();
    context
        .borrow_mut()
        .set("Criteria", "false()".into())
        .unwrap();
    view.bindings.as_mut().unwrap().sync(&mut ui);
    assert_eq!(ui.grid_criteria(grid).as_deref(), Some("false()"));
    assert_ne!(ui.grid_summaries(grid).unwrap(), before);
    ui.set_grid_criteria_enabled(grid, false).unwrap();
    view.bindings.as_mut().unwrap().sync(&mut ui);
    assert_eq!(
        context.borrow().get("RuleEnabled").unwrap(),
        &rust_desktop_ui_controls::DataValue::Bool(false)
    );
    assert_eq!(ui.grid_summaries(grid).unwrap(), before);
    ui.set_grid_criteria(grid, "true()").unwrap();
    ui.set_grid_criteria_enabled(grid, true).unwrap();
    view.bindings.as_mut().unwrap().sync(&mut ui);
    ui.begin_grid_edit(grid, i64::MIN, "Category").unwrap();
    assert_eq!(
        ui.document(ui.grid_editor(grid).unwrap()).unwrap().text(),
        "Разработка"
    );
    ui.set_grid_edit_value(grid, CellValue::Text("SUP".into()))
        .unwrap();
    assert!(ui.commit_grid_edit(grid).unwrap());
    assert_eq!(
        sources.master.borrow().value(i64::MIN, "Category"),
        Some(&CellValue::Text("SUP".into()))
    );
    ui.update(size).unwrap();
    assert_eq!(ui.grid_summaries(grid).unwrap(), before);
    let formula = view.find_name("WorkspaceFormula").unwrap();
    let original = ui.document(formula).unwrap().text().to_owned();
    ui.set_text(formula, r#"integer("1")"#).unwrap();
    state.command(&mut ui, "GridWorkspaceFormula").unwrap();
    ui.update(size).unwrap();
    assert_eq!(
        ui.grid_summaries(grid).unwrap()[1],
        CellValue::Integer(10000)
    );
    ui.set_text(formula, r#"field("LineTotal")"#).unwrap();
    state.command(&mut ui, "GridWorkspaceFormula").unwrap();
    ui.update(size).unwrap();
    assert_eq!(
        ui.grid_summaries(grid).unwrap()[1],
        CellValue::Integer(10000)
    );
    assert!(
        ui.label_text(view.find_name("WorkspaceStatus").unwrap())
            .unwrap()
            .contains("отклонена")
    );
    ui.set_text(formula, &original).unwrap();
    state.command(&mut ui, "GridWorkspaceFormula").unwrap();
    ui.update(size).unwrap();
    assert_eq!(ui.grid_summaries(grid).unwrap(), before);
    for command in [
        "Cards", "Table", "Reorder", "Pin", "Date", "Date", "Details", "Quantity",
    ] {
        state
            .command(&mut ui, &format!("GridWorkspace{command}"))
            .unwrap();
        ui.update(Size::new(1320.0, 820.0)).unwrap();
    }
    let editor = ui.grid_editor(grid).unwrap();
    assert_eq!(ui.document(editor).unwrap().text(), "1");
    // Round-trip a boundary value through the real editor without skewing demo totals.
    ui.set_text(editor, "9007199254740993").unwrap();
    assert!(ui.commit_grid_edit(grid).unwrap());
    ui.update(size).unwrap();
    ui.begin_grid_edit(grid, i64::MIN, "Quantity").unwrap();
    let editor = ui.grid_editor(grid).unwrap();
    assert_eq!(ui.document(editor).unwrap().text(), "9007199254740993");
    ui.set_text(editor, "9007199254740995").unwrap();
    assert!(ui.commit_grid_edit(grid).unwrap());
    assert_eq!(
        sources.master.borrow().value(i64::MIN, "Quantity"),
        Some(&CellValue::Integer(9_007_199_254_740_995))
    );
    state.command(&mut ui, "GridWorkspaceConflict").unwrap();
    assert!(!ui.commit_grid_edit(grid).unwrap());
    assert_eq!(
        ui.document(ui.grid_editor(grid).unwrap()).unwrap().text(),
        "42"
    );
    state.command(&mut ui, "GridWorkspaceCancel").unwrap();
    assert_eq!(
        sources.master.borrow().value(i64::MIN, "Quantity"),
        Some(&CellValue::Integer(101))
    );
    context
        .borrow_mut()
        .set("SelectedKey", i64::MAX.to_string().into())
        .unwrap();
    view.bindings.as_mut().unwrap().sync(&mut ui);
    assert_eq!(ui.grid_selected_key(grid), Some(i64::MAX));
    state.command(&mut ui, "GridWorkspaceGroup").unwrap();
    ui.update(Size::new(1320.0, 820.0)).unwrap();
    state.refresh(&mut ui).unwrap();
    assert!(
        ui.label_text(view.find_name("WorkspaceSummary").unwrap())
            .unwrap()
            .contains("10000")
    );
}

#[test]
fn extended_grid_schema_and_aggregate_failure_preflight_without_mutating_tree_or_source() {
    let mut ui = Controls::new(Theme::FluentLight).unwrap();
    let sources = demo::register(&mut ui).unwrap();
    let root = ui.root();
    let before = ui.runtime.tree().live_ids();
    let query = sources.master.borrow().query().clone();
    for metadata in [
        "<GridControl.Summaries><GridSummary Function='Sum' FieldName='Title'/></GridControl.Summaries>",
        "<GridControl.Detail><GridDetail DataSource='WorkspaceDetails' MasterField='Title' ForeignField='OwnerId'><GridColumn FieldName='Caption'/></GridDetail></GridControl.Detail>",
        "<GridControl.Editors><GridEditor FieldName='Title' Factory='UnknownRecipe'/></GridControl.Editors>",
        "<GridControl.CellTemplates><GridCellTemplate FieldName='Missing'/></GridControl.CellTemplates>",
    ] {
        let definition=rust_desktop_ui_xaml::parse(&format!("<Window xmlns='urn:rust-ui-engine:ui'><GridControl DataSource='WorkspaceRecords'>{metadata}</GridControl></Window>")).unwrap();
        assert!(MountedView::mount(&mut ui, root, &definition.content).is_err());
        assert_eq!(ui.runtime.tree().live_ids(), before);
        assert_eq!(sources.master.borrow().query(), &query);
    }
}

#[test]
fn compiled_record_form_commands_share_the_draft_and_the_detail_source() {
    let definition =
        rust_desktop_ui_xaml::parse(include_str!("../GridWorkspaceWindow.xaml")).unwrap();
    let mut ui = Controls::new(Theme::FluentLight).unwrap();
    ui.commands_mut().register("Light", "Светлая");
    ui.commands_mut().register("Dark", "Тёмная");
    let sources = demo::register(&mut ui).unwrap();
    let root = ui.root();
    let view =
        MountedView::mount_with_context(&mut ui, root, &definition.content, demo::model().unwrap())
            .unwrap();
    let mut state = demo::State::install(&mut ui, &view, sources.clone())
        .unwrap()
        .unwrap();
    let size = Size::new(1320., 900.);
    let tabs = view.find_name("WorkspaceOperationTabs").unwrap();
    ui.update(size).unwrap();
    ui.set_expander_expanded(view.find_name("WorkspaceOperations").unwrap(), true)
        .unwrap();
    let deadline = ui.expander_deadline().unwrap();
    assert!(!ui.is_enabled(tabs));
    ui.expander_tick(deadline + std::time::Duration::from_millis(140))
        .unwrap();
    ui.update(size).unwrap();
    assert!(ui.expander_deadline().is_none());
    assert!(ui.is_enabled(tabs));
    let grid = view.find_name("WorkspaceGrid").unwrap();
    let title = view.find_name("WorkspaceRowTitle").unwrap();
    state.command(&mut ui, "GridWorkspaceNewRow").unwrap();
    let key = ui.grid_row_draft(grid).unwrap().row.key;
    state.command(&mut ui, "GridWorkspaceSaveRow").unwrap();
    assert_eq!(ui.grid_row_issue(grid).unwrap().field, "Title");
    assert!(sources.master.borrow().table().row(key).is_none());
    ui.set_editor_value(title, "Новая запись").unwrap();
    state.command(&mut ui, "GridWorkspaceSaveRow").unwrap();
    assert!(ui.grid_row_draft(grid).is_none());
    ui.set_grid_selected_key(grid, Some(key)).unwrap();
    state.command(&mut ui, "GridWorkspaceEditRow").unwrap();
    ui.set_editor_value(title, "Временный текст").unwrap();
    state.command(&mut ui, "GridWorkspaceCancelRow").unwrap();
    assert_eq!(
        sources.master.borrow().value(key, "Title"),
        Some(&CellValue::Text("Новая запись".into()))
    );
    state.command(&mut ui, "GridWorkspaceDeleteRow").unwrap();
    assert!(sources.master.borrow().table().row(key).is_none());
    ui.set_grid_selected_key(grid, Some(i64::MIN)).unwrap();
    ui.set_selected_tab(tabs, 3).unwrap();
    ui.update(size).unwrap();
    state.command(&mut ui, "GridWorkspaceOpenItems").unwrap();
    let host = view.find_name("WorkspaceItemsHost").unwrap();
    let child = ui
        .open_grid_relation(grid, i64::MIN, "Items", host, Default::default())
        .unwrap();
    ui.begin_grid_row_edit(child, 0).unwrap();
    ui.set_grid_draft_cell(child, "Quantity", CellValue::Integer(17))
        .unwrap();
    ui.commit_grid_record(child).unwrap();
    assert_eq!(
        sources.detail.borrow().value(0, "Quantity"),
        Some(&CellValue::Integer(17))
    );
    ui.set_grid_selected_key(child, Some(0)).unwrap();
    state.command(&mut ui, "GridWorkspaceNotes").unwrap();
    state.command(&mut ui, "GridWorkspacePayments").unwrap();
    state.command(&mut ui, "GridWorkspaceOpenItems").unwrap();
    assert_eq!(ui.grid_selected_key(child), Some(0));
    ui.set_selected_tab(tabs, 2).unwrap();
    ui.update(size).unwrap();
    let tree = view.find_name("WorkspaceTopicsGrid").unwrap();
    ui.load_grid_branch(tree, 1).unwrap();
    let tree_data = ui.grid_source(tree).unwrap();
    assert!(tree_data.borrow().table().row(10).is_some());
}

#[test]
fn schema_design_mount_and_sqlite_page_publish_share_typed_fields() {
    use rust_desktop_ui_controls::{GridContextTarget, GridPageView};
    use rust_desktop_ui_data::*;
    let schema = TableSchema::new(vec![
        FieldSchema::new("N", FieldType::Integer),
        FieldSchema::new("Name", FieldType::Text),
    ])
    .unwrap();
    let form =
        rust_desktop_ui_xaml::design_grid_form("Orders", &schema, &["Name".into(), "N".into()])
            .unwrap();
    assert!(
        rust_desktop_ui_xaml::design_grid_form("Orders", &schema, &["missing".into()]).is_err()
    );
    assert!(
        rust_desktop_ui_xaml::design_grid_form("Orders", &schema, &["N".into(), "N".into()])
            .is_err()
    );
    let conn = SqliteConnection::open_in_memory().unwrap();
    conn.execute_batch("CREATE TABLE Orders (K INTEGER PRIMARY KEY, N INTEGER, Name TEXT); INSERT INTO Orders VALUES (1,2,'One'),(2,9,'Two')").unwrap();
    let mut adapter = SqliteAdapter::from_connection(
        conn,
        SqliteTableConfig::new("Orders", "K", schema.clone()).unwrap(),
    )
    .unwrap();
    let mut ui = Controls::new(Theme::FluentLight).unwrap();
    let root = ui.root();
    ui.register_data_source(
        "Orders",
        std::rc::Rc::new(std::cell::RefCell::new(
            DataSource::new(CollectionAdapter::new(adapter.load().unwrap())).unwrap(),
        )),
    )
    .unwrap();
    let desc = rust_desktop_ui_xaml::parse(&form).unwrap();
    let _view =
        MountedView::mount_with_context(&mut ui, root, &desc.content, demo::model().unwrap())
            .unwrap();
    let pages = PagedDataSource::new(
        schema,
        Default::default(),
        PageCacheSettings {
            page_size: 1,
            ..Default::default()
        },
        QueryCapabilities::complete(),
    )
    .unwrap();
    let mut grid = GridPageView::mount(&mut ui, root, pages, Default::default()).unwrap();
    ui.set_grid_sort(
        grid.id(),
        vec![SortDescriptor {
            field: "N".into(),
            direction: SortDirection::Descending,
        }],
    )
    .unwrap();
    let req = grid.take_input(&mut ui).unwrap().pop().unwrap();
    let (page, summary) = adapter
        .query_page_with_totals(
            &req.query,
            req.offset as usize,
            req.limit,
            &[Aggregate {
                function: AggregateFunction::Sum,
                expression: Some(QueryExpression::field("N")),
            }],
        )
        .unwrap();
    assert_eq!(page.execution, QueryExecution::Pushdown);
    assert_eq!(page.table.rows()[0].key, 2);
    grid.source()
        .completion_sender()
        .try_complete(
            &req,
            Ok(PageResponse {
                total: PageTotal::Known(2),
                has_more: true,
                table: page.table,
                snapshot_revision: 7,
            }),
        )
        .unwrap();
    grid.poll(&mut ui).unwrap();
    assert!(
        grid.accept_totals(req.token, 7, vec![("Total".into(), summary[0].clone())])
            .unwrap()
    );
    assert_eq!(grid.totals()[0].1, CellValue::Integer(11));
    assert_eq!(
        ui.grid_source(grid.id()).unwrap().borrow().table().rows()[0].key,
        2
    );
    assert!(
        !ui.open_grid_context(grid.id(), GridContextTarget::Record(2))
            .unwrap()
    );
    let base = QueryRequest {
        filter: Some(Criteria::Compare {
            left: QueryExpression::field("N"),
            operator: ComparisonOperator::Greater,
            right: QueryExpression::literal(CellValue::Integer(3)),
        }),
        ..Default::default()
    };
    grid.query(&mut ui, base.clone()).unwrap();
    ui.set_grid_filter(grid.id(), "Two").unwrap();
    let find = grid.take_input(&mut ui).unwrap().pop().unwrap();
    assert!(matches!(find.query.filter, Some(Criteria::All(_))));
    ui.set_grid_filter(grid.id(), "").unwrap();
    let cleared = grid.take_input(&mut ui).unwrap().pop().unwrap();
    assert_eq!(*cleared.query, base);
}

#[test]
fn grouped_workspace_header_gestures_sort_real_records_and_groups() {
    use rust_desktop_ui_core::{InputEvent, Point, PointerButton};
    use rust_desktop_ui_treegrid::{ColumnId, GridHitKind, SortDirection};
    let definition =
        rust_desktop_ui_xaml::parse(include_str!("../GridWorkspaceWindow.xaml")).unwrap();
    let mut ui = Controls::new(Theme::FluentLight).unwrap();
    ui.commands_mut().register("Light", "Light");
    ui.commands_mut().register("Dark", "Dark");
    let sources = demo::register(&mut ui).unwrap();
    let root = ui.root();
    let view =
        MountedView::mount_with_context(&mut ui, root, &definition.content, demo::model().unwrap())
            .unwrap();
    let _state = demo::State::install(&mut ui, &view, sources)
        .unwrap()
        .unwrap();
    let grid = view.find_name("WorkspaceGrid").unwrap();
    let size = Size::new(1640., 920.);
    ui.update(size).unwrap();
    let click = |ui: &mut Controls, point| {
        for event in [
            InputEvent::PointerDown {
                position: point,
                button: PointerButton::Primary,
                modifiers: Default::default(),
            },
            InputEvent::PointerUp {
                position: point,
                button: PointerButton::Primary,
                modifiers: Default::default(),
            },
        ] {
            ui.dispatch(event).unwrap();
        }
        ui.update(size).unwrap();
    };
    let records = |ui: &Controls| {
        ui.grid_frame(grid)
            .unwrap()
            .semantics
            .rows
            .iter()
            .filter(|r| {
                matches!(
                    ui.grid_row_kind(grid, r.key),
                    Some(rust_desktop_ui_controls::GridRowKind::Record(_))
                )
            })
            .filter_map(|r| {
                r.cells
                    .iter()
                    .find(|c| c.column == ColumnId(0))
                    .map(|c| c.label.clone())
            })
            .collect::<Vec<_>>()
    };
    let asc = records(&ui);
    assert!(
        asc.len() >= 2 && asc.windows(2).all(|v| v[0] < v[1]),
        "{asc:?}"
    );
    let frame = ui.grid_frame(grid).unwrap();
    assert_eq!(frame.semantics.sort[0].direction, SortDirection::Ascending);
    let r = frame
        .hits
        .iter()
        .find(|h| h.kind == GridHitKind::Header(ColumnId(0)))
        .unwrap()
        .bounds;
    click(&mut ui, Point::new(r.x + 9., r.y + r.height / 2.));
    let frame = ui.grid_frame(grid).unwrap();
    assert_eq!(frame.semantics.sort[0].direction, SortDirection::Descending);
    let desc = records(&ui);
    assert!(
        desc.len() >= 2 && desc.windows(2).all(|v| v[0] > v[1]),
        "{desc:?}"
    );
    let group = |ui: &Controls| {
        ui.grid_frame(grid)
            .unwrap()
            .semantics
            .rows
            .iter()
            .find(|r| r.depth == 0)
            .unwrap()
            .key
    };
    let first = group(&ui);
    let panel = ui.runtime.bounds(grid).unwrap();
    click(&mut ui, Point::new(panel.x + 15., panel.y + 14.));
    assert_ne!(group(&ui), first);
    click(&mut ui, Point::new(panel.x + 15., panel.y + 14.));
    assert_eq!(group(&ui), first);
}

/// Compare the live editor with the underlying row, including composite buttons.
#[test]
#[ignore = "requires a hardware GPU adapter"]
fn render_cell_visual_states() {
    use rust_desktop_ui_core::InputEvent;
    use rust_desktop_ui_images::encode_bitmap_png;
    use rust_desktop_ui_platform_winit::{DesktopApp, PlatformEvent};
    use rust_desktop_ui_render_wgpu::OffscreenRenderer;
    use rust_desktop_ui_xaml::Theme as WindowTheme;
    let mut gpu = pollster::block_on(OffscreenRenderer::new()).unwrap();
    eprintln!("GPU {:?}", gpu.adapter_info());
    for (mode, variant) in [(WindowTheme::Light, "light"), (WindowTheme::Dark, "dark")] {
        let mut definition = crate::generated_grid_workspace::window_definition();
        definition.theme = mode;
        let mut grid =
            crate::form::Form::new_with_model(definition, false, Some(demo::model().unwrap()))
                .unwrap();
        let id = grid.view.find_name("WorkspaceGrid").unwrap();
        let mut properties = crate::generated_property_editors::window_definition();
        properties.theme = mode;
        let mut inspector = crate::form::Form::new(properties, false).unwrap();
        for form in [&mut grid, &mut inspector] {
            form.ui.set_visual_transitions(false);
            form.event(PlatformEvent::Input(InputEvent::WindowFocused(true)))
                .unwrap();
        }
        for scale in [1., 1.25, 1.5, 1.75, 2.] {
            let mut capture =
                |form: &crate::form::Form,
                 name: &str,
                 size: Size,
                 editor_bounds: Option<rust_desktop_ui_core::Rect>| {
                    let bitmap = gpu
                        .render(
                            form.ui.scene(),
                            [
                                (size.width * scale).round() as u32,
                                (size.height * scale).round() as u32,
                            ],
                            scale,
                        )
                        .unwrap();
                    if let Some(b) = editor_bounds {
                        let tokens = form.ui.theme().tokens();
                        let ink = if name == "table-error" {
                            tokens.error
                        } else {
                            tokens.focus
                        };
                        let rgb = [ink.r, ink.g, ink.b].map(|v| (v * 255.).round() as u8);
                        // Probe across each intended edge away from glyphs. Fractional
                        // origins can round to either side of the logical boundary.
                        let line = |x: f32, y: f32, vertical: bool| {
                            let (x, y) = ((x * scale).round() as i32, (y * scale).round() as i32);
                            let count = (-3..=3)
                                .filter(|d| {
                                    let (px, py) = if vertical { (x + d, y) } else { (x, y + d) };
                                    let i = ((py as u32 * bitmap.width() + px as u32) * 4) as usize;
                                    bitmap.pixels()[i..i + 3]
                                        .iter()
                                        .zip(rgb)
                                        .all(|(&v, c)| v.abs_diff(c) <= 1)
                                })
                                .count();
                            assert_eq!(count, 1, "{name} {variant} {scale} at {x},{y}");
                        };
                        line(b.x + 12., b.y + b.height, false);
                        if name.starts_with("table-") {
                            line(b.x + 12., b.y, false);
                            line(b.x, b.y + b.height * 0.5, true);
                            line(b.x + b.width, b.y + b.height * 0.5, true);
                        }
                    }
                    if let Some(dir) = std::env::var_os("UI_VISUAL_FRAME_DIR") {
                        let file = format!("{name}-{variant}-{}.png", (scale * 100.) as u32);
                        std::fs::write(
                            std::path::Path::new(&dir).join(file),
                            encode_bitmap_png(&bitmap).unwrap(),
                        )
                        .unwrap();
                    }
                };
            let size = Size::new(1360., 900.);
            grid.update(size, scale).unwrap();
            grid.update(size, scale).unwrap();
            let top = Size::new(size.width, 320.);
            capture(&grid, "table-idle", top, None);
            for (name, field) in [
                ("text", "Title"),
                ("date", "Due"),
                ("number", "Quantity"),
                ("price", "Price"),
                ("error", "Quantity"),
            ] {
                grid.ui.begin_grid_edit(id, i64::MIN, field).unwrap();
                let editor = grid.ui.grid_editor(id).unwrap();
                if name == "error" {
                    grid.ui.set_text(editor, "abc").unwrap();
                    assert!(!grid.ui.commit_grid_edit(id).unwrap());
                }
                grid.update(size, scale).unwrap();
                grid.update(size, scale).unwrap();
                let mut host = editor;
                while grid.ui.runtime.tree().parent(host) != Some(id) {
                    host = grid.ui.runtime.tree().parent(host).unwrap();
                }
                let b = grid.ui.runtime.bounds(host).unwrap();
                assert!(grid.ui.runtime.bounds(editor).unwrap().width > 0.);
                capture(&grid, &format!("table-{name}"), top, Some(b));
                grid.ui.cancel_grid_edit(id).unwrap();
                grid.update(size, scale).unwrap();
            }
            let size = Size::new(660., 525.);
            inspector.update(size, scale).unwrap();
            inspector.update(size, scale).unwrap();
            capture(&inspector, "property-idle", size, None);
            for (name, field) in [
                ("text", "author"),
                ("choice", "status"),
                ("date", "created"),
                ("time", "time"),
            ] {
                let pg = inspector.view.property_grids.values_mut().next().unwrap();
                let row = pg.property_row(field).unwrap();
                let row_bounds = inspector.ui.runtime.bounds(row);
                let editor = pg.property_editor(field).unwrap();
                let before = inspector
                    .ui
                    .scene()
                    .texts
                    .iter()
                    .find(|t| {
                        t.clip.intersection(row_bounds.unwrap()).is_some() && t.bounds.x > 280.
                    })
                    .unwrap()
                    .bounds;
                pg.begin_edit(&mut inspector.ui, field).unwrap();
                inspector.update(size, scale).unwrap();
                inspector.update(size, scale).unwrap();
                assert_eq!(
                    row_bounds,
                    inspector.ui.runtime.bounds(row),
                    "{field}: row shifted"
                );
                let b = inspector.ui.runtime.bounds(editor).unwrap();
                assert_eq!(b.height, row_bounds.unwrap().height - 1.);
                let value = inspector.ui.document(editor).unwrap().text();
                let run = inspector
                    .ui
                    .scene()
                    .texts
                    .iter()
                    .find(|t| t.text == value && t.clip.intersection(b).is_some())
                    .unwrap();
                assert!(
                    (before.x - run.bounds.x).abs() < 0.5 && (before.y - run.bounds.y).abs() < 0.5,
                    "{field}: {:?} -> {:?}",
                    before,
                    run.bounds
                );
                capture(&inspector, &format!("property-{name}"), size, Some(b));
                inspector
                    .view
                    .property_grids
                    .values_mut()
                    .next()
                    .unwrap()
                    .cancel(&mut inspector.ui, field)
                    .unwrap();
                inspector.update(size, scale).unwrap();
            }
        }
    }
}
