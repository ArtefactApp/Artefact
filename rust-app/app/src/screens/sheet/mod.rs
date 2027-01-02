//! Spreadsheets: `Route::Sheet(doc)`. A workbook is shown as a live grid, not
//! as pages: a virtualised canvas of cells you pan, throw and pinch, with the
//! column letters and row numbers on strips that stay put, frozen rows and
//! columns, merged cells, a choice of a cell or a range with handles, the
//! formula bar to type into, the sheet tabs, Find, the dock of formatting
//! keys and charts floating over the cells.
//!
//! Only the cells in view are laid out, and each cell's text is shaped once
//! and drawn at any zoom. The cells come in blocks from the backend
//! (`data.backend`), a block more on every side; nothing waits for them.
//!
//! - `model`: the layout, the blocks of cells, the choice.
//! - `geo`: where the sheet is on the screen, panes, hit tests.
//! - `view`: painting the grid; `chart`: painting the charts.
//! - `input`: taps, long presses, handles, pan, throw, pinch, wheel.
//! - `bars`: the bars over the grid; `edit`: typing, Find, the numbers of a range.
//! - `filter`: a column's filter - its rules, its checklist and its sort, in
//!   one file with the tests that hold them.
//! - `data`: the [`Book`] the screen reads and the backend's shapes;
//!   `bridge`: the book over the backend; `mock`, `formula`, `mock_chart`: a
//!   workbook of the screen's own, for the looks the backend does not carry.

mod bars;
mod bridge;
#[cfg(test)]
mod captures;
mod chart;
mod data;
mod edit;
mod filter;
mod formula;
mod geo;
mod icons;
mod input;
mod mock;
mod mock_chart;
mod model;
mod picture;
mod view;

use rust_glass::paint::Feather;
use rust_glass::prelude::*;

use crate::mock::{Data, DocId};
use crate::shell::{Nav, Route};
use crate::host::Hand;
use data::{Book, Command, Op, Span, Stats};
use model::Grid;

pub use mock::MockBook;

/// What the screen asks of itself after a frame of reading input: things that
/// need the workbook, done once the frame has been read.
#[derive(Clone, Debug)]
enum Act {
    /// Writes `text` into a cell.
    Commit {
        sheet: usize,
        row: u32,
        col: u32,
        text: String,
    },
    Command(Command),
    /// A command on this span, whatever is chosen.
    CommandAt(Span, Command),
    Export(String),
    Print,
    Share,
    /// Go to a place of the workbook (`Sheet2!B4`), or open an address.
    Link(String),
    /// Choose hit `i` of the search.
    Hit(usize),
    Back,
    /// The tab overview.
    Tabs,
    /// Sorts the table by one of its columns, writing the rows back in the new
    /// order so the sheet's own row numbers stay true.
    Sort { sheet: usize, table: Span, col: u32, order: filter::Order },
}

/// What a finished edit is for.
#[derive(Clone, Debug)]
enum Pending {
    Edit,
    /// A file written: its name comes with the result.
    File,
    Save,
    /// The workbook is saved first, then handed to the share sheet or printed.
    Hand(Hand),
}

/// The state of the screen. The workbook lives in the backend; a screen's own
/// workbook can stand in for it (captures and tests).
#[derive(Default)]
pub struct State {
    core: Core,
    local: Option<Box<dyn Book>>,
    bridge: bridge::Bridge,
}

#[derive(Default)]
struct Core {
    doc: Option<DocId>,
    /// When the screen was last drawn, to tell a new visit from a frame.
    seen: f64,
    grid: Grid,
    motion: input::Motion,
    actions: Vec<Act>,
    leave: crate::kit::leave::Leave,
    ask_leave: bool,
    ops: Vec<(Op, Pending)>,
    /// The backend's own workbook (not a stand-in): the file can be handed on.
    real: bool,
    /// Share or Print, for the host once the frame is over.
    hand: Option<Hand>,
    /// A copy just written, by name, to go to Downloads (Android).
    exported: Option<String>,
    /// A web address waiting for "Open web page?".
    link_ask: Option<String>,
    link_open: bool,
    /// The formats the workbook exports to.
    formats: Vec<String>,

    // Find.
    searching: bool,
    query: String,
    find_focus: bool,
    find_since: Option<f64>,
    find_key: Option<(String, usize)>,
    find_version: Option<u32>,
    find_pending: bool,
    find_done: bool,

