//! Retained rich-document editor with a paragraph editing surface and a
//! paginated formatted preview. The code view edits the validated JSON model.
//! Native text input and IME use the existing TextBox; formatted clipboard
//! operations use validated fragments and versioned asynchronous destinations.
mod clipboard;
use crate::rich_document::*;
use crate::{
    ButtonChrome, ControlError, Controls, IconSymbol, SelectionItem, SurfaceKind, TextStyle,
};
pub use clipboard::RichClipboardTarget;
use rust_desktop_ui_core::{
    Axis, DrawCommand, GridPlacement, GridTrack, InputEvent, Key, LayoutKind, LayoutStyle, Length,
    Point, Rect, Scene, WidgetId,
};
use rust_desktop_ui_core::{Color, Edges, Mutation, PointerButton, SurfaceShadow};
use rust_desktop_ui_text::{Selection, TextDocument, TextEngine};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RichEditorView {
    Document,
    Code,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RichFormat {
    Bold,
    Italic,
    Underline,
}
#[derive(Clone, Copy, Debug)]
pub struct RichEditorParts {
    pub container: WidgetId,
    pub editor: WidgetId,
    pub preview: WidgetId,
    pub status: WidgetId,
    pub previous: WidgetId,
    pub next: WidgetId,
    pub bold: WidgetId,
    pub italic: WidgetId,
    pub underline: WidgetId,
    pub undo: WidgetId,
    pub redo: WidgetId,
    pub code: WidgetId,
    pub apply: WidgetId,
    pub previous_page: WidgetId,
    pub next_page: WidgetId,
}
#[derive(Clone, Debug)]
struct Snapshot {
    document: RichDocument,
    paragraph: usize,
    selection: Selection,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Address {
    Body(usize),
    Cell(usize, usize, usize),
}

pub struct RichEditor {
    pub parts: RichEditorParts,
    document: RichDocument,
    paragraph: usize,
    view: RichEditorView,
    last_text: String,
    last_selection: Selection,
    typing_style: RunStyle,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    layout: DocumentLayout,
    preview_page: usize,
    engine: TextEngine,
    revision: u64,
    outline: WidgetId,
    outline_panel: WidgetId,
    outline_revision: Option<u64>,
    targets: Vec<Vec<(usize, Rect)>>,
    caption: WidgetId,
    page_caption: WidgetId,
    fit: WidgetId,
    fit_width: bool,
    scroll_y: f32,
    reveal_pending: bool,
}
impl RichEditor {
    pub fn mount(
        ui: &mut Controls,
        parent: WidgetId,
        document: RichDocument,
        style: LayoutStyle,
    ) -> Result<Self, ControlError> {
        document.validate().map_err(control_error)?;
        if addresses(&document).is_empty() {
            return Err(control_error(DocumentError::Invalid(
                "editor needs an editable paragraph".into(),
            )));
        }
        let container = ui.transparent_panel(
            parent,
            LayoutStyle {
                kind: LayoutKind::Grid,
                grid_columns: vec![GridTrack::Fr(1.0)],
                grid_rows: vec![GridTrack::Auto, GridTrack::Fr(1.0), GridTrack::Px(26.0)],
                gap: 8.0,
                ..style
            },
        )?;
        let result = (|| {
            let row = |start| GridPlacement {
                start: Some(start),
                span: 1,
            };
            let toolbar = ui.transparent_panel(
                container,
                LayoutStyle {
                    kind: LayoutKind::Wrap(Axis::Horizontal),
                    width: Length::Percent(1.),
                    height: Length::Auto,
                    gap: 3.,
                    padding: Edges::all(5.),
                    grid_row: row(1),
                    ..Default::default()
                },
            )?;
            ui.set_surface(toolbar, SurfaceKind::Card)?;
            let previous = ui.editing_tool(
                toolbar,
                "",
                Some(IconSymbol::ChevronLeft),
                ButtonChrome::Flat,
                false,
            )?;
            let next = ui.editing_tool(
                toolbar,
                "",
                Some(IconSymbol::ChevronRight),
                ButtonChrome::Flat,
                false,
            )?;
            let bold = ui.editing_tool(toolbar, "B", None, ButtonChrome::Flat, true)?;
            let italic = ui.editing_tool(toolbar, "I", None, ButtonChrome::Flat, true)?;
            let underline = ui.editing_tool(toolbar, "U", None, ButtonChrome::Flat, true)?;
            let undo = ui.editing_tool(toolbar, "Отменить", None, ButtonChrome::Flat, false)?;
            let redo = ui.editing_tool(toolbar, "Повторить", None, ButtonChrome::Flat, false)?;
            let code = ui.editing_tool(toolbar, "Код JSON", None, ButtonChrome::Flat, true)?;
            let apply = ui.editing_tool(
                toolbar,
                "Применить",
                Some(IconSymbol::Check),
                ButtonChrome::Primary,
                false,
            )?;
            let fit = ui.editing_tool(toolbar, "По ширине", None, ButtonChrome::Flat, true)?;
            let body = ui.transparent_panel(
                container,
                LayoutStyle {
                    kind: LayoutKind::Grid,
                    grid_columns: vec![GridTrack::Fr(0.36), GridTrack::Fr(0.64)],
                    grid_rows: vec![GridTrack::Fr(1.)],
                    gap: 12.,
                    grid_row: row(2),
                    ..Default::default()
                },
            )?;
            let pane = ui.transparent_panel(
                body,
                LayoutStyle {
                    kind: LayoutKind::Grid,
                    grid_column: row(1),
                    grid_columns: vec![GridTrack::Fr(1.)],
                    grid_rows: vec![GridTrack::Px(26.), GridTrack::Fr(0.43), GridTrack::Fr(0.57)],
                    padding: Edges::all(10.),
                    gap: 6.,
                    ..Default::default()
                },
            )?;
            ui.set_surface(pane, SurfaceKind::Card)?;
            let caption = ui.label(
                pane,
                "Абзац",
                LayoutStyle {
                    grid_row: row(1),
                    ..Default::default()
                },
            )?;
            let heading = TextStyle {
                font_size: Some(14.),
                font_weight: Some(600),
                wrap: false,
                ..Default::default()
            };
            ui.set_text_style(caption, heading)?;
            let editor = ui.text_box(
                pane,
                "Document paragraph",
                paragraph_at(&document, 0).unwrap().plain_text(),
                LayoutStyle {
                    width: Length::Percent(1.),
                    height: Length::Percent(1.),
                    grid_row: row(2),
                    ..Default::default()
                },
            )?;
            ui.set_edit_box_style(
                editor,
                crate::EditBoxStyle {
                    padding: Some(Edges::all(10.)),
                    font_size: Some(15.),
                    ..Default::default()
                },
            )?;
            let outline_panel = ui.transparent_panel(
                pane,
                LayoutStyle {
                    kind: LayoutKind::Grid,
                    grid_columns: vec![GridTrack::Fr(1.)],
                    grid_rows: vec![GridTrack::Px(28.), GridTrack::Fr(1.)],
                    gap: 4.,
                    grid_row: row(3),
                    ..Default::default()
                },
            )?;
            let outline_header = ui.label(
                outline_panel,
                "Содержание",
                LayoutStyle {
                    grid_row: row(1),
                    ..Default::default()
                },
            )?;
            ui.set_text_style(outline_header, heading)?;
            let outline = ui
                .list_box(
                    outline_panel,
                    "Содержание документа",
                    vec![],
                    Default::default(),
                    LayoutStyle {
                        width: Length::Percent(1.),
                        height: Length::Percent(1.),
                        grid_row: row(2),
                        ..Default::default()
                    },
                )?
                .container;
            ui.set_list_item_template(
                outline,
                Some(crate::ListItemTemplate {
                    root: crate::ListTemplateNode {
                        layout: LayoutStyle {
                            width: Length::Percent(1.),
                            height: Length::Percent(1.),
                            padding: Edges {
                                left: 6.,
                                right: 12.,
                                top: 5.,
                                bottom: 0.,
                            },
                            ..Default::default()
                        },
                        kind: crate::ListTemplateKind::Text {
                            source: crate::ListItemTextSource::Text,
                            style: TextStyle {
                                wrap: false,
                                ..Default::default()
                            },
                        },
                    },
                }),
            )?;
            let right = ui.transparent_panel(
                body,
                LayoutStyle {
                    kind: LayoutKind::Grid,
                    grid_column: row(2),
                    grid_columns: vec![GridTrack::Fr(1.)],
                    grid_rows: vec![GridTrack::Px(34.), GridTrack::Fr(1.)],
                    gap: 4.,
                    ..Default::default()
                },
            )?;
            let nav = ui.transparent_panel(
                right,
                LayoutStyle {
                    kind: LayoutKind::Grid,
                    grid_columns: vec![GridTrack::Fr(1.), GridTrack::Px(32.), GridTrack::Px(32.)],
                    gap: 4.,
                    grid_row: row(1),
                    ..Default::default()
                },
            )?;
            let page_caption = ui.label(nav, "Страница", LayoutStyle::default())?;
            ui.set_text_style(page_caption, heading)?;
            let previous_page = ui.editing_tool(
                nav,
                "",
                Some(IconSymbol::ChevronLeft),
                ButtonChrome::Flat,
                false,
            )?;
            let next_page = ui.editing_tool(
                nav,
                "",
                Some(IconSymbol::ChevronRight),
                ButtonChrome::Flat,
                false,
            )?;
            let preview = ui.panel(
                right,
                LayoutStyle {
                    width: Length::Percent(1.),
                    height: Length::Percent(1.),
                    grid_row: row(2),
                    ..Default::default()
                },
            )?;
            ui.set_automation_name(preview, "Formatted document preview")?;
            for (id, label) in [
                (previous_page, "Предыдущая страница"),
                (next_page, "Следующая страница"),
                (previous, "Предыдущий абзац"),
                (next, "Следующий абзац"),
                (bold, "Полужирный · Ctrl+B"),
                (italic, "Курсив · Ctrl+I"),
                (underline, "Подчёркнутый · Ctrl+U"),
                (fit, "Подогнать страницу по ширине"),
            ] {
                ui.set_tooltip(id, label)?;
                ui.set_automation_name(id, label)?;
            }
            let status = ui.label(
                container,
                "",
                LayoutStyle {
                    grid_row: GridPlacement {
                        start: Some(3),
                        span: 1,
                    },
                    ..Default::default()
                },
            )?;
            for (id, name) in [
                (previous, "Previous paragraph"),
                (next, "Next paragraph"),
                (bold, "Bold selection"),
                (italic, "Italic selection"),
                (underline, "Underline selection"),
            ] {
                ui.set_automation_name(id, name)?;
            }
            let parts = RichEditorParts {
                container,
                editor,
                preview,
                status,
                previous,
                next,
                bold,
                italic,
                underline,
                undo,
                redo,
                code,
                apply,
                previous_page,
                next_page,
            };
            let mut engine = TextEngine::new();
            let layout = document.paginate(&mut engine).map_err(control_error)?;
            let last_text = paragraph_at(&document, 0).unwrap().plain_text();
            let last_selection = Selection {
                anchor: last_text.len(),
                focus: last_text.len(),
            };
            let typing_style = paragraph_at(&document, 0)
                .unwrap()
                .style_at(last_selection.focus);
            let mut value = Self {
                parts,
                document,
                paragraph: 0,
                view: RichEditorView::Document,
                last_text,
                last_selection,
                typing_style,
                undo: Vec::new(),
                redo: Vec::new(),
                layout,
                preview_page: 0,
                engine,
                revision: 0,
                outline,
                outline_panel,
                caption,
                page_caption,
                fit,
                fit_width: false,
                scroll_y: 0.,
                reveal_pending: true,
                outline_revision: None,
                targets: Vec::new(),
            };
            value.refresh(ui)?;
            Ok(value)
        })();
        if result.is_err() {
            let _ = ui.remove(container);
        }
        result
    }
    pub fn document(&self) -> &RichDocument {
        &self.document
    }
    pub fn view(&self) -> RichEditorView {
        self.view
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn paragraph_index(&self) -> usize {
        self.paragraph
    }
    pub fn page_count(&self) -> usize {
        self.layout.pages.len()
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    fn require_committed(&self, ui: &Controls) -> Result<(), ControlError> {
        if ui
            .document(self.parts.editor)
            .is_some_and(|d| d.composition().is_some())
        {
            Err(control_error(DocumentError::CompositionActive))
        } else {
            Ok(())
        }
    }
    fn snapshot(&self) -> Snapshot {
        Snapshot {
            document: self.document.clone(),
            paragraph: self.paragraph,
            selection: self.last_selection,
        }
    }
    fn remember(&mut self, before: Snapshot) {
        self.undo.push(before);
        self.redo.clear();
        trim_history(&mut self.undo, &mut self.redo);
        self.revision = self.revision.wrapping_add(1);
    }
    fn repaginate(&mut self) -> Result<(), ControlError> {
        self.layout = self
            .document
            .paginate(&mut self.engine)
            .map_err(control_error)?;
        self.preview_page = self.preview_page.min(self.layout.pages.len() - 1);
        Ok(())
    }
    /// Observe text committed by the native editor. Preedit never changes the
    /// model. Formatting outside the changed grapheme range remains intact.
    pub fn sync(&mut self, ui: &mut Controls) -> Result<bool, ControlError> {
        let requested = ui
            .selected_keys(self.outline)
            .and_then(|keys| keys.first())
            .and_then(|k| k.parse::<usize>().ok())
            .filter(|i| *i != self.paragraph);
        let changed = self.sync_text(ui)?;
        if let Some(index) = requested
            && self.view == RichEditorView::Document
        {
            self.require_committed(ui)?;
            self.navigate(ui, index)?;
        }
        Ok(changed)
    }
    fn sync_text(&mut self, ui: &mut Controls) -> Result<bool, ControlError> {
        let host = ui
            .document(self.parts.editor)
            .ok_or_else(|| ControlError::Invalid("Missing document editor".into()))?;
        if self.view == RichEditorView::Code || host.composition().is_some() {
            return Ok(false);
        }
        let current = host.text().to_owned();
        let selection = host.selection();
        if current == self.last_text {
            if selection != self.last_selection {
                self.typing_style = paragraph_at(&self.document, self.paragraph)
                    .unwrap()
                    .style_at(selection.focus);
            }
            self.last_selection = selection;
            return Ok(false);
        }
        let (range, replacement) = text_difference(&self.last_text, &current);
        let before = self.snapshot();
        let mut candidate = self.document.clone();
        paragraph_mut(&mut candidate, self.paragraph)
            .ok_or_else(|| ControlError::Invalid("Missing paragraph".into()))?
            .replace(range, replacement, self.typing_style.clone())
            .map_err(control_error)?;
        candidate.validate().map_err(control_error)?;
        let layout = candidate
            .paginate(&mut self.engine)
            .map_err(control_error)?;
        self.document = candidate;
        self.layout = layout;
        self.remember(before);
        self.last_text = current;
        self.last_selection = selection;
        self.refresh(ui)?;
        Ok(true)
    }
    pub fn format(&mut self, ui: &mut Controls, format: RichFormat) -> Result<(), ControlError> {
        self.require_committed(ui)?;
        self.sync(ui)?;
        if self.view != RichEditorView::Document {
            return Err(ControlError::Invalid(
                "Formatting requires document view".into(),
            ));
        }
        let selection = ui.document(self.parts.editor).unwrap().selection();
        let p = paragraph_at(&self.document, self.paragraph).unwrap();
        let mut style = p.style_at(selection.range().start);
        match format {
            RichFormat::Bold => style.bold = !style.bold,
            RichFormat::Italic => style.italic = !style.italic,
            RichFormat::Underline => style.underline = !style.underline,
        };
        self.typing_style = style.clone();
        if !selection.is_empty() {
            let before = self.snapshot();
            let mut candidate = self.document.clone();
            paragraph_mut(&mut candidate, self.paragraph)
                .unwrap()
                .map_styles(selection.range(), |current| match format {
                    RichFormat::Bold => current.bold = style.bold,
                    RichFormat::Italic => current.italic = style.italic,
                    RichFormat::Underline => current.underline = style.underline,
                })
                .map_err(control_error)?;
            let layout = candidate
                .paginate(&mut self.engine)
                .map_err(control_error)?;
            self.document = candidate;
            self.layout = layout;
            self.remember(before);
        }
        self.refresh(ui)
    }
    pub fn select_paragraph(
        &mut self,
        ui: &mut Controls,
        index: usize,
    ) -> Result<(), ControlError> {
        self.require_committed(ui)?;
        self.sync(ui)?;
        if self.view != RichEditorView::Document {
            return Err(ControlError::Invalid(
                "Apply or cancel code view first".into(),
            ));
        }
        self.navigate(ui, index)
    }
    fn navigate(&mut self, ui: &mut Controls, index: usize) -> Result<(), ControlError> {
        if paragraph_at(&self.document, index).is_none() {
            return Err(ControlError::Invalid("Paragraph index".into()));
        }
        self.paragraph = index;
        self.last_selection = Selection::default();
        self.load_host(ui)?;
        self.refresh(ui)
    }
    pub fn set_view(
        &mut self,
        ui: &mut Controls,
        view: RichEditorView,
    ) -> Result<(), ControlError> {
        self.require_committed(ui)?;
        self.sync(ui)?;
        if view == self.view {
            return Ok(());
        }
        if view == RichEditorView::Code {
            ui.set_editor_value(
                self.parts.editor,
                &self.document.to_json().map_err(control_error)?,
            )?;
            ui.set_automation_name(self.parts.editor, "Rich document JSON code")?;
        } else {
            self.load_host(ui)?;
        }
        self.view = view;
        self.refresh(ui)
    }
    /// Code changes replace the model only after JSON, references and complete
    /// pagination succeed. On error the draft and accepted document both remain.
    pub fn apply_code(&mut self, ui: &mut Controls) -> Result<(), ControlError> {
        self.require_committed(ui)?;
        if self.view != RichEditorView::Code {
            return Ok(());
        }
        let candidate = RichDocument::from_json(ui.document(self.parts.editor).unwrap().text())
            .map_err(control_error)?;
        if addresses(&candidate).is_empty() {
            return Err(ControlError::Invalid("Editor needs a paragraph".into()));
        }
        let layout = candidate
            .paginate(&mut self.engine)
            .map_err(control_error)?;
        let before = self.snapshot();
        self.document = candidate;
        self.layout = layout;
        self.remember(before);
        self.paragraph = self.paragraph.min(addresses(&self.document).len() - 1);
        self.last_selection = Selection::default();
        self.view = RichEditorView::Document;
        self.load_host(ui)?;
        self.refresh(ui)
    }
    /// Load imported content as one undoable operation; external I/O is app-owned.
    pub fn replace_document(
        &mut self,
        ui: &mut Controls,
        document: RichDocument,
    ) -> Result<(), ControlError> {
        self.require_document_view()?;
        self.require_committed(ui)?;
        self.sync(ui)?;
        document.validate().map_err(control_error)?;
        if addresses(&document).is_empty() {
            return Err(ControlError::Invalid("Editor needs a paragraph".into()));
        }
        let layout = document.paginate(&mut self.engine).map_err(control_error)?;
        let before = self.snapshot();
        self.document = document;
        self.layout = layout;
        self.remember(before);
        self.paragraph = 0;
        self.last_selection = Selection::default();
        self.view = RichEditorView::Document;
        self.load_host(ui)?;
        self.refresh(ui)
    }
    pub fn undo(&mut self, ui: &mut Controls) -> Result<bool, ControlError> {
        self.require_document_view()?;
        self.require_committed(ui)?;
        self.sync(ui)?;
        let Some(previous) = self.undo.pop() else {
            return Ok(false);
        };
        let current = self.snapshot();
        self.restore(ui, previous)?;
        self.redo.push(current);
        trim_history(&mut self.undo, &mut self.redo);
        self.refresh(ui)?;
        Ok(true)
    }
    pub fn redo(&mut self, ui: &mut Controls) -> Result<bool, ControlError> {
        self.require_document_view()?;
        self.require_committed(ui)?;
        self.sync(ui)?;
        let Some(next) = self.redo.pop() else {
            return Ok(false);
        };
        let current = self.snapshot();
        self.restore(ui, next)?;
        self.undo.push(current);
        trim_history(&mut self.undo, &mut self.redo);
        self.refresh(ui)?;
        Ok(true)
    }
    fn restore(&mut self, ui: &mut Controls, snapshot: Snapshot) -> Result<(), ControlError> {
        self.document = snapshot.document;
        self.paragraph = snapshot.paragraph;
        self.last_selection = snapshot.selection;
        self.view = RichEditorView::Document;
        self.repaginate()?;
        self.revision = self.revision.wrapping_add(1);
        // The caller publishes toolbar availability after transferring the
        // snapshot between both history stacks.
        self.load_host(ui)
    }
    fn load_host(&mut self, ui: &mut Controls) -> Result<(), ControlError> {
        self.reveal_pending = true;
        self.last_text = paragraph_at(&self.document, self.paragraph)
            .unwrap()
            .plain_text();
        ui.set_editor_value(self.parts.editor, &self.last_text)?;
        let selection = self.last_selection;
        if selection.anchor <= self.last_text.len() && selection.focus <= self.last_text.len() {
            ui.set_editor_selection(self.parts.editor, selection.anchor, selection.focus)?;
        }
        self.typing_style = paragraph_at(&self.document, self.paragraph)
            .unwrap()
            .style_at(selection.focus);
        ui.set_automation_name(
            self.parts.editor,
            format!("Document paragraph {}", self.paragraph + 1),
        )?;
        Ok(())
    }
    /// Call before Controls::dispatch. Other events continue through the shared
    /// editor, including selection, clipboard, composition and accessibility.
    pub fn handle_event(
        &mut self,
        ui: &mut Controls,
        event: &InputEvent,
    ) -> Result<bool, ControlError> {
        if ui.runtime.captured().is_none()
            && ui.is_enabled(self.parts.preview)
            && let Some(bounds) = ui.runtime.bounds(self.parts.preview)
        {
            let frame = self.page_frame(bounds);
            match event {
                InputEvent::Wheel {
                    position, delta, ..
                } if frame.max_scroll > 0.
                    && delta.y.is_finite()
                    && ui.runtime.hit_test(*position) == Some(self.parts.preview) =>
                {
                    self.scroll_y = (self.scroll_y + delta.y).clamp(0., frame.max_scroll);
                    self.refresh(ui)?;
                    return Ok(true);
                }
                InputEvent::PointerDown {
                    position,
                    button: PointerButton::Primary,
                    ..
                } if self.view == RichEditorView::Document
                    && ui.is_enabled(self.parts.editor)
                    && ui.runtime.hit_test(*position) == Some(self.parts.preview) =>
                {
                    if let Some((index, _)) = self
                        .targets
                        .get(self.preview_page)
                        .into_iter()
                        .flatten()
                        .copied()
                        .find(|(_, b)| frame.project(*b).contains(position.x, position.y))
                    {
                        self.select_paragraph(ui, index)?;
                        ui.runtime.apply(Mutation::Focus(Some(self.parts.editor)))?;
                        return Ok(true);
                    }
                }
                _ => {}
            }
        }
        if ui.runtime.focused() != Some(self.parts.editor) {
            return Ok(false);
        }
        // Document editing has no business-value rollback on Escape. Only the
        // transient composition is canceled; document undo is explicit.
        if matches!(
            event,
            InputEvent::KeyDown {
                key: Key::Escape,
                ..
            }
        ) {
            ui.cancel_preedit();
            return Ok(true);
        }
        if self.view == RichEditorView::Code {
            return Ok(false);
        }
        if let InputEvent::KeyDown {
            key: Key::Character(key),
            modifiers,
            ..
        } = event
            && (modifiers.control || modifiers.super_key)
            && !modifiers.alt
        {
            match key.to_lowercase().as_str() {
                "z" => {
                    if modifiers.shift {
                        self.redo(ui)?;
                    } else {
                        self.undo(ui)?;
                    }
                }
                "y" => {
                    self.redo(ui)?;
                }
                "b" => self.format(ui, RichFormat::Bold)?,
                "i" => self.format(ui, RichFormat::Italic)?,
                "u" => self.format(ui, RichFormat::Underline)?,
                _ => return Ok(false),
            }
            return Ok(true);
        }
        Ok(false)
    }
    /// Pass each activated widget from the application queue; unrelated IDs are
    /// left to other components. The component never drains shared event queues.
    pub fn activate(&mut self, ui: &mut Controls, id: WidgetId) -> Result<bool, ControlError> {
        let p = self.parts;
        let edits = [
            p.bold,
            p.italic,
            p.underline,
            p.previous,
            p.next,
            p.undo,
            p.redo,
            p.code,
            p.apply,
        ];
        if id == self.fit {
            self.set_fit_width(ui, !self.fit_width)?;
            return Ok(true);
        }
        if !edits.contains(&id) && id != p.previous_page && id != p.next_page {
            return Ok(false);
        }
        let action = (|| -> Result<(), ControlError> {
            if id == p.bold {
                self.format(ui, RichFormat::Bold)?;
            } else if id == p.italic {
                self.format(ui, RichFormat::Italic)?;
            } else if id == p.underline {
                self.format(ui, RichFormat::Underline)?;
            } else if id == p.previous {
                self.select_paragraph(ui, self.paragraph.saturating_sub(1))?;
            } else if id == p.next {
                self.select_paragraph(
                    ui,
                    (self.paragraph + 1).min(addresses(&self.document).len() - 1),
                )?;
            } else if id == p.undo {
                self.undo(ui)?;
            } else if id == p.redo {
                self.redo(ui)?;
            } else if id == p.code {
                self.set_view(
                    ui,
                    if self.view == RichEditorView::Code {
                        RichEditorView::Document
                    } else {
                        RichEditorView::Code
                    },
                )?;
            } else if id == p.apply {
                self.apply_code(ui)?;
            } else if id == p.previous_page {
                self.preview_page = self.preview_page.saturating_sub(1);
                self.scroll_y = 0.;
                self.reveal_pending = false;
                self.refresh(ui)?;
            } else if id == p.next_page {
                self.preview_page = (self.preview_page + 1).min(self.layout.pages.len() - 1);
                self.scroll_y = 0.;
                self.reveal_pending = false;
                self.refresh(ui)?;
            }
            Ok(())
        })();
        // A toolbar click transfers focus to its button. Return it to the text
        // surface for editing actions, including a failed Code Apply, so typing
        // continues in the retained selection/draft. Page browsing keeps focus.
        if edits.contains(&id) && ui.is_enabled(p.editor) {
            ui.runtime
                .apply(rust_desktop_ui_core::Mutation::Focus(Some(p.editor)))?;
        }
        action?;
        Ok(true)
    }
    fn require_document_view(&self) -> Result<(), ControlError> {
        if self.view != RichEditorView::Document {
            return Err(ControlError::Invalid(
                "Apply or cancel the Code draft before changing the document".into(),
            ));
        }
        Ok(())
    }
    /// Fit the page to the available width. A tall page scrolls within its preview.
    pub fn set_fit_width(&mut self, ui: &mut Controls, enabled: bool) -> Result<(), ControlError> {
        if self.fit_width != enabled {
            self.fit_width = enabled;
            self.scroll_y = 0.;
        }
        self.refresh(ui)
    }

    fn page_frame(&self, bounds: Rect) -> PageFrame {
        let page = &self.document.page;
        let mut scale = ((bounds.width - 32.) / page.width).clamp(0.01, 1.);
        if !self.fit_width {
            scale = scale.min(((bounds.height - 32.) / page.height).max(0.01));
        }
        let width = page.width * scale;
        let height = page.height * scale;
        let max_scroll = (height + 32. - bounds.height).max(0.);
        PageFrame {
            scale,
            max_scroll,
            paper: Rect::new(
                bounds.x + (bounds.width - width) * 0.5,
                bounds.y + 16. - self.scroll_y.min(max_scroll),
                width,
                height,
            ),
        }
    }

    fn refresh_outline(
        &mut self,
        ui: &mut Controls,
        items: &[Address],
    ) -> Result<(), ControlError> {
        if self.outline_revision != Some(self.revision) {
            let mut rows = Vec::with_capacity(items.len());
            for (i, &address) in items.iter().enumerate() {
                let (prefix, paragraph) = match address {
                    Address::Body(b) => {
                        let RichBlock::Paragraph(p) = &self.document.blocks[b] else {
                            unreachable!()
                        };
                        (format!("{}", i + 1), p)
                    }
                    Address::Cell(b, r, c) => {
                        let RichBlock::Table(t) = &self.document.blocks[b] else {
                            unreachable!()
                        };
                        (format!("{} × {}", r + 1, c + 1), &t.rows[r][c])
                    }
                };
                let text = paragraph.plain_text();
                let mut summary = text.split_whitespace().collect::<Vec<_>>().join(" ");
                if summary.is_empty() {
                    summary = "Пустая строка".into();
                }
                if let Some((end, _)) = summary.char_indices().nth(80) {
                    summary.truncate(end);
                    summary.push('…');
                }
                rows.push(SelectionItem::new(
                    i.to_string(),
                    format!("{prefix}    {summary}"),
                ));
            }
            ui.set_selection_items(self.outline, rows)?;
            self.targets = page_targets(&self.document, &self.layout);
            self.outline_revision = Some(self.revision);
        }
        let key = self.paragraph.to_string();
        if ui.selected_keys(self.outline).and_then(|v| v.first()) != Some(&key) {
            ui.set_selected_keys(self.outline, &[key])?;
            ui.virtual_ensure_selection_visible(self.outline, self.paragraph)?;
        }
        // Only realized labels need shaping. The list retains its searchable text.
        if let Some(stats) = ui.list_virtualization_stats(self.outline) {
            for i in stats.range.materialized {
                // The template host clips its single TextBlock.
                if let Some(host) = ui.list_item_content(self.outline, &i.to_string())
                    && let Some(&[label]) = ui.runtime.tree().children(host)
                    && ui
                        .text_display(label)
                        .is_some_and(|s| s.max_lines != Some(1))
                {
                    ui.set_label_inset(label, 14.)?;
                    ui.set_text_display(
                        label,
                        crate::TextDisplaySettings {
                            trimming: crate::TextTrimming::CharacterEllipsis,
                            max_lines: Some(1),
                        },
                    )?;
                }
            }
        }
        Ok(())
    }

    /// Refresh after the normal layout pass so preview geometry follows resize.
    pub fn refresh(&mut self, ui: &mut Controls) -> Result<(), ControlError> {
        self.preview_page = self.preview_page.min(self.layout.pages.len() - 1);
        let items = addresses(&self.document);
        self.refresh_outline(ui, &items)?;
        let document_view = self.view == RichEditorView::Document;
        let caption = match items[self.paragraph] {
            _ if !document_view => "Код документа · JSON".to_owned(),
            Address::Body(_) => format!("Абзац {} из {}", self.paragraph + 1, items.len()),
            Address::Cell(_, r, c) => format!("Таблица · строка {}, столбец {}", r + 1, c + 1),
        };
        ui.set_label(self.caption, caption)?;
        if ui
            .runtime
            .tree()
            .node(self.outline_panel)
            .is_some_and(|node| node.props.collapsed == document_view)
        {
            ui.edit_props(self.outline_panel, |p| p.collapsed = !document_view)?;
            ui.edit_props(self.parts.editor, |p| {
                p.style.grid_row.span = if document_view { 1 } else { 2 }
            })?;
        }
        let p = self.parts;
        let style = if self.last_selection.is_empty() {
            self.typing_style.clone()
        } else {
            paragraph_at(&self.document, self.paragraph)
                .unwrap()
                .style_at(self.last_selection.range().start)
        };
        for (id, on) in [
            (p.bold, document_view && style.bold),
            (p.italic, document_view && style.italic),
            (p.underline, document_view && style.underline),
            (p.code, !document_view),
            (self.fit, self.fit_width),
        ] {
            if ui.checked(id) != Some(on) {
                ui.set_checked(id, on)?;
            }
        }
        ui.set_label(
            p.code,
            if document_view {
                "Код JSON"
            } else {
                "К тексту"
            },
        )?;
        ui.set_automation_name(
            p.code,
            if document_view {
                "Open document code view"
            } else {
                "Cancel code draft and return to document"
            },
        )?;
        ui.set_tooltip(
            p.code,
            if document_view {
                "Редактировать JSON"
            } else {
                "Вернуться без применения изменений"
            },
        )?;
        for (id, enabled) in [
            (p.undo, document_view && self.can_undo()),
            (p.redo, document_view && self.can_redo()),
            (p.bold, document_view),
            (p.italic, document_view),
            (p.underline, document_view),
            (p.previous, document_view && self.paragraph > 0),
            (p.next, document_view && self.paragraph + 1 < items.len()),
            (p.apply, !document_view),
        ] {
            ui.set_enabled(id, enabled)?;
        }
        let mut status = if document_view {
            format!(
                "Фрагмент {} из {}   ·   Размер шрифта {:.0} px",
                self.paragraph + 1,
                items.len(),
                style.size
            )
        } else {
            "Черновик JSON   ·   «К тексту» отменяет изменения кода".into()
        };
        if self.layout.missing_glyphs > 0 {
            status.push_str(&format!(
                "   ·   Отсутствующих глифов {}",
                self.layout.missing_glyphs
            ));
        }
        ui.set_label(p.status, status)?;
        ui.set_text_style(
            p.status,
            TextStyle {
                tone: crate::TextTone::Secondary,
                font_size: Some(13.),
                wrap: false,
                ..Default::default()
            },
        )?;
        if let Some(bounds) = ui.runtime.bounds(p.preview) {
            if self.reveal_pending {
                let target = self.targets.iter().enumerate().find_map(|(page, targets)| {
                    targets
                        .iter()
                        .find(|(i, _)| *i == self.paragraph)
                        .map(|(_, b)| (page, *b))
                });
                if let Some((page, b)) = target {
                    if page != self.preview_page {
                        self.preview_page = page;
                        self.scroll_y = 0.;
                    }
                    let frame = self.page_frame(bounds);
                    let target = frame.project(b);
                    if target.y < bounds.y + 8.
                        || target.y + target.height > bounds.y + bounds.height - 8.
                    {
                        self.scroll_y = (b.y * frame.scale - 24.).clamp(0., frame.max_scroll);
                    }
                }
                self.reveal_pending = false;
            }
            let frame = self.page_frame(bounds);
            self.scroll_y = self.scroll_y.min(frame.max_scroll);
            ui.set_label(
                self.page_caption,
                format!(
                    "Страница {} из {}   ·   {:.0}%",
                    self.preview_page + 1,
                    self.page_count(),
                    frame.scale * 100.
                ),
            )?;
            let tokens = ui.theme().tokens();
            let mut preview = Scene::default();
            let paper = frame.paper;
            preview.rounded_fill(
                bounds,
                bounds,
                7.,
                if ui.theme().is_high_contrast() {
                    tokens.surface
                } else if ui.theme().is_dark() {
                    Color::rgb(38, 39, 42)
                } else {
                    Color::rgb(228, 232, 238)
                },
            );
            preview.rounded_surface(
                paper,
                bounds,
                1.,
                Color::rgb(255, 255, 255),
                Some(SurfaceShadow {
                    offset: Point::new(0., 2.),
                    blur: 8.,
                    opacity: 0.18,
                }),
            );
            let content = transform_scene(
                &self.layout.pages[self.preview_page].scene,
                frame.scale,
                paper.x,
                paper.y,
            )?;
            preview
                .append_view(&content, Point::ZERO, bounds)
                .map_err(|e| ControlError::Invalid(e.to_string()))?;
            preview.rounded_stroke(paper, bounds, 1., 1., tokens.border);
            if document_view
                && let Some((_, b)) = self
                    .targets
                    .get(self.preview_page)
                    .into_iter()
                    .flatten()
                    .find(|(i, _)| *i == self.paragraph)
            {
                let active = frame.project(*b);
                preview.rounded_fill(
                    Rect::new(active.x - 6., active.y, 3., active.height),
                    bounds,
                    1.,
                    tokens.focus,
                );
                if matches!(items[self.paragraph], Address::Cell(..)) {
                    preview.rounded_stroke(active, bounds, 0., 1.5, tokens.focus);
                }
            }
            if frame.max_scroll > 0. && bounds.height > 28. {
                let track = bounds.height - 12.;
                let thumb = (track * bounds.height / (bounds.height + frame.max_scroll)).max(16.);
                preview.rounded_fill(
                    Rect::new(
                        bounds.x + bounds.width - 9.,
                        bounds.y + 6. + (track - thumb) * self.scroll_y / frame.max_scroll,
                        4.,
                        thumb,
                    ),
                    bounds,
                    2.,
                    tokens.muted,
                );
            }
            ui.set_custom_scene(p.preview, preview)?;
        }
        ui.set_enabled(p.previous_page, self.preview_page > 0)?;
        ui.set_enabled(p.next_page, self.preview_page + 1 < self.page_count())?;
        Ok(())
    }
}

struct PageFrame {
    scale: f32,
    paper: Rect,
    max_scroll: f32,
}
impl PageFrame {
    fn project(&self, b: Rect) -> Rect {
        Rect::new(
            self.paper.x + b.x * self.scale,
            self.paper.y + b.y * self.scale,
            b.width * self.scale,
            b.height * self.scale,
        )
    }
}

/// Project the same paragraph fragments and indivisible table rows as pagination.
/// Table rows can be on different pages, so their counters span the entire layout.
fn page_targets(document: &RichDocument, layout: &DocumentLayout) -> Vec<Vec<(usize, Rect)>> {
    let mut next = 0;
    let mut offsets = document
        .blocks
        .iter()
        .map(|block| {
            let first = next;
            next += match block {
                RichBlock::Paragraph(_) => 1,
                RichBlock::Table(t) => t.rows.len() * t.columns.len(),
                RichBlock::Image(_) => 0,
            };
            first
        })
        .collect::<Vec<_>>();
    layout
        .pages
        .iter()
        .map(|page| {
            let mut targets = Vec::new();
            for placement in &page.placements {
                let i = &mut offsets[placement.block];
                match &document.blocks[placement.block] {
                    RichBlock::Paragraph(_) => targets.push((*i, placement.bounds)),
                    RichBlock::Table(table) => {
                        let mut b = placement.bounds;
                        for &width in &table.columns {
                            b.width = width;
                            targets.push((*i, b));
                            b.x += width;
                            *i += 1;
                        }
                    }
                    RichBlock::Image(_) => {}
                }
            }
            targets
        })
        .collect()
}
fn control_error(e: DocumentError) -> ControlError {
    ControlError::Invalid(e.to_string())
}
fn trim_history(undo: &mut Vec<Snapshot>, redo: &mut Vec<Snapshot>) {
    while undo.len() + redo.len() > 64
        || undo
            .iter()
            .chain(redo.iter())
            .map(|s| {
                s.document
                    .media
                    .values()
                    .map(|m| m.bytes.len())
                    .sum::<usize>()
                    + s.document
                        .blocks
                        .iter()
                        .map(|block| match block {
                            RichBlock::Paragraph(p) => {
                                p.runs.iter().map(|r| r.text.len() + 256).sum::<usize>()
                            }
                            RichBlock::Table(t) => t
                                .rows
                                .iter()
                                .flatten()
                                .map(|p| p.runs.iter().map(|r| r.text.len() + 256).sum::<usize>())
                                .sum(),
                            RichBlock::Image(i) => i.alt.len(),
                        })
                        .sum::<usize>()
                    + s.document.blocks.len() * 128
            })
            .sum::<usize>()
            > 64 * 1024 * 1024
    {
        if !undo.is_empty() {
            undo.remove(0);
        } else {
            redo.remove(0);
        }
    }
}
fn addresses(document: &RichDocument) -> Vec<Address> {
    let mut result = Vec::new();
    for (i, b) in document.blocks.iter().enumerate() {
        match b {
            RichBlock::Paragraph(_) => result.push(Address::Body(i)),
            RichBlock::Table(t) => {
                for (r, row) in t.rows.iter().enumerate() {
                    for c in 0..row.len() {
                        result.push(Address::Cell(i, r, c));
                    }
                }
            }
            _ => {}
        }
    }
    result
}
fn paragraph_at(document: &RichDocument, index: usize) -> Option<&Paragraph> {
    match *addresses(document).get(index)? {
        Address::Body(i) => match &document.blocks[i] {
            RichBlock::Paragraph(p) => Some(p),
            _ => None,
        },
        Address::Cell(i, r, c) => match &document.blocks[i] {
            RichBlock::Table(t) => Some(&t.rows[r][c]),
            _ => None,
        },
    }
}
fn paragraph_mut(document: &mut RichDocument, index: usize) -> Option<&mut Paragraph> {
    match *addresses(document).get(index)? {
        Address::Body(i) => match &mut document.blocks[i] {
            RichBlock::Paragraph(p) => Some(p),
            _ => None,
        },
        Address::Cell(i, r, c) => match &mut document.blocks[i] {
            RichBlock::Table(t) => Some(&mut t.rows[r][c]),
            _ => None,
        },
    }
}
fn text_difference<'a>(old: &str, new: &'a str) -> (std::ops::Range<usize>, &'a str) {
    let a = TextDocument::new(old).grapheme_boundaries();
    let b = TextDocument::new(new).grapheme_boundaries();
    let mut prefix = 0;
    while prefix + 1 < a.len()
        && prefix + 1 < b.len()
        && old[a[prefix]..a[prefix + 1]] == new[b[prefix]..b[prefix + 1]]
    {
        prefix += 1;
    }
    let (mut ai, mut bi) = (a.len() - 1, b.len() - 1);
    while ai > prefix && bi > prefix && old[a[ai - 1]..a[ai]] == new[b[bi - 1]..b[bi]] {
        ai -= 1;
        bi -= 1;
    }
    (a[prefix]..a[ai], &new[b[prefix]..b[bi]])
}
fn transform_scene(source: &Scene, scale: f32, x: f32, y: f32) -> Result<Scene, ControlError> {
    if !scale.is_finite() || scale <= 0.0 || !x.is_finite() || !y.is_finite() {
        return Err(ControlError::Invalid(
            "Invalid document preview transform".into(),
        ));
    }
    let rect = |r: Rect| {
        Rect::new(
            x + r.x * scale,
            y + r.y * scale,
            r.width * scale,
            r.height * scale,
        )
    };
    let mut out = Scene::default();
    for command in source.commands() {
        match *command {
            DrawCommand::Rectangle(i) => {
                let r = &source.rectangles[i];
                out.fill(rect(r.bounds), r.color);
            }
            DrawCommand::RoundedRectangle(i) => {
                let r = &source.rounded_rectangles[i];
                if let Some(width) = r.stroke_width {
                    out.rounded_stroke(
                        rect(r.bounds),
                        rect(r.clip),
                        r.radius * scale,
                        width * scale,
                        r.color,
                    );
                } else {
                    out.rounded_surface(
                        rect(r.bounds),
                        rect(r.clip),
                        r.radius * scale,
                        r.color,
                        source.surface_shadow(i).map(|s| s.scaled(scale)),
                    );
                }
            }
            DrawCommand::Text(i) => {
                let mut run = source.texts[i].clone();
                run.bounds = rect(run.bounds);
                run.clip = rect(run.clip);
                run.font_size *= scale;
                let mut spans = source.text_spans(i).to_vec();
                for s in &mut spans {
                    if let Some(font) = &mut s.font {
                        font.size *= scale;
                    }
                    if let Some(size) = &mut s.font_size {
                        *size *= scale;
                    }
                }
                out.styled_text(run, spans)
                    .map_err(|error| ControlError::Invalid(error.into()))?;
            }
            DrawCommand::Image(i) => {
                let mut image = source.images[i].clone();
                image.bounds = rect(image.bounds);
                image.clip = rect(image.clip);
                out.image(image);
            }
            DrawCommand::Ellipse(i) => {
                let r = &source.ellipses[i];
                out.ellipse(
                    rect(r.bounds),
                    rect(r.clip),
                    r.stroke_width.map(|w| w * scale),
                    r.color,
                );
            }
            DrawCommand::StrokePath(i) => {
                let path = &source.stroke_paths[i];
                let segments = path
                    .segments
                    .iter()
                    .map(|s| rust_desktop_ui_core::StrokeSegment {
                        start: Point::new(s.start.x * scale + x, s.start.y * scale + y),
                        end: Point::new(s.end.x * scale + x, s.end.y * scale + y),
                    })
                    .collect::<Vec<_>>();
                out.stroke_path(&segments, rect(path.clip), path.width * scale, path.color);
            }
            DrawCommand::FillPath(i) => {
                let mut path = source.fill_paths[i].clone();
                path.clip = rect(path.clip);
                for p in path.contours.iter_mut().flatten() {
                    *p = Point::new(p.x * scale + x, p.y * scale + y);
                }
                out.fill_path(path)
                    .map_err(|error| ControlError::Invalid(error.into()))?;
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
