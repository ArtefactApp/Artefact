//! The grid's state: where every column and row lies, the blocks of cells
//! fetched so far (with their text laid out once), the choice, and the
//! numbers that turn a place on the sheet into a place on the screen.

use std::collections::HashMap;
use std::rc::Rc;

use rust_glass::prelude::*;
use rust_glass::text::TextLayout;

use super::chart::ChartView;
use super::data::{Axes, Book, Cell, DocState, Fetch, Reply, SheetInfo, Span, col_name};
use super::geo::Pane;
use super::picture::PictureView;

/// Cells are fetched in blocks of this many rows and columns.
pub const BLOCK_ROWS: u32 = 50;
pub const BLOCK_COLS: u32 = 20;
/// The heading strips' size in points at a zoom of 1: the column letters'
/// height, the row numbers' width.
pub const HEAD_H: f32 = 20.0;
pub const HEAD_W: f32 = 36.0;
/// The grid runs this many rows and columns past what is used.
const SPARE_ROWS: u32 = 40;
const SPARE_COLS: u32 = 8;
const MAX_ROWS: u32 = 20_000;
const MAX_COLS: u32 = 2_000;
/// The least and the most the grid zooms.
pub const ZOOM: (f32, f32) = (0.4, 6.0);
/// Blocks kept in memory.
const KEEP_BLOCKS: usize = 40;
/// Merges beyond this many covered cells are searched, not mapped.
const MERGE_MAP_CELLS: u64 = 400_000;

// ---------------------------------------------------------------- layout

/// Where the columns and rows lie, in points at a zoom of 1, and the merges.
pub struct Layout {
    pub rows: u32,
    pub cols: u32,
    /// Left edge of every column, and the right edge of the last.
    pub col_x: Vec<f32>,
    pub row_y: Vec<f32>,
    pub merges: Vec<Span>,
    /// The merge every covered cell belongs to, by its index.
    covered: HashMap<(u32, u32), u32>,
    searched: bool,
    /// The rows a filter hides. A hidden row keeps its place and its cells, and
    /// takes no height, so everything else about the grid works unchanged and
    /// the row numbers skip it the way Excel's do.
    hidden: Vec<bool>,
}

fn cumulative(sizes: &[f32]) -> Vec<f32> {
    let mut out = Vec::with_capacity(sizes.len() + 1);
    let mut at = 0.0;
    out.push(0.0);
    for s in sizes {
        at += s.max(0.0);
        out.push(at);
    }
    out
}

impl Layout {
    pub fn new(axes: &Axes, merges: Vec<Span>, hidden: &[bool]) -> Self {
        let col_x = cumulative(&axes.col_widths);
        let mut heights = axes.row_heights.clone();
        for (row, hide) in hidden.iter().enumerate() {
            if *hide {
                if let Some(h) = heights.get_mut(row) {
                    *h = 0.0;
                }
            }
        }
        let row_y = cumulative(&heights);
        let area: u64 =
            merges.iter().map(|m| u64::from(m.row1 - m.row0 + 1) * u64::from(m.col1 - m.col0 + 1)).sum();
        let searched = area > MERGE_MAP_CELLS;
        let mut covered = HashMap::new();
        if !searched {
            for (i, m) in merges.iter().enumerate() {
                for r in m.row0..=m.row1 {
                    for c in m.col0..=m.col1 {
                        covered.insert((r, c), i as u32);
                    }
                }
            }
        }
        Self {
            rows: axes.row_heights.len() as u32,
            cols: axes.col_widths.len() as u32,
            col_x,
            row_y,
            merges,
            covered,
            searched,
            hidden: hidden.to_vec(),
        }
    }

    /// Whether the row shows. A hidden row takes no height, so nothing is drawn
    /// in it and no place on the screen lands on it.
    pub fn shows(&self, row: u32) -> bool {
        !self.hidden.get(row as usize).copied().unwrap_or(false)
    }

    /// How many rows show.
    pub fn shown_rows(&self) -> u32 {
        let hidden = self.hidden.iter().filter(|h| **h).count() as u32;
        self.rows.saturating_sub(hidden)
    }

    pub fn width(&self) -> f32 {
        self.col_x.last().copied().unwrap_or(0.0)
    }

    pub fn height(&self) -> f32 {
        self.row_y.last().copied().unwrap_or(0.0)
    }

