use super::*;
use rust_desktop_ui_core::{Key, Modifiers};

pub(super) fn application(float: Option<&str>) -> DockApplication {
    DockApplication::new(
        crate::generated_docking::window_definition(),
        RunOptions::default(),
        false,
        float,
    )
    .unwrap()
}
fn pane(name: &str) -> DockPaneId {
    DockPaneId::new(name).unwrap()
}
fn frame(app: &mut DockApplication, width: f32) -> Vec<WindowSpec> {
    let specs = app.windows().unwrap();
    for spec in &specs {
        app.window_mut(spec.key)
            .unwrap()
            .update(Size::new(width, 800.0), 1.5)
            .unwrap();
    }
    specs
}

#[test]
fn native_window_lifecycle_keeps_retiring_view_until_host_acknowledges_close() {
    let mut app = application(Some("Properties"));
    let specs = frame(&mut app, 1200.0);
    assert_eq!(specs.len(), 2);
    let floating = specs.iter().find(|s| s.key != WindowKey::MAIN).unwrap();
    assert_eq!(floating.owner, Some(WindowKey::MAIN));
    assert!(!floating.activate);
    assert!(
        app.window(floating.key)
            .unwrap()
            .title_bar()
            .unwrap()
            .drag_regions
            .is_empty()
    );
    assert!(!app.window(floating.key).unwrap().scene().texts.is_empty());
    app.close_requested(floating.key).unwrap();
    app.close_requested(floating.key).unwrap();
    assert_eq!(app.windows().unwrap().len(), 1);
    assert!(app.window(floating.key).is_some());
    assert_eq!(
        app.state.borrow().layout.window_for(&pane("Properties")),
        Some(DockWindowId::MAIN)
    );
    app.window_closed(floating.key);
    assert!(app.window(floating.key).is_none());
    app.close_requested(WindowKey::MAIN).unwrap();
    assert!(app.windows().unwrap().is_empty());
}

#[test]
fn float_redock_resize_and_theme_preserve_document_session_and_widget_identity() {
    let mut app = application(None);
    frame(&mut app, 1200.0);
    let id = pane("Document");
    let (editor, original, draft, selection, a11y_root) = {
        let mut state = app.state.borrow_mut();
        let form = state.panes.get_mut(&id).unwrap();
        let editor = form.editor();
        let original = form.ui.accepted_value(editor).unwrap().to_owned();
        form.ui
            .runtime
            .apply(Mutation::Focus(Some(editor)))
            .unwrap();
        form.ui.text_input(" draft").unwrap();
        form.ui
            .dispatch(InputEvent::KeyDown {
                key: Key::ArrowLeft,
                modifiers: Modifiers {
                    shift: true,
                    ..Default::default()
                },
                repeat: false,
            })
            .unwrap();
        let result = (
            editor,
            original,
            form.text().to_owned(),
            form.ui.document(editor).unwrap().selection(),
            form.accessible.root_id(),
        );
        state.focused = Some((DockWindowId::MAIN, id.clone()));
        state
            .request(DockWindowId::MAIN, DockRequest::Float(id.clone()))
            .unwrap();
        result
    };
    let specs = frame(&mut app, 650.0);
    let floating = specs
        .iter()
        .find(|spec| spec.key != WindowKey::MAIN)
        .unwrap()
        .key;
    assert_eq!(app.window(floating).unwrap().ime_target(), Some(editor));
    assert_eq!(app.window(WindowKey::MAIN).unwrap().ime_target(), None);
    app.state
        .borrow_mut()
        .command(DockWindowId::MAIN, "Dark")
        .unwrap();
    frame(&mut app, 900.0);
    app.close_requested(floating).unwrap();
    // Host retirement must not commit or cancel an editor now owned by MAIN.
    app.window_mut(floating)
        .unwrap()
        .event(PlatformEvent::Input(InputEvent::WindowFocused(false)))
        .unwrap();
    app.window_mut(floating)
        .unwrap()
        .event(PlatformEvent::ImeCancel)
        .unwrap();
    app.window_closed(floating);
    frame(&mut app, 1200.0);
    let state = app.state.borrow();
    let form = &state.panes[&id];
    assert_eq!(form.editor(), editor);
    assert_eq!(form.text(), draft);
    assert_eq!(form.ui.accepted_value(editor), Some(original.as_str()));
    assert_eq!(form.ui.document(editor).unwrap().selection(), selection);
    assert!(form.ui.document(editor).unwrap().can_undo());
    assert_eq!(form.accessible.root_id(), a11y_root);
    assert_eq!(form.ui.runtime.focused(), Some(editor));
    assert_eq!(state.focused, Some((DockWindowId::MAIN, id)));
}

