//! The Word and text view: the document as pages of paper that scroll, each
//! paragraph laid out inside its page, as Files and Pages show it. Edit makes
//! a paragraph a text box you type in; the format bar over the keyboard holds
//! bold, italic, underline, the paragraph's style, alignment and lists, and the
//! top bar holds Done, Undo and Redo. Done puts the changes in, to the engine,
//! and saves them.

use rust_glass::input::Key;
use rust_glass::prelude::*;
use rust_glass::widgets::popup::popup_from;
use rust_glass::widgets::scroll::scroll_offset;

use super::content::{Align, Para, ParaStyle, Table, Words};
use crate::backend::{Backend, DocId, DocInfo, PxRect, Scale, Ticket, TileKey};
use crate::kit::doc_shell::{self as shell, Metrics};
use crate::kit::field::Field;
use crate::kit::fonts::Face;
use crate::kit::menu::{Art, Row};
use crate::screens::viewer::annotate::bar::{self, Face as BarFace, Item as BarItem};
use crate::screens::viewer::annotate::glyph::Mark;

/// The accent of the office tools.
pub const SKY: Color = Color::rgb(0.039, 0.518, 1.0);

/// A page is this much taller than wide (US Letter).
const PAGE_RATIO: f32 = 1.294;
/// Space between pages.
const GAP: f32 = 10.0;
/// The desk left and right of a page.
const SIDE: f32 = 8.0;
/// How long the page indicator stays after the pages move, in seconds.
const INDICATOR: f64 = 1.5;
/// The format panels' width.
const PANEL_W: f32 = 210.0;

/// What the screen reaches the engine with.
pub struct Cx<'a> {
    pub be: &'a mut dyn Backend,
    pub id: DocId,
    pub info: &'a DocInfo,
}

#[derive(Default)]
pub struct State {
    pub editing: bool,
    /// A plain text file: one flowing sheet, no pages and no styles.
    pub plain: bool,
    /// The paragraph that is a text box now, and where it is in the engine.
    pub(super) open: Option<usize>,
    open_src: Option<(u32, u32)>,
    /// Its text when it opened (or was last sent), to see whether it changed.
    started: String,
    /// Frames since the box opened: it takes the keyboard in the first.
    focus_frames: u32,
    /// The page nearest the middle of the view, from 0.
    pub page: usize,
    pub pages: usize,
    /// Something was changed since Edit began: Done saves it.
    changed: bool,
    /// The engine's answer about the open paragraph's format, on its way.
    asked: Option<Ticket>,
    /// The version of the paragraphs last seen, to follow the open one.
    seen: u32,
    /// Where a page was long pressed while reading: the screen opens its menu there.
    pub held: Option<Vec2>,
    /// The word to select in the box that a long press has just opened.
    pick: Option<(usize, usize)>,
    /// The scroll offset last frame, and when the pages last moved.
    off: f32,
    moved_at: f64,
    /// Where the format bar (and its open panel) is: a press there is not the page's.
    bar_zone: Option<Rect>,
    /// The pictures of the document: asked for, and uploaded.
    shots: std::collections::HashMap<TileKey, ImageId>,
    shot_gen: u64,
}

impl State {
    /// How far the pages are scrolled, in points (the tab keeps it).
    pub fn offset(&self) -> f32 {
        self.off
    }
    /// The open paragraph holds typing not yet sent: Undo can take it back.
    pub fn typed(&self, doc: &Words) -> bool {
        self.open.and_then(|i| doc.paras.get(i)).is_some_and(|p| p.text != self.started)
    }

    /// Lets the pictures go (the document changed or the screen closed).
    pub fn clear(&mut self, ctx: &mut Context) {
        for (_, i) in self.shots.drain() {
            ctx.remove_image(i);
        }
        self.held = None;
    }
}

/// The word around byte `at` of `s` (an empty range between words).
fn word_around(s: &str, at: usize) -> (usize, usize) {
    let mut at = at.min(s.len());
    while !s.is_char_boundary(at) {
        at -= 1;
    }
    let is = |c: char| c.is_alphanumeric() || c == '\'' || c == '\u{2019}';
    (s[..at].trim_end_matches(is).len(), s.len() - s[at..].trim_start_matches(is).len())
}

/// What the format bar, its panels and the top bar can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Key2 {
    Undo,
    Redo,
    Bold,
    Italic,
    Underline,
    Bullets,
    Numbering,
    Left,
    Center,
    Right,
    Heading,
    Body,
}

/// The paper and its ink, for light and dark.
pub fn paper(dark: bool) -> (Color, Color) {
    if dark {
        (Color::rgb(0.118, 0.118, 0.133), Color::rgb(0.91, 0.91, 0.925))
    } else {
        (Color::WHITE, Color::rgb(0.106, 0.106, 0.122))
    }
}

/// The text style of a paragraph at `scale` (1 is 15 points of body).
fn style_of(p: &Para, scale: f32) -> TextStyle {
    match p.look.style {
        ParaStyle::Heading => Face::Serif.at(22.0 * scale),
        _ => {
            let s = Face::Jakarta(if p.look.bold { 700 } else { 400 }).at(15.0 * scale);
            if p.look.italic { s.italic() } else { s }
        }
    }
}

fn align_of(a: Align) -> TextAlign {
    match a {
        Align::Left => TextAlign::Left,
        Align::Center => TextAlign::Center,
        Align::Right => TextAlign::Right,
    }
}

