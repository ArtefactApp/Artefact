//! A workbook for the sheet screen to draw before the engine is wired: sheets
//! of numbers, text and formulas that it evaluates itself, with fills,
//! borders, merges, frozen panes, charts and an undo history. It answers the
//! [`Book`] contract the way the engine will, so the screen cannot tell.

use std::cell::RefCell;
use std::collections::HashMap;

use super::data::{
    Axes, Book, Cell, Chart, Command, Deliver, DocState, Edge, Fetch, HAlign, Op, Picture, Reply, SheetInfo,
    Span, Stats, VAlign, cell_name,
};
use super::formula::{self, Cells, Value};
use super::mock_chart;

/// Points: a default column and a default row.
const COL_W: f32 = 48.0;
const ROW_H: f32 = 15.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Fmt {
    #[default]
    General,
    Fixed(u8),
    Comma(u8),
    Currency(u8),
    Percent(u8),
}

/// How a cell looks, apart from what it holds.
#[derive(Clone, Debug, Default)]
struct Look {
    fill: Option<u32>,
    ink: u32,
    bold: bool,
    italic: bool,
    underline: bool,
    strike: bool,
    size: f32,
    align: Option<HAlign>,
    valign: Option<VAlign>,
    wrap: bool,
    fmt: Fmt,
    /// Left, top, right, bottom.
    edges: [Edge; 4],
    /// A data bar: its colour, and the value that fills the cell.
    bar: Option<(u32, f64)>,
    link: Option<String>,
    indent: u8,
    face: u8,
}

#[derive(Clone, Debug, Default)]
struct MCell {
    raw: String,
    look: Look,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Kind {
    Columns,
    Line,
    Pie,
}

/// A chart of ranges of the workbook.
#[derive(Clone, Debug)]
pub(super) struct ChartSpec {
    pub kind: Kind,
    pub title: String,
    pub at: (f32, f32, f32, f32),
    /// The sheet the data is on.
    pub data: usize,
    /// The categories: a column or a row of cells.
    pub cats: Span,
    /// Each series: its name and its cells.
    pub series: Vec<(String, Span)>,
}

#[derive(Clone, Debug)]
struct MSheet {
    name: String,
    frozen: (u32, u32),
    gridlines: bool,
    hidden: bool,
    tab: Option<u32>,
    cells: HashMap<(u32, u32), MCell>,
    col_w: HashMap<u32, f32>,
    row_h: HashMap<u32, f32>,
    merges: Vec<Span>,
    charts: Vec<ChartSpec>,
    /// Rows and columns used so far (they only grow).
    used: (u32, u32),
}

impl MSheet {
    fn new(name: &str) -> Self {
        Self {
            name: name.into(),
            frozen: (0, 0),
            gridlines: true,
            hidden: false,
            tab: None,
            cells: HashMap::new(),
            col_w: HashMap::new(),
            row_h: HashMap::new(),
            merges: Vec::new(),
            charts: Vec::new(),
            used: (0, 0),
        }
    }

    fn put(&mut self, row: u32, col: u32, raw: impl Into<String>, look: Look) {
        self.used = (self.used.0.max(row + 1), self.used.1.max(col + 1));
        self.cells.insert((row, col), MCell { raw: raw.into(), look });
    }

    fn text(&mut self, row: u32, col: u32, raw: impl Into<String>) {
        self.put(row, col, raw, Look::default());
    }

    fn style(&mut self, row: u32, col: u32, f: impl FnOnce(&mut Look)) {
        let cell = self.cells.entry((row, col)).or_default();
        f(&mut cell.look);
        self.used = (self.used.0.max(row + 1), self.used.1.max(col + 1));
    }
}

/// What a snapshot of the workbook keeps for undo.
type Snapshot = Vec<MSheet>;

#[derive(Default)]
struct Evaluated {
    values: HashMap<(usize, u32, u32), Value>,
    open: Vec<(usize, u32, u32)>,
}

/// The mock workbook.
pub struct MockBook {
    name: String,
    sheets: Vec<MSheet>,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    version: u64,
    saved: u64,
    inbox: Vec<(u32, Reply)>,
    ops: u64,
    finished: HashMap<u64, Result<String, String>>,
    /// Polls an answer waits for, to try the screen on a slow engine.
    latency: u32,
    cache: RefCell<Evaluated>,
}

// ---------------------------------------------------------------- building

const INK: u32 = 0x1F2A44;
const HEAD: u32 = 0xE8EEF9;
const BAND: u32 = 0xF6F8FC;

fn thin(color: u32) -> Edge {
    Edge { weight: 1, color, line: 0 }
}

impl MockBook {
    /// The workbook behind a document of the desk: Budget 2027 for most, a
    /// sales workbook with more sheets than the tabs hold for "Sales by region".
    pub fn for_document(name: &str) -> Self {
        let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
        if stem.to_lowercase().starts_with("sales") { Self::sales(stem) } else { Self::budget(stem) }
    }

    pub fn with_latency(mut self, polls: u32) -> Self {
        self.latency = polls;
        self
    }

