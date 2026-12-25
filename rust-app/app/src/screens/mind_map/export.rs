//! Save as image, PDF and OPML (Kotlin `writeMind`). The canvas is drawn into
//! pixels here, from the same layout the screen shows: branches and boxes with
//! zeno, words with cosmic-text. The PDF is one page of the map's own size,
//! on white, holding that picture.

use std::sync::{Mutex, OnceLock};

use cosmic_text::{
    Align, Attrs, Buffer, Color as TextColor, Family, FontSystem, Metrics, Shaping, Style, SwashCache,
    Weight as FontWeight, fontdb,
};
use rust_glass::prelude::*;
use zeno::{Command, Mask, PathBuilder, Stroke};

use super::draw::branch_of;
use super::layout::{BADGE_RADIUS, Layout};
use crate::mock::MindMap;

/// The most pixels on the long side of a picture.
pub const MOST_PIXELS: f32 = 4096.0;
/// The room round the map, in points.
const PAD: f32 = 36.0;

pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    /// The page size in points.
    pub page: (f32, f32),
}

impl Picture {
    fn blend(&mut self, x: i32, y: i32, c: Color, a: f32) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 || a <= 0.0 {
            return;
        }
        let i = (y as usize * self.width as usize + x as usize) * 4;
        let a = a.min(1.0);
        for (k, v) in [c.r, c.g, c.b].into_iter().enumerate() {
            let under = self.rgba[i + k] as f32;
            self.rgba[i + k] = (under + (v.clamp(0.0, 1.0) * 255.0 - under) * a).round() as u8;
        }
    }

    fn mask(&mut self, path: &[Command], stroke: Option<f32>, color: Color) {
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        for c in path {
            let pts: &[zeno::Vector] = match c {
                Command::MoveTo(a) | Command::LineTo(a) => &[*a],
                Command::QuadTo(a, b) => &[*a, *b],
                Command::CurveTo(a, b, c) => &[*a, *b, *c],
                Command::Close => &[],
            };
            for p in pts {
                lo = [lo[0].min(p.x), lo[1].min(p.y)];
                hi = [hi[0].max(p.x), hi[1].max(p.y)];
            }
        }
        if lo[0] > hi[0] {
            return;
        }
        let grow = stroke.unwrap_or(0.0) + 2.0;
        let x0 = (lo[0] - grow).floor().max(0.0);
        let y0 = (lo[1] - grow).floor().max(0.0);
        let x1 = (hi[0] + grow).ceil().min(self.width as f32);
        let y1 = (hi[1] + grow).ceil().min(self.height as f32);
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let (w, h) = ((x1 - x0) as u32, (y1 - y0) as u32);
        let mut buf = vec![0u8; (w * h) as usize];
        let mut mask = Mask::new(path);
        mask.size(w, h).transform(Some(zeno::Transform::translation(-x0, -y0)));
        if let Some(width) = stroke {
            mask.style(Stroke::new(width));
        }
        mask.render_into(&mut buf, None);
        for y in 0..h {
            for x in 0..w {
                let a = buf[(y * w + x) as usize] as f32 / 255.0;
                self.blend(x0 as i32 + x as i32, y0 as i32 + y as i32, color, a * color.a);
            }
        }
    }

    fn round_rect(&mut self, r: Rect, radius: f32, stroke: Option<f32>, color: Color) {
        let mut path: Vec<Command> = Vec::new();
        let radius = radius.min(r.height() * 0.5).min(r.width() * 0.5);
        path.add_round_rect([r.min.x, r.min.y], r.width(), r.height(), radius, radius);
        self.mask(&path, stroke, color);
    }
}

