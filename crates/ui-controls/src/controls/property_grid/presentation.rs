use super::*;
use rust_desktop_ui_core::RuleEdge;

#[derive(Clone, Copy)]
pub(in crate::controls) enum ValueMark {
    Plain,
    Check(CheckState),
    Switch(CheckState),
    Swatch(Srgba8),
    Percent(u8),
    Choice,
    Popup(IconSymbol),
}

impl ValueMark {
    /// Draw inside the value button, retaining its keyboard, focus and accessibility route.
    pub(in crate::controls) fn paint(
        self,
        scene: &mut Scene,
        mut text: Rect,
        clip: Rect,
        theme: Theme,
        foreground: Color,
    ) -> Rect {
        let Some(clip) = text.intersection(clip) else {
            return text;
        };
        let chrome = theme.chrome();
        let accent = theme.tokens().focus;
        let middle = text.y + text.height * 0.5;
        let end = text.x + text.width;
        match self {
            Self::Check(_) | Self::Swatch(_) if text.width < 44. || text.height < 16. => (),
            Self::Check(state) => {
                let b = Rect::new(text.x, middle - 8., 16., 16.);
                if state == CheckState::Unchecked {
                    shape_border(scene, b, clip, 3., 1., foreground);
                } else {
                    scene.rounded_fill(b, clip, 3., accent);
                    if state == CheckState::Checked {
                        paint_checkmark(scene, b, clip, theme.on_accent());
                    } else {
                        fill_clipped(
                            scene,
                            Rect::new(b.x + 4., middle - 1., 8., 2.),
                            clip,
                            theme.on_accent(),
                        );
                    }
                }
                text.x += 23.;
                text.width -= 23.;
            }
            Self::Swatch(color) => {
                let b = Rect::new(text.x, middle - 8., 16., 16.);
                if color.a < 255 {
                    fill_clipped(scene, b, clip, Color::rgb(255, 255, 255));
                    for row in 0..4 {
                        for col in (row % 2..4).step_by(2) {
                            fill_clipped(
                                scene,
                                Rect::new(b.x + col as f32 * 4., b.y + row as f32 * 4., 4., 4.),
                                clip,
                                Color::rgb(185, 185, 185),
                            );
                        }
                    }
                }
                fill_clipped(scene, b, clip, color.into());
                shape_border(scene, b, clip, 0., 1., chrome.control_bottom_border);
                text.x += 21.;
                text.width -= 21.;
            }
            Self::Switch(state) if text.width >= 90. => {
                let b = Rect::new(end - 32., middle - 9., 32., 18.);
                let (x, knob) = match state {
                    CheckState::Checked => {
                        scene.rounded_fill(b, clip, 9., accent);
                        (end - 15., theme.on_accent())
                    }
                    CheckState::Unchecked | CheckState::Indeterminate => {
                        shape_border(scene, b, clip, 9., 1., foreground);
                        (
                            b.x + if state == CheckState::Unchecked {
                                3.
                            } else {
                                10.
                            },
                            foreground,
                        )
                    }
                };
                scene.rounded_fill(Rect::new(x, middle - 6., 12., 12.), clip, 6., knob);
                text.width -= 39.;
            }
            Self::Percent(value) if text.width >= 96. => {
                let label_width = (theme.tokens().font_size * 3.8).min(text.width * 0.55);
                let bar = Rect::new(
                    text.x + label_width,
                    middle - 2.,
                    text.width - label_width,
                    4.,
                );
                scene.rounded_fill(bar, clip, 2., chrome.control_bottom_border);
                if value != 0 {
                    scene.rounded_fill(
                        Rect::new(
                            bar.x,
                            bar.y,
                            bar.width * f32::from(value) / 100.,
                            bar.height,
                        ),
                        clip,
                        2.,
                        accent,
                    );
                }
                text.width = label_width;
            }
            Self::Popup(symbol) if theme.uses_fluent_shades() && text.width >= 40. => {
                let icon = Rect::new(end - 16., middle - 8., 16., 16.);
                crate::primitives::paint_icon(scene, symbol, icon, clip, theme.tokens().muted);
                text.width -= 18.;
            }
            Self::Choice | Self::Popup(IconSymbol::ChevronDown) if text.width >= 40. => {
                crate::primitives::paint_icon(
                    scene,
                    IconSymbol::ChevronDown,
                    Rect::new(end - 12., middle - 6., 12., 12.),
                    clip,
                    foreground,
                );
                text.width -= 18.;
            }
            _ => (),
        }
        text
    }
}

