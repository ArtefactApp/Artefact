//! The Rust app ships as an update of the Kotlin app (the same package), so on
//! its first start it takes over what the Kotlin app kept about documents.
//! Notes, lists, folders and My QR come in through `store::import_kotlin`;
//! this brings the rest, once, after the library is up:
//!
//! - Recent (`files/recent.json`, newest first) and the stars kept in it. A
//!   document opened from another app (`content://`) is the Kotlin working
//!   copy, `files/Documents/<sha>/<name>`, when there is one, tied to its source
//!   so saves go back; otherwise the activity copies it in again with the
//!   access Android kept for the app (`kotlin_import` host command).
//! - The reader's bookmarks (`files/bookmarks.json`, keyed like Recent).
//! - The documents the app made (`files/Created`) and the working copies in
//!   `files/Documents` (which the library lists by itself).
//! - The settings that matter (`shared_prefs/app.xml`, `tools.xml`,
//!   `readAloud.xml`), only when this install had no Rust settings yet.
//! - Folders and files the person gave access to keep working without
//!   anything done here: persisted URI permissions belong to the package.
//!
//! Nothing of the Kotlin app's is deleted or moved. A flag file marks it done,
//! so it runs once, also for someone who already started a Rust build.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::mock::{Data, DocId, ThemeChoice};

/// Written when the import is done.
pub const FLAG: &str = "kotlin-import-files.done";

/// What the Kotlin app's Recent held about one document.
#[derive(Clone, Debug, PartialEq)]
pub struct Recent {
    pub uri: String,
    pub name: String,
    pub starred: bool,
    /// Starred from Files without being opened: not shown as read lately.
    pub star_only: bool,
}

/// What the import did, for the log and the tests.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub recents: usize,
    pub starred: usize,
    pub created: usize,
    pub bookmarks: usize,
    pub settings: bool,
    /// `path<TAB>uri` of working copies to tie to their source (write-back).
    pub ties: Vec<(PathBuf, String)>,
    /// Sources with no working copy, for the activity to copy in again.
    pub fetch: Vec<String>,
}

/// Stars of documents the activity is still copying in, by file name.
static WAITING: Mutex<Vec<(String, bool, bool)>> = Mutex::new(Vec::new());

/// Runs the import once: `dir` is the app's files folder (the Kotlin app's
/// `filesDir`), `fresh` when this install had no Rust settings before (then
/// the Kotlin settings come in too). `None` when it was done before.
pub fn run(data: &mut Data, dir: &Path, fresh: bool) -> Option<Report> {
    let flag = dir.join(FLAG);
    if flag.exists() {
        return None;
    }
    let mut report = Report::default();
    let recents = read_recents(&dir.join("recent.json"));
    // Where each Kotlin key (its URI, or a path) is now.
    let mut placed: Vec<(String, PathBuf, DocId)> = Vec::new();
    for r in &recents {
        match resolve(dir, &r.uri) {
            Some(path) => {
                if let Ok(id) = data.backend.add_path(&path) {
                    if r.uri.starts_with("content://") {
                        report.ties.push((path.clone(), r.uri.clone()));
                    }
                    placed.push((r.uri.clone(), path, id));
                }
            }
            None if r.uri.starts_with("content://") => {
                report.fetch.push(r.uri.clone());
                if let Ok(mut w) = WAITING.lock() {
                    w.push((r.name.clone(), r.starred, r.star_only));
                }
            }
            None => {}
        }
    }
    // The documents the app made.
    for e in std::fs::read_dir(dir.join("Created")).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_file() && crate::backend::library::kind_of(&p).is_some() && data.backend.add_path(&p).is_ok() {
            report.created += 1;
        }
    }
    // Stars, and Recent in the Kotlin order after what this install already had.
    let mut kotlin_recent = Vec::new();
    for (uri, _, id) in &placed {
        let Some(r) = recents.iter().find(|r| &r.uri == uri) else { continue };
        if r.starred {
            data.backend.set_starred(*id, true);
            report.starred += 1;
        }
        if !r.star_only && !kotlin_recent.contains(id) {
            kotlin_recent.push(*id);
        }
    }
    let mut merged = data.backend.recents();
    for id in kotlin_recent {
        if !merged.contains(&id) {
            merged.push(id);
            report.recents += 1;
        }
    }
    data.backend.set_recents(&merged);
    // Bookmarks: the viewer keys them by the file's path.
    for (key, marks) in read_bookmarks(&dir.join("bookmarks.json")) {
        let path = placed.iter().find(|(u, ..)| *u == key).map(|(_, p, _)| p.clone()).or_else(|| {
            let p = resolve(dir, &key)?;
            p.is_file().then_some(p)
        });
        let Some(path) = path else { continue };
        let k = path.to_string_lossy().into_owned();
        for (page, name) in marks {
            let b = &mut data.viewer_prefs.bookmarks;
            if !b.iter().any(|e| e.0 == k && e.1 == page) {
                b.push((k.clone(), page, name));
                report.bookmarks += 1;
            }
        }
    }
    if fresh {
        report.settings = import_settings(data, dir);
    }
    data.pull_library = true;
    let _ = std::fs::write(&flag, b"1");
    Some(report)
}

