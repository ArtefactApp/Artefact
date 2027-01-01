//! The scan: the pages just taken, the look of the scan, retake, crop and
//! delete, and Save PDF. On a phone the camera app opens at once when there
//! are no pages (`host::take_photo_file`), and Add page and Retake take a photo
//! again; photos from the gallery come in too. The preview shows each page as
//! the save makes it (the engine's camera clean-up, `artefact_scan_preview`),
//! drawn from the photo in the chosen look until it is ready. The scan in
//! progress is kept in the app's files (the Kotlin app's `ScanSession` text
//! format), so a scan Android closed the app in the middle of, while the
//! camera was in front, carries on. Desktops have no camera: Add page draws a
//! page from a seed, as the mock's pictures are.

#[cfg(test)]
mod captures;
mod live;
mod review;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use rust_glass::prelude::*;

use super::common;
use super::job::{self, Job};
use crate::kit::doc_shell::Swap;
use crate::mock::{Data, DocId, Stamp};
use crate::shell::{Nav, Route};

/// The looks of a scan, applied to every page: label, engine mode, level.
const LOOKS: [&str; 5] = [
    crate::i18n::tk("tools_filter_original"),
    crate::i18n::tk("tools_filter_auto_colour"),
    crate::i18n::tk("tools_filter_grayscale"),
    crate::i18n::tk("tools_filter_whiteboard"),
    crate::i18n::tk("tools_filter_light_text"),
];
const LOOK_MODES: [(&str, i32); 5] = [
    ("original", 0),
    ("colour", 50),
    ("greyscale", 40),
    ("colour", 85),
    ("bw", 60),
];
/// A photo's width over its height.
const RATIO: f32 = 0.74;
/// Where the sheet sits in a photo, as fractions: what the edge detection
/// finds.
const SHEET: [Vec2; 4] = [
    Vec2 { x: 0.09, y: 0.07 },
    Vec2 { x: 0.92, y: 0.09 },
    Vec2 { x: 0.90, y: 0.93 },
    Vec2 { x: 0.07, y: 0.91 },
];
/// The whole photo.
const WHOLE: [Vec2; 4] =
    [Vec2 { x: 0.0, y: 0.0 }, Vec2 { x: 1.0, y: 0.0 }, Vec2 { x: 1.0, y: 1.0 }, Vec2 { x: 0.0, y: 1.0 }];

/// The answers of the camera app and of the photo picker.
const CAMERA: &str = "scan-camera";
const GALLERY: &str = "scan";
/// The scan in progress, in the scan folder.
const SESSION: &str = "session.txt";
/// The first line of the Kotlin app's `ScanSession.encode`.
const HEADER: &str = "pdfcraft-scan 1";
/// How long a look or a page takes to cross-fade, in seconds.
const FADE: f64 = 0.18;

/// Where the scan's photos and its session are kept: `scan/` of the app's files.
pub fn scan_dir(data_dir: Option<&Path>) -> PathBuf {
    data_dir.map_or_else(|| std::env::temp_dir().join("artefact-scan"), |d| d.join("scan"))
}

/// A scan in progress as text (the Kotlin app's `ScanSession`): the camera
/// out (`shot`), the page it retakes, the name and each page's photo with its
/// corners and the corners the edge detection found.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Session {
    pub shot: bool,
    pub retake: Option<usize>,
    pub name: String,
    pub pages: Vec<(PathBuf, [Vec2; 4], Option<[Vec2; 4]>)>,
}

fn quad_text(q: &[Vec2; 4]) -> String {
    q.iter().flat_map(|c| [c.x, c.y]).map(|v| format!("{v}")).collect::<Vec<_>>().join(",")
}

fn quad_of(text: Option<&str>) -> Option<[Vec2; 4]> {
    let v: Vec<f32> = text?.split(',').map(|t| t.trim().parse::<f32>().ok()).collect::<Option<_>>()?;
    (v.len() == 8 && v.iter().all(|x| x.is_finite()))
        .then(|| [vec2(v[0], v[1]), vec2(v[2], v[3]), vec2(v[4], v[5]), vec2(v[6], v[7])])
}

impl Session {
    pub fn encode(&self) -> String {
        let mut out = format!("{HEADER}\n");
        out.push_str(&format!("shot\t{}\n", if self.shot { "camera" } else { "" }));
        out.push_str(&format!("retake\t{}\n", self.retake.map(|r| r.to_string()).unwrap_or_default()));
        out.push_str("image\t0\n");
        out.push_str(&format!("name\t{}\n", self.name.replace(['\n', '\t'], " ")));
        for (path, corners, found) in &self.pages {
            out.push_str(&format!(
                "page\t{}\t{}\t{}\n",
                path.to_string_lossy(),
                quad_text(corners),
                found.as_ref().map(quad_text).unwrap_or_default()
            ));
        }
        out
    }

    /// The session in `text`; `None` when it isn't one. A malformed page is left out.
    pub fn decode(text: &str) -> Option<Session> {
        let mut lines = text.lines();
        if lines.next()? != HEADER {
            return None;
        }
        let mut s = Session::default();
        for line in lines {
            let parts: Vec<&str> = line.split('\t').collect();
            let value = parts.get(1).copied().unwrap_or("");
            match parts[0] {
                "shot" => s.shot = !value.is_empty(),
                "retake" => s.retake = value.parse().ok(),
                "name" => s.name = value.to_string(),
                "page" => {
                    let Some(corners) = quad_of(parts.get(2).copied()) else { continue };
                    if !value.is_empty() {
                        s.pages.push((PathBuf::from(value), corners, quad_of(parts.get(3).copied())));
                    }
                }
                _ => {}
            }
        }
        Some(s)
    }

