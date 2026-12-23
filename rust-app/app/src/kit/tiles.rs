//! A row of picture tiles to pick one from: a small drawing in a rounded
//! frame, a ring and a tick on the chosen one, and its name below. The theme,
//! app font and wallpaper pickers of Settings are made of these.

use std::hash::Hash;

use rust_glass::accessibility::Role;
use rust_glass::context::Cursor;
use rust_glass::motion::glass;
use rust_glass::paint::{Feather, Painter};
use rust_glass::prelude::*;
use rust_glass::widgets::press::flat_press;

/// Space between tiles.
const GAP: f32 = 12.0;
/// Space between a tile and the name under it.
const NAME_GAP: f32 = 7.0;

/// How tall a tile is.
#[derive(Clone, Copy)]
pub enum Height {
    /// Height as a multiple of the width.
    Aspect(f32),
    /// A fixed height, in points.
    Fixed(f32),
}

/// Draws one tile's picture in `rect`. Its arguments are the painter, the
/// rectangle the picture may use and the tile's index.
pub type Picture<'a> = &'a dyn Fn(&mut Painter, Rect, usize);

/// Shows the tiles side by side across the width of `ui`. Returns the index
/// tapped.
pub fn picker(
    ui: &mut Ui,
    id: impl Hash,
    names: &[&str],
    selected: usize,
    height: Height,
    picture: Picture,
) -> Option<usize> {
    let id = ui.make_id(id);
    let n = names.len().max(1);
    let width = ui.available_width();
    let tile_w = ((width - GAP * (n as f32 - 1.0)) / n as f32).max(40.0);
    let tile_h = match height {
        Height::Aspect(a) => tile_w * a,
        Height::Fixed(h) => h,
    };
    let body = ui.ctx.theme.body_size;
    let name_h = ui.ctx.measure("Ag", body, Weight::Semibold).y;
    let block = ui.allocate(vec2(width, tile_h + NAME_GAP + name_h));
    let accent = ui.ctx.theme.accent;
    let mut picked = None;
    for (i, name) in names.iter().enumerate() {
        let x = block.min.x + i as f32 * (tile_w + GAP);
        let hit = Rect::from_min_size(vec2(x, block.min.y), vec2(tile_w, tile_h + NAME_GAP + name_h));
        let rest = Rect::from_min_size(hit.min, vec2(tile_w, tile_h));
        let r = ui.interact(id.with(i), hit, Sense::Click);
        ui.ctx.focusable(r.id);
        if r.hovered {
            ui.ctx.cursor = Cursor::Pointer;
        }
        if r.clicked {
            picked = Some(i);
            ui.ctx.haptic(Feel::Tick);
        }
        if let Some(node) = ui.access(r.id, Role::Button, hit) {
            node.label(*name).selected(i == selected);
        }
        // The chosen tile pops up on the glass spring, the others rest.
        let motion = ui.ctx.motion();
        let lift = ui.ctx.animate(r.id.with("lift"), (i == selected) as u32 as f32, glass::pop(&motion));
        let sink = flat_press(ui.ctx, &r);
        let scale = (0.96 + 0.04 * lift) * sink;
        let tile = rest.scale_from_center(scale, scale);
        let ring = lift.clamp(0.0, 1.0);
        let line = ui.surface.strong_fill_color();
        let (ink, soft) = (ui.surface.text_color(), ui.surface.secondary_color());
        let mut p = ui.painter();
        let inner = tile.shrink(4.0);
        let mask = p.add_mask(inner, 12.0, false, Feather::default());
        p.with_mask(mask, |p| picture(p, inner, i));
        p.stroke(tile.shrink(1.0), 17.0, 1.0, line.fade(1.0 - ring));
        p.stroke(tile.shrink(1.25), 17.0, 2.5, accent.fade(ring));
        if ring > 0.01 {
            let badge =
                Rect::from_center_size(vec2(tile.max.x - 16.0, tile.max.y - 16.0), Vec2::splat(20.0 * ring));
            p.fill(badge, Corner::Capsule, accent);
            p.icon(badge.center(), 12.0 * ring, Icon::Check, Color::WHITE);
        }
        let style = TextStyle::new(body)
            .weight(if i == selected { Weight::Semibold } else { Weight::Regular })
            .truncate(tile_w);
        let label = ui.layout_text(name, &style);
        let at = vec2(x + (tile_w - label.size.x) * 0.5, rest.max.y + NAME_GAP);
        ui.painter().text(at, &label, if i == selected { ink } else { soft });
        ui.focus_ring(r.id, tile, 17.0);
    }
    picked
}
