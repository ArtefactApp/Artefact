//! Customize toolbar (Kotlin `CustomizeDock`): the tools the dock holds, on a
//! capsule where they jiggle; drag one along it to move it, tap one to take it
//! off; the rest wait below as tiles, tap one to put it on (a full dock drops
//! its last tool). The tick keeps the arrangement, the cross leaves it. The
//! choice is kept in `ViewerPrefs::bar`.

use rust_glass::accessibility::Role;
use rust_glass::prelude::*;
use super::sheets::pressed;

use super::icons::{self, Glyph};
use super::quick::{self, QuickTool, PDF_BAR, PDF_MORE};
use crate::mock::ViewerPrefs;

/// Every PDF tool the toolbar can hold.
fn all() -> Vec<QuickTool> {
    PDF_BAR.iter().chain(PDF_MORE.iter()).copied().collect()
}

/// The tools of the dock and of More tools for a PDF, with the choice applied.
pub fn arrangement(prefs: &ViewerPrefs) -> (Vec<QuickTool>, Vec<QuickTool>) {
    if prefs.bar.is_empty() {
        return (PDF_BAR.to_vec(), PDF_MORE.to_vec());
    }
    let every = all();
    let bar: Vec<QuickTool> =
        prefs.bar.iter().filter_map(|n| every.iter().copied().find(|t| t.label() == n)).collect();
    let more = every.iter().copied().filter(|t| !bar.contains(t)).collect();
    (bar, more)
}

/// Puts `tool` on the bar, dropping the last one when `slots` are taken.
pub fn put_on(bar: &mut Vec<QuickTool>, tool: QuickTool, slots: usize) {
    if bar.contains(&tool) {
        return;
    }
    if bar.len() >= slots.max(1) {
        bar.pop();
    }
    bar.push(tool);
}

/// Moves `tool` before the `before`th of the others.
pub fn move_to(bar: &mut Vec<QuickTool>, tool: QuickTool, before: usize) {
    let Some(i) = bar.iter().position(|t| *t == tool) else { return };
    bar.remove(i);
    bar.insert(before.min(bar.len()), tool);
}

#[derive(Default)]
pub struct Customize {
    pub open: bool,
    /// The arrangement being made (kept only on the tick).
    bar: Vec<QuickTool>,
    loaded: bool,
    /// The tool under the finger and where it is.
    drag: Option<(QuickTool, Vec2)>,
}

const CAPSULE_H: f32 = 60.0;
const TILE_H: f32 = 98.0;

