//! Selection rows and composite chrome share one retained interaction model.
use super::*;

impl Controls {
    pub(super) fn paint_rich_surface(
        &mut self,
        id: WidgetId,
        bounds: Rect,
        clip: Rect,
    ) -> Result<bool, ControlError> {
        if let Some(selection::RichAction::Step { owner, direction }) = self.rich.actions.get(&id)
            && self
                .runtime
                .tree()
                .node(*owner)
                .is_some_and(|node| node.props.style.kind == LayoutKind::Grid)
            && matches!(
                self.rich.composites.get(owner).map(|c| &c.kind),
                Some(
                    selection::CompositeKind::Spin(_)
                        | selection::CompositeKind::Numeric(_)
                        | selection::CompositeKind::Time(_)
                        | selection::CompositeKind::DateTime(_)
                )
            )
        {
            let state = self.button_paint_state(id).unwrap_or_default();
            let enabled = state.enabled && !self.rich_read_only(id);
            let chrome = self.theme.chrome();
            if enabled && (state.hovered || state.pressed || state.focused) {
                // Leave the common frame and its focus underline exposed.
                let inset = 2.0_f32.min(bounds.width.min(bounds.height) * 0.5);
                let face = Rect::new(
                    bounds.x + inset,
                    bounds.y + inset,
                    bounds.width - 2. * inset,
                    bounds.height - 2. * inset,
                );
                editor_fill(
                    &mut self.scene,
                    face,
                    clip,
                    2.,
                    if state.pressed {
                        chrome.subtle_pressed
                    } else {
                        chrome.subtle_hover
                    },
                );
                if state.focused {
                    shape_border(
                        &mut self.scene,
                        face,
                        clip,
                        2.,
                        self.theme.metrics().border_width,
                        self.theme.tokens().focus,
                    );
                }
            }
            crate::primitives::paint_disclosure(
                &mut self.scene,
                if *direction > 0 {
                    IconSymbol::ChevronUp
                } else {
                    IconSymbol::ChevronDown
                },
                bounds,
                clip,
                if enabled {
                    self.theme.tokens().text
                } else {
                    chrome.disabled_text
                },
            );
            return Ok(true);
        }
        if let Some(composite) = self.rich.composites.get(&id) {
            let editor = composite.parts.editor;
            let control = &self.controls[&editor];
            let enabled = self.is_enabled(id);
            let focused = self
                .runtime
                .focused()
                .is_some_and(|focused| self.rich_focus_editor(focused) == Some(editor));
            let hovered = self
                .runtime
                .hovered()
                .is_some_and(|hovered| self.rich_owner(hovered) == Some(id));
            let state =
                EditBoxVisualState::from_flags(enabled, composite.read_only, focused, hovered);
            let mut style = control.edit_box_style.resolve(self.theme, state);
            if enabled && control.validation_error.is_some() {
                style.apply_invalid(self.theme, control.edit_box_style.invalid);
            }
            if self.numeric.inplace_suffix(id).is_some() {
                if enabled && control.validation_error.is_some() {
                    shape_border(&mut self.scene, bounds, clip, 0., 1., style.border);
                }
                return Ok(true);
            }
            if let Some(cell) = control.cell_presentation(self.theme) {
                cell.paint(
                    &mut self.scene,
                    bounds,
                    clip,
                    style,
                    enabled && control.validation_error.is_some(),
                );
                return Ok(true);
            }
            let focus =
                self.motion
                    .editor(id, &mut style, enabled, control.validation_error.is_some());
            style.paint_frame(&mut self.scene, bounds, clip, self.theme, focus);
            return Ok(true);
        }
        if self.rich.lists.contains_key(&id) {
            if self
                .rich
                .popup
                .as_ref()
                .is_some_and(|popup| popup.list == Some(id))
            {
                return Ok(true);
            }
            let chrome = self.theme.chrome();
            let radius = if self.theme.is_fluent() { 4.0 } else { 0.0 };
            editor_fill(
                &mut self.scene,
                bounds,
                clip,
                radius,
                self.theme.tokens().surface,
            );
            shape_border(
                &mut self.scene,
                bounds,
                clip,
                radius,
                1.0,
                chrome.control_border,
            );
            return Ok(true);
        }
        let Some(control) = self.controls.get(&id) else {
            return Ok(false);
        };
        if control.role != Some(Role::ListItem) {
            return Ok(false);
        }
        let enabled = self.is_enabled(id);
        let selected = control.checked;
        let calendar_cell = self.is_calendar_cell(id);
        let hovered = self.runtime.hovered() == Some(id) && enabled;
        let owner = self.rich.actions.get(&id).and_then(|a| match a {
            selection::RichAction::Select { owner, .. } => Some(*owner),
            _ => None,
        });
        let cursor_focused = owner.is_some_and(|owner| {
            self.runtime.focused() == Some(owner)
                && self.rich.lists.get(&owner).is_some_and(|list| {
                    list.cursor
                        .and_then(|index| index.checked_sub(list.row_start))
                        .and_then(|index| list.rows.get(index))
                        .copied()
                        == Some(id)
                })
        });
        let focused = self.runtime.focused() == Some(id) || cursor_focused;
        let chrome = self.theme.chrome();
        let tokens = self.theme.tokens();
        let radius = if self.theme.is_fluent() { 4.0 } else { 0.0 };
        let fluent = self.theme.is_fluent() && !calendar_cell;
        if fluent {
            appearance::RowState {
                disabled: !enabled,
                selected,
                hovered,
                pressed: hovered && self.pressed == Some(id),
                focused: focused && enabled,
            }
            .paint(
                &mut self.scene,
                bounds,
                clip,
                self.theme,
                &mut self.motion,
                id,
            );
        } else if selected {
            editor_fill(&mut self.scene, bounds, clip, radius, tokens.selected);
        }
        if hovered && !fluent {
            editor_fill(
                &mut self.scene,
                bounds,
                clip,
                radius,
                if self.pressed == Some(id) {
                    chrome.subtle_pressed
                } else {
                    chrome.subtle_hover
                },
            );
        }
        if selected
            && !calendar_cell
            && (!fluent || self.list_row_presentation(id) == ListItemPresentation::Plain)
        {
            let height = 16.0_f32.min(bounds.height);
            let width = 3.0_f32.min(bounds.width);
            self.scene.rounded_fill(
                Rect::new(
                    bounds.x + 3.0_f32.min((bounds.width - width).max(0.0)),
                    bounds.y + (bounds.height - height) * 0.5,
                    width,
                    height,
                ),
                clip,
                1.5,
                if enabled {
                    tokens.focus
                } else {
                    chrome.disabled_text
                },
            );
        }
        if focused && enabled && !fluent {
            shape_border(&mut self.scene, bounds, clip, radius, 1.0, tokens.focus);
        }
        let label = control.label.clone();
        let indicator_width = self.paint_list_item_indicator(id, bounds, clip);
        if !label.is_empty() {
            let inset = if calendar_cell {
                4.
            } else if fluent {
                12.
            } else {
                10.
            };
            let text_bounds = Rect::new(
                bounds.x + (indicator_width + inset).min(bounds.width),
                bounds.y,
                (bounds.width - indicator_width - inset - if calendar_cell { 4. } else { 8. })
                    .max(0.0),
                bounds.height,
            );
            let mut run = TextRun {
                sensitive: false,
                bounds: text_bounds,
                clip: text_bounds
                    .intersection(clip)
                    .unwrap_or(Rect::new(0.0, 0.0, 0.0, 0.0)),
                text: label,
                font_size: tokens.font_size,
                color: if enabled {
                    tokens.text
                } else {
                    chrome.disabled_text
                },
                weight: 400,
                align: if calendar_cell {
                    TextAlign::Center
                } else {
                    TextAlign::Start
                },
                wrap: false,
            };
            let height = self
                .engine
                .prepare(&run, 1.0)
                .map_err(|e| ControlError::Text(e.to_string()))?
                .height;
            let offset = ((text_bounds.height - height) * 0.5).max(0.0);
            run.bounds.y += offset;
            run.bounds.height = (text_bounds.height - offset).max(0.0);
            self.scene.text(run);
        }
        Ok(true)
    }
}
