//! Application-owned delayed guards for a retained project setup workflow.
use crate::view::MountedView;
use rust_desktop_ui_controls::{
    BindingContext, Controls, DataValue, WizardCompletion, WizardDecision, WizardEventKind,
    WizardIntent, WizardRequest,
};
use rust_desktop_ui_core::WidgetId;
use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};

pub(crate) fn model() -> Result<Rc<RefCell<BindingContext>>, String> {
    BindingContext::new(DataValue::object([("ReadOnly", false.into())]))
        .map(|m| Rc::new(RefCell::new(m)))
        .map_err(err)
}
pub(crate) fn register(ui: &mut Controls) {
    ui.commands_mut().register("WizardReset", "Начать заново");
    ui.commands_mut().register("WizardLate", "Поздний ответ");
}
struct Pending {
    request: WizardRequest,
    decision: WizardDecision,
    at: Instant,
}
pub(crate) struct State {
    owner: WidgetId,
    name: WidgetId,
    remote: WidgetId,
    endpoint: WidgetId,
    folder: WidgetId,
    review: WidgetId,
    summary: WidgetId,
    fingerprint: (String, bool, String, String),
    version: u64,
    pending: Vec<Pending>,
    transitions: u64,
    rejected: u64,
    finished: u64,
    cancelled: u64,
    stale: u64,
}
impl State {
    pub(crate) fn install(ui: &mut Controls, view: &MountedView) -> Result<Option<Self>, String> {
        let Some(owner) = view.find_name("ProjectWizard") else {
            return Ok(None);
        };
        let id = |name| {
            view.find_name(name)
                .ok_or_else(|| format!("Missing {name}"))
        };
        let mut state = Self {
            owner,
            name: id("WizardProjectName")?,
            remote: id("WizardRemote")?,
            endpoint: id("WizardEndpoint")?,
            folder: id("WizardFolder")?,
            review: id("WizardReview")?,
            summary: id("WizardSummary")?,
            fingerprint: Default::default(),
            version: 0,
            pending: vec![],
            transitions: 0,
            rejected: 0,
            finished: 0,
            cancelled: 0,
            stale: 0,
        };
        state.fingerprint = state.values(ui);
        Ok(Some(state))
    }
    fn values(&self, ui: &Controls) -> (String, bool, String, String) {
        let text = |id| ui.document(id).map_or("", |d| d.text()).to_owned();
        (
            text(self.name),
            ui.checked(self.remote).unwrap_or(false),
            text(self.endpoint),
            text(self.folder),
        )
    }
    pub(crate) fn deadline(&self) -> Option<Instant> {
        self.pending.iter().map(|p| p.at).min()
    }
    fn decision(&self, request: &WizardRequest) -> WizardDecision {
        match request.intent() {
            WizardIntent::Next => match request.step() {
                "project" if self.fingerprint.0.trim().is_empty() => {
                    WizardDecision::Reject("Укажите название проекта".into())
                }
                "project" => WizardDecision::Step(
                    if self.fingerprint.1 {
                        "remote"
                    } else {
                        "local"
                    }
                    .into(),
                ),
                "remote"
                    if self
                        .fingerprint
                        .2
                        .strip_prefix("server:")
                        .is_none_or(|name| name.trim().is_empty()) =>
                {
                    WizardDecision::Reject("Укажите адрес сервера в формате server:имя".into())
                }
                "local" if self.fingerprint.3.trim().is_empty() => {
                    WizardDecision::Reject("Укажите имя локальной папки".into())
                }
                _ => WizardDecision::Step("review".into()),
            },
            WizardIntent::Back => WizardDecision::Step(request.targets()[0].clone()),
            WizardIntent::Finish => WizardDecision::Finish,
            WizardIntent::Cancel => WizardDecision::Cancel,
        }
    }
    pub(crate) fn refresh(&mut self, ui: &mut Controls) -> Result<(), String> {
        self.refresh_at(ui, Instant::now())
    }
    pub(super) fn refresh_at(&mut self, ui: &mut Controls, now: Instant) -> Result<(), String> {
        let values = self.values(ui);
        if values != self.fingerprint {
            self.version = self
                .version
                .checked_add(1)
                .ok_or("Wizard demo version exhausted")?;
            ui.set_wizard_context_version(self.owner, self.version)
                .map_err(err)?;
            self.fingerprint = values;
        }
        for request in ui.drain_wizard_requests() {
            if self.pending.len() == 64 {
                self.pending.remove(0);
            }
            let decision = self.decision(&request);
            self.pending.push(Pending {
                request,
                decision,
                at: now + Duration::from_millis(350),
            });
        }
        let pending = std::mem::take(&mut self.pending);
        for p in pending {
            if p.at > now {
                self.pending.push(p);
                continue;
            }
            if ui.complete_wizard(&p.request, p.decision).map_err(err)? == WizardCompletion::Stale {
                self.stale += 1;
            }
        }
        for event in ui.drain_wizard_events() {
            match event.kind {
                WizardEventKind::StepChanged { .. } => self.transitions += 1,
                WizardEventKind::Rejected { .. } => self.rejected += 1,
                WizardEventKind::Finished => self.finished += 1,
                WizardEventKind::Cancelled => self.cancelled += 1,
                WizardEventKind::Reset => {}
            }
        }
        let (location, target) = if self.fingerprint.1 {
            ("Сервер", &self.fingerprint.2)
        } else {
            ("Папка", &self.fingerprint.3)
        };
        ui.set_label(
            self.review,
            format!("Проект: {}\n{location}: {target}", self.fingerprint.0),
        )
        .map_err(err)?;
        ui.set_label(self.summary,format!("Всего переходов: {} · ошибок: {} · завершений: {} · отмен: {} · устаревших: {} · ожидает: {}", self.transitions,self.rejected,self.finished,self.cancelled,self.stale,self.pending.len())).map_err(err)
    }
    pub(crate) fn command(&mut self, ui: &mut Controls, command: &str) -> Result<bool, String> {
        match command {
            "WizardReset" => ui.reset_wizard(self.owner).map_err(err)?,
            "WizardLate" => {
                if ui.wizard_result(self.owner).is_some()
                    || ui.wizard_status(self.owner).is_some_and(|s| {
                        matches!(s, rust_desktop_ui_controls::WizardStatus::Pending(_))
                    })
                    || ui
                        .wizard_model(self.owner)
                        .and_then(|m| m.step(ui.wizard_current_step(self.owner)?))
                        .is_none_or(|s| s.is_final)
                    || ui.wizard_settings(self.owner).is_some_and(|s| s.read_only)
                {
                    return Ok(true);
                }
                ui.request_wizard(self.owner, WizardIntent::Next)
                    .map_err(err)?;
                for request in ui.drain_wizard_requests() {
                    if self.pending.len() == 64 {
                        self.pending.remove(0);
                    }
                    let decision = self.decision(&request);
                    self.pending.push(Pending {
                        request,
                        decision,
                        at: Instant::now() + Duration::from_millis(600),
                    });
                }
                self.version = self
                    .version
                    .checked_add(1)
                    .ok_or("Wizard demo version exhausted")?;
                ui.set_wizard_context_version(self.owner, self.version)
                    .map_err(err)?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_desktop_ui_controls::Theme;
    use rust_desktop_ui_core::{Mutation, Size};
    #[test]
    #[ignore = "requires a hardware GPU adapter"]
    fn render_wizard_visual_states() {
        use rust_desktop_ui_images::encode_bitmap_png;
        use rust_desktop_ui_platform_winit::DesktopApp;
        use rust_desktop_ui_render_wgpu::OffscreenRenderer;
        use rust_desktop_ui_xaml::Theme;
        let mut gpu = pollster::block_on(OffscreenRenderer::new()).unwrap();
        eprintln!("GPU {:?}", gpu.adapter_info());
        let output = std::env::var_os("UI_VISUAL_FRAME_DIR")
            .map(|dir| std::path::PathBuf::from(dir).join("wizard"));
        if let Some(dir) = &output {
            std::fs::create_dir_all(dir).unwrap();
        }
        for (theme, variant) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
            for state in [
                "form", "error", "remote", "local", "review", "pending", "done", "cancel", "steps",
                "compact",
            ] {
                let size = match state {
                    "steps" => Size::new(1060., 108.),
                    "compact" => Size::new(468., 760.),
                    _ => Size::new(1040., 760.),
                };
                let mut window = if state == "steps" {
                    rust_desktop_ui_xaml::parse(
                        r#"<Window xmlns="urn:rust-ui-engine:ui" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" Padding="16">
                      <StepProgress x:Name="ImportSteps" CurrentStep="index" AutomationName="Импорт">
                        <Step Id="source" Header="Источник" State="Completed"/>
                        <Step Id="mapping" Header="Сопоставление" State="Skipped"/>
                        <Step Id="index" Header="Индексация" State="Current"/>
                        <Step Id="check" Header="Проверка" State="Upcoming"/>
                        <Step Id="save" Header="Сохранение" State="Upcoming"/>
                      </StepProgress>
                    </Window>"#,
                    )
                    .unwrap()
                } else {
                    crate::generated_wizard::window_definition()
                };
                window.theme = theme;
                let mut form =
                    crate::form::Form::new_with_model(window, false, Some(model().unwrap()))
                        .unwrap();
                form.ui.set_visual_transitions(false);
                form.update(size, 1.).unwrap();
                if let Some(owner) = form.view.find_name("ProjectWizard") {
                    use WizardIntent::*;
                    if !matches!(state, "form" | "error") {
                        let name = form.view.find_name("WizardProjectName").unwrap();
                        let route = form.view.find_name("WizardRemote").unwrap();
                        form.ui.set_text(name, "Библиотека").unwrap();
                        form.ui
                            .set_checked(route, matches!(state, "remote" | "review" | "done"))
                            .unwrap();
                        form.update(size, 1.).unwrap();
                    }
                    let mut guard = State::install(&mut form.ui, &form.view).unwrap().unwrap();
                    let intents: &[_] = match state {
                        "form" => &[],
                        "review" => &[Next, Next],
                        "done" => &[Next, Next, Finish],
                        "cancel" => &[Next, Cancel],
                        _ => &[Next],
                    };
                    for &intent in intents {
                        form.ui.request_wizard(owner, intent).unwrap();
                        guard.refresh(&mut form.ui).unwrap();
                        if state != "pending" {
                            guard
                                .refresh_at(&mut form.ui, guard.deadline().unwrap())
                                .unwrap();
                            form.update(size, 1.).unwrap();
                        }
                    }
                }
                for scale in [1., 1.25, 1.5, 1.75, 2.] {
                    form.update(size, scale).unwrap();
                    let bitmap = gpu
                        .render(
                            form.scene(),
                            [
                                (size.width * scale).round() as u32,
                                (size.height * scale).round() as u32,
                            ],
                            scale,
                        )
                        .unwrap();
                    let progress = if state == "steps" {
                        form.view.find_name("ImportSteps").unwrap()
                    } else {
                        let wizard = form.view.find_name("ProjectWizard").unwrap();
                        let parts = form.ui.wizard_parts(wizard).unwrap();
                        let expected = match state {
                            "review" | "done" => "review",
                            "remote" => "remote",
                            "local" | "compact" | "cancel" => "local",
                            _ => "project",
                        };
                        assert_eq!(form.ui.wizard_current_step(wizard), Some(expected));
                        let status = form.ui.wizard_status(wizard).unwrap();
                        use rust_desktop_ui_controls::WizardStatus;
                        assert!(
                            match state {
                                "pending" => matches!(status, WizardStatus::Pending(_)),
                                "done" => matches!(status, WizardStatus::Finished),
                                "cancel" => matches!(status, WizardStatus::Cancelled),
                                "error" => matches!(status, WizardStatus::Error(_)),
                                _ => matches!(status, WizardStatus::Ready),
                            },
                            "{state} {status:?}"
                        );
                        let message = form.ui.runtime.bounds(parts.status).unwrap();
                        let button = form
                            .ui
                            .runtime
                            .bounds(if expected == "review" {
                                parts.finish
                            } else {
                                parts.next
                            })
                            .unwrap();
                        assert!(message.y + message.height <= button.y);
                        parts.progress.container
                    };
                    let view = form.ui.step_progress_parts(progress).unwrap().viewer;
                    let viewport = form.ui.runtime.bounds(view.viewport).unwrap();
                    let value = form.ui.step_progress_value(progress).unwrap();
                    let mut visible = 0;
                    for item in &value.steps {
                        let id = form.ui.step_progress_item(progress, &item.id).unwrap();
                        let b = form.ui.runtime.bounds(id).unwrap();
                        if b.intersection(viewport).is_some_and(|r| r.width > 0.5) {
                            assert!(
                                b.x >= viewport.x - 0.5
                                    && b.x + b.width <= viewport.x + viewport.width + 0.5,
                                "{state}: {b:?} {viewport:?}"
                            );
                            assert!(
                                form.scene().texts.iter().any(|r| r.text == item.title
                                    && r.bounds.y >= b.y
                                    && r.bounds.y < b.y + b.height),
                                "{state}: {}",
                                item.title
                            );
                            visible += 1;
                        }
                        if item.id != value.current {
                            continue;
                        }
                        let cx = b.x + b.width * 0.5;
                        let disk = form
                            .scene()
                            .ellipses
                            .iter()
                            .find(|e| {
                                e.stroke_width.is_none()
                                    && e.bounds.width == 28.
                                    && (e.bounds.x + 14. - cx).abs() < 0.1
                                    && e.bounds.y >= b.y
                                    && e.bounds.y < b.y + b.height
                            })
                            .unwrap();
                        // Sample inside the filled disc, clear of the number or symbol.
                        let x = ((disk.bounds.x + 3.) * scale) as u32;
                        let y = ((disk.bounds.y + 10.) * scale) as u32;
                        let offset = ((y * bitmap.width() + x) * 4) as usize;
                        let rgb = &bitmap.pixels()[offset..offset + 3];
                        let ink = disk.color;
                        assert!(
                            rgb.iter()
                                .zip([ink.r, ink.g, ink.b])
                                .all(|(byte, v)| byte.abs_diff((v * 255.).round() as u8) <= 2),
                            "{state} {variant} {scale}: {rgb:?} vs {ink:?}"
                        );
                        assert_eq!(ink == form.ui.theme().tokens().focus, state != "error");
                    }
                    assert_eq!(
                        visible,
                        if state == "compact" {
                            2
                        } else {
                            value.steps.len()
                        }
                    );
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
    fn wizard_review_shows_the_selected_location_after_switching_routes() {
        use rust_desktop_ui_controls::WizardStatus;
        use rust_desktop_ui_platform_winit::DesktopApp;
        let mut form = crate::form::Form::new_with_model(
            crate::generated_wizard::window_definition(),
            false,
            Some(model().unwrap()),
        )
        .unwrap();
        form.update(Size::new(1040., 760.), 1.).unwrap();
        let mut state = State::install(&mut form.ui, &form.view).unwrap().unwrap();
        let ui = &mut form.ui;
        let transition = |state: &mut State, ui: &mut Controls, intent| {
            state.refresh(ui).unwrap();
            ui.request_wizard(state.owner, intent).unwrap();
            state.refresh(ui).unwrap();
            state.refresh_at(ui, state.deadline().unwrap()).unwrap();
            ui.update(Size::new(1040., 760.)).unwrap();
        };
        ui.set_text(state.name, "Книги").unwrap();
        ui.set_text(state.folder, "Собрание").unwrap();
        transition(&mut state, ui, WizardIntent::Next);
        transition(&mut state, ui, WizardIntent::Next);
        assert_eq!(
            ui.label_text(state.review),
            Some("Проект: Книги\nПапка: Собрание")
        );
        transition(&mut state, ui, WizardIntent::Back);
        transition(&mut state, ui, WizardIntent::Back);
        ui.set_checked(state.remote, true).unwrap();
        transition(&mut state, ui, WizardIntent::Next);
        ui.set_text(state.endpoint, "server:   ").unwrap();
        transition(&mut state, ui, WizardIntent::Next);
        assert!(matches!(
            ui.wizard_status(state.owner),
            Some(WizardStatus::Error(_))
        ));
        assert_eq!(ui.wizard_current_step(state.owner), Some("remote"));
        ui.set_text(state.endpoint, "server:catalog").unwrap();
        transition(&mut state, ui, WizardIntent::Next);
        assert_eq!(ui.wizard_current_step(state.owner), Some("review"));
        assert_eq!(
            ui.label_text(state.review),
            Some("Проект: Книги\nСервер: server:catalog")
        );
        assert_eq!(ui.document(state.folder).unwrap().text(), "Собрание");
    }
    #[test]
    fn wizard_demo_mounts_through_real_form_command_registry() {
        let definition = rust_desktop_ui_xaml::parse(include_str!("../WizardWindow.xaml")).unwrap();
        let mut form = crate::form::Form::new_with_model(definition, false, Some(model().unwrap()))
            .expect("the real form must register every compiled Wizard command");
        form.ui.update(Size::new(1040.0, 760.0)).unwrap();
        let owner = form.view.find_name("ProjectWizard").unwrap();
        assert_eq!(form.ui.wizard_current_step(owner), Some("project"));
        let editor = form.view.find_name("WizardProjectName").unwrap();
        assert!(form.ui.runtime.bounds(editor).is_some());
    }

    #[test]
    fn wizard_demo_compiles_and_delayed_guard_preserves_empty_name_then_takes_chosen_branch() {
        let definition = rust_desktop_ui_xaml::parse(include_str!("../WizardWindow.xaml"))
            .unwrap()
            .content;
        let mut ui = Controls::new(Theme::FluentLight).unwrap();
        register(&mut ui);
        for (id, label) in [("Light", "Light"), ("Dark", "Dark")] {
            ui.commands_mut().register(id, label);
        }
        let root = ui.root();
        let view =
            MountedView::mount_with_context(&mut ui, root, &definition, model().unwrap()).unwrap();
        let mut state = State::install(&mut ui, &view).unwrap().unwrap();
        ui.update(Size::new(1040.0, 760.0)).unwrap();
        state.refresh(&mut ui).unwrap();
        let owner = view.find_name("ProjectWizard").unwrap();
        let editor = view.find_name("WizardProjectName").unwrap();
        ui.request_wizard(owner, WizardIntent::Next).unwrap();
        state.refresh(&mut ui).unwrap();
        assert!(state.deadline().is_some());
        assert_eq!(ui.wizard_current_step(owner), Some("project"));
        state
            .refresh_at(&mut ui, state.deadline().unwrap())
            .unwrap();
        assert!(
            matches!(ui.wizard_status(owner),Some(rust_desktop_ui_controls::WizardStatus::Error(message)) if message.contains("название"))
        );
        assert_eq!(ui.wizard_current_step(owner), Some("project"));
        assert_eq!(ui.accepted_value(editor), Some(""));
        assert!(state.command(&mut ui, "WizardReset").unwrap());
        state.refresh(&mut ui).unwrap();
        ui.runtime.apply(Mutation::Focus(Some(editor))).unwrap();
        ui.set_text(editor, "Example").unwrap();
        state.refresh(&mut ui).unwrap();
        ui.request_wizard(owner, WizardIntent::Next).unwrap();
        state.refresh(&mut ui).unwrap();
        state
            .refresh_at(&mut ui, state.deadline().unwrap())
            .unwrap();
        assert_eq!(ui.document(editor).unwrap().text(), "Example");
        assert_eq!(ui.accepted_value(editor), Some(""));
        assert_eq!(ui.wizard_current_step(owner), Some("local"));
    }
}