#[derive(Clone, Copy)]
pub(in crate::controls) enum InspectorPart {
    Row {
        value_host: Option<WidgetId>,
        alternate: bool,
        selected: bool,
        divider_highlighted: bool,
    },
    Name,
    ViewMode,
    Search,
    Category {
        owner: WidgetId,
        depth: usize,
    },
    Viewport,
    Value(ValueMark),
    ColorCell {
        swatch: Option<Srgba8>,
        active: bool,
    },
    BooleanCell,
    Commands,
    ReadOnlyText {
        host: WidgetId,
    },
}

impl InspectorPart {
    pub(in crate::controls) fn paint_value(
        self,
        scene: &mut Scene,
        mut text: Rect,
        clip: Rect,
        theme: Theme,
        state: ButtonVisualState,
        foreground: Color,
    ) -> Rect {
        match self {
            Self::Value(mark) => mark.paint(scene, text, clip, theme, foreground),
            Self::ColorCell { swatch, active } => {
                if state.focused {
                    let side = 18_f32.min(text.width).min(text.height);
                    let focus = Rect::new(
                        text.x + text.width - side + 2.,
                        text.y + (text.height - side) * 0.5,
                        side,
                        side,
                    );
                    shape_border(scene, focus, clip, 2., 1., theme.tokens().focus);
                }
                if state.enabled && (active || state.hovered || state.focused) {
                    text = ValueMark::Choice.paint(scene, text, clip, theme, foreground);
                }
                if let Some(color) = swatch {
                    text = ValueMark::Swatch(color).paint(scene, text, clip, theme, foreground);
                }
                text
            }
            _ => text,
        }
    }
}

pub(super) fn vertical_stack() -> LayoutStyle {
    LayoutStyle {
        kind: LayoutKind::Stack(Axis::Vertical),
        width: Length::Percent(1.),
        ..Default::default()
    }
}

pub(super) fn show(ui: &mut Controls, id: WidgetId, visible: bool) -> Result<(), ControlError> {
    let props = &ui
        .runtime
        .tree()
        .node(id)
        .ok_or_else(|| invalid("Inspector part was removed"))?
        .props;
    if props.visible != visible || props.collapsed == visible {
        ui.edit_props(id, |p| {
            p.visible = visible;
            p.collapsed = !visible;
        })?;
    }
    Ok(())
}

pub(super) fn action_icon(
    ui: &mut Controls,
    row: WidgetId,
    icon: IconSymbol,
    name: &str,
) -> Result<WidgetId, ControlError> {
    let id = ui.button(
        row,
        "",
        None,
        LayoutStyle {
            height: Length::Px(28.),
            ..button_style(26.)
        },
    )?;
    ui.set_button_chrome(id, ButtonChrome::Flat)?;
    ui.set_button_style(
        id,
        ButtonStyle {
            padding: Some(Edges::all(4.)),
            ..Default::default()
        },
    )?;
    ui.set_button_icon(
        id,
        Some(ButtonIcon {
            size: 14.,
            ..ButtonIcon::new(icon)
        }),
    )?;
    ui.set_automation_name(id, name)?;
    ui.set_tooltip(id, name)?;
    Ok(id)
}

