//! Text selection: a long press selects the word under the finger, two
//! teardrop handles stretch it (the system magnifies what is under the
//! finger meanwhile), and a glass menu card by it (an icon row, a divider,
//! text rows) marks, copies, translates, shares or reads it. A tap anywhere
//! clears it.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use rust_glass::Painter;
use rust_glass::accessibility::Role;
use rust_glass::prelude::*;
use rust_glass::widgets::press::flat_press;

use super::canvas::{Overlay, PageMap};
use super::sheets::pressed;
use crate::backend::{Backend, Fetch, PageText, PtRect};
use crate::mock::DocId;

/// How far from a word a long press still takes it, in screen points.
const SLOP: f32 = 12.0;
use super::annotate::MarkupKind;
use super::annotate::glyph::{self, Mark};
use crate::kit::line_icons::{self, Line};

const KNOB: f32 = 9.0;

/// The menu: its width, the room between it and the selection, its rows.
const MENU_W: f32 = 236.0;
const MENU_GAP: f32 = 29.0;
const PAD: f32 = 6.0;
const ICONS_H: f32 = 61.0;
const ROW_H: f32 = 46.0;

/// What the document lets the menu do.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Perms {
    copy: bool,
    annotate: bool,
    edit: bool,
}

impl Default for Perms {
    fn default() -> Self {
        Self { copy: true, annotate: true, edit: true }
    }
}

/// The menu as last shown, kept so it can fade away.
#[derive(Clone)]
struct Shot {
    rect: Rect,
    down: bool,
    perms: Perms,
    sel: Sel,
    words: String,
    page_rects: Vec<Rect>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Item {
    Comment,
    Bold,
    Highlight,
    Underline,
    Strike,
    EditText,
    Copy,
    Translate,
    Share,
    Read,
}

impl Item {
    fn label(self) -> &'static str {
        match self {
            Item::Comment => "Add comment",
            Item::Bold => "Bold",
            Item::Highlight => "Highlight",
            Item::Underline => "Underline",
            Item::Strike => "Strikethrough",
            Item::EditText => "Edit text",
            Item::Copy => "Copy text",
            Item::Translate => "Translate",
            Item::Share => "Share",
            Item::Read => "Read aloud",
        }
    }

    fn draw(self, ui: &mut Ui, c: Vec2, size: f32, ink: Color) {
        match self {
            Item::Comment => glyph::draw(ui, c, size, Mark::Comment, ink),
            Item::Highlight => glyph::draw(ui, c, size, Mark::Highlighter, ink),
            Item::Underline => glyph::draw(ui, c, size, Mark::Underline, ink),
            Item::Strike => glyph::draw(ui, c, size, Mark::Strikethrough, ink),
            Item::Translate => glyph::draw(ui, c, size, Mark::Translate, ink),
            Item::Bold => line_icons::draw(ui, c, size, Line::Bold, ink),
            Item::EditText => line_icons::draw(ui, c, size, Line::EditDoc, ink),
            Item::Read => line_icons::draw(ui, c, size, Line::Speech, ink),
            Item::Copy => ui.painter().icon(c, size, Icon::Copy, ink),
            Item::Share => ui.painter().icon(c, size, Icon::Share, ink),
        }
    }
}

/// The icon row: each with whether the document allows it.
fn icon_row(p: &Perms) -> Vec<(Item, bool)> {
    let mut v = vec![(Item::Comment, p.annotate)];
    if p.edit {
        v.push((Item::Bold, true));
    }
    v.extend([(Item::Highlight, p.annotate), (Item::Underline, p.annotate), (Item::Strike, p.annotate)]);
    v
}

/// The text rows under the divider.
fn text_rows(p: &Perms) -> Vec<Item> {
    let mut v = Vec::new();
    if p.edit {
        v.push(Item::EditText);
    }
    if p.copy {
        v.extend([Item::Copy, Item::Translate, Item::Share]);
    }
    v.push(Item::Read);
    v
}

fn menu_height(p: &Perms) -> f32 {
    PAD + ICONS_H + 5.0 + ROW_H * text_rows(p).len() as f32 + PAD
}

/// A selection on one page: glyph indices, `anchor` where it began.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Sel {
    page: usize,
    anchor: usize,
    focus: usize,
}

impl Sel {
    fn range(&self) -> Range<usize> {
        self.anchor.min(self.focus)..self.anchor.max(self.focus) + 1
    }
}

