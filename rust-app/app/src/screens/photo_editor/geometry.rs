//! The geometry of the frame: the picture after its quarter turns and mirror
//! is `w` by `h` (in units of its long side), it is straightened by turning
//! it about its middle, and a crop rectangle (0 to 1 of that box) is cut out
//! of the box. Every corner of the crop has to stay on the turned picture.
//! This is the maths of `PhotoMarks.kt` (fits, constrain, fitInside,
//! aspect crops), as plain functions so they are tested.

use rust_glass::prelude::*;

/// The size of the turned picture, the long side being 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dim {
    pub w: f32,
    pub h: f32,
}

impl Dim {
    /// The box of a picture `ratio` wide for one tall.
    pub fn of_ratio(ratio: f32) -> Self {
        if ratio >= 1.0 { Self { w: 1.0, h: 1.0 / ratio } } else { Self { w: ratio, h: 1.0 } }
    }

    /// The same picture turned a quarter.
    pub fn turned(self) -> Self {
        Self { w: self.h, h: self.w }
    }

    pub fn ratio(self) -> f32 {
        self.w / self.h
    }
}

/// A crop, 0 to 1 of the box, corner to corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crop {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

impl Crop {
    pub const WHOLE: Crop = Crop { x0: 0.0, y0: 0.0, x1: 1.0, y1: 1.0 };

    pub fn width(self) -> f32 {
        self.x1 - self.x0
    }
    pub fn height(self) -> f32 {
        self.y1 - self.y0
    }
    pub fn center(self) -> Vec2 {
        vec2((self.x0 + self.x1) * 0.5, (self.y0 + self.y1) * 0.5)
    }
    pub fn is_whole(self) -> bool {
        (self.x0 - 0.0).abs() < 1e-3
            && (self.y0 - 0.0).abs() < 1e-3
            && (self.x1 - 1.0).abs() < 1e-3
            && (self.y1 - 1.0).abs() < 1e-3
    }

    /// The crop as a rectangle in `rect`.
    pub fn in_rect(self, rect: Rect) -> Rect {
        let (w, h) = (rect.width(), rect.height());
        Rect {
            min: vec2(rect.min.x + self.x0 * w, rect.min.y + self.y0 * h),
            max: vec2(rect.min.x + self.x1 * w, rect.min.y + self.y1 * h),
        }
    }

    /// Between `self` and `other`.
    pub fn lerp(self, other: Crop, t: f32) -> Crop {
        let l = |a: f32, b: f32| a + (b - a) * t;
        Crop {
            x0: l(self.x0, other.x0),
            y0: l(self.y0, other.y0),
            x1: l(self.x1, other.x1),
            y1: l(self.y1, other.y1),
        }
    }

    /// About `c`, scaled by `s`.
    pub fn scaled_about(self, c: Vec2, s: f32) -> Crop {
        let hw = self.width() * 0.5 * s;
        let hh = self.height() * 0.5 * s;
        Crop { x0: c.x - hw, y0: c.y - hh, x1: c.x + hw, y1: c.y + hh }
    }
}

/// Turns `p` (in box units) about the middle of the box by `angle` radians,
/// clockwise on screen (y down).
pub fn rotate(p: Vec2, dim: Dim, angle: f32) -> Vec2 {
    let c = vec2(dim.w * 0.5, dim.h * 0.5);
    let (s, co) = angle.sin_cos();
    let d = p - c;
    c + vec2(d.x * co - d.y * s, d.x * s + d.y * co)
}

/// Whether every corner of `crop` lies on the picture straightened by `angle`
/// radians.
pub fn fits(crop: Crop, dim: Dim, angle: f32) -> bool {
    let eps = 1e-4;
    let corners = [
        vec2(crop.x0 * dim.w, crop.y0 * dim.h),
        vec2(crop.x1 * dim.w, crop.y0 * dim.h),
        vec2(crop.x1 * dim.w, crop.y1 * dim.h),
        vec2(crop.x0 * dim.w, crop.y1 * dim.h),
    ];
    // A corner of the crop, taken back into the picture's own turn.
    corners.iter().all(|c| {
        let p = rotate(*c, dim, -angle);
        p.x >= -eps && p.y >= -eps && p.x <= dim.w + eps && p.y <= dim.h + eps
    })
}

