use super::*;
use rust_desktop_ui_core::{Key, Modifiers, PointerButton};
fn id(s: &str) -> DocumentId {
    DocumentId::new(s).unwrap()
}
fn app() -> DockApplication {
    let def = xaml::parse(include_str!("../../../DocumentWindow.xaml")).unwrap();
    let mut app = DockApplication::new(def, RunOptions::default(), false, None).unwrap();
    app.enable_documents().unwrap();
    app
}
fn frame(app: &mut DockApplication) {
    for spec in app.windows().unwrap() {
        app.window_mut(spec.key)
            .unwrap()
            .update(Size::new(1200., 800.), 1.5)
            .unwrap();
    }
}
fn command(app: &mut DockApplication, cmd: &str) {
    app.state
        .borrow_mut()
        .command(DockWindowId::MAIN, cmd)
        .unwrap();
    frame(app);
}
fn edit(app: &mut DockApplication, key: &str, value: &str) {
    let mut state = app.state.borrow_mut();
    let f = state.panes.get_mut(&id(key)).unwrap();
    let editor = f.view.editors[0];
    f.ui.set_text(editor, value).unwrap();
    state.refresh_documents().unwrap();
}
fn reply(app: &mut DockApplication, answer: platform::DialogButton) {
    let window = app.window_mut(WindowKey::MAIN).unwrap();
    let request = window.take_dialog_request().expect("dialog requested");
    window
        .dialog_completed(platform::DialogCompletion {
            id: request.id,
            result: Ok(platform::DialogOutcome::Button(answer)),
        })
        .unwrap();
}
#[test]
fn document_identity_and_draft_survive_all_three_presentations() {
    let mut app = app();
    frame(&mut app);
    let (identity, selection) = {
        let mut s = app.state.borrow_mut();
        let f = s.panes.get_mut(&id("Plan")).unwrap();
        let editor = f.view.editors[0];
        f.ui.runtime.apply(Mutation::Focus(Some(editor))).unwrap();
        f.ui.text_input(" draft").unwrap();
        f.ui.dispatch(InputEvent::KeyDown {
            key: Key::ArrowLeft,
            modifiers: Modifiers {
                shift: true,
                ..Default::default()
            },
            repeat: false,
        })
        .unwrap();
        (editor, f.ui.document(editor).unwrap().selection())
    };
    let draft = app.state.borrow().panes[&id("Plan")]
        .ui
        .document(identity)
        .unwrap()
        .text()
        .to_owned();
    for cmd in ["DocWindowed", "DocMdi", "DocTabbed", "DocMdi"] {
        command(&mut app, cmd);
        let s = app.state.borrow();
        let f = &s.panes[&id("Plan")];
        assert_eq!(f.view.editors[0], identity);
        assert_eq!(f.ui.document(identity).unwrap().text(), draft);
        assert_eq!(f.ui.document(identity).unwrap().selection(), selection);
        assert!(
            s.documents
                .as_ref()
                .unwrap()
                .controller
                .document(&id("Plan"))
                .unwrap()
                .dirty()
        );
    }
    let window = app.windows.get(&WindowKey::MAIN).unwrap();
    let geo = window.mdi_geometry.as_ref().unwrap();
    assert_eq!(geo.frames.len(), 3);
    for f in &geo.frames {
        assert!(f.content.width > 0. && f.content.height > 0.);
        assert!(
            window
                .ui
                .runtime
                .bounds(window.mdi.title_widget(&f.pane).unwrap())
                .is_some()
        );
    }
}
#[test]
fn close_all_native_prompt_cancel_and_save_failure_preserve_every_document() {
    let mut app = app();
    frame(&mut app);
    edit(&mut app, "Plan", "Plan dirty");
    edit(&mut app, "Notes", "Notes dirty");
    command(&mut app, "DocCloseAll");
    reply(&mut app, platform::DialogButton::No);
    assert!(app.state.borrow().layout.snapshot().closed.is_empty());
    reply(&mut app, platform::DialogButton::Cancel);
    assert!(app.state.borrow().layout.snapshot().closed.is_empty());
    command(&mut app, "DocFailSave");
    command(&mut app, "DocCloseAll");
    reply(&mut app, platform::DialogButton::Yes);
    {
        let mut s = app.state.borrow_mut();
        s.documents.as_mut().unwrap().save.as_mut().unwrap().0 = Instant::now();
    }
    frame(&mut app);
    assert!(app.state.borrow().layout.snapshot().closed.is_empty());
    assert!(
        app.state
            .borrow()
            .layout_status
            .contains("Ошибка сохранения")
    );
    assert!(
        !app.state
            .borrow()
            .documents
            .as_ref()
            .unwrap()
            .controller
            .close_pending()
    );
}
#[test]
fn app_close_waits_for_all_consents_and_floating_close_keeps_cancelled_document() {
    let mut app = app();
    frame(&mut app);
    edit(&mut app, "Plan", "Keep");
    app.close_requested(WindowKey::MAIN).unwrap();
    assert!(!app.windows().unwrap().is_empty());
    reply(&mut app, platform::DialogButton::Cancel);
    assert!(!app.windows().unwrap().is_empty());
    command(&mut app, "DocWindowed");
    let key = WindowKey(app.state.borrow().layout.window_for(&id("Plan")).unwrap().0);
    app.close_requested(key).unwrap();
    let request = app.window_mut(key).unwrap().take_dialog_request().unwrap();
    app.window_mut(key)
        .unwrap()
        .dialog_completed(platform::DialogCompletion {
            id: request.id,
            result: Ok(platform::DialogOutcome::Button(
                platform::DialogButton::Cancel,
            )),
        })
        .unwrap();
    assert!(!app.state.borrow().layout.is_closed(&id("Plan")));
    app.close_requested(WindowKey::MAIN).unwrap();
    reply(&mut app, platform::DialogButton::No);
    assert!(app.windows().unwrap().is_empty());
}
#[test]
fn mdi_header_drag_changes_only_geometry_and_escape_restores_uncommitted_preview() {
    let mut app = app();
    frame(&mut app);
    command(&mut app, "DocMdi");
    let window = app.windows.get_mut(&WindowKey::MAIN).unwrap();
    let geo = window.mdi_geometry.as_ref().unwrap();
    let f = geo.frames.last().unwrap();
    let key = f.pane.clone();
    let start = Point::new(f.header.x + 40., f.header.y + 16.);
    let before = window
        .state
        .borrow()
        .documents
        .as_ref()
        .unwrap()
        .mdi
        .stored_bounds(&key)
        .unwrap();
    let down = InputEvent::PointerDown {
        position: start,
        button: PointerButton::Primary,
        modifiers: Modifiers::default(),
    };
    window.event(PlatformEvent::Input(down.clone())).unwrap();
    window
        .event(PlatformEvent::Input(InputEvent::PointerMoved {
            position: Point::new(start.x + 35., start.y + 20.),
        }))
        .unwrap();
    window
        .event(PlatformEvent::Input(InputEvent::KeyDown {
            key: Key::Escape,
            modifiers: Modifiers::default(),
            repeat: false,
        }))
        .unwrap();
    assert_eq!(
        window
            .state
            .borrow()
            .documents
            .as_ref()
            .unwrap()
            .mdi
            .stored_bounds(&key),
        Some(before)
    );
    window.event(PlatformEvent::Input(down)).unwrap();
    window
        .event(PlatformEvent::Input(InputEvent::PointerMoved {
            position: Point::new(start.x + 35., start.y + 20.),
        }))
        .unwrap();
    window
        .event(PlatformEvent::Input(InputEvent::PointerUp {
            position: Point::new(start.x + 35., start.y + 20.),
            button: PointerButton::Primary,
            modifiers: Modifiers::default(),
        }))
        .unwrap();
    let after = window
        .state
        .borrow()
        .documents
        .as_ref()
        .unwrap()
        .mdi
        .stored_bounds(&key)
        .unwrap();
    assert_eq!(after.x, before.x + 35.);
    assert_eq!(after.y, before.y + 20.);
}

