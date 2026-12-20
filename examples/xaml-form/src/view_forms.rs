//! Layout and editor adapters for the compiled form profile.
use super::*;
use rust_desktop_ui_controls::*;
use rust_desktop_ui_core::{Align, GridPlacement, GridTrack, Mutation, Scene, Size};
use rust_desktop_ui_xaml as x;

pub(super) fn numeric_culture(value: x::NumericCultureDefinition) -> UiCulture {
    match value {
        x::NumericCultureDefinition::Russian => UiCulture::Russian,
        x::NumericCultureDefinition::English => UiCulture::English,
        x::NumericCultureDefinition::Arabic => UiCulture::Arabic,
    }
}

pub(super) fn mask_settings(definition: &x::MaskEditDefinition) -> Result<MaskSettings, String> {
    let mut settings = MaskSettings::new(&definition.mask).map_err(err)?;
    settings.culture = numeric_culture(definition.culture);
    settings.placeholder = definition.prompt_char;
    settings.allow_empty = definition.allow_empty;
    settings.validate().map_err(err)?;
    Ok(settings)
}

pub(super) struct BorderSurface {
    id: WidgetId,
    background: Option<Color>,
    border: Option<Color>,
    thickness: f32,
    radius: f32,
}
pub(super) struct ScrollLayout {
    viewport: WidgetId,
    child: WidgetId,
    horizontal: x::ScrollBarVisibility,
    vertical: x::ScrollBarVisibility,
}

pub(super) struct AutomaticHeight {
    id: WidgetId,
    rule: HeightRule,
    applied: f32,
}

enum HeightRule {
    Control(f32),
    List,
}

impl AutomaticHeight {
    fn desired(&self, ui: &Controls) -> f32 {
        match self.rule {
            HeightRule::Control(offset) => ui.theme().tokens().control_height + offset,
            HeightRule::List => {
                let Some(settings) = ui.list_virtualization_settings(self.id) else {
                    return self.applied;
                };
                let row = settings.default_row_height;
                let items = ui.selection_items(self.id).unwrap_or_default();
                // Only inspect the leading page, even for a virtual source.
                let content = items
                    .iter()
                    .take(5)
                    .map(|item| ui.list_item_height(self.id, &item.key).unwrap_or(row))
                    .sum::<f32>();
                content.clamp(row, row * 5.) + 8.
            }
        }
    }
}

pub(super) fn alignment(value: x::Alignment) -> Align {
    match value {
        x::Alignment::Start => Align::Start,
        x::Alignment::Center => Align::Center,
        x::Alignment::End => Align::End,
        x::Alignment::Stretch => Align::Stretch,
    }
}
fn scroll_visibility(value: x::ScrollBarVisibility) -> ScrollBarVisibility {
    match value {
        x::ScrollBarVisibility::Auto => ScrollBarVisibility::Auto,
        x::ScrollBarVisibility::Hidden => ScrollBarVisibility::Hidden,
        x::ScrollBarVisibility::Disabled => ScrollBarVisibility::Disabled,
        x::ScrollBarVisibility::Visible => ScrollBarVisibility::Visible,
    }
}
fn track(value: &x::GridLength) -> GridTrack {
    match value {
        x::GridLength::Auto => GridTrack::Auto,
        x::GridLength::Pixel(v) => GridTrack::Px(*v),
        x::GridLength::Star(v) => GridTrack::Fr(*v),
    }
}
fn group_appearance(appearance: x::GroupBoxAppearanceDefinition) -> GroupAppearance {
    match appearance {
        x::GroupBoxAppearanceDefinition::Card => GroupAppearance::Card,
        x::GroupBoxAppearanceDefinition::Outline => GroupAppearance::Outline,
        x::GroupBoxAppearanceDefinition::Plain => GroupAppearance::Plain,
        x::GroupBoxAppearanceDefinition::Standard => GroupAppearance::Standard,
    }
}
fn group_header_style(style: x::GroupHeaderStyleDefinition) -> GroupHeaderStyle {
    match style {
        x::GroupHeaderStyleDefinition::Normal => GroupHeaderStyle::Normal,
        x::GroupHeaderStyleDefinition::Light => GroupHeaderStyle::Light,
        x::GroupHeaderStyleDefinition::Accent => GroupHeaderStyle::Accent,
    }
}
pub(super) fn group_settings(group: &x::GroupBoxDefinition) -> GroupSettings {
    GroupSettings {
        expand_direction: ExpandDirection::Down,
        header: group.header.clone(),
        appearance: group_appearance(group.appearance),
        padding: edges(group.padding),
        header_style: group_header_style(group.header_style),
        header_icon: group.header_icon.map(icon_symbol),
        show_header: group.show_header,
        corner_radius: group.corner_radius,
        header_foreground: group.header_foreground.map(color),
        header_background: group.header_background.map(color),
    }
}
pub(super) fn expander_settings(group: &x::ExpanderDefinition) -> GroupSettings {
    GroupSettings {
        expand_direction: match group.expand_direction {
            x::ExpandDirectionDefinition::Down => ExpandDirection::Down,
            x::ExpandDirectionDefinition::Up => ExpandDirection::Up,
            x::ExpandDirectionDefinition::Left => ExpandDirection::Left,
            x::ExpandDirectionDefinition::Right => ExpandDirection::Right,
        },
        header: group.header.clone(),
        appearance: group_appearance(group.appearance),
        padding: edges(group.padding),
        header_style: group_header_style(group.header_style),
        header_icon: group.header_icon.map(icon_symbol),
        show_header: group.show_header,
        corner_radius: group.corner_radius,
        header_foreground: group.header_foreground.map(color),
        header_background: group.header_background.map(color),
    }
}
fn group_content_layout(ui: &mut Controls, content: WidgetId) -> Result<(), String> {
    // XAML has one content element. A single grid cell stretches that child
    // inside an explicitly sized group while retaining its intrinsic Auto size.
    let mut style = ui.runtime.tree().node(content).unwrap().props.style.clone();
    style.kind = LayoutKind::Grid;
    style.grid_columns = vec![GridTrack::Fr(1.0)];
    style.grid_rows = vec![GridTrack::Fr(1.0)];
    ui.runtime
        .apply(Mutation::SetStyle {
            node: content,
            style,
        })
        .map_err(err)
}
fn grid_tracks(values: &[x::GridLength]) -> Vec<GridTrack> {
    // XAML Grid has one fill track on an omitted axis. The backend's
    // unconstrained auto-placement mode has different intrinsic sizing.
    if values.is_empty() {
        vec![GridTrack::Fr(1.0)]
    } else {
        values.iter().map(track).collect()
    }
}
fn items(selection: &x::SelectionDefinition) -> Vec<SelectionItem> {
    selection
        .items
        .iter()
        .map(|item| SelectionItem {
            key: item.value.clone(),
            text: item.display.clone(),
            columns: Vec::new(),
            enabled: item.is_enabled,
        })
        .collect()
}