impl Customize {
    pub fn ui(&mut self, ctx: &mut Context, prefs: &mut ViewerPrefs) {
        let id = Id::new("viewer customize");
        if !self.open && !ctx.popup_open(id) {
            self.loaded = false;
            return;
        }
        let slots = quick::slots(ctx.screen.width());
        if !self.loaded {
            self.loaded = true;
            self.bar = arrangement(prefs).0;
            self.bar.truncate(slots);
            self.drag = None;
        }
        let mut open = self.open;
        let w = (ctx.screen.width() - 16.0).min(480.0);
        let h = (ctx.screen.height() * 0.78).min(640.0);
        let mut bar = std::mem::take(&mut self.bar);
        let mut drag = self.drag;
        let mut save = false;
        let mut cancel = false;
        sheet(ctx, id, &mut open, w, h, |ui| {
            let ink = ui.surface.text_color();
            let sec = ui.surface.secondary_color();
            let width = ui.available_width();

            // The title, a cross and the blue tick.
            let head = ui.allocate(vec2(width, 40.0));
            let title = ui.layout_text("Customize toolbar", &TextStyle::new(18.0).weight(Weight::Bold));
            ui.painter().text(vec2(head.min.x, head.center().y - title.size.y * 0.5), &title, ink);
            let tick = Rect::from_min_size(vec2(head.max.x - 36.0, head.min.y + 2.0), Vec2::splat(36.0));
            let cross = tick.translate(vec2(-44.0, 0.0));
            if round_button(ui, "custom cross", cross, Glyph::Close, ink.alpha(0.10), ink, "Cancel") {
                cancel = true;
            }
            if round_button(ui, "custom tick", tick, Glyph::Check, Color::hex(0x2E9BFF), Color::WHITE, "Save toolbar") {
                save = true;
            }
            ui.styled_text(
                &format!("Drag along the bar to reorder, tap to remove. The bar holds {slots} tools."),
                TextStyle::new(13.0).wrap(width),
                sec,
            );
            ui.space(12.0);
            header(ui, "ON THE BAR", sec);

            // The dock as it looks on the page.
            let cap = ui.allocate(vec2(width, CAPSULE_H));
            ui.painter().fill(cap, Corner::Capsule, ink.alpha(0.07));
            ui.painter().stroke(cap, Corner::Capsule, 1.0, ink.alpha(0.14));
            let inner = cap.shrink2(vec2(6.0, 0.0));
            let cell = inner.width() / slots as f32;
            let now = ui.ctx.time;
            let mut removed = None;
            let mut dropped = None;
            for (i, t) in bar.clone().into_iter().enumerate() {
                let r = Rect::from_min_size(vec2(inner.min.x + cell * i as f32, inner.min.y), vec2(cell, CAPSULE_H));
                let tid = ui.make_id(("custom dock", t));
                let res = ui.interact(tid, r, Sense::Drag);
                if res.pressed || res.held {
                    ui.ctx.claim_touch(tid);
                }
                if let Some(n) = ui.access(tid, Role::Button, r) {
                    n.label(format!("Remove {} from the bar", t.title()));
                }
                let at = res.pointer.unwrap_or(r.center());
                let moved = (at - ui.ctx.input.press_origin).length() > 8.0;
                if res.pressed {
                    ui.ctx.haptic(Feel::Press);
                }
                if res.held && (moved || drag.is_some_and(|d| d.0 == t)) {
                    drag = Some((t, at));
                } else if res.released {
                    if drag.is_some_and(|d| d.0 == t) {
                        dropped = Some((t, at));
                        drag = None;
                    } else if !moved {
                        removed = Some(t);
                    }
                }
                let under = drag.is_some_and(|d| d.0 == t);
                // A jiggle, each its own step, while nothing is dragged.
                let turn = if ui.ctx.theme.reduce_motion || drag.is_some() {
                    0.0
                } else {
                    ((now * 22.0 + i as f64 * 1.7).sin() * 0.026) as f32
                };
                icons::draw(ui, r.center(), 23.0, t.glyph(), ink.fade(if under { 0.3 } else { 1.0 }), turn);
            }
            for i in bar.len()..slots {
                let c = vec2(inner.min.x + cell * (i as f32 + 0.5), inner.center().y);
                ui.painter().fill(Rect::from_center_size(c, Vec2::splat(8.0)), Corner::Capsule, ink.alpha(0.18));
            }
            if !ui.ctx.theme.reduce_motion {
                ui.ctx.request_repaint();
            }
            // The bar makes room for the tool while it is over it.
            if let Some((t, at)) = dropped.or(drag)
                && cap.expand(14.0).contains(at)
            {
                let before = bar
                    .iter()
                    .filter(|b| **b != t)
                    .enumerate()
                    .filter(|(k, _)| inner.min.x + cell * (*k as f32 + 0.5) < at.x)
                    .count();
                if bar.iter().position(|b| *b == t) != Some(before) {
                    move_to(&mut bar, t, before);
                    ui.ctx.haptic(Feel::Tick);
                }
            }
            if let Some(t) = removed
                && bar.len() > 1
            {
                bar.retain(|b| *b != t);
                ui.ctx.haptic(Feel::Tick);
            }

            ui.space(14.0);
            header(ui, "OFF THE BAR", sec);
            let height = (ui.max_rect.max.y - ui.next_pos().y - 52.0).max(TILE_H);
            let rest: Vec<QuickTool> = all().into_iter().filter(|t| !bar.contains(t)).collect();
            ScrollArea::new().id("viewer customize scroll").height(height).hide_bars().fade(12.0, 14.0).show(ui, |ui| {
                ui.spacing = 0.0;
                let width = ui.available_width();
                let cell = width / 4.0;
                for row in rest.chunks(4) {
                    let area = ui.allocate(vec2(width, TILE_H));
                    for (k, t) in row.iter().enumerate() {
                        let r = Rect::from_min_size(area.min + vec2(cell * k as f32, 0.0), vec2(cell, TILE_H));
                        if tile(ui, r, *t, ink) {
                            put_on(&mut bar, *t, slots);
                            ui.ctx.haptic(Feel::Tick);
                        }
                    }
                }
            });
            ui.space(8.0);
            if ui.add(Button::new("Reset").width(ui.available_width())).clicked() {
                bar = PDF_BAR.to_vec();
                bar.truncate(slots);
                ui.ctx.haptic(Feel::Tap);
            }
            // The tool under the finger, lifted.
            if let Some((t, at)) = drag {
                let r = Rect::from_center_size(at, Vec2::splat(58.0));
                icon_square(ui, r, t);
            }
        });
        self.bar = bar;
        self.drag = drag;
        if save {
            // The tools beyond the bar's room keep their place after it.
            let mut kept: Vec<String> = self.bar.iter().map(|t| t.label().to_string()).collect();
            if self.bar == PDF_BAR[..PDF_BAR.len().min(slots)] {
                kept.clear();
            }
            prefs.bar = kept;
        }
        self.open = open && !save && !cancel;
    }
}

