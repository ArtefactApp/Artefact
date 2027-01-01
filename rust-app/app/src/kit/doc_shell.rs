//! The shell every document viewer shares, after iOS 27's Preview: glass
//! circles at the top around the plain title and its document menu, two
//! glass groups of tools at the bottom, the soft bands content scrolls
//! under, and the page indicator.
//!
//! Toolbar items are data ([`Item`]: title, symbol, group, placement,
//! priority), so one list lays out as these rows now and can lay out as a
//! side bar or an overflow menu later. Sizes are Apple's, measured on the
//! owner's iPhone (`Metrics`).
//!
//! A viewer builds its items each frame and calls [`top_bar`] and
//! [`bottom_bar`]; each returns the action of the item tapped. Menus (More,
//! the document menu, a tool with choices) are drawn by the caller's
//! `menus` callback, inside the library's morph menu.

use rust_glass::accessibility::Role;
use rust_glass::context::Cursor;
use rust_glass::geometry::smoothstep;
use rust_glass::material::GlassShape;
use rust_glass::paint::Feather;
use rust_glass::prelude::*;
use rust_glass::widgets::button::{BEAT, tinted};
use rust_glass::widgets::popup::{above_morph, fold_offset, fill_alpha, glyph_alpha, hand_over, popup, popup_from, popup_progress, publish_fill, publish_look};
use rust_glass::widgets::press::PressEffect;

use crate::screens::viewer::icons::{self, Glyph};

/// A round button of the top bar.
pub const BUTTON: f32 = 44.0;
/// Between two circles, and between the last leading circle and the title.
pub const GAP: f32 = 12.0;
/// The bottom groups may close up to this before a tool gives way.
const MIN_GAP: f32 = 8.0;
/// The bottom groups' height.
pub const GROUP_H: f32 = 48.0;
/// The title's size (iOS Headline).
pub const TITLE: f32 = 17.0;
/// The bottom groups stay this far from the screen's sides, and above its
/// foot.
const GROUP_SIDE: f32 = 28.0;
const GROUP_FOOT: f32 = 28.5;
/// The top bar sits at the safe area, as Preview's, but never this close to
/// a screen with no inset at all: its circles stay clear of rounded corners.
const MIN_TOP: f32 = 12.0;
/// Pages start this far below the top bar, and end this far above the
/// groups.
const CONTENT_GAP: f32 = 13.4;
/// A bottom group: an end symbol's middle from the capsule's end, and the
/// room between the ink of two neighbours.
const END: f32 = 26.4;
const SPACE: f32 = 37.3;
/// The title's chevron: the disc, and the room after the title.
const CHEVRON: f32 = 17.4;
const CHEVRON_GAP: f32 = 8.0;
/// The document menu's edge, before the title's.
const MENU_LEAD: f32 = 61.1;
/// The title's menu grows out of a capsule this far round its text.
const TITLE_PAD: f32 = 10.0;

// ------------------------------------------------------------------ metrics

/// Where the shell's parts go on this screen.
#[derive(Clone, Copy, Debug)]
pub struct Metrics {
    pub screen: Rect,
    /// The top bar's margin: 20 on large phones, 16 otherwise.
    pub side: f32,
    /// The top bar row's top.
    pub top: f32,
    /// The bottom groups' lower edge.
    pub bottom: f32,
}

impl Metrics {
    /// For a viewer laid out in `area` (the safe area).
    pub fn new(ctx: &Context, area: Rect) -> Self {
        let screen = ctx.screen;
        let side = if screen.width() >= 414.0 { 20.0 } else { 16.0 };
        let top = area.min.y.max(screen.min.y + MIN_TOP);
        let below = (screen.max.y - area.max.y).max(0.0);
        let bottom = screen.max.y - GROUP_FOOT.max(below + 8.0);
        Self { screen, side, top, bottom }
    }

    /// The top bar's row, `BUTTON` tall.
    pub fn top_row(&self) -> Rect {
        Rect::from_min_size(vec2(self.screen.min.x, self.top), vec2(self.screen.width(), BUTTON))
    }

    /// The bottom groups' row.
    pub fn bottom_row(&self) -> Rect {
        Rect {
            min: vec2(self.screen.min.x, self.bottom - GROUP_H),
            max: vec2(self.screen.max.x, self.bottom),
        }
    }

    /// Room the pages keep at the top and the foot, from the screen's edges.
    pub fn content_pads(&self) -> (f32, f32) {
        let top = self.top + BUTTON + CONTENT_GAP - self.screen.min.y;
        let foot = self.screen.max.y - (self.bottom - GROUP_H) + CONTENT_GAP;
        (top, foot)
    }

    /// The first circle at the leading edge.
    pub fn leading(&self, i: usize) -> Rect {
        let x = self.screen.min.x + self.side + (BUTTON + GAP) * i as f32;
        Rect::from_min_size(vec2(x, self.top), Vec2::splat(BUTTON))
    }

    /// The `i`th circle from the trailing edge.
    pub fn trailing(&self, i: usize) -> Rect {
        let x = self.screen.max.x - self.side - BUTTON - (BUTTON + GAP) * i as f32;
        Rect::from_min_size(vec2(x, self.top), Vec2::splat(BUTTON))
    }
}

// ------------------------------------------------------------------ symbols

/// What an item shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Symbol {
    Glyph(Glyph),
    /// A library icon (its own weight).
    Icon(Icon),
    /// Three dots: More.
    More,
    /// A rounded square with a number in it: the open tabs.
    Count(u16),
}

impl Symbol {
    /// Drawn size, line weight, the width of its ink on a bar and how far its
    /// ink sits from the middle of its place, all measured from Preview's bar
    /// symbols on the owner's iPhone.
    fn on_bar(self) -> (f32, f32, f32, f32) {
        match self {
            Symbol::Glyph(g) => match g {
                Glyph::Sidebar => (27.0, 2.0, 23.1, 0.0),
                Glyph::BackBar => (32.6, 2.5, 10.4, 0.0),
                Glyph::Markup => (25.8, 1.9, 20.2, -0.3),
                Glyph::FormFill => (29.1, 1.9, 28.9, -0.55),
                Glyph::EditText => (26.3, 1.9, 22.5, 0.0),
                Glyph::InfoMark => (27.0, 2.0, 9.8, -0.85),
                Glyph::ShareBox => (28.3, 1.75, 17.9, 1.2),
                Glyph::Magnifier => (24.0, 1.9, 19.1, 0.4),
                Glyph::Undo | Glyph::Redo => (22.0, 1.9, 16.5, 0.0),
                _ => (24.0, 1.9, 20.0, 0.0),
            },
            Symbol::Icon(_) => (24.0, 1.9, 20.0, 0.0),
            Symbol::More => (0.0, 0.0, 19.6, 0.0),
            Symbol::Count(_) => (23.0, 1.8, 23.0, 0.0),
        }
    }

    /// The width of its ink on a bar, in points.
    pub fn ink(self) -> f32 {
        self.on_bar().2
    }

    /// Draws it on a bar, scaled by `scale`.
    pub fn draw(self, ui: &mut Ui, center: Vec2, scale: f32, color: Color) {
        let (size, weight, _, dx) = self.on_bar();
        let center = center + vec2(dx * scale, 0.0);
        match self {
            Symbol::Glyph(g) => icons::stroked(ui, center, size * scale, g, color, 0.0, weight * scale),
            Symbol::Icon(i) => ui.painter().icon(center, size * scale, i, color),
            Symbol::More => {
                let (d, step) = (4.0 * scale, 7.8 * scale);
                let mut p = ui.painter();
                for k in [-1.0, 0.0, 1.0] {
                    p.fill(
                        Rect::from_center_size(center + vec2(step * k, 0.0), Vec2::splat(d)),
                        Corner::Capsule,
                        color,
                    );
                }
            }
            Symbol::Count(n) => tabs_mark(ui, center, size * scale, weight * scale, n, color),
        }
    }
}

