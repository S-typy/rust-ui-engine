use crate::form::Form;
use rust_desktop_ui_controls::{BindingContext, DataValue, ImageFormat, ImageSource};
use rust_desktop_ui_core::{Length, Mutation, Size};
use rust_desktop_ui_platform_winit::DesktopApp;
use rust_desktop_ui_xaml::ThemeDensity;
use std::{cell::RefCell, rc::Rc};

fn definition(content: &str) -> rust_desktop_ui_xaml::WindowDefinition {
    rust_desktop_ui_xaml::parse(&format!("<Window xmlns='urn:rust-ui-engine:ui' xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml' Padding='0' Width='800' Height='1000'>{content}</Window>")).unwrap()
}
fn frame(form: &mut Form) {
    form.update(Size::new(800.0, 1000.0), 1.0).unwrap();
}
fn height(form: &Form, name: &str) -> f32 {
    form.ui
        .runtime
        .bounds(form.find_name(name).unwrap())
        .unwrap()
        .height
}

#[test]
fn default_xaml_control_heights_follow_initial_and_live_density() {
    let content = "<StackPanel><TextBox x:Name='Message' Text='Draft'/><Button x:Name='B' Content='Button'/><ToggleButton x:Name='T' Content='Toggle'/><CheckBox x:Name='C' Content='Check'/><RadioButton x:Name='R' Content='Radio'/><ComboBox x:Name='Combo'/><ButtonEdit x:Name='Buttons'><ButtonEdit.Buttons><EditorButton Command='Clear' Content='Clear'/></ButtonEdit.Buttons></ButtonEdit><SpinBox x:Name='Spin' Value='3'/><DateEdit x:Name='Date' Value='2026-10-16'/><TimeEdit x:Name='Time' Value='09:30'/></StackPanel>";
    for (density, expected) in [
        (ThemeDensity::Comfortable, 36.0),
        (ThemeDensity::Compact, 28.0),
        (ThemeDensity::Touch, 44.0),
    ] {
        let mut definition = definition(content);
        definition.density = density;
        let mut form = Form::new(definition, false).unwrap();
        frame(&mut form);
        for name in [
            "Message", "B", "T", "Combo", "Buttons", "Spin", "Date", "Time",
        ] {
            assert_eq!(height(&form, name), expected, "{name}");
        }
        for name in ["C", "R"] {
            assert_eq!(height(&form, name), expected - 4.0, "{name}");
        }
        let editor = form.find_name("Message").unwrap();
        form.ui.set_text(editor, "Uncommitted draft").unwrap();
        for (command, expected) in [("Touch", 44.0), ("Compact", 28.0), ("Comfortable", 36.0)] {
            assert!(form.ui.commands_mut().activate(&command.into()));
            frame(&mut form);
            for name in [
                "Message", "B", "T", "Combo", "Buttons", "Spin", "Date", "Time",
            ] {
                assert_eq!(height(&form, name), expected, "{name}: {command}");
            }
            assert_eq!(
                form.ui.document(editor).unwrap().text(),
                "Uncommitted draft"
            );
        }
    }
}

#[test]
fn explicit_bound_and_runtime_overridden_heights_survive_density_switch() {
    let context = Rc::new(RefCell::new(
        BindingContext::new(DataValue::object([("Height", 58.0.into())])).unwrap(),
    ));
    let mut form = Form::new_with_model(definition("<StackPanel><TextBox x:Name='Message'/><Button x:Name='Explicit' Content='Explicit' Height='62'/><Button x:Name='Bound' Content='Bound' Height='{Binding Height}'/><Button x:Name='Runtime' Content='Override'/></StackPanel>"), false, Some(context)).unwrap();
    frame(&mut form);
    let runtime = form.find_name("Runtime").unwrap();
    let mut style = form
        .ui
        .runtime
        .tree()
        .node(runtime)
        .unwrap()
        .props
        .style
        .clone();
    style.height = Length::Px(73.0);
    form.ui
        .runtime
        .apply(Mutation::SetStyle {
            node: runtime,
            style,
        })
        .unwrap();
    for command in ["Touch", "Compact", "Comfortable"] {
        form.ui.commands_mut().activate(&command.into());
        frame(&mut form);
        assert_eq!(height(&form, "Explicit"), 62.0);
        assert_eq!(height(&form, "Bound"), 58.0);
        assert_eq!(height(&form, "Runtime"), 73.0);
    }
}

