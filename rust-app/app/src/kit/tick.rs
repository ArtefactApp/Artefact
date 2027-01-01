//! The tick of a list's row, as the Kotlin app's `GlassTick`: a small disc of
//! glass with a ring, filled mint with a white tick once done.

use rust_glass::accessibility::Role;
use rust_glass::prelude::*;

const MINT: Color = Color::hex(0x22C58B);
/// The room the tick takes and can be tapped on.
const SIZE: f32 = 28.0;
const DISC: f32 = 24.0;

/// A tick that flips `on` when tapped. `ring` is the ink of the empty circle.
pub fn check(ui: &mut Ui, on: &mut bool, ring: Color) -> Response {
    let mut r = ui.allocate_response(Vec2::splat(SIZE), Sense::Click);
    ui.ctx.focusable(r.id);
    if r.clicked {
        *on = !*on;
        r.changed = true;
        ui.ctx.haptic(if *on { Feel::ToggleOn } else { Feel::ToggleOff });
    }
    if let Some(n) = ui.access(r.id, Role::CheckBox, r.rect) {
        n.toggled(*on);
    }
    let press = ui.ctx.animate_bool(r.id.with("down"), r.pressed || r.held, Tuning::new(0.18, 1.0));
    let t = ui.ctx.animate_bool(r.id.with("on"), *on, Tuning::new(0.28, 0.85)).clamp(0.0, 1.05);
    let d = Rect::from_center_size(r.rect.center(), Vec2::splat(DISC * (1.0 - 0.08 * press)));
    let flat = crate::kit::clean::on(ui.ctx);
    let liquid = !flat && (ui.ctx.theme.experimental_glass || ui.ctx.theme.legacy_glass);
    if t < 1.0 {
        if liquid {
            let material = ui.ctx.theme.clear;
            ui.glass(r.id.with("glass"), d, Corner::Capsule, material, true);
        } else if !flat {
            let paper = Color::white(if ui.ctx.theme.dark { 0.10 } else { 0.55 });
            ui.painter().fill(d, Corner::Capsule, paper);
        }
        ui.painter().stroke(d, Corner::Capsule, 1.6, ring.fade(0.38 * (1.0 - t)));
    }
    if t > 0.01 {
        let k = t.min(1.0);
        let full = d.scale_from_center(t, t);
        let mut p = ui.painter();
        p.fill(full, Corner::Capsule, MINT.fade(k));
        if !flat {
            // The light on the glass: from the top, and a bright rim.
            p.gradient(full, Corner::Capsule, Color::white(0.34 * k), Color::white(0.0), vec2(0.0, 1.0));
            p.stroke(full, Corner::Capsule, 1.0, Color::white(0.4 * k));
        }
        let (m, s) = (d.center(), t * d.width() / DISC);
        let white = Color::WHITE.fade(k);
        p.line(m + vec2(-5.0, 0.4) * s, m + vec2(-1.5, 4.0) * s, 2.2 * s, white);
        p.line(m + vec2(-1.5, 4.0) * s, m + vec2(5.2, -4.0) * s, 2.2 * s, white);
    }
    r
}
