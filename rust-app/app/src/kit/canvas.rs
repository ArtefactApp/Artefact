//! A canvas you pan and zoom: a map space drawn through a scale and an offset,
//! with one place that turns a finger, a mouse or the wheel into a gesture.
//!
//! The canvas knows nothing of what is drawn on it. The screen draws its
//! things at `to_screen(point)` and asks `gesture` what the pointer did over
//! the canvas this frame: a press, a drag past the slop, a release, which is a
//! tap when nothing dragged. What a drag moves is the screen's call: a thing
//! under the finger, or the canvas itself (`pan_by`).
//!
//! Zoom goes through [`Canvas::zoom_about`], whatever asks for it: the wheel,
//! a pair of +/- buttons, a touchpad's pinch, ctrl with the wheel, or two
//! fingers (the library's `Ui::pinch`, which `gesture` follows).

use rust_glass::animation::Spring2d;
use rust_glass::context::Pinch;
use rust_glass::motion::fluid;
use rust_glass::prelude::*;
use rust_glass::widgets::press::TOUCH_SLOP;

/// The least and the most the canvas zooms.
pub const SCALE_RANGE: (f32, f32) = (0.2, 3.0);

/// A move of the view to a place, run on a spring.
#[derive(Clone, Copy, Debug)]
struct Glide {
    scale: Spring,
    pan: Spring2d,
    to_scale: f32,
    to_pan: Vec2,
}

/// A press that may turn into a drag.
#[derive(Clone, Copy, Debug)]
struct Press {
    origin: Vec2,
    dragging: bool,
}

/// What the pointer did over the canvas this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Gesture {
    /// A press began here.
    pub press: Option<Vec2>,
    /// The press moved past the slop: where it began.
    pub drag_started: Option<Vec2>,
    /// The pointer is dragging: where it is and how far it moved since the
    /// last frame (on the frame the drag starts, since the press).
    pub drag: Option<(Vec2, Vec2)>,
    /// The press ended here. `true` if it was dragged, `false` for a tap.
    pub release: Option<(Vec2, bool)>,
    /// A second finger took the press away: it ends without a release, and
    /// is neither a tap nor a drop.
    pub cancelled: bool,
}

/// The view of a canvas: a scale and where the map's origin lies on screen.
#[derive(Clone, Debug)]
pub struct Canvas {
    pub scale: f32,
    pub pan: Vec2,
    glide: Option<Glide>,
    press: Option<Press>,
}

impl Default for Canvas {
    fn default() -> Self {
        Self::new()
    }
}

impl Canvas {
    pub fn new() -> Self {
        Self { scale: 1.0, pan: Vec2::ZERO, glide: None, press: None }
    }

    /// Where a point of the map lies on screen.
    pub fn to_screen(&self, p: Vec2) -> Vec2 {
        p * self.scale + self.pan
    }

    /// The point of the map under a point of the screen.
    pub fn to_map(&self, s: Vec2) -> Vec2 {
        (s - self.pan) / self.scale
    }

    /// Where a rectangle of the map lies on screen.
    pub fn rect_to_screen(&self, r: Rect) -> Rect {
        Rect { min: self.to_screen(r.min), max: self.to_screen(r.max) }
    }

    /// Zooms by `factor` keeping the map point under `at` (a screen point)
    /// where it is. Stops a glide.
    pub fn zoom_about(&mut self, factor: f32, at: Vec2) {
        self.glide = None;
        let scale = (self.scale * factor).clamp(SCALE_RANGE.0, SCALE_RANGE.1);
        let k = scale / self.scale;
        self.pan = at - (at - self.pan) * k;
        self.scale = scale;
    }

    /// Moves the view by `delta` points. Stops a glide.
    pub fn pan_by(&mut self, delta: Vec2) {
        self.glide = None;
        self.pan += delta;
    }

    /// Follows one frame of a pinch: the map between the fingers stays under
    /// them, zoomed by how much they came apart. A turn of the fingers is
    /// ignored: a map does not rotate.
    pub fn follow(&mut self, p: &Pinch) {
        self.glide = None;
        let scale = (self.scale * p.scale_delta).clamp(SCALE_RANGE.0, SCALE_RANGE.1);
        let k = scale / self.scale;
        self.pan = p.center + p.pan_delta + (self.pan - p.center) * k;
        self.scale = scale;
    }

    /// Puts the view at `scale` and `pan` at once.
    pub fn set(&mut self, scale: f32, pan: Vec2) {
        self.glide = None;
        self.scale = scale.clamp(SCALE_RANGE.0, SCALE_RANGE.1);
        self.pan = pan;
    }

