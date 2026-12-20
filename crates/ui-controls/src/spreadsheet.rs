//! Virtual spreadsheet viewport and retained formula editor over Workbook.
use crate::{
    ButtonChrome, ButtonIcon, ButtonStyle, ClipboardRequest, ControlError, Controls, IconSymbol,
    SurfaceKind, TextStyle,
};
use rust_desktop_ui_core::*;
use rust_desktop_ui_data::CellValue;
use rust_desktop_ui_data::{
    spreadsheet::{SheetClipboard, SpreadsheetSession},
    workbook::*,
};
use std::collections::BTreeSet;

mod auto_size;
pub use auto_size::{AutoFitAxis, auto_fit_edits};
mod editing;
mod formatting;
mod presentation;
pub use presentation::{CellDisplay, format_cell, format_value};
mod geometry;
mod gestures;
use gestures::{Drag, DragKind};
mod semantics;
use geometry::SheetGeometry;
pub use semantics::{SpreadsheetCell, SpreadsheetHeader, SpreadsheetSemantics};

const TAB_WIDTH: f32 = 106.;
const HEADER: f32 = 28.0;
const ROW_HEADER: f32 = 60.0;
fn err(e: impl ToString) -> ControlError {
    ControlError::Invalid(e.to_string())
}

pub(crate) fn cell_text_run(
    value: String,
    rect: Rect,
    clip: Rect,
    color: Color,
    scale: f32,
) -> TextRun {
    // Keep ordinary rows' 5/2 padding, but yield that space to the glyph line
    // in short imported rows. Fixed padding left only 13px for a 14px font
    // in a 20px row, cutting comma tails and other descenders in UI and print.
    let vertical_padding = (rect.height - 21.0 * scale).clamp(0.0, 7.0 * scale);
    let mut run = TextRun::new(
        value,
        Rect::new(
            rect.x + 6.0 * scale,
            rect.y + vertical_padding * (5.0 / 7.0),
            (rect.width - 12.0 * scale).max(1.0),
            (rect.height - vertical_padding).max(1.0),
        ),
        color,
        14.0 * scale,
    );
    run.clip = clip;
    run
}