    // Typing.
    editing: bool,
    text: String,
    text_for: Option<(usize, u32, u32, u32)>,
    focus: bool,
    keyboard_up: bool,
    keyboard_gone: Option<f64>,

    // The numbers of a range.
    stats: Option<Stats>,
    stats_for: Option<(usize, Span, u32)>,
    stats_since: Option<f64>,

    // The bars.
    last_top: Option<f32>,
    bottom_bars: f32,
    /// A cell to scroll into view, and to choose, once the layout is here.
    want_cell: Option<(u32, u32, bool)>,
    text_orig: String,
    last_active: Option<(usize, (u32, u32))>,
    last_covered: f32,
    stats_want: Option<(usize, Span, u32)>,
    find_reset: bool,
    /// How far Find has the foot.
    find_rise: f32,
    /// What Find found, kept while its count fades.
    find_words: String,

    /// The editing view (Numbers' Edit): typing, Format, Insert.
    editing_view: bool,
    /// The column's filter, while one is set, and whether its sheet is open.
    filter: Option<filter::Filter>,
    filter_open: bool,
    /// The filtered column's values, as the sheet's panel lists them.
    filter_values: Vec<filter::Value>,
    /// The sheet, column, workbook version and blocks those values were read at.
    filter_read: Option<(usize, u32, u32, u32)>,
    /// The filter or the workbook changed: read the column again.
    filter_dirty: bool,
    /// The table the filter covers: its headings' row down to its last row, and
    /// the columns its headings span. Sorting works on this.
    filter_table: Option<Span>,
    /// The choice has its edit menu.
    menu_on: bool,
    format_open: bool,
    info_open: bool,
    swap: crate::kit::doc_shell::Swap,
    /// The places of the bars and the grid in the last frame, for captures.
    rects: Rects,
    /// Where its tab was left: the sheet and the pan, once the layout is here.
    restore: Option<crate::tabs::Place>,
}

/// Where things were drawn last frame, in points: for captures and tests.
#[derive(Default, Clone, Copy, Debug)]
pub struct Rects {
    pub view: Rect,
    pub back: Rect,
    pub find: Rect,
    pub more: Rect,
    pub formula: Rect,
    pub name_box: Rect,
    pub tabs: Rect,
    pub dock: Rect,
    pub done: Rect,
    pub edit: Rect,
    pub menu: Rect,
    pub find_bar: Rect,
}

impl State {
    /// Shows `book` instead of the backend's workbook: for captures and tests
    /// that need what the backend does not carry (borders, charts, links).
    pub fn use_book(&mut self, book: Box<dyn Book>) {
        self.local = Some(book);
    }

    /// Where the bars and the grid were last frame.
    pub fn rects(&self) -> Rects {
        self.core.rects
    }

    pub fn zoom(&self) -> f32 {
        self.core.grid.zoom
    }

    pub fn pan(&self) -> Vec2 {
        self.core.grid.pan
    }

    /// The chosen range, as the name box says it ("B4", "B4:D9").
    pub fn chosen(&self) -> String {
        self.core.grid.name()
    }

    /// The editing view is up.
    pub fn editing_view(&self) -> bool {
        self.core.editing_view
    }

    pub fn editing(&self) -> bool {
        self.core.editing
    }

    /// The filter in use, when one is.
    pub fn filter(&self) -> Option<&filter::Filter> {
        self.core.filter.as_ref()
    }

    /// Opens the filter panel on the chosen column (the first one when nothing
    /// is chosen), with the filter that column already has, if any.
    pub fn open_filter(&mut self) {
        self.core.open_filter();
    }

    /// Sets a filter outright, for captures and tests that need a filtered sheet
    /// without tapping through the panel.
    pub fn set_filter(&mut self, col: u32, criteria: filter::Criteria) {
        self.core.filter = Some(filter::Filter { col, criteria });
        self.core.filter_dirty = true;
    }

    /// Whether the filter panel is open.
    pub fn filter_open(&self) -> bool {
        self.core.filter_open
    }

    /// The table the filter covers, when one is set: the rows and columns a
    /// sort works on.
    pub fn filter_table(&self) -> Option<Span> {
        self.core.filter_table
    }

    /// Sorts the filtered table by its column, as the panel's sort buttons do.
    pub fn sort_table(&mut self, order: filter::Order) {
        let (Some(filter), Some(table)) = (self.core.filter.as_ref(), self.core.filter_table) else {
            return;
        };
        let sheet = self.core.grid.current;
        let col = filter.col;
        self.core.actions.push(Act::Sort { sheet, table, col, order });
    }

