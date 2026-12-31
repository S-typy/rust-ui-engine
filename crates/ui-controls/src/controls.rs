use crate::{
    ButtonChrome, ButtonContentLayout, ButtonIcon, ButtonStyle, ButtonVisualState, CommandId,
    CommandRegistry, CommitOutcome, EditBoxStyle, EditBoxVisualState, EditEvent, EditorSettings,
    EditorValidation, EditorValidator, IconStyle, IconSymbol, SeparatorSettings, Theme,
};
use rust_desktop_ui_core::{
    Axis, Border, Color, Edges, FrameStats, InputEvent, Key, LayoutKind, LayoutStyle, Length,
    Mutation, NodeProps, Paint, Point, PointerButton, Rect, RuntimeError, Scene, Size, TextAlign,
    TextRun, UiRuntime, UiTree, WidgetId,
};
use rust_desktop_ui_layout::TaffyLayout;
use rust_desktop_ui_text::{
    EditError, PreparedText, TextCaret, TextDocument, TextEngine, TextError, TextLimit, TextLimits,
};
use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
    fmt,
    sync::atomic::{AtomicU64, Ordering},
};

mod appearance;
mod dock_chrome;
pub(crate) use dock_chrome::DockPart;
mod pivot;
pub use pivot::{PivotAxis, PivotDrillEvent, PivotParts, PivotView};
mod spellcheck;
#[cfg(test)]
mod spellcheck_tests;
pub use spellcheck::{
    LexiconMetadata, LexiconProvider, SpellCompletion, SpellError, SpellIssue, SpellProvider,
    SpellRequest, SpellSettings,
};
mod chart;
mod rich_editor_adapter;
mod spatial;
pub use spatial::{SpatialCanvasChange, SpatialCanvasModel, SpatialChangeKind};
mod chart_family;
mod chart_family_geometry;
#[cfg(test)]
mod chart_family_tests;
mod chart_model;
pub use chart_family::{
    ChartFamily, ChartFlowLink, ChartFlowNode, ChartHierarchyNode, ChartSlice, HeatmapAxisItem,
    HeatmapCell, MAX_CHART_DEPTH, MAX_CHART_FLOW_LINKS, MAX_CHART_FLOW_NODES,
    MAX_CHART_HIERARCHY_NODES,
};
pub use chart_family_geometry::{ChartRegion, ChartRegionShape};
mod gauge;
pub use chart_model::{
    ChartAppend, ChartArea, ChartBar, ChartCandle, ChartCandleBucket, ChartCandleGlyph,
    ChartCandlePlot, ChartCandleSeries, ChartCandleStream, ChartDataSeries, ChartDensityCell,
    ChartError, ChartGeometry, ChartIndicatorColors, ChartIndicatorPanel, ChartIndicatorValues,
    ChartIndicators, ChartLine, ChartMark, ChartMarkerMode, ChartModel, ChartPanelDivider,
    ChartPanelLayout, ChartPoint, ChartPointKey, ChartRange, ChartScale, ChartSeries,
    ChartSettings, ChartStream, ChartView, MAX_CHART_COLUMNS, MAX_CHART_DENSITY_CELLS,
    MAX_CHART_POINTS, MAX_CHART_RUNS, MAX_CHART_SAMPLES, MAX_CHART_SERIES,
};
pub(crate) mod chart_paint;
#[cfg(test)]
mod chart_tests;
pub use chart::{
    ChartCursor, ChartCursorMode, ChartCursorSettings, ChartDisplayStatus, ChartSelectionChange,
};
mod gauge_model;
mod gauge_paint;
#[cfg(test)]
mod gauge_tests;
pub use gauge_model::{GaugeDisplayStatus, GaugeRange, GaugeSettings, GaugeTone, GaugeView};
mod barcode;
#[cfg(test)]
mod barcode_tests;
pub use barcode::{BarcodeDisplayStatus, BarcodeSettings};
mod image_editor;
mod query_builder;
pub use image_editor::{
    ImageEditorEvent, ImageEditorParts, ImageEditorSettings, ImageEditorValidator, ImageLoadToken,
    ImageViewport,
};
mod query_builder_model;
#[cfg(test)]
mod query_builder_tests;
pub use query_builder::QueryBuilderParts;
pub use query_builder_model::{
    QueryBuilderApplied, QueryBuilderMode, QueryBuilderSettings, QueryBuilderValidator,
    QueryBuilderValue,
};
mod loading;
#[cfg(test)]
mod notification_tests;
mod notifications;
mod notifications_model;
pub use loading::{LoadingOverlay, LoadingResult, LoadingStatus, LoadingToken};
pub use notifications::{NotificationCenter, NotificationParts};
pub use notifications_model::{
    MAX_NOTIFICATION_HISTORY, MAX_PENDING_NOTIFICATIONS, NotificationAction,
    NotificationCenterSettings, NotificationCloseReason, NotificationId, NotificationRecord,
    NotificationSeverity, NotificationSpec,
};

#[cfg(test)]
mod badge_tests;
mod badges;
pub use badges::{BadgeAnchor, BadgeClip, BadgeContent, BadgeSettings, BadgeSeverity, MAX_BADGES};
mod gallery;
mod gallery_model;
#[cfg(test)]
mod gallery_tests;
pub use gallery::{Gallery, GalleryPreviewChanged, GallerySelectionChanged};
pub use gallery_model::{
    GalleryGroup, GalleryItem, GalleryModel, GallerySettings, MAX_GALLERY_GROUPS, MAX_GALLERY_ITEMS,
};
mod tiles;
mod tiles_data;
mod tiles_model;
pub use tiles_data::{tile_items_from_value, tile_items_to_value};
mod tiles_layout;
#[cfg(test)]
mod tiles_tests;
pub use tiles::{TileCollection, TileEvent, TileEventKind, TileModelValidator, TileStats};
pub use tiles_model::{
    MAX_TILE_EXTENT, MAX_TILE_GROUPS, MAX_TILES, TileGroup, TileItem, TileModel, TileSettings,
    TileSize,
};
mod choices;
mod color_data;
mod color_edit;
mod color_model;
mod color_popup;
#[cfg(test)]
mod color_tests;
pub use color_data::{brush_from_value, brush_to_value, color_from_value, color_to_value};
pub use color_edit::{BrushChanged, BrushValidator, ColorEditor};
pub use color_model::{
    BrushValue, ColorEditorSettings, ColorReplacePolicy, GradientStop, GradientStopId,
    LinearGradient, PendingGradientStop, Srgba8,
};
pub use color_popup::ColorPopup;
mod data_form;
mod property_grid;
mod property_grid_model;
#[cfg(test)]
mod property_grid_tests;
pub use property_grid::{
    PropertyCellEditor, PropertyCellEditorFactory, PropertyCellEditors, PropertyGrid,
};
pub use property_grid_model::{
    PropertyChanged, PropertyCommit, PropertyDescriptor, PropertyGridSettings, PropertyPreview,
    PropertyValue,
};
mod navigation;
mod navigation_model;
#[cfg(test)]
mod navigation_tests;
pub use navigation::{NavigationCause, NavigationChanged, NavigationPane, NavigationValidator};
pub use navigation_model::{
    MAX_NAVIGATION_PAGES, MAX_NAVIGATION_SECTIONS, NavigationMode, NavigationModel, NavigationPage,
    NavigationSection, NavigationSettings, NavigationView,
};
mod font_picker;
mod font_picker_data;
pub use font_picker_data::{font_descriptor_from_value, font_descriptor_to_value};
#[cfg(test)]
mod font_picker_tests;
pub use font_picker::{
    FontChanged, FontDescriptor, FontFaceInfo, FontPicker, FontPickerSettings, FontResolution,
    FontSlant, FontValidator,
};
mod data_form_model;
#[cfg(test)]
mod data_form_tests;
mod grid;
pub use data_form::DataForm;
pub use data_form_model::{
    DataFormArrangement, DataFormCommit, DataFormEditorFactory, DataFormFactories, DataFormField,
    DataFormIssue, DataFormSettings,
};
mod tree;
mod tree_input;
mod tree_scroll;
#[cfg(test)]
mod tree_tests;
pub use tree::{TreeControlSettings, TreeSelectionChanged, TreeSourceHandle};
mod images;
mod text_display;
pub use text_display::{InlineSpan, TextDisplaySettings, TextTrimming, validate_text_inlines};
mod bars;
mod flyout;
mod rating;
#[cfg(test)]
mod rating_tests;
mod repeat;
mod sliders;
pub use rating::{RatingChanged, RatingPreview, RatingSettings, RatingValidator};
mod splitter;
pub use sliders::{RangeSliderSettings, SliderSettings, ThumbCrossing};
mod custom_measure;
mod editor_accessibility;
mod editor_async;
mod editor_navigation;
mod editor_text;
pub use editor_accessibility::EditorTextSnapshot;
mod password;
#[cfg(test)]
mod password_tests;
pub use password::{
    MAX_PASSWORD_BYTES, MAX_PASSWORD_GRAPHEMES, PasswordBoxSettings, PasswordEvent,
    PasswordEventKind, PasswordRef, PasswordValue,
};
mod breadcrumb;
mod step_progress;
mod wizard;
mod wizard_model;
#[cfg(test)]
mod wizard_tests;
pub use step_progress::StepProgress;
pub use wizard::{Wizard, WizardSettings};
pub use wizard_model::{
    MAX_WIZARD_STEPS, StepProgressItem, StepProgressValue, StepState, WizardCompletion,
    WizardDecision, WizardEvent, WizardEventKind, WizardIntent, WizardModel, WizardRequest,
    WizardResult, WizardStatus, WizardStep,
};
mod breadcrumb_data;
mod breadcrumb_model;
#[cfg(test)]
mod breadcrumb_tests;
mod list_item_templates;
mod list_items;
mod search;
pub use breadcrumb::{Breadcrumb, BreadcrumbValidator};
pub use breadcrumb_data::{breadcrumb_path_from_value, breadcrumb_path_to_value};
pub use breadcrumb_model::{
    BreadcrumbChild, BreadcrumbChildrenRequest, BreadcrumbCompletion, BreadcrumbEvent,
    BreadcrumbEventKind, BreadcrumbNavigationRequest, BreadcrumbNavigationTarget, BreadcrumbPath,
    BreadcrumbSegment, BreadcrumbSettings, BreadcrumbSourceVersion, BreadcrumbStatus,
    MAX_BREADCRUMB_CHILDREN, MAX_BREADCRUMB_SEGMENTS,
};
mod search_model;
#[cfg(test)]
mod search_tests;
pub use search::SearchBox;
pub use search_model::{
    MAX_SEARCH_QUERY_BYTES, MAX_SEARCH_RESULT_BYTES, SearchBoxSettings, SearchChoicePolicy,
    SearchCompletion, SearchEvent, SearchEventKind, SearchStatus, SearchSuggestion,
    SearchSuggestionRequest, SearchTarget,
};
#[cfg(test)]
mod list_items_tests;
mod list_virtualization;
pub use list_item_templates::{
    ListItemTemplate, ListItemTextSource, ListTemplateKind, ListTemplateNode,
};
pub use list_items::ListItemPresentation;
#[cfg(test)]
mod list_virtualization_tests;
mod masks;
pub use list_virtualization::{
    ListVirtualizationSettings, ListVirtualizationStats, MAX_LIST_EXTENT,
};
mod masks_model;
mod numeric;
mod numeric_model;
pub use masks_model::{
    MAX_MASK_PATTERN_BYTES, MAX_MASK_SLOTS, MAX_MASK_VALUE_BYTES, MaskClass, MaskParse,
    MaskPattern, MaskSegment, MaskSeparator, MaskSettings,
};
#[cfg(test)]
mod masks_tests;
pub use numeric_model::{
    CalculatorKey, DecimalValue, NumericCalculator, NumericEditSettings, NumericOperation,
    NumericRounding, calculate_decimal,
};
mod memo;
#[cfg(test)]
mod numeric_tests;
pub use bars::{
    BarItemSnapshot, BarManager, BarPlacement, BarSnapshot, BarSnapshotEntry, MenuBar, MenuBarItem,
    ToolBar, ToolBarItem, ToolBarItemKind,
};
pub use choices::{CheckPresentation, CheckState, RadioChoiceGroup};
pub use flyout::{Flyout, FlyoutPlacement};
pub use grid::{
    DataSourceHandle, GridBand, GridBandAddress, GridBandChange, GridBandItem, GridCellEditor,
    GridCellRange, GridCellTemplate, GridChoiceEditor, GridColumnArrangement, GridContextTarget,
    GridControlColumn, GridControlSettings, GridCustomSummary, GridDetailSettings, GridFormatKind,
    GridFormatRule, GridLookupRequest, GridOutput, GridPageBranches, GridPageView,
    GridPresentationSettings, GridPrintOptions, GridRecordEvent, GridRelation, GridRowDraft,
    GridRowIssue, GridRowKind, GridSummary, GridTextCellEditor, GridTransfer, GridUnboundColumn,
    GridViewMode,
};
pub use images::{ImageSettings, ImageStretch};
pub use memo::{MemoEdit, MemoEditSettings};
pub use repeat::RepeatButtonSettings;
pub use rust_desktop_ui_images::{
    ImageAsset, ImageCacheStats, ImageError, ImageFormat, ImageSource,
};
pub use splitter::{SplitContainer, SplitPane, SplitterSettings};
pub use tooltip::RichToolTip;
#[cfg(test)]
mod appearance_tests;
mod button_content;
mod button_presentation;
#[cfg(test)]
mod grid_tests;
#[cfg(test)]
mod group_tests;
mod groups;
mod progress;
mod status;
#[cfg(test)]
mod status_tests;
mod timing;
pub use status::{
    ProgressBarSettings, StatusBar, StatusBarItemSettings, StatusBarOptions, StatusItemWidth,
    StatusPlacement, WindowResizeDirection, ZoomControlSettings,
};
#[cfg(test)]
mod tabbed_group_tests;
mod tabbed_groups;
pub use groups::{
    ExpandDirection, Expander, ExpanderAnimation, GroupAppearance, GroupBox, GroupHeaderStyle,
    GroupSettings,
};
use tabbed_groups::Tabs;
pub use tabbed_groups::{GroupTab, TabbedGroup};
mod combo_selection;
#[cfg(test)]
mod editor_button_tests;
mod editor_buttons;
mod lookup;
#[cfg(test)]
mod lookup_tests;
#[cfg(test)]
mod pointer_cancel_tests;
mod popup;
mod scroll;
mod selection;
pub use combo_selection::{
    ComboSelectionPresentation, ComboSelectionSettings, MAX_COMBO_SELECTION,
};
pub use lookup::{LookupSearchComparison, LookupSearchMode, LookupSearchSettings};
#[cfg(test)]
mod combo_selection_tests;
#[cfg(test)]
mod selection_tests;
pub use scroll::{ScrollBarPlacement, ScrollBarVisibility, ScrollSettings};
mod date_time;
mod date_time_parser;
#[cfg(test)]
mod date_time_tests;
mod rich_presentation;
#[cfg(test)]
mod scene_layer_tests;
mod tooltip;
mod value_editors;
pub(crate) use date_time_parser::TemporalValueParser;
mod calendar;
mod calendar_model;
mod calendar_view;
mod date_time_popup;
pub use appearance::{SurfaceKind, TextStyle, TextTone};
pub use calendar_model::{CalendarSelection, CalendarSettings, CalendarView};
pub use calendar_view::{Calendar, CalendarValidator};
pub use date_time::*;
pub use editor_buttons::*;
pub use popup::{MAX_MENU_DEPTH, MAX_MENU_ITEMS, MenuEntry, SplitButton};
pub use selection::*;
pub use value_editors::*;

/// An opaque radio group allocated by one `Controls` instance. Group identities
/// are process-unique and cannot be used to add members in another instance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RadioGroupId(u64);

static NEXT_RADIO_GROUP: AtomicU64 = AtomicU64::new(1);

