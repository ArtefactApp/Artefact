//! What the app asks of the platform that the library has no call for: the
//! share sheet, the gallery, the camera and the photo picker; documents handed
//! on (share, open with, Downloads, print) and coming in (open with, shared to
//! the app, the file picker); read aloud's notification; digital ID files.
//!
//! Rust to Java goes through the library's open-link channel, as Quick Preview
//! does: a web address that starts with [`PREFIX`], which `ArtefactActivity`
//! picks up before it reaches a browser. Java to Rust is a pair of JNI calls
//! (registered in `android/src/lib.rs`) that leave frames and picked images in
//! the slots below, which the screens poll.
//!
//! On a desktop the same calls do what a desktop can: copy the text, put the
//! picture in the Pictures folder, and there is no camera.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use rust_glass::context::{HostCommand, Waker};
use rust_glass::prelude::*;

/// Where the activity listens. Never a page a browser opens.
pub const PREFIX: &str = "https://artefact.app/host/";

/// The address is one of the host commands (a scanned code must not be able
/// to send these).
pub fn is_command(url: &str) -> bool {
    url.get(..PREFIX.len()).is_some_and(|head| head.eq_ignore_ascii_case(PREFIX))
}

/// The platform side exists (the activity answers these calls).
pub const ANDROID: bool = cfg!(target_os = "android");

fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn ask(ctx: &mut Context, what: &str, args: &[(&str, &str)]) {
    let mut url = format!("{PREFIX}{what}");
    for (i, (k, v)) in args.iter().enumerate() {
        url.push(if i == 0 { '?' } else { '&' });
        url.push_str(&format!("{k}={}", escape(v)));
    }
    ctx.host_commands.push(HostCommand::OpenUrl(url));
}

/// Writes a Markdown file's text back to the document it was imported from,
/// where Android still allows it (nothing to do on a desktop).
pub fn save_back(ctx: &mut Context, path: &Path) {
    if ANDROID {
        ask(ctx, "save_back", &[("path", &path.to_string_lossy())]);
    }
}

/// Opens the system share sheet with the file at `path` (of type `mime`, such
/// as `image/png`) and `text`. The file must be in `share/` of the app's files folder.
/// On a desktop the text is copied and a toast says so.
pub fn share(ctx: &mut Context, path: &Path, mime: &str, text: &str) {
    if ANDROID {
        ask(ctx, "share", &[("path", &path.to_string_lossy()), ("mime", mime), ("text", text)]);
    } else {
        ctx.copy_text(text.to_string());
        ctx.toast(Some(Icon::Share), "The share sheet opens here. The contact is copied.");
    }
}

/// The system share sheet for several files of type `mime` at once (all in
/// `share/` of the app's files). Java answers `share_many?paths=` (one path
/// per line) `&mime=`. On a desktop their paths are copied.
pub fn share_files(ctx: &mut Context, paths: &[PathBuf], mime: &str) {
    let lines: Vec<String> = paths.iter().map(|p| p.to_string_lossy().into_owned()).collect();
    if ANDROID {
        ask(ctx, "share_many", &[("paths", &lines.join("\n")), ("mime", mime)]);
    } else {
        ctx.copy_text(lines.join("\n"));
        ctx.toast(Some(Icon::Share), "The share sheet opens on a phone. The files\u{2019} paths are copied.");
    }
}

/// Hands a piece of text to the system share sheet. On a desktop it is
/// copied and a toast says so.
pub fn share_text(ctx: &mut Context, text: &str) {
    if ANDROID {
        ask(ctx, "share_text", &[("text", text)]);
    } else {
        ctx.copy_text(text.to_string());
        ctx.toast(Some(Icon::Share), "Text copied to share.");
    }
}

/// Offers the text to the apps that process or translate text
/// (ACTION_PROCESS_TEXT / ACTION_TRANSLATE chooser). On a desktop it is
/// copied and a toast says so.
pub fn translate(ctx: &mut Context, text: &str) {
    if ANDROID {
        ask(ctx, "translate", &[("text", text)]);
    } else {
        ctx.copy_text(text.to_string());
        ctx.toast(Some(Icon::Copy), "Copied. Paste it into a translator.")
    }
}

/// Puts several pictures (in `share/` of the app's files on Android) in the
/// gallery and says so once. On a desktop they go to the Pictures folder.
pub fn save_images(ctx: &mut Context, paths: &[PathBuf]) {
    let mut saved = 0;
    for path in paths {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if ANDROID {
            ask(ctx, "save", &[("path", &path.to_string_lossy()), ("name", &name)]);
            saved += 1;
        } else if pictures_dir().and_then(|dir| save_to(&dir, path, &name)).is_some() {
            saved += 1;
        }
    }
    let place = if ANDROID { "Photos" } else { "Pictures" };
    if saved == 0 {
        ctx.toast(Some(Icon::Warning), "Couldn\u{2019}t save the pictures.");
    } else if saved == 1 {
        ctx.toast(Some(Icon::Check), format!("Saved the picture to {place}"));
    } else {
        ctx.toast(Some(Icon::Check), format!("Saved {saved} pictures to {place}"));
    }
}

/// Puts the picture at `path` (in `share/` of the app's files, as for [`share`]) in the gallery as `name` (Pictures/Artefact on
/// Android, no storage permission needed) and says so. On a desktop it goes
/// to the user's Pictures folder.
pub fn save_image(ctx: &mut Context, path: &Path, name: &str) {
    if ANDROID {
        // Java says so itself when it cannot.
        ask(ctx, "save", &[("path", &path.to_string_lossy()), ("name", name)]);
        ctx.toast(Some(Icon::Check), "Saved to Photos");
    } else {
        match pictures_dir().and_then(|dir| save_to(&dir, path, name)) {
            Some(to) => {
                let shown = to.file_name().map_or(name.to_string(), |n| n.to_string_lossy().into_owned());
                ctx.toast(Some(Icon::Check), &format!("Saved {shown} to Pictures"));
            }
            None => ctx.toast(Some(Icon::Warning), "Couldn\u{2019}t save the picture."),
        }
    }
}

/// The user's Pictures folder on a desktop.
fn pictures_dir() -> Option<PathBuf> {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))?;
    Some(PathBuf::from(home).join("Pictures"))
}

/// Copies `from` into `dir` as `name`, never over a file that is there.
fn save_to(dir: &Path, from: &Path, name: &str) -> Option<PathBuf> {
    std::fs::create_dir_all(dir).ok()?;
    let stem = Path::new(name).file_stem()?.to_string_lossy().into_owned();
    let ext = Path::new(name).extension().map(|e| e.to_string_lossy().into_owned());
    for n in 0..1000 {
        let file = match (&ext, n) {
            (Some(e), 0) => format!("{stem}.{e}"),
            (Some(e), n) => format!("{stem} ({n}).{e}"),
            (None, 0) => stem.clone(),
            (None, n) => format!("{stem} ({n})"),
        };
        let to = dir.join(file);
        if !to.exists() {
            std::fs::copy(from, &to).ok()?;
            return Some(to);
        }
    }
    None
}

// ----- starting up and the launcher's quick actions -----

/// The first frame is on its way to the screen: the activity may take its splash
/// away (it waits a refresh or two for the frame to reach the display).
pub fn first_frame(ctx: &mut Context) {
    if ANDROID {
        ask(ctx, "ready", &[]);
    }
}

/// Where a launcher shortcut tapped while the app runs goes (called by the
/// activity through JNI, with `todo`, `files` or `doc:<id>`; see `launch::Go`).
static GO: Mutex<Vec<String>> = Mutex::new(Vec::new());

pub fn push_go(text: String) {
    GO.lock().unwrap_or_else(|e| e.into_inner()).push(text);
    wake();
}

/// The shortcut taps since the last call, oldest first.
pub fn take_go() -> Vec<String> {
    std::mem::take(&mut *GO.lock().unwrap_or_else(|e| e.into_inner()))
}

/// Android delivers hardware key chords on the activity thread.
#[cfg(target_os = "android")]
mod hardware {
    use super::*;
    use rust_glass::input::{Key, Modifiers};

    #[derive(Default)]
    struct Keyboard {
        enabled: bool,
        find: bool,
        keys: Vec<(Key, Modifiers)>,
    }

    static KEYS: Mutex<Keyboard> = Mutex::new(Keyboard { enabled: false, find: false, keys: Vec::new() });

