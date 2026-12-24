//! The Word and text view: the document as pages of paper that scroll, each
//! paragraph laid out inside its page. Edit makes a paragraph a text box you
//! type in; the dock above the keyboard formats it (undo, redo, bold, italic,
//! underline, bullets, numbering, alignment, heading, body text) and Done puts
//! the changes in, to the engine, and saves them.

use rust_glass::input::Key;
use rust_glass::prelude::*;
use rust_glass::widgets::panel::Panel;
use rust_glass::widgets::scroll::scroll_offset;

use super::content::{Align, Para, ParaStyle, Words};
use crate::backend::{Backend, DocId, DocInfo, Ticket};
use crate::kit::field::Field;
use crate::kit::fonts::Face;
use crate::kit::line_icons::{self, Line};

/// The accent of the office tools.
pub const SKY: Color = Color::rgb(0.039, 0.518, 1.0);

/// A page is this much taller than wide (US Letter).
const PAGE_RATIO: f32 = 1.294;
/// Space between pages.
const GAP: f32 = 14.0;

/// What the screen reaches the engine with.
pub struct Cx<'a> {
    pub be: &'a mut dyn Backend,
    pub id: DocId,
    pub info: &'a DocInfo,
}

#[derive(Default)]
pub struct State {
    pub editing: bool,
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
}

/// What the format dock can do.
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

const KEYS: [(Key2, Line, &str); 12] = [
    (Key2::Undo, Line::Undo, "Undo"),
    (Key2::Redo, Line::Redo, "Redo"),
    (Key2::Bold, Line::Bold, "Bold"),
    (Key2::Italic, Line::Italic, "Italic"),
    (Key2::Underline, Line::Underline, "Underline"),
    (Key2::Bullets, Line::Bullets, "Bullets"),
    (Key2::Numbering, Line::Numbering, "Numbering"),
    (Key2::Left, Line::AlignLeft, "Align left"),
    (Key2::Center, Line::AlignCenter, "Centre"),
    (Key2::Right, Line::AlignRight, "Align right"),
    (Key2::Heading, Line::Heading, "Heading"),
    (Key2::Body, Line::Body, "Body text"),
];

/// The paper and its ink, for light and dark.
fn paper(dark: bool) -> (Color, Color) {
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
}

