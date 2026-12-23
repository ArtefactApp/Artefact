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

/// Adds `button` as a filter chip: large, and exactly [`HEIGHT`] tall.
pub fn add(ui: &mut Ui, button: Button) -> Response {
    let saved = ui.ctx.theme.control_height;
    ui.ctx.theme.control_height = HEIGHT / LARGE;
    let r = ui.add(button.large());
    ui.ctx.theme.control_height = saved;
    r
}
