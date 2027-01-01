//! The welcome: four pages to swipe through on the sky, each with a title and
//! a stack of cards that fly in, a capsule of page dots, Skip at the top and
//! Continue at the bottom. Finishing marks the welcome as seen, sends a
//! distortion wave up the screen from the button and opens the desk.
//!
//! Open it again from Settings with
//! `data.onboarded = false; nav.home(); nav.replace(Route::Onboarding);`.

#[cfg(test)]
mod captures;
mod cards;
mod fly;
mod icons;
mod pages;

use rust_glass::prelude::*;
use rust_glass::wave::{DistortionWave, WaveStyle, WaveType};

use crate::kit::pager::Pager;
use crate::mock::Data;
use crate::shell::{Nav, Route};

/// How many pages there are.
const PAGES: usize = 4;
/// The room above the pages for Skip.
const SKIP_BAND: f32 = 44.0;
/// Space at the sides and under the Continue button.
const MARGIN: f32 = 24.0;

/// The wave of Get started: the library's vertical wave, run quicker so the
/// desk is not kept waiting.
pub(crate) fn finishing_wave() -> WaveStyle {
    let mut style = WaveStyle::new(WaveType::Vertical);
    style.anticipation = 0.3;
    style.travel = 1.3;
    style.rim_fade = 1.3;
    style.hairline_fade = 1.2;
    style.particle_life = 1.5;
    style
}

/// What the welcome remembers.
pub struct State {
    pager: Pager,
    wave: DistortionWave,
    /// Get started was tapped: the wave runs, and the desk opens as it passes.
    leaving: bool,
    /// The desk was asked for.
    done: bool,
    /// The last time the welcome was drawn, to see when it is opened again.
    seen: f64,
}

impl Default for State {
    fn default() -> Self {
        Self {
            pager: Pager::new(PAGES),
            wave: DistortionWave::new(finishing_wave()),
            leaving: false,
            done: false,
            seen: f64::NEG_INFINITY,
        }
    }
}

impl State {
    /// As on the first open: the first page, cards waiting to fly in.
    fn start_over(&mut self) {
        self.pager.reset();
        self.wave.reset();
        self.leaving = false;
        self.done = false;
    }
}

impl State {
    /// Something is still over the welcome: its cards wait to fly in.
    pub fn hold(&mut self) {
        self.pager.reset();
    }
}

