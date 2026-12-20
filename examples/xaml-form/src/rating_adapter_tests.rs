use super::*;
use crate::rating_model as model;
use rust_desktop_ui_controls::{BindingContext, DataValue, RatingPreview, SemanticAction, Theme};
use rust_desktop_ui_core::{InputEvent, Key, Modifiers, Mutation, Size};
use std::{cell::RefCell, rc::Rc};

fn parse(body: &str) -> ElementDefinition {
    rust_desktop_ui_xaml::parse(&format!(r#"<Window xmlns="urn:rust-ui-engine:ui" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">{body}</Window>"#)).unwrap().content
}
fn key(ui: &mut Controls, key: Key) {
    ui.dispatch(InputEvent::KeyDown {
        key,
        modifiers: Modifiers::default(),
        repeat: false,
    })
    .unwrap();
}

#[test]
fn rating_compiled_nullable_binding_publishes_commit_and_readonly_blocks_input() {
    let mut ui = Controls::new(Theme::FluentLight).unwrap();
    let model = Rc::new(RefCell::new(
        BindingContext::new(DataValue::object([
            ("Score", DataValue::Null),
            ("Locked", false.into()),
        ]))
        .unwrap(),
    ));
    let content = parse(
        r#"<Rating x:Name="Score" Value="{Binding Score}" IsReadOnly="{Binding Locked}" Maximum="5" Step="0.5"/>"#,
    );
    let root = ui.root();
    let mut view = MountedView::mount_with_context(&mut ui, root, &content, model.clone()).unwrap();
    let id = view.names["Score"];
    ui.update(Size::new(600.0, 400.0)).unwrap();
    ui.runtime.apply(Mutation::Focus(Some(id))).unwrap();
    key(&mut ui, Key::ArrowRight);
    view.sync_bindings(&mut ui);
    assert_eq!(ui.rating_preview(id), Some(RatingPreview::Value(Some(0.5))));
    assert_eq!(model.borrow().get("Score").unwrap(), &DataValue::Null);
    key(&mut ui, Key::Enter);
    view.sync_bindings(&mut ui);
    assert_eq!(
        model.borrow().get("Score").unwrap(),
        &DataValue::Number(0.5)
    );
    model.borrow_mut().set("Locked", true.into()).unwrap();
    view.sync_bindings(&mut ui);
    ui.perform_action(id, SemanticAction::SetValue, Some("4"))
        .unwrap();
    assert_eq!(ui.rating_value(id), Some(Some(0.5)));
    model
        .borrow_mut()
        .set("Score", DataValue::Number(0.0))
        .unwrap();
    view.sync_bindings(&mut ui);
    assert_eq!(ui.rating_value(id), Some(Some(0.0)));
    model.borrow_mut().set("Score", DataValue::Null).unwrap();
    view.sync_bindings(&mut ui);
    assert_eq!(ui.rating_value(id), Some(None));
}

#[test]
fn rating_bound_nonnullable_initializes_from_model_and_invalid_definition_is_atomic() {
    let mut ui = Controls::new(Theme::FluentDark).unwrap();
    let model = Rc::new(RefCell::new(
        BindingContext::new(DataValue::object([("Score", DataValue::Number(2.345))])).unwrap(),
    ));
    let mut content =
        parse(r#"<Rating x:Name="Score" Value="{Binding Score}" AllowEmpty="False"/>"#);
    let root = ui.root();
    let view = MountedView::mount_with_context(&mut ui, root, &content, model.clone()).unwrap();
    assert_eq!(ui.rating_value(view.names["Score"]), Some(Some(2.345)));
    let before = ui.runtime.tree().live_ids();
    let ElementKind::Rating(rating) = &mut content.kind else {
        panic!()
    };
    rating.maximum = 0;
    assert!(MountedView::mount_with_context(&mut ui, root, &content, model).is_err());
    assert_eq!(ui.runtime.tree().live_ids(), before);
    let fallback = parse(r#"<Rating Value="{Binding Missing, FallbackValue=null}"/>"#);
    assert!(MountedView::mount(&mut ui, root, &fallback).is_ok());
}

#[test]
fn rating_demo_commands_distinguish_null_zero_and_rejection_and_drain_events() {
    let definition = rust_desktop_ui_xaml::parse(include_str!("../RatingWindow.xaml")).unwrap();
    let mut ui = Controls::new(Theme::FluentLight).unwrap();
    model::register(&mut ui);
    ui.commands_mut().register("Light", "Light");
    ui.commands_mut().register("Dark", "Dark");
    let root = ui.root();
    let context = model::model().unwrap();
    let mut view =
        MountedView::mount_with_context(&mut ui, root, &definition.content, context.clone())
            .unwrap();
    let mut state = model::State::install(&mut ui, &view).unwrap().unwrap();
    ui.update(Size::new(960.0, 800.0)).unwrap();
    let id = view.names["QualityScore"];
    assert_eq!(ui.rating_value(id), Some(Some(2.5)));
    for (command, expected) in [
        ("RatingDemoEmpty", None),
        ("RatingDemoZero", Some(0.0)),
        ("RatingDemoFraction", Some(2.5)),
    ] {
        assert!(state.command(&mut ui, command).unwrap());
        view.sync_bindings(&mut ui);
        state.refresh(&mut ui).unwrap();
        assert_eq!(ui.rating_value(id), Some(expected));
    }
    state.command(&mut ui, "RatingDemoReject").unwrap();
    state.refresh(&mut ui).unwrap();
    assert_eq!(ui.rating_value(id), Some(Some(2.5)));
    assert!(
        ui.label_text(view.names["RatingError"])
            .unwrap()
            .contains("не должна превышать")
    );
    state.command(&mut ui, "RatingDemoFocus").unwrap();
    key(&mut ui, Key::ArrowRight);
    state.refresh(&mut ui).unwrap();
    assert!(
        ui.label_text(view.names["RatingPreview"])
            .unwrap()
            .contains("значение ещё не принято")
    );
    assert_eq!(
        context.borrow().get("Score").unwrap(),
        &DataValue::Number(2.5)
    );
    key(&mut ui, Key::Enter);
    view.sync_bindings(&mut ui);
    state.refresh(&mut ui).unwrap();
    assert_eq!(
        context.borrow().get("Score").unwrap(),
        &DataValue::Number(3.0)
    );
    assert_eq!(
        ui.label_text(view.names["RatingActivity"]),
        Some("Подтверждений: 1")
    );
    assert!(ui.drain_rating_changed().is_empty());
}

fn indicator_sample() -> rust_desktop_ui_xaml::WindowDefinition {
    rust_desktop_ui_xaml::parse(r#"<Window xmlns="urn:rust-ui-engine:ui" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" Padding="0">
      <StackPanel Padding="24" Spacing="12">
        <TextBlock Text="Оценка" FontWeight="SemiBold"/>
        <Rating x:Name="Stars" Value="2.5" Step="0.5" GlyphSize="36" Spacing="6" Width="290" Height="44"/>
        <StackPanel Orientation="Horizontal" Spacing="20" Height="32">
          <Rating x:Name="Small" Value="3.75" IsReadOnly="True" Width="104" Height="32"/>
          <Rating x:Name="Tiny" Value="4" Width="60" Height="32"/>
          <Rating x:Name="Locked" Value="3.75" IsReadOnly="True" Width="200" Height="32"/>
        </StackPanel>
        <TextBlock Text="Уведомления" FontWeight="SemiBold"/>
        <StackPanel Orientation="Horizontal" Spacing="26" Height="68" Padding="0,14,0,8">
          <Button x:Name="Count" Content="Входящие" Badge.Count="7" Badge.Severity="Info" Width="100" Height="38"/>
          <Button x:Name="Done" Content="Задачи" Badge.Icon="Check" Badge.Label="Готово" Badge.Severity="Success" Width="98" Height="38"/>
          <Button x:Name="Warn" Content="Проверка" Badge.Count="125" Badge.MaxCount="99" Badge.Severity="Warning" Width="104" Height="38"/>
          <Button x:Name="ErrorMark" Content="Ошибки" Badge.Icon="Close" Badge.Label="Ошибка" Badge.Severity="Error" Width="100" Height="38"/>
        </StackPanel>
        <TextBlock Text="Состояние измерения" FontWeight="SemiBold"/>
        <StateIndicator x:Name="Meter" Value="35" Unit="°C" Width="496" Height="92">
          <GaugeRange Start="0" End="60" Label="Норма" Tone="Good"/>
          <GaugeRange Start="60" End="80" Label="Внимание" Tone="Warning"/>
          <GaugeRange Start="80" End="100" Label="Опасно" Tone="Danger"/>
        </StateIndicator>
      </StackPanel>
    </Window>"#).unwrap()
}

#[test]
#[ignore = "requires a hardware GPU adapter"]
fn render_indicator_visual_states() {
    use crate::form::Form;
    use rust_desktop_ui_core::{Point, PointerButton};
    use rust_desktop_ui_images::encode_bitmap_png;
    use rust_desktop_ui_platform_winit::DesktopApp;
    use rust_desktop_ui_render_wgpu::OffscreenRenderer;
    use rust_desktop_ui_xaml::Theme as WindowTheme;
    let mut gpu = pollster::block_on(OffscreenRenderer::new()).unwrap();
    eprintln!("GPU {:?}", gpu.adapter_info());
    let output = std::env::var_os("UI_VISUAL_FRAME_DIR")
        .map(|dir| std::path::PathBuf::from(dir).join("indicator"));
    if let Some(dir) = &output {
        std::fs::create_dir_all(dir).unwrap();
    }
    for (mode, variant) in [(WindowTheme::Light, "light"), (WindowTheme::Dark, "dark")] {
        for state in [
            "rating", "badges", "gauges", "rest", "hover", "press", "focus", "error", "disabled",
            "empty",
        ] {
            let (mut window, model, size) = match state {
                "rating" => (
                    crate::generated_rating::window_definition(),
                    Some(crate::rating_model::model().unwrap()),
                    Size::new(960., 800.),
                ),
                "badges" => (
                    crate::generated_badges::window_definition(),
                    Some(crate::badge_model::model().unwrap()),
                    Size::new(1120., 820.),
                ),
                "gauges" => (
                    crate::generated_gauge::window_definition(),
                    None,
                    Size::new(1000., 820.),
                ),
                _ => (indicator_sample(), None, Size::new(544., 404.)),
            };
            window.theme = mode;
            let mut form = Form::new_with_model(window, false, model).unwrap();
            form.ui.set_visual_transitions(false);
            form.ui.dispatch(InputEvent::WindowFocused(true)).unwrap();
            form.update(size, 1.).unwrap();
            if let Some(stars) = form.find_name("Stars") {
                let meter = form.find_name("Meter").unwrap();
                match state {
                    "hover" | "press" => {
                        let b = form.ui.runtime.bounds(stars).unwrap();
                        let position = Point::new(b.x + 142., b.y + b.height * 0.5);
                        form.ui
                            .dispatch(InputEvent::PointerMoved { position })
                            .unwrap();
                        if state == "press" {
                            form.ui
                                .dispatch(InputEvent::PointerDown {
                                    position,
                                    button: PointerButton::Primary,
                                    modifiers: Default::default(),
                                })
                                .unwrap();
                            assert_eq!(form.ui.runtime.captured(), Some(stars));
                        }
                        assert_eq!(form.ui.rating_value(stars), Some(Some(2.5)));
                        form.ui.set_gauge_value(meter, 65.).unwrap();
                    }
                    "focus" => {
                        form.ui
                            .perform_action(stars, SemanticAction::Focus, None)
                            .unwrap();
                        key(&mut form.ui, Key::ArrowRight);
                    }
                    "error" => {
                        form.ui
                            .set_rating_validator(
                                stars,
                                Some(rust_desktop_ui_controls::RatingValidator::new(|_| {
                                    Err("Отказ".into())
                                })),
                            )
                            .unwrap();
                        form.ui
                            .perform_action(stars, SemanticAction::Focus, None)
                            .unwrap();
                        key(&mut form.ui, Key::End);
                        key(&mut form.ui, Key::Enter);
                        assert!(form.ui.rating_error(stars).is_some());
                        form.ui.set_gauge_value(meter, 85.).unwrap();
                    }
                    "disabled" => {
                        for name in ["Stars", "Count", "Done", "Warn", "ErrorMark", "Meter"] {
                            let id = form.find_name(name).unwrap();
                            form.ui.set_enabled(id, false).unwrap();
                        }
                    }
                    "empty" => {
                        form.ui.set_rating_value(stars, None).unwrap();
                        form.ui.set_gauge_value(meter, 100.).unwrap();
                    }
                    _ => {}
                }
            }
            for scale in [1., 1.25, 1.5, 1.75, 2.] {
                form.update(size, scale).unwrap();
                let bitmap = gpu
                    .render(
                        form.scene(),
                        [
                            (size.width * scale).round() as u32,
                            (size.height * scale).round() as u32,
                        ],
                        scale,
                    )
                    .unwrap();
                if let Some(stars) = form.find_name("Stars") {
                    let sample = |x: f32, y: f32| -> [u8; 3] {
                        let offset = (((y * scale) as u32 * bitmap.width() + (x * scale) as u32)
                            * 4) as usize;
                        bitmap.pixels()[offset..offset + 3].try_into().unwrap()
                    };
                    let matches = |rgb: [u8; 3], color: rust_desktop_ui_core::Color| {
                        rgb.iter()
                            .zip([color.r, color.g, color.b])
                            .all(|(byte, v)| byte.abs_diff((v * 255.).round() as u8) <= 2)
                    };
                    let b = form.ui.runtime.bounds(stars).unwrap();
                    let paths: Vec<_> = form
                        .scene()
                        .fill_paths
                        .iter()
                        .filter(|p| b.intersection(p.bounds().unwrap()).is_some())
                        .collect();
                    assert_eq!(
                        paths.len(),
                        match state {
                            "empty" => 0,
                            "hover" | "press" => 4,
                            _ => 3,
                        }
                    );
                    let y = b.y + b.height * 0.5;
                    if let Some(first) = paths.first() {
                        assert!(
                            matches(sample(b.x + 22., y), first.color),
                            "{variant} {scale} {state}"
                        );
                        if !matches!(state, "hover" | "press" | "focus") {
                            let center = b.x + 106.;
                            assert!(matches(sample(center - 4., y), first.color));
                            assert!(!matches(sample(center + 4., y), first.color));
                        }
                    }
                    let tiny = form
                        .ui
                        .runtime
                        .bounds(form.find_name("Tiny").unwrap())
                        .unwrap();
                    assert_eq!(
                        form.scene()
                            .fill_paths
                            .iter()
                            .filter(|p| tiny.intersection(p.bounds().unwrap()).is_some())
                            .count(),
                        4
                    );
                    let badge = form
                        .ui
                        .badge_bounds(form.find_name("Count").unwrap())
                        .unwrap();
                    let center = badge.y + badge.height * 0.5;
                    let rim = sample(badge.x + 0.5, center);
                    let fill = sample(badge.x + 4., center);
                    assert_ne!(rim, fill, "{variant} {state} {scale} separator");
                    let bounds = form
                        .ui
                        .runtime
                        .bounds(form.find_name("Meter").unwrap())
                        .unwrap();
                    let marker = form
                        .scene()
                        .rounded_rectangles
                        .iter()
                        .find(|r| {
                            r.bounds.width == 36.
                                && r.bounds.height == 36.
                                && r.bounds.intersection(bounds).is_some()
                        })
                        .unwrap();
                    assert!(matches(
                        sample(marker.bounds.x + 5., marker.bounds.y + 18.),
                        marker.color
                    ));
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
