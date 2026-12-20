//! One application-owned gallery transferred between retained hosts.
use crate::view::MountedView;
use rust_desktop_ui_controls::{BindingContext, Controls, DataValue, SelectionValidator};
use rust_desktop_ui_controls::{ImageFormat, ImageSource};
use rust_desktop_ui_core::{LayoutStyle, Length, Mutation, Size, WidgetId};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
pub(crate) fn model() -> Result<Rc<RefCell<BindingContext>>, String> {
    BindingContext::new(DataValue::object([("SelectedSample", "blue".into())]))
        .map(|c| Rc::new(RefCell::new(c)))
        .map_err(err)
}
pub(crate) fn register(ui: &mut Controls) -> Result<(), String> {
    for (id, label) in [
        ("GalleryHome", "В рабочую область"),
        ("GalleryRibbon", "В ленту"),
        ("GalleryPopup", "Все образцы"),
        ("GalleryReadOnly", "Только просмотр"),
        ("GalleryGuard", "Проверка красного образца"),
    ] {
        ui.commands_mut().register(id, label);
    }
    // Each swatch is identifiable by both silhouette and colour.
    for (name, sky, light, far, near, sun_x, ridge, foreground) in [
        (
            "GalleryBlue",
            "#82CEFF",
            "#FFF5CB",
            "#347BE1",
            "#164A9D",
            116,
            "M0 66L41 18L72 58L93 36L160 78V86H0Z",
            "M0 76L36 54L85 74L128 45L160 68V88Q160 96 152 96H8Q0 96 0 88Z",
        ),
        (
            "GalleryGreen",
            "#BCEBCB",
            "#FFFFDD",
            "#51BC87",
            "#147763",
            44,
            "M0 56Q38 86 82 48T160 39V85H0Z",
            "M0 48Q40 35 85 60T160 59V88Q160 96 152 96H8Q0 96 0 88Z",
        ),
        (
            "GalleryRed",
            "#FFA99B",
            "#FFE3B8",
            "#DC535B",
            "#932C51",
            75,
            "M0 63L42 33L60 42L88 26L114 54L160 37V84H0Z",
            "M0 75L49 48L95 73L138 52L160 63V88Q160 96 152 96H8Q0 96 0 88Z",
        ),
        (
            "GallerySky",
            "#78BDFA",
            "#FFF5C9",
            "#DFEEFF",
            "#FFFFFF",
            110,
            "M0 52Q10 37 26 44C34 15 73 17 79 46Q96 33 112 56L160 67V88H0Z",
            "M0 77Q22 54 48 69Q61 49 85 59C101 28 142 30 147 58L160 60V88Q160 96 152 96H8Q0 96 0 88Z",
        ),
        (
            "GalleryForest",
            "#98DCD5",
            "#FFF6BB",
            "#389489",
            "#11564F",
            48,
            "M0 65L21 23L40 57L60 31L77 57L110 14L135 61L151 38L160 51V84H0Z",
            "M0 72L31 36L48 71L79 25L105 70L130 40L160 78V88Q160 96 152 96H8Q0 96 0 88Z",
        ),
        (
            "GalleryCoral",
            "#FFD4B6",
            "#FF8765",
            "#FF937E",
            "#D7486E",
            81,
            "M0 53Q25 37 80 54T160 46V86H0Z",
            "M0 72Q55 92 111 63Q137 50 160 62V88Q160 96 152 96H8Q0 96 0 88Z",
        ),
    ] {
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="480" height="288" viewBox="0 0 160 96">
            <rect width="160" height="96" rx="8" fill="{sky}"/>
            <circle cx="{sun_x}" cy="26" r="13" fill="{light}"/>
            <path d="{ridge}" fill="{far}"/>
            <path d="{foreground}" fill="{near}"/>
        </svg>"#
        );
        ui.register_image_source(
            name,
            ImageSource::from_bytes(svg.into_bytes(), ImageFormat::Svg).map_err(err)?,
        )
        .map_err(err)?;
    }
    Ok(())
}
fn show(ui: &mut Controls, id: WidgetId, visible: bool) -> Result<(), String> {
    let mut props = ui
        .runtime
        .tree()
        .node(id)
        .ok_or("Missing gallery view")?
        .props
        .clone();
    if props.visible != visible || props.collapsed == visible {
        props.visible = visible;
        props.collapsed = !visible;
        ui.runtime
            .apply(Mutation::SetProps { node: id, props })
            .map_err(err)?;
    }
    Ok(())
}
struct Swatch {
    title: WidgetId,
    image: WidgetId,
    icon: WidgetId,
    last: Option<String>,
}
impl Swatch {
    fn new(view: &MountedView, prefix: &str, title: &str) -> Result<Self, String> {
        let id = |name: &str| {
            view.find_name(name)
                .ok_or_else(|| format!("Missing {name}"))
        };
        Ok(Self {
            title: id(title)?,
            image: id(&format!("{prefix}Image"))?,
            icon: id(&format!("{prefix}Icon"))?,
            last: None,
        })
    }
    fn sync(
        &mut self,
        ui: &mut Controls,
        owner: WidgetId,
        key: Option<&str>,
    ) -> Result<(), String> {
        if self.last.as_deref() == key && key.is_some() {
            return Ok(());
        }
        let sample = key
            .and_then(|key| {
                ui.gallery_model(owner)?
                    .items()
                    .iter()
                    .find(|i| i.item.key == key)
            })
            .cloned();
        let image = sample.as_ref().and_then(|s| s.image_resource.as_ref());
        let icon = sample.as_ref().and_then(|s| s.icon);
        ui.set_label(
            self.title,
            sample.as_ref().map_or("Нет выбранного образца", |s| {
                s.item.text.as_str()
            }),
        )
        .map_err(err)?;
        show(ui, self.image, image.is_some())?;
        show(ui, self.icon, icon.is_some())?;
        if let Some(image) = image {
            ui.set_image_resource(self.image, image).map_err(err)?;
        }
        if let Some(icon) = icon {
            ui.set_icon_symbol(self.icon, icon).map_err(err)?;
        }
        self.last = key.map(str::to_owned);
        Ok(())
    }
}
pub(crate) struct State {
    owner: WidgetId,
    home: WidgetId,
    ribbon: WidgetId,
    status: WidgetId,
    preview: Swatch,
    current: Swatch,
    detached: Swatch,
    hint: WidgetId,
    placement: WidgetId,
    ribbon_info: WidgetId,
    detached_info: WidgetId,
    guard: Rc<Cell<bool>>,
    accepted_changes: usize,
}
impl State {
    pub(crate) fn install(ui: &mut Controls, view: &MountedView) -> Result<Option<Self>, String> {
        let Some(owner) = view.find_name("Samples") else {
            return Ok(None);
        };
        if ui.gallery_parts(owner).is_none() {
            return Ok(None);
        }
        let named = |name| {
            view.find_name(name)
                .ok_or_else(|| format!("Missing {name}"))
        };
        ui.configure_gallery_popup(owner, named("GalleryPopupButton")?, Size::new(560.0, 420.0))
            .map_err(err)?;
        let guard = Rc::new(Cell::new(false));
        let check = guard.clone();
        ui.set_gallery_selection_validator(
            owner,
            Some(SelectionValidator::new(move |keys| {
                if check.get() && keys.iter().any(|k| k == "red") {
                    Err("Красный образец временно недоступен".into())
                } else {
                    Ok(())
                }
            })),
        )
        .map_err(err)?;
        Ok(Some(Self {
            owner,
            home: named("GalleryStandaloneHost")?,
            ribbon: named("GalleryRibbonHost")?,
            status: named("GalleryStatus")?,
            preview: Swatch::new(view, "GalleryPreview", "GalleryPreview")?,
            current: Swatch::new(view, "GalleryCurrent", "GalleryCurrentName")?,
            detached: Swatch::new(view, "GalleryDetached", "GalleryDetachedName")?,
            hint: named("GalleryHint")?,
            placement: named("GalleryPlacement")?,
            ribbon_info: named("GalleryCurrent")?,
            detached_info: named("GalleryDetached")?,
            guard,
            accepted_changes: 0,
        }))
    }
    pub(crate) fn command(
        &mut self,
        ui: &mut Controls,
        _view: &mut MountedView,
        command: &str,
    ) -> Result<bool, String> {
        let result = match command {
            "GalleryHome" | "GalleryRibbon" => {
                let parent = if command == "GalleryHome" {
                    self.home
                } else {
                    self.ribbon
                };
                ui.set_gallery_host(
                    self.owner,
                    parent,
                    LayoutStyle {
                        width: Length::Percent(1.),
                        height: Length::Percent(1.),
                        ..Default::default()
                    },
                )
            }
            "GalleryPopup" => ui.open_gallery_popup(self.owner),
            "GalleryReadOnly" => {
                let mut settings = ui
                    .gallery_settings(self.owner)
                    .ok_or("Gallery removed")?
                    .clone();
                settings.is_read_only = !settings.is_read_only;
                ui.set_gallery_settings(self.owner, settings)
            }
            "GalleryGuard" => {
                self.guard.set(!self.guard.get());
                Ok(())
            }
            _ => return Ok(false),
        };
        if let Err(error) = result {
            ui.set_label(self.status, error.to_string()).map_err(err)?;
        } else {
            self.sync(ui)?;
        }
        Ok(true)
    }
    pub(crate) fn sync(&mut self, ui: &mut Controls) -> Result<(), String> {
        self.accepted_changes += ui
            .drain_gallery_selection_changes()
            .into_iter()
            .filter(|e| e.owner == self.owner)
            .count();
        let _ = ui.drain_gallery_previews();
        let selected = ui.gallery_selected_key(self.owner).map(str::to_owned);
        let preview = ui.gallery_preview_key(self.owner).map(str::to_owned);
        let readonly = ui
            .gallery_settings(self.owner)
            .is_some_and(|s| s.is_read_only);
        let popup = ui
            .gallery_popup(self.owner)
            .is_some_and(|p| ui.flyout_is_open(p));
        let in_ribbon = ui.runtime.tree().parent(self.owner) == Some(self.ribbon);
        let detached = popup || in_ribbon;
        show(ui, self.ribbon_info, !in_ribbon)?;
        show(ui, self.detached_info, detached)?;
        if detached {
            ui.set_label(
                self.placement,
                if popup {
                    "Образцы открыты в отдельной панели"
                } else {
                    "Образцы в ленте"
                },
            )
            .map_err(err)?;
        }
        self.current.sync(ui, self.owner, selected.as_deref())?;
        self.detached.sync(ui, self.owner, selected.as_deref())?;
        self.preview
            .sync(ui, self.owner, preview.as_deref().or(selected.as_deref()))?;
        let hint = if let Some(error) = ui.gallery_error(self.owner) {
            error
        } else if readonly {
            "Включён режим просмотра. Выбор сохраняется без изменений."
        } else if preview.is_some() && preview != selected {
            "Enter или щелчок применит образец. Escape вернёт прежний вариант."
        } else {
            "Наведите указатель на другой образец или выберите его стрелками."
        }
        .to_owned();
        ui.set_label(self.hint, hint).map_err(err)?;
        let host = if popup {
            "Всплывающая панель"
        } else if in_ribbon {
            "Лента"
        } else {
            "Рабочая область"
        };
        let mode = if readonly {
            " · только просмотр"
        } else {
            ""
        };
        let guard = if self.guard.get() {
            " · красный образец заблокирован"
        } else {
            ""
        };
        ui.set_label(
            self.status,
            format!(
                "{host} · подтверждений: {}{mode}{guard}",
                self.accepted_changes
            ),
        )
        .map_err(err)
    }
}
fn err(error: impl std::fmt::Display) -> String {
    error.to_string()
}

