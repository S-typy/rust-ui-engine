//! Mount compiled elements without attaching application-specific behavior.
use rust_desktop_ui_controls::{
    ButtonAppearance, ButtonIcon, ButtonStyle, Controls, EditBoxAppearance, EditBoxStyle,
    EditorSettings, EditorValidation, IconStyle, IconSymbol, MenuEntry, MenuItem, RadioGroupId,
    Role, SeparatorSettings, SplitButton, SurfaceKind, TextStyle, TextTone,
};
use rust_desktop_ui_core::{Axis, Color, Edges, LayoutKind, LayoutStyle, Length, WidgetId};
use rust_desktop_ui_xaml::{ButtonStyleDefinition, ElementDefinition, ElementKind, Orientation};
use std::collections::{HashMap, HashSet};
#[path = "view_badge.rs"]
mod badge;
#[path = "view_barcode.rs"]
mod barcode;
#[path = "view_bindings.rs"]
mod bindings;
#[path = "view_breadcrumb.rs"]
mod breadcrumb;
#[path = "view_color.rs"]
mod color;
#[path = "view_data_form.rs"]
mod data_form;
#[path = "view_extras.rs"]
mod extras;
#[path = "view_font.rs"]
mod font;
#[path = "view_forms.rs"]
mod forms;
#[path = "view_gallery.rs"]
mod gallery;
#[path = "view_gauge.rs"]
mod gauge;
#[path = "view_grid.rs"]
mod grid;
#[path = "view_navigation.rs"]
mod navigation;
#[path = "view_notifications.rs"]
mod notifications;
#[path = "view_property_grid.rs"]
mod property_grid;
#[path = "view_query_builder.rs"]
mod query_builder;
#[cfg(test)]
#[path = "rating_adapter_tests.rs"]
mod rating_tests;
#[path = "view_status.rs"]
mod status;
#[path = "view_templates.rs"]
mod templates;
#[path = "view_tiles.rs"]
mod tiles;
#[path = "view_tree.rs"]
mod tree;
#[path = "view_wizard.rs"]
mod wizard;

#[derive(Default)]
pub(crate) struct MountedView {
    pub(crate) data_forms: HashMap<WidgetId, rust_desktop_ui_controls::DataForm>,
    pub(crate) property_grids: HashMap<WidgetId, rust_desktop_ui_controls::PropertyGrid>,
    property_editors: rust_desktop_ui_controls::PropertyCellEditors,
    presentations: HashMap<WidgetId, templates::Presentation>,
    presentation_context: Option<templates::PresentationContext>,
    presentation_owner_contexts: HashMap<WidgetId, String>,
    presentation_revision: u64,
    pub(crate) ribbon: Option<crate::view_ribbon::MountedRibbon>,
    pub(crate) names: HashMap<String, WidgetId>,
    pub(crate) automation_names: HashMap<WidgetId, String>,
    pub(crate) editors: Vec<WidgetId>,
    pub(crate) checks: Vec<WidgetId>,
    pub(crate) toggles: Vec<WidgetId>,
    pub(crate) radios: Vec<WidgetId>,
    pub(crate) commands: Vec<String>,
    pub(crate) roles: HashMap<WidgetId, Role>,
    pub(crate) splits: HashMap<WidgetId, SplitButton>,
    pub(crate) bindings: Option<rust_desktop_ui_controls::ControlBindings>,
    pending_bindings: Vec<bindings::PendingBindings>,
    pending_popups: Vec<extras::PendingPopup>,
    initial_popups: Vec<rust_desktop_ui_controls::Flyout>,
    decorations: Vec<forms::BorderSurface>,
    scrolls: Vec<forms::ScrollLayout>,
    automatic_heights: Vec<forms::AutomaticHeight>,
    radio_groups: HashMap<RadioGroupKey<WidgetId>, RadioGroupId>,
}

#[derive(Eq, Hash, PartialEq)]
enum RadioGroupKey<Parent> {
    Named(String),
    Parent(Parent),
}

impl MountedView {
    pub(crate) fn mount(
        ui: &mut Controls,
        parent: WidgetId,
        element: &ElementDefinition,
    ) -> Result<Self, String> {
        Self::mount_with_context(
            ui,
            parent,
            element,
            std::rc::Rc::new(std::cell::RefCell::new(
                rust_desktop_ui_controls::BindingContext::new(
                    rust_desktop_ui_controls::DataValue::Object(Default::default()),
                )
                .map_err(err)?,
            )),
        )
    }

    pub(crate) fn mount_with_context(
        ui: &mut Controls,
        parent: WidgetId,
        element: &ElementDefinition,
        context: std::rc::Rc<std::cell::RefCell<rust_desktop_ui_controls::BindingContext>>,
    ) -> Result<Self, String> {
        Self::mount_with_converters(
            ui,
            parent,
            element,
            context,
            std::rc::Rc::new(std::cell::RefCell::new(
                rust_desktop_ui_controls::BindingConverterRegistry::default(),
            )),
        )
    }

    pub(crate) fn mount_with_converters(
        ui: &mut Controls,
        parent: WidgetId,
        element: &ElementDefinition,
        context: std::rc::Rc<std::cell::RefCell<rust_desktop_ui_controls::BindingContext>>,
        converters: std::rc::Rc<
            std::cell::RefCell<rust_desktop_ui_controls::BindingConverterRegistry>,
        >,
    ) -> Result<Self, String> {
        Self::mount_with_registries(ui, parent, element, context, converters, Default::default())
    }
    pub(crate) fn mount_with_registries(
        ui: &mut Controls,
        parent: WidgetId,
        element: &ElementDefinition,
        context: std::rc::Rc<std::cell::RefCell<rust_desktop_ui_controls::BindingContext>>,
        converters: std::rc::Rc<
            std::cell::RefCell<rust_desktop_ui_controls::BindingConverterRegistry>,
        >,
        property_editors: rust_desktop_ui_controls::PropertyCellEditors,
    ) -> Result<Self, String> {
        let available_width = ui.runtime.bounds(parent).map_or(0.0, |bounds| {
            let padding = ui.runtime.tree().node(parent).unwrap().props.style.padding;
            (bounds.width - padding.left - padding.right).max(0.0)
        });
        validate_tree(ui, element)?;
        validate_ribbon_width(ui, element, available_width)?;
        let before: HashSet<_> = ui.runtime.tree().live_ids().into_iter().collect();
        let focus_before = ui.runtime.focused();
        let motion_before = ui.reduced_motion();
        let result = (|| {
            let mut view = Self {
                property_editors,
                ..Default::default()
            };
            let content =
                view.mount_element(ui, parent, element, Axis::Vertical, available_width, "")?;
            if element.common.height.is_none()
                && !element.common.bindings.contains_key("Height")
                && !matches!(&element.kind, ElementKind::GroupBox(group) if group.is_collapsible)
                && element.common.vertical_alignment == rust_desktop_ui_xaml::Alignment::Stretch
                && (matches!(&element.kind, ElementKind::PropertyGrid(grid) if grid.scrollable)
                    || matches!(
                        element.kind,
                        ElementKind::Grid(_)
                            | ElementKind::Overlay(_)
                            | ElementKind::SplitContainer(_)
                            | ElementKind::GridControl(_)
                            | ElementKind::Border(_)
                            | ElementKind::GroupBox(_)
                            | ElementKind::TabbedGroup(_)
                            | ElementKind::NavigationPane(_)
                            | ElementKind::Wizard(_)
                            | ElementKind::ScrollViewer(_)
                            | ElementKind::DockPanel(_)
                    ))
            {
                let mut style = ui.runtime.tree().node(content).unwrap().props.style.clone();
                style.height = Length::Percent(1.0);
                ui.runtime
                    .apply(rust_desktop_ui_core::Mutation::SetStyle {
                        node: content,
                        style,
                    })
                    .map_err(err)?;
            }
            view.initialize_popups(ui)?;
            view.initialize_bindings(ui, context.clone(), converters.clone())?;
            view.initialize_templates(ui, context, converters)?;
            Ok(view)
        })();
        if result.is_err() {
            let added_roots: Vec<_> = ui
                .runtime
                .tree()
                .live_ids()
                .into_iter()
                .filter(|id| {
                    !before.contains(id)
                        && ui
                            .runtime
                            .tree()
                            .parent(*id)
                            .is_none_or(|parent| before.contains(&parent))
                })
                .map(rust_desktop_ui_core::Mutation::Remove)
                .collect();
            ui.runtime
                .apply(rust_desktop_ui_core::Mutation::Batch(added_roots))
                .map_err(err)?;
            ui.set_reduced_motion(motion_before);
            if ui.runtime.focused() != focus_before {
                ui.runtime
                    .apply(rust_desktop_ui_core::Mutation::Focus(focus_before))
                    .map_err(err)?;
            }
            // Flush removal sidecars through the normal lifecycle without
            // modifying any surviving retained document or user property.
            ui.update(
                ui.runtime
                    .bounds(ui.root())
                    .map_or(rust_desktop_ui_core::Size::new(0.0, 0.0), |bounds| {
                        rust_desktop_ui_core::Size::new(bounds.width, bounds.height)
                    }),
            )
            .map_err(err)?;
        }
        result
    }

    pub(crate) fn find_name(&self, name: &str) -> Option<WidgetId> {
        self.names.get(name).copied()
    }

