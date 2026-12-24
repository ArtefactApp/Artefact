//! Icons the library does not have and the tool screens need (a padlock, a
//! crop mark, a grip, a file with a pencil...), drawn from vector paths on a
//! 24 point grid like the built in ones: each is rasterized once into a white
//! mask, uploaded as an image and tinted when drawn. A glyph can also be drawn
//! turned, as the tool tiles do with their big faded picture. A candidate to
//! move into `Icon`.

use std::collections::HashMap;

use rust_glass::prelude::*;
use zeno::{Angle, Cap, Fill, Join, Mask, Stroke, Transform};

/// An icon of this module.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ToolGlyph {
    Lock,
    LockOpen,
    EyeOff,
    Crop,
    FileText,
    Grip,
    Type,
    Signature,
    Comment,
    Maximize,
    Sparkles,
    Archive,
    FileOutput,
    FilePlus,
    Combine,
    EditNote,
    Camera,
    Grid,
    Photo,
    Speaker,
    Trash,
    Pencil,
    Folder,
    Retake,
    QrCode,
}

struct Shape {
    strokes: &'static [&'static str],
    fills: &'static [&'static str],
}

impl ToolGlyph {
    fn shape(self) -> Shape {
        let (strokes, fills): (&'static [&'static str], &'static [&'static str]) = match self {
            ToolGlyph::Lock => (
                &["M7.5 10.5 L7.5 7.5 A4.5 4.5 0 0 1 16.5 7.5 L16.5 10.5"],
                &[
                    "M5.5 10.5 L18.5 10.5 C19.9 10.5 21 11.6 21 13 L21 19 C21 20.4 19.9 21.5 18.5 21.5 L5.5 21.5 C4.1 21.5 3 20.4 3 19 L3 13 C3 11.6 4.1 10.5 5.5 10.5 Z",
                ],
            ),
            ToolGlyph::LockOpen => (
                &["M7.5 10.5 L7.5 7.5 A4.5 4.5 0 0 1 16 5.5"],
                &[
                    "M5.5 10.5 L18.5 10.5 C19.9 10.5 21 11.6 21 13 L21 19 C21 20.4 19.9 21.5 18.5 21.5 L5.5 21.5 C4.1 21.5 3 20.4 3 19 L3 13 C3 11.6 4.1 10.5 5.5 10.5 Z",
                ],
            ),
            ToolGlyph::EyeOff => (
                &[
                    "M9.88 9.88 A3 3 0 1 0 14.12 14.12",
                    "M10.73 5.08 A10.43 10.43 0 0 1 12 5 C19 5 22 12 22 12 A13.16 13.16 0 0 1 20.33 14.68",
                    "M6.61 6.61 A13.16 13.16 0 0 0 2 12 C2 12 5 19 12 19 A9.74 9.74 0 0 0 17.39 17.39",
                    "M2 2 L22 22",
                ],
                &[],
            ),
            ToolGlyph::Crop => {
                (&["M6 2 L6 16 A2 2 0 0 0 8 18 L22 18 M18 22 L18 8 A2 2 0 0 0 16 6 L2 6"], &[])
            }
            ToolGlyph::FileText => (
                &[
                    "M14.5 2 L6 2 A2 2 0 0 0 4 4 L4 20 A2 2 0 0 0 6 22 L18 22 A2 2 0 0 0 20 20 L20 7.5 Z M14 2 L14 7 A1 1 0 0 0 15 8 L20 8 M16 13 L8 13 M16 17 L8 17 M10 9 L8 9",
                ],
                &[],
            ),
            ToolGlyph::Grip => (
                &[],
                &[
                    "M10.5 5 A1.5 1.5 0 1 1 7.5 5 A1.5 1.5 0 1 1 10.5 5 Z",
                    "M16.5 5 A1.5 1.5 0 1 1 13.5 5 A1.5 1.5 0 1 1 16.5 5 Z",
                    "M10.5 12 A1.5 1.5 0 1 1 7.5 12 A1.5 1.5 0 1 1 10.5 12 Z",
                    "M16.5 12 A1.5 1.5 0 1 1 13.5 12 A1.5 1.5 0 1 1 16.5 12 Z",
                    "M10.5 19 A1.5 1.5 0 1 1 7.5 19 A1.5 1.5 0 1 1 10.5 19 Z",
                    "M16.5 19 A1.5 1.5 0 1 1 13.5 19 A1.5 1.5 0 1 1 16.5 19 Z",
                ],
            ),
            ToolGlyph::Type => (&["M4 7 L4 4 L20 4 L20 7 M9 20 L15 20 M12 4 L12 20"], &[]),
            ToolGlyph::Signature => (
                &[
                    "M3 18 C4.5 18 6 16 7 12 C8 8 9.2 5.5 10.6 6 C12 6.5 10.5 12 9.8 15.5 C9.4 17.5 11 18 12 16.5 C13.2 14.8 14 12.2 15.2 12.2 C16.4 12.2 15.2 16.5 17 16.5 C18.4 16.5 19.4 14 21 14",
                    "M3 21.5 L21 21.5",
                ],
                &[],
            ),
            ToolGlyph::Comment => (
                &[
                    "M21 15 A2 2 0 0 1 19 17 L7 17 L3 21 L3 5 A2 2 0 0 1 5 3 L19 3 A2 2 0 0 1 21 5 Z M7 8 L17 8 M7 12 L13 12",
                ],
                &[],
            ),
            ToolGlyph::Maximize => (
                &[
                    "M8 3 L5 3 A2 2 0 0 0 3 5 L3 8 M21 8 L21 5 A2 2 0 0 0 19 3 L16 3 M16 21 L19 21 A2 2 0 0 0 21 19 L21 16 M3 16 L3 19 A2 2 0 0 0 5 21 L8 21",
                ],
                &[],
            ),
            ToolGlyph::Sparkles => (
                &[],
                &[
                    "M12 2.5 C12.5 7 13.5 10.5 21.5 12 C13.5 13.5 12.5 17 12 21.5 C11.5 17 10.5 13.5 2.5 12 C10.5 10.5 11.5 7 12 2.5 Z",
                ],
            ),
            ToolGlyph::Archive => (
                &[
                    "M14.5 2 L6 2 A2 2 0 0 0 4 4 L4 20 A2 2 0 0 0 6 22 L18 22 A2 2 0 0 0 20 20 L20 7.5 Z M14 2 L14 7 A1 1 0 0 0 15 8 L20 8 M10 5 L12 5 M12 8.5 L10 8.5 M10 12 L12 12 M10 12 L10 16 C10 17.2 10.5 18 11 18 C11.5 18 12 17.2 12 16 L12 12",
                ],
                &[],
            ),
            ToolGlyph::FileOutput => (
                &[
                    "M4 22 L18 22 A2 2 0 0 0 20 20 L20 7 L15 2 L6 2 A2 2 0 0 0 4 4 L4 7 M14 2 L14 6 A2 2 0 0 0 16 8 L20 8 M2 15 L12 15 M9 18 L12 15 L9 12",
                ],
                &[],
            ),
            ToolGlyph::FilePlus => (
                &[
                    "M4 22 L18 22 A2 2 0 0 0 20 20 L20 7 L15 2 L6 2 A2 2 0 0 0 4 4 L4 7 M14 2 L14 6 A2 2 0 0 0 16 8 L20 8 M3 15 L9 15 M6 12 L6 18",
                ],
                &[],
            ),
            ToolGlyph::Combine => (&["M4 4 L12 11 L20 4 M12 11 L12 20 M8.2 16.4 L12 20.2 L15.8 16.4"], &[]),
            ToolGlyph::EditNote => (
                &[
                    "M3 6 L14 6 M3 11 L11 11 M3 16 L8 16",
                    "M12.5 21 L13.3 17.6 L20.2 10.7 C20.9 10 21.9 10 22.6 10.7 L22.9 11 C23.6 11.7 23.6 12.7 22.9 13.4 L16 20.3 Z",
                ],
                &[],
            ),
            ToolGlyph::Camera => (
                &[
                    "M3 9 C3 7.6 3.6 7 5 7 L7.5 7 L9 4.8 L15 4.8 L16.5 7 L19 7 C20.4 7 21 7.6 21 9 L21 17.5 C21 18.9 20.4 19.5 19 19.5 L5 19.5 C3.6 19.5 3 18.9 3 17.5 Z M15.6 13 A3.6 3.6 0 1 1 8.4 13 A3.6 3.6 0 1 1 15.6 13 Z",
                ],
                &[],
            ),
            ToolGlyph::Grid => (
                &[],
                &[
                    "M5.5 3.5 L9 3.5 C10.2 3.5 11 4.3 11 5.5 L11 9 C11 10.2 10.2 11 9 11 L5.5 11 C4.3 11 3.5 10.2 3.5 9 L3.5 5.5 C3.5 4.3 4.3 3.5 5.5 3.5 Z",
                    "M15 3.5 L18.5 3.5 C19.7 3.5 20.5 4.3 20.5 5.5 L20.5 9 C20.5 10.2 19.7 11 18.5 11 L15 11 C13.8 11 13 10.2 13 9 L13 5.5 C13 4.3 13.8 3.5 15 3.5 Z",
                    "M5.5 13 L9 13 C10.2 13 11 13.8 11 15 L11 18.5 C11 19.7 10.2 20.5 9 20.5 L5.5 20.5 C4.3 20.5 3.5 19.7 3.5 18.5 L3.5 15 C3.5 13.8 4.3 13 5.5 13 Z",
                    "M15 13 L18.5 13 C19.7 13 20.5 13.8 20.5 15 L20.5 18.5 C20.5 19.7 19.7 20.5 18.5 20.5 L15 20.5 C13.8 20.5 13 19.7 13 18.5 L13 15 C13 13.8 13.8 13 15 13 Z",
                ],
            ),
            ToolGlyph::QrCode => (
                &[],
                &[
                    "M5.5 3.5 L9 3.5 C10.2 3.5 11 4.3 11 5.5 L11 9 C11 10.2 10.2 11 9 11 L5.5 11 C4.3 11 3.5 10.2 3.5 9 L3.5 5.5 C3.5 4.3 4.3 3.5 5.5 3.5 Z",
                    "M15 3.5 L18.5 3.5 C19.7 3.5 20.5 4.3 20.5 5.5 L20.5 9 C20.5 10.2 19.7 11 18.5 11 L15 11 C13.8 11 13 10.2 13 9 L13 5.5 C13 4.3 13.8 3.5 15 3.5 Z",
                    "M5.5 13 L9 13 C10.2 13 11 13.8 11 15 L11 18.5 C11 19.7 10.2 20.5 9 20.5 L5.5 20.5 C4.3 20.5 3.5 19.7 3.5 18.5 L3.5 15 C3.5 13.8 4.3 13 5.5 13 Z",
                    "M13 13 L16 13 L16 16 L13 16 Z M17.5 13 L20.5 13 L20.5 16 L17.5 16 Z M13 17.5 L16 17.5 L16 20.5 L13 20.5 Z M17.5 17.5 L20.5 17.5 L20.5 20.5 L17.5 20.5 Z",
                ],
            ),
            ToolGlyph::Photo => (
                &[
                    "M5.5 4.5 L18.5 4.5 C20.2 4.5 21 5.3 21 7 L21 17 C21 18.7 20.2 19.5 18.5 19.5 L5.5 19.5 C3.8 19.5 3 18.7 3 17 L3 7 C3 5.3 3.8 4.5 5.5 4.5 Z M3.5 17 L8.5 12 L12 15.5 L15.5 12.5 L20.5 17.2 M10 8.8 A1.5 1.5 0 1 1 7 8.8 A1.5 1.5 0 1 1 10 8.8 Z",
                ],
                &[],
            ),
            ToolGlyph::Speaker => (
                &["M16 9 C17.6 10.7 17.6 13.3 16 15 M18.8 6.4 C21.8 9.5 21.8 14.5 18.8 17.6"],
                &[
                    "M11.5 5.2 L7.2 8.8 L4.6 8.8 C3.5 8.8 2.8 9.5 2.8 10.6 L2.8 13.4 C2.8 14.5 3.5 15.2 4.6 15.2 L7.2 15.2 L11.5 18.8 C12.2 19.4 13.1 19 13.1 18 L13.1 6 C13.1 5 12.2 4.6 11.5 5.2 Z",
                ],
            ),
            ToolGlyph::Trash => (
                &[
                    "M4 6.5 L20 6.5 M9 6.5 L9 4.5 C9 3.6 9.4 3.2 10.3 3.2 L13.7 3.2 C14.6 3.2 15 3.6 15 4.5 L15 6.5 M6 6.5 L6.8 18.6 C6.9 20.1 7.6 20.8 9.1 20.8 L14.9 20.8 C16.4 20.8 17.1 20.1 17.2 18.6 L18 6.5 M10 10.5 L10.3 16.8 M14 10.5 L13.7 16.8",
                ],
                &[],
            ),
            ToolGlyph::Pencil => (
                &[
                    "M4 20 L5 15.5 L16 4.5 C16.8 3.7 18 3.7 18.8 4.5 L19.5 5.2 C20.3 6 20.3 7.2 19.5 8 L8.5 19 Z M14 6.5 L17.5 10",
                ],
                &[],
            ),
            ToolGlyph::Folder => (
                &[
                    "M3 7 C3 5.6 3.6 5 5 5 L8.6 5 C9.4 5 9.9 5.2 10.4 5.8 L11.6 7 L19 7 C20.4 7 21 7.6 21 9 L21 17 C21 18.4 20.4 19 19 19 L5 19 C3.6 19 3 18.4 3 17 Z",
                ],
                &[],
            ),
            ToolGlyph::Retake => (
                &[
                    "M3 9 C3 7.6 3.6 7 5 7 L7.5 7 L9 4.8 L15 4.8 L16.5 7 L19 7 C20.4 7 21 7.6 21 9 L21 17.5 C21 18.9 20.4 19.5 19 19.5 L5 19.5 C3.6 19.5 3 18.9 3 17.5 Z",
                ],
                &["M15.6 13 A3.6 3.6 0 1 1 8.4 13 A3.6 3.6 0 1 1 15.6 13 Z"],
            ),
        };
        Shape { strokes, fills }
    }

    /// Width of the picture over its height: a turned glyph needs a larger
    /// square than the grid it is drawn on.
    pub fn canvas(turn: i32) -> f32 {
        if turn == 0 { 24.0 } else { 28.0 }
    }

    /// Pixels of a white mask, `scale` pixels per grid point, turned by
    /// `turn` degrees about the center of the grid.
    fn rasterize(self, scale: f32, turn: i32) -> (Vec<u8>, u32, u32) {
        let s = self.shape();
        let side = Self::canvas(turn);
        let n = (side * scale).ceil() as u32;
        let t = if turn == 0 {
            Transform::scale(scale, scale)
        } else {
            Transform::translation(-12.0, -12.0)
                .then(&Transform::rotation(Angle::from_degrees(turn as f32)))
                .then(&Transform::translation(side * 0.5, side * 0.5))
                .then(&Transform::scale(scale, scale))
        };
        let mut coverage = vec![0u8; (n * n) as usize];
        let mut merge = |buf: &[u8]| {
            for (c, b) in coverage.iter_mut().zip(buf) {
                *c = (*c).max(*b);
            }
        };
        for path in s.strokes {
            let mut buf = vec![0u8; (n * n) as usize];
            Mask::new(*path)
                .size(n, n)
                .transform(Some(t))
                .style(Stroke::new(if turn == 0 { 2.0 } else { 2.9 }).cap(Cap::Round).join(Join::Round))
                .render_into(&mut buf, None);
            merge(&buf);
        }
        for path in s.fills {
            let mut buf = vec![0u8; (n * n) as usize];
            Mask::new(*path).size(n, n).transform(Some(t)).style(Fill::NonZero).render_into(&mut buf, None);
            merge(&buf);
        }
        let mut rgba = Vec::with_capacity(coverage.len() * 4);
        for c in coverage {
            rgba.extend_from_slice(&[255, 255, 255, c]);
        }
        (rgba, n, n)
    }
}

/// The uploaded masks, kept in the context.
type Cache = HashMap<(ToolGlyph, i32), ImageId>;

/// The image of `glyph` turned by `turn` degrees, uploaded on first use.
pub fn image(ctx: &mut Context, glyph: ToolGlyph, turn: i32) -> ImageId {
    let id = Id::new("artefact tool glyphs");
    // Moved out and back, so the cache is not copied every time a glyph is drawn.
    let mut cache: Cache = ctx.take(id);
    let image = *cache.entry((glyph, turn)).or_insert_with(|| {
        let (rgba, w, h) = glyph.rasterize(4.0 * ctx.pixels_per_point.max(2.0), turn);
        ctx.add_image(w, h, rgba)
    });
    ctx.set(id, cache);
    image
}

/// Draws `glyph` `size` points tall, centered on `center`, in `color`.
pub fn draw(ui: &mut Ui, center: Vec2, size: f32, glyph: ToolGlyph, color: Color) {
    let img = image(ui.ctx, glyph, 0);
    let rect = Rect::from_center_size(center, Vec2::splat(size));
    ui.painter().image(rect, 0.0, img, rust_glass::rect(0.0, 0.0, 1.0, 1.0), color);
}