/// Safari's Tabs symbol, `side` points across: two rounded squares, one
/// behind and above the other, with the count of open tabs in the front one
/// (none at 0; a smile past 99, as Safari's). The back square shows only
/// where the front one does not cover it, with a hair of room between.
pub fn tabs_mark(ui: &mut Ui, center: Vec2, side: f32, weight: f32, n: u16, color: Color) {
    let off = side * 0.2;
    let sq = side - off;
    let back = Rect::from_min_size(center - Vec2::splat(side * 0.5), Vec2::splat(sq));
    let front = Rect::from_min_size(back.min + Vec2::splat(off), Vec2::splat(sq));
    let radius = sq * 0.24;
    let mut p = ui.painter();
    let mask = p.add_mask(front.expand(weight * 1.3), radius + weight, true, Feather::default());
    p.with_mask(mask, |p| p.stroke(back, radius, weight, color));
    p.stroke(front, radius, weight, color);
    drop(p);
    if n == 0 {
        return;
    }
    let text = if n > 99 { ":)".to_string() } else { n.to_string() };
    let size = if n > 9 { sq * 0.5 } else { sq * 0.56 };
    let l = ui.layout_text(&text, &TextStyle::new(size).weight(Weight::Bold));
    ui.painter().text(front.center() - l.size * 0.5, &l, color);
}

// ------------------------------------------------------------------ items

/// Where an item sits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    /// The top bar, before the title.
    Leading,
    /// The top bar, at the far end.
    Trailing,
    /// The bottom group of the document's tools.
    BottomLeading,
    /// The bottom group of Info, Share, Find.
    BottomTrailing,
}

/// What an item is for: groups on a bar, sections in an overflow menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Navigation,
    Document,
    Tools,
    Actions,
    Overflow,
}

/// How an item acts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Button,
    /// Back: the tap is reported a beat later, once its press was seen.
    Back,
    /// A menu `width` points wide morphs out of it.
    Menu(f32),
}

/// One item of a bar.
#[derive(Clone, Copy, Debug)]
pub struct Item<'a, A> {
    pub action: A,
    /// Its name: the screen reader's label, and its row in an overflow menu.
    pub title: &'a str,
    pub symbol: Symbol,
    pub group: Group,
    pub placement: Placement,
    /// Higher stays on the bar longer when room runs out.
    pub priority: u8,
    pub kind: Kind,
    /// The tool that is on: tinted, the only tint on screen.
    pub active: bool,
    /// Dimmed and deaf when not (a locked file's tools).
    pub enabled: bool,
}

impl<'a, A> Item<'a, A> {
    pub fn new(action: A, title: &'a str, symbol: Symbol, placement: Placement) -> Self {
        let group = match placement {
            Placement::Leading => Group::Navigation,
            Placement::Trailing => Group::Overflow,
            Placement::BottomLeading => Group::Tools,
            Placement::BottomTrailing => Group::Actions,
        };
        Self {
            action,
            title,
            symbol,
            group,
            placement,
            priority: 50,
            kind: Kind::Button,
            active: false,
            enabled: true,
        }
    }

    pub fn group(mut self, group: Group) -> Self {
        self.group = group;
        self
    }

    pub fn priority(mut self, priority: u8) -> Self {
        self.priority = priority;
        self
    }

    pub fn back(mut self) -> Self {
        self.kind = Kind::Back;
        self
    }

    pub fn menu(mut self, width: f32) -> Self {
        self.kind = Kind::Menu(width);
        self
    }

    pub fn active(mut self, on: bool) -> Self {
        self.active = on;
        self
    }

    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }
}

// ------------------------------------------------------------------ top bar

/// What the top bar shows.
pub struct Top<'a, A> {
    /// Its circles ([`Placement::Leading`] and [`Placement::Trailing`]).
    pub items: &'a [Item<'a, A>],
    pub title: &'a str,
    /// The title opens the document menu, this wide.
    pub title_menu: Option<f32>,
    /// The title and the trailing circles, 0 to 1: they fade while
    /// something else (Find) takes the row.
    pub content: f32,
    /// How far the thumbnail sidebar is in, 0 to 1: the first leading
    /// circle moves to the column's corner and the others make way, as
    /// Preview's Back does.
    pub sidebar: f32,
    /// A mode that has the screen (Markup).
    pub mode: Option<Mode<'a, A>>,
    /// A button that is a word, before the trailing circles (Numbers' Edit);
    /// it gives way to a mode.
    pub word: Option<(A, &'a str)>,
}

/// A mode that has the screen, as Preview's Markup: the mode's button,
/// tinted, joins More in one capsule; Undo and Redo come in a capsule of
/// their own before it (Apple's grouping, HIG "Adopting Liquid Glass");
/// Thumbnails gives way and Back takes its place, as the sidebar is shut.
#[derive(Clone, Copy)]
pub struct Mode<'a, A> {
    /// 0 viewing, 1 in the mode, on a spring that may overshoot a little.
    pub t: f32,
    /// The mode's button: a tap leaves the mode.
    pub button: Item<'a, A>,
    pub undo: Item<'a, A>,
    pub redo: Item<'a, A>,
}

/// A capsule of two items on the top bar, as Preview's Markup and More: 103
/// points, each item's middle 24 from its end, the tinted pill 40 by 36.
pub const PAIR: f32 = 103.0;
const PAIR_END: f32 = 24.0;
const PILL: Vec2 = Vec2 { x: 40.0, y: 36.0 };
/// Two capsules of glass fuse while closer than this.
const PAIR_FUSE: f32 = 8.0;
/// A title with less room than this gives way (a narrow phone in a mode).
const TITLE_MIN: f32 = 40.0;

/// Which menu `menus` is asked to draw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MenuOf<A> {
    Item(A),
    Title,
}

/// Draws the top bar `shown` (0 away, 1 in place). Returns the item tapped.
/// `menus` draws the rows of an open menu and returns `true` to close it.
pub fn top_bar<A: Copy>(
    ctx: &mut Context,
    m: &Metrics,
    shown: f32,
    top: &Top<A>,
    swap: &mut Swap,
    menus: &mut dyn FnMut(&mut Ui, MenuOf<A>) -> bool,
) -> Option<A> {
    if shown <= 0.002 {
        return None;
    }
    // It slides drawn live, not as a cached picture: cached glass reads the
    // window's wallpaper while it moves, not the pages under it.
    let away = (1.0 - shown).max(0.0);
    let over = (shown - 1.0).max(0.0) * 10.0;
    let mut m = *m;
    m.top += -away * (m.top + BUTTON - m.screen.min.y) * 0.8 + over;
    let id = Id::new("doc shell top");
    let layer = ctx.layer(id, Order::Bar);
    let mut ui = Ui::new(ctx, layer, id, m.top_row());
    ui.opacity = shown.clamp(0.0, 1.0);
    top_row(&mut ui, &m, top, swap, menus)
}

