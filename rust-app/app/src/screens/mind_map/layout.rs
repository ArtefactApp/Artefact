//! The layout that turns a map into boxes on the canvas, in any of Kotlin's
//! six ways (`layoutMind`, `layoutOrg`, `layoutTree`, `layoutTimeline`,
//! `layoutRadial`), mirrored for a map that reads right to left, and each
//! idea's words set in its own style.

use std::f32::consts::PI;
use std::rc::Rc;

use rust_glass::prelude::*;
use rust_glass::text::TextLayout;

use super::model::{Extra, MapLayout, Work, children_lists, descendants, reads_rtl};
use crate::mock::MindMap;

/// The most lines an idea's text takes.
const MAX_LINES: u16 = 6;

/// One idea placed on the canvas, in map space.
#[derive(Clone, Debug)]
pub struct Placed {
    /// Not under a folded idea.
    pub shown: bool,
    pub depth: u32,
    /// -1 left of the centre, 1 right of it, 0 the centre.
    pub side: i8,
    pub rect: Rect,
    pub text: Option<Rc<TextLayout>>,
    /// The lines of the words, (left, right, top, height) from the text's
    /// top left: for an underline, a strike and a highlight. Empty when the
    /// idea has none of those.
    pub lines: Vec<[f32; 4]>,
    /// Its words are empty: the hint is shown.
    pub blank: bool,
    pub folded: bool,
    /// How many ideas are under it, for the fold badge.
    pub hidden: usize,
    pub colour: Color,
    pub radius: f32,
    pub parent: Option<usize>,
    pub has_kids: bool,
    /// How its words are set.
    pub look: Extra,
    /// Its place among its parent's shown ideas.
    pub place: usize,
}

impl Default for Placed {
    fn default() -> Self {
        Self {
            shown: false,
            depth: 0,
            side: 0,
            rect: Rect::default(),
            text: None,
            lines: Vec::new(),
            blank: false,
            folded: false,
            hidden: 0,
            colour: Color::WHITE,
            radius: 0.0,
            parent: None,
            has_kids: false,
            look: Extra::default(),
            place: 0,
        }
    }
}

/// The map placed: every idea's box, the order they are drawn in, and the
/// bounds of it all.
#[derive(Default)]
pub struct Layout {
    pub nodes: Vec<Placed>,
    pub order: Vec<usize>,
    pub bounds: Rect,
    /// How it was set out, for the branches.
    pub kind: MapLayout,
    /// It reads right to left: mirrored.
    pub rtl: bool,
    /// Each shown idea's shown ideas, in order.
    pub kids: Vec<Vec<usize>>,
}

/// How the ideas of one depth are set.
struct Look {
    size: f32,
    weight: Weight,
    max_width: f32,
    pad: Vec2,
    min_width: f32,
    radius: f32,
}

fn look(ctx: &Context, depth: u32) -> Look {
    let (body, title) = (ctx.theme.body_size, ctx.theme.title_size);
    match depth {
        0 => Look {
            size: title - 3.0,
            weight: Weight::Bold,
            max_width: 240.0,
            pad: vec2(26.0, 16.0),
            min_width: 96.0,
            radius: 26.0,
        },
        1 => Look {
            size: body + 2.0,
            weight: Weight::Semibold,
            max_width: 210.0,
            pad: vec2(18.0, 11.0),
            min_width: 56.0,
            radius: 18.0,
        },
        _ => Look {
            size: body,
            weight: Weight::Medium,
            max_width: 210.0,
            pad: vec2(14.0, 9.0),
            min_width: 56.0,
            radius: 13.0,
        },
    }
}

/// The room between the ideas of the centre, and between all others.
const GAP_CENTRE: f32 = 24.0;
const GAP: f32 = 12.0;
/// How far an idea stands from its parent's edge.
const REACH_FIRST: f32 = 64.0;
const REACH: f32 = 40.0;
/// Half the width of the fold badge, for the bounds.
pub const BADGE_RADIUS: f32 = 11.0;