    fn mount_element(
        &mut self,
        ui: &mut Controls,
        parent: WidgetId,
        element: &ElementDefinition,
        parent_axis: Axis,
        available_width: f32,
        inherited_context: &str,
    ) -> Result<WidgetId, String> {
        let common = &element.common;
        let context = bindings::context_path(inherited_context, common.data_context.as_deref());
        let width = match (common.width, &element.kind) {
            (Some(width), _) => Length::Px(width),
            (None, ElementKind::Image(image)) if common.bindings.contains_key("Width") => {
                Length::Px(
                    ui.image_resource_size(&image.source)
                        .map_or(32.0, |size| size.width),
                )
            }
            (None, ElementKind::Image(_) | ElementKind::Barcode(_)) => Length::Auto,
            (None, ElementKind::Icon(_)) => Length::Px(16.0),
            (None, ElementKind::Separator(separator))
                if separator.orientation == Orientation::Vertical =>
            {
                Length::Auto
            }
            (None, _) if parent_axis == Axis::Horizontal => Length::Px(desired_width(ui, element)?),
            (None, _) => Length::Auto,
        };
        let height = common.height.map_or_else(
            || match &element.kind {
                ElementKind::StackPanel(_)
                | ElementKind::Grid(_)
                | ElementKind::Border(_)
                | ElementKind::GroupBox(_)
                | ElementKind::Expander(_)
                | ElementKind::TabbedGroup(_)
                | ElementKind::ScrollViewer(_)
                | ElementKind::WrapPanel(_)
                | ElementKind::DockPanel(_)
                | ElementKind::DockWorkspace(_)
                | ElementKind::NavigationPane(_)
                | ElementKind::Wizard(_)
                | ElementKind::Ribbon(_) => Length::Auto,
                ElementKind::StepProgress(_) => Length::Px(76.0),
                ElementKind::StatusBar(_) => Length::Px(ui.theme().tokens().control_height - 4.0),
                ElementKind::RibbonStatusBar(_) => Length::Px(ui.theme().tokens().control_height),
                ElementKind::StatusBarItem(_) => Length::Auto,
                ElementKind::ProgressBar(_) | ElementKind::BusyIndicator(_) => Length::Px(16.0),
                ElementKind::Slider(slider) => {
                    Length::Px(if slider.orientation == Orientation::Horizontal {
                        ui.theme().tokens().control_height
                    } else {
                        160.0
                    })
                }
                ElementKind::RangeSlider(range) => {
                    Length::Px(if range.slider.orientation == Orientation::Horizontal {
                        ui.theme().tokens().control_height
                    } else {
                        160.0
                    })
                }
                ElementKind::ToolBar(_) => Length::Px(ui.theme().tokens().control_height + 8.0),
                ElementKind::MenuBar(_) => Length::Px(ui.theme().tokens().control_height),
                ElementKind::FilterBuilder(_) | ElementKind::ExpressionBuilder(_) => {
                    Length::Px(480.0)
                }
                ElementKind::NotificationCenter(_) => Length::Px(0.0),
                ElementKind::LoadingOverlay(_) => Length::Px(240.0),
                ElementKind::Popup(_) => Length::Px(0.0),
                ElementKind::Overlay(_)
                | ElementKind::SplitContainer(_)
                | ElementKind::RadioGroup(_) => Length::Auto,
                ElementKind::ZoomControl(_) => Length::Px(ui.theme().tokens().control_height - 8.0),
                ElementKind::Gallery(_) => Length::Auto,
                ElementKind::TileCollection(_) => Length::Auto,
                ElementKind::ListBox(_) => Length::Px(160.0),
                ElementKind::Calendar(_) => Length::Px(300.0),
                ElementKind::Gauge(_) => Length::Auto,
                ElementKind::Barcode(_) => Length::Auto,
                ElementKind::ImageEditor(_)
                    if ui
                        .runtime
                        .tree()
                        .node(parent)
                        .is_some_and(|node| matches!(node.props.style.kind, LayoutKind::Grid)) =>
                {
                    Length::Auto
                }
                ElementKind::ImageEditor(_) => Length::Px(420.0),
                ElementKind::Rating(rating) => Length::Px(rating.glyph_size + 8.0),
                ElementKind::GridControl(_)
                | ElementKind::DataForm(_)
                | ElementKind::PropertyGrid(_)
                | ElementKind::FontPicker(_)
                | ElementKind::Breadcrumb(_)
                | ElementKind::TreeView(_)
                | ElementKind::TreeGrid(_) => Length::Auto,
                ElementKind::TextBox(_)
                | ElementKind::MemoEdit(_)
                | ElementKind::SearchBox(_)
                | ElementKind::ColorEdit(_)
                | ElementKind::BrushEdit(_)
                | ElementKind::PasswordBox(_)
                | ElementKind::NumericEdit(_)
                | ElementKind::MaskEdit(_)
                | ElementKind::DateTimeEdit(_)
                | ElementKind::DateRangeEdit(_)
                | ElementKind::ComboBox(_)
                | ElementKind::LookupEdit(_)
                | ElementKind::ButtonEdit(_)
                | ElementKind::SpinBox(_)
                | ElementKind::DateEdit(_)
                | ElementKind::TimeEdit(_)
                | ElementKind::Button(_)
                | ElementKind::ToggleButton(_)
                | ElementKind::DropDownButton(_)
                | ElementKind::SplitButton(_) => Length::Px(ui.theme().tokens().control_height),
                ElementKind::CheckBox(_) | ElementKind::Switch(_) | ElementKind::RadioButton(_) => {
                    Length::Px(ui.theme().tokens().control_height - 4.0)
                }
                ElementKind::TextBlock(_) => Length::Px(24.0),
                ElementKind::Icon(_) => Length::Px(16.0),
                ElementKind::Image(image) if common.bindings.contains_key("Height") => Length::Px(
                    ui.image_resource_size(&image.source)
                        .map_or(32.0, |size| size.height),
                ),
                ElementKind::Image(_) => Length::Auto,
                ElementKind::Separator(separator) => match separator.orientation {
                    Orientation::Horizontal => Length::Auto,
                    Orientation::Vertical if parent_axis == Axis::Horizontal => Length::Auto,
                    Orientation::Vertical => Length::Px(16.0),
                },
            },
            Length::Px,
        );
        let style = LayoutStyle {
            width,
            height,
            margin: edges(common.margin),
            flex_shrink: 0.0,
            min_size: rust_desktop_ui_core::Size::new(common.min_width, common.min_height),
            max_size: rust_desktop_ui_core::Size::new(
                common.max_width.unwrap_or(f32::INFINITY),
                common.max_height.unwrap_or(f32::INFINITY),
            ),
            horizontal_alignment: Some(forms::alignment(common.horizontal_alignment)),
            vertical_alignment: Some(forms::alignment(common.vertical_alignment)),
            grid_row: rust_desktop_ui_core::GridPlacement {
                start: Some(common.grid_row + 1),
                span: common.grid_row_span,
            },
            grid_column: rust_desktop_ui_core::GridPlacement {
                start: Some(common.grid_column + 1),
                span: common.grid_column_span,
            },
            ..Default::default()
        };
        let id = match &element.kind {
            ElementKind::Overlay(_)
            | ElementKind::SplitContainer(_)
            | ElementKind::Slider(_)
            | ElementKind::RangeSlider(_)
            | ElementKind::Switch(_)
            | ElementKind::RadioGroup(_)
            | ElementKind::ToolBar(_)
            | ElementKind::MenuBar(_)
            | ElementKind::Popup(_)
            | ElementKind::BusyIndicator(_) => {
                self.mount_extra(ui, parent, element, style, available_width, &context)?
            }
            ElementKind::GridControl(definition) => self.mount_grid_control(
                ui,
                parent,
                definition,
                style,
                common.bindings.contains_key("Height"),
            )?,
            ElementKind::Gauge(value) => gauge::mount(
                ui,
                parent,
                value,
                common.bindings.contains_key("Value"),
                style,
            )?,
            ElementKind::Barcode(value) => ui
                .barcode(
                    parent,
                    barcode::initial(value, common.bindings.contains_key("Value")),
                    barcode::settings(value),
                    style,
                )
                .map_err(err)?,
            ElementKind::ImageEditor(value) => {
                let bitmap = value
                    .source
                    .as_ref()
                    .map(|name| {
                        ui.image_resource_asset(name)
                            .map(|a| a.bitmap().clone())
                            .map_err(err)
                    })
                    .transpose()?;
                if value.viewer {
                    ui.image_viewer(parent, bitmap, style)
                } else {
                    ui.image_editor(
                        parent,
                        bitmap,
                        rust_desktop_ui_controls::ImageEditorSettings {
                            read_only: value.is_read_only,
                            ..Default::default()
                        },
                        style,
                    )
                }
                .map_err(err)?
                .container
            }
            ElementKind::Rating(rating) => ui
                .rating(
                    parent,
                    common.name.as_deref().unwrap_or("Rating"),
                    rust_desktop_ui_controls::RatingSettings {
                        value: rating
                            .value
                            .or_else(|| (!rating.allow_empty).then_some(0.0)),
                        maximum: rating.maximum,
                        step: rating.step,
                        allow_empty: rating.allow_empty,
                        read_only: rating.is_read_only,
                        glyph_size: rating.glyph_size,
                        spacing: rating.spacing,
                    },
                    style,
                )
                .map_err(err)?,
            ElementKind::Gallery(value) => self.mount_gallery(
                ui,
                parent,
                value,
                style,
                common
                    .automation_name
                    .as_deref()
                    .or(common.name.as_deref())
                    .unwrap_or("Образцы"),
            )?,
            ElementKind::NavigationPane(_) => {
                self.mount_navigation(ui, parent, element, style, available_width, &context)?
            }
            ElementKind::Wizard(_) => {
                self.mount_wizard(ui, parent, element, style, available_width, &context)?
            }
            ElementKind::StepProgress(definition) => self.mount_step_progress(
                ui,
                parent,
                definition,
                element
                    .common
                    .automation_name
                    .as_deref()
                    .or(element.common.name.as_deref())
                    .unwrap_or("Этапы"),
                style,
            )?,
            ElementKind::Breadcrumb(definition) => self.mount_breadcrumb(
                ui,
                parent,
                definition,
                style,
                common
                    .automation_name
                    .as_deref()
                    .or(common.name.as_deref())
                    .unwrap_or("Location"),
            )?,
            ElementKind::TileCollection(value) => self.mount_tiles(
                ui,
                parent,
                value,
                style,
                common
                    .automation_name
                    .as_deref()
                    .or(common.name.as_deref())
                    .unwrap_or("Плитки"),
            )?,
            ElementKind::FilterBuilder(v) => {
                self.mount_query_builder(ui, parent, v, false, style)?
            }
            ElementKind::ExpressionBuilder(v) => {
                self.mount_query_builder(ui, parent, v, true, style)?
            }
            ElementKind::NotificationCenter(value) => {
                ui.notification_center(
                    parent,
                    rust_desktop_ui_controls::NotificationCenterSettings {
                        width: value.card_width,
                        max_visible: value.max_visible,
                    },
                    style,
                )
                .map_err(err)?
                .container
            }
            ElementKind::LoadingOverlay(_) => {
                self.mount_loading(ui, parent, element, style, available_width, &context)?
            }
            ElementKind::ColorEdit(definition) | ElementKind::BrushEdit(definition) => self
                .mount_color(
                    ui,
                    parent,
                    definition,
                    matches!(element.kind, ElementKind::BrushEdit(_)),
                    style,
                    common.name.as_deref().unwrap_or("Цвет или кисть"),
                )?,
            ElementKind::FontPicker(definition) => self.mount_font(
                ui,
                parent,
                definition,
                style,
                common.name.as_deref().unwrap_or("Font"),
            )?,
            ElementKind::PropertyGrid(definition) => {
                self.mount_property_grid(ui, parent, definition, style, available_width, &context)?
            }
            ElementKind::DataForm(definition) => {
                self.mount_data_form(ui, parent, definition, style)?
            }
            ElementKind::TreeView(definition) | ElementKind::TreeGrid(definition) => self
                .mount_tree(
                    ui,
                    parent,
                    definition,
                    matches!(element.kind, ElementKind::TreeGrid(_)),
                    style,
                    common.bindings.contains_key("Height"),
                )?,
            ElementKind::StatusBar(_)
            | ElementKind::RibbonStatusBar(_)
            | ElementKind::StatusBarItem(_)
            | ElementKind::ProgressBar(_)
            | ElementKind::ZoomControl(_) => {
                self.mount_status_element(ui, parent, element, style, available_width, &context)?
            }
            ElementKind::ListBox(_)
            | ElementKind::MemoEdit(_)
            | ElementKind::SearchBox(_)
            | ElementKind::PasswordBox(_)
            | ElementKind::NumericEdit(_)
            | ElementKind::MaskEdit(_)
            | ElementKind::DateTimeEdit(_)
            | ElementKind::DateRangeEdit(_)
            | ElementKind::Calendar(_)
            | ElementKind::ComboBox(_)
            | ElementKind::LookupEdit(_)
            | ElementKind::ButtonEdit(_)
            | ElementKind::SpinBox(_)
            | ElementKind::DateEdit(_)
            | ElementKind::TimeEdit(_)
            | ElementKind::Grid(_)
            | ElementKind::Border(_)
            | ElementKind::GroupBox(_)
            | ElementKind::Expander(_)
            | ElementKind::TabbedGroup(_)
            | ElementKind::ScrollViewer(_)
            | ElementKind::WrapPanel(_)
            | ElementKind::DockPanel(_) => {
                self.mount_form_element(ui, parent, element, style, available_width, &context)?
            }
            ElementKind::DockWorkspace(_) => {
                return Err("DockWorkspace requires the docking window coordinator".into());
            }
            ElementKind::Ribbon(definition) => {
                let mut ribbon = crate::view_ribbon::build_ribbon(ui, definition)?;
                crate::view_ribbon::configure_customization(ui, &mut ribbon, definition)?;
                let initial_width = resolved_width(ui, element, parent_axis, available_width)?;
                ribbon.preflight(ui, initial_width).map_err(err)?;
                let wrapper = ui
                    .transparent_panel(
                        parent,
                        LayoutStyle {
                            kind: LayoutKind::Stack(Axis::Vertical),
                            ..style
                        },
                    )
                    .map_err(err)?;
                ribbon
                    .mount_with_width(ui, wrapper, initial_width)
                    .map_err(err)?;
                for slot in definition
                    .tabs
                    .iter()
                    .flat_map(|tab| &tab.groups)
                    .flat_map(|group| &group.contents)
                {
                    let host = ribbon
                        .content_host(&slot.id)
                        .ok_or("Missing retained Ribbon content host")?;
                    self.mount_element(
                        ui,
                        host,
                        &slot.content,
                        Axis::Vertical,
                        slot.width,
                        &context,
                    )?;
                }
                if let Some(backstage) = &definition.backstage {
                    for page in &backstage.items {
                        if let rust_desktop_ui_xaml::RibbonBackstageItemDefinition::Page {
                            id,
                            content,
                            ..
                        } = page
                        {
                            let host = ribbon
                                .backstage_page_host(id)
                                .ok_or("Missing retained Backstage page host")?;
                            self.mount_element(
                                ui,
                                host,
                                content,
                                Axis::Vertical,
                                initial_width,
                                &context,
                            )?;
                        }
                    }
                }
                self.commands
                    .extend(crate::view_ribbon::commands(definition));
                self.ribbon = Some(crate::view_ribbon::MountedRibbon { wrapper, ribbon });
                wrapper
            }
            ElementKind::DropDownButton(menu) | ElementKind::SplitButton(menu) => {
                let entries = menu_entries(&menu.items, &mut self.commands);
                let button = &menu.button;
                if let Some(command) = &button.command {
                    self.commands.push(command.clone());
                }
                if matches!(element.kind, ElementKind::SplitButton(_)) {
                    let parts = if entries.is_empty() {
                        ui.split_button_content(
                            parent,
                            &button.content,
                            button.command.as_deref().map(Into::into),
                            style,
                        )
                    } else {
                        ui.split_button(
                            parent,
                            &button.content,
                            button.command.as_deref().map(Into::into),
                            &entries,
                            style,
                        )
                    }
                    .map_err(err)?;
                    for part in [parts.primary, parts.dropdown] {
                        ui.set_button_style(part, button_style(&button.style))
                            .map_err(err)?;
                        if let Some(tip) = &common.tool_tip {
                            ui.set_tooltip(part, tip).map_err(err)?;
                        }
                    }
                    ui.set_button_icon(
                        parts.primary,
                        button_icon(button.icon, button.icon_size, button.icon_spacing),
                    )
                    .map_err(err)?;
                    if let Some(name) = &common.automation_name {
                        self.automation_names.insert(parts.primary, name.clone());
                    }
                    let id = parts.container;
                    self.splits.insert(id, parts);
                    id
                } else {
                    let id = if entries.is_empty() {
                        ui.button(parent, &button.content, None, style)
                    } else {
                        ui.dropdown_button(parent, &button.content, &entries, style)
                    }
                    .map_err(err)?;
                    ui.set_button_style(id, button_style(&button.style))
                        .map_err(err)?;
                    ui.set_button_icon(
                        id,
                        button_icon(button.icon, button.icon_size, button.icon_spacing),
                    )
                    .map_err(err)?;
                    id
                }
            }
            ElementKind::StackPanel(panel) => {
                let width = resolved_width(ui, element, parent_axis, available_width)?;
                let child_width = (width - panel.padding[0] - panel.padding[2]).max(0.0);
                let axis = axis(panel.orientation);
                let id = ui
                    .transparent_panel(
                        parent,
                        LayoutStyle {
                            kind: LayoutKind::Stack(axis),
                            gap: panel.spacing,
                            padding: edges(panel.padding),
                            ..style
                        },
                    )
                    .map_err(err)?;
                ui.set_surface(id, surface_kind(panel.surface))
                    .map_err(err)?;
                for child in &panel.children {
                    self.mount_element(ui, id, child, axis, child_width, &context)?;
                }
                id
            }
            ElementKind::TextBlock(text) => {
                let id = ui.label(parent, &text.text, style).map_err(err)?;
                ui.set_label_inset(id, 0.).map_err(err)?;
                ui.set_text_style(id, text_style(text)).map_err(err)?;
                extras::configure_text(ui, id, text)?;
                ui.set_text_auto_height(id, common.height.is_none())
                    .map_err(err)?;
                id
            }
            ElementKind::Image(image) => {
                let settings = image_settings(image);
                ui.image_from_resource(
                    parent,
                    image.source.clone(),
                    settings,
                    style,
                    common.automation_name.clone().unwrap_or_default(),
                )
                .map_err(err)?
            }
            ElementKind::Icon(icon) => {
                let id = ui
                    .icon(parent, icon_symbol(icon.symbol), style)
                    .map_err(err)?;
                ui.set_icon_style(
                    id,
                    IconStyle {
                        foreground: icon.foreground.map(color),
                        ..Default::default()
                    },
                )
                .map_err(err)?;
                if let Some(name) = &common.automation_name {
                    ui.set_label(id, name).map_err(err)?;
                }
                id
            }
            ElementKind::Separator(separator) => ui
                .separator(
                    parent,
                    SeparatorSettings {
                        orientation: axis(separator.orientation),
                        thickness: separator.thickness,
                        foreground: separator.foreground.map(color),
                    },
                    style,
                )
                .map_err(err)?,
            ElementKind::Button(button) => {
                let command = button.command.as_ref().map(|name| name.as_str().into());
                if let Some(command) = &command
                    && !ui.commands().contains(command)
                {
                    return Err(format!("Unregistered XAML command '{}'", command.0));
                }
                if let Some(command) = &button.command {
                    self.commands.push(command.clone());
                }
                let id = ui
                    .button(parent, &button.content, command, style)
                    .map_err(err)?;
                ui.set_button_style(id, button_style(&button.style))
                    .map_err(err)?;
                ui.set_button_icon(
                    id,
                    button_icon(button.icon, button.icon_size, button.icon_spacing),
                )
                .map_err(err)?;
                id
            }
            ElementKind::ToggleButton(button) => {
                let command = button.command.as_ref().map(|name| name.as_str().into());
                // Registration owns shared state; markup only initializes a standalone toggle.
                let checked = if let Some(command) = &command {
                    ui.commands().checked(command).ok_or_else(|| {
                        format!(
                            "ToggleButton command '{}' requires a registered checked state",
                            command.0
                        )
                    })?
                } else {
                    button.is_checked
                };
                if let Some(command) = &button.command {
                    self.commands.push(command.clone());
                }
                let id = ui
                    .toggle(parent, &button.content, command, checked, style)
                    .map_err(err)?;
                ui.set_button_style(id, button_style(&button.style))
                    .map_err(err)?;
                ui.set_button_icon(
                    id,
                    button_icon(button.icon, button.icon_size, button.icon_spacing),
                )
                .map_err(err)?;
                ui.set_three_state(id, button.is_three_state).map_err(err)?;
                if button.is_indeterminate {
                    ui.set_check_state(id, rust_desktop_ui_controls::CheckState::Indeterminate)
                        .map_err(err)?;
                }
                self.toggles.push(id);
                id
            }
            ElementKind::CheckBox(check) => {
                let id = ui
                    .checkbox(parent, &check.content, check.is_checked, style)
                    .map_err(err)?;
                ui.set_button_style(id, button_style(&check.style))
                    .map_err(err)?;
                ui.set_three_state(id, check.is_three_state).map_err(err)?;
                if check.is_indeterminate {
                    ui.set_check_state(id, rust_desktop_ui_controls::CheckState::Indeterminate)
                        .map_err(err)?;
                }
                self.checks.push(id);
                id
            }
            ElementKind::RadioButton(radio) => {
                let key = radio
                    .group_name
                    .as_ref()
                    .map_or(RadioGroupKey::Parent(parent), |name| {
                        RadioGroupKey::Named(name.clone())
                    });
                let group = *self
                    .radio_groups
                    .entry(key)
                    .or_insert_with(|| ui.radio_group());
                let id = ui
                    .radio_button(parent, &radio.content, group, radio.is_checked, style)
                    .map_err(err)?;
                ui.set_button_style(id, button_style(&radio.style))
                    .map_err(err)?;
                self.radios.push(id);
                id
            }
            ElementKind::TextBox(field) => {
                let id = ui
                    .edit_box(
                        parent,
                        common.automation_name.as_deref().unwrap_or("Text"),
                        &field.text,
                        style,
                    )
                    .map_err(err)?;
                ui.set_editor_settings(
                    id,
                    EditorSettings {
                        is_read_only: field.is_read_only,
                        max_length: field.max_length,
                        placeholder: field.placeholder.clone(),
                        commit_on_focus_lost: field.commit_on_lost_focus,
                    },
                )
                .map_err(err)?;
                ui.set_editor_validation(
                    id,
                    EditorValidation {
                        is_required: field.is_required,
                        message: field.validation_message.clone(),
                    },
                )
                .map_err(err)?;
                ui.set_edit_box_style(
                    id,
                    EditBoxStyle {
                        font_size: field.font_size,
                        padding: field.padding.map(edges),
                        corner_radius: field.corner_radius,
                        border_width: field.border_thickness,
                        normal: EditBoxAppearance {
                            background: field.background.map(color),
                            foreground: field.foreground.map(color),
                            placeholder: field.placeholder_foreground.map(color),
                            border: field.border_brush.map(color),
                            accent: field.focus_brush.map(color),
                            selection: field.selection_brush.map(color),
                        },
                        invalid: EditBoxAppearance {
                            border: field.validation_brush.map(color),
                            accent: field.validation_brush.map(color),
                            ..Default::default()
                        },
                        ..Default::default()
                    },
                )
                .map_err(err)?;
                self.editors.push(id);
                id
            }
        };
        if common.width.is_none()
            && parent_axis == Axis::Vertical
            && common.horizontal_alignment == rust_desktop_ui_xaml::Alignment::Stretch
            && match &element.kind {
                ElementKind::ProgressBar(_) | ElementKind::BusyIndicator(_) => true,
                ElementKind::Slider(slider) => slider.orientation == Orientation::Horizontal,
                ElementKind::RangeSlider(range) => {
                    range.slider.orientation == Orientation::Horizontal
                }
                _ => false,
            }
        {
            // Rust builders provide a useful standalone default. A XAML form
            // instead retains Auto stretch so layout also accounts for margins.
            let mut style = ui.runtime.tree().node(id).unwrap().props.style.clone();
            style.width = Length::Auto;
            ui.runtime
                .apply(rust_desktop_ui_core::Mutation::SetStyle { node: id, style })
                .map_err(err)?;
        }
        if common.height.is_none() && !common.bindings.contains_key("Height") {
            self.record_automatic_height(ui, id, &element.kind);
        }
        ui.set_enabled(id, common.is_enabled).map_err(err)?;
        if common.visibility != rust_desktop_ui_xaml::Visibility::Visible {
            let mut props = ui.runtime.tree().node(id).unwrap().props.clone();
            props.visible = false;
            props.collapsed = common.visibility == rust_desktop_ui_xaml::Visibility::Collapsed;
            ui.runtime
                .apply(rust_desktop_ui_core::Mutation::SetProps { node: id, props })
                .map_err(err)?;
        }
        if let Some(tip) = &common.tool_tip
            && !matches!(element.kind, ElementKind::SplitButton(_))
        {
            ui.set_tooltip(id, tip).map_err(err)?;
        }
        extras::apply_common_extras(ui, id, element)?;
        badge::apply(ui, id, &element.common)?;
        self.roles.insert(
            id,
            match &element.kind {
                ElementKind::StackPanel(_)
                | ElementKind::Grid(_)
                | ElementKind::Border(_)
                | ElementKind::WrapPanel(_)
                | ElementKind::DockPanel(_) => Role::Panel,
                ElementKind::ScrollViewer(_) => Role::ScrollView,
                ElementKind::ListBox(_)
                | ElementKind::TileCollection(_)
                | ElementKind::Gallery(_) => Role::ListBox,
                ElementKind::GridControl(_) => Role::Grid,
                ElementKind::TreeGrid(_) => Role::Grid,
                ElementKind::TreeView(_) => Role::Tree,
                ElementKind::Gauge(_) => Role::Meter,
                ElementKind::Barcode(_) => Role::Image,
                ElementKind::ImageEditor(_) => Role::Group,
                ElementKind::Rating(_) => Role::Rating,
                ElementKind::DataForm(_)
                | ElementKind::PropertyGrid(_)
                | ElementKind::FontPicker(_)
                | ElementKind::Breadcrumb(_)
                | ElementKind::ColorEdit(_)
                | ElementKind::BrushEdit(_)
                | ElementKind::FilterBuilder(_)
                | ElementKind::ExpressionBuilder(_)
                | ElementKind::NotificationCenter(_)
                | ElementKind::LoadingOverlay(_)
                | ElementKind::NavigationPane(_)
                | ElementKind::Wizard(_)
                | ElementKind::StepProgress(_) => Role::Group,
                ElementKind::ComboBox(_) | ElementKind::LookupEdit(_) => Role::ComboBox,
                ElementKind::ButtonEdit(_)
                | ElementKind::NumericEdit(_)
                | ElementKind::DateTimeEdit(_)
                | ElementKind::DateRangeEdit(_)
                | ElementKind::Calendar(_)
                | ElementKind::SpinBox(_)
                | ElementKind::DateEdit(_)
                | ElementKind::TimeEdit(_) => Role::Group,
                ElementKind::GroupBox(_) | ElementKind::Expander(_) => Role::Group,
                ElementKind::TabbedGroup(_) => Role::Group,
                ElementKind::StatusBar(_) | ElementKind::RibbonStatusBar(_) => Role::StatusBar,
                ElementKind::StatusBarItem(_) => Role::Group,
                ElementKind::ProgressBar(_) => Role::ProgressBar,
                ElementKind::ZoomControl(_) => Role::Slider,
                ElementKind::DockWorkspace(_) => Role::Panel,
                ElementKind::Ribbon(_) => Role::Group,
                ElementKind::TextBox(_) | ElementKind::MaskEdit(_) => Role::TextBox,
                ElementKind::MemoEdit(_) => Role::Button,
                ElementKind::SearchBox(_) => Role::Group,
                ElementKind::PasswordBox(_) => Role::PasswordBox,
                ElementKind::TextBlock(_) => Role::Label,
                ElementKind::Button(_) => {
                    if common.is_link {
                        Role::Link
                    } else {
                        Role::Button
                    }
                }
                ElementKind::ToggleButton(_) => Role::ToggleButton,
                ElementKind::DropDownButton(_) => Role::Button,
                ElementKind::SplitButton(_) => Role::Group,
                ElementKind::CheckBox(_) => Role::CheckBox,
                ElementKind::Switch(_) => Role::Switch,
                ElementKind::Slider(_) => Role::Slider,
                ElementKind::RangeSlider(_) => Role::RangeSlider,
                ElementKind::ToolBar(_) => Role::ToolBar,
                ElementKind::MenuBar(_) => Role::MenuBar,
                ElementKind::BusyIndicator(_) => Role::ProgressBar,
                ElementKind::Overlay(_) | ElementKind::SplitContainer(_) => Role::Panel,
                ElementKind::Popup(_) | ElementKind::RadioGroup(_) => Role::Group,
                ElementKind::RadioButton(_) => Role::RadioButton,
                ElementKind::Icon(_) | ElementKind::Image(_) => Role::Image,
                ElementKind::Separator(_) => Role::Separator,
            },
        );
        if let Some(name) = &common.name
            && self.names.insert(name.clone(), id).is_some()
        {
            return Err(format!("Duplicate XAML name '{name}'"));
        }
        if let Some(name) = &common.automation_name {
            self.automation_names.insert(id, name.clone());
            if matches!(
                element.kind,
                ElementKind::GroupBox(_) | ElementKind::Expander(_) | ElementKind::TabbedGroup(_)
            ) {
                // The retained header is an internal part and inherits the
                // group's accessible name independently of the XAML name map.
                ui.set_automation_name(id, name).map_err(err)?;
            }
        }
        self.presentation_owner_contexts.insert(id, context.clone());
        if let Some(template) = &common.control_template {
            self.mount_control_presentation(ui, id, template, available_width, &context)?;
        }
        self.record_bindings(id, element, context);
        Ok(id)
    }
}