#[test]
fn xaml_image_auto_axes_follow_late_resource_and_preserve_explicit_height() {
    let mut form = Form::new(definition("<StackPanel><Image x:Name='Natural' Source='Late'/><Image x:Name='FixedHeight' Source='Late' Height='40'/><TextBox x:Name='Message'/></StackPanel>"), false).unwrap();
    frame(&mut form);
    let natural = form.find_name("Natural").unwrap();
    let fixed = form.find_name("FixedHeight").unwrap();
    assert_eq!(form.ui.runtime.bounds(natural).unwrap().width, 32.0);
    let source = ImageSource::from_bytes(
        b"<svg width='20' height='10'><rect width='20' height='10' fill='red'/></svg>".to_vec(),
        ImageFormat::Svg,
    )
    .unwrap();
    form.ui.register_image_source("Late", source).unwrap();
    frame(&mut form);
    let rect = form.ui.runtime.bounds(natural).unwrap();
    assert_eq!((rect.width, rect.height), (20.0, 10.0));
    let rect = form.ui.runtime.bounds(fixed).unwrap();
    assert_eq!((rect.width, rect.height), (80.0, 40.0));
}

#[test]
fn image_dimension_bindings_own_axes_even_when_initial_values_equal_intrinsic_size() {
    let context = Rc::new(RefCell::new(
        BindingContext::new(DataValue::object([
            ("Width", 64.0.into()),
            ("Height", 64.0.into()),
        ]))
        .unwrap(),
    ));
    let mut form = Form::new_with_model(definition("<StackPanel><Image x:Name='Image' Source='Compass' Width='{Binding Width}' Height='{Binding Height}'/><TextBox x:Name='Message'/></StackPanel>"), false, Some(context)).unwrap();
    frame(&mut form);
    let id = form.find_name("Image").unwrap();
    let source = ImageSource::from_bytes(
        b"<svg width='20' height='10'><rect width='20' height='10' fill='red'/></svg>".to_vec(),
        ImageFormat::Svg,
    )
    .unwrap();
    form.ui.register_image_source("Compass", source).unwrap();
    frame(&mut form);
    let rect = form.ui.runtime.bounds(id).unwrap();
    assert_eq!((rect.width, rect.height), (64.0, 64.0));
}