/// The words of an idea in its style: the layout, and its lines when it has
/// a line or a highlight.
pub fn words(ctx: &mut Context, text: &str, depth: u32, e: &Extra, rtl: bool) -> (Rc<TextLayout>, Vec<[f32; 4]>) {
    let l = look(ctx, depth);
    let weight = match e.bold {
        None => l.weight,
        Some(true) => Weight::ExtraBold,
        Some(false) => Weight::Regular,
    };
    let size = l.size * e.size;
    let mut style = TextStyle::new(size).weight(weight);
    if e.italic {
        style = style.italic();
    }
    let max = l.max_width * e.size.max(1.0);
    let flat = ctx.text.layout(text, &style);
    let text_layout = if flat.size.x <= max {
        flat
    } else {
        let align = match (e.align, rtl) {
            (0, _) => TextAlign::Center,
            (-1, false) | (1, true) => TextAlign::Left,
            _ => TextAlign::Right,
        };
        ctx.text.layout(text, &style.wrap(max).align(align).max_lines(MAX_LINES))
    };
    let lines = if e.underline || e.strike || e.mark.is_some() { line_spans(&text_layout, text) } else { Vec::new() };
    (text_layout, lines)
}

/// The lines of a laid out text, from its carets.
fn line_spans(t: &TextLayout, text: &str) -> Vec<[f32; 4]> {
    let mut out: Vec<[f32; 4]> = Vec::new();
    let stops = text.char_indices().map(|(i, _)| i).chain(std::iter::once(text.len()));
    for i in stops {
        let (x, top, h) = t.caret(i);
        match out.last_mut() {
            Some(l) if (l[2] - top).abs() < 0.5 => {
                l[0] = l[0].min(x);
                l[1] = l[1].max(x);
            }
            _ => out.push([x, x, top, h]),
        }
    }
    out.retain(|l| l[1] - l[0] > 0.5);
    out
}

/// What the placing works on.
struct Sizes {
    size: Vec<Vec2>,
    rect: Vec<Rect>,
    side: Vec<i8>,
    depth: Vec<u32>,
    kids: Vec<Vec<usize>>,
}

impl Sizes {
    fn put(&mut self, i: usize, left: f32, top: f32, side: i8) {
        self.rect[i] = Rect::from_min_size(vec2(left, top), self.size[i]);
        self.side[i] = side;
    }
}

