//! What the user makes is kept between starts: notes, to-do lists, mind maps,
//! photos (the files are copied into the data dir), folders, the desk's order,
//! hidden categories, My QR's contact, photo edits and voice-note details.
//!
//! One JSON file (`artefact-data.json`, versioned) in the app's data dir,
//! written atomically (temp file, then rename) about a second after the last
//! change and when the window closes. It is read before the first frame. With
//! no file (the first run) the mock content stays as the seed, or, if the
//! Kotlin app's `notes/notes.json` is reachable, that is imported instead:
//! notes, lists, maps, voice notes, their photos, `notes/folders.json` (with
//! which notes are in each folder) and My QR's contact from
//! `shared_prefs/my_contact_qr.xml`.

use std::collections::HashMap;
use std::sync::Mutex;
use std::path::{Path, PathBuf};

use rust_glass::prelude::{Context, Icon};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::mock::*;

const FILE: &str = "artefact-data.json";
/// The file format. Bump when a field changes meaning; older files are read by
/// version 1 kept times as minutes ago, which `Saved::put` converts.
pub const VERSION: u32 = 2;
const DEBOUNCE: f64 = 1.0;
const CHECK_EVERY: f64 = 0.25;

#[derive(Serialize, Deserialize)]
struct Saved {
    version: u32,
    next_id: u32,
    notes: Vec<Note>,
    todos: Vec<TodoList>,
    maps: Vec<MindMap>,
    voices: Vec<Voice>,
    photos: Vec<Photo>,
    photo_files: Vec<(PhotoId, String)>,
    photo_edits: Vec<(PhotoId, PhotoEdit)>,
    folders: Vec<Folder>,
    contact: Contact,
    hidden_categories: Vec<Category>,
    category_order: Vec<Category>,
    desk_order: Vec<(Category, Vec<String>)>,
    /// The desk cards the user resized, by card key.
    #[serde(default)]
    card_sizes: Vec<(String, CardSize)>,
    #[serde(default)]
    qr: Option<crate::mock::QrShelf>,
    #[serde(default)]
    viewer: Option<crate::mock::ViewerPrefs>,
    /// Read aloud screen: paragraph, word and speed per document.
    #[serde(default)]
    aloud_screen: Vec<(String, [u32; 3])>,
    #[serde(default)]
    prefs: Option<crate::mock::SettingsPrefs>,
    /// Home shortcut beside + (0 Voice, 1 Scan QR, 2 New note, 3 None).
    #[serde(default)]
    home_shortcut: usize,
    #[serde(default)]
    saved_links: crate::screens::home::links::LinkLibrary,
    /// The name shown above Today's greeting.
    #[serde(default)]
    owner_name: String,
    /// The welcome was finished. Files from before this field were.
    #[serde(default)]
    onboarded: Option<bool>,
    /// The open tabs (never the Incognito ones), each where it was left.
    #[serde(default)]
    tabs: Option<crate::tabs::Saved>,
}

impl Saved {
    fn of(d: &Data) -> Saved {
        let mut photo_files: Vec<_> = d.photo_files.iter().map(|(k, v)| (*k, v.clone())).collect();
        photo_files.sort_by_key(|p| p.0);
        let mut photo_edits: Vec<_> = d.photo_edits.iter().map(|(k, v)| (*k, *v)).collect();
        photo_edits.sort_by_key(|p| p.0);
        let mut desk_order: Vec<_> = d.desk_order.iter().map(|(k, v)| (*k, v.clone())).collect();
        desk_order.sort_by_key(|p| Category::ALL.iter().position(|c| *c == p.0));
        let mut card_sizes: Vec<_> = d.card_sizes.iter().map(|(k, v)| (k.clone(), *v)).collect();
        card_sizes.sort_by(|a, b| a.0.cmp(&b.0));
        Saved {
            version: VERSION,
            next_id: d.next_id,
            notes: d.notes.clone(),
            todos: d.todos.clone(),
            maps: d.maps.clone(),
            voices: d.voices.clone(),
            photos: d.photos.clone(),
            photo_files,
            photo_edits,
            folders: d.folders.clone(),
            contact: d.contact.clone(),
            hidden_categories: d.hidden_categories.clone(),
            category_order: d.category_order.clone(),
            desk_order,
            card_sizes,
            qr: Some(crate::mock::QrShelf {
                library: d.qr_library.clone(),
                designs: d.qr_designs.clone(),
                history: d.qr_history.clone(),
                keep_history: d.qr_keep_history,
            }),
            viewer: Some(d.viewer_prefs.clone()),
            aloud_screen: d.aloud_screen.clone(),
            prefs: Some(d.prefs.clone()),
            home_shortcut: d.home_shortcut,
            saved_links: d.saved_links.clone(),
            owner_name: d.owner_name.clone(),
            onboarded: Some(d.onboarded),
            tabs: Some(d.tabs.saved()),
        }
    }