    /// The column holding sheet x, if any.
    pub fn col_at(&self, x: f32) -> Option<u32> {
        at(&self.col_x, x)
    }

    pub fn row_at(&self, y: f32) -> Option<u32> {
        at(&self.row_y, y)
    }

    /// The merged area a cell belongs to.
    pub fn merge_of(&self, row: u32, col: u32) -> Option<Span> {
        if self.merges.is_empty() {
            return None;
        }
        if self.searched {
            return self.merges.iter().find(|m| m.contains(row, col)).copied();
        }
        self.covered.get(&(row, col)).map(|i| self.merges[*i as usize])
    }

    /// `span` grown to hold every merged area it touches.
    pub fn grown(&self, mut span: Span) -> Span {
        if self.merges.is_empty() {
            return span;
        }
        for _ in 0..4 {
            let before = span;
            for m in &self.merges {
                let apart =
                    m.row1 < span.row0 || m.row0 > span.row1 || m.col1 < span.col0 || m.col0 > span.col1;
                if !apart {
                    span = span.union(m);
                }
            }
            if span == before {
                break;
            }
        }
        span
    }

    /// The sheet rectangle of `span`: left, top, right, bottom, in points.
    pub fn rect(&self, span: Span) -> Rect {
        let x = |c: u32| self.col_x[(c as usize).min(self.col_x.len() - 1)];
        let y = |r: u32| self.row_y[(r as usize).min(self.row_y.len() - 1)];
        Rect { min: vec2(x(span.col0), y(span.row0)), max: vec2(x(span.col1 + 1), y(span.row1 + 1)) }
    }
}

fn at(edges: &[f32], v: f32) -> Option<u32> {
    let last = edges.last().copied()?;
    if v < 0.0 || v >= last || edges.len() < 2 {
        return None;
    }
    Some((edges.partition_point(|e| *e <= v).saturating_sub(1)).min(edges.len() - 2) as u32)
}

// ---------------------------------------------------------------- blocks

/// A cell's text laid out once at a zoom of 1.
pub struct Laid {
    pub layout: Rc<TextLayout>,
}

/// A cell and what is drawn from it.
pub struct Slot {
    pub cell: Cell,
    pub laid: Option<Laid>,
}

/// The cells of a window of the sheet that show something.
pub struct Block {
    pub slots: Vec<Slot>,
    index: Vec<u16>,
    pub used: u64,
    /// Asked for again after an edit: it draws as it was until the new one is here.
    pub stale: bool,
}

impl Block {
    fn new(cells: Vec<Cell>, used: u64) -> Self {
        let mut index = vec![0u16; (BLOCK_ROWS * BLOCK_COLS) as usize];
        let mut slots = Vec::with_capacity(cells.len());
        for cell in cells {
            let k = ((cell.row % BLOCK_ROWS) * BLOCK_COLS + cell.col % BLOCK_COLS) as usize;
            slots.push(Slot { cell, laid: None });
            index[k] = slots.len() as u16;
        }
        Self { slots, index, used, stale: false }
    }

    pub fn get(&self, row: u32, col: u32) -> Option<&Slot> {
        let k = ((row % BLOCK_ROWS) * BLOCK_COLS + col % BLOCK_COLS) as usize;
        match self.index[k] {
            0 => None,
            i => self.slots.get(i as usize - 1).filter(|s| s.cell.row == row && s.cell.col == col),
        }
    }
}

// ---------------------------------------------------------------- choice

/// The cells chosen: a range, the cell typing goes into, and the corner a
/// drag stays anchored at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sel {
    pub span: Span,
    pub active: (u32, u32),
    pub anchor: (u32, u32),
}

/// The name of a range as the name box shows it: `B4`, `B4:D9`, `B:D`, `4:9`.
pub fn range_name(span: Span, rows: u32, cols: u32) -> String {
    let whole_cols = span.row0 == 0 && span.row1 + 1 >= rows;
    let whole_rows = span.col0 == 0 && span.col1 + 1 >= cols;
    if whole_cols && !whole_rows {
        return format!("{}:{}", col_name(span.col0), col_name(span.col1));
    }
    if whole_rows && !whole_cols {
        return format!("{}:{}", span.row0 + 1, span.row1 + 1);
    }
    let first = super::data::cell_name(span.row0, span.col0);
    if span.is_cell() {
        return first;
    }
    format!("{first}:{}", super::data::cell_name(span.row1, span.col1))
}