    /// Moves the view to `scale` and `pan` on a spring.
    pub fn glide_to(&mut self, scale: f32, pan: Vec2) {
        let to_scale = scale.clamp(SCALE_RANGE.0, SCALE_RANGE.1);
        self.glide = Some(Glide {
            scale: Spring::new(self.scale),
            pan: Spring2d::new(self.pan),
            to_scale,
            to_pan: pan,
        });
    }

    /// Zooms by `factor` about the screen point `at` on a spring, from where
    /// the view is going, so taps in a row add up.
    pub fn glide_zoom(&mut self, factor: f32, at: Vec2) {
        let (s0, p0) = self.target();
        let s1 = (s0 * factor).clamp(SCALE_RANGE.0, SCALE_RANGE.1);
        let k = s1 / s0;
        self.glide_to(s1, at - (at - p0) * k);
    }

    /// Where the view is going, if it glides.
    pub fn target(&self) -> (f32, Vec2) {
        self.glide.map_or((self.scale, self.pan), |g| (g.to_scale, g.to_pan))
    }

    /// The scale and pan that bring `bounds` (map space) into `view` (screen),
    /// as large as `limits` allow, centered.
    pub fn fit(bounds: Rect, view: Rect, limits: (f32, f32)) -> (f32, Vec2) {
        let w = bounds.width().max(1.0);
        let h = bounds.height().max(1.0);
        let scale = (view.width() / w).min(view.height() / h).clamp(limits.0, limits.1);
        (scale, view.center() - bounds.center() * scale)
    }

    /// The scale and pan that bring the map point `at` to the screen point
    /// `to` at `scale`.
    pub fn bring(at: Vec2, to: Vec2, scale: f32) -> (f32, Vec2) {
        (scale, to - at * scale)
    }

    /// Runs the glide one frame. Returns `true` while the view moves.
    pub fn step(&mut self, ctx: &mut Context) -> bool {
        let Some(g) = &mut self.glide else { return false };
        if ctx.theme.reduce_motion {
            self.scale = g.to_scale;
            self.pan = g.to_pan;
            self.glide = None;
            return false;
        }
        let tuning = ctx.tuning(fluid::follow());
        let mut moving = g.scale.step_within(g.to_scale, tuning, ctx.dt, 0.0005);
        moving |= g.pan.step_within(g.to_pan, tuning, ctx.dt, 0.02);
        self.scale = g.scale.value.clamp(SCALE_RANGE.0 * 0.9, SCALE_RANGE.1 * 1.1);
        self.pan = g.pan.value();
        if moving {
            ctx.request_repaint();
        } else {
            self.glide = None;
        }
        moving
    }

    /// Reads the pointer over `rect`: the press, the drag, the release, and
    /// the zoom of two fingers, a touchpad or the wheel, which zooms about the
    /// pointer. `ui` is the region the canvas is drawn in.
    pub fn gesture(&mut self, ui: &mut Ui, id: Id, rect: Rect) -> Gesture {
        let mut out = Gesture::default();
        let r = ui.interact(id, rect, Sense::Drag);
        // Two fingers (or a touchpad, or ctrl and the wheel) pinch the canvas.
        let pinch = ui.pinch(id.with("pinch"), rect);
        if let Some(p) = pinch {
            self.follow(&p);
            ui.ctx.request_repaint();
        }
        if pinch.is_some() || ui.ctx.pinching() {
            // The first finger's press is the pinch's now: no tap, no drop.
            if self.press.take().is_some() {
                out.cancelled = true;
            }
            return out;
        }
        // A finger that lands stops a glide, as on any map.
        if r.pressed {
            self.glide = None;
            let at = r.pointer.unwrap_or(rect.center());
            self.press = Some(Press { origin: at, dragging: false });
            out.press = Some(at);
        }
        if let Some(mut press) = self.press {
            let at = r.pointer.or(ui.ctx.input.pointer).unwrap_or(press.origin);
            if (r.held || r.released) && !press.dragging && (at - press.origin).length() > TOUCH_SLOP {
                press.dragging = true;
                out.drag_started = Some(press.origin);
                out.drag = Some((at, at - press.origin));
            } else if press.dragging && (r.held || r.released) && !r.pressed {
                out.drag = Some((at, r.delta));
            }
            if r.released {
                out.release = Some((at, press.dragging));
                self.press = None;
            } else if !r.held && !r.pressed {
                // Lost without a release (the window lost focus).
                out.release = Some((at, press.dragging));
                self.press = None;
            } else {
                self.press = Some(press);
            }
        }
        // The wheel zooms about the pointer. With ctrl it is the pinch's.
        let wheel = ui.scroll_wheel(id.with("wheel"), rect, false, true);
        if wheel.y != 0.0
            && !ui.ctx.input.modifiers.ctrl
            && let Some(p) = ui.ctx.input.pointer
        {
            self.zoom_about((wheel.y * 0.0015).exp(), p);
            ui.ctx.request_repaint();
        }
        out
    }
}