/// What the selection asks of the screen.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    Copy(String),
    /// Mark the selection (highlight, underline, strike): its page and one
    /// rectangle per line (points).
    Mark(MarkupKind, usize, Vec<Rect>),
    /// A comment on the selection.
    Comment(usize, Vec<Rect>),
    /// Read aloud from the selection's first glyph: page, glyph.
    Read(usize, usize),
    /// Edit PDF at the selection's first line: page, a point of it (page points).
    EditText(usize, Vec2),
    /// Bold for the selected words (#127): page, a rectangle per line, the words.
    Bold(usize, Vec<Rect>, String),
}

/// What text selection remembers.
#[derive(Default)]
pub struct Select {
    texts: HashMap<usize, Arc<PageText>>,
    generation: u64,
    sel: Option<Sel>,
    /// The handle being dragged: 0 the start, 1 the end.
    dragging: Option<Grab>,
    /// When the drag-tick haptic last fired (35 ms floor).
    last_tick_at: f64,
    asks: Vec<Ask>,
    perms: Perms,
    shot: Option<Shot>,
    /// A mouse drag is selecting this frame: the menu waits.
    mouse_drag: bool,
    /// The system magnifier is out.
    magnified: bool,
    /// A tool of the page has the pointer: no selecting by mouse.
    no_mouse: bool,
    reading: bool,
}

fn rect(r: &PtRect) -> Rect {
    Rect { min: vec2(r.x0, r.y0), max: vec2(r.x1, r.y1) }
}

impl Select {
    /// Asks the backend for the text of the pages on screen (and keeps what
    /// it has), so a long press finds its word at once.
    pub fn prefetch(&mut self, backend: &mut dyn Backend, doc: DocId, pages: Range<usize>, generation: u64) {
        if generation != self.generation {
            self.texts.clear();
            self.clear();
            self.generation = generation;
        }
        if let Fetch::Ready(info) = backend.info(doc) {
            self.perms = Perms {
                copy: info.can_copy,
                annotate: info.can_annotate,
                edit: info.read_only.as_deref().is_none_or(str::is_empty),
            };
        }
        for p in pages {
            if !self.texts.contains_key(&p)
                && let Fetch::Ready(t) = backend.page_text(doc, p as u32)
            {
                self.texts.insert(p, t);
            }
        }
        if self.texts.len() > 24 {
            let keep: Vec<usize> = self.sel.iter().map(|s| s.page).collect();
            self.texts.retain(|p, _| keep.contains(p));
        }
    }

    /// Read aloud is running: its row says "Read from here".
    pub fn set_reading(&mut self, on: bool) {
        self.reading = on;
    }

    /// Turns mouse selection off while Edit PDF is on.
    pub fn set_mouse_select(&mut self, on: bool) {
        self.no_mouse = !on;
    }

    #[cfg(test)]
    pub(super) fn selected_text(&self) -> Option<String> {
        self.text()
    }

    pub fn is_active(&self) -> bool {
        self.sel.is_some()
    }

    pub fn clear(&mut self) {
        self.sel = None;
        self.dragging = None;
    }

    /// What the menu asked for since the last call.
    pub fn take_asks(&mut self) -> Vec<Ask> {
        std::mem::take(&mut self.asks)
    }

    fn text(&self) -> Option<String> {
        let s = self.sel?;
        Some(self.texts.get(&s.page)?.text(s.range()))
    }