    fn base(name: &str, sheets: Vec<MSheet>) -> Self {
        Self {
            name: name.into(),
            sheets,
            undo: Vec::new(),
            redo: Vec::new(),
            version: 0,
            saved: 0,
            inbox: Vec::new(),
            ops: 0,
            finished: HashMap::new(),
            latency: 0,
            cache: RefCell::default(),
        }
    }

    /// Budget: a title, a table of quarters with totals and shares, notes,
    /// a link, long text and a chart; Summary: figures that read Budget and a
    /// pie; Data: four hundred rows to scroll.
    fn budget(name: &str) -> Self {
        let mut s = MSheet::new("Budget");
        s.frozen = (2, 1);
        s.tab = Some(0x0A84FF);
        s.col_w.insert(0, 92.0);
        for c in 1..=4 {
            s.col_w.insert(c, 58.0);
        }
        s.col_w.insert(5, 66.0);
        s.col_w.insert(6, 60.0);
        s.row_h.insert(0, 28.0);
        s.row_h.insert(1, 20.0);
        s.merges.push(Span { row0: 0, col0: 0, row1: 0, col1: 6 });
        s.put(
            0,
            0,
            format!("{name} · plan"),
            Look {
                fill: Some(0x1E3A5F),
                ink: 0xFFFFFF,
                bold: true,
                size: 15.0,
                valign: Some(VAlign::Center),
                indent: 1,
                ..Look::default()
            },
        );
        let head = ["Category", "Q1", "Q2", "Q3", "Q4", "Total", "Share"];
        for (c, h) in head.iter().enumerate() {
            let look = Look {
                fill: Some(HEAD),
                ink: INK,
                bold: true,
                align: Some(if c == 0 { HAlign::Left } else { HAlign::Right }),
                valign: Some(VAlign::Center),
                edges: [
                    Edge::default(),
                    Edge::default(),
                    Edge::default(),
                    Edge { weight: 2, color: 0x1E3A5F, line: 0 },
                ],
                ..Look::default()
            };
            s.put(1, c as u32, *h, look);
        }
        let lines: [(&str, [f64; 4]); 10] = [
            ("Rent", [12000.0, 12000.0, 12000.0, 12000.0]),
            ("Salaries", [84000.0, 86500.0, 86500.0, 91000.0]),
            ("Software", [5400.0, 5400.0, 6200.0, 6200.0]),
            ("Travel", [3200.0, 4800.0, 2900.0, 6100.0]),
            ("Marketing", [7500.0, 9800.0, 11200.0, 14500.0]),
            ("Equipment", [2100.0, 800.0, 3400.0, 1200.0]),
            ("Insurance", [1800.0, 1800.0, 1800.0, 1800.0]),
            ("Utilities", [2400.0, 2100.0, 1900.0, 2600.0]),
            ("Training", [900.0, 1500.0, 700.0, 2200.0]),
            ("Misc", [650.0, 420.0, 880.0, 510.0]),
        ];
        for (i, (cat, q)) in lines.iter().enumerate() {
            let r = 2 + i as u32;
            let band = if i % 2 == 1 { Some(BAND) } else { None };
            s.put(r, 0, *cat, Look { fill: band, ink: INK, bold: true, ..Look::default() });
            for (k, v) in q.iter().enumerate() {
                s.put(
                    r,
                    1 + k as u32,
                    format!("{v}"),
                    Look { fill: band, fmt: Fmt::Comma(0), ..Look::default() },
                );
            }
            s.put(
                r,
                5,
                format!("=SUM(B{0}:E{0})", r + 1),
                Look { fill: band, bold: true, fmt: Fmt::Currency(0), ..Look::default() },
            );
            s.put(
                r,
                6,
                format!("=F{}/F$13", r + 1),
                Look { fill: band, fmt: Fmt::Percent(1), bar: Some((0x6EA8FF, 0.5)), ..Look::default() },
            );
        }
        let top = Edge { weight: 2, color: 0x1E3A5F, line: 0 };
        s.put(
            12,
            0,
            "Total",
            Look {
                bold: true,
                edges: [Edge::default(), top, Edge::default(), Edge::default()],
                ..Look::default()
            },
        );
        for c in 1..=5u32 {
            let col = (b'A' + c as u8) as char;
            s.put(
                12,
                c,
                format!("=SUM({col}3:{col}12)"),
                Look {
                    bold: true,
                    fmt: if c == 5 { Fmt::Currency(0) } else { Fmt::Comma(0) },
                    edges: [Edge::default(), top, Edge::default(), Edge::default()],
                    ..Look::default()
                },
            );
        }
        s.put(
            12,
            6,
            "=SUM(G3:G12)",
            Look {
                bold: true,
                fmt: Fmt::Percent(0),
                edges: [Edge::default(), top, Edge::default(), Edge::default()],
                ..Look::default()
            },
        );

        s.put(14, 0, "Assumptions", Look { bold: true, size: 13.0, ink: 0x1E3A5F, ..Look::default() });
        s.text(15, 0, "Growth");
        s.put(
            15,
            1,
            "0.04",
            Look {
                fmt: Fmt::Percent(1),
                ink: 0x0A60C8,
                fill: Some(0xFFF8D6),
                edges: [thin(0xD0B000); 4],
                ..Look::default()
            },
        );
        s.text(16, 0, "Next year");
        s.put(16, 1, "=F13*(1+B16)", Look { fmt: Fmt::Currency(0), bold: true, ..Look::default() });
        s.text(17, 0, "Check");
        s.put(
            17,
            1,
            "=IF(F13>400000,\"Over plan\",\"On plan\")",
            Look { bold: true, ink: 0x1B7F3B, ..Look::default() },
        );
        s.put(
            19,
            0,
            "Prepared for the board meeting of January 2027, figures in US dollars",
            Look { italic: true, ink: 0x6B7280, ..Look::default() },
        );
        s.put(
            20,
            0,
            "Rent is fixed by the lease until 2029; salaries include the two hires planned for Q4.",
            Look { wrap: true, valign: Some(VAlign::Top), ..Look::default() },
        );
        s.merges.push(Span { row0: 20, col0: 0, row1: 22, col1: 3 });
        s.put(
            23,
            0,
            "Open the summary",
            Look { underline: true, ink: 0x0A60C8, link: Some("Summary!A1".into()), ..Look::default() },
        );
        s.put(
            24,
            0,
            "Old figures",
            Look {
                strike: true,
                ink: 0x9CA3AF,
                edges: [Edge { weight: 1, color: 0x9CA3AF, line: 1 }; 4],
                ..Look::default()
            },
        );
        s.put(
            24,
            1,
            "dashed",
            Look {
                edges: [Edge { weight: 1, color: 0x9CA3AF, line: 2 }; 4],
                align: Some(HAlign::Center),
                ..Look::default()
            },
        );
        s.put(
            24,
            2,
            "double",
            Look {
                edges: [Edge { weight: 1, color: 0x1E3A5F, line: 3 }; 4],
                align: Some(HAlign::Center),
                ..Look::default()
            },
        );
        s.put(24, 3, "serif", Look { face: 1, size: 12.0, ..Look::default() });
        s.put(24, 4, "mono", Look { face: 2, ..Look::default() });
        s.charts.push(ChartSpec {
            kind: Kind::Columns,
            title: "Spend by quarter".into(),
            at: (8.0, 27.0 * ROW_H + 24.0, 330.0, 200.0),
            data: 0,
            cats: Span { row0: 1, col0: 1, row1: 1, col1: 4 },
            series: vec![
                ("Rent".into(), Span { row0: 2, col0: 1, row1: 2, col1: 4 }),
                ("Software".into(), Span { row0: 4, col0: 1, row1: 4, col1: 4 }),
                ("Marketing".into(), Span { row0: 6, col0: 1, row1: 6, col1: 4 }),
            ],
        });

        let mut sum = MSheet::new("Summary");
        sum.tab = Some(0x34C759);
        sum.gridlines = false;
        sum.col_w.insert(0, 120.0);
        sum.col_w.insert(1, 90.0);
        sum.put(0, 0, "Summary", Look { bold: true, size: 20.0, ink: 0x1E3A5F, ..Look::default() });
        sum.row_h.insert(0, 34.0);
        let kpis = [
            ("Total spend", "=Budget!F13", Fmt::Currency(0)),
            ("Biggest line", "=MAX(Budget!F3:F12)", Fmt::Currency(0)),
            ("Average line", "=AVERAGE(Budget!F3:F12)", Fmt::Currency(0)),
            ("Lines", "=COUNT(Budget!F3:F12)", Fmt::General),
            ("Next year", "=Budget!B17", Fmt::Currency(0)),
        ];
        for (i, (label, f, fmt)) in kpis.iter().enumerate() {
            let r = 2 + i as u32;
            sum.put(r, 0, *label, Look { ink: 0x6B7280, ..Look::default() });
            sum.put(r, 1, *f, Look { bold: true, fmt: *fmt, size: 12.0, ..Look::default() });
        }
        sum.charts.push(ChartSpec {
            kind: Kind::Pie,
            title: "Where it goes".into(),
            at: (8.0, 9.0 * ROW_H, 280.0, 220.0),
            data: 0,
            cats: Span { row0: 2, col0: 0, row1: 11, col1: 0 },
            series: vec![("Total".into(), Span { row0: 2, col0: 5, row1: 11, col1: 5 })],
        });

        let mut data = MSheet::new("Data");
        data.tab = Some(0xFF9F0A);
        data.frozen = (1, 1);
        Self::big(&mut data, 400, 26);

        Self::base(name, vec![s, sum, data])
    }

