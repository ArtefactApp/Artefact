//! The photo editor, after iOS 27 Photos' edit mode: the picture on the
//! system background (white or black), Cancel and Done, Undo and Redo, the
//! mode's name and More over it, and at the foot a strip of choices, a tick
//! ruler and the mode bar. Five modes: Adjust (light and colour, one setting
//! at a time, hold the picture to compare), Crop (a frame with corner and edge
//! handles, straighten, quarter turns, mirror, shapes), Blur (paint blur or
//! pixelate, erase), Draw (a pen as vector paths) and Text (words you drag,
//! size and colour).
//!
//! A picture from a file is developed by LightCraft; the mock's is drawn by
//! [`develop`] the way it would. Done saves; Cancel throws the edit away,
//! asking first when there is something to lose. Pinch zooms the picture in
//! every mode but Crop.

pub(crate) mod chrome;
pub(crate) mod controls;
mod develop;
mod foot;
pub mod fonts;
mod geometry;
mod marks;
mod bake;
pub mod thumb;

#[cfg(test)]
mod captures;
#[cfg(test)]
mod tests;

use rust_glass::context::{Pinch, PinchPhase};
use rust_glass::input::Key;
use rust_glass::motion::fluid;
use rust_glass::path::{LineCap, Path, Stroke};
use rust_glass::prelude::*;
use rust_glass::widgets::popup::{fill_alpha, fold_offset, glyph_alpha, hand_over, popup_from, publish_fill};
use rust_glass::widgets::press::TOUCH_SLOP;

use self::chrome::Act;
use self::develop::{ADJ, Adj, Look, develop};
use self::geometry::{Crop, Dim, Handle};
use self::marks::{Fx, INKS, LEMON, Label, Marks, Pen, Placement, SKY, Smudge, SmudgeKind, TOMATO};
use crate::kit::canvas::Canvas;
use crate::kit::doc_shell::{Metrics, Swap};
use crate::kit::field::Field;
use crate::kit::line_icons::Line;
use crate::mock::{Data, NoteId, Photo, PhotoEdit, PhotoId};
use crate::shell::Nav;

/// The ground of the editor: the system's, as Photos' edit mode.
fn ground(dark: bool) -> Color {
    if dark { Color::BLACK } else { Color::WHITE }
}

/// How many steps Undo keeps.
const HISTORY: usize = 60;

/// The edit at one moment, for Undo and Redo.
struct Snapshot {
    adj: [f32; 12],
    turns: u8,
    mirror: bool,
    angle: f32,
    crop: Crop,
    base_crop: Crop,
    shape: usize,
    marks: Marks,
}

const MODES: [(Line, &str); 5] = [
    (Line::Adjust, crate::i18n::tk("photo_adjust")),
    (Line::Crop, crate::i18n::tk("photo_crop")),
    (Line::Blur, crate::i18n::tk("photo_blur")),
    (Line::Pen, crate::i18n::tk("photo_draw")),
    (Line::TextT, crate::i18n::tk("photo_text")),
];
const ADJUST: usize = 0;
const CROP: usize = 1;
const BLUR: usize = 2;
const DRAW: usize = 3;
const TEXT: usize = 4;

/// The shapes of the crop. `None` is free, the original keeps the picture's.
const SHAPES: [(&str, Option<f32>); 8] = [
    (crate::i18n::tk("photo_free"), None),
    (crate::i18n::tk("photo_original"), None),
    ("1:1", Some(1.0)),
    ("4:5", Some(4.0 / 5.0)),
    ("3:4", Some(3.0 / 4.0)),
    ("4:3", Some(4.0 / 3.0)),
    ("16:9", Some(16.0 / 9.0)),
    ("9:16", Some(9.0 / 16.0)),
];

/// The long side of the developed preview, in pixels.
const PREVIEW: u32 = 420;
/// The long side of a real photo developed with LightCraft while editing.
#[cfg(feature = "engine")]
const PREVIEW_REAL: u32 = 720;
/// The long side once the edits have rested (Kotlin's preview), developed off the UI thread.
#[cfg(feature = "engine")]
const PREVIEW_SHARP: u32 = 1280;
#[cfg(feature = "engine")]
const SHARPEN_AFTER: f64 = 0.07;

#[cfg(feature = "engine")]
#[derive(Default)]
struct Sharpen {
    /// The edit on screen and when it arrived.
    key: u64,
    since: f64,
    /// The edit the screen already shows sharp.
    shown: Option<u64>,
    job: Option<(u64, std::sync::Arc<std::sync::Mutex<Option<Option<develop::Developed>>>>)>,
    /// A developer of its own: the UI's one is never waited for.
    engine: Option<std::sync::Arc<artefact::PhotoEditor>>,
}

#[cfg(feature = "engine")]
impl Sharpen {
    /// Swaps the 720 px picture of `key` in `slot` for a 1280 px one once it has rested.
    fn follow(&mut self, ctx: &mut Context, slot: Option<Img>, key: u64, path: &std::path::Path, look: &Look) {
        let Some(img) = slot.filter(|i| i.key == key) else { return };
        if self.key != key {
            (self.key, self.since, self.shown) = (key, ctx.time, None);
        }
        if let Some((wanted, done)) = &self.job {
            let Some(result) = done.lock().unwrap_or_else(|e| e.into_inner()).take() else { return };
            let wanted = *wanted;
            self.job = None;
            if wanted == key {
                self.shown = Some(key);
                if let Some(d) = result {
                    ctx.update_image(img.id, d.w, d.h, d.rgba);
                    ctx.request_repaint();
                }
                return;
            }
        }
        if self.shown == Some(key) {
            return;
        }
        let wait = SHARPEN_AFTER - (ctx.time - self.since);
        if wait > 0.0 {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait));
            return;
        }
        let engine = self.engine.get_or_insert_with(artefact::PhotoEditor::new).clone();
        let file = path.to_string_lossy().into_owned();
        let json = State::settings_json(look, true);
        let done = std::sync::Arc::new(std::sync::Mutex::new(None));
        let (out, waker) = (done.clone(), ctx.waker());
        self.job = Some((key, done));
        std::thread::spawn(move || {
            rust_glass::worker_thread();
            let made = engine.render(file, json, PREVIEW_SHARP).ok();
            let made = made.map(|i| develop::Developed { w: i.width, h: i.height, rgba: i.rgba });
            *out.lock().unwrap_or_else(|e| e.into_inner()) = Some(made);
            if let Some(w) = waker {
                w.wake();
            }
        });
        if ctx.waker().is_none() {
            ctx.request_repaint_after(std::time::Duration::from_millis(30));
        }
    }
}

/// A developed picture on the GPU.
#[derive(Clone, Copy)]
struct Img {
    key: u64,
    id: ImageId,
}

/// What a finger is doing on the picture.
#[derive(Clone, Copy, Default)]
struct Touch {
    origin: Option<Vec2>,
    dragging: bool,
    started: f64,
}

/// What a frame of fingers on the picture came to.
#[derive(Default)]
struct Events {
    pinch: Option<Pinch>,
    press: Option<Vec2>,
    /// Where the finger is and how far it moved since the last frame, once it
    /// is past the slop.
    drag: Option<(Vec2, Vec2)>,
    /// Where the press ended, and whether it was dragged.
    release: Option<(Vec2, bool)>,
    /// The press is still, and has lasted this long.
    still_for: f32,
    double: bool,
}

/// A finger holding a part of the crop frame.
struct CropDrag {
    handle: Handle,
    /// The handle's point minus the finger's, in box fractions.
    grab: Vec2,
    last: Vec2,
    blocked: bool,
}

