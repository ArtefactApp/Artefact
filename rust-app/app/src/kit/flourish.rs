//! The welcome's wave for a finished job: it leaves the button, and the result
//! opens as it passes. Drawn over everything, so it finishes across the screen
//! it reveals.

use std::cell::RefCell;

use rust_glass::prelude::*;
use rust_glass::wave::DistortionWave;

thread_local! {
    static WAVE: RefCell<DistortionWave> =
        RefCell::new(DistortionWave::new(crate::screens::onboarding::finishing_wave()));
}

/// Sends the wave up from the screen's foot, where the action button is. False
/// when motion is reduced: go straight on.
pub fn start(ctx: &mut Context) -> bool {
    let area = ctx.usable_area();
    let button = Rect::from_min_size(
        vec2(area.min.x + 12.0, area.max.y - 64.0),
        vec2(area.width() - 24.0, 52.0),
    );
    start_from(ctx, button)
}

/// The wave leaving `button`.
pub fn start_from(ctx: &mut Context, button: Rect) -> bool {
    if ctx.theme.reduce_motion {
        return false;
    }
    WAVE.with(|w| {
        let mut w = w.borrow_mut();
        w.light = !ctx.theme.dark;
        w.start(button, None);
    });
    ctx.haptic(Feel::Confirm);
    ctx.request_repaint();
    true
}

/// The wave's front has crossed the upper part of the screen.
pub fn passed(ctx: &Context) -> bool {
    let area = ctx.usable_area();
    let at = vec2(area.center().x, area.min.y + area.height() * 0.35);
    WAVE.with(|w| {
        let w = w.borrow();
        w.reached(at) || !w.is_running()
    })
}

/// Draws the wave while it runs; the app calls it every frame.
pub fn overlay(ctx: &mut Context) {
    WAVE.with(|w| {
        let mut w = w.borrow_mut();
        if w.is_running() {
            w.light = !ctx.theme.dark;
            w.show(ctx);
        }
    });
}