    fn read(dir: &Path) -> Option<Session> {
        Session::decode(&std::fs::read_to_string(dir.join(SESSION)).ok()?)
    }
}

/// A scan was going on when the app was closed (the camera out, or pages
/// taken): the app opens Scan again to carry on with it.
pub fn waiting(data_dir: &Path) -> bool {
    Session::read(&scan_dir(Some(data_dir))).is_some_and(|s| s.shot || !s.pages.is_empty())
}

/// A photo from the camera or the gallery: the picture with its EXIF turn
/// applied, saved as a JPEG for the engine, and a small copy to show.
struct Photo {
    path: PathBuf,
    w: u32,
    h: u32,
    rgba: Arc<Vec<u8>>,
    /// The small copy in each look, uploaded when first shown.
    looks: [Option<ImageId>; 5],
    /// The small copy as a JPEG, for the engine's preview.
    small: Option<PathBuf>,
}

struct Page {
    id: u32,
    seed: u32,
    /// Top left, top right, bottom right, bottom left, as fractions of the
    /// photo.
    corners: [Vec2; 4],
    /// What the edge detection found (`Auto-detect` shows only then).
    detected: Option<[Vec2; 4]>,
    photo: Option<Photo>,
}

impl Page {
    /// The photo's width over its height.
    fn ratio(&self) -> f32 {
        self.photo.as_ref().map_or(RATIO, |p| p.w as f32 / p.h.max(1) as f32)
    }

    /// Uploads the picture in `look`, once.
    fn ensure(&mut self, ctx: &mut Context, look: usize) {
        let look = look.min(4);
        if let Some(p) = self.photo.as_mut()
            && p.looks[look].is_none()
        {
            let (w, h) = small(p.w, p.h);
            let px = look_pixels(&p.rgba, w, h, look);
            p.looks[look] = Some(ctx.add_image(w, h, px));
        }
    }

    /// The picture to draw in `look`.
    fn image(&self, look: usize) -> Option<ImageId> {
        self.photo.as_ref().and_then(|p| p.looks[look.min(4)])
    }

    /// What the preview of this page in `look` is made from.
    fn key(&self, look: usize) -> String {
        format!("{}|{}|{}", self.id, look, quad_text(&self.corners))
    }
}

/// A photo read on a thread.
struct Loaded {
    /// The page being retaken, if any.
    retake: Option<u32>,
    path: PathBuf,
    w: u32,
    h: u32,
    rgba: Vec<u8>,
    /// From a session: its corners and what was found (no edge detection again).
    kept: Option<([Vec2; 4], Option<[Vec2; 4]>)>,
    /// Its place in the restored session.
    order: usize,
}

/// The longest side of the picture kept to show.
const SHOWN: u32 = 800;
/// The longest side of the picture the PDF is made from.
const KEPT: u32 = 3000;

/// The size of the small copy.
fn small(w: u32, h: u32) -> (u32, u32) {
    let k = (SHOWN as f32 / w.max(h).max(1) as f32).min(1.0);
    (((w as f32 * k).round() as u32).max(1), ((h as f32 * k).round() as u32).max(1))
}

/// Reads a photo, turns it as its EXIF says, keeps a JPEG of it in `dir` for
/// the engine (a photo already there is kept as it is) and a small copy for
/// the screen. `drop`: the photo is a copy of the camera's or the picker's,
/// deleted once read.
fn load(src: &Path, dir: &Path, stamp: u128, n: usize, drop: bool) -> Option<Loaded> {
    let mut decoder = image::ImageReader::open(src).ok()?.with_guessed_format().ok()?.into_decoder().ok()?;
    let turn = image::ImageDecoder::orientation(&mut decoder).unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut img = image::DynamicImage::from_decoder(decoder).ok()?;
    img.apply_orientation(turn);
    let inside = src.parent() == Some(dir);
    let path = if inside {
        src.to_path_buf()
    } else {
        if img.width().max(img.height()) > KEPT {
            img = img.resize(KEPT, KEPT, image::imageops::FilterType::Triangle);
        }
        let _ = std::fs::create_dir_all(dir);
        let path = dir.join(format!("artefact-scan-photo-{stamp}-{n}.jpg"));
        img.to_rgb8().save(&path).ok()?;
        if drop {
            let _ = std::fs::remove_file(src);
        }
        path
    };
    let (w, h) = (img.width(), img.height());
    let (sw, sh) = small(w, h);
    let rgba = img.resize_exact(sw, sh, image::imageops::FilterType::Triangle).to_rgba8().into_raw();
    Some(Loaded { retake: None, path, w, h, rgba, kept: None, order: n })
}

/// The picture as a look shows it: Original as it is, Auto colour with its
/// levels stretched, Grayscale, Whiteboard (paper to white) and Light text
/// (black and white).
fn look_pixels(rgba: &[u8], w: u32, h: u32, look: usize) -> Vec<u8> {
    // The engine's own clean-up (what Save does to the page), same mode and level.
    #[cfg(feature = "engine")]
    {
        let (mode, level) = LOOK_MODES[look.min(4)];
        if let Some(img) = artefact::scan_look(rgba, w, h, mode, level as u8) {
            return img.rgba;
        }
    }
    let _ = (w, h);
    hand_look(rgba, look)
}

