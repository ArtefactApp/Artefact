//! Icons the library does not have (a microphone, a checklist, a mind map,
//! the Artefact mark), drawn from vector paths like the built in ones: each
//! is rasterized once into a white mask, uploaded as an image, and tinted
//! when drawn. The mark is the Kotlin app's own picture
//! (`assets/artefact_mark.png`), turned into a mask the same way. A
//! candidate to move into `Icon`.

use std::collections::HashMap;

use rust_glass::prelude::*;
use zeno::{Cap, Fill, Join, Mask, Stroke, Transform};

/// An icon of this module.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Glyph {
    Mic,
    Checklist,
    MindMap,
    /// The Artefact mark, a hand written A: the app's own picture, about
    /// 1.27 times as wide as tall.
    Mark,
    /// Four dots in a square.
    FourDots,
    /// A curved arrow turning back.
    Undo,
    /// A curved arrow turning forward.
    Redo,
    /// Two arrows pulling to the corners: fit to the screen.
    Fit,
    /// Rows with a plus: another one beside this.
    RowsAdd,
    /// An eye with a line through it.
    EyeOff,
    /// A capital B: bold text.
    Bold,
    /// A capital H: a heading.
    Heading,
    /// A small broom: clear what is done.
    Broom,
    /// A camera: take a photo.
    Camera,
    /// A plus.
    Plus,
    /// A picture with a plus at its corner: add a photo.
    ImagePlus,
    /// Four corner brackets round a small code: the QR scanner (Lucide's
    /// scan, with the code drawn in it).
    QrScan,
    /// A head and shoulders: my own QR code (Lucide's user-round).
    UserRound,
    /// A folder with a plus: a new folder (Lucide's folder-plus).
    FolderPlus,
    Check,
    Italic,
    Code,
}

struct Shape {
    /// The path, on a grid of `view` points.
    path: &'static str,
    view: (f32, f32),
    /// Stroke width in grid points, or 0 to fill.
    stroke: f32,
    /// Extra filled paths (dots).
    fills: &'static [&'static str],
}

