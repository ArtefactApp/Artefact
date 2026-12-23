//! One tile of the bento: the library's glass tinted with the tool's colour,
//! its glyph turned and cropped by the corner, its name big at the foot and,
//! on the tall tiles, what it does.

use rust_glass::paint::Feather;
use rust_glass::prelude::*;

use super::catalog::Tool;
use crate::kit::fonts::Face;
use crate::kit::tool_icons;

/// Corner radius of a tile.
pub const RADIUS: f32 = 28.0;
/// The heights tiles take in turn down a column.
pub const RHYTHM: [f32; 6] = [196.0, 144.0, 168.0, 144.0, 196.0, 144.0];
/// A tile this tall has room for its about line.
const ROOM_FOR_ABOUT: f32 = 160.0;
/// Space between the edge of a tile and its text.
const PAD_X: f32 = 16.0;
const PAD_Y: f32 = 14.0;

/// The glass of a tile: a library colour, lightened so the tile reads as a
/// pastel and not as a solid colour.
fn tone_glass(ctx: &Context, tone: Color) -> Material {
    let tint = if ctx.theme.dark { tone.alpha(0.5) } else { tone.lerp(Color::WHITE, 0.42).alpha(0.66) };
    ctx.theme.regular.tinted(tint)
}

/// Draws `tool` in `rect`. `name_size` is the one size every tile's name has.
pub fn draw(ui: &mut Ui, tool: &Tool, rect: Rect, name_size: f32) {
    let id = ui.make_id(("tool tile", tool.key));
    let material = tone_glass(ui.ctx, tool.tone);
    let surface = ui.glass(id, rect, RADIUS, material, false);
    let ink = surface.text_color();

    // The glyph, turned and cropped by the corner of the tile.
    // Larger than the Kotlin 88: the glyphs here fill less of their square.
    let size = 112.0 * tool_icons::ToolGlyph::canvas(-12) / 24.0;
    let center = vec2(rect.max.x + 18.0 - 56.0, rect.min.y - 6.0 + 56.0);
    let tint = tool.tone.alpha(if ui.ctx.theme.dark { 0.42 } else { 0.34 });
    let image = tool_icons::image(ui.ctx, tool.glyph, -12);
    let mut p = ui.painter();
    let mask = p.add_mask(rect, RADIUS, false, Feather::default());
    p.with_mask(mask, |p| {
        p.image(
            Rect::from_center_size(center, Vec2::splat(size)),
            0.0,
            image,
            rust_glass::rect(0.0, 0.0, 1.0, 1.0),
            tint,
        );
    });

    // The text, from the foot of the tile up.
    let width = rect.width() - 2.0 * PAD_X;
    let name =
        ui.layout_text(tool.label, &Face::Serif.on(TextStyle::new(name_size).wrap(width).max_lines(2)));
    let about = (rect.height() >= ROOM_FOR_ABOUT).then(|| {
        let style = TextStyle::new(ui.ctx.theme.caption_size + 0.5).wrap(width).max_lines(3);
        ui.layout_text(tool.about, &style)
    });
    let mut y = rect.max.y - PAD_Y;
    let mut p = ui.painter();
    if let Some(about) = &about {
        y -= about.size.y;
        p.text(vec2(rect.min.x + PAD_X, y), about, ink.fade(0.66));
        y -= 4.0;
    }
    y -= name.size.y;
    p.text(vec2(rect.min.x + PAD_X, y), &name, ink);
}

/// The size of the names: the largest, from 31 down to 18, that lets every
/// word of every name fit one line of a tile `tile_width` wide. Worked out
/// once for a width, not every frame.
pub fn name_size(ui: &mut Ui, tile_width: f32) -> f32 {
    let key = Id::new("tools name size");
    let (width, kept): (f32, f32) = ui.ctx.get(key);
    if width == tile_width && kept > 0.0 {
        return kept;
    }
    let room = tile_width - 2.0 * PAD_X;
    let mut size = 31.0;
    while size > 18.0 {
        let fits = super::catalog::TOOLS.iter().all(|t| {
            t.label.split_whitespace().all(|w| ui.layout_text(w, &Face::Serif.at(size)).size.x <= room)
        });
        if fits {
            break;
        }
        size -= 1.0;
    }
    ui.ctx.set(key, (tile_width, size));
    size
}