/// The looks drawn by hand (no engine, or it refused the picture).
fn hand_look(rgba: &[u8], look: usize) -> Vec<u8> {
    let mut out = rgba.to_vec();
    if look == 0 {
        return out;
    }
    let luma = |p: &[u8]| 0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32;
    let (mut lo, mut hi) = (255.0f32, 0.0f32);
    for p in rgba.chunks_exact(4) {
        let y = luma(p);
        lo = lo.min(y);
        hi = hi.max(y);
    }
    let span = (hi - lo).max(24.0);
    for p in out.chunks_exact_mut(4) {
        let y = luma(p);
        match look {
            1 => {
                for c in &mut p[..3] {
                    *c = (((*c as f32 - lo) / span) * 255.0).clamp(0.0, 255.0) as u8;
                }
            }
            2 => p[..3].fill(y as u8),
            3 => {
                let v = (((y - lo) / span - 0.25) / 0.55 * 255.0).clamp(0.0, 255.0) as u8;
                p[..3].fill(v);
            }
            _ => p[..3].fill(if (y - lo) / span > 0.5 { 255 } else { 0 }),
        }
    }
    out
}

/// What the preview panel shows: the engine's page, or the photo cropped in
/// the look until it is ready.
#[derive(Clone, Copy, PartialEq)]
enum Shown {
    /// The engine's page: the picture and its width over its height.
    Made(ImageId, f32),
    /// The photo in its look, cropped to the corners.
    Photo(ImageId, [Vec2; 4], f32),
}

pub struct State {
    pages: Vec<Page>,
    seeded: bool,
    next_id: u32,
    current: usize,
    look: usize,
    name: String,
    naming: bool,
    name_edit: String,
    /// The page being cropped.
    cropping: Option<usize>,
    /// The corners it had when the crop opened.
    before: [Vec2; 4],
    /// The corner a finger holds.
    held: Option<usize>,
    last: Vec2,
    /// Photos being read by threads.
    loaded: Arc<Mutex<Vec<Loaded>>>,
    reading: usize,
    /// The page a retake is picking a photo for.
    retaking: Option<u32>,
    /// The camera app is out (for the page of `retaking`, or a new one).
    camera_out: bool,
    /// The scan's own camera, when it is up.
    live: Option<live::Live>,
    /// Edge detection running, per page.
    finding: Vec<(u32, crate::backend::Ticket)>,
    /// The engine's previews, by page, look and corners: the picture and its ratio.
    previews: HashMap<String, (ImageId, f32)>,
    /// The preview being made: its key, its file and its ticket.
    making: Option<(String, PathBuf, crate::backend::Ticket)>,
    /// What the panel showed, and what it shows now with when it changed.
    shown_before: Option<Shown>,
    shown_now: Option<Shown>,
    shown_at: f64,
    /// The session as last written.
    kept: String,
    /// The bar's title.
    title: Swap,
    /// Where a sideways swipe on the page began.
    swipe: Option<f32>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            pages: Vec::new(),
            seeded: false,
            next_id: 1,
            current: 0,
            look: 1,
            name: String::new(),
            naming: false,
            name_edit: String::new(),
            cropping: None,
            before: SHEET,
            held: None,
            last: Vec2::ZERO,
            loaded: Arc::default(),
            reading: 0,
            retaking: None,
            camera_out: false,
            live: None,
            finding: Vec::new(),
            previews: HashMap::new(),
            making: None,
            shown_before: None,
            shown_now: None,
            shown_at: 0.0,
            kept: String::new(),
            title: Swap::default(),
            swipe: None,
        }
    }
}

impl State {
    /// The page being cropped.
    #[cfg(test)]
    pub(super) fn cropping(&self) -> Option<usize> {
        self.cropping
    }

    fn add_page(&mut self) {
        let seed = 7 + 11 * self.next_id;
        self.pages.push(Page { id: self.next_id, seed, corners: SHEET, detected: Some(SHEET), photo: None });
        self.next_id += 1;
        self.current = self.pages.len() - 1;
    }

    /// The scan as the session file keeps it (the pages with photos).
    fn session(&self) -> Session {
        let retake = self.retaking.and_then(|id| self.pages.iter().position(|p| p.id == id));
        Session {
            shot: self.camera_out,
            retake: retake.filter(|_| self.camera_out),
            name: self.name.clone(),
            pages: self
                .pages
                .iter()
                .filter_map(|p| p.photo.as_ref().map(|ph| (ph.path.clone(), p.corners, p.detected)))
                .collect(),
        }
    }

    /// Writes the session when it changed; with nothing left, the file goes.
    fn persist(&mut self, dir: &Path) {
        let s = self.session();
        let text = if s.shot || !s.pages.is_empty() { s.encode() } else { String::new() };
        if text == self.kept {
            return;
        }
        let _ = std::fs::create_dir_all(dir);
        if text.is_empty() {
            let _ = std::fs::remove_file(dir.join(SESSION));
        } else {
            let tmp = dir.join(format!("{SESSION}.tmp"));
            if std::fs::write(&tmp, &text).is_ok() {
                let _ = std::fs::rename(&tmp, dir.join(SESSION));
            }
        }
        self.kept = text;
    }

