//! Present: a presentation shown slide by slide, full screen on black. Swipe,
//! or tap the right or left part of the screen, to go on or back. A tap
//! forward on the last slide, Close or Back ends it.

use rust_glass::accessibility::Role;
use rust_glass::input::Key;
use rust_glass::motion::fluid;
use rust_glass::prelude::*;
use rust_glass::widgets::press::TOUCH_SLOP;

use super::source::{Scale, TileKey, TileSource};
use super::tiles::Tiles;

/// What Present remembers.
pub struct State {
    page: usize,
    /// The strip's position in slides (page + drag), on a spring.
    x: Spring,
    drag: Option<(Vec2, f32, Vec<(f64, f32)>)>,
    tiles: Tiles,
}

impl Default for State {
    fn default() -> Self {
        Self { page: 0, x: Spring::new(0.0), drag: None, tiles: Tiles::new(96 << 20) }
    }
}

impl State {
    /// Starts on `page`.
    pub fn enter(&mut self, ctx: &mut Context, page: usize) {
        self.page = page;
        self.x = Spring::new(page as f32);
        self.drag = None;
        self.tiles.clear(ctx);
    }

    pub fn page(&self) -> usize {
        self.page
    }
}

/// Draws the slides over everything. Returns `true` when it ends.
pub fn show(
    state: &mut State,
    ctx: &mut Context,
    sizes: &[Vec2],
    generation: u64,
    source: &mut dyn TileSource,
) -> bool {
    let n = sizes.len();
    if n == 0 {
        return true;
    }
    crate::host::set_immersive(true);
    crate::host::keep_screen_on(true);
    let screen = ctx.screen;
    let mut close = ctx.input.take_key(Key::Escape);
    if ctx.input.take_key(Key::Right) || ctx.input.take_key(Key::Space) {
        state.page = (state.page + 1).min(n - 1);
    }
    if ctx.input.take_key(Key::Left) {
        state.page = state.page.saturating_sub(1);
    }
    if state.tiles.receive(ctx, source) {
        ctx.request_repaint();
    }
    let id = Id::new("viewer present");
    let layer = ctx.layer(id, Order::Window);
    let mut ui = Ui::new(ctx, layer, id, screen);
    ui.painter().fill(screen.expand(64.0), 0.0, Color::BLACK);

    // Swipe and taps.
    let w = screen.width().max(1.0);
    let r = ui.interact(id.with("slides"), screen, Sense::Drag);
    let now = ui.ctx.time;
    if r.pressed {
        let at = r.pointer.unwrap_or(screen.center());
        state.drag = Some((at, state.x.value, vec![(now, at.x)]));
    }
    if let Some((origin, from, samples)) = &mut state.drag {
        let at = r.pointer.or(ui.ctx.input.pointer).unwrap_or(*origin);
        samples.push((now, at.x));
        samples.retain(|(t, _)| now - t < 0.1);
        let dx = at.x - origin.x;
        let dragging = dx.abs() > TOUCH_SLOP;
        if (r.held || r.released) && dragging {
            // Past the first or last slide the strip gives less and less.
            let raw = *from - dx / w;
            let lo = 0.0;
            let hi = (n - 1) as f32;
            let inside = raw.clamp(lo, hi);
            state.x = Spring::new(inside + rust_glass::widgets::press::rubber_band(raw - inside, 0.25));
        }
        if r.released || !r.held {
            let (t0, x0) = samples[0];
            let (t1, x1) = samples[samples.len() - 1];
            let v = if t1 - t0 > 0.005 { (x1 - x0) / (t1 - t0) as f32 } else { 0.0 };
            if dragging {
                let base = state.page as f32;
                let moved = state.x.value - base;
                state.page = if v < -300.0 || moved > 0.5 {
                    (state.page + 1).min(n - 1)
                } else if v > 300.0 || moved < -0.5 {
                    state.page.saturating_sub(1)
                } else {
                    state.page
                };
                state.x.velocity = -v / w;
            } else if r.released {
                // A tap: right of 35 % goes on (and ends after the last).
                if origin.x > screen.min.x + w * 0.35 {
                    if state.page + 1 >= n {
                        close = true;
                    } else {
                        state.page += 1;
                    }
                } else {
                    state.page = state.page.saturating_sub(1);
                }
            }
            state.drag = None;
        }
    }
    if state.drag.is_none() {
        let tuning = ui.ctx.tuning(fluid::follow());
        if state.x.step_within(state.page as f32, tuning, ui.ctx.dt, 0.0005) {
            ui.ctx.request_repaint();
        }
    }

    // The slides near the strip's position, each fitted to the screen.
    let ppp = ui.ctx.pixels_per_point;
    let frame = ui.ctx.frame;
    state.tiles.begin();
    let at = state.x.value;
    let first = at.floor().max(0.0) as usize;
    for i in first.saturating_sub(1)..(first + 3).min(n) {
        let size = sizes[i];
        let fit = (screen.width() / size.x).min(screen.height() / size.y);
        let d = size * fit;
        let x = screen.min.x + (i as f32 - at) * w + (w - d.x) * 0.5;
        let rect = Rect::from_min_size(vec2(x, screen.min.y + (screen.height() - d.y) * 0.5), d);
        let key = TileKey { page: i as u32, scale: Scale::new(fit * ppp), rect: None, generation };
        state.tiles.want(key, frame);
        if rect.max.x > screen.min.x
            && rect.min.x < screen.max.x
            && let Some(img) = state.tiles.get(&key, frame)
        {
            ui.painter().image(rect, 0.0, img, rust_glass::rect(0.0, 0.0, 1.0, 1.0), Color::WHITE);
        }
    }
    state.tiles.finish(ui.ctx, source);
    if state.tiles.pending() > 0 {
        ui.ctx.request_repaint_after(std::time::Duration::from_millis(60));
    }

    // Close, over the slide, and the counter.
    let safe = ui.ctx.safe_area;
    let b = Rect::from_min_size(vec2(safe.min.x + 14.0, safe.min.y + 14.0), Vec2::splat(42.0));
    let saved = ui.ctx.theme.control_height;
    ui.ctx.theme.control_height = 42.0;
    ui.in_rect("present close", b, |ui| {
        if ui.add(Button::icon_only(Icon::Close)).clicked() {
            close = true;
        }
    });
    ui.ctx.theme.control_height = saved;
    let label = format!("{} of {}", state.page + 1, n);
    let l = ui.layout_text(&label, &TextStyle::new(13.0));
    let at = vec2(screen.center().x - l.size.x * 0.5, screen.max.y - 18.0 - l.size.y);
    ui.painter().text(at, &l, Color::white(0.7));
    if let Some(node) = ui.access(id.with("counter"), Role::Label, Rect::from_min_size(at, l.size)) {
        node.label(format!("Slide {label}"));
    }
    close
}
