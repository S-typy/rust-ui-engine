use super::common::*;
use crate::{
    ButtonChrome, CommandId, ControlError, Controls, IconSymbol, TreeControlSettings,
    TreeSourceHandle,
};
use rust_desktop_ui_core::{
    Axis, Color, InputEvent, Key, LayoutKind, LayoutStyle, Length, Mutation, Point, Rect, Scene,
    StrokeSegment, WidgetId,
};
use rust_desktop_ui_data::*;
use rust_desktop_ui_treegrid::{ColumnId, GridColumn, IndexedTreeSource, RowKey, TreeNode};
use std::{
    cell::RefCell,
    collections::{BTreeMap, VecDeque},
    rc::Rc,
};
#[derive(Clone, Debug)]
pub struct GanttDraft {
    pub task: GanttTask,
    revision: u64,
    generation: u64,
}
#[derive(Clone, Copy, Debug)]
enum Action {
    Edit,
    Create,
    Apply,
    Cancel,
    Move(i64),
    Shift(i64),
    Resize(i64),
    Select(GanttTaskId),
    Zoom(f64),
    Pan(f64),
    Fit,
}
#[derive(Clone, Debug, PartialEq)]
pub struct GanttBar {
    pub task: GanttTaskId,
    pub bounds: Rect,
    pub critical: bool,
    pub progress_percent: u8,
}
/// The existing Tree control owns rows, expansion, selection and scroll anchor.
/// Timeline bars materialize precisely those rows and share their stable keys.
pub struct GanttControl {
    pub container: WidgetId,
    pub tree: WidgetId,
    pub timeline: WidgetId,
    pub title_editor: WidgetId,
    pub start_editor: WidgetId,
    pub duration_editor: WidgetId,
    pub progress_editor: WidgetId,
    pub deadline_editor: WidgetId,
    pub status: WidgetId,
    plan: GanttPlan,
    generation: u64,
    source: Rc<RefCell<IndexedTreeSource>>,
    body: WidgetId,
    editor: WidgetId,
    draft: Option<GanttDraft>,
    selected: Option<GanttTaskId>,
    actions: Rc<RefCell<VecDeque<Action>>>,
    commands: Vec<CommandId>,
    bars: BTreeMap<GanttTaskId, (WidgetId, CommandId)>,
    geometry: Vec<GanttBar>,
    time_zoom: f64,
    time_offset: f64,
}
fn nodes(plan: &GanttPlan) -> Vec<TreeNode> {
    plan.tree_order()
        .iter()
        .map(|(id, _)| {
            let t = plan.task(*id).unwrap();
            TreeNode::new(
                RowKey(id.0),
                t.parent.map(|id| RowKey(id.0)),
                t.title.clone(),
            )
        })
        .collect()
}
fn button(
    ui: &mut Controls,
    parent: WidgetId,
    label: &str,
    action: Action,
    queue: &Rc<RefCell<VecDeque<Action>>>,
    id: String,
    style: LayoutStyle,
) -> Result<(WidgetId, CommandId), ControlError> {
    let id = CommandId(id);
    ui.commands_mut().register(id.clone(), label);
    let q = queue.clone();
    ui.commands_mut().on_execute(&id, move || {
        let mut q = q.borrow_mut();
        if q.len() < 128 {
            q.push_back(action);
        }
    });
    let b = ui.button(parent, label, Some(id.clone()), style)?;
    Ok((b, id))
}
impl GanttControl {
    pub fn mount(
        ui: &mut Controls,
        parent: WidgetId,
        plan: GanttPlan,
        mut style: LayoutStyle,
    ) -> Result<Self, ControlError> {
        style.kind = LayoutKind::Stack(Axis::Vertical);
        style.gap = 6.0;
        let container = ui.transparent_panel(parent, style)?;
        let actions = Rc::new(RefCell::new(VecDeque::new()));
        let mut commands = Vec::new();
        let toolbar = planner_group(ui, container, false)?;
        for (i, (label, action)) in [
            ("Создать", Action::Create),
            ("Изменить", Action::Edit),
            ("Выше", Action::Move(-1)),
            ("Ниже", Action::Move(1)),
            ("−1 час", Action::Shift(-3600)),
            ("+1 час", Action::Shift(3600)),
            ("Короче", Action::Resize(-3600)),
            ("Дольше", Action::Resize(3600)),
            ("Масштаб +", Action::Zoom(2.0)),
            ("Масштаб −", Action::Zoom(0.5)),
            ("Влево", Action::Pan(-0.25)),
            ("Вправо", Action::Pan(0.25)),
            ("Весь проект", Action::Fit),
        ]
        .into_iter()
        .enumerate()
        {
            let (widget, cmd) = button(
                ui,
                toolbar,
                label,
                action,
                &actions,
                format!("planner.gantt.{container:?}.{i}"),
                LayoutStyle::default(),
            )?;
            let icon = match i {
                0 => Some(IconSymbol::Add),
                1 => Some(IconSymbol::Edit),
                2 => Some(IconSymbol::ChevronUp),
                3 => Some(IconSymbol::ChevronDown),
                10 => Some(IconSymbol::ChevronLeft),
                11 => Some(IconSymbol::ChevronRight),
                _ => None,
            };
            let chrome = match i {
                0 => ButtonChrome::Primary,
                8 | 9 => ButtonChrome::Standard,
                _ => ButtonChrome::Flat,
            };
            planner_button(ui, widget, label, chrome, icon)?;
            commands.push(cmd);
        }
        let body = ui.transparent_panel(
            container,
            LayoutStyle {
                kind: LayoutKind::Overlay,
                width: Length::Percent(1.0),
                height: Length::Px(440.0),
                ..Default::default()
            },
        )?;
        let source = Rc::new(RefCell::new(
            IndexedTreeSource::new(nodes(&plan)).map_err(error)?,
        ));
        let tree = ui.tree_grid(
            body,
            TreeSourceHandle::from_shared(source.clone()),
            TreeControlSettings {
                columns: vec![GridColumn::new(ColumnId(0), "Задачи", 270.0)],
                ..Default::default()
            },
            position(Rect::new(0.0, 0.0, 280.0, 440.0)),
        )?;
        for (id, _) in plan.tree_order() {
            if plan.tasks().any(|t| t.parent == Some(*id)) {
                ui.tree_set_expanded(tree, RowKey(id.0), true)?;
            }
        }
        let timeline = ui.transparent_panel(
            body,
            LayoutStyle {
                kind: LayoutKind::Overlay,
                ..position(Rect::new(286.0, 0.0, 700.0, 440.0))
            },
        )?;
        let mut props = ui
            .runtime
            .tree()
            .node(timeline)
            .ok_or_else(|| error("missing task timeline"))?
            .props
            .clone();
        props.clip = true;
        ui.runtime.apply(Mutation::SetProps {
            node: timeline,
            props,
        })?;
        let editor = planner_group(ui, container, true)?;
        let row = stack(ui, editor)?;
        let title_editor = field(ui, row, "Задача", "Название задачи", 226.)?;
        let start_editor = field(
            ui,
            row,
            "Начало не ранее · UTC",
            "Не начинать раньше UTC: ДД.ММ.ГГГГ ЧЧ:ММ:СС",
            210.,
        )?;
        let duration_editor = field(
            ui,
            row,
            "Длительность, с",
            "Рабочая длительность в секундах",
            150.,
        )?;
        let progress_editor = field(ui, row, "Готово, %", "Прогресс от 0 до 100 процентов", 114.)?;
        let deadline_editor = field(
            ui,
            row,
            "Крайний срок · UTC",
            "Крайний срок UTC или пусто",
            210.,
        )?;
        let row = stack(ui, editor)?;
        for (i, (label, action)) in [("Применить", Action::Apply), ("Отмена", Action::Cancel)]
            .into_iter()
            .enumerate()
        {
            let (widget, cmd) = button(
                ui,
                row,
                label,
                action,
                &actions,
                format!("planner.gantt.{container:?}.edit.{i}"),
                LayoutStyle::default(),
            )?;
            planner_button(
                ui,
                widget,
                label,
                if i == 0 {
                    ButtonChrome::Primary
                } else {
                    ButtonChrome::Standard
                },
                (i == 0).then_some(IconSymbol::Check),
            )?;
            commands.push(cmd);
        }
        let status = ui.label(
            container,
            "Красным отмечены критические задачи. Заполнение полосы показывает прогресс.",
            LayoutStyle {
                width: Length::Percent(1.0),
                height: Length::Px(48.0),
                ..Default::default()
            },
        )?;
        arrange_planner(ui, container, &[toolbar, body, editor, status], 1)?;
        set_visible(ui, editor, false)?;
        Ok(Self {
            container,
            tree,
            timeline,
            title_editor,
            start_editor,
            duration_editor,
            progress_editor,
            deadline_editor,
            status,
            plan,
            generation: 0,
            source,
            body,
            editor,
            draft: None,
            selected: None,
            actions,
            commands,
            bars: BTreeMap::new(),
            geometry: Vec::new(),
            time_zoom: 1.0,
            time_offset: 0.0,
        })
    }
    pub fn plan(&self) -> &GanttPlan {
        &self.plan
    }
    /// Relative project viewport: zoom 1..64 and offset in project fractions.
    /// Does not change accepted data, draft, row selection or vertical anchor.
    pub fn time_view(&self) -> (f64, f64) {
        (self.time_zoom, self.time_offset)
    }
    pub fn set_time_view(&mut self, zoom: f64, offset: f64) -> Result<(), ControlError> {
        if !zoom.is_finite() || !(1.0..=64.0).contains(&zoom) || !offset.is_finite() {
            return Err(error("Timeline zoom must be finite and between 1 and 64."));
        }
        self.time_zoom = zoom;
        self.time_offset = offset.clamp(0.0, 1.0 - 1.0 / zoom);
        Ok(())
    }
    /// Zoom around a horizontal viewport fraction, preserving the time under it.
    pub fn zoom_at(&mut self, factor: f64, anchor: f64) -> Result<(), ControlError> {
        if !factor.is_finite() || factor <= 0.0 || !anchor.is_finite() {
            return Err(error("Zoom factor must be positive and the anchor finite."));
        }
        let anchor = anchor.clamp(0.0, 1.0);
        let position = self.time_offset + anchor / self.time_zoom;
        let zoom = (self.time_zoom * factor).clamp(1.0, 64.0);
        self.set_time_view(zoom, position - anchor / zoom)
    }
    fn composing(&self, ui: &Controls) -> bool {
        composing(
            ui,
            &[
                self.title_editor,
                self.start_editor,
                self.duration_editor,
                self.progress_editor,
                self.deadline_editor,
            ],
        )
    }
    pub fn selected(&self) -> Option<GanttTaskId> {
        self.selected
    }
    pub fn scroll_anchor(
        &self,
        ui: &Controls,
    ) -> Result<rust_desktop_ui_treegrid::TreeScrollAnchor, ControlError> {
        Ok(ui
            .tree_model(self.tree)
            .ok_or_else(|| error("missing task tree"))?
            .capture_scroll_anchor(&*self.source.borrow()))
    }
    pub fn draft(&self) -> Option<&GanttDraft> {
        self.draft.as_ref()
    }
    pub fn draft_mut(&mut self) -> Option<&mut GanttDraft> {
        self.draft.as_mut()
    }
    pub fn geometry(&self) -> &[GanttBar] {
        &self.geometry
    }
    pub fn bar_widget(&self, id: GanttTaskId) -> Option<WidgetId> {
        self.bars.get(&id).map(|v| v.0)
    }
    pub fn select(
        &mut self,
        ui: &mut Controls,
        id: Option<GanttTaskId>,
    ) -> Result<(), ControlError> {
        if id.is_some_and(|id| self.plan.task(id).is_none()) {
            return Err(error("unknown task selection"));
        }
        ui.set_tree_selected_key(self.tree, id.map(|id| RowKey(id.0)))?;
        self.selected = id;
        self.selection_status(ui)
    }

