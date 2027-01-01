//! Drawing the grid: the four panes (grid lines, merges, fills, data bars,
//! borders, charts, the choice, the search hit, then the text), the handles
//! of the choice, the frozen dividers and the heading strips.
//!
//! Drawing is two steps because laying out text needs the text engine and
//! painting borrows it: [`prepare`] lays out what shows and has not been laid
//! out (once per cell, at a zoom of 1), [`draw`] paints.

use std::rc::Rc;

use rust_glass::paint::Painter;
use rust_glass::prelude::*;
use rust_glass::text::{TextAlign as GlassAlign, TextEngine, TextLayout};

use super::data::{Cell, Edge, HAlign, Span, VAlign, col_name};
use super::geo::{Geo, Pane};
use super::model::{BLOCK_COLS, BLOCK_ROWS, Grid, Layout, Slot};
use crate::kit::fonts::Face;

/// Space inside a cell around its text, in points at a zoom of 1.
const PAD: f32 = 2.0;
/// How far one step of indent moves the text.
const INDENT: f32 = 7.0;
/// Columns left of the view whose text may run into it.
const SPILL: u32 = 8;
/// The heading labels' size.
const LABEL: f32 = 11.0;

/// The colours of the sheet in light or dark.
#[derive(Clone, Copy)]
pub struct Look {
    pub dark: bool,
    pub paper: Color,
    /// The ink of text whose colour is automatic.
    pub ink: Color,
    pub line: Color,
    pub head: Color,
    pub sep: Color,
    pub accent: Color,
    /// Points per pixel, to keep thin lines one pixel wide.
    pub px: f32,
}

impl Look {
    pub fn new(ctx: &Context) -> Self {
        let dark = ctx.theme.dark;
        let paper = if dark { Color::gray(0.12) } else { Color::WHITE };
        let ink = if dark { Color::gray(0.89) } else { Color::hex(0x15171C) };
        Self {
            dark,
            paper,
            ink,
            line: paper.lerp(ink, if dark { 0.16 } else { 0.11 }),
            head: paper.lerp(ink, if dark { 0.10 } else { 0.045 }),
            sep: paper.lerp(ink, if dark { 0.20 } else { 0.14 }),
            accent: ctx.theme.accent,
            px: 1.0 / ctx.pixels_per_point.max(1.0),
        }
    }

    /// Text on the strips and the numbers' quiet ink.
    fn quiet(&self) -> Color {
        self.ink.fade(0.6)
    }
}

/// Text laid out for this frame's heading strips.
#[derive(Default)]
pub struct Heads {
    cols: Vec<(u32, Rc<TextLayout>)>,
    rows: Vec<(u32, Rc<TextLayout>)>,
}

// ---------------------------------------------------------------- preparing

fn face(cell: &Cell) -> TextStyle {
    let weight = if cell.bold { 700 } else { 400 };
    let size = cell.size.max(1.0);
    match (cell.face, cell.italic) {
        (2, _) => {
            let s = TextStyle::new(size).mono();
            if cell.bold { s.weight(Weight::Bold) } else { s }
        }
        (1, true) => Face::SerifItalic.at(size),
        (1, false) => Face::Serif.at(size),
        (_, true) => Face::JakartaItalic(weight).at(size),
        (_, false) => Face::Jakarta(weight).at(size),
    }
}

fn lay(text: &mut TextEngine, cell: &Cell, layout: &Layout) -> Rc<TextLayout> {
    let mut style = face(cell);
    if cell.wrap {
        let span = layout.merge_of(cell.row, cell.col).unwrap_or(Span::cell(cell.row, cell.col));
        let w = layout.rect(span).width() - 2.0 * PAD - f32::from(cell.indent) * INDENT;
        style = style.wrap(w.max(8.0)).align(match cell.align {
            HAlign::Left => GlassAlign::Left,
            HAlign::Center => GlassAlign::Center,
            HAlign::Right => GlassAlign::Right,
        });
    }
    // A cell can hold a page of text: lay out the part that can show.
    let shown = match cell.text.char_indices().nth(400) {
        Some((i, _)) => &cell.text[..i],
        None => cell.text.as_str(),
    };
    text.layout(shown, &style)
}

