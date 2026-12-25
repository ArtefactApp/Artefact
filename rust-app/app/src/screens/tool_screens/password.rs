//! A password field: a lock before the text, an eye at the end that shows or
//! hides it, and a ring that turns red when the text is wrong. The library's
//! text field has neither the lock, the eye nor an error ring, so the field
//! is the library's `TextEdit` without its frame, on the glass of a field.

use std::hash::Hash;

use rust_glass::prelude::*;
use rust_glass::widgets::press::flat_press;

use crate::kit::tool_icons::{self, ToolGlyph};

/// Width of the eye's button, at the end of the field.
const EYE: f32 = 44.0;

/// Draws the field. Returns `true` in the frame the eye was tapped.
pub fn show(ui: &mut Ui, id: impl Hash, text: &mut String, hint: &str, visible: bool, error: bool) -> bool {
    let id = ui.make_id(id);
    let h = ui.ctx.theme.control_height + 10.0;
    let w = ui.available_width();
    let rect = ui.allocate(vec2(w, h));
    let mut m = ui.ctx.theme.regular;
    m.blur = m.blur.max(4.0);
    let surface = ui.glass(id, rect, Corner::Capsule, m, true);
    let (soft, accent) = (surface.secondary_color(), ui.ctx.theme.accent);

    // The text, between the lock and the eye.
    let field = Rect::from_center_size(
        vec2(rect.min.x + (w - EYE) * 0.5, rect.center().y),
        vec2(w - EYE, ui.ctx.theme.control_height),
    );
    let mut focused = false;
    ui.in_rect(id.with("text"), field, |ui| {
        ui.surface = surface;
        // The icon makes the room the lock is drawn in.
        let mut edit = TextEdit::new(text).hint(hint).icon(Icon::Eye).frameless().width(field.width());
        if !visible {
            edit = edit.password();
        }
        focused = ui.add(edit).focused;
    });

    // The lock, red while the text is wrong.
    let lock = if error { Color::RED } else { soft };
    tool_icons::draw(ui, vec2(rect.min.x + 24.0, rect.center().y), 17.0, ToolGlyph::Lock, lock);

    // The ring: the accent while typing, red while wrong.
    let ring = ui.ctx.animate_bool(id.with("ring"), focused || error, Tuning::SMOOTH).clamp(0.0, 1.0);
    let red = ui.ctx.animate_bool(id.with("red"), error, Tuning::SMOOTH).clamp(0.0, 1.0);
    let color = accent.lerp(Color::RED, red).alpha(0.85 * ring);
    ui.painter().stroke(rect.expand(1.0), Corner::Capsule, 2.0, color);

    // The eye.
    let eye =
        Rect::from_center_size(vec2(rect.max.x - EYE * 0.5 - 2.0, rect.center().y), Vec2::splat(EYE - 6.0));
    let r = ui.interact(id.with("eye"), eye, Sense::Click);
    if let Some(n) = ui.access(r.id, rust_glass::accessibility::Role::Button, eye) {
        n.label(if visible { crate::i18n::tr("ui_hide_password") } else { crate::i18n::tr("ui_show_password") });
    }
    if r.hovered {
        ui.ctx.cursor = rust_glass::context::Cursor::Pointer;
    }
    let sink = flat_press(ui.ctx, &r);
    let at = eye.center();
    if visible {
        ui.painter().icon(at, 20.0 * sink, Icon::Eye, accent);
    } else {
        tool_icons::draw(ui, at, 20.0 * sink, ToolGlyph::EyeOff, soft);
    }
    r.clicked
}
