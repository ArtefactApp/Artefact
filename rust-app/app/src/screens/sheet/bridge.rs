//! The sheet screen's workbook over `data.backend`: [`BackendBook`] answers
//! the screen's [`Book`] questions with the backend's queries and turns what
//! comes back into the screen's own shapes (the chart steps arrive as JSON).

use std::collections::HashMap;
use std::path::PathBuf;

use serde::Deserialize;

use super::data::{
    Axes, Book, Cell, Chart, Command, Deliver, DocState, Edge, Fetch, Op, Picture, Prim, Reply, Rgba,
    SheetInfo, Span, Stats, TextAlign, TextBase,
};
use crate::backend::{self, Backend, CellSpan, CellWindow, DocId, FontFace, LineStyle, Ticket};

/// What the book keeps between frames.
#[derive(Default)]
pub struct Bridge {
    /// Blocks asked for and not delivered: sheet, first row, rows, first column, columns.
    windows: Vec<(usize, u32, u32, u32, u32)>,
    /// The file name an export will have, by ticket, for its result.
    names: HashMap<u64, String>,
}

pub struct BackendBook<'a> {
    pub backend: &'a mut dyn Backend,
    pub doc: DocId,
    pub st: &'a mut Bridge,
}

fn edge(e: backend::CellEdge) -> Edge {
    Edge {
        weight: e.weight.min(3),
        color: e.color,
        line: match e.line {
            LineStyle::Solid => 0,
            LineStyle::Dashed => 1,
            LineStyle::Dotted => 2,
            LineStyle::Double => 3,
            LineStyle::Hair => 4,
        },
    }
}

fn cell(c: &backend::Cell) -> Cell {
    let mut out = Cell::new(c.row, c.col, c.text.clone());
    out.fill = c.fill;
    out.ink = c.ink;
    out.bold = c.bold;
    out.italic = c.italic;
    out.underline = c.underline;
    out.strike = c.strike;
    out.size = if c.size > 0.0 { c.size } else { 11.0 };
    out.align = c.align;
    out.valign = c.valign;
    out.wrap = c.wrap;
    out.face = match c.face {
        FontFace::Sans => 0,
        FontFace::Serif => 1,
        FontFace::Mono => 2,
    };
    out.indent = c.indent;
    out.rotation = c.rotation;
    out.bar = c.bar.clamp(0.0, 1.0);
    out.bar_color = c.bar_color;
    out.link = c.link.clone();
    out.left = edge(c.left);
    out.top = edge(c.top);
    out.right = edge(c.right);
    out.bottom = edge(c.bottom);
    out
}

// ---------------------------------------------------------------- chart steps

type Color4 = [f32; 4];
type Stroke = ([f32; 4], f32);

/// One drawing step as GridCraft writes it: JSON with a variant per step,
/// colours as red, green, blue, alpha from 0 to 255.
#[derive(Deserialize)]
enum Step {
    Rect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        #[serde(default)]
        radius: f32,
        #[serde(default)]
        fill: Option<Color4>,
        #[serde(default)]
        stroke: Option<Stroke>,
    },
    Line {
        pts: Vec<[f32; 2]>,
        color: Color4,
        width: f32,
        #[serde(default)]
        dash: bool,
    },
    Polygon {
        pts: Vec<[f32; 2]>,
        #[serde(default)]
        fill: Option<Color4>,
        #[serde(default)]
        stroke: Option<Stroke>,
    },
    Wedge {
        cx: f32,
        cy: f32,
        r_outer: f32,
        #[serde(default)]
        r_inner: f32,
        a0: f32,
        a1: f32,
        #[serde(default)]
        fill: Option<Color4>,
        #[serde(default)]
        stroke: Option<Stroke>,
    },
    Circle {
        cx: f32,
        cy: f32,
        r: f32,
        #[serde(default)]
        fill: Option<Color4>,
        #[serde(default)]
        stroke: Option<Stroke>,
    },
    Text {
        text: String,
        color: Color4,
        size: f32,
        #[serde(default)]
        bold: bool,
        #[serde(default)]
        align: TextAlign,
        #[serde(default)]
        valign: TextBase,
        x: f32,
        y: f32,
        #[serde(default)]
        rotation: f32,
    },
}

