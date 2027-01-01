//! The data work of the mind map: what the screen keeps beside the map in
//! `mock::Data` (folds, drag offsets, picked colours, undo), the edits, and
//! the layout that turns a tree into boxes on the canvas.
//!
//! The map in `mock::Data` stays what the desk card reads: a flat list of
//! ideas with their parent, side and colour. Everything else lives in [`Work`],
//! one entry per idea, edited in step with it.

use rust_glass::prelude::*;

use crate::mock::{IdeaLook, MapLook, MapNode, MindMap, Stamp};

/// The eight colours a branch takes, in the order they are given out.
pub const PALETTE: [Color; 8] = [
    Color::BLUE,
    Color::PINK,
    Color::TEAL,
    Color::ORANGE,
    Color::INDIGO,
    Color::YELLOW,
    Color::RED,
    Color::GREEN,
];

/// How many steps of undo are kept.
const MAX_UNDO: usize = 80;

/// What the screen knows of one idea beyond the map: its fold, drag offset,
/// whether its colour was picked, and how its words are set. Kept with the
/// map in `MindMap::look`.
pub type Extra = IdeaLook;

/// How a map is set out (Kotlin `MapLayout`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MapLayout {
    /// The centre in the middle, ideas to both sides in turn.
    #[default]
    Balanced,
    /// Every idea to one side: a left-to-right logic chart.
    Logic,
    /// Top down: each idea's own ideas in a row under it.
    Org,
    /// An indented tree, each idea on a line of its own under the one before.
    Tree,
    /// The first ideas along a line, their own ideas above and below it in turn.
    Timeline,
    /// The centre in the middle, the ideas around it on rings.
    Radial,
}

impl MapLayout {
    pub const ALL: [MapLayout; 6] = [
        MapLayout::Balanced,
        MapLayout::Logic,
        MapLayout::Org,
        MapLayout::Tree,
        MapLayout::Timeline,
        MapLayout::Radial,
    ];

    /// How it is kept (Kotlin's keys, so a map reads the same in both apps).
    pub fn key(self) -> &'static str {
        match self {
            MapLayout::Balanced => "both",
            MapLayout::Logic => "right",
            MapLayout::Org => "org",
            MapLayout::Tree => "tree",
            MapLayout::Timeline => "timeline",
            MapLayout::Radial => "radial",
        }
    }

    pub fn from_key(key: &str) -> MapLayout {
        Self::ALL.into_iter().find(|l| l.key() == key).unwrap_or_default()
    }

    /// Its name in the Layout menu.
    pub fn name(self) -> &'static str {
        match self {
            MapLayout::Balanced => crate::i18n::tr("mindmap_layout_balanced"),
            MapLayout::Logic => crate::i18n::tr("mindmap_layout_logic"),
            MapLayout::Org => crate::i18n::tr("mindmap_layout_org"),
            MapLayout::Tree => crate::i18n::tr("mindmap_layout_tree"),
            MapLayout::Timeline => crate::i18n::tr("mindmap_layout_timeline"),
            MapLayout::Radial => crate::i18n::tr("mindmap_layout_radial"),
        }
    }
}

/// Which way a map reads (Kotlin `MapDirection`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Direction {
    /// As its words read.
    #[default]
    Auto,
    Ltr,
    Rtl,
}

impl Direction {
    pub const ALL: [Direction; 3] = [Direction::Auto, Direction::Ltr, Direction::Rtl];

    pub fn key(self) -> &'static str {
        match self {
            Direction::Auto => "auto",
            Direction::Ltr => "ltr",
            Direction::Rtl => "rtl",
        }
    }

    pub fn from_key(key: &str) -> Direction {
        Self::ALL.into_iter().find(|d| d.key() == key).unwrap_or_default()
    }

    pub fn name(self) -> &'static str {
        match self {
            Direction::Auto => crate::i18n::tr("mindmap_dir_auto"),
            Direction::Ltr => crate::i18n::tr("mindmap_dir_ltr"),
            Direction::Rtl => crate::i18n::tr("mindmap_dir_rtl"),
        }
    }
}

