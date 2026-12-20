use crate::{form::Form, forms_model, generated, generated_status, view::MountedView};
use rust_desktop_ui_controls::{BindingContext, Controls, DataValue, Role, SemanticAction, Theme};
use rust_desktop_ui_core::{Rect, Size};
use rust_desktop_ui_platform_winit::DesktopApp;
use rust_desktop_ui_xaml::{ElementKind, WindowDefinition};
use std::{cell::RefCell, rc::Rc};

fn definition(content: &str) -> WindowDefinition {
    rust_desktop_ui_xaml::parse(&format!(
        "<Window xmlns='urn:rust-ui-engine:ui' xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml' Width='600' Height='300' Padding='0'>{content}</Window>"
    )).unwrap()
}

fn bounds(form: &Form, name: &str) -> Rect {
    form.ui
        .runtime
        .bounds(form.find_name(name).unwrap())
        .unwrap()
}

fn near(actual: f32, expected: f32) {
    assert!((actual - expected).abs() < 0.2, "{actual} != {expected}");
}

#[test]
fn main_window_status_stays_at_bottom_across_resize_and_ribbon_minimization() {
    let mut form = Form::new(generated::window_definition(), false).unwrap();
    for size in [
        Size::new(1040.0, 720.0),
        Size::new(640.0, 600.0),
        Size::new(300.0, 400.0),
    ] {
        for minimized in [false, true] {
            form.view
                .ribbon
                .as_mut()
                .unwrap()
                .ribbon
                .set_minimized(minimized);
            form.update(size, 1.0).unwrap();
            let bar = bounds(&form, "DocumentStatusBar");
            near(bar.y + bar.height, size.height);
            near(bar.width, size.width);
            assert_eq!(
                form.view.roles[&form.find_name("DocumentStatusBar").unwrap()],
                Role::StatusBar
            );
        }
    }
}

#[test]
fn ordinary_status_anchors_right_items_and_clips_long_left_text() {
    let mut form = Form::new(definition("<Grid><Grid.RowDefinitions><RowDefinition Height='*'/><RowDefinition Height='Auto'/></Grid.RowDefinitions><TextBox x:Name='Editor'/><StatusBar x:Name='Bar' Grid.Row='1'><StatusBarItem x:Name='Left'><TextBlock Text='A very long line of text that must never obscure right commands'/></StatusBarItem><StatusBarItem x:Name='Right' Placement='Right' Width='90'><Button Content='Action' Height='24'/></StatusBarItem></StatusBar></Grid>"), false).unwrap();
    for width in [600.0, 240.0, 120.0] {
        form.update(Size::new(width, 300.0), 1.0).unwrap();
        let bar = bounds(&form, "Bar");
        let left = bounds(&form, "Left");
        let right = bounds(&form, "Right");
        near(bar.y + bar.height, 300.0);
        assert!(left.x + left.width <= right.x + 0.2);
        assert!(right.x + right.width <= width + 0.2);
        assert!(right.x >= 0.0);
    }
}

#[test]
fn compiled_status_gallery_round_trips_zoom_and_progress_without_editor_rebuild() {
    let model = forms_model::model().unwrap();
    let mut form = Form::new_with_model(
        generated_status::window_definition(),
        false,
        Some(model.clone()),
    )
    .unwrap();
    let size = Size::new(1060.0, 760.0);
    form.update(size, 1.0).unwrap();
    let zoom = form.find_name("Zoom").unwrap();
    let progress = form.find_name("WorkProgress").unwrap();
    let editor = form.find_name("StatusMessageEditor").unwrap();
    assert_eq!(form.ui.zoom_value(zoom), Some(100.0));
    assert_eq!(form.ui.progress_value(progress), Some(65.0));
    form.ui.set_text(editor, "Draft message").unwrap();
    form.ui.set_zoom_value(zoom, 150.0).unwrap();
    form.view.sync_bindings(&mut form.ui);
    assert_eq!(
        model.borrow().get("Dashboard.Zoom").unwrap(),
        &DataValue::Number(150.0)
    );
    model
        .borrow_mut()
        .set("Dashboard.Progress", 80.0.into())
        .unwrap();
    form.update(size, 1.0).unwrap();
    assert_eq!(form.ui.progress_value(progress), Some(80.0));
    assert_eq!(form.ui.document(editor).unwrap().text(), "Draft message");
    assert_eq!(form.find_name("StatusMessageEditor"), Some(editor));
    model
        .borrow_mut()
        .set("Dashboard.Zoom", 1000.0.into())
        .unwrap();
    form.view.sync_bindings(&mut form.ui);
    assert_eq!(form.ui.zoom_value(zoom), Some(150.0));
    assert!(
        !form
            .view
            .bindings
            .as_ref()
            .unwrap()
            .diagnostics()
            .is_empty()
    );
}

