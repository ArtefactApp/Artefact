//! A card that flies in when its page arrives: it waits until the page is
//! mostly on screen, waits its own delay, then comes from where it was
//! thrown and settles on a rust-glass spring while it fades in. While the
//! page is swiped, it leans a little into the swipe.
//!
//! rust-glass has no rotated layers, so the cards of the Kotlin welcome that
//! sit at a tilt are upright here. Each card still carries its `tilt`, so
//! when the library can turn a cached layer, only [`card`] changes.

use std::hash::Hash;

use rust_glass::motion::glass;
use rust_glass::prelude::*;

use crate::kit::pager::Page;

/// How a card arrives.
#[derive(Clone, Copy, Debug)]
pub struct Fly {
    /// The angle it rests at, in degrees. Kept for when layers can turn.
    #[allow(dead_code)]
    pub tilt: f32,
    /// Where it starts, relative to its place, in points.
    pub from: Vec2,
    /// How long it waits once the page is in front, in seconds.
    pub delay: f32,
}

impl Fly {
    /// A card that rests at `tilt` degrees, starts `from` away and waits `delay_ms`.
    pub const fn new(tilt: f32, from: (f32, f32), delay_ms: u32) -> Self {
        Self { tilt, from: vec2(from.0, from.1), delay: delay_ms as f32 / 1000.0 }
    }
}

#[derive(Clone, Copy)]
struct State {
    /// Where it is between its start (0) and its place (1).
    place: Spring,
    /// How much of it shows.
    shown: Spring,
    /// When its page came in front.
    started: Option<f64>,
}

impl Default for State {
    fn default() -> Self {
        Self { place: Spring::new(0.0), shown: Spring::new(0.0), started: None }
    }
}

/// Draws a card of `page` that flies in without allocating a nested
/// full-screen cached layer per card. Cards containing glass therefore share
/// one backdrop capture and blur chain with the rest of the page, eliminating
/// the lag on pages 2–4 while keeping the exact same spring, stagger, fade
/// and swipe sway.
pub fn card(
    ctx: &mut Context,
    page: &Page,
    id: impl Hash,
    fly: Fly,
    draw: impl FnOnce(&mut Context, Vec2, f32),
) {
    let key = Id::new(("welcome card", page.index, page.epoch, Id::new(id).0));
    let mut st: State = ctx.get(key);
    let now = ctx.time;
    if st.started.is_none() && page.offset.abs() < 0.6 {
        st.started = Some(now);
    }
    let go = st.started.is_some_and(|t| now - t >= fly.delay as f64);
    let m = ctx.motion();
    let dt = ctx.dt;
    let mut moving = st.place.step(go as u32 as f32, ctx.tuning(glass::shape(&m)), dt);
    moving |= st.shown.step(go as u32 as f32, ctx.tuning(glass::settle(&m)), dt);
    if moving || (st.started.is_some() && !go) {
        ctx.request_repaint();
    }
    ctx.set(key, st);

    let alpha = st.shown.value.clamp(0.0, 1.0);
    if alpha < 0.003 {
        return;
    }
    let sway = page.sway() * page.area.width() * 0.18;
    let offset = fly.from * (1.0 - st.place.value) + vec2(sway, 0.0);
    draw(ctx, offset, alpha);
}