    fn selection_status(&self, ui: &mut Controls) -> Result<(), ControlError> {
        if let Some(id) = self.selected
            && let Some(task) = self.plan.task(id)
            && let Some(p) = self.plan.placement(id)
        {
            let mut message = format!(
                "{} · {} — {} · {}% · {}",
                task.title,
                utc_text(p.start),
                utc_text(p.end),
                task.progress_percent,
                if p.critical {
                    "Критическая задача".into()
                } else {
                    format!("Резерв {} с", p.slack_work_seconds)
                }
            );
            if let Some(deadline) = task.finish_not_after {
                message.push_str(&format!(" · Срок {}", utc_text(deadline)));
            }
            ui.set_label(self.status, message)?;
        }
        Ok(())
    }
    /// A fully validated plan is projected without replacing Tree or stable keys.
    /// An open draft keeps its original revision and fails on a conflicting apply.
    pub fn replace_plan(&mut self, ui: &mut Controls, plan: GanttPlan) -> Result<(), ControlError> {
        let rows = nodes(&plan);
        let generation = if self.plan != plan {
            self.generation
                .checked_add(1)
                .ok_or_else(|| error("plan source generation exhausted"))?
        } else {
            self.generation
        };
        self.source.borrow_mut().replace(rows).map_err(error)?;
        self.plan = plan;
        self.generation = generation;
        ui.tree_refresh(self.tree)?;
        if self.selected.is_some_and(|id| self.plan.task(id).is_none()) {
            self.selected = None;
        }
        ui.set_tree_selected_key(self.tree, self.selected.map(|id| RowKey(id.0)))?;
        Ok(())
    }
    pub fn begin_edit(&mut self, ui: &mut Controls) -> Result<(), ControlError> {
        let id = self.selected.ok_or_else(|| error("Выберите задачу."))?;
        let task = self
            .plan
            .task(id)
            .ok_or_else(|| error("Задача удалена."))?
            .clone();
        self.draft = Some(GanttDraft {
            task,
            revision: self.plan.revision(),
            generation: self.generation,
        });
        self.populate(ui)?;
        focus(ui, self.title_editor)
    }
    fn populate(&mut self, ui: &mut Controls) -> Result<(), ControlError> {
        let d = self.draft.as_ref().ok_or_else(|| error("no task draft"))?;
        ui.set_text(self.title_editor, &d.task.title)?;
        ui.set_text(self.start_editor, &utc_text(d.task.start_not_before))?;
        ui.set_text(self.duration_editor, &d.task.work_seconds.to_string())?;
        ui.set_text(self.progress_editor, &d.task.progress_percent.to_string())?;
        ui.set_text(
            self.deadline_editor,
            &d.task.finish_not_after.map(utc_text).unwrap_or_default(),
        )?;
        set_visible(ui, self.editor, true)?;
        ui.set_label(
            self.status,
            "Черновик задачи. Ctrl+Enter сохраняет, Escape отменяет.",
        )
    }
    pub fn cancel(&mut self, ui: &mut Controls) -> Result<(), ControlError> {
        self.draft = None;
        set_visible(ui, self.editor, false)?;
        ui.set_label(self.status, "Изменения задачи отменены.")?;
        focus(ui, self.tree)
    }
    fn read_draft(&mut self, ui: &Controls) -> Result<(), ControlError> {
        let value = |id| {
            ui.document(id)
                .map(|d| d.text())
                .ok_or_else(|| error("missing task editor"))
        };
        let title = value(self.title_editor)?.to_owned();
        let start = parse_utc(value(self.start_editor)?)?;
        let duration = value(self.duration_editor)?.parse::<i64>().map_err(error)?;
        let progress = value(self.progress_editor)?.parse::<u8>().map_err(error)?;
        let text = value(self.deadline_editor)?;
        let deadline = if text.is_empty() {
            None
        } else {
            Some(parse_utc(text)?)
        };
        let d = self.draft.as_mut().ok_or_else(|| error("no task draft"))?;
        d.task.title = title;
        d.task.start_not_before = start;
        d.task.work_seconds = duration;
        d.task.progress_percent = progress;
        d.task.finish_not_after = deadline;
        Ok(())
    }
    pub fn apply(&mut self, ui: &mut Controls) -> Result<(), ControlError> {
        if self.composing(ui) {
            return Err(error("Сначала завершите ввод IME."));
        }
        self.read_draft(ui)?;
        let d = self.draft.as_ref().ok_or_else(|| error("no task draft"))?;
        if d.generation != self.generation {
            return Err(error("task source was replaced during editing"));
        }
        let mut candidate = self.plan.clone();
        candidate
            .put_task(d.revision, d.task.clone())
            .map_err(error)?;
        self.replace_plan(ui, candidate)?;
        self.draft = None;
        set_visible(ui, self.editor, false)?;
        ui.set_label(self.status, "Задача и зависимые сроки пересчитаны.")?;
        focus(ui, self.tree)
    }
    fn reorder(&mut self, ui: &mut Controls, direction: i64) -> Result<(), ControlError> {
        let id = self.selected.ok_or_else(|| error("Выберите задачу."))?;
        let parent = self.plan.task(id).unwrap().parent;
        let mut siblings = self
            .plan
            .tree_order()
            .iter()
            .filter_map(|(id, _)| self.plan.task(*id))
            .filter(|t| t.parent == parent)
            .map(|t| t.id)
            .collect::<Vec<_>>();
        let index = siblings.iter().position(|key| *key == id).unwrap();
        let target = (index as i64 + direction).clamp(0, siblings.len() as i64 - 1) as usize;
        siblings.swap(index, target);
        let mut tasks = self.plan.tasks().cloned().collect::<Vec<_>>();
        for t in &mut tasks {
            if let Some(i) = siblings.iter().position(|id| *id == t.id) {
                t.order = i as i64;
            }
        }
        let mut candidate = self.plan.clone();
        candidate
            .replace(
                candidate.revision(),
                self.plan.calendars().cloned().collect(),
                tasks,
                self.plan.dependencies().to_vec(),
            )
            .map_err(error)?;
        self.replace_plan(ui, candidate)
    }
    fn run(&mut self, ui: &mut Controls, action: Action) -> Result<(), ControlError> {
        match action {
            Action::Zoom(factor) => self.zoom_at(factor, 0.5)?,
            Action::Pan(delta) => {
                self.set_time_view(self.time_zoom, self.time_offset + delta / self.time_zoom)?
            }
            Action::Fit => self.set_time_view(1.0, 0.0)?,
            Action::Select(id) => {
                self.select(ui, Some(id))?;
            }
            Action::Edit => self.begin_edit(ui)?,
            Action::Apply => self.apply(ui)?,
            Action::Cancel => self.cancel(ui)?,
            Action::Move(d) => self.reorder(ui, d)?,
            Action::Shift(delta) | Action::Resize(delta) => {
                if self.draft.is_none() {
                    self.begin_edit(ui)?;
                }
                self.read_draft(ui)?;
                let d = self.draft.as_mut().unwrap();
                if matches!(action, Action::Shift(_)) {
                    d.task.start_not_before =
                        d.task.start_not_before.checked_add(delta).map_err(error)?;
                } else {
                    d.task.work_seconds = d
                        .task
                        .work_seconds
                        .checked_add(delta)
                        .ok_or_else(|| error("duration overflow"))?;
                }
                self.populate(ui)?;
            }
            Action::Create => {
                let id = self
                    .plan
                    .tasks()
                    .map(|t| t.id.0)
                    .max()
                    .unwrap_or(0)
                    .checked_add(1)
                    .ok_or_else(|| error("task identity exhausted"))?;
                let c = self
                    .plan
                    .calendars()
                    .next()
                    .ok_or_else(|| error("Сначала задайте рабочий календарь."))?;
                let task = GanttTask {
                    id: GanttTaskId(id),
                    parent: None,
                    order: id as i64,
                    title: "Новая задача".into(),
                    calendar: c.id,
                    work_seconds: 3600,
                    start_not_before: c.working[0].start,
                    finish_not_after: None,
                    fixed_start: None,
                    progress_percent: 0,
                };
                self.draft = Some(GanttDraft {
                    task,
                    revision: self.plan.revision(),
                    generation: self.generation,
                });
                self.populate(ui)?;
                focus(ui, self.title_editor)?;
            }
        }
        Ok(())
    }
    pub fn process(&mut self, ui: &mut Controls) -> Result<(), ControlError> {
        let selected = ui
            .tree_selected_keys(self.tree)
            .and_then(|ids| ids.first().copied())
            .map(|id| GanttTaskId(id.0));
        if self.selected != selected {
            self.selected = selected;
            self.selection_status(ui)?;
        }
        let actions = self.actions.borrow_mut().drain(..).collect::<Vec<_>>();
        for action in actions {
            if let Err(e) = self.run(ui, action) {
                ui.set_label(self.status, e.to_string())?;
            }
        }
        Ok(())
    }
    pub fn input(&mut self, ui: &mut Controls, event: &InputEvent) -> Result<bool, ControlError> {
        if self.composing(ui) {
            return Ok(false);
        }
        if let InputEvent::Wheel {
            position,
            delta,
            modifiers,
            ..
        } = event
            && ui
                .runtime
                .bounds(self.timeline)
                .is_some_and(|b| b.contains(position.x, position.y))
        {
            if modifiers.control {
                let bounds = ui.runtime.bounds(self.timeline).unwrap();
                self.zoom_at(
                    if delta.y < 0.0 { 2.0 } else { 0.5 },
                    f64::from((position.x - bounds.x - 14.) / (bounds.width - 28.).max(1.)),
                )?;
                return Ok(true);
            }
            if modifiers.shift || delta.x != 0.0 {
                let delta = if modifiers.shift { delta.y } else { delta.x };
                self.set_time_view(
                    self.time_zoom,
                    self.time_offset + f64::from(delta) / 600.0 / self.time_zoom,
                )?;
                return Ok(true);
            }
            let (x, y) = ui
                .tree_model(self.tree)
                .ok_or_else(|| error("missing task tree"))?
                .scroll_offset();
            ui.tree_scroll_to(self.tree, x, y + f64::from(delta.y))?;
            return Ok(true);
        }
        let mut id = ui.runtime.focused();
        let mut inside = false;
        while let Some(current) = id {
            if current == self.container {
                inside = true;
                break;
            }
            id = ui.runtime.tree().parent(current);
        }
        if !inside {
            return Ok(false);
        }
        match event {
            InputEvent::KeyDown {
                key: Key::Escape,
                repeat: false,
                ..
            } if self.draft.is_some() => {
                self.cancel(ui)?;
                Ok(true)
            }
            InputEvent::KeyDown {
                key: Key::Enter,
                modifiers,
                repeat: false,
            } if modifiers.control && self.draft.is_some() => {
                if let Err(e) = self.apply(ui) {
                    ui.set_label(self.status, e.to_string())?;
                }
                Ok(true)
            }
            _ => Ok(false),
        }
    }
    pub fn refresh(&mut self, ui: &mut Controls) -> Result<bool, ControlError> {
        for i in 1..=7 {
            ui.commands_mut().set_enabled(
                &self.commands[i],
                self.selected.is_some() || (i >= 4 && self.draft.is_some()),
            );
        }
        let (zoom, offset) = self.time_view();
        for (i, enabled) in [
            (8, zoom < 64.),
            (9, zoom > 1.),
            (10, offset > 0.),
            (11, offset + 1. / zoom < 1.),
            (12, zoom > 1.),
        ] {
            ui.commands_mut().set_enabled(&self.commands[i], enabled);
        }
        let Some(body) = ui.runtime.bounds(self.body) else {
            return Ok(false);
        };
        let tree_width = (body.width * 0.3).clamp(150.0, 300.0);
        let mut changed = set_style(
            ui,
            self.tree,
            position(Rect::new(0.0, 0.0, tree_width, body.height)),
        )?;
        changed |= set_style(
            ui,
            self.timeline,
            LayoutStyle {
                kind: LayoutKind::Overlay,
                ..position(Rect::new(
                    tree_width,
                    0.0,
                    (body.width - tree_width).max(1.0),
                    body.height,
                ))
            },
        )?;
        if changed {
            return Ok(true);
        }
        let bounds = ui
            .runtime
            .bounds(self.timeline)
            .ok_or_else(|| error("missing task timeline"))?;
        let frame = ui
            .tree_frame(self.tree)
            .ok_or_else(|| error("missing task frame"))?;
        let rows = frame.semantics.rows.clone();
        let column_width = frame
            .header_bounds
            .map_or(tree_width, |b| b.width)
            .clamp(48., tree_width);
        if ui
            .tree_model(self.tree)
            .and_then(|model| model.columns().iter().find(|c| c.id == ColumnId(0)))
            .is_some_and(|column| (column.width - column_width).abs() > 0.01)
        {
            ui.tree_resize_column(self.tree, ColumnId(0), column_width)?;
            changed = true;
        }
        let min = self
            .plan
            .tasks()
            .filter_map(|t| self.plan.placement(t.id).map(|p| p.start.0))
            .min()
            .unwrap_or(0);
        let max = self
            .plan
            .tasks()
            .filter_map(|t| self.plan.placement(t.id).map(|p| p.end.0))
            .max()
            .unwrap_or(1);
        let axis = TimeAxis {
            start: min,
            span: (i128::from(max) - i128::from(min)).max(1) as f64,
            zoom: self.time_zoom,
            offset: self.time_offset,
            width: bounds.width,
        };
        let mut geometry = Vec::new();
        let mut paint = Scene::default();
        let theme = ui.theme();
        let tokens = theme.tokens();
        let contrast = theme.is_high_contrast();
        let edge = if contrast {
            tokens.text
        } else {
            mix(tokens.surface, tokens.text, 0.16)
        };
        paint.fill(bounds, tokens.surface);
        for (index, row) in rows.iter().enumerate() {
            let selected = self.selected == Some(GanttTaskId(row.key.0));
            if let Some(b) = Rect::new(bounds.x, row.bounds.y, bounds.width, row.bounds.height)
                .intersection(bounds)
            {
                if selected {
                    paint.fill(
                        b,
                        if contrast {
                            tokens.surface
                        } else {
                            mix(tokens.surface, tokens.focus, 0.12)
                        },
                    );
                    paint.fill(Rect::new(b.x, b.y, 3., b.height), tokens.focus);
                } else if index % 2 != 0 && !contrast {
                    paint.fill(b, mix(tokens.surface, tokens.text, 0.022));
                }
                paint.fill(Rect::new(b.x, b.y + b.height - 1., b.width, 1.), edge);
            }
        }
        axis.paint(ui, &mut paint, bounds, edge)?;
        for row in rows {
            let id = GanttTaskId(row.key.0);
            let Some(p) = self.plan.placement(id) else {
                continue;
            };
            let t = self.plan.task(id).unwrap();
            let y = row.bounds.y - bounds.y;
            let b = Rect::new(
                axis.x(p.start.0),
                y + 3.0,
                (axis.x(p.end.0) - axis.x(p.start.0)).max(4.0),
                (row.bounds.height - 6.0).max(4.0),
            );
            geometry.push(GanttBar {
                task: id,
                bounds: b,
                critical: p.critical,
                progress_percent: t.progress_percent,
            });
        }
        let obsolete = self
            .bars
            .keys()
            .filter(|id| !geometry.iter().any(|b| b.task == **id))
            .copied()
            .collect::<Vec<_>>();
        for id in obsolete {
            let (widget, command) = self.bars.remove(&id).unwrap();
            ui.remove(widget)?;
            ui.commands_mut().unregister(&command);
            changed = true;
        }
        for bar in &geometry {
            let t = self.plan.task(bar.task).unwrap();
            let widget = if let Some((widget, _)) = self.bars.get(&bar.task) {
                *widget
            } else {
                let (widget, command) = button(
                    ui,
                    self.timeline,
                    &t.title,
                    Action::Select(bar.task),
                    &self.actions,
                    format!("planner.gantt.{:?}.task.{}", self.container, bar.task.0),
                    position(bar.bounds),
                )?;
                self.bars.insert(bar.task, (widget, command));
                changed = true;
                widget
            };
            changed |= set_style(ui, widget, position(bar.bounds))?;
            let id = &self.bars[&bar.task].1;
            if ui.commands().label(id) != Some(t.title.as_str()) {
                ui.commands_mut().register(id.clone(), &t.title);
                let queue = self.actions.clone();
                let task = bar.task;
                ui.commands_mut().on_execute(id, move || {
                    let mut q = queue.borrow_mut();
                    if q.len() < 128 {
                        q.push_back(Action::Select(task));
                    }
                });
            }
            let ink = if bar.critical && !contrast {
                theme.indicator_colors().danger
            } else {
                tokens.focus
            };
            ui.set_label(widget, "")?;
            accent(ui, widget, ink, self.selected == Some(bar.task))?;
            let p = self.plan.placement(bar.task).unwrap();
            ui.set_automation_name(
                widget,
                format!(
                    "{}; {} — {}; {}%; {}; срок {}; {}",
                    t.title,
                    utc_text(p.start),
                    utc_text(p.end),
                    t.progress_percent,
                    if p.critical {
                        "Критическая задача"
                    } else {
                        "Есть резерв"
                    },
                    t.finish_not_after
                        .map(utc_text)
                        .unwrap_or_else(|| "не задан".into()),
                    if self.selected == Some(bar.task) {
                        "Выбрана"
                    } else {
                        "Не выбрана"
                    }
                ),
            )?;
            if let Some(b) = ui.runtime.bounds(widget) {
                let mut paint = Scene::default();
                if b.width > 4. && t.progress_percent > 0 {
                    paint.rounded_fill(
                        Rect::new(
                            b.x + 2.,
                            b.y + b.height - 5.,
                            (b.width - 4.) * f32::from(t.progress_percent) / 100.,
                            3.,
                        ),
                        b,
                        1.5,
                        ink,
                    );
                }
                if let Some(visible) = b.intersection(bounds) {
                    let percent = format!("{}%", t.progress_percent);
                    let size = ui.measure_styled_text(
                        &percent,
                        256.,
                        crate::TextStyle {
                            font_size: Some(12.),
                            font_weight: Some(600),
                            wrap: false,
                            ..Default::default()
                        },
                    )?;
                    if visible.width >= size.width + 9. && visible.height >= size.height + 4. {
                        line(
                            ui,
                            &mut paint,
                            &percent,
                            Rect::new(
                                visible.x + (visible.width - size.width) * 0.5,
                                visible.y,
                                size.width + 2.,
                                visible.height - 3.,
                            ),
                            tokens.text,
                            12.,
                            600,
                        )?;
                    }
                }
                ui.set_custom_scene(widget, paint)?;
            }
        }
        for dep in self.plan.dependencies() {
            let a = geometry.iter().find(|b| b.task == dep.predecessor);
            let b = geometry.iter().find(|b| b.task == dep.successor);
            if let (Some(a), Some(b)) = (a, b) {
                let connected = self.selected == Some(a.task) || self.selected == Some(b.task);
                let ink = if connected {
                    tokens.focus
                } else if contrast {
                    tokens.text
                } else if a.critical && b.critical {
                    theme.indicator_colors().danger
                } else {
                    tokens.muted
                };
                let segments =
                    dependency_path(a.bounds, b.bounds, dep.kind, Point::new(bounds.x, bounds.y));
                paint.stroke_path(&segments, bounds, if connected { 2. } else { 1.35 }, ink);
            }
        }
        ui.set_custom_scene(self.timeline, paint)?;
        changed |= geometry != self.geometry;
        self.geometry = geometry;
        Ok(changed)
    }
    pub fn unmount(self, ui: &mut Controls) -> Result<(), ControlError> {
        for id in self
            .commands
            .into_iter()
            .chain(self.bars.into_values().map(|v| v.1))
        {
            ui.commands_mut().unregister(&id);
        }
        ui.remove(self.container)
    }
}