    fn put(mut self, d: &mut Data) {
        if self.version < 2 {
            let up = |s: &mut Stamp| *s = Stamp::minutes(s.0);
            self.notes.iter_mut().for_each(|n| up(&mut n.updated));
            self.todos.iter_mut().for_each(|n| up(&mut n.updated));
            self.maps.iter_mut().for_each(|n| up(&mut n.updated));
            self.voices.iter_mut().for_each(|n| up(&mut n.updated));
            self.folders.iter_mut().for_each(|n| up(&mut n.created));
        }
        d.next_id = d.next_id.max(self.next_id);
        d.notes = self.notes;
        d.todos = self.todos;
        d.maps = self.maps;
        d.voices = self.voices;
        d.photos = self.photos;
        d.photo_files = self.photo_files.into_iter().collect();
        if let Some(dir) = &d.data_dir {
            for (id, name) in &d.photo_files {
                register(*id, dir, name);
            }
        }
        d.photo_edits = self.photo_edits.into_iter().collect();
        d.folders = self.folders;
        d.contact = self.contact;
        d.hidden_categories = self.hidden_categories;
        if !self.category_order.is_empty() {
            // `All` is always pinned first by the desk, never stored in the order.
            d.category_order = self.category_order.into_iter().filter(|c| *c != Category::All).collect();
            // Shelves added since the file was written join at their usual place.
            for c in Category::ALL {
                if c != Category::All && !d.category_order.contains(&c) {
                    d.category_order.push(c);
                }
            }
        }
        d.desk_order = self.desk_order.into_iter().collect::<HashMap<_, _>>();
        d.card_sizes = self.card_sizes.into_iter().collect();
        d.prune_card_sizes();
        if let Some(q) = self.qr {
            d.qr_library = q.library;
            d.qr_designs = q.designs;
            d.qr_history = q.history;
            d.qr_keep_history = q.keep_history;
        }
        if let Some(v) = self.viewer {
            d.viewer_prefs = v;
        }
        d.aloud_screen = self.aloud_screen;
        d.home_shortcut = self.home_shortcut.min(3);
        d.saved_links = self.saved_links;
        if let Some(p) = self.prefs {
            d.prefs = p;
        }
        d.owner_name = self.owner_name;
        d.onboarded = self.onboarded.unwrap_or(true);
        if let Some(t) = self.tabs {
            d.tabs.restore(t);
        }
    }
}

/// A first start: the demo content goes, the desk is empty until the welcome
/// is finished (then [`seed_notes`] puts the Kotlin app's two starter cards on it).
pub fn start_fresh(d: &mut Data) {
    d.notes.clear();
    d.todos.clear();
    d.maps.clear();
    d.voices.clear();
    d.photos.clear();
    d.photo_files.clear();
    d.photo_edits.clear();
    d.folders.clear();
    d.desk_order.clear();
    d.card_sizes.clear();
    d.onboarded = false;
}

/// A fresh desk gets a welcome note and a small list, so it shows what it is
/// for (Kotlin `AppViewModel.seedNotes`: only on an empty desk, the list last
/// so it is the newest and leads the desk).
pub fn seed_notes(d: &mut Data) {
    if !(d.notes.is_empty() && d.todos.is_empty() && d.maps.is_empty() && d.voices.is_empty()) {
        return;
    }
    let id = NoteId(d.new_id());
    d.notes.push(Note {
        id,
        title: crate::i18n::tr("seed_note_title").to_string(),
        body: crate::i18n::tr("seed_note_body").to_string(),
        updated: Stamp::now(),
        pinned: false,
        thought: true,
        pictures: Vec::new(),
        locked: false,
    });
    let id = ListId(d.new_id());
    let item = |text: &str| TodoItem { text: text.to_string(), done: false, completed_at: None };
    d.todos.push(TodoList {
        id,
        title: crate::i18n::tr("seed_list_title").to_string(),
        items: vec![
            item(crate::i18n::tr("seed_list_1")),
            item(crate::i18n::tr("seed_list_2")),
            item(crate::i18n::tr("seed_list_3")),
        ],
        updated: Stamp::now(),
        pinned: false,
        pictures: Vec::new(),
        archived: Vec::new(),
    });
}

/// How a start found the saved content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Loaded {
    /// The user's own saved content.
    Saved,
    /// Nothing saved yet: the Kotlin app's notes were imported.
    Imported,
    /// First run: the seed content stays.
    Seed,
    /// The file was unreadable (kept as `.corrupt`): the seed stays.
    Corrupt,
}

