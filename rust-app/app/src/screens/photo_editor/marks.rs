//! The marks laid over the developed picture: blur and pixelate strokes, pen
//! strokes (drawn as rust-glass vector paths) and words. All of them live in
//! the *turned* picture's coordinates (after the quarter turns and the
//! mirror, before straighten and crop), 0 to 1, and their sizes are shares of
//! the picture's long side, so a mark stays on what it was put on while the
//! frame changes. [`Placement`] maps them to the screen, `PhotoMarks.kt`'s
//! `Placement`.

use rust_glass::Painter;
use rust_glass::path::{LineCap, LineJoin, Path, Stroke};
use rust_glass::prelude::*;

use super::geometry::{Crop, Dim, rotate};
use crate::kit::fonts::Face;

/// The ten inks of the pen and the words.
pub const INKS: [Color; 10] = [
    Color::rgb(1.0, 1.0, 1.0),
    Color::rgb(0.078, 0.078, 0.078),
    Color::rgb(1.0, 0.761, 0.102),
    Color::rgb(1.0, 0.624, 0.039),
    Color::rgb(1.0, 0.357, 0.31),
    Color::rgb(1.0, 0.31, 0.545),
    Color::rgb(0.369, 0.361, 0.902),
    Color::rgb(0.039, 0.518, 1.0),
    Color::rgb(0.0, 0.749, 0.702),
    Color::rgb(0.204, 0.78, 0.349),
];

/// The accent of the editor, Sky.
pub const SKY: Color = Color::rgb(0.039, 0.518, 1.0);
/// Lemon, for what is lit.
pub const LEMON: Color = Color::rgb(1.0, 0.761, 0.102);
/// Tomato, for what deletes.
pub const TOMATO: Color = Color::rgb(1.0, 0.357, 0.31);

/// What a smudge stroke does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SmudgeKind {
    Blur,
    Pixelate,
    Erase,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Smudge {
    pub kind: SmudgeKind,
    /// Share of the long side.
    pub width: f32,
    pub pts: Vec<Vec2>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pen {
    pub ink: usize,
    pub width: f32,
    pub pts: Vec<Vec2>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    pub text: String,
    pub pos: Vec2,
    /// Share of the long side.
    pub size: f32,
    /// Radians, clockwise on screen: the text is drawn turned about its middle.
    pub rotation: f32,
    pub ink: usize,
    pub style: u8,
    pub font: u8,
}

/// Every mark of an edit.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Marks {
    pub smudges: Vec<Smudge>,
    pub pens: Vec<Pen>,
    pub labels: Vec<Label>,
    /// Counts up when the strokes that the pixels depend on change.
    pub fx_version: u32,
}

impl Marks {
    pub fn is_empty(&self) -> bool {
        self.smudges.is_empty() && self.pens.is_empty() && self.labels.is_empty()
    }

    pub fn clear(&mut self) {
        self.smudges.clear();
        self.pens.clear();
        self.labels.clear();
        self.fx_version += 1;
    }

    /// Moves every mark with the picture: `f` maps a point of the turned
    /// picture, `turn` is how far words turn (radians) with it.
    pub fn transform(&mut self, f: impl Fn(Vec2) -> Vec2, turn: f32, flip: bool) {
        for s in &mut self.smudges {
            for p in &mut s.pts {
                *p = f(*p);
            }
        }
        for s in &mut self.pens {
            for p in &mut s.pts {
                *p = f(*p);
            }
        }
        for l in &mut self.labels {
            l.pos = f(l.pos);
            l.rotation = if flip { -l.rotation } else { l.rotation + turn };
        }
        self.fx_version += 1;
    }
}

/// Which effect covers a place of the picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FxKind {
    None,
    Blur,
    Pixelate,
}

/// The blur and pixelate strokes as two masks over the turned picture.
pub struct Fx {
    w: usize,
    h: usize,
    blur: Vec<u8>,
    pixels: Vec<u8>,
}

/// The long side of the masks, in cells.
const MASK: f32 = 192.0;

