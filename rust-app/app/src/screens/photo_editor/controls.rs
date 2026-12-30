//! The small controls of the editor's foot: the tick ruler, the round setting
//! buttons, the chips and the colour dots. They sit on the flat ground beside
//! the picture, so they are plain fills, never glass.

use rust_glass::accessibility::Role;
use rust_glass::path::{LineCap, Path, Stroke};
use rust_glass::prelude::*;
use rust_glass::widgets::press::flat_press;

use super::marks::{LEMON, SKY};
use crate::kit::line_icons::{self, Line};

/// The ink of words and symbols on the editor's ground.
pub fn ink(dark: bool) -> Color {
    if dark { Color::WHITE } else { Color::rgb(0.07, 0.07, 0.08) }
}

/// The fill of a flat button on the editor's ground.
pub fn fill(dark: bool) -> Color {
    if dark { Color::white(0.14) } else { Color::black(0.065) }
}

/// Lemon reads on black; on white it is deepened.
pub fn lit(dark: bool) -> Color {
    if dark { LEMON } else { Color::rgb(0.82, 0.55, 0.0) }
}

/// What a [`ruler`] measures.
#[derive(Clone, Copy)]
pub struct Scale {
    pub min: f32,
    pub max: f32,
    /// The value between two ticks; every fifth is longer.
    pub tick: f32,
    /// Points between two ticks.
    pub gap: f32,
    /// Values this close to zero are zero (where zero is inside the range).
    pub snap: f32,
}

impl Scale {
    /// A scale over `min..max` with forty ticks, as the adjustments'.
    pub fn over(min: f32, max: f32) -> Self {
        let span = max - min;
        Self { min, max, tick: span / 40.0, gap: 8.0, snap: if min < 0.0 { span * 0.012 } else { 0.0 } }
    }
}

/// A ruler of ticks that slides under a fixed needle, as Photos'. Dragging it
/// left raises the value; it ticks under the finger and a double tap puts it
/// back to zero. Returns `true` when the value changed.
pub fn ruler(ui: &mut Ui, key: &str, rect: Rect, value: &mut f32, s: Scale, label: &str) -> bool {
    let id = ui.make_id(("photo ruler", key));
    let r = ui.interact(id, rect, Sense::Drag);
    // Up or down, a finger is not the ruler's.
    ui.ctx.drags_sideways(id);
    if let Some(n) = ui.access(id, Role::Slider, rect) {
        n.label(label);
    }
    let per_point = s.tick / s.gap;
    let before = *value;
    // Where the finger has really brought it: the snap to zero is only shown,
    // so a slow drag still gets past it.
    let raw_key = id.with("raw");
    let mut raw: Option<f32> = ui.ctx.get(raw_key);
    if r.held && r.delta.x != 0.0 {
        let next = (raw.unwrap_or(*value) - r.delta.x * per_point).clamp(s.min, s.max);
        raw = Some(next);
        *value = if next.abs() < s.snap { 0.0 } else { next };
    }
    if !r.held {
        raw = None;
    }
    ui.ctx.set(raw_key, raw);
    if r.double_clicked && *value != 0.0 {
        *value = 0.0;
    }
    if *value != before {
        let zero = s.min < 0.0 && (*value == 0.0 || (before < 0.0) != (*value < 0.0));
        if zero {
            ui.ctx.haptic(Feel::Tap);
        } else if (before / s.tick).floor() != (*value / s.tick).floor() {
            ui.ctx.haptic(Feel::Tick);
        }
    }

    let dark = ui.ctx.theme.dark;
    let color = ink(dark);
    let (cx, mid, half) = (rect.center().x, rect.center().y, rect.width() * 0.5);
    let at = |v: f32| cx + (v - *value) / per_point;
    let fade = |x: f32| (1.0 - ((x - cx).abs() / half)).clamp(0.0, 1.0).powf(0.6);
    let first = (((*value - half * per_point).max(s.min)) / s.tick).ceil() as i32;
    let last = (((*value + half * per_point).min(s.max)) / s.tick).floor() as i32;
    let mut p = ui.painter();
    for k in first..=last {
        let x = at(k as f32 * s.tick);
        if x < rect.min.x || x > rect.max.x {
            continue;
        }
        let (h, w, a) = if k % 5 == 0 { (16.0, 1.5, 0.8) } else { (9.0, 1.0, 0.4) };
        p.line(vec2(x, mid - h * 0.5), vec2(x, mid + h * 0.5), w, color.fade(a * fade(x)));
    }
    // Zero wears a dot.
    let zx = at(0.0);
    if s.min <= 0.0 && zx > rect.min.x && zx < rect.max.x {
        let dot = Rect::from_center_size(vec2(zx, mid - 14.0), Vec2::splat(5.0));
        p.fill(dot, Corner::Capsule, color.fade(fade(zx).max(0.3)));
    }
    let mut needle = Path::new();
    needle.move_to(vec2(cx, mid - 12.0)).line_to(vec2(cx, mid + 12.0));
    p.stroke_path(&needle, &Stroke::new(2.5).cap(LineCap::Round), lit(dark));
    *value != before
}

/// The size of a round setting button.
pub const DISC: f32 = 46.0;

