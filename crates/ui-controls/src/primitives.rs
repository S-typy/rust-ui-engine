use crate::{ControlError, Theme};
use rust_desktop_ui_core::{Axis, Color, FillPath, FillRule, Point, Rect, Scene, StrokeSegment};

/// Built-in symbols with layered and single-color art on a 16 by 16 grid.
/// They require neither an icon font nor an external image resource.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IconSymbol {
    Check,
    Close,
    Add,
    Remove,
    ChevronDown,
    ChevronRight,
    ChevronUp,
    ChevronLeft,
    Search,
    Filter,
    Calendar,
    Clock,
    Calculator,
    MoreHorizontal,
    Save,
    Pin,
    FolderOpen,
    Copy,
    OpenWindow,
    DockWindow,
    Unpin,
    Edit,
    Eraser,
    Sun,
    Moon,
    Lock,
    Eye,
    Backspace,
    GroupedList,
    FlatList,
}

/// Standalone icon colors. Unspecified values follow the current theme.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct IconStyle {
    pub foreground: Option<Color>,
    pub disabled_foreground: Option<Color>,
}

impl IconStyle {
    pub fn validate(&self) -> Result<(), ControlError> {
        validate_colors([self.foreground, self.disabled_foreground])
    }
}

/// Icon embedded in a Button or ToggleButton, without a separate
/// semantic node. An explicit button foreground overrides the theme's symbol colors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonIcon {
    pub symbol: IconSymbol,
    /// Logical pixel size in `(0, 512]`.
    pub size: f32,
    /// Gap between the icon and nonempty text in logical pixels, in `[0, 16384]`.
    pub spacing: f32,
}

impl ButtonIcon {
    pub(crate) fn paint(
        self,
        scene: &mut Scene,
        bounds: Rect,
        clip: Rect,
        foreground: Color,
        theme: Option<Theme>,
    ) {
        if let Some(theme) = theme {
            paint_icon_themed(scene, self.symbol, bounds, clip, foreground, theme);
        } else {
            paint_icon(scene, self.symbol, bounds, clip, foreground);
        }
    }

    pub const fn new(symbol: IconSymbol) -> Self {
        Self {
            symbol,
            size: 16.0,
            spacing: 8.0,
        }
    }

    pub fn validate(&self) -> Result<(), ControlError> {
        if !self.size.is_finite() || self.size <= 0.0 || self.size > 512.0 {
            return Err(ControlError::Invalid(
                "Button icon size must be finite and in (0, 512]".into(),
            ));
        }
        if !self.spacing.is_finite() || !(0.0..=16_384.0).contains(&self.spacing) {
            return Err(ControlError::Invalid(
                "Button icon spacing must be finite and in [0, 16384]".into(),
            ));
        }
        Ok(())
    }
}

/// A decorative rule drawn in the center of its layout box. The long axis is
/// provided by layout; its color is independent of enabled state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeparatorSettings {
    pub orientation: Axis,
    /// Logical pixels in `(0, 16384]`, clamped to the layout box for painting.
    pub thickness: f32,
    pub foreground: Option<Color>,
}

impl Default for SeparatorSettings {
    fn default() -> Self {
        Self {
            orientation: Axis::Horizontal,
            thickness: 1.0,
            foreground: None,
        }
    }
}

impl SeparatorSettings {
    pub fn validate(&self) -> Result<(), ControlError> {
        if !self.thickness.is_finite() || self.thickness <= 0.0 || self.thickness > 16_384.0 {
            return Err(ControlError::Invalid(
                "Separator thickness must be finite and in (0, 16384]".into(),
            ));
        }
        validate_colors([self.foreground])
    }
}

fn validate_colors<const N: usize>(colors: [Option<Color>; N]) -> Result<(), ControlError> {
    for color in colors.into_iter().flatten() {
        if [color.r, color.g, color.b, color.a]
            .into_iter()
            .any(|value| !value.is_finite() || !(0.0..=1.0).contains(&value))
        {
            return Err(ControlError::Invalid(
                "Primitive color channels must be finite and in [0, 1]".into(),
            ));
        }
    }
    Ok(())
}

const fn segment(x1: f32, y1: f32, x2: f32, y2: f32) -> StrokeSegment {
    StrokeSegment {
        start: Point::new(x1, y1),
        end: Point::new(x2, y2),
    }
}

