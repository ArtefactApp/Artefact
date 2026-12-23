//! Painting of the canvas: the dot grid, the branches and the ideas.
//!
//! Everything is placed through the canvas (`to_screen`) and sized by its
//! scale. The ideas are one piece of glass with a tint per idea; their words
//! are drawn over it at the zoom of the canvas.

use rust_glass::Painter;
use rust_glass::path::{FillRule, Path, Transform};
use rust_glass::prelude::*;
use rust_glass::widgets::button::tinted;

use super::model::{BADGE_RADIUS, Layout, Placed};
use crate::kit::canvas::Canvas;

/// What to draw.
pub struct Scene<'a> {
    pub layout: &'a Layout,
    pub canvas: &'a Canvas,
    /// The canvas on screen: nothing is drawn outside it.
    pub view: Rect,
    pub selected: Option<usize>,
    /// The idea a dragged one would be dropped on.
    pub target: Option<usize>,
    /// The idea being carried: drawn last, lifted by `lift`.
    pub lifted: Option<usize>,
    /// How far it is lifted, from 0 to 1.
    pub lift: f32,
}

/// The ink of the dots, the branches' outline and the like: the theme's text.
fn ink(ctx: &Context) -> Color {
    Surface::Content { dark: ctx.theme.dark }.text_color()
}

/// A grid of dots that moves with the canvas. Its spacing doubles while the
/// map is zoomed out so far that the dots would crowd.
pub fn dots(ui: &mut Ui, canvas: &Canvas, view: Rect) {
    let mut step = 26.0 * canvas.scale;
    while step < 14.0 {
        step *= 2.0;
    }
    let color = ink(ui.ctx).alpha(0.16);
    let x0 = view.min.x + (canvas.pan.x - view.min.x).rem_euclid(step);
    let y0 = view.min.y + (canvas.pan.y - view.min.y).rem_euclid(step);
    let mut p = ui.painter();
    let mut y = y0;
    while y < view.max.y {
        let mut x = x0;
        while x < view.max.x {
            p.fill(Rect::from_center_size(vec2(x, y), Vec2::splat(2.4)), Corner::Capsule, color);
            x += step;
        }
        y += step;
    }
}

/// How thick a branch is where it leaves its parent and where it ends, in
/// map units, by the depth of the idea it leads to.
fn widths(depth: u32) -> (f32, f32) {
    match depth {
        0 | 1 => (8.0, 3.0),
        2 => (3.8, 2.0),
        _ => (2.6, 1.5),
    }
}

/// How many points of each edge of a branch the outline passes through.
const RIBBON_STEPS: usize = 14;

/// The outline of a branch from the origin to `to`, in map units: the curve
/// leaves and arrives level, `w0` thick at its start and `w1` at its end,
/// with a round cap at each. Each side is a smooth cubic curve through
/// points offset from the centre line, so the taper has no corners.
fn ribbon(to: Vec2, w0: f32, w1: f32) -> Path {
    let mid = to.x * 0.5;
    // The centre line, a cubic whose inner points sit at the middle x, and
    // the way it points.
    let at = |t: f32| {
        let u = 1.0 - t;
        let (b, c, d) = (3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
        vec2((b + c) * mid + d * to.x, (c + d) * to.y)
    };
    let along = |t: f32| {
        let u = 1.0 - t;
        vec2(3.0 * (u * u + t * t) * mid, 6.0 * u * t * to.y).normalized()
    };
    let n = RIBBON_STEPS;
    let mut left = Vec::with_capacity(n + 1);
    let mut right = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let (c, d) = (at(t), along(t));
        let normal = vec2(-d.y, d.x);
        let half = (w0 + (w1 - w0) * t) * 0.5;
        left.push(c + normal * half);
        right.push(c - normal * half);
    }
    // A cubic through each pair of neighbours, leaning on the ones around.
    let smooth = |path: &mut Path, pts: &[Vec2]| {
        for i in 0..pts.len() - 1 {
            let before = pts[i.saturating_sub(1)];
            let after = pts[(i + 2).min(pts.len() - 1)];
            path.cubic_to(
                pts[i] + (pts[i + 1] - before) / 6.0,
                pts[i + 1] - (after - pts[i]) / 6.0,
                pts[i + 1],
            );
        }
    };
    let angle = |v: Vec2| v.y.atan2(v.x);
    let (d0, d1) = (along(0.0), along(1.0));
    let mut path = Path::new();
    path.move_to(left[0]);
    smooth(&mut path, &left);
    // The end cap: round the corner from the left edge to the right.
    path.arc(at(1.0), w1 * 0.5, angle(vec2(-d1.y, d1.x)), -std::f32::consts::PI);
    let back: Vec<Vec2> = right.iter().rev().copied().collect();
    smooth(&mut path, &back);
    path.arc(at(0.0), w0 * 0.5, angle(vec2(d0.y, -d0.x)), -std::f32::consts::PI);
    path.close();
    path
}