/// The cells of `rows` by `cols` (half open), block by block, and the merged
/// areas that begin outside them and reach in.
fn each<'a>(g: &'a Grid, rows: (u32, u32), cols: (u32, u32), mut f: impl FnMut(&'a Slot)) {
    if rows.0 >= rows.1 || cols.0 >= cols.1 {
        return;
    }
    for br in rows.0 / BLOCK_ROWS..=(rows.1 - 1) / BLOCK_ROWS {
        for bc in cols.0 / BLOCK_COLS..=(cols.1 - 1) / BLOCK_COLS {
            let Some(b) = g.blocks.get(&(br, bc)) else { continue };
            for s in &b.slots {
                let c = &s.cell;
                if c.row >= rows.0 && c.row < rows.1 && c.col >= cols.0 && c.col < cols.1 {
                    f(s);
                }
            }
        }
    }
    let Some(layout) = &g.layout else { return };
    if layout.merges.len() > 4000 {
        return;
    }
    for m in &layout.merges {
        let reaches = m.row1 >= rows.0 && m.row0 < rows.1 && m.col1 >= cols.0 && m.col0 < cols.1;
        let begins_in = m.row0 >= rows.0 && m.row0 < rows.1 && m.col0 >= cols.0 && m.col0 < cols.1;
        if reaches
            && !begins_in
            && let Some(s) = g.slot(m.row0, m.col0)
        {
            f(s);
        }
    }
}

/// Lays out the text of every cell that shows and the heading labels.
pub fn prepare(g: &mut Grid, geo: &Geo, text: &mut TextEngine) -> Heads {
    let mut heads = Heads::default();
    let Grid { layout, blocks, charts, .. } = g;
    let Some(layout) = layout.as_ref() else { return heads };
    let panes = geo.panes(layout);
    for pane in panes.iter().filter(|p| !p.is_empty()) {
        // Text of the cells just left of the view may run into it.
        let cols =
            (if pane.sx { pane.cols.0.saturating_sub(SPILL).max(geo.fc) } else { pane.cols.0 }, pane.cols.1);
        for br in pane.rows.0 / BLOCK_ROWS..=(pane.rows.1 - 1) / BLOCK_ROWS {
            for bc in cols.0 / BLOCK_COLS..=(cols.1 - 1) / BLOCK_COLS {
                let Some(b) = blocks.get_mut(&(br, bc)) else { continue };
                for s in &mut b.slots {
                    let c = &s.cell;
                    if s.laid.is_some() || c.text.is_empty() {
                        continue;
                    }
                    if c.row >= pane.rows.0 && c.row < pane.rows.1 && c.col >= cols.0 && c.col < cols.1 {
                        s.laid = Some(super::model::Laid { layout: lay(text, &s.cell, layout) });
                    }
                }
            }
        }
    }
    // Merged areas that begin out of view and reach into it.
    if layout.merges.len() <= 4000 {
        for m in &layout.merges {
            for pane in panes.iter().filter(|p| !p.is_empty()) {
                let reaches = m.row1 >= pane.rows.0
                    && m.row0 < pane.rows.1
                    && m.col1 >= pane.cols.0
                    && m.col0 < pane.cols.1;
                if reaches && let Some(b) = blocks.get_mut(&(m.row0 / BLOCK_ROWS, m.col0 / BLOCK_COLS)) {
                    for s in &mut b.slots {
                        if s.laid.is_none()
                            && !s.cell.text.is_empty()
                            && (s.cell.row, s.cell.col) == (m.row0, m.col0)
                        {
                            s.laid = Some(super::model::Laid { layout: lay(text, &s.cell, layout) });
                        }
                    }
                }
            }
        }
    }
    for c in charts.iter_mut() {
        c.prepare(text);
    }
    // The heading labels.
    let style = Face::Outfit(500).at(LABEL);
    let hs = geo.z.min(1.5);
    let view_cols = (panes[0].cols.0.min(layout.cols), panes[0].cols.1);
    for c in (0..geo.fc).chain(view_cols.0..view_cols.1) {
        let w = (layout.col_x[c as usize + 1] - layout.col_x[c as usize]) * geo.z;
        let l = text.layout(&col_name(c), &style);
        if l.size.x * hs + 4.0 <= w {
            heads.cols.push((c, l));
        }
    }
    let view_rows = (panes[0].rows.0.min(layout.rows), panes[0].rows.1);
    for r in (0..geo.fr).chain(view_rows.0..view_rows.1) {
        let h = (layout.row_y[r as usize + 1] - layout.row_y[r as usize]) * geo.z;
        let l = text.layout(&(r + 1).to_string(), &style);
        // By the digits, not the line box: a workbook's own rows (15 pt) are
        // lower than the box, and would all go unnumbered.
        if LABEL * hs + 1.0 <= h {
            heads.rows.push((r, l));
        }
    }
    heads
}

