//! What the sheet screen asks of a workbook and what it gets back, and the
//! [`Book`] trait the screen draws from.
//!
//! The screen never reaches into the engine. Everything goes through `Book`.
//! [`super::bridge::BackendBook`] implements it over `data.backend` (the
//! shapes of `backend::SheetInfo`, `SheetAxes` and the rest are re-exported
//! here); [`super::mock::MockBook`] implements it over a workbook of its own,
//! richer than the backend's cells (borders, data bars, links, charts), for
//! the looks the backend does not carry yet.
//!
//! Queries return a [`Fetch`] like the backend's: ask again next frame while
//! `Pending`. Cells come in blocks, asked for with [`Book::request_cells`] and
//! read with [`Book::poll`]. Edits return an [`Op`], whose result
//! [`Book::take_done`] gives once.

pub use crate::backend::Fetch;
/// Column widths and row heights of a sheet, in points.
pub use crate::backend::SheetAxes as Axes;
/// A sheet as the grid lays it out: its used area, frozen panes, gridlines,
/// whether it shows, the colour of its tab.
pub use crate::backend::SheetInfo;
pub use crate::backend::{HAlign, VAlign};

/// A border of a cell: its weight (1 thin, 2 medium, 3 thick; 0 none), its
/// colour (`0xRRGGBB`, 0 is automatic) and how the line is drawn (0 solid,
/// 1 dashed, 2 dotted, 3 double, 4 hair).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Edge {
    pub weight: u8,
    pub color: u32,
    pub line: u8,
}

/// A cell as the grid draws it: the text it shows, in its looks. Colours are
/// `0xRRGGBB`.
#[derive(Clone, Debug)]
pub struct Cell {
    pub row: u32,
    pub col: u32,
    pub text: String,
    pub fill: Option<u32>,
    /// 0 is automatic.
    pub ink: u32,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    /// Font size in points.
    pub size: f32,
    pub align: HAlign,
    pub valign: VAlign,
    pub wrap: bool,
    /// 0 sans-serif, 1 serif, 2 monospace.
    pub face: u8,
    /// Indent steps from the aligned edge.
    pub indent: u8,
    /// Text turned by this many degrees (-90..=90; 255 is stacked).
    pub rotation: i16,
    /// A conditional format's data bar: the part of the cell's width it
    /// fills (0 is none), and its colour.
    pub bar: f32,
    pub bar_color: u32,
    /// A web or mail address, or a place in the workbook (`Sheet2!A1`).
    pub link: Option<String>,
    pub left: Edge,
    pub top: Edge,
    pub right: Edge,
    pub bottom: Edge,
}

impl Cell {
    /// A plain cell showing `text`.
    pub fn new(row: u32, col: u32, text: impl Into<String>) -> Self {
        Self {
            row,
            col,
            text: text.into(),
            fill: None,
            ink: 0,
            bold: false,
            italic: false,
            underline: false,
            strike: false,
            size: 11.0,
            align: HAlign::Left,
            valign: VAlign::Bottom,
            wrap: false,
            face: 0,
            indent: 0,
            rotation: 0,
            bar: 0.0,
            bar_color: 0,
            link: None,
            left: Edge::default(),
            top: Edge::default(),
            right: Edge::default(),
            bottom: Edge::default(),
        }
    }

    /// Nothing to draw: no text, fill, bar, link or border.
    pub fn is_blank(&self) -> bool {
        self.text.is_empty()
            && self.fill.is_none()
            && self.bar <= 0.0
            && self.link.is_none()
            && [self.left, self.top, self.right, self.bottom].iter().all(|e| e.weight == 0)
    }
}

/// A rectangle of cells, `row0..=row1` by `col0..=col1`: merged cells, a
/// selection, the area of a command.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Span {
    pub row0: u32,
    pub col0: u32,
    pub row1: u32,
    pub col1: u32,
}

impl Span {
    pub fn cell(row: u32, col: u32) -> Self {
        Self { row0: row, col0: col, row1: row, col1: col }
    }
    pub fn contains(&self, row: u32, col: u32) -> bool {
        (self.row0..=self.row1).contains(&row) && (self.col0..=self.col1).contains(&col)
    }
    pub fn is_cell(&self) -> bool {
        self.row0 == self.row1 && self.col0 == self.col1
    }
    pub fn union(&self, o: &Span) -> Span {
        Span {
            row0: self.row0.min(o.row0),
            col0: self.col0.min(o.col0),
            row1: self.row1.max(o.row1),
            col1: self.col1.max(o.col1),
        }
    }
}

/// What a selection holds, for the line in the formula bar.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    pub filled: u32,
    pub numbers: u32,
    pub sum: f64,
    pub min: f64,
    pub max: f64,
}

// ---------------------------------------------------------------- charts