    /// A sheet of `rows` by `cols` figures: a header, a label column, numbers
    /// and a total at the end of every row.
    fn big(s: &mut MSheet, rows: u32, cols: u32) {
        s.col_w.insert(0, 64.0);
        for c in 0..cols {
            let title = if c == 0 {
                "Row".to_string()
            } else if c == cols - 1 {
                "Total".to_string()
            } else {
                format!("Series {c}")
            };
            s.put(
                0,
                c,
                title,
                Look {
                    bold: true,
                    fill: Some(HEAD),
                    ink: INK,
                    align: Some(HAlign::Center),
                    ..Look::default()
                },
            );
        }
        for r in 1..rows {
            s.put(r, 0, format!("Item {r}"), Look { ink: INK, bold: true, ..Look::default() });
            for c in 1..cols - 1 {
                let x = (r * 31 + c * 17 + (r * c) % 13) % 997;
                if (r + c) % 11 == 0 {
                    s.put(r, c, format!("n/a {x}"), Look::default());
                } else {
                    s.put(
                        r,
                        c,
                        format!("{}", f64::from(x) / 4.0),
                        Look { fmt: Fmt::Fixed(2), ..Look::default() },
                    );
                }
            }
            let last = (b'A' + (cols - 2) as u8) as char;
            s.put(
                r,
                cols - 1,
                format!("=SUM(B{0}:{last}{0})", r + 1),
                Look { bold: true, fmt: Fmt::Comma(1), ..Look::default() },
            );
        }
    }