impl Layout {
    /// Places every idea of `map`. Words are measured in the theme's type;
    /// a blank idea is measured as its hint.
    pub fn new(ctx: &mut Context, map: &MindMap, work: &Work) -> Layout {
        let n = map.nodes.len();
        if n == 0 {
            return Layout::default();
        }
        let all_kids = children_lists(&map.nodes);
        let extra = |i: usize| work.extras.get(i).copied().unwrap_or_default();
        let rtl = reads_rtl(map, work.direction);
        let kind = work.layout;

        // Which ideas are shown, how deep, and the order they are drawn in.
        let mut nodes = vec![Placed::default(); n];
        let mut order = Vec::with_capacity(n);
        let mut kids = vec![Vec::new(); n];
        let mut stack = vec![(0usize, 0u32)];
        while let Some((i, d)) = stack.pop() {
            if nodes[i].shown {
                continue;
            }
            nodes[i].shown = true;
            nodes[i].depth = d;
            order.push(i);
            if extra(i).collapsed {
                continue;
            }
            let shown: Vec<usize> = all_kids[i].iter().copied().filter(|&k| !nodes[k].shown).collect();
            for (p, &k) in shown.iter().enumerate() {
                nodes[k].place = p;
            }
            for &k in shown.iter().rev() {
                stack.push((k, d + 1));
            }
            kids[i] = shown;
        }

        // Measure: the words in a box.
        let mut size = vec![Vec2::ZERO; n];
        for &i in &order {
            let depth = nodes[i].depth;
            let l = look(ctx, depth);
            let e = extra(i);
            let blank = map.nodes[i].text.trim().is_empty();
            let shown = if blank {
                if i == 0 { crate::i18n::tr("mindmap_root_hint") } else { crate::i18n::tr("mindmap_node_hint") }
            } else {
                map.nodes[i].text.as_str()
            };
            let styled = if blank { Extra { size: e.size, ..Extra::default() } } else { e };
            let (text, lines) = words(ctx, shown, depth, &styled, rtl);
            let w = (text.size.x.ceil() + 2.0 * l.pad.x).max(l.min_width);
            let h = text.size.y + 2.0 * l.pad.y;
            size[i] = vec2(w, h);
            let hidden = if e.collapsed { descendants(&map.nodes, i).len() } else { 0 };
            let p = &mut nodes[i];
            p.text = Some(text);
            p.lines = lines;
            p.blank = blank;
            p.folded = hidden > 0;
            p.hidden = hidden;
            p.has_kids = !all_kids[i].is_empty();
            p.parent = map.nodes[i].parent;
            p.colour = Color::hex(map.nodes[i].color);
            p.radius = (h * 0.5).min(l.radius);
            p.look = e;
        }

        let mut s = Sizes {
            rect: vec![Rect::default(); n],
            side: vec![0; n],
            depth: nodes.iter().map(|p| p.depth).collect(),
            kids,
            size,
        };
        s.rect[0] = Rect::from_center_size(Vec2::ZERO, s.size[0]);
        match kind {
            MapLayout::Balanced | MapLayout::Logic => {
                let one_sided = kind == MapLayout::Logic;
                let side_of = |c: usize| -> i8 { if one_sided || map.nodes[c].side >= 0 { 1 } else { -1 } };
                balanced(&mut s, &order, &side_of);
            }
            MapLayout::Org => org(&mut s),
            MapLayout::Tree => tree(&mut s),
            MapLayout::Timeline => timeline(&mut s),
            MapLayout::Radial => radial(&mut s, &order),
        }

        // Right to left: the whole map mirrored, so its branches grow to
        // the left. Dragged offsets are the screen's, so they come after.
        if rtl {
            for &i in &order {
                let r = s.rect[i];
                s.rect[i] = Rect::from_min_size(vec2(-r.max.x, r.min.y), r.size());
                s.side[i] = -s.side[i];
            }
        }

        // Drag offsets carry down the branch.
        let mut off = vec![Vec2::ZERO; n];
        for &i in &order {
            let own = if i == 0 { Vec2::ZERO } else { vec2(extra(i).dx, extra(i).dy) };
            let up = nodes[i].parent.map_or(Vec2::ZERO, |p| off[p]);
            off[i] = up + own;
            nodes[i].rect = s.rect[i].translate(off[i]);
            nodes[i].side = s.side[i];
        }

        let mut bounds = Rect::NOTHING;
        for &i in &order {
            bounds = bounds.union(nodes[i].rect);
        }
        let mut out = Layout { nodes, order, bounds, kind, rtl, kids: s.kids };
        for i in out.order.clone() {
            if out.nodes[i].folded {
                let c = out.badge_centre(i);
                out.bounds =
                    out.bounds.union(Rect::from_center_size(c, Vec2::splat(2.0 * BADGE_RADIUS + 2.0)));
            }
        }
        out
    }

    /// Where the fold badge of `i` sits: on the outer edge of its box.
    pub fn badge_centre(&self, i: usize) -> Vec2 {
        let p = &self.nodes[i];
        let x = if p.side < 0 { p.rect.min.x } else { p.rect.max.x };
        vec2(x, p.rect.center().y)
    }

    /// The idea last drawn that holds `at`, with its box grown by `slop`,
    /// leaving out `skip` and what is under it.
    pub fn hit(&self, at: Vec2, slop: f32, skip: Option<usize>) -> Option<usize> {
        self.order.iter().rev().copied().find(|&i| {
            self.nodes[i].rect.expand(slop).contains(at) && !skip.is_some_and(|s| self.in_branch(i, s))
        })
    }

    /// The folded idea whose badge is within `reach` of `at`.
    pub fn badge_at(&self, at: Vec2, reach: f32) -> Option<usize> {
        self.order
            .iter()
            .rev()
            .copied()
            .find(|&i| self.nodes[i].folded && (self.badge_centre(i) - at).length() <= reach)
    }

    /// Whether `i` is `root` or under it.
    pub fn in_branch(&self, mut i: usize, root: usize) -> bool {
        let mut guard = 0;
        loop {
            if i == root {
                return true;
            }
            match self.nodes[i].parent {
                Some(p) if guard < self.nodes.len() => {
                    i = p;
                    guard += 1;
                }
                _ => return false,
            }
        }
    }
}