// ---------------------------------------------------------------- colours

fn hex(c: u32) -> Color {
    Color::hex(c & 0xFF_FFFF)
}

fn text_color(cell: &Cell, look: &Look) -> Color {
    let fill = cell.fill.map(hex);
    if cell.ink == 0 {
        return match fill {
            Some(f) if f.luma() > 0.5 => Color::hex(0x15171C),
            Some(_) => Color::hex(0xF2F3F5),
            None => look.ink,
        };
    }
    let c = hex(cell.ink);
    if look.dark && fill.is_none() && c.luma() < 0.22 { c.lerp(Color::WHITE, 0.62) } else { c }
}

fn edge_color(e: &Edge, cell: &Cell, look: &Look) -> Color {
    if e.color != 0 {
        return hex(e.color);
    }
    match (look.dark, cell.fill.is_some()) {
        (true, false) => look.ink.fade(0.85),
        _ => Color::BLACK,
    }
}

// ---------------------------------------------------------------- the panes

/// A horizontal or vertical stretch of line, at least one pixel thick, snapped to pixels.
fn bar(p: &mut Painter, a: Vec2, b: Vec2, thick: f32, color: Color, look: &Look) {
    let t = thick.max(look.px);
    let r = if (a.y - b.y).abs() < 0.01 {
        let y = ((a.y - t * 0.5) / look.px).round() * look.px;
        Rect { min: vec2(a.x.min(b.x), y), max: vec2(a.x.max(b.x), y + t) }
    } else {
        let x = ((a.x - t * 0.5) / look.px).round() * look.px;
        Rect { min: vec2(x, a.y.min(b.y)), max: vec2(x + t, a.y.max(b.y)) }
    };
    p.fill(r, 0.0, color);
}

/// A border edge from `a` to `b` on a horizontal or vertical line.
fn edge_line(p: &mut Painter, a: Vec2, b: Vec2, e: &Edge, color: Color, z: f32, look: &Look) {
    let w = if e.line == 4 { look.px } else { (f32::from(e.weight) * 0.5 * z).max(look.px) };
    let horizontal = (a.y - b.y).abs() < 0.01;
    let len = if horizontal { (b.x - a.x).abs() } else { (b.y - a.y).abs() };
    let dir = if horizontal { vec2(1.0, 0.0) } else { vec2(0.0, 1.0) };
    let start = if horizontal { vec2(a.x.min(b.x), a.y) } else { vec2(a.x, a.y.min(b.y)) };
    match e.line {
        1 | 2 => {
            let (dash, gap) = if e.line == 1 { (3.0 * z, 2.0 * z) } else { (z, 1.2 * z) };
            let (dash, gap) = (dash.max(look.px * 2.0), gap.max(look.px * 1.5));
            let mut at = 0.0;
            let mut n = 0;
            while at < len && n < 300 {
                let to = (at + dash).min(len);
                bar(p, start + dir * at, start + dir * to, w, color, look);
                at += dash + gap;
                n += 1;
            }
        }
        3 => {
            let thin = (0.35 * z).max(look.px);
            let off = (0.6 * z).max(look.px);
            let side = if horizontal { vec2(0.0, off) } else { vec2(off, 0.0) };
            bar(p, start - side, start - side + dir * len, thin, color, look);
            bar(p, start + side, start + side + dir * len, thin, color, look);
        }
        _ => bar(p, start, start + dir * len, w, color, look),
    }
}

