use crate::{
    form::Form,
    output_app::{atomic_save, read_bounded},
};
use rust_desktop_ui_controls::{
    ButtonIcon, IconSymbol, dashboard::*, media::*, report_designer::*, reports::*,
};
use rust_desktop_ui_core::*;
use rust_desktop_ui_data::*;
use rust_desktop_ui_platform_winit::{self as platform, accesskit, *};
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

#[derive(Clone, Copy)]
pub(crate) enum CompositionMode {
    ReportDesigner,
    Dashboard,
    Media,
}
enum View {
    Report(Box<ReportDesigner>),
    Dashboard(Box<Dashboard>),
    Media(Box<MediaView>),
}
#[derive(Clone, Copy)]
enum Revision {
    Report(ReportRevision),
    Dashboard(DashboardRevision),
}
enum Task {
    Open(Revision),
    Save(Vec<u8>),
    Video,
}
enum Done {
    Open(Revision, String),
    Saved,
}
pub(crate) struct CompositionDemo {
    form: Box<Form>,
    view: View,
    actions: Vec<(WidgetId, &'static str)>,
    dialog: Option<DialogRequest>,
    pending: Option<(u64, Task)>,
    next: u64,
    tx: mpsc::SyncSender<Result<Done, String>>,
    rx: mpsc::Receiver<Result<Done, String>>,
    busy: bool,
    cancelled: Arc<AtomicBool>,
    waker: Option<AppWaker>,
    playlist: Vec<PathBuf>,
    playlist_index: usize,
    playlist_label: WidgetId,
    diagnostics: bool,
    last: String,
    export: Option<pages::PrintDocument>,
    capture: Option<Bitmap>,
}
fn err(e: impl ToString) -> String {
    e.to_string()
}
impl CompositionDemo {
    pub(crate) fn new(
        mut definition: rust_desktop_ui_xaml::WindowDefinition,
        diagnostics: bool,
        mode: CompositionMode,
        preview: bool,
        video: Option<PathBuf>,
    ) -> Result<Self, String> {
        definition.title = match mode {
            CompositionMode::ReportDesigner => "Дизайнер отчётов",
            CompositionMode::Dashboard => "Dashboard",
            CompositionMode::Media => "Медиа",
        }
        .into();
        let mut form = Box::new(Form::new(definition, false)?);
        let host = form
            .find_name("OutputHost")
            .ok_or("Missing composition host")?;
        let style = LayoutStyle {
            width: Length::Percent(1.0),
            height: Length::Percent(1.0),
            ..Default::default()
        };
        let view = match mode {
            CompositionMode::ReportDesigner => {
                let (d, t) = report_sample()?;
                let session = ReportDesignerSession::new(d, t, BTreeMap::new()).map_err(err)?;
                let mut v =
                    ReportDesigner::mount(&mut form.ui, host, session, style).map_err(err)?;
                v.set_preview(preview);
                View::Report(Box::new(v))
            }
            CompositionMode::Dashboard => {
                let mut v = Dashboard::mount(&mut form.ui, host, dashboard_sample()?, style)
                    .map_err(err)?;
                v.set_designer(preview);
                View::Dashboard(Box::new(v))
            }
            CompositionMode::Media => {
                let mut v = MediaView::mount(&mut form.ui, host, style).map_err(err)?;
                if let Some(path) = video.clone() {
                    v.session_mut()
                        .open(Arc::new(move |c| {
                            platform::media::open_video_file(&path, c)
                        }))
                        .map_err(err)?;
                } else {
                    v.session_mut().open(sequence()?).map_err(err)?;
                }
                if preview {
                    v.session_mut().play(Instant::now()).map_err(err)?;
                }
                View::Media(Box::new(v))
            }
        };
        let title = form.find_name("OutputTitle").unwrap();
        form.ui
            .set_label(
                title,
                match mode {
                    CompositionMode::ReportDesigner => "Дизайнер отчётов",
                    CompositionMode::Dashboard => "Аналитическая панель",
                    CompositionMode::Media => "Медиа · воспроизведение и кадры",
                },
            )
            .map_err(err)?;
        let parent = form.find_name("OutputActions").unwrap();
        let strip = match &view {
            View::Report(v) => Some(v.toolbar),
            View::Dashboard(v) => Some(v.toolbar),
            View::Media(_) => None,
        };
        let toolbar = if let Some(toolbar) = strip {
            let mut props = form.ui.runtime.tree().node(parent).unwrap().props.clone();
            props.visible = false;
            props.collapsed = true;
            form.ui
                .runtime
                .apply(Mutation::SetProps {
                    node: parent,
                    props,
                })
                .map_err(err)?;
            let mut style = form
                .ui
                .runtime
                .tree()
                .node(host)
                .unwrap()
                .props
                .style
                .clone();
            style.grid_row = GridPlacement {
                start: Some(2),
                span: 2,
            };
            form.ui
                .runtime
                .apply(Mutation::SetStyle { node: host, style })
                .map_err(err)?;
            toolbar
        } else {
            form.ui
                .transparent_panel(
                    parent,
                    LayoutStyle {
                        kind: LayoutKind::Wrap(Axis::Horizontal),
                        gap: 6.0,
                        ..Default::default()
                    },
                )
                .map_err(err)?
        };
        let mut actions = Vec::new();
        for (label, action) in [
            ("Открыть", "open"),
            ("Сохранить", "save"),
            ("Экспорт PDF", "pdf"),
            ("Предыдущий файл", "previous"),
            ("Следующий файл", "next"),
            ("Отмена операции", "cancel"),
        ] {
            let icon = if strip.is_some() {
                match action {
                    "previous" | "next" => continue,
                    "pdf" if matches!(mode, CompositionMode::Dashboard) => continue,
                    "open" => Some(ButtonIcon::new(IconSymbol::FolderOpen)),
                    "save" => Some(ButtonIcon::new(IconSymbol::Save)),
                    _ => None,
                }
            } else {
                None
            };
            let measured = form
                .ui
                .measure_button_content(
                    label,
                    &rust_desktop_ui_controls::ButtonStyle::default(),
                    icon,
                    rust_desktop_ui_controls::ButtonContentLayout::Leading,
                    2048.0,
                )
                .map_err(err)?;
            let id = form
                .ui
                .button(
                    toolbar,
                    label,
                    None,
                    LayoutStyle {
                        width: Length::Px(measured.width.ceil() + 4.0),
                        height: Length::Px(measured.height.ceil().max(36.0)),
                        ..Default::default()
                    },
                )
                .map_err(err)?;
            if strip.is_some() {
                form.ui
                    .set_button_chrome(id, rust_desktop_ui_controls::ButtonChrome::Flat)
                    .map_err(err)?;
            }
            if icon.is_some() {
                form.ui.set_button_icon(id, icon).map_err(err)?;
            }
            let media = matches!(mode, CompositionMode::Media);
            form.ui
                .set_enabled(
                    id,
                    match action {
                        "save" => !media,
                        "pdf" => matches!(mode, CompositionMode::ReportDesigner),
                        "previous" | "next" => media,
                        _ => true,
                    },
                )
                .map_err(err)?;
            actions.push((id, action));
        }
        let playlist_label = form
            .ui
            .label(
                if strip.is_some() { parent } else { toolbar },
                "",
                LayoutStyle {
                    height: Length::Px(30.0),
                    ..Default::default()
                },
            )
            .map_err(err)?;
        let (tx, rx) = mpsc::sync_channel(1);
        let mut result = Self {
            form,
            view,
            actions,
            dialog: None,
            pending: None,
            next: 0,
            tx,
            rx,
            busy: false,
            cancelled: Arc::new(AtomicBool::new(false)),
            waker: None,
            playlist: video.into_iter().collect(),
            playlist_index: 0,
            playlist_label,
            diagnostics,
            last: String::new(),
            export: None,
            capture: None,
        };
        result.message(if matches!(mode, CompositionMode::Dashboard) {
            "Фильтры действуют до закрытия панели."
        } else if matches!(mode, CompositionMode::ReportDesigner) {
            "В PDF попадают только применённые изменения."
        } else {
            "Изменения принимаются после проверки. Файлы сохраняются только по команде."
        })?;
        Ok(result)
    }
    fn message(&mut self, s: impl AsRef<str>) -> Result<(), String> {
        let id = self.form.find_name("OutputResult").unwrap();
        self.form
            .ui
            .set_label(id, s.as_ref().chars().take(1600).collect::<String>())
            .map_err(err)
    }
    fn queue(&mut self, action: &str) -> Result<(), String> {
        if self.busy || self.pending.is_some() {
            return Err("Дождитесь текущей операции".into());
        }
        let (task, extension) = match (&self.view, action) {
            (View::Report(v), "open") => {
                (Task::Open(Revision::Report(v.session().revision())), "json")
            }
            (View::Dashboard(v), "open") => (
                Task::Open(Revision::Dashboard(v.session().revision())),
                "json",
            ),
            (View::Media(_), "open") => (Task::Video, "mp4"),
            (View::Report(v), "save") => (
                Task::Save(v.session().save().map_err(err)?.into_bytes()),
                "json",
            ),
            (View::Dashboard(v), "save") => (
                Task::Save(v.session().save().map_err(err)?.into_bytes()),
                "json",
            ),
            (View::Report(v), "pdf") => {
                // Snapshot is immutable; export is evaluated by the file worker below.
                let document = v.session().preview().document.clone();
                self.next += 1;
                let id = self.next;
                let mut file = FileDialog::new(FileDialogKind::Save);
                file.default_extension = Some("pdf".into());
                file.file_name = Some("report.pdf".into());
                self.export = Some(document);
                self.pending = Some((id, Task::Save(Vec::new())));
                self.dialog = Some(DialogRequest {
                    id,
                    options: DialogOptions::File(file),
                });
                return Ok(());
            }
            _ => return Ok(()),
        };
        self.next = self.next.checked_add(1).ok_or("Request id exhausted")?;
        let save = matches!(task, Task::Save(_));
        let multiple = matches!(task, Task::Video);
        let mut file = FileDialog::new(if save {
            FileDialogKind::Save
        } else {
            FileDialogKind::Open
        });
        file.title = if save {
            "Сохранить документ"
        } else {
            "Открыть документ"
        }
        .into();
        file.multiple = multiple;
        file.filters = vec![FileDialogFilter {
            label: if multiple {
                "Видео"
            } else {
                "Документ"
            }
            .into(),
            extensions: if multiple {
                vec!["mp4".into(), "wmv".into(), "avi".into()]
            } else {
                vec![extension.into()]
            },
        }];
        if save {
            file.default_extension = Some(extension.into());
            file.file_name = Some(format!("document.{extension}"));
        }
        self.pending = Some((self.next, task));
        self.dialog = Some(DialogRequest {
            id: self.next,
            options: DialogOptions::File(file),
        });
        Ok(())
    }
    fn actions(&mut self) -> Result<(), String> {
        if let View::Report(v) = &mut self.view {
            v.process(&mut self.form.ui).map_err(err)?;
        }
        for id in self.form.ui.drain_activated() {
            let operation = (|| {
                if let Some(action) = self
                    .actions
                    .iter()
                    .find_map(|(i, a)| (*i == id).then_some(*a))
                {
                    match action {
                        "cancel" => {
                            self.cancelled.store(true, Ordering::Release);
                            self.message("Запрошена отмена")?;
                        }
                        "next" | "previous" if !self.playlist.is_empty() => {
                            let index = if action == "next" {
                                (self.playlist_index + 1) % self.playlist.len()
                            } else {
                                (self.playlist_index + self.playlist.len() - 1)
                                    % self.playlist.len()
                            };
                            self.open_playlist(self.playlist.clone(), index)?;
                        }
                        _ => self.queue(action)?,
                    }
                } else {
                    match &mut self.view {
                        View::Report(v) => {
                            v.activate(&mut self.form.ui, id).map_err(err)?;
                        }
                        View::Dashboard(v) => {
                            v.activate(&mut self.form.ui, id).map_err(err)?;
                        }
                        View::Media(v) => {
                            v.activate(&self.form.ui, id).map_err(err)?;
                        }
                    }
                }
                if let View::Media(v) = &mut self.view
                    && let Some(bitmap) = v.take_capture()
                {
                    if self.busy || self.pending.is_some() {
                        return Err("Дождитесь операции с файлом".into());
                    }
                    self.next += 1;
                    let mut file = FileDialog::new(FileDialogKind::Save);
                    file.file_name = Some("frame.png".into());
                    file.default_extension = Some("png".into());
                    // PNG encoding also belongs to the worker.
                    self.capture = Some(bitmap);
                    self.pending = Some((self.next, Task::Save(Vec::new())));
                    self.dialog = Some(DialogRequest {
                        id: self.next,
                        options: DialogOptions::File(file),
                    });
                }
                Ok::<_, String>(())
            })();
            if let Err(e) = operation {
                self.message(e)?;
            }
        }
        Ok(())
    }
    fn open_playlist(&mut self, playlist: Vec<PathBuf>, index: usize) -> Result<(), String> {
        let path = playlist.get(index).ok_or("Invalid playlist index")?.clone();
        if let View::Media(v) = &mut self.view {
            v.session_mut()
                .open(Arc::new(move |c| {
                    platform::media::open_video_file(&path, c)
                }))
                .map_err(err)?;
        }
        self.playlist = playlist;
        self.playlist_index = index;
        self.form
            .ui
            .set_label(
                self.playlist_label,
                format!("Файл {} / {}", self.playlist_index + 1, self.playlist.len()),
            )
            .map_err(err)?;
        Ok(())
    }
    fn completed(&mut self) -> Result<(), String> {
        let Ok(result) = self.rx.try_recv() else {
            return Ok(());
        };
        self.busy = false;
        if self.cancelled.load(Ordering::Acquire) && !matches!(result, Ok(Done::Saved)) {
            return self.message("Операция отменена; принятый документ сохранён");
        }
        let result = result.and_then(|done| {
            match (done, &mut self.view) {
                (Done::Open(Revision::Report(revision), json), View::Report(v)) => {
                    v.session_mut().restore(revision, &json).map_err(err)?
                }
                (Done::Open(Revision::Dashboard(revision), json), View::Dashboard(v)) => {
                    if v.pending_title(&self.form.ui) {
                        return Err(
                            "Панель не заменена. Примените или верните название плитки.".into()
                        );
                    }
                    v.session_mut().restore(revision, &json).map_err(err)?
                }
                (Done::Saved, _) => {}
                _ => return Err("Устаревший ответ".into()),
            }
            Ok(())
        });
        self.message(result.map_or_else(|e| e, |()| "Операция выполнена".into()))
    }
}
impl Drop for CompositionDemo {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Release);
    }
}
impl DesktopApp for CompositionDemo {
    fn set_waker(&mut self, waker: Option<AppWaker>) {
        self.waker = waker.clone();
        self.form.set_waker(waker);
    }
    fn update(&mut self, size: Size, scale: f32) -> Result<(), String> {
        self.completed()?;
        if let View::Report(v) = &mut self.view {
            v.prepare_layout(&mut self.form.ui).map_err(err)?;
        }
        if !matches!(self.view, View::Media(_)) {
            for &(id, action) in &self.actions {
                let enabled = if action == "cancel" {
                    let props = &self.form.ui.runtime.tree().node(id).unwrap().props;
                    if props.visible != self.busy {
                        let mut props = props.clone();
                        props.visible = self.busy;
                        props.collapsed = !self.busy;
                        self.form
                            .ui
                            .runtime
                            .apply(Mutation::SetProps { node: id, props })
                            .map_err(err)?;
                    }
                    self.busy
                } else {
                    !self.busy
                        && !matches!(&self.view,View::Report(v) if v.property_grid().is_some())
                        && !matches!(&self.view,View::Dashboard(v) if v.pending_title(&self.form.ui))
                };
                if self.form.ui.is_enabled(id) != enabled {
                    self.form.ui.set_enabled(id, enabled).map_err(err)?;
                }
            }
        }
        self.form.update(size, scale)?;
        match &mut self.view {
            View::Report(v) => v.refresh(&mut self.form.ui).map_err(err)?,
            View::Dashboard(v) => v.refresh(&mut self.form.ui).map_err(err)?,
            View::Media(v) => v.refresh(&mut self.form.ui, Instant::now()).map_err(err)?,
        }
        self.form.update(size, scale)?;
        if self.diagnostics {
            if let View::Report(v) = &self.view {
                self.form
                    .view
                    .names
                    .retain(|name, _| !name.starts_with("Designer"));
                self.form.view.names.insert(
                    "DesignerCanvas".into(),
                    v.preview_viewer()
                        .map_or(v.canvas, |viewer| viewer.parts.canvas),
                );
                for (i, id) in v.properties.iter().enumerate() {
                    self.form
                        .view
                        .names
                        .insert(format!("DesignerProperty{i}"), *id);
                }
                for (i, (_, id)) in v.item_widgets().iter().enumerate() {
                    self.form.view.names.insert(format!("DesignerItem{i}"), *id);
                }
                for action in [
                    "text",
                    "rectangle",
                    "image",
                    "band",
                    "next",
                    "delete",
                    "undo",
                    "redo",
                    "preview",
                    "apply",
                    "cancel",
                    "settings",
                    "settings_apply",
                    "settings_cancel",
                ] {
                    if let Some(id) = v.action_widget(action) {
                        self.form
                            .view
                            .names
                            .insert(format!("DesignerAction_{action}"), id);
                    }
                }
                if let Some(grid) = v.property_grid() {
                    for field in [
                        "title",
                        "width",
                        "height",
                        "band3",
                        "bold",
                        "red",
                        "new_name",
                        "new_type",
                        "new_value",
                        "remove_name",
                    ] {
                        if let Some(id) = grid.property_editor(field) {
                            self.form
                                .view
                                .names
                                .insert(format!("DesignerSetting_{field}"), id);
                        }
                        if let Some((edit, apply, _)) = grid.property_actions(field) {
                            self.form
                                .view
                                .names
                                .insert(format!("DesignerSettingEdit_{field}"), edit);
                            self.form
                                .view
                                .names
                                .insert(format!("DesignerSettingApply_{field}"), apply);
                        }
                    }
                }
            }
            let signature = match &self.view {
                View::Report(v) => format!(
                    "report {:?} pages={} preview={}",
                    v.session().revision(),
                    v.session().preview().document.pages().len(),
                    v.is_preview()
                ),
                View::Dashboard(v) => format!(
                    "dashboard {:?} widgets={} filters={}",
                    v.session().revision(),
                    v.session().results().len(),
                    v.session().filters().len()
                ),
                View::Media(v) => format!(
                    "media {:?} frame={:?}",
                    v.session().state(),
                    v.session().frame().map(|f| f.position)
                ),
            };
            let snapshot = crate::batch_diagnostics::snapshot(&self.form.ui, &self.form.view);
            let details = match &self.view {
                View::Report(v) => {
                    serde_json::json!({"kind":"report","revision":format!("{:?}",v.session().revision()),
                    "selected":format!("{:?}",v.session().selection()), "preview":v.is_preview(),"settings":v.property_grid().is_some(),
                    "definition":serde_json::from_str::<serde_json::Value>(&v.session().save().map_err(err)?).map_err(err)?,
                    "parameters":format!("{:?}",v.session().parameters()),"pages":v.session().preview().document.pages().len()})
                }
                _ => serde_json::Value::Null,
            };
            let key = format!("{signature} {details} {snapshot}");
            if key != self.last {
                println!("composition-state {signature}");
                println!("composition-details {details}");
                println!("batch-state {snapshot}");
                self.last = key;
            }
        }
        Ok(())
    }
    fn scene(&self) -> &Scene {
        self.form.scene()
    }
    fn title(&self) -> String {
        self.form.title()
    }
    fn event(&mut self, event: PlatformEvent) -> Result<EventResponse, String> {
        if self.diagnostics {
            println!("composition-input {event:?}");
        }
        let operation = (|| {
            match event {
                PlatformEvent::Input(input) => {
                    let handled = match &mut self.view {
                        View::Report(v) => v.input(&mut self.form.ui, &input).map_err(err)?,
                        View::Media(v) => v.input(&self.form.ui, &input).map_err(err)?,
                        View::Dashboard(v) => v.input(&mut self.form.ui, &input).map_err(err)?,
                    };
                    if !handled {
                        self.form.ui.dispatch(input).map_err(err)?;
                    }
                }
                PlatformEvent::Text(s) => self.form.ui.text_input(&s).map_err(err)?,
                PlatformEvent::Paste(s) => self.form.ui.paste_input(&s).map_err(err)?,
                PlatformEvent::ImePreedit(s, c) => self.form.ui.ime_preedit(&s, c).map_err(err)?,
                PlatformEvent::ImeCommit(s) => self.form.ui.ime_commit(&s).map_err(err)?,
                PlatformEvent::ImeCancel => self.form.ui.cancel_preedit(),
                PlatformEvent::Tick => {
                    self.form.ui.tick(Instant::now()).map_err(err)?;
                }
                PlatformEvent::Accessibility(request) => {
                    self.form.accessible.action(&mut self.form.ui, request)?
                }
            }
            if let View::Dashboard(v) = &mut self.view {
                v.selection_changed(&self.form.ui).map_err(err)?;
            }
            self.actions()
        })();
        if let Err(e) = operation {
            self.message(e)?;
        }
        Ok(EventResponse {
            redraw: true,
            clipboard: self
                .form
                .ui
                .drain_clipboard_requests()
                .into_iter()
                .map(|r| match r {
                    rust_desktop_ui_controls::ClipboardRequest::Copy(s) => {
                        ClipboardRequest::Copy(s)
                    }
                    rust_desktop_ui_controls::ClipboardRequest::CopyTable { text, html } => {
                        ClipboardRequest::CopyTable { text, html }
                    }
                    rust_desktop_ui_controls::ClipboardRequest::Paste => ClipboardRequest::Paste,
                })
                .collect(),
        })
    }
    fn take_dialog_request(&mut self) -> Option<DialogRequest> {
        self.dialog.take()
    }
    fn dialog_completed(&mut self, completion: DialogCompletion) -> Result<EventResponse, String> {
        if self
            .pending
            .as_ref()
            .is_none_or(|(id, _)| *id != completion.id)
        {
            return Ok(EventResponse::default());
        }
        let (_, task) = self.pending.take().unwrap();
        let export = self.export.take();
        let capture = self.capture.take();
        match completion.result {
            Ok(DialogOutcome::Paths(paths)) if !paths.is_empty() => {
                if matches!(task, Task::Video) {
                    if paths.len() > 128 {
                        self.message("Не более 128 файлов")?;
                    } else {
                        if let Err(e) = self.open_playlist(paths, 0) {
                            self.message(e)?;
                        }
                    }
                } else if paths.len() == 1 {
                    self.busy = true;
                    self.cancelled = Arc::new(AtomicBool::new(false));
                    let c = self.cancelled.clone();
                    let tx = self.tx.clone();
                    let w = self.waker.clone();
                    let path = paths[0].clone();
                    std::thread::spawn(move || {
                        let work = || -> Result<Done, String> {
                            if c.load(Ordering::Acquire) {
                                return Err("Отменено".into());
                            }
                            match task {
                                Task::Open(revision) => Ok(Done::Open(
                                    revision,
                                    String::from_utf8(read_bounded(&path, 4 * 1024 * 1024)?)
                                        .map_err(err)?,
                                )),
                                Task::Save(mut bytes) => {
                                    if let Some(document) = export {
                                        bytes = rust_desktop_ui_controls::printing::export_pdf(
                                            &document,
                                            &mut rust_desktop_ui_text::TextEngine::new(),
                                            || c.load(Ordering::Acquire),
                                        )
                                        .map_err(err)?;
                                    }
                                    if let Some(bitmap) = capture {
                                        bytes = rust_desktop_ui_images::encode_bitmap_png(&bitmap)
                                            .map_err(err)?;
                                    }
                                    atomic_save(&path, &bytes, &c)?;
                                    Ok(Done::Saved)
                                }
                                Task::Video => unreachable!(),
                            }
                        };
                        let result = work();
                        if tx.send(result).is_ok()
                            && let Some(w) = w
                        {
                            w.wake();
                        }
                    });
                }
            }
            Err(e) => self.message(e.to_string())?,
            _ => self.message("Операция отменена")?,
        }
        Ok(EventResponse::redraw())
    }
    fn wake_after(&self) -> Option<Duration> {
        if self.busy || matches!(self.view, View::Media(_)) {
            Some(Duration::from_millis(33))
        } else {
            self.form.wake_after()
        }
    }
    fn accessibility(&mut self, scale: f32) -> accesskit::TreeUpdate {
        self.form.accessibility(scale)
    }
    fn pointer_capture_lost(&mut self) -> Result<EventResponse, String> {
        if let View::Report(v) = &mut self.view {
            v.cancel_interaction(&mut self.form.ui).map_err(err)?;
        }
        self.form.pointer_capture_lost()
    }
    fn ime_cursor(&self) -> Option<Rect> {
        self.form.ime_cursor()
    }
    fn ime_target(&self) -> Option<WidgetId> {
        self.form.ime_target()
    }
    fn ime_composition_active(&self) -> Option<bool> {
        self.form.ime_composition_active()
    }
}