// The layout engine does not measure leaf text. Horizontal Auto uses a desired
// width measured at mount; vertical Auto continues to stretch with the parent.
fn desired_width(ui: &mut Controls, element: &ElementDefinition) -> Result<f32, String> {
    if let Some(width) = element.common.width {
        return Ok(width);
    }
    match &element.kind {
        ElementKind::StatusBar(_) | ElementKind::RibbonStatusBar(_) => {
            let mut width = 24.0;
            for child in element.children() {
                width +=
                    desired_width(ui, child)? + child.common.margin[0] + child.common.margin[2];
            }
            Ok(width)
        }
        ElementKind::StatusBarItem(item) => item.child.as_deref().map_or(Ok(0.0), |child| {
            Ok(desired_width(ui, child)? + child.common.margin[0] + child.common.margin[2])
        }),
        ElementKind::ProgressBar(_) | ElementKind::BusyIndicator(_) => Ok(120.0),
        ElementKind::Slider(slider) => Ok(if slider.orientation == Orientation::Horizontal {
            160.0
        } else {
            ui.theme().tokens().control_height
        }),
        ElementKind::RangeSlider(range) => {
            Ok(if range.slider.orientation == Orientation::Horizontal {
                160.0
            } else {
                ui.theme().tokens().control_height
            })
        }
        ElementKind::RadioGroup(_) => Ok(240.0),
        ElementKind::Popup(_) => Ok(0.0),
        ElementKind::ToolBar(_) | ElementKind::MenuBar(_) | ElementKind::SplitContainer(_) => {
            extras::container_desired_width(ui, element)
        }
        ElementKind::ZoomControl(_) => Ok(220.0),
        ElementKind::GridControl(_)
        | ElementKind::DataForm(_)
        | ElementKind::PropertyGrid(_)
        | ElementKind::TreeGrid(_) => Ok(560.0),
        ElementKind::FilterBuilder(_) | ElementKind::ExpressionBuilder(_) => Ok(800.0),
        ElementKind::NotificationCenter(_) => Ok(0.0),
        ElementKind::LoadingOverlay(_) => Ok(400.0),
        ElementKind::TreeView(_) => Ok(320.0),
        ElementKind::Gauge(_) => Ok(300.0),
        ElementKind::Barcode(value) => {
            barcode::width(value, element.common.bindings.contains_key("Value"))
        }
        ElementKind::ImageEditor(_) => Ok(640.0),
        ElementKind::Rating(r) => Ok(f32::from(r.maximum) * r.glyph_size
            + f32::from(r.maximum.saturating_sub(1)) * r.spacing
            + 64.0),
        ElementKind::Gallery(_) => Ok(360.0),
        ElementKind::TileCollection(_) => Ok(640.0),
        ElementKind::FontPicker(_) => Ok(176.0),
        ElementKind::NavigationPane(_) => Ok(640.0),
        ElementKind::Wizard(_) | ElementKind::StepProgress(_) => Ok(640.0),
        ElementKind::Breadcrumb(_) => Ok(520.0),
        ElementKind::DockWorkspace(_) => {
            Err("DockWorkspace requires the docking window coordinator".into())
        }
        ElementKind::Ribbon(_) => Ok(640.0),
        ElementKind::DropDownButton(menu) | ElementKind::SplitButton(menu) => {
            let button = &menu.button;
            let arrow = if matches!(element.kind, ElementKind::SplitButton(_)) {
                32.0
            } else {
                20.0
            };
            Ok(button_content_width(
                ui,
                &button.content,
                &button.style,
                button.icon,
                button.icon_size,
                button.icon_spacing,
            )? + arrow)
        }
        ElementKind::TextBox(_)
        | ElementKind::MemoEdit(_)
        | ElementKind::SearchBox(_)
        | ElementKind::PasswordBox(_)
        | ElementKind::NumericEdit(_)
        | ElementKind::ColorEdit(_)
        | ElementKind::BrushEdit(_)
        | ElementKind::MaskEdit(_)
        | ElementKind::DateTimeEdit(_)
        | ElementKind::DateRangeEdit(_)
        | ElementKind::ListBox(_)
        | ElementKind::ComboBox(_)
        | ElementKind::LookupEdit(_)
        | ElementKind::ButtonEdit(_)
        | ElementKind::SpinBox(_)
        | ElementKind::DateEdit(_)
        | ElementKind::TimeEdit(_) => Ok(240.0),
        ElementKind::Calendar(_) => Ok(320.0),
        ElementKind::GroupBox(group) => group_desired_width(
            ui,
            &forms::group_settings(group),
            group.child.as_deref(),
            group.is_collapsible,
        ),
        ElementKind::Expander(group) => group_desired_width(
            ui,
            &forms::expander_settings(group),
            group.child.as_deref(),
            true,
        ),
        ElementKind::TabbedGroup(group) => {
            let mut content_width = 0.0_f32;
            let mut header_width = 0.0_f32;
            for tab in &group.tabs {
                if let Some(child) = tab.child.as_deref() {
                    content_width = content_width.max(
                        desired_width(ui, child)? + child.common.margin[0] + child.common.margin[2],
                    );
                }
                header_width += ui
                    .measure_styled_text(
                        &single_line_caption(&tab.header),
                        16384.0,
                        TextStyle {
                            wrap: false,
                            font_weight: Some(600),
                            ..Default::default()
                        },
                    )
                    .map_err(err)?
                    .width
                    + 32.0
                    + if tab.header_icon.is_some() { 24.0 } else { 0.0 };
            }
            Ok(header_width.max(content_width + group.padding[0] + group.padding[2]))
        }
        ElementKind::Grid(_)
        | ElementKind::Overlay(_)
        | ElementKind::Border(_)
        | ElementKind::ScrollViewer(_)
        | ElementKind::DockPanel(_) => {
            let mut width = 0.0_f32;
            for child in element.children() {
                width = width.max(desired_width(ui, child)?);
            }
            Ok(width)
        }
        ElementKind::TextBlock(text) => extras::text_desired_width(ui, text),
        ElementKind::Button(button) => button_content_width(
            ui,
            &button.content,
            &button.style,
            button.icon,
            button.icon_size,
            button.icon_spacing,
        ),
        ElementKind::ToggleButton(button) => button_content_width(
            ui,
            &button.content,
            &button.style,
            button.icon,
            button.icon_size,
            button.icon_spacing,
        ),
        ElementKind::CheckBox(check) | ElementKind::Switch(check) => {
            button_width(ui, &check.content, &check.style, true)
        }
        ElementKind::RadioButton(radio) => button_width(ui, &radio.content, &radio.style, true),
        ElementKind::Icon(_) => Ok(16.0),
        ElementKind::Image(image) => Ok(ui
            .image_resource_size(&image.source)
            .map_or(32.0, |s| s.width)),
        ElementKind::Separator(separator) => {
            Ok(if separator.orientation == Orientation::Vertical {
                separator.thickness
            } else {
                16.0
            })
        }
        ElementKind::StackPanel(panel) | ElementKind::WrapPanel(panel) => {
            let mut widths = Vec::with_capacity(panel.children.len());
            for child in &panel.children {
                widths.push(
                    desired_width(ui, child)? + child.common.margin[0] + child.common.margin[2],
                );
            }
            let children = match panel.orientation {
                Orientation::Horizontal => {
                    widths.iter().sum::<f32>()
                        + panel.spacing * widths.len().saturating_sub(1) as f32
                }
                Orientation::Vertical => widths.into_iter().fold(0.0_f32, f32::max),
            };
            Ok((children + panel.padding[0] + panel.padding[2]).max(0.0))
        }
    }
}

