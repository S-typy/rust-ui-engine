//! Retained flat grid: a virtual TreeGrid view over a typed, snapshot data source.
use super::*;
use rust_desktop_ui_core::RuleEdge;
use rust_desktop_ui_data::{
    CellValue, DataChange, DataQuery, DataSource, DataTable, SortDescriptor,
};
use rust_desktop_ui_treegrid::{
    ColumnId, GridColumn, GridFrame, GridHover, GridKey, GridPalette, GridQuery, HeaderDragMotion,
    HeaderDragPreview, RowKey, SelectionModifiers, SortDirection, SortOrder, TreeDataSource,
    TreeGrid,
};
use std::{cell::RefCell, rc::Rc};
mod appearance;
mod bands;
mod customize;
pub use customize::GridContextTarget;
mod output;
mod page_branches;
mod pages;
pub use page_branches::GridPageBranches;
mod profiles;
pub use appearance::{GridFormatKind, GridFormatRule};
pub use output::{GridOutput, GridPrintOptions};
pub use pages::GridPageView;
mod filtering;
mod header_filter;
mod records;
mod relations;
mod transfer;
mod workflow;
pub use records::{GridRecordEvent, GridRowDraft, GridRowIssue};
pub use relations::GridRelation;
pub use transfer::{GridCellRange, GridTransfer};
mod chooser;
pub use bands::{GridBandAddress, GridBandChange, GridBandItem};
mod editors;
mod grouping;
mod unbound;
pub use unbound::GridUnboundColumn;
#[cfg(test)]
mod delivery_tests;
mod pivot;
mod presentation;
#[cfg(test)]
mod presentation_tests;
mod projection;
mod views;
pub use editors::{GridCellEditor, GridChoiceEditor, GridLookupRequest, GridTextCellEditor};
pub use presentation::*;
use projection::Projection;
pub use views::GridCellTemplate;

pub type DataSourceHandle = Rc<RefCell<DataSource>>;

