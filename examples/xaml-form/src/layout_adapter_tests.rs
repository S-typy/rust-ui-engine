use crate::form::Form;
use rust_desktop_ui_core::{Length, Mutation, Point, Rect, Size};
use rust_desktop_ui_platform_winit::DesktopApp;

fn form(content: &str, size: Size) -> Form {
    let definition = rust_desktop_ui_xaml::parse(&format!(
        "<Window xmlns='urn:rust-ui-engine:ui' xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml' Width='{}' Height='{}' Padding='0'>{content}</Window>",
        size.width, size.height,
    )).unwrap();
    let mut form = Form::new(definition, false).unwrap();
    form.update(size, 1.0).unwrap();
    form
}

fn bounds(form: &Form, name: &str) -> Rect {
    form.ui
        .runtime
        .bounds(form.find_name(name).unwrap())
        .unwrap()
}

fn assert_rect(actual: Rect, expected: Rect) {
    for (actual, expected) in [
        (actual.x, expected.x),
        (actual.y, expected.y),
        (actual.width, expected.width),
        (actual.height, expected.height),
    ] {
        assert!(
            (actual - expected).abs() < 0.01,
            "actual={actual} expected={expected}"
        );
    }
}

#[test]
fn horizontal_sliders_stretch_with_margins_and_resize_without_changing_explicit_widths() {
    let mut form = form(
        r#"<StackPanel>
        <Slider x:Name="Stretch" Margin="10,0,20,0"/>
        <RangeSlider x:Name="Range" Margin="10,0,20,0"/>
        <Slider x:Name="Fixed" Width="120"/>
        <Slider x:Name="Left" HorizontalAlignment="Left"/>
        <Slider x:Name="Vertical" Orientation="Vertical"/>
    </StackPanel>"#,
        Size::new(600.0, 600.0),
    );
    for width in [600.0, 360.0] {
        form.update(Size::new(width, 600.0), 1.0).unwrap();
        for name in ["Stretch", "Range"] {
            let rect = bounds(&form, name);
            assert!(
                (rect.width - (width - 30.0)).abs() < 0.01,
                "{name}: {rect:?}"
            );
            assert_eq!(rect.x, 10.0);
        }
        assert_eq!(bounds(&form, "Fixed").width, 120.0);
        assert_eq!(bounds(&form, "Left").width, 160.0);
        assert_eq!(
            bounds(&form, "Vertical").width,
            form.ui.theme().tokens().control_height
        );
    }
}

#[test]
fn border_padding_and_stroke_reserve_space_and_paint_rounded_surface() {
    let size = Size::new(400.0, 300.0);
    let form = form(
        "<Border x:Name='Frame' Padding='5' BorderThickness='2' CornerRadius='10' Background='#FF112233' BorderBrush='#FF778899'><Grid x:Name='Content'><TextBox x:Name='Editor' Width='80' HorizontalAlignment='Center' VerticalAlignment='Bottom'/></Grid></Border>",
        size,
    );
    assert_rect(bounds(&form, "Frame"), Rect::new(0.0, 0.0, 400.0, 300.0));
    assert_rect(bounds(&form, "Content"), Rect::new(7.0, 7.0, 386.0, 286.0));
    assert_rect(bounds(&form, "Editor"), Rect::new(160.0, 257.0, 80.0, 36.0));
    let rounded = &form.ui.scene().rounded_rectangles;
    assert!(
        rounded
            .iter()
            .any(|r| r.bounds == Rect::new(0.0, 0.0, 400.0, 300.0)
                && r.radius == 10.0
                && r.stroke_width == Some(2.0))
    );
    assert!(
        rounded
            .iter()
            .any(|r| r.bounds == Rect::new(0.0, 0.0, 400.0, 300.0)
                && r.radius == 10.0
                && r.stroke_width.is_none())
    );
}

#[test]
fn dock_panel_reserves_all_four_edges_in_order_and_last_child_fills() {
    let size = Size::new(400.0, 300.0);
    let form = form(
        "<DockPanel><Border x:Name='Left' DockPanel.Dock='Left' Width='40'><Grid/></Border><Border x:Name='Right' DockPanel.Dock='Right' Width='30'><Grid/></Border><Border x:Name='Top' DockPanel.Dock='Top' Height='20'><Grid/></Border><Border x:Name='Bottom' DockPanel.Dock='Bottom' Height='25'><Grid/></Border><Border x:Name='Fill' DockPanel.Dock='Bottom'><Grid/></Border></DockPanel>",
        size,
    );
    assert_rect(bounds(&form, "Left"), Rect::new(0.0, 0.0, 40.0, 300.0));
    assert_rect(bounds(&form, "Right"), Rect::new(370.0, 0.0, 30.0, 300.0));
    assert_rect(bounds(&form, "Top"), Rect::new(40.0, 0.0, 330.0, 20.0));
    assert_rect(bounds(&form, "Bottom"), Rect::new(40.0, 275.0, 330.0, 25.0));
    assert_rect(bounds(&form, "Fill"), Rect::new(40.0, 20.0, 330.0, 255.0));
}