pub(super) fn toolbar(
    ui: &mut Controls,
    parent: WidgetId,
) -> Result<(WidgetId, WidgetId, WidgetId), ControlError> {
    let bar = ui.transparent_panel(
        parent,
        LayoutStyle {
            kind: LayoutKind::Flex(Axis::Horizontal),
            padding: Edges::all(4.),
            gap: 4.,
            width: Length::Percent(1.),
            ..Default::default()
        },
    )?;
    let categories = ui.toggle(bar, "Группы", None, true, button_style(32.))?;
    let sorted = ui.toggle(bar, "А—Я", None, false, button_style(32.))?;
    for (id, title, glyph) in [
        (categories, "По категориям", IconSymbol::GroupedList),
        (sorted, "По алфавиту", IconSymbol::FlatList),
    ] {
        ui.controls.get_mut(&id).unwrap().inspector_part = Some(InspectorPart::ViewMode);
        ui.set_button_icon(id, Some(ButtonIcon::new(glyph)))?;
        ui.set_button_content_layout(id, ButtonContentLayout::IconOnly)?;
        ui.set_button_chrome(id, ButtonChrome::Flat)?;
        ui.set_automation_name(id, title)?;
        ui.set_tooltip(id, title)?;
    }
    let search = ui.edit_box(
        bar,
        "Поиск свойств",
        "",
        LayoutStyle {
            flex_grow: 1.,
            height: Length::Px(32.),
            ..Default::default()
        },
    )?;
    ui.set_max_length(search, Some(256))?;
    ui.set_placeholder(search, "Поиск свойств")?;
    ui.set_edit_box_style(
        search,
        EditBoxStyle {
            padding: Some(Edges {
                left: 32.,
                right: 8.,
                top: 4.,
                bottom: 4.,
            }),
            ..Default::default()
        },
    )?;
    ui.controls.get_mut(&search).unwrap().inspector_part = Some(InspectorPart::Search);
    Ok((search, categories, sorted))
}

impl PropertyGrid {
    /// Update the scroll range from arranged row groups after a resize or filter.
    pub fn update_scroll_extent(&self, ui: &mut Controls) -> Result<(), ControlError> {
        let Some(scroll) = &self.viewport else {
            return Ok(());
        };
        let Some(bounds) = ui.runtime.bounds(scroll.viewport) else {
            return Ok(());
        };
        let height = ui
            .runtime
            .tree()
            .children(scroll.content)
            .unwrap_or_default()
            .iter()
            .filter(|id| {
                ui.runtime
                    .tree()
                    .node(**id)
                    .is_some_and(|n| !n.props.collapsed)
            })
            .filter_map(|id| ui.runtime.layout_bounds(*id))
            .fold(bounds.height, |height, r| height.max(r.y + r.height));
        ui.set_scroll_measured_extent(scroll.viewport, Size::new(bounds.width, height))
    }
    /// Row viewport of a scrollable inspector.
    pub fn row_viewport(&self) -> Option<WidgetId> {
        self.viewport.as_ref().map(|s| s.viewport)
    }

    pub(super) fn select(
        &mut self,
        ui: &mut Controls,
        index: Option<usize>,
    ) -> Result<bool, ControlError> {
        if index == self.selection {
            return Ok(false);
        }
        for (item, weight) in [(self.selection, 400), (index, 600)] {
            if let Some(i) = item {
                let row = self.properties[i].row;
                if let Some(InspectorPart::Row { selected, .. }) = ui
                    .controls
                    .get_mut(&row)
                    .and_then(|c| c.inspector_part.as_mut())
                {
                    *selected = index == Some(i);
                    ui.scene_dirty = true;
                }
                let id = self.properties[i].name_label;
                let mut style = ui.text_style(id).unwrap_or_default();
                style.font_weight = Some(weight);
                ui.set_text_style(id, style)?;
            }
        }
        self.selection = index;
        let Some((title, hint)) = self.details else {
            return Ok(true);
        };
        let selected = index.map(|i| &self.properties[i]);
        ui.set_label(
            title,
            selected.map_or("", |p| {
                p.descriptor
                    .metadata
                    .label
                    .as_deref()
                    .unwrap_or(&p.schema.title)
            }),
        )?;
        ui.set_label(hint, selected.map_or("", |p| &p.descriptor.description))?;
        Ok(true)
    }