#[test]
fn xaml_bar_density_changes_keep_buttons_and_focus_ring_inside_ancestor_clips() {
    use rust_desktop_ui_core::Rect;
    let content = r#"<StackPanel Spacing="12">
        <MenuBar x:Name="Menu"><DropDownButton x:Name="Language" Content="Язык"><MenuItem Header="Светлая" Command="Light"/></DropDownButton></MenuBar>
        <ToolBar x:Name="Tools" Key="document"><Button x:Name="ConfirmButton" Content="Подтвердить" Command="Confirm" Width="150"/><TextBox x:Name="Message" Text="Draft" Width="200"/></ToolBar>
    </StackPanel>"#;
    for density in [
        ThemeDensity::Comfortable,
        ThemeDensity::Touch,
        ThemeDensity::Compact,
    ] {
        let mut definition = definition(content);
        definition.density = density;
        let mut form = Form::new(definition, false).unwrap();
        frame(&mut form);
        let editor = form.find_name("Message").unwrap();
        let menu = form.find_name("Language").unwrap();
        form.ui.set_text(editor, "Retained draft").unwrap();
        form.ui.runtime.apply(Mutation::Focus(Some(menu))).unwrap();
        for command in ["Touch", "Compact", "Comfortable", "Touch"] {
            assert!(form.ui.commands_mut().activate(&command.into()));
            frame(&mut form);
            let expected = form.ui.theme().tokens().control_height;
            assert_eq!(height(&form, "Menu"), expected, "{command}");
            assert_eq!(height(&form, "Tools"), expected + 8.0, "{command}");
            for name in ["Language", "ConfirmButton", "Message"] {
                let id = form.find_name(name).unwrap();
                let bounds = form.ui.runtime.bounds(id).unwrap();
                let clip = form.ui.runtime.clip(id).unwrap();
                assert_eq!(bounds.intersection(clip), Some(bounds), "{name}: {command}");
                assert_eq!(bounds.height, expected, "{name}: {command}");
            }
            let bounds = form.ui.runtime.bounds(menu).unwrap();
            let focus = Rect::new(
                bounds.x + 2.0,
                bounds.y + 2.0,
                bounds.width - 4.0,
                bounds.height - 4.0,
            );
            let ring = form
                .ui
                .scene()
                .rounded_rectangles
                .iter()
                .find(|shape| shape.bounds == focus && shape.stroke_width == Some(2.0))
                .expect("focused menu header must paint its complete focus ring");
            assert_eq!(ring.bounds.intersection(ring.clip), Some(ring.bounds));
            assert_eq!(form.ui.runtime.focused(), Some(menu));
            assert_eq!(form.find_name("Message"), Some(editor));
            assert_eq!(form.ui.document(editor).unwrap().text(), "Retained draft");
        }
    }
}

#[test]
fn xaml_bars_preserve_explicit_bound_and_runtime_heights_when_density_changes() {
    let context = Rc::new(RefCell::new(
        BindingContext::new(DataValue::object([("BarHeight", 58.0.into())])).unwrap(),
    ));
    let content = r#"<StackPanel>
        <MenuBar x:Name="ExplicitMenu" Height="20"><DropDownButton x:Name="ClippedHeader" Content="Меню"><MenuItem Header="Светлая" Command="Light"/></DropDownButton></MenuBar>
        <MenuBar x:Name="RuntimeMenu"><DropDownButton Content="Меню"><MenuItem Header="Светлая" Command="Light"/></DropDownButton></MenuBar>
        <MenuBar x:Name="BoundMenu" Height="{Binding BarHeight}"><DropDownButton Content="Меню"><MenuItem Header="Светлая" Command="Light"/></DropDownButton></MenuBar>
        <ToolBar x:Name="ExplicitTools" Key="explicit" Height="62"><Button Content="Светлая" Command="Light" Width="100"/></ToolBar>
        <ToolBar x:Name="RuntimeTools" Key="runtime"><Button Content="Светлая" Command="Light" Width="100"/></ToolBar>
        <ToolBar x:Name="BoundTools" Key="bound" Height="{Binding BarHeight}"><Button Content="Светлая" Command="Light" Width="100"/></ToolBar>
        <TextBox x:Name="Message"/>
    </StackPanel>"#;
    let mut form = Form::new_with_model(definition(content), false, Some(context.clone())).unwrap();
    frame(&mut form);
    for name in ["RuntimeMenu", "RuntimeTools"] {
        let node = form.find_name(name).unwrap();
        let mut style = form
            .ui
            .runtime
            .tree()
            .node(node)
            .unwrap()
            .props
            .style
            .clone();
        style.height = Length::Px(73.0);
        form.ui
            .runtime
            .apply(Mutation::SetStyle { node, style })
            .unwrap();
    }
    for command in ["Touch", "Compact", "Comfortable"] {
        form.ui.commands_mut().activate(&command.into());
        frame(&mut form);
        for (name, expected) in [
            ("ExplicitMenu", 20.0),
            ("ExplicitTools", 62.0),
            ("BoundMenu", 58.0),
            ("BoundTools", 58.0),
            ("RuntimeMenu", 73.0),
            ("RuntimeTools", 73.0),
        ] {
            assert_eq!(height(&form, name), expected, "{name}: {command}");
        }
        let header = form.find_name("ClippedHeader").unwrap();
        let bounds = form.ui.runtime.bounds(header).unwrap();
        let clip = form.ui.runtime.clip(header).unwrap();
        assert!(bounds.intersection(clip).unwrap().height < bounds.height);
    }
    context.borrow_mut().set("BarHeight", 68.0.into()).unwrap();
    frame(&mut form);
    assert_eq!(height(&form, "BoundMenu"), 68.0);
    assert_eq!(height(&form, "BoundTools"), 68.0);
}