#[test]
fn hidden_and_closed_panes_leave_accessibility_but_keep_content_for_restore() {
    let mut app = application(None);
    frame(&mut app, 1200.0);
    app.windows
        .get_mut(&WindowKey::MAIN)
        .unwrap()
        .compose_accessibility(1.5);
    let owners = &app.windows[&WindowKey::MAIN].action_owners;
    assert!(owners.values().any(|p| p == &pane("Document")));
    assert!(!owners.values().any(|p| p == &pane("Notes")));
    let id = pane("Properties");
    let editor = app.state.borrow().panes[&id].editor();
    app.state
        .borrow_mut()
        .request(DockWindowId::MAIN, DockRequest::Close(id.clone()))
        .unwrap();
    frame(&mut app, 1200.0);
    app.windows
        .get_mut(&WindowKey::MAIN)
        .unwrap()
        .compose_accessibility(1.5);
    assert!(
        !app.windows[&WindowKey::MAIN]
            .action_owners
            .values()
            .any(|p| p == &id)
    );
    app.state
        .borrow_mut()
        .command(DockWindowId::MAIN, "DockRestore")
        .unwrap();
    frame(&mut app, 1200.0);
    assert_eq!(app.state.borrow().panes[&id].editor(), editor);
    assert!(!app.state.borrow().layout.is_closed(&id));
}

#[test]
fn reset_restores_tree_and_all_pane_arenas_remain_distinct() {
    let mut app = application(Some("Properties"));
    frame(&mut app, 1200.0);
    let ids: Vec<_> = app
        .state
        .borrow()
        .panes
        .values()
        .flat_map(|form| form.view.editors.iter().copied())
        .collect();
    let unique: std::collections::HashSet<_> = ids.iter().copied().collect();
    assert_eq!(ids.len(), unique.len());
    app.state
        .borrow_mut()
        .request(DockWindowId::MAIN, DockRequest::Close(pane("Output")))
        .unwrap();
    app.state
        .borrow_mut()
        .command(DockWindowId::MAIN, "DockReset")
        .unwrap();
    assert_eq!(frame(&mut app, 300.0).len(), 1);
    let state = app.state.borrow();
    assert_eq!(state.layout.snapshot(), state.initial);
    assert_eq!(
        ids,
        state
            .panes
            .values()
            .flat_map(|form| form.view.editors.iter().copied())
            .collect::<Vec<_>>()
    );
}

#[test]
fn closing_current_pane_selects_a_live_command_target() {
    let mut app = application(None);
    let mut state = app.state.borrow_mut();
    state.active = pane("Properties");
    state
        .request(DockWindowId::MAIN, DockRequest::Close(pane("Properties")))
        .unwrap();
    assert!(!state.layout.is_closed(&state.active));
    state.command(DockWindowId::MAIN, "DockFloat").unwrap();
    assert_eq!(state.layout.floating().len(), 1);
    drop(state);
    assert_eq!(frame(&mut app, 1200.0).len(), 2);
}

#[test]
fn unknown_startup_pane_and_wrong_shell_fail_before_native_window_creation() {
    assert!(
        DockApplication::new(
            crate::generated_docking::window_definition(),
            RunOptions::default(),
            false,
            Some("Unknown")
        )
        .is_err()
    );
    assert!(
        DockApplication::new(
            crate::generated::window_definition(),
            RunOptions::default(),
            false,
            None
        )
        .is_err()
    );
    let mut definition = crate::generated_docking::window_definition();
    if let ElementKind::StackPanel(panel) = &mut definition.content.kind {
        panel.children.last_mut().unwrap().common.width = Some(400.0);
    }
    assert!(DockApplication::new(definition, RunOptions::default(), false, None).is_err());
}

