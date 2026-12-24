//! Snap to shape: a freehand stroke that is a line, a rectangle, an oval or a
//! polygon becomes the clean shape. Pure maths on page points, ported from the
//! Kotlin app's `ShapeSnap` (same thresholds), with tests.

use rust_glass::prelude::*;

/// A shape the stroke was recognised as.
#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Line(Vec2, Vec2),
    Rectangle(Rect),
    Oval(Rect),
    Polygon(Vec<Vec2>),
}

/// How far apart the points of a straight edge of the outline are.
const EDGE_STEP: f32 = 1.5;
/// Points around an oval's outline.
const OVAL_POINTS: usize = 48;
/// Points a closed stroke is resampled to.
const SAMPLES: usize = 64;

/// The shape `points` (a stroke, in page points) draws, if it draws one.
pub fn recognise(points: &[Vec2]) -> Option<Shape> {
    if points.len() < 2 {
        return None;
    }
    let (min, max) = bounds(points);
    let diag = (max - min).length();
    if diag < 8.0 {
        return None;
    }
    let length = path_length(points);
    let (first, last) = (points[0], *points.last()?);
    let chord = (last - first).length();
    // A line: the ends are nearly as far apart as the path is long, and no
    // point strays from the chord.
    if chord > 0.85 * length {
        let tolerance = (0.06 * chord).max(3.0);
        let straight = points.iter().all(|p| line_distance(*p, first, last) <= tolerance);
        return straight.then_some(Shape::Line(first, last));
    }
    // A closed shape: the ends meet, and the stroke goes round once or more.
    if chord > 0.2 * length || length < 1.5 * diag || max.x - min.x < 4.0 || max.y - min.y < 4.0 {
        return None;
    }
    let ring = resample(points, SAMPLES);
    let corners = corners_of(&ring, diag);
    let bbox = Rect { min, max };
    let rect_error = rectangle_error(&ring, bbox);
    let oval_error = oval_error(&ring, bbox);
    let n = corners.len();
    if n == 4 && rect_error < 0.05 && rect_error < oval_error {
        return Some(Shape::Rectangle(bbox));
    }
    if oval_error < 0.09 && (n > 4 || !(3..=4).contains(&n) || oval_error < 0.7 * rect_error) {
        return Some(Shape::Oval(bbox));
    }
    if (3..=6).contains(&n) && polygon_error(&ring, &corners) < 0.045 * diag {
        return Some(Shape::Polygon(corners));
    }
    None
}

/// The points of the clean stroke for `shape`: straight edges are dotted
/// every 1.5 points so the smoothing of the ink does not bow them.
pub fn outline(shape: &Shape) -> Vec<Vec2> {
    match shape {
        Shape::Line(a, b) => edge(&[*a, *b], false),
        Shape::Rectangle(r) => {
            let corners = [r.min, vec2(r.max.x, r.min.y), r.max, vec2(r.min.x, r.max.y)];
            edge(&corners, true)
        }
        Shape::Oval(r) => {
            let (c, rx, ry) = (r.center(), r.width() * 0.5, r.height() * 0.5);
            (0..=OVAL_POINTS)
                .map(|i| {
                    let a = i as f32 / OVAL_POINTS as f32 * std::f32::consts::TAU;
                    c + vec2(a.cos() * rx, a.sin() * ry)
                })
                .collect()
        }
        Shape::Polygon(p) => edge(p, true),
    }
}

/// The corners dotted along each edge, the last edge back to the first
/// corner when `closed`.
fn edge(corners: &[Vec2], closed: bool) -> Vec<Vec2> {
    let mut out = Vec::new();
    let n = corners.len();
    let edges = if closed { n } else { n.saturating_sub(1) };
    for i in 0..edges {
        let (a, b) = (corners[i], corners[(i + 1) % n]);
        let steps = ((b - a).length() / EDGE_STEP).ceil().max(1.0) as usize;
        for s in 0..steps {
            out.push(a.lerp(b, s as f32 / steps as f32));
        }
    }
    out.push(if closed { corners[0] } else { corners[n - 1] });
    out
}

fn bounds(points: &[Vec2]) -> (Vec2, Vec2) {
    let mut min = Vec2::splat(f32::INFINITY);
    let mut max = Vec2::splat(f32::NEG_INFINITY);
    for p in points {
        min = min.min(*p);
        max = max.max(*p);
    }
    (min, max)
}

fn path_length(points: &[Vec2]) -> f32 {
    points.windows(2).map(|w| (w[1] - w[0]).length()).sum()
}

/// Distance from `p` to the infinite line through `a` and `b`.
fn line_distance(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let len = ab.length();
    if len < 1e-6 {
        return (p - a).length();
    }
    ((p - a).x * ab.y - (p - a).y * ab.x).abs() / len
}

fn segment_distance(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    super::model::segment_distance(p, a, b)
}