impl IconSymbol {
    pub(crate) fn segments(self) -> &'static [StrokeSegment] {
        match self {
            Self::Check => const { &[segment(3.0, 8.0, 6.5, 11.5), segment(6.5, 11.5, 13.0, 4.5)] },
            Self::Close => {
                const { &[segment(4.0, 4.0, 12.0, 12.0), segment(12.0, 4.0, 4.0, 12.0)] }
            }
            Self::Add => const { &[segment(3.0, 8.0, 13.0, 8.0), segment(8.0, 3.0, 8.0, 13.0)] },
            Self::Remove => const { &[segment(3.0, 8.0, 13.0, 8.0)] },
            Self::ChevronDown => {
                const { &[segment(3.5, 6.0, 8.0, 10.5), segment(8.0, 10.5, 12.5, 6.0)] }
            }
            Self::ChevronRight => {
                const { &[segment(6.0, 3.5, 10.5, 8.0), segment(10.5, 8.0, 6.0, 12.5)] }
            }
            Self::ChevronUp => {
                const { &[segment(3.5, 10.0, 8.0, 5.5), segment(8.0, 5.5, 12.5, 10.0)] }
            }
            Self::ChevronLeft => {
                const { &[segment(10.0, 3.5, 5.5, 8.0), segment(5.5, 8.0, 10.0, 12.5)] }
            }
            Self::Search => {
                const {
                    &[
                        segment(11.4, 6.7, 10.77, 9.05),
                        segment(10.77, 9.05, 9.05, 10.77),
                        segment(9.05, 10.77, 6.7, 11.4),
                        segment(6.7, 11.4, 4.35, 10.77),
                        segment(4.35, 10.77, 2.63, 9.05),
                        segment(2.63, 9.05, 2.0, 6.7),
                        segment(2.0, 6.7, 2.63, 4.35),
                        segment(2.63, 4.35, 4.35, 2.63),
                        segment(4.35, 2.63, 6.7, 2.0),
                        segment(6.7, 2.0, 9.05, 2.63),
                        segment(9.05, 2.63, 10.77, 4.35),
                        segment(10.77, 4.35, 11.4, 6.7),
                        segment(10.1, 10.1, 14.0, 14.0),
                    ]
                }
            }
            Self::Filter => {
                const {
                    &[
                        segment(1.5, 2.5, 14.5, 2.5),
                        segment(14.5, 2.5, 9.5, 8.0),
                        segment(9.5, 8.0, 9.5, 12.5),
                        segment(9.5, 12.5, 6.5, 14.0),
                        segment(6.5, 14.0, 6.5, 8.0),
                        segment(6.5, 8.0, 1.5, 2.5),
                    ]
                }
            }
            Self::Calendar => {
                const {
                    &[
                        segment(2.75, 3.0, 13.25, 3.0),
                        segment(13.25, 3.0, 14.25, 4.0),
                        segment(14.25, 4.0, 14.25, 13.0),
                        segment(14.25, 13.0, 13.25, 14.0),
                        segment(13.25, 14.0, 2.75, 14.0),
                        segment(2.75, 14.0, 1.75, 13.0),
                        segment(1.75, 13.0, 1.75, 4.0),
                        segment(1.75, 4.0, 2.75, 3.0),
                        segment(2.0, 6.25, 14.0, 6.25),
                        segment(5.0, 1.5, 5.0, 4.0),
                        segment(11.0, 1.5, 11.0, 4.0),
                        segment(5.0, 9.0, 6.0, 9.0),
                        segment(9.0, 9.0, 10.0, 9.0),
                        segment(5.0, 11.5, 6.0, 11.5),
                    ]
                }
            }
            Self::Clock => {
                const {
                    &[
                        segment(14.25, 8.0, 13.41, 11.13),
                        segment(13.41, 11.13, 11.13, 13.41),
                        segment(11.13, 13.41, 8.0, 14.25),
                        segment(8.0, 14.25, 4.88, 13.41),
                        segment(4.88, 13.41, 2.59, 11.13),
                        segment(2.59, 11.13, 1.75, 8.0),
                        segment(1.75, 8.0, 2.59, 4.88),
                        segment(2.59, 4.88, 4.87, 2.59),
                        segment(4.87, 2.59, 8.0, 1.75),
                        segment(8.0, 1.75, 11.13, 2.59),
                        segment(11.13, 2.59, 13.41, 4.87),
                        segment(13.41, 4.87, 14.25, 8.0),
                        segment(8.0, 4.5, 8.0, 8.0),
                        segment(8.0, 8.0, 10.5, 9.5),
                    ]
                }
            }
            Self::Calculator => {
                const {
                    &[
                        segment(3.75, 1.5, 12.25, 1.5),
                        segment(12.25, 1.5, 13.25, 2.5),
                        segment(13.25, 2.5, 13.25, 13.5),
                        segment(13.25, 13.5, 12.25, 14.5),
                        segment(12.25, 14.5, 3.75, 14.5),
                        segment(3.75, 14.5, 2.75, 13.5),
                        segment(2.75, 13.5, 2.75, 2.5),
                        segment(2.75, 2.5, 3.75, 1.5),
                        segment(5.5, 4.5, 10.5, 4.5),
                        segment(5.25, 8.0, 5.75, 8.0),
                        segment(7.75, 8.0, 8.25, 8.0),
                        segment(10.25, 8.0, 10.75, 8.0),
                        segment(5.25, 11.5, 5.75, 11.5),
                        segment(7.75, 11.5, 8.25, 11.5),
                        segment(10.25, 11.5, 10.75, 11.5),
                    ]
                }
            }
            Self::MoreHorizontal => {
                const {
                    &[
                        segment(2.65, 8.0, 3.35, 8.0),
                        segment(7.65, 8.0, 8.35, 8.0),
                        segment(12.65, 8.0, 13.35, 8.0),
                    ]
                }
            }
            Self::Save => {
                const {
                    &[
                        segment(2.0, 2.0, 11.0, 2.0),
                        segment(11.0, 2.0, 14.0, 5.0),
                        segment(14.0, 5.0, 14.0, 14.0),
                        segment(14.0, 14.0, 2.0, 14.0),
                        segment(2.0, 14.0, 2.0, 2.0),
                        segment(5.0, 2.0, 5.0, 6.0),
                        segment(5.0, 6.0, 10.0, 6.0),
                        segment(10.0, 6.0, 10.0, 2.0),
                        segment(5.0, 14.0, 5.0, 9.0),
                        segment(5.0, 9.0, 11.0, 9.0),
                        segment(11.0, 9.0, 11.0, 14.0),
                    ]
                }
            }
            Self::Pin => {
                const {
                    &[
                        segment(5.0, 2.0, 11.0, 2.0),
                        segment(6.0, 2.0, 6.0, 7.0),
                        segment(10.0, 2.0, 10.0, 7.0),
                        segment(6.0, 7.0, 3.5, 10.0),
                        segment(3.5, 10.0, 12.5, 10.0),
                        segment(12.5, 10.0, 10.0, 7.0),
                        segment(8.0, 10.0, 8.0, 14.0),
                    ]
                }
            }
            Self::FolderOpen => {
                const {
                    &[
                        segment(2.0, 12.5, 2.0, 3.0),
                        segment(2.0, 3.0, 6.0, 3.0),
                        segment(6.0, 3.0, 8.0, 5.0),
                        segment(8.0, 5.0, 13.0, 5.0),
                        segment(13.0, 5.0, 13.0, 7.0),
                        segment(2.0, 12.5, 5.0, 7.0),
                        segment(5.0, 7.0, 14.0, 7.0),
                        segment(14.0, 7.0, 11.0, 12.5),
                        segment(11.0, 12.5, 2.0, 12.5),
                    ]
                }
            }
            Self::OpenWindow => {
                const {
                    &[
                        segment(6., 3., 2., 3.),
                        segment(2., 3., 2., 14.),
                        segment(2., 14., 13., 14.),
                        segment(13., 14., 13., 10.),
                        segment(7., 9., 14., 2.),
                        segment(9., 2., 14., 2.),
                        segment(14., 2., 14., 7.),
                    ]
                }
            }
            Self::DockWindow => {
                const {
                    &[
                        segment(6., 2., 14., 2.),
                        segment(14., 2., 14., 13.),
                        segment(14., 13., 6., 13.),
                        segment(1., 8., 10., 8.),
                        segment(1., 8., 4.5, 4.5),
                        segment(1., 8., 4.5, 11.5),
                    ]
                }
            }
            Self::Unpin => {
                const {
                    &[
                        segment(1., 8., 6., 8.),
                        segment(6., 3., 6., 13.),
                        segment(6., 3., 8., 5.),
                        segment(6., 13., 8., 11.),
                        segment(8., 5., 14., 5.),
                        segment(8., 11., 14., 11.),
                        segment(14., 4., 14., 12.),
                    ]
                }
            }
            Self::Copy => {
                const {
                    &[
                        segment(5.0, 5.0, 13.0, 5.0),
                        segment(13.0, 5.0, 13.0, 14.0),
                        segment(13.0, 14.0, 5.0, 14.0),
                        segment(5.0, 14.0, 5.0, 5.0),
                        segment(3.0, 11.0, 2.0, 11.0),
                        segment(2.0, 11.0, 2.0, 2.0),
                        segment(2.0, 2.0, 10.0, 2.0),
                        segment(10.0, 2.0, 10.0, 3.0),
                    ]
                }
            }
            Self::Edit => {
                const {
                    &[
                        segment(2.0, 14.0, 3.0, 10.0),
                        segment(3.0, 10.0, 11.0, 2.0),
                        segment(11.0, 2.0, 14.0, 5.0),
                        segment(14.0, 5.0, 6.0, 13.0),
                        segment(6.0, 13.0, 2.0, 14.0),
                        segment(9.0, 4.0, 12.0, 7.0),
                        segment(3.0, 10.0, 6.0, 13.0),
                    ]
                }
            }
            Self::Eraser => {
                const {
                    &[
                        segment(2.0, 10.0, 9.0, 3.0),
                        segment(9.0, 3.0, 14.0, 8.0),
                        segment(14.0, 8.0, 9.0, 13.0),
                        segment(9.0, 13.0, 5.0, 13.0),
                        segment(5.0, 13.0, 2.0, 10.0),
                        segment(5.0, 7.0, 10.0, 12.0),
                        segment(9.0, 13.0, 14.0, 13.0),
                    ]
                }
            }
            Self::Sun => {
                const {
                    &[
                        segment(6.5, 4.5, 9.5, 4.5),
                        segment(9.5, 4.5, 11.5, 6.5),
                        segment(11.5, 6.5, 11.5, 9.5),
                        segment(11.5, 9.5, 9.5, 11.5),
                        segment(9.5, 11.5, 6.5, 11.5),
                        segment(6.5, 11.5, 4.5, 9.5),
                        segment(4.5, 9.5, 4.5, 6.5),
                        segment(4.5, 6.5, 6.5, 4.5),
                        segment(8.0, 1.0, 8.0, 2.0),
                        segment(8.0, 14.0, 8.0, 15.0),
                        segment(1.0, 8.0, 2.0, 8.0),
                        segment(14.0, 8.0, 15.0, 8.0),
                        segment(3.0, 3.0, 3.7, 3.7),
                        segment(12.3, 12.3, 13.0, 13.0),
                        segment(3.0, 13.0, 3.7, 12.3),
                        segment(12.3, 3.7, 13.0, 3.0),
                    ]
                }
            }
            Self::Moon => {
                const {
                    &[
                        segment(9.0, 2.0, 5.0, 3.0),
                        segment(5.0, 3.0, 2.5, 6.0),
                        segment(2.5, 6.0, 2.5, 10.0),
                        segment(2.5, 10.0, 5.0, 13.0),
                        segment(5.0, 13.0, 9.0, 14.0),
                        segment(9.0, 14.0, 12.0, 12.5),
                        segment(12.0, 12.5, 14.0, 9.0),
                        segment(14.0, 9.0, 10.0, 10.0),
                        segment(10.0, 10.0, 7.0, 8.0),
                        segment(7.0, 8.0, 7.0, 5.0),
                        segment(7.0, 5.0, 9.0, 2.0),
                    ]
                }
            }
            Self::GroupedList => {
                const {
                    &[
                        segment(2., 3., 7., 3.),
                        segment(4., 6., 4., 13.),
                        segment(4., 8., 7., 8.),
                        segment(9., 8., 14., 8.),
                        segment(4., 13., 7., 13.),
                        segment(9., 13., 14., 13.),
                    ]
                }
            }
            Self::FlatList => {
                const {
                    &[
                        segment(2., 3., 3., 3.),
                        segment(6., 3., 14., 3.),
                        segment(2., 8., 3., 8.),
                        segment(6., 8., 14., 8.),
                        segment(2., 13., 3., 13.),
                        segment(6., 13., 14., 13.),
                    ]
                }
            }
            Self::Backspace => {
                const {
                    &[
                        segment(1.0, 8.0, 5.0, 3.0),
                        segment(5.0, 3.0, 14.0, 3.0),
                        segment(14.0, 3.0, 14.0, 13.0),
                        segment(14.0, 13.0, 5.0, 13.0),
                        segment(5.0, 13.0, 1.0, 8.0),
                        segment(7.0, 6.0, 11.0, 10.0),
                        segment(11.0, 6.0, 7.0, 10.0),
                    ]
                }
            }
            Self::Eye => {
                const {
                    &[
                        segment(1.0, 8.0, 4.0, 4.5),
                        segment(4.0, 4.5, 8.0, 3.0),
                        segment(8.0, 3.0, 12.0, 4.5),
                        segment(12.0, 4.5, 15.0, 8.0),
                        segment(15.0, 8.0, 12.0, 11.5),
                        segment(12.0, 11.5, 8.0, 13.0),
                        segment(8.0, 13.0, 4.0, 11.5),
                        segment(4.0, 11.5, 1.0, 8.0),
                        segment(6.0, 7.0, 8.0, 5.5),
                        segment(8.0, 5.5, 10.0, 7.0),
                        segment(10.0, 7.0, 10.0, 9.0),
                        segment(10.0, 9.0, 8.0, 10.5),
                        segment(8.0, 10.5, 6.0, 9.0),
                        segment(6.0, 9.0, 6.0, 7.0),
                    ]
                }
            }
            Self::Lock => {
                const {
                    &[
                        segment(3.0, 7.0, 13.0, 7.0),
                        segment(13.0, 7.0, 13.0, 14.0),
                        segment(13.0, 14.0, 3.0, 14.0),
                        segment(3.0, 14.0, 3.0, 7.0),
                        segment(5.0, 7.0, 5.0, 4.0),
                        segment(5.0, 4.0, 6.5, 2.0),
                        segment(6.5, 2.0, 9.5, 2.0),
                        segment(9.5, 2.0, 11.0, 4.0),
                        segment(11.0, 4.0, 11.0, 7.0),
                        segment(8.0, 10.0, 8.0, 11.5),
                    ]
                }
            }
        }
    }
}

