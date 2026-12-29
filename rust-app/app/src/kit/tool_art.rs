//! The drawing tools of the Markup palette, drawn as small standing objects
//! (a pen, a marker, a text marker, an eraser, a lasso, a ruler), our own art
//! at the sizes of the tools in iOS's palette: 22 points wide, standing on the
//! palette's foot, the chosen one raised. Each shows what it does now: its
//! colour on the tip and a band, the band as thick as the line, and the
//! marker its opacity.

use rust_glass::Painter;
use rust_glass::path::{LineCap, LineJoin, Path, Stroke};
use rust_glass::prelude::*;

/// A tool of the palette, as it is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Art {
    Pen,
    Marker,
    /// The marker for text: its tip and the text it marks show the style.
    TextMarker(TextMark),
    Eraser,
    Lasso,
    Ruler,
}

/// What the text marker does to the text it passes over.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextMark {
    Highlight,
    Underline,
    Strike,
}

/// The width of a tool, in points.
pub const WIDTH: f32 = 22.0;

/// How a tool is shown.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    /// The colour of its tip and band.
    pub ink: Color,
    /// The thickness of its line, 0 (thinnest) to 1 (thickest).
    pub weight: f32,
    /// Its opacity in percent, written on its body (the marker's).
    pub opacity: Option<u8>,
    pub dark: bool,
}

struct Tones {
    lit: Color,
    body: Color,
    shade: Color,
    edge: Color,
    mark: Color,
}

fn tones(dark: bool) -> Tones {
    if dark {
        Tones {
            lit: Color::hex(0x47474C),
            body: Color::hex(0x333337),
            shade: Color::hex(0x1E1E21),
            edge: Color::white(0.12),
            mark: Color::white(0.42),
        }
    } else {
        Tones {
            lit: Color::WHITE,
            body: Color::hex(0xF4F4F6),
            shade: Color::hex(0xDEDEE3),
            edge: Color::black(0.10),
            mark: Color::black(0.34),
        }
    }
}

/// A body from `top` to `bottom`, `w` wide about `x`, shaded as round.
fn body(p: &mut Painter, t: &Tones, x: f32, top: f32, bottom: f32, w: f32, corner: f32) {
    let r = Rect { min: vec2(x - w * 0.5, top), max: vec2(x + w * 0.5, bottom) };
    let left = Rect { min: r.min, max: vec2(x - w * 0.1, r.max.y) };
    let right = Rect { min: vec2(x - w * 0.1, r.min.y), max: r.max };
    p.fill(r, corner, t.body);
    p.gradient(left, corner, t.body, t.lit, vec2(1.0, 0.0));
    p.gradient(right, 0.0, t.lit, t.shade, vec2(1.0, 0.0));
    p.stroke(r, corner, 0.5, t.edge);
}

/// A shape out of points, filled with `fill` and edged.
fn shape(p: &mut Painter, t: &Tones, pts: &[Vec2], fill: Color) {
    let mut path = Path::new();
    path.move_to(pts[0]);
    for q in &pts[1..] {
        path.line_to(*q);
    }
    path.close();
    p.fill_path(&path, fill);
    let pen = Stroke::new(0.5).join(LineJoin::Round);
    p.stroke_path(&path, &pen, t.edge);
}

/// A cone from `w` wide at `base` to `tip` wide at `top`, its sides bowed
/// out a little.
fn cone(p: &mut Painter, t: &Tones, x: f32, top: f32, base: f32, tip: f32, w: f32, fill: Color) -> Path {
    let mut path = Path::new();
    let (h, b) = (tip * 0.5, w * 0.5);
    let mid = top + (base - top) * 0.55;
    path.move_to(vec2(x - h, top));
    path.quad_to(vec2(x - b * 0.86, mid), vec2(x - b, base));
    path.line_to(vec2(x + b, base));
    path.quad_to(vec2(x + b * 0.86, mid), vec2(x + h, top));
    path.close();
    p.fill_path(&path, fill);
    // Light falls from the left: the right side a shade darker.
    let mut side = Path::new();
    side.move_to(vec2(x + h * 0.2, top));
    side.line_to(vec2(x + b * 0.25, base));
    side.line_to(vec2(x + b, base));
    side.quad_to(vec2(x + b * 0.86, mid), vec2(x + h, top));
    side.close();
    p.fill_path(&side, t.shade.fade(0.55));
    let pen = Stroke::new(0.5).join(LineJoin::Round);
    p.stroke_path(&path, &pen, t.edge);
    path
}