    /// Five region sheets (more than the tabs hold) and an overview.
    fn sales(name: &str) -> Self {
        let regions = ["North", "South", "East", "West"];
        let mut sheets = Vec::new();
        let mut over = MSheet::new("Overview");
        over.tab = Some(0x5856D6);
        over.col_w.insert(0, 90.0);
        over.col_w.insert(1, 72.0);
        over.put(0, 0, "Region", Look { bold: true, fill: Some(HEAD), ..Look::default() });
        over.put(
            0,
            1,
            "Sales",
            Look { bold: true, fill: Some(HEAD), align: Some(HAlign::Right), ..Look::default() },
        );
        for (i, r) in regions.iter().enumerate() {
            over.text(1 + i as u32, 0, *r);
            over.put(
                1 + i as u32,
                1,
                format!("=SUM({r}!B2:B7)"),
                Look { fmt: Fmt::Currency(0), ..Look::default() },
            );
        }
        over.put(5, 0, "All regions", Look { bold: true, ..Look::default() });
        over.put(5, 1, "=SUM(B2:B5)", Look { bold: true, fmt: Fmt::Currency(0), ..Look::default() });
        sheets.push(over);
        for (i, r) in regions.iter().enumerate() {
            let mut s = MSheet::new(r);
            s.frozen = (1, 0);
            s.col_w.insert(0, 80.0);
            s.put(0, 0, "Month", Look { bold: true, fill: Some(HEAD), ..Look::default() });
            s.put(
                0,
                1,
                "Sales",
                Look { bold: true, fill: Some(HEAD), align: Some(HAlign::Right), ..Look::default() },
            );
            for (m, month) in ["Jan", "Feb", "Mar", "Apr", "May", "Jun"].iter().enumerate() {
                s.text(1 + m as u32, 0, *month);
                let v = 12000 + (i as u32 * 3100) + (m as u32 * 1700) % 5300;
                s.put(1 + m as u32, 1, format!("{v}"), Look { fmt: Fmt::Currency(0), ..Look::default() });
            }
            s.charts.push(ChartSpec {
                kind: Kind::Line,
                title: format!("{r} by month"),
                at: (110.0, 8.0, 260.0, 170.0),
                data: i + 1,
                cats: Span { row0: 1, col0: 0, row1: 6, col1: 0 },
                series: vec![("Sales".into(), Span { row0: 1, col0: 1, row1: 6, col1: 1 })],
            });
            sheets.push(s);
        }
        Self::base(name, sheets)
    }

    // ------------------------------------------------------------ values

    fn names(&self) -> Vec<String> {
        self.sheets.iter().map(|s| s.name.clone()).collect()
    }

    fn evaluate(&self, sheet: usize, row: u32, col: u32) -> Value {
        let key = (sheet, row, col);
        {
            let cache = self.cache.borrow();
            if let Some(v) = cache.values.get(&key) {
                return v.clone();
            }
            if cache.open.contains(&key) {
                return Value::Err("#REF!");
            }
        }
        let Some(cell) = self.sheets.get(sheet).and_then(|s| s.cells.get(&(row, col))) else {
            return Value::Empty;
        };
        let value = match cell.raw.strip_prefix('=') {
            Some(src) => {
                self.cache.borrow_mut().open.push(key);
                let v = match formula::parse(src, &self.names()) {
                    Ok(e) => formula::eval(&e, sheet, self),
                    Err(e) => Value::Err(e),
                };
                self.cache.borrow_mut().open.pop();
                v
            }
            None => literal(&cell.raw),
        };
        self.cache.borrow_mut().values.insert(key, value.clone());
        value
    }

    /// The text a cell shows.
    fn shown(&self, sheet: usize, row: u32, col: u32, look: &Look) -> String {
        match self.evaluate(sheet, row, col) {
            Value::Num(n) => number(n, look.fmt),
            other => other.text(),
        }
    }

