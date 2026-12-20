//! Two-axis scrolling with overlay or inset scroll bars and retained pointer capture.
use super::*;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ScrollBarVisibility {
    #[default]
    Auto,
    /// Scrolling remains enabled, but the bar is never painted or hit tested.
    Hidden,
    /// No scrolling on this axis; content fills the viewport dimension.
    Disabled,
    /// The bar is visible even when its thumb covers the complete track.
    Visible,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ScrollSettings {
    pub horizontal: ScrollBarVisibility,
    pub vertical: ScrollBarVisibility,
}

impl Default for ScrollSettings {
    fn default() -> Self {
        Self {
            horizontal: ScrollBarVisibility::Disabled,
            vertical: ScrollBarVisibility::Auto,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct ScrollDrag {
    pub(super) id: WidgetId,
    horizontal: bool,
    // Fraction of the thumb length, so a resize preserves the grab point.
    grab: f32,
}

#[derive(Clone, Copy)]
struct ScrollBar {
    track: Rect,
    thumb: Rect,
    inset: bool,
    horizontal: bool,
    maximum: f32,
}

/// Placement of the bars relative to the scrollable content.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScrollBarPlacement {
    /// Preserve the entire layout area, including the space behind the bars.
    #[default]
    Overlay,
    /// Reserve a strip for each visible bar outside the child viewport.
    Inset,
}

#[derive(Clone, Copy)]
struct ScrollGeometry {
    viewport: Rect,
    gutter: Size,
    horizontal: bool,
    vertical: bool,
}

impl ScrollGeometry {
    fn new(bounds: Rect, extent: Size, settings: ScrollSettings, thickness: f32) -> Self {
        let visible = |mode, total, available| {
            mode == ScrollBarVisibility::Visible
                || mode == ScrollBarVisibility::Auto && total > available
        };
        let mut viewport = bounds;
        let mut gutter = Size::ZERO;
        let mut horizontal = false;
        let mut vertical = false;
        if bounds.width >= 12. && bounds.height >= 12. {
            // Start with no bars on every resize. Either strip may induce the
            // other, but a smaller viewport can never remove an existing bar.
            let strip = thickness.min(bounds.width * 0.5).min(bounds.height * 0.5);
            for _ in 0..2 {
                horizontal = visible(settings.horizontal, extent.width, viewport.width);
                vertical = visible(settings.vertical, extent.height, viewport.height);
                gutter.width = if vertical { strip } else { 0. };
                gutter.height = if horizontal { strip } else { 0. };
                viewport.width = bounds.width - gutter.width;
                viewport.height = bounds.height - gutter.height;
            }
        }
        Self {
            viewport,
            gutter,
            horizontal,
            vertical,
        }
    }
}

impl Controls {
    fn scroll_geometry(&self, id: WidgetId) -> Option<ScrollGeometry> {
        let Kind::Scroll {
            extent,
            settings,
            placement,
            ..
        } = self.controls.get(&id)?.kind
        else {
            return None;
        };
        let thickness = match placement {
            ScrollBarPlacement::Overlay => 0.,
            ScrollBarPlacement::Inset => match self.theme.density() {
                crate::ThemeDensity::Compact => 12.,
                crate::ThemeDensity::Comfortable => 14.,
                crate::ThemeDensity::Touch => 16.,
            },
        };
        Some(ScrollGeometry::new(
            self.runtime.bounds(id)?,
            extent,
            settings,
            thickness,
        ))
    }

    /// The area available for content, excluding any inset bars.
    pub fn scroll_viewport(&self, id: WidgetId) -> Option<Rect> {
        self.scroll_geometry(id).map(|g| g.viewport)
    }

    /// Change the bar placement without replacing the content host.
    pub fn set_scroll_bar_placement(
        &mut self,
        id: WidgetId,
        placement: ScrollBarPlacement,
    ) -> Result<(), ControlError> {
        let Some(Control {
            kind: Kind::Scroll { placement: old, .. },
            ..
        }) = self.controls.get_mut(&id)
        else {
            return Err(ControlError::Invalid("Unknown scroll viewer".into()));
        };
        if *old != placement {
            *old = placement;
            self.scene_dirty = true;
            self.sync_scroll_geometry(id)?;
        }
        Ok(())
    }

    pub(super) fn sync_scroll_geometry(&mut self, id: WidgetId) -> Result<(), ControlError> {
        let geometry = self.scroll_geometry(id);
        if self.scroll_drag.is_some_and(|drag| {
            drag.id == id
                && (!self.is_enabled(id)
                    || geometry.is_none_or(|g| {
                        if drag.horizontal {
                            !g.horizontal
                        } else {
                            !g.vertical
                        }
                    }))
        }) {
            self.scroll_drag = None;
            if self.runtime.captured() == Some(id) {
                self.runtime.apply(Mutation::CapturePointer(None))?;
            }
            self.scene_dirty = true;
        }
        let Some(geometry) = geometry else {
            return Ok(());
        };
        let Some(node) = self.runtime.tree().node(id) else {
            return Ok(());
        };
        let offset = node.props.scroll;
        if node.props.style.overlay_gutter != geometry.gutter {
            self.edit_props(id, |p| p.style.overlay_gutter = geometry.gutter)?;
        }
        self.scroll_to_point(id, offset)
    }

    /// Reveal a virtual item's content-local rectangle with the smallest
    /// possible scroll. No widget needs to exist for this rectangle. Oversized
    /// targets align their leading edge; disabled axes remain unchanged.
    /// Returns whether either offset changed. Does not move keyboard focus.
    pub fn scroll_rect_into_view(
        &mut self,
        id: WidgetId,
        target: Rect,
    ) -> Result<bool, ControlError> {
        if !target.is_valid()
            || !(target.x + target.width).is_finite()
            || !(target.y + target.height).is_finite()
        {
            return Err(ControlError::Invalid(
                "Invalid bring-into-view rectangle".into(),
            ));
        }
        let current = self
            .scroll_offset(id)
            .ok_or_else(|| ControlError::Invalid("Unknown scroll viewer".into()))?;
        let viewport = self.scroll_viewport(id).ok_or_else(|| {
            ControlError::Invalid("Scroll viewer must be attached, visible and arranged".into())
        })?;
        let reveal = |offset: f32, start: f32, size: f32, length: f32| {
            if start < offset || size > length {
                start
            } else if start + size > offset + length {
                start + size - length
            } else {
                offset
            }
        };
        self.scroll_to_point(
            id,
            Point::new(
                reveal(current.x, target.x, target.width, viewport.width),
                reveal(current.y, target.y, target.height, viewport.height),
            ),
        )?;
        Ok(self.scroll_offset(id) != Some(current))
    }

    /// Reveal an arranged retained descendant through every enclosing scroll
    /// viewer, from the innermost outwards. Each inner viewport clips the area
    /// requested from its parent. Hidden, collapsed and detached targets are
    /// rejected without changing offsets. Focus and child identities survive.
    pub fn bring_into_view(&mut self, id: WidgetId) -> Result<bool, ControlError> {
        let mut target = self.runtime.bounds(id).ok_or_else(|| {
            ControlError::Invalid(
                "Bring-into-view target must be attached, visible and arranged".into(),
            )
        })?;
        let mut ancestors = Vec::new();
        let mut parent = self.runtime.tree().parent(id);
        while let Some(id) = parent {
            if self.scroll_offset(id).is_some() {
                ancestors.push(id);
            }
            parent = self.runtime.tree().parent(id);
        }
        let mut changed = false;
        for id in ancestors {
            let Some(viewport) = self.scroll_viewport(id) else {
                continue;
            };
            let old = self.scroll_offset(id).unwrap();
            let local = Rect::new(
                target.x - viewport.x + old.x,
                target.y - viewport.y + old.y,
                target.width,
                target.height,
            );
            changed |= self.scroll_rect_into_view(id, local)?;
            let new = self.scroll_offset(id).unwrap();
            target.x -= new.x - old.x;
            target.y -= new.y - old.y;
            target = target
                .intersection(viewport)
                .unwrap_or(Rect::new(viewport.x, viewport.y, 0.0, 0.0));
        }
        Ok(changed)
    }

    pub(super) fn scroll_wheel_from(
        &mut self,
        id: WidgetId,
        delta: Point,
    ) -> Result<(), ControlError> {
        if !delta.is_finite() {
            return Ok(());
        }
        let mut next = self.scroll_ancestor(id);
        while let Some(id) = next {
            if self.is_enabled(id) {
                let current = self.scroll_offset(id).unwrap_or(Point::ZERO);
                // Widen the sum so finite f32 wheel deltas cannot overflow.
                let add = |a: f32, b: f32| {
                    (f64::from(a) + f64::from(b)).clamp(-f64::from(f32::MAX), f64::from(f32::MAX))
                        as f32
                };
                self.scroll_to_point(
                    id,
                    Point::new(add(current.x, delta.x), add(current.y, delta.y)),
                )?;
                if self.scroll_offset(id) != Some(current) {
                    break;
                }
            }
            next = self
                .runtime
                .tree()
                .parent(id)
                .and_then(|parent| self.scroll_ancestor(parent));
        }
        Ok(())
    }

    /// Current logical offset of a live scroll viewer.
    pub fn scroll_offset(&self, id: WidgetId) -> Option<Point> {
        if !matches!(self.controls.get(&id)?.kind, Kind::Scroll { .. }) {
            return None;
        }
        Some(self.runtime.tree().node(id)?.props.scroll)
    }

    /// Select enabled axes and bar visibility without replacing content.
    pub fn configure_scroll_view(
        &mut self,
        id: WidgetId,
        settings: ScrollSettings,
    ) -> Result<(), ControlError> {
        let Some(Control {
            kind:
                Kind::Scroll {
                    extent,
                    settings: old,
                    ..
                },
            ..
        }) = self.controls.get_mut(&id)
        else {
            return Err(ControlError::Invalid("Unknown scroll viewer".into()));
        };
        if *old == settings {
            return Ok(());
        }
        *old = settings;
        let extent = *extent;
        self.set_scroll_extent_size(id, extent)?;
        self.scroll_to_point(id, self.scroll_offset(id).unwrap_or(Point::ZERO))?;
        self.scene_dirty = true;
        Ok(())
    }

    /// Set the content's measured extent. Disabled axes still fill the viewport.
    pub fn set_scroll_extent_size(&mut self, id: WidgetId, size: Size) -> Result<(), ControlError> {
        if !size.is_valid() {
            return Err(ControlError::Invalid("Invalid scroll extent".into()));
        }
        let Some(Control {
            kind:
                Kind::Scroll {
                    content,
                    extent,
                    settings,
                    ..
                },
            ..
        }) = self.controls.get_mut(&id)
        else {
            return Err(ControlError::Invalid("Unknown scroll viewer".into()));
        };
        let extent_changed = *extent != size;
        *extent = size;
        let (content, settings) = (*content, *settings);
        let width = if settings.horizontal == ScrollBarVisibility::Disabled {
            Length::Percent(1.0)
        } else {
            Length::Px(size.width)
        };
        let height = if settings.vertical == ScrollBarVisibility::Disabled {
            Length::Percent(1.0)
        } else {
            Length::Px(size.height)
        };
        if !extent_changed
            && self.runtime.tree().node(content).is_some_and(|node| {
                node.props.style.width == width && node.props.style.height == height
            })
        {
            return Ok(());
        }
        self.edit_props(content, |props| {
            props.style.width = width;
            props.style.height = height;
        })?;
        self.scene_dirty = true;
        Ok(())
    }

    /// Publish a measured overflow extent without changing the retained content
    /// size. Layout adapters use this when content follows viewport width and
    /// overflowing descendants determine the scrollable area.
    pub fn set_scroll_measured_extent(
        &mut self,
        id: WidgetId,
        size: Size,
    ) -> Result<(), ControlError> {
        if !size.is_valid() {
            return Err(ControlError::Invalid("Invalid scroll extent".into()));
        }
        let Some(Control {
            kind: Kind::Scroll { extent, .. },
            ..
        }) = self.controls.get_mut(&id)
        else {
            return Err(ControlError::Invalid("Unknown scroll viewer".into()));
        };
        if *extent != size {
            *extent = size;
            self.scene_dirty = true;
        }
        self.scroll_to_point(id, self.scroll_offset(id).unwrap_or(Point::ZERO))
    }

    /// Scroll both axes atomically, clamping to current viewport and enabled axes.
    pub fn scroll_to_point(&mut self, id: WidgetId, desired: Point) -> Result<(), ControlError> {
        if !desired.is_finite() {
            return Err(ControlError::Invalid("Scroll must be finite".into()));
        }
        let Some(Control {
            kind: Kind::Scroll {
                extent, settings, ..
            },
            ..
        }) = self.controls.get(&id)
        else {
            return Ok(());
        };
        let viewport = self
            .scroll_viewport(id)
            .unwrap_or(Rect::new(0.0, 0.0, 0.0, 0.0));
        let clamp = |value: f32, extent: f32, viewport: f32, setting| {
            if setting == ScrollBarVisibility::Disabled {
                0.0
            } else {
                value.clamp(0.0, (extent - viewport).max(0.0))
            }
        };
        let next = Point::new(
            clamp(desired.x, extent.width, viewport.width, settings.horizontal),
            clamp(desired.y, extent.height, viewport.height, settings.vertical),
        );
        self.edit_props(id, |props| props.scroll = next)
    }

    pub(super) fn scroll_key(&mut self, id: WidgetId, key: Key) -> Result<(), ControlError> {
        let Some(current) = self.scroll_offset(id) else {
            return Ok(());
        };
        let page = self.scroll_viewport(id).map_or(0.0, |r| r.height * 0.8);
        let desired = match key {
            Key::ArrowDown => Point::new(current.x, current.y + 40.0),
            Key::ArrowUp => Point::new(current.x, current.y - 40.0),
            Key::ArrowRight => Point::new(current.x + 40.0, current.y),
            Key::ArrowLeft => Point::new(current.x - 40.0, current.y),
            Key::Home => Point::ZERO,
            Key::End => Point::new(f32::MAX, f32::MAX),
            Key::PageDown => Point::new(current.x, current.y + page),
            Key::PageUp => Point::new(current.x, current.y - page),
            _ => return Ok(()),
        };
        self.scroll_to_point(id, desired)
    }

    fn scroll_bars(&self, id: WidgetId) -> Vec<ScrollBar> {
        let Some(ScrollGeometry {
            viewport,
            gutter,
            horizontal,
            vertical,
        }) = self.scroll_geometry(id)
        else {
            return Vec::new();
        };
        let Some(Control {
            kind: Kind::Scroll { extent, .. },
            ..
        }) = self.controls.get(&id)
        else {
            return Vec::new();
        };
        let offset = self.scroll_offset(id).unwrap_or(Point::ZERO);
        let inset = gutter != Size::ZERO;
        let mut result = Vec::new();
        for is_horizontal in [false, true] {
            if !(if is_horizontal { horizontal } else { vertical }) {
                continue;
            }
            let track = match (inset, is_horizontal) {
                (true, true) => Rect::new(
                    viewport.x,
                    viewport.y + viewport.height,
                    viewport.width,
                    gutter.height,
                ),
                (true, false) => Rect::new(
                    viewport.x + viewport.width,
                    viewport.y,
                    gutter.width,
                    viewport.height,
                ),
                (false, true) => Rect::new(
                    viewport.x + 2.,
                    viewport.y + viewport.height - 10.,
                    (viewport.width - 4. - if vertical { 10. } else { 0. }).max(0.),
                    8.,
                ),
                (false, false) => Rect::new(
                    viewport.x + viewport.width - 10.,
                    viewport.y + 2.,
                    8.,
                    (viewport.height - 4. - if horizontal { 10. } else { 0. }).max(0.),
                ),
            };
            let (viewport, total, current, length) = if is_horizontal {
                (viewport.width, extent.width, offset.x, track.width)
            } else {
                (viewport.height, extent.height, offset.y, track.height)
            };
            if length <= 0. {
                continue;
            }
            let maximum = (total - viewport).max(0.0);
            let thumb_length = if maximum == 0.0 {
                length
            } else {
                (length * (viewport / total))
                    .max(20.0_f32.min(length * 0.5))
                    .min(length)
            };
            let start = if maximum == 0.0 {
                0.0
            } else {
                (length - thumb_length) * (current / maximum).clamp(0., 1.)
            };
            let thumb = if is_horizontal {
                Rect::new(
                    track.x + start,
                    track.y + (track.height - 6.) * 0.5,
                    thumb_length,
                    6.,
                )
            } else {
                Rect::new(
                    track.x + (track.width - 6.) * 0.5,
                    track.y + start,
                    6.,
                    thumb_length,
                )
            };
            result.push(ScrollBar {
                track,
                thumb,
                inset,
                horizontal: is_horizontal,
                maximum,
            });
        }
        result
    }

    pub(super) fn paint_scroll_bars(&mut self, id: WidgetId) {
        let Some(clip) = self.runtime.clip(id) else {
            return;
        };
        let enabled = self.is_enabled(id);
        let quiet = self.theme.uses_fluent_shades();
        for bar in self.scroll_bars(id) {
            if quiet && let Some(track) = bar.track.intersection(clip) {
                self.scroll_tracks.push(track);
            }
            // The full track remains interactive. Only the resting thumb is
            // narrower. Check the topmost target before showing hover feedback.
            let inset = bar.inset;
            if quiet && !self.scroll_bar_active(id, bar) {
                let trim = if inset { 1.5 } else { 1. };
                let mut thumb = bar.thumb;
                if bar.horizontal {
                    thumb.y += trim;
                    thumb.height -= 2. * trim;
                } else {
                    thumb.x += trim;
                    thumb.width -= 2. * trim;
                }
                let ink = if enabled {
                    self.theme.tokens().muted
                } else {
                    self.theme.tokens().border
                };
                editor_fill(
                    &mut self.scene,
                    thumb,
                    clip,
                    3. - trim,
                    Color {
                        a: if inset { 0.64 } else { 0.72 },
                        ..ink
                    },
                );
                continue;
            }
            editor_fill(
                &mut self.scene,
                bar.track,
                clip,
                if inset { 6. } else { 4. },
                self.theme.chrome().subtle_hover,
            );
            editor_fill(
                &mut self.scene,
                bar.thumb,
                clip,
                3.0,
                if quiet
                    && enabled
                    && self
                        .scroll_drag
                        .is_some_and(|d| d.id == id && d.horizontal == bar.horizontal)
                {
                    self.theme.tokens().focus
                } else if enabled {
                    self.theme.tokens().muted
                } else {
                    self.theme.tokens().border
                },
            );
        }
    }

    fn scroll_bar_active(&self, id: WidgetId, bar: ScrollBar) -> bool {
        if let Some(drag) = self.scroll_drag {
            return drag.id == id && drag.horizontal == bar.horizontal;
        }
        self.scroll_pointer.is_some_and(|p| {
            bar.track.contains(p.x, p.y)
                && self.scroll_bar_at(p).is_some_and(|(owner, target)| {
                    owner == id && target.horizontal == bar.horizontal
                })
        })
    }

    fn scroll_bar_at(&self, point: Point) -> Option<(WidgetId, ScrollBar)> {
        // Start from the topmost runtime hit. A popup or overlapping sibling must
        // prevent a bar underneath from intercepting the pointer.
        let mut id = self.runtime.hit_test(point)?;
        loop {
            if self.is_enabled(id)
                && self
                    .runtime
                    .clip(id)
                    .is_some_and(|clip| clip.contains(point.x, point.y))
                && let Some(bar) = self
                    .scroll_bars(id)
                    .into_iter()
                    .find(|bar| bar.track.contains(point.x, point.y))
            {
                return Some((id, bar));
            }
            id = self.runtime.tree().parent(id)?;
        }
    }

    fn scroll_drag_to(&mut self, drag: ScrollDrag, point: Point) -> Result<(), ControlError> {
        let Some(bar) = self
            .scroll_bars(drag.id)
            .into_iter()
            .find(|bar| bar.horizontal == drag.horizontal)
        else {
            return Ok(());
        };
        let (position, start, track, thumb) = if bar.horizontal {
            (point.x, bar.track.x, bar.track.width, bar.thumb.width)
        } else {
            (point.y, bar.track.y, bar.track.height, bar.thumb.height)
        };
        let fraction = if track > thumb {
            ((position - start - drag.grab * thumb) / (track - thumb)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let mut desired = self.scroll_offset(drag.id).unwrap_or(Point::ZERO);
        if bar.horizontal {
            desired.x = fraction * bar.maximum;
        } else {
            desired.y = fraction * bar.maximum;
        }
        self.scroll_to_point(drag.id, desired)
    }

    pub(super) fn scroll_before_input(&mut self, event: &InputEvent) -> Result<bool, ControlError> {
        if self
            .scroll_drag
            .is_some_and(|drag| !self.is_enabled(drag.id) || self.scroll_offset(drag.id).is_none())
        {
            self.scroll_drag = None;
            self.runtime.apply(Mutation::CapturePointer(None))?;
        }
        if let Some(drag) = self.scroll_drag {
            match event {
                InputEvent::PointerMoved { position } => {
                    self.scroll_drag_to(drag, *position)?;
                    return Ok(true);
                }
                InputEvent::PointerUp {
                    button: PointerButton::Primary,
                    ..
                } => {
                    self.scroll_drag = None;
                    self.runtime.apply(Mutation::CapturePointer(None))?;
                    self.scene_dirty = true;
                    return Ok(true);
                }
                InputEvent::KeyDown {
                    key: Key::Escape, ..
                }
                | InputEvent::WindowFocused(false) => {
                    self.scroll_drag = None;
                    self.runtime.apply(Mutation::CapturePointer(None))?;
                    self.scene_dirty = true;
                }
                _ => {}
            }
        }
        if let InputEvent::PointerDown {
            position,
            button: PointerButton::Primary,
            ..
        } = event
            && let Some((id, bar)) = self.scroll_bar_at(*position)
        {
            self.popup_pointer_down(*position)?;
            self.runtime.apply(Mutation::Focus(Some(id)))?;
            self.synchronize_editor_focus()?;
            // Use the entire cross-axis hit target, including the space next
            // to the narrow resting thumb. Only a track click recenters it.
            let (distance, length) = if bar.horizontal {
                (position.x - bar.thumb.x, bar.thumb.width)
            } else {
                (position.y - bar.thumb.y, bar.thumb.height)
            };
            let on_thumb = (0.0..=length).contains(&distance);
            let grab = if on_thumb { distance / length } else { 0.5 };
            let drag = ScrollDrag {
                id,
                horizontal: bar.horizontal,
                grab,
            };
            self.scroll_drag = Some(drag);
            self.scene_dirty = true;
            self.runtime.apply(Mutation::CapturePointer(Some(id)))?;
            if !on_thumb {
                self.scroll_drag_to(drag, *position)?;
            }
            return Ok(true);
        }
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn virtual_rect_reveal_is_minimal_clamped_and_rejects_bad_geometry_atomically() {
        let (mut ui, view) = viewer(ScrollSettings {
            horizontal: ScrollBarVisibility::Auto,
            vertical: ScrollBarVisibility::Auto,
        });
        let count = ui.runtime.tree().len();
        ui.set_scroll_extent_size(view.viewport, Size::new(600.0, 100_000.0))
            .unwrap();
        assert!(
            ui.scroll_rect_into_view(view.viewport, Rect::new(300.0, 50_000.0, 60.0, 24.0))
                .unwrap()
        );
        assert_eq!(
            ui.scroll_offset(view.viewport),
            Some(Point::new(160.0, 49_924.0))
        );
        assert!(
            !ui.scroll_rect_into_view(view.viewport, Rect::new(300.0, 50_000.0, 60.0, 24.0))
                .unwrap()
        );
        assert_eq!(ui.runtime.tree().len(), count);
        let before = ui.scroll_offset(view.viewport);
        assert!(
            ui.scroll_rect_into_view(view.viewport, Rect::new(f32::MAX, 0.0, f32::MAX, 1.0))
                .is_err()
        );
        assert_eq!(ui.scroll_offset(view.viewport), before);
        ui.scroll_rect_into_view(view.viewport, Rect::new(20.0, 100.0, 1000.0, 200.0))
            .unwrap();
        assert_eq!(
            ui.scroll_offset(view.viewport),
            Some(Point::new(20.0, 100.0))
        );
    }

    #[test]
    fn nested_reveal_scrolls_inner_then_outer_and_preserves_focus_and_content() {
        let (mut ui, outer) = viewer(ScrollSettings::default());
        ui.edit_props(outer.content, |p| {
            p.style.padding = Edges::all(0.0);
            p.style.gap = 0.0;
        })
        .unwrap();
        ui.panel(
            outer.content,
            LayoutStyle {
                height: Length::Px(200.0),
                ..Default::default()
            },
        )
        .unwrap();
        let inner = ui
            .scroll_view(
                outer.content,
                LayoutStyle {
                    width: Length::Px(180.0),
                    height: Length::Px(80.0),
                    ..Default::default()
                },
                400.0,
            )
            .unwrap();
        ui.edit_props(inner.content, |p| {
            p.style.padding = Edges::all(0.0);
            p.style.gap = 0.0;
        })
        .unwrap();
        ui.panel(
            inner.content,
            LayoutStyle {
                height: Length::Px(250.0),
                ..Default::default()
            },
        )
        .unwrap();
        let editor = ui
            .edit_box(
                inner.content,
                "Retained",
                "draft",
                LayoutStyle {
                    height: Length::Px(30.0),
                    ..Default::default()
                },
            )
            .unwrap();
        ui.update(Size::new(400.0, 300.0)).unwrap();
        ui.perform_action(editor, SemanticAction::Focus, None)
            .unwrap();
        assert!(ui.bring_into_view(editor).unwrap());
        ui.update(Size::new(400.0, 300.0)).unwrap();
        assert_eq!(
            ui.scroll_offset(inner.viewport),
            Some(Point::new(0.0, 200.0))
        );
        assert_eq!(
            ui.scroll_offset(outer.viewport),
            Some(Point::new(0.0, 180.0))
        );
        let bounds = ui.runtime.bounds(editor).unwrap();
        let clip = ui.runtime.clip(editor).unwrap();
        assert_eq!(bounds.intersection(clip), Some(bounds));
        assert_eq!(ui.runtime.focused(), Some(editor));
        assert_eq!(ui.document(editor).unwrap().text(), "draft");
        assert!(!ui.bring_into_view(editor).unwrap());
    }

    #[test]
    fn hidden_bring_target_is_rejected_without_moving_parent() {
        let (mut ui, view) = viewer(ScrollSettings::default());
        let child = ui
            .panel(
                view.content,
                LayoutStyle {
                    height: Length::Px(20.0),
                    ..Default::default()
                },
            )
            .unwrap();
        ui.edit_props(child, |p| p.visible = false).unwrap();
        ui.update(Size::new(400.0, 300.0)).unwrap();
        assert!(ui.bring_into_view(child).is_err());
        assert_eq!(ui.scroll_offset(view.viewport), Some(Point::ZERO));
        assert!(ui.runtime.tree().contains(child));
    }

    fn viewer(settings: ScrollSettings) -> (Controls, ScrollViewer) {
        let mut ui = Controls::new(Theme::Light).unwrap();
        let view = ui
            .scroll_view(
                ui.root(),
                LayoutStyle {
                    width: Length::Px(200.0),
                    height: Length::Px(100.0),
                    ..Default::default()
                },
                400.0,
            )
            .unwrap();
        ui.configure_scroll_view(view.viewport, settings).unwrap();
        ui.set_scroll_extent_size(view.viewport, Size::new(600.0, 400.0))
            .unwrap();
        ui.update(Size::new(400.0, 300.0)).unwrap();
        (ui, view)
    }

    #[test]
    fn resting_thumb_retains_its_track_and_expands_during_capture() {
        let (mut ui, view) = viewer(ScrollSettings {
            horizontal: ScrollBarVisibility::Auto,
            vertical: ScrollBarVisibility::Auto,
        });
        let size = Size::new(400., 300.);
        ui.set_theme(Theme::FluentLight).unwrap();
        ui.update(size).unwrap();
        let bars = ui.scroll_bars(view.viewport);
        assert_eq!(bars.len(), 2);
        let full = |ui: &Controls, horizontal: bool| {
            let bar = ui
                .scroll_bars(view.viewport)
                .into_iter()
                .find(|b| b.horizontal == horizontal)
                .unwrap();
            ui.scene()
                .rounded_rectangles
                .iter()
                .any(|r| r.bounds == bar.thumb)
        };
        for bar in bars {
            let horizontal = bar.horizontal;
            let position = Point::new(bar.thumb.x + 0.5, bar.thumb.y + 0.5);
            assert!(!full(&ui, horizontal));
            assert_eq!(ui.scroll_bar_at(position).unwrap().0, view.viewport);
            ui.dispatch(InputEvent::PointerMoved { position }).unwrap();
            ui.update(size).unwrap();
            assert!(full(&ui, horizontal));
            assert!(!full(&ui, !horizontal));
            ui.dispatch(InputEvent::PointerDown {
                position,
                button: PointerButton::Primary,
                modifiers: Default::default(),
            })
            .unwrap();
            let outside = Point::new(310., 210.);
            ui.dispatch(InputEvent::PointerMoved { position: outside })
                .unwrap();
            ui.update(size).unwrap();
            assert!(full(&ui, horizontal));
            ui.dispatch(InputEvent::PointerUp {
                position: outside,
                button: PointerButton::Primary,
                modifiers: Default::default(),
            })
            .unwrap();
            ui.update(size).unwrap();
            assert!(!full(&ui, horizontal));
            ui.scroll_to_point(view.viewport, Point::ZERO).unwrap();
            ui.update(size).unwrap();
        }
        ui.set_theme(Theme::HighContrastDark).unwrap();
        ui.update(size).unwrap();
        assert!(full(&ui, true) && full(&ui, false));
    }

    #[test]
    fn two_axis_offsets_clamp_and_disabled_axis_resets_without_recreating_content() {
        let (mut ui, view) = viewer(ScrollSettings {
            horizontal: ScrollBarVisibility::Auto,
            vertical: ScrollBarVisibility::Hidden,
        });
        ui.scroll_to_point(view.viewport, Point::new(1000.0, 1000.0))
            .unwrap();
        assert_eq!(
            ui.scroll_offset(view.viewport),
            Some(Point::new(400.0, 300.0))
        );
        ui.configure_scroll_view(
            view.viewport,
            ScrollSettings {
                horizontal: ScrollBarVisibility::Disabled,
                vertical: ScrollBarVisibility::Hidden,
            },
        )
        .unwrap();
        assert_eq!(
            ui.scroll_offset(view.viewport),
            Some(Point::new(0.0, 300.0))
        );
        assert!(ui.runtime.tree().node(view.content).is_some());
        assert!(ui.scroll_bars(view.viewport).is_empty());
        assert!(
            ui.set_scroll_extent_size(view.viewport, Size::new(f32::NAN, 100.0))
                .is_err()
        );
        assert!(
            ui.scroll_to_point(view.viewport, Point::new(f32::INFINITY, 0.0))
                .is_err()
        );
    }

    #[test]
    fn inset_auto_bars_induce_each_other_and_recover_all_space() {
        let (mut ui, view) = viewer(ScrollSettings {
            horizontal: ScrollBarVisibility::Auto,
            vertical: ScrollBarVisibility::Auto,
        });
        let size = Size::new(400., 300.);
        ui.set_scroll_bar_placement(view.viewport, ScrollBarPlacement::Inset)
            .unwrap();
        for extent in [Size::new(201., 95.), Size::new(190., 101.)] {
            ui.set_scroll_extent_size(view.viewport, extent).unwrap();
            ui.update(size).unwrap();
            let outer = ui.runtime.bounds(view.viewport).unwrap();
            let inner = ui.scroll_viewport(view.viewport).unwrap();
            assert_eq!(inner, Rect::new(outer.x, outer.y, 186., 86.));
            assert_eq!(ui.runtime.clip(view.content), Some(inner));
            let bars = ui.scroll_bars(view.viewport);
            assert_eq!(bars.len(), 2);
            assert!(bars[0].track.intersection(bars[1].track).is_none());
            for bar in bars {
                assert!(inner.intersection(bar.track).is_none());
                let p = Point::new(bar.track.x + 1., bar.track.y + 1.);
                assert_eq!(ui.runtime.hit_test(p), Some(view.viewport));
                assert_eq!(ui.scroll_bar_at(p).unwrap().1.horizontal, bar.horizontal);
            }
            ui.scroll_rect_into_view(
                view.viewport,
                Rect::new(extent.width - 3., extent.height - 2., 3., 2.),
            )
            .unwrap();
            assert_eq!(
                ui.scroll_offset(view.viewport),
                Some(Point::new(extent.width - 186., extent.height - 86.))
            );
            ui.set_scroll_extent_size(view.viewport, Size::new(200., 100.))
                .unwrap();
            ui.update(size).unwrap();
            assert_eq!(ui.scroll_viewport(view.viewport), Some(outer));
            assert_eq!(ui.runtime.clip(view.content), Some(outer));
            assert_eq!(ui.scroll_offset(view.viewport), Some(Point::ZERO));
            assert!(ui.scroll_bars(view.viewport).is_empty());
        }
    }

    #[test]
    fn inset_hidden_disabled_and_always_visible_follow_density_without_remounting() {
        use crate::ThemeDensity::{Comfortable, Compact, Touch};
        let (mut ui, view) = viewer(ScrollSettings {
            horizontal: ScrollBarVisibility::Hidden,
            vertical: ScrollBarVisibility::Visible,
        });
        let size = Size::new(400., 300.);
        ui.set_scroll_bar_placement(view.viewport, ScrollBarPlacement::Inset)
            .unwrap();
        ui.set_scroll_extent_size(view.viewport, Size::new(600., 40.))
            .unwrap();
        for (density, strip) in [(Compact, 12.), (Comfortable, 14.), (Touch, 16.)] {
            ui.set_theme(Theme::Configured(
                crate::ThemeConfig::new(crate::ThemeMode::Light).with_density(density),
            ))
            .unwrap();
            ui.update(size).unwrap();
            ui.scroll_key(view.viewport, Key::End).unwrap();
            ui.update(size).unwrap();
            let bars = ui.scroll_bars(view.viewport);
            assert_eq!(bars.len(), 1);
            assert_eq!(bars[0].track.width, strip);
            assert_eq!(bars[0].thumb.height, 100.);
            assert_eq!(
                ui.scroll_offset(view.viewport),
                Some(Point::new(400. + strip, 0.))
            );
        }
        ui.configure_scroll_view(
            view.viewport,
            ScrollSettings {
                horizontal: ScrollBarVisibility::Disabled,
                vertical: ScrollBarVisibility::Visible,
            },
        )
        .unwrap();
        ui.update(size).unwrap();
        assert_eq!(ui.runtime.bounds(view.content).unwrap().width, 184.);
        assert_eq!(ui.scroll_offset(view.viewport), Some(Point::ZERO));
        ui.set_scroll_bar_placement(view.viewport, ScrollBarPlacement::Overlay)
            .unwrap();
        ui.update(size).unwrap();
        assert_eq!(ui.runtime.bounds(view.content).unwrap().width, 200.);
        assert_eq!(ui.scroll_bars(view.viewport)[0].track.width, 8.);
    }

    #[test]
    fn grabbing_the_side_of_a_thumb_does_not_jump_or_change_the_other_axis() {
        let (mut ui, view) = viewer(ScrollSettings {
            horizontal: ScrollBarVisibility::Auto,
            vertical: ScrollBarVisibility::Auto,
        });
        let size = Size::new(400., 300.);
        ui.set_scroll_bar_placement(view.viewport, ScrollBarPlacement::Inset)
            .unwrap();
        let start = Point::new(37., 62.);
        for horizontal in [false, true] {
            ui.scroll_to_point(view.viewport, start).unwrap();
            ui.update(size).unwrap();
            let bar = ui
                .scroll_bars(view.viewport)
                .into_iter()
                .find(|b| b.horizontal == horizontal)
                .unwrap();
            let position = if horizontal {
                Point::new(bar.thumb.x + 1., bar.track.y + 0.5)
            } else {
                Point::new(bar.track.x + 0.5, bar.thumb.y + 1.)
            };
            assert!(!bar.thumb.contains(position.x, position.y));
            ui.dispatch(InputEvent::PointerDown {
                position,
                button: PointerButton::Primary,
                modifiers: Default::default(),
            })
            .unwrap();
            assert_eq!(ui.runtime.captured(), Some(view.viewport));
            assert_eq!(ui.scroll_offset(view.viewport), Some(start));
            ui.dispatch(InputEvent::PointerMoved {
                position: Point::new(500., 500.),
            })
            .unwrap();
            assert_eq!(
                ui.scroll_offset(view.viewport),
                Some(if horizontal {
                    Point::new(414., 62.)
                } else {
                    Point::new(37., 314.)
                })
            );
            ui.cancel_pointer_interaction().unwrap();
        }
    }

    #[test]
    fn disappearing_auto_bar_releases_capture_and_ignores_later_moves() {
        let (mut ui, view) = viewer(ScrollSettings::default());
        let size = Size::new(400., 300.);
        ui.set_scroll_bar_placement(view.viewport, ScrollBarPlacement::Inset)
            .unwrap();
        ui.update(size).unwrap();
        let bar = ui.scroll_bars(view.viewport)[0];
        let position = Point::new(bar.thumb.x + 1., bar.thumb.y + 1.);
        ui.dispatch(InputEvent::PointerDown {
            position,
            button: PointerButton::Primary,
            modifiers: Default::default(),
        })
        .unwrap();
        assert_eq!(ui.runtime.captured(), Some(view.viewport));
        ui.set_scroll_extent(view.viewport, 20.).unwrap();
        ui.update(size).unwrap();
        assert_eq!(ui.runtime.captured(), None);
        ui.set_scroll_extent(view.viewport, 400.).unwrap();
        ui.update(size).unwrap();
        ui.dispatch(InputEvent::PointerMoved {
            position: Point::new(position.x, position.y + 55.),
        })
        .unwrap();
        assert_eq!(ui.scroll_offset(view.viewport), Some(Point::ZERO));
    }

    #[test]
    fn overlay_thumb_drag_and_cancel_preserve_final_offset() {
        let (mut ui, view) = viewer(ScrollSettings {
            horizontal: ScrollBarVisibility::Auto,
            vertical: ScrollBarVisibility::Auto,
        });
        let bar = ui
            .scroll_bars(view.viewport)
            .into_iter()
            .find(|bar| bar.horizontal)
            .unwrap();
        let start = Point::new(bar.thumb.x + 3.0, bar.thumb.y + 3.0);
        ui.dispatch(InputEvent::PointerDown {
            position: start,
            button: PointerButton::Primary,
            modifiers: Default::default(),
        })
        .unwrap();
        ui.dispatch(InputEvent::PointerMoved {
            position: Point::new(start.x + 60.0, start.y),
        })
        .unwrap();
        let moved = ui.scroll_offset(view.viewport).unwrap();
        assert!(moved.x > 0.0);
        ui.cancel_pointer_interaction().unwrap();
        ui.dispatch(InputEvent::PointerMoved {
            position: Point::new(start.x + 90.0, start.y),
        })
        .unwrap();
        assert_eq!(ui.scroll_offset(view.viewport), Some(moved));
        assert!(ui.scroll_drag.is_none());
    }

    #[test]
    fn hidden_bars_scroll_and_visible_bars_remain_without_overflow() {
        let (mut ui, view) = viewer(ScrollSettings {
            horizontal: ScrollBarVisibility::Hidden,
            vertical: ScrollBarVisibility::Visible,
        });
        assert_eq!(ui.scroll_bars(view.viewport).len(), 1);
        ui.scroll_to_point(view.viewport, Point::new(120.0, 80.0))
            .unwrap();
        ui.set_scroll_extent_size(view.viewport, Size::new(100.0, 40.0))
            .unwrap();
        ui.update(Size::new(400.0, 300.0)).unwrap();
        assert_eq!(ui.scroll_offset(view.viewport), Some(Point::ZERO));
        let bar = ui.scroll_bars(view.viewport)[0];
        assert_eq!(bar.maximum, 0.0);
        assert_eq!(bar.thumb.height, bar.track.height);
    }

    #[test]
    fn wheel_moves_both_axes_without_layout_and_arrow_keys_use_physical_axes() {
        let (mut ui, view) = viewer(ScrollSettings {
            horizontal: ScrollBarVisibility::Auto,
            vertical: ScrollBarVisibility::Auto,
        });
        let passes = ui.stats().layout_passes;
        let bounds = ui.runtime.bounds(view.viewport).unwrap();
        ui.dispatch(InputEvent::Wheel {
            position: Point::new(bounds.x + 20.0, bounds.y + 20.0),
            delta: Point::new(30.0, 50.0),
            modifiers: Default::default(),
        })
        .unwrap();
        ui.update(Size::new(400.0, 300.0)).unwrap();
        assert_eq!(
            ui.scroll_offset(view.viewport),
            Some(Point::new(30.0, 50.0))
        );
        assert_eq!(ui.stats().layout_passes, passes);
        ui.perform_action(view.viewport, SemanticAction::Focus, None)
            .unwrap();
        ui.dispatch(InputEvent::KeyDown {
            key: Key::ArrowRight,
            modifiers: Default::default(),
            repeat: false,
        })
        .unwrap();
        assert_eq!(
            ui.scroll_offset(view.viewport),
            Some(Point::new(70.0, 50.0))
        );
    }

    #[test]
    fn disabled_scroll_viewer_ignores_wheel_and_inner_limit_chains_to_parent() {
        let (mut ui, outer) = viewer(ScrollSettings::default());
        let inner = ui
            .scroll_view(
                outer.content,
                LayoutStyle {
                    width: Length::Px(160.0),
                    height: Length::Px(60.0),
                    ..Default::default()
                },
                60.0,
            )
            .unwrap();
        ui.update(Size::new(400.0, 300.0)).unwrap();
        ui.scroll_wheel_from(inner.content, Point::new(0.0, 40.0))
            .unwrap();
        assert_eq!(ui.scroll_offset(inner.viewport), Some(Point::ZERO));
        assert_eq!(
            ui.scroll_offset(outer.viewport),
            Some(Point::new(0.0, 40.0))
        );
        ui.set_enabled(outer.viewport, false).unwrap();
        ui.scroll_wheel_from(inner.content, Point::new(0.0, 40.0))
            .unwrap();
        assert_eq!(
            ui.scroll_offset(outer.viewport),
            Some(Point::new(0.0, 40.0))
        );
    }
}