/// The map as a picture, `dark` or on white, at most `scale` pixels a point
/// and never longer than [`MOST_PIXELS`].
pub fn picture(map: &MindMap, layout: &Layout, scale: f32, dark: bool) -> Picture {
    let bounds = layout.bounds.expand(PAD);
    let long = bounds.width().max(bounds.height()).max(1.0);
    let k = scale.min(MOST_PIXELS / long);
    let width = ((bounds.width() * k).floor() as u32).clamp(1, MOST_PIXELS as u32);
    let height = ((bounds.height() * k).floor() as u32).clamp(1, MOST_PIXELS as u32);
    let (paper, ink) = if dark {
        (Color::gray(0.07), Color::gray(0.96))
    } else {
        (Color::WHITE, Color::hex(0x1C2433))
    };
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for _ in 0..width * height {
        rgba.extend([(paper.r * 255.0) as u8, (paper.g * 255.0) as u8, (paper.b * 255.0) as u8, 255]);
    }
    let mut out = Picture { width, height, rgba, page: (bounds.width(), bounds.height()) };
    let at = |v: Vec2| (v - bounds.min) * k;

    for &i in &layout.order {
        let Some(b) = branch_of(layout, i) else { continue };
        let point = |t: f32| {
            let u = 1.0 - t;
            b.from * (u * u * u) + b.c1 * (3.0 * u * u * t) + b.c2 * (3.0 * u * t * t) + b.to * (t * t * t)
        };
        let colour = layout.nodes[i].colour;
        // Short round-ended pieces that thin out make the tapered ribbon.
        const STEPS: usize = 32;
        for s in 0..STEPS {
            let (t0, t1) = (s as f32 / STEPS as f32, (s + 1) as f32 / STEPS as f32);
            let (a, z) = (at(point(t0)), at(point(t1)));
            let w = (b.w0 + (b.w1 - b.w0) * (t0 + t1) * 0.5) * k;
            let mut path: Vec<Command> = Vec::new();
            path.move_to([a.x, a.y]).line_to([z.x, z.y]);
            out.mask(&path, Some(w), colour);
            let mut dot: Vec<Command> = Vec::new();
            dot.add_circle([z.x, z.y], w * 0.5);
            out.mask(&dot, None, colour);
        }
    }

    let fonts = fonts();
    let mut guard = fonts.lock().unwrap_or_else(|e| e.into_inner());
    let (fs, cache) = &mut *guard;
    for &i in &layout.order {
        let node = &layout.nodes[i];
        let r = Rect { min: at(node.rect.min), max: at(node.rect.max) };
        let radius = node.radius * k;
        let tone = match node.depth {
            0 => {
                out.round_rect(r, radius, None, ink);
                paper
            }
            1 => {
                out.round_rect(r, radius, None, node.colour);
                if node.colour.luma() > 0.62 { Color::gray(0.1) } else { Color::WHITE }
            }
            _ => {
                out.round_rect(r, radius, None, ink.alpha(0.05));
                out.round_rect(r, radius, Some((1.6 * k).max(1.0)), node.colour.alpha(0.85));
                ink
            }
        };
        let Some(text) = node.text.as_ref().filter(|_| !node.blank) else { continue };
        let e = &node.look;
        let mut colour = e.ink.map_or(tone, Color::hex);
        let origin = r.center() - text.size * (0.5 * k);
        if let Some(mark) = e.mark
        {
            for l in &node.lines {
                let a = origin + vec2(l[0] - 2.0, l[2] + l[3] * 0.08) * k;
                let z = origin + vec2(l[1] + 2.0, l[2] + l[3] * 0.94) * k;
                out.round_rect(Rect { min: a, max: z }, 3.0 * k, None, Color::hex(mark));
            }
            if e.ink.is_none() {
                colour = Color::gray(0.1);
            }
        }
        let words = map.nodes[i].text.as_str();
        let px = text.font_size * k;
        let mut attrs = Attrs::new().family(Family::Name("Outfit")).weight(FontWeight(match e.bold {
            Some(true) => 800,
            Some(false) => 400,
            None => [700, 600, 500][node.depth.min(2) as usize],
        }));
        if e.italic {
            attrs = attrs.style(Style::Italic);
        }
        // Wrapped to the box, with a little slack for the other shaper.
        let room = (text.size.x * k + 0.5 * px).min(r.width() - 4.0 * k).max(px);
        let mut buffer = Buffer::new(fs, Metrics::new(px, text.caret(0).2 * k));
        buffer.set_size(Some(room), None);
        let align = match (e.align, layout.rtl) {
            (0, _) => Align::Center,
            (-1, false) | (1, true) => Align::Left,
            _ => Align::Right,
        };
        buffer.set_text(words, &attrs, Shaping::Advanced, Some(align));
        buffer.shape_until_scroll(fs, false);
        let left = r.center().x - room * 0.5;
        let byte = |v: f32| (v * 255.0) as u8;
        let mut dots = Vec::new();
        buffer.draw(fs, cache, TextColor::rgb(byte(colour.r), byte(colour.g), byte(colour.b)), |x, y, w, h, c| {
            dots.push((x, y, w, h, c.a()))
        });
        for (x, y, w, h, a) in dots {
            for yy in 0..h as i32 {
                for xx in 0..w as i32 {
                    let px = left.round() as i32 + x + xx;
                    let py = origin.y.round() as i32 + y + yy;
                    out.blend(px, py, colour, a as f32 / 255.0 * colour.a);
                }
            }
        }
        {
            let thick = (text.font_size * 0.07).max(1.0) * k;
            for l in &node.lines {
                for (on, y) in [(e.underline, 0.90), (e.strike, 0.55)] {
                    if on {
                        let a = origin + vec2(l[0], l[2] + l[3] * y) * k;
                        let z = origin + vec2(l[1], l[2] + l[3] * y) * k;
                        let mut path: Vec<Command> = Vec::new();
                        path.move_to([a.x, a.y]).line_to([z.x, z.y]);
                        out.mask(&path, Some(thick), colour);
                    }
                }
            }
        }
        if node.folded {
            let p = node.rect;
            let x = if node.side < 0 { p.min.x } else { p.max.x };
            let c = at(vec2(x, p.center().y));
            let mut disc: Vec<Command> = Vec::new();
            disc.add_circle([c.x, c.y], BADGE_RADIUS * k);
            out.mask(&disc, None, node.colour);
        }
    }
    out
}

