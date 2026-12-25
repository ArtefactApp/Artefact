//! What the home-screen widgets show (Android AppWidgets, `ArtefactWidgets.kt`):
//! the app writes `widgets.json` in its files whenever the lists, notes, recent
//! or starred documents change, and asks the platform to redraw the widgets.
//! A tick on the To-Do widget is drawn at once by the widget, which leaves it in
//! `widget_ticks.txt`; the app takes those in (before it writes again).

use std::path::Path;

use crate::mock::{Data, DocKind, ListId, Stamp};

/// The file the widgets read.
pub const FILE: &str = "widgets.json";
/// Ticks made on the To-Do widget: `list<TAB>item<TAB>done<TAB>text` per line.
pub const TICKS: &str = "widget_ticks.txt";

fn kind(k: DocKind) -> &'static str {
    match k {
        DocKind::Pdf => "pdf",
        DocKind::Word => "word",
        DocKind::Sheets => "sheets",
        DocKind::Slides => "slides",
        DocKind::Text => "text",
    }
}

fn millis(s: Stamp) -> u64 {
    s.0 as u64 * 60_000
}

/// The widgets' content, as JSON. `dark`: the app's theme, which the cards wear.
pub fn export(data: &Data, dark: bool) -> String {
    export_in(data, dark, None)
}

/// A document's first page, kept small for the Recent widget's fan.
fn page_file(dir: &Path, id: u32) -> std::path::PathBuf {
    dir.join("widget-pages").join(format!("{id}.jpg"))
}

/// Asks the backend for the first pages of the newest documents and keeps each as a small JPEG
/// (what the Recent widget fans). True when a page was written.
fn keep_pages(dir: &Path, data: &mut Data) -> bool {
    let mut wrote = false;
    let ids: Vec<_> = data.recent_docs().into_iter().take(FAN).map(|d| d.id).collect();
    for id in ids {
        let file = page_file(dir, id.0);
        if file.is_file() {
            continue;
        }
        if let crate::backend::Fetch::Ready(img) = data.backend.file_thumbnail(id, 320)
            && let Some(rgba) = image::RgbaImage::from_raw(img.width, img.height, img.rgba.clone())
        {
            let _ = std::fs::create_dir_all(dir.join("widget-pages"));
            let rgb = image::DynamicImage::ImageRgba8(rgba).to_rgb8();
            wrote |= rgb.save_with_format(&file, image::ImageFormat::Jpeg).is_ok();
        }
    }
    wrote
}

/// How many first pages the Recent card fans.
const FAN: usize = 3;

fn export_in(data: &Data, dark: bool, dir: Option<&Path>) -> String {
    let mut lists: Vec<_> = data.todos.iter().collect();
    lists.sort_by_key(|l| !l.pinned);
    let lists: Vec<_> = lists
        .iter()
        .map(|l| {
            serde_json::json!({
                "id": l.id.0,
                "title": l.title,
                "updated": millis(l.updated),
                "items": l.items.iter().map(|i| serde_json::json!({ "text": i.text, "done": i.done })).collect::<Vec<_>>(),
            })
        })
        .collect();
    let mut notes: Vec<_> = data.notes.iter().collect();
    notes.sort_by_key(|n| (!n.pinned, std::cmp::Reverse(n.updated.0)));
    let notes: Vec<_> = notes
        .iter()
        .map(|n| {
            let image = n
                .pictures
                .first()
                .and_then(|p| crate::store::thumb_path(*p))
                .filter(|p| p.is_file())
                .map(|p| p.to_string_lossy().into_owned());
            serde_json::json!({
                "id": n.id.0,
                "title": n.title,
                "body": n.body,
                "updated": millis(n.updated),
                "thought": n.thought,
                "image": image,
            })
        })
        .collect();
    let doc = |d: &crate::mock::Document| {
        let page = dir.map(|dir| page_file(dir, d.id.0)).filter(|p| p.is_file());
        serde_json::json!({ "id": d.id.0, "name": d.name, "kind": kind(d.kind), "page": page.map(|p| p.to_string_lossy().into_owned()) })
    };
    let recent: Vec<_> = data.recent_docs().into_iter().take(6).map(doc).collect();
    let starred: Vec<_> = data.documents.iter().filter(|d| d.starred).take(6).map(doc).collect();
    serde_json::json!({ "dark": dark, "lists": lists, "notes": notes, "recent": recent, "starred": starred })
        .to_string()
}

