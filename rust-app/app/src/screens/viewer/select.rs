//! Text selection: a long press selects the word under the finger, two
//! teardrop handles stretch it (a glass lens magnifies what is under the
//! finger meanwhile), and a glass card by it marks, copies, translates,
//! shares or reads it. A mouse drag over text selects it too.
//! A tap anywhere clears it.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use rust_glass::Painter;
use rust_glass::accessibility::Role;
use rust_glass::prelude::*;

use super::canvas::{Overlay, PageMap};
use crate::backend::{Backend, Fetch, PageText, PtRect};
use crate::mock::DocId;

/// How far from a word a long press still takes it, in screen points.
const SLOP: f32 = 12.0;
use super::annotate::MarkupKind;

const KNOB: f32 = 9.0;
const LENS: f32 = 96.0;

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
    dragging: Option<u8>,
    /// When the drag-tick haptic last fired (35 ms floor).
    last_tick_at: f64,
    asks: Vec<Ask>,
    /// What the document allows and whether Read aloud runs (set each frame).
    perms: Perms,
    /// Counts menus, so each one unfolds from the start.
    epoch: u32,
    /// The menu is folded away (a handle or the mouse drags).
    hidden: bool,
    /// A mouse drag that began on text: its page and anchor glyph.
    mouse: Option<(usize, usize)>,
    /// The mouse has moved far enough to be a selection.
    mouse_moved: bool,
}

/// What the document allows, and what the screen is doing, for the menu.
#[derive(Clone, Copy, Debug, Default)]
pub struct Perms {
    /// The PDF allows copying text.
    pub copy: bool,
    /// The PDF allows annotating.
    pub annotate: bool,
    /// The text can be edited (Edit text, Bold).
    pub edit: bool,
    /// Read aloud is running: the row says "Read from here".
    pub reading: bool,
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
            self.sel = None;
            self.generation = generation;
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

    /// What the document allows, once a frame.
    pub fn set_perms(&mut self, perms: Perms) {
        self.perms = perms;
    }

    pub fn is_active(&self) -> bool {
        self.sel.is_some()
    }

    pub fn clear(&mut self) {
        self.sel = None;
        self.dragging = None;
        self.mouse = None;
    }

    /// What the menu asked for since the last call.
    pub fn take_asks(&mut self) -> Vec<Ask> {
        std::mem::take(&mut self.asks)
    }

    fn text(&self) -> Option<String> {
        let s = self.sel?;
        Some(self.texts.get(&s.page)?.text(s.range()))
    }
}

/// A teardrop handle hanging from `at` (the bottom of a line), its tip
/// toward the text: left for the start, right for the end.
fn handle(p: &mut Painter, at: Vec2, end: bool, color: Color) {
    let c = at + vec2(if end { KNOB } else { -KNOB }, KNOB);
    p.fill(Rect::from_center_size(c, Vec2::splat(KNOB * 2.0)), Corner::Capsule, color);
    // The corner that points at the text.
    let sq = Rect::from_min_size(if end { at } else { at - vec2(KNOB, 0.0) }, Vec2::splat(KNOB));
    p.fill(sq, 0.0, color);
}

