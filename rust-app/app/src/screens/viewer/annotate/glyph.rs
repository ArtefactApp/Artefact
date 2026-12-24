//! The icons of the annotation tools that the library's `Icon` set does not
//! have (a highlighter, a pen, shapes, a signature...), drawn from vector
//! paths on a 24 point grid like the built in ones: each is rasterized once
//! into a white mask, uploaded as an image, and tinted when drawn. A
//! candidate to move into `Icon`.

use std::collections::HashMap;

use rust_glass::prelude::*;
use zeno::{Cap, Fill, Join, Mask, Stroke, Transform};

/// An icon of this module.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mark {
    Highlighter,
    Underline,
    Strikethrough,
    PenLine,
    Shapes,
    Comment,
    Mic,
    Type,
    /// Three lines of growing weight: the line thickness.
    Weights,
    /// A big and a small A: the text size.
    TextSize,
    Box,
    ScanText,
    Signature,
    Send,
    Messages,
    Shield,
    More,
    Smaller,
    Bigger,
    Undo,
    Redo,
    Image,
    Eraser,
    Ruler,
    Perimeter,
    AreaShape,
    Calibrate,
    Check,
    Link,
    Play,
    Pause,
}

struct Shape {
    strokes: &'static [&'static str],
    fills: &'static [&'static str],
}

