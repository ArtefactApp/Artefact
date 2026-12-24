//! Where the sheet is on the screen: the four panes (the body, the frozen
//! rows, the frozen columns and the corner), what each shows, and the
//! arithmetic between a place on the sheet and a place on the screen.
//!
//! A sheet point `(x, y)` lies at `origin + (x, y) * zoom`, plus the pan on
//! an axis that scrolls. A frozen column or row does not scroll.

use rust_glass::prelude::*;

use super::model::{HEAD_H, HEAD_W, Layout, ZOOM};

/// What is under a point of the grid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Hit {
    #[default]
    None,
    Corner,
    Col(u32),
    Row(u32),
    Cell(u32, u32),
}

/// One of the four panes.
#[derive(Clone, Copy, Debug)]
pub struct Pane {
    pub clip: Rect,
    /// The columns scroll sideways here.
    pub sx: bool,
    /// The rows scroll up and down here.
    pub sy: bool,
    /// The cells that show: first column, one past the last, and the same for rows.
    pub cols: (u32, u32),
    pub rows: (u32, u32),
}

impl Pane {
    pub fn is_empty(&self) -> bool {
        !self.clip.is_positive() || self.cols.0 >= self.cols.1 || self.rows.0 >= self.rows.1
    }
}

/// The grid's place and view for one frame.
#[derive(Clone, Copy, Debug)]
pub struct Geo {
    pub z: f32,
    /// The grid with its heading strips.
    pub view: Rect,
    /// The strips' size: the row numbers' width and the column letters' height.
    pub head: Vec2,
    /// The sheet's A1 corner on the screen before any pan.
    pub origin: Vec2,
    pub pan: Vec2,
    pub fc: u32,
    pub fr: u32,
    /// The frozen columns' width and the frozen rows' height on screen.
    pub fx: f32,
    pub fy: f32,
}

/// The least a pan reaches past the last column and row, in points.
const PAST_X: f32 = 120.0;

impl Geo {
    pub fn new(view: Rect, z: f32, pan: Vec2, frozen: (u32, u32), layout: &Layout) -> Self {
        let hs = z.min(1.5);
        let head = vec2(HEAD_W * hs, HEAD_H * hs);
        let fr = frozen.0.min(layout.rows);
        let fc = frozen.1.min(layout.cols);
        Self {
            z,
            view,
            head,
            origin: view.min + head,
            pan,
            fc,
            fr,
            fx: layout.col_x[fc as usize] * z,
            fy: layout.row_y[fr as usize] * z,
        }
    }

    pub fn body(&self) -> Rect {
        Rect { min: self.origin + vec2(self.fx, self.fy), max: self.view.max }
    }

    /// The strip of column letters, over the whole width.
    pub fn col_heads(&self) -> Rect {
        Rect { min: vec2(self.origin.x, self.view.min.y), max: vec2(self.view.max.x, self.origin.y) }
    }

    /// The strip of row numbers, over the whole height.
    pub fn row_heads(&self) -> Rect {
        Rect { min: vec2(self.view.min.x, self.origin.y), max: vec2(self.origin.x, self.view.max.y) }
    }

    /// The most the grid pans: how far the last column and row can go left
    /// and up. `bottom` is room kept under the last row for the bars.
    pub fn max_pan(&self, layout: &Layout, bottom: f32) -> Vec2 {
        vec2(
            (layout.width() * self.z + self.head.x + PAST_X - self.view.width()).max(0.0),
            (layout.height() * self.z + self.head.y + bottom - self.view.height()).max(0.0),
        )
    }

    pub fn clamp_pan(&self, pan: Vec2, layout: &Layout, bottom: f32) -> Vec2 {
        let m = self.max_pan(layout, bottom);
        vec2(pan.x.clamp(-m.x, 0.0), pan.y.clamp(-m.y, 0.0))
    }

    /// The left edge of column `col` on the screen, in a pane that scrolls
    /// sideways or not.
    pub fn x(&self, layout: &Layout, scrolls: bool, col: u32) -> f32 {
        self.origin.x + layout.col_x[(col as usize).min(layout.col_x.len() - 1)] * self.z + if scrolls { self.pan.x } else { 0.0 }
    }

    pub fn y(&self, layout: &Layout, scrolls: bool, row: u32) -> f32 {
        self.origin.y + layout.row_y[(row as usize).min(layout.row_y.len() - 1)] * self.z + if scrolls { self.pan.y } else { 0.0 }
    }

    /// The columns of a pane that scrolls sideways and show: from the first
    /// past the frozen ones to the last that reaches the view's right edge.
    fn scrolling_cols(&self, layout: &Layout) -> (u32, u32) {
        let (lo, hi) = (self.body().min.x, self.body().max.x);
        let a = layout.col_at((lo - self.origin.x - self.pan.x) / self.z).unwrap_or(if lo - self.origin.x - self.pan.x < 0.0 { 0 } else { layout.cols });
        let b = layout.col_at((hi - self.origin.x - self.pan.x) / self.z).map_or(layout.cols, |c| c + 1);
        (a.max(self.fc), b.min(layout.cols))
    }