fn top_row<A: Copy>(
    ui: &mut Ui,
    m: &Metrics,
    top: &Top<A>,
    swap: &mut Swap,
    menus: &mut dyn FnMut(&mut Ui, MenuOf<A>) -> bool,
) -> Option<A> {
    let mut hit = None;
    let lead: Vec<&Item<A>> = top.items.iter().filter(|i| i.placement == Placement::Leading).collect();
    let trail: Vec<&Item<A>> = top.items.iter().filter(|i| i.placement == Placement::Trailing).collect();
    let base = ui.opacity;
    let side = top.sidebar.clamp(0.0, 1.0);
    let mode_t = top.mode.map_or(0.0, |md| md.t);
    let mt = mode_t.clamp(0.0, 1.0);
    // In a mode Thumbnails goes and the circles after it close up.
    let step = if lead.len() > 1 { m.leading(1).min.x - m.leading(0).min.x } else { 0.0 };
    // While the first circle travels, the ones it passes are drawn under it.
    let order: Vec<usize> = if side > 0.0 { (0..lead.len()).rev().collect() } else { (0..lead.len()).collect() };
    for k in order {
        let item = lead[k];
        let mut rect = m.leading(k);
        let mut shown = 1.0;
        if side > 0.0 && lead.len() > 1 {
            if k == 0 {
                rect = rect.translate(vec2((m.leading(1).min.x - rect.min.x) * side, 0.0));
            } else {
                // Gone before the first circle reaches it, back after it left.
                shown = 1.0 - smoothstep(0.0, 0.5, side);
                rect = rect.scale_from_center(1.0 - 0.2 * (1.0 - shown), 1.0 - 0.2 * (1.0 - shown));
            }
        }
        if mode_t > 0.0 && lead.len() > 1 {
            if k == 0 {
                let gone = smoothstep(0.0, 0.5, mt);
                shown *= 1.0 - gone;
                rect = rect.scale_from_center(1.0 - 0.2 * gone, 1.0 - 0.2 * gone);
            } else {
                rect = rect.translate(vec2(-step * mode_t, 0.0));
            }
        }
        if shown <= 0.01 {
            continue;
        }
        ui.opacity = base * shown;
        if let Some(a) = circle_item(ui, rect, item, menus).filter(|_| shown > 0.5) {
            hit = Some(a);
        }
    }
    ui.opacity = base;
    let c = top.content;
    ui.opacity = base * c;
    if c > 0.01 {
        let left = if lead.is_empty() {
            m.screen.min.x + m.side
        } else {
            m.leading(lead.len() - 1).max.x + GAP - if lead.len() > 1 { step * mode_t } else { 0.0 }
        };
        let mut right =
            if trail.is_empty() { m.screen.max.x - m.side } else { m.trailing(trail.len() - 1).min.x - GAP };
        let in_mode = mode_t > 0.001 && !trail.is_empty();
        if in_mode {
            let end = m.trailing(0).max.x;
            let undo_start = end - PAIR - GAP - PAIR;
            right += (undo_start - GAP - right) * mt;
        }
        if let Some((action, word)) = top.word {
            // Gone before the mode's capsules reach its place.
            let here = 1.0 - smoothstep(0.0, 0.25, mt);
            let l = ui.layout_text(word, &TextStyle::new(TITLE).weight(Weight::Semibold));
            let w = l.size.x + 32.0;
            let rect = Rect::from_min_size(vec2(right - w, m.top), vec2(w, BUTTON));
            if here > 0.01 {
                ui.opacity = base * c * here;
                if word_button(ui, rect, word, &l) && here > 0.5 && c > 0.5 {
                    hit = Some(action);
                }
                ui.opacity = base * c;
            }
            right -= (w + GAP) * here;
        }
        let room = Rect { min: vec2(left, m.top), max: vec2(right, m.top + BUTTON) };
        title(ui, room, top, swap, menus);
        for (k, item) in trail.iter().enumerate() {
            if k == 0
                && in_mode
                && let Some(md) = &top.mode
            {
                if let Some(a) = mode_items(ui, m, md, item, menus).filter(|_| c > 0.5) {
                    hit = Some(a);
                }
                continue;
            }
            // A fading row takes no taps.
            if let Some(a) = circle_item(ui, m.trailing(k), item, menus).filter(|_| c > 0.5) {
                hit = Some(a);
            }
        }
    }
    ui.opacity = base;
    hit
}

fn lerp_rect(a: Rect, b: Rect, t: f32) -> Rect {
    Rect { min: a.min + (b.min - a.min) * t, max: a.max + (b.max - a.max) * t }
}

/// The trailing end of the top bar in a mode: More's circle widens into a
/// capsule that takes the mode's tinted button, and Undo and Redo part from
/// it as a drop of their own. `more` is the More item.
fn mode_items<A: Copy>(
    ui: &mut Ui,
    m: &Metrics,
    md: &Mode<A>,
    more: &Item<A>,
    menus: &mut dyn FnMut(&mut Ui, MenuOf<A>) -> bool,
) -> Option<A> {
    // Closing never goes past the circle.
    let t = md.t.max(0.0);
    let mt = t.min(1.0);
    // At rest it is More's circle and nothing else.
    let rest = mt <= 0.002;
    // Leaving folds back the way it came, one glass flowing into one. Its
    // glyphs and the blue pill go early, so neither is left washed out.
    let was_key = Id::new("doc shell mode was");
    let (was, leaving): (f32, bool) = ui.ctx.get(was_key);
    let leaving = if (t - was).abs() < 1e-4 { leaving && !rest } else { t < was };
    ui.ctx.set(was_key, (t, leaving));
    let circle0 = m.trailing(0);
    let end = circle0.max.x;
    let pair = lerp_rect(circle0, Rect { min: vec2(end - PAIR, circle0.min.y), max: circle0.max }, t);
    let undo_home = Rect { min: vec2(end - PAIR - GAP - PAIR, circle0.min.y), max: vec2(end - PAIR - GAP, circle0.max.y) };
    let undo = lerp_rect(circle0, undo_home, t);
    let mid = Id::new("doc shell mode more");
    let cy = pair.center().y;

    // The four places: Undo, Redo, the mode's button, More.
    let cells = [
        Rect { min: undo.min, max: vec2(undo.center().x, undo.max.y) },
        Rect { min: vec2(undo.center().x, undo.min.y), max: undo.max },
        Rect { min: pair.min, max: vec2(pair.max.x - PAIR * 0.5, pair.max.y) },
        Rect { min: vec2(pair.max.x - PAIR * 0.5, pair.min.y), max: pair.max },
    ];
    let items = [&md.undo, &md.redo, &md.button, more];
    let gid = ui.make_id("doc shell mode");
    let mut hit = None;
    let mut gels = Vec::with_capacity(4);
    let (mut a_shape, mut b_shape) = (pair, undo);
    for (i, (cell, item)) in cells.iter().zip(items).enumerate() {
        let cid = gid.with(i);
        let live = mt > 0.9 || (i == 3 && mt < 0.1);
        let res = ui.interact(cid, *cell, if live { Sense::Click } else { Sense::Hover });
        if live && let Some(n) = ui.access(cid, Role::Button, *cell) {
            n.label(item.title);
            if item.active {
                n.selected(true);
            }
            if !item.enabled {
                n.disabled = true;
            }
        }
        if live {
            ui.ctx.focusable(cid);
        }
        if res.hovered && live {
            ui.ctx.cursor = Cursor::Pointer;
        }
        let g = PressEffect::update(ui.ctx, &res, if item.enabled { 1.0 } else { 0.0 });
        if g.amount.abs() > 0.001 {
            if i < 2 {
                b_shape = b_shape.union(g.rect.shrink2(vec2(0.0, 1.0)));
            } else {
                a_shape = a_shape.union(g.rect.shrink2(vec2(0.0, 1.0)));
            }
        }
        if res.clicked && live {
            if !item.enabled {
                ui.ctx.haptic(Feel::Reject);
            } else {
                ui.ctx.haptic(Feel::Tap);
                if i == 3 {
                    ui.ctx.set_popup(mid, true);
                } else {
                    hit = Some(item.action);
                }
            }
        }
        gels.push(g);
    }

    // More's menu grows out of the whole capsule, which is its button.
    let a_shape = a_shape.translate(fold_offset(ui.ctx, mid));
    let handed = hand_over(ui.ctx, mid);
    let material = ui.ctx.theme.regular;
    let ink = {
        let shapes = vec![
            GlassShape::new(a_shape, Corner::Capsule),
            GlassShape::new(b_shape, Corner::Capsule),
        ];
        let mut g = if handed {
            Glass::new(b_shape, Corner::Capsule, material)
        } else if rest {
            Glass::new(a_shape, Corner::Capsule, material)
        } else {
            Glass::group(shapes, material).fuse(PAIR_FUSE * smoothstep(0.0, 0.25, mt))
        };
        let a = ui.ctx.prepare_glass(gid, &mut g, true);
        g.brightness = 0.02 * gels.iter().map(|g| g.amount).fold(0.0, f32::max);
        g.glow = gels.iter().filter_map(|g| g.glow).max_by(|a, b| a.1.total_cmp(&b.1));
        if !(handed && rest) {
            ui.painter().glass(&g);
        }
        if handed {
            let mut lone = Glass::new(a_shape, Corner::Capsule, material);
            ui.ctx.prepare_glass(mid.with("look"), &mut lone, true);
            publish_look(ui.ctx, mid, material, &lone);
        }
        a.surface().text_color()
    };
    ui.ctx.set(mid.with("shape"), Some((ui.ctx.frame, a_shape)));
    let mut close = false;
    let action = more.action;
    let width = match more.kind {
        Kind::Menu(w) => w,
        _ => 250.0,
    };
    popup_from(ui.ctx, mid, cells[3], a_shape, width, |ui| close = menus(ui, MenuOf::Item(action)));
    if close {
        ui.ctx.set_popup(mid, false);
    }
    let fold = glyph_alpha(ui.ctx, mid, 0.22);

    // The tinted button, coming in as the capsule widens.
    let base = ui.opacity;
    let pill_in = if leaving { smoothstep(0.45, 1.0, mt) } else { smoothstep(0.3, 0.9, mt) };
    let pc = vec2(pair.min.x + PAIR_END + (gels[2].rect.center().x - cells[2].center().x), cy);
    // Never a speck of blue at the very end of leaving.
    // Above the fold of More's menu, which the capsule is: under it they were
    // seen through its glass as they came back.
    above_morph(ui, mid, |ui| {
        if pill_in > if leaving { 0.16 } else { 0.001 } {
            let k = if leaving { pill_in } else { 0.7 + 0.3 * pill_in } * gels[2].scale;
            let pill = Rect::from_center_size(pc, PILL * k);
            ui.opacity = base * if leaving { 1.0 } else { pill_in } * fold;
            ui.painter().fill(pill, Corner::Capsule, Color::BLUE);
            md.button.symbol.draw(ui, pc, k, Color::WHITE);
        }
        // More's dots, from the circle's middle to the capsule's end.
        ui.opacity = base * fold;
        let dots = vec2(circle0.center().x + (end - PAIR_END - circle0.center().x) * mt, cy);
        let dots = dots + vec2(gels[3].rect.center().x - cells[3].center().x, 0.0);
        more.symbol.draw(ui, dots, gels[3].scale, ink);
    });
    // Undo and Redo, as their drop parts from it.
    let glyphs_in = if leaving { smoothstep(0.65, 1.0, mt) } else { smoothstep(0.45, 1.0, mt) };
    for (i, x) in [(0, undo.min.x + PAIR_END), (1, undo.max.x - PAIR_END)] {
        let item = items[i];
        let dim = if item.enabled { 1.0 } else { 0.35 };
        ui.opacity = base * glyphs_in * dim;
        let x = x + gels[i].rect.center().x - cells[i].center().x;
        item.symbol.draw(ui, vec2(x, cy), gels[i].scale, ink);
    }
    ui.opacity = base;
    hit
}