fn header(ui: &mut Ui, text: &str, color: Color) {
    ui.styled_text(text, TextStyle::new(11.5).weight(Weight::Bold), color);
    ui.space(6.0);
}

fn round_button(ui: &mut Ui, key: &str, r: Rect, glyph: Glyph, fill: Color, ink: Color, label: &str) -> bool {
    let id = ui.make_id(key);
    let res = ui.interact(id, r, Sense::Click);
    let k = pressed(ui.ctx, &res);
    if let Some(n) = ui.access(id, Role::Button, r) {
        n.label(label);
    }
    if res.clicked {
        ui.ctx.haptic(Feel::Tap);
    }
    ui.painter().fill(r, Corner::Capsule, fill.fade(1.0 - 0.3 * k));
    icons::draw(ui, r.center(), 18.0, glyph, ink, 0.0);
    res.clicked
}

/// A tool's square in its own colour (lighter at the top), glyph in white.
fn icon_square(ui: &mut Ui, r: Rect, t: QuickTool) {
    let hue = t.hue();
    ui.painter().gradient(r, 16.0, hue.lerp(Color::WHITE, 0.18), hue, vec2(0.0, 1.0));
    icons::draw(ui, r.center(), r.width() * 0.5, t.glyph(), Color::WHITE, 0.0);
}

fn tile(ui: &mut Ui, r: Rect, t: QuickTool, ink: Color) -> bool {
    let id = ui.make_id(("custom tile", t));
    let res = ui.interact(id, r, Sense::Click);
    let k = pressed(ui.ctx, &res);
    if let Some(n) = ui.access(id, Role::Button, r) {
        n.label(format!("Add {} to the bar", t.title()));
    }
    let size = 54.0 * (1.0 - 0.06 * k);
    let square = Rect::from_center_size(vec2(r.center().x, r.min.y + 33.0), Vec2::splat(size));
    icon_square(ui, square, t);
    let name = ui.layout_text(
        t.title(),
        &TextStyle::new(11.5).wrap(r.width() - 4.0).max_lines(2).align(TextAlign::Center),
    );
    ui.painter().text(vec2(r.center().x - name.size.x * 0.5, r.min.y + 64.0), &name, ink);
    res.clicked
}

#[cfg(test)]
mod tests {
    use super::*;
    use QuickTool::*;

    #[test]
    fn a_full_bar_drops_its_last_tool() {
        let mut bar = vec![Edit, Comment, Draw];
        put_on(&mut bar, Ocr, 3);
        assert_eq!(bar, vec![Edit, Comment, Ocr]);
        put_on(&mut bar, Edit, 3);
        assert_eq!(bar.len(), 3);
        put_on(&mut bar, Scan, 4);
        assert_eq!(bar, vec![Edit, Comment, Ocr, Scan]);
    }

    #[test]
    fn a_tool_moves_along_the_bar() {
        let mut bar = vec![Edit, Comment, Draw];
        move_to(&mut bar, Draw, 0);
        assert_eq!(bar, vec![Draw, Edit, Comment]);
        move_to(&mut bar, Draw, 9);
        assert_eq!(bar, vec![Edit, Comment, Draw]);
    }
}
