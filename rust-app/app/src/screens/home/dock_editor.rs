//! Customize dock (Kotlin `CustomizeDock`): the tools the viewer's bottom dock
//! holds, and their order. The dock is drawn as its capsule of glyphs: drag
//! one along it to move it, tap one to take it off; tap a tool below to put
//! it on. A full dock makes room by dropping its last tool. The tick keeps the
//! arrangement, the cross (or a swipe down) leaves it.
//!
//! The choice is `ViewerPrefs::bar`, the same one the viewer's own
//! Customize toolbar sheet edits. Settings asks for the sheet with
//! [`request`]; [`overlay`] draws it over any page.

use rust_glass::prelude::*;
use rust_glass::widgets::dialog::sheet;

use crate::kit::glyphs;
use crate::mock::ViewerPrefs;
use crate::screens::viewer::customize::arrangement;
use crate::screens::viewer::quick::{self, PDF_BAR, PDF_MORE, QuickTool};

const OPEN: &str = "dock editor open";
const ID: &str = "dock editor";
const SLOT: f32 = 48.0;

#[derive(Clone, Default)]
struct Work {
    ready: bool,
    bar: Vec<QuickTool>,
    /// The tool being carried: its place, the pointer's x, how far it moved.
    drag: Option<(usize, f32, f32)>,
}

/// Opens the sheet.
pub fn request(ctx: &mut Context) {
    ctx.set(Id::new(OPEN), true);
}

fn every() -> Vec<QuickTool> {
    PDF_BAR.iter().chain(PDF_MORE.iter()).copied().collect()
}

