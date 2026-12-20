//! Read-only retained step indicators. They never authorize workflow changes.
use super::wizard_model::invalid;
use super::*;

#[derive(Clone, Copy, Debug)]
pub struct StepProgress {
    pub container: WidgetId,
    pub viewer: ScrollViewer,
}
#[derive(Clone)]
struct Item {
    id: String,
    host: WidgetId,
}
struct Entry {
    parts: StepProgress,
    label: String,
    value: StepProgressValue,
    items: Vec<Item>,
    reveal: bool,
    last_viewport_width: f32,
    pub(super) wizard: Option<WidgetId>,
}
#[derive(Default)]
pub(super) struct StepProgressState {
    entries: HashMap<WidgetId, Entry>,
}

impl Controls {
    pub fn step_progress(
        &mut self,
        parent: WidgetId,
        label: impl Into<String>,
        value: StepProgressValue,
        mut style: LayoutStyle,
    ) -> Result<StepProgress, ControlError> {
        if self.step_progresses.entries.len() >= 64 {
            return Err(invalid("At most 64 StepProgress controls are supported"));
        }
        let label = label.into();
        self.prepare_step_progress(&label, &value)?;
        style.kind = LayoutKind::Overlay;
        if style.height == Length::Auto {
            style.height = Length::Px(76.0);
        }
        let container = self.transparent_panel(parent, style)?;
        let result = (|| {
            self.set_role(container, Role::Group);
            let viewer = self.scroll_view(
                container,
                LayoutStyle {
                    width: Length::Percent(1.0),
                    height: Length::Percent(1.0),
                    ..Default::default()
                },
                76.0,
            )?;
            self.configure_scroll_view(
                viewer.viewport,
                ScrollSettings {
                    horizontal: ScrollBarVisibility::Auto,
                    vertical: ScrollBarVisibility::Disabled,
                },
            )?;
            self.edit_props(viewer.content, |p| {
                p.style.kind = LayoutKind::Flex(Axis::Horizontal);
                p.style.gap = 0.0;
                p.style.padding = Edges::all(0.0);
            })?;
            self.set_surface(viewer.viewport, SurfaceKind::Transparent)?;
            self.set_surface(viewer.content, SurfaceKind::Transparent)?;
            let parts = StepProgress { container, viewer };
            self.step_progresses.entries.insert(
                container,
                Entry {
                    parts,
                    label,
                    value: value.clone(),
                    items: Vec::new(),
                    reveal: true,
                    last_viewport_width: 0.0,
                    wizard: None,
                },
            );
            self.apply_step_progress_value(container, value)?;
            Ok(parts)
        })();
        if result.is_err() {
            self.remove(container)?;
        }
        result
    }
    pub fn step_progress_parts(&self, id: WidgetId) -> Option<StepProgress> {
        self.step_progresses.entries.get(&id).map(|e| e.parts)
    }
    pub fn step_progress_value(&self, id: WidgetId) -> Option<&StepProgressValue> {
        self.step_progresses.entries.get(&id).map(|e| &e.value)
    }
    pub fn step_progress_item(&self, id: WidgetId, key: &str) -> Option<WidgetId> {
        self.step_progresses
            .entries
            .get(&id)?
            .items
            .iter()
            .find(|item| item.id == key)
            .map(|item| item.host)
    }
    pub fn set_step_progress_value(
        &mut self,
        id: WidgetId,
        value: StepProgressValue,
    ) -> Result<(), ControlError> {
        let entry = self
            .step_progresses
            .entries
            .get(&id)
            .ok_or_else(|| invalid("Unknown StepProgress"))?;
        if entry.wizard.is_some() {
            return Err(invalid(
                "Wizard owns its step presentation; complete the workflow request instead",
            ));
        }
        self.apply_step_progress_value(id, value)
    }
    pub(super) fn own_step_progress(&mut self, id: WidgetId, wizard: WidgetId) {
        self.step_progresses.entries.get_mut(&id).unwrap().wizard = Some(wizard);
    }
    pub(super) fn prepare_step_progress(
        &mut self,
        label: &str,
        value: &StepProgressValue,
    ) -> Result<(), ControlError> {
        value.validate()?;
        self.measure_text(label, 4096.0, false)?;
        self.measure_text(&summary(label, value), 4096.0, false)?;
        for (index, step) in value.steps.iter().enumerate() {
            self.measure_text(&step.title, 4096.0, false)?;
            self.measure_text(&accessible(index, value.steps.len(), step), 4096.0, false)?;
        }
        Ok(())
    }
    pub(super) fn check_step_progress_parts(&self, id: WidgetId) -> Result<(), ControlError> {
        let entry = self
            .step_progresses
            .entries
            .get(&id)
            .ok_or_else(|| invalid("Unknown StepProgress"))?;
        if [
            entry.parts.container,
            entry.parts.viewer.viewport,
            entry.parts.viewer.content,
        ]
        .iter()
        .any(|id| !self.runtime.tree().contains(*id))
            || entry
                .items
                .iter()
                .any(|i| !self.runtime.tree().contains(i.host))
        {
            return Err(invalid("StepProgress required content was removed"));
        }
        let p = entry.parts;
        if self.runtime.tree().parent(p.viewer.viewport) != Some(p.container)
            || self.runtime.tree().parent(p.viewer.content) != Some(p.viewer.viewport)
            || entry
                .items
                .iter()
                .any(|item| self.runtime.tree().parent(item.host) != Some(p.viewer.content))
        {
            return Err(invalid(
                "StepProgress required parts must remain in their owned hosts",
            ));
        }
        Ok(())
    }
    pub(super) fn apply_step_progress_value(
        &mut self,
        id: WidgetId,
        value: StepProgressValue,
    ) -> Result<(), ControlError> {
        self.check_step_progress_parts(id)?;
        let entry = &self.step_progresses.entries[&id];
        let label = entry.label.clone();
        let parent = entry.parts.viewer.content;
        let old = entry.items.clone();
        self.prepare_step_progress(&label, &value)?;
        let mut created = Vec::new();
        let mut items = Vec::new();
        for step in &value.steps {
            if let Some(item) = old.iter().find(|i| i.id == step.id) {
                items.push(item.clone());
            } else {
                let result = self
                    .transparent_panel(
                        parent,
                        LayoutStyle {
                            width: Length::Percent(1.0 / value.steps.len() as f32),
                            height: Length::Percent(1.0),
                            flex_shrink: 0.0,
                            ..Default::default()
                        },
                    )
                    .map(|host| {
                        created.push(host);
                        self.set_role(host, Role::Group);
                        Item {
                            id: step.id.clone(),
                            host,
                        }
                    });
                match result {
                    Ok(item) => {
                        items.push(item);
                    }
                    Err(error) => {
                        for host in created {
                            self.remove(host)?;
                        }
                        return Err(error);
                    }
                }
            }
        }
        for (index, (step, item)) in value.steps.iter().zip(&items).enumerate() {
            self.edit_props(item.host, |p| {
                p.style.width = Length::Percent(1.0 / value.steps.len() as f32);
            })?;
            self.controls.get_mut(&item.host).unwrap().feedback =
                Some(appearance::FeedbackPart::Step(id, index));
            self.set_automation_name(item.host, accessible(index, value.steps.len(), step))?;
        }
        if self
            .runtime
            .tree()
            .children(parent)
            .unwrap()
            .iter()
            .copied()
            .ne(items.iter().map(|i| i.host))
        {
            self.runtime.apply(Mutation::Batch(
                items
                    .iter()
                    .map(|i| Mutation::Reparent {
                        node: i.host,
                        parent,
                    })
                    .collect(),
            ))?;
        }
        self.set_automation_name(id, summary(&label, &value))?;
        let entry = self.step_progresses.entries.get_mut(&id).unwrap();
        entry.reveal |= entry.value.current != value.current
            || entry
                .items
                .iter()
                .map(|item| &item.id)
                .ne(items.iter().map(|item| &item.id));
        entry.value = value;
        entry.items = items;
        for item in old {
            if !self.step_progresses.entries[&id]
                .items
                .iter()
                .any(|i| i.id == item.id)
            {
                self.remove(item.host)?;
            }
        }
        self.scene_dirty = true;
        Ok(())
    }
    pub(super) fn preflight_step_progress_removal(&self, id: WidgetId) -> Result<(), ControlError> {
        if self.step_progresses.entries.values().any(|e| {
            [e.parts.viewer.viewport, e.parts.viewer.content].contains(&id)
                || e.items.iter().any(|i| i.host == id)
                || (e.wizard.is_some() && e.parts.container == id)
        }) {
            return Err(invalid(
                "Remove the owner of StepProgress instead of its required content",
            ));
        }
        Ok(())
    }
    pub(super) fn prune_step_progresses(&mut self) {
        self.step_progresses
            .entries
            .retain(|id, _| self.runtime.tree().contains(*id));
    }
    pub(super) fn paint_step_progress(
        &mut self,
        owner: WidgetId,
        index: usize,
        bounds: Rect,
        clip: Rect,
    ) -> Result<(), ControlError> {
        let Some(clip) = bounds.intersection(clip) else {
            return Ok(());
        };
        let value = &self.step_progresses.entries[&owner].value;
        let step = &value.steps[index];
        let current = step.id == value.current;
        let tokens = self.theme.tokens();
        let accent = tokens.focus;
        let outline = if self.theme.is_high_contrast() {
            tokens.text
        } else {
            self.theme.chrome().control_bottom_border
        };
        let muted = if self.theme.is_high_contrast() {
            tokens.text
        } else {
            tokens.muted
        };
        let cx = bounds.x + bounds.width * 0.5;
        let compact = bounds.height < 64.;
        let cy = bounds.y
            + if compact {
                bounds.height * 0.5
            } else {
                (bounds.height - 22.) * 0.5 - 2.
            };
        let radius = 14.0_f32.min(bounds.width * 0.5).min(bounds.height * 0.5);
        let disk = Rect::new(cx - radius, cy - radius, radius * 2., radius * 2.);
        let segment = (bounds.width * 0.5 - radius - 8.).max(0.);
        // Only join consecutive, visited steps with accent. A skipped branch
        // is not a completed transition, even if it precedes the current step.
        let joined = |a: usize, b: usize| {
            let a = &value.steps[a];
            let b = &value.steps[b];
            if a.state == StepState::Completed
                && (b.state == StepState::Completed || b.id == value.current)
            {
                accent
            } else {
                outline
            }
        };
        if index > 0 {
            fill_clipped(
                &mut self.scene,
                Rect::new(bounds.x, cy - 1., segment, 2.),
                clip,
                joined(index - 1, index),
            );
        }
        if index + 1 < value.steps.len() {
            fill_clipped(
                &mut self.scene,
                Rect::new(cx + radius + 8., cy - 1., segment, 2.),
                clip,
                joined(index, index + 1),
            );
        }
        let danger = if self.theme.is_high_contrast() {
            tokens.text
        } else {
            self.theme.indicator_colors().danger
        };
        let fill = match step.state {
            StepState::Error => Some(danger),
            StepState::Current | StepState::Completed => Some(accent),
            _ => None,
        };
        if current {
            self.scene.ellipse(
                Rect::new(disk.x - 4., disk.y - 4., disk.width + 8., disk.height + 8.),
                clip,
                Some(1.5),
                fill.unwrap_or(accent),
            );
        }
        let ink = if let Some(fill) = fill {
            self.scene.ellipse(disk, clip, None, fill);
            Theme::on_fill(fill)
        } else {
            self.scene.ellipse(disk, clip, Some(1.5), outline);
            muted
        };
        let mark = match step.state {
            StepState::Completed => Some(appearance::StatusMark::Good),
            StepState::Error => Some(appearance::StatusMark::Danger),
            StepState::Skipped => Some(appearance::StatusMark::Neutral),
            _ => None,
        };
        if let Some(mark) = mark {
            appearance::state_symbol(
                &mut self.scene,
                mark,
                Rect::new(cx - 10., cy - 10., 20., 20.),
                clip,
                ink,
            );
        } else {
            let mut run = TextRun::new((index + 1).to_string(), disk, ink, 13.);
            run.weight = 600;
            centered_text(&mut self.engine, &mut self.scene, run, clip)?;
        }
        if !compact {
            let area = Rect::new(bounds.x + 5., cy + 18., (bounds.width - 10.).max(0.), 22.);
            let color = if current || step.state == StepState::Completed {
                tokens.text
            } else {
                muted
            };
            let mut run = TextRun::new(&step.title, area, color, 14.);
            run.weight = if current { 600 } else { 400 };
            centered_text(&mut self.engine, &mut self.scene, run, clip)?;
        }
        Ok(())
    }
    pub(super) fn sync_step_progress_layout(&mut self) -> Result<(), ControlError> {
        let owners: Vec<_> = self.step_progresses.entries.keys().copied().collect();
        for owner in owners {
            self.check_step_progress_parts(owner)?;
            let e = &self.step_progresses.entries[&owner];
            let Some(viewport) = self.runtime.bounds(e.parts.viewer.viewport) else {
                continue;
            };
            let viewer = e.parts.viewer;
            let count = e.items.len();
            let reveal = e.reveal || e.last_viewport_width != viewport.width;
            let current = e
                .value
                .steps
                .iter()
                .position(|s| s.id == e.value.current)
                .unwrap();
            // Use whole slots so an automatic reveal never cuts a neighbouring marker in half.
            let slots = ((viewport.width / 188.).floor() as usize).clamp(1, count);
            let pitch = viewport.width / slots as f32;
            let width = if slots == count {
                viewport.width
            } else {
                pitch * count as f32
            };
            self.set_scroll_extent_size(viewer.viewport, Size::new(width, viewport.height))?;
            if reveal && viewport.width > 0.0 {
                let first = current.saturating_sub(slots / 2).min(count - slots);
                self.scroll_to_point(viewer.viewport, Point::new(first as f32 * pitch, 0.))?;
                self.step_progresses.entries.get_mut(&owner).unwrap().reveal = false;
            }
            self.step_progresses
                .entries
                .get_mut(&owner)
                .unwrap()
                .last_viewport_width = viewport.width;
        }
        Ok(())
    }
}
fn centered_text(
    engine: &mut TextEngine,
    scene: &mut Scene,
    mut run: TextRun,
    clip: Rect,
) -> Result<(), ControlError> {
    let Some(clip) = run.bounds.intersection(clip) else {
        return Ok(());
    };
    run.wrap = false;
    run.align = TextAlign::Center;
    run.clip = clip;
    let mut fitted = engine
        .fit_text(&run, &[], TextTrimming::CharacterEllipsis, Some(1))
        .map_err(|e| ControlError::Text(e.to_string()))?;
    fitted.run.bounds.y += (run.bounds.height - fitted.measured.height).max(0.) * 0.5;
    scene.text(fitted.run);
    Ok(())
}
fn accessible(index: usize, count: usize, step: &StepProgressItem) -> String {
    format!(
        "Шаг {} из {}: {} — {}",
        index + 1,
        count,
        step.title,
        state_label(step.state)
    )
}
fn summary(label: &str, value: &StepProgressValue) -> String {
    let index = value
        .steps
        .iter()
        .position(|s| s.id == value.current)
        .unwrap();
    format!(
        "{label}. {}",
        accessible(index, value.steps.len(), &value.steps[index])
    )
}
fn state_label(state: StepState) -> &'static str {
    match state {
        StepState::Upcoming => "Предстоит",
        StepState::Current => "Текущий шаг",
        StepState::Completed => "Завершён",
        StepState::Error => "Ошибка проверки",
        StepState::Skipped => "Пропущен",
    }
}
