//! Two small graphs that show the live settings: the glass spring as the
//! motion style plays it, and the curve screens travel on. Each loops a dot
//! along its line; a tap pauses it.

use std::time::Duration;

use rust_glass::paint::Painter;
use rust_glass::prelude::*;

/// A graph that plays a dot along its line.
#[derive(Clone, Copy)]
pub struct Play {
    /// Seconds into the loop.
    t: f32,
    paused: bool,
}

impl Default for Play {
    fn default() -> Self {
        Self { t: 0.0, paused: false }
    }
}

/// Seconds the loop rests at the end before it starts again.
const REST: f32 = 0.5;

impl Play {
    /// Moves the clock on and returns how far along the line the dot is,
    /// from 0 to 1, for a line that takes `span` seconds.
    fn advance(&mut self, ctx: &mut Context, span: f32) -> f32 {
        if !self.paused {
            self.t = (self.t + ctx.dt) % (span + REST);
            // 30 frames a second are plenty for a dot.
            ctx.request_repaint_after(Duration::from_millis(33));
        }
        (self.t / span).clamp(0.0, 1.0)
    }
}

/// The colour of a line not played yet. Opaque, so the round ends of the
/// short segments a curve is drawn from do not darken where they overlap.
fn unplayed(ui: &Ui) -> Color {
    if ui.surface.darkness() > 0.5 { Color::gray(0.45) } else { Color::gray(0.7) }
}

/// The glass spring: how glass swells, springs past and settles, with the
/// damping and stiffness of the motion style in use.
pub fn spring(play: &mut Play, ui: &mut Ui) {
    let m = ui.ctx.motion();
    let zeta = m.damping(0.58);
    let k = m.stiffness(420.0);
    let w0 = k.sqrt();
    let wd = w0 * (1.0 - zeta * zeta).max(1e-4).sqrt();
    let settle = ((2000.0f32).ln() / (zeta * w0)).clamp(0.3, 4.0);
    let at = |t: f32| 1.0 - (-zeta * w0 * t).exp() * ((wd * t).cos() + zeta * w0 / wd * (wd * t).sin());
    const N: usize = 160;
    let values: Vec<f32> = (0..=N).map(|i| at(settle * i as f32 / N as f32)).collect();
    let peak = values.iter().copied().fold(1.0, f32::max);
    let (lo, hi) = (-0.08, peak + 0.08);

    let r = ui.allocate_response(vec2(ui.available_width(), 120.0), Sense::Click);
    if r.clicked {
        play.paused = !play.paused;
    }
    let progress = play.advance(ui.ctx, settle);
    let pad = 10.0;
    let (w, h) = (r.rect.width() - 2.0 * pad, r.rect.height() - 2.0 * pad);
    let point = |i: usize, v: f32| {
        vec2(r.rect.min.x + pad + w * i as f32 / N as f32, r.rect.max.y - pad - h * (v - lo) / (hi - lo))
    };
    let (soft, accent) = (ui.surface.tertiary_color(), ui.ctx.theme.accent);
    let rest = unplayed(ui);
    let upto = (progress * N as f32) as usize;
    let mut p = ui.painter();
    // The rest line, and the line at zero.
    p.line(point(0, 1.0), point(N, 1.0), 1.2, soft);
    p.line(point(0, 0.0), point(N, 0.0), 1.0, soft.fade(0.6));
    for i in 0..N {
        p.line(point(i, values[i]), point(i + 1, values[i + 1]), 2.2, rest);
    }
    for i in 0..upto.min(N) {
        p.line(point(i, values[i]), point(i + 1, values[i + 1]), 3.2, accent);
    }
    let dot = point(upto.min(N), values[upto.min(N)]);
    p.fill(Rect::from_center_size(dot, Vec2::splat(13.0)), Corner::Capsule, accent);

    let stats = format!("Damping {zeta:.2} · stiffness {k:.0} · settles in {settle:.1} s");
    let size = ui.ctx.theme.caption_size;
    let color = ui.surface.secondary_color();
    ui.styled_text(&stats, TextStyle::new(size).mono(), color);
}

/// The screen curve: a unit box, the curve through it, and a dot easing along
/// it. The curve may overshoot, so the box shows more height than 0 to 1.
pub fn curve(play: &mut Play, ui: &mut Ui) {
    let c = ui.ctx.theme.motion_curve;
    let span = 0.9 * ui.ctx.theme.motion_duration.clamp(0.3, 3.0);
    let side = ui.available_width().min(200.0);
    let r = ui.allocate_response(vec2(ui.available_width(), side), Sense::Click);
    if r.clicked {
        play.paused = !play.paused;
    }
    let progress = play.advance(ui.ctx, span);
    let pad = 18.0;
    let span_px = side - 2.0 * pad;
    let left = r.rect.center().x - side * 0.5;
    let map =
        |x: f32, y: f32| vec2(left + pad + x * span_px, r.rect.max.y - pad - (y + 0.25) / 1.5 * span_px);
    let bez = |a: f32, b: f32, s: f32| {
        let u = 1.0 - s;
        3.0 * u * u * s * a + 3.0 * u * s * s * b + s * s * s
    };
    let (soft, accent) = (ui.surface.tertiary_color(), ui.ctx.theme.accent);
    let rest = unplayed(ui);
    let mut p = ui.painter();
    let corner = |p: &mut Painter, a: Vec2, b: Vec2| {
        p.stroke(Rect { min: vec2(a.x, b.y), max: vec2(b.x, a.y) }, 4.0, 1.2, soft);
    };
    corner(&mut p, map(0.0, 0.0), map(1.0, 1.0));
    let steps = 60;
    let line =
        |s: usize| map(bez(c.x1, c.x2, s as f32 / steps as f32), bez(c.y1, c.y2, s as f32 / steps as f32));
    for s in 0..steps {
        p.line(line(s), line(s + 1), 2.6, rest);
    }
    // The handles' arms.
    p.line(map(0.0, 0.0), map(c.x1, c.y1), 1.2, soft);
    p.line(map(1.0, 1.0), map(c.x2, c.y2), 1.2, soft);
    // The part played so far, and the dot.
    let played = (progress * steps as f32) as usize;
    for s in 0..played.min(steps) {
        p.line(line(s), line(s + 1), 3.4, accent);
    }
    let dot = map(progress, c.ease(progress));
    p.fill(Rect::from_center_size(dot, Vec2::splat(13.0)), Corner::Capsule, accent);
}
