//! The filter chips of the desk and the tools: 46 points tall, 16 point
//! labels and 22 points at the sides, as in the Kotlin app. They are the
//! library's large button, at a control height that makes it that tall.

use rust_glass::prelude::*;

/// How tall a filter chip is, in points.
pub const HEIGHT: f32 = 46.0;
/// The row that holds chips: the chip and room above and below it for its swell.
pub const ROW: f32 = HEIGHT + 20.0;

/// A large button is 1.36 times the control height.
const LARGE: f32 = 1.36;
/// How far a plain glass chip shows beyond its rectangle: its rim and the
/// light it bends past the edge. A chip filled with the accent (the chosen
/// one) shows none, so the plain ones are laid out this much smaller on every
/// side, and look exactly as big as the chosen one.
pub const OVERHANG: f32 = 1.1;

/// Adds `button` as a filter chip: large, and [`HEIGHT`] tall as it looks,
/// whether it is the chosen one or not. `label` is the button's label.
pub fn add(ui: &mut Ui, button: Button, label: &str, selected: bool) -> Response {
    let saved = ui.ctx.theme.control_height;
    let r = if selected {
        ui.ctx.theme.control_height = HEIGHT / LARGE;
        ui.add(button.large())
    } else {
        // The footprint in the row stays that of the chosen chip, so nothing
        // moves when the choice does.
        let text = ui.layout_text(label, &TextStyle::new(16.0).weight(Weight::Semibold));
        ui.ctx.theme.control_height = (HEIGHT - 2.0 * OVERHANG) / LARGE;
        ui.space(OVERHANG);
        let r = ui.add(button.large().width(text.size.x + 44.0 - 2.0 * OVERHANG));
        ui.space(OVERHANG);
        r
    };
    ui.ctx.theme.control_height = saved;
    r
}