// ---------------------------------------------------------------- the six ways

/// The centre in the middle, its ideas stacked on each side, each idea's own
/// stacked beside it and centred on it.
fn balanced(s: &mut Sizes, order: &[usize], side_of: &dyn Fn(usize) -> i8) {
    let n = s.size.len();
    let mut span = vec![0.0f32; n];
    for &i in order.iter().rev() {
        let gap = if i == 0 { GAP_CENTRE } else { GAP };
        let k = &s.kids[i];
        let below: f32 = k.iter().map(|&c| span[c]).sum::<f32>() + gap * k.len().saturating_sub(1) as f32;
        span[i] = s.size[i].y.max(below);
    }
    fn place(s: &mut Sizes, span: &[f32], i: usize, side: i8, edge: f32, centre_y: f32) {
        let reach = if s.depth[i] == 1 { REACH_FIRST } else { REACH };
        let (w, h) = (s.size[i].x, s.size[i].y);
        let left = if side > 0 { edge + reach } else { edge - reach - w };
        s.put(i, left, centre_y - h * 0.5, side);
        let shown = s.kids[i].clone();
        if shown.is_empty() {
            return;
        }
        let total: f32 = shown.iter().map(|&k| span[k]).sum::<f32>() + GAP * (shown.len() - 1) as f32;
        let mut y = centre_y - total * 0.5;
        let next_edge = if side > 0 { s.rect[i].max.x } else { s.rect[i].min.x };
        for k in shown {
            place(s, span, k, side, next_edge, y + span[k] * 0.5);
            y += span[k] + GAP;
        }
    }
    for side in [1i8, -1] {
        let group: Vec<usize> = s.kids[0].iter().copied().filter(|&c| side_of(c) == side).collect();
        if group.is_empty() {
            continue;
        }
        let total: f32 = group.iter().map(|&c| span[c]).sum::<f32>() + GAP_CENTRE * (group.len() - 1) as f32;
        let mut y = -total * 0.5;
        let edge = if side > 0 { s.rect[0].max.x } else { s.rect[0].min.x };
        for c in group {
            place(s, &span, c, side, edge, y + span[c] * 0.5);
            y += span[c] + GAP_CENTRE;
        }
    }
}

/// Top down: each idea centred over the row of its own ideas.
fn org(s: &mut Sizes) {
    const GAP_ORG: f32 = 14.0;
    fn width(s: &Sizes, span: &mut [f32], i: usize) -> f32 {
        let k = s.kids[i].clone();
        let inner: f32 =
            k.iter().map(|&c| width(s, span, c)).sum::<f32>() + GAP_ORG * k.len().saturating_sub(1) as f32;
        span[i] = s.size[i].x.max(inner);
        span[i]
    }
    let mut span = vec![0.0f32; s.size.len()];
    width(s, &mut span, 0);
    fn place(s: &mut Sizes, span: &[f32], i: usize, cx: f32, top: f32) {
        s.put(i, cx - s.size[i].x * 0.5, top, 1);
        let k = s.kids[i].clone();
        if k.is_empty() {
            return;
        }
        let total: f32 = k.iter().map(|&c| span[c]).sum::<f32>() + GAP_ORG * (k.len() - 1) as f32;
        let mut x = cx - total * 0.5;
        let below = s.rect[i].max.y + if s.depth[i] == 0 { 56.0 } else { 40.0 };
        for c in k {
            place(s, span, c, x + span[c] * 0.5, below);
            x += span[c] + GAP_ORG;
        }
    }
    let h = s.size[0].y;
    place(s, &span, 0, 0.0, -h * 0.5);
    s.side[0] = 0;
}

