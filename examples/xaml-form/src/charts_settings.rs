//! Draft settings are isolated from the chart until Apply or Save.
use super::{profile::Profile, *};
use rust_desktop_ui_controls::{
    BrushValue, ColorEditorSettings, ColorReplacePolicy, ControlError, Controls, Srgba8, TextStyle,
    TextTone,
};
use rust_desktop_ui_core::{GridPlacement, GridTrack, LayoutKind};

const ACTIONS: [(&str, &str); 5] = [
    ("StudiesApply", "Применить"),
    ("StudiesReset", "Сбросить"),
    ("StudiesClose", "Закрыть"),
    ("StudiesSave", "Сохранить"),
    ("StudiesLoad", "Восстановить"),
];

pub(super) fn register(ui: &mut Controls, actions: &Rc<RefCell<VecDeque<u8>>>) {
    for (index, (name, label)) in ACTIONS.iter().enumerate() {
        ui.commands_mut().register(*name, *label);
        let q = actions.clone();
        ui.commands_mut().on_execute(&(*name).into(), move || {
            let mut queue = q.borrow_mut();
            if queue.len() < 16 {
                queue.push_back(index as u8 + 30);
            }
        });
    }
}
pub(super) struct Editor {
    panel: WidgetId,
    checks: Vec<WidgetId>,
    periods: Vec<WidgetId>,
    deviations: WidgetId,
    colors: Vec<WidgetId>,
    baseline: [Srgba8; 6],
    status: WidgetId,
}