/// One coverage pass per stroke group. The caller supplies the final clip.
fn paint_segments(
    scene: &mut Scene,
    geometry: &[StrokeSegment],
    bounds: Rect,
    clip: Rect,
    color: Color,
    thickness: f32,
) {
    let size = bounds.width.min(bounds.height);
    if size <= 0. || color.a == 0. || geometry.is_empty() {
        return;
    }
    let scale = size / 16.;
    let x = bounds.x + (bounds.width - size) * 0.5;
    let y = bounds.y + (bounds.height - size) * 0.5;
    let transform = |p: Point| Point::new(x + p.x * scale, y + p.y * scale);
    let mut buffer = [segment(0., 0., 0., 0.); rust_desktop_ui_core::MAX_STROKE_SEGMENTS];
    let Some(segments) = buffer.get_mut(..geometry.len()) else {
        return;
    };
    for (out, line) in segments.iter_mut().zip(geometry) {
        *out = StrokeSegment {
            start: transform(line.start),
            end: transform(line.end),
        };
    }
    scene.stroke_path(segments, clip, thickness * scale, color);
}

pub(crate) fn paint_icon(
    scene: &mut Scene,
    symbol: IconSymbol,
    bounds: Rect,
    clip: Rect,
    color: Color,
) {
    if let Some(clip) = bounds.intersection(clip) {
        paint_segments(scene, symbol.segments(), bounds, clip, color, 1.5);
    }
}

