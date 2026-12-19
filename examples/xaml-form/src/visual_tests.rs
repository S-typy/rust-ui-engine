use crate::form::Form;
use rust_desktop_ui_core::Size;
use rust_desktop_ui_platform_winit::DesktopApp;

#[test]
fn compiled_visuals_mount_all_themes_and_density_with_images_and_error_isolation() {
    use rust_desktop_ui_xaml::{Theme, ThemeDensity};
    for theme in [
        Theme::Light,
        Theme::Dark,
        Theme::HighContrastLight,
        Theme::HighContrastDark,
    ] {
        for density in [
            ThemeDensity::Comfortable,
            ThemeDensity::Compact,
            ThemeDensity::Touch,
        ] {
            let mut definition = crate::generated_visuals::window_definition();
            definition.theme = theme;
            definition.density = density;
            let mut form = Form::new(definition, false).unwrap();
            form.update(Size::new(1180.0, 820.0), 1.5).unwrap();
            for name in [
                "Landscape",
                "Crop",
                "Compass",
                "RasterNearest",
                "RasterLinear",
            ] {
                let id = form.find_name(name).unwrap();
                assert!(
                    form.ui.image_error(id).is_none(),
                    "{name}: {:?}",
                    form.ui.image_error(id)
                );
                assert!(form.ui.image_asset(id).is_some(), "{name}");
            }
            assert!(
                form.ui
                    .image_error(form.find_name("Broken").unwrap())
                    .is_some()
            );
            assert_eq!(form.text(), "Привет, мир!");
            assert!(!form.ui.scene().images.is_empty());
        }
    }
}

