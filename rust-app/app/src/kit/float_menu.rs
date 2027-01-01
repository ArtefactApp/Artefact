//! iOS's context menu of a long press: the screen blurs and dims, what was
//! held lifts off it, and a frosted menu stands under (or over) it. Open while
//! the popup of its id is.

use rust_glass::input::Key;
use rust_glass::prelude::*;
use rust_glass::material::Material;

const ROUND: f32 = 34.0;
const GAP: f32 = 10.0;
const EDGE: f32 = 10.0;
const PAD: f32 = 8.0;
/// How far the held card grows as it lifts.
const LIFT: f32 = 1.04;

/// Draws the menu of popup `id` for what stands at `target`. `preview` draws
/// the held thing again at the rectangle it is given, above the blur; `rows`
/// are the menu's. Call every frame.
pub fn show<T>(
    ctx: &mut Context,
    id: Id,
    target: Rect,
    width: f32,
    state: &mut T,
    preview: impl FnOnce(&mut Ui, Rect, &mut T),
    rows: impl FnOnce(&mut Ui, &mut T),
) {
    let open = ctx.popup_open(id);
    let t = ctx.animate_bool(id.with("float"), open, Tuning::new(0.32, 0.86)).clamp(0.0, 1.0);
    if !open && t < 0.01 {
        return;
    }
    // The page under it holds still as one picture while it is up.
    ctx.hold_under();
    let screen = ctx.screen;
    let area = ctx.usable_area();
    let tall: f32 = ctx.get(id.with("tall"));
    let high = if tall > 0.0 { tall } else { 320.0 };
    let width = width.min(area.width() - EDGE * 2.0);

    // The card and its menu must both fit: the card shrinks if it must, and
    // moves as little as it can.
    let room = (area.height() - EDGE * 2.0 - GAP - high).max(90.0);
    let fit = (room / target.height()).min(LIFT).min((area.width() - EDGE * 2.0) / target.width());
    let size = target.size() * fit;
    let left_half = target.center().x < screen.center().x;
    let x = (target.center().x - size.x * 0.5).clamp(area.min.x + EDGE, area.max.x - EDGE - size.x);
    let y = (target.center().y - size.y * 0.5)
        .clamp(area.min.y + EDGE, (area.max.y - EDGE - high - GAP - size.y).max(area.min.y + EDGE));
    let lifted = Rect::from_min_size(vec2(x, y), size);
    let card = Rect { min: target.min.lerp(lifted.min, t), max: target.max.lerp(lifted.max, t) };
    // Its menu lines up with the side of the screen the card is on.
    let mx = if left_half { lifted.min.x } else { lifted.max.x - width };
    let mx = mx.clamp(area.min.x + EDGE, area.max.x - EDGE - width);
    let rest = Rect::from_min_size(vec2(mx, lifted.max.y + GAP), vec2(width, high));
    // It unfolds from the card's corner.
    let from = vec2(if left_half { rest.min.x } else { rest.max.x }, rest.min.y);
    let k = 0.82 + 0.18 * t;
    let menu = Rect { min: from + (rest.min - from) * k, max: from + (rest.max - from) * k };

    let layer = ctx.layer(id.with("float layer"), Order::Popup);
    let dark = ctx.theme.dark;
    let material = ctx.theme.menu;
    let mut ui = Ui::new(ctx, layer, id.with("float"), screen);
    // The blur comes in whole and fades, not growing: a radius growing on
    // every frame read the page again into deeper levels on every frame.
    ui.painter().glass(&Glass::new(screen, 0.0, Material::blur(16.0)).presence(t));
    ui.painter().fill(screen, 0.0, Color::black(if dark { 0.34 } else { 0.18 } * t));
    // A tap anywhere else, or Back, puts it away.
    let away = ui.interact(id.with("away"), if open { screen } else { Rect::NOTHING }, Sense::Click);
    if open && (away.clicked || ui.ctx.input.take_key(Key::Escape)) {
        ui.ctx.set_popup(id, false);
    }
    // The menu itself is not "elsewhere".
    let _ = ui.interact(id.with("panel"), if open { menu } else { Rect::NOTHING }, Sense::Click);

    {
        let mut held = Ui::new(&mut *ui.ctx, layer, id.with("preview"), screen);
        held.painter().shadow(card.translate(vec2(0.0, 10.0)), 26.0, 30.0, Color::black(0.26 * t));
        preview(&mut held, card, state);
    }

    let mut glass = Glass::new(menu, Corner::Apple(ROUND), material).presence(t);
    let look = ui.ctx.prepare_glass(id.with("glass"), &mut glass, true);
    ui.painter().glass(&glass);

    let inner = Rect::from_min_size(menu.min + Vec2::splat(PAD), vec2(width - PAD * 2.0, screen.height()));
    let mut list = Ui::new(&mut *ui.ctx, layer, id.with("rows"), inner);
    list.surface = look.surface();
    list.opacity = t;
    list.spacing = 0.0;
    rows(&mut list, state);
    let used = list.next_pos().y - inner.min.y + PAD * 2.0;
    if (used - tall).abs() > 0.5 {
        list.ctx.set(id.with("tall"), used);
        list.ctx.request_repaint();
    }
}