/// A disclosure is centered in its hit target even for a half-height step button.
pub(crate) fn paint_disclosure(
    scene: &mut Scene,
    symbol: IconSymbol,
    bounds: Rect,
    clip: Rect,
    color: Color,
) {
    let Some(clip) = bounds.intersection(clip) else {
        return;
    };
    let size = 16.0_f32.min(bounds.width).min(bounds.height * 1.5);
    let rect = Rect::new(
        bounds.x + (bounds.width - size) * 0.5,
        bounds.y + (bounds.height - size) * 0.5,
        size,
        size,
    );
    if let Some(clip) = rect.intersection(clip) {
        paint_segments(scene, symbol.segments(), rect, clip, color, 1.25);
    }
}

/// One uniform 16-unit viewport shared by fills and strokes. Coordinates
/// stay in logical units, so a change of DPI never switches the artwork.
struct Glyph<'a> {
    scene: &'a mut Scene,
    bounds: Rect,
    clip: Rect,
    scale: f32,
}

impl Glyph<'_> {
    fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::new(
            self.bounds.x + x * self.scale,
            self.bounds.y + y * self.scale,
            w * self.scale,
            h * self.scale,
        )
    }

    fn panel(&mut self, rect: [f32; 4], radius: f32, color: Color) {
        let [x, y, w, h] = rect;
        self.scene
            .rounded_fill(self.rect(x, y, w, h), self.clip, radius * self.scale, color);
    }

    fn circle(&mut self, x: f32, y: f32, r: f32, stroke: Option<f32>, color: Color) {
        self.scene.ellipse(
            self.rect(x - r, y - r, 2. * r, 2. * r),
            self.clip,
            stroke.map(|v| v * self.scale),
            color,
        );
    }

    fn shape(&mut self, points: &[(f32, f32)], color: Color) {
        let contour = points
            .iter()
            .map(|&(x, y)| {
                Point::new(
                    self.bounds.x + x * self.scale,
                    self.bounds.y + y * self.scale,
                )
            })
            .collect();
        // Very small controls can collapse to zero extent after translation.
        let _ = self.scene.fill_path(FillPath {
            contours: vec![contour],
            clip: self.clip,
            rule: FillRule::NonZero,
            color,
        });
    }

    fn lines(&mut self, lines: &[StrokeSegment], width: f32, color: Color) {
        paint_segments(self.scene, lines, self.bounds, self.clip, color, width);
    }

    fn paint(&mut self, symbol: IconSymbol, dark: bool, ink: Color) {
        use IconSymbol::*;
        let detailed = self.scale >= 1.5;
        let line = if detailed { 1.05 } else { 1.35 };
        let pair = |light, night| if dark { night } else { light };
        let blue = pair(Color::rgb(20, 103, 181), Color::rgb(107, 195, 255));
        let sky = pair(Color::rgb(181, 222, 255), Color::rgb(32, 85, 134));
        let green = pair(Color::rgb(21, 131, 84), Color::rgb(78, 203, 146));
        let coral = pair(Color::rgb(202, 60, 67), Color::rgb(255, 136, 135));
        let amber = pair(Color::rgb(164, 90, 5), Color::rgb(255, 199, 97));
        let gold = pair(Color::rgb(255, 193, 70), Color::rgb(192, 119, 20));
        let paper = pair(Color::rgb(255, 255, 255), Color::rgb(24, 36, 49));
        let slate = pair(Color::rgb(62, 78, 94), Color::rgb(199, 216, 232));
        let lines = symbol.segments();
        match symbol {
            Check => {
                self.circle(8., 8., 7., None, green);
                self.lines(
                    &[segment(4.1, 8.1, 6.8, 10.8), segment(6.8, 10.8, 12., 5.3)],
                    if detailed { 1.45 } else { 1.65 },
                    paper,
                );
            }
            Save => {
                self.shape(
                    &[
                        (1.5, 2.5),
                        (2.5, 1.5),
                        (11., 1.5),
                        (14.5, 5.),
                        (14.5, 13.5),
                        (13.5, 14.5),
                        (2.5, 14.5),
                        (1.5, 13.5),
                    ],
                    blue,
                );
                self.panel([4., 1.5, 6.5, 4.5], 0.65, sky);
                self.panel([8., 2., 1.5, 3.], 0.3, slate);
                self.panel([4., 8., 8., 6.5], 0.7, paper);
                self.lines(&[segment(4., 14., 12., 14.)], 1., blue);
                if detailed {
                    self.lines(
                        &[segment(6., 10., 10., 10.), segment(6., 12., 9., 12.)],
                        0.8,
                        blue,
                    );
                }
            }
            FolderOpen => {
                self.shape(
                    &[
                        (1., 12.8),
                        (1., 3.),
                        (2., 2.),
                        (6.3, 2.),
                        (8., 3.8),
                        (12.5, 3.8),
                        (13.3, 4.6),
                        (13.3, 7.),
                        (11., 13.5),
                        (1.7, 13.5),
                    ],
                    amber,
                );
                self.panel([2.4, 5., 9.7, 6.8], 0.55, paper);
                self.shape(&[(1.25, 13.), (3.7, 6.75), (15., 6.75), (12.45, 13.)], gold);
                self.lines(
                    &[
                        segment(1.25, 13., 3.7, 6.75),
                        segment(3.7, 6.75, 15., 6.75),
                        segment(15., 6.75, 12.45, 13.),
                        segment(12.45, 13., 1.25, 13.),
                    ],
                    0.85,
                    amber,
                );
                if detailed {
                    self.lines(&[segment(5., 8.35, 12.7, 8.35)], 0.7, paper);
                }
            }
            Copy => {
                self.lines(&lines[4..], line, slate);
                self.panel([5., 5., 8., 9.], 1., sky);
                self.lines(&lines[..4], line, blue);
                if detailed {
                    self.lines(
                        &[segment(7., 8., 11., 8.), segment(7., 10.5, 10., 10.5)],
                        1.,
                        blue,
                    );
                }
            }
            Edit => {
                self.shape(
                    &[(2., 14.), (3., 10.), (11., 2.), (14., 5.), (6., 13.)],
                    gold,
                );
                self.shape(&[(9., 4.), (11., 2.), (14., 5.), (12., 7.)], coral);
                self.lines(lines, line * 0.85, slate);
            }
            Eraser => {
                self.shape(
                    &[
                        (1.4, 10.2),
                        (5.4, 6.2),
                        (9.8, 10.6),
                        (7., 13.4),
                        (4.6, 13.4),
                    ],
                    blue,
                );
                self.shape(
                    &[
                        (6., 5.6),
                        (10., 1.6),
                        (10.9, 1.6),
                        (14.4, 5.1),
                        (14.4, 6.),
                        (10.4, 10.),
                    ],
                    coral,
                );
                self.lines(&[segment(9., 13.5, 14.5, 13.5)], line, slate);
                if detailed {
                    self.lines(&[segment(8.1, 5.7, 10.4, 3.4)], 0.8, paper);
                }
            }
            OpenWindow | DockWindow => {
                let split = if symbol == OpenWindow { 4 } else { 3 };
                self.lines(&lines[..split], line, slate);
                self.lines(&lines[split..], line, blue);
            }
            Unpin => self.lines(lines, line, ink),
            Pin => {
                self.lines(&[segment(8., 10., 8., 14.5)], line, slate);
                self.shape(
                    &[
                        (5.5, 2.),
                        (10.5, 2.),
                        (10.5, 6.7),
                        (13., 10.3),
                        (3., 10.3),
                        (5.5, 6.7),
                    ],
                    blue,
                );
                self.lines(
                    &[segment(4.6, 2., 11.4, 2.), segment(3., 10., 13., 10.)],
                    line,
                    blue,
                );
                if detailed {
                    self.lines(&[segment(7., 3.8, 7., 6.6)], 0.9, sky);
                }
            }
            Calendar => {
                self.panel([1.75, 3., 12.5, 11.], 1., paper);
                self.lines(&lines[..8], line, slate);
                self.panel([1.1, 2.55, 13.8, 4.], 1., coral);
                self.lines(&lines[9..11], line, slate);
                self.lines(&lines[11..], line, slate);
                self.panel([8.6, 10.6, 2.9, 2.], 0.4, blue);
            }
            Clock => {
                self.circle(8., 8., 6.9, None, paper);
                self.circle(8., 8., 6.9, Some(line), blue);
                self.lines(&lines[12..], line, ink);
                self.circle(8., 8., 1., None, coral);
            }
            Calculator => {
                self.panel([2., 1., 12., 14.], 1.7, slate);
                self.panel([4., 3., 8., 3.], 0.65, paper);
                self.panel([9.75, 7.5, 2.5, 5.5], 0.65, blue);
                self.lines(
                    &[
                        segment(5., 8.5, 5.25, 8.5),
                        segment(8., 8.5, 8.25, 8.5),
                        segment(5., 12., 5.25, 12.),
                        segment(8., 12., 8.25, 12.),
                    ],
                    1.55,
                    paper,
                );
                self.lines(&[segment(11., 8.75, 11., 11.75)], 1., paper);
            }
            Search => {
                self.lines(&lines[12..], 1.8, slate);
                self.circle(6.7, 6.7, 5.3, None, sky);
                self.circle(6.7, 6.7, 5.3, Some(line), blue);
                if detailed {
                    self.lines(&[segment(4.5, 6., 5.8, 4.7)], 1., paper);
                }
            }
            Filter => {
                self.shape(
                    &[
                        (1.5, 2.5),
                        (14.5, 2.5),
                        (9.5, 8.),
                        (9.5, 12.5),
                        (6.5, 14.),
                        (6.5, 8.),
                    ],
                    sky,
                );
                self.lines(lines, line, blue);
            }
            Lock => {
                self.lines(&lines[4..9], line, slate);
                self.panel([2.5, 6.5, 11., 8.], 1.6, amber);
                self.lines(&lines[9..], line, paper);
                self.circle(8., 9.8, 1.2, None, paper);
            }
            Eye => {
                self.lines(&lines[..8], line, slate);
                self.circle(8., 8., 2.85, None, blue);
                if detailed {
                    self.circle(7.25, 7.25, 0.8, None, paper);
                }
            }
            Sun => {
                self.circle(8., 8., 3.95, None, gold);
                self.circle(8., 8., 3.95, Some(0.9), amber);
                self.lines(&lines[8..], line, amber);
            }
            Moon => {
                self.shape(
                    &[
                        (9., 1.7),
                        (7.7, 3.3),
                        (7.2, 5.),
                        (7.35, 6.5),
                        (8.2, 8.),
                        (9.6, 9.),
                        (11.2, 9.45),
                        (12.7, 9.2),
                        (14.4, 8.4),
                        (14., 10.4),
                        (12.7, 12.4),
                        (10.7, 13.8),
                        (8., 14.4),
                        (5.6, 13.95),
                        (3.45, 12.6),
                        (2.1, 10.45),
                        (1.6, 8.),
                        (2.1, 5.6),
                        (3.4, 3.6),
                        (5.35, 2.2),
                        (7.35, 1.65),
                    ],
                    blue,
                );
                if detailed {
                    self.shape(
                        &[
                            (11.7, 1.6),
                            (12.4, 3.6),
                            (14.4, 4.3),
                            (12.4, 5.),
                            (11.7, 7.),
                            (11., 5.),
                            (9., 4.3),
                            (11., 3.6),
                        ],
                        amber,
                    );
                }
            }
            GroupedList => {
                self.lines(&lines[1..], line, ink);
                self.panel([1.5, 1.75, 6., 2.5], 0.7, blue);
            }
            FlatList => {
                for row in lines.chunks_exact(2) {
                    self.lines(&row[..1], 2., blue);
                    self.lines(&row[1..], line, ink);
                }
            }
            Backspace => {
                self.lines(&lines[..5], line, ink);
                self.lines(&lines[5..], line, coral);
            }
            MoreHorizontal => {
                for x in [3., 8., 13.] {
                    self.circle(x, 8., 1.15, None, ink);
                }
            }
            Add | Remove | Close | ChevronDown | ChevronRight | ChevronLeft | ChevronUp => {
                self.lines(lines, if detailed { 1.15 } else { 1.5 }, ink);
            }
        }
    }
}

