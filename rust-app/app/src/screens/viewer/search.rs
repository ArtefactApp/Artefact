//! Find in document: the library's search button stretching into a search
//! bar beside Back, Previous and Next beside it, how many matches under it,
//! and the matches painted on the pages (the current one stronger).
//!
//! The backend searches page by page from the page being read; the hits
//! come in while it runs.

use std::sync::Arc;

use rust_glass::input::Key;
use rust_glass::prelude::*;

use super::bars;
use super::canvas::{Overlay, PageMap};
use crate::backend::{Backend, SearchHit, SearchOptions};
use crate::mock::DocId;

/// The query waits this long after the last key before it runs.
const DEBOUNCE: f64 = 0.25;

/// What Find remembers.
#[derive(Default)]
pub struct Search {
    /// Find is open (the bar is out or on its way).
    pub open: bool,
    query: String,
    /// The query the backend runs, and when the field last changed.
    asked: String,
    /// The query the "words are pictures" notice was shown for.
    told: String,
    changed_at: f64,
    hits: Arc<Vec<SearchHit>>,
    done: bool,
    /// The match shown, an index into `hits`.
    current: Option<usize>,
    /// The bar is still on screen (closing).
    alive: bool,
    /// Go to the current match on the next frame.
    reveal: bool,
    /// Settings, Extra Features: show which match of how many (set each frame).
    pub show_count: bool,
}

/// What Find asks of the screen.
pub enum Ask {
    /// Show this match: page and its first rectangle.
    Reveal(usize, Rect),
}

impl Search {
    pub fn start(&mut self) {
        self.open = true;
        self.alive = true;
    }

    /// Closes Find and forgets the matches.
    pub fn close(&mut self, backend: &mut dyn Backend, doc: DocId) {
        self.open = false;
        self.query.clear();
        self.asked.clear();
        self.hits = Arc::new(Vec::new());
        self.current = None;
        backend.cancel_search(doc);
    }

    /// The search finished and found nothing, and the notice for it was not shown yet.
    pub fn untold_empty(&mut self) -> bool {
        let empty = self.open && !self.asked.is_empty() && self.done && self.hits.is_empty();
        if empty && self.told != self.asked {
            self.told = self.asked.clone();
            return true;
        }
        false
    }

    /// The bar is on screen: the top bar's own content fades meanwhile.
    pub fn is_shown(&self) -> bool {
        self.open || self.alive
    }