fn single_line_caption(value: &str) -> String {
    value
        .chars()
        .map(|c| {
            if matches!(c, '\r' | '\n' | '\t' | '\u{85}' | '\u{2028}' | '\u{2029}') {
                ' '
            } else {
                c
            }
        })
        .collect()
}

fn group_desired_width(
    ui: &mut Controls,
    settings: &rust_desktop_ui_controls::GroupSettings,
    child: Option<&ElementDefinition>,
    expander: bool,
) -> Result<f32, String> {
    let header_width = if settings.show_header {
        ui.measure_styled_text(
            &single_line_caption(&settings.header),
            16384.0,
            TextStyle {
                font_weight: Some(
                    if settings.header_style == rust_desktop_ui_controls::GroupHeaderStyle::Light {
                        500
                    } else {
                        600
                    },
                ),
                wrap: false,
                ..Default::default()
            },
        )
        .map_err(err)?
        .width
            + if expander { 64.0 } else { 32.0 }
            + if settings.header_icon.is_some() {
                24.0
            } else {
                0.0
            }
    } else {
        0.0
    };
    let child_width = child
        .map(|child| {
            desired_width(ui, child)
                .map(|width| width + child.common.margin[0] + child.common.margin[2])
        })
        .transpose()?
        .unwrap_or(0.0);
    Ok(header_width.max(child_width + settings.padding.left + settings.padding.right))
}

