//! Text that sits straight on the wallpaper, not on a card, and the headings
//! of a column of settings.

use std::f32::consts::FRAC_1_SQRT_2;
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

/// Offsets of the shade's copies on a ring, in units of its radius.
const RING: [(f32, f32); 8] = [
    (1.0, 0.0),
    (FRAC_1_SQRT_2, FRAC_1_SQRT_2),
    (0.0, 1.0),
    (-FRAC_1_SQRT_2, FRAC_1_SQRT_2),
    (-1.0, 0.0),
    (-FRAC_1_SQRT_2, -FRAC_1_SQRT_2),
    (0.0, -1.0),
    (FRAC_1_SQRT_2, -FRAC_1_SQRT_2),
];
/// The same, turned by half a step, so the rings do not line up.
const RING_TURNED: [(f32, f32); 8] = [
    (0.9239, 0.3827),
    (0.3827, 0.9239),
    (-0.3827, 0.9239),
    (-0.9239, 0.3827),
    (-0.9239, -0.3827),
    (-0.3827, -0.9239),
    (0.3827, -0.9239),
    (0.9239, -0.3827),
];

/// Draws `layout` in `ink` with a soft shadow of the opposite tone, a few
/// points wide: the glyphs again, a little apart on three rings and each
/// faint, so it reads over any picture without a blur pass.
pub fn shaded_text(ui: &mut Ui, at: Vec2, layout: &Rc<TextLayout>, ink: Color, dark: bool) {
    let shade = if dark { Color::black(0.30) } else { Color::white(0.30) };
    let ppp = ui.ctx.pixels_per_point;
    // Whole pixels, so the copies fall on the same raster.
    let snap = |v: f32| (v * ppp).round() / ppp;
    let mut painter = ui.painter();
    // The shade fades with the ink, so faded text never leaves its shadow behind.
    painter.text(at + vec2(0.0, snap(1.0)), layout, shade.fade(0.5 * ink.a));
    let faint = shade.fade(0.07 * ink.a);
    for (radius, ring) in [(1.5, &RING), (3.5, &RING_TURNED), (6.0, &RING)] {
        for (x, y) in ring {
            painter.text(at + vec2(snap(x * radius), snap(y * radius + 1.0)), layout, faint);
        }
    }
    painter.text(at, layout, ink);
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
        on_wallpaper(ui, title, style, 1.0);
    });
}

/// A section heading above its panel: small capitals on the wallpaper, and
/// "Custom" at the far end when the setting matches none of its presets.
pub fn section_heading(ui: &mut Ui, title: &str, custom: bool) {
    let dark = backdrop_dark(ui.ctx);
    let size = ui.ctx.theme.caption_size;
    let heading = ui.layout_text(&title.to_uppercase(), &TextStyle::new(size).weight(Weight::Semibold));
    let tag = custom.then(|| ui.layout_text("Custom", &TextStyle::new(size + 1.0).weight(Weight::Medium)));
    ui.space(10.0);
    let rect = ui.allocate(vec2(ui.available_width(), heading.size.y + 2.0));
    let ink = Surface::Content { dark }.text_color().fade(0.7);
    shaded_text(ui, rect.min + vec2(14.0, 0.0), &heading, ink, dark);
    if let Some(tag) = tag {
        shaded_text(ui, vec2(rect.max.x - 14.0 - tag.size.x, rect.min.y), &tag, ink, dark);
    }
    let id = ui.next_id();
    if let Some(node) = ui.access(id, Role::Heading, rect) {
        node.label(title);
    }
}
