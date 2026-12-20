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
    playlist_selector: Option<WidgetId>,
    diagnostics: bool,
    last: String,
    export: Option<pages::PrintDocument>,
    capture: Option<Bitmap>,
}
fn err(e: impl ToString) -> String {
    e.to_string()
}
fn visible(
    ui: &mut rust_desktop_ui_controls::Controls,
    node: WidgetId,
    show: bool,
) -> Result<(), String> {
    let current = &ui
        .runtime
        .tree()
        .node(node)
        .ok_or("Missing composition control")?
        .props;
    if current.visible != show || current.collapsed == show {
        let mut props = current.clone();
        props.visible = show;
        props.collapsed = !show;
        ui.runtime
            .apply(Mutation::SetProps { node, props })
            .map_err(err)?;
    }
    Ok(())
}
fn header_column(start: u16) -> LayoutStyle {
    LayoutStyle {
        grid_column: GridPlacement {
            start: Some(start),
            span: 1,
        },
        grid_row: GridPlacement {
            start: Some(1),
            span: 1,
        },
        ..Default::default()
    }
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
                    v.session_mut().open(sequence()).map_err(err)?;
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
                    CompositionMode::Media => "Медиаплеер",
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
            visible(&mut form.ui, parent, false)?;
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
            // Use the title row for file actions, leaving the full width for the film.
            visible(&mut form.ui, title, false)?;
            let heading = form
                .ui
                .label(parent, "Медиаплеер", header_column(1))
                .map_err(err)?;
            form.ui
                .set_text_style(
                    heading,
                    rust_desktop_ui_controls::TextStyle {
                        font_size: Some(24.),
                        font_weight: Some(600),
                        wrap: false,
                        ..Default::default()
                    },
                )
                .map_err(err)?;
            let mut style = form
                .ui
                .runtime
                .tree()
                .node(parent)
                .unwrap()
                .props
                .style
                .clone();
            style.grid_row = GridPlacement {
                start: Some(1),
                span: 2,
            };
            style.grid_columns = vec![
                GridTrack::Px(188.),
                GridTrack::Fr(1.),
                GridTrack::Auto,
                GridTrack::Auto,
                GridTrack::Auto,
                GridTrack::Auto,
            ];
            style.grid_rows = vec![GridTrack::Auto];
            style.gap = 6.;
            form.ui
                .runtime
                .apply(Mutation::SetStyle {
                    node: parent,
                    style,
                })
                .map_err(err)?;
            parent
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
                match action {
                    "save" | "pdf" => continue,
                    "open" => Some(ButtonIcon::new(IconSymbol::FolderOpen)),
                    "previous" => Some(ButtonIcon::new(IconSymbol::ChevronLeft)),
                    "next" => Some(ButtonIcon::new(IconSymbol::ChevronRight)),
                    _ => None,
                }
            };
            let (label, placement) = if strip.is_none() {
                match action {
                    "previous" => ("Назад", header_column(3)),
                    "next" => ("Далее", header_column(4)),
                    "open" => ("Открыть", header_column(5)),
                    _ => ("Отмена", header_column(6)),
                }
            } else {
                (label, LayoutStyle::default())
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
                        ..placement
                    },
                )
                .map_err(err)?;
            if strip.is_some() {
                form.ui
                    .set_button_chrome(id, rust_desktop_ui_controls::ButtonChrome::Flat)
                    .map_err(err)?;
            }
            if action == "open" && strip.is_none() {
                form.ui
                    .set_button_chrome(id, rust_desktop_ui_controls::ButtonChrome::Primary)
                    .map_err(err)?;
            }
            if icon.is_some() {
                form.ui.set_button_icon(id, icon).map_err(err)?;
            }
            if matches!(action, "next" | "previous") {
                form.ui
                    .set_automation_name(
                        id,
                        if action == "next" {
                            "Следующий файл"
                        } else {
                            "Предыдущий файл"
                        },
                    )
                    .map_err(err)?;
            }
            actions.push((id, action));
        }
        let playlist_selector = if strip.is_none() {
            let combo = form
                .ui
                .combo_box(
                    toolbar,
                    "Список воспроизведения",
                    Vec::new(),
                    Default::default(),
                    LayoutStyle {
                        height: Length::Px(36.),
                        width: Length::Percent(1.),
                        ..header_column(2)
                    },
                )
                .map_err(err)?;
            visible(&mut form.ui, combo.container, false)?;
            Some(combo.container)
        } else {
            None
        };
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
            playlist_selector,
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
            "Пробел — пуск или пауза   ·   ← и → — 5 секунд   ·   Esc — стоп"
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
        if let Some(id) = self.playlist_selector {
            let items = self
                .playlist
                .iter()
                .enumerate()
                .map(|(n, path)| {
                    let name = path.file_name().unwrap_or_default().to_string_lossy();
                    rust_desktop_ui_controls::SelectionItem::new(
                        n.to_string(),
                        format!("{} / {}   {}", n + 1, self.playlist.len(), name),
                    )
                })
                .collect();
            self.form.ui.set_selection_items(id, items).map_err(err)?;
            self.form
                .ui
                .set_selected_keys(id, &[index.to_string()])
                .map_err(err)?;
        }
        Ok(())
    }
    fn select_playlist_item(&mut self) -> Result<(), String> {
        let Some(id) = self.playlist_selector else {
            return Ok(());
        };
        let Some(index) = self
            .form
            .ui
            .selected_keys(id)
            .and_then(|keys| keys.first())
            .and_then(|key| key.parse::<usize>().ok())
        else {
            return Ok(());
        };
        if index != self.playlist_index
            && let Err(e) = self.open_playlist(self.playlist.clone(), index)
        {
            self.form
                .ui
                .set_selected_keys(id, &[self.playlist_index.to_string()])
                .map_err(err)?;
            return Err(e);
        }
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
        if let Some(id) = self.playlist_selector {
            visible(&mut self.form.ui, id, self.playlist.len() > 1)?;
            if self.form.ui.is_enabled(id) == self.busy {
                self.form.ui.set_enabled(id, !self.busy).map_err(err)?;
            }
        }
        for &(id, action) in &self.actions {
            let enabled = if action == "cancel" {
                visible(&mut self.form.ui, id, self.busy)?;
                self.busy
            } else if matches!(action, "previous" | "next") {
                let multiple = self.playlist.len() > 1;
                visible(&mut self.form.ui, id, multiple)?;
                multiple && !self.busy
            } else {
                !self.busy
                    && !matches!(&self.view,View::Report(v) if v.property_grid().is_some())
                    && !matches!(&self.view,View::Dashboard(v) if v.pending_title(&self.form.ui))
            };
            if self.form.ui.is_enabled(id) != enabled {
                self.form.ui.set_enabled(id, enabled).map_err(err)?;
            }
        }
        self.form.update(size, scale)?;
        let mut media_bounds = None;
        let now = Instant::now();
        match &mut self.view {
            View::Report(v) => v.refresh(&mut self.form.ui).map_err(err)?,
            View::Dashboard(v) => v.refresh(&mut self.form.ui).map_err(err)?,
            View::Media(v) => {
                media_bounds = self.form.ui.runtime.bounds(v.canvas);
                v.refresh(&mut self.form.ui, now).map_err(err)?;
            }
        }
        self.form.update(size, scale)?;
        if let View::Media(v) = &mut self.view
            && media_bounds != self.form.ui.runtime.bounds(v.canvas)
        {
            // A change of source or window width moved the custom scenes.
            v.refresh(&mut self.form.ui, now).map_err(err)?;
            self.form.update(size, scale)?;
        }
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
            self.select_playlist_item()?;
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
        if self.busy || matches!(&self.view,View::Media(v) if v.session().needs_poll()) {
            Some(
                self.form
                    .wake_after()
                    .map_or(Duration::from_millis(33), |t| {
                        t.min(Duration::from_millis(33))
                    }),
            )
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
// The sample is generated on the provider thread. One backdrop and one recent
// frame suffice for playback, capture and arbitrary seeking.
fn sequence() -> MediaFactory {
    Arc::new(|cancel| Ok(Box::new(lake::Lake::new(cancel)?)))
}
mod lake {
    use super::*;
    const W: usize = 960;
    const H: usize = 540;
    const WATER: usize = 327;
    const SUN: f32 = 613.;
    const SKY: [u8; 3] = [38, 56, 125];
    const PEACH: [u8; 3] = [255, 157, 118];
    const INK: [u8; 3] = [18, 34, 65];

    fn mix(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
        let t = t.clamp(0., 1.);
        std::array::from_fn(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8)
    }
    fn put(pixels: &mut [u8], x: usize, y: usize, color: [u8; 3]) {
        let i = 4 * (y * W + x);
        pixels[i..i + 3].copy_from_slice(&color);
    }
    fn ridge(x: f32, offset: f32) -> f32 {
        let t = x + offset;
        52. * (t * 0.011).sin()
            + 22. * (t * 0.028).sin()
            + 8. * (t * 0.059).cos()
            + 3. * (t * 0.179).sin()
            + 1.4 * (t * 0.81).cos()
    }
    pub(super) struct Lake {
        backdrop: Vec<u8>,
        previous: Option<MediaFrame>,
    }
    impl Lake {
        pub(super) fn new(cancel: &AtomicBool) -> Result<Self, MediaError> {
            let mut backdrop = vec![255; 4 * W * H];
            for x in 0..W {
                if cancel.load(Ordering::Acquire) {
                    return Err(MediaError("Cancelled".into()));
                }
                let u = x as f32;
                let dx = u - SUN;
                let far = 267. - dx.abs() * 0.16 + ridge(u, 135.) * 0.61;
                let middle = 319. - dx.abs() * 0.24 + ridge(u, 380.) * 0.58;
                let near = 366. - dx.abs() * 0.23 + ridge(u, 760.) * 0.47;
                for y in 0..H {
                    let v = y as f32;
                    let c = if y >= WATER {
                        let depth = (v - WATER as f32) / (H - WATER) as f32;
                        let base = mix([137, 113, 159], [19, 49, 94], depth.sqrt());
                        let glow = (1. - dx.abs() / (185. + depth * 190.)).max(0.);
                        mix(base, PEACH, glow * glow * (1. - depth) * 0.84)
                    } else if v > near {
                        INK
                    } else if v > middle {
                        mix([51, 58, 114], [130, 85, 134], 1. - dx.abs() / 380.)
                    } else if v > far {
                        mix([100, 87, 147], [214, 123, 136], 1. - dx.abs() / 400.)
                    } else {
                        let distance = dx.hypot(v - 198.);
                        let sky = mix(SKY, PEACH, v / 270.);
                        let glow =
                            mix(sky, [255, 191, 119], (1. - distance / 340.).max(0.).powi(2));
                        mix(glow, [255, 241, 192], (50. - distance).clamp(0., 1.))
                    };
                    put(&mut backdrop, x, y, c);
                }
            }
            Ok(Self {
                backdrop,
                previous: None,
            })
        }
        fn render(&self, seconds: f32) -> Result<Bitmap, MediaError> {
            let mut pixels = self.backdrop.clone();
            for y in WATER..H {
                let d = (y - WATER) as f32;
                let phase = d * 1.76 - seconds * 2.7;
                let center = SUN + (phase * 0.27).sin() * d * 0.11;
                let width = (0.5 + 0.5 * phase.sin()) * (58. + d * 0.21);
                if phase.sin() > 0.05 {
                    let color = mix([255, 226, 161], [213, 110, 121], d / 213.);
                    for x in (center - width) as usize..(center + width) as usize {
                        put(&mut pixels, x, y, color);
                    }
                }
                for n in 0..7 {
                    let k = (y * 7919 + n * 151) as f32;
                    let x = (k + seconds * 7. + phase.sin() * 4.).rem_euclid(W as f32) as usize;
                    let length = (3. + (k * 0.1).cos().abs() * (d * 0.15 + 11.)) as usize;
                    let color = mix([177, 139, 170], [52, 82, 132], d / 210.);
                    for u in x..(x + length).min(W) {
                        put(&mut pixels, u, y, color);
                    }
                }
            }
            // Small sloop with a bobbing hull, two sails and a broken reflection.
            let cx = (226. + seconds * 57.) as usize;
            let base = (408. + 2. * (seconds * 3.).sin()) as usize;
            for dy in 0..108 {
                let y = base - dy;
                let height = (108 - dy) as f32;
                let wing = (height * 0.46) as usize;
                for x in cx - wing..cx {
                    if dy > 8 {
                        let color = if x + 4 >= cx {
                            [255, 217, 161]
                        } else {
                            [255, 243, 210]
                        };
                        put(&mut pixels, x, y, color);
                    }
                }
                if (6..86).contains(&dy) {
                    for x in cx + 5..cx + 5 + (86 - dy) * 2 / 5 {
                        put(&mut pixels, x, y, [246, 155, 100]);
                    }
                }
                put(&mut pixels, cx, y, INK);
                put(&mut pixels, cx + 1, y, INK);
            }
            for dy in 0..10 {
                for x in cx - 54 + dy..cx + 50 - 2 * dy {
                    put(&mut pixels, x, base + dy, INK);
                }
            }
            for dy in (12..72).step_by(3) {
                let shift = (4. * (dy as f32 * 2. + seconds * 4.).sin()) as isize;
                let left = cx.wrapping_add_signed(shift);
                for x in left - 40 + dy / 2..left + 40 - dy / 2 {
                    put(
                        &mut pixels,
                        x,
                        base + dy,
                        if dy < 22 { INK } else { [150, 138, 169] },
                    );
                }
            }
            Bitmap::new_rgba8(W as u32, H as u32, pixels).map_err(|e| MediaError(e.to_string()))
        }
    }
    impl MediaProvider for Lake {
        fn info(&self) -> MediaInfo {
            MediaInfo {
                title: "Парус на закате".into(),
                duration: Some(Duration::from_secs(6)),
                capabilities: MediaCapabilities {
                    seek: true,
                    capture: true,
                    ..Default::default()
                },
            }
        }
        fn frame_at(
            &mut self,
            position: Duration,
            cancel: &AtomicBool,
        ) -> Result<Option<MediaFrame>, MediaError> {
            if cancel.load(Ordering::Acquire) {
                return Err(MediaError("Cancelled".into()));
            }
            if position >= Duration::from_secs(6) {
                return Ok(None);
            }
            let position = Duration::from_millis(position.as_millis() as u64 / 40 * 40);
            if self
                .previous
                .as_ref()
                .is_none_or(|f| f.position != position)
            {
                self.previous = Some(MediaFrame {
                    position,
                    bitmap: self.render(position.as_secs_f32())?,
                });
            }
            Ok(self.previous.clone())
        }
    }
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

    struct SampleSource {
        source: Box<dyn MediaProvider>,
        live: bool,
    }
    impl MediaProvider for SampleSource {
        fn info(&self) -> MediaInfo {
            let mut info = self.source.info();
            info.capabilities.volume = true;
            if self.live {
                info.capabilities.live = true;
                info.capabilities.seek = false;
                info.title = "Поток · тестовый источник".into();
                info.duration = None;
            }
            info
        }
        fn frame_at(
            &mut self,
            position: Duration,
            cancelled: &AtomicBool,
        ) -> Result<Option<MediaFrame>, MediaError> {
            self.source.frame_at(position, cancelled)
        }
        fn set_volume(&mut self, _: f32) -> Result<(), MediaError> {
            Ok(())
        }
    }

    fn media_wait(session: &mut MediaSession, condition: impl Fn(&MediaSession) -> bool) {
        let start = Instant::now();
        while !condition(session) {
            session.poll(Instant::now()).unwrap();
            assert!(
                start.elapsed() < Duration::from_secs(12),
                "media timeout {:?} {:?}",
                session.state(),
                session.error()
            );
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn media_frame(theme: rust_desktop_ui_xaml::Theme, state: &str, size: Size) -> CompositionDemo {
        let mut window = crate::generated_output::window_definition();
        window.theme = theme;
        let mut app =
            CompositionDemo::new(window, false, CompositionMode::Media, false, None).unwrap();
        app.form.ui.set_visual_transitions(false);
        let View::Media(view) = &mut app.view else {
            unreachable!()
        };
        let session = view.session_mut();
        if matches!(state, "live" | "volume" | "error" | "empty") {
            *session = MediaSession::default();
            if state == "error" {
                session
                    .open(Arc::new(|_| {
                        Err(MediaError("Не удалось прочитать видеодорожку".into()))
                    }))
                    .unwrap();
                media_wait(session, |s| s.state() == MediaState::Error);
            } else if state != "empty" {
                let live = state == "live";
                let original = sequence();
                session
                    .open(Arc::new(move |cancel| {
                        Ok(Box::new(SampleSource {
                            source: original(cancel)?,
                            live,
                        }))
                    }))
                    .unwrap();
            }
        }
        if !matches!(state, "empty" | "error") {
            media_wait(session, |s| s.frame().is_some());
            if matches!(state, "volume" | "live") {
                session.set_volume(0.65).unwrap();
                media_wait(session, |s| s.volume() == 0.65);
            }
            if matches!(
                state,
                "seek" | "playing" | "compact" | "small" | "ended" | "volume"
            ) {
                let position = Duration::from_millis(if state == "ended" { 5900 } else { 2400 });
                session.seek(position, Instant::now()).unwrap();
                media_wait(session, |s| {
                    s.frame().is_some_and(|f| {
                        f.position <= position && position - f.position < Duration::from_millis(100)
                    })
                });
            }
            match state {
                "playing" | "small" => session
                    .play(Instant::now() + Duration::from_secs(300))
                    .unwrap(),
                "ended" => {
                    let now = Instant::now();
                    session.play(now).unwrap();
                    session.poll(now + Duration::from_secs(7)).unwrap();
                }
                "stopped" => session.stop(),
                _ => {}
            }
        }
        app.update(size, 1.).unwrap();
        if state == "draft" {
            let View::Media(v) = &app.view else {
                unreachable!()
            };
            app.form.ui.set_text(v.seek_editor, "3,75").unwrap();
        }
        app.update(size, 1.).unwrap();
        app
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "set UI_MEDIA_FIXTURE to the three-second MP4 from media_fixture"]
    fn player_playlist_and_end_seek() {
        let path = PathBuf::from(std::env::var_os("UI_MEDIA_FIXTURE").unwrap());
        let size = Size::new(885., 596.);
        let mut app = media_frame(rust_desktop_ui_xaml::Theme::Light, "empty", size);
        let id = app.playlist_selector.unwrap();
        app.open_playlist(vec![path.clone(), path], 0).unwrap();
        for n in 0..2 {
            if n == 1 {
                app.form.ui.set_selected_keys(id, &["1".into()]).unwrap();
                app.select_playlist_item().unwrap();
            }
            assert_eq!(app.playlist_index, n);
            let View::Media(view) = &mut app.view else {
                unreachable!()
            };
            media_wait(view.session_mut(), |s| s.frame().is_some());
            assert_eq!(view.session().state(), MediaState::Paused);
            assert_eq!(view.session().position(), Duration::ZERO);
            app.update(size, 1.).unwrap();
            app.update(size, 1.).unwrap();
            assert!(app.form.ui.runtime.bounds(id).unwrap().width > 100.);
            let View::Media(view) = &mut app.view else {
                unreachable!()
            };
            assert_eq!(app.form.ui.selected_keys(id).unwrap(), &[n.to_string()]);
            view.activate(&app.form.ui, view.action_widget("forward").unwrap())
                .unwrap();
            media_wait(view.session_mut(), |s| !s.needs_poll());
            assert_eq!(view.session().state(), MediaState::Paused);
            let last = view.session().frame().unwrap().position;
            assert_eq!(last, Duration::from_millis(2900));
            view.activate(&app.form.ui, view.action_widget("back").unwrap())
                .unwrap();
            media_wait(view.session_mut(), |s| !s.needs_poll());
            assert_eq!(view.session().frame().unwrap().position, Duration::ZERO);
        }
    }

    #[test]
    #[ignore = "requires a hardware GPU adapter"]
    fn render_player_visual_states() {
        use rust_desktop_ui_images::encode_bitmap_png;
        use rust_desktop_ui_render_wgpu::OffscreenRenderer;
        use rust_desktop_ui_xaml::Theme;
        let mut gpu = pollster::block_on(OffscreenRenderer::new()).unwrap();
        eprintln!("GPU {:?}", gpu.adapter_info());
        let output = std::env::var_os("UI_VISUAL_FRAME_DIR")
            .map(|dir| std::path::PathBuf::from(dir).join("player"));
        if let Some(dir) = &output {
            std::fs::create_dir_all(dir).unwrap();
        }
        for (theme, variant) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
            for state in [
                "form", "seek", "playing", "draft", "ended", "stopped", "empty", "error", "volume",
                "live", "compact", "small",
            ] {
                let size = match state {
                    "compact" => Size::new(885., 596.),
                    "small" => Size::new(640., 480.),
                    _ => Size::new(1280., 900.),
                };
                let mut app = media_frame(theme, state, size);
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
                if matches!(*action, "cancel" | "previous" | "next") {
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
