//! Retained PDF viewing and print preview over one immutable page snapshot.
use crate::{
    ButtonChrome, ButtonIcon, ButtonStyle, ControlError, Controls, EditorSettings, IconSymbol,
    SurfaceKind, TextStyle, TextTone,
    pdf::{PdfDocument, PdfMatch},
};
use rust_desktop_ui_core::{
    pages::{PrintDocument, transform_page},
    *,
};
#[cfg(test)]
mod tests;
fn err(e: impl ToString) -> ControlError {
    ControlError::Invalid(e.to_string())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageLoadToken(u64);
#[derive(Clone, Copy, Debug)]
pub struct PageViewerParts {
    pub root: WidgetId,
    pub canvas: WidgetId,
    pub status: WidgetId,
    pub search: WidgetId,
    pub page_number: WidgetId,
    pub page_text: WidgetId,
    pub field_value: WidgetId,
}
pub struct PageViewer {
    pub parts: PageViewerParts,
    document: PrintDocument,
    pdf: Option<PdfDocument>,
    page: usize,
    zoom: Option<f32>,
    fit_width: bool,
    text_visible: bool,
    sidebar_visible: bool,
    sidebar: WidgetId,
    body: WidgetId,
    query: Option<String>,
    reveal_hit: bool,
    offset: Point,
    actions: Vec<(WidgetId, &'static str)>,
    thumbnails: Vec<WidgetId>,
    matches: Vec<PdfMatch>,
    hit: usize,
    field: usize,
    bookmark: usize,
    epoch: u64,
    pending: Option<PageLoadToken>,
    last_text_page: Option<usize>,
    field_loaded: String,
}
impl PageViewer {
    pub fn pdf(
        ui: &mut Controls,
        parent: WidgetId,
        document: PdfDocument,
        style: LayoutStyle,
    ) -> Result<Self, ControlError> {
        let mut viewer =
            Self::print_preview(ui, parent, document.print_document().map_err(err)?, style)?;
        viewer.pdf = Some(document);
        viewer.text_visible = true;
        viewer.configure_mode(ui)?;
        viewer.last_text_page = None;
        viewer.load_field(ui)?;
        viewer.update_text(ui)?;
        Ok(viewer)
    }
    pub fn print_preview(
        ui: &mut Controls,
        parent: WidgetId,
        document: PrintDocument,
        style: LayoutStyle,
    ) -> Result<Self, ControlError> {
        let root = ui.transparent_panel(
            parent,
            LayoutStyle {
                kind: LayoutKind::Grid,
                grid_columns: vec![GridTrack::Fr(1.0)],
                grid_rows: vec![
                    GridTrack::Px(44.0),
                    GridTrack::Fr(1.0),
                    GridTrack::Px(38.0),
                    GridTrack::Px(40.0),
                    GridTrack::Px(30.0),
                ],
                gap: 4.0,
                ..style
            },
        )?;
        let result = (|| {
            let row = |n| LayoutStyle {
                grid_row: GridPlacement {
                    start: Some(n),
                    span: 1,
                },
                ..Default::default()
            };
            let toolbar = ui.transparent_panel(
                root,
                LayoutStyle {
                    kind: LayoutKind::Grid,
                    grid_columns: Self::columns(false),
                    padding: Edges::all(4.),
                    gap: 2.,
                    ..row(1)
                },
            )?;
            ui.set_surface(toolbar, SurfaceKind::Card)?;
            let column = |n| LayoutStyle {
                grid_column: GridPlacement {
                    start: Some(n),
                    span: 1,
                },
                ..row(1)
            };
            let mut actions = Vec::new();
            for (slot, title, action, icon, tip) in [
                (
                    1,
                    "Миниатюры",
                    "sidebar",
                    Some(IconSymbol::GroupedList),
                    "Показать или скрыть миниатюры",
                ),
                (
                    2,
                    "Предыдущая страница",
                    "previous",
                    Some(IconSymbol::ChevronLeft),
                    "Предыдущая страница",
                ),
                (
                    4,
                    "Следующая страница",
                    "next",
                    Some(IconSymbol::ChevronRight),
                    "Следующая страница",
                ),
                (5, "Перейти", "goto", None, "Перейти к странице (Enter)"),
                (
                    6,
                    "Уменьшить",
                    "zoom-out",
                    Some(IconSymbol::Remove),
                    "Уменьшить масштаб",
                ),
                (7, "100 %", "actual", None, "Установить масштаб 100 %"),
                (
                    8,
                    "Увеличить",
                    "zoom-in",
                    Some(IconSymbol::Add),
                    "Увеличить масштаб",
                ),
                (9, "Вписать", "fit", None, "Вся страница"),
                (10, "По ширине", "width", None, "Вписать по ширине"),
                (
                    11,
                    "Текст страницы",
                    "text",
                    Some(IconSymbol::FlatList),
                    "Показать или скрыть текст страницы",
                ),
                (
                    12,
                    "Закладки",
                    "bookmark",
                    Some(IconSymbol::Pin),
                    "Следующая закладка",
                ),
                (
                    14,
                    "Предыдущее совпадение",
                    "find-prev",
                    Some(IconSymbol::ChevronUp),
                    "Предыдущее совпадение (Shift+Enter)",
                ),
                (
                    15,
                    "Следующее совпадение",
                    "find",
                    Some(IconSymbol::ChevronDown),
                    "Следующее совпадение (Enter)",
                ),
            ] {
                let label = if icon.is_some() { "" } else { title };
                let id = if matches!(action, "sidebar" | "text" | "fit" | "width") {
                    ui.toggle(toolbar, label, None, false, column(slot))?
                } else {
                    ui.button(toolbar, label, None, column(slot))?
                };
                if let Some(icon) = icon {
                    ui.set_automation_name(id, title)?;
                    ui.set_button_icon(id, Some(ButtonIcon::new(icon)))?;
                }
                ui.set_tooltip(id, tip)?;
                ui.set_button_chrome(id, ButtonChrome::Flat)?;
                ui.set_button_style(
                    id,
                    ButtonStyle {
                        padding: Some(Edges::all(4.)),
                        font_size: Some(13.),
                        ..Default::default()
                    },
                )?;
                actions.push((id, action));
            }
            let page_number = ui.edit_box(toolbar, "Номер страницы", "1", column(3))?;
            ui.set_tooltip(page_number, "Введите номер страницы и нажмите Enter")?;
            let search = ui.edit_box(toolbar, "Поиск в PDF", "", column(13))?;
            ui.set_placeholder(search, "Поиск в PDF")?;
            ui.set_tooltip(search, "Поиск в PDF (Ctrl+F)")?;
            let body = ui.transparent_panel(
                root,
                LayoutStyle {
                    kind: LayoutKind::Grid,
                    grid_columns: vec![GridTrack::Px(126.0), GridTrack::Fr(1.0)],
                    grid_rows: vec![GridTrack::Fr(1.0)],
                    gap: 8.0,
                    ..row(2)
                },
            )?;
            let sidebar = ui.transparent_panel(
                body,
                LayoutStyle {
                    kind: LayoutKind::Grid,
                    grid_rows: vec![GridTrack::Fr(1.0); 4],
                    grid_columns: vec![GridTrack::Fr(1.0)],
                    grid_column: GridPlacement {
                        start: Some(1),
                        span: 1,
                    },
                    gap: 6.0,
                    ..Default::default()
                },
            )?;
            let mut thumbnails = Vec::new();
            for index in 0..4 {
                thumbnails.push(ui.button(
                    sidebar,
                    "",
                    None,
                    LayoutStyle {
                        grid_row: GridPlacement {
                            start: Some(index + 1),
                            span: 1,
                        },
                        height: Length::Percent(1.0),
                        ..Default::default()
                    },
                )?);
            }
            let canvas = ui.button(
                body,
                "",
                None,
                LayoutStyle {
                    grid_column: GridPlacement {
                        start: Some(2),
                        span: 1,
                    },
                    grid_row: GridPlacement {
                        start: Some(1),
                        span: 1,
                    },
                    width: Length::Percent(1.0),
                    height: Length::Percent(1.0),
                    ..Default::default()
                },
            )?;
            let fields = ui.transparent_panel(
                root,
                LayoutStyle {
                    kind: LayoutKind::Grid,
                    grid_columns: vec![
                        GridTrack::Px(0.),
                        GridTrack::Fr(1.),
                        GridTrack::Px(0.),
                        GridTrack::Px(188.),
                    ],
                    gap: 4.0,
                    ..row(3)
                },
            )?;
            let field_value = ui.text_box(fields, "Текст заметки", "", column(2))?;
            for (slot, title, action, icon) in [
                (1, "К полю", "field-next", IconSymbol::ChevronRight),
                (3, "Применить", "field-apply", IconSymbol::Check),
                (4, "Добавить заметку", "note", IconSymbol::Edit),
            ] {
                let id = ui.button(fields, title, None, column(slot))?;
                ui.set_button_icon(id, Some(ButtonIcon::new(icon)))?;
                ui.set_button_style(
                    id,
                    ButtonStyle {
                        padding: Some(Edges::all(5.)),
                        ..Default::default()
                    },
                )?;
                actions.push((id, action));
            }
            let page_text = ui.text_box(
                root,
                "Текст текущей страницы",
                "",
                LayoutStyle {
                    height: Length::Percent(1.),
                    ..row(4)
                },
            )?;
            ui.set_editor_settings(
                page_text,
                EditorSettings {
                    is_read_only: true,
                    ..Default::default()
                },
            )?;
            let status = ui.label(root, "", row(5))?;
            ui.set_text_style(
                status,
                TextStyle {
                    font_size: Some(13.),
                    tone: TextTone::Secondary,
                    wrap: false,
                    ..Default::default()
                },
            )?;
            let mut viewer = Self {
                parts: PageViewerParts {
                    root,
                    canvas,
                    status,
                    search,
                    page_number,
                    page_text,
                    field_value,
                },
                document,
                pdf: None,
                page: 0,
                zoom: None,
                fit_width: false,
                text_visible: false,
                sidebar_visible: true,
                body,
                sidebar,
                query: None,
                reveal_hit: false,
                offset: Point::ZERO,
                actions,
                thumbnails,
                matches: Vec::new(),
                hit: 0,
                field: 0,
                bookmark: 0,
                epoch: 0,
                pending: None,
                last_text_page: None,
                field_loaded: String::new(),
            };
            viewer.configure_mode(ui)?;
            viewer.update_text(ui)?;
            Ok(viewer)
        })();
        if result.is_err() {
            let _ = ui.remove(root);
        }
        result
    }
    fn columns(bookmarks: bool) -> Vec<GridTrack> {
        use GridTrack::{Fr, Px};
        vec![
            Px(32.),
            Px(32.),
            Px(58.),
            Px(32.),
            Px(66.),
            Px(32.),
            Px(56.),
            Px(32.),
            Px(70.),
            Px(86.),
            Px(32.),
            Px(if bookmarks { 32. } else { 0. }),
            Fr(1.),
            Px(32.),
            Px(32.),
        ]
    }
    fn set_part(
        ui: &mut Controls,
        id: WidgetId,
        visible: bool,
        edit: impl FnOnce(&mut LayoutStyle),
    ) -> Result<(), ControlError> {
        let mut props = ui
            .runtime
            .tree()
            .node(id)
            .ok_or_else(|| err("Missing viewer part"))?
            .props
            .clone();
        props.visible = visible;
        props.collapsed = !visible;
        edit(&mut props.style);
        if ui
            .runtime
            .tree()
            .node(id)
            .is_some_and(|node| node.props != props)
        {
            ui.runtime.apply(Mutation::SetProps { node: id, props })?;
        }
        Ok(())
    }

    // PDF commands retain their editor identities when a preview is replaced by a PDF.
    fn configure_mode(&self, ui: &mut Controls) -> Result<(), ControlError> {
        let pdf = self.pdf.is_some();
        let toolbar = ui
            .runtime
            .tree()
            .parent(self.parts.search)
            .ok_or_else(|| err("Toolbar removed"))?;
        let fields = ui
            .runtime
            .tree()
            .parent(self.parts.field_value)
            .ok_or_else(|| err("Fields removed"))?;
        let editable = self.pdf.as_ref().is_some_and(|p| !p.fields().is_empty());
        let bookmarks = self.pdf.as_ref().is_some_and(|p| !p.bookmarks().is_empty());
        Self::set_part(ui, fields, pdf, |s| {
            s.grid_columns[0] = GridTrack::Px(if editable { 96. } else { 0. });
            s.grid_columns[2] = GridTrack::Px(if editable { 120. } else { 0. });
            s.gap = if editable { 4. } else { 0. };
            s.grid_columns[3] = GridTrack::Px(176.);
        })?;
        Self::set_part(ui, self.parts.field_value, pdf, |s| {
            s.margin.right = if editable { 0. } else { 6. }
        })?;
        Self::set_part(ui, self.parts.search, pdf, |_| {})?;
        Self::set_part(ui, self.parts.page_text, self.text_visible, |_| {})?;
        Self::set_part(ui, self.parts.root, true, |s| {
            s.grid_rows[2] = GridTrack::Px(if pdf { 38. } else { 0. });
            s.grid_rows[3] = GridTrack::Px(if self.text_visible { 82. } else { 0. });
        })?;
        Self::set_part(ui, toolbar, true, |s| {
            s.grid_columns = Self::columns(bookmarks);
            if !pdf {
                s.grid_columns[13..].fill(GridTrack::Px(0.));
            }
        })?;
        Self::set_part(ui, self.sidebar, self.sidebar_visible, |_| {})?;
        Self::set_part(ui, self.body, true, |s| {
            s.grid_columns[0] = GridTrack::Px(if self.sidebar_visible { 126. } else { 0. });
            s.gap = if self.sidebar_visible { 8. } else { 0. };
        })?;
        for &(id, action) in &self.actions {
            let visible = match action {
                "find" | "find-prev" | "note" => pdf,
                "bookmark" => bookmarks,
                "field-next" | "field-apply" => editable,
                _ => continue,
            };
            Self::set_part(ui, id, visible, |_| {})?;
        }
        Ok(())
    }
    /// Show or collapse the read-only text pane without recreating the editor.
    pub fn set_text_visible(
        &mut self,
        ui: &mut Controls,
        visible: bool,
    ) -> Result<(), ControlError> {
        self.text_visible = visible;
        self.configure_mode(ui)
    }
    pub fn document(&self) -> &PrintDocument {
        &self.document
    }
    pub fn pdf_document(&self) -> Option<&PdfDocument> {
        self.pdf.as_ref()
    }
    pub fn page(&self) -> usize {
        self.page
    }
    pub fn begin_load(&mut self) -> Result<PageLoadToken, ControlError> {
        self.bump()?;
        let token = PageLoadToken(self.epoch);
        self.pending = Some(token);
        Ok(token)
    }
    pub fn complete_load(
        &mut self,
        ui: &mut Controls,
        token: PageLoadToken,
        pdf: PdfDocument,
    ) -> Result<bool, ControlError> {
        if self.pending != Some(token) {
            return Ok(false);
        }
        self.guard_field(ui)?;
        if [self.parts.search, self.parts.page_number]
            .iter()
            .any(|&id| Self::composing(ui, id))
        {
            return Err(err("Завершите ввод перед заменой документа"));
        }
        let document = pdf.print_document().map_err(err)?;
        self.bump()?;
        if self.pdf.is_none() {
            self.text_visible = true;
        }
        self.pdf = Some(pdf);
        self.document = document;
        self.configure_mode(ui)?;
        self.page = 0;
        self.field = 0;
        self.bookmark = 0;
        self.offset = Point::ZERO;
        self.clear_matches();
        ui.set_editor_value(self.parts.search, "")?;
        self.last_text_page = None;
        self.load_field(ui)?;
        self.update_text(ui)?;
        Ok(true)
    }
    fn bump(&mut self) -> Result<(), ControlError> {
        self.epoch = self
            .epoch
            .checked_add(1)
            .ok_or_else(|| err("Viewer generation exhausted"))?;
        self.pending = None;
        Ok(())
    }
    fn guard_field(&self, ui: &Controls) -> Result<(), ControlError> {
        if ui
            .document(self.parts.field_value)
            .is_some_and(|d| d.composition().is_some() || d.text() != self.field_loaded)
        {
            return Err(err(
                "Примените значение поля, добавьте заметку или отмените ввод",
            ));
        }
        Ok(())
    }
    fn load_field(&mut self, ui: &mut Controls) -> Result<(), ControlError> {
        let field = self.pdf.as_ref().and_then(|p| p.fields().get(self.field));
        let name = field.map_or_else(
            || "Текст заметки".to_owned(),
            |field| format!("PDF field {}", field.name),
        );
        self.field_loaded = self
            .pdf
            .as_ref()
            .and_then(|p| p.fields().get(self.field))
            .map_or(String::new(), |f| f.value.clone());
        ui.set_editor_value(self.parts.field_value, &self.field_loaded)?;
        ui.set_placeholder(
            self.parts.field_value,
            field.map_or_else(
                || "Заметка к текущей странице".into(),
                |f| format!("Поле: {}", f.name),
            ),
        )?;
        ui.set_automation_name(self.parts.field_value, name)?;
        Ok(())
    }
    /// Restore the last accepted field/note text, including after editor blur.
    /// An active composition must finish or be cancelled before this operation.
    pub fn cancel_field_draft(&self, ui: &mut Controls) -> Result<(), ControlError> {
        if ui
            .document(self.parts.field_value)
            .is_some_and(|d| d.composition().is_some())
        {
            return Err(err("Завершите ввод текста"));
        }
        ui.set_editor_value(self.parts.field_value, &self.field_loaded)?;
        Ok(())
    }
    const MARGIN: f32 = 16.;
    fn effective_zoom(&self, bounds: Rect) -> f32 {
        let page = &self.document.pages()[self.page];
        self.zoom.unwrap_or_else(|| {
            let width = (bounds.width - 2. * Self::MARGIN) / page.size.width;
            let height = (bounds.height - 2. * Self::MARGIN) / page.size.height;
            if self.fit_width {
                width
            } else {
                width.min(height)
            }
            .clamp(0.01, 4.)
        })
    }
    fn centered_origin(&self, bounds: Rect, scale: f32) -> Point {
        let size = self.document.pages()[self.page].size;
        Point::new(
            bounds.x + ((bounds.width - size.width * scale) * 0.5).max(Self::MARGIN),
            bounds.y + ((bounds.height - size.height * scale) * 0.5).max(Self::MARGIN),
        )
    }
    fn limit_offset(&self, bounds: Rect, scale: f32, offset: Point) -> Point {
        let size = self.document.pages()[self.page].size;
        let limit =
            |extent: f32, viewport: f32| (extent * scale + Self::MARGIN * 2. - viewport).max(0.);
        Point::new(
            offset.x.clamp(0., limit(size.width, bounds.width)),
            offset.y.clamp(0., limit(size.height, bounds.height)),
        )
    }
    fn zoom_by(&mut self, ui: &Controls, factor: f32, pointer: Option<Point>) {
        if let Some(bounds) = ui.runtime.bounds(self.parts.canvas) {
            let at = pointer.unwrap_or(Point::new(
                bounds.x + bounds.width * 0.5,
                bounds.y + bounds.height * 0.5,
            ));
            let old = self.effective_zoom(bounds);
            let scale = (old * factor).clamp(0.01, 4.);
            let origin = self.centered_origin(bounds, old);
            let target = self.centered_origin(bounds, scale);
            let offset = Point::new(
                target.x - at.x + (at.x - origin.x + self.offset.x) * scale / old,
                target.y - at.y + (at.y - origin.y + self.offset.y) * scale / old,
            );
            self.zoom = Some(scale);
            self.offset = self.limit_offset(bounds, scale, offset);
        }
    }
    pub fn set_page(&mut self, ui: &mut Controls, page: usize) -> Result<(), ControlError> {
        if page >= self.document.pages().len() {
            return Err(err("Page outside document"));
        }
        if Self::composing(ui, self.parts.page_number) {
            return Err(err("Завершите ввод номера страницы"));
        }
        self.page = page;
        self.reveal_hit = false;
        self.offset = Point::ZERO;
        ui.set_editor_value(self.parts.page_number, &(page + 1).to_string())?;
        self.update_text(ui)
    }
    fn update_text(&mut self, ui: &mut Controls) -> Result<(), ControlError> {
        if self.last_text_page == Some(self.page) {
            return Ok(());
        }
        let mut text = self.pdf.as_ref().map_or_else(
            || {
                self.document.pages()[self.page]
                    .scene
                    .texts
                    .iter()
                    .map(|t| t.text.as_str())
                    .collect::<Vec<_>>()
                    .join("\n")
            },
            |p| {
                p.pages()[self.page]
                    .text
                    .iter()
                    .map(|t| t.text.as_str())
                    .collect::<Vec<_>>()
                    .join("\n")
            },
        );
        if text.len() > 1024 * 1024 {
            let mut end = 1024 * 1024 - 100;
            while !text.is_char_boundary(end) {
                end -= 1;
            }
            text.truncate(end);
            text.push_str(" […] Показан фрагмент текста. Поиск работает по всему документу.");
        }
        ui.set_editor_value(self.parts.page_text, &text)?;
        ui.set_editor_selection(self.parts.page_text, 0, 0)?;
        ui.set_editor_value(self.parts.page_number, &(self.page + 1).to_string())?;
        self.last_text_page = Some(self.page);
        Ok(())
    }
    fn composing(ui: &Controls, id: WidgetId) -> bool {
        ui.document(id).is_some_and(|d| d.composition().is_some())
    }
    fn clear_matches(&mut self) {
        self.query = None;
        self.matches.clear();
        self.hit = 0;
        self.reveal_hit = false;
    }
    fn find(&mut self, ui: &mut Controls, backwards: bool) -> Result<(), ControlError> {
        let Some(pdf) = &self.pdf else { return Ok(()) };
        if Self::composing(ui, self.parts.search) || Self::composing(ui, self.parts.page_number) {
            return Err(err("Завершите ввод перед поиском"));
        }
        let needle = ui.document(self.parts.search).unwrap().text();
        if needle.trim().is_empty() {
            self.clear_matches();
            return Ok(());
        }
        if self.query.as_deref() != Some(needle) {
            let hits = pdf.search(needle).map_err(err)?;
            self.hit = if backwards {
                hits.len().saturating_sub(1)
            } else {
                0
            };
            self.matches = hits;
            self.query = Some(needle.to_owned());
        } else if !self.matches.is_empty() {
            let n = self.matches.len();
            self.hit = if backwards {
                (self.hit + n - 1) % n
            } else {
                (self.hit + 1) % n
            };
        }
        if let Some(hit) = self.matches.get(self.hit) {
            self.set_page(ui, hit.page)?;
            self.reveal_hit = true;
        }
        Ok(())
    }
    fn go_to_number(&mut self, ui: &mut Controls) -> Result<(), ControlError> {
        let page = ui
            .document(self.parts.page_number)
            .unwrap()
            .text()
            .trim()
            .parse::<usize>()
            .ok()
            .and_then(|n| n.checked_sub(1))
            .filter(|n| *n < self.document.pages().len())
            .ok_or_else(|| {
                err(format!(
                    "Укажите страницу от 1 до {}",
                    self.document.pages().len()
                ))
            })?;
        self.set_page(ui, page)
    }
    pub fn activate(&mut self, ui: &mut Controls, id: WidgetId) -> Result<bool, ControlError> {
        if let Some(index) = self.thumbnails.iter().position(|i| *i == id) {
            let page = self.page / 4 * 4 + index;
            if self.sidebar_visible && page < self.document.pages().len() {
                self.set_page(ui, page)?;
            }
            return Ok(true);
        }
        if id == self.parts.canvas {
            return Ok(true);
        }
        let Some(action) = self
            .actions
            .iter()
            .find_map(|(i, a)| (*i == id).then_some(*a))
        else {
            return Ok(false);
        };
        match action {
            "previous" => self.set_page(ui, self.page.saturating_sub(1))?,
            "next" => self.set_page(ui, (self.page + 1).min(self.document.pages().len() - 1))?,
            "goto" => self.go_to_number(ui)?,
            "actual" => {
                self.zoom = Some(1.);
                self.offset = Point::ZERO;
            }
            "sidebar" => {
                self.sidebar_visible = !self.sidebar_visible;
                self.configure_mode(ui)?;
            }
            "zoom-in" => self.zoom_by(ui, 1.25, None),
            "zoom-out" => self.zoom_by(ui, 1.0 / 1.25, None),
            "text" => self.set_text_visible(ui, !self.text_visible)?,
            "width" | "fit" => {
                self.fit_width = action == "width";
                self.zoom = None;
                self.offset = Point::ZERO;
            }
            "find" | "find-prev" => self.find(ui, action == "find-prev")?,
            "bookmark" => {
                if let Some(pdf) = &self.pdf
                    && !pdf.bookmarks().is_empty()
                {
                    let page = pdf.bookmarks()[self.bookmark % pdf.bookmarks().len()].page;
                    self.set_page(ui, page)?;
                    self.bookmark += 1;
                }
            }
            "field-next" => {
                self.guard_field(ui)?;
                if let Some(pdf) = &self.pdf
                    && !pdf.fields().is_empty()
                {
                    let index = (self.field + 1) % pdf.fields().len();
                    self.set_page(ui, pdf.fields()[index].page)?;
                    self.field = index;
                    self.load_field(ui)?;
                }
            }
            "field-apply" | "note" => {
                if ui
                    .document(self.parts.field_value)
                    .is_some_and(|d| d.composition().is_some())
                {
                    return Err(err("Завершите ввод текста"));
                }
                let value = ui
                    .document(self.parts.field_value)
                    .unwrap()
                    .text()
                    .to_owned();
                let mut next = self
                    .pdf
                    .clone()
                    .ok_or_else(|| err("This preview is not an editable PDF"))?;
                if action == "field-apply" {
                    next.set_field(self.field, &value).map_err(err)?;
                } else {
                    if value.trim().is_empty() {
                        return Err(err("Введите текст заметки"));
                    }
                    let size = self.document.pages()[self.page].size;
                    let side = 24_f32.min(size.width).min(size.height);
                    let count = next
                        .annotations()
                        .iter()
                        .filter(|a| a.page == self.page)
                        .count();
                    let y = (16. + 30. * count as f32).min(size.height - side);
                    next.add_annotation(
                        self.page,
                        Rect::new((size.width - side).min(16.), y, side, side),
                        &value,
                    )
                    .map_err(err)?;
                }
                let document = next.print_document().map_err(err)?;
                self.bump()?;
                self.pdf = Some(next);
                self.document = document;
                self.load_field(ui)?;
                self.last_text_page = None;
            }
            _ => {}
        }
        self.update_text(ui)?;
        Ok(true)
    }
    /// Route a host search shortcut to the PDF query without interrupting composition.
    pub fn focus_search(&self, ui: &mut Controls) -> Result<bool, ControlError> {
        if self.pdf.is_none()
            || !ui.is_enabled(self.parts.search)
            || Self::composing(ui, self.parts.search)
            || ui
                .runtime
                .focused()
                .is_some_and(|id| Self::composing(ui, id))
        {
            return Ok(false);
        }
        ui.runtime.apply(Mutation::Focus(Some(self.parts.search)))?;
        let len = ui.document(self.parts.search).unwrap().text().len();
        ui.set_editor_selection(self.parts.search, 0, len)?;
        Ok(true)
    }
    pub fn input(&mut self, ui: &mut Controls, event: &InputEvent) -> Result<bool, ControlError> {
        if let InputEvent::KeyDown { key, modifiers, .. } = event
            && let Some(id) = ui.runtime.focused()
            && ui.is_enabled(id)
            && !Self::composing(ui, id)
            && !modifiers.alt
            && !modifiers.super_key
        {
            let in_viewer = [
                self.parts.page_number,
                self.parts.canvas,
                self.parts.page_text,
                self.parts.search,
                self.parts.field_value,
            ]
            .contains(&id)
                || self.thumbnails.contains(&id)
                || self.actions.iter().any(|(i, _)| *i == id);
            if self.pdf.is_some() && in_viewer && ui.is_enabled(self.parts.search) {
                if modifiers.control
                    && !modifiers.shift
                    && matches!(key,Key::Character(c) if c.eq_ignore_ascii_case("f"))
                {
                    return self.focus_search(ui);
                }
                if !modifiers.control
                    && (*key == Key::F3 || (id == self.parts.search && *key == Key::Enter))
                {
                    self.find(ui, modifiers.shift)?;
                    return Ok(true);
                }
            }
            if !modifiers.control && !modifiers.shift {
                match key {
                    Key::Enter if id == self.parts.page_number => self.go_to_number(ui)?,
                    Key::Escape if id == self.parts.page_number => {
                        ui.set_editor_value(id, &(self.page + 1).to_string())?;
                    }
                    Key::Escape if id == self.parts.search => {
                        ui.set_editor_value(id, "")?;
                        self.clear_matches();
                    }
                    Key::Escape if id == self.parts.field_value => self.cancel_field_draft(ui)?,
                    _ => return self.canvas_input(ui, event),
                }
                return Ok(true);
            }
        }
        self.canvas_input(ui, event)
    }
    fn canvas_input(
        &mut self,
        ui: &mut Controls,
        event: &InputEvent,
    ) -> Result<bool, ControlError> {
        if !ui.is_enabled(self.parts.canvas) {
            return Ok(false);
        }
        let Some(bounds) = ui.runtime.bounds(self.parts.canvas) else {
            return Ok(false);
        };
        match event {
            InputEvent::Wheel {
                position,
                delta,
                modifiers,
            } if bounds.contains(position.x, position.y) => {
                if !delta.is_finite() || *delta == Point::ZERO {
                    return Ok(false);
                }
                if modifiers.control {
                    if delta.y == 0.0 {
                        return Ok(false);
                    }
                    let scale = if delta.y < 0.0 { 1.1 } else { 1.0 / 1.1 };
                    self.zoom_by(ui, scale, Some(*position));
                } else if modifiers.shift {
                    self.offset.x =
                        (f64::from(self.offset.x) + f64::from(delta.x) + f64::from(delta.y))
                            .clamp(0.0, f64::from(f32::MAX)) as f32;
                } else {
                    self.offset.x = (f64::from(self.offset.x) + f64::from(delta.x))
                        .clamp(0.0, f64::from(f32::MAX)) as f32;
                    self.offset.y = (f64::from(self.offset.y) + f64::from(delta.y))
                        .clamp(0.0, f64::from(f32::MAX)) as f32;
                }
                Ok(true)
            }
            InputEvent::KeyDown { key, .. } if ui.runtime.focused() == Some(self.parts.canvas) => {
                match key {
                    Key::PageDown => {
                        self.set_page(ui, (self.page + 1).min(self.document.pages().len() - 1))?
                    }
                    Key::PageUp => self.set_page(ui, self.page.saturating_sub(1))?,
                    Key::Home => self.set_page(ui, 0)?,
                    Key::End => self.set_page(ui, self.document.pages().len() - 1)?,
                    Key::ArrowDown => self.offset.y += 36.0,
                    Key::ArrowUp => self.offset.y = (self.offset.y - 36.0).max(0.0),
                    Key::ArrowRight => self.offset.x += 36.0,
                    Key::ArrowLeft => self.offset.x = (self.offset.x - 36.0).max(0.0),
                    _ => return Ok(false),
                }
                Ok(true)
            }
            _ => Ok(false),
        }
    }
    pub fn refresh(&mut self, ui: &mut Controls) -> Result<(), ControlError> {
        self.update_text(ui)?;
        if self
            .query
            .as_ref()
            .is_some_and(|q| ui.document(self.parts.search).is_none_or(|d| d.text() != q))
        {
            self.clear_matches();
        }
        let tokens = ui.theme().tokens();
        if let Some(bounds) = ui.runtime.bounds(self.parts.canvas) {
            let page = &self.document.pages()[self.page];
            let scale = self.effective_zoom(bounds);
            let base = self.centered_origin(bounds, scale);
            if self.reveal_hit
                && let Some(hit) = self.matches.get(self.hit)
            {
                let r = hit.bounds;
                self.offset = Point::new(
                    base.x - bounds.x + (r.x + r.width * 0.5) * scale - bounds.width * 0.5,
                    base.y - bounds.y + (r.y + r.height * 0.5) * scale - bounds.height * 0.5,
                );
                self.reveal_hit = false;
            }
            self.offset = self.limit_offset(bounds, scale, self.offset);
            let origin = Point::new(base.x - self.offset.x, base.y - self.offset.y);
            let mut scene = Scene::default();
            let theme = ui.theme();
            let chrome = theme.chrome();
            let desk = if theme.is_high_contrast() {
                tokens.canvas
            } else if theme.is_dark() {
                Color::rgb(24, 26, 30)
            } else {
                Color::rgb(229, 233, 239)
            };
            scene.fill(bounds, desk);
            let paper = Rect::new(
                origin.x,
                origin.y,
                page.size.width * scale,
                page.size.height * scale,
            );
            if paper.intersection(bounds).is_some() {
                // Keep the shadow and paper backing outside the printable scene.
                scene.rounded_surface(
                    paper,
                    bounds,
                    0.,
                    Color::rgb(255, 255, 255),
                    (!theme.is_high_contrast()).then_some(SurfaceShadow {
                        offset: Point::new(0., 2.),
                        blur: 6.,
                        opacity: 0.18,
                    }),
                );
                scene.rounded_stroke(
                    Rect::new(
                        paper.x - 1.,
                        paper.y - 1.,
                        paper.width + 2.,
                        paper.height + 2.,
                    ),
                    bounds,
                    0.,
                    1.,
                    chrome.control_border,
                );
            }
            scene
                .append_view(
                    &transform_page(&page.scene, scale, origin, bounds).map_err(err)?,
                    Point::ZERO,
                    bounds,
                )
                .map_err(err)?;
            // PDF text geometry belongs to a fragment. Do not double-paint repeated hits in one fragment.
            let active = self.matches.get(self.hit).filter(|m| m.page == self.page);
            let mut last_item = None;
            for hit in self.matches.iter().filter(|hit| hit.page == self.page) {
                if last_item == Some(hit.item) {
                    continue;
                }
                last_item = Some(hit.item);
                let r = hit.bounds;
                let highlight = Rect::new(
                    origin.x + r.x * scale - 2.,
                    origin.y + r.y * scale - 2.,
                    r.width * scale + 4.,
                    r.height * scale + 4.,
                );
                let current = active.is_some_and(|m| m.item == hit.item);
                scene.rounded_fill(
                    highlight,
                    bounds,
                    2.,
                    Color {
                        a: if current { 0.35 } else { 0.18 },
                        ..Color::rgb(255, 195, 36)
                    },
                );
                if current {
                    scene.rounded_stroke(highlight, bounds, 2., 2., Color::rgb(219, 125, 0));
                }
            }
            if let Some(pdf) = &self.pdf {
                for a in pdf.annotations().iter().filter(|a| a.page == self.page) {
                    let marker = Rect::new(
                        origin.x + a.bounds.x * scale,
                        origin.y + a.bounds.y * scale,
                        (a.bounds.width * scale).clamp(12., 28.),
                        (a.bounds.height * scale).clamp(12., 28.),
                    );
                    scene.rounded_fill(marker, bounds, 3., Color::rgb(255, 217, 96));
                    scene.rounded_stroke(marker, bounds, 3., 1., Color::rgb(169, 104, 4));
                    for y in [0.35, 0.6] {
                        scene.rounded_fill(
                            Rect::new(
                                marker.x + marker.width * 0.22,
                                marker.y + marker.height * y,
                                marker.width * 0.56,
                                1.,
                            ),
                            bounds,
                            0.,
                            Color::rgb(100, 65, 0),
                        );
                    }
                }
            }
            // Show how much of a zoomed sheet is visible, in the margin of the viewport.
            let thumb = |view: f32, content: f32, offset: f32| {
                let range = content + 2. * Self::MARGIN - view;
                if range < 0.1 || view <= 48. {
                    return None;
                }
                let track = view - 24.;
                let length = (track * view / (view + range)).max(24.);
                Some((12. + (track - length) * offset / range, length))
            };
            let tint = Color {
                a: 0.55,
                ..tokens.text
            };
            if let Some((pos, length)) = thumb(bounds.height, paper.height, self.offset.y) {
                scene.rounded_fill(
                    Rect::new(bounds.x + bounds.width - 9., bounds.y + pos, 4., length),
                    bounds,
                    2.,
                    tint,
                );
            }
            if let Some((pos, length)) = thumb(bounds.width, paper.width, self.offset.x) {
                scene.rounded_fill(
                    Rect::new(bounds.x + pos, bounds.y + bounds.height - 9., length, 4.),
                    bounds,
                    2.,
                    tint,
                );
            }
            let focused = ui.runtime.focused() == Some(self.parts.canvas);
            scene.rounded_stroke(
                bounds,
                bounds,
                0.,
                if focused { 2. } else { 1. },
                if focused {
                    tokens.focus
                } else {
                    chrome.surface_border
                },
            );
            ui.set_custom_scene(self.parts.canvas, scene)?;
        }
        for (index, &id) in self.thumbnails.iter().enumerate() {
            let number = self.page / 4 * 4 + index;
            let page = self.document.pages().get(number);
            Self::set_part(ui, id, self.sidebar_visible && page.is_some(), |_| {})?;
            if !self.sidebar_visible {
                continue;
            }
            let Some(page) = page else { continue };
            let Some(bounds) = ui.runtime.bounds(id) else {
                continue;
            };
            if bounds.width <= 0. || bounds.height <= 0. {
                continue;
            }
            let mut scene = Scene::default();
            let active = number == self.page;
            let theme = ui.theme();
            let chrome = theme.chrome();
            let state = ui.button_visual_state(id).unwrap_or_default();
            let radius = theme.metrics().control_radius;
            let bg = if active && !theme.is_high_contrast() {
                theme.selection_fill(state.hovered, state.pressed)
            } else if state.hovered {
                tokens.hover
            } else {
                chrome.card_surface
            };
            scene.rounded_fill(bounds, bounds, radius, bg);
            let edge = if active {
                tokens.focus
            } else {
                chrome.surface_border
            };
            scene.rounded_stroke(bounds, bounds, radius, 1., edge);
            if active {
                scene.rounded_fill(
                    Rect::new(
                        bounds.x + 3.,
                        bounds.y + bounds.height * 0.25,
                        3.,
                        bounds.height * 0.5,
                    ),
                    bounds,
                    1.5,
                    edge,
                );
            }
            if state.focused {
                scene.rounded_stroke(
                    Rect::new(
                        bounds.x + 3.,
                        bounds.y + 3.,
                        bounds.width - 6.,
                        bounds.height - 6.,
                    ),
                    bounds,
                    radius,
                    1.,
                    tokens.text,
                );
            }
            let caption = if bounds.height >= 60. { 22. } else { 0. };
            if bounds.width > 16. && bounds.height > caption + 16. {
                let scale = ((bounds.width - 16.) / page.size.width)
                    .min((bounds.height - caption - 16.) / page.size.height)
                    .clamp(0.01, 1.);
                let paper = Rect::new(
                    bounds.x + (bounds.width - page.size.width * scale) * 0.5,
                    bounds.y + (bounds.height - caption - page.size.height * scale) * 0.5,
                    page.size.width * scale,
                    page.size.height * scale,
                );
                let origin = Point::new(paper.x, paper.y);
                let area = Rect::new(
                    bounds.x + 6.,
                    bounds.y + 6.,
                    bounds.width - 12.,
                    bounds.height - caption - 12.,
                );
                scene.rounded_fill(paper, area, 0., Color::rgb(255, 255, 255));
                scene
                    .append_view(
                        &transform_page(&page.scene, scale, origin, area).map_err(err)?,
                        Point::ZERO,
                        area,
                    )
                    .map_err(err)?;
                scene.rounded_stroke(paper, area, 0., 1., chrome.surface_border);
            }
            if caption > 0. {
                let mut run = TextRun::new(
                    format!("Страница {}", number + 1),
                    Rect::new(
                        bounds.x,
                        bounds.y + bounds.height - caption - 2.,
                        bounds.width,
                        caption,
                    ),
                    if active { tokens.focus } else { tokens.text },
                    13.,
                );
                run.align = TextAlign::Center;
                run.wrap = false;
                run.clip = bounds;
                scene.text(run);
            }
            ui.set_custom_scene(id, scene)?;
            ui.set_automation_name(id, format!("Миниатюра страницы {}", number + 1))?;
        }
        let warnings = self.pdf.as_ref().map_or(0, |p| p.diagnostics().len());
        let zoom = ui
            .runtime
            .bounds(self.parts.canvas)
            .map_or(1., |b| self.effective_zoom(b));
        let mode = if self.zoom.is_some() {
            ""
        } else if self.fit_width {
            " · По ширине"
        } else {
            " · Вся страница"
        };
        let page_label = format!(
            "Страница {} из {}",
            self.page + 1,
            self.document.pages().len()
        );
        let mut status = format!("{page_label}    ·    Масштаб {:.0} %{}", zoom * 100., mode);
        if self.query.is_some() {
            if self.matches.is_empty() {
                status.push_str("    ·    Ничего не найдено");
            } else {
                status.push_str(&format!(
                    "    ·    Совпадение {} из {}",
                    self.hit + 1,
                    self.matches.len()
                ));
            }
        }
        if let Some(pdf) = &self.pdf {
            let notes = pdf
                .annotations()
                .iter()
                .filter(|a| a.page == self.page)
                .count();
            if notes > 0 {
                status.push_str(&format!("    ·    Заметок: {notes}"));
            }
            if warnings > 0 {
                status.push_str(&format!("    ·    Предупреждений: {warnings}"));
            }
        }
        ui.set_label(self.parts.status, status)?;
        ui.set_automation_name(self.parts.canvas, page_label)?;
        for (id, action) in &self.actions {
            let checked = match *action {
                "fit" => Some(self.zoom.is_none() && !self.fit_width),
                "width" => Some(self.zoom.is_none() && self.fit_width),
                "text" => Some(self.text_visible),
                "sidebar" => Some(self.sidebar_visible),
                "actual" => {
                    ui.set_label(*id, format!("{:.0} %", zoom * 100.))?;
                    None
                }
                _ => None,
            };
            if let Some(value) = checked
                && ui.checked(*id) != checked
            {
                ui.set_checked(*id, value)?;
            }
            if matches!(*action, "previous" | "next") {
                let enabled = if *action == "previous" {
                    self.page > 0
                } else {
                    self.page + 1 < self.document.pages().len()
                };
                if ui
                    .button_visual_state(*id)
                    .is_some_and(|s| s.enabled != enabled)
                {
                    ui.set_enabled(*id, enabled)?;
                }
            }
            if matches!(*action, "note" | "find" | "find-prev") {
                let editor = if *action == "note" {
                    self.parts.field_value
                } else {
                    self.parts.search
                };
                let enabled = self.pdf.is_some()
                    && ui
                        .document(editor)
                        .is_some_and(|d| d.composition().is_none() && !d.text().trim().is_empty());
                if ui
                    .button_visual_state(*id)
                    .is_some_and(|s| s.enabled != enabled)
                {
                    ui.set_enabled(*id, enabled)?;
                }
            }
        }
        Ok(())
    }
}