    /// The scan is over (saved or thrown away): its photos, previews and session go,
    /// and the next scan starts afresh.
    fn finish(&mut self, ctx: &mut Context, dir: &Path) {
        for (_, (img, ratio)) in self.previews.drain() {
            if ratio > 0.0 {
                ctx.remove_image(img);
            }
        }
        for page in &self.pages {
            if let Some(p) = &page.photo {
                for img in p.looks.iter().flatten() {
                    ctx.remove_image(*img);
                }
            }
        }
        if let Ok(list) = std::fs::read_dir(dir) {
            for e in list.flatten() {
                let _ = std::fs::remove_file(e.path());
            }
        }
        *self = State::default();
    }

    /// Opens the scan's camera (for the page of `retake`, or new ones). A
    /// desktop has none: `false`.
    fn camera(&mut self, retake: Option<u32>) -> bool {
        if crate::host::ANDROID {
            self.live = Some(live::Live::new(retake));
        }
        crate::host::ANDROID
    }

    /// The camera as a phone shows it, for `--scenario scan-camera`, with
    /// `pages` pages taken.
    pub(super) fn camera_demo(&mut self, ctx: &mut Context, pages: usize) {
        self.seeded = true;
        self.pages.clear();
        self.next_id = 1;
        for _ in 0..pages {
            self.add_page();
        }
        if let Some(mut old) = self.live.replace(live::Live::demo(ctx)) {
            old.close(ctx);
        }
    }

    /// Asks the camera app for a photo (for the page of `retake`, or a new one).
    fn camera_app(&mut self, ctx: &mut Context, retake: Option<u32>) -> bool {
        if crate::host::take_photo_file(ctx, CAMERA) {
            self.camera_out = true;
            self.retaking = retake;
            true
        } else {
            false
        }
    }
}

/// The scan begins: a scan carried on from the session file, else the camera
/// at once (a phone), else two pages drawn from seeds (a desktop).
fn begin(state: &mut State, ctx: &mut Context, dir: &Path) {
    state.seeded = true;
    let now = Stamp::now();
    state.name = format!("Scan {} {}.00", now.date_digits(), now.time().replace(':', "."));
    if let Some(s) = Session::read(dir) {
        if !s.name.trim().is_empty() {
            state.name = s.name.clone();
        }
        state.camera_out = s.shot;
        let pages: Vec<(PathBuf, [Vec2; 4], Option<[Vec2; 4]>)> =
            s.pages.into_iter().filter(|(p, _, _)| p.is_file()).collect();
        if s.shot {
            // The photo the camera brings back replaces this page.
            state.retaking = s.retake.map(|r| r as u32 + 1);
        }
        if !pages.is_empty() || s.shot {
            restore_photos(state, ctx, dir, pages);
            return;
        }
    }
    if !state.camera(None) {
        state.add_page();
        state.add_page();
        state.current = 0;
    }
}

/// Reads a restored session's photos on threads, in their order; their pages
/// keep their ids 1, 2, ... so a retake that was out finds its page.
fn restore_photos(state: &mut State, ctx: &mut Context, dir: &Path, pages: Vec<(PathBuf, [Vec2; 4], Option<[Vec2; 4]>)>) {
    for (n, (path, corners, found)) in pages.into_iter().enumerate() {
        state.reading += 1;
        let (out, wake, dir) = (state.loaded.clone(), ctx.waker(), dir.to_path_buf());
        std::thread::spawn(move || {
            rust_glass::worker_thread();
            let mut l = load(&path, &dir, 0, n, false).unwrap_or(Loaded {
                retake: None,
                path: PathBuf::new(),
                w: 0,
                h: 0,
                rgba: Vec::new(),
                kept: None,
                order: n,
            });
            l.kept = Some((corners, found));
            l.retake = Some(n as u32 + 1);
            out.lock().unwrap_or_else(|e| e.into_inner()).push(l);
            if let Some(w) = wake {
                w.wake();
            }
        });
    }
}

