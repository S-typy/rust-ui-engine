//! Configuration for retained buttons embedded in one editor session.
use super::*;
use rust_desktop_ui_core::{GridPlacement, GridTrack};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EditorButtonPlacement {
    Leading,
    #[default]
    Trailing,
}

/// Button geometry and availability are independent of its command and identity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EditorButtonSettings {
    pub placement: EditorButtonPlacement,
    /// Preferred logical pixels, finite and in `(0, 1024]`. Narrow hosts shrink
    /// the button strip proportionally while reserving space for the editor.
    pub width: f32,
    pub visible: bool,
    pub enabled: bool,
    /// Permits commands while the editor is read-only. Clear never mutates a
    /// read-only editor, even when this option is enabled.
    pub enabled_when_read_only: bool,
    pub tab_stop: bool,
}
impl Default for EditorButtonSettings {
    fn default() -> Self {
        Self {
            placement: EditorButtonPlacement::Trailing,
            width: 30.0,
            visible: true,
            enabled: true,
            enabled_when_read_only: false,
            tab_stop: true,
        }
    }
}

impl Controls {
    pub fn editor_button_settings(&self, button: WidgetId) -> Option<EditorButtonSettings> {
        self.rich.button_settings.get(&button).copied()
    }

    /// Validates first, then updates placement and keyboard order atomically.
    /// The editor document, selection, history and accepted value are retained.
    pub fn set_editor_button_settings(
        &mut self,
        button: WidgetId,
        settings: EditorButtonSettings,
    ) -> Result<(), ControlError> {
        if !settings.width.is_finite() || settings.width <= 0.0 || settings.width > 1024.0 {
            return Err(ControlError::Invalid(
                "Editor button width must be finite and in (0, 1024]".into(),
            ));
        }
        let owner = self
            .rich_owner(button)
            .filter(|owner| self.rich.composites[owner].parts.buttons.contains(&button))
            .ok_or_else(|| ControlError::Invalid("Not a live embedded editor button".into()))?;
        let parts = &self.rich.composites[&owner].parts;
        let placement = |id: WidgetId| {
            if id == button {
                settings
            } else {
                self.rich.button_settings[&id]
            }
        };
        let ordered: Vec<_> = parts
            .buttons
            .iter()
            .copied()
            .filter(|&id| placement(id).placement == EditorButtonPlacement::Leading)
            .chain(std::iter::once(parts.editor))
            .chain(
                parts
                    .buttons
                    .iter()
                    .copied()
                    .filter(|&id| placement(id).placement == EditorButtonPlacement::Trailing),
            )
            .collect();
        let mut mutations = Vec::new();
        if self.runtime.tree().children(owner) != Some(ordered.as_slice()) {
            mutations.extend(ordered.iter().copied().map(|node| Mutation::Reparent {
                node,
                parent: owner,
            }));
        }
        let mut props = self.runtime.tree().node(button).unwrap().props.clone();
        if self.runtime.focused() == Some(button) && (!settings.visible || !settings.enabled) {
            mutations.push(Mutation::Focus(Some(parts.editor)));
        }
        props.visible = settings.visible;
        props.collapsed = !settings.visible;
        props.tab_stop = settings.tab_stop;
        mutations.push(Mutation::SetProps {
            node: button,
            props,
        });
        self.runtime.apply(Mutation::Batch(mutations))?;
        self.rich.automatic_button_widths.remove(&button);
        self.rich.button_settings.insert(button, settings);
        self.controls.get_mut(&button).unwrap().enabled = settings.enabled;
        self.refresh_paints()?;
        self.synchronize_editor_focus()?;
        self.scene_dirty = true;
        Ok(())
    }

