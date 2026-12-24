//! What a keyboard and a mouse add to the viewer: Ctrl + and Ctrl - zoom,
//! Ctrl P prints, Page Up and Page Down turn pages, and on a desktop two
//! round zoom buttons sit at the lower right.

use rust_glass::input::Key;
use rust_glass::prelude::*;

use super::bars;
use super::canvas::{Canvas, MAX_ZOOM};
use super::quick;

/// What a key asked of the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shortcut {
    None,
    Print,
}

/// Takes the viewer's keyboard shortcuts. Call only while the pages show and
/// nothing is taking typed text.
pub fn keys(ctx: &mut Context, canvas: &mut Canvas) -> Shortcut {
    let pressed: Vec<(Key, bool)> = ctx.input.keys.iter().map(|(k, m)| (*k, m.ctrl || m.command)).collect();
    let mut out = Shortcut::None;
    for (key, ctrl) in pressed {
        match (key, ctrl) {
            (Key::Char('+'), true) | (Key::Char('='), true) => {
                ctx.input.take_key(key);
                canvas.zoom_step(ctx, 1);
            }
            (Key::Char('-'), true) => {
                ctx.input.take_key(key);
                canvas.zoom_step(ctx, -1);
            }
            (Key::Char('p'), true) => {
                ctx.input.take_key(key);
                out = Shortcut::Print;
            }
            (Key::PageDown, false) => {
                ctx.input.take_key(key);
                let p = (canvas.current_page() + 1).min(canvas.page_count().saturating_sub(1));
                canvas.go_to_page(p);
            }
            (Key::PageUp, false) => {
                ctx.input.take_key(key);
                canvas.go_to_page(canvas.current_page().saturating_sub(1));
            }
            _ => {}
        }
    }
    out
}

/// How long the buttons stay after the mouse was near them.
const STAY: f64 = 2.5;
/// The corner a mouse brings them up from.
const CORNER: Vec2 = Vec2 { x: 100.0, y: 172.0 };

/// Zoom in over zoom out, at the lower right, on a desktop (no touch screen).
/// They show with the bars, and for a moment when the mouse comes to the
/// corner.
pub fn zoom_buttons(ctx: &mut Context, area: Rect, bars_shown: f32, canvas: &mut Canvas) {
    if ctx.input.touch {
        return;
    }
    let screen = ctx.screen;
    let near = ctx.input.pointer.is_some_and(|p| p.x > screen.max.x - CORNER.x && p.y > screen.max.y - CORNER.y);
    let key = Id::new("viewer zoom buttons seen");
    let mut seen: f64 = ctx.try_get::<f64>(key).unwrap_or(f64::NEG_INFINITY);
    if near {
        seen = ctx.time;
        ctx.set(key, seen);
    }
    let on = bars_shown > 0.5 || ctx.time - seen < STAY;
    if on && !near && bars_shown <= 0.5 {
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(STAY - (ctx.time - seen) + 0.01));
    }
    let a = ctx.animate_bool(Id::new("viewer zoom buttons"), on, Tuning::new(0.2, 1.0));
    if a < 0.01 {
        return;
    }
    let size = bars::BUTTON;
    let lift = if bars_shown > 0.5 { quick::DOCK_H + 14.0 } else { 24.0 };
    let x = screen.max.x - 50.0 - size;
    let y1 = area.max.y - lift - size;
    let y0 = y1 - 9.0 - size;
    let id = Id::new("viewer zoom");
    let layer = ctx.layer(id, Order::Bar);
    let both = Rect { min: vec2(x, y0), max: vec2(x + size, y1 + size) };
    let mut ui = Ui::new(ctx, layer, id, both);
    ui.opacity = a;
    let zoom = canvas.zoom();
    let (can_in, can_out) = (zoom < MAX_ZOOM - 0.001, zoom > 0.26);
    let mut step = 0;
    bars::sized(&mut ui, |ui| {
        ui.in_rect("zoom in", Rect::from_min_size(vec2(x, y0), Vec2::splat(size)), |ui| {
            if ui.add_enabled(can_in, |ui| ui.add(Button::icon_only(Icon::Plus)).clicked()) {
                step = 1;
            }
        });
        ui.in_rect("zoom out", Rect::from_min_size(vec2(x, y1), Vec2::splat(size)), |ui| {
            if ui.add_enabled(can_out, |ui| ui.add(Button::icon_only(Icon::Minus)).clicked()) {
                step = -1;
            }
        });
    });
    drop(ui);
    if step != 0 {
        canvas.zoom_step(ctx, step);
        ctx.set(key, ctx.time);
    }
}