/// A colour as the chart steps carry it: red, green, blue, alpha, each 0 to 1.
pub type Rgba = [f32; 4];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, serde::Deserialize)]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, serde::Deserialize)]
pub enum TextBase {
    #[default]
    Top,
    Middle,
    Bottom,
}

/// One drawing step of a chart, in the chart's own points.
#[derive(Clone, Debug)]
pub enum Prim {
    Rect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        fill: Option<Rgba>,
        stroke: Option<(Rgba, f32)>,
    },
    Line {
        pts: Vec<[f32; 2]>,
        color: Rgba,
        width: f32,
        dash: bool,
    },
    Polygon {
        pts: Vec<[f32; 2]>,
        fill: Option<Rgba>,
        stroke: Option<(Rgba, f32)>,
    },
    /// Angles are in radians from 12 o'clock, clockwise.
    Wedge {
        cx: f32,
        cy: f32,
        r_outer: f32,
        r_inner: f32,
        a0: f32,
        a1: f32,
        fill: Option<Rgba>,
        stroke: Option<(Rgba, f32)>,
    },
    Circle {
        cx: f32,
        cy: f32,
        r: f32,
        fill: Option<Rgba>,
        stroke: Option<(Rgba, f32)>,
    },
    Text {
        text: String,
        color: Rgba,
        size: f32,
        bold: bool,
        align: TextAlign,
        valign: TextBase,
        x: f32,
        y: f32,
        /// Degrees, about (x, y).
        rotation: f32,
    },
}

/// A picture floating over a sheet: where (points from A1) and its encoded
/// bytes, PNG or JPEG.
#[derive(Clone, Debug)]
pub struct Picture {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub data: Vec<u8>,
}

/// A chart floating over a sheet: where it sits (points from A1), its size
/// there, and its own size, in which the steps are drawn.
#[derive(Clone, Debug)]
pub struct Chart {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub chart_width: f32,
    pub chart_height: f32,
    pub prims: Vec<Prim>,
}

// ---------------------------------------------------------------- commands

/// What the dock and the menus ask the engine to do to the cells of an area
/// (the engine's `home.bold`, `edit.undo`, ...).
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Undo,
    Redo,
    Bold,
    Italic,
    AlignLeft,
    AlignCenter,
    AlignRight,
    WrapText,
    Percent,
    Comma,
    InsertRows,
    InsertColumns,
    ClearContents,
    /// `0xRRGGBB`, or `None` for no fill.
    FillColor(Option<u32>),
    /// The columns of the area, this wide in the engine's pixels.
    ColumnWidth(f32),
    /// The rows of the area, this tall in the engine's pixels.
    RowHeight(f32),
}

impl Command {
    /// The engine's name for it.
    pub fn name(&self) -> &'static str {
        match self {
            Command::Undo => "edit.undo",
            Command::Redo => "edit.redo",
            Command::Bold => "home.bold",
            Command::Italic => "home.italic",
            Command::AlignLeft => "home.alignLeft",
            Command::AlignCenter => "home.alignCenter",
            Command::AlignRight => "home.alignRight",
            Command::WrapText => "home.wrapText",
            Command::Percent => "home.percent",
            Command::Comma => "home.comma",
            Command::InsertRows => "home.insertRows",
            Command::InsertColumns => "home.insertColumns",
            Command::ColumnWidth(_) => "home.columnWidth",
            Command::RowHeight(_) => "home.rowHeight",
            Command::ClearContents => "edit.clearContents",
            Command::FillColor(_) => "home.fillColor",
        }
    }
}

/// What the document says about itself.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DocState {
    /// The document has answered: the rest is what it says.
    pub known: bool,
    /// Bumped by every change: what the screen has read is out of date.
    pub generation: u64,
    pub dirty: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    /// Why it can't be edited, if it can't.
    pub read_only: Option<String>,
}

/// The cells of a block, answered to [`Book::request_cells`].
#[derive(Debug)]
pub struct Reply {
    pub sheet: usize,
    /// The block asked for: its first row and column.
    pub row0: u32,
    pub col0: u32,
    /// The cells of the window that show something.
    pub cells: Vec<Cell>,
}

/// How a document leaves the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deliver {
    Print,
    Share,
}

/// An edit or an export in flight: [`Book::take_done`] gives its result.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Op(pub u64);

