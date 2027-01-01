//! The empty states of the tabs and of a search that finds nothing: a glass
//! disc with an icon, a title, a line of explanation and, for some, a button.

use rust_glass::prelude::*;

use super::glyphs::{self, Mark};
use crate::kit::text::{backdrop_dark, shaded_text};

/// What an empty state says.
pub struct Hero<'a> {
    pub mark: Mark,
    pub title: &'a str,
    pub body: &'a str,
    /// The label of its button, if it has one.
    pub button: Option<&'a str>,
    /// A spinner instead of the disc, while something is being looked for.
    pub busy: bool,
}

/// Draws the empty state in the width of `ui`. Returns whether its button
/// was pressed.
pub fn hero(ui: &mut Ui, hero: &Hero) -> bool {
    let dark = backdrop_dark(ui.ctx);
    let ink = if dark { Color::gray(0.97) } else { Color::gray(0.04) };
    ui.space(34.0);
    let w = ui.available_width();
    let disc = ui.allocate(vec2(w, 96.0));
    let c = disc.center();
    if hero.busy {
        ui.in_rect("files busy", Rect::from_center_size(c, Vec2::splat(40.0)), |ui| {
            ui.spinner();
        });
    } else {
        let surface = ui.glass(
            ui.make_id("files empty disc"),
            Rect::from_center_size(c, Vec2::splat(88.0)),
            Corner::Capsule,
            ui.ctx.theme.regular,
            false,
        );
        glyphs::draw(ui, c, 36.0, hero.mark, surface.text_color());
    }
    ui.space(18.0);
    let t = ui.layout_text(
        hero.title,
        &TextStyle::new(26.0).weight(Weight::Bold).wrap(w - 32.0).align(TextAlign::Center),
    );
    let r = ui.allocate(vec2(w, t.size.y));
    shaded_text(ui, vec2(r.min.x + 16.0, r.min.y), &t, ink, dark);
    if !hero.body.is_empty() {
        ui.space(6.0);
        let b = ui.layout_text(hero.body, &TextStyle::new(15.0).wrap(w - 48.0).align(TextAlign::Center));
        let r = ui.allocate(vec2(w, b.size.y));
        shaded_text(ui, vec2(r.min.x + 24.0, r.min.y), &b, ink.fade(0.75), dark);
    }
    let mut pressed = false;
    if let Some(label) = hero.button {
        ui.space(18.0);
        ui.horizontal_centered(|ui| {
            pressed = ui.add(Button::new(label).prominent().large()).clicked();
        });
    }
    ui.space(10.0);
    pressed
}
