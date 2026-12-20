//! One host clock for caret, hover, held-button repeat and visual transitions.
use super::*;
use rust_desktop_ui_core::SurfaceShadow;
use std::time::{Duration, Instant};

// The tick is only a wake-up request. Sample by elapsed time, so a busy
// application can skip frames without slowing down a transition.
const FRAME: Duration = Duration::from_millis(16);
const PRESS: Duration = Duration::from_millis(64);
const HOVER: Duration = Duration::from_millis(120);
const SELECT: Duration = Duration::from_millis(160);

trait Blend: Copy + PartialEq {
    fn blend(self, next: Self, t: f32) -> Self;
}
impl Blend for f32 {
    fn blend(self, next: Self, t: f32) -> Self {
        self + (next - self) * t
    }
}
impl Blend for Color {
    fn blend(self, next: Self, t: f32) -> Self {
        // Interpolate premultiplied components to avoid dark flashes when
        // a transparent button acquires a light background.
        let a = self.a.blend(next.a, t);
        if a <= 0. {
            return next;
        }
        let channel = |x: f32, y: f32| ((x * self.a).blend(y * next.a, t) / a).clamp(0., 1.);
        Self {
            r: channel(self.r, next.r),
            g: channel(self.g, next.g),
            b: channel(self.b, next.b),
            a,
        }
    }
}
impl Blend for Rect {
    fn blend(self, next: Self, t: f32) -> Self {
        Rect::new(
            self.x.blend(next.x, t),
            self.y.blend(next.y, t),
            self.width.blend(next.width, t),
            self.height.blend(next.height, t),
        )
    }
}
impl Blend for Option<SurfaceShadow> {
    fn blend(self, next: Self, t: f32) -> Self {
        let invisible = SurfaceShadow {
            opacity: 0.,
            ..self.or(next)?
        };
        let a = self.unwrap_or(invisible);
        let b = next.unwrap_or(invisible);
        Some(SurfaceShadow {
            offset: Point::new(
                a.offset.x.blend(b.offset.x, t),
                a.offset.y.blend(b.offset.y, t),
            ),
            blur: a.blur.blend(b.blur, t),
            opacity: a.opacity.blend(b.opacity, t),
        })
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Face {
    fill: Color,
    border: Color,
    edge: Color,
    shadow: Option<SurfaceShadow>,
    focus: f32,
}
impl Blend for Face {
    fn blend(self, next: Self, t: f32) -> Self {
        Self {
            fill: self.fill.blend(next.fill, t),
            border: self.border.blend(next.border, t),
            edge: self.edge.blend(next.edge, t),
            shadow: self.shadow.blend(next.shadow, t),
            focus: self.focus.blend(next.focus, t),
        }
    }
}

struct Transition<T> {
    from: T,
    to: T,
    start: Instant,
    duration: Duration,
    seen: bool,
}
impl<T: Blend> Transition<T> {
    fn value(&self, now: Instant) -> T {
        let elapsed = now.saturating_duration_since(self.start);
        if elapsed >= self.duration {
            return self.to;
        }
        if elapsed.is_zero() {
            return self.from;
        }
        let remaining = 1. - elapsed.as_secs_f32() / self.duration.as_secs_f32();
        self.from
            .blend(self.to, 1. - remaining * remaining * remaining)
    }
}

#[derive(Default)]
struct Clock {
    now: Option<Instant>,
    deadline: Option<Instant>,
}
impl Clock {
    fn sample<T: Blend>(
        &mut self,
        tracks: &mut HashMap<WidgetId, Transition<T>>,
        id: WidgetId,
        target: T,
        duration: Duration,
        initial: Option<T>,
    ) -> T {
        let Some(now) = self.now else { return target };
        let track = tracks.entry(id).or_insert_with(|| {
            let value = initial.unwrap_or(target);
            Transition {
                from: value,
                to: value,
                start: now,
                duration: Duration::ZERO,
                seen: true,
            }
        });
        track.seen = true;
        let current = track.value(now);
        if target != track.to {
            // A reversal starts at the current interpolated value.
            track.from = current;
            track.to = target;
            track.start = now;
            track.duration = duration;
        }
        let end = track.start + track.duration;
        if now >= end || track.from == target {
            track.duration = Duration::ZERO;
            return target;
        }
        let next = end.min(now + FRAME);
        self.deadline = Some(self.deadline.map_or(next, |d| d.min(next)));
        current
    }
}

fn prune<T>(tracks: &mut HashMap<WidgetId, Transition<T>>) {
    tracks.retain(|_, track| std::mem::take(&mut track.seen));
}

/// Only resolved decorations are retained. No text, documents, input or
/// widget references are captured by a transition.
#[derive(Default)]
pub(super) struct Motion {
    enabled: bool,
    clock: Clock,
    faces: HashMap<WidgetId, Transition<Face>>,
    fills: HashMap<WidgetId, Transition<Color>>,
    switches: HashMap<WidgetId, Transition<f32>>,
    indicators: HashMap<WidgetId, Transition<f32>>,
    tabs: HashMap<WidgetId, Transition<Rect>>,
    menus: HashMap<WidgetId, Transition<f32>>,
    // The marker is painted after its siblings and before the next layer.
    markers: HashMap<WidgetId, (Rect, Rect, Color)>,
    first: bool,
}
impl Motion {
    pub(super) fn reset(&mut self) {
        *self = Self {
            enabled: self.enabled,
            ..Default::default()
        };
    }

    pub(super) fn begin(&mut self, allowed: bool) {
        if !self.enabled || !allowed {
            if self.clock.now.is_some() {
                self.reset();
            }
            return;
        }
        self.first = self.clock.now.is_none();
        let now = Instant::now();
        self.clock.now = Some(self.clock.now.map_or(now, |last| last.max(now)));
        self.clock.deadline = None;
        self.markers.clear();
    }
    pub(super) fn finish(&mut self) {
        prune(&mut self.faces);
        prune(&mut self.fills);
        prune(&mut self.switches);
        prune(&mut self.indicators);
        prune(&mut self.tabs);
        prune(&mut self.menus);
    }

    pub(super) fn button(
        &mut self,
        id: WidgetId,
        style: &mut crate::button::ResolvedButtonStyle,
        state: ButtonVisualState,
    ) {
        if !state.enabled {
            self.faces.remove(&id);
            return;
        }
        let target = Face {
            fill: style.background,
            border: style.border,
            edge: style.bottom_border,
            shadow: style.shadow,
            focus: 0.,
        };
        let face = self.clock.sample(
            &mut self.faces,
            id,
            target,
            if state.pressed { PRESS } else { HOVER },
            None,
        );
        style.background = face.fill;
        style.border = face.border;
        style.bottom_border = face.edge;
        style.shadow = face.shadow;
    }

    pub(super) fn editor(
        &mut self,
        id: WidgetId,
        style: &mut crate::editor::ResolvedEditBoxStyle,
        enabled: bool,
        invalid: bool,
    ) -> f32 {
        // Errors and disabled fields must be legible on the very first frame.
        let focus = if style.focus_visible { 1. } else { 0. };
        if !enabled || invalid {
            self.faces.remove(&id);
            return focus;
        }
        let target = Face {
            fill: style.background,
            border: style.border,
            edge: style.bottom_border.unwrap_or(style.border),
            shadow: None,
            focus,
        };
        let face = self.clock.sample(&mut self.faces, id, target, HOVER, None);
        style.background = face.fill;
        style.border = face.border;
        if face.edge != target.edge {
            style.bottom_border = Some(face.edge);
        }
        face.focus
    }

    pub(super) fn fill(
        &mut self,
        id: WidgetId,
        target: Color,
        enabled: bool,
        pressed: bool,
    ) -> Color {
        if !enabled {
            self.fills.remove(&id);
            return target;
        }
        self.clock.sample(
            &mut self.fills,
            id,
            target,
            if pressed { PRESS } else { HOVER },
            None,
        )
    }

    pub(super) fn thumb(&mut self, id: WidgetId, position: f32, enabled: bool) -> f32 {
        if !enabled {
            self.switches.remove(&id);
            return position;
        }
        self.clock
            .sample(&mut self.switches, id, position, SELECT, None)
    }

    pub(super) fn slider_dot(
        &mut self,
        id: WidgetId,
        enabled: bool,
        hot: bool,
        pressed: bool,
    ) -> f32 {
        if !enabled {
            self.indicators.remove(&id);
            return 0.5;
        }
        let ratio = if pressed {
            0.4
        } else if hot {
            0.7
        } else {
            0.5
        };
        self.clock.sample(
            &mut self.indicators,
            id,
            ratio,
            if pressed { PRESS } else { HOVER },
            None,
        )
    }

    pub(super) fn progress(&mut self, id: WidgetId, fraction: f32, animate: bool) -> f32 {
        if !animate {
            self.indicators.remove(&id);
            return fraction;
        }
        self.clock
            .sample(&mut self.indicators, id, fraction, SELECT, None)
    }

    pub(super) fn tab(
        &mut self,
        owner: WidgetId,
        (strip, origin): (WidgetId, Rect),
        line: Rect,
        clip: Rect,
        color: Color,
        enabled: bool,
    ) -> bool {
        if self.clock.now.is_none() || !enabled {
            self.tabs.remove(&owner);
            return false;
        }
        // Motion belongs to the strip. A scrolling ancestor must move both
        // ends together and must not start a new selection animation.
        let relative = Rect::new(
            line.x - origin.x,
            line.y - origin.y,
            line.width,
            line.height,
        );
        let mut marker = self
            .clock
            .sample(&mut self.tabs, owner, relative, SELECT, None);
        marker.x += origin.x;
        marker.y += origin.y;
        self.markers.insert(strip, (marker, clip, color));
        true
    }

    pub(super) fn paint_marker(&mut self, strip: WidgetId, scene: &mut Scene) {
        if let Some((line, clip, color)) = self.markers.remove(&strip) {
            scene.rounded_fill(line, clip, 1.5, color);
        }
    }

    pub(super) fn reveal(&mut self, id: WidgetId) -> f32 {
        self.clock
            .sample(&mut self.menus, id, 1., HOVER, (!self.first).then_some(0.))
    }

    pub(super) fn finish_menus(&mut self) -> bool {
        let mut changed = false;
        for track in self.menus.values_mut() {
            if !track.duration.is_zero() {
                track.duration = Duration::ZERO;
                changed = true;
            }
        }
        changed
    }
}

impl Controls {
    /// Enable short Fluent transitions in a host that drives
    /// [`Self::next_deadline`] and [`Self::tick`]. Static hosts default to
    /// immediate feedback. Reduced motion and high contrast take precedence.
    pub fn set_visual_transitions(&mut self, enabled: bool) {
        if self.motion.enabled != enabled {
            self.motion.enabled = enabled;
            self.motion.reset();
            self.scene_dirty = true;
        }
    }

    /// The host preference, independent of temporary suppression on blur.
    pub fn visual_transitions(&self) -> bool {
        self.motion.enabled
    }
}

impl Controls {
    pub(super) fn sync_caret_clock(&mut self) {
        let owner = self.runtime.focused().filter(|id| {
            self.window_focused && (self.document(*id).is_some() || self.is_password_box(*id))
        });
        if self.caret_clock.map(|(id, _)| id) != owner {
            self.caret_clock = owner.map(|id| (id, Instant::now() + Duration::from_millis(500)));
        }
    }

    /// Earliest deadline for this retained view. The host may sleep when None.
    pub fn next_deadline(&self) -> Option<Instant> {
        [
            self.caret_clock.map(|(_, deadline)| deadline),
            self.tooltip_deadline(),
            self.repeat_deadline(),
            self.progress_deadline(),
            self.expander_deadline(),
            self.password_deadline(),
            self.notification_deadline(),
            self.motion.clock.deadline,
        ]
        .into_iter()
        .flatten()
        .min()
    }

    /// Advances independent timers. Frequent animation ticks do not accelerate the caret.
    pub fn tick(&mut self, now: Instant) -> Result<bool, ControlError> {
        self.sync_caret_clock();
        let mut changed = false;
        if self.motion.enabled {
            let clock = &mut self.motion.clock;
            if let Some(last) = &mut clock.now {
                *last = (*last).max(now);
            }
            if clock.deadline.is_some_and(|d| now >= d) {
                clock.deadline = None;
                self.scene_dirty = true;
                changed = true;
            }
        }
        if let Some((id, deadline)) = self.caret_clock
            && now >= deadline
        {
            changed |= self.blink_caret();
            self.caret_clock = Some((id, now + Duration::from_millis(500)));
        }
        changed |= self.tooltip_tick(now)?;
        changed |= self.repeat_tick(now)?;
        changed |= self.progress_tick(now);
        changed |= self.expander_tick(now)?;
        changed |= self.password_tick(now)?;
        changed |= self.notification_tick(now)?;
        Ok(changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn animation_ticks_do_not_accelerate_caret_and_blur_stops_all_deadlines() {
        let mut ui = Controls::new(Theme::FluentLight).unwrap();
        let editor = ui
            .edit_box(
                ui.root(),
                "Editor",
                "draft",
                LayoutStyle {
                    height: Length::Px(36.0),
                    ..Default::default()
                },
            )
            .unwrap();
        ui.busy_indicator(
            ui.root(),
            "Working",
            LayoutStyle {
                height: Length::Px(20.0),
                ..Default::default()
            },
        )
        .unwrap();
        ui.runtime.apply(Mutation::Focus(Some(editor))).unwrap();
        ui.update(Size::new(320.0, 140.0)).unwrap();
        let deadline = ui.caret_clock.unwrap().1;
        let initially_visible = ui.caret_visible;
        for milliseconds in (16..500).step_by(16) {
            ui.tick(deadline - Duration::from_millis(500 - milliseconds))
                .unwrap();
            assert_eq!(ui.caret_visible, initially_visible);
        }
        ui.tick(deadline).unwrap();
        assert_ne!(ui.caret_visible, initially_visible);
        ui.tick(deadline + Duration::from_millis(16)).unwrap();
        assert_ne!(ui.caret_visible, initially_visible);
        ui.dispatch(InputEvent::WindowFocused(false)).unwrap();
        ui.tick(deadline + Duration::from_secs(2)).unwrap();
        assert!(ui.next_deadline().is_none());
    }
}

#[cfg(test)]
mod transition_tests {
    use super::*;
    use rust_desktop_ui_core::Modifiers;
    use std::time::{Duration, Instant};

    const SIZE: Size = Size {
        width: 360.,
        height: 260.,
    };
    fn field() -> LayoutStyle {
        LayoutStyle {
            height: Length::Px(36.),
            width: Length::Px(192.),
            ..Default::default()
        }
    }

    fn start(ui: &mut Controls) -> Instant {
        ui.set_visual_transitions(true);
        ui.update(SIZE).unwrap();
        let zero = Instant::now() + Duration::from_secs(60);
        ui.tick(zero).unwrap();
        assert_eq!(ui.next_deadline(), None);
        zero
    }

    #[test]
    fn progress_retargets_from_current_frame_and_reduced_motion_finishes_it() {
        let mut ui = Controls::new(Theme::FluentLight).unwrap();
        let id = ui
            .progress_bar(ui.root(), ProgressBarSettings::default(), field())
            .unwrap();
        let zero = start(&mut ui);
        ui.set_progress_value(id, 100.).unwrap();
        ui.update(SIZE).unwrap();
        assert_eq!(ui.progress_value(id), Some(100.));
        assert_eq!(ui.next_deadline(), Some(zero + FRAME));
        let middle = zero + SELECT / 2;
        assert!(ui.tick(middle).unwrap());
        ui.update(SIZE).unwrap();
        let here = ui.motion.indicators[&id].value(middle);
        assert!(here > 0. && here < 1.);
        ui.set_progress_value(id, 15.).unwrap();
        ui.update(SIZE).unwrap();
        assert_eq!(ui.motion.indicators[&id].from, here);
        assert_eq!(ui.progress_value(id), Some(15.));
        ui.set_reduced_motion(true);
        ui.update(SIZE).unwrap();
        assert!(ui.motion.indicators.is_empty());
        assert_eq!(ui.next_deadline(), None);
        ui.set_reduced_motion(false);
        ui.update(SIZE).unwrap();
        assert_eq!(ui.next_deadline(), None);
        ui.set_progress_value(id, 90.).unwrap();
        ui.update(SIZE).unwrap();
        assert!(ui.next_deadline().is_some());
        ui.set_enabled(id, false).unwrap();
        ui.update(SIZE).unwrap();
        assert_eq!(ui.next_deadline(), None);
    }

    #[test]
    fn slider_animates_only_the_dot_and_never_delays_dragging() {
        let mut ui = Controls::new(Theme::FluentDark).unwrap();
        let id = ui
            .slider(
                ui.root(),
                SliderSettings {
                    value: 50.,
                    ..Default::default()
                },
                field(),
            )
            .unwrap();
        let zero = start(&mut ui);
        let b = ui.runtime.bounds(id).unwrap();
        let position = Point::new(b.x + b.width * 0.5, b.y + b.height * 0.5);
        ui.dispatch(InputEvent::PointerMoved { position }).unwrap();
        ui.update(SIZE).unwrap();
        assert_eq!(ui.motion.indicators[&id].to, 0.7);
        let now = zero + HOVER / 2;
        ui.tick(now).unwrap();
        ui.update(SIZE).unwrap();
        let here = ui.motion.indicators[&id].value(now);
        assert!(here > 0.5 && here < 0.7);
        ui.dispatch(InputEvent::PointerDown {
            position,
            button: PointerButton::Primary,
            modifiers: Default::default(),
        })
        .unwrap();
        ui.dispatch(InputEvent::PointerMoved {
            position: Point::new(b.x + b.width, position.y),
        })
        .unwrap();
        ui.update(SIZE).unwrap();
        assert_eq!(ui.slider_value(id), Some(100.));
        assert_eq!(ui.motion.indicators[&id].from, here);
        assert_eq!(ui.motion.indicators[&id].to, 0.4);
        ui.tick(now + PRESS).unwrap();
        ui.update(SIZE).unwrap();
        assert_eq!(ui.next_deadline(), None);
    }

    #[test]
    fn switch_reverses_from_current_frame_without_delaying_the_value() {
        let mut ui = Controls::new(Theme::FluentLight).unwrap();
        assert!(!ui.visual_transitions());
        let id = ui.switch(ui.root(), "Switch", false, field()).unwrap();
        let zero = start(&mut ui);
        ui.set_checked(id, true).unwrap();
        ui.update(SIZE).unwrap();
        assert_eq!(ui.checked(id), Some(true));
        assert_eq!(ui.next_deadline(), Some(zero + FRAME));
        let middle = zero + SELECT / 2;
        assert!(ui.tick(middle).unwrap());
        ui.update(SIZE).unwrap();
        assert_eq!(ui.motion.switches[&id].value(middle), 0.875);
        ui.set_checked(id, false).unwrap();
        ui.update(SIZE).unwrap();
        assert_eq!(ui.motion.switches[&id].from, 0.875);
        assert_eq!(ui.checked(id), Some(false));
        assert!(ui.tick(middle + SELECT).unwrap());
        ui.update(SIZE).unwrap();
        assert_eq!(ui.motion.switches[&id].value(middle + SELECT), 0.);
        assert_eq!(ui.next_deadline(), None);
        assert!(!ui.tick(middle + SELECT * 2).unwrap());
    }

    #[test]
    fn hover_press_disable_and_remove_clear_obsolete_deadlines() {
        let mut ui = Controls::new(Theme::FluentDark).unwrap();
        let id = ui.button(ui.root(), "Action", None, field()).unwrap();
        let zero = start(&mut ui);
        let position = Point::new(25., 24.);
        ui.dispatch(InputEvent::PointerMoved { position }).unwrap();
        ui.update(SIZE).unwrap();
        assert_eq!(ui.motion.faces[&id].duration, HOVER);
        ui.tick(zero + FRAME).unwrap();
        ui.update(SIZE).unwrap();
        let current = ui.motion.faces[&id].value(zero + FRAME);
        ui.dispatch(InputEvent::PointerDown {
            position,
            button: PointerButton::Primary,
            modifiers: Modifiers::default(),
        })
        .unwrap();
        ui.update(SIZE).unwrap();
        assert_eq!(ui.motion.faces[&id].duration, PRESS);
        assert!(ui.motion.faces[&id].from == current);
        ui.set_enabled(id, false).unwrap();
        ui.update(SIZE).unwrap();
        assert!(!ui.motion.faces.contains_key(&id));
        assert_eq!(ui.next_deadline(), None);
        let other = ui.switch(ui.root(), "Other", false, field()).unwrap();
        ui.update(SIZE).unwrap();
        ui.set_checked(other, true).unwrap();
        ui.update(SIZE).unwrap();
        assert!(ui.next_deadline().is_some());
        ui.remove(other).unwrap();
        ui.update(SIZE).unwrap();
        assert!(ui.motion.switches.is_empty());
        assert_eq!(ui.next_deadline(), None);
    }

    #[test]
    fn suppress_or_interrupt_motion_without_leaving_partial_decorations() {
        for mode in 0..5 {
            let mut ui = Controls::new(Theme::FluentLight).unwrap();
            let id = ui.switch(ui.root(), "Switch", false, field()).unwrap();
            start(&mut ui);
            ui.set_checked(id, true).unwrap();
            ui.update(SIZE).unwrap();
            assert!(ui.next_deadline().is_some());
            match mode {
                0 => ui.set_reduced_motion(true),
                1 => ui.set_theme(Theme::HighContrastDark).unwrap(),
                2 => {
                    ui.dispatch(InputEvent::WindowFocused(false)).unwrap();
                }
                3 => ui.set_visual_transitions(false),
                _ => {
                    ui.update(Size::new(300., 200.)).unwrap();
                }
            }
            ui.update(SIZE).unwrap();
            assert_eq!(ui.next_deadline(), None);
            assert_eq!(ui.checked(id), Some(true));
            let finished = ui.scene().rounded_rectangles.clone();
            ui.set_visual_transitions(false);
            ui.update(SIZE).unwrap();
            assert_eq!(finished, ui.scene().rounded_rectangles);
        }
    }

    #[test]
    fn editor_focus_runs_independently_of_the_caret_and_errors_are_immediate() {
        let mut ui = Controls::new(Theme::FluentLight).unwrap();
        let id = ui.edit_box(ui.root(), "Editor", "", field()).unwrap();
        ui.set_editor_validation(
            id,
            EditorValidation {
                is_required: true,
                message: "Required".into(),
            },
        )
        .unwrap();
        let zero = start(&mut ui);
        ui.runtime.apply(Mutation::Focus(Some(id))).unwrap();
        ui.update(SIZE).unwrap();
        let focus_width = |ui: &Controls| {
            ui.scene()
                .rectangles
                .iter()
                .find(|r| r.color == ui.theme().tokens().focus && r.bounds.height == 2.)
                .unwrap()
                .bounds
                .width
        };
        let width = focus_width(&ui);
        assert!(width > 0. && width < 60.);
        ui.tick(zero + FRAME).unwrap();
        ui.update(SIZE).unwrap();
        assert!(focus_width(&ui) > width);
        assert_eq!(ui.runtime.focused(), Some(id));
        ui.commit_edit(id).unwrap();
        ui.update(SIZE).unwrap();
        assert!(
            ui.scene()
                .rectangles
                .iter()
                .any(|r| r.color == ui.theme().tokens().error
                    && r.bounds.height == 2.
                    && r.bounds.width > 170.)
        );
        assert_eq!(ui.motion.clock.deadline, None);
        assert!(ui.caret_clock.is_some());
    }

    #[test]
    fn marker_moves_between_real_headers_and_keeps_page_identity() {
        let mut ui = Controls::new(Theme::FluentLight).unwrap();
        let tabs = ui
            .tabbed_group(
                ui.root(),
                vec![GroupTab::new("One"), GroupTab::new("Another")],
                0,
                LayoutStyle {
                    height: Length::Px(180.),
                    ..Default::default()
                },
            )
            .unwrap();
        let zero = start(&mut ui);
        let marker = |ui: &Controls| {
            ui.scene()
                .rounded_rectangles
                .iter()
                .find(|r| r.color == ui.theme().tokens().focus && r.bounds.height == 3.)
                .unwrap()
                .bounds
        };
        let before = marker(&ui);
        ui.select_tab(tabs.container, 1).unwrap();
        ui.update(SIZE).unwrap();
        assert_eq!(ui.selected_tab(tabs.container), Some(1));
        assert_eq!(before, marker(&ui));
        ui.tick(zero + FRAME).unwrap();
        ui.update(SIZE).unwrap();
        let moving = marker(&ui);
        ui.tick(zero + SELECT).unwrap();
        ui.update(SIZE).unwrap();
        let after = marker(&ui);
        assert!(before.x < moving.x && moving.x < after.x);
        assert!(after.width > before.width);
        assert!(ui.runtime.tree().node(tabs.contents[0]).is_some());
        assert_eq!(ui.next_deadline(), None);
    }

    #[test]
    fn menu_reveal_preserves_placement_and_keyboard_navigation_finishes_it() {
        let mut ui = Controls::new(Theme::FluentLight).unwrap();
        ui.commands_mut().register("save", "Save");
        let entries =
            ["One", "Two", "Three", "Four"].map(|s| MenuEntry::Item(MenuItem::new(s, "save")));
        let id = ui
            .dropdown_button(ui.root(), "Actions", &entries, field())
            .unwrap();
        let zero = start(&mut ui);
        ui.expand_popup(id).unwrap();
        ui.update(SIZE).unwrap();
        let level = *ui.motion.menus.keys().next().unwrap();
        let bounds = ui.runtime.bounds(level).unwrap();
        assert_eq!(ui.motion.menus[&level].duration, HOVER);
        assert!(ui.tick(zero + FRAME).unwrap());
        ui.update(SIZE).unwrap();
        assert_eq!(ui.runtime.bounds(level), Some(bounds));
        ui.dispatch(InputEvent::KeyDown {
            key: Key::ArrowDown,
            modifiers: Modifiers::default(),
            repeat: false,
        })
        .unwrap();
        ui.update(SIZE).unwrap();
        assert_eq!(ui.motion.menus[&level].duration, Duration::ZERO);
        assert_eq!(ui.popup_depth(), 1);
        ui.close_popup().unwrap();
        ui.update(SIZE).unwrap();
        assert!(ui.motion.menus.is_empty());
    }

    #[test]
    fn list_selection_and_composite_focus_do_not_wait_for_motion() {
        let mut ui = Controls::new(Theme::FluentDark).unwrap();
        let list = ui
            .list_box(
                ui.root(),
                "Statuses",
                vec![
                    SelectionItem::new("one", "One"),
                    SelectionItem::new("two", "Two"),
                ],
                Default::default(),
                LayoutStyle {
                    height: Length::Px(100.),
                    ..field()
                },
            )
            .unwrap();
        let combo = ui
            .combo_box(
                ui.root(),
                "Choose",
                vec![SelectionItem::new("a", "A")],
                Default::default(),
                field(),
            )
            .unwrap();
        let zero = start(&mut ui);
        ui.set_selected_keys(list.container, &["two".into()])
            .unwrap();
        ui.runtime
            .apply(Mutation::Focus(Some(combo.editor)))
            .unwrap();
        ui.update(SIZE).unwrap();
        assert_eq!(ui.selected_keys(list.container).unwrap(), ["two"]);
        assert!(
            ui.motion
                .fills
                .values()
                .any(|track| track.duration == HOVER)
        );
        assert_eq!(ui.motion.faces[&combo.container].to.focus, 1.);
        ui.tick(zero + HOVER).unwrap();
        ui.update(SIZE).unwrap();
        assert_eq!(ui.motion.clock.deadline, None);
        ui.open_editor_popup(combo.container).unwrap();
        ui.update(SIZE).unwrap();
        assert_eq!(
            ui.motion.faces[&combo.container].value(zero + HOVER).focus,
            1.
        );
        assert_eq!(ui.motion.faces[&combo.container].to.focus, 1.);
    }

    #[test]
    fn flipped_menus_keep_the_edge_nearest_to_the_anchor() {
        let full = Rect::new(40., 20., 160., 120.);
        for (anchor, nested, expected) in [
            (
                Rect::new(50., 0., 60., 20.),
                false,
                Rect::new(40., 20., 160., 40.),
            ),
            (
                Rect::new(50., 140., 60., 20.),
                false,
                Rect::new(40., 100., 160., 40.),
            ),
            (
                Rect::new(0., 20., 40., 20.),
                true,
                Rect::new(40., 20., 40., 120.),
            ),
            (
                Rect::new(200., 20., 40., 20.),
                true,
                Rect::new(160., 20., 40., 120.),
            ),
        ] {
            assert_eq!(
                popup::reveal_panel(full, anchor, nested, 0.),
                Some(expected)
            );
            assert_eq!(popup::reveal_panel(full, anchor, nested, 1.), None);
        }
    }
}
