//! Platform-independent retained UI foundation and ordered primitive scene.
//! All coordinates are logical pixels. The native shell applies DPI scaling.

mod arena;
mod dirty;
mod drag_drop;
mod font;
mod input;
pub mod media;
mod model;
pub mod pages;
mod runtime;
mod scene_fill;
mod scene_image;
mod scene_stroke;
mod scene_text;
pub use font::{FontDescriptor, FontSlant};
mod scene_view;
mod shortcuts;
mod subtree;
mod tree;
mod virtualization;

pub use arena::WidgetId;
pub use dirty::DirtyFlags;
pub use drag_drop::*;
pub use input::*;
pub use model::*;
pub use runtime::*;
pub use scene_fill::*;
pub use scene_image::*;
pub use scene_stroke::*;
pub use scene_text::*;
pub use shortcuts::*;
pub use subtree::*;
pub use tree::{Node, TreeError, UiTree};
pub use virtualization::*;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn contains(self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.width && y < self.y + self.height
    }

    pub fn is_valid(self) -> bool {
        [
            self.x,
            self.y,
            self.width,
            self.height,
            self.x + self.width,
            self.y + self.height,
        ]
        .into_iter()
        .all(f32::is_finite)
            && self.width >= 0.0
            && self.height >= 0.0
    }

    pub fn intersection(self, other: Self) -> Option<Self> {
        if !self.is_valid() || !other.is_valid() {
            return None;
        }
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        let right = (self.x + self.width).min(other.x + other.width);
        let bottom = (self.y + self.height).min(other.y + other.height);
        (right > x && bottom > y).then(|| Self::new(x, y, right - x, bottom - y))
    }
}

/// Straight-alpha color: RGB channels are sRGB-encoded in `0..=1`; alpha is
/// linear coverage in `0..=1`. Backends must decode RGB before linear blending.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self {
            r: r as f32 / 255.0,
            g: g as f32 / 255.0,
            b: b as f32 / 255.0,
            a: 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SolidRect {
    pub bounds: Rect,
    pub color: Color,
}

/// Edge of a logical strip that owns its single device-pixel separator.
/// The strip still supplies the bounds for clipping and document output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleEdge {
    Top,
    Right,
    Bottom,
    Left,
}

/// A soft black shadow behind a rounded surface. Offset and blur are in
/// logical pixels. The finite falloff reaches zero one blur radius outside
/// the shifted contour. The effect occupies no layout or hit-test space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceShadow {
    pub offset: Point,
    pub blur: f32,
    pub opacity: f32,
}

impl SurfaceShadow {
    /// Scale lengths with the surface while retaining the same opacity.
    pub fn scaled(self, scale: f32) -> Self {
        Self {
            offset: Point::new(self.offset.x * scale, self.offset.y * scale),
            blur: self.blur * scale,
            opacity: self.opacity,
        }
    }

    /// Union of the surface and its shadow, before the ancestor clip.
    pub fn paint_bounds(self, face: Rect) -> Option<Rect> {
        if !self.offset.is_finite()
            || !self.blur.is_finite()
            || self.blur <= 0.0
            || !(0.0..=1.0).contains(&self.opacity)
            || !face.is_valid()
            || face.width <= 0.0
            || face.height <= 0.0
        {
            return None;
        }
        let left = (self.blur - self.offset.x).max(0.0);
        let top = (self.blur - self.offset.y).max(0.0);
        let area = Rect::new(
            face.x - left,
            face.y - top,
            face.width + left + (self.blur + self.offset.x).max(0.0),
            face.height + top + (self.blur + self.offset.y).max(0.0),
        );
        area.is_valid().then_some(area)
    }
}

/// A uniformly rounded fill or inset stroke with a rectangular ancestor clip,
/// in logical pixels. The clip never changes the original corner geometry and
/// does not provide a rounded clip for descendants.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoundedRect {
    pub bounds: Rect,
    pub clip: Rect,
    pub radius: f32,
    /// `None` fills the shape; `Some(width)` draws only its inset border ring.
    pub stroke_width: Option<f32>,
    pub color: Color,
}

