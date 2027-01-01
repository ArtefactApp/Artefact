//! Text selection: a long press selects the word under the finger, two
//! teardrop handles stretch it (the system magnifies what is under the
//! finger meanwhile), and iOS's edit menu by it, one glass capsule: Copy,
//! Highlight, Add Note, Read Aloud and a chevron. Highlight turns the
//! capsule into five colours, Underline and Strikethrough; the chevron opens
//! a menu of the rest (Translate, Share, Bold, Edit Text, and what a narrow
//! screen left out). A tap anywhere clears it.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use rust_glass::Painter;
use rust_glass::accessibility::Role;
use rust_glass::prelude::*;
use rust_glass::widgets::popup::{glyph_alpha, hand_over, popup_from, popup_progress, publish_fill};
use rust_glass::widgets::press::flat_press;

use super::canvas::{Overlay, PageMap};
use crate::backend::{Backend, Fetch, PageText, PtRect};
use crate::mock::DocId;

/// How far from a word a long press still takes it, in screen points.
const SLOP: f32 = 12.0;
use super::annotate::MarkupKind;
use super::annotate::glyph::{self, Mark};
use super::annotate::model::{Rgb, color_of};
use crate::kit::line_icons::Line;
use crate::kit::menu::{Art, Cell, Row, cells, menu_divider};

const KNOB: f32 = 9.0;

/// The edit menu: its height, the room over the selection, under it (past
/// the handles), a word's padding, the chevron's cell, a colour's and the
/// width of its menu.
const STRIP_H: f32 = 44.0;
const ABOVE: f32 = 10.0;
const BELOW: f32 = KNOB * 2.0 + 10.0;
const WORD_PAD: f32 = 13.0;
const CHEVRON_W: f32 = 42.0;
const SWATCH_W: f32 = 40.0;
const MORE_W: f32 = 230.0;

/// The highlight colours: yellow, green, blue, pink, purple.
const HIGHLIGHTS: [(Rgb, &str); 5] =
    [(0xFFD100, "Yellow"), (0x6AD928, "Green"), (0x5AC8FA, "Blue"), (0xFF6482, "Pink"), (0xAF7AFF, "Purple")];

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
    /// The selection's middle, top and bottom on screen, and where the menu
    /// may be.
    cx: f32,
    top: f32,
    bottom: f32,
    area: Rect,
    perms: Perms,
    sel: Sel,
    words: String,
    page_rects: Vec<Rect>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Item {
    Copy,
    Highlight,
    Note,
    Read,
    Translate,
    Share,
    Bold,
    EditText,
}

impl Item {
    fn label(self, reading: bool) -> &'static str {
        match self {
            Item::Copy => "Copy",
            Item::Highlight => "Highlight",
            Item::Note => "Add Note",
            Item::Read if reading => "Read From Here",
            Item::Read => "Read Aloud",
            Item::Translate => "Translate",
            Item::Share => "Share",
            Item::Bold => "Bold",
            Item::EditText => "Edit Text",
        }
    }

    fn art(self) -> Art {
        match self {
            Item::Copy => Icon::Copy.into(),
            Item::Highlight => Mark::Highlighter.into(),
            Item::Note => Mark::Comment.into(),
            Item::Read => Art::Line(Line::Speech),
            Item::Translate => Mark::Translate.into(),
            Item::Share => Icon::Share.into(),
            Item::Bold => Art::Line(Line::Bold),
            Item::EditText => Art::Line(Line::EditDoc),
        }
    }
}

/// The words of the capsule, in order.
fn strip_items(p: &Perms) -> Vec<Item> {
    let mut v = Vec::new();
    if p.copy {
        v.push(Item::Copy);
    }
    if p.annotate {
        v.extend([Item::Highlight, Item::Note]);
    }
    v.push(Item::Read);
    v
}

/// What the chevron's menu has, besides what did not fit the capsule.
fn more_items(p: &Perms) -> Vec<Item> {
    let mut v = Vec::new();
    if p.copy {
        v.extend([Item::Translate, Item::Share]);
    }
    if p.edit {
        v.extend([Item::Bold, Item::EditText]);
    }
    v
}

