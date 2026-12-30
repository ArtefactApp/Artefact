//! Find in document, as Preview's: at the foot, above the keyboard, a Close
//! circle, the field with its search options (Match Case, Whole Words) and
//! the count, and Previous and Next in one capsule; the matches painted on
//! the pages (the current one stronger). The top bar stays.
//!
//! The backend searches page by page from the page being read; the hits
//! come in while it runs.

use std::sync::Arc;

use rust_glass::accessibility::Role;
use rust_glass::input::Key;
use rust_glass::prelude::*;
use rust_glass::widgets::popup::{glyph_alpha, hand_over, popup_from, publish_fill};
use rust_glass::widgets::press::{PressEffect, flat_press};

use super::canvas::{Overlay, PageMap};
use crate::kit::doc_shell::{self as shell, Metrics, Symbol};
use crate::kit::field::{self, Field};
use crate::kit::menu::{Art, Row};
use crate::backend::{Backend, Fetch, SearchHit, SearchOptions};
use crate::mock::DocId;

/// The toast action of the "words are pictures" notice; the app takes it and
/// opens Recognize text.
pub const RECOGNIZE: &str = "find recognize text";

/// Whether the count of matches shows (Settings, Extra Features), put in the
/// context by the app.
pub const SHOW_COUNT: &str = "pref search count";