/// One branch: from the screen point `from`, `delta` further in map units,
/// drawn at `scale`. The only place that knows how a branch is drawn. The
/// path is the same while the map is only panned or zoomed, so it is
/// rasterized once.
fn branch(p: &mut Painter, from: Vec2, delta: Vec2, scale: f32, w0: f32, w1: f32, color: Color) {
    if delta.x.abs() < 1.0 {
        // Straight up or down: a plain line.
        p.line(from, from + delta * scale, ((w0 + w1) * 0.5 * scale).max(0.8), color);
        return;
    }
    let path = ribbon(delta, w0.max(0.8 / scale), w1.max(0.8 / scale));
    p.fill_path_transformed(&path, Transform::scale(scale).then_translate(from), FillRule::NonZero, color);
}

/// Every branch, from the parent to the idea.
pub fn branches(ui: &mut Ui, scene: &Scene) {
    let (canvas, layout) = (scene.canvas, scene.layout);
    let reach = scene.view.expand(40.0);
    let mut p = ui.painter();
    for &i in &layout.order {
        let node = &layout.nodes[i];
        let Some(parent) = node.parent.map(|q| &layout.nodes[q]) else { continue };
        let side = if node.side < 0 { -1.0 } else { 1.0 };
        let start_x = if parent.parent.is_none() {
            parent.rect.center().x + side * 0.3 * parent.rect.width()
        } else if side > 0.0 {
            parent.rect.max.x
        } else {
            parent.rect.min.x
        };
        let end_x = if side > 0.0 { node.rect.min.x } else { node.rect.max.x };
        let start = vec2(start_x, parent.rect.center().y);
        let end = vec2(end_x, node.rect.center().y);
        let (from, to) = (canvas.to_screen(start), canvas.to_screen(end));
        if !(Rect { min: from.min(to), max: from.max(to) }).intersects(&reach) {
            continue;
        }
        let (w0, w1) = widths(node.depth);
        branch(&mut p, from, end - start, canvas.scale, w0, w1, node.colour);
    }
}

fn corner(node: &Placed, r: Rect, scale: f32) -> Corner {
    Corner::Radius((node.radius * scale).min(r.height() * 0.5))
}

/// Text on a tinted idea: white, or dark on a pale colour.
fn on_colour(c: Color) -> Color {
    if c.luma() > 0.62 { Color::gray(0.1) } else { Color::WHITE }
}

/// The ideas: glass, words, the ring of the selection, the badges of folds.
pub fn ideas(ui: &mut Ui, scene: &Scene, id: Id) {
    for lifted_pass in [false, true] {
        pass(ui, scene, id.with(lifted_pass), lifted_pass);
    }
    badges(ui, scene);
}