    /// Installs a bounded noninteractive subtree inside the button. The button
    /// retains its accessible label, command, focus and tooltip. Clearing or
    /// replacing detaches the previous content for reuse by its owner.
    pub fn set_editor_button_content(
        &mut self,
        button: WidgetId,
        content: Option<WidgetId>,
    ) -> Result<(), ControlError> {
        if self.editor_button_settings(button).is_none() || self.rich_owner(button).is_none() {
            return Err(ControlError::Invalid(
                "Not a live embedded editor button".into(),
            ));
        }
        self.set_button_content(button, content)?;
        if let Some(content) = content {
            // A single Grid cell honors both alignment axes. Overlay stacks
            // on its main axis and cannot center a narrow caption horizontally.
            let mut owner_style = self
                .runtime
                .tree()
                .node(button)
                .unwrap()
                .props
                .style
                .clone();
            owner_style.kind = LayoutKind::Grid;
            owner_style.grid_columns = vec![rust_desktop_ui_core::GridTrack::Fr(1.0)];
            owner_style.grid_rows = vec![rust_desktop_ui_core::GridTrack::Fr(1.0)];
            let mut content_style = self
                .runtime
                .tree()
                .node(content)
                .unwrap()
                .props
                .style
                .clone();
            content_style
                .horizontal_alignment
                .get_or_insert(rust_desktop_ui_core::Align::Center);
            content_style
                .vertical_alignment
                .get_or_insert(rust_desktop_ui_core::Align::Center);
            self.runtime.apply(Mutation::Batch(vec![
                Mutation::SetStyle {
                    node: button,
                    style: owner_style,
                },
                Mutation::SetStyle {
                    node: content,
                    style: content_style,
                },
            ]))?;
        }
        Ok(())
    }

    pub(super) fn editor_button_allows_read_only(&self, id: WidgetId) -> bool {
        self.rich
            .button_settings
            .get(&id)
            .is_some_and(|settings| settings.enabled_when_read_only)
            && matches!(
                self.rich.actions.get(&id),
                Some(selection::RichAction::Button {
                    action: EditorButtonAction::Command(_),
                    ..
                })
            )
    }

    pub(super) fn editor_button_blocked(&self, id: WidgetId) -> bool {
        self.rich.button_settings.get(&id).is_some_and(|settings| {
            !settings.enabled
                || !settings.visible
                || self.rich_owner(id).is_some_and(|owner| {
                    self.rich.composites[&owner].read_only
                        && !self.editor_button_allows_read_only(id)
                })
        })
    }

    /// Keep a full-size pair for touch and for explicitly customized buttons.
    /// The two step actions retain their identities when the density changes.
    fn stack_steps(&self, owner: WidgetId, composite: &selection::Composite) -> bool {
        if self.numeric.stacked_steps(owner) {
            return true;
        }
        if !self.theme.is_fluent() || self.theme.density() == crate::ThemeDensity::Touch {
            return false;
        }
        let mut steps = 0;
        for &id in &composite.parts.buttons {
            let settings = self.rich.button_settings[&id];
            if settings.placement == EditorButtonPlacement::Leading {
                return false;
            }
            if let Some(selection::RichAction::Step { direction, .. }) = self.rich.actions.get(&id)
            {
                let icon = if *direction > 0 {
                    IconSymbol::Add
                } else {
                    IconSymbol::Remove
                };
                if !settings.visible
                    || self.button_content(id).is_some()
                    || self.button_icon(id) != Some(&ButtonIcon::new(icon))
                {
                    return false;
                }
                steps += 1;
            }
        }
        steps == 2
    }

    fn arrange_spin_steps(
        &self,
        composite: &selection::Composite,
        stacked: bool,
        mutations: &mut Vec<Mutation>,
    ) {
        let parts = &composite.parts;
        let current = &self
            .runtime
            .tree()
            .node(parts.container)
            .unwrap()
            .props
            .style;
        let kind = if stacked {
            LayoutKind::Grid
        } else {
            LayoutKind::Flex(Axis::Horizontal)
        };
        if current.kind == kind {
            return;
        }
        let mut style = current.clone();
        style.kind = kind;
        style.grid_columns.clear();
        style.grid_rows.clear();
        if stacked {
            style.grid_columns = vec![GridTrack::Fr(1.), GridTrack::Auto];
            if matches!(
                composite.kind,
                selection::CompositeKind::Numeric(_) | selection::CompositeKind::DateTime(_)
            ) {
                style.grid_columns.push(GridTrack::Auto);
            }
            style.grid_rows = vec![GridTrack::Fr(1.), GridTrack::Fr(1.)];
        }
        mutations.push(Mutation::SetStyle {
            node: parts.container,
            style,
        });
        let mut style = self
            .runtime
            .tree()
            .node(parts.editor)
            .unwrap()
            .props
            .style
            .clone();
        style.width = if stacked {
            Length::Percent(1.)
        } else {
            Length::Px(0.)
        };
        (style.grid_column, style.grid_row) = spin_position(stacked, 1, None);
        mutations.push(Mutation::SetStyle {
            node: parts.editor,
            style,
        });
    }