    /// Runs the query and takes the matches in. Once a frame while open.
    pub fn update(&mut self, ctx: &mut Context, backend: &mut dyn Backend, doc: DocId, from_page: usize) {
        if !self.open {
            return;
        }
        let q = self.query.trim().to_string();
        if q != self.asked {
            if ctx.time - self.changed_at >= DEBOUNCE {
                self.asked = q.clone();
                self.current = None;
                self.hits = Arc::new(Vec::new());
                backend.search(doc, &q, SearchOptions::default(), from_page as u32);
            } else {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(
                    DEBOUNCE - (ctx.time - self.changed_at) + 0.01,
                ));
            }
        }
        if let Some(s) = backend.search_state(doc)
            && s.query.trim() == self.asked
        {
            if !Arc::ptr_eq(&s.hits, &self.hits) {
                self.hits = s.hits.clone();
                if self.current.is_none() && !self.hits.is_empty() {
                    self.current = Some(0);
                    self.reveal = true;
                }
            }
            self.done = s.done;
            if !s.done {
                ctx.request_repaint_after(std::time::Duration::from_millis(40));
            }
        }
    }

    fn step(&mut self, dir: i32) {
        let n = self.hits.len();
        if n == 0 {
            return;
        }
        let i = self.current.map_or(0, |c| (c as i32 + dir).rem_euclid(n as i32) as usize);
        self.current = Some(i);
        self.reveal = true;
    }

    /// The match to bring into view, once.
    pub fn take_reveal(&mut self) -> Option<Ask> {
        if !std::mem::take(&mut self.reveal) {
            return None;
        }
        let h = self.hits.get(self.current?)?;
        let r = h.rects.first()?;
        Some(Ask::Reveal(h.page as usize, Rect { min: vec2(r.x0, r.y0), max: vec2(r.x1, r.y1) }))
    }

    /// The bar, in the top bar's row, from `left` to the right edge. Returns
    /// whether Find closed itself (its close button or Escape).
    pub fn bar(&mut self, ctx: &mut Context, row: Rect, left: f32) -> bool {
        if !self.is_shown() {
            return false;
        }
        let id = Id::new("viewer find");
        let layer = ctx.layer(id, Order::Bar);
        let mut ui = Ui::new(ctx, layer, id, row);
        let group_w = 2.0 * (bars::BUTTON + 4.0);
        let bar = Rect {
            min: vec2(left, row.center().y - bars::BUTTON * 0.5),
            max: vec2(row.max.x - bars::SIDE - group_w - 8.0, row.center().y + bars::BUTTON * 0.5),
        };
        let before = self.open;
        let mut closed = false;
        bars::sized(&mut ui, |ui| {
            ui.in_rect("find bar", bar, |ui| {
                let r = SearchButton::new(&mut self.query)
                    .hint("Find in document")
                    .width(bar.width())
                    .open(&mut self.open)
                    .show(ui);
                if r.changed {
                    self.changed_at = ui.ctx.time;
                }
                if r.submitted {
                    self.step(1);
                }
                self.alive = r.open;
            });
            if self.open {
                let group = Rect::from_min_size(
                    vec2(row.max.x - bars::SIDE - group_w, bar.min.y - 2.0),
                    vec2(group_w, bars::BUTTON + 4.0),
                );
                ui.in_rect("find steps", group, |ui| {
                    let items = [(Icon::ChevronUp, "Previous match"), (Icon::ChevronDown, "Next match")];
                    match ButtonGroup::new(&items).show(ui) {
                        Some(0) => self.step(-1),
                        Some(_) => self.step(1),
                        None => {}
                    }
                });
            }
        });
        if self.open && ui.ctx.input.take_key(Key::Escape) {
            self.open = false;
        }
        if before && !self.open {
            closed = true;
        }
        // The clear button at the end of the field, while there is a query.
        let fill = ui.ctx.animate_bool(id.with("clear shown"), self.open && !self.query.is_empty(), Tuning::new(0.2, 1.0));
        if fill > 0.01 {
            let field_end = bar.min.x + bar.width() - bars::BUTTON - 8.0;
            let c = vec2(field_end - 22.0, bar.center().y);
            let hit = Rect::from_center_size(c, Vec2::splat(34.0));
            let res = ui.interact(id.with("clear"), if self.open { hit } else { Rect::NOTHING }, Sense::Click);
            if let Some(n) = ui.access(res.id, rust_glass::accessibility::Role::Button, hit) {
                n.label("Clear");
            }
            let ink = ui.surface.secondary_color();
            let k = fill * if res.held { 0.9 } else { 1.0 };
            ui.painter().fill(Rect::from_center_size(c, Vec2::splat(18.0 * k)), Corner::Capsule, ink.alpha(0.22 * fill));
            ui.painter().icon(c, 10.0 * k, Icon::Close, ink.fade(fill));
            if res.clicked && self.open {
                self.query.clear();
                self.changed_at = ui.ctx.time;
                self.hits = Arc::new(Vec::new());
                self.current = None;
                ui.ctx.haptic(Feel::Tap);
            }
        }
        // How many, under the bar: "n of m" only when Extra Features asks
        // for it; "No matches" always.
        if self.open && !self.asked.is_empty() {
            let text = match (self.hits.len(), self.current) {
                (0, _) if self.done => "No matches".to_string(),
                (0, _) => String::new(),
                (_, _) if !self.show_count => String::new(),
                (n, Some(c)) => format!("{} of {}", c + 1, n),
                (n, None) => format!("{n} matches"),
            };
            if text.is_empty() {
                return closed;
            }
            let l = ui.layout_text(&text, &TextStyle::new(12.5).weight(Weight::Medium));
            let r = Rect::from_min_size(vec2(bar.min.x, row.max.y + 2.0), l.size + vec2(24.0, 12.0));
            let s = ui.glass(id.with("count"), r, Corner::Capsule, ui.ctx.theme.regular, true);
            ui.painter().text(r.min + vec2(12.0, 6.0), &l, s.text_color());
        }
        closed
    }

    /// The matches on the pages, as an overlay.
    pub fn overlay(&mut self) -> Hits<'_> {
        Hits { search: self }
    }
}

/// Paints the matches over the pages.
pub struct Hits<'a> {
    search: &'a mut Search,
}

impl Overlay for Hits<'_> {
    fn show(&mut self, ui: &mut Ui, map: &PageMap) {
        if self.search.hits.is_empty() {
            return;
        }
        let visible = map.visible();
        let mut p = ui.painter();
        for (i, h) in self.search.hits.iter().enumerate() {
            let page = h.page as usize;
            if !visible.contains(&page) {
                continue;
            }
            let current = Some(i) == self.search.current;
            let c = if current { Color::hex(0xE8461E).alpha(0.6) } else { Color::hex(0xFFE24D).alpha(0.4) };
            for r in &h.rects {
                let s = map.rect_to_screen(page, Rect { min: vec2(r.x0, r.y0), max: vec2(r.x1, r.y1) });
                p.fill(s.expand(1.0), 2.0, c);
            }
        }
    }
}
