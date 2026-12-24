//! Reading Mode: each page's text reflowed to the width of the screen, page
//! after page on paper cards down the desk. Pinch or double tap changes the
//! text size. The top bar stays; the dock, Find and the scrubbers go.

use rust_glass::prelude::*;
use rust_glass::widgets::scroll::{scroll_offset, set_scroll_offset};

use crate::backend::{Backend, Fetch};
use crate::mock::DocId;

const MIN_SIZE: f32 = 10.0;
const MAX_SIZE: f32 = 40.0;
const START_SIZE: f32 = 17.0;
const SCROLL_ID: &str = "viewer reading";

/// A paragraph to show.
#[derive(Clone, Debug, PartialEq)]
struct Para {
    text: String,
    /// Relative to the page's body size: headings are larger.
    rel: f32,
    bold: bool,
}

/// What Reading Mode remembers.
pub struct State {
    size: f32,
    /// The page to start on, until it has been scrolled to.
    start: Option<usize>,
    /// Each page's top in the list, from the last frame.
    tops: Vec<f32>,
    pages: Vec<Option<Vec<Para>>>,
    generation: u64,
    last_offset: f32,
    /// The first page on screen.
    current: usize,
    pending_tap: Option<(f64, Vec2)>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            size: START_SIZE,
            start: None,
            tops: Vec::new(),
            pages: Vec::new(),
            generation: u64::MAX,
            last_offset: 0.0,
            current: 0,
            pending_tap: None,
        }
    }
}

/// What happened in Reading Mode this frame.
#[derive(Default)]
pub struct Out {
    /// The list moved by this much (points, positive: down the document).
    pub scrolled: f32,
    pub tap: bool,
    pub at_top: bool,
}

impl State {
    /// Starts on `page` with the starting text size.
    pub fn enter(&mut self, page: usize) {
        self.start = Some(page);
        self.current = page;
    }

    /// The text size, for keeping between sessions.
    pub fn size(&self) -> f32 {
        self.size
    }

    /// Sets the text size (a remembered one), within the limits.
    pub fn set_size(&mut self, size: f32) {
        self.size = size.clamp(MIN_SIZE, MAX_SIZE);
    }

    /// The first page on screen.
    pub fn current_page(&self) -> usize {
        self.current
    }

    fn load(&mut self, backend: &mut dyn Backend, doc: DocId, page: usize) -> Option<&Vec<Para>> {
        if self.pages[page].is_none() {
            let paras = match backend.paragraphs(doc, page as u32) {
                Fetch::Ready(ps) if !ps.is_empty() => {
                    let mut sizes: Vec<f32> = ps.iter().map(|p| p.size).collect();
                    sizes.sort_by(f32::total_cmp);
                    let body = sizes[sizes.len() / 2].max(1.0);
                    Some(
                        ps.iter()
                            .map(|p| Para {
                                text: p.text.replace('\n', " "),
                                rel: if p.size > body * 1.25 { (p.size / body).min(1.8) } else { 1.0 },
                                bold: p.bold || p.size > body * 1.25,
                            })
                            .collect(),
                    )
                }
                Fetch::Pending => None,
                // No paragraphs: the page's text, a line break per line.
                _ => match backend.page_text(doc, page as u32) {
                    Fetch::Ready(t) => Some(reflow(&t.plain_text())),
                    Fetch::Pending => None,
                    Fetch::Failed(_) => Some(Vec::new()),
                },
            };
            self.pages[page] = paras;
        }
        self.pages[page].as_ref()
    }
}

/// A page's text layer reflowed into paragraphs, as the Kotlin app does: lines
/// join until one ends a sentence well short of the line width or is short
/// enough to stand alone; a hyphen at a line's end joins the word.
fn reflow(text: &str) -> Vec<Para> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let longest = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0).max(1) as f32;
    let mut out = Vec::new();
    let mut cur = String::new();
    let flush = |cur: &mut String, out: &mut Vec<Para>| {
        if !cur.trim().is_empty() {
            out.push(Para { text: cur.trim().to_string(), rel: 1.0, bold: false });
        }
        cur.clear();
    };
    for line in lines {
        if line.is_empty() {
            flush(&mut cur, &mut out);
            continue;
        }
        if cur.ends_with('-') {
            cur.pop();
        } else if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(line);
        let n = line.chars().count() as f32;
        if n < longest * 0.6 && (line.ends_with(['.', '!', '?', ':']) || n < longest * 0.35) {
            flush(&mut cur, &mut out);
        }
    }
    flush(&mut cur, &mut out);
    out
}