#[test]
fn density_switch_keeps_short_lists_fitted_and_respects_the_explicit_viewport() {
    let definition = definition(
        r#"<StackPanel>
      <TextBox x:Name="Message" Text="draft"/>
      <ListBox x:Name="Short"><ListBoxItem Value="A" Content="A"/><ListBoxItem Value="B" Content="B"/></ListBox>
      <ListBox x:Name="Fixed" Height="171"><ListBoxItem Value="X" Content="X"/></ListBox>
      <ListBox x:Name="Other"/>
    </StackPanel>"#,
    );
    let mut form = Form::new(definition, false).unwrap();
    frame(&mut form);
    let list = form.find_name("Short").unwrap();
    let other = form.find_name("Other").unwrap();
    let editor = form.find_name("Message").unwrap();
    form.ui.set_text(editor, "Несохранённое значение").unwrap();
    form.ui.set_list_item_height(list, "A", Some(42.)).unwrap();
    for (command, row) in [
        ("Compact", 24.),
        ("Compact", 24.),
        ("Touch", 40.),
        ("Comfortable", 32.),
    ] {
        assert!(form.ui.commands_mut().activate(&command.into()));
        frame(&mut form);
        assert_eq!(height(&form, "Short"), 42. + row + 8.);
        assert_eq!(height(&form, "Fixed"), 171.);
        assert_eq!(height(&form, "Other"), row + 8.);
        assert_eq!(
            form.ui.document(editor).unwrap().text(),
            "Несохранённое значение"
        );
        for item in ["Compact", "Touch", "Comfortable"] {
            assert_eq!(
                form.ui.commands().checked(&item.into()),
                Some(item == command)
            );
        }
    }
    form.ui
        .set_selection_items(
            other,
            (1..=12)
                .map(|id| rust_desktop_ui_controls::SelectionItem::new(id.to_string(), "Value"))
                .collect(),
        )
        .unwrap();
    frame(&mut form);
    assert_eq!(height(&form, "Other"), 5. * 32. + 8.);
    let mut style = form
        .ui
        .runtime
        .tree()
        .node(other)
        .unwrap()
        .props
        .style
        .clone();
    style.height = Length::Px(197.);
    form.ui
        .runtime
        .apply(Mutation::SetStyle { node: other, style })
        .unwrap();
    form.ui.commands_mut().activate(&"Compact".into());
    frame(&mut form);
    assert_eq!(height(&form, "Other"), 197.);
}

#[test]
fn density_switch_reflows_existing_group_and_tab_headers_without_remounting() {
    let mut form = Form::new_with_model(
        crate::generated_groups::window_definition(),
        false,
        Some(crate::forms_model::model().unwrap()),
    )
    .unwrap();
    let editor = form.find_name("TabReferenceEditor").unwrap();
    let tabs = form.find_name("DocumentTabs").unwrap();
    let first = form.ui.tab_order(tabs).unwrap()[0];
    let group = form.find_name("PrimaryGroup").unwrap();
    let header = form.ui.runtime.tree().children(group).unwrap()[0];
    form.ui.set_text(editor, "D-27").unwrap();
    for (command, expected) in [("Touch", 56.), ("Compact", 36.), ("Comfortable", 48.)] {
        form.ui.commands_mut().activate(&command.into());
        form.update(Size::new(1200., 880.), 1.25).unwrap();
        assert_eq!(form.ui.runtime.bounds(header).unwrap().height, expected);
        assert_eq!(form.ui.runtime.bounds(first).unwrap().height, expected);
        assert_eq!(form.ui.document(editor).unwrap().text(), "D-27");
    }
}

