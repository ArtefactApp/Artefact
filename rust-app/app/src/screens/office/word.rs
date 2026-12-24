//! The Word and text view: the document as pages of paper that scroll, each
//! paragraph laid out inside its page. Edit makes a paragraph a text box you
//! type in; the dock above the keyboard formats it (undo, redo, bold, italic,
//! underline, bullets, numbering, alignment, heading, body text) and Done puts
//! the changes in.

use rust_glass::input::Key;
use rust_glass::prelude::*;
use rust_glass::widgets::panel::Panel;
use rust_glass::widgets::scroll::scroll_offset;

use crate::kit::field::Field;
use crate::kit::fonts::Face;
use crate::kit::line_icons::{self, Line};
use crate::mock_office::{Align, OfficeDoc, Para, ParaStyle};

/// The accent of the office tools.
pub const SKY: Color = Color::rgb(0.039, 0.518, 1.0);

/// A page is this much taller than wide (US Letter).
const PAGE_RATIO: f32 = 1.294;
/// Space between pages.
const GAP: f32 = 14.0;

#[derive(Default)]
pub struct State {
    pub editing: bool,
    /// The paragraph that is a text box now.
    pub(super) open: Option<usize>,
    /// Its text when it opened, to see whether it changed.
    started: String,
    undo: Vec<Vec<Para>>,
    redo: Vec<Vec<Para>>,
    /// Frames since the box opened: it takes the keyboard in the first.
    focus_frames: u32,
    /// The page nearest the middle of the view, from 0.
    pub page: usize,
    pub pages: usize,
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
    match p.style {
        ParaStyle::Heading => Face::Serif.at(22.0 * scale),
        _ => {
            let s = Face::Jakarta(if p.bold { 700 } else { 400 }).at(15.0 * scale);
            if p.italic { s.italic() } else { s }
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
    match p.style {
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
            &style_of(p, scale).wrap(content.x - ind).align(align_of(p.align)),
        );
        let gap = if p.style == ParaStyle::Heading { 10.0 * scale } else { 7.0 * scale };
        let top_gap = if p.style == ParaStyle::Heading && y > 0.0 { 8.0 * scale } else { 0.0 };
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
    while k > 0 && paras[k - 1].style == ParaStyle::Numbered {
        n += 1;
        k -= 1;
    }
    n
}

/// Draws the pages in a scroll area filling `area`, with `top` and `bottom`
/// left clear for the bars. Returns nothing; the state keeps the page shown.
pub fn show(st: &mut State, ctx: &mut Context, area: Rect, top: f32, bottom: f32, doc: &mut OfficeDoc) {
    let (paper_c, ink) = paper(ctx.theme.dark);
    let page_w = (area.width() - 24.0).clamp(240.0, 840.0);
    let page_h = page_w * PAGE_RATIO;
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
                    let rect = ui.allocate(vec2(page_w, page_h));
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
                            if r.clicked && open != Some(i) {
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
        open_paragraph(st, doc, i);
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
    let style = style_of(p, scale).wrap(width - ind).align(align_of(p.align));
    let l = ui.layout_text(if p.text.is_empty() { " " } else { &p.text }, &style);
    let at = origin + vec2(ind, 0.0);
    ui.painter().text(at, &l, ink);
    match p.style {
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
    if p.underline && !p.text.is_empty() {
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
fn open_paragraph(st: &mut State, doc: &mut OfficeDoc, i: usize) {
    commit(st, doc);
    st.open = Some(i);
    st.started = doc.paras.get(i).map(|p| p.text.clone()).unwrap_or_default();
    st.focus_frames = 0;
}

/// Puts the open paragraph away; a changed one is one step of undo.
fn commit(st: &mut State, doc: &mut OfficeDoc) {
    let Some(i) = st.open.take() else { return };
    if doc.paras.get(i).is_some_and(|p| p.text != st.started) {
        let mut before = doc.paras.clone();
        before[i].text = st.started.clone();
        st.undo.push(before);
        st.redo.clear();
    }
}

/// Starts editing.
pub fn start(st: &mut State, ctx: &mut Context) {
    st.editing = true;
    st.undo.clear();
    st.redo.clear();
    ctx.toast(Some(Icon::Pencil), "Tap a paragraph to edit it. Done puts the changes in.");
}

/// Leaves editing; returns `true` when something changed.
pub fn finish(st: &mut State, doc: &mut OfficeDoc) -> bool {
    commit(st, doc);
    st.editing = false;
    let changed = !st.undo.is_empty();
    st.undo.clear();
    st.redo.clear();
    changed
}

/// Applies a key of the dock.
fn apply(st: &mut State, doc: &mut OfficeDoc, key: Key2) {
    match key {
        Key2::Undo => {
            // A paragraph still open is put away first, so its typing is a step.
            commit(st, doc);
            if let Some(prev) = st.undo.pop() {
                st.redo.push(std::mem::replace(&mut doc.paras, prev));
            }
        }
        Key2::Redo => {
            commit(st, doc);
            if let Some(next) = st.redo.pop() {
                st.undo.push(std::mem::replace(&mut doc.paras, next));
            }
        }
        k => {
            let Some(i) = st.open else { return };
            let before = doc.paras.clone();
            let p = &mut doc.paras[i];
            let was = p.clone();
            match k {
                Key2::Bold => p.bold = !p.bold,
                Key2::Italic => p.italic = !p.italic,
                Key2::Underline => p.underline = !p.underline,
                Key2::Bullets => {
                    p.style = if p.style == ParaStyle::Bullet { ParaStyle::Body } else { ParaStyle::Bullet }
                }
                Key2::Numbering => {
                    p.style =
                        if p.style == ParaStyle::Numbered { ParaStyle::Body } else { ParaStyle::Numbered }
                }
                Key2::Left => p.align = Align::Left,
                Key2::Center => p.align = Align::Center,
                Key2::Right => p.align = Align::Right,
                Key2::Heading => p.style = ParaStyle::Heading,
                Key2::Body => p.style = ParaStyle::Body,
                Key2::Undo | Key2::Redo => {}
            }
            if *p != was {
                st.undo.push(before);
                st.redo.clear();
            }
        }
    }
}

/// Whether a key is lit for the open paragraph.
fn lit(st: &State, doc: &OfficeDoc, key: Key2) -> bool {
    let Some(p) = st.open.and_then(|i| doc.paras.get(i)) else { return false };
    match key {
        Key2::Bold => p.bold,
        Key2::Italic => p.italic,
        Key2::Underline => p.underline,
        Key2::Bullets => p.style == ParaStyle::Bullet,
        Key2::Numbering => p.style == ParaStyle::Numbered,
        Key2::Left => p.align == Align::Left,
        Key2::Center => p.align == Align::Center,
        Key2::Right => p.align == Align::Right,
        Key2::Heading => p.style == ParaStyle::Heading,
        Key2::Body => p.style == ParaStyle::Body,
        Key2::Undo | Key2::Redo => false,
    }
}

/// The dock that replaces the bar while editing: Done, and the format keys on
/// a glass capsule that scrolls sideways. Returns `true` when Done was tapped.
pub fn dock(st: &mut State, ctx: &mut Context, area: Rect, doc: &mut OfficeDoc) -> bool {
    let h = 48.0;
    let y = area.max.y - 10.0 - h;
    // On a wide window the dock keeps to a column in the middle.
    let col = crate::kit::header::column(area, 840.0);
    let done = Rect::from_min_size(vec2(col.min.x + 12.0, y), Vec2::splat(h));
    let strip = Rect { min: vec2(done.max.x + 10.0, y), max: vec2(col.max.x - 12.0, y + h) };
    let mut finished = false;
    let mut pressed: Option<Key2> = None;

    region(ctx, "office dock done", done, |ui| {
        finished = ui.add(Button::icon_only(Icon::Check).tinted(SKY).large().back_beat()).clicked();
    });
    let keys: Vec<(Key2, Line, &str, bool, bool)> = KEYS
        .iter()
        .map(|(k, icon, label)| {
            let enabled = match k {
                Key2::Undo => {
                    !st.undo.is_empty()
                        || st.open.is_some_and(|i| doc.paras.get(i).is_some_and(|p| p.text != st.started))
                }
                Key2::Redo => !st.redo.is_empty(),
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
        apply(st, doc, k);
    }
    finished || ctx.input.take_key(Key::Escape)
}