// Match the width assigned by mount_element. Auto stretches vertically, while
// horizontal children retain their measured desired width (flex_shrink = 0).
fn resolved_width(
    ui: &mut Controls,
    element: &ElementDefinition,
    parent_axis: Axis,
    available_width: f32,
) -> Result<f32, String> {
    if let Some(width) = element.common.width {
        Ok(width)
    } else if parent_axis == Axis::Horizontal {
        desired_width(ui, element)
    } else {
        Ok((available_width - element.common.margin[0] - element.common.margin[2]).max(0.0))
    }
}

fn validate_ribbon_width(
    ui: &mut Controls,
    root: &ElementDefinition,
    available_width: f32,
) -> Result<(), String> {
    // Structural validation runs first, before recursive desired-width
    // measurement can inspect any manually constructed descendant tree.
    let mut pending = vec![(root, Axis::Vertical, available_width)];
    while let Some((element, parent_axis, available_width)) = pending.pop() {
        match &element.kind {
            ElementKind::Ribbon(definition) => {
                let width = resolved_width(ui, element, parent_axis, available_width)?;
                let mut ribbon = crate::view_ribbon::build_ribbon(ui, definition)?;
                crate::view_ribbon::configure_customization(ui, &mut ribbon, definition)?;
                ribbon.preflight(ui, width).map_err(err)?;
            }
            ElementKind::StackPanel(panel) => {
                let width = resolved_width(ui, element, parent_axis, available_width)?;
                let child_width = (width - panel.padding[0] - panel.padding[2]).max(0.0);
                let axis = axis(panel.orientation);
                pending.extend(
                    panel
                        .children
                        .iter()
                        .map(|child| (child, axis, child_width)),
                );
            }
            ElementKind::GroupBox(group) => {
                let width = resolved_width(ui, element, parent_axis, available_width)?;
                pending.extend(group.child.as_deref().map(|child| {
                    (
                        child,
                        Axis::Vertical,
                        (width - group.padding[0] - group.padding[2]).max(0.0),
                    )
                }));
            }
            ElementKind::Expander(group) => {
                let width = resolved_width(ui, element, parent_axis, available_width)?;
                pending.extend(group.child.as_deref().map(|child| {
                    (
                        child,
                        Axis::Vertical,
                        (width - group.padding[0] - group.padding[2]).max(0.0),
                    )
                }));
            }
            ElementKind::TabbedGroup(group) => {
                let width = resolved_width(ui, element, parent_axis, available_width)?;
                pending.extend(
                    group
                        .tabs
                        .iter()
                        .filter_map(|tab| tab.child.as_deref())
                        .map(|child| {
                            (
                                child,
                                Axis::Vertical,
                                (width - group.padding[0] - group.padding[2]).max(0.0),
                            )
                        }),
                );
            }
            _ => pending.extend(
                element
                    .children()
                    .into_iter()
                    .map(|child| (child, Axis::Vertical, available_width)),
            ),
        }
    }
    Ok(())
}