    fn window(&self, sheet: usize, row0: u32, rows: u32, col0: u32, cols: u32) -> Vec<Cell> {
        let Some(s) = self.sheets.get(sheet) else { return Vec::new() };
        let mut out = Vec::new();
        for r in row0..row0 + rows {
            for c in col0..col0 + cols {
                let Some(mc) = s.cells.get(&(r, c)) else { continue };
                let v = self.evaluate(sheet, r, c);
                let l = &mc.look;
                let text = match &v {
                    Value::Num(n) => number(*n, l.fmt),
                    other => other.text(),
                };
                let mut cell = Cell::new(r, c, text);
                cell.fill = l.fill;
                cell.ink = l.ink;
                cell.bold = l.bold;
                cell.italic = l.italic;
                cell.underline = l.underline;
                cell.strike = l.strike;
                cell.size = if l.size > 0.0 { l.size } else { 11.0 };
                cell.align = l.align.unwrap_or(match v {
                    Value::Num(_) => HAlign::Right,
                    Value::Bool(_) | Value::Err(_) => HAlign::Center,
                    _ => HAlign::Left,
                });
                cell.valign = l.valign.unwrap_or_default();
                cell.wrap = l.wrap;
                cell.face = l.face;
                cell.indent = l.indent;
                cell.link = l.link.clone();
                if let (Some((color, top)), Value::Num(n)) = (l.bar, &v) {
                    cell.bar = (*n / top).clamp(0.0, 1.0) as f32;
                    cell.bar_color = color;
                }
                [cell.left, cell.top, cell.right, cell.bottom] = l.edges;
                if !cell.is_blank() {
                    out.push(cell);
                }
            }
        }
        out
    }

    // ------------------------------------------------------------ edits

    fn snapshot(&mut self) {
        self.undo.push(self.sheets.clone());
        self.redo.clear();
        if self.undo.len() > 50 {
            self.undo.remove(0);
        }
    }

    fn touched(&mut self) {
        self.version += 1;
        *self.cache.borrow_mut() = Evaluated::default();
    }

    /// Runs `f` on the look of every cell of `area`, creating the cells of a
    /// small area; a large one (a whole column) changes only what is there.
    fn restyle(&mut self, sheet: usize, area: Span, mut f: impl FnMut(&mut Look)) {
        let Some(s) = self.sheets.get_mut(sheet) else { return };
        let count = u64::from(area.row1 - area.row0 + 1) * u64::from(area.col1 - area.col0 + 1);
        if count <= 4000 {
            for r in area.row0..=area.row1 {
                for c in area.col0..=area.col1 {
                    s.style(r, c, &mut f);
                }
            }
        } else {
            for ((r, c), cell) in &mut s.cells {
                if area.contains(*r, *c) {
                    f(&mut cell.look);
                }
            }
        }
    }

    fn all(&self, sheet: usize, area: Span, f: impl Fn(&Look) -> bool) -> bool {
        let Some(s) = self.sheets.get(sheet) else { return false };
        let count = u64::from(area.row1 - area.row0 + 1) * u64::from(area.col1 - area.col0 + 1);
        if count > 4000 {
            return s.cells.iter().filter(|(k, _)| area.contains(k.0, k.1)).all(|(_, c)| f(&c.look));
        }
        (area.row0..=area.row1)
            .all(|r| (area.col0..=area.col1).all(|c| s.cells.get(&(r, c)).is_some_and(|m| f(&m.look))))
    }

    fn shift(&mut self, sheet: usize, at: u32, by: u32, rows: bool) {
        let Some(s) = self.sheets.get_mut(sheet) else { return };
        let old = std::mem::take(&mut s.cells);
        for ((r, c), cell) in old {
            let key = if rows && r >= at {
                (r + by, c)
            } else if !rows && c >= at {
                (r, c + by)
            } else {
                (r, c)
            };
            s.cells.insert(key, cell);
        }
        for m in &mut s.merges {
            if rows && m.row0 >= at {
                m.row0 += by;
                m.row1 += by;
            } else if !rows && m.col0 >= at {
                m.col0 += by;
                m.col1 += by;
            }
        }
        s.used = if rows { (s.used.0 + by, s.used.1) } else { (s.used.0, s.used.1 + by) };
    }
}

impl MockBook {
    /// The values of the cells of `span` on `sheet`, row by row, for a chart.
    pub(super) fn values(&self, sheet: usize, span: Span) -> Vec<Value> {
        let mut out = Vec::new();
        for r in span.row0..=span.row1 {
            for c in span.col0..=span.col1 {
                out.push(self.evaluate(sheet, r, c));
            }
        }
        out
    }