fn circle_item<A: Copy>(
    ui: &mut Ui,
    rect: Rect,
    item: &Item<A>,
    menus: &mut dyn FnMut(&mut Ui, MenuOf<A>) -> bool,
) -> Option<A> {
    match item.kind {
        Kind::Menu(width) => {
            let action = item.action;
            ui.in_rect(("menu circle", item.title), rect, |ui| {
                let mut close = false;
                let r = menu_circle(ui, item.symbol, item.title, width, |ui| {
                    close = menus(ui, MenuOf::Item(action))
                });
                if close {
                    ui.ctx.set_popup(r.id, false);
                }
            });
            None
        }
        kind => {
            let id = ui.make_id(("circle", item.title));
            let o = ui.opacity;
            if !item.enabled {
                ui.opacity *= 0.4;
            }
            let tapped = circle(ui, rect, id, item.symbol, item.title, item.active, kind == Kind::Back);
            ui.opacity = o;
            (tapped && item.enabled).then_some(item.action)
        }
    }
}

/// A round glass button with a symbol. `beat` reports the tap a beat
/// later, as Back does, so its press is seen before the screen leaves.
pub fn circle(
    ui: &mut Ui,
    rect: Rect,
    id: Id,
    symbol: Symbol,
    label: &str,
    active: bool,
    beat: bool,
) -> bool {
    let r = ui.interact(id, rect, Sense::Click);
    let gel = PressEffect::update(ui.ctx, &r, 1.0);
    if r.clicked {
        ui.ctx.haptic(Feel::Tap);
    }
    if let Some(n) = ui.access(id, Role::Button, rect) {
        n.label(label);
        if active {
            n.selected(true);
        }
    }
    ui.ctx.focusable(id);
    if r.hovered {
        ui.ctx.cursor = Cursor::Pointer;
    }
    let mut m = ui.ctx.theme.regular;
    if active {
        m = tinted(m, Color::BLUE);
    }
    let mut g = Glass::new(gel.rect, Corner::Capsule, m);
    let a = ui.ctx.prepare_glass(id, &mut g, true);
    gel.apply(&mut g);
    ui.painter().glass(&g);
    let ink = if active { Color::WHITE } else { a.surface().text_color() };
    symbol.draw(ui, gel.rect.center(), gel.scale, ink);
    ui.focus_ring(id, gel.rect, Corner::Capsule);
    if !beat {
        return r.clicked;
    }
    let key = id.with("beat");
    let mut at: Option<f64> = ui.ctx.get(key);
    if r.clicked && at.is_none() {
        at = Some(ui.ctx.time);
    }
    let mut fire = false;
    if let Some(t) = at {
        let left = BEAT - (ui.ctx.time - t);
        if left <= 0.0 {
            fire = true;
            at = None;
        } else {
            ui.ctx.request_repaint_after(std::time::Duration::from_secs_f64(left));
        }
    }
    ui.ctx.set(key, at);
    fire
}

/// Tints this frame's [`Top::word`], where it is the screen's main action
/// (the scanner's Save).
pub fn tint_word(ctx: &mut Context) {
    let frame = ctx.frame;
    ctx.set(Id::new("doc shell word tinted"), frame);
}

/// A glass capsule that says a word.
fn word_button(ui: &mut Ui, rect: Rect, word: &str, l: &std::rc::Rc<rust_glass::text::TextLayout>) -> bool {
    let id = ui.make_id(("word button", word));
    let r = ui.interact(id, rect, Sense::Click);
    let gel = PressEffect::update(ui.ctx, &r, 1.0);
    if r.clicked {
        ui.ctx.haptic(Feel::Tap);
    }
    if let Some(n) = ui.access(id, Role::Button, rect) {
        n.label(word);
    }
    ui.ctx.focusable(id);
    let tint = ui.ctx.get::<u64>(Id::new("doc shell word tinted")) == ui.ctx.frame;
    let mut material = ui.ctx.theme.regular;
    if tint {
        material = tinted(material, Color::BLUE);
    }
    let mut g = Glass::new(gel.rect, Corner::Capsule, material);
    let a = ui.ctx.prepare_glass(id, &mut g, true);
    gel.apply(&mut g);
    ui.painter().glass(&g);
    let ink = if tint { Color::WHITE } else { a.surface().text_color() };
    ui.painter().text(gel.rect.center() - l.size * 0.5, l, ink);
    r.clicked
}