fn validate_tree(ui: &mut Controls, root: &ElementDefinition) -> Result<(), String> {
    rust_desktop_ui_xaml::validate_status_bars(root)?;
    rust_desktop_ui_xaml::validate_popup_links(root)?;
    let mut pending = vec![(root, 1, 0)];
    let mut names = HashSet::new();
    let mut checked_radio_groups = HashSet::new();
    let mut count = 0;
    let mut has_ribbon = false;
    while let Some((element, depth, parent)) = pending.pop() {
        count += 1;
        if count > rust_desktop_ui_xaml::MAX_ELEMENTS
            || depth > rust_desktop_ui_xaml::MAX_ELEMENT_DEPTH
        {
            return Err("XAML content exceeds the element count or depth limit".into());
        }
        if let Some(name) = &element.common.name
            && !names.insert(name)
        {
            return Err(format!("Duplicate XAML name '{name}'"));
        }
        if element
            .common
            .tool_tip
            .as_ref()
            .is_some_and(|tip| tip.len() > rust_desktop_ui_xaml::MAX_TOOLTIP_BYTES)
        {
            return Err("ToolTip exceeds the 4096-byte UTF-8 limit".into());
        }
        bindings::validate_definitions(element)?;
        rust_desktop_ui_xaml::validate_badge(&element.common)?;
        rust_desktop_ui_xaml::validate_selection_presentation(&element.kind, &element.common)?;
        if let Some(template) = &element.common.control_template {
            rust_desktop_ui_xaml::validate_control_template(template)?;
            let compatible = matches!(
                (&element.kind, template.target),
                (
                    ElementKind::Button(_),
                    rust_desktop_ui_xaml::ControlTemplateTarget::Button
                ) | (
                    ElementKind::ToggleButton(_),
                    rust_desktop_ui_xaml::ControlTemplateTarget::ToggleButton
                )
            );
            if !compatible {
                return Err("ControlTemplate target does not match its behavioral owner".into());
            }
        }
        rust_desktop_ui_xaml::validate_additional_element(&element.kind)?;
        extras::validate_extra(ui, element)?;
        match &element.kind {
            ElementKind::MemoEdit(definition) => {
                rust_desktop_ui_xaml::validate_memo_edit(definition)?
            }
            ElementKind::SearchBox(definition) => {
                rust_desktop_ui_xaml::validate_search_box(definition, &element.common)?
            }
            ElementKind::PasswordBox(definition) => {
                rust_desktop_ui_xaml::validate_password_box(definition)?;
                rust_desktop_ui_xaml::validate_password_bindings(&element.common)?;
            }
            ElementKind::MaskEdit(definition) => {
                rust_desktop_ui_xaml::validate_mask_edit(
                    definition,
                    element.common.bindings.contains_key("Value"),
                )?;
                let settings = forms::mask_settings(definition)?;
                if !element.common.bindings.contains_key("Value") {
                    settings.validate_storage(&definition.value).map_err(err)?;
                }
            }
            ElementKind::NumericEdit(definition) => rust_desktop_ui_xaml::validate_numeric_edit(
                definition,
                element.common.bindings.contains_key("Value"),
            )?,
            ElementKind::DateTimeEdit(definition) => rust_desktop_ui_xaml::validate_date_time_edit(
                definition,
                element.common.bindings.contains_key("Value"),
            )?,
            ElementKind::DateRangeEdit(definition) => {
                rust_desktop_ui_xaml::validate_date_range_edit(
                    definition,
                    element.common.bindings.contains_key("Value"),
                )?
            }
            ElementKind::Calendar(definition) => {
                rust_desktop_ui_xaml::validate_calendar(definition)?
            }
            ElementKind::ButtonEdit(definition) => {
                if definition.buttons.len() > 8 {
                    return Err("ButtonEdit supports at most 8 embedded buttons".into());
                }
                for button in &definition.buttons {
                    rust_desktop_ui_xaml::validate_editor_button(button)?;
                    if ui
                        .commands()
                        .label(&button.command.as_str().into())
                        .is_none()
                    {
                        return Err(format!(
                            "Unknown editor button command '{}'",
                            button.command
                        ));
                    }
                }
            }
            ElementKind::Image(image) => rust_desktop_ui_xaml::validate_image(image)?,
            ElementKind::Gauge(value) => {
                rust_desktop_ui_xaml::validate_gauge(value, &element.common)?;
                gauge::settings(value, element.common.bindings.contains_key("Value"))
                    .validate()
                    .map_err(err)?;
            }
            ElementKind::Barcode(value) => {
                rust_desktop_ui_xaml::validate_barcode(value, &element.common)?;
                barcode::settings(value)
                    .validate_value(barcode::initial(
                        value,
                        element.common.bindings.contains_key("Value"),
                    ))
                    .map_err(err)?;
            }
            ElementKind::ImageEditor(value) => {
                rust_desktop_ui_xaml::validate_image_editor(value, &element.common)?;
                if let Some(source) = &value.source {
                    ui.image_resource_asset(source).map_err(err)?;
                }
            }
            ElementKind::Rating(rating) => {
                rust_desktop_ui_xaml::validate_rating(rating, &element.common)?
            }
            ElementKind::Gallery(value) => {
                rust_desktop_ui_xaml::validate_gallery(value, &element.common)?;
                gallery::model(value)?;
                gallery::settings(value).validate().map_err(err)?;
                count += value.items.len() + value.groups.len();
                if count > rust_desktop_ui_xaml::MAX_ELEMENTS {
                    return Err("Gallery metadata exceeds tree budget".into());
                }
            }
            ElementKind::NavigationPane(value) => {
                rust_desktop_ui_xaml::validate_navigation(value, &element.common)?;
                count += value.sections.len() + value.pages.len();
                if count > rust_desktop_ui_xaml::MAX_ELEMENTS
                    || depth + 3 > rust_desktop_ui_xaml::MAX_ELEMENT_DEPTH
                {
                    return Err("Navigation metadata count/depth exceeded".into());
                }
            }
            ElementKind::Wizard(value) => {
                rust_desktop_ui_xaml::validate_wizard(value, &element.common)?;
                count += value.steps.len();
                if count > rust_desktop_ui_xaml::MAX_ELEMENTS
                    || depth + 2 > rust_desktop_ui_xaml::MAX_ELEMENT_DEPTH
                {
                    return Err("Wizard metadata count/depth exceeded".into());
                }
            }
            ElementKind::StepProgress(value) => {
                rust_desktop_ui_xaml::validate_step_progress(value, &element.common)?;
                count += value.steps.len();
                if count > rust_desktop_ui_xaml::MAX_ELEMENTS
                    || depth + 1 > rust_desktop_ui_xaml::MAX_ELEMENT_DEPTH
                {
                    return Err("Step metadata count/depth exceeded".into());
                }
            }
            ElementKind::Breadcrumb(value) => {
                rust_desktop_ui_xaml::validate_breadcrumb(value, &element.common)?;
                breadcrumb::path(value).validate().map_err(err)?;
            }
            ElementKind::FontPicker(font) => {
                rust_desktop_ui_xaml::validate_font_picker(font, &element.common)?
            }
            ElementKind::TileCollection(value) => {
                rust_desktop_ui_xaml::validate_tiles(value, &element.common)?;
                tiles::model(value)?;
                tiles::settings(value).validate().map_err(err)?;
                count += value.items.len() + value.groups.len();
                if count > rust_desktop_ui_xaml::MAX_ELEMENTS {
                    return Err("Tile metadata exceeds tree budget".into());
                }
                for item in &value.items {
                    if let Some(command) = &item.command
                        && !ui.commands().contains(&command.clone().into())
                    {
                        return Err(format!("Unknown tile command '{command}'"));
                    }
                }
            }
            ElementKind::FilterBuilder(v) | ElementKind::ExpressionBuilder(v) => {
                rust_desktop_ui_xaml::validate_query_builder(v, &element.common)?;
                query_builder::validate(
                    ui,
                    v,
                    matches!(element.kind, ElementKind::ExpressionBuilder(_)),
                )?;
            }
            ElementKind::NotificationCenter(_) | ElementKind::LoadingOverlay(_) => {
                rust_desktop_ui_xaml::validate_notifications(&element.kind, &element.common)?;
            }
            ElementKind::ColorEdit(value) | ElementKind::BrushEdit(value) => {
                rust_desktop_ui_xaml::validate_color_editor(
                    value,
                    matches!(element.kind, ElementKind::BrushEdit(_)),
                    &element.common,
                )?;
            }
            ElementKind::PropertyGrid(value) => {
                property_grid::validate_source(ui, value, &element.common)?;
                count += value.properties.len();
                if count > rust_desktop_ui_xaml::MAX_ELEMENTS
                    || (!value.properties.is_empty()
                        && depth + 2 > rust_desktop_ui_xaml::MAX_ELEMENT_DEPTH)
                {
                    return Err("Property metadata count/depth exceeded".into());
                }
            }
            ElementKind::DataForm(form) => {
                data_form::validate_source(ui, form)?;
                count += form.fields.len();
                if count > rust_desktop_ui_xaml::MAX_ELEMENTS
                    || (!form.fields.is_empty()
                        && depth + 2 > rust_desktop_ui_xaml::MAX_ELEMENT_DEPTH)
                {
                    return Err("DataForm metadata count/depth exceeded".into());
                }
            }
            ElementKind::GridControl(grid) => {
                rust_desktop_ui_xaml::validate_grid_control_bindings(&element.common)?;
                grid::validate_source(ui, grid)?;
                count += grid.columns.len();
                if count > rust_desktop_ui_xaml::MAX_ELEMENTS
                    || (!grid.columns.is_empty()
                        && depth + 1 > rust_desktop_ui_xaml::MAX_ELEMENT_DEPTH)
                {
                    return Err(
                        "GridControl columns exceed the element count or depth limit".into(),
                    );
                }
            }
            ElementKind::TreeView(definition) | ElementKind::TreeGrid(definition) => {
                tree::validate_source(
                    ui,
                    definition,
                    matches!(element.kind, ElementKind::TreeGrid(_)),
                    &element.common,
                )?;
                count += definition.columns.len();
                if count > rust_desktop_ui_xaml::MAX_ELEMENTS
                    || (!definition.columns.is_empty()
                        && depth + 2 > rust_desktop_ui_xaml::MAX_ELEMENT_DEPTH)
                {
                    return Err("Tree metadata count/depth exceeded".into());
                }
            }
            ElementKind::GroupBox(group) => {
                rust_desktop_ui_xaml::validate_group_box(group)?;
                if !group.is_collapsible && element.common.bindings.contains_key("IsExpanded") {
                    return Err("GroupBox IsExpanded binding requires IsCollapsible=True".into());
                }
            }
            ElementKind::Expander(group) => rust_desktop_ui_xaml::validate_expander(group)?,
            ElementKind::TabbedGroup(group) => {
                rust_desktop_ui_xaml::validate_tabbed_group(group)?;
                count += group.tabs.len();
                if count > rust_desktop_ui_xaml::MAX_ELEMENTS
                    || depth + 1 > rust_desktop_ui_xaml::MAX_ELEMENT_DEPTH
                {
                    return Err("XAML tabbed group exceeds the element count or depth limit".into());
                }
            }
            ElementKind::DockWorkspace(_) => {
                return Err("DockWorkspace requires the docking window coordinator".into());
            }
            ElementKind::TextBlock(text) => {
                rust_desktop_ui_xaml::validate_text_block(text)?;
                text_style(text).validate().map_err(err)?;
                if text.text.len() > 1024 * 1024 {
                    return Err("TextBlock text exceeds the one-MiB limit".into());
                }
            }
            ElementKind::Ribbon(definition) => {
                if has_ribbon {
                    return Err("Only one Ribbon is supported per Window".into());
                }
                has_ribbon = true;
                crate::view_ribbon::build_ribbon(ui, definition)?;
                let (nested, ribbon_depth) = crate::view_ribbon::nested_size(definition);
                count += nested;
                if count > rust_desktop_ui_xaml::MAX_ELEMENTS
                    || depth + ribbon_depth - 1 > rust_desktop_ui_xaml::MAX_ELEMENT_DEPTH
                {
                    return Err("XAML Ribbon exceeds the element count or depth limit".into());
                }
            }
            ElementKind::DropDownButton(menu) | ElementKind::SplitButton(menu) => {
                let button = &menu.button;
                validate_menu_button_metrics(&element.common, &button.style)?;
                validate_button_icon(
                    &button.content,
                    button.icon,
                    button.icon_size,
                    button.icon_spacing,
                    element.common.automation_name.as_deref(),
                )?;
                if matches!(element.kind, ElementKind::SplitButton(_)) != button.command.is_some() {
                    return Err(
                        "SplitButton requires Command; DropDownButton forbids Command".into(),
                    );
                }
                if let Some(command) = &button.command {
                    validate_command(ui, command)?;
                }
                if !menu.items.is_empty() {
                    validate_menu(ui, &menu.items, depth, &mut count)?;
                }
            }
            ElementKind::StackPanel(panel) => {
                if panel.children.len() > rust_desktop_ui_xaml::MAX_ELEMENTS {
                    return Err("XAML content exceeds the element count limit".into());
                }
            }
            ElementKind::Button(button) => {
                validate_button_icon(
                    &button.content,
                    button.icon,
                    button.icon_size,
                    button.icon_spacing,
                    element.common.automation_name.as_deref(),
                )?;
                if let Some(command) = &button.command
                    && !ui.commands().contains(&command.as_str().into())
                {
                    return Err(format!("Unregistered XAML command '{command}'"));
                }
            }
            ElementKind::ToggleButton(button) => {
                validate_button_icon(
                    &button.content,
                    button.icon,
                    button.icon_size,
                    button.icon_spacing,
                    element.common.automation_name.as_deref(),
                )?;
                if let Some(command) = &button.command {
                    let id = command.as_str().into();
                    if !ui.commands().contains(&id) {
                        return Err(format!("Unregistered XAML command '{command}'"));
                    }
                    if ui.commands().checked(&id).is_none() {
                        return Err(format!(
                            "ToggleButton command '{command}' requires a registered checked state"
                        ));
                    }
                }
            }
            ElementKind::RadioButton(radio) => {
                if let Some(name) = &radio.group_name {
                    let mut chars = name.chars();
                    if !chars
                        .next()
                        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
                        || !chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
                    {
                        return Err("GroupName must match [A-Za-z_][A-Za-z0-9_]*".into());
                    }
                }
                if radio.is_checked {
                    let group = radio
                        .group_name
                        .as_ref()
                        .map_or(RadioGroupKey::Parent(parent), |name| {
                            RadioGroupKey::Named(name.clone())
                        });
                    if !checked_radio_groups.insert(group) {
                        return Err(
                            "A RadioButton group may have at most one initial IsChecked=True"
                                .into(),
                        );
                    }
                }
            }
            ElementKind::Separator(separator)
                if !separator.thickness.is_finite()
                    || separator.thickness <= 0.0
                    || separator.thickness > 16384.0 =>
            {
                return Err("Separator Thickness must be finite and in (0, 16384]".into());
            }
            _ => {}
        }
        if let ElementKind::Ribbon(ribbon) = &element.kind {
            let contents = ribbon.content_elements();
            let first_host = count - contents.len() + 1;
            pending.extend(
                contents
                    .into_iter()
                    .enumerate()
                    .map(|(index, child)| (child, depth + 4, first_host + index)),
            );
        } else if let ElementKind::Wizard(value) = &element.kind {
            let first_step = count - value.steps.len() + 1;
            pending.extend(
                value
                    .steps
                    .iter()
                    .enumerate()
                    .map(|(index, step)| (step.content.as_ref(), depth + 2, first_step + index)),
            );
        } else if let ElementKind::NavigationPane(value) = &element.kind {
            let first_page = count - value.pages.len() + 1;
            pending.extend(
                value
                    .pages
                    .iter()
                    .enumerate()
                    .map(|(index, page)| (page.content.as_ref(), depth + 3, first_page + index)),
            );
        } else if let ElementKind::TabbedGroup(group) = &element.kind {
            let first_tab = count - group.tabs.len() + 1;
            pending.extend(group.tabs.iter().enumerate().flat_map(|(index, tab)| {
                tab.header_content
                    .as_deref()
                    .into_iter()
                    .chain(tab.child.as_deref())
                    .map(move |child| (child, depth + 2, first_tab + index))
            }));
        } else {
            pending.extend(
                element
                    .children()
                    .into_iter()
                    .map(|child| (child, depth + 1, count)),
            );
        }
    }
    extras::validate_popup_targets(root)?;
    Ok(())
}