/// Documents the activity copied in for the import: listed, with their stars.
pub fn take_fetched(data: &mut Data) {
    let Some(files) = crate::host::take_files("kotlin-recent") else { return };
    let waiting = std::mem::take(&mut *WAITING.lock().unwrap_or_else(|e| e.into_inner()));
    for path in files {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let (starred, star_only) =
            waiting.iter().find(|w| w.0 == name).map_or((false, false), |w| (w.1, w.2));
        let Ok(id) = data.backend.add_path(&path) else { continue };
        if starred {
            data.backend.set_starred(id, true);
        }
        if !star_only {
            let mut list = data.backend.recents();
            if !list.contains(&id) {
                list.push(id);
                data.backend.set_recents(&list);
            }
        }
    }
    data.pull_library = true;
}

/// Where the document of a Kotlin Recent key is now, if it can be found.
fn resolve(dir: &Path, uri: &str) -> Option<PathBuf> {
    if let Some(rest) = uri.strip_prefix("file://") {
        let p = PathBuf::from(percent_decode(rest));
        return p.is_file().then_some(p);
    }
    if uri.starts_with("content://") {
        // Kotlin `DocumentFiles.workingCopy`: files/Documents/<first 12 bytes of SHA-256, hex>/<name>.
        let folder = dir.join("Documents").join(sha12(uri));
        return std::fs::read_dir(folder)
            .ok()?
            .flatten()
            .map(|e| e.path())
            .find(|p| p.is_file() && !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')));
    }
    let p = PathBuf::from(uri);
    (p.is_absolute() && p.is_file()).then_some(p)
}

fn read_recents(file: &Path) -> Vec<Recent> {
    let Ok(text) = std::fs::read_to_string(file) else { return Vec::new() };
    let Ok(serde_json::Value::Array(list)) = serde_json::from_str::<serde_json::Value>(&text) else {
        return Vec::new();
    };
    list.iter()
        .filter_map(|o| {
            let uri = o.get("uri")?.as_str()?.to_string();
            (!uri.is_empty()).then(|| Recent {
                uri,
                name: o.get("name").and_then(|v| v.as_str()).unwrap_or("Document.pdf").to_string(),
                starred: o.get("starred").and_then(|v| v.as_bool()).unwrap_or(false),
                star_only: o.get("starOnly").and_then(|v| v.as_bool()).unwrap_or(false),
            })
        })
        .collect()
}

/// `bookmarks.json`: `{ key: [ { "name", "page" } ] }`, pages 0-based.
fn read_bookmarks(file: &Path) -> Vec<(String, Vec<(u32, String)>)> {
    let Ok(text) = std::fs::read_to_string(file) else { return Vec::new() };
    let Ok(serde_json::Value::Object(map)) = serde_json::from_str::<serde_json::Value>(&text) else {
        return Vec::new();
    };
    map.into_iter()
        .filter_map(|(k, v)| {
            let marks = v
                .as_array()?
                .iter()
                .filter_map(|b| {
                    let page = b.get("page")?.as_u64()? as u32;
                    let name = b
                        .get("name")
                        .and_then(|n| n.as_str())
                        .map_or_else(|| format!("Page {}", page + 1), str::to_string);
                    Some((page, name))
                })
                .collect();
            Some((k, marks))
        })
        .collect()
}

/// A value of a SharedPreferences XML file (`shared_prefs/<name>.xml`).
struct Prefs(String);

impl Prefs {
    fn open(dir: &Path, name: &str) -> Option<Prefs> {
        let app = dir.parent()?;
        std::fs::read_to_string(app.join("shared_prefs").join(format!("{name}.xml"))).ok().map(Prefs)
    }

    fn string(&self, key: &str) -> Option<String> {
        let open = format!("<string name=\"{key}\">");
        let at = self.0.find(&open)?;
        let rest = &self.0[at + open.len()..];
        let raw = &rest[..rest.find("</string>")?];
        Some(
            raw.replace("&lt;", "<")
                .replace("&gt;", ">")
                .replace("&quot;", "\"")
                .replace("&apos;", "'")
                .replace("&#39;", "'")
                .replace("&amp;", "&"),
        )
    }

    fn boolean(&self, key: &str) -> Option<bool> {
        let open = format!("<boolean name=\"{key}\" value=\"");
        let at = self.0.find(&open)?;
        Some(self.0[at + open.len()..].starts_with("true"))
    }
}

/// The Kotlin settings that have a place here. True when any came in.
fn import_settings(data: &mut Data, dir: &Path) -> bool {
    let mut any = false;
    if let Some(p) = Prefs::open(dir, "app") {
        any = true;
        data.theme = match p.string("theme").as_deref() {
            Some("Light") => ThemeChoice::Light,
            Some("Dark") => ThemeChoice::Dark,
            _ => ThemeChoice::System,
        };
        let set = |v: &mut bool, key: &str| {
            if let Some(b) = p.boolean(key) {
                *v = b;
            }
        };
        set(&mut data.quick_preview, "quickPreview");
        set(&mut data.prefs.keep_screen_on, "keepScreenOn");
        set(&mut data.prefs.status_bar, "statusBarInDocuments");
        set(&mut data.prefs.search_count, "searchCount");
        set(&mut data.prefs.shortcuts, "keyboardShortcuts");
        set(&mut data.prefs.offer_suggestions, "formSuggestions");
        set(&mut data.prefs.dock_search, "dockSearch");
        set(&mut data.prefs.night_mode, "nightMode");
        set(&mut data.prefs.keep_copies, "keepCopies");
        if p.boolean("onboarded") == Some(true) {
            data.onboarded = true;
        }
        if let Some(name) = p.string("ownerName").filter(|n| !n.trim().is_empty()) {
            data.owner_name = name;
        }
    }
    if let Some(author) = Prefs::open(dir, "tools").and_then(|p| p.string("author")).filter(|a| !a.trim().is_empty()) {
        data.prefs.author = author;
        any = true;
    }
    if let Some(tag) = Prefs::open(dir, "readAloud").and_then(|p| p.string("lang")).filter(|t| !t.is_empty()) {
        data.prefs.speech_tag = Some(tag);
        any = true;
    }
    any
}

/// The Kotlin app said the welcome was done (`shared_prefs/app.xml`): an
/// update must not show it again.
pub fn kotlin_onboarded(dir: &Path) -> bool {
    Prefs::open(dir, "app").and_then(|p| p.boolean("onboarded")) == Some(true)
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16)
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The first 12 bytes of the SHA-256 of `s`, as hex (Kotlin `DocumentFiles.sha`).
pub fn sha12(s: &str) -> String {
    sha256(s.as_bytes())[..12].iter().map(|b| format!("{b:02x}")).collect()
}

fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98,
        0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786,
        0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8,
        0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13,
        0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819,
        0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a,
        0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] =
        [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let mut msg = data.to_vec();
    let bits = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bits.to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[i * 4], chunk[i * 4 + 1], chunk[i * 4 + 2], chunk[i * 4 + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (x, v) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *x = x.wrapping_add(v);
        }
    }
    let mut out = [0u8; 32];
    for (i, v) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&v.to_be_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha_matches_kotlin() {
        // SHA-256("abc") = ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad
        assert_eq!(sha12("abc"), "ba7816bf8f01cfea414140de");
        assert_eq!(hex(&sha256(b"")), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
    }

    fn hex(b: &[u8]) -> String {
        b.iter().map(|x| format!("{x:02x}")).collect()
    }

    #[test]
    fn decodes_file_uris() {
        assert_eq!(percent_decode("/data/My%20File%2B1.pdf"), "/data/My File+1.pdf");
    }

    /// A Kotlin install's files folder: Recent with a created file, a working
    /// copy of a lent document and a lent one with no copy; bookmarks; settings.
    #[cfg(feature = "engine")]
    #[test]
    fn takes_over_a_kotlin_install_once() {
        use crate::backend::{AppDirs, EngineSource, Hub, Library};
        let root = std::env::temp_dir().join(format!("artefact-kotlin-import-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let files = root.join("files");
        let prefs = root.join("shared_prefs");
        std::fs::create_dir_all(files.join("Created")).unwrap();
        std::fs::create_dir_all(&prefs).unwrap();
        let created = files.join("Created").join("Combined.pdf");
        std::fs::write(&created, b"%PDF-1.4").unwrap();
        std::fs::write(files.join("Created").join("Scan 1.pdf"), b"%PDF-1.4").unwrap();
        let lent = "content://com.android.providers.downloads.documents/document/42";
        let copy_dir = files.join("Documents").join(sha12(lent));
        std::fs::create_dir_all(&copy_dir).unwrap();
        let copy = copy_dir.join("Lease.pdf");
        std::fs::write(&copy, b"%PDF-1.4").unwrap();
        let gone = "content://com.whatsapp.provider/doc/7";
        let created_uri = format!("file://{}", created.to_string_lossy().replace(' ', "%20"));
        let recent = serde_json::json!([
            { "uri": lent, "name": "Lease.pdf", "starred": true },
            { "uri": created_uri, "name": "Combined.pdf" },
            { "uri": gone, "name": "Menu.pdf", "starred": true },
        ]);
        std::fs::write(files.join("recent.json"), recent.to_string()).unwrap();
        let marks = serde_json::json!({ lent: [ { "name": "Rent", "page": 2 } ] });
        std::fs::write(files.join("bookmarks.json"), marks.to_string()).unwrap();
        std::fs::write(
            prefs.join("app.xml"),
            r#"<?xml version='1.0' encoding='utf-8' standalone='yes' ?>
<map>
    <string name="theme">Dark</string>
    <boolean name="keepScreenOn" value="true" />
    <boolean name="quickPreview" value="false" />
    <boolean name="onboarded" value="true" />
    <string name="ownerName">Ada &amp; Co</string>
</map>"#,
        )
        .unwrap();
        std::fs::write(prefs.join("tools.xml"), r#"<map><string name="author">Ada</string></map>"#).unwrap();

        let dirs = AppDirs::android(&files, None);
        let mut data = Data::new();
        data.backend = Box::new(Hub::new(EngineSource::new(Library::open(&dirs)), 0));
        let r = run(&mut data, &files, true).expect("first run imports");
        assert_eq!(r.recents, 2);
        assert_eq!(r.starred, 1);
        assert_eq!(r.created, 2);
        assert_eq!(r.bookmarks, 1);
        assert!(r.settings);
        assert_eq!(r.ties, vec![(copy.clone(), lent.to_string())]);
        assert_eq!(r.fetch, vec![gone.to_string()]);
        // Recent in the Kotlin order, the star on the lent copy.
        let docs = data.backend.library().unwrap();
        let id_of = |p: &Path| docs.iter().find(|d| data.backend.path(d.id).as_deref() == Some(p)).unwrap().id;
        assert_eq!(data.backend.recents(), vec![id_of(&copy), id_of(&created)]);
        assert!(docs.iter().find(|d| d.id == id_of(&copy)).unwrap().starred);
        assert!(data.viewer_prefs.bookmarks.iter().any(|b| b.0 == copy.to_string_lossy() && b.1 == 2 && b.2 == "Rent"));
        assert_eq!(data.theme, ThemeChoice::Dark);
        assert!(data.prefs.keep_screen_on && !data.quick_preview && data.onboarded);
        assert_eq!((data.owner_name.as_str(), data.prefs.author.as_str()), ("Ada & Co", "Ada"));
        assert!(kotlin_onboarded(&files));
        // Nothing of the Kotlin app's is gone, and a second start does nothing.
        assert!(copy.exists() && created.exists() && files.join("recent.json").exists());
        assert!(run(&mut data, &files, true).is_none());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn an_install_without_kotlin_files_is_left_alone() {
        let root = std::env::temp_dir().join(format!("artefact-kotlin-none-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let files = root.join("files");
        std::fs::create_dir_all(&files).unwrap();
        let mut data = Data::new();
        let theme = data.theme;
        let r = run(&mut data, &files, true).unwrap();
        assert_eq!((r.recents, r.created, r.settings), (0, 0, false));
        assert_eq!(data.theme, theme);
        let _ = std::fs::remove_dir_all(&root);
    }
}
