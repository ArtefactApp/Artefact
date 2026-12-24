//! The picture of a code with its style: ink and paper, rounded modules, a
//! frame, a logo in the middle and a caption under it. The Kotlin app's
//! `QrArtwork.kt`, drawn on the CPU so the preview, the PNG, the PDF and the
//! batch all hold the same pixels.

use std::sync::{Arc, Mutex, OnceLock};

use cosmic_text::{Attrs, Buffer, Color as TextColor, Family, FontSystem, Metrics, Shaping, SwashCache, fontdb};
use qrcode::{Color as Module, EcLevel, QrCode};

use crate::kit::qr::decode_luma;

/// How the code looks. Colours are `0xRRGGBB`.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Style {
    pub ink: u32,
    pub paper: u32,
    pub rounded: bool,
    pub frame: bool,
    pub caption: String,
    /// The picture in the middle (not saved with a design).
    #[serde(skip)]
    pub logo: Option<Logo>,
    /// Where the logo's picture is kept, so a saved code or design wears it again.
    #[serde(default)]
    pub logo_path: Option<std::path::PathBuf>,
}

impl Style {
    /// Reads the logo from its kept picture, when it is not loaded yet.
    pub fn hydrate(&mut self) {
        if self.logo.is_none()
            && let Some(p) = &self.logo_path
            && let Ok(img) = image::open(p)
        {
            let rgba = img.to_rgba8();
            self.logo = Logo::new(rgba.width() as usize, rgba.height() as usize, rgba.as_raw());
        }
    }

    /// Sets the logo and keeps its picture in `dir` (nothing is kept without one).
    pub fn set_logo(&mut self, logo: Option<Logo>, dir: Option<&std::path::Path>) {
        self.logo_path = None;
        if let (Some(l), Some(dir)) = (&logo, dir) {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            l.rgba.hash(&mut h);
            let file = dir.join("qr-logos").join(format!("logo-{:016x}.png", h.finish()));
            let _ = std::fs::create_dir_all(dir.join("qr-logos"));
            if file.exists() || image::save_buffer(&file, &l.rgba, l.w as u32, l.h as u32, image::ColorType::Rgba8).is_ok() {
                self.logo_path = Some(file);
            }
        }
        self.logo = logo;
    }
}

impl Default for Style {
    fn default() -> Self {
        Self { ink: 0x17212B, paper: 0xFFFFFF, rounded: false, frame: false, caption: String::new(), logo: None, logo_path: None }
    }
}

/// A logo, at most 192 px on a side, as RGBA.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Logo {
    pub w: usize,
    pub h: usize,
    pub rgba: Arc<Vec<u8>>,
}

impl Logo {
    /// Takes a picture in, sampled down to 192 px on its longer side.
    pub fn new(w: usize, h: usize, rgba: &[u8]) -> Option<Logo> {
        if w == 0 || h == 0 || rgba.len() < w * h * 4 {
            return None;
        }
        let k = (w.max(h) as f32 / 192.0).max(1.0);
        let (nw, nh) = (((w as f32 / k) as usize).max(1), ((h as f32 / k) as usize).max(1));
        let mut out = Vec::with_capacity(nw * nh * 4);
        for y in 0..nh {
            for x in 0..nw {
                let (sx, sy) = (((x as f32 + 0.5) * k) as usize, ((y as f32 + 0.5) * k) as usize);
                let i = (sy.min(h - 1) * w + sx.min(w - 1)) * 4;
                out.extend_from_slice(&rgba[i..i + 4]);
            }
        }
        Some(Logo { w: nw, h: nh, rgba: Arc::new(out) })
    }
}

/// A finished picture.
#[derive(Clone, Debug)]
pub struct Art {
    pub w: usize,
    pub h: usize,
    pub rgba: Vec<u8>,
}

impl Art {
    /// RGB bytes, no alpha.
    pub fn rgb(&self) -> Vec<u8> {
        self.rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect()
    }

