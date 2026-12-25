//! A panel of glass that rises from the foot of the screen and floats over
//! the page without blocking it: the comment panel. It can be pulled down by
//! its grabber to close. (Sheets that block the page and dim it are
//! rust-glass's `sheet`.)

use rust_glass::input::Key;
use rust_glass::prelude::*;
use rust_glass::widgets::press::rubber_band;

/// How a drawer is placed.
pub struct Drawer {
    pub id: Id,
    pub open: bool,
    /// Its height, in points (it fills it).
    pub height: f32,
    /// Space between the foot of the usable area and the drawer.
    pub gap: f32,
    /// The widest it gets.
    pub max_width: f32,
}

/// What the drawer did.
pub struct DrawerOut {
    /// The grabber was pulled down far enough to close it.
    pub pulled: bool,
    /// Where it is now.
    pub rect: Rect,
    /// Escape was pressed.
    pub escape: bool,
}

#[derive(Clone, Copy, Default)]
struct State {
    y: Spring,
    drag: f32,
    tick: bool,
    init: bool,
}

/// Shows the drawer while it is open or leaving; `f` draws its content in
/// the room under the grabber.
pub fn show(ctx: &mut Context, d: &Drawer, f: impl FnOnce(&mut Ui)) -> DrawerOut {
    let mut out = DrawerOut { pulled: false, rect: Rect::NOTHING, escape: false };
    let mut s: State = ctx.get(d.id);
    if !s.init {
        s.y = Spring::new(1.0);
        s.init = true;
    }
    let area = ctx.usable_area();
    let height = d.height.min((area.height() - 16.0).max(120.0));
    let travel = height + 48.0;
    let target = if d.open { s.drag / travel } else { 1.0 };
    let tune = if s.drag != 0.0 {
        Tuning::new(0.08, 1.0)
    } else if d.open {
        Tuning::new(0.34, 0.88)
    } else {
        // Fast, critically damped close so the panel never drags on exit.
        Tuning::new(0.22, 1.0)
    };
    if s.y.step(target, ctx.tuning(tune), ctx.dt) {
        ctx.request_repaint();
    }
    if s.y.value > 0.985 && !d.open {
        s.drag = 0.0;
        ctx.set(d.id, s);
        return out;
    }
    let w = (area.width() - 16.0).min(d.max_width);
    let top = area.max.y - d.gap - 8.0 - height + s.y.value * travel;
    let r = Rect::from_min_size(vec2(area.center().x - w * 0.5, top), vec2(w, height));
    out.rect = r;
    let layer = ctx.layer(d.id, Order::Bar);
    if d.open {
        // The panel takes the touches that land on it.
        ctx.interact(d.id.with("block"), r, Rect::EVERYTHING, layer, Sense::Hover);
    }
    let grip = Rect::from_min_size(r.min, vec2(w, 30.0));
    let gr = ctx.interact(d.id.with("grip"), grip, Rect::EVERYTHING, layer, Sense::Drag);
    if gr.held {
        let dy = ctx.pointer_or(Vec2::ZERO).y - ctx.input.press_origin.y;
        s.drag = if dy < 0.0 { rubber_band(dy, 24.0) } else { dy };
        // Passing the point of no return ticks, once.
        let past = s.drag > height * 0.25;
        if past && !s.tick {
            ctx.haptic(Feel::Tick);
        }
        s.tick = past;
    }
    if gr.released {
        out.pulled = s.drag > height * 0.25;
        s.drag = 0.0;
        s.tick = false;
    }
    let stretch = (-s.y.value * travel).max(0.0);
    let body = Rect { min: r.min, max: vec2(r.max.x, r.max.y + stretch) };
    let presence = (1.0 - s.y.value).clamp(0.0, 1.0);
    let dark = ctx.theme.dark;
    let mut g = Glass::new(body, Corner::Radius(30.0), ctx.theme.thick).presence(presence);
    let a = ctx.prepare_glass(d.id, &mut g, false);
    let mut p = ctx.painter(layer, Rect::EVERYTHING);
    p.glass(&g);
    // Clean frosted wash so PDF text and coloured badges behind the panel never
    // bleed through as smudges.
    let wash = if dark { Color::gray(0.11).fade(0.80) } else { Color::gray(0.98).fade(0.84) };
    p.fill(body, 30.0, wash.fade(presence));
    let grab = a.surface().tertiary_color().fade(presence);
    p.fill(Rect::from_center_size(vec2(r.center().x, r.min.y + 10.0), vec2(36.0, 4.5)), Corner::Capsule, grab);
    let inner = Rect { min: r.min + vec2(0.0, 18.0), max: r.max - vec2(0.0, 8.0) };
    let mut ui = Ui::new(ctx, layer, d.id, inner);
    ui.surface = a.surface();
    ui.opacity = presence;
    ui.clip = body;
    ui.enabled = d.open;
    f(&mut ui);
    if d.open && ctx.input.take_key(Key::Escape) {
        out.escape = true;
    }
    ctx.set(d.id, s);
    out
}