#[test]
fn stale_dialog_after_external_placement_change_cancels_without_closing() {
    let mut app = app();
    frame(&mut app);
    edit(&mut app, "Plan", "Keep");
    command(&mut app, "DocCloseAll");
    let request = app
        .window_mut(WindowKey::MAIN)
        .unwrap()
        .take_dialog_request()
        .unwrap();
    app.state
        .borrow_mut()
        .layout
        .float_pane(&id("Plan"), Rect::new(100., 100., 640., 440.))
        .unwrap();
    app.window_mut(WindowKey::MAIN)
        .unwrap()
        .dialog_completed(platform::DialogCompletion {
            id: request.id,
            result: Ok(platform::DialogOutcome::Button(platform::DialogButton::No)),
        })
        .unwrap();
    let state = app.state.borrow();
    assert!(state.layout.snapshot().closed.is_empty());
    assert!(!state.documents.as_ref().unwrap().controller.close_pending());
    assert!(state.layout_status.contains("Контекст"));
    assert!(state.alive);
}
#[test]
fn presentation_transfer_rejects_active_composition_without_losing_preedit() {
    for (cmd, mode) in [
        ("DocTabbed", DocumentPresentation::Tabbed),
        ("DocMdi", DocumentPresentation::Mdi),
    ] {
        let mut app = app();
        frame(&mut app);
        command(&mut app, cmd);
        {
            let mut s = app.state.borrow_mut();
            let form = s.panes.get_mut(&id("Plan")).unwrap();
            let editor = form.view.editors[0];
            form.ui
                .runtime
                .apply(Mutation::Focus(Some(editor)))
                .unwrap();
            form.event(PlatformEvent::ImePreedit("compose".into(), None))
                .unwrap();
            assert_eq!(form.ime_composition_active(), Some(true));
        }
        let before = app.state.borrow().layout.snapshot();
        let win = app.windows.get_mut(&WindowKey::MAIN).unwrap();
        assert!(win.ui.commands_mut().activate(&"DocWindowed".into()));
        win.event(PlatformEvent::Tick).unwrap();
        assert!(win.ui.commands_mut().drain_invocations().is_empty());
        let s = app.state.borrow();
        assert_eq!(s.layout.snapshot(), before);
        assert_eq!(
            s.documents.as_ref().unwrap().controller.presentation(),
            mode
        );
        assert_eq!(s.panes[&id("Plan")].ime_composition_active(), Some(true));
    }
}