pub struct State {
    opened: Option<PhotoId>,
    seed: u32,
    mode: usize,
    /// The mode switch's thumb, in cells.
    thumb: Spring,
    adj: [f32; 12],
    selected: usize,
    turns: u8,
    mirror: bool,
    angle: f32,
    crop: Crop,
    base_crop: Crop,
    shape: usize,
    marks: Marks,
    brush: f32,
    pen_width: f32,
    pen_ink: usize,
    smudge: SmudgeKind,
    chosen: Option<usize>,
    typing: Option<usize>,
    typing_frames: u32,
    last_ink: usize,
    last_style: u8,
    last_font: u8,
    /// The word the font picker was opened for.
    font_for: Option<usize>,
    canvas: Canvas,
    view_center: Vec2,
    touch: Touch,
    compare: f32,
    history: Vec<Snapshot>,
    /// Where in `history` the edit is.
    at: usize,
    /// Show Original was chosen in More.
    original_on: bool,
    mode_name: Swap,
    /// The chip over the picture.
    caption: Option<String>,
    grid: Spring,
    crop_drag: Option<CropDrag>,
    label_drag: Option<(usize, Vec2)>,
    snapped: bool,
    stroking: bool,
    pointer: Option<Vec2>,
    normal: Option<Img>,
    frame: Option<Img>,
    original: Option<Img>,
    fx: Option<Fx>,
    fx_key: (u32, u8),
    closing: bool,
    discard_open: bool,
    /// Path of the real photo file, if this note photo came from disk.
    real_path: Option<std::path::PathBuf>,
    /// Native aspect ratio (width / height) of the real photo, once decoded.
    real_ratio: Option<f32>,
    #[cfg(feature = "engine")]
    engine: Option<std::sync::Arc<artefact::PhotoEditor>>,
    #[cfg(not(feature = "engine"))]
    engine: Option<()>,
    #[cfg(feature = "engine")]
    sharp: Sharpen,
}

impl Default for State {
    fn default() -> Self {
        Self {
            opened: None,
            seed: 11,
            mode: ADJUST,
            thumb: Spring::new(0.0),
            adj: [0.0; 12],
            selected: 0,
            turns: 0,
            mirror: false,
            angle: 0.0,
            crop: Crop::WHOLE,
            base_crop: Crop::WHOLE,
            shape: 0,
            marks: Marks::default(),
            brush: 0.06,
            pen_width: 0.012,
            pen_ink: 4,
            smudge: SmudgeKind::Blur,
            chosen: None,
            typing: None,
            typing_frames: 0,
            last_ink: 0,
            last_style: 0,
            last_font: 0,
            font_for: None,
            canvas: Canvas::new(),
            view_center: Vec2::ZERO,
            touch: Touch::default(),
            compare: 0.0,
            history: Vec::new(),
            at: 0,
            original_on: false,
            mode_name: Swap::default(),
            caption: None,
            grid: Spring::new(0.0),
            crop_drag: None,
            label_drag: None,
            snapped: false,
            stroking: false,
            pointer: None,
            normal: None,
            frame: None,
            original: None,
            fx: None,
            fx_key: (u32::MAX, 0),
            closing: false,
            discard_open: false,
            real_path: None,
            real_ratio: None,
            #[cfg(feature = "engine")]
            engine: None,
            #[cfg(not(feature = "engine"))]
            engine: None,
            #[cfg(feature = "engine")]
            sharp: Sharpen::default(),
        }
    }
}

impl State {
    fn look(&self, crop: Crop) -> Look {
        Look {
            adj: self.adj,
            turns: self.turns,
            mirror: self.mirror,
            angle: self.angle,
            crop,
            seed: self.seed,
        }
    }

    fn dim(&self) -> Dim {
        if let Some(r) = self.real_ratio {
            let base = Dim::of_ratio(r.max(0.05));
            if self.turns % 2 == 1 { base.turned() } else { base }
        } else {
            self.look(Crop::WHOLE).dim()
        }
    }

    /// LightCraft `DevelopSettings` JSON matching the Kotlin photo editor.
    #[cfg(feature = "engine")]
    fn settings_json(look: &Look, include_crop: bool) -> String {
        let mut root = serde_json::Map::new();
        let fields: [(usize, &str, &str); 12] = [
            (0, "light", "exposure"),
            (1, "light", "contrast"),
            (2, "light", "highlights"),
            (3, "light", "shadows"),
            (4, "light", "whites"),
            (5, "light", "blacks"),
            (6, "color", "vibrance"),
            (7, "color", "saturation"),
            (8, "effects", "clarity"),
            (9, "detail", "sharpen_amount"),
            (10, "vignette", "amount"),
            (11, "effects", "texture"),
        ];
        for (idx, sec, field) in fields {
            let v = look.adj[idx];
            if v != 0.0 {
                let entry = root
                    .entry(sec.to_string())
                    .or_insert_with(|| serde_json::Value::Object(serde_json::Map::new()));
                if let serde_json::Value::Object(m) = entry {
                    m.insert(field.to_string(), serde_json::json!(v as f64));
                }
            }
        }
        let orientation = match (look.turns % 4, look.mirror) {
            (0, false) => "Normal",
            (0, true) => "FlipH",
            (1, false) => "Rotate90",
            (1, true) => "Transverse",
            (2, false) => "Rotate180",
            (2, true) => "FlipV",
            (_, false) => "Rotate270",
            (_, true) => "Transpose",
        };
        if orientation != "Normal" {
            root.insert("orientation".to_string(), serde_json::json!(orientation));
        }
        if include_crop && (look.angle != 0.0 || !look.crop.is_whole()) {
            let c = look.crop;
            root.insert(
                "crop".to_string(),
                serde_json::json!({
                    "geometry": {
                        "rect": { "x0": c.x0 as f64, "y0": c.y0 as f64, "x1": c.x1 as f64, "y1": c.y1 as f64 },
                        "angle": look.angle as f64,
                    }
                }),
            );
        }
        serde_json::Value::Object(root).to_string()
    }

    /// Develops `look` into RGBA pixels using LightCraft when a real photo
    /// file exists, otherwise using the procedural mock scene.
    #[cfg(feature = "engine")]
    fn render_real(
        engine: &mut Option<std::sync::Arc<artefact::PhotoEditor>>,
        real_path: Option<&std::path::Path>,
        look: &Look,
        fx: Option<&Fx>,
        include_crop: bool,
    ) -> develop::Developed {
        if let Some(path) = real_path {
            let ed = engine.get_or_insert_with(artefact::PhotoEditor::new);
            let json = Self::settings_json(look, include_crop);
            if let Ok(img) = ed.render(path.to_string_lossy().into_owned(), json, PREVIEW_REAL) {
                return develop::Developed { w: img.width, h: img.height, rgba: img.rgba };
            }
        }
        develop(look, fx, PREVIEW)
    }

    #[cfg(not(feature = "engine"))]
    fn render_real(
        _engine: &mut Option<()>,
        _real_path: Option<&std::path::Path>,
        look: &Look,
        fx: Option<&Fx>,
        _include_crop: bool,
    ) -> develop::Developed {
        develop(look, fx, PREVIEW)
    }

    /// Any adjustment, a frame that is not the start, or any mark.
    fn changed(&self) -> bool {
        self.adj.iter().any(|v| *v != 0.0)
            || self.turns != 0
            || self.mirror
            || self.angle != 0.0
            || !self.crop.is_whole()
            || !self.marks.is_empty()
    }

