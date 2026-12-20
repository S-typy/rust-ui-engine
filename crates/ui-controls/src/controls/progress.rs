//! Host-driven progress animation; no background timer or hidden-window work.
use super::*;
use std::time::{Duration, Instant};

#[derive(Default)]
pub(super) struct ProgressAnimation {
    active: HashSet<WidgetId>,
    reduced_motion: bool,
    last_frame: Option<Instant>,
    phase: f32,
}

// Two passes half a cycle apart overlap near the ends. Each pass has
// zero velocity at entry and exit, including at the phase wrap.
fn busy_segments(phase: f32) -> [(f32, f32); 2] {
    fn ease(t: f32) -> f32 {
        let t = (t / 0.45).clamp(0., 1.);
        t * t * (3. - 2. * t)
    }
    [phase, (phase + 0.5) % 1.].map(|t| (ease(t - 0.18), ease(t)))
}

impl Controls {
    /// Indeterminate mode preserves the stored numeric value for a later return to determinate mode.
    pub fn set_progress_indeterminate(
        &mut self,
        id: WidgetId,
        indeterminate: bool,
    ) -> Result<(), ControlError> {
        if self.progress_settings(id).is_none() {
            return Err(ControlError::Invalid("Unknown ProgressBar".into()));
        }
        if indeterminate {
            self.progress_animation.active.insert(id);
        } else {
            self.progress_animation.active.remove(&id);
        }
        self.scene_dirty = true;
        Ok(())
    }

    pub fn progress_indeterminate(&self, id: WidgetId) -> Option<bool> {
        self.progress_settings(id)?;
        Some(self.progress_animation.active.contains(&id))
    }

    /// Reduced motion uses a stationary busy segment and stops animation deadlines.
    pub fn set_reduced_motion(&mut self, reduced: bool) {
        if self.progress_animation.reduced_motion != reduced {
            self.progress_animation.reduced_motion = reduced;
            self.motion.reset();
            self.progress_animation.last_frame = None;
            self.scene_dirty = true;
        }
    }

    pub fn reduced_motion(&self) -> bool {
        self.progress_animation.reduced_motion
    }

    pub fn busy_indicator(
        &mut self,
        parent: WidgetId,
        label: impl Into<String>,
        style: LayoutStyle,
    ) -> Result<WidgetId, ControlError> {
        let label = label.into();
        TextLimits::default().validate(&label).map_err(edit_error)?;
        let id = self.progress_bar(parent, ProgressBarSettings::default(), style)?;
        self.set_automation_name(id, label)?;
        self.set_progress_indeterminate(id, true)?;
        Ok(id)
    }

    fn progress_animating(&self) -> bool {
        self.window_focused
            && !self.reduced_motion()
            && self.progress_animation.active.iter().any(|id| {
                self.is_enabled(*id)
                    && self.runtime.bounds(*id).is_some_and(|bounds| {
                        self.runtime
                            .clip(*id)
                            .and_then(|clip| clip.intersection(bounds))
                            .is_some_and(|rect| rect.width > 0.0 && rect.height > 0.0)
                    })
            })
    }

    pub fn progress_deadline(&self) -> Option<Instant> {
        self.progress_animating().then(|| {
            self.progress_animation
                .last_frame
                .unwrap_or_else(Instant::now)
                + Duration::from_millis(16)
        })
    }

    /// Advance once at the host clock. Large gaps are bounded to prevent catch-up work.
    pub fn progress_tick(&mut self, now: Instant) -> bool {
        if !self.progress_animating() {
            self.progress_animation.last_frame = None;
            return false;
        }
        let elapsed = self
            .progress_animation
            .last_frame
            .map_or(Duration::from_millis(16), |last| {
                now.saturating_duration_since(last)
            });
        if elapsed < Duration::from_millis(16) {
            return false;
        }
        self.progress_animation.phase =
            (self.progress_animation.phase + elapsed.as_secs_f32().min(0.1) / 2.0) % 1.0;
        self.progress_animation.last_frame = Some(now);
        self.scene_dirty = true;
        true
    }

