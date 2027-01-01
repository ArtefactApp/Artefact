//! A page's text layer: its glyphs in reading order, each with its box, and
//! the lookups selection and markup need (word under a finger, nearest glyph,
//! a rectangle per line of a range, the text of a range).

use std::ops::Range;

use super::PtRect;

/// One glyph: its character and its box in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glyph {
    pub ch: char,
    pub rect: PtRect,
}

/// The glyphs of a page in reading order. Ranges are glyph indices, end
/// exclusive.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageText {
    pub page: u32,
    pub glyphs: Vec<Glyph>,
    /// The first glyph of each line (ascending), and `glyphs.len()` last.
    line_starts: Vec<usize>,
}

impl PageText {
    /// A layer from glyphs in reading order; lines are found from the boxes.
    pub fn new(page: u32, glyphs: Vec<Glyph>) -> PageText {
        let mut line_starts = Vec::new();
        for i in 0..glyphs.len() {
            if i == 0 || new_line(&glyphs[i - 1].rect, &glyphs[i].rect) {
                line_starts.push(i);
            }
        }
        line_starts.push(glyphs.len());
        PageText { page, glyphs, line_starts }
    }

    pub fn is_empty(&self) -> bool {
        self.glyphs.is_empty()
    }

    pub fn len(&self) -> usize {
        self.glyphs.len()
    }

    /// The lines as glyph ranges.
    pub fn lines(&self) -> impl Iterator<Item = Range<usize>> + '_ {
        self.line_starts.windows(2).map(|w| w[0]..w[1])
    }

    /// The glyph whose box holds the point.
    pub fn glyph_at(&self, x: f32, y: f32) -> Option<usize> {
        self.glyphs.iter().position(|g| g.rect.contains(x, y))
    }

    /// The glyph nearest the point (selection handles).
    pub fn nearest_glyph(&self, x: f32, y: f32) -> Option<usize> {
        self.glyphs
            .iter()
            .enumerate()
            .filter(|(_, g)| !g.ch.is_whitespace())
            .min_by(|a, b| a.1.rect.distance(x, y).total_cmp(&b.1.rect.distance(x, y)))
            .map(|(i, _)| i)
    }

    /// The word under the point, or the nearest within `slop` points.
    pub fn word_at(&self, x: f32, y: f32, slop: f32) -> Option<Range<usize>> {
        let i = self.nearest_glyph(x, y)?;
        if self.glyphs[i].rect.distance(x, y) > slop {
            return None;
        }
        let line = self.line_of(i);
        let word = |g: &Glyph| g.ch.is_alphanumeric() || g.ch == '\'' || g.ch == '-' || g.ch == '_';
        if !word(&self.glyphs[i]) {
            return Some(i..i + 1);
        }
        let mut s = i;
        while s > line.start && word(&self.glyphs[s - 1]) && !self.gap_before(s) {
            s -= 1;
        }
        let mut e = i + 1;
        while e < line.end && word(&self.glyphs[e]) && !self.gap_before(e) {
            e += 1;
        }
        Some(s..e)
    }

    /// One rectangle per line covering `range`.
    pub fn rects(&self, range: Range<usize>) -> Vec<PtRect> {
        let range = range.start.min(self.len())..range.end.min(self.len());
        let mut out = Vec::new();
        for line in self.lines() {
            let s = line.start.max(range.start);
            let e = line.end.min(range.end);
            if s >= e {
                continue;
            }
            let mut r: Option<PtRect> = None;
            for g in &self.glyphs[s..e] {
                if g.ch.is_whitespace() && g.rect.width() <= 0.0 {
                    continue;
                }
                r = Some(r.map_or(g.rect, |r| r.union(&g.rect)));
            }
            out.extend(r);
        }
        out
    }

    /// The text of `range`, with spaces where words part and line breaks
    /// between lines.
    pub fn text(&self, range: Range<usize>) -> String {
        let range = range.start.min(self.len())..range.end.min(self.len());
        let mut s = String::new();
        for i in range.clone() {
            if i > range.start {
                let prev = self.glyphs[i - 1].ch;
                if self.line_starts.binary_search(&i).is_ok() {
                    if !prev.is_whitespace() {
                        s.push('\n');
                    }
                } else if self.gap_before(i) && !prev.is_whitespace() && !self.glyphs[i].ch.is_whitespace() {
                    s.push(' ');
                }
            }
            s.push(self.glyphs[i].ch);
        }
        s
    }

    /// All the page's text.
    pub fn plain_text(&self) -> String {
        self.text(0..self.len())
    }

    /// Every match of `query` as glyph ranges (case-insensitive unless
    /// `case_sensitive`; whole words only when `whole_words`).
    pub fn find(&self, query: &str, case_sensitive: bool, whole_words: bool) -> Vec<Range<usize>> {
        let fold = |c: char| if case_sensitive { c } else { c.to_lowercase().next().unwrap_or(c) };
        let q: Vec<char> = query.chars().filter(|c| !c.is_whitespace()).map(fold).collect();
        if q.is_empty() {
            return Vec::new();
        }
        // Match on the glyphs without whitespace, so a query matches across
        // the spaces the layer may or may not have.
        let idx: Vec<usize> = (0..self.len()).filter(|&i| !self.glyphs[i].ch.is_whitespace()).collect();
        let chars: Vec<char> = idx.iter().map(|&i| fold(self.glyphs[i].ch)).collect();
        let words: Vec<char> = query.chars().map(fold).collect();
        let mut out = Vec::new();
        let mut k = 0;
        while k + q.len() <= chars.len() {
            if chars[k..k + q.len()] == q[..] {
                let (s, e) = (idx[k], idx[k + q.len() - 1] + 1);
                // A space in the query must be a gap in the text, and the
                // reverse: compare the text of the range.
                let text: Vec<char> = self.text(s..e).chars().map(fold).collect();
                let spaced =
                    text.iter().map(|c| if *c == '\n' { ' ' } else { *c }).collect::<Vec<_>>() == words;
                let whole = !whole_words
                    || ((s == 0 || !self.glyphs[s - 1].ch.is_alphanumeric() || self.gap_before(s))
                        && (e >= self.len() || !self.glyphs[e].ch.is_alphanumeric() || self.gap_before(e)));
                if (spaced || !query.contains(' ')) && whole {
                    out.push(s..e);
                    k += q.len();
                    continue;
                }
            }
            k += 1;
        }
        out
    }

    /// The line holding glyph `i`.
    pub fn line_of(&self, i: usize) -> Range<usize> {
        let l = match self.line_starts.binary_search(&i) {
            Ok(l) => l,
            Err(l) => l.saturating_sub(1),
        };
        let l = l.min(self.line_starts.len().saturating_sub(2));
        self.line_starts.get(l).copied().unwrap_or(0)..self.line_starts.get(l + 1).copied().unwrap_or(0)
    }

    /// A visible gap (a space) between glyph `i - 1` and `i`.
    fn gap_before(&self, i: usize) -> bool {
        if i == 0 || i >= self.len() {
            return false;
        }
        let (a, b) = (&self.glyphs[i - 1], &self.glyphs[i]);
        if a.ch.is_whitespace() || b.ch.is_whitespace() {
            return true;
        }
        let h = a.rect.height().max(b.rect.height()).max(1.0);
        b.rect.x0 - a.rect.x1 > h * 0.18
    }
}

