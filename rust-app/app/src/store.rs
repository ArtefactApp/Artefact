//! What the user makes is kept between starts: notes, to-do lists, mind maps,
//! photos (the files are copied into the data dir), folders, the desk's order,
//! hidden categories, My QR's contact, photo edits and voice-note details.
//!
//! One JSON file (`artefact-data.json`, versioned) in the app's data dir,
//! written atomically (temp file, then rename) about a second after the last
//! change and when the window closes. It is read before the first frame. With
//! no file (the first run) the mock content stays as the seed, or, if the
//! Kotlin app's `notes/notes.json` is reachable, that is imported instead.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::mock::*;

const FILE: &str = "artefact-data.json";
/// The file format. Bump when a field changes meaning; older files are read by
/// `Saved`'s defaults.
pub const VERSION: u32 = 1;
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
}

impl Saved {
    fn of(d: &Data) -> Saved {
        let mut photo_files: Vec<_> = d.photo_files.iter().map(|(k, v)| (*k, v.clone())).collect();
        photo_files.sort_by_key(|p| p.0);
        let mut photo_edits: Vec<_> = d.photo_edits.iter().map(|(k, v)| (*k, *v)).collect();
        photo_edits.sort_by_key(|p| p.0);
        let mut desk_order: Vec<_> = d.desk_order.iter().map(|(k, v)| (*k, v.clone())).collect();
        desk_order.sort_by_key(|p| Category::ALL.iter().position(|c| *c == p.0));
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
        }
    }

    fn put(self, d: &mut Data) {
        d.next_id = d.next_id.max(self.next_id);
        d.notes = self.notes;
        d.todos = self.todos;
        d.maps = self.maps;
        d.voices = self.voices;
        d.photos = self.photos;
        d.photo_files = self.photo_files.into_iter().collect();
        d.photo_edits = self.photo_edits.into_iter().collect();
        d.folders = self.folders;
        d.contact = self.contact;
        d.hidden_categories = self.hidden_categories;
        if !self.category_order.is_empty() {
            d.category_order = self.category_order;
        }
        d.desk_order = self.desk_order.into_iter().collect::<HashMap<_, _>>();
    }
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

/// Copies a picture into the data dir and remembers it for `id`. Returns false
/// if the file could not be copied.
pub fn keep_photo(data: &mut Data, id: PhotoId, src: &Path) -> bool {
    let Some(dir) = data.data_dir.clone() else { return false };
    let dir = dir.join("photos");
    let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("jpg");
    let name = format!("{}.{ext}", id.0);
    if std::fs::create_dir_all(&dir).is_ok() && std::fs::copy(src, dir.join(&name)).is_ok() {
        data.photo_files.insert(id, name);
        true
    } else {
        false
    }
}

/// Where a kept photo's file is.
pub fn photo_path(data: &Data, id: PhotoId) -> Option<PathBuf> {
    let name = data.photo_files.get(&id)?;
    Some(data.data_dir.as_ref()?.join("photos").join(name))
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
    for r in &rows {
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
                data.photo_files.insert(id, kept);
                pictures.push(id);
            }
        }
        let mk = |id: PhotoId, note, list| Photo { id, note, list, seed: id.0.wrapping_mul(37) % 97 + 3 };
        match s(r, "kind") {
            "List" => {
                let items = r
                    .get("items")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .map(|i| TodoItem {
                        text: s(i, "text").to_string(),
                        done: i.get("done").and_then(Value::as_bool).unwrap_or(false),
                    })
                    .collect();
                for p in &pictures {
                    photos.push(mk(*p, NoteId(0), Some(owner.1)));
                }
                todos.push(TodoList { id: owner.1, title, items, updated, pinned, pictures });
            }
            "Voice" => voices.push(Voice {
                id: VoiceId(data.new_id()),
                title,
                duration_ms: r.get("duration").and_then(Value::as_u64).unwrap_or(0) as u32,
                updated,
                pinned,
            }),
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
                maps.push(MindMap { id: MapId(data.new_id()), title, nodes, updated, pinned });
            }
            _ => {
                for p in &pictures {
                    photos.push(mk(*p, owner.0, None));
                }
                notes.push(Note {
                    id: owner.0,
                    title,
                    body: s(r, "body").to_string(),
                    updated,
                    pinned,
                    thought: r.get("thought").and_then(Value::as_i64).unwrap_or(0) != 0,
                    pictures,
                });
            }
        }
    }
    let any = !(notes.is_empty() && todos.is_empty() && maps.is_empty() && voices.is_empty());
    if any {
        data.notes = notes;
        data.todos = todos;
        data.maps = maps;
        data.voices = voices;
        data.photos = photos;
        data.photo_edits.clear();
    }
    any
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
        assert_eq!(b.photo_edits[&PhotoId(1)].saved, 2);
        assert!(b.new_id() > n.0);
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
}
