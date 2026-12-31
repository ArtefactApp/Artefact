//! Where the cards of the tab overview go: two columns on a phone, as
//! Safari's and Chrome's, more on wider screens, never a stretched card.
//! Pure geometry, in the scroll area's content coordinates.

use rust_glass::prelude::*;

/// A card's height over its width: a page seen from its top, as Safari's
/// cards are on an iPhone.
pub const ASPECT: f32 = 1.36;
/// The name under a card: the gap above it and its line.
pub const LABEL: f32 = 30.0;
/// Space between rows, under the name.
pub const ROW_GAP: f32 = 12.0;
/// The heading over the cards found by their text.
pub const HEADING: f32 = 40.0;

/// The grid for a screen this wide.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    pub cols: usize,
    pub card: Vec2,
    pub gap: f32,
    pub left: f32,
}

impl Grid {
    pub fn new(width: f32) -> Grid {
        let wide = width >= 600.0;
        let side = if wide { 28.0 } else { 18.0 };
        let gap = if wide { 22.0 } else { 16.0 };
        let room = (width - side * 2.0).max(100.0);
        let (min, max) = (148.0, 232.0);
        let mut cols = (((room + gap) / (min + gap)).floor() as usize).max(2);
        let w = |c: usize| (room - gap * (c as f32 - 1.0)) / c as f32;
        while w(cols) > max {
            cols += 1;
        }
        // Too narrow for two at the smallest: two anyway, smaller.
        let card_w = w(cols).max(60.0);
        let used = card_w * cols as f32 + gap * (cols as f32 - 1.0);
        Grid { cols, card: vec2(card_w, card_w * ASPECT), gap, left: (width - used) * 0.5 }
    }

    /// A row: the card, its name and the gap below.
    pub fn pitch(&self) -> f32 {
        self.card.y + LABEL + ROW_GAP
    }

    /// Corner radius of a card at rest.
    pub fn radius(&self) -> f32 {
        (self.card.x * 0.115).clamp(14.0, 26.0)
    }

    /// The card at `index` of a section that starts at `top`.
    pub fn slot(&self, index: usize, top: f32) -> Rect {
        let col = index % self.cols;
        let row = index / self.cols;
        Rect::from_min_size(
            vec2(self.left + col as f32 * (self.card.x + self.gap), top + row as f32 * self.pitch()),
            self.card,
        )
    }

    /// The height of a section of `n` cards.
    pub fn height(&self, n: usize) -> f32 {
        n.div_ceil(self.cols) as f32 * self.pitch()
    }
}

/// The cards in order: those found by name, then, under a heading, those
/// found in their text. Returns each card's slot by its position in `found`,
/// where the heading goes (if any) and the content's height.
pub fn layout(grid: &Grid, by_name: usize, by_text: usize) -> (Vec<Rect>, Option<f32>, f32) {
    let mut out = Vec::with_capacity(by_name + by_text);
    for i in 0..by_name {
        out.push(grid.slot(i, 0.0));
    }
    let mut h = grid.height(by_name);
    let mut heading = None;
    if by_text > 0 {
        heading = Some(h);
        h += HEADING;
        for i in 0..by_text {
            out.push(grid.slot(i, h));
        }
        h += grid.height(by_text);
    }
    (out, heading, h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_columns_on_phones_more_on_wide_screens() {
        for w in [320.0, 360.0, 390.0, 412.0, 430.0] {
            let g = Grid::new(w);
            assert_eq!(g.cols, 2, "width {w}");
            assert!(g.left >= 16.0 && g.card.x >= 120.0);
        }
        let tablet = Grid::new(820.0);
        assert!(tablet.cols >= 3 && tablet.card.x <= 232.0);
        let desk = Grid::new(1400.0);
        assert!(desk.cols >= 5 && desk.card.x <= 232.0);
    }

    #[test]
    fn cards_never_overlap_and_text_matches_sit_under_a_heading() {
        let g = Grid::new(412.0);
        let (slots, heading, h) = layout(&g, 3, 2);
        assert_eq!(slots.len(), 5);
        for (i, a) in slots.iter().enumerate() {
            for b in &slots[i + 1..] {
                assert!(!a.intersects(b));
            }
        }
        let head = heading.unwrap();
        assert!(slots[3].min.y > head && slots[2].max.y <= head);
        assert!(h >= slots[4].max.y);
    }
}