fn cell(row: u16, col: u16, span: u16) -> LayoutStyle {
    LayoutStyle {
        grid_column: GridPlacement {
            start: Some(col),
            span,
        },
        grid_row: GridPlacement {
            start: Some(row),
            span: 1,
        },
        ..Default::default()
    }
}
fn heading(
    ui: &mut Controls,
    parent: WidgetId,
    s: &str,
    style: LayoutStyle,
) -> Result<WidgetId, ControlError> {
    let id = ui.label(parent, s, style)?;
    ui.set_text_style(
        id,
        TextStyle {
            tone: TextTone::Secondary,
            font_size: Some(13.),
            ..Default::default()
        },
    )?;
    Ok(id)
}
impl Editor {
    fn new(ui: &mut Controls, host: WidgetId, p: Profile) -> Result<Self, ControlError> {
        use rust_desktop_ui_controls::SurfaceKind;
        let panel = ui.panel(
            host,
            LayoutStyle {
                kind: LayoutKind::Grid,
                width: Length::Px(428.),
                height: Length::Percent(1.),
                padding: Edges::all(10.),
                margin: Edges {
                    left: 12.,
                    ..Default::default()
                },
                grid_columns: vec![GridTrack::Fr(1.)],
                grid_rows: vec![
                    GridTrack::Px(28.),
                    GridTrack::Fr(1.),
                    GridTrack::Px(36.),
                    GridTrack::Px(36.),
                    GridTrack::Px(34.),
                ],
                gap: 5.,
                ..cell(1, 2, 1)
            },
        )?;
        ui.set_surface(panel, SurfaceKind::Card)?;
        let scroll = ui.scroll_view(
            panel,
            LayoutStyle {
                height: Length::Percent(1.),
                ..cell(2, 1, 1)
            },
            372.,
        )?;
        for id in [scroll.viewport, scroll.content] {
            ui.set_surface(id, SurfaceKind::Transparent)?;
        }
        let root = ui.transparent_panel(
            scroll.content,
            LayoutStyle {
                kind: LayoutKind::Grid,
                height: Length::Px(360.),
                flex_shrink: 0.,
                padding: Edges {
                    right: 8.,
                    ..Default::default()
                },
                grid_columns: vec![GridTrack::Px(129.), GridTrack::Px(60.), GridTrack::Fr(1.)],
                grid_rows: std::iter::once(GridTrack::Px(20.))
                    .chain([GridTrack::Px(37.); 8])
                    .collect(),
                gap: 5.,
                ..Default::default()
            },
        )?;
        let title = ui.label(panel, "Настройка индикаторов", cell(1, 1, 1))?;
        ui.set_text_style(
            title,
            TextStyle {
                font_weight: Some(600),
                font_size: Some(17.),
                ..Default::default()
            },
        )?;
        for (i, s) in ["Индикатор", "Период", "Цвет линии"]
            .into_iter()
            .enumerate()
        {
            heading(ui, root, s, cell(1, 1 + i as u16, 1))?;
        }
        let mut checks = Vec::new();
        let mut periods = Vec::new();
        let mut colors = Vec::new();
        let baseline = p.inks().resolved(ui.theme());
        for (i, (row, label)) in [
            (2, "SMA"),
            (3, "EMA"),
            (4, "Боллинджер"),
            (6, "RSI"),
            (7, "MACD"),
            (8, "Медленный"),
            (9, "Сигнал"),
        ]
        .into_iter()
        .enumerate()
        {
            if i < 5 {
                checks.push(ui.checkbox(root, label, p.enabled[i], cell(row, 1, 1))?);
            } else {
                ui.label(root, label, cell(row, 1, 1))?;
            }
            let name = match i {
                4 => "Быстрый период MACD".into(),
                5 => "Медленный период MACD".into(),
                6 => "Период сигнала MACD".into(),
                _ => format!("Период {label}"),
            };
            periods.push(ui.edit_box(root, name, p.periods[i].to_string(), cell(row, 2, 1))?);
            if i == 5 {
                heading(ui, root, "Длинная EMA", cell(row, 3, 1))?;
            } else {
                let c = ui.color_edit(
                    root,
                    format!("Цвет {label}"),
                    Some(baseline[colors.len()]),
                    ColorEditorSettings {
                        allow_empty: false,
                        ..Default::default()
                    },
                    cell(row, 3, 1),
                )?;
                colors.push(c.container);
            }
        }
        ui.label(root, "Отклонение", cell(5, 1, 1))?;
        let deviations = ui.edit_box(
            root,
            "Множитель отклонения",
            p.deviations.to_string(),
            cell(5, 2, 1),
        )?;
        heading(ui, root, "Ширина полос, σ", cell(5, 3, 1))?;
        for (row, start, count) in [(3, 0, 3), (4, 3, 2)] {
            let line = ui.transparent_panel(
                panel,
                LayoutStyle {
                    kind: LayoutKind::Grid,
                    grid_columns: vec![GridTrack::Fr(1.); count],
                    grid_rows: vec![GridTrack::Fr(1.)],
                    gap: 6.,
                    ..cell(row, 1, 1)
                },
            )?;
            for i in 0..count {
                let (name, label) = ACTIONS[start + i];
                let id = ui.button(line, label, Some(name.into()), cell(1, i as u16 + 1, 1))?;
                ui.set_button_style(
                    id,
                    ButtonStyle {
                        padding: Some(Edges::all(4.)),
                        ..Default::default()
                    },
                )?;
                if start + i == 0 {
                    ui.set_button_chrome(id, ButtonChrome::Primary)?;
                }
            }
        }
        let status = heading(
            ui,
            panel,
            "Перетащите разделитель для изменения высоты",
            cell(5, 1, 1),
        )?;
        Ok(Self {
            panel,
            checks,
            periods,
            deviations,
            colors,
            baseline,
            status,
        })
    }
    fn read(&self, ui: &Controls, mut p: Profile) -> Result<Profile, String> {
        for (v, id) in p.enabled.iter_mut().zip(&self.checks) {
            *v = ui.checked(*id).unwrap();
        }
        let text = |id| ui.document(id).unwrap().text().trim();
        for (n, id) in p.periods.iter_mut().zip(&self.periods) {
            *n = text(*id)
                .parse()
                .map_err(|_| "Период должен быть целым числом")?;
        }
        p.deviations = text(self.deviations)
            .replace(',', ".")
            .parse()
            .map_err(|_| "Введите числовой множитель σ")?;
        for (i, id) in self.colors.iter().enumerate() {
            if ui.color_editor_is_dirty(*id) || ui.color_error(*id).is_some() {
                return Err("Проверьте цвет и подтвердите ввод".into());
            }
            let c = ui.color_value(*id).flatten().ok_or("Выберите цвет")?;
            if self.baseline[i] != c {
                p.colors[i] = Some(c);
            }
        }
        p.validate()?;
        Ok(p)
    }
    fn fill(&mut self, ui: &mut Controls, p: Profile) -> Result<(), ControlError> {
        for (id, on) in self.checks.iter().zip(p.enabled) {
            ui.set_checked(*id, on)?;
        }
        for (id, n) in self.periods.iter().zip(p.periods) {
            ui.set_editor_value(*id, &n.to_string())?;
        }
        ui.set_editor_value(self.deviations, &p.deviations.to_string())?;
        self.baseline = p.inks().resolved(ui.theme());
        for (id, c) in self.colors.iter().zip(self.baseline) {
            ui.set_brush_value_with_policy(
                *id,
                Some(BrushValue::Solid(c)),
                ColorReplacePolicy::CancelPending,
            )?;
        }
        Ok(())
    }
}