#[test]
fn xaml_image_natural_size_dpi_and_live_current_color() {
    let definition=rust_desktop_ui_xaml::parse(r#"<Window xmlns="urn:rust-ui-engine:ui" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"><StackPanel><Image x:Name="I" Source="Compass"/><TextBox x:Name="Message" Text="Draft"/></StackPanel></Window>"#).unwrap();
    let mut form = Form::new(definition, false).unwrap();
    form.update(Size::new(500.0, 400.0), 1.0).unwrap();
    let id = form.find_name("I").unwrap();
    let first = form.ui.image_asset(id).unwrap().bitmap().id();
    let size = form.ui.runtime.bounds(id).unwrap();
    assert_eq!((size.width, size.height), (64.0, 64.0));
    form.ui.commands_mut().activate(&"Dark".into());
    form.update(Size::new(500.0, 400.0), 2.0).unwrap();
    form.update(Size::new(500.0, 400.0), 2.0).unwrap();
    assert!(form.ui.theme().is_dark());
    let image = form.ui.image_asset(id).unwrap();
    assert_ne!(image.bitmap().id(), first);
    assert_eq!(image.bitmap().width(), 128);
    assert_eq!(form.ui.runtime.bounds(id).unwrap(), size);
    assert_eq!(form.text(), "Draft");
}

#[test]
fn incompatible_accent_switch_preserves_live_form_instead_of_closing_host() {
    let mut definition = crate::generated_visuals::window_definition();
    definition.theme = rust_desktop_ui_xaml::Theme::Dark;
    definition.accent_color = Some([255, 255, 0]);
    let mut form = Form::new(definition, false).unwrap();
    form.update(Size::new(1180.0, 820.0), 1.0).unwrap();
    let before = form.ui.theme();
    assert!(form.ui.commands_mut().activate(&"Light".into()));
    form.update(Size::new(1180.0, 820.0), 1.0).unwrap();
    assert_eq!(form.ui.theme(), before);
    assert_eq!(form.text(), "Привет, мир!");
    assert!(
        form.ui
            .image_asset(form.find_name("Compass").unwrap())
            .is_some()
    );
}

/// Build the comparison from independent control trees. All events are local
/// to the test, including pointer capture and focus changes.
#[test]
#[ignore = "requires a hardware GPU adapter"]
fn render_control_visual_states() {
    use rust_desktop_ui_controls::{
        ButtonIcon, CheckState, Controls, EditorValidation, IconSymbol, Theme,
    };
    use rust_desktop_ui_core::{
        InputEvent, LayoutStyle, Length, Modifiers, Mutation, Point, PointerButton, Rect, Scene,
        TextAlign, TextRun,
    };
    use rust_desktop_ui_images::encode_bitmap_png;
    use rust_desktop_ui_render_wgpu::OffscreenRenderer;

    let mut gpu = pollster::block_on(OffscreenRenderer::new()).unwrap();
    eprintln!("GPU {:?}", gpu.adapter_info());
    let titles = ["Обычное", "Наведение", "Нажатие", "Фокус", "Отключено"];
    let rows = 12;
    let size = Size::new(184., 52.);
    let width = size.width * titles.len() as f32;
    let height = 40. + size.height * rows as f32;
    for (theme, name) in [(Theme::FluentLight, "light"), (Theme::FluentDark, "dark")] {
        let tokens = theme.tokens();
        let mut scene = Scene::default();
        scene.fill(Rect::new(0., 0., width, height), tokens.canvas);
        for (col, title) in titles.into_iter().enumerate() {
            let x = col as f32 * size.width;
            let header = Rect::new(x, 15., size.width, 22.);
            scene.text(TextRun {
                bounds: header,
                clip: header,
                text: title.into(),
                font_size: 14.,
                weight: 600,
                align: TextAlign::Center,
                color: tokens.text,
                wrap: false,
                sensitive: false,
            });
            for row in 0..rows {
                let mut ui = Controls::new(theme).unwrap();
                let root = ui.root();
                let layout = LayoutStyle {
                    width: Length::Px(size.width - 16.),
                    height: Length::Px(size.height - 16.),
                    ..Default::default()
                };
                let id = match row {
                    0 => {
                        let id = ui.button(root, "Сохранить", None, layout).unwrap();
                        ui.set_button_icon(id, Some(ButtonIcon::new(IconSymbol::Save)))
                            .unwrap();
                        id
                    }
                    1 => ui.toggle(root, "Закреплено", None, true, layout).unwrap(),
                    2 => ui.checkbox(root, "Архив", false, layout).unwrap(),
                    3 => ui.checkbox(root, "Документы", true, layout).unwrap(),
                    4 => ui
                        .checkbox_tristate(root, "Все папки", CheckState::Indeterminate, layout)
                        .unwrap(),
                    5 => {
                        let group = ui.radio_group();
                        ui.radio_button(root, "По имени", group, true, layout)
                            .unwrap()
                    }
                    6 => ui.switch(root, "Подсказки", true, layout).unwrap(),
                    7 => ui.switch(root, "Автозапуск", false, layout).unwrap(),
                    8 => ui.edit_box(root, "Автор", "Анна", layout).unwrap(),
                    9 => {
                        ui.spin_box(root, "Количество", 42., Default::default(), layout)
                            .unwrap()
                            .editor
                    }
                    10 => {
                        let id = ui
                            .edit_box(root, "Статус", "Только чтение", layout)
                            .unwrap();
                        ui.set_read_only(id, true).unwrap();
                        id
                    }
                    _ => {
                        let id = ui.edit_box(root, "Код", "", layout).unwrap();
                        ui.set_placeholder(id, "Введите код").unwrap();
                        ui.set_editor_validation(
                            id,
                            EditorValidation {
                                is_required: true,
                                message: "Код обязателен".into(),
                            },
                        )
                        .unwrap();
                        ui.commit_edit(id).unwrap();
                        id
                    }
                };
                ui.update(size).unwrap();
                let b = ui.runtime.bounds(id).unwrap();
                let position = Point::new(b.x + 12., b.y + b.height * 0.5);
                match col {
                    1 | 2 => {
                        ui.dispatch(InputEvent::PointerMoved { position }).unwrap();
                        if col == 2 {
                            ui.dispatch(InputEvent::PointerDown {
                                position,
                                button: PointerButton::Primary,
                                modifiers: Modifiers::default(),
                            })
                            .unwrap();
                        }
                    }
                    3 => {
                        ui.runtime.apply(Mutation::Focus(Some(id))).unwrap();
                    }
                    4 => {
                        let parent = ui.runtime.tree().parent(id).unwrap();
                        ui.set_enabled(if parent == root { id } else { parent }, false)
                            .unwrap();
                    }
                    _ => {}
                }
                ui.update(size).unwrap();
                assert_eq!(b, ui.runtime.bounds(id).unwrap());
                if row < 8 {
                    let state = ui.button_visual_state(id).unwrap();
                    assert_eq!(state.enabled, col != 4);
                    assert_eq!(state.pressed, col == 2);
                    assert_eq!(state.hovered, col == 1 || col == 2);
                    assert_eq!(state.focused, col == 2 || col == 3);
                }
                let y = 40. + row as f32 * size.height;
                scene
                    .append_view(
                        ui.scene(),
                        Point::new(x, y),
                        Rect::new(x, y, size.width, size.height),
                    )
                    .unwrap();
            }
        }
        for scale in [1., 1.25, 1.5, 1.75, 2.] {
            let bitmap = gpu
                .render(
                    &scene,
                    [(width * scale) as u32, (height * scale) as u32],
                    scale,
                )
                .unwrap();
            // Sample the middle of each straight lower edge, away from text,
            // glyphs and the anti-aliased corners. The panel inset is 8 DIP.
            let pixel = |column: u32, row: u32, from_bottom: u32| {
                let x = ((column as f32 + 0.5) * size.width * scale) as u32;
                let bottom = 40. + (row + 1) as f32 * size.height - 8.;
                let y = (bottom * scale) as u32 - from_bottom;
                let offset = ((y * bitmap.width() + x) * 4) as usize;
                let rgb: [u8; 3] = bitmap.pixels()[offset..offset + 3].try_into().unwrap();
                rgb
            };
            let matches = |rgb: [u8; 3], color: rust_desktop_ui_core::Color| {
                rgb.into_iter()
                    .zip([color.r, color.g, color.b])
                    .all(|(byte, channel)| byte.abs_diff((channel * 255.).round() as u8) <= 1)
            };
            for row in [0, 8, 9] {
                assert!(
                    matches(pixel(0, row, 1), theme.chrome().control_bottom_border),
                    "{name} {scale} row {row}: {:?}",
                    pixel(0, row, 1)
                );
                assert!(!matches(
                    pixel(0, row, 2),
                    theme.chrome().control_bottom_border
                ));
                assert!(matches(pixel(3, row, 1), tokens.focus));
            }
            assert!(!matches(pixel(2, 0, 1), tokens.focus));
            for col in 0..5 {
                assert_eq!(pixel(col, 8, 1), pixel(col, 9, 1));
            }
            assert_ne!(pixel(0, 8, 1), pixel(1, 8, 1));
            assert_ne!(pixel(0, 11, 1), pixel(4, 11, 1));
            if let Some(dir) = std::env::var_os("UI_VISUAL_FRAME_DIR") {
                let file = format!("controls-{name}-{}.png", (scale * 100.) as u32);
                std::fs::write(
                    std::path::Path::new(&dir).join(file),
                    encode_bitmap_png(&bitmap).unwrap(),
                )
                .unwrap();
            }
        }
    }
}

/// Exercise real popup trees and embedded buttons without a window or OS input.
#[test]
#[ignore = "requires a hardware GPU adapter"]
fn render_popup_visual_states() {
    use rust_desktop_ui_controls::{
        Controls, DateValue, DecimalValue, EditorButton, EditorButtonAction, IconSymbol, MenuEntry,
        MenuItem, SelectionItem, Theme, TimeValue,
    };
    use rust_desktop_ui_core::{
        InputEvent, LayoutStyle, Length, Point, Rect, Scene, TextAlign, TextRun,
    };
    use rust_desktop_ui_images::encode_bitmap_png;
    use rust_desktop_ui_render_wgpu::OffscreenRenderer;

    let mut gpu = pollster::block_on(OffscreenRenderer::new()).unwrap();
    eprintln!("GPU {:?}", gpu.adapter_info());
    let width = 1000.;
    let height = 548.;
    for (theme, name) in [(Theme::FluentLight, "light"), (Theme::FluentDark, "dark")] {
        let tokens = theme.tokens();
        let mut scene = Scene::default();
        scene.fill(Rect::new(0., 0., width, height), tokens.canvas);
        for (index, (title, x, y, w, h)) in [
            ("Редакторы", 12., 12., 250., 500.),
            ("Выбор из списка", 274., 12., 250., 258.),
            ("Команды", 274., 278., 250., 260.),
            ("Поиск по колонкам", 538., 12., 450., 258.),
            ("Список", 538., 278., 450., 260.),
        ]
        .into_iter()
        .enumerate()
        {
            let header = Rect::new(x + 8., y + 4., w - 16., 24.);
            scene.text(TextRun {
                bounds: header,
                clip: header,
                text: title.into(),
                font_size: 14.,
                weight: 600,
                align: TextAlign::Start,
                color: tokens.text,
                wrap: false,
                sensitive: false,
            });
            let size = Size::new(w, h - 30.);
            let mut ui = Controls::new(theme).unwrap();
            let root = ui.root();
            let field = || LayoutStyle {
                width: Length::Px(w - 16.),
                height: Length::Px(36.),
                ..Default::default()
            };
            let items = || {
                ["Черновик", "На согласовании", "Утверждено", "В архиве"]
                    .into_iter()
                    .enumerate()
                    .map(|(i, t)| {
                        let mut item = SelectionItem::new(i.to_string(), t);
                        item.enabled = i != 3;
                        item
                    })
                    .collect::<Vec<_>>()
            };
            match index {
                0 => {
                    let combo = ui
                        .combo_box(root, "Статус", items(), Default::default(), field())
                        .unwrap();
                    ui.set_selected_keys(combo.container, &["1".into()])
                        .unwrap();
                    let date = ui
                        .date_edit(
                            root,
                            "Дата",
                            Some(DateValue::new(2026, 12, 19).unwrap()),
                            Default::default(),
                            field(),
                        )
                        .unwrap();
                    ui.time_edit(
                        root,
                        "Время",
                        Some(TimeValue::new(12, 30, 0).unwrap()),
                        Default::default(),
                        field(),
                    )
                    .unwrap();
                    ui.numeric_edit(
                        root,
                        "Цена",
                        Some(DecimalValue::new(1250, 0).unwrap()),
                        Default::default(),
                        field(),
                    )
                    .unwrap();
                    let clear = EditorButton {
                        label: "Очистить".into(),
                        icon: Some(IconSymbol::Close),
                        action: EditorButtonAction::Clear,
                    };
                    ui.button_edit(root, "Текст", "Договор", vec![clear], field())
                        .unwrap();
                    let disabled = ui
                        .date_edit(
                            root,
                            "Недоступно",
                            Some(DateValue::new(2026, 12, 25).unwrap()),
                            Default::default(),
                            field(),
                        )
                        .unwrap();
                    ui.set_enabled(disabled.container, false).unwrap();
                    ui.update(size).unwrap();
                    let b = ui.runtime.bounds(date.buttons[0]).unwrap();
                    ui.dispatch(InputEvent::PointerMoved {
                        position: Point::new(b.x + b.width * 0.5, b.y + b.height * 0.5),
                    })
                    .unwrap();
                }
                1 | 3 => {
                    let c = if index == 1 {
                        ui.combo_box(root, "Статус", items(), Default::default(), field())
                            .unwrap()
                    } else {
                        let rows = items()
                            .into_iter()
                            .zip(["Анна", "Алексей", "Ирина", "Владимир"])
                            .map(|(mut item, person)| {
                                item.columns.push(person.into());
                                item
                            })
                            .collect();
                        ui.lookup_box(
                            root,
                            "Исполнитель",
                            rows,
                            vec!["Статус".into(), "Исполнитель".into()],
                            field(),
                        )
                        .unwrap()
                    };
                    if index == 1 {
                        ui.set_selected_keys(c.container, &["1".into()]).unwrap();
                    }
                    ui.update(size).unwrap();
                    ui.open_editor_popup(c.container).unwrap();
                    ui.update(size).unwrap();
                    assert!(ui.popup_open());
                }
                2 => {
                    ui.commands_mut().register("save", "Сохранить");
                    ui.commands_mut().register_toggle("pin", "Закрепить", true);
                    assert!(
                        ui.commands_mut()
                            .set_menu_icon(&"save".into(), Some(IconSymbol::Save))
                    );
                    assert!(
                        ui.commands_mut()
                            .set_menu_icon(&"pin".into(), Some(IconSymbol::Pin))
                    );
                    let m = ui
                        .dropdown_button(
                            root,
                            "Действия",
                            &[
                                MenuEntry::Item(MenuItem::new("Сохранить", "save")),
                                MenuEntry::Item(MenuItem::new("Закрепить", "pin")),
                                MenuEntry::Separator,
                                MenuEntry::Submenu {
                                    label: "Отправить".into(),
                                    items: vec![MenuEntry::Item(MenuItem::new("Копия", "save"))],
                                    enabled: true,
                                },
                            ],
                            field(),
                        )
                        .unwrap();
                    ui.update(size).unwrap();
                    ui.expand_popup(m).unwrap();
                    ui.update(size).unwrap();
                    assert_eq!(ui.popup_depth(), 1);
                }
                _ => {
                    let list = ui
                        .list_box(
                            root,
                            "Статус",
                            items(),
                            Default::default(),
                            LayoutStyle {
                                height: Length::Px(160.),
                                ..field()
                            },
                        )
                        .unwrap();
                    ui.set_selected_keys(list.container, &["2".into()]).unwrap();
                    ui.update(size).unwrap();
                    ui.dispatch(InputEvent::PointerMoved {
                        position: Point::new(68., 58.),
                    })
                    .unwrap();
                }
            }
            ui.update(size).unwrap();
            let clip = Rect::new(x, y + 30., size.width, size.height);
            scene
                .append_view(ui.scene(), Point::new(clip.x, clip.y), clip)
                .unwrap();
        }
        for scale in [1., 1.25, 1.5, 1.75, 2.] {
            let frame = gpu
                .render(
                    &scene,
                    [(width * scale) as u32, (height * scale) as u32],
                    scale,
                )
                .unwrap();
            // Sample only empty areas, independent of the installed text face.
            let pixel = |x: f32, y: f32, dy: usize| {
                let ix = (x * scale) as usize;
                let iy = (y * scale) as usize - dy;
                let offset = (iy * frame.width() as usize + ix) * 4;
                let rgb: [u8; 3] = frame.pixels()[offset..offset + 3].try_into().unwrap();
                rgb
            };
            // The lookup header ends with one physical pixel, even at 125/175%.
            assert_eq!(pixel(610., 122., 2), pixel(610., 122., 0));
            assert_ne!(pixel(610., 122., 1), pixel(610., 122., 0));
            assert_eq!(
                pixel(216., 68., 0),
                pixel(224., 68., 0),
                "idle disclosure divider"
            );
            let idle = pixel(930., 336., 0);
            let hover = pixel(930., 368., 0);
            let selection = pixel(930., 400., 0);
            assert!(idle != hover && idle != selection && hover != selection);
            let accent = tokens.focus;
            for (byte, channel) in pixel(554., 400., 0)
                .into_iter()
                .zip([accent.r, accent.g, accent.b])
            {
                assert!(
                    byte.abs_diff((channel * 255.).round() as u8) <= 1,
                    "{name} {scale} selection mark"
                );
            }
            if let Some(dir) = std::env::var_os("UI_VISUAL_FRAME_DIR") {
                let file = format!("popups-{name}-{}.png", (scale * 100.) as u32);
                std::fs::write(
                    std::path::Path::new(&dir).join(file),
                    encode_bitmap_png(&frame).unwrap(),
                )
                .unwrap();
            }
        }
    }
}

#[test]
#[ignore = "requires a hardware GPU adapter"]
fn render_ribbon_visual_states() {
    use rust_desktop_ui_core::Rect;
    use rust_desktop_ui_images::encode_bitmap_png;
    use rust_desktop_ui_platform_winit::WindowChrome;
    use rust_desktop_ui_render_wgpu::OffscreenRenderer;
    use rust_desktop_ui_xaml::Theme as WindowTheme;
    let mut gpu = pollster::block_on(OffscreenRenderer::new()).unwrap();
    eprintln!("GPU {:?}", gpu.adapter_info());
    for (mode, variant) in [(WindowTheme::Light, "light"), (WindowTheme::Dark, "dark")] {
        let mut definition = crate::generated::window_definition();
        definition.theme = mode;
        let mut form = Form::new(definition, false).unwrap();
        for (width, name) in [(1040., "ribbon"), (490., "narrow"), (340., "collapsed")] {
            let size = Size::new(width, 720.);
            form.window_chrome_changed(WindowChrome {
                custom_title_bar: true,
                caption_buttons: Some(Rect::new(width - 138., 0., 138., 32.)),
                resize_border_top: 8.,
                maximized: false,
                focused: true,
            });
            for scale in [1., 1.25, 1.5, 1.75, 2.] {
                form.update(size, scale).unwrap();
                form.update(size, scale).unwrap();
                let bitmap = gpu
                    .render(
                        form.ui.scene(),
                        [
                            (width * scale).round() as u32,
                            (size.height * scale).round() as u32,
                        ],
                        scale,
                    )
                    .unwrap();
                let confirm = form
                    .ui
                    .runtime
                    .bounds(form.find_name("Confirm").unwrap())
                    .unwrap();
                let pin_id = form.find_name("Pin").unwrap();
                let pin = form.ui.runtime.bounds(pin_id).unwrap();
                let clip = form.ui.runtime.clip(pin_id).unwrap();
                assert!(
                    pin.x + pin.width <= clip.x + clip.width + 0.01
                        && pin.y + pin.height <= clip.y + clip.height + 0.01,
                    "clipped form button {pin:?} in {clip:?}"
                );
                if width < 490. {
                    assert!(pin.y >= confirm.y + confirm.height);
                } else {
                    assert!((pin.y - confirm.y).abs() <= 0.01);
                }
                let scene = form.ui.scene();
                let tab = scene.texts.iter().find(|t| t.text == "Главная").unwrap();
                let center = tab.bounds.x + tab.bounds.width * 0.5;
                let focus = form.ui.theme().tokens().focus;
                let line = scene
                    .rounded_rectangles
                    .iter()
                    .find(|r| {
                        r.color == focus
                            && r.bounds.x < center
                            && r.bounds.x + r.bounds.width > center
                            && r.bounds.y >= tab.bounds.y
                            && r.bounds.y < tab.bounds.y + 36.
                            && r.bounds.height <= 3.
                    })
                    .expect("active tab underline");
                let x = (center * scale) as u32;
                let y = ((line.bounds.y + line.bounds.height * 0.5) * scale) as u32;
                let pixel = ((y * bitmap.width() + x) * 4) as usize;
                let rgb = [focus.r, focus.g, focus.b].map(|c| (c * 255.).round() as u8);
                assert!(
                    bitmap.pixels()[pixel..pixel + 3]
                        .iter()
                        .zip(rgb)
                        .all(|(a, b)| a.abs_diff(b) <= 1),
                    "missing active tab at {width} {variant} {scale}x"
                );
                if width >= 490. {
                    let caption = |s: &str| {
                        scene
                            .texts
                            .iter()
                            .find(|t| t.text == s && t.bounds.y < 190. && t.wrap)
                            .unwrap_or_else(|| {
                                panic!("missing Large {s} at {width} {variant} {scale}x")
                            })
                    };
                    let plain = caption("Очистить");
                    for text in ["Подтвердить", "Действия"] {
                        let t = caption(text);
                        assert!((plain.bounds.y - t.bounds.y).abs() <= 0.5);
                        let axis = t.bounds.x + t.bounds.width * 0.5;
                        assert!(
                            scene.stroke_paths.iter().any(|p| p.segments.len() == 2
                                && (p.clip.x + p.clip.width * 0.5 - axis).abs() < 0.5
                                && p.clip.y >= t.bounds.y + t.bounds.height - 0.01
                                && p.clip.y <= t.bounds.y + t.bounds.height + 2.),
                            "missing centered disclosure for {text}"
                        );
                    }
                }
                if let Some(dir) = std::env::var_os("UI_VISUAL_FRAME_DIR") {
                    let file = format!("{name}-{variant}-{}.png", (scale * 100.) as u32);
                    std::fs::write(
                        std::path::Path::new(&dir).join(file),
                        encode_bitmap_png(&bitmap).unwrap(),
                    )
                    .unwrap();
                }
                if name == "ribbon" {
                    render_hover(
                        &mut gpu,
                        &mut form,
                        name,
                        variant,
                        size,
                        scale,
                        bitmap.pixels(),
                    );
                }
            }
        }
    }
}

/// Compare the same type sizes and weights at real device scales.
#[test]
#[ignore = "requires a hardware GPU adapter"]
fn render_typography_visual_states() {
    use rust_desktop_ui_controls::Theme;
    use rust_desktop_ui_core::{Rect, Scene, TextAlign, TextRun};
    use rust_desktop_ui_images::encode_bitmap_png;
    use rust_desktop_ui_render_wgpu::OffscreenRenderer;

    let mut gpu = pollster::block_on(OffscreenRenderer::new()).unwrap();
    let (width, height) = (688., 256.);
    for (theme, name) in [(Theme::FluentLight, "light"), (Theme::FluentDark, "dark")] {
        let t = theme.tokens();
        let mut scene = Scene::default();
        scene.fill(Rect::new(0., 0., width, height), t.surface);
        let sizes = [12., 13., 14., 16., 18., 20., 24.];
        for (row, size) in sizes.into_iter().enumerate() {
            let y = 12. + row as f32 * 33.;
            for (x, w, text, font_size, weight, color) in [
                (16., 56., format!("{size} DIP"), 12., 400, t.muted),
                (80., 216., "Рабочая запись".into(), size, 400, t.text),
                (304., 196., "Согласовано".into(), size, 600, t.text),
                (508., 164., "12 345,67 ₽".into(), size, 400, t.text),
            ] {
                let bounds = Rect::new(x, y, w, 33.);
                scene.text(TextRun {
                    bounds,
                    clip: bounds,
                    text,
                    font_size,
                    weight,
                    align: TextAlign::Start,
                    color,
                    wrap: false,
                    sensitive: false,
                });
            }
        }
        for scale in [1., 1.25, 1.5, 1.75, 2.] {
            let bitmap = gpu
                .render(
                    &scene,
                    [(width * scale) as u32, (height * scale) as u32],
                    scale,
                )
                .unwrap();
            let bg = &bitmap.pixels()[..3];
            for row in 0..sizes.len() {
                let top = ((12. + row as f32 * 33.) * scale).ceil() as usize;
                let bottom = ((45. + row as f32 * 33.) * scale).floor() as usize;
                for (left, right) in [(16., 72.), (80., 296.), (304., 500.), (508., 672.)] {
                    let mut ink = 0;
                    for y in top..bottom {
                        for x in (left * scale).ceil() as usize..(right * scale).floor() as usize {
                            let p = (y * bitmap.width() as usize + x) * 4;
                            ink += usize::from(bitmap.pixels()[p..p + 3] != *bg);
                        }
                    }
                    assert!(ink > 30, "{name} {scale} row {row} column {left}");
                }
            }
            if let Some(dir) = std::env::var_os("UI_VISUAL_FRAME_DIR") {
                let file = format!("type-{name}-{}.png", (scale * 100.) as u32);
                std::fs::write(
                    std::path::Path::new(&dir).join(file),
                    encode_bitmap_png(&bitmap).unwrap(),
                )
                .unwrap();
            }
        }
    }
}

/// Exercise the public Icon control at the sizes used by compact actions,
/// menu rows and the ribbon. No window, icon font or external image assets.
#[test]
#[ignore = "requires a hardware GPU adapter"]
fn render_icon_visual_states() {
    use rust_desktop_ui_controls::{Controls, IconSymbol::*, Theme};
    use rust_desktop_ui_core::{LayoutStyle, Length, Point, Rect, Scene, TextAlign, TextRun};
    use rust_desktop_ui_images::encode_bitmap_png;
    use rust_desktop_ui_render_wgpu::OffscreenRenderer;

    let mut gpu = pollster::block_on(OffscreenRenderer::new()).unwrap();
    let symbols = [
        Save,
        FolderOpen,
        Copy,
        Edit,
        Eraser,
        Pin,
        Check,
        Sun,
        Moon,
        Calendar,
        Clock,
        Calculator,
        Search,
        Filter,
        Lock,
        Eye,
        Backspace,
        MoreHorizontal,
        GroupedList,
        FlatList,
        Add,
        Remove,
        Close,
        ChevronLeft,
        ChevronRight,
        ChevronUp,
        ChevronDown,
    ];
    let (width, height) = (960., 512.);
    for (theme, name) in [(Theme::FluentLight, "light"), (Theme::FluentDark, "dark")] {
        let tokens = theme.tokens();
        let mut scene = Scene::default();
        scene.fill(Rect::new(0., 0., width, height), tokens.canvas);
        let mut samples = Vec::new();
        for (i, symbol) in symbols.into_iter().enumerate() {
            let x = 8. + (i / 9) as f32 * 316.;
            let y = 44. + (i % 9) as f32 * 50.;
            scene.fill(Rect::new(x, y + 49., 312., 1.), tokens.surface);
            let mut label = |text: String, bounds: Rect, align, color| {
                scene.text(TextRun {
                    bounds,
                    clip: bounds,
                    text,
                    font_size: 13.,
                    weight: 400,
                    align,
                    color,
                    wrap: false,
                    sensitive: false,
                });
            };
            label(
                format!("{symbol:?}"),
                Rect::new(x + 12., y + 14., 110., 20.),
                TextAlign::Start,
                tokens.text,
            );
            if i % 9 == 0 {
                for (col, size) in [12, 16, 24, 32].into_iter().enumerate() {
                    label(
                        size.to_string(),
                        Rect::new(x + 120. + col as f32 * 48., 14., 48., 20.),
                        TextAlign::Center,
                        tokens.muted,
                    );
                }
            }
            for (col, size) in [12., 16., 24., 32.].into_iter().enumerate() {
                let mut ui = Controls::new(theme).unwrap();
                let id = ui
                    .icon(
                        ui.root(),
                        symbol,
                        LayoutStyle {
                            width: Length::Px(size),
                            height: Length::Px(size),
                            ..Default::default()
                        },
                    )
                    .unwrap();
                ui.update(Size::new(48., 48.)).unwrap();
                let b = ui.runtime.bounds(id).unwrap();
                assert_eq!((b.width, b.height), (size, size));
                let left = x + 144. + col as f32 * 48. - size * 0.5;
                let top = y + 24. - size * 0.5;
                let cell = Rect::new(left, top, size, size);
                samples.push((symbol, cell));
                scene
                    .append_view(ui.scene(), Point::new(left - b.x, top - b.y), cell)
                    .unwrap();
            }
        }
        for scale in [1., 1.25, 1.5, 1.75, 2.] {
            let bitmap = gpu
                .render(
                    &scene,
                    [(width * scale) as u32, (height * scale) as u32],
                    scale,
                )
                .unwrap();
            for &(symbol, b) in &samples {
                let pixel = |x: u32, y: u32| {
                    let i = ((y * bitmap.width() + x) * 4) as usize;
                    &bitmap.pixels()[i..i + 3]
                };
                let x = (b.x * scale) as u32;
                let y = (b.y * scale) as u32;
                let side = (b.width * scale) as u32;
                let bg = pixel(x - 2, y);
                let covered = (y..y + side).any(|row| {
                    (x..x + side).any(|col| {
                        pixel(col, row)
                            .iter()
                            .zip(bg)
                            .any(|(a, b)| a.abs_diff(*b) > 32)
                    })
                });
                assert!(covered, "{name} {symbol:?} {side}px");
                let tinted = (y..y + side).any(|row| {
                    (x..x + side).any(|col| {
                        let rgb = pixel(col, row);
                        rgb.iter().max().unwrap() - rgb.iter().min().unwrap() > 24
                    })
                });
                let neutral = matches!(
                    symbol,
                    Add | Remove
                        | Close
                        | ChevronLeft
                        | ChevronRight
                        | ChevronDown
                        | ChevronUp
                        | MoreHorizontal
                );
                assert_eq!(tinted, !neutral, "{name} {symbol:?} {side}px");
            }
            if let Some(dir) = std::env::var_os("UI_VISUAL_FRAME_DIR") {
                let file = format!("icons-{name}-{}.png", (scale * 100.) as u32);
                std::fs::write(
                    std::path::Path::new(&dir).join(file),
                    encode_bitmap_png(&bitmap).unwrap(),
                )
                .unwrap();
            }
        }
    }
}

/// Capture the same animation time at every DPI, independent of GPU latency.
#[test]
#[ignore = "requires a hardware GPU adapter"]
fn render_motion_visual_states() {
    use rust_desktop_ui_controls::{
        ButtonIcon, Controls, GroupTab, IconSymbol, MenuEntry, MenuItem, Theme,
    };
    use rust_desktop_ui_core::{
        InputEvent, LayoutStyle, Length, Modifiers, Mutation, Point, PointerButton, Rect, Scene,
        TextAlign, TextRun,
    };
    use rust_desktop_ui_images::encode_bitmap_png;
    use rust_desktop_ui_render_wgpu::OffscreenRenderer;
    use std::time::{Duration, Instant};

    let mut gpu = pollster::block_on(OffscreenRenderer::new()).unwrap();
    eprintln!("GPU {:?}", gpu.adapter_info());
    let (width, height) = (832., 264.);
    let field = || LayoutStyle {
        width: Length::Px(216.),
        height: Length::Px(36.),
        ..Default::default()
    };
    for (theme, name) in [(Theme::FluentLight, "light"), (Theme::FluentDark, "dark")] {
        let tokens = theme.tokens();
        let zero = Instant::now() + Duration::from_secs(60);
        let mut views = Vec::new();
        for index in 0..6 {
            let mut ui = Controls::new(theme).unwrap();
            ui.set_visual_transitions(true);
            let root = ui.root();
            let (x, y, size) = match index {
                4 => (256., 40., Size::new(304., 212.)),
                5 => (576., 40., Size::new(244., 212.)),
                _ => (12., 40. + index as f32 * 52., Size::new(232., 52.)),
            };
            let start = |ui: &mut Controls| {
                ui.update(size).unwrap();
                ui.tick(zero).unwrap();
            };
            match index {
                0 | 1 => {
                    let (label, icon) = if index == 0 {
                        ("Наведение", IconSymbol::Pin)
                    } else {
                        ("Нажатие", IconSymbol::Save)
                    };
                    let id = ui.button(root, label, None, field()).unwrap();
                    ui.set_button_icon(id, Some(ButtonIcon::new(icon))).unwrap();
                    start(&mut ui);
                    let position = Point::new(32., 26.);
                    ui.dispatch(InputEvent::PointerMoved { position }).unwrap();
                    if index == 1 {
                        ui.dispatch(InputEvent::PointerDown {
                            position,
                            button: PointerButton::Primary,
                            modifiers: Modifiers::default(),
                        })
                        .unwrap();
                    }
                }
                2 => {
                    let id = ui
                        .edit_box(root, "Автор", "Анна Смирнова", field())
                        .unwrap();
                    start(&mut ui);
                    ui.runtime.apply(Mutation::Focus(Some(id))).unwrap();
                }
                3 => {
                    let id = ui.switch(root, "Уведомления", false, field()).unwrap();
                    start(&mut ui);
                    ui.set_checked(id, true).unwrap();
                }
                4 => {
                    let tabs = ui
                        .tabbed_group(
                            root,
                            vec![
                                GroupTab::new("Общее"),
                                GroupTab::new("Вид"),
                                GroupTab::new("Печать"),
                            ],
                            0,
                            LayoutStyle {
                                width: Length::Px(288.),
                                height: Length::Px(192.),
                                ..Default::default()
                            },
                        )
                        .unwrap();
                    ui.label(tabs.contents[2], "Параметры страницы", field())
                        .unwrap();
                    ui.checkbox(tabs.contents[2], "Печатать фон", true, field())
                        .unwrap();
                    ui.checkbox(tabs.contents[2], "Номера страниц", false, field())
                        .unwrap();
                    start(&mut ui);
                    ui.select_tab(tabs.container, 2).unwrap();
                    assert_eq!(ui.selected_tab(tabs.container), Some(2));
                }
                _ => {
                    ui.commands_mut().register("save", "Сохранить");
                    ui.commands_mut().register_toggle("pin", "Закрепить", true);
                    ui.commands_mut()
                        .set_menu_icon(&"save".into(), Some(IconSymbol::Save));
                    ui.commands_mut()
                        .set_menu_icon(&"pin".into(), Some(IconSymbol::Pin));
                    let m = ui
                        .dropdown_button(
                            root,
                            "Действия",
                            &[
                                MenuEntry::Item(MenuItem::new("Сохранить", "save")),
                                MenuEntry::Item(MenuItem::new("Закрепить", "pin")),
                                MenuEntry::Separator,
                                MenuEntry::Submenu {
                                    label: "Отправить".into(),
                                    items: vec![MenuEntry::Item(MenuItem::new("Копия", "save"))],
                                    enabled: true,
                                },
                            ],
                            field(),
                        )
                        .unwrap();
                    start(&mut ui);
                    ui.expand_popup(m).unwrap();
                    assert_eq!(ui.popup_depth(), 1);
                }
            }
            ui.update(size).unwrap();
            views.push((x, y, size, ui));
        }
        let mut last_width = [0; 5];
        for ms in (0..=160).step_by(16) {
            let mut scene = Scene::default();
            scene.fill(Rect::new(0., 0., width, height), tokens.canvas);
            for (x, label) in [
                (20., "Кнопки и редакторы"),
                (264., "Переключение вкладок"),
                (584., "Раскрытие меню"),
            ] {
                let header = Rect::new(x, 18., 232., 24.);
                scene.text(TextRun {
                    bounds: header,
                    clip: header,
                    text: label.into(),
                    font_size: 14.,
                    weight: 600,
                    align: TextAlign::Start,
                    color: tokens.text,
                    wrap: false,
                    sensitive: false,
                });
            }
            for (x, y, size, ui) in &mut views {
                ui.tick(zero + Duration::from_millis(ms)).unwrap();
                ui.update(*size).unwrap();
                scene
                    .append_view(
                        ui.scene(),
                        Point::new(*x, *y),
                        Rect::new(*x, *y, size.width, size.height),
                    )
                    .unwrap();
            }
            for (i, scale) in [1., 1.25, 1.5, 1.75, 2.].into_iter().enumerate() {
                let bitmap = gpu
                    .render(
                        &scene,
                        [(width * scale) as u32, (height * scale) as u32],
                        scale,
                    )
                    .unwrap();
                if let Some(dir) = std::env::var_os("UI_VISUAL_FRAME_DIR") {
                    std::fs::write(
                        std::path::Path::new(&dir)
                            .join(format!("motion-{name}-{}-{ms}.png", (scale * 100.) as u32)),
                        encode_bitmap_png(&bitmap).unwrap(),
                    )
                    .unwrap();
                }
                // The focused editor grows an accent from its center.
                let y = (188. * scale) as u32 - 1;
                let count = ((20. * scale) as u32..(236. * scale) as u32)
                    .filter(|x| {
                        let offset = ((y * bitmap.width() + x) * 4) as usize;
                        bitmap.pixels()[offset..offset + 3]
                            .iter()
                            .zip([tokens.focus.r, tokens.focus.g, tokens.focus.b])
                            .all(|(byte, channel)| {
                                byte.abs_diff((channel * 255.).round() as u8) <= 1
                            })
                    })
                    .count();
                assert!(count >= last_width[i], "{name} {scale} at {ms}ms");
                if ms == 0 {
                    assert!(
                        (30. ..60.).contains(&(count as f32 / scale)),
                        "{name} {scale} focus {count}"
                    );
                }
                if ms >= 128 {
                    assert!(count as f32 / scale > 200.);
                }
                last_width[i] = count;
            }
        }
    }
}

/// Exercise ordinary XAML containers through the same retained view as the demo.
#[test]
#[ignore = "requires a hardware GPU adapter"]
fn render_depth_visual_states() {
    use rust_desktop_ui_images::encode_bitmap_png;
    use rust_desktop_ui_render_wgpu::OffscreenRenderer;
    use rust_desktop_ui_xaml::{Theme as WindowTheme, parse};

    let mut gpu = pollster::block_on(OffscreenRenderer::new()).unwrap();
    eprintln!("GPU {:?}", gpu.adapter_info());
    let definition = parse(r#"
    <Window xmlns="urn:rust-ui-engine:ui" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
            Width="864" Height="432" Padding="16">
      <Grid Spacing="4">
        <Grid.ColumnDefinitions>
          <ColumnDefinition Width="*"/><ColumnDefinition Width="*"/>
        </Grid.ColumnDefinitions>
        <GroupBox x:Name="Document" Header="Свойства документа" HeaderIcon="Edit" Padding="16" Margin="8">
          <StackPanel Spacing="12">
            <TextBlock Text="Название" FontWeight="SemiBold"/>
            <TextBox x:Name="Title" Text="Годовой отчёт"/>
            <TabbedGroup x:Name="Pages" Height="164">
              <GroupTab Header="Сведения">
                <StackPanel Spacing="8">
                  <TextBlock Text="Автор документа" TextTone="Secondary"/>
                  <TextBox x:Name="Author" Text="Анна Смирнова"/>
                </StackPanel>
              </GroupTab>
              <GroupTab Header="Версии"/>
              <GroupTab Header="Доступ"/>
            </TabbedGroup>
            <CheckBox Content="Сохранять историю версий" IsChecked="True"/>
          </StackPanel>
        </GroupBox>
        <StackPanel Grid.Column="1" Spacing="16" Padding="8">
          <GroupBox x:Name="Project" Header="Рабочий проект" HeaderIcon="FolderOpen" HeaderStyle="Accent" Padding="16">
            <StackPanel Spacing="12">
              <TextBox Text="Бюджет и планирование"/>
              <StackPanel x:Name="Settings" Surface="Card" Padding="12" Spacing="8">
                <TextBlock Text="Уведомления" FontWeight="SemiBold"/>
                <CheckBox Content="При изменении документа" IsChecked="True"/>
              </StackPanel>
            </StackPanel>
          </GroupBox>
          <Expander x:Name="Security" Header="Доступ к документу" HeaderIcon="Lock" IsExpanded="True" Padding="16">
            <StackPanel Spacing="8">
              <TextBlock Text="Права участников проекта" TextTone="Secondary"/>
              <CheckBox Content="Разрешить редактирование"/>
            </StackPanel>
          </Expander>
        </StackPanel>
      </Grid>
    </Window>"#).unwrap();
    for (mode, name) in [(WindowTheme::Light, "light"), (WindowTheme::Dark, "dark")] {
        for gallery in [false, true] {
            let (mut window, model, size, label) = if gallery {
                (
                    crate::generated_groups::window_definition(),
                    Some(crate::forms_model::model().unwrap()),
                    Size::new(1200., 880.),
                    "groups",
                )
            } else {
                (definition.clone(), None, Size::new(864., 432.), "depth")
            };
            window.theme = mode;
            let mut form = Form::new_with_model(window, false, model).unwrap();
            for scale in [1., 1.25, 1.5, 1.75, 2.] {
                form.update(size, scale).unwrap();
                form.update(size, scale).unwrap();
                let bitmap = gpu
                    .render(
                        form.ui.scene(),
                        [(size.width * scale) as u32, (size.height * scale) as u32],
                        scale,
                    )
                    .unwrap();
                if let Some(dir) = std::env::var_os("UI_VISUAL_FRAME_DIR") {
                    let file = format!("{label}-{name}-{}.png", (scale * 100.) as u32);
                    std::fs::write(
                        std::path::Path::new(&dir).join(file),
                        encode_bitmap_png(&bitmap).unwrap(),
                    )
                    .unwrap();
                }
                let bounds = |key: &str| {
                    form.ui
                        .runtime
                        .bounds(form.find_name(key).unwrap())
                        .unwrap()
                };
                if gallery {
                    let panel = bounds("DocumentTabs");
                    let view = bounds("GroupViewport");
                    let inner = bounds("PageDetails");
                    // The last 10 DIP belong to the overlay scroll track.
                    assert!(panel.x + panel.width + 10. < view.x + view.width);
                    assert!(inner.x > panel.x && inner.x + inner.width < panel.x + panel.width);
                    assert!(inner.y + inner.height < panel.y + panel.height);
                } else {
                    let sample = |x: f32, y: f32| -> [u8; 3] {
                        let offset = (((y * scale) as u32 * bitmap.width() + (x * scale) as u32)
                            * 4) as usize;
                        bitmap.pixels()[offset..offset + 3].try_into().unwrap()
                    };
                    let outer = bounds("Document");
                    let tabs = bounds("Pages");
                    let details = bounds("Settings");
                    let project = bounds("Project");
                    let canvas = sample(10., 100.);
                    let face = sample(outer.x + 8., outer.y + 76.);
                    let heading = sample(outer.x + outer.width - 36., outer.y + 24.);
                    let inner = sample(tabs.x + tabs.width - 36., tabs.y + tabs.height - 14.);
                    // Check each layer well away from text and rounded corners.
                    assert_ne!(heading, face);
                    assert_ne!(inner, face);
                    assert_eq!(
                        inner,
                        sample(details.x + details.width - 36., details.y + 20.)
                    );
                    assert_ne!(
                        sample(project.x + project.width - 36., project.y + 24.),
                        heading
                    );
                    assert_eq!(face, sample(tabs.x + 48., tabs.y + tabs.height + 2.));
                    let shadow = sample(outer.x - 2., outer.y + 76.);
                    assert!(shadow[0] < canvas[0], "{name} {scale} {shadow:?}");
                    assert_eq!(sample(outer.x - 12., outer.y + 76.), canvas);
                }
                if !gallery && scale == 1. {
                    for key in [
                        "Document", "Title", "Pages", "Author", "Project", "Settings", "Security",
                    ] {
                        let id = form.find_name(key).unwrap();
                        let b = form.ui.runtime.bounds(id).unwrap();
                        eprintln!("{key} {b:?}");
                        assert!(b.width > 0. && b.height > 0. && b.y + b.height <= size.height);
                    }
                }
            }
        }
    }
}

/// Real compiled forms at each density, independent of the desktop DPI.
#[test]
#[ignore = "requires a hardware GPU adapter"]
fn render_density_visual_states() {
    use rust_desktop_ui_images::encode_bitmap_png;
    use rust_desktop_ui_render_wgpu::OffscreenRenderer;
    use rust_desktop_ui_xaml::{Theme as WindowTheme, ThemeDensity};
    let mut gpu = pollster::block_on(OffscreenRenderer::new()).unwrap();
    eprintln!("GPU {:?}", gpu.adapter_info());
    for (mode, name) in [(WindowTheme::Light, "light"), (WindowTheme::Dark, "dark")] {
        for (density, label) in [
            (ThemeDensity::Compact, "compact"),
            (ThemeDensity::Comfortable, "comfortable"),
            (ThemeDensity::Touch, "touch"),
        ] {
            for gallery in [false, true] {
                let (mut window, size, kind) = if gallery {
                    (
                        crate::generated_groups::window_definition(),
                        Size::new(1200., 880.),
                        "panels",
                    )
                } else {
                    (
                        crate::generated_editors::window_definition(),
                        Size::new(1060., 800.),
                        "editors",
                    )
                };
                window.theme = mode;
                window.density = density;
                let mut form =
                    Form::new_with_model(window, false, Some(crate::forms_model::model().unwrap()))
                        .unwrap();
                for scale in [1., 1.25, 1.5, 1.75, 2.] {
                    form.update(size, scale).unwrap();
                    form.update(size, scale).unwrap();
                    let bitmap = gpu
                        .render(
                            form.ui.scene(),
                            [(size.width * scale) as u32, (size.height * scale) as u32],
                            scale,
                        )
                        .unwrap();
                    if let Some(dir) = std::env::var_os("UI_VISUAL_FRAME_DIR") {
                        let file = format!("{kind}-{label}-{name}-{}.png", (scale * 100.) as u32);
                        std::fs::write(
                            std::path::Path::new(&dir).join(file),
                            encode_bitmap_png(&bitmap).unwrap(),
                        )
                        .unwrap();
                    }
                    let bounds = |key: &str| {
                        form.ui
                            .runtime
                            .bounds(form.find_name(key).unwrap())
                            .unwrap()
                    };
                    let (field, row, header) = match density {
                        ThemeDensity::Compact => (28., 24., 36.),
                        ThemeDensity::Comfortable => (36., 32., 48.),
                        ThemeDensity::Touch => (44., 40., 56.),
                    };
                    if gallery {
                        let editor = bounds("TabReferenceEditor");
                        let page = bounds("PageDetails");
                        assert_eq!(editor.height, field);
                        assert_eq!(page.y - bounds("DocumentTabs").y, header + 16.);
                        assert!(editor.y + editor.height < page.y + page.height);
                    } else {
                        let title = bounds("TitleEditor");
                        let team = bounds("TeamList");
                        let viewport = bounds("EditorsViewport");
                        assert_eq!(team.y, title.y);
                        assert_eq!(team.height, 4. * row + 8.);
                        assert_eq!(bounds("Tags").height, 3. * row + 8.);
                        assert_eq!(bounds("Quantity").y, bounds("StartTime").y);
                        for key in [
                            "TitleEditor",
                            "PersonCombo",
                            "PersonLookup",
                            "ReferenceEditor",
                            "Quantity",
                            "StartTime",
                            "DueDate",
                            "Note",
                        ] {
                            let rect = bounds(key);
                            assert_eq!(rect.height, field, "{key} {label}");
                            assert!(
                                rect.y + rect.height <= viewport.y + viewport.height,
                                "{key} {label}"
                            );
                        }
                        for (label, field) in [
                            ("Название", title),
                            ("Команда", team),
                            ("Количество", bounds("Quantity")),
                            ("Время", bounds("StartTime")),
                        ] {
                            let caption = form
                                .ui
                                .scene()
                                .texts
                                .iter()
                                .find(|r| r.text == label)
                                .unwrap();
                            assert_eq!(caption.bounds.x, field.x);
                            assert!(caption.bounds.y + caption.bounds.height <= field.y);
                        }
                        let x = (title.x * scale).round() as u32;
                        let y = ((title.y + title.height * 0.5) * scale) as u32;
                        let pixel = |x: u32| {
                            let index = ((y * bitmap.width() + x) * 4) as usize;
                            &bitmap.pixels()[index..index + 3]
                        };
                        assert_ne!(pixel(x), pixel(x + 5), "{name} {label} {scale}");
                    }
                    if scale == 1. && name == "light" {
                        let keys: &[&str] = if gallery {
                            &[
                                "PrimaryGroup",
                                "DocumentTabs",
                                "PageDetails",
                                "TabReferenceEditor",
                            ]
                        } else {
                            &[
                                "TeamList",
                                "PersonCombo",
                                "PersonLookup",
                                "Tags",
                                "TitleEditor",
                                "ReferenceEditor",
                                "Quantity",
                                "StartTime",
                                "DueDate",
                                "Note",
                            ]
                        };
                        for key in keys {
                            eprintln!("{kind}-{label} {key} {:?}", bounds(key));
                        }
                    }
                }
            }
        }
    }
}

/// Exercise real hit testing without a native window, cursor or timer.
pub(crate) fn render_hover(
    gpu: &mut rust_desktop_ui_render_wgpu::OffscreenRenderer,
    form: &mut Form,
    name: &str,
    variant: &str,
    size: Size,
    scale: f32,
    idle: &[u8],
) {
    use rust_desktop_ui_core::{InputEvent, Point};
    use rust_desktop_ui_images::encode_bitmap_png;
    let transitions = form.ui.visual_transitions();
    form.ui.set_visual_transitions(false);
    let pin = "Pin".into();
    let caption = match name {
        "grid" => "Док-станция",
        "inspector" => "Автор",
        "ribbon" => {
            assert!(form.ui.commands_mut().activate(&pin));
            "Подтвердить"
        }
        _ => unreachable!(),
    };
    let target = form
        .ui
        .scene()
        .texts
        .iter()
        .find(|t| t.text == caption && (name != "ribbon" || t.wrap))
        .unwrap_or_else(|| panic!("missing {caption}"))
        .bounds;
    let position = Point::new(target.x + 4., target.y + target.height * 0.5);
    form.ui
        .dispatch(InputEvent::PointerMoved { position })
        .unwrap();
    form.update(size, scale).unwrap();
    let bitmap = gpu
        .render(
            form.ui.scene(),
            [
                (size.width * scale).round() as u32,
                (size.height * scale).round() as u32,
            ],
            scale,
        )
        .unwrap();
    // Sample open space away from text, glyphs and rules in each fixture.
    let sample = |pixels: &[u8], (x, y): (f32, f32)| -> [u8; 3] {
        let i = (((y * scale).round() as u32 * bitmap.width() + (x * scale).round() as u32) * 4)
            as usize;
        pixels[i..i + 3].try_into().unwrap()
    };
    let (hot, selected) = match name {
        "grid" => ((543., 235.), (543., 217.)),
        "inspector" => ((170., 120.), (130., 95.)),
        "ribbon" => ((83., 115.), (305., 116.)),
        _ => unreachable!(),
    };
    let pixels = bitmap.pixels();
    assert_ne!(
        sample(pixels, hot),
        sample(idle, hot),
        "{name} {variant} {scale} hover"
    );
    assert_ne!(sample(pixels, hot), sample(pixels, selected));
    if name == "ribbon" {
        assert_ne!(sample(pixels, selected), sample(idle, selected));
        assert_eq!(sample(pixels, selected), sample(pixels, (55., 23.)));
    } else {
        assert_eq!(sample(pixels, selected), sample(idle, selected));
        if name == "inspector" {
            assert_eq!(sample(pixels, hot), sample(pixels, (460., 120.)));
        }
    }
    if let Some(dir) = std::env::var_os("UI_VISUAL_FRAME_DIR") {
        let file = format!("{name}-hover-{variant}-{}.png", (scale * 100.) as u32);
        std::fs::write(
            std::path::Path::new(&dir).join(file),
            encode_bitmap_png(&bitmap).unwrap(),
        )
        .unwrap();
    }
    form.ui.dispatch(InputEvent::PointerLeft).unwrap();
    if name == "ribbon" {
        assert!(form.ui.commands_mut().activate(&pin));
    }
    form.update(size, scale).unwrap();
    form.ui.set_visual_transitions(transitions);
}

/// Exercise popup rendering and hit targets on a GPU texture, without a window.
#[test]
#[ignore = "requires a hardware GPU adapter"]
fn render_editor_flyouts() {
    use rust_desktop_ui_controls::{Controls, DateValue, SelectionItem, Theme};
    use rust_desktop_ui_core::{InputEvent, LayoutStyle, Length, Point, Srgba8};
    use rust_desktop_ui_images::encode_bitmap_png;
    use rust_desktop_ui_platform_winit::PlatformEvent;
    use rust_desktop_ui_render_wgpu::OffscreenRenderer;
    use rust_desktop_ui_xaml::Theme as WindowTheme;
    let mut gpu = pollster::block_on(OffscreenRenderer::new()).unwrap();
    eprintln!("GPU {:?}", gpu.adapter_info());
    for (theme, name, mode) in [
        (Theme::FluentLight, "light", WindowTheme::Light),
        (Theme::FluentDark, "dark", WindowTheme::Dark),
    ] {
        let mut capture = |ui: &Controls, size: Size, state: &str| {
            for scale in [1., 1.25, 1.5, 1.75, 2.] {
                let frame = gpu
                    .render(
                        ui.scene(),
                        [
                            (size.width * scale).round() as u32,
                            (size.height * scale).round() as u32,
                        ],
                        scale,
                    )
                    .unwrap();
                // Sample a region inside each mark, away from neighboring
                // text and borders. Allow antialiasing at fractional scales.
                let accent = theme.tokens().focus;
                let rgb = [accent.r, accent.g, accent.b].map(|v| (v * 255.).round() as u8);
                let (x, y, ink) = match state {
                    "combo" => (263., 100., rgb),
                    "lookup" => (433., 132., rgb),
                    "calendar" => (256., 209., rgb),
                    "palette" => (461., 359., [0; 3]),
                    _ => unreachable!(),
                };
                let mut hits = 0;
                for line in ((y - 6.) * scale).round() as usize..((y + 6.) * scale).round() as usize
                {
                    for col in
                        ((x - 7.) * scale).round() as usize..((x + 7.) * scale).round() as usize
                    {
                        let offset = (line * frame.width() as usize + col) * 4;
                        if frame.pixels()[offset..offset + 3]
                            .iter()
                            .zip(ink)
                            .all(|(a, b)| a.abs_diff(b) < 36)
                        {
                            hits += 1;
                        }
                    }
                }
                assert!(hits >= 5, "{state} {name} {scale}: missing selection mark");
                if let Some(dir) = std::env::var_os("UI_VISUAL_FRAME_DIR") {
                    let file = format!("{state}-{name}-{}.png", (scale * 100.) as u32);
                    std::fs::write(
                        std::path::Path::new(&dir).join(file),
                        encode_bitmap_png(&frame).unwrap(),
                    )
                    .unwrap();
                }
            }
        };
        for (state, width, height, hover) in [
            ("combo", 310., 254., "Договор"),
            ("lookup", 480., 286., "Анна"),
            ("calendar", 380., 394., "21"),
        ] {
            let size = Size::new(width, height);
            let mut ui = Controls::new(theme).unwrap();
            ui.set_visual_transitions(false);
            ui.dispatch(InputEvent::WindowFocused(true)).unwrap();
            let root = ui.root();
            let style = LayoutStyle {
                width: Length::Px(width - 32.),
                height: Length::Px(36.),
                ..Default::default()
            };
            let items = || {
                [
                    "Договор",
                    "Счёт на оплату",
                    "Заявка на поставку",
                    "Акт приёмки",
                    "Архив",
                ]
                .into_iter()
                .enumerate()
                .map(|(i, title)| {
                    let mut row = SelectionItem::new(i.to_string(), title);
                    row.enabled = i != 4;
                    if state == "lookup" {
                        row.columns
                            .push(["Анна", "Алексей", "Ирина", "Елена", "Виктор"][i].into());
                    }
                    row
                })
                .collect()
            };
            let parts = match state {
                "calendar" => ui
                    .date_edit(
                        root,
                        "Дата",
                        Some(DateValue::new(2026, 12, 19).unwrap()),
                        Default::default(),
                        style,
                    )
                    .unwrap(),
                "combo" => ui
                    .combo_box(root, "Документ", items(), Default::default(), style)
                    .unwrap(),
                _ => ui
                    .lookup_box(
                        root,
                        "Документ",
                        items(),
                        vec!["Документ".into(), "Исполнитель".into()],
                        style,
                    )
                    .unwrap(),
            };
            if state != "calendar" {
                ui.set_selected_keys(parts.container, &["1".into()])
                    .unwrap();
            }
            ui.update(size).unwrap();
            ui.open_editor_popup(parts.container).unwrap();
            ui.update(size).unwrap();
            ui.update(size).unwrap();
            let run = ui.scene().texts.iter().find(|r| r.text == hover).unwrap();
            let position = Point::new(run.bounds.x + 8., run.bounds.y + 7.);
            ui.dispatch(InputEvent::PointerMoved { position }).unwrap();
            ui.update(size).unwrap();
            assert!(ui.popup_open());
            capture(&ui, size, state);
        }
        let mut definition = crate::generated_property_editors::window_definition();
        definition.theme = mode;
        let size = Size::new(660., 542.);
        let mut form = Form::new(definition, false).unwrap();
        form.ui.set_visual_transitions(false);
        form.event(PlatformEvent::Input(InputEvent::WindowFocused(true)))
            .unwrap();
        form.update(size, 1.).unwrap();
        form.update(size, 1.).unwrap();
        let pg = form.view.property_grids.values_mut().next().unwrap();
        let id = pg.property("accent").unwrap();
        pg.begin_edit(&mut form.ui, "accent").unwrap();
        form.update(size, 1.).unwrap();
        form.ui.open_color_popup(id).unwrap();
        form.ui
            .set_color_draft(id, Srgba8::rgb(35, 131, 194))
            .unwrap();
        form.update(size, 1.).unwrap();
        form.update(size, 1.).unwrap();
        let button = form.ui.color_popup(id).unwrap().palette[9];
        let b = form.ui.runtime.bounds(button).unwrap();
        let position = Point::new(b.x + b.width * 0.5, b.y + b.height * 0.5);
        assert_eq!(form.ui.runtime.hit_test(position), Some(button));
        form.event(PlatformEvent::Input(InputEvent::PointerMoved { position }))
            .unwrap();
        form.update(size, 1.).unwrap();
        assert!(form.ui.color_popup_is_open(id));
        capture(&form.ui, size, "palette");
    }
}

#[test]
#[ignore = "requires a hardware GPU adapter"]
fn render_navigation_visual_states() {
    use rust_desktop_ui_controls::{
        Controls, GroupTab, IconSymbol, NavigationModel, NavigationPage, NavigationSection,
        NavigationSettings, NavigationView, SplitterSettings, Theme, TreeSourceHandle,
    };
    use rust_desktop_ui_core::{InputEvent, Key, LayoutStyle, Length, Point, PointerButton};
    use rust_desktop_ui_render_wgpu::OffscreenRenderer;
    use rust_desktop_ui_treegrid::{ColumnId, IndexedTreeSource, RowKey, TreeNode};
    let mut gpu = pollster::block_on(OffscreenRenderer::new()).unwrap();
    eprintln!("GPU {:?}", gpu.adapter_info());
    let size = Size::new(948., 424.);
    for (theme, name) in [(Theme::FluentLight, "light"), (Theme::FluentDark, "dark")] {
        let mut ui = Controls::new(theme).unwrap();
        ui.set_visual_transitions(false);
        ui.dispatch(InputEvent::WindowFocused(true)).unwrap();
        let style = |height| LayoutStyle {
            width: Length::Percent(1.),
            height,
            ..Default::default()
        };
        let pages = [
            ("projects", "work", "Проекты", IconSymbol::FolderOpen),
            ("calendar", "work", "Календарь", IconSymbol::Calendar),
            ("recent", "work", "Недавние", IconSymbol::Clock),
            ("favorites", "personal", "Избранное", IconSymbol::Pin),
            ("access", "personal", "Права доступа", IconSymbol::Lock),
        ]
        .into_iter()
        .map(|(route, section, label, icon)| {
            let mut page = NavigationPage::new(route, section, label);
            page.icon = Some(icon);
            page.enabled = route != "access";
            page
        })
        .collect();
        let model = NavigationModel::new(
            vec![
                NavigationSection::new("work", "Работа"),
                NavigationSection::new("personal", "Личное"),
            ],
            pages,
            "projects",
            4,
        )
        .unwrap();
        let pane = ui
            .navigation_pane(
                ui.root(),
                "Навигация",
                model,
                NavigationSettings {
                    pane_width: 196.,
                    ..Default::default()
                },
                LayoutStyle {
                    width: Length::Px(size.width - 16.),
                    ..style(Length::Px(size.height - 16.))
                },
            )
            .unwrap();
        let host = ui.navigation_page_host(pane.container, "projects").unwrap();
        let split = ui
            .split_container(
                host,
                SplitterSettings {
                    ratio: 0.36,
                    ..Default::default()
                },
                style(Length::Percent(1.)),
            )
            .unwrap();
        let nodes = [
            (1, None, "Северный квартал"),
            (2, Some(1), "Документы"),
            (3, Some(2), "План работ"),
            (4, Some(2), "Смета"),
            (5, Some(2), "Договоры"),
            (6, Some(1), "Чертежи"),
            (7, Some(1), "Фотографии"),
            (8, None, "Бизнес-центр"),
            (9, Some(8), "Проект"),
            (10, None, "Архив"),
            (11, Some(10), "2025"),
        ]
        .into_iter()
        .map(|(id, parent, label)| TreeNode::new(RowKey(id), parent.map(RowKey), label))
        .collect();
        let tree = ui
            .tree_view(
                split.first,
                TreeSourceHandle::new(IndexedTreeSource::new(nodes).unwrap()),
                ColumnId(0),
                style(Length::Percent(1.)),
            )
            .unwrap();
        for key in [1, 2] {
            ui.tree_set_expanded(tree, RowKey(key), true).unwrap();
        }
        ui.set_tree_selected_key(tree, Some(RowKey(3))).unwrap();
        let tabs = ui
            .tab_control(
                split.second,
                &["Сводка", "Документ", "Обсуждение"],
                style(Length::Px(162.)),
            )
            .unwrap();
        ui.select_tab(tabs.container, 1).unwrap();
        ui.label(tabs.pages[1], "Название документа", style(Length::Px(24.)))
            .unwrap();
        ui.edit_box(
            tabs.pages[1],
            "Название",
            "План работ",
            style(Length::Px(36.)),
        )
        .unwrap();
        let mut history = GroupTab::new("История");
        history.icon = Some(IconSymbol::Clock);
        let mut access = GroupTab::new("Доступ");
        access.enabled = false;
        let group = ui
            .tabbed_group(
                split.second,
                vec![history, GroupTab::new("Заметки"), access],
                0,
                style(Length::Px(178.)),
            )
            .unwrap();
        ui.label(
            group.contents[0],
            "Вчера в 14:30  ·  Изменены сроки",
            style(Length::Px(30.)),
        )
        .unwrap();
        ui.label(
            group.contents[0],
            "12 декабря  ·  Создан документ",
            style(Length::Px(30.)),
        )
        .unwrap();
        let mut capture = |ui: &mut Controls, state: &str| {
            ui.update(size).unwrap();
            ui.update(size).unwrap();
            for scale in [1., 1.25, 1.5, 1.75, 2.] {
                let frame = gpu
                    .render(
                        ui.scene(),
                        [
                            (size.width * scale).round() as u32,
                            (size.height * scale).round() as u32,
                        ],
                        scale,
                    )
                    .unwrap();
                // Sample the rendered fill inside each indicator, independent of
                // glyph hinting and the amount of space taken by the side pane.
                let accent = theme.tokens().focus;
                let rgb = [accent.r, accent.g, accent.b].map(|v| (v * 255.).round() as u8);
                let check = |x: f32, y: f32| {
                    let offset =
                        ((y * scale) as usize * frame.width() as usize + (x * scale) as usize) * 4;
                    assert!(
                        frame.pixels()[offset..offset + 3]
                            .iter()
                            .zip(rgb)
                            .all(|(a, b)| a.abs_diff(b) < 16),
                        "missing accent at {x},{y} in {state} {name} {scale}"
                    );
                };
                let selected = ui.navigation_selector(pane.container, "projects").unwrap();
                let route = ui.runtime.bounds(selected).unwrap();
                check(route.x + 1.5, route.y + route.height * 0.5);
                let row = ui
                    .tree_frame(tree)
                    .unwrap()
                    .cell_bounds(RowKey(3), ColumnId(0))
                    .unwrap();
                check(row.x + 5.5, row.y + row.height * 0.5);
                for id in [tabs.container, group.container] {
                    let tab = ui.runtime.bounds(ui.selected_tab_id(id).unwrap()).unwrap();
                    check(tab.x + tab.width * 0.5, tab.y + tab.height - 1.5);
                }
                if state == "drag" {
                    let divider = ui.runtime.bounds(split.divider).unwrap();
                    check(
                        divider.x + divider.width * 0.5,
                        divider.y + divider.height * 0.5,
                    );
                }
                if let Some(dir) = std::env::var_os("UI_VISUAL_FRAME_DIR") {
                    std::fs::write(
                        std::path::Path::new(&dir)
                            .join(format!("{state}-{name}-{}.png", (scale * 100.) as u32)),
                        rust_desktop_ui_images::encode_bitmap_png(&frame).unwrap(),
                    )
                    .unwrap();
                }
            }
        };
        ui.update(size).unwrap();
        ui.update(size).unwrap();
        let center = |ui: &Controls, id| {
            let b = ui.runtime.bounds(id).unwrap();
            Point::new(b.x + b.width * 0.5, b.y + b.height * 0.5)
        };
        let position = center(
            &ui,
            ui.navigation_selector(pane.container, "calendar").unwrap(),
        );
        ui.dispatch(InputEvent::PointerMoved { position }).unwrap();
        capture(&mut ui, "side");
        let b = ui
            .scene()
            .texts
            .iter()
            .find(|r| r.text == "Смета")
            .unwrap()
            .bounds;
        let position = Point::new(b.x + 5., b.y + 6.);
        assert_eq!(ui.runtime.hit_test(position), Some(tree));
        ui.dispatch(InputEvent::PointerMoved { position }).unwrap();
        capture(&mut ui, "tree");
        let position = center(&ui, split.divider);
        ui.dispatch(InputEvent::PointerDown {
            position,
            button: PointerButton::Primary,
            modifiers: Default::default(),
        })
        .unwrap();
        ui.dispatch(InputEvent::PointerMoved {
            position: Point::new(position.x + 40., position.y),
        })
        .unwrap();
        assert!(ui.split_ratio(split.container).unwrap() > 0.4);
        capture(&mut ui, "drag");
        ui.dispatch(InputEvent::KeyDown {
            key: Key::Escape,
            modifiers: Default::default(),
            repeat: false,
        })
        .unwrap();
        assert_eq!(ui.split_ratio(split.container), Some(0.36));
        ui.set_navigation_view(pane.container, NavigationView::Hamburger)
            .unwrap();
        ui.update(size).unwrap();
        ui.update(size).unwrap();
        let position = center(&ui, tabs.tabs[0]);
        ui.dispatch(InputEvent::PointerMoved { position }).unwrap();
        capture(&mut ui, "compact");
        ui.dispatch(InputEvent::PointerLeft).unwrap();
        ui.select_tab(tabs.container, 0).unwrap();
        ui.label(
            tabs.pages[0],
            "В работе  ·  3 документа",
            style(Length::Px(32.)),
        )
        .unwrap();
        for (view, state) in [
            (NavigationView::Accordion, "accordion"),
            (NavigationView::Office, "office"),
        ] {
            ui.set_navigation_view(pane.container, view).unwrap();
            capture(&mut ui, state);
        }
    }
}

#[test]
#[ignore = "requires a hardware GPU adapter"]
fn render_window_visual_states() {
    use rust_desktop_ui_core::{InputEvent, Point, Rect};
    use rust_desktop_ui_images::encode_bitmap_png;
    use rust_desktop_ui_platform_winit::{
        CaptionButton, CaptionPaint, DialogButton, DialogOutcome, DialogSession, PlatformEvent,
        WindowChrome, paint_caption,
    };
    use rust_desktop_ui_render_wgpu::OffscreenRenderer;
    use rust_desktop_ui_xaml::Theme;
    let mut gpu = pollster::block_on(OffscreenRenderer::new()).unwrap();
    eprintln!("GPU {:?}", gpu.adapter_info());
    // The full Ribbon suite also writes ribbon-{theme}-{scale}.png.
    let output = std::env::var_os("UI_VISUAL_FRAME_DIR")
        .map(|dir| std::path::PathBuf::from(dir).join("window"));
    if let Some(dir) = &output {
        std::fs::create_dir_all(dir).unwrap();
    }
    for (mode, variant) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
        for (state, width, height, visible) in [
            ("dialog", 560., 320., 320.),
            ("invalid", 420., 280., 280.),
            ("action", 560., 320., 320.),
            ("workspace", 960., 820., 172.),
            ("ribbon", 1040., 720., 236.),
            ("inactive", 520., 720., 104.),
        ] {
            let mut definition = match state {
                "workspace" => crate::generated_workspace::window_definition(),
                "ribbon" | "inactive" => crate::generated::window_definition(),
                _ => crate::generated_dialog::window_definition(),
            };
            definition.theme = mode;
            let focused = state != "inactive";
            if !focused {
                definition.title = "Бюджет на следующий квартал — сводный отчёт по проектам".into();
            }
            let size = Size::new(width, height);
            let mut form = Form::new(definition, false).unwrap();
            form.ui.set_visual_transitions(false);
            let custom = form.title_bar().is_some();
            let chrome = WindowChrome {
                custom_title_bar: custom,
                caption_buttons: custom.then(|| Rect::new(width - 138., 0., 138., 32.)),
                resize_border_top: if custom && focused { 8. } else { 0. },
                maximized: !focused,
                focused,
            };
            form.window_chrome_changed(chrome);
            form.event(PlatformEvent::Input(InputEvent::WindowFocused(focused)))
                .unwrap();
            form.update(size, 1.).unwrap();
            if state == "invalid" {
                form.workspace.session = Some(DialogSession::new(
                    Some(DialogOutcome::Button(DialogButton::Ok)),
                    DialogOutcome::Cancelled,
                ));
                let editor = form.find_name("DialogEditor").unwrap();
                form.ui.set_text(editor, "").unwrap();
                crate::workspace_model::command(&mut form, "DialogAccept").unwrap();
                assert!(form.ui.validation_error(editor).is_some());
            }
            if state == "action" {
                let accept = form.find_name("AcceptDialog").unwrap();
                let b = form.ui.runtime.bounds(accept).unwrap();
                let position = Point::new(b.x + b.width * 0.5, b.y + b.height * 0.5);
                assert_eq!(form.ui.runtime.hit_test(position), Some(accept));
                form.event(PlatformEvent::Input(InputEvent::PointerMoved { position }))
                    .unwrap();
            }
            for scale in [1., 1.25, 1.5, 1.75, 2.] {
                form.update(size, scale).unwrap();
                form.update(size, scale).unwrap();
                let mut scene = form.scene().clone();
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
                            Rect::new(bounds.x + 46. * i as f32, 0., 46., 32.),
                            bounds,
                            button,
                            CaptionPaint {
                                dark: form.ui.theme().is_dark(),
                                maximized: chrome.maximized,
                                focused,
                                hovered: state == "workspace" && button == CaptionButton::Close,
                                pressed: false,
                            },
                        );
                    }
                }
                let bitmap = gpu
                    .render(
                        &scene,
                        [
                            (width * scale).round() as u32,
                            (visible * scale).round() as u32,
                        ],
                        scale,
                    )
                    .unwrap();
                let sample = |x: f32, y: f32| -> [u8; 3] {
                    let offset =
                        (((y * scale) as u32 * bitmap.width() + (x * scale) as u32) * 4) as usize;
                    bitmap.pixels()[offset..offset + 3].try_into().unwrap()
                };
                let caption = chrome.caption_buttons.unwrap();
                let title = scene
                    .texts
                    .iter()
                    .find(|r| r.bounds.y < 32. && r.text.chars().count() > 4)
                    .expect("missing title");
                assert!(title.bounds.x + title.bounds.width <= caption.x);
                if state == "inactive" {
                    assert!(title.text.ends_with('…'));
                }
                if state == "ribbon" {
                    assert!((title.bounds.x + title.bounds.width / 2. - width / 2.).abs() <= 1.);
                }
                if state == "workspace" {
                    assert_eq!(sample(width - 8., 12.), [196, 43, 28]);
                } else if let Some(ok) = form.find_name("AcceptDialog") {
                    let b = form.ui.runtime.bounds(ok).unwrap();
                    let cancel = form
                        .ui
                        .runtime
                        .bounds(form.find_name("CancelDialog").unwrap())
                        .unwrap();
                    let primary = sample(b.x + 12., b.y + b.height / 2.);
                    assert_ne!(
                        primary,
                        sample(cancel.x + 12., cancel.y + cancel.height / 2.)
                    );
                    let accent = form.ui.theme().tokens().focus;
                    let at_rest = primary
                        .iter()
                        .zip([accent.r, accent.g, accent.b])
                        .all(|(byte, channel)| byte.abs_diff((channel * 255.).round() as u8) <= 1);
                    assert_eq!(
                        at_rest,
                        state != "action",
                        "{state} {variant} {scale} {primary:?}"
                    );
                    if state == "invalid" {
                        let hint = scene
                            .texts
                            .iter()
                            .find(|r| r.text == "Укажите название документа.")
                            .unwrap();
                        assert!(hint.bounds.y + hint.bounds.height <= b.y);
                        assert_eq!(hint.color, form.ui.theme().tokens().error);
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