/// Keeps the user's content in step with the file.
pub struct Store {
    dir: PathBuf,
    /// The file's text as last written or read, to tell a change.
    last: String,
    changed_at: Option<f64>,
    checked: f64,
}

impl Store {
    /// The platform's own folder on desktop.
    pub fn desktop_dir() -> PathBuf {
        crate::backend::AppDirs::desktop().state
    }

    pub fn new(dir: &Path) -> Store {
        Store { dir: dir.to_path_buf(), last: String::new(), changed_at: None, checked: 0.0 }
    }

    fn path(&self) -> PathBuf {
        self.dir.join(FILE)
    }

    /// Reads the saved content into `data` (before the first frame).
    pub fn load(&mut self, data: &mut Data) -> Loaded {
        let path = self.path();
        match std::fs::read_to_string(&path) {
            Ok(text) => match serde_json::from_str::<Saved>(&text) {
                Ok(s) if s.version <= VERSION => {
                    s.put(data);
                    self.last = serde_json::to_string(&Saved::of(data)).unwrap_or_default();
                    Loaded::Saved
                }
                _ => {
                    let _ = std::fs::rename(&path, self.dir.join(format!("{FILE}.corrupt")));
                    self.last = serde_json::to_string(&Saved::of(data)).unwrap_or_default();
                    Loaded::Corrupt
                }
            },
            Err(_) => {
                let imported = self.kotlin_notes().is_some_and(|f| import_kotlin(&f, &self.dir, data));
                self.last = serde_json::to_string(&Saved::of(data)).unwrap_or_default();
                if imported {
                    self.write(data);
                    Loaded::Imported
                } else {
                    Loaded::Seed
                }
            }
        }
    }

    /// The Kotlin app's notes file, if it can be reached.
    fn kotlin_notes(&self) -> Option<PathBuf> {
        let mut found = vec![self.dir.join("notes").join("notes.json")];
        if let Some(p) = self.dir.parent() {
            found.push(p.join("notes").join("notes.json"));
        }
        if let Some(e) = std::env::var_os("ARTEFACT_KOTLIN_NOTES") {
            found.insert(0, PathBuf::from(e));
        }
        found.into_iter().find(|p| p.is_file())
    }

    /// Called every frame with the clock: notices a change and writes it a
    /// second later. Returns true while a write is waiting (keep frames coming).
    pub fn tick(&mut self, data: &Data, now: f64) -> bool {
        if now - self.checked >= CHECK_EVERY {
            self.checked = now;
            let text = serde_json::to_string(&Saved::of(data)).unwrap_or_default();
            if text != self.last {
                self.last = text;
                self.changed_at = Some(now);
            }
        }
        match self.changed_at {
            Some(t) if now - t >= DEBOUNCE => {
                self.write_text();
                false
            }
            Some(_) => true,
            None => false,
        }
    }

    /// Writes now if anything changed (on pause and exit).
    pub fn flush(&mut self, data: &Data) {
        let text = serde_json::to_string(&Saved::of(data)).unwrap_or_default();
        if text != self.last || self.changed_at.is_some() {
            self.last = text;
            self.write_text();
        }
    }

    fn write(&mut self, data: &Data) {
        self.last = serde_json::to_string(&Saved::of(data)).unwrap_or_default();
        self.write_text();
    }

    fn write_text(&mut self) {
        self.changed_at = None;
        let _ = std::fs::create_dir_all(&self.dir);
        let tmp = self.dir.join(format!("{FILE}.tmp"));
        if std::fs::write(&tmp, &self.last).is_ok() {
            let _ = std::fs::rename(&tmp, self.path());
        }
    }
}

/// Longest side of the picture the cards and notes draw.
const THUMB: u32 = 512;

static THUMBS: Mutex<Option<HashMap<PhotoId, PathBuf>>> = Mutex::new(None);

fn register(id: PhotoId, dir: &Path, name: &str) {
    let stem = name.rsplit_once('.').map_or(name, |p| p.0);
    let mut g = THUMBS.lock().unwrap_or_else(|e| e.into_inner());
    g.get_or_insert_with(HashMap::new).insert(id, dir.join("photos").join(format!("{stem}.t.jpg")));
}

/// The small picture (a JPEG, 512 px) of a kept photo, if there is one.
pub fn thumb_path(id: PhotoId) -> Option<PathBuf> {
    THUMBS.lock().unwrap_or_else(|e| e.into_inner()).as_ref()?.get(&id).cloned()
}