fn button_width(
    ui: &mut Controls,
    content: &str,
    style: &ButtonStyleDefinition,
    checkbox: bool,
) -> Result<f32, String> {
    let font_size = style.font_size.unwrap_or(ui.theme().tokens().font_size);
    let padding = style.padding.unwrap_or([8.0, 5.0, 8.0, 5.0]);
    let text = ui
        .measure_text_with_font_size(content, 16384.0, false, font_size)
        .map_err(err)?;
    let extra = if checkbox { 26.0 } else { 0.0 };
    Ok((text.width + padding[0] + padding[2] + extra).max(if checkbox { extra } else { 80.0 }))
}

fn validate_command(ui: &Controls, command: &str) -> Result<(), String> {
    let mut chars = command.chars();
    if !chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        || !chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return Err("Command must match [A-Za-z_][A-Za-z0-9_]*".into());
    }
    if !ui.commands().contains(&command.into()) {
        return Err(format!("Unregistered XAML command '{command}'"));
    }
    Ok(())
}

fn validate_menu_button_metrics(
    common: &rust_desktop_ui_xaml::CommonProperties,
    style: &ButtonStyleDefinition,
) -> Result<(), String> {
    let metric = |value: f32, positive: bool, maximum: f32| {
        value.is_finite() && value <= maximum && if positive { value > 0.0 } else { value >= 0.0 }
    };
    if common
        .width
        .into_iter()
        .chain(common.height)
        .any(|value| !metric(value, true, 16384.0))
        || common
            .margin
            .iter()
            .any(|value| !metric(*value, false, 16384.0))
        || style
            .font_size
            .is_some_and(|value| !metric(value, true, 512.0))
        || style
            .corner_radius
            .into_iter()
            .chain(style.border_thickness)
            .any(|value| !metric(value, false, 16384.0))
        || style.padding.is_some_and(|values| {
            values
                .into_iter()
                .any(|value| !metric(value, false, 16384.0))
        })
    {
        return Err("Menu button metrics must be finite and within the XAML ranges".into());
    }
    Ok(())
}

fn validate_menu(
    ui: &Controls,
    entries: &[rust_desktop_ui_xaml::MenuEntryDefinition],
    owner_depth: usize,
    count: &mut usize,
) -> Result<(), String> {
    use rust_desktop_ui_xaml::{
        MAX_ELEMENT_DEPTH, MAX_ELEMENTS, MAX_MENU_DEPTH, MAX_MENU_TEXT_BYTES, MenuEntryDefinition,
    };
    if entries.is_empty() || entries.len() > MAX_ELEMENTS {
        return Err("Menu requires nonempty bounded items".into());
    }
    let mut pending: Vec<_> = entries.iter().map(|entry| (entry, 1)).collect();
    let mut text_bytes = 0;
    while let Some((entry, depth)) = pending.pop() {
        *count += 1;
        if *count > MAX_ELEMENTS
            || depth > MAX_MENU_DEPTH
            || owner_depth + depth > MAX_ELEMENT_DEPTH
        {
            return Err("Menu exceeds the element count or depth limit".into());
        }
        if let MenuEntryDefinition::Item(item) = entry {
            if item.header.trim().is_empty() || item.command.is_some() != item.items.is_empty() {
                return Err(
                    "MenuItem requires Header and either Command or nonempty submenu, exclusively"
                        .into(),
                );
            }
            text_bytes += item.header.len() + item.command.as_ref().map_or(0, String::len);
            if text_bytes > MAX_MENU_TEXT_BYTES || item.items.len() > MAX_ELEMENTS {
                return Err("Menu exceeds the text or element count limit".into());
            }
            if let Some(command) = &item.command {
                validate_command(ui, command)?;
            }
            pending.extend(item.items.iter().map(|child| (child, depth + 1)));
        }
    }
    Ok(())
}

