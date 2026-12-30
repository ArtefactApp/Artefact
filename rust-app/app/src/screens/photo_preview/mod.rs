//! The full-screen photo preview (Kotlin's `PhotoPreview`): the picture on
//! black, fitted inside the safe area, pinch to look closer (1 to 5 times),
//! drag to move when zoomed, double tap to zoom or fit, and a glass Back
//! circle top left. Nothing else, as in Kotlin.

use std::path::Path;
use std::sync::{Arc, Mutex};

use rust_glass::prelude::*;

use crate::mock::{Data, PhotoId};
use crate::screens::photo_editor::thumb::{self, Thumb};
use crate::screens::quick_preview::zoom::{self, Limits, Zoom};
use crate::shell::{Nav, Route};

/// Kotlin: 1 to 5 times; a double tap goes to 2.5.
const LIMITS: Limits = Limits { max: 5.0, ..zoom::PICTURE };
/// The longest side kept of the file.
const LONGEST: u32 = 2400;

type Read = Option<(u32, u32, Vec<u8>)>;

#[derive(Default)]
pub struct State {
    opened: Option<PhotoId>,
    zoom: Zoom,
    reading: Arc<Mutex<Option<Read>>>,
    asked: bool,
    full: Option<(ImageId, f32)>,
}

impl State {
    fn release(&mut self, ctx: &mut Context) {
        if let Some((i, _)) = self.full.take() {
            ctx.remove_image(i);
        }
    }

    fn start(&mut self, ctx: &Context, path: &Path) {
        self.asked = true;
        let slot = self.reading.clone();
        let waker = ctx.waker();
        let path = path.to_path_buf();
        std::thread::spawn(move || {
            rust_glass::worker_thread();
            let made = image::open(path).ok().map(|img| {
                let img = if img.width().max(img.height()) > LONGEST { img.thumbnail(LONGEST, LONGEST) } else { img };
                let rgba = img.to_rgba8();
                (rgba.width(), rgba.height(), rgba.into_raw())
            });
            *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(made);
            if let Some(w) = waker {
                w.wake();
            }
        });
    }
}

pub fn show(st: &mut State, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data) {
    let Route::PhotoPreview(id) = nav.current() else { return };
    let Some(photo) = data.photo(id).copied() else {
        if nav.can_back() {
            nav.back();
        }
        return;
    };
    if st.opened != Some(id) {
        st.release(ctx);
        *st = State { opened: Some(id), ..State::default() };
    }
    // The user's own picture is read in full on a thread of its own.
    if !st.asked && data.photo_files.contains_key(&id) {
        match crate::store::photo_path(data, id) {
            Some(p) => st.start(ctx, &p),
            None => st.asked = true,
        }
    }
    let done = st.reading.lock().unwrap_or_else(|e| e.into_inner()).take();
    let failed = matches!(done, Some(None));
    if let Some(Some((w, h, rgba))) = done {
        st.full = Some((ctx.add_image(w, h, rgba), w as f32 / h.max(1) as f32));
    }
    let waiting = data.photo_files.contains_key(&id) && st.full.is_none() && st.asked && !failed;
    let shown = st.full.or_else(|| {
        let t = Thumb::of(data, &photo);
        thumb::prepare(ctx, &t)
    });

    let screen = ctx.screen;
    let inner = Rect { min: ctx.safe_area.min.max(screen.min), max: ctx.safe_area.max.min(screen.max) };
    region(ctx, "photo preview", area, |ui| {
        ui.painter().fill(area, 0.0, Color::BLACK);
        let fade = ui.ctx.animate_bool(Id::new("photo preview in"), true, Tuning::SNAP);
        match shown {
            Some((image, ratio)) => {
                st.zoom.input(ui, "photo preview zoom", inner, LIMITS);
                let fitted = if ratio > inner.width() / inner.height() {
                    vec2(inner.width(), inner.width() / ratio)
                } else {
                    vec2(inner.height() * ratio, inner.height())
                };
                let r = Rect::from_center_size(inner.center() + st.zoom.pan, fitted * st.zoom.scale);
                let mut p = ui.painter();
                p.clip = Rect { min: p.clip.min.max(inner.min), max: p.clip.max.min(inner.max) };
                p.image(r, Corner::Radius(0.0), image, rust_glass::rect(0.0, 0.0, 1.0, 1.0), Color::WHITE.fade(fade));
            }
            None => {
                let r = Rect::from_center_size(inner.center(), Vec2::splat(40.0));
                ui.in_rect("photo preview wait", r, |ui| {
                    ui.spinner();
                });
            }
        }
        if waiting {
            ui.ctx.request_repaint_after(std::time::Duration::from_millis(32));
        }
        let back = Rect::from_min_size(inner.min + vec2(14.0, 14.0 + 8.0), Vec2::splat(44.0));
        ui.in_rect("photo preview back", back, |ui| {
            let r = ui.add(Button::icon_only(Icon::ChevronLeft).back_beat());
            ui.ctx.access_label(r.id, crate::i18n::tr("common_back"));
            if r.clicked && nav.can_back() {
                nav.back();
            }
        });
        // The menu: the editor opens from here, not from the picture.
        let more = Rect::from_min_size(vec2(inner.max.x - 14.0 - 44.0, back.min.y), Vec2::splat(44.0));
        let mut edit = false;
        ui.in_rect("photo preview menu", more, |ui| {
            let mut close = false;
            let m = MenuButton::new("").icon(Icon::Ellipsis).menu_width(220.0).show(ui, |ui| {
                if ui.add(MenuItem::new(crate::i18n::tr("photo_edit")).icon(Icon::Pencil)).clicked() {
                    edit = true;
                    close = true;
                }
            });
            if close {
                ui.ctx.set_popup(m.id, false);
            }
        });
        if edit {
            nav.replace(Route::PhotoEditor(id));
        }
    });
}