/// The bar's height, the gap between its pieces, its margin and its room
/// over the keyboard, measured on the owner's iPhone.
const HEIGHT: f32 = 48.0;
const SPACE: f32 = 8.0;
const SIDE: f32 = 16.0;
const STEPS_W: f32 = 88.0;
const OPTIONS_W: f32 = 200.0;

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
    /// How far the bar is up, 0 to 1.
    rise: f32,
    /// The field takes the keyboard on the next frame.
    focus: bool,
    options: SearchOptions,
    /// The options the backend runs.
    asked_options: SearchOptions,
    /// Go to the current match on the next frame.
    reveal: bool,
    /// The count label as last shown, kept while it fades.
    label: String,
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
        self.focus = true;
    }

    /// How far the bar has the foot: the viewer's groups leave as it comes.
    pub fn rise(&self) -> f32 {
        self.rise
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
        if q != self.asked || self.options != self.asked_options {
            if ctx.time - self.changed_at >= DEBOUNCE {
                self.asked = q.clone();
                self.asked_options = self.options;
                self.current = None;
                self.hits = Arc::new(Vec::new());
                backend.search(doc, &q, self.options, from_page as u32);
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
        self.tell_pictures(ctx, backend, doc);
    }

    /// Nothing found because the pages are pictures of words: says so, with a
    /// way to recognize them.
    fn tell_pictures(&mut self, ctx: &mut Context, backend: &mut dyn Backend, doc: DocId) {
        if self.asked.is_empty() || !self.done || !self.hits.is_empty() || self.told == self.asked {
            return;
        }
        let Fetch::Ready(info) = backend.info(doc) else { return };
        let mut pictures = !info.pages.is_empty();
        for p in 0..info.pages.len().min(3) {
            match backend.page_text(doc, p as u32) {
                Fetch::Ready(t) => pictures &= t.glyphs.is_empty(),
                Fetch::Pending => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(60));
                    return;
                }
                Fetch::Failed(_) => pictures = false,
            }
        }
        self.told = self.asked.clone();
        if pictures {
            ctx.toast_with_action(Some(Icon::Search), "These words are pictures.", "Recognize text", RECOGNIZE);
        }
    }

    /// Keep the field focused while stepping, including on Android where F3 arrives as Enter.
    pub(super) fn keyboard(&mut self, ctx: &mut Context) {
        let Some((_, m)) = ctx.input.keys.iter().find(|(k, _)| *k == Key::Enter).copied() else { return };
        if m.alt || m.ctrl || m.command {
            return;
        }
        ctx.input.take_key(Key::Enter);
        if self.query.trim() != self.asked {
            self.changed_at = ctx.time - DEBOUNCE;
        } else {
            self.step(if m.shift { -1 } else { 1 });
        }
        ctx.request_repaint();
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

    /// The bar, on the viewer's bottom row or over the keyboard. Returns
    /// whether Find closed itself (its close button or Escape).
    pub fn bar(&mut self, ctx: &mut Context, m: &Metrics) -> bool {
        let id = Id::new("viewer find");
        self.rise = ctx.animate_bool(id.with("rise"), self.open, Tuning::new(0.34, 1.0));
        self.alive = self.open || self.rise > 0.002;
        // It comes as the viewer's groups have left: glass never crosses glass.
        let shown = ((self.rise - 0.5) * 2.0).clamp(0.0, 1.0);
        if !self.alive || shown <= 0.002 {
            return false;
        }
        let foot = m.bottom.min(ctx.usable_area().max.y - SPACE);
        let row = Rect {
            min: vec2(m.screen.min.x + SIDE, foot - HEIGHT),
            max: vec2(m.screen.max.x - SIDE, foot),
        }
        .translate(vec2(0.0, (1.0 - shown) * (HEIGHT + 24.0)));
        let layer = ctx.layer(id, Order::Bar);
        let mut ui = Ui::new(ctx, layer, id, row);
        ui.opacity = shown;
        let close = Rect::from_min_size(row.min, Vec2::splat(HEIGHT));
        let steps = Rect { min: vec2(row.max.x - STEPS_W, row.min.y), max: row.max };
        let field = Rect {
            min: vec2(close.max.x + SPACE, row.min.y),
            max: vec2(steps.min.x - SPACE, row.max.y),
        };
        // The bar takes its touches: none reach the page under it.
        ui.interact(id.with("block"), row, Sense::Hover);
        let before = self.open;
        if shell::circle(&mut ui, close, id.with("close"), Symbol::Icon(Icon::Close), "Close", false, false)
            && self.open
        {
            self.open = false;
        }
        self.field(&mut ui, id, field);
        self.steps(&mut ui, id, steps);
        // After the bar: an open menu takes Escape before Find does.
        if self.open && ui.ctx.input.take_key(Key::Escape) {
            self.open = false;
        }
        before && !self.open
    }

    /// The field: search options, the words, how many, and Clear.
    fn field(&mut self, ui: &mut Ui, id: Id, rect: Rect) {
        let mut g = Glass::new(rect, Corner::Capsule, ui.ctx.theme.regular);
        let a = ui.ctx.prepare_glass(id.with("field"), &mut g, true);
        ui.painter().glass(&g);
        let surface = a.surface();
        let outer = ui.surface;
        ui.surface = surface;
        let ink = surface.text_color();
        let grey = surface.secondary_color();
        let text_id = id.with("text");
        // A tap anywhere in the capsule writes in it.
        if ui.interact(id.with("field tap"), rect, Sense::Click).clicked {
            self.focus = true;
        }

        // Search options, out of the magnifier.
        let menu = id.with("options");
        let home = Rect::from_center_size(vec2(rect.min.x + 27.0, rect.center().y), Vec2::splat(40.0));
        let r = ui.interact(menu.with("button"), home, Sense::Click);
        let k = flat_press(ui.ctx, &r);
        ui.ctx.focusable(r.id);
        if let Some(n) = ui.access(r.id, Role::Button, home) {
            n.label("Search options");
        }
        if r.clicked && !ui.ctx.popup_open(menu) {
            ui.ctx.haptic(Feel::Tap);
            ui.ctx.set_popup(menu, true);
        }
        ui.ctx.set(menu.with("shape"), Some((ui.ctx.frame, home)));
        if hand_over(ui.ctx, menu) {
            publish_fill(ui.ctx, menu, surface.fill_color().fade(0.0));
        }
        let glyph = ink.fade(glyph_alpha(ui.ctx, menu, 0.22));
        let c = home.center();
        ui.painter().icon(c, 22.0 * k, Icon::Search, glyph);
        ui.painter().icon(c + vec2(13.0, 1.0), 11.0 * k, Icon::ChevronDown, glyph);
        let mut options = self.options;
        popup_from(ui.ctx, menu, home, home, OPTIONS_W, |ui| {
            let mark = |on: bool| if on { Art::from(Icon::Check) } else { Art::None };
            if Row::new("Match Case", mark(options.case_sensitive)).show(ui) {
                options.case_sensitive = !options.case_sensitive;
            }
            if Row::new("Whole Words", mark(options.whole_words)).show(ui) {
                options.whole_words = !options.whole_words;
            }
        });
        if options != self.options {
            self.options = options;
            self.changed_at = ui.ctx.time - DEBOUNCE;
            ui.ctx.request_repaint();
        }

        // Clear at the end, the count before it.
        let mut end = rect.max.x - 10.0;
        let typed = !self.query.is_empty();
        let t = ui.ctx.animate_bool(id.with("clear"), typed, Tuning::new(0.2, 1.0));
        if t > 0.01 {
            let cr = Rect::from_center_size(vec2(end - 16.0, rect.center().y), Vec2::splat(36.0));
            let res = ui.interact(id.with("clear button"), cr, Sense::Click);
            ui.painter().icon(cr.center(), 13.0, Icon::Close, grey.fade(t * if res.held { 0.6 } else { 1.0 }));
            if let Some(n) = ui.access(res.id, Role::Button, cr) {
                n.label("Clear");
            }
            if res.clicked && typed {
                ui.ctx.haptic(Feel::Tap);
                self.query.clear();
                self.changed_at = ui.ctx.time;
                self.focus = true;
            }
            end -= 34.0 * t;
        }
        // The position only when Extra Features asks; "No matches" always.
        let show = ui.ctx.try_get::<bool>(Id::new(SHOW_COUNT)).unwrap_or(false);
        let text = (typed && !self.asked.is_empty())
            .then(|| count_label(self.hits.len(), self.current, self.done, show))
            .flatten();
        let t = ui.ctx.animate_bool(id.with("count shown"), text.is_some(), Tuning::new(0.2, 1.0));
        if let Some(text) = text {
            self.label = text;
        }
        if t > 0.01 && typed {
            let mut l = ui.layout_text(&self.label, &TextStyle::new(13.0));
            if end - l.size.x - rect.min.x < 180.0 {
                let short = self.label.replace("No matches", "0").replace("Searching...", "\u{2026}");
                l = ui.layout_text(&short, &TextStyle::new(13.0));
            }
            ui.painter().text(vec2(end - 4.0 - l.size.x, rect.center().y - l.size.y * 0.5), &l, grey.fade(t));
            end -= (l.size.x + 10.0) * t;
        }

        let x = rect.min.x + 62.0;
        let h = 24.0;
        let at = Rect {
            min: vec2(x, rect.center().y - h * 0.5),
            max: vec2(end.max(x + 40.0), rect.center().y + h * 0.5),
        };
        let focus = std::mem::take(&mut self.focus);
        let query = &mut self.query;
        let out = ui.in_rect("find words", at, |ui| {
            Field::new(text_id, query)
                .hint("Find")
                .style(TextStyle::new(18.0))
                .ink(ink)
                .hint_ink(grey)
                .width(at.width())
                .focus(focus)
                .show(ui)
        });
        if out.changed {
            self.changed_at = ui.ctx.time;
        }
        if out.enter {
            self.step(1);
        }
        // The bar's other buttons leave the keyboard up.
        field::keep_focus(ui.ctx, text_id, rect.expand2(vec2(rect.min.x + SPACE, 0.0)));
        ui.surface = outer;
    }

    /// Previous and Next, one capsule.
    fn steps(&mut self, ui: &mut Ui, id: Id, rect: Rect) {
        let half = rect.width() * 0.5;
        let cells = [(Icon::ChevronUp, "Previous match", -1), (Icon::ChevronDown, "Next match", 1)];
        let mut press: f32 = 0.0;
        let mut drawn = Vec::with_capacity(2);
        for (i, (icon, label, dir)) in cells.into_iter().enumerate() {
            let cell = Rect::from_min_size(rect.min + vec2(half * i as f32, 0.0), vec2(half, rect.height()));
            let r = ui.interact(id.with(label), cell, Sense::Click);
            let gel = PressEffect::update(ui.ctx, &r, 1.0);
            press = press.max(gel.amount);
            ui.ctx.focusable(r.id);
            if let Some(n) = ui.access(r.id, Role::Button, cell) {
                n.label(label);
            }
            if r.clicked && !self.hits.is_empty() {
                ui.ctx.haptic(Feel::Tap);
                self.step(dir);
            }
            drawn.push((icon, cell.center(), gel.scale));
        }
        let mut g = Glass::new(rect, Corner::Capsule, ui.ctx.theme.regular);
        let a = ui.ctx.prepare_glass(id.with("steps"), &mut g, true);
        g.brightness = 0.02 * press;
        ui.painter().glass(&g);
        let ink = a.surface().text_color().fade(if self.hits.is_empty() { 0.35 } else { 1.0 });
        for (icon, c, scale) in drawn {
            ui.painter().icon(c, 20.0 * scale, icon, ink);
        }
    }

    /// The matches on the pages, as an overlay.
    pub fn overlay(&mut self) -> Hits<'_> {
        Hits { search: self }
    }
}