impl Fx {
    /// The masks of `smudges` over a picture `dim` big, `None` when there are
    /// no strokes.
    pub fn build(smudges: &[Smudge], dim: Dim) -> Option<Fx> {
        if smudges.iter().all(|s| s.kind == SmudgeKind::Erase) {
            return None;
        }
        let (w, h) = ((dim.w * MASK).ceil() as usize, (dim.h * MASK).ceil() as usize);
        let mut fx = Fx { w, h, blur: vec![0; w * h], pixels: vec![0; w * h] };
        for s in smudges {
            let r = (s.width * 0.5 * MASK).max(1.0);
            let mut last: Option<Vec2> = None;
            for p in &s.pts {
                let to = vec2(p.x * w as f32, p.y * h as f32);
                // Stamp along the segment so a fast stroke has no gaps.
                let from = last.unwrap_or(to);
                let steps = ((to - from).length() / (r * 0.5).max(0.5)).ceil().max(1.0) as usize;
                for i in 1..=steps {
                    let at = from + (to - from) * (i as f32 / steps as f32);
                    fx.stamp(at, r, s.kind);
                }
                last = Some(to);
            }
        }
        Some(fx)
    }

    fn stamp(&mut self, at: Vec2, r: f32, kind: SmudgeKind) {
        let (x0, x1) =
            (((at.x - r).floor().max(0.0)) as usize, ((at.x + r).ceil().min(self.w as f32)) as usize);
        let (y0, y1) =
            (((at.y - r).floor().max(0.0)) as usize, ((at.y + r).ceil().min(self.h as f32)) as usize);
        for y in y0..y1 {
            for x in x0..x1 {
                let d = vec2(x as f32 + 0.5, y as f32 + 0.5) - at;
                if d.length() > r {
                    continue;
                }
                let i = y * self.w + x;
                match kind {
                    SmudgeKind::Blur => self.blur[i] = 255,
                    SmudgeKind::Pixelate => self.pixels[i] = 255,
                    SmudgeKind::Erase => {
                        self.blur[i] = 0;
                        self.pixels[i] = 0;
                    }
                }
            }
        }
    }

    /// The effect at (`u`, `v`), 0 to 1 of the turned picture. Pixelate is
    /// drawn over blur, as in Kotlin.
    pub fn at(&self, u: f32, v: f32) -> FxKind {
        let x = ((u * self.w as f32) as usize).min(self.w - 1);
        let y = ((v * self.h as f32) as usize).min(self.h - 1);
        let i = y * self.w + x;
        if self.pixels[i] != 0 {
            FxKind::Pixelate
        } else if self.blur[i] != 0 {
            FxKind::Blur
        } else {
            FxKind::None
        }
    }
}

/// Where marks land on the screen: the turned picture's point to the
/// developed output drawn in `out`.
#[derive(Clone, Copy, Debug)]
pub struct Placement {
    pub dim: Dim,
    /// Radians.
    pub angle: f32,
    pub crop: Crop,
    pub out: Rect,
}

impl Placement {
    /// A point of the turned picture (0 to 1) on the screen.
    pub fn screen(&self, p: Vec2) -> Vec2 {
        let q = rotate(vec2(p.x * self.dim.w, p.y * self.dim.h), self.dim, self.angle);
        let f = vec2(q.x / self.dim.w, q.y / self.dim.h);
        let o = vec2((f.x - self.crop.x0) / self.crop.width(), (f.y - self.crop.y0) / self.crop.height());
        self.out.min + vec2(o.x * self.out.width(), o.y * self.out.height())
    }

    /// A point of the screen as a point of the turned picture.
    pub fn back(&self, s: Vec2) -> Vec2 {
        let o = vec2((s.x - self.out.min.x) / self.out.width(), (s.y - self.out.min.y) / self.out.height());
        let f = vec2(self.crop.x0 + o.x * self.crop.width(), self.crop.y0 + o.y * self.crop.height());
        let q = rotate(vec2(f.x * self.dim.w, f.y * self.dim.h), self.dim, -self.angle);
        vec2(q.x / self.dim.w, q.y / self.dim.h)
    }

    /// How many screen points one unit of the long side is.
    pub fn long(&self) -> f32 {
        self.out.width() / (self.crop.width() * self.dim.w)
    }
}

/// The path of a stroke through `pts` (screen points): straight for one or
/// two, smoothed through the middles otherwise.
pub fn stroke_path(pts: &[Vec2]) -> Path {
    let mut p = Path::new();
    match pts {
        [] => {}
        [a] => {
            // A dot: a zero length line with round caps.
            p.move_to(*a).line_to(*a + vec2(0.01, 0.0));
        }
        [a, b] => {
            p.move_to(*a).line_to(*b);
        }
        _ => {
            p.move_to(pts[0]);
            for w in pts.windows(2).take(pts.len() - 2) {
                let mid = (w[0] + w[1]) * 0.5;
                p.quad_to(w[0], mid);
            }
            let n = pts.len();
            p.quad_to(pts[n - 2], pts[n - 1]);
        }
    }
    p
}