/// Lays the paragraphs out on pages of `content` size.
fn paginate(ui: &mut Ui, paras: &[Para], content: Vec2, scale: f32) -> (Vec<Placed>, usize) {
    let mut out = Vec::with_capacity(paras.len());
    let (mut page, mut y) = (0, 0.0_f32);
    for p in paras {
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
        out.push(Placed { page, y: at, h: l.size.y });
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
    if doc.loading || st.asked.is_some() {
        ctx.request_repaint();
    }
    let (paper_c, ink) = paper(ctx.theme.dark);
    let page_w = (area.width() - 24.0).clamp(240.0, 840.0);
    let ratio = cx.info.page(0).map_or(PAGE_RATIO, |p| (p.height / p.width.max(1.0)).clamp(1.0, 1.8));
    let page_h = page_w * ratio;
    // Text grows with the page, but slower: a page of 840 points is read at
    // about 20 points of body text, not 33.
    let scale = (page_w / 376.0).powf(0.45).clamp(0.85, 1.3);
    let margin = page_w * 0.09;
    let content = vec2(page_w - margin * 2.0, page_h - margin * 2.0);
    let mut tapped: Option<usize> = None;
    let mut offset = Vec2::ZERO;
    let mut pages_n = 1;
    let editing = st.editing;
    let open = st.open;
    let mut text_now = open.and_then(|i| doc.paras.get(i)).map(|p| p.text.clone());
    let focus = st.focus_frames < 3;
    // A press on the dock must not take the keyboard from the paragraph.
    if let Some(i) = open {
        let dock = Rect { min: vec2(area.min.x, area.max.y - 10.0 - 48.0), max: area.max }.expand(6.0);
        crate::kit::field::keep_focus(ctx, Id::new(("office word field", i)), dock);
    }
    let dock_zone = Rect { min: vec2(area.min.x, area.max.y - 10.0 - 48.0), max: area.max }.expand(6.0);
    region(ctx, "office word", area, |ui| {
        ScrollArea::new()
            .id("office word scroll")
            .fade(top.min(28.0), 30.0)
            .hide_bars()
            .insets(top, bottom)
            .content_width(page_w + 24.0)
            .show(ui, |ui| {
                let (placed, pages) = paginate(ui, &doc.paras, content, scale);
                pages_n = pages;
                for pg in 0..pages {
                    // The page in the middle of its row, not against the left edge.
                    let row = ui.allocate(vec2(page_w + 24.0, page_h));
                    let rect = Rect::from_center_size(row.center(), vec2(page_w, page_h));
                    {
                        let mut p = ui.painter();
                        p.shadow(rect.translate(vec2(0.0, 3.0)), 6.0, 12.0, Color::black(0.18));
                        p.fill(rect, 6.0, paper_c);
                    }
                    for (i, (para, at)) in doc.paras.iter().zip(&placed).enumerate() {
                        if at.page != pg {
                            continue;
                        }
                        let ind = indent(para, scale);
                        let origin = rect.min + vec2(margin, margin + at.y);
                        let box_rect = Rect::from_min_size(origin, vec2(content.x, at.h));
                        if editing {
                            let r = ui.interact(ui.make_id(("para", i)), box_rect, Sense::Click);
                            // The dock floats over the page: a tap on it is the dock's.
                            let on_dock = ui.ctx.input.pointer.is_some_and(|p| dock_zone.contains(p));
                            if r.clicked && open != Some(i) && !on_dock {
                                tapped = Some(i);
                            }
                        }
                        if open == Some(i) {
                            // The text box: paper, a 2 point Sky edge, the field.
                            let edit =
                                Rect::from_min_size(origin + vec2(ind, 0.0), vec2(content.x - ind, at.h))
                                    .expand(3.0);
                            ui.painter().fill(edit, 3.0, paper_c);
                            ui.painter().stroke(edit, 3.0, 2.0, SKY);
                            let mut text = text_now.take().unwrap_or_default();
                            ui.in_rect(("para box", i), edit.shrink(3.0), |ui| {
                                Field::new(Id::new(("office word field", i)), &mut text)
                                    .style(style_of(para, scale))
                                    .ink(ink)
                                    .caret_color(SKY)
                                    .newline()
                                    .width(content.x - ind)
                                    .focus(focus)
                                    .caret_at_end(true)
                                    .show(ui);
                            });
                            text_now = Some(text);
                        } else {
                            paint_para(ui, para, &doc.paras, i, origin, content.x, scale, ink);
                        }
                    }
                    let label = ui.layout_text(&format!("{}", pg + 1), &TextStyle::new(10.0 * scale));
                    ui.painter().text(
                        vec2(
                            rect.center().x - label.size.x * 0.5,
                            rect.max.y - margin * 0.6 - label.size.y * 0.5,
                        ),
                        &label,
                        ink.fade(0.4),
                    );
                    ui.space(GAP);
                }
            });
        offset = scroll_offset(ui, "office word scroll");
    });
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
    if let Some(i) = tapped {
        open_paragraph(st, doc, cx, i);
    }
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
    ctx.toast(Some(Icon::Pencil), "Tap a paragraph to edit it. Done puts the changes in.");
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

/// The dock that replaces the bar while editing: Done, and the format keys on
/// a glass capsule that scrolls sideways. Returns `true` when Done was tapped.
pub fn dock(st: &mut State, ctx: &mut Context, area: Rect, doc: &mut Words, cx: &mut Cx) -> bool {
    let h = 48.0;
    let y = area.max.y - 10.0 - h;
    // On a wide window the dock keeps to a column in the middle.
    let col = crate::kit::header::column(area, 840.0);
    let done = Rect::from_min_size(vec2(col.min.x + 12.0, y), Vec2::splat(h));
    let strip = Rect { min: vec2(done.max.x + 10.0, y), max: vec2(col.max.x - 12.0, y + h) };
    let finished;
    let mut pressed: Option<Key2> = None;

    // Above the page, which paragraphs under the button would otherwise share.
    let layer = ctx.layer(Id::new("office dock done"), Order::Bar);
    let mut ui = Ui::new(ctx, layer, Id::new("office dock done"), done);
    finished = ui.add(Button::icon_only(Icon::Check).tinted(SKY).large().back_beat()).clicked();
    let keys: Vec<(Key2, Line, &str, bool, bool)> = KEYS
        .iter()
        .map(|(k, icon, label)| {
            let enabled = match k {
                Key2::Undo => {
                    cx.info.undo.is_some()
                        || st.open.is_some_and(|i| doc.paras.get(i).is_some_and(|p| p.text != st.started))
                }
                Key2::Redo => cx.info.redo.is_some(),
                _ => st.open.is_some(),
            };
            (*k, *icon, *label, lit(st, doc, *k), enabled)
        })
        .collect();
    Panel::new("office dock keys", strip)
        .corner(Corner::Capsule)
        .material(ctx.theme.regular)
        .padding(0.0)
        .show(ctx, |ui| {
            ScrollArea::horizontal()
                .id("office dock scroll")
                .height(h)
                .hide_bars()
                .fade_sides(14.0, 14.0)
                .show(ui, |ui| {
                    ui.spacing = 2.0;
                    ui.space(8.0);
                    for (k, icon, label, on, enabled) in &keys {
                        let slot = ui.allocate(vec2(40.0, h));
                        let r = ui.interact(ui.make_id(("dock key", label)), slot, Sense::Click);
                        if let Some(n) = ui.access(r.id, rust_glass::accessibility::Role::Button, slot) {
                            n.label(*label);
                        }
                        let ink = ui.surface.text_color();
                        if *on {
                            ui.painter().fill(slot.shrink2(vec2(0.0, 5.0)), Corner::Capsule, SKY.fade(0.28));
                        }
                        let color = if *on { SKY } else { ink };
                        line_icons::draw(
                            ui,
                            slot.center(),
                            21.0,
                            *icon,
                            color.fade(if *enabled { 1.0 } else { 0.38 }),
                        );
                        if r.clicked && *enabled {
                            ui.ctx.haptic(Feel::Tick);
                            pressed = Some(*k);
                        }
                    }
                    ui.space(8.0);
                });
        });
    if let Some(k) = pressed {
        apply(st, doc, cx, k);
    }
    finished || ctx.input.take_key(Key::Escape)
}