fn make_thumb(img: &image::DynamicImage, to: &Path) {
    let _ = img.thumbnail(THUMB, THUMB).to_rgb8().save_with_format(to, image::ImageFormat::Jpeg);
}

/// Copies a picture into the data dir and remembers it for `id`, with a small
/// copy to draw. Returns false if the file could not be copied.
pub fn keep_photo(data: &mut Data, id: PhotoId, src: &Path) -> bool {
    let Some(dir) = data.data_dir.clone() else { return false };
    let to = dir.join("photos");
    let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("jpg");
    let name = format!("{}.{ext}", id.0);
    if std::fs::create_dir_all(&to).is_err() || std::fs::copy(src, to.join(&name)).is_err() {
        return false;
    }
    if let Ok(img) = image::open(src) {
        make_thumb(&img, &to.join(format!("{}.t.jpg", id.0)));
    }
    data.photo_files.insert(id, name.clone());
    register(id, &dir, &name);
    true
}

/// Keeps pixels (what the Android picker hands over) as a JPEG.
pub fn keep_pixels(data: &mut Data, id: PhotoId, w: usize, h: usize, rgba: Vec<u8>) -> bool {
    let Some(dir) = data.data_dir.clone() else { return false };
    let Some(buf) = image::RgbaImage::from_raw(w as u32, h as u32, rgba) else { return false };
    let img = image::DynamicImage::ImageRgba8(buf);
    let to = dir.join("photos");
    let name = format!("{}.jpg", id.0);
    if std::fs::create_dir_all(&to).is_err()
        || img.to_rgb8().save_with_format(to.join(&name), image::ImageFormat::Jpeg).is_err()
    {
        return false;
    }
    make_thumb(&img, &to.join(format!("{}.t.jpg", id.0)));
    data.photo_files.insert(id, name.clone());
    register(id, &dir, &name);
    true
}

/// Where a kept photo's file is.
pub fn photo_path(data: &Data, id: PhotoId) -> Option<PathBuf> {
    let name = data.photo_files.get(&id)?;
    Some(data.data_dir.as_ref()?.join("photos").join(name))
}

/// What a picked photo goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Note(NoteId),
    List(ListId),
}

static PENDING: Mutex<Option<Target>> = Mutex::new(None);
#[cfg(not(target_os = "android"))]
static DIALOG: Mutex<Option<Option<PathBuf>>> = Mutex::new(None);

/// Asks the user for a picture for `target`: the system picker on Android, a
/// file dialog on desktop. False when nothing is kept on disk (captures, mock):
/// the caller makes a mock picture instead.
pub fn request_photo(ctx: &mut Context, data: &Data, target: Target) -> bool {
    if data.data_dir.is_none() || PENDING.lock().unwrap_or_else(|e| e.into_inner()).is_some() {
        return data.data_dir.is_some();
    }
    *PENDING.lock().unwrap_or_else(|e| e.into_inner()) = Some(target);
    #[cfg(target_os = "android")]
    crate::host::pick_image(ctx);
    #[cfg(not(target_os = "android"))]
    {
        let waker = ctx.waker();
        std::thread::spawn(move || {
            rust_glass::worker_thread();
            let path = rfd::FileDialog::new()
                .add_filter("Pictures", &["jpg", "jpeg", "png", "webp", "bmp", "gif"])
                .pick_file();
            *DIALOG.lock().unwrap_or_else(|e| e.into_inner()) = Some(path);
            if let Some(w) = waker {
                w.wake();
            }
        });
    }
    true
}

/// As [`request_photo`], from the camera; desktops have none and offer the
/// file dialog.
pub fn request_camera(ctx: &mut Context, data: &Data, target: Target) -> bool {
    if data.data_dir.is_none() || PENDING.lock().unwrap_or_else(|e| e.into_inner()).is_some() {
        return data.data_dir.is_some();
    }
    if crate::host::take_photo(ctx) {
        *PENDING.lock().unwrap_or_else(|e| e.into_inner()) = Some(target);
        return true;
    }
    request_photo(ctx, data, target)
}

