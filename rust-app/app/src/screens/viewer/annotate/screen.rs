//! The frame of a full screen over the viewer: a header with Cancel, a title
//! and a primary action, over the app's sky. The signature pad, signing with
//! a digital ID and creating an ID are in it.

use rust_glass::prelude::*;

/// The header of a screen.
pub struct Header<'a> {
    pub title: &'a str,
    pub left: &'a str,
    pub right: &'a str,
    pub right_enabled: bool,
}

/// What the header did.
#[derive(Default)]
pub struct FrameOut {
    pub left: bool,
    pub right: bool,
}

/// A screen that rises over everything while `open` and falls away after.
/// `body` draws under the header, in the room of the safe area. Returns what
/// the header did, or `None` while it is not shown.
pub fn frame(
    ctx: &mut Context,
    id: Id,
    open: bool,
    h: &Header,
    body: impl FnOnce(&mut Ui),
) -> Option<FrameOut> {
    let t = ctx.animate(id.with("rise"), open as u32 as f32, Tuning::new(0.38, 0.9));
    if !open && t < 0.004 {
        return None;
    }
    let screen = ctx.screen;
    let usable = ctx.usable_area();
    let layer = ctx.layer(id, Order::Modal);
    ctx.interact(id.with("block"), screen, Rect::EVERYTHING, layer, Sense::Hover);
    let dark = ctx.theme.dark;
    let k = t.clamp(0.0, 1.0);
    {
        let (a, b) = if dark {
            (Color::rgb(0.07, 0.08, 0.18), Color::rgb(0.13, 0.09, 0.23))
        } else {
            (Color::rgb(0.82, 0.86, 0.96), Color::rgb(0.76, 0.78, 0.94))
        };
        let mut p = ctx.painter(layer, screen.expand(64.0));
        p.opacity = k;
        p.gradient(screen.expand(64.0), 0.0, a, b, vec2(0.3, 1.0));
    }
    let rect = Rect { min: usable.min + vec2(0.0, (1.0 - t) * 40.0), max: usable.max };
    let mut ui = Ui::new(ctx, layer, id, rect);
    ui.surface = Surface::Content { dark };
    ui.opacity = k;
    let mut out = FrameOut::default();
    // Cancel, the title, the primary action.
    let row = ui.allocate(vec2(ui.available_width(), 56.0));
    let ink = ui.surface.text_color();
    let accent = ui.ctx.theme.accent;
    let left = ui.layout_text(h.left, &TextStyle::new(17.0).weight(Weight::Medium));
    let lr = Rect::from_min_size(row.min + vec2(8.0, 6.0), vec2(left.size.x + 28.0, 44.0));
    let lres = ui.interact(id.with("left"), lr, Sense::Click);
    out.left = lres.clicked;
    let right = ui.layout_text(h.right, &TextStyle::new(17.0).weight(Weight::Semibold));
    let rr = Rect::from_min_size(
        vec2(row.max.x - 8.0 - right.size.x - 28.0, row.min.y + 6.0),
        vec2(right.size.x + 28.0, 44.0),
    );
    let rres = ui.interact(id.with("right"), rr, Sense::Click);
    out.right = rres.clicked && h.right_enabled;
    let title = ui.layout_text(
        h.title,
        &TextStyle::new(17.0)
            .weight(Weight::Semibold)
            .truncate((row.width() - 2.0 * (right.size.x.max(left.size.x) + 40.0)).max(60.0)),
    );
    {
        let mut p = ui.painter();
        p.text(
            vec2(lr.min.x + 14.0, row.center().y - left.size.y * 0.5),
            &left,
            ink.fade(if lres.held { 0.5 } else { 1.0 }),
        );
        p.text(vec2(row.center().x - title.size.x * 0.5, row.center().y - title.size.y * 0.5), &title, ink);
        let c = accent.fade(if h.right_enabled { if rres.held { 0.6 } else { 1.0 } } else { 0.35 });
        p.text(vec2(rr.min.x + 14.0, row.center().y - right.size.y * 0.5), &right, c);
    }
    if let Some(n) = ui.access(lres.id, rust_glass::accessibility::Role::Button, lr) {
        n.label(h.left);
    }
    if let Some(n) = ui.access(rres.id, rust_glass::accessibility::Role::Button, rr) {
        n.label(h.right);
    }
    body(&mut ui);
    Some(out)
}