impl ChartsDemo {
    pub(super) fn close_settings(&mut self) -> Result<(), String> {
        if let Some(editor) = self.editor.take() {
            self.form.ui.remove(editor.panel).map_err(error)?;
            self.update_modes();
        }
        Ok(())
    }
    pub(super) fn open_settings(&mut self) -> Result<(), String> {
        let host = self.form.find_name("ChartHost").unwrap();
        self.editor = Some(Editor::new(&mut self.form.ui, host, self.profile).map_err(error)?);
        self.update_modes();
        Ok(())
    }
    pub(super) fn edit_settings(&mut self, action: u8) -> Result<(), String> {
        if action == 32 {
            return self.close_settings();
        }
        let Some(editor) = self.editor.as_mut() else {
            return Ok(());
        };
        let ui = &mut self.form.ui;
        let result = (|| -> Result<&str, String> {
            let path = || {
                self.profile_path
                    .as_deref()
                    .ok_or("Нет каталога для настроек")
            };
            let p = match action {
                31 => Profile::default(),
                34 => Profile::load(path()?)?,
                _ => editor.read(ui, self.profile)?,
            };
            let mut model = ui.chart_model(self.chart).unwrap().clone();
            p.install(&mut model)?;
            if action == 33 {
                p.save(path()?)
                    .map_err(|_| "Не удалось сохранить настройки")?;
            }
            ui.set_chart_model(self.chart, model).map_err(error)?;
            self.profile = p;
            editor.fill(ui, p).map_err(error)?;
            Ok(match action {
                31 => "Восстановлены исходные параметры",
                33 => "Настройки сохранены",
                34 => "Настройки восстановлены",
                _ => "Изменения применены",
            })
        })();
        let message = match result {
            Ok(msg) => msg.to_string(),
            Err(msg) => msg,
        };
        ui.set_label(editor.status, message).map_err(error)?;
        self.update_modes();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_desktop_ui_core::{InputEvent, Point, PointerButton};
    const SIZE: Size = Size::new(1100., 900.);
    fn command(app: &mut ChartsDemo, name: &str) {
        assert!(app.form.ui.commands_mut().execute(&name.into()));
        app.update(SIZE, 1.).unwrap();
    }
    fn click(app: &mut ChartsDemo, id: WidgetId) {
        let r = app.form.ui.runtime.bounds(id).unwrap();
        let position = Point::new(r.x + r.width * 0.5, r.y + r.height * 0.5);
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
            app.event(PlatformEvent::Input(event)).unwrap();
            app.update(SIZE, 1.).unwrap();
        }
    }
    #[test]
    fn narrow_price_editor_keeps_actions_and_a_live_plot() {
        let mut app = ChartsDemo::new(crate::generated_charts::window_definition(), false).unwrap();
        command(&mut app, "ChartSettings");
        for width in [760., 1100.] {
            app.update(Size::new(width, 900.), 1.).unwrap();
            let ui = &app.form.ui;
            let g = ui
                .chart_shared_geometry(app.chart)
                .unwrap()
                .expect("financial preview");
            assert!(g.plot.width >= 150.);
            let e = app.editor.as_ref().unwrap();
            let card = ui.runtime.bounds(e.panel).unwrap();
            for id in &e.colors {
                let field = ui.color_editor_parts(*id).unwrap().editor;
                let b = ui.runtime.bounds(field).unwrap();
                assert!(b.width >= 100., "hex field {b:?}");
            }
            for label in [
                "Применить",
                "Закрыть",
                "Восстановить",
                "Сохранить",
                "Боллинджер",
            ] {
                let r = ui
                    .scene()
                    .texts
                    .iter()
                    .find(|r| r.text == label && r.bounds.x > card.x)
                    .unwrap_or_else(|| panic!("missing {label}"));
                assert!(
                    r.bounds.y + r.bounds.height <= card.y + card.height,
                    "{label}"
                );
            }
        }
        let editor = app.editor.as_ref().unwrap();
        let button = app
            .form
            .ui
            .color_editor_parts(editor.colors[0])
            .unwrap()
            .button;
        click(&mut app, button);
        assert!(
            app.form
                .ui
                .color_popup_is_open(app.editor.as_ref().unwrap().colors[0])
        );
    }

