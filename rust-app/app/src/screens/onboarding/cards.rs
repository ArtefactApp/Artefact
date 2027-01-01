//! The cards of the welcome, drawn at a rectangle they are given. They look
//! like the desk's cards (the same corner, the same glass tints, the same
//! paper), because the welcome shows what the desk is made of.

use crate::i18n::tr;
use rust_glass::prelude::*;

use super::icons::{self, Pic};
use crate::kit::fonts::Face;
use rust_glass::path::Path;
use crate::kit::tone::{self, Tone};
use crate::kit::{chips, clean};

/// The corner of every card, as on the desk.
pub const RADIUS: f32 = 26.0;

fn style(size: f32, weight: Weight) -> TextStyle {
    TextStyle::new(size).weight(weight)
}

/// The fill of a paper card, as the desk's notes.
fn paper_fill(ui: &Ui) -> Color {
    let solid = ui.ctx.theme.reduce_transparency;
    if ui.ctx.theme.dark {
        Color::gray(0.13).alpha(if solid { 1.0 } else { 0.88 })
    } else {
        Color::white(if solid { 1.0 } else { 0.86 })
    }
}

/// A paper card: shadow and fill. Returns the surface for its content.
fn paper_card(ui: &mut Ui, rect: Rect) -> Surface {
    if clean::on(ui.ctx) {
        return flat_card(ui, rect);
    }
    let fill = paper_fill(ui);
    let mut p = ui.painter();
    p.shadow(rect.translate(vec2(0.0, 4.0)), RADIUS, 14.0, Color::black(0.10));
    p.fill(rect, RADIUS, fill);
    Surface::Content { dark: ui.ctx.theme.dark }
}

/// A Clean card: flat paper, no shadow, whatever the card holds.
fn flat_card(ui: &mut Ui, rect: Rect) -> Surface {
    let dark = ui.ctx.theme.dark;
    ui.painter().fill(rect, RADIUS, tone::paper(dark));
    Surface::Content { dark }
}

/// The glass of a tinted card: a library colour, lightened to a pastel.
fn tinted_glass(ui: &mut Ui, key: &str, rect: Rect, tone: Color) -> Surface {
    if clean::on(ui.ctx) {
        return flat_card(ui, rect);
    }
    let dark = ui.ctx.theme.dark;
    let tint = if dark { tone.alpha(0.5) } else { tone.lerp(Color::WHITE, 0.42).alpha(0.66) };
    let material = ui.ctx.theme.card.tinted(tint);
    let id = ui.make_id(("welcome card glass", key));
    ui.glass(id, rect, RADIUS, material, false)
}

// ------------------------------------------------------------ page 1

/// The thought of the day on paper.
pub fn thought(ui: &mut Ui, rect: Rect, title: &str, date: &str, body: &str) {
    let s = paper_card(ui, rect);
    let accent = if clean::on(ui.ctx) {
        Tone::Paper.card(ui.ctx.theme.dark).accent
    } else {
        ui.ctx.theme.accent
    };
    let inner = rect.width() - 32.0;
    let t = ui.layout_text(title, &style(15.0, Weight::Semibold).truncate(inner));
    let d = ui.layout_text(date, &style(10.5, Weight::Regular).truncate(inner));
    let b = ui.layout_text(body, &style(12.5, Weight::Regular).wrap(inner).max_lines(4));
    let x = rect.min.x + 16.0;
    let mut y = rect.min.y + 16.0;
    let mut p = ui.painter();
    p.text(vec2(x, y), &t, accent);
    y += t.size.y + 2.0;
    p.text(vec2(x, y), &d, s.tertiary_color());
    y += d.size.y + 10.0;
    p.text(vec2(x, y), &b, s.secondary_color());
}

