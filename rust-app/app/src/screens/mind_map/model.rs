//! The data work of the mind map: what the screen keeps beside the map in
//! `mock::Data` (folds, drag offsets, picked colours, undo), the edits, and
//! the layout that turns a tree into boxes on the canvas.
//!
//! The map in `mock::Data` stays what the desk card reads: a flat list of
//! ideas with their parent, side and colour. Everything else lives in [`Work`],
//! one entry per idea, edited in step with it.

use std::rc::Rc;

use rust_glass::prelude::*;
use rust_glass::text::TextLayout;

use crate::mock::{MapNode, MindMap, Stamp};

/// The eight colours a branch takes, in the order they are given out.
pub const PALETTE: [Color; 8] =
    [Color::BLUE, Color::PINK, Color::TEAL, Color::ORANGE, Color::INDIGO, Color::YELLOW, Color::RED, Color::GREEN];

/// How many steps of undo are kept.
const MAX_UNDO: usize = 80;
/// The most lines an idea's text takes.
const MAX_LINES: u16 = 6;

/// What the screen knows of one idea beyond the map.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Extra {
    /// The branch is folded.
    pub collapsed: bool,
    /// How far the idea was dragged from where the layout puts it.
    pub dx: f32,
    pub dy: f32,
    /// Its colour was picked, so it does not follow its parent's.
    pub picked: bool,
}

/// The whole of a map at one moment, for undo.
#[derive(Clone, Debug)]
pub struct Snapshot {
    title: String,
    nodes: Vec<MapNode>,
    extras: Vec<Extra>,
    one_sided: bool,
}

impl Snapshot {
    fn same_as(&self, other: &Snapshot) -> bool {
        self.title == other.title
            && self.one_sided == other.one_sided
            && self.extras == other.extras
            && self.nodes.len() == other.nodes.len()
            && self.nodes.iter().zip(&other.nodes).all(|(a, b)| {
                a.text == b.text && a.parent == b.parent && a.side == b.side && a.color == b.color
            })
    }
}

/// What the screen keeps for a map.
#[derive(Default)]
pub struct Work {
    pub extras: Vec<Extra>,
    /// All branches go to the right of the centre.
    pub one_sided: bool,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
}

/// Where each idea went after an edit that moves them in the list.
pub type Remap = Vec<Option<usize>>;

