//! Several native windows compose the same long-lived panel documents.
mod documents;
mod drag;
mod input;
pub(crate) mod storage;
#[cfg(test)]
mod tests;

use crate::{
    accessibility::Accessibility,
    form::Form,
    form_chrome::FormChrome,
    view::MountedView,
    view_ribbon::{MountedRibbon, build_ribbon},
};
use rust_desktop_ui_controls::*;
use rust_desktop_ui_core::{
    Axis, InputEvent, LayoutKind, LayoutStyle, Length, Mutation, Point, Rect, Scene, Size, WidgetId,
};
use rust_desktop_ui_platform_winit::{
    self as platform, DesktopApp, DesktopApplication, DesktopPointer, EventResponse, PlatformEvent,
    RunOptions, WindowGeometry, WindowKey, WindowSpec, accesskit,
};
use rust_desktop_ui_xaml::{self as xaml, DockNodeDefinition, ElementKind, WindowDefinition};
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
    rc::Rc,
    time::Duration,
};

fn err(error: impl std::fmt::Display) -> String {
    error.to_string()
}

struct Workspace {
    layout: DockLayout,
    documents: Option<documents::DocumentHost>,
    initial: DockSnapshot,
    panes: BTreeMap<DockPaneId, Form>,
    active: DockPaneId,
    focused: Option<(DockWindowId, DockPaneId)>,
    auto_hide_return: HashMap<DockWindowId, DockPaneId>,
    theme: Theme,
    alive: bool,
    diagnostics: bool,
    native_bounds: HashMap<DockWindowId, Rect>,
    native_geometry: HashMap<DockWindowId, WindowGeometry>,
    drop_targets: HashMap<DockWindowId, DockDropTargets>,
    drag: Option<drag::DragSession>,
    layout_file: Option<std::path::PathBuf>,
    layout_status: String,
    placement_revision: u64,
}

impl Workspace {
    fn reconcile_focus(&mut self) -> Result<(), String> {
        self.auto_hide_return
            .retain(|window, _| self.layout.revealed_auto_hide(*window).is_some());
        if self.layout.is_closed(&self.active)
            && let Some(pane) = self
                .layout
                .panes()
                .iter()
                .find(|pane| !self.layout.is_closed(&pane.id))
        {
            self.active = pane.id.clone();
        }
        let Some((_, pane)) = self.focused.clone() else {
            return Ok(());
        };
        let visible = self
            .layout
            .window_for(&pane)
            .filter(|_| self.pane_visible(&pane));
        if let Some(window) = visible {
            // Moving a still-active pane never destroys or blurs its editor.
            self.focused = Some((window, pane));
        } else {
            if let Some(form) = self.panes.get_mut(&pane) {
                form.event(PlatformEvent::Input(InputEvent::WindowFocused(false)))?;
                form.event(PlatformEvent::ImeCancel)?;
            }
            self.focused = None;
        }
        Ok(())
    }

    fn focus_pane(&mut self, window: DockWindowId, pane: Option<DockPaneId>) -> Result<(), String> {
        if self.focused.as_ref().map(|(_, old)| old) != pane.as_ref() {
            if let Some((_, old)) = self.focused.take()
                && let Some(form) = self.panes.get_mut(&old)
            {
                form.event(PlatformEvent::Input(InputEvent::WindowFocused(false)))?;
                form.event(PlatformEvent::ImeCancel)?;
            }
            if let Some(pane) = pane {
                if let Some(documents) = &mut self.documents
                    && !documents.controller.close_pending()
                {
                    documents
                        .controller
                        .activate(&mut self.layout, &pane)
                        .map_err(err)?;
                }
                self.active = pane.clone();
                self.focused = Some((window, pane));
            }
        }
        Ok(())
    }