/// How far a list paragraph is pushed in.
fn indent(p: &Para, scale: f32) -> f32 {
    match p.look.style {
        ParaStyle::Bullet | ParaStyle::Numbered => 22.0 * scale,
        _ => 0.0,
    }
}

/// Where a paragraph sits: its page and top in the page's content, its height.
#[derive(Clone, Copy)]
struct Placed {
    page: usize,
    y: f32,
    h: f32,
    /// A cell of a table that another paragraph draws.
    hide: bool,
}

/// Font of a table cell.
fn cell_style(p: &Para, scale: f32, header: bool) -> TextStyle {
    let s = Face::Jakarta(if p.look.bold || header { 700 } else { 400 }).at(13.0 * scale);
    if p.look.italic { s.italic() } else { s }
}

const CELL_PAD: f32 = 6.0;

/// The heights of the rows of table `t` at width `w`, from its cells' text.
fn table_rows(ui: &mut Ui, paras: &[Para], ti: usize, t: &Table, w: f32, scale: f32) -> Vec<f32> {
    let mut rows = vec![0.0_f32; t.rows.max(1)];
    let mut cells: std::collections::HashMap<(usize, usize), f32> = Default::default();
    for p in paras {
        let Some(c) = p.cell.filter(|c| c.table == ti) else { continue };
        let cw = (t.cols.get(c.col).copied().unwrap_or(0.2) * w - CELL_PAD * 2.0 * scale).max(20.0);
        let l = ui.layout_text(
            if p.text.is_empty() { " " } else { &p.text },
            &cell_style(p, scale, t.header && c.row == 0).wrap(cw),
        );
        *cells.entry((c.row, c.col)).or_default() += l.size.y;
    }
    for ((r, _), h) in cells {
        if let Some(row) = rows.get_mut(r) {
            *row = row.max(h + CELL_PAD * 2.0 * scale);
        }
    }
    for r in &mut rows {
        *r = r.max(24.0 * scale);
    }
    rows
}

/// A picture's size on the page: its width in points scaled like the text, never wider than the paper.
fn picture_size(r: crate::backend::PtRect, content: f32, scale: f32) -> Vec2 {
    let (w, h) = ((r.x1 - r.x0).max(1.0), (r.y1 - r.y0).max(1.0));
    let width = (w * scale * 0.8).min(content);
    vec2(width, width * h / w)
}

/// Lays the paragraphs out on pages of `content` size.
fn paginate(ui: &mut Ui, doc: &Words, content: Vec2, scale: f32) -> (Vec<Placed>, usize) {
    let paras = &doc.paras[..];
    let mut out = Vec::with_capacity(paras.len());
    let (mut page, mut y) = (0, 0.0_f32);
    for p in paras {
        if let Some(c) = p.cell {
            let h = if c.first {
                doc.tables.get(c.table).map_or(0.0, |t| table_rows(ui, paras, c.table, t, content.x, scale).iter().sum())
            } else {
                0.0
            };
            if !c.first {
                out.push(Placed { page, y, h: 0.0, hide: true });
                continue;
            }
            if y > 0.0 && y + h > content.y {
                page += 1;
                y = 0.0;
            }
            out.push(Placed { page, y, h, hide: false });
            y += h + 10.0 * scale;
            continue;
        }
        if let Some(r) = p.picture {
            let h = picture_size(r, content.x, scale).y.min(content.y);
            if y > 0.0 && y + h > content.y {
                page += 1;
                y = 0.0;
            }
            out.push(Placed { page, y, h, hide: false });
            y += h + 10.0 * scale;
            continue;
        }
        let ind = indent(p, scale);
        let l = ui.layout_text(
            if p.text.is_empty() { " " } else { &p.text },
            &style_of(p, scale).wrap(content.x - ind).align(align_of(p.look.align)),
        );
        let gap = if p.look.style == ParaStyle::Heading { 10.0 * scale } else { 7.0 * scale };
        let top_gap = if p.look.style == ParaStyle::Heading && y > 0.0 { 8.0 * scale } else { 0.0 };
        if y > 0.0 && y + top_gap + l.size.y > content.y {
            page += 1;
            y = 0.0;
        }
        let at = y + if y > 0.0 { top_gap } else { 0.0 };
        out.push(Placed { page, y: at, h: l.size.y, hide: false });
        y = at + l.size.y + gap;
    }
    (out, page + 1)
}

/// The number of a numbered paragraph: its place in the run of them.
fn number_of(paras: &[Para], i: usize) -> usize {
    let mut n = 1;
    let mut k = i;
    while k > 0 && paras[k - 1].look.style == ParaStyle::Numbered {
        n += 1;
        k -= 1;
    }
    n
}