    fn reset(&mut self) {
        self.adj = [0.0; 12];
        self.turns = 0;
        self.mirror = false;
        self.angle = 0.0;
        self.crop = Crop::WHOLE;
        self.base_crop = Crop::WHOLE;
        self.shape = 0;
        self.marks.clear();
        self.chosen = None;
        self.typing = None;
        self.fx = None;
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            adj: self.adj,
            turns: self.turns,
            mirror: self.mirror,
            angle: self.angle,
            crop: self.crop,
            base_crop: self.base_crop,
            shape: self.shape,
            marks: self.marks.clone(),
        }
    }

    fn is_at(&self, s: &Snapshot) -> bool {
        self.adj == s.adj
            && self.turns == s.turns
            && self.mirror == s.mirror
            && self.angle == s.angle
            && self.crop == s.crop
            && self.shape == s.shape
            && self.marks.pens == s.marks.pens
            && self.marks.smudges == s.marks.smudges
            && self.marks.labels == s.marks.labels
    }

    /// Keeps the edit for Undo, once a finger has finished with it.
    fn record(&mut self) {
        if self.history.get(self.at).is_some_and(|s| self.is_at(s)) {
            return;
        }
        let now = self.snapshot();
        if !self.history.is_empty() {
            self.history.truncate(self.at + 1);
        }
        self.history.push(now);
        if self.history.len() > HISTORY {
            self.history.remove(1);
        }
        self.at = self.history.len() - 1;
    }

    fn restore(&mut self, at: usize) {
        let Some(s) = self.history.get(at) else { return };
        self.at = at;
        self.adj = s.adj;
        self.turns = s.turns;
        self.mirror = s.mirror;
        self.angle = s.angle;
        self.crop = s.crop;
        self.base_crop = s.base_crop;
        self.shape = s.shape;
        // A version no picture was developed for yet.
        let version = self.marks.fx_version + 1;
        self.marks = s.marks.clone();
        self.marks.fx_version = version;
        self.chosen = None;
        self.typing = None;
        self.fx = None;
        self.fx_key = (u32::MAX, 0);
    }

    /// What a button or a menu row does to the edit.
    fn act(&mut self, ctx: &mut Context, act: Act) {
        match act {
            Act::Undo if self.at > 0 => self.restore(self.at - 1),
            Act::Redo => self.restore(self.at + 1),
            Act::RotateRight => rotate_picture(self, ctx),
            Act::RotateLeft => {
                for _ in 0..3 {
                    rotate_picture(self, ctx);
                }
            }
            Act::Flip => mirror_picture(self, ctx),
            Act::ShowOriginal => self.original_on = !self.original_on,
            Act::Revert => {
                self.reset();
                self.fx_key = (u32::MAX, 0);
                self.marks.fx_version += 1;
                ctx.haptic(Feel::Fall);
            }
            Act::Undo | Act::Cancel | Act::Done => {}
        }
    }

    /// The ratio the crop keeps, if its shape asks for one.
    fn aspect(&self) -> Option<f32> {
        match self.shape {
            0 => None,
            1 => Some(self.dim().ratio()),
            n => SHAPES[n].1,
        }
    }

    fn free_images(&mut self, ctx: &mut Context) {
        for img in [self.normal.take(), self.frame.take(), self.original.take()].into_iter().flatten() {
            ctx.remove_image(img.id);
        }
    }

    /// The developed picture for `key` in `slot`, developed again when it changed.
    fn image(
        ctx: &mut Context,
        slot: &mut Option<Img>,
        key: u64,
        make: impl FnOnce() -> develop::Developed,
    ) -> ImageId {
        match slot {
            Some(img) if img.key == key => img.id,
            _ => {
                let d = make();
                let id = match slot {
                    Some(img) => {
                        ctx.update_image(img.id, d.w, d.h, d.rgba);
                        img.id
                    }
                    None => ctx.add_image(d.w, d.h, d.rgba),
                };
                *slot = Some(Img { key, id });
                id
            }
        }
    }
}

/// Where the image viewer asks the editor to start.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Start {
    Adjust,
    Crop,
    Markup,
}

/// The next editor to open starts in `start`'s mode.
pub fn start_in(ctx: &mut Context, start: Start) {
    let mode = match start {
        Start::Adjust => ADJUST,
        Start::Crop => CROP,
        Start::Markup => DRAW,
    };
    ctx.set(Id::new("photo editor start"), Some(mode));
}

/// How many times a picture has been saved: a viewer reads its file again
/// when this moves.
pub fn saves(ctx: &mut Context) -> u64 {
    ctx.get(Id::new("photo editor saves"))
}

/// The file name of a picture that was opened from a file.
pub fn opened_name(id: PhotoId) -> Option<String> {
    let file = OPENED_FILE.lock().unwrap_or_else(|e| e.into_inner());
    file.as_ref().filter(|f| f.0 == id).map(|f| f.1.clone())
}

/// The largest rectangle of `ratio` (width over height) in `area`, centered.
/// A picture opened from a file, not from a note: its id and file name.
static OPENED_FILE: std::sync::Mutex<Option<(PhotoId, String)>> = std::sync::Mutex::new(None);

/// Takes an image file into the editor, as an upright JPEG copy that belongs
/// to no note. The copy of the file opened before goes. `None` when it isn't
/// a picture or nothing is kept on disk.
pub fn open_file(data: &mut Data, path: &std::path::Path, name: &str) -> Option<PhotoId> {
    let dir = data.data_dir.clone()?;
    let is_picture = [".jpg", ".jpeg", ".png"].iter().any(|e| name.to_ascii_lowercase().ends_with(e));
    if !is_picture {
        return None;
    }
    let img = image::ImageReader::open(path).ok()?.with_guessed_format().ok()?.decode().ok()?;
    let mut file = OPENED_FILE.lock().unwrap_or_else(|e| e.into_inner());
    let old: Vec<PhotoId> =
        data.photos.iter().filter(|p| p.note == NoteId(0) && p.list.is_none()).map(|p| p.id).collect();
    crate::screens::note::forget_photos(data, &old);
    let id = PhotoId(data.new_id());
    let copy = dir.join("opened.jpg");
    // A JPEG is copied as it is (the editor stands it upright); others are made one.
    let jpeg = std::fs::read(path).is_ok_and(|b| b.starts_with(&[0xFF, 0xD8]));
    let ready = if jpeg {
        std::fs::copy(path, &copy).is_ok()
    } else {
        img.to_rgb8().save_with_format(&copy, image::ImageFormat::Jpeg).is_ok()
    };
    if !ready || !crate::store::keep_photo(data, id, &copy) {
        return None;
    }
    let _ = std::fs::remove_file(&copy);
    data.photos.push(Photo { id, note: NoteId(0), list: None, seed: 0 });
    *file = Some((id, name.to_string()));
    Some(id)
}

/// Done on a picture opened from a file: "<name> edited.jpg" goes to
/// Downloads. False for any other picture.
fn save_copy(ctx: &mut Context, data: &Data, id: PhotoId) -> bool {
    let file = OPENED_FILE.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let Some((_, name)) = file.filter(|f| f.0 == id) else { return false };
    let stem = name.rsplit_once('.').map_or(name.as_str(), |(s, _)| s);
    let saved = crate::store::photo_path(data, id).and_then(|path| {
        crate::host::save_download(ctx, data.data_dir.as_deref(), &path, &format!("{stem} edited.jpg"))
    });
    match saved {
        Some(n) => ctx.toast(Some(Icon::Check), crate::i18n::trf("rs_saved_n_downloads", &[&n])),
        None => ctx.toast(Some(Icon::Warning), "The picture couldn't be saved."),
    }
    true
}