/// The rectangle of `span` in `pane`, kept near the pane so a whole column
/// does not become a shape of a million points.
fn near(r: Rect, pane: &Pane) -> Rect {
    r.intersect(pane.clip.expand(8.0))
}

fn paint_pane(
    p: &mut Painter,
    g: &Grid,
    geo: &Geo,
    look: &Look,
    pane: &Pane,
    sel_hit: Option<(u32, u32)>,
    charts: bool,
) {
    let Some(layout) = &g.layout else { return };
    let z = geo.z;
    p.clip = pane.clip;
    let gridlines = g.info().is_some_and(|i| i.gridlines);
    let x = |c: u32| geo.x(layout, pane.sx, c);
    let y = |r: u32| geo.y(layout, pane.sy, r);

    // Grid lines, over the sheet and no further.
    if gridlines && !pane.is_empty() {
        let right = x(pane.cols.1).min(pane.clip.max.x);
        let bottom = y(pane.rows.1).min(pane.clip.max.y);
        for c in pane.cols.0..=pane.cols.1.min(layout.cols) {
            let xx = x(c);
            if xx >= pane.clip.min.x - 1.0 && xx <= pane.clip.max.x + 1.0 {
                bar(
                    p,
                    vec2(xx, y(pane.rows.0).max(pane.clip.min.y)),
                    vec2(xx, bottom),
                    look.px,
                    look.line,
                    look,
                );
            }
        }
        for r in pane.rows.0..=pane.rows.1.min(layout.rows) {
            let yy = y(r);
            if yy >= pane.clip.min.y - 1.0 && yy <= pane.clip.max.y + 1.0 {
                bar(
                    p,
                    vec2(x(pane.cols.0).max(pane.clip.min.x), yy),
                    vec2(right, yy),
                    look.px,
                    look.line,
                    look,
                );
            }
        }
        // A merged area shows no grid line through it.
        if layout.merges.len() <= 4000 {
            for m in &layout.merges {
                let reaches = m.row1 >= pane.rows.0
                    && m.row0 < pane.rows.1
                    && m.col1 >= pane.cols.0
                    && m.col0 < pane.cols.1;
                if reaches {
                    let r = near(geo.span_rect(layout, pane, *m), pane).shrink(look.px * 0.5);
                    p.fill(r, 0.0, look.paper);
                }
            }
        }
    }

    let first_of = |c: &Cell| {
        let span = layout.merge_of(c.row, c.col);
        match span {
            Some(m) if (m.row0, m.col0) != (c.row, c.col) => None,
            Some(m) => Some(m),
            None => Some(Span::cell(c.row, c.col)),
        }
    };

    // Fills, data bars.
    each(g, pane.rows, pane.cols, |s| {
        let c = &s.cell;
        let Some(span) = first_of(c) else { return };
        let r = geo.span_rect(layout, pane, span);
        if let Some(f) = c.fill {
            p.fill(near(r, pane).snap(1.0 / look.px), 0.0, hex(f));
        }
        if c.bar > 0.0 {
            let inner = Rect {
                min: r.min + Vec2::splat(z),
                max: vec2(r.min.x + z + (r.width() - 2.0 * z) * c.bar, r.max.y - z),
            };
            p.fill(near(inner, pane), 0.0, hex(c.bar_color).fade(0.55));
        }
    });
    // Borders.
    each(g, pane.rows, pane.cols, |s| {
        let c = &s.cell;
        let Some(span) = first_of(c) else { return };
        let r = geo.span_rect(layout, pane, span);
        if !r.intersects(&pane.clip) {
            return;
        }
        for (e, a, b) in [
            (&c.left, r.min, vec2(r.min.x, r.max.y)),
            (&c.top, r.min, vec2(r.max.x, r.min.y)),
            (&c.right, vec2(r.max.x, r.min.y), r.max),
            (&c.bottom, vec2(r.min.x, r.max.y), r.max),
        ] {
            if e.weight > 0 {
                edge_line(p, a, b, e, edge_color(e, c, look), z, look);
            }
        }
    });
    // Pictures and charts float over the body.
    if charts {
        for pv in &g.pictures {
            let Some(id) = pv.image else { continue };
            let pic = &pv.picture;
            let at = vec2(geo.origin.x + geo.pan.x + pic.x * z, geo.origin.y + geo.pan.y + pic.y * z);
            let r = Rect::from_min_size(at, vec2(pic.width, pic.height) * z);
            if r.intersects(&pane.clip) {
                p.image(r, 0.0, id, rect(0.0, 0.0, 1.0, 1.0), Color::WHITE);
            }
        }
        for cv in &g.charts {
            let c = &cv.chart;
            let at = vec2(geo.origin.x + geo.pan.x + c.x * z, geo.origin.y + geo.pan.y + c.y * z);
            let scale = z * c.width / c.chart_width.max(1.0);
            cv.draw(p, at, scale, pane.clip);
        }
    }
    // The choice.
    if let Some(sel) = g.sel {
        let r = near(geo.span_rect(layout, pane, sel.span), pane);
        let a = look.accent;
        if g.single() {
            p.fill(r, 0.0, a.fade(0.08));
            p.stroke(r, 0.0, 2.0, a);
        } else {
            let act =
                layout.merge_of(sel.active.0, sel.active.1).unwrap_or(Span::cell(sel.active.0, sel.active.1));
            let hole = near(geo.span_rect(layout, pane, act), pane);
            let tint = a.fade(0.13);
            let parts = [
                Rect { min: r.min, max: vec2(r.max.x, hole.min.y) },
                Rect { min: vec2(r.min.x, hole.max.y), max: r.max },
                Rect { min: vec2(r.min.x, hole.min.y), max: vec2(hole.min.x, hole.max.y) },
                Rect { min: vec2(hole.max.x, hole.min.y), max: vec2(r.max.x, hole.max.y) },
            ];
            for part in parts {
                if part.is_positive() {
                    p.fill(part, 0.0, tint);
                }
            }
            p.stroke(hole, 0.0, 1.5, a);
            p.stroke(r, 0.0, 2.0, a);
        }
    }
    // The search hit.
    if let Some((row, col)) = sel_hit {
        let span = layout.merge_of(row, col).unwrap_or(Span::cell(row, col));
        let r = near(geo.span_rect(layout, pane, span), pane);
        if r.intersects(&pane.clip) {
            p.fill(r, 0.0, look.accent.fade(0.20));
            p.stroke(r, 0.0, 2.0, look.accent);
        }
    }
    // Text last, over everything.
    let cols =
        (if pane.sx { pane.cols.0.saturating_sub(SPILL).max(geo.fc) } else { pane.cols.0 }, pane.cols.1);
    each(g, pane.rows, cols, |s| paint_text(p, g, layout, geo, look, pane, s));
    p.clip = pane.clip;
}

