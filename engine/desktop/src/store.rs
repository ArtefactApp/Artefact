//! What the app keeps between runs, in ~/Library/Application Support/Artefact:
//! notes (text, lists, voice), recent files, starred files, chosen folders and settings.
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

pub fn data_dir() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    let d = PathBuf::from(home).join("Library/Application Support/Artefact");
    let _ = std::fs::create_dir_all(&d);
    d
}
pub fn media_dir() -> PathBuf {
    let d = data_dir().join("media");
    let _ = std::fs::create_dir_all(&d);
    d
}

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}
pub fn today() -> i64 {
    chrono::Local::now().date_naive().signed_duration_since(chrono::NaiveDate::from_ymd_opt(1970, 1, 1).unwrap_or_default()).num_days()
}
pub fn new_id() -> String {
    static N: AtomicU64 = AtomicU64::new(0);
    format!("{:x}{:x}", now_ms(), N.fetch_add(1, Ordering::Relaxed))
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug, Default)]
pub enum Kind {
    #[default]
    Text,
    List,
    Voice,
    Map,
}

#[derive(Clone, Serialize, Deserialize, Debug, Default)]
pub struct Item {
    pub id: String,
    pub text: String,
    pub done: bool,
}

#[derive(Clone, Serialize, Deserialize, Debug, Default)]
pub struct Note {
    pub id: String,
    pub kind: Kind,
    pub title: String,
    pub body: String,
    pub items: Vec<Item>,
    pub images: Vec<String>,
    pub audio: Option<String>,
    pub duration_ms: u64,
    pub wave: Vec<f32>,
    pub created: i64,
    pub updated: i64,
    pub pinned: bool,
    /// The epoch day this is the "Thought of the day" for; 0 for an ordinary note.
    pub thought: i64,
}

impl Note {
    pub fn new(kind: Kind) -> Self {
        let n = now_ms();
        Note { id: new_id(), kind, created: n, updated: n, ..Default::default() }
    }
    pub fn is_empty(&self) -> bool {
        self.title.trim().is_empty() && self.body.trim().is_empty() && self.items.iter().all(|i| i.text.trim().is_empty()) && self.images.is_empty() && self.audio.is_none()
    }
}

#[derive(Clone, Serialize, Deserialize, Debug, Default)]
pub struct Recent {
    pub path: String,
    pub opened: i64,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Settings {
    pub liquid: bool,
    pub dark: bool,
    pub system_theme: bool,
    pub welcomed: bool,
    pub folders: Vec<String>,
    pub starred: Vec<String>,
    pub recents: Vec<Recent>,
    pub sort_name: bool,
    pub author: String,
    pub brightness_lock: bool,
    pub two_pages: bool,
    pub haptics: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Settings { liquid: false, dark: false, system_theme: true, welcomed: false, folders: vec![], starred: vec![], recents: vec![], sort_name: false, author: String::new(), brightness_lock: false, two_pages: false, haptics: true }
    }
}

#[derive(Default)]
pub struct Store {
    pub notes: Vec<Note>,
    pub settings: Settings,
}

fn write_atomic(path: PathBuf, bytes: &[u8]) {
    let tmp = path.with_extension("tmp");
    if std::fs::write(&tmp, bytes).is_ok() {
        let _ = std::fs::rename(tmp, path);
    }
}

impl Store {
    pub fn load() -> Self {
        let d = data_dir();
        let notes = std::fs::read(d.join("notes.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let settings = std::fs::read(d.join("settings.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Store { notes, settings }
    }
    pub fn save_notes(&self) {
        if let Ok(b) = serde_json::to_vec_pretty(&self.notes) {
            write_atomic(data_dir().join("notes.json"), &b);
        }
    }
    pub fn save_settings(&self) {
        if let Ok(b) = serde_json::to_vec_pretty(&self.settings) {
            write_atomic(data_dir().join("settings.json"), &b);
        }
    }
    pub fn note(&self, id: &str) -> Option<&Note> {
        self.notes.iter().find(|n| n.id == id)
    }
    pub fn note_mut(&mut self, id: &str) -> Option<&mut Note> {
        self.notes.iter_mut().find(|n| n.id == id)
    }
    pub fn add_recent(&mut self, path: &str) {
        self.settings.recents.retain(|r| r.path != path);
        self.settings.recents.insert(0, Recent { path: path.into(), opened: now_ms() });
        self.settings.recents.truncate(200);
        self.save_settings();
    }
    pub fn toggle_star(&mut self, path: &str) {
        if let Some(i) = self.settings.starred.iter().position(|p| p == path) {
            self.settings.starred.remove(i);
        } else {
            self.settings.starred.push(path.into());
        }
        self.save_settings();
    }
}

/// The day's thought: one a day, round the list.
pub fn thought_for(day: i64) -> (&'static str, &'static str) {
    use crate::thoughts_data::{QUOTES, REFLECTIONS};
    let i = day.rem_euclid(QUOTES.len() as i64) as usize;
    (QUOTES[i], REFLECTIONS[i.min(REFLECTIONS.len() - 1)])
}

pub fn human_size(b: u64) -> String {
    let b = b as f64;
    if b < 1024.0 { format!("{b:.0} B") } else if b < 1048576.0 { format!("{:.1} KB", b / 1024.0) } else { format!("{:.1} MB", b / 1048576.0) }
}
pub fn human_date(ms: i64) -> String {
    use chrono::TimeZone;
    chrono::Local.timestamp_millis_opt(ms).single().map(|d| d.format("%-d %b %Y").to_string()).unwrap_or_default()
}
pub fn relative(ms: i64) -> String {
    let d = (now_ms() - ms) / 1000;
    if d < 60 { "Just now".into() } else if d < 3600 { format!("{} min ago", d / 60) } else if d < 86400 { format!("{} h ago", d / 3600) } else { human_date(ms) }
}