fn fit(area: Rect, ratio: f32) -> Rect {
    let (w, h) = (area.width().max(1.0), area.height().max(1.0));
    let size = if w / h > ratio { vec2(h * ratio, h) } else { vec2(w, w / ratio) };
    Rect::from_center_size(area.center(), size)
}

pub fn show(state: &mut State, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data) {
    let crate::shell::Route::PhotoEditor(id) = nav.current() else { return };
    fonts::init(ctx, data.data_dir.as_deref());
    // A font file the picker brought, for the word that asked.
    if let Some(files) = crate::host::take_files("photo-font")
        && let Some(file) = files.first()
    {
        match fonts::add(ctx, data.data_dir.as_deref(), file) {
            Some(i) => {
                if let Some(l) = state.font_for.take().and_then(|k| state.marks.labels.get_mut(k)) {
                    l.font = i;
                    state.last_font = i;
                }
            }
            None => ctx.toast(Some(Icon::Warning), crate::i18n::tr("photo_font_unusable")),
        }
        state.font_for = None;
    }
    // Opened again after it closed: a real stack has a screen below; the
    // page that is leaving is drawn with one that has not, and keeps its edit.
    let reopened = state.closing && nav.can_back();
    if state.opened != Some(id) || reopened {
        #[cfg(feature = "engine")]
        if let Some(ed) = state.engine.take() {
            ed.release();
        }
        state.free_images(ctx);
        *state = State::default();
        state.opened = Some(id);
        if let Some(mode) = ctx.get::<Option<usize>>(Id::new("photo editor start")) {
            state.mode = mode;
            state.thumb = Spring::new(mode as f32);
            ctx.set(Id::new("photo editor start"), None::<usize>);
        }
        state.seed = data.photo(id).map_or(11, |p| p.seed);
        state.real_path = crate::store::photo_path(data, id).filter(|p| p.is_file());
        // A camera picture stored turned is stood upright first (EXIF 2 to 8).
        if let Some(path) = &state.real_path
            && bake::upright(path)
        {
            if let Some(thumb) = crate::store::thumb_path(id)
                && let Ok(img) = image::open(path)
            {
                let _ = img.thumbnail(512, 512).to_rgb8().save_with_format(&thumb, image::ImageFormat::Jpeg);
            }
            thumb::invalidate(ctx, id);
        }
        if let Some(path) = &state.real_path
            && let Ok(dims) = image::image_dimensions(path)
            && dims.1 > 0
        {
            state.real_ratio = Some(dims.0 as f32 / dims.1 as f32);
        }
    }
    editor(state, ctx, area, nav, data, id);
}

fn editor(state: &mut State, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data, id: PhotoId) {
    let screen = ctx.screen;
    let dark = ctx.theme.dark;
    let base = ground(dark);
    region(ctx, "photo ground", screen, |ui| {
        ui.painter().fill(screen, 0.0, base);
    });

    // The layout: the two top rows, the picture, the strip, the ruler and
    // the mode bar.
    let m = Metrics::new(ctx, area);
    let bar_w = (screen.width() - 48.0).min(380.0);
    let bar = Rect::from_min_size(
        vec2(screen.center().x - bar_w * 0.5, m.bottom - chrome::MODES_H),
        vec2(bar_w, chrome::MODES_H),
    );
    let ruler = Rect { min: vec2(area.min.x, bar.min.y - 52.0), max: vec2(area.max.x, bar.min.y - 8.0) };
    let strip = Rect { min: vec2(area.min.x, ruler.min.y - 56.0), max: vec2(area.max.x, ruler.min.y) };
    let picture = Rect {
        min: vec2(area.min.x + 12.0, m.top + chrome::TOP + 12.0),
        max: vec2(area.max.x - 12.0, strip.min.y - 8.0),
    };

    // Typing takes the keys and the screen.
    if state.typing.is_some() && ctx.input.take_key(Key::Escape) {
        finish_typing(state);
    } else if state.chosen.is_some() && state.mode == TEXT && ctx.input.take_key(Key::Escape) {
        state.chosen = None;
    }

    let dim = state.dim();
    let moved_center = picture.center() - state.view_center;
    if state.view_center != Vec2::ZERO && moved_center.length() > 0.5 {
        state.canvas.pan += moved_center;
    }
    if state.view_center == Vec2::ZERO {
        state.canvas.pan = picture.center();
    }
    state.view_center = picture.center();
    state.canvas.step(ctx);

    // ---- the picture
    state.caption = if state.original_on { Some("ORIGINAL".to_string()) } else { foot::caption(state) };
    if state.mode == CROP {
        crop_view(state, ctx, picture, dim);
    } else {
        picture_view(state, ctx, picture, dim);
    }

    // Fade edges only when the zoomed or panned photo extends past the frame.
    let shown = shown_rect(state, picture, (state.crop.width() * dim.w) / (state.crop.height() * dim.h));
    let clip_top = state.mode != CROP && shown.min.y < picture.min.y - 1.0;
    let clip_bot = state.mode != CROP && shown.max.y > picture.max.y + 1.0;
    if clip_top || clip_bot {
        region(ctx, "photo fades", picture.expand(2.0), |ui| {
            let band = 18.0;
            let mut p = ui.painter();
            if clip_top {
                let top_band = Rect::from_min_size(picture.min - vec2(0.0, 2.0), vec2(picture.width(), band));
                p.gradient(top_band, 0.0, base, base.fade(0.0), vec2(0.0, 1.0));
            }
            if clip_bot {
                let bot_band = Rect::from_min_size(
                    vec2(picture.min.x, picture.max.y - band + 2.0),
                    vec2(picture.width(), band),
                );
                p.gradient(bot_band, 0.0, base.fade(0.0), base, vec2(0.0, 1.0));
            }
        });
    }

    // ---- the foot and the glass
    foot::show(state, ctx, foot::Rows { strip, ruler }, dim);

    let changed = state.changed();
    let top = chrome::Top {
        changed,
        undo: state.at > 0,
        redo: state.at + 1 < state.history.len(),
        original: state.original_on,
        mode: crate::i18n::tt(MODES[state.mode].1),
    };
    let asked = chrome::top(ctx, &m, &top, &mut state.mode_name);
    let (mut close, mut done) = (false, false);
    match asked {
        Some(Act::Cancel) => close = true,
        Some(Act::Done) => done = true,
        Some(a) => {
            finish_typing(state);
            state.act(ctx, a);
            ctx.request_repaint();
        }
        None => {}
    }
    state.discard_open = ctx.popup_open(chrome::discard_menu());

    // The mode bar.
    if state.thumb.step(state.mode as f32, ctx.tuning(fluid::follow()), ctx.dt) {
        ctx.request_repaint();
    }
    if let Some(i) = chrome::modes(ctx, bar, &MODES, state.thumb.value, state.mode)
        && i != state.mode
    {
        finish_typing(state);
        if state.mode == TEXT {
            state.chosen = None;
        }
        state.mode = i;
        state.stroking = false;
        state.label_drag = None;
        state.original_on = false;
        ctx.haptic(Feel::Tick);
        ctx.request_repaint();
    }

    if state.typing.is_some() {
        typing_overlay(state, ctx, &m, strip);
    }

    // Undo keeps the edit as each touch leaves it.
    if !ctx.input.down && !ctx.pinching() && state.typing.is_none() && state.crop_drag.is_none() && !state.stroking {
        let before = state.history.len();
        let at = state.at;
        state.record();
        if state.history.len() != before || state.at != at {
            ctx.request_repaint();
        }
    }

    // ---- what the taps asked for
    if done && !state.closing {
        state.closing = true;
        if changed {
            let mut saved_real = true;
            #[cfg(feature = "engine")]
            if let Some(path) = state.real_path.clone() {
                let look = state.look(state.crop);
                let json = State::settings_json(&look, true);
                let ed = state.engine.get_or_insert_with(artefact::PhotoEditor::new);
                let out_path = path.clone();
                match ed.export_jpeg(
                    path.to_string_lossy().into_owned(),
                    json,
                    out_path.to_string_lossy().into_owned(),
                    92,
                ) {
                    Ok(()) => {
                        if !bake::marks(&out_path, &state.marks, state.dim(), look.angle, look.crop) {
                            ctx.toast(Some(Icon::Warning), "The marks couldn't be painted on the picture.");
                        }
                        state.marks.clear();
                        if let Some(thumb) = crate::store::thumb_path(id)
                            && let Ok(img) = image::open(&out_path)
                        {
                            let _ = img
                                .thumbnail(512, 512)
                                .to_rgb8()
                                .save_with_format(&thumb, image::ImageFormat::Jpeg);
                        }
                        thumb::invalidate(ctx, id);
                        // Reset edits since they are now baked into the JPEG.
                        state.adj = [0.0; 12];
                        state.turns = 0;
                        state.mirror = false;
                        state.angle = 0.0;
                        state.crop = Crop::WHOLE;
                    }
                    Err(_) => {
                        saved_real = false;
                        state.closing = false;
                        ctx.haptic(Feel::Reject);
                        ctx.toast(Some(Icon::Warning), "The picture couldn't be saved.");
                    }
                }
            }
            if saved_real {
                let n = saves(ctx) + 1;
                ctx.set(Id::new("photo editor saves"), n);
            }
            if saved_real && save_copy(ctx, data, id) {
                nav.back();
            } else if saved_real {
                let (mut crop, marks) =
                    ([0.0; 4], state.marks.pens.len() + state.marks.smudges.len() + state.marks.labels.len());
                crop.copy_from_slice(&[state.crop.x0, state.crop.y0, state.crop.x1, state.crop.y1]);
                let saved = data.photo_edits.get(&id).map_or(0, |e| e.saved) + 1;
                data.photo_edits.insert(
                    id,
                    PhotoEdit {
                        adj: state.adj,
                        turns: state.turns,
                        mirror: state.mirror,
                        angle: state.angle,
                        crop,
                        marks: marks as u32,
                        saved,
                    },
                );
                ctx.toast(Some(Icon::Check), "Picture saved");
                ctx.haptic(Feel::Confirm);
                nav.back();
            }
        } else {
            nav.back();
        }
    } else if close && !state.closing {
        state.closing = true;
        nav.back();
    }
}

