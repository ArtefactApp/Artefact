//! The panels that grow out of Edit PDF's format bar (Text size, Font,
//! Colour, Align): the contents of rust-glass morph popups, like the
//! annotation pickers.

use rust_glass::prelude::*;
use rust_glass::widgets::press::flat_press;

use super::logic::{COLORS, Format, ListStyle, Look, SIZE_MAX, SIZE_MIN, SIZE_STEP, snap_size};
use crate::backend::{EditAlign, EditFont};
use crate::kit::fonts::Face as Font;
use crate::screens::viewer::annotate::bar::{Face, face_draw};

pub const WIDTH: f32 = 304.0;

fn title(ui: &mut Ui, text: &str) {
    let c = ui.surface.text_color();
    ui.space(2.0);
    ui.styled_text(text, TextStyle::new(17.0).weight(Weight::Semibold), c);
    ui.space(8.0);
}

/// The face a font row is drawn in.
pub fn style_of(font: EditFont, size: f32) -> TextStyle {
    match font {
        EditFont::Sans => Font::Jakarta(400).at(size),
        EditFont::Serif => Font::Serif.at(size),
        EditFont::Mono => {
            let mut st = TextStyle::new(size);
            st.mono = true;
            st
        }
    }
}

/// "Text size: N pt", a small A, the slider (6 to 66 in steps of 2), a big A.
/// `value` is the slider's own value; a change is returned once the finger
/// lets go (the Kotlin panel waits 300 ms after the last move).
pub fn size(ui: &mut Ui, value: &mut f32) -> Option<Format> {
    let label = format!("Text size: {} pt", snap_size(*value) as i32);
    title(ui, &label);
    let soft = ui.surface.secondary_color();
    let ink = ui.surface.text_color();
    let mut released = false;
    ui.horizontal(|ui| {
        let a = ui.layout_text("A", &TextStyle::new(13.0));
        let r = ui.allocate(vec2(26.0, 32.0));
        ui.painter().text_centered(r, &a, soft, 1.0);
        let w = ui.available_width() - 34.0;
        let res = ui.add(Slider::new(value, SIZE_MIN..=SIZE_MAX).step(SIZE_STEP).width(w));
        released = res.released || (res.changed && !res.held && !res.pressed);
        let a = ui.layout_text("A", &TextStyle::new(22.0));
        let r = ui.allocate(vec2(30.0, 32.0));
        ui.painter().text_centered(r, &a, ink, 1.0);
    });
    ui.space(4.0);
    released.then(|| Format::Size(snap_size(*value)))
}

/// Original font (not choosable), Sans serif, Serif, Monospace: each in its
/// own face, a check on the current one.
pub fn font(ui: &mut Ui, look: &Look) -> Option<Format> {
    title(ui, "Font");
    let mut chosen = None;
    let width = ui.available_width();
    let rows: [(Option<EditFont>, &str); 4] = [
        (None, "Original font"),
        (Some(EditFont::Sans), EditFont::Sans.label()),
        (Some(EditFont::Serif), EditFont::Serif.label()),
        (Some(EditFont::Mono), EditFont::Mono.label()),
    ];
    for (i, (f, label)) in rows.iter().enumerate() {
        let res = ui.allocate_response(vec2(width, 42.0), Sense::Click);
        let enabled = f.is_some();
        let k = if enabled { flat_press(ui.ctx, &res) } else { 1.0 };
        if enabled && res.clicked {
            ui.ctx.haptic(Feel::Tap);
            chosen = f.map(Format::Font);
        }
        if let Some(n) = ui.access(res.id, rust_glass::accessibility::Role::RadioButton, res.rect) {
            n.label(*label);
            if look.font == *f {
                n.selected(true);
            }
        }
        let st = match f {
            Some(f) => style_of(*f, 17.0),
            None => TextStyle::new(17.0),
        };
        let color = if enabled { ui.surface.text_color() } else { ui.surface.secondary_color() };
        let t = ui.layout_text(label, &st);
        let on = ui.ctx.animate_bool(res.id.with(("on", i)), look.font == *f, Tuning::SMOOTH);
        let soft = ui.surface.secondary_color();
        let mut p = ui.painter();
        p.opacity *= k.clamp(0.0, 1.0).max(0.85);
        p.text(vec2(res.rect.min.x + 8.0, res.rect.center().y - t.size.y * 0.5), &t, color);
        if on > 0.002 {
            let c = vec2(res.rect.max.x - 18.0, res.rect.center().y);
            p.icon(c, 20.0 * (0.8 + 0.2 * on), Icon::Check, soft.fade(on));
        }
    }
    ui.space(4.0);
    chosen
}