    /// The menu card: unfolds out of the selection on the glass spring
    /// (0.68 damping, stiffness 420), folds back when `open` is false.
    fn menu(&mut self, ui: &mut Ui, id: Id, open: bool) {
        let mid = id.with("menu");
        let p = ui.ctx.animate(mid.with("unfold"), open as u32 as f32, Tuning::new(0.31, 0.68));
        let alpha = (p * 1.6).clamp(0.0, 1.0);
        let Some(shot) = &self.shot else { return };
        if !open && alpha < 0.01 {
            self.shot = None;
            return;
        }
        let full = shot.rect;
        let size = vec2(full.width() * (0.6 + 0.4 * p), full.height() * (0.4 + 0.6 * p));
        let min_y = if shot.down { full.min.y } else { full.max.y - size.y };
        let card = Rect::from_min_size(vec2(full.center().x - size.x * 0.5, min_y), size);
        let layer = ui.ctx.layer(mid, Order::Popup);
        if open {
            ui.ctx.interact(mid.with("block"), card, Rect::EVERYTHING, layer, Sense::Hover);
        }
        let mut g = Glass::new(card, Corner::Radius(22.0), ui.ctx.theme.regular).presence(alpha);
        let a = ui.ctx.prepare_glass(mid, &mut g, true);
        ui.ctx.painter(layer, Rect::EVERYTHING).glass(&g);
        let mut mu = Ui::new(ui.ctx, layer, mid, full);
        mu.surface = a.surface();
        mu.clip = card;
        mu.opacity = alpha;
        mu.enabled = open;
        let ink = mu.surface.text_color();
        let mut picked = None;
        let icons = icon_row(&shot.perms);
        let cell = full.width() / icons.len() as f32;
        for (i, (item, allowed)) in icons.iter().enumerate() {
            let c = vec2(full.min.x + cell * (i as f32 + 0.5), full.min.y + PAD + ICONS_H * 0.5);
            let r = Rect::from_center_size(c, vec2(cell.min(46.0), 48.0));
            let res = mu.interact(mid.with(("icon", i)), r, Sense::Click);
            let k = flat_press(mu.ctx, &res);
            let tint = if !*allowed { ink.fade(0.35) } else { ink };
            item.draw(&mut mu, c, 23.0 * k, tint);
            if let Some(n) = mu.access(res.id, Role::Button, r) {
                n.label(item.label());
            }
            if res.clicked && *allowed && open {
                mu.ctx.haptic(Feel::Tap);
                picked = Some(*item);
            }
        }
        let mut y = full.min.y + PAD + ICONS_H;
        let line = ink.fade(0.12);
        mu.painter().fill(Rect::from_min_size(vec2(full.min.x + 16.0, y), vec2(full.width() - 32.0, 1.0)), 0.0, line);
        y += 5.0;
        for (i, item) in text_rows(&shot.perms).iter().enumerate() {
            let r = Rect::from_min_size(vec2(full.min.x, y), vec2(full.width(), ROW_H));
            y += ROW_H;
            let res = mu.interact(mid.with(("row", i)), r, Sense::Click);
            // The wash under a held row fades in and out.
            let wash = pressed(mu.ctx, &res);
            if wash > 0.01 {
                mu.painter().fill(r.shrink2(vec2(6.0, 1.0)), 12.0, ink.fade(0.07 * wash));
            }
            item.draw(&mut mu, vec2(r.min.x + 30.0, r.center().y), 20.0, ink);
            let label = if *item == Item::Read && self.reading { "Read from here" } else { item.label() };
            let t = mu.layout_text(label, &TextStyle::new(16.0));
            mu.painter().text(vec2(r.min.x + 54.0, r.center().y - t.size.y * 0.5), &t, ink);
            if let Some(n) = mu.access(res.id, Role::Button, r) {
                n.label(label);
            }
            if res.clicked && open {
                mu.ctx.haptic(Feel::Tap);
                picked = Some(*item);
            }
        }
        let Some(item) = picked else { return };
        let Shot { sel, words, page_rects, .. } = shot.clone();
        match item {
            Item::Comment => self.asks.push(Ask::Comment(sel.page, page_rects)),
            Item::Bold => self.asks.push(Ask::Bold(sel.page, page_rects, words)),
            Item::Highlight => self.asks.push(Ask::Mark(MarkupKind::Highlight, sel.page, page_rects)),
            Item::Underline => self.asks.push(Ask::Mark(MarkupKind::Underline, sel.page, page_rects)),
            Item::Strike => self.asks.push(Ask::Mark(MarkupKind::Strike, sel.page, page_rects)),
            Item::EditText => {
                let at = page_rects.first().map_or(Vec2::ZERO, |r| r.center());
                self.asks.push(Ask::EditText(sel.page, at));
            }
            Item::Copy => self.asks.push(Ask::Copy(words)),
            Item::Translate => {
                crate::host::translate(ui.ctx, &words);
                self.clear();
            }
            Item::Share => {
                crate::host::share_text(ui.ctx, &words);
                self.clear();
            }
            Item::Read => self.asks.push(Ask::Read(sel.page, sel.range().start)),
        }
    }
}

/// Keep the pointer id and opposite (exclusive) boundary fixed across a crossing.
#[derive(Clone, Copy)]
struct Grab {
    id: u8,
    fixed: usize,
    offset: Vec2,
}

impl Grab {
    fn stretch(self, page: usize, glyph: usize) -> Sel {
        let anchor = if glyph < self.fixed { self.fixed - 1 } else { self.fixed };
        Sel { page, anchor, focus: glyph }
    }

