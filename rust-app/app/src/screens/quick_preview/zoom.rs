//! Looking closer at a picture or a map: pinch, drag, double tap.

use rust_glass::haptics::Feel;
use rust_glass::prelude::*;

/// How far a view may be zoomed, and what a double tap does.
#[derive(Clone, Copy)]
pub struct Limits {
    pub min: f32,
    pub max: f32,
    /// A double tap goes here from 1, and back.
    pub tap: f32,
}

/// A picture: 1 to 6, double tap 2.5.
pub const PICTURE: Limits = Limits { min: 1.0, max: 6.0, tap: 2.5 };
/// A mind map: half to five times its fitted size; double tap fits again.
pub const MAP: Limits = Limits { min: 0.5, max: 5.0, tap: 1.0 };

#[derive(Clone, Copy)]
pub struct Zoom {
    pub scale: f32,
    pub pan: Vec2,
    /// Where a double tap is taking it.
    goal: Option<f32>,
}

impl Default for Zoom {
    fn default() -> Self {
        Self { scale: 1.0, pan: Vec2::ZERO, goal: None }
    }
}

impl Zoom {
    /// The fingers spread by `k` about `at`, from the middle of the view.
    pub fn pinch(&mut self, limits: Limits, k: f32, at: Vec2, moved: Vec2) {
        let next = (self.scale * k).clamp(limits.min, limits.max);
        let k = next / self.scale;
        self.pan = at + (self.pan - at) * k + moved;
        self.scale = next;
        self.goal = None;
        // A picture at its fitted size sits in the middle.
        if limits.min >= 1.0 && self.scale <= 1.01 {
            self.pan = Vec2::ZERO;
        }
    }

    pub fn double_tap(&mut self, limits: Limits) {
        self.goal = Some(if limits.tap <= 1.0 || self.scale > 1.05 { 1.0 } else { limits.tap });
    }

    /// Takes the gestures of `body` for this frame.
    pub fn input(&mut self, ui: &mut Ui, id: &'static str, body: Rect, limits: Limits) -> Response {
        let id = ui.make_id(id);
        let r = ui.interact(id, body, Sense::Drag);
        if let Some(p) = ui.pinch(id.with("pinch"), body) {
            self.pinch(limits, p.scale_delta, p.center - body.center(), p.pan_delta);
            ui.ctx.request_repaint();
        } else if r.held && !ui.ctx.pinching() && (limits.min < 1.0 || self.scale > 1.01) {
            self.pan += r.delta;
            ui.ctx.request_repaint();
        }
        if r.pressed && ui.ctx.input.double_clicked {
            self.double_tap(limits);
            ui.ctx.haptic(Feel::Tap);
        }
        if let Some(goal) = self.goal {
            let k = if ui.ctx.theme.reduce_motion { 1.0 } else { 1.0 - (-ui.ctx.dt.min(0.05) * 14.0).exp() };
            self.scale += (goal - self.scale) * k;
            self.pan = self.pan * (1.0 - k);
            if (goal - self.scale).abs() < 0.005 && self.pan.length() < 0.5 {
                self.scale = goal;
                self.pan = Vec2::ZERO;
                self.goal = None;
            }
            ui.ctx.request_repaint();
        }
        // Never dragged out of sight.
        let reach = body.size() * (0.5 * self.scale);
        self.pan = vec2(self.pan.x.clamp(-reach.x, reach.x), self.pan.y.clamp(-reach.y, reach.y));
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pinch_stays_within_the_limits_and_a_fitted_picture_is_centred() {
        let mut z = Zoom::default();
        z.pinch(PICTURE, 20.0, Vec2::ZERO, vec2(30.0, 0.0));
        assert_eq!(z.scale, 6.0);
        z.pinch(PICTURE, 0.01, Vec2::ZERO, vec2(30.0, 0.0));
        assert_eq!((z.scale, z.pan), (1.0, Vec2::ZERO));
        z.pinch(MAP, 0.01, Vec2::ZERO, Vec2::ZERO);
        assert_eq!(z.scale, 0.5);
    }
}
