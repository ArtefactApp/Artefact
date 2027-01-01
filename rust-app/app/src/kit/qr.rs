//! QR codes: text into a grid of modules drawn as crisp rectangles, and a
//! picture of a code back into text. The encoder is the `qrcode` crate and the
//! reader is `rqrr`, both plain Rust (the Kotlin app uses ZXing for both).
//!
//! Drawing: the modules are merged into one rectangle per horizontal run, and
//! the module size is a whole number of device pixels, so the edges are sharp
//! at any density and no hairline shows between neighbours.

use qrcode::{Color as Module, EcLevel, QrCode};
use rqrr::PreparedImage;
use rust_glass::paint::Painter;
use rust_glass::prelude::*;

/// The most pixels a side of a picture keeps for reading, as Kotlin's
/// `QrImageDecoder` does: a bigger one is sampled down first.
const READ_SIDE: usize = 2048;

/// A code: `n` by `n` modules, row by row, `true` is dark.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Matrix {
    n: usize,
    dark: Vec<bool>,
    /// The dark modules as horizontal runs: row, first column, length.
    runs: Vec<(u16, u16, u16)>,
}

impl Matrix {
    /// The code for `text` at the lowest error correction (the Kotlin app's
    /// default), or `None` when it is empty or too long for a code.
    pub fn encode(text: &str) -> Option<Self> {
        if text.is_empty() {
            return None;
        }
        let code = QrCode::with_error_correction_level(text.as_bytes(), EcLevel::L).ok()?;
        let n = code.width();
        let dark: Vec<bool> = code.to_colors().into_iter().map(|c| c == Module::Dark).collect();
        Some(Self::from_modules(n, dark))
    }

    fn from_modules(n: usize, dark: Vec<bool>) -> Self {
        let mut runs = Vec::new();
        for row in 0..n {
            let mut col = 0;
            while col < n {
                if !dark[row * n + col] {
                    col += 1;
                    continue;
                }
                let first = col;
                while col < n && dark[row * n + col] {
                    col += 1;
                }
                runs.push((row as u16, first as u16, (col - first) as u16));
            }
        }
        Self { n, dark, runs }
    }

    /// Modules along a side.
    pub fn size(&self) -> usize {
        self.n
    }

    /// Whether the module at `col`, `row` is dark.
    pub fn is_dark(&self, col: usize, row: usize) -> bool {
        col < self.n && row < self.n && self.dark[row * self.n + col]
    }

    /// The module size, in points, that makes the code with `quiet` empty
    /// modules around it fit `side` points: a whole number of device pixels.
    pub fn module_for(&self, side: f32, quiet: usize, pixels_per_point: f32) -> f32 {
        let px = (side * pixels_per_point / (self.n + 2 * quiet) as f32).floor().max(1.0);
        px / pixels_per_point
    }

    /// Draws the code with its top left module at `origin`, each module
    /// `module` points wide. `alpha` gives how much of row `i` shows, 0 to 1
    /// (all of it for a plain code): rows can appear one after another.
    pub fn paint(
        &self,
        p: &mut Painter,
        origin: Vec2,
        module: f32,
        ink: Color,
        alpha: impl Fn(usize) -> f32,
    ) {
        let mut row_alpha = (usize::MAX, 0.0);
        for &(row, first, len) in &self.runs {
            let row = row as usize;
            if row_alpha.0 != row {
                row_alpha = (row, alpha(row).clamp(0.0, 1.0));
            }
            if row_alpha.1 < 0.01 {
                continue;
            }
            let min = origin + vec2(first as f32 * module, row as f32 * module);
            p.fill(Rect::from_min_size(min, vec2(len as f32 * module, module)), 0.0, ink.fade(row_alpha.1));
        }
    }

    /// The code as a greyscale picture: `scale` pixels a module, `quiet`
    /// light modules around it. For tests and the mock picture the scanner
    /// reads on a desktop.
    pub fn render(&self, scale: usize, quiet: usize) -> (usize, usize, Vec<u8>) {
        let side = (self.n + 2 * quiet) * scale;
        let mut luma = vec![255u8; side * side];
        for y in 0..side {
            for x in 0..side {
                let (col, row) = (x / scale, y / scale);
                if col >= quiet && row >= quiet && self.is_dark(col - quiet, row - quiet) {
                    luma[y * side + x] = 0;
                }
            }
        }
        (side, side, luma)
    }