    pub(super) fn sync_selection(&mut self, ui: &mut Controls) -> Result<bool, ControlError> {
        let focus = ui.runtime.focused();
        if focus != self.last_focus {
            self.last_focus = focus;
            if let Some(id) = focus
                && let Some(i) = self
                    .properties
                    .iter()
                    .position(|p| ui.flyout_descendant(id, p.row) && ui.effective_enabled(p.row))
            {
                return self.select(ui, Some(i));
            }
        }
        if self
            .selection
            .is_some_and(|i| ui.effective_enabled(self.properties[i].row))
        {
            return Ok(false);
        }
        if self.details.is_none() {
            return self.select(ui, None);
        }
        let first = self
            .properties
            .iter()
            .position(|p| ui.effective_enabled(p.row));
        self.select(ui, first)
    }

    pub(super) fn activate(&mut self, ui: &mut Controls, index: usize) -> Result<(), ControlError> {
        let activating = &self.properties[index];
        if !activating.active && activating.compact_spin() {
            ui.configure_inplace_spin(
                activating.owner,
                activating.descriptor.currency_symbol.as_deref(),
            )?;
        }
        self.select(ui, Some(index))?;
        for (i, p) in self.properties.iter_mut().enumerate() {
            if p.active != (i == index) {
                p.active = i == index;
                present(ui, p)?;
            }
        }
        Ok(())
    }

    pub(super) fn restripe(&self, ui: &mut Controls) {
        let hosts = self.flat.then_some(self.flat_host).into_iter().chain(
            self.groups
                .iter()
                .filter(|_| !self.flat)
                .map(|(_, group)| group.content),
        );
        for host in hosts {
            let mut odd = false;
            for id in ui.runtime.tree().children(host).unwrap_or_default() {
                if ui
                    .runtime
                    .tree()
                    .node(*id)
                    .is_some_and(|n| !n.props.collapsed)
                    && let Some(InspectorPart::Row { alternate, .. }) = ui
                        .controls
                        .get_mut(id)
                        .and_then(|c| c.inspector_part.as_mut())
                {
                    *alternate = odd;
                    odd = !odd;
                }
            }
        }
    }

    pub(super) fn arrange(
        &mut self,
        ui: &mut Controls,
        flat: bool,
        query: String,
    ) -> Result<(), ControlError> {
        if flat == self.flat && query == self.filter {
            return Ok(());
        }
        if flat != self.flat {
            let order = if flat {
                let mut rows: Vec<_> = self.properties.iter().collect();
                rows.sort_by_cached_key(|p| {
                    p.descriptor
                        .metadata
                        .label
                        .as_ref()
                        .unwrap_or(&p.schema.title)
                        .to_lowercase()
                });
                rows.into_iter().map(|p| (p.row, self.flat_host)).collect()
            } else {
                self.grouped_order.clone()
            };
            ui.runtime.apply(Mutation::Batch(
                order
                    .iter()
                    .map(|&(node, parent)| Mutation::Reparent { node, parent })
                    .collect(),
            ))?;
            let moved: HashMap<_, _> = order.into_iter().collect();
            for (id, parent) in &mut self.parents {
                if let Some(new) = moved.get(id) {
                    *parent = *new;
                }
            }
            show(ui, self.flat_host, flat)?;
        }
        if self.filter.is_empty() && !query.is_empty() {
            self.saved_expansion = self
                .groups
                .iter()
                .map(|(_, g)| (g.container, ui.expander_expanded(g.container) == Some(true)))
                .collect();
        } else if query.is_empty() {
            for (id, expanded) in self.saved_expansion.drain(..) {
                ui.set_expander_expanded(id, expanded)?;
            }
        }
        let mut paths = HashSet::new();
        let mut any = false;
        for p in &self.properties {
            let d = &p.descriptor;
            let path: Vec<_> = std::iter::once(&d.category)
                .chain(&d.groups)
                .cloned()
                .collect();
            let matches = d.metadata.visible
                && (query.is_empty()
                    || path
                        .iter()
                        .chain([
                            &p.schema.name,
                            d.metadata.label.as_ref().unwrap_or(&p.schema.title),
                        ])
                        .any(|part| part.to_lowercase().contains(&query)));
            show(ui, p.row, matches)?;
            if matches {
                any = true;
                for n in 1..=path.len() {
                    paths.insert(path[..n].to_vec());
                }
            }
        }
        for (path, g) in &self.groups {
            let visible = !flat && paths.contains(path);
            show(ui, g.container, visible)?;
            if visible && !query.is_empty() {
                ui.set_expander_expanded(g.container, true)?;
            }
        }
        show(ui, self.empty, !any)?;
        self.flat = flat;
        self.filter = query;
        self.restripe(ui);
        Ok(())
    }
}