    /// The text of the cells of `span`: category names, as the sheet shows them.
    pub(super) fn labels(&self, sheet: usize, span: Span) -> Vec<String> {
        let mut out = Vec::new();
        for r in span.row0..=span.row1 {
            for c in span.col0..=span.col1 {
                let look = self
                    .sheets
                    .get(sheet)
                    .and_then(|s| s.cells.get(&(r, c)))
                    .map(|m| m.look.clone())
                    .unwrap_or_default();
                out.push(self.shown(sheet, r, c, &look));
            }
        }
        out
    }
}

impl Cells for MockBook {
    fn value(&self, sheet: usize, row: u32, col: u32) -> Value {
        self.evaluate(sheet, row, col)
    }
    fn used(&self, sheet: usize) -> (u32, u32) {
        self.sheets.get(sheet).map_or((0, 0), |s| s.used)
    }
}

/// What a typed or stored text means: a number, a percentage, a boolean, or text.
fn literal(raw: &str) -> Value {
    let t = raw.trim();
    if t.is_empty() {
        return Value::Empty;
    }
    if let Some(rest) = raw.strip_prefix('\'') {
        return Value::Text(rest.to_string());
    }
    match t.to_ascii_uppercase().as_str() {
        "TRUE" => return Value::Bool(true),
        "FALSE" => return Value::Bool(false),
        _ => {}
    }
    let plain: String = t.chars().filter(|c| *c != ',' && *c != '$').collect();
    if let Ok(n) = plain.parse::<f64>() {
        return Value::Num(n);
    }
    if let Some(p) = plain.strip_suffix('%')
        && let Ok(n) = p.parse::<f64>()
    {
        return Value::Num(n / 100.0);
    }
    Value::Text(raw.to_string())
}

fn grouped(n: f64, decimals: usize) -> String {
    let s = format!("{:.*}", decimals, n.abs());
    let (int, frac) = s.split_once('.').map_or((s.as_str(), None), |(i, f)| (i, Some(f)));
    let mut out = String::new();
    for (i, ch) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    if let Some(f) = frac {
        out.push('.');
        out.push_str(f);
    }
    if n < 0.0 && out.chars().any(|c| c.is_ascii_digit() && c != '0') { format!("-{out}") } else { out }
}

fn number(n: f64, fmt: Fmt) -> String {
    match fmt {
        Fmt::General => formula::general(n),
        Fmt::Fixed(d) => format!("{:.*}", usize::from(d), n),
        Fmt::Comma(d) => grouped(n, usize::from(d)),
        Fmt::Currency(d) => {
            let g = grouped(n, usize::from(d));
            match g.strip_prefix('-') {
                Some(rest) => format!("-${rest}"),
                None => format!("${g}"),
            }
        }
        Fmt::Percent(d) => format!("{:.*}%", usize::from(d), n * 100.0),
    }
}

// ---------------------------------------------------------------- the contract

impl MockBook {
    /// Runs an edit now and keeps its result for [`Book::take_done`].
    fn finish(&mut self, result: Result<String, String>) -> Op {
        self.ops += 1;
        self.finished.insert(self.ops, result);
        Op(self.ops)
    }

    fn run(&mut self, sheet: usize, area: Span, command: &Command) -> Result<String, String> {
        match command {
            Command::Undo => {
                let prev = self.undo.pop().ok_or("Nothing to undo")?;
                self.redo.push(std::mem::replace(&mut self.sheets, prev));
                self.touched();
                return Ok(String::new());
            }
            Command::Redo => {
                let next = self.redo.pop().ok_or("Nothing to redo")?;
                self.undo.push(std::mem::replace(&mut self.sheets, next));
                self.touched();
                return Ok(String::new());
            }
            _ => {}
        }
        if sheet >= self.sheets.len() {
            return Err(format!("Sheet {} is out of range", sheet + 1));
        }
        self.snapshot();
        match command {
            Command::Bold => {
                let on = !self.all(sheet, area, |l| l.bold);
                self.restyle(sheet, area, |l| l.bold = on);
            }
            Command::Italic => {
                let on = !self.all(sheet, area, |l| l.italic);
                self.restyle(sheet, area, |l| l.italic = on);
            }
            Command::AlignLeft => self.restyle(sheet, area, |l| l.align = Some(HAlign::Left)),
            Command::AlignCenter => self.restyle(sheet, area, |l| l.align = Some(HAlign::Center)),
            Command::AlignRight => self.restyle(sheet, area, |l| l.align = Some(HAlign::Right)),
            Command::WrapText => {
                let on = !self.all(sheet, area, |l| l.wrap);
                self.restyle(sheet, area, |l| l.wrap = on);
            }
            Command::Percent => {
                let on = !self.all(sheet, area, |l| matches!(l.fmt, Fmt::Percent(_)));
                self.restyle(sheet, area, |l| l.fmt = if on { Fmt::Percent(0) } else { Fmt::General });
            }
            Command::Comma => {
                let on = !self.all(sheet, area, |l| matches!(l.fmt, Fmt::Comma(_)));
                self.restyle(sheet, area, |l| l.fmt = if on { Fmt::Comma(0) } else { Fmt::General });
            }
            Command::FillColor(c) => {
                let c = *c;
                self.restyle(sheet, area, |l| l.fill = c);
            }
            Command::ClearContents => {
                if let Some(s) = self.sheets.get_mut(sheet) {
                    for ((r, c), cell) in &mut s.cells {
                        if area.contains(*r, *c) {
                            cell.raw.clear();
                        }
                    }
                }
            }
            Command::InsertRows => self.shift(sheet, area.row0, area.row1 - area.row0 + 1, true),
            Command::InsertColumns => self.shift(sheet, area.col0, area.col1 - area.col0 + 1, false),
            Command::ColumnWidth(px) => {
                if let Some(s) = self.sheets.get_mut(sheet) {
                    for c in area.col0..=area.col1 {
                        s.col_w.insert(c, px * 0.75);
                    }
                }
            }
            Command::RowHeight(px) => {
                if let Some(s) = self.sheets.get_mut(sheet) {
                    for r in area.row0..=area.row1 {
                        s.row_h.insert(r, px * 0.75);
                    }
                }
            }
            Command::Undo | Command::Redo => {}
        }
        self.touched();
        Ok(String::new())
    }