fn pass(ui: &mut Ui, scene: &Scene, id: Id, lifted_pass: bool) {
    let (canvas, layout) = (scene.canvas, scene.layout);
    let s = canvas.scale;
    let reach = scene.view.expand(60.0);
    let dark = ui.ctx.theme.dark;
    let text_tone = ink(ui.ctx);
    let paper = ui.ctx.theme.background_color();
    // One look of glass for every idea; each idea brings its own tint.
    let mut material = tinted(ui.ctx.theme.regular, Color::WHITE);
    material.tint = None;

    // The ideas of this pass, as they are on screen.
    let mut shown: Vec<(usize, Rect)> = Vec::new();
    for &i in &layout.order {
        if (scene.lifted == Some(i)) != lifted_pass {
            continue;
        }
        let mut r = canvas.rect_to_screen(layout.nodes[i].rect);
        if lifted_pass {
            r = r.scale_from_center(1.0 + 0.06 * scene.lift, 1.0 + 0.06 * scene.lift);
        }
        if r.intersects(&reach) {
            shown.push((i, r));
        }
    }
    if shown.is_empty() {
        return;
    }

    // What is under the glass: a soft shade, and for the plain ideas a card.
    {
        let mut p = ui.painter();
        for &(i, r) in &shown {
            let node = &layout.nodes[i];
            let c = corner(node, r, s);
            let (dy, soft, a) = if lifted_pass {
                let k = scene.lift;
                (2.0 * s + 4.0 * k, 6.0 * s + 6.0 * k, 0.10 + 0.10 * k)
            } else {
                (2.0 * s, 6.0 * s, 0.10)
            };
            p.shadow(r.translate(vec2(0.0, dy)), c, soft, Color::black(a));
            if node.depth >= 2 {
                p.fill(r, c, if dark { Color::black(0.30) } else { Color::white(0.62) });
            }
        }
    }

    let shapes: Vec<GlassShape> = shown
        .iter()
        .map(|&(i, r)| {
            let node = &layout.nodes[i];
            let tint = match node.depth {
                0 => Some(text_tone.alpha(0.90)),
                1 => Some(node.colour.alpha(0.90)),
                _ => None,
            };
            GlassShape::new(r, corner(node, r, s)).tint(tint)
        })
        .collect();
    let mut glass = Glass::group(shapes, material).fuse(0.5);
    let backdrop = ui.ctx.prepare_glass(id, &mut glass, false);
    let plain_text = backdrop.surface().text_color();
    ui.painter().glass(&glass);

    // Rings, then the words.
    let accent = ui.ctx.theme.accent;
    let mut marks: Vec<(Rect, Corner, Color, f32)> = Vec::new();
    let mut words = Vec::new();
    for &(i, r) in &shown {
        let node = &layout.nodes[i];
        let c = corner(node, r, s);
        if node.depth >= 2 {
            marks.push((r, c, node.colour.alpha(0.85), (1.6 * s).max(1.0)));
        }
        let grow = 5.0 * s;
        let ring = Corner::Radius((node.radius * s + grow).min((r.height() + 2.0 * grow) * 0.5));
        if scene.target == Some(i) {
            marks.push((r.expand(grow), ring, Color::GREEN, (2.5 * s).max(2.0)));
        } else if scene.selected == Some(i) {
            marks.push((r.expand(grow), ring, accent, (2.5 * s).max(2.0)));
        }
        let tone = match node.depth {
            0 => paper,
            1 => on_colour(node.colour),
            _ => plain_text,
        };
        if let Some(text) = &node.text {
            words.push((r, text.clone(), if node.blank { tone.fade(0.5) } else { tone }));
        }
    }
    let mut p = ui.painter();
    for (r, c, color, w) in marks {
        p.stroke(r, c, w, color);
    }
    for (r, text, color) in words {
        let centre = r.center();
        let k = if lifted_pass { s * (1.0 + 0.06 * scene.lift) } else { s };
        p.text_scaled(centre - text.size * 0.5, &text, color, k, centre);
    }
}

/// The count on a folded idea, on the outer edge of its box.
fn badges(ui: &mut Ui, scene: &Scene) {
    let (canvas, layout) = (scene.canvas, scene.layout);
    let s = canvas.scale;
    let reach = scene.view.expand(40.0);
    let paper = ui.ctx.theme.background_color();
    let mut items = Vec::new();
    for &i in &layout.order {
        let node = &layout.nodes[i];
        if !node.folded {
            continue;
        }
        let c = canvas.to_screen(layout.badge_centre(i));
        if !reach.contains(c) {
            continue;
        }
        let label = if node.hidden > 99 { "99+".to_string() } else { node.hidden.to_string() };
        let text = ui.layout_text(&label, &TextStyle::new(11.0).weight(Weight::Bold));
        items.push((c, node.colour, text));
    }
    let mut p = ui.painter();
    for (c, colour, text) in items {
        let radius = (BADGE_RADIUS * s).max(9.0);
        let disc = Rect::from_center_size(c, Vec2::splat(radius * 2.0));
        p.fill(disc, Corner::Capsule, colour);
        p.stroke(disc, Corner::Capsule, 2.0, paper);
        let k = (radius / BADGE_RADIUS).clamp(0.8, 1.6);
        p.text_scaled(c - text.size * 0.5, &text, on_colour(colour), k, c);
    }
}

/// How far `fit` may zoom: out to a quarter, in to one and a quarter.
pub const FIT: (f32, f32) = (0.25, 1.25);