/// Draws the pages in a scroll area filling `area`, with `top` and `bottom`
/// left clear for the bars. Returns nothing; the state keeps the page shown.
pub fn show(
    st: &mut State,
    ctx: &mut Context,
    area: Rect,
    top: f32,
    bottom: f32,
    doc: &mut Words,
    cx: &mut Cx,
) {
    let keep = st.open.and_then(|i| doc.paras.get(i)).map(|p| (p.src, p.text.clone()));
    doc.pump(cx.be, cx.id, cx.info, keep.as_ref().map(|(s, t)| (*s, t.as_str())));
    if doc.version != st.seen {
        st.seen = doc.version;
        if let Some(src) = st.open_src {
            st.open = doc.index_of(src);
        }
    }
    poll_state(st, doc, cx);
    // A plain file has one style: a long first line is not a heading.
    if st.plain {
        for p in &mut doc.paras {
            p.look = Default::default();
        }
    }
    if doc.loading || st.asked.is_some() {
        ctx.request_repaint();
    }
    let (paper_c, ink) = paper(ctx.theme.dark);
    let plain = st.plain;
    // A plain file is the screen itself, as Files shows it.
    let gutter = if plain { 0.0 } else { SIDE };
    let page_w = if plain { area.width() } else { (area.width() - SIDE * 2.0).clamp(240.0, 840.0) };
    let ratio = cx.info.page(0).map_or(PAGE_RATIO, |p| (p.height / p.width.max(1.0)).clamp(1.0, 1.8));
    let page_h = page_w * ratio;
    // Text grows with the page, but slower: a page of 840 points is read at
    // about 20 points of body text, not 33.
    let scale = if plain { 1.06 } else { (page_w / 376.0).powf(0.45).clamp(0.85, 1.3) };
    // Plain text keeps to a readable column on a wide window.
    let margin = if plain { ((page_w - 700.0) * 0.5).max(20.0) } else { page_w * 0.09 };
    let top_margin = if plain { 6.0 } else { margin };
    // A plain file never breaks into pages.
    let height = if plain { 1.0e9 } else { page_h - margin * 2.0 };
    let content = vec2(page_w - margin * 2.0, height);
    let mut tapped: Option<usize> = None;
    let mut long: Option<(usize, (usize, usize))> = None;
    let mut held: Option<Vec2> = None;
    let picked = st.pick;
    let mut offset = Vec2::ZERO;
    let mut pages_n = 1;
    let editing = st.editing;
    let open = st.open;
    // The paragraphs that can be typed in are outlined, as Edit Text does.
    let outline = ctx.animate_bool(Id::new("office outlines"), editing, Tuning::new(0.3, 1.0));
    let mut text_now = open.and_then(|i| doc.paras.get(i)).map(|p| p.text.clone());
    let focus = st.focus_frames < 3;
    // A press on the format bar must not take the keyboard from the paragraph.
    let dock_zone = st.bar_zone.filter(|_| editing).unwrap_or(Rect::NOTHING);
    if let Some(i) = open {
        crate::kit::field::keep_focus(ctx, Id::new(("office word field", i)), dock_zone);
    }
    let shots = receive_shots(st, ctx, cx);
    let mut wanted: Vec<(u32, crate::backend::PtRect, f32)> = Vec::new();
    region(ctx, "office word", area, |ui| {
        ScrollArea::new()
            .id("office word scroll")
            // The shell's band softens the top edge.
            .fade(0.0, 30.0)
            .hide_bars()
            .insets(top, bottom)
            .content_width(page_w + gutter * 2.0)
            .show(ui, |ui| {
                let (placed, pages) = paginate(ui, doc, content, scale);
                pages_n = pages;
                let page_h = if plain {
                    placed.iter().map(|p| p.y + p.h).fold(0.0, f32::max) + top_margin * 2.0
                } else {
                    page_h
                };
                for pg in 0..pages {
                    // The page in the middle of its row, not against the left edge.
                    let row = ui.allocate(vec2(page_w + gutter * 2.0, page_h));
                    let rect = Rect::from_center_size(row.center(), vec2(page_w, page_h));
                    // A page far out of view is not painted, but for the one typed in.
                    let typing = open.and_then(|i| placed.get(i)).is_some_and(|at| at.page == pg)
                        || open.and_then(|i| doc.paras.get(i)).and_then(|p| p.cell).is_some_and(|c| {
                            placed.iter().zip(&doc.paras).any(|(at, p)| at.page == pg && p.cell.is_some_and(|d| d.table == c.table))
                        });
                    if !typing && !rect.expand(40.0).intersects(&ui.clip) {
                        ui.space(GAP);
                        continue;
                    }
                    if !editing {
                        // A long press on the page opens its menu under the finger.
                        let r = ui.interact(ui.make_id(("page", pg)), rect, Sense::Click);
                        if ui.ctx.claim_after_long_press(&r)
                            && let Some(p) = r.pointer
                        {
                            ui.ctx.haptic(Feel::Bloom);
                            held = Some(p);
                        }
                    }
                    if !plain {
                        let mut p = ui.painter();
                        p.shadow(rect.translate(vec2(0.0, 2.0)), 2.0, 8.0, Color::black(0.10));
                        p.fill(rect, 2.0, paper_c);
                    }
                    for (i, (para, at)) in doc.paras.iter().zip(&placed).enumerate() {
                        if at.page != pg || at.hide {
                            continue;
                        }
                        if let Some(c) = para.cell {
                            if let Some(t) = doc.tables.get(c.table) {
                                let rows = table_rows(ui, &doc.paras, c.table, t, content.x, scale);
                                let origin = rect.min + vec2(margin, top_margin + at.y);
                                let cells = paint_table(ui, &doc.paras, c.table, t, &rows, origin, content.x, scale, ink, open);
                                if !editing {
                                    continue;
                                }
                                for (k, cell) in cells {
                                    let r = ui.interact(ui.make_id(("para", k)), cell, Sense::Click);
                                    let on_dock = ui.ctx.input.pointer.is_some_and(|p| dock_zone.contains(p));
                                    if open != Some(k) && !on_dock {
                                        if ui.ctx.claim_after_long_press(&r)
                                            && let Some(at) = r.pointer
                                        {
                                            let q = &doc.paras[k];
                                            let style = cell_style(q, scale, t.header && c.row == 0).wrap(cell.width());
                                            let l = ui.layout_text(&q.text, &style);
                                            long = Some((k, word_around(&q.text, l.hit(at - cell.min))));
                                        } else if r.clicked {
                                            tapped = Some(k);
                                        }
                                    }
                                    if open == Some(k) {
                                        let q = &doc.paras[k];
                                        let style = cell_style(q, scale, t.header && q.cell.is_some_and(|c| c.row == 0));
                                        let text = text_now.take().unwrap_or_default();
                                        text_now = Some(text_box(ui, k, cell, text, style, ink, paper_c, focus, picked));
                                    }
                                }
                            }
                            continue;
                        }
                        if let Some(r) = para.picture {
                            let size = picture_size(r, content.x, scale).min(content);
                            let origin = rect.min + vec2(margin + (content.x - size.x) * 0.5, top_margin + at.y);
                            let to = Rect::from_min_size(origin, vec2(size.x, at.h.min(size.y)));
                            paint_picture(ui, st_shots(&shots, cx.info.generation, para.src.0, r, size.x), to, ink);
                            wanted.push((para.src.0, r, size.x));
                            continue;
                        }
                        let ind = indent(para, scale);
                        let origin = rect.min + vec2(margin, top_margin + at.y);
                        let box_rect = Rect::from_min_size(origin, vec2(content.x, at.h));
                        if outline > 0.01 && open != Some(i) {
                            let line = SKY.fade(0.3 * outline);
                            ui.painter().stroke(box_rect.expand(3.0), 3.0, 1.0, line);
                        }
                        if editing {
                            let r = ui.interact(ui.make_id(("para", i)), box_rect, Sense::Click);
                            // The dock floats over the page: a tap on it is the dock's.
                            let on_dock = ui.ctx.input.pointer.is_some_and(|p| dock_zone.contains(p));
                            if open != Some(i) && !on_dock {
                                if ui.ctx.claim_after_long_press(&r)
                                    && let Some(at) = r.pointer
                                {
                                    let ind = indent(para, scale);
                                    let style = style_of(para, scale).wrap(content.x - ind).align(align_of(para.look.align));
                                    let l = ui.layout_text(&para.text, &style);
                                    let n = l.hit(at - origin - vec2(ind, 0.0));
                                    long = Some((i, word_around(&para.text, n)));
                                } else if r.clicked {
                                    tapped = Some(i);
                                }
                            }
                        }
                        if open == Some(i) {
                            let edit = Rect::from_min_size(origin + vec2(ind, 0.0), vec2(content.x - ind, at.h));
                            let text = text_now.take().unwrap_or_default();
                            text_now = Some(text_box(ui, i, edit, text, style_of(para, scale), ink, paper_c, focus, picked));
                        } else {
                            paint_para(ui, para, &doc.paras, i, origin, content.x, scale, ink);
                        }
                    }
                    ui.space(GAP);
                }
            });
        offset = scroll_offset(ui, "office word scroll");
    });
    request_shots(st, ctx, cx, &wanted);
    if (offset.y - st.off).abs() > 0.5 {
        st.off = offset.y;
        st.moved_at = ctx.time;
    }
    // The page in the middle of the view.
    let mid = offset.y + area.height() * 0.5 - top;
    st.page = ((mid / (page_h + GAP)).floor().max(0.0) as usize).min(pages_n - 1);
    st.pages = pages_n;
    if let (Some(i), Some(t)) = (open, text_now)
        && let Some(p) = doc.paras.get_mut(i)
    {
        p.text = t;
    }
    if st.open.is_some() {
        st.focus_frames = st.focus_frames.saturating_add(1);
    }
    st.held = held;
    // The selection of a long press has been put in the box.
    if picked.is_some() && st.focus_frames >= 3 {
        st.pick = None;
    }
    if let Some(i) = tapped {
        open_paragraph(st, doc, cx, i);
    }
    if let Some((i, range)) = long {
        open_paragraph(st, doc, cx, i);
        st.pick = Some(range);
        ctx.haptic(Feel::Bloom);
        ctx.request_repaint();
    }
}

