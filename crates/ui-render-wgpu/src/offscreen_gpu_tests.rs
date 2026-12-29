use super::*;
use rust_desktop_ui_core::{
    FillPath, FillRule, ImagePrimitive, ImageSampling, Point, StrokeSegment, TextRun,
};

fn block_on<F: std::future::Future>(future: F) -> F::Output {
    struct Wake(std::thread::Thread);
    impl std::task::Wake for Wake {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }
    let waker = std::task::Waker::from(Arc::new(Wake(std::thread::current())));
    let mut cx = std::task::Context::from_waker(&waker);
    let mut future = std::pin::pin!(future);
    let deadline = std::time::Instant::now() + Duration::from_secs(30);
    loop {
        if let std::task::Poll::Ready(value) = future.as_mut().poll(&mut cx) {
            return value;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "GPU initialization deadline"
        );
        std::thread::park_timeout(Duration::from_millis(50));
    }
}

#[test]
#[ignore = "requires a native hardware GPU"]
fn offscreen_gpu_shared_scene_alpha_clip_cache_and_stride() {
    let mut renderer = block_on(OffscreenRenderer::new()).unwrap();
    println!("offscreen hardware: {:?}", renderer.adapter_info());
    let clip = Rect::new(0.0, 0.0, 97.0, 96.0);
    let mut scene = Scene::default();
    let square = |x: f32, y: f32, s: f32| {
        vec![
            Point::new(x, y),
            Point::new(x + s, y),
            Point::new(x + s, y + s),
            Point::new(x, y + s),
        ]
    };
    scene.text(TextRun::new(
        "PDF",
        Rect::new(2.0, 0.0, 90.0, 20.0),
        Color::rgb(0, 0, 0),
        12.0,
    ));
    scene
        .fill_path(FillPath {
            contours: vec![square(8.0, 20.0, 32.0), square(16.0, 28.0, 16.0)],
            clip,
            rule: FillRule::EvenOdd,
            color: Color {
                a: 0.5,
                ..Color::rgb(255, 0, 0)
            },
        })
        .unwrap();
    scene.fill(Rect::new(60.0, 20.0, 20.0, 20.0), Color::rgb(0, 255, 0));
    scene.rounded_fill(
        Rect::new(60.0, 45.0, 20.0, 10.0),
        clip,
        5.0,
        Color::rgb(0, 0, 255),
    );
    scene.ellipse(
        Rect::new(12.0, 70.0, 20.0, 10.0),
        clip,
        None,
        Color::rgb(0, 0, 255),
    );
    scene.stroke_path(
        &[StrokeSegment {
            start: Point::new(50.0, 80.0),
            end: Point::new(80.0, 80.0),
        }],
        clip,
        2.0,
        Color::rgb(0, 0, 0),
    );
    let bitmap = Bitmap::new_rgba8(
        2,
        2,
        vec![255, 0, 0, 255, 0, 255, 0, 0, 0, 0, 255, 128, 0, 255, 0, 255],
    )
    .unwrap();
    let mut image = ImagePrimitive::new(bitmap, Rect::new(60.0, 58.0, 24.0, 16.0));
    image.sampling = ImageSampling::Nearest;
    scene.image(image);
    let saved = scene.clone();
    let mut last_id = None;
    for (index, scale) in [1.0_f32, 1.5, 2.0].into_iter().enumerate() {
        let size = [(97.0 * scale).ceil() as u32, (96.0 * scale).ceil() as u32];
        let bitmap = renderer.render(&scene, size, scale).unwrap();
        assert_eq!((bitmap.width(), bitmap.height()), (size[0], size[1]));
        assert_ne!(last_id, Some(bitmap.id()));
        last_id = Some(bitmap.id());
        let pixel = |x: f32, y: f32| {
            let offset = ((y * scale) as usize * size[0] as usize + (x * scale) as usize) * 4;
            &bitmap.pixels()[offset..offset + 4]
        };
        for (label, x, y, expected) in [
            ("hole", 24.0, 36.0, [255, 255, 255, 255]),
            ("linear alpha", 12.0, 24.0, [255, 188, 188, 255]),
            ("rectangle", 70.0, 30.0, [0, 255, 0, 255]),
            ("rounded center", 70.0, 50.0, [0, 0, 255, 255]),
            ("rounded corner", 60.0, 45.0, [255, 255, 255, 255]),
            ("ellipse", 22.0, 75.0, [0, 0, 255, 255]),
            ("stroke", 60.0, 80.0, [0, 0, 0, 255]),
            ("opaque image", 66.0, 61.0, [255, 0, 0, 255]),
            ("transparent image", 78.0, 61.0, [255, 255, 255, 255]),
            ("half image", 66.0, 70.0, [187, 187, 255, 255]),
        ] {
            let actual = pixel(x, y);
            assert!(
                actual
                    .iter()
                    .zip(expected)
                    .all(|(&a, b)| i16::from(a).abs_diff(b) <= 2),
                "{scale} {label}: {actual:?}"
            );
            println!("PASS {scale} {label}: {actual:?}");
        }
        assert!(bitmap.pixels().chunks_exact(4).all(|p| p[3] == 255));
        let stats = renderer.stats();
        assert_eq!(stats.fill_paths, 1);
        assert_eq!(stats.images, 1);
        assert!(stats.glyphs > 0);
        assert_eq!(stats.missing_glyphs, 0);
        assert_eq!(stats.uploaded_images, usize::from(index == 0));
        assert_eq!(scene, saved);
        let completed = renderer.render_and_wait(&scene, size, scale).unwrap();
        assert_eq!(completed.draw_calls, stats.draw_calls);
        assert_eq!(completed.stroke_paths, 1);
        assert_eq!(completed.stroke_upload_bytes(), 304);
        assert_eq!(completed.uploaded_images, 0);
        assert_eq!(completed.glyphs, stats.glyphs);
        assert_eq!(scene, saved);
        assert!(renderer.render_and_wait(&scene, [0, 1], scale).is_err());
        assert!(renderer.render_and_wait(&scene, size, f32::NAN).is_err());
        assert_eq!(renderer.stats().draw_calls, completed.draw_calls);
        assert!(renderer.render(&scene, [0, 1], scale).is_err());
    }
}