    pub fn shortcut(character: i32, ctrl: bool, shift: bool, down: bool) -> bool {
        let mut input = KEYS.lock().unwrap_or_else(|e| e.into_inner());
        if !input.enabled {
            return false;
        }
        let key = match char::from_u32(character as u32) {
            Some('\n') if input.find && !ctrl => Key::Enter,
            Some(' ') if !ctrl => Key::Space,
            Some(c) if ctrl && "acfgopswxyz012/=-+".contains(c) => Key::Char(c),
            _ => return false,
        };
        if down && input.keys.len() < 32 {
            input.keys.push((key, Modifiers { ctrl, shift, command: ctrl, alt: false }));
            drop(input);
            wake();
        }
        true
    }

    pub(crate) fn route_keys(enabled: bool, find: bool) {
        let mut input = KEYS.lock().unwrap_or_else(|e| e.into_inner());
        input.enabled = enabled;
        input.find = find;
        if !enabled {
            input.keys.clear();
        }
    }

    pub(crate) fn drain_keys(ctx: &mut Context) {
        ctx.input.keys.append(&mut KEYS.lock().unwrap_or_else(|e| e.into_inner()).keys);
    }
}
#[cfg(target_os = "android")]
pub use hardware::shortcut;
#[cfg(target_os = "android")]
pub(crate) use hardware::{drain_keys, route_keys};

/// Lets [`push_go`] wake the window.
pub fn watch(ctx: &Context) {
    remember_waker(ctx);
}

/// A document the launcher's icon menu can open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecentShortcut {
    pub id: u32,
    pub name: String,
    /// `pdf`, `word`, `sheets`, `slides` or `text`: the icon's colour.
    pub kind: &'static str,
}

/// Puts the documents last opened in the launcher icon's menu, newest first (the
/// activity keeps as many as the launcher has room for).
pub fn publish_recents(ctx: &mut Context, docs: &[RecentShortcut]) {
    if !ANDROID {
        return;
    }
    let mut args: Vec<(String, String)> = Vec::new();
    for (i, d) in docs.iter().enumerate() {
        args.push((format!("id{i}"), d.id.to_string()));
        args.push((format!("name{i}"), d.name.clone()));
        args.push((format!("kind{i}"), d.kind.to_string()));
    }
    let args: Vec<(&str, &str)> = args.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    ask(ctx, "shortcuts", &args);
}

// ----- proving it is the owner (locked notes) -----

/// Asks for the fingerprint, face or phone PIN (the Kotlin app's `AppLock.ask`).
/// Java answers `auth?title=` through the files channel with the tag `auth`:
/// one line `/ok` when the person passed, no lines when they backed out; with
/// no screen lock on the phone it answers `/ok` at once. The answer is read
/// with [`take_auth`]. Desktops have nothing to ask: `false`, and the caller
/// goes ahead.
pub fn authenticate(ctx: &mut Context, title: &str) -> bool {
    if !ANDROID {
        return false;
    }
    remember_waker(ctx);
    ask(ctx, "auth", &[("title", title)]);
    true
}

/// The answer to [`authenticate`], once: passed or not.
pub fn take_auth() -> Option<bool> {
    take("auth").into_iter().next_back().map(|f| !f.is_empty())
}

// ----- the camera and the picker -----

/// A camera frame: greyscale, upright, `w` by `h`, row by row.
pub struct Frame {
    pub w: usize,
    pub h: usize,
    pub luma: Vec<u8>,
}

/// What the photo picker came back with.
pub enum Picked {
    /// RGBA pixels, `w` by `h`.
    Image {
        w: usize,
        h: usize,
        rgba: Vec<u8>,
    },
    Cancelled,
    Failed,
}

static FRAME: Mutex<Option<Frame>> = Mutex::new(None);
static PICKED: Mutex<Option<Picked>> = Mutex::new(None);
static WAKER: Mutex<Option<Waker>> = Mutex::new(None);
/// When the scanner last asked for the camera, in milliseconds since start.
static WATCHED: AtomicU64 = AtomicU64::new(0);
/// The scanner has not asked for the camera for this long: it is off.
const WATCH_MS: u64 = 700;

fn millis() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    // Never 0: that means "never asked".
    START.get_or_init(Instant::now).elapsed().as_millis() as u64 + 1
}

fn wake() {
    if let Some(w) = WAKER.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        w.wake();
    }
}

fn remember_waker(ctx: &Context) {
    *WAKER.lock().unwrap_or_else(|e| e.into_inner()) = ctx.waker();
}

/// Called every frame the scanner is on screen: starts the camera when it is
/// not running (the activity asks for the permission first). The activity
/// stops it by itself when this stops being called.
pub fn camera_watch(ctx: &mut Context) {
    if !ANDROID {
        return;
    }
    let now = millis();
    let before = WATCHED.swap(now, Ordering::Relaxed);
    if before == 0 || now - before > WATCH_MS {
        remember_waker(ctx);
        ask(ctx, "camera", &[]);
    }
}

/// [`camera_watch`] for the scan: colour frames ([`take_color_frame`]) and a
/// shutter ([`camera_shutter`]).
pub fn scan_camera_watch(ctx: &mut Context) {
    if !ANDROID {
        return;
    }
    let now = millis();
    let before = WATCHED.swap(now, Ordering::Relaxed);
    if before == 0 || now - before > WATCH_MS {
        remember_waker(ctx);
        ask(ctx, "camera", &[("scan", "1")]);
    }
}

/// Takes the page: a full picture, which arrives through [`take_files`] with
/// `scan-shot` (no file: it failed).
pub fn camera_shutter(ctx: &mut Context) {
    if ANDROID {
        remember_waker(ctx);
        ask(ctx, "shutter", &[]);
    }
}

/// The scan camera's torch.
pub fn camera_torch(ctx: &mut Context, on: bool) {
    if ANDROID {
        ask(ctx, "torch", &[("on", if on { "1" } else { "0" })]);
    }
}

/// The scan camera's zoom: under 1 is the ultra wide, where the camera has
/// one ([`take_camera_zooms`]). The page is taken at this zoom too.
pub fn camera_zoom(ctx: &mut Context, x: f32) {
    if ANDROID {
        ask(ctx, "zoom", &[("x", &format!("{:.2}", x.max(0.1)))]);
    }
}

/// The zooms the scan camera has, smallest and largest, once each time it
/// starts. The activity sends them down the files channel as one line
/// `/scan-zoom<TAB>min max`.
pub fn take_camera_zooms() -> Option<(f32, f32)> {
    let line = take("scan-zoom").pop()?.into_iter().next()?;
    let mut it = line.1.split_whitespace().filter_map(|v| v.parse::<f32>().ok());
    let (lo, hi) = (it.next()?, it.next()?);
    (lo.is_finite() && hi.is_finite() && lo > 0.0 && hi >= lo).then_some((lo, hi))
}

static COLOR_FRAME: Mutex<Option<(usize, usize, Vec<u8>)>> = Mutex::new(None);
/// Frame buffers to fill again: a frame the screen skipped, and those the
/// GPU upload is done with ([`recycle_color_frame`]). With them the camera's
/// 30 frames a second allocate nothing.
static SPARE_FRAMES: Mutex<Vec<Vec<u8>>> = Mutex::new(Vec::new());

/// A colour frame from the camera (called by the activity through JNI).
pub fn push_color_frame(w: usize, h: usize, rgba: Vec<u8>) -> bool {
    if !camera_wanted() {
        recycle_color_frame(rgba);
        return false;
    }
    let skipped = COLOR_FRAME.lock().unwrap_or_else(|e| e.into_inner()).replace((w, h, rgba));
    if let Some((_, _, old)) = skipped {
        recycle_color_frame(old);
    }
    wake();
    true
}

/// A buffer of a colour frame the app is done with, to be filled again.
pub fn recycle_color_frame(buf: Vec<u8>) {
    if !ANDROID || buf.capacity() == 0 {
        return;
    }
    let mut spare = SPARE_FRAMES.lock().unwrap_or_else(|e| e.into_inner());
    if spare.len() < 3 {
        spare.push(buf);
    }
}

/// A preview frame as the camera hands it over: the YUV 4:2:0 planes, read in
/// place (Android's `Image.Plane` buffers). The chroma planes share a row and
/// a pixel stride (2 where U and V are interleaved).
pub struct YuvPlanes<'a> {
    pub y: &'a [u8],
    pub y_row: usize,
    pub u: &'a [u8],
    pub v: &'a [u8],
    pub c_row: usize,
    pub c_pixel: usize,
    pub w: usize,
    pub h: usize,
}

