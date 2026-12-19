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
