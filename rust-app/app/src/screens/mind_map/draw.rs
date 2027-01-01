//! Painting of the canvas: the dot grid, the branches and the ideas.
//!
//! Everything is placed through the canvas (`to_screen`) and sized by its
//! scale. The ideas are one piece of glass with a tint per idea; their words
//! are drawn over it at the zoom of the canvas.

use rust_glass::Painter;
use rust_glass::path::{FillRule, Path, Transform};
use rust_glass::prelude::*;
use rust_glass::widgets::button::tinted;

use super::layout::{BADGE_RADIUS, Layout, Placed};
use super::model::MapLayout;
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
    /// The ideas holding the words looked for, ringed.
    pub found: &'a [usize],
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
pub fn widths(depth: u32) -> (f32, f32) {
    match depth {
        0 | 1 => (8.0, 3.0),
        2 => (3.8, 2.0),
        _ => (2.6, 1.5),
    }
}

/// How many points of each edge of a branch the outline passes through.
const RIBBON_STEPS: usize = 14;

/// The outline of a branch along the cubic from the origin through `c1` and
/// `c2` to `to`, in map units: `w0` thick at its start and `w1` at its end,
/// with a round cap at each. Each side is a smooth cubic curve through
/// points offset from the centre line, so the taper has no corners.
pub fn ribbon(c1: Vec2, c2: Vec2, to: Vec2, w0: f32, w1: f32) -> Path {
    let at = |t: f32| {
        let u = 1.0 - t;
        c1 * (3.0 * u * u * t) + c2 * (3.0 * u * t * t) + to * (t * t * t)
    };
    let chord = if to.length() > 0.001 { to.normalized() } else { vec2(1.0, 0.0) };
    let along = |t: f32| {
        let u = 1.0 - t;
        let d = c1 * (3.0 * u * u) + (c2 - c1) * (6.0 * u * t) + (to - c2) * (3.0 * t * t);
        if d.length() > 0.001 { d.normalized() } else { chord }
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

/// One branch as the layout draws it: where it starts, its two handles and
/// where it ends, in map units, and how thick it is at each end.
#[derive(Clone, Copy, Debug)]
pub struct Branch {
    pub from: Vec2,
    pub c1: Vec2,
    pub c2: Vec2,
    pub to: Vec2,
    pub w0: f32,
    pub w1: f32,
}

/// The branch to idea `i` from its parent, in each layout's own way:
/// sideways S-curves, down from the parent, elbows from its edge, a line
/// from stop to stop, or straight spokes out of the middle (Kotlin `drawMind`).
pub fn branch_of(layout: &Layout, i: usize) -> Option<Branch> {
    let node = &layout.nodes[i];
    let parent = &layout.nodes[node.parent?];
    let (w0, w1) = widths(node.depth);
    let (p, r) = (parent.rect, node.rect);
    let rtl = layout.rtl;
    let elbow_x = if rtl { p.max.x - (16.0f32).min(p.width() * 0.5) } else { p.min.x + (16.0f32).min(p.width() * 0.5) };
    let s_curve = |a: Vec2, b: Vec2, w0: f32, w1: f32| {
        let mx = (a.x + b.x) * 0.5;
        Branch { from: a, c1: vec2(mx, a.y), c2: vec2(mx, b.y), to: b, w0, w1 }
    };
    Some(match layout.kind {
        MapLayout::Org => {
            let my = (p.max.y + r.min.y) * 0.5;
            Branch {
                from: vec2(p.center().x, p.max.y),
                c1: vec2(p.center().x, my),
                c2: vec2(r.center().x, my),
                to: vec2(r.center().x, r.min.y),
                w0,
                w1,
            }
        }
        MapLayout::Tree => elbow(p, r, elbow_x, rtl, w0, w1),
        MapLayout::Timeline if node.depth >= 2 => elbow(p, r, elbow_x, rtl, w0, w1),
        MapLayout::Timeline => {
            // The line runs from stop to stop: from the one before, or from the centre.
            let before = node.place.checked_sub(1).and_then(|k| layout.kids[node.parent?].get(k).copied());
            let from = before.map_or(p, |b| layout.nodes[b].rect);
            let x0 = if rtl { from.min.x } else { from.max.x };
            let x1 = if rtl { r.max.x } else { r.min.x };
            let a = if before.is_none() { w0 } else { w1 * 1.6 };
            s_curve(vec2(x0, from.center().y), vec2(x1, r.center().y), a, w1 * 1.6)
        }
        MapLayout::Radial => {
            let (a, b) = (p.center(), r.center());
            Branch { from: a, c1: a + (b - a) / 3.0, c2: a + (b - a) * (2.0 / 3.0), to: b, w0, w1 }
        }
        MapLayout::Balanced | MapLayout::Logic => {
            let right = r.center().x >= p.center().x;
            let side = if right { 1.0 } else { -1.0 };
            let x0 = if parent.parent.is_none() {
                p.center().x + side * 0.3 * p.width()
            } else if right {
                p.max.x
            } else {
                p.min.x
            };
            let x1 = if right { r.min.x } else { r.max.x };
            s_curve(vec2(x0, p.center().y), vec2(x1, r.center().y), w0, w1)
        }
    })
}

fn elbow(p: Rect, r: Rect, elbow_x: f32, rtl: bool, w0: f32, w1: f32) -> Branch {
    let below = r.center().y > p.center().y;
    let y0 = if below { p.max.y } else { p.min.y };
    let x1 = if rtl { r.max.x } else { r.min.x };
    let corner = vec2(elbow_x, r.center().y);
    Branch { from: vec2(elbow_x, y0), c1: corner, c2: corner, to: vec2(x1, r.center().y), w0, w1 }
}

/// One branch at the canvas's `scale`, its start at the screen point
/// `from`. The only place that knows how a branch is painted. The path is
/// the same while the map is only panned or zoomed, so it is rasterized once.
fn branch(p: &mut Painter, from: Vec2, b: &Branch, scale: f32, color: Color) {
    let (c1, c2, to) = (b.c1 - b.from, b.c2 - b.from, b.to - b.from);
    let w0 = b.w0.max(0.8 / scale);
    let w1 = b.w1.max(0.8 / scale);
    let path = ribbon(c1, c2, to, w0, w1);
    p.fill_path_transformed(&path, Transform::scale(scale).then_translate(from), FillRule::NonZero, color);
}

/// Every branch, from the parent to the idea.
pub fn branches(ui: &mut Ui, scene: &Scene) {
    let (canvas, layout) = (scene.canvas, scene.layout);
    let reach = scene.view.expand(40.0);
    let mut p = ui.painter();
    for &i in &layout.order {
        let Some(b) = branch_of(layout, i) else { continue };
        let (from, to) = (canvas.to_screen(b.from), canvas.to_screen(b.to));
        if !(Rect { min: from.min(to), max: from.max(to) }).expand(8.0).intersects(&reach) {
            continue;
        }
        branch(&mut p, from, &b, canvas.scale, layout.nodes[i].colour);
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
        } else if scene.found.contains(&i) {
            marks.push((r.expand(grow), ring, Color::ORANGE, (2.5 * s).max(2.0)));
        }
        let tone = match node.depth {
            0 => paper,
            1 => on_colour(node.colour),
            _ => plain_text,
        };
        if let Some(text) = &node.text {
            let colour = if node.blank {
                tone.fade(0.5)
            } else {
                node.look.ink.map_or(tone, Color::hex)
            };
            words.push((i, r, text.clone(), colour));
        }
    }
    let mut p = ui.painter();
    for (r, c, color, w) in marks {
        p.stroke(r, c, w, color);
    }
    for (i, r, text, color) in words {
        let node = &layout.nodes[i];
        let centre = r.center();
        let k = if lifted_pass { s * (1.0 + 0.06 * scene.lift) } else { s };
        let at = |v: Vec2| centre + (v - text.size * 0.5) * k;
        let e = &node.look;
        if !node.blank
            && let Some(mark) = e.mark
        {
            for l in &node.lines {
                let a = at(vec2(l[0] - 2.0, l[2] + l[3] * 0.08));
                let b = at(vec2(l[1] + 2.0, l[2] + l[3] * 0.94));
                p.fill(Rect { min: a, max: b }, Corner::Radius(3.0 * k), Color::hex(mark));
            }
        }
        // On a highlight the words keep their own colour unless it is pale.
        let color = if !node.blank && e.mark.is_some() && e.ink.is_none() { Color::gray(0.1) } else { color };
        p.text_scaled(centre - text.size * 0.5, &text, color, k, centre);
        if !node.blank {
            let thick = (text.font_size * 0.07).max(1.0) * k;
            for l in &node.lines {
                for (on, y) in [(e.underline, 0.90), (e.strike, 0.55)] {
                    if on {
                        let a = at(vec2(l[0], l[2] + l[3] * y));
                        let b = at(vec2(l[1], l[2] + l[3] * y));
                        p.line(a, b, thick, color);
                    }
                }
            }
        }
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
