//! The image viewer, after iOS 27 Preview and Photos: the picture on the
//! system background with Back, its name, Edit and More on the shared shell,
//! Markup and Crop in one glass group at the foot, Info and Share in the
//! other. A tap puts the bars away (the ground turns black, as Photos'), pinch
//! looks closer (1 to 5 times), a double tap zooms or fits.

#[cfg(test)]
pub(crate) mod captures;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use rust_glass::prelude::*;
use rust_glass::widgets::dialog::sheet;
use rust_glass::widgets::press::TOUCH_SLOP;

use crate::host::{self, Hand};
use crate::kit::doc_shell::{self as shell, Item, MenuOf, Metrics, Placement, Swap, Symbol, Top};
use crate::mock::{Data, PhotoId};
use crate::screens::photo_editor::thumb::{self, Thumb};
use crate::screens::photo_editor::{self, Start};
use crate::screens::quick_preview::zoom::{self, Limits, Zoom};
use crate::screens::viewer::icons::Glyph;
use crate::screens::viewer::sheets::header;
use crate::shell::{Nav, Route};

/// Kotlin: 1 to 5 times; a double tap goes to 2.5.
const LIMITS: Limits = Limits { max: 5.0, ..zoom::PICTURE };
/// The longest side kept of the file.
const LONGEST: u32 = 2400;
/// A tap waits this long for a second one before it puts the bars away.
const DOUBLE: f64 = 0.3;

/// What the reading thread learns about the file.
struct Read {
    pixels: (u32, u32, Vec<u8>),
    /// The file's own size in pixels and bytes.
    size: (u32, u32),
    bytes: u64,
}

#[derive(Default)]
pub struct State {
    opened: Option<PhotoId>,
    zoom: Zoom,
    reading: Arc<Mutex<Option<Option<Read>>>>,
    asked: bool,
    full: Option<(ImageId, f32)>,
    /// Pixels and bytes, once read.
    facts: Option<((u32, u32), u64)>,
    /// The bars are put away.
    bare: bool,
    /// When a single tap landed that no second one has followed.
    tap: Option<f64>,
    press: Option<Vec2>,
    info: bool,
    title: Swap,
    /// The editor's save count this picture was read at.
    saved: u64,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Action {
    Back,
    More,
    Edit,
    Markup,
    Crop,
    Info,
    Share,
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
            let made = image::open(&path).ok().map(|img| {
                let size = (img.width(), img.height());
                let bytes = std::fs::metadata(&path).map_or(0, |m| m.len());
                let img = if img.width().max(img.height()) > LONGEST { img.thumbnail(LONGEST, LONGEST) } else { img };
                let rgba = img.to_rgba8();
                Read { pixels: (rgba.width(), rgba.height(), rgba.into_raw()), size, bytes }
            });
            *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(made);
            if let Some(w) = waker {
                w.wake();
            }
        });
    }
}

/// The picture's name: the file it was opened from, its note, or "Photo".
pub(crate) fn name_of(data: &Data, id: PhotoId) -> String {
    if let Some(name) = photo_editor::opened_name(id) {
        return name;
    }
    data.photo(id)
        .and_then(|p| data.note(p.note))
        .map(|n| n.title.trim().to_string())
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| "Photo".to_string())
}

/// "Name edited.jpg" for a copy of a picture called `name`.
fn file_name(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    if [".jpg", ".jpeg", ".png"].iter().any(|e| lower.ends_with(e)) { name.to_string() } else { format!("{name}.jpg") }
}

