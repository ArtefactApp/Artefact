//! The mock "LightCraft": develops the mock picture on the CPU into RGBA at a
//! preview size, the way the engine's `PhotoEditor.render` does: orientation
//! (quarter turns and mirror), straighten, crop, then light, colour and
//! detail, with the blur and pixelate strokes of the marks on top. The picture
//! itself is a small procedural scene (sky, sun, hills, a house) so that every
//! control shows what it does. Nothing here is stored: a [`Look`] gives the
//! same pixels every time.

use std::hash::{Hash, Hasher};

use rust_glass::prelude::*;

use super::geometry::{Crop, Dim, rotate};
use super::marks::{Fx, FxKind};

/// The adjustments, in the order of the tab strip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Adj {
    Exposure,
    Contrast,
    Highlights,
    Shadows,
    Whites,
    Blacks,
    Vibrance,
    Saturation,
    Clarity,
    Sharpen,
    Vignette,
    Texture,
}

pub const ADJ: [Adj; 12] = [
    Adj::Exposure,
    Adj::Contrast,
    Adj::Highlights,
    Adj::Shadows,
    Adj::Whites,
    Adj::Blacks,
    Adj::Vibrance,
    Adj::Saturation,
    Adj::Clarity,
    Adj::Sharpen,
    Adj::Vignette,
    Adj::Texture,
];

impl Adj {
    pub fn label(self) -> &'static str {
        match self {
            Adj::Exposure => crate::i18n::tr("photo_exposure"),
            Adj::Contrast => crate::i18n::tr("photo_contrast"),
            Adj::Highlights => crate::i18n::tr("desk_highlights"),
            Adj::Shadows => crate::i18n::tr("photo_shadows"),
            Adj::Whites => crate::i18n::tr("photo_whites"),
            Adj::Blacks => crate::i18n::tr("photo_blacks"),
            Adj::Vibrance => crate::i18n::tr("photo_vibrance"),
            Adj::Saturation => crate::i18n::tr("photo_saturation"),
            Adj::Clarity => crate::i18n::tr("photo_clarity"),
            Adj::Sharpen => crate::i18n::tr("photo_sharpen"),
            Adj::Vignette => crate::i18n::tr("photo_vignette"),
            Adj::Texture => crate::i18n::tr("photo_texture"),
        }
    }

    /// The label under its tab, which is short.
    pub fn tab(self) -> &'static str {
        match self {
            Adj::Texture => crate::i18n::tr("rs_texture"),
            other => other.label(),
        }
    }

    pub fn range(self) -> (f32, f32) {
        match self {
            Adj::Exposure => (-3.0, 3.0),
            Adj::Sharpen => (0.0, 150.0),
            _ => (-100.0, 100.0),
        }
    }

    /// The text of the readout: `0`, or a sign and the size.
    pub fn shown(self, v: f32) -> String {
        let (decimals, near) = if self == Adj::Exposure { (2, 0.005) } else { (0, 0.5) };
        if v.abs() < near {
            return "0".into();
        }
        let sign = if v < 0.0 { '\u{2212}' } else { '+' };
        if self == Adj::Sharpen {
            return format!("{}", v.round() as i32);
        }
        format!("{sign}{:.*}", decimals, v.abs())
    }
}

/// Everything that decides the pixels.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub adj: [f32; 12],
    pub turns: u8,
    pub mirror: bool,
    /// Straighten, in degrees.
    pub angle: f32,
    pub crop: Crop,
    pub seed: u32,
}