/// A workbook as the sheet screen sees it.
pub trait Book {
    /// The sheets, in tab order.
    fn sheets(&mut self) -> Fetch<Vec<SheetInfo>>;
    /// Widths and heights of the first `cols` columns and `rows` rows.
    fn axes(&mut self, sheet: usize, rows: u32, cols: u32) -> Fetch<Axes>;
    fn merges(&mut self, sheet: usize) -> Fetch<Vec<Span>>;
    /// The charts floating over a sheet.
    fn charts(&mut self, sheet: usize) -> Fetch<Vec<Chart>>;
    /// The pictures floating over a sheet.
    fn pictures(&mut self, sheet: usize) -> Fetch<Vec<Picture>>;
    /// Asks for the cells of a window. The answer comes from [`Book::poll`].
    fn request_cells(&mut self, sheet: usize, row0: u32, rows: u32, col0: u32, cols: u32);
    /// The answers that arrived since the last call.
    fn poll(&mut self) -> Vec<Reply>;
    /// What the formula bar shows for a cell: its formula, else its value as typed.
    fn input(&mut self, sheet: usize, row: u32, col: u32) -> Fetch<String>;
    fn stats(&mut self, sheet: usize, area: Span) -> Fetch<Stats>;
    /// The cells whose text holds `query`, row by row, at most `limit`.
    fn find(&mut self, sheet: usize, query: &str, limit: usize) -> Fetch<Vec<(u32, u32)>>;
    fn command(&mut self, sheet: usize, area: Span, command: &Command) -> Op;
    fn set_cell(&mut self, sheet: usize, row: u32, col: u32, input: &str) -> Op;
    fn state(&mut self) -> DocState;
    /// The formats the workbook exports to ("pdf", "xlsx", "csv").
    fn export_formats(&mut self) -> Vec<String>;
    /// Exports to a file in `format`. The result is the file's name.
    fn export(&mut self, format: &str) -> Op;
    fn deliver(&mut self, how: Deliver) -> Op;
    /// The folder the workbook's files are written to (exports, saves), when
    /// it is a real file.
    fn directory(&mut self) -> Option<std::path::PathBuf> {
        None
    }
    /// Writes the working copy back (a save on close).
    fn save(&mut self) -> Op;
    /// The result of an edit, once. `None` while it runs.
    fn take_done(&mut self, op: Op) -> Option<Result<String, String>>;
    /// Work is in flight: keep repainting.
    fn busy(&self) -> bool;
}

/// A column's letters: A, B, ... Z, AA, ...
pub fn col_name(mut col: u32) -> String {
    let mut out = Vec::new();
    loop {
        out.push(b'A' + (col % 26) as u8);
        if col < 26 {
            break;
        }
        col = col / 26 - 1;
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

/// The column of a name: "A" is 0, "AA" 26.
pub fn col_index(name: &str) -> Option<u32> {
    if name.is_empty() {
        return None;
    }
    let mut n: u32 = 0;
    for b in name.bytes() {
        if !b.is_ascii_alphabetic() {
            return None;
        }
        n = n.checked_mul(26)?.checked_add(u32::from(b.to_ascii_uppercase() - b'A') + 1)?;
    }
    Some(n - 1)
}

/// "B4" for row 3, column 1.
pub fn cell_name(row: u32, col: u32) -> String {
    format!("{}{}", col_name(col), row + 1)
}

/// Reads `B4`, `$B$4`, `Sheet2!B4` or `#'My sheet'!A1` (the first cell of a
/// range): the sheet's name, if any, and the cell.
pub fn parse_ref(target: &str) -> Option<(Option<String>, u32, u32)> {
    let t = target.trim().trim_start_matches('#');
    let (sheet, cell) = match t.rsplit_once('!') {
        Some((s, c)) => (Some(s.trim_matches('\'').to_string()), c),
        None => (None, t),
    };
    let cell = cell.split(':').next()?.replace('$', "");
    let split = cell.find(|c: char| c.is_ascii_digit())?;
    let (letters, digits) = cell.split_at(split);
    let col = col_index(&letters.to_ascii_uppercase())?;
    let row: u32 = digits.parse().ok()?;
    (row >= 1).then(|| (sheet, row - 1, col))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn column_letters_round_trip() {
        for c in [0, 1, 25, 26, 27, 51, 52, 701, 702, 1999] {
            assert_eq!(col_index(&col_name(c)), Some(c), "{c}");
        }
        assert_eq!(col_name(26), "AA");
        assert_eq!(cell_name(3, 1), "B4");
    }

    #[test]
    fn references_parse() {
        assert_eq!(parse_ref("B4"), Some((None, 3, 1)));
        assert_eq!(parse_ref("$C$7"), Some((None, 6, 2)));
        assert_eq!(parse_ref("Sheet2!B4"), Some((Some("Sheet2".into()), 3, 1)));
        assert_eq!(parse_ref("#'My sheet'!A1:B2"), Some((Some("My sheet".into()), 0, 0)));
        assert_eq!(parse_ref("nothing"), None);
        // Letters in any case; a sheet's name is matched without case by the screen.
        assert_eq!(parse_ref("sheet2!b4"), Some((Some("sheet2".into()), 3, 1)));
        assert_eq!(parse_ref("$aa$10"), Some((None, 9, 26)));
        assert_eq!(parse_ref("B0"), None);
    }
}