/// The text box: paper, a 2 point Sky edge, the field. `pick` is a word to
/// select in it as it opens; else the caret goes to the end. Returns the text.
#[allow(clippy::too_many_arguments)]
fn text_box(
    ui: &mut Ui,
    i: usize,
    at: Rect,
    mut text: String,
    style: TextStyle,
    ink: Color,
    paper: Color,
    focus: bool,
    pick: Option<(usize, usize)>,
) -> String {
    let edit = at.expand(3.0);
    ui.painter().fill(edit, 3.0, paper);
    ui.painter().stroke(edit, 3.0, 2.0, SKY);
    let id = Id::new(("office word field", i));
    if focus && let Some((a, b)) = pick {
        crate::kit::field::set_selection(ui.ctx, id, a, b);
    }
    ui.in_rect(("para box", i), edit.shrink(3.0), |ui| {
        Field::new(id, &mut text)
            .style(style)
            .ink(ink)
            .caret_color(SKY)
            .newline()
            .width(at.width())
            .focus(focus)
            .caret_at_end(pick.is_none())
            .show(ui);
    });
    text
}

/// One paragraph of paper, with its bullet or number and its underline.
#[allow(clippy::too_many_arguments)]
fn paint_para(
    ui: &mut Ui,
    p: &Para,
    all: &[Para],
    i: usize,
    origin: Vec2,
    width: f32,
    scale: f32,
    ink: Color,
) {
    let ind = indent(p, scale);
    let style = style_of(p, scale).wrap(width - ind).align(align_of(p.look.align));
    let l = ui.layout_text(if p.text.is_empty() { " " } else { &p.text }, &style);
    let at = origin + vec2(ind, 0.0);
    ui.painter().text(at, &l, ink);
    match p.look.style {
        ParaStyle::Bullet => {
            let c = vec2(origin.x + 7.0 * scale, origin.y + 8.0 * scale + 1.0);
            ui.painter().fill(Rect::from_center_size(c, Vec2::splat(5.0 * scale)), Corner::Capsule, ink);
        }
        ParaStyle::Numbered => {
            let n = ui.layout_text(&format!("{}.", number_of(all, i)), &Face::Jakarta(500).at(15.0 * scale));
            ui.painter().text(origin, &n, ink);
        }
        _ => {}
    }
    if p.look.underline && !p.text.is_empty() {
        // A line under each line of the paragraph.
        let (x_end, y_top, h) = l.caret(p.text.len());
        let line_h = h.max(1.0);
        let lines = ((l.size.y / line_h).round() as usize).max(1);
        for k in 0..lines {
            let y = at.y + y_top - (lines - 1 - k) as f32 * line_h + h - 1.0;
            let x1 = if k + 1 == lines { at.x + x_end } else { at.x + l.size.x };
            ui.painter().line(vec2(at.x, y), vec2(x1, y), 1.0, ink);
        }
    }
}

