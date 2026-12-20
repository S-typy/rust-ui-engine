use super::*;
use crate::{ButtonChrome, ControlError, Controls, SliderSettings, SurfaceKind, composition_ui::*};
use rust_desktop_ui_core::*;

pub struct MediaView {
    pub root: WidgetId,
    pub canvas: WidgetId,
    pub status: WidgetId,
    pub seek_editor: WidgetId,
    pub volume_editor: WidgetId,
    pub timeline: WidgetId,
    pub volume_slider: WidgetId,
    heading: WidgetId,
    metadata: WidgetId,
    transport: WidgetId,
    time_row: WidgetId,
    volume_row: WidgetId,
    elapsed: WidgetId,
    duration: WidgetId,
    session: MediaSession,
    actions: Vec<(WidgetId, &'static str)>,
    capture: Option<Bitmap>,
    source: u64,
    shown_time: f64,
    shown_volume: f64,
    unmuted: f32,
    time_draft: NumericField,
    volume_draft: NumericField,
    play_label: &'static str,
}

#[derive(Default)]
struct NumericField {
    last: String,
    reset: bool,
}
impl NumericField {
    fn sync(&mut self, ui: &mut Controls, id: WidgetId, value: String) -> Result<(), ControlError> {
        let doc = ui
            .document(id)
            .ok_or_else(|| error("Missing media editor"))?;
        if doc.composition().is_some()
            || (!self.reset && (ui.runtime.focused() == Some(id) || doc.text() != self.last))
        {
            return Ok(());
        }
        if doc.text() != value {
            ui.set_editor_value(id, &value)?;
        }
        self.last = value;
        self.reset = false;
        Ok(())
    }
}

fn input_text(ui: &Controls, id: WidgetId) -> Result<String, ControlError> {
    let doc = ui
        .document(id)
        .ok_or_else(|| error("Missing media editor"))?;
    if doc.composition().is_some() {
        return Err(error("Завершите ввод текста"));
    }
    Ok(doc.text().trim().replace(',', "."))
}
fn parse_time(input: &str) -> Result<Duration, ControlError> {
    let bad = || error("Укажите секунды или время в формате ЧЧ:ММ:СС");
    let mut parts = input.rsplit(':');
    let seconds = parts
        .next()
        .unwrap_or_default()
        .parse::<f64>()
        .map_err(|_| bad())?;
    if !seconds.is_finite() || seconds < 0. {
        return Err(bad());
    }
    let mut total = seconds;
    if let Some(minutes) = parts.next() {
        if seconds >= 60. {
            return Err(bad());
        }
        let minutes = minutes.parse::<u32>().map_err(|_| bad())?;
        total += f64::from(minutes) * 60.;
        if let Some(hours) = parts.next() {
            if minutes >= 60 || parts.next().is_some() {
                return Err(bad());
            }
            total += f64::from(hours.parse::<u32>().map_err(|_| bad())?) * 3600.;
        }
    }
    if total > 604800. {
        return Err(bad());
    }
    Ok(Duration::from_secs_f64(total))
}
fn clock(time: Duration, hours: bool) -> String {
    let secs = time.as_secs();
    if hours || secs >= 3600 {
        format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
    } else {
        format!(
            "{:02}:{:02}.{}",
            secs / 60,
            secs % 60,
            time.subsec_millis() / 100
        )
    }
}
fn row(
    ui: &mut Controls,
    parent: WidgetId,
    index: u16,
    columns: Vec<GridTrack>,
    height: f32,
) -> Result<WidgetId, ControlError> {
    ui.transparent_panel(
        parent,
        LayoutStyle {
            kind: LayoutKind::Grid,
            grid_columns: columns,
            grid_rows: vec![GridTrack::Fr(1.)],
            height: Length::Px(height),
            gap: 6.,
            ..cell(index, 1)
        },
    )
}
fn button(
    ui: &mut Controls,
    parent: WidgetId,
    column: u16,
    label: &str,
    tip: &str,
    chrome: ButtonChrome,
) -> Result<WidgetId, ControlError> {
    let id = ui.button(
        parent,
        label,
        None,
        LayoutStyle {
            height: Length::Px(38.),
            vertical_alignment: Some(Align::Center),
            ..cell(1, column)
        },
    )?;
    ui.set_button_chrome(id, chrome)?;
    ui.set_automation_name(id, tip)?;
    ui.set_tooltip(id, tip)?;
    Ok(id)
}
fn slider_style(column: u16) -> LayoutStyle {
    LayoutStyle {
        width: Length::Percent(1.),
        height: Length::Px(30.),
        vertical_alignment: Some(Align::Center),
        ..cell(1, column)
    }
}
impl MediaView {
    pub fn mount(
        ui: &mut Controls,
        parent: WidgetId,
        style: LayoutStyle,
    ) -> Result<Self, ControlError> {
        use GridTrack::{Fr, Px};
        let root = ui.transparent_panel(
            parent,
            LayoutStyle {
                kind: LayoutKind::Grid,
                grid_columns: vec![Fr(1.)],
                grid_rows: vec![Fr(1.), GridTrack::Auto],
                gap: 8.,
                ..style
            },
        )?;
        let result = (|| {
            let canvas = ui.button(
                root,
                "",
                None,
                LayoutStyle {
                    padding: Edges::all(0.),
                    height: Length::Percent(1.),
                    width: Length::Percent(1.),
                    ..cell(1, 1)
                },
            )?;
            ui.set_automation_name(canvas,"Область видео. Пробел меняет состояние воспроизведения, стрелки перематывают на пять секунд")?;
            let bar = ui.panel(
                root,
                LayoutStyle {
                    kind: LayoutKind::Grid,
                    grid_columns: vec![Fr(1.)],
                    grid_rows: vec![GridTrack::Auto; 3],
                    padding: Edges {
                        left: 14.,
                        right: 14.,
                        top: 6.,
                        bottom: 8.,
                    },
                    gap: 4.,
                    ..cell(2, 1)
                },
            )?;
            ui.set_surface(bar, SurfaceKind::Card)?;
            let time_row = row(ui, bar, 1, vec![Px(80.), Fr(1.), Px(80.)], 30.)?;
            let label_style = |line, column, height| LayoutStyle {
                height: Length::Px(height),
                vertical_alignment: Some(Align::Center),
                ..cell(line, column)
            };
            let elapsed = ui.label(time_row, "00:00.0", label_style(1, 1, 20.))?;
            let timeline = ui.slider(time_row, SliderSettings::default(), slider_style(2))?;
            ui.set_automation_name(timeline, "Позиция воспроизведения в секундах")?;
            let duration = ui.label(time_row, "", label_style(1, 3, 20.))?;
            let transport = row(
                ui,
                bar,
                2,
                vec![
                    Px(50.),
                    Px(40.),
                    Px(58.),
                    Px(58.),
                    Fr(1.),
                    Px(102.),
                    Px(90.),
                    Px(42.),
                ],
                48.,
            )?;
            let play = button(ui, transport, 1, "", "Воспроизвести", ButtonChrome::Primary)?;
            let stop = button(ui, transport, 2, "", "Стоп", ButtonChrome::Flat)?;
            let back = button(
                ui,
                transport,
                3,
                "−5 с",
                "Назад на 5 секунд",
                ButtonChrome::Flat,
            )?;
            let forward = button(
                ui,
                transport,
                4,
                "+5 с",
                "Вперёд на 5 секунд",
                ButtonChrome::Flat,
            )?;
            for id in [back, forward] {
                ui.set_button_style(
                    id,
                    crate::ButtonStyle {
                        padding: Some(Edges::all(4.)),
                        ..Default::default()
                    },
                )?;
            }
            let metadata = ui.transparent_panel(
                transport,
                LayoutStyle {
                    kind: LayoutKind::Grid,
                    grid_columns: vec![Fr(1.)],
                    grid_rows: vec![Px(24.), Px(20.)],
                    height: Length::Px(44.),
                    vertical_alignment: Some(Align::Center),
                    ..cell(1, 5)
                },
            )?;
            let heading = ui.label(metadata, "", label_style(1, 1, 24.))?;
            caption(ui, heading, true)?;
            let status = ui.label(metadata, "", label_style(2, 1, 20.))?;
            caption(ui, status, false)?;
            let edit = |col| LayoutStyle {
                height: Length::Px(36.),
                vertical_alignment: Some(Align::Center),
                ..cell(1, col)
            };
            let seek_editor = ui.text_box(transport, "Позиция в секундах", "0", edit(6))?;
            ui.set_tooltip(
                seek_editor,
                "Секунды или ЧЧ:ММ:СС. Enter — перейти, Esc — вернуть позицию",
            )?;
            let seek = button(
                ui,
                transport,
                7,
                "Перейти",
                "Перейти к позиции",
                ButtonChrome::Standard,
            )?;
            let capture = button(ui, transport, 8, "", "Снимок кадра", ButtonChrome::Flat)?;
            let volume_row = row(
                ui,
                bar,
                3,
                vec![Px(122.), Fr(1.), Px(82.), Px(102.), Px(90.)],
                38.,
            )?;
            let mute = button(
                ui,
                volume_row,
                1,
                "Без звука",
                "Выключить или вернуть звук",
                ButtonChrome::Flat,
            )?;
            let volume_slider = ui.slider(
                volume_row,
                SliderSettings {
                    value: 100.,
                    ..Default::default()
                },
                slider_style(2),
            )?;
            ui.set_automation_name(volume_slider, "Громкость в процентах")?;
            let volume_label = ui.label(volume_row, "Уровень", label_style(1, 3, 20.))?;
            caption(ui, volume_label, false)?;
            let volume_editor = ui.text_box(volume_row, "Громкость от 0 до 1", "1", edit(4))?;
            let volume = button(
                ui,
                volume_row,
                5,
                "Задать",
                "Задать громкость",
                ButtonChrome::Standard,
            )?;
            show_part(ui, volume_row, false)?;
            let mut view = Self {
                root,
                canvas,
                heading,
                metadata,
                transport,
                status,
                seek_editor,
                volume_editor,
                volume_row,
                time_row,
                elapsed,
                duration,
                timeline,
                volume_slider,
                session: MediaSession::default(),
                capture: None,
                source: 0,
                shown_time: 0.,
                shown_volume: 100.,
                unmuted: 1.,
                time_draft: NumericField {
                    last: "0".into(),
                    reset: false,
                },
                volume_draft: NumericField {
                    last: "1".into(),
                    reset: false,
                },
                play_label: "Воспроизвести",
                actions: vec![
                    (play, "play"),
                    (back, "back"),
                    (forward, "forward"),
                    (stop, "stop"),
                    (capture, "capture"),
                    (seek, "seek"),
                    (volume, "volume"),
                    (mute, "mute"),
                ],
            };
            view.refresh(ui, Instant::now())?;
            Ok(view)
        })();
        if result.is_err() {
            let _ = ui.remove(root);
        }
        result
    }
    pub fn session(&self) -> &MediaSession {
        &self.session
    }
    pub fn session_mut(&mut self) -> &mut MediaSession {
        &mut self.session
    }
    pub fn take_capture(&mut self) -> Option<Bitmap> {
        self.capture.take()
    }
    /// The play button also pauses. Its identity stays stable across state changes.
    pub fn action_widget(&self, action: &str) -> Option<WidgetId> {
        self.actions
            .iter()
            .find_map(|&(id, key)| (key == action).then_some(id))
    }
    fn can_play(&self) -> bool {
        matches!(
            self.session.state(),
            MediaState::Playing | MediaState::Paused | MediaState::Ended | MediaState::Stopped
        ) && self.session.factory.is_some()
    }
    fn toggle(&mut self, now: Instant) -> Result<(), ControlError> {
        if self.session.state() == MediaState::Playing {
            self.session.pause(now).map_err(error)
        } else {
            self.session.play(now).map_err(error)
        }
    }
    fn target(&self, value: Duration) -> Duration {
        self.session
            .info()
            .and_then(|i| i.duration)
            .map_or(value, |d| {
                value.min(d.saturating_sub(Duration::from_millis(1)))
            })
    }
    fn jump(&mut self, position: Duration, now: Instant) -> Result<(), ControlError> {
        self.session.seek(self.target(position), now).map_err(error)
    }
    fn skip(&mut self, forward: bool, now: Instant) -> Result<(), ControlError> {
        let p = self.session.position();
        let delta = Duration::from_secs(5);
        self.jump(
            if forward {
                p.saturating_add(delta)
            } else {
                p.saturating_sub(delta)
            },
            now,
        )
    }
    fn requested_volume(&self) -> f32 {
        self.session
            .pending_volume
            .map_or(self.session.volume(), |(_, value)| value)
    }
    fn submit(&mut self, ui: &Controls, id: WidgetId, now: Instant) -> Result<(), ControlError> {
        let value = input_text(ui, id)?;
        if id == self.seek_editor {
            let position = parse_time(&value)?;
            self.session
                .seek(position, now)
                .map_err(|_| error("Позиция должна быть раньше конца записи"))?;
            self.time_draft.reset = true;
        } else {
            let level = value
                .parse::<f32>()
                .map_err(|_| error("Укажите громкость от 0 до 1"))?;
            self.session
                .set_volume(level)
                .map_err(|_| error("Укажите громкость от 0 до 1"))?;
            self.volume_draft.reset = true;
        }
        Ok(())
    }
    pub fn activate(&mut self, ui: &Controls, id: WidgetId) -> Result<bool, ControlError> {
        let Some(action) = self
            .actions
            .iter()
            .find_map(|&(btn, key)| (btn == id).then_some(key))
        else {
            return Ok(id == self.canvas);
        };
        if !ui.is_enabled(id) {
            return Ok(false);
        }
        let now = Instant::now();
        match action {
            "play" => self.toggle(now)?,
            "stop" => self.session.stop(),
            "back" | "forward" => self.skip(action == "forward", now)?,
            "capture" => self.capture = Some(self.session.capture().map_err(error)?),
            "seek" => self.submit(ui, self.seek_editor, now)?,
            "volume" => self.submit(ui, self.volume_editor, now)?,
            "mute" => {
                let level = self.requested_volume();
                let next = if level > 0. {
                    self.unmuted = level;
                    0.
                } else {
                    self.unmuted
                };
                self.session.set_volume(next).map_err(error)?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
    pub fn input(&mut self, ui: &Controls, event: &InputEvent) -> Result<bool, ControlError> {
        let InputEvent::KeyDown {
            key,
            modifiers,
            repeat,
        } = event
        else {
            return Ok(false);
        };
        if *modifiers != Modifiers::default() {
            return Ok(false);
        }
        let Some(id) = ui.runtime.focused() else {
            return Ok(false);
        };
        let now = Instant::now();
        if (id == self.seek_editor || id == self.volume_editor) && ui.is_enabled(id) {
            if ui.document(id).is_none_or(|d| d.composition().is_some()) {
                return Ok(false);
            }
            match key {
                Key::Enter => {
                    if !repeat {
                        self.submit(ui, id, now)?;
                    }
                }
                Key::Escape => {
                    if id == self.seek_editor {
                        self.time_draft.reset = true;
                    } else {
                        self.volume_draft.reset = true;
                    }
                }
                _ => return Ok(false),
            }
            return Ok(true);
        }
        if id != self.canvas {
            return Ok(false);
        }
        match key {
            Key::Space if self.can_play() => {
                if !repeat {
                    self.toggle(now)?;
                }
            }
            Key::Escape if self.session.worker.is_some() => self.session.stop(),
            Key::ArrowLeft | Key::ArrowRight | Key::Home | Key::End
                if ui.is_enabled(self.seek_editor) =>
            {
                match key {
                    Key::Home => self.jump(Duration::ZERO, now)?,
                    Key::End => {
                        if let Some(d) = self.session.info().and_then(|i| i.duration) {
                            self.jump(d, now)?;
                        } else {
                            return Ok(false);
                        }
                    }
                    _ => self.skip(*key == Key::ArrowRight, now)?,
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
    // Only the grid tracks change. Preserve focused controls, drafts and dragging.
    fn arrange_transport(&self, ui: &mut Controls, seek: bool) -> Result<(), ControlError> {
        use GridTrack::{Fr, Px};
        let compact = seek && ui.runtime.bounds(self.root).is_some_and(|b| b.width < 760.);
        let node = ui
            .runtime
            .tree()
            .node(self.transport)
            .ok_or_else(|| error("Missing transport"))?;
        let was_compact = node.props.style.grid_rows.len() == 2;
        if compact == was_compact && seek == (node.props.style.grid_columns[2] == Px(58.)) {
            return Ok(());
        }
        let mut style = node.props.style.clone();
        let width = if seek { 58. } else { 0. };
        style.grid_columns[2] = Px(width);
        style.grid_columns[3] = Px(width);
        style.grid_columns[5] = Px(if seek { 102. } else { 0. });
        style.grid_columns[6] = Px(if seek { 90. } else { 0. });
        style.grid_rows = if compact {
            vec![Px(48.), Px(24.)]
        } else {
            vec![Px(48.)]
        };
        style.height = Length::Px(if compact { 78. } else { 48. });
        ui.runtime.apply(Mutation::SetStyle {
            node: self.transport,
            style,
        })?;
        for key in ["back", "forward", "seek"] {
            show_part(ui, self.action_widget(key).unwrap(), seek)?;
        }
        show_part(ui, self.seek_editor, seek)?;
        if compact != was_compact {
            let mut style = ui
                .runtime
                .tree()
                .node(self.metadata)
                .ok_or_else(|| error("Missing metadata"))?
                .props
                .style
                .clone();
            style.grid_rows = if compact {
                vec![Px(24.)]
            } else {
                vec![Px(24.), Px(20.)]
            };
            style.grid_columns = if compact {
                vec![Fr(1.), Fr(1.)]
            } else {
                vec![Fr(1.)]
            };
            style.height = Length::Px(if compact { 24. } else { 44. });
            style.grid_column = if compact {
                GridPlacement {
                    start: Some(1),
                    span: 8,
                }
            } else {
                cell(1, 5).grid_column
            };
            style.grid_row = cell(if compact { 2 } else { 1 }, 1).grid_row;
            ui.runtime.apply(Mutation::SetStyle {
                node: self.metadata,
                style,
            })?;
            let mut status = ui
                .runtime
                .tree()
                .node(self.status)
                .ok_or_else(|| error("Missing status"))?
                .props
                .style
                .clone();
            let slot = if compact { cell(1, 2) } else { cell(2, 1) };
            status.grid_column = slot.grid_column;
            status.grid_row = slot.grid_row;
            ui.runtime.apply(Mutation::SetStyle {
                node: self.status,
                style: status,
            })?;
        }
        Ok(())
    }

    // Never push a playback tick into a slider while it owns pointer capture.
    fn sync_sliders(
        &mut self,
        ui: &mut Controls,
        now: Instant,
        opening: bool,
    ) -> Result<(), ControlError> {
        let duration = self.session.info().and_then(|i| i.duration);
        let limit = duration.map_or(1., |d| d.as_secs_f64());
        let current = ui
            .slider_value(self.timeline)
            .ok_or_else(|| error("Missing timeline"))?;
        if !opening && ui.is_enabled(self.timeline) && self.shown_time != current {
            self.jump(Duration::from_secs_f64(current), now)?;
        }
        let position = self.session.position().as_secs_f64().min(limit);
        if opening
            || ui
                .slider_settings(self.timeline)
                .is_some_and(|settings| settings.maximum != limit)
        {
            ui.configure_slider(
                self.timeline,
                SliderSettings {
                    maximum: limit,
                    value: position,
                    step: if limit < 60. { 0.1 } else { 1. },
                    ..Default::default()
                },
            )?;
        } else if current != position && ui.runtime.captured() != Some(self.timeline) {
            ui.set_slider_value(self.timeline, position)?;
        }
        self.shown_time = ui.slider_value(self.timeline).unwrap();
        let value = ui
            .slider_value(self.volume_slider)
            .ok_or_else(|| error("Missing volume slider"))?;
        if !opening && ui.is_enabled(self.volume_slider) && self.shown_volume != value {
            self.session
                .set_volume((value / 100.) as f32)
                .map_err(error)?;
        }
        let percent = f64::from(self.requested_volume()) * 100.;
        if opening || (value != percent && ui.runtime.captured() != Some(self.volume_slider)) {
            ui.set_slider_value(self.volume_slider, percent)?;
        }
        self.shown_volume = ui.slider_value(self.volume_slider).unwrap();
        Ok(())
    }

    pub fn refresh(&mut self, ui: &mut Controls, now: Instant) -> Result<(), ControlError> {
        self.session.poll(now).map_err(error)?;
        let state = self.session.state();
        let playing = state == MediaState::Playing;
        let ready = matches!(state, MediaState::Playing | MediaState::Paused);
        let caps = self
            .session
            .info()
            .map(|i| i.capabilities)
            .unwrap_or_default();
        let duration = self.session.info().and_then(|i| i.duration);
        let seekable = ready && caps.seek;
        let opening = self.source != self.session.source;
        if opening {
            self.source = self.session.source;
            self.unmuted = 1.;
            self.time_draft.reset = true;
            self.volume_draft.reset = true;
        }
        let volume = caps.volume && ready;
        self.arrange_transport(ui, caps.seek)?;
        show_part(ui, self.time_row, duration.is_some())?;
        show_part(ui, self.volume_row, caps.volume)?;
        for (id, enabled) in [
            (self.timeline, seekable && duration.is_some()),
            (self.seek_editor, seekable),
            (self.volume_slider, volume),
            (self.volume_editor, volume),
        ] {
            if ui.is_enabled(id) != enabled {
                ui.set_enabled(id, enabled)?;
            }
        }
        self.sync_sliders(ui, now, opening)?;
        let position = self.session.position();
        let hours = duration.is_some_and(|d| d.as_secs() >= 3600);
        ui.set_label(self.elapsed, clock(position, hours))?;
        ui.set_label(
            self.duration,
            duration.map_or(String::new(), |d| clock(d, hours)),
        )?;
        if !playing || self.time_draft.reset {
            let seconds = (position.as_millis() as f64 / 1000.)
                .to_string()
                .replace('.', ",");
            self.time_draft.sync(ui, self.seek_editor, seconds)?;
        }
        self.volume_draft.sync(
            ui,
            self.volume_editor,
            self.requested_volume().to_string().replace('.', ","),
        )?;
        let label = match state {
            MediaState::Playing => "Пауза",
            MediaState::Stopped | MediaState::Ended => "С начала",
            _ => "Воспроизвести",
        };
        for &(id, key) in &self.actions {
            let enabled = match key {
                "play" => self.can_play(),
                "stop" => matches!(
                    state,
                    MediaState::Opening
                        | MediaState::Playing
                        | MediaState::Paused
                        | MediaState::Ended
                ),
                "back" | "forward" | "seek" => seekable,
                "capture" => caps.capture && self.session.frame().is_some(),
                "mute" | "volume" => volume,
                _ => false,
            };
            if ui.is_enabled(id) != enabled {
                ui.set_enabled(id, enabled)?;
            }
            match key {
                "play" if self.play_label != label => {
                    ui.set_automation_name(id, label)?;
                    ui.set_tooltip(id, label)?;
                    self.play_label = label;
                }
                "mute" => ui.set_label(
                    id,
                    if self.requested_volume() == 0. {
                        "Вернуть звук"
                    } else {
                        "Без звука"
                    },
                )?,
                _ => {}
            }
            if matches!(key, "play" | "stop" | "capture") {
                paint_button(ui, id, key, playing, enabled)?;
            }
        }
        let state_label = match state {
            MediaState::Empty => "Выберите видео",
            MediaState::Opening => "Открытие…",
            MediaState::Playing => "Воспроизведение",
            MediaState::Paused => "Пауза",
            MediaState::Stopped => "Остановлено",
            MediaState::Ended => "Завершено",
            MediaState::Error => "Ошибка воспроизведения",
        };
        let title = self
            .session
            .info()
            .map_or(state_label, |i| i.title.as_str());
        ui.set_label(self.heading, title)?;
        let mut status = if self.session.info().is_some() {
            state_label.to_owned()
        } else {
            self.session
                .error()
                .map_or_else(String::new, ToString::to_string)
        };
        if caps.live {
            status.push_str("  ·  Прямой эфир");
        }
        if let Some(frame) = self.session.frame() {
            status.push_str(&format!(
                "  ·  {} × {}",
                frame.bitmap.width(),
                frame.bitmap.height()
            ));
        }
        if caps.volume {
            status.push_str(&format!("  ·  {:.0} %", self.session.volume() * 100.));
        }
        ui.set_label(self.status, status)?;
        if let Some(bounds) = ui.runtime.bounds(self.canvas) {
            let mut scene = Scene::default();
            scene.fill(bounds, Color::rgb(14, 18, 27));
            if let Some(frame) = self.session.frame() {
                let bitmap = &frame.bitmap;
                let scale = (bounds.width / bitmap.width() as f32)
                    .min(bounds.height / bitmap.height() as f32)
                    .max(0.);
                let width = bitmap.width() as f32 * scale;
                let height = bitmap.height() as f32 * scale;
                if width > 0. && height > 0. {
                    scene.image(ImagePrimitive::new(
                        bitmap.clone(),
                        Rect::new(
                            bounds.x + (bounds.width - width) / 2.,
                            bounds.y + (bounds.height - height) / 2.,
                            width,
                            height,
                        ),
                    ));
                }
            } else {
                let middle = bounds.y + bounds.height / 2.;
                let message = match state {
                    MediaState::Stopped | MediaState::Ended => {
                        "Нажмите «С начала» или пробел для повтора"
                    }
                    MediaState::Opening => "Загрузка первого кадра",
                    MediaState::Empty => "Откройте локальный видеофайл",
                    MediaState::Error => self
                        .session
                        .error()
                        .map_or("Не удалось открыть источник", |e| {
                            e.0.as_str()
                        }),
                    _ => "Ожидание кадра",
                };
                for (value, y, size) in [
                    (state_label, middle - 31., 21.),
                    (message, middle + 4., 14.),
                ] {
                    let mut line = TextRun::new(
                        value,
                        Rect::new(bounds.x + 12., y, (bounds.width - 24.).max(1.), 32.),
                        if size > 16. {
                            Color::rgb(243, 246, 255)
                        } else {
                            Color::rgb(179, 193, 213)
                        },
                        size,
                    );
                    line.align = TextAlign::Center;
                    line.wrap = false;
                    scene.text(line);
                }
            }
            ui.set_custom_scene(self.canvas, scene)?;
        }
        Ok(())
    }
}
fn paint_button(
    ui: &mut Controls,
    id: WidgetId,
    key: &str,
    playing: bool,
    enabled: bool,
) -> Result<(), ControlError> {
    let Some(b) = ui.runtime.bounds(id) else {
        return Ok(());
    };
    if b.width <= 0. || b.height <= 0. {
        return Ok(());
    }
    let mut scene = Scene::default();
    let x = b.x + b.width / 2.;
    let y = b.y + b.height / 2.;
    let color = if !enabled {
        ui.theme().chrome().disabled_text
    } else if key == "play" {
        ui.theme().on_accent()
    } else {
        ui.theme().tokens().text
    };
    match key {
        "play" if playing => {
            for dx in [-6., 2.] {
                scene.rounded_fill(Rect::new(x + dx, y - 8., 4., 16.), b, 1., color);
            }
        }
        "play" => scene
            .fill_path(FillPath {
                contours: vec![vec![
                    Point::new(x - 5., y - 9.),
                    Point::new(x + 9., y),
                    Point::new(x - 5., y + 9.),
                ]],
                clip: b,
                rule: FillRule::NonZero,
                color,
            })
            .map_err(error)?,
        "stop" => scene.rounded_fill(Rect::new(x - 7., y - 7., 14., 14.), b, 2., color),
        "capture" => {
            scene.rounded_stroke(Rect::new(x - 10., y - 6., 20., 14.), b, 3., 1.6, color);
            scene.rounded_fill(Rect::new(x - 5., y - 9., 10., 4.), b, 1.5, color);
            scene.rounded_stroke(Rect::new(x - 4.5, y - 3.5, 9., 9.), b, 4.5, 1.5, color);
        }
        _ => {}
    }
    ui.set_custom_scene(id, scene)
}