/// UTC projection shared by bars, labelled ticks and day boundaries.
struct TimeAxis {
    start: i64,
    span: f64,
    zoom: f64,
    offset: f64,
    width: f32,
}
impl TimeAxis {
    fn x(&self, instant: i64) -> f32 {
        14. + ((((i128::from(instant) - i128::from(self.start)) as f64 / self.span) - self.offset)
            * self.zoom) as f32
            * (self.width - 28.).max(1.)
    }
    fn ticks(&self) -> Vec<(f32, String)> {
        let left = i128::from(self.start) + (self.span * self.offset).floor() as i128;
        let right = left + (self.span / self.zoom).ceil() as i128;
        let minimum = self.span / self.zoom * 74. / f64::from((self.width - 28.).max(1.));
        let step = [
            1, 5, 10, 15, 30, 60, 300, 600, 900, 1800, 3600, 7200, 10800, 21600, 43200, 86400,
            172800, 604800, 1209600,
        ]
        .into_iter()
        .find(|&n| n as f64 >= minimum);
        let mut ticks = Vec::new();
        let mut push = |v: i128, step: i128| {
            let Ok(seconds) = i64::try_from(v) else {
                return;
            };
            let Ok(stamp) = ScheduleInstant(seconds).utc() else {
                return;
            };
            let d = stamp.date();
            let time = stamp.time();
            let label = if step == 0 {
                format!("{:02}.{:04}", d.month(), d.year())
            } else if step < 60 {
                format!(
                    "{:02}:{:02}:{:02}",
                    time.hour(),
                    time.minute(),
                    time.second()
                )
            } else if step < 86400 && v.rem_euclid(86400) != 0 {
                format!("{:02}:{:02}", time.hour(), time.minute())
            } else {
                format!("{} {:02}.{:02}", weekday(d), d.day(), d.month())
            };
            ticks.push((self.x(seconds), label));
        };
        if let Some(step) = step {
            let origin = if step >= 604800 { 4 * 86400 } else { 0 };
            let mut tick = left + (origin - left).rem_euclid(step);
            while tick <= right {
                push(tick, step);
                tick += step;
            }
        } else if let Ok(seconds) = i64::try_from(left)
            && let Ok(local) = ScheduleInstant(seconds).utc()
        {
            let months = [
                1, 2, 3, 6, 12, 24, 60, 120, 240, 600, 1200, 6000, 12000, 120000,
            ]
            .into_iter()
            .find(|n| f64::from(*n) * 28. * 86400. >= minimum)
            .unwrap_or(120000);
            let d = local.date();
            let month = i32::from(d.year()) * 12 + i32::from(d.month()) - 1;
            let mut cursor = month + (-month).rem_euclid(months);
            while cursor < 120000 {
                let Ok(first) = DateValue::new((cursor / 12) as u16, (cursor % 12 + 1) as u8, 1)
                else {
                    break;
                };
                let Ok(midnight) = TimeValue::new(0, 0, 0, 0) else {
                    break;
                };
                let Ok(date) = ScheduleInstant::from_utc(first, midnight) else {
                    break;
                };
                let tick = i128::from(date.0);
                if tick > right {
                    break;
                }
                if tick >= left {
                    push(tick, 0);
                }
                cursor += months;
            }
        }
        ticks
    }

