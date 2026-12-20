use super::*;
use crate::controls::DockPart;
use crate::docking::view::{fit_title, paint_group_surface};
use crate::{
    ButtonChrome, ButtonContentLayout, ButtonIcon, ControlError, Controls, IconSymbol, Role,
};
use rust_desktop_ui_core::{
    InputEvent, Key, LayoutKind, LayoutStyle, Length, Modifiers, Mutation, PointerButton, Scene,
    WidgetId,
};
use std::collections::BTreeMap;
#[derive(Clone, Debug, PartialEq)]
pub enum DockMdiRequest {
    Activate(DockPaneId),
    Close(DockPaneId),
    Float(DockPaneId),
}
struct Chrome {
    frame: WidgetId,
    title: WidgetId,
    close: WidgetId,
    maximize: WidgetId,
    minimize: WidgetId,
    tab: WidgetId,
    float: WidgetId,
}
struct Gesture {
    pane: DockPaneId,
    widget: WidgetId,
    start: Point,
    original: Rect,
    resize: bool,
    revision: u64,
    candidate: Rect,
}
/// Retained chrome, independent of document arenas and native window creation.
pub struct DockMdiView {
    root: WidgetId,
    window: DockWindowId,
    chrome: BTreeMap<DockPaneId, Chrome>,
    geometry: Option<DockMdiGeometry>,
    gesture: Option<Gesture>,
    overlay: Scene,
    document_strip: bool,
    next: WidgetId,
    next_document: Option<DockPaneId>,
    fluent: bool,
}
fn error(e: impl std::fmt::Display) -> ControlError {
    ControlError::Invalid(e.to_string())
}
fn edit_props(
    ui: &mut Controls,
    id: WidgetId,
    edit: impl FnOnce(&mut rust_desktop_ui_core::NodeProps),
) -> Result<(), ControlError> {
    let mut props = ui
        .runtime
        .tree()
        .node(id)
        .ok_or_else(|| error("Removed MDI part"))?
        .props
        .clone();
    edit(&mut props);
    ui.runtime.apply(Mutation::SetProps { node: id, props })?;
    Ok(())
}
fn bounds(ui: &mut Controls, id: WidgetId, r: Rect) -> Result<(), ControlError> {
    edit_props(ui, id, |p| {
        p.style.offset = Point::new(r.x, r.y);
        p.style.width = Length::Px(r.width);
        p.style.height = Length::Px(r.height);
        p.style.flex_shrink = 0.;
    })
}
fn icon(
    ui: &mut Controls,
    parent: WidgetId,
    symbol: IconSymbol,
    label: &str,
) -> Result<WidgetId, ControlError> {
    let id = ui.button(parent, "", None, LayoutStyle::default())?;
    ui.set_button_icon(
        id,
        Some(ButtonIcon {
            symbol,
            size: 14.,
            spacing: 0.,
        }),
    )?;
    ui.set_button_content_layout(id, ButtonContentLayout::IconOnly)?;
    ui.set_button_chrome(id, ButtonChrome::Flat)?;
    ui.set_automation_name(id, label)?;
    ui.set_tooltip(id, label)?;
    Ok(id)
}
impl DockMdiView {
    pub fn new(
        ui: &mut Controls,
        parent: WidgetId,
        window: DockWindowId,
    ) -> Result<Self, ControlError> {
        let root = ui.transparent_panel(
            parent,
            LayoutStyle {
                kind: LayoutKind::Overlay,
                ..Default::default()
            },
        )?;
        let next = icon(ui, root, IconSymbol::ChevronRight, "Следующий документ")?;
        edit_props(ui, next, |p| p.visible = false)?;
        Ok(Self {
            root,
            next,
            document_strip: false,
            next_document: None,
            fluent: ui.theme().uses_fluent_shades(),
            window,
            chrome: BTreeMap::new(),
            geometry: None,
            gesture: None,
            overlay: Scene::default(),
        })
    }
    pub fn root(&self) -> WidgetId {
        self.root
    }
    pub fn title_widget(&self, id: &DockPaneId) -> Option<WidgetId> {
        Some(self.chrome.get(id)?.title)
    }
    /// Show a persistent document switcher with minimize and restore actions.
    pub fn set_document_strip_visible(&mut self, visible: bool) {
        self.document_strip = visible;
    }
    pub fn document_tab(&self, id: &DockPaneId) -> Option<WidgetId> {
        Some(self.chrome.get(id)?.tab)
    }
    pub fn minimize_widget(&self, id: &DockPaneId) -> Option<WidgetId> {
        Some(self.chrome.get(id)?.minimize)
    }
    /// Composite documents over a transparent root when the frame provides its own surface.
    pub fn paints_frame_surface(&self) -> bool {
        self.fluent
    }

