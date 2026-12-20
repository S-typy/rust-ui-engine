use crate::form::Form;
use rust_desktop_ui_controls::{
    GanttControl, SchedulerControl, SchedulerMode, SchedulerSettings, SchedulerState,
};
use rust_desktop_ui_core::{LayoutStyle, Length, Size, WidgetId};
use rust_desktop_ui_data::*;
use rust_desktop_ui_platform_winit::{DesktopApp, EventResponse, PlatformEvent, accesskit};
use rust_desktop_ui_xaml::WindowDefinition;
fn error(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn local(text: &str) -> Result<ScheduleLocal, String> {
    text.parse().map_err(error)
}
fn zone() -> Result<ScheduleTimeZone, String> {
    ScheduleTimeZone::new(
        "Europe/Moscow",
        ScheduleUtcInterval::new(ScheduleInstant(1767225600), ScheduleInstant(1830297600))
            .map_err(error)?,
        10800,
        vec![],
    )
    .map_err(error)
}
fn schedule() -> Result<SchedulingModel, String> {
    let mut model = SchedulingModel::new();
    let mut changes = vec![
        ScheduleChange::PutZone(zone()?),
        ScheduleChange::PutResource(ScheduleResource {
            id: ScheduleResourceId(1),
            label: "Разработка".into(),
        }),
        ScheduleChange::PutResource(ScheduleResource {
            id: ScheduleResourceId(2),
            label: "Дизайн".into(),
        }),
        ScheduleChange::PutResource(ScheduleResource {
            id: ScheduleResourceId(3),
            label: "Тестирование".into(),
        }),
        ScheduleChange::PutResource(ScheduleResource {
            id: ScheduleResourceId(4),
            label: "Поддержка".into(),
        }),
    ];
    for (id, title, from, to, resources, repeat) in [
        (
            1,
            "Планирование недели",
            "2026-10-19T09:00:00",
            "2026-10-19T10:30:00",
            vec![ScheduleResourceId(1), ScheduleResourceId(2)],
            false,
        ),
        (
            2,
            "Работа над формами",
            "2026-10-19T10:00:00",
            "2026-10-19T12:00:00",
            vec![ScheduleResourceId(1)],
            false,
        ),
        (
            3,
            "Обзор интерфейса",
            "2026-10-20T11:00:00",
            "2026-10-20T12:00:00",
            vec![ScheduleResourceId(2)],
            true,
        ),
        (
            4,
            "Выпуск сборки",
            "2026-10-22T14:00:00",
            "2026-10-22T16:00:00",
            vec![ScheduleResourceId(1)],
            false,
        ),
        (
            5,
            "Проверка форм",
            "2026-10-19T13:00:00",
            "2026-10-19T14:30:00",
            vec![ScheduleResourceId(3)],
            false,
        ),
        (
            6,
            "Сверка результатов",
            "2026-10-21T11:00:00",
            "2026-10-21T12:15:00",
            vec![ScheduleResourceId(1), ScheduleResourceId(3)],
            false,
        ),
        (
            7,
            "Приёмка сборки",
            "2026-10-23T09:00:00",
            "2026-10-23T11:00:00",
            vec![ScheduleResourceId(3)],
            false,
        ),
        (
            8,
            "Разбор обращений",
            "2026-10-19T14:00:00",
            "2026-10-19T15:00:00",
            vec![ScheduleResourceId(4)],
            false,
        ),
        (
            9,
            "База знаний",
            "2026-10-21T10:00:00",
            "2026-10-21T12:30:00",
            vec![ScheduleResourceId(4)],
            false,
        ),
        (
            10,
            "Обучение команды",
            "2026-10-23T13:00:00",
            "2026-10-23T15:00:00",
            vec![ScheduleResourceId(4), ScheduleResourceId(2)],
            false,
        ),
    ] {
        changes.push(ScheduleChange::PutSeries(ScheduleSeries {
            id: ScheduleSeriesId(id),
            title: title.into(),
            zone: "Europe/Moscow".into(),
            interval: ScheduleLocalInterval::new(local(from)?, local(to)?).map_err(error)?,
            resources,
            recurrence: if repeat {
                ScheduleRecurrence {
                    frequency: ScheduleFrequency::Daily,
                    end: ScheduleTermination::Count(3),
                    ..Default::default()
                }
            } else {
                Default::default()
            },
            policy: Default::default(),
        }));
    }
    model.apply(0, changes).map_err(error)?;
    Ok(model)
}
fn plan() -> Result<GanttPlan, String> {
    let zone = zone()?;
    let first = local("2026-10-19T09:00:00")?;
    let start = zone
        .resolve(first, Default::default())
        .map_err(error)?
        .ok_or("missing start")?;
    let mut working = Vec::new();
    for day in 0..19 {
        if day % 7 < 5 {
            working.push(
                ScheduleUtcInterval::new(
                    start.checked_add(day * 86400).map_err(error)?,
                    start.checked_add(day * 86400 + 8 * 3600).map_err(error)?,
                )
                .map_err(error)?,
            );
        }
    }
    let tasks = [
        (1, None, "Подготовка", 8, 100),
        (2, Some(1), "Модель данных", 16, 75),
        (3, Some(1), "Макет", 12, 100),
        (4, None, "Реализация", 24, 35),
        (5, Some(4), "Редакторы", 16, 20),
        (6, Some(4), "Доступность", 8, 0),
        (7, None, "Проверка и выпуск", 16, 0),
        (8, Some(1), "Сценарии работы", 10, 90),
        (9, Some(1), "Тестовые данные", 10, 50),
        (10, Some(4), "Справка", 12, 15),
        (11, Some(7), "Приёмочные тесты", 12, 0),
        (12, Some(7), "Документация", 14, 0),
        (13, Some(7), "Публикация", 8, 0),
    ]
    .into_iter()
    .map(|(id, parent, title, hours, progress)| GanttTask {
        id: GanttTaskId(id),
        parent: parent.map(GanttTaskId),
        order: id as i64,
        title: title.into(),
        calendar: GanttCalendarId(1),
        work_seconds: hours * 3600,
        start_not_before: start,
        finish_not_after: None,
        fixed_start: None,
        progress_percent: progress,
    })
    .collect();
    let deps = [
        (1, 2),
        (1, 3),
        (2, 4),
        (3, 4),
        (4, 5),
        (4, 6),
        (5, 7),
        (6, 7),
        (1, 8),
        (2, 9),
        (4, 10),
        (7, 11),
        (7, 12),
        (11, 13),
        (12, 13),
    ]
    .into_iter()
    .map(|(a, b)| GanttDependency {
        predecessor: GanttTaskId(a),
        successor: GanttTaskId(b),
        kind: GanttDependencyKind::FinishStart,
        lag_seconds: 0,
    })
    .collect();
    let mut plan = GanttPlan::new();
    plan.replace(
        0,
        vec![GanttCalendar {
            id: GanttCalendarId(1),
            label: "Пн–Пт, 09:00–17:00 Москва".into(),
            working,
        }],
        tasks,
        deps,
    )
    .map_err(error)?;
    Ok(plan)
}
enum View {
    Scheduler(Box<SchedulerControl>),
    Gantt(Box<GanttControl>),
}
pub struct PlanningDemo {
    form: Form,
    view: View,
    diagnostics: bool,
    last: String,
}
impl PlanningDemo {
    pub fn new(
        definition: WindowDefinition,
        gantt: bool,
        diagnostics: bool,
    ) -> Result<Self, String> {
        let mut form = Form::new(definition, false)?;
        let host = form
            .find_name("PlanningHost")
            .ok_or("missing PlanningHost")?;
        let style = LayoutStyle {
            width: Length::Percent(1.0),
            height: Length::Percent(1.0),
            ..Default::default()
        };
        let view = if gantt {
            form.ui
                .set_label(
                    form.find_name("PlanningTitle").unwrap(),
                    "План задач и зависимости",
                )
                .map_err(error)?;
            View::Gantt(Box::new(
                GanttControl::mount(&mut form.ui, host, plan()?, style).map_err(error)?,
            ))
        } else {
            View::Scheduler(Box::new(
                SchedulerControl::mount(
                    &mut form.ui,
                    host,
                    SchedulerState::new(
                        schedule()?,
                        SchedulerSettings {
                            mode: SchedulerMode::Timeline,
                            anchor: DateValue::new(2026, 10, 19).map_err(error)?,
                            display_zone: "Europe/Moscow".into(),
                            resources: vec![],
                        },
                    )
                    .map_err(error)?,
                    style,
                )
                .map_err(error)?,
            ))
        };
        let named = match &view {
            View::Scheduler(v) => vec![
                ("PlanningTitleEditor", v.title_editor),
                ("PlanningStart", v.start_editor),
                ("PlanningEnd", v.end_editor),
                ("PlanningResources", v.resources_editor),
                ("PlanningViewport", v.viewport),
                ("PlanningHeader", v.header),
                ("PlanningStatus", v.status),
            ],
            View::Gantt(v) => vec![
                ("PlanningTitleEditor", v.title_editor),
                ("PlanningStart", v.start_editor),
                ("PlanningDuration", v.duration_editor),
                ("PlanningProgress", v.progress_editor),
                ("PlanningDeadline", v.deadline_editor),
                ("PlanningTree", v.tree),
                ("PlanningViewport", v.timeline),
                ("PlanningStatus", v.status),
            ],
        };
        for (name, id) in named {
            form.view.names.insert(name.into(), id);
        }
        Ok(Self {
            form,
            view,
            diagnostics,
            last: String::new(),
        })
    }
    pub fn preview_mode(&mut self, index: u32) -> Result<(), String> {
        let mode = match index {
            0 => SchedulerMode::Day,
            1 => SchedulerMode::Week,
            2 => SchedulerMode::Month,
            3 => SchedulerMode::Timeline,
            _ => {
                return Err(
                    "planning preview must be 0 (Day), 1 (Week), 2 (Month), or 3 (Timeline)".into(),
                );
            }
        };
        match &mut self.view {
            View::Scheduler(view) => view.set_mode(&mut self.form.ui, mode).map_err(error),
            View::Gantt(_) => Err("planning preview is only available for the scheduler".into()),
        }
    }
    fn process(&mut self) -> Result<(), String> {
        match &mut self.view {
            View::Scheduler(v) => v.process(&mut self.form.ui),
            View::Gantt(v) => v.process(&mut self.form.ui),
        }
        .map_err(error)
    }
    fn diagnose(&mut self) {
        if !self.diagnostics {
            return;
        }
        let value = match &self.view {
            View::Scheduler(v) => format!(
                "planning-state scheduler view={:?} revision={} occurrences={} placements={} selected={:?} draft={}",
                v.state().settings().mode,
                v.state().model().revision(),
                v.state().occurrences().len(),
                v.geometry().map_or(0, |g| g.appointments.len()),
                v.state().selected(),
                v.state().draft().is_some()
            ),
            View::Gantt(v) => format!(
                "planning-state gantt revision={} tasks={} bars={} selected={:?} draft={}",
                v.plan().revision(),
                v.plan().tasks().count(),
                v.geometry().len(),
                v.selected(),
                v.draft().is_some()
            ),
        };
        self.form
            .view
            .names
            .retain(|name, _| !name.starts_with("PlanningItem"));
        let details = match &self.view {
            View::Scheduler(v) => {
                let items = v.geometry().map(|g| g.appointments.iter().enumerate().filter_map(|(i, p)| {
                    let id = v.appointment_widget(p.key)?;
                    self.form.view.names.insert(format!("PlanningItem{i}"), id);
                    Some(serde_json::json!({"id":format!("{id:?}"),"key":format!("{:?}",p.key),"occurrence":format!("{:?}",p.key.occurrence)}))
                }).collect::<Vec<_>>()).unwrap_or_default();
                serde_json::json!({"kind":"scheduler","mode":format!("{:?}",v.state().settings().mode),
                    "revision":v.state().model().revision(),"selected":format!("{:?}",v.state().selected()),
                    "draft":v.state().draft().is_some(),"items":items,
                    "occurrences":v.state().occurrences().iter().map(|o|serde_json::json!({"id":format!("{:?}",o.id),"title":o.title,"local":format!("{:?}",o.local)})).collect::<Vec<_>>()})
            }
            View::Gantt(v) => {
                serde_json::json!({"kind":"gantt","revision":v.plan().revision(),"selected":v.selected().map(|id|id.0),
                "draft":v.draft().is_some(),"time_view":v.time_view(),
                "tasks":v.plan().tasks().map(|t|serde_json::json!({"id":t.id.0,"title":t.title,"duration":t.work_seconds,"progress":t.progress_percent})).collect::<Vec<_>>(),
                "items":v.geometry().iter().map(|b|serde_json::json!({"task":b.task.0,"id":format!("{:?}",v.bar_widget(b.task).unwrap()),"critical":b.critical})).collect::<Vec<_>>() })
            }
        };
        let snapshot = crate::batch_diagnostics::snapshot(&self.form.ui, &self.form.view);
        let key = format!("{value} {details} {snapshot}");
        if key != self.last {
            println!("{value}");
            println!("planning-details {details}");
            println!("batch-state {snapshot}");
            self.last = key;
        }
    }
}
impl DesktopApp for PlanningDemo {
    fn title(&self) -> String {
        self.form.title()
    }
    fn scene(&self) -> &rust_desktop_ui_core::Scene {
        self.form.scene()
    }
    fn update(&mut self, size: Size, scale: f32) -> Result<(), String> {
        self.process()?;
        let date = |d: DateValue| format!("{:02}.{:02}.{:04}", d.day(), d.month(), d.year());
        let hint = match &self.view {
            View::Scheduler(sc) => {
                let s = sc.state();
                let period = match s.settings().mode {
                    SchedulerMode::Day => date(s.settings().anchor),
                    SchedulerMode::Month => format!(
                        "{:02}.{:04}",
                        s.settings().anchor.month(),
                        s.settings().anchor.year()
                    ),
                    _ => format!(
                        "{} — {}",
                        date(s.days()[0].0),
                        date(s.days().last().unwrap().0)
                    ),
                };
                format!(
                    "{period}   ·   Москва   ·   Встреч в периоде {}   ·   Ресурсов {}",
                    s.occurrences().len(),
                    s.model().resources().count()
                )
            }
            View::Gantt(g) => {
                let plan = g.plan();
                let first = plan
                    .tasks()
                    .filter_map(|t| plan.placement(t.id))
                    .map(|p| p.start)
                    .min();
                let last = plan
                    .tasks()
                    .filter_map(|t| plan.placement(t.id))
                    .map(|p| p.end)
                    .max();
                let period = match (
                    first.and_then(|v| v.utc().ok()),
                    last.and_then(|v| v.utc().ok()),
                ) {
                    (Some(a), Some(b)) => format!("{} — {}   ·   ", date(a.date()), date(b.date())),
                    _ => String::new(),
                };
                format!(
                    "{period}UTC   ·   Задач {}   ·   Масштаб {:.0}%",
                    plan.tasks().count(),
                    g.time_view().0 * 100.
                )
            }
        };
        self.form
            .ui
            .set_label(self.form.find_name("PlanningHint").unwrap(), hint)
            .map_err(error)?;
        for _ in 0..3 {
            self.form.update(size, scale)?;
            let changed = match &mut self.view {
                View::Scheduler(v) => v.refresh(&mut self.form.ui),
                View::Gantt(v) => v.refresh(&mut self.form.ui),
            }
            .map_err(error)?;
            if !changed {
                break;
            }
        }
        self.form.update(size, scale)?;
        self.diagnose();
        Ok(())
    }
    fn event(&mut self, event: PlatformEvent) -> Result<EventResponse, String> {
        if self.diagnostics {
            println!("planning-input {event:?}");
        }
        if let PlatformEvent::Input(input) = &event {
            let handled = match &mut self.view {
                View::Scheduler(v) => v.input(&mut self.form.ui, input),
                View::Gantt(v) => v.input(&mut self.form.ui, input),
            }
            .map_err(error)?;
            if handled {
                return Ok(EventResponse {
                    redraw: true,
                    ..Default::default()
                });
            }
        }
        let mut response = self.form.event(event)?;
        self.process()?;
        response.redraw = true;
        Ok(response)
    }
    fn set_waker(&mut self, w: Option<rust_desktop_ui_platform_winit::AppWaker>) {
        self.form.set_waker(w)
    }
    fn pointer_capture_lost(&mut self) -> Result<EventResponse, String> {
        self.form.pointer_capture_lost()
    }
    fn wake_after(&self) -> Option<std::time::Duration> {
        self.form.wake_after()
    }
    fn ime_cursor(&self) -> Option<rust_desktop_ui_core::Rect> {
        self.form.ime_cursor()
    }
    fn ime_target(&self) -> Option<WidgetId> {
        self.form.ime_target()
    }
    fn ime_composition_active(&self) -> Option<bool> {
        self.form.ime_composition_active()
    }
    fn accessibility(&mut self, scale: f32) -> accesskit::TreeUpdate {
        self.form.accessibility(scale)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires a hardware GPU adapter"]
    fn render_planning_visual_states() {
        use rust_desktop_ui_controls::{SchedulerEditScope, SemanticAction};
        use rust_desktop_ui_images::encode_bitmap_png;
        use rust_desktop_ui_render_wgpu::OffscreenRenderer;
        use rust_desktop_ui_xaml::Theme;
        let mut gpu = pollster::block_on(OffscreenRenderer::new()).unwrap();
        eprintln!("GPU {:?}", gpu.adapter_info());
        let output = std::env::var_os("UI_VISUAL_FRAME_DIR")
            .map(|dir| std::path::PathBuf::from(dir).join("planning"));
        if let Some(dir) = &output {
            std::fs::create_dir_all(dir).unwrap();
        }
        for (theme, variant) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
            for (state, mode) in [
                ("form", Some(3)),
                ("day", Some(0)),
                ("week", Some(1)),
                ("month", Some(2)),
                ("meeting", Some(0)),
                ("edit", Some(3)),
                ("compact", Some(1)),
                ("gantt", None),
                ("task", None),
                ("zoom", None),
                ("draft", None),
                ("small", None),
            ] {
                let size = if matches!(state, "compact" | "small" | "edit") {
                    Size::new(780., 620.)
                } else {
                    Size::new(1180., 920.)
                };
                let mut definition = crate::generated_planning::window_definition();
                definition.theme = theme;
                let mut app = PlanningDemo::new(definition, mode.is_none(), false).unwrap();
                app.form.ui.set_visual_transitions(false);
                if let Some(index) = mode {
                    app.preview_mode(index).unwrap();
                }
                app.update(size, 1.).unwrap();
                let ui = &mut app.form.ui;
                match &mut app.view {
                    View::Scheduler(sc) if matches!(state, "meeting" | "edit") => {
                        let key = sc.geometry().unwrap().appointments[0].key;
                        ui.perform_action(
                            sc.appointment_widget(key).unwrap(),
                            SemanticAction::Activate,
                            None,
                        )
                        .unwrap();
                        sc.process(ui).unwrap();
                        assert_eq!(sc.state().selected(), Some(key.occurrence));
                        if state == "edit" {
                            sc.begin_edit(ui, SchedulerEditScope::Instance).unwrap();
                        }
                    }
                    View::Gantt(g) if matches!(state, "task" | "zoom" | "draft") => {
                        g.select(ui, Some(GanttTaskId(4))).unwrap();
                        if state == "zoom" {
                            g.set_time_view(4., 0.22).unwrap();
                        }
                        if state == "draft" {
                            g.begin_edit(ui).unwrap();
                        }
                    }
                    _ => {}
                }
                for scale in [1., 1.25, 1.5, 1.75, 2.] {
                    app.update(size, scale).unwrap();
                    let bitmap = gpu
                        .render(
                            app.scene(),
                            [
                                (size.width * scale).round() as u32,
                                (size.height * scale).round() as u32,
                            ],
                            scale,
                        )
                        .unwrap();
                    if let Some(dir) = &output {
                        std::fs::write(
                            dir.join(format!("{state}-{variant}-{}.png", (scale * 100.) as u32)),
                            encode_bitmap_png(&bitmap).unwrap(),
                        )
                        .unwrap();
                    }
                }
            }
        }
    }

    #[test]
    fn sample_schedule_and_plan_validate_with_real_overlap_and_critical_path() {
        let model = schedule().unwrap();
        assert_eq!(model.series_iter().count(), 10);
        let p = plan().unwrap();
        assert_eq!(p.tasks().count(), 13);
        assert!(p.tasks().any(|t| p.placement(t.id).unwrap().critical));
        assert!(p.tasks().any(|t| !p.placement(t.id).unwrap().critical));
    }
    #[test]
    fn passive_preview_selects_each_view_before_layout_and_rejects_gantt() {
        let definition = crate::generated_planning::window_definition();
        let mut demo = PlanningDemo::new(definition, false, false).unwrap();
        for (index, mode) in [
            SchedulerMode::Day,
            SchedulerMode::Week,
            SchedulerMode::Month,
            SchedulerMode::Timeline,
        ]
        .into_iter()
        .enumerate()
        {
            demo.preview_mode(index as u32).unwrap();
            let View::Scheduler(view) = &demo.view else {
                unreachable!()
            };
            assert_eq!(view.state().settings().mode, mode);
        }
        assert!(demo.preview_mode(4).is_err());
        let View::Scheduler(view) = &demo.view else {
            unreachable!()
        };
        assert_eq!(view.state().settings().mode, SchedulerMode::Timeline);
        let mut gantt =
            PlanningDemo::new(crate::generated_planning::window_definition(), true, false).unwrap();
        assert!(gantt.preview_mode(0).is_err());
    }
}
