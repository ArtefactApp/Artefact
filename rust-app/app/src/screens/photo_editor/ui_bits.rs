//! Small controls of the photo editor's bars: the readout, the tool tab, the
//! round tool, the colour dot and the straighten dial. They are drawn on the
//! glass of a bar with that glass's own ink and fill.

use rust_glass::accessibility::Role;
use rust_glass::path::{LineCap, Path, Stroke};
use rust_glass::prelude::*;
use rust_glass::widgets::press::flat_press;

use super::marks::{LEMON, SKY};
use crate::kit::line_icons::{self, Line};

/// The label over a value, in a column `rect` wide: the value is Lemon when lit.
pub fn readout(ui: &mut Ui, rect: Rect, label: &str, value: &str, lit: bool) {
    let name = ui.layout_text(label, &TextStyle::new(11.0).weight(Weight::Medium).truncate(rect.width()));
    let val = ui.layout_text(value, &TextStyle::new(21.0).weight(Weight::Semibold));
    let gap = 1.0;
    let total = name.size.y + gap + val.size.y;
    let top = rect.center().y - total * 0.5;
    let ink = ui.surface.text_color();
    let mut p = ui.painter();
    p.text(vec2(rect.min.x, top), &name, ink.fade(0.66));
    p.text(vec2(rect.min.x, top + name.size.y + gap), &val, if lit { LEMON } else { ink });
}

/// A tool tab of the adjust strip: a capsule with an icon (Sky when chosen),
/// a label, and a Lemon dot when its value is not zero.
pub fn tab(ui: &mut Ui, icon: Line, label: &str, selected: bool, lit: bool, height: f32) -> Response {
    let slot = ui.allocate(vec2(68.0, height));
    let r = ui.interact(ui.make_id(("tool tab", label)), slot, Sense::Click);
    if let Some(n) = ui.access(r.id, Role::Button, slot) {
        n.label(label);
    }
    let sink = flat_press(ui.ctx, &r);
    let ink = ui.surface.text_color();
    let cap = Rect::from_center_size(vec2(slot.center().x, slot.min.y + 4.0 + 17.0 + 3.0), vec2(34.0, 34.0))
        .scale_from_center(sink, sink);
    let mut p = ui.painter();
    if selected {
        p.fill(cap, Corner::Capsule, SKY);
    }
    let icon_color = if selected { Color::WHITE } else { ink.fade(0.82) };
    line_icons::draw(ui, cap.center(), 19.0, icon, icon_color);
    if lit && !selected {
        let dot = Rect::from_center_size(vec2(cap.max.x - 1.0, cap.min.y + 3.0), Vec2::splat(7.0));
        ui.painter().fill(dot, Corner::Capsule, LEMON);
    }
    let weight = if selected { Weight::Semibold } else { Weight::Regular };
    let l = ui.layout_text(label, &TextStyle::new(10.0).weight(weight));
    let c = vec2(slot.center().x, cap.max.y + 4.0 + l.size.y * 0.5);
    let ink = if selected { ink } else { ink.fade(0.62) };
    ui.painter().text_centered(Rect::from_center_size(c, l.size), &l, ink, 1.0);
    r
}

/// A 42 point round tool on glass: an icon, faint while it has nothing to do.
pub fn round_tool(ui: &mut Ui, rect: Rect, icon: Line, enabled: bool, label: &str) -> Response {
    let surf = ui.surface;
    let r = ui.interact(ui.make_id(("round tool", label)), rect, Sense::Click);
    if let Some(n) = ui.access(r.id, Role::Button, rect) {
        n.label(label);
    }
    let sink = if enabled { flat_press(ui.ctx, &r) } else { 1.0 };
    let shown = rect.scale_from_center(sink, sink);
    let ink = surf.text_color();
    ui.painter().fill(shown, Corner::Capsule, surf.fill_color().fade(if enabled { 1.0 } else { 0.5 }));
    line_icons::draw(ui, shown.center(), 19.0, icon, ink.fade(if enabled { 1.0 } else { 0.35 }));
    if r.clicked && enabled {
        ui.ctx.haptic(Feel::Tap);
    }
    r
}