/// The style of a pen of `width` points.
pub fn pen_stroke(width: f32) -> Stroke {
    Stroke::new(width.max(1.0)).cap(LineCap::Round).join(LineJoin::Round)
}

/// Draws the pen strokes of `marks` through `place`, clipped by the painter.
pub fn paint_pens(p: &mut Painter, marks: &Marks, place: &Placement) {
    for pen in &marks.pens {
        let pts: Vec<Vec2> = pen.pts.iter().map(|q| place.screen(*q)).collect();
        let path = stroke_path(&pts);
        p.stroke_path(&path, &pen_stroke(pen.width * place.long()), INKS[pen.ink % INKS.len()]);
    }
}

/// Whether a colour is light, as the Kotlin app tests it.
pub fn light(c: Color) -> bool {
    0.299 * c.r * 255.0 + 0.587 * c.g * 255.0 + 0.114 * c.b * 255.0 > 165.0
}

/// The style of a label's text at `size` points.
pub fn label_style(font: u8, size: f32) -> TextStyle {
    if let Some((family, _)) = super::fonts::custom(font) {
        return TextStyle::new(size).family(family).weight(Weight::Bold);
    }
    match font % 4 {
        0 => Face::Outfit(700).at(size),
        1 => Face::Serif.at(size),
        2 => TextStyle::new(size).mono().weight(Weight::Bold),
        _ => Face::JakartaItalic(700).at(size),
    }
}

/// A label turned by its rotation: the text and its box turn about the middle.
/// The soft shadow of the plain style is a hard offset copy while turned.
#[allow(clippy::too_many_arguments)]
fn paint_turned(ui: &mut Ui, layout: &std::rc::Rc<rust_glass::text::TextLayout>, l: &Label, size: f32, ink: Color, at: Vec2, c: Vec2, boxr: Rect) {
    let a = l.rotation;
    let mut p = ui.painter();
    match l.style % 3 {
        0 => {
            let shadow =
                if light(ink) { Color::rgba(0.0, 0.0, 0.0, 0.35) } else { Color::rgba(1.0, 1.0, 1.0, 0.25) };
            p.text_rotated(at + vec2(0.0, 0.05 * size), layout, shadow, a, c);
            p.text_rotated(at, layout, ink, a, c);
        }
        1 => {
            let (sn, cs) = a.sin_cos();
            let turn = |v: Vec2| {
                let d = v - c;
                c + vec2(d.x * cs - d.y * sn, d.x * sn + d.y * cs)
            };
            let rad = (0.36 * size).min(boxr.height() * 0.5);
            let (x0, y0, x1, y1) = (boxr.min.x, boxr.min.y, boxr.max.x, boxr.max.y);
            let mut path = Path::new();
            path.move_to(turn(vec2(x0 + rad, y0)));
            path.line_to(turn(vec2(x1 - rad, y0)));
            path.quad_to(turn(vec2(x1, y0)), turn(vec2(x1, y0 + rad)));
            path.line_to(turn(vec2(x1, y1 - rad)));
            path.quad_to(turn(vec2(x1, y1)), turn(vec2(x1 - rad, y1)));
            path.line_to(turn(vec2(x0 + rad, y1)));
            path.quad_to(turn(vec2(x0, y1)), turn(vec2(x0, y1 - rad)));
            path.line_to(turn(vec2(x0, y0 + rad)));
            path.quad_to(turn(vec2(x0, y0)), turn(vec2(x0 + rad, y0)));
            path.close();
            p.fill_path(&path, ink);
            let on = if light(ink) { Color::rgb(0.078, 0.078, 0.078) } else { Color::WHITE };
            p.text_rotated(at, layout, on, a, c);
        }
        _ => {
            let edge = if light(ink) { Color::rgb(0.078, 0.078, 0.078) } else { Color::WHITE };
            let rr = 0.07 * size;
            for k in 0..8 {
                let t = k as f32 * std::f32::consts::TAU / 8.0;
                p.text_rotated(at + vec2(t.cos(), t.sin()) * rr, layout, edge, a, c);
            }
            p.text_rotated(at, layout, ink, a, c);
        }
    }
}