/// The picture card: a soft sky with a sun over two hills, and a title.
pub fn highlights(ui: &mut Ui, rect: Rect) {
    let top = Color::BLUE.lerp(Color::WHITE, 0.5);
    let bottom = Color::PINK.lerp(Color::WHITE, 0.6);
    let mut p = ui.painter();
    p.shadow(rect.translate(vec2(0.0, 4.0)), RADIUS, 14.0, Color::black(0.12));
    p.gradient(rect, RADIUS, top, bottom, vec2(0.35, 1.0));
    let t = ui.layout_text(tr("photo_highlights"), &style(15.0, Weight::Semibold));
    ui.painter().text(rect.min + vec2(14.0, 14.0), &t, Color::WHITE);
    let (w, h) = (rect.width(), rect.height());
    let at = |x: f32, y: f32| rect.min + vec2(w * x, h * y);
    let sun = Rect::from_center_size(at(0.68, 0.40), Vec2::splat(w * 0.20));
    ui.painter().fill(sun, Corner::Capsule, Color::white(0.92));
    for (ridge, color) in [
        ([(0.0, 0.70), (0.30, 0.46), (0.66, 0.80)], Color::white(0.45)),
        ([(0.24, 0.84), (0.68, 0.56), (1.0, 0.76)], Color::white(0.72)),
    ] {
        let mut hill = Path::new();
        hill.move_to(at(ridge[0].0, ridge[0].1));
        hill.quad_to(at(ridge[1].0, ridge[1].1), at(ridge[2].0, ridge[2].1));
        hill.line_to(at(ridge[2].0, 0.90)).line_to(at(ridge[0].0, 0.90)).close();
        ui.painter().fill_path(&hill, color);
    }
}

/// Today on paper: the weekday, the date and a caption.
pub fn day(ui: &mut Ui, rect: Rect, weekday: &str, date: &str, caption: &str) {
    let s = paper_card(ui, rect);
    let inner = rect.width() - 36.0;
    let w = ui.layout_text(weekday, &style(26.0, Weight::Bold).truncate(inner));
    let d = ui.layout_text(date, &style(26.0, Weight::Regular).truncate(inner));
    let c = ui.layout_text(caption, &style(12.0, Weight::Regular).truncate(inner));
    let x = rect.min.x + 18.0;
    let mut p = ui.painter();
    p.text(vec2(x, rect.min.y + 16.0), &w, s.text_color());
    p.text(vec2(x, rect.min.y + 16.0 + w.size.y), &d, s.tertiary_color());
    p.text(vec2(x, rect.max.y - 16.0 - c.size.y), &c, s.tertiary_color());
}

// ------------------------------------------------------------ page 2

/// A page of paper with grey lines, for the cards of files.
fn sheet_mini(ui: &mut Ui, rect: Rect) {
    let dark = ui.ctx.theme.dark;
    let w = rect.width();
    let mut p = ui.painter();
    p.shadow(rect.translate(vec2(0.0, 3.0)), 8.0, 10.0, Color::black(0.16));
    p.fill(rect, 8.0, if dark { Color::gray(0.93) } else { Color::WHITE });
    p.stroke(rect, 8.0, 1.0, Color::black(0.07));
    let line = Color::black(0.10);
    let x = rect.min.x + w * 0.16;
    let inner = w * 0.68;
    let mut y = rect.min.y + rect.height() * 0.13;
    p.fill(
        Rect::from_min_size(vec2(x, y), vec2(inner * 0.62, rect.height() * 0.05)),
        Corner::Capsule,
        line.fade(1.6),
    );
    y += rect.height() * 0.11;
    for i in 0..4 {
        let k = if i == 3 { 0.5 } else { 1.0 };
        p.fill(Rect::from_min_size(vec2(x, y), vec2(inner * k, rect.height() * 0.03)), Corner::Capsule, line);
        y += rect.height() * 0.07;
    }
}

/// The desk's card for a kind of file: two pages and a big word.
pub fn collection(ui: &mut Ui, rect: Rect, key: &str, word: &str, tone: Color) {
    let surface = tinted_glass(ui, key, rect, tone);
    let ink = surface.text_color();
    let a =
        Rect::from_center_size(vec2(rect.max.x - 14.0 - 60.0, rect.min.y + 14.0 + 32.0), vec2(46.0, 56.0));
    let b =
        Rect::from_center_size(vec2(rect.max.x - 14.0 - 22.0, rect.min.y + 14.0 + 36.0), vec2(46.0, 56.0));
    sheet_mini(ui, a);
    sheet_mini(ui, b);
    let l = ui.layout_text(word, &style(40.0, Weight::Bold).truncate(rect.width() - 28.0));
    ui.painter().text(vec2(rect.min.x + 16.0, rect.max.y - 10.0 - l.size.y), &l, ink);
}