#[test]
fn rejected_stale_gesture_keeps_the_workspace_alive_and_unchanged() {
    let app = application(None);
    let mut state = app.state.borrow_mut();
    let before = state.layout.snapshot();
    state
        .request(
            DockWindowId::MAIN,
            DockRequest::Move {
                pane: pane("Document"),
                placement: DockPlacement::Tab {
                    group: DockGroupId(u64::MAX),
                    index: 0,
                },
            },
        )
        .unwrap();
    assert_eq!(state.layout.snapshot(), before);
    assert!(state.alive);
}

#[test]
fn restore_all_sixty_four_panes_does_not_exceed_tree_depth() {
    let panes = (0..64)
        .map(|index| {
            format!("<DockPane Id=\"Pane{index}\"><TextBox Text=\"Value{index}\" /></DockPane>")
        })
        .collect::<String>();
    let definition = xaml::parse(&format!("<Window xmlns=\"urn:rust-ui-engine:ui\" Padding=\"0\"><DockWorkspace><DockGroup>{panes}</DockGroup></DockWorkspace></Window>")).unwrap();
    let app = DockApplication::new(definition, RunOptions::default(), false, None).unwrap();
    let mut state = app.state.borrow_mut();
    for index in 0..64 {
        state.layout.close(&pane(&format!("Pane{index}"))).unwrap();
    }
    assert!(state.layout.root(DockWindowId::MAIN).is_none());
    state.command(DockWindowId::MAIN, "DockRestore").unwrap();
    assert!(state.layout.snapshot().closed.is_empty());
    assert_eq!(
        state.layout.window_panes(DockWindowId::MAIN).unwrap().len(),
        64
    );
    let DockNode::Tabs { panes, .. } = state.layout.root(DockWindowId::MAIN).unwrap() else {
        panic!("restored panes must share a bounded tab group")
    };
    assert_eq!(panes.len(), 64);
    for index in 0..64 {
        assert_eq!(
            state.panes[&pane(&format!("Pane{index}"))].text(),
            format!("Value{index}")
        );
    }
}

