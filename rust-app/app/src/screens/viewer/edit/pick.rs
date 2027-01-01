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

/// Where the picture of Add image comes from (Kotlin's "Add image" sheet).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Photos,
    Camera,
}

/// The "Add image" sheet: Photos or Camera. `open` closes on a choice.
pub fn source_sheet(ctx: &mut Context, open: &mut bool) -> Option<Source> {
    let mut chosen = None;
    let mut close = false;
    rust_glass::widgets::dialog::sheet(ctx, Id::new("edit pdf image source"), open, 380.0, 210.0, |ui| {
        close = crate::screens::viewer::sheets::header(ui, "Add Image", None).close;
        ui.space(6.0);
        for (i, (label, icon, source)) in
            [("Photos", Icon::Photo, Source::Photos), ("Camera", Icon::Camera, Source::Camera)].into_iter().enumerate()
        {
            let rect = ui.allocate(vec2(ui.available_width(), 48.0));
            let r = ui.interact(ui.make_id(("source", i)), rect, Sense::Click);
            let sink = rust_glass::widgets::press::flat_press(ui.ctx, &r);
            let shown = rect.scale_from_center(sink, sink);
            if let Some(n) = ui.access(r.id, rust_glass::accessibility::Role::Button, rect) {
                n.label(label);
            }
            let ink = ui.surface.text_color();
            ui.painter().icon(vec2(shown.min.x + 14.0, shown.center().y), 22.0, icon, ink);
            let l = ui.layout_text(label, &TextStyle::new(16.0));
            ui.painter().text(vec2(shown.min.x + 42.0, shown.center().y - l.size.y * 0.5), &l, ink);
            if r.clicked {
                ui.ctx.haptic(Feel::Tap);
                chosen = Some(source);
            }
        }
    });
    if chosen.is_some() || close {
        *open = false;
    }
    chosen
}

/// Opens the picker (once at a time).
pub fn request(ctx: &mut Context) {
    // On Android the app pauses under the picker, so a second request is a new
    // one (and a camera that never answered does not block the next).
    #[cfg(not(target_os = "android"))]
    {
        let mut w = WAITING.lock().unwrap_or_else(|e| e.into_inner());
        if *w {
            return;
        }
        *w = true;
    }
    #[cfg(target_os = "android")]
    {
        *WAITING.lock().unwrap_or_else(|e| e.into_inner()) = true;
        crate::host::pick_image(ctx);
    }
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

/// Takes a photo for the picture; the answer comes through [`poll`].
pub fn camera(ctx: &mut Context) {
    if crate::host::take_photo(ctx) {
        *WAITING.lock().unwrap_or_else(|e| e.into_inner()) = true;
    } else {
        ctx.toast(Some(Icon::Camera), "The camera opens on a phone. Pick a picture from Photos.");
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