pub fn show(
    state: &mut State,
    job: &mut Option<Job>,
    ctx: &mut Context,
    area: Rect,
    nav: &mut Nav,
    data: &mut Data,
) {
    let dir = scan_dir(data.data_dir.as_deref());
    if !state.seeded {
        begin(state, ctx, &dir);
    }
    // The camera app came back: a photo, or none (with no pages, Scan closes).
    if let Some(files) = crate::host::take_files(CAMERA) {
        state.camera_out = false;
        let retake = state.retaking.take();
        if files.is_empty() {
            if state.pages.is_empty() && state.reading == 0 && job.is_none() {
                state.finish(ctx, &dir);
                nav.back();
                return;
            }
        } else {
            read_photos(state, ctx, &dir, files, retake);
        }
    }
    // The scan camera's picture arrived (or could not be taken).
    if let Some(files) = crate::host::take_files(live::SHOT) {
        let mut retake = None;
        if let Some(cam) = state.live.as_mut() {
            cam.shooting = false;
            retake = cam.retake;
        }
        if files.is_empty() {
            ctx.toast(Some(Icon::Warning), "That photo couldn't be taken");
        } else {
            read_photos(state, ctx, &dir, files, retake);
            // A retake is one picture: back to the review, as the wave passes.
            if retake.is_some()
                && let Some(cam) = state.live.as_mut()
            {
                cam.leaving = true;
            }
        }
    }
    // Photos picked from the gallery arrive.
    if let Some(files) = crate::host::take_files(GALLERY) {
        let retake = state.retaking.take();
        read_photos(state, ctx, &dir, files, retake);
    }
    let mut arrived: Vec<Loaded> = std::mem::take(&mut *state.loaded.lock().unwrap_or_else(|e| e.into_inner()));
    arrived.sort_by_key(|l| (l.kept.is_none(), l.order));
    let doc = common::picked(data).map_or(DocId(1), |d| d.id);
    for l in arrived {
        state.reading = state.reading.saturating_sub(1);
        if l.w == 0 {
            if l.kept.is_none() {
                ctx.toast(Some(Icon::Warning), "That photo couldn't be read");
            }
            continue;
        }
        let photo =
            Photo { path: l.path.clone(), w: l.w, h: l.h, rgba: Arc::new(l.rgba), looks: [None; 5], small: None };
        if let Some((corners, found)) = l.kept {
            // A page of the restored session, in its place.
            let id = l.retake.unwrap_or(state.next_id);
            let at = state.pages.iter().position(|p| p.id > id).unwrap_or(state.pages.len());
            state.pages.insert(at, Page { id, seed: 0, corners, detected: found, photo: Some(photo) });
            state.next_id = state.next_id.max(id + 1);
            continue;
        }
        let id = match l.retake.and_then(|id| state.pages.iter().position(|p| p.id == id)) {
            Some(i) => {
                if let Some(old) = state.pages[i].photo.take() {
                    for img in old.looks.iter().flatten() {
                        ctx.remove_image(*img);
                    }
                    if old.path != photo.path {
                        let _ = std::fs::remove_file(&old.path);
                    }
                }
                state.pages[i].photo = Some(photo);
                state.pages[i].corners = WHOLE;
                state.pages[i].detected = None;
                state.current = i;
                state.pages[i].id
            }
            None => {
                state.pages.push(Page {
                    id: state.next_id,
                    seed: 0,
                    corners: WHOLE,
                    detected: None,
                    photo: Some(photo),
                });
                state.next_id += 1;
                state.current = state.pages.len() - 1;
                state.pages[state.current].id
            }
        };
        let args = serde_json::json!({ "path": l.path.to_string_lossy() });
        let ticket = data.backend.tool(doc, "photo_find_document", &args.to_string());
        state.finding.push((id, ticket));
    }
    let mut waiting = Vec::new();
    for (id, ticket) in std::mem::take(&mut state.finding) {
        match data.backend.take_done(ticket) {
            None => waiting.push((id, ticket)),
            Some(result) => {
                let found = result.ok().and_then(|j| serde_json::from_str::<serde_json::Value>(&j).ok());
                let corners = found.filter(|v| v["found"].as_bool().unwrap_or(false)).and_then(|v| {
                    let c: Vec<f32> = v["corners"].as_array()?.iter().filter_map(|n| n.as_f64()).map(|n| n as f32).collect();
                    (c.len() == 8).then(|| [vec2(c[0], c[1]), vec2(c[2], c[3]), vec2(c[4], c[5]), vec2(c[6], c[7])])
                });
                if let (Some(q), Some(page)) = (corners, state.pages.iter_mut().find(|p| p.id == id)) {
                    page.detected = Some(q);
                    page.corners = q;
                }
            }
        }
    }
    state.finding = waiting;
    if state.reading > 0 || !state.finding.is_empty() {
        ctx.request_repaint();
    }
    state.current = state.current.min(state.pages.len().saturating_sub(1));
    for page in &mut state.pages {
        page.ensure(ctx, state.look);
    }
    preview(state, ctx, data, &dir, doc);
    state.persist(&dir);
    if let Some(cam) = state.live.as_mut() {
        let last = state.pages.last();
        match live::show(cam, ctx, area, data, &dir, doc, last, state.pages.len(), state.look) {
            live::Out::Stay => {}
            live::Out::Gallery => {
                if let Some(id) = cam.retake {
                    // A retake is one picture: from the gallery, then the review.
                    cam.close(ctx);
                    state.live = None;
                    state.retaking = Some(id);
                    crate::host::pick_photos(ctx, GALLERY, false);
                } else {
                    // Pictures picked join the pages; the camera stays up.
                    state.retaking = None;
                    crate::host::pick_photos(ctx, GALLERY, true);
                }
            }
            out => {
                let retake = cam.retake;
                cam.close(ctx);
                state.live = None;
                if out == live::Out::Fallback {
                    state.camera_app(ctx, retake);
                } else if out == live::Out::Close && state.pages.is_empty() && state.reading == 0 {
                    state.finish(ctx, &dir);
                    nav.back();
                }
            }
        }
        return;
    }
    if state.cropping.is_some() {
        review::crop(state, ctx, area);
        return;
    }
    let busy = job.is_some();
    let has = !state.pages.is_empty();
    // Pages ▸ Insert ▸ From a scan: the pages go into that document, no file of their own.
    let into = crate::screens::pages::scan_target();
    let mut ask = Ask::default();
    let out = review::show(state, ctx, area, &mut ask, into.is_none(), busy);
    if out.back {
        // Back throws the scan away, as it does in the app.
        state.finish(ctx, &dir);
        nav.back();
        return;
    }
    if ask.retake {
        let page = &mut state.pages[state.current];
        let id = page.id;
        if page.photo.is_some() || crate::host::ANDROID {
            if !state.camera(Some(id)) {
                // No camera here: pick the photo again.
                state.retaking = Some(id);
                crate::host::pick_photos(ctx, GALLERY, false);
            }
        } else {
            page.seed += 29;
            page.corners = SHEET;
            ctx.toast(Some(Icon::Camera), "Photo retaken");
        }
    }
    if ask.delete && has {
        let page = state.pages.remove(state.current);
        if let Some(p) = page.photo {
            for img in p.looks.iter().flatten() {
                ctx.remove_image(*img);
            }
            // The photo was the scan's own copy (the picture in the gallery stays).
            let _ = std::fs::remove_file(&p.path);
        }
        state.current = state.current.saturating_sub(1);
        ctx.toast(Some(Icon::Trash), "Page deleted");
    }
    if ask.add && !state.camera(None) {
        state.add_page();
        ctx.toast(Some(Icon::Camera), "Page added");
    }
    if ask.gallery {
        state.retaking = None;
        crate::host::pick_photos(ctx, GALLERY, true);
    }
    if ask.crop && has {
        state.before = state.pages[state.current].corners;
        state.cropping = Some(state.current);
    }
    if ask.name {
        state.name_edit = state.name.clone();
        state.naming = true;
    }
    if out.save && !busy {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let _ = std::fs::create_dir_all(&dir);
        let mut paths = Vec::with_capacity(state.pages.len());
        let mut corners = Vec::with_capacity(state.pages.len());
        for (i, page) in state.pages.iter().enumerate() {
            let img_path = dir.join(format!("artefact-scan-{stamp}-{i}.jpg"));
            if let Some(photo) = &page.photo {
                paths.push(photo.path.to_string_lossy().into_owned());
                corners.push(page.corners.iter().flat_map(|c| [c.x as f64, c.y as f64]).collect::<Vec<_>>());
                continue;
            }
            // A page drawn from its seed stands in for a camera shot (a desktop).
            let mut img = image::RgbImage::from_pixel(600, 810, image::Rgb([252, 252, 250]));
            let seed = page.seed;
            for y in 70..730 {
                let row = (y - 70) / 36;
                if (y - 70) % 36 < 8 && row % 5 != 4 {
                    let max_x = if row == 0 { 320 } else { 520 - ((seed + row) % 7 * 18) };
                    for x in 64..max_x.min(536) {
                        let tone = if row == 0 { 42 } else { 118 };
                        img.put_pixel(x, y, image::Rgb([tone, tone, tone + 4]));
                    }
                }
            }
            if img.save(&img_path).is_ok() {
                paths.push(img_path.to_string_lossy().into_owned());
                corners.push(
                    page.corners
                        .iter()
                        .flat_map(|c| [c.x as f64, c.y as f64])
                        .collect::<Vec<_>>(),
                );
            }
        }
        let out_path = if into.is_some() {
            dir.join(format!("artefact-scan-insert-{stamp}.pdf"))
        } else {
            // With the app's other documents (and Downloads), never beside whichever
            // file happened to be picked last: that may be a folder copy the next
            // look through the phone's folders deletes.
            super::deliver::out_path(data, &state.name, "pdf")
        };
        let (mode, level) = LOOK_MODES[state.look.min(4)];
        let args = serde_json::json!({
            "paths": paths,
            "corners": corners,
            "mode": mode,
            "level": level,
            "title": state.name,
            "path": out_path.to_string_lossy(),
        });
        let ticket = data.backend.tool(doc, "artefact_scan_save", &args.to_string());
        // What it says when done comes from `deliver::file`, with the real name and size.
        *job = Some(Job::ticket(ctx, "Saving scan\u{2026}", ticket, Icon::Check, String::new()).with_output(out_path));
    }
    name_panel(ctx, &mut state.naming, &mut state.name_edit, &mut state.name);
    if let Some(done) = job::show(ctx, job, data.backend.as_mut()) {
        let made = done.output.as_deref().filter(|p| p.exists()).map(Path::to_path_buf);
        if let Some(path) = made.clone()
            && into.is_some()
        {
            // Into the document of Pages, which says "Page added" once they are in.
            let keep = dir.with_file_name(format!("scan-insert-{}.pdf", Stamp::now().0));
            let path = std::fs::rename(&path, &keep).map_or(path, |_| keep);
            state.finish(ctx, &dir);
            crate::screens::pages::deliver_scan(path);
            nav.back();
            return;
        }
        if let Some(path) = made
            && let Some(id) = super::deliver::file(ctx, data, &path)
        {
            state.finish(ctx, &dir);
            *state = State::default();
            nav.replace(Route::Viewer(id));
            return;
        }
        if done.ok && data.backend.name() == "mock" {
            // The mock writes no file.
            state.finish(ctx, &dir);
            nav.back();
        } else if done.ok {
            // The engine answered but no file is there: the pages stay, to try again.
            ctx.toast(Some(Icon::Warning), "The scan couldn\u{2019}t be saved. Try again.");
        } else {
            ctx.toast(Some(done.icon), done.message);
        }
    }
}