impl Overlay for Select {
    fn show(&mut self, ui: &mut Ui, map: &PageMap) {
        if !ui.ctx.input.touch {
            self.mouse_select(ui, map);
        }
        let Some(sel) = self.sel else { return };
        let Some(text) = self.texts.get(&sel.page).cloned() else { return };
        if !map.visible().contains(&sel.page) && self.dragging.is_none() {
            return;
        }
        let accent = ui.ctx.theme.accent;
        let rects: Vec<Rect> =
            text.rects(sel.range()).iter().map(|r| map.rect_to_screen(sel.page, rect(r))).collect();
        let (Some(first), Some(last)) = (rects.first().copied(), rects.last().copied()) else { return };
        {
            let mut p = ui.painter();
            for r in &rects {
                p.fill(r.expand(1.0), 2.0, accent.alpha(0.26));
            }
            // The handles: a line down the edge, the drop under it.
            p.fill(
                Rect::from_min_size(vec2(first.min.x - 1.0, first.min.y), vec2(2.0, first.height())),
                0.0,
                accent,
            );
            p.fill(
                Rect::from_min_size(vec2(last.max.x - 1.0, last.min.y), vec2(2.0, last.height())),
                0.0,
                accent,
            );
            handle(&mut p, vec2(first.min.x, first.max.y), false, accent);
            handle(&mut p, vec2(last.max.x, last.max.y), true, accent);
        }
        // Dragging a handle moves that end to the glyph nearest the finger.
        let id = Id::new("viewer selection");
        let mut lens_at = None;
        for (k, at) in [
            (0u8, vec2(first.min.x - KNOB, first.max.y + KNOB)),
            (1u8, vec2(last.max.x + KNOB, last.max.y + KNOB)),
        ] {
            let hid = id.with(k);
            let r = ui.interact(hid, Rect::from_center_size(at, Vec2::splat(44.0)), Sense::Drag);
            if r.pressed || r.held {
                ui.ctx.claim_touch(hid);
            }
            if let Some(n) = ui.access(hid, Role::Slider, Rect::from_center_size(at, Vec2::splat(44.0))) {
                n.label(if k == 0 { "Selection start" } else { "Selection end" });
            }
            if r.held {
                self.dragging = Some(k);
                let finger = r.pointer.unwrap_or(at);
                // The finger is under the handle, the text a little above it.
                let aim = finger - vec2(0.0, KNOB * 2.0 + 4.0);
                let pt = map.to_page(sel.page, aim);
                if let Some(g) = text.nearest_glyph(pt.x, pt.y) {
                    let s = self.sel.as_mut().expect("checked");
                    let prev = *s;
                    let (lo, hi) = (s.anchor.min(s.focus), s.anchor.max(s.focus));
                    if k == 0 {
                        *s = Sel { page: s.page, anchor: hi, focus: g.min(hi) };
                    } else {
                        *s = Sel { page: s.page, anchor: lo, focus: g.max(lo) };
                    }
                    if *s != prev && ui.ctx.time - self.last_tick_at >= 0.035 {
                        self.last_tick_at = ui.ctx.time;
                        ui.ctx.haptic(Feel::Tick);
                    }
                }
                lens_at = Some(aim);
            } else if self.dragging == Some(k) {
                self.dragging = None;
            }
        }
        // The lens: glass that magnifies what is under the finger.
        if let Some(at) = lens_at {
            let layer = ui.ctx.layer(id.with("lens"), Order::Popup);
            let c = at - vec2(0.0, LENS * 0.5 + 24.0);
            let r = Rect::from_center_size(c, vec2(LENS * 1.3, LENS * 0.62));
            let mut g = Glass::new(r, Corner::Capsule, ui.ctx.theme.lens);
            ui.ctx.prepare_glass(id.with("lens"), &mut g, true);
            ui.ctx.painter(layer, ui.ctx.screen).glass(&g);
            ui.ctx.request_repaint();
        }
        // The menu: the card of the Kotlin app, unfolding out of the selection.
        if self.dragging.is_none() && !self.mouse_dragging() {
            self.menu(ui, map, sel, &text, first, last);
        } else if !self.hidden {
            // The menu folds away and unfolds afresh when it comes back.
            self.hidden = true;
            self.epoch = self.epoch.wrapping_add(1);
        }
    }

    fn tap(&mut self, _map: &PageMap, _at: Vec2) -> bool {
        if self.sel.is_some() {
            self.clear();
            return true;
        }
        false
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
        self.epoch = self.epoch.wrapping_add(1);
        true
    }
}

/// What a menu entry shows and does.
#[derive(Clone, Copy, PartialEq)]
enum Pic {
    Comment,
    Bold,
    Highlight,
    Underline,
    Strike,
    Edit,
    Copy,
    Translate,
    Share,
    Read,
}