/// Draws Reading Mode in `area` (the whole screen), its text starting under
/// `top` points (the top bar) and ending above `bottom`.
#[allow(clippy::too_many_arguments)]
pub fn show(
    state: &mut State,
    ctx: &mut Context,
    area: Rect,
    top: f32,
    bottom: f32,
    backend: &mut dyn Backend,
    doc: DocId,
    pages: usize,
    generation: u64,
    night: bool,
) -> Out {
    let mut out = Out::default();
    crate::host::keep_screen_on(true);
    if state.pages.len() != pages || state.generation != generation {
        state.pages = vec![None; pages];
        state.tops = vec![0.0; pages];
        state.generation = generation;
    }
    let dark = ctx.theme.dark;
    let desk = if dark { Color::rgb(0.035, 0.04, 0.094) } else { Color::rgb(0.863, 0.89, 0.933) };
    let (paper, ink) = if night {
        (Color::hex(0x1E1E1E), Color::hex(0xE6E6E6))
    } else {
        (Color::WHITE, Color::hex(0x1B1B1B))
    };
    let id = Id::new("viewer reading mode");
    let layer = ctx.layer(id, Order::Content);
    let mut ui = Ui::new(ctx, layer, id, area);
    ui.painter().fill(area.expand(2.0), 0.0, desk);

    // Two fingers change the size; the list does not scroll meanwhile.
    if let Some(p) = ui.pinch(id.with("pinch"), area) {
        state.size = (state.size * p.scale_delta).clamp(MIN_SIZE, MAX_SIZE);
        ui.ctx.request_repaint();
    }
    // A tap toggles the bars; a double tap makes the text bigger, then
    // small again.
    let r = ui.interact(id.with("taps"), area, Sense::Click);
    let now = ui.ctx.time;
    if r.clicked {
        let at = r.pointer.unwrap_or(area.center());
        match state.pending_tap.take() {
            Some((t, p)) if now - t < 0.28 && (p - at).length() < 40.0 => {
                let next = state.size * 4.0 / 3.0;
                state.size = if next > MAX_SIZE { 13.0 } else { next };
            }
            _ => state.pending_tap = Some((now, at)),
        }
    }
    if let Some((t, _)) = state.pending_tap {
        if now - t >= 0.28 {
            state.pending_tap = None;
            out.tap = true;
        } else {
            ui.ctx.request_repaint_after(std::time::Duration::from_secs_f64(0.28 - (now - t) + 0.001));
        }
    }

    let size = state.size;
    let gap = if dark { 3.0 } else { 4.0 };
    let width = area.width();
    let text_w = (width - 40.0).max(60.0);
    let mut loading = false;
    let list_top = area.min.y;
    ScrollArea::new().id(SCROLL_ID).height(area.height()).hide_bars().fade(top - area.min.y, 0.0).show(
        &mut ui,
        |ui| {
            ui.spacing = gap;
            ui.space(top - area.min.y);
            for page in 0..pages {
                let page_top = ui.next_pos().y;
                state.tops[page] = page_top;
                let paras = state.load(backend, doc, page).cloned();
                let min_h = if paras.is_none() { area.height() } else { 120.0 };
                let start = ui.next_pos();
                // Lay out first, then paint the paper under the text.
                let mut lines = Vec::new();
                let mut h = 16.0;
                match &paras {
                    None => loading = true,
                    Some(ps) if ps.is_empty() => {
                        let l = ui.layout_text(
                            "No text on this page to reflow.",
                            &TextStyle::new(size).wrap(text_w).line_height(1.5),
                        );
                        lines.push((h, l, ink.fade(0.6)));
                        h += lines.last().map_or(0.0, |l| l.1.size.y);
                    }
                    Some(ps) => {
                        for (i, p) in ps.iter().enumerate() {
                            if i > 0 {
                                h += size * 0.8;
                            }
                            let mut st = TextStyle::new(size * p.rel).wrap(text_w).line_height(1.5);
                            if p.bold {
                                st = st.weight(Weight::Semibold);
                            }
                            let l = ui.layout_text(&p.text, &st);
                            let lh = l.size.y;
                            lines.push((h, l, ink));
                            h += lh;
                        }
                    }
                }
                let card_h = (h + 16.0).max(min_h);
                let card = Rect::from_min_size(start, vec2(width, card_h));
                ui.allocate(vec2(width, card_h));
                let mut p = ui.painter();
                p.fill(card, 0.0, paper);
                for (y, l, c) in &lines {
                    p.text(vec2(card.min.x + 20.0, card.min.y + y), l, *c);
                }
                let _ = page_top;
            }
            ui.space(bottom);
        },
    );
    if loading {
        ui.ctx.request_repaint_after(std::time::Duration::from_millis(30));
    }
    // Settle on the start page once it and the ones above have their text.
    let offset = scroll_offset(&mut ui, SCROLL_ID).y;
    if let Some(start) = state.start {
        let ready = (0..=start.min(pages.saturating_sub(1))).all(|p| state.pages[p].is_some());
        if ready {
            let y = state.tops.get(start).copied().unwrap_or(0.0) - list_top + offset - (top - area.min.y);
            set_scroll_offset(&mut ui, SCROLL_ID, vec2(0.0, y.max(0.0)));
            state.start = None;
            state.last_offset = y.max(0.0);
            ui.ctx.request_repaint();
        }
    } else {
        out.scrolled = offset - state.last_offset;
        state.last_offset = offset;
    }
    // The first page on screen.
    let line = top + 8.0;
    state.current = state.tops.iter().rposition(|t| *t <= line).unwrap_or(0);
    out.at_top = offset < 24.0;
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reflow_joins_lines_and_hyphens() {
        let t = "A long line that runs the full width of the
column and carries on with a hy-
phen across.
Short.

Next";
        let ps = reflow(t);
        assert_eq!(ps.len(), 3);
        assert!(ps[0].text.contains("hyphen across."));
        assert_eq!(ps[1].text, "Short.");
    }
}
