//! A glass button with one of this app's own glyphs before its label. The
//! library's `Button` takes only the icons of `Icon`; this one is drawn the
//! same way, on the same glass, with the same press.

use rust_glass::prelude::*;
use rust_glass::widgets::press::PressEffect;

use crate::kit::tool_icons::{self, ToolGlyph};

/// Draws the button `width` points wide (or as wide as its content when 0).
/// `glyph_color` tints the glyph; the label keeps the ink of the glass.
pub fn show(
    ui: &mut Ui,
    id: impl std::hash::Hash,
    glyph: ToolGlyph,
    label: &str,
    width: f32,
    glyph_color: Option<Color>,
) -> Response {
    let h = ui.ctx.theme.control_height + 4.0;
    let style = TextStyle::new(15.0).weight(Weight::Semibold);
    let text = ui.layout_text(label, &style);
    let content = 18.0 + 8.0 + text.size.x;
    let w = if width > 0.0 { width } else { content + 32.0 };
    let rect = ui.allocate(vec2(w, h));
    let id = ui.make_id(id);
    let r = ui.interact(id, rect, Sense::Click);
    ui.ctx.focusable(id);
    let strength = if ui.enabled { 1.0 } else { 0.0 };
    let gel = PressEffect::update(ui.ctx, &r, strength);
    if r.clicked {
        ui.ctx.haptic(Feel::Tap);
    }
    if let Some(n) = ui.access(id, rust_glass::accessibility::Role::Button, rect) {
        n.label(label);
    }
    let on_glass = ui.surface.is_glass();
    let ink = if on_glass {
        let fill = ui.surface.fill_color();
        ui.painter().fill(gel.rect, Corner::Capsule, fill);
        ui.surface.text_color()
    } else {
        let mut g = Glass::new(gel.rect, Corner::Capsule, ui.ctx.theme.regular);
        let a = ui.ctx.prepare_glass(id, &mut g, true);
        gel.apply(&mut g);
        ui.painter().glass(&g);
        a.surface().text_color()
    };
    let c = gel.rect.center();
    let total = content * gel.scale;
    let x = c.x - total * 0.5;
    tool_icons::draw(ui, vec2(x + 9.0 * gel.scale, c.y), 18.0 * gel.scale, glyph, glyph_color.unwrap_or(ink));
    let tr = Rect::from_center_size(vec2(x + (26.0 + text.size.x * 0.5) * gel.scale, c.y), text.size);
    ui.painter().text_centered(tr, &text, ink, gel.scale);
    ui.focus_ring(id, gel.rect, Corner::Capsule);
    r
}
