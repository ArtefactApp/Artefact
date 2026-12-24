//! What the tools draw on pages: the annotations the tiles do not show (the
//! mock's, and the ones just made), sticky notes (always: the renderer leaves
//! them out), the selection, field tints and signature badges. Everything is
//! a vector path or a fill in page points moved to the screen by the page's
//! rectangle and scale, so a page that zooms or scrolls costs no new
//! geometry.

use std::f32::consts::{FRAC_PI_2, PI};

use rust_glass::path::{LineCap, Path, Stroke};
use rust_glass::Painter;
use rust_glass::prelude::*;

use super::host::PageMap;
use super::ink::{self, InkCache};
use super::model::*;
use super::textbox;

/// The edge of a sticky note on screen, in points.
pub const NOTE: f32 = 21.0;
pub const NOTE_SELECTED: f32 = 19.0;

/// The part of `annots` (sorted by page) on `page`.
pub fn on_page(annots: &[Annot], page: usize) -> &[Annot] {
    let a = annots.partition_point(|x| x.id.page < page);
    let b = annots.partition_point(|x| x.id.page <= page);
    &annots[a..b]
}

/// The centre of a note or a voice note, in page points.
pub fn note_center(a: &Annot) -> Vec2 {
    a.rect.center()
}

/// The bubble of a sticky note: a square with three round corners and a
/// small one at the lower right.
pub fn note_bubble(center: Vec2, w: f32) -> Path {
    let h = w * 0.5;
    let (l, t, r, b) = (center.x - h, center.y - h, center.x + h, center.y + h);
    let small = w * 0.21;
    let mut p = Path::new();
    p.move_to(vec2(l + h, t))
        .line_to(vec2(r - h, t))
        .arc(vec2(r - h, t + h), h, -FRAC_PI_2, FRAC_PI_2)
        .line_to(vec2(r, b - small))
        .arc(vec2(r - small, b - small), small, 0.0, FRAC_PI_2)
        .line_to(vec2(l + h, b))
        .arc(vec2(l + h, b - h), h, FRAC_PI_2, FRAC_PI_2)
        .line_to(vec2(l, t + h))
        .arc(vec2(l + h, t + h), h, PI, FRAC_PI_2)
        .close();
    p
}

fn mix(c: Color, other: Color, t: f32) -> Color {
    c.lerp(other, t)
}

