//! The launch: "Artefact" types itself out, the mark standing as its A, and
//! the desk comes in as it fades. A tap skips it.

use rust_glass::prelude::*;

use crate::kit::fonts::Face;
use crate::kit::glyphs::{self, Glyph};

/// The sky the system's splash shows (`window_background`).
const SKY: Color = Color::hex(0xA9BFE2);
/// The width the sizes below are given for.
const W: f32 = 390.0;
/// When the first letter after the A is typed, and from one to the next.
const FIRST: f32 = 0.35;
const STEP: f32 = 0.11;
/// When the splash starts to fade and the desk to come in.
pub const LEAVES: f64 = 1.6;
/// Seconds from the first frame until it is gone.
const LENGTH: f32 = 2.1;

/// Draws the splash that began at `since`, over everything. False once done.
pub fn show(ctx: &mut Context, since: f64) -> bool {
    let t = (ctx.time - since).max(0.0) as f32;
    if t >= LENGTH {
        return false;
    }
    let screen = ctx.screen;
    let layer = ctx.layer(Id::new("launch splash"), Order::Tooltip);
    let mut ui = Ui::new(ctx, layer, Id::new("launch splash"), screen);
    let skip = ui.interact(ui.make_id("skip"), screen, Sense::Click).clicked;

    let k = ((t - LEAVES as f32) / (LENGTH - LEAVES as f32)).clamp(0.0, 1.0);
    let alpha = 1.0 - k * k * (3.0 - 2.0 * k);
    ui.painter().fill(screen, 0.0, SKY.fade(alpha));

    let u = screen.width() / W;
    let style = Face::Outfit(500).at(58.0 * u);
    let letters: Vec<_> = ["r", "t", "e", "f", "a", "c", "t"].map(|c| ui.layout_text(c, &style)).into();
    let wide: f32 = letters.iter().map(|l| l.size.x).sum();
    let slot = 70.0 * u;
    let left = screen.center().x - (slot + wide) * 0.5;
    let cy = screen.min.y + screen.height() * 420.0 / 844.0;
    if t >= FIRST - STEP {
        let at = vec2(left + 34.0 * u, cy - 2.0);
        glyphs::draw(&mut ui, at, 68.0 * u, Glyph::Mark, Color::WHITE.fade(alpha));
    }
    let mut x = left + slot;
    for (i, l) in letters.iter().enumerate() {
        if t >= FIRST + STEP * i as f32 {
            ui.painter().text(vec2(x, cy - l.size.y * 0.5), l, Color::WHITE.fade(alpha));
        }
        x += l.size.x;
    }
    !skip
}