impl Work {
    /// Makes the extras as long as the map, after a change elsewhere.
    pub fn sync(&mut self, map: &MindMap) {
        if self.extras.len() != map.nodes.len() {
            self.extras = vec![Extra::default(); map.nodes.len()];
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    fn snapshot(&self, map: &MindMap) -> Snapshot {
        Snapshot {
            title: map.title.clone(),
            nodes: map.nodes.clone(),
            extras: self.extras.clone(),
            one_sided: self.one_sided,
        }
    }

    /// Records the map as it is, before a change.
    pub fn keep(&mut self, map: &MindMap) {
        self.sync(map);
        let s = self.snapshot(map);
        self.undo.push(s);
        if self.undo.len() > MAX_UNDO {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// Takes back the last `keep` when nothing changed since.
    pub fn drop_if_unchanged(&mut self, map: &MindMap) {
        let now = self.snapshot(map);
        if self.undo.last().is_some_and(|s| s.same_as(&now)) {
            self.undo.pop();
        }
    }

    fn restore(&mut self, map: &mut MindMap, s: Snapshot) {
        map.title = s.title;
        map.nodes = s.nodes;
        map.updated = Stamp::NOW;
        self.extras = s.extras;
        self.one_sided = s.one_sided;
    }

    /// One step back. Returns `true` if there was one.
    pub fn undo(&mut self, map: &mut MindMap) -> bool {
        let Some(s) = self.undo.pop() else { return false };
        let now = self.snapshot(map);
        self.redo.push(now);
        self.restore(map, s);
        true
    }

    /// One step forward.
    pub fn redo(&mut self, map: &mut MindMap) -> bool {
        let Some(s) = self.redo.pop() else { return false };
        let now = self.snapshot(map);
        self.undo.push(now);
        self.restore(map, s);
        true
    }
}

// ---------------------------------------------------------------- the tree

/// The ideas of a map under each idea, in order.
pub fn children_lists(nodes: &[MapNode]) -> Vec<Vec<usize>> {
    let mut kids = vec![Vec::new(); nodes.len()];
    for (i, n) in nodes.iter().enumerate() {
        if let Some(p) = n.parent
            && p < nodes.len()
            && p != i
        {
            kids[p].push(i);
        }
    }
    kids
}

/// Every idea under `i`, not `i` itself.
pub fn descendants(nodes: &[MapNode], i: usize) -> Vec<usize> {
    let kids = children_lists(nodes);
    let mut out = Vec::new();
    let mut stack = kids.get(i).cloned().unwrap_or_default();
    while let Some(k) = stack.pop() {
        out.push(k);
        stack.extend(kids[k].iter().copied());
    }
    out
}

/// The colour an idea takes when none was picked: the palette by its place
/// among the centre's ideas, then its parent's.
fn inherited(nodes: &[MapNode], i: usize) -> Color {
    match nodes[i].parent {
        None => Color::hex(nodes[i].color),
        Some(0) => {
            let place = nodes.iter().take(i).filter(|n| n.parent == Some(0)).count();
            PALETTE[place % PALETTE.len()]
        }
        Some(p) => Color::hex(nodes[p].color),
    }
}

/// An idea while the tree is rebuilt.
struct Tree {
    old: Option<usize>,
    node: MapNode,
    extra: Extra,
    kids: Vec<Tree>,
    created: bool,
}

fn build(map: &MindMap, extras: &[Extra], kids: &[Vec<usize>], i: usize) -> Tree {
    Tree {
        old: Some(i),
        node: map.nodes[i].clone(),
        extra: extras.get(i).copied().unwrap_or_default(),
        kids: kids[i].iter().map(|&k| build(map, extras, kids, k)).collect(),
        created: false,
    }
}

#[derive(Default)]
struct Out {
    nodes: Vec<MapNode>,
    extras: Vec<Extra>,
    remap: Remap,
    created: Option<usize>,
}

fn flatten(t: Tree, parent: Option<usize>, side: i8, out: &mut Out) {
    let at = out.nodes.len();
    let mut node = t.node;
    node.parent = parent;
    node.side = side;
    out.nodes.push(node);
    out.extras.push(t.extra);
    if let Some(old) = t.old
        && let Some(slot) = out.remap.get_mut(old)
    {
        *slot = Some(at);
    }
    if t.created {
        out.created = Some(at);
    }
    for k in t.kids {
        // The centre's ideas keep their own side; deeper ones follow them.
        let s = if parent.is_none() { if k.node.side < 0 { -1 } else { 1 } } else { side };
        flatten(k, Some(at), s, out);
    }
}

/// Rebuilds the map as a tree, lets `f` change it, and lays it back flat in
/// reading order. Returns where each idea went and the new idea, if `f` made one.
fn restructure(map: &mut MindMap, work: &mut Work, f: impl FnOnce(&mut Tree)) -> (Remap, Option<usize>) {
    work.sync(map);
    let kids = children_lists(&map.nodes);
    let mut root = build(map, &work.extras, &kids, 0);
    f(&mut root);
    let mut out = Out { remap: vec![None; map.nodes.len()], ..Default::default() };
    flatten(root, None, 0, &mut out);
    map.nodes = out.nodes;
    work.extras = out.extras;
    map.updated = Stamp::NOW;
    (out.remap, out.created)
}

fn find(t: &mut Tree, old: usize) -> Option<&mut Tree> {
    if t.old == Some(old) {
        return Some(t);
    }
    t.kids.iter_mut().find_map(|k| find(k, old))
}

/// The idea `old` is under, and its place among that idea's ideas.
fn find_parent(t: &mut Tree, old: usize) -> Option<(&mut Tree, usize)> {
    if let Some(pos) = t.kids.iter().position(|k| k.old == Some(old)) {
        return Some((t, pos));
    }
    t.kids.iter_mut().find_map(|k| find_parent(k, old))
}

/// Gives `t` the colour its new place asks for, and what is under it that
/// was not picked follows.
fn follow(t: &mut Tree, colour: Color) {
    if !t.extra.picked {
        t.node.color = colour.to_hex();
    }
    let own = Color::hex(t.node.color);
    for k in &mut t.kids {
        follow(k, own);
    }
}

fn fresh(text: &str, color: Color, side: i8) -> Tree {
    Tree {
        old: None,
        node: MapNode { text: text.into(), parent: None, side, color: color.to_hex() },
        extra: Extra::default(),
        kids: Vec::new(),
        created: true,
    }
}

/// The side the centre's next idea goes to: the one with fewer.
fn lighter_side(root: &Tree, one_sided: bool) -> i8 {
    if one_sided {
        return 1;
    }
    let left = root.kids.iter().filter(|k| k.node.side < 0).count();
    if left < root.kids.len() - left { -1 } else { 1 }
}

// ---------------------------------------------------------------- edits

/// Adds an empty idea under `parent`. Returns where it is, and where the
/// others went.
pub fn add_child(map: &mut MindMap, work: &mut Work, parent: usize) -> (usize, Remap) {
    let one_sided = work.one_sided;
    let place = map.nodes.iter().filter(|n| n.parent == Some(0)).count();
    let (remap, created) = restructure(map, work, |root| {
        let side = lighter_side(root, one_sided);
        if let Some(p) = find(root, parent) {
            let color = if p.old == Some(0) { PALETTE[place % PALETTE.len()] } else { Color::hex(p.node.color) };
            p.extra.collapsed = false;
            let s = if p.old == Some(0) { side } else { p.node.side };
            p.kids.push(fresh("", color, s));
        }
    });
    (created.unwrap_or(0), remap)
}

/// Adds an empty idea after `n`, under the same parent. Not for the centre.
pub fn add_sibling(map: &mut MindMap, work: &mut Work, n: usize) -> Option<(usize, Remap)> {
    map.nodes.get(n)?.parent?;
    let place = map.nodes.iter().filter(|x| x.parent == Some(0)).count();
    let one_sided = work.one_sided;
    let (remap, created) = restructure(map, work, |root| {
        let side = lighter_side(root, one_sided);
        if let Some((p, pos)) = find_parent(root, n) {
            let at_root = p.old == Some(0);
            let color = if at_root { PALETTE[place % PALETTE.len()] } else { Color::hex(p.node.color) };
            let s = if at_root { side } else { p.node.side };
            p.kids.insert(pos + 1, fresh("", color, s));
        }
    });
    created.map(|c| (c, remap))
}

/// Removes `n` and everything under it. Not the centre.
pub fn delete(map: &mut MindMap, work: &mut Work, n: usize) -> Option<Remap> {
    map.nodes.get(n)?.parent?;
    let (remap, _) = restructure(map, work, |root| {
        if let Some((p, pos)) = find_parent(root, n) {
            p.kids.remove(pos);
        }
    });
    Some(remap)
}

/// Moves `n` and what is under it to be the last idea of `target`.
pub fn reparent(map: &mut MindMap, work: &mut Work, n: usize, target: usize) -> Option<Remap> {
    map.nodes.get(n)?.parent?;
    let place = map.nodes.iter().filter(|x| x.parent == Some(0)).count();
    let (remap, _) = restructure(map, work, |root| {
        let moved = find_parent(root, n).map(|(p, pos)| p.kids.remove(pos));
        let Some(mut moved) = moved else { return };
        moved.extra.dx = 0.0;
        moved.extra.dy = 0.0;
        match find(root, target) {
            Some(t) => {
                t.extra.collapsed = false;
                let at_root = t.old == Some(0);
                if at_root {
                    moved.node.side = if moved.node.side < 0 { -1 } else { 1 };
                }
                let colour = if at_root { PALETTE[place % PALETTE.len()] } else { Color::hex(t.node.color) };
                follow(&mut moved, colour);
                t.kids.push(moved);
            }
            // The target went away: keep it where it was, at the centre.
            None => root.kids.push(moved),
        }
    });
    Some(remap)
}

/// Sets the colour of `n`: picked, or `None` to follow the branch again. What
/// is under it and was not picked follows.
pub fn set_colour(map: &mut MindMap, work: &mut Work, n: usize, colour: Option<Color>) {
    work.sync(map);
    if n == 0 || n >= map.nodes.len() {
        return;
    }
    work.extras[n].picked = colour.is_some();
    let c = colour.unwrap_or_else(|| inherited(&map.nodes, n));
    map.nodes[n].color = c.to_hex();
    let kids = children_lists(&map.nodes);
    let mut stack = kids[n].clone();
    while let Some(k) = stack.pop() {
        if !work.extras[k].picked {
            map.nodes[k].color = inherited(&map.nodes, k).to_hex();
            // Parents are always done before their ideas: a stack of a
            // parent's kids does it in order, as each is read from its parent.
            stack.extend(kids[k].iter().copied());
        }
    }
    map.updated = Stamp::NOW;
}

/// Folds or unfolds `n`. Returns `true` if it is folded now.
pub fn toggle_fold(map: &mut MindMap, work: &mut Work, n: usize) -> bool {
    work.sync(map);
    let has_kids = map.nodes.iter().any(|x| x.parent == Some(n));
    if !has_kids || n >= work.extras.len() {
        return false;
    }
    work.extras[n].collapsed = !work.extras[n].collapsed;
    work.extras[n].collapsed
}

/// Puts every branch to the right of the centre, or on both sides again.
pub fn set_one_sided(map: &mut MindMap, work: &mut Work, one: bool) {
    work.sync(map);
    work.one_sided = one;
    let mut k = 0;
    for n in map.nodes.iter_mut() {
        if n.parent == Some(0) {
            // Both sides again: the first goes right, the next left, and so on.
            n.side = if one || k % 2 == 0 { 1 } else { -1 };
            k += 1;
        }
    }
    let kids = children_lists(&map.nodes);
    let mut stack: Vec<usize> = kids[0].clone();
    while let Some(i) = stack.pop() {
        for &k in &kids[i] {
            map.nodes[k].side = map.nodes[i].side;
            stack.push(k);
        }
    }
    for e in work.extras.iter_mut() {
        e.dx = 0.0;
        e.dy = 0.0;
    }
    map.updated = Stamp::NOW;
}

/// Sets the words of `n`, and the title of the map when it is the centre.
pub fn set_text(map: &mut MindMap, n: usize, text: &str) {
    let text = text.replace(['\n', '\r'], " ");
    if let Some(node) = map.nodes.get_mut(n) {
        node.text = text.clone();
    }
    if n == 0 {
        map.title = text.trim().to_string();
    }
    map.updated = Stamp::NOW;
}

/// A file name from the centre's words: no slashes and the like, at most 60
/// characters, "Mind map" when nothing is left.
pub fn file_stem(map: &MindMap) -> String {
    let root = map.nodes.first().map_or("", |n| n.text.as_str());
    let cleaned: String = root
        .chars()
        .map(|c| if matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\n' | '\r') { ' ' } else { c })
        .collect();
    let cleaned: String = cleaned.trim().chars().take(60).collect();
    let cleaned = cleaned.trim().to_string();
    if cleaned.is_empty() { "Mind map".into() } else { cleaned }
}

// ---------------------------------------------------------------- layout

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
    /// Its words are empty: the hint is shown.
    pub blank: bool,
    pub folded: bool,
    /// How many ideas are under it, for the fold badge.
    pub hidden: usize,
    pub colour: Color,
    pub radius: f32,
    pub parent: Option<usize>,
    pub has_kids: bool,
}

impl Default for Placed {
    fn default() -> Self {
        Self {
            shown: false,
            depth: 0,
            side: 0,
            rect: Rect::default(),
            text: None,
            blank: false,
            folded: false,
            hidden: 0,
            colour: Color::WHITE,
            radius: 0.0,
            parent: None,
            has_kids: false,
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
        0 => Look { size: title - 3.0, weight: Weight::Bold, max_width: 240.0, pad: vec2(26.0, 16.0), min_width: 96.0, radius: 26.0 },
        1 => Look { size: body + 2.0, weight: Weight::Semibold, max_width: 210.0, pad: vec2(18.0, 11.0), min_width: 56.0, radius: 18.0 },
        _ => Look { size: body, weight: Weight::Medium, max_width: 210.0, pad: vec2(14.0, 9.0), min_width: 56.0, radius: 13.0 },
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

impl Layout {
    /// Places every idea of `map`. Words are measured in the theme's type;
    /// a blank idea is measured as its hint.
    pub fn new(ctx: &mut Context, map: &MindMap, work: &Work) -> Layout {
        let n = map.nodes.len();
        if n == 0 {
            return Layout::default();
        }
        let kids = children_lists(&map.nodes);
        let extra = |i: usize| work.extras.get(i).copied().unwrap_or_default();
        let one_sided = work.one_sided;

        // Which ideas are shown, how deep, and the order they are drawn in.
        let mut nodes = vec![Placed::default(); n];
        let mut order = Vec::with_capacity(n);
        fn walk(i: usize, d: u32, kids: &[Vec<usize>], folded: &dyn Fn(usize) -> bool, nodes: &mut [Placed], order: &mut Vec<usize>) {
            nodes[i].shown = true;
            nodes[i].depth = d;
            order.push(i);
            if folded(i) {
                return;
            }
            for &k in &kids[i] {
                if !nodes[k].shown {
                    walk(k, d + 1, kids, folded, nodes, order);
                }
            }
        }
        walk(0, 0, &kids, &|i| extra(i).collapsed, &mut nodes, &mut order);

        // Measure: the words in a box.
        let mut size = vec![Vec2::ZERO; n];
        for &i in &order {
            let depth = nodes[i].depth;
            let l = look(ctx, depth);
            let blank = map.nodes[i].text.trim().is_empty();
            let words = if blank {
                if i == 0 { "Central idea" } else { "New idea" }
            } else {
                map.nodes[i].text.as_str()
            };
            let style = TextStyle::new(l.size).weight(l.weight);
            let flat = ctx.text.layout(words, &style);
            let text = if flat.size.x <= l.max_width {
                flat
            } else {
                ctx.text.layout(words, &style.wrap(l.max_width).align(TextAlign::Center).max_lines(MAX_LINES))
            };
            let w = (text.size.x.ceil() + 2.0 * l.pad.x).max(l.min_width);
            let h = text.size.y + 2.0 * l.pad.y;
            size[i] = vec2(w, h);
            let hidden = if extra(i).collapsed { descendants(&map.nodes, i).len() } else { 0 };
            let p = &mut nodes[i];
            p.text = Some(text);
            p.blank = blank;
            p.folded = hidden > 0;
            p.hidden = hidden;
            p.has_kids = !kids[i].is_empty();
            p.parent = map.nodes[i].parent;
            p.colour = Color::hex(map.nodes[i].color);
            p.radius = (h * 0.5).min(l.radius);
        }

        // Spans: how much height an idea and what is under it need.
        let mut span = vec![0.0f32; n];
        for &i in order.iter().rev() {
            let shown: Vec<usize> = if extra(i).collapsed { Vec::new() } else { kids[i].iter().copied().filter(|&k| nodes[k].shown).collect() };
            let below: f32 = shown.iter().map(|&k| span[k]).sum::<f32>() + GAP * shown.len().saturating_sub(1) as f32;
            span[i] = size[i].y.max(below);
        }

        // Place: the centre in the middle, its ideas stacked on each side.
        let mut rect = vec![Rect::default(); n];
        rect[0] = Rect::from_center_size(Vec2::ZERO, size[0]);
        let side_of = |c: usize| -> i8 { if one_sided || map.nodes[c].side >= 0 { 1 } else { -1 } };
        for side in [1i8, -1] {
            let group: Vec<usize> =
                if extra(0).collapsed { Vec::new() } else { kids[0].iter().copied().filter(|&c| side_of(c) == side).collect() };
            if group.is_empty() {
                continue;
            }
            let total: f32 = group.iter().map(|&c| span[c]).sum::<f32>() + GAP_CENTRE * (group.len() - 1) as f32;
            let mut y = -total * 0.5;
            let edge = if side > 0 { rect[0].max.x } else { rect[0].min.x };
            for c in group {
                place(c, side, edge, y + span[c] * 0.5, &kids, &extra, &size, &span, &mut rect, &mut nodes);
                y += span[c] + GAP_CENTRE;
            }
        }

        // Drag offsets carry down the branch.
        let mut off = vec![Vec2::ZERO; n];
        for &i in &order {
            let own = if i == 0 { Vec2::ZERO } else { vec2(extra(i).dx, extra(i).dy) };
            let up = nodes[i].parent.map_or(Vec2::ZERO, |p| off[p]);
            off[i] = up + own;
            rect[i] = rect[i].translate(off[i]);
            nodes[i].rect = rect[i];
        }

        let mut bounds = Rect::NOTHING;
        for &i in &order {
            bounds = bounds.union(nodes[i].rect);
        }
        let mut out = Layout { nodes, order, bounds };
        for i in out.order.clone() {
            if out.nodes[i].folded {
                let c = out.badge_centre(i);
                out.bounds = out.bounds.union(Rect::from_center_size(c, Vec2::splat(2.0 * BADGE_RADIUS + 2.0)));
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
        self.order.iter().rev().copied().find(|&i| self.nodes[i].folded && (self.badge_centre(i) - at).length() <= reach)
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

#[allow(clippy::too_many_arguments)]
fn place(
    i: usize,
    side: i8,
    edge: f32,
    centre_y: f32,
    kids: &[Vec<usize>],
    extra: &dyn Fn(usize) -> Extra,
    size: &[Vec2],
    span: &[f32],
    rect: &mut [Rect],
    nodes: &mut [Placed],
) {
    nodes[i].side = side;
    let reach = if nodes[i].depth == 1 { REACH_FIRST } else { REACH };
    let (w, h) = (size[i].x, size[i].y);
    let left = if side > 0 { edge + reach } else { edge - reach - w };
    rect[i] = Rect::from_min_size(vec2(left, centre_y - h * 0.5), vec2(w, h));
    if extra(i).collapsed {
        return;
    }
    let shown: Vec<usize> = kids[i].iter().copied().filter(|&k| nodes[k].shown).collect();
    if shown.is_empty() {
        return;
    }
    let total: f32 = shown.iter().map(|&k| span[k]).sum::<f32>() + GAP * (shown.len() - 1) as f32;
    let mut y = centre_y - total * 0.5;
    let next_edge = if side > 0 { rect[i].max.x } else { rect[i].min.x };
    for k in shown {
        place(k, side, next_edge, y + span[k] * 0.5, kids, extra, size, span, rect, nodes);
        y += span[k] + GAP;
    }
}