    pub(super) fn retain_progress_animations(&mut self) {
        self.progress_animation
            .active
            .retain(|id| self.runtime.tree().node(*id).is_some());
    }

    pub(super) fn paint_progress_track(&mut self, bounds: Rect, clip: Rect, compact: bool) -> Rect {
        let height = 4.0_f32.min(bounds.height);
        let track = Rect::new(
            bounds.x,
            bounds.y + (bounds.height - height) * 0.5,
            bounds.width,
            height,
        );
        let base = if self.theme.uses_fluent_shades() && !compact {
            height.min(2.)
        } else {
            height
        };
        let rail = Rect::new(track.x, track.y + (height - base) * 0.5, track.width, base);
        editor_fill(
            &mut self.scene,
            rail,
            clip,
            base * 0.5,
            self.theme.chrome().divider,
        );
        track
    }

    pub(super) fn paint_busy_progress(&mut self, id: WidgetId, bounds: Rect, clip: Rect) -> bool {
        if !self.progress_animation.active.contains(&id) {
            return false;
        }
        let Some(clip) = bounds.intersection(clip) else {
            return true;
        };
        let track = self.paint_progress_track(bounds, clip, false);
        let enabled = self.is_enabled(id);
        let color = if enabled {
            self.theme.tokens().focus
        } else {
            self.theme.chrome().disabled_text
        };
        let segments = if self.reduced_motion() || !enabled {
            [(0.35, 0.65), (0., 0.)]
        } else {
            busy_segments(self.progress_animation.phase)
        };
        for (start, end) in segments {
            if end > start {
                let busy = Rect::new(
                    track.x + start * track.width,
                    track.y,
                    (end - start) * track.width,
                    track.height,
                );
                editor_fill(&mut self.scene, busy, clip, track.height * 0.5, color);
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn busy_cycle_always_has_visible_ink_and_wraps_continuously() {
        for frame in 0..=2000 {
            let segments = busy_segments(frame as f32 / 2000.);
            let mut coverage = 0.;
            for (start, end) in segments {
                assert!(0. <= start && start <= end && end <= 1.);
                coverage += end - start;
            }
            assert!((0.08..0.65).contains(&coverage), "{frame}: {segments:?}");
        }
        assert_eq!(busy_segments(0.)[1], busy_segments(1.)[1]);
        assert_eq!(busy_segments(0.)[0], (0., 0.));
        assert_eq!(busy_segments(1.)[0], (1., 1.));
    }

    #[test]
    fn busy_value_and_deadlines_follow_visibility_and_motion() {
        let mut ui = Controls::new(Theme::FluentLight).unwrap();
        let id = ui
            .busy_indicator(
                ui.root(),
                "Working",
                LayoutStyle {
                    width: Length::Px(200.0),
                    height: Length::Px(24.0),
                    ..Default::default()
                },
            )
            .unwrap();
        ui.set_progress_value(id, 37.0).unwrap();
        ui.update(Size::new(300.0, 100.0)).unwrap();
        assert_eq!(ui.progress_value(id), Some(37.0));
        assert!(ui.progress_deadline().is_some());
        let now = Instant::now();
        assert!(ui.progress_tick(now));
        assert!(!ui.progress_tick(now));
        ui.set_reduced_motion(true);
        assert!(ui.progress_deadline().is_none());
        assert!(!ui.progress_tick(now + Duration::from_secs(1)));
        ui.set_reduced_motion(false);
        ui.edit_props(id, |props| props.collapsed = true).unwrap();
        ui.update(Size::new(300.0, 100.0)).unwrap();
        assert!(ui.progress_deadline().is_none());
        ui.set_progress_indeterminate(id, false).unwrap();
        assert_eq!(ui.progress_value(id), Some(37.0));
    }
}