#[test]
fn dock_panel_last_child_fill_false_preserves_final_edge_size() {
    let form = form(
        "<DockPanel LastChildFill='False'><Border DockPanel.Dock='Top' Height='20'><Grid/></Border><Border x:Name='Last' DockPanel.Dock='Right' Width='30'><Grid/></Border></DockPanel>",
        Size::new(400.0, 300.0),
    );
    assert_rect(bounds(&form, "Last"), Rect::new(370.0, 20.0, 30.0, 280.0));
}

#[test]
fn grid_spans_margins_and_child_alignment_track_resized_cells() {
    let mut form = form(
        "<Grid Spacing='10'><Grid.RowDefinitions><RowDefinition Height='40'/><RowDefinition Height='*'/></Grid.RowDefinitions><Grid.ColumnDefinitions><ColumnDefinition Width='80'/><ColumnDefinition Width='*'/></Grid.ColumnDefinitions><Border x:Name='Header' Grid.ColumnSpan='2' Margin='5'><Grid/></Border><TextBox x:Name='Editor' Grid.Row='1' Grid.Column='1' Width='100' MaxHeight='30' HorizontalAlignment='Right' VerticalAlignment='Bottom'/></Grid>",
        Size::new(400.0, 300.0),
    );
    assert_rect(bounds(&form, "Header"), Rect::new(5.0, 5.0, 390.0, 30.0));
    assert_rect(
        bounds(&form, "Editor"),
        Rect::new(300.0, 270.0, 100.0, 30.0),
    );
    form.update(Size::new(600.0, 400.0), 1.0).unwrap();
    assert_rect(bounds(&form, "Header"), Rect::new(5.0, 5.0, 590.0, 30.0));
    assert_rect(
        bounds(&form, "Editor"),
        Rect::new(500.0, 370.0, 100.0, 30.0),
    );
}

#[test]
fn scroll_viewer_clips_two_axes_and_reclamps_on_viewport_resize() {
    let mut form = form(
        "<ScrollViewer x:Name='Scroll' ScrollBarPlacement='Overlay' Width='200' Height='100' HorizontalScrollBarVisibility='Auto' VerticalScrollBarVisibility='Auto'><Border x:Name='Content' Width='500' Height='400' Background='#FFEEEEEE'><Grid/></Border></ScrollViewer>",
        Size::new(400.0, 300.0),
    );
    let scroll = form.find_name("Scroll").unwrap();
    let content = form.find_name("Content").unwrap();
    form.ui
        .scroll_to_point(scroll, Point::new(999.0, 999.0))
        .unwrap();
    form.update(Size::new(400.0, 300.0), 1.0).unwrap();
    assert_eq!(
        form.ui.scroll_offset(scroll),
        Some(Point::new(300.0, 300.0))
    );
    assert_rect(
        bounds(&form, "Content"),
        Rect::new(-300.0, -300.0, 500.0, 400.0),
    );
    assert_rect(
        form.ui.runtime.clip(content).unwrap(),
        Rect::new(0.0, 0.0, 200.0, 100.0),
    );
    let mut style = form
        .ui
        .runtime
        .tree()
        .node(scroll)
        .unwrap()
        .props
        .style
        .clone();
    style.width = Length::Px(300.0);
    style.height = Length::Px(150.0);
    form.ui
        .runtime
        .apply(Mutation::SetStyle {
            node: scroll,
            style,
        })
        .unwrap();
    form.update(Size::new(400.0, 300.0), 1.0).unwrap();
    assert_eq!(
        form.ui.scroll_offset(scroll),
        Some(Point::new(200.0, 250.0))
    );
    assert_rect(
        form.ui.runtime.clip(content).unwrap(),
        Rect::new(0.0, 0.0, 300.0, 150.0),
    );
}