// ---------------------------------------------------------------- the grid

pub struct Grid {
    pub sheets: Vec<SheetInfo>,
    pub current: usize,
    /// `None` while the layout loads.
    pub layout: Option<Layout>,
    pub charts: Vec<ChartView>,
    pub pictures: Vec<PictureView>,
    pub blocks: HashMap<(u32, u32), Block>,
    /// Blocks asked for and not here yet, with the version they were asked at.
    asked: HashMap<(u32, u32), u32>,
    /// Bumped by an edit.
    pub version: u32,
    pub zoom: f32,
    pub pan: Vec2,
    pub sel: Option<Sel>,
    pub hits: Vec<(u32, u32)>,
    pub hit: usize,
    frame: u64,
    /// The document's generation the grid has read.
    generation: Option<u64>,
    /// The sheet list and the layout are read again.
    sheets_stale: bool,
    layout_stale: bool,
    charts_stale: bool,
    pictures_stale: bool,
    /// Sheets have been read once and a sheet picked.
    opened: bool,
    /// What went wrong opening the workbook.
    pub failed: Option<String>,
    /// Images of pictures that are gone, to free.
    dead: Vec<ImageId>,
    /// The rows a filter hides, by row. Read when the layout is built.
    hidden: Vec<bool>,
    /// Bumped when a block of cells arrives: a filter reads its column again.
    pub blocks_arrived: u32,
}

impl Default for Grid {
    fn default() -> Self {
        Self {
            sheets: Vec::new(),
            current: 0,
            layout: None,
            charts: Vec::new(),
            pictures: Vec::new(),
            blocks: HashMap::new(),
            asked: HashMap::new(),
            version: 0,
            zoom: 1.0,
            pan: Vec2::ZERO,
            sel: None,
            hits: Vec::new(),
            hit: 0,
            frame: 0,
            generation: None,
            sheets_stale: true,
            layout_stale: true,
            charts_stale: true,
            pictures_stale: true,
            opened: false,
            failed: None,
            dead: Vec::new(),
            hidden: Vec::new(),
            blocks_arrived: 0,
        }
    }
}

impl Grid {
    /// Hides the rows a filter leaves out, and lays the sheet out again so they
    /// take no height. An empty list shows every row.
    pub fn set_hidden(&mut self, hidden: Vec<bool>) {
        if self.hidden == hidden {
            return;
        }
        self.hidden = hidden;
        self.layout_stale = true;
    }

    /// Whether the row shows (nothing is hidden until a filter is applied).
    pub fn shows(&self, row: u32) -> bool {
        !self.hidden.get(row as usize).copied().unwrap_or(false)
    }

    /// Reads what the workbook says until the sheets and the layout are here,
    /// and again after an edit (a changed generation). Call every frame.
    pub fn update(&mut self, book: &mut dyn Book, state: &DocState) {
        if state.known {
            match self.generation {
                Some(g) if g != state.generation => self.changed(),
                _ => {}
            }
            self.generation = Some(state.generation);
        }
        if self.sheets_stale {
            match book.sheets() {
                Fetch::Ready(sheets) => {
                    self.sheets = sheets;
                    self.sheets_stale = false;
                    if !self.opened {
                        self.opened = true;
                        self.current = self.sheets.iter().position(|s| !s.hidden).unwrap_or(0);
                    } else if self.sheets.get(self.current).is_none_or(|s| s.hidden) {
                        // The sheet is gone or hidden: the first one that shows.
                        self.current = self.sheets.iter().position(|s| !s.hidden).unwrap_or(0);
                        self.reset_view();
                    }
                }
                Fetch::Pending => return,
                Fetch::Failed(e) => {
                    self.failed = Some(e.to_string());
                    self.sheets_stale = false;
                    return;
                }
            }
        }
        if self.layout_stale
            && let Some(info) = self.sheets.get(self.current)
        {
            let rows = (info.rows + SPARE_ROWS).min(MAX_ROWS);
            let cols = (info.cols + SPARE_COLS).min(MAX_COLS);
            let axes = book.axes(self.current, rows, cols);
            let merges = book.merges(self.current);
            match (axes, merges) {
                (Fetch::Ready(axes), Fetch::Ready(merges)) => {
                    self.layout = Some(Layout::new(&axes, merges, &self.hidden));
                    self.layout_stale = false;
                    let (rows, cols) = self.layout.as_ref().map_or((0, 0), |l| (l.rows, l.cols));
                    if let Some(sel) = &mut self.sel {
                        sel.span.row1 = sel.span.row1.min(rows.saturating_sub(1));
                        sel.span.col1 = sel.span.col1.min(cols.saturating_sub(1));
                    }
                }
                (Fetch::Failed(e), _) | (_, Fetch::Failed(e)) => {
                    self.failed = Some(e.to_string());
                    self.layout_stale = false;
                }
                _ => {}
            }
        }
        // Charts and pictures come when they come: the cells do not wait for them.
        if !self.layout_stale && self.charts_stale && self.sheets.get(self.current).is_some() {
            match book.charts(self.current) {
                Fetch::Ready(charts) => {
                    self.charts = charts.into_iter().map(ChartView::new).collect();
                    self.charts_stale = false;
                }
                Fetch::Failed(_) => {
                    self.charts.clear();
                    self.charts_stale = false;
                }
                Fetch::Pending => {}
            }
        }
        if !self.layout_stale && self.pictures_stale && self.sheets.get(self.current).is_some() {
            match book.pictures(self.current) {
                Fetch::Ready(pictures) => {
                    self.drop_pictures();
                    self.pictures = pictures.into_iter().map(PictureView::new).collect();
                    self.pictures_stale = false;
                }
                Fetch::Failed(_) => {
                    self.drop_pictures();
                    self.pictures_stale = false;
                }
                Fetch::Pending => {}
            }
        }
    }