/// Turns camera planes into upright RGBA in `out`, in one pass: every pixel,
/// or every other one of a frame 1200 or more wide (the size the preview
/// wants is about 640 by 480). `turn` is the quarter turns in degrees the
/// picture needs to stand up. Returns the frame's width and height, or `None`
/// when the planes are shorter than their strides say.
pub fn yuv_to_rgba(p: &YuvPlanes, turn: u32, out: &mut Vec<u8>) -> Option<(usize, usize)> {
    let step = if p.w >= 1200 { 2 } else { 1 };
    let (sw, sh) = (p.w / step, p.h / step);
    if sw == 0 || sh == 0 || p.c_pixel == 0 {
        return None;
    }
    let last_y = (sh - 1) * step * p.y_row + (sw - 1) * step;
    let last_c = ((sh - 1) * step / 2) * p.c_row + ((sw - 1) * step / 2) * p.c_pixel;
    if last_y >= p.y.len() || last_c >= p.u.len() || last_c >= p.v.len() {
        return None;
    }
    let turn = turn % 360;
    let (ow, oh) = if turn % 180 == 0 { (sw, sh) } else { (sh, sw) };
    out.clear();
    out.resize(ow * oh * 4, 255);
    let clamp = |v: i32| v.clamp(0, 255) as u8;
    for row in 0..sh {
        let y_at = row * step * p.y_row;
        let c_at = (row * step / 2) * p.c_row;
        for col in 0..sw {
            let luma = p.y[y_at + col * step] as i32;
            let at = c_at + (col * step / 2) * p.c_pixel;
            let cb = p.u[at] as i32 - 128;
            let cr = p.v[at] as i32 - 128;
            let (x, y) = match turn {
                90 => (sh - 1 - row, col),
                180 => (sw - 1 - col, sh - 1 - row),
                270 => (row, sw - 1 - col),
                _ => (col, row),
            };
            let i = (y * ow + x) * 4;
            out[i] = clamp(luma + ((359 * cr) >> 8));
            out[i + 1] = clamp(luma - ((88 * cb + 183 * cr) >> 8));
            out[i + 2] = clamp(luma + ((454 * cb) >> 8));
        }
    }
    Some((ow, oh))
}

/// A scan preview frame as camera planes (called by the activity through
/// JNI, on the camera's thread): converted into a spare buffer and handed to
/// the screen. `Some(false)`: no longer wanted; `None`: the planes were not
/// what they said.
pub fn push_yuv_frame(p: &YuvPlanes, turn: u32) -> Option<bool> {
    if !camera_wanted() {
        return Some(false);
    }
    let mut buf = SPARE_FRAMES.lock().unwrap_or_else(|e| e.into_inner()).pop().unwrap_or_default();
    match yuv_to_rgba(p, turn, &mut buf) {
        Some((w, h)) => Some(push_color_frame(w, h, buf)),
        None => {
            recycle_color_frame(buf);
            None
        }
    }
}

/// The newest colour frame, once: width, height, RGBA.
pub fn take_color_frame() -> Option<(usize, usize, Vec<u8>)> {
    COLOR_FRAME.lock().unwrap_or_else(|e| e.into_inner()).take()
}

/// Stops the camera at once (the scanner is leaving), without waiting for the
/// watch to run out, and drops the frame that was waiting.
pub fn camera_stop(ctx: &mut Context) {
    if !ANDROID {
        return;
    }
    if WATCHED.swap(0, Ordering::Relaxed) != 0 {
        ask(ctx, "camera_stop", &[]);
    }
    FRAME.lock().unwrap_or_else(|e| e.into_inner()).take();
    COLOR_FRAME.lock().unwrap_or_else(|e| e.into_inner()).take();
    SPARE_FRAMES.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

/// The camera is wanted: the scanner asked for it a moment ago. The activity
/// checks this with every frame it hands over.
pub fn camera_wanted() -> bool {
    let at = WATCHED.load(Ordering::Relaxed);
    at != 0 && millis().saturating_sub(at) <= WATCH_MS * 2
}

/// Opens the system photo picker; the answer arrives through [`take_picked`].
pub fn pick_image(ctx: &mut Context) {
    remember_waker(ctx);
    ask(ctx, "pick", &[]);
}

/// Opens the system camera to take one photo (Add image in Edit PDF); the
/// answer arrives through [`take_picked`], as the picker's does. Desktops have
/// no camera: `false`, and nothing is asked.
pub fn take_photo(ctx: &mut Context) -> bool {
    if !ANDROID {
        return false;
    }
    remember_waker(ctx);
    ask(ctx, "take_photo", &[]);
    true
}

/// The camera app takes one photo for `tag` (Scan's pages): Java writes it to
/// `files/camera/` through the app's FileProvider and answers like the file
/// picker, through [`take_files`] with `tag` (no file: cancelled or refused,
/// with "No app on this phone can do that." when no camera app answers). The
/// tag is kept on disk while the camera is in front, so a photo that comes back
/// after Android closed the app still arrives. Desktops have no camera: `false`.
pub fn take_photo_file(ctx: &mut Context, tag: &str) -> bool {
    if !ANDROID {
        return false;
    }
    remember_waker(ctx);
    ask(ctx, "take_photo", &[("purpose", tag)]);
    true
}

/// The system photo picker for `tag`, one picture or several (`many`): the
/// pictures come back as files through [`take_files`] (copies in
/// `files/picked/`). On a desktop, a file dialog for pictures.
pub fn pick_photos(ctx: &mut Context, tag: &str, many: bool) {
    remember_waker(ctx);
    if ANDROID {
        ask(ctx, "pick_photos", &[("purpose", tag), ("many", if many { "1" } else { "0" })]);
    } else {
        desktop_pick(ctx, tag, extensions(&["image/*"]), many);
    }
}

/// A frame from the camera (called by the activity through JNI). Returns
/// whether the camera is still wanted.
pub fn push_frame(w: usize, h: usize, luma: Vec<u8>) -> bool {
    if !camera_wanted() {
        return false;
    }
    *FRAME.lock().unwrap_or_else(|e| e.into_inner()) = Some(Frame { w, h, luma });
    wake();
    true
}

/// The picker's answer (called by the activity through JNI).
pub fn push_picked(p: Picked) {
    *PICKED.lock().unwrap_or_else(|e| e.into_inner()) = Some(p);
    wake();
}

/// The newest camera frame, once.
pub fn take_frame() -> Option<Frame> {
    FRAME.lock().unwrap_or_else(|e| e.into_inner()).take()
}

/// The picker's answer, once.
pub fn take_picked() -> Option<Picked> {
    PICKED.lock().unwrap_or_else(|e| e.into_inner()).take()
}

// ----- documents going out: share, open with, Downloads, print -----

/// What is done with a document's file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hand {
    /// The share sheet.
    Share,
    /// The apps that open this type (Artefact left out).
    OpenWith,
    /// A copy in Downloads.
    Downloads,
    /// The system's print dialog (PDF; anything else is made a PDF first).
    Print,
    /// A copy where the person chooses: the system's "save to" screen on
    /// Android, a save dialog on a desktop.
    SaveAs,
}

/// The type of a file, by its name's extension.
pub fn mime_of(name: &str) -> &'static str {
    let ext = Path::new(name).extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "pdf" => "application/pdf",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "doc" => "application/msword",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "odt" => "application/vnd.oasis.opendocument.text",
        "rtf" => "application/rtf",
        "ppt" => "application/vnd.ms-powerpoint",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "xls" => "application/vnd.ms-excel",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "ods" => "application/vnd.oasis.opendocument.spreadsheet",
        "csv" => "text/csv",
        "md" | "markdown" => "text/markdown",
        "txt" => "text/plain",
        "p12" | "pfx" => "application/x-pkcs12",
        "m4a" | "aac" => "audio/mp4",
        "wav" => "audio/wav",
        "mp3" => "audio/mpeg",
        "ogg" | "opus" => "audio/ogg",
        "flac" => "audio/flac",
        _ => "application/octet-stream",
    }
}

/// A copy of `src` in `share/` of the app's files as `name` (what the
/// platform may hand to other apps). The folder only holds the latest few.
fn stage(data_dir: &Path, src: &Path, name: &str) -> Option<PathBuf> {
    let dir = data_dir.join("share");
    std::fs::create_dir_all(&dir).ok()?;
    let clean: String = name.chars().map(|c| if "\\/:*?\"<>|".contains(c) || c.is_control() { ' ' } else { c }).collect();
    let clean = clean.trim().trim_start_matches('.');
    let to = dir.join(if clean.is_empty() { "Document" } else { clean });
    if to != src {
        // A link is instant (the app's files are on one file system), so a large
        // document never holds the frame while it is copied; a copy where a link
        // can't be made.
        let _ = std::fs::remove_file(&to);
        if std::fs::hard_link(src, &to).is_err() {
            std::fs::copy(src, &to).ok()?;
        }
    }
    Some(to)
}

