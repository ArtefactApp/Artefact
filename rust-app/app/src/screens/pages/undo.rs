//! The Undo button of the header: a glass circle that turns into a small menu
//! ("Undo Delete pages", "Redo Move page") when tapped, the way the library's
//! `MenuButton` morphs. It is `MenuButton` again with one of our own glyphs
//! in place of a library icon, so it hands its glass to the morph, takes it
//! back, and draws its glyph above the morph until the glyph is gone.

use rust_glass::accessibility::Role;
use rust_glass::context::Cursor;
use rust_glass::geometry::smoothstep;
use rust_glass::prelude::*;
use rust_glass::widgets::popup::{fold_offset, glyph_alpha, hand_over, over_morph, popup, publish_look};
use rust_glass::widgets::press::PressEffect;

use super::icons::{self, Glyph};

/// What the menu chose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Undo,
    Redo,
}

/// The button, and its menu while open. `undo` and `redo` are what each
/// would do (an item shows only when there is something to do). Returns the
/// choice made this frame.
pub fn show(ui: &mut Ui, undo: Option<&str>, redo: Option<&str>) -> Option<Choice> {
    let h = ui.ctx.theme.control_height;
    let r = ui.allocate_response(vec2(h, h), Sense::Click);
    ui.ctx.focusable(r.id);
    if r.hovered {
        ui.ctx.cursor = Cursor::Pointer;
    }
    if r.clicked && !ui.ctx.popup_open(r.id) {
        ui.ctx.set_popup(r.id, true);
        PressEffect::settle(ui.ctx, r.id);
    }
    let open = ui.ctx.popup_open(r.id);
    if let Some(n) = ui.access(r.id, Role::Button, r.rect) {
        n.label("Undo and redo").expanded(open);
    }
    let mut gel = PressEffect::update(ui.ctx, &r, 1.0);
    // It takes the folding menu's nudge with it.
    gel.rect = gel.rect.translate(fold_offset(ui.ctx, r.id));
    ui.ctx.set(r.id.with("shape"), Some((ui.ctx.frame, gel.rect)));
    // While its menu is out the button is the morph: it draws no glass.
    let handed = hand_over(ui.ctx, r.id);
    let m = ui.ctx.theme.regular;
    let mut g = Glass::new(gel.rect, Corner::Capsule, m);
    let a = ui.ctx.prepare_glass(r.id, &mut g, true);
    gel.apply(&mut g);
    if handed {
        publish_look(ui.ctx, r.id, m, &g);
    }
    g.presence = if handed { 0.0 } else { 1.0 };
    ui.painter().glass(&g);
    let glyph = glyph_alpha(ui.ctx, r.id, 0.22);
    let ink = a.surface().text_color().fade(glyph);
    let glyph_kind = if undo.is_some() || redo.is_none() { Glyph::Undo } else { Glyph::Redo };
    let at = gel.rect.center();
    {
        let mut p = if handed { over_morph(ui, r.id) } else { ui.painter() };
        icons::draw_glyph(&mut p, at, 19.0 * gel.scale, glyph_kind, ink);
    }
    ui.focus_ring(r.id, gel.rect, Corner::Capsule);

    let mut chosen = None;
    let mut close = false;
    popup(ui.ctx, r.id, r.rect, 224.0, |ui| {
        if let Some(label) = undo
            && ui.add(MenuItem::new(&format!("Undo {label}"))).clicked()
        {
            chosen = Some(Choice::Undo);
            close = true;
        }
        if let Some(label) = redo
            && ui.add(MenuItem::new(&format!("Redo {label}"))).clicked()
        {
            chosen = Some(Choice::Redo);
            close = true;
        }
    });
    if close {
        ui.ctx.set_popup(r.id, false);
    }
    chosen
}
