//! One tile of the bento, painted as the Kotlin app's `ToolTile`: a card in
//! the tool's tone, its glyph turned and cropped by the corner, its name big at
//! the foot in the tone's accent and, on the tall tiles, what it does.

use rust_glass::paint::Feather;
use rust_glass::prelude::*;

use super::catalog::Tool;
use crate::i18n::tt;
use crate::kit::fonts::Face;
use crate::kit::{tone, tool_icons};

/// Corner radius of a tile.
pub const RADIUS: f32 = 30.0;
/// The heights tiles take in turn down a column.
pub const RHYTHM: [f32; 6] = [196.0, 144.0, 168.0, 144.0, 196.0, 144.0];
/// A tile this tall has room for its about line.
const ROOM_FOR_ABOUT: f32 = 160.0;
/// Space between the edge of a tile and its text.
const PAD_X: f32 = 16.0;
const PAD_Y: f32 = 14.0;

/// Draws `tool` in `rect`. `name_size` is the one size every tile's name has.
pub fn draw(ui: &mut Ui, tool: &Tool, rect: Rect, name_size: f32) {
    let dark = ui.ctx.theme.dark;
    let card = tool.tone.card(dark);
    tone::paint(ui, rect, RADIUS, &card, vec2(0.15, 1.0));

    // The glyph: 88 points in the top corner, 16 past the side and 4 above, turned.
    let size = 88.0 * tool_icons::ToolGlyph::canvas(-12) / 24.0;
    let center = vec2(rect.max.x - 28.0, rect.min.y + 40.0);
    let tint = card.accent.alpha(if dark { 0.34 } else { 0.26 });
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
    let name = TextStyle::new(name_size).wrap(width).max_lines(2).line_height(33.0 / 31.0);
    let name = ui.layout_text(tt(tool.label), &Face::Serif.on(name));
    let about = (rect.height() >= ROOM_FOR_ABOUT).then(|| {
        let style = TextStyle::new(ui.ctx.theme.caption_size).wrap(width).max_lines(3).line_height(16.0 / 12.0);
        ui.layout_text(tt(tool.about), &style)
    });
    let mut y = rect.max.y - PAD_Y;
    let mut p = ui.painter();
    if let Some(about) = &about {
        y -= about.size.y;
        p.text(vec2(rect.min.x + PAD_X, y), about, card.ink.alpha(0.66));
        y -= 4.0;
    }
    y -= name.size.y;
    p.text(vec2(rect.min.x + PAD_X, y), &name, card.accent);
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
            tt(t.label).split_whitespace().all(|w| ui.layout_text(w, &Face::Serif.at(size)).size.x <= room)
        });
        if fits {
            break;
        }
        size -= 1.0;
    }
    ui.ctx.set(key, (tile_width, size));
    size
}