/// How many of the words, `widths` wide, a capsule in `room` holds beside
/// its chevron: the first ones, at least one.
fn fitting(widths: &[f32], room: f32) -> usize {
    let mut used = CHEVRON_W;
    let n = widths.iter().take_while(|w| {
        used += **w;
        used <= room
    });
    n.count().max(1).min(widths.len())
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
    /// Mark the selection (highlight, underline, strike): its page, one
    /// rectangle per line (points) and the colour picked (else the saved one).
    Mark(MarkupKind, usize, Vec<Rect>, Option<Rgb>),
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
    /// Position for the magnifier while the original finger is still down.
    held_at: Option<Vec2>,
    /// The system magnifier is out.
    magnified: bool,
    /// A tool of the page has the pointer: no selecting by mouse.
    no_mouse: bool,
    reading: bool,
    /// Highlight was tapped: the capsule has the colours.
    colors: bool,
    #[cfg(test)]
    menu_at: Rect,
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

    /// Where the edit menu was last drawn (the captures tap it).
    #[cfg(test)]
    pub fn menu_rect(&self) -> Rect {
        self.menu_at
    }

    pub fn clear(&mut self) {
        self.sel = None;
        self.dragging = None;
        self.colors = false;
    }

    /// What the menu asked for since the last call.
    pub fn take_asks(&mut self) -> Vec<Ask> {
        std::mem::take(&mut self.asks)
    }

    fn text(&self) -> Option<String> {
        let s = self.sel?;
        Some(self.texts.get(&s.page)?.text(s.range()))
    }

    /// The edit menu: fades and grows a little out of the selection, and
    /// goes when `open` is false.
    fn menu(&mut self, ui: &mut Ui, id: Id, open: bool) {
        let mid = id.with("menu");
        let more = mid.with("more");
        let p = ui.ctx.animate(mid.with("in"), open as u32 as f32, Tuning::new(0.26, 1.0));
        let p = p.clamp(0.0, 1.0);
        if !open {
            ui.ctx.set_popup(more, false);
        }
        if self.shot.is_none() {
            return;
        }
        if !open && p < 0.01 && popup_progress(ui.ctx, more) < 0.01 {
            self.shot = None;
            self.colors = false;
            return;
        }
        let Some(shot) = self.shot.clone() else { return };
        // Words to colours and back: the old go, then the new come, as the
        // capsule takes its new width.
        let turn = ui.ctx.animate(mid.with("colors"), self.colors as u32 as f32, Tuning::new(0.3, 1.0));
        let turn = turn.clamp(0.0, 1.0);
        let words_a = (1.0 - turn * 2.0).max(0.0);
        let colors_a = (turn * 2.0 - 1.0).max(0.0);

        let style = TextStyle::new(15.0).weight(Weight::Medium);
        let all = strip_items(&shot.perms);
        let labels: Vec<_> = all.iter().map(|i| ui.layout_text(i.label(self.reading), &style)).collect();
        let widths: Vec<f32> = labels.iter().map(|l| l.size.x + 2.0 * WORD_PAD).collect();
        let area = shot.area;
        let n = fitting(&widths, area.width() - 16.0);
        let mut rest: Vec<Item> = all[n..].to_vec();
        rest.extend(more_items(&shot.perms));
        let chevron = !rest.is_empty();
        let words_w = widths[..n].iter().sum::<f32>() + if chevron { CHEVRON_W } else { 8.0 };
        let colors_w = SWATCH_W * 7.0 + 16.0;
        let w = words_w + (colors_w - words_w) * turn;

        let above = shot.top - ABOVE - STRIP_H;
        let y = if above >= area.min.y + 64.0 {
            above
        } else {
            (shot.bottom + BELOW).min(area.max.y - 64.0 - STRIP_H).max(area.min.y + 8.0)
        };
        let x = (shot.cx - w * 0.5).clamp(area.min.x + 8.0, (area.max.x - w - 8.0).max(area.min.x + 8.0));
        let full = Rect::from_min_size(vec2(x, y), vec2(w, STRIP_H));
        #[cfg(test)]
        {
            self.menu_at = full;
        }
        let card = full.scale_from_center(0.9 + 0.1 * p, 0.9 + 0.1 * p);
        let layer = ui.ctx.layer(mid, Order::Popup);
        if open {
            ui.ctx.interact(mid.with("block"), card, Rect::EVERYTHING, layer, Sense::Hover);
        }
        let mut g = Glass::new(card, Corner::Capsule, ui.ctx.theme.regular).presence(p);
        let a = ui.ctx.prepare_glass(mid, &mut g, true);
        ui.ctx.painter(layer, Rect::EVERYTHING).glass(&g);
        let mut mu = Ui::new(ui.ctx, layer, mid, full);
        mu.surface = a.surface();
        mu.clip = card;
        mu.enabled = open;
        let ink = mu.surface.text_color();
        let line = ink.fade(0.14);
        let mut picked = None;
        let mut color = None;
        let mut mark = None;
        let mut chevron_at = None;

        if words_a > 0.0 {
            mu.opacity = p * words_a;
            let mut at = full.min.x + if chevron { 0.0 } else { 4.0 };
            for (i, item) in all[..n].iter().enumerate() {
                let r = Rect::from_min_size(vec2(at, full.min.y), vec2(widths[i], STRIP_H));
                at += widths[i];
                let res = mu.interact(mid.with(("word", i)), r, Sense::Click);
                let k = flat_press(mu.ctx, &res);
                let l = &labels[i];
                let shade = if res.held { 0.6 } else { 1.0 };
                mu.painter().text(r.center() - l.size * 0.5 * k, l, ink.fade(shade));
                if i + 1 < n || chevron {
                    let sep = Rect::from_center_size(vec2(r.max.x, r.center().y), vec2(1.0, 18.0));
                    mu.painter().fill(sep, 0.0, line);
                }
                if let Some(node) = mu.access(res.id, Role::Button, r) {
                    node.label(item.label(self.reading));
                }
                if res.clicked && open && !self.colors {
                    mu.ctx.haptic(Feel::Tap);
                    picked = Some(*item);
                }
            }
            if chevron {
                let cell = Rect::from_min_size(vec2(at, full.min.y), vec2(CHEVRON_W, STRIP_H));
                let home = Rect::from_center_size(cell.center(), Vec2::splat(36.0));
                chevron_at = Some(home);
                let res = mu.interact(mid.with("chevron"), cell, Sense::Click);
                let k = flat_press(mu.ctx, &res);
                mu.ctx.set(more.with("shape"), Some((mu.ctx.frame, home)));
                if hand_over(mu.ctx, more) {
                    publish_fill(mu.ctx, more, mu.surface.fill_color().fade(0.0));
                }
                let shown = glyph_alpha(mu.ctx, more, 0.22);
                rust_glass::widgets::popup::above_morph(&mut mu, more, |mu| mu.painter().icon(cell.center(), 16.0 * k, Icon::ChevronRight, ink.fade(shown)));
                if let Some(node) = mu.access(res.id, Role::Button, cell) {
                    node.label("More");
                }
                if res.clicked && open && !self.colors && !mu.ctx.popup_open(more) {
                    mu.ctx.haptic(Feel::Tap);
                    mu.ctx.set_popup(more, true);
                }
            }
        }
        if colors_a > 0.0 {
            mu.opacity = p * colors_a;
            let start = full.center().x - SWATCH_W * 3.5;
            for i in 0..7 {
                let r = Rect::from_min_size(
                    vec2(start + SWATCH_W * i as f32, full.min.y),
                    vec2(SWATCH_W, STRIP_H),
                );
                let res = mu.interact(mid.with(("swatch", i)), r, Sense::Click);
                let k = flat_press(mu.ctx, &res);
                let name = match i {
                    0..=4 => {
                        let dot = Rect::from_center_size(r.center(), Vec2::splat(26.0 * k));
                        let mut pt = mu.painter();
                        pt.fill(dot, Corner::Capsule, color_of(HIGHLIGHTS[i].0));
                        pt.stroke(dot, Corner::Capsule, 1.0, Color::black(0.12));
                        HIGHLIGHTS[i].1
                    }
                    5 => {
                        glyph::draw(&mut mu, r.center(), 22.0 * k, Mark::Underline, ink);
                        "Underline"
                    }
                    _ => {
                        glyph::draw(&mut mu, r.center(), 22.0 * k, Mark::Strikethrough, ink);
                        "Strikethrough"
                    }
                };
                if let Some(node) = mu.access(res.id, Role::Button, r) {
                    node.label(name);
                }
                if res.clicked && open && self.colors {
                    mu.ctx.haptic(Feel::Tap);
                    match i {
                        0..=4 => color = Some(HIGHLIGHTS[i].0),
                        5 => mark = Some(MarkupKind::Underline),
                        _ => mark = Some(MarkupKind::Strike),
                    }
                }
            }
        }

        // The rest, out of the chevron and back into it.
        let home = chevron_at.unwrap_or_else(|| {
            Rect::from_center_size(vec2(full.max.x - CHEVRON_W * 0.5, full.center().y), Vec2::splat(36.0))
        });
        let quick: Vec<Item> =
            rest.iter().copied().filter(|i| matches!(i, Item::Translate | Item::Share | Item::Bold)).collect();
        let rows: Vec<Item> = rest.iter().copied().filter(|i| !quick.contains(i)).collect();
        let reading = self.reading;
        let mut close = false;
        popup_from(ui.ctx, more, home, home, MORE_W, |m| {
            let row: Vec<Cell> = quick
                .iter()
                .map(|i| Cell { art: i.art(), label: i.label(reading), name: i.label(reading), enabled: true })
                .collect();
            if let Some(i) = cells(m, &row) {
                picked = Some(quick[i]);
                close = true;
            }
            if !quick.is_empty() && !rows.is_empty() {
                menu_divider(m);
            }
            for item in &rows {
                if Row::new(item.label(reading), item.art()).show(m) {
                    picked = Some(*item);
                }
            }
        });
        if close {
            ui.ctx.set_popup(more, false);
        }

        let Shot { sel, words, page_rects, .. } = shot;
        if let Some(c) = color {
            self.asks.push(Ask::Mark(MarkupKind::Highlight, sel.page, page_rects.clone(), Some(c)));
        }
        if let Some(kind) = mark {
            self.asks.push(Ask::Mark(kind, sel.page, page_rects.clone(), None));
        }
        let Some(item) = picked else { return };
        match item {
            Item::Highlight => self.colors = true,
            Item::Note => self.asks.push(Ask::Comment(sel.page, page_rects)),
            Item::Bold => self.asks.push(Ask::Bold(sel.page, page_rects, words)),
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
        let held_at = self.held_at.take();
        if let Some(at) = lens_at.or(held_at) {
            ui.ctx.magnify(Some(at));
            self.magnified = true;
        } else if std::mem::take(&mut self.magnified) {
            ui.ctx.magnify(None);
        }
        // The menu keeps to the selection's middle, over it when there is room.
        let sel_now = self.sel.unwrap_or(sel);
        let top = rects.iter().map(|r| r.min.y).fold(f32::MAX, f32::min);
        let bottom = rects.iter().map(|r| r.max.y).fold(f32::MIN, f32::max);
        self.shot = Some(Shot {
            cx: (first.min.x + last.max.x) * 0.5,
            top,
            bottom,
            area: map.area(),
            perms: self.perms,
            sel: sel_now,
            words: self.text().unwrap_or_default(),
            page_rects: text.rects(sel_now.range()).iter().map(rect).collect(),
        });
        // It steps aside while a handle or the mouse drags.
        let dragged = held_at.is_some() || self.dragging.is_some() || std::mem::take(&mut self.mouse_drag);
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

    fn extend_hold(&mut self, map: &PageMap, origin: Vec2, at: Vec2, held: bool) {
        let Some((page, pt)) = map.hit(origin) else { return };
        let Some(text) = self.texts.get(&page) else { return };
        let slop = SLOP / map.scale(page).max(1e-3);
        let Some(first) = text.word_at(pt.x, pt.y, slop) else { return };
        let end = map.to_page(page, at);
        let Some(last) = text.word_at(end.x, end.y, f32::INFINITY) else { return };
        self.sel = Some(Sel {
            page,
            anchor: first.start.min(last.start),
            focus: first.end.max(last.end) - 1,
        });
        self.held_at = held.then_some(at);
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
        self.colors = false;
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
        assert_eq!(strip_items(&all), vec![Item::Copy, Item::Highlight, Item::Note, Item::Read]);
        assert_eq!(more_items(&all).len(), 4);
        let locked = Perms { copy: false, annotate: false, edit: false };
        assert_eq!(strip_items(&locked), vec![Item::Read]);
        assert!(more_items(&locked).is_empty());
    }

    #[test]
    fn a_narrow_screen_keeps_the_first_words() {
        let words = [61.0, 91.0, 92.0, 102.0];
        assert_eq!(fitting(&words, 412.0), 4);
        assert_eq!(fitting(&words, 344.0), 3);
        assert_eq!(fitting(&words, 40.0), 1);
    }
}