/// How far, on the screen, a text that does not fit its cell runs on over
/// empty cells: the edge it reaches in direction `dir` (1 right, -1 left).
fn reach(g: &Grid, geo: &Geo, pane: &Pane, at: (u32, u32), dir: i32, until: f32) -> f32 {
    let (row, col) = at;
    let layout = g.layout.as_ref().expect("text is drawn on a grid with a layout");
    let mut c = col as i64;
    let mut edge = if dir > 0 { geo.x(layout, pane.sx, col + 1) } else { geo.x(layout, pane.sx, col) };
    for _ in 0..(SPILL * 4) {
        c += i64::from(dir);
        if c < 0 || c >= i64::from(layout.cols) {
            break;
        }
        let c32 = c as u32;
        if g.holds_text(row, c32) || layout.merge_of(row, c32).is_some() {
            break;
        }
        edge = if dir > 0 { geo.x(layout, pane.sx, c32 + 1) } else { geo.x(layout, pane.sx, c32) };
        if (dir > 0 && edge >= until) || (dir < 0 && edge <= until) {
            break;
        }
    }
    edge
}

fn paint_text(p: &mut Painter, g: &Grid, layout: &Layout, geo: &Geo, look: &Look, pane: &Pane, slot: &Slot) {
    let Some(laid) = &slot.laid else { return };
    let cell = &slot.cell;
    let z = geo.z;
    let span = match layout.merge_of(cell.row, cell.col) {
        Some(m) if (m.row0, m.col0) != (cell.row, cell.col) => return,
        Some(m) => m,
        None => Span::cell(cell.row, cell.col),
    };
    let rect = geo.span_rect(layout, pane, span);
    if rect.width() < 2.0
        || rect.height() < 2.0
        || !rect.expand(SPILL as f32 * 60.0 * z).intersects(&pane.clip)
    {
        return;
    }
    let l = &laid.layout;
    let (tw, th) = (l.size.x * z, l.size.y * z);
    let pad = PAD * z;
    let indent = f32::from(cell.indent) * INDENT * z;
    let inner = rect.width() - 2.0 * pad - indent;
    let mut clip = rect;
    let x = if cell.wrap {
        rect.min.x + pad + if cell.align == HAlign::Left { indent } else { 0.0 }
    } else {
        match cell.align {
            HAlign::Left => rect.min.x + pad + indent,
            HAlign::Right => rect.max.x - pad - indent - tw,
            HAlign::Center => rect.center().x - tw * 0.5,
        }
    };
    if !cell.wrap && tw > inner && span.is_cell() {
        let (left_edge, right_edge) = (pane.clip.min.x - 4.0, pane.clip.max.x + 4.0);
        match cell.align {
            HAlign::Left => {
                clip.max.x =
                    reach(g, geo, pane, (cell.row, cell.col), 1, right_edge.min(x + tw + pad)).max(rect.max.x)
            }
            HAlign::Right => {
                clip.min.x =
                    reach(g, geo, pane, (cell.row, cell.col), -1, left_edge.max(x - pad)).min(rect.min.x)
            }
            HAlign::Center => {
                clip.max.x = reach(g, geo, pane, (cell.row, cell.col), 1, right_edge.min(x + tw + pad))
                    .max(rect.max.x);
                clip.min.x =
                    reach(g, geo, pane, (cell.row, cell.col), -1, left_edge.max(x - pad)).min(rect.min.x);
            }
        }
    }
    let y = match cell.valign {
        VAlign::Top => rect.min.y + pad * 0.5,
        VAlign::Center => rect.center().y - th * 0.5,
        VAlign::Bottom => rect.max.y - th - pad * 0.5,
    };
    let at = vec2(x, y);
    let color = text_color(cell, look);
    let saved = p.clip;
    p.clip = clip.intersect(pane.clip);
    if !p.clip.is_positive() {
        p.clip = saved;
        return;
    }
    p.text_scaled(at, l, color, z, at);
    if (cell.underline || cell.strike) && !cell.wrap {
        let w = (1.0 * z).max(look.px);
        if cell.underline {
            bar(p, vec2(x, y + th * 0.93), vec2(x + tw, y + th * 0.93), w, color, look);
        }
        if cell.strike {
            bar(p, vec2(x, y + th * 0.56), vec2(x + tw, y + th * 0.56), w, color, look);
        }
    }
    p.clip = saved;
}