    /// Puts the filter panel away, keeping the filter in use.
    pub fn close_filter(&mut self) {
        self.core.filter_open = false;
    }

    /// Whether a row shows: a filter hides the rows it leaves out.
    pub fn row_shows(&self, row: u32) -> bool {
        self.core.grid.shows(row)
    }

    /// What a cell shows, if its block is here.
    pub fn cell_text(&self, row: u32, col: u32) -> Option<String> {
        self.core.grid.slot(row, col).map(|s| s.cell.text.clone())
    }

    pub fn cell_bold(&self, row: u32, col: u32) -> bool {
        self.core.grid.slot(row, col).is_some_and(|s| s.cell.bold)
    }

    /// The cells the search found, as (row, column).
    pub fn hits(&self) -> &[(u32, u32)] {
        &self.core.grid.hits
    }

    /// Which hit the search is on.
    pub fn hit_index(&self) -> usize {
        self.core.grid.hit
    }

    pub fn searching(&self) -> bool {
        self.core.searching
    }

    /// The numbers of the chosen range, as the formula bar says them.
    pub fn stats_words(&self) -> Option<String> {
        self.core.stats.map(|s| format!("{} {} {}", s.filled, s.numbers, s.sum))
    }

    pub fn sheet(&self) -> usize {
        self.core.grid.current
    }

    /// The screen rectangle of a cell, if it is on the screen (for captures).
    pub fn cell_rect(&self, view: Rect, row: u32, col: u32) -> Option<Rect> {
        let geo = self.core.make_geo(view)?;
        let layout = self.core.grid.layout.as_ref()?;
        let panes = geo.panes(layout);
        let pane = panes.iter().find(|p| {
            !p.is_empty() && row >= p.rows.0 && row < p.rows.1 && col >= p.cols.0 && col < p.cols.1
        })?;
        let r = geo.span_rect(layout, pane, Span::cell(row, col));
        r.intersects(&pane.clip).then_some(r)
    }
}

pub fn show(state: &mut State, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data) {
    let Route::Sheet(id) = nav.current() else { return };
    let title = data.doc(id).map(|d| d.title()).unwrap_or_default();
    let State { core, local, bridge } = state;
    // A new visit, or another workbook: start from the first sheet.
    if core.doc != Some(id) || ctx.time - core.seen > 1.0 {
        let keep = std::mem::take(&mut core.ops);
        let restore = data.tabs.place_of(crate::tabs::Target::Doc(id)).filter(|p| p.page > 0 || p.x != 0.0 || p.y != 0.0);
        *core = Core { doc: Some(id), ops: keep, restore, ..Core::default() };
        *bridge = bridge::Bridge::default();
    }
    core.seen = ctx.time;
    core.real = local.is_none();
    match local {
        Some(book) => core.frame(ctx, area, nav, book.as_mut(), &title),
        None => {
            data.backend.poll();
            let mut book = bridge::BackendBook { backend: data.backend.as_mut(), doc: id, st: bridge };
            core.frame(ctx, area, nav, &mut book, &title);
        }
    }
    if core.real {
        let be = data.backend.as_mut();
        if std::mem::take(&mut core.ask_leave) || core.leave.taken(ctx, be, id, false) {
            core.leave.back(be, id, true);
        }
        if core.leave.show(ctx, be, id) {
            nav.back();
            ctx.request_repaint();
            ctx.request_relayout();
        }
    }
    // Back where its tab was left, then keep where it is.
    if core.grid.layout.is_some() {
        match core.restore {
            Some(p) if (p.page as usize) != core.grid.current && (p.page as usize) < core.grid.sheets.len() => {
                core.grid.show(p.page as usize);
            }
            Some(p) => {
                if (p.page as usize) == core.grid.current {
                    core.grid.pan = vec2(p.x, p.y);
                }
                core.restore = None;
            }
            None => {
                let pan = core.grid.pan;
                let place = crate::tabs::Place { page: core.grid.current as u32, x: pan.x.round(), y: pan.y.round() };
                data.tabs.set_place(crate::tabs::Target::Doc(id), place);
            }
        }
    }
    if let Some(how) = core.hand.take() {
        crate::host::hand_doc(ctx, data, id, how);
    }
    // The copy is listed at once; beside the workbook is out of reach on a
    // phone, so a copy goes to Downloads there; the toast says where, with Open.
    if let Some(name) = core.exported.take() {
        let parent = data.backend.path(id).and_then(|p| p.parent().map(std::path::Path::to_path_buf));
        let parent = parent.unwrap_or_else(std::env::temp_dir);
        let folder = parent
            .ancestors()
            .find(|a| a.file_name().is_some_and(|n| n == "device"))
            .and_then(|d| d.parent())
            .map_or(parent.clone(), |files| files.join("Documents"));
        let src = folder.join(&name);
        if src.is_file() {
            crate::screens::tool_screens::deliver_file(ctx, data, &src);
        }
    }
}