/// A round setting button of the strip: its symbol, or its value while it is
/// the chosen one, and a ring that fills with how far it is from zero.
/// `amount` is -1 to 1.
pub fn dial_disc(
    ui: &mut Ui,
    icon: Line,
    label: &str,
    selected: bool,
    amount: f32,
    value: &str,
    height: f32,
) -> Response {
    let slot = ui.allocate(vec2(DISC, height));
    let r = ui.interact(ui.make_id(("setting", label)), slot, Sense::Click);
    if let Some(n) = ui.access(r.id, Role::Button, slot) {
        n.label(label);
        if selected {
            n.selected(true);
        }
    }
    let sink = flat_press(ui.ctx, &r);
    let dark = ui.ctx.theme.dark;
    let c = slot.center();
    let disc = Rect::from_center_size(c, Vec2::splat(DISC * sink));
    let radius = (DISC * 0.5 - 1.25) * sink;
    let mut p = ui.painter();
    p.fill(disc, Corner::Capsule, fill(dark).fade(if selected { 0.5 } else { 1.0 }));
    if selected {
        let mut ring = Path::new();
        ring.circle(c, radius);
        p.stroke_path(&ring, &Stroke::new(1.5), ink(dark).fade(0.28));
    }
    if amount != 0.0 {
        // From the top, clockwise for more and the other way for less.
        let mut arc = Path::new();
        arc.arc(c, radius, -std::f32::consts::FRAC_PI_2, amount.clamp(-1.0, 1.0) * std::f32::consts::TAU);
        p.stroke_path(&arc, &Stroke::new(2.5).cap(LineCap::Round), lit(dark));
    }
    if selected {
        let l = ui.layout_text(value, &TextStyle::new(13.0).weight(Weight::Semibold));
        let color = if amount != 0.0 { lit(dark) } else { ink(dark) };
        ui.painter().text_centered(disc, &l, color, sink);
    } else {
        line_icons::draw(ui, c, 20.0 * sink, icon, ink(dark));
    }
    r
}

/// A flat round button: a symbol in `color`.
pub fn disc(ui: &mut Ui, rect: Rect, icon: Line, color: Color, label: &str) -> Response {
    let r = ui.interact(ui.make_id(("photo disc", label)), rect, Sense::Click);
    if let Some(n) = ui.access(r.id, Role::Button, rect) {
        n.label(label);
    }
    let sink = flat_press(ui.ctx, &r);
    if r.clicked {
        ui.ctx.haptic(Feel::Tap);
    }
    let shown = rect.scale_from_center(sink, sink);
    let under = fill(ui.ctx.theme.dark);
    ui.painter().fill(shown, Corner::Capsule, under);
    line_icons::draw(ui, shown.center(), 19.0 * sink, icon, color);
    r
}

/// The height of a chip.
pub const CHIP: f32 = 36.0;

/// How wide a chip with `label` is, with or without a symbol.
pub fn chip_width(ui: &mut Ui, label: &str, icon: bool) -> f32 {
    let l = ui.layout_text(label, &TextStyle::new(13.0).weight(Weight::Semibold));
    l.size.x + 28.0 + if icon { 22.0 } else { 0.0 }
}

/// A chip at `rect`: a word, maybe after a symbol; filled with Sky when on.
pub fn chip(ui: &mut Ui, rect: Rect, label: &str, icon: Option<Line>, on: bool) -> Response {
    let r = ui.interact(ui.make_id(("photo chip", label)), rect, Sense::Click);
    if let Some(n) = ui.access(r.id, Role::Button, rect) {
        n.label(label);
        if on {
            n.selected(true);
        }
    }
    let sink = flat_press(ui.ctx, &r);
    let dark = ui.ctx.theme.dark;
    let shown = rect.scale_from_center(sink, sink);
    let color = if on { Color::WHITE } else { ink(dark) };
    ui.painter().fill(shown, Corner::Capsule, if on { SKY } else { fill(dark) });
    let l = ui.layout_text(label, &TextStyle::new(13.0).weight(Weight::Semibold));
    match icon {
        Some(icon) => {
            line_icons::draw(ui, vec2(shown.min.x + 14.0 + 8.0, shown.center().y), 16.0, icon, color);
            ui.painter().text(vec2(shown.min.x + 14.0 + 22.0, shown.center().y - l.size.y * 0.5), &l, color);
        }
        None => ui.painter().text_centered(shown, &l, color, 1.0),
    }
    r
}

/// A colour dot with a ring round it when it is the one in use.
pub fn dot(ui: &mut Ui, color: Color, on: bool, height: f32, i: usize) -> Response {
    let slot = ui.allocate(vec2(36.0, height));
    let r = ui.interact(ui.make_id(("photo dot", i)), slot, Sense::Click);
    if let Some(n) = ui.access(r.id, Role::Button, slot) {
        n.label(crate::i18n::tr("photo_draw"));
        if on {
            n.selected(true);
        }
    }
    let sink = flat_press(ui.ctx, &r);
    let dark = ui.ctx.theme.dark;
    let c = slot.center();
    let mut p = ui.painter();
    let d = if on { 22.0 } else { 26.0 } * sink;
    let face = Rect::from_center_size(c, Vec2::splat(d));
    p.fill(face, Corner::Capsule, color);
    // A hairline, so white shows on white and black on black.
    p.stroke(face, Corner::Capsule, 1.0, ink(dark).fade(0.25));
    if on {
        p.stroke(Rect::from_center_size(c, Vec2::splat(32.0 * sink)), Corner::Capsule, 2.0, ink(dark));
    }
    r
}
