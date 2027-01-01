//! What goes into the saved JPEG besides LightCraft's develop: the marks
//! (blur and pixelate strokes, pen strokes, words) painted over it, and the
//! camera's EXIF orientation turned into the pixels.

use std::path::Path;

use cosmic_text::{Attrs, Buffer, Color as TextColor, Family, FontSystem, Metrics, Shaping, Style, SwashCache, Weight, fontdb};
use image::{ImageDecoder, RgbImage, imageops};
use rust_glass::prelude::*;

use super::geometry::{Crop, Dim};
use super::marks::{Fx, FxKind, INKS, Label, Marks, Placement, light};

/// Rewrites a picture whose EXIF says it is stored turned, the pixels upright
/// (the developer reads the stored pixels only). True when it was rewritten.
pub fn upright(path: &Path) -> bool {
    let turned = || -> Option<image::DynamicImage> {
        let mut decoder = image::ImageReader::open(path).ok()?.with_guessed_format().ok()?.into_decoder().ok()?;
        let orientation = decoder.orientation().ok()?;
        if orientation == image::metadata::Orientation::NoTransforms {
            return None;
        }
        let mut img = image::DynamicImage::from_decoder(decoder).ok()?;
        img.apply_orientation(orientation);
        Some(img)
    };
    let Some(img) = turned() else { return false };
    write_jpeg(path, &img.to_rgb8(), 95)
}

fn write_jpeg(path: &Path, img: &RgbImage, quality: u8) -> bool {
    let tmp = path.with_extension("saving");
    let ok = std::fs::File::create(&tmp).is_ok_and(|f| {
        let mut w = std::io::BufWriter::new(f);
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut w, quality).encode_image(img).is_ok()
            && std::io::Write::flush(&mut w).is_ok()
    }) && std::fs::rename(&tmp, path).is_ok();
    if !ok {
        let _ = std::fs::remove_file(&tmp);
    }
    ok
}

/// Paints `marks` onto the developed JPEG at `path`.
pub fn marks(path: &Path, marks: &Marks, dim: Dim, angle: f32, crop: Crop) -> bool {
    if marks.is_empty() {
        return true;
    }
    let Ok(img) = image::open(path) else { return false };
    let mut img = img.to_rgb8();
    paint(&mut img, marks, dim, angle, crop);
    write_jpeg(path, &img, 92)
}

fn paint(img: &mut RgbImage, marks: &Marks, dim: Dim, angle: f32, crop: Crop) {
    let (w, h) = img.dimensions();
    let out = Rect::from_min_size(vec2(0.0, 0.0), vec2(w as f32, h as f32));
    let place = Placement { dim, angle, crop, out };
    let long = w.max(h) as f32;
    if let Some(fx) = Fx::build(&marks.smudges, dim) {
        let blurred = imageops::fast_blur(img, (long * 0.012).max(1.0));
        let block = (long / 48.0).max(2.0) as u32;
        let small = imageops::resize(img, (w / block).max(1), (h / block).max(1), imageops::FilterType::Triangle);
        let pixels = imageops::resize(&small, w, h, imageops::FilterType::Nearest);
        for (x, y, p) in img.enumerate_pixels_mut() {
            let q = place.back(vec2(x as f32 + 0.5, y as f32 + 0.5));
            match fx.at(q.x.clamp(0.0, 1.0), q.y.clamp(0.0, 1.0)) {
                FxKind::None => {}
                FxKind::Blur => *p = *blurred.get_pixel(x, y),
                FxKind::Pixelate => *p = *pixels.get_pixel(x, y),
            }
        }
    }
    for pen in &marks.pens {
        let pts: Vec<Vec2> = pen.pts.iter().map(|q| place.screen(*q)).collect();
        stroke(img, &smooth(&pts), (pen.width * place.long() * 0.5).max(0.5), INKS[pen.ink % INKS.len()]);
    }
    if !marks.labels.is_empty() {
        let mut fonts = fonts();
        let mut cache = SwashCache::new();
        for l in &marks.labels {
            label(img, &mut fonts, &mut cache, l, &place);
        }
    }
}