/// Keeps the engine's preview of the page shown in the look coming: one at a
/// time, from the photo's small copy, cached by page, look and corners.
fn preview(state: &mut State, ctx: &mut Context, data: &mut Data, dir: &Path, doc: DocId) {
    if let Some((key, file, ticket)) = state.making.take() {
        match data.backend.take_done(ticket) {
            None => {
                state.making = Some((key, file, ticket));
                ctx.request_repaint();
            }
            Some(r) => {
                let img = r.ok().and_then(|_| image::open(&file).ok()).map(|i| i.to_rgba8());
                let _ = std::fs::remove_file(&file);
                if let Some(img) = img {
                    if state.previews.len() >= 24 {
                        for (_, (old, ratio)) in state.previews.drain() {
                            if ratio > 0.0 {
                                ctx.remove_image(old);
                            }
                        }
                    }
                    let (w, h) = (img.width(), img.height());
                    let id = ctx.add_image(w, h, img.into_raw());
                    state.previews.insert(key, (id, w as f32 / h.max(1) as f32));
                } else {
                    // Not to be made (no engine): the photo in its look stays.
                    state.previews.insert(key, (ImageId::default(), 0.0));
                }
            }
        }
    }
    if state.making.is_some() || state.cropping.is_some() {
        return;
    }
    let look = state.look;
    let Some(page) = state.pages.get_mut(state.current) else { return };
    let key = page.key(look);
    let Some(photo) = page.photo.as_mut() else { return };
    if state.previews.contains_key(&key) {
        return;
    }
    if photo.small.is_none() {
        let (w, h) = small(photo.w, photo.h);
        let file = dir.join(format!("preview-{}.jpg", page.id));
        let ok = image::RgbaImage::from_raw(w, h, photo.rgba.to_vec())
            .map(|i| image::DynamicImage::ImageRgba8(i).to_rgb8())
            .is_some_and(|rgb| rgb.save(&file).is_ok());
        if !ok {
            state.previews.insert(key, (ImageId::default(), 0.0));
            return;
        }
        photo.small = Some(file);
    }
    let Some(src) = photo.small.clone() else { return };
    let (mode, level) = LOOK_MODES[look.min(4)];
    let out = dir.join(format!("preview-{}-{}.png", page.id, Stamp::now().0 as u64 ^ key.len() as u64));
    let args = serde_json::json!({
        "path": src.to_string_lossy(),
        "out": out.to_string_lossy(),
        "corners": page.corners.iter().flat_map(|c| [c.x as f64, c.y as f64]).collect::<Vec<_>>(),
        "mode": mode,
        "level": level,
    });
    let ticket = data.backend.tool(doc, "artefact_scan_preview", &args.to_string());
    state.making = Some((key, out, ticket));
    ctx.request_repaint();
}