/// The interface face first, then the system's, for other scripts.
fn fonts() -> &'static Mutex<(FontSystem, SwashCache)> {
    static FONTS: OnceLock<Mutex<(FontSystem, SwashCache)>> = OnceLock::new();
    FONTS.get_or_init(|| {
        let mut db = fontdb::Database::new();
        db.load_font_data(include_bytes!("../../../assets/fonts/outfit.ttf").to_vec());
        if cfg!(target_os = "android") {
            db.load_fonts_dir("/system/fonts");
        } else {
            db.load_system_fonts();
        }
        Mutex::new((FontSystem::new_with_locale_and_db("en-US".into(), db), SwashCache::new()))
    })
}

pub fn png(p: &Picture) -> Option<Vec<u8>> {
    let img = image::RgbaImage::from_raw(p.width, p.height, p.rgba.clone())?;
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(out.into_inner())
}

/// A PDF of one page, `p.page` points large, filled by the picture.
pub fn pdf(p: &Picture) -> Option<Vec<u8>> {
    let rgba = image::RgbaImage::from_raw(p.width, p.height, p.rgba.clone())?;
    let rgb = image::DynamicImage::ImageRgba8(rgba).to_rgb8();
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 92).encode_image(&rgb).ok()?;
    let (w, h) = (p.page.0.round().max(1.0), p.page.1.round().max(1.0));
    let content = format!("q {w} 0 0 {h} 0 0 cm /Im0 Do Q");
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    let mut object = |out: &mut Vec<u8>, body: &[u8]| {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n", offsets.len()).bytes());
        out.extend(body);
        out.extend(b"\nendobj\n");
    };
    object(&mut out, b"<< /Type /Catalog /Pages 2 0 R >>");
    object(&mut out, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
    object(
        &mut out,
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {h}] /Resources << /XObject << /Im0 5 0 R >> >> /Contents 4 0 R >>").as_bytes(),
    );
    object(&mut out, format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()).as_bytes());
    let mut image = format!(
        "<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
        p.width,
        p.height,
        jpeg.len()
    )
    .into_bytes();
    image.extend(&jpeg);
    image.extend(b"\nendstream");
    object(&mut out, &image);
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1).bytes());
    for o in &offsets {
        out.extend(format!("{o:010} 00000 n \n").bytes());
    }
    out.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", offsets.len() + 1).bytes());
    Some(out)
}