impl Glyph {
    fn shape(self) -> Shape {
        match self {
            Glyph::Mic => Shape {
                path: "M12 3.2 C10.3 3.2 9 4.5 9 6.2 L9 11.8 C9 13.5 10.3 14.8 12 14.8 C13.7 14.8 15 13.5 15 11.8 L15 6.2 C15 4.5 13.7 3.2 12 3.2 Z M5.5 11 C5.5 14.6 8.4 17.5 12 17.5 C15.6 17.5 18.5 14.6 18.5 11 M12 17.5 L12 21 M9 21 L15 21",
                view: (24.0, 24.0),
                stroke: 1.9,
                fills: &[],
            },
            Glyph::Checklist => Shape {
                path: "M3.5 6.5 L5 8 L7.5 5 M11 6.5 L20.5 6.5 M3.5 12.5 L5 14 L7.5 11 M11 12.5 L20.5 12.5 M4 18.5 L7 18.5 M11 18.5 L20.5 18.5",
                view: (24.0, 24.0),
                stroke: 1.9,
                fills: &[],
            },
            Glyph::MindMap => Shape {
                path: "M14.5 12 A2.5 2.5 0 1 1 9.5 12 A2.5 2.5 0 1 1 14.5 12 Z M7 6 A2 2 0 1 1 3 6 A2 2 0 1 1 7 6 Z M7 18 A2 2 0 1 1 3 18 A2 2 0 1 1 7 18 Z M21 12 A2 2 0 1 1 17 12 A2 2 0 1 1 21 12 Z M9.9 10.6 L6.4 7.3 M9.9 13.4 L6.4 16.7 M14.5 12 L17 12",
                view: (24.0, 24.0),
                stroke: 1.8,
                fills: &[],
            },
            // A picture, not a path (see `mark_mask`); the view is its size.
            Glyph::Mark => Shape { path: "", view: (256.0, 201.0), stroke: 0.0, fills: &[] },
            Glyph::Undo => Shape {
                path: "M9 14 L4 9 L9 4 M4 9 L14.5 9 C17.5 9 20 11.5 20 14.5 C20 17.5 17.5 20 14.5 20 L11 20",
                view: (24.0, 24.0),
                stroke: 1.9,
                fills: &[],
            },
            Glyph::Redo => Shape {
                path: "M15 14 L20 9 L15 4 M20 9 L9.5 9 C6.5 9 4 11.5 4 14.5 C4 17.5 6.5 20 9.5 20 L13 20",
                view: (24.0, 24.0),
                stroke: 1.9,
                fills: &[],
            },
            Glyph::Fit => Shape {
                path: "M14 3.5 L20.5 3.5 L20.5 10 M20.5 3.5 L13.5 10.5 M10 20.5 L3.5 20.5 L3.5 14 M3.5 20.5 L10.5 13.5",
                view: (24.0, 24.0),
                stroke: 1.9,
                fills: &[],
            },
            Glyph::RowsAdd => Shape {
                path: "M4 6.5 L20 6.5 M4 12 L20 12 M4 17.5 L12 17.5 M17.5 14.5 L17.5 20.5 M14.5 17.5 L20.5 17.5",
                view: (24.0, 24.0),
                stroke: 1.9,
                fills: &[],
            },
            Glyph::EyeOff => Shape {
                path: "M2.5 12 C5 7.6 8.3 5.5 12 5.5 C15.7 5.5 19 7.6 21.5 12 C19 16.4 15.7 18.5 12 18.5 C8.3 18.5 5 16.4 2.5 12 Z M15 12 A3 3 0 1 1 9 12 A3 3 0 1 1 15 12 Z M4.5 4.5 L19.5 19.5",
                view: (24.0, 24.0),
                stroke: 1.9,
                fills: &[],
            },
            Glyph::Bold => Shape {
                path: "M7 4.5 L7 19.5 M7 4.5 L12.5 4.5 C14.9 4.5 16.4 5.9 16.4 8 C16.4 10.1 14.9 11.5 12.5 11.5 L7 11.5 M12.5 11.5 L13.3 11.5 C15.8 11.5 17.4 13 17.4 15.3 C17.4 17.8 15.8 19.5 13.3 19.5 L7 19.5",
                view: (24.0, 24.0),
                stroke: 2.5,
                fills: &[],
            },
            Glyph::Heading => Shape {
                path: "M6 4.5 L6 19.5 M18 4.5 L18 19.5 M6 12 L18 12",
                view: (24.0, 24.0),
                stroke: 2.3,
                fills: &[],
            },
            Glyph::Broom => Shape {
                path: "M12 3.5 L12 8.5 M8.5 8.5 L15.5 8.5 L16.5 13 L7.5 13 Z M7.5 13 L5.5 20.5 L18.5 20.5 L16.5 13 M10 13.5 L9.5 20 M14 13.5 L14.5 20",
                view: (24.0, 24.0),
                stroke: 1.8,
                fills: &[],
            },
            Glyph::Camera => Shape {
                path: "M3 9 C3 7.6 3.6 7 5 7 L7.5 7 L9 4.8 L15 4.8 L16.5 7 L19 7 C20.4 7 21 7.6 21 9 L21 17.5 C21 18.9 20.4 19.5 19 19.5 L5 19.5 C3.6 19.5 3 18.9 3 17.5 Z M15.6 13 A3.6 3.6 0 1 1 8.4 13 A3.6 3.6 0 1 1 15.6 13 Z",
                view: (24.0, 24.0),
                stroke: 1.9,
                fills: &[],
            },
            Glyph::Check => {
                Shape { path: "M5 12.5 L10 17.5 L19 7", view: (24.0, 24.0), stroke: 2.4, fills: &[] }
            }
            Glyph::Italic => {
                Shape { path: "M10 4.5 L18 4.5 M6 19.5 L14 19.5 M14.5 4.5 L9.5 19.5", view: (24.0, 24.0), stroke: 2.2, fills: &[] }
            }
            Glyph::Code => {
                Shape { path: "M8.5 7 L3.5 12 L8.5 17 M15.5 7 L20.5 12 L15.5 17", view: (24.0, 24.0), stroke: 2.0, fills: &[] }
            }
            Glyph::Plus => {
                Shape { path: "M12 5 L12 19 M5 12 L19 12", view: (24.0, 24.0), stroke: 2.2, fills: &[] }
            }
            Glyph::ImagePlus => Shape {
                path: "M12.5 4.5 L6.5 4.5 C4.8 4.5 4 5.3 4 7 L4 17 C4 18.7 4.8 19.5 6.5 19.5 L17 19.5 C18.7 19.5 19.5 18.7 19.5 17 L19.5 12.5 M4.5 17 L9 12.5 L12 15.5 L14.5 13 L19 17.5 M16.5 3.5 L16.5 9.5 M13.5 6.5 L19.5 6.5",
                view: (24.0, 24.0),
                stroke: 1.9,
                fills: &[],
            },
            Glyph::QrScan => Shape {
                path: "M3 7V5a2 2 0 0 1 2-2h2 M17 3h2a2 2 0 0 1 2 2v2 M21 17v2a2 2 0 0 1-2 2h-2 M7 21H5a2 2 0 0 1-2-2v-2 M8 7h3a1 1 0 0 1 1 1v3a1 1 0 0 1-1 1H8a1 1 0 0 1-1-1V8a1 1 0 0 1 1-1z M17 12v4a1 1 0 0 1-1 1h-4 M16.5 7.5h.01 M7.5 16.5h.01",
                view: (24.0, 24.0),
                stroke: 1.9,
                fills: &[],
            },
            Glyph::UserRound => Shape {
                path: "M17 8A5 5 0 1 1 7 8A5 5 0 1 1 17 8Z M20 21a8 8 0 0 0-16 0",
                view: (24.0, 24.0),
                stroke: 1.9,
                fills: &[],
            },
            Glyph::FolderPlus => Shape {
                path: "M12 10v6 M9 13h6 M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z",
                view: (24.0, 24.0),
                stroke: 1.9,
                fills: &[],
            },
            Glyph::FourDots => Shape {
                path: "",
                view: (24.0, 24.0),
                stroke: 0.0,
                fills: &[
                    "M10 8 A2 2 0 1 1 6 8 A2 2 0 1 1 10 8 Z",
                    "M18 8 A2 2 0 1 1 14 8 A2 2 0 1 1 18 8 Z",
                    "M10 16 A2 2 0 1 1 6 16 A2 2 0 1 1 10 16 Z",
                    "M18 16 A2 2 0 1 1 14 16 A2 2 0 1 1 18 16 Z",
                ],
            },
        }
    }