#[derive(Default)]
struct Ask {
    retake: bool,
    delete: bool,
    crop: bool,
    add: bool,
    gallery: bool,
    name: bool,
}

/// Reads the photos that came in on threads; they come back through `loaded`.
fn read_photos(state: &mut State, ctx: &mut Context, dir: &Path, files: Vec<PathBuf>, retake: Option<u32>) {
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    for (n, file) in files.into_iter().enumerate() {
        state.reading += 1;
        // Only the first photo replaces the retaken page; any others are added.
        let retake = if n == 0 { retake } else { None };
        let (out, wake, dir) = (state.loaded.clone(), ctx.waker(), dir.to_path_buf());
        // The camera's photo and the picker's copies are the app's own: deleted once read.
        let drop = file.parent().is_some_and(|p| p.ends_with("camera") || p.ends_with("picked"));
        std::thread::spawn(move || {
            rust_glass::worker_thread();
            if let Some(mut l) = load(&file, &dir, stamp, n, drop) {
                l.retake = retake;
                out.lock().unwrap_or_else(|e| e.into_inner()).push(l);
            } else {
                // Not a picture the app can read: an empty answer keeps the count.
                out.lock().unwrap_or_else(|e| e.into_inner()).push(Loaded {
                    retake: None,
                    path: PathBuf::new(),
                    w: 0,
                    h: 0,
                    rgba: Vec::new(),
                    kept: None,
                    order: n,
                });
            }
            if let Some(w) = wake {
                w.wake();
            }
        });
    }
}

/// "File name": a field and two buttons.
fn name_panel(ctx: &mut Context, open: &mut bool, edit: &mut String, name: &mut String) {
    let mut cancel = false;
    let mut ok = false;
    modal(ctx, Id::new("scan file name"), open, 320.0, |ui| {
        ui.spacing = 12.0;
        let ink = ui.surface.text_color();
        ui.styled_text("File name", TextStyle::new(20.0).weight(Weight::Bold), ink);
        let width = ui.available_width();
        ui.add(TextEdit::new(edit).hint("File name").width(width));
        ui.space(2.0);
        let gap = 10.0;
        let each = (width - gap) / 2.0;
        ui.spacing = gap;
        ui.horizontal(|ui| {
            cancel = ui.add(Button::new("Cancel").width(each)).clicked();
            let ready = !edit.trim().is_empty();
            ok = ui.add_enabled(ready, |ui| ui.add(Button::new("OK").prominent().width(each))).clicked();
        });
    });
    if ok {
        *name = edit.trim().to_string();
    }
    if cancel || ok {
        *open = false;
    }
}

// ------------------------------------------------------------ the pictures

/// The part of a photo that shows when it is cropped to `corners`, fitted
/// into `room`.
fn page_rect(room: Rect, corners: [Vec2; 4], photo_ratio: f32) -> Rect {
    let (x0, x1) =
        (corners.iter().map(|c| c.x).fold(1.0, f32::min), corners.iter().map(|c| c.x).fold(0.0, f32::max));
    let (y0, y1) =
        (corners.iter().map(|c| c.y).fold(1.0, f32::min), corners.iter().map(|c| c.y).fold(0.0, f32::max));
    let ratio = photo_ratio * ((x1 - x0) / (y1 - y0).max(0.05));
    let w = room.width().min(room.height() * ratio);
    Rect::from_center_size(room.center(), vec2(w, w / ratio))
}