/// An ink that would vanish on the tool gets a hairline.
fn edged(p: &mut Painter, r: Rect, corner: f32, ink: Color, dark: bool) {
    let faint = if dark { ink.luma() < 0.2 } else { ink.luma() > 0.86 };
    if faint {
        p.stroke(r, corner, 0.5, if dark { Color::white(0.3) } else { Color::black(0.25) });
    }
}

/// Draws `art` standing on `bottom` about `x`, its top at `top`. The caller
/// clips it at the palette's foot.
pub fn draw(p: &mut Painter, art: Art, x: f32, top: f32, bottom: f32, look: &Look, text: Option<std::rc::Rc<rust_glass::text::TextLayout>>) {
    let t = tones(look.dark);
    let w = WIDTH;
    let ink = look.ink.alpha(1.0);
    match art {
        Art::Pen => {
            let shoulder = top + 44.0;
            body(p, &t, x, shoulder - 0.5, bottom, w, 0.0);
            let fill = t.body;
            cone(p, &t, x, top + 9.0, shoulder, 6.6, w, fill);
            // The nib, in the ink.
            let nib = [vec2(x - 3.3, top + 9.5), vec2(x - 1.0, top + 0.6), vec2(x + 1.0, top + 0.6), vec2(x + 3.3, top + 9.5)];
            shape(p, &t, &nib, ink);
            let band = Rect::from_min_size(vec2(x - w * 0.5, top + 47.5), vec2(w, 1.4 + 3.8 * look.weight));
            p.fill(band, 0.0, ink);
            edged(p, band, 0.0, ink, look.dark);
        }
        Art::Marker => {
            let shoulder = top + 26.0;
            body(p, &t, x, shoulder - 0.5, bottom, w, 0.0);
            shape(
                p,
                &t,
                &[vec2(x - 7.0, top + 16.5), vec2(x + 7.0, top + 16.5), vec2(x + w * 0.5, shoulder), vec2(x - w * 0.5, shoulder)],
                t.body,
            );
            let tip = [vec2(x - 6.0, top + 17.0), vec2(x - 6.0, top + 7.0), vec2(x + 6.0, top + 1.0), vec2(x + 6.0, top + 17.0)];
            shape(p, &t, &tip, ink);
            let band = Rect::from_min_size(vec2(x - w * 0.5, top + 46.0), vec2(w, 3.4 + 6.0 * look.weight));
            p.fill(band, 0.0, ink);
            edged(p, band, 0.0, ink, look.dark);
            if let Some(l) = text {
                let at = vec2(x - l.size.x * 0.5, bottom - 3.0 - l.size.y * 0.5 - 2.5);
                p.text(at, &l, if look.dark { Color::white(0.55) } else { Color::black(0.45) });
            }
        }
        Art::TextMarker(kind) => {
            let shoulder = top + 22.0;
            body(p, &t, x, shoulder - 0.5, bottom, w, 0.0);
            shape(
                p,
                &t,
                &[vec2(x - 8.0, top + 13.5), vec2(x + 8.0, top + 13.5), vec2(x + w * 0.5, shoulder), vec2(x - w * 0.5, shoulder)],
                t.body,
            );
            let tip = Rect { min: vec2(x - 8.0, top + 2.0), max: vec2(x + 8.0, top + 14.0) };
            p.fill(tip, 2.5, ink);
            p.stroke(tip, 2.5, 0.5, t.edge);
            // Three lines of text on the body, the middle one marked.
            let lines = [(top + 35.0, 12.0), (top + 41.0, 9.0), (top + 47.0, 12.0)];
            let (my, mw) = lines[1];
            match kind {
                TextMark::Highlight => {
                    p.fill(Rect::from_center_size(vec2(x, my), vec2(mw + 5.0, 5.4)), 1.2, ink.fade(0.75));
                }
                TextMark::Underline => {
                    p.line(vec2(x - mw * 0.5 - 1.0, my + 2.6), vec2(x + mw * 0.5 + 1.0, my + 2.6), 1.5, ink);
                }
                TextMark::Strike => {}
            }
            for (y, lw) in lines {
                p.fill(Rect::from_center_size(vec2(x, y), vec2(lw, 1.9)), Corner::Capsule, t.mark);
            }
            if kind == TextMark::Strike {
                p.line(vec2(x - mw * 0.5 - 1.5, my), vec2(x + mw * 0.5 + 1.5, my), 1.5, ink);
            }
        }
        Art::Eraser => {
            let cap = if look.dark { Color::hex(0xD9817B) } else { Color::hex(0xF2A39C) };
            let cap_r = Rect { min: vec2(x - w * 0.5, top), max: vec2(x + w * 0.5, top + 26.0) };
            p.fill(cap_r, 7.0, cap);
            p.gradient(
                Rect { min: vec2(x, top), max: cap_r.max },
                0.0,
                cap.fade(0.0),
                Color::black(0.07),
                vec2(1.0, 0.0),
            );
            p.stroke(cap_r, 7.0, 0.5, t.edge);
            body(p, &t, x, top + 19.0, bottom, w, 0.0);
        }
        Art::Lasso => {
            let shoulder = top + 38.0;
            body(p, &t, x, shoulder - 0.5, bottom, w, 0.0);
            let path = cone(p, &t, x, top + 1.0, shoulder, 2.2, w, t.body);
            // Marching ants along its sides.
            let ants = Stroke::new(1.3).cap(LineCap::Butt).dash(&[2.6, 2.2], 0.0);
            p.stroke_path(&path, &ants, t.mark);
        }
        Art::Ruler => {
            let r = Rect { min: vec2(x - 12.0, top + 1.0), max: vec2(x + 12.0, bottom) };
            p.fill(r, 3.0, t.body);
            p.gradient(Rect { min: vec2(x + 2.0, r.min.y), max: r.max }, 0.0, t.body, t.shade, vec2(1.0, 0.0));
            p.stroke(r, 3.0, 0.5, t.edge);
            let mut y = r.min.y + 6.0;
            let mut k = 0;
            while y < bottom - 2.0 {
                let len = if k % 5 == 0 { 8.0 } else { 4.0 };
                p.line(vec2(r.min.x + 2.0, y), vec2(r.min.x + 2.0 + len, y), 0.9, t.mark);
                y += 4.0;
                k += 1;
            }
        }
    }
}