#[test]
fn status_toggle_uses_same_registry_as_ribbon_and_body() {
    let mut form = Form::new(generated::window_definition(), false).unwrap();
    form.update(Size::new(1040.0, 720.0), 1.0).unwrap();
    let status = form.find_name("StatusPin").unwrap();
    let body = form.find_name("Pin").unwrap();
    form.ui
        .perform_action(status, SemanticAction::Activate, None)
        .unwrap();
    assert_eq!(form.ui.commands().checked(&"Pin".into()), Some(true));
    assert_eq!(form.ui.checked(body), Some(true));
    form.ui
        .perform_action(body, SemanticAction::Activate, None)
        .unwrap();
    assert_eq!(form.ui.checked(status), Some(false));
}

#[test]
fn document_zoom_changes_font_without_replacing_draft_or_accepted_value() {
    let mut form = Form::new(generated::window_definition(), false).unwrap();
    let editor = form.find_name("Message").unwrap();
    let zoom = form.find_name("DocumentZoom").unwrap();
    let accepted = form.ui.accepted_value(editor).unwrap().to_owned();
    form.ui.set_text(editor, "Uncommitted text").unwrap();
    form.ui.set_zoom_value(zoom, 150.0).unwrap();
    form.update(Size::new(1040.0, 720.0), 1.0).unwrap();
    assert_eq!(
        form.ui.edit_box_style(editor).unwrap().font_size,
        Some(21.0)
    );
    assert_eq!(form.ui.document(editor).unwrap().text(), "Uncommitted text");
    assert_eq!(form.ui.accepted_value(editor), Some(accepted.as_str()));
}

#[test]
fn numeric_fallback_and_element_bindings_use_number_values() {
    let model = Rc::new(RefCell::new(
        BindingContext::new(DataValue::object([] as [(&str, DataValue); 0])).unwrap(),
    ));
    let mut form = Form::new_with_model(definition("<StatusBar><StatusBarItem Width='220'><ZoomControl x:Name='Zoom' Value='{Binding Missing, FallbackValue=150}'/></StatusBarItem><StatusBarItem Placement='Right' Width='120'><ProgressBar x:Name='Progress' Maximum='400' Value='{Binding Value, ElementName=Zoom}'/></StatusBarItem></StatusBar>"), false, Some(model)).unwrap();
    form.update(Size::new(600.0, 300.0), 1.0).unwrap();
    assert_eq!(
        form.ui.zoom_value(form.find_name("Zoom").unwrap()),
        Some(150.0)
    );
    assert_eq!(
        form.ui.progress_value(form.find_name("Progress").unwrap()),
        Some(150.0)
    );
}

#[test]
fn invalid_manual_status_tree_is_rejected_before_creating_widgets() {
    let mut definition = definition(
        "<StatusBar><StatusBarItem><TextBlock Text='Ready'/></StatusBarItem></StatusBar>",
    );
    let ElementKind::StatusBar(bar) = &mut definition.content.kind else {
        panic!()
    };
    definition.content = bar.items.remove(0);
    let mut ui = Controls::new(Theme::FluentLight).unwrap();
    let before = ui.runtime.tree().preorder();
    let root = ui.root();
    assert!(MountedView::mount(&mut ui, root, &definition.content).is_err());
    assert_eq!(ui.runtime.tree().preorder(), before);
}