    pub(super) fn sync_editor_buttons(&mut self) -> Result<(), ControlError> {
        let automatic: Vec<_> = self
            .rich
            .automatic_heights
            .iter()
            .map(|(&id, &height)| (id, height))
            .collect();
        for (id, previous) in automatic {
            let Some(node) = self.runtime.tree().node(id) else {
                continue;
            };
            let mut style = node.props.style.clone();
            if style.height != Length::Px(previous) && style.height != Length::Auto {
                self.rich.automatic_heights.remove(&id);
                continue;
            }
            let height = self.theme.tokens().control_height;
            if style.height != Length::Px(height) {
                style.height = Length::Px(height);
                self.runtime.apply(Mutation::SetStyle { node: id, style })?;
            }
            self.rich.automatic_heights.insert(id, height);
        }
        let mut mutations = Vec::new();
        for (&owner, composite) in &self.rich.composites {
            let Some(bounds) = self.runtime.bounds(owner) else {
                continue;
            };
            let props = &self.runtime.tree().node(owner).unwrap().props;
            let available =
                (bounds.width - props.style.padding.left - props.style.padding.right).max(0.0);
            // Stacked spin buttons share a column. The calculator, if visible,
            // needs its own full-height column beside the arrows.
            let spin = matches!(
                composite.kind,
                selection::CompositeKind::Spin(_)
                    | selection::CompositeKind::Numeric(_)
                    | selection::CompositeKind::Time(_)
                    | selection::CompositeKind::DateTime(_)
            );
            let stacked = spin && self.stack_steps(owner, composite);
            if spin {
                self.arrange_spin_steps(composite, stacked, &mut mutations);
            }
            // Compact just the automatic glyph columns in a cell. Configured
            // widths and touch targets retain their requested size.
            let cell = self.controls[&composite.parts.editor]
                .cell_presentation(self.theme)
                .is_some()
                && self.theme.density() != crate::ThemeDensity::Touch;
            let width = |id: &WidgetId| {
                let preferred = self.rich.button_settings[id].width;
                if cell
                    && self.rich.automatic_button_widths.contains(id)
                    && self.button_content(*id).is_none()
                {
                    preferred.min(24.)
                } else {
                    preferred
                }
            };
            let mut steps = 0.0_f32;
            let mut other = 0.0;
            for id in &composite.parts.buttons {
                let settings = self.rich.button_settings[id];
                if !settings.visible {
                    continue;
                }
                if stacked
                    && matches!(
                        self.rich.actions.get(id),
                        Some(selection::RichAction::Step { .. })
                    )
                {
                    steps = steps.max(width(id));
                } else {
                    other += width(id);
                }
            }
            let desired = steps + other;
            let budget = (available - available.min(24.0)).max(0.0);
            let scale = if desired > 0.0 {
                (budget / desired).min(1.0)
            } else {
                1.0
            };
            for &id in &composite.parts.buttons {
                let original = &self.runtime.tree().node(id).unwrap().props.style;
                let mut style = original.clone();
                style.width = Length::Px(width(&id) * scale);
                if spin {
                    let row = match self.rich.actions.get(&id) {
                        Some(selection::RichAction::Step { direction, .. }) => {
                            Some(if *direction > 0 { 1 } else { 2 })
                        }
                        _ => None,
                    };
                    (style.grid_column, style.grid_row) =
                        spin_position(stacked, if row.is_some() { 2 } else { 3 }, row);
                }
                if style != *original {
                    mutations.push(Mutation::SetStyle { node: id, style });
                }
            }
        }
        if !mutations.is_empty() {
            self.runtime.apply(Mutation::Batch(mutations))?;
        }
        Ok(())
    }
}

/// Text and calculator span both rows. Increment is above decrement.
fn spin_position(stacked: bool, column: u16, row: Option<u16>) -> (GridPlacement, GridPlacement) {
    if !stacked {
        return Default::default();
    }
    (
        GridPlacement {
            start: Some(column),
            span: 1,
        },
        GridPlacement {
            start: Some(row.unwrap_or(1)),
            span: if row.is_some() { 1 } else { 2 },
        },
    )
}