fn rgba(c: Color4) -> Rgba {
    [c[0] / 255.0, c[1] / 255.0, c[2] / 255.0, c[3] / 255.0]
}

fn stroke(s: Option<Stroke>) -> Option<(Rgba, f32)> {
    s.map(|(c, w)| (rgba(c), w))
}

/// The steps of a chart, from their JSON. A step that does not read is left out.
pub fn steps(json: &str) -> Vec<Prim> {
    let raw: Vec<serde_json::Value> = serde_json::from_str(json).unwrap_or_default();
    raw.into_iter()
        .filter_map(|v| serde_json::from_value::<Step>(v).ok())
        .map(|s| match s {
            Step::Rect { x, y, w, h, radius, fill, stroke: st } => {
                Prim::Rect { x, y, w, h, radius, fill: fill.map(rgba), stroke: stroke(st) }
            }
            Step::Line { pts, color, width, dash } => Prim::Line { pts, color: rgba(color), width, dash },
            Step::Polygon { pts, fill, stroke: st } => {
                Prim::Polygon { pts, fill: fill.map(rgba), stroke: stroke(st) }
            }
            Step::Wedge { cx, cy, r_outer, r_inner, a0, a1, fill, stroke: st } => {
                Prim::Wedge { cx, cy, r_outer, r_inner, a0, a1, fill: fill.map(rgba), stroke: stroke(st) }
            }
            Step::Circle { cx, cy, r, fill, stroke: st } => {
                Prim::Circle { cx, cy, r, fill: fill.map(rgba), stroke: stroke(st) }
            }
            Step::Text { text, color, size, bold, align, valign, x, y, rotation } => {
                Prim::Text { text, color: rgba(color), size, bold, align, valign, x, y, rotation }
            }
        })
        .collect()
}

fn fail<T>(e: backend::BackendError) -> Fetch<T> {
    Fetch::Failed(e)
}

impl BackendBook<'_> {
    /// Where exports go: next to the file, else the temporary folder.
    fn folder(&mut self) -> PathBuf {
        let parent = self
            .backend
            .path(self.doc)
            .and_then(|p| p.parent().map(PathBuf::from))
            .unwrap_or_else(std::env::temp_dir);
        // A phone folder's copy follows its folder: a copy made from it goes
        // with the app's documents instead.
        parent
            .ancestors()
            .find(|a| a.file_name().is_some_and(|n| n == "device"))
            .and_then(|d| d.parent())
            .map_or(parent.clone(), |files| files.join("Documents"))
    }

    fn stem(&mut self) -> (String, String) {
        let from_path = self.backend.path(self.doc);
        let name = from_path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .or_else(|| self.backend.info(self.doc).ready().map(|i| i.name.clone()))
            .unwrap_or_else(|| "Workbook".into());
        match name.rsplit_once('.') {
            Some((s, e)) => (s.to_string(), e.to_ascii_lowercase()),
            None => (name, String::new()),
        }
    }

    fn ticket(&mut self, t: Ticket, name: Option<String>) -> Op {
        if let Some(n) = name {
            self.st.names.insert(t.0, n);
        }
        Op(t.0)
    }
}