/// The user's Downloads folder on a desktop.
pub(crate) fn downloads_dir() -> Option<PathBuf> {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))?;
    Some(PathBuf::from(home).join("Downloads"))
}

/// [`hand_file`]'s Downloads without its toast, for a caller that says it
/// its own way: the name the file was saved under, `None` when it wasn't.
pub fn save_download(ctx: &mut Context, data_dir: Option<&Path>, src: &Path, name: &str) -> Option<String> {
    if ANDROID {
        let staged = stage(data_dir?, src, name)?;
        let path = staged.to_string_lossy().into_owned();
        ask(ctx, "download", &[("path", &path), ("name", name), ("mime", mime_of(name))]);
        return Some(name.to_string());
    }
    let to = downloads_dir().and_then(|dir| save_to(&dir, src, name))?;
    Some(to.file_name().map_or(name.to_string(), |n| n.to_string_lossy().into_owned()))
}

/// Several files to the share sheet at once, each copied into `share/` first.
pub fn share_copies(ctx: &mut Context, data_dir: Option<&Path>, files: &[PathBuf], mime: &str) {
    if ANDROID {
        let staged: Vec<PathBuf> = data_dir
            .map(|d| {
                files
                    .iter()
                    .filter_map(|f| stage(d, f, &f.file_name()?.to_string_lossy()))
                    .collect()
            })
            .unwrap_or_default();
        if staged.is_empty() {
            ctx.toast(Some(Icon::Warning), "The files couldn\u{2019}t be read.");
        } else {
            share_files(ctx, &staged, mime);
        }
    } else {
        share_files(ctx, files, mime);
    }
}

/// Hands the file at `src`, named `name`, on. `data_dir` is the app's files
/// (`data.data_dir`); on Android the file goes out through `share/` in it.
pub fn hand_file(ctx: &mut Context, data_dir: Option<&Path>, src: &Path, name: &str, how: Hand) {
    if ANDROID {
        let Some(staged) = data_dir.and_then(|d| stage(d, src, name)) else {
            ctx.toast(Some(Icon::Warning), "The file couldn\u{2019}t be read.");
            return;
        };
        let path = staged.to_string_lossy().into_owned();
        let mime = mime_of(name);
        match how {
            Hand::Share => ask(ctx, "share", &[("path", &path), ("mime", mime), ("text", "")]),
            Hand::OpenWith => ask(ctx, "with", &[("path", &path), ("mime", mime)]),
            Hand::Downloads => {
                // Java says so itself when it cannot.
                ask(ctx, "download", &[("path", &path), ("name", name), ("mime", mime)]);
                ctx.toast(Some(Icon::Download), &format!("Saved {name} to Downloads"));
            }
            Hand::Print => ask(ctx, "print", &[("path", &path), ("name", name)]),
            Hand::SaveAs => ask(ctx, "save_as", &[("path", &path), ("name", name), ("mime", mime)]),
        }
        return;
    }
    match how {
        Hand::Downloads => match downloads_dir().and_then(|dir| save_to(&dir, src, name)) {
            Some(to) => {
                let shown = to.file_name().map_or(name.to_string(), |n| n.to_string_lossy().into_owned());
                ctx.toast(Some(Icon::Download), &format!("Saved {shown} to Downloads"));
            }
            None => ctx.toast(Some(Icon::Warning), "Couldn\u{2019}t save to Downloads."),
        },
        Hand::OpenWith | Hand::Print => {
            // The system's own app for the file (which prints it from there).
            let url = format!("file:///{}", src.to_string_lossy().replace('\\', "/").trim_start_matches('/'));
            ctx.host_commands.push(HostCommand::OpenUrl(url));
        }
        Hand::Share => {
            ctx.copy_text(src.to_string_lossy().into_owned());
            ctx.toast(Some(Icon::Share), "The share sheet opens on a phone. The file\u{2019}s path is copied.");
        }
        Hand::SaveAs => desktop_save_as(ctx, src, name),
    }
}

/// A desktop's Save as: the system's save dialog, then the copy, off the
/// drawing thread. The new file comes back through `take_files("saved-as")`
/// (see [`poll_docs`]), to be listed and offered with "Open".
#[cfg(not(target_os = "android"))]
fn desktop_save_as(ctx: &mut Context, src: &Path, name: &str) {
    let waker = ctx.waker();
    let (src, name) = (src.to_path_buf(), name.to_string());
    std::thread::spawn(move || {
        rust_glass::worker_thread();
        let mut dialog = rfd::FileDialog::new().set_file_name(&name);
        if let Some(ext) = Path::new(&name).extension().and_then(|e| e.to_str()) {
            dialog = dialog.add_filter(ext.to_ascii_uppercase(), &[ext]);
        }
        if let Some(home) = downloads_dir().and_then(|d| d.parent().map(Path::to_path_buf)) {
            dialog = dialog.set_directory(home.join("Documents"));
        }
        let line = match dialog.save_file() {
            // The same file chosen again: nothing to copy.
            Some(to) if to == src => format!("{}\n", to.display()),
            Some(to) => match std::fs::copy(&src, &to) {
                Ok(_) => format!("{}\n", to.display()),
                Err(e) => {
                    log::warn!("save as: {e}");
                    "!\n".to_string()
                }
            },
            None => String::new(),
        };
        // `!` (not a path) stands for a copy that failed.
        SAVED_AS_FAILED.store(line == "!\n", Ordering::Relaxed);
        push_files("saved-as", if line == "!\n" { "" } else { &line });
        if let Some(w) = waker {
            w.wake();
        }
    });
}

#[cfg(target_os = "android")]
fn desktop_save_as(_ctx: &mut Context, _src: &Path, _name: &str) {}