// ---------------------------------------------------------------- the rest

/// The two handles of the choice: where they are, on the screen.
pub fn handles(g: &Grid, geo: &Geo) -> Option<[Vec2; 2]> {
    let layout = g.layout.as_ref()?;
    let sel = g.sel?;
    let s = sel.span;
    let at = |r: u32, c: u32| vec2(geo.x(layout, c >= geo.fc, c), geo.y(layout, r >= geo.fr, r));
    Some([at(s.row0, s.col0), at(s.row1 + 1, s.col1 + 1)])
}

fn paint_handles(p: &mut Painter, g: &Grid, geo: &Geo, look: &Look, lift: f32) {
    let (Some(pts), Some(sel)) = (handles(g, geo), g.sel) else { return };
    let s = sel.span;
    // A handle is clipped below and right of the strips, and of the frozen
    // panes when its cell scrolls under them.
    let cells = [(s.row0, s.col0), (s.row1 + 1, s.col1 + 1)];
    for (at, (row, col)) in pts.into_iter().zip(cells) {
        p.clip = Rect {
            min: geo.origin
                + vec2(if col > geo.fc { geo.fx } else { 0.0 }, if row > geo.fr { geo.fy } else { 0.0 }),
            max: geo.view.max,
        };
        let r = 8.0 + 1.5 * lift;
        let box_ = Rect::from_center_size(at, Vec2::splat(r * 2.0));
        if !box_.intersects(&p.clip) {
            continue;
        }
        p.shadow(box_.translate(vec2(0.0, 1.5)), Corner::Capsule, 4.0, Color::BLACK.fade(0.16));
        p.fill(box_, Corner::Capsule, Color::WHITE);
        p.stroke(box_.shrink(1.2), Corner::Capsule, 2.4, look.accent);
    }
}