    fn write(&mut self, sheet: usize, row: u32, col: u32, input: &str) -> Result<String, String> {
        if sheet >= self.sheets.len() {
            return Err(format!("Sheet {} is out of range", sheet + 1));
        }
        if let Some(src) = input.strip_prefix('=')
            && let Err(e) = formula::parse(src, &self.names())
        {
            return Err(format!("{} can't read that formula ({e})", cell_name(row, col)));
        }
        self.snapshot();
        let s = &mut self.sheets[sheet];
        s.used = (s.used.0.max(row + 1), s.used.1.max(col + 1));
        let cell = s.cells.entry((row, col)).or_default();
        cell.raw = input.to_string();
        // Typing a percentage or an amount gives the cell that format.
        let t = input.trim();
        if cell.look.fmt == Fmt::General && !t.starts_with('=') {
            if t.ends_with('%') && matches!(literal(t), Value::Num(_)) {
                cell.look.fmt = Fmt::Percent(0);
            } else if t.starts_with('$') && matches!(literal(t), Value::Num(_)) {
                cell.look.fmt = Fmt::Currency(2);
            }
        }
        self.touched();
        Ok(String::new())
    }
}

impl Book for MockBook {
    fn sheets(&mut self) -> Fetch<Vec<SheetInfo>> {
        Fetch::Ready(
            self.sheets
                .iter()
                .map(|s| SheetInfo {
                    name: s.name.clone(),
                    rows: s.used.0,
                    cols: s.used.1,
                    frozen_rows: s.frozen.0,
                    frozen_cols: s.frozen.1,
                    gridlines: s.gridlines,
                    hidden: s.hidden,
                    tab_color: s.tab,
                })
                .collect(),
        )
    }

    fn axes(&mut self, sheet: usize, rows: u32, cols: u32) -> Fetch<Axes> {
        let Some(s) = self.sheets.get(sheet) else { return Fetch::Ready(Axes::default()) };
        Fetch::Ready(Axes {
            col_widths: (0..cols).map(|c| s.col_w.get(&c).copied().unwrap_or(COL_W)).collect(),
            row_heights: (0..rows).map(|r| s.row_h.get(&r).copied().unwrap_or(ROW_H)).collect(),
        })
    }

    fn merges(&mut self, sheet: usize) -> Fetch<Vec<Span>> {
        Fetch::Ready(self.sheets.get(sheet).map(|s| s.merges.clone()).unwrap_or_default())
    }

    fn charts(&mut self, sheet: usize) -> Fetch<Vec<Chart>> {
        let Some(s) = self.sheets.get(sheet) else { return Fetch::Ready(Vec::new()) };
        Fetch::Ready(s.charts.iter().map(|spec| mock_chart::build(spec, self)).collect())
    }

    fn pictures(&mut self, _sheet: usize) -> Fetch<Vec<Picture>> {
        Fetch::Ready(Vec::new())
    }

    fn request_cells(&mut self, sheet: usize, row0: u32, rows: u32, col0: u32, cols: u32) {
        let cells = self.window(sheet, row0, rows, col0, cols);
        self.inbox.push((self.latency, Reply { sheet, row0, col0, cells }));
    }

    fn poll(&mut self) -> Vec<Reply> {
        let mut ready = Vec::new();
        let mut waiting = Vec::new();
        for (wait, reply) in self.inbox.drain(..) {
            if wait == 0 { ready.push(reply) } else { waiting.push((wait - 1, reply)) }
        }
        self.inbox = waiting;
        ready
    }

    fn input(&mut self, sheet: usize, row: u32, col: u32) -> Fetch<String> {
        let Some(cell) = self.sheets.get(sheet).and_then(|s| s.cells.get(&(row, col))) else {
            return Fetch::Ready(String::new());
        };
        if cell.raw.starts_with('=') {
            return Fetch::Ready(cell.raw.clone());
        }
        // A value as it was typed: a percentage shows its sign.
        Fetch::Ready(match (literal(&cell.raw), cell.look.fmt) {
            (Value::Num(n), Fmt::Percent(_)) => format!("{}%", formula::general(n * 100.0)),
            _ => cell.raw.clone(),
        })
    }

    fn stats(&mut self, sheet: usize, area: Span) -> Fetch<Stats> {
        let mut out = Stats::default();
        let Some(s) = self.sheets.get(sheet) else { return Fetch::Ready(out) };
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for &(r, c) in s.cells.keys() {
            if !area.contains(r, c) {
                continue;
            }
            match self.evaluate(sheet, r, c) {
                Value::Empty => {}
                Value::Num(n) => {
                    out.filled += 1;
                    out.numbers += 1;
                    out.sum += n;
                    lo = lo.min(n);
                    hi = hi.max(n);
                }
                _ => out.filled += 1,
            }
        }
        if out.numbers > 0 {
            out.min = lo;
            out.max = hi;
        }
        Fetch::Ready(out)
    }