    fn scrolling_rows(&self, layout: &Layout) -> (u32, u32) {
        let (lo, hi) = (self.body().min.y, self.body().max.y);
        let a = layout.row_at((lo - self.origin.y - self.pan.y) / self.z).unwrap_or(if lo - self.origin.y - self.pan.y < 0.0 { 0 } else { layout.rows });
        let b = layout.row_at((hi - self.origin.y - self.pan.y) / self.z).map_or(layout.rows, |r| r + 1);
        (a.max(self.fr), b.min(layout.rows))
    }

    /// The four panes: the body, the frozen rows, the frozen columns, the corner.
    pub fn panes(&self, layout: &Layout) -> [Pane; 4] {
        let (sc, sr) = (self.scrolling_cols(layout), self.scrolling_rows(layout));
        let body = self.body();
        [
            Pane { clip: body, sx: true, sy: true, cols: sc, rows: sr },
            Pane {
                clip: Rect { min: vec2(body.min.x, self.origin.y), max: vec2(self.view.max.x, body.min.y) },
                sx: true,
                sy: false,
                cols: sc,
                rows: (0, self.fr),
            },
            Pane {
                clip: Rect { min: vec2(self.origin.x, body.min.y), max: vec2(body.min.x, self.view.max.y) },
                sx: false,
                sy: true,
                cols: (0, self.fc),
                rows: sr,
            },
            Pane {
                clip: Rect { min: self.origin, max: body.min },
                sx: false,
                sy: false,
                cols: (0, self.fc),
                rows: (0, self.fr),
            },
        ]
    }

    /// The column under screen x, in the frozen part or the scrolled one.
    fn col_under(&self, layout: &Layout, x: f32) -> Option<u32> {
        let fixed = x < self.origin.x + self.fx;
        let sheet = if fixed { (x - self.origin.x) / self.z } else { (x - self.origin.x - self.pan.x) / self.z };
        layout.col_at(sheet)
    }

    fn row_under(&self, layout: &Layout, y: f32) -> Option<u32> {
        let fixed = y < self.origin.y + self.fy;
        let sheet = if fixed { (y - self.origin.y) / self.z } else { (y - self.origin.y - self.pan.y) / self.z };
        layout.row_at(sheet)
    }

    pub fn hit(&self, layout: &Layout, p: Vec2) -> Hit {
        if !self.view.contains(p) {
            return Hit::None;
        }
        let (in_x, in_y) = (p.x >= self.origin.x, p.y >= self.origin.y);
        match (in_x, in_y) {
            (false, false) => Hit::Corner,
            (true, false) => self.col_under(layout, p.x).map_or(Hit::None, Hit::Col),
            (false, true) => self.row_under(layout, p.y).map_or(Hit::None, Hit::Row),
            (true, true) => match (self.row_under(layout, p.y), self.col_under(layout, p.x)) {
                (Some(r), Some(c)) => Hit::Cell(r, c),
                _ => Hit::None,
            },
        }
    }

    /// The cell nearest `p`, for a drag that leaves the grid.
    pub fn cell_near(&self, layout: &Layout, p: Vec2) -> (u32, u32) {
        let body = self.body();
        let q = vec2(p.x.clamp(self.origin.x + 1.0, body.max.x - 1.0), p.y.clamp(self.origin.y + 1.0, body.max.y - 1.0));
        let r = self.row_under(layout, q.y).unwrap_or_else(|| {
            if (q.y - self.origin.y - self.pan.y) / self.z < 0.0 { 0 } else { layout.rows - 1 }
        });
        let c = self.col_under(layout, q.x).unwrap_or_else(|| {
            if (q.x - self.origin.x - self.pan.x) / self.z < 0.0 { 0 } else { layout.cols - 1 }
        });
        (r, c)
    }

    /// The screen rectangle of a cell or merged area `span`, as the pane
    /// `pane` shows it.
    pub fn span_rect(&self, layout: &Layout, pane: &Pane, span: super::data::Span) -> Rect {
        Rect {
            min: vec2(self.x(layout, pane.sx, span.col0), self.y(layout, pane.sy, span.row0)),
            max: vec2(self.x(layout, pane.sx, span.col1 + 1), self.y(layout, pane.sy, span.row1 + 1)),
        }
    }