    fn paint(
        &self,
        ui: &mut Controls,
        scene: &mut Scene,
        b: Rect,
        edge: Color,
    ) -> Result<(), ControlError> {
        let t = ui.theme().tokens();
        let contrast = ui.theme().is_high_contrast();
        let header = Rect::new(b.x, b.y, b.width, b.height.min(32.));
        scene.fill(
            header,
            if contrast {
                t.surface
            } else {
                mix(t.surface, t.text, 0.045)
            },
        );
        let mut previous = b.x;
        for (x, label) in self.ticks() {
            let x = x + b.x;
            if x < b.x || x >= b.x + b.width {
                continue;
            }
            scene.fill(Rect::new(x, b.y, 1., b.height), edge);
            if b.width < 72. {
                continue;
            }
            let width = ui
                .measure_styled_text(
                    &label,
                    256.,
                    crate::TextStyle {
                        font_size: Some(12.),
                        font_weight: Some(500),
                        wrap: false,
                        ..Default::default()
                    },
                )?
                .width
                .ceil()
                + 2.;
            if width + 8. > b.width {
                continue;
            }
            let left = (x - width * 0.5).clamp(b.x + 3., b.x + b.width - width - 3.);
            if left < previous {
                continue;
            }
            line(
                ui,
                scene,
                &label,
                Rect::new(left, b.y, width, header.height),
                t.text,
                12.,
                500,
            )?;
            previous = left + width + 6.;
        }
        if previous == b.x && b.width >= 56. {
            let first = (i128::from(self.start) + (self.span * self.offset) as i128)
                .clamp(i128::from(i64::MIN), i128::from(i64::MAX));
            line(
                ui,
                scene,
                &utc_text(ScheduleInstant(first as i64)),
                Rect::new(b.x + 8., b.y, b.width - 12., header.height),
                t.text,
                12.,
                500,
            )?;
        }
        scene.fill(Rect::new(b.x, b.y + header.height - 1., b.width, 1.), edge);
        scene.fill(Rect::new(b.x, b.y, 1., b.height), edge);
        Ok(())
    }
}

