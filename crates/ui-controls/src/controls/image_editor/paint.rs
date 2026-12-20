use super::*;
impl Controls {
    pub(super) fn image_editor_mapping(&self, id: WidgetId) -> Option<(Rect, f32)> {
        let e = self.image_editors.entries.get(&id)?;
        let image = e.session.draft()?;
        let b = self
            .runtime
            .bounds(e.parts.viewport)?
            .intersection(self.runtime.clip(e.parts.viewport)?)?;
        if b.width <= 0.0 || b.height <= 0.0 {
            return None;
        }
        let scale = if e.view.fit {
            let inset = 24.0f32.min(b.width.min(b.height) * 0.1);
            ((b.width - inset) / image.width() as f32)
                .min((b.height - inset) / image.height() as f32)
                .clamp(0.0001, 32.0)
        } else {
            e.view.zoom
        };
        let w = image.width() as f32 * scale;
        let h = image.height() as f32 * scale;
        Some((
            Rect::new(
                b.x + (b.width - w) * 0.5 + e.view.pan.x,
                b.y + (b.height - h) * 0.5 + e.view.pan.y,
                w,
                h,
            ),
            scale,
        ))
    }
    pub(in crate::controls) fn paint_image_editor(
        &mut self,
        part: WidgetId,
        bounds: Rect,
        clip: Rect,
    ) -> bool {
        let Some(id) = self
            .image_editors
            .entries
            .iter()
            .find_map(|(id, e)| (e.parts.viewport == part).then_some(*id))
        else {
            return false;
        };
        let Some(clip) = bounds.intersection(clip) else {
            return true;
        };
        let tokens = self.theme.tokens();
        let chrome = self.theme.chrome();
        let radius = self.theme.metrics().control_radius;
        self.scene.rounded_fill(bounds, clip, radius, tokens.canvas);
        if let Some((mapping, scale)) = self.image_editor_mapping(id) {
            // Anchor the transparency grid to the image, bounding work by the
            // visible area even for a large bitmap at maximum zoom.
            if let Some(area) = mapping.intersection(clip) {
                let cell = (area.width.max(area.height) / 64.).ceil().max(12.);
                let colors = if self.theme.is_high_contrast() {
                    [tokens.canvas, tokens.surface]
                } else if self.theme.is_dark() {
                    [Color::rgb(47, 50, 54), Color::rgb(61, 65, 70)]
                } else {
                    [Color::rgb(226, 230, 235), Color::rgb(244, 246, 249)]
                };
                let x0 = ((area.x - mapping.x) / cell).floor() as usize;
                let y0 = ((area.y - mapping.y) / cell).floor() as usize;
                for y in y0..=y0 + (area.height / cell).ceil() as usize {
                    for x in x0..=x0 + (area.width / cell).ceil() as usize {
                        fill_clipped(
                            &mut self.scene,
                            Rect::new(
                                mapping.x + x as f32 * cell,
                                mapping.y + y as f32 * cell,
                                cell,
                                cell,
                            ),
                            area,
                            colors[(x + y) % 2],
                        );
                    }
                }
            }
            let e = &self.image_editors.entries[&id];
            let mut image = ImagePrimitive::new(e.session.draft().unwrap().clone(), mapping);
            image.clip = clip;
            image.sampling = if e.view.fit || scale < 1. {
                ImageSampling::Linear
            } else {
                ImageSampling::Nearest
            };
            self.scene.image(image);
            if let Some(crop) = e.crop {
                let r = Rect::new(
                    mapping.x + crop.x as f32 * scale,
                    mapping.y + crop.y as f32 * scale,
                    crop.width as f32 * scale,
                    crop.height as f32 * scale,
                );
                let color = tokens.focus;
                let shade = Color {
                    a: 0.44,
                    ..Color::rgb(0, 0, 0)
                };
                for band in [
                    Rect::new(mapping.x, mapping.y, mapping.width, r.y - mapping.y),
                    Rect::new(
                        mapping.x,
                        r.y + r.height,
                        mapping.width,
                        mapping.y + mapping.height - r.y - r.height,
                    ),
                    Rect::new(mapping.x, r.y, r.x - mapping.x, r.height),
                    Rect::new(
                        r.x + r.width,
                        r.y,
                        mapping.x + mapping.width - r.x - r.width,
                        r.height,
                    ),
                ] {
                    fill_clipped(&mut self.scene, band, clip, shade);
                }
                self.scene
                    .rounded_stroke(r, clip, 0., 4., Color::rgb(255, 255, 255));
                for line in [
                    Rect::new(r.x, r.y, r.width, 2.0),
                    Rect::new(r.x, r.y + r.height - 2.0, r.width, 2.0),
                    Rect::new(r.x, r.y, 2.0, r.height),
                    Rect::new(r.x + r.width - 2.0, r.y, 2.0, r.height),
                ] {
                    fill_clipped(&mut self.scene, line, clip, color);
                }
            }
        }
        let focused = self.runtime.focused() == Some(part);
        self.scene.rounded_stroke(
            bounds,
            clip,
            radius,
            if focused { 2. } else { 1. },
            if focused {
                tokens.focus
            } else {
                chrome.surface_border
            },
        );
        true
    }
}