// ------------------------------------------------------------------ gestures

/// Reads the fingers over `rect`: a pinch, a press and its drag, its release.
fn read_touch(state: &mut State, ui: &mut Ui, id: &'static str, rect: Rect) -> Events {
    let mut out = Events::default();
    let gid = ui.make_id(id);
    let r = ui.interact(gid, rect, Sense::Drag);
    out.double = r.double_clicked;
    let pinch = ui.pinch(gid.with("pinch"), rect);
    out.pinch = pinch;
    if pinch.is_some() || ui.ctx.pinching() {
        // The first finger's press is the pinch's now.
        state.touch = Touch::default();
        return out;
    }
    let now = ui.ctx.time;
    if r.pressed {
        let at = r.pointer.unwrap_or(rect.center());
        state.touch = Touch { origin: Some(at), dragging: false, started: now };
        out.press = Some(at);
    }
    if let Some(origin) = state.touch.origin {
        let at = r.pointer.or(ui.ctx.input.pointer).unwrap_or(origin);
        state.pointer = Some(at);
        if (r.held || r.released) && !state.touch.dragging && (at - origin).length() > TOUCH_SLOP {
            state.touch.dragging = true;
            out.drag = Some((at, at - origin));
        } else if state.touch.dragging && (r.held || r.released) && !r.pressed {
            out.drag = Some((at, r.delta));
        }
        if r.held && !state.touch.dragging {
            out.still_for = (now - state.touch.started) as f32;
        }
        if r.released || (!r.held && !r.pressed) {
            out.release = Some((at, state.touch.dragging));
            state.touch = Touch::default();
            state.pointer = None;
        }
    }
    out
}

/// Zooms and pans the picture with a pinch; a drag pans when zoomed.
fn follow_view(state: &mut State, ctx: &mut Context, ev: &Events, area: Rect, zoom_drag: bool) {
    if let Some(p) = &ev.pinch {
        state.canvas.follow(p);
        ctx.request_repaint();
    } else if zoom_drag
        && state.canvas.scale > 1.01
        && let Some((_, d)) = ev.drag
    {
        state.canvas.pan_by(d);
    }
    // Never smaller than the picture; never wandering off it.
    let ended = ev.pinch.is_none_or(|p| p.phase == PinchPhase::Ended);
    if state.canvas.scale < 1.0 && ended && ev.pinch.is_none() {
        state.canvas.glide_to(1.0, area.center());
    }
    let k = state.canvas.scale.max(1.0);
    let slack = vec2(area.width() * (k - 1.0) * 0.5 + 24.0, area.height() * (k - 1.0) * 0.5 + 24.0);
    if state.canvas.scale >= 1.0 {
        let c = area.center();
        state.canvas.pan = vec2(
            state.canvas.pan.x.clamp(c.x - slack.x, c.x + slack.x),
            state.canvas.pan.y.clamp(c.y - slack.y, c.y + slack.y),
        );
    }
}

// ------------------------------------------------------------------ the picture

/// The rectangle the developed picture is shown in, with the zoom.
fn shown_rect(state: &State, area: Rect, ratio: f32) -> Rect {
    let base = fit(area, ratio);
    let local = Rect::from_center_size(Vec2::ZERO, base.size());
    let center = area.center();
    // The canvas maps the offset from the middle of the area.
    let (a, b) = (state.canvas.to_screen(local.min), state.canvas.to_screen(local.max));
    let _ = center;
    Rect { min: a, max: b }
}