/// Opens paragraph `i` as the text box, putting the one that was open away.
fn open_paragraph(st: &mut State, doc: &mut Words, cx: &mut Cx, i: usize) {
    commit(st, doc, cx);
    let Some(p) = doc.paras.get(i) else { return };
    st.pick = None;
    st.open = Some(i);
    st.open_src = Some(p.src);
    st.started = p.text.clone();
    st.focus_frames = 0;
    select(st, doc, cx, i, true);
}

/// Puts the caret in paragraph `i` of the engine and asks how it is formatted.
fn select(st: &mut State, doc: &Words, cx: &mut Cx, i: usize, ask: bool) {
    let Some(p) = doc.paras.get(i) else { return };
    let (x, y) = (p.rect.x0 + 2.0, p.rect.y0 + ((p.rect.y1 - p.rect.y0) * 0.5).min(6.0));
    let at = serde_json::json!({ "page": p.src.0, "x": x, "y": y }).to_string();
    cx.be.word_command(cx.id, "caret.set", &at);
    cx.be.word_command(cx.id, "select.paragraph", "{}");
    if ask {
        st.asked = Some(cx.be.word_command(cx.id, "format.state", "{}"));
    }
}

/// Takes the engine's answer about the open paragraph's format.
fn poll_state(st: &mut State, doc: &mut Words, cx: &mut Cx) {
    let Some(t) = st.asked else { return };
    let Some(done) = cx.be.take_done(t) else { return };
    st.asked = None;
    let (Some(i), Ok(json)) = (st.open, done) else { return };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&json) else { return };
    let on = |k: &str| match v.get(k) {
        None | Some(serde_json::Value::Null) | Some(serde_json::Value::Bool(false)) => false,
        Some(serde_json::Value::String(s)) => s != "none",
        Some(_) => true,
    };
    if v.get("bold").is_some() || v.get("italic").is_some() {
        doc.set_look(i, |l| {
            l.bold = on("bold");
            l.italic = on("italic");
            l.underline = on("underline");
        });
    }
}

/// Sends the open paragraph's text to the engine when it changed.
fn flush(st: &mut State, doc: &mut Words, cx: &mut Cx) {
    let Some(p) = st.open.and_then(|i| doc.paras.get(i)) else { return };
    if p.text != st.started {
        cx.be.set_paragraph_text(cx.id, p.src.0, p.src.1, &p.text);
        st.started = p.text.clone();
        st.changed = true;
        let (src, look) = (p.src, p.look);
        doc.step(src, look, look);
    }
}

/// Puts the open paragraph away.
fn commit(st: &mut State, doc: &mut Words, cx: &mut Cx) {
    flush(st, doc, cx);
    st.open = None;
    st.open_src = None;
}

/// Starts editing.
pub fn start(st: &mut State, ctx: &mut Context) {
    st.editing = true;
    st.changed = false;
    ctx.haptic(Feel::Tap);
}

/// Sends what is being typed to the engine, without saving; true when the
/// document was changed since Edit began.
pub fn hold(st: &mut State, doc: &mut Words, cx: &mut Cx) -> bool {
    if st.editing {
        commit(st, doc, cx);
    }
    st.editing && st.changed
}

/// Leaves editing; gives the save when something changed.
pub fn finish(st: &mut State, doc: &mut Words, cx: &mut Cx) -> Option<Ticket> {
    commit(st, doc, cx);
    st.editing = false;
    doc.forget_steps();
    std::mem::take(&mut st.changed).then(|| cx.be.save(cx.id))
}