    /// The sheets that show in the tabs, with their index in the workbook.
    pub fn visible(&self) -> Vec<(usize, &SheetInfo)> {
        self.sheets.iter().enumerate().filter(|(_, s)| !s.hidden).collect()
    }

    pub fn info(&self) -> Option<&SheetInfo> {
        self.sheets.get(self.current)
    }

    fn reset_view(&mut self) {
        self.sel = None;
        self.hits.clear();
        self.hit = 0;
        self.zoom = 1.0;
        self.pan = Vec2::ZERO;
        self.blocks.clear();
        self.asked.clear();
        self.layout = None;
        self.charts.clear();
        self.drop_pictures();
        self.layout_stale = true;
        self.charts_stale = true;
        self.pictures_stale = true;
    }

    /// Lets go of the pictures; their images are freed by [`Grid::upload`].
    fn drop_pictures(&mut self) {
        for p in self.pictures.drain(..) {
            if let Some(id) = p.image {
                self.dead.push(id);
            }
        }
    }

    /// Uploads one more picture's image (decoding costs, so one a frame) and
    /// frees the images of pictures that are gone.
    pub fn upload(&mut self, ctx: &mut Context) {
        for id in self.dead.drain(..) {
            ctx.remove_image(id);
        }
        if let Some(p) = self.pictures.iter_mut().find(|p| p.image.is_none() && !p.failed) {
            p.upload(ctx);
            ctx.request_repaint();
        }
    }

    /// Switches to sheet `i`: a fresh layout, no choice, no hits, the top left.
    pub fn show(&mut self, i: usize) {
        if i >= self.sheets.len() {
            return;
        }
        self.current = i;
        self.reset_view();
    }

    /// An edit happened: what the sheets say, the layout and the charts are
    /// read again, and every block is asked for again as it comes into view.
    /// What is on screen stays until the new reads are in.
    pub fn changed(&mut self) {
        self.version += 1;
        for b in self.blocks.values_mut() {
            b.stale = true;
        }
        self.asked.clear();
        self.sheets_stale = true;
        self.layout_stale = true;
        // The charts follow the cells; the pictures stay as they are.
        self.charts_stale = true;
    }

    /// Takes in the blocks that arrived.
    pub fn poll(&mut self, book: &mut dyn Book) {
        for Reply { sheet, row0, col0, cells } in book.poll() {
            if sheet != self.current {
                continue;
            }
            let key = (row0 / BLOCK_ROWS, col0 / BLOCK_COLS);
            self.asked.remove(&key);
            self.blocks.insert(key, Block::new(cells, self.frame));
            self.blocks_arrived = self.blocks_arrived.wrapping_add(1);
        }
    }