    /// As a PNG.
    pub fn png(&self) -> Option<Vec<u8>> {
        use image::{ExtendedColorType, ImageEncoder, codecs::png::PngEncoder};
        let mut out = Vec::new();
        PngEncoder::new(&mut out)
            .write_image(&self.rgb(), self.w as u32, self.h as u32, ExtendedColorType::Rgb8)
            .ok()?;
        Some(out)
    }

    /// Whether a reader gets `expected` back from this picture.
    pub fn reads_as(&self, expected: &str) -> bool {
        let luma: Vec<u8> = self
            .rgba
            .chunks_exact(4)
            .map(|p| ((p[0] as u32 * 299 + p[1] as u32 * 587 + p[2] as u32 * 114) / 1000) as u8)
            .collect();
        decode_luma(self.w, self.h, &luma).as_deref() == Some(expected)
    }
}

fn channel(c: u32, shift: u32) -> f32 {
    ((c >> shift) & 0xFF) as f32 / 255.0
}

fn linear(v: f32) -> f32 {
    if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

/// WCAG relative luminance.
pub fn luminance(c: u32) -> f32 {
    0.2126 * linear(channel(c, 16)) + 0.7152 * linear(channel(c, 8)) + 0.0722 * linear(channel(c, 0))
}

/// The contrast ratio of two colours, 1 to 21.
pub fn contrast(a: u32, b: u32) -> f32 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// Whether ink on paper is allowed: darker than the paper and a contrast of 4.5.
pub fn legible(ink: u32, paper: u32) -> bool {
    luminance(ink) < luminance(paper) && contrast(ink, paper) >= 4.5
}

/// `RRGGBB` (a leading `#` allowed) as a colour.
pub fn parse_hex(s: &str) -> Option<u32> {
    let s = s.strip_prefix('#').unwrap_or(s);
    if s.len() == 6 { u32::from_str_radix(s, 16).ok() } else { None }
}

/// The code for `text` at the highest error correction: its modules and side.
fn modules(text: &str) -> Option<(usize, Vec<bool>)> {
    let code = QrCode::with_error_correction_level(text.as_bytes(), EcLevel::H).ok()?;
    Some((code.width(), code.to_colors().into_iter().map(|c| c == Module::Dark).collect()))
}

/// The picture of `text` in `style`, `size` px wide (a caption adds to the
/// height). `None` when the text does not fit a code, the colours are not
/// legible or the code would be too small to draw.
pub fn artwork(text: &str, style: &Style, size: usize) -> Option<Art> {
    if !legible(style.ink, style.paper) {
        return None;
    }
    let (n, dark) = modules(text)?;
    let cell = size / (n + if style.frame { 12 } else { 8 });
    if cell < 2 {
        return None;
    }
    let offset = (size - n * cell) / 2;
    let caption = if style.caption.trim().is_empty() { 0 } else { size / 9 };
    let (w, h) = (size, size + caption);
    let paper = rgb(style.paper);
    let ink = rgb(style.ink);
    let mut px = Canvas { w, h, rgba: paper.iter().cloned().cycle().take(w * h * 4).collect() };
    for y in 0..n {
        for x in 0..n {
            if !dark[y * n + x] {
                continue;
            }
            let finder = (x < 8 && y < 8) || (x >= n - 8 && y < 8) || (x < 8 && y >= n - 8);
            let r = if style.rounded && !finder { cell as f32 * 0.22 } else { 0.0 };
            px.round_rect((offset + x * cell) as f32, (offset + y * cell) as f32, cell as f32, cell as f32, r, ink);
        }
    }
    if let Some(logo) = &style.logo {
        let scale = (n * cell) as f32 * 0.15 / logo.w.max(logo.h) as f32;
        let (lw, lh) = (logo.w as f32 * scale, logo.h as f32 * scale);
        let c = size as f32 / 2.0;
        let (x0, y0) = (c - lw / 2.0, c - lh / 2.0);
        px.round_rect(x0, y0, lw, lh, 0.0, paper);
        px.logo(logo, x0, y0, lw, lh);
    }
    if caption > 0 {
        px.caption(&style.caption, size, caption, ink);
    }
    if style.frame {
        let (c, t) = (cell as f32, cell as f32 / 2.0);
        let (l, top, r, b) = (c, c, (size - cell) as f32, (h - cell) as f32);
        for (x, y, rw, rh) in [
            (l - t / 2.0, top - t / 2.0, r - l + t, t),
            (l - t / 2.0, b - t / 2.0, r - l + t, t),
            (l - t / 2.0, top - t / 2.0, t, b - top + t),
            (r - t / 2.0, top - t / 2.0, t, b - top + t),
        ] {
            px.round_rect(x, y, rw, rh, 0.0, ink);
        }
    }
    Some(Art { w, h, rgba: px.rgba })
}

fn rgb(c: u32) -> [u8; 4] {
    [(c >> 16) as u8, (c >> 8) as u8, c as u8, 255]
}

struct Canvas {
    w: usize,
    h: usize,
    rgba: Vec<u8>,
}

impl Canvas {
    fn blend(&mut self, x: i32, y: i32, c: [u8; 4], cover: f32) {
        if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h || cover <= 0.0 {
            return;
        }
        let i = (y as usize * self.w + x as usize) * 4;
        let a = cover.min(1.0) * c[3] as f32 / 255.0;
        for k in 0..3 {
            self.rgba[i + k] = (self.rgba[i + k] as f32 * (1.0 - a) + c[k] as f32 * a).round() as u8;
        }
    }

    /// A rectangle with corners of radius `r`, edges blended by coverage.
    fn round_rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: [u8; 4]) {
        let (x0, y0, x1, y1) = (x.floor() as i32, y.floor() as i32, (x + w).ceil() as i32, (y + h).ceil() as i32);
        for py in y0..y1 {
            for px in x0..x1 {
                let (cx, cy) = (px as f32 + 0.5, py as f32 + 0.5);
                // Coverage in x and y from the edges, then the corner cut.
                let ex = (cx + 0.5).min(x + w) - (cx - 0.5).max(x);
                let ey = (cy + 0.5).min(y + h) - (cy - 0.5).max(y);
                let mut cover = ex.clamp(0.0, 1.0) * ey.clamp(0.0, 1.0);
                if r > 0.0 {
                    let dx = (x + r - cx).max(cx - (x + w - r)).max(0.0);
                    let dy = (y + r - cy).max(cy - (y + h - r)).max(0.0);
                    if dx > 0.0 && dy > 0.0 {
                        cover *= (r - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0);
                    }
                }
                self.blend(px, py, c, cover);
            }
        }
    }

    fn logo(&mut self, logo: &Logo, x: f32, y: f32, w: f32, h: f32) {
        let (x0, y0, x1, y1) = (x.round() as i32, y.round() as i32, (x + w).round() as i32, (y + h).round() as i32);
        for py in y0..y1 {
            for px in x0..x1 {
                let u = ((px - x0) as f32 + 0.5) / (x1 - x0).max(1) as f32 * logo.w as f32 - 0.5;
                let v = ((py - y0) as f32 + 0.5) / (y1 - y0).max(1) as f32 * logo.h as f32 - 0.5;
                let (ix, iy) = (u.floor(), v.floor());
                let (fx, fy) = (u - ix, v - iy);
                let at = |sx: f32, sy: f32| {
                    let i = ((sy.max(0.0) as usize).min(logo.h - 1) * logo.w + (sx.max(0.0) as usize).min(logo.w - 1)) * 4;
                    [logo.rgba[i], logo.rgba[i + 1], logo.rgba[i + 2], logo.rgba[i + 3]].map(|v| v as f32)
                };
                let (a, b, c, d) = (at(ix, iy), at(ix + 1.0, iy), at(ix, iy + 1.0), at(ix + 1.0, iy + 1.0));
                let mix = |k: usize| {
                    (a[k] * (1.0 - fx) + b[k] * fx) * (1.0 - fy) + (c[k] * (1.0 - fx) + d[k] * fx) * fy
                };
                self.blend(px, py, [mix(0) as u8, mix(1) as u8, mix(2) as u8, mix(3) as u8], 1.0);
            }
        }
    }

    /// The caption centred in the strip under the code, shrunk to fit 90%.
    fn caption(&mut self, text: &str, size: usize, strip: usize, ink: [u8; 4]) {
        let fonts = fonts();
        let mut guard = fonts.lock().unwrap_or_else(|e| e.into_inner());
        let (fs, cache) = &mut *guard;
        let mut px = strip as f32 * 0.53;
        let mut buffer = Buffer::new(fs, Metrics::new(px, px * 1.25));
        let attrs = Attrs::new().family(Family::Name("Outfit"));
        let shape = |fs: &mut FontSystem, buffer: &mut Buffer, px: f32| {
            buffer.set_metrics(Metrics::new(px, px * 1.25));
            buffer.set_size(None, None);
            buffer.set_text(text, &attrs, Shaping::Advanced, None);
            buffer.shape_until_scroll(fs, false);
            buffer.layout_runs().next().map(|r| (r.line_w, r.line_y)).unwrap_or((0.0, px))
        };
        let (mut width, mut line_y) = shape(fs, &mut buffer, px);
        let limit = size as f32 * 0.9;
        if width > limit {
            px *= limit / width;
            (width, line_y) = shape(fs, &mut buffer, px);
        }
        let left = (size as f32 - width) / 2.0;
        let top = size as f32 + strip as f32 * 0.61 - line_y;
        let mut dots = Vec::new();
        buffer.draw(fs, cache, TextColor::rgb(ink[0], ink[1], ink[2]), |x, y, w, h, c| dots.push((x, y, w, h, c.a())));
        for (x, y, w, h, a) in dots {
            for yy in 0..h as i32 {
                for xx in 0..w as i32 {
                    self.blend(left.round() as i32 + x + xx, top.round() as i32 + y + yy, ink, a as f32 / 255.0);
                }
            }
        }
    }
}