/// `n` points spaced evenly along the stroke, closed back to the start (the
/// last is not repeated).
fn resample(points: &[Vec2], n: usize) -> Vec<Vec2> {
    let mut closed: Vec<Vec2> = points.to_vec();
    closed.push(points[0]);
    let total = path_length(&closed);
    let step = total / n as f32;
    let mut out = Vec::with_capacity(n);
    let (mut seg, mut walked) = (0usize, 0.0f32);
    for k in 0..n {
        let want = step * k as f32;
        while seg + 1 < closed.len() - 1 {
            let l = (closed[seg + 1] - closed[seg]).length();
            if walked + l >= want {
                break;
            }
            walked += l;
            seg += 1;
        }
        let l = (closed[seg + 1] - closed[seg]).length().max(1e-6);
        let t = ((want - walked) / l).clamp(0.0, 1.0);
        out.push(closed[seg].lerp(closed[seg + 1], t));
    }
    out
}

/// The corners of a closed ring: Douglas-Peucker at 8 percent of the
/// diagonal, straight-through vertices dropped, close ones merged.
fn corners_of(ring: &[Vec2], diag: f32) -> Vec<Vec2> {
    let n = ring.len();
    // Split the loop where it is far from its start, so both halves are
    // open paths for the simplification.
    let far = (0..n).max_by(|a, b| (ring[*a] - ring[0]).length().total_cmp(&(ring[*b] - ring[0]).length())).unwrap_or(0);
    let tolerance = 0.08 * diag;
    let mut keep = vec![false; n];
    keep[0] = true;
    keep[far] = true;
    let half = |from: usize, to: usize| -> Vec<usize> { (from..=to).map(|i| i % n).collect() };
    dp(ring, &half(0, far), tolerance, &mut keep);
    dp(ring, &half(far, n), tolerance, &mut keep);
    let mut kept: Vec<usize> = (0..n).filter(|i| keep[*i]).collect();
    // A vertex the stroke goes straight through is no corner (the start of
    // the stroke may sit in the middle of an edge).
    loop {
        if kept.len() <= 3 {
            break;
        }
        let m = kept.len();
        let turn = |i: usize| {
            let (a, b, c) = (ring[kept[(i + m - 1) % m]], ring[kept[i]], ring[kept[(i + 1) % m]]);
            let (u, v) = ((b - a).normalized(), (c - b).normalized());
            u.dot(v).clamp(-1.0, 1.0).acos()
        };
        let (weakest, angle) = (0..m).map(|i| (i, turn(i))).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((0, 9.0));
        if angle < 0.5 {
            kept.remove(weakest);
        } else {
            break;
        }
    }
    // Corners close together are one.
    let merge = 0.12 * diag;
    let mut pts: Vec<Vec2> = kept.iter().map(|i| ring[*i]).collect();
    let mut i = 0;
    while pts.len() > 1 && i < pts.len() {
        let j = (i + 1) % pts.len();
        if j != i && (pts[i] - pts[j]).length() < merge {
            let mid = (pts[i] + pts[j]) * 0.5;
            pts[i] = mid;
            pts.remove(j);
            if j < i {
                i -= 1;
            }
        } else {
            i += 1;
        }
    }
    pts
}

/// Douglas-Peucker over `path` (indices into `ring`), marking kept points.
fn dp(ring: &[Vec2], path: &[usize], tolerance: f32, keep: &mut [bool]) {
    if path.len() < 3 {
        return;
    }
    let (a, b) = (ring[path[0]], ring[*path.last().unwrap_or(&path[0])]);
    let mut worst = (0usize, 0.0f32);
    for (k, &i) in path.iter().enumerate().skip(1).take(path.len() - 2) {
        let d = segment_distance(ring[i], a, b);
        if d > worst.1 {
            worst = (k, d);
        }
    }
    if worst.1 > tolerance {
        keep[path[worst.0]] = true;
        dp(ring, &path[..=worst.0], tolerance, keep);
        dp(ring, &path[worst.0..], tolerance, keep);
    }
}

/// Mean distance to the nearest edge of the box, over the box's longer side.
fn rectangle_error(ring: &[Vec2], b: Rect) -> f32 {
    let side = b.width().max(b.height()).max(1e-3);
    let sum: f32 = ring
        .iter()
        .map(|p| {
            let to_edges = [(p.x - b.min.x).abs(), (p.x - b.max.x).abs(), (p.y - b.min.y).abs(), (p.y - b.max.y).abs()];
            to_edges.into_iter().fold(f32::INFINITY, f32::min)
        })
        .sum();
    sum / ring.len() as f32 / side
}

/// Mean distance of the normalised radius from 1 for the inscribed ellipse.
fn oval_error(ring: &[Vec2], b: Rect) -> f32 {
    let (c, rx, ry) = (b.center(), (b.width() * 0.5).max(1e-3), (b.height() * 0.5).max(1e-3));
    let sum: f32 = ring
        .iter()
        .map(|p| {
            let q = vec2((p.x - c.x) / rx, (p.y - c.y) / ry);
            (q.length() - 1.0).abs()
        })
        .sum();
    sum / ring.len() as f32
}