#[cfg(test)]
mod host_tests {
    #[test]
    fn gallery_preview_cancel_and_transfer_keep_the_applied_sample() {
        use rust_desktop_ui_core::Size;
        use rust_desktop_ui_platform_winit::DesktopApp;
        let size = Size::new(1140., 840.);
        let mut form = crate::form::Form::new_with_model(
            crate::generated_gallery::window_definition(),
            false,
            Some(super::model().unwrap()),
        )
        .unwrap();
        form.update(size, 1.).unwrap();
        let owner = form.find_name("Samples").unwrap();
        let image_keys = form
            .ui
            .gallery_model(owner)
            .unwrap()
            .items()
            .iter()
            .filter_map(|s| s.image_resource.as_ref())
            .collect::<std::collections::HashSet<_>>();
        assert_eq!(image_keys.len(), 6);
        let sample = form.ui.gallery_item_widget(owner, "blue").unwrap();
        let preview = form.find_name("GalleryPreview").unwrap();
        let applied = form.find_name("GalleryCurrentName").unwrap();
        let detached = form.find_name("GalleryDetachedName").unwrap();
        let bound = form.find_name("GalleryAccepted").unwrap();
        for command in ["GalleryRibbon", "GalleryPopup", "GalleryHome"] {
            assert!(form.ui.commands_mut().activate(&command.into()));
            form.update(size, 1.).unwrap();
            assert_eq!(form.ui.gallery_item_widget(owner, "blue"), Some(sample));
            let popup = form
                .ui
                .gallery_popup(owner)
                .is_some_and(|id| form.ui.flyout_is_open(id));
            assert_eq!(popup, command == "GalleryPopup");
            form.ui.preview_gallery_item(owner, "edit").unwrap();
            form.update(size, 1.).unwrap();
            assert_eq!(form.ui.label_text(preview), Some("Редактирование"));
            assert_eq!(form.ui.label_text(applied), Some("Синий"));
            assert_eq!(form.ui.label_text(detached), Some("Синий"));
            assert_eq!(form.ui.label_text(bound), Some("blue"));
            form.ui.cancel_gallery_preview(owner).unwrap();
            if popup {
                form.ui.close_gallery_popup(owner).unwrap();
            }
            form.update(size, 1.).unwrap();
            assert_eq!(form.ui.label_text(preview), Some("Синий"));
        }
        form.ui.preview_gallery_item(owner, "coral").unwrap();
        form.ui.accept_gallery_preview(owner).unwrap();
        form.update(size, 1.).unwrap();
        for label in [applied, detached, preview] {
            assert_eq!(form.ui.label_text(label), Some("Коралл"));
        }
        assert_eq!(form.ui.label_text(bound), Some("coral"));
    }