fn bar_trigger(form: &Form, label: &str) -> rust_desktop_ui_core::WidgetId {
    form.ui
        .semantics()
        .iter()
        .find(|n| n.label == label)
        .expect("visible bar action")
        .id
}

#[test]
fn command_bar_repeated_reflow_preserves_order_editor_and_group_rules() {
    use rust_desktop_ui_controls::{ButtonChrome, SemanticAction};
    use rust_desktop_ui_core::Axis;
    let mut form = Form::new(command_bars_fixture(), false).unwrap();
    let wide = Size::new(868., 340.);
    let narrow = Size::new(440., 340.);
    form.update(wide, 1.).unwrap();
    let editor = form.find_name("Message").unwrap();
    let first = form.find_name("FirstDivider").unwrap();
    let second = form.find_name("SecondDivider").unwrap();
    let accept = form.find_name("Accept").unwrap();
    let pin = form.find_name("Pinned").unwrap();
    assert_eq!(form.ui.button_chrome(accept), Some(ButtonChrome::Flat));
    form.ui.set_text(editor, "Несохранённая строка").unwrap();
    form.ui
        .runtime
        .apply(Mutation::Focus(Some(editor)))
        .unwrap();
    let bounds = |f: &Form, id| f.ui.runtime.bounds(id).unwrap();
    let host = form.ui.runtime.tree().parent(editor).unwrap();
    for width in [676., 440., 620., 360., 440.] {
        form.update(Size::new(width, 340.), 1.25).unwrap();
    }
    let more = bar_trigger(&form, "Другие команды");
    assert_eq!(form.ui.runtime.focused(), Some(more));
    form.ui
        .perform_action(more, SemanticAction::Activate, None)
        .unwrap();
    form.update(narrow, 1.25).unwrap();
    assert!(!form.ui.is_enabled(first));
    assert_eq!(
        form.ui.separator_settings(second).unwrap().orientation,
        Axis::Horizontal
    );
    let b = bounds(&form, editor);
    assert_eq!(
        b.intersection(form.ui.runtime.clip(editor).unwrap()),
        Some(b)
    );
    let mut previous = b;
    for name in ["SecondDivider", "Day", "Night", "Large"] {
        let item = bounds(&form, form.find_name(name).unwrap());
        assert!(
            item.y >= previous.y + previous.height && (item.width - b.width).abs() < 0.01,
            "{name}: {item:?}"
        );
        previous = item;
    }
    form.ui
        .runtime
        .apply(Mutation::Focus(Some(editor)))
        .unwrap();
    assert_eq!(
        form.ui.document(editor).unwrap().text(),
        "Несохранённая строка"
    );
    form.ui.text_input("!").unwrap();
    let edited = form.ui.document(editor).unwrap().text().to_owned();
    assert!(edited.contains('!'));
    form.update(wide, 1.5).unwrap();
    assert!(!form.ui.popup_open());
    assert_eq!(form.ui.runtime.focused(), Some(editor));
    assert_eq!(form.ui.runtime.tree().parent(editor), Some(host));
    assert_eq!(form.ui.document(editor).unwrap().text(), edited);
    assert_eq!(
        form.ui.separator_settings(second).unwrap().orientation,
        Axis::Vertical
    );
    assert!(bounds(&form, accept).x < bounds(&form, pin).x);
    assert!(bounds(&form, pin).x < bounds(&form, editor).x);
    form.update(Size::new(228., 368.), 1.).unwrap();
    form.ui
        .perform_action(more, SemanticAction::Activate, None)
        .unwrap();
    form.ui
        .perform_action(pin, SemanticAction::Activate, None)
        .unwrap();
    assert_eq!(form.ui.commands().checked(&"Pin".into()), Some(true));
    assert_eq!(form.ui.popup_expanded(more), Some(false));
    assert_eq!(form.ui.runtime.focused(), Some(more));
}