/// The engine's name for a key of the dock.
fn command(key: Key2) -> (&'static str, &'static str) {
    match key {
        Key2::Bold => ("format.bold", "{}"),
        Key2::Italic => ("format.italic", "{}"),
        Key2::Underline => ("format.underline", "{}"),
        Key2::Bullets => ("para.bullets", "{}"),
        Key2::Numbering => ("para.numbering", "{}"),
        Key2::Left => ("para.alignLeft", "{}"),
        Key2::Center => ("para.alignCenter", "{}"),
        Key2::Right => ("para.alignRight", "{}"),
        Key2::Heading => ("para.style", r#"{"style":"Heading1"}"#),
        Key2::Body => ("para.normal", "{}"),
        Key2::Undo => ("edit.undo", "{}"),
        Key2::Redo => ("edit.redo", "{}"),
    }
}

/// "2 of 4" under the top bar while the pages move, as Preview's.
pub fn indicator(st: &State, ctx: &mut Context, m: &Metrics) {
    let on = st.pages >= 2 && !st.editing && st.moved_at > 0.0 && ctx.time - st.moved_at < INDICATOR;
    if on {
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(INDICATOR - (ctx.time - st.moved_at) + 0.01));
    }
    let fade = if on { Tuning::new(0.15, 1.0) } else { Tuning::new(0.3, 1.0) };
    let alpha = ctx.animate_bool(Id::new("office indicator"), on, fade);
    shell::page_indicator(ctx, m, alpha, st.page, st.pages);
}

/// Undo or Redo, from the top bar.
pub fn history(st: &mut State, doc: &mut Words, cx: &mut Cx, redo: bool) {
    apply(st, doc, cx, if redo { Key2::Redo } else { Key2::Undo });
}

/// Applies a key of the dock.
fn apply(st: &mut State, doc: &mut Words, cx: &mut Cx, key: Key2) {
    match key {
        Key2::Undo | Key2::Redo => {
            // The open paragraph is put away first, so its typing is a step.
            commit(st, doc, cx);
            if key == Key2::Undo {
                cx.be.undo(cx.id);
                doc.undo_look();
            } else {
                cx.be.redo(cx.id);
                doc.redo_look();
            }
            st.changed = true;
        }
        k => {
            let Some(i) = st.open else { return };
            flush(st, doc, cx);
            select(st, doc, cx, i, false);
            let (name, params) = command(k);
            cx.be.word_command(cx.id, name, params);
            st.changed = true;
            let before = doc.paras[i].look;
            doc.set_look(i, |l| match k {
                Key2::Bold => l.bold = !l.bold,
                Key2::Italic => l.italic = !l.italic,
                Key2::Underline => l.underline = !l.underline,
                Key2::Bullets => {
                    l.style = if l.style == ParaStyle::Bullet { ParaStyle::Body } else { ParaStyle::Bullet }
                }
                Key2::Numbering => {
                    l.style =
                        if l.style == ParaStyle::Numbered { ParaStyle::Body } else { ParaStyle::Numbered }
                }
                Key2::Left => l.align = Align::Left,
                Key2::Center => l.align = Align::Center,
                Key2::Right => l.align = Align::Right,
                Key2::Heading => l.style = ParaStyle::Heading,
                Key2::Body => l.style = ParaStyle::Body,
                Key2::Undo | Key2::Redo => {}
            });
            let (src, after) = (doc.paras[i].src, doc.paras[i].look);
            doc.step(src, before, after);
        }
    }
}

/// Whether a key is lit for the open paragraph.
fn lit(st: &State, doc: &Words, key: Key2) -> bool {
    let Some(p) = st.open.and_then(|i| doc.paras.get(i)) else { return false };
    match key {
        Key2::Bold => p.look.bold,
        Key2::Italic => p.look.italic,
        Key2::Underline => p.look.underline,
        Key2::Bullets => p.look.style == ParaStyle::Bullet,
        Key2::Numbering => p.look.style == ParaStyle::Numbered,
        Key2::Left => p.look.align == Align::Left,
        Key2::Center => p.look.align == Align::Center,
        Key2::Right => p.look.align == Align::Right,
        Key2::Heading => p.look.style == ParaStyle::Heading,
        Key2::Body => p.look.style == ParaStyle::Body,
        Key2::Undo | Key2::Redo => false,
    }
}

/// A row of a format panel, checked when it is how the paragraph looks.
fn choice(ui: &mut Ui, pressed: &mut Option<Key2>, st: &State, doc: &Words, label: &str, key: Key2) -> bool {
    let art = if lit(st, doc, key) { Art::from(Icon::Check) } else { Art::None };
    let hit = Row::new(label, art).show(ui);
    if hit {
        *pressed = Some(key);
    }
    hit
}