/// Draws the sheet while it is open or leaving.
pub fn overlay(ctx: &mut Context, prefs: &mut ViewerPrefs) {
    let mut open: bool = ctx.get(Id::new(OPEN));
    let id = Id::new(ID);
    if !open && !ctx.popup_open(id) {
        let w: Work = ctx.get(id.with("work"));
        if w.ready {
            ctx.set(id.with("work"), Work::default());
        }
        return;
    }
    let slots = quick::slots(ctx.screen.width());
    let mut w: Work = ctx.get(id.with("work"));
    if !w.ready {
        w.ready = true;
        w.bar = arrangement(prefs).0.into_iter().take(slots).collect();
        w.drag = None;
    }
    let width = (ctx.screen.width() - 16.0).min(480.0);
    let height = (ctx.screen.height() * 0.7).min(560.0);
    let mut keep = false;
    sheet(ctx, id, &mut open, width, height, |ui| {
        let ink = ui.surface.text_color();
        let sec = ui.surface.secondary_color();
        // Title, cross and tick on one row.
        let row = ui.allocate(vec2(ui.available_width(), 40.0));
        let title = ui.layout_text(tr("settings_customize_dock"), &TextStyle::new(18.0).weight(Weight::Semibold));
        ui.painter().text(vec2(row.min.x + 4.0, row.center().y - title.size.y * 0.5), &title, ink);
        let b = 40.0;
        let tick = Rect::from_center_size(vec2(row.max.x - b * 0.5, row.center().y), Vec2::splat(b));
        let cross = Rect::from_center_size(vec2(row.max.x - b * 1.5 - 8.0, row.center().y), Vec2::splat(b));
        if ui.in_rect("dock editor cross", cross, |ui| ui.add(Button::icon_only(Icon::Close)).clicked()) {
            open = false;
        }
        if ui.in_rect("dock editor tick", tick, |ui| ui.add(Button::icon_only(Icon::Check).tinted(Color::BLUE)).clicked()) {
            keep = true;
            open = false;
        }
        ui.space(4.0);
        let hint = format!("Up to {slots} tools. Drag to reorder, tap to take one off.");
        ui.styled_text(&hint, TextStyle::new(13.0).wrap(ui.available_width() - 4.0), sec);
        ui.space(14.0);
        ui.styled_text("ON THE DOCK", TextStyle::new(11.5).weight(Weight::Semibold), sec);
        ui.space(8.0);

        // The dock: a capsule of its glyphs, room left as faint dots.
        let cap = ui.allocate(vec2(ui.available_width(), 56.0));
        ui.painter().fill(cap, Corner::Capsule, ink.alpha(0.07));
        let inner = Rect { min: cap.min + vec2(8.0, 0.0), max: cap.max - vec2(8.0, 0.0) };
        let step = (inner.width() / slots as f32).min(SLOT + 14.0);
        let x0 = inner.center().x - step * slots as f32 * 0.5;
        let centre = |i: usize| vec2(x0 + step * (i as f32 + 0.5), cap.center().y);
        for i in w.bar.len()..slots {
            ui.painter().fill(Rect::from_center_size(centre(i), Vec2::splat(8.0)), Corner::Capsule, ink.alpha(0.18));
        }
        let mut remove = None;
        let mut drop = None;
        let mut carried: Option<(QuickTool, Vec2)> = None;
        for (i, t) in w.bar.clone().into_iter().enumerate() {
            let hit = Rect::from_center_size(centre(i), Vec2::splat(SLOT));
            let r = ui.interact(ui.make_id(("dock editor tool", i)), hit, Sense::Drag);
            let lifted = w.drag.is_some_and(|d| d.0 == i);
            if r.pressed && w.drag.is_none() {
                w.drag = Some((i, r.pointer.map_or(hit.center().x, |p| p.x), 0.0));
            }
            if lifted {
                let (_, _, moved) = w.drag.unwrap();
                if r.held {
                    let x = ui.ctx.pointer_or(hit.center()).x;
                    w.drag = Some((i, x, moved + r.delta.x.abs()));
                } else {
                    // Let go: a tap takes it off, a drag drops it at the nearest place.
                    if moved < 6.0 {
                        remove = Some(i);
                    } else {
                        drop = Some((i, w.drag.unwrap().1));
                    }
                    w.drag = None;
                }
            }
            if lifted && r.held {
                carried = Some((t, vec2(w.drag.unwrap().1, cap.center().y - 6.0)));
            } else {
                glyphs::draw(ui, centre(i), 22.0, t.glyph(), ink);
            }
        }
        if let Some((t, at)) = carried {
            let at = vec2(at.x.clamp(inner.min.x, inner.max.x), at.y);
            ui.painter().fill(Rect::from_center_size(at, Vec2::splat(46.0)), Corner::Capsule, ink.alpha(0.1));
            glyphs::draw(ui, at, 24.0, t.glyph(), ink);
            ui.ctx.request_repaint();
        }
        if let Some(i) = remove
            && w.bar.len() > 1
        {
            w.bar.remove(i);
            ui.ctx.haptic(Feel::Tick);
        }
        if let Some((i, x)) = drop {
            let to = (((x - x0) / step).floor().max(0.0) as usize).min(w.bar.len().saturating_sub(1));
            if to != i {
                let t = w.bar.remove(i);
                w.bar.insert(to, t);
                ui.ctx.haptic(Feel::Tick);
            }
        }

        ui.space(18.0);
        ui.styled_text("OFF THE DOCK", TextStyle::new(11.5).weight(Weight::Semibold), sec);
        ui.space(6.0);
        let rest: Vec<QuickTool> = every().into_iter().filter(|t| !w.bar.contains(t)).collect();
        let cols = 4usize;
        let cell_w = ui.available_width() / cols as f32;
        let mut add = None;
        let area_h = (ui.max_rect.max.y - ui.next_pos().y - 16.0).max(80.0);
        ScrollArea::new().id("dock editor rest").height(area_h).hide_bars().fade(10.0, 14.0).show(ui, |ui| {
            for (n, chunk) in rest.chunks(cols).enumerate() {
                let line = ui.allocate(vec2(cell_w * cols as f32, 76.0));
                for (k, t) in chunk.iter().enumerate() {
                    let cell = Rect::from_min_size(line.min + vec2(cell_w * k as f32, 0.0), vec2(cell_w, 76.0));
                    let r = ui.interact(ui.make_id(("dock editor add", n, k)), cell, Sense::Click);
                    let press = rust_glass::widgets::press::flat_press(ui.ctx, &r);
                    if press > 0.0 {
                        ui.painter().fill(cell.shrink(3.0), 14.0, ink.alpha(0.07 * press));
                    }
                    glyphs::draw(ui, vec2(cell.center().x, cell.min.y + 26.0), 22.0, t.glyph(), ink);
                    let name = ui.layout_text(t.title(), &TextStyle::new(11.5).wrap(cell_w - 6.0).centered());
                    ui.painter().text(vec2(cell.center().x - name.size.x * 0.5, cell.min.y + 46.0), &name, sec);
                    if r.clicked {
                        add = Some(*t);
                    }
                }
            }
        });
        if let Some(t) = add {
            if w.bar.len() >= slots {
                w.bar.pop();
            }
            w.bar.push(t);
            ui.ctx.haptic(Feel::Tick);
        }
    });
    if keep {
        let names: Vec<String> = w.bar.iter().map(|t| t.label().to_string()).collect();
        // The default arrangement is kept as "no choice".
        let default: Vec<String> = PDF_BAR.iter().map(|t| t.label().to_string()).collect();
        prefs.bar = if names == default { Vec::new() } else { names };
        ctx.haptic(Feel::Confirm);
    }
    if !open {
        w.ready = false;
    }
    ctx.set(id.with("work"), w);
    ctx.set(Id::new(OPEN), open);
}
