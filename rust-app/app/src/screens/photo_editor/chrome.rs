//! The editor's floating glass, after iOS 27 Photos: Cancel and Done, Undo and
//! Redo in one capsule, the mode's name, More, and the mode bar at the foot.
//! Five pieces of glass, none on another, with nothing but the ground or the
//! picture behind them.

use rust_glass::accessibility::Role;
use rust_glass::context::Cursor;
use rust_glass::geometry::smoothstep;
use rust_glass::prelude::*;
use rust_glass::widgets::button::tinted;
use rust_glass::widgets::popup::{fold_offset, glyph_alpha, hand_over, popup_from, publish_look};
use rust_glass::widgets::press::{PressEffect, flat_press};

use super::controls::{ink, lit};
use super::marks::SKY;
use crate::kit::doc_shell::{self as shell, Metrics, Swap, Symbol};
use crate::kit::line_icons::{self, Line};
use crate::kit::menu::{Art, Cell, cells, menu_divider};
use crate::screens::viewer::icons::Glyph;

/// What a tap on the glass asks for.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    /// Leave; asked for again from the menu when there are changes.
    Cancel,
    Done,
    Undo,
    Redo,
    RotateLeft,
    RotateRight,
    Flip,
    ShowOriginal,
    Revert,
}

/// What the top rows show.
pub struct Top<'a> {
    pub changed: bool,
    pub undo: bool,
    pub redo: bool,
    /// The picture as it was is being shown.
    pub original: bool,
    pub mode: &'a str,
}

/// The id of the menu Cancel opens when there is something to lose.
pub fn discard_menu() -> Id {
    Id::new("photo discard menu")
}

/// The height of the two top rows and the room between them.
pub const TOP: f32 = shell::BUTTON * 2.0 + 10.0;
/// The mode bar's height.
pub const MODES_H: f32 = 58.0;

/// A glass capsule that says a word; `menu` is the menu it can open, which
/// then grows out of it.
pub(crate) fn word(ui: &mut Ui, rect: Rect, text: &str, tint: Option<Color>, menu: Option<Id>) -> bool {
    let id = ui.make_id(("photo word", text));
    let r = ui.interact(id, rect, Sense::Click);
    let gel = PressEffect::update(ui.ctx, &r, 1.0);
    if r.clicked {
        ui.ctx.haptic(Feel::Tap);
    }
    if let Some(n) = ui.access(id, Role::Button, rect) {
        n.label(text);
    }
    ui.ctx.focusable(id);
    if r.hovered {
        ui.ctx.cursor = Cursor::Pointer;
    }
    let mut material = ui.ctx.theme.regular;
    if let Some(c) = tint {
        material = tinted(material, c);
    }
    let shape = match menu {
        Some(mid) => gel.rect.translate(fold_offset(ui.ctx, mid)),
        None => gel.rect,
    };
    let mut g = Glass::new(shape, Corner::Capsule, material);
    let a = ui.ctx.prepare_glass(id, &mut g, true);
    gel.apply(&mut g);
    let mut fade = 1.0;
    match menu {
        Some(mid) if hand_over(ui.ctx, mid) => {
            publish_look(ui.ctx, mid, material, &g);
            fade = glyph_alpha(ui.ctx, mid, 0.22);
        }
        _ => ui.painter().glass(&g),
    }
    let color = if tint.is_some() { Color::WHITE } else { a.surface().text_color() };
    let l = ui.layout_text(text, &TextStyle::new(17.0).weight(Weight::Semibold));
    match menu {
        Some(mid) => rust_glass::widgets::popup::above_morph(ui, mid, |ui| ui.painter().text(shape.center() - l.size * 0.5, &l, color.fade(fade))),
        None => ui.painter().text(shape.center() - l.size * 0.5, &l, color.fade(fade)),
    }
    if let Some(mid) = menu {
        ui.ctx.set(mid.with("shape"), Some((ui.ctx.frame, shape)));
    }
    r.clicked
}