/// A round morph-menu button with a symbol: the library's `MenuButton` (its
/// morph, its rows), the symbol drawn over it and fading as the menu forms.
pub fn menu_circle(
    ui: &mut Ui,
    symbol: Symbol,
    label: &str,
    width: f32,
    f: impl FnOnce(&mut Ui),
) -> Response {
    let saved = ui.ctx.theme.control_height;
    ui.ctx.theme.control_height = BUTTON;
    let r = MenuButton::new("").menu_width(width).show(ui, f);
    ui.ctx.theme.control_height = saved;
    let fade = glyph_alpha(ui.ctx, r.id, 0.22);
    if fade > 0.001 {
        let ink = adaptive_ink(ui, r.rect);
        above_morph(ui, r.id, |ui| symbol.draw(ui, r.rect.center(), 1.0, ink.fade(fade)));
    }
    if let Some(n) = ui.access(r.id, Role::Button, r.rect) {
        n.label(label);
    }
    r
}

/// The top bar's ink: the theme's, as the title's is, over the band under it.
fn adaptive_ink(ui: &mut Ui, _rect: Rect) -> Color {
    Color::BLACK.lerp(Color::WHITE, ui.ctx.theme.dark as u32 as f32)
}

/// The title: plain text over the band, not on glass, with a small chevron
/// on a disc when it opens the document menu.
fn title<A: Copy>(
    ui: &mut Ui,
    room: Rect,
    top: &Top<A>,
    swap: &mut Swap,
    menus: &mut dyn FnMut(&mut Ui, MenuOf<A>) -> bool,
) {
    let chevron = if top.title_menu.is_some() { CHEVRON_GAP + CHEVRON } else { 0.0 };
    // Squeezed by a mode's buttons on a narrow phone, it gives way rather
    // than show a letter and an ellipsis.
    let roomy = smoothstep(TITLE_MIN - 8.0, TITLE_MIN + 8.0, room.width() - chevron);
    if roomy <= 0.01 {
        swap.set(ui.ctx, top.title);
        return;
    }
    let base = ui.opacity;
    ui.opacity *= roomy;
    let width = (room.width() - chevron).max(24.0);
    let style = TextStyle::new(TITLE).weight(Weight::Semibold).truncate(width);
    let l = ui.layout_text(top.title, &style);
    let w = l.size.x + chevron;
    let hit = Rect { min: room.min, max: vec2(room.min.x + w, room.max.y) };
    let id = ui.make_id("doc shell title");
    let r = ui.interact(id, hit, Sense::Click);
    let held = ui.ctx.animate_bool(id.with("held"), r.held, Tuning::new(0.12, 1.0));
    let dark = ui.ctx.theme.dark;
    let ink = title_ink(dark).fade(1.0 - 0.45 * held);
    swap.set(ui.ctx, top.title);
    swap.draw(ui, vec2(room.min.x, room.center().y - l.size.y * 0.5), &style, ink);
    if let Some(width) = top.title_menu {
        let c = vec2(room.min.x + l.size.x + CHEVRON_GAP + CHEVRON * 0.5, room.center().y);
        let disc = Rect::from_center_size(c, Vec2::splat(CHEVRON));
        // Handed to the menu while it is out; back together with it as it lands.
        let shade = if dark { Color::white(0.14) } else { Color::black(0.095) };
        let shown = glyph_alpha(ui.ctx, id, 0.22);
        let under = fill_alpha(ui.ctx, id);
        let nudge = fold_offset(ui.ctx, id);
        let mut layer = ui.layer;
        above_morph(ui, id, |ui| layer = ui.layer);
        let mut p = ui.ctx.painter(layer, ui.clip);
        p.mask = ui.mask;
        p.opacity = ui.opacity;
        p.fill(disc.translate(nudge), Corner::Capsule, shade.fade((1.0 - 0.45 * held) * under));
        let grey = if dark { Color::white(0.6) } else { Color::black(0.46) };
        let a = c + vec2(-3.9, -1.0);
        let b = c + vec2(0.0, 2.7);
        let e = c + vec2(3.9, -1.0);
        let mut path = rust_glass::path::Path::new();
        path.move_to(a);
        path.line_to(b);
        path.line_to(e);
        use rust_glass::path::{LineCap, LineJoin, Stroke};
        let pen = Stroke::new(1.6).cap(LineCap::Round).join(LineJoin::Round);
        p.stroke_path(&path, &pen, grey.fade((1.0 - 0.45 * held) * shown));
        if r.clicked && top.content > 0.5 && roomy > 0.5 && !ui.ctx.popup_open(id) {
            ui.ctx.haptic(Feel::Tap);
            ui.ctx.set_popup(id, true);
        }
        // The menu drops from the title where Preview's does: its edge 61
        // points before the title, its top level with the title's text. It
        // grows out of the chevron as a drop of glass, and
        // folds back into it, clearing as it lands.
        let x0 = (room.min.x - MENU_LEAD).max(ui.ctx.screen.min.x + 8.0);
        let cy = room.center().y;
        let anchor = Rect { min: vec2(x0, cy - 11.0), max: vec2(x0 + 120.0, cy + 11.0) };
        // The arrow is where the glass comes from and goes back to; the whole title still takes the tap.
        let home = disc;
        ui.ctx.set(id.with("shape"), Some((ui.ctx.frame, home)));
        if hand_over(ui.ctx, id) {
            publish_fill(ui.ctx, id, shade);
        }
        let mut close = false;
        popup_from(ui.ctx, id, anchor, home, width, |ui| close = menus(ui, MenuOf::Title));
        if close {
            ui.ctx.set_popup(id, false);
        }
    }
    if let Some(n) = ui.access(id, Role::Button, hit) {
        n.label(if top.title_menu.is_some() {
            format!("{}, document menu", top.title)
        } else {
            top.title.to_string()
        });
    }
    ui.opacity = base;
}

/// The title's colour: text outside glass, over the band.
pub fn title_ink(dark: bool) -> Color {
    if dark { Color::WHITE } else { Color::BLACK }
}

// ------------------------------------------------------------------ bottom

/// Where the two bottom groups go: each capsule and the middles of its
/// symbols, and the items left out for want of room (lowest priority
/// first), for the caller's overflow menu.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BottomLayout {
    pub lead: Option<(Rect, Vec<f32>)>,
    pub trail: Option<(Rect, Vec<f32>)>,
    /// Indices into the items given, by placement order: (leading, index).
    pub dropped: Vec<(bool, usize)>,
}

fn natural(inks: &[f32], k: f32) -> f32 {
    if inks.is_empty() {
        return 0.0;
    }
    let between: f32 = inks.windows(2).map(|w| (w[0] + w[1]) * 0.5 + SPACE * k).sum();
    2.0 * END * k + between
}

fn centres(inks: &[f32], k: f32, x0: f32) -> Vec<f32> {
    let mut out = Vec::with_capacity(inks.len());
    let mut x = x0 + END * k;
    for (i, w) in inks.iter().enumerate() {
        if i > 0 {
            x += (inks[i - 1] + w) * 0.5 + SPACE * k;
        }
        out.push(x);
    }
    out
}