impl Look {
    /// A key that changes with any of it.
    pub fn key(&self, extra: u64) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for a in self.adj {
            a.to_bits().hash(&mut h);
        }
        self.turns.hash(&mut h);
        self.mirror.hash(&mut h);
        self.angle.to_bits().hash(&mut h);
        for c in [self.crop.x0, self.crop.y0, self.crop.x1, self.crop.y1] {
            c.to_bits().hash(&mut h);
        }
        self.seed.hash(&mut h);
        extra.hash(&mut h);
        h.finish()
    }

    /// The picture's own size, 4 to 3.
    pub fn source_dim() -> Dim {
        Dim::of_ratio(4.0 / 3.0)
    }

    /// The size after the quarter turns.
    pub fn dim(&self) -> Dim {
        if self.turns % 2 == 1 { Self::source_dim().turned() } else { Self::source_dim() }
    }
}

type Rgb = [f32; 3];

fn hsv(h: f32, s: f32, v: f32) -> Rgb {
    let c = Color::from_hsv(h.rem_euclid(1.0), s, v);
    [c.r, c.g, c.b]
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The mock picture at (`u`, `v`), 0 to 1 of the source.
pub fn scene(seed: u32, u: f32, v: f32) -> Rgb {
    let hue = (seed as f32 * 0.137).fract();
    let top = hsv(hue, 0.42, 0.97);
    let bottom = hsv(hue + 0.14, 0.6, 0.86);
    let mut c = mix(top, bottom, (0.7 * u + 1.0 * v).clamp(0.0, 1.7) / 1.7);
    // The sun, with a soft glow.
    let (sx, sy) = (0.74, 0.3);
    let d = ((u - sx).powi(2) + ((v - sy) * 0.75).powi(2)).sqrt();
    c = mix(c, [1.0, 0.95, 0.75], 0.35 * (1.0 - smooth(0.0, 0.3, d)));
    c = mix(c, [1.0, 0.98, 0.9], 1.0 - smooth(0.085, 0.1, d));
    // Hills, far and near.
    let far = 0.6 + 0.05 * (u * 5.0 + seed as f32).sin();
    let near = 0.74 + 0.05 * (u * 7.0 + 1.0 + seed as f32 * 0.5).sin();
    c = mix(c, hsv(hue + 0.45, 0.35, 0.62), smooth(far - 0.004, far + 0.004, v));
    c = mix(c, hsv(hue + 0.5, 0.5, 0.42), smooth(near - 0.004, near + 0.004, v));
    // A house on the far hill.
    let (hx0, hx1, hy0, hy1) = (0.16, 0.34, 0.5, 0.66);
    if u > hx0 && u < hx1 && v > hy0 && v < hy1 {
        c = hsv(hue + 0.08, 0.2, 0.96);
        if u > 0.2 && u < 0.24 && v > 0.56 && v < 0.62 {
            c = [0.25, 0.3, 0.4];
        }
    } else if v < hy0 && v > hy0 - 0.1 && (u - 0.25).abs() < (v - (hy0 - 0.1)) * 0.95 {
        c = hsv(hue + 0.02, 0.6, 0.72);
    }
    // A stripe of fence for fine detail.
    if v > 0.82 && v < 0.9 && ((u * 40.0).fract() < 0.18) {
        c = mix(c, [0.96, 0.95, 0.9], 0.85);
    }
    c
}

fn luma(c: Rgb) -> f32 {
    0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]
}