impl Controls {
    pub(in crate::controls) fn readable_label(&self, id: WidgetId, enabled: bool) -> bool {
        enabled
            || matches!(self.controls.get(&id).and_then(|c| c.inspector_part),
            Some(InspectorPart::ReadOnlyText {host}) if self.is_enabled(host))
    }

    // Labels and transparent hosts have no native hover fill. Invalidate the
    // inspector when the owning row changes, including after scrolling.
    pub(in crate::controls) fn sync_inspector_hover(&mut self) {
        let mut next = None;
        if self.theme.uses_fluent_shades()
            && self.theme.density() != crate::ThemeDensity::Touch
            && !self.popup_open()
            && self.runtime.captured().is_none()
        {
            let mut target = self.runtime.hovered();
            while let Some(node) = target {
                if matches!(
                    self.controls.get(&node).and_then(|c| c.inspector_part),
                    Some(InspectorPart::Row { .. })
                ) {
                    next = Some(node);
                    break;
                }
                target = self.runtime.tree().parent(node);
            }
        }
        if self.inspector_hover != next {
            self.inspector_hover = next;
            self.scene_dirty = true;
        }
    }

    pub(in crate::controls) fn paint_inspector_part(
        &mut self,
        id: WidgetId,
        b: Rect,
        clip: Rect,
    ) -> Result<bool, ControlError> {
        let Some(part) = self.controls.get(&id).and_then(|c| c.inspector_part) else {
            return Ok(false);
        };
        let chrome = self.theme.chrome();
        let line = self.theme.table().inspector_line;
        match part {
            InspectorPart::Commands => {
                let state = self.button_visual_state(id).unwrap_or_default();
                if state.pressed {
                    fill_clipped(&mut self.scene, b, clip, chrome.control_pressed);
                } else if state.hovered {
                    fill_clipped(&mut self.scene, b, clip, chrome.control_hover);
                }
                if state.focused {
                    shape_border(&mut self.scene, b, clip, 2., 1., self.theme.tokens().focus);
                }
                let size = 16_f32.min(b.width).min(b.height);
                let glyph = Rect::new(
                    b.x + (b.width - size) * 0.5,
                    b.y + (b.height - size) * 0.5,
                    size,
                    size,
                );
                let color = if !state.enabled {
                    chrome.disabled_text
                } else if state.hovered || state.focused {
                    self.theme.tokens().focus
                } else {
                    self.theme.tokens().muted
                };
                crate::primitives::paint_icon(
                    &mut self.scene,
                    IconSymbol::MoreHorizontal,
                    glyph,
                    clip,
                    color,
                );
                return Ok(true);
            }
            InspectorPart::Value(_)
            | InspectorPart::ColorCell { .. }
            | InspectorPart::BooleanCell
            | InspectorPart::Name
            | InspectorPart::Search
            | InspectorPart::ViewMode
            | InspectorPart::ReadOnlyText { .. } => {
                return Ok(false);
            }
            InspectorPart::Viewport => {
                fill_clipped(&mut self.scene, b, clip, chrome.card_surface);
                shape_border(&mut self.scene, b, clip, 0., 1., chrome.surface_border);
                return Ok(true);
            }
            InspectorPart::Row {
                value_host,
                alternate,
                selected,
                divider_highlighted,
            } => {
                let color = if self.inspector_hover == Some(id) && !selected {
                    self.theme.surface_hover()
                } else if alternate {
                    self.theme.inspector_alternate_row()
                } else {
                    chrome.card_surface
                };
                fill_clipped(&mut self.scene, b, clip, color);
                // Keep the value editor's own focus, validation and selection visible.
                let value_bounds = value_host.and_then(|host| self.runtime.bounds(host));
                if selected && let Some(host) = value_bounds {
                    let width = (host.x - b.x).clamp(0., b.width);
                    if width > 0. && b.height > 4. {
                        let label = Rect::new(b.x, b.y, width, b.height);
                        fill_clipped(
                            &mut self.scene,
                            label,
                            clip,
                            self.theme.selection_fill(false, false),
                        );
                        if width >= 6. && b.height >= 14. {
                            self.scene.rounded_fill(
                                Rect::new(b.x + 2., b.y + 5., 3., b.height - 10.),
                                clip,
                                1.5,
                                self.theme.tokens().focus,
                            );
                        }
                    }
                }
                if let Some(host) = value_bounds
                    && host.x > b.x + 1.
                    && host.x < b.x + b.width
                {
                    let width = if divider_highlighted { 2. } else { 1. };
                    let divider = Rect::new(host.x - width, b.y, width, b.height);
                    if let Some(strip) = divider.intersection(clip) {
                        if divider_highlighted {
                            self.scene.fill(strip, self.theme.tokens().focus);
                        } else {
                            self.scene.fill_rect(strip, line, Some(RuleEdge::Right));
                        }
                    }
                }
            }
            InspectorPart::Category { owner, depth } => {
                let state = self.button_visual_state(id).unwrap_or_default();
                let expanded = self.expander_expanded(owner) == Some(true);
                let tokens = self.theme.tokens();
                let background = if state.pressed {
                    chrome.control_pressed
                } else if state.hovered {
                    self.theme.surface_hover()
                } else {
                    self.theme.table().group
                };
                fill_clipped(&mut self.scene, b, clip, background);
                let x = b.x + 8. + (depth as f32) * 12.;
                let glyph = Rect::new(x - 1., b.y + (b.height - 14.) / 2., 14., 14.);
                let color = if state.enabled {
                    tokens.text
                } else {
                    chrome.disabled_text
                };
                crate::primitives::paint_disclosure(
                    &mut self.scene,
                    if expanded {
                        IconSymbol::ChevronDown
                    } else {
                        IconSymbol::ChevronRight
                    },
                    glyph,
                    clip,
                    color,
                );
                let title = self.controls[&id].label.clone();
                let (leading, trailing) = if self.theme.uses_fluent_shades() {
                    (18., 8.)
                } else {
                    (20., 4.)
                };
                let mut run = TextRun::new(
                    title,
                    Rect::new(
                        x + leading,
                        b.y,
                        (b.x + b.width - x - leading - trailing).max(0.),
                        b.height,
                    ),
                    color,
                    13.,
                );
                run.weight = if depth == 0 { 600 } else { 400 };
                let h = self
                    .engine
                    .prepare(&run, 1.)
                    .map_err(|e| ControlError::Text(e.to_string()))?
                    .height;
                run.bounds.y += ((b.height - h) * 0.5).max(0.);
                let Some(visible) = b.intersection(clip) else {
                    return Ok(true);
                };
                run.clip = visible;
                self.scene.text(run);
                if state.focused {
                    shape_border(&mut self.scene, b, clip, 0., 1., tokens.focus);
                }
            }
        }
        let bottom = Rect::new(b.x, b.y + b.height - 1., b.width, 1.);
        if let Some(strip) = bottom.intersection(clip) {
            self.scene.fill_rect(strip, line, Some(RuleEdge::Bottom));
        }
        Ok(true)
    }
}