/// What the pill under the bar says: "No matches" always, the position only
/// when the setting asks.
fn count_label(n: usize, current: Option<usize>, done: bool, show: bool) -> Option<String> {
    match (n, current) {
        (0, _) if done => Some("No matches".into()),
        _ if !show => None,
        (0, _) => Some("Searching...".into()),
        (n, Some(c)) => Some(format!("{} of {}{}", c + 1, n, if done { "" } else { "+" })),
        (n, None) => Some(format!("{n} matches")),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enter_and_shift_enter_wrap_and_leave_changed_queries_alone() {
        let hit = SearchHit { page: 0, rects: vec![], context: String::new() };
        let mut search = Search { hits: Arc::new(vec![hit.clone(), hit]), current: Some(0), ..Default::default() };
        let mut ctx = Context::new();
        for (shift, expected) in [(true, 1), (false, 0)] {
            ctx.input.keys.push((Key::Enter, rust_glass::input::Modifiers { shift, ..Default::default() }));
            search.keyboard(&mut ctx);
            assert_eq!(search.current, Some(expected));
            assert!(!ctx.input.key(Key::Enter));
        }
        search.query = "new".into();
        ctx.input.keys.push((Key::Enter, Default::default()));
        search.keyboard(&mut ctx);
        assert_eq!(search.current, Some(0));
    }

    #[test]
    fn the_count_follows_the_setting() {
        assert_eq!(count_label(0, None, true, false).as_deref(), Some("No matches"));
        assert_eq!(count_label(12, Some(2), true, false), None);
        assert_eq!(count_label(12, Some(2), true, true).as_deref(), Some("3 of 12"));
        assert_eq!(count_label(12, Some(2), false, true).as_deref(), Some("3 of 12+"));
    }
}