/// Draws the annotations of the visible pages that the tiles do not show,
/// from the cached paths.
pub fn annotations(
    ui: &mut Ui,
    map: &dyn PageMap,
    annots: &[Annot],
    generation: u64,
    cache: &mut InkCache,
    show: impl Fn(&Annot) -> bool,
) {
    // Text first: it needs the context for its layouts, a painter does not
    // allow.
    struct Text {
        at: Vec2,
        layout: std::rc::Rc<rust_glass::text::TextLayout>,
        color: Color,
    }
    let mut texts: Vec<Text> = Vec::new();
    for page in map.visible() {
        let Some(rect) = map.page_rect(page) else { continue };
        let scale = map.scale(page);
        for a in on_page(annots, page).iter().filter(|a| a.reply_to.is_none() && show(a)) {
            if matches!(a.kind, Kind::FreeText | Kind::Fill(FillKind::Text)) && !a.text.is_empty() {
                let laid = textbox::layout(&a.text, a.font_size, a.rect.width().max(a.font_size * 4.0));
                let style = TextStyle::new((a.font_size * scale).max(1.0));
                for (i, line) in laid.lines.iter().enumerate() {
                    let at = rect.min
                        + (a.rect.min + vec2(textbox::PAD, textbox::PAD + 1.2 * a.font_size * i as f32)) * scale;
                    texts.push(Text {
                        at,
                        layout: ui.layout_text(line.trim_end(), &style),
                        color: a.color().fade(a.opacity),
                    });
                }
            }
            if a.kind == Kind::Stamp && !a.text.is_empty() {
                let style = TextStyle::new((9.0 * scale).max(1.0));
                for (i, line) in a.text.lines().enumerate() {
                    texts.push(Text {
                        at: rect.min + (a.rect.min + vec2(6.0, 6.0 + 12.0 * i as f32)) * scale,
                        layout: ui.layout_text(line, &style),
                        color: a.color(),
                    });
                }
            }
        }
    }
    let mut p = ui.painter();
    for page in map.visible() {
        let Some(origin) = map.page_rect(page).map(|r| r.min) else { continue };
        let scale = map.scale(page);
        let xf = ink::page_transform(origin, scale);
        for a in on_page(annots, page).iter().filter(|a| a.reply_to.is_none() && show(a)) {
            let color = a.color();
            match a.kind {
                Kind::Highlight => {
                    for q in &a.quads {
                        p.fill(map.rect_to_screen(page, *q), 0.0, color.alpha(0.4 * a.opacity));
                    }
                }
                Kind::Underline | Kind::StrikeOut => {
                    let line = Stroke::new(1.0).cap(LineCap::Butt);
                    for q in &a.quads {
                        let y = if a.kind == Kind::Underline { q.max.y - 1.0 } else { q.center().y };
                        let mut path = Path::new();
                        path.move_to(vec2(q.min.x, y)).line_to(vec2(q.max.x, y));
                        p.stroke_path_transformed(&path, xf, &line, color.fade(a.opacity));
                    }
                }
                Kind::Ink => {
                    let paths = cache.get(generation, a.id, &a.strokes);
                    let pen = ink::pen(a.width);
                    for path in paths {
                        p.stroke_path_transformed(path, xf, &pen, color.fade(a.opacity));
                    }
                }
                Kind::Square | Kind::Circle => {
                    let mut path = Path::new();
                    if a.kind == Kind::Square {
                        path.rect(a.rect);
                    } else {
                        oval(&mut path, a.rect);
                    }
                    p.stroke_path_transformed(&path, xf, &ink::pen(a.width.max(1.0)), color.fade(a.opacity));
                }
                Kind::Stamp => {
                    let r = map.rect_to_screen(page, a.rect);
                    p.fill(r, 3.0 * scale, Color::white(0.85));
                    p.stroke(r, 3.0 * scale, 1.0, color.fade(0.9));
                }
                Kind::Fill(f) => fill_mark(&mut p, f, a, xf, scale, map.rect_to_screen(page, a.rect)),
                Kind::Note | Kind::Sound | Kind::FreeText | Kind::Other => {}
            }
            if a.kind == Kind::FreeText {
                // A text box has no frame of its own; nothing more.
            }
        }
    }
    for t in &texts {
        p.text(t.at, &t.layout, t.color);
    }
}

fn oval(path: &mut Path, r: Rect) {
    let (c, rx, ry) = (r.center(), r.width() * 0.5, r.height() * 0.5);
    const K: f32 = 0.552_284_75;
    path.move_to(vec2(c.x + rx, c.y))
        .cubic_to(vec2(c.x + rx, c.y + ry * K), vec2(c.x + rx * K, c.y + ry), vec2(c.x, c.y + ry))
        .cubic_to(vec2(c.x - rx * K, c.y + ry), vec2(c.x - rx, c.y + ry * K), vec2(c.x - rx, c.y))
        .cubic_to(vec2(c.x - rx, c.y - ry * K), vec2(c.x - rx * K, c.y - ry), vec2(c.x, c.y - ry))
        .cubic_to(vec2(c.x + rx * K, c.y - ry), vec2(c.x + rx, c.y - ry * K), vec2(c.x + rx, c.y))
        .close();
}

/// The marks of Fill & Sign other than text. `r` is the mark's rectangle on
/// screen.
fn fill_mark(p: &mut Painter, kind: FillKind, a: &Annot, xf: rust_glass::path::Transform, scale: f32, r: Rect) {
    let color = a.color().fade(a.opacity);
    let w = (a.rect.width().min(a.rect.height()) * 0.12).clamp(0.8, 3.0);
    let pen = ink::pen(w);
    match kind {
        FillKind::Cross => {
            let q = a.rect.shrink(a.rect.width() * 0.12);
            let mut path = Path::new();
            path.move_to(q.min).line_to(q.max).move_to(vec2(q.max.x, q.min.y)).line_to(vec2(q.min.x, q.max.y));
            p.stroke_path_transformed(&path, xf, &pen, color);
        }
        FillKind::Check => {
            let q = a.rect;
            let at = |x: f32, y: f32| q.min + vec2(q.width() * x, q.height() * y);
            let mut path = Path::new();
            path.move_to(at(0.12, 0.55)).line_to(at(0.4, 0.85)).line_to(at(0.9, 0.15));
            p.stroke_path_transformed(&path, xf, &pen, color);
        }
        FillKind::Dot => p.fill(r.shrink(r.width() * 0.2), Corner::Capsule, color),
        FillKind::Line => {
            let y = a.rect.center().y;
            let mut path = Path::new();
            path.move_to(vec2(a.rect.min.x, y)).line_to(vec2(a.rect.max.x, y));
            p.stroke_path_transformed(&path, xf, &pen, color);
        }
        FillKind::Box => {
            p.stroke(r, 0.6 * a.font_size * scale, (1.5 * scale).max(1.0), color);
        }
        FillKind::Signature | FillKind::Initials => {
            let pen = ink::pen(1.6);
            for s in &a.strokes {
                p.stroke_path_transformed(&ink::smooth(s), xf, &pen, color);
            }
        }
        FillKind::Text => {}
    }
}

