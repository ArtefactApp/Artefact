//! A horizontal pager: pages side by side that follow a finger, settle on one
//! page when let go, and go to a page on request (a Continue button, an arrow
//! key).
//!
//! rust-glass has no pager, so this is built from what it has: an `interact`
//! rectangle for the drag, a [`Spring`] for the settle, the screen tween
//! (`fluid::PUSH` on the theme's curve) for "go to", and
//! [`Context::cached_layer`] to move and fade each page as one texture, the
//! way the shell moves screens. It is a candidate to move into the library.
//!
//! The position is one number: `2.0` is page 2 at rest, `2.5` is half way
//! from page 2 to page 3. Pages next to the position are drawn by the closure
//! given to [`Pager::show`], at rest, in the pager's rectangle.

use std::hash::Hash;

use rust_glass::input::Key;
use rust_glass::motion::{fluid, tween};
use rust_glass::prelude::*;

/// What the page closure is told about the page it draws.
#[derive(Clone, Copy, Debug)]
pub struct Page {
    /// Which page, from 0.
    pub index: usize,
    /// Where it is drawn: the pager's rectangle, at rest. The pager moves it.
    pub area: Rect,
    /// The pager's position minus this page: 0 when it is the page shown,
    /// negative while it is on the way in from the right, positive while it
    /// leaves to the left. Its size is how far the page is from the middle,
    /// in pages.
    pub offset: f32,
    /// Counts up each time the page was far away (two pages or more), so what
    /// it plays on arrival can play again.
    pub epoch: u32,
    /// Where a tap that did not drag landed this frame, if any.
    pub tap: Option<Vec2>,
}

impl Page {
    /// The page's fade while it moves: how much of it is left, 0 to 1.
    pub fn alpha(&self) -> f32 {
        1.0 - self.offset.abs().clamp(0.0, 1.0) * 0.6
    }

    /// How far the cards on the page lean into a swipe, from -0.5 to 0.5:
    /// 0 at rest and on a far page, most half way.
    pub fn sway(&self) -> f32 {
        let a = self.offset.abs();
        if a < 1.0 { 2.0 * self.offset * (1.0 - a) } else { 0.0 }
    }
}

#[derive(Clone, Copy, Debug)]
enum Mode {
    /// Settled, or settling on `target` on a spring.
    Settle { target: usize },
    /// A finger holds it.
    Drag { start_page: usize },
    /// Going to a page on the screen tween.
    Tween { from: f32, to: usize, started: f64 },
}

/// The state of a pager. Keep it in the screen's state.
#[derive(Clone, Debug)]
pub struct Pager {
    count: usize,
    pos: Spring,
    mode: Mode,
    /// Recent drag samples: time and position, for the fling.
    samples: Vec<(f64, f32)>,
    /// The page nearest the position, to tick when it changes.
    nearest: usize,
    /// How many times each page went far from the position.
    epochs: Vec<u32>,
    /// Whether each page is far (a page and a half or more) now.
    far: Vec<bool>,
    /// Where a finger was held still on the pages, until taken.
    held: Option<Vec2>,
}

impl Pager {
    /// A pager of `count` pages, at the first.
    pub fn new(count: usize) -> Self {
        Self {
            count: count.max(1),
            pos: Spring::new(0.0),
            mode: Mode::Settle { target: 0 },
            samples: Vec::new(),
            nearest: 0,
            epochs: vec![0; count.max(1)],
            far: vec![false; count.max(1)],
            held: None,
        }
    }

    /// Where the pages were long pressed (once).
    pub fn take_held(&mut self) -> Option<Vec2> {
        self.held.take()
    }

    /// The continuous position: page plus how far to the next.
    pub fn position(&self) -> f32 {
        self.pos.value
    }

    /// The page nearest the position.
    pub fn page(&self) -> usize {
        self.pos.value.round().clamp(0.0, (self.count - 1) as f32) as usize
    }

    /// The number of pages.
    pub fn count(&self) -> usize {
        self.count
    }

    /// Goes to `page` on the screen tween.
    pub fn go_to(&mut self, ctx: &Context, page: usize) {
        let to = page.min(self.count - 1);
        self.mode = Mode::Tween { from: self.pos.value, to, started: ctx.time };
        self.pos.velocity = 0.0;
    }

    /// Back to the first page, at rest, as when the screen is opened again.
    pub fn reset(&mut self) {
        self.pos = Spring::new(0.0);
        self.mode = Mode::Settle { target: 0 };
        self.samples.clear();
        self.nearest = 0;
        for (e, far) in self.epochs.iter_mut().zip(&mut self.far) {
            *e += 1;
            *far = false;
        }
    }