/// The format bar over the keyboard while a paragraph is open: bold, italic,
/// underline, then the style, alignment and list panels, each growing out of
/// its button. `shown` is how far Edit mode has the screen. Returns `true`
/// when Escape asks to leave the mode.
pub fn format_bar(
    st: &mut State,
    ctx: &mut Context,
    area: Rect,
    m: &Metrics,
    shown: f32,
    doc: &mut Words,
    cx: &mut Cx,
) -> bool {
    // A plain file holds no styles: Done, Undo and Redo are all it takes.
    let picked = st.editing && st.open.is_some() && !st.plain;
    let t = ctx.animate_bool(Id::new("office format"), picked, Tuning::new(0.3, 0.9));
    let style_id = Id::new("office style panel");
    let align_id = Id::new("office align panel");
    let list_id = Id::new("office list panel");
    let panels = [style_id, align_id, list_id];
    if !picked {
        for p in panels {
            ctx.set_popup(p, false);
        }
    }
    let mut pressed: Option<Key2> = None;
    let mut zone = None;
    if t * shown > 0.002 {
        let align = st.open.and_then(|i| doc.paras.get(i)).map_or(0, |p| match p.look.align {
            Align::Left => 0,
            Align::Center => 1,
            Align::Right => 2,
        });
        let items = [
            BarItem::Tool {
                face: BarFace::Letter { text: "B", bold: true, italic: false },
                label: crate::i18n::tr("word_bold"),
                on: lit(st, doc, Key2::Bold),
            },
            BarItem::Tool {
                face: BarFace::Letter { text: "I", bold: false, italic: true },
                label: crate::i18n::tr("word_italic"),
                on: lit(st, doc, Key2::Italic),
            },
            BarItem::Tool {
                face: BarFace::Mark(Mark::Underline),
                label: crate::i18n::tr("edit_underline"),
                on: lit(st, doc, Key2::Underline),
            },
            BarItem::Divider,
            BarItem::Prop {
                face: BarFace::Letter { text: "Aa", bold: false, italic: false },
                label: "Paragraph style",
                popup: Some(style_id),
            },
            BarItem::Prop { face: BarFace::Align(align), label: "Align text", popup: Some(align_id) },
            BarItem::Prop {
                face: BarFace::Letter { text: "1.", bold: false, italic: false },
                label: "List",
                popup: Some(list_id),
            },
        ];
        // On the bottom groups' row, riding over the keyboard.
        let base = (m.bottom + bar::BAR_GAP).min(ctx.usable_area().max.y);
        let foot = Rect { min: area.min, max: vec2(area.max.x, base) };
        let out = bar::sub_bar_sized(ctx, foot, Id::new("office format bar"), &items, t * shown, shell::GROUP_H);
        zone = Some(out.rect.expand(6.0));
        match out.tapped {
            Some(0) => pressed = Some(Key2::Bold),
            Some(1) => pressed = Some(Key2::Italic),
            Some(2) => pressed = Some(Key2::Underline),
            Some(i @ 4..=6) => {
                let id = panels[i - 4];
                let open = ctx.popup_open(id);
                for p in panels {
                    ctx.set_popup(p, false);
                }
                ctx.set_popup(id, !open);
            }
            _ => {}
        }
        // The panels open from a strip just above the bar, never over it.
        let strip = Rect::from_min_size(
            vec2(out.rect.center().x - PANEL_W * 0.5, out.rect.min.y - 44.0),
            vec2(PANEL_W, 40.0),
        );
        let home = |i: usize| bar::disc(out.rects.get(i).copied().unwrap_or(out.rect));
        let mut close = None;
        popup_from(ctx, style_id, strip, home(4), PANEL_W, |ui| {
            let a = choice(ui, &mut pressed, st, doc, crate::i18n::tr("word_heading"), Key2::Heading);
            let b = choice(ui, &mut pressed, st, doc, crate::i18n::tr("word_body_text"), Key2::Body);
            if a || b {
                close = Some(style_id);
            }
        });
        popup_from(ctx, align_id, strip, home(5), PANEL_W, |ui| {
            let a = choice(ui, &mut pressed, st, doc, crate::i18n::tr("word_align_left"), Key2::Left);
            let b = choice(ui, &mut pressed, st, doc, crate::i18n::tr("word_align_center"), Key2::Center);
            let c = choice(ui, &mut pressed, st, doc, crate::i18n::tr("word_align_right"), Key2::Right);
            if a || b || c {
                close = Some(align_id);
            }
        });
        popup_from(ctx, list_id, strip, home(6), PANEL_W, |ui| {
            let a = choice(ui, &mut pressed, st, doc, crate::i18n::tr("word_bullets"), Key2::Bullets);
            let b = choice(ui, &mut pressed, st, doc, crate::i18n::tr("word_numbering"), Key2::Numbering);
            if a || b {
                close = Some(list_id);
            }
        });
        if let Some(id) = close {
            ctx.set_popup(id, false);
        }
        // The open panel is the bar's too: a press there keeps the keyboard.
        if panels.iter().any(|p| ctx.popup_open(*p)) {
            zone = zone.map(|r| r.union(Rect { min: strip.min - vec2(16.0, 130.0), max: strip.max + vec2(16.0, 0.0) }));
        }
    }
    st.bar_zone = zone;
    if let Some(k) = pressed {
        apply(st, doc, cx, k);
    }
    // After the panels: an open one takes Escape before the mode does.
    st.editing && ctx.input.take_key(Key::Escape)
}

/// The key a picture of page `page` is asked under, at `width` points on the screen.
fn shot_key(ppp: f32, generation: u64, page: u32, r: crate::backend::PtRect, width: f32) -> TileKey {
    let s = (((width * ppp) / (r.x1 - r.x0).max(1.0)) * 4.0).ceil() / 4.0;
    let s = s.clamp(0.5, 4.0);
    TileKey {
        page,
        scale: Scale::new(s),
        rect: Some(PxRect {
            x: (r.x0 * s).floor().max(0.0) as u32,
            y: (r.y0 * s).floor().max(0.0) as u32,
            width: ((r.x1 - r.x0) * s).ceil().max(1.0) as u32,
            height: ((r.y1 - r.y0) * s).ceil().max(1.0) as u32,
        }),
        generation,
    }
}