impl RoundedRect {
    pub fn is_valid(self) -> bool {
        self.bounds.is_valid()
            && self.clip.is_valid()
            && self.radius.is_finite()
            && self.radius >= 0.0
            && self.radius <= self.bounds.width.min(self.bounds.height) * 0.5
            && self.stroke_width.is_none_or(|width| {
                width.is_finite()
                    && width >= 0.0
                    && width <= self.bounds.width.min(self.bounds.height) * 0.5
            })
            && [self.color.r, self.color.g, self.color.b, self.color.a]
                .into_iter()
                .all(|channel| channel.is_finite() && (0.0..=1.0).contains(&channel))
    }
}

/// An axis-aligned analytic ellipse, with an optional inset border.
/// The rectangular clip does not change the ellipse geometry.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ellipse {
    pub bounds: Rect,
    pub clip: Rect,
    pub stroke_width: Option<f32>,
    pub color: Color,
}
impl Ellipse {
    pub fn is_valid(self) -> bool {
        self.bounds.width > 0.0
            && self.bounds.height > 0.0
            && RoundedRect {
                bounds: self.bounds,
                clip: self.clip,
                radius: 0.0,
                stroke_width: self.stroke_width,
                color: self.color,
            }
            .is_valid()
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    pub rectangles: Vec<SolidRect>,
    pub rounded_rectangles: Vec<RoundedRect>,
    pub ellipses: Vec<Ellipse>,
    pub stroke_paths: Vec<StrokePath>,
    pub fill_paths: Vec<FillPath>,
    pub texts: Vec<TextRun>,
    pub images: Vec<ImagePrimitive>,
    rule_edges: std::collections::BTreeMap<usize, RuleEdge>,
    surface_shadows: std::collections::BTreeMap<usize, SurfaceShadow>,
    text_spans: std::collections::BTreeMap<usize, Vec<TextSpan>>,
    commands: Vec<DrawCommand>,
}

impl Scene {
    /// Add an antialiased ellipse in painter order. `None` fills; `Some(width)`
    /// draws an inset ring between two concentric ellipses. Invalid geometry,
    /// zero-width strokes and fully clipped primitives are ignored.
    pub fn ellipse(&mut self, bounds: Rect, clip: Rect, stroke_width: Option<f32>, color: Color) {
        if stroke_width.is_some_and(|w| !w.is_finite() || w <= 0.0) {
            return;
        }
        let item = Ellipse {
            bounds,
            clip,
            color,
            stroke_width: stroke_width.map(|w| w.min(bounds.width.min(bounds.height) * 0.5)),
        };
        if item.is_valid() && bounds.intersection(clip).is_some() {
            self.commands
                .push(DrawCommand::Ellipse(self.ellipses.len()));
            self.ellipses.push(item);
        }
    }

    /// Add a bounded union of straight, round-ended strokes in painter order.
    /// Overlapping segments blend once, including joins and crossings. Geometry
    /// stays unchanged under the rectangular clip. Invalid/empty/over-capacity
    /// input and fully clipped paths are ignored; no curves or fills are implied.
    pub fn stroke_path(
        &mut self,
        segments: &[StrokeSegment],
        clip: Rect,
        width: f32,
        color: Color,
    ) {
        if segments.is_empty() || segments.len() > MAX_STROKE_SEGMENTS {
            return;
        }
        let path = StrokePath {
            segments: segments.to_vec(),
            clip,
            width,
            color,
        };
        if path.is_valid()
            && path
                .bounds()
                .and_then(|bounds| bounds.intersection(clip))
                .is_some()
        {
            self.commands
                .push(DrawCommand::StrokePath(self.stroke_paths.len()));
            self.stroke_paths.push(path);
        }
    }
    /// Add an antialiased rounded fill in painter order. Oversized radii are
    /// clamped to half the smaller dimension; negative/non-finite radii, invalid
    /// colors/geometry and entirely clipped fills are ignored.
    pub fn rounded_fill(&mut self, bounds: Rect, clip: Rect, radius: f32, color: Color) {
        self.rounded_surface(bounds, clip, radius, color, None);
    }