/// A voice note that is not playing.
pub fn voice(ui: &mut Ui, rect: Rect, key: &str) {
    let ink = if clean::on(ui.ctx) {
        flat_card(ui, rect);
        tone::ink(ui.ctx.theme.dark)
    } else {
        let id = ui.make_id(("welcome card glass", key));
        let m = ui.ctx.theme.card.tinted(Color::INDIGO.lerp(Color::PURPLE, 0.35).alpha(0.82));
        ui.glass(id, rect, RADIUS, m, false);
        Color::WHITE
    };
    ui.painter().icon(vec2(rect.min.x + 24.0, rect.min.y + 22.0), 15.0, Icon::Play, ink.fade(0.95));
    let bars = 15;
    let box_w = rect.width() * 0.46;
    let box_h = (rect.height() * 0.5).min(48.0);
    let area = Rect::from_center_size(
        vec2(rect.center().x + 6.0, rect.max.y - 16.0 - box_h * 0.5),
        vec2(box_w, box_h),
    );
    let gap = box_w / bars as f32 * 0.26;
    let bw = ((box_w - gap * (bars - 1) as f32) / bars as f32).max(1.5);
    let texture = [0.94, 1.0, 0.9, 1.0, 0.96, 1.0, 0.92];
    let mut p = ui.painter();
    for i in 0..bars {
        let x = (i as f32 + 0.5) / bars as f32;
        let bell = 0.26 + 0.74 * (std::f32::consts::PI * x).sin().sqrt();
        let h = (box_h * bell * texture[i % texture.len()]).max(bw);
        let cx = area.min.x + bw * 0.5 + i as f32 * (bw + gap);
        p.fill(
            Rect::from_center_size(vec2(cx, area.center().y), vec2(bw, h)),
            Corner::Capsule,
            ink.fade(0.95),
        );
    }
}

/// A to-do list with its first line ticked.
pub fn list(ui: &mut Ui, rect: Rect, key: &str, title: &str, lines: [(&str, bool); 2]) {
    let surface = tinted_glass(ui, key, rect, Color::TEAL);
    let ink = surface.text_color();
    let dark = ui.ctx.theme.dark;
    // Doto's dots, as Kotlin sets the seed list's title (DotTitle at 22).
    let st = Face::Doto.at(22.0).truncate(rect.width() - 28.0);
    let t = ui.layout_text(title, &st);
    ui.painter().text(vec2(rect.center().x - t.size.x * 0.5, rect.min.y + 18.0), &t, ink.fade(0.92));
    let mut y = rect.min.y + 18.0 + t.size.y + 14.0;
    for (text, done) in lines {
        let pill = Rect::from_min_size(vec2(rect.min.x + 10.0, y), vec2(rect.width() - 20.0, 40.0));
        let tick = done as u32 as f32;
        // Clean: rows of plain paper, the ticked one washed with the sky blue.
        let flat = clean::on(ui.ctx);
        let wash = if flat {
            tone::paper(dark).lerp(chips::CLEAN_CHOSEN, 0.16)
        } else {
            Color::TEAL.lerp(Color::BLACK, if dark { 0.7 } else { 0.55 }).alpha(0.88)
        };
        let label_ink = if flat { ink } else { ink.lerp(Color::WHITE, tick) };
        let rest = if flat { tone::ink(dark).alpha(0.06) } else { Color::white(0.20) };
        let room = pill.width() - 8.0 - 24.0 - 10.0 - 10.0;
        let wide = ui.layout_text(text, &style(13.0, Weight::Medium)).size.x;
        let size = if wide > room { (13.0 * room / wide).max(10.0) } else { 13.0 };
        let label = ui.layout_text(text, &style(size, Weight::Medium).truncate(room));
        let mut p = ui.painter();
        p.fill(pill, Corner::Capsule, rest.fade(1.0 - tick));
        p.fill(pill, Corner::Capsule, wash.fade(tick));
        p.stroke(pill, Corner::Capsule, 1.0, Color::white(0.28 * (1.0 - tick)));
        let c = vec2(pill.min.x + 8.0 + 12.0, pill.center().y);
        p.stroke(
            Rect::from_center_size(c, Vec2::splat(24.0)),
            Corner::Capsule,
            1.6,
            ink.fade(0.75 * (1.0 - tick)),
        );
        if done {
            p.fill(Rect::from_center_size(c, Vec2::splat(24.0)), Corner::Capsule, Color::WHITE);
            p.icon(c, 14.0, Icon::Check, if dark { Color::TEAL } else { ink });
        }
        p.text(vec2(pill.min.x + 8.0 + 24.0 + 10.0, pill.center().y - label.size.y * 0.5), &label, label_ink);
        y += 40.0 + 8.0;
    }
}

