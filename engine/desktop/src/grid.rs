//! Spreadsheets: the engine's cell windows drawn as a grid on a canvas, with tabs and a formula bar.
use artefact::{CellView, MobileSession, SheetInfo};
use iced::mouse;
use iced::widget::canvas::{self, Canvas, Text};
use iced::widget::{column, container, row, scrollable, text_input, Space};
use iced::{Alignment, Color, Element, Length, Point, Rectangle, Size, Task};

use crate::theme::*;
use crate::viewer::{ViewerState, VMsg};
use crate::{App, Msg};

const ROWS: u32 = 300;
const COLS: u32 = 40;
const HEAD_W: f32 = 44.0;
const HEAD_H: f32 = 24.0;

pub struct GridData {
    pub sheet: u32,
    pub infos: Vec<SheetInfo>,
    pub col_x: Vec<f32>,
    pub row_y: Vec<f32>,
    pub cells: Vec<CellView>,
    pub sel: Option<(u32, u32)>,
    pub formula: String,
    pub dirty: bool,
}

impl GridData {
    pub fn load(s: &MobileSession, doc: u64, sheet: u32) -> Option<GridData> {
        let infos = s.sheets(doc).ok()?;
        let info = infos.get(sheet as usize)?;
        let (rows, cols) = (info.rows.clamp(1, ROWS), info.cols.clamp(1, COLS));
        let ax = s.sheet_axes(doc, sheet, 0, rows, 0, cols).ok()?;
        let cells = s.sheet_cells(doc, sheet, 0, rows, 0, cols).ok()?;
        let mut col_x = vec![HEAD_W];
        for w in &ax.col_widths { let l = *col_x.last().unwrap_or(&HEAD_W); col_x.push(l + w * 1.33); }
        let mut row_y = vec![HEAD_H];
        for h in &ax.row_heights { let l = *row_y.last().unwrap_or(&HEAD_H); row_y.push(l + h * 1.33); }
        Some(GridData { sheet, infos, col_x, row_y, cells, sel: None, formula: String::new(), dirty: false })
    }
}

fn col_name(mut c: u32) -> String {
    let mut s = String::new();
    loop { s.insert(0, (b'A' + (c % 26) as u8) as char); if c < 26 { break; } c = c / 26 - 1; }
    s
}

fn hex(c: u32) -> Color { rgb(c) }

struct GridCanvas<'a> { g: &'a GridData, dark: bool }

