//! What the app asks of the platform that the library has no call for: the
//! share sheet, the gallery, the camera and the photo picker.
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

#[cfg(test)]
mod tests {
    use super::*;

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
    fn commands_are_recognised() {
        assert!(is_command("https://artefact.app/host/share?path=x"));
        assert!(!is_command("https://artefact.app/asha"));
    }
}