/// How far from `from` (which fits) towards `to` the crop can go and still
/// fit, by bisection (18 steps).
pub fn constrain(from: Crop, to: Crop, dim: Dim, angle: f32) -> Crop {
    if fits(to, dim, angle) {
        return to;
    }
    let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
    for _ in 0..18 {
        let mid = (lo + hi) * 0.5;
        if fits(from.lerp(to, mid), dim, angle) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    from.lerp(to, lo)
}

/// `base` shrunk towards its middle until it fits the picture turned by
/// `angle` radians (bisection, 20 steps).
pub fn fit_inside(base: Crop, dim: Dim, angle: f32) -> Crop {
    if fits(base, dim, angle) {
        return base;
    }
    let c = base.center();
    let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
    for _ in 0..20 {
        let mid = (lo + hi) * 0.5;
        if fits(base.scaled_about(c, mid), dim, angle) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    base.scaled_about(c, lo)
}

/// The largest crop of `ratio` (width over height, as the pixels are) about
/// the middle of `current`, kept on the picture.
pub fn aspect_crop(current: Crop, dim: Dim, angle: f32, ratio: f32) -> Crop {
    let mut c = current.center();
    if !fits(Crop { x0: c.x - 1e-3, y0: c.y - 1e-3, x1: c.x + 1e-3, y1: c.y + 1e-3 }, dim, angle) {
        c = vec2(0.5, 0.5);
    }
    // The box of that ratio, in box fractions: width w, height w * dim.w / (ratio * dim.h).
    let shape = |s: f32| {
        let fw = s;
        let fh = s * dim.w / (ratio * dim.h);
        Crop { x0: c.x - fw * 0.5, y0: c.y - fh * 0.5, x1: c.x + fw * 0.5, y1: c.y + fh * 0.5 }
    };
    let (mut lo, mut hi) = (0.0_f32, 2.0_f32);
    for _ in 0..24 {
        let mid = (lo + hi) * 0.5;
        if fits(shape(mid), dim, angle) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    shape(lo)
}

/// Which part of the frame a finger took hold of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    /// Corners: top left, top right, bottom right, bottom left.
    Corner(usize),
    /// Edges: left, top, right, bottom.
    Edge(usize),
    /// The inside: the whole frame moves.
    Move,
}

/// The handle at `p` for a frame on screen `r`: within `corner` points of a
/// corner, within `edge` points of an edge (when `edges`), or inside.
pub fn hit(r: Rect, p: Vec2, corner: f32, edge: f32, edges: bool) -> Option<Handle> {
    let corners = [r.min, vec2(r.max.x, r.min.y), r.max, vec2(r.min.x, r.max.y)];
    let mut best: Option<(usize, f32)> = None;
    for (i, c) in corners.iter().enumerate() {
        let d = (*c - p).length();
        if d <= corner && best.is_none_or(|b| d < b.1) {
            best = Some((i, d));
        }
    }
    if let Some((i, _)) = best {
        return Some(Handle::Corner(i));
    }
    if edges {
        let inside_x = p.x >= r.min.x && p.x <= r.max.x;
        let inside_y = p.y >= r.min.y && p.y <= r.max.y;
        if inside_y && (p.x - r.min.x).abs() <= edge {
            return Some(Handle::Edge(0));
        }
        if inside_x && (p.y - r.min.y).abs() <= edge {
            return Some(Handle::Edge(1));
        }
        if inside_y && (p.x - r.max.x).abs() <= edge {
            return Some(Handle::Edge(2));
        }
        if inside_x && (p.y - r.max.y).abs() <= edge {
            return Some(Handle::Edge(3));
        }
    }
    r.contains(p).then_some(Handle::Move)
}

/// The crop after `handle` was dragged so its point is at `at` (in box
/// fractions), with `ratio` (width over height, in the box's units) kept when
/// there is one, never smaller than `min` fractions on a side. The result is
/// not yet limited to the picture: pass it to [`constrain`].
pub fn dragged(crop: Crop, handle: Handle, at: Vec2, ratio: Option<f32>, min: Vec2) -> Crop {
    let mut c = crop;
    match handle {
        Handle::Edge(0) => c.x0 = at.x.min(c.x1 - min.x),
        Handle::Edge(1) => c.y0 = at.y.min(c.y1 - min.y),
        Handle::Edge(2) => c.x1 = at.x.max(c.x0 + min.x),
        Handle::Edge(3) => c.y1 = at.y.max(c.y0 + min.y),
        Handle::Corner(i) => {
            // The opposite corner stays.
            let fixed = match i {
                0 => vec2(crop.x1, crop.y1),
                1 => vec2(crop.x0, crop.y1),
                2 => vec2(crop.x0, crop.y0),
                _ => vec2(crop.x1, crop.y0),
            };
            let sx = if at.x >= fixed.x { 1.0 } else { -1.0 };
            let sy = if at.y >= fixed.y { 1.0 } else { -1.0 };
            let mut w = (at.x - fixed.x).abs().max(min.x);
            let mut h = (at.y - fixed.y).abs().max(min.y);
            if let Some(r) = ratio {
                // r is the ratio in box fractions: width fraction over height fraction.
                if w / h > r {
                    h = w / r;
                } else {
                    w = h * r;
                }
                if w < min.x {
                    w = min.x;
                    h = w / r;
                }
                if h < min.y {
                    h = min.y;
                    w = h * r;
                }
            }
            let (ax, bx) = (fixed.x, fixed.x + sx * w);
            let (ay, by) = (fixed.y, fixed.y + sy * h);
            c = Crop { x0: ax.min(bx), y0: ay.min(by), x1: ax.max(bx), y1: ay.max(by) };
        }
        _ => {}
    }
    c
}

/// The crop moved by `d` (box fractions).
pub fn moved(crop: Crop, d: Vec2) -> Crop {
    Crop { x0: crop.x0 + d.x, y0: crop.y0 + d.y, x1: crop.x1 + d.x, y1: crop.y1 + d.y }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIM: Dim = Dim { w: 1.0, h: 0.75 };

    #[test]
    fn whole_fits_without_turn_only() {
        assert!(fits(Crop::WHOLE, DIM, 0.0));
        assert!(!fits(Crop::WHOLE, DIM, 0.1));
    }

    #[test]
    fn fit_inside_shrinks_until_it_fits() {
        let c = fit_inside(Crop::WHOLE, DIM, 5f32.to_radians());
        assert!(fits(c, DIM, 5f32.to_radians()));
        assert!(c.width() < 1.0 && c.width() > 0.7, "{c:?}");
        // Centered.
        assert!((c.center() - vec2(0.5, 0.5)).length() < 1e-3);
    }

    #[test]
    fn constrain_stops_at_the_picture() {
        let from = Crop { x0: 0.2, y0: 0.2, x1: 0.8, y1: 0.8 };
        let to = Crop { x0: -0.5, y0: 0.2, x1: 0.8, y1: 0.8 };
        let c = constrain(from, to, DIM, 0.0);
        assert!(c.x0 >= -1e-3 && c.x0 < 0.2);
        assert!(fits(c, DIM, 0.0));
    }

    #[test]
    fn aspect_crop_has_its_ratio_and_fits() {
        for ratio in [1.0, 0.8, 16.0 / 9.0, 9.0 / 16.0] {
            let c = aspect_crop(Crop::WHOLE, DIM, 0.0, ratio);
            assert!(fits(c, DIM, 0.0));
            let got = (c.width() * DIM.w) / (c.height() * DIM.h);
            assert!((got - ratio).abs() < 0.02, "{ratio}: {got}");
        }
    }

    #[test]
    fn hit_prefers_a_corner_then_an_edge_then_the_inside() {
        let r = Rect::from_min_size(vec2(100.0, 100.0), vec2(200.0, 200.0));
        assert_eq!(hit(r, vec2(110.0, 105.0), 30.0, 22.0, true), Some(Handle::Corner(0)));
        assert_eq!(hit(r, vec2(200.0, 110.0), 30.0, 22.0, true), Some(Handle::Edge(1)));
        assert_eq!(hit(r, vec2(200.0, 110.0), 30.0, 22.0, false), Some(Handle::Move));
        assert_eq!(hit(r, vec2(200.0, 200.0), 30.0, 22.0, true), Some(Handle::Move));
        assert_eq!(hit(r, vec2(10.0, 10.0), 30.0, 22.0, true), None);
    }

    #[test]
    fn a_corner_drag_keeps_the_ratio() {
        let c = Crop { x0: 0.25, y0: 0.25, x1: 0.75, y1: 0.75 };
        let d = dragged(c, Handle::Corner(2), vec2(0.9, 0.8), Some(1.0), vec2(0.1, 0.1));
        assert!((d.width() - d.height()).abs() < 1e-4);
        assert!((d.x0 - 0.25).abs() < 1e-4 && (d.y0 - 0.25).abs() < 1e-4);
    }
}