    /// The code as a PNG, `scale` pixels a module with a quiet zone of four
    /// light modules: what Share and Save hand over.
    pub fn png(&self, scale: usize) -> Option<Vec<u8>> {
        use image::{ExtendedColorType, ImageEncoder, codecs::png::PngEncoder};
        let (w, h, luma) = self.render(scale, 4);
        let mut out = Vec::new();
        PngEncoder::new(&mut out).write_image(&luma, w as u32, h as u32, ExtendedColorType::L8).ok()?;
        Some(out)
    }
}

/// The text of the first QR code in a greyscale picture (`w` by `h`, one byte a
/// pixel), or `None`. A light code on a dark ground is read too, as Kotlin does
/// by trying the opposite polarity.
pub fn decode_luma(w: usize, h: usize, luma: &[u8]) -> Option<String> {
    if w == 0 || h == 0 || luma.len() < w * h {
        return None;
    }
    // Sampled down to what the reader needs.
    let step = w.max(h).div_ceil(READ_SIDE).max(1);
    let (sw, sh) = (w / step, h / step);
    for invert in [false, true] {
        let mut image = PreparedImage::prepare_from_greyscale(sw, sh, |x, y| {
            let v = luma[(y * step) * w + x * step];
            if invert { 255 - v } else { v }
        });
        for grid in image.detect_grids() {
            if let Ok((_, text)) = grid.decode() {
                return Some(text);
            }
        }
    }
    None
}

/// The text of the first QR code in a picture of RGBA pixels. This is what the
/// Android side calls with a picked image's pixels, and with each camera frame
/// once the camera is wired (see `screens/qr/scanner.rs`).
pub fn decode_rgba(w: usize, h: usize, rgba: &[u8]) -> Option<String> {
    if rgba.len() < w * h * 4 {
        return None;
    }
    let luma: Vec<u8> = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .take(w * h)
        .map(|p| ((p[0] as u32 * 77 + p[1] as u32 * 150 + p[2] as u32 * 29) >> 8) as u8)
        .collect();
    decode_luma(w, h, &luma)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_reads_back_as_what_it_was_made_from() {
        for text in
            ["https://artefact.app", "BEGIN:VCARD\r\nVERSION:3.0\r\nFN:Asha Rao\r\nEND:VCARD\r\n", "x"]
        {
            let m = Matrix::encode(text).expect("encodes");
            let (w, h, luma) = m.render(6, 4);
            assert_eq!(decode_luma(w, h, &luma).as_deref(), Some(text));
        }
    }

    #[test]
    fn the_png_is_the_code() {
        let m = Matrix::encode("https://artefact.app").expect("encodes");
        let bytes = m.png(8).expect("encodes a png");
        let img = image::load_from_memory(&bytes).expect("a png").to_luma8();
        let (w, h) = img.dimensions();
        assert_eq!(
            decode_luma(w as usize, h as usize, img.as_raw()).as_deref(),
            Some("https://artefact.app")
        );
    }

    #[test]
    fn a_light_code_on_a_dark_ground_reads_too() {
        let m = Matrix::encode("night mode").expect("encodes");
        let (w, h, luma) = m.render(6, 4);
        let inverted: Vec<u8> = luma.iter().map(|v| 255 - v).collect();
        assert_eq!(decode_luma(w, h, &inverted).as_deref(), Some("night mode"));
    }

    #[test]
    fn a_picture_without_a_code_reads_as_none() {
        assert_eq!(decode_luma(64, 64, &vec![200u8; 64 * 64]), None);
        assert!(Matrix::encode("").is_none());
    }

    #[test]
    fn runs_cover_exactly_the_dark_modules() {
        let m = Matrix::encode("runs").expect("encodes");
        let covered: usize = m.runs.iter().map(|r| r.2 as usize).sum();
        assert_eq!(covered, m.dark.iter().filter(|d| **d).count());
    }

    #[test]
    fn the_module_is_a_whole_number_of_device_pixels() {
        let m = Matrix::encode("https://artefact.app/profile/asha").expect("encodes");
        for ppp in [1.0, 2.0, 2.75, 3.0] {
            let module = m.module_for(232.0, 4, ppp);
            assert!(((module * ppp).round() - module * ppp).abs() < 1e-3);
            assert!(module * (m.size() + 8) as f32 <= 232.0 + 1e-3);
        }
    }
}