    #[test]
    fn explicit_save_restore_preserves_latest_quotes_and_rejects_bad_drafts() {
        let dir = std::env::temp_dir().join(format!(
            "charts-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let path = dir.join("chart-indicators.json");
        let mut app = ChartsDemo::new(crate::generated_charts::window_definition(), false).unwrap();
        app.profile_path = Some(path.clone());
        app.update(SIZE, 1.).unwrap();
        command(&mut app, "ChartIndicators");
        command(&mut app, "ChartPause");
        let settings = app.form.find_name("ChartSettings").unwrap();
        click(&mut app, settings);
        let width = app.form.ui.runtime.bounds(app.chart).unwrap().width;
        assert!(width > 520. && width < 720., "chart width {width}");
        let e = app.editor.as_ref().unwrap();
        let rsi = e.checks[3];
        let first = e.periods[0];
        let color = e.colors[0];
        let sigma = e.deviations;
        click(&mut app, rsi);
        assert!(!app.form.ui.checked(rsi).unwrap());
        app.form.ui.set_editor_value(first, "0").unwrap();
        command(&mut app, "StudiesSave");
        assert!(!path.exists());
        assert_eq!(
            app.form.ui.chart_model(app.chart).unwrap().indicators(),
            Profile::default().studies()
        );
        assert_eq!(app.form.ui.document(first).unwrap().text(), "0");
        app.form.ui.set_editor_value(first, "9").unwrap();
        app.form.ui.set_editor_value(sigma, "1,25").unwrap();
        let orange = Srgba8::rgb(223, 145, 13);
        app.form.ui.set_color_value(color, Some(orange)).unwrap();
        command(&mut app, "StudiesApply");
        assert!(!path.exists());
        let active = app
            .form
            .ui
            .chart_model(app.chart)
            .unwrap()
            .indicators()
            .unwrap();
        assert_eq!(active.sma, Some(9));
        assert_eq!(active.rsi, None);
        assert_eq!(active.bollinger, Some((20, 1.25)));
        assert_eq!(app.profile.colors[0], Some(orange));
        assert_eq!(app.profile.colors[1], None);
        let chart = app
            .form
            .ui
            .chart_shared_geometry(app.chart)
            .unwrap()
            .unwrap();
        let d = chart.candle_plot().unwrap().dividers[1];
        let at = Point::new(d.bounds.x + 50., d.bounds.y + 3.);
        let last = Point::new(at.x, at.y + 25.);
        for event in [
            InputEvent::PointerDown {
                position: at,
                button: PointerButton::Primary,
                modifiers: Default::default(),
            },
            InputEvent::PointerMoved { position: last },
            InputEvent::PointerUp {
                position: last,
                button: PointerButton::Primary,
                modifiers: Default::default(),
            },
        ] {
            app.event(PlatformEvent::Input(event)).unwrap();
            app.update(SIZE, 1.).unwrap();
        }
        command(&mut app, "StudiesSave");
        let saved = Profile::load(&path).unwrap();
        assert_eq!(saved, app.profile);
        assert_ne!(saved.layout, Profile::default().layout);
        command(&mut app, "StudiesSave");
        command(&mut app, "StudiesReset");
        assert_eq!(app.profile, Profile::default());
        let due = app.quotes.as_ref().unwrap().deadline.unwrap();
        app.quote_tick(due).unwrap();
        let last = app.quotes.as_ref().unwrap().last();
        command(&mut app, "StudiesLoad");
        assert_eq!(app.profile, saved);
        assert_eq!(app.quotes.as_ref().unwrap().last(), last);
        let model = app.form.ui.chart_model(app.chart).unwrap();
        assert_eq!(model.panel_layout(), saved.layout);
        assert_eq!(model.indicators(), saved.studies());
        assert_eq!(model.indicator_colors(), saved.inks());
        std::fs::write(&path, b"{").unwrap();
        command(&mut app, "StudiesLoad");
        assert_eq!(app.profile, saved);
        assert_eq!(
            app.form.ui.chart_model(app.chart).unwrap().indicators(),
            saved.studies()
        );
        command(&mut app, "ChartOhlc");
        assert!(app.editor.is_some());
        assert_eq!(
            app.form.ui.chart_model(app.chart).unwrap().panel_layout(),
            saved.layout
        );
        app.form.ui.set_editor_value(first, "6").unwrap();
        command(&mut app, "StudiesClose");
        assert!(app.editor.is_none());
        assert_eq!(
            app.form.ui.chart_model(app.chart).unwrap().indicators(),
            saved.studies()
        );
        assert!(app.form.ui.runtime.bounds(app.chart).unwrap().width > 1000.);
        command(&mut app, "ChartIndicators");
        command(&mut app, "ChartIndicators");
        assert_eq!(
            app.form.ui.chart_model(app.chart).unwrap().indicators(),
            saved.studies()
        );
        command(&mut app, "ChartSettings");
        command(&mut app, "ChartLine");
        assert!(app.editor.is_none());
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
}