#[test]
fn wrap_panel_reflows_real_xaml_children_at_the_available_width() {
    let mut form = form(
        "<Grid><WrapPanel x:Name='Wrap' Orientation='Horizontal' Spacing='5'><Button x:Name='A' Width='80'/><Button x:Name='B' Width='80'/><Button x:Name='C' Width='80'/></WrapPanel></Grid>",
        Size::new(200.0, 120.0),
    );
    assert_rect(bounds(&form, "C"), Rect::new(0.0, 41.0, 80.0, 36.0));
    form.update(Size::new(300.0, 120.0), 1.0).unwrap();
    assert_rect(bounds(&form, "C"), Rect::new(170.0, 0.0, 80.0, 36.0));
}

#[test]
fn idle_form_with_scroll_and_border_does_not_relayout_or_repaint() {
    let size = Size::new(300.0, 200.0);
    let mut form = form(
        "<ScrollViewer><Border Background='#FFEEDDCC' BorderBrush='#FF123456' BorderThickness='1' Height='400'><Grid/></Border></ScrollViewer>",
        size,
    );
    // The first settled frame applies measured content extents.
    form.update(size, 1.0).unwrap();
    let before = form.ui.stats();
    for _ in 0..3 {
        form.update(size, 1.0).unwrap();
    }
    let after = form.ui.stats();
    assert_eq!(before.layout_passes, after.layout_passes);
    assert_eq!(before.paint_passes, after.paint_passes);
}

#[test]
fn hidden_retains_space_but_collapsed_removes_and_restores_layout_and_identity() {
    let size = Size::new(300.0, 200.0);
    let mut form = form(
        "<StackPanel Spacing='0'><Border x:Name='First' Height='30' Visibility='Hidden'><Grid/></Border><Border x:Name='Collapsed' Height='40' Visibility='Collapsed'><Grid/></Border><Border x:Name='Last' Height='50'><Grid/></Border></StackPanel>",
        size,
    );
    let first = form.find_name("First").unwrap();
    let collapsed = form.find_name("Collapsed").unwrap();
    assert!(form.ui.runtime.bounds(first).is_none());
    assert!(form.ui.runtime.bounds(collapsed).is_none());
    assert_rect(bounds(&form, "Last"), Rect::new(0.0, 30.0, 300.0, 50.0));
    let mut props = form
        .ui
        .runtime
        .tree()
        .node(collapsed)
        .unwrap()
        .props
        .clone();
    props.visible = true;
    props.collapsed = false;
    form.ui
        .runtime
        .apply(Mutation::SetProps {
            node: collapsed,
            props,
        })
        .unwrap();
    form.update(size, 1.0).unwrap();
    assert_eq!(form.find_name("Collapsed"), Some(collapsed));
    assert_rect(
        bounds(&form, "Collapsed"),
        Rect::new(0.0, 30.0, 300.0, 40.0),
    );
    assert_rect(bounds(&form, "Last"), Rect::new(0.0, 70.0, 300.0, 50.0));
}

#[test]
fn inset_axes_clip_and_reveal_the_actual_bottom_right_corner() {
    let size = Size::new(400., 300.);
    let mut form = form(
        "<ScrollViewer x:Name='Scroll' Width='200' Height='100'><Border x:Name='Content' Width='500' Height='400'><Grid/></Border></ScrollViewer>",
        size,
    );
    let id = form.find_name("Scroll").unwrap();
    let content = form.find_name("Content").unwrap();
    let inner = Rect::new(0., 0., 186., 86.);
    assert_eq!(form.ui.scroll_viewport(id), Some(inner));
    assert_eq!(form.ui.runtime.clip(content), Some(inner));
    assert_eq!(form.ui.runtime.hit_test(Point::new(188., 40.)), Some(id));
    form.ui
        .scroll_rect_into_view(id, Rect::new(496., 395., 4., 5.))
        .unwrap();
    form.update(size, 1.).unwrap();
    assert_eq!(form.ui.scroll_offset(id), Some(Point::new(314., 314.)));
    assert_rect(
        bounds(&form, "Content"),
        Rect::new(-314., -314., 500., 400.),
    );
    let mut style = form.ui.runtime.tree().node(id).unwrap().props.style.clone();
    style.width = Length::Px(500.);
    style.height = Length::Px(400.);
    form.ui
        .runtime
        .apply(Mutation::SetStyle { node: id, style })
        .unwrap();
    form.update(Size::new(520., 420.), 1.).unwrap();
    assert_eq!(form.ui.scroll_offset(id), Some(Point::ZERO));
    assert_eq!(
        form.ui.runtime.clip(content),
        Some(Rect::new(0., 0., 500., 400.))
    );
}