#[derive(Default)]
pub(super) struct DataWake {
    callback: Option<Rc<dyn Fn()>>,
    subscriptions: HashMap<*const RefCell<DataSource>, DataWakeSubscription>,
}
struct DataWakeSubscription {
    _source: std::rc::Weak<RefCell<DataSource>>,
    _subscription: rust_desktop_ui_data::CollectionSubscription,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GridControlColumn {
    pub field: String,
    /// Canonical typed expression for a read-only local column.
    pub expression: Option<String>,
    pub unbound: Option<GridUnboundColumn>,
    pub title: String,
    pub width: f32,
    pub min_width: f32,
    pub max_width: f32,
    pub pinned: bool,
    pub read_only: bool,
}

impl GridControlColumn {
    pub fn new(field: impl Into<String>, title: impl Into<String>, width: f32) -> Self {
        Self {
            field: field.into(),
            expression: None,
            unbound: None,
            title: title.into(),
            width,
            min_width: 32.0,
            max_width: 4096.0,
            pinned: false,
            read_only: false,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GridControlSettings {
    /// Empty generates one column for every field in schema order.
    pub columns: Vec<GridControlColumn>,
    pub is_read_only: bool,
}

#[derive(Clone)]
struct SnapshotSource {
    handle: DataSourceHandle,
    formulas: Vec<(String, String)>,
    unbound: Vec<(String, GridUnboundColumn)>,
    value_revisions: Vec<u64>,
    choice_labels: HashMap<String, editors::ChoiceLabels>,
    table: DataTable,
    keys: Vec<i64>,
    positions: HashMap<i64, usize>,
    fields: Vec<String>,
    revision: u64,
    data_query: DataQuery,
    page_query: Option<Rc<RefCell<Option<DataQuery>>>>,
    filters: filtering::GridFilters,
    relation: Option<(String, CellValue)>,
    parent_field: Option<String>,
    lazy_loaded: Option<HashSet<i64>>,
    presentation: GridPresentationSettings,
    detail: Option<GridDetailSettings>,
    projection: Projection,
}

impl SnapshotSource {
    fn new(handle: DataSourceHandle, columns: &[GridControlColumn]) -> Result<Self, ControlError> {
        let data = handle
            .try_borrow()
            .map_err(|_| error("Grid source is already borrowed"))?;
        let fields = columns.iter().map(|c| c.field.clone()).collect();
        let formulas: Vec<_> = columns
            .iter()
            .filter_map(|c| Some((c.field.clone(), c.expression.clone()?)))
            .collect();
        let unbound: Vec<_> = columns
            .iter()
            .filter_map(|c| Some((c.field.clone(), c.unbound.clone()?)))
            .collect();
        if unbound.iter().any(|(_, u)| Rc::ptr_eq(&handle, &u.source)) {
            return Err(error("Unbound value source must be separate from master"));
        }
        let value_revisions = unbound::revisions(&unbound)?;
        let table = unbound::table(data.table(), &unbound, &formulas, None)?;
        let keys = data.query().row_keys(&table).map_err(error)?;
        let result = Self {
            table,
            formulas,
            unbound,
            value_revisions,
            choice_labels: HashMap::new(),
            positions: keys.iter().enumerate().map(|(i, k)| (*k, i)).collect(),
            keys,
            fields,
            revision: data.revision(),
            data_query: data.query().clone(),
            page_query: None,
            filters: Default::default(),
            relation: None,
            parent_field: None,
            lazy_loaded: None,
            handle: Rc::clone(&handle),
            presentation: GridPresentationSettings::default(),
            detail: None,
            projection: Projection::default(),
        };
        drop(data);
        let mut result = result;
        result.projection = Projection::build(&result, &Projection::default())?;
        Ok(result)
    }
    fn reload(&mut self) -> Result<(), ControlError> {
        self.reload_with_query(None)
    }
    fn reload_with_query(&mut self, query: Option<DataQuery>) -> Result<(), ControlError> {
        let mut next = self.clone();
        {
            let data = self
                .handle
                .try_borrow()
                .map_err(|_| error("Grid source is already borrowed"))?;
            next.table = unbound::table(data.table(), &self.unbound, &self.formulas, None)?;
            next.value_revisions = unbound::revisions(&self.unbound)?;
            if let Some(query) = query {
                next.data_query = query;
            } else if self.relation.is_none() && self.formulas.is_empty() && self.unbound.is_empty()
            {
                next.data_query = data.query().clone();
            }
            next.keys = next.filtered_keys(None)?;
            next.positions = next.keys.iter().enumerate().map(|(i, k)| (*k, i)).collect();
            next.revision = data.revision();
        }
        next.reload_choices()?;
        next.projection = Projection::build(&next, &self.projection)?;
        *self = next;
        Ok(())
    }
    fn query(&self) -> GridQuery {
        GridQuery {
            filter: self.data_query.filter.clone(),
            sort: self
                .data_query
                .sort
                .iter()
                .filter_map(|sort| {
                    self.fields
                        .iter()
                        .position(|field| field == &sort.field)
                        .map(|index| SortOrder {
                            column: ColumnId(index as u64),
                            direction: match sort.direction {
                                rust_desktop_ui_data::SortDirection::Ascending => {
                                    SortDirection::Ascending
                                }
                                rust_desktop_ui_data::SortDirection::Descending => {
                                    SortDirection::Descending
                                }
                            },
                        })
                })
                .collect(),
        }
    }
}

impl TreeDataSource for SnapshotSource {
    fn header_filter(&self, column: ColumnId) -> Option<bool> {
        let field = self.fields.get(column.0 as usize)?;
        (self.page_query.is_none() && self.presentation.view == GridViewMode::Table).then(|| {
            self.filters.facets.contains_key(field) || self.filters.columns.contains_key(field)
        })
    }

    fn child_count(&self, parent: Option<RowKey>) -> Option<usize> {
        if let (Some(row), Some(loaded)) = (parent, &self.lazy_loaded)
            && self.projection.children.get(&row).is_none_or(Vec::is_empty)
            && !loaded.contains(&data_key(row))
        {
            return None;
        }
        Some(parent.map_or(self.projection.roots.len(), |p| {
            self.projection.children.get(&p).map_or(0, Vec::len)
        }))
    }
    fn child_at(&self, parent: Option<RowKey>, index: usize) -> Option<RowKey> {
        parent
            .map_or(Some(&self.projection.roots), |p| {
                self.projection.children.get(&p)
            })
            .and_then(|rows| rows.get(index).copied())
    }
    fn parent(&self, row: RowKey) -> Option<RowKey> {
        self.projection.parents.get(&row).copied()
    }
    fn position(&self, row: RowKey) -> Option<usize> {
        self.projection.positions.get(&row).copied()
    }
    fn cell(&self, row: RowKey, column: ColumnId) -> String {
        if let Some(value) = self.projected_cell(row, column) {
            return value;
        }
        let Some(field) = self.fields.get(column.0 as usize) else {
            return String::new();
        };
        self.table
            .value(data_key(row), field)
            .map(|v| self.cell_label(field, v))
            .unwrap_or_default()
    }
    fn editable(&self, row: RowKey, column: ColumnId) -> bool {
        !self.projection.synthetic.contains_key(&row)
            && self
                .fields
                .get(column.0 as usize)
                .and_then(|field| self.table.schema().field(field))
                .is_some_and(|field| !field.read_only && !self.locked_field(&field.name))
    }
    fn apply_query(&mut self, query: &GridQuery) -> Result<(), String> {
        let sort = query
            .sort
            .iter()
            .map(|sort| {
                Ok(SortDescriptor {
                    field: self
                        .fields
                        .get(sort.column.0 as usize)
                        .ok_or("Unknown data field")?
                        .clone(),
                    direction: match sort.direction {
                        SortDirection::Ascending => rust_desktop_ui_data::SortDirection::Ascending,
                        SortDirection::Descending => {
                            rust_desktop_ui_data::SortDirection::Descending
                        }
                    },
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        self.apply_data_query(DataQuery {
            sort,
            filter: query.filter.clone(),
        })
        .map_err(|e| e.to_string())?;
        Ok(())
    }
}

struct CellSession {
    row: i64,
    field: String,
    expected: CellValue,
}

#[derive(Clone, Copy, PartialEq)]
struct GridMetrics {
    line: f32,
    header: f32,
}
impl GridMetrics {
    fn new(theme: Theme, typed: bool) -> Self {
        let metrics = theme.form_metrics();
        Self {
            line: if typed {
                theme.tokens().control_height + 4.
            } else {
                metrics.grid_row
            },
            header: metrics.grid_header,
        }
    }

    fn apply(self, model: &mut TreeGrid, view: GridViewMode) -> Result<(), ControlError> {
        let (row, header) = if view == GridViewMode::Cards {
            (12. + model.columns().len() as f32 * self.line, 0.)
        } else {
            let lines = model.track_rows() as f32;
            (self.line * lines, self.header * lines)
        };
        model.set_row_metrics(row, header).map_err(error)
    }
}

pub(super) struct GridState {
    settings: GridControlSettings,
    auto_columns: bool,
    records: records::RecordState,
    transfer: transfer::TransferState,
    relations: relations::Relations,
    search: String,
    source: SnapshotSource,
    model: TreeGrid,
    frame: GridFrame,
    editor: WidgetId,
    session: Option<CellSession>,
    error: Option<String>,
    source_error: Option<String>,
    scroll_bars: Vec<GridScrollBar>,
    scroll_drag: Option<GridScrollDrag>,
    band_drag: Option<bands::BandDrag>,
    band_policy: Option<bands::BandPolicy>,
    group_drag: Option<grouping::GroupDrag>,
    chooser: Option<chooser::Chooser>,
    selection_validator: Option<SelectionValidator>,
    filter_validator: Option<EditorValidator>,
    criteria_validator: Option<EditorValidator>,
    workflow: workflow::Workflow,
    custom: customize::Customization,
    reveal_selected: bool,
    bounds: Option<Rect>,
    selected_key: Option<i64>,
    arrangement: Vec<GridColumnArrangement>,
    cell_templates: HashMap<ColumnId, GridCellTemplate>,
    legacy_editor: WidgetId,
    typed_editor: Option<editors::TypedEditor>,
    editor_recipes: HashMap<ColumnId, editors::GridRecipe>,
    conditional_editors: HashMap<ColumnId, editors::ConditionalEditor>,
    metrics: GridMetrics,
}

#[derive(Clone, Copy)]
struct GridScrollBar {
    track: Rect,
    thumb: Rect,
    horizontal: bool,
    maximum: f64,
}
#[derive(Clone, Copy)]
struct GridScrollDrag {
    bar: GridScrollBar,
    start: f32,
    offset: f64,
}

impl GridState {
    fn set_current(&mut self, key: Option<i64>) {
        self.selected_key = key;
        self.records.observe(key);
    }
    /// Preserve the first visible surviving row rather than a numeric index
    /// when collection inserts, removals, moves or field changes reorder rows.
    fn refresh_source(&mut self) -> Result<(), ControlError> {
        if self.source.parent_field.is_some()
            || self.source.relation.is_some()
            || !self.source.filters.is_empty()
            || !self.source.formulas.is_empty()
            || !self.source.unbound.is_empty()
            || self.source.presentation != GridPresentationSettings::default()
            || self.source.detail.is_some()
        {
            let mut next = self.source.clone();
            next.reload()?;
            let arrangement = self.current_arrangement();
            let model = self.make_model(&mut next, &arrangement)?;
            self.source = next;
            self.model = model;
            self.arrangement = arrangement;
            self.cancel_pointer();
            self.restore_selection()?;
            return Ok(());
        }
        let (scroll_x, scroll_y) = self.model.scroll_offset();
        let row_height = f64::from(self.model.config().row_height);
        let old_index = (scroll_y / row_height).floor() as usize;
        let remainder = scroll_y % row_height;
        let anchor = {
            let source = self
                .source
                .handle
                .try_borrow()
                .map_err(|_| error("Grid source is already borrowed"))?;
            let query_changed = source
                .changes_since(self.source.revision)
                .changes
                .iter()
                .any(|change| matches!(change, DataChange::Query));
            if !query_changed && self.source.data_query == *source.query() {
                self.source
                    .keys
                    .iter()
                    .skip(old_index)
                    .find_map(|key| source.position(*key))
                    .or_else(|| {
                        self.source
                            .keys
                            .iter()
                            .take(old_index)
                            .rev()
                            .find_map(|key| source.position(*key))
                    })
            } else {
                None
            }
        };
        self.source.reload()?;
        self.cancel_pointer();
        self.model.refresh(&mut self.source).map_err(error)?;
        self.model.set_query_presentation(self.source.query());
        self.restore_selection()?;
        if let Some(index) = anchor {
            self.model
                .scroll_to(scroll_x, index as f64 * row_height + remainder)
                .map_err(error)?;
            self.reveal_selected = false;
        }
        Ok(())
    }
    fn restore_selection(&mut self) -> Result<(), ControlError> {
        if let Some(key) = self.selected_key {
            if self.source.table.row(key).is_none() {
                self.set_current(None);
                self.model.clear_selection();
            } else if self.model.focused().is_none()
                && self
                    .model
                    .visible_index(&self.source, row_key(key))
                    .is_some()
            {
                self.model
                    .select(&self.source, row_key(key), SelectionModifiers::default())
                    .map_err(error)?;
                self.reveal_selected = true;
            }
        }
        Ok(())
    }
    fn selection_candidate(&self, event: &InputEvent) -> Option<Option<i64>> {
        use rust_desktop_ui_treegrid::GridHitKind;
        let (row, control, shift, navigation) = match event {
            InputEvent::PointerDown {
                position,
                button: PointerButton::Primary,
                modifiers,
            } => {
                let GridHitKind::Cell { row, .. } = self.frame.hit_test(*position)? else {
                    return None;
                };
                (row, modifiers.control, modifiers.shift, false)
            }
            InputEvent::KeyDown { key, modifiers, .. } => {
                if modifiers.alt || modifiers.super_key || self.model.row_count() == 0 {
                    return None;
                }
                let current = self
                    .model
                    .focused()
                    .and_then(|row| self.model.visible_index(&self.source, row));
                let height = self
                    .frame
                    .columns
                    .first()
                    .map_or(0.0, |column| column.bounds.height);
                let page = ((height - self.model.config().header_height).max(0.0)
                    / self.model.config().row_height)
                    .floor()
                    .max(1.0) as usize;
                let next = match key {
                    Key::ArrowUp => current.unwrap_or(1).saturating_sub(1),
                    Key::ArrowDown => current.map_or(0, |i| i.saturating_add(1)),
                    Key::PageUp => current.unwrap_or(0).saturating_sub(page),
                    Key::PageDown => current.unwrap_or(0).saturating_add(page),
                    Key::Home => 0,
                    Key::End => self.model.row_count() - 1,
                    _ => return None,
                }
                .min(self.model.row_count() - 1);
                let row = self.model.row(&self.source, next).ok()??.key?;
                (
                    row,
                    modifiers.control,
                    modifiers.shift,
                    !matches!(key, Key::ArrowLeft | Key::ArrowRight),
                )
            }
            _ => return None,
        };
        if self.source.projection.synthetic.contains_key(&row) {
            return None;
        }
        let selected = if control && !shift {
            if navigation {
                self.model.is_selected(row)
            } else {
                !self.model.is_selected(row)
            }
        } else {
            true
        };
        Some(selected.then(|| data_key(row)))
    }
    fn validate_selection(&self, key: Option<i64>) -> Result<(), ControlError> {
        if let Some(validator) = &self.selection_validator {
            validator
                .check(&key.map(|key| vec![key.to_string()]).unwrap_or_default())
                .map_err(error)?;
        }
        Ok(())
    }
    fn pointer_captured(&self) -> bool {
        self.model.pointer_captured()
            || self.workflow.gesture.is_some()
            || self.scroll_drag.is_some()
            || self.group_drag.is_some()
            || self.band_drag.is_some()
    }
    fn cancel_pointer(&mut self) {
        self.reset_edit_click();
        self.workflow.gesture = None;
        self.group_drag = None;
        self.band_drag = None;
        self.model.cancel_pointer();
        self.scroll_drag = None;
    }
    fn scroll_geometry(&mut self, bounds: Rect) -> Rect {
        let thickness = 12.0_f32.min(bounds.width).min(bounds.height);
        let cards = self.source.presentation.view == GridViewMode::Cards;
        // Reserve a scrollbar before choosing lanes, so layout stays stable at a breakpoint.
        let lanes = if cards {
            ((bounds.width - thickness) / 300.0).floor().max(1.0) as usize
        } else {
            1
        };
        self.model.set_record_lanes(lanes);
        let total_height = self.model.content_height();
        let (regular, mut pinned) = self.model.column_extents();
        let mut total_width = regular + pinned;
        if self.source.presentation.view == GridViewMode::Cards {
            total_width = f64::from((bounds.width - thickness).max(0.0));
            pinned = 0.0;
        }
        let mut vertical =
            total_height > f64::from((bounds.height - self.model.config().header_height).max(0.0));
        let horizontal =
            total_width > f64::from(bounds.width - if vertical { thickness } else { 0.0 });
        vertical |= total_height
            > f64::from(
                (bounds.height
                    - self.model.config().header_height
                    - if horizontal { thickness } else { 0.0 })
                .max(0.0),
            );
        let viewport = Rect::new(
            bounds.x,
            bounds.y,
            (bounds.width - if vertical { thickness } else { 0.0 }).max(0.0),
            (bounds.height - if horizontal { thickness } else { 0.0 }).max(0.0),
        );
        self.scroll_bars.clear();
        let (x, y) = self.model.scroll_offset();
        let mut add = |track: Rect, horizontal: bool, visible: f64, total: f64, offset: f64| {
            let length = if horizontal {
                track.width
            } else {
                track.height
            };
            let thumb_length = (length * (visible / total.max(1.0)) as f32)
                .max(20.0)
                .min(length);
            let maximum = (total - visible).max(0.0);
            let start = if maximum > 0.0 {
                (length - thumb_length) * (offset / maximum).clamp(0.0, 1.0) as f32
            } else {
                0.0
            };
            let thumb = if horizontal {
                Rect::new(
                    track.x + start,
                    track.y + 3.0,
                    thumb_length,
                    (track.height - 6.0).max(0.0),
                )
            } else {
                Rect::new(
                    track.x + 3.0,
                    track.y + start,
                    (track.width - 6.0).max(0.0),
                    thumb_length,
                )
            };
            self.scroll_bars.push(GridScrollBar {
                track,
                thumb,
                horizontal,
                maximum,
            });
        };
        if vertical {
            add(
                Rect::new(
                    viewport.x + viewport.width,
                    viewport.y,
                    thickness,
                    viewport.height,
                ),
                false,
                f64::from((viewport.height - self.model.config().header_height).max(0.0)),
                total_height,
                y,
            );
        }
        if horizontal {
            add(
                Rect::new(
                    viewport.x,
                    viewport.y + viewport.height,
                    viewport.width,
                    thickness,
                ),
                true,
                (f64::from(viewport.width) - pinned).max(0.0),
                (total_width - pinned).max(0.0),
                x,
            );
        }
        viewport
    }
    fn scroll_pointer(
        &mut self,
        event: &InputEvent,
    ) -> Result<bool, rust_desktop_ui_treegrid::GridError> {
        match event {
            InputEvent::PointerDown {
                position,
                button: PointerButton::Primary,
                ..
            } => {
                let Some(bar) = self
                    .scroll_bars
                    .iter()
                    .copied()
                    .find(|bar| bar.track.contains(position.x, position.y))
                else {
                    return Ok(false);
                };
                let coord = if bar.horizontal {
                    position.x
                } else {
                    position.y
                };
                let (x, y) = self.model.scroll_offset();
                let mut offset = if bar.horizontal { x } else { y };
                if !bar.thumb.contains(position.x, position.y) {
                    let (start, length, thumb) = if bar.horizontal {
                        (bar.track.x, bar.track.width, bar.thumb.width)
                    } else {
                        (bar.track.y, bar.track.height, bar.thumb.height)
                    };
                    offset = f64::from(
                        ((coord - start - thumb / 2.0) / (length - thumb).max(1.0)).clamp(0.0, 1.0),
                    ) * bar.maximum;
                    self.model.scroll_to(
                        if bar.horizontal { offset } else { x },
                        if bar.horizontal { y } else { offset },
                    )?;
                }
                self.scroll_drag = Some(GridScrollDrag {
                    bar,
                    start: coord,
                    offset,
                });
                Ok(true)
            }
            InputEvent::PointerMoved { position } if self.scroll_drag.is_some() => {
                let drag = self.scroll_drag.unwrap();
                let (coord, travel) = if drag.bar.horizontal {
                    (position.x, drag.bar.track.width - drag.bar.thumb.width)
                } else {
                    (position.y, drag.bar.track.height - drag.bar.thumb.height)
                };
                let offset = drag.offset
                    + f64::from((coord - drag.start) / travel.max(1.0)) * drag.bar.maximum;
                let (x, y) = self.model.scroll_offset();
                self.model.scroll_to(
                    if drag.bar.horizontal { offset } else { x },
                    if drag.bar.horizontal { y } else { offset },
                )?;
                Ok(true)
            }
            InputEvent::PointerUp {
                button: PointerButton::Primary,
                ..
            } if self.scroll_drag.is_some() => {
                self.scroll_drag = None;
                Ok(true)
            }
            _ => Ok(false),
        }
    }
}

fn row_key(key: i64) -> RowKey {
    RowKey(u64::from_ne_bytes(key.to_ne_bytes()))
}
fn data_key(key: RowKey) -> i64 {
    i64::from_ne_bytes(key.0.to_ne_bytes())
}
fn error(error: impl fmt::Display) -> ControlError {
    ControlError::Invalid(error.to_string())
}
fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && name
            .bytes()
            .enumerate()
            .all(|(i, c)| c == b'_' || c.is_ascii_alphabetic() || (i > 0 && c.is_ascii_digit()))
}

impl Controls {
    /// Wake this view after published changes to its data sources. The callback
    /// only schedules an update (for example AppWaker::wake); it must not borrow
    /// Controls or a DataSource. Passing None drops all subscription guards.
    /// Sources added later and adapters replaced in place remain observed.
    pub fn set_data_waker(&mut self, callback: Option<Rc<dyn Fn()>>) -> Result<(), ControlError> {
        let previous = std::mem::replace(
            &mut self.data_wake,
            DataWake {
                callback,
                subscriptions: HashMap::new(),
            },
        );
        if let Err(error) = self.sync_data_wakes() {
            self.data_wake = previous;
            return Err(error);
        }
        Ok(())
    }

    pub(super) fn sync_data_wakes(&mut self) -> Result<(), ControlError> {
        let Some(callback) = &self.data_wake.callback else {
            return Ok(());
        };
        let mut sources = HashMap::new();
        for source in self
            .data_sources
            .values()
            .chain(self.grids.values().map(|grid| &grid.source.handle))
            .chain(
                self.grids
                    .values()
                    .flat_map(|g| g.source.choice_labels.values().map(|c| &c.editor.source)),
            )
            .chain(
                self.grids
                    .values()
                    .flat_map(|g| g.source.unbound.iter().map(|(_, u)| &u.source)),
            )
            .chain(
                self.grids
                    .values()
                    .filter_map(|grid| grid.source.detail.as_ref().map(|detail| &detail.source)),
            )
        {
            sources
                .entry(Rc::as_ptr(source))
                .or_insert_with(|| source.clone());
        }
        let mut added = Vec::new();
        for (&key, source) in &sources {
            if !self.data_wake.subscriptions.contains_key(&key) {
                let callback = callback.clone();
                if let Some(subscription) = source
                    .try_borrow()
                    .map_err(|_| error("Grid source is already borrowed"))?
                    .subscribe_notifications(Box::new(move |_| callback()))
                    .map_err(error)?
                {
                    added.push((
                        key,
                        DataWakeSubscription {
                            _source: Rc::downgrade(source),
                            _subscription: subscription,
                        },
                    ));
                }
            }
        }
        self.data_wake
            .subscriptions
            .retain(|key, _| sources.contains_key(key));
        self.data_wake.subscriptions.extend(added);
        Ok(())
    }
    pub fn register_data_source(
        &mut self,
        name: impl Into<String>,
        source: DataSourceHandle,
    ) -> Result<(), ControlError> {
        let name = name.into();
        if !valid_name(&name) || self.data_sources.contains_key(&name) {
            return Err(error("Data source name must be nonempty and unique"));
        }
        self.data_sources.insert(name.clone(), source);
        if let Err(error) = self.sync_data_wakes() {
            self.data_sources.remove(&name);
            return Err(error);
        }
        Ok(())
    }
    pub fn data_source(&self, name: &str) -> Option<DataSourceHandle> {
        self.data_sources.get(name).cloned()
    }

    pub fn grid_control(
        &mut self,
        parent: WidgetId,
        source: DataSourceHandle,
        mut settings: GridControlSettings,
        mut style: LayoutStyle,
    ) -> Result<WidgetId, ControlError> {
        let auto_columns = settings.columns.is_empty();
        let _ = source
            .try_borrow_mut()
            .map_err(|_| error("Grid source is already borrowed"))?
            .synchronize();
        {
            let data = source
                .try_borrow()
                .map_err(|_| error("Grid source is already borrowed"))?;
            if settings.columns.is_empty() {
                settings.columns = data
                    .table()
                    .schema()
                    .fields()
                    .iter()
                    .map(|field| GridControlColumn {
                        read_only: field.read_only,
                        ..GridControlColumn::new(&field.name, &field.title, 160.0)
                    })
                    .collect();
            }
            if settings.columns.len() > 64 {
                return Err(error("GridControl supports at most 64 columns"));
            }
            let mut seen = HashSet::new();
            for column in &settings.columns {
                if !seen.insert(&column.field)
                    || (column.expression.is_none()
                        && column.unbound.is_none()
                        && data.table().schema().field(&column.field).is_none())
                {
                    return Err(error("Grid columns require unique, known data fields"));
                }
                if column.field.is_empty()
                    || column.field.len() > 256
                    || column.field.contains('\0')
                    || column.title.len() > 4096
                    || column.min_width < 32.0
                    || column.max_width > 4096.0
                {
                    return Err(error(
                        "Invalid GridControl column identifier, caption or width limits",
                    ));
                }
            }
        }
        for column in &mut settings.columns {
            if column.expression.is_some() {
                column.read_only = true;
            }
        }
        let columns = settings
            .columns
            .iter()
            .enumerate()
            .map(|(i, c)| GridColumn {
                id: ColumnId(i as u64),
                title: c.title.clone(),
                width: c.width,
                min_width: c.min_width,
                max_width: c.max_width,
                pinned: c.pinned,
                editable: !settings.is_read_only && !c.read_only,
            })
            .collect();
        let mut model = TreeGrid::new(columns).map_err(error)?;
        let metrics = GridMetrics::new(self.theme, false);
        metrics.apply(&mut model, GridViewMode::Table)?;
        model.flat_presentation = true;
        let mut snapshot = SnapshotSource::new(source, &settings.columns)?;
        model.refresh(&mut snapshot).map_err(error)?;
        // Synchronize accepted query indicators without calling the adapter.
        let query = snapshot.query();
        model.set_query_presentation(query);
        style.kind = LayoutKind::Overlay;
        if style.height == Length::Auto && style.flex_grow == 0.0 {
            style.height = Length::Px(320.0);
        }
        let id = self.panel(parent, style)?;
        self.controls.get_mut(&id).unwrap().role = Some(Role::Grid);
        self.edit_props(id, |props| props.focusable = true)?;
        let editor = self.edit_box(
            id,
            "Cell value",
            "",
            LayoutStyle {
                width: Length::Px(100.0),
                height: Length::Px(28.0),
                ..Default::default()
            },
        )?;
        self.controls.get_mut(&editor).unwrap().cell_editor = Some(CellEditor::Table);
        self.edit_props(editor, |props| {
            props.visible = false;
            props.collapsed = true;
        })?;
        let arrangement = settings
            .columns
            .iter()
            .map(|c| GridColumnArrangement {
                field: c.field.clone(),
                visible: true,
                width: c.width,
                pinned: c.pinned,
            })
            .collect();
        self.grids.insert(
            id,
            GridState {
                settings,
                auto_columns,
                records: Default::default(),
                transfer: Default::default(),
                relations: Default::default(),
                search: String::new(),
                source: snapshot,
                model,
                frame: GridFrame::default(),
                editor,
                session: None,
                error: None,
                source_error: None,
                scroll_bars: Vec::new(),
                scroll_drag: None,
                group_drag: None,
                band_drag: None,
                band_policy: None,
                chooser: None,
                selection_validator: None,
                filter_validator: None,
                criteria_validator: None,
                workflow: Default::default(),
                custom: Default::default(),
                reveal_selected: false,
                bounds: None,
                selected_key: None,
                arrangement,
                cell_templates: HashMap::new(),
                legacy_editor: editor,
                typed_editor: None,
                editor_recipes: HashMap::new(),
                conditional_editors: HashMap::new(),
                metrics,
            },
        );
        Ok(id)
    }

    pub fn grid_frame(&self, id: WidgetId) -> Option<&GridFrame> {
        self.grids.get(&id).map(|g| &g.frame)
    }
    pub fn grid_source(&self, id: WidgetId) -> Option<DataSourceHandle> {
        self.grids.get(&id).map(|g| Rc::clone(&g.source.handle))
    }
    pub fn grid_field_schema(
        &self,
        id: WidgetId,
        field: &str,
    ) -> Option<&rust_desktop_ui_data::FieldSchema> {
        self.grids.get(&id)?.source.table.schema().field(field)
    }
    pub fn grid_settings(&self, id: WidgetId) -> Option<&GridControlSettings> {
        self.grids.get(&id).map(|g| &g.settings)
    }
    pub fn grid_editor(&self, id: WidgetId) -> Option<WidgetId> {
        self.grids
            .get(&id)
            .and_then(|g| g.session.as_ref().map(|_| g.editor))
    }
    pub fn grid_focused_column(&self, id: WidgetId) -> Option<ColumnId> {
        self.grids.get(&id).and_then(|g| g.model.focused_column())
    }
    /// Logical coordinate identity, unaffected by selection and scrolling.
    pub fn grid_structure_revision(&self, id: WidgetId) -> Option<(u64, u64, u64)> {
        self.grids.get(&id).map(|g| g.model.structure_revision())
    }
    /// Visible columns in logical accessibility order, including offscreen ones.
    pub fn grid_accessible_columns(&self, id: WidgetId) -> Option<Vec<ColumnId>> {
        let grid = self.grids.get(&id)?;
        Some(grid.model.display_column_order())
    }
    /// Materialize a logical cell without focusing/selecting or accepting an
    /// editor. An active edit prevents viewport relocation and remains intact.
    pub fn grid_realize_cell(
        &mut self,
        id: WidgetId,
        row: usize,
        column: ColumnId,
    ) -> Result<bool, ControlError> {
        if !self.is_enabled(id) || !self.semantics().iter().any(|node| node.id == id) {
            return Ok(false);
        }
        let grid = self
            .grids
            .get_mut(&id)
            .ok_or_else(|| error("Unknown GridControl"))?;
        if grid.session.is_some()
            || grid.source.presentation.view == GridViewMode::Cards
            || row >= grid.model.row_count()
        {
            return Ok(false);
        }
        // A data notification can still be queued behind the AT request.
        // Never interpret old coordinates against a newly published source.
        if grid.source.handle.try_borrow().ok().is_none_or(|source| {
            source.revision() != grid.source.revision
                || (grid.source.formulas.is_empty()
                    && grid.source.unbound.is_empty()
                    && source.query() != &grid.source.data_query)
        }) {
            return Ok(false);
        }
        if grid.source.choices_changed()?
            || unbound::revisions(&grid.source.unbound)? != grid.source.value_revisions
        {
            return Ok(false);
        }
        let Some(x) = grid.model.column_scroll_start(column) else {
            return Ok(false);
        };
        grid.model
            .scroll_to(x, grid.model.record_top(row))
            .map_err(error)?;
        grid.reveal_selected = false;
        self.scene_dirty = true;
        Ok(true)
    }
    pub fn grid_error(&self, id: WidgetId) -> Option<&str> {
        self.grids
            .get(&id)
            .and_then(|g| g.error.as_deref().or(g.source_error.as_deref()))
    }
    pub fn grid_selected_key(&self, id: WidgetId) -> Option<i64> {
        self.grids.get(&id).and_then(|g| g.selected_key)
    }
    pub fn grid_filter(&self, id: WidgetId) -> Option<&str> {
        self.grids.get(&id).map(|g| g.model.query().filter.as_str())
    }
    pub(crate) fn chain_grid_selection_validator(
        &mut self,
        id: WidgetId,
        validator: SelectionValidator,
    ) -> Result<(), ControlError> {
        let grid = self
            .grids
            .get_mut(&id)
            .ok_or_else(|| error("Unknown GridControl"))?;
        let previous = grid.selection_validator.take();
        grid.selection_validator = Some(SelectionValidator::new(move |keys| {
            if let Some(previous) = &previous {
                previous.check(keys)?;
            }
            validator.check(keys)
        }));
        Ok(())
    }
    pub(crate) fn chain_grid_filter_validator(
        &mut self,
        id: WidgetId,
        validator: EditorValidator,
    ) -> Result<(), ControlError> {
        let grid = self
            .grids
            .get_mut(&id)
            .ok_or_else(|| error("Unknown GridControl"))?;
        let previous = grid.filter_validator.take();
        grid.filter_validator = Some(EditorValidator::new(move |text| {
            if let Some(previous) = &previous {
                previous.check(text)?;
            }
            validator.check(text)
        }));
        Ok(())
    }
    pub(crate) fn chain_grid_criteria_validator(
        &mut self,
        id: WidgetId,
        validator: EditorValidator,
    ) -> Result<(), ControlError> {
        let grid = self
            .grids
            .get_mut(&id)
            .ok_or_else(|| error("Unknown GridControl"))?;
        let previous = grid.criteria_validator.take();
        grid.criteria_validator = Some(EditorValidator::new(move |text| {
            if let Some(previous) = &previous {
                previous.check(text)?;
            }
            validator.check(text)
        }));
        Ok(())
    }
    pub fn set_grid_selected_key(
        &mut self,
        id: WidgetId,
        key: Option<i64>,
    ) -> Result<(), ControlError> {
        if self.grids.contains_key(&id) && self.grid_selected_key(id) == key {
            return Ok(());
        }
        if self.grid_editor(id).is_some() {
            return Err(error(
                "Finish the active cell edit before changing selection",
            ));
        }
        self.sync_grids()?;
        let grid = self
            .grids
            .get_mut(&id)
            .ok_or_else(|| error("Unknown GridControl"))?;
        grid.validate_selection(key)?;
        if let Some(key) = key {
            if let Some(row) = grid.source.table.row(key) {
                grid.source
                    .check_relation_row(grid.source.table.schema(), row)?;
            }
            if grid.source.table.row(key).is_none() {
                return Err(error("Unknown grid row"));
            }
            if grid
                .model
                .visible_index(&grid.source, row_key(key))
                .is_some()
            {
                grid.model
                    .select(&grid.source, row_key(key), SelectionModifiers::default())
                    .map_err(error)?;
                grid.reveal_selected = true;
            } else {
                grid.model.clear_selection();
            }
        } else {
            grid.model.clear_selection();
        }
        grid.set_current(key);
        self.scene_dirty = true;
        Ok(())
    }
    pub fn set_grid_filter(&mut self, id: WidgetId, filter: &str) -> Result<(), ControlError> {
        if filter.len() > 4096 {
            return Err(error("Grid FilterText exceeds 4096 bytes"));
        }
        if self.grid_editor(id).is_some() {
            return Err(error("Finish the active cell edit before filtering"));
        }
        self.sync_grids()?;
        let grid = self
            .grids
            .get_mut(&id)
            .ok_or_else(|| error("Unknown GridControl"))?;
        let mut query = grid.source.data_query.clone();
        if let Some(validator) = &grid.filter_validator {
            validator.check(filter).map_err(error)?;
        }
        query.filter = filter.to_owned();
        self.apply_grid_query(id, query)
    }
    /// Activate a visible column header using its current sort direction.
    pub fn toggle_grid_header_sort(
        &mut self,
        id: WidgetId,
        column: ColumnId,
        extend: bool,
    ) -> Result<(), ControlError> {
        if !self.effective_enabled(id) || self.grid_editor(id).is_some() {
            return Err(error("Grid header is unavailable"));
        }
        self.sync_grids()?;
        let grid = self
            .grids
            .get_mut(&id)
            .ok_or_else(|| error("Unknown grid"))?;
        grid.model
            .toggle_header_sort(&mut grid.source, column, extend)
            .map_err(error)?;
        grid.restore_selection()?;
        self.scene_dirty = true;
        Ok(())
    }
    /// Sort projected fields with the same typed ordering used by header gestures.
    pub fn set_grid_sort(
        &mut self,
        id: WidgetId,
        sort: Vec<SortDescriptor>,
    ) -> Result<(), ControlError> {
        if self.grid_editor(id).is_some() {
            return Err(error("Finish the active cell edit before sorting"));
        }
        self.sync_grids()?;
        let grid = self
            .grids
            .get(&id)
            .ok_or_else(|| error("Unknown GridControl"))?;
        if sort.iter().any(|s| !grid.source.fields.contains(&s.field)) {
            return Err(error("Unknown grid sort column"));
        }
        let mut query = grid.source.data_query.clone();
        query.sort = sort;
        self.apply_grid_query(id, query)
    }
    fn apply_grid_query(&mut self, id: WidgetId, query: DataQuery) -> Result<(), ControlError> {
        let grid = self
            .grids
            .get_mut(&id)
            .ok_or_else(|| error("Unknown GridControl"))?;
        let result = grid.source.apply_data_query(query);
        grid.error = result.as_ref().err().map(ToString::to_string);
        if result.is_ok() {
            let mut source = grid.source.clone();
            let arrangement = grid.current_arrangement();
            let model = grid.make_model(&mut source, &arrangement)?;
            grid.source = source;
            grid.model = model;
            grid.model.set_query_presentation(grid.source.query());
            grid.restore_selection()?;
        }
        self.scene_dirty = true;
        result.map(|_| ()).map_err(error)
    }
    pub fn set_grid_read_only(&mut self, id: WidgetId, value: bool) -> Result<(), ControlError> {
        let grid = self
            .grids
            .get_mut(&id)
            .ok_or_else(|| error("Unknown GridControl"))?;
        grid.settings.is_read_only = value;
        let visible: Vec<_> = grid.model.columns().iter().map(|c| c.id).collect();
        for id in visible {
            let column = &grid.settings.columns[id.0 as usize];
            grid.model
                .set_column_editable(id, !value && !column.read_only)
                .map_err(error)?;
        }
        if grid.session.is_some() {
            self.set_grid_editor_read_only(id, value)?;
        }
        self.scene_dirty = true;
        Ok(())
    }
    pub fn grid_scroll_to(&mut self, id: WidgetId, x: f64, y: f64) -> Result<(), ControlError> {
        let grid = self
            .grids
            .get_mut(&id)
            .ok_or_else(|| error("Unknown GridControl"))?;
        if grid.session.is_some() {
            return Err(error("Finish the active cell edit before scrolling"));
        }
        grid.model.scroll_to(x, y).map_err(error)?;
        self.scene_dirty = true;
        Ok(())
    }
    pub fn grid_scroll_by(&mut self, id: WidgetId, dx: f64, dy: f64) -> Result<(), ControlError> {
        if self.grid_editor(id).is_some() && !self.commit_grid_edit(id)? {
            return Err(error("The active grid edit is invalid"));
        }
        let grid = self
            .grids
            .get_mut(&id)
            .ok_or_else(|| error("Unknown GridControl"))?;
        grid.model.scroll_by(dx, dy).map_err(error)?;
        self.scene_dirty = true;
        Ok(())
    }
    pub fn grid_focus_cell(
        &mut self,
        id: WidgetId,
        key: i64,
        field: Option<&str>,
    ) -> Result<(), ControlError> {
        if self.grid_editor(id).is_some() && !self.commit_grid_edit(id)? {
            return Err(error("The active grid edit is invalid"));
        }
        self.sync_grids()?;
        let grid = self
            .grids
            .get_mut(&id)
            .ok_or_else(|| error("Unknown GridControl"))?;
        let column = if let Some(field) = field {
            ColumnId(
                grid.source
                    .fields
                    .iter()
                    .position(|candidate| candidate == field)
                    .ok_or_else(|| error("Unknown grid field"))? as u64,
            )
        } else {
            grid.model.focused_column().unwrap_or(ColumnId(0))
        };
        grid.validate_selection(Some(key))?;
        grid.model
            .focus_cell(
                &grid.source,
                row_key(key),
                column,
                SelectionModifiers::default(),
            )
            .map_err(error)?;
        grid.set_current(Some(key));
        self.runtime.apply(Mutation::Focus(Some(id)))?;
        self.synchronize_editor_focus()?;
        self.scene_dirty = true;
        Ok(())
    }
    pub fn pin_grid_column(
        &mut self,
        id: WidgetId,
        field: &str,
        pinned: bool,
    ) -> Result<(), ControlError> {
        let grid = self
            .grids
            .get_mut(&id)
            .ok_or_else(|| error("Unknown GridControl"))?;
        let index = grid
            .settings
            .columns
            .iter()
            .position(|c| c.field == field)
            .ok_or_else(|| error("Unknown grid field"))?;
        grid.model
            .pin_column(ColumnId(index as u64), pinned)
            .map_err(error)?;
        grid.settings.columns[index].pinned = pinned;
        self.scene_dirty = true;
        Ok(())
    }
    pub fn begin_grid_edit(
        &mut self,
        id: WidgetId,
        key: i64,
        field: &str,
    ) -> Result<(), ControlError> {
        if !self.effective_enabled(id)
            || !self.grid_relation_live(id)
            || self.grid_row_draft(id).is_some()
        {
            return Err(error("Grid is disabled or a record edit is active"));
        }
        if self.grid_editor(id).is_some() {
            return Err(error("A cell edit is already active"));
        }
        self.sync_grids()?;
        let grid = self
            .grids
            .get(&id)
            .ok_or_else(|| error("Unknown GridControl"))?;
        let index = grid
            .settings
            .columns
            .iter()
            .position(|c| c.field == field)
            .ok_or_else(|| error("Unknown grid field"))?;
        if grid.settings.is_read_only
            || grid.settings.columns[index].read_only
            || !grid.source.editable(row_key(key), ColumnId(index as u64))
        {
            return Err(error("Grid cell is read-only"));
        }
        if grid
            .model
            .visible_index(&grid.source, row_key(key))
            .is_none()
        {
            return Err(error("Grid row is not visible"));
        }
        let expected = grid
            .source
            .table
            .value(key, field)
            .cloned()
            .ok_or_else(|| error("Unknown row or field"))?;
        if !grid
            .model
            .columns()
            .iter()
            .any(|c| c.id == ColumnId(index as u64))
        {
            return Err(error("Grid column is hidden"));
        }
        if grid.editor_recipes.contains_key(&ColumnId(index as u64)) {
            return self.begin_typed_grid_edit(id, key, index, expected);
        }
        let display = expected.display();
        if display.chars().any(single_line_separator) {
            return Err(error(
                "The cell contains multiline text; use the typed data source to edit it losslessly",
            ));
        }
        let editor = grid.editor;
        let editor_settings = &self
            .controls
            .get(&editor)
            .ok_or_else(|| error("Missing grid cell editor"))?
            .editor;
        // A valid data payload can expand beyond the editor capacity, notably
        // binary values displayed as hex. Reject before selection or session
        // changes; the typed source remains available for lossless writes.
        editor_limits(editor_settings.max_length)
            .validate(&display)
            .map_err(|_| {
                error("The cell exceeds editor limits; use the typed data source to edit it losslessly")
            })?;
        grid.validate_selection(Some(key))?;
        // Loading validates the application rules exactly once and is atomic
        // on rejection. Do it before opening or moving the cell session.
        if let CommitOutcome::Invalid(message) = self.set_editor_value(editor, &display)? {
            return Err(error(message));
        }
        let grid = self.grids.get_mut(&id).unwrap();
        grid.model
            .focus_cell(
                &grid.source,
                row_key(key),
                ColumnId(index as u64),
                SelectionModifiers::default(),
            )
            .map_err(error)?;
        grid.set_current(Some(key));
        grid.model
            .begin_edit(&grid.source, row_key(key), ColumnId(index as u64))
            .map_err(error)?;
        grid.records.emit(GridRecordEvent::Begin(key));
        grid.session = Some(CellSession {
            row: key,
            field: field.to_owned(),
            expected: expected.clone(),
        });
        grid.error = None;
        self.set_read_only(editor, false)?;
        self.edit_props(editor, |props| {
            props.visible = true;
            props.collapsed = false;
        })?;
        self.sync_grids()?;
        self.runtime.apply(Mutation::Focus(Some(editor)))?;
        self.scene_dirty = true;
        Ok(())
    }
    pub fn commit_grid_edit(&mut self, id: WidgetId) -> Result<bool, ControlError> {
        Ok(matches!(
            self.commit_grid_editor(id)?,
            CommitOutcome::Committed | CommitOutcome::Unchanged
        ))
    }
    pub(super) fn commit_grid_editor(
        &mut self,
        id: WidgetId,
    ) -> Result<CommitOutcome, ControlError> {
        let grid = self
            .grids
            .get(&id)
            .ok_or_else(|| error("Unknown GridControl"))?;
        let editor = grid.editor;
        let session = grid
            .session
            .as_ref()
            .ok_or_else(|| error("No active grid cell edit"))?;
        let (row, field, expected) = (session.row, session.field.clone(), session.expected.clone());
        if grid.settings.is_read_only || !self.is_enabled(id) {
            return Ok(self.grid_edit_failure(id, "Grid cell is read-only".into()));
        }
        let text = self.document(editor).map(|d| d.text().to_owned());
        if self
            .document(editor)
            .is_some_and(|d| d.composition().is_some())
        {
            return Ok(CommitOutcome::CompositionActive);
        }
        let value = if grid
            .typed_editor
            .as_ref()
            .is_some_and(|h| h.editor == editor)
        {
            self.grid_typed_value(id)
        } else {
            grid.source
                .table
                .schema()
                .field(&field)
                .ok_or_else(|| "Unknown field".to_owned())
                .and_then(|schema| {
                    let text = text.as_deref().ok_or("Grid editor was removed")?;
                    if text == expected.display() {
                        Ok(expected.clone())
                    } else {
                        schema.parse(text).map_err(|e| e.to_string())
                    }
                })
        };
        let value = match value {
            Ok(value) => value,
            Err(message) => return Ok(self.grid_edit_failure(id, message)),
        };
        if let Some(text) = &text {
            if let Err(message) = self.validate_editor_value(editor, text) {
                return Ok(self.grid_edit_failure(id, message));
            }
            if let Some(outcome) = self.begin_async_editor_commit(editor, text)? {
                return Ok(outcome);
            }
        }
        if !self.grid_relation_live(id) {
            return Ok(self.grid_edit_failure(id, "The master record changed".into()));
        }
        let snapshot = &self.grids[&id].source;
        let result = snapshot.write_cell(
            row,
            &field,
            &expected,
            value.clone(),
            self.grids[&id].records.validator.as_ref(),
        );
        match result {
            Ok(changed) => {
                let control = self.controls.get_mut(&editor).unwrap();
                if let Some(text) = &text {
                    control.accepted_value.clone_from(text);
                }
                control.validation_error = None;
                if changed {
                    self.edit_events.push(EditEvent::Committed {
                        id: editor,
                        value: text.unwrap_or_else(|| value.display()),
                    });
                }
                if self.document(editor).is_some() {
                    self.rich_value_committed(editor)?;
                }
                self.finish_grid_edit(id, Some(&value))?;
                Ok(if changed {
                    CommitOutcome::Committed
                } else {
                    CommitOutcome::Unchanged
                })
            }
            Err(message) => Ok(self.grid_edit_failure(id, message)),
        }
    }
    pub fn cancel_grid_edit(&mut self, id: WidgetId) -> Result<(), ControlError> {
        if self.grid_editor(id).is_none() {
            return Ok(());
        }
        let editor = self.grids[&id].editor;
        if self.document(editor).is_some() {
            self.cancel_edit(editor)?;
        }
        self.finish_grid_edit(id, None)
    }
    fn finish_grid_edit(
        &mut self,
        id: WidgetId,
        committed: Option<&CellValue>,
    ) -> Result<(), ControlError> {
        if let Some(popup)=&self.rich.popup
            && self.grids.get(&id).and_then(|g|g.typed_editor.as_ref()).is_some_and(|h|
                h.owner==popup.owner && matches!(&h.recipe,editors::GridRecipe::Custom(c) if c.choice().is_some())) {
            self.close_rich_popup(true)?;
        }
        let grid = self
            .grids
            .get_mut(&id)
            .ok_or_else(|| error("Unknown GridControl"))?;
        if let (Some(session), Some(host)) = (&grid.session, &grid.typed_editor)
            && host.editor == grid.editor
            && let editors::GridRecipe::Custom(custom) = &host.recipe
        {
            custom.closed(
                session.row,
                &host.schema,
                committed.unwrap_or(&session.expected),
                committed.is_some(),
            );
        }
        if let Some(session) = grid.session.take() {
            grid.records.emit(if committed.is_some() {
                GridRecordEvent::Saved(session.row)
            } else {
                GridRecordEvent::Cancel(session.row)
            });
        }
        grid.model.cancel_edit();
        grid.error = None;
        let editor = grid.editor;
        let host = grid
            .typed_editor
            .as_ref()
            .filter(|h| h.editor == editor)
            .map_or(editor, |h| h.host);
        grid.editor = grid.legacy_editor;
        if self.runtime.focused() == Some(editor) {
            self.runtime.apply(Mutation::Focus(Some(id)))?;
        }
        self.invalidate_async_editor(editor);
        self.edit_props(host, |props| {
            props.visible = false;
            props.collapsed = true;
        })?;
        self.scene_dirty = true;
        Ok(())
    }
    pub(super) fn grid_owner_of_editor(&self, editor: WidgetId) -> Option<WidgetId> {
        self.grids
            .iter()
            .find_map(|(&id, g)| (g.editor == editor && g.session.is_some()).then_some(id))
    }
    pub(super) fn preflight_grid_removal(&self, id: WidgetId) -> Result<(), ControlError> {
        if self.grids.values().any(|g| {
            g.editor == id
                || g.legacy_editor == id
                || g.typed_editor
                    .as_ref()
                    .is_some_and(|h| [h.host, h.owner, h.editor].contains(&id))
        }) {
            return Err(error("Remove the GridControl, not its cell editor"));
        }
        Ok(())
    }
    pub(super) fn cancel_grid_pointers(&mut self) {
        for grid in self.grids.values_mut() {
            grid.cancel_pointer();
            grid.workflow.hovered_header = None;
            grid.workflow.pointer = None;
        }
    }

    pub(super) fn sync_grids(&mut self) -> Result<(), ControlError> {
        self.sync_data_wakes()?;
        let ids: Vec<_> = self.grids.keys().copied().collect();
        let theme = self.theme.tokens();
        let chrome = self.theme.chrome();
        let mut synchronized = HashSet::new();
        for id in ids {
            let grid_source = &self.grids[&id].source;
            let sources = std::iter::once(&grid_source.handle)
                .chain(grid_source.detail.iter().map(|d| &d.source))
                .chain(grid_source.unbound.iter().map(|(_, u)| &u.source))
                .chain(grid_source.choice_labels.values().map(|c| &c.editor.source))
                .cloned()
                .collect::<Vec<_>>();
            for source in sources {
                if synchronized.insert(Rc::as_ptr(&source)) {
                    // Only adapters with notifications participate. SQL and default
                    // custom adapters keep explicit refresh; idle polling never loads data.
                    // The source retains a failed synchronization diagnostic and
                    // its previous accepted snapshot for every observing grid.
                    let _ = source
                        .try_borrow_mut()
                        .map_err(|_| error("Grid source is already borrowed"))?
                        .synchronize();
                }
            }
            let g = &self.grids[&id];
            if g.auto_columns
                && g.session.is_none()
                && g.records.draft.is_none()
                && g.source.relation.is_none()
                && g.source.table.schema()
                    != g.source
                        .handle
                        .try_borrow()
                        .map_err(error)?
                        .table()
                        .schema()
            {
                self.replace_grid_source(id, g.source.handle.clone())?;
            }
            let available = self.is_enabled(id);
            let bounds = self.runtime.bounds(id);
            let grid = self.grids.get_mut(&id).unwrap();
            grid.records.observe(grid.selected_key);
            let was_captured = grid.pointer_captured();
            let metrics = GridMetrics::new(self.theme, !grid.editor_recipes.is_empty());
            if grid.metrics != metrics {
                grid.cancel_pointer();
                metrics.apply(&mut grid.model, grid.source.presentation.view)?;
                grid.metrics = metrics;
            }
            if grid.bounds.is_some_and(|previous| Some(previous) != bounds) {
                grid.cancel_pointer();
            }
            grid.bounds = bounds;
            if !available {
                grid.cancel_pointer();
            }
            if grid.session.is_none()
                && (grid.source.revision
                    != grid
                        .source
                        .handle
                        .try_borrow()
                        .map_err(|_| error("Grid source is already borrowed"))?
                        .revision()
                    || grid.source.detail_changed()?
                    || grid.source.choices_changed()?
                    || unbound::revisions(&grid.source.unbound)? != grid.source.value_revisions)
            {
                grid.refresh_source()?;
            }
            if was_captured && !grid.pointer_captured() && self.runtime.captured() == Some(id) {
                self.runtime.apply(Mutation::CapturePointer(None))?;
            }
            let Some(bounds) = bounds else {
                continue;
            };
            self.theme.apply_table(&mut grid.model)?;
            if let Some(session) = &grid.session {
                let text = match &self.controls[&grid.editor].kind {
                    Kind::TextBox(doc) => doc.text().to_owned(),
                    _ => String::new(),
                };
                grid.model.set_edit_text(&text).map_err(error)?;
                let _ = session;
            }
            let view_bounds = grid.scroll_geometry(grid.presentation_bounds(bounds));
            grid.model
                .set_viewport(Size::new(view_bounds.width, view_bounds.height))
                .map_err(error)?;
            if grid.reveal_selected {
                if let (Some(row), Some(column)) =
                    (grid.model.focused(), grid.model.focused_column())
                {
                    grid.model
                        .focus_cell(&grid.source, row, column, SelectionModifiers::default())
                        .map_err(error)?;
                }
                grid.reveal_selected = false;
            }
            // Thumb positions must use the offset after selection reveal/clamping.
            grid.scroll_geometry(grid.presentation_bounds(bounds));
            let allow_hover = available
                && !grid.pointer_captured()
                && grid.workflow.panel.is_none()
                && grid.chooser.is_none()
                && self.popup.is_none()
                && self.rich.popup.is_none()
                && self.runtime.captured().is_none();
            let fluent = self.theme.uses_fluent_shades();
            let track = fluent && self.theme.density() != crate::ThemeDensity::Touch;
            // Keep the pointer, not a row key. Reprojection and scrolling change
            // the record at the same physical position without another move.
            let hover = grid
                .workflow
                .pointer
                .filter(|_| allow_hover && track)
                .filter(|p| {
                    bounds.contains(p.x, p.y)
                        && self
                            .runtime
                            .clip(id)
                            .is_some_and(|clip| clip.contains(p.x, p.y))
                })
                .map(|mut position| {
                    if position.y >= view_bounds.y + grid.model.config().header_height {
                        position.x = position.x.max(view_bounds.x);
                    }
                    GridHover {
                        position,
                        fill: self.theme.surface_hover(),
                    }
                });
            let header = rust_desktop_ui_treegrid::GridHeaderState {
                hovered: grid
                    .workflow
                    .hovered_header
                    .filter(|_| allow_hover && !track),
                open_filter: match &grid.workflow.panel {
                    Some(workflow::Panel::Facet(popup)) => grid
                        .source
                        .fields
                        .iter()
                        .position(|f| f == &popup.field)
                        .map(|i| ColumnId(i as u64)),
                    _ => None,
                },
                hide_idle_filters: self.theme.uses_fluent_shades()
                    && self.theme.density() != crate::ThemeDensity::Touch,
            };
            let mut frame = grid
                .model
                .paint_content_with_hover(&grid.source, view_bounds, header, hover)
                .map_err(error)?;
            if grid.measure_visible_rows(&frame, &mut self.engine)? {
                let body = grid.scroll_geometry(grid.presentation_bounds(bounds));
                frame = grid
                    .model
                    .paint_content_with_hover(&grid.source, body, header, hover)
                    .map_err(error)?;
            }
            grid.decorate_frame(view_bounds, &mut frame, self.theme, hover);
            views::center_scene_text(&mut frame.scene, &mut self.engine)?;
            grid.frame = frame;
            for row in &mut grid.frame.semantics.rows {
                for cell in &mut row.cells {
                    if cell.editing {
                        cell.validation_error =
                            self.controls[&grid.editor].validation_error.clone();
                    }
                }
            }
            let mut scene = grid.frame.scene.clone();
            grid.decorate_outer(bounds, &mut scene, self.theme.grid_band_fill());
            for bar in &grid.scroll_bars {
                scene.fill(bar.track, chrome.card_surface);
                let radius = bar.thumb.width.min(bar.thumb.height) * 0.5;
                scene.rounded_fill(bar.thumb, bar.track, radius, theme.muted);
            }
            grid.paint_workflow(bounds, &mut scene, self.theme, hover);
            grid.update_search_marks();
            grid.paint_navigation(bounds, &mut scene);
            grid.source_error = grid
                .source
                .handle
                .try_borrow()
                .map_err(|_| error("Grid source is already borrowed"))?
                .last_error()
                .map(ToString::to_string);
            let message = grid
                .error
                .clone()
                .or(grid.source_error.clone())
                .or_else(|| (grid.model.row_count() == 0).then(|| "Нет данных".to_owned()));
            if let Some(message) = message {
                let height =
                    28.0_f32.min((bounds.height - grid.model.config().header_height).max(0.0));
                let band = Rect::new(
                    bounds.x,
                    bounds.y + bounds.height - height,
                    bounds.width,
                    height,
                );
                scene.fill(band, chrome.card_surface);
                scene.text(TextRun {
                    sensitive: false,
                    bounds: Rect::new(
                        band.x + 8.0,
                        band.y + 3.0,
                        (band.width - 16.0).max(0.0),
                        (band.height - 6.0).max(0.0),
                    ),
                    clip: band,
                    text: message,
                    font_size: theme.font_size,
                    color: if grid.model.row_count() == 0 && grid.error.is_none() {
                        theme.muted
                    } else {
                        theme.error
                    },
                    weight: 400,
                    align: TextAlign::Start,
                    wrap: false,
                });
            }
            if grid.source.presentation.view == GridViewMode::Table {
                let w = bounds.width.min(1.);
                let h = bounds.height.min(1.);
                for (edge, strip) in [
                    (
                        RuleEdge::Top,
                        Rect::new(bounds.x, bounds.y, bounds.width, h),
                    ),
                    (
                        RuleEdge::Bottom,
                        Rect::new(bounds.x, bounds.y + bounds.height - h, bounds.width, h),
                    ),
                    (
                        RuleEdge::Left,
                        Rect::new(bounds.x, bounds.y, w, bounds.height),
                    ),
                    (
                        RuleEdge::Right,
                        Rect::new(bounds.x + bounds.width - w, bounds.y, w, bounds.height),
                    ),
                ] {
                    scene.fill_rect(strip, grid.model.palette.line, Some(edge));
                }
            }
            if let Some(visible) = self
                .runtime
                .clip(id)
                .and_then(|clip| bounds.intersection(clip))
            {
                grid.paint_filter_panel(visible, &mut scene);
            }
            grid.paint_chooser(bounds, &mut scene);
            if let Some(preview) = grid.header_feedback(bounds) {
                preview.paint(&mut scene, bounds, grid.model.palette);
            }
            let editor = grid
                .typed_editor
                .as_ref()
                .filter(|h| h.editor == grid.editor)
                .map_or(grid.editor, |h| h.host);
            let placement = grid
                .model
                .editor()
                .and_then(|e| grid.frame.cell_bounds(e.row, e.column));
            if let Some(placement) = placement {
                self.edit_props(editor, |props| {
                    props.style.offset = Point::new(placement.x - bounds.x, placement.y - bounds.y);
                    props.style.width = Length::Px(placement.width);
                    props.style.height = Length::Px(placement.height);
                })?;
            }
            views::center_scene_text(&mut scene, &mut self.engine)?;
            self.set_custom_scene(id, scene)?;
        }
        Ok(())
    }

    fn update_grid_hover(&mut self, event: &InputEvent, hit: Option<WidgetId>) {
        if self.grids.is_empty() {
            return;
        }
        let pointer = match event {
            InputEvent::PointerMoved { position }
            | InputEvent::PointerUp { position, .. }
            | InputEvent::PointerDown { position, .. }
            | InputEvent::Wheel { position, .. }
                if self.popup.is_none() && self.rich.popup.is_none() =>
            {
                hit.filter(|id| self.is_enabled(*id))
                    .map(|id| (id, *position))
            }
            InputEvent::PointerLeft
            | InputEvent::WindowFocused(false)
            | InputEvent::PointerMoved { .. } => None,
            _ => return,
        };
        for (id, grid) in &mut self.grids {
            let position = pointer.filter(|(target, _)| target == id).map(|(_, p)| p);
            let hovered = position.and_then(|p| match grid.frame.hit_test(p) {
                Some(rust_desktop_ui_treegrid::GridHitKind::Header(col)) => Some(col),
                _ => None,
            });
            if grid.workflow.hovered_header != hovered || grid.workflow.pointer != position {
                grid.workflow.pointer = position;
                grid.workflow.hovered_header = hovered;
                self.scene_dirty = true;
            }
        }
    }

    pub(super) fn grid_before_input(&mut self, event: &InputEvent) -> Result<bool, ControlError> {
        if self.popup.is_some() || self.rich.popup.is_some() {
            self.update_grid_hover(event, None);
            return Ok(false);
        }
        if matches!(event, InputEvent::WindowFocused(false)) {
            self.cancel_grid_pointers();
            for grid in self.grids.values_mut() {
                grid.workflow.panel = None;
                grid.chooser = None;
            }
            return Ok(false);
        }
        if let Some(owner) = self
            .runtime
            .focused()
            .and_then(|editor| self.grid_owner_of_editor(editor))
            && let InputEvent::KeyDown {
                key,
                repeat: false,
                modifiers,
            } = event
            && !modifiers.alt
            && !modifiers.control
            && !modifiers.super_key
        {
            match key {
                Key::Tab => return self.tab_from_grid_editor(owner, modifiers.shift),
                Key::Enter if !modifiers.shift => {
                    self.commit_grid_edit(owner)?;
                    return Ok(true);
                }
                Key::Escape
                    if self
                        .document(self.grids[&owner].editor)
                        .is_none_or(|d| d.composition().is_none()) =>
                {
                    self.cancel_grid_edit(owner)?;
                    return Ok(true);
                }
                _ => {}
            }
        }
        let hit = match event {
            InputEvent::PointerDown { position, .. }
            | InputEvent::PointerUp { position, .. }
            | InputEvent::PointerMoved { position }
            | InputEvent::Wheel { position, .. } => self.runtime.hit_test(*position),
            _ => self.runtime.focused(),
        };
        self.update_grid_hover(event, hit);
        if let InputEvent::PointerDown {
            position,
            button,
            modifiers,
        } = event
        {
            for (owner, g) in &mut self.grids {
                let plain = Some(*owner) == hit
                    && *button == PointerButton::Primary
                    && *modifiers == Default::default();
                g.prepare_click(*position, plain);
                if Some(*owner) != hit && g.workflow.panel.take().is_some() {
                    self.scene_dirty = true;
                }
            }
        }
        if matches!(
            event,
            InputEvent::KeyDown { .. } | InputEvent::Wheel { .. } | InputEvent::PointerLeft
        ) {
            for grid in self.grids.values_mut() {
                grid.reset_edit_click();
            }
        }
        let captured = self
            .grids
            .iter()
            .find_map(|(&id, g)| g.pointer_captured().then_some(id));
        let id = captured.or_else(|| hit.filter(|id| self.grids.contains_key(id)));
        let Some(id) = id.filter(|id| self.is_enabled(*id)) else {
            return Ok(false);
        };
        // Reject external RefCell borrows before dispatch can move focus,
        // selection or capture; accepted snapshot reads alone do not need I/O.
        {
            let grid = &self.grids[&id];
            let _source = grid
                .source
                .handle
                .try_borrow_mut()
                .map_err(|_| error("Grid source is already borrowed"))?;
            if let Some(detail) = &grid.source.detail {
                let _detail = detail
                    .source
                    .try_borrow_mut()
                    .map_err(|_| error("Grid detail source is already borrowed"))?;
            }
        }
        if self.grids[&id].session.is_some() {
            if let InputEvent::PointerDown { position, .. } | InputEvent::Wheel { position, .. } =
                event
            {
                let target = self.grids[&id].frame.hit_test(*position);
                if !self.commit_grid_edit(id)? {
                    return Ok(true);
                }
                self.update(self.viewport)?;
                // Sorting, filtering or regrouping the committed value may move the clicked record.
                if matches!(event, InputEvent::PointerDown { .. })
                    && target != self.grids[&id].frame.hit_test(*position)
                {
                    return Ok(true);
                }
            }
            if self.grids[&id].session.is_some() {
                return Ok(false);
            }
        }
        if matches!(
            event,
            InputEvent::KeyDown {
                key: Key::Escape,
                ..
            }
        ) && {
            let g = &self.grids[&id];
            g.model.pointer_captured() || g.group_drag.is_some() || g.band_drag.is_some()
        } {
            self.grids.get_mut(&id).unwrap().cancel_pointer();
            self.runtime.apply(Mutation::CapturePointer(None))?;
            self.scene_dirty = true;
            return Ok(true);
        }
        if self.grid_chooser_input(id, event)? {
            return Ok(true);
        }
        if self.grids[&id].workflow.panel.is_some() {
            return self.grid_workflow_input(id, event);
        }
        let cell_click = self.grids[&id].cell_click(event);
        if self.grid_custom_input(id, event)? || self.grid_workflow_input(id, event)? {
            return Ok(true);
        }
        if self.grid_band_input(id, event)? || self.grid_group_panel_input(id, event)? {
            return Ok(true);
        }
        let matches_grid_event = matches!(
            event,
            InputEvent::PointerDown {
                button: PointerButton::Primary,
                ..
            } | InputEvent::Wheel { .. }
        ) || (captured.is_some()
            && matches!(
                event,
                InputEvent::PointerMoved { .. }
                    | InputEvent::PointerUp {
                        button: PointerButton::Primary,
                        ..
                    }
            ))
            || matches!(
                event,
                InputEvent::KeyDown {
                    key: Key::F2
                        | Key::Enter
                        | Key::ArrowLeft
                        | Key::ArrowRight
                        | Key::ArrowUp
                        | Key::ArrowDown
                        | Key::PageUp
                        | Key::PageDown
                        | Key::Home
                        | Key::End,
                    ..
                }
            );
        if !matches_grid_event {
            return Ok(false);
        }
        let expansion = match event {
            InputEvent::PointerDown {
                position,
                button: PointerButton::Primary,
                ..
            } => match self.grids[&id].frame.hit_test(*position) {
                Some(rust_desktop_ui_treegrid::GridHitKind::Expander(row)) => Some(row),
                _ => None,
            },
            InputEvent::KeyDown {
                key: Key::Enter,
                repeat: false,
                ..
            } => self.grids[&id].model.focused().filter(|row| {
                !matches!(
                    self.grids[&id].source.row_kind(*row),
                    Some(GridRowKind::Record(_))
                )
            }),
            _ => None,
        };
        if expansion.is_some_and(|row| !self.grids[&id].model.is_expanded(row))
            && self.grids[&id].model.expanded_count() >= 4096
        {
            return Err(error(
                "Grid presentation supports at most 4096 expanded rows",
            ));
        }
        let report = self.runtime.dispatch(event.clone());
        if let Some(error) = report.errors.into_iter().next() {
            return Err(error.into());
        }
        if report.default_prevented {
            self.grids.get_mut(&id).unwrap().reset_edit_click();
            return Ok(true);
        }
        self.synchronize_editor_focus()?;
        let selection_candidate = self.grids[&id].selection_candidate(event);
        if let Some(candidate) = selection_candidate
            && let Err(message) = self.grids[&id].validate_selection(candidate)
        {
            let grid = self.grids.get_mut(&id).unwrap();
            grid.reset_edit_click();
            grid.error = Some(message.to_string());
            self.scene_dirty = true;
            return Ok(true);
        }
        let mut handled = true;
        let mut begin = None;
        let result = {
            let grid = self.grids.get_mut(&id).unwrap();
            if grid.scroll_pointer(event).map_err(error)? {
                Ok(())
            } else {
                match event {
                    InputEvent::PointerDown {
                        position,
                        button: PointerButton::Primary,
                        modifiers,
                    } => grid
                        .model
                        .pointer_down(
                            &mut grid.source,
                            &grid.frame,
                            *position,
                            SelectionModifiers {
                                shift: modifiers.shift,
                                control: modifiers.control,
                            },
                        )
                        .map(|_| ()),
                    InputEvent::PointerMoved { position } if captured.is_some() => {
                        grid.model.pointer_move(*position).map(|_| ())
                    }
                    InputEvent::PointerUp {
                        position,
                        button: PointerButton::Primary,
                        ..
                    } if captured.is_some() => grid
                        .model
                        .pointer_up(&mut grid.source, &grid.frame, *position)
                        .map(|_| ()),
                    InputEvent::Wheel {
                        delta, modifiers, ..
                    } => {
                        let (dx, dy) = (f64::from(delta.x), f64::from(delta.y));
                        if modifiers.shift {
                            grid.model.scroll_by(dx + dy, 0.0)
                        } else {
                            grid.model.scroll_by(dx, dy)
                        }
                    }
                    InputEvent::KeyDown {
                        key,
                        modifiers,
                        repeat,
                    } if !modifiers.alt && !modifiers.super_key => {
                        let selected = SelectionModifiers {
                            shift: modifiers.shift,
                            control: modifiers.control,
                        };
                        match key {
                            Key::F2 | Key::Enter if !repeat => {
                                if let (Some(row), Some(col)) =
                                    (grid.model.focused(), grid.model.focused_column())
                                {
                                    if matches!(
                                        grid.source.row_kind(row),
                                        Some(GridRowKind::Record(_))
                                    ) {
                                        begin = Some((
                                            data_key(row),
                                            grid.source.fields[col.0 as usize].clone(),
                                        ));
                                    } else if *key == Key::Enter {
                                        let expanded = !grid.model.is_expanded(row);
                                        grid.model
                                            .set_expanded(&mut grid.source, row, expanded)
                                            .map_err(error)?;
                                    }
                                }
                                Ok(())
                            }
                            Key::ArrowLeft | Key::ArrowRight => grid
                                .model
                                .navigate_column(&grid.source, *key == Key::ArrowRight),
                            _ => {
                                let key = match key {
                                    Key::ArrowUp => Some(GridKey::Up),
                                    Key::ArrowDown => Some(GridKey::Down),
                                    Key::PageUp => Some(GridKey::PageUp),
                                    Key::PageDown => Some(GridKey::PageDown),
                                    Key::Home => Some(GridKey::Home),
                                    Key::End => Some(GridKey::End),
                                    _ => None,
                                };
                                if let Some(key) = key {
                                    grid.model.navigate(&mut grid.source, key, selected)
                                } else {
                                    handled = false;
                                    Ok(())
                                }
                            }
                        }
                    }
                    _ => {
                        handled = false;
                        Ok(())
                    }
                }
            }
        };
        if !handled {
            return Ok(true);
        }
        if result.is_ok() {
            if let Some((key, field, point)) = cell_click
                && self
                    .grids
                    .get_mut(&id)
                    .unwrap()
                    .activate_cell_click(key, &field, point)
            {
                begin = Some((key, field));
            }
            if let Some(candidate) = selection_candidate {
                self.grids.get_mut(&id).unwrap().set_current(candidate);
            }
            if selection_candidate.is_some()
                || matches!(
                    event,
                    InputEvent::KeyDown {
                        key: Key::ArrowLeft | Key::ArrowRight,
                        ..
                    }
                )
            {
                self.grid_range_after_navigation(id, event)?;
            }
            self.grids.get_mut(&id).unwrap().restore_selection()?;
        }
        if let Err(message) = result {
            self.grids.get_mut(&id).unwrap().error = Some(message.to_string());
        }
        if self.grids[&id].pointer_captured() {
            self.runtime.apply(Mutation::CapturePointer(Some(id)))?;
        } else if captured.is_some() {
            self.runtime.apply(Mutation::CapturePointer(None))?;
        }
        if let Some((key, field)) = begin
            && let Err(message) = self.begin_grid_edit(id, key, &field)
        {
            self.grids.get_mut(&id).unwrap().error = Some(message.to_string());
        }
        self.scene_dirty = true;
        Ok(true)
    }
}