/// Applies the adjustments to one colour. `detail` is the colour minus its
/// surroundings, for the controls that work on detail.
fn adjust(mut c: Rgb, adj: &[f32; 12], detail: Rgb, edge: f32) -> Rgb {
    let a = |i: usize| adj[i];
    // Light.
    let gain = 2f32.powf(a(0));
    for ch in &mut c {
        *ch *= gain;
    }
    let k = 1.0 + a(1) / 100.0 * 0.9;
    for ch in &mut c {
        *ch = (*ch - 0.5) * k + 0.5;
    }
    let l = luma(c).clamp(0.0, 1.0);
    let lift = a(2) / 100.0 * 0.3 * smooth(0.45, 1.0, l)
        + a(3) / 100.0 * 0.3 * (1.0 - smooth(0.0, 0.55, l))
        + a(4) / 100.0 * 0.22 * smooth(0.75, 1.0, l)
        + a(5) / 100.0 * 0.22 * (1.0 - smooth(0.0, 0.25, l));
    for ch in &mut c {
        *ch += lift;
    }
    // Colour.
    let l = luma(c);
    let sat = luma_sat(c);
    let s = 1.0 + a(7) / 100.0 + a(6) / 100.0 * (1.0 - sat.clamp(0.0, 1.0)) * 0.9;
    for ch in &mut c {
        *ch = l + (*ch - l) * s;
    }
    // Detail: clarity, sharpen, soften or texture.
    let amount = a(8) / 100.0 * 1.2 + a(9) / 150.0 * 1.6 + a(11) / 100.0 * 1.3;
    for i in 0..3 {
        c[i] += detail[i] * amount;
    }
    // Vignette: dark or light edges.
    let vg = a(10) / 100.0;
    for ch in &mut c {
        *ch = if vg < 0.0 { *ch * (1.0 + vg * 0.85 * edge) } else { *ch + (1.0 - *ch) * vg * 0.55 * edge };
    }
    c
}

fn luma_sat(c: Rgb) -> f32 {
    let mx = c[0].max(c[1]).max(c[2]);
    let mn = c[0].min(c[1]).min(c[2]);
    if mx <= 1e-4 { 0.0 } else { (mx - mn) / mx }
}

/// A developed picture: RGBA pixels and their size.
pub struct Developed {
    pub rgba: Vec<u8>,
    pub w: u32,
    pub h: u32,
}