    fn request(&mut self, window: DockWindowId, request: DockRequest) -> Result<(), String> {
        if self.documents.is_some() {
            self.refresh_documents()?;
            if let DockRequest::Close(id) = &request {
                if let Err(message) = self.begin_document_close(
                    window,
                    rust_desktop_ui_controls::document_workspace::DocumentCloseScope::Document(
                        id.clone(),
                    ),
                    false,
                ) {
                    self.layout_status = message;
                }
                return Ok(());
            }
            if let Err(message) = self.check_document_transfer() {
                self.layout_status = message;
                return Ok(());
            }
            if self
                .documents
                .as_ref()
                .is_some_and(|d| d.controller.close_pending())
            {
                self.layout_status = "Закрытие ожидает решения.".into();
                return Ok(());
            }
        }
        let result = (|| -> Result<(), String> {
            match request {
                DockRequest::Activate(pane) => {
                    if self.layout.auto_hide(&pane).is_some()
                        && self.layout.revealed_auto_hide(window).is_none()
                    {
                        self.auto_hide_return.remove(&window);
                        if self.active != pane && self.pane_visible(&self.active) {
                            self.auto_hide_return.insert(window, self.active.clone());
                        }
                    }
                    if let Some(documents) = &mut self.documents {
                        documents
                            .controller
                            .activate(&mut self.layout, &pane)
                            .map_err(err)?;
                    } else {
                        self.layout.activate(&pane).map_err(err)?;
                    }
                    self.active = pane;
                }
                DockRequest::Close(pane) => {
                    self.layout.close(&pane).map_err(err)?;
                }
                DockRequest::Float(pane) => {
                    let origin = self
                        .native_bounds
                        .get(&window)
                        .copied()
                        .unwrap_or(Rect::new(100.0, 100.0, 0.0, 0.0));
                    self.layout
                        .float_pane(
                            &pane,
                            Rect::new(origin.x + 60.0, origin.y + 60.0, 640.0, 440.0),
                        )
                        .map_err(err)?;
                    self.active = pane;
                }
                DockRequest::RedockWindow(window) => {
                    self.layout.redock_window(window).map_err(err)?;
                }
                DockRequest::Move { pane, placement } => {
                    self.layout.move_pane(&pane, placement).map_err(err)?;
                    self.active = pane;
                }
                DockRequest::Resize { split, ratio } => {
                    self.layout.resize(split, ratio).map_err(err)?;
                }
                DockRequest::SetAutoHide { pane, settings } => {
                    self.layout.set_auto_hide(&pane, settings).map_err(err)?;
                    self.auto_hide_return.remove(&window);
                }
                DockRequest::DismissAutoHide {
                    window,
                    restore_focus,
                } => {
                    self.layout.dismiss_auto_hide(window).map_err(err)?;
                    let previous = self.auto_hide_return.remove(&window);
                    self.reconcile_focus()?;
                    if restore_focus
                        && let Some(pane) = previous
                        && self.layout.window_for(&pane) == Some(window)
                        && self.pane_visible(&pane)
                    {
                        self.focus_pane(window, Some(pane.clone()))?;
                        self.panes
                            .get_mut(&pane)
                            .expect("known pane")
                            .event(PlatformEvent::Input(InputEvent::WindowFocused(true)))?;
                    }
                }
            }
            Ok(())
        })();
        if let Err(error) = result {
            // Limits and stale gestures may reject a transition. Keep the
            // retained documents and native windows alive in that case.
            eprintln!("Docking action rejected: {error}");
            return Ok(());
        }
        self.reconcile_focus()
    }

    fn command(&mut self, window: DockWindowId, command: &str) -> Result<(), String> {
        if self.documents.is_some() {
            self.refresh_documents()?;
            match self.document_command(window, command) {
                Ok(true) => return Ok(()),
                Err(message) => {
                    self.layout_status = message;
                    return Ok(());
                }
                Ok(false) => {}
            }
            if !matches!(command, "Light" | "Dark")
                && self
                    .documents
                    .as_ref()
                    .is_some_and(|d| d.controller.close_pending())
            {
                self.layout_status = "Закрытие ожидает решения.".into();
                return Ok(());
            }
        }
        match command {
            "DockFloat" if !self.layout.is_closed(&self.active) => {
                self.request(window, DockRequest::Float(self.active.clone()))?
            }
            "DockBack" => {
                if let Some(owner) = self.layout.window_for(&self.active)
                    && owner != DockWindowId::MAIN
                {
                    self.request(window, DockRequest::RedockWindow(owner))?;
                }
            }
            "DockReset" => {
                self.layout
                    .restore_snapshot(self.initial.clone())
                    .map_err(err)?;
                self.drag = None;
                self.drop_targets.clear();
                self.placement_revision = self.placement_revision.wrapping_add(1);
            }
            "DockSaveLayout" => self.layout_command(false)?,
            "DockLoadLayout" => self.layout_command(true)?,
            "DockRestore" => {
                for pane in self.layout.snapshot().closed {
                    // Restoring many panes must not build an unbounded chain
                    // of splits. Append tabs to an existing main group.
                    let geometry = self
                        .layout
                        .arrange(DockWindowId::MAIN, Rect::new(0.0, 0.0, 1200.0, 800.0))
                        .map_err(err)?;
                    let placement = geometry.groups.first().map_or(
                        DockPlacement::Root {
                            window: DockWindowId::MAIN,
                            edge: DockEdge::Right,
                        },
                        |group| DockPlacement::Tab {
                            group: group.id,
                            index: *group.insertion_slots.last().expect("end slot"),
                        },
                    );
                    if let Err(error) = self.layout.restore(&pane, placement) {
                        eprintln!("Docking restore rejected: {error}");
                        break;
                    }
                }
            }
            "Light" | "Dark" => {
                self.theme = if command == "Light" {
                    Theme::FluentLight
                } else {
                    Theme::FluentDark
                };
                for form in self.panes.values_mut() {
                    form.ui.set_theme(self.theme).map_err(err)?;
                }
            }
            _ => {}
        }
        self.reconcile_focus()
    }
}

pub(crate) struct DockApplication {
    state: Rc<RefCell<Workspace>>,
    windows: BTreeMap<WindowKey, DockWindow>,
    definition: WindowDefinition,
    ribbon: Option<xaml::RibbonDefinition>,
    options: RunOptions,
    gap: f32,
}