/// The sticky notes and voice notes of the visible pages, at a fixed size on
/// screen. `selected` is drawn filled, the others pale with an outline.
pub fn notes(ui: &mut Ui, map: &dyn PageMap, annots: &[Annot], selected: Option<AnnotId>) {
    let mut p = ui.painter();
    for page in map.visible() {
        for a in on_page(annots, page).iter().filter(|a| a.kind.is_note() && a.reply_to.is_none()) {
            let c = map.to_screen(page, note_center(a));
            let color = if a.rgb == 0 { Color::hex(0xFAD900) } else { a.color() };
            if Some(a.id) == selected {
                let bubble = note_bubble(c, NOTE_SELECTED);
                p.fill_path(&bubble, color);
                let line = Stroke::new(1.5).cap(LineCap::Round);
                for k in [0.4, 0.6] {
                    let y = c.y - NOTE_SELECTED * 0.5 + NOTE_SELECTED * k;
                    let mut l = Path::new();
                    l.move_to(vec2(c.x - NOTE_SELECTED * 0.25, y)).line_to(vec2(c.x + NOTE_SELECTED * 0.25, y));
                    p.stroke_path(&l, &line, Color::WHITE);
                }
            } else {
                let shadow = note_bubble(c + vec2(0.6, 1.2), NOTE + 1.0);
                p.fill_path(&shadow, Color::black(0.2));
                p.fill_path(&note_bubble(c, NOTE + 3.0), Color::WHITE);
                let pale = mix(color, Color::WHITE, 0.55);
                p.fill_path(&note_bubble(c, NOTE), pale);
                p.stroke_path(&note_bubble(c, NOTE - 2.0), &Stroke::new(2.0), color);
            }
        }
    }
}

/// The frame around the selected annotation.
pub fn selection(ui: &mut Ui, map: &dyn PageMap, a: &Annot, offset: Vec2) {
    let page = a.id.page;
    let mut p = ui.painter();
    if a.kind.is_markup() {
        return;
    }
    if a.kind.is_note() {
        let c = map.to_screen(page, note_center(a) + offset);
        let bubble = note_bubble(c, NOTE_SELECTED + 3.0);
        p.stroke_path(&bubble, &Stroke::new(1.4), Color::WHITE);
        p.stroke_path(&note_bubble(c, NOTE_SELECTED + 5.5), &Stroke::new(1.4), Color::hex(0x2680EB));
        p.stroke_path(&note_bubble(c, NOTE_SELECTED + 8.0), &Stroke::new(0.7), Color::WHITE);
    } else {
        let r = map.rect_to_screen(page, a.rect.translate(offset)).expand(2.0);
        p.stroke(r, 2.0, 2.0, Color::hex(0x448AFF));
    }
}

/// A dashed frame, where a moved or resized annotation will land.
pub fn dashed_frame(ui: &mut Ui, r: Rect) {
    let mut path = Path::new();
    path.rect(r);
    let pen = Stroke::new(2.0).dash(&[8.0, 5.0], 0.0);
    ui.painter().stroke_path(&path, &pen, Color::hex(0x448AFF));
}

/// The round handle on a corner of a resizable annotation.
pub fn handle(ui: &mut Ui, at: Vec2, lift: f32, room: f32) {
    let mut p = ui.painter();
    // Small marks get small handles, or they would cover them.
    let r = (9.0f32.min(room * 0.3).max(5.0)) + 2.0 * lift;
    p.shadow(Rect::from_center_size(at + vec2(0.0, 1.0), Vec2::splat(r * 2.0)), Corner::Capsule, 4.0, Color::black(0.25));
    p.fill(Rect::from_center_size(at, Vec2::splat(r * 2.0)), Corner::Capsule, Color::WHITE);
    p.stroke(Rect::from_center_size(at, Vec2::splat(r * 2.0)), Corner::Capsule, 2.0, Color::hex(0x448AFF));
}