impl Mark {
    fn shape(self) -> Shape {
        let (strokes, fills): (&'static [&'static str], &'static [&'static str]) = match self {
            Mark::Highlighter => (
                &[
                    "M9 11 L3.5 16.5 L3.5 20 L11.5 20 L14.5 17",
                    "M21.5 12 L17.2 16.3 C16.4 17.1 15.2 17.1 14.4 16.3 L9.7 11.6 C8.9 10.8 8.9 9.6 9.7 8.8 L14 4.5",
                ],
                &[],
            ),
            Mark::Underline => (&["M6.5 4 L6.5 11 A5.5 5.5 0 0 0 17.5 11 L17.5 4 M4 20.5 L20 20.5"], &[]),
            Mark::Strikethrough => (
                &["M16.5 4.5 L10 4.5 A3.5 3.5 0 0 0 6.5 8 M14 12 A4 4 0 0 1 14 20 L6.5 20 M3.5 12 L20.5 12"],
                &[],
            ),
            Mark::PenLine => {
                (&["M12 20.5 L21 20.5", "M16.5 3.8 A2.1 2.1 0 0 1 20.2 7.5 L7.5 20.2 L3 21 L3.8 16.5 Z"], &[])
            }
            Mark::Shapes => (
                &[
                    "M3.5 14.5 L10 14.5 L10 21 L3.5 21 Z",
                    "M20.5 17.7 A3.3 3.3 0 1 1 13.9 17.7 A3.3 3.3 0 1 1 20.5 17.7 Z",
                    "M8.5 10.5 L11 6 C11.5 5.2 12.5 5.2 13 6 L15.5 10.5 C16 11.3 15.5 12 14.6 12 L9.4 12 C8.5 12 8 11.3 8.5 10.5 Z",
                ],
                &[],
            ),
            Mark::Comment => (
                &[
                    "M20.5 15.5 A2 2 0 0 1 18.5 17.5 L7.5 17.5 L3.5 21 L3.5 5.5 A2 2 0 0 1 5.5 3.5 L18.5 3.5 A2 2 0 0 1 20.5 5.5 Z M7.5 8.5 L16.5 8.5 M7.5 12.5 L13 12.5",
                ],
                &[],
            ),
            Mark::Mic => (
                &[
                    "M12 3.2 C10.3 3.2 9 4.5 9 6.2 L9 11.8 C9 13.5 10.3 14.8 12 14.8 C13.7 14.8 15 13.5 15 11.8 L15 6.2 C15 4.5 13.7 3.2 12 3.2 Z M5.5 11 C5.5 14.6 8.4 17.5 12 17.5 C15.6 17.5 18.5 14.6 18.5 11 M12 17.5 L12 21",
                ],
                &[],
            ),
            Mark::Type => (&["M4 7.5 L4 4.5 L20 4.5 L20 7.5 M9 20 L15 20 M12 4.5 L12 20"], &[]),
            Mark::Weights => (
                &[],
                &[
                    "M4 5 L20 5 L20 6 L4 6 Z",
                    "M4 10.6 L20 10.6 L20 12.4 L4 12.4 Z",
                    "M4 16.4 L20 16.4 L20 19 L4 19 Z",
                ],
            ),
            Mark::TextSize => (
                &[
                    "M2.8 19.5 L7.8 6 L12.8 19.5 M4.7 14.6 L10.9 14.6",
                    "M14.6 19.5 L17.8 11 L21 19.5 M15.7 16.6 L19.9 16.6",
                ],
                &[],
            ),
            Mark::Box => (
                &[
                    "M5.5 6.5 L18.5 6.5 A2.5 2.5 0 0 1 21 9 L21 15 A2.5 2.5 0 0 1 18.5 17.5 L5.5 17.5 A2.5 2.5 0 0 1 3 15 L3 9 A2.5 2.5 0 0 1 5.5 6.5 Z",
                ],
                &[],
            ),
            Mark::ScanText => (
                &[
                    "M3.5 7.5 L3.5 5.5 A2 2 0 0 1 5.5 3.5 L7.5 3.5 M16.5 3.5 L18.5 3.5 A2 2 0 0 1 20.5 5.5 L20.5 7.5 M20.5 16.5 L20.5 18.5 A2 2 0 0 1 18.5 20.5 L16.5 20.5 M7.5 20.5 L5.5 20.5 A2 2 0 0 1 3.5 18.5 L3.5 16.5 M7.5 8.5 L16.5 8.5 M7.5 12 L16.5 12 M7.5 15.5 L12.5 15.5",
                ],
                &[],
            ),
            Mark::Signature => (
                &[
                    "M2.5 16.5 C5 9 6 4.5 8 7.5 C9.5 10 5.5 15 8 15 C10.5 15 11 10.5 13 12 C14 13 13.5 15.5 15.5 14 L17.5 12.5 M13.5 20.5 L21.5 20.5",
                ],
                &[],
            ),
            Mark::Send => (&["M21 3 L10.2 13.8 M21 3 L14.2 21 L10.2 13.8 L3 9.8 Z"], &[]),
            Mark::Messages => (
                &[
                    "M17 9.5 L17 5.5 A2 2 0 0 0 15 3.5 L5 3.5 A2 2 0 0 0 3 5.5 L3 15.5 L6.5 12.5 M7.5 12.5 A2 2 0 0 1 9.5 10.5 L19 10.5 A2 2 0 0 1 21 12.5 L21 21 L17.5 17.5 L9.5 17.5 A2 2 0 0 1 7.5 15.5 Z",
                ],
                &[],
            ),
            Mark::Shield => (
                &[
                    "M12 3 L19.5 5.8 L19.5 12 C19.5 16.4 16.4 19.8 12 21.2 C7.6 19.8 4.5 16.4 4.5 12 L4.5 5.8 Z M8.8 12 L11 14.2 L15.4 9.8",
                ],
                &[],
            ),
            Mark::More => (
                &[],
                &[
                    "M13.8 5 A1.8 1.8 0 1 1 10.2 5 A1.8 1.8 0 1 1 13.8 5 Z",
                    "M13.8 12 A1.8 1.8 0 1 1 10.2 12 A1.8 1.8 0 1 1 13.8 12 Z",
                    "M13.8 19 A1.8 1.8 0 1 1 10.2 19 A1.8 1.8 0 1 1 13.8 19 Z",
                ],
            ),
            Mark::Smaller => {
                (&["M3 17 L7 7 L11 17 M4.4 13.6 L9.6 13.6 M17 8 L17 17 M13.5 13.5 L17 17 L20.5 13.5"], &[])
            }
            Mark::Bigger => {
                (&["M3 17 L7 7 L11 17 M4.4 13.6 L9.6 13.6 M17 17 L17 8 M13.5 11.5 L17 8 L20.5 11.5"], &[])
            }
            Mark::Undo => (
                &["M9 14 L4 9 L9 4 M4 9 L14.5 9 C17.5 9 20 11.5 20 14.5 C20 17.5 17.5 20 14.5 20 L11 20"],
                &[],
            ),
            Mark::Redo => {
                (&["M15 14 L20 9 L15 4 M20 9 L9.5 9 C6.5 9 4 11.5 4 14.5 C4 17.5 6.5 20 9.5 20 L13 20"], &[])
            }
            Mark::Eraser => (
                &[
                    "M8 20 L4.5 16.5 C3.8 15.8 3.8 14.7 4.5 14 L14 4.5 C14.7 3.8 15.8 3.8 16.5 4.5 L20 8 C20.7 8.7 20.7 9.8 20 10.5 L10.5 20 Z M9 20 L20.5 20 M7.5 11 L13.5 17",
                ],
                &[],
            ),
            Mark::Ruler => (
                &[
                    "M21.9 6.34 L17.66 2.1 L2.1 17.66 L6.34 21.9 Z M5.99 13.77 L7.27 15.04 M9.88 9.88 L11.15 11.15 M13.77 5.99 L15.04 7.27",
                ],
                &[],
            ),
            Mark::Perimeter => (
                &["M4 18 L9 7 L16 14 L20 5"],
                &[
                    "M5.8 18 A1.8 1.8 0 1 1 2.2 18 A1.8 1.8 0 1 1 5.8 18 Z",
                    "M10.8 7 A1.8 1.8 0 1 1 7.2 7 A1.8 1.8 0 1 1 10.8 7 Z",
                    "M17.8 14 A1.8 1.8 0 1 1 14.2 14 A1.8 1.8 0 1 1 17.8 14 Z",
                    "M21.8 5 A1.8 1.8 0 1 1 18.2 5 A1.8 1.8 0 1 1 21.8 5 Z",
                ],
            ),
            Mark::AreaShape => (&["M5 18.5 L3.5 8 L11 4 L20 9 L17 19 Z"], &[]),
            Mark::Calibrate => (
                &["M3.5 8 L3.5 16 M20.5 8 L20.5 16 M3.5 12 L20.5 12 M7 9.5 L3.5 12 L7 14.5 M17 9.5 L20.5 12 L17 14.5"],
                &[],
            ),
            Mark::Check => (&["M4.5 12.5 L9.5 17.5 L19.5 7"], &[]),
            Mark::Link => (
                &[
                    "M10 13 A5 5 0 0 0 17.54 13.54 L20.54 10.54 A5 5 0 0 0 13.47 3.47 L11.75 5.18",
                    "M14 11 A5 5 0 0 0 6.46 10.46 L3.46 13.46 A5 5 0 0 0 10.53 20.53 L12.24 18.82",
                ],
                &[],
            ),
            Mark::Play => (&[], &["M7 4.5 L19.5 12 L7 19.5 Z"]),
            Mark::Pause => (&[], &["M6.5 4.5 L10.5 4.5 L10.5 19.5 L6.5 19.5 Z", "M13.5 4.5 L17.5 4.5 L17.5 19.5 L13.5 19.5 Z"]),
            Mark::Image => (
                &[
                    "M5.5 4.5 L18.5 4.5 C20.2 4.5 21 5.3 21 7 L21 17 C21 18.7 20.2 19.5 18.5 19.5 L5.5 19.5 C3.8 19.5 3 18.7 3 17 L3 7 C3 5.3 3.8 4.5 5.5 4.5 Z M3.5 17 L8.5 12 L12 15.5 L15.5 12.5 L20.5 17.2",
                ],
                &[],
            ),
        };
        Shape { strokes, fills }
    }

    fn rasterize(self, scale: f32) -> (Vec<u8>, u32, u32) {
        let s = self.shape();
        let n = (24.0 * scale).ceil() as u32;
        let t = Transform::scale(scale, scale);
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
                .style(Stroke::new(2.0).cap(Cap::Round).join(Join::Round))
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

type Cache = HashMap<Mark, ImageId>;

fn image(ctx: &mut Context, mark: Mark) -> ImageId {
    let id = Id::new("annotate glyphs");
    let mut cache: Cache = ctx.take(id);
    let image = *cache.entry(mark).or_insert_with(|| {
        let (rgba, w, h) = mark.rasterize(4.0 * ctx.pixels_per_point.max(2.0));
        ctx.add_image(w, h, rgba)
    });
    ctx.set(id, cache);
    image
}

/// Draws `mark` `size` points wide, centered on `center`, in `color`.
pub fn draw(ui: &mut Ui, center: Vec2, size: f32, mark: Mark, color: Color) {
    let img = image(ui.ctx, mark);
    let rect = Rect::from_center_size(center, Vec2::splat(size));
    ui.painter().image(rect, 0.0, img, rust_glass::rect(0.0, 0.0, 1.0, 1.0), color);
}

/// [`draw`] on a layer of the context, for what is not drawn inside a `Ui`.
pub fn draw_on(
    ctx: &mut Context,
    layer: usize,
    clip: Rect,
    center: Vec2,
    size: f32,
    mark: Mark,
    color: Color,
) {
    let img = image(ctx, mark);
    let rect = Rect::from_center_size(center, Vec2::splat(size));
    ctx.painter(layer, clip).image(rect, 0.0, img, rust_glass::rect(0.0, 0.0, 1.0, 1.0), color);
}