/// The last desktop Save as could not write its copy.
static SAVED_AS_FAILED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A hand-off that waits for its file to be written: (ticket, the file, the
/// name it goes out under, how).
static WAITING: Mutex<Vec<(u64, PathBuf, String, Hand)>> = Mutex::new(Vec::new());

/// Where copies made to go out are written: `share/` of the app's files.
fn share_dir(data: &crate::mock::Data) -> PathBuf {
    let dir = data.data_dir.clone().unwrap_or_else(std::env::temp_dir).join("share");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Hands document `id` on. What goes out is what the person sees: an open
/// document with changes not yet saved is written to a copy first (its own
/// file stays as it is), and for Print a document that is not a PDF is made
/// a PDF first. Those go out when written, see [`poll_docs`].
pub fn hand_doc(ctx: &mut Context, data: &mut crate::mock::Data, id: crate::mock::DocId, how: Hand) {
    let Some(d) = data.doc(id).cloned() else { return };
    let Some(src) = data.backend.path(id) else {
        // The mock's documents have no file.
        let what = match how {
            Hand::Share => "The share sheet opens on a phone",
            Hand::OpenWith => "Other apps open it on a phone",
            Hand::Downloads => "Saved a copy to Downloads",
            Hand::Print => "The print dialog opens on a phone",
            Hand::SaveAs => "Save as opens on a phone",
        };
        ctx.toast(Some(Icon::Info), what);
        return;
    };
    let dirty = data.backend.open_dirty().contains(&id);
    if how == Hand::Print && d.kind != crate::mock::DocKind::Pdf {
        let name = format!("{}.pdf", d.title());
        let out = share_dir(data).join(format!("print-{}.pdf", id.0));
        let ticket = data.backend.export(id, "pdf", &out);
        WAITING.lock().unwrap_or_else(|e| e.into_inner()).push((ticket.0, out, name, how));
        ctx.toast(Some(Icon::Info), "Getting it ready to print\u{2026}");
        return;
    }
    if dirty {
        let out = share_dir(data).join(format!("edited-{}-{}", id.0, d.name));
        let ticket = data.backend.save_as(id, &out);
        WAITING.lock().unwrap_or_else(|e| e.into_inner()).push((ticket.0, out, d.name.clone(), how));
        ctx.request_repaint();
        return;
    }
    hand_file(ctx, data.data_dir.as_deref(), &src, &d.name, how);
}

/// Shares several documents at once. Android answers the `share_many`
/// command (`paths` one per line, files staged in `share/`, and one `mime`);
/// one document goes through [`hand_doc`].
pub fn share_docs(ctx: &mut Context, data: &mut crate::mock::Data, ids: &[crate::mock::DocId]) {
    if let [one] = ids {
        hand_doc(ctx, data, *one, Hand::Share);
        return;
    }
    let mut paths = Vec::new();
    let mut mimes = Vec::new();
    for id in ids {
        let (Some(d), Some(src)) = (data.doc(*id).cloned(), data.backend.path(*id)) else { continue };
        if ANDROID {
            if let Some(staged) = data.data_dir.as_deref().and_then(|dir| stage(dir, &src, &d.name)) {
                paths.push(staged.to_string_lossy().into_owned());
                mimes.push(mime_of(&d.name).to_string());
            }
        } else {
            paths.push(src.to_string_lossy().into_owned());
        }
    }
    if paths.is_empty() {
        ctx.toast(Some(Icon::Info), "The share sheet opens here");
    } else if ANDROID {
        // Java's `share_many` takes one type for them all: theirs when they agree.
        let mime = if mimes.iter().all(|m| *m == mimes[0]) { mimes[0].as_str() } else { "*/*" };
        ask(ctx, "share_many", &[("paths", &paths.join("\n")), ("mime", mime)]);
    } else {
        ctx.copy_text(paths.join("\n"));
        ctx.toast(Some(Icon::Share), "The share sheet opens on a phone. The files\u{2019} paths are copied.");
    }
}

/// Opens document `id` in a window of its own beside this one (split screen,
/// a tablet's desktop). Android answers the `window` command: `WindowActivity`,
/// the app in a process of its own, in a new document task launched adjacent,
/// opens the file itself (one of the app's own files; others are refused). A
/// desktop has no such window and says so.
pub fn open_window(ctx: &mut Context, data: &mut crate::mock::Data, id: crate::mock::DocId) {
    let Some(d) = data.doc(id).cloned() else { return };
    let Some(src) = data.backend.path(id) else {
        ctx.toast(Some(Icon::Window), "Opens in a new window on a phone or tablet");
        return;
    };
    if ANDROID {
        // The file itself (not a copy): what is changed in the window is saved to it.
        ask(ctx, "window", &[("path", &src.to_string_lossy()), ("name", &d.name)]);
    } else {
        ctx.toast(Some(Icon::Window), "Opens in a new window on a phone or tablet");
    }
}

/// The Kotlin app's documents, once at the first start of the update: ties
/// its working copies to the documents they were lent from (so saves go back),
/// and copies in again those lent with no copy left. Those come back through
/// `take_files("kotlin-recent")`. Nothing to do on a desktop.
pub fn kotlin_import(ctx: &mut Context, ties: &[(PathBuf, String)], fetch: &[String]) {
    if !ANDROID || (ties.is_empty() && fetch.is_empty()) {
        return;
    }
    remember_waker(ctx);
    let pairs: Vec<String> = ties.iter().map(|(p, u)| format!("{}\t{u}", p.display())).collect();
    ask(ctx, "kotlin_import", &[("pairs", &pairs.join("\n")), ("uris", &fetch.join("\n"))]);
}

// ----- documents coming in: open with, shared to the app, the file picker -----

/// What came in, by the picker's tag: `open` (documents to open), `id` (a
/// digital ID file) or a caller's own tag ([`pick_files`]).
static INCOMING: Mutex<Vec<(String, Vec<(PathBuf, String)>)>> = Mutex::new(Vec::new());

/// Files that came in (called by the activity through JNI): `purpose` is the
/// picker's tag, `lines` one `path<TAB>name` per line (none: cancelled).
pub fn push_files(purpose: &str, lines: &str) {
    let files = lines
        .lines()
        .filter_map(|l| {
            let (path, name) = l.split_once('\t').unwrap_or((l, ""));
            let path = PathBuf::from(path.trim());
            if !path.is_absolute() {
                return None;
            }
            let name = if name.trim().is_empty() {
                path.file_name().map_or("Document".into(), |n| n.to_string_lossy().into_owned())
            } else {
                name.trim().to_string()
            };
            Some((path, name))
        })
        .collect();
    let tag = if purpose.is_empty() { "open" } else { purpose };
    INCOMING.lock().unwrap_or_else(|e| e.into_inner()).push((tag.to_string(), files));
    wake();
}

fn take(tag: &str) -> Vec<Vec<(PathBuf, String)>> {
    let mut all = INCOMING.lock().unwrap_or_else(|e| e.into_inner());
    let mut out = Vec::new();
    all.retain(|(p, f)| {
        if p == tag {
            out.push(f.clone());
            false
        } else {
            true
        }
    });
    out
}

/// The extensions a desktop file dialog offers for MIME `types`.
fn extensions(types: &[&str]) -> Vec<&'static str> {
    let mut out = Vec::new();
    for t in types {
        let e: &[&'static str] = match *t {
            "application/pdf" => &["pdf"],
            "text/csv" | "text/comma-separated-values" => &["csv"],
            "text/plain" => &["txt"],
            "text/markdown" => &["md"],
            "audio/*" => &["mp3", "wav", "m4a", "ogg", "flac", "aac"],
            "image/png" => &["png"],
            "image/jpeg" => &["jpg", "jpeg"],
            "image/*" => &["png", "jpg", "jpeg", "webp"],
            "application/x-pkcs12" | "application/pkcs12" => &["p12", "pfx"],
            t if t.contains("wordprocessingml") || t == "application/msword" => &["docx", "doc"],
            t if t.contains("presentationml") || t == "application/vnd.ms-powerpoint" => &["pptx", "ppt"],
            t if t.contains("spreadsheetml") || t == "application/vnd.ms-excel" => &["xlsx", "xls"],
            _ => &[],
        };
        out.extend_from_slice(e);
    }
    out
}

pub(crate) const DOC_TYPES: &[&str] = &[
    "application/pdf",
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    "application/vnd.openxmlformats-officedocument.presentationml.presentation",
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
    "text/csv",
    "text/plain",
    "text/markdown",
    "image/png",
    "image/jpeg",
];

/// The system file picker. `tag` names the answer ([`take_files`]); `types`
/// are MIME types (`text/csv`, `application/pdf`, `audio/*`, ...; empty: any file);
/// `many` lets several be picked. On Android the files are copies in
/// `files/picked/` (the tags `open` and `id` are the documents' and the
/// digital IDs' own).
pub fn pick_files(ctx: &mut Context, tag: &str, types: &[&str], many: bool) {
    remember_waker(ctx);
    if ANDROID {
        let joined = if types.is_empty() { "*/*".to_string() } else { types.join(",") };
        ask(ctx, "pick_file", &[("purpose", tag), ("types", &joined)]);
    } else {
        desktop_pick(ctx, tag, extensions(types), many);
    }
}

/// What the picker of `tag` came back with, once: `Some(vec![])` when it was
/// cancelled, `None` while it has not answered.
pub fn take_files(tag: &str) -> Option<Vec<PathBuf>> {
    take(tag).pop().map(|f| f.into_iter().map(|(p, _)| p).collect())
}

/// The folder picker. The folder's documents come back through
/// [`take_folder_files`] (Android copies them in; a desktop lists them where
/// they are).
pub fn pick_folder(ctx: &mut Context) {
    remember_waker(ctx);
    if ANDROID {
        ask(ctx, "pick_folder", &[]);
    } else {
        desktop_folder(ctx);
    }
}

/// Looks through the added folders again.
pub fn scan_folders(ctx: &mut Context) {
    remember_waker(ctx);
    if ANDROID {
        ask(ctx, "scan_folders", &[]);
    } else {
        desktop_scan();
    }
}

/// Stops listing the folder `name`.
pub fn remove_folder(ctx: &mut Context, name: &str) {
    remember_waker(ctx);
    if ANDROID {
        ask(ctx, "remove_folder", &[("name", name)]);
    } else {
        #[cfg(not(target_os = "android"))]
        crate::desktop_folders::remove(name);
        desktop_scan();
    }
}

/// A folder dropped on the window joins the list.
pub fn add_dropped_folder(path: &Path) {
    #[cfg(not(target_os = "android"))]
    {
        crate::desktop_folders::add(path);
        desktop_scan();
    }
    #[cfg(target_os = "android")]
    let _ = path;
}

/// Walking folders takes a moment: off the drawing thread.
fn desktop_scan() {
    #[cfg(not(target_os = "android"))]
    std::thread::spawn(|| {
        push_files("device-folders", &crate::desktop_folders::scan());
        wake();
    });
}

#[cfg(not(target_os = "android"))]
fn desktop_folder(ctx: &mut Context) {
    let waker = ctx.waker();
    std::thread::spawn(move || {
        rust_glass::worker_thread();
        let Some(folder) = rfd::FileDialog::new().pick_folder() else { return };
        crate::desktop_folders::add(&folder);
        push_files("device-folders", &crate::desktop_folders::scan());
        if let Some(w) = waker {
            w.wake();
        }
    });
}

#[cfg(target_os = "android")]
fn desktop_folder(_ctx: &mut Context) {}

/// What the added folders hold now, once after each look: (file, folder).
pub fn take_folder_files() -> Option<Vec<(PathBuf, String)>> {
    take("device-folders").pop()
}

/// The system file picker for documents to open (several at once). They are
/// copied into the app's documents and the first one opens.
pub fn pick_documents(ctx: &mut Context) {
    pick_files(ctx, "open", DOC_TYPES, true);
}

/// The system file picker for a digital ID file; the answer comes through
/// [`take_digital_id`].
pub fn pick_digital_id(ctx: &mut Context) {
    pick_files(ctx, "id", &["application/x-pkcs12", "application/pkcs12", "application/octet-stream"], false);
}

#[cfg(not(target_os = "android"))]
fn desktop_pick(ctx: &mut Context, tag: &str, exts: Vec<&'static str>, many: bool) {
    let waker = ctx.waker();
    let tag = tag.to_string();
    std::thread::spawn(move || {
        rust_glass::worker_thread();
        let mut dialog = rfd::FileDialog::new();
        if !exts.is_empty() {
            dialog = dialog.add_filter("Files", &exts);
        }
        let files: Vec<PathBuf> =
            if many { dialog.pick_files().unwrap_or_default() } else { dialog.pick_file().into_iter().collect() };
        let lines: String = files.iter().map(|p| format!("{}\n", p.to_string_lossy())).collect();
        push_files(&tag, &lines);
        if let Some(w) = waker {
            w.wake();
        }
    });
}

#[cfg(target_os = "android")]
fn desktop_pick(_ctx: &mut Context, _tag: &str, _exts: Vec<&'static str>, _many: bool) {}

/// The digital ID file the picker came back with, once: `Some(None)` when it
/// was cancelled. On Android it is already a copy in `files/ids/`.
pub fn take_digital_id() -> Option<Option<PathBuf>> {
    take_files("id").map(|f| f.into_iter().next())
}

/// Documents that came in since the last call: `(path, name)`, oldest first.
pub fn take_opened() -> Vec<(PathBuf, String)> {
    take("open").into_iter().flatten().collect()
}

// ----- the QR scanner's torch and zoom -----

/// The scanner's torch on or off (when the camera has one).
pub fn torch(ctx: &mut Context, on: bool) {
    if ANDROID {
        ask(ctx, "torch", &[("on", if on { "1" } else { "0" })]);
    }
}

/// The scanner's zoom, 1.0 (none) up to what the camera allows.
pub fn zoom(ctx: &mut Context, x: f32) {
    if ANDROID {
        ask(ctx, "zoom", &[("x", &format!("{:.2}", x.max(1.0)))]);
    }
}

/// Every frame: hand-offs whose file is written, and a desktop's Save as
/// that finished. (Documents that came in are opened by the app, which keeps
/// the library: `ArtefactApp::take_in`.)
pub fn poll_docs(ctx: &mut Context, data: &mut crate::mock::Data) {
    crate::screens::tool_screens::poll_delivered(ctx, data);
    let waiting: Vec<(u64, PathBuf, String, Hand)> =
        std::mem::take(&mut *WAITING.lock().unwrap_or_else(|e| e.into_inner()));
    let mut left = Vec::new();
    for (ticket, out, name, how) in waiting {
        match data.backend.take_done(crate::backend::Ticket(ticket)) {
            None => left.push((ticket, out, name, how)),
            Some(Ok(_)) if out.is_file() => hand_file(ctx, data.data_dir.as_deref(), &out, &name, how),
            Some(r) => {
                if let Err(e) = r {
                    log::warn!("hand off: {e}");
                }
                let what = if how == Hand::Print {
                    "Couldn\u{2019}t make a PDF to print."
                } else {
                    "Couldn\u{2019}t write a copy with the changes."
                };
                ctx.toast(Some(Icon::Warning), what);
            }
        }
    }
    if !left.is_empty() {
        WAITING.lock().unwrap_or_else(|e| e.into_inner()).extend(left);
        ctx.request_repaint();
    }
    if let Some(files) = take_files("saved-as") {
        match files.first() {
            Some(path) => {
                let name = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                let folder = path
                    .parent()
                    .and_then(|p| p.file_name())
                    .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                let line = if folder.is_empty() { format!("Saved as {name}") } else { format!("Saved as {name} in {folder}") };
                match data.adopt_file(path, true) {
                    Some(id) => crate::screens::tool_screens::offer_open(ctx, id, line),
                    None => ctx.toast(Some(Icon::Check), line),
                }
            }
            None if SAVED_AS_FAILED.swap(false, Ordering::Relaxed) => {
                ctx.toast(Some(Icon::Warning), "Couldn\u{2019}t save the file there.")
            }
            None => {}
        }
    }
}

// ----- the window: full screen and the screen kept on -----

/// What was last asked: 0 not yet, 1 off, 2 on.
static IMMERSIVE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
static AWAKE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
/// Asked for during this frame.
static WANT_IMMERSIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static WANT_AWAKE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Full screen with the status and navigation bars hidden (a swipe at the edge
/// shows them for a moment), as Present does in the Kotlin app. Call it every
/// frame it is wanted (Present's `show`); the bars come back the first frame
/// nobody asks.
pub fn set_immersive(on: bool) {
    if on {
        WANT_IMMERSIVE.store(true, Ordering::Relaxed);
    }
}

/// Keeps the screen from dimming and locking (Present, Reading Mode, read
/// aloud). Call it every frame it is wanted, like [`set_immersive`].
pub fn keep_screen_on(on: bool) {
    if on {
        WANT_AWAKE.store(true, Ordering::Relaxed);
    }
}

static STATUS: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
static WANT_NO_STATUS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Hides only the status bar, as documents do (`status_bar?hidden=0|1`). Call
/// it every frame it is wanted, like [`set_immersive`].
pub fn hide_status_bar(on: bool) {
    if on {
        WANT_NO_STATUS.store(true, Ordering::Relaxed);
    }
}

/// The brightness wanted this frame, in thousandths (0: the system's), and the
/// last one asked for.
static WANT_BRIGHT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static BRIGHT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Holds the window's brightness at `level` (0.05 to 1) while the viewer
/// shows. Call it every frame it is wanted, like [`set_immersive`]; the
/// system's brightness comes back the first frame nobody asks.
pub fn set_brightness(level: f32) {
    WANT_BRIGHT.store((level.clamp(0.05, 1.0) * 1000.0) as u32, Ordering::Relaxed);
}

/// The card whose sides are kept from the Back gesture this frame, in window
/// pixels (left, top, right, bottom), and the last one asked for.
static WANT_SIDES: Mutex<Option<[i32; 4]>> = Mutex::new(None);
static SIDES: Mutex<Option<[i32; 4]>> = Mutex::new(None);

/// Keeps Android's Back swipe off the left and right edge of `card`, which
/// sit where that swipe begins. Call it every frame it is wanted, like
/// [`set_immersive`].
pub fn keep_back_off(ctx: &Context, card: Rect) {
    let px = |v: f32| (v * ctx.pixels_per_point).round() as i32;
    let sides = [card.min.x, card.min.y, card.max.x, card.max.y].map(px);
    *WANT_SIDES.lock().unwrap_or_else(|e| e.into_inner()) = Some(sides);
}

/// Puts this frame's wishes on the window (the app calls it once a frame,
/// after the screens). The platform is asked only when something changes.
pub fn apply_window(ctx: &mut Context) {
    let flag = |b: bool| if b { 2 } else { 1 };
    let im = WANT_IMMERSIVE.swap(false, Ordering::Relaxed);
    let aw = WANT_AWAKE.swap(false, Ordering::Relaxed);
    let br = WANT_BRIGHT.swap(0, Ordering::Relaxed);
    let st = WANT_NO_STATUS.swap(false, Ordering::Relaxed);
    let sides = WANT_SIDES.lock().unwrap_or_else(|e| e.into_inner()).take();
    if !ANDROID {
        return;
    }
    if IMMERSIVE.swap(flag(im), Ordering::Relaxed) != flag(im) {
        ask(ctx, "immersive", &[("on", if im { "1" } else { "0" })]);
    }
    if AWAKE.swap(flag(aw), Ordering::Relaxed) != flag(aw) {
        ask(ctx, "awake", &[("on", if aw { "1" } else { "0" })]);
    }
    if STATUS.swap(flag(st), Ordering::Relaxed) != flag(st) {
        ask(ctx, "status_bar", &[("hidden", if st { "1" } else { "0" })]);
    }
    if BRIGHT.swap(br, Ordering::Relaxed) != br {
        // -1 gives the window back to the system's brightness.
        let level = if br == 0 { "-1".to_string() } else { format!("{:.3}", br as f32 / 1000.0) };
        ask(ctx, "brightness", &[("level", &level)]);
    }
    if std::mem::replace(&mut *SIDES.lock().unwrap_or_else(|e| e.into_inner()), sides) != sides {
        let card = sides.map_or_else(String::new, |s| s.map(|v| v.to_string()).join(","));
        ask(ctx, "back_guard", &[("card", &card)]);
    }
}

// ----- the voices for Settings -----

/// The speech voices installed (Settings ▸ Voice). On Android the list comes
/// a moment after the first call (the engine starts then); call it again.
pub fn tts_voices() -> Vec<crate::voice::VoiceInfo> {
    #[cfg(target_os = "android")]
    {
        crate::voice::bridge::tts_open();
        crate::voice::bridge::tts_voices()
    }
    #[cfg(not(target_os = "android"))]
    {
        static VOICES: OnceLock<Vec<crate::voice::VoiceInfo>> = OnceLock::new();
        VOICES.get_or_init(|| crate::voice::Speech::new().voices()).clone()
    }
}

/// The home-screen widgets read `widgets.json` again.
pub fn refresh_widgets(ctx: &mut Context) {
    if ANDROID {
        ask(ctx, "widgets", &[]);
    }
}

// ----- read aloud's notification -----

/// A button of read aloud's media notification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Media {
    /// Play again. (Paused from the notification, the voice goes on by itself.)
    Play,
    /// Paused: the voice has stopped at the word it was on.
    Pause,
    /// Back 15 seconds.
    Back,
    /// Forward 15 seconds.
    Forward,
    /// Stopped: the voice is quiet and the notification gone.
    Stop,
}

static MEDIA: Mutex<Vec<Media>> = Mutex::new(Vec::new());

/// A notification button (called by the activity through JNI).
pub fn push_media(action: &str) {
    let m = match action {
        "audio-previous" | "audio-next" => {
            let nav = if action == "audio-next" { AudioNav::Next } else { AudioNav::Previous };
            NAV.lock().unwrap_or_else(|e| e.into_inner()).push(nav);
            wake();
            return;
        }
        "play" => Media::Play,
        "pause" => Media::Pause,
        "back" => Media::Back,
        "forward" => Media::Forward,
        "stop" => Media::Stop,
        _ => return,
    };
    MEDIA.lock().unwrap_or_else(|e| e.into_inner()).push(m);
    wake();
}

/// The voice note notification's Previous and Next buttons (Previous pressed within the first
/// 3 seconds of a note; later it restarts the note by itself).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioNav {
    Previous,
    Next,
}

static NAV: Mutex<Vec<AudioNav>> = Mutex::new(Vec::new());

/// Previous / Next pressed on the voice note notification since the last call (for the voice notes
/// screen: it plays the note before or after the one playing).
pub fn take_audio_nav() -> Vec<AudioNav> {
    std::mem::take(&mut *NAV.lock().unwrap_or_else(|e| e.into_inner()))
}

/// The voice note player plays the note again when it ends (also the notification's Loop button).
pub fn audio_loop(on: bool) {
    if ANDROID {
        crate::voice::bridge::ask("play-loop", &[("on", if on { "1" } else { "0" })]);
    }
}

/// Tells the phone which language the app was set to (Settings ▸ App language; `None`: the phone's),
/// so its own texts (pickers, permission dialogs) follow, as Android's per-app language. Cheap to
/// call every frame: it only asks when the choice changed.
pub fn follow_language(ctx: &mut Context, chosen: Option<usize>) {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static TOLD: AtomicUsize = AtomicUsize::new(usize::MAX - 1);
    let now = chosen.unwrap_or(usize::MAX);
    if TOLD.swap(now, Ordering::Relaxed) == now {
        return;
    }
    // The first frame only records the start (the phone already has this choice).
    let first = !TOLD_ONCE.swap(true, Ordering::Relaxed);
    if !(first && chosen.is_none()) {
        let tag = chosen.and_then(|i| crate::i18n::TAGS.get(i)).copied().unwrap_or("");
        ask(ctx, "app_language", &[("tag", tag)]);
    }
}

static TOLD_ONCE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A short beep: the QR scanner read a code.
pub fn beep(ctx: &mut Context) {
    if ANDROID {
        ask(ctx, "beep", &[]);
    }
}

/// The notification's buttons pressed since the last call, oldest first (for
/// the read aloud screen).
pub fn take_media() -> Vec<Media> {
    std::mem::take(&mut *MEDIA.lock().unwrap_or_else(|e| e.into_inner()))
}

/// The notification shows `title` (the document's name). It comes up by
/// itself while the voice speaks, and reads "Paused" when it stops.
pub fn read_aloud_title(title: &str) {
    if ANDROID {
        crate::voice::bridge::ask("tts-title", &[("title", title)]);
    }
}

/// Reading is over (the read aloud screen closed): the notification goes.
pub fn read_aloud_end() {
    if ANDROID {
        crate::voice::bridge::ask("tts-end", &[]);
    }
}

// ----- digital IDs for signing -----

/// Digital ID files (.p12 / .pfx) the app keeps, in `ids/` of its files.
pub mod ids {
    use std::path::{Path, PathBuf};

    /// What a digital ID file holds.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Info {
        pub name: String,
        pub issuer: String,
        pub email: Option<String>,
        pub self_signed: bool,
        /// When it stops being valid (seconds since 1970).
        pub valid_to: i64,
        /// Why it cannot sign, if it cannot.
        pub problem: Option<String>,
    }

    /// Where the app keeps its digital IDs.
    pub fn dir(data_dir: &Path) -> PathBuf {
        data_dir.join("ids")
    }

    /// The ID files kept, by name.
    pub fn list(data_dir: &Path) -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = std::fs::read_dir(dir(data_dir))
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.extension().is_some_and(|e| e.eq_ignore_ascii_case("p12") || e.eq_ignore_ascii_case("pfx"))
            })
            .collect();
        out.sort();
        out
    }

    /// A free file name in the IDs folder for `name`.
    fn free(data_dir: &Path, name: &str) -> PathBuf {
        let stem: String =
            name.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '-' }).collect();
        let stem = if stem.trim_matches('-').is_empty() { "digital-id".to_string() } else { stem };
        let d = dir(data_dir);
        let mut p = d.join(format!("{stem}.p12"));
        let mut n = 2;
        while p.exists() {
            p = d.join(format!("{stem}-{n}.p12"));
            n += 1;
        }
        p
    }

    /// Reads the certificate of the ID at `path` with `password`.
    #[cfg(feature = "engine")]
    pub fn info(path: &Path, password: &str) -> Result<Info, String> {
        match artefact::digital_id_info(path.to_string_lossy().into_owned(), password.to_string()) {
            Ok(i) => Ok(Info {
                name: i.name,
                issuer: i.issuer,
                email: i.email,
                self_signed: i.self_signed,
                valid_to: i.valid_to,
                problem: i.problem,
            }),
            Err(artefact::MobileError::WrongPassword) => Err("The password is incorrect.".into()),
            Err(e) => Err(format!("This isn\u{2019}t a digital ID file Artefact can use ({e}).")),
        }
    }

    #[cfg(not(feature = "engine"))]
    pub fn info(_path: &Path, _password: &str) -> Result<Info, String> {
        Err("Digital IDs need the engine.".into())
    }

    /// Takes in the ID file at `from` (from the picker) once its password
    /// opens it: kept in the IDs folder, and its path returned.
    pub fn import(data_dir: &Path, from: &Path, password: &str) -> Result<(PathBuf, Info), String> {
        let info = info(from, password)?;
        let inside = from.parent().is_some_and(|p| p == dir(data_dir));
        let to = if inside { from.to_path_buf() } else { free(data_dir, &info.name) };
        if !inside {
            std::fs::create_dir_all(dir(data_dir)).map_err(|e| e.to_string())?;
            std::fs::copy(from, &to).map_err(|e| format!("Couldn\u{2019}t keep the digital ID: {e}"))?;
        }
        Ok((to, info))
    }

    /// Makes a self-signed digital ID (5 years, RSA 2048) for `name` and keeps it.
    #[cfg(feature = "engine")]
    pub fn create(
        data_dir: &Path,
        name: &str,
        email: &str,
        organisation: &str,
        password: &str,
    ) -> Result<(PathBuf, Info), String> {
        if name.trim().is_empty() {
            return Err("Type a name for the digital ID.".into());
        }
        if password.chars().count() < 8 {
            return Err("The password needs at least 8 characters.".into());
        }
        std::fs::create_dir_all(dir(data_dir)).map_err(|e| e.to_string())?;
        let to = free(data_dir, name.trim());
        let args = serde_json::json!({
            "name": name.trim(),
            "email": email.trim(),
            "organization": organisation.trim(),
            "password": password,
            "path": to.to_string_lossy(),
        });
        artefact::MobileSession::new()
            .execute("sign_id_create".into(), args.to_string())
            .map_err(|e| format!("Couldn\u{2019}t make the digital ID: {e}"))?;
        let info = info(&to, password)?;
        Ok((to, info))
    }

    #[cfg(not(feature = "engine"))]
    pub fn create(_: &Path, _: &str, _: &str, _: &str, _: &str) -> Result<(PathBuf, Info), String> {
        Err("Digital IDs need the engine.".into())
    }

    /// Takes an ID out of the app (the file goes).
    pub fn remove(data_dir: &Path, path: &Path) -> bool {
        path.parent().is_some_and(|p| p == dir(data_dir)) && std::fs::remove_file(path).is_ok()
    }
}