impl Pic {
    /// Lucide's glyph on a 24 grid.
    fn data(self) -> &'static [&'static str] {
        match self {
            Pic::Comment => &[
                "M21 15 A2 2 0 0 1 19 17 L7 17 L3 21 L3 5 A2 2 0 0 1 5 3 L19 3 A2 2 0 0 1 21 5 Z",
                "M12 7 L12 13",
                "M9 10 L15 10",
            ],
            Pic::Bold => &[
                "M6 12 L15 12 A4 4 0 0 1 15 20 L7 20 A1 1 0 0 1 6 19 L6 5 A1 1 0 0 1 7 4 L14 4 A4 4 0 0 1 14 12",
            ],
            Pic::Highlight => &[
                "M9 11 L3 17 L3 20 L12 20 L15 17",
                "M22 12 L17.4 16.6 A2 2 0 0 1 14.6 16.6 L9.4 11.4 A2 2 0 0 1 9.4 8.6 L14 4",
            ],
            Pic::Underline => &["M6 4 L6 10 A6 6 0 0 0 18 10 L18 4", "M4 20 L20 20"],
            Pic::Strike => &["M16 4 L9 4 A3 3 0 0 0 6.17 8", "M14 12 A4 4 0 0 1 14 20 L6 20", "M4 12 L20 12"],
            Pic::Edit => &[
                "M12.5 22 L18 22 A2 2 0 0 0 20 20 L20 7 L15 2 L6 2 A2 2 0 0 0 4 4 L4 13.5",
                "M14 2 L14 8 L20 8",
                "M10.42 12.61 A2.1 2.1 0 1 1 13.39 15.58 L7.95 21 L4 22 L4.99 18.05 Z",
            ],
            Pic::Copy => &[
                "M10 8 L20 8 A2 2 0 0 1 22 10 L22 20 A2 2 0 0 1 20 22 L10 22 A2 2 0 0 1 8 20 L8 10 A2 2 0 0 1 10 8 Z",
                "M4 16 A2 2 0 0 1 2 14 L2 4 A2 2 0 0 1 4 2 L14 2 A2 2 0 0 1 16 4",
            ],
            Pic::Translate => &[
                "M5 8 L11 14",
                "M4 14 L10 8 L12 5",
                "M2 5 L14 5",
                "M7 2 L8 2",
                "M22 22 L17 12 L12 22",
                "M14 18 L20 18",
            ],
            Pic::Share => &[
                "M4 12 L4 20 A2 2 0 0 0 6 22 L18 22 A2 2 0 0 0 20 20 L20 12",
                "M16 6 L12 2 L8 6",
                "M12 2 L12 15",
            ],
            Pic::Read => &[
                "M11 5 L6 9 L2 9 L2 15 L6 15 L11 19 Z",
                "M15.54 8.46 A5 5 0 0 1 15.54 15.54",
                "M19.07 4.93 A10 10 0 0 1 19.07 19.07",
            ],
        }
    }
}

/// The parsed glyph paths, kept in the context.
type Cache = HashMap<u8, std::rc::Rc<Vec<rust_glass::path::Path>>>;

fn pic_paths(ctx: &mut Context, pic: Pic) -> std::rc::Rc<Vec<rust_glass::path::Path>> {
    let id = Id::new("viewer selection glyphs");
    let mut cache: Cache = ctx.take(id);
    let out = cache
        .entry(pic as u8)
        .or_insert_with(|| std::rc::Rc::new(pic.data().iter().map(|d| super::icons::parse(d)).collect()))
        .clone();
    ctx.set(id, cache);
    out
}

fn draw_pic(ui: &mut Ui, center: Vec2, size: f32, pic: Pic, color: Color) {
    use rust_glass::path::{LineCap, LineJoin, Stroke, Transform};
    let paths = pic_paths(ui.ctx, pic);
    let k = size / 24.0;
    let t = Transform::translate(vec2(-12.0, -12.0)).then(Transform::scale(k)).then_translate(center);
    let pen = Stroke::new(2.0).cap(LineCap::Round).join(LineJoin::Round);
    let mut p = ui.painter();
    for path in paths.iter() {
        p.stroke_path_transformed(path, t, &pen, color);
    }
}

/// The card's width, and the heights of its parts (Kotlin dp).
const CARD_W: f32 = 236.0;
const ICON_ROW: f32 = 61.0;
const TEXT_ROW: f32 = 44.0;

impl Select {
    fn mouse_dragging(&self) -> bool {
        self.mouse.is_some() && self.mouse_moved
    }

