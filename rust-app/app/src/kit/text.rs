//! Text that sits straight on the wallpaper, not on a card, and the headings
//! of a column of settings.

use std::rc::Rc;

use rust_glass::accessibility::Role;
use rust_glass::prelude::*;
use rust_glass::text::TextLayout;

use super::fonts::Face;

/// Whether the picture behind the page is dark, so text drawn on it is light.
/// The window follows the theme (`Auto` takes it from the wallpaper), so the
/// theme is the answer until the shell knows better.
pub fn backdrop_dark(ctx: &Context) -> bool {
    ctx.theme.dark
}

/// The shade under a hero title: Kotlin's `heroGlow`, a soft navy in light
/// and near black in dark.
fn hero_glow(dark: bool) -> Color {
    if dark { Color::hex(0x05061A).alpha(0.45) } else { Color::hex(0x3A527E).alpha(0.22) }
}

/// Draws `layout` in `ink` straight on the wallpaper. Body text keeps its
/// ink and needs no shade: the sky behind it is soft and even.
pub fn shaded_text(ui: &mut Ui, at: Vec2, layout: &Rc<TextLayout>, ink: Color, dark: bool) {
    let _ = dark;
    ui.painter().text(at, layout, ink);
}

/// A hero title on the wallpaper, as Kotlin's `TextStyle.glowing`: white in
/// both themes, `opacity` its fade, over one soft shadow (2 px down, 22 px
/// blur on the phone), so white type reads on the pale sky.
pub fn hero_text(ui: &mut Ui, at: Vec2, layout: &Rc<TextLayout>, opacity: f32) {
    let dark = backdrop_dark(ui.ctx);
    // Clean appearance: the Kotlin Clean theme's hero is the plain ink, no glow, on its flat canvas.
    if super::clean::on(ui.ctx) {
        ui.painter().text(at, layout, super::tone::ink(dark).fade(opacity));
        return;
    }
    let ppp = ui.ctx.pixels_per_point;
    let glow = hero_glow(dark);
    let mut painter = ui.painter();
    // Kotlin's pixels on the owner's phone (3.5 to the point), in points.
    painter.text_shadow(
        at + vec2(0.0, (2.0 / 3.5 * ppp).round() / ppp),
        layout,
        glow.fade(opacity),
        22.0 / 3.5,
    );
    painter.text(at, layout, Color::WHITE.fade(opacity));
}

/// Adds text that sits straight on the wallpaper. Its colour follows the
/// picture behind it, not the theme. `strength` fades the ink for secondary
/// text.
pub fn on_wallpaper(ui: &mut Ui, text: &str, style: TextStyle, strength: f32) -> Rect {
    let dark = backdrop_dark(ui.ctx);
    let layout = ui.layout_text(text, &style);
    let rect = ui.allocate(layout.size);
    let ink = Surface::Content { dark }.text_color().fade(strength);
    shaded_text(ui, rect.min, &layout, ink, dark);
    let id = ui.next_id();
    if let Some(node) = ui.access(id, Role::Label, rect) {
        node.label(text);
    }
    rect
}

/// A hero title on the wallpaper (see [`hero_text`]), allocated in the
/// column.
pub fn hero_on_wallpaper(ui: &mut Ui, text: &str, style: TextStyle) -> Rect {
    let layout = ui.layout_text(text, &style);
    let rect = ui.allocate(layout.size);
    hero_text(ui, rect.min, &layout, 1.0);
    let id = ui.next_id();
    if let Some(node) = ui.access(id, Role::Heading, rect) {
        node.label(text);
    }
    rect
}

/// A paragraph on the wallpaper that wraps at the width of the column.
pub fn intro(ui: &mut Ui, text: &str) {
    let style = TextStyle::new(ui.ctx.theme.body_size).wrap((ui.available_width() - 16.0).max(40.0));
    ui.padded(vec2(8.0, 4.0), |ui| {
        on_wallpaper(ui, text, style, 0.78);
    });
}

/// The big title of a screen, in Outfit 600 (Kotlin's ScreenHeader,
/// ClearType.Display).
pub fn page_title(ui: &mut Ui, title: &str) {
    page_title_in(ui, title, Face::Outfit(600));
}

/// The big title of a screen in `face`, for a screen with a face of its own
/// (the Tools screen's Fraunces).
pub fn page_title_in(ui: &mut Ui, title: &str, face: Face) {
    // A long title wraps onto a second line.
    let room = (ui.available_width() - 8.0).max(80.0);
    let style = face.at(ui.ctx.theme.title_size + 12.0).wrap(room);
    ui.padded(vec2(4.0, 0.0), |ui| {
        hero_on_wallpaper(ui, title, style);
    });
}

/// A section heading above its panel, as iOS 26 sets them: the words as
/// written, semibold, on the wallpaper, and "Custom" at the far end when the
/// setting matches none of its presets.
pub fn section_heading(ui: &mut Ui, title: &str, custom: bool) {
    let dark = backdrop_dark(ui.ctx);
    let size = ui.ctx.theme.body_size;
    let heading = ui.layout_text(title, &TextStyle::new(size).weight(Weight::Semibold));
    let tag = custom.then(|| ui.layout_text(crate::i18n::tr("settings_custom"), &TextStyle::new(size - 2.0).weight(Weight::Medium)));
    ui.space(12.0);
    let rect = ui.allocate(vec2(ui.available_width(), heading.size.y + 2.0));
    let ink = Surface::Content { dark }.text_color().fade(0.66);
    shaded_text(ui, rect.min + vec2(16.0, 0.0), &heading, ink, dark);
    if let Some(tag) = tag {
        shaded_text(ui, vec2(rect.max.x - 16.0 - tag.size.x, rect.max.y - tag.size.y - 2.0), &tag, ink, dark);
    }
    let id = ui.next_id();
    if let Some(node) = ui.access(id, Role::Heading, rect) {
        node.label(title);
    }
}

/// The note under a panel (iOS's section footer): small grey words.
pub fn footer(ui: &mut Ui, text: &str) {
    let wrap = (ui.available_width() - 32.0).max(40.0);
    let style = TextStyle::new(ui.ctx.theme.caption_size + 0.5).wrap(wrap);
    ui.padded(vec2(16.0, 1.0), |ui| {
        on_wallpaper(ui, text, style, 0.62);
    });
}
