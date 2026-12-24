//! The bar at the foot of the screen: one capsule of glass with a row of
//! icon buttons, like the library's `ButtonGroup` with wider cells and icons
//! of its own. The bar presses as one piece of glass (it swells around the
//! button under the finger), and when the buttons change (viewing, then
//! organizing) the capsule grows or narrows to the new row on a spring while
//! the old icons give way to the new.

use rust_glass::accessibility::Role;
use rust_glass::geometry::smoothstep;
use rust_glass::prelude::*;
use rust_glass::widgets::popup::tooltip;
use rust_glass::widgets::press::PressEffect;

use super::icons::{self, Mark};

/// One button of the bar.
#[derive(Clone, Copy)]
pub struct Item {
    pub mark: Mark,
    /// What a screen reader says, and the tooltip.
    pub label: &'static str,
    pub enabled: bool,
}

impl Item {
    pub fn new(mark: impl Into<Mark>, label: &'static str, enabled: bool) -> Self {
        Self { mark: mark.into(), label, enabled }
    }
}

/// How wide a button of the bar is, at most, and how tall the bar is.
const CELL: f32 = 62.0;
const HEIGHT: f32 = 56.0;
/// Side room inside the capsule.
const PAD: f32 = 6.0;

/// The room the bar takes at the foot of the screen, with the space under it.
pub fn room(ctx: &Context) -> f32 {
    ctx.theme.control_height.max(HEIGHT) + 22.0
}

/// What the bar remembers: the row it shows and the one it replaced.
#[derive(Clone, Default)]
struct Swap {
    key: u64,
    from: Vec<Mark>,
    shown: Vec<Mark>,
    changed: f64,
}

/// Draws the bar centered above `bottom` (the lower edge of the room it has).
/// `key` names the row of buttons: when it changes, the capsule moves to the
/// new row. Returns the index of the button tapped.
pub fn show(ui: &mut Ui, id: &'static str, area: Rect, key: u64, items: &[Item]) -> Option<usize> {
    let bar_id = ui.make_id(id);
    let n = items.len().max(1);
    let cell = ((area.width() - 32.0 - 2.0 * PAD) / n as f32).clamp(44.0, CELL);
    let target_w = cell * n as f32 + 2.0 * PAD;
    let marks: Vec<Mark> = items.iter().map(|i| i.mark).collect();

    // The row changed: the old icons go while the capsule changes width.
    let mut swap: Swap = ui.ctx.get(bar_id.with("swap"));
    if swap.shown.is_empty() {
        swap = Swap { key, from: Vec::new(), shown: marks.clone(), changed: f64::MIN };
    } else if swap.key != key {
        swap = Swap { key, from: std::mem::take(&mut swap.shown), shown: marks.clone(), changed: ui.ctx.time };
    }
    let k = ((ui.ctx.time - swap.changed) / 0.28).clamp(0.0, 1.0) as f32;
    if k < 1.0 {
        ui.ctx.request_repaint();
    } else {
        swap.from.clear();
    }
    ui.ctx.set(bar_id.with("swap"), swap.clone());

    let tune = rust_glass::motion::glass::morph(&ui.ctx.motion());
    let w = ui.ctx.animate(bar_id.with("width"), target_w, tune);
    let y = area.max.y - 10.0;
    let rest = Rect::from_min_size(vec2(area.center().x - w * 0.5, y - HEIGHT), vec2(w, HEIGHT));
    let rest_target = Rect::from_center_size(rest.center(), vec2(target_w, HEIGHT));

    let mut clicked = None;
    let mut gels = Vec::with_capacity(n);
    let mut bar = rest;
    let mut press = 0.0f32;
    let origin = rest_target.min.x + PAD;
    for (i, item) in items.iter().enumerate() {
        let cell_rect =
            Rect::from_min_size(vec2(origin + cell * i as f32, rest.min.y), vec2(cell, HEIGHT));
        let res = ui.interact(bar_id.with(("item", i)), cell_rect, Sense::Click);
        if let Some(n) = ui.access(res.id, Role::Button, cell_rect) {
            n.label(item.label);
        }
        if item.enabled {
            ui.ctx.focusable(res.id);
        }
        if res.clicked {
            if item.enabled {
                clicked = Some(i);
                ui.ctx.haptic(Feel::Tap);
            } else {
                ui.ctx.haptic(Feel::Reject);
            }
        }
        let g = PressEffect::update(ui.ctx, &res, if item.enabled { 1.0 } else { 0.0 });
        press = press.max(g.amount);
        if g.amount.abs() > 0.001 {
            // The whole bar swells around the pressed button.
            bar = bar.union(g.rect.shrink2(vec2(0.0, 1.0)));
        }
        if res.hovered {
            tooltip(ui.ctx, res.id, cell_rect, item.label);
        }
        gels.push((g, cell_rect, res.hovered));
    }

    let m = ui.ctx.theme.regular;
    let mut glass = Glass::new(bar, Corner::Capsule, m);
    let a = ui.ctx.prepare_glass(bar_id, &mut glass, true);
    glass.brightness = 0.02 * press;
    glass.glow = gels.iter().filter_map(|g| g.0.glow).max_by(|a, b| a.1.total_cmp(&b.1));
    let ink = a.surface().text_color();
    let wash = a.surface().fill_color();
    let mut p = ui.painter();
    p.glass(&glass);
    // The icons of the row that is leaving, quickly gone.
    let old = swap.from.len().max(1) as f32;
    let leaving = 1.0 - smoothstep(0.0, 0.4, k);
    for (j, mark) in swap.from.iter().enumerate() {
        let x = rest.center().x + (j as f32 - (old - 1.0) * 0.5) * cell;
        icons::draw(&mut p, vec2(x, rest.center().y), 22.0, *mark, ink.fade(leaving));
    }
    let arriving = smoothstep(0.25, 0.8, k);
    for (i, ((g, r, hovered), item)) in gels.iter().zip(items).enumerate() {
        let _ = i;
        if *hovered && item.enabled {
            p.fill(r.shrink2(vec2(4.0, 5.0)), Corner::Capsule, wash.fade(0.8));
        }
        let color = ink;
        let dim = if item.enabled { 1.0 } else { 0.35 };
        icons::draw(&mut p, g.rect.center(), 22.0 * g.scale, item.mark, color.fade(dim * arriving));
    }
    clicked
}