/// Undo and Redo in one capsule.
fn history(ui: &mut Ui, rect: Rect, can: [bool; 2]) -> Option<Act> {
    let id = ui.make_id("photo history");
    let items = [
        (Act::Undo, Glyph::Undo, "Undo"),
        (Act::Redo, Glyph::Redo, "Redo"),
    ];
    let half = rect.width() * 0.5;
    let mut hit = None;
    let mut bar = rect;
    let mut glow = None;
    let mut press: f32 = 0.0;
    let mut gels = Vec::with_capacity(2);
    for (i, (act, _, label)) in items.iter().enumerate() {
        let cell = Rect::from_min_size(vec2(rect.min.x + half * i as f32, rect.min.y), vec2(half, rect.height()));
        let cid = id.with(i);
        let r = ui.interact(cid, cell, if can[i] { Sense::Click } else { Sense::Hover });
        if let Some(n) = ui.access(cid, Role::Button, cell) {
            n.label(*label);
        }
        if can[i] {
            ui.ctx.focusable(cid);
            if r.clicked {
                ui.ctx.haptic(Feel::Tap);
                hit = Some(*act);
            }
        }
        let g = PressEffect::update(ui.ctx, &r, 1.0);
        press = press.max(g.amount);
        if g.amount.abs() > 0.001 {
            bar = bar.union(g.rect.shrink2(vec2(0.0, 1.0)));
        }
        glow = glow.or(g.glow);
        gels.push((g, cell.center()));
    }
    let mut g = Glass::new(bar, Corner::Capsule, ui.ctx.theme.regular);
    let a = ui.ctx.prepare_glass(id, &mut g, true);
    g.brightness = 0.02 * press;
    g.glow = glow;
    ui.painter().glass(&g);
    let color = a.surface().text_color();
    for (i, (_, glyph, _)) in items.iter().enumerate() {
        let (gel, center) = &gels[i];
        let inward = if i == 0 { 2.0 } else { -2.0 };
        let c = *center + vec2(gel.rect.center().x - center.x + inward, 0.0);
        let on = ui.ctx.animate_bool(id.with(("on", i)), can[i], Tuning::new(0.2, 1.0));
        Symbol::Glyph(*glyph).draw(ui, c, gel.scale, color.fade(0.3 + 0.7 * on));
    }
    hit
}

/// The two top rows.
pub fn top(ctx: &mut Context, m: &Metrics, t: &Top, swap: &mut Swap) -> Option<Act> {
    let id = Id::new("photo top");
    let layer = ctx.layer(id, Order::Bar);
    let area = Rect::from_min_size(vec2(m.screen.min.x, m.top), vec2(m.screen.width(), TOP));
    let mut ui = Ui::new(ctx, layer, id, area);
    let (left, right) = (m.screen.min.x + m.side, m.screen.max.x - m.side);
    let mut hit = None;

    let cancel = crate::i18n::tr("common_cancel");
    let done = crate::i18n::tr("common_done");
    let style = TextStyle::new(17.0).weight(Weight::Semibold);
    let cw = ui.layout_text(cancel, &style).size.x + 32.0;
    let dw = ui.layout_text(done, &style).size.x + 36.0;
    let menu = discard_menu();
    let cancel_rect = Rect::from_min_size(vec2(left, m.top), vec2(cw, shell::BUTTON));
    if word(&mut ui, cancel_rect, cancel, None, Some(menu)) {
        if t.changed {
            ui.ctx.set_popup(menu, true);
        } else {
            hit = Some(Act::Cancel);
        }
    }
    let done_rect = Rect::from_min_size(vec2(right - dw, m.top), vec2(dw, shell::BUTTON));
    if word(&mut ui, done_rect, done, t.changed.then_some(SKY), None) {
        hit = Some(Act::Done);
    }

    let y = m.top + shell::BUTTON + 10.0;
    let pair = Rect::from_min_size(vec2(left, y), vec2(shell::PAIR, shell::BUTTON));
    if let Some(a) = history(&mut ui, pair, [t.undo, t.redo]) {
        hit = Some(a);
    }

    let name = t.mode.to_uppercase();
    let style = TextStyle::new(13.0).weight(Weight::Semibold);
    swap.set(ui.ctx, &name);
    let l = ui.layout_text(&name, &style);
    let at = vec2(m.screen.center().x - l.size.x * 0.5, y + (shell::BUTTON - l.size.y) * 0.5);
    let color = ink(ui.ctx.theme.dark).fade(0.6);
    swap.draw(&mut ui, at, &style, color);

    let more = Rect::from_min_size(vec2(right - shell::BUTTON, y), Vec2::splat(shell::BUTTON));
    let (changed, original) = (t.changed, t.original);
    ui.in_rect("photo more", more, |ui| {
        let mut close = false;
        let r = shell::menu_circle(ui, Symbol::More, "More", 250.0, |ui| {
            let quick = [
                Cell { art: Art::Line(Line::RotateCcw), label: "Left", name: "Rotate Left", enabled: true },
                Cell { art: Art::Line(Line::RotateCw), label: "Right", name: "Rotate Right", enabled: true },
                Cell { art: Art::Line(Line::Flip), label: "Flip", name: "Flip", enabled: true },
            ];
            if let Some(i) = cells(ui, &quick) {
                hit = Some([Act::RotateLeft, Act::RotateRight, Act::Flip][i]);
                close = true;
            }
            menu_divider(ui);
            if ui.add(MenuItem::new("Show Original").icon(Icon::Eye).checked(original)).clicked() {
                hit = Some(Act::ShowOriginal);
                close = true;
            }
            if ui.add(MenuItem::new("Revert to Original").icon(Icon::Undo).disabled(!changed).destructive()).clicked() {
                hit = Some(Act::Revert);
                close = true;
            }
        });
        if close {
            ui.ctx.set_popup(r.id, false);
        }
    });

    // Cancel's question, out of Cancel.
    let mut close = false;
    popup_from(ui.ctx, menu, cancel_rect, cancel_rect, 250.0, |ui| {
        if ui.add(MenuItem::new("Discard Changes").icon(Icon::Trash).destructive()).clicked() {
            hit = Some(Act::Cancel);
            close = true;
        }
        if ui.add(MenuItem::new("Keep Editing").icon(Icon::Pencil)).clicked() {
            close = true;
        }
    });
    if close {
        ui.ctx.set_popup(menu, false);
    }
    hit
}