    /// Advances the pager and draws its pages. `draw` draws one page at rest
    /// in [`Page::area`]. Returns `true` on the frame the nearest page changed.
    pub fn show(
        &mut self,
        ctx: &mut Context,
        id: impl Hash,
        area: Rect,
        mut draw: impl FnMut(&mut Context, Page),
    ) -> bool {
        let id = Id::new(("pager", Id::new(id).0));
        let width = area.width().max(1.0);
        let dt = ctx.dt;
        let mut tap = None;

        // Arrow keys turn the page on a desktop.
        if ctx.input.take_key(Key::Right) {
            let next = (self.page() + 1).min(self.count - 1);
            self.go_to(ctx, next);
        }
        if ctx.input.take_key(Key::Left) {
            let prev = self.page().saturating_sub(1);
            self.go_to(ctx, prev);
        }

        // The drag.
        let layer = ctx.layer(id, Order::Content);
        let r = ctx.interact(id.with("drag"), area, Rect::EVERYTHING, layer, Sense::Drag);
        if r.pressed {
            self.mode = Mode::Drag { start_page: self.page() };
            self.pos.velocity = 0.0;
            self.samples.clear();
        }
        if let Mode::Drag { start_page } = self.mode {
            if r.held && ctx.claim_after_long_press(&r) {
                self.held = r.pointer;
                ctx.haptic(Feel::Bloom);
            }
            if r.held {
                let mut next = self.pos.value - r.delta.x / width;
                // Past the first or last page it gives, a third as far.
                let (lo, hi) = (0.0, (self.count - 1) as f32);
                if next < lo || next > hi {
                    next = self.pos.value + (next - self.pos.value) * 0.33;
                }
                self.pos.value = next;
                self.samples.push((ctx.time, next));
                self.samples.retain(|s| ctx.time - s.0 < 0.12);
                ctx.request_repaint();
            }
            if r.released || !r.held {
                // A tap: let go close to where it went down and barely moved.
                let moved = (self.pos.value - start_page as f32).abs();
                if r.clicked && moved < 0.02 {
                    tap = r.pointer;
                }
                // The fling: pages per second over the last moments.
                let speed = match (self.samples.first(), self.samples.last()) {
                    (Some(a), Some(b)) if b.0 - a.0 > 0.01 => (b.1 - a.1) / (b.0 - a.0) as f32,
                    _ => 0.0,
                };
                let lo = start_page.saturating_sub(1);
                let hi = (start_page + 1).min(self.count - 1);
                let aimed = (self.pos.value + speed * 0.18).round().clamp(lo as f32, hi as f32) as usize;
                self.pos.velocity = speed;
                self.mode = Mode::Settle { target: aimed };
            }
        }

        // Moving on its own.
        match self.mode {
            Mode::Settle { target } => {
                if self.pos.step(target as f32, fluid::follow(), dt) {
                    ctx.request_repaint();
                }
            }
            Mode::Tween { from, to, started } => {
                let p = tween(
                    (ctx.time - started) as f32,
                    fluid::PUSH,
                    ctx.theme.motion_duration,
                    &ctx.theme.motion_curve,
                );
                let p = if ctx.theme.reduce_motion { 1.0 } else { p };
                self.pos.value = from + (to as f32 - from) * p;
                if p >= 0.999 {
                    self.pos.value = to as f32;
                    self.mode = Mode::Settle { target: to };
                } else {
                    ctx.request_repaint();
                }
            }
            Mode::Drag { .. } => {}
        }

        // A page that was far away starts over when it comes back.
        for i in 0..self.count {
            let far = (self.pos.value - i as f32).abs() >= 1.5;
            if far && !self.far[i] {
                self.epochs[i] += 1;
            }
            self.far[i] = far;
        }

        // The pages next to the position, each as one moving layer.
        for i in 0..self.count {
            let offset = self.pos.value - i as f32;
            if offset.abs() >= 1.0 {
                continue;
            }
            let page = Page { index: i, area, offset, epoch: self.epochs[i], tap };
            let shift = vec2(-offset * width, 0.0);
            ctx.cached_layer((id, i), shift, page.alpha(), |ctx| draw(ctx, page));
        }

        // A tick each time the page in front changes.
        let nearest = self.page();
        let changed = nearest != self.nearest;
        if changed {
            self.nearest = nearest;
            ctx.haptic(Feel::Tick);
        }
        changed
    }
}