impl canvas::Program<Msg> for GridCanvas<'_> {
    type State = ();
    fn update(&self, _s: &mut (), event: &iced::Event, bounds: Rectangle, cursor: mouse::Cursor) -> Option<canvas::Action<Msg>> {
        if let iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) = event {
            let p = cursor.position_in(bounds)?;
            return Some(canvas::Action::publish(Msg::Viewer(VMsg::GridClick(p.x, p.y))).and_capture());
        }
        None
    }

    fn draw(&self, _s: &(), renderer: &iced::Renderer, _t: &iced::Theme, bounds: Rectangle, _c: mouse::Cursor) -> Vec<canvas::Geometry> {
        let g = self.g;
        let mut f = canvas::Frame::new(renderer, bounds.size());
        let (bg, line, head_bg, ink) = if self.dark { (rgb(0x1F1F1F), rgb(0x3C4043), rgb(0x2D2E30), rgb(0xE8EAED)) } else { (Color::WHITE, rgb(0xDADCE0), rgb(0xF1F3F4), rgb(0x202124)) };
        f.fill_rectangle(Point::ORIGIN, bounds.size(), bg);
        let right = *g.col_x.last().unwrap_or(&0.0);
        let bottom = *g.row_y.last().unwrap_or(&0.0);
        for c in &g.cells {
            let (Some(&x0), Some(&x1), Some(&y0), Some(&y1)) = (g.col_x.get(c.col as usize), g.col_x.get(c.col as usize + 1), g.row_y.get(c.row as usize), g.row_y.get(c.row as usize + 1)) else { continue };
            if let Some(fill) = c.fill { f.fill_rectangle(Point::new(x0, y0), Size::new(x1 - x0, y1 - y0), hex(fill)); }
        }
        for x in &g.col_x { f.fill_rectangle(Point::new(*x, HEAD_H), Size::new(1.0, bottom - HEAD_H), line); }
        for y in &g.row_y { f.fill_rectangle(Point::new(HEAD_W, *y), Size::new(right - HEAD_W, 1.0), line); }
        for c in &g.cells {
            if c.text.is_empty() { continue; }
            let (Some(&x0), Some(&x1), Some(&y0), Some(&y1)) = (g.col_x.get(c.col as usize), g.col_x.get(c.col as usize + 1), g.row_y.get(c.row as usize), g.row_y.get(c.row as usize + 1)) else { continue };
            let size = (c.size * 1.33).max(10.0);
            let (px, ha) = match c.align.as_str() { "r" => (x1 - 5.0, iced::alignment::Horizontal::Right), "c" => ((x0 + x1) / 2.0, iced::alignment::Horizontal::Center), _ => (x0 + 5.0, iced::alignment::Horizontal::Left) };
            let col = if c.ink == 0 || c.ink == 0x000000 { ink } else { hex(c.ink) };
            let mut font = SANS;
            if c.bold { font.weight = iced::font::Weight::Bold; }
            f.with_clip(Rectangle::new(Point::new(x0, y0), Size::new(x1 - x0, y1 - y0)), |fr| {
                fr.fill_text(Text { content: c.text.clone(), position: Point::new(px, (y0 + y1) / 2.0 - size / 2.0 - 1.0), color: col, size: size.into(), font, align_x: ha.into(), ..Default::default() });
            });
        }
        // headers
        f.fill_rectangle(Point::ORIGIN, Size::new(right, HEAD_H), head_bg);
        f.fill_rectangle(Point::ORIGIN, Size::new(HEAD_W, bottom), head_bg);
        for i in 0..g.col_x.len().saturating_sub(1) {
            let (a, b) = (g.col_x[i], g.col_x[i + 1]);
            f.fill_text(Text { content: col_name(i as u32), position: Point::new((a + b) / 2.0, 4.0), color: al(ink, 0.7), size: 13.0.into(), align_x: iced::alignment::Horizontal::Center.into(), font: SANS, ..Default::default() });
            f.fill_rectangle(Point::new(a, 0.0), Size::new(1.0, HEAD_H), line);
        }
        for i in 0..g.row_y.len().saturating_sub(1) {
            let (a, b) = (g.row_y[i], g.row_y[i + 1]);
            f.fill_text(Text { content: (i + 1).to_string(), position: Point::new(HEAD_W / 2.0, (a + b) / 2.0 - 7.0), color: al(ink, 0.7), size: 13.0.into(), align_x: iced::alignment::Horizontal::Center.into(), font: SANS, ..Default::default() });
            f.fill_rectangle(Point::new(0.0, a), Size::new(HEAD_W, 1.0), line);
        }
        if let Some((r, c)) = g.sel {
            if let (Some(&x0), Some(&x1), Some(&y0), Some(&y1)) = (g.col_x.get(c as usize), g.col_x.get(c as usize + 1), g.row_y.get(r as usize), g.row_y.get(r as usize + 1)) {
                f.stroke_rectangle(Point::new(x0, y0), Size::new(x1 - x0, y1 - y0), canvas::Stroke::default().with_color(candy::sky()).with_width(2.5));
            }
        }
        vec![f.into_geometry()]
    }
}

impl App {
    pub fn grid_click(&mut self, x: f32, y: f32) -> Task<Msg> {
        let Some(v) = self.v.as_mut() else { return Task::none() };
        let doc = v.doc.id;
        let Some(g) = v.grid.as_mut() else { return Task::none() };
        let c = g.col_x.iter().rposition(|cx| *cx <= x);
        let r = g.row_y.iter().rposition(|ry| *ry <= y);
        if let (Some(c), Some(r)) = (c, r) {
            if c + 1 < g.col_x.len() && r + 1 < g.row_y.len() && x >= HEAD_W && y >= HEAD_H {
                g.sel = Some((r as u32, c as u32));
                g.formula = self.session.sheet_input(doc, g.sheet, r as u32, c as u32).unwrap_or_default();
            }
        }
        Task::none()
    }