#[test]
fn compiled_panes_keep_inputs_out_of_the_scroll_track_at_minimum_width() {
    let mut form = Form::new_with_model(
        crate::generated_batch::window_definition(),
        false,
        Some(crate::batch_model::model().unwrap()),
    )
    .unwrap();
    let size = Size::new(1120., 724.);
    form.update(size, 1.).unwrap();
    let host = form.find_name("Workspace").unwrap();
    let message = form.find_name("Message").unwrap();
    let stack = form.ui.runtime.tree().parent(message).unwrap();
    let content = form.ui.runtime.tree().parent(stack).unwrap();
    let id = form.ui.runtime.tree().parent(content).unwrap();
    for ratio in [0., 0.43, 0., 0.6] {
        form.ui.set_split_ratio(host, ratio).unwrap();
        form.update(size, 1.).unwrap();
        let outer = form.ui.runtime.bounds(id).unwrap();
        let inner = form.ui.scroll_viewport(id).unwrap();
        assert_eq!(outer.width - inner.width, 14.);
        for name in [
            "Message",
            "BatchCode",
            "DetailsButton",
            "QuickConfirm",
            "Progress",
        ] {
            let item = bounds(&form, name);
            assert!(
                item.x + item.width <= inner.x + inner.width + 0.01,
                "{ratio} {name} {item:?} {inner:?}"
            );
        }
        let button = bounds(&form, "DetailsButton");
        let link = bounds(&form, "QuickConfirm");
        assert_eq!(link.y >= button.y + button.height, ratio == 0.);
        assert_eq!(form.find_name("Message"), Some(message));
        let before = form.ui.stats().layout_passes;
        form.update(size, 1.).unwrap();
        assert_eq!(form.ui.stats().layout_passes, before);
    }
}

#[test]
fn inset_nested_viewers_resolve_reflow_and_reveal_in_one_frame() {
    let size = Size::new(360., 240.);
    let mut form = form(
        "<ScrollViewer x:Name='Outer' Width='300' Height='140' HorizontalScrollBarVisibility='Disabled'><StackPanel><Border Height='180'><Grid/></Border><ScrollViewer x:Name='Inner' Height='110' HorizontalScrollBarVisibility='Disabled'><StackPanel><Border Height='180'><Grid/></Border><TextBox x:Name='Editor' Text='Last'/></StackPanel></ScrollViewer></StackPanel></ScrollViewer>",
        size,
    );
    let editor = form.find_name("Editor").unwrap();
    assert_eq!(bounds(&form, "Inner").width, 286.);
    assert_eq!(bounds(&form, "Editor").width, 272.);
    assert!(form.ui.bring_into_view(editor).unwrap());
    form.update(size, 1.).unwrap();
    let target = bounds(&form, "Editor");
    assert_eq!(
        form.ui.runtime.clip(editor).unwrap().intersection(target),
        Some(target)
    );
    assert!(!form.ui.bring_into_view(editor).unwrap());
}

fn scrolling_sample(stacked: bool) -> rust_desktop_ui_xaml::WindowDefinition {
    let orientation = if stacked { "Vertical" } else { "Horizontal" };
    rust_desktop_ui_xaml::parse(&format!(
        r#"<Window xmlns="urn:rust-ui-engine:ui" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" Width="720" Height="304" Padding="16">
        <SplitContainer x:Name="Panes" Orientation="{orientation}" DividerWidth="12">
          <GroupBox Header="Карточка" Appearance="Card">
            <ScrollViewer x:Name="Fields" HorizontalScrollBarVisibility="Disabled">
              <StackPanel Spacing="8">
                <TextBlock Text="Название"/>
                <TextBox x:Name="Title" Text="Городской архив"/>
                <TextBlock Text="Раздел"/>
                <TextBox Text="Архитектура"/>
                <TextBlock Text="Автор"/>
                <TextBox Text="Наталья Власова"/>
                <TextBlock Text="Номер выпуска"/>
                <TextBox Text="12"/>
                <CheckBox Content="Доступно для печати"/>
              </StackPanel>
            </ScrollViewer>
          </GroupBox>
          <GroupBox Header="Содержимое" Appearance="Card">
            <ScrollViewer x:Name="Preview">
              <StackPanel Width="460" Spacing="12">
                <TextBox Text="Городской архив · Архитектура"/>
                <TextBlock Text="01     Планы городских кварталов"/>
                <TextBlock Text="02     Мосты и набережные"/>
                <TextBlock Text="03     Улицы и переулки"/>
                <TextBlock Text="04     Театры и музеи"/>
                <TextBlock Text="05     Дома и площади"/>
                <TextBlock Text="06     Чертежи зданий"/>
                <TextBlock Text="07     Оглавление"/>
                <TextBox x:Name="Last" Text="Приложение"/>
              </StackPanel>
            </ScrollViewer>
          </GroupBox>
        </SplitContainer>
        </Window>"#
    )).unwrap()
}