    /// A drag with the mouse's primary button over text selects it (the
    /// right and middle buttons and the wheel still move the page). Where
    /// there is no text under the pointer the page keeps the drag.
    fn mouse_select(&mut self, ui: &mut Ui, map: &PageMap) {
        let id = Id::new("viewer mouse select");
        let pointer = ui.ctx.input.pointer;
        let over_text = pointer.and_then(|at| map.hit(at)).is_some_and(|(page, pt)| {
            self.texts.get(&page).is_some_and(|t| t.word_at(pt.x, pt.y, 4.0 / map.scale(page).max(1e-3)).is_some())
        });
        let rect = if over_text || self.mouse.is_some() { map.area() } else { Rect::NOTHING };
        let r = ui.interact(id, rect, Sense::Drag);
        if r.pressed
            && let Some(at) = pointer
            && let Some((page, pt)) = map.hit(at)
            && let Some(glyph) = self.texts.get(&page).and_then(|t| t.nearest_glyph(pt.x, pt.y))
        {
            self.mouse = Some((page, glyph));
            self.mouse_moved = false;
        }
        if let Some((page, anchor)) = self.mouse {
            if r.held {
                let at = r.pointer.or(pointer).unwrap_or(Vec2::ZERO);
                if self.mouse_moved || (at - ui.ctx.input.press_origin).length() > 4.0 {
                    if !self.mouse_moved {
                        self.mouse_moved = true;
                        self.dragging = None;
                    }
                    let pt = map.to_page(page, at);
                    if let Some(g) = self.texts.get(&page).and_then(|t| t.nearest_glyph(pt.x, pt.y)) {
                        let next = Sel { page, anchor, focus: g };
                        if self.sel != Some(next) {
                            if ui.ctx.time - self.last_tick_at >= 0.035 && self.sel.is_some() {
                                self.last_tick_at = ui.ctx.time;
                                ui.ctx.haptic(Feel::Tick);
                            }
                            self.sel = Some(next);
                        }
                    }
                }
            } else {
                // Let go: a click that did not drag only clears what was selected.
                if !self.mouse_moved {
                    self.sel = None;
                }
                self.mouse = None;
                self.mouse_moved = false;
                self.hidden = false;
                self.epoch = self.epoch.wrapping_add(1);
            }
        }
    }