/// The points of the path the preview draws: quadratics through the middles.
fn smooth(pts: &[Vec2]) -> Vec<Vec2> {
    if pts.len() < 3 {
        return pts.to_vec();
    }
    let mut out = vec![pts[0]];
    let n = pts.len();
    let mut from = pts[0];
    for i in 0..n - 2 {
        let c = pts[i];
        let to = if i == n - 3 { pts[n - 1] } else { (pts[i] + pts[i + 1]) * 0.5 };
        let c = if i == n - 3 { pts[n - 2] } else { c };
        for k in 1..=8 {
            let t = k as f32 / 8.0;
            out.push(from * ((1.0 - t) * (1.0 - t)) + c * (2.0 * t * (1.0 - t)) + to * (t * t));
        }
        from = to;
    }
    out
}

fn blend(img: &mut RgbImage, x: i32, y: i32, c: Color, a: f32) {
    if x < 0 || y < 0 || x >= img.width() as i32 || y >= img.height() as i32 || a <= 0.0 {
        return;
    }
    let p = img.get_pixel_mut(x as u32, y as u32);
    for (i, v) in [c.r, c.g, c.b].into_iter().enumerate() {
        p.0[i] = (p.0[i] as f32 + (v * 255.0 - p.0[i] as f32) * a.min(1.0)).round() as u8;
    }
}

/// A round-capped stroke of radius `r`, each pixel covered once.
fn stroke(img: &mut RgbImage, pts: &[Vec2], r: f32, ink: Color) {
    let (w, h) = (img.width() as i32, img.height() as i32);
    let mut cover: std::collections::HashMap<(i32, i32), f32> = Default::default();
    let segments: Vec<(Vec2, Vec2)> = match pts {
        [a] => vec![(*a, *a)],
        _ => pts.windows(2).map(|s| (s[0], s[1])).collect(),
    };
    for (a, b) in segments {
        let x0 = ((a.x.min(b.x) - r - 1.0).floor() as i32).max(0);
        let x1 = ((a.x.max(b.x) + r + 1.0).ceil() as i32).min(w);
        let y0 = ((a.y.min(b.y) - r - 1.0).floor() as i32).max(0);
        let y1 = ((a.y.max(b.y) + r + 1.0).ceil() as i32).min(h);
        let d = b - a;
        let len2 = d.x * d.x + d.y * d.y;
        for y in y0..y1 {
            for x in x0..x1 {
                let p = vec2(x as f32 + 0.5, y as f32 + 0.5) - a;
                let t = if len2 > 0.0 { ((p.x * d.x + p.y * d.y) / len2).clamp(0.0, 1.0) } else { 0.0 };
                let v = (r + 0.5 - (p - d * t).length()).clamp(0.0, 1.0);
                if v > 0.0 {
                    let c = cover.entry((x, y)).or_insert(0.0);
                    *c = c.max(v);
                }
            }
        }
    }
    for ((x, y), a) in cover {
        blend(img, x, y, ink, a);
    }
}

fn fonts() -> FontSystem {
    let mut db = fontdb::Database::new();
    for bytes in [
        &include_bytes!("../../../assets/fonts/outfit.ttf")[..],
        &include_bytes!("../../../assets/fonts/dm_serif.ttf")[..],
        &include_bytes!("../../../assets/fonts/jakarta_italic.ttf")[..],
    ] {
        db.load_font_data(bytes.to_vec());
    }
    if cfg!(target_os = "android") {
        db.load_fonts_dir("/system/fonts");
    } else {
        db.load_system_fonts();
    }
    for f in super::fonts::files() {
        if let Ok(bytes) = std::fs::read(f) {
            db.load_font_data(bytes);
        }
    }
    FontSystem::new_with_locale_and_db("en-US".into(), db)
}