    /// The area available for placement excludes the document switcher.
    pub fn workspace_bounds(&self, area: Rect) -> Rect {
        let reserve = if self.document_strip && area.height >= 80. {
            38.
        } else {
            0.
        };
        Rect::new(area.x, area.y, area.width, area.height - reserve)
    }
    pub fn geometry(&self) -> Option<&DockMdiGeometry> {
        self.geometry.as_ref()
    }
    pub fn overlay_scene(&self) -> &Scene {
        &self.overlay
    }
    pub fn is_interacting(&self) -> bool {
        self.gesture.is_some()
    }
    fn check_parts(&self, ui: &Controls) -> Result<(), ControlError> {
        if ui.runtime.tree().node(self.root).is_none()
            || ui.runtime.tree().parent(self.next) != Some(self.root)
        {
            return Err(error("MDI root was removed"));
        }
        for part in self.chrome.values() {
            for (child, parent) in [
                (part.frame, self.root),
                (part.title, part.frame),
                (part.close, part.frame),
                (part.maximize, part.frame),
                (part.minimize, part.frame),
                (part.tab, self.root),
                (part.float, part.frame),
            ] {
                if ui.runtime.tree().parent(child) != Some(parent) {
                    return Err(error("MDI required part was removed or reparented"));
                }
            }
        }
        Ok(())
    }
    pub fn update(
        &mut self,
        ui: &mut Controls,
        layout: &DockLayout,
        mdi: &DockMdiLayout,
        area: Rect,
    ) -> Result<DockMdiGeometry, ControlError> {
        self.check_parts(ui)?;
        mdi.validate_layout(layout, self.window).map_err(error)?;
        let workspace = self.workspace_bounds(area);
        let geometry = mdi.arrange(self.window, workspace).map_err(error)?;
        self.fluent = ui.theme().uses_fluent_shades();
        let ids = layout
            .panes()
            .iter()
            .filter(|p| mdi.order().contains(&p.id))
            .map(|p| &p.id)
            .collect::<Vec<_>>();
        for id in &ids {
            ui.measure_text(&layout.pane(id).unwrap().title, 4096., false)?;
        }
        bounds(ui, self.root, area)?;
        for &id in &ids {
            if !self.chrome.contains_key(id) {
                let parent = ui.transparent_panel(
                    self.root,
                    LayoutStyle {
                        kind: LayoutKind::Overlay,
                        ..Default::default()
                    },
                )?;
                ui.set_role(parent, Role::Group);
                let title = ui.toggle(
                    parent,
                    &layout.pane(id).unwrap().title,
                    None,
                    false,
                    LayoutStyle::default(),
                )?;
                ui.set_role(title, Role::Tab);
                ui.set_button_chrome(title, ButtonChrome::Tab)?;
                let close = icon(ui, parent, IconSymbol::Close, "Закрыть документ")?;
                let maximize = icon(ui, parent, IconSymbol::ChevronUp, "Развернуть документ")?;
                let minimize = icon(ui, parent, IconSymbol::Remove, "Свернуть документ")?;
                let tab = ui.toggle(self.root, "", None, false, LayoutStyle::default())?;
                ui.set_role(tab, Role::Tab);
                ui.set_button_chrome(tab, ButtonChrome::Tab)?;
                ui.set_dock_part(tab, DockPart::Tab { current: true });
                let float = icon(
                    ui,
                    parent,
                    IconSymbol::OpenWindow,
                    "Документ в отдельном окне",
                )?;
                self.chrome.insert(
                    id.clone(),
                    Chrome {
                        tab,
                        minimize,
                        frame: parent,
                        title,
                        close,
                        maximize,
                        float,
                    },
                );
            }
        }
        for (id, p) in &self.chrome {
            edit_props(ui, p.frame, |props| {
                props.visible = geometry.frames.iter().any(|f| &f.pane == id)
            })?;
        }
        self.update_strip(ui, layout, mdi, &ids, area, workspace)?;
        // Reparenting to the same root only reorders the retained chrome nodes.
        for f in &geometry.frames {
            let p = &self.chrome[&f.pane];
            ui.runtime.apply(Mutation::Reparent {
                node: p.frame,
                parent: self.root,
            })?;
            bounds(
                ui,
                p.frame,
                Rect::new(
                    f.bounds.x - area.x,
                    f.bounds.y - area.y,
                    f.bounds.width,
                    f.bounds.height,
                ),
            )?;
            let current = mdi.active() == Some(&f.pane);
            let restored = mdi.maximized().is_none();
            let pane = layout.pane(&f.pane).unwrap();
            let title = if pane.title.is_empty() {
                f.pane.as_str()
            } else {
                &pane.title
            };
            let mut right = f.bounds.width;
            for (widget, show) in [
                (p.close, true),
                (p.maximize, true),
                (p.minimize, workspace.height < area.height),
                (p.float, true),
            ] {
                let show = show && right >= 72. && f.header.height > 0.;
                edit_props(ui, widget, |props| props.visible = show)?;
                if show {
                    right -= 32.;
                    bounds(ui, widget, Rect::new(right, 0., 32., f.header.height))?;
                }
            }
            let maximize = if restored {
                "Развернуть документ"
            } else {
                "Восстановить размер"
            };
            ui.set_automation_name(p.maximize, maximize)?;
            ui.set_tooltip(p.maximize, maximize)?;
            ui.set_button_icon(
                p.maximize,
                Some(ButtonIcon {
                    symbol: if restored {
                        IconSymbol::ChevronUp
                    } else {
                        IconSymbol::ChevronDown
                    },
                    size: 14.,
                    spacing: 0.,
                }),
            )?;
            ui.set_dock_part(p.maximize, DockPart::WindowSize { restore: !restored });
            bounds(ui, p.title, Rect::new(0., 0., right, f.header.height))?;
            ui.set_dock_part(p.title, DockPart::Caption { current });
            ui.set_checked(p.title, current)?;
            let label = fit_title(ui, title, (right - 20.).max(0.), true)?;
            ui.set_label(p.title, label)?;
            ui.set_automation_name(p.title, title)?;
            ui.set_tooltip(p.title, title)?;
            ui.set_enabled(p.close, pane.closable)?;
            let mut face = Scene::default();
            let theme = ui.theme();
            if self.fluent {
                paint_group_surface(
                    &mut face,
                    theme,
                    f.bounds,
                    f.header,
                    workspace,
                    current && restored,
                );
                if restored && f.content.width >= 16. && f.content.height >= 16. {
                    let x = f.bounds.x + f.bounds.width - 4.;
                    let y = f.bounds.y + f.bounds.height - 4.;
                    let lines = [4., 8.].map(|d| rust_desktop_ui_core::StrokeSegment {
                        start: Point::new(x - d, y),
                        end: Point::new(x, y - d),
                    });
                    face.stroke_path(
                        &lines,
                        f.content,
                        1.25,
                        if current {
                            theme.tokens().muted
                        } else {
                            theme.chrome().divider
                        },
                    );
                }
            } else {
                face.fill(f.bounds, theme.tokens().surface);
            }
            ui.set_custom_scene(p.frame, face)?;
        }
        if self.gesture.as_ref().is_some_and(|g| {
            g.revision != mdi.revision()
                || self
                    .geometry
                    .as_ref()
                    .is_some_and(|old| old.bounds != workspace)
        }) {
            self.cancel(ui)?;
        }
        self.geometry = Some(geometry.clone());
        Ok(geometry)
    }
    fn update_strip(
        &mut self,
        ui: &mut Controls,
        layout: &DockLayout,
        mdi: &DockMdiLayout,
        ids: &[&DockPaneId],
        area: Rect,
        workspace: Rect,
    ) -> Result<(), ControlError> {
        let visible = workspace.height < area.height && !ids.is_empty() && area.width > 0.;
        let overflow = visible && area.width < ids.len() as f32 * 112. && ids.len() > 1;
        let active = ids.iter().position(|id| Some(*id) == mdi.active());
        let next_width = if overflow { area.width.min(32.) } else { 0. };
        let available = area.width - next_width;
        let count = if visible {
            ids.len().min((available / 112.).floor().max(1.) as usize)
        } else {
            0
        };
        let start = active.map_or(0, |i| (i + 1).saturating_sub(count));
        let width = (available / count.max(1) as f32).min(188.);
        let y = workspace.height + 6.;
        self.next_document =
            overflow.then(|| ids[active.map_or(0, |i| (i + 1) % ids.len())].clone());
        edit_props(ui, self.next, |p| p.visible = overflow)?;
        if overflow {
            bounds(ui, self.next, Rect::new(available, y, next_width, 32.))?;
        }
        for (key, part) in &self.chrome {
            let pos = ids.iter().position(|id| *id == key);
            let col = pos
                .and_then(|i| i.checked_sub(start))
                .filter(|i| *i < count && width > 0.);
            edit_props(ui, part.tab, |p| p.visible = col.is_some())?;
            if let Some(col) = col {
                let name = &layout.pane(key).unwrap().title;
                let name = if name.is_empty() {
                    key.as_str()
                } else {
                    name.as_str()
                };
                let label = if mdi.is_minimized(key) {
                    format!("— {name}")
                } else {
                    name.to_owned()
                };
                let spoken = if mdi.is_minimized(key) {
                    format!("Восстановить документ «{name}»")
                } else {
                    name.to_owned()
                };
                let selected = mdi.active() == Some(key);
                let label = fit_title(ui, &label, (width - 16.).max(0.), selected)?;
                ui.set_checked(part.tab, selected)?;
                ui.set_label(part.tab, label)?;
                ui.set_automation_name(part.tab, spoken)?;
                ui.set_tooltip(part.tab, name)?;
                bounds(ui, part.tab, Rect::new(col as f32 * width, y, width, 32.))?;
            }
        }
        Ok(())
    }