/// Lays out the groups of symbols whose inks are `lead` and `trail` wide,
/// with `priority` per item, on a screen `m`. As Apple's bars across iPhone
/// sizes: the groups keep their margins, symbols and spacing, and only the
/// room between the groups changes; where even that runs out, the document's
/// tools of least priority go (to the overflow menu), and only when none is
/// left do the margins and the spacing close up.
pub fn bottom_layout(m: &Metrics, lead: &[(f32, u8)], trail: &[(f32, u8)]) -> BottomLayout {
    let w = m.screen.width();
    let mut kept_l: Vec<usize> = (0..lead.len()).collect();
    let mut kept_t: Vec<usize> = (0..trail.len()).collect();
    let mut dropped = Vec::new();
    loop {
        let il: Vec<f32> = kept_l.iter().map(|i| lead[*i].0).collect();
        let it: Vec<f32> = kept_t.iter().map(|i| trail[*i].0).collect();
        let both = !il.is_empty() && !it.is_empty();
        let gap = if both { GAP } else { 0.0 };
        let need = natural(&il, 1.0) + natural(&it, 1.0) + gap;
        let mut side = GROUP_SIDE;
        let mut k = 1.0;
        let least = need - gap + if both { MIN_GAP } else { 0.0 };
        if least > w - 2.0 * side && !kept_l.is_empty() {
            let worst = kept_l.iter().enumerate().min_by_key(|(_, i)| lead[**i].1).map_or(0, |(p, _)| p);
            dropped.push((true, kept_l.remove(worst)));
            continue;
        }
        // No tool left to give up: down to the top bar's margins, then closer.
        if least > w - 2.0 * side {
            side = ((w - least) * 0.5).max(m.side);
        }
        if least > w - 2.0 * side {
            let fixed = least - natural(&il, 1.0) - natural(&it, 1.0) + natural(&il, 0.0) + natural(&it, 0.0);
            k = ((w - 2.0 * side - fixed) / (least - fixed)).max(0.0);
        }
        if k >= 0.7 || (kept_l.len() + kept_t.len()) <= 1 {
            let k = k.max(0.7);
            let row = m.bottom_row();
            let mk = |inks: &[f32], x0: f32| {
                let width = natural(inks, k);
                (Rect::from_min_size(vec2(x0, row.min.y), vec2(width, GROUP_H)), centres(inks, k, x0))
            };
            let lead = (!il.is_empty()).then(|| mk(&il, m.screen.min.x + side));
            let trail = (!it.is_empty()).then(|| mk(&it, m.screen.max.x - side - natural(&it, k)));
            return BottomLayout { lead, trail, dropped };
        }
        // Out of room: the item of least priority goes.
        let worst_l =
            kept_l.iter().enumerate().min_by_key(|(_, i)| lead[**i].1).map(|(p, i)| (p, lead[*i].1));
        let worst_t =
            kept_t.iter().enumerate().min_by_key(|(_, i)| trail[**i].1).map(|(p, i)| (p, trail[*i].1));
        match (worst_l, worst_t) {
            (Some((p, a)), Some((_, b))) if a <= b => dropped.push((true, kept_l.remove(p))),
            (_, Some((p, _))) => dropped.push((false, kept_t.remove(p))),
            (Some((p, _)), None) => dropped.push((true, kept_l.remove(p))),
            (None, None) => return BottomLayout { dropped, ..Default::default() },
        }
    }
}

/// Where the leading group starts and how much of each of its symbols shows
/// while something covers the screen up to `cover` (the thumbnail sidebar):
/// the capsule gives way from its leading end, the symbols it leaves fade,
/// and the whole group fades when not even its last symbol has room. Out of
/// `rect` and its symbols' middles: the capsule's start, the group's
/// opacity, each symbol's.
fn give_way(rect: Rect, centres: &[f32], cover: f32) -> (f32, f32, Vec<f32>) {
    let Some(&last) = centres.last() else { return (rect.min.x, 0.0, Vec::new()) };
    let edge = cover + GAP;
    if edge <= rect.min.x {
        return (rect.min.x, 1.0, vec![1.0; centres.len()]);
    }
    // The room the last symbol's own end of the capsule keeps.
    let end = (rect.max.x - last).max(1.0);
    let start = edge.min(last - end).max(rect.min.x);
    let group = smoothstep(2.0, 10.0, last - end - cover);
    let each = centres.iter().map(|c| ((c - start) / end).clamp(0.0, 1.0)).collect();
    (start, group, each)
}

/// What the bottom groups did, and where they are.
pub struct BottomOut<A> {
    /// The item tapped.
    pub hit: Option<A>,
    /// The items left out for want of room.
    pub dropped: Vec<A>,
    /// The two groups' capsules, for a mode's bar to grow out of.
    pub lead: Option<Rect>,
    pub trail: Option<Rect>,
}

/// Draws the bottom groups `shown` (0 away, 1 in place). The leading group
/// gives way to whatever covers the screen up to `cover` (see
/// [`give_way`]). `handed` (0 to 1) is how far a mode's bar has taken their
/// place: it draws their glass, so they keep only their symbols, which leave
/// first, and take no taps.
pub fn bottom_bar<'a, A: Copy>(
    ctx: &mut Context,
    m: &Metrics,
    shown: f32,
    items: &'a [Item<'a, A>],
    cover: f32,
    handed: f32,
    menus: &mut dyn FnMut(&mut Ui, A) -> bool,
) -> BottomOut<A> {
    bottom_bar_as(ctx, "doc shell bottom", m, shown, items, cover, handed, menus)
}

/// [`bottom_bar`] under its own id, for a mode's groups that are drawn while
/// the viewer's are still leaving.
#[allow(clippy::too_many_arguments)]
pub fn bottom_bar_as<'a, A: Copy>(
    ctx: &mut Context,
    key: &str,
    m: &Metrics,
    shown: f32,
    items: &'a [Item<'a, A>],
    cover: f32,
    handed: f32,
    menus: &mut dyn FnMut(&mut Ui, A) -> bool,
) -> BottomOut<A> {
    let lead: Vec<&'a Item<'a, A>> =
        items.iter().filter(|i| i.placement == Placement::BottomLeading).collect();
    let trail: Vec<&'a Item<'a, A>> =
        items.iter().filter(|i| i.placement == Placement::BottomTrailing).collect();
    let spec = |v: &[&Item<A>]| v.iter().map(|i| (i.symbol.ink(), i.priority)).collect::<Vec<_>>();
    let layout = bottom_layout(m, &spec(&lead), &spec(&trail));
    let dropped: Vec<A> =
        layout.dropped.iter().map(|(l, i)| if *l { lead[*i].action } else { trail[*i].action }).collect();
    let mut out = BottomOut {
        hit: None,
        dropped,
        lead: layout.lead.as_ref().map(|l| l.0),
        trail: layout.trail.as_ref().map(|t| t.0),
    };
    let handed = handed.clamp(0.0, 1.0);
    let symbols = 1.0 - smoothstep(0.0, 0.35, handed);
    if shown <= 0.002 || symbols <= 0.002 {
        return out;
    }
    let kept = |v: &[&'a Item<'a, A>], left: bool| -> Vec<Item<'a, A>> {
        v.iter()
            .enumerate()
            .filter(|(i, _)| !layout.dropped.contains(&(left, *i)))
            .map(|(_, it)| **it)
            .collect()
    };
    let (kl, kt) = (kept(&lead, true), kept(&trail, false));
    // Drawn live as it slides, as the top bar.
    let away = (1.0 - shown).max(0.0);
    let over = (shown - 1.0).max(0.0) * 10.0;
    let dy = away * (m.screen.max.y - m.bottom_row().min.y) * 0.8 - over;
    let row = m.bottom_row().translate(vec2(0.0, dy));
    let id = Id::new(key);
    let layer = ctx.layer(id, Order::Bar);
    let mut ui = Ui::new(ctx, layer, id, row);
    ui.opacity = shown.clamp(0.0, 1.0);
    let glass = symbols;
    let mut hit = None;
    if let Some((r, c)) = &layout.lead {
        let (start, alpha, each) = give_way(*r, c, cover);
        if alpha > 0.01 {
            let base = ui.opacity;
            ui.opacity = base * alpha;
            let r = Rect { min: vec2(start, r.min.y + dy), max: vec2(r.max.x, r.max.y + dy) };
            let each: Vec<f32> = each.iter().map(|e| e * symbols).collect();
            hit = group(&mut ui, "lead", r, &kl, c, &each, glass, menus).filter(|_| alpha > 0.5).or(hit);
            ui.opacity = base;
        }
    }
    if let Some((r, c)) = &layout.trail {
        let all = vec![symbols; c.len()];
        hit = group(&mut ui, "trail", r.translate(vec2(0.0, dy)), &kt, c, &all, glass, menus).or(hit);
    }
    out.hit = hit.filter(|_| handed <= 0.001);
    out
}