/// The five modes but Crop: the developed picture with its marks.
fn picture_view(state: &mut State, ctx: &mut Context, area: Rect, dim: Dim) {
    let crop = state.crop;
    let out_ratio = (crop.width() * dim.w) / (crop.height() * dim.h);
    let comparing = state.original_on || state.mode == ADJUST && state.compare > 0.5;

    // The blur and pixelate masks, when the strokes changed.
    let fx_key = (state.marks.fx_version, state.turns | (u8::from(state.mirror) << 3));
    if state.fx_key != fx_key {
        state.fx_key = fx_key;
        state.fx = Fx::build(&state.marks.smudges, dim);
    }

    let look = state.look(crop);
    let fx_bits = u64::from(state.marks.fx_version) + 1;
    let key = look.key(if state.fx.is_some() { fx_bits } else { 0 });
    let normal_id = {
        let fx = state.fx.as_ref();
        let real = state.real_path.as_deref();
        let eng = &mut state.engine;
        State::image(ctx, &mut state.normal, key, || State::render_real(eng, real, &look, fx, true))
    };
    #[cfg(feature = "engine")]
    if let Some(path) = state.real_path.as_deref() {
        state.sharp.follow(ctx, state.normal, key, path, &look);
    }
    let original_id = if comparing {
        let mut flat = look;
        flat.adj = [0.0; 12];
        let key = flat.key(7);
        let real = state.real_path.as_deref();
        let eng = &mut state.engine;
        Some(State::image(ctx, &mut state.original, key, || State::render_real(eng, real, &flat, None, true)))
    } else {
        None
    };

    let rect = shown_rect(state, area, out_ratio);
    let place = Placement { dim, angle: state.angle.to_radians(), crop, out: rect };
    let mode = state.mode;

    let mut ev = Events::default();
    let marks_visible = !comparing;
    let typing = state.typing;
    let chosen = state.chosen.filter(|_| mode == TEXT);
    let caption = if comparing { Some("ORIGINAL".to_string()) } else { state.caption.take() };
    let dark = ctx.theme.dark;
    // Keep the photo and all marks in one region: separate Order::Content layers
    // reorder on touch, so touching the photo would raise it above the marks.
    region(ctx, "photo canvas", area, |ui| {
        ev = read_touch(state, ui, "photo touch", area);
        let img = original_id.unwrap_or(normal_id);
        let mut p = ui.painter();
        p.image(rect, 2.0, img, rust_glass::rect(0.0, 0.0, 1.0, 1.0), Color::WHITE);
        p.stroke(rect, 2.0, 1.0, controls::ink(dark).fade(0.08));
        if marks_visible {
            marks::paint_pens(&mut p, &state.marks, &place);
            for (i, l) in state.marks.labels.iter().enumerate() {
                marks::paint_label(ui, l, &place, chosen == Some(i), typing == Some(i));
            }
        }
        // The guide of a snapped label.
        if state.label_drag.is_some() && state.snapped {
            let (a, b) = (place.screen(vec2(0.5, 0.0)), place.screen(vec2(0.5, 1.0)));
            ui.painter().line(a, b, 1.5, LEMON.fade(0.9));
        }
        // The brush under the finger.
        if (mode == BLUR || mode == DRAW)
            && state.stroking
            && let Some(at) = state.pointer
        {
            let width = if mode == BLUR { state.brush } else { state.pen_width };
            let r = (width * place.long() * 0.5).max(2.0);
            let mut ring = Path::new();
            ring.circle(at, r);
            let mut p = ui.painter();
            let mut outer = Path::new();
            outer.circle(at, r + 1.5);
            p.stroke_path(&outer, &Stroke::new(1.0), Color::rgba(0.0, 0.0, 0.0, 0.25));
            p.stroke_path(&ring, &Stroke::new(1.5), Color::white(0.9));
        }
        if let Some(text) = &caption {
            name_chip(ui, area, text);
        }
    });
    follow_view(state, ctx, &ev, area, mode == ADJUST);

    // Hold to compare, and a double tap to zoom.
    if ev.release.is_some_and(|r| !r.1) {
        state.original_on = false;
    }
    if mode == ADJUST {
        let holding = ev.still_for > 0.22 && state.canvas.scale <= 1.01;
        let target = if holding { 1.0 } else { 0.0 };
        if holding && state.compare < 0.5 {
            ctx.haptic(Feel::Tick);
        }
        state.compare = if holding { 1.0 } else { 0.0 };
        let _ = target;
        if ev.double {
            if state.canvas.scale > 1.05 {
                state.canvas.glide_to(1.0, area.center());
            } else if let Some(p) = ctx.input.pointer {
                state.canvas.glide_zoom(2.2, p);
            }
        }
    } else {
        state.compare = 0.0;
    }

    // What the fingers did, by mode.
    match mode {
        BLUR | DRAW => paint_strokes(state, ctx, &ev, &place, area),
        TEXT => text_touch(state, ctx, &ev, &place, area),
        _ => {}
    }
}

/// The small dark chip over the picture that names what is being set.
fn name_chip(ui: &mut Ui, area: Rect, text: &str) {
    let l = ui.layout_text(text, &TextStyle::new(11.0).weight(Weight::Semibold));
    let pill = Rect::from_center_size(vec2(area.center().x, area.max.y - 18.0), l.size + vec2(22.0, 10.0));
    let mut p = ui.painter();
    p.fill(pill, Corner::Capsule, Color::rgba(0.0, 0.0, 0.0, 0.55));
    p.text_centered(pill, &l, Color::WHITE, 1.0);
}

/// Blur and pen strokes follow the finger.
fn paint_strokes(state: &mut State, ctx: &mut Context, ev: &Events, place: &Placement, area: Rect) {
    let blur = state.mode == BLUR;
    let inside = |p: Vec2| place.out.contains(p) && area.contains(p);
    if let Some(at) = ev.press
        && (inside(at) && state.canvas.scale <= 1.01 || inside(at))
    {
        let q = clamp01(place.back(at));
        state.stroking = true;
        if blur {
            state.marks.smudges.push(Smudge { kind: state.smudge, width: state.brush, pts: vec![q] });
            state.marks.fx_version += 1;
        } else {
            state.marks.pens.push(Pen { ink: state.pen_ink, width: state.pen_width, pts: vec![q] });
        }
        ctx.haptic(Feel::Tick);
    }
    // A press that began in a pinch is not a stroke.
    if ev.pinch.is_some() {
        state.stroking = false;
    }
    if state.stroking
        && let Some((at, _)) = ev.drag
    {
        let q = clamp01(place.back(at));
        let step = if blur { 2.5 } else { 2.0 };
        if blur {
            if let Some(s) = state.marks.smudges.last_mut()
                && s.pts.last().is_none_or(|l| (place.screen(*l) - at).length() > step)
            {
                s.pts.push(q);
                state.marks.fx_version += 1;
            }
        } else if let Some(s) = state.marks.pens.last_mut()
            && s.pts.last().is_none_or(|l| (place.screen(*l) - at).length() > step)
        {
            s.pts.push(q);
        }
        ctx.request_repaint();
    }
    if ev.release.is_some() {
        state.stroking = false;
    }
}

fn clamp01(p: Vec2) -> Vec2 {
    vec2(p.x.clamp(0.0, 1.0), p.y.clamp(0.0, 1.0))
}

/// Where the crop's handle is, in box fractions.
fn drag_point(c: Crop, h: Handle) -> Vec2 {
    match h {
        Handle::Corner(0) => vec2(c.x0, c.y0),
        Handle::Corner(1) => vec2(c.x1, c.y0),
        Handle::Corner(2) => vec2(c.x1, c.y1),
        Handle::Corner(_) => vec2(c.x0, c.y1),
        Handle::Edge(0) => vec2(c.x0, c.center().y),
        Handle::Edge(1) => vec2(c.center().x, c.y0),
        Handle::Edge(2) => vec2(c.x1, c.center().y),
        Handle::Edge(_) => vec2(c.center().x, c.y1),
        Handle::Move => c.center(),
    }
}