#[test]
fn delayed_save_completion_requests_redraw_without_external_input() {
    let mut app = app();
    frame(&mut app);
    edit(&mut app, "Plan", "Dirty");
    command(&mut app, "DocCloseAll");
    reply(&mut app, platform::DialogButton::Yes);
    app.state
        .borrow_mut()
        .documents
        .as_mut()
        .unwrap()
        .save
        .as_mut()
        .unwrap()
        .0 = Instant::now();
    let response = app
        .window_mut(WindowKey::MAIN)
        .unwrap()
        .event(PlatformEvent::Tick)
        .unwrap();
    assert!(response.redraw);
    assert!(app.state.borrow().layout.snapshot().closed.len() == 3);
    assert!(
        !app.state
            .borrow()
            .documents
            .as_ref()
            .unwrap()
            .controller
            .close_pending()
    );
}

#[test]
#[ignore = "requires a hardware GPU adapter"]
fn render_mdi_visual_states() {
    use platform::{CaptionButton, CaptionPaint, WindowChrome, paint_caption};
    use rust_desktop_ui_images::encode_bitmap_png;
    use rust_desktop_ui_render_wgpu::OffscreenRenderer;
    let mut gpu = pollster::block_on(OffscreenRenderer::new()).unwrap();
    eprintln!("GPU {:?}", gpu.adapter_info());
    let output = std::env::var_os("UI_VISUAL_FRAME_DIR")
        .map(|dir| std::path::PathBuf::from(dir).join("mdi"));
    if let Some(dir) = &output {
        std::fs::create_dir_all(dir).unwrap();
    }
    for (mode, variant) in [(xaml::Theme::Light, "light"), (xaml::Theme::Dark, "dark")] {
        for state in [
            "tabs", "mdi", "cascade", "tile", "max", "move", "resize", "empty",
        ] {
            let full = matches!(state, "tabs" | "mdi" | "empty");
            let (width, height) = if full { (1200., 800.) } else { (960., 560.) };
            let mut def = crate::generated_documents::window_definition();
            def.theme = mode;
            let mut app = DockApplication::new(def, RunOptions::default(), false, None).unwrap();
            app.enable_documents().unwrap();
            if !full {
                app.ribbon = None;
            }
            for form in app.state.borrow_mut().panes.values_mut() {
                form.ui.set_visual_transitions(false);
            }
            let key = app.windows().unwrap()[0].key;
            let win = app.windows.get_mut(&key).unwrap();
            win.ui.set_visual_transitions(false);
            let custom = full && win.title_bar().is_some();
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
            if state == "empty" {
                app.state
                    .borrow_mut()
                    .command(DockWindowId::MAIN, "DocCloseAll")
                    .unwrap();
            } else {
                edit(&mut app, "Plan", "Подготовить макет и проверить сроки");
                if state != "tabs" {
                    app.state
                        .borrow_mut()
                        .command(DockWindowId::MAIN, "DocMdi")
                        .unwrap();
                }
            }
            let win = app.windows.get_mut(&key).unwrap();
            win.update(size, 1.).unwrap();
            match state {
                "tile" | "cascade" => app
                    .state
                    .borrow_mut()
                    .command(
                        DockWindowId::MAIN,
                        if state == "tile" {
                            "DocTile"
                        } else {
                            "DocCascade"
                        },
                    )
                    .unwrap(),
                "max" => app
                    .state
                    .borrow_mut()
                    .documents
                    .as_mut()
                    .unwrap()
                    .mdi
                    .toggle_maximize(&id("Plan"))
                    .unwrap(),
                "move" | "resize" => {
                    let f = win.mdi_geometry.as_ref().unwrap().frames.last().unwrap();
                    let p = if state == "move" {
                        Point::new(f.header.x + 42., center(f.header).y)
                    } else {
                        Point::new(
                            f.bounds.x + f.bounds.width - 4.,
                            f.bounds.y + f.bounds.height - 4.,
                        )
                    };
                    win.event(PlatformEvent::Input(InputEvent::PointerDown {
                        position: p,
                        button: PointerButton::Primary,
                        modifiers: Modifiers::default(),
                    }))
                    .unwrap();
                    win.event(PlatformEvent::Input(InputEvent::PointerMoved {
                        position: Point::new(p.x + 88., p.y + 54.),
                    }))
                    .unwrap();
                    assert!(win.mdi.is_interacting());
                }
                _ => {}
            }
            for scale in [1., 1.25, 1.5, 1.75, 2.] {
                win.update(size, scale).unwrap();
                let mut scene = win.scene().clone();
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
                if let Some(geo) = &win.mdi_geometry {
                    let front = geo.frames.last().unwrap();
                    let tab = win
                        .ui
                        .runtime
                        .bounds(win.mdi.document_tab(&front.pane).unwrap())
                        .unwrap();
                    assert!(
                        matches(sample(center(tab).x, tab.y + tab.height - 1.5), focus),
                        "{variant} {state} {scale} selection"
                    );
                    if !matches!(state, "move" | "resize") {
                        let b = front.header;
                        assert!(
                            matches(sample(b.x + 2.5, center(b).y), focus),
                            "{variant} {state} {scale} caption"
                        );
                        assert!(
                            matches(sample(front.content.x + 8., front.content.y + 8.), card),
                            "{variant} {state} {scale} body"
                        );
                    } else {
                        assert!(win.mdi.is_interacting());
                        assert!(!win.mdi.overlay_scene().commands().is_empty());
                    }
                    if state == "tile" {
                        assert_eq!(front.bounds.width, geo.bounds.width);
                        let first = geo.frames[0].bounds;
                        let seam = first.x + first.width + 4.;
                        assert_eq!(geo.frames[1].bounds.x, seam + 4.);
                        assert_ne!(
                            sample(seam, first.y + 64.),
                            sample(first.x + 8., first.y + 64.)
                        );
                    }
                    if state == "max" {
                        assert_eq!(geo.frames.len(), 1);
                        assert_eq!(front.bounds, geo.bounds);
                    }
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

fn click(app: &mut DockApplication, r: Rect) {
    let win = app.windows.get_mut(&WindowKey::MAIN).unwrap();
    let position = Point::new(r.x + r.width * 0.5, r.y + r.height * 0.5);
    let modifiers = Modifiers::default();
    let button = PointerButton::Primary;
    for event in [
        InputEvent::PointerMoved { position },
        InputEvent::PointerDown {
            position,
            button,
            modifiers,
        },
        InputEvent::PointerUp {
            position,
            button,
            modifiers,
        },
    ] {
        win.event(PlatformEvent::Input(event)).unwrap();
    }
    frame(app);
}
fn cycle(app: &mut DockApplication, shift: bool) {
    let win = app.windows.get_mut(&WindowKey::MAIN).unwrap();
    let modifiers = Modifiers {
        shift,
        control: true,
        ..Default::default()
    };
    win.event(PlatformEvent::Input(InputEvent::KeyDown {
        key: Key::Tab,
        modifiers,
        repeat: false,
    }))
    .unwrap();
    frame(app);
}

#[test]
fn mdi_minimize_and_strip_click_restore_the_dirty_editor_and_placement() {
    let mut app = app();
    frame(&mut app);
    edit(&mut app, "Plan", "Текст черновика");
    command(&mut app, "DocMdi");
    let key = id("Plan");
    let win = &app.windows[&WindowKey::MAIN];
    let tab = win.mdi.document_tab(&key).unwrap();
    let old = win
        .mdi_geometry
        .as_ref()
        .unwrap()
        .frames
        .last()
        .unwrap()
        .bounds;
    let down = win
        .ui
        .runtime
        .bounds(win.mdi.minimize_widget(&key).unwrap())
        .unwrap();
    let editor = app.state.borrow().panes[&key].view.editors[0];
    click(&mut app, down);
    let win = &app.windows[&WindowKey::MAIN];
    assert!(
        app.state
            .borrow()
            .documents
            .as_ref()
            .unwrap()
            .mdi
            .is_minimized(&key)
    );
    assert_ne!(app.state.borrow().active, key);
    assert_eq!(win.mdi_geometry.as_ref().unwrap().frames.len(), 2);
    let restore = win.ui.runtime.bounds(tab).unwrap();
    click(&mut app, restore);
    let win = &app.windows[&WindowKey::MAIN];
    assert_eq!(win.mdi.document_tab(&key), Some(tab));
    assert_eq!(
        win.mdi_geometry
            .as_ref()
            .unwrap()
            .frames
            .last()
            .unwrap()
            .bounds,
        old
    );
    let state = app.state.borrow();
    assert_eq!(state.active, key);
    assert_eq!(
        state.panes[&key].ui.document(editor).unwrap().text(),
        "Текст черновика"
    );
    assert!(
        state
            .document_layout()
            .unwrap()
            .unwrap()
            .pane(&key)
            .unwrap()
            .title
            .starts_with("• ")
    );
    assert_eq!(state.layout.pane(&key).unwrap().title, "План проекта");
}

#[test]
fn ctrl_tab_uses_catalog_order_for_hidden_tabs_and_maximized_mdi() {
    let mut app = app();
    frame(&mut app);
    for mode in ["DocTabbed", "DocMdi"] {
        command(&mut app, mode);
        if mode == "DocMdi" {
            let mut s = app.state.borrow_mut();
            let m = &mut s.documents.as_mut().unwrap().mdi;
            m.minimize(&id("Notes")).unwrap();
            m.toggle_maximize(&id("Plan")).unwrap();
        }
        frame(&mut app);
        for (shift, next) in [
            (false, "Notes"),
            (false, "Draft"),
            (false, "Plan"),
            (true, "Draft"),
            (false, "Plan"),
        ] {
            cycle(&mut app, shift);
            let s = app.state.borrow();
            assert_eq!(s.active, id(next), "{mode} / {next}");
            assert!(s.pane_visible(&id(next)));
            if mode == "DocMdi" {
                assert_eq!(
                    s.documents.as_ref().unwrap().mdi.maximized(),
                    Some(&id(next))
                );
                assert_eq!(
                    app.windows[&WindowKey::MAIN]
                        .mdi_geometry
                        .as_ref()
                        .unwrap()
                        .frames
                        .len(),
                    1
                );
            }
        }
    }
}

#[test]
fn document_ribbon_follows_dirty_state_cancellation_and_windowed_reopen() {
    let mut app = app();
    frame(&mut app);
    let enabled = |app: &DockApplication, key: &str| {
        app.windows[&WindowKey::MAIN]
            .ui
            .commands()
            .enabled(&key.into())
    };
    assert!(!enabled(&app, "DocTile"));
    assert!(!enabled(&app, "DocSave"));
    command(&mut app, "DocMdi");
    assert_eq!(
        app.windows[&WindowKey::MAIN]
            .ui
            .commands()
            .checked(&"DocMdi".into()),
        Some(true)
    );
    assert!(enabled(&app, "DocTile"));
    edit(&mut app, "Plan", "Новый план");
    frame(&mut app);
    assert!(enabled(&app, "DocSave"));
    command(&mut app, "DocClose");
    assert!(!enabled(&app, "DocTile"));
    assert!(!enabled(&app, "DocTabbed"));
    cycle(&mut app, false);
    assert_eq!(app.state.borrow().active, id("Plan"));
    reply(&mut app, platform::DialogButton::Cancel);
    command(&mut app, "DocFailSave");
    command(&mut app, "DocSave");
    assert!(enabled(&app, "DocSave"));
    command(&mut app, "DocSave");
    assert!(!enabled(&app, "DocSave"));
    command(&mut app, "DocCloseAll");
    assert!(enabled(&app, "DocOpenAll"));
    assert!(!enabled(&app, "DocCloseAll"));
    command(&mut app, "DocWindowed");
    command(&mut app, "DocOpenAll");
    assert_eq!(app.windows().unwrap().len(), 4);
    assert!(!enabled(&app, "DocOpenAll"));
}
