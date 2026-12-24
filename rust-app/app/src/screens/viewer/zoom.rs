//! The desktop's zoom buttons (Kotlin `ZoomButtons`): zoom in over zoom out at
//! the bottom right. Shown with the bars, and for a moment when the mouse
//! comes near their corner; never on a touch screen.

use rust_glass::accessibility::Role;
use rust_glass::context::Cursor;
use rust_glass::prelude::*;
use rust_glass::widgets::press::PressEffect;

use super::canvas::Canvas;
use super::icons::{self, Glyph};
use super::quick::DOCK_H;

/// How long the buttons stay after the mouse left their corner.
const STAY: f64 = 2.5;
const SIZE: f32 = 40.0;
/// The corner the mouse brings them up from.
const CORNER: Vec2 = vec2(100.0, 172.0);
const DESKTOP: bool = !cfg!(any(target_os = "android", target_os = "ios"));

#[derive(Default)]
pub struct Buttons {
    near_at: Option<f64>,
}

impl Buttons {
    pub fn ui(&mut self, ctx: &mut Context, area: Rect, canvas: &mut Canvas, bars: bool) {
        if !DESKTOP || ctx.input.touch {
            return;
        }
        let now = ctx.time;
        let corner = Rect { min: area.max - CORNER - vec2(0.0, DOCK_H), max: area.max - vec2(0.0, DOCK_H) };
        if ctx.input.pointer.is_some_and(|p| corner.contains(p)) {
            self.near_at = Some(now);
        }
        let near = self.near_at.is_some_and(|t| now - t < STAY);
        if near {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(STAY - (now - self.near_at.unwrap_or(now)) + 0.01));
        }
        let id = Id::new("viewer zoom buttons");
        let a = ctx.animate_bool(id, bars || near, Tuning::new(0.22, 1.0));
        if a <= 0.004 {
            return;
        }
        // Left of the scrubber.
        let x = area.max.x - 50.0 - SIZE;
        let bottom = area.max.y - DOCK_H - 16.0;
        let layer = ctx.layer(id, Order::Bar);
        let mut ui = Ui::new(ctx, layer, id, area);
        for (i, (glyph, dir, label)) in
            [(Glyph::Minus, -1, "Zoom out"), (Glyph::Plus, 1, "Zoom in")].into_iter().enumerate()
        {
            let r = Rect::from_min_size(vec2(x, bottom - SIZE - i as f32 * (SIZE + 9.0)), Vec2::splat(SIZE));
            let bid = id.with(i);
            let res = ui.interact(bid, r, Sense::Click);
            let gel = PressEffect::update(ui.ctx, &res, 1.0);
            let on = canvas.can_zoom(dir);
            if let Some(n) = ui.access(bid, Role::Button, r) {
                n.label(label);
            }
            if res.hovered {
                ui.ctx.cursor = Cursor::Pointer;
            }
            let hover = ui.ctx.animate_bool(bid.with("tip"), res.hovered, Tuning::new(0.18, 1.0));
            if res.clicked && on {
                ui.ctx.haptic(Feel::Tap);
                canvas.zoom_step(ui.ctx, dir);
            }
            let mut g = Glass::new(gel.rect, Corner::Capsule, ui.ctx.theme.regular).presence(a);
            let look = ui.ctx.prepare_glass(bid, &mut g, true);
            gel.apply(&mut g);
            ui.painter().glass(&g);
            let ink = look.surface().text_color();
            let fade = a * if on { 1.0 } else { 0.38 };
            icons::draw(&mut ui, gel.rect.center(), 20.0 * gel.scale, glyph, ink.fade(fade), 0.0);
            if hover > 0.01 {
                let l = ui.layout_text(label, &TextStyle::new(12.0).weight(Weight::Medium));
                let tip = Rect::from_min_size(
                    vec2(r.min.x - l.size.x - 26.0, r.center().y - l.size.y * 0.5 - 6.0),
                    l.size + vec2(18.0, 12.0),
                );
                ui.painter().fill(tip, Corner::Capsule, Color::black(0.72 * hover * a));
                ui.painter().text(tip.min + vec2(9.0, 6.0), &l, Color::WHITE.fade(hover * a));
            }
        }
    }
}
