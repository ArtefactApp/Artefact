//! A picture in the card, fitted under the header with room for Edit below
//! it, its corners rounded. Read and shrunk on a thread of its own.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use rust_glass::prelude::*;

use super::zoom::{self, Zoom};

/// The longest side kept: enough for a phone at six times.
const LONGEST: u32 = 2048;

type Read = Result<(u32, u32, u32, u32, Vec<u8>), String>;

/// The names shown as a picture.
pub fn is_picture(name: &str) -> bool {
    let ext = name.rsplit_once('.').map_or(String::new(), |(_, e)| e.to_ascii_lowercase());
    matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "webp" | "gif" | "bmp")
}

#[derive(Default)]
pub struct Picture {
    reading: Arc<Mutex<Option<Read>>>,
    image: Option<ImageId>,
    /// The file's own size in pixels.
    pub size: (u32, u32),
    pub zoom: Zoom,
}

fn read(path: &Path) -> Read {
    let img = image::open(path).map_err(|_| "The picture can\u{2019}t be read.".to_string())?;
    let (fw, fh) = (img.width(), img.height());
    let img = if fw.max(fh) > LONGEST { img.thumbnail(LONGEST, LONGEST) } else { img };
    let rgba = img.to_rgba8();
    Ok((fw, fh, rgba.width(), rgba.height(), rgba.into_raw()))
}

impl Picture {
    pub fn open(ctx: &Context, path: PathBuf) -> Self {
        let me = Self::default();
        let slot = me.reading.clone();
        let waker = ctx.waker();
        std::thread::spawn(move || {
            rust_glass::worker_thread();
            let result = read(&path);
            *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(result);
            if let Some(w) = waker {
                w.wake();
            }
        });
        me
    }

    /// Takes in what was read: `Ok(true)` once there is a picture to draw.
    pub fn poll(&mut self, ctx: &mut Context) -> Result<bool, String> {
        let done = self.reading.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(done) = done {
            let (fw, fh, w, h, rgba) = done?;
            self.size = (fw, fh);
            self.image = Some(ctx.add_image(w, h, rgba));
        }
        Ok(self.image.is_some())
    }

    pub fn release(&mut self, ctx: &mut Context) {
        if let Some(i) = self.image.take() {
            ctx.remove_image(i);
        }
    }

    pub fn show(&mut self, ui: &mut Ui, body: Rect) {
        let Some(image) = self.image else { return };
        self.zoom.input(ui, "qp picture", body, zoom::PICTURE);
        let ratio = self.size.0.max(1) as f32 / self.size.1.max(1) as f32;
        let fitted = if ratio > body.width() / body.height() {
            vec2(body.width(), body.width() / ratio)
        } else {
            vec2(body.height() * ratio, body.height())
        };
        let r = Rect::from_center_size(body.center() + self.zoom.pan, fitted * self.zoom.scale);
        let mut p = ui.painter();
        p.clip = Rect { min: p.clip.min.max(body.min), max: p.clip.max.min(body.max) };
        let whole = rust_glass::rect(0.0, 0.0, 1.0, 1.0);
        p.image(r, Corner::Radius(22.0 * self.zoom.scale), image, whole, Color::WHITE);
    }
}