pub(super) fn item_template(root: &ElementDefinition) -> Result<ListItemTemplate, String> {
    x::validate_item_template(root)?;
    fn convert(node: &ElementDefinition) -> ListTemplateNode {
        let c = &node.common;
        let mut layout = LayoutStyle {
            width: c.width.map_or(Length::Auto, Length::Px),
            height: c.height.map_or(Length::Auto, Length::Px),
            min_size: Size::new(c.min_width, c.min_height),
            max_size: Size::new(
                c.max_width.unwrap_or(f32::INFINITY),
                c.max_height.unwrap_or(f32::INFINITY),
            ),
            margin: edges(c.margin),
            horizontal_alignment: c
                .horizontal_alignment_explicit
                .then(|| alignment(c.horizontal_alignment)),
            vertical_alignment: c
                .vertical_alignment_explicit
                .then(|| alignment(c.vertical_alignment)),
            ..Default::default()
        };
        let kind = match &node.kind {
            ElementKind::StackPanel(panel) => {
                layout.padding = edges(panel.padding);
                layout.gap = panel.spacing;
                ListTemplateKind::Stack {
                    orientation: axis(panel.orientation),
                    children: panel.children.iter().map(convert).collect(),
                }
            }
            ElementKind::TextBlock(text) => {
                let source = c.bindings.get("Text").map_or_else(
                    || ListItemTextSource::Literal(text.text.clone()),
                    |binding| match binding.path.as_str() {
                        "Text" => ListItemTextSource::Text,
                        "Key" => ListItemTextSource::Key,
                        column => ListItemTextSource::Column(column[6..].parse().unwrap()),
                    },
                );
                ListTemplateKind::Text {
                    source,
                    style: text_style(text),
                }
            }
            ElementKind::Icon(icon) => ListTemplateKind::Icon {
                symbol: icon_symbol(icon.symbol),
                style: IconStyle {
                    foreground: icon.foreground.map(color),
                    ..Default::default()
                },
            },
            ElementKind::Separator(separator) => ListTemplateKind::Separator(SeparatorSettings {
                orientation: axis(separator.orientation),
                thickness: separator.thickness,
                foreground: separator.foreground.map(color),
            }),
            _ => unreachable!("validated item template"),
        };
        ListTemplateNode { layout, kind }
    }
    let template = ListItemTemplate {
        root: convert(root),
    };
    template.validate().map_err(err)?;
    Ok(template)
}
fn configure_editor(
    ui: &mut Controls,
    parts: &EditorControl,
    field: &x::EditBoxDefinition,
) -> Result<(), String> {
    ui.set_editor_settings(
        parts.editor,
        EditorSettings {
            is_read_only: field.is_read_only,
            max_length: field.max_length,
            placeholder: field.placeholder.clone(),
            commit_on_focus_lost: field.commit_on_lost_focus,
        },
    )
    .map_err(err)?;
    ui.set_editor_validation(
        parts.editor,
        EditorValidation {
            is_required: field.is_required,
            message: field.validation_message.clone(),
        },
    )
    .map_err(err)?;
    if parts.container != parts.editor {
        ui.set_composite_read_only(parts.container, field.is_read_only)
            .map_err(err)?;
    }
    ui.set_edit_box_style(
        parts.editor,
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
    .map_err(err)
}

impl MountedView {
    pub(super) fn record_automatic_height(
        &mut self,
        ui: &Controls,
        id: WidgetId,
        kind: &ElementKind,
    ) {
        if matches!(kind, ElementKind::ListBox(_)) {
            if let Some(Length::Px(applied)) = ui
                .runtime
                .tree()
                .node(id)
                .map(|node| node.props.style.height)
            {
                self.automatic_heights.push(AutomaticHeight {
                    id,
                    rule: HeightRule::List,
                    applied,
                });
            }
            return;
        }
        let offset = match kind {
            ElementKind::TextBox(_)
            | ElementKind::ComboBox(_)
            | ElementKind::LookupEdit(_)
            | ElementKind::ButtonEdit(_)
            | ElementKind::MemoEdit(_)
            | ElementKind::SearchBox(_)
            | ElementKind::PasswordBox(_)
            | ElementKind::NumericEdit(_)
            | ElementKind::MaskEdit(_)
            | ElementKind::DateTimeEdit(_)
            | ElementKind::DateRangeEdit(_)
            | ElementKind::SpinBox(_)
            | ElementKind::DateEdit(_)
            | ElementKind::TimeEdit(_)
            | ElementKind::Button(_)
            | ElementKind::ToggleButton(_)
            | ElementKind::DropDownButton(_)
            | ElementKind::SplitButton(_)
            | ElementKind::MenuBar(_)
            | ElementKind::RibbonStatusBar(_) => 0.0,
            ElementKind::ToolBar(_) => 8.0,
            ElementKind::CheckBox(_) | ElementKind::RadioButton(_) | ElementKind::StatusBar(_) => {
                -4.0
            }
            ElementKind::ZoomControl(_) => -8.0,
            _ => return,
        };
        self.automatic_heights.push(AutomaticHeight {
            id,
            rule: HeightRule::Control(offset),
            applied: ui.theme().tokens().control_height + offset,
        });
    }

    fn sync_automatic_heights(&mut self, ui: &mut Controls) -> Result<bool, String> {
        let mut mutations = Vec::new();
        self.automatic_heights.retain(|entry| {
            let Some(node) = ui.runtime.tree().node(entry.id) else {
                return false;
            };
            // Explicit runtime overrides acquire the axis. Equal values have
            // no observable provenance, matching the Controls builder contract.
            if node.props.style.height != Length::Px(entry.applied) {
                return false;
            }
            let desired = entry.desired(ui);
            if desired != entry.applied {
                let mut style = node.props.style.clone();
                style.height = Length::Px(desired);
                mutations.push(Mutation::SetStyle {
                    node: entry.id,
                    style,
                });
            }
            true
        });
        if mutations.is_empty() {
            return Ok(false);
        }
        ui.runtime.apply_batch(&mutations).map_err(err)?;
        for entry in &mut self.automatic_heights {
            entry.applied = entry.desired(ui);
        }
        Ok(true)
    }
    pub(super) fn mount_form_element(
        &mut self,
        ui: &mut Controls,
        parent: WidgetId,
        element: &ElementDefinition,
        style: LayoutStyle,
        width: f32,
        context: &str,
    ) -> Result<WidgetId, String> {
        let label = element
            .common
            .automation_name
            .as_deref()
            .or(element.common.name.as_deref())
            .unwrap_or("Editor");
        let parts = match &element.kind {
            ElementKind::GroupBox(group) => {
                let width = match style.width {
                    Length::Px(value) => value,
                    _ => (width - element.common.margin[0] - element.common.margin[2]).max(0.0),
                };
                let settings = group_settings(group);
                let parts = if group.is_collapsible {
                    ui.collapsible_group_box(parent, settings, group.is_expanded, style)
                } else {
                    ui.group_box(parent, settings, style)
                }
                .map_err(err)?;
                group_content_layout(ui, parts.content)?;
                if let Some(header) = &group.header_content {
                    self.mount_header_presentation(
                        ui,
                        parts.container,
                        parts.header,
                        header,
                        (width - 62.0).max(0.0),
                        context,
                    )?;
                }
                if let Some(child) = &group.child {
                    self.mount_element(
                        ui,
                        parts.content,
                        child,
                        Axis::Vertical,
                        (width - group.padding[0] - group.padding[2]).max(0.0),
                        context,
                    )?;
                }
                return Ok(parts.container);
            }
            ElementKind::Expander(group) => {
                let width = match style.width {
                    Length::Px(value) => value,
                    _ => (width - element.common.margin[0] - element.common.margin[2]).max(0.0),
                };
                let parts = ui
                    .expander(parent, expander_settings(group), group.is_expanded, style)
                    .map_err(err)?;
                if group.animation_duration_ms > 0 {
                    ui.set_expander_animation(
                        parts.container,
                        Some(ExpanderAnimation {
                            duration: std::time::Duration::from_millis(
                                group.animation_duration_ms as u64,
                            ),
                        }),
                    )
                    .map_err(err)?;
                }
                group_content_layout(ui, parts.content)?;
                if let Some(header) = &group.header_content {
                    self.mount_header_presentation(
                        ui,
                        parts.container,
                        parts.header,
                        header,
                        (width - 62.0).max(0.0),
                        context,
                    )?;
                }
                if let Some(child) = &group.child {
                    self.mount_element(
                        ui,
                        parts.content,
                        child,
                        Axis::Vertical,
                        (width - group.padding[0] - group.padding[2]).max(0.0),
                        context,
                    )?;
                }
                return Ok(parts.container);
            }
            ElementKind::TabbedGroup(group) => {
                let width = match style.width {
                    Length::Px(value) => value,
                    _ => (width - element.common.margin[0] - element.common.margin[2]).max(0.0),
                };
                let parts = ui
                    .tabbed_group(
                        parent,
                        group
                            .tabs
                            .iter()
                            .map(|tab| GroupTab {
                                header: tab.header.clone(),
                                icon: tab.header_icon.map(icon_symbol),
                                enabled: tab.is_enabled,
                            })
                            .collect(),
                        group.selected_index,
                        style,
                    )
                    .map_err(err)?;
                for ((tab, content), header) in
                    group.tabs.iter().zip(parts.contents).zip(parts.headers)
                {
                    if let Some(template) = &tab.header_content {
                        self.mount_tab_header_presentation(
                            ui,
                            header,
                            header,
                            template,
                            (width - 40.0).max(0.0),
                            context,
                        )?;
                    }
                    group_content_layout(ui, content)?;
                    let mut content_style =
                        ui.runtime.tree().node(content).unwrap().props.style.clone();
                    content_style.padding = edges(group.padding);
                    ui.runtime
                        .apply(Mutation::SetStyle {
                            node: content,
                            style: content_style,
                        })
                        .map_err(err)?;
                    if let Some(child) = &tab.child {
                        self.mount_element(
                            ui,
                            content,
                            child,
                            Axis::Vertical,
                            (width - group.padding[0] - group.padding[2]).max(0.0),
                            context,
                        )?;
                    }
                }
                return Ok(parts.container);
            }
            ElementKind::ListBox(selection) => {
                let list = ui
                    .list_box(
                        parent,
                        label,
                        items(selection),
                        SelectionSettings {
                            mode: match selection.selection_mode {
                                x::SelectionMode::Single => SelectionMode::Single,
                                x::SelectionMode::Multiple => SelectionMode::Multiple,
                            },
                            read_only: selection.is_read_only,
                        },
                        style,
                    )
                    .map_err(err)?;
                let keys = selection
                    .selected_value
                    .clone()
                    .map(|v| vec![v])
                    .unwrap_or_else(|| selection.selected_values.clone());
                ui.set_selected_keys(list.container, &keys).map_err(err)?;
                ui.set_list_item_presentation(
                    list.container,
                    match selection.item_presentation {
                        x::ListItemPresentationDefinition::Plain => ListItemPresentation::Plain,
                        x::ListItemPresentationDefinition::CheckBox => {
                            ListItemPresentation::CheckBox
                        }
                        x::ListItemPresentationDefinition::RadioButton => {
                            ListItemPresentation::RadioButton
                        }
                    },
                )
                .map_err(err)?;
                if let Some(template) = &selection.item_template {
                    ui.set_list_item_template(list.container, Some(item_template(template)?))
                        .map_err(err)?;
                }
                return Ok(list.container);
            }
            ElementKind::ComboBox(selection)
            | ElementKind::LookupEdit(x::LookupDefinition { selection, .. }) => {
                let parts = if let ElementKind::LookupEdit(lookup) = &element.kind {
                    ui.lookup_box(
                        parent,
                        label,
                        items(selection),
                        lookup.columns.iter().map(|c| c.header.clone()).collect(),
                        style,
                    )
                } else {
                    ui.combo_box(
                        parent,
                        label,
                        items(selection),
                        ComboBoxSettings {
                            editable: selection.is_editable,
                            read_only: selection.is_read_only,
                        },
                        style,
                    )
                }
                .map_err(err)?;
                if let ElementKind::LookupEdit(lookup) = &element.kind {
                    ui.set_lookup_columns(
                        parts.container,
                        lookup
                            .columns
                            .iter()
                            .map(|column| LookupColumn {
                                header: column.header.clone(),
                                width: Some(column.width),
                            })
                            .collect(),
                    )
                    .map_err(err)?;
                    ui.set_combo_settings(
                        parts.container,
                        ComboBoxSettings {
                            editable: selection.is_editable,
                            read_only: selection.is_read_only,
                        },
                    )
                    .map_err(err)?;
                    ui.set_lookup_search_settings(
                        parts.container,
                        LookupSearchSettings {
                            columns: lookup.search_columns.clone(),
                            mode: match lookup.search_mode {
                                x::LookupSearchModeDefinition::Contains => {
                                    LookupSearchMode::Contains
                                }
                                x::LookupSearchModeDefinition::StartsWith => {
                                    LookupSearchMode::StartsWith
                                }
                            },
                            comparison: match lookup.search_comparison {
                                x::LookupSearchComparisonDefinition::Ordinal => {
                                    LookupSearchComparison::Ordinal
                                }
                                x::LookupSearchComparisonDefinition::UnicodeLowercase => {
                                    LookupSearchComparison::UnicodeLowercase
                                }
                            },
                        },
                    )
                    .map_err(err)?;
                }
                let mut settings = ui.editor_settings(parts.editor).unwrap().clone();
                settings.placeholder.clone_from(&selection.placeholder);
                ui.set_editor_settings(parts.editor, settings)
                    .map_err(err)?;
                ui.set_composite_read_only(parts.container, selection.is_read_only)
                    .map_err(err)?;
                ui.set_combo_selection_settings(
                    parts.container,
                    ComboSelectionSettings {
                        mode: match selection.selection_mode {
                            x::SelectionMode::Single => SelectionMode::Single,
                            x::SelectionMode::Multiple => SelectionMode::Multiple,
                        },
                        presentation: match selection.selection_presentation {
                            x::ComboSelectionPresentationDefinition::Text => {
                                ComboSelectionPresentation::Text
                            }
                            x::ComboSelectionPresentationDefinition::Tokens => {
                                ComboSelectionPresentation::Tokens
                            }
                        },
                        commit_on_focus_lost: selection.commit_on_lost_focus.unwrap_or(true),
                    },
                )
                .map_err(err)?;
                if let Some(template) = &selection.item_template {
                    ui.set_combo_item_template(parts.container, Some(item_template(template)?))
                        .map_err(err)?;
                }
                if let Some(key) = &selection.selected_value {
                    ui.set_selected_keys(parts.container, std::slice::from_ref(key))
                        .map_err(err)?;
                } else if !selection.selected_values.is_empty() {
                    ui.set_selected_keys(parts.container, &selection.selected_values)
                        .map_err(err)?;
                } else if !selection.text.is_empty() {
                    ui.set_editor_value(parts.editor, &selection.text)
                        .map_err(err)?;
                }
                parts
            }
            ElementKind::ButtonEdit(definition) => {
                let buttons = definition
                    .buttons
                    .iter()
                    .map(|b| EditorButton {
                        label: b.content.clone(),
                        icon: b.icon.map(icon_symbol),
                        action: EditorButtonAction::Command(b.command.as_str().into()),
                    })
                    .collect();
                let parts = ui
                    .button_edit(parent, label, &definition.editor.text, buttons, style)
                    .map_err(err)?;
                for (button, definition) in parts.buttons.iter().zip(&definition.buttons) {
                    ui.set_editor_button_settings(
                        *button,
                        EditorButtonSettings {
                            placement: match definition.placement {
                                x::EditorButtonPlacement::Leading => EditorButtonPlacement::Leading,
                                x::EditorButtonPlacement::Trailing => {
                                    EditorButtonPlacement::Trailing
                                }
                            },
                            width: definition.width,
                            visible: definition.is_visible,
                            enabled: definition.is_enabled,
                            enabled_when_read_only: definition.is_enabled_when_read_only,
                            tab_stop: definition.is_tab_stop,
                        },
                    )
                    .map_err(err)?;
                    self.commands.push(definition.command.clone());
                    if let Some(tip) = &definition.tool_tip {
                        ui.set_tooltip(*button, tip).map_err(err)?;
                    }
                    if let Some(template) = &definition.content_template {
                        self.mount_editor_button_presentation(
                            ui,
                            *button,
                            template,
                            definition.width,
                            context,
                        )?;
                    }
                }
                configure_editor(ui, &parts, &definition.editor)?;
                parts
            }
            ElementKind::MemoEdit(definition) => {
                let memo = ui
                    .memo_edit(
                        parent,
                        label,
                        &definition.editor.text,
                        MemoEditSettings {
                            popup_size: Size::new(definition.popup_width, definition.popup_height),
                        },
                        style,
                    )
                    .map_err(err)?;
                let parts = EditorControl {
                    container: memo.container,
                    editor: memo.editor,
                    buttons: Vec::new(),
                };
                configure_editor(ui, &parts, &definition.editor)?;
                parts
            }
            ElementKind::SearchBox(definition) => {
                let search = ui
                    .search_box(
                        parent,
                        label,
                        &definition.editor.text,
                        SearchBoxSettings {
                            min_query_length: definition.min_query_length,
                            max_query_length: definition.editor.max_length.unwrap_or(256),
                            max_suggestions: definition.max_suggestions,
                            history_limit: definition.history_limit,
                            popup_size: Size::new(definition.popup_width, definition.popup_height),
                            choice_policy: match definition.choice_policy {
                                x::SearchChoicePolicyDefinition::FillQuery => {
                                    SearchChoicePolicy::FillQuery
                                }
                                x::SearchChoicePolicyDefinition::FillAndSearch => {
                                    SearchChoicePolicy::FillAndSearch
                                }
                            },
                        },
                        style,
                    )
                    .map_err(err)?;
                configure_editor(
                    ui,
                    &EditorControl {
                        container: search.editor,
                        editor: search.editor,
                        buttons: Vec::new(),
                    },
                    &definition.editor,
                )?;
                EditorControl {
                    container: search.container,
                    editor: search.editor,
                    buttons: vec![search.clear_button, search.search_button],
                }
            }
            ElementKind::PasswordBox(definition) => {
                let id = ui
                    .password_box(
                        parent,
                        label,
                        PasswordBoxSettings {
                            max_length: definition.max_length,
                            is_read_only: definition.is_read_only,
                            allow_paste: definition.allow_paste,
                            allow_reveal: definition.allow_reveal,
                            placeholder: definition.placeholder.clone(),
                            reveal_duration: std::time::Duration::from_millis(
                                definition.reveal_duration_ms.into(),
                            ),
                        },
                        style,
                    )
                    .map_err(err)?;
                let appearance = &definition.style;
                ui.set_password_style(
                    id,
                    EditBoxStyle {
                        font_size: appearance.font_size,
                        padding: appearance.padding.map(edges),
                        corner_radius: appearance.corner_radius,
                        border_width: appearance.border_thickness,
                        normal: EditBoxAppearance {
                            background: appearance.background.map(color),
                            foreground: appearance.foreground.map(color),
                            border: appearance.border_brush.map(color),
                            accent: appearance.focus_brush.map(color),
                            placeholder: definition.placeholder_foreground.map(color),
                            selection: definition.selection_brush.map(color),
                        },
                        ..Default::default()
                    },
                )
                .map_err(err)?;
                // Protected input never enters ordinary editor enumeration,
                // validation sessions, diagnostics or value bindings.
                return Ok(id);
            }
            ElementKind::MaskEdit(definition) => {
                let settings = mask_settings(definition)?;
                let storage =
                    if element.common.bindings.contains_key("Value") && !definition.allow_empty {
                        settings.sample_value().map_err(err)?
                    } else {
                        definition.value.clone()
                    };
                let id = ui
                    .masked_edit(parent, label, &storage, settings, style)
                    .map_err(err)?;
                let parts = EditorControl {
                    container: id,
                    editor: id,
                    buttons: Vec::new(),
                };
                configure_editor(ui, &parts, &definition.editor)?;
                parts
            }
            ElementKind::NumericEdit(definition) => {
                let parse = |value: &str| {
                    value
                        .parse::<rust_desktop_ui_data::DecimalValue>()
                        .map_err(err)
                };
                let settings = NumericEditSettings {
                    minimum: parse(&definition.minimum)?,
                    maximum: parse(&definition.maximum)?,
                    step: parse(&definition.increment)?,
                    precision: definition.precision,
                    trim_trailing_zeros: false,
                    allow_empty: definition.allow_empty,
                    culture: numeric_culture(definition.culture),
                    grouping: definition.use_grouping,
                    calculator: definition.show_calculator,
                };
                let value =
                    if element.common.bindings.contains_key("Value") && !definition.allow_empty {
                        Some(settings.minimum)
                    } else {
                        definition.value.as_deref().map(parse).transpose()?
                    };
                let parts = ui
                    .numeric_edit(parent, label, value, settings, style)
                    .map_err(err)?;
                configure_editor(ui, &parts, &definition.editor)?;
                parts
            }
            ElementKind::SpinBox(definition) => {
                let parts = ui
                    .spin_box(
                        parent,
                        label,
                        if element.common.bindings.contains_key("Value") {
                            definition
                                .value
                                .clamp(definition.minimum, definition.maximum)
                        } else {
                            definition.value
                        },
                        SpinBoxSettings {
                            minimum: definition.minimum,
                            maximum: definition.maximum,
                            step: definition.increment,
                        },
                        style,
                    )
                    .map_err(err)?;
                configure_editor(ui, &parts, &definition.editor)?;
                parts
            }
            ElementKind::DateTimeEdit(definition) => {
                let minimum = definition
                    .minimum
                    .as_deref()
                    .map(DateTimeValue::parse_iso)
                    .transpose()
                    .map_err(err)?;
                let maximum = definition
                    .maximum
                    .as_deref()
                    .map(DateTimeValue::parse_iso)
                    .transpose()
                    .map_err(err)?;
                let value =
                    if element.common.bindings.contains_key("Value") && !definition.allow_empty {
                        Some(minimum.unwrap_or(
                            DateTimeValue::parse_iso("0001-01-01T00:00:00").map_err(err)?,
                        ))
                    } else {
                        definition
                            .value
                            .as_deref()
                            .map(DateTimeValue::parse_iso)
                            .transpose()
                            .map_err(err)?
                    };
                let parts = ui
                    .date_time_edit(
                        parent,
                        label,
                        value,
                        DateTimeEditSettings {
                            minimum,
                            maximum,
                            allow_empty: definition.allow_empty,
                            date_format: if definition.date_format == "yyyy-MM-dd" {
                                DateFormat::Iso
                            } else {
                                DateFormat::Russian
                            },
                            show_seconds: definition.show_seconds,
                            step_seconds: definition.time_step,
                        },
                        style,
                    )
                    .map_err(err)?;
                configure_editor(ui, &parts, &definition.editor)?;
                parts
            }
            ElementKind::DateRangeEdit(definition) => {
                let minimum = definition
                    .minimum
                    .as_deref()
                    .map(DateValue::parse_iso)
                    .transpose()
                    .map_err(err)?;
                let maximum = definition
                    .maximum
                    .as_deref()
                    .map(DateValue::parse_iso)
                    .transpose()
                    .map_err(err)?;
                let value =
                    if element.common.bindings.contains_key("Value") && !definition.allow_empty {
                        let start = minimum.unwrap_or(DateValue::new(1, 1, 1).map_err(err)?);
                        Some(DateRangeValue::new(start, start).map_err(err)?)
                    } else {
                        definition
                            .value
                            .as_deref()
                            .map(DateRangeValue::parse_iso)
                            .transpose()
                            .map_err(err)?
                    };
                let parts = ui
                    .date_range_edit(
                        parent,
                        label,
                        value,
                        DateRangeEditSettings {
                            minimum,
                            maximum,
                            allow_empty: definition.allow_empty,
                            format: if definition.format == "yyyy-MM-dd" {
                                DateFormat::Iso
                            } else {
                                DateFormat::Russian
                            },
                        },
                        style,
                    )
                    .map_err(err)?;
                configure_editor(ui, &parts, &definition.editor)?;
                parts
            }
            ElementKind::Calendar(definition) => {
                let selection = match definition.selection_mode {
                    x::CalendarSelectionMode::Single => CalendarSelection::Single(
                        definition
                            .value
                            .as_deref()
                            .map(DateValue::parse_iso)
                            .transpose()
                            .map_err(err)?,
                    ),
                    x::CalendarSelectionMode::Range => CalendarSelection::Range(
                        definition
                            .value
                            .as_deref()
                            .map(DateRangeValue::parse_iso)
                            .transpose()
                            .map_err(err)?,
                    ),
                };
                let calendar = ui
                    .calendar(
                        parent,
                        label,
                        selection,
                        CalendarSettings {
                            minimum: definition
                                .minimum
                                .as_deref()
                                .map(DateValue::parse_iso)
                                .transpose()
                                .map_err(err)?,
                            maximum: definition
                                .maximum
                                .as_deref()
                                .map(DateValue::parse_iso)
                                .transpose()
                                .map_err(err)?,
                            format: if definition.format == "yyyy-MM-dd" {
                                DateFormat::Iso
                            } else {
                                DateFormat::Russian
                            },
                            is_read_only: definition.is_read_only,
                        },
                        style,
                    )
                    .map_err(err)?;
                if let Some(display) = &definition.display_date {
                    ui.set_calendar_display_date(
                        calendar.container,
                        DateValue::parse_iso(display).map_err(err)?,
                    )
                    .map_err(err)?;
                }
                ui.set_calendar_view(
                    calendar.container,
                    match definition.view {
                        x::CalendarViewDefinition::Days => CalendarView::Days,
                        x::CalendarViewDefinition::Months => CalendarView::Months,
                        x::CalendarViewDefinition::Years => CalendarView::Years,
                    },
                )
                .map_err(err)?;
                return Ok(calendar.container);
            }
            ElementKind::DateEdit(definition) => {
                let parse = |v: &Option<String>| {
                    v.as_deref()
                        .map(DateValue::parse_iso)
                        .transpose()
                        .map_err(err)
                };
                let value =
                    if element.common.bindings.contains_key("Value") && !definition.allow_empty {
                        Some(
                            parse(&definition.minimum)?
                                .unwrap_or(DateValue::new(1, 1, 1).map_err(err)?),
                        )
                    } else {
                        parse(&definition.value)?
                    };
                let parts = ui
                    .date_edit(
                        parent,
                        label,
                        value,
                        DateEditSettings {
                            minimum: parse(&definition.minimum)?,
                            maximum: parse(&definition.maximum)?,
                            allow_empty: definition.allow_empty,
                            format: if definition.format == "yyyy-MM-dd" {
                                DateFormat::Iso
                            } else {
                                DateFormat::Russian
                            },
                        },
                        style,
                    )
                    .map_err(err)?;
                configure_editor(ui, &parts, &definition.editor)?;
                parts
            }
            ElementKind::TimeEdit(definition) => {
                let parse = |v: &Option<String>| {
                    v.as_deref().map(TimeValue::parse).transpose().map_err(err)
                };
                let value =
                    if element.common.bindings.contains_key("Value") && !definition.allow_empty {
                        Some(
                            parse(&definition.minimum)?
                                .unwrap_or(TimeValue::new(0, 0, 0).map_err(err)?),
                        )
                    } else {
                        parse(&definition.value)?
                    };
                let parts = ui
                    .time_edit(
                        parent,
                        label,
                        value,
                        TimeEditSettings {
                            minimum: parse(&definition.minimum)?,
                            maximum: parse(&definition.maximum)?,
                            allow_empty: definition.allow_empty,
                            show_seconds: definition.format == "HH:mm:ss",
                            step_seconds: definition.time_step,
                        },
                        style,
                    )
                    .map_err(err)?;
                configure_editor(ui, &parts, &definition.editor)?;
                parts
            }
            ElementKind::Grid(grid) => {
                let id = ui
                    .transparent_panel(
                        parent,
                        LayoutStyle {
                            kind: LayoutKind::Grid,
                            grid_columns: grid_tracks(&grid.columns),
                            grid_rows: grid_tracks(&grid.rows),
                            gap: grid.spacing,
                            padding: edges(grid.padding),
                            ..style
                        },
                    )
                    .map_err(err)?;
                ui.set_surface(id, super::surface_kind(grid.surface))
                    .map_err(err)?;
                for child in &grid.children {
                    self.mount_element(ui, id, child, Axis::Vertical, width, context)?;
                }
                return Ok(id);
            }
            ElementKind::WrapPanel(panel) => {
                let orientation = axis(panel.orientation);
                let id = ui
                    .transparent_panel(
                        parent,
                        LayoutStyle {
                            kind: LayoutKind::Wrap(orientation),
                            gap: panel.spacing,
                            padding: edges(panel.padding),
                            ..style
                        },
                    )
                    .map_err(err)?;
                ui.set_surface(id, super::surface_kind(panel.surface))
                    .map_err(err)?;
                for child in &panel.children {
                    self.mount_element(ui, id, child, orientation, width, context)?;
                }
                return Ok(id);
            }
            ElementKind::Border(border) => {
                let mut padding = edges(border.padding);
                padding.left += border.border_thickness;
                padding.right += border.border_thickness;
                padding.top += border.border_thickness;
                padding.bottom += border.border_thickness;
                let id = ui
                    .transparent_panel(
                        parent,
                        LayoutStyle {
                            kind: LayoutKind::Grid,
                            grid_columns: vec![GridTrack::Fr(1.0)],
                            grid_rows: vec![GridTrack::Fr(1.0)],
                            padding,
                            ..style
                        },
                    )
                    .map_err(err)?;
                self.decorations.push(BorderSurface {
                    id,
                    background: border.background.map(color),
                    border: border.border_brush.map(color),
                    thickness: border.border_thickness,
                    radius: border.corner_radius,
                });
                self.mount_element(
                    ui,
                    id,
                    &border.child,
                    Axis::Vertical,
                    (width - padding.left - padding.right).max(0.0),
                    context,
                )?;
                return Ok(id);
            }
            ElementKind::ScrollViewer(scroll) => {
                let parts = ui.scroll_view(parent, style, 0.0).map_err(err)?;
                ui.set_surface(parts.viewport, SurfaceKind::Transparent)
                    .map_err(err)?;
                ui.set_scroll_bar_placement(
                    parts.viewport,
                    match scroll.scroll_bar_placement {
                        x::ScrollBarPlacement::Inset => ScrollBarPlacement::Inset,
                        x::ScrollBarPlacement::Overlay => ScrollBarPlacement::Overlay,
                    },
                )
                .map_err(err)?;
                ui.configure_scroll_view(
                    parts.viewport,
                    ScrollSettings {
                        horizontal: scroll_visibility(scroll.horizontal_scroll_bar_visibility),
                        vertical: scroll_visibility(scroll.vertical_scroll_bar_visibility),
                    },
                )
                .map_err(err)?;
                let mut content_style = ui
                    .runtime
                    .tree()
                    .node(parts.content)
                    .unwrap()
                    .props
                    .style
                    .clone();
                content_style.padding = Edges::all(0.0);
                content_style.gap = 0.0;
                content_style.width = if scroll.horizontal_scroll_bar_visibility
                    == x::ScrollBarVisibility::Disabled
                {
                    Length::Percent(1.0)
                } else {
                    Length::Auto
                };
                content_style.height =
                    if scroll.vertical_scroll_bar_visibility == x::ScrollBarVisibility::Disabled {
                        Length::Percent(1.0)
                    } else {
                        Length::Auto
                    };
                ui.runtime
                    .apply(Mutation::SetStyle {
                        node: parts.content,
                        style: content_style,
                    })
                    .map_err(err)?;
                // Only the viewport clips. Its intrinsically measured content
                // host can remain smaller than overflowing descendants.
                let mut content_props =
                    ui.runtime.tree().node(parts.content).unwrap().props.clone();
                content_props.clip = false;
                ui.runtime
                    .apply(Mutation::SetProps {
                        node: parts.content,
                        props: content_props,
                    })
                    .map_err(err)?;
                ui.set_surface(parts.content, SurfaceKind::Transparent)
                    .map_err(err)?;
                let child = self.mount_element(
                    ui,
                    parts.content,
                    &scroll.child,
                    Axis::Vertical,
                    width,
                    context,
                )?;
                self.scrolls.push(ScrollLayout {
                    viewport: parts.viewport,
                    child,
                    horizontal: scroll.horizontal_scroll_bar_visibility,
                    vertical: scroll.vertical_scroll_bar_visibility,
                });
                return Ok(parts.viewport);
            }
            ElementKind::DockPanel(panel) => {
                return self.mount_dock_panel(ui, parent, panel, style, width, context);
            }
            _ => return Err("Unsupported form element".into()),
        };
        self.editors.push(parts.editor);
        if let Some(name) = &element.common.automation_name {
            self.automation_names.insert(parts.editor, name.clone());
        }
        Ok(parts.container)
    }

    fn mount_dock_panel(
        &mut self,
        ui: &mut Controls,
        parent: WidgetId,
        panel: &x::DockPanelDefinition,
        style: LayoutStyle,
        width: f32,
        context: &str,
    ) -> Result<WidgetId, String> {
        // Each level reserves one edge and leaves the remaining rectangle for subsequent children.
        if panel.children.len() > 48 {
            return Err("DockPanel supports at most 48 edge reservations".into());
        }
        let root = ui
            .transparent_panel(
                parent,
                LayoutStyle {
                    kind: LayoutKind::Grid,
                    grid_columns: vec![GridTrack::Fr(1.0)],
                    grid_rows: vec![GridTrack::Fr(1.0)],
                    padding: edges(panel.padding),
                    ..style
                },
            )
            .map_err(err)?;
        let mut host = root;
        for (index, child) in panel.children.iter().enumerate() {
            let fill = panel.last_child_fill && index + 1 == panel.children.len();
            let horizontal = matches!(child.common.dock, x::DockSide::Left | x::DockSide::Right);
            let reverse = matches!(child.common.dock, x::DockSide::Right | x::DockSide::Bottom);
            let mut host_style = ui.runtime.tree().node(host).unwrap().props.style.clone();
            let tracks = if fill {
                vec![GridTrack::Fr(1.0)]
            } else if reverse {
                vec![GridTrack::Fr(1.0), GridTrack::Auto]
            } else {
                vec![GridTrack::Auto, GridTrack::Fr(1.0)]
            };
            if horizontal {
                host_style.grid_columns = tracks;
            } else {
                host_style.grid_rows = tracks;
            }
            ui.runtime
                .apply(Mutation::SetStyle {
                    node: host,
                    style: host_style,
                })
                .map_err(err)?;
            let child_id = self.mount_element(
                ui,
                host,
                child,
                if horizontal && !fill {
                    Axis::Horizontal
                } else {
                    Axis::Vertical
                },
                width,
                context,
            )?;
            let mut child_style = ui
                .runtime
                .tree()
                .node(child_id)
                .unwrap()
                .props
                .style
                .clone();
            child_style.grid_column = GridPlacement {
                start: Some(1),
                span: 1,
            };
            child_style.grid_row = GridPlacement {
                start: Some(1),
                span: 1,
            };
            let placement = GridPlacement {
                start: Some(if reverse && !fill { 2 } else { 1 }),
                span: 1,
            };
            if horizontal {
                child_style.grid_column = placement;
            } else {
                child_style.grid_row = placement;
            }
            ui.runtime
                .apply(Mutation::SetStyle {
                    node: child_id,
                    style: child_style,
                })
                .map_err(err)?;
            if !fill {
                let placement = GridPlacement {
                    start: Some(if reverse { 1 } else { 2 }),
                    span: 1,
                };
                host = ui
                    .transparent_panel(
                        host,
                        LayoutStyle {
                            kind: LayoutKind::Grid,
                            grid_columns: vec![GridTrack::Fr(1.0)],
                            grid_rows: vec![GridTrack::Fr(1.0)],
                            grid_column: if horizontal {
                                placement
                            } else {
                                GridPlacement {
                                    start: Some(1),
                                    span: 1,
                                }
                            },
                            grid_row: if horizontal {
                                GridPlacement {
                                    start: Some(1),
                                    span: 1,
                                }
                            } else {
                                placement
                            },
                            ..Default::default()
                        },
                    )
                    .map_err(err)?;
            }
        }
        Ok(root)
    }

    pub(crate) fn update_form_layout(
        &mut self,
        ui: &mut Controls,
        viewport: Size,
    ) -> Result<(), String> {
        self.data_forms
            .retain(|id, _| ui.runtime.tree().contains(*id));
        for form in self.data_forms.values_mut() {
            form.update(ui).map_err(err)?;
        }
        if self.sync_automatic_heights(ui)? {
            ui.update(viewport).map_err(err)?;
        }
        for grid in self.property_grids.values() {
            grid.update_scroll_extent(ui).map_err(err)?;
        }
        // A newly reserved strip can reflow text or resize a nested viewport.
        // Settle both axes before publishing the frame. An unchanged gutter
        // does not require another measurement of the descendants.
        for _ in 0..=self.scrolls.len() * 2 {
            let mut remeasure = false;
            for scroll in &self.scrolls {
                let Some(bounds) = ui.scroll_viewport(scroll.viewport) else {
                    continue;
                };
                let mut extent = Size::ZERO;
                let mut pending = vec![(scroll.child, rust_desktop_ui_core::Point::ZERO)];
                while let Some((id, origin)) = pending.pop() {
                    let Some(node) = ui.runtime.tree().node(id) else {
                        continue;
                    };
                    if node.props.collapsed {
                        continue;
                    }
                    let Some(local) = ui.runtime.layout_bounds(id) else {
                        continue;
                    };
                    let origin =
                        rust_desktop_ui_core::Point::new(origin.x + local.x, origin.y + local.y);
                    extent.width = extent
                        .width
                        .max(origin.x + local.width + node.props.style.margin.right);
                    extent.height = extent
                        .height
                        .max(origin.y + local.height + node.props.style.margin.bottom);
                    // A nested viewport clips its own overflowing content; it must
                    // not enlarge this outer viewer. Hidden content still measures.
                    if !node.props.clip {
                        pending.extend(
                            ui.runtime
                                .tree()
                                .children(id)
                                .unwrap_or_default()
                                .iter()
                                .map(|child| (*child, origin)),
                        );
                    }
                }
                let height = if scroll.vertical == x::ScrollBarVisibility::Disabled {
                    bounds.height
                } else {
                    extent.height
                };
                let width = if scroll.horizontal == x::ScrollBarVisibility::Disabled {
                    bounds.width
                } else {
                    extent.width
                };
                ui.set_scroll_measured_extent(scroll.viewport, Size::new(width, height))
                    .map_err(err)?;
                remeasure |= ui.scroll_viewport(scroll.viewport) != Some(bounds);
            }
            if !self.scrolls.is_empty()
                || !self.property_grids.is_empty() && ui.runtime.needs_update()
            {
                ui.update(viewport).map_err(err)?;
            }
            if !remeasure {
                break;
            }
        }
        // Scroll content now has the new viewport width, so rows can use their
        // actual arranged width when fitting an absolute name column.
        let mut columns_changed = false;
        for grid in self.property_grids.values() {
            columns_changed |= grid.fit_columns(ui).map_err(err)?;
        }
        if columns_changed {
            ui.update(viewport).map_err(err)?;
            for grid in self.property_grids.values() {
                grid.update_scroll_extent(ui).map_err(err)?;
            }
            if ui.runtime.needs_update() {
                ui.update(viewport).map_err(err)?;
            }
        }
        for border in &self.decorations {
            let Some(bounds) = ui.runtime.bounds(border.id) else {
                continue;
            };
            let mut scene = Scene::default();
            if let Some(background) = border.background {
                scene.rounded_fill(bounds, bounds, border.radius, background);
            }
            if let Some(color) = border.border {
                scene.rounded_stroke(bounds, bounds, border.radius, border.thickness, color);
            }
            ui.set_custom_scene(border.id, scene).map_err(err)?;
        }
        if !self.decorations.is_empty() {
            ui.update(viewport).map_err(err)?;
        }
        if self.open_initial_popups(ui)? {
            ui.update(viewport).map_err(err)?;
        }
        self.update_template_layout(ui, viewport)?;
        Ok(())
    }
}
