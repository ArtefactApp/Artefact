//! A saved picture as the notes show it: the mock scene developed with the
//! edits the photo editor saved (crop, turns, mirror, straighten, the
//! adjustments), small, kept as an image in the context by its key.

use std::collections::HashMap;

use rust_glass::Painter;
use rust_glass::prelude::*;

use super::develop::{Look, develop};
use super::geometry::Crop;
use crate::mock::{Data, Photo, PhotoEdit, PhotoId};

/// The longest side of a developed thumbnail, in pixels.
const LONG: u32 = 160;

/// What a card needs to draw a picture.
#[derive(Clone, Copy, Debug)]
pub struct Thumb {
    pub id: PhotoId,
    pub seed: u32,
    pub edit: Option<PhotoEdit>,
    /// A picture the user added: drawn from its file.
    pub real: bool,
}

impl Thumb {
    pub fn of(data: &Data, photo: &Photo) -> Self {
        Self {
            id: photo.id,
            seed: photo.seed,
            edit: data.photo_edits.get(&photo.id).copied().filter(|e| e.saved > 0),
            real: data.photo_files.contains_key(&photo.id),
        }
    }

    /// The first picture of `ids`.
    pub fn first(data: &Data, ids: &[PhotoId]) -> Option<Self> {
        ids.first().and_then(|p| data.photo(*p)).map(|p| Self::of(data, p))
    }

    fn look(&self) -> Option<Look> {
        let e = self.edit?;
        let crop = Crop { x0: e.crop[0], y0: e.crop[1], x1: e.crop[2], y1: e.crop[3] };
        let sane = crop.width() > 0.02 && crop.height() > 0.02;
        Some(Look {
            adj: e.adj,
            turns: e.turns,
            mirror: e.mirror,
            angle: e.angle,
            crop: if sane { crop } else { Crop::WHOLE },
            seed: self.seed,
        })
    }
}

/// The edited image of `t`, developed once per change; none when it has no edits.
pub fn prepare(ctx: &mut Context, t: &Thumb) -> Option<(ImageId, f32)> {
    if t.real {
        return real(ctx, t.id);
    }
    let look = t.look()?;
    let key = look.key(1);
    let id = Id::new("artefact photo thumbs");
    let mut cache: HashMap<PhotoId, (u64, ImageId, f32)> = ctx.get(id);
    let (_, img, ratio) = match cache.get(&t.id).copied() {
        Some(c) if c.0 == key => c,
        old => {
            let d = develop(&look, None, LONG);
            let ratio = d.w as f32 / d.h as f32;
            let img = match old {
                Some((_, img, _)) => {
                    ctx.update_image(img, d.w, d.h, d.rgba);
                    img
                }
                None => ctx.add_image(d.w, d.h, d.rgba),
            };
            (key, img, ratio)
        }
    };
    cache.insert(t.id, (key, img, ratio));
    ctx.set(id, cache);
    Some((img, ratio))
}

/// Clears the cached GPU thumbnail for a real photo after editing it on disk.
pub fn invalidate(ctx: &mut Context, id: PhotoId) {
    let key = Id::new("artefact real photos");
    let mut cache: HashMap<PhotoId, Option<(ImageId, f32)>> = ctx.get(key);
    if let Some(Some((img, _))) = cache.remove(&id) {
        ctx.remove_image(img);
    }
    ctx.set(key, cache);
}

/// The user's own picture, decoded once from its small copy and kept as an
/// image; none (the placeholder) when the file cannot be read.
fn real(ctx: &mut Context, id: PhotoId) -> Option<(ImageId, f32)> {
    let key = Id::new("artefact real photos");
    let mut cache: HashMap<PhotoId, Option<(ImageId, f32)>> = ctx.get(key);
    match cache.get(&id) {
        Some(c) => *c,
        None => {
            let made = crate::store::thumb_path(id).and_then(|p| image::open(p).ok()).map(|img| {
                let img = img.to_rgba8();
                let (w, h) = img.dimensions();
                (ctx.add_image(w, h, img.into_raw()), w as f32 / h.max(1) as f32)
            });
            cache.insert(id, made);
            ctx.set(key, cache);
            made
        }
    }
}

/// Draws `t` filling `rect` (cover), from `ready` when it has edits, else the plain scene.
pub fn draw(
    p: &mut Painter,
    rect: Rect,
    corner: impl Into<Corner>,
    t: &Thumb,
    ready: Option<(ImageId, f32)>,
) {
    let corner = corner.into();
    let Some((img, ratio)) = ready else {
        let h = (t.seed as f32 * 0.137).fract();
        let a = Color::from_hsv(h, 0.42, 0.97);
        let b = Color::from_hsv((h + 0.14).fract(), 0.6, 0.86);
        p.gradient(rect, corner, a, b, vec2(0.7, 1.0));
        return;
    };
    let want = rect.width() / rect.height().max(1e-3);
    let (u, v) = if ratio > want { (want / ratio, 1.0) } else { (1.0, ratio / want) };
    let uv = rust_glass::rect((1.0 - u) * 0.5, (1.0 - v) * 0.5, (1.0 + u) * 0.5, (1.0 + v) * 0.5);
    p.image(rect, corner, img, uv, Color::WHITE);
}

/// Prepares and draws in one go, for callers that hold no painter.
pub fn paint(ui: &mut Ui, rect: Rect, corner: impl Into<Corner>, t: &Thumb) {
    let ready = prepare(ui.ctx, t);
    draw(&mut ui.painter(), rect, corner, t, ready);
}