fn menu_entries(
    entries: &[rust_desktop_ui_xaml::MenuEntryDefinition],
    commands: &mut Vec<String>,
) -> Vec<MenuEntry> {
    entries
        .iter()
        .map(|entry| match entry {
            rust_desktop_ui_xaml::MenuEntryDefinition::Separator => MenuEntry::Separator,
            rust_desktop_ui_xaml::MenuEntryDefinition::Item(item) => {
                if let Some(command) = &item.command {
                    commands.push(command.clone());
                    MenuEntry::Item(
                        MenuItem::new(&item.header, command.as_str()).with_enabled(item.is_enabled),
                    )
                } else {
                    MenuEntry::Submenu {
                        label: item.header.clone(),
                        items: menu_entries(&item.items, commands),
                        enabled: item.is_enabled,
                    }
                }
            }
        })
        .collect()
}

fn button_content_width(
    ui: &mut Controls,
    content: &str,
    style: &ButtonStyleDefinition,
    icon: Option<rust_desktop_ui_xaml::IconSymbol>,
    size: f32,
    spacing: f32,
) -> Result<f32, String> {
    if icon.is_none() {
        return button_width(ui, content, style, false);
    }
    let font_size = style.font_size.unwrap_or(ui.theme().tokens().font_size);
    let padding = style.padding.unwrap_or([8.0, 5.0, 8.0, 5.0]);
    let text = ui
        .measure_text_with_font_size(content, 16384.0, false, font_size)
        .map_err(err)?;
    let gap = if content.is_empty() { 0.0 } else { spacing };
    let minimum = if content.is_empty() { 36.0 } else { 80.0 };
    Ok((text.width + padding[0] + padding[2] + size + gap).max(minimum))
}

fn validate_button_icon(
    content: &str,
    icon: Option<rust_desktop_ui_xaml::IconSymbol>,
    size: f32,
    spacing: f32,
    automation_name: Option<&str>,
) -> Result<(), String> {
    if !size.is_finite() || size <= 0.0 || size > 512.0 {
        return Err("IconSize must be finite and in (0, 512]".into());
    }
    if !spacing.is_finite() || !(0.0..=16384.0).contains(&spacing) {
        return Err("IconSpacing must be finite and in [0, 16384]".into());
    }
    if icon.is_none() && (size != 16.0 || spacing != 8.0) {
        return Err("IconSize and IconSpacing require Icon".into());
    }
    if icon.is_some()
        && content.trim().is_empty()
        && automation_name.is_none_or(|name| name.trim().is_empty())
    {
        return Err("An icon-only button requires a nonempty AutomationName".into());
    }
    Ok(())
}

fn button_icon(
    symbol: Option<rust_desktop_ui_xaml::IconSymbol>,
    size: f32,
    spacing: f32,
) -> Option<ButtonIcon> {
    symbol.map(|symbol| ButtonIcon {
        symbol: icon_symbol(symbol),
        size,
        spacing,
    })
}

pub(crate) fn icon_symbol(symbol: rust_desktop_ui_xaml::IconSymbol) -> IconSymbol {
    match symbol {
        rust_desktop_ui_xaml::IconSymbol::Eye => IconSymbol::Eye,
        rust_desktop_ui_xaml::IconSymbol::Check => IconSymbol::Check,
        rust_desktop_ui_xaml::IconSymbol::Close => IconSymbol::Close,
        rust_desktop_ui_xaml::IconSymbol::Add => IconSymbol::Add,
        rust_desktop_ui_xaml::IconSymbol::Remove => IconSymbol::Remove,
        rust_desktop_ui_xaml::IconSymbol::ChevronDown => IconSymbol::ChevronDown,
        rust_desktop_ui_xaml::IconSymbol::ChevronRight => IconSymbol::ChevronRight,
        rust_desktop_ui_xaml::IconSymbol::ChevronUp => IconSymbol::ChevronUp,
        rust_desktop_ui_xaml::IconSymbol::ChevronLeft => IconSymbol::ChevronLeft,
        rust_desktop_ui_xaml::IconSymbol::Search => IconSymbol::Search,
        rust_desktop_ui_xaml::IconSymbol::Filter => IconSymbol::Filter,
        rust_desktop_ui_xaml::IconSymbol::Calendar => IconSymbol::Calendar,
        rust_desktop_ui_xaml::IconSymbol::Clock => IconSymbol::Clock,
        rust_desktop_ui_xaml::IconSymbol::Calculator => IconSymbol::Calculator,
        rust_desktop_ui_xaml::IconSymbol::MoreHorizontal => IconSymbol::MoreHorizontal,
        rust_desktop_ui_xaml::IconSymbol::Backspace => IconSymbol::Backspace,
        rust_desktop_ui_xaml::IconSymbol::GroupedList => IconSymbol::GroupedList,
        rust_desktop_ui_xaml::IconSymbol::FlatList => IconSymbol::FlatList,
        rust_desktop_ui_xaml::IconSymbol::Save => IconSymbol::Save,
        rust_desktop_ui_xaml::IconSymbol::Pin => IconSymbol::Pin,
        rust_desktop_ui_xaml::IconSymbol::FolderOpen => IconSymbol::FolderOpen,
        rust_desktop_ui_xaml::IconSymbol::Copy => IconSymbol::Copy,
        rust_desktop_ui_xaml::IconSymbol::OpenWindow => IconSymbol::OpenWindow,
        rust_desktop_ui_xaml::IconSymbol::DockWindow => IconSymbol::DockWindow,
        rust_desktop_ui_xaml::IconSymbol::Unpin => IconSymbol::Unpin,
        rust_desktop_ui_xaml::IconSymbol::Edit => IconSymbol::Edit,
        rust_desktop_ui_xaml::IconSymbol::Eraser => IconSymbol::Eraser,
        rust_desktop_ui_xaml::IconSymbol::Sun => IconSymbol::Sun,
        rust_desktop_ui_xaml::IconSymbol::Moon => IconSymbol::Moon,
        rust_desktop_ui_xaml::IconSymbol::Lock => IconSymbol::Lock,
    }
}

fn text_style(text: &rust_desktop_ui_xaml::TextBlockDefinition) -> TextStyle {
    TextStyle {
        font_size: text.font_size,
        font_weight: text.font_weight,
        foreground: text.foreground.map(color),
        tone: match text.tone {
            rust_desktop_ui_xaml::TextToneDefinition::Primary => TextTone::Primary,
            rust_desktop_ui_xaml::TextToneDefinition::Secondary => TextTone::Secondary,
        },
        wrap: text.wrap,
    }
}

fn button_style(style: &ButtonStyleDefinition) -> ButtonStyle {
    ButtonStyle {
        font_size: style.font_size,
        padding: style.padding.map(edges),
        corner_radius: style.corner_radius,
        border_width: style.border_thickness,
        normal: ButtonAppearance {
            background: style.background.map(color),
            foreground: style.foreground.map(color),
            border: style.border_brush.map(color),
            accent: style.focus_brush.map(color),
            ..Default::default()
        },
        ..Default::default()
    }
}

fn axis(orientation: Orientation) -> Axis {
    match orientation {
        Orientation::Vertical => Axis::Vertical,
        Orientation::Horizontal => Axis::Horizontal,
    }
}

pub(crate) fn edges([left, top, right, bottom]: [f32; 4]) -> Edges {
    Edges {
        left,
        top,
        right,
        bottom,
    }
}

fn image_settings(
    image: &rust_desktop_ui_xaml::ImageDefinition,
) -> rust_desktop_ui_controls::ImageSettings {
    use rust_desktop_ui_controls::ImageStretch;
    use rust_desktop_ui_core::ImageSampling;
    use rust_desktop_ui_xaml::{
        ImageSamplingDefinition as Sampling, ImageStretchDefinition as Stretch,
    };
    rust_desktop_ui_controls::ImageSettings {
        stretch: match image.stretch {
            Stretch::None => ImageStretch::None,
            Stretch::Fill => ImageStretch::Fill,
            Stretch::Uniform => ImageStretch::Uniform,
            Stretch::UniformToFill => ImageStretch::UniformToFill,
        },
        sampling: match image.sampling {
            Sampling::Nearest => ImageSampling::Nearest,
            Sampling::Linear => ImageSampling::Linear,
        },
        opacity: image.opacity,
        current_color: image.foreground.map(color),
    }
}

fn surface_kind(kind: rust_desktop_ui_xaml::SurfaceKindDefinition) -> SurfaceKind {
    use rust_desktop_ui_xaml::SurfaceKindDefinition as Surface;
    match kind {
        Surface::Transparent => SurfaceKind::Transparent,
        Surface::Card => SurfaceKind::Card,
        Surface::Content => SurfaceKind::Content,
    }
}

fn color([red, green, blue, alpha]: [u8; 4]) -> Color {
    Color {
        r: f32::from(red) / 255.0,
        g: f32::from(green) / 255.0,
        b: f32::from(blue) / 255.0,
        a: f32::from(alpha) / 255.0,
    }
}

fn err(error: impl std::fmt::Display) -> String {
    error.to_string()
}

#[cfg(test)]
mod docking_rejection_tests {
    use super::*;

    #[test]
    fn ordinary_form_rejects_docking_before_creating_any_nodes() {
        let definition = rust_desktop_ui_xaml::parse(
            r#"<Window xmlns="urn:rust-ui-engine:ui">
                <StackPanel><TextBox/><DockWorkspace><DockGroup><DockPane Id="P">
                    <TextBox/>
                </DockPane></DockGroup></DockWorkspace></StackPanel>
            </Window>"#,
        )
        .unwrap();
        let mut ui = Controls::new(rust_desktop_ui_controls::Theme::FluentLight).unwrap();
        let root = ui.root();
        let original = ui.runtime.tree().preorder();
        let result = MountedView::mount(&mut ui, root, &definition.content);
        assert!(result.err().unwrap().contains("docking window coordinator"));
        assert_eq!(ui.runtime.tree().preorder(), original);
    }
}