#[test]
#[ignore = "requires a hardware GPU adapter"]
fn render_dock_visual_states() {
    use platform::{CaptionButton, CaptionPaint, WindowChrome, paint_caption};
    use rust_desktop_ui_images::encode_bitmap_png;
    use rust_desktop_ui_render_wgpu::OffscreenRenderer;
    let mut gpu = pollster::block_on(OffscreenRenderer::new()).unwrap();
    eprintln!("GPU {:?}", gpu.adapter_info());
    let output = std::env::var_os("UI_VISUAL_FRAME_DIR")
        .map(|dir| std::path::PathBuf::from(dir).join("dock"));
    if let Some(dir) = &output {
        std::fs::create_dir_all(dir).unwrap();
    }
    for (mode, variant) in [(xaml::Theme::Light, "light"), (xaml::Theme::Dark, "dark")] {
        for state in [
            "layout", "tabs", "insert", "edge", "resize", "peek", "float",
        ] {
            let floating = state == "float";
            let (width, height) = match state {
                "layout" => (1200., 800.),
                "float" => (480., 320.),
                _ => (968., 520.),
            };
            let mut def = crate::generated_docking::window_definition();
            def.theme = mode;
            let mut app = DockApplication::new(
                def,
                RunOptions::default(),
                false,
                floating.then_some("Properties"),
            )
            .unwrap();
            if state != "layout" {
                app.ribbon = None;
            }
            {
                let mut ws = app.state.borrow_mut();
                for form in ws.panes.values_mut() {
                    form.ui.set_visual_transitions(false);
                }
                if state == "peek" {
                    ws.request(
                        DockWindowId::MAIN,
                        DockRequest::SetAutoHide {
                            pane: pane("Properties"),
                            settings: Some(DockAutoHideSettings {
                                edge: DockEdge::Right,
                                extent: 272.,
                            }),
                        },
                    )
                    .unwrap();
                    ws.request(
                        DockWindowId::MAIN,
                        DockRequest::Activate(pane("Properties")),
                    )
                    .unwrap();
                } else if state == "tabs" {
                    ws.request(DockWindowId::MAIN, DockRequest::Activate(pane("Notes")))
                        .unwrap();
                }
            }
            let key = app.windows().unwrap().last().unwrap().key;
            let win = app.windows.get_mut(&key).unwrap();
            win.ui.set_visual_transitions(false);
            let custom = win.title_bar().is_some() && (state == "layout" || floating);
            let chrome = WindowChrome {
                custom_title_bar: custom,
                caption_buttons: custom.then(|| Rect::new(width - 138., 0., 138., 32.)),
                resize_border_top: if custom { 8. } else { 0. },
                maximized: false,
                focused: true,
            };
            win.window_chrome_changed(chrome);
            win.event(PlatformEvent::Input(InputEvent::WindowFocused(true)))
                .unwrap();
            let size = Size::new(width, height);
            win.update(size, 1.).unwrap();
            let center = |b: Rect| Point::new(b.x + b.width * 0.5, b.y + b.height * 0.5);
            if matches!(state, "tabs" | "resize") {
                let pos = if state == "tabs" {
                    center(
                        win.ui
                            .runtime
                            .bounds(win.dock.tab_widget(&pane("Document")).unwrap())
                            .unwrap(),
                    )
                } else {
                    center(win.geometry.as_ref().unwrap().splitters[0].bounds)
                };
                win.event(PlatformEvent::Input(InputEvent::PointerMoved {
                    position: pos,
                }))
                .unwrap();
            }
            for scale in [1., 1.25, 1.5, 1.75, 2.] {
                win.update(size, scale).unwrap();
                let mut scene = win.scene().clone();
                if matches!(state, "insert" | "edge") {
                    let group = win
                        .geometry
                        .as_ref()
                        .unwrap()
                        .groups
                        .iter()
                        .find(|g| g.panes.contains(&pane("Notes")))
                        .unwrap();
                    let pos = if state == "insert" {
                        let tab = win
                            .ui
                            .runtime
                            .bounds(win.dock.tab_widget(&pane("Notes")).unwrap())
                            .unwrap();
                        Point::new(tab.x + 2., tab.y + 12.)
                    } else {
                        Point::new(
                            group.bounds.x + group.bounds.width - 12.,
                            center(group.bounds).y,
                        )
                    };
                    let preview = win.dock.drop_targets().unwrap().target_at(pos).unwrap();
                    win.dock.set_external_preview(Some(preview)).unwrap();
                    scene.append(win.dock.overlay_scene());
                }
                if let Some(bounds) = chrome.caption_buttons {
                    for (i, button) in [
                        CaptionButton::Minimize,
                        CaptionButton::Maximize,
                        CaptionButton::Close,
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        paint_caption(
                            &mut scene,
                            Rect::new(bounds.x + i as f32 * 46., 0., 46., 32.),
                            bounds,
                            button,
                            CaptionPaint {
                                dark: win.ui.theme().is_dark(),
                                focused: true,
                                ..Default::default()
                            },
                        );
                    }
                }
                let bitmap = gpu
                    .render(
                        &scene,
                        [
                            (width * scale).round() as u32,
                            (height * scale).round() as u32,
                        ],
                        scale,
                    )
                    .unwrap();
                let sample = |x: f32, y: f32| -> [u8; 3] {
                    let offset =
                        (((y * scale) as u32 * bitmap.width() + (x * scale) as u32) * 4) as usize;
                    bitmap.pixels()[offset..offset + 3].try_into().unwrap()
                };
                let matches = |rgb: [u8; 3], c: rust_desktop_ui_core::Color| {
                    rgb.iter()
                        .zip([c.r, c.g, c.b])
                        .all(|(byte, v)| byte.abs_diff((v * 255.).round() as u8) <= 2)
                };
                let theme = win.ui.theme();
                let card = theme.chrome().card_surface;
                let focus = theme.tokens().focus;
                let geo = win.geometry.as_ref().unwrap();
                // Sample below the header so an opaque nested document cannot hide the frame.
                let first = geo.groups[0].content;
                assert!(
                    matches(sample(first.x + 6., first.y + 8.), card),
                    "{state} {variant} {scale}"
                );
                assert!(!matches(sample(first.x, first.y + 8.), card));
                match state {
                    "insert" | "tabs" => {
                        let tab = win
                            .ui
                            .runtime
                            .bounds(win.dock.tab_widget(&pane("Notes")).unwrap())
                            .unwrap();
                        let (x, y) = if state == "insert" {
                            (tab.x, center(tab).y)
                        } else {
                            (center(tab).x, tab.y + tab.height - 1.5)
                        };
                        assert!(matches(sample(x, y), focus), "{state} {variant} {scale}");
                    }
                    "edge" => {
                        let p = win.dock.drop_preview().unwrap();
                        assert!(matches!(
                            p.placement,
                            DockPlacement::Split {
                                edge: DockEdge::Right,
                                ..
                            }
                        ));
                        assert!(!matches(
                            sample(p.bounds.x + p.bounds.width - 8., p.bounds.y + 44.),
                            card
                        ));
                    }
                    "peek" => {
                        let p = geo.auto_hide_panel.as_ref().unwrap();
                        assert!(matches(sample(p.content.x + 6., p.content.y + 8.), card));
                        assert!(!matches(sample(p.bounds.x, p.content.y + 8.), card));
                    }
                    "resize" => {
                        let pt = center(geo.splitters[0].bounds);
                        assert!(matches(sample(pt.x, pt.y), focus));
                    }
                    "float" => {
                        let bar = win.title_bar().unwrap();
                        assert_eq!(bar.height, geo.bounds.y);
                        let title = scene
                            .texts
                            .iter()
                            .find(|r| r.bounds.y < bar.height && !r.text.is_empty())
                            .unwrap();
                        assert!(
                            title.bounds.x + title.bounds.width
                                <= chrome.caption_buttons.unwrap().x
                        );
                    }
                    "layout" => {
                        let tab = win
                            .ui
                            .runtime
                            .bounds(win.dock.tab_widget(&pane("Document")).unwrap())
                            .unwrap();
                        assert!(matches(
                            sample(center(tab).x, tab.y + tab.height - 1.5),
                            focus
                        ));
                    }
                    _ => unreachable!(),
                }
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
fn floating_title_excludes_system_controls_and_preserves_pane_on_native_fallback() {
    let mut app = application(Some("Properties"));
    let key = frame(&mut app, 1200.)[1].key;
    let win = app.windows.get_mut(&key).unwrap();
    let props = pane("Properties");
    let editor = win.state.borrow().panes[&props].editor();
    let size = Size::new(480., 320.);
    win.window_chrome_changed(platform::WindowChrome {
        custom_title_bar: true,
        caption_buttons: Some(Rect::new(342., 0., 138., 32.)),
        resize_border_top: 8.,
        focused: true,
        ..Default::default()
    });
    win.update(size, 1.25).unwrap();
    let bar = win.title_bar().unwrap();
    assert_eq!(bar.height, 40.);
    assert_eq!(bar.drag_regions, vec![Rect::new(0., 8., 334., 32.)]);
    let g = win.geometry.as_ref().unwrap();
    assert_eq!(g.bounds.y, 40.);
    assert_eq!(g.bounds.y + g.bounds.height, 312.);
    assert!(g.groups[0].tab_strip.y >= bar.height);
    win.window_chrome_changed(platform::WindowChrome::default());
    win.update(size, 2.).unwrap();
    assert!(win.title_bar().unwrap().drag_regions.is_empty());
    assert_eq!(win.geometry.as_ref().unwrap().bounds.y, 8.);
    assert_eq!(win.state.borrow().panes[&props].editor(), editor);

    let mut native = application(Some("Properties"));
    native.definition.title_bar = xaml::TitleBar::Native;
    let specs = frame(&mut native, 1200.);
    assert_eq!(specs.len(), 2);
    for spec in specs {
        assert!(native.windows[&spec.key].title_bar().is_none());
    }
}