#[test]
fn additional_menus_keep_the_named_headers_and_execute_their_commands() {
    use rust_desktop_ui_controls::SemanticAction;
    let mut form = Form::new(command_bars_fixture(), false).unwrap();
    let size = Size::new(260., 340.);
    form.update(size, 1.).unwrap();
    let heading = form.find_name("Style").unwrap();
    assert!(!form.ui.is_enabled(heading));
    let more = bar_trigger(&form, "Другие меню");
    form.ui
        .perform_action(more, SemanticAction::Activate, None)
        .unwrap();
    form.update(size, 1.).unwrap();
    assert!(form.ui.is_enabled(heading));
    form.ui.expand_popup(heading).unwrap();
    form.update(size, 1.).unwrap();
    assert_eq!(form.ui.popup_depth(), 2);
    let focused = form.ui.runtime.focused().unwrap();
    form.ui
        .perform_action(focused, SemanticAction::Activate, None)
        .unwrap();
    assert!(!form.ui.popup_open());
    assert_eq!(form.ui.runtime.focused(), Some(more));
    form.update(Size::new(860., 340.), 1.).unwrap();
    assert_eq!(form.find_name("Style"), Some(heading));
    assert!(form.ui.is_enabled(heading));
}

fn command_bars_fixture() -> rust_desktop_ui_xaml::WindowDefinition {
    definition(
        r#"<StackPanel Spacing="6" Margin="12,10">
        <MenuBar x:Name="Menu">
            <DropDownButton x:Name="Document" Content="Документ">
                <MenuItem Header="Подтвердить" Command="Confirm"/>
                <MenuItem Header="Закрепить" Command="Pin"/>
                <MenuItem Header="Очистить" Command="Clear"/>
            </DropDownButton>
            <DropDownButton x:Name="Style" Content="Оформление">
                <MenuItem Header="Светлая" Command="Light"/>
                <MenuItem Header="Тёмная" Command="Dark"/>
            </DropDownButton>
            <DropDownButton x:Name="Language" Content="Язык">
                <MenuItem Header="Русский" Command="BatchRussian"/>
                <MenuItem Header="English" Command="BatchEnglish"/>
            </DropDownButton>
        </MenuBar>
        <ToolBar x:Name="Tools" Key="document">
            <Button x:Name="Accept" Content="Подтвердить" Icon="Check" Command="Confirm" Width="146"/>
            <ToggleButton x:Name="Pinned" Content="Закрепить" Icon="Pin" Command="Pin" Width="126"/>
            <Separator x:Name="FirstDivider" Width="9" Orientation="Vertical"/>
            <TextBox x:Name="Message" Text="Поиск в документе" Width="214"/>
            <Separator x:Name="SecondDivider" Width="9" Orientation="Vertical"/>
            <Button x:Name="Day" Content="Светлая" Command="Light" Width="96"/>
            <Button x:Name="Night" Content="Тёмная" Command="Dark" Width="96"/>
            <Button x:Name="Large" Content="Крупно" Command="Touch" Width="92"/>
        </ToolBar>
    </StackPanel>"#,
    )
}

