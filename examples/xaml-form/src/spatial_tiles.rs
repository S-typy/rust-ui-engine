//! An illustrative offline map. All features are synthetic and defined in a
//! common world coordinate system so that adjacent XYZ tiles meet at any zoom.
use rust_desktop_ui_controls::spatial::MapTileKey;
use rust_desktop_ui_core::Bitmap;

const N: usize = 256;

// Land, blocks, parks, forest, water, side streets, main roads, road casing.
const DAY: [[u8; 3]; 8] = [
    [244, 242, 235],
    [234, 232, 225],
    [220, 235, 211],
    [197, 223, 191],
    [169, 215, 238],
    [255, 255, 255],
    [255, 250, 231],
    [224, 208, 176],
];
const NIGHT: [[u8; 3]; 8] = [
    [42, 48, 57],
    [48, 55, 64],
    [37, 58, 56],
    [35, 66, 59],
    [27, 68, 93],
    [62, 71, 82],
    [106, 101, 87],
    [60, 66, 74],
];

fn blend(base: [u8; 3], ink: [u8; 3], alpha: f32) -> [u8; 3] {
    std::array::from_fn(|i| {
        (f32::from(base[i]) + alpha.clamp(0., 1.) * (f32::from(ink[i]) - f32::from(base[i])))
            .round() as u8
    })
}

fn street(v: f32, spacing: f32) -> f32 {
    ((v + spacing * 0.5).rem_euclid(spacing) - spacing * 0.5).abs()
}

fn color(x: f32, y: f32, unit: f32, colors: &[[u8; 3]; 8]) -> [u8; 3] {
    let [land, block, park, forest, water, street_ink, road, casing] = *colors;
    let river = 24. * (x / 52.).sin() + 11. * (x / 23.).sin() + 0.22 * x + 8.;
    let channel = (y - river).abs();
    let bank = (channel - 8. - 2. * (x / 28.).cos())
        .min(((x + 163. + 24. * (y / 47.).sin()).abs() - 3.5).max(y - river));
    let green = (x / 64.).sin()
        + (y / 47.).cos()
        + 0.66 * ((x - y) / 41.).sin()
        + 0.21 * ((x + y) / 15.).cos();
    let urban = (x / 230.).powi(2) + (y / 160.).powi(2) < 1.02 + green * 0.18;
    let (u, v) = if y < river {
        (x + y * 0.27, y - x * 0.27)
    } else {
        (x - y * 0.42, y + x * 0.42)
    };
    let mut surface = if green > 1.8 {
        forest
    } else if green > 1.1 {
        park
    } else if urban {
        block
    } else {
        land
    };
    if urban && green < 1.1 && unit <= 2. {
        let local = street(u, 24.).min(street(v, 16.));
        surface = blend(surface, street_ink, 0.5 + (1.15 - local) / unit);
    }
    let ring = (((x + 18.).hypot((y + 6.) * 1.28)) - 146.).abs();
    let arterial = (y + 0.28 * x - 18. * (x / 63.).sin() + 48.)
        .abs()
        .min((x - 0.18 * y - 23. * (y / 61.).sin() - 3.).abs())
        .min(ring);
    let trunk = (y - 0.35 * x - 57. - 16. * (x / 49.).sin())
        .abs()
        .min((x + y * 0.42 + 112.).abs());
    let d = arterial.min(trunk);
    let width = (1.9 + 0.45 * unit).clamp(2., 4.);
    let base = blend(surface, water, 0.5 - bank / unit);
    let base = blend(base, casing, 0.5 + (width + 0.85 - d) / unit);
    blend(base, road, 0.5 + (width - d) / unit)
}

pub(super) fn raster(key: MapTileKey, dark: bool) -> Result<Bitmap, String> {
    let colors = if dark { &NIGHT } else { &DAY };
    let unit = 8. / (1u32 << key.zoom) as f32;
    let origin_x = key.x as f32 * N as f32 * unit - 1217.;
    let origin_y = key.y as f32 * N as f32 * unit - 737.;
    let mut pixels = Vec::with_capacity(N * N * 4);
    for row in 0..N {
        let y = origin_y + (row as f32 + 0.5) * unit;
        for col in 0..N {
            let x = origin_x + (col as f32 + 0.5) * unit;
            pixels.extend_from_slice(&color(x, y, unit, colors));
            pixels.push(255);
        }
    }
    Bitmap::new_rgba8(N as u32, N as u32, pixels).map_err(super::err)
}