/// Takes in the picture the user chose, once it comes (every frame).
pub fn poll_photo(ctx: &mut Context, data: &mut Data) {
    let Some(target) = *PENDING.lock().unwrap_or_else(|e| e.into_inner()) else { return };
    let id = PhotoId(data.new_id());
    #[cfg(target_os = "android")]
    let kept = match crate::host::take_picked() {
        None => return,
        Some(crate::host::Picked::Image { w, h, rgba }) => keep_pixels(data, id, w, h, rgba),
        Some(_) => false,
    };
    #[cfg(not(target_os = "android"))]
    let kept = match DIALOG.lock().unwrap_or_else(|e| e.into_inner()).take() {
        None => return,
        Some(None) => false,
        Some(Some(p)) => keep_photo(data, id, &p),
    };
    *PENDING.lock().unwrap_or_else(|e| e.into_inner()) = None;
    if !kept {
        return;
    }
    let seed = id.0.wrapping_mul(37) % 97 + 3;
    match target {
        Target::Note(n) => {
            data.photos.push(Photo { id, note: n, list: None, seed });
            if let Some(n) = data.note_mut(n) {
                n.pictures.push(id);
                n.updated = Stamp::now();
            }
        }
        Target::List(l) => {
            data.photos.push(Photo { id, note: NoteId(0), list: Some(l), seed });
            if let Some(l) = data.todo_mut(l) {
                l.pictures.push(id);
                l.updated = Stamp::now();
            }
        }
    }
    ctx.toast(Some(Icon::Photo), "Photo added");
}

// ------------------------------------------------------------ Kotlin import

fn ago(ms: i64) -> Stamp {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64);
    Stamp::minutes(((now - ms).max(0) / 60_000).min(u32::MAX as i64) as u32)
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

fn flatten(v: &Value, parent: Option<usize>, side: i8, out: &mut Vec<MapNode>) {
    if out.len() >= 500 {
        return;
    }
    let color = v.get("c").and_then(Value::as_i64).filter(|c| *c >= 0).map_or(0x1C2433, |c| c as u32 & 0xFF_FFFF);
    let me = out.len();
    out.push(MapNode { text: s(v, "t").to_string(), parent, side, color });
    for (i, k) in v.get("k").and_then(Value::as_array).into_iter().flatten().enumerate() {
        let side = if parent.is_none() && me == 0 { if i % 2 == 0 { 1 } else { -1 } } else { side };
        flatten(k, Some(me), side, out);
    }
}

/// Reads the Kotlin `notes.json` into `data`; true if anything came in.
fn import_kotlin(file: &Path, dir: &Path, data: &mut Data) -> bool {
    let Ok(text) = std::fs::read_to_string(file) else { return false };
    let Ok(Value::Array(rows)) = serde_json::from_str::<Value>(&text) else { return false };
    let media = file.parent().map(|p| p.join("media"));
    let (mut notes, mut todos, mut maps, mut voices) = (vec![], vec![], vec![], vec![]);
    let mut photos: Vec<Photo> = vec![];
    // The desk key of each thing made, by the Kotlin folder it was in.
    let mut in_folder: Vec<(String, String)> = vec![];
    for r in &rows {
        let folder = s(r, "folder").to_string();
        let updated = ago(r.get("updated").and_then(Value::as_i64).unwrap_or(0));
        let pinned = r.get("pinned").and_then(Value::as_bool).unwrap_or(false);
        let title = s(r, "title").to_string();
        let mut pictures = vec![];
        let owner = (NoteId(data.new_id()), ListId(data.new_id()));
        for name in r.get("images").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
            let id = PhotoId(data.new_id());
            let Some(src) = media.as_ref().map(|m| m.join(name)) else { continue };
            let to = dir.join("photos");
            let ext = Path::new(name).extension().and_then(|e| e.to_str()).unwrap_or("jpg");
            let kept = format!("{}.{ext}", id.0);
            if std::fs::create_dir_all(&to).is_ok() && std::fs::copy(&src, to.join(&kept)).is_ok() {
                if let Ok(img) = image::open(&src) {
                    make_thumb(&img, &to.join(format!("{}.t.jpg", id.0)));
                }
                register(id, dir, &kept);
                data.photo_files.insert(id, kept);
                pictures.push(id);
            }
        }
        let mk = |id: PhotoId, note, list| Photo { id, note, list, seed: id.0.wrapping_mul(37) % 97 + 3 };
        match s(r, "kind") {
            "List" => {
                let rows = |key: &str| -> Vec<TodoItem> {
                    r.get(key)
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .map(|i| TodoItem {
                            text: s(i, "text").to_string(),
                            done: i.get("done").and_then(Value::as_bool).unwrap_or(false),
                            completed_at: i.get("completedAt").and_then(Value::as_i64).filter(|t| *t > 0).map(ago),
                        })
                        .collect()
                };
                let (items, archived) = (rows("items"), rows("archived"));
                for p in &pictures {
                    photos.push(mk(*p, NoteId(0), Some(owner.1)));
                }
                in_folder.push((folder, format!("l-{}", owner.1.0)));
                todos.push(TodoList { id: owner.1, title, items, updated, pinned, pictures, archived });
            }
            "Voice" => {
                let id = VoiceId(data.new_id());
                in_folder.push((folder, format!("v-{}", id.0)));
                voices.push(Voice {
                    id,
                    title,
                    duration_ms: r.get("duration").and_then(Value::as_u64).unwrap_or(0) as u32,
                    updated,
                    pinned,
                })
            }
            "Map" => {
                let mut nodes = Vec::new();
                if let Ok(m) = serde_json::from_str::<Value>(s(r, "map"))
                    && let Some(root) = m.get("root")
                {
                    flatten(root, None, 0, &mut nodes);
                }
                if nodes.is_empty() {
                    nodes.push(MapNode { text: title.clone(), parent: None, side: 0, color: 0x1C2433 });
                }
                let id = MapId(data.new_id());
                in_folder.push((folder, format!("m-{}", id.0)));
                maps.push(MindMap { id, title, nodes, updated, pinned, look: Default::default() });
            }
            _ => {
                let thought = r.get("thought").and_then(Value::as_i64).unwrap_or(0) != 0;
                if thought && pictures.is_empty() && r.get("updated") == r.get("created") {
                    continue;
                }
                for p in &pictures {
                    photos.push(mk(*p, owner.0, None));
                }
                in_folder.push((folder, format!("n-{}", owner.0.0)));
                notes.push(Note {
                    id: owner.0,
                    title,
                    body: s(r, "body").to_string(),
                    updated,
                    pinned,
                    thought,
                    pictures,
                    locked: false,
                });
            }
        }
    }
    let folders = file.parent().map(|d| kotlin_folders(&d.join("folders.json"), &in_folder, data)).unwrap_or_default();
    let contact = file.parent().and_then(Path::parent).and_then(Path::parent).and_then(kotlin_contact);
    let any = !(notes.is_empty() && todos.is_empty() && maps.is_empty() && voices.is_empty());
    if any {
        data.notes = notes;
        data.todos = todos;
        data.maps = maps;
        data.voices = voices;
        data.photos = photos;
        data.photo_edits.clear();
    }
    if any || !folders.is_empty() {
        data.folders = folders;
    }
    if let Some(c) = &contact {
        data.contact = c.clone();
    }
    any || !data.folders.is_empty() || contact.is_some()
}