    fn find(&mut self, sheet: usize, query: &str, limit: usize) -> Fetch<Vec<(u32, u32)>> {
        let q = query.trim().to_lowercase();
        let Some(s) = self.sheets.get(sheet) else { return Fetch::Ready(Vec::new()) };
        if q.is_empty() {
            return Fetch::Ready(Vec::new());
        }
        let mut keys: Vec<(u32, u32)> = s.cells.keys().copied().collect();
        keys.sort_unstable();
        Fetch::Ready(
            keys.into_iter()
                .filter(|&(r, c)| {
                    let look = &s.cells[&(r, c)].look;
                    self.shown(sheet, r, c, look).to_lowercase().contains(&q)
                })
                .take(limit)
                .collect(),
        )
    }

    fn command(&mut self, sheet: usize, area: Span, command: &Command) -> Op {
        let result = self.run(sheet, area, command);
        self.finish(result)
    }

    fn set_cell(&mut self, sheet: usize, row: u32, col: u32, input: &str) -> Op {
        let result = self.write(sheet, row, col, input);
        self.finish(result)
    }

    fn state(&mut self) -> DocState {
        DocState {
            known: true,
            generation: self.version,
            dirty: self.version != self.saved,
            can_undo: !self.undo.is_empty(),
            can_redo: !self.redo.is_empty(),
            read_only: None,
        }
    }

    fn export_formats(&mut self) -> Vec<String> {
        vec!["pdf".into(), "xlsx".into(), "csv".into()]
    }

    fn export(&mut self, format: &str) -> Op {
        let name = format!("{}.{format}", self.name);
        self.finish(Ok(name))
    }

    fn deliver(&mut self, how: Deliver) -> Op {
        let name = match how {
            Deliver::Print => format!("{}.pdf", self.name),
            Deliver::Share => {
                self.saved = self.version;
                format!("{}.xlsx", self.name)
            }
        };
        self.finish(Ok(name))
    }

    fn save(&mut self) -> Op {
        self.saved = self.version;
        self.finish(Ok(String::new()))
    }

    fn take_done(&mut self, op: Op) -> Option<Result<String, String>> {
        self.finished.remove(&op.0)
    }

    fn busy(&self) -> bool {
        !self.inbox.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(book: &MockBook, sheet: usize, row: u32, col: u32) -> String {
        book.window(sheet, row, 1, col, 1).first().map(|c| c.text.clone()).unwrap_or_default()
    }

    #[test]
    fn totals_follow_their_cells() {
        let mut b = MockBook::budget("Budget 2027");
        let before = text(&b, 0, 12, 5);
        assert!(before.starts_with('$'), "{before}");
        b.write(0, 2, 1, "0").expect("sets");
        assert_ne!(text(&b, 0, 12, 5), before, "the total changed");
        // Summary reads Budget.
        assert_eq!(text(&b, 1, 2, 1), text(&b, 0, 12, 5));
        // Undo gives the old total back.
        b.run(0, Span::cell(0, 0), &Command::Undo).expect("undoes");
        assert_eq!(text(&b, 0, 12, 5), before);
        assert!(b.state().can_redo);
    }

    #[test]
    fn a_bad_formula_is_refused_and_a_circle_is_an_error() {
        let mut b = MockBook::budget("x");
        assert!(b.write(0, 20, 5, "=SUM(").is_err());
        b.write(0, 30, 0, "=A32").expect("sets");
        b.write(0, 31, 0, "=A31").expect("sets");
        assert_eq!(text(&b, 0, 30, 0), "#REF!");
    }

    #[test]
    fn commands_style_the_area() {
        let mut b = MockBook::budget("x");
        let area = Span { row0: 2, col0: 1, row1: 3, col1: 2 };
        b.run(0, area, &Command::Bold).expect("bolds");
        assert!(b.window(0, 2, 2, 1, 2).iter().all(|c| c.bold));
        b.run(0, area, &Command::Bold).expect("unbolds");
        assert!(b.window(0, 2, 2, 1, 2).iter().all(|c| !c.bold));
        b.run(0, area, &Command::FillColor(Some(0xFFF2A8))).expect("fills");
        assert!(b.window(0, 2, 1, 1, 1)[0].fill == Some(0xFFF2A8));
    }

    #[test]
    fn the_big_sheet_has_ten_thousand_cells() {
        let b = MockBook::budget("x");
        let n = b.sheets[2].cells.len();
        assert!(n >= 10_000, "{n}");
    }

    #[test]
    fn finding_looks_at_what_is_shown() {
        let mut b = MockBook::budget("x");
        let hits = b.find(0, "market", 10).ready().expect("ready");
        assert_eq!(hits, vec![(6, 0)]);
        assert!(b.find(0, "zzz", 10).ready().expect("ready").is_empty());
    }
}