    /// The pan that brings the cell `(row, col)` inside `safe`, with `margin`
    /// to spare, moving the grid as little as it can. `safe` is the grid as
    /// it will be once its bars have come: its top left is where the strips
    /// will begin. Frozen cells stay.
    pub fn bring_into(&self, layout: &Layout, row: u32, col: u32, safe: Rect, margin: f32) -> Vec2 {
        let mut pan = self.pan;
        let (x0, x1) = (layout.col_x[col as usize] * self.z, layout.col_x[col as usize + 1] * self.z);
        let (y0, y1) = (layout.row_y[row as usize] * self.z, layout.row_y[row as usize + 1] * self.z);
        if col >= self.fc {
            let (left, right) = (self.origin.x + x0 + pan.x, self.origin.x + x1 + pan.x);
            let lo = safe.min.x + self.head.x + self.fx + margin;
            let hi = safe.max.x - margin;
            if left < lo {
                pan.x += lo - left;
            } else if right > hi {
                pan.x -= (right - hi).min(left - lo).max(0.0);
            }
        }
        if row >= self.fr {
            let (top, bottom) = (self.origin.y + y0 + pan.y, self.origin.y + y1 + pan.y);
            let lo = safe.min.y + self.head.y + self.fy + margin;
            let hi = safe.max.y - margin;
            if top < lo {
                pan.y += lo - top;
            } else if bottom > hi {
                pan.y -= (bottom - hi).min(top - lo).max(0.0);
            }
        }
        pan
    }

    /// The view after the fingers at `center` zoomed by `factor` and moved by
    /// `shift`: the point of the sheet under `center` stays under it.
    pub fn zoomed(&self, layout: &Layout, factor: f32, center: Vec2, shift: Vec2, bottom: f32) -> (f32, Vec2) {
        let z = (self.z * factor).clamp(ZOOM.0, ZOOM.1);
        let world = (center - self.origin - self.pan) / self.z;
        let hs = z.min(1.5);
        let origin = self.view.min + vec2(HEAD_W * hs, HEAD_H * hs);
        let pan = center + shift - origin - world * z;
        let next = Geo { z, origin, head: vec2(HEAD_W * hs, HEAD_H * hs), ..*self };
        (z, next.clamp_pan(pan, layout, bottom))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screens::sheet::data::Axes;

    fn layout() -> Layout {
        Layout::new(&Axes { col_widths: vec![50.0; 40], row_heights: vec![20.0; 200] }, Vec::new())
    }

    fn geo(pan: Vec2, frozen: (u32, u32)) -> Geo {
        Geo::new(rect(0.0, 100.0, 400.0, 600.0), 1.0, pan, frozen, &layout())
    }

    #[test]
    fn a_tap_finds_its_cell_and_the_pan_moves_it() {
        let l = layout();
        // The origin is at (36, 120): A1's corner.
        assert_eq!(geo(Vec2::ZERO, (0, 0)).hit(&l, vec2(40.0, 125.0)), Hit::Cell(0, 0));
        assert_eq!(geo(Vec2::ZERO, (0, 0)).hit(&l, vec2(40.0, 105.0)), Hit::Col(0));
        assert_eq!(geo(Vec2::ZERO, (0, 0)).hit(&l, vec2(10.0, 145.0)), Hit::Row(1));
        assert_eq!(geo(Vec2::ZERO, (0, 0)).hit(&l, vec2(10.0, 105.0)), Hit::Corner);
        assert_eq!(geo(vec2(-100.0, -40.0), (0, 0)).hit(&l, vec2(40.0, 125.0)), Hit::Cell(2, 2));
    }

    #[test]
    fn frozen_cells_do_not_scroll() {
        let l = layout();
        let g = geo(vec2(-100.0, -200.0), (1, 1));
        // The first row and column stay where they are.
        assert_eq!(g.hit(&l, vec2(40.0, 125.0)), Hit::Cell(0, 0));
        // The first scrolled cell is the one the pan brought to the pane's corner.
        let body = g.body();
        assert_eq!(g.hit(&l, body.min + vec2(2.0, 2.0)), Hit::Cell(11, 3));
        let panes = g.panes(&l);
        assert_eq!(panes[0].cols.0, 3.min(40));
        assert_eq!(panes[3].cols, (0, 1));
    }

    #[test]
    fn the_pan_stops_at_the_ends() {
        let l = layout();
        let g = geo(Vec2::ZERO, (0, 0));
        let m = g.max_pan(&l, 160.0);
        assert!(m.x > 0.0 && m.y > 0.0);
        assert_eq!(g.clamp_pan(vec2(50.0, 50.0), &l, 160.0), Vec2::ZERO);
        assert_eq!(g.clamp_pan(vec2(-1e6, -1e6), &l, 160.0), vec2(-m.x, -m.y));
    }

    #[test]
    fn a_pinch_keeps_the_point_under_the_fingers() {
        let l = layout();
        let g = geo(vec2(-30.0, -60.0), (0, 0));
        let at = vec2(200.0, 300.0);
        let before = (at - g.origin - g.pan) / g.z;
        let (z, pan) = g.zoomed(&l, 2.0, at, Vec2::ZERO, 160.0);
        let hs = z.min(1.5);
        let origin = g.view.min + vec2(HEAD_W * hs, HEAD_H * hs);
        let after = (at - origin - pan) / z;
        assert!((before - after).length() < 0.01, "{before:?} {after:?}");
    }
}