    /// Record a fill and its optional decoration as a single rounded rectangle.
    /// The clip applies to both, even if only the shadow intersects it.
    /// Invalid geometry or shadow parameters reject the entire surface.
    pub fn rounded_surface(
        &mut self,
        bounds: Rect,
        clip: Rect,
        radius: f32,
        color: Color,
        shadow: Option<SurfaceShadow>,
    ) {
        if !radius.is_finite() || radius < 0.0 {
            return;
        }
        let rectangle = RoundedRect {
            bounds,
            clip,
            radius: radius.min(bounds.width.min(bounds.height) * 0.5),
            stroke_width: None,
            color,
        };
        let Some(area) = shadow.map_or(Some(bounds), |s| s.paint_bounds(bounds)) else {
            return;
        };
        let shadow = shadow.filter(|s| s.opacity > 0.0);
        let visible_bounds = if shadow.is_some() { area } else { bounds };
        if rectangle.is_valid() && visible_bounds.intersection(clip).is_some() {
            let index = self.rounded_rectangles.len();
            if let Some(shadow) = shadow {
                self.surface_shadows.insert(index, shadow);
            }
            self.commands.push(DrawCommand::RoundedRectangle(index));
            self.rounded_rectangles.push(rectangle);
        }
    }

    /// Optional screen decoration indexed by rounded rectangle, in painter order.
    pub fn surface_shadow(&self, index: usize) -> Option<SurfaceShadow> {
        self.surface_shadows.get(&index).copied()
    }

    /// Add an antialiased inset rounded border without painting its interior.
    /// Radius and width are clamped to half the smaller dimension. Zero width,
    /// negative/non-finite metrics, invalid colors/geometry and fully clipped
    /// strokes are ignored. Backgrounds may be composed separately below it.
    pub fn rounded_stroke(
        &mut self,
        bounds: Rect,
        clip: Rect,
        radius: f32,
        width: f32,
        color: Color,
    ) {
        if !radius.is_finite() || radius < 0.0 || !width.is_finite() || width <= 0.0 {
            return;
        }
        let maximum = bounds.width.min(bounds.height) * 0.5;
        let rectangle = RoundedRect {
            bounds,
            clip,
            radius: radius.min(maximum),
            stroke_width: Some(width.min(maximum)),
            color,
        };
        if rectangle.is_valid() && bounds.intersection(clip).is_some() {
            self.commands
                .push(DrawCommand::RoundedRectangle(self.rounded_rectangles.len()));
            self.rounded_rectangles.push(rectangle);
        }
    }

    pub fn fill(&mut self, bounds: Rect, color: Color) {
        self.fill_rect(bounds, color, None);
    }

    /// Paint a solid rectangle or a single-pixel rule inside its visible bounds.
    /// Pass the already clipped strip, normally one logical pixel wide or tall.
    pub fn fill_rect(&mut self, bounds: Rect, color: Color, edge: Option<RuleEdge>) {
        if bounds.is_valid() && bounds.width > 0.0 && bounds.height > 0.0 {
            if let Some(edge) = edge {
                self.rule_edges.insert(self.rectangles.len(), edge);
            }
            self.commands
                .push(DrawCommand::Rectangle(self.rectangles.len()));
            self.rectangles.push(SolidRect { bounds, color });
        }
    }

    pub fn rule_edge(&self, index: usize) -> Option<RuleEdge> {
        self.rule_edges.get(&index).copied()
    }

    /// Add a text command, preserving its order relative to backgrounds/overlays.
    pub fn text(&mut self, run: TextRun) {
        if run.is_valid()
            && !run.text.is_empty()
            && run.bounds.width > 0.0
            && run.bounds.height > 0.0
        {
            self.commands.push(DrawCommand::Text(self.texts.len()));
            self.texts.push(run);
        }
    }