/// One capsule of symbols: each cell presses on its own and the capsule
/// swells around it, as the library's button group does. The active item
/// sits on a tinted pill.
#[allow(clippy::too_many_arguments)]
fn group<A: Copy>(
    ui: &mut Ui,
    key: &str,
    rect: Rect,
    items: &[Item<A>],
    centres: &[f32],
    shown: &[f32],
    glass: f32,
    menus: &mut dyn FnMut(&mut Ui, A) -> bool,
) -> Option<A> {
    let id = ui.make_id(("doc shell group", key));
    let mut clicked = None;
    let mut bar = rect;
    let mut press: f32 = 0.0;
    let mut gels = Vec::with_capacity(items.len());
    let mut cells = Vec::with_capacity(items.len());
    let first = shown.iter().position(|a| *a > 0.01).unwrap_or(items.len());
    for (i, item) in items.iter().enumerate() {
        let x0 = if i <= first { rect.min.x } else { (centres[i - 1] + centres[i]) * 0.5 };
        let x1 = if i + 1 == items.len() { rect.max.x } else { (centres[i] + centres[i + 1]) * 0.5 };
        let cell = Rect { min: vec2(x0, rect.min.y), max: vec2(x1.max(x0), rect.max.y) };
        let cid = id.with((i, item.title));
        let res = if shown[i] > 0.5 {
            ui.interact(cid, cell, Sense::Click)
        } else {
            ui.interact(cid, cell, Sense::Hover)
        };
        let live = shown[i] > 0.5;
        if live && let Some(n) = ui.access(res.id, Role::Button, cell) {
            n.label(item.title);
            if item.active {
                n.selected(true);
            }
        }
        if live {
            ui.ctx.focusable(res.id);
        }
        if res.hovered && live {
            ui.ctx.cursor = Cursor::Pointer;
        }
        if res.clicked && item.enabled && live {
            ui.ctx.haptic(Feel::Tap);
            match item.kind {
                Kind::Menu(_) => ui.ctx.set_popup(cid.with("menu"), true),
                _ => clicked = Some(item.action),
            }
        }
        let g = PressEffect::update(ui.ctx, &res, 1.0);
        press = press.max(g.amount);
        if g.amount.abs() > 0.001 {
            bar = bar.union(g.rect.shrink2(vec2(0.0, 1.0)));
        }
        gels.push(g);
        cells.push((cid, cell));
    }
    // A menu takes the whole capsule with it: the capsule becomes the menu.
    let menus_in: Vec<Id> = items
        .iter()
        .enumerate()
        .filter(|(_, it)| matches!(it.kind, Kind::Menu(_)))
        .map(|(i, _)| cells[i].0.with("menu"))
        .collect();
    for mid in &menus_in {
        bar = bar.translate(fold_offset(ui.ctx, *mid));
    }
    let mut out_mid = None;
    for mid in &menus_in {
        ui.ctx.set(mid.with("shape"), Some((ui.ctx.frame, bar)));
        if hand_over(ui.ctx, *mid) {
            out_mid = Some(*mid);
        }
    }
    let handed = out_mid.is_some();
    let material = ui.ctx.theme.regular;
    let mut g = Glass::new(bar, Corner::Capsule, material);
    let a = ui.ctx.prepare_glass(id, &mut g, true);
    g.brightness = 0.02 * press;
    g.glow = gels.iter().filter_map(|g| g.glow).max_by(|a, b| a.1.total_cmp(&b.1));
    if let Some(mid) = out_mid {
        publish_look(ui.ctx, mid, material, &g);
    }
    if glass > 0.01 && !handed {
        g.presence *= glass;
        ui.painter().glass(&g);
    }
    let ink = a.surface().text_color();
    // The other symbols leave and come back with the capsule.
    let gone = out_mid.map_or(1.0, |mid| glyph_alpha(ui.ctx, mid, 0.22));
    for (i, item) in items.iter().enumerate() {
        if shown[i] <= 0.01 {
            continue;
        }
        let c = vec2(centres[i] + (gels[i].rect.center().x - cells[i].1.center().x), rect.center().y);
        let on = ui.ctx.animate_bool(id.with(("on", i)), item.active, Tuning::new(0.2, 1.0)) * shown[i];
        let on = on * gone;
        // Above the menu's fold while the capsule is its button.
        let over = |ui: &mut Ui, f: &mut dyn FnMut(&mut Ui)| match out_mid {
            Some(mid) => above_morph(ui, mid, |ui| f(ui)),
            None => f(ui),
        };
        if on > 0.001 {
            let w = (item.symbol.ink() + 20.0).max(BUTTON) * gels[i].scale;
            let w = w.min(2.0 * (c.x - rect.min.x).min(rect.max.x - c.x) - 10.0);
            let pill = Rect::from_center_size(c, vec2(w, (GROUP_H - 10.0) * gels[i].scale));
            over(ui, &mut |ui| ui.painter().fill(pill, Corner::Capsule, Color::BLUE.fade(on)));
        }
        if let Kind::Menu(width) = item.kind {
            let mid = cells[i].0.with("menu");
            let mut close = false;
            let action = item.action;
            popup_from(ui.ctx, mid, cells[i].1, bar, width, |ui| close = menus(ui, action));
            if close {
                ui.ctx.set_popup(mid, false);
            }
        }
        // A held item's symbol sinks a little, back to full when let go.
        let held = ui.ctx.animate_bool(id.with(("held", i)), gels[i].amount > 0.001, Tuning::new(0.18, 1.0));
        let color = ink.lerp(Color::WHITE, on).fade(shown[i] * gone * if item.enabled { 1.0 } else { 0.35 });
        over(ui, &mut |ui| item.symbol.draw(ui, c, gels[i].scale * (1.0 - 0.1 * held), color));
    }
    clicked
}

// ------------------------------------------------------------------ bands

/// The soft bands content scrolls under: one behind the status bar and the
/// top bar (the title is text outside glass, so it is the stronger one), a
/// lighter one under the bottom groups. Each 0 to 1.
pub fn edge_bands(ctx: &mut Context, m: &Metrics, top: f32, bottom: f32) {
    // Asked for every frame, even unseen, so it never comes back over the bars.
    let id = Id::new("doc shell bands");
    let layer = ctx.layer(id, Order::Bar);
    if top <= 0.002 && bottom <= 0.002 {
        return;
    }
    let screen = m.screen;
    let dark = ctx.theme.dark;
    let bg = if dark { Color::BLACK } else { Color::WHITE };
    let mut p = ctx.painter(layer, screen);
    if top > 0.002 {
        let end = m.top + BUTTON + 10.0;
        let soft = 14.0;
        let band = Rect { min: screen.min - vec2(0.0, 1.0), max: vec2(screen.max.x, end) };
        // One blur, fading out over a long edge. Stacked blurs each cost the
        // phone another pass over the screen on every scrolled frame.
        let feather = Feather { left: 0.0, top: 0.0, right: 0.0, bottom: soft * 2.0 };
        let mask = p.add_mask(band, 0.0, false, feather);
        p.with_mask(mask, |p| p.blur(band, 0.0, 6.0 * top));
        let solid = Rect { min: band.min, max: vec2(band.max.x, end - soft) };
        let wash = if dark { 0.38 } else { 0.42 } * top;
        p.fill(solid, 0.0, bg.fade(wash));
        let fade = Rect { min: vec2(band.min.x, end - soft), max: band.max };
        p.gradient(fade, 0.0, bg.fade(wash), bg.fade(0.0), vec2(0.0, 1.0));
    }
    if bottom > 0.002 {
        let start = m.bottom - GROUP_H - 24.0;
        let band = Rect { min: vec2(screen.min.x, start), max: screen.max + vec2(0.0, 1.0) };
        let wash = if dark { 0.12 } else { 0.2 } * bottom;
        p.gradient(band, 0.0, bg.fade(0.0), bg.fade(wash), vec2(0.0, 1.0));
    }
}

// ------------------------------------------------------------------ indicator