#[test]
#[ignore = "requires a native hardware GPU"]
fn small_text_coverage_precedes_opacity_and_leaves_light_ink_and_large_text_alone() {
    use rust_desktop_ui_text::TextEngine;

    let mut renderer = block_on(OffscreenRenderer::new()).unwrap();
    let mut engine = TextEngine::new();
    let black = Color::rgb(0, 0, 0);
    let white = Color::rgb(255, 255, 255);
    let bounds = Rect::new(0.0, 0.0, 80.0, 80.0);
    // Reuse the same cached mask across different foregrounds and opacities.
    // The last two cases also check physical font size at high DPI.
    for (size, scale, ink, opacity, gain) in [
        (14.0, 1.0, black, 1.0, 0.85),
        (14.0, 1.0, black, 0.5, 0.85),
        (14.0, 1.0, white, 1.0, 0.0),
        (14.0, 1.0, black, 0.0, 0.85),
        (18.0, 1.5, black, 1.0, 0.425),
        (18.0, 2.0, black, 1.0, 0.0),
    ] {
        let run = TextRun::new("W", bounds, Color { a: opacity, ..ink }, size);
        let prepared = engine.prepare(&run, scale).unwrap();
        assert_eq!(prepared.glyphs.len(), 1);
        let glyph = &prepared.glyphs[0];
        assert_eq!(glyph.key.font_size_px(), size * scale);
        let mut scene = Scene::default();
        scene.fill(bounds, if ink == black { white } else { black });
        scene.text(run);
        let width = (bounds.width * scale) as u32;
        let frame = renderer.render(&scene, [width; 2], scale).unwrap();
        let mut partial = 0;
        for (i, p) in glyph.bitmap.rgba.chunks_exact(4).enumerate() {
            let x = glyph.position.x as i32 + (i % glyph.bitmap.width as usize) as i32;
            let y = glyph.position.y as i32 + (i / glyph.bitmap.width as usize) as i32;
            if !(0..width as i32).contains(&x) || !(0..width as i32).contains(&y) {
                continue;
            }
            let a = f32::from(p[3]) / 255.0;
            partial += usize::from((0.2..0.8).contains(&a));
            let amount = opacity * (a + gain * a * (1.0 - a));
            let linear = if ink == black { 1.0 - amount } else { amount };
            let expected = (linear_to_srgb(linear) * 255.0).round() as u8;
            let offset = (y as usize * width as usize + x as usize) * 4;
            let rgb = &frame.pixels()[offset..offset + 3];
            // Near black a single fixed-point blend step can span several
            // sRGB codes. Bound that error in linear light as well.
            assert!(
                rgb.iter().all(|v| v.abs_diff(expected) <= 2
                    || (srgb_to_linear(f32::from(*v) / 255.0) - linear).abs() <= 1.0 / 255.0),
                "size {size} scale {scale} opacity {opacity} coverage {a}: {rgb:?} vs {expected}"
            );
        }
        assert!(partial > 0);
    }
}