impl DockApplication {
    pub(crate) fn new(
        definition: WindowDefinition,
        options: RunOptions,
        diagnostics: bool,
        float_pane: Option<&str>,
    ) -> Result<Self, String> {
        xaml::validate_window_chrome(&definition)?;
        xaml::validate_window_docking(&definition)?;
        if definition.padding != [0.0; 4] {
            return Err("Docking shell requires Window Padding=0".into());
        }
        validate_shell_element(&definition.content)?;
        let gap = if let ElementKind::StackPanel(panel) = &definition.content.kind {
            if panel.padding != [0.0; 4]
                || panel.surface != xaml::SurfaceKindDefinition::Transparent
                || !panel.spacing.is_finite()
                || !(0.0..=256.0).contains(&panel.spacing)
            {
                return Err("Docking shell requires transparent StackPanel, Padding=0 and Spacing in [0, 256]".into());
            }
            for child in &panel.children {
                validate_shell_element(child)?;
            }
            panel.spacing
        } else {
            0.0
        };
        let (ribbon, docking) = match &definition.content.kind {
            ElementKind::DockWorkspace(dock) => (None, dock),
            ElementKind::StackPanel(panel) if panel.orientation == xaml::Orientation::Vertical => {
                match panel.children.as_slice() {
                    [dock] => match &dock.kind {
                        ElementKind::DockWorkspace(dock) => (None, dock),
                        _ => return Err("Docking requires a DockWorkspace".into()),
                    },
                    [ribbon, dock] => match (&ribbon.kind, &dock.kind) {
                        (ElementKind::Ribbon(ribbon), ElementKind::DockWorkspace(dock)) => {
                            (Some(ribbon.clone()), dock)
                        }
                        _ => {
                            return Err(
                                "Docking shell requires Ribbon followed by DockWorkspace".into()
                            );
                        }
                    },
                    _ => return Err("Docking shell supports Ribbon and DockWorkspace only".into()),
                }
            }
            _ => return Err("Docking requires a DockWorkspace or vertical shell".into()),
        };
        let mut counter = 0u64;
        let root = convert_node(&docking.root, &mut counter)?;
        let mut catalog = Vec::new();
        let mut panes = BTreeMap::new();
        for (index, pane) in docking.panes().iter().enumerate() {
            let id = DockPaneId::new(&pane.id).map_err(err)?;
            catalog.push(DockPane {
                id: id.clone(),
                title: pane.header.clone(),
                closable: pane.can_close,
                min_size: Size::new(pane.min_width, pane.min_height),
            });
            let mut form = Form::new(
                WindowDefinition {
                    title: pane.header.clone(),
                    width: 640.0,
                    height: 440.0,
                    theme: definition.theme,
                    density: definition.density,
                    accent_color: definition.accent_color,
                    title_bar: xaml::TitleBar::Native,
                    padding: [0.0; 4],
                    content: (*pane.content).clone(),
                },
                diagnostics,
            )?;
            form.accessible = Accessibility::with_base(((index as u64) + 1) * 1_000_000);
            panes.insert(id, form);
        }
        let mut layout = DockLayout::new(catalog, root).map_err(err)?;
        let initial = layout.snapshot();
        let active = DockPaneId::new("Document")
            .ok()
            .filter(|id| layout.pane(id).is_some())
            .unwrap_or_else(|| layout.panes()[0].id.clone());
        if let Some(pane) = float_pane {
            layout
                .float_pane(
                    &DockPaneId::new(pane).map_err(err)?,
                    Rect::new(180.0, 160.0, 640.0, 440.0),
                )
                .map_err(err)?;
        }
        let theme = crate::visual_model::theme(
            definition.theme,
            definition.density,
            definition.accent_color,
        )?;
        Ok(Self {
            state: Rc::new(RefCell::new(Workspace {
                layout,
                documents: None,
                initial,
                panes,
                active,
                focused: None,
                auto_hide_return: HashMap::new(),
                theme,
                alive: true,
                diagnostics,
                native_bounds: HashMap::new(),
                native_geometry: HashMap::new(),
                drop_targets: HashMap::new(),
                drag: None,
                layout_file: None,
                layout_status: "Расположение сохраняется только по команде «Сохранить».".into(),
                placement_revision: 0,
            })),
            windows: BTreeMap::new(),
            definition,
            ribbon,
            options,
            gap,
        })
    }

    pub(crate) fn set_layout_file(&mut self, path: std::path::PathBuf) {
        self.state.borrow_mut().layout_file = Some(path);
    }
}

fn validate_shell_element(element: &xaml::ElementDefinition) -> Result<(), String> {
    let mut common = element.common.clone();
    common.name = None;
    if common != xaml::CommonProperties::default() {
        return Err("Docking shell elements support x:Name with automatic Width/Height, zero Margin, and default enabled/accessibility/tooltip properties".into());
    }
    Ok(())
}

fn convert_node(node: &DockNodeDefinition, counter: &mut u64) -> Result<DockNode, String> {
    *counter += 1;
    let id = *counter;
    match node {
        DockNodeDefinition::Group {
            selected_pane,
            panes,
        } => {
            let ids: Vec<_> = panes
                .iter()
                .map(|p| DockPaneId::new(&p.id))
                .collect::<Result<_, _>>()
                .map_err(err)?;
            let active = selected_pane
                .as_deref()
                .map(DockPaneId::new)
                .transpose()
                .map_err(err)?
                .unwrap_or_else(|| ids[0].clone());
            Ok(DockNode::Tabs {
                id: DockGroupId(id),
                panes: ids,
                active,
            })
        }
        DockNodeDefinition::Split {
            orientation,
            ratio,
            first,
            second,
        } => Ok(DockNode::Split {
            id: DockSplitId(id),
            axis: match orientation {
                xaml::Orientation::Horizontal => Axis::Horizontal,
                xaml::Orientation::Vertical => Axis::Vertical,
            },
            ratio: *ratio,
            first: Box::new(convert_node(first, counter)?),
            second: Box::new(convert_node(second, counter)?),
        }),
    }
}