type Fonts = Mutex<(FontSystem, SwashCache)>;

/// The interface face, alone (no system fonts to scan).
fn fonts() -> &'static Fonts {
    static FONTS: OnceLock<Fonts> = OnceLock::new();
    FONTS.get_or_init(|| {
        let mut db = fontdb::Database::new();
        db.load_font_data(include_bytes!("../../../assets/fonts/outfit.ttf").to_vec());
        Mutex::new((FontSystem::new_with_locale_and_db("en-US".into(), db), SwashCache::new()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_style_reads_back() {
        let text = "https://artefact.app/hello";
        let logo = Logo::new(2, 2, &[255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 0, 255]);
        for (rounded, frame, caption, logo) in [
            (false, false, "", None),
            (true, false, "", None),
            (true, true, "Studio door", None),
            (false, false, "", logo.clone()),
            (true, true, "A long caption for the code that needs shrinking to fit the width", logo),
        ] {
            let style = Style { rounded, frame, caption: caption.into(), logo, ..Style::default() };
            let art = artwork(text, &style, 768).expect("artwork");
            assert!(art.reads_as(text), "style {style:?} must read");
            assert_eq!(art.h > art.w, !style.caption.is_empty());
        }
    }

    #[test]
    fn dull_colours_are_refused() {
        let style = Style { ink: 0xAAAAAA, ..Style::default() };
        assert!(artwork("x", &style, 512).is_none());
        assert!(legible(0x17477C, 0xFFFFFF) && !legible(0xFFFFFF, 0x17477C));
        assert_eq!(parse_hex("#17477C"), Some(0x17477C));
        assert_eq!(parse_hex("17477"), None);
    }
}
