//! A picture of a page from the backend: uploaded once, faded in, and
//! released with the screen.

use rust_glass::prelude::*;

use crate::backend::Image;

/// What a picture is of.
pub type Key = (u32, u32, u64);

#[derive(Default)]
pub struct Pic {
    key: Option<Key>,
    image: Option<ImageId>,
    at: f64,
}

impl Pic {
    /// Is the picture of `key` already held?
    pub fn holds(&self, key: Key) -> bool {
        self.key == Some(key) && self.image.is_some()
    }

    /// Uploads `img` as the picture of `key`.
    pub fn set(&mut self, ctx: &mut Context, key: Key, img: &Image) {
        self.release(ctx);
        self.image = Some(ctx.add_image(img.width, img.height, img.rgba.clone()));
        self.key = Some(key);
        self.at = ctx.time;
    }

    /// Lets the picture go.
    pub fn release(&mut self, ctx: &mut Context) {
        if let Some(i) = self.image.take() {
            ctx.remove_image(i);
        }
        self.key = None;
    }

    /// The picture of `key` and how far it has faded in (asks for frames
    /// while it does).
    pub fn get(&self, ctx: &mut Context, key: Key) -> Option<(ImageId, f32)> {
        let image = self.image.filter(|_| self.key == Some(key))?;
        let t = (((ctx.time - self.at) / 0.22) as f32).clamp(0.0, 1.0);
        if t < 1.0 {
            ctx.request_repaint();
        }
        Some((image, t))
    }

    /// The first page of `doc`'s file, asked for until it is there.
    pub fn thumbnail(&mut self, ctx: &mut Context, data: &mut crate::mock::Data, doc: crate::mock::DocId) {
        let key = (doc.0, 0, 0);
        if self.holds(key) {
            return;
        }
        match data.backend.file_thumbnail(doc, 160) {
            crate::backend::Fetch::Ready(img) => self.set(ctx, key, &img),
            crate::backend::Fetch::Pending => ctx.request_repaint(),
            crate::backend::Fetch::Failed(_) => {}
        }
    }
}
