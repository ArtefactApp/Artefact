//! A picture for Add image: the system photo picker on Android, a file dialog
//! on desktop. The answer comes back as a file path the engine can read.

use std::path::PathBuf;
use std::sync::Mutex;

use rust_glass::prelude::*;

static ANSWER: Mutex<Option<Option<PathBuf>>> = Mutex::new(None);
static WAITING: Mutex<bool> = Mutex::new(false);

/// What the picker said.
#[derive(Debug)]
pub enum Pick {
    Path(PathBuf),
    Cancelled,
    Failed,
}

/// Opens the picker (once at a time).
pub fn request(ctx: &mut Context) {
    {
        let mut w = WAITING.lock().unwrap_or_else(|e| e.into_inner());
        if *w {
            return;
        }
        *w = true;
    }
    #[cfg(target_os = "android")]
    crate::host::pick_image(ctx);
    #[cfg(not(target_os = "android"))]
    {
        let waker = ctx.waker();
        std::thread::spawn(move || {
            let path = rfd::FileDialog::new()
                .add_filter("Pictures", &["jpg", "jpeg", "png", "bmp", "tif", "tiff"])
                .pick_file();
            *ANSWER.lock().unwrap_or_else(|e| e.into_inner()) = Some(path);
            if let Some(w) = waker {
                w.wake();
            }
        });
    }
}

/// The answer, once, every frame while waiting.
pub fn poll() -> Option<Pick> {
    if !*WAITING.lock().unwrap_or_else(|e| e.into_inner()) {
        return None;
    }
    #[cfg(target_os = "android")]
    let got = match crate::host::take_picked()? {
        crate::host::Picked::Image { w, h, rgba } => match save_png(w, h, rgba) {
            Some(p) => Pick::Path(p),
            None => Pick::Failed,
        },
        crate::host::Picked::Cancelled => Pick::Cancelled,
        _ => Pick::Failed,
    };
    #[cfg(not(target_os = "android"))]
    let got = match ANSWER.lock().unwrap_or_else(|e| e.into_inner()).take()? {
        Some(p) => Pick::Path(p),
        None => Pick::Cancelled,
    };
    *WAITING.lock().unwrap_or_else(|e| e.into_inner()) = false;
    Some(got)
}

/// The picked pixels as a PNG in the temporary folder.
#[cfg(target_os = "android")]
fn save_png(w: usize, h: usize, rgba: Vec<u8>) -> Option<PathBuf> {
    let img = image::RgbaImage::from_raw(w as u32, h as u32, rgba)?;
    let path = std::env::temp_dir().join(format!("artefact-picture-{}.png", std::process::id()));
    img.save(&path).ok()?;
    Some(path)
}

/// The size of a picture file in pixels.
pub fn size_of(path: &std::path::Path) -> Option<(u32, u32)> {
    image::image_dimensions(path).ok()
}