/// Draws one label: its text in its ink, by its style (0 plain with a
/// shadow, 1 a tag, 2 outlined), and a dashed frame when `chosen`.
pub fn paint_label(ui: &mut Ui, l: &Label, place: &Placement, chosen: bool, hidden: bool) {
    let size = l.size * place.long();
    if size < 1.0 {
        return;
    }
    let ink = INKS[l.ink % INKS.len()];
    let layout = ui.layout_text(if l.text.is_empty() { " " } else { &l.text }, &label_style(l.font, size));
    let center = place.screen(l.pos);
    let at = center - layout.size * 0.5;
    let pad = 0.34 * size;
    let boxr = Rect::from_center_size(center, vec2(layout.size.x + pad * 2.0, layout.size.y + pad * 1.2));
    if !hidden && !l.text.is_empty() && l.rotation.abs() > 1e-3 {
        paint_turned(ui, &layout, l, size, ink, at, center, boxr);
    } else if !hidden && !l.text.is_empty() {
        let mut p = ui.painter();
        match l.style % 3 {
            0 => {
                let shadow = if light(ink) {
                    Color::rgba(0.0, 0.0, 0.0, 0.5)
                } else {
                    Color::rgba(1.0, 1.0, 1.0, 0.35)
                };
                p.text_shadow(at + vec2(0.0, 0.04 * size), &layout, shadow, 0.12 * size);
                p.text(at, &layout, ink);
            }
            1 => {
                p.fill(boxr, 0.36 * size, ink);
                let on = if light(ink) { Color::rgb(0.078, 0.078, 0.078) } else { Color::WHITE };
                p.text(at, &layout, on);
            }
            _ => {
                // Outlined: the text in the contrasting colour offset around, then the fill.
                let edge = if light(ink) { Color::rgb(0.078, 0.078, 0.078) } else { Color::WHITE };
                let r = 0.07 * size;
                for k in 0..8 {
                    let a = k as f32 * std::f32::consts::TAU / 8.0;
                    p.text(at + vec2(a.cos(), a.sin()) * r, &layout, edge);
                }
                p.text(at, &layout, ink);
            }
        }
    }
    if chosen {
        let frame = boxr.expand(0.4 * pad);
        let mut path = Path::new();
        path.rect(frame);
        let long = place.long();
        let dash =
            Stroke::new((long * 0.003).max(1.5)).dash(&[long * 0.012, long * 0.008], 0.0).cap(LineCap::Round);
        ui.painter().stroke_path(&path, &dash, Color::rgba(1.0, 1.0, 1.0, 0.95));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place() -> Placement {
        Placement {
            dim: Dim { w: 1.0, h: 0.75 },
            angle: 0.0,
            crop: Crop::WHOLE,
            out: Rect::from_min_size(vec2(10.0, 20.0), vec2(200.0, 150.0)),
        }
    }

    #[test]
    fn placement_maps_both_ways() {
        let mut p = place();
        p.angle = 0.2;
        p.crop = Crop { x0: 0.1, y0: 0.15, x1: 0.9, y1: 0.85 };
        for q in [vec2(0.3, 0.4), vec2(0.8, 0.6)] {
            let back = p.back(p.screen(q));
            assert!((back - q).length() < 1e-4, "{q:?} {back:?}");
        }
    }

    #[test]
    fn the_middle_stays_in_the_middle_of_a_whole_crop() {
        let s = place().screen(vec2(0.5, 0.5));
        assert!((s - vec2(110.0, 95.0)).length() < 1e-3);
    }

    #[test]
    fn strokes_cover_the_masks_and_erase_takes_them_back() {
        let dim = Dim { w: 1.0, h: 0.75 };
        let blur = Smudge { kind: SmudgeKind::Blur, width: 0.2, pts: vec![vec2(0.5, 0.5)] };
        let fx = Fx::build(std::slice::from_ref(&blur), dim).unwrap();
        assert_eq!(fx.at(0.5, 0.37), FxKind::Blur);
        assert_eq!(fx.at(0.05, 0.05), FxKind::None);
        let erase = Smudge { kind: SmudgeKind::Erase, width: 0.2, pts: vec![vec2(0.5, 0.5)] };
        let fx = Fx::build(&[blur, erase], dim).unwrap();
        assert_eq!(fx.at(0.5, 0.37), FxKind::None);
        assert!(Fx::build(&[], dim).is_none());
    }

    #[test]
    fn a_one_point_stroke_is_a_dot() {
        assert!(!stroke_path(&[vec2(1.0, 1.0)]).is_empty());
        assert!(!stroke_path(&[vec2(1.0, 1.0), vec2(2.0, 2.0), vec2(3.0, 1.0)]).is_empty());
    }
}
