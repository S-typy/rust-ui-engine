//! Dock-specific presentation of retained tabs, commands and splitters.
//! The docking model owns geometry, command routing and pointer capture.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DockPart {
    Caption { current: bool },
    Tab { current: bool },
    Rail,
    Divider(Axis),
    WindowSize { restore: bool },
    Reveal,
}

impl Controls {
    pub(crate) fn set_dock_part(&mut self, id: WidgetId, part: DockPart) {
        let control = self.controls.get_mut(&id).expect("mounted docking part");
        if control.dock_part != Some(part) {
            control.dock_part = Some(part);
            self.scene_dirty = true;
        }
    }

    pub(super) fn paint_dock_part(
        &mut self,
        id: WidgetId,
        b: Rect,
        clip: Rect,
    ) -> Result<bool, ControlError> {
        let Some(part) = self.controls.get(&id).and_then(|c| c.dock_part) else {
            return Ok(false);
        };
        let Some(clip) = b.intersection(clip) else {
            return Ok(true);
        };
        // The entire revealed panel already has a surface behind its document.
        if part == DockPart::Reveal {
            return Ok(true);
        }
        if let DockPart::Divider(axis) = part {
            self.paint_divider(id, b, clip, axis, self.runtime.captured() == Some(id));
            return Ok(true);
        }
        let Some(mut state) = self.button_paint_state(id) else {
            return Ok(false);
        };
        state.focused &= self.window_focused;
        let theme = self.theme;
        let tokens = theme.tokens();
        let chrome = theme.chrome();
        let pad = |x: f32, y: f32| {
            Rect::new(
                b.x + x,
                b.y + y,
                (b.width - x * 2.).max(0.),
                (b.height - y * 2.).max(0.),
            )
        };
        let caption = matches!(part, DockPart::Caption { .. });
        let selected = !caption && state.checked;
        let current = match part {
            DockPart::Caption { current } | DockPart::Tab { current } => current,
            _ => selected,
        } && self.window_focused
            && state.enabled;
        let ink = if !state.enabled {
            chrome.disabled_text
        } else if current || state.hovered || state.pressed || state.focused || selected {
            tokens.text
        } else {
            tokens.muted
        };
        if selected {
            if part == DockPart::Rail {
                editor_fill(
                    &mut self.scene,
                    pad(2., 2.),
                    clip,
                    5.,
                    theme.selection_fill(state.hovered, state.pressed),
                );
            } else {
                let face = pad(1., 2.);
                editor_fill(&mut self.scene, face, clip, 5., chrome.card_surface);
                shape_border(&mut self.scene, face, clip, 5., 1., chrome.surface_border);
            }
        }
        if state.hovered || state.pressed {
            let fill = if state.pressed {
                chrome.subtle_pressed
            } else {
                chrome.subtle_hover
            };
            editor_fill(&mut self.scene, pad(1., 2.), clip, 4., fill);
        }
        if let DockPart::WindowSize { restore } = part {
            let x = b.x + (b.width - 12.) * 0.5;
            let y = b.y + (b.height - 12.) * 0.5;
            let color = if state.enabled {
                tokens.text
            } else {
                chrome.disabled_text
            };
            if restore {
                let lines = [
                    (0., 3., 0., 12.),
                    (0., 12., 9., 12.),
                    (9., 12., 9., 3.),
                    (9., 3., 0., 3.),
                    (3., 3., 3., 0.),
                    (3., 0., 12., 0.),
                    (12., 0., 12., 9.),
                    (12., 9., 9., 9.),
                ]
                .map(|(a, b, c, d)| rust_desktop_ui_core::StrokeSegment {
                    start: Point::new(x + a, y + b),
                    end: Point::new(x + c, y + d),
                });
                self.scene.stroke_path(&lines, clip, 1.15, color);
            } else {
                shape_border(
                    &mut self.scene,
                    Rect::new(x, y, 12., 12.),
                    clip,
                    1.75,
                    1.25,
                    color,
                );
            }
        }
        if caption && current {
            let height = 16f32.min(b.height);
            editor_fill(
                &mut self.scene,
                Rect::new(b.x + 1., b.y + (b.height - height) * 0.5, 3., height),
                clip,
                1.5,
                tokens.focus,
            );
        } else if selected && b.width > 16. {
            let mark = Rect::new(
                b.x + 8.,
                b.y + (b.height - 3.).max(0.),
                b.width - 16.,
                3f32.min(b.height),
            );
            editor_fill(
                &mut self.scene,
                mark,
                clip,
                1.5,
                if current { tokens.focus } else { tokens.muted },
            );
        }
        {
            let area = pad(if part == DockPart::Rail { 4. } else { 8. }, 0.);
            let label = &self.controls[&id].label;
            if !label.is_empty()
                && let Some(text_clip) = area.intersection(clip)
            {
                let mut run = TextRun::new(label.clone(), area, ink, tokens.font_size);
                run.wrap = false;
                run.clip = text_clip;
                run.weight = if caption || selected { 600 } else { 400 };
                run.align = if caption {
                    TextAlign::Start
                } else {
                    TextAlign::Center
                };
                let h = self
                    .engine
                    .prepare(&run, 1.)
                    .map_err(|e| ControlError::Text(e.to_string()))?
                    .height;
                let top = ((area.height - h) * 0.5).max(0.);
                run.bounds.y += top;
                run.bounds.height -= top;
                self.scene.text(run);
            }
        }
        if state.focused && b.width > 6. && b.height > 6. {
            shape_border(&mut self.scene, pad(2., 3.), clip, 4., 1.5, tokens.focus);
        }
        Ok(true)
    }
}