/// Shared Fluent presentation for icons, buttons, editor actions and menus.
/// Callers retain the monochrome path for disabled or explicitly colored icons.
pub(crate) fn paint_icon_themed(
    scene: &mut Scene,
    symbol: IconSymbol,
    bounds: Rect,
    clip: Rect,
    foreground: Color,
    theme: Theme,
) {
    if !theme.is_fluent() || theme.is_high_contrast() {
        paint_icon(scene, symbol, bounds, clip, foreground);
        return;
    }
    let Some(clip) = bounds.intersection(clip) else {
        return;
    };
    let size = bounds.width.min(bounds.height);
    if size <= 0. || foreground.a == 0. {
        return;
    }
    // Custom palettes own all colors. A density change alone does not opt
    // out of the default artwork. Avoid overlapping fills with partial alpha.
    if foreground.a == 1. && theme.uses_symbol_palette() {
        let square = Rect::new(
            bounds.x + (bounds.width - size) * 0.5,
            bounds.y + (bounds.height - size) * 0.5,
            size,
            size,
        );
        Glyph {
            scene,
            bounds: square,
            clip,
            scale: size / 16.,
        }
        .paint(symbol, theme.is_dark(), foreground);
        return;
    }
    // Preserve the contour variant for a configured accent or partial opacity.
    let accent = Color {
        a: foreground.a,
        ..theme.tokens().focus
    };
    let geometry = symbol.segments();
    // Partition existing segments without redrawing either part. Each color
    // has a single coverage operation, including crossings within that part.
    let (first_color, split, last_color) = match symbol {
        IconSymbol::Check | IconSymbol::Moon | IconSymbol::Sun => (accent, geometry.len(), accent),
        IconSymbol::Save => (accent, 5, foreground),
        IconSymbol::Pin => (accent, 6, foreground),
        IconSymbol::OpenWindow => (foreground, 4, accent),
        IconSymbol::DockWindow => (foreground, 3, accent),
        IconSymbol::Copy => (accent, 4, foreground),
        IconSymbol::Edit => (accent, 5, foreground),
        IconSymbol::Eraser => (accent, 3, foreground),
        IconSymbol::FolderOpen => (foreground, 5, accent),
        IconSymbol::Close
        | IconSymbol::Add
        | IconSymbol::Remove
        | IconSymbol::ChevronDown
        | IconSymbol::ChevronRight
        | IconSymbol::ChevronUp
        | IconSymbol::ChevronLeft
        | IconSymbol::Search
        | IconSymbol::Filter
        | IconSymbol::Calendar
        | IconSymbol::Clock
        | IconSymbol::Calculator
        | IconSymbol::MoreHorizontal
        | IconSymbol::Lock
        | IconSymbol::Eye
        | IconSymbol::GroupedList
        | IconSymbol::Unpin
        | IconSymbol::FlatList
        | IconSymbol::Backspace => (foreground, geometry.len(), foreground),
    };
    paint_segments(scene, &geometry[..split], bounds, clip, first_color, 1.3);
    paint_segments(scene, &geometry[split..], bounds, clip, last_color, 1.3);
}