impl Core {
    /// Opens the filter panel on the chosen column (the first one when nothing
    /// is chosen), with the filter that column already has, if any.
    fn open_filter(&mut self) {
        let col = self.grid.sel.map_or(0, |s| s.active.1);
        match &mut self.filter {
            Some(f) if f.col == col => {}
            other => *other = Some(filter::Filter::new(col)),
        }
        self.filter_dirty = true;
        self.filter_open = true;
    }

    /// Reads the filtered column and hides the rows its filter leaves out. Runs
    /// once per change: when the filter is set or edited, and when an edit
    /// changes the workbook under it.
    fn apply_filter(&mut self) {
        let Some(filter) = self.filter.clone() else {
            if self.filter_dirty {
                self.filter_dirty = false;
                self.grid.set_hidden(Vec::new());
                self.filter_values.clear();
                self.filter_read = None;
            }
            return;
        };
        let read = (self.grid.current, filter.col, self.grid.version, self.grid.blocks_arrived);
        if !self.filter_dirty && self.filter_read == Some(read) {
            return;
        }
        let rows = self.grid.sheets.get(self.grid.current).map_or(0, |s| s.rows);
        // The table the filter covers: the headings are the first row holding
        // more than one value (a title over the table holds one), and its rows
        // run on until the filtered column goes blank - the same block Excel
        // would put its AutoFilter on.
        let cols = self.grid.layout.as_ref().map_or(0, |l| l.cols).min(20);
        let text = |row: u32, col: u32| {
            self.grid.slot(row, col).map(|s| s.cell.text.trim().to_string()).unwrap_or_default()
        };
        let mut start = 0;
        for row in 0..rows.min(50) {
            let filled = (0..cols).filter(|c| !text(row, *c).is_empty()).count();
            if filled > 1 {
                start = row + 1;
                break;
            }
        }
        let mut end = start;
        while end < rows && !text(end, filter.col).is_empty() {
            end += 1;
        }
        let values: Vec<filter::Value> = (start..end)
            .map(|row| match self.grid.slot(row, filter.col) {
                Some(slot) => filter::Value { text: slot.cell.text.clone(), fill: slot.cell.fill },
                None => filter::Value::default(),
            })
            .collect();
        let mut hidden = vec![false; rows as usize];
        for (i, value) in values.iter().enumerate() {
            hidden[start as usize + i] = !filter.criteria.keeps(value);
        }
        // The rows a sort moves: the table's own, under its headings. The
        // columns are the ones its headings span.
        let head = start.saturating_sub(1);
        let first = (0..cols).find(|c| !text(head, *c).is_empty()).unwrap_or(0);
        let last = (0..cols).rev().find(|c| !text(head, *c).is_empty()).unwrap_or(cols.saturating_sub(1));
        let table = Span { row0: start, row1: end.saturating_sub(1), col0: first, col1: last };
        self.grid.set_hidden(hidden);
        self.filter_values = values;
        self.filter_table = Some(table);
        self.filter_read = Some(read);
        self.filter_dirty = false;
    }