fn paint_heads(p: &mut Painter, g: &Grid, geo: &Geo, look: &Look, heads: &Heads) {
    let Some(layout) = &g.layout else { return };
    let hs = geo.z.min(1.5);
    let sel = g.sel.map(|s| s.span);
    let tint = look.accent.fade(if look.dark { 0.30 } else { 0.16 });
    let strip = |p: &mut Painter, clip: Rect, rect: Rect| {
        p.clip = clip;
        p.fill(rect, 0.0, look.head);
    };
    // Backgrounds.
    let cols = geo.col_heads();
    let rows = geo.row_heads();
    let col_fixed = Rect { min: cols.min, max: vec2(geo.origin.x + geo.fx, cols.max.y) };
    let col_scroll = Rect { min: vec2(geo.origin.x + geo.fx, cols.min.y), max: cols.max };
    let row_fixed = Rect { min: rows.min, max: vec2(rows.max.x, geo.origin.y + geo.fy) };
    let row_scroll = Rect { min: vec2(rows.min.x, geo.origin.y + geo.fy), max: rows.max };
    p.clip = geo.view;
    p.fill(Rect { min: geo.view.min, max: geo.origin }, 0.0, look.head);
    for (clip, which) in [(col_scroll, true), (col_fixed, false)] {
        strip(p, clip, cols);
        let x = |c: u32| geo.x(layout, which, c);
        // Chosen columns.
        if let Some(s) = sel {
            let a = if which { s.col0.max(geo.fc) } else { s.col0 };
            let b = if which { s.col1 + 1 } else { (s.col1 + 1).min(geo.fc) };
            if a < b {
                p.fill(
                    Rect { min: vec2(x(a), cols.min.y), max: vec2(x(b), cols.max.y) }.intersect(clip),
                    0.0,
                    tint,
                );
            }
        }
        // Separators and letters.
        let (lo, hi) = if which { (geo.fc, layout.cols) } else { (0, geo.fc) };
        let first = lo.max(if which {
            heads.cols.iter().map(|h| h.0).filter(|c| *c >= geo.fc).min().unwrap_or(lo).saturating_sub(1)
        } else {
            0
        });
        let mut c = first;
        while c <= hi.min(layout.cols) {
            let xx = x(c);
            if xx > clip.max.x + 1.0 {
                break;
            }
            if xx >= clip.min.x - 1.0 {
                bar(p, vec2(xx, cols.min.y), vec2(xx, cols.max.y), look.px, look.sep, look);
            }
            c += 1;
        }
        for (c, l) in heads.cols.iter().filter(|h| (h.0 >= geo.fc) == which) {
            let w = x(*c + 1) - x(*c);
            let size = l.size * hs;
            let at = vec2(x(*c) + (w - size.x) * 0.5, cols.min.y + (cols.height() - size.y) * 0.5);
            p.text_scaled(at, l, look.quiet(), hs, at);
        }
    }
    for (clip, which) in [(row_scroll, true), (row_fixed, false)] {
        strip(p, clip, rows);
        let y = |r: u32| geo.y(layout, which, r);
        if let Some(s) = sel {
            let a = if which { s.row0.max(geo.fr) } else { s.row0 };
            let b = if which { s.row1 + 1 } else { (s.row1 + 1).min(geo.fr) };
            if a < b {
                p.fill(
                    Rect { min: vec2(rows.min.x, y(a)), max: vec2(rows.max.x, y(b)) }.intersect(clip),
                    0.0,
                    tint,
                );
            }
        }
        let (lo, hi) = if which { (geo.fr, layout.rows) } else { (0, geo.fr) };
        let first = lo.max(if which {
            heads.rows.iter().map(|h| h.0).filter(|r| *r >= geo.fr).min().unwrap_or(lo).saturating_sub(1)
        } else {
            0
        });
        let mut r = first;
        while r <= hi.min(layout.rows) {
            let yy = y(r);
            if yy > clip.max.y + 1.0 {
                break;
            }
            if yy >= clip.min.y - 1.0 {
                bar(p, vec2(rows.min.x, yy), vec2(rows.max.x, yy), look.px, look.sep, look);
            }
            r += 1;
        }
        for (r, l) in heads.rows.iter().filter(|h| (h.0 >= geo.fr) == which) {
            let h = y(*r + 1) - y(*r);
            let size = l.size * hs;
            let at = vec2(rows.min.x + (rows.width() - size.x) * 0.5, y(*r) + (h - size.y) * 0.5);
            p.text_scaled(at, l, look.quiet(), hs, at);
        }
    }
    // The lines that close the strips.
    p.clip = geo.view;
    bar(p, vec2(geo.view.min.x, geo.origin.y), vec2(geo.view.max.x, geo.origin.y), look.px, look.sep, look);
    bar(p, vec2(geo.origin.x, geo.view.min.y), vec2(geo.origin.x, geo.view.max.y), look.px, look.sep, look);
}