/// Static typography shared by the viewport and immutable printed pages.
pub(crate) fn paint_cell_text(
    scene: &mut Scene,
    mut run: TextRun,
    style: Option<&CellStyle>,
) -> Result<(), ControlError> {
    if let Some(style) = style {
        run.weight = if style.bold { 700 } else { 400 };
        run.wrap = style.wrap;
        if let Some(color) = style.foreground {
            run.color = Color::rgb((color >> 16) as u8, (color >> 8) as u8, color as u8);
        }
        if style.italic && !run.text.is_empty() {
            let span = TextSpan {
                range: 0..run.text.len(),
                font: Some(FontDescriptor {
                    size: run.font_size,
                    weight: run.weight,
                    slant: FontSlant::Italic,
                    ..Default::default()
                }),
                font_size: None,
                weight: None,
                color: None,
            };
            return scene.styled_text(run, vec![span]).map_err(err);
        }
    }
    scene.text(run);
    Ok(())
}
#[derive(Clone, Copy, Debug)]
pub struct SpreadsheetParts {
    pub root: WidgetId,
    pub formula: WidgetId,
    pub address: WidgetId,
    pub canvas: WidgetId,
    pub status: WidgetId,
    pub format: WidgetId,
    pub format_apply: WidgetId,
    pub format_code: WidgetId,
    pub format_code_apply: WidgetId,
    pub auto_columns: WidgetId,
    pub auto_rows: WidgetId,
}
pub struct Spreadsheet {
    pub parts: SpreadsheetParts,
    session: SpreadsheetSession,
    actions: Vec<(WidgetId, &'static str)>,
    tab_host: WidgetId,
    tabs: Vec<(WidgetId, Option<usize>)>,
    clipboard: Option<SheetClipboard>,
    requests: Vec<ClipboardRequest>,
    pending_paste: Option<(u64, usize, CellAddress)>,
    first_row: u32,
    first_column: u32,
    anchor: CellAddress,
    loaded: String,
    drag: Option<Drag>,
    viewport: WidgetId,
    formula_home: (WidgetId, LayoutStyle),
    formula_mirror: WidgetId,
    cell_editing: bool,
    culture: crate::UiCulture,
    last_click: Option<(CellAddress, std::time::Instant)>,
}
impl Spreadsheet {
    pub fn mount(
        ui: &mut Controls,
        parent: WidgetId,
        workbook: Workbook,
        style: LayoutStyle,
    ) -> Result<Self, ControlError> {
        let root = ui.transparent_panel(
            parent,
            LayoutStyle {
                kind: LayoutKind::Grid,
                grid_columns: vec![GridTrack::Fr(1.0)],
                grid_rows: vec![
                    GridTrack::Auto,
                    GridTrack::Px(36.0),
                    GridTrack::Auto,
                    GridTrack::Fr(1.0),
                    GridTrack::Px(36.0),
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
                    kind: LayoutKind::Wrap(Axis::Horizontal),
                    width: Length::Percent(1.0),
                    padding: Edges::all(4.0),
                    gap: 2.0,
                    ..row(1)
                },
            )?;
            ui.set_surface(toolbar, SurfaceKind::Card)?;
            let mut actions = Vec::new();
            for (title, action, icon) in [
                ("Отменить", "undo", None),
                ("Повторить", "redo", None),
                ("Объединить", "merge", None),
                ("Разделить", "unmerge", None),
                ("Заполнить ↓", "down", None),
                ("Заполнить →", "right", None),
                ("Копировать", "copy", Some(IconSymbol::Copy)),
                ("Вставить", "paste", None),
                ("Автоширина", "auto-columns", None),
                ("Автовысота", "auto-rows", None),
            ] {
                let id = ui.editing_tool(toolbar, title, icon, ButtonChrome::Flat, false)?;
                if action == "auto-columns" {
                    ui.set_automation_name(id, "Автоподбор ширины столбцов")?;
                }
                if action == "auto-rows" {
                    ui.set_automation_name(id, "Автоподбор высоты строк")?;
                }
                actions.push((id, action));
            }
            let entry = ui.transparent_panel(
                root,
                LayoutStyle {
                    kind: LayoutKind::Grid,
                    grid_columns: vec![
                        GridTrack::Px(82.0),
                        GridTrack::Px(32.0),
                        GridTrack::Fr(1.0),
                        GridTrack::Px(126.0),
                    ],
                    gap: 6.0,
                    ..row(2)
                },
            )?;
            let caption = LayoutStyle {
                margin: Edges {
                    top: 8.,
                    ..Default::default()
                },
                ..Default::default()
            };
            let address = ui.label(
                entry,
                "A1",
                LayoutStyle {
                    grid_column: GridPlacement {
                        start: Some(1),
                        span: 1,
                    },
                    ..caption.clone()
                },
            )?;
            let heading = TextStyle {
                font_weight: Some(600),
                font_size: Some(13.),
                wrap: false,
                ..Default::default()
            };
            ui.set_text_style(address, heading)?;
            let fx = ui.label(
                entry,
                "ƒx",
                LayoutStyle {
                    grid_column: GridPlacement {
                        start: Some(2),
                        span: 1,
                    },
                    ..caption.clone()
                },
            )?;
            ui.set_text_style(fx, heading)?;
            let formula_host = ui.transparent_panel(
                entry,
                LayoutStyle {
                    kind: LayoutKind::Overlay,
                    grid_column: GridPlacement {
                        start: Some(3),
                        span: 1,
                    },
                    ..Default::default()
                },
            )?;
            let fill = LayoutStyle {
                width: Length::Percent(1.0),
                height: Length::Percent(1.0),
                ..Default::default()
            };
            let formula = ui.text_box(formula_host, "Cell value or formula", "", fill.clone())?;
            let formula_home = (
                formula_host,
                ui.runtime
                    .tree()
                    .node(formula)
                    .expect("mounted editor")
                    .props
                    .style
                    .clone(),
            );
            let formula_mirror = ui.button(formula_host, " ", None, fill)?;
            let mut props = ui
                .runtime
                .tree()
                .node(formula_mirror)
                .expect("mounted mirror")
                .props
                .clone();
            props.visible = false;
            ui.runtime.apply(Mutation::SetProps {
                node: formula_mirror,
                props,
            })?;
            ui.set_automation_name(formula_mirror, "Formula preview")?;
            actions.push((formula_mirror, "formula"));
            let apply = ui.button(
                entry,
                "Применить",
                None,
                LayoutStyle {
                    grid_column: GridPlacement {
                        start: Some(4),
                        span: 1,
                    },
                    ..Default::default()
                },
            )?;
            ui.set_button_icon(apply, Some(ButtonIcon::new(IconSymbol::Check)))?;
            actions.push((apply, "apply"));
            let format_row = ui.transparent_panel(
                root,
                LayoutStyle {
                    kind: LayoutKind::Wrap(Axis::Horizontal),
                    width: Length::Percent(1.0),
                    gap: 6.0,
                    ..row(3)
                },
            )?;
            let group = LayoutStyle {
                kind: LayoutKind::Grid,
                width: Length::Percent(0.49),
                flex_grow: 1.,
                min_size: Size::new(392., 36.),
                grid_columns: vec![GridTrack::Px(82.), GridTrack::Fr(1.0), GridTrack::Px(112.)],
                grid_rows: vec![GridTrack::Px(36.)],
                gap: 4.,
                ..Default::default()
            };
            let formats = ui.transparent_panel(format_row, group.clone())?;
            ui.label(formats, "Формат", caption.clone())?;
            let format = ui
                .combo_box(
                    formats,
                    "Формат ячеек",
                    formatting::presets(),
                    crate::ComboBoxSettings::default(),
                    LayoutStyle {
                        width: Length::Percent(1.0),
                        ..Default::default()
                    },
                )?
                .container;
            let format_apply = ui.button(formats, "Применить", None, LayoutStyle::default())?;
            actions.push((format_apply, "format"));
            let formats = ui.transparent_panel(format_row, group)?;
            ui.label(formats, "Код", caption.clone())?;
            let format_code = ui.text_box(
                formats,
                "Код числового формата",
                "General",
                LayoutStyle {
                    width: Length::Percent(1.0),
                    ..Default::default()
                },
            )?;
            let format_code_apply =
                ui.button(formats, "Применить", None, LayoutStyle::default())?;
            ui.set_button_chrome(format_apply, ButtonChrome::Flat)?;
            ui.set_button_chrome(format_code_apply, ButtonChrome::Flat)?;
            ui.set_automation_name(format_code_apply, "Применить код формата")?;
            actions.push((format_code_apply, "format-code"));
            let viewport = ui.transparent_panel(
                root,
                LayoutStyle {
                    kind: LayoutKind::Overlay,
                    ..row(4)
                },
            )?;
            let canvas = ui.button(
                viewport,
                "",
                None,
                LayoutStyle {
                    width: Length::Percent(1.0),
                    height: Length::Percent(1.0),
                    ..Default::default()
                },
            )?;
            let footer = ui.transparent_panel(
                root,
                LayoutStyle {
                    kind: LayoutKind::Grid,
                    grid_columns: vec![
                        GridTrack::Px(32.),
                        GridTrack::Px(32.),
                        GridTrack::Fr(1.),
                        GridTrack::Fr(0.52),
                    ],
                    gap: 3.,
                    ..row(5)
                },
            )?;
            ui.set_surface(footer, SurfaceKind::Content)?;
            for (symbol, action, title) in [
                (IconSymbol::ChevronLeft, "previous", "Предыдущий лист"),
                (IconSymbol::ChevronRight, "next", "Следующий лист"),
            ] {
                let button =
                    ui.editing_tool(footer, "", Some(symbol), ButtonChrome::Flat, false)?;
                ui.set_automation_name(button, title)?;
                ui.set_tooltip(button, title)?;
                actions.push((button, action));
            }
            let tab_host = ui.transparent_panel(
                footer,
                LayoutStyle {
                    kind: LayoutKind::Stack(Axis::Horizontal),
                    gap: 2.,
                    ..Default::default()
                },
            )?;
            let mut tabs = Vec::new();
            for _ in 0..5 {
                let tab = ui.toggle(
                    tab_host,
                    "",
                    None,
                    false,
                    LayoutStyle {
                        width: Length::Px(TAB_WIDTH),
                        height: Length::Px(32.),
                        ..Default::default()
                    },
                )?;
                ui.set_button_style(
                    tab,
                    ButtonStyle {
                        padding: Some(Edges::all(4.)),
                        ..Default::default()
                    },
                )?;
                ui.set_button_chrome(tab, ButtonChrome::Tab)?;
                ui.edit_props(tab, |p| p.collapsed = true)?;
                tabs.push((tab, None));
            }
            let status = ui.label(footer, "", caption)?;
            ui.set_text_style(
                status,
                TextStyle {
                    wrap: false,
                    font_size: Some(13.),
                    ..Default::default()
                },
            )?;
            let session = SpreadsheetSession::new(workbook);
            let mut value = Self {
                parts: SpreadsheetParts {
                    root,
                    formula,
                    address,
                    canvas,
                    status,
                    format,
                    format_apply,
                    format_code,
                    format_code_apply,
                    auto_columns: actions
                        .iter()
                        .find(|(_, action)| *action == "auto-columns")
                        .unwrap()
                        .0,
                    auto_rows: actions
                        .iter()
                        .find(|(_, action)| *action == "auto-rows")
                        .unwrap()
                        .0,
                },
                anchor: session.active(),
                session,
                actions,
                tab_host,
                tabs,
                clipboard: None,
                requests: Vec::new(),
                pending_paste: None,
                first_row: 0,
                first_column: 0,
                loaded: String::new(),
                drag: None,
                viewport,
                formula_home,
                formula_mirror,
                cell_editing: false,
                culture: crate::UiCulture::Russian,
                last_click: None,
            };
            value.load_entry(ui)?;
            Ok(value)
        })();
        if result.is_err() {
            let _ = ui.remove(root);
        }
        result
    }
    fn geometry(&self, bounds: Rect) -> Result<SheetGeometry, ControlError> {
        SheetGeometry::with_override(
            bounds,
            self.first_row,
            self.first_column,
            self.session.workbook().sheets()[self.session.sheet()].dimensions(),
            self.drag.and_then(|d| match d.kind {
                DragKind::Resize {
                    row, index, extent, ..
                } => Some((row, index, extent)),
                _ => None,
            }),
        )
    }
    fn apply_dimensions(
        &mut self,
        ui: &mut Controls,
        edit: WorkbookEdit,
    ) -> Result<(), ControlError> {
        self.cancel_interaction(ui)?;
        let mut next = self.session.workbook().clone();
        next.apply(std::slice::from_ref(&edit)).map_err(err)?;
        if let Some(bounds) = ui.runtime.bounds(self.parts.canvas) {
            SheetGeometry::new(
                bounds,
                self.first_row,
                self.first_column,
                next.sheets()[self.session.sheet()].dimensions(),
            )?;
        }
        self.commit(ui)?;
        self.session.apply(&[edit]).map_err(err)?;
        self.refresh(ui)
    }
    /// Change one column width through the same undo history as cell edits.
    pub fn set_column_width(
        &mut self,
        ui: &mut Controls,
        column: u32,
        width: Option<f64>,
    ) -> Result<(), ControlError> {
        self.apply_dimensions(
            ui,
            WorkbookEdit::ColumnWidth {
                sheet: self.session.sheet(),
                column,
                width,
            },
        )
    }
    /// Change one row height; None restores the worksheet default.
    pub fn set_row_height(
        &mut self,
        ui: &mut Controls,
        row: u32,
        height: Option<f64>,
    ) -> Result<(), ControlError> {
        self.apply_dimensions(
            ui,
            WorkbookEdit::RowHeight {
                sheet: self.session.sheet(),
                row,
                height,
            },
        )
    }
    pub fn culture(&self) -> crate::UiCulture {
        self.culture
    }
    pub fn set_culture(
        &mut self,
        ui: &mut Controls,
        culture: crate::UiCulture,
    ) -> Result<(), ControlError> {
        self.culture = culture;
        self.refresh(ui)
    }
    pub fn session(&self) -> &SpreadsheetSession {
        &self.session
    }
    pub fn replace_workbook(
        &mut self,
        ui: &mut Controls,
        workbook: Workbook,
    ) -> Result<(), ControlError> {
        self.guard_composition(ui)?;
        self.cancel_interaction(ui)?;
        self.return_editor(ui)?;
        self.session = SpreadsheetSession::new(workbook);
        self.refresh_tabs(ui)?;
        self.pending_paste = None;
        self.first_row = 0;
        self.first_column = 0;
        self.anchor = self.session.active();
        self.load_entry(ui)
    }
    pub fn take_clipboard_requests(&mut self) -> Vec<ClipboardRequest> {
        std::mem::take(&mut self.requests)
    }
    pub fn paste_text(&mut self, ui: &mut Controls, text: &str) -> Result<bool, ControlError> {
        let Some((generation, sheet, address)) = self.pending_paste.take() else {
            return Ok(false);
        };
        if (generation, sheet, address)
            != (
                self.session.generation(),
                self.session.sheet(),
                self.session.active(),
            )
        {
            return Err(err("Clipboard target changed before paste completed"));
        }
        self.guard_composition(ui)?;
        if ui
            .document(self.parts.formula)
            .is_some_and(|d| d.text() != self.loaded)
        {
            return Err(err("Clipboard target acquired an uncommitted editor draft"));
        }
        self.session.paste_text(text, false).map_err(err)?;
        self.load_entry(ui)?;
        Ok(true)
    }
    fn guard_composition(&self, ui: &Controls) -> Result<(), ControlError> {
        if [self.parts.formula, self.parts.format_code]
            .into_iter()
            .any(|id| ui.document(id).is_some_and(|d| d.composition().is_some()))
        {
            return Err(err("Finish or cancel text composition first"));
        }
        Ok(())
    }
    pub fn commit(&mut self, ui: &mut Controls) -> Result<(), ControlError> {
        self.cancel_interaction(ui)?;
        self.guard_composition(ui)?;
        let text = ui
            .document(self.parts.formula)
            .ok_or_else(|| err("Formula editor removed"))?
            .text()
            .to_owned();
        if text != self.loaded {
            self.session.enter(&text).map_err(err)?;
            self.loaded = text;
        }
        self.return_editor(ui)?;
        Ok(())
    }
    fn load_entry(&mut self, ui: &mut Controls) -> Result<(), ControlError> {
        self.loaded = self.session.entry();
        ui.set_editor_value(self.parts.formula, &self.loaded)?;
        ui.set_label(self.parts.address, self.session.active().a1())?;
        self.load_format(ui)?;
        Ok(())
    }
    // Keep a bounded set of controls even for workbooks with many worksheets.
    fn refresh_tabs(&mut self, ui: &mut Controls) -> Result<(), ControlError> {
        let width = ui.runtime.bounds(self.tab_host).map_or(0., |b| b.width);
        let capacity =
            (((width + 2.) / (TAB_WIDTH + 2.)).floor() as usize).clamp(1, self.tabs.len());
        let sheets = self.session.workbook().sheets();
        let current = self.session.sheet();
        let start = current
            .saturating_sub(capacity / 2)
            .min(sheets.len().saturating_sub(capacity));
        for (i, (tab, index)) in self.tabs.iter_mut().enumerate() {
            let next = (i < capacity && start + i < sheets.len()).then_some(start + i);
            if index.is_some() != next.is_some() {
                ui.edit_props(*tab, |p| p.collapsed = next.is_none())?;
            }
            *index = next;
            if ui.checked(*tab) != Some(next == Some(current)) {
                ui.set_checked(*tab, next == Some(current))?;
            }
            if let Some(n) = next {
                let name = sheets[n].name();
                let mut title = TextRun::new(
                    name,
                    Rect::new(0., 0., TAB_WIDTH - 14., 32.),
                    ui.theme().tokens().text,
                    14.,
                );
                title.weight = 600;
                title.wrap = false;
                let fitted = ui.fit_scene_line(&title)?;
                ui.set_label(*tab, fitted.text)?;
                ui.set_tooltip(*tab, name)?;
                ui.set_automation_name(*tab, name)?;
            }
        }
        Ok(())
    }
    fn switch_sheet(&mut self, ui: &mut Controls, index: usize) -> Result<(), ControlError> {
        if self.session.sheet() == index {
            return Ok(());
        }
        self.commit(ui)?;
        self.session.select_sheet(index).map_err(err)?;
        self.first_row = 0;
        self.first_column = 0;
        self.anchor = self.session.active();
        self.load_entry(ui)
    }
    pub fn activate(&mut self, ui: &mut Controls, id: WidgetId) -> Result<bool, ControlError> {
        if let Some(index) = self
            .tabs
            .iter()
            .find_map(|&(tab, index)| (id == tab).then_some(index).flatten())
        {
            let result = self.switch_sheet(ui, index);
            self.refresh_tabs(ui)?;
            return result.map(|()| true);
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
        self.command(ui, action)?;
        Ok(true)
    }
    fn command(&mut self, ui: &mut Controls, action: &str) -> Result<(), ControlError> {
        if action == "format-code" {
            return self.apply_format_code(ui);
        }
        if action == "format" {
            let format = ui
                .selected_keys(self.parts.format)
                .and_then(|keys| keys.first())
                .cloned()
                .ok_or_else(|| err("Выберите формат ячеек"))?;
            return self.set_number_format(ui, &format);
        }
        if action == "auto-columns" {
            let range = self.session.selection();
            return self.auto_fit(
                ui,
                AutoFitAxis::Columns,
                range.start().column()..=range.end().column(),
            );
        }
        if action == "auto-rows" {
            let range = self.session.selection();
            return self.auto_fit(
                ui,
                AutoFitAxis::Rows,
                range.start().row()..=range.end().row(),
            );
        }
        if action == "formula" {
            return self.edit_formula(ui);
        }
        if matches!(action, "previous" | "next") {
            let count = self.session.workbook().sheets().len();
            let index =
                (self.session.sheet() + if action == "next" { 1 } else { count - 1 }) % count;
            return self.switch_sheet(ui, index);
        }
        self.cancel_interaction(ui)?;
        self.commit(ui)?;
        match action {
            "apply" => {}
            "undo" => {
                self.session.undo().map_err(err)?;
            }
            "redo" => {
                self.session.redo().map_err(err)?;
            }
            "merge" => self.session.merge().map_err(err)?,
            "unmerge" => self.session.unmerge().map_err(err)?,
            "down" => self.session.fill(true).map_err(err)?,
            "right" => self.session.fill(false).map_err(err)?,
            "delete" => self.session.clear().map_err(err)?,
            "copy" => {
                self.clipboard = Some(self.session.copy());
                self.requests.push(ClipboardRequest::Copy(
                    self.session.copy_text().map_err(err)?,
                ));
            }
            "paste" => {
                self.pending_paste = Some((
                    self.session.generation(),
                    self.session.sheet(),
                    self.session.active(),
                ));
                self.requests.push(ClipboardRequest::Paste);
            }
            "paste-typed" => {
                if let Some(payload) = &self.clipboard {
                    self.session
                        .paste(payload, self.session.active())
                        .map_err(err)?;
                }
            }
            _ => return Ok(()),
        }
        self.anchor = self.session.active();
        self.load_entry(ui)
    }
    /// Intercept before Controls::dispatch. Native text and IME remain with the
    /// formula editor; canvas navigation changes only logical selection.
    pub fn input(&mut self, ui: &mut Controls, event: &InputEvent) -> Result<bool, ControlError> {
        if ui.runtime.focused() == Some(self.parts.format_code)
            && ui.is_enabled(self.parts.format_code)
            && let InputEvent::KeyDown { key, .. } = event
            && ui
                .document(self.parts.format_code)
                .is_none_or(|d| d.composition().is_none())
        {
            match key {
                Key::Enter => {
                    self.apply_format_code(ui)?;
                    return Ok(true);
                }
                Key::Escape => {
                    self.load_format(ui)?;
                    return Ok(true);
                }
                _ => {}
            }
        }
        if self.gesture_input(ui, event)? {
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
                if !delta.is_finite() {
                    return Ok(false);
                }
                let steps = |value: f64| {
                    if value > 0.0 {
                        3
                    } else if value < 0.0 {
                        -3
                    } else {
                        0
                    }
                };
                let (columns, rows) = if modifiers.shift {
                    (steps(f64::from(delta.x) + f64::from(delta.y)), 0)
                } else {
                    (steps(f64::from(delta.x)), steps(f64::from(delta.y)))
                };
                if columns == 0 && rows == 0 {
                    return Ok(false);
                }
                self.commit(ui)?;
                self.first_column = self
                    .first_column
                    .saturating_add_signed(columns)
                    .min(MAX_COLUMNS - 1);
                self.first_row = self.first_row.saturating_add_signed(rows).min(MAX_ROWS - 1);
                Ok(true)
            }
            InputEvent::KeyDown { key, modifiers, .. }
                if ui.runtime.focused() == Some(self.parts.formula) =>
            {
                if ui
                    .document(self.parts.formula)
                    .is_some_and(|d| d.composition().is_some())
                {
                    return Ok(false);
                }
                match key {
                    Key::Enter => {
                        self.commit(ui)?;
                        ui.runtime.apply(Mutation::Focus(Some(self.parts.canvas)))?;
                        Ok(true)
                    }
                    Key::Escape => {
                        self.load_entry(ui)?;
                        self.return_editor(ui)?;
                        ui.runtime.apply(Mutation::Focus(Some(self.parts.canvas)))?;
                        Ok(true)
                    }
                    _ => {
                        let _ = modifiers;
                        Ok(false)
                    }
                }
            }
            InputEvent::KeyDown { key, modifiers, .. }
                if ui.runtime.focused() == Some(self.parts.canvas) =>
            {
                if let Key::Character(c) = key
                    && (modifiers.control || modifiers.super_key)
                {
                    let action = match c.to_ascii_lowercase().as_str() {
                        "c" => "copy",
                        "v" if modifiers.shift => "paste-typed",
                        "v" => "paste",
                        "z" if modifiers.shift => "redo",
                        "z" => "undo",
                        "y" => "redo",
                        "d" => "down",
                        "r" => "right",
                        _ => return Ok(false),
                    };
                    self.command(ui, action)?;
                    return Ok(true);
                }
                let current = self.session.active();
                let (dr, dc) = match key {
                    Key::ArrowUp => (-1, 0),
                    Key::ArrowDown => (1, 0),
                    Key::ArrowLeft => (0, -1),
                    Key::ArrowRight => (0, 1),
                    Key::PageUp => (-20, 0),
                    Key::PageDown => (20, 0),
                    Key::Home => {
                        self.first_column = 0;
                        (0, -(current.column() as i32))
                    }
                    Key::Delete => {
                        self.command(ui, "delete")?;
                        return Ok(true);
                    }
                    Key::F2 | Key::Enter => {
                        self.begin_cell_edit(ui)?;
                        return Ok(true);
                    }
                    _ => return Ok(false),
                };
                let merge = self.session.workbook().sheets()[self.session.sheet()]
                    .merges()
                    .iter()
                    .find(|r| r.contains(current));
                let base = merge.map_or(current, |r| {
                    CellAddress::new(
                        if dr > 0 { r.end().row() } else { current.row() },
                        if dc > 0 {
                            r.end().column()
                        } else {
                            current.column()
                        },
                    )
                    .expect("existing merge coordinates")
                });
                let next = CellAddress::new(
                    base.row().saturating_add_signed(dr).min(MAX_ROWS - 1),
                    base.column().saturating_add_signed(dc).min(MAX_COLUMNS - 1),
                )
                .map_err(err)?;
                if !modifiers.shift {
                    self.anchor = next;
                }
                self.session.select(self.anchor, next).map_err(err)?;
                (self.first_row, self.first_column) = self.geometry(bounds)?.reveal(next);
                self.load_entry(ui)?;
                Ok(true)
            }
            _ => Ok(false),
        }
    }
    pub fn refresh(&mut self, ui: &mut Controls) -> Result<(), ControlError> {
        self.validate_interaction(ui)?;
        self.position_editor(ui)?;
        self.refresh_tabs(ui)?;
        let Some(bounds) = ui.runtime.bounds(self.parts.canvas) else {
            return Ok(());
        };
        let tokens = ui.theme().tokens();
        let mut scene = Scene::default();
        scene.fill(bounds, tokens.surface);
        let geometry = self.geometry(bounds)?;
        let body = geometry.body;
        let range = self.session.selection();
        let mix = |a: Color, b: Color, f: f32| Color {
            r: a.r + (b.r - a.r) * f,
            g: a.g + (b.g - a.g) * f,
            b: a.b + (b.b - a.b) * f,
            a: 1.,
        };
        let contrast = ui.theme().is_high_contrast();
        let edge = if contrast {
            tokens.border
        } else {
            mix(tokens.surface, tokens.text, 0.19)
        };
        let rule = |scene: &mut Scene, rect: Rect, clip: Rect| {
            scene.rounded_fill(
                Rect::new(rect.x + rect.width - 1., rect.y, 1., rect.height),
                clip,
                0.,
                edge,
            );
            scene.rounded_fill(
                Rect::new(rect.x, rect.y + rect.height - 1., rect.width, 1.),
                clip,
                0.,
                edge,
            );
        };
        let header =
            |scene: &mut Scene, label: String, rect: Rect, selected: bool, column: bool| {
                let Some(clip) = rect.intersection(bounds) else {
                    return;
                };
                scene.fill(
                    clip,
                    if selected {
                        tokens.selected
                    } else {
                        tokens.canvas
                    },
                );
                rule(scene, rect, bounds);
                if selected {
                    let accent = if column {
                        Rect::new(rect.x, rect.y + rect.height - 2., rect.width, 2.)
                    } else {
                        Rect::new(rect.x + rect.width - 2., rect.y, 2., rect.height)
                    };
                    scene.rounded_fill(accent, clip, 0., tokens.focus);
                }
                let mut run = TextRun::new(
                    label,
                    Rect::new(rect.x, rect.y + (rect.height - 18.) * 0.5, rect.width, 18.),
                    if selected { tokens.text } else { tokens.muted },
                    13.,
                );
                run.clip = clip;
                run.weight = if selected { 600 } else { 400 };
                run.align = TextAlign::Center;
                run.wrap = false;
                scene.text(run);
            };
        header(
            &mut scene,
            String::new(),
            Rect::new(bounds.x, bounds.y, ROW_HEADER, HEADER),
            false,
            false,
        );
        for col in geometry.visible_columns.clone() {
            let a = CellAddress::new(0, col).map_err(err)?.a1();
            header(
                &mut scene,
                a.trim_end_matches('1').into(),
                geometry.column_header(col),
                (range.start().column()..=range.end().column()).contains(&col),
                true,
            );
        }
        let sheet = &self.session.workbook().sheets()[self.session.sheet()];
        let mut painted = BTreeSet::new();
        let mut diagnostics = BTreeSet::new();
        for row in geometry.visible_rows.clone() {
            header(
                &mut scene,
                (row + 1).to_string(),
                geometry.row_header(row),
                (range.start().row()..=range.end().row()).contains(&row),
                false,
            );
            for col in geometry.visible_columns.clone() {
                let a = CellAddress::new(row, col).map_err(err)?;
                let anchor = sheet.anchor(a);
                if !painted.insert(anchor) {
                    continue;
                }
                let range = sheet
                    .merges()
                    .iter()
                    .find(|r| r.contains(a))
                    .copied()
                    .unwrap_or(CellRange::new(a, a).map_err(err)?);
                let rect = geometry.range(range);
                let Some(clip) = rect.intersection(body) else {
                    continue;
                };
                let background = sheet
                    .cell(anchor)
                    .and_then(|c| c.style.background)
                    .map(|color| Color::rgb((color >> 16) as u8, (color >> 8) as u8, color as u8));
                if self.session.selection().intersects(range) && anchor != self.session.active() {
                    let tint = match background {
                        Some(color) if !contrast => mix(color, tokens.focus, 0.22),
                        _ if contrast => tokens.selected,
                        _ => mix(tokens.surface, tokens.selected, 0.6),
                    };
                    scene.fill(clip, tint);
                } else if let Some(color) = background {
                    scene.fill(clip, color);
                }
                rule(&mut scene, rect, body);
                let display = format_cell(
                    self.session.workbook(),
                    self.session.sheet(),
                    anchor,
                    self.culture(),
                )?;
                if let Some(message) = display.diagnostic {
                    diagnostics.insert(message);
                }
                let mut run = cell_text_run(display.text, rect, clip, tokens.text, 1.0);
                if !run.text.is_empty() {
                    run.align = match self
                        .session
                        .workbook()
                        .value(self.session.sheet(), anchor)
                        .map_err(err)?
                    {
                        WorkbookValue::Scalar(
                            CellValue::Integer(_)
                            | CellValue::Real(_)
                            | CellValue::Decimal(_)
                            | CellValue::Date(_)
                            | CellValue::Time(_),
                        ) => TextAlign::End,
                        WorkbookValue::Scalar(CellValue::Bool(_)) => TextAlign::Center,
                        _ => TextAlign::Start,
                    };
                }
                let mut style = sheet
                    .cell(anchor)
                    .map(|c| c.style.clone())
                    .unwrap_or_default();
                if let Some(color) = display.foreground {
                    style.foreground = Some(color);
                }
                paint_cell_text(&mut scene, run, Some(&style))?;
            }
        }
        scene.rounded_stroke(bounds, bounds, 0., 1., edge);
        scene.rounded_stroke(geometry.range(range), body, 0., 2., tokens.focus);
        if let Some(Drag {
            kind: DragKind::Fill { target, .. },
            ..
        }) = self.drag
        {
            scene.rounded_stroke(geometry.range(target), body, 0.0, 2.0, tokens.focus);
        }
        if let Some(handle) = geometry.fill_handle(self.session.selection())
            && let Some(clip) = handle.intersection(body)
        {
            scene.fill(clip, tokens.focus);
            scene.rounded_stroke(handle, body, 0., 1., tokens.surface);
        }
        ui.set_label(
            self.parts.status,
            if range.len() == 1 {
                format!("{}  ·  {}", sheet.name(), range.start().a1())
            } else {
                format!(
                    "{}:{}   ·   Ячеек {}",
                    range.start().a1(),
                    range.end().a1(),
                    range.len()
                )
            },
        )?;
        if let Some(message) = diagnostics.iter().next() {
            ui.set_label(
                self.parts.status,
                format!("{} · {}", self.session.active().a1(), message),
            )?;
        }
        ui.set_automation_name(
            self.parts.canvas,
            format!(
                "Worksheet {}. Selected {}. Value {}. Range {}:{}",
                sheet.name(),
                self.session.active().a1(),
                format_cell(
                    self.session.workbook(),
                    self.session.sheet(),
                    self.session.active(),
                    self.culture()
                )?
                .text,
                range.start().a1(),
                range.end().a1()
            ),
        )?;
        ui.set_custom_scene(self.parts.canvas, scene)?;
        for (id, action) in &self.actions {
            if matches!(*action, "previous" | "next") {
                ui.set_enabled(*id, self.session.workbook().sheets().len() > 1)?;
            }
            if *action == "undo" {
                ui.set_enabled(*id, self.session.can_undo())?;
            }
            if *action == "redo" {
                ui.set_enabled(*id, self.session.can_redo())?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod viewport_tests {
    use super::*;
    fn mount() -> (Controls, Spreadsheet) {
        let mut book = Workbook::new("One").unwrap();
        let edits = (2..=10)
            .map(|n| WorkbookEdit::AddSheet {
                name: format!("Sheet {n}"),
            })
            .collect::<Vec<_>>();
        book.apply(&edits).unwrap();
        let mut ui = Controls::new(crate::Theme::FluentLight).unwrap();
        let root = ui.root();
        let mut sheet = Spreadsheet::mount(
            &mut ui,
            root,
            book,
            LayoutStyle {
                width: Length::Percent(1.),
                height: Length::Percent(1.),
                ..Default::default()
            },
        )
        .unwrap();
        let size = Size::new(780., 620.);
        ui.update(size).unwrap();
        sheet.refresh(&mut ui).unwrap();
        ui.update(size).unwrap();
        (ui, sheet)
    }
    #[test]
    fn worksheet_tabs_follow_selection_and_cannot_abandon_an_invalid_entry() {
        let (mut ui, mut sheet) = mount();
        let first = sheet.tabs[0].0;
        let second = sheet.tabs[1].0;
        let formula = sheet.parts.formula;
        assert_eq!(sheet.tabs[1].1, Some(1));
        assert_eq!(ui.checked(first), Some(true));
        ui.set_editor_value(formula, "=1+").unwrap();
        ui.set_checked(second, true).unwrap();
        assert!(sheet.activate(&mut ui, second).is_err());
        assert_eq!(sheet.session.sheet(), 0);
        assert_eq!(ui.checked(second), Some(false));
        assert_eq!(ui.document(formula).unwrap().text(), "=1+");
        ui.set_editor_value(formula, "=2+3").unwrap();
        assert!(sheet.activate(&mut ui, second).unwrap());
        assert_eq!(sheet.session.sheet(), 1);
        assert_eq!(ui.checked(second), Some(true));
        assert_eq!(sheet.parts.formula, formula);
        sheet.command(&mut ui, "previous").unwrap();
        assert_eq!(sheet.session.entry(), "=2+3");
        sheet.command(&mut ui, "previous").unwrap();
        sheet.refresh(&mut ui).unwrap();
        assert_eq!(sheet.session.sheet(), 9);
        let last = sheet.tabs.iter().find(|(_, i)| *i == Some(9)).unwrap().0;
        assert_eq!(ui.checked(last), Some(true));
        sheet
            .replace_workbook(&mut ui, Workbook::new("Only").unwrap())
            .unwrap();
        sheet.refresh(&mut ui).unwrap();
        assert_eq!(sheet.tabs.iter().filter(|(_, i)| i.is_some()).count(), 1);
        assert!(!sheet.activate(&mut ui, last).unwrap());
        assert!(
            sheet
                .actions
                .iter()
                .filter(|(_, a)| matches!(*a, "next" | "previous"))
                .all(|(id, _)| !ui.is_enabled(*id))
        );
    }
    #[test]
    fn workbook_headers_and_numeric_values_have_distinct_alignment() {
        let (mut ui, mut sheet) = mount();
        ui.set_editor_value(sheet.parts.formula, "=100+23").unwrap();
        sheet.commit(&mut ui).unwrap();
        sheet
            .session
            .select(
                CellAddress::parse("A1").unwrap(),
                CellAddress::parse("C3").unwrap(),
            )
            .unwrap();
        sheet.refresh(&mut ui).unwrap();
        ui.update(Size::new(780., 620.)).unwrap();
        let runs = &ui.scene().texts;
        assert!(
            runs.iter()
                .any(|r| r.text == "C" && r.align == TextAlign::Center && r.weight == 600)
        );
        assert!(
            runs.iter()
                .any(|r| r.text == "D" && r.align == TextAlign::Center && r.weight == 400)
        );
        assert!(
            runs.iter()
                .any(|r| r.text == "123" && r.align == TextAlign::End)
        );
        assert!(runs.iter().any(|r| r.text.contains("A1:C3")));
    }
}