    fn frame(&mut self, ctx: &mut Context, area: Rect, nav: &mut Nav, book: &mut dyn Book, title: &str) {
        let st = book.state();
        self.grid.update(book, &st);
        self.apply_filter();
        self.grid.poll(book);
        if self.formats.is_empty() {
            self.formats = book.export_formats();
        }
        self.drain(ctx, book);

        // The bars decide where the grid begins.
        let bars = self.measure(ctx, area);
        let screen = ctx.screen;
        let view = Rect {
            min: vec2(area.min.x, bars.top),
            max: vec2(area.max.x, area.max.y.max(screen.max.y - ctx.keyboard_height)),
        };
        // Bars above the grid that come or go move the strips, not the cells.
        if let Some(last) = self.last_top.replace(bars.top)
            && (bars.top - last).abs() > 0.01
        {
            self.grid.pan.y -= bars.top - last;
            if let Some(g) = &mut self.motion.goal {
                g.y -= bars.top - last;
            }
        }
        self.rects.view = view;
        self.bottom_bars = view.max.y - bars.dock_top;
        let room = self.bottom_bars + 40.0;
        // The part of the grid nothing covers once the bars have settled.
        let safe = Rect { min: vec2(view.min.x, bars.top_final), max: vec2(view.max.x, bars.covered_top) };
        // A cell chosen is brought into view if the bars would hide it.
        let active = self.grid.sel.map(|s| (self.grid.current, s.active));
        let quiet = matches!(self.motion.mode, input::Mode::Idle | input::Mode::Pending);
        if active != self.last_active || (self.editing && (bars.covered_top - self.last_covered).abs() > 1.0)
        {
            if quiet
                && let Some((_, (row, col))) = active
                && self.want_cell.is_none()
            {
                self.want_cell = Some((row, col, false));
            }
            self.last_active = active;
        }
        self.last_covered = bars.covered_top;
        let look = view::Look::new(ctx);

        // Paper under everything, edge to edge.
        region(ctx, "sheet paper", screen.expand(64.0), |ui| {
            ui.painter().fill(screen.expand(64.0), 0.0, look.paper);
        });

        region(ctx, "sheet grid", screen, |ui| {
            ui.clip = screen;
            self.grid.upload(ui.ctx);
            self.gestures(ui, view, safe, room);
            self.step_motion(ui.ctx, view, room);
            // A cell asked for is scrolled to once the bars are where they will stay.
            if self.grid.layout.is_some()
                && let Some((row, col, choose)) = self.want_cell.take()
            {
                if choose {
                    self.grid.choose(Span::cell(row, col), (row, col));
                }
                self.reveal(view, safe, row, col, room);
            }
            if let Some(geo) = self.make_geo(view) {
                let heading = self.heading();
                let panes = geo.panes(self.grid.layout.as_ref().expect("the geometry has a layout"));
                self.grid.want(book, &panes, heading);
                let heads = view::prepare(&mut self.grid, &geo, &mut ui.ctx.text);
                let hit = self.search_hit();
                let fade = Rect { min: view.min, max: view.max };
                let feather = Feather { bottom: 60.0, right: 8.0, ..Default::default() };
                ui.mask = ui.painter().add_mask(fade, 0.0, false, feather);
                let lift = ui.ctx.animate(
                    Id::new("sheet handle lift"),
                    f32::from(self.motion.held_handle),
                    Tuning::SNAP,
                );
                view::draw(&mut ui.painter(), &self.grid, &geo, &look, &heads, hit, lift);
                self.resize_guide(ui, &geo, look.accent);
            }
        });
        if self.grid.loading() || (self.grid.layout.is_none() && self.grid.failed.is_none()) {
            self.loader(ctx, view);
        }
        if let Some(e) = self.grid.failed.clone() {
            self.failed(ctx, view, &e);
        }

        // Edits that need the workbook, then the numbers of a range and Find.
        self.refresh(ctx, book);
        self.draw_bars(ctx, area, nav, book, title, &bars, &st);
        self.run(ctx, nav, book);
        self.keyboard(ctx);
        self.link_prompt(ctx);

        let gliding = self.motion.gliding() || self.grid.loading() || book.busy() || self.find_pending;
        if gliding {
            ctx.request_repaint();
        }
    }

    /// The loader while the layout or the first cells come.
    fn loader(&self, ctx: &mut Context, view: Rect) {
        let size = 36.0;
        let at = Rect::from_center_size(vec2(view.center().x, view.min.y + 72.0), Vec2::splat(size));
        region(ctx, "sheet loader", at, |ui| {
            ui.spinner();
        });
        ctx.request_repaint_after(std::time::Duration::from_millis(32));
    }

    /// A workbook that did not open: what went wrong, plainly.
    fn failed(&self, ctx: &mut Context, view: Rect, why: &str) {
        let w = (view.width() - 48.0).clamp(120.0, 320.0);
        let rect = Rect::from_center_size(view.center() - vec2(0.0, 60.0), vec2(w, 120.0));
        region(ctx, "sheet failed", rect, |ui| {
            ui.align = Align::Center;
            ui.heading("This workbook did not open");
            ui.secondary(why);
        });
    }
}
