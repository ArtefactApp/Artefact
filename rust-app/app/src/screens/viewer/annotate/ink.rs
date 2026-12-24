//! Ink as vector paths. A stroke is smoothed once into a [`Path`] in page
//! points; drawing it on a page is a transform of that path, so zooming and
//! scrolling cost no new smoothing, and rust-glass rasterizes each path once
//! per size. A stroke being drawn is cut into chunks as it grows: the chunks
//! that are done keep their paths (and their rasterized tiles), and only the
//! tail is new each frame.

use std::collections::HashMap;

use rust_glass::path::{LineCap, LineJoin, Path, Stroke, Transform};
use rust_glass::prelude::*;

use super::model::AnnotId;

/// Points the tail of a live stroke may grow to before a chunk is frozen.
const TAIL: usize = 56;
/// Points in a frozen chunk.
const CHUNK: usize = 40;

/// The pen: round ends and corners, `width` points wide.
pub fn pen(width: f32) -> Stroke {
    Stroke::new(width.max(0.2)).cap(LineCap::Round).join(LineJoin::Round)
}

/// Where page points go on screen: scaled by `scale`, the page's top left at
/// `origin`.
pub fn page_transform(origin: Vec2, scale: f32) -> Transform {
    Transform::scale(scale).then_translate(origin)
}

fn mid(a: Vec2, b: Vec2) -> Vec2 {
    (a + b) * 0.5
}

/// The smooth path through the controls `a..b` of `p`: each point is the
/// control of a quadratic curve that runs from the middle of the segment
/// before it to the middle of the segment after it. Chunks of one stroke
/// meet exactly. The last point ends the path.
fn chunk(p: &[Vec2], a: usize, b: usize) -> Path {
    let mut path = Path::new();
    if p.is_empty() || a >= p.len() {
        return path;
    }
    if p.len() == 1 {
        // A dot: a zero-length line with round ends.
        path.move_to(p[0]).line_to(p[0] + vec2(0.01, 0.0));
        return path;
    }
    let start = if a == 0 { p[0] } else { mid(p[a - 1], p[a]) };
    path.move_to(start);
    for i in a..b.min(p.len()) {
        if i + 1 < p.len() {
            path.quad_to(p[i], mid(p[i], p[i + 1]));
        } else {
            path.line_to(p[i]);
        }
    }
    path
}

/// The smooth path of a whole stroke.
pub fn smooth(points: &[Vec2]) -> Path {
    chunk(points, 0, points.len())
}

/// Drops points that add nothing: closer than `min` to the one before.
pub fn thin(points: &[Vec2], min: f32) -> Vec<Vec2> {
    let mut out: Vec<Vec2> = Vec::with_capacity(points.len());
    for p in points {
        if out.last().is_none_or(|l| (*l - *p).length() >= min) {
            out.push(*p);
        }
    }
    if let (Some(last), Some(p)) = (out.last(), points.last())
        && last != p
        && out.len() > 1
    {
        out.push(*p);
    }
    out
}

/// A stroke being drawn.
#[derive(Clone, Debug, Default)]
pub struct Live {
    pub points: Vec<Vec2>,
    frozen: Vec<Path>,
    /// Controls that are in frozen chunks.
    frozen_to: usize,
    /// The whole stroke as one path, once it is finished.
    done: Option<Path>,
}

impl Live {
    pub fn new(first: Vec2) -> Self {
        Self { points: vec![first], ..Default::default() }
    }

    pub fn push(&mut self, p: Vec2) {
        self.points.push(p);
        if self.points.len() - self.frozen_to > TAIL {
            let (a, b) = (self.frozen_to, self.frozen_to + CHUNK);
            self.frozen.push(chunk(&self.points, a, b));
            self.frozen_to = b;
        }
    }

    /// Replaces the points (a snapped shape), starting over.
    pub fn set(&mut self, points: Vec<Vec2>) {
        *self = Self { points, ..Default::default() };
    }

    /// The stroke is finished: it becomes one path, built once.
    pub fn finish(&mut self) {
        self.done = Some(smooth(&self.points));
        self.frozen.clear();
    }

    /// The frozen chunks and the tail, to draw in this order.
    pub fn paths(&self) -> (&[Path], Path) {
        (&self.frozen, chunk(&self.points, self.frozen_to, self.points.len()))
    }

    /// Calls `f` with each path of the stroke, in drawing order.
    pub fn each(&self, mut f: impl FnMut(&Path)) {
        if let Some(d) = &self.done {
            f(d);
            return;
        }
        for p in &self.frozen {
            f(p);
        }
        f(&chunk(&self.points, self.frozen_to, self.points.len()));
    }
}

/// The paths of the ink annotations of a document, built once for as long as
/// the document stays as it is.
#[derive(Default)]
pub struct InkCache {
    generation: u64,
    paths: HashMap<AnnotId, Vec<Path>>,
}

impl InkCache {
    /// The paths of the strokes of `id`, built from `strokes` when new.
    pub fn get(&mut self, generation: u64, id: AnnotId, strokes: &[Vec<Vec2>]) -> &[Path] {
        if self.generation != generation {
            self.paths.clear();
            self.generation = generation;
        }
        self.paths.entry(id).or_insert_with(|| strokes.iter().map(|s| smooth(&thin(s, 0.25))).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_stroke_freezes_chunks_and_keeps_its_shape() {
        let mut live = Live::new(vec2(0.0, 0.0));
        for i in 1..400 {
            live.push(vec2(i as f32, (i as f32 * 0.1).sin() * 10.0));
        }
        let (frozen, tail) = live.paths();
        assert!(frozen.len() >= 5, "chunks froze: {}", frozen.len());
        assert!(!tail.is_empty());
        // The chunks and the tail cover what one path would.
        let whole = smooth(&live.points).bounds();
        let mut union = tail.bounds();
        for f in frozen {
            union = union.union(f.bounds());
        }
        assert!((union.max.x - whole.max.x).abs() < 0.5 && (union.min.x - whole.min.x).abs() < 0.5);
    }

    #[test]
    fn thinning_keeps_the_ends() {
        let pts: Vec<Vec2> = (0..100).map(|i| vec2(i as f32 * 0.1, 0.0)).collect();
        let t = thin(&pts, 0.5);
        assert!(t.len() < 40);
        assert_eq!(t.first(), pts.first());
        assert_eq!(t.last(), pts.last());
    }

    #[test]
    fn a_dot_is_drawable() {
        assert!(!smooth(&[vec2(3.0, 3.0)]).is_empty());
    }
}