    /// Width over height.
    pub fn aspect(self) -> f32 {
        let v = self.shape().view;
        v.0 / v.1
    }

    /// Pixels of a white mask, `scale` pixels per grid point.
    fn rasterize(self, scale: f32) -> (Vec<u8>, u32, u32) {
        if self == Glyph::Mark {
            return mark_mask(scale);
        }
        let s = self.shape();
        let (w, h) = ((s.view.0 * scale).ceil() as u32, (s.view.1 * scale).ceil() as u32);
        let mut coverage = vec![0u8; (w * h) as usize];
        let t = Transform::scale(scale, scale);
        if !s.path.is_empty() {
            let mut buf = vec![0u8; coverage.len()];
            if s.stroke > 0.0 {
                Mask::new(s.path)
                    .size(w, h)
                    .transform(Some(t))
                    .style(Stroke::new(s.stroke).cap(Cap::Round).join(Join::Round))
                    .render_into(&mut buf, None);
            } else {
                Mask::new(s.path)
                    .size(w, h)
                    .transform(Some(t))
                    .style(Fill::NonZero)
                    .render_into(&mut buf, None);
            }
            for (c, b) in coverage.iter_mut().zip(&buf) {
                *c = (*c).max(*b);
            }
        }
        for d in s.fills {
            let mut buf = vec![0u8; coverage.len()];
            Mask::new(*d).size(w, h).transform(Some(t)).style(Fill::NonZero).render_into(&mut buf, None);
            for (c, b) in coverage.iter_mut().zip(&buf) {
                *c = (*c).max(*b);
            }
        }
        let mut rgba = Vec::with_capacity(coverage.len() * 4);
        for c in coverage {
            rgba.extend_from_slice(&[255, 255, 255, c]);
        }
        (rgba, w, h)
    }
}

