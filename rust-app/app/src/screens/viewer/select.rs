//! Text selection: a long press selects the word under the finger, two
//! teardrop handles stretch it (a glass lens magnifies what is under the
//! finger meanwhile), and a small glass menu above it copies or shares it.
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
    Share(String),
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
        // The menu, above the selection (below it when there is no room).
        if self.dragging.is_none() {
            let area = map.area();
            let top = rects.iter().map(|r| r.min.y).fold(f32::MAX, f32::min);
            let bottom = rects.iter().map(|r| r.max.y).fold(f32::MIN, f32::max);
            let cx = rects.iter().map(|r| r.center().x).sum::<f32>() / rects.len() as f32;
            let (w, h) = (520.0_f32.min(area.width() - 24.0), 44.0);
            let y =
                if top - h - 14.0 > area.min.y + 100.0 { top - h - 14.0 } else { bottom + KNOB * 2.0 + 14.0 };
            let x = (cx - w * 0.5).clamp(area.min.x + 12.0, area.max.x - 12.0 - w);
            let menu = Rect::from_min_size(vec2(x, y), vec2(w, h));
            let layer = ui.ctx.layer(id.with("menu"), Order::Popup);
            let mut mu = Ui::new(ui.ctx, layer, id.with("menu"), menu);
            let s = mu.glass(id.with("menu glass"), menu, Corner::Capsule, mu.ctx.theme.regular, true);
            mu.surface = s;
            let words = self.text().unwrap_or_default();
            let page_rects: Vec<Rect> = text.rects(sel.range()).iter().map(rect).collect();
            let labels = ["Copy", "Highlight", "Underline", "Strikethrough", "Comment", "Share", "Read"];
            let cell = w / labels.len() as f32;
            for (i, label) in labels.iter().enumerate() {
                let r = Rect::from_min_size(vec2(menu.min.x + cell * i as f32, menu.min.y), vec2(cell, h))
                    .shrink(3.0);
                mu.in_rect(("sel menu", i), r, |ui| {
                    if ui.add(Button::new(label).plain().width(r.width())).clicked() {
                        self.asks.push(match i {
                            0 => Ask::Copy(words.clone()),
                            1 => Ask::Mark(MarkupKind::Highlight, sel.page, page_rects.clone()),
                            2 => Ask::Mark(MarkupKind::Underline, sel.page, page_rects.clone()),
                            3 => Ask::Mark(MarkupKind::Strike, sel.page, page_rects.clone()),
                            4 => Ask::Comment(sel.page, page_rects.clone()),
                            5 => Ask::Share(words.clone()),
                            _ => Ask::Read(sel.page, sel.range().start),
                        });
                    }
                });
            }
            // Edit text and Bold in a second capsule over the first (a phone
            // is too narrow for nine cells in one).
            let (w2, y2) = (176.0, y - h - 6.0);
            let y2 = if y2 > area.min.y + 60.0 { y2 } else { y + h + 6.0 };
            let menu2 = Rect::from_min_size(vec2((x + (w - w2) * 0.5).max(area.min.x + 12.0), y2), vec2(w2, h));
            let layer2 = mu.ctx.layer(id.with("menu2"), Order::Popup);
            let mut m2 = Ui::new(mu.ctx, layer2, id.with("menu2"), menu2);
            let g2 = m2.glass(id.with("menu2 glass"), menu2, Corner::Capsule, m2.ctx.theme.regular, true);
            m2.surface = g2;
            for (i, label) in ["Edit text", "Bold"].iter().enumerate() {
                let r = Rect::from_min_size(vec2(menu2.min.x + w2 * 0.5 * i as f32, menu2.min.y), vec2(w2 * 0.5, h))
                    .shrink(3.0);
                m2.in_rect(("sel menu 2", i), r, |ui| {
                    if ui.add(Button::new(label).plain().width(r.width())).clicked() {
                        self.asks.push(if i == 0 {
                            let at = page_rects.first().map_or(Vec2::ZERO, |r| r.center());
                            Ask::EditText(sel.page, at)
                        } else {
                            Ask::Bold(sel.page, page_rects.clone(), words.clone())
                        });
                    }
                });
            }
            let ink = mu.surface.separator_color();
            for i in 1..labels.len() {
                let sx = menu.min.x + cell * i as f32;
                mu.painter().fill(
                    Rect::from_center_size(vec2(sx, menu.center().y), vec2(1.0, h * 0.5)),
                    0.0,
                    ink,
                );
            }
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
        true
    }
}