    pub fn cancel(&mut self, ui: &mut Controls) -> Result<(), ControlError> {
        if let Some(g) = self.gesture.take()
            && ui.runtime.captured() == Some(g.widget)
        {
            ui.runtime.apply(Mutation::CapturePointer(None))?;
        }
        self.overlay = Scene::default();
        Ok(())
    }
    pub fn handle_input(
        &mut self,
        ui: &mut Controls,
        event: &InputEvent,
        layout: &DockLayout,
        mdi: &mut DockMdiLayout,
    ) -> Result<(bool, Vec<DockMdiRequest>), ControlError> {
        if matches!(
            event,
            InputEvent::WindowFocused(false)
                | InputEvent::KeyDown {
                    key: Key::Escape,
                    ..
                }
        ) {
            let consumed = self.gesture.is_some();
            self.cancel(ui)?;
            return Ok((consumed, Vec::new()));
        }
        self.check_parts(ui)?;
        if let Err(reason) = mdi.validate_layout(layout, self.window) {
            self.cancel(ui)?;
            return Err(error(reason));
        }
        if self.gesture.as_ref().is_some_and(|g| {
            g.revision != mdi.revision() || ui.runtime.captured() != Some(g.widget)
        }) {
            self.cancel(ui)?;
            return Ok((false, Vec::new()));
        }
        match event {
            InputEvent::PointerDown {
                position,
                button: PointerButton::Primary,
                modifiers,
            } if *modifiers == Modifiers::default() => {
                let Some(f) = self
                    .geometry
                    .as_ref()
                    .and_then(|g| g.frame_at(*position))
                    .cloned()
                else {
                    return Ok((false, Vec::new()));
                };
                let resize = f.content.contains(position.x, position.y)
                    && position.x >= f.bounds.x + f.bounds.width - 12.
                    && position.y >= f.bounds.y + f.bounds.height - 12.;
                let title = ui
                    .runtime
                    .bounds(self.chrome[&f.pane].title)
                    .is_some_and(|b| b.contains(position.x, position.y));
                if (resize || title) && mdi.maximized().is_none() {
                    mdi.activate(&f.pane).map_err(error)?;
                    let widget = self.chrome[&f.pane].title;
                    ui.runtime.apply(Mutation::Focus(Some(widget)))?;
                    // A clipped frame in a tiny viewport cannot be committed as a saved size.
                    let min = layout.pane(&f.pane).unwrap().min_size;
                    if f.bounds.width < min.width.max(120.)
                        || f.bounds.height < min.height + DOCK_MDI_HEADER_HEIGHT
                    {
                        return Ok((true, vec![DockMdiRequest::Activate(f.pane)]));
                    }
                    ui.runtime.apply(Mutation::CapturePointer(Some(widget)))?;
                    let origin = self.geometry.as_ref().unwrap().bounds;
                    let original = Rect::new(
                        f.bounds.x - origin.x,
                        f.bounds.y - origin.y,
                        f.bounds.width,
                        f.bounds.height,
                    );
                    self.gesture = Some(Gesture {
                        pane: f.pane.clone(),
                        widget,
                        start: *position,
                        original,
                        resize,
                        revision: mdi.revision(),
                        candidate: original,
                    });
                    return Ok((true, vec![DockMdiRequest::Activate(f.pane)]));
                }
            }
            InputEvent::PointerMoved { position } => {
                if let Some(g) = &mut self.gesture {
                    let dx = position.x - g.start.x;
                    let dy = position.y - g.start.y;
                    let min = layout.pane(&g.pane).unwrap().min_size;
                    let mut r = g.original;
                    if g.resize {
                        r.width = (r.width + dx).clamp(min.width.max(120.), 32768. - r.x);
                        r.height = (r.height + dy)
                            .clamp(min.height + DOCK_MDI_HEADER_HEIGHT, 32768. - r.y);
                    } else {
                        r.x = (r.x + dx).clamp(0., 32768. - r.width);
                        r.y = (r.y + dy).clamp(0., 32768. - r.height);
                    }
                    if let Some(geo) = &self.geometry {
                        // Preview the same clamped rectangle that arrange() will display.
                        if g.resize {
                            r.width = r
                                .width
                                .min((geo.bounds.width - r.x).max(min.width.max(120.)));
                            r.height = r.height.min(
                                (geo.bounds.height - r.y).max(min.height + DOCK_MDI_HEADER_HEIGHT),
                            );
                        } else {
                            r.x = r.x.min((geo.bounds.width - r.width).max(0.));
                            r.y = r.y.min((geo.bounds.height - r.height).max(0.));
                        }
                    }
                    g.candidate = r;
                    self.overlay = Scene::default();
                    if let Some(geo) = &self.geometry {
                        let preview =
                            Rect::new(geo.bounds.x + r.x, geo.bounds.y + r.y, r.width, r.height);
                        let clip = geo.bounds;
                        let color = ui.theme().tokens().focus;
                        if self.fluent {
                            self.overlay.rounded_fill(
                                preview,
                                clip,
                                6.,
                                rust_desktop_ui_core::Color { a: 0.085, ..color },
                            );
                            self.overlay.rounded_stroke(preview, clip, 6., 2., color);
                            return Ok((true, Vec::new()));
                        }
                        for edge in [
                            Rect::new(preview.x, preview.y, preview.width, 2.),
                            Rect::new(
                                preview.x,
                                preview.y + preview.height - 2.,
                                preview.width,
                                2.,
                            ),
                            Rect::new(preview.x, preview.y, 2., preview.height),
                            Rect::new(
                                preview.x + preview.width - 2.,
                                preview.y,
                                2.,
                                preview.height,
                            ),
                        ] {
                            if let Some(rect) = edge.intersection(clip) {
                                self.overlay.fill(rect, color);
                            }
                        }
                    }
                    return Ok((true, Vec::new()));
                }
            }
            InputEvent::PointerUp {
                button: PointerButton::Primary,
                ..
            } => {
                if let Some(g) = self.gesture.take() {
                    ui.runtime.apply(Mutation::CapturePointer(None))?;
                    self.overlay = Scene::default();
                    if g.candidate != g.original {
                        mdi.set_bounds(layout, &g.pane, g.candidate)
                            .map_err(error)?;
                    }
                    return Ok((true, Vec::new()));
                }
            }
            _ => {}
        }
        Ok((false, Vec::new()))
    }
    pub fn process_activated(
        &mut self,
        ui: &Controls,
        ids: &[WidgetId],
        mdi: &mut DockMdiLayout,
    ) -> Result<Vec<DockMdiRequest>, ControlError> {
        self.check_parts(ui)?;
        let mut requests = Vec::new();
        for id in ids {
            if *id == self.next
                && let Some(key) = &self.next_document
                && mdi.order().contains(key)
            {
                mdi.activate(key).map_err(error)?;
                requests.push(DockMdiRequest::Activate(key.clone()));
                continue;
            }
            for (key, p) in &self.chrome {
                if !mdi.order().contains(key) {
                    continue;
                }
                if *id == p.minimize {
                    mdi.minimize(key).map_err(error)?;
                    if let Some(next) = mdi.active() {
                        requests.push(DockMdiRequest::Activate(next.clone()));
                    }
                } else if *id == p.title || *id == p.tab {
                    mdi.activate(key).map_err(error)?;
                    requests.push(DockMdiRequest::Activate(key.clone()));
                } else if *id == p.close {
                    requests.push(DockMdiRequest::Close(key.clone()));
                } else if *id == p.float {
                    requests.push(DockMdiRequest::Float(key.clone()));
                } else if *id == p.maximize {
                    mdi.toggle_maximize(key).map_err(error)?;
                    requests.push(DockMdiRequest::Activate(key.clone()));
                }
            }
        }
        Ok(requests)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn changed_pane_minimum_rejects_input_before_capture_or_geometry_mutation() {
        let layout = super::super::tests::layout();
        let mut mdi = DockMdiLayout::new();
        mdi.synchronize(&layout, DockWindowId::MAIN).unwrap();
        let mut ui = Controls::new(crate::Theme::FluentLight).unwrap();
        let root = ui.root();
        let mut view = DockMdiView::new(&mut ui, root, DockWindowId::MAIN).unwrap();
        view.update(&mut ui, &layout, &mdi, Rect::new(0., 0., 900., 600.))
            .unwrap();
        ui.update(Size::new(900., 600.)).unwrap();
        let before = mdi.revision();
        let (consumed, _) = view
            .handle_input(
                &mut ui,
                &InputEvent::PointerDown {
                    position: Point::new(80., 64.),
                    button: PointerButton::Primary,
                    modifiers: Modifiers::default(),
                },
                &layout,
                &mut mdi,
            )
            .unwrap();
        assert!(consumed);
        assert!(ui.runtime.captured().is_some());
        let mut panes = layout.panes().to_vec();
        panes[0].min_size.height = 32768.;
        let changed = DockLayout::from_snapshot(panes, layout.snapshot()).unwrap();
        assert!(mdi.synchronize(&changed, DockWindowId::MAIN).is_err());
        assert_eq!(mdi.revision(), before);
        assert!(
            view.handle_input(
                &mut ui,
                &InputEvent::KeyDown {
                    key: Key::Escape,
                    modifiers: Modifiers::default(),
                    repeat: false
                },
                &changed,
                &mut mdi
            )
            .unwrap()
            .0
        );
        assert_eq!(ui.runtime.captured(), None);
        assert!(
            view.handle_input(
                &mut ui,
                &InputEvent::PointerDown {
                    position: Point::new(100., 100.),
                    button: PointerButton::Primary,
                    modifiers: Modifiers::default()
                },
                &changed,
                &mut mdi
            )
            .is_err()
        );
        assert_eq!(mdi.revision(), before);
        assert_eq!(ui.runtime.captured(), None);
    }
    #[test]
    fn narrow_strip_can_cycle_and_clipped_frames_do_not_capture() {
        let layout = super::super::tests::layout();
        let mut mdi = DockMdiLayout::new();
        mdi.synchronize(&layout, DockWindowId::MAIN).unwrap();
        let mut ui = Controls::new(crate::Theme::FluentLight).unwrap();
        let root = ui.root();
        let mut view = DockMdiView::new(&mut ui, root, DockWindowId::MAIN).unwrap();
        view.set_document_strip_visible(true);
        let b = Rect::new(0., 0., 98., 152.);
        let first = mdi.active().unwrap().clone();
        let saved = mdi.stored_bounds(&first);
        let geo = view.update(&mut ui, &layout, &mdi, b).unwrap();
        ui.update(Size::new(b.width, b.height)).unwrap();
        assert_eq!(geo.bounds.height, 114.);
        let tab = view.document_tab(&first).unwrap();
        let tab_bounds = ui.runtime.bounds(tab).unwrap();
        assert!(tab_bounds.y >= geo.bounds.height);
        assert!(tab_bounds.x + tab_bounds.width <= ui.runtime.bounds(view.next).unwrap().x);
        let title = ui
            .runtime
            .bounds(view.title_widget(&first).unwrap())
            .unwrap();
        assert!(title.width > 0.);
        let down = InputEvent::PointerDown {
            position: Point::new(title.x + 5., title.y + 7.),
            button: PointerButton::Primary,
            modifiers: Modifiers::default(),
        };
        assert!(
            view.handle_input(&mut ui, &down, &layout, &mut mdi)
                .unwrap()
                .0
        );
        assert!(!view.is_interacting());
        assert_eq!(ui.runtime.captured(), None);
        assert_eq!(mdi.stored_bounds(&first), saved);
        for _ in 0..3 {
            let previous = mdi.active().cloned();
            view.process_activated(&ui, &[view.next], &mut mdi).unwrap();
            assert_ne!(mdi.active(), previous.as_ref());
            view.update(&mut ui, &layout, &mdi, b).unwrap();
        }
        assert_eq!(mdi.active(), Some(&first));
        assert_eq!(view.document_tab(&first), Some(tab));
    }

    #[test]
    fn maximize_emits_activation_for_the_visible_document_and_retains_title_identity() {
        let layout = super::super::tests::layout();
        let mut mdi = DockMdiLayout::new();
        mdi.synchronize(&layout, DockWindowId::MAIN).unwrap();
        let mut ui = Controls::new(crate::Theme::FluentLight).unwrap();
        let root = ui.root();
        let mut view = DockMdiView::new(&mut ui, root, DockWindowId::MAIN).unwrap();
        view.update(&mut ui, &layout, &mdi, Rect::new(0., 0., 900., 600.))
            .unwrap();
        let key = DockPaneId::new("B").unwrap();
        let title = view.title_widget(&key).unwrap();
        let maximize = view.chrome[&key].maximize;
        assert_eq!(
            view.process_activated(&ui, &[maximize], &mut mdi).unwrap(),
            vec![DockMdiRequest::Activate(key.clone())]
        );
        view.update(&mut ui, &layout, &mdi, Rect::new(0., 0., 900., 600.))
            .unwrap();
        ui.update(Size::new(900., 600.)).unwrap();
        assert_eq!(view.title_widget(&key), Some(title));
        assert!(
            ui.runtime
                .bounds(title)
                .is_some_and(|r| r.width > 0. && r.height > 0.)
        );
        assert_eq!(view.geometry().unwrap().frames.len(), 1);
    }
}
