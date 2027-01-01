//! Text that changes without a ghost: the old text leaves upward and fades
//! out while the new one rises in, in a fifth of a second, and then the old
//! one is gone for good. Nothing stays at a half value.

use std::hash::Hash;

use rust_glass::motion::tween;
use rust_glass::prelude::*;

use crate::kit::text::shaded_text;

/// How long the swap takes, in seconds, before the motion setting.
const SECONDS: f32 = 0.22;
/// How far the text moves, in points.
const SLIDE: f32 = 7.0;

/// What a swap remembers between frames.
#[derive(Default)]
struct Swap {
    shown: String,
    from: String,
    at: f64,
}

/// Draws `label` with its top left at `at`. When `label` is not what the last
/// frame drew, the old text leaves and the new one comes in. `wallpaper`
/// draws with the shade of text that sits on the wallpaper.
#[allow(clippy::too_many_arguments)]
pub fn text(
    ui: &mut Ui,
    id: impl Hash,
    label: &str,
    style: &TextStyle,
    at: Vec2,
    ink: Color,
    wallpaper: bool,
    dark: bool,
) {
    let id = ui.make_id(id);
    let now = ui.ctx.time;
    let mut s: Swap = ui.ctx.take(id);
    if s.shown != label {
        s.from = std::mem::take(&mut s.shown);
        s.shown = label.to_string();
        s.at = now;
    }
    let p = if s.from.is_empty() {
        1.0
    } else {
        let curve = ui.ctx.theme.motion_curve;
        let p = tween((now - s.at) as f32, SECONDS, ui.ctx.theme.motion_duration, &curve);
        if ui.ctx.theme.reduce_motion { 1.0 } else { p }
    };
    if p >= 0.999 {
        s.from.clear();
    } else {
        ui.ctx.request_repaint();
    }
    let draw = |ui: &mut Ui, text: &str, dy: f32, alpha: f32| {
        let layout = ui.layout_text(text, style);
        let pos = at + vec2(0.0, dy);
        if wallpaper {
            shaded_text(ui, pos, &layout, ink.fade(alpha), dark);
        } else {
            ui.painter().text(pos, &layout, ink.fade(alpha));
        }
    };
    if !s.from.is_empty() {
        draw(ui, &s.from, -SLIDE * p, 1.0 - p);
    }
    draw(ui, &s.shown, SLIDE * (1.0 - p), p);
    ui.ctx.set(id, s);
}
