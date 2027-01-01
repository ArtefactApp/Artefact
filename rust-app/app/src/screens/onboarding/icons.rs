//! Icons the welcome needs that the library's set has no counterpart for:
//! drawn from vector paths like the built in ones, rasterized once into a
//! white mask, and tinted when drawn.

use std::collections::HashMap;

use rust_glass::prelude::*;
use zeno::{Cap, Fill, Join, Mask, Stroke, Transform};

/// An icon of the welcome.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pic {
    /// A hand written line.
    Signature,
    /// A marker.
    Highlighter,
    /// Corners round a few lines of text.
    ScanText,
    /// Lines of text and a pen.
    FilePen,
    /// A shield with a tick.
    Shield,
    /// A big and two small sparkles.
    Sparkles,
}

struct Shape {
    /// Stroked paths on a 24 point grid.
    lines: &'static [&'static str],
    /// Filled paths on the same grid.
    fills: &'static [&'static str],
}

impl Pic {
    fn shape(self) -> Shape {
        match self {
            Pic::Signature => Shape {
                lines: &[
                    "M3 16 C5.5 9.5 7.5 6.5 9 9 C10.5 11.5 8.5 16.5 11 15 C13 13.8 13.6 11.2 15.4 12.6 C16.8 13.8 17.4 16 21 11.5",
                    "M3 20.5 L21 20.5",
                ],
                fills: &[],
            },
            Pic::Highlighter => Shape {
                lines: &[
                    "M9 11 L4 16 L4 19.5 L9.5 19.5 L12 17",
                    "M21 10.5 L16.8 14.7 C15.9 15.6 14.6 15.6 13.7 14.7 L9.8 10.8 C8.9 9.9 8.9 8.6 9.8 7.7 L14 3.5",
                    "M14 3.5 L21 10.5",
                ],
                fills: &[],
            },
            Pic::ScanText => Shape {
                lines: &[
                    "M3.5 8 L3.5 5.5 C3.5 4.4 4.4 3.5 5.5 3.5 L8 3.5",
                    "M16 3.5 L18.5 3.5 C19.6 3.5 20.5 4.4 20.5 5.5 L20.5 8",
                    "M20.5 16 L20.5 18.5 C20.5 19.6 19.6 20.5 18.5 20.5 L16 20.5",
                    "M8 20.5 L5.5 20.5 C4.4 20.5 3.5 19.6 3.5 18.5 L3.5 16",
                    "M7.5 8.5 L16.5 8.5 M7.5 12 L16.5 12 M7.5 15.5 L12.5 15.5",
                ],
                fills: &[],
            },
            Pic::FilePen => Shape {
                lines: &[
                    "M3.5 7 L13 7 M3.5 12 L9.5 12 M3.5 17 L7.5 17",
                    "M12.5 19.5 L13.4 15.6 L19.6 9.4 C20.5 8.5 21.7 8.5 22.2 9.3 C22.7 10.1 22.5 11 21.7 11.8 L15.5 18 Z",
                ],
                fills: &[],
            },
            Pic::Shield => Shape {
                lines: &[
                    "M12 3 L19 5.8 L19 11.5 C19 15.8 16 19 12 21 C8 19 5 15.8 5 11.5 L5 5.8 Z",
                    "M8.8 12 L11.2 14.4 L15.4 10",
                ],
                fills: &[],
            },
            Pic::Sparkles => Shape {
                lines: &[],
                fills: &[
                    "M10.5 5 L12.2 10.3 L17.5 12 L12.2 13.7 L10.5 19 L8.8 13.7 L3.5 12 L8.8 10.3 Z",
                    "M18.5 2.5 L19.3 4.9 L21.7 5.7 L19.3 6.5 L18.5 8.9 L17.7 6.5 L15.3 5.7 L17.7 4.9 Z",
                    "M18.5 15.5 L19.1 17.4 L21 18 L19.1 18.6 L18.5 20.5 L17.9 18.6 L16 18 L17.9 17.4 Z",
                ],
            },
        }
    }

    fn rasterize(self, px: u32) -> Vec<u8> {
        let s = self.shape();
        let n = px.max(8);
        let t = Transform::scale(n as f32 / 24.0, n as f32 / 24.0);
        let mut cover = vec![0u8; (n * n) as usize];
        let mut add = |buf: Vec<u8>| {
            for (c, b) in cover.iter_mut().zip(buf) {
                *c = (*c).max(b);
            }
        };
        for d in s.lines {
            let mut buf = vec![0u8; (n * n) as usize];
            Mask::new(*d)
                .size(n, n)
                .transform(Some(t))
                .style(Stroke::new(2.1).cap(Cap::Round).join(Join::Round))
                .render_into(&mut buf, None);
            add(buf);
        }
        for d in s.fills {
            let mut buf = vec![0u8; (n * n) as usize];
            Mask::new(*d).size(n, n).transform(Some(t)).style(Fill::NonZero).render_into(&mut buf, None);
            add(buf);
        }
        cover.iter().flat_map(|c| [255, 255, 255, *c]).collect()
    }
}

type Cache = HashMap<(Pic, u32), ImageId>;

/// Draws `pic` `size` points across, centred on `center`, in `color`.
pub fn draw(ui: &mut Ui, center: Vec2, size: f32, pic: Pic, color: Color) {
    let px = ((size * ui.ctx.pixels_per_point).round() as u32).clamp(8, 512);
    let id = Id::new("welcome icons");
    let mut cache: Cache = ui.ctx.get(id);
    let image = *cache.entry((pic, px)).or_insert_with(|| ui.ctx.add_image(px, px, pic.rasterize(px)));
    ui.ctx.set(id, cache);
    let rect = Rect::from_center_size(center, Vec2::splat(size));
    ui.painter().image(rect, 0.0, image, rust_glass::rect(0.0, 0.0, 1.0, 1.0), color);
}
