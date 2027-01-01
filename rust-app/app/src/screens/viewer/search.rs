//! Find in document, as Preview's: at the foot, above the keyboard, a Close
//! circle, the field with its search options (Match Case, Whole Words) and
//! the count, and Previous and Next in one capsule; the matches painted on
//! the pages (the current one stronger). The top bar stays.
//!
//! The backend searches page by page from the page being read; the hits
//! come in while it runs.

use std::sync::Arc;

use rust_glass::input::Key;
use rust_glass::prelude::*;

use super::canvas::{Overlay, PageMap};
use crate::kit::doc_shell::Metrics;
use crate::kit::find_bar;
use crate::backend::{Backend, Fetch, SearchHit, SearchOptions};
use crate::mock::DocId;

/// The toast action of the "words are pictures" notice; the app takes it and
/// opens Recognize text.
pub const RECOGNIZE: &str = "find recognize text";

/// Whether the count of matches shows (Settings, Extra Features), put in the
/// context by the app.
pub const SHOW_COUNT: &str = "pref search count";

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
        if !self.alive {
            return false;
        }
        // The position only when Extra Features asks; "No matches" always.
        let show = ctx.try_get::<bool>(Id::new(SHOW_COUNT)).unwrap_or(false);
        let text = (!self.query.is_empty() && !self.asked.is_empty())
            .then(|| count_label(self.hits.len(), self.current, self.done, show))
            .flatten();
        if let Some(text) = &text {
            self.label.clone_from(text);
        }
        let mut options = self.options;
        let out = find_bar::show(
            ctx,
            m,
            id,
            self.rise,
            find_bar::Find {
                query: &mut self.query,
                focus: &mut self.focus,
                hint: "Find",
                count: text.is_some().then_some(self.label.as_str()),
                none: false,
                steps: !self.hits.is_empty(),
                options: Some((&mut options.case_sensitive, &mut options.whole_words)),
            },
        );
        if options != self.options {
            self.options = options;
            self.changed_at = ctx.time - DEBOUNCE;
            ctx.request_repaint();
        }
        if out.changed {
            self.changed_at = ctx.time;
        }
        if let Some(dir) = out.step {
            self.step(dir);
        }
        if out.close && self.open {
            self.open = false;
            return true;
        }
        false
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