impl DesktopApplication for DockApplication {
    fn windows(&mut self) -> Result<Vec<WindowSpec>, String> {
        let state = self.state.borrow();
        if !state.alive {
            return Ok(Vec::new());
        }
        let floating = state.layout.floating().to_vec();
        let placement_revision = state.placement_revision;
        drop(state);
        let mut specs = vec![WindowSpec::new(WindowKey::MAIN, self.options.clone())];
        for float in floating {
            let mut spec = WindowSpec::new(
                WindowKey(float.id.0),
                RunOptions {
                    width: f64::from(float.bounds.width),
                    height: f64::from(float.bounds.height),
                    min_size: Some(Size::new(240.0, 160.0)),
                    ..self.options.clone()
                },
            );
            spec.position = Some(Point::new(float.bounds.x, float.bounds.y));
            spec.owner = Some(WindowKey::MAIN);
            spec.placement_revision = placement_revision;
            specs.push(spec);
        }
        for spec in &specs {
            if !self.windows.contains_key(&spec.key) {
                let main = spec.key == WindowKey::MAIN;
                self.windows.insert(
                    spec.key,
                    DockWindow::new(
                        self.state.clone(),
                        DockWindowId(spec.key.0),
                        if main {
                            &self.definition.title
                        } else {
                            "Плавающая панель · Rust UI"
                        },
                        if main { self.ribbon.clone() } else { None },
                        if main || self.definition.title_bar == xaml::TitleBar::Native {
                            self.definition.title_bar
                        } else {
                            xaml::TitleBar::Integrated
                        },
                        if main { self.gap } else { 0.0 },
                    )?,
                );
            }
        }
        Ok(specs)
    }
    fn window(&self, key: WindowKey) -> Option<&dyn DesktopApp> {
        self.windows.get(&key).map(|view| view as &dyn DesktopApp)
    }
    fn window_mut(&mut self, key: WindowKey) -> Option<&mut (dyn DesktopApp + '_)> {
        self.windows
            .get_mut(&key)
            .map(|view| view as &mut dyn DesktopApp)
    }
    fn close_requested(&mut self, key: WindowKey) -> Result<(), String> {
        let mut state = self.state.borrow_mut();
        if state.documents.is_some() {
            let scope = if key == WindowKey::MAIN {
                rust_desktop_ui_controls::document_workspace::DocumentCloseScope::All
            } else {
                rust_desktop_ui_controls::document_workspace::DocumentCloseScope::Window(
                    DockWindowId(key.0),
                )
            };
            if state
                .documents
                .as_ref()
                .is_some_and(|d| d.controller.close_pending())
            {
                return Ok(());
            }
            if let Err(message) =
                state.begin_document_close(DockWindowId(key.0), scope, key == WindowKey::MAIN)
            {
                state.layout_status = message;
            }
            return Ok(());
        }
        state.drag = None;
        state.drop_targets.remove(&DockWindowId(key.0));
        if key == WindowKey::MAIN {
            state.alive = false;
        } else if state.layout.root(DockWindowId(key.0)).is_some() {
            state.request(
                DockWindowId(key.0),
                DockRequest::RedockWindow(DockWindowId(key.0)),
            )?;
        }
        Ok(())
    }
    fn window_closed(&mut self, key: WindowKey) {
        self.windows.remove(&key);
        let mut state = self.state.borrow_mut();
        let window = DockWindowId(key.0);
        state.native_bounds.remove(&window);
        state.native_geometry.remove(&window);
        state.drop_targets.remove(&window);
        if state.drag.as_ref().is_some_and(|drag| {
            drag.source == window
                || drag
                    .target
                    .as_ref()
                    .is_some_and(|(target, _)| *target == window)
        }) {
            state.drag = None;
        }
    }
}

struct DockWindow {
    state: Rc<RefCell<Workspace>>,
    id: DockWindowId,
    title: String,
    ui: Controls,
    ribbon: Option<MountedRibbon>,
    chrome: FormChrome,
    dock: DockView,
    mdi: DockMdiView,
    mdi_geometry: Option<DockMdiGeometry>,
    scene: Scene,
    geometry: Option<DockGeometry>,
    accessible: Accessibility,
    action_owners: HashMap<accesskit::NodeId, DockPaneId>,
    hovered_pane: Option<DockPaneId>,
    suppress_text: bool,
    native_focused: bool,
    last_diagnostic: String,
    gap: f32,
    desktop_pointer: Option<DesktopPointer>,
    cross_drag_started: bool,
    layout_status: WidgetId,
    observed_revision: u64,
    applied_placement_revision: u64,
    layout_pending: bool,
}