#[test]
#[ignore = "requires a hardware GPU adapter"]
fn render_scroll_and_splitter_states() {
    use rust_desktop_ui_core::{InputEvent, PointerButton};
    use rust_desktop_ui_images::encode_bitmap_png;
    use rust_desktop_ui_render_wgpu::OffscreenRenderer;
    use rust_desktop_ui_xaml::Theme;
    let mut gpu = pollster::block_on(OffscreenRenderer::new()).unwrap();
    eprintln!("GPU {:?}", gpu.adapter_info());
    let output = std::env::var_os("UI_VISUAL_FRAME_DIR")
        .map(|dir| std::path::PathBuf::from(dir).join("scroll"));
    if let Some(dir) = &output {
        std::fs::create_dir_all(dir).unwrap();
    }
    for (mode, variant) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
        for state in [
            "batch", "panes", "hover", "drag", "end", "split", "resize", "stacked",
        ] {
            let (mut window, model, size) = match state {
                "batch" => (
                    crate::generated_batch::window_definition(),
                    Some(crate::batch_model::model().unwrap()),
                    Size::new(1120., 724.),
                ),
                "stacked" => (scrolling_sample(true), None, Size::new(440., 536.)),
                _ => (scrolling_sample(false), None, Size::new(720., 304.)),
            };
            window.theme = mode;
            let mut form = Form::new_with_model(window, false, model).unwrap();
            form.ui.set_visual_transitions(false);
            form.ui.dispatch(InputEvent::WindowFocused(true)).unwrap();
            form.update(size, 1.).unwrap();
            if state == "end" {
                for name in ["Fields", "Preview"] {
                    form.ui
                        .scroll_to_point(form.find_name(name).unwrap(), Point::new(1000., 1000.))
                        .unwrap();
                }
            }
            if matches!(state, "hover" | "drag" | "split" | "resize" | "stacked") {
                let position = if matches!(state, "hover" | "drag") {
                    let b = bounds(&form, "Fields");
                    Point::new(b.x + b.width - 6., b.y + 21.)
                } else {
                    let b = bounds(&form, "Panes");
                    Point::new(b.x + b.width / 2., b.y + b.height / 2.)
                };
                form.ui
                    .dispatch(InputEvent::PointerMoved { position })
                    .unwrap();
                if matches!(state, "resize" | "drag") {
                    form.ui
                        .dispatch(InputEvent::PointerDown {
                            position,
                            button: PointerButton::Primary,
                            modifiers: Default::default(),
                        })
                        .unwrap();
                    assert!(form.ui.runtime.captured().is_some(), "{state}");
                    let position = if state == "drag" {
                        Point::new(position.x, position.y + 32.)
                    } else {
                        Point::new(position.x - 50., position.y)
                    };
                    form.ui
                        .dispatch(InputEvent::PointerMoved { position })
                        .unwrap();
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
                if state != "batch" {
                    let outer = bounds(&form, "Fields");
                    let inner = form
                        .ui
                        .scroll_viewport(form.find_name("Fields").unwrap())
                        .unwrap();
                    assert_eq!(outer.width - inner.width, 14.);
                    let title = bounds(&form, "Title");
                    assert!((title.x + title.width - inner.x - inner.width).abs() < 0.05);
                    let sample = |x: f32, y: f32| -> [u8; 3] {
                        let i = (((y * scale) as u32 * bitmap.width() + (x * scale) as u32) * 4)
                            as usize;
                        bitmap.pixels()[i..i + 3].try_into().unwrap()
                    };
                    let check = |x, y, color: rust_desktop_ui_core::Color| {
                        let rgb = sample(x, y);
                        assert!(
                            rgb.iter()
                                .zip([color.r, color.g, color.b])
                                .all(|(byte, v)| byte.abs_diff((v * 255.).round() as u8) <= 2),
                            "{state} {variant} {scale} at {x},{y} {rgb:?}"
                        );
                    };
                    let theme = form.ui.theme();
                    if state == "panes" {
                        // The track belongs to the card, clear of the field and its border.
                        let x = inner.x + inner.width;
                        let y = title.y + 4.;
                        assert_eq!(sample(x + 2., y), sample(x + 11., y));
                        assert_ne!(sample(x + 7., y), sample(x + 2., y));
                    }
                    if matches!(state, "hover" | "drag") {
                        check(
                            inner.x + inner.width + 7.,
                            outer.y + 49.,
                            if state == "hover" {
                                theme.tokens().muted
                            } else {
                                theme.tokens().focus
                            },
                        );
                    }
                    if matches!(state, "split" | "resize" | "stacked") {
                        let host = form.find_name("Panes").unwrap();
                        let divider = form.ui.runtime.tree().children(host).unwrap()[1];
                        let b = form.ui.runtime.bounds(divider).unwrap();
                        check(
                            b.x + b.width * 0.5,
                            b.y + b.height * 0.5,
                            theme.tokens().focus,
                        );
                    }
                    if state == "end" {
                        let last = bounds(&form, "Last");
                        let visible = form
                            .ui
                            .scroll_viewport(form.find_name("Preview").unwrap())
                            .unwrap();
                        assert!((last.x + last.width - visible.x - visible.width).abs() < 0.05);
                        assert!((last.y + last.height - visible.y - visible.height).abs() < 0.05);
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

#[test]
fn scroll_auto_extent_includes_wide_descendants_and_hidden_but_not_collapsed_content() {
    let size = Size::new(400.0, 300.0);
    let mut form = form(
        "<ScrollViewer x:Name='Scroll' ScrollBarPlacement='Overlay' Width='200' Height='100'><StackPanel><Border x:Name='Wide' Width='500' Height='400' Visibility='Hidden'><Grid/></Border></StackPanel></ScrollViewer>",
        size,
    );
    let scroll = form.find_name("Scroll").unwrap();
    let wide = form.find_name("Wide").unwrap();
    form.ui
        .scroll_to_point(scroll, Point::new(999.0, 999.0))
        .unwrap();
    form.update(size, 1.0).unwrap();
    assert_eq!(
        form.ui.scroll_offset(scroll),
        Some(Point::new(300.0, 300.0))
    );
    let mut props = form.ui.runtime.tree().node(wide).unwrap().props.clone();
    props.collapsed = true;
    form.ui
        .runtime
        .apply(Mutation::SetProps { node: wide, props })
        .unwrap();
    form.update(size, 1.0).unwrap();
    assert_eq!(form.ui.scroll_offset(scroll), Some(Point::ZERO));
}

#[test]
fn collapsed_ancestor_restores_hidden_descendants_without_recreating_them() {
    let size = Size::new(300.0, 200.0);
    let mut form = form(
        "<StackPanel Spacing='0'><StackPanel x:Name='Parent' Visibility='Collapsed' Spacing='0'><Border x:Name='Hidden' Height='30' Visibility='Hidden'><Grid/></Border><TextBox x:Name='Editor' Height='40'/></StackPanel><Border x:Name='Last' Height='50'><Grid/></Border></StackPanel>",
        size,
    );
    let parent = form.find_name("Parent").unwrap();
    let hidden = form.find_name("Hidden").unwrap();
    let editor = form.find_name("Editor").unwrap();
    assert!(form.ui.runtime.bounds(editor).is_none());
    assert_rect(bounds(&form, "Last"), Rect::new(0.0, 0.0, 300.0, 50.0));
    let mut props = form.ui.runtime.tree().node(parent).unwrap().props.clone();
    props.visible = true;
    props.collapsed = false;
    form.ui
        .runtime
        .apply(Mutation::SetProps {
            node: parent,
            props,
        })
        .unwrap();
    form.update(size, 1.0).unwrap();
    assert_eq!(form.find_name("Editor"), Some(editor));
    assert_eq!(form.find_name("Hidden"), Some(hidden));
    assert!(form.ui.runtime.bounds(hidden).is_none());
    assert_rect(
        form.ui.runtime.layout_bounds(hidden).unwrap(),
        Rect::new(0.0, 0.0, 300.0, 30.0),
    );
    assert_rect(bounds(&form, "Editor"), Rect::new(0.0, 30.0, 300.0, 40.0));
    assert_rect(bounds(&form, "Last"), Rect::new(0.0, 70.0, 300.0, 50.0));
}