/// Whether the first letter of `s` that has a direction reads right to left
/// (Hebrew, Arabic and the like); `None` when no letter has one.
pub fn first_strong_rtl(s: &str) -> Option<bool> {
    s.chars().find_map(|c| {
        let u = c as u32;
        let rtl = matches!(u,
            0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF | 0x10800..=0x10FFF | 0x1E800..=0x1EFFF);
        if rtl {
            Some(true)
        } else if c.is_alphabetic() {
            Some(false)
        } else {
            None
        }
    })
}

/// Whether `map` reads right to left: as set, or (Auto) as its centre's
/// words do, else its ideas' first words that have a direction.
pub fn reads_rtl(map: &MindMap, direction: Direction) -> bool {
    match direction {
        Direction::Ltr => false,
        Direction::Rtl => true,
        Direction::Auto => map.nodes.iter().find_map(|n| first_strong_rtl(&n.text)).unwrap_or(false),
    }
}

/// The sizes an idea's words step through: a step on its depth's own.
pub const SIZE_STEPS: [f32; 5] = [0.8, 1.0, 1.25, 1.5, 1.85];

/// The whole of a map at one moment, for undo.
#[derive(Clone, Debug)]
pub struct Snapshot {
    title: String,
    nodes: Vec<MapNode>,
    extras: Vec<Extra>,
    layout: MapLayout,
    direction: Direction,
}

impl Snapshot {
    fn same_as(&self, other: &Snapshot) -> bool {
        self.title == other.title
            && self.layout == other.layout
            && self.direction == other.direction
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
    pub layout: MapLayout,
    pub direction: Direction,
    /// The layout and direction were read from the map.
    read: bool,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
}

/// Where each idea went after an edit that moves them in the list.
pub type Remap = Vec<Option<usize>>;

impl Work {
    /// Makes the extras as long as the map, after a change elsewhere: what
    /// the map keeps of its ideas when it fits, else nothing set.
    pub fn sync(&mut self, map: &MindMap) {
        if !self.read {
            self.read = true;
            self.layout = MapLayout::from_key(&map.look.layout);
            self.direction = Direction::from_key(&map.look.dir);
        }
        if self.extras.len() != map.nodes.len() {
            self.extras = if map.look.ideas.len() == map.nodes.len() {
                map.look.ideas.clone()
            } else {
                vec![Extra::default(); map.nodes.len()]
            };
        }
    }

    /// Writes what the screen keeps into the map, so it is saved with it.
    pub fn store(&self, map: &mut MindMap) {
        let look = MapLook {
            layout: if self.layout == MapLayout::Balanced { String::new() } else { self.layout.key().into() },
            dir: if self.direction == Direction::Auto { String::new() } else { self.direction.key().into() },
            ideas: if self.extras.iter().all(|e| *e == Extra::default()) { Vec::new() } else { self.extras.clone() },
        };
        if map.look != look {
            map.look = look;
        }
    }