#[test]
fn collapsed_status_item_releases_its_space_and_keeps_children() {
    let model = Rc::new(RefCell::new(
        BindingContext::new(DataValue::object([("Shown", "Visible".into())])).unwrap(),
    ));
    let mut form = Form::new_with_model(definition("<StatusBar><StatusBarItem x:Name='Left'><TextBlock Text='Ready'/></StatusBarItem><StatusBarItem x:Name='Right' Placement='Right' Width='120' Visibility='{Binding Shown}'><ZoomControl x:Name='Zoom'/></StatusBarItem></StatusBar>"), false, Some(model.clone())).unwrap();
    form.update(Size::new(600.0, 300.0), 1.0).unwrap();
    let left_width = bounds(&form, "Left").width;
    let zoom = form.find_name("Zoom").unwrap();
    model.borrow_mut().set("Shown", "Collapsed".into()).unwrap();
    form.update(Size::new(600.0, 300.0), 1.0).unwrap();
    assert!(bounds(&form, "Left").width > left_width);
    assert_eq!(form.find_name("Zoom"), Some(zoom));
    assert!(!form.ui.semantics().iter().any(|node| node.id == zoom));
}

#[test]
fn status_item_bound_width_matches_literal_width_and_updates_without_growing() {
    let model = Rc::new(RefCell::new(
        BindingContext::new(DataValue::object([("ItemWidth", 100.0.into())])).unwrap(),
    ));
    let mut form = Form::new_with_model(definition("<StatusBar><StatusBarItem x:Name='Fixed' Width='100'><TextBlock Text='Fixed'/></StatusBarItem><StatusBarItem x:Name='Bound' Width='{Binding ItemWidth}'><TextBlock Text='Bound'/></StatusBarItem><StatusBarItem><TextBlock Text='Stretch'/></StatusBarItem></StatusBar>"), false, Some(model.clone())).unwrap();
    form.update(Size::new(600.0, 300.0), 1.0).unwrap();
    near(bounds(&form, "Fixed").width, 100.0);
    near(bounds(&form, "Bound").width, 100.0);
    model.borrow_mut().set("ItemWidth", 150.0.into()).unwrap();
    form.update(Size::new(600.0, 300.0), 1.0).unwrap();
    near(bounds(&form, "Bound").width, 150.0);
}

fn status_sample() -> WindowDefinition {
    definition(
        r##"<Grid>
        <Grid.RowDefinitions><RowDefinition Height="*"/><RowDefinition Height="Auto"/></Grid.RowDefinitions>
        <RibbonStatusBar Grid.Row="1" x:Name="SampleBar" IsCustomizable="True" ShowResizeGrip="True" AutomationName="Состояние документа">
            <StatusBarItem Key="file" Label="Имя документа" CanHide="False">
                <TextBlock x:Name="Filename" Text="План проекта на следующий квартал" FontSize="13"/>
            </StatusBarItem>
            <StatusBarItem Key="pin" Label="Закрепление" Placement="Right" Width="112">
                <ToggleButton x:Name="Pinned" Content="Закрепить" Command="Pin" Icon="Pin" Height="26" FontSize="12" Background="#00000000" BorderThickness="0" Padding="6,2"/>
            </StatusBarItem>
            <StatusBarItem Key="progress" Label="Выполнение" Placement="Right" Width="128">
                <ProgressBar x:Name="Progress" Value="65" AutomationName="Выполнение"/>
            </StatusBarItem>
            <StatusBarItem Key="zoom" Label="Масштаб" Placement="Right" Width="224">
                <ZoomControl x:Name="SampleZoom" Value="125" AutomationName="Масштаб документа"/>
            </StatusBarItem>
        </RibbonStatusBar>
    </Grid>"##,
    )
}