/// `b` starts a new line after `a`: it is not on the same baseline band, or
/// it goes back to the left.
fn new_line(a: &PtRect, b: &PtRect) -> bool {
    let h = a.height().max(b.height()).max(1.0);
    let overlap = a.y1.min(b.y1) - a.y0.max(b.y0);
    overlap < h * 0.4 || b.x0 < a.x0 - h * 0.5
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layer(lines: &[&str]) -> PageText {
        let mut glyphs = Vec::new();
        for (l, line) in lines.iter().enumerate() {
            let y = 100.0 + l as f32 * 20.0;
            for (i, ch) in line.chars().enumerate() {
                let x = 50.0 + i as f32 * 6.0;
                glyphs.push(Glyph { ch, rect: PtRect::new(x, y, x + 5.0, y + 12.0) });
            }
        }
        PageText::new(0, glyphs)
    }

    #[test]
    fn lines_words_and_text() {
        let t = layer(&["Hello world", "second line"]);
        assert_eq!(t.lines().count(), 2);
        let w = t.word_at(50.0 + 7.0 * 6.0, 105.0, 2.0).unwrap();
        assert_eq!(t.text(w), "world");
        assert_eq!(t.plain_text(), "Hello world\nsecond line");
        assert_eq!(t.rects(0..t.len()).len(), 2);
    }

    #[test]
    fn find_matches() {
        let t = layer(&["The Artefact app", "artefact again"]);
        let hits = t.find("artefact", false, false);
        assert_eq!(hits.len(), 2);
        assert_eq!(t.find("artefact", true, false).len(), 1);
        assert_eq!(t.find("arte", false, true).len(), 0);
        assert_eq!(t.find("artefact app", false, false).len(), 1);
    }
}