    /// All branches go to the right of the centre.
    pub fn one_sided(&self) -> bool {
        self.layout != MapLayout::Balanced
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
            layout: self.layout,
            direction: self.direction,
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
        map.updated = Stamp::now();
        self.extras = s.extras;
        self.layout = s.layout;
        self.direction = s.direction;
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
    map.updated = Stamp::now();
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
    let one_sided = work.one_sided();
    let place = map.nodes.iter().filter(|n| n.parent == Some(0)).count();
    let (remap, created) = restructure(map, work, |root| {
        let side = lighter_side(root, one_sided);
        if let Some(p) = find(root, parent) {
            let color =
                if p.old == Some(0) { PALETTE[place % PALETTE.len()] } else { Color::hex(p.node.color) };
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
    let one_sided = work.one_sided();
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
    map.updated = Stamp::now();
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

/// Sets the map out another way. Back to Balanced, the centre's ideas go to
/// both sides again in turn, as Kotlin sets them.
pub fn set_layout(map: &mut MindMap, work: &mut Work, layout: MapLayout) {
    work.sync(map);
    work.layout = layout;
    if layout == MapLayout::Balanced {
        balance(map);
    }
    map.updated = Stamp::now();
}

/// Sets which way the map reads.
pub fn set_direction(map: &mut MindMap, work: &mut Work, direction: Direction) {
    work.sync(map);
    work.direction = direction;
    map.updated = Stamp::now();
}

/// The centre's ideas to the right and the left in turn, their own ideas
/// with them.
fn balance(map: &mut MindMap) {
    let mut k = 0;
    for n in map.nodes.iter_mut() {
        if n.parent == Some(0) {
            // Both sides again: the first goes right, the next left, and so on.
            n.side = if k % 2 == 0 { 1 } else { -1 };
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
    map.updated = Stamp::now();
}

/// A file name from the centre's words: no slashes and the like, at most 60
/// characters, "Mind map" when nothing is left.
pub fn file_stem(map: &MindMap) -> String {
    let root = map.nodes.first().map_or("", |n| n.text.as_str());
    let cleaned: String = root
        .chars()
        .map(|c| {
            if matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\n' | '\r') {
                ' '
            } else {
                c
            }
        })
        .collect();
    let cleaned: String = cleaned.trim().chars().take(60).collect();
    let cleaned = cleaned.trim().to_string();
    if cleaned.is_empty() { crate::i18n::tr("mindmap_title").into() } else { cleaned }
}


/// Changes how the words of `n` are set.
pub fn set_style(map: &mut MindMap, work: &mut Work, n: usize, change: impl FnOnce(&mut Extra)) {
    work.sync(map);
    if let Some(e) = work.extras.get_mut(n) {
        change(e);
        e.size = e.size.clamp(0.5, 2.5);
        e.align = e.align.clamp(-1, 1);
    }
    map.updated = Stamp::now();
}

/// The next size step up (`up`) or down from `size`, if there is one.
pub fn size_step(size: f32, up: bool) -> Option<f32> {
    if up {
        SIZE_STEPS.iter().copied().find(|s| *s > size + 0.01)
    } else {
        SIZE_STEPS.iter().rev().copied().find(|s| *s < size - 0.01)
    }
}

// ---------------------------------------------------------------- the outline

/// A row of the outline: an idea, how deep it sits, its parent and that one's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    pub node: usize,
    pub depth: usize,
    pub parent: Option<usize>,
    pub grand: Option<usize>,
}

/// Every idea in the map's order, folded branches too: the outline's rows.
pub fn outline_rows(nodes: &[MapNode]) -> Vec<Row> {
    if nodes.is_empty() {
        return Vec::new();
    }
    let kids = children_lists(nodes);
    let mut out = Vec::with_capacity(nodes.len());
    let mut stack = vec![(0usize, 0usize, None, None)];
    while let Some((n, depth, parent, grand)) = stack.pop() {
        out.push(Row { node: n, depth, parent, grand });
        for &k in kids[n].iter().rev() {
            stack.push((k, depth + 1, Some(n), parent));
        }
    }
    out
}

/// A new empty idea after `n` in the outline: the first under the centre
/// when `n` is the centre, else the next beside `n`.
pub fn outline_new(map: &mut MindMap, work: &mut Work, n: usize) -> Option<(usize, Remap)> {
    if n >= map.nodes.len() {
        return None;
    }
    if n != 0 {
        return add_sibling(map, work, n);
    }
    let one_sided = work.one_sided();
    let (remap, created) = restructure(map, work, |root| {
        let side = lighter_side(root, one_sided);
        root.extra.collapsed = false;
        let colour = PALETTE[root.kids.len() % PALETTE.len()];
        root.kids.insert(0, fresh("", colour, side));
    });
    created.map(|c| (c, remap))
}

/// Puts `n` under the idea before it, as its last. Not the first of its parent's.
pub fn indent(map: &mut MindMap, work: &mut Work, n: usize) -> Option<Remap> {
    map.nodes.get(n)?.parent?;
    let mut done = false;
    let (remap, _) = restructure(map, work, |root| {
        let Some((p, pos)) = find_parent(root, n) else { return };
        if pos == 0 {
            return;
        }
        let mut moved = p.kids.remove(pos);
        let before = &mut p.kids[pos - 1];
        before.extra.collapsed = false;
        let colour = Color::hex(before.node.color);
        moved.extra.dx = 0.0;
        moved.extra.dy = 0.0;
        follow(&mut moved, colour);
        before.kids.push(moved);
        done = true;
    });
    done.then_some(remap)
}

/// Puts `n` after its parent, under the parent's own. Not under the centre.
pub fn outdent(map: &mut MindMap, work: &mut Work, n: usize) -> Option<Remap> {
    let parent = map.nodes.get(n)?.parent?;
    map.nodes.get(parent)?.parent?;
    let one_sided = work.one_sided();
    let place = map.nodes.iter().filter(|x| x.parent == Some(0)).count();
    let mut done = false;
    let (remap, _) = restructure(map, work, |root| {
        let side = lighter_side(root, one_sided);
        let Some((g, ppos)) = find_parent(root, parent) else { return };
        let at_root = g.old == Some(0);
        let g_colour = Color::hex(g.node.color);
        let p = &mut g.kids[ppos];
        let Some(pos) = p.kids.iter().position(|k| k.old == Some(n)) else { return };
        let mut moved = p.kids.remove(pos);
        moved.extra.dx = 0.0;
        moved.extra.dy = 0.0;
        if at_root {
            moved.node.side = side;
        }
        let colour = if at_root { PALETTE[place % PALETTE.len()] } else { g_colour };
        follow(&mut moved, colour);
        g.kids.insert(ppos + 1, moved);
        done = true;
    });
    done.then_some(remap)
}

// ---------------------------------------------------------------- search

/// The ideas holding `query` (any case), in the map's order, folded ones too.
pub fn matches(nodes: &[MapNode], query: &str) -> Vec<usize> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    outline_rows(nodes).into_iter().map(|r| r.node).filter(|&i| nodes[i].text.to_lowercase().contains(&q)).collect()
}

/// Opens the folded branches over `n`. Returns `true` if any was folded.
pub fn unfold_to(map: &MindMap, work: &mut Work, n: usize) -> bool {
    work.sync(map);
    let mut opened = false;
    let mut at = map.nodes.get(n).and_then(|x| x.parent);
    let mut guard = 0;
    while let Some(p) = at {
        if guard > map.nodes.len() {
            break;
        }
        guard += 1;
        if let Some(e) = work.extras.get_mut(p)
            && e.collapsed
        {
            e.collapsed = false;
            opened = true;
        }
        at = map.nodes[p].parent;
    }
    opened
}

/// The map as OPML 2.0, which desktop outliners and mind-map apps open.
pub fn opml(map: &MindMap) -> String {
    fn esc(s: &str) -> String {
        s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\n', "&#10;")
    }
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<opml version=\"2.0\">\n  <head><title>");
    out.push_str(&esc(map.nodes.first().map_or("", |n| n.text.as_str())));
    out.push_str("</title></head>\n  <body>\n");
    if !map.nodes.is_empty() {
        let kids = children_lists(&map.nodes);
        fn walk(out: &mut String, nodes: &[MapNode], kids: &[Vec<usize>], n: usize, depth: usize) {
            let indent = "  ".repeat(depth + 2);
            out.push_str(&indent);
            out.push_str("<outline text=\"");
            out.push_str(&esc(&nodes[n].text));
            out.push('"');
            if kids[n].is_empty() {
                out.push_str("/>\n");
            } else {
                out.push_str(">\n");
                for &k in &kids[n] {
                    walk(out, nodes, kids, k, depth + 1);
                }
                out.push_str(&indent);
                out.push_str("</outline>\n");
            }
        }
        walk(&mut out, &map.nodes, &kids, 0, 0);
    }
    out.push_str("  </body>\n</opml>\n");
    out
}