/// The Kotlin `folders.json` (newest first) as folders, newest last, holding
/// the things made from the notes that were in them (`in_folder`: the Kotlin
/// folder id and the desk key).
fn kotlin_folders(file: &Path, in_folder: &[(String, String)], data: &mut Data) -> Vec<Folder> {
    let Ok(text) = std::fs::read_to_string(file) else { return vec![] };
    let Ok(Value::Array(rows)) = serde_json::from_str::<Value>(&text) else { return vec![] };
    let mut out: Vec<Folder> = rows
        .iter()
        .filter_map(|r| {
            let kid = s(r, "id");
            let name: String = s(r, "name").trim().chars().take(80).collect();
            if kid.is_empty() || name.is_empty() {
                return None;
            }
            let icon = s(r, "icon");
            // A picture of the owner's own is not carried over: the plain folder icon.
            let icon = if FOLDER_ICONS.contains(&icon) { icon } else { FOLDER_ICONS[0] };
            let files = r
                .get("files")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter(|f| !s(f, "uri").is_empty())
                .map(|f| FolderFile {
                    name: s(f, "name").to_string(),
                    path: s(f, "uri").to_string(),
                    size: f.get("size").and_then(Value::as_u64).unwrap_or(0),
                })
                .collect();
            Some(Folder {
                id: FolderId(data.new_id()),
                name,
                created: ago(r.get("created").and_then(Value::as_i64).unwrap_or(0)),
                icon: icon.to_string(),
                notes: in_folder.iter().filter(|(f, _)| f == kid).map(|(_, k)| k.clone()).collect(),
                files,
            })
        })
        .collect();
    out.reverse();
    out
}