/// The pictures that came, uploaded; the ones in hand by key.
fn receive_shots(st: &mut State, ctx: &mut Context, cx: &mut Cx) -> std::collections::HashMap<TileKey, ImageId> {
    if st.shot_gen != cx.info.generation {
        for (_, i) in st.shots.drain() {
            ctx.remove_image(i);
        }
        st.shot_gen = cx.info.generation;
    }
    for (key, image) in cx.be.take_tiles(cx.id) {
        let Ok(image) = image else { continue };
        if key.generation != st.shot_gen || image.width == 0 || image.height == 0 {
            continue;
        }
        let id = ctx.add_dynamic_image(image.width, image.height, image.rgba);
        if let Some(old) = st.shots.insert(key, id) {
            ctx.remove_image(old);
        }
        ctx.request_repaint();
    }
    st.shots.clone()
}

fn st_shots(
    shots: &std::collections::HashMap<TileKey, ImageId>,
    generation: u64,
    page: u32,
    r: crate::backend::PtRect,
    width: f32,
) -> Option<ImageId> {
    // Any scale of the same box will do while a sharper one comes.
    shots
        .iter()
        .filter(|(k, _)| k.page == page && k.generation == generation)
        .filter(|(k, _)| {
            let s = k.scale.get();
            k.rect.is_some_and(|q| q.x == (r.x0 * s).floor().max(0.0) as u32 && q.y == (r.y0 * s).floor().max(0.0) as u32)
        })
        .max_by_key(|(k, _)| k.scale)
        .map(|(_, i)| *i)
        .filter(|_| width > 0.0)
}

/// Asks for the pictures on screen that are not in hand at the scale they need.
fn request_shots(st: &State, ctx: &Context, cx: &mut Cx, wanted: &[(u32, crate::backend::PtRect, f32)]) {
    let keys: Vec<TileKey> = wanted
        .iter()
        .map(|(p, r, w)| shot_key(ctx.pixels_per_point, cx.info.generation, *p, *r, *w))
        .filter(|k| !st.shots.contains_key(k))
        .collect();
    if !keys.is_empty() {
        cx.be.request_tiles(cx.id, &keys);
    }
}

/// A picture of the paper, or a quiet box while it comes.
fn paint_picture(ui: &mut Ui, image: Option<ImageId>, to: Rect, ink: Color) {
    match image {
        Some(i) => ui.painter().image(to, 2.0, i, rust_glass::rect(0.0, 0.0, 1.0, 1.0), Color::WHITE),
        None => ui.painter().fill(to, 2.0, ink.fade(0.06)),
    }
}

/// A table as a grid: the header row tinted and bold, cell text, thin lines.
#[allow(clippy::too_many_arguments)]
fn paint_table(
    ui: &mut Ui,
    paras: &[Para],
    ti: usize,
    t: &Table,
    rows: &[f32],
    origin: Vec2,
    width: f32,
    scale: f32,
    ink: Color,
    skip: Option<usize>,
) -> Vec<(usize, Rect)> {
    let total: f32 = rows.iter().sum();
    let line = ink.fade(0.35);
    if t.header
        && let Some(h) = rows.first()
    {
        let c = t.fill.map_or(ink.fade(0.08), |c| {
            Color::rgb(((c >> 16) & 255) as f32 / 255.0, ((c >> 8) & 255) as f32 / 255.0, (c & 255) as f32 / 255.0)
        });
        ui.painter().fill(Rect::from_min_size(origin, vec2(width, *h)), 0.0, c);
    }
    let mut y = origin.y;
    let mut ys = vec![y];
    for h in rows {
        y += h;
        ys.push(y);
    }
    let mut x = origin.x;
    let mut xs = vec![x];
    for c in &t.cols {
        x += c * width;
        xs.push(x);
    }
    for y in &ys {
        ui.painter().line(vec2(origin.x, *y), vec2(origin.x + width, *y), 1.0, line);
    }
    for x in &xs {
        ui.painter().line(vec2(*x, origin.y), vec2(*x, origin.y + total), 1.0, line);
    }
    let mut used: std::collections::HashMap<(usize, usize), f32> = Default::default();
    let mut cells = Vec::new();
    for (k, p) in paras.iter().enumerate() {
        let Some(c) = p.cell.filter(|c| c.table == ti) else { continue };
        if c.row >= rows.len() || c.col >= t.cols.len() {
            continue;
        }
        let pad = CELL_PAD * scale;
        let cw = (xs[c.col + 1] - xs[c.col] - pad * 2.0).max(20.0);
        let l = ui.layout_text(
            if p.text.is_empty() { " " } else { &p.text },
            &cell_style(p, scale, t.header && c.row == 0).wrap(cw).align(align_of(p.look.align)),
        );
        let dy = used.entry((c.row, c.col)).or_default();
        let at = vec2(xs[c.col] + pad, ys[c.row] + pad + *dy);
        if skip != Some(k) {
            ui.painter().text(at, &l, ink);
        }
        cells.push((k, Rect::from_min_size(at, vec2(cw, l.size.y))));
        *dy += l.size.y;
    }
    cells
}

#[cfg(test)]
mod tests {
    use super::word_around;

    #[test]
    fn a_long_press_picks_the_word_under_it() {
        let s = "it\u{2019}s a na\u{ef}ve plan";
        assert_eq!(&s[word_around(s, 1).0..word_around(s, 1).1], "it\u{2019}s");
        let (a, b) = word_around(s, s.find("ve").unwrap());
        assert_eq!(&s[a..b], "na\u{ef}ve");
        // Between words: nothing is selected; past the end: the last word.
        assert_eq!(&s[word_around(s, 999).0..], "plan");
    }
}