/// One label as the preview draws it: plain with a shadow, a tag, or outlined.
fn label(img: &mut RgbImage, fonts: &mut FontSystem, cache: &mut SwashCache, l: &Label, place: &Placement) {
    let size = l.size * place.long();
    if size < 1.0 || l.text.is_empty() {
        return;
    }
    let own = super::fonts::custom(l.font);
    let attrs = match l.font % 4 {
        _ if own.is_some() => Attrs::new().family(Family::Name(own.as_ref().map_or("", |c| c.0))).weight(Weight(700)),
        0 => Attrs::new().family(Family::Name("Outfit")).weight(Weight(700)),
        1 => Attrs::new().family(Family::Name("DM Serif Display")),
        2 => Attrs::new().family(Family::Monospace).weight(Weight(700)),
        _ => Attrs::new().family(Family::Name("Plus Jakarta Sans")).weight(Weight(700)).style(Style::Italic),
    };
    let mut buffer = Buffer::new(fonts, Metrics::new(size, size * 1.25));
    buffer.set_size(None, None);
    buffer.set_text(&l.text, &attrs, Shaping::Advanced, None);
    buffer.shape_until_scroll(fonts, false);
    let (mut tw, mut th) = (0.0f32, 0.0f32);
    for run in buffer.layout_runs() {
        tw = tw.max(run.line_w);
        th += run.line_height;
    }
    let mut dots = Vec::new();
    buffer.draw(fonts, cache, TextColor::rgb(255, 255, 255), |x, y, w, h, c| dots.push((x, y, w, h, c.a())));
    let center = place.screen(l.pos);
    if l.rotation.abs() <= 1e-3 {
        stamp(img, l, &dots, vec2(tw, th), size, center);
        return;
    }
    // Turned: drawn upright over black and over white, which together say what it
    // covers and in which colour, then laid on the picture turned about its middle.
    let reach = (vec2(tw, th) * 0.5 + Vec2::splat(0.5 * size)).length().ceil();
    let side = (reach * 2.0) as u32 + 1;
    let middle = Vec2::splat(reach);
    let mut black = RgbImage::from_pixel(side, side, image::Rgb([0; 3]));
    let mut white = RgbImage::from_pixel(side, side, image::Rgb([255; 3]));
    stamp(&mut black, l, &dots, vec2(tw, th), size, middle);
    stamp(&mut white, l, &dots, vec2(tw, th), size, middle);
    lay_turned(img, &black, &white, center, middle, l.rotation);
}