/// Takes in the ticks made on the widget since the app last looked. True when
/// something changed.
pub fn take_ticks(dir: &Path, data: &mut Data) -> bool {
    let path = dir.join(TICKS);
    let Ok(text) = std::fs::read_to_string(&path) else { return false };
    let _ = std::fs::remove_file(&path);
    let mut changed = false;
    for line in text.lines() {
        let mut p = line.split('\t');
        let (Some(list), Some(item), Some(done)) = (p.next(), p.next(), p.next()) else { continue };
        let text = p.next().unwrap_or("");
        let (Ok(list), Ok(item)) = (list.parse::<u32>(), item.parse::<usize>()) else { continue };
        let Some(l) = data.todos.iter_mut().find(|l| l.id == ListId(list)) else { continue };
        // The item by its place, if its words are still there; else by its words.
        let at = match l.items.get(item) {
            Some(i) if text.is_empty() || i.text == text => Some(item),
            _ => l.items.iter().position(|i| i.text == text),
        };
        if let Some(i) = at.and_then(|i| l.items.get_mut(i)) {
            let done = done == "1";
            if i.done != done {
                i.done = done;
                i.completed_at = done.then(crate::mock::Stamp::now);
                l.updated = Stamp::now();
                changed = true;
            }
        }
    }
    changed
}

/// Keeps the widgets' file up to date: writes it when the content changed.
/// Returns true when it was written (the widgets should be redrawn).
#[derive(Default)]
pub struct Export {
    last: String,
    checked: f64,
}

impl Export {
    /// Every frame; looks at most twice a second.
    pub fn tick(&mut self, dir: &Path, data: &mut Data, dark: bool, now: f64) -> bool {
        if now - self.checked < 0.5 && !self.last.is_empty() {
            return false;
        }
        self.checked = now;
        take_ticks(dir, data);
        keep_pages(dir, data);
        let text = export_in(data, dark, Some(dir));
        if text == self.last {
            return false;
        }
        let tmp = dir.join(format!("{FILE}.tmp"));
        let ok = std::fs::write(&tmp, &text).is_ok() && std::fs::rename(&tmp, dir.join(FILE)).is_ok();
        self.last = text;
        ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_widgets_get_lists_notes_and_documents_and_ticks_come_back() {
        let mut data = Data::new();
        let json: serde_json::Value = serde_json::from_str(&export(&data, false)).unwrap();
        assert!(json["lists"].is_array() && json["notes"].is_array() && json["recent"].is_array());
        let list = data.todos[0].id;
        let was = data.todos[0].items[0].done;
        let text = data.todos[0].items[0].text.clone();
        let dir = std::env::temp_dir().join(format!("artefact-widgets-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(TICKS), format!("{}\t0\t{}\t{}\n", list.0, if was { 0 } else { 1 }, text)).unwrap();
        let mut e = Export::default();
        assert!(e.tick(&dir, &mut data, false, 1.0));
        assert_eq!(data.todos[0].items[0].done, !was);
        assert!(!dir.join(TICKS).exists());
        assert!(!e.tick(&dir, &mut data, false, 2.0), "nothing changed");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn widget_taps_name_where_they_go() {
        assert_eq!(Tap::parse("note:7"), Some(Tap::Note(crate::mock::NoteId(7))));
        assert_eq!(Tap::parse("todo:3"), Some(Tap::List(ListId(3))));
        assert_eq!(Tap::parse("files:starred"), Some(Tap::Starred));
        assert_eq!(Tap::parse("files:recent"), Some(Tap::Recent));
        assert_eq!(Tap::parse("files"), None);
    }
}

/// Where a tap on a widget goes (carried in `RUST_GLASS_ARTEFACT_GO`, like the
/// launcher shortcuts).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tap {
    Note(crate::mock::NoteId),
    List(ListId),
    Recent,
    Starred,
}

impl Tap {
    pub fn parse(text: &str) -> Option<Tap> {
        let t = text.trim();
        match t {
            "files:recent" => return Some(Tap::Recent),
            "files:starred" => return Some(Tap::Starred),
            _ => {}
        }
        if let Some(n) = t.strip_prefix("note:") {
            return n.parse().ok().map(|n| Tap::Note(crate::mock::NoteId(n)));
        }
        t.strip_prefix("todo:")?.parse().ok().map(|n| Tap::List(ListId(n)))
    }
}