pub(super) fn dependency_path(
    a: Rect,
    b: Rect,
    kind: GanttDependencyKind,
    origin: Point,
) -> Vec<StrokeSegment> {
    let from_end = matches!(
        kind,
        GanttDependencyKind::FinishStart | GanttDependencyKind::FinishFinish
    );
    let to_end = matches!(
        kind,
        GanttDependencyKind::FinishFinish | GanttDependencyKind::StartFinish
    );
    let port = |r: Rect, end: bool| {
        Point::new(
            origin.x + r.x + if end { r.width } else { 0. },
            origin.y + r.y + r.height * 0.5,
        )
    };
    let from = port(a, from_end);
    let to = port(b, to_end);
    let s = if from_end { 1. } else { -1. };
    let t = if to_end { 1. } else { -1. };
    let mut points = vec![from];
    if s == t || (to.x - from.x) * s >= 16. {
        let mid = if s != t {
            (from.x + to.x) * 0.5
        } else if s > 0. {
            from.x.max(to.x) + 9.
        } else {
            from.x.min(to.x) - 9.
        };
        points.extend([Point::new(mid, from.y), Point::new(mid, to.y)]);
    } else {
        // Use the gap beside the source row to turn around overlapping bars.
        let y = from.y + (to.y - from.y).signum() * (a.height * 0.5 + 3.);
        let x1 = from.x + s * 8.;
        let x2 = to.x + t * 8.;
        points.extend([
            Point::new(x1, from.y),
            Point::new(x1, y),
            Point::new(x2, y),
            Point::new(x2, to.y),
        ]);
    }
    points.push(to);
    let mut segments = points
        .windows(2)
        .map(|p| StrokeSegment {
            start: p[0],
            end: p[1],
        })
        .collect::<Vec<_>>();
    for dy in [-3.5, 3.5] {
        segments.push(StrokeSegment {
            start: Point::new(to.x + t * 5., to.y + dy),
            end: to,
        });
    }
    segments
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn axis_ticks_track_calendar_scale_and_stay_separated() {
        let mut axis = TimeAxis {
            start: parse_utc("19.10.2026 06:00:00").unwrap().0,
            span: 16. * 86400.,
            zoom: 1.,
            offset: 0.,
            width: 500.,
        };
        let weekly = axis.ticks();
        assert_eq!(
            weekly.iter().map(|(_, s)| s.as_str()).collect::<Vec<_>>(),
            ["Пн 26.10", "Пн 02.11"]
        );
        axis.width = 840.;
        for zoom in [1., 2., 4., 8., 16., 32., 64.] {
            axis.zoom = zoom;
            axis.offset = 0.25f64.min(1. - 1. / zoom);
            let ticks = axis.ticks();
            assert!(ticks.len() >= 4);
            assert!(ticks.windows(2).all(|p| p[1].0 - p[0].0 >= 73.9));
            if zoom >= 8. {
                assert!(ticks.iter().any(|(_, s)| s.contains(':')));
            }
        }
        axis.span = 365. * 86400.;
        axis.zoom = 1.;
        axis.offset = 0.;
        let monthly = axis.ticks();
        assert_eq!(monthly[0].1, "11.2026");
        assert_eq!(monthly[1].1, "01.2027");
        axis.start = i64::MIN;
        axis.span = u64::MAX as f64;
        assert!(axis.ticks().is_empty());
    }
}