    pub fn grid_commit(&mut self) -> Task<Msg> {
        let Some(v) = self.v.as_mut() else { return Task::none() };
        let doc = v.doc.id;
        let Some(g) = v.grid.as_mut() else { return Task::none() };
        let Some((r, c)) = g.sel else { return Task::none() };
        if let Err(e) = self.session.sheet_set_cell(doc, g.sheet, r, c, g.formula.clone()) { self.toast = Some(e.to_string()); return Task::none(); }
        g.dirty = true;
        if let Some(n) = GridData::load(&self.session, doc, g.sheet) { let (sel, f, d) = (g.sel, g.formula.clone(), true); *g = n; g.sel = sel; g.formula = f; g.dirty = d; }
        Task::none()
    }

    pub fn grid_tab(&mut self, i: u32) -> Task<Msg> {
        let Some(v) = self.v.as_mut() else { return Task::none() };
        let doc = v.doc.id;
        let dirty = v.grid.as_ref().map(|g| g.dirty).unwrap_or(false);
        if let Some(n) = GridData::load(&self.session, doc, i) { v.grid = Some(GridData { dirty, ..n }); }
        Task::none()
    }

    pub fn grid_save(&mut self) -> Task<Msg> {
        let Some(v) = self.v.as_mut() else { return Task::none() };
        let (doc, path) = (v.doc.id, v.doc.path.clone().unwrap_or_default());
        match self.session.save_office(doc, path) { Ok(_) => { self.toast = Some("Saved".into()); if let Some(g) = v.grid.as_mut() { g.dirty = false; } } Err(e) => self.toast = Some(e.to_string()) }
        Task::none()
    }

    pub fn grid_element<'a>(&'a self, v: &'a ViewerState) -> Element<'a, Msg> {
        let p = self.p;
        let Some(g) = v.grid.as_ref() else { return Space::new().into() };
        let w = *g.col_x.last().unwrap_or(&100.0) + 40.0;
        let h = *g.row_y.last().unwrap_or(&100.0) + 40.0;
        let cv = Canvas::new(GridCanvas { g, dark: p.dark }).width(w).height(h);
        let grid = scrollable(cv).style(crate::theme::invisible_scroll).direction(scrollable::Direction::Both { vertical: scrollable::Scrollbar::new(), horizontal: scrollable::Scrollbar::new() }).width(Length::Fill).height(Length::Fill);
        let cell_label = g.sel.map(|(r, c)| format!("{}{}", col_name(c), r + 1)).unwrap_or_default();
        let fx = row![
            container(t::<Msg>(cell_label, 15.0, p.ink).font(semibold())).padding([10, 14]).width(70),
            text_input("Select a cell, then type a value or =formula", &g.formula).on_input(|s| Msg::Viewer(VMsg::GridFormula(s))).on_submit(Msg::Viewer(VMsg::GridCommit)).size(16).padding(10).style(input_style(p)),
            if g.dirty { pill("Save", candy::sky(), Msg::Viewer(VMsg::GridSave)) } else { Space::new().into() },
        ].spacing(10).align_y(Alignment::Center);
        let tabs = row(g.infos.iter().enumerate().filter(|(_, i)| !i.hidden).map(|(i, info)| chip(p, Box::leak(info.name.clone().into_boxed_str()), i as u32 == g.sheet, Msg::Viewer(VMsg::GridTab(i as u32))))).spacing(8);
        column![
            Space::new().height(100),
            container(fx).padding([0, 24]),
            container(grid).padding(iced::Padding { top: 10.0, left: 24.0, right: 24.0, bottom: 0.0 }).height(Length::Fill),
            container(scrollable(tabs).style(crate::theme::invisible_scroll).direction(scrollable::Direction::Horizontal(scrollable::Scrollbar::new().width(0).scroller_width(0)))).padding([10, 24]),
        ]
        .into()
    }
}
