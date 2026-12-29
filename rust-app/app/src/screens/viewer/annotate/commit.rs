//! Putting marks in the document: ink, marked text, notes, text boxes. Each
//! one is a single edit (one undo step). A mark the tiles do not show yet is
//! also kept as a pending one, drawn by hand until they catch up.

use rust_glass::prelude::*;

use super::host::EditHost;
use super::model::*;
use super::textbox;
use super::tools::*;
use super::{Annotator, Pending};

/// The smallest rectangle around the points of `strokes`, grown by `grow`.
pub fn stroke_bounds(strokes: &[Vec<Vec2>], grow: f32) -> Rect {
    let (mut lo, mut hi) = (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY));
    for p in strokes.iter().flatten() {
        lo = lo.min(*p);
        hi = hi.max(*p);
    }
    if lo.x > hi.x {
        return Rect::default();
    }
    Rect { min: lo - Vec2::splat(grow), max: hi + Vec2::splat(grow) }
}

impl Annotator {
    /// A new annotation on `page` with the author's name.
    pub(super) fn base(&self, page: usize, kind: Kind) -> Annot {
        let mut a = Annot::new(page, kind);
        a.author = self.prefs.author_name().unwrap_or_default().to_string();
        a
    }

    /// Adds `annot` to the document, and keeps a copy to draw until the
    /// tiles show it.
    pub(super) fn add(&mut self, host: &mut dyn EditHost, annot: Annot, now: f64) {
        if host.tiles_will_show(annot.kind) {
            let mut shown = annot.clone();
            // Indexes no real annotation has, one for each.
            self.pending_seq += 1;
            shown.id.index = usize::MAX - self.pending_seq;
            self.pending.push(Pending { generation: host.generation(), annot: shown, at: now });
            self.pending.sort_by_key(|p| p.annot.id.page);
            self.pending_rev += 1;
        }
        host.add(annot);
    }

    /// Leaving Draw: the strokes become one ink annotation on each page for
    /// each look (the pen's, the marker's, each colour and width).
    pub(super) fn commit_ink(&mut self, host: &mut dyn EditHost, now: f64) {
        let strokes = std::mem::take(&mut self.draw.strokes);
        self.draw.clear();
        let mut groups: Vec<(usize, super::layers::InkStyle)> = Vec::new();
        for s in &strokes {
            if !groups.iter().any(|g| g.0 == s.page && g.1 == s.style) {
                groups.push((s.page, s.style));
            }
        }
        groups.sort_by_key(|g| g.0);
        for (page, style) in groups {
            let group: Vec<Vec<Vec2>> = strokes
                .iter()
                .filter(|s| s.page == page && s.style == style && s.live.points.len() >= 2)
                .map(|s| s.live.points.clone())
                .collect();
            if group.is_empty() {
                continue;
            }
            let mut a = self.base(page, Kind::Ink);
            a.rgb = style.rgb;
            a.opacity = style.opacity;
            a.width = style.width;
            a.rect = stroke_bounds(&group, a.width * 0.5);
            a.strokes = group;
            self.add(host, a, now);
        }
    }

    pub(super) fn commit_markup(
        &mut self,
        host: &mut dyn EditHost,
        kind: MarkupKind,
        page: usize,
        rects: Vec<Rect>,
    ) {
        let (rgb, opacity) = self.prefs.style(kind.style());
        let mut a = self.base(page, kind.kind());
        a.rgb = rgb;
        a.opacity = opacity;
        a.rect = rects.iter().skip(1).fold(rects[0], |r, q| r.union(*q));
        a.quads = rects;
        self.add(host, a, self.clock);
    }

    /// A sticky note at `at` (page points), or a highlight with the note when
    /// it comes from a selection.
    pub(super) fn commit_note(&mut self, host: &mut dyn EditHost, prompt: &NotePrompt, text: &str) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        if let Some(to) = prompt.reply_to {
            host.reply(to, text, self.prefs.author_name().unwrap_or_default());
            return;
        }
        let (rgb, _) = self.prefs.style(Style::Note);
        let mut a = if prompt.selection.is_empty() {
            let mut a = self.base(prompt.page, Kind::Note);
            a.rect = Rect { min: prompt.at, max: prompt.at };
            a
        } else {
            let mut a = self.base(prompt.page, Kind::Highlight);
            a.rect = prompt.selection.iter().skip(1).fold(prompt.selection[0], |r, q| r.union(*q));
            a.quads = prompt.selection.clone();
            a
        };
        a.rgb = if prompt.selection.is_empty() { rgb } else { self.prefs.color(Style::Highlight) };
        a.text = text.to_string();
        self.add(host, a, self.clock);
    }

    /// A text box whose top left corner is `at`, sized to its text so the
    /// text never wraps again.
    pub(super) fn commit_text(
        &mut self,
        host: &mut dyn EditHost,
        page: usize,
        at: Vec2,
        page_size: Vec2,
        text: &str,
    ) {
        let text = text.trim_end();
        if text.trim().is_empty() {
            return;
        }
        let size = self.prefs.text_size;
        let room = (page_size.x - at.x - 6.0).max(4.0 * size);
        let laid = textbox::layout(text, size, room);
        let min = vec2(
            at.x.min((page_size.x - laid.size.x).max(0.0)),
            at.y.min((page_size.y - laid.size.y).max(0.0)),
        );
        let mut a = self.base(page, Kind::FreeText);
        a.rgb = self.prefs.color(Style::FreeText);
        a.font_size = size;
        a.rect = Rect::from_min_size(min, laid.size);
        a.text = laid.lines.iter().map(|l| l.trim_end()).collect::<Vec<_>>().join("\n");
        self.add(host, a, self.clock);
    }
}

/// What a note bar is for.
#[derive(Clone, Debug, PartialEq)]
pub struct NotePrompt {
    pub page: usize,
    /// Where the note goes, in page points.
    pub at: Vec2,
    /// A note on marked text: the text's rectangles.
    pub selection: Vec<Rect>,
    /// A reply to this comment.
    pub reply_to: Option<AnnotId>,
}

/// A text box being typed.
#[derive(Clone, Debug, PartialEq)]
pub struct TextPrompt {
    pub page: usize,
    pub at: Vec2,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_grow_around_strokes() {
        let s = vec![vec![vec2(10.0, 10.0), vec2(20.0, 30.0)], vec![vec2(5.0, 12.0)]];
        let b = stroke_bounds(&s, 1.0);
        assert_eq!(b.min, vec2(4.0, 9.0));
        assert_eq!(b.max, vec2(21.0, 31.0));
    }
}