/// My QR's contact from the Kotlin app's `shared_prefs/my_contact_qr.xml`
/// under its app folder `app`.
fn kotlin_contact(app: &Path) -> Option<Contact> {
    let text = std::fs::read_to_string(app.join("shared_prefs").join("my_contact_qr.xml")).ok()?;
    let get = |key: &str| -> String {
        let open = format!("<string name=\"{key}\">");
        let Some(at) = text.find(&open) else { return String::new() };
        let rest = &text[at + open.len()..];
        let raw = &rest[..rest.find("</string>").unwrap_or(rest.len())];
        raw.replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&apos;", "'")
            .replace("&#39;", "'")
            .replace("&amp;", "&")
    };
    let c = Contact { name: get("name"), phone: get("phone"), email: get("email"), link: get("link") };
    (!c.name.trim().is_empty()).then_some(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("artefact-store-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn first_run_seeds_then_round_trips() {
        let d = dir("round");
        let mut a = Data::new();
        let seeded = a.notes.len();
        assert_eq!(Store::new(&d).load(&mut a), Loaded::Seed);
        assert_eq!(a.notes.len(), seeded);
        let n = a.new_note();
        a.note_mut(n).unwrap().body = "kept".into();
        a.new_folder("Trips");
        a.contact.name = "Ada".into();
        a.hidden_categories.push(Category::Audio);
        a.desk_order.insert(Category::All, vec!["note:1".into()]);
        let tall = CardSize { wide: true, height: 320.0 };
        for key in [format!("n-{}", n.0), "n-999999".into(), "recent".into(), "d-7".into()] {
            a.card_sizes.insert(key, tall);
        }
        a.photo_edits.insert(PhotoId(1), PhotoEdit { saved: 2, ..Default::default() });
        let mut s = Store::new(&d);
        s.flush(&a);
        let mut b = Data::new();
        assert_eq!(Store::new(&d).load(&mut b), Loaded::Saved);
        assert_eq!(b.note(n).unwrap().body, "kept");
        assert_eq!(b.folders.len(), 1);
        assert_eq!(b.contact.name, "Ada");
        assert_eq!(b.hidden_categories, vec![Category::Audio]);
        assert_eq!(b.desk_order[&Category::All], vec!["note:1".to_string()]);
        assert_eq!(b.card_sizes[&format!("n-{}", n.0)], tall);
        assert_eq!(b.card_sizes.len(), 3, "the size of a note that is gone goes");
        assert_eq!(b.photo_edits[&PhotoId(1)].saved, 2);
        assert!(b.new_id() > n.0);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn settings_survive_a_restart_and_a_first_start_is_the_welcome_then_the_seed() {
        use crate::screens::settings::{AppFont, Wallpaper};
        let d = dir("settings");
        let mut a = Data::new();
        let mut s = Store::new(&d);
        assert_eq!(s.load(&mut a), Loaded::Seed);
        start_fresh(&mut a);
        assert!(!a.onboarded && a.notes.is_empty() && a.todos.is_empty());
        seed_notes(&mut a);
        assert_eq!((a.notes.len(), a.todos.len()), (1, 1));
        assert_eq!(a.todos[0].items.len(), 3);
        // A second call on a desk with cards adds nothing.
        seed_notes(&mut a);
        assert_eq!((a.notes.len(), a.todos.len()), (1, 1));
        a.onboarded = true;
        a.owner_name = "Ada".into();
        a.home_shortcut = 2;
        a.prefs.wallpaper = Wallpaper::Liquid;
        a.prefs.font = AppFont::Jakarta;
        a.prefs.keep_screen_on = true;
        a.prefs.language = Some(2);
        s.flush(&a);
        let mut b = Data::new();
        assert_eq!(Store::new(&d).load(&mut b), Loaded::Saved);
        assert!(b.onboarded);
        assert_eq!((b.owner_name.as_str(), b.home_shortcut), ("Ada", 2));
        assert_eq!((b.prefs.wallpaper, b.prefs.font), (Wallpaper::Liquid, AppFont::Jakarta));
        assert!(b.prefs.keep_screen_on);
        assert_eq!(b.prefs.language, Some(2));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn debounce_writes_after_a_second() {
        let d = dir("debounce");
        let mut a = Data::new();
        let mut s = Store::new(&d);
        s.load(&mut a);
        a.new_note();
        assert!(s.tick(&a, 1.0));
        assert!(!d.join(FILE).exists());
        assert!(!s.tick(&a, 2.1));
        assert!(d.join(FILE).exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn version_one_minutes_ago_become_real_times() {
        let d = dir("v1");
        let mut a = Data::new();
        let mut s = Store::new(&d);
        s.load(&mut a);
        a.new_note();
        s.flush(&a);
        let mut v: Value = serde_json::from_str(&std::fs::read_to_string(d.join(FILE)).unwrap()).unwrap();
        v["version"] = 1.into();
        v["notes"][0]["updated"] = 90.into();
        std::fs::write(d.join(FILE), v.to_string()).unwrap();
        let mut b = Data::new();
        Store::new(&d).load(&mut b);
        assert_eq!(b.notes[0].updated.age(), 90);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn stamps_read_relative_to_now() {
        assert_eq!(Stamp::minutes(5).when_label(), "5 min ago");
        assert_eq!(Stamp::days(1).when_label(), "Yesterday");
        assert_eq!(Stamp::now().when_label(), "Just now");
    }

    #[test]
    fn corrupt_file_falls_back() {
        let d = dir("corrupt");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join(FILE), "{ not json").unwrap();
        let mut a = Data::new();
        let n = a.notes.len();
        assert_eq!(Store::new(&d).load(&mut a), Loaded::Corrupt);
        assert_eq!(a.notes.len(), n);
        assert!(d.join(format!("{FILE}.corrupt")).exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn imports_kotlin_notes() {
        let d = dir("kotlin");
        let k = d.join("notes");
        std::fs::create_dir_all(k.join("media")).unwrap();
        std::fs::write(k.join("media").join("a.jpg"), b"x").unwrap();
        let json = r#"[{"id":"1","kind":"Text","title":"Hi","body":"B","images":["a.jpg"],"updated":0},
          {"id":"2","kind":"List","title":"L","items":[{"id":"x","text":"Milk","done":true}]},
          {"id":"3","kind":"Map","title":"M","map":"{\"v\":1,\"root\":{\"t\":\"R\",\"k\":[{\"t\":\"A\"},{\"t\":\"B\"}]}}"}]"#;
        std::fs::write(k.join("notes.json"), json).unwrap();
        let mut a = Data::new();
        assert_eq!(Store::new(&d).load(&mut a), Loaded::Imported);
        assert_eq!(a.notes.len(), 1);
        assert_eq!(a.notes[0].title, "Hi");
        assert_eq!(a.todos[0].items[0].text, "Milk");
        assert_eq!(a.maps[0].nodes.len(), 3);
        assert_eq!(a.photo_files.len(), 1);
        assert!(d.join(FILE).exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn imports_kotlin_folders_and_contact() {
        // The Kotlin app's layout: files/notes/{notes,folders}.json and shared_prefs.
        let d = dir("kotlin-folders");
        let files = d.join("files");
        let k = files.join("notes");
        std::fs::create_dir_all(&k).unwrap();
        std::fs::create_dir_all(d.join("shared_prefs")).unwrap();
        let notes = r#"[{"id":"a","kind":"Text","title":"Loose","body":"","updated":0},
          {"id":"b","kind":"Text","title":"Kept","body":"x","folder":"F1","updated":0},
          {"id":"c","kind":"List","title":"Shop","items":[],"folder":"F1"},
          {"id":"e","kind":"Voice","title":"Memo","duration":4200,"folder":"F2"}]"#;
        std::fs::write(k.join("notes.json"), notes).unwrap();
        let folders = r#"[{"id":"F2","name":"Newer","icon":"🎨","created":0,"files":[]},
          {"id":"F1","name":"School","icon":"pic.jpg","created":0,
           "files":[{"uri":"content://x/Report.pdf","name":"Report.pdf","size":1200,"added":0}]}]"#;
        std::fs::write(k.join("folders.json"), folders).unwrap();
        let prefs = r#"<?xml version='1.0' encoding='utf-8' standalone='yes' ?>
<map>
    <string name="name">Ada &amp; Co</string>
    <string name="phone">+1 555</string>
    <string name="email">ada@example.com</string>
    <string name="link"></string>
</map>"#;
        std::fs::write(d.join("shared_prefs").join("my_contact_qr.xml"), prefs).unwrap();
        let mut a = Data::new();
        assert_eq!(Store::new(&files).load(&mut a), Loaded::Imported);
        assert_eq!(a.folders.len(), 2);
        // Kotlin keeps the newest first; here the newest is last.
        let school = &a.folders[0];
        assert_eq!(school.name, "School");
        assert_eq!(school.icon, FOLDER_ICONS[0]);
        assert_eq!(school.files[0].name, "Report.pdf");
        assert_eq!(school.files[0].size, 1200);
        let kept = a.notes.iter().find(|n| n.title == "Kept").unwrap().id;
        let shop = a.todos[0].id;
        assert_eq!(school.notes, vec![format!("n-{}", kept.0), format!("l-{}", shop.0)]);
        assert_eq!(a.folders[1].icon, "🎨");
        assert_eq!(a.folders[1].notes, vec![format!("v-{}", a.voices[0].id.0)]);
        assert_eq!(a.folder_holding(&format!("n-{}", kept.0)), Some(school.id));
        assert_eq!(a.contact.name, "Ada & Co");
        assert_eq!(a.contact.email, "ada@example.com");
        // Saved: a second start reads the store, not the Kotlin files.
        let mut b = Data::new();
        assert_eq!(Store::new(&files).load(&mut b), Loaded::Saved);
        assert_eq!(b.folders.len(), 2);
        assert_eq!(b.folders[0].notes.len(), 2);
        assert_eq!(b.contact.phone, "+1 555");
        let _ = std::fs::remove_dir_all(&d);
    }
}