/// The mark's picture as a white mask (its alpha, as Compose's tint keeps
/// it), shrunk to about the pixels it is drawn at. `scale` is what `image`
/// asks of every glyph: 5 times the pixels per point.
fn mark_mask(scale: f32) -> (Vec<u8>, u32, u32) {
    let bytes = include_bytes!("../../assets/artefact_mark.png");
    let Ok(picture) = image::load_from_memory(bytes) else {
        return (vec![0; 4], 1, 1);
    };
    // Drawn up to 50 points tall (Kotlin's box): a little over that in
    // pixels, so the GPU only ever shrinks it a little.
    let ppp = scale / 5.0;
    let tall = ((50.0 * 1.2 * ppp).round() as u32).clamp(32, picture.height());
    let wide = (picture.width() as f32 * tall as f32 / picture.height() as f32).round() as u32;
    let picture = picture.resize_exact(wide, tall, image::imageops::FilterType::Triangle).to_rgba8();
    let (w, h) = picture.dimensions();
    let mut rgba = picture.into_raw();
    for px in rgba.as_chunks_mut::<4>().0 {
        px[0] = 255;
        px[1] = 255;
        px[2] = 255;
    }
    (rgba, w, h)
}

/// The uploaded masks, kept in the context.
type Cache = HashMap<Glyph, ImageId>;

fn image(ctx: &mut Context, glyph: Glyph) -> ImageId {
    let id = Id::new("artefact glyphs");
    let mut cache: Cache = ctx.get(id);
    let image = *cache.entry(glyph).or_insert_with(|| {
        let (rgba, w, h) = glyph.rasterize(5.0 * ctx.pixels_per_point.max(2.0) / 2.0 * 2.0);
        ctx.add_image(w, h, rgba)
    });
    ctx.set(id, cache);
    image
}

/// Draws `glyph` `size` points tall (its height; the mark is wider) centered
/// on `center`, in `color`.
pub fn draw(ui: &mut Ui, center: Vec2, size: f32, glyph: Glyph, color: Color) {
    let img = image(ui.ctx, glyph);
    let rect = Rect::from_center_size(center, vec2(size * glyph.aspect(), size));
    ui.painter().image(rect, 0.0, img, rust_glass::rect(0.0, 0.0, 1.0, 1.0), color);
}

/// Draws the app's logo in its own colours (the Kotlin app's
/// `artefact_logo`, `assets/artefact_logo.png`) filling `rect`, shrunk once
/// to the pixels of the first size it is drawn at.
pub fn draw_logo(ui: &mut Ui, rect: Rect) {
    let id = Id::new("artefact logo");
    let mut img: Option<ImageId> = ui.ctx.get(id);
    if img.is_none() {
        let bytes = include_bytes!("../../assets/artefact_logo.png");
        if let Ok(picture) = image::load_from_memory(bytes) {
            let px = (rect.width().max(rect.height()) * ui.ctx.pixels_per_point * 1.2).round() as u32;
            let px = px.clamp(16, picture.width());
            let picture = picture.resize(px, px, image::imageops::FilterType::Triangle).to_rgba8();
            let (w, h) = picture.dimensions();
            img = Some(ui.ctx.add_image(w, h, picture.into_raw()));
            ui.ctx.set(id, img);
        }
    }
    if let Some(img) = img {
        ui.painter().image(rect, 0.0, img, rust_glass::rect(0.0, 0.0, 1.0, 1.0), Color::WHITE);
    }
}