impl DockWindow {
    fn new(
        state: Rc<RefCell<Workspace>>,
        id: DockWindowId,
        title: &str,
        ribbon_definition: Option<xaml::RibbonDefinition>,
        title_bar: xaml::TitleBar,
        gap: f32,
    ) -> Result<Self, String> {
        let mut ui = Controls::new(state.borrow().theme).map_err(err)?;
        ui.runtime
            .apply(Mutation::SetStyle {
                node: ui.root(),
                style: LayoutStyle {
                    kind: LayoutKind::Overlay,
                    ..Default::default()
                },
            })
            .map_err(err)?;
        for (command, label) in [
            ("DocTabbed", "Вкладки"),
            ("DocMdi", "MDI"),
            ("DocWindowed", "Окна"),
            ("DocSave", "Сохранить"),
            ("DocClose", "Закрыть документ"),
            ("DocCloseGroup", "Закрыть группу"),
            ("DocCloseAll", "Закрыть все"),
            ("DocOpenAll", "Открыть снова"),
            ("DocFailSave", "Сбой записи"),
            ("DocCascade", "Каскад"),
            ("DocTile", "Плитка"),
            ("DockFloat", "Отдельное окно"),
            ("DockBack", "Закрепить"),
            ("DockReset", "Сбросить расположение"),
            ("DockRestore", "Показать панели"),
            ("DockSaveLayout", "Сохранить"),
            ("DockLoadLayout", "Восстановить"),
            ("Light", "Светлая тема"),
            ("Dark", "Тёмная тема"),
        ] {
            ui.commands_mut().register(command, label);
        }
        state.borrow().sync_document_commands(&mut ui);
        ui.update(Size::new(1200.0, 800.0)).map_err(err)?;
        let ribbon = if let Some(definition) = ribbon_definition {
            let mut ribbon = build_ribbon(&ui, &definition)?;
            let height = ribbon.preflight(&mut ui, 1200.0).map_err(err)?;
            let wrapper = ui
                .transparent_panel(
                    ui.root(),
                    LayoutStyle {
                        kind: LayoutKind::Stack(Axis::Vertical),
                        height: Length::Px(height),
                        ..Default::default()
                    },
                )
                .map_err(err)?;
            ribbon
                .mount_with_width(&mut ui, wrapper, 1200.0)
                .map_err(err)?;
            Some(MountedRibbon { wrapper, ribbon })
        } else {
            None
        };
        let mut chrome = FormChrome::new(title_bar);
        chrome.mount_title(&mut ui, title)?;
        let root = ui.root();
        let dock = DockView::new(&mut ui, root, id).map_err(err)?;
        let mut mdi = DockMdiView::new(&mut ui, root, id).map_err(err)?;
        mdi.set_document_strip_visible(state.borrow().documents.is_some());
        let layout_status = ui.label(root, "", LayoutStyle::default()).map_err(err)?;
        ui.set_text_style(
            layout_status,
            TextStyle {
                font_size: Some(12.0),
                tone: TextTone::Secondary,
                wrap: false,
                ..Default::default()
            },
        )
        .map_err(err)?;
        Ok(Self {
            state,
            id,
            title: title.into(),
            ui,
            ribbon,
            chrome,
            dock,
            mdi,
            mdi_geometry: None,
            scene: Scene::default(),
            geometry: None,
            accessible: Accessibility::default(),
            action_owners: HashMap::new(),
            hovered_pane: None,
            suppress_text: false,
            native_focused: false,
            last_diagnostic: String::new(),
            gap,
            desktop_pointer: None,
            cross_drag_started: false,
            layout_status,
            observed_revision: 0,
            applied_placement_revision: 0,
            layout_pending: false,
        })
    }

    fn focused_pane(&self) -> Option<DockPaneId> {
        self.state
            .borrow()
            .focused
            .as_ref()
            .filter(|(window, _)| *window == self.id)
            .map(|(_, pane)| pane.clone())
    }
    fn pane_bounds(&self, pane: &DockPaneId) -> Option<Rect> {
        self.geometry.as_ref()?.pane_content(pane)
    }

    fn compose_accessibility(&mut self, scale: f32) -> accesskit::TreeUpdate {
        let main = self
            .accessible
            .tree(&self.ui, &MountedView::default(), &self.title, scale);
        let focused = self.focused_pane();
        let mut panes = Vec::new();
        let mut state = self.state.borrow_mut();
        for (pane, bounds) in self.geometry.iter().flat_map(DockGeometry::visible_panes) {
            if !state.pane_visible(pane) {
                continue;
            }
            let Some(form) = state.panes.get_mut(pane) else {
                continue;
            };
            panes.push(crate::docking_accessibility::PaneAccessibility {
                id: pane.clone(),
                root: form.accessible.root_id(),
                offset: Point::new(bounds.x * scale, bounds.y * scale),
                clip: Rect::new(
                    bounds.x * scale,
                    bounds.y * scale,
                    bounds.width * scale,
                    bounds.height * scale,
                ),
                tree: form.accessibility(scale),
            });
        }
        let (tree, owners) =
            crate::docking_accessibility::merge_accessibility(main, panes, focused.as_ref());
        self.action_owners = owners;
        tree
    }
}