    fn start_id(self, range: Range<usize>) -> u8 {
        if range.end == self.fixed { self.id } else { 1 - self.id }
    }
}

fn drop_offset(start: bool, ch: char) -> Vec2 {
    use unicode_bidi::{BidiClass, bidi_class};
    let rtl = matches!(bidi_class(ch), BidiClass::R | BidiClass::AL);
    vec2(if start != rtl { -KNOB } else { KNOB }, if start { -KNOB } else { KNOB })
}

fn handle(p: &mut Painter, tip: Vec2, offset: Vec2, height: f32, color: Color) {
    let top = if offset.y < 0.0 { tip.y } else { tip.y - height };
    p.fill(Rect::from_min_size(vec2(tip.x - 1.0, top), vec2(2.0, height)), 0.0, color);
    p.fill(Rect::from_center_size(tip + offset, Vec2::splat(KNOB * 2.0)), Corner::Capsule, color);
    p.fill(Rect::from_center_size(tip + offset * 0.5, Vec2::splat(KNOB)), 0.0, color);
}

impl Overlay for Select {
    fn show(&mut self, ui: &mut Ui, map: &PageMap) {
        let id = Id::new("viewer selection");
        let live = self.sel.and_then(|s| Some((s, self.texts.get(&s.page)?.clone())));
        let Some((sel, text)) = live else {
            self.menu(ui, id, false);
            return;
        };
        if !map.visible().contains(&sel.page) && self.dragging.is_none() {
            self.menu(ui, id, false);
            return;
        }
        let accent = ui.ctx.theme.accent;
        let rects: Vec<Rect> =
            text.rects(sel.range()).iter().map(|r| map.rect_to_screen(sel.page, rect(r))).collect();
        let (Some(first), Some(last)) = (rects.first().copied(), rects.last().copied()) else {
            self.menu(ui, id, false);
            return;
        };
        {
            let mut p = ui.painter();
            for r in &rects {
                p.fill(r.expand(1.0), 2.0, accent.alpha(0.26));
            }
        }
        let mut lens_at = None;
        let range = sel.range();
        let start_id = self.dragging.map_or(0, |grab| grab.start_id(range.clone()));
        for k in [0u8, 1] {
            let start = k == start_id;
            let index = if start { range.start } else { range.end - 1 };
            let Some(glyph) = text.glyphs.get(index) else { continue };
            let bounds = map.rect_to_screen(sel.page, rect(&glyph.rect));
            let offset = drop_offset(start, glyph.ch);
            let tip = vec2(
                if offset.x < 0.0 { bounds.min.x } else { bounds.max.x },
                if start { bounds.min.y } else { bounds.max.y },
            );
            handle(&mut ui.painter(), tip, offset, bounds.height(), accent);
            let at = tip + offset;
            let hid = id.with(k);
            let hit = Rect::from_center_size(at, Vec2::splat(44.0));
            let r = ui.interact(hid, hit, Sense::Drag);
            if r.pressed || r.held {
                ui.ctx.claim_touch(hid);
            }
            if let Some(n) = ui.access(hid, Role::Slider, hit) {
                n.label(if start { "Selection start" } else { "Selection end" });
            }
            let finger = r.pointer.unwrap_or(at);
            if r.pressed || (r.held && self.dragging.is_none()) {
                self.dragging = Some(Grab {
                    id: k,
                    fixed: if start { range.end } else { range.start },
                    offset: bounds.center() - finger,
                });
            }
            if let Some(grab) = self.dragging.filter(|g| g.id == k) {
                let aim = finger + grab.offset;
                if (r.held || r.released) && r.pointer.is_some() {
                    let pt = map.to_page(sel.page, aim);
                    if let Some(g) = text.nearest_glyph(pt.x, pt.y) {
                        let next = grab.stretch(sel.page, g);
                        if next.range() != range && ui.ctx.time - self.last_tick_at >= 0.035 {
                            self.last_tick_at = ui.ctx.time;
                            ui.ctx.haptic(Feel::Tick);
                        }
                        self.sel = Some(next);
                    }
                }
                if r.held && !r.released {
                    lens_at = Some(aim);
                } else {
                    self.dragging = None;
                }
            }
        }
        // The system's own magnifier follows the finger; Windows has none.
        if let Some(at) = lens_at {
            ui.ctx.magnify(Some(at));
            self.magnified = true;
        } else if std::mem::take(&mut self.magnified) {
            ui.ctx.magnify(None);
        }
        // Where the menu goes: below the selection when there is room, else above.
        let area = map.area();
        let sel_now = self.sel.unwrap_or(sel);
        let top = rects.iter().map(|r| r.min.y).fold(f32::MAX, f32::min);
        let bottom = rects.iter().map(|r| r.max.y).fold(f32::MIN, f32::max);
        let cx = (first.min.x + last.max.x) * 0.5;
        let h = menu_height(&self.perms);
        let below = bottom + MENU_GAP;
        let max_bottom = area.max.y - 64.0;
        let (y, down) = if below + h < max_bottom {
            (below, true)
        } else {
            let up = top - MENU_GAP - h;
            let y = up.max(area.min.y + 64.0).min((max_bottom - h).max(area.min.y + 8.0));
            (y, false)
        };
        let x = (cx - MENU_W * 0.5).clamp(area.min.x + 8.0, (area.max.x - MENU_W - 8.0).max(area.min.x + 8.0));
        self.shot = Some(Shot {
            rect: Rect::from_min_size(vec2(x, y), vec2(MENU_W, h)),
            down,
            perms: self.perms,
            sel: sel_now,
            words: self.text().unwrap_or_default(),
            page_rects: text.rects(sel_now.range()).iter().map(rect).collect(),
        });
        // It steps aside while a handle or the mouse drags.
        let dragged = self.dragging.is_some() || std::mem::take(&mut self.mouse_drag);
        self.menu(ui, id, !dragged);
    }