    #[test]
    #[ignore = "requires a hardware GPU adapter"]
    fn render_tiles_visual_states() {
        use rust_desktop_ui_core::Size;
        use rust_desktop_ui_images::encode_bitmap_png;
        use rust_desktop_ui_platform_winit::DesktopApp;
        use rust_desktop_ui_render_wgpu::OffscreenRenderer;
        use rust_desktop_ui_xaml::Theme;
        let mut gpu = pollster::block_on(OffscreenRenderer::new()).unwrap();
        eprintln!("GPU {:?}", gpu.adapter_info());
        let output = std::env::var_os("UI_VISUAL_FRAME_DIR")
            .map(|dir| std::path::PathBuf::from(dir).join("tiles"));
        if let Some(dir) = &output {
            std::fs::create_dir_all(dir).unwrap();
        }
        for (theme, variant) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
            for state in [
                "form",
                "selection",
                "compact",
                "last",
                "gallery",
                "preview",
                "icon",
                "accepted",
                "ribbon",
                "popup",
            ] {
                let tiles = matches!(state, "form" | "selection" | "compact" | "last");
                let size = match state {
                    "compact" => Size::new(772., 780.),
                    _ if tiles => Size::new(1120., 780.),
                    _ => Size::new(1140., 840.),
                };
                let (mut window, model) = if tiles {
                    (
                        crate::generated_tiles::window_definition(),
                        crate::tile_model::model(),
                    )
                } else {
                    (
                        crate::generated_gallery::window_definition(),
                        super::model(),
                    )
                };
                window.theme = theme;
                let mut form =
                    crate::form::Form::new_with_model(window, false, Some(model.unwrap())).unwrap();
                form.ui.set_visual_transitions(false);
                form.update(size, 1.).unwrap();
                let owner = form
                    .find_name(if tiles { "Documents" } else { "Samples" })
                    .unwrap();
                let command = match state {
                    "last" => Some("TilesDemoMany"),
                    "ribbon" => Some("GalleryRibbon"),
                    "popup" => Some("GalleryPopup"),
                    _ => None,
                };
                if let Some(id) = command {
                    assert!(form.ui.commands_mut().activate(&id.into()));
                    form.update(size, 1.).unwrap();
                }
                match state {
                    "selection" | "compact" => {
                        form.ui.invoke_tile(owner, "doc-0").unwrap();
                        form.ui.focus_tile(owner, "doc-1").unwrap();
                    }
                    "last" => form.ui.focus_tile(owner, "doc-99999").unwrap(),
                    "preview" | "popup" => form.ui.preview_gallery_item(owner, "green").unwrap(),
                    "icon" => form.ui.preview_gallery_item(owner, "edit").unwrap(),
                    "accepted" => {
                        form.ui.preview_gallery_item(owner, "coral").unwrap();
                        form.ui.accept_gallery_preview(owner).unwrap();
                    }
                    "ribbon" => form.ui.preview_gallery_item(owner, "red").unwrap(),
                    _ => {}
                }
                form.update(size, 1.).unwrap();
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
                    let selected = match state {
                        "selection" | "compact" => {
                            assert_eq!(form.ui.tile_cursor(owner), Some("doc-1"));
                            assert_eq!(form.ui.tile_selected_keys(owner).unwrap(), ["doc-0"]);
                            form.ui.tile_item_widget(owner, "doc-0")
                        }
                        "form" | "last" => None,
                        _ => {
                            let key = if state == "accepted" { "coral" } else { "blue" };
                            assert_eq!(form.ui.gallery_selected_key(owner), Some(key));
                            form.ui.gallery_item_widget(owner, key)
                        }
                    };
                    if let Some(item) = selected {
                        let b = form.ui.runtime.bounds(item).unwrap();
                        let disk = form
                            .scene()
                            .ellipses
                            .iter()
                            .find(|e| {
                                e.stroke_width.is_none()
                                    && e.bounds.width == 18.
                                    && (e.bounds.x - (b.x + b.width - 26.)).abs() < 0.1
                                    && (e.bounds.y - b.y - 8.).abs() < 0.1
                            })
                            .unwrap();
                        // The upper part of the selection disc must survive child painting.
                        let x = ((disk.bounds.x + 8.) * scale) as u32;
                        let y = ((disk.bounds.y + 3.) * scale) as u32;
                        let offset = ((y * bitmap.width() + x) * 4) as usize;
                        let rgb = &bitmap.pixels()[offset..offset + 3];
                        let ink = disk.color;
                        assert!(
                            rgb.iter()
                                .zip([ink.r, ink.g, ink.b])
                                .all(|(byte, v)| byte.abs_diff((v * 255.).round() as u8) <= 2),
                            "{state} {variant} {scale}: {rgb:?} vs {ink:?}"
                        );
                        assert_eq!(ink, form.ui.theme().tokens().focus);
                    }
                    if !tiles {
                        let bounds = |name| {
                            form.ui
                                .runtime
                                .bounds(form.find_name(name).unwrap())
                                .unwrap()
                        };
                        if state != "ribbon" {
                            let thumb = bounds("GalleryCurrentImage");
                            assert!(thumb.x + thumb.width <= bounds("GalleryCurrentName").x);
                        }
                        let media = if state == "icon" {
                            "GalleryPreviewIcon"
                        } else {
                            "GalleryPreviewImage"
                        };
                        let picture = bounds(media);
                        assert!(picture.y + picture.height <= bounds("GalleryPreview").y);
                        assert!(picture.height <= 196.);
                        if state == "popup" {
                            let panel = form.ui.runtime.bounds(owner).unwrap();
                            assert!(panel.x + panel.width <= picture.x);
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
    fn gallery_demo_mounts_through_real_form_and_registered_images() {
        let definition =
            rust_desktop_ui_xaml::parse(include_str!("../GalleryWindow.xaml")).unwrap();
        let mut form =
            crate::form::Form::new_with_model(definition, false, Some(super::model().unwrap()))
                .unwrap();
        form.ui
            .update(rust_desktop_ui_core::Size::new(1140.0, 840.0))
            .unwrap();
        let owner = form.view.find_name("Samples").unwrap();
        assert_eq!(form.ui.gallery_selected_key(owner), Some("blue"));
        let sample = form.ui.gallery_item_widget(owner, "blue").unwrap();
        assert!(form.ui.runtime.bounds(sample).unwrap().width > 60.0);
        let settings = form.ui.gallery_settings(owner).unwrap().clone();
        let captions = form
            .ui
            .gallery_model(owner)
            .unwrap()
            .items()
            .iter()
            .map(|item| item.item.text.clone())
            .collect::<Vec<_>>();
        let caption_width = settings.sample_width - 28.0;
        for caption in captions {
            let size = form
                .ui
                .measure_styled_text(
                    &caption,
                    caption_width,
                    rust_desktop_ui_controls::TextStyle::default(),
                )
                .unwrap();
            assert!(
                size.width <= caption_width + 0.01,
                "caption exceeds sample: {caption}"
            );
            assert!(
                size.height <= settings.sample_height - 48.0,
                "caption exceeds image remainder: {caption}"
            );
        }
    }
}