/// The page in `rect`: its photo's cropped part, or a drawn sheet.
fn draw_page(p: &mut rust_glass::Painter, rect: Rect, page: &Page, look: usize) {
    if let Some(img) = page.image(look) {
        let c = page.corners;
        let (x0, x1) = (c.iter().map(|c| c.x).fold(1.0, f32::min), c.iter().map(|c| c.x).fold(0.0, f32::max));
        let (y0, y1) = (c.iter().map(|c| c.y).fold(1.0, f32::min), c.iter().map(|c| c.y).fold(0.0, f32::max));
        p.image(rect, 3.0, img, rust_glass::rect(x0, y0, x1, y1), Color::WHITE);
    } else {
        sheet(p, rect, page.seed, look);
    }
}

/// A number from the seed and an index, from 0 to 1.
fn noise(seed: u32, i: u32) -> f32 {
    let mut x = seed.wrapping_mul(0x9E37_79B1) ^ i.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65535.0
}

/// A sheet of paper as the scan shows it in the chosen look: a heading, lines
/// of text, a picture and a table.
fn sheet(p: &mut rust_glass::Painter, rect: Rect, seed: u32, look: usize) {
    let (paper, ink, accent) = match look {
        0 => (Color::hex(0xEEE8D8), Color::hex(0x41392D), Color::hex(0xB0553F)),
        1 => (Color::WHITE, Color::hex(0x171A21), Color::hex(0x2F7BF5)),
        2 => (Color::hex(0xF3F3F3), Color::hex(0x2B2B2B), Color::hex(0x777777)),
        3 => (Color::hex(0xFAFCFF), Color::hex(0x1F3F94), Color::hex(0xD33A2F)),
        _ => (Color::WHITE, Color::BLACK, Color::BLACK),
    };
    let (w, h) = (rect.width(), rect.height());
    let r = (w * 0.02).clamp(1.0, 4.0);
    p.fill(rect, r, paper);
    let x = rect.min.x + w * 0.1;
    let inner = w * 0.8;
    let mut y = rect.min.y + h * 0.07;
    p.fill(
        Rect::from_min_size(vec2(x, y), vec2(inner * (0.45 + 0.2 * noise(seed, 1)), h * 0.04)),
        Corner::Capsule,
        accent,
    );
    y += h * 0.075;
    p.fill(Rect::from_min_size(vec2(x, y), vec2(inner * 0.3, h * 0.018)), Corner::Capsule, ink.fade(0.55));
    y += h * 0.05;
    let line = (h * 0.014).max(1.0);
    let step = h * 0.03;
    // A paragraph.
    for i in 0..7 {
        let k = if i == 6 { 0.45 } else { 0.92 + 0.08 * noise(seed, 10 + i) };
        p.fill(Rect::from_min_size(vec2(x, y), vec2(inner * k, line)), Corner::Capsule, ink.fade(0.62));
        y += step;
    }
    y += step * 0.6;
    // A picture beside a few lines.
    let pic = Rect::from_min_size(vec2(x, y), vec2(inner * 0.42, h * 0.17));
    let tint = if look == 2 || look == 4 { Color::gray(0.55) } else { accent };
    p.gradient(pic, r, tint.lerp(Color::WHITE, 0.35), tint, vec2(0.6, 1.0));
    for i in 0..5 {
        let k = if i == 4 { 0.25 } else { 0.5 };
        p.fill(
            Rect::from_min_size(
                vec2(x + inner * 0.47, y + step * (0.4 + i as f32 * 1.2)),
                vec2(inner * k, line),
            ),
            Corner::Capsule,
            ink.fade(0.55),
        );
    }
    y += h * 0.17 + step;
    // A table.
    for row in 0..4 {
        p.fill(Rect::from_min_size(vec2(x, y), vec2(inner, line * 0.7)), 0.0, ink.fade(0.35));
        y += step * 1.15;
        if row < 3 {
            for c in 0..3 {
                let cx = x + inner * c as f32 / 3.0 + 3.0;
                p.fill(
                    Rect::from_min_size(vec2(cx, y - step * 0.8), vec2(inner * 0.2, line)),
                    Corner::Capsule,
                    ink.fade(0.5),
                );
            }
        }
    }
    // Light falls on an original from one side.
    if look == 0 {
        p.gradient(rect, r, Color::black(0.12), Color::black(0.0), vec2(1.0, 0.2));
    }
}

// ------------------------------------------------------------ the crop

/// Whether four corners, in order, make a convex quadrilateral.
fn convex(q: &[Vec2; 4]) -> bool {
    let mut sign = 0.0f32;
    for i in 0..4 {
        let (a, b, c) = (q[i], q[(i + 1) % 4], q[(i + 2) % 4]);
        let cross = (b.x - a.x) * (c.y - b.y) - (b.y - a.y) * (c.x - b.x);
        if cross.abs() < 1e-6 {
            return false;
        }
        if sign == 0.0 {
            sign = cross.signum();
        } else if cross.signum() != sign {
            return false;
        }
    }
    true
}

/// Where the edge of the quad crosses the height `y`, as the left and the
/// right end of what is inside.
fn span(q: &[Vec2; 4], y: f32) -> Option<(f32, f32)> {
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for i in 0..4 {
        let (a, b) = (q[i], q[(i + 1) % 4]);
        if (a.y <= y && b.y > y) || (b.y <= y && a.y > y) {
            let x = a.x + (y - a.y) / (b.y - a.y) * (b.x - a.x);
            lo = lo.min(x);
            hi = hi.max(x);
        }
    }
    (lo <= hi).then_some((lo, hi))
}
