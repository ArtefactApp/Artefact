//! The launch, as the storyboard draws it: the name fills letter by letter and
//! drains, and its A (the mark itself) flies to where the desk's header keeps
//! it. The header leaves its own mark out until this one has landed. A tap
//! skips it.

use rust_glass::prelude::*;

use crate::kit::fonts::Face;
use crate::kit::glyphs::{self, Glyph};

/// The sky the system's splash shows (`window_background`).
const SKY: Color = Color::hex(0xA9BFE2);
/// The width the sizes below are given for.
const W: f32 = 390.0;

fn seg(t: f32, a: f32, b: f32) -> f32 {
    ((t - a) / (b - a)).clamp(0.0, 1.0)
}
/// Gentle at both ends (cubic).
fn ease(t: f32) -> f32 {
    if t < 0.5 { 4.0 * t * t * t } else { 1.0 - (-2.0 * t + 2.0).powi(3) / 2.0 }
}
fn out(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// The header left its mark out of this frame: drawn here once, so the A never
/// blinks as it is handed over.
fn hand_over(ctx: &mut Context) {
    ctx.set(holding(), false);
    let home: Option<(Vec2, Color)> = ctx.get(mark_at());
    if let Some((at, ink)) = home {
        let screen = ctx.screen;
        let layer = ctx.layer(Id::new("launch splash"), Order::Tooltip);
        let mut ui = Ui::new(ctx, layer, Id::new("launch splash"), screen);
        glyphs::draw(&mut ui, at, SMALL, Glyph::Mark, ink);
    }
    ctx.request_repaint();
}

/// Seconds from the first frame until it is gone.
const LENGTH: f32 = 3.6;
/// When the desk starts to come in under it.
pub const LEAVES: f64 = 2.85;
/// The mark's size in the name, and in the desk's header.
const BIG: f32 = 68.0;
const SMALL: f32 = 44.0;

/// Where the desk's header draws the mark, and in what ink.
pub fn mark_at() -> Id {
    Id::new("home mark at")
}

/// Set while the splash holds the mark: the header does not draw it.
pub fn holding() -> Id {
    Id::new("splash holds the mark")
}

/// Draws the splash that began at `since`, over everything. False once done.
pub fn show(ctx: &mut Context, since: f64) -> bool {
    let t = (ctx.time - since).max(0.0) as f32;
    if t >= LENGTH {
        hand_over(ctx);
        return false;
    }
    ctx.set(holding(), true);
    let screen = ctx.screen;
    let home: Option<(Vec2, Color)> = ctx.get(mark_at());
    let layer = ctx.layer(Id::new("launch splash"), Order::Tooltip);
    let mut ui = Ui::new(ctx, layer, Id::new("launch splash"), screen);
    let skip = ui.interact(ui.make_id("skip"), screen, Sense::Click).clicked;
    ui.painter().fill(screen, 0.0, SKY.fade(1.0 - ease(seg(t, LEAVES as f32, LENGTH))));

    let u = screen.width() / W;
    let style = Face::Outfit(500).at(58.0 * u);
    let letters: Vec<_> = ["r", "t", "e", "f", "a", "c", "t"].map(|c| ui.layout_text(c, &style)).into();
    let wide: f32 = letters.iter().map(|l| l.size.x).sum();
    let slot = 70.0 * u;
    let left = screen.center().x - (slot + wide) * 0.5;
    let cy = screen.min.y + screen.height() * 420.0 / 844.0;
    let mut x = left + slot;
    for (i, l) in letters.iter().enumerate() {
        let n = i as f32;
        let fill = ease(seg(t, 0.35 + n * 0.11, 0.7 + n * 0.11));
        let drain = ease(seg(t, 1.75 + n * 0.09, 2.1 + n * 0.09));
        let at = vec2(x, cy - l.size.y * 0.5);
        x += l.size.x;
        ui.painter().text(at, l, Color::white(0.25 * (1.0 - drain)));
        if fill > drain {
            let clip = ui.clip;
            ui.clip = Rect {
                min: vec2(at.x - 3.0, at.y + l.size.y * (1.0 - fill)),
                max: vec2(at.x + l.size.x + 3.0, at.y + l.size.y * (1.0 - fill + (fill - drain))  + if drain <= 0.0 { 4.0 } else { 0.0 }),
            };
            // Drains from the top down.
            if drain > 0.0 {
                ui.clip.min.y = at.y + l.size.y * drain;
                ui.clip.max.y = at.y + l.size.y + 4.0;
            }
            ui.painter().text(at, l, Color::WHITE);
            ui.clip = clip;
        }
    }

    // The A, home: a low arc to the header's corner.
    let go = ease(seg(t, 2.7, 3.5));
    let from = vec2(left + 34.0 * u, cy - 2.0);
    let (to, ink) = home.unwrap_or((vec2(screen.min.x + 50.0, screen.min.y + 60.0), Color::WHITE));
    let bow = (go * std::f32::consts::PI).sin() * -26.0;
    let at = from.lerp(to, go) + vec2(bow, 0.0);
    let size = lerp(BIG * u, SMALL, go);
    // With no header to land in (the first run), it leaves as it arrives.
    let fade = if home.is_some() { 1.0 } else { 1.0 - go };
    let white = Color::WHITE;
    glyphs::draw(&mut ui, at, size, Glyph::Mark, white.lerp(ink, go).fade(out(seg(t, 0.0, 0.4)) * fade));
    drop(ui);
    if skip {
        hand_over(ctx);
    }
    !skip
}
