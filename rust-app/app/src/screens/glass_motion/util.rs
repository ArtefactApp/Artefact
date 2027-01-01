//! Small helpers the showcase pages share, taken over as they are: a
//! titled card, a hint under a title, a value at the end of a row, a row of
//! controls that scrolls sideways where it does not fit, and a group of
//! sliders.

use rust_glass::prelude::*;

use crate::kit::{rows, text};

/// A section, as iOS groups settings: its heading on the wallpaper (with
/// "Custom" at the far end when `custom`), a card the controls of `f` sit
/// on, and `footer` under it, which says what they are for.
pub fn section(ui: &mut Ui, title: &str, custom: bool, footer: &str, f: impl FnOnce(&mut Ui)) {
    text::section_heading(ui, title, custom);
    card(ui, f);
    if !footer.is_empty() {
        text::footer(ui, footer);
    }
}

/// A card on its own, with the controls of `f`: the rows' panel, padded.
pub fn card(ui: &mut Ui, f: impl FnOnce(&mut Ui)) {
    rows::panel(ui, |ui, _| {
        ui.padded(vec2(18.0, 12.0), |ui| {
            ui.spacing = 10.0;
            f(ui);
        });
    });
}

/// A short explanation under a section title.
pub fn hint(ui: &mut Ui, text: &str) {
    let style = TextStyle::new(ui.ctx.theme.body_size - 1.0);
    let color = ui.surface.secondary_color();
    ui.styled_text(text, style, color);
}

/// A value at the end of a row, right aligned in a column `width` wide so the
/// values of several rows line up.
pub fn value_label(ui: &mut Ui, width: f32, text: &str, size: f32) {
    let layout = ui.layout_text(text, &TextStyle::new(size));
    let color = ui.surface.secondary_color();
    let rect = ui.allocate(vec2(width, layout.size.y));
    ui.painter().text(vec2(rect.max.x - layout.size.x, rect.min.y), &layout, color);
}

/// Controls side by side. Where they do not fit, as on a phone, the row
/// scrolls sideways instead, `height` points high.
pub fn row(ui: &mut Ui, id: &'static str, height: f32, f: impl FnOnce(&mut Ui)) {
    if ui.available_width() >= 560.0 {
        ui.horizontal(f);
    } else {
        // The row reaches the edges of its card, and its content starts at
        // the card's padding: at rest the controls are where they always
        // are, and scrolled they fade out at the card's edge instead of
        // being cut off in the middle of the card.
        const PAD: f32 = 18.0;
        ui.padded(vec2(-PAD, 0.0), |ui| {
            ScrollArea::horizontal().id(id).height(height).fade_sides(PAD, PAD).hide_bars().show(ui, |ui| {
                ui.space(PAD);
                f(ui);
                ui.space(PAD);
            });
        });
    }
}

/// Puts what `f` adds at the far end of the row `ui` is laying out. A row
/// counts the gap before its first widget into where its end is, so there is
/// none.
pub fn end_of_row(ui: &mut Ui, f: impl FnOnce(&mut Ui)) {
    ui.spacing = 0.0;
    ui.horizontal_right(f);
}

/// A slider: its name, the value, and its range.
pub type Param<'a> = (&'a str, &'a mut f32, f32, f32);

/// A group of sliders under its name: each with its value at the end, in
/// three columns on a wide screen and one on a phone.
pub fn group(ui: &mut Ui, title: &str, sliders: &mut [Param]) {
    ui.space(6.0);
    ui.strong(title);
    let columns = if ui.available_width() < 600.0 { 1 } else { 3 };
    let rows = sliders.len().div_ceil(columns);
    ui.grid(columns, 26.0, |ui, column| {
        ui.spacing = 2.0;
        for (name, value, min, max) in sliders.iter_mut().skip(column * rows).take(rows) {
            ui.horizontal(|ui| {
                ui.spacing = 8.0;
                let width = ui.max_rect.width();
                ui.vertical(84.0, |ui| ui.caption(name));
                ui.add(Slider::new(value, *min..=*max).width((width - 84.0 - 46.0 - 16.0).max(60.0)));
                // Fine ranges show two decimals, wide ones a whole number.
                let shown = if *max > 10.0 { format!("{:.0}", **value) } else { format!("{:.2}", **value) };
                let size = ui.ctx.theme.caption_size;
                value_label(ui, 46.0, &shown, size);
            });
        }
    });
}