/// "2 of 19" under the top bar while the pages move: plain grey text, as
/// Preview's. Returns true when it was tapped.
pub fn page_indicator(ctx: &mut Context, m: &Metrics, alpha: f32, page: usize, count: usize) -> bool {
    if alpha <= 0.004 {
        return false;
    }
    let id = Id::new("doc shell page indicator");
    let layer = ctx.layer(id, Order::Bar);
    let at = vec2(m.screen.min.x + m.side + 20.0, m.top + BUTTON + 45.2);
    let mut ui = Ui::new(ctx, layer, id, Rect::from_min_size(at - vec2(0.0, 22.0), vec2(200.0, 44.0)));
    let text = format!("{} of {}", page + 1, count);
    let l = ui.layout_text(&text, &TextStyle::new(15.5));
    let dark = ui.ctx.theme.dark;
    let grey = if dark { Color::white(0.32) } else { Color::black(0.19) };
    ui.painter().text(vec2(at.x, at.y - l.size.y * 0.5), &l, grey.fade(alpha));
    let hit = Rect::from_min_size(vec2(at.x - 8.0, at.y - 22.0), vec2(l.size.x + 16.0, 44.0));
    let r = ui.interact(id, hit, Sense::Click);
    if let Some(n) = ui.access(id, Role::Button, hit) {
        n.label(format!("Page {} of {}, show the pages", page + 1, count));
    }
    alpha > 0.5 && r.clicked
}

// ------------------------------------------------------------------ text swap

/// A line of text that changes now and then: the old one slides up and is
/// gone within a tenth of a second, the new one comes in from below.
/// Nothing is ever left half faded.
#[derive(Default)]
pub struct Swap {
    now: String,
    old: String,
    at: f64,
}

const SWAP: f64 = 0.2;

impl Swap {
    /// Sets the text; a change starts the swap.
    pub fn set(&mut self, ctx: &Context, text: &str) {
        if self.now != text {
            if ctx.time - self.at > SWAP * 0.5 {
                self.old = std::mem::take(&mut self.now);
            }
            self.now.clear();
            self.now.push_str(text);
            self.at = if self.old.is_empty() { f64::NEG_INFINITY } else { ctx.time };
        }
    }

    /// Draws it with its top left at `at`.
    pub fn draw(&self, ui: &mut Ui, at: Vec2, style: &TextStyle, color: Color) {
        let t = ((ui.ctx.time - self.at) / SWAP).clamp(0.0, 1.0) as f32;
        if t < 1.0 {
            ui.ctx.request_repaint();
        }
        let new = ui.layout_text(&self.now, style);
        if t < 0.5 {
            let old = ui.layout_text(&self.old, style);
            let a = 1.0 - t * 2.0;
            ui.painter().text(at - vec2(0.0, 5.0 * t), &old, color.fade(a * a));
        }
        let a = smoothstep(0.25, 1.0, t);
        ui.painter().text(at + vec2(0.0, 5.0 * (1.0 - a)), &new, color.fade(a));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn metrics(w: f32, h: f32, top: f32, foot: f32) -> Metrics {
        let screen = rust_glass::rect(0.0, 0.0, w, h);
        let side = if w >= 414.0 { 20.0 } else { 16.0 };
        Metrics { screen, side, top: top.max(MIN_TOP), bottom: h - GROUP_FOOT.max(foot + 8.0) }
    }

    type Inks = Vec<(f32, u8)>;

    /// Markup, Fill & Sign, Edit Text | Info, Share, Find.
    fn preview() -> (Inks, Inks) {
        (vec![(20.2, 90), (28.0, 80), (22.5, 70)], vec![(9.6, 60), (17.9, 85), (19.1, 75)])
    }

    #[test]
    fn groups_sit_where_preview_puts_them() {
        let m = metrics(428.0, 926.0, 47.0, 20.0);
        let (l, t) = preview();
        let b = bottom_layout(&m, &l, &t);
        let (lr, lc) = b.lead.unwrap();
        let (tr, tc) = b.trail.unwrap();
        // Measured on the owner's iPhone: 27.65..204.8 and 241.2..400.0.
        assert!((lr.min.x - 28.0).abs() < 0.5 && (lr.max.x - 204.8).abs() < 2.0, "{lr:?}");
        assert!((tr.max.x - 400.0).abs() < 0.5 && (tr.min.x - 241.2).abs() < 2.0, "{tr:?}");
        assert!((lr.height() - 48.0).abs() < 0.01 && (926.0 - lr.max.y - 28.5).abs() < 0.01);
        assert!((lc[1] - 115.7).abs() < 1.5 && (tc[1] - 319.0).abs() < 1.5, "{lc:?} {tc:?}");
        assert!(b.dropped.is_empty());
    }

    #[test]
    fn narrower_phones_keep_the_sizes_and_give_up_a_tool() {
        let (l, t) = preview();
        // As on the iPhone: margins, symbols and spacing stay; only the room
        // between the groups changes.
        for (w, tools) in [(428.0, 3), (412.0, 3), (402.0, 3), (392.0, 2), (360.0, 2), (320.0, 1)] {
            let m = metrics(w, 860.0, 24.0, 16.0);
            let b = bottom_layout(&m, &l, &t);
            let (lr, lc) = b.lead.clone().unwrap();
            let (tr, tc) = b.trail.clone().unwrap();
            assert_eq!(lc.len(), tools, "{w}: {b:?}");
            assert_eq!(tc.len(), 3, "{w}");
            assert!((lr.min.x - 28.0).abs() < 0.01 && (w - tr.max.x - 28.0).abs() < 0.01, "{w}: {lr:?} {tr:?}");
            assert!(tr.min.x - lr.max.x >= MIN_GAP - 0.01, "{w}: {lr:?} {tr:?}");
            assert!((tr.width() - 159.75).abs() < 0.5, "{w}: the spacing stays: {tr:?}");
            // What goes is the tools of least priority, last first.
            assert!(b.dropped.iter().all(|d| d.0), "{w}: {b:?}");
        }
    }

    #[test]
    fn the_foot_keeps_clear_of_the_navigation_bar() {
        let m = metrics(412.0, 892.0, 28.0, 48.0);
        assert!((m.bottom - (892.0 - 56.0)).abs() < 0.01, "{}", m.bottom);
        // At the safe area; a hidden status bar with no cutout still leaves room.
        assert!((m.top - 28.0).abs() < 0.01);
        assert!((metrics(412.0, 892.0, 0.0, 20.0).top - MIN_TOP).abs() < 0.01);
    }

    #[test]
    fn the_sidebar_leaves_the_last_tool_as_preview_leaves_selection() {
        let m = metrics(428.0, 926.0, 47.0, 20.0);
        let (l, t) = preview();
        let (r, c) = bottom_layout(&m, &l, &t).lead.unwrap();
        let (start, group, each) = give_way(r, &c, 134.5);
        // Preview keeps its last tool, Selection, 134 to 204 points across.
        assert!(group > 0.99 && (start - 146.5).abs() < 0.01, "{start} {group}");
        assert!(each[0] < 0.01 && each[1] < 0.01 && each[2] > 0.99, "{each:?}");
        // Nothing covers: all of it.
        assert_eq!(give_way(r, &c, 0.0), (r.min.x, 1.0, vec![1.0; 3]));
        // On a narrow phone what is left never reaches under the column.
        let m = metrics(360.0, 780.0, 24.0, 16.0);
        let (r, c) = bottom_layout(&m, &l, &t).lead.unwrap();
        let (start, group, _) = give_way(r, &c, 134.5);
        assert!(group < 0.01 || start >= 134.5, "{start} {group} {r:?} {c:?}");
    }

    #[test]
    fn too_little_room_drops_the_least_needed() {
        let m = metrics(200.0, 700.0, 24.0, 16.0);
        let (l, t) = preview();
        let b = bottom_layout(&m, &l, &t);
        assert!(!b.dropped.is_empty());
        assert_eq!(b.dropped[0], (true, 2), "the tool of least priority goes first");
        assert!(b.trail.is_some(), "Info, Share and Find stay");
    }
}