#[test]
#[ignore = "requires a hardware GPU adapter"]
fn render_command_bars_visual_states() {
    use rust_desktop_ui_controls::SemanticAction;
    use rust_desktop_ui_core::{InputEvent, Point};
    use rust_desktop_ui_images::encode_bitmap_png;
    use rust_desktop_ui_platform_winit::PlatformEvent;
    use rust_desktop_ui_render_wgpu::OffscreenRenderer;
    use rust_desktop_ui_xaml::Theme;
    let mut gpu = pollster::block_on(OffscreenRenderer::new()).unwrap();
    eprintln!("GPU {:?}", gpu.adapter_info());
    let output = std::env::var_os("UI_VISUAL_FRAME_DIR")
        .map(|dir| std::path::PathBuf::from(dir).join("bars"));
    if let Some(dir) = &output {
        std::fs::create_dir_all(dir).unwrap();
    }
    for (mode, variant) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
        for (state, width, height) in [
            ("batch", 1120., 724.),
            ("bar", 868., 112.),
            ("hover", 868., 112.),
            ("checked", 868., 112.),
            ("menu", 672., 276.),
            ("compact", 440., 128.),
            ("overflow", 440., 340.),
            ("headers", 260., 258.),
            ("touch", 868., 132.),
        ] {
            let (mut window, model) = if state == "batch" {
                (
                    crate::generated_batch::window_definition(),
                    Some(crate::batch_model::model().unwrap()),
                )
            } else {
                (command_bars_fixture(), None)
            };
            window.theme = mode;
            if state == "touch" {
                window.density = ThemeDensity::Touch;
            }
            let size = Size::new(width, height);
            let mut form = Form::new_with_model(window, false, model).unwrap();
            form.ui.set_visual_transitions(false);
            form.event(PlatformEvent::Input(InputEvent::WindowFocused(true)))
                .unwrap();
            form.update(size, 1.).unwrap();
            let id = |name| form.find_name(name).unwrap();
            match state {
                "hover" => {
                    let b = form.ui.runtime.bounds(id("Accept")).unwrap();
                    form.ui
                        .dispatch(InputEvent::PointerMoved {
                            position: Point::new(b.x + 12., b.y + 12.),
                        })
                        .unwrap();
                }
                "checked" => {
                    let accept = id("Accept");
                    form.ui
                        .perform_action(id("Pinned"), SemanticAction::Activate, None)
                        .unwrap();
                    form.ui.set_enabled(accept, false).unwrap();
                }
                "menu" => {
                    form.ui.expand_popup(id("Document")).unwrap();
                }
                "overflow" | "headers" => {
                    let label = if state == "overflow" {
                        "Другие команды"
                    } else {
                        "Другие меню"
                    };
                    let button = bar_trigger(&form, label);
                    form.ui
                        .perform_action(button, SemanticAction::Activate, None)
                        .unwrap();
                    assert_eq!(form.ui.popup_expanded(button), Some(true));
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
                let bounds = |name| {
                    form.ui
                        .runtime
                        .bounds(form.find_name(name).unwrap())
                        .unwrap()
                };
                if matches!(state, "bar" | "hover" | "checked" | "touch") {
                    let b = bounds("Accept");
                    let tools = bounds("Tools");
                    let surface = sample(tools.x + tools.width - 9., tools.y + tools.height * 0.5);
                    assert_eq!(
                        sample(b.x + 7., b.y + 10.) != surface,
                        state == "hover",
                        "{state} {variant} {scale}"
                    );
                    let pin = bounds("Pinned");
                    assert_eq!(
                        sample(pin.x + 6., pin.y + 10.) != surface,
                        state == "checked",
                        "pin {state} {variant} {scale}"
                    );
                    assert!((b.y - tools.y - 4.).abs() < 0.1);
                }
                if state == "menu" {
                    let b = bounds("Document");
                    assert!(matches(
                        // The flyout shadow also covers the bottom pixel of the line.
                        sample(b.x + 20., b.y + b.height - 1.5),
                        theme.tokens().focus
                    ));
                }
                if matches!(state, "overflow" | "headers") {
                    let row = bounds(if state == "overflow" {
                        "Night"
                    } else {
                        "Language"
                    });
                    assert!(
                        matches(
                            sample(row.x + row.width - 30., row.y + 7.),
                            theme.chrome().flyout_surface
                        ),
                        "{state} {variant} {scale}"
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