/// Develops `look` with its longest side `long` pixels. `fx` holds the blur
/// and pixelate strokes (or nothing). Pixels the straightened picture does not
/// cover are clear.
pub fn develop(look: &Look, fx: Option<&Fx>, long: u32) -> Developed {
    let dim = look.dim();
    let (cw, ch) = (look.crop.width() * dim.w, look.crop.height() * dim.h);
    let scale = long as f32 / cw.max(ch).max(1e-3);
    let w = ((cw * scale).round() as u32).max(2);
    let h = ((ch * scale).round() as u32).max(2);
    let angle = look.angle.to_radians();
    let src = |u: f32, v: f32| -> Rgb {
        // Back through the mirror and the quarter turns to the source.
        let (mut x, mut y) = if look.mirror { (1.0 - u, v) } else { (u, v) };
        for _ in 0..look.turns % 4 {
            (x, y) = (y, 1.0 - x);
        }
        scene(look.seed, x, y)
    };
    let px = 1.5 / (scale * dim.w.max(dim.h));
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    let needs_detail = look.adj[8] != 0.0 || look.adj[9] != 0.0 || look.adj[11] != 0.0;
    for oy in 0..h {
        for ox in 0..w {
            let fx01 = look.crop.x0 + (ox as f32 + 0.5) / w as f32 * look.crop.width();
            let fy01 = look.crop.y0 + (oy as f32 + 0.5) / h as f32 * look.crop.height();
            let q = rotate(vec2(fx01 * dim.w, fy01 * dim.h), dim, -angle);
            let (u, v) = (q.x / dim.w, q.y / dim.h);
            let o = ((oy * w + ox) * 4) as usize;
            if !(-0.002..=1.002).contains(&u) || !(-0.002..=1.002).contains(&v) {
                continue;
            }
            let (u, v) = (u.clamp(0.0, 1.0), v.clamp(0.0, 1.0));
            let kind = fx.map_or(FxKind::None, |f| f.at(u, v));
            let mut c = match kind {
                FxKind::None => src(u, v),
                FxKind::Blur => {
                    let r = 0.022;
                    let mut acc = [0.0; 3];
                    for (dx, dy) in [
                        (-1.0, -1.0),
                        (0.0, -1.0),
                        (1.0, -1.0),
                        (-1.0, 0.0),
                        (0.0, 0.0),
                        (1.0, 0.0),
                        (-1.0, 1.0),
                        (0.0, 1.0),
                        (1.0, 1.0),
                    ] {
                        let s = src((u + dx * r).clamp(0.0, 1.0), (v + dy * r).clamp(0.0, 1.0));
                        for i in 0..3 {
                            acc[i] += s[i] / 9.0;
                        }
                    }
                    acc
                }
                FxKind::Pixelate => {
                    let cell = 0.034;
                    let (qx, qy) = (((u / cell).floor() + 0.5) * cell, ((v / cell).floor() + 0.5) * cell);
                    src(qx.clamp(0.0, 1.0), qy.clamp(0.0, 1.0))
                }
            };
            let mut detail = [0.0; 3];
            if needs_detail && kind == FxKind::None {
                let r = px * 2.0;
                let mut acc = [0.0; 3];
                for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
                    let s = src((u + dx * r).clamp(0.0, 1.0), (v + dy * r).clamp(0.0, 1.0));
                    for i in 0..3 {
                        acc[i] += s[i] * 0.25;
                    }
                }
                for i in 0..3 {
                    detail[i] = c[i] - acc[i];
                }
            }
            // How far from the middle of the output, 0 to 1 at the corners.
            let (ex, ey) =
                ((ox as f32 + 0.5) / w as f32 * 2.0 - 1.0, (oy as f32 + 0.5) / h as f32 * 2.0 - 1.0);
            let edge = ((ex * ex + ey * ey) * 0.5).clamp(0.0, 1.0);
            c = adjust(c, &look.adj, detail, edge * edge);
            rgba[o] = (c[0].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            rgba[o + 1] = (c[1].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            rgba[o + 2] = (c[2].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            rgba[o + 3] = 255;
        }
    }
    Developed { rgba, w, h }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look() -> Look {
        Look { adj: [0.0; 12], turns: 0, mirror: false, angle: 0.0, crop: Crop::WHOLE, seed: 11 }
    }

    #[test]
    fn develops_at_the_aspect_of_the_crop() {
        let d = develop(&look(), None, 120);
        assert_eq!((d.w, d.h), (120, 90));
        let mut turned = look();
        turned.turns = 1;
        let d = develop(&turned, None, 120);
        assert_eq!((d.w, d.h), (90, 120));
    }

    #[test]
    fn exposure_brightens_and_does_not_touch_clear_pixels() {
        let mut l = look();
        let base = develop(&l, None, 60);
        l.adj[0] = 1.0;
        let bright = develop(&l, None, 60);
        let sum =
            |d: &Developed| d.rgba.chunks(4).map(|p| p[0] as u32 + p[1] as u32 + p[2] as u32).sum::<u32>();
        assert!(sum(&bright) > sum(&base));
        // With a turn and no crop, the corners fall outside the picture.
        l.angle = 12.0;
        let turned = develop(&l, None, 60);
        assert_eq!(turned.rgba[3], 0);
    }

    #[test]
    fn a_mirror_flips_the_picture() {
        let a = develop(&look(), None, 40);
        let mut m = look();
        m.mirror = true;
        let b = develop(&m, None, 40);
        let (w, h) = (a.w as usize, a.h as usize);
        let px = |d: &Developed, x: usize, y: usize| d.rgba[(y * w + x) * 4..(y * w + x) * 4 + 3].to_vec();
        for y in [3, h / 2, h - 4] {
            let (p, q) = (px(&a, 5, y), px(&b, w - 1 - 5, y));
            for i in 0..3 {
                assert!((p[i] as i32 - q[i] as i32).abs() <= 6, "{p:?} {q:?}");
            }
        }
    }

    #[test]
    fn readouts_use_a_true_minus() {
        assert_eq!(Adj::Contrast.shown(0.2), "0");
        assert_eq!(Adj::Contrast.shown(-12.0), "\u{2212}12");
        assert_eq!(Adj::Exposure.shown(0.5), "+0.50");
    }
}