/// The layer drawn over black and white, onto `img`, turned `angle` radians clockwise.
fn lay_turned(img: &mut RgbImage, black: &RgbImage, white: &RgbImage, center: Vec2, middle: Vec2, angle: f32) {
    let (sin, cos) = angle.sin_cos();
    let reach = middle.x;
    let xs = (center.x - reach).floor().max(0.0) as u32..((center.x + reach).ceil().max(0.0) as u32).min(img.width());
    let ys = (center.y - reach).floor().max(0.0) as u32..((center.y + reach).ceil().max(0.0) as u32).min(img.height());
    for y in ys {
        for x in xs.clone() {
            let d = vec2(x as f32 + 0.5, y as f32 + 0.5) - center;
            let s = middle + vec2(d.x * cos + d.y * sin, d.y * cos - d.x * sin) - Vec2::splat(0.5);
            if s.x < 0.0 || s.y < 0.0 || s.x >= (black.width() - 1) as f32 || s.y >= (black.height() - 1) as f32 {
                continue;
            }
            let (x0, y0) = (s.x as u32, s.y as u32);
            let (fx, fy) = (s.x - x0 as f32, s.y - y0 as f32);
            let sample = |layer: &RgbImage, c: usize| {
                let at = |dx, dy| layer.get_pixel(x0 + dx, y0 + dy).0[c] as f32;
                let top = at(0, 0) * (1.0 - fx) + at(1, 0) * fx;
                let bottom = at(0, 1) * (1.0 - fx) + at(1, 1) * fx;
                top * (1.0 - fy) + bottom * fy
            };
            let px = img.get_pixel_mut(x, y);
            for c in 0..3 {
                let (b, w) = (sample(black, c), sample(white, c));
                px.0[c] = (b + px.0[c] as f32 * (w - b) / 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
}

/// The label upright with its middle at `center`.
fn stamp(img: &mut RgbImage, l: &Label, dots: &[(i32, i32, u32, u32, u8)], text: Vec2, size: f32, center: Vec2) {
    let (tw, th) = (text.x, text.y);
    let at = center - text * 0.5;
    let ink = INKS[l.ink % INKS.len()];
    let dark = Color::rgb(0.078, 0.078, 0.078);
    let put = |img: &mut RgbImage, off: Vec2, color: Color, alpha: f32| {
        let (ox, oy) = ((at.x + off.x).round() as i32, (at.y + off.y).round() as i32);
        for &(x, y, w, h, a) in dots {
            for yy in 0..h as i32 {
                for xx in 0..w as i32 {
                    blend(img, ox + x + xx, oy + y + yy, color, a as f32 / 255.0 * alpha);
                }
            }
        }
    };
    match l.style % 3 {
        0 => {
            let shadow = if light(ink) { Color::rgb(0.0, 0.0, 0.0) } else { Color::WHITE };
            put(img, vec2(0.0, 0.05 * size), shadow, 0.4);
            put(img, vec2(0.0, 0.0), ink, 1.0);
        }
        1 => {
            let pad = 0.34 * size;
            let half = vec2(tw * 0.5 + pad, th * 0.5 + pad * 0.6);
            let radius = 0.36 * size;
            for y in (center.y - half.y) as i32..=(center.y + half.y) as i32 {
                for x in (center.x - half.x) as i32..=(center.x + half.x) as i32 {
                    let qx = ((x as f32 + 0.5 - center.x).abs() - half.x + radius).max(0.0);
                    let qy = ((y as f32 + 0.5 - center.y).abs() - half.y + radius).max(0.0);
                    blend(img, x, y, ink, (radius + 0.5 - (qx * qx + qy * qy).sqrt()).clamp(0.0, 1.0));
                }
            }
            put(img, vec2(0.0, 0.0), if light(ink) { dark } else { Color::WHITE }, 1.0);
        }
        _ => {
            let edge = if light(ink) { dark } else { Color::WHITE };
            for k in 0..8 {
                let a = k as f32 * std::f32::consts::TAU / 8.0;
                put(img, vec2(a.cos(), a.sin()) * (0.07 * size), edge, 1.0);
            }
            put(img, vec2(0.0, 0.0), ink, 1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::marks::{Pen, Smudge, SmudgeKind};
    use super::*;

    #[test]
    fn marks_go_into_the_pixels() {
        let mut img = RgbImage::from_fn(96, 96, |x, _| image::Rgb([if x % 2 == 0 { 0 } else { 200 }; 3]));
        let mut m = Marks::default();
        m.pens.push(Pen { ink: 4, width: 0.1, pts: vec![vec2(0.1, 0.1), vec2(0.9, 0.1)] });
        m.smudges.push(Smudge { kind: SmudgeKind::Blur, width: 0.2, pts: vec![vec2(0.5, 0.5)] });
        m.labels.push(Label {
            text: "Hi".into(),
            pos: vec2(0.5, 0.8),
            size: 0.2,
            rotation: 0.0,
            ink: 2,
            style: 1,
            font: 0,
        });
        let before = img.clone();
        paint(&mut img, &m, Dim { w: 1.0, h: 1.0 }, 0.0, Crop::WHOLE);
        assert!(img.get_pixel(48, 10).0[0] > 200 && img.get_pixel(48, 10).0[1] < 150);
        assert!((60..140).contains(&img.get_pixel(48, 48).0[0]));
        assert_ne!(img.get_pixel(48, 77), before.get_pixel(48, 77));
        assert_eq!(img.get_pixel(5, 48), before.get_pixel(5, 48));
    }

    #[test]
    fn turned_words_stand_on_end_in_the_export() {
        let extent = |rotation: f32| {
            let mut img = RgbImage::from_pixel(200, 200, image::Rgb([128; 3]));
            let mut m = Marks::default();
            m.labels.push(Label { text: "wide words".into(), pos: vec2(0.5, 0.5), size: 0.1, rotation, ink: 2, style: 1, font: 0 });
            paint(&mut img, &m, Dim { w: 1.0, h: 1.0 }, 0.0, Crop::WHOLE);
            let changed: Vec<_> = img.enumerate_pixels().filter(|p| p.2.0 != [128; 3]).map(|p| (p.0, p.1)).collect();
            let span = |v: Vec<u32>| v.iter().max().unwrap_or(&0) - v.iter().min().unwrap_or(&0);
            (span(changed.iter().map(|p| p.0).collect()), span(changed.iter().map(|p| p.1).collect()))
        };
        let (upright, turned) = (extent(0.0), extent(std::f32::consts::FRAC_PI_2));
        assert!(upright.0 > upright.1 * 2);
        assert!(turned.1 > turned.0 * 2);
    }
}