/// Mean distance to the edges of the polygon.
fn polygon_error(ring: &[Vec2], corners: &[Vec2]) -> f32 {
    let n = corners.len();
    let sum: f32 = ring
        .iter()
        .map(|p| (0..n).map(|i| segment_distance(*p, corners[i], corners[(i + 1) % n])).fold(f32::INFINITY, f32::min))
        .sum();
    sum / ring.len() as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn along(corners: &[Vec2], per_edge: usize, closed: bool) -> Vec<Vec2> {
        let n = corners.len();
        let mut out = Vec::new();
        let edges = if closed { n } else { n - 1 };
        for i in 0..edges {
            for s in 0..per_edge {
                out.push(corners[i].lerp(corners[(i + 1) % n], s as f32 / per_edge as f32));
            }
        }
        out.push(corners[if closed { 0 } else { n - 1 }]);
        out
    }

    /// A little hand wobble, deterministic.
    fn wobble(points: Vec<Vec2>, amount: f32) -> Vec<Vec2> {
        points
            .into_iter()
            .enumerate()
            .map(|(i, p)| p + vec2((i as f32 * 1.7).sin(), (i as f32 * 2.3).cos()) * amount)
            .collect()
    }

    #[test]
    fn a_straight_stroke_is_a_line() {
        let s = wobble(along(&[vec2(10.0, 10.0), vec2(200.0, 40.0)], 40, false), 0.8);
        assert!(matches!(recognise(&s), Some(Shape::Line(..))));
    }

    #[test]
    fn a_curved_stroke_stays_freehand() {
        let s: Vec<Vec2> = (0..60)
            .map(|i| {
                let t = i as f32 / 59.0;
                vec2(t * 200.0, (t * std::f32::consts::PI).sin() * 70.0)
            })
            .collect();
        assert_eq!(recognise(&s), None);
    }

    #[test]
    fn a_rectangle_snaps_to_its_box() {
        let corners = [vec2(20.0, 20.0), vec2(220.0, 20.0), vec2(220.0, 120.0), vec2(20.0, 120.0)];
        let s = wobble(along(&corners, 20, true), 1.2);
        match recognise(&s) {
            Some(Shape::Rectangle(r)) => {
                assert!((r.min - vec2(20.0, 20.0)).length() < 4.0 && (r.max - vec2(220.0, 120.0)).length() < 4.0)
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_rectangle_started_mid_edge_still_snaps() {
        let corners = [vec2(120.0, 20.0), vec2(220.0, 20.0), vec2(220.0, 120.0), vec2(20.0, 120.0), vec2(20.0, 20.0)];
        let s = wobble(along(&corners, 20, true), 1.0);
        assert!(matches!(recognise(&s), Some(Shape::Rectangle(_))), "{:?}", recognise(&s));
    }

    #[test]
    fn a_circle_snaps_to_an_oval() {
        let s: Vec<Vec2> = (0..=48)
            .map(|i| {
                let a = i as f32 / 48.0 * std::f32::consts::TAU;
                vec2(150.0 + a.cos() * 80.0, 150.0 + a.sin() * 50.0)
            })
            .collect();
        assert!(matches!(recognise(&wobble(s, 1.0)), Some(Shape::Oval(_))));
    }

    #[test]
    fn a_triangle_snaps_to_a_polygon() {
        let corners = [vec2(100.0, 20.0), vec2(200.0, 160.0), vec2(10.0, 150.0)];
        let s = wobble(along(&corners, 30, true), 1.0);
        match recognise(&s) {
            Some(Shape::Polygon(p)) => assert_eq!(p.len(), 3),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn dots_and_ticks_never_snap() {
        assert_eq!(recognise(&[vec2(1.0, 1.0), vec2(3.0, 2.0)]), None);
        assert_eq!(recognise(&[vec2(1.0, 1.0)]), None);
    }

    #[test]
    fn a_scribble_stays_a_scribble() {
        let s: Vec<Vec2> = (0..80)
            .map(|i| vec2((i as f32 * 0.9).sin() * 60.0 + 80.0, (i as f32 * 0.37).cos() * 40.0 + 60.0 + i as f32))
            .collect();
        assert_eq!(recognise(&s), None);
    }

    #[test]
    fn the_outline_of_a_rectangle_is_dotted_and_closed() {
        let o = outline(&Shape::Rectangle(Rect { min: vec2(0.0, 0.0), max: vec2(30.0, 15.0) }));
        assert_eq!(o.first(), o.last());
        assert!(o.windows(2).all(|w| (w[1] - w[0]).length() <= EDGE_STEP + 1e-3));
        assert_eq!(outline(&Shape::Oval(Rect { min: vec2(0.0, 0.0), max: vec2(30.0, 15.0) })).len(), OVAL_POINTS + 1);
    }
}