    /// The card by the selection, as the Kotlin app lays it out: an icon row
    /// (comment, bold, the three marks), a divider, then text rows, unfolding
    /// out of the selection on a spring.
    fn menu(&mut self, ui: &mut Ui, map: &PageMap, sel: Sel, text: &PageText, first: Rect, last: Rect) {
        let id = Id::new("viewer selection");
        let perms = self.perms;
        let words = self.text().unwrap_or_default();
        let page_rects: Vec<Rect> = text.rects(sel.range()).iter().map(rect).collect();
        self.hidden = false;

        let mut icons: Vec<(Pic, &str, bool)> = vec![(Pic::Comment, "Add comment", perms.annotate)];
        if perms.edit {
            icons.push((Pic::Bold, "Bold", true));
        }
        icons.extend([
            (Pic::Highlight, "Highlight", perms.annotate),
            (Pic::Underline, "Underline", perms.annotate),
            (Pic::Strike, "Strikethrough", perms.annotate),
        ]);
        let mut rows: Vec<(Pic, &str)> = Vec::new();
        if perms.edit {
            rows.push((Pic::Edit, "Edit text"));
        }
        if perms.copy {
            rows.push((Pic::Copy, "Copy text"));
            rows.push((Pic::Translate, "Translate"));
            rows.push((Pic::Share, "Share"));
        }
        rows.push((Pic::Read, if perms.reading { "Read from here" } else { "Read aloud" }));

        let area = map.area();
        let w = CARD_W.min(area.width() - 16.0);
        let h = 6.0 + ICON_ROW + 1.0 + 4.0 + TEXT_ROW * rows.len() as f32 + 6.0;
        let (a, b) = (vec2(first.min.x, first.min.y), vec2(last.max.x, last.max.y));
        let margin = 29.0;
        let max_bottom = area.max.y - super::quick::DOCK_H - 24.0;
        let below = b.y + margin;
        let y = if below + h < max_bottom { below } else { (a.y - margin - h).max(area.min.y + 70.0) };
        let x = ((a.x + b.x) * 0.5 - w * 0.5).clamp(area.min.x + 8.0, (area.max.x - w - 8.0).max(area.min.x + 8.0));
        let card = Rect::from_min_size(vec2(x, y), vec2(w, h));
        let opens_down = y > a.y;

        // Unfold: it grows out of the edge facing the text, wide first.
        let p = ui.ctx.animate(id.with(("unfold", self.epoch)), 1.0, rust_glass::motion::spring(0.68, 420.0));
        let origin = vec2(card.center().x, if opens_down { card.min.y } else { card.max.y });
        let (sx, sy) = (0.6 + 0.4 * p, 0.4 + 0.6 * p);
        let grow = |c: Vec2| origin + vec2((c.x - origin.x) * sx, (c.y - origin.y) * sy);
        let shown = Rect { min: grow(card.min), max: grow(card.max) };
        let alpha = (p * 1.6).clamp(0.0, 1.0);

        let layer = ui.ctx.layer(id.with("menu"), Order::Popup);
        let mut mu = Ui::new(ui.ctx, layer, id.with("menu"), card);
        mu.opacity = alpha;
        let s = mu.glass(id.with("menu glass"), shown, Corner::Radius(24.0), mu.ctx.theme.thick, true);
        mu.surface = s;
        let ink = mu.surface.text_color();
        let soft = mu.surface.secondary_color();

        let mut picked = None;
        // The icon row, evenly spaced.
        let cell = w / icons.len() as f32;
        for (i, (pic, label, enabled)) in icons.iter().enumerate() {
            let r = Rect::from_min_size(vec2(card.min.x + cell * i as f32, card.min.y + 6.0), vec2(cell, ICON_ROW));
            let res = mu.interact(id.with(("icon", i)), r, if *enabled { Sense::Click } else { Sense::Hover });
            if let Some(n) = mu.access(res.id, Role::Button, r) {
                n.label(*label);
            }
            let c = Rect::from_center_size(r.center(), Vec2::splat(48.0));
            if res.held && *enabled {
                mu.painter().fill(c, 24.0, ink.alpha(0.10));
            }
            draw_pic(&mut mu, r.center(), 24.0, *pic, if *enabled { ink } else { ink.alpha(0.35) });
            if res.clicked && *enabled {
                picked = Some(*pic);
            }
        }
        // The inset divider.
        let dy = card.min.y + 6.0 + ICON_ROW;
        mu.painter().fill(Rect::from_min_size(vec2(card.min.x + 16.0, dy), vec2(w - 32.0, 1.0)), 0.0, ink.alpha(0.12));
        // The rows: the label, its glyph at the end.
        for (i, (pic, label)) in rows.iter().enumerate() {
            let r = Rect::from_min_size(vec2(card.min.x, dy + 1.0 + 4.0 + TEXT_ROW * i as f32), vec2(w, TEXT_ROW));
            let res = mu.interact(id.with(("row", i)), r, Sense::Click);
            if let Some(n) = mu.access(res.id, Role::Button, r) {
                n.label(*label);
            }
            if res.held {
                mu.painter().fill(r.shrink2(vec2(6.0, 2.0)), 14.0, ink.alpha(0.08));
            }
            let l = mu.layout_text(label, &TextStyle::new(16.0).weight(Weight::Medium));
            mu.painter().text(vec2(r.min.x + 16.0, r.center().y - l.size.y * 0.5), &l, ink);
            draw_pic(&mut mu, vec2(r.max.x - 16.0 - 9.5, r.center().y), 19.0, *pic, soft);
            if res.clicked {
                picked = Some(*pic);
            }
        }

        let Some(pic) = picked else { return };
        mu.ctx.haptic(Feel::Tap);
        match pic {
            Pic::Comment => self.asks.push(Ask::Comment(sel.page, page_rects)),
            Pic::Bold => self.asks.push(Ask::Bold(sel.page, page_rects, words)),
            Pic::Highlight => self.asks.push(Ask::Mark(MarkupKind::Highlight, sel.page, page_rects)),
            Pic::Underline => self.asks.push(Ask::Mark(MarkupKind::Underline, sel.page, page_rects)),
            Pic::Strike => self.asks.push(Ask::Mark(MarkupKind::Strike, sel.page, page_rects)),
            Pic::Edit => {
                let at = page_rects.first().map_or(Vec2::ZERO, |r| r.center());
                self.asks.push(Ask::EditText(sel.page, at));
            }
            Pic::Copy => self.asks.push(Ask::Copy(words)),
            Pic::Translate => {
                crate::host::translate(mu.ctx, &words);
                self.clear();
            }
            Pic::Share => {
                crate::host::share_text(mu.ctx, &words);
                self.clear();
            }
            Pic::Read => self.asks.push(Ask::Read(sel.page, sel.range().start)),
        }
    }
}
