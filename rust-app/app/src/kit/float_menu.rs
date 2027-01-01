//! A menu that floats beside what was long pressed: it fades in where it
//! stands, with no morph. Open while the popup of its id is.

use rust_glass::input::Key;
use rust_glass::prelude::*;

const ROUND: f32 = 26.0;
const GAP: f32 = 8.0;
const PAD: f32 = 6.0;

/// Draws the menu of popup `id` beside `target`. Call every frame.
pub fn show(ctx: &mut Context, id: Id, target: Rect, width: f32, f: impl FnOnce(&mut Ui)) {
    let open = ctx.popup_open(id);
    let t = ctx.animate_bool(id.with("float"), open, Tuning::new(0.2, 1.0)).clamp(0.0, 1.0);
    if !open && t < 0.01 {
        return;
    }
    let screen = ctx.screen;
    let area = ctx.usable_area();
    let tall: f32 = ctx.get(id.with("tall"));
    let high = if tall > 0.0 { tall } else { 300.0 };
    // To the side that has room, else over the far side of the card.
    let (right, left) = (target.max.x + GAP, target.min.x - GAP - width);
    let x = if right + width <= area.max.x - GAP {
        right
    } else if left >= area.min.x + GAP {
        left
    } else if target.center().x < screen.center().x {
        area.max.x - GAP - width
    } else {
        area.min.x + GAP
    };
    let y = target.min.y.min(area.max.y - GAP - high).max(area.min.y + GAP);
    let rest = Rect::from_min_size(vec2(x, y), vec2(width, high));
    let rect = rest.scale_from_center(0.96 + 0.04 * t, 0.96 + 0.04 * t);

    let layer = ctx.layer(id.with("float layer"), Order::Popup);
    let material = ctx.theme.menu;
    let mut ui = Ui::new(ctx, layer, id.with("float"), screen);
    // A tap anywhere else, or Back, puts it away.
    let away = ui.interact(id.with("away"), if open { screen } else { Rect::NOTHING }, Sense::Click);
    if open && (away.clicked || ui.ctx.input.take_key(Key::Escape)) {
        ui.ctx.set_popup(id, false);
    }
    // The panel itself is not "elsewhere".
    let _ = ui.interact(id.with("panel"), if open { rect } else { Rect::NOTHING }, Sense::Click);
    let mut glass = Glass::new(rect, ROUND, material).presence(t);
    let look = ui.ctx.prepare_glass(id.with("glass"), &mut glass, true);
    ui.painter().glass(&glass);

    let inner = Rect::from_min_size(rect.min + Vec2::splat(PAD), vec2(width - PAD * 2.0, screen.height()));
    let mut rows = Ui::new(&mut *ui.ctx, layer, id.with("rows"), inner);
    rows.surface = look.surface();
    rows.opacity = t;
    rows.spacing = 0.0;
    f(&mut rows);
    let used = rows.next_pos().y - inner.min.y + PAD * 2.0;
    if (used - tall).abs() > 0.5 {
        rows.ctx.set(id.with("tall"), used);
        rows.ctx.request_repaint();
    }
}