/// The ring of the colour button: every hue round a disc of the colour in
/// use, `d` points across.
pub fn color_wheel(p: &mut Painter, c: Vec2, d: f32, color: Color, dark: bool) {
    let ring = 3.5 * d / 28.9;
    let r = d * 0.5 - ring * 0.5;
    let n = 12;
    let step = std::f32::consts::TAU / n as f32;
    for i in 0..n {
        let a = i as f32 * step - std::f32::consts::FRAC_PI_2;
        let h0 = i as f32 / n as f32;
        let h1 = (i + 1) as f32 / n as f32;
        p.arc(c, r, ring, a, step + 0.02, hue(h0), hue(h1));
    }
    let disc = Rect::from_center_size(c, Vec2::splat(d * 17.4 / 28.9));
    p.fill(disc, Corner::Capsule, color.alpha(1.0));
    let faint = if dark { color.luma() < 0.12 } else { color.luma() > 0.9 };
    if faint {
        p.stroke(disc, Corner::Capsule, 0.6, if dark { Color::white(0.35) } else { Color::black(0.2) });
    }
}

/// A full, bright colour of hue `h` (0 to 1).
fn hue(h: f32) -> Color {
    let h6 = (h.rem_euclid(1.0)) * 6.0;
    let x = 1.0 - ((h6 % 2.0) - 1.0).abs();
    let (r, g, b) = match h6 as i32 {
        0 => (1.0, x, 0.0),
        1 => (x, 1.0, 0.0),
        2 => (0.0, 1.0, x),
        3 => (0.0, x, 1.0),
        4 => (x, 0.0, 1.0),
        _ => (1.0, 0.0, x),
    };
    Color::rgb(r, g, b)
}