/// The tint over the fields one can fill.
pub fn field_tints(ui: &mut Ui, map: &dyn PageMap, fields: &[Field]) {
    let mut p = ui.painter();
    for f in fields {
        if f.read_only || f.kind == FieldKind::Button || (f.kind == FieldKind::Signature && f.signed) {
            continue;
        }
        if !map.visible().contains(&f.page) {
            continue;
        }
        let r = map.rect_to_screen(f.page, f.rect);
        p.fill(r, 2.0, Color::hex(0x3D6BEB).alpha(0.22));
    }
}

/// The colour of a signature's status.
pub fn status_color(s: SigStatus) -> Color {
    match s {
        SigStatus::Valid => Color::hex(0x12805C),
        SigStatus::Invalid => Color::hex(0xD7373F),
        SigStatus::Unknown => Color::hex(0xE68619),
        SigStatus::Unsigned => Color::gray(0.5),
    }
}

/// The badge on each signed signature field: an outline and a disc with a
/// tick, a cross or a mark.
pub fn signature_badges(ui: &mut Ui, map: &dyn PageMap, sigs: &[SigInfo]) {
    let mut p = ui.painter();
    for s in sigs.iter().filter(|s| s.status != SigStatus::Unsigned) {
        let (Some(page), Some(rect)) = (s.page, s.rect) else { continue };
        if !map.visible().contains(&page) {
            continue;
        }
        let r = map.rect_to_screen(page, rect);
        if r.width() < 4.0 {
            continue;
        }
        let color = status_color(s.status);
        p.stroke(r, 0.0, 1.5, color.alpha(0.55));
        let d = (r.height() * 0.45).clamp(14.0, 26.0);
        let c = r.min + vec2(d * 0.5 + 4.0, d * 0.5 + 4.0);
        p.fill(Rect::from_center_size(c, Vec2::splat(d + 3.0)), Corner::Capsule, Color::WHITE);
        p.fill(Rect::from_center_size(c, Vec2::splat(d)), Corner::Capsule, color);
        let k = d * 0.26;
        let pen = Stroke::new(d * 0.13).cap(LineCap::Round).join(rust_glass::path::LineJoin::Round);
        let mut g = Path::new();
        match s.status {
            SigStatus::Valid => {
                g.move_to(c + vec2(-k, 0.05 * k)).line_to(c + vec2(-0.25 * k, 0.75 * k)).line_to(c + vec2(1.05 * k, -0.7 * k));
            }
            SigStatus::Invalid => {
                g.move_to(c + vec2(-0.8 * k, -0.8 * k)).line_to(c + vec2(0.8 * k, 0.8 * k));
                g.move_to(c + vec2(0.8 * k, -0.8 * k)).line_to(c + vec2(-0.8 * k, 0.8 * k));
            }
            _ => {
                g.move_to(c + vec2(0.0, -k)).line_to(c + vec2(0.0, 0.25 * k));
            }
        }
        p.stroke_path(&g, &pen, Color::WHITE);
        if matches!(s.status, SigStatus::Unknown) {
            p.fill(Rect::from_center_size(c + vec2(0.0, 0.85 * k), Vec2::splat(0.14 * d)), Corner::Capsule, Color::WHITE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bubble_stays_inside_its_square() {
        let b = note_bubble(vec2(50.0, 50.0), 21.0).bounds();
        assert!(b.min.x >= 39.0 && b.max.x <= 61.0 && b.min.y >= 39.0 && b.max.y <= 61.0, "{b:?}");
    }

    #[test]
    fn pages_slice_out_of_the_sorted_list() {
        let mk = |page, index| {
            let mut a = Annot::new(page, Kind::Ink);
            a.id.index = index;
            a
        };
        let v = vec![mk(0, 0), mk(0, 1), mk(2, 0), mk(3, 0)];
        assert_eq!(on_page(&v, 0).len(), 2);
        assert_eq!(on_page(&v, 1).len(), 0);
        assert_eq!(on_page(&v, 2).len(), 1);
    }
}