#[derive(Debug)]
pub enum ControlError {
    Runtime(RuntimeError),
    Text(String),
    Edit(EditError),
    Invalid(String),
}
impl fmt::Display for ControlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Runtime(e) => e.fmt(f),
            Self::Edit(e) => e.fmt(f),
            Self::Text(e) | Self::Invalid(e) => f.write_str(e),
        }
    }
}
impl std::error::Error for ControlError {}
impl From<RuntimeError> for ControlError {
    fn from(value: RuntimeError) -> Self {
        Self::Runtime(value)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Panel,
    Label,
    Button,
    ToggleButton,
    CheckBox,
    RadioButton,
    Image,
    Separator,
    TextBox,
    PasswordBox,
    ScrollView,
    TabList,
    Tab,
    Menu,
    MenuItem,
    Group,
    ListBox,
    ListItem,
    ComboBox,
    SpinButton,
    StatusBar,
    ProgressBar,
    Meter,
    Slider,
    Grid,
    Tree,
    ToolBar,
    MenuBar,
    Link,
    Switch,
    RangeSlider,
    Rating,
    Splitter,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SemanticAction {
    Focus,
    Activate,
    SetValue,
    Increment,
    Decrement,
    Toggle,
    Scroll,
    Expand,
    Collapse,
}
#[derive(Clone, Debug)]
pub struct SemanticNode {
    pub id: WidgetId,
    pub parent: Option<WidgetId>,
    pub role: Role,
    pub label: String,
    pub value: Option<String>,
    pub checked: Option<bool>,
    /// A nullable check value; independent of selected state and ordinary false.
    pub checked_mixed: bool,
    pub selected: bool,
    /// One-based logical position, independent of the materialized viewport.
    pub position_in_set: Option<usize>,
    pub set_size: Option<usize>,
    pub disabled: bool,
    pub read_only: bool,
    /// Last failed business validation of the draft; not an IME error.
    pub validation_error: Option<String>,
    pub focused: bool,
    pub bounds: Rect,
    pub actions: Vec<SemanticAction>,
    pub children: Vec<WidgetId>,
    pub has_popup: bool,
    pub expanded: Option<bool>,
    pub tooltip: Option<String>,
    /// Supplemental information, separate from the accessible name and value.
    pub description: Option<String>,
}

/// One draft string change (IME preedit excluded). Drain after input or updates.
/// Initial values, selection, IME preedit and rejected/no-op edits emit no event.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextChanged {
    pub id: WidgetId,
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct MenuItem {
    pub label: String,
    pub command: CommandId,
    /// Initial promotion to a toggle when the command has no checked value.
    /// After creation the registry determines the item's behavior and state.
    pub toggle: bool,
    pub enabled: bool,
}
impl MenuItem {
    pub fn new(label: impl Into<String>, command: impl Into<CommandId>) -> Self {
        Self {
            label: label.into(),
            command: command.into(),
            toggle: false,
            enabled: true,
        }
    }
    pub fn toggling(mut self) -> Self {
        self.toggle = true;
        self
    }
    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

#[derive(Clone, Debug)]
pub struct TabControl {
    pub container: WidgetId,
    pub tabs: Vec<WidgetId>,
    pub pages: Vec<WidgetId>,
}
#[derive(Clone, Copy, Debug)]
pub struct ScrollViewer {
    pub viewport: WidgetId,
    pub content: WidgetId,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClipboardRequest {
    Copy(String),
    CopyTable { text: String, html: String },
    Paste,
}

enum Kind {
    Panel,
    Label,
    Button,
    Toggle,
    CheckBox,
    Radio {
        group: RadioGroupId,
    },
    Icon {
        symbol: IconSymbol,
        style: IconStyle,
    },
    Separator {
        settings: SeparatorSettings,
        auto_width: bool,
        auto_height: bool,
    },
    TextBox(TextDocument),
    Password(Box<password::PasswordState>),
    Scroll {
        content: WidgetId,
        extent: Size,
        settings: ScrollSettings,
        placement: ScrollBarPlacement,
    },
    Tab {
        group: WidgetId,
        index: usize,
    },
    MenuItem,
}
impl Kind {
    fn button_style(&self) -> bool {
        matches!(
            self,
            Self::Button | Self::Toggle | Self::CheckBox | Self::Radio { .. }
        )
    }
    fn clickable(&self) -> bool {
        matches!(
            self,
            Self::Button
                | Self::Toggle
                | Self::CheckBox
                | Self::Radio { .. }
                | Self::Tab { .. }
                | Self::MenuItem
        )
    }
    fn role(&self) -> Role {
        match self {
            Self::Panel => Role::Panel,
            Self::Label => Role::Label,
            Self::Button => Role::Button,
            Self::Toggle => Role::ToggleButton,
            Self::CheckBox => Role::CheckBox,
            Self::Radio { .. } => Role::RadioButton,
            Self::Icon { .. } => Role::Image,
            Self::Separator { .. } => Role::Separator,
            Self::TextBox(_) => Role::TextBox,
            Self::Password(_) => Role::PasswordBox,
            Self::Scroll { .. } => Role::ScrollView,
            Self::Tab { .. } => Role::Tab,
            Self::MenuItem => Role::MenuItem,
        }
    }
}
use appearance::CellEditor;

struct Control {
    kind: Kind,
    label: String,
    command: Option<CommandId>,
    dropdown_command: Option<CommandId>,
    enabled: bool,
    checked: bool,
    role: Option<Role>,
    tooltip: Option<String>,
    automation_name: Option<String>,
    menu: Option<Vec<MenuEntry>>,
    dropdown_target: Option<WidgetId>,
    editor: EditorSettings,
    accepted_value: String,
    validation: EditorValidation,
    validator: Option<EditorValidator>,
    validation_error: Option<String>,
    edit_box_style: EditBoxStyle,
    button_style: ButtonStyle,
    button_icon: Option<ButtonIcon>,
    button_content_layout: ButtonContentLayout,
    button_chrome: ButtonChrome,
    inspector_part: Option<property_grid::InspectorPart>,
    cell_editor: Option<CellEditor>,
    navigation_part: Option<navigation::NavigationPart>,
    calendar_part: Option<calendar_view::CalendarPart>,
    key_tip: Option<String>,
    split_parts: Option<SplitButton>,
    split_owner: Option<WidgetId>,
    ribbon_surface: Option<f32>,
    ribbon_command: bool,
    window_title: Option<TextAlign>,
    dock_part: Option<DockPart>,
    ribbon_caption: bool,
    surface: Option<SurfaceKind>,
    popup_surface: bool,
    feedback: Option<appearance::FeedbackPart>,
    text_style: TextStyle,
    column_label: Option<selection::ColumnLabel>,
    text_auto_height: bool,
    label_inset: f32,
    explicit_button_style: bool,
    single_line: bool,
    text_scroll_x: f32,
    text_scroll: f32,
    caret_goal_x: Option<f32>,
    caret_reveal: bool,
    default_height: bool,
    transparent_panel: bool,
    caret: TextCaret,
}
impl Control {
    fn metadata_command(&self) -> Option<&CommandId> {
        self.dropdown_command.as_ref().or(self.command.as_ref())
    }
    fn display_label<'a>(&'a self, commands: &'a CommandRegistry) -> &'a str {
        self.dropdown_command
            .as_ref()
            .and_then(|command| commands.label(command))
            .unwrap_or(&self.label)
    }
    fn has_foreground_override(&self) -> bool {
        [
            self.button_style.normal,
            self.button_style.hovered,
            self.button_style.pressed,
            self.button_style.checked,
            self.button_style.disabled,
        ]
        .iter()
        .any(|appearance| appearance.foreground.is_some())
    }
    fn check_state(&self, commands: &CommandRegistry) -> Option<bool> {
        if let Some(command) = &self.command {
            commands.checked(command)
        } else if matches!(
            self.kind,
            Kind::Toggle | Kind::CheckBox | Kind::Radio { .. }
        ) {
            Some(self.checked)
        } else {
            None
        }
    }
}
/// Owns control state while exposing the independent retained runtime for composition.
/// For registered controls, enabled state belongs to `set_enabled` and the command
/// registry; runtime node properties are refreshed from those sources on update.
pub struct Controls {
    temporal_parsers: HashMap<WidgetId, TemporalValueParser>,
    caret_clock: Option<(WidgetId, std::time::Instant)>,
    text_displays: text_display::TextDisplays,
    sliders: sliders::Sliders,
    ratings: rating::Ratings,
    spellchecks: spellcheck::SpellState,
    gauges: HashMap<WidgetId, gauge::GaugeState>,
    charts: HashMap<WidgetId, chart::ChartState>,
    chart_press: Option<chart::ChartPress>,
    chart_hover: Option<(WidgetId, Point)>,
    spatial_canvases: HashMap<WidgetId, spatial::SpatialState>,
    spatial_press: Option<spatial::SpatialPress>,
    barcodes: HashMap<WidgetId, barcode::BarcodeState>,
    badges: HashMap<WidgetId, badges::BadgeState>,
    button_contents: button_content::ButtonContents,
    motion: timing::Motion,
    progress_animation: progress::ProgressAnimation,
    async_editors: editor_async::AsyncEditorStore,
    choices: choices::ChoiceControls,
    flyouts: flyout::FlyoutState,
    memos: memo::MemoState,
    numeric: numeric::NumericState,
    masks: masks::MasksState,
    list_virtual: list_virtualization::ListVirtualState,
    combos: combo_selection::ComboState,
    lookups: lookup::LookupState,
    list_items: list_items::ListItemsState,
    searches: search::SearchState,
    breadcrumbs: breadcrumb::BreadcrumbState,
    wizards: wizard::Wizards,
    step_progresses: step_progress::StepProgressState,
    navigations: navigation::Navigations,
    calendars: calendar_view::CalendarState,
    temporal_popups: date_time_popup::TemporalPopupState,
    bars: bars::BarsState,
    repeats: repeat::RepeatState,
    splitters: HashMap<WidgetId, splitter::SplitterState>,
    splitter_drag: Option<splitter::SplitterDrag>,
    images: images::ImageControls,
    grids: HashMap<WidgetId, grid::GridState>,
    trees: tree::Trees,
    font_pickers: font_picker::FontPickers,
    color_editors: color_edit::ColorEditors,
    galleries: gallery::Galleries,
    tiles: tiles::Tiles,
    notifications: notifications::Notifications,
    loadings: loading::Loadings,
    query_builders: query_builder::QueryBuilders,
    image_editors: image_editor::ImageEditors,
    data_sources: HashMap<String, DataSourceHandle>,
    data_wake: grid::DataWake,
    pub runtime: UiRuntime,
    layout: TaffyLayout,
    engine: TextEngine,
    root: WidgetId,
    overlay: WidgetId,
    theme: Theme,
    controls: HashMap<WidgetId, Control>,
    tabs: HashMap<WidgetId, Tabs>,
    radio_groups: HashSet<RadioGroupId>,
    commands: CommandRegistry,
    pressed: Option<WidgetId>,
    keyboard_pressed: bool,
    // Focus acquired by clicking a button stays real for keyboard and accessibility.
    pointer_focus: Option<WidgetId>,
    suppressed_key_text: Option<String>,
    selecting: Option<WidgetId>,
    popup: Option<popup::Popup>,
    ribbon_menu_icons: HashMap<WidgetId, HashMap<CommandId, IconSymbol>>,
    window_focused: bool,
    tooltip_state: tooltip::TooltipState,
    clipboard: Vec<ClipboardRequest>,
    activated: Vec<WidgetId>,
    text_changes: Vec<TextChanged>,
    password_events: Vec<PasswordEvent>,
    edit_events: Vec<EditEvent>,
    observed_editor_focus: Option<WidgetId>,
    viewport: Size,
    scene: Scene,
    base_scene: Scene,
    overlay_scene: Scene,
    text_layouts: HashMap<WidgetId, PreparedText>,
    scene_dirty: bool,
    total: FrameStats,
    caret_visible: bool,
    custom_scenes: HashMap<WidgetId, Scene>,
    rich: selection::RichControls,
    scroll_drag: Option<scroll::ScrollDrag>,
    scroll_pointer: Option<Point>,
    inspector_hover: Option<WidgetId>,
    scroll_tracks: Vec<Rect>,
    editor_scroll_drag: Option<editor_navigation::EditorScrollDrag>,
    groups: HashMap<WidgetId, groups::GroupState>,
    status: status::StatusControls,
}

impl Controls {
    pub fn new(theme: Theme) -> Result<Self, ControlError> {
        let mut tree = UiTree::new();
        let overlay = tree.root();
        tree.set_style(
            overlay,
            LayoutStyle {
                kind: LayoutKind::Overlay,
                ..Default::default()
            },
        )
        .map_err(RuntimeError::from)?;
        let mut runtime = UiRuntime::new(tree);
        let root = runtime.insert(
            overlay,
            NodeProps {
                style: LayoutStyle {
                    kind: LayoutKind::Flex(Axis::Vertical),
                    // The overlay's auto-width child can grow to its unwrapped
                    // content width. Constrain the host before measuring wrap rows.
                    width: Length::Percent(1.0),
                    padding: Edges::all(8.0),
                    gap: 8.0,
                    ..Default::default()
                },
                paint: Paint {
                    background: Some(theme.tokens().canvas),
                    ..Default::default()
                },
                clip: true,
                ..Default::default()
            },
        )?;
        Ok(Self {
            temporal_parsers: HashMap::new(),
            choices: Default::default(),
            async_editors: Default::default(),
            motion: Default::default(),
            progress_animation: Default::default(),
            button_contents: Default::default(),
            sliders: Default::default(),
            ratings: Default::default(),
            spellchecks: Default::default(),
            gauges: Default::default(),
            charts: Default::default(),
            chart_press: None,
            chart_hover: None,
            spatial_canvases: Default::default(),
            spatial_press: None,
            barcodes: Default::default(),
            badges: HashMap::new(),
            text_displays: Default::default(),
            caret_clock: None,
            flyouts: Default::default(),
            memos: Default::default(),
            numeric: Default::default(),
            masks: Default::default(),
            list_virtual: Default::default(),
            combos: Default::default(),
            lookups: Default::default(),
            list_items: Default::default(),
            searches: Default::default(),
            breadcrumbs: Default::default(),
            wizards: Default::default(),
            step_progresses: Default::default(),
            navigations: Default::default(),
            calendars: Default::default(),
            temporal_popups: Default::default(),
            bars: Default::default(),
            repeats: Default::default(),
            splitters: HashMap::new(),
            splitter_drag: None,
            images: Default::default(),
            grids: HashMap::new(),
            trees: tree::Trees::default(),
            font_pickers: font_picker::FontPickers::default(),
            color_editors: color_edit::ColorEditors::default(),
            galleries: gallery::Galleries::default(),
            tiles: tiles::Tiles::default(),
            notifications: notifications::Notifications::default(),
            loadings: loading::Loadings::default(),
            query_builders: query_builder::QueryBuilders::default(),
            image_editors: Default::default(),
            data_sources: HashMap::new(),
            data_wake: grid::DataWake::default(),
            runtime,
            layout: TaffyLayout::new(),
            engine: TextEngine::new(),
            root,
            overlay,
            theme,
            controls: HashMap::new(),
            tabs: HashMap::new(),
            radio_groups: HashSet::new(),
            commands: CommandRegistry::default(),
            pressed: None,
            keyboard_pressed: false,
            pointer_focus: None,
            suppressed_key_text: None,
            selecting: None,
            popup: None,
            ribbon_menu_icons: HashMap::new(),
            window_focused: true,
            tooltip_state: Default::default(),
            clipboard: Vec::new(),
            activated: Vec::new(),
            text_changes: Vec::new(),
            password_events: Vec::new(),
            edit_events: Vec::new(),
            observed_editor_focus: None,
            viewport: Size::ZERO,
            scene: Scene::default(),
            base_scene: Scene::default(),
            overlay_scene: Scene::default(),
            text_layouts: HashMap::new(),
            scene_dirty: true,
            total: FrameStats::default(),
            caret_visible: true,
            custom_scenes: HashMap::new(),
            rich: Default::default(),
            scroll_drag: None,
            scroll_pointer: None,
            inspector_hover: None,
            scroll_tracks: Vec::new(),
            editor_scroll_drag: None,
            groups: HashMap::new(),
            status: Default::default(),
        })
    }
    pub fn root(&self) -> WidgetId {
        self.root
    }
    pub fn theme(&self) -> Theme {
        self.theme
    }
    pub fn commands(&self) -> &CommandRegistry {
        &self.commands
    }
    pub fn commands_mut(&mut self) -> &mut CommandRegistry {
        self.scene_dirty = true;
        &mut self.commands
    }
    /// Schedule a host update when a background command finishes. The callback
    /// can run off the UI thread; completion itself is delivered by `update`.
    pub fn set_command_waker(&mut self, wake: Option<std::sync::Arc<dyn Fn() + Send + Sync>>) {
        self.commands.set_waker(wake);
    }
    /// Consume command notifications without invalidating otherwise idle paint.
    pub fn drain_command_invocations(&mut self) -> Vec<crate::CommandInvocation> {
        self.commands.drain_invocations()
    }
    /// Command attached to a live placement, independent of its current enabled
    /// or checked state. Unbound controls and removed IDs return `None`.
    pub fn command_id(&self, id: WidgetId) -> Option<&CommandId> {
        self.runtime.tree().node(id)?;
        self.controls.get(&id)?.metadata_command()
    }
    pub fn scene(&self) -> &Scene {
        &self.scene
    }
    /// Ordinary controls and their custom paint, excluding transient menus,
    /// KeyTips and ToolTips. A compositor can insert other retained content
    /// between this layer and [`Self::overlay_scene`].
    pub fn base_scene(&self) -> &Scene {
        &self.base_scene
    }
    /// Popup subtrees, KeyTips and ToolTips in painter order. Render this after
    /// inserted content so visible overlays agree with popup input ownership.
    /// [`Self::scene`] remains the complete base-plus-overlay scene.
    pub fn overlay_scene(&self) -> &Scene {
        &self.overlay_scene
    }
    /// Custom paint in global logical coordinates, inserted at this node's z-order.
    /// Commands are additionally intersected with this node's ancestor clip.
    pub fn set_custom_scene(&mut self, id: WidgetId, scene: Scene) -> Result<(), ControlError> {
        if self.runtime.tree().node(id).is_none() {
            return Err(ControlError::Invalid("Unknown custom paint node".into()));
        }
        if self.custom_scenes.get(&id) != Some(&scene) {
            self.custom_scenes.insert(id, scene);
            self.scene_dirty = true;
        }
        Ok(())
    }
    pub(crate) fn set_overlay_surface(&mut self, id: WidgetId) -> Result<(), ControlError> {
        let control = self
            .controls
            .get_mut(&id)
            .ok_or_else(|| ControlError::Invalid("Unknown overlay surface".into()))?;
        control.popup_surface = true;
        self.scene_dirty = true;
        Ok(())
    }
    pub fn stats(&self) -> FrameStats {
        self.total
    }
    /// Called by an optional host timer; there is no timer work without an editable focus.
    pub fn blink_caret(&mut self) -> bool {
        if self
            .runtime
            .focused()
            .is_none_or(|id| self.document(id).is_none() && !self.is_password_box(id))
        {
            return false;
        }
        self.caret_visible = !self.caret_visible;
        self.scene_dirty = true;
        true
    }
    pub fn needs_update(&self) -> bool {
        self.scene_dirty || self.runtime.needs_update()
    }
    pub fn drain_activated(&mut self) -> Vec<WidgetId> {
        std::mem::take(&mut self.activated)
    }
    pub fn drain_clipboard_requests(&mut self) -> Vec<ClipboardRequest> {
        std::mem::take(&mut self.clipboard)
    }
    pub fn drain_text_changes(&mut self) -> Vec<TextChanged> {
        std::mem::take(&mut self.text_changes)
    }
    fn record_text_change(&mut self, id: WidgetId, before: &str) {
        if let Some(document) = self.document(id)
            && document.text() != before
        {
            self.text_changes.push(TextChanged {
                id,
                text: document.text().to_owned(),
            });
            let control = self.controls.get_mut(&id).unwrap();
            control.validation_error = None;
            control.caret_goal_x = None;
            control.caret_reveal = true;
            self.invalidate_async_editor(id);
            self.invalidate_wizard_editor(id);
            self.invalidate_spellcheck(id);
        }
        self.refresh_color_source_status();
    }
    /// Business editing events, independent of the draft's `TextChanged` queue.
    pub fn drain_edit_events(&mut self) -> Vec<EditEvent> {
        std::mem::take(&mut self.edit_events)
            .into_iter()
            .filter(|event| {
                let id = match event {
                    EditEvent::Committed { id, .. }
                    | EditEvent::Canceled { id }
                    | EditEvent::ValidationFailed { id, .. } => *id,
                };
                self.runtime.tree().node(id).is_some()
            })
            .collect()
    }
    /// Initial or most recently accepted string, excluding the current draft.
    pub fn accepted_value(&self, id: WidgetId) -> Option<&str> {
        self.editor_control(id)
            .ok()
            .map(|c| c.accepted_value.as_str())
    }
    /// Whether the draft differs from its accepted baseline. IME is separate.
    pub fn is_edit_dirty(&self, id: WidgetId) -> Option<bool> {
        Some(self.document(id)?.text() != self.accepted_value(id)?)
    }
    pub fn validation_error(&self, id: WidgetId) -> Option<&str> {
        self.editor_control(id).ok()?.validation_error.as_deref()
    }
    pub fn editor_validation(&self, id: WidgetId) -> Option<&EditorValidation> {
        self.editor_control(id).ok().map(|c| &c.validation)
    }
    fn editor_control(&self, id: WidgetId) -> Result<&Control, ControlError> {
        self.controls
            .get(&id)
            .filter(|c| {
                self.runtime.tree().node(id).is_some() && matches!(c.kind, Kind::TextBox(_))
            })
            .ok_or_else(|| ControlError::Invalid("Control is not a TextBox".into()))
    }
    /// Install built-in validation without validating or changing the baseline.
    /// Rules run on a confirmation attempt, not on every keystroke.
    pub fn set_editor_validation(
        &mut self,
        id: WidgetId,
        validation: EditorValidation,
    ) -> Result<(), ControlError> {
        self.editor_control(id)?;
        validation.validate()?;
        if self.controls[&id].validation != validation {
            self.invalidate_async_editor(id);
        }
        let control = self.controls.get_mut(&id).unwrap();
        if control.validation != validation {
            control.validation = validation;
            control.validation_error = None;
            self.scene_dirty = true;
        }
        Ok(())
    }
    /// Install synchronous application validation after the built-in rules.
    /// Replacing it clears the previous diagnostic, without accepting the draft.
    pub fn set_editor_validator(
        &mut self,
        id: WidgetId,
        validator: Option<EditorValidator>,
    ) -> Result<(), ControlError> {
        self.editor_control(id)?;
        self.invalidate_async_editor(id);
        let control = self.controls.get_mut(&id).unwrap();
        control.validator = validator;
        control.validation_error = None;
        self.scene_dirty = true;
        Ok(())
    }
    fn validate_editor_value(&self, id: WidgetId, value: &str) -> Result<(), String> {
        self.validate_mask_value(id, value)?;
        self.validate_rich_value(id, value)?;
        let control = &self.controls[&id];
        control.validation.check(value)?;
        if let Some(validator) = &control.validator {
            validator.check(value)?;
        }
        Ok(())
    }
    /// Validate and accept the draft. Invalid input is an ordinary outcome,
    /// preserving the document, selection, history and accepted value.
    /// Application calls are permitted for read-only/disabled editors; user
    /// keyboard and focus routes are gated by editability.
    pub fn commit_edit(&mut self, id: WidgetId) -> Result<CommitOutcome, ControlError> {
        if let Some(owner) = self.color_inline_owner(id) {
            return self.commit_color_inline(owner);
        }
        if let Some(grid) = self.grid_owner_of_editor(id) {
            return self.commit_grid_editor(grid);
        }
        self.editor_control(id)?;
        let document = self.document(id).unwrap();
        if document.composition().is_some() {
            return Ok(CommitOutcome::CompositionActive);
        }
        let value = document.text().to_owned();
        if let Err(message) = self.validate_editor_value(id, &value) {
            self.controls.get_mut(&id).unwrap().validation_error = Some(message.clone());
            self.edit_events.push(EditEvent::ValidationFailed {
                id,
                message: message.clone(),
            });
            self.scene_dirty = true;
            return Ok(CommitOutcome::Invalid(message));
        }
        if let Some(outcome) = self.begin_async_editor_commit(id, &value)? {
            return Ok(outcome);
        }
        let control = self.controls.get_mut(&id).unwrap();
        if control.validation_error.take().is_some() {
            self.scene_dirty = true;
        }
        if control.accepted_value == value {
            return Ok(CommitOutcome::Unchanged);
        }
        control.accepted_value.clone_from(&value);
        self.edit_events.push(EditEvent::Committed { id, value });
        self.rich_value_committed(id)?;
        Ok(CommitOutcome::Committed)
    }
    /// Restore the baseline without validating it. Cancelling clears the whole
    /// undo/redo history, preventing Undo from resurrecting a discarded draft.
    /// The caret moves to the end. This is also an application-owned operation.
    pub fn cancel_edit(&mut self, id: WidgetId) -> Result<bool, ControlError> {
        self.editor_control(id)?;
        self.invalidate_async_editor(id);
        let control = self.controls.get_mut(&id).unwrap();
        let Kind::TextBox(document) = &mut control.kind else {
            unreachable!()
        };
        if document.text() == control.accepted_value
            && document.composition().is_none()
            && !document.can_undo()
            && !document.can_redo()
            && control.validation_error.is_none()
        {
            return Ok(false);
        }
        let before = document.text().to_owned();
        *document = TextDocument::new(control.accepted_value.clone());
        control.caret = TextCaret {
            index: document.selection().focus,
            ..Default::default()
        };
        control.validation_error = None;
        self.caret_visible = true;
        self.scene_dirty = true;
        self.record_text_change(id, &before);
        self.edit_events.push(EditEvent::Canceled { id });
        Ok(true)
    }
    /// Atomically load and accept an application value after normalization,
    /// input limits and business validation. Invalid leaves every state and
    /// event queue unchanged. Success clears composition and undo/redo history.
    pub fn set_editor_value(
        &mut self,
        id: WidgetId,
        text: &str,
    ) -> Result<CommitOutcome, ControlError> {
        if let Some(owner) = self.color_inline_owner(id) {
            return self.set_color_inline_application(owner, text);
        }
        let control = self.editor_control(id)?;
        let value = normalize_editor_text(text, control.single_line).map_err(edit_error)?;
        editor_limits(control.editor.max_length)
            .validate(&value)
            .map_err(edit_error)?;
        self.preflight_editor_text(id, &value)?;
        if let Err(message) = self.validate_editor_value(id, &value) {
            return Ok(CommitOutcome::Invalid(message));
        }
        let value = value.into_owned();
        self.invalidate_async_editor(id);
        let before = self.document(id).unwrap().text().to_owned();
        let control = self.controls.get_mut(&id).unwrap();
        let changed = control.accepted_value != value;
        control.kind = Kind::TextBox(TextDocument::new(value.clone()));
        control.caret = TextCaret {
            index: value.len(),
            ..Default::default()
        };
        control.accepted_value.clone_from(&value);
        control.validation_error = None;
        self.caret_visible = true;
        self.scene_dirty = true;
        self.record_text_change(id, &before);
        if changed {
            self.edit_events.push(EditEvent::Committed { id, value });
            self.rich_value_committed(id)?;
            Ok(CommitOutcome::Committed)
        } else {
            Ok(CommitOutcome::Unchanged)
        }
    }
    pub fn document(&self, id: WidgetId) -> Option<&TextDocument> {
        match &self.controls.get(&id)?.kind {
            Kind::TextBox(document) => Some(document),
            _ => None,
        }
    }
    /// Current selection for a local toggle/radio or a command-backed placement.
    /// A bound command's `None` is authoritative; removed IDs return `None`.
    pub fn checked(&self, id: WidgetId) -> Option<bool> {
        self.controls
            .get(&id)
            .filter(|_| self.runtime.tree().node(id).is_some())
            .and_then(|control| control.check_state(&self.commands))
    }
    pub fn set_checked(&mut self, id: WidgetId, checked: bool) -> Result<(), ControlError> {
        if self.runtime.tree().node(id).is_none() || !self.controls.contains_key(&id) {
            return Err(ControlError::Invalid("Unknown control".into()));
        }
        if let Some(group) = self.radio_group_of(id) {
            for (&peer, control) in &mut self.controls {
                if self.runtime.tree().node(peer).is_some()
                    && matches!(control.kind, Kind::Radio { group: candidate } if candidate == group)
                    && (checked || peer == id)
                {
                    let value = checked && peer == id;
                    if control.checked != value {
                        control.checked = value;
                        self.scene_dirty = true;
                    }
                }
            }
            return self.refresh_radio_tab_stops();
        }
        self.set_choice_bool(id, checked);
        let control = self
            .controls
            .get_mut(&id)
            .ok_or_else(|| ControlError::Invalid("Unknown control".into()))?;
        control.checked = checked;
        if let Some(command) = &control.command {
            self.commands.set_checked(command, Some(checked));
        }
        self.scene_dirty = true;
        Ok(())
    }
    pub fn set_enabled(&mut self, id: WidgetId, enabled: bool) -> Result<(), ControlError> {
        self.controls
            .get_mut(&id)
            .ok_or_else(|| ControlError::Invalid("Unknown control".into()))?
            .enabled = enabled;
        self.scene_dirty = true;
        self.refresh_paints()?;
        self.synchronize_editor_focus()?;
        self.cancel_inactive_preedit();
        self.sync_spellchecks();
        self.sync_zoom_gesture()?;
        self.sync_popup_availability()?;
        self.tooltip_sync();
        Ok(())
    }
    /// Apply behavior and presentation text as one validated update. Rejection
    /// preserves all settings, committed text, composition, selection and history.
    pub fn set_editor_settings(
        &mut self,
        id: WidgetId,
        settings: EditorSettings,
    ) -> Result<(), ControlError> {
        self.preflight_search_settings(id, &settings)?;
        self.preflight_editor_text(id, &settings.placeholder)?;
        let Some(Control {
            kind: Kind::TextBox(document),
            editor,
            accepted_value,
            ..
        }) = self.controls.get_mut(&id)
        else {
            return Err(ControlError::Invalid("Control is not a TextBox".into()));
        };
        editor_limits(settings.max_length)
            .validate(document.text())
            .map_err(edit_error)?;
        editor_limits(settings.max_length)
            .validate(accepted_value)
            .map_err(edit_error)?;
        TextLimits::default()
            .validate(&settings.placeholder)
            .map_err(edit_error)?;
        if *editor == settings {
            return Ok(());
        }
        if settings.is_read_only {
            document.cancel_preedit();
        }
        *editor = settings;
        self.invalidate_async_editor(id);
        self.scene_dirty = true;
        self.sync_spellchecks();
        self.refresh_paints()
    }
    pub fn editor_settings(&self, id: WidgetId) -> Option<&EditorSettings> {
        self.controls
            .get(&id)
            .filter(|c| matches!(c.kind, Kind::TextBox(_)))
            .map(|c| &c.editor)
    }
    /// Theme-relative appearance overrides. Default resets every override.
    /// Invalid metrics or colors are rejected without changing the current style.
    pub fn set_edit_box_style(
        &mut self,
        id: WidgetId,
        style: EditBoxStyle,
    ) -> Result<(), ControlError> {
        style.validate()?;
        let control = self.editor_control(id)?;
        let draft = self.document(id).unwrap().display_text();
        let accepted = control.accepted_value.clone();
        let placeholder = control.editor.placeholder.clone();
        for text in [&draft, &accepted, &placeholder] {
            self.preflight_editor_style_text(id, text, style)?;
        }
        let control = self
            .controls
            .get_mut(&id)
            .filter(|c| matches!(c.kind, Kind::TextBox(_)))
            .ok_or_else(|| ControlError::Invalid("Control is not a TextBox".into()))?;
        style.validate()?;
        if control.edit_box_style != style {
            control.edit_box_style = style;
            self.scene_dirty = true;
        }
        Ok(())
    }
    pub fn edit_box_style(&self, id: WidgetId) -> Option<&EditBoxStyle> {
        self.controls
            .get(&id)
            .filter(|c| matches!(c.kind, Kind::TextBox(_)))
            .map(|c| &c.edit_box_style)
    }
    /// Set shared Button/ToggleButton/CheckBox/RadioButton appearance atomically. Explicit
    /// styling enables the shared renderer even with a legacy theme.
    pub fn set_button_style(
        &mut self,
        id: WidgetId,
        style: ButtonStyle,
    ) -> Result<(), ControlError> {
        if self.button_style(id).is_none() {
            return Err(ControlError::Invalid(
                "Control is not a Button, ToggleButton, CheckBox or RadioButton".into(),
            ));
        }
        style.validate()?;
        let control = self.controls.get_mut(&id).unwrap();
        if control.button_style != style || !control.explicit_button_style {
            control.button_style = style;
            control.explicit_button_style = true;
            self.scene_dirty = true;
        }
        Ok(())
    }
    pub fn button_style(&self, id: WidgetId) -> Option<&ButtonStyle> {
        self.controls
            .get(&id)
            .filter(|control| control.kind.button_style() && self.runtime.tree().node(id).is_some())
            .map(|control| &control.button_style)
    }
    /// Current command and inherited enabled state, independent of the last frame.
    pub fn button_visual_state(&self, id: WidgetId) -> Option<ButtonVisualState> {
        self.button_style(id)?;
        let hovered = self.runtime.hovered() == Some(id);
        let focused = self.runtime.focused() == Some(id);
        Some(
            ButtonVisualState {
                enabled: self.is_enabled(id),
                hovered,
                pressed: self.pressed == Some(id)
                    && if self.keyboard_pressed {
                        focused
                    } else {
                        hovered
                    },
                focused,
                checked: self.checked(id).unwrap_or_else(|| {
                    let control = &self.controls[&id];
                    matches!(control.role, Some(Role::Tab | Role::ListItem)) && control.checked
                }),
            }
            .normalized(),
        )
    }
    fn button_paint_state(&self, id: WidgetId) -> Option<ButtonVisualState> {
        let mut state = self.button_visual_state(id)?;
        if self.pointer_focus == Some(id) && self.theme.uses_fluent_shades() {
            state.focused = false;
        }
        Some(state)
    }
    /// Resolves effective ancestor state as well as the editor's local input policy.
    pub fn edit_box_visual_state(&self, id: WidgetId) -> Option<EditBoxVisualState> {
        let settings = self.editor_settings(id)?;
        Some(EditBoxVisualState::from_flags(
            self.is_enabled(id),
            settings.is_read_only,
            self.runtime.focused() == Some(id),
            self.runtime.hovered() == Some(id),
        ))
    }
    /// Prevent user changes while retaining focus, selection, navigation and copy.
    /// Application `set_text` is still allowed and obeys the editor's limits.
    pub fn set_read_only(&mut self, id: WidgetId, read_only: bool) -> Result<(), ControlError> {
        let mut settings = self
            .editor_settings(id)
            .cloned()
            .ok_or_else(|| ControlError::Invalid("Control is not a TextBox".into()))?;
        settings.is_read_only = read_only;
        self.set_editor_settings(id, settings)
    }
    pub fn is_read_only(&self, id: WidgetId) -> Option<bool> {
        self.editor_settings(id).map(|s| s.is_read_only)
    }
    /// Whether this editor can currently accept user text (including ancestor state).
    pub fn is_text_editable(&self, id: WidgetId) -> bool {
        self.is_read_only(id) == Some(false) && self.is_enabled(id)
    }
    /// Maximum extended graphemes in committed text; `None` removes that limit.
    /// `Some(0)` allows only empty text. The independent one-MiB byte cap remains.
    /// A limit below the current length is rejected without truncating text/history.
    pub fn set_max_length(
        &mut self,
        id: WidgetId,
        maximum: Option<usize>,
    ) -> Result<(), ControlError> {
        let mut settings = self
            .editor_settings(id)
            .cloned()
            .ok_or_else(|| ControlError::Invalid("Control is not a TextBox".into()))?;
        settings.max_length = maximum;
        self.set_editor_settings(id, settings)
    }
    /// Outer `None` means the ID is not a text editor; inner `None` means no grapheme limit.
    pub fn max_length(&self, id: WidgetId) -> Option<Option<usize>> {
        self.editor_settings(id).map(|s| s.max_length)
    }
    pub fn set_label(
        &mut self,
        id: WidgetId,
        label: impl Into<String>,
    ) -> Result<(), ControlError> {
        let label = label.into();
        TextLimits::default().validate(&label).map_err(edit_error)?;
        if self.group_owner(id).is_some() {
            return self.set_group_header(id, label);
        }
        if self
            .controls
            .get(&id)
            .is_some_and(|control| control.label != label)
        {
            self.clear_text_inlines(id);
        }
        self.controls
            .get_mut(&id)
            .ok_or_else(|| ControlError::Invalid("Unknown control".into()))?
            .label = label;
        self.scene_dirty = true;
        Ok(())
    }
    pub fn set_role(&mut self, id: WidgetId, role: Role) {
        if let Some(control) = self.controls.get_mut(&id) {
            control.role = Some(role);
        }
    }
    /// Override the accessible name without changing the visible caption.
    pub fn set_automation_name(
        &mut self,
        id: WidgetId,
        text: impl Into<String>,
    ) -> Result<(), ControlError> {
        let text = text.into();
        TextLimits::default().validate(&text).map_err(edit_error)?;
        if self.runtime.tree().node(id).is_none() {
            return Err(ControlError::Invalid("Unknown control".into()));
        }
        self.controls
            .get_mut(&id)
            .ok_or_else(|| ControlError::Invalid("Unknown control".into()))?
            .automation_name = Some(text);
        self.scene_dirty = true;
        Ok(())
    }
    /// Placeholder is presentation only; it never changes the document or its accessible name.
    pub fn set_placeholder(
        &mut self,
        id: WidgetId,
        text: impl Into<String>,
    ) -> Result<(), ControlError> {
        let mut settings = self
            .editor_settings(id)
            .cloned()
            .ok_or_else(|| ControlError::Invalid("Control is not a TextBox".into()))?;
        settings.placeholder = text.into();
        self.set_editor_settings(id, settings)
    }
    pub fn set_theme(&mut self, theme: Theme) -> Result<(), ControlError> {
        self.prune_removed_controls()?;
        if self.theme == theme {
            return Ok(());
        }
        let density_changed = self.theme.form_metrics() != theme.form_metrics();
        let lists = self.prepare_list_density(theme)?;
        let previous_height = Length::Px(self.theme.tokens().control_height);
        let height = theme.tokens().control_height;
        let ids: Vec<_> = self
            .controls
            .iter()
            .filter(|(_, c)| c.default_height)
            .map(|(&id, _)| id)
            .collect();
        let mut explicit_heights = Vec::new();
        let mut mutations = Vec::new();
        if density_changed {
            self.group_density_changes(theme, &mut mutations);
        }
        for id in ids {
            if let Some(node) = self.runtime.tree().node(id) {
                // A runtime SetStyle can turn an initially automatic height
                // into an explicit application value. Relinquish ownership.
                if node.props.style.height != previous_height {
                    explicit_heights.push(id);
                    continue;
                }
                let mut style = node.props.style.clone();
                style.height = Length::Px(height);
                mutations.push(Mutation::SetStyle { node: id, style });
            }
        }
        mutations.push(Mutation::SetPaint {
            node: self.root,
            paint: Paint {
                background: Some(theme.tokens().canvas),
                ..Default::default()
            },
        });
        self.runtime.apply_batch(&mutations)?;
        for id in explicit_heights {
            if let Some(control) = self.controls.get_mut(&id) {
                control.default_height = false;
            }
        }
        self.theme = theme;
        if density_changed {
            for id in &self.rich.automatic_button_widths {
                if let Some(settings) = self.rich.button_settings.get_mut(id) {
                    settings.width = theme.form_metrics().editor_button;
                }
            }
            self.resize_combo_popup()?;
        }
        self.apply_list_density(lists)?;
        self.motion.reset();
        self.scene_dirty = true;
        self.refresh_paints()
    }
    fn add(
        &mut self,
        parent: WidgetId,
        kind: Kind,
        label: String,
        command: Option<CommandId>,
        mut style: LayoutStyle,
    ) -> Result<WidgetId, ControlError> {
        let interactive = kind.clickable() || matches!(kind, Kind::TextBox(_) | Kind::Password(_));
        let default_height = style.height == Length::Auto
            && !matches!(
                kind,
                Kind::Panel | Kind::Scroll { .. } | Kind::Icon { .. } | Kind::Separator { .. }
            );
        if default_height {
            style.height = Length::Px(self.theme.tokens().control_height);
            style.flex_shrink = 0.0;
        }
        let id = self.runtime.insert(
            parent,
            NodeProps {
                style,
                focusable: interactive,
                hit_test: !matches!(
                    kind,
                    Kind::Label | Kind::Icon { .. } | Kind::Separator { .. }
                ),
                clip: matches!(kind, Kind::Panel | Kind::TextBox(_) | Kind::Password(_)),
                ..Default::default()
            },
        )?;
        let accepted_value = match &kind {
            Kind::TextBox(document) => document.text().to_owned(),
            _ => String::new(),
        };
        self.controls.insert(
            id,
            Control {
                kind,
                label,
                command,
                dropdown_command: None,
                enabled: true,
                checked: false,
                role: None,
                tooltip: None,
                automation_name: None,
                menu: None,
                dropdown_target: None,
                editor: EditorSettings::default(),
                accepted_value,
                validation: EditorValidation::default(),
                validator: None,
                validation_error: None,
                edit_box_style: EditBoxStyle::default(),
                button_style: ButtonStyle::default(),
                button_icon: None,
                button_content_layout: ButtonContentLayout::default(),
                button_chrome: ButtonChrome::default(),
                inspector_part: None,
                cell_editor: None,
                navigation_part: None,
                calendar_part: None,
                key_tip: None,
                split_parts: None,
                split_owner: None,
                ribbon_surface: None,
                ribbon_command: false,
                window_title: None,
                dock_part: None,
                ribbon_caption: false,
                surface: None,
                popup_surface: false,
                feedback: None,
                text_style: TextStyle::default(),
                column_label: None,
                text_auto_height: false,
                label_inset: 8.0,
                explicit_button_style: false,
                single_line: false,
                text_scroll_x: 0.0,
                text_scroll: 0.0,
                caret_goal_x: None,
                caret_reveal: true,
                default_height,
                transparent_panel: false,
                caret: TextCaret::default(),
            },
        );
        self.scene_dirty = true;
        self.refresh_paints()?;
        Ok(id)
    }
    pub fn panel(
        &mut self,
        parent: WidgetId,
        style: LayoutStyle,
    ) -> Result<WidgetId, ControlError> {
        let style = if style.kind == LayoutKind::Leaf {
            LayoutStyle {
                kind: LayoutKind::Stack(Axis::Vertical),
                ..style
            }
        } else {
            style
        };
        self.add(parent, Kind::Panel, String::new(), None, style)
    }
    /// Creates a layout container with clipping and semantics but no background.
    /// Transparency is preserved across theme and enabled-state changes.
    pub fn transparent_panel(
        &mut self,
        parent: WidgetId,
        style: LayoutStyle,
    ) -> Result<WidgetId, ControlError> {
        let id = self.panel(parent, style)?;
        self.controls
            .get_mut(&id)
            .expect("new panel")
            .transparent_panel = true;
        self.refresh_paints()?;
        Ok(id)
    }
    pub fn label(
        &mut self,
        parent: WidgetId,
        label: impl Into<String>,
        style: LayoutStyle,
    ) -> Result<WidgetId, ControlError> {
        self.add(parent, Kind::Label, label.into(), None, style)
    }
    /// A noninteractive symbol. Auto dimensions default to 16 logical pixels;
    /// explicit rectangles center a uniformly scaled icon. Its label is empty
    /// until set by the application for meaningful standalone content.
    pub fn icon(
        &mut self,
        parent: WidgetId,
        symbol: IconSymbol,
        mut layout: LayoutStyle,
    ) -> Result<WidgetId, ControlError> {
        if layout.width == Length::Auto {
            layout.width = Length::Px(16.0);
        }
        if layout.height == Length::Auto {
            layout.height = Length::Px(16.0);
        }
        self.add(
            parent,
            Kind::Icon {
                symbol,
                style: IconStyle::default(),
            },
            String::new(),
            None,
            layout,
        )
    }
    pub fn icon_symbol(&self, id: WidgetId) -> Option<IconSymbol> {
        self.runtime.tree().node(id)?;
        match self.controls.get(&id)?.kind {
            Kind::Icon { symbol, .. } => Some(symbol),
            _ => None,
        }
    }
    pub fn set_icon_symbol(&mut self, id: WidgetId, value: IconSymbol) -> Result<(), ControlError> {
        self.icon_symbol(id)
            .ok_or_else(|| ControlError::Invalid("Control is not an Icon".into()))?;
        let Kind::Icon { symbol, .. } = &mut self.controls.get_mut(&id).unwrap().kind else {
            unreachable!()
        };
        if *symbol != value {
            *symbol = value;
            self.scene_dirty = true;
        }
        Ok(())
    }
    pub fn icon_style(&self, id: WidgetId) -> Option<&IconStyle> {
        self.runtime.tree().node(id)?;
        match &self.controls.get(&id)?.kind {
            Kind::Icon { style, .. } => Some(style),
            _ => None,
        }
    }
    pub fn set_icon_style(&mut self, id: WidgetId, value: IconStyle) -> Result<(), ControlError> {
        self.icon_style(id)
            .ok_or_else(|| ControlError::Invalid("Control is not an Icon".into()))?;
        value.validate()?;
        let Kind::Icon { style, .. } = &mut self.controls.get_mut(&id).unwrap().kind else {
            unreachable!()
        };
        if *style != value {
            *style = value;
            self.scene_dirty = true;
        }
        Ok(())
    }
    /// Add or remove a leading icon without replacing the label, command or ID.
    /// Supported only by Button and ToggleButton. Colors follow ButtonStyle.
    pub fn set_button_icon(
        &mut self,
        id: WidgetId,
        icon: Option<ButtonIcon>,
    ) -> Result<(), ControlError> {
        if self.runtime.tree().node(id).is_none()
            || !self
                .controls
                .get(&id)
                .is_some_and(|control| matches!(control.kind, Kind::Button | Kind::Toggle))
        {
            return Err(ControlError::Invalid(
                "Icon content requires a Button or ToggleButton".into(),
            ));
        }
        if let Some(icon) = icon {
            icon.validate()?;
        }
        let control = self.controls.get_mut(&id).unwrap();
        if control.button_icon != icon {
            control.button_icon = icon;
            self.scene_dirty = true;
        }
        Ok(())
    }
    pub fn button_icon(&self, id: WidgetId) -> Option<&ButtonIcon> {
        self.runtime.tree().node(id)?;
        self.controls.get(&id)?.button_icon.as_ref()
    }
    /// A decorative rule. Auto short-axis dimensions follow thickness; layout
    /// supplies the long-axis extent. Explicit dimensions remain unchanged.
    pub fn separator(
        &mut self,
        parent: WidgetId,
        settings: SeparatorSettings,
        mut layout: LayoutStyle,
    ) -> Result<WidgetId, ControlError> {
        settings.validate()?;
        let auto_width = layout.width == Length::Auto;
        let auto_height = layout.height == Length::Auto;
        if settings.orientation == Axis::Horizontal && auto_height {
            layout.height = Length::Px(settings.thickness);
        }
        if settings.orientation == Axis::Vertical && auto_width {
            layout.width = Length::Px(settings.thickness);
        }
        self.add(
            parent,
            Kind::Separator {
                settings,
                auto_width,
                auto_height,
            },
            String::new(),
            None,
            layout,
        )
    }
    pub fn separator_settings(&self, id: WidgetId) -> Option<&SeparatorSettings> {
        self.runtime.tree().node(id)?;
        match &self.controls.get(&id)?.kind {
            Kind::Separator { settings, .. } => Some(settings),
            _ => None,
        }
    }
    pub fn set_separator_settings(
        &mut self,
        id: WidgetId,
        value: SeparatorSettings,
    ) -> Result<(), ControlError> {
        let old = *self
            .separator_settings(id)
            .ok_or_else(|| ControlError::Invalid("Control is not a Separator".into()))?;
        value.validate()?;
        if old == value {
            return Ok(());
        }
        let Kind::Separator {
            mut auto_width,
            mut auto_height,
            ..
        } = self.controls[&id].kind
        else {
            unreachable!()
        };
        let mut layout = self.runtime.tree().node(id).unwrap().props.style.clone();
        // A later low-level SetStyle may take ownership of an Auto axis.
        // Equal values have no observable provenance, so only differences can
        // release that axis from the separator's thickness management.
        let previous_width = if old.orientation == Axis::Vertical {
            Length::Px(old.thickness)
        } else {
            Length::Auto
        };
        let previous_height = if old.orientation == Axis::Horizontal {
            Length::Px(old.thickness)
        } else {
            Length::Auto
        };
        auto_width &= layout.width == previous_width;
        auto_height &= layout.height == previous_height;
        if auto_width {
            layout.width = if value.orientation == Axis::Vertical {
                Length::Px(value.thickness)
            } else {
                Length::Auto
            };
        }
        if auto_height {
            layout.height = if value.orientation == Axis::Horizontal {
                Length::Px(value.thickness)
            } else {
                Length::Auto
            };
        }
        self.runtime.apply(Mutation::SetStyle {
            node: id,
            style: layout,
        })?;
        let Kind::Separator {
            settings,
            auto_width: stored_width,
            auto_height: stored_height,
        } = &mut self.controls.get_mut(&id).unwrap().kind
        else {
            unreachable!()
        };
        *settings = value;
        *stored_width = auto_width;
        *stored_height = auto_height;
        self.scene_dirty = true;
        Ok(())
    }
    /// A compact action sized from its actual caption and optional symbol.
    pub(crate) fn editing_tool(
        &mut self,
        parent: WidgetId,
        label: &str,
        icon: Option<IconSymbol>,
        chrome: ButtonChrome,
        toggle: bool,
    ) -> Result<WidgetId, ControlError> {
        let icon = icon.map(ButtonIcon::new);
        let style = ButtonStyle {
            padding: Some(Edges {
                left: 8.,
                right: 8.,
                top: 4.,
                bottom: 4.,
            }),
            font_size: Some(13.),
            ..Default::default()
        };
        let dim =
            self.measure_button_content(label, &style, icon, ButtonContentLayout::Leading, 2048.)?;
        let layout = LayoutStyle {
            width: Length::Px((dim.width.ceil() + 5.).max(32.)),
            height: Length::Px(32.),
            ..Default::default()
        };
        let id = if toggle {
            self.toggle(parent, label, None, false, layout)?
        } else {
            self.button(parent, label, None, layout)?
        };
        self.set_button_style(id, style)?;
        self.set_button_chrome(id, chrome)?;
        self.set_button_icon(id, icon)?;
        Ok(id)
    }

    /// Fit a retained scene caption with the same shaping and grapheme limits as labels.
    pub(crate) fn fit_scene_line(&mut self, run: &TextRun) -> Result<TextRun, ControlError> {
        let mut line = self
            .engine
            .fit_text(
                run,
                &[],
                rust_desktop_ui_core::TextTrimming::CharacterEllipsis,
                Some(1),
            )
            .map_err(|e| ControlError::Text(e.to_string()))?
            .run;
        let height = self
            .engine
            .prepare(&line, 1.)
            .map_err(|e| ControlError::Text(e.to_string()))?
            .height;
        line.bounds.y += (run.bounds.height - height).max(0.) * 0.5;
        Ok(line)
    }
    /// Measures themed text content in logical pixels, using the same system-font
    /// shaping and limits as painting. Width excludes any control padding.
    /// Explicit control dimensions are never changed by this operation.
    pub fn measure_text(
        &mut self,
        text: &str,
        width: f32,
        wrap: bool,
    ) -> Result<Size, ControlError> {
        self.measure_text_with_font_size(text, width, wrap, self.theme.tokens().font_size)
    }
    /// Measures with an explicit font size using the same shaping as controls.
    pub fn measure_text_with_font_size(
        &mut self,
        text: &str,
        width: f32,
        wrap: bool,
        font_size: f32,
    ) -> Result<Size, ControlError> {
        if !font_size.is_finite() || font_size <= 0.0 || font_size > 512.0 {
            return Err(ControlError::Invalid(
                "Font size must be finite and in (0, 512]".into(),
            ));
        }
        // Match TextEngine's one-MiB limit before cloning caller-owned input.
        if text.len() > 1024 * 1024 {
            return Err(ControlError::Text(TextError::TextTooLong.to_string()));
        }
        let prepared = self
            .engine
            .prepare(
                &TextRun {
                    sensitive: false,
                    bounds: Rect::new(0.0, 0.0, width, 0.0),
                    clip: Rect::new(0.0, 0.0, 0.0, 0.0),
                    text: text.to_owned(),
                    font_size,
                    color: self.theme.tokens().text,
                    weight: 400,
                    align: TextAlign::Start,
                    wrap,
                },
                1.0,
            )
            .map_err(|e| ControlError::Text(e.to_string()))?;
        Ok(Size::new(prepared.width, prepared.height))
    }
    pub fn button(
        &mut self,
        parent: WidgetId,
        label: impl Into<String>,
        command: Option<CommandId>,
        style: LayoutStyle,
    ) -> Result<WidgetId, ControlError> {
        self.add(parent, Kind::Button, label.into(), command, style)
    }
    /// Create a toggle placement. A bound command keeps its existing checked
    /// value; if absent, this builder promotes it using the initial value.
    /// Later command state (including `None`) remains authoritative.
    pub fn toggle(
        &mut self,
        parent: WidgetId,
        label: impl Into<String>,
        command: Option<CommandId>,
        checked: bool,
        style: LayoutStyle,
    ) -> Result<WidgetId, ControlError> {
        let checked = command
            .as_ref()
            .and_then(|id| self.commands.checked(id))
            .unwrap_or(checked);
        let id = self.add(parent, Kind::Toggle, label.into(), command, style)?;
        self.set_checked(id, checked)?;
        Ok(id)
    }
    pub fn checkbox(
        &mut self,
        parent: WidgetId,
        label: impl Into<String>,
        checked: bool,
        style: LayoutStyle,
    ) -> Result<WidgetId, ControlError> {
        let id = self.add(parent, Kind::CheckBox, label.into(), None, style)?;
        self.set_checked(id, checked)?;
        Ok(id)
    }
    /// Allocate an empty radio group owned by this control collection.
    pub fn radio_group(&mut self) -> RadioGroupId {
        let id = RadioGroupId(
            NEXT_RADIO_GROUP
                .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |value| {
                    value.checked_add(1)
                })
                .expect("radio group identity space exhausted"),
        );
        self.radio_groups.insert(id);
        id
    }
    /// Add a radio button. A checked initial value replaces the group's current
    /// selection, including hidden or disabled members. No command is attached.
    pub fn radio_button(
        &mut self,
        parent: WidgetId,
        label: impl Into<String>,
        group: RadioGroupId,
        checked: bool,
        style: LayoutStyle,
    ) -> Result<WidgetId, ControlError> {
        if !self.radio_groups.contains(&group) {
            return Err(ControlError::Invalid(
                "Radio group belongs to another Controls instance".into(),
            ));
        }
        let id = self.add(parent, Kind::Radio { group }, label.into(), None, style)?;
        self.set_checked(id, checked)?;
        Ok(id)
    }
    pub fn radio_group_of(&self, id: WidgetId) -> Option<RadioGroupId> {
        self.runtime.tree().node(id)?;
        match self.controls.get(&id)?.kind {
            Kind::Radio { group } => Some(group),
            _ => None,
        }
    }
    pub fn text_box(
        &mut self,
        parent: WidgetId,
        label: impl Into<String>,
        value: impl Into<String>,
        style: LayoutStyle,
    ) -> Result<WidgetId, ControlError> {
        let value = value.into();
        TextLimits::default().validate(&value).map_err(edit_error)?;
        self.preflight_new_editor_text(&value, &style, false)?;
        self.add(
            parent,
            Kind::TextBox(TextDocument::new(value)),
            label.into(),
            None,
            style,
        )
    }
    /// A single-line editor. CR, LF, tab, NEL and Unicode line/paragraph separators
    /// are removed from initial, pasted,
    /// programmatic and committed text; Enter confirms without inserting a newline.
    pub fn edit_box(
        &mut self,
        parent: WidgetId,
        label: impl Into<String>,
        value: impl Into<String>,
        style: LayoutStyle,
    ) -> Result<WidgetId, ControlError> {
        let value = value.into();
        let value = normalize_editor_text(&value, true).map_err(edit_error)?;
        self.preflight_new_editor_text(&value, &style, true)?;
        let id = self.text_box(parent, label, value.as_ref(), style)?;
        if let Some(control) = self.controls.get_mut(&id) {
            control.single_line = true;
        }
        Ok(id)
    }
    pub fn scroll_view(
        &mut self,
        parent: WidgetId,
        mut style: LayoutStyle,
        extent: f32,
    ) -> Result<ScrollViewer, ControlError> {
        if !extent.is_finite() || extent < 0.0 {
            return Err(ControlError::Invalid("Invalid scroll extent".into()));
        }
        style.kind = LayoutKind::Overlay;
        let viewport = self.panel(parent, style)?;
        let content = self.panel(
            viewport,
            LayoutStyle {
                kind: LayoutKind::Stack(Axis::Vertical),
                width: Length::Percent(1.0),
                height: Length::Px(extent),
                gap: self.theme.tokens().spacing,
                padding: Edges::all(6.0),
                ..Default::default()
            },
        )?;
        self.controls
            .get_mut(&viewport)
            .ok_or_else(|| ControlError::Invalid("Missing scroll viewport".into()))?
            .kind = Kind::Scroll {
            content,
            extent: Size::new(0.0, extent),
            settings: ScrollSettings::default(),
            placement: ScrollBarPlacement::default(),
        };
        self.edit_props(viewport, |props| {
            props.focusable = true;
            props.clip = true;
        })?;
        Ok(ScrollViewer { viewport, content })
    }
    pub fn tab_control(
        &mut self,
        parent: WidgetId,
        titles: &[&str],
        style: LayoutStyle,
    ) -> Result<TabControl, ControlError> {
        let group = self.add_tabbed_group(
            parent,
            titles.iter().map(|title| GroupTab::new(*title)).collect(),
            0,
            style,
            true,
        )?;
        Ok(TabControl {
            container: group.container,
            tabs: group.headers,
            pages: group.contents,
        })
    }
    pub fn select_tab(&mut self, container: WidgetId, selected: usize) -> Result<(), ControlError> {
        self.set_selected_tab(container, selected)
    }
    /// Remove a control subtree. A composite editor's required editor and a
    /// ListBox's required content cannot be removed individually; remove their
    /// container or any ancestor instead. Optional embedded buttons may be removed.
    pub fn remove(&mut self, id: WidgetId) -> Result<(), ControlError> {
        self.preflight_search_removal(id)?;
        self.preflight_breadcrumb_removal(id)?;
        self.preflight_wizard_removal(id)?;
        self.preflight_step_progress_removal(id)?;
        self.preflight_navigation_removal(id)?;
        self.preflight_font_removal(id)?;
        self.preflight_color_removal(id)?;
        self.preflight_gallery_removal(id)?;
        self.preflight_tile_removal(id)?;
        self.preflight_notification_removal(id)?;
        self.preflight_loading_removal(id)?;
        self.preflight_query_builder_removal(id)?;
        self.preflight_image_editor_removal(id)?;
        self.preflight_bar_removal(id)?;
        self.preflight_flyout_removal(id)?;
        self.preflight_memo_removal(id)?;
        self.preflight_numeric_removal(id)?;
        self.preflight_calendar_removal(id)?;
        self.preflight_temporal_removal(id)?;
        self.preflight_slider_removal(id)?;
        self.preflight_splitter_removal(id)?;
        self.preflight_grid_removal(id)?;
        self.preflight_status_removal(id)?;
        self.preflight_group_removal(id)?;
        self.preflight_tab_removal(id)?;
        self.preflight_rich_removal(id)?;
        self.runtime.apply(Mutation::Remove(id))?;
        self.poll_editor_validation()?;
        self.prune_removed_controls()
    }
    // Runtime handlers can remove subtrees through deferred commands without
    // going through Controls::remove. Keep sidecars only for live IDs; detached
    // controls remain live and retain their sessions for a later reparent.
    fn prune_removed_controls(&mut self) -> Result<(), ControlError> {
        if self
            .controls
            .keys()
            .all(|id| self.runtime.tree().contains(*id))
        {
            return Ok(());
        }
        if self.controls.iter().any(|(id, control)| {
            matches!(control.kind, Kind::Password(_)) && !self.runtime.tree().contains(*id)
        }) {
            self.scene.clear();
            self.base_scene.clear();
            self.overlay_scene.clear();
        }
        self.controls
            .retain(|id, _| self.runtime.tree().node(*id).is_some());
        self.password_events
            .retain(|event| self.runtime.tree().contains(event.id));
        self.tabs
            .retain(|id, _| self.runtime.tree().node(*id).is_some());
        self.retain_rich_controls();
        self.retain_images();
        self.grids.retain(|id, _| self.controls.contains_key(id));
        self.ribbon_menu_icons
            .retain(|id, _| self.controls.contains_key(id));
        self.prune_trees();
        self.prune_font_pickers();
        self.prune_color_editors()?;
        self.prune_galleries()?;
        self.prune_tiles();
        self.prune_notifications()?;
        self.prune_loadings();
        self.prune_query_builders();
        self.prune_image_editors();
        self.badges
            .retain(|id, _| self.runtime.tree().contains(*id));
        self.sync_data_wakes()?;
        self.groups.retain(|id, _| self.controls.contains_key(id));
        self.retain_status_controls()?;
        self.retain_choices();
        self.retain_text_displays();
        self.retain_sliders()?;
        self.retain_ratings()?;
        self.retain_gauges();
        self.sync_charts()?;
        self.sync_spatial()?;
        self.sync_spellchecks();
        self.retain_barcodes();
        self.prune_button_contents();
        self.prune_list_item_content();
        self.prune_searches()?;
        self.prune_breadcrumbs()?;
        self.prune_navigations();
        self.retain_progress_animations();
        self.layout.retain_measures(self.runtime.tree());
        self.retain_splitters()?;
        self.prune_flyouts()?;
        self.prune_memos();
        self.prune_masks();
        self.prune_virtual_lists();
        self.prune_calendars();
        self.prune_temporal_popups();
        self.prune_bars();
        self.prune_repeat();
        self.prune_rich_tooltips();
        if self.rich.popup.as_ref().is_some_and(|popup| {
            !self.rich.composites.contains_key(&popup.owner)
                || !self.controls.contains_key(&popup.surface)
        }) {
            self.close_rich_popup(false)?;
        }
        self.custom_scenes
            .retain(|id, _| self.runtime.tree().node(*id).is_some());
        self.text_layouts
            .retain(|id, _| self.runtime.tree().contains(*id));
        if self
            .pressed
            .is_some_and(|id| !self.runtime.tree().contains(id))
        {
            self.pressed = None;
            self.keyboard_pressed = false;
        }
        self.selecting = self
            .selecting
            .filter(|id| self.runtime.tree().contains(*id));
        self.observed_editor_focus = self
            .observed_editor_focus
            .filter(|id| self.runtime.tree().contains(*id));
        self.scroll_drag = self
            .scroll_drag
            .filter(|drag| self.runtime.tree().contains(drag.id));
        self.text_changes
            .retain(|event| self.runtime.tree().node(event.id).is_some());
        self.edit_events.retain(|event| {
            let id = match event {
                EditEvent::Committed { id, .. }
                | EditEvent::Canceled { id }
                | EditEvent::ValidationFailed { id, .. } => *id,
            };
            self.runtime.tree().node(id).is_some()
        });
        self.sync_popup_availability()?;
        self.tooltip_sync();
        self.scene_dirty = true;
        Ok(())
    }
    pub(crate) fn edit_props(
        &mut self,
        id: WidgetId,
        edit: impl FnOnce(&mut NodeProps),
    ) -> Result<(), ControlError> {
        let mut props = self
            .runtime
            .tree()
            .node(id)
            .ok_or_else(|| ControlError::Invalid("Unknown node".into()))?
            .props
            .clone();
        edit(&mut props);
        self.runtime.apply(Mutation::SetProps { node: id, props })?;
        Ok(())
    }
    /// Live local, command and ancestor availability, including visibility.
    /// Missing or removed controls return false. This queries `can_execute`;
    /// actual activation checks its gate again before changing command state.
    pub fn is_enabled(&self, id: WidgetId) -> bool {
        self.controls.contains_key(&id) && self.effective_enabled(id)
    }
    fn activation_available(&self, id: WidgetId) -> bool {
        if self.editor_button_blocked(id) || self.search_button_blocked(id) {
            return false;
        }
        if self.expander_transition_blocks(id) || self.bar_owner_blocks(id) {
            return false;
        }
        if !self.runtime.tree().is_attached(id) {
            return false;
        }
        let Some(control) = self.controls.get(&id) else {
            return false;
        };
        let Some(node) = self.runtime.tree().node(id) else {
            return false;
        };
        // The command itself is checked exactly once by CommandRegistry::activate.
        // Ancestor policies and the placement's own availability remain gates.
        control.enabled
            && node.props.visible
            && !node.props.collapsed
            && control
                .dropdown_command
                .as_ref()
                .is_none_or(|command| self.commands.enabled(command))
            && self
                .runtime
                .tree()
                .parent(id)
                .is_none_or(|parent| self.effective_enabled(parent))
    }
    fn effective_enabled(&self, mut id: WidgetId) -> bool {
        if self.editor_button_blocked(id) || self.search_button_blocked(id) {
            return false;
        }
        if self.expander_transition_blocks(id) || self.bar_owner_blocks(id) {
            return false;
        }
        if !self.runtime.tree().is_attached(id) {
            return false;
        }
        loop {
            let Some(node) = self.runtime.tree().node(id) else {
                return false;
            };
            if !node.props.visible || node.props.collapsed {
                return false;
            }
            let enabled = self
                .controls
                .get(&id)
                .map_or(node.props.enabled, |control| {
                    control.enabled
                        && !self.editor_button_blocked(id)
                        && !self.search_button_blocked(id)
                        && control
                            .metadata_command()
                            .is_none_or(|command| self.commands.enabled(command))
                });
            if !enabled {
                return false;
            }
            let Some(parent) = self.runtime.tree().parent(id) else {
                return true;
            };
            id = parent;
        }
    }
    fn radio_members(&self, group: RadioGroupId) -> Vec<WidgetId> {
        self.runtime
            .tree()
            .preorder()
            .into_iter()
            .filter(|&id| {
                self.radio_group_of(id) == Some(group)
                    && self.is_enabled(id)
                    && self
                        .runtime
                        .tree()
                        .node(id)
                        .is_some_and(|node| node.props.focusable)
            })
            .collect()
    }
    fn refresh_radio_tab_stops(&mut self) -> Result<(), ControlError> {
        let mut representatives = HashMap::new();
        for id in self.runtime.tree().preorder() {
            if let Some(group) = self.radio_group_of(id)
                && self.is_enabled(id)
                && self
                    .runtime
                    .tree()
                    .node(id)
                    .is_some_and(|node| node.props.focusable)
            {
                representatives.entry(group).or_insert(id);
                if self.checked(id) == Some(true) {
                    representatives.insert(group, id);
                }
            }
        }
        let updates: Vec<_> = self
            .controls
            .iter()
            .filter_map(|(&id, control)| {
                let Kind::Radio { group } = control.kind else {
                    return None;
                };
                let node = self.runtime.tree().node(id)?;
                let tab_stop = representatives.get(&group) == Some(&id);
                if node.props.tab_stop == tab_stop {
                    return None;
                }
                let mut props = node.props.clone();
                props.tab_stop = tab_stop;
                Some((id, props))
            })
            .collect();
        for (node, props) in updates {
            self.runtime.apply(Mutation::SetProps { node, props })?;
        }
        Ok(())
    }
    fn prepare_radio_tab_exit(&mut self, event: &InputEvent) -> Result<bool, ControlError> {
        let InputEvent::KeyDown {
            key: Key::Tab,
            modifiers,
            ..
        } = event
        else {
            return Ok(false);
        };
        if modifiers.control || modifiers.alt || modifiers.super_key {
            return Ok(false);
        }
        let Some(group) = self
            .runtime
            .focused()
            .and_then(|id| self.radio_group_of(id))
        else {
            return Ok(false);
        };
        // Focus may be on a nonselected member. Exclude this group for one
        // ordinary routed Tab event so either direction leaves it. If no other
        // stop exists, preserve the group's normal wrap destination.
        let outside = self.runtime.navigation_order().into_iter().any(|id| {
            self.radio_group_of(id) != Some(group)
                && self.effective_enabled(id)
                && self
                    .runtime
                    .tree()
                    .node(id)
                    .is_some_and(|node| node.props.focusable && node.props.tab_stop)
        });
        if !outside {
            return Ok(false);
        }
        for id in self.radio_members(group) {
            if self
                .runtime
                .tree()
                .node(id)
                .is_some_and(|node| node.props.tab_stop)
            {
                self.edit_props(id, |props| props.tab_stop = false)?;
            }
        }
        Ok(true)
    }
    fn refresh_paints(&mut self) -> Result<(), ControlError> {
        let tokens = self.theme.tokens();
        // Use the current control/command state for every ancestor, independent
        // of HashMap iteration order. Store only local enabled state on nodes so
        // re-enabling a container also restores its enabled descendants.
        let local_enabled: HashMap<_, _> = self
            .controls
            .iter()
            .map(|(&id, control)| {
                (
                    id,
                    control.enabled
                        && !self.editor_button_blocked(id)
                        && !self.search_button_blocked(id)
                        && control
                            .metadata_command()
                            .is_none_or(|command| self.commands.enabled(command)),
                )
            })
            .collect();
        let mut updates = Vec::new();
        let blocked: HashSet<_> = self
            .controls
            .keys()
            .copied()
            .filter(|id| self.expander_transition_blocks(*id) || self.bar_owner_blocks(*id))
            .collect();
        for (&id, control) in &mut self.controls {
            let Some(node) = self.runtime.tree().node(id) else {
                continue;
            };
            let enabled = local_enabled[&id];
            let mut paint_enabled = enabled && !blocked.contains(&id);
            let mut parent = self.runtime.tree().parent(id);
            while let Some(ancestor) = parent {
                let Some(ancestor_node) = self.runtime.tree().node(ancestor) else {
                    break;
                };
                paint_enabled &= local_enabled
                    .get(&ancestor)
                    .copied()
                    .unwrap_or(ancestor_node.props.enabled);
                if !paint_enabled {
                    break;
                }
                parent = self.runtime.tree().parent(ancestor);
            }
            if let Some(command) = &control.command {
                control.checked = self.commands.checked(command).unwrap_or(false);
            }
            let selected = match control.kind {
                Kind::Tab { group, index } => {
                    self.tabs.get(&group).is_some_and(|t| t.selected == index)
                }
                _ => control.checked,
            };
            let interactive = control.kind.clickable() || matches!(control.kind, Kind::TextBox(_));
            let paint = if matches!(
                control.kind,
                Kind::Label | Kind::Icon { .. } | Kind::Separator { .. }
            ) || control.transparent_panel
            {
                Paint::default()
            } else {
                Paint {
                    background: Some(if !paint_enabled || control.editor.is_read_only {
                        tokens.canvas
                    } else if self.pressed == Some(id) {
                        tokens.pressed
                    } else if selected {
                        tokens.selected
                    } else {
                        tokens.surface
                    }),
                    border: interactive.then_some(Border {
                        width: 1.0,
                        color: tokens.border,
                    }),
                    hover_background: (interactive
                        && paint_enabled
                        && !control.editor.is_read_only)
                        .then_some(if self.pressed == Some(id) {
                            tokens.pressed
                        } else {
                            tokens.hover
                        }),
                    focus_border: interactive.then_some(Border {
                        width: 2.0,
                        color: tokens.focus,
                    }),
                }
            };
            let mut props = node.props.clone();
            props.enabled = enabled;
            props.paint = paint;
            if props != node.props {
                updates.push((id, props));
            }
        }
        for (node, props) in updates {
            self.runtime.apply(Mutation::SetProps { node, props })?;
        }
        if self.pressed.is_some_and(|id| {
            !self.is_enabled(id) || (self.keyboard_pressed && self.runtime.focused() != Some(id))
        }) {
            self.pressed = None;
            self.keyboard_pressed = false;
        }
        self.refresh_radio_tab_stops()?;
        self.refresh_tab_stops()
    }
    pub fn update(&mut self, viewport: Size) -> Result<FrameStats, ControlError> {
        if self.pointer_focus.is_some() && self.pointer_focus != self.runtime.focused() {
            self.pointer_focus = None;
            self.scene_dirty = true;
        }
        self.sync_spellchecks();
        self.sync_searches()?;
        self.sync_breadcrumbs()?;
        self.sync_wizards()?;
        self.sync_font_pickers()?;
        self.sync_color_editors()?;
        self.sync_passwords()?;
        self.poll_editor_validation()?;
        self.sync_memos()?;
        self.sync_numeric()?;
        self.sync_temporal_popups()?;
        if viewport != self.viewport {
            self.motion.reset();
            for control in self.controls.values_mut() {
                control.caret_reveal = true;
            }
        }
        self.sync_button_contents()?;
        self.sync_expander_motion()?;
        if self.commands.poll_async() > 0 {
            self.scene_dirty = true;
        }
        self.prune_removed_controls()?;
        self.refresh_images()?;
        self.refresh_paints()?;
        self.sync_zoom_gesture()?;
        self.synchronize_editor_focus()?;
        self.cancel_inactive_preedit();
        let mut delta = self.runtime.update(&mut self.layout, viewport)?;
        self.viewport = viewport;
        add_stats(&mut delta, self.settle_control_geometry(viewport)?);
        self.sync_inspector_hover();
        self.sync_slider_hover();
        self.tooltip_sync();
        if delta.paint_passes > 0 || self.scene_dirty {
            self.rebuild_scene()?;
            if delta.paint_passes == 0 {
                delta.paint_passes = 1;
                delta.painted_nodes = self.controls.len() as u64;
            }
            self.scene_dirty = false;
        }
        self.sync_caret_clock();
        add_stats(&mut self.total, delta);
        Ok(delta)
    }

    /// A composed control can change a descendant's size after its parent was
    /// arranged. Complete that dependency chain before publishing the scene.
    /// The bounded fixed point also covers text reflow, overflow reparenting and
    /// overlays anchored to a control whose final bounds changed in this frame.
    fn settle_control_geometry(&mut self, viewport: Size) -> Result<FrameStats, ControlError> {
        let mut total = FrameStats::default();
        for _ in 0..(rust_desktop_ui_layout::MAX_LAYOUT_DEPTH * 2 + 8) {
            let mut pass = FrameStats::default();
            self.sync_text_heights()?;
            self.sync_splitters()?;
            self.sync_bars()?;
            self.sync_breadcrumb_layout()?;
            self.sync_step_progress_layout()?;
            self.sync_tab_headers()?;
            self.sync_navigations()?;
            self.sync_status_bars()?;
            self.sync_sliders()?;
            self.sync_ratings()?;
            self.sync_grids()?;
            self.sync_trees()?;
            self.sync_galleries()?;
            self.sync_tiles()?;
            self.sync_notifications()?;
            self.sync_charts()?;
            self.sync_spatial()?;
            self.sync_loadings()?;
            self.sync_query_builders()?;
            self.sync_image_editors()?;
            let scrolls: Vec<_> = self
                .controls
                .iter()
                .filter_map(|(&id, control)| {
                    matches!(control.kind, Kind::Scroll { .. }).then_some(id)
                })
                .collect();
            for id in scrolls {
                self.sync_scroll_geometry(id)?;
            }
            if self.runtime.needs_update() {
                add_stats(&mut pass, self.runtime.update(&mut self.layout, viewport)?);
            }
            add_stats(&mut pass, self.sync_popup_layout()?);
            add_stats(&mut pass, self.sync_rich_layout()?);
            self.sync_flyouts()?;
            self.sync_color_popup_layout()?;
            if self.runtime.needs_update() {
                add_stats(&mut pass, self.runtime.update(&mut self.layout, viewport)?);
            }
            add_stats(&mut total, pass);
            if pass.layout_passes == 0 && !self.runtime.needs_update() {
                return Ok(total);
            }
        }
        Err(RuntimeError::InvalidLayout(
            "Control geometry did not converge within the supported layout depth",
        )
        .into())
    }
    /// Cancel native pointer capture without synthesizing a button release or
    /// focus loss. Mouse selection and presses stop; keyboard presses, popup
    /// levels, editor drafts, accepted values and IME composition remain intact.
    /// The next update repaints cleared hover, pressed and tooltip feedback.
    pub fn cancel_pointer_interaction(&mut self) -> Result<(), ControlError> {
        self.cancel_spatial_interaction()?;
        self.cancel_image_gesture()?;
        self.cancel_chart_interaction()?;
        self.cancel_editor_scroll()?;
        self.cancel_slider_interaction()?;
        self.cancel_rating_interaction()?;
        self.cancel_tab_drag()?;
        self.cancel_splitter_interaction()?;
        self.cancel_grid_pointers();
        self.cancel_tree_pointers();
        self.cancel_zoom_gesture()?;
        self.selecting = None;
        self.scroll_drag = None;
        self.scroll_pointer = None;
        self.chart_hover = None;
        if !self.keyboard_pressed {
            self.pressed = None;
        }
        self.runtime.apply(Mutation::CapturePointer(None))?;
        let report = self.runtime.dispatch(InputEvent::PointerLeft);
        self.prune_removed_controls()?;
        self.dismiss_tooltip();
        self.scene_dirty = true;
        if let Some(error) = report.errors.into_iter().next() {
            return Err(error.into());
        }
        self.refresh_paints()
    }

    pub fn dispatch(&mut self, event: InputEvent) -> Result<(), ControlError> {
        self.suppressed_key_text = None;
        if matches!(
            event,
            InputEvent::KeyDown { .. } | InputEvent::WindowFocused(false)
        ) && self.pointer_focus.take().is_some()
        {
            self.scene_dirty = true;
        }
        self.tooltip_before_input(&event);
        if let InputEvent::WindowFocused(focused) = &event {
            if self.window_focused != *focused {
                self.motion.reset();
                self.scene_dirty = true;
            }
            self.window_focused = *focused;
        } else if matches!(
            event,
            InputEvent::PointerDown { .. } | InputEvent::Wheel { .. } | InputEvent::KeyDown { .. }
        ) {
            self.scene_dirty |= self.motion.finish_menus();
        }
        self.update(self.viewport)?;
        let previous_pointer = self.scroll_pointer;
        // Captured drags can consume movement before runtime dispatch.
        match &event {
            InputEvent::PointerMoved { position }
            | InputEvent::PointerDown { position, .. }
            | InputEvent::PointerUp { position, .. }
            | InputEvent::Wheel { position, .. } => self.scroll_pointer = Some(*position),
            InputEvent::WindowFocused(false) | InputEvent::PointerLeft => {
                self.scroll_pointer = None
            }
            _ => {}
        }
        self.track_chart_cursor(&event);
        // Entering a track can leave the underlying hovered widget unchanged.
        if self.scroll_pointer != previous_pointer {
            self.scene_dirty |= self.scroll_tracks.iter().any(|track| {
                let inside = |p: Point| track.contains(p.x, p.y);
                previous_pointer.is_some_and(inside) != self.scroll_pointer.is_some_and(inside)
            });
        }
        self.caret_visible = true;
        // A generic drag owns this gesture. Do not also select editor text,
        // commit/cancel its draft, or activate the source on pointer release.
        if self.runtime.drag_session().is_some() {
            self.cancel_splitter_interaction()?;
            self.cancel_slider_interaction()?;
            self.cancel_rating_interaction()?;
            self.pressed = None;
            self.keyboard_pressed = false;
            self.selecting = None;
            self.scroll_drag = None;
            let report = self.runtime.dispatch(event.clone());
            self.prune_removed_controls()?;
            if let Some(error) = report.errors.into_iter().next() {
                return Err(error.into());
            }
            if matches!(event, InputEvent::WindowFocused(false)) {
                self.cancel_preedit();
                self.close_popup_from(0, popup::CloseReason::Unavailable)?;
            }
            self.synchronize_editor_focus()?;
            self.scene_dirty = true;
            return Ok(());
        }
        // Registered scopes take precedence over composite controls' local
        // keyboard navigation, just as they do over a plain editor's defaults.
        if self.runtime.has_shortcut(&event) {
            let report = self.runtime.dispatch(event.clone());
            self.prune_removed_controls()?;
            if let Some(error) = report.errors.into_iter().next() {
                return Err(error.into());
            }
            if report.default_prevented
                && let InputEvent::KeyDown {
                    key: Key::Character(text),
                    modifiers,
                    ..
                } = &event
                && !modifiers.control
                && !modifiers.super_key
                && !modifiers.alt
            {
                self.suppressed_key_text = Some(text.clone());
            }
            self.synchronize_editor_focus()?;
            self.cancel_inactive_preedit();
            self.scene_dirty = true;
            return Ok(());
        }
        if self.notification_before_input(&event)?
            || self.temporal_before_input(&event)?
            || self.calendar_before_input(&event)?
            || self.numeric_before_input(&event)?
            || self.password_before_input(&event)?
            || self.memo_before_input(&event)?
            || self.editor_scroll_before_input(&event)?
            || self.gallery_before_input(&event)?
            || self.tile_before_input(&event)?
            || self.color_before_input(&event)?
            || self.search_before_input(&event)?
            || self.breadcrumb_before_input(&event)?
            || self.wizard_before_input(&event)?
            || self.navigation_before_input(&event)?
            || self.flyout_before_input(&event)?
            || self.bars_before_input(&event)?
            || self.tab_before_input(&event)?
        {
            return Ok(());
        }
        self.repeat_before_input(&event);
        if self.rating_before_input(&event)? {
            return Ok(());
        }
        if self.slider_before_input(&event)?
            || self.grid_before_input(&event)?
            || self.tree_before_input(&event)?
        {
            return Ok(());
        }
        if self.splitter_before_input(&event)? || self.scroll_before_input(&event)? {
            return Ok(());
        }
        if self.rich_before_input(&event)? {
            return Ok(());
        }
        if self.image_editor_before_input(&event)? {
            return Ok(());
        }
        if self.chart_before_input(&event)? {
            return Ok(());
        }
        if self.spatial_before_input(&event)? {
            return Ok(());
        }
        if self.query_builder_before_input(&event)? {
            return Ok(());
        }
        if self.status_before_input(&event)? {
            return Ok(());
        }
        if let InputEvent::KeyDown {
            key: Key::Escape,
            modifiers,
            repeat,
        } = event
        {
            if repeat || modifiers != rust_desktop_ui_core::Modifiers::default() {
                return Ok(());
            }
            if self.pressed.take().is_some() {
                self.keyboard_pressed = false;
                self.runtime.apply(Mutation::CapturePointer(None))?;
                self.scene_dirty = true;
            }
            if self.popup.is_some() {
                self.popup_escape()?;
            } else if let Some(id) = self
                .runtime
                .focused()
                .filter(|&id| self.is_text_editable(id))
            {
                if self
                    .document(id)
                    .is_some_and(|document| document.composition().is_some())
                {
                    self.cancel_preedit();
                } else {
                    self.cancel_edit(id)?;
                }
            }
            return Ok(());
        }
        if self.popup.is_some() && self.popup_key(&event)? {
            return Ok(());
        }
        if let InputEvent::PointerDown { position, .. } = &event {
            self.popup_pointer_down(*position)?;
            self.update(self.viewport)?;
        }
        let hit = match &event {
            InputEvent::PointerDown { position, .. }
            | InputEvent::PointerUp { position, .. }
            | InputEvent::Wheel { position, .. } => self.runtime.hit_test(*position),
            _ => None,
        };
        let previous_focus = self.runtime.focused();
        let restore_radio_stops = self.prepare_radio_tab_exit(&event)?;
        let restore_tab_stops = self.prepare_tab_exit(&event)?;
        let report = self.runtime.dispatch(event.clone());
        self.prune_removed_controls()?;
        if report.default_prevented
            && let InputEvent::KeyDown {
                key: Key::Character(text),
                modifiers,
                ..
            } = &event
            && !modifiers.control
            && !modifiers.super_key
            && !modifiers.alt
        {
            self.suppressed_key_text = Some(text.clone());
        }
        if restore_radio_stops {
            self.refresh_radio_tab_stops()?;
        }
        if restore_tab_stops {
            self.refresh_tab_stops()?;
        }
        if let Some(error) = report.errors.into_iter().next() {
            return Err(error.into());
        }
        if self.keyboard_pressed && self.pressed != self.runtime.focused() {
            self.pressed = None;
            self.keyboard_pressed = false;
            self.scene_dirty = true;
        }
        self.synchronize_editor_focus()?;
        self.cancel_inactive_preedit();
        let tooltip_event = event.clone();
        match event {
            InputEvent::PointerDown {
                position,
                button: PointerButton::Primary,
                modifiers,
            } => {
                if let Some(id) =
                    hit.filter(|&id| self.is_enabled(id) && self.runtime.focused() == Some(id))
                {
                    if self.controls.get(&id).is_some_and(|c| c.kind.clickable()) {
                        if previous_focus != Some(id) {
                            self.pointer_focus = Some(id);
                        }
                        self.pressed = Some(id);
                        self.keyboard_pressed = false;
                        self.runtime.apply(Mutation::CapturePointer(Some(id)))?;
                    } else if matches!(
                        self.controls.get(&id).map(|c| &c.kind),
                        Some(Kind::TextBox(_))
                    ) {
                        self.place_caret(id, position, modifiers.shift)?;
                        self.selecting = Some(id);
                        self.runtime.apply(Mutation::CapturePointer(Some(id)))?;
                    }
                }
                self.scene_dirty = true;
            }
            InputEvent::PointerMoved { position } => {
                if let Some(id) = self.selecting {
                    self.place_caret(id, position, true)?;
                }
            }
            InputEvent::PointerUp {
                button: PointerButton::Primary,
                ..
            } => {
                self.selecting = None;
                if !self.keyboard_pressed
                    && let Some(id) = self.pressed.take()
                    && hit == Some(id)
                    && self.is_enabled(id)
                {
                    self.activate(id)?;
                }
                self.scene_dirty = true;
            }
            InputEvent::KeyDown {
                key,
                modifiers,
                repeat,
            } => {
                if let Some(id) = self.runtime.focused().filter(|&id| self.is_enabled(id)) {
                    if matches!(
                        self.controls.get(&id).map(|c| &c.kind),
                        Some(Kind::TextBox(_))
                    ) && !report.default_prevented
                    {
                        self.edit_key(id, &key, modifiers, repeat)?;
                    } else if self.controls.get(&id).is_some_and(|c| c.kind.clickable()) {
                        if matches!(key, Key::ArrowDown | Key::ArrowUp)
                            && !repeat
                            && !report.default_prevented
                            && !modifiers.control
                            && !modifiers.super_key
                            && self.popup_expanded(id).is_some()
                        {
                            self.expand_popup(id)?;
                        }
                        if key == Key::Enter && !repeat && !report.default_prevented {
                            self.activate(id)?;
                        }
                        if key == Key::Space && !repeat && !report.default_prevented {
                            self.pressed = Some(id);
                            self.keyboard_pressed = true;
                            self.scene_dirty = true;
                        }
                        if self.radio_group_of(id).is_some()
                            && !report.default_prevented
                            && matches!(
                                key,
                                Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown
                            )
                            && !modifiers.control
                            && !modifiers.alt
                            && !modifiers.super_key
                        {
                            self.radio_arrow(id, matches!(key, Key::ArrowRight | Key::ArrowDown))?;
                        } else if matches!(
                            key,
                            Key::ArrowLeft | Key::ArrowRight | Key::Home | Key::End
                        ) && !report.default_prevented
                            && !modifiers.control
                            && !modifiers.alt
                            && !modifiers.super_key
                        {
                            self.tab_key(id, key)?;
                        }
                    } else if matches!(
                        self.controls.get(&id).map(|c| &c.kind),
                        Some(Kind::Scroll { .. })
                    ) && !report.default_prevented
                    {
                        self.scroll_key(id, key)?;
                    }
                }
            }
            InputEvent::KeyUp {
                key: Key::Space, ..
            } => {
                if self.keyboard_pressed {
                    if let Some(id) = self.pressed.take()
                        && self.runtime.focused() == Some(id)
                        && self.is_enabled(id)
                    {
                        self.activate(id)?;
                    }
                    self.keyboard_pressed = false;
                }
                self.scene_dirty = true;
            }
            InputEvent::Wheel { delta, .. } => {
                if let Some(id) = hit.filter(|_| !report.default_prevented) {
                    self.scroll_wheel_from(id, delta)?;
                }
            }
            InputEvent::WindowFocused(false) => {
                self.pressed = None;
                self.selecting = None;
                self.keyboard_pressed = false;
                self.cancel_preedit();
                self.close_popup_from(0, popup::CloseReason::Unavailable)?;
                self.scene_dirty = true;
            }
            _ => {}
        }
        self.repeat_after_input(&tooltip_event);
        self.tooltip_after_input(&tooltip_event);
        Ok(())
    }
    /// Activate a live, available placement. Command rejection changes no checked
    /// state, emits no activation event and leaves an open menu in place.
    pub fn activate(&mut self, id: WidgetId) -> Result<(), ControlError> {
        self.sync_popup_availability()?;
        if !self.activation_available(id) || !self.controls[&id].kind.clickable() {
            return Ok(());
        }
        if self.activate_password(id)? {
            return Ok(());
        }
        if self.activate_navigation(id)? {
            return Ok(());
        }
        if self.activate_wizard(id)? {
            return Ok(());
        }
        if self.activate_breadcrumb(id)? {
            return Ok(());
        }
        if self.activate_gallery(id)? {
            return Ok(());
        }
        if self.activate_tile(id)? {
            return Ok(());
        }
        if self.activate_image_editor(id)? {
            return Ok(());
        }
        if self.activate_query_builder(id)? {
            return Ok(());
        }
        if self.activate_notification(id)? || self.activate_loading(id)? {
            return Ok(());
        }
        if self.activate_color(id)? {
            return Ok(());
        }
        if self.activate_search(id)? {
            return Ok(());
        }
        if self.activate_status_grip(id)? {
            return Ok(());
        }
        if self.activate_group_header(id)? {
            return Ok(());
        }
        if self.activate_calendar(id)? || self.activate_temporal_popup(id)? {
            return Ok(());
        }
        if self.activate_rich_control(id)? {
            return Ok(());
        }
        if self.activate_numeric(id)? {
            return Ok(());
        }
        if self.activate_memo(id)? {
            return Ok(());
        }
        if self.activate_flyout(id)? {
            return Ok(());
        }
        if self.controls[&id].menu.is_some() {
            if self.popup_expanded(id) == Some(true) {
                return self.collapse_popup(id);
            }
            return self.expand_popup(id);
        }
        if let Some(command) = self.controls[&id].command.clone()
            && !self.commands.activate(&command)
        {
            return Ok(());
        }
        if self.radio_group_of(id).is_some() {
            self.set_checked(id, true)?;
        }
        let cycled_choice = self.cycle_choice(id)?;
        let Some(control) = self.controls.get_mut(&id) else {
            return Ok(());
        };
        if let Some(command) = &control.command {
            control.checked = self.commands.checked(command).unwrap_or(false);
        } else if !cycled_choice && matches!(control.kind, Kind::Toggle | Kind::CheckBox) {
            control.checked = !control.checked;
        }
        let tab = match control.kind {
            Kind::Tab { group, index } => Some((group, index)),
            _ => None,
        };
        let menu = matches!(control.kind, Kind::MenuItem);
        self.activated.push(id);
        self.scene_dirty = true;
        if let Some((group, index)) = tab {
            self.select_tab(group, index)?;
        }
        if menu {
            self.close_popup()?;
        } else {
            self.finish_toolbar_command(id)?;
        }
        Ok(())
    }
    fn radio_arrow(&mut self, id: WidgetId, forward: bool) -> Result<(), ControlError> {
        let Some(group) = self.radio_group_of(id) else {
            return Ok(());
        };
        let members = self.radio_members(group);
        let Some(index) = members.iter().position(|&member| member == id) else {
            return Ok(());
        };
        let next = if forward {
            (index + 1) % members.len()
        } else {
            (index + members.len() - 1) % members.len()
        };
        let target = members[next];
        self.runtime.apply(Mutation::Focus(Some(target)))?;
        self.activate(target)
    }
    fn scroll_ancestor(&self, mut id: WidgetId) -> Option<WidgetId> {
        loop {
            if matches!(
                self.controls.get(&id).map(|c| &c.kind),
                Some(Kind::Scroll { .. })
            ) {
                return Some(id);
            }
            id = self.runtime.tree().parent(id)?;
        }
    }
    pub fn scroll_to(&mut self, id: WidgetId, desired: f32) -> Result<(), ControlError> {
        let current = self.scroll_offset(id).unwrap_or(Point::ZERO);
        self.scroll_to_point(id, Point::new(current.x, desired))
    }
    pub fn set_scroll_extent(&mut self, id: WidgetId, extent: f32) -> Result<(), ControlError> {
        if !extent.is_finite() || extent < 0.0 {
            return Err(ControlError::Invalid("Invalid scroll extent".into()));
        }
        let Some(Control {
            kind:
                Kind::Scroll {
                    content,
                    extent: old,
                    ..
                },
            ..
        }) = self.controls.get_mut(&id)
        else {
            return Err(ControlError::Invalid("Unknown scroll viewer".into()));
        };
        old.height = extent;
        let content = *content;
        self.edit_props(content, |props| props.style.height = Length::Px(extent))
    }
    /// Insert user text or paste. Over-limit input is rejected as a whole.
    pub fn text_input(&mut self, text: &str) -> Result<(), ControlError> {
        if self.grid_workflow_text(text)? {
            return Ok(());
        }
        if self.runtime.drag_session().is_some() {
            self.suppressed_key_text = None;
            return Ok(());
        }
        if self.suppressed_key_text.take().as_deref() == Some(text) {
            return Ok(());
        }
        self.dismiss_tooltip();
        self.synchronize_editor_focus()?;
        self.caret_visible = true;
        if self.password_text_input(text, false)? {
            return Ok(());
        }
        if self.mask_text_input(text, false)? {
            return Ok(());
        }
        if let Some(id) = self
            .runtime
            .focused()
            .filter(|&id| self.is_text_editable(id))
            && self
                .preflight_editor_insert(id, text, false, false)
                .is_err()
        {
            return Ok(());
        }
        if let Some(id) = self
            .runtime
            .focused()
            .filter(|&id| self.is_text_editable(id))
            && let Some(Control {
                kind: Kind::TextBox(document),
                single_line,
                editor: EditorSettings { max_length, .. },
                caret,
                ..
            }) = self.controls.get_mut(&id)
        {
            let normalized = match normalize_editor_text(text, *single_line) {
                Ok(text) => text,
                Err(error) => return user_edit(Err(error)),
            };
            // Empty/filtered-only input must not erase the current selection.
            if normalized.is_empty() {
                return Ok(());
            }
            let before = document.text().to_owned();
            if let Err(error) = document.try_insert(&normalized, editor_limits(*max_length)) {
                return user_edit(Err(error));
            }
            *caret = TextCaret {
                index: document.selection().focus,
                ..Default::default()
            };
            self.scene_dirty = true;
            self.record_text_change(id, &before);
        }
        Ok(())
    }
    pub fn ime_preedit(
        &mut self,
        text: &str,
        cursor: Option<(usize, usize)>,
    ) -> Result<(), ControlError> {
        if self.runtime.drag_session().is_some() {
            self.cancel_preedit();
            return Ok(());
        }
        self.dismiss_tooltip();
        self.synchronize_editor_focus()?;
        self.caret_visible = true;
        if self.password_preedit(text, cursor)? {
            return Ok(());
        }
        if let Some(id) = self
            .runtime
            .focused()
            .filter(|&id| self.is_text_editable(id))
            && self.preflight_editor_insert(id, text, true, true).is_err()
        {
            return Ok(());
        }
        if let Some(id) = self
            .runtime
            .focused()
            .filter(|id| self.is_text_editable(*id))
        {
            self.invalidate_async_editor(id);
        }
        if let Some(id) = self
            .runtime
            .focused()
            .filter(|&id| self.is_text_editable(id))
            && let Some(Control {
                kind: Kind::TextBox(document),
                single_line,
                editor: EditorSettings { max_length, .. },
                caret_reveal,
                caret_goal_x,
                ..
            }) = self.controls.get_mut(&id)
        {
            if *single_line && text.chars().any(single_line_separator) {
                // Cursor offsets refer to the original preedit, so do not filter it.
                document.cancel_preedit();
                self.scene_dirty = true;
                return Ok(());
            }
            user_edit(document.try_set_preedit(text, cursor, editor_limits(*max_length)))?;
            *caret_reveal = true;
            *caret_goal_x = None;
            self.scene_dirty = true;
        }
        self.refresh_color_source_status();
        Ok(())
    }
    pub fn ime_commit(&mut self, text: &str) -> Result<(), ControlError> {
        if self.runtime.drag_session().is_some() {
            self.cancel_preedit();
            return Ok(());
        }
        self.dismiss_tooltip();
        self.synchronize_editor_focus()?;
        self.caret_visible = true;
        if self.password_text_input(text, true)? {
            return Ok(());
        }
        if self.mask_text_input(text, true)? {
            return Ok(());
        }
        if let Some(id) = self
            .runtime
            .focused()
            .filter(|&id| self.is_text_editable(id))
            && self.preflight_editor_insert(id, text, true, false).is_err()
        {
            self.cancel_preedit();
            return Ok(());
        }
        if let Some(id) = self
            .runtime
            .focused()
            .filter(|&id| self.is_text_editable(id))
            && let Some(Control {
                kind: Kind::TextBox(document),
                single_line,
                editor: EditorSettings { max_length, .. },
                caret,
                ..
            }) = self.controls.get_mut(&id)
        {
            let before = document.text().to_owned();
            let result = normalize_editor_text(text, *single_line).and_then(|text| {
                if text.is_empty() {
                    Ok(())
                } else {
                    document.try_commit(&text, editor_limits(*max_length))
                }
            });
            // The IME has ended its transaction even when its result is rejected.
            document.cancel_preedit();
            self.scene_dirty = true;
            if let Err(error) = result {
                return user_edit(Err(error));
            }
            *caret = TextCaret {
                index: document.selection().focus,
                ..Default::default()
            };
            self.record_text_change(id, &before);
            self.scene_dirty = true;
        }
        Ok(())
    }
    pub fn cancel_preedit(&mut self) {
        self.password_cancel_preedit();
        for control in self.controls.values_mut() {
            if let Kind::TextBox(document) = &mut control.kind {
                if document.composition().is_some() {
                    control.caret_reveal = true;
                    control.caret_goal_x = None;
                }
                document.cancel_preedit();
            }
        }
        self.scene_dirty = true;
        self.refresh_color_source_status();
    }
    // Also observes public runtime focus mutations at the next Controls boundary.
    // A disappearing, hidden or disabled editor is never implicitly accepted.
    fn synchronize_editor_focus(&mut self) -> Result<(), ControlError> {
        self.sync_passwords()?;
        let current = self.runtime.focused().and_then(|id| {
            self.temporal_focus_editor(id)
                .or_else(|| self.numeric_focus_editor(id))
                .or_else(|| self.memo_focus_editor(id))
                .or_else(|| self.rich_focus_editor(id))
                .or_else(|| self.document(id).map(|_| id))
        });
        let previous = self.observed_editor_focus;
        self.observed_editor_focus = current;
        if current != previous
            && let Some(control) = current.and_then(|id| self.controls.get_mut(&id))
        {
            control.caret_reveal = true;
            control.caret_goal_x = None;
        }
        if current != previous
            && let Some(id) = previous
        {
            let composing = self
                .document(id)
                .is_some_and(|document| document.composition().is_some());
            if composing {
                if let Some(Control {
                    kind: Kind::TextBox(document),
                    ..
                }) = self.controls.get_mut(&id)
                {
                    document.cancel_preedit();
                    self.scene_dirty = true;
                }
            } else if self.is_text_editable(id)
                && self
                    .editor_settings(id)
                    .is_some_and(|settings| settings.commit_on_focus_lost)
            {
                self.commit_edit(id)?;
            }
        }
        Ok(())
    }
    fn cancel_inactive_preedit(&mut self) {
        let focused = self
            .runtime
            .focused()
            .filter(|&id| self.is_text_editable(id));
        for (&id, control) in &mut self.controls {
            if Some(id) != focused
                && let Kind::TextBox(document) = &mut control.kind
                && document.composition().is_some()
            {
                document.cancel_preedit();
                self.scene_dirty = true;
            }
        }
    }
    pub fn caret_bounds(&self) -> Option<Rect> {
        if self.runtime.drag_session().is_some() {
            return None;
        }
        let id = self.runtime.focused()?;
        if !self.is_enabled(id) {
            return None;
        }
        if self.is_password_box(id) {
            return self.password_caret_bounds(id);
        }
        let document = self.document(id)?;
        let mut caret = self.controls.get(&id)?.caret;
        if caret.index != document.display_selection().focus {
            caret = TextCaret {
                index: document.display_selection().focus,
                ..Default::default()
            };
        }
        self.text_layouts
            .get(&id)
            .map(|layout| layout.caret_geometry(caret))
    }
    /// Application-owned, undoable draft update, allowed for disabled/read-only
    /// editors. Does not accept the business value; use `set_editor_value` to load
    /// a value or `commit_edit` to confirm. Input limit failures are atomic.
    pub fn set_text(&mut self, id: WidgetId, text: &str) -> Result<(), ControlError> {
        let masked = self.mask_draft(id, text)?;
        let text = masked.as_deref().unwrap_or(text);
        let control = self.editor_control(id)?;
        let normalized = normalize_editor_text(text, control.single_line).map_err(edit_error)?;
        editor_limits(control.editor.max_length)
            .validate(&normalized)
            .map_err(edit_error)?;
        self.preflight_editor_text(id, &normalized)?;
        let Some(Control {
            kind: Kind::TextBox(document),
            single_line,
            editor: EditorSettings { max_length, .. },
            caret,
            ..
        }) = self.controls.get_mut(&id)
        else {
            return Err(ControlError::Invalid("Control is not a TextBox".into()));
        };
        let text = normalize_editor_text(text, *single_line).map_err(edit_error)?;
        if text == document.text() {
            return Ok(());
        }
        let before = document.text().to_owned();
        document
            .try_set_text(&text, editor_limits(*max_length))
            .map_err(edit_error)?;
        *caret = TextCaret {
            index: document.selection().focus,
            ..Default::default()
        };
        self.scene_dirty = true;
        self.record_text_change(id, &before);
        Ok(())
    }
    fn rebuild_scene(&mut self) -> Result<(), ControlError> {
        self.motion.begin(
            self.window_focused && !self.reduced_motion() && self.theme.uses_fluent_shades(),
        );
        let mut revealing: Option<(WidgetId, Scene, Rect)> = None;
        self.scene.clear();
        let mut other_layer = std::mem::take(&mut self.overlay_scene);
        other_layer.clear();
        let mut painting_overlay = false;
        self.text_layouts.clear();
        self.scroll_tracks.clear();
        let tokens = self.theme.tokens();
        let mut pending = vec![(self.overlay, false, false, appearance::PanelLayer::Canvas)];
        while let Some((id, inherited_overlay, after_children, inherited_layer)) = pending.pop() {
            let Some(node) = self.runtime.tree().node(id) else {
                continue;
            };
            let overlay = inherited_overlay
                || self
                    .controls
                    .get(&id)
                    .is_some_and(|control| control.popup_surface);
            if painting_overlay != overlay {
                std::mem::swap(&mut self.scene, &mut other_layer);
                painting_overlay = overlay;
            }
            if after_children {
                self.motion.paint_marker(id, &mut self.scene);
                self.paint_scroll_bars(id);
                self.paint_badge(id);
                if revealing.as_ref().is_some_and(|(level, _, _)| *level == id) {
                    let (_, mut scene, reveal) = revealing.take().unwrap();
                    scene
                        .append_view(&self.scene, Point::new(0., 0.), reveal)
                        .map_err(|e| ControlError::Invalid(e.into()))?;
                    self.scene = scene;
                }
                continue;
            }
            let layer = self.panel_layer(id, inherited_layer);
            let nested = layer == appearance::PanelLayer::Inset;
            let mut children = self
                .runtime
                .tree()
                .children(id)
                .unwrap_or_default()
                .to_vec();
            children.sort_by_key(|child| {
                self.runtime
                    .tree()
                    .node(*child)
                    .map_or(0, |n| n.props.z_index)
            });
            if matches!(
                self.controls.get(&id).map(|c| &c.kind),
                Some(Kind::Scroll { .. })
            ) || self.badges.contains_key(&id)
                || (self.visual_transitions()
                    && self
                        .controls
                        .get(&id)
                        .is_some_and(|c| c.role == Some(Role::TabList)))
            {
                pending.push((id, overlay, true, layer));
            }
            pending.extend(
                children
                    .into_iter()
                    .rev()
                    .map(|child| (child, overlay, false, layer)),
            );
            let (Some(bounds), Some(clip)) = (self.runtime.bounds(id), self.runtime.clip(id))
            else {
                continue;
            };
            let paint = node.props.paint;
            match self.controls.get(&id).and_then(|c| c.feedback) {
                Some(appearance::FeedbackPart::Step(owner, index)) => {
                    self.paint_step_progress(owner, index, bounds, clip)?;
                    continue;
                }
                Some(appearance::FeedbackPart::WizardMessage(owner)) => {
                    self.paint_wizard_message(owner, bounds, clip);
                    continue;
                }
                _ => {}
            }
            if self.paint_password(id, bounds, clip)? {
                continue;
            }
            if self.paint_image_editor(id, bounds, clip) {
                continue;
            }
            if self.paint_image(id, bounds, clip) {
                continue;
            }
            if self.paint_choice(id, bounds, clip)? {
                continue;
            }
            if self.paint_window_title(id, bounds, clip)?
                || self.paint_text_display(id, bounds, clip)?
            {
                continue;
            }
            if self.paint_color_editor(id, bounds, clip) {
                continue;
            }
            if self.paint_spatial(id, bounds, clip)? {
                continue;
            }
            if self.paint_chart(id, bounds, clip)? {
                continue;
            }
            if self.paint_gauge(id, bounds, clip)? {
                continue;
            }
            if self.paint_barcode(id, bounds, clip)? {
                continue;
            }
            if self.paint_tile_card(id, bounds, clip) || self.paint_gallery_card(id, bounds, clip) {
                continue;
            }
            if self.paint_rating(id, bounds, clip)? {
                continue;
            }
            if self.paint_slider(id, bounds, clip)? {
                continue;
            }
            if self.paint_status_control(id, bounds, clip)? {
                continue;
            }
            if self.paint_inspector_part(id, bounds, clip)? {
                continue;
            }
            if self.paint_group(id, bounds, clip, nested)? {
                if let Some(custom) = self.custom_scenes.get(&id) {
                    append_clipped(&mut self.scene, custom, clip);
                }
                continue;
            }
            if (self.theme.uses_fluent_shades()
                && (self.paint_navigation_part(id, bounds, clip)?
                    || self.paint_dock_part(id, bounds, clip)?
                    || self.paint_splitter(id, bounds, clip)))
                || self.paint_tabbed_group(id, bounds, clip, nested)?
            {
                if let Some(custom) = self.custom_scenes.get(&id) {
                    append_clipped(&mut self.scene, custom, clip);
                }
                continue;
            }
            if self.paint_rich_surface(id, bounds, clip)? {
                continue;
            }
            if let Some(split) = self
                .controls
                .get(&id)
                .and_then(|control| control.split_parts)
            {
                self.paint_split_surface(split, bounds, clip);
                continue;
            }
            if let Some(control) = self.controls.get(&id) {
                use appearance::FeedbackPart;
                if control.feedback == Some(FeedbackPart::LoadingMask)
                    && self.theme.uses_fluent_shades()
                {
                    let opacity = if self.theme.is_dark() { 0.42 } else { 0.16 };
                    fill_clipped(
                        &mut self.scene,
                        bounds,
                        clip,
                        Color {
                            a: opacity,
                            ..Color::rgb(0, 0, 0)
                        },
                    );
                    continue;
                }
                if control.popup_surface
                    && (self.theme.is_fluent()
                        || matches!(control.feedback, Some(FeedbackPart::Toast(_))))
                {
                    // Each menu level owns a scroll viewport. Grow the rounded
                    // surface and its shadow, clipping only the contents inside.
                    let panel = self.menu_level_anchor(id).and_then(|(anchor, nested)| {
                        popup::reveal_panel(bounds, anchor, nested, self.motion.reveal(id))
                    });
                    // Wait surfaces belong to one panel. Keep even their shadows inside it.
                    let surface_clip = if control.feedback == Some(FeedbackPart::LoadingCard) {
                        clip
                    } else {
                        Rect::new(0.0, 0.0, self.viewport.width, self.viewport.height)
                    };
                    appearance::paint_flyout(
                        &mut self.scene,
                        panel.unwrap_or(bounds),
                        surface_clip,
                        self.theme,
                    );
                    if let Some(FeedbackPart::Toast(severity)) = control.feedback {
                        notifications::paint_mark(
                            &mut self.scene,
                            self.theme,
                            bounds,
                            clip,
                            severity,
                        );
                    }
                    if let Some(panel) = panel {
                        let inner = Rect::new(
                            panel.x + 1.,
                            panel.y + 1.,
                            (panel.width - 2.).max(0.),
                            (panel.height - 2.).max(0.),
                        );
                        revealing = Some((id, std::mem::take(&mut self.scene), inner));
                    }
                    continue;
                }
                if let Some(caption_height) = control.ribbon_surface {
                    appearance::paint_ribbon(
                        &mut self.scene,
                        bounds,
                        clip,
                        self.theme,
                        caption_height,
                    );
                    continue;
                }
                if control.surface == Some(SurfaceKind::Content) {
                    fill_clipped(
                        &mut self.scene,
                        bounds,
                        clip,
                        self.theme.chrome().card_surface,
                    );
                    if let Some(custom) = self.custom_scenes.get(&id) {
                        append_clipped(&mut self.scene, custom, clip);
                    }
                    continue;
                }
                if control.surface == Some(SurfaceKind::Card) {
                    appearance::paint_card(
                        &mut self.scene,
                        bounds,
                        clip,
                        self.theme.panel_surface(nested),
                        None,
                    );
                    if let Some(custom) = self.custom_scenes.get(&id) {
                        append_clipped(&mut self.scene, custom, clip);
                    }
                    continue;
                }
                if control.ribbon_caption {
                    button_presentation::paint_group_caption(
                        &mut self.scene,
                        &mut self.engine,
                        bounds,
                        clip,
                        control.display_label(&self.commands),
                        self.theme,
                    )?;
                    continue;
                }
                match control.kind {
                    Kind::Icon { symbol, style } => {
                        let color = if self.is_enabled(id) {
                            style.foreground.unwrap_or(tokens.text)
                        } else {
                            style.disabled_foreground.unwrap_or(tokens.muted)
                        };
                        if self.is_enabled(id) && style.foreground.is_none() {
                            crate::primitives::paint_icon_themed(
                                &mut self.scene,
                                symbol,
                                bounds,
                                clip,
                                color,
                                self.theme,
                            );
                        } else {
                            crate::primitives::paint_icon(
                                &mut self.scene,
                                symbol,
                                bounds,
                                clip,
                                color,
                            );
                        }
                    }
                    Kind::Separator { settings, .. } => {
                        let rule = match settings.orientation {
                            Axis::Horizontal => {
                                let width = settings.thickness.min(bounds.height);
                                Rect::new(
                                    bounds.x,
                                    bounds.y + (bounds.height - width) * 0.5,
                                    bounds.width,
                                    width,
                                )
                            }
                            Axis::Vertical => {
                                let width = settings.thickness.min(bounds.width);
                                Rect::new(
                                    bounds.x + (bounds.width - width) * 0.5,
                                    bounds.y,
                                    width,
                                    bounds.height,
                                )
                            }
                        };
                        if let Some(strip) = rule.intersection(clip) {
                            // Match panel dividers at every DPI. A custom brush
                            // or thickness keeps the authored logical stroke.
                            let hairline = self.theme.uses_fluent_shades()
                                && settings.foreground.is_none()
                                && settings.thickness == 1.;
                            let edge = hairline.then_some(match settings.orientation {
                                Axis::Horizontal => rust_desktop_ui_core::RuleEdge::Bottom,
                                Axis::Vertical => rust_desktop_ui_core::RuleEdge::Right,
                            });
                            self.scene.fill_rect(
                                strip,
                                settings.foreground.unwrap_or_else(|| {
                                    if hairline
                                        && self
                                            .runtime
                                            .tree()
                                            .parent(id)
                                            .and_then(|p| self.controls.get(&p))
                                            .is_some_and(|p| p.ribbon_surface.is_some())
                                    {
                                        self.theme.table().inspector_line
                                    } else {
                                        self.theme.chrome().divider
                                    }
                                }),
                                edge,
                            );
                        }
                    }
                    _ => {}
                }
                if matches!(control.kind, Kind::Icon { .. } | Kind::Separator { .. }) {
                    if let Some(custom) = self.custom_scenes.get(&id) {
                        append_clipped(&mut self.scene, custom, clip);
                    }
                    continue;
                }
            }
            if let Some(mut state) = self.button_paint_state(id)
                && let Some(control) = self.controls.get(&id)
                && (self.theme.is_fluent()
                    || control.explicit_button_style
                    || control.button_icon.is_some()
                    || control.button_content_layout != ButtonContentLayout::Leading
                    || control.button_chrome != ButtonChrome::Standard
                    || matches!(control.kind, Kind::Radio { .. }))
            {
                let embedded = self
                    .rich_owner(id)
                    .is_some_and(|owner| self.rich.composites[&owner].parts.buttons.contains(&id));
                if embedded {
                    state.enabled &= !self.rich_read_only(id);
                }
                if matches!(
                    self.rich.actions.get(&id),
                    Some(selection::RichAction::Date { .. })
                ) {
                    state.checked = control.checked;
                }
                let color_cell = matches!(
                    control.inspector_part,
                    Some(property_grid::InspectorPart::ColorCell { .. })
                );
                let more = self.is_bar_more(id);
                let header = self.is_menu_header(id);
                let list_item = self.is_bar_list_item(id);
                let bar_open = (header || more) && self.popup_expanded(id) == Some(true);
                let indicator = matches!(control.kind, Kind::CheckBox | Kind::Radio { .. });
                let radio = matches!(control.kind, Kind::Radio { .. });
                let mut style = if indicator {
                    control.button_style.resolve(self.theme, state, true)
                } else if control.ribbon_command {
                    control.button_style.resolve_ribbon(self.theme, state)
                } else {
                    control
                        .button_style
                        .resolve_chrome(self.theme, state, control.button_chrome)
                };
                if !state.enabled
                    && matches!(
                        control.inspector_part,
                        Some(property_grid::InspectorPart::Value(_))
                    )
                    && self
                        .runtime
                        .tree()
                        .parent(id)
                        .is_some_and(|parent| self.is_enabled(parent))
                {
                    style.foreground = tokens.muted;
                }
                if matches!(
                    control.inspector_part,
                    Some(property_grid::InspectorPart::ViewMode)
                ) && state.checked
                    && state.enabled
                    && self.theme.uses_fluent_shades()
                    && !control.explicit_button_style
                {
                    style.background = self.theme.indicator_fill(state.hovered, state.pressed);
                    style.foreground = self.theme.on_accent();
                }
                if bar_open
                    && self.theme.uses_fluent_shades()
                    && state.enabled
                    && control.button_style.normal.background.is_none()
                {
                    style.background = self.theme.selection_fill(state.hovered, state.pressed);
                    if !control.has_foreground_override() {
                        style.foreground = tokens.focus;
                    }
                }
                if control.split_owner.is_some() {
                    // The container owns the common hover/checked surface. Only
                    // a pressed subarea receives an additional local fill.
                    if !state.pressed {
                        style.background.a = 0.0;
                    }
                    style.corner_radius = 0.0;
                    style.border_width = 0.0;
                }
                let popup_action = embedded
                    && matches!(self.rich.actions.get(&id),
                    Some(selection::RichAction::Popup(owner)) if self.rich.popup.as_ref().is_some_and(|p|p.owner==*owner));
                if embedded {
                    style.border_width = 0.0;
                    style.corner_radius = if self.theme.is_fluent() { 4. } else { 2. };
                    // Preserve authored padding, including custom content templates.
                    if control.button_icon.is_some() && control.button_style.padding.is_none() {
                        style.padding = Edges::all(1.);
                    }
                    if !state.hovered && !state.pressed && !state.checked {
                        style.background.a = 0.0;
                    }
                    if self.theme.uses_fluent_shades() {
                        if popup_action && state.enabled && !control.explicit_button_style {
                            if !state.pressed && !state.hovered {
                                style.background = self.theme.chrome().subtle_hover;
                            }
                            style.foreground = tokens.focus;
                        }
                    } else {
                        let strip = Rect::new(
                            bounds.x,
                            bounds.y + 7.0_f32.min(bounds.height * 0.5),
                            1.0_f32.min(bounds.width),
                            (bounds.height - 14.0).max(0.0),
                        );
                        if let Some(strip) = strip.intersection(clip) {
                            self.scene.fill_rect(
                                strip,
                                self.theme.chrome().divider,
                                Some(rust_desktop_ui_core::RuleEdge::Left),
                            );
                        }
                    }
                }
                if color_cell {
                    // The color cell draws the keyboard focus cue around its disclosure glyph.
                    style.focus_visible = false;
                }
                let button_bounds = if embedded {
                    Rect::new(
                        bounds.x + 2.0_f32.min(bounds.width * 0.5),
                        bounds.y + 3.0_f32.min(bounds.height * 0.5),
                        (bounds.width - 4.0).max(0.0),
                        (bounds.height - 6.0).max(0.0),
                    )
                } else {
                    bounds
                };
                if !indicator
                    && !embedded
                    && !control.explicit_button_style
                    && matches!(
                        control.button_chrome,
                        ButtonChrome::Standard | ButtonChrome::Primary
                    )
                    && control.split_owner.is_none()
                    && control.inspector_part.is_none()
                    && state.enabled
                    && !state.pressed
                    && !state.checked
                    && style.background.a == 1.0
                    && style.border_width > 0.0
                {
                    style.shadow = self.theme.elevation(if state.hovered {
                        crate::theme::Elevation::HoveredButton
                    } else {
                        crate::theme::Elevation::Button
                    });
                }
                if !indicator && !color_cell {
                    self.motion.button(id, &mut style, state);
                }
                let text_bounds = paint_button(
                    &mut self.scene,
                    button_bounds,
                    clip,
                    style,
                    state.checked,
                    indicator,
                    radio,
                );
                if header
                    && bar_open
                    && self.theme.uses_fluent_shades()
                    && !list_item
                    && bounds.width > 20.
                {
                    let line = Rect::new(
                        bounds.x + 10.,
                        bounds.y + bounds.height - 2.,
                        bounds.width - 20.,
                        2.,
                    );
                    self.scene.rounded_fill(line, clip, 1., tokens.focus);
                }
                if control.button_chrome == ButtonChrome::Tab && state.checked {
                    let inset = 8.0_f32.min(bounds.width * 0.5);
                    let line = Rect::new(
                        bounds.x + inset,
                        bounds.y + (bounds.height - 3.0).max(0.0),
                        (bounds.width - inset * 2.0).max(0.0),
                        3.0_f32.min(bounds.height),
                    );
                    let color = if state.enabled {
                        style.accent
                    } else {
                        tokens.muted
                    };
                    // Ribbon headers are re-created when the selected page changes.
                    // The surrounding container survives that rebuild.
                    let animated = self.runtime.tree().parent(id).is_some_and(|strip| {
                        let Some(owner) = self.runtime.tree().parent(strip) else {
                            return false;
                        };
                        self.ribbon_menu_icons.contains_key(&owner)
                            && self
                                .controls
                                .get(&strip)
                                .is_some_and(|c| c.role == Some(Role::TabList))
                            && self.motion.tab(
                                owner,
                                (strip, self.runtime.bounds(strip).unwrap_or(clip)),
                                line,
                                self.runtime.clip(strip).unwrap_or(clip),
                                color,
                                state.enabled,
                            )
                    });
                    if !animated {
                        self.scene.rounded_fill(line, clip, 1.5, color);
                    }
                }
                // Composite editors own a dedicated disclosure button. Their
                // shared expand semantics must not add arrows to every child.
                let expanded = self
                    .popup_expanded(id)
                    .filter(|_| !color_cell && !embedded && self.rich_owner(id).is_none());
                let stacked = control.ribbon_command
                    && control.button_content_layout == ButtonContentLayout::Above
                    && control.dropdown_target.is_none();
                let text_bounds = popup::paint_indicator(
                    &mut self.scene,
                    control,
                    expanded.filter(|_| !stacked && !more),
                    text_bounds,
                    clip,
                    style.foreground,
                );
                if let Some(custom) = self.custom_scenes.get(&id) {
                    append_clipped(&mut self.scene, custom, clip);
                }
                if self.button_content(id).is_some() {
                    continue;
                }
                let text_bounds = if let Some(part) = control.inspector_part {
                    part.paint_value(
                        &mut self.scene,
                        text_bounds,
                        clip,
                        self.theme,
                        state,
                        style.foreground,
                    )
                } else {
                    text_bounds
                };
                let icon_theme = (state.enabled
                    && !control.has_foreground_override()
                    && (style.foreground == tokens.text
                        || (popup_action
                            && !control.explicit_button_style
                            && style.foreground == tokens.focus)))
                    .then_some(self.theme);
                if control.button_content_layout != ButtonContentLayout::Leading
                    || list_item && control.button_icon.is_some()
                    || control.ribbon_command
                {
                    let label = if control.ribbon_command {
                        self.button_paint_label(id)
                            .split_whitespace()
                            .collect::<Vec<_>>()
                            .join(" ")
                    } else {
                        self.button_paint_label(id).to_owned()
                    };
                    button_presentation::paint_content(
                        &mut self.scene,
                        &mut self.engine,
                        text_bounds,
                        clip,
                        &label,
                        style,
                        button_presentation::ContentPresentation {
                            icon: control.button_icon,
                            layout: control.button_content_layout,
                            start_aligned: control.ribbon_command || list_item,
                            disclosure: expanded.filter(|_| stacked),
                            icon_theme,
                            top_aligned: control.split_owner.is_some_and(|owner| {
                                self.controls
                                    .get(&owner)
                                    .and_then(|control| control.split_parts)
                                    .is_some_and(|split| split.dropdown == id)
                            }),
                        },
                    )?;
                } else if let Some(mut icon) = control.button_icon {
                    if popup_action && icon == ButtonIcon::new(IconSymbol::ChevronDown) {
                        icon.symbol = IconSymbol::ChevronUp;
                    }
                    paint_button_icon_content(
                        &mut self.scene,
                        &mut self.engine,
                        text_bounds,
                        clip,
                        control.display_label(&self.commands),
                        style,
                        icon,
                        icon_theme,
                    )?;
                } else if !control.display_label(&self.commands).is_empty()
                    && text_bounds.width > 0.0
                    && text_bounds.height > 0.0
                {
                    let mut run = TextRun {
                        sensitive: false,
                        bounds: text_bounds,
                        clip: text_bounds
                            .intersection(clip)
                            .unwrap_or(Rect::new(0.0, 0.0, 0.0, 0.0)),
                        text: control.display_label(&self.commands).to_owned(),
                        font_size: style.font_size,
                        color: style.foreground,
                        weight: if control.button_chrome == ButtonChrome::Primary
                            || control.button_chrome == ButtonChrome::Tab && state.checked
                            || (control.calendar_part == Some(calendar_view::CalendarPart::Title)
                                && self.theme.uses_fluent_shades())
                            || matches!(
                                control.inspector_part,
                                Some(property_grid::InspectorPart::ColorCell { active: true, .. })
                            ) {
                            600
                        } else {
                            400
                        },
                        align: if indicator
                            || list_item
                            || color_cell
                            || matches!(
                                control.inspector_part,
                                Some(property_grid::InspectorPart::Value(_))
                            ) {
                            TextAlign::Start
                        } else {
                            TextAlign::Center
                        },
                        wrap: false,
                    };
                    // Center using actual font metrics within the padded content,
                    // while retaining its clip for oversized glyphs and labels.
                    let height = self
                        .engine
                        .prepare(&run, 1.0)
                        .map_err(|error| ControlError::Text(error.to_string()))?
                        .height;
                    let offset = ((text_bounds.height - height) * 0.5).max(0.0);
                    run.bounds.y += offset;
                    run.bounds.height = (text_bounds.height - offset).max(0.0);
                    if control.button_chrome == ButtonChrome::Link {
                        let measured = self
                            .engine
                            .prepare(&run, 1.0)
                            .map_err(|error| ControlError::Text(error.to_string()))?;
                        let width = measured.width.min(run.bounds.width);
                        let x = run.bounds.x
                            + if indicator {
                                0.0
                            } else {
                                (run.bounds.width - width).max(0.0) / 2.0
                            };
                        fill_clipped(
                            &mut self.scene,
                            Rect::new(x, run.bounds.y + height - 2.0, width, 1.0),
                            clip,
                            style.foreground,
                        );
                    }
                    self.scene.text(run);
                }
                continue;
            }
            let enabled = self.effective_enabled(id);
            let editor_style = self.edit_box_visual_state(id).map(|state| {
                let control = &self.controls[&id];
                let mut style = control
                    .effective_editor_style(self.theme, control.edit_box_style)
                    .resolve(self.theme, state);
                if state != EditBoxVisualState::Disabled && control.validation_error.is_some() {
                    style.apply_invalid(self.theme, control.edit_box_style.invalid);
                }
                style
            });
            let color = if self.runtime.hovered() == Some(id) {
                paint.hover_background.or(paint.background)
            } else {
                paint.background
            };
            let menu_item = self
                .controls
                .get(&id)
                .filter(|c| self.theme.is_fluent() && matches!(c.kind, Kind::MenuItem));
            let menu = menu_item.is_some();
            if let Some(mut style) = editor_style {
                if self.rich_owner(id).is_none() {
                    let control = &self.controls[&id];
                    let invalid = enabled && control.validation_error.is_some();
                    if let Some(cell) = control.cell_presentation(self.theme) {
                        cell.paint(&mut self.scene, bounds, clip, style, invalid);
                    } else {
                        let focus = self.motion.editor(id, &mut style, enabled, invalid);
                        style.paint_frame(&mut self.scene, bounds, clip, self.theme, focus);
                    }
                }
            } else {
                if menu {
                    let enabled = self.is_enabled(id);
                    let hovered = enabled && self.runtime.hovered() == Some(id);
                    let focused = enabled && self.runtime.focused() == Some(id);
                    appearance::RowState {
                        disabled: !enabled,
                        hovered: hovered || focused,
                        pressed: self.pressed == Some(id)
                            && (hovered || (focused && self.keyboard_pressed)),
                        focused: focused && self.theme.is_high_contrast(),
                        ..Default::default()
                    }
                    .paint(
                        &mut self.scene,
                        bounds,
                        clip,
                        self.theme,
                        &mut self.motion,
                        id,
                    );
                } else if let Some(color) = color {
                    let color = if self
                        .controls
                        .get(&id)
                        .is_some_and(|c| matches!(c.kind, Kind::Tab { .. }))
                    {
                        self.motion
                            .fill(id, color, enabled, self.pressed == Some(id))
                    } else {
                        color
                    };
                    fill_clipped(&mut self.scene, bounds, clip, color);
                }
                if let Some(border) = paint.border.filter(|_| !menu) {
                    draw_border(&mut self.scene, bounds, clip, border);
                }
                if !menu
                    && self.runtime.focused() == Some(id)
                    && let Some(border) = paint.focus_border
                {
                    draw_border(&mut self.scene, bounds, clip, border);
                }
            }
            if let Some(custom) = self.custom_scenes.get(&id) {
                append_clipped(&mut self.scene, custom, clip);
            }
            let expanded = self
                .popup_expanded(id)
                .filter(|_| self.rich_owner(id).is_none());
            let has_content = self.button_content(id).is_some();
            let readable_label = self.readable_label(id, enabled);
            let column_limit = self.popup_column_limit(id);
            let menu_symbol = menu_item
                .and_then(Control::metadata_command)
                .and_then(|command| self.menu_symbol(command));
            let spin_suffix = self
                .runtime
                .tree()
                .parent(id)
                .and_then(|owner| self.numeric.inplace_suffix(owner));
            let Some(control) = self.controls.get_mut(&id) else {
                continue;
            };
            if matches!(control.kind, Kind::Panel | Kind::Scroll { .. }) {
                // Container labels name semantic nodes; their content is composed by children/custom scenes.
                continue;
            }
            let column = control.column_label;
            let header = matches!(column, Some(selection::ColumnLabel::Header));
            if header {
                let edge = Rect::new(
                    bounds.x,
                    bounds.y + (bounds.height - 1.).max(0.),
                    bounds.width,
                    1.0_f32.min(bounds.height),
                );
                if let Some(line) = edge.intersection(clip) {
                    self.scene.fill_rect(
                        line,
                        self.theme.chrome().divider,
                        Some(rust_desktop_ui_core::RuleEdge::Bottom),
                    );
                }
            }
            let vertical_padding = match control.kind {
                Kind::Label => 0.0,
                Kind::TextBox(_) => 5.0,
                _ => ((bounds.height - tokens.font_size * 1.4) * 0.5).clamp(0.0, 5.0),
            };
            let inset = if matches!(control.kind, Kind::Label) {
                control.label_inset
            } else {
                8.
            };
            let padding = editor_style.map_or(
                Edges {
                    left: if column.is_some() { 12. } else { inset },
                    right: inset,
                    top: vertical_padding,
                    bottom: vertical_padding,
                },
                |style| style.padding,
            );
            let mut text_bounds = Rect::new(
                bounds.x + padding.left.min(bounds.width),
                bounds.y + padding.top.min(bounds.height),
                (bounds.width - padding.horizontal()).max(0.0),
                (bounds.height - padding.vertical()).max(0.0),
            );
            if let Some(limit) = column_limit {
                text_bounds.width = text_bounds.width.min((limit - text_bounds.x).max(0.));
            }
            text_bounds = popup::paint_indicator(
                &mut self.scene,
                control,
                expanded,
                text_bounds,
                clip,
                if enabled { tokens.text } else { tokens.muted },
            );
            let mut label = if has_content {
                String::new()
            } else {
                control.display_label(&self.commands).to_owned()
            };
            let editable = matches!(control.kind, Kind::TextBox(_));
            let cell = control.cell_presentation(self.theme);
            let align = if control.calendar_part == Some(calendar_view::CalendarPart::Weekday) {
                TextAlign::Center
            } else if cell == Some(CellEditor::Number) {
                TextAlign::End
            } else if control.kind.clickable()
                && !matches!(control.kind, Kind::CheckBox | Kind::MenuItem)
            {
                TextAlign::Center
            } else {
                TextAlign::Start
            };
            if let Kind::TextBox(document) = &control.kind {
                label = document.display_text();
            }
            if menu {
                // All entries share the same caption start, independent of check state.
                let checked = control.check_state(&self.commands) == Some(true);
                let symbol = if checked {
                    Some(IconSymbol::Check)
                } else {
                    menu_symbol
                };
                if let Some(symbol) = symbol {
                    let mark = Rect::new(
                        text_bounds.x,
                        bounds.y,
                        16.0_f32.min(text_bounds.width),
                        bounds.height,
                    );
                    if enabled && !checked {
                        crate::primitives::paint_icon_themed(
                            &mut self.scene,
                            symbol,
                            mark,
                            clip,
                            tokens.text,
                            self.theme,
                        );
                    } else {
                        let color = if enabled {
                            tokens.focus
                        } else {
                            self.theme.chrome().disabled_text
                        };
                        crate::primitives::paint_icon(&mut self.scene, symbol, mark, clip, color);
                    }
                }
                let gutter = 24.0_f32.min(text_bounds.width);
                text_bounds.x += gutter;
                text_bounds.width -= gutter;
            } else if matches!(control.kind, Kind::CheckBox)
                || matches!(control.kind, Kind::MenuItem)
                    && control.check_state(&self.commands).is_some()
            {
                let check = Rect::new(
                    bounds.x + 8.0,
                    bounds.y + (bounds.height - 16.0) * 0.5,
                    16.0,
                    16.0,
                );
                draw_border(
                    &mut self.scene,
                    check,
                    clip,
                    Border {
                        width: 1.0,
                        color: tokens.border,
                    },
                );
                if control.checked {
                    fill_clipped(
                        &mut self.scene,
                        Rect::new(check.x + 3.0, check.y + 3.0, 10.0, 10.0),
                        clip,
                        tokens.focus,
                    );
                }
                text_bounds.x += 24.0;
                text_bounds.width = (text_bounds.width - 24.0).max(0.0);
            }
            let mut run = TextRun {
                sensitive: false,
                bounds: text_bounds,
                clip: text_bounds
                    .intersection(clip)
                    .unwrap_or(Rect::new(0.0, 0.0, 0.0, 0.0)),
                text: label,
                font_size: if matches!(control.kind, Kind::Label) {
                    control.text_style.font_size.unwrap_or(tokens.font_size)
                } else {
                    editor_style.map_or(tokens.font_size, |style| style.font_size)
                },
                color: editor_style.map_or(
                    if matches!(control.kind, Kind::Label) {
                        control.text_style.color(self.theme, readable_label)
                    } else if enabled {
                        tokens.text
                    } else if menu {
                        self.theme.chrome().disabled_text
                    } else {
                        tokens.muted
                    },
                    |style| style.foreground,
                ),
                weight: if header {
                    600
                } else if matches!(control.kind, Kind::Label) {
                    control.text_style.font_weight.unwrap_or(400)
                } else if matches!(control.kind, Kind::Tab { .. })
                    || (editable && spin_suffix.is_some())
                {
                    600
                } else {
                    400
                },
                align,
                wrap: if matches!(control.kind, Kind::Label) {
                    column.is_none() && control.text_style.wrap
                } else {
                    !control.kind.clickable() && !control.single_line
                },
            };
            if matches!(
                control.inspector_part,
                Some(property_grid::InspectorPart::Name)
            ) {
                let height = self
                    .engine
                    .prepare(&run, 1.)
                    .map_err(|e| ControlError::Text(e.to_string()))?
                    .height;
                run.bounds.y += ((text_bounds.height - height) * 0.5).max(0.);
            }
            if editable {
                if text_bounds.width <= 0.0 || text_bounds.height <= 0.0 {
                    continue;
                }
                // The same shaping engine provides glyph positioning and caret geometry.
                run.bounds.y -= control.text_scroll;
                run.bounds.height += control.text_scroll;
                let mut layout = self
                    .engine
                    .prepare(&run, 1.0)
                    .map_err(|e| ControlError::Text(e.to_string()))?;
                if !control.single_line {
                    // A plain property uses a wrapping document. Center a short value
                    // like its preview, retaining the normal scroll origin for overflow.
                    if cell == Some(CellEditor::Property) && layout.height < text_bounds.height {
                        run.bounds.y += (text_bounds.height - layout.height) * 0.5;
                        layout = self
                            .engine
                            .prepare(&run, 1.)
                            .map_err(|e| ControlError::Text(e.to_string()))?;
                    }
                    let offset = control
                        .text_scroll
                        .clamp(0.0, (layout.height - text_bounds.height).max(0.0));
                    if offset != control.text_scroll {
                        control.text_scroll = offset;
                        run.bounds.y = text_bounds.y - offset;
                        run.bounds.height = text_bounds.height + offset;
                        layout = self
                            .engine
                            .prepare(&run, 1.0)
                            .map_err(|e| ControlError::Text(e.to_string()))?;
                    }
                }
                if control.single_line {
                    // Center against actual document metrics, never placeholder glyphs.
                    let height = if cell.is_some() {
                        layout.height
                    } else {
                        layout.height.ceil()
                    };
                    let padding = ((text_bounds.height - height) * 0.5).max(0.0);
                    run.bounds.y = text_bounds.y + padding;
                    run.bounds.height = (text_bounds.height - padding).max(0.0);
                    // Give an unwrapped RTL line its full intrinsic width before
                    // scrolling. Changing this width with the scroll offset would
                    // move Start alignment and cancel the horizontal translation.
                    let extent = layout.horizontal_extent();
                    run.bounds.width = (extent.end - extent.start + 1.0).max(text_bounds.width);
                    layout = self
                        .engine
                        .prepare(&run, 1.0)
                        .map_err(|e| ControlError::Text(e.to_string()))?;
                    control.text_scroll = 0.0;
                    let active = TextCaret {
                        index: match &control.kind {
                            Kind::TextBox(document) => document.display_selection().focus,
                            _ => 0,
                        },
                        ..control.caret
                    };
                    let caret = layout.caret_geometry(active);
                    control.text_scroll_x = clamp_horizontal_editor_scroll(
                        control.text_scroll_x,
                        &layout,
                        text_bounds,
                        0.0,
                    );
                    if self.runtime.focused() == Some(id) && control.caret_reveal {
                        control.text_scroll_x =
                            horizontal_caret_scroll(control.text_scroll_x, caret, text_bounds);
                    } else if run.text.is_empty() {
                        control.text_scroll_x = 0.0;
                    }
                    run.bounds.x -= control.text_scroll_x;
                    layout = self
                        .engine
                        .prepare(&run, 1.0)
                        .map_err(|e| ControlError::Text(e.to_string()))?;
                }
                if let Kind::TextBox(document) = &control.kind {
                    let focused = enabled && self.runtime.focused() == Some(id);
                    let selection = document.display_selection();
                    if control.caret.index != selection.focus {
                        control.caret = TextCaret {
                            index: selection.focus,
                            ..Default::default()
                        };
                    }
                    let caret = layout.caret_geometry(control.caret);
                    if focused
                        && control.caret_reveal
                        && !control.single_line
                        && (caret.y < text_bounds.y
                            || caret.y + caret.height > text_bounds.y + text_bounds.height)
                    {
                        let adjustment = if caret.y < text_bounds.y {
                            caret.y - text_bounds.y
                        } else {
                            caret.y + caret.height - text_bounds.y - text_bounds.height
                        };
                        control.text_scroll = (control.text_scroll + adjustment).max(0.0);
                        run.bounds.y = text_bounds.y - control.text_scroll;
                        run.bounds.height = text_bounds.height + control.text_scroll;
                        layout = self
                            .engine
                            .prepare(&run, 1.0)
                            .map_err(|e| ControlError::Text(e.to_string()))?;
                    }
                    control.caret_reveal = false;
                    if focused {
                        for selection_rect in layout.selection_rects(
                            selection.anchor.min(selection.focus)
                                ..selection.anchor.max(selection.focus),
                        ) {
                            fill_clipped(
                                &mut self.scene,
                                selection_rect,
                                run.clip,
                                editor_style.map_or(tokens.selected, |style| style.selection),
                            );
                        }
                    }
                    if matches!(
                        control.inspector_part,
                        Some(property_grid::InspectorPart::Search)
                    ) && text_bounds.x - bounds.x >= 28.
                        && bounds.height >= 20.
                    {
                        crate::primitives::paint_icon(
                            &mut self.scene,
                            IconSymbol::Search,
                            Rect::new(
                                bounds.x + 9.,
                                bounds.y + (bounds.height - 16.) * 0.5,
                                16.,
                                16.,
                            ),
                            clip,
                            if focused { tokens.focus } else { tokens.muted },
                        );
                    }
                    if document.text().is_empty()
                        && document.composition().is_none()
                        && !control.editor.placeholder.is_empty()
                    {
                        let mut placeholder = run.clone();
                        placeholder.text = control.editor.placeholder.clone();
                        placeholder.color =
                            editor_style.map_or(tokens.muted, |style| style.placeholder);
                        placeholder.wrap = false;
                        self.scene.text(placeholder);
                    } else {
                        self.scene.text(run.clone());
                    }
                    if let Some(symbol) = spin_suffix.filter(|symbol| !symbol.is_empty())
                        && !run.text.is_empty()
                    {
                        let x = layout.horizontal_extent().end + run.font_size * 0.25;
                        let suffix_bounds = Rect::new(
                            x,
                            run.bounds.y,
                            (text_bounds.x + text_bounds.width - x).max(0.),
                            run.bounds.height,
                        );
                        if let Some(suffix_clip) = suffix_bounds.intersection(run.clip) {
                            self.scene.text(TextRun {
                                text: symbol.into(),
                                bounds: suffix_bounds,
                                clip: suffix_clip,
                                ..run.clone()
                            });
                        }
                    }
                    if focused
                        && self.caret_visible
                        && document.composition().is_none_or(|c| c.cursor.is_some())
                    {
                        fill_clipped(
                            &mut self.scene,
                            layout.caret_geometry(control.caret),
                            run.clip,
                            editor_style.map_or(tokens.focus, |style| style.accent),
                        );
                    }
                    if let Some(composition) = document.composition() {
                        let start = composition.replacement.start;
                        for part in layout.selection_rects(start..start + composition.text.len()) {
                            let line =
                                Rect::new(part.x, part.y + part.height - 1.0, part.width, 1.0);
                            fill_clipped(
                                &mut self.scene,
                                line,
                                run.clip,
                                editor_style.map_or(tokens.focus, |style| style.accent),
                            );
                        }
                    }
                }
                self.text_layouts.insert(id, layout);
                self.paint_editor_scroll_bar(id);
            } else if !run.text.is_empty() {
                if control.kind.clickable() || column.is_some() {
                    // System-font ascent/descent can exceed a font-size multiplier.
                    // Spend only the actual spare height on decorative vertical padding.
                    let height = self
                        .engine
                        .prepare(&run, 1.0)
                        .map_err(|e| ControlError::Text(e.to_string()))?
                        .height
                        .ceil();
                    let free = ((bounds.height - height) * 0.5).max(0.);
                    let padding = if menu || column.is_some() {
                        free
                    } else {
                        free.min(5.)
                    };
                    run.bounds.y = bounds.y + padding;
                    run.bounds.height = (bounds.height - 2.0 * padding).max(0.0);
                    run.clip = run
                        .bounds
                        .intersection(clip)
                        .unwrap_or(Rect::new(0.0, 0.0, 0.0, 0.0));
                }
                self.scene.text(run);
            }
        }
        if !painting_overlay {
            std::mem::swap(&mut self.scene, &mut other_layer);
        }
        self.paint_key_tips()?;
        self.paint_tooltip()?;
        self.overlay_scene = std::mem::take(&mut self.scene);
        self.base_scene = other_layer;
        self.scene = self.base_scene.clone();
        self.scene.append(&self.overlay_scene);
        self.motion.finish();
        Ok(())
    }
    pub fn semantics(&self) -> Vec<SemanticNode> {
        self.runtime
            .tree()
            .preorder()
            .into_iter()
            .filter_map(|id| {
                let bounds = self.runtime.bounds(id)?;
                let props = &self.runtime.tree().node(id)?.props;
                let children = self
                    .runtime
                    .tree()
                    .children(id)
                    .unwrap_or_default()
                    .iter()
                    .copied()
                    .filter(|child| self.runtime.bounds(*child).is_some())
                    .collect();
                // Structural runtime nodes keep the accessibility tree connected.
                let Some(control) = self.controls.get(&id) else {
                    return Some(SemanticNode {
                        id,
                        parent: self.runtime.tree().parent(id),
                        role: Role::Panel,
                        label: String::new(),
                        value: None,
                        checked: None,
                        checked_mixed: false,
                        selected: false,
                        position_in_set: None,
                        set_size: None,
                        disabled: !self.effective_enabled(id),
                        read_only: false,
                        validation_error: None,
                        has_popup: false,
                        expanded: None,
                        tooltip: None,
                        description: self
                            .chart_accessible_description(id)
                            .or_else(|| self.spatial_semantic_value(id).map(str::to_owned)),
                        focused: self.runtime.focused() == Some(id),
                        bounds,
                        actions: Vec::new(),
                        children,
                    });
                };
                let checked = self
                    .list_item_checked(id)
                    .or_else(|| control.check_state(&self.commands));
                let role = control.role.unwrap_or_else(|| {
                    if control.command.is_some()
                        && matches!(control.kind, Kind::Button | Kind::Toggle)
                    {
                        if checked.is_some() {
                            Role::ToggleButton
                        } else {
                            Role::Button
                        }
                    } else {
                        control.kind.role()
                    }
                });
                let value = if let Some(value) = self.spatial_semantic_value(id) {
                    Some(value.to_owned())
                } else if let Some(value) = self.chart_semantic_value(id) {
                    Some(value.to_owned())
                } else if let Some(value) = self.gauge_semantic_value(id) {
                    Some(value.to_owned())
                } else if let Some(value) = self.barcode_value(id) {
                    Some(value.to_owned())
                } else if let Some(value) = self.rating_semantic_value(id) {
                    Some(value)
                } else if self.progress_indeterminate(id) == Some(true) {
                    None
                } else if let Kind::TextBox(document) = &control.kind {
                    Some(document.text().to_owned())
                } else if let Some(editor) = self.composite_editor(id) {
                    self.document(editor)
                        .map(|document| document.text().to_owned())
                } else {
                    self.progress_value(id)
                        .or_else(|| self.zoom_value(id))
                        .or_else(|| self.slider_value(id))
                        .or_else(|| self.split_ratio(id).map(f64::from))
                        .map(|value| value.to_string())
                };
                let selected = match control.kind {
                    Kind::Tab { group, index } => {
                        self.tabs.get(&group).is_some_and(|t| t.selected == index)
                    }
                    _ => matches!(role, Role::Tab | Role::ListItem) && control.checked,
                };
                let mut actions = Vec::new();
                let enabled = self.is_enabled(id);
                if enabled && !matches!(control.kind, Kind::Icon { .. } | Kind::Separator { .. }) {
                    if let Some(expanded) = self.expander_expanded(id) {
                        actions.push(if expanded {
                            SemanticAction::Collapse
                        } else {
                            SemanticAction::Expand
                        });
                    }
                    if let Some(expanded) = self.popup_expanded(id)
                        && !self.rich_read_only(id)
                    {
                        actions.push(if expanded {
                            SemanticAction::Collapse
                        } else {
                            SemanticAction::Expand
                        });
                    }
                    if props.focusable {
                        actions.push(SemanticAction::Focus);
                    }
                    if control.kind.clickable()
                        && !self.rich_read_only(id)
                        && !self.tile_read_only(id)
                        && !self.gallery_read_only(id)
                    {
                        actions.push(SemanticAction::Activate);
                    }
                    if matches!(control.kind, Kind::TextBox(_)) && !control.editor.is_read_only {
                        actions.push(SemanticAction::SetValue);
                    }
                    if self.zoom_settings(id).is_some()
                        || self.slider_value(id).is_some()
                        || self.split_ratio(id).is_some()
                    {
                        actions.push(SemanticAction::SetValue);
                    }
                    if self.split_ratio(id).is_some() {
                        actions.extend([SemanticAction::Expand, SemanticAction::Collapse]);
                    }
                    if self
                        .rating_settings(id)
                        .is_some_and(|settings| !settings.read_only)
                    {
                        actions.extend([
                            SemanticAction::SetValue,
                            SemanticAction::Increment,
                            SemanticAction::Decrement,
                        ]);
                    }
                    if checked.is_some()
                        && !matches!(control.kind, Kind::Radio { .. })
                        && !self.list_item_is_radio(id)
                        && !self.rich_read_only(id)
                    {
                        actions.push(SemanticAction::Toggle);
                    }
                    if matches!(control.kind, Kind::Scroll { .. }) {
                        actions.push(SemanticAction::Scroll);
                    }
                }
                Some(SemanticNode {
                    id,
                    parent: self.runtime.tree().parent(id),
                    role,
                    label: self
                        .group_automation_name(id)
                        .or(control.automation_name.as_deref())
                        .or_else(|| self.empty_popup_label(id))
                        .unwrap_or_else(|| control.display_label(&self.commands))
                        .to_owned(),
                    value,
                    checked,
                    checked_mixed: self.check_state(id) == Some(CheckState::Indeterminate),
                    selected,
                    position_in_set: self
                        .list_item_set_position(id)
                        .or_else(|| self.tile_set_position(id))
                        .or_else(|| self.gallery_set_position(id))
                        .map(|(position, _)| position),
                    set_size: self
                        .list_item_set_position(id)
                        .or_else(|| self.tile_set_position(id))
                        .or_else(|| self.gallery_set_position(id))
                        .map(|(_, size)| size),
                    disabled: !enabled,
                    read_only: self
                        .password_settings(id)
                        .is_some_and(|settings| settings.is_read_only)
                        || self
                            .memo_editor(id)
                            .and_then(|editor| self.is_read_only(editor))
                            .unwrap_or(false)
                        || control.editor.is_read_only
                        || self.rich_read_only(id)
                        || self.tile_read_only(id)
                        || self.gallery_read_only(id)
                        || self
                            .grid_settings(id)
                            .is_some_and(|settings| settings.is_read_only)
                        || self.progress_settings(id).is_some()
                        || self.chart_model(id).is_some()
                        || self.gauge_settings(id).is_some()
                        || self.barcode_settings(id).is_some()
                        || self
                            .rating_settings(id)
                            .is_some_and(|settings| settings.read_only),
                    validation_error: control
                        .validation_error
                        .clone()
                        .or_else(|| {
                            self.memo_editor(id)
                                .and_then(|editor| self.validation_error(editor))
                                .map(str::to_owned)
                        })
                        .or_else(|| self.grid_error(id).map(str::to_owned)),
                    has_popup: self.popup_expanded(id).is_some(),
                    expanded: self
                        .expander_expanded(id)
                        .or_else(|| self.popup_expanded(id)),
                    tooltip: control.tooltip.clone(),
                    description: self
                        .chart_accessible_description(id)
                        .or_else(|| self.spatial_semantic_value(id).map(str::to_owned)),
                    focused: self.runtime.focused() == Some(id),
                    bounds,
                    actions,
                    children,
                })
            })
            .collect()
    }
    pub fn perform_action(
        &mut self,
        id: WidgetId,
        action: SemanticAction,
        value: Option<&str>,
    ) -> Result<(), ControlError> {
        self.synchronize_editor_focus()?;
        if self.rating_accessible_action(id, action, value)? {
            return Ok(());
        }
        // Native requests may outlive the projected node or its enabled state.
        // Validate capabilities without requiring a painted frame: applications
        // may focus a newly mounted control before its first layout. The native
        // projection separately checks advertised nodes and action payloads.
        if matches!(action, SemanticAction::Activate | SemanticAction::Toggle) {
            // The final CommandRegistry gate must run exactly once, inside
            // activate. Building all semantics here would evaluate can_execute
            // a second time and could change that result.
            if !self.runtime.tree().is_attached(id)
                || self.controls.get(&id).is_none_or(|control| {
                    !control.kind.clickable()
                        || (action == SemanticAction::Toggle
                            && ((control.check_state(&self.commands).is_none()
                                && self.list_item_checked(id).is_none())
                                || matches!(control.kind, Kind::Radio { .. })
                                || self.list_item_is_radio(id)))
                })
                || self.rich_read_only(id)
                || self.tile_read_only(id)
                || self.gallery_read_only(id)
            {
                return Ok(());
            }
        } else {
            let supported = match action {
                SemanticAction::Focus => self
                    .runtime
                    .tree()
                    .node(id)
                    .is_some_and(|node| node.props.focusable),
                SemanticAction::SetValue => {
                    self.is_text_editable(id)
                        || self.zoom_settings(id).is_some()
                        || self.slider_value(id).is_some()
                        || self.split_ratio(id).is_some()
                }
                SemanticAction::Expand | SemanticAction::Collapse => {
                    self.expander_expanded(id).is_some()
                        || self.split_ratio(id).is_some()
                        || (self.popup_expanded(id).is_some() && !self.rich_read_only(id))
                }
                SemanticAction::Scroll => self
                    .controls
                    .get(&id)
                    .is_some_and(|control| matches!(control.kind, Kind::Scroll { .. })),
                _ => false,
            };
            if !supported {
                return Ok(());
            }
        }
        if !matches!(action, SemanticAction::Activate | SemanticAction::Toggle)
            && !self.is_enabled(id)
        {
            return Ok(());
        }
        match action {
            SemanticAction::Focus => {
                // An accessibility action can outlive native focus loss.
                if !self.window_focused {
                    return Ok(());
                }
                self.runtime.apply(Mutation::Focus(Some(id)))?;
                if self.pointer_focus.take().is_some() {
                    self.scene_dirty = true;
                }
            }
            SemanticAction::Activate | SemanticAction::Toggle => self.activate(id)?,
            SemanticAction::Expand if self.expander_expanded(id).is_some() => {
                self.set_expander_expanded(id, true)?;
            }
            SemanticAction::Collapse if self.expander_expanded(id).is_some() => {
                self.set_expander_expanded(id, false)?;
            }
            SemanticAction::Expand if self.split_ratio(id).is_some() => {
                self.set_split_collapsed(id, None)?;
            }
            SemanticAction::Collapse if self.split_ratio(id).is_some() => {
                self.set_split_collapsed(id, Some(SplitPane::First))?;
            }
            SemanticAction::Expand => self.expand_popup(id)?,
            SemanticAction::Collapse => self.collapse_popup(id)?,
            SemanticAction::SetValue => {
                if self.slider_value(id).is_some() || self.split_ratio(id).is_some() {
                    if let Ok(value) = value.unwrap_or_default().parse::<f64>() {
                        let result = if self.slider_value(id).is_some() {
                            self.set_slider_value(id, value)
                        } else {
                            self.set_split_ratio(id, value as f32)
                        };
                        match result {
                            Ok(()) | Err(ControlError::Invalid(_)) => {}
                            Err(error) => return Err(error),
                        }
                    }
                } else if self.zoom_settings(id).is_some() {
                    // Native accessibility clients may submit malformed or
                    // out-of-range values. Reject those without ending the host.
                    if let Ok(value) = value.unwrap_or_default().parse::<f64>() {
                        match self.set_zoom_value(id, value) {
                            Ok(()) | Err(ControlError::Invalid(_)) => {}
                            Err(error) => return Err(error),
                        }
                    }
                } else if self.is_text_editable(id) {
                    // Accessibility is a user route: rejecting input must not close the host.
                    match self.set_text(id, value.unwrap_or_default()) {
                        Ok(())
                        | Err(ControlError::Edit(EditError::LimitExceeded { .. }))
                        | Err(ControlError::Text(_)) => {}
                        Err(error) => return Err(error),
                    }
                }
            }
            SemanticAction::Increment | SemanticAction::Decrement => {}
            SemanticAction::Scroll => {
                if let Ok(position) = value.unwrap_or("0").parse::<f32>()
                    && position.is_finite()
                {
                    self.scroll_to(id, position)?;
                }
            }
        }
        self.synchronize_editor_focus()?;
        Ok(())
    }
}

fn add_stats(target: &mut FrameStats, value: FrameStats) {
    target.layout_passes += value.layout_passes;
    target.measured_nodes += value.measured_nodes;
    target.arranged_nodes += value.arranged_nodes;
    target.paint_passes += value.paint_passes;
    target.painted_nodes += value.painted_nodes;
    target.semantics_nodes += value.semantics_nodes;
}

fn editor_fill(scene: &mut Scene, bounds: Rect, clip: Rect, radius: f32, color: Color) {
    if radius > 0.0 {
        scene.rounded_fill(bounds, clip, radius, color);
    } else {
        fill_clipped(scene, bounds, clip, color);
    }
}

fn paint_button(
    scene: &mut Scene,
    bounds: Rect,
    ancestor_clip: Rect,
    style: crate::button::ResolvedButtonStyle,
    checked: bool,
    indicator: bool,
    radio: bool,
) -> Rect {
    let clip = bounds
        .intersection(ancestor_clip)
        .unwrap_or(Rect::new(0.0, 0.0, 0.0, 0.0));
    let mut content = Rect::new(
        bounds.x + style.padding.left.min(bounds.width),
        bounds.y + style.padding.top.min(bounds.height),
        (bounds.width - style.padding.horizontal()).max(0.0),
        (bounds.height - style.padding.vertical()).max(0.0),
    );
    let shape = if indicator {
        let size = 18.0_f32.min(content.width).min(content.height);
        Rect::new(
            content.x,
            content.y + (content.height - size) * 0.5,
            size,
            size,
        )
    } else {
        bounds
    };
    let radius = if radio {
        shape.width * 0.5
    } else {
        style.corner_radius.min(shape.width.min(shape.height) * 0.5)
    };
    style.paint_frame(
        scene,
        shape,
        if style.shadow.is_some() {
            ancestor_clip
        } else {
            clip
        },
        radius,
    );
    if indicator {
        if checked {
            if radio {
                let diameter = shape.width * (8.0 / 18.0);
                let inset = (shape.width - diameter) * 0.5;
                scene.rounded_fill(
                    Rect::new(shape.x + inset, shape.y + inset, diameter, diameter),
                    clip,
                    diameter * 0.5,
                    style.checkmark,
                );
            } else {
                paint_checkmark(scene, shape, clip, style.checkmark);
            }
        }
        let offset = (shape.width + 8.0).min(content.width);
        content.x += offset;
        content.width -= offset;
    }
    style.paint_focus(scene, bounds, clip, indicator.then_some((shape, radius)));
    content
}

#[allow(clippy::too_many_arguments)]
fn paint_button_icon_content(
    scene: &mut Scene,
    engine: &mut TextEngine,
    content: Rect,
    ancestor_clip: Rect,
    label: &str,
    style: crate::button::ResolvedButtonStyle,
    icon: ButtonIcon,
    icon_theme: Option<Theme>,
) -> Result<(), ControlError> {
    if content.width <= 0.0 || content.height <= 0.0 {
        return Ok(());
    }
    let Some(clip) = content.intersection(ancestor_clip) else {
        return Ok(());
    };
    let mut run = TextRun {
        sensitive: false,
        bounds: content,
        clip,
        text: label.to_owned(),
        font_size: style.font_size,
        color: style.foreground,
        weight: 400,
        align: TextAlign::Start,
        wrap: false,
    };
    let text_size = if label.is_empty() {
        Size::ZERO
    } else {
        let text = engine
            .prepare(&run, 1.0)
            .map_err(|error| ControlError::Text(error.to_string()))?;
        Size::new(text.width, text.height)
    };
    let size = icon.size.min(content.width).min(content.height);
    let gap = if label.is_empty() {
        0.0
    } else {
        icon.spacing.min((content.width - size).max(0.0))
    };
    let text_width = text_size.width.min((content.width - size - gap).max(0.0));
    let width = size + gap + text_width;
    let origin_x = content.x + (content.width - width) * 0.5;
    let bounds = Rect::new(
        origin_x,
        content.y + (content.height - size) * 0.5,
        size,
        size,
    );
    icon.paint(scene, bounds, clip, style.foreground, icon_theme);
    if !label.is_empty() && text_width > 0.0 {
        let top = ((content.height - text_size.height) * 0.5).max(0.0);
        run.bounds = Rect::new(
            origin_x + size + gap,
            content.y + top,
            text_width,
            (content.height - top).max(0.0),
        );
        run.clip = run
            .bounds
            .intersection(clip)
            .unwrap_or(Rect::new(0.0, 0.0, 0.0, 0.0));
        scene.text(run);
    }
    Ok(())
}

fn shape_border(
    scene: &mut Scene,
    bounds: Rect,
    clip: Rect,
    radius: f32,
    width: f32,
    color: Color,
) {
    if width <= 0.0 || bounds.width <= 0.0 || bounds.height <= 0.0 {
        return;
    }
    if radius > 0.0 {
        scene.rounded_stroke(bounds, clip, radius, width, color);
    } else {
        draw_border(scene, bounds, clip, Border { width, color });
    }
}

/// One stroke keeps the shared join and the edges smooth at fractional DPI.
fn paint_checkmark(scene: &mut Scene, bounds: Rect, clip: Rect, color: Color) {
    crate::primitives::paint_icon(scene, IconSymbol::Check, bounds, clip, color);
}

fn editor_limits(max_graphemes: Option<usize>) -> TextLimits {
    TextLimits {
        max_graphemes,
        ..Default::default()
    }
}

fn edit_error(error: EditError) -> ControlError {
    ControlError::Edit(error)
}

fn user_edit(result: Result<(), EditError>) -> Result<(), ControlError> {
    match result {
        Ok(()) | Err(EditError::LimitExceeded { .. }) => Ok(()),
        Err(error) => Err(edit_error(error)),
    }
}

fn single_line_separator(c: char) -> bool {
    matches!(c, '\r' | '\n' | '\t' | '\u{85}' | '\u{2028}' | '\u{2029}')
}

fn normalize_editor_text(text: &str, single_line: bool) -> Result<Cow<'_, str>, EditError> {
    let maximum = TextLimits::default().max_bytes;
    if single_line && text.chars().any(single_line_separator) {
        // Check the normalized byte size before allocating a copy of a large paste.
        let bytes: usize = text
            .chars()
            .filter(|&c| !single_line_separator(c))
            .map(char::len_utf8)
            .sum();
        if bytes > maximum {
            return Err(EditError::LimitExceeded {
                kind: TextLimit::Bytes,
                maximum,
            });
        }
        Ok(Cow::Owned(
            text.chars()
                .filter(|&c| !single_line_separator(c))
                .collect(),
        ))
    } else {
        TextLimits::default().validate(text)?;
        Ok(Cow::Borrowed(text))
    }
}

fn horizontal_caret_scroll(previous: f32, caret: Rect, viewport: Rect) -> f32 {
    // RTL trailing whitespace can hang left of the line's intrinsic width.
    // The offset must therefore be signed: a negative value scrolls it right.
    previous
        .max(caret.x + caret.width - viewport.x - viewport.width)
        .min(caret.x - viewport.x)
}

fn clamp_horizontal_editor_scroll(
    requested: f32,
    layout: &PreparedText,
    viewport: Rect,
    applied: f32,
) -> f32 {
    let extent = layout.horizontal_extent();
    let minimum = (extent.start + applied - viewport.x).min(0.0);
    let maximum = (extent.end + applied + 1.0 - viewport.x - viewport.width).max(0.0);
    requested.clamp(minimum, maximum)
}

fn fill_clipped(scene: &mut Scene, bounds: Rect, clip: Rect, color: Color) {
    if let Some(bounds) = bounds.intersection(clip) {
        scene.fill(bounds, color);
    }
}
fn append_clipped(target: &mut Scene, source: &Scene, clip: Rect) {
    for command in source.commands() {
        match *command {
            rust_desktop_ui_core::DrawCommand::Rectangle(index) => {
                if let Some(rect) = source.rectangles.get(index)
                    && let Some(bounds) = rect.bounds.intersection(clip)
                {
                    target.fill_rect(bounds, rect.color, source.rule_edge(index));
                }
            }
            rust_desktop_ui_core::DrawCommand::Text(index) => {
                if let Some(run) = source.texts.get(index)
                    && let Some(effective) = run.clip.intersection(clip)
                {
                    let mut run = run.clone();
                    run.clip = effective;
                    let _ = target.styled_text(run, source.text_spans(index).to_vec());
                }
            }
            rust_desktop_ui_core::DrawCommand::RoundedRectangle(index) => {
                if let Some(rounded) = source.rounded_rectangles.get(index)
                    && let Some(effective) = rounded.clip.intersection(clip)
                {
                    if let Some(width) = rounded.stroke_width {
                        target.rounded_stroke(
                            rounded.bounds,
                            effective,
                            rounded.radius,
                            width,
                            rounded.color,
                        );
                    } else {
                        target.rounded_surface(
                            rounded.bounds,
                            effective,
                            rounded.radius,
                            rounded.color,
                            source.surface_shadow(index),
                        );
                    }
                }
            }
            rust_desktop_ui_core::DrawCommand::Ellipse(index) => {
                if let Some(item) = source.ellipses.get(index)
                    && let Some(effective) = item.clip.intersection(clip)
                {
                    target.ellipse(item.bounds, effective, item.stroke_width, item.color);
                }
            }
            rust_desktop_ui_core::DrawCommand::StrokePath(index) => {
                if let Some(path) = source.stroke_paths.get(index)
                    && let Some(effective) = path.clip.intersection(clip)
                {
                    target.stroke_path(&path.segments, effective, path.width, path.color);
                }
            }
            rust_desktop_ui_core::DrawCommand::FillPath(index) => {
                if let Some(path) = source.fill_paths.get(index)
                    && let Some(effective) = path.clip.intersection(clip)
                {
                    let mut path = path.clone();
                    path.clip = effective;
                    let _ = target.fill_path(path);
                }
            }
            rust_desktop_ui_core::DrawCommand::Image(index) => {
                if let Some(image) = source.images.get(index)
                    && let Some(effective) = image.clip.intersection(clip)
                {
                    let mut image = image.clone();
                    image.clip = effective;
                    target.image(image);
                }
            }
        }
    }
}
fn draw_border(scene: &mut Scene, bounds: Rect, clip: Rect, border: Border) {
    let w = border
        .width
        .min(bounds.width * 0.5)
        .min(bounds.height * 0.5);
    for rect in [
        Rect::new(bounds.x, bounds.y, bounds.width, w),
        Rect::new(bounds.x, bounds.y + bounds.height - w, bounds.width, w),
        Rect::new(
            bounds.x,
            bounds.y + w,
            w,
            (bounds.height - 2.0 * w).max(0.0),
        ),
        Rect::new(
            bounds.x + bounds.width - w,
            bounds.y + w,
            w,
            (bounds.height - 2.0 * w).max(0.0),
        ),
    ] {
        fill_clipped(scene, rect, clip, border.color);
    }
}

#[cfg(test)]
mod scrolling_tests {
    use super::*;

    #[test]
    fn hanging_rtl_caret_scrolls_into_view_without_font_dependent_metrics() {
        let viewport = Rect::new(20.0, 13.0, 176.0, 26.0);
        let mut offset = 0.0;
        // Includes macOS and Linux trailing-space geometry, followed by
        // navigation right and back to the hanging space.
        for x in [16.110_352, 16.359_985, 1220.0, 1200.0, 16.110_352] {
            let caret = Rect::new(x, 16.5, 1.0, 17.0);
            offset = horizontal_caret_scroll(offset, caret, viewport);
            let visible_x = caret.x - offset;
            assert!(visible_x >= viewport.x);
            assert!(visible_x + caret.width <= viewport.x + viewport.width);
            assert_eq!(horizontal_caret_scroll(offset, caret, viewport), offset);
        }
        assert!(offset < 0.0);
    }
}