/// A colour dot of the pen row: bigger when chosen, with a ring.
pub fn dot_row(ui: &mut Ui, color: Color, on: bool, small: f32, big: f32, height: f32, i: usize) -> Response {
    let slot = ui.allocate(vec2(big + 4.0, height));
    let r = ui.interact(ui.make_id(("pen dot", i)), slot, Sense::Click);
    let sink = flat_press(ui.ctx, &r);
    let size = if on { big } else { small } * sink;
    let dot = Rect::from_center_size(slot.center(), Vec2::splat(size));
    let mut p = ui.painter();
    p.fill(dot, Corner::Capsule, color);
    if on {
        p.stroke(dot, Corner::Capsule, 2.0, Color::WHITE);
    } else {
        p.stroke(dot, Corner::Capsule, 1.0, Color::rgba(0.0, 0.0, 0.0, 0.25));
    }
    r
}

/// The straighten dial: a ruler that slides under a fixed needle.
pub struct Dial<'a> {
    angle: &'a mut f32,
    whole: &'a mut i32,
}

/// Points per degree.
const PER_DEGREE: f32 = 9.0;

impl<'a> Dial<'a> {
    pub fn new(angle: &'a mut f32, whole: &'a mut i32) -> Self {
        Self { angle, whole }
    }

    /// Draws the dial in `rect` and takes its drag. Returns `true` when the
    /// angle changed.
    pub fn show(self, ui: &mut Ui, rect: Rect) -> bool {
        let id = ui.make_id("straighten dial");
        let r = ui.interact(id, rect, Sense::Drag);
        // Up or down, a finger scrolls the page instead.
        ui.ctx.drags_sideways(id);
        if let Some(n) = ui.access(id, Role::Slider, rect) {
            n.label(crate::i18n::tr("photo_straighten"));
        }
        let mut changed = false;
        let before = *self.angle;
        if r.held && r.delta.x != 0.0 {
            let mut a = (*self.angle - r.delta.x / PER_DEGREE).clamp(-45.0, 45.0);
            // Sticks to zero inside 0.6 degrees, else to tenths.
            a = if a.abs() < 0.6 { 0.0 } else { (a * 10.0).round() / 10.0 };
            *self.angle = a;
        }
        if r.double_clicked && *self.angle != 0.0 {
            *self.angle = 0.0;
            ui.ctx.haptic(Feel::Tap);
        }
        if (*self.angle - before).abs() > 1e-4 {
            changed = true;
            // A tick for each whole degree crossed; a tap on reaching or leaving zero.
            let w = self.angle.round() as i32;
            if w != *self.whole {
                let zero = w == 0 || *self.whole == 0;
                ui.ctx.haptic(if zero { Feel::Tap } else { Feel::Tick });
                *self.whole = w;
            }
        }
        // The ruler.
        let ink = ui.surface.text_color();
        let cx = rect.center().x;
        let mid = rect.center().y;
        let a = *self.angle;
        let first = (a - cx / PER_DEGREE - 1.0).floor().max(-45.0) as i32;
        let last = (a + (rect.width() - cx + rect.min.x) / PER_DEGREE + 1.0).ceil().min(45.0) as i32;
        // Ticks fade towards the ends.
        for d in first..=last {
            if d == 0 {
                continue;
            }
            let x = cx + (d as f32 - a) * PER_DEGREE;
            if x < rect.min.x || x > rect.max.x {
                continue;
            }
            let k = 1.0 - ((x - cx).abs() / (rect.width() * 0.5)).clamp(0.0, 1.0);
            let (h, w, alpha) = if d % 5 == 0 { (15.0, 1.6, 0.85) } else { (8.0, 1.1, 0.45) };
            ui.painter().line(vec2(x, mid - h * 0.5), vec2(x, mid + h * 0.5), w, ink.fade(alpha * k));
        }
        // Zero, in Lemon.
        let zx = cx + (0.0 - a) * PER_DEGREE;
        if zx > rect.min.x && zx < rect.max.x {
            let k = 1.0 - ((zx - cx).abs() / (rect.width() * 0.5)).clamp(0.0, 1.0);
            let mut zero = Path::new();
            zero.move_to(vec2(zx, mid - 11.0)).line_to(vec2(zx, mid + 11.0));
            ui.painter().stroke_path(&zero, &Stroke::new(1.6).cap(LineCap::Round), LEMON.fade(k.max(0.2)));
        }
        // The needle and its dot.
        let mut needle = Path::new();
        needle.move_to(vec2(cx, mid - 15.0)).line_to(vec2(cx, mid + 15.0));
        ui.painter().stroke_path(&needle, &Stroke::new(3.0).cap(LineCap::Round), SKY);
        ui.painter().fill(
            Rect::from_center_size(vec2(cx, mid - 18.0), Vec2::splat(6.0)),
            Corner::Capsule,
            SKY,
        );
        changed
    }
}