pub fn show(state: &mut State, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data) {
    // Drawn again after a while away: from the start.
    if ctx.time - state.seen > 0.5 {
        state.start_over();
        ctx.set(Id::new("welcome page seen"), (false, 0usize));
    }
    state.seen = ctx.time;

    let control = ctx.theme.control_height;
    // The bottom bar, as a document's: a capsule of glass with the page dots
    // and a circle of it beside, which moves on.
    let h = (control * 1.25).max(56.0);
    let row = Rect::from_min_size(
        vec2(area.min.x + MARGIN, area.max.y - MARGIN - h),
        vec2(area.width() - 2.0 * MARGIN, h),
    );
    let next = Rect::from_min_size(vec2(row.max.x - h, row.min.y), Vec2::splat(h));
    let capsule = Rect { min: row.min, max: vec2(next.min.x - 16.0, row.max.y) };
    let dot = 7.0;
    let wide = 22.0;
    let gap = 6.0;
    let dots_wide = wide + (dot + gap) * (PAGES as f32 - 1.0);
    let stage =
        Rect { min: vec2(area.min.x, area.min.y + SKIP_BAND), max: vec2(area.max.x, row.min.y - 14.0) };

    // The pages.
    {
        let data: &Data = data;
        state.pager.show(ctx, "welcome pager", stage, |ctx, page| pages::draw(ctx, page, data));
    }

    // Skip, the page dots and Continue, above the pages.
    let pos = state.pager.position();
    let page = state.pager.page();
    // Landing on another page ticks, as in the Kotlin pager (not the first).
    let seen_page: (bool, usize) = ctx.get(Id::new("welcome page seen"));
    if seen_page.0 && seen_page.1 != page {
        ctx.haptic(Feel::Tick);
    }
    ctx.set(Id::new("welcome page seen"), (true, page));
    let mut skip = false;
    let mut go = None;
    let dark = ctx.theme.dark;
    let layer = ctx.layer(Id::new("welcome chrome"), Order::Bar);
    let mut ui = Ui::new(ctx, layer, Id::new("welcome chrome"), area);
    ui.surface = Surface::Content { dark };
    {
        let ui = &mut ui;
        // Skip fades while the last page comes in.
        let alpha = 1.0 - (pos - (PAGES as f32 - 2.0)).clamp(0.0, 1.0);
        if alpha > 0.01 {
            let width = ui.ctx.measure("Skip", 14.0, Weight::Semibold).x + 32.0;
            let r =
                Rect::from_min_size(vec2(area.max.x - 14.0 - width, area.min.y + 4.0), vec2(width, control));
            ui.in_rect("welcome skip", r, |ui| {
                ui.opacity = alpha;
                if ui.add(Button::new(crate::i18n::tr("root_skip")).width(width)).clicked() && alpha > 0.5 {
                    skip = true;
                }
            });
        }

        // The capsule: dots, the page in front stretched into a pill that
        // slides with the finger; on the last page they give way to the words.
        let last = page == PAGES - 1;
        let id = ui.make_id("welcome capsule");
        let material = ui.ctx.theme.regular;
        let tap = ui.interact(id.with("tap"), capsule, Sense::Click);
        let surface = ui.glass(id, capsule, Corner::Capsule, material, true);
        let ink = surface.text_color();
        let at = pos.clamp(0.0, (PAGES - 1) as f32);
        let words = (at - (PAGES as f32 - 2.0)).clamp(0.0, 1.0);
        let mut x = capsule.center().x - dots_wide * 0.5;
        let mut p = ui.painter();
        for i in 0..PAGES {
            let share = (1.0 - (at - i as f32).abs()).clamp(0.0, 1.0);
            let w = dot + (wide - dot) * share;
            let r = Rect::from_min_size(vec2(x, capsule.center().y - dot * 0.5), vec2(w, dot));
            p.fill(r, Corner::Capsule, ink.fade((0.3 + 0.7 * share) * (1.0 - words)));
            x += w + gap;
        }
        if words > 0.01 {
            let l = ui.layout_text("Get started", &TextStyle::new(17.0).weight(Weight::Semibold));
            ui.painter().text(capsule.center() - l.size * 0.5, &l, ink.fade(words));
        }
        if tap.clicked {
            go = Some((last, tap.pointer));
        }

        // The circle: the same glass, the app's own round button.
        let was = ui.ctx.theme.control_height;
        ui.ctx.theme.control_height = h;
        let r = ui.in_rect("welcome next", next, |ui| ui.add(Button::icon_only(Icon::ChevronRight)));
        ui.ctx.theme.control_height = was;
        if let Some(n) = ui.access(id.with("tap"), rust_glass::accessibility::Role::Button, capsule) {
            n.label(if last { "Get started" } else { "Continue" });
        }
        if r.clicked {
            go = Some((last, r.pointer));
        }
    }

    if let Some((last, pointer)) = go {
        if !last {
            ctx.haptic(Feel::Tap);
            state.pager.go_to(ctx, page + 1);
        } else if !state.leaving {
            // The wave leaves the button; the desk opens as it crosses the screen.
            state.leaving = true;
            state.wave.light = !ctx.theme.dark;
            state.wave.start(row, pointer);
            ctx.haptic(Feel::Confirm);
        }
    }
    if skip && !state.leaving {
        ctx.haptic(Feel::Fall);
        finish(state, nav, data);
    }

    // The wave, over everything, and the desk once its front has passed.
    state.wave.light = !ctx.theme.dark;
    state.wave.show(ctx);
    if state.leaving
        && !state.done
        && state.wave.reached(vec2(area.center().x, area.min.y + area.height() * 0.35))
    {
        finish(state, nav, data);
    }
}

/// Keeps drawing the wave once the desk has taken the welcome's place, so it
/// finishes crossing the screen over it. The shell calls it every frame; it
/// does nothing while the welcome itself is drawn.
pub fn overlay(state: &mut State, ctx: &mut Context) {
    if state.wave.is_running() && (ctx.time - state.seen).abs() > 1e-9 {
        state.wave.light = !ctx.theme.dark;
        state.wave.show(ctx);
    }
}

/// The welcome is seen: on to the desk.
fn finish(state: &mut State, nav: &mut Nav, data: &mut Data) {
    state.done = true;
    data.onboarded = true;
    crate::store::seed_notes(data);
    nav.replace(Route::Home);
}