    /// Asks for the blocks the panes show and a block more on every side
    /// (two where the grid is going), up to six a frame, the ones in view
    /// first; lets go of the ones far away.
    pub fn want(&mut self, book: &mut dyn Book, panes: &[Pane; 4], ahead: (i32, i32)) {
        self.frame += 1;
        let Some(layout) = &self.layout else { return };
        let max_r = layout.rows.saturating_sub(1) / BLOCK_ROWS;
        let max_c = layout.cols.saturating_sub(1) / BLOCK_COLS;
        let mut inside: Vec<(u32, u32)> = Vec::new();
        let mut near: Vec<(u32, u32)> = Vec::new();
        for pane in panes.iter().filter(|p| !p.is_empty()) {
            let (br0, br1) = (pane.rows.0 / BLOCK_ROWS, (pane.rows.1 - 1) / BLOCK_ROWS);
            let (bc0, bc1) = (pane.cols.0 / BLOCK_COLS, (pane.cols.1 - 1) / BLOCK_COLS);
            let lo_r = br0.saturating_sub(1 + u32::from(ahead.1 < 0 && pane.sy));
            let hi_r = (br1 + 1 + u32::from(ahead.1 > 0 && pane.sy)).min(max_r);
            let lo_c = bc0.saturating_sub(1 + u32::from(ahead.0 < 0 && pane.sx));
            let hi_c = (bc1 + 1 + u32::from(ahead.0 > 0 && pane.sx)).min(max_c);
            for br in lo_r..=hi_r {
                for bc in lo_c..=hi_c {
                    let key = (br, bc);
                    if (br0..=br1).contains(&br) && (bc0..=bc1).contains(&bc) {
                        if !inside.contains(&key) {
                            inside.push(key);
                        }
                    } else if !near.contains(&key) {
                        near.push(key);
                    }
                }
            }
        }
        let mut budget = 6;
        for key in inside.iter().chain(near.iter()) {
            if let Some(b) = self.blocks.get_mut(key) {
                b.used = self.frame;
                if !b.stale {
                    continue;
                }
            }
            if self.asked.get(key) == Some(&self.version) || budget == 0 {
                continue;
            }
            budget -= 1;
            self.asked.insert(*key, self.version);
            book.request_cells(self.current, key.0 * BLOCK_ROWS, BLOCK_ROWS, key.1 * BLOCK_COLS, BLOCK_COLS);
        }
        if self.blocks.len() > KEEP_BLOCKS {
            let mut by_use: Vec<((u32, u32), u64)> = self.blocks.iter().map(|(k, b)| (*k, b.used)).collect();
            by_use.sort_by_key(|(_, u)| *u);
            for (k, _) in by_use.into_iter().take(self.blocks.len() - KEEP_BLOCKS) {
                self.blocks.remove(&k);
            }
        }
    }

    /// Whether a block is still on its way (so a screen can show a loader).
    pub fn loading(&self) -> bool {
        self.layout.is_none() || (self.blocks.is_empty() && !self.asked.is_empty())
    }

    pub fn slot(&self, row: u32, col: u32) -> Option<&Slot> {
        self.blocks.get(&(row / BLOCK_ROWS, col / BLOCK_COLS))?.get(row, col)
    }

    /// Whether a cell holds text, for text that runs over empty neighbours.
    /// A block not here yet counts as full: nothing runs into it.
    pub fn holds_text(&self, row: u32, col: u32) -> bool {
        match self.blocks.get(&(row / BLOCK_ROWS, col / BLOCK_COLS)) {
            Some(b) => b.get(row, col).is_some_and(|s| !s.cell.text.is_empty()),
            None => true,
        }
    }

    /// Chooses `span` (grown to the merges it touches), typing into `active`.
    pub fn choose(&mut self, span: Span, active: (u32, u32)) {
        let Some(layout) = &self.layout else { return };
        let span = layout.grown(span);
        let active = layout.merge_of(active.0, active.1).map_or(active, |m| (m.row0, m.col0));
        self.sel = Some(Sel { span, active, anchor: active });
    }

    /// Chooses the whole column `col`, or the whole row `row`.
    pub fn choose_line(&mut self, row: Option<u32>, col: Option<u32>) {
        let Some(layout) = &self.layout else { return };
        let (rows, cols) = (layout.rows, layout.cols);
        let span = match (row, col) {
            (Some(r), _) => Span { row0: r, col0: 0, row1: r, col1: cols - 1 },
            (_, Some(c)) => Span { row0: 0, col0: c, row1: rows - 1, col1: c },
            _ => return,
        };
        let active = (span.row0, span.col0);
        self.sel = Some(Sel { span, active, anchor: active });
    }