    /// Inline ranges stay in one shaping context, including bidirectional text.
    /// Invalid ranges are rejected before the painter order changes.
    pub fn styled_text(&mut self, run: TextRun, spans: Vec<TextSpan>) -> Result<(), &'static str> {
        if !run.is_valid() || !valid_text_spans(&run.text, &spans) {
            return Err("Invalid inline text ranges");
        }
        let index = self.texts.len();
        self.text(run);
        if self.texts.len() != index && !spans.is_empty() {
            self.text_spans.insert(index, spans);
        }
        Ok(())
    }

    pub fn text_spans(&self, index: usize) -> &[TextSpan] {
        self.text_spans.get(&index).map_or(&[], Vec::as_slice)
    }

    pub fn commands(&self) -> &[DrawCommand] {
        &self.commands
    }

    /// Clear all typed arrays and their painter order together.
    pub fn clear(&mut self) {
        self.rectangles.clear();
        self.rule_edges.clear();
        self.rounded_rectangles.clear();
        self.surface_shadows.clear();
        self.ellipses.clear();
        self.stroke_paths.clear();
        self.fill_paths.clear();
        self.texts.clear();
        self.text_spans.clear();
        self.images.clear();
        self.commands.clear();
    }

    pub fn append(&mut self, other: &Scene) {
        let rectangles = self.rectangles.len();
        let rounded_rectangles = self.rounded_rectangles.len();
        let ellipses = self.ellipses.len();
        self.ellipses.extend_from_slice(&other.ellipses);
        let stroke_paths = self.stroke_paths.len();
        let fill_paths = self.fill_paths.len();
        let texts = self.texts.len();
        let images = self.images.len();
        self.rectangles.extend_from_slice(&other.rectangles);
        self.rule_edges.extend(
            other
                .rule_edges
                .iter()
                .map(|(index, edge)| (rectangles + index, *edge)),
        );
        self.rounded_rectangles
            .extend_from_slice(&other.rounded_rectangles);
        self.surface_shadows.extend(
            other
                .surface_shadows
                .iter()
                .map(|(index, shadow)| (rounded_rectangles + index, *shadow)),
        );
        self.stroke_paths.extend_from_slice(&other.stroke_paths);
        self.fill_paths.extend_from_slice(&other.fill_paths);
        self.texts.extend_from_slice(&other.texts);
        self.text_spans.extend(
            other
                .text_spans
                .iter()
                .map(|(index, spans)| (texts + index, spans.clone())),
        );
        self.images.extend_from_slice(&other.images);
        self.commands
            .extend(other.commands.iter().map(|command| match command {
                DrawCommand::Rectangle(index) => DrawCommand::Rectangle(rectangles + index),
                DrawCommand::RoundedRectangle(index) => {
                    DrawCommand::RoundedRectangle(rounded_rectangles + index)
                }
                DrawCommand::Ellipse(index) => DrawCommand::Ellipse(ellipses + index),
                DrawCommand::StrokePath(index) => DrawCommand::StrokePath(stroke_paths + index),
                DrawCommand::FillPath(index) => DrawCommand::FillPath(fill_paths + index),
                DrawCommand::Text(index) => DrawCommand::Text(texts + index),
                DrawCommand::Image(index) => DrawCommand::Image(images + index),
            }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ellipse_keeps_geometry_clip_order_and_atomic_transforms() {
        let bounds = Rect::new(10.0, 20.0, 100.0, 40.0);
        let clip = Rect::new(30.0, 0.0, 200.0, 200.0);
        let mut scene = Scene::default();
        scene.ellipse(bounds, clip, None, Color::rgb(10, 20, 30));
        scene.ellipse(bounds, clip, Some(2.0), Color::rgb(0, 0, 0));
        let mut target = Scene::default();
        target
            .append_transformed_view(
                &scene,
                Point::new(3.0, 4.0),
                2.0,
                Rect::new(0.0, 0.0, 400.0, 400.0),
            )
            .unwrap();
        assert_eq!(
            target.ellipses[0].bounds,
            Rect::new(23.0, 44.0, 200.0, 80.0)
        );
        assert_eq!(target.ellipses[0].clip.x, 63.0);
        assert_eq!(target.ellipses[1].stroke_width, Some(4.0));
        assert_eq!(
            target.commands(),
            [DrawCommand::Ellipse(0), DrawCommand::Ellipse(1)]
        );
        let before = target.clone();
        scene.ellipses[1].bounds.width = f32::NAN;
        assert!(target.append_view(&scene, Point::ZERO, clip).is_err());
        assert_eq!(target, before);
        target.clear();
        for width in [0.0, -1.0, f32::NAN] {
            target.ellipse(bounds, clip, Some(width), Color::rgb(0, 0, 0));
        }
        assert!(target.ellipses.is_empty() && target.commands().is_empty());
    }

    #[test]
    fn geometry_is_half_open() {
        let rect = Rect::new(10.0, 20.0, 50.0, 10.0);
        assert!(rect.contains(10.0, 20.0));
        assert!(!rect.contains(60.0, 20.0));
        assert!(!rect.contains(10.0, 30.0));
        assert!(!rect.contains(9.0, 25.0));
    }

    #[test]
    fn empty_rectangles_do_not_enter_the_scene() {
        let mut scene = Scene::default();
        for width in [0.0, -1.0, f32::NAN] {
            scene.fill(Rect::new(0.0, 0.0, width, 10.0), Color::rgb(0, 0, 0));
        }
        assert!(scene.rectangles.is_empty());
        scene.fill(Rect::new(1.0, 2.0, 3.0, 4.0), Color::rgb(255, 0, 0));
        assert_eq!(scene.rectangles.len(), 1);
        assert_eq!(scene.rectangles[0].color, Color::rgb(255, 0, 0));
    }

    #[test]
    fn composing_scenes_preserves_background_text_and_overlay_order() {
        let bounds = Rect::new(0.0, 0.0, 100.0, 30.0);
        let color = Color::rgb(20, 30, 40);
        let mut content = Scene::default();
        content.fill(bounds, color);
        content.text(TextRun::new("Текст", bounds, color, 14.0));
        let mut popup = Scene::default();
        popup.fill(bounds, color);
        popup.text(TextRun::new("Меню", bounds, color, 14.0));
        content.append(&popup);
        assert_eq!(
            content.commands(),
            &[
                DrawCommand::Rectangle(0),
                DrawCommand::Text(0),
                DrawCommand::Rectangle(1),
                DrawCommand::Text(1)
            ]
        );
        assert_eq!(content.texts[1].text, "Меню");
        content.clear();
        content.text(TextRun::new("Новое", bounds, color, 14.0));
        assert_eq!(content.commands(), &[DrawCommand::Text(0)]);
        assert!(content.rectangles.is_empty());
    }

    #[test]
    fn rounded_fills_keep_original_corners_and_compose_in_painter_order() {
        let bounds = Rect::new(10.0, 20.0, 100.0, 40.0);
        let clip = Rect::new(20.0, 0.0, 200.0, 200.0);
        let color = Color::rgb(30, 40, 50);
        let mut scene = Scene::default();
        scene.rounded_fill(bounds, clip, 1000.0, color);
        assert_eq!(scene.rounded_rectangles[0].bounds, bounds);
        assert_eq!(scene.rounded_rectangles[0].clip, clip);
        assert_eq!(scene.rounded_rectangles[0].radius, 20.0);
        scene.text(TextRun::new("Text", bounds, color, 14.0));
        let mut overlay = Scene::default();
        overlay.fill(bounds, color);
        overlay.rounded_fill(bounds, bounds, 4.0, color);
        scene.append(&overlay);
        assert_eq!(
            scene.commands(),
            [
                DrawCommand::RoundedRectangle(0),
                DrawCommand::Text(0),
                DrawCommand::Rectangle(0),
                DrawCommand::RoundedRectangle(1),
            ]
        );
        scene.clear();
        assert!(scene.rounded_rectangles.is_empty());
        assert!(scene.commands().is_empty());
        scene.rounded_fill(bounds, bounds, 0.0, color);
        assert_eq!(scene.commands(), [DrawCommand::RoundedRectangle(0)]);
    }

    #[test]
    fn rounded_fill_rejects_invalid_and_fully_clipped_input() {
        let bounds = Rect::new(0.0, 0.0, 30.0, 20.0);
        let mut scene = Scene::default();
        for radius in [-1.0, f32::NAN, f32::INFINITY] {
            scene.rounded_fill(bounds, bounds, radius, Color::rgb(0, 0, 0));
        }
        scene.rounded_fill(
            bounds,
            Rect::new(40.0, 0.0, 20.0, 20.0),
            4.0,
            Color::rgb(0, 0, 0),
        );
        scene.rounded_fill(
            bounds,
            bounds,
            4.0,
            Color {
                r: f32::NAN,
                ..Color::rgb(0, 0, 0)
            },
        );
        scene.rounded_fill(
            Rect::new(0.0, 0.0, -1.0, 20.0),
            bounds,
            4.0,
            Color::rgb(0, 0, 0),
        );
        assert!(scene.rounded_rectangles.is_empty());
        assert!(scene.commands().is_empty());
    }

    #[test]
    fn rounded_strokes_keep_clip_order_and_clamp_to_shape() {
        let bounds = Rect::new(4.0, 8.0, 100.0, 40.0);
        let clip = Rect::new(10.0, 10.0, 40.0, 40.0);
        let color = Color::rgb(80, 90, 100);
        let mut scene = Scene::default();
        scene.rounded_fill(bounds, clip, 8.0, color);
        scene.rounded_stroke(bounds, clip, 8.0, 2.0, color);
        scene.text(TextRun::new("Caption", bounds, color, 14.0));
        let mut overlay = Scene::default();
        overlay.rounded_stroke(bounds, bounds, 1000.0, 1000.0, color);
        scene.append(&overlay);
        assert_eq!(scene.rounded_rectangles[0].stroke_width, None);
        assert_eq!(scene.rounded_rectangles[1].stroke_width, Some(2.0));
        assert_eq!(scene.rounded_rectangles[1].bounds, bounds);
        assert_eq!(scene.rounded_rectangles[1].clip, clip);
        assert_eq!(scene.rounded_rectangles[2].stroke_width, Some(20.0));
        assert_eq!(scene.rounded_rectangles[2].radius, 20.0);
        assert_eq!(
            scene.commands(),
            [
                DrawCommand::RoundedRectangle(0),
                DrawCommand::RoundedRectangle(1),
                DrawCommand::Text(0),
                DrawCommand::RoundedRectangle(2),
            ]
        );
    }

    #[test]
    fn rounded_strokes_reject_invalid_or_empty_width_and_corrupted_metrics() {
        let bounds = Rect::new(0.0, 0.0, 30.0, 20.0);
        let mut scene = Scene::default();
        for width in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            scene.rounded_stroke(bounds, bounds, 4.0, width, Color::rgb(0, 0, 0));
        }
        scene.rounded_stroke(bounds, bounds, f32::NAN, 1.0, Color::rgb(0, 0, 0));
        scene.rounded_stroke(
            bounds,
            Rect::new(40.0, 0.0, 10.0, 10.0),
            4.0,
            1.0,
            Color::rgb(0, 0, 0),
        );
        scene.rounded_stroke(
            Rect::new(0.0, 0.0, 0.0, 10.0),
            bounds,
            4.0,
            1.0,
            Color::rgb(0, 0, 0),
        );
        assert!(scene.commands().is_empty());
        scene.rounded_stroke(bounds, bounds, 4.0, 1.0, Color::rgb(0, 0, 0));
        let mut rectangle = scene.rounded_rectangles[0];
        for width in [-1.0, 11.0, f32::NAN, f32::INFINITY] {
            rectangle.stroke_width = Some(width);
            assert!(!rectangle.is_valid());
        }
        rectangle.stroke_width = Some(0.0);
        assert!(rectangle.is_valid());
    }
}

mod color;
pub use color::{
    BrushValue, ColorValueError, GradientStop, LinearGradient, MAX_GRADIENT_STOPS, Srgba8,
};
