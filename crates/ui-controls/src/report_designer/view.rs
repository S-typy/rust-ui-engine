use super::*;
use crate::composition_ui::{error, show_part as visible};
use crate::page_viewer::PageViewer;
use crate::{ControlError, Controls, composition_ui::*};

pub struct ReportDesigner {
    pub root: WidgetId,
    pub canvas: WidgetId,
    pub status: WidgetId,
    pub properties: [WidgetId; 5],
    pub toolbar: WidgetId,
    body: WidgetId,
    sections: WidgetId,
    section_buttons: Vec<(ReportBandKind, WidgetId)>,
    editor: WidgetId,
    heading: WidgetId,
    field_labels: Vec<WidgetId>,
    bands: Vec<(ReportBandKind, Rect)>,
    grid_visible: bool,
    viewer: Option<(ReportRevision, PageViewer)>,
    settings_host: crate::ScrollViewer,
    inspector: Option<super::inspector::Inspector>,
    items: Vec<(ReportSelection, WidgetId)>,
    session: ReportDesignerSession,
    actions: Vec<(WidgetId, &'static str)>,
    band: ReportBandKind,
    preview: bool,
    scale: f32,
    geometry: Vec<(ReportSelection, Rect)>,
    loaded: Option<(ReportRevision, Option<ReportSelection>)>,
    drag: Option<(ReportRevision, Point, Rect, bool)>,
    drag_position: Option<Point>,
    last_bounds: Option<Rect>,
}
impl ReportDesigner {
    pub fn mount(
        ui: &mut Controls,
        parent: WidgetId,
        session: ReportDesignerSession,
        style: LayoutStyle,
    ) -> Result<Self, ControlError> {
        let root = frame(ui, parent, style)?;
        let result = (|| {
            let (toolbar, actions) = design_strip(
                ui,
                root,
                &[
                    ("Просмотр", "preview"),
                    ("Текст", "text"),
                    ("Прямоугольник", "rectangle"),
                    ("Изображение", "image"),
                    ("Секция", "band"),
                    ("Следующий", "next"),
                    ("Удалить", "delete"),
                    ("Отменить", "undo"),
                    ("Повторить", "redo"),
                    ("Сетка", "grid"),
                    ("Настройки", "settings"),
                    ("Применить настройки", "settings_apply"),
                    ("Отмена настроек", "settings_cancel"),
                ],
            )?;
            let body = ui.transparent_panel(
                root,
                LayoutStyle {
                    kind: LayoutKind::Grid,
                    grid_columns: vec![GridTrack::Fr(1.0), GridTrack::Px(280.0)],
                    grid_rows: vec![GridTrack::Fr(1.0)],
                    gap: 8.0,
                    ..cell(2, 1)
                },
            )?;
            let canvas = ui.button(
                body,
                "",
                None,
                LayoutStyle {
                    kind: LayoutKind::Overlay,
                    padding: Edges::all(0.0),
                    height: Length::Percent(1.0),
                    width: Length::Percent(1.0),
                    ..cell(1, 1)
                },
            )?;
            ui.set_automation_name(
                canvas,
                "Макет отчёта. Стрелки перемещают элемент, Shift со стрелками меняет размер",
            )?;
            let side = ui.scroll_view(body, cell(1, 2), 344.)?;
            ui.set_surface(side.viewport, crate::SurfaceKind::Card)?;
            ui.set_surface(side.content, crate::SurfaceKind::Transparent)?;
            let sections = ui.transparent_panel(
                side.content,
                LayoutStyle {
                    kind: LayoutKind::Stack(Axis::Vertical),
                    height: Length::Px(330.),
                    width: Length::Percent(1.),
                    padding: Edges::all(6.),
                    gap: 4.,
                    ..Default::default()
                },
            )?;
            let title = ui.label(
                sections,
                "Секции отчёта",
                LayoutStyle {
                    height: Length::Px(34.),
                    ..Default::default()
                },
            )?;
            caption(ui, title, true)?;
            let mut section_buttons = Vec::new();
            for band in ReportBandKind::ALL {
                let btn = ui.button(
                    sections,
                    band.title(),
                    None,
                    LayoutStyle {
                        height: Length::Px(36.),
                        width: Length::Percent(1.),
                        ..Default::default()
                    },
                )?;
                section_buttons.push((band, btn));
            }
            let editor = ui.transparent_panel(
                side.content,
                LayoutStyle {
                    kind: LayoutKind::Grid,
                    grid_columns: vec![GridTrack::Fr(1.0); 2],
                    grid_rows: [32., 21., 38., 21., 38., 21., 38., 38.]
                        .map(GridTrack::Px)
                        .to_vec(),
                    height: Length::Px(320.),
                    width: Length::Percent(1.),
                    padding: Edges::all(6.),
                    gap: 6.,
                    ..Default::default()
                },
            )?;
            let mut span = cell(1, 1);
            span.grid_column.span = 2;
            let heading = ui.label(editor, "Свойства элемента", span)?;
            caption(ui, heading, true)?;
            let mut properties = Vec::new();
            let mut field_labels = Vec::new();
            for (n, title) in ["X", "Y", "Ширина", "Высота", "Текст или =выражение"]
                .into_iter()
                .enumerate()
            {
                let mut style = cell(2 + 2 * (n as u16 / 2), 1 + n as u16 % 2);
                if n == 4 {
                    style.grid_column.span = 2;
                }
                let label = ui.label(editor, title, style.clone())?;
                caption(ui, label, false)?;
                field_labels.push(label);
                style.grid_row.start = style.grid_row.start.map(|row| row + 1);
                properties.push(ui.text_box(editor, title, "", style)?);
            }
            let apply = ui.button(editor, "Применить", None, cell(8, 1))?;
            ui.set_button_chrome(apply, crate::ButtonChrome::Primary)?;
            let cancel = ui.button(editor, "Вернуть", None, cell(8, 2))?;
            visible(ui, editor, false)?;
            let status = ui.label(
                root,
                "",
                LayoutStyle {
                    height: Length::Px(30.0),
                    ..cell(3, 1)
                },
            )?;
            let settings_host = ui.scroll_view(
                root,
                LayoutStyle {
                    height: Length::Percent(1.0),
                    ..cell(2, 1)
                },
                4000.0,
            )?;
            ui.configure_scroll_view(
                settings_host.viewport,
                crate::ScrollSettings {
                    horizontal: crate::ScrollBarVisibility::Auto,
                    vertical: crate::ScrollBarVisibility::Auto,
                },
            )?;
            visible(ui, settings_host.viewport, false)?;
            caption(ui, status, false)?;
            let mut actions = actions;
            actions.extend([(apply, "apply"), (cancel, "cancel")]);
            Ok(Self {
                root,
                canvas,
                status,
                properties: properties.try_into().unwrap(),
                body,
                settings_host,
                inspector: None,
                items: Vec::new(),
                session,
                actions,
                band: ReportBandKind::Detail,
                preview: false,
                toolbar,
                editor,
                sections,
                heading,
                field_labels,
                section_buttons,
                bands: Vec::new(),
                grid_visible: true,
                viewer: None,
                scale: 1.0,
                geometry: Vec::new(),
                loaded: None,
                drag: None,
                drag_position: None,
                last_bounds: None,
            })
        })();
        if result.is_err() {
            let _ = ui.remove(root);
        }
        result
    }
    pub fn session(&self) -> &ReportDesignerSession {
        &self.session
    }
    pub fn session_mut(&mut self) -> &mut ReportDesignerSession {
        &mut self.session
    }
    pub fn is_preview(&self) -> bool {
        self.preview
    }
    pub fn set_preview(&mut self, value: bool) {
        self.preview = value;
        self.drag = None;
        self.drag_position = None;
    }
    pub fn preview_viewer(&self) -> Option<&PageViewer> {
        self.viewer
            .as_ref()
            .filter(|(rev, _)| self.preview && *rev == self.session.revision())
            .map(|(_, v)| v)
    }
    /// Synchronize the active surface before measuring the host.
    pub fn prepare_layout(&mut self, ui: &mut Controls) -> Result<(), ControlError> {
        let settings = self.inspector.is_some();
        let preview = self.preview && !settings;
        if preview {
            self.cancel_interaction(ui)?;
        }
        if self
            .viewer
            .as_ref()
            .is_some_and(|(rev, _)| !preview || *rev != self.session.revision())
            && let Some((_, old)) = self.viewer.take()
        {
            ui.remove(old.parts.root)?;
        }
        if preview && self.viewer.is_none() {
            let viewer = PageViewer::print_preview(
                ui,
                self.root,
                self.session.preview().document.clone(),
                LayoutStyle {
                    height: Length::Percent(1.),
                    width: Length::Percent(1.),
                    ..cell(2, 1)
                },
            )?;
            self.viewer = Some((self.session.revision(), viewer));
        }
        visible(ui, self.body, !preview && !settings)?;
        visible(ui, self.status, !preview && !settings)?;
        for &(id, key) in &self.actions {
            let show = match key {
                "settings_apply" | "settings_cancel" => settings,
                "preview" => !settings,
                _ => !preview && !settings,
            };
            visible(ui, id, show)?;
            if key == "grid" {
                ui.set_button_chrome(
                    id,
                    if self.grid_visible {
                        crate::ButtonChrome::Standard
                    } else {
                        crate::ButtonChrome::Flat
                    },
                )?;
            }
            if key == "preview" {
                ui.set_label(
                    id,
                    if preview {
                        "Конструктор"
                    } else {
                        "Просмотр"
                    },
                )?;
                ui.set_button_icon(
                    id,
                    Some(crate::ButtonIcon::new(if preview {
                        crate::IconSymbol::Edit
                    } else {
                        crate::IconSymbol::Eye
                    })),
                )?;
            }
        }
        Ok(())
    }
    pub fn item_widgets(&self) -> &[(ReportSelection, WidgetId)] {
        &self.items
    }
    pub fn property_grid(&self) -> Option<&crate::PropertyGrid> {
        self.inspector.as_ref().map(|i| &i.grid)
    }
    pub fn property_grid_mut(&mut self) -> Option<&mut crate::PropertyGrid> {
        self.inspector.as_mut().map(|i| &mut i.grid)
    }
    pub fn action_widget(&self, action: &str) -> Option<WidgetId> {
        self.actions
            .iter()
            .find_map(|(id, a)| (*a == action).then_some(*id))
    }
    /// Consume PropertyGrid actions before draining the host's generic activations.
    pub fn process(&mut self, ui: &mut Controls) -> Result<(), ControlError> {
        if let Some(i) = &mut self.inspector {
            i.grid.update(ui)?;
            i.grid.take_changes();
        }
        Ok(())
    }
    pub fn cancel_interaction(&mut self, ui: &mut Controls) -> Result<(), ControlError> {
        self.drag = None;
        self.drag_position = None;
        if ui.runtime.captured() == Some(self.canvas) {
            ui.runtime.apply(Mutation::CapturePointer(None))?;
        }
        Ok(())
    }
    fn close_settings(&mut self, ui: &mut Controls) -> Result<(), ControlError> {
        if let Some(i) = self.inspector.take() {
            ui.remove(i.grid.container)?;
        }
        visible(ui, self.settings_host.viewport, false)?;
        visible(ui, self.body, true)?;
        ui.perform_action(self.canvas, crate::SemanticAction::Focus, None)
    }
    fn selected(&self) -> Option<&ReportItem> {
        let s = self.session.selection()?;
        s.band.band(self.session.definition()).items.get(s.item)
    }
    fn load_properties(&mut self, ui: &mut Controls) -> Result<(), ControlError> {
        let key = (self.session.revision(), self.session.selection());
        if self.loaded == Some(key) {
            return Ok(());
        }
        let selected = self.selected().is_some();
        visible(ui, self.sections, !selected)?;
        visible(ui, self.editor, selected)?;
        if let Some(s) = self.session.selection() {
            self.band = s.band;
            let kind = match self.selected() {
                Some(ReportItem::Rectangle { .. }) => "Прямоугольник",
                Some(ReportItem::Image { .. }) => "Изображение",
                _ => "Текст",
            };
            ui.set_label(self.heading, format!("{} · {}", kind, s.item + 1))?;
            let is_text = matches!(self.selected(), Some(ReportItem::Text { .. }));
            ui.set_label(
                self.field_labels[3],
                if is_text {
                    "Кегль"
                } else {
                    "Высота"
                },
            )?;
            visible(ui, self.field_labels[4], is_text)?;
            visible(ui, self.properties[4], is_text)?;
        } else {
            for &(band, id) in &self.section_buttons {
                let count = band.band(self.session.definition()).items.len();
                ui.set_label(id, format!("{}  ·  {}", band.title(), count))?;
                ui.set_button_chrome(
                    id,
                    if band == self.band {
                        crate::ButtonChrome::Primary
                    } else {
                        crate::ButtonChrome::Flat
                    },
                )?;
            }
        }
        let values = match self.selected() {
            Some(ReportItem::Text {
                x,
                y,
                width,
                font_size,
                value,
                ..
            }) => vec![
                x.to_string(),
                y.to_string(),
                width.to_string(),
                font_size.to_string(),
                match value {
                    ReportValue::Literal(s) if s.starts_with(['=', '@', '#', '\'']) => {
                        format!("'{s}")
                    }
                    ReportValue::Literal(s) => s.clone(),
                    ReportValue::Expression(e) => {
                        format!("={}", format_expression_text(e).map_err(error)?)
                    }
                    ReportValue::Parameter(p) => format!("@{p}"),
                    v => format!("#{v:?}"),
                },
            ],
            Some(ReportItem::Rectangle { bounds, .. } | ReportItem::Image { bounds, .. }) => vec![
                bounds.x.to_string(),
                bounds.y.to_string(),
                bounds.width.to_string(),
                bounds.height.to_string(),
                String::new(),
            ],
            None => vec![String::new(); 5],
        };
        for (id, value) in self.properties.into_iter().zip(values) {
            ui.set_editor_value(id, &value)?;
        }
        self.loaded = Some(key);
        Ok(())
    }
    fn apply_properties(&mut self, ui: &Controls) -> Result<(), ControlError> {
        let Some(mut item) = self.selected().cloned() else {
            return Err(error("Select an item"));
        };
        if self
            .properties
            .iter()
            .any(|id| ui.document(*id).is_some_and(|d| d.composition().is_some()))
        {
            return Err(error("Finish text composition"));
        }
        let values = self
            .properties
            .iter()
            .map(|id| ui.document(*id).unwrap().text().to_owned())
            .collect::<Vec<_>>();
        let numbers = values[..4]
            .iter()
            .map(|s| s.parse::<f32>().map_err(error))
            .collect::<Result<Vec<_>, _>>()?;
        match &mut item {
            ReportItem::Text {
                x,
                y,
                width,
                font_size,
                value,
                ..
            } => {
                *x = numbers[0];
                *y = numbers[1];
                *width = numbers[2];
                *font_size = numbers[3];
                let preserve = !matches!(
                    value,
                    ReportValue::Literal(_)
                        | ReportValue::Expression(_)
                        | ReportValue::Parameter(_)
                ) && values[4] == format!("#{value:?}");
                if preserve {
                    // The opaque display of a total/page/group value is unchanged.
                } else if let Some(literal) = values[4].strip_prefix('\'') {
                    *value = ReportValue::Literal(literal.into());
                } else if let Some(e) = values[4].strip_prefix('=') {
                    *value = ReportValue::Expression(
                        parse_expression_text(self.session.table().schema(), e).map_err(error)?,
                    );
                } else if let Some(p) = values[4].strip_prefix('@') {
                    *value = ReportValue::Parameter(p.into());
                } else {
                    *value = ReportValue::Literal(values[4].clone());
                }
            }
            ReportItem::Rectangle { bounds, .. } | ReportItem::Image { bounds, .. } => {
                *bounds = Rect::new(numbers[0], numbers[1], numbers[2], numbers[3])
            }
        }
        self.session.replace_selected(item).map_err(error)
    }
    pub fn activate(&mut self, ui: &mut Controls, id: WidgetId) -> Result<bool, ControlError> {
        if self.inspector.is_some()
            && !["settings_cancel", "settings_apply"]
                .iter()
                .any(|key| self.action_widget(key) == Some(id))
        {
            return Ok(false);
        }
        if !self.preview
            && self.inspector.is_none()
            && self.properties.iter().any(|id| {
                ui.document(*id)
                    .is_some_and(|doc| doc.composition().is_some())
            })
            && (self.actions.iter().any(|(btn, _)| *btn == id)
                || self.items.iter().any(|(_, btn)| *btn == id))
        {
            return Err(error("Завершите ввод текста"));
        }
        if self.preview && self.inspector.is_none() && self.action_widget("preview") != Some(id) {
            return match self.viewer.as_mut() {
                Some((_, v)) => v.activate(ui, id),
                None => Ok(false),
            };
        }
        if let Some(&(band, _)) = self.section_buttons.iter().find(|(_, btn)| *btn == id) {
            self.select_band(ui, band)?;
            return Ok(true);
        }
        if let Some(selection) = self
            .items
            .iter()
            .find_map(|(s, w)| (*w == id).then_some(*s))
        {
            self.session.select(Some(selection)).map_err(error)?;
            self.band = selection.band;
            self.load_properties(ui)?;
            return Ok(true);
        }
        let Some(action) = self
            .actions
            .iter()
            .find_map(|(i, a)| (*i == id).then_some(*a))
        else {
            return Ok(id == self.canvas);
        };
        match action {
            "settings" => {
                self.cancel_interaction(ui)?;
                if self.inspector.is_none() {
                    self.inspector = Some(super::inspector::Inspector::mount(
                        ui,
                        self.settings_host.content,
                        &self.session,
                    )?);
                    visible(ui, self.body, false)?;
                    visible(ui, self.settings_host.viewport, true)?;
                }
            }
            "settings_apply" => {
                if let Some(i) = &mut self.inspector {
                    i.apply(ui, &mut self.session)?;
                }
                self.close_settings(ui)?;
            }
            "settings_cancel" => self.close_settings(ui)?,
            "text" => self
                .session
                .add(
                    self.band,
                    ReportItem::Text {
                        x: 8.0,
                        y: 0.0,
                        width: 180.0,
                        font_size: 14.0,
                        bold: false,
                        color: Color::rgb(30, 35, 42),
                        value: ReportValue::Literal("Новый текст".into()),
                    },
                )
                .map_err(error)?,
            "rectangle" => self
                .session
                .add(
                    self.band,
                    ReportItem::Rectangle {
                        bounds: Rect::new(8.0, 0.0, 120.0, 20.0),
                        color: Color::rgb(118, 180, 225),
                    },
                )
                .map_err(error)?,
            "image" => self
                .session
                .add(
                    self.band,
                    ReportItem::Image {
                        bounds: Rect::new(8.0, 0.0, 24.0, 24.0),
                        bitmap: Bitmap::new_rgba8(
                            2,
                            2,
                            vec![
                                0, 100, 200, 255, 20, 140, 230, 255, 20, 140, 230, 255, 0, 100,
                                200, 255,
                            ],
                        )
                        .map_err(error)?,
                    },
                )
                .map_err(error)?,
            "band" => {
                let n = ReportBandKind::ALL
                    .iter()
                    .position(|b| *b == self.band)
                    .unwrap();
                self.select_band(ui, ReportBandKind::ALL[(n + 1) % ReportBandKind::ALL.len()])?;
            }
            "next" => {
                let all = ReportBandKind::ALL
                    .into_iter()
                    .flat_map(|band| {
                        (0..band.band(self.session.definition()).items.len())
                            .map(move |item| ReportSelection { band, item })
                    })
                    .collect::<Vec<_>>();
                let n = all
                    .iter()
                    .position(|s| Some(*s) == self.session.selection())
                    .map_or(0, |n| (n + 1) % all.len().max(1));
                self.session.select(all.get(n).copied()).map_err(error)?;
            }
            "delete" => self.session.delete_selected().map_err(error)?,
            "undo" => {
                self.session.undo().map_err(error)?;
            }
            "redo" => {
                self.session.redo().map_err(error)?;
            }
            "grid" => self.grid_visible = !self.grid_visible,
            "preview" => {
                self.cancel_interaction(ui)?;
                self.set_preview(!self.preview);
                self.prepare_layout(ui)?;
            }
            "apply" => {
                self.apply_properties(ui)?;
                ui.perform_action(self.canvas, crate::SemanticAction::Focus, None)?;
            }
            "cancel" => {
                self.loaded = None;
                ui.perform_action(self.canvas, crate::SemanticAction::Focus, None)?;
            }
            _ => {}
        }
        if !self.preview && self.inspector.is_none() {
            self.load_properties(ui)?;
        }
        Ok(true)
    }
    fn select_band(&mut self, ui: &mut Controls, band: ReportBandKind) -> Result<(), ControlError> {
        self.session.select(None).map_err(error)?;
        self.band = band;
        self.loaded = None;
        self.load_properties(ui)
    }
    pub fn input(&mut self, ui: &mut Controls, event: &InputEvent) -> Result<bool, ControlError> {
        if let Some(i) = &mut self.inspector {
            return i.grid.input(ui, event);
        }
        if self.preview {
            return match &mut self.viewer {
                Some((_, viewer)) => viewer.input(ui, event),
                None => Ok(false),
            };
        }
        if self
            .properties
            .iter()
            .any(|id| ui.document(*id).is_some_and(|d| d.composition().is_some()))
        {
            return Ok(false);
        }
        match event {
            InputEvent::WindowFocused(false) => {
                self.cancel_interaction(ui)?;
                Ok(false)
            }
            InputEvent::PointerMoved { position } if self.drag.is_some() => {
                self.drag_position = Some(*position);
                Ok(true)
            }
            InputEvent::PointerDown {
                position,
                button: PointerButton::Primary,
                modifiers,
            } if !self.preview
                && self
                    .last_bounds
                    .is_some_and(|b| b.contains(position.x, position.y)) =>
            {
                if let Some((selection, bounds)) = self
                    .geometry
                    .iter()
                    .rev()
                    .find(|(_, r)| r.contains(position.x, position.y))
                    .copied()
                {
                    let resize = modifiers.shift
                        || (self.session.selection() == Some(selection)
                            && position.x >= bounds.x + bounds.width - 8.
                            && position.y >= bounds.y + bounds.height - 8.);
                    self.session.select(Some(selection)).map_err(error)?;
                    self.band = selection.band;
                    self.drag = Some((self.session.revision(), *position, bounds, resize));
                    self.drag_position = Some(*position);
                    ui.runtime.apply(Mutation::Focus(Some(self.canvas)))?;
                    ui.runtime
                        .apply(Mutation::CapturePointer(Some(self.canvas)))?;
                    self.load_properties(ui)?;
                } else {
                    let band = self
                        .bands
                        .iter()
                        .find(|(_, r)| r.contains(position.x, position.y))
                        .map_or(self.band, |(band, _)| *band);
                    self.select_band(ui, band)?;
                    self.drag = None;
                }
                Ok(true)
            }
            InputEvent::PointerUp {
                position,
                button: PointerButton::Primary,
                ..
            } if self.drag.is_some() => {
                let (revision, start, _, resize) = self.drag.take().unwrap();
                self.cancel_interaction(ui)?;
                if revision != self.session.revision() || start == *position {
                    return Ok(true);
                }
                self.move_or_resize(
                    (position.x - start.x) / self.scale,
                    (position.y - start.y)
                        / self.scale
                        / if resize && matches!(self.selected(), Some(ReportItem::Text { .. })) {
                            1.5
                        } else {
                            1.
                        },
                    resize,
                )?;
                self.load_properties(ui)?;
                Ok(true)
            }
            InputEvent::KeyDown { key, modifiers, .. }
                if !self.preview
                    && (ui.runtime.focused() == Some(self.canvas)
                        || self
                            .items
                            .iter()
                            .any(|(_, id)| Some(*id) == ui.runtime.focused())) =>
            {
                if let Some(s) = self
                    .items
                    .iter()
                    .find_map(|(s, id)| (Some(*id) == ui.runtime.focused()).then_some(*s))
                {
                    self.session.select(Some(s)).map_err(error)?;
                    self.band = s.band;
                }
                let step = if modifiers.control { 1.0 } else { 8.0 };
                match key {
                    Key::ArrowLeft => self.move_or_resize(-step, 0.0, modifiers.shift)?,
                    Key::ArrowRight => self.move_or_resize(step, 0.0, modifiers.shift)?,
                    Key::ArrowUp => self.move_or_resize(0.0, -step, modifiers.shift)?,
                    Key::ArrowDown => self.move_or_resize(0.0, step, modifiers.shift)?,
                    Key::Delete => self.session.delete_selected().map_err(error)?,
                    Key::Escape => self.cancel_interaction(ui)?,
                    _ => return Ok(false),
                }
                self.load_properties(ui)?;
                Ok(true)
            }
            _ => Ok(false),
        }
    }
    fn move_or_resize(&mut self, dx: f32, dy: f32, resize: bool) -> Result<(), ControlError> {
        let Some(mut item) = self.selected().cloned() else {
            return Ok(());
        };
        match &mut item {
            ReportItem::Text {
                x,
                y,
                width,
                font_size,
                ..
            } => {
                if resize {
                    *width += dx;
                    *font_size += dy
                } else {
                    *x += dx;
                    *y += dy
                }
            }
            ReportItem::Rectangle { bounds, .. } | ReportItem::Image { bounds, .. } => {
                if resize {
                    bounds.width += dx;
                    bounds.height += dy
                } else {
                    bounds.x += dx;
                    bounds.y += dy
                }
            }
        }
        self.session.replace_selected(item).map_err(error)
    }
    pub fn refresh(&mut self, ui: &mut Controls) -> Result<(), ControlError> {
        self.prepare_layout(ui)?;
        if let Some((_, viewer)) = &mut self.viewer {
            return viewer.refresh(ui);
        }
        if let Some(i) = &mut self.inspector {
            i.grid.refresh(ui)?;
            if let (Some(grid), Some(view)) = (
                ui.runtime.bounds(i.grid.container),
                ui.runtime.bounds(self.settings_host.viewport),
            ) {
                ui.set_scroll_extent_size(
                    self.settings_host.viewport,
                    Size::new(view.width.max(760.0), grid.height + 8.0),
                )?;
            }
            return Ok(());
        }
        self.load_properties(ui)?;
        let Some(bounds) = ui.runtime.bounds(self.canvas) else {
            return Ok(());
        };
        if self.last_bounds != Some(bounds) {
            self.cancel_interaction(ui)?;
        }
        if self.drag.is_none() && ui.runtime.captured() == Some(self.canvas) {
            self.cancel_interaction(ui)?;
        }
        self.last_bounds = Some(bounds);
        let tokens = ui.theme().tokens();
        let mut scene = Scene::default();
        let theme = ui.theme();
        scene.fill(bounds, tokens.canvas);
        self.geometry.clear();
        self.bands.clear();
        let d = self.session.definition();
        let width = d.page_size.width - d.margins[1] - d.margins[3];
        // Text may extend a band beyond its configured minimum, including a zero-height band.
        let extent = |band: &ReportBand| {
            band.items.iter().fold(band.height, |h, item| match item {
                ReportItem::Text { y, font_size, .. } => h.max(y + 1.5 * font_size),
                _ => h,
            })
        };
        let height: f32 = ReportBandKind::ALL.iter().map(|b| extent(b.band(d))).sum();
        let header = ((bounds.height - 20.) / 17.).clamp(16., 28.);
        let ruler = if self.grid_visible && bounds.height > 400. {
            24.
        } else {
            0.
        };
        self.scale = ((bounds.width - 28.) / width)
            .min((bounds.height - 20. - 7. * header - ruler) / height.max(1.))
            .clamp(0.01, 1.6);
        let w = width * self.scale;
        let x = bounds.x + (bounds.width - w) * 0.5;
        let mut y = bounds.y + 9.;
        let paper = Rect::new(x, y, w, ruler + 7. * header + height * self.scale);
        scene.rounded_surface(
            paper,
            bounds,
            0.,
            Color::rgb(255, 255, 255),
            (!theme.is_high_contrast()).then_some(SurfaceShadow {
                offset: Point::new(0., 2.),
                blur: 6.,
                opacity: 0.16,
            }),
        );
        if ruler > 0. {
            scene.fill(Rect::new(x, y, w, ruler), theme.chrome().card_surface);
            let step = if self.scale < 0.7 { 40. } else { 20. };
            for n in 0..((w / (step * self.scale)).ceil() as usize).min(256) {
                let left = x + n as f32 * step * self.scale;
                let tick = if n % 5 == 0 { 10. } else { 5. };
                scene.fill(Rect::new(left, y + ruler - tick, 1., tick), tokens.border);
                if n % 5 == 0 && left + 36. < x + w {
                    text(
                        &mut scene,
                        format!("{}", n * step as usize),
                        Rect::new(left + 4., y, 34., ruler),
                        tokens.text,
                        11.,
                    );
                }
            }
            y += ruler;
        }
        for band in ReportBandKind::ALL {
            let b = band.band(d);
            let h = extent(b) * self.scale;
            let row = Rect::new(x, y, w, header);
            self.bands.push((band, Rect::new(x, y, w, h + header)));
            let active = band == self.band;
            scene.fill(
                row,
                if active {
                    theme.selection_fill(false, false)
                } else {
                    theme.chrome().card_surface
                },
            );
            scene.fill(Rect::new(x, y, w, 1.), tokens.border);
            if active {
                scene.fill(Rect::new(x, y, 3., header), tokens.focus);
            }
            let mut title = TextRun::new(
                band.title(),
                Rect::new(x + 10., y, (w - 20.).max(1.), header),
                tokens.text,
                13.,
            );
            title.weight = if active { 700 } else { 600 };
            title.wrap = false;
            scene.text(title);
            if w > 300. {
                let mut size = TextRun::new(
                    format!("{} px", b.height),
                    Rect::new(x + w - 92., y, 82., header),
                    tokens.text,
                    12.,
                );
                size.align = TextAlign::End;
                size.wrap = false;
                scene.text(size);
            }
            y += header;
            if self.grid_visible && h > 0. {
                for n in 1..((width / 40.).ceil() as usize).min(256) {
                    scene.fill(
                        Rect::new(x + n as f32 * 40. * self.scale, y, 0.65, h),
                        Color::rgb(225, 232, 240),
                    );
                }
            }
            for (index, item) in b.items.iter().enumerate() {
                let r = match item {
                    ReportItem::Text {
                        x: ix,
                        y: iy,
                        width,
                        font_size,
                        color,
                        value,
                        bold,
                    } => {
                        let r = Rect::new(
                            x + ix * self.scale,
                            y + iy * self.scale,
                            width * self.scale,
                            font_size * 1.5 * self.scale,
                        );
                        let label = match value {
                            ReportValue::Literal(s) => s.clone(),
                            ReportValue::Expression(QueryExpression::Field(key)) => {
                                let title = self
                                    .session
                                    .table()
                                    .schema()
                                    .fields()
                                    .iter()
                                    .find(|f| &f.name == key)
                                    .map_or(key, |f| &f.title);
                                format!("{{{title}}}")
                            }
                            ReportValue::Expression(e) => {
                                format!("={}", format_expression_text(e).map_err(error)?)
                            }
                            ReportValue::Parameter(p) => format!("@{p}"),
                            ReportValue::GroupKey(n) => format!("Группа {}", n + 1),
                            ReportValue::GroupTotal(n) => format!("Итог группы {}", n + 1),
                            ReportValue::Total(n) => format!("Итог {}", n + 1),
                            ReportValue::PageNumber => "Страница".into(),
                            ReportValue::PageCount => "Всего страниц".into(),
                        };
                        let mut run = TextRun::new(label, r, *color, *font_size * self.scale);
                        run.weight = if *bold { 700 } else { 400 };
                        scene.text(run);
                        r
                    }
                    ReportItem::Rectangle { bounds: r, color } => {
                        let r = Rect::new(
                            x + r.x * self.scale,
                            y + r.y * self.scale,
                            r.width * self.scale,
                            r.height * self.scale,
                        );
                        scene.fill(r, *color);
                        r
                    }
                    ReportItem::Image { bounds: r, bitmap } => {
                        let r = Rect::new(
                            x + r.x * self.scale,
                            y + r.y * self.scale,
                            r.width * self.scale,
                            r.height * self.scale,
                        );
                        scene.image(ImagePrimitive::new(bitmap.clone(), r));
                        r
                    }
                };
                let selection = ReportSelection { band, item: index };
                self.geometry.push((selection, r));
                if self.grid_visible && matches!(item, ReportItem::Text { .. }) {
                    scene.rounded_stroke(r, bounds, 0., 0.6, Color::rgb(187, 202, 219));
                }
            }
            y += h;
        }
        scene.rounded_stroke(paper, bounds, 0., 1., tokens.border);
        if let Some((_, r)) = self
            .geometry
            .iter()
            .find(|(s, _)| Some(*s) == self.session.selection())
        {
            scene.rounded_stroke(*r, bounds, 0., 2., tokens.focus);
            scene.fill(
                Rect::new(r.x + r.width - 8., r.y + r.height - 8., 8., 8.),
                tokens.focus,
            );
        }
        if let (Some((revision, start, rect, resize)), Some(p)) = (self.drag, self.drag_position)
            && revision == self.session.revision()
        {
            let mut r = rect;
            if resize {
                r.width = (r.width + p.x - start.x).max(1.0);
                r.height = (r.height + p.y - start.y).max(1.0);
            } else {
                r.x += p.x - start.x;
                r.y += p.y - start.y;
            }
            scene.rounded_stroke(r, bounds, 0.0, 2.0, tokens.focus);
        }
        self.refresh_items(ui, bounds)?;
        ui.set_custom_scene(self.canvas, scene)?;
        ui.set_label(
            self.status,
            format!(
                "{}   ·   {}   ·   Масштаб {:.0}%   ·   Страниц {}",
                self.session.definition().title,
                self.band.title(),
                self.scale * 100.,
                self.session.preview().document.pages().len()
            ),
        )?;
        for (id, action) in &self.actions {
            let enabled = match *action {
                "undo" => self.session.can_undo(),
                "redo" => self.session.can_redo(),
                "apply" | "delete" => self.session.selection().is_some() && !self.preview,
                _ => true,
            };
            ui.set_enabled(*id, enabled)?;
        }
        Ok(())
    }
    fn refresh_items(&mut self, ui: &mut Controls, bounds: Rect) -> Result<(), ControlError> {
        let mut retained = Vec::new();
        for (s, id) in self.items.drain(..) {
            if self.geometry.iter().any(|(selection, _)| *selection == s) {
                retained.push((s, id));
            } else {
                if ui.runtime.focused() == Some(id) {
                    ui.perform_action(self.canvas, crate::SemanticAction::Focus, None)?;
                }
                ui.remove(id)?;
            }
        }
        self.items = retained;
        for &(selection, rect) in &self.geometry {
            let style = LayoutStyle {
                width: Length::Px(rect.width),
                height: Length::Px(rect.height),
                offset: Point::new(rect.x - bounds.x, rect.y - bounds.y),
                ..Default::default()
            };
            let id = if let Some((_, id)) = self.items.iter().find(|(s, _)| *s == selection) {
                *id
            } else {
                let id = ui.button(self.canvas, "", None, style.clone())?;
                let appearance = crate::ButtonAppearance {
                    background: Some(Color {
                        r: 0.0,
                        g: 0.0,
                        b: 0.0,
                        a: 0.0,
                    }),
                    border: Some(Color {
                        r: 0.0,
                        g: 0.0,
                        b: 0.0,
                        a: 0.0,
                    }),
                    ..Default::default()
                };
                ui.set_button_style(
                    id,
                    crate::ButtonStyle {
                        normal: appearance,
                        hovered: appearance,
                        pressed: appearance,
                        checked: appearance,
                        disabled: appearance,
                        padding: Some(Edges::all(0.0)),
                        ..Default::default()
                    },
                )?;
                self.items.push((selection, id));
                id
            };
            let mut props = ui.runtime.tree().node(id).unwrap().props.clone();
            if props.style != style {
                props.style = style;
                ui.runtime.apply(Mutation::SetProps { node: id, props })?;
            }
            let item = &selection.band.band(self.session.definition()).items[selection.item];
            let description = match item {
                ReportItem::Text {
                    value,
                    x,
                    y,
                    width,
                    font_size,
                    bold,
                    ..
                } => {
                    let value = match value {
                        ReportValue::Literal(s) => s.clone(),
                        ReportValue::Expression(e) => {
                            format!("Выражение {}", format_expression_text(e).map_err(error)?)
                        }
                        ReportValue::Parameter(p) => format!("Параметр {p}"),
                        ReportValue::GroupKey(i) => format!("Ключ группы {i}"),
                        ReportValue::GroupTotal(i) => format!("Итог группы {i}"),
                        ReportValue::Total(i) => format!("Общий итог {i}"),
                        ReportValue::PageNumber => "Номер страницы".into(),
                        ReportValue::PageCount => "Количество страниц".into(),
                    };
                    format!(
                        "Текст {value}; X {x}, Y {y}, ширина {width}, размер {font_size}, полужирный {}",
                        if *bold { "да" } else { "нет" }
                    )
                }
                ReportItem::Rectangle { bounds, .. } => format!("Прямоугольник {bounds:?}"),
                ReportItem::Image { bounds, .. } => format!("Изображение {bounds:?}"),
            };
            ui.set_automation_name(
                id,
                format!(
                    "{}; элемент {}; {}; {}",
                    selection.band.title(),
                    selection.item + 1,
                    description,
                    if self.session.selection() == Some(selection) {
                        "Выбран"
                    } else {
                        "Не выбран"
                    }
                ),
            )?;
        }
        Ok(())
    }
}