#[test]
#[ignore = "requires a native hardware GPU"]
fn rounded_surface_shadow_fades_once_and_respects_clip_order_and_dpi() {
    use rust_desktop_ui_core::SurfaceShadow;
    let mut renderer = block_on(OffscreenRenderer::new()).unwrap();
    let face = Rect::new(16., 12., 48., 24.);
    let shadow = SurfaceShadow {
        offset: Point::new(0., 2.),
        blur: 10.,
        opacity: 0.4,
    };
    let clip = Rect::new(12., 0., 68., 52.);
    let mut scene = Scene::default();
    scene.rounded_surface(face, clip, 6., Color::rgb(255, 255, 255), Some(shadow));
    scene.fill(Rect::new(48., 38., 4., 5.), Color::rgb(255, 0, 0));
    // The second copy has a translucent blue face. At its centre the black
    // shadow covers 40% of white, followed by a 50% blue fill in linear light.
    scene.rounded_surface(
        Rect::new(96., 12., 48., 24.),
        Rect::new(80., 0., 80., 52.),
        6.,
        Color {
            a: 0.5,
            ..Color::rgb(0, 0, 255)
        },
        Some(shadow),
    );
    for scale in [1.0, 1.25, 1.5, 1.75, 2.] {
        let w = (160. * scale) as u32;
        let frame = renderer
            .render(&scene, [w, (52. * scale) as u32], scale)
            .unwrap();
        let pixel = |x: u32, y: u32| {
            let p = ((y * w + x) * 4) as usize;
            <[u8; 3]>::try_from(&frame.pixels()[p..p + 3]).unwrap()
        };
        let at = |x: f32, y: f32| pixel((x * scale) as u32, (y * scale) as u32);
        assert_eq!(at(32., 24.), [255; 3]);
        assert_eq!(at(10., 24.), [255; 3]);
        assert!(at(14., 24.)[0] < 255);
        assert!(at(16., 12.)[0] < 255);
        assert!(at(32., 37.)[0] < at(32., 10.)[0]);
        assert_eq!(at(49., 40.), [255, 0, 0]);
        let ramp: Vec<_> = ((36. * scale) as u32..=(48. * scale) as u32)
            .map(|y| pixel((32. * scale) as u32, y)[0])
            .collect();
        assert_eq!(ramp.last(), Some(&255));
        assert!(ramp.windows(2).all(|p| p[0] <= p[1]), "{scale}: {ramp:?}");
        assert!(ramp.windows(2).filter(|p| p[0] != p[1]).count() >= 8);
        for (byte, value) in at(120., 24.).into_iter().zip([0.3, 0.3, 0.8]) {
            assert!(byte.abs_diff((linear_to_srgb(value) * 255.).round() as u8) <= 2);
        }
        assert_eq!(renderer.stats().rectangles, 3);
    }
}

// Compare every pixel with all sixteen segments, independent of GPU binning.
#[test]
#[ignore = "requires a native hardware GPU"]
fn dense_translucent_strokes_match_the_clipped_union_at_fractional_scales() {
    let mut renderer = block_on(OffscreenRenderer::new()).unwrap();
    let clip = Rect::new(8., 4., 112., 64.);
    let segments: Vec<_> = (0..16)
        .map(|i| {
            let p =
                |i: usize| Point::new(i as f32 * 8., if i.is_multiple_of(2) { 8. } else { 63. });
            let (start, end) = match i {
                4 => (p(5), p(4)), // backwards
                7 => (p(7), p(7)), // dot
                8 => (p(8), p(6)), // cross an earlier arm
                12 => (Point::new(92., -4.), Point::new(92., 85.)),
                _ => (p(i), p(i + 1)),
            };
            StrokeSegment { start, end }
        })
        .collect();
    for width in [0.6, 2.6] {
        let mut scene = Scene::default();
        scene.stroke_path(
            &segments,
            clip,
            width,
            Color {
                a: 0.55,
                ..Color::rgb(0, 0, 0)
            },
        );
        for scale in [1., 1.25, 1.5, 1.75, 2.] {
            let size = [(128. * scale) as u32, (72. * scale) as u32];
            let bitmap = renderer.render(&scene, size, scale).unwrap();
            for (i, pixel) in bitmap.pixels().chunks_exact(4).enumerate() {
                let x = (i % size[0] as usize) as f32 + 0.5;
                let y = (i / size[0] as usize) as f32 + 0.5;
                let mut coverage = 0f32;
                if (8. * scale..120. * scale).contains(&x) && (4. * scale..68. * scale).contains(&y)
                {
                    for arm in &segments {
                        let dx = (arm.end.x - arm.start.x) * scale;
                        let dy = (arm.end.y - arm.start.y) * scale;
                        let px = x - arm.start.x * scale;
                        let py = y - arm.start.y * scale;
                        let t =
                            ((px * dx + py * dy) / (dx * dx + dy * dy).max(1e-20)).clamp(0., 1.);
                        let distance = (px - t * dx).hypot(py - t * dy);
                        coverage = coverage.max(
                            (0.5 + width * scale * 0.5 - distance)
                                .clamp(0., 1.)
                                .min(width * scale),
                        );
                    }
                }
                let expected =
                    ((1.055 * (1. - 0.55 * coverage).powf(1. / 2.4) - 0.055) * 255.).round() as u8;
                assert!(
                    pixel[..3].iter().all(|c| c.abs_diff(expected) <= 2) && pixel[3] == 255,
                    "{width} {scale} at {x},{y} {pixel:?} vs {expected}"
                );
            }
        }
    }
}