/// The mode bar: the five modes, a marker over the one in use that slides to
/// `thumb` (in cells). Returns the mode tapped.
pub fn modes(
    ctx: &mut Context,
    rect: Rect,
    modes: &[(Line, &'static str)],
    thumb: f32,
    current: usize,
) -> Option<usize> {
    let id = Id::new("photo modes");
    let layer = ctx.layer(id, Order::Bar);
    let mut ui = Ui::new(ctx, layer, id, rect);
    let mut picked = None;
    let inner = rect.shrink2(vec2(8.0, 0.0));
    let cell_w = inner.width() / modes.len() as f32;
    let mut g = Glass::new(rect, Corner::Capsule, ui.ctx.theme.regular);
    let a = ui.ctx.prepare_glass(id, &mut g, true);
    ui.painter().glass(&g);
    // A touch on the bar is not the picture's.
    ui.ctx.interact(id.with("block"), rect, Rect::EVERYTHING, layer, Sense::Hover);
    let color = a.surface().text_color();
    let dark = a.surface().text_color().r > 0.5;
    for (i, (icon, label)) in modes.iter().enumerate() {
        let r = Rect::from_min_size(vec2(inner.min.x + cell_w * i as f32, inner.min.y), vec2(cell_w, inner.height()));
        let hit = ui.interact(ui.make_id(("mode", i)), r, Sense::Click);
        if let Some(n) = ui.access(hit.id, Role::Button, r) {
            n.label(crate::i18n::tt(label));
            if i == current {
                n.selected(true);
            }
        }
        ui.ctx.focusable(hit.id);
        let sink = flat_press(ui.ctx, &hit);
        let near = 1.0 - smoothstep(0.0, 1.0, (thumb - i as f32).abs());
        let tint = color.lerp(lit(dark), near);
        line_icons::draw(&mut ui, vec2(r.center().x, r.min.y + 23.0), 20.0 * sink, *icon, tint);
        let l = ui.layout_text(crate::i18n::tt(label), &TextStyle::new(10.5).weight(Weight::Semibold).truncate(cell_w - 2.0));
        ui.painter().text(vec2(r.center().x - l.size.x * 0.5, r.min.y + 37.0), &l, tint);
        if hit.clicked {
            picked = Some(i);
        }
    }
    let marker = vec2(inner.min.x + cell_w * (thumb + 0.5), rect.min.y + 7.0);
    let dot = Rect::from_center_size(marker, vec2(5.0, 5.0));
    ui.painter().fill(dot, Corner::Capsule, lit(dark));
    picked
}