/// Taps, drags and pinches on words.
fn text_touch(state: &mut State, ctx: &mut Context, ev: &Events, place: &Placement, _area: Rect) {
    // Pinch: size, turn and move the chosen word.
    if let (Some(p), Some(i)) = (&ev.pinch, state.chosen) {
        if let Some(l) = state.marks.labels.get_mut(i) {
            l.size = (l.size * p.scale_delta).clamp(0.015, 0.45);
            l.rotation += p.rotation_delta;
            let at = place.screen(l.pos) + p.pan_delta;
            l.pos = clamp01(place.back(at));
            ctx.request_repaint();
        }
        return;
    }
    // Which word is under a point (the last drawn on top).
    let label_at = |state: &State, ctx: &mut Context, at: Vec2| -> Option<usize> {
        for (i, l) in state.marks.labels.iter().enumerate().rev() {
            let size = (l.size * place.long()).max(1.0);
            let layout = ctx
                .text
                .layout(if l.text.is_empty() { " " } else { &l.text }, &marks::label_style(l.font, size));
            let pad = 0.34 * size;
            let half = vec2(layout.size.x * 0.5 + pad, layout.size.y * 0.5 + pad * 0.6);
            if Rect::from_center_size(place.screen(l.pos), half * 2.0).expand(10.0).contains(at) {
                return Some(i);
            }
        }
        None
    };
    if let Some(at) = ev.press {
        state.label_drag =
            label_at(state, ctx, at).map(|i| (i, place.screen(state.marks.labels[i].pos) - at));
        state.snapped = false;
    }
    if let (Some((at, _)), Some((i, grab))) = (ev.drag, state.label_drag) {
        // A word moves only once it is chosen: the first drag chooses it.
        state.chosen = Some(i);
        let mut q = place.back(at + grab);
        let centre = place.screen(vec2(0.5, q.y)).x;
        let snap = ((at + grab).x - centre).abs() < 9.0;
        if snap {
            q.x = 0.5;
            if !state.snapped {
                ctx.haptic(Feel::Tick);
            }
        }
        state.snapped = snap;
        if let Some(l) = state.marks.labels.get_mut(i) {
            l.pos = clamp01(q);
        }
        ctx.request_repaint();
    }
    if let Some((at, dragged)) = ev.release {
        let dragging = state.label_drag.take();
        state.snapped = false;
        if !dragged {
            match (label_at(state, ctx, at), state.chosen) {
                (Some(i), Some(c)) if i == c => start_typing(state, i),
                (Some(i), _) => {
                    state.chosen = Some(i);
                    ctx.haptic(Feel::Tick);
                }
                (None, Some(_)) => state.chosen = None,
                (None, None) => {
                    if place.out.contains(at) && dragging.is_none() {
                        let l = Label {
                            text: String::new(),
                            pos: clamp01(place.back(at)),
                            size: 0.07,
                            rotation: -place.angle,
                            ink: state.last_ink,
                            style: state.last_style,
                            font: state.last_font,
                        };
                        state.marks.labels.push(l);
                        let i = state.marks.labels.len() - 1;
                        state.chosen = Some(i);
                        start_typing(state, i);
                    }
                }
            }
        }
    }
}

fn start_typing(state: &mut State, i: usize) {
    state.typing = Some(i);
    state.typing_frames = 0;
    state.chosen = Some(i);
}

/// Done typing: a blank word goes, the rest stays and is chosen.
fn finish_typing(state: &mut State) {
    let Some(i) = state.typing.take() else { return };
    if let Some(l) = state.marks.labels.get_mut(i) {
        l.text = l.text.trim_end().to_string();
        if l.text.is_empty() {
            state.marks.labels.remove(i);
            state.chosen = None;
            return;
        }
    }
    state.chosen = Some(i);
}

// ------------------------------------------------------------------ crop

/// Crop mode: the whole turned picture, straightened, with the frame over it.
fn crop_view(state: &mut State, ctx: &mut Context, area: Rect, dim: Dim) {
    state.canvas.set(1.0, area.center());
    let look = state.look(Crop::WHOLE);
    let key = look.key(3);
    let real = state.real_path.as_deref();
    let eng = &mut state.engine;
    let img = State::image(ctx, &mut state.frame, key, || State::render_real(eng, real, &look, None, false));
    let frame = fit(area.shrink(22.0), dim.ratio());
    let crop_rect = state.crop.in_rect(frame);

    let mut ev = Events::default();
    let mut drag_active = state.crop_drag.is_some();
    let dark = ctx.theme.dark;
    let caption = state.caption.take();
    region(ctx, "photo crop", area, |ui| {
        ev = read_touch(state, ui, "photo crop touch", area);
        let veil = ground(dark).fade(0.72);
        let mut p = ui.painter();
        p.image(frame, 0.0, img, rust_glass::rect(0.0, 0.0, 1.0, 1.0), Color::WHITE);
        // Outside the frame, dimmed: four rectangles around it.
        let r = crop_rect;
        p.fill(Rect { min: frame.min, max: vec2(frame.max.x, r.min.y) }, 0.0, veil);
        p.fill(Rect { min: vec2(frame.min.x, r.max.y), max: frame.max }, 0.0, veil);
        p.fill(Rect { min: vec2(frame.min.x, r.min.y), max: vec2(r.min.x, r.max.y) }, 0.0, veil);
        p.fill(Rect { min: vec2(r.max.x, r.min.y), max: vec2(frame.max.x, r.max.y) }, 0.0, veil);
        // Thirds, shown while a drag is on.
        let g = state.grid.value.clamp(0.0, 1.0);
        if g > 0.01 {
            let mut grid = Path::new();
            for k in 1..3 {
                let f = k as f32 / 3.0;
                grid.move_to(vec2(r.min.x + r.width() * f, r.min.y))
                    .line_to(vec2(r.min.x + r.width() * f, r.max.y));
                grid.move_to(vec2(r.min.x, r.min.y + r.height() * f))
                    .line_to(vec2(r.max.x, r.min.y + r.height() * f));
            }
            p.stroke_path(&grid, &Stroke::new(1.0), Color::white(0.55 * g));
        }
        p.stroke(r, 0.0, 1.2, Color::white(0.9));
        // Corner arms, half a stroke outside the corner.
        let arm = 22.0_f32.min(r.width().min(r.height()) / 3.0);
        let w = 3.5;
        let (o, e) = (w * 0.5, 0.0);
        let _ = e;
        let mut arms = Path::new();
        let c = [r.min, vec2(r.max.x, r.min.y), r.max, vec2(r.min.x, r.max.y)];
        let dirs = [vec2(1.0, 1.0), vec2(-1.0, 1.0), vec2(-1.0, -1.0), vec2(1.0, -1.0)];
        for (pt, d) in c.iter().zip(dirs) {
            let corner = *pt - d * o;
            arms.move_to(corner + vec2(d.x * arm, 0.0))
                .line_to(corner)
                .line_to(corner + vec2(0.0, d.y * arm));
        }
        // Edge handles with the free shape.
        if state.shape == 0 {
            let half = 13.0_f32.min(r.width().min(r.height()) / 6.0);
            let m = r.center();
            arms.move_to(vec2(m.x - half, r.min.y)).line_to(vec2(m.x + half, r.min.y));
            arms.move_to(vec2(m.x - half, r.max.y)).line_to(vec2(m.x + half, r.max.y));
            arms.move_to(vec2(r.min.x, m.y - half)).line_to(vec2(r.min.x, m.y + half));
            arms.move_to(vec2(r.max.x, m.y - half)).line_to(vec2(r.max.x, m.y + half));
        }
        p.stroke_path(&arms, &Stroke::new(w).cap(LineCap::Round), controls::ink(dark));
        if let Some(text) = &caption {
            name_chip(ui, area, text);
        }
    });

    // The frame follows the finger.
    let mut changed = false;
    if let Some(at) = ev.press {
        let handle = geometry::hit(crop_rect, at, 30.0, 22.0, state.shape == 0);
        state.crop_drag = handle.map(|h| {
            let point = match h {
                Handle::Corner(i) => [
                    crop_rect.min,
                    vec2(crop_rect.max.x, crop_rect.min.y),
                    crop_rect.max,
                    vec2(crop_rect.min.x, crop_rect.max.y),
                ][i],
                Handle::Edge(0) => vec2(crop_rect.min.x, at.y),
                Handle::Edge(1) => vec2(at.x, crop_rect.min.y),
                Handle::Edge(2) => vec2(crop_rect.max.x, at.y),
                Handle::Edge(_) => vec2(at.x, crop_rect.max.y),
                Handle::Move => at,
            };
            let to_box =
                |v: Vec2| vec2((v.x - frame.min.x) / frame.width(), (v.y - frame.min.y) / frame.height());
            CropDrag { handle: h, grab: to_box(point) - to_box(at), last: to_box(at), blocked: false }
        });
    }
    if let (Some(drag), Some(at)) = (&mut state.crop_drag, ctx.input.pointer)
        && state.touch.origin.is_some()
    {
        let to_box =
            |v: Vec2| vec2((v.x - frame.min.x) / frame.width(), (v.y - frame.min.y) / frame.height());
        let here = to_box(at);
        let min = vec2(56.0 / frame.width(), 56.0 / frame.height());
        let angle = state.angle.to_radians();
        let aspect = match state.shape {
            0 => None,
            1 => Some(dim.ratio()),
            n => SHAPES[n].1,
        };
        // The ratio in box fractions.
        let ratio = aspect.map(|a| a * dim.h / dim.w);
        let prev = state.crop;
        let wanted = match drag.handle {
            Handle::Move => {
                let d = here - drag.last;
                // x, then y, so it slides along an edge it meets.
                let a = geometry::constrain(prev, geometry::moved(prev, vec2(d.x, 0.0)), dim, angle);
                geometry::constrain(a, geometry::moved(a, vec2(0.0, d.y)), dim, angle)
            }
            h => {
                let target = here + drag.grab;
                let raw = geometry::dragged(prev, h, target, ratio, min);
                geometry::constrain(prev, raw, dim, angle)
            }
        };
        drag.last = here;
        // The first moment a resize meets the picture's edge is felt.
        if wanted == prev
            && !matches!(drag.handle, Handle::Move)
            && (here + drag.grab - drag_point(prev, drag.handle)).length() > 0.004
        {
            if !drag.blocked {
                ctx.haptic(Feel::Tick);
            }
            drag.blocked = true;
        } else {
            drag.blocked = false;
        }
        if wanted != prev {
            state.crop = wanted;
            state.base_crop = wanted;
            changed = true;
        }
        drag_active = true;
    }
    if ev.release.is_some() {
        state.crop_drag = None;
        drag_active = false;
    }
    let _ = changed;
    let grid_target = if drag_active { 1.0 } else { 0.0 };
    if state.grid.step(grid_target, ctx.tuning(fluid::follow()), ctx.dt) {
        ctx.request_repaint();
    }
}