impl DesktopApp for DockWindow {
    fn update(&mut self, viewport: Size, scale: f32) -> Result<(), String> {
        self.sync_layout_revision()?;
        if self.cross_drag_started
            && self
                .state
                .borrow()
                .drag
                .as_ref()
                .is_none_or(|drag| drag.source != self.id)
        {
            self.cancel_dock_drag()?;
        }
        let mut state = self.state.borrow_mut();
        if self.id != DockWindowId::MAIN && state.layout.root(self.id).is_none() {
            return Ok(());
        }
        state.refresh_documents()?;
        self.ui.set_theme(state.theme).map_err(err)?;
        state.sync_document_commands(&mut self.ui);
        self.ui
            .commands_mut()
            .set_enabled(&"DockFloat".into(), !state.layout.is_closed(&state.active));
        self.ui.commands_mut().set_enabled(
            &"DockBack".into(),
            state
                .layout
                .window_for(&state.active)
                .is_some_and(|window| window != DockWindowId::MAIN),
        );
        self.ui.commands_mut().set_enabled(
            &"DockRestore".into(),
            !state.layout.snapshot().closed.is_empty(),
        );
        for command in ["DockSaveLayout", "DockLoadLayout"] {
            self.ui
                .commands_mut()
                .set_enabled(&command.into(), state.layout_file.is_some());
        }
        self.chrome.layout(&mut self.ui, viewport)?;
        let footer_height = if self.id == DockWindowId::MAIN {
            26.0_f32.min(viewport.height)
        } else {
            0.
        };
        self.ui
            .set_label(
                self.layout_status,
                if self.id == DockWindowId::MAIN {
                    state.layout_status.as_str()
                } else {
                    ""
                },
            )
            .map_err(err)?;
        self.ui
            .runtime
            .apply(Mutation::SetStyle {
                node: self.layout_status,
                style: LayoutStyle {
                    offset: Point::new(12.0, (viewport.height - footer_height).max(0.0)),
                    width: Length::Px((viewport.width - 24.0).max(0.0)),
                    height: Length::Px(footer_height),
                    ..Default::default()
                },
            })
            .map_err(err)?;
        self.ui.update(viewport).map_err(err)?;
        let mut top = self.chrome.title_height();
        if let Some(mounted) = &mut self.ribbon {
            self.chrome
                .configure(&mut mounted.ribbon, &self.title, viewport)?;
            let ribbon_height = mounted
                .ribbon
                .preflight(&mut self.ui, viewport.width)
                .map_err(err)?;
            self.ui
                .runtime
                .apply(Mutation::SetStyle {
                    node: mounted.wrapper,
                    style: LayoutStyle {
                        kind: LayoutKind::Stack(Axis::Vertical),
                        offset: Point::new(0., top),
                        height: Length::Px(ribbon_height),
                        ..Default::default()
                    },
                })
                .map_err(err)?;
            self.ui.update(viewport).map_err(err)?;
            mounted.update(&mut self.ui)?;
            top += ribbon_height;
        }
        let content_top = if self.ribbon.is_some() {
            top + self.gap
        } else {
            top + if top > 0. { 0. } else { 8. }
        };
        let bounds = Rect::new(
            8.0_f32.min(viewport.width),
            content_top.min(viewport.height),
            (viewport.width - 16.0).max(0.0),
            (viewport.height - content_top - footer_height - 8.0).max(0.0),
        );
        let mdi_mode = state.mdi_mode() && self.id == DockWindowId::MAIN;
        let dock_root = self.dock.root();
        let mdi_root = self.mdi.root();
        for (node, visible) in [(dock_root, !mdi_mode), (mdi_root, mdi_mode)] {
            let mut props = self
                .ui
                .runtime
                .tree()
                .node(node)
                .ok_or("Missing workspace host")?
                .props
                .clone();
            props.visible = visible;
            self.ui
                .runtime
                .apply(Mutation::SetProps { node, props })
                .map_err(err)?;
        }
        if mdi_mode {
            state.prepare_mdi(self.mdi.workspace_bounds(bounds))?;
            state.sync_document_commands(&mut self.ui);
        }
        let display = state.document_layout()?;
        let layout = display.as_ref().unwrap_or(&state.layout);
        let geometry = if mdi_mode {
            let doc = state.documents.as_ref().unwrap();
            let geometry = self
                .mdi
                .update(&mut self.ui, layout, &doc.mdi, bounds)
                .map_err(err)?;
            let result = geometry.as_dock_geometry();
            self.mdi_geometry = Some(geometry);
            result
        } else {
            self.mdi_geometry = None;
            let current = if self.native_focused
                && self.id != DockWindowId::MAIN
                && let Some(DockNode::Tabs { active, .. }) = state.layout.root(self.id)
            {
                active
            } else {
                &state.active
            };
            self.dock.set_current_pane(Some(current));
            self.dock
                .update(&mut self.ui, layout, bounds)
                .map_err(err)?
        };
        let popup_open = self.ui.popup_open()
            || geometry
                .visible_panes()
                .any(|(pane, _)| state.panes[pane].ui.popup_open());
        if !mdi_mode
            && !popup_open
            && let Some(targets) = self.dock.drop_targets()
        {
            state.drop_targets.insert(self.id, targets);
        } else {
            state.drop_targets.remove(&self.id);
        }
        state.refresh_drag_target();
        let preview = state
            .drag
            .as_ref()
            .and_then(|drag| drag.target.as_ref())
            .filter(|(window, _)| *window == self.id)
            .map(|(_, preview)| *preview);
        if (state.drag.is_some() || self.dock.tab_drag().is_none())
            && self.dock.set_external_preview(preview).is_err()
        {
            self.dock.set_external_preview(None).map_err(err)?;
        }
        self.ui.update(viewport).map_err(err)?;
        self.scene = self.ui.base_scene().clone();
        if self.id == DockWindowId::MAIN
            && state.documents.is_some()
            && geometry.groups.is_empty()
            && geometry.auto_hide_rails.is_empty()
        {
            state.paint_document_placeholder(&mut self.scene, geometry.bounds);
        }
        for (pane, bounds) in geometry.visible_panes() {
            if bounds.width <= 0.0 || bounds.height <= 0.0 {
                continue;
            }
            if geometry
                .auto_hide_panel
                .as_ref()
                .is_some_and(|panel| &panel.pane == pane)
            {
                self.scene.append(self.dock.auto_hide_background_scene());
            }
            let form = state.panes.get_mut(pane).ok_or("Missing pane document")?;
            // A docked pane shares the group's surface. Do not cover its
            // border or the flyout shadow with a second opaque window canvas.
            let root = form.ui.root();
            let theme = form.ui.theme();
            let framed = if mdi_mode {
                self.mdi.paints_frame_surface()
            } else {
                self.dock.paints_pane_surface()
            };
            let background = (!framed).then(|| theme.tokens().canvas);
            let mut paint = form
                .ui
                .runtime
                .tree()
                .node(root)
                .ok_or("Missing pane root")?
                .props
                .paint;
            if paint.background != background {
                paint.background = background;
                form.ui
                    .runtime
                    .apply(Mutation::SetPaint { node: root, paint })
                    .map_err(err)?;
            }
            form.update(Size::new(bounds.width, bounds.height), scale)?;
            if let Some(mdi) = &self.mdi_geometry {
                for clip in mdi.visible_content(pane) {
                    self.scene
                        .append_view(form.scene(), Point::new(bounds.x, bounds.y), clip)
                        .map_err(err)?;
                }
            } else {
                self.scene
                    .append_view(form.scene(), Point::new(bounds.x, bounds.y), bounds)
                    .map_err(err)?;
            }
        }
        self.scene.append(self.ui.overlay_scene());
        self.scene.append(if mdi_mode {
            self.mdi.overlay_scene()
        } else {
            self.dock.overlay_scene()
        });
        if state.diagnostics {
            use crate::popup_diagnostics::{rectangle, string};
            let groups = geometry.groups.iter().map(|group| format!("{{\"bounds\":{},\"content\":{},\"header\":{},\"active\":{},\"panes\":[{}]}}", rectangle(group.bounds), rectangle(group.content), rectangle(group.tab_strip), string(group.active.as_str()), group.panes.iter().map(|p| string(p.as_str())).collect::<Vec<_>>().join(","))).collect::<Vec<_>>().join(",");
            let editors = state
                .panes
                .iter()
                .map(|(id, form)| {
                    let states = form.view.editors.iter().filter_map(|widget| {
                        let document = form.ui.document(*widget)?;
                        let name = form.view.names.iter().find(|(_, candidate)| *candidate == widget).map_or("", |(name, _)| name.as_str());
                        Some(format!("{{\"name\":{},\"id\":{},\"bounds\":{},\"text\":{},\"accepted\":{},\"error\":{},\"focused\":{}}}",
                            string(name), string(&format!("{widget:?}")),
                            form.ui.runtime.bounds(*widget).map_or("null".into(), rectangle),
                            string(document.text()),form.ui.accepted_value(*widget).map_or("null".into(), string),
                            form.ui.validation_error(*widget).map_or("null".into(), string),form.ui.runtime.focused()==Some(*widget)))
                    }).collect::<Vec<_>>().join(",");
                    format!(
                        "{{\"pane\":{},\"states\":[{}],\"ids\":[{}]}}",
                        string(id.as_str()), states,
                        form.view
                            .editors
                            .iter()
                            .map(|widget| string(&format!("{widget:?}")))
                            .collect::<Vec<_>>()
                            .join(",")
                    )
                })
                .collect::<Vec<_>>()
                .join(",");
            let auto_hide = geometry
                .auto_hide_rails
                .iter()
                .flat_map(|rail| rail.panes.iter().map(move |pane| (rail, pane)))
                .map(|(rail, pane)| {
                    let tab = self
                        .dock
                        .tab_widget(pane)
                        .and_then(|widget| self.ui.runtime.bounds(widget))
                        .map_or("null".to_owned(), rectangle);
                    format!(
                        "{{\"pane\":{},\"edge\":{},\"tab\":{},\"content\":{},\"revealed\":{}}}",
                        string(pane.as_str()),
                        string(&format!("{:?}", rail.edge)),
                        tab,
                        geometry
                            .auto_hide_panel
                            .as_ref()
                            .filter(|panel| &panel.pane == pane)
                            .map_or("null".into(), |panel| rectangle(panel.content)),
                        geometry
                            .auto_hide_panel
                            .as_ref()
                            .is_some_and(|panel| &panel.pane == pane)
                    )
                })
                .collect::<Vec<_>>()
                .join(",");
            let diagnostic = format!(
                "dock-state {{\"window\":{},\"viewport\":[{},{}],\"floating\":{},\"groups\":[{}],\"editors\":[{}],\"auto_hide\":[{}],\"documents\":{}}}",
                self.id.0,
                viewport.width,
                viewport.height,
                state.layout.floating().len(),
                groups,
                editors,
                auto_hide,
                state.document_diagnostic()
            );
            if diagnostic != self.last_diagnostic {
                println!("{diagnostic}");
                self.last_diagnostic = diagnostic;
            }
        }
        self.geometry = Some(geometry);
        self.layout_pending = false;
        Ok(())
    }
    fn scene(&self) -> &Scene {
        &self.scene
    }
    fn title(&self) -> String {
        self.title.clone()
    }
    fn title_bar(&self) -> Option<platform::TitleBar> {
        let mut bar = self.chrome.title_bar(&self.ui, self.ribbon.as_ref())?;
        if self.geometry.as_ref().is_some_and(|g| {
            g.visible_panes().any(|(id, _)| {
                self.state
                    .borrow()
                    .panes
                    .get(id)
                    .is_some_and(|form| form.ui.popup_open())
            })
        }) {
            bar.drag_regions.clear();
        }
        Some(bar)
    }
    fn window_chrome_changed(&mut self, chrome: platform::WindowChrome) {
        self.chrome
            .set_native(chrome, self.state.borrow().diagnostics);
    }
    fn window_geometry_changed(&mut self, position: Point, size: Size, _scale: f32) {
        let mut state = self.state.borrow_mut();
        let bounds = Rect::new(position.x, position.y, size.width, size.height);
        state.native_bounds.insert(self.id, bounds);
        if self.id != DockWindowId::MAIN
            && self.applied_placement_revision == state.placement_revision
        {
            let _ = state.layout.update_floating_bounds(self.id, bounds);
        }
    }
    fn event(&mut self, event: PlatformEvent) -> Result<EventResponse, String> {
        self.handle_event(event)
    }
    fn take_dialog_request(&mut self) -> Option<platform::DialogRequest> {
        self.document_dialog()
    }
    fn dialog_completed(
        &mut self,
        completion: platform::DialogCompletion,
    ) -> Result<EventResponse, String> {
        self.document_dialog_completed(completion)
    }
    fn desktop_geometry_changed(&mut self, geometry: WindowGeometry) {
        let mut state = self.state.borrow_mut();
        if state.native_geometry.get(&self.id).is_none_or(|old| {
            old.client_size != geometry.client_size || old.scale != geometry.scale
        }) {
            state.drop_targets.remove(&self.id);
        }
        state.native_geometry.insert(self.id, geometry);
        state.refresh_drag_target();
    }
    fn desktop_pointer_changed(&mut self, pointer: DesktopPointer) {
        self.desktop_pointer = Some(pointer);
    }
    fn window_placement_applied(&mut self, revision: u64) {
        self.applied_placement_revision = revision;
    }
    fn pointer_capture_lost(&mut self) -> Result<EventResponse, String> {
        self.sync_layout_revision()?;
        self.cancel_dock_drag()?;
        self.mdi.cancel(&mut self.ui).map_err(err)?;
        self.ui.cancel_pointer_interaction().map_err(err)?;
        let mut state = self.state.borrow_mut();
        let panes = state.layout.window_panes(self.id).unwrap_or_default();
        for pane in panes {
            state
                .panes
                .get_mut(&pane)
                .expect("catalog pane")
                .ui
                .cancel_pointer_interaction()
                .map_err(err)?;
        }
        Ok(EventResponse {
            redraw: true,
            ..Default::default()
        })
    }
    fn ime_target(&self) -> Option<WidgetId> {
        let pane = self.focused_pane()?;
        self.state.borrow().panes.get(&pane)?.ime_target()
    }
    fn ime_cursor(&self) -> Option<Rect> {
        let pane = self.focused_pane()?;
        let bounds = self.pane_bounds(&pane)?;
        let caret = self.state.borrow().panes.get(&pane)?.ime_cursor()?;
        Rect::new(
            caret.x + bounds.x,
            caret.y + bounds.y,
            caret.width,
            caret.height,
        )
        .intersection(bounds)
    }
    fn ime_composition_active(&self) -> Option<bool> {
        let pane = self.focused_pane()?;
        self.state
            .borrow()
            .panes
            .get(&pane)?
            .ime_composition_active()
    }
    fn wake_after(&self) -> Option<Duration> {
        let state = self.state.borrow();
        self.geometry
            .iter()
            .flat_map(DockGeometry::visible_panes)
            .filter_map(|(pane, _)| state.panes.get(pane).and_then(DesktopApp::wake_after))
            .chain(
                state
                    .document_deadline()
                    .map(|d| d.saturating_duration_since(std::time::Instant::now())),
            )
            .chain(
                self.ui
                    .next_deadline()
                    .map(|deadline| deadline.saturating_duration_since(std::time::Instant::now())),
            )
            .min()
    }
    fn accessibility(&mut self, scale: f32) -> accesskit::TreeUpdate {
        self.compose_accessibility(scale)
    }
}