/// The nine swatches of the Kotlin panel, edge to edge in one row.
pub fn color(ui: &mut Ui, current: u32) -> Option<Format> {
    title(ui, "Colour");
    let mut chosen = None;
    let width = ui.available_width();
    let n = COLORS.len() as f32;
    let gap = 4.0;
    let side = ((width - gap * (n - 1.0)) / n).min(40.0);
    let row = ui.allocate(vec2(width, side + 8.0));
    let x0 = row.center().x - (side * n + gap * (n - 1.0)) * 0.5;
    let accent = ui.ctx.theme.accent;
    for (i, (rgb, name)) in COLORS.iter().enumerate() {
        let r = Rect::from_min_size(vec2(x0 + i as f32 * (side + gap), row.min.y + 4.0), Vec2::splat(side));
        let res = ui.interact(ui.make_id(("edit swatch", i)), r, Sense::Click);
        ui.ctx.focusable(res.id);
        if res.clicked {
            ui.ctx.haptic(Feel::Tap);
            chosen = Some(Format::Color(*rgb));
        }
        let same = *rgb == current & 0xff_ffff;
        if let Some(a) = ui.access(res.id, rust_glass::accessibility::Role::RadioButton, r) {
            a.label(*name);
            if same {
                a.selected(true);
            }
        }
        let k = flat_press(ui.ctx, &res);
        let on = ui.ctx.animate_bool(res.id.with("on"), same, Tuning::SMOOTH);
        let col = Color::hex(*rgb);
        let sw = r.scale_from_center(k, k);
        let mut p = ui.painter();
        p.fill(sw, 7.0, col);
        if col.luma() > 0.8 {
            p.stroke(sw, 7.0, 1.0, Color::black(0.14));
        }
        if on > 0.002 {
            p.stroke(sw.expand(3.0 + (1.0 - on)), 9.0, 2.0, accent.fade(on));
            let mark = if col.luma() > 0.5 { Color::BLACK } else { Color::WHITE };
            p.icon(sw.center(), side * 0.5 * (0.8 + 0.2 * on), Icon::Check, mark.fade(on));
        }
    }
    ui.space(4.0);
    chosen
}

/// Align left, right, centre, justify (the Kotlin order).
pub fn align(ui: &mut Ui, current: EditAlign) -> Option<Format> {
    title(ui, "Align text");
    let mut chosen = None;
    let width = ui.available_width();
    let row = ui.allocate(vec2(width, 48.0));
    let n = EditAlign::ALL.len() as f32;
    let (side, gap) = (44.0, 10.0);
    let x0 = row.center().x - (side * n + gap * (n - 1.0)) * 0.5;
    let accent = ui.ctx.theme.accent;
    for (i, a) in EditAlign::ALL.iter().enumerate() {
        let r = Rect::from_min_size(vec2(x0 + i as f32 * (side + gap), row.min.y + 2.0), Vec2::splat(side));
        let res = ui.interact(ui.make_id(("edit align", i)), r, Sense::Click);
        ui.ctx.focusable(res.id);
        if res.clicked {
            ui.ctx.haptic(Feel::Tap);
            chosen = Some(Format::Align(*a));
        }
        if let Some(n) = ui.access(res.id, rust_glass::accessibility::Role::RadioButton, r) {
            n.label(a.label());
            if *a == current {
                n.selected(true);
            }
        }
        let k = flat_press(ui.ctx, &res);
        let on = ui.ctx.animate_bool(res.id.with("on"), *a == current, Tuning::SMOOTH);
        let disc = r.scale_from_center(k, k);
        ui.painter().fill(disc, Corner::Capsule, accent.fade(on));
        let ink = ui.surface.text_color().lerp(Color::WHITE, on);
        face_draw(ui, disc.center(), 24.0 * k, Face::Align(align_code(*a)), ink);
    }
    ui.space(2.0);
    chosen
}

/// The [`Face::Align`] code of an alignment.
pub fn align_code(a: EditAlign) -> u8 {
    match a {
        EditAlign::Left => 0,
        EditAlign::Center => 1,
        EditAlign::Right => 2,
        EditAlign::Justify => 3,
    }
}

/// None, bullet, dash, 1., a., A., i.: seven buttons in a row, the current one
/// in the accent.
pub fn list(ui: &mut Ui, current: ListStyle) -> Option<Format> {
    title(ui, "List");
    let mut chosen = None;
    let width = ui.available_width();
    let row = ui.allocate(vec2(width, 44.0));
    let n = ListStyle::ALL.len() as f32;
    let (side, gap) = (36.0, 4.0);
    let x0 = row.center().x - (side * n + gap * (n - 1.0)) * 0.5;
    let accent = ui.ctx.theme.accent;
    for (i, l) in ListStyle::ALL.iter().enumerate() {
        let r = Rect::from_min_size(vec2(x0 + i as f32 * (side + gap), row.min.y + 2.0), vec2(side, 40.0));
        let res = ui.interact(ui.make_id(("edit list", i)), r, Sense::Click);
        ui.ctx.focusable(res.id);
        if res.clicked {
            ui.ctx.haptic(Feel::Tap);
            chosen = Some(Format::List(*l));
        }
        if let Some(a) = ui.access(res.id, rust_glass::accessibility::Role::RadioButton, r) {
            a.label(l.label());
            if *l == current {
                a.selected(true);
            }
        }
        let k = flat_press(ui.ctx, &res);
        let on = ui.ctx.animate_bool(res.id.with("on"), *l == current, Tuning::SMOOTH);
        let cell = r.scale_from_center(k, k);
        let ink = ui.surface.text_color().lerp(accent, on);
        let weight = if *l == current { Weight::Semibold } else { Weight::Regular };
        let size = if matches!(l, ListStyle::None) { 13.0 } else { 17.0 };
        let t = ui.layout_text(l.face(), &TextStyle::new(size).weight(weight));
        ui.painter().text_centered(cell, &t, ink, 1.0);
    }
    ui.space(2.0);
    chosen
}