#[test]
#[ignore = "requires a hardware GPU adapter"]
fn render_status_visual_states() {
    use rust_desktop_ui_core::{InputEvent, Modifiers, Point, PointerButton};
    use rust_desktop_ui_images::encode_bitmap_png;
    use rust_desktop_ui_platform_winit::PlatformEvent;
    use rust_desktop_ui_render_wgpu::OffscreenRenderer;
    use rust_desktop_ui_xaml::Theme;
    let mut gpu = pollster::block_on(OffscreenRenderer::new()).unwrap();
    eprintln!("GPU {:?}", gpu.adapter_info());
    let output = std::env::var_os("UI_VISUAL_FRAME_DIR")
        .map(|dir| std::path::PathBuf::from(dir).join("status"));
    if let Some(dir) = &output {
        std::fs::create_dir_all(dir).unwrap();
    }
    for (mode, variant) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
        for (state, width, height) in [
            ("gallery", 1060., 760.),
            ("compact", 540., 776.),
            ("main", 440., 612.),
            ("bar", 816., 92.),
            ("hover", 816., 92.),
            ("press", 816., 92.),
            ("disabled", 816., 92.),
            ("overflow", 360., 288.),
            ("customize", 360., 288.),
        ] {
            let (mut window, model) = match state {
                "gallery" | "compact" => (
                    generated_status::window_definition(),
                    Some(forms_model::model().unwrap()),
                ),
                "main" => (generated::window_definition(), None),
                _ => (status_sample(), None),
            };
            window.theme = mode;
            let size = Size::new(width, height);
            let mut form = Form::new_with_model(window, false, model).unwrap();
            form.ui.set_visual_transitions(false);
            form.event(PlatformEvent::Input(InputEvent::WindowFocused(true)))
                .unwrap();
            form.update(size, 1.).unwrap();
            match state {
                "overflow" | "customize" => {
                    let label = if state == "overflow" {
                        "Другие разделы"
                    } else {
                        "Настроить строку состояния"
                    };
                    let node = form
                        .ui
                        .semantics()
                        .iter()
                        .find(|node| node.label == label)
                        .expect("status action")
                        .id;
                    form.ui
                        .perform_action(node, SemanticAction::Activate, None)
                        .unwrap();
                }
                "hover" | "press" => {
                    let b = bounds(&form, "SampleZoom");
                    let position = Point::new(b.x + b.width - 56., b.y + b.height / 2.);
                    form.ui
                        .dispatch(InputEvent::PointerMoved { position })
                        .unwrap();
                    if state == "press" {
                        form.ui
                            .dispatch(InputEvent::PointerDown {
                                position,
                                button: PointerButton::Primary,
                                modifiers: Modifiers::default(),
                            })
                            .unwrap();
                    }
                }
                "disabled" => {
                    for name in ["SampleZoom", "Progress", "Pinned"] {
                        let id = form.find_name(name).unwrap();
                        form.ui.set_enabled(id, false).unwrap();
                    }
                }
                _ => {}
            }
            for scale in [1., 1.25, 1.5, 1.75, 2.] {
                form.update(size, scale).unwrap();
                let bitmap = gpu
                    .render(
                        form.scene(),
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
                let theme = form.ui.theme();
                let focus = theme.tokens().focus;
                let progress = if matches!(state, "gallery" | "compact") {
                    "WorkProgress"
                } else {
                    "Progress"
                };
                if state != "main" {
                    let p = bounds(&form, progress);
                    let y = p.y + p.height * 0.5;
                    let fill = if state == "disabled" {
                        theme.chrome().disabled_text
                    } else {
                        focus
                    };
                    assert!(
                        matches(sample(p.x + 12., y), fill),
                        "{state} {variant} {scale} fill"
                    );
                    assert!(
                        matches(sample(p.x + p.width - 54., y), theme.chrome().divider),
                        "{state} {variant} {scale} rail"
                    );
                    assert!(form.scene().texts.iter().any(|r| r.text == "65%"));
                }
                if matches!(state, "bar" | "press" | "hover" | "disabled") {
                    let b = bounds(&form, "SampleZoom");
                    let y = b.y + b.height * 0.5;
                    let center = b.x + 32. + (b.width - 108.) * 100. / 375.;
                    let fill = if state == "disabled" {
                        theme.chrome().disabled_text
                    } else {
                        focus
                    };
                    assert!(
                        matches(sample(center, y), fill),
                        "{state} {variant} {scale} thumb"
                    );
                    assert_eq!(
                        form.ui.zoom_value(form.find_name("SampleZoom").unwrap()),
                        Some(125.)
                    );
                    let button = sample(b.x + b.width - 64., y - 7.);
                    assert_eq!(
                        button != sample(b.x + b.width - 64., b.y - 1.),
                        matches!(state, "press" | "hover"),
                        "{state} {variant} {scale} button"
                    );
                }
                if matches!(state, "customize" | "overflow") {
                    let pane = if state == "customize" {
                        "Настроить строку состояния"
                    } else {
                        "Другие разделы"
                    };
                    assert_eq!(
                        form.ui.popup_expanded(status_action(&form, pane)),
                        Some(true)
                    );
                    assert!(
                        matches(
                            sample(width - 194., height - 44.),
                            theme.chrome().flyout_surface
                        ),
                        "{state} {variant} {scale} flyout"
                    );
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

fn status_action(form: &Form, label: &str) -> rust_desktop_ui_core::WidgetId {
    form.ui
        .semantics()
        .iter()
        .find(|node| node.label == label)
        .expect("status action")
        .id
}

#[test]
fn status_overflow_keeps_the_live_zoom_and_restores_the_original_host() {
    let mut form = Form::new(status_sample(), false).unwrap();
    let wide = Size::new(816., 300.);
    let narrow = Size::new(360., 300.);
    form.update(wide, 1.).unwrap();
    let zoom = form.find_name("SampleZoom").unwrap();
    let host = form.ui.runtime.tree().parent(zoom).unwrap();
    let region = form.ui.runtime.tree().parent(host);
    form.update(narrow, 1.25).unwrap();
    assert_ne!(form.ui.runtime.tree().parent(host), region);
    let more = status_action(&form, "Другие разделы");
    let prefs = status_action(&form, "Настроить строку состояния");
    assert_ne!(more, prefs);
    form.ui
        .perform_action(more, SemanticAction::Activate, None)
        .unwrap();
    form.update(narrow, 1.25).unwrap();
    assert_eq!(form.ui.popup_expanded(more), Some(true));
    assert_eq!(form.ui.popup_expanded(prefs), Some(false));
    form.ui
        .perform_action(zoom, SemanticAction::SetValue, Some("175"))
        .unwrap();
    form.update(wide, 1.5).unwrap();
    assert_eq!(form.find_name("SampleZoom"), Some(zoom));
    assert_eq!(form.ui.runtime.tree().parent(host), region);
    assert_eq!(form.ui.zoom_value(zoom), Some(175.));
    assert_ne!(form.ui.popup_expanded(more), Some(true));
}

#[test]
fn narrow_main_status_keeps_the_editor_and_the_shared_command_in_overflow() {
    let mut form = Form::new(generated::window_definition(), false).unwrap();
    let editor = form.find_name("Message").unwrap();
    let pin = form.find_name("StatusPin").unwrap();
    let zoom = form.find_name("DocumentZoom").unwrap();
    form.ui.set_text(editor, "Отложенная правка").unwrap();
    let size = Size::new(440., 612.);
    form.update(size, 1.).unwrap();
    let more = status_action(&form, "Другие разделы");
    let ids = |form: &Form| form.ui.semantics().iter().map(|n| n.id).collect::<Vec<_>>();
    assert!(!ids(&form).contains(&pin));
    assert!(ids(&form).contains(&zoom));
    form.ui
        .perform_action(more, SemanticAction::Activate, None)
        .unwrap();
    form.update(size, 1.).unwrap();
    assert!(ids(&form).contains(&pin));
    form.ui
        .perform_action(pin, SemanticAction::Activate, None)
        .unwrap();
    form.update(Size::new(1040., 720.), 1.75).unwrap();
    assert_eq!(form.ui.commands().checked(&"Pin".into()), Some(true));
    assert_eq!(form.ui.checked(form.find_name("Pin").unwrap()), Some(true));
    assert_eq!(
        form.ui.document(editor).unwrap().text(),
        "Отложенная правка"
    );
    assert_eq!(form.find_name("StatusPin"), Some(pin));
}