// ------------------------------------------------------------ page 3

/// A page of a document with a signature on it.
pub fn document(ui: &mut Ui, rect: Rect) {
    let mut p = ui.painter();
    p.shadow(rect.translate(vec2(0.0, 12.0)), 16.0, 30.0, Color::black(0.22));
    p.fill(rect, 16.0, Color::WHITE);
    let ink = Color::gray(0.09);
    let pad = rect.width() * 0.105;
    let x = rect.min.x + pad;
    let inner = rect.width() - 2.0 * pad;
    let mut y = rect.min.y + pad;
    p.fill(Rect::from_min_size(vec2(x, y), vec2(inner * 0.6, 10.0)), Corner::Capsule, ink.fade(0.75));
    y += 10.0 + 14.0;
    for k in 0..7 {
        let w = if k % 3 == 2 { inner * 0.7 } else { inner };
        p.fill(Rect::from_min_size(vec2(x, y), vec2(w, 6.0)), Corner::Capsule, ink.fade(0.12));
        y += 6.0 + 8.0;
    }
    // The signature, on a yellow strip of a field.
    let field =
        Rect::from_center_size(vec2(rect.center().x, rect.max.y - pad - 20.0), vec2(inner * 0.75, 38.0));
    p.fill(field, 9.0, Color::YELLOW.lerp(Color::WHITE, 0.72));
    p.stroke(field, 9.0, 1.0, Color::YELLOW.alpha(0.9));
    let sig = ui.layout_text("A. Lovelace", &style(18.0, Weight::Bold));
    ui.painter().text(field.center() - sig.size * 0.5, &sig, Color::BLUE);
}

/// A tool of the PDF tools, as a round badge of glass with a colour in it.
pub fn tool(ui: &mut Ui, center: Vec2, key: &str, pic: Pic, color: Color) {
    let outer = Rect::from_center_size(center, Vec2::splat(66.0));
    let id = ui.make_id(("welcome tool glass", key));
    let m = ui.ctx.theme.regular;
    ui.glass(id, outer, Corner::Capsule, m, false);
    let dot = Rect::from_center_size(center, Vec2::splat(44.0));
    ui.painter().fill(dot, Corner::Capsule, color);
    icons::draw(ui, center, 24.0, pic, Color::WHITE);
}

// ------------------------------------------------------------ page 4

/// One line of the promise: a coloured badge and a sentence on glass.
pub fn promise(
    ui: &mut Ui,
    rect: Rect,
    key: &str,
    color: Color,
    label: &str,
    badge: impl FnOnce(&mut Ui, Vec2),
) {
    let id = ui.make_id(("welcome promise glass", key));
    let m = ui.ctx.theme.card;
    let s = ui.glass(id, rect, 22.0, m, false);
    let c = vec2(rect.min.x + 14.0 + 17.0, rect.center().y);
    ui.painter().fill(Rect::from_center_size(c, Vec2::splat(34.0)), Corner::Capsule, color);
    badge(ui, c);
    let l = ui.layout_text(
        label,
        &style(15.0, Weight::Semibold).truncate(rect.width() - 14.0 - 34.0 - 12.0 - 14.0),
    );
    ui.painter().text(
        vec2(rect.min.x + 14.0 + 34.0 + 12.0, rect.center().y - l.size.y * 0.5),
        &l,
        s.text_color(),
    );
}