impl Book for BackendBook<'_> {
    fn sheets(&mut self) -> Fetch<Vec<SheetInfo>> {
        self.backend.sheets(self.doc).map(|s| s.as_ref().clone())
    }

    fn axes(&mut self, sheet: usize, rows: u32, cols: u32) -> Fetch<Axes> {
        self.backend.sheet_axes(self.doc, sheet as u32, rows, cols).map(|a| a.as_ref().clone())
    }

    fn merges(&mut self, sheet: usize) -> Fetch<Vec<Span>> {
        self.backend.sheet_merges(self.doc, sheet as u32).map(|m| {
            m.iter().map(|s| Span { row0: s.row0, col0: s.col0, row1: s.row1, col1: s.col1 }).collect()
        })
    }

    fn charts(&mut self, sheet: usize) -> Fetch<Vec<Chart>> {
        self.backend.sheet_charts(self.doc, sheet as u32).map(|charts| {
            charts
                .iter()
                .map(|c| Chart {
                    x: c.x,
                    y: c.y,
                    width: c.width,
                    height: c.height,
                    chart_width: c.chart_width,
                    chart_height: c.chart_height,
                    prims: steps(&c.prims),
                })
                .collect()
        })
    }

    fn pictures(&mut self, sheet: usize) -> Fetch<Vec<Picture>> {
        self.backend.sheet_pictures(self.doc, sheet as u32).map(|pictures| {
            pictures
                .iter()
                .map(|p| Picture { x: p.x, y: p.y, width: p.width, height: p.height, data: p.data.clone() })
                .collect()
        })
    }

    fn request_cells(&mut self, sheet: usize, row0: u32, rows: u32, col0: u32, cols: u32) {
        let w = (sheet, row0, rows, col0, cols);
        if !self.st.windows.contains(&w) {
            self.st.windows.push(w);
        }
    }

    fn poll(&mut self) -> Vec<Reply> {
        self.backend.poll();
        let mut out = Vec::new();
        let doc = self.doc;
        let backend = &mut *self.backend;
        self.st.windows.retain(|&(sheet, row0, rows, col0, cols)| {
            let w = CellWindow { sheet: sheet as u32, row0, rows, col0, cols };
            match backend.sheet_cells(doc, w) {
                Fetch::Pending => true,
                Fetch::Ready(cells) => {
                    out.push(Reply { sheet, row0, col0, cells: cells.iter().map(cell).collect() });
                    false
                }
                // A block that can't be read stays empty.
                Fetch::Failed(_) => {
                    out.push(Reply { sheet, row0, col0, cells: Vec::new() });
                    false
                }
            }
        });
        out
    }

    fn input(&mut self, sheet: usize, row: u32, col: u32) -> Fetch<String> {
        self.backend.sheet_input(self.doc, sheet as u32, row, col).map(|s| s.as_ref().clone())
    }

    fn stats(&mut self, sheet: usize, area: Span) -> Fetch<Stats> {
        let area = CellSpan { row0: area.row0, col0: area.col0, row1: area.row1, col1: area.col1 };
        self.backend.sheet_stats(self.doc, sheet as u32, area).map(|s| Stats {
            filled: s.filled,
            numbers: s.numbers,
            sum: s.sum,
            min: s.min,
            max: s.max,
        })
    }

    fn find(&mut self, sheet: usize, query: &str, limit: usize) -> Fetch<Vec<(u32, u32)>> {
        if query.trim().is_empty() {
            return Fetch::Ready(Vec::new());
        }
        match self.backend.sheet_find(self.doc, sheet as u32, query.trim(), false, limit as u32) {
            Fetch::Ready(hits) => Fetch::Ready(hits.iter().map(|h| (h.row0, h.col0)).collect()),
            Fetch::Pending => Fetch::Pending,
            Fetch::Failed(e) => fail(e),
        }
    }

    fn command(&mut self, sheet: usize, area: Span, command: &Command) -> Op {
        let params = match command {
            Command::FillColor(Some(c)) => format!("{{\"color\":\"#{:06X}\"}}", c & 0xFF_FFFF),
            Command::FillColor(None) => "{\"color\":\"none\"}".to_string(),
            Command::ColumnWidth(w) => format!(
                "{{\"cols\":\"{}:{}\",\"width\":{:.0}}}",
                super::data::col_name(area.col0),
                super::data::col_name(area.col1),
                w
            ),
            Command::RowHeight(h) => {
                format!("{{\"rows\":\"{}:{}\",\"height\":{:.0}}}", area.row0 + 1, area.row1 + 1, h)
            }
            _ => "{}".to_string(),
        };
        let area = CellSpan { row0: area.row0, col0: area.col0, row1: area.row1, col1: area.col1 };
        let t = self.backend.sheet_command(self.doc, sheet as u32, area, command.name(), &params);
        self.ticket(t, None)
    }

    fn set_cell(&mut self, sheet: usize, row: u32, col: u32, input: &str) -> Op {
        let t = self.backend.set_cell(self.doc, sheet as u32, row, col, input);
        self.ticket(t, None)
    }

    fn state(&mut self) -> DocState {
        match self.backend.info(self.doc) {
            Fetch::Ready(i) => DocState {
                known: true,
                generation: i.generation,
                dirty: i.dirty,
                can_undo: i.undo.is_some(),
                can_redo: i.redo.is_some(),
                read_only: i.read_only.clone(),
            },
            _ => DocState::default(),
        }
    }

    fn export_formats(&mut self) -> Vec<String> {
        match self.backend.info(self.doc) {
            Fetch::Ready(i) if !i.export_formats.is_empty() => i.export_formats.clone(),
            _ => vec!["pdf".into(), "xlsx".into(), "csv".into()],
        }
    }

    fn export(&mut self, format: &str) -> Op {
        let (stem, ext) = self.stem();
        // A copy in the file's own format must not write over the file, nor any
        // copy over a file already there ("Budget.csv" beside "Budget.xlsx").
        let stem = if ext == format { format!("{stem} copy") } else { stem };
        let folder = self.folder();
        let _ = std::fs::create_dir_all(&folder);
        let path = crate::screens::tool_screens::free_path(&folder, &stem, format);
        let name = path.file_name().map_or_else(|| format!("{stem}.{format}"), |n| n.to_string_lossy().into_owned());
        let t = self.backend.export(self.doc, format, &path);
        self.ticket(t, Some(name))
    }

    fn deliver(&mut self, how: Deliver) -> Op {
        match how {
            // No printing or sharing in the host yet: print writes the PDF,
            // share saves the workbook.
            Deliver::Print => self.export("pdf"),
            Deliver::Share => {
                let (stem, ext) = self.stem();
                let t = self.backend.save(self.doc);
                self.ticket(t, Some(format!("{stem}.{ext}")))
            }
        }
    }

    fn directory(&mut self) -> Option<PathBuf> {
        self.backend.path(self.doc).map(|_| self.folder())
    }

    fn save(&mut self) -> Op {
        let t = self.backend.save(self.doc);
        self.ticket(t, None)
    }

    fn take_done(&mut self, op: Op) -> Option<Result<String, String>> {
        let done = self.backend.take_done(Ticket(op.0))?;
        let name = self.st.names.remove(&op.0);
        Some(match done {
            Ok(json) => Ok(name.unwrap_or(json)),
            Err(e) => Err(e.to_string()),
        })
    }

    fn busy(&self) -> bool {
        self.backend.busy() || !self.st.windows.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chart_steps_read_as_gridcraft_writes_them() {
        let json = r#"[
            {"Rect":{"x":0.0,"y":0.0,"w":320.0,"h":200.0,"fill":[255,255,255,255],"stroke":[[217,217,217,255],0.75],"radius":0.0}},
            {"Text":{"x":160.0,"y":10.0,"text":"Totals","size":13.0,"color":[64,64,64,255],"bold":true,"align":"Center","valign":"Top","rotation":0.0}},
            {"Line":{"pts":[[36.0,172.0],[308.0,172.0]],"color":[191,191,191,255],"width":0.75,"dash":false}},
            {"Wedge":{"cx":10.0,"cy":10.0,"r_outer":8.0,"r_inner":0.0,"a0":0.0,"a1":1.5,"fill":[68,114,196,255],"stroke":null}},
            {"Nonsense":{}}
        ]"#;
        let prims = steps(json);
        assert_eq!(prims.len(), 4, "the step that does not read is left out");
        match &prims[0] {
            Prim::Rect { fill: Some(f), stroke: Some((_, w)), .. } => {
                assert_eq!(*f, [1.0, 1.0, 1.0, 1.0]);
                assert_eq!(*w, 0.75);
            }
            other => panic!("{other:?}"),
        }
        assert!(matches!(prims[1], Prim::Text { align: TextAlign::Center, bold: true, .. }));
    }
}