/// Paints the whole grid.
pub fn draw(
    p: &mut Painter,
    g: &Grid,
    geo: &Geo,
    look: &Look,
    heads: &Heads,
    hit: Option<(u32, u32)>,
    lift: f32,
) {
    let Some(layout) = &g.layout else { return };
    p.clip = geo.view;
    let panes = geo.panes(layout);
    for (i, pane) in panes.iter().enumerate() {
        if pane.is_empty() {
            continue;
        }
        paint_pane(p, g, geo, look, pane, hit, i == 0);
    }
    paint_handles(p, g, geo, look, lift);
    // Where the frozen panes end, and a soft shade where the body scrolls under them.
    p.clip = Rect { min: geo.origin, max: geo.view.max };
    let divider = look.ink.fade(0.30);
    if geo.fc > 0 {
        let x = geo.origin.x + geo.fx;
        bar(p, vec2(x, geo.origin.y), vec2(x, geo.view.max.y), look.px * 1.5, divider, look);
        shade(p, x, geo.origin.y, geo.view.max.y, (-geo.pan.x / 24.0).clamp(0.0, 1.0), true, look);
    }
    if geo.fr > 0 {
        let y = geo.origin.y + geo.fy;
        bar(p, vec2(geo.origin.x, y), vec2(geo.view.max.x, y), look.px * 1.5, divider, look);
        shade(p, y, geo.origin.x, geo.view.max.x, (-geo.pan.y / 24.0).clamp(0.0, 1.0), false, look);
    }
    paint_heads(p, g, geo, look, heads);
}

/// A soft shade on the scrolling side of a frozen edge once the sheet moved.
fn shade(p: &mut Painter, at: f32, from: f32, to: f32, amount: f32, vertical: bool, look: &Look) {
    if amount <= 0.01 {
        return;
    }
    let ink = look.ink.fade(0.09 * amount);
    let none = look.ink.fade(0.0);
    let depth = 7.0;
    if vertical {
        p.gradient(Rect { min: vec2(at, from), max: vec2(at + depth, to) }, 0.0, ink, none, vec2(1.0, 0.0));
    } else {
        p.gradient(Rect { min: vec2(from, at), max: vec2(to, at + depth) }, 0.0, ink, none, vec2(0.0, 1.0));
    }
}