    /// Drags the choice to `to`, keeping its anchor.
    pub fn extend(&mut self, to: (u32, u32)) -> bool {
        let (Some(layout), Some(sel)) = (&self.layout, self.sel) else { return false };
        let a = sel.anchor;
        let span = layout.grown(Span {
            row0: a.0.min(to.0),
            col0: a.1.min(to.1),
            row1: a.0.max(to.0),
            col1: a.1.max(to.1),
        });
        let active = if span.contains(sel.active.0, sel.active.1) { sel.active } else { a };
        let next = Sel { span, active, anchor: a };
        let changed = next != sel;
        self.sel = Some(next);
        changed
    }

    /// One cell is chosen: a single cell or one merged area.
    pub fn single(&self) -> bool {
        match (&self.layout, self.sel) {
            (Some(l), Some(s)) => s.span.is_cell() || l.merge_of(s.active.0, s.active.1) == Some(s.span),
            _ => false,
        }
    }

    /// The name of the choice, as the name box shows it.
    pub fn name(&self) -> String {
        match (&self.layout, self.sel) {
            (Some(l), Some(s)) => range_name(s.span, l.rows, l.cols),
            _ => String::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout() -> Layout {
        let axes = Axes { col_widths: vec![50.0; 10], row_heights: vec![20.0; 30] };
        Layout::new(&axes, vec![Span { row0: 1, col0: 1, row1: 2, col1: 3 }], &[])
    }

    #[test]
    fn a_hidden_row_takes_no_height_and_no_place_on_the_screen() {
        let axes = Axes { col_widths: vec![50.0; 3], row_heights: vec![20.0; 6] };
        let hidden = [false, true, false, true, false, false];
        let l = Layout::new(&axes, Vec::new(), &hidden);
        assert_eq!(l.rows, 6, "a hidden row keeps its place in the sheet");
        assert_eq!(l.height(), 80.0, "four rows of 20 are left to draw");
        assert_eq!(l.shown_rows(), 4);
        assert!(l.shows(0) && !l.shows(1) && l.shows(2) && !l.shows(3));
        // A place on the screen lands on a row that shows, never on a hidden one.
        assert_eq!(l.row_at(0.0), Some(0));
        assert_eq!(l.row_at(20.0), Some(2), "row 1 is hidden, so 20 is row 2's top");
        assert_eq!(l.row_at(39.0), Some(2));
        assert_eq!(l.row_at(40.0), Some(4), "row 3 is hidden, so 40 is row 4's top");
        assert_eq!(l.row_at(79.0), Some(5));
        assert_eq!(l.row_at(80.0), None);
    }

    #[test]
    fn columns_are_found_by_their_edges() {
        let l = layout();
        assert_eq!(l.col_at(0.0), Some(0));
        assert_eq!(l.col_at(49.9), Some(0));
        assert_eq!(l.col_at(50.0), Some(1));
        assert_eq!(l.col_at(499.9), Some(9));
        assert_eq!(l.col_at(500.0), None);
        assert_eq!(l.col_at(-1.0), None);
        assert_eq!(l.row_at(41.0), Some(2));
    }

    #[test]
    fn merges_cover_and_grow() {
        let l = layout();
        assert_eq!(l.merge_of(2, 3), Some(Span { row0: 1, col0: 1, row1: 2, col1: 3 }));
        assert_eq!(l.merge_of(0, 0), None);
        let g = l.grown(Span::cell(0, 3).union(&Span::cell(1, 3)));
        assert_eq!(g, Span { row0: 0, col0: 1, row1: 2, col1: 3 });
    }

    #[test]
    fn names_of_ranges() {
        assert_eq!(range_name(Span::cell(3, 1), 100, 20), "B4");
        assert_eq!(range_name(Span { row0: 3, col0: 1, row1: 8, col1: 3 }, 100, 20), "B4:D9");
        assert_eq!(range_name(Span { row0: 0, col0: 1, row1: 99, col1: 3 }, 100, 20), "B:D");
        assert_eq!(range_name(Span { row0: 3, col0: 0, row1: 8, col1: 19 }, 100, 20), "4:9");
    }
}
