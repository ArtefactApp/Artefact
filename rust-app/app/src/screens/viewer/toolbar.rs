//! The glass of a page tool that the viewer runs itself (Measure, Add link):
//! a Done button and the tool's name on top, and a place for its own row at
//! the bottom. Both fade and rise in.

use rust_glass::accessibility::Role;
use rust_glass::prelude::*;
use rust_glass::widgets::press::PressEffect;

use super::bars::{BUTTON, SIDE, TOP_H};
use super::icons::{self, Glyph};

/// How far the chrome has come in.
pub fn entrance(ctx: &mut Context, key: &str, on: bool) -> f32 {
    ctx.animate_bool(Id::new(("viewer tool chrome", key)), on, Tuning::new(0.24, 1.0))
}

/// The top row: Done and the title. True when Done was tapped.
pub fn top(ctx: &mut Context, area: Rect, t: f32, key: &str, title: &str) -> bool {
    let id = Id::new(("viewer tool top", key));
    let layer = ctx.layer(id, Order::Bar);
    let row = Rect::from_min_size(area.min - vec2(0.0, 10.0 * (1.0 - t)), vec2(area.width(), TOP_H));
    let mut ui = Ui::new(ctx, layer, id, row);
    let done = Rect::from_center_size(vec2(row.min.x + SIDE + BUTTON * 0.5, row.center().y), Vec2::splat(BUTTON));
    let bid = id.with("done");
    let r = ui.interact(bid, done, Sense::Click);
    let gel = PressEffect::update(ui.ctx, &r, 1.0);
    if r.clicked {
        ui.ctx.haptic(Feel::Tap);
    }
    if let Some(n) = ui.access(bid, Role::Button, done) {
        n.label("Done");
    }
    let mut g = Glass::new(gel.rect, Corner::Capsule, ui.ctx.theme.regular).presence(t);
    let look = ui.ctx.prepare_glass(bid, &mut g, true);
    gel.apply(&mut g);
    ui.painter().glass(&g);
    icons::draw(&mut ui, gel.rect.center(), 20.0 * gel.scale, Glyph::Check, look.surface().text_color().fade(t), 0.0);

    let l = ui.layout_text(title, &TextStyle::new(16.0).weight(Weight::Bold));
    let pill = Rect::from_center_size(vec2(row.center().x, row.center().y), vec2(l.size.x + 40.0, 40.0));
    let mut g = Glass::new(pill, Corner::Capsule, ui.ctx.theme.regular).presence(t);
    let look = ui.ctx.prepare_glass(id.with("title"), &mut g, true);
    ui.painter().glass(&g);
    ui.painter().text(pill.center() - l.size * 0.5, &l, look.surface().text_color().fade(t));
    r.clicked
}

/// A glass capsule at the bottom, `width` by `height`, with `f` inside.
pub fn bottom(ctx: &mut Context, area: Rect, t: f32, key: &str, width: f32, height: f32, f: impl FnOnce(&mut Ui)) {
    let id = Id::new(("viewer tool bottom", key));
    let layer = ctx.layer(id, Order::Bar);
    let width = width.min(area.width() - 24.0);
    let r = Rect::from_min_size(
        vec2(area.center().x - width * 0.5, area.max.y - height - 12.0 + 16.0 * (1.0 - t)),
        vec2(width, height),
    );
    let mut ui = Ui::new(ctx, layer, id, r);
    let mut g = Glass::new(r, Corner::Radius(26.0), ui.ctx.theme.regular).presence(t);
    let look = ui.ctx.prepare_glass(id, &mut g, true);
    ui.painter().glass(&g);
    ui.surface = look.surface();
    let mut inner = Ui::new(ui.ctx, layer, id.with("row"), r.shrink2(vec2(8.0, 8.0)));
    inner.surface = look.surface();
    inner.opacity = t;
    f(&mut inner);
}
