use super::*;
use crate::composition_ui::error;
use crate::{composition_ui::*, *};
use rust_desktop_ui_core::*;
use std::{cell::RefCell, rc::Rc};

struct Tile {
    id: String,
    heading: WidgetId,
    control: WidgetId,
    source: Option<DataSourceHandle>,
    selected: Option<i64>,
    metric: Option<MetricContext>,
    automatic: Option<Vec<GridColumnArrangement>>,
    width: f32,
}
struct MetricContext {
    caption: WidgetId,
    share: WidgetId,
}
impl MetricContext {
    fn update(&self, ui: &mut Controls, shown: usize, total: usize) -> Result<(), ControlError> {
        ui.set_label(
            self.caption,
            format!("Записей в выборке · {shown} из {total}"),
        )?;
        let percent = if total == 0 {
            0.0
        } else {
            100.0 * shown as f64 / total as f64
        };
        ui.set_progress_value(self.share, percent)
    }
}
impl Tile {
    fn fit_columns(&mut self, ui: &mut Controls) -> Result<(), ControlError> {
        let Some(last) = &self.automatic else {
            return Ok(());
        };
        let Some(bounds) = ui.runtime.bounds(self.control) else {
            return Ok(());
        };
        if bounds.width <= 0. || (bounds.width - self.width).abs() < 1. {
            return Ok(());
        }
        self.width = bounds.width;
        // A manual resize, reorder or visibility change takes ownership of the layout.
        if ui.grid_arrangement(self.control).as_ref() != Some(last) {
            self.automatic = None;
            return Ok(());
        }
        let width = ((bounds.width - 22.) / last.len().max(1) as f32).clamp(160., 4096.);
        if last.iter().all(|c| (c.width - width).abs() < 0.5) {
            return Ok(());
        }
        let mut columns = last.clone();
        for column in &mut columns {
            column.width = width;
        }
        ui.arrange_grid_columns(self.control, columns)?;
        self.automatic = ui.grid_arrangement(self.control);
        ui.set_grid_selected_key(self.control, self.selected)
    }
}
fn metric_text(value: &CellValue) -> String {
    let CellValue::Integer(n) = value else {
        return value.display();
    };
    let digits = n.unsigned_abs().to_string();
    let mut result = String::new();
    if *n < 0 {
        result.push('−');
    }
    for (i, c) in digits.chars().enumerate() {
        if i != 0 && (digits.len() - i).is_multiple_of(3) {
            result.push('\u{202f}');
        }
        result.push(c);
    }
    result
}
pub struct Dashboard {
    pub root: WidgetId,
    /// Wrapping command strip. Hosts may append their own file or data actions.
    pub toolbar: WidgetId,
    pub status: WidgetId,
    pub title_editor: WidgetId,
    title_row: WidgetId,
    title_caption: WidgetId,
    loaded_title: String,
    session: DashboardSession,
    body: WidgetId,
    body_host: WidgetId,
    tiles: Vec<Tile>,
    actions: Vec<(WidgetId, &'static str)>,
    loaded: DashboardRevision,
    structure: String,
    designer: bool,
    selected: Option<String>,
}
impl Dashboard {
    pub fn mount(
        ui: &mut Controls,
        parent: WidgetId,
        session: DashboardSession,
        style: LayoutStyle,
    ) -> Result<Self, ControlError> {
        let root = frame(ui, parent, style)?;
        let result = (|| {
            let (toolbar, mut actions) = design_strip(
                ui,
                root,
                &[
                    ("Дизайнер", "mode"),
                    ("Сброс фильтров", "clear"),
                    ("Таблица", "add"),
                    ("Отменить", "undo"),
                    ("Повторить", "redo"),
                ],
            )?;
            let body_host = ui.transparent_panel(
                root,
                LayoutStyle {
                    kind: LayoutKind::Grid,
                    grid_columns: vec![GridTrack::Fr(1.0)],
                    grid_rows: vec![GridTrack::Auto, GridTrack::Fr(1.0)],
                    gap: 5.0,
                    ..cell(2, 1)
                },
            )?;
            let title_row = ui.panel(
                body_host,
                LayoutStyle {
                    kind: LayoutKind::Grid,
                    grid_columns: vec![
                        GridTrack::Px(172.),
                        GridTrack::Fr(1.),
                        GridTrack::Px(112.),
                        GridTrack::Px(90.),
                        GridTrack::Px(110.),
                        GridTrack::Px(86.),
                    ],
                    grid_rows: vec![GridTrack::Px(36.)],
                    padding: Edges::all(6.),
                    gap: 5.,
                    ..cell(1, 1)
                },
            )?;
            ui.set_surface(title_row, SurfaceKind::Card)?;
            let title_caption = ui.label(title_row, "Название", cell(1, 1))?;
            caption(ui, title_caption, true)?;
            let title_editor = ui.text_box(title_row, "Название плитки", "", cell(1, 2))?;
            for (n, (label, key)) in [
                ("Применить", "title"),
                ("Вернуть", "reset"),
                ("Сдвинуть", "move"),
                ("Удалить", "delete"),
            ]
            .into_iter()
            .enumerate()
            {
                let id = ui.button(title_row, label, None, cell(1, 3 + n as u16))?;
                ui.set_button_chrome(
                    id,
                    if key == "title" {
                        ButtonChrome::Primary
                    } else {
                        ButtonChrome::Flat
                    },
                )?;
                actions.push((id, key));
            }
            let (body, tiles) = build(ui, body_host, &session)?;
            let status = ui.label(
                root,
                "",
                LayoutStyle {
                    height: Length::Px(28.0),
                    ..cell(3, 1)
                },
            )?;
            let structure = structure(session.definition());
            let loaded = session.revision();
            caption(ui, status, false)?;
            let mut view = Self {
                root,
                toolbar,
                status,
                title_editor,
                title_row,
                title_caption,
                loaded_title: String::new(),
                session,
                body,
                body_host,
                tiles,
                actions,
                loaded,
                structure,
                designer: false,
                selected: None,
            };
            view.refresh(ui)?;
            Ok(view)
        })();
        if result.is_err() {
            let _ = ui.remove(root);
        }
        result
    }
    pub fn session(&self) -> &DashboardSession {
        &self.session
    }
    pub fn session_mut(&mut self) -> &mut DashboardSession {
        &mut self.session
    }
    pub fn set_designer(&mut self, value: bool) {
        self.designer = value;
    }
    pub fn is_designer(&self) -> bool {
        self.designer
    }
    pub fn widget(&self, id: &str) -> Option<WidgetId> {
        self.tiles.iter().find(|t| t.id == id).map(|t| t.control)
    }
    pub fn action_widget(&self, key: &str) -> Option<WidgetId> {
        self.actions
            .iter()
            .find_map(|&(id, action)| (key == action).then_some(id))
    }
    /// A file restore should not silently overwrite an uncommitted title.
    pub fn pending_title(&self, ui: &Controls) -> bool {
        self.selected.is_some()
            && ui
                .document(self.title_editor)
                .is_some_and(|d| d.composition().is_some() || d.text() != self.loaded_title)
    }
    pub fn input(&mut self, ui: &mut Controls, event: &InputEvent) -> Result<bool, ControlError> {
        if self.designer
            && self.selected.is_some()
            && ui.runtime.focused() == Some(self.title_editor)
            && let InputEvent::KeyDown { key, modifiers, .. } = event
            && !modifiers.alt
            && !modifiers.control
            && !modifiers.super_key
            && !modifiers.shift
            && ui
                .document(self.title_editor)
                .is_some_and(|d| d.composition().is_none())
        {
            let action = match key {
                Key::Enter => "title",
                Key::Escape => "reset",
                _ => return Ok(false),
            };
            return self.activate(ui, self.action_widget(action).unwrap());
        }
        Ok(false)
    }
    pub fn activate(&mut self, ui: &mut Controls, id: WidgetId) -> Result<bool, ControlError> {
        if let Some(tile) = self.tiles.iter().find(|t| t.heading == id) {
            if self.selected.as_ref() != Some(&tile.id) {
                if self.pending_title(ui) {
                    return Err(error("Примените или верните название плитки"));
                }
                self.selected = Some(tile.id.clone());
                self.loaded_title.clear();
                self.refresh(ui)?;
            }
            return Ok(true);
        }
        let Some(action) = self
            .actions
            .iter()
            .find_map(|(i, a)| (*i == id).then_some(*a))
        else {
            return Ok(false);
        };
        if matches!(action, "mode" | "delete" | "move" | "undo" | "redo" | "add")
            && self.designer
            && self.pending_title(ui)
        {
            return Err(error("Примените или верните название плитки"));
        }
        match action {
            "reset" if self.designer => {
                if ui
                    .document(self.title_editor)
                    .is_some_and(|d| d.composition().is_some())
                {
                    return Err(error("Завершите ввод текста"));
                }
                ui.set_editor_value(self.title_editor, &self.loaded_title)?;
            }
            "mode" => self.designer = !self.designer,
            "clear" => {
                self.session.clear_filters().map_err(error)?;
            }
            "undo" if self.designer => {
                self.session.undo().map_err(error)?;
            }
            "redo" if self.designer => {
                self.session.redo().map_err(error)?;
            }
            "add" if self.designer => {
                let mut d = self.session.definition.clone();
                let source = self
                    .session
                    .sources
                    .keys()
                    .next()
                    .ok_or_else(|| error("No data source"))?
                    .clone();
                let row = d
                    .items
                    .iter()
                    .map(|i| i.placement.row + i.placement.row_span)
                    .max()
                    .unwrap_or(0);
                let mut n = 1;
                while d.items.iter().any(|i| i.id == format!("grid-{n}")) {
                    n += 1;
                }
                d.items.push(DashboardItem {
                    id: format!("grid-{n}"),
                    title: "Новая таблица".into(),
                    source,
                    widget: DashboardWidget::Grid,
                    placement: DashboardPlacement {
                        row,
                        column: 0,
                        row_span: 1,
                        column_span: d.columns,
                    },
                    query: QueryRequest::default(),
                });
                self.session
                    .replace(self.session.revision(), d)
                    .map_err(error)?;
            }
            "delete" | "move" | "title" if self.designer => {
                let id = self
                    .selected
                    .as_ref()
                    .ok_or_else(|| error("Select a tile heading"))?;
                let mut d = self.session.definition.clone();
                let index = d
                    .items
                    .iter()
                    .position(|i| &i.id == id)
                    .ok_or_else(|| error("Selected widget was removed"))?;
                match action {
                    "delete" => {
                        d.items.remove(index);
                    }
                    "move" if d.items.len() > 1 => {
                        let other = (index + 1) % d.items.len();
                        let p = d.items[index].placement;
                        d.items[index].placement = d.items[other].placement;
                        d.items[other].placement = p;
                    }
                    "title" => {
                        if ui
                            .document(self.title_editor)
                            .unwrap()
                            .composition()
                            .is_some()
                        {
                            return Err(error("Finish text composition"));
                        }
                        let title = ui.document(self.title_editor).unwrap().text().trim();
                        if title == self.loaded_title {
                            ui.set_editor_value(self.title_editor, &self.loaded_title)?;
                            return Ok(true);
                        }
                        d.items[index].title = title.into();
                    }
                    _ => {}
                }
                self.session
                    .replace(self.session.revision(), d)
                    .map_err(error)?;
            }
            _ => {}
        }
        self.refresh(ui)?;
        Ok(true)
    }
    /// Call after dispatch and before refreshing. Rendering does not generate events.
    pub fn selection_changed(&mut self, ui: &Controls) -> Result<bool, ControlError> {
        let mut changes = Vec::new();
        for tile in &mut self.tiles {
            let item = self
                .session
                .definition
                .items
                .iter()
                .find(|i| i.id == tile.id)
                .unwrap();
            let selected = match item.widget {
                DashboardWidget::Chart { .. } => ui
                    .chart_model(tile.control)
                    .and_then(|m| m.selected().map(|s| s.point)),
                DashboardWidget::Grid => ui.grid_selected_key(tile.control),
                _ => None,
            };
            if selected == tile.selected {
                continue;
            }
            tile.selected = selected;
            let table = &self.session.sources[&item.source];
            let field = match &item.widget {
                DashboardWidget::Chart { x, .. } => x.as_str(),
                _ => table.schema().fields()[0].name.as_str(),
            };
            let filter = selected
                .and_then(|key| table.row(key))
                .map(|row| DashboardFilter {
                    field: field.into(),
                    values: vec![row.values[table.schema().field_index(field).unwrap()].clone()],
                });
            changes.push((tile.id.clone(), filter));
        }
        let changed = !changes.is_empty();
        for (id, filter) in changes {
            self.session
                .set_filter(self.session.revision(), &id, filter)
                .map_err(error)?;
        }
        Ok(changed)
    }
    pub fn refresh(&mut self, ui: &mut Controls) -> Result<(), ControlError> {
        let next_structure = structure(self.session.definition());
        if self.structure != next_structure {
            let (body, tiles) = build(ui, self.body_host, &self.session)?;
            ui.remove(self.body)?;
            self.body = body;
            self.tiles = tiles;
            if self
                .selected
                .as_ref()
                .is_some_and(|id| self.widget(id).is_none())
            {
                self.selected = None;
                self.loaded_title.clear();
                ui.set_editor_value(self.title_editor, "")?;
            }
            self.structure = next_structure;
            self.loaded = self.session.revision();
        } else if self.loaded != self.session.revision() {
            for tile in &mut self.tiles {
                let result = &self.session.results[&tile.id];
                let item = self
                    .session
                    .definition
                    .items
                    .iter()
                    .find(|i| i.id == tile.id)
                    .unwrap();
                ui.set_label(tile.heading, item.title.clone())?;
                if !self.session.filters.contains_key(&tile.id) {
                    tile.selected = None;
                }
                if let Some(metric) = &tile.metric {
                    metric.update(
                        ui,
                        result.rows.len(),
                        self.session.sources[&item.source].rows().len(),
                    )?;
                }
                if let Some(source) = &tile.source {
                    source
                        .borrow_mut()
                        .replace_adapter(
                            CollectionAdapter::new(result.table.clone()),
                            DataQuery::default(),
                        )
                        .map_err(error)?;
                    // Refreshing the source is not a new user selection.
                    ui.set_grid_selected_key(
                        tile.control,
                        tile.selected.filter(|k| result.rows.contains(k)),
                    )?;
                    tile.selected = ui.grid_selected_key(tile.control);
                }
                match &item.widget {
                    DashboardWidget::Chart { x, y } => {
                        let mut model = chart(result, item, x, y)?;
                        if let Some(key) = tile.selected.filter(|k| result.rows.contains(k)) {
                            model
                                .select(Some(ChartPointKey {
                                    series: 1,
                                    point: key,
                                }))
                                .map_err(error)?;
                        }
                        ui.set_chart_model(tile.control, model)?;
                        tile.selected = ui
                            .chart_model(tile.control)
                            .unwrap()
                            .selected()
                            .map(|s| s.point);
                    }
                    DashboardWidget::Metric { aggregate } => {
                        ui.set_label(tile.control, metric_text(&result.totals[*aggregate]))?
                    }
                    _ => {}
                }
            }
            self.loaded = self.session.revision();
        }
        if let Some(item) = self
            .session
            .definition
            .items
            .iter()
            .find(|item| Some(&item.id) == self.selected.as_ref())
        {
            if item.title != self.loaded_title {
                ui.set_editor_value(self.title_editor, &item.title)?;
                self.loaded_title.clone_from(&item.title);
            }
            let kind = match item.widget {
                DashboardWidget::Chart { .. } => "Диаграмма",
                DashboardWidget::Grid => "Таблица",
                DashboardWidget::Metric { .. } => "Показатель",
                DashboardWidget::Missing { .. } => "Плитка",
            };
            ui.set_label(
                self.title_caption,
                format!(
                    "{} · {}×{}",
                    kind, item.placement.column_span, item.placement.row_span
                ),
            )?;
        }
        let mut status = format!(
            "{}   ·   Плиток {}",
            self.session.definition.title,
            self.tiles.len()
        );
        if self.session.filters.is_empty() {
            status.push_str(if self.designer && self.selected.is_some() {
                "   ·   Enter — применить название   ·   Esc — вернуть"
            } else if self.designer {
                "   ·   Для настройки выберите заголовок плитки"
            } else {
                "   ·   Выберите точку или строку для фильтрации"
            });
        } else {
            for (key, f) in &self.session.filters {
                let Some(item) = self.session.definition.items.iter().find(|i| i.id == *key) else {
                    continue;
                };
                let title = self.session.sources[&item.source]
                    .schema()
                    .field(&f.field)
                    .map_or(&f.field, |field| &field.title);
                let value = match f.values.as_slice() {
                    [v] => v.display().chars().take(48).collect(),
                    values => format!("значений {}", values.len()),
                };
                status.push_str(&format!("   ·   {title} = {value}"));
            }
        }
        ui.set_label(self.status, status)?;
        for &(id, action) in &self.actions {
            let enabled = match action {
                "mode" => {
                    let symbol = if self.designer {
                        IconSymbol::Eye
                    } else {
                        IconSymbol::Edit
                    };
                    if ui.button_icon(id).map(|icon| icon.symbol) != Some(symbol) {
                        ui.set_button_icon(id, Some(ButtonIcon::new(symbol)))?;
                    }
                    ui.set_label(
                        id,
                        if self.designer {
                            "Просмотр"
                        } else {
                            "Дизайнер"
                        },
                    )?;
                    true
                }
                "clear" => !self.session.filters.is_empty(),
                "undo" => self.designer && !self.session.undo.is_empty(),
                "redo" => self.designer && !self.session.redo.is_empty(),
                "move" => self.designer && self.selected.is_some() && self.tiles.len() > 1,
                "delete" | "title" | "reset" => self.designer && self.selected.is_some(),
                _ => self.designer,
            };
            if !matches!(action, "mode" | "clear") {
                show_part(
                    ui,
                    id,
                    self.designer
                        && (!matches!(action, "title" | "reset" | "move" | "delete")
                            || self.selected.is_some()),
                )?;
            }
            if ui.is_enabled(id) != enabled {
                ui.set_enabled(id, enabled)?;
            }
        }
        let edit = self.designer && self.selected.is_some();
        show_part(ui, self.title_row, edit)?;
        show_part(ui, self.title_editor, edit)?;
        if ui.is_enabled(self.title_editor) != edit {
            ui.set_enabled(self.title_editor, edit)?;
        }
        for tile in &mut self.tiles {
            let active = self.designer && self.selected.as_ref() == Some(&tile.id);
            ui.set_button_chrome(
                tile.heading,
                if active {
                    ButtonChrome::Primary
                } else {
                    ButtonChrome::Flat
                },
            )?;
            tile.fit_columns(ui)?;
        }
        Ok(())
    }
}
fn structure(d: &DashboardDefinition) -> String {
    format!(
        "{}:{:?}",
        d.columns,
        d.items
            .iter()
            .map(|i| (&i.id, &i.source, &i.widget, i.placement))
            .collect::<Vec<_>>()
    )
}
fn chart(
    r: &DashboardResult,
    i: &DashboardItem,
    x: &str,
    y: &str,
) -> Result<ChartModel, ControlError> {
    let title = |key: &str| {
        r.table
            .schema()
            .fields()
            .iter()
            .find(|f| f.name == key && !f.title.is_empty())
            .map_or_else(|| key.to_owned(), |f| f.title.clone())
    };
    ChartModel::new(
        vec![ChartSeries::from_table(&r.table, 1, &i.title, x, y).map_err(error)?],
        ChartSettings {
            view: ChartView::Bar,
            x_title: title(x),
            y_title: title(y),
            legend: false,
            ..Default::default()
        },
    )
    .map_err(error)
}
fn build(
    ui: &mut Controls,
    parent: WidgetId,
    session: &DashboardSession,
) -> Result<(WidgetId, Vec<Tile>), ControlError> {
    let d = session.definition();
    let rows = d
        .items
        .iter()
        .map(|i| i.placement.row + i.placement.row_span)
        .max()
        .unwrap_or(1);
    // The title belongs to the tile. A chart without a legend needs 240 DIP.
    let row_height = 320.0;
    let extent =
        (rows as f32 * row_height + (rows.saturating_sub(1)) as f32 * 10.0).max(row_height);
    let scroll = ui.scroll_view(parent, cell(2, 1), extent)?;
    let mut tracks = vec![GridTrack::Px(row_height); rows];
    // Use spare vertical space for records when the last row contains a table.
    // The minimum extent still provides full tiles in a short scroll viewport.
    if d.items.iter().any(|item| {
        matches!(item.widget, DashboardWidget::Grid)
            && item.placement.row + item.placement.row_span == rows
    }) {
        tracks[rows - 1] = GridTrack::Fr(1.);
    }
    let body = scroll.viewport;
    ui.set_surface(body, SurfaceKind::Transparent)?;
    ui.set_surface(scroll.content, SurfaceKind::Transparent)?;
    ui.runtime.apply(Mutation::SetStyle {
        node: scroll.content,
        style: LayoutStyle {
            kind: LayoutKind::Grid,
            grid_columns: vec![GridTrack::Fr(1.0); d.columns],
            grid_rows: tracks,
            height: Length::Percent(1.),
            min_size: Size::new(0., extent),
            width: Length::Percent(1.0),
            gap: 10.0,
            ..Default::default()
        },
    })?;
    let result = (|| {
        let mut tiles = Vec::new();
        for item in &d.items {
            let p = item.placement;
            let r = &session.results[&item.id];
            let mut tracks = vec![GridTrack::Auto, GridTrack::Fr(1.0)];
            if matches!(item.widget, DashboardWidget::Metric { .. }) {
                tracks.extend([GridTrack::Px(32.), GridTrack::Px(24.)]);
            }
            let tile = ui.panel(
                scroll.content,
                LayoutStyle {
                    kind: LayoutKind::Grid,
                    grid_columns: vec![GridTrack::Fr(1.0)],
                    grid_rows: tracks,
                    padding: if matches!(item.widget, DashboardWidget::Metric { .. }) {
                        Edges {
                            left: 26.,
                            right: 26.,
                            ..Edges::all(10.)
                        }
                    } else {
                        Edges::all(10.)
                    },
                    gap: 5.,
                    grid_row: GridPlacement {
                        start: Some((p.row + 1) as u16),
                        span: p.row_span as u16,
                    },
                    grid_column: GridPlacement {
                        start: Some((p.column + 1) as u16),
                        span: p.column_span as u16,
                    },
                    ..Default::default()
                },
            )?;
            ui.set_surface(tile, SurfaceKind::Card)?;
            let heading = ui.button(tile, &item.title, None, cell(1, 1))?;
            let icon = match item.widget {
                DashboardWidget::Metric { .. } => IconSymbol::Calculator,
                DashboardWidget::Grid => IconSymbol::FlatList,
                DashboardWidget::Chart { .. } => IconSymbol::GroupedList,
                DashboardWidget::Missing { .. } => IconSymbol::MoreHorizontal,
            };
            ui.set_button_icon(heading, Some(ButtonIcon::new(icon)))?;
            let mut metric = None;
            let mut source = None;
            let control = match &item.widget {
                DashboardWidget::Chart { x, y } => ui.chart(
                    tile,
                    chart(r, item, x, y)?,
                    LayoutStyle {
                        width: Length::Percent(1.0),
                        height: Length::Percent(1.0),
                        ..cell(2, 1)
                    },
                )?,
                DashboardWidget::Grid => {
                    let s = Rc::new(RefCell::new(
                        DataSource::new(CollectionAdapter::new(r.table.clone())).map_err(error)?,
                    ));
                    let id = ui.grid_control(
                        tile,
                        s.clone(),
                        GridControlSettings {
                            is_read_only: true,
                            ..Default::default()
                        },
                        LayoutStyle {
                            width: Length::Percent(1.0),
                            height: Length::Percent(1.0),
                            ..cell(2, 1)
                        },
                    )?;
                    source = Some(s);
                    id
                }
                DashboardWidget::Metric { aggregate } => {
                    let id = ui.label(
                        tile,
                        metric_text(&r.totals[*aggregate]),
                        LayoutStyle {
                            height: Length::Px(64.),
                            vertical_alignment: Some(Align::Center),
                            ..cell(2, 1)
                        },
                    )?;
                    ui.set_text_display(
                        id,
                        TextDisplaySettings {
                            trimming: TextTrimming::CharacterEllipsis,
                            max_lines: Some(1),
                        },
                    )?;
                    let caption = ui.label(tile, "", LayoutStyle { ..cell(3, 1) })?;
                    ui.set_text_style(
                        caption,
                        TextStyle {
                            tone: TextTone::Secondary,
                            ..Default::default()
                        },
                    )?;
                    let share = ui.progress_bar(
                        tile,
                        ProgressBarSettings::default(),
                        LayoutStyle {
                            height: Length::Px(12.),
                            width: Length::Percent(1.0),
                            ..cell(4, 1)
                        },
                    )?;
                    ui.set_automation_name(share, "Доля записей в выборке")?;
                    let context = MetricContext { caption, share };
                    context.update(ui, r.rows.len(), session.sources[&item.source].rows().len())?;
                    metric = Some(context);
                    ui.set_text_style(
                        id,
                        TextStyle {
                            font_size: Some(40.0),
                            font_weight: Some(600),
                            wrap: false,
                            ..Default::default()
                        },
                    )?;
                    id
                }
                DashboardWidget::Missing { .. } => {
                    ui.label(tile, r.diagnostic.clone().unwrap_or_default(), cell(2, 1))?
                }
            };
            tiles.push(Tile {
                id: item.id.clone(),
                heading,
                control,
                metric,
                automatic: ui.grid_arrangement(control),
                width: 0.,
                source,
                selected: None,
            });
        }
        Ok((body, tiles))
    })();
    if result.is_err() {
        let _ = ui.remove(body);
    }
    result
}