// ----- phone fonts for other scripts -----

/// Whether `text` has characters past what the engine's standard fonts and
/// bundled Inter draw (Latin, Greek and Cyrillic, with their punctuation).
pub fn needs_phone_fonts(text: &str) -> bool {
    text.chars().any(|c| {
        let cp = c as u32;
        cp >= 0x0590
            && !(0x1E00..=0x1FFF).contains(&cp)
            && !(0x2000..=0x206F).contains(&cp)
            && !(0x20A0..=0x20CF).contains(&cp)
            && !(0xFE00..=0xFE0F).contains(&cp)
            && cp != 0xFEFF
    })
}

static PHONE_FONTS_FN: std::sync::OnceLock<fn(&str) -> Vec<(String, u32)>> = std::sync::OnceLock::new();

/// Registers the platform's font-lookup function (called once from Android startup).
pub fn set_phone_fonts(f: fn(&str) -> Vec<(String, u32)>) {
    let _ = PHONE_FONTS_FN.set(f);
}

/// The platform's font files (`(path, ttc_index)`) for characters in `text`
/// beyond the engine's own fonts. Empty when none are needed or unavailable.
pub fn phone_fonts_for(text: &str) -> Vec<(String, u32)> {
    if !needs_phone_fonts(text) {
        return Vec::new();
    }
    PHONE_FONTS_FN.get().map_or_else(Vec::new, |f| f(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 4 by 2 frame of grey levels 10 * (x + 4y), no colour, the chroma
    /// interleaved (pixel stride 2) and rows padded, turned each way.
    #[test]
    fn camera_planes_become_upright_rgba() {
        let (w, h, y_row, c_row) = (4usize, 2usize, 6usize, 6usize);
        let mut y = vec![0u8; y_row * h];
        for row in 0..h {
            for col in 0..w {
                y[row * y_row + col] = (10 * (col + 4 * row)) as u8;
            }
        }
        // U at even bytes, V at odd: a view of the same buffer one byte on, as Android's NV21.
        let uv = vec![128u8; c_row];
        let planes = YuvPlanes { y: &y, y_row, u: &uv, v: &uv[1..], c_row, c_pixel: 2, w, h };
        let grey = |out: &[u8], ow: usize, x: usize, y: usize| {
            let i = (y * ow + x) * 4;
            assert_eq!(out[i], out[i + 1]);
            assert_eq!(out[i + 3], 255);
            out[i]
        };
        let mut out = Vec::new();
        assert_eq!(yuv_to_rgba(&planes, 0, &mut out), Some((4, 2)));
        assert_eq!((grey(&out, 4, 0, 0), grey(&out, 4, 3, 0), grey(&out, 4, 0, 1)), (0, 30, 40));
        // A quarter turn clockwise: the bottom left corner comes to the top left.
        assert_eq!(yuv_to_rgba(&planes, 90, &mut out), Some((2, 4)));
        assert_eq!((grey(&out, 2, 0, 0), grey(&out, 2, 1, 0), grey(&out, 2, 0, 3)), (40, 0, 70));
        assert_eq!(yuv_to_rgba(&planes, 180, &mut out), Some((4, 2)));
        assert_eq!(grey(&out, 4, 0, 0), 70);
        assert_eq!(yuv_to_rgba(&planes, 270, &mut out), Some((2, 4)));
        assert_eq!((grey(&out, 2, 0, 0), grey(&out, 2, 1, 3)), (30, 40));
        // Planes shorter than their strides say are refused, not read past.
        let short = YuvPlanes { y: &y[..y.len() - 3], ..planes };
        assert_eq!(yuv_to_rgba(&short, 0, &mut out), None);
    }

    #[test]
    fn escapes_what_a_query_cannot_hold() {
        assert_eq!(escape("a b&c=d/é"), "a%20b%26c%3Dd%2F%C3%A9");
    }

    #[test]
    fn saves_under_a_free_name() {
        let dir = std::env::temp_dir().join(format!("artefact-host-{}", std::process::id()));
        let from = dir.join("src.png");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&from, b"x").unwrap();
        let out = dir.join("out");
        let a = save_to(&out, &from, "my-qr.png").unwrap();
        let b = save_to(&out, &from, "my-qr.png").unwrap();
        assert_eq!(a.file_name().unwrap(), "my-qr.png");
        assert_eq!(b.file_name().unwrap(), "my-qr (1).png");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn files_that_came_in_are_read_by_purpose() {
        // Absolute on every OS: a drive letter on Windows, a slash elsewhere.
        let root = std::env::temp_dir().join("artefact-incoming");
        let at = |rel: &str| root.join(rel).to_string_lossy().into_owned();
        push_files("id", &format!("{}	me.p12
", at("ids/me.p12")));
        push_files("open", &format!("{}	a.pdf
relative.pdf
{}
", at("Documents/a.pdf"), at("Documents/b.docx")));
        let opened = take_opened();
        assert_eq!(opened.len(), 2);
        assert_eq!(opened[1].1, "b.docx");
        assert_eq!(take_digital_id(), Some(Some(root.join("ids/me.p12"))));
        push_files("id", "");
        assert_eq!(take_digital_id(), Some(None));
        assert_eq!(take_digital_id(), None);
    }

    #[test]
    fn a_staged_file_keeps_a_safe_name() {
        let dir = std::env::temp_dir().join(format!("artefact-stage-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("src.pdf");
        std::fs::write(&src, b"%PDF").unwrap();
        let to = stage(&dir, &src, "a/b:c.pdf").unwrap();
        assert_eq!(to, dir.join("share").join("a b c.pdf"));
        assert_eq!(mime_of("x.DOCX"), "application/vnd.openxmlformats-officedocument.wordprocessingml.document");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(feature = "engine")]
    #[test]
    fn a_digital_id_is_made_kept_and_read_back() {
        let dir = std::env::temp_dir().join(format!("artefact-ids-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(ids::create(&dir, "Test Signer", "t@example.com", "", "short").is_err());
        let (path, info) = ids::create(&dir, "Test Signer", "t@example.com", "", "secret123").unwrap();
        assert_eq!(info.name, "Test Signer");
        assert!(info.self_signed);
        assert_eq!(ids::list(&dir), vec![path.clone()]);
        assert!(ids::info(&path, "wrong-pass").is_err());
        let (again, _) = ids::import(&dir, &path, "secret123").unwrap();
        assert_eq!(again, path);
        assert!(ids::remove(&dir, &path));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn commands_are_recognised() {
        assert!(is_command("https://artefact.app/host/share?path=x"));
        assert!(!is_command("https://artefact.app/asha"));
    }
}
