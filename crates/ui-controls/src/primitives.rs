use crate::{ControlError, Theme};
use rust_desktop_ui_core::{Axis, Color, Point, Rect, Scene, StrokeSegment};

/// Small built-in symbols defined by this crate's own 16 by 16 line geometry.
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
/// semantic node. Its color follows the resolved button foreground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonIcon {
    pub symbol: IconSymbol,
    /// Logical pixel size in `(0, 512]`.
    pub size: f32,
    /// Gap between the icon and nonempty text in logical pixels, in `[0, 16384]`.
    pub spacing: f32,
}

impl ButtonIcon {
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

/// One transform and one coverage pass per color, including line joins.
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
    let Some(clip) = bounds.intersection(clip) else {
        return;
    };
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
    paint_segments(scene, symbol.segments(), bounds, clip, color, 1.5);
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
    paint_segments(scene, symbol.segments(), rect, clip, color, 1.25);
}

/// Ribbon-only Fluent presentation of the crate's own symbol geometry.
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
    // These are independently chosen accent colors, separate from the text
    // palette. Preserve opacity, including a fully transparent foreground.
    let tone = |light: Color, dark: Color| Color {
        a: foreground.a,
        ..if matches!(theme, Theme::Configured(_)) {
            theme.tokens().focus
        } else if theme.is_dark() {
            dark
        } else {
            light
        }
    };
    let blue = tone(Color::rgb(49, 103, 164), Color::rgb(139, 184, 232));
    let green = tone(Color::rgb(57, 115, 79), Color::rgb(145, 195, 161));
    let amber = tone(Color::rgb(158, 100, 27), Color::rgb(225, 181, 107));
    let violet = tone(Color::rgb(119, 86, 168), Color::rgb(188, 164, 223));
    let geometry = symbol.segments();
    // Partition existing segments without redrawing either part. Each color
    // has a single coverage operation, including crossings within that part.
    let (first_color, split, last_color) = match symbol {
        IconSymbol::Check => (green, geometry.len(), green),
        IconSymbol::Sun => (amber, geometry.len(), amber),
        IconSymbol::Moon => (blue, geometry.len(), blue),
        IconSymbol::Save => (blue, 5, foreground),
        IconSymbol::Pin => (blue, 6, foreground),
        IconSymbol::Copy => (blue, 4, foreground),
        IconSymbol::Edit => (blue, 5, foreground),
        IconSymbol::Eraser => (violet, 3, foreground),
        IconSymbol::FolderOpen => (foreground, 5, amber),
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
        | IconSymbol::FlatList
        | IconSymbol::Backspace => (foreground, geometry.len(), foreground),
    };
    paint_segments(scene, &geometry[..split], bounds, clip, first_color, 1.3);
    paint_segments(scene, &geometry[split..], bounds, clip, last_color, 1.3);
}
