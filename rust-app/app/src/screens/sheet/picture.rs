//! Pictures floating over a sheet: the bytes the backend serves (PNG or JPEG)
//! are decoded once, scaled down to what a phone can show, and uploaded as an
//! image.

use rust_glass::prelude::*;

use super::data::Picture;

/// The longest side an uploaded picture has, in pixels.
const MAX_SIDE: u32 = 1600;

pub struct PictureView {
    pub picture: Picture,
    pub image: Option<ImageId>,
    /// Its bytes could not be read as a picture.
    pub failed: bool,
}

impl PictureView {
    pub fn new(picture: Picture) -> Self {
        Self { picture, image: None, failed: false }
    }

    /// Decodes the bytes and gives the picture an image.
    pub fn upload(&mut self, ctx: &mut Context) {
        match image::load_from_memory(&self.picture.data) {
            Ok(img) => {
                let img = if img.width().max(img.height()) > MAX_SIDE {
                    img.thumbnail(MAX_SIDE, MAX_SIDE)
                } else {
                    img
                };
                let rgba = img.to_rgba8();
                let (w, h) = rgba.dimensions();
                self.image = Some(ctx.add_image(w, h, rgba.into_raw()));
                // The bytes are not needed again.
                self.picture.data = Vec::new();
            }
            Err(_) => self.failed = true,
        }
    }
}
