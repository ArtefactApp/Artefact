//! What the home-screen widgets show (Android AppWidgets, `ArtefactWidgets.kt`):
//! the app writes `widgets.json` in its files whenever the lists, notes, recent
//! or starred documents change, and asks the platform to redraw the widgets.
//! A tick on the To-Do widget is drawn at once by the widget, which leaves it in
//! `widget_ticks.txt`; the app takes those in (before it writes again).

use std::path::Path;

use crate::mock::{Data, DocKind, ListId, Stamp};

/// The file the widgets read.
pub const FILE: &str = "widgets.json";
/// Ticks made on the To-Do widget: `list<TAB>item<TAB>done<TAB>text` per line. The old way in, a
/// file both the widget and the Quick to-do panel appended to; read once more after an update.
pub const TICKS: &str = "widget_ticks.txt";
/// The way in now: each change the widget or the Quick to-do panel makes is a small file of its own
/// here, written whole under a dot name and renamed to `<time>-<seq>-<pid>.t`, so a change made
/// while the app reads is never lost (an appended line could land between its read and its delete).
pub const TICKS_DIR: &str = "widget_ticks";

/// The text of the change files waiting in `dir`, oldest first. Each is claimed by a rename before
/// it is read (only one taker wins a rename: the app's second window doesn't take it again), then
/// deleted.
fn claim_ticks(dir: &Path) -> Vec<String> {
    let pid = std::process::id();
    let mut out = Vec::new();
    let mut take = |file: &Path| {
        let mut claimed = file.as_os_str().to_owned();
        claimed.push(format!(".{pid}.taking"));
        let claimed = std::path::PathBuf::from(claimed);
        if std::fs::rename(file, &claimed).is_err() {
            return;
        }
        if let Ok(text) = std::fs::read_to_string(&claimed) {
            out.push(text);
        }
        let _ = std::fs::remove_file(&claimed);
    };
    take(&dir.join(TICKS));
    let Ok(entries) = std::fs::read_dir(dir.join(TICKS_DIR)) else { return out };
    let mut names: Vec<_> = entries
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| !n.starts_with('.') && n.ends_with(".t"))
        .collect();
    names.sort();
    for n in names {
        take(&dir.join(TICKS_DIR).join(n));
    }
    out
}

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
                "card": card_entry(dir, &format!("todo-{}", l.id.0), &list_sig(l, dark)),
                "id": l.id.0,
                "title": l.title,
                "pinned": l.pinned,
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
                .filter(|_| !n.locked)
                .and_then(|p| crate::store::thumb_path(*p))
                .filter(|p| p.is_file())
                .map(|p| p.to_string_lossy().into_owned());
            serde_json::json!({
                "card": card_entry(dir, &format!("note-{}", n.id.0), &note_sig(n, dark)),
                "id": n.id.0,
                "title": n.title,
                "body": if n.locked { crate::i18n::tr("lock_note_locked") } else { n.body.as_str() },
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
    serde_json::json!({
        "dark": dark, "lists": lists, "notes": notes, "recent": recent, "starred": starred,
        "recent_card": card_entry(dir, "recent", &recent_sig(data, dark)),
        "starred_card": card_entry(dir, "starred", &starred_sig(data, dark)),
    })
        .to_string()
}

/// Takes in the ticks made on the widget since the app last looked. True when
/// something changed.
pub fn take_ticks(dir: &Path, data: &mut Data) -> bool {
    let texts = claim_ticks(dir);
    let mut changed = false;
    for line in texts.iter().flat_map(|t| t.lines()) {
        if take_change(line, data) {
            changed = true;
            continue;
        }
        let mut p = line.split('\t');
        let (Some(list), Some(item), Some(done)) = (p.next(), p.next(), p.next()) else { continue };
        let text = p.next().unwrap_or("");
        let (Ok(list), Ok(item)) = (list.parse::<u32>(), item.parse::<usize>()) else { continue };
        let Some(l) = data.todos.iter_mut().find(|l| l.id == ListId(list)) else { continue };
        // The item by its place, if its words are still there; else by its words.
        let at = match l.items.get(item) {
            Some(i) if text.is_empty() || same(&i.text, text) => Some(item),
            _ => l.items.iter().position(|i| same(&i.text, text)),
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

/// The longest item or list name the panel's lines may carry, in characters.
const MAX_TEXT: usize = 2000;

/// Words as a line carries them: what could split or hide a line (a tab, a line break, a carriage
/// return, a Unicode line separator, any control character) a space each, and a pasted book cut
/// short. The same as the writers' `TickBox.clean`, so an item is found by its words either way.
fn clean(text: &str) -> String {
    text.chars()
        .take(MAX_TEXT)
        .map(|c| if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') { ' ' } else { c })
        .collect()
}

/// Whether an item's words are the `text` a line carries.
fn same(item: &str, text: &str) -> bool {
    item == text || clean(item) == text
}

/// A line of the Quick to-do panel: `+ list text`, `- list text [place]` or `n id title`.
fn take_change(line: &str, data: &mut Data) -> bool {
    let mut p = line.split('\t');
    let (Some(what @ ("+" | "-" | "n")), Some(list), Some(text)) = (p.next(), p.next(), p.next()) else { return false };
    let Ok(id) = list.parse::<u32>() else { return false };
    let text = clean(text);
    let text = text.as_str();
    if what == "n" {
        if data.todos.iter().all(|l| l.id != ListId(id)) {
            data.todos.push(crate::mock::TodoList {
                id: ListId(id),
                title: text.to_string(),
                items: Vec::new(),
                updated: Stamp::now(),
                pinned: false,
                pictures: Vec::new(),
                archived: Vec::new(),
            });
        }
        return true;
    }
    let Some(l) = data.todos.iter_mut().find(|l| l.id == ListId(id)) else { return false };
    if what == "+" {
        if text.trim().is_empty() {
            return false;
        }
        l.items.retain(|i| !i.text.trim().is_empty());
        l.items.push(crate::mock::TodoItem { text: text.to_string(), done: false, completed_at: None });
    } else {
        // The item at the place the panel saw it, if its words are still there (of two items with
        // the same words, the one deleted); else the first with those words.
        let place = p.next().and_then(|n| n.parse::<usize>().ok());
        let at = match place.and_then(|n| l.items.get(n).map(|i| (n, i))) {
            Some((n, i)) if same(&i.text, text) => Some(n),
            _ => l.items.iter().position(|i| same(&i.text, text)),
        };
        let Some(at) = at else { return false };
        l.items.remove(at);
    }
    l.updated = Stamp::now();
    true
}

/// Keeps the widgets' file up to date: writes it when the content changed.
/// Returns true when it was written (the widgets should be redrawn).
#[derive(Default)]
pub struct Export {
    last: String,
    checked: f64,
    /// What the last picture render wanted (so a failing one is not retried every half second).
    tried: Vec<(String, String)>,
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
        start_cards(dir, data, dark, &mut self.tried);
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

// ----- the snapshot cards -----
//
// The Kotlin widgets show the desk's own glass card, rendered offscreen and shown as a picture.
// Here the app does the same with its own desk cards: `render_cards` draws each list and note
// through a headless rust-glass window (the wallpaper behind, the real `cards::draw`), crops
// the card, rounds its corners and writes PNGs in `widget-cards/`, with `index.json` saying what
// each picture shows. A list is drawn twice, the second time with every item flipped, so the
// widget can swap one pill's pixels at a tick.

const CARDS: &str = "widget-cards";
/// Desk card width in points, and the scale it is drawn at.
const CARD_W: f32 = 180.0;
const SCALE: f32 = 3.0;
const MAX_CARDS: usize = 6;

fn hash_of(text: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    format!("{:x}", h.finish())
}

fn list_sig(l: &crate::mock::TodoList, dark: bool) -> String {
    let items: Vec<_> = l.items.iter().map(|i| (&i.text, i.done)).collect();
    hash_of(&format!("{dark}|{}|{items:?}", l.title))
}

fn note_sig(n: &crate::mock::Note, dark: bool) -> String {
    hash_of(&format!("{dark}|{}|{}|{}", n.title, n.body, n.locked))
}

/// What the cards folder says about `key`, when it shows the content of `sig`.
fn card_entry(dir: Option<&Path>, key: &str, sig: &str) -> serde_json::Value {
    let Some(dir) = dir else { return serde_json::Value::Null };
    let Ok(text) = std::fs::read_to_string(dir.join(CARDS).join("index.json")) else { return serde_json::Value::Null };
    let Ok(index) = serde_json::from_str::<serde_json::Value>(&text) else { return serde_json::Value::Null };
    match index.get(key) {
        Some(e) if e["sig"] == sig => {
            let mut e = e.clone();
            e["file"] = dir.join(CARDS).join(format!("{key}.png")).to_string_lossy().into_owned().into();
            e["flip"] = dir.join(CARDS).join(format!("{key}-flip.png")).to_string_lossy().into_owned().into();
            e
        }
        _ => serde_json::Value::Null,
    }
}

fn recent_sig(data: &Data, dark: bool) -> String {
    let docs: Vec<_> = data.recent_docs().into_iter().take(3).map(|d| (&d.name, kind(d.kind), d.id.0)).collect();
    hash_of(&format!("{dark}|recent|{docs:?}"))
}

fn starred_sig(data: &Data, dark: bool) -> String {
    let doc = data.starred_docs().into_iter().next().map(|d| (&d.name, kind(d.kind), d.id.0));
    hash_of(&format!("{dark}|starred|{doc:?}"))
}

/// The lists and notes the widgets pick from, in their order, as (key, signature).
fn wanted(data: &Data, dark: bool) -> Vec<(String, String)> {
    let mut lists: Vec<_> = data.todos.iter().collect();
    lists.sort_by_key(|l| !l.pinned);
    let mut notes: Vec<_> = data.notes.iter().collect();
    notes.sort_by_key(|n| (!n.pinned, std::cmp::Reverse(n.updated.0)));
    lists
        .iter()
        .take(MAX_CARDS)
        .map(|l| (format!("todo-{}", l.id.0), list_sig(l, dark)))
        .chain(notes.iter().take(MAX_CARDS).map(|n| (format!("note-{}", n.id.0), note_sig(n, dark))))
        .chain(data.recent_docs().first().map(|_| ("recent".to_string(), recent_sig(data, dark))))
        .chain(data.starred_docs().first().map(|_| ("starred".to_string(), starred_sig(data, dark))))
        .collect()
}

/// A rust-glass app that shows one desk card on the wallpaper.
struct CardApp {
    data: Data,
    wall: crate::wallpaper::Wallpaper,
    card: crate::screens::home::model::Card,
    dark: bool,
    /// The card's height in points, as laid out.
    height: f32,
}

impl rust_glass::prelude::App for CardApp {
    fn setup(&mut self, ctx: &mut rust_glass::prelude::Context) {
        crate::kit::fonts::register(ctx);
    }

    fn update(&mut self, ctx: &mut rust_glass::prelude::Context, _info: &rust_glass::app::FrameInfo) {
        use rust_glass::prelude::*;
        ctx.theme.dark = self.dark;
        self.wall.draw(ctx, crate::wallpaper::Mood::Desk, None);
        let layer = ctx.layer(Id::new("widget card"), Order::Bar);
        let screen = ctx.screen;
        let mut ui = Ui::new(ctx, layer, Id::new("widget card ui"), screen);
        let ui = &mut ui;
        self.height = crate::screens::home::cards::height(ui, &self.data, self.card, CARD_W, 0);
        let rect = Rect { min: vec2(20.0, 20.0), max: vec2(20.0 + CARD_W, 20.0 + self.height) };
        crate::screens::home::cards::draw(ui, &mut self.data, self.card, rect, 0, None, true);
    }
}

/// The card cropped out of a frame of `width` pixels, corners rounded.
fn cut(frame: &[u8], width: u32, height_pts: f32) -> image::RgbaImage {
    let (x0, y0) = ((20.0 * SCALE) as u32, (20.0 * SCALE) as u32);
    let (w, h) = ((CARD_W * SCALE) as u32, (height_pts * SCALE).ceil() as u32);
    let mut out = image::RgbaImage::new(w, h);
    let r = crate::screens::home::cards::RADIUS * SCALE;
    for y in 0..h {
        for x in 0..w {
            let at = (((y0 + y) * width + x0 + x) * 4) as usize;
            let Some(px) = frame.get(at..at + 4) else { continue };
            // Distance into the nearest corner's circle: the pixel fades out past the radius.
            let dx = (r - x as f32 - 0.5).max(x as f32 + 0.5 - (w as f32 - r)).max(0.0);
            let dy = (r - y as f32 - 0.5).max(y as f32 + 0.5 - (h as f32 - r)).max(0.0);
            let cover = (r - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0);
            out.put_pixel(x, y, image::Rgba([px[0], px[1], px[2], (cover * 255.0) as u8]));
        }
    }
    out
}

/// Draws every list (and its flipped twin) and note to `dir/widget-cards`. Blocks, on a GPU.
fn render_cards(dir: &Path, seed: Data, dark: bool) -> Result<(), String> {
    use crate::screens::home::model::Card;
    let out = dir.join(CARDS);
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let (w, h) = ((CARD_W + 40.0) * SCALE, 560.0 * SCALE);
    let mut host = rust_glass::headless::Headless::new(w as u32, h as u32, SCALE)?;
    let (todos, notes) = (seed.todos.clone(), seed.notes.clone());
    // The desk's own Recent card, and the document card of the first starred file (for Starred).
    let recent_sig = recent_sig(&seed, dark);
    let starred_sig = starred_sig(&seed, dark);
    let first_starred = seed.starred_docs().first().map(|d| d.id);
    let has_recent = !seed.recent_docs().is_empty();
    let mut data = Data::new();
    data.todos = seed.todos.clone();
    data.notes = seed.notes.clone();
    data.documents = seed.documents.clone();
    data.recents = seed.recents.clone();
    let mut app = CardApp {
        data,
        wall: crate::wallpaper::Wallpaper::new(),
        card: Card::Files,
        dark,
        height: 0.0,
    };
    app.setup_for(&mut host);
    let mut index = serde_json::Map::new();
    let shoot = |app: &mut CardApp, host: &mut rust_glass::headless::Headless, card: Card, file: &str| -> Option<(u32, u32)> {
        app.card = card;
        host.step(app, crate::capture::DT, &[]);
        host.settle(app, 1.0);
        let img = cut(&host.pixels(), w as u32, app.height);
        let size = (img.width(), img.height());
        img.save_with_format(out.join(file), image::ImageFormat::Png).ok()?;
        Some(size)
    };
    let mut lists: Vec<_> = todos.iter().collect();
    lists.sort_by_key(|l| !l.pinned);
    for l in lists.into_iter().take(MAX_CARDS) {
        let key = format!("todo-{}", l.id.0);
        let Some((pw, ph)) = shoot(&mut app, &mut host, Card::Todo(l.id), &format!("{key}.png")) else { continue };
        // Every item flipped, for the tick.
        let id = l.id;
        if let Some(x) = app.data.todos.iter_mut().find(|x| x.id == id) {
            for i in &mut x.items {
                i.done = !i.done;
            }
        }
        shoot(&mut app, &mut host, Card::Todo(id), &format!("{key}-flip.png"));
        if let Some(x) = app.data.todos.iter_mut().find(|x| x.id == id) {
            for i in &mut x.items {
                i.done = !i.done;
            }
        }
        // Where each pill is (the desk card: 38 pt pills, 8 pt apart, 14 pt under the last).
        let shown: Vec<usize> = l.items.iter().enumerate().filter(|(_, i)| !i.text.trim().is_empty()).map(|(n, _)| n).collect();
        let count = shown.len().min(4);
        let body = if shown.is_empty() { 24.0 } else { count as f32 * 38.0 + (count as f32 - 1.0) * 8.0 + if shown.len() > 4 { 24.0 } else { 0.0 } };
        let y0 = ph as f32 / SCALE - 14.0 - body;
        let spots: Vec<_> = shown
            .iter()
            .take(count)
            .enumerate()
            .map(|(k, &item)| serde_json::json!([item, ((y0 + k as f32 * 46.0) * SCALE) as i32, (38.0 * SCALE) as i32]))
            .collect();
        index.insert(key, serde_json::json!({ "sig": list_sig(l, dark), "w": pw, "h": ph, "spots": spots }));
    }
    let mut notes: Vec<_> = notes.iter().collect();
    notes.sort_by_key(|n| (!n.pinned, std::cmp::Reverse(n.updated.0)));
    for n in notes.into_iter().take(MAX_CARDS) {
        let key = format!("note-{}", n.id.0);
        if let Some((pw, ph)) = shoot(&mut app, &mut host, Card::Note(n.id), &format!("{key}.png")) {
            index.insert(key, serde_json::json!({ "sig": note_sig(n, dark), "w": pw, "h": ph, "spots": [] }));
        }
    }
    if has_recent
        && let Some((pw, ph)) = shoot(&mut app, &mut host, Card::Recent, "recent.png")
    {
        index.insert("recent".into(), serde_json::json!({ "sig": recent_sig, "w": pw, "h": ph, "spots": [] }));
    }
    if let Some(id) = first_starred
        && let Some((pw, ph)) = shoot(&mut app, &mut host, Card::Doc(id), "starred.png")
    {
        index.insert("starred".into(), serde_json::json!({ "sig": starred_sig, "w": pw, "h": ph, "spots": [] }));
    }
    let tmp = out.join("index.json.tmp");
    std::fs::write(&tmp, serde_json::Value::Object(index).to_string()).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, out.join("index.json")).map_err(|e| e.to_string())
}

impl CardApp {
    fn setup_for(&mut self, host: &mut rust_glass::headless::Headless) {
        rust_glass::prelude::App::setup(self, &mut host.ctx);
    }
}

static RENDERING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Starts the pictures of whatever lists and notes the cards folder does not show yet, on a
/// thread of their own (one at a time). `tried`: what the last attempt wanted.
fn start_cards(dir: &Path, data: &Data, dark: bool, tried: &mut Vec<(String, String)>) {
    use std::sync::atomic::Ordering;
    let want = wanted(data, dark);
    let missing = want.iter().any(|(k, sig)| card_entry(Some(dir), k, sig).is_null());
    if !missing || *tried == want || RENDERING.swap(true, Ordering::SeqCst) {
        return;
    }
    *tried = want;
    let dir = dir.to_path_buf();
    // The thread builds its own Data (the app's holds the backend), from copies of what the cards show.
    let (todos, notes, documents, recents) = (data.todos.clone(), data.notes.clone(), data.documents.clone(), data.recents.clone());
    std::thread::spawn(move || {
        rust_glass::worker_thread();
        let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut seed = Data::new();
            (seed.todos, seed.notes, seed.documents, seed.recents) = (todos, notes, documents, recents);
            render_cards(&dir, seed, dark)
        }));
        match done {
            Ok(Err(e)) => log::warn!("widget cards: {e}"),
            Err(_) => log::warn!("widget cards: the render panicked"),
            Ok(Ok(())) => {}
        }
        RENDERING.store(false, Ordering::SeqCst);
    });
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "needs a GPU"]
    fn cards_are_rendered_with_their_pills() {
        let dir = std::env::temp_dir().join(format!("artefact-cards-{}", std::process::id()));
        let data = Data::new();
        let mut seed = Data::new();
        seed.todos = data.todos.clone();
        render_cards(&dir, seed, false).unwrap();
        let list = &data.todos[0];
        let entry = card_entry(Some(&dir), &format!("todo-{}", list.id.0), &list_sig(list, false));
        assert!(entry["spots"].as_array().is_some_and(|s| !s.is_empty()), "{entry}");
        assert!(std::path::Path::new(entry["flip"].as_str().unwrap()).is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }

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
    fn quick_todo_changes_come_in_from_their_own_files_in_order() {
        let mut data = Data::new();
        let dir = std::env::temp_dir().join(format!("artefact-quick-ticks-{}", std::process::id()));
        let boxed = dir.join(TICKS_DIR);
        std::fs::create_dir_all(&boxed).unwrap();
        // a new list, two items with the same words, the first deleted by its place (the ticked one
        // stays); a line with a carriage return in its words; a file still being written (dot name)
        // is left alone
        std::fs::write(boxed.join("0000000000001-000001-1.t"), "n\t1500000000\tShop\n").unwrap();
        std::fs::write(boxed.join("0000000000001-000002-1.t"), "+\t1500000000\tMilk\n").unwrap();
        std::fs::write(boxed.join("0000000000001-000003-1.t"), "+\t1500000000\tMilk\n").unwrap();
        std::fs::write(boxed.join("0000000000002-000001-1.t"), "1500000000\t1\t1\tMilk\n").unwrap();
        std::fs::write(boxed.join("0000000000002-000002-1.t"), "-\t1500000000\tMilk\t0\n").unwrap();
        std::fs::write(boxed.join("0000000000002-000003-1.t"), "+\t1500000000\tEg\rgs\n").unwrap();
        std::fs::write(boxed.join(".0000000000003-000001-1.t.tmp"), "+\t1500000000\tHalf\n").unwrap();
        assert!(take_ticks(&dir, &mut data));
        let l = data.todos.iter().find(|l| l.id == ListId(1_500_000_000)).expect("the list came in");
        assert_eq!(l.title, "Shop");
        let items: Vec<_> = l.items.iter().map(|i| (i.text.as_str(), i.done)).collect();
        assert_eq!(items, [("Milk", true), ("Eg gs", false)]);
        let left: Vec<_> = std::fs::read_dir(&boxed).unwrap().flatten().map(|e| e.file_name()).collect();
        assert_eq!(left.len(), 1, "only the unfinished file stays: {left:?}");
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