/// An indented tree: the centre at the top, each idea on its own line, a
/// step in from its parent.
fn tree(s: &mut Sizes) {
    const STEP: f32 = 30.0;
    const GAP_TREE: f32 = 10.0;
    let h = s.size[0].y;
    s.put(0, 0.0, -h * 0.5, 0);
    let mut y = s.rect[0].max.y + 18.0;
    fn place(s: &mut Sizes, i: usize, y: &mut f32) {
        for c in s.kids[i].clone() {
            let left = s.rect[i].min.x + STEP;
            s.put(c, left, *y, 1);
            *y = s.rect[c].max.y + GAP_TREE;
            place(s, c, y);
        }
    }
    place(s, 0, &mut y);
}

/// A timeline: the centre at the start, its ideas along a line after it,
/// and their own stacked under and over the line in turn, each a step in
/// from the one it belongs to.
fn timeline(s: &mut Sizes) {
    const REACH_T: f32 = 56.0;
    const APART: f32 = 28.0;
    const OFF: f32 = 26.0;
    const STEP: f32 = 22.0;
    const GAP_T: f32 = 10.0;
    let (w, h) = (s.size[0].x, s.size[0].y);
    s.put(0, -w, -h * 0.5, 0);
    let mut x = s.rect[0].max.x + REACH_T;
    for (k, stop) in s.kids[0].clone().into_iter().enumerate() {
        let sh = s.size[stop].y;
        s.put(stop, x, -sh * 0.5, 1);
        let down = k % 2 == 0;
        let r = s.rect[stop];
        let mut y = if down { r.max.y + OFF } else { r.min.y - OFF };
        let mut right = r.max.x;
        fn place(s: &mut Sizes, i: usize, stop_left: f32, indent: f32, down: bool, y: &mut f32, right: &mut f32) {
            for c in s.kids[i].clone() {
                let ch = s.size[c].y;
                if down {
                    s.put(c, stop_left + indent, *y, 1);
                    *y = s.rect[c].max.y + GAP_T;
                } else {
                    s.put(c, stop_left + indent, *y - ch, 1);
                    *y = s.rect[c].min.y - GAP_T;
                }
                *right = right.max(s.rect[c].max.x);
                place(s, c, stop_left, indent + STEP, down, y, right);
            }
        }
        place(s, stop, r.min.x, STEP, down, &mut y, &mut right);
        x = right + APART;
    }
}

/// A radial map: the centre in the middle, each ring of ideas round it,
/// every idea given a share of its parent's arc by how many ideas end under
/// it, so a big branch has the room it needs.
fn radial(s: &mut Sizes, order: &[usize]) {
    let n = s.size.len();
    let mut leaves = vec![0.0f32; n];
    for &i in order.iter().rev() {
        leaves[i] = if s.kids[i].is_empty() { 1.0 } else { s.kids[i].iter().map(|&c| leaves[c]).sum() };
    }
    // Each ring far enough out for the ideas on it to sit side by side.
    let deepest = order.iter().map(|&i| s.depth[i]).max().unwrap_or(0) as usize;
    let mut ring = vec![0.0f32; deepest + 1];
    for &i in order {
        if i != 0 {
            ring[s.depth[i] as usize] += s.size[i].x.max(s.size[i].y) + 18.0;
        }
    }
    let mut radius = vec![0.0f32; deepest + 1];
    let mut r = s.size[0].x.max(s.size[0].y) * 0.5;
    for d in 1..=deepest {
        r = (r + 120.0).max(ring[d] / (2.0 * PI));
        radius[d] = r;
    }
    fn place(s: &mut Sizes, leaves: &[f32], radius: &[f32], i: usize, from: f32, to: f32) {
        let k = s.kids[i].clone();
        if k.is_empty() {
            return;
        }
        let each = (to - from) / leaves[i].max(1.0);
        let mut a = from;
        for c in k {
            let share = each * leaves[c];
            let mid = a + share * 0.5;
            let rr = radius[s.depth[c] as usize];
            let centre = vec2(rr * mid.cos(), rr * mid.sin());
            let side = if centre.x >= 0.0 { 1 } else { -1 };
            let size = s.size[c];
            s.put(c, centre.x - size.x * 0.5, centre.y - size.y * 0.5, side);
            place(s, leaves, radius, c, a, a + share);
            a += share;
        }
    }
    // The first idea at the top, the rest round clockwise.
    place(s, &leaves, &radius, 0, -PI / 2.0, 3.0 * PI / 2.0);
}
