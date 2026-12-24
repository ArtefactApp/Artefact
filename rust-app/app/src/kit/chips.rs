//! The filter chips of the desk and the tools: 46 points tall, 16 point
//! labels and 22 points at the sides, as in the Kotlin app. They are the
//! library's large button, at a control height that makes it that tall.

use rust_glass::accessibility::Role;
use rust_glass::prelude::*;
use rust_glass::widgets::button::tinted;
use rust_glass::widgets::press::PressEffect;

/// How tall a filter chip is, in points.
pub const HEIGHT: f32 = 46.0;
/// The row that holds chips: the chip and room above and below it for its swell.
pub const ROW: f32 = HEIGHT + 20.0;

/// How far a plain glass chip shows beyond its rectangle: its rim and the
/// light it bends past the edge. A chip filled with the accent (the chosen
/// one) shows none, so the plain ones are laid out this much smaller on every
/// side, and look exactly as big as the chosen one.
pub const OVERHANG: f32 = 1.1;

/// The chosen chip's wash, the Kotlin app's `Candy.Chip` (#EEF27E).
pub const CHIP: Color = Color::rgb(0.933, 0.949, 0.494);
/// The ink on it (#1C2433).
const CHOSEN_INK: Color = Color::rgb(0.11, 0.141, 0.2);

/// Adds a filter chip labelled `label`: [`HEIGHT`] tall as it looks, whether it
/// is the chosen one or not. As in Kotlin the label is Outfit Regular at 16
/// points; the chosen chip is glass washed with [`CHIP`] and its label is dark,
/// the others are plain glass in the surface's ink. `long_press` lets a long
/// press open a context menu on the returned response.
pub fn add(ui: &mut Ui, id: Id, label: &str, selected: bool, long_press: bool) -> Response {
    let text = ui.layout_text(label, &TextStyle::new(16.0).weight(Weight::Regular));
    let slot = ui.allocate(vec2(text.size.x + 44.0, HEIGHT));
    let mut r = ui.interact(id, slot, Sense::Click);
    let gel = PressEffect::update_with(ui.ctx, &r, 1.0, long_press);
    if long_press && r.clicked && gel.bloomed {
        r.clicked = false;
        r.long_pressed = true;
    }
    if r.clicked {
        ui.ctx.haptic(Feel::Tick);
    }
    if let Some(n) = ui.access(id, Role::Button, slot) {
        n.label(label);
        if selected {
            n.selected(true);
        }
    }
    ui.ctx.focusable(id);
    // A context menu morphs out of the chip: its shape now.
    ui.ctx.set(id.with("ctx").with("shape"), Some((ui.ctx.frame, gel.rect)));
    // Plain glass shows its rim beyond its rectangle; the chosen one does not.
    let shape = if selected { gel.rect } else { gel.rect.shrink(OVERHANG) };
    let mut m = ui.ctx.theme.regular;
    if selected {
        m = tinted(m, CHIP);
    }
    let mut g = Glass::new(shape, Corner::Capsule, m);
    let a = ui.ctx.prepare_glass(id, &mut g, true);
    gel.apply(&mut g);
    ui.painter().glass(&g);
    let ink = if selected { CHOSEN_INK } else { a.surface().text_color() };
    ui.painter().text_centered(gel.rect, &text, ink, gel.scale);
    ui.focus_ring(id, shape, Corner::Capsule);
    r
}
