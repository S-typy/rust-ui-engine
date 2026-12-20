//! Retained PDF viewing and print preview over one immutable page snapshot.
use crate::{
    ControlError, Controls, EditorSettings,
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
                    GridTrack::Px(36.0),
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
                    grid_columns: Self::pdf_columns(),
                    gap: 3.0,
                    ..row(1)
                },
            )?;
            let mut actions = Vec::new();
            for (column, title, action) in [
                (1, "←", "previous"),
                (2, "→", "next"),
                (4, "Go", "goto"),
                (5, "−", "zoom-out"),
                (6, "+", "zoom-in"),
                (7, "Fit", "fit"),
                (9, "Find", "find"),
                (10, "Bookmark", "bookmark"),
                (11, "По ширине", "width"),
                (13, "Текст страницы", "text"),
            ] {
                let id = ui.button(
                    toolbar,
                    title,
                    None,
                    LayoutStyle {
                        grid_column: GridPlacement {
                            start: Some(column),
                            span: 1,
                        },
                        grid_row: GridPlacement {
                            start: Some(1),
                            span: 1,
                        },
                        ..Default::default()
                    },
                )?;
                if let Some(icon) = match action {
                    "previous" => Some(crate::IconSymbol::ChevronLeft),
                    "next" => Some(crate::IconSymbol::ChevronRight),
                    "zoom-in" => Some(crate::IconSymbol::Add),
                    "zoom-out" => Some(crate::IconSymbol::Remove),
                    _ => None,
                } {
                    ui.set_label(id, "")?;
                    ui.set_automation_name(id, title)?;
                    ui.set_button_icon(id, Some(crate::ButtonIcon::new(icon)))?;
                    ui.set_button_style(
                        id,
                        crate::ButtonStyle {
                            padding: Some(Edges::all(6.)),
                            ..Default::default()
                        },
                    )?;
                }
                actions.push((id, action));
            }
            let page_number = ui.text_box(
                toolbar,
                "Page number",
                "1",
                LayoutStyle {
                    grid_column: GridPlacement {
                        start: Some(3),
                        span: 1,
                    },
                    grid_row: GridPlacement {
                        start: Some(1),
                        span: 1,
                    },
                    ..Default::default()
                },
            )?;
            let search = ui.text_box(
                toolbar,
                "Search document",
                "",
                LayoutStyle {
                    grid_column: GridPlacement {
                        start: Some(8),
                        span: 1,
                    },
                    grid_row: GridPlacement {
                        start: Some(1),
                        span: 1,
                    },
                    ..Default::default()
                },
            )?;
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
                        GridTrack::Px(100.0),
                        GridTrack::Fr(1.0),
                        GridTrack::Px(100.0),
                        GridTrack::Px(100.0),
                    ],
                    gap: 4.0,
                    ..row(3)
                },
            )?;
            let field_value = ui.text_box(
                fields,
                "Field value or annotation text",
                "",
                LayoutStyle {
                    grid_column: GridPlacement {
                        start: Some(2),
                        span: 1,
                    },
                    grid_row: GridPlacement {
                        start: Some(1),
                        span: 1,
                    },
                    ..Default::default()
                },
            )?;
            for (column, title, action) in [
                (1, "Next field", "field-next"),
                (3, "Apply field", "field-apply"),
                (4, "Add note", "note"),
            ] {
                let id = ui.button(
                    fields,
                    title,
                    None,
                    LayoutStyle {
                        grid_column: GridPlacement {
                            start: Some(column),
                            span: 1,
                        },
                        grid_row: GridPlacement {
                            start: Some(1),
                            span: 1,
                        },
                        ..Default::default()
                    },
                )?;
                actions.push((id, action));
            }
            let page_text = ui.text_box(root, "Extracted page text", "", row(4))?;
            ui.set_editor_settings(
                page_text,
                EditorSettings {
                    is_read_only: true,
                    ..Default::default()
                },
            )?;
            let status = ui.label(root, "", row(5))?;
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
    fn pdf_columns() -> Vec<GridTrack> {
        vec![
            GridTrack::Px(50.0),
            GridTrack::Px(50.0),
            GridTrack::Px(60.0),
            GridTrack::Px(52.0),
            GridTrack::Px(46.0),
            GridTrack::Px(46.0),
            GridTrack::Px(48.0),
            GridTrack::Fr(1.0),
            GridTrack::Px(64.0),
            GridTrack::Px(88.0),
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
        Self::set_part(ui, fields, pdf, |_| {})?;
        Self::set_part(ui, self.parts.search, pdf, |_| {})?;
        Self::set_part(ui, self.parts.page_text, pdf || self.text_visible, |_| {})?;
        let mut style = ui
            .runtime
            .tree()
            .node(self.parts.root)
            .unwrap()
            .props
            .style
            .clone();
        style.grid_rows[2] = GridTrack::Px(if pdf { 38. } else { 0. });
        style.grid_rows[3] = GridTrack::Px(if pdf || self.text_visible { 40. } else { 0. });
        ui.runtime.apply(Mutation::SetStyle {
            node: self.parts.root,
            style,
        })?;
        Self::set_part(ui, toolbar, true, |style| {
            // Retain the same column numbers for the common actions in both modes.
            style.grid_columns = if pdf {
                Self::pdf_columns()
            } else {
                vec![
                    GridTrack::Px(40.),
                    GridTrack::Px(40.),
                    GridTrack::Px(58.),
                    GridTrack::Px(94.),
                    GridTrack::Px(40.),
                    GridTrack::Px(40.),
                    GridTrack::Px(102.),
                    GridTrack::Px(0.),
                    GridTrack::Px(0.),
                    GridTrack::Px(0.),
                    GridTrack::Px(112.),
                    GridTrack::Fr(1.),
                    GridTrack::Px(148.),
                ]
            };
        })?;
        for &(id, action) in &self.actions {
            match action {
                "find" | "bookmark" => Self::set_part(ui, id, pdf, |_| {})?,
                "width" | "text" => Self::set_part(ui, id, !pdf, |_| {})?,
                "goto" => ui.set_label(id, if pdf { "Go" } else { "Перейти" })?,
                "fit" => {
                    ui.set_label(id, if pdf { "Fit" } else { "Вписать" })?;
                    ui.set_automation_name(id, "Fit")?;
                }
                _ => {}
            }
        }
        Ok(())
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
        let document = pdf.print_document().map_err(err)?;
        self.bump()?;
        self.pdf = Some(pdf);
        self.document = document;
        self.configure_mode(ui)?;
        self.page = 0;
        self.field = 0;
        self.bookmark = 0;
        self.offset = Point::ZERO;
        self.matches.clear();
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
            return Err(err("Apply or cancel the field/note draft first"));
        }
        Ok(())
    }
    fn load_field(&mut self, ui: &mut Controls) -> Result<(), ControlError> {
        let field = self.pdf.as_ref().and_then(|p| p.fields().get(self.field));
        let name = field.map_or_else(
            || "Field value or annotation text".to_owned(),
            |field| format!("PDF field {}", field.name),
        );
        self.field_loaded = self
            .pdf
            .as_ref()
            .and_then(|p| p.fields().get(self.field))
            .map_or(String::new(), |f| f.value.clone());
        ui.set_editor_value(self.parts.field_value, &self.field_loaded)?;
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
            return Err(err("Finish composition first"));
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
        self.page = page;
        self.offset = Point::ZERO;
        ui.set_editor_value(self.parts.page_number, &(page + 1).to_string())?;
        self.update_text(ui)
    }
    fn update_text(&mut self, ui: &mut Controls) -> Result<(), ControlError> {
        if self.last_text_page == Some(self.page) {
            return Ok(());
        }
        let text = self.pdf.as_ref().map_or_else(
            || {
                self.document.pages()[self.page]
                    .scene
                    .texts
                    .iter()
                    .map(|t| t.text.as_str())
                    .collect::<Vec<_>>()
                    .join(" ")
            },
            |p| {
                p.pages()[self.page]
                    .text
                    .iter()
                    .map(|t| t.text.as_str())
                    .collect::<Vec<_>>()
                    .join(" ")
            },
        );
        let mut text = text.replace(['\n', '\r'], " ");
        if text.len() > 1024 * 1024 {
            let mut end = 1024 * 1024 - 100;
            while !text.is_char_boundary(end) {
                end -= 1;
            }
            text.truncate(end);
            text.push_str(
                " […] Extracted-text preview truncated; document and search remain intact.",
            );
        }
        ui.set_editor_value(self.parts.page_text, &text)?;
        ui.set_editor_value(self.parts.page_number, &(self.page + 1).to_string())?;
        self.last_text_page = Some(self.page);
        Ok(())
    }
    pub fn activate(&mut self, ui: &mut Controls, id: WidgetId) -> Result<bool, ControlError> {
        if let Some(index) = self.thumbnails.iter().position(|i| *i == id) {
            let page = self.page / 4 * 4 + index;
            if page < self.document.pages().len() {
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
            "goto" => {
                let page = ui
                    .document(self.parts.page_number)
                    .unwrap()
                    .text()
                    .parse::<usize>()
                    .map_err(err)?;
                self.set_page(
                    ui,
                    page.checked_sub(1).ok_or_else(|| err("Pages start at 1"))?,
                )?;
            }
            "zoom-in" => self.zoom_by(ui, 1.25, None),
            "zoom-out" => self.zoom_by(ui, 1.0 / 1.25, None),
            "text" if self.pdf.is_none() => {
                self.text_visible = !self.text_visible;
                self.configure_mode(ui)?;
                ui.set_label(
                    id,
                    if self.text_visible {
                        "Скрыть текст"
                    } else {
                        "Текст страницы"
                    },
                )?;
            }
            "width" | "fit" => {
                self.fit_width = action == "width";
                self.zoom = None;
                self.offset = Point::ZERO;
            }
            "find" => {
                let needle = ui.document(self.parts.search).unwrap().text();
                if let Some(pdf) = &self.pdf {
                    let hits = pdf.search(needle).map_err(err)?;
                    self.hit = if hits.len() == self.matches.len()
                        && !hits.is_empty()
                        && hits.iter().zip(&self.matches).all(|(a, b)| {
                            a.page == b.page && a.item == b.item && a.byte_range == b.byte_range
                        }) {
                        (self.hit + 1) % hits.len()
                    } else {
                        0
                    };
                    self.matches = hits;
                    if let Some(hit) = self.matches.get(self.hit) {
                        self.set_page(ui, hit.page)?;
                    }
                }
            }
            "bookmark" => {
                if let Some(pdf) = &self.pdf
                    && !pdf.bookmarks().is_empty()
                {
                    let page = pdf.bookmarks()[self.bookmark % pdf.bookmarks().len()].page;
                    self.bookmark += 1;
                    self.set_page(ui, page)?;
                }
            }
            "field-next" => {
                self.guard_field(ui)?;
                if let Some(pdf) = &self.pdf
                    && !pdf.fields().is_empty()
                {
                    self.field = (self.field + 1) % pdf.fields().len();
                    let f = pdf.fields()[self.field].clone();
                    self.set_page(ui, f.page)?;
                    self.load_field(ui)?;
                }
            }
            "field-apply" | "note" => {
                if ui
                    .document(self.parts.field_value)
                    .is_some_and(|d| d.composition().is_some())
                {
                    return Err(err("Finish composition first"));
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
                    next.add_annotation(self.page, Rect::new(20.0, 20.0, 24.0, 24.0), &value)
                        .map_err(err)?;
                }
                let document = next.print_document().map_err(err)?;
                self.bump()?;
                self.pdf = Some(next);
                self.document = document;
                self.field_loaded = value;
                ui.set_editor_value(self.parts.field_value, &self.field_loaded)?;
                self.last_text_page = None;
            }
            _ => {}
        }
        self.update_text(ui)?;
        Ok(true)
    }
    pub fn input(&mut self, ui: &mut Controls, event: &InputEvent) -> Result<bool, ControlError> {
        if ui.runtime.focused() == Some(self.parts.field_value)
            && ui.is_enabled(self.parts.field_value)
            && matches!(
                event,
                InputEvent::KeyDown {
                    key: Key::Escape,
                    ..
                }
            )
            && ui
                .document(self.parts.field_value)
                .is_none_or(|d| d.composition().is_none())
        {
            self.cancel_field_draft(ui)?;
            return Ok(true);
        }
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
        let tokens = ui.theme().tokens();
        if let Some(bounds) = ui.runtime.bounds(self.parts.canvas) {
            let page = &self.document.pages()[self.page];
            let scale = self.effective_zoom(bounds);
            self.offset = self.limit_offset(bounds, scale, self.offset);
            let base = self.centered_origin(bounds, scale);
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
            if let Some(hit) = self.matches.get(self.hit).filter(|h| h.page == self.page) {
                let r = hit.bounds;
                scene.rounded_stroke(
                    Rect::new(
                        origin.x + r.x * scale,
                        origin.y + r.y * scale,
                        r.width * scale,
                        r.height * scale,
                    ),
                    bounds,
                    0.0,
                    2.0,
                    tokens.focus,
                );
            }
            if let Some(pdf) = &self.pdf {
                for a in pdf.annotations().iter().filter(|a| a.page == self.page) {
                    scene.rounded_fill(
                        Rect::new(
                            origin.x + a.bounds.x * scale,
                            origin.y + a.bounds.y * scale,
                            24.0 * scale,
                            24.0 * scale,
                        ),
                        bounds,
                        3.0,
                        tokens.selected,
                    );
                }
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
            Self::set_part(ui, id, page.is_some(), |_| {})?;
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
            scene.rounded_stroke(bounds, bounds, radius, if active { 2. } else { 1. }, edge);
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
                    (number + 1).to_string(),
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
            ui.set_automation_name(id, format!("Page {} thumbnail", number + 1))?;
        }
        let warnings = self.pdf.as_ref().map_or(0, |p| p.diagnostics().len());
        let zoom = ui
            .runtime
            .bounds(self.parts.canvas)
            .map_or(1., |b| self.effective_zoom(b));
        ui.set_label(
            self.parts.status,
            if self.pdf.is_none() {
                let mode = if self.zoom.is_some() {
                    ""
                } else if self.fit_width {
                    " · По ширине"
                } else {
                    " · Вся страница"
                };
                format!(
                    "Страница {} из {}    ·    Масштаб {:.0} %{}",
                    self.page + 1,
                    self.document.pages().len(),
                    zoom * 100.,
                    mode
                )
            } else {
                format!(
                    "Page {}/{} · {} search matches · {} diagnostics",
                    self.page + 1,
                    self.document.pages().len(),
                    self.matches.len(),
                    warnings
                )
            },
        )?;
        ui.set_automation_name(
            self.parts.canvas,
            format!(
                "Document page {} of {}. Extracted text is available below the page.",
                self.page + 1,
                self.document.pages().len()
            ),
        )?;
        for (id, action) in &self.actions {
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
            if matches!(*action, "field-next" | "field-apply") {
                ui.set_enabled(
                    *id,
                    self.pdf.as_ref().is_some_and(|p| !p.fields().is_empty()),
                )?;
            }
            if matches!(*action, "note" | "find" | "bookmark") {
                ui.set_enabled(*id, self.pdf.is_some())?;
            }
        }
        Ok(())
    }
}