fn data() -> Result<DataTable, String> {
    let field = |key: &str, title: &str, kind| FieldSchema {
        title: title.into(),
        ..FieldSchema::new(key, kind)
    };
    DataTable::new(
        TableSchema::new(vec![
            field("month", "Месяц", FieldType::Integer),
            field("region", "Регион", FieldType::Text),
            field("amount", "Сумма, ₽", FieldType::Integer),
        ])
        .map_err(err)?,
        (1..=12)
            .map(|i| {
                DataRow::new(
                    i,
                    vec![
                        CellValue::Integer(i),
                        CellValue::Text(if i % 2 == 0 { "Север" } else { "Юг" }.into()),
                        CellValue::Integer(500 + i * 125 + (i % 3) * 180),
                    ],
                )
            })
            .collect(),
    )
    .map_err(err)
}
fn report_sample() -> Result<(ReportDefinition, DataTable), String> {
    let ink = Color::rgb(32, 51, 74);
    let blue = Color::rgb(22, 87, 161);
    let white = Color::rgb(255, 255, 255);
    let item = |x, y, width, font_size, bold, color, value| ReportItem::Text {
        x,
        y,
        width,
        font_size,
        bold,
        color,
        value,
    };
    let bar = |y, h, color| ReportItem::Rectangle {
        bounds: Rect::new(0., y, 680., h),
        color,
    };
    let field = |name| ReportValue::Expression(QueryExpression::field(name));
    let literal = |text: &str| ReportValue::Literal(text.into());
    Ok((
        ReportDefinition {
            title: "Продажи по месяцам".into(),
            page_header: ReportBand {
                height: 104.,
                items: vec![
                    item(12., 8., 600., 26., true, ink, literal("Продажи по месяцам")),
                    bar(58., 42., blue),
                    item(14., 67., 144., 15., true, white, literal("Месяц")),
                    item(200., 67., 230., 15., true, white, literal("Регион")),
                    item(490., 67., 175., 15., true, white, literal("Сумма, ₽")),
                ],
            },
            detail: ReportBand {
                height: 42.,
                items: vec![
                    item(14., 8., 144., 16., false, ink, field("month")),
                    item(200., 8., 230., 16., false, ink, field("region")),
                    item(490., 8., 175., 16., false, ink, field("amount")),
                    bar(40., 2., Color::rgb(216, 226, 238)),
                ],
            },
            report_footer: ReportBand {
                height: 60.,
                items: vec![
                    bar(0., 50., Color::rgb(227, 240, 255)),
                    item(14., 11., 390., 18., true, blue, literal("Всего за год")),
                    item(490., 11., 175., 18., true, blue, ReportValue::Total(0)),
                ],
            },
            page_footer: ReportBand {
                height: 38.,
                items: vec![
                    bar(0., 2., Color::rgb(202, 216, 230)),
                    item(14., 9., 260., 13., false, ink, literal("Отчёт о продажах")),
                    item(570., 9., 100., 13., false, ink, ReportValue::PageNumber),
                ],
            },
            query: QueryRequest {
                aggregates: vec![Aggregate {
                    function: AggregateFunction::Sum,
                    expression: Some(QueryExpression::field("amount")),
                }],
                ..Default::default()
            },
            ..Default::default()
        },
        data()?,
    ))
}
fn dashboard_sample() -> Result<DashboardSession, String> {
    let query = QueryRequest {
        aggregates: vec![Aggregate {
            function: AggregateFunction::Sum,
            expression: Some(QueryExpression::field("amount")),
        }],
        ..Default::default()
    };
    let widget = |id: &str, title: &str, kind, row, column, span| DashboardItem {
        id: id.into(),
        title: title.into(),
        source: "sales".into(),
        widget: kind,
        placement: DashboardPlacement {
            row,
            column,
            row_span: 1,
            column_span: span,
        },
        query: query.clone(),
    };
    DashboardSession::new(
        DashboardDefinition {
            title: "Продажи · обзор".into(),
            columns: 3,
            parameters: vec![],
            items: vec![
                widget(
                    "chart",
                    "Продажи по месяцам",
                    DashboardWidget::Chart {
                        x: "month".into(),
                        y: "amount".into(),
                    },
                    0,
                    0,
                    2,
                ),
                widget(
                    "total",
                    "Сумма продаж, ₽",
                    DashboardWidget::Metric { aggregate: 0 },
                    0,
                    2,
                    1,
                ),
                widget(
                    "table",
                    "Продажи по регионам",
                    DashboardWidget::Grid,
                    1,
                    0,
                    3,
                ),
            ],
        },
        BTreeMap::from([("sales".into(), data()?)]),
    )
    .map_err(err)
}
fn sequence() -> Result<MediaFactory, String> {
    let mut frames = Vec::new();
    for n in 0..60 {
        let (w, h) = (480, 270);
        let mut pixels = vec![0; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let p = (y * w + x) * 4;
                let moving = (x as i32 - n * 7).rem_euclid(w as i32) < 65;
                pixels[p..p + 4].copy_from_slice(if moving {
                    &[30, 150, 245, 255]
                } else if y < h / 2 {
                    &[25, 40, 62, 255]
                } else {
                    &[42, 65, 90, 255]
                });
            }
        }
        frames.push(Bitmap::new_rgba8(w as u32, h as u32, pixels).map_err(err)?);
    }
    Ok(Arc::new(move |_| {
        Ok(Box::new(ImageSequenceProvider::new(
            "Демонстрационная последовательность · 6 секунд",
            frames.clone(),
            Duration::from_millis(100),
        )?))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    impl CompositionDemo {
        pub(crate) fn dashboard_frame(
            theme: rust_desktop_ui_xaml::Theme,
            state: &str,
            size: Size,
        ) -> Self {
            let mut window = crate::generated_output::window_definition();
            window.theme = theme;
            let mut app = Self::new(
                window,
                false,
                CompositionMode::Dashboard,
                state == "designer",
                None,
            )
            .unwrap();
            app.form.ui.set_visual_transitions(false);
            app.update(size, 1.).unwrap();
            if state == "filtered" {
                app.select_june(size);
            }
            app
        }
        fn select_june(&mut self, size: Size) {
            let app = self;
            use rust_desktop_ui_core::{InputEvent, PointerButton};
            let View::Dashboard(view) = &app.view else {
                unreachable!()
            };
            let chart = view.widget("chart").unwrap();
            let point = app.form.ui.chart_geometry(chart).unwrap().unwrap().points[5];
            for input in [
                InputEvent::PointerDown {
                    position: point.position,
                    button: PointerButton::Primary,
                    modifiers: Default::default(),
                },
                InputEvent::PointerUp {
                    position: point.position,
                    button: PointerButton::Primary,
                    modifiers: Default::default(),
                },
            ] {
                app.event(PlatformEvent::Input(input)).unwrap();
            }
            app.update(size, 1.).unwrap();
            assert_eq!(
                app.form.ui.chart_model(chart).unwrap().selected(),
                Some(point.key)
            );
        }
    }

    #[test]
    #[ignore = "requires a hardware GPU adapter"]
    fn render_studio_visual_states() {
        use rust_desktop_ui_images::encode_bitmap_png;
        use rust_desktop_ui_render_wgpu::OffscreenRenderer;
        use rust_desktop_ui_xaml::Theme;
        let mut gpu = pollster::block_on(OffscreenRenderer::new()).unwrap();
        eprintln!("GPU {:?}", gpu.adapter_info());
        let output = std::env::var_os("UI_VISUAL_FRAME_DIR")
            .map(|dir| std::path::PathBuf::from(dir).join("studio"));
        if let Some(dir) = &output {
            std::fs::create_dir_all(dir).unwrap();
        }
        for (theme, variant) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
            for state in [
                "form",
                "selection",
                "move",
                "settings",
                "preview",
                "compact",
                "dashboard",
                "designer",
                "tile",
                "filtered",
                "rename",
                "small",
            ] {
                let size = if matches!(state, "compact" | "small") {
                    Size::new(885., 596.)
                } else {
                    Size::new(1280., 900.)
                };
                let mut window = crate::generated_output::window_definition();
                window.theme = theme;
                let dashboard = matches!(
                    state,
                    "dashboard" | "designer" | "tile" | "filtered" | "rename" | "small"
                );
                let mut app = CompositionDemo::new(
                    window,
                    false,
                    if dashboard {
                        CompositionMode::Dashboard
                    } else {
                        CompositionMode::ReportDesigner
                    },
                    matches!(state, "preview" | "designer" | "tile" | "rename" | "small"),
                    None,
                )
                .unwrap();
                app.form.ui.set_visual_transitions(false);
                app.update(size, 1.).unwrap();
                if state == "filtered" {
                    app.select_june(size);
                }
                let ui = &mut app.form.ui;
                match &mut app.view {
                    View::Report(v) if matches!(state, "selection" | "move" | "compact") => {
                        let id = v
                            .item_widgets()
                            .iter()
                            .find(|(sel, _)| sel.band == ReportBandKind::Detail && sel.item == 2)
                            .unwrap()
                            .1;
                        v.activate(ui, id).unwrap();
                        if state == "move" {
                            let old = ui
                                .document(v.properties[0])
                                .unwrap()
                                .text()
                                .parse::<f32>()
                                .unwrap();
                            ui.set_text(v.properties[0], &(old - 24.).to_string())
                                .unwrap();
                            v.activate(ui, v.action_widget("apply").unwrap()).unwrap();
                        }
                    }
                    View::Report(v) if state == "settings" => {
                        v.activate(ui, v.action_widget("settings").unwrap())
                            .unwrap();
                    }
                    View::Dashboard(v) if matches!(state, "tile" | "rename" | "small") => {
                        let id = ui
                            .semantics()
                            .iter()
                            .find(|n| n.label == "Продажи по месяцам")
                            .unwrap()
                            .id;
                        assert!(v.activate(ui, id).unwrap());
                        if state == "rename" {
                            ui.set_text(v.title_editor, "Динамика продаж за год")
                                .unwrap();
                        }
                    }
                    _ => {}
                }
                app.update(size, 1.).unwrap();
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
    fn dashboard_filter_reset_repeats_and_manual_columns_survive_resize() {
        let size = Size::new(1280., 900.);
        let mut app =
            CompositionDemo::dashboard_frame(rust_desktop_ui_xaml::Theme::Light, "filtered", size);
        for _ in 0..2 {
            let View::Dashboard(view) = &mut app.view else {
                unreachable!()
            };
            let ui = &mut app.form.ui;
            assert_eq!(
                view.session().results()["total"].totals,
                vec![CellValue::Integer(1250)]
            );
            assert_eq!(view.session().results()["table"].rows, vec![6]);
            assert!(
                ui.scene()
                    .texts
                    .iter()
                    .any(|r| r.text == "Записей в выборке · 1 из 12")
            );
            assert!(
                ui.runtime
                    .tree()
                    .node(view.title_editor)
                    .unwrap()
                    .props
                    .collapsed
            );
            let progress = ui
                .semantics()
                .iter()
                .find(|node| node.label.contains("Доля записей"))
                .map(|s| s.id)
                .unwrap();
            let track = ui.runtime.bounds(progress).unwrap();
            let card = ui
                .runtime
                .bounds(ui.runtime.tree().parent(progress).unwrap())
                .unwrap();
            assert!(
                track.x > card.x
                    && track.x + track.width < card.x + card.width
                    && track.width > card.width * 0.8
            );
            assert!((ui.progress_value(progress).unwrap() - 100. / 12.).abs() < 1e-6);
            let clear = ui
                .semantics()
                .iter()
                .find(|node| node.label == "Сброс фильтров")
                .unwrap()
                .id;
            assert!(ui.is_enabled(clear));
            assert!(view.activate(ui, clear).unwrap());
            let chart = view.widget("chart").unwrap();
            app.update(size, 1.).unwrap();
            let View::Dashboard(view) = &app.view else {
                unreachable!()
            };
            assert_eq!(
                view.session().results()["total"].totals,
                vec![CellValue::Integer(17910)]
            );
            assert_eq!(view.session().results()["table"].rows.len(), 12);
            assert!(!app.form.ui.is_enabled(clear));
            assert!(app.form.ui.chart_model(chart).unwrap().selected().is_none());
            app.select_june(size);
        }
        let View::Dashboard(view) = &mut app.view else {
            unreachable!()
        };
        let table = view.widget("table").unwrap();
        let bounds = app.form.ui.runtime.bounds(table).unwrap();
        assert!(
            bounds.height > 300.,
            "table should fill the dashboard: {bounds:?}"
        );
        let mut arrangement = app.form.ui.grid_arrangement(table).unwrap();
        assert!(arrangement.iter().all(|c| c.width > 300.));
        arrangement[0].width = 119.;
        app.form
            .ui
            .arrange_grid_columns(table, arrangement.clone())
            .unwrap();
        view.set_designer(true);
        app.update(Size::new(885., 596.), 1.).unwrap();
        assert_eq!(app.form.ui.grid_arrangement(table), Some(arrangement));
        let compact = app.form.ui.runtime.bounds(table).unwrap();
        assert!(
            compact.height >= 240. && compact.height < bounds.height,
            "{compact:?}"
        );
        let View::Dashboard(view) = &mut app.view else {
            unreachable!()
        };
        let ui = &mut app.form.ui;
        let heading = ui
            .semantics()
            .iter()
            .find(|node| node.label == "Сумма продаж, ₽")
            .unwrap()
            .id;
        assert!(view.activate(ui, heading).unwrap());
        view.refresh(ui).unwrap();
        assert!(ui.is_enabled(view.title_editor));
        view.set_designer(false);
        view.refresh(ui).unwrap();
        assert!(
            ui.runtime
                .tree()
                .node(view.title_editor)
                .unwrap()
                .props
                .collapsed
        );
    }

    #[test]
    fn delayed_report_restore_does_not_overwrite_newer_edit() {
        let mut app = CompositionDemo::new(
            crate::generated_output::window_definition(),
            false,
            CompositionMode::ReportDesigner,
            false,
            None,
        )
        .unwrap();
        let View::Report(v) = &mut app.view else {
            unreachable!()
        };
        let old = v.session().revision();
        let json = v.session().save().unwrap();
        let mut candidate = v.session().definition().clone();
        candidate.title = "Newer edit".into();
        v.session_mut().replace(old, candidate).unwrap();
        app.tx
            .send(Ok(Done::Open(Revision::Report(old), json)))
            .unwrap();
        app.completed().unwrap();
        let View::Report(v) = &app.view else {
            unreachable!()
        };
        assert_eq!(v.session().definition().title, "Newer edit");
    }
    #[test]
    fn preview_and_designer_geometry_survives_form_resize() {
        for mode in [
            CompositionMode::ReportDesigner,
            CompositionMode::Dashboard,
            CompositionMode::Media,
        ] {
            let mut app = CompositionDemo::new(
                crate::generated_output::window_definition(),
                false,
                mode,
                true,
                None,
            )
            .unwrap();
            app.update(Size::new(1280.0, 900.0), 1.5).unwrap();
            app.update(Size::new(885.0, 596.0), 1.5).unwrap();
            for (id, action) in &app.actions {
                if !matches!(mode, CompositionMode::Media) && *action == "cancel" {
                    assert!(
                        app.form
                            .ui
                            .runtime
                            .tree()
                            .node(*id)
                            .unwrap()
                            .props
                            .collapsed
                    );
                    continue;
                }
                let b = app.form.ui.runtime.bounds(*id).unwrap();
                assert!(b.width >= 50.0 && b.height >= 34.0, "{b:?}");
            }
            match &app.view {
                View::Report(v) => {
                    let viewer = v.preview_viewer().unwrap();
                    assert!(
                        app.form
                            .ui
                            .runtime
                            .bounds(viewer.parts.canvas)
                            .unwrap()
                            .height
                            > 200.
                    );
                }
                View::Media(v) => {
                    assert!(app.form.ui.runtime.bounds(v.canvas).unwrap().height > 200.0)
                }
                View::Dashboard(v) => assert_eq!(
                    app.form.ui.chart_display_status(v.widget("chart").unwrap()),
                    Some(rust_desktop_ui_controls::ChartDisplayStatus::Full),
                    "the sample chart must still render points after resize"
                ),
            }
        }
    }
}
