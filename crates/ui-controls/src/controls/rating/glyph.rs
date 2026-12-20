//! Bounded star geometry shared by painting and pointer input.
use super::*;
use rust_desktop_ui_core::{FillPath, FillRule, StrokeSegment};

pub(super) fn geometry(bounds: Rect, settings: RatingSettings) -> (Rect, f32, f32) {
    let count = f32::from(settings.maximum);
    let natural = count * settings.glyph_size + (count - 1.) * settings.spacing;
    // Reserve the outer inset first. The caption uses only the space left
    // over at natural glyph size, so adding width can never shrink the stars.
    let scale = ((bounds.width - 8.).max(0.) / natural)
        .min((bounds.height - 8.).max(0.) / settings.glyph_size)
        .min(1.);
    let size = settings.glyph_size * scale;
    let gap = settings.spacing * scale;
    let width = count * size + (count - 1.) * gap;
    (
        Rect::new(
            bounds.x + 4.,
            bounds.y + (bounds.height - size) * 0.5,
            width,
            size,
        ),
        size,
        gap,
    )
}

pub(super) fn paint(
    scene: &mut Scene,
    bounds: Rect,
    clip: Rect,
    fraction: f32,
    active: Color,
    outline: Color,
) {
    let Some(clip) = bounds.intersection(clip) else {
        return;
    };
    if bounds.width < 1. || bounds.height < 1. {
        return;
    }
    // A single closed path shares its vertices with the two outline clips.
    // Avoid joining hundreds of fractional scanlines at non-integer scales.
    let points = [
        (0.50, 0.065),
        (0.635, 0.345),
        (0.94, 0.387),
        (0.716, 0.599),
        (0.773, 0.906),
        (0.50, 0.755),
        (0.227, 0.906),
        (0.284, 0.599),
        (0.06, 0.387),
        (0.365, 0.345),
    ]
    .map(|(x, y)| Point::new(bounds.x + x * bounds.width, bounds.y + y * bounds.height));
    let segments: [StrokeSegment; 10] = std::array::from_fn(|i| StrokeSegment {
        start: points[i],
        end: points[(i + 1) % 10],
    });
    let stroke = (bounds.width / 16.).clamp(0.85, 1.55);
    let filled = bounds.width * fraction.clamp(0., 1.);
    if fraction < 1. {
        let empty = Rect::new(
            bounds.x + filled,
            bounds.y,
            bounds.width - filled,
            bounds.height,
        );
        if let Some(empty) = empty.intersection(clip) {
            scene.stroke_path(&segments, empty, stroke, outline);
        }
    }
    if filled > 0.
        && let Some(part) = Rect::new(bounds.x, bounds.y, filled, bounds.height).intersection(clip)
    {
        let _ = scene.fill_path(FillPath {
            contours: vec![points.to_vec()],
            clip: part,
            rule: FillRule::NonZero,
            color: active,
        });
        scene.stroke_path(&segments, part, stroke, active);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rating_fill_is_solid_inside_polygon_and_fraction_clip() {
        for size in [8., 24., 36., 64.] {
            for fraction in [0., 0.25, 0.5, 0.75, 1.] {
                let b = Rect::new(13.25, 7.5, size, size);
                let mut scene = Scene::default();
                paint(
                    &mut scene,
                    b,
                    b,
                    fraction,
                    Color::rgb(0, 100, 255),
                    Color::rgb(100, 100, 100),
                );
                assert!(scene.rectangles.is_empty());
                assert_eq!(scene.fill_paths.len(), usize::from(fraction > 0.));
                assert_eq!(
                    scene.stroke_paths.len(),
                    if fraction > 0. && fraction < 1. { 2 } else { 1 }
                );
                if fraction == 0. {
                    continue;
                }
                let path = &scene.fill_paths[0];
                assert_eq!(path.edge_count(), Some(10));
                assert_eq!(path.clip, Rect::new(b.x, b.y, size * fraction, size));
                assert!(
                    path.edges()
                        .zip(&scene.stroke_paths[0].segments)
                        .all(|((a, b), s)| a == s.start && b == s.end)
                );
                assert!(!path.contains(Point::new(b.x + size * 0.05, b.y + size * 0.05)));
                for scale in [1., 1.25, 1.5, 1.75, 2.] {
                    for row in 0..(size * 0.24 * scale) as usize {
                        let y = b.y + size * 0.35 + (row as f32 + 0.5) / scale;
                        assert_eq!(
                            path.contains(Point::new(b.x + size * 0.5, y)),
                            fraction > 0.5
                        );
                    }
                }
            }
        }
    }
}