// ------------------------------------------------------------------ turns

/// A quarter turn clockwise: the picture, the crop and every mark turn with it.
fn rotate_picture(state: &mut State, ctx: &mut Context) {
    let rot = |c: Crop| Crop { x0: 1.0 - c.y1, y0: c.x0, x1: 1.0 - c.y0, y1: c.x1 };
    state.turns = (state.turns + 1) % 4;
    state.crop = rot(state.crop);
    state.base_crop = rot(state.base_crop);
    state.marks.transform(|p| vec2(1.0 - p.y, p.x), std::f32::consts::FRAC_PI_2, false);
    ctx.haptic(Feel::Spin);
}

/// Mirrors left to right: the angle, the crop and the marks go with it.
fn mirror_picture(state: &mut State, ctx: &mut Context) {
    let flip = |c: Crop| Crop { x0: 1.0 - c.x1, y0: c.y0, x1: 1.0 - c.x0, y1: c.y1 };
    state.mirror = !state.mirror;
    state.angle = -state.angle;
    state.crop = flip(state.crop);
    state.base_crop = flip(state.base_crop);
    state.marks.transform(|p| vec2(1.0 - p.x, p.y), 0.0, true);
    ctx.haptic(Feel::Tap);
}

/// The full screen overlay for typing a word.
fn typing_overlay(state: &mut State, ctx: &mut Context, m: &Metrics, strip: Rect) {
    let Some(i) = state.typing else { return };
    if i >= state.marks.labels.len() {
        state.typing = None;
        return;
    }
    let screen = ctx.screen;
    let id = Id::new("photo typing");
    // Over the dim, the dots are read as on a dark ground.
    let was_dark = std::mem::replace(&mut ctx.theme.dark, true);
    let layer = ctx.layer(id, Order::Modal);
    let mut finish = false;
    let (ink, font) = (state.marks.labels[i].ink, state.marks.labels[i].font);
    let first = state.typing_frames == 0;
    state.typing_frames += 1;
    // Slow in: the dim comes up over a few frames.
    let dim = ((state.typing_frames as f32) / 6.0).clamp(0.0, 1.0);
    let mut ui = Ui::new(ctx, layer, id, screen);
    ui.painter().fill(screen, 0.0, Color::rgba(0.0, 0.0, 0.0, 0.64 * dim));
    // A tap on the dim finishes.
    let back = ui.interact(id.with("dim"), screen, Sense::Click);
    if back.clicked {
        finish = true;
    }
    // Done, where the editor's own is.
    let done = Rect::from_min_size(vec2(screen.max.x - m.side - 80.0, m.top), vec2(80.0, 44.0));
    let r = ui.interact(id.with("done"), done, Sense::Click);
    let sink = rust_glass::widgets::press::flat_press(ui.ctx, &r);
    let shown = done.scale_from_center(sink, sink);
    ui.painter().fill(shown, Corner::Capsule, SKY);
    let l = ui.layout_text("Done", &TextStyle::new(17.0).weight(Weight::Semibold));
    ui.painter().text_centered(shown, &l, Color::WHITE, 1.0);
    if r.clicked {
        finish = true;
    }
    // The field, in the middle.
    let w = screen.width() - 56.0;
    let field_rect = Rect::from_center_size(vec2(screen.center().x, screen.center().y - 40.0), vec2(w, 160.0));
    let mut text = std::mem::take(&mut state.marks.labels[i].text);
    ui.in_rect("photo typing field", field_rect, |ui| {
        let f = Field::new(ui.make_id("typing"), &mut text)
            .style(marks::label_style(font, 30.0))
            .ink(INKS[ink % INKS.len()])
            .hint("Type here")
            .hint_ink(Color::white(0.45))
            .caret_color(SKY)
            .newline()
            .width(w)
            .focus(first || state.typing_frames < 4)
            .caret_at_end(true);
        f.show(ui);
    });
    state.marks.labels[i].text = text;
    // The colours, above the keyboard.
    let mut pick = None;
    // Where the strip's dots are, or just over the keyboard.
    let y = strip.center().y.min(ui.ctx.usable_area().max.y - 28.0);
    let row = Rect::from_center_size(vec2(screen.center().x, y), vec2(screen.width(), 40.0));
    ui.in_rect("photo typing inks", row, |ui| {
        ScrollArea::horizontal()
            .id("photo typing inks")
            .height(40.0)
            .hide_bars()
            .fade_sides(16.0, 16.0)
            .show(ui, |ui| {
                ui.spacing = 8.0;
                ui.space(16.0);
                for (k, dot) in INKS.iter().enumerate() {
                    if controls::dot(ui, *dot, k == ink, 40.0, k + 40).clicked() {
                        pick = Some(k);
                    }
                }
                ui.space(16.0);
            });
    });
    if let Some(k) = pick {
        state.marks.labels[i].ink = k;
        state.last_ink = k;
        ctx.haptic(Feel::Tick);
    }
    if finish {
        finish_typing(state);
    }
    // Only while the dim comes up.
    if state.typing_frames < 8 {
        ctx.request_repaint();
    }
    ctx.theme.dark = was_dark;
}