fn size_label(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{} KB", bytes.div_ceil(1024))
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
    let saved = photo_editor::saves(ctx);
    if st.opened != Some(id) || st.saved != saved {
        st.release(ctx);
        *st = State { opened: Some(id), saved, ..State::default() };
    }
    let path: Option<PathBuf> =
        data.photo_files.contains_key(&id).then(|| crate::store::photo_path(data, id)).flatten();
    // The user's own picture is read in full on a thread of its own.
    if !st.asked && data.photo_files.contains_key(&id) {
        match &path {
            Some(p) => st.start(ctx, p),
            None => st.asked = true,
        }
    }
    let done = st.reading.lock().unwrap_or_else(|e| e.into_inner()).take();
    let failed = matches!(done, Some(None));
    if let Some(Some(read)) = done {
        let (w, h, rgba) = read.pixels;
        st.facts = Some((read.size, read.bytes));
        st.full = Some((ctx.add_image(w, h, rgba), w as f32 / h.max(1) as f32));
    }
    let waiting = data.photo_files.contains_key(&id) && st.full.is_none() && st.asked && !failed;
    let shown = st.full.or_else(|| {
        let t = Thumb::of(data, &photo);
        thumb::prepare(ctx, &t)
    });

    // A tap that nothing followed puts the bars away, or brings them back.
    if let Some(at) = st.tap {
        let left = DOUBLE - (ctx.time - at);
        if left <= 0.0 {
            st.tap = None;
            st.bare = !st.bare;
        } else {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(left));
        }
    }
    let chrome = ctx.animate_bool(Id::new("photo preview chrome"), !st.bare, Tuning::new(0.3, 1.0));

    let m = Metrics::new(ctx, area);
    let screen = ctx.screen;
    let (top_pad, foot_pad) = m.content_pads();
    // The picture keeps between the bars, and takes the screen without them.
    let inner = Rect {
        min: vec2(screen.min.x, screen.min.y + top_pad * chrome),
        max: vec2(screen.max.x, screen.max.y - foot_pad * chrome),
    };
    let dark = ctx.theme.dark;
    let ground = if dark { Color::BLACK } else { Color::BLACK.lerp(Color::WHITE, chrome) };
    region(ctx, "photo preview", screen, |ui| {
        ui.painter().fill(screen, 0.0, ground);
        let fade = ui.ctx.animate_bool(Id::new("photo preview in"), true, Tuning::SNAP);
        match shown {
            Some((image, ratio)) => {
                let r = st.zoom.input(ui, "photo preview zoom", screen, LIMITS);
                if r.pressed {
                    st.press = r.pointer;
                    if ui.ctx.input.double_clicked {
                        st.tap = None;
                        st.press = None;
                    }
                }
                if r.released
                    && let (Some(a), Some(b)) = (st.press.take(), r.pointer.or(ui.ctx.input.pointer))
                    && (a - b).length() <= TOUCH_SLOP
                {
                    st.tap = Some(ui.ctx.time);
                    ui.ctx.request_repaint();
                }
                let fitted = if ratio > inner.width() / inner.height() {
                    vec2(inner.width(), inner.width() / ratio)
                } else {
                    vec2(inner.height() * ratio, inner.height())
                };
                let rect = Rect::from_center_size(inner.center() + st.zoom.pan, fitted * st.zoom.scale);
                ui.painter().image(
                    rect,
                    Corner::Radius(0.0),
                    image,
                    rust_glass::rect(0.0, 0.0, 1.0, 1.0),
                    Color::WHITE.fade(fade),
                );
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
    });

    // The bars, with the soft bands only while the picture runs under them.
    let under = ctx.animate_bool(Id::new("photo preview under"), st.zoom.scale > 1.01, Tuning::SNAP);
    shell::edge_bands(ctx, &m, chrome * under, chrome * under);

    let name = name_of(data, id);
    let items = [
        Item::new(Action::Back, crate::i18n::tr("common_back"), Symbol::Glyph(Glyph::BackBar), Placement::Leading)
            .back(),
        Item::new(Action::More, "More", Symbol::More, Placement::Trailing).menu(250.0),
    ];
    let foot = [
        Item::new(Action::Markup, "Markup", Symbol::Glyph(Glyph::Markup), Placement::BottomLeading),
        Item::new(Action::Crop, "Crop", Symbol::Glyph(Glyph::Crop), Placement::BottomLeading),
        Item::new(Action::Info, "Info", Symbol::Glyph(Glyph::InfoMark), Placement::BottomTrailing),
        Item::new(Action::Share, "Share", Symbol::Glyph(Glyph::ShareBox), Placement::BottomTrailing)
            .enabled(path.is_some()),
    ];
    let mut picked = None;
    let has_file = path.is_some();
    let top = Top {
        items: &items,
        title: &name,
        title_menu: None,
        content: 1.0,
        sidebar: 0.0,
        mode: None,
        word: Some((Action::Edit, "Edit")),
    };
    // The tab overview takes the bars' place while the picture shrinks into its card.
    let bars = chrome * crate::screens::tabs::chrome();
    let hit = shell::top_bar(ctx, &m, bars, &top, &mut st.title, &mut |ui, of| {
        let MenuOf::Item(Action::More) = of else { return false };
        let mut close = false;
        if has_file && ui.add(MenuItem::new("Save to Downloads").icon(Icon::Download)).clicked() {
            picked = Some(Hand::Downloads);
            close = true;
        }
        if ui.add(MenuItem::new("Tabs").icon(Icon::Window)).clicked() {
            crate::screens::tabs::request();
            close = true;
        }
        if ui.add(MenuItem::new("Full Screen").icon(Icon::Eye)).clicked() {
            st.bare = true;
            close = true;
        }
        close
    });
    let out = shell::bottom_bar_as(ctx, "photo preview foot", &m, bars, &foot, 0.0, 0.0, &mut |_, _| false);

    let mut edit = None;
    match hit.or(out.hit) {
        Some(Action::Back) if nav.can_back() => {
            nav.back();
        }
        Some(Action::Edit) => edit = Some(Start::Adjust),
        Some(Action::Markup) => edit = Some(Start::Markup),
        Some(Action::Crop) => edit = Some(Start::Crop),
        Some(Action::Info) => st.info = true,
        Some(Action::Share) => picked = Some(Hand::Share),
        _ => {}
    }
    if let (Some(how), Some(path)) = (picked, &path) {
        host::hand_file(ctx, data.data_dir.as_deref(), path, &file_name(&name), how);
    }
    if let Some(start) = edit {
        photo_editor::start_in(ctx, start);
        nav.push(Route::PhotoEditor(id));
    }
    info_sheet(st, ctx, &name);
}

/// Name, size and format.
fn info_sheet(st: &mut State, ctx: &mut Context, name: &str) {
    let id = Id::new("photo info sheet");
    if !crate::kit::showing(ctx, id, st.info) {
        return;
    }
    let mut open = st.info;
    let w = (ctx.screen.width() - 16.0).min(480.0);
    let mut rows: Vec<(&str, String)> = vec![("Name", name.to_string())];
    if let Some(((pw, ph), bytes)) = st.facts {
        rows.push(("Dimensions", format!("{pw} \u{00d7} {ph}")));
        rows.push(("Size", size_label(bytes)));
    }
    rows.push(("Kind", "Image".to_string()));
    let h = 92.0 + rows.len() as f32 * 48.0 + 24.0;
    let mut close = false;
    sheet(ctx, id, &mut open, w, h, |ui| {
        close = header(ui, "Info", None).close;
        ui.spacing = 0.0;
        ui.space(12.0);
        let width = ui.available_width();
        let ink = ui.surface.text_color();
        let sec = ui.surface.secondary_color();
        for (i, (label, value)) in rows.iter().enumerate() {
            let row = ui.allocate(vec2(width, 48.0));
            let l = ui.layout_text(label, &TextStyle::new(17.0));
            let v = ui.layout_text(value, &TextStyle::new(17.0).truncate((width - l.size.x - 24.0).max(40.0)));
            ui.painter().text(vec2(row.min.x + 4.0, row.center().y - l.size.y * 0.5), &l, sec);
            ui.painter().text(vec2(row.max.x - 4.0 - v.size.x, row.center().y - v.size.y * 0.5), &v, ink);
            if i + 1 < rows.len() {
                let line = Rect::from_min_size(vec2(row.min.x + 4.0, row.max.y - 0.5), vec2(width - 8.0, 0.5));
                let c = ui.surface.separator_color();
                ui.painter().fill(line, 0.0, c);
            }
        }
    });
    st.info = open && !close;
}