    fn tap(&mut self, _map: &PageMap, _at: Vec2) -> bool {
        if self.sel.is_some() {
            self.clear();
            return true;
        }
        false
    }

    fn drag_select(&mut self, map: &PageMap, from: Vec2, to: Vec2) -> bool {
        if self.no_mouse {
            return false;
        }
        let Some((page, pt)) = map.hit(from) else { return false };
        let Some(text) = self.texts.get(&page) else { return false };
        // Only a drag that starts on words; elsewhere the page moves.
        let slop = SLOP / map.scale(page).max(1e-3);
        if text.word_at(pt.x, pt.y, slop).is_none() {
            return false;
        }
        let end = map.to_page(page, to);
        let (Some(anchor), Some(focus)) = (text.nearest_glyph(pt.x, pt.y), text.nearest_glyph(end.x, end.y)) else {
            return false;
        };
        self.sel = Some(Sel { page, anchor, focus });
        self.mouse_drag = true;
        true
    }

    fn long_press(&mut self, map: &PageMap, at: Vec2) -> bool {
        let Some((page, pt)) = map.hit(at) else { return false };
        let Some(text) = self.texts.get(&page) else { return false };
        let slop = SLOP / map.scale(page).max(1e-3);
        let Some(word) = text.word_at(pt.x, pt.y, slop) else { return false };
        if word.is_empty() {
            return false;
        }
        self.sel = Some(Sel { page, anchor: word.start, focus: word.end - 1 });
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crossing_keeps_the_opposite_boundary_and_swaps_handles() {
        for (id, fixed) in [(0, 8), (1, 3)] {
            let grab = Grab { id, fixed, offset: Vec2::ZERO };
            for glyph in [2, 7, 8, 10, 3, 1] {
                let range = grab.stretch(0, glyph).range();
                assert_eq!(range, glyph.min(fixed)..(glyph + 1).max(fixed));
                assert_eq!(grab.start_id(range) == id, glyph < fixed);
            }
        }
    }

    #[test]
    fn drops_face_outward_at_each_end_in_both_directions() {
        assert_eq!(drop_offset(true, 'a'), vec2(-KNOB, -KNOB));
        assert_eq!(drop_offset(false, 'a'), vec2(KNOB, KNOB));
        for ch in ['ش', 'א'] {
            assert_eq!(drop_offset(true, ch), vec2(KNOB, -KNOB));
            assert_eq!(drop_offset(false, ch), vec2(-KNOB, KNOB));
        }
    }

    #[test]
    fn the_menu_follows_the_permissions() {
        let all = Perms::default();
        assert_eq!(icon_row(&all).len(), 5);
        assert_eq!(text_rows(&all).len(), 5);
        let locked = Perms { copy: false, annotate: false, edit: false };
        assert!(icon_row(&locked).iter().all(|(_, ok)| !ok));
        assert_eq!(text_rows(&locked), vec![Item::Read]);
        assert!(menu_height(&locked) < menu_height(&all));
    }
}
