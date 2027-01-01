//! The real documents: files found in the app's folders and files opened by
//! path, each with a stable [`DocId`], plus the recents and stars, kept in
//! `library.json` in the app's state folder.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use super::{AppDirs, BackendError, DocId, DocKind, Document, Result};
use crate::mock::Stamp;

/// Ids of real files start here, clear of the mock's.
const FIRST_ID: u32 = 1001;
/// How many recents are kept.
const MAX_RECENTS: usize = 60;
/// How long Recently Deleted keeps a file (the Kotlin app's 30 days).
const RETENTION_SECS: u64 = 30 * 24 * 60 * 60;

/// A file in Recently Deleted.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Deleted {
    /// Its folder in Recently Deleted: what `restore` and `purge` take.
    pub id: String,
    pub name: String,
    /// The folder it was in.
    pub folder: String,
    pub original: PathBuf,
    pub starred: bool,
    /// Unix seconds when it goes for good.
    pub expires: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Entry {
    id: u32,
    path: PathBuf,
    #[serde(default)]
    starred: bool,
    /// Pages, once opened (0 = unknown).
    #[serde(default)]
    pages: u32,
    /// Found by a scan (false: opened by path, kept while the file exists).
    #[serde(default)]
    scanned: bool,
    /// Hidden from the lists (deleted outside the app's folders).
    #[serde(default)]
    hidden: bool,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Saved {
    next_id: u32,
    files: Vec<Entry>,
    recents: Vec<u32>,
}

struct Inner {
    saved: Saved,
    /// Listing of the last scan, newest first.
    docs: Vec<Document>,
}

/// Files the app knows, with ids, recents and stars on disk.
pub struct Library {
    dirs: AppDirs,
    file: PathBuf,
    inner: Mutex<Inner>,
}

/// What kind a file is by its extension; `None` for files the app doesn't open.
pub fn kind_of(path: &Path) -> Option<DocKind> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    Some(match ext.as_str() {
        "pdf" => DocKind::Pdf,
        "docx" | "docm" | "dotx" | "dotm" | "doc" | "dot" | "odt" | "ott" | "rtf" => DocKind::Word,
        "txt" | "md" | "markdown" => DocKind::Text,
        "xlsx" | "xlsm" | "xltx" | "xltm" | "xlsb" | "xls" | "xlt" | "ods" | "csv" | "tsv" => DocKind::Sheets,
        "pptx" | "pptm" | "potx" | "ppsx" | "ppt" => DocKind::Slides,
        _ => return None,
    })
}

impl Library {
    /// The library of `dirs`, read from its state folder and scanned.
    pub fn open(dirs: &AppDirs) -> Library {
        let file = dirs.state.join("library.json");
        let mut saved: Saved =
            std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        saved.next_id = saved.next_id.max(FIRST_ID);
        let lib = Library { dirs: dirs.clone(), file, inner: Mutex::new(Inner { saved, docs: Vec::new() }) };
        lib.rescan();
        lib
    }

    /// The folders searched.
    pub fn dirs(&self) -> &AppDirs {
        &self.dirs
    }

    /// Looks for files again and rebuilds the listing.
    pub fn rescan(&self) {
        let mut found = Vec::new();
        for dir in &self.dirs.documents {
            collect(dir, 1, &mut found);
        }
        let Ok(mut inner) = self.inner.lock() else { return };
        for path in found {
            id_for(&mut inner.saved, &path, true);
        }
        inner.docs = listing(&inner.saved);
        self.save(&inner.saved);
    }

    pub fn documents(&self) -> Vec<Document> {
        self.inner.lock().map(|i| i.docs.clone()).unwrap_or_default()
    }

    pub fn recents(&self) -> Vec<DocId> {
        let Ok(inner) = self.inner.lock() else { return Vec::new() };
        let shown: std::collections::HashSet<u32> = inner.docs.iter().map(|d| d.id.0).collect();
        inner.saved.recents.iter().filter(|r| shown.contains(r)).map(|r| DocId(*r)).collect()
    }

    pub fn touch_recent(&self, doc: DocId) {
        let Ok(mut inner) = self.inner.lock() else { return };
        let r = &mut inner.saved.recents;
        r.retain(|x| *x != doc.0);
        r.insert(0, doc.0);
        r.truncate(MAX_RECENTS);
        self.save(&inner.saved);
    }

    /// Sets the whole recents list (after the user cleared or removed some).
    pub fn set_recents(&self, list: &[DocId]) {
        let Ok(mut inner) = self.inner.lock() else { return };
        inner.saved.recents = list.iter().map(|d| d.0).take(MAX_RECENTS).collect();
        self.save(&inner.saved);
    }

    pub fn set_starred(&self, doc: DocId, starred: bool) {
        self.update(doc, |e| e.starred = starred);
    }

    /// Remembers the page count of an opened file, for the lists.
    pub fn set_pages(&self, doc: DocId, pages: u32) {
        self.update(doc, |e| e.pages = pages);
    }

    /// Registers a file opened by path and returns its id.
    pub fn add_path(&self, path: &Path) -> Result<DocId> {
        if !path.is_absolute() {
            return Err(BackendError::Failed(format!("{} is not an absolute path", path.display())));
        }
        if !path.is_file() {
            return Err(BackendError::Failed(format!("{} is not a file", path.display())));
        }
        if kind_of(path).is_none() {
            return Err(BackendError::Failed(format!("Artefact can't open {}", file_name(path))));
        }
        let Ok(mut inner) = self.inner.lock() else { return Err(BackendError::Failed("busy".into())) };
        let id = id_for(&mut inner.saved, path, false);
        if let Some(e) = inner.saved.files.iter_mut().find(|e| e.id == id) {
            e.hidden = false;
        }
        inner.docs = listing(&inner.saved);
        self.save(&inner.saved);
        Ok(DocId(id))
    }

    pub fn path(&self, doc: DocId) -> Option<PathBuf> {
        let inner = self.inner.lock().ok()?;
        inner.saved.files.iter().find(|e| e.id == doc.0).map(|e| e.path.clone())
    }

    /// Renames a file in its folder.
    pub fn rename(&self, doc: DocId, name: &str) -> Result<()> {
        let name = name.trim();
        if name.is_empty() || name.contains(['/', '\\', ':']) {
            return Err(BackendError::Failed(format!("{name} is not a file name")));
        }
        let old = self.path(doc).ok_or(BackendError::NoDocument)?;
        if old.starts_with(self.dirs.state.join("device")) {
            // A copy of a phone folder's file: the next look at the folder would
            // put the original back and drop the renamed copy.
            return Err(BackendError::Failed(
                "This file is in a folder of your phone that Artefact only reads. Rename it in the Files app.".into(),
            ));
        }
        let new = old.with_file_name(name);
        if new != old {
            if new.exists() {
                return Err(BackendError::Failed(format!("A file named {name} is already there.")));
            }
            std::fs::rename(&old, &new)
                .map_err(|e| BackendError::Failed(format!("Could not rename: {e}")))?;
        }
        self.update(doc, |e| e.path = new.clone());
        Ok(())
    }

    /// Deletes a file: one the app owns (in its state folder) moves to
    /// Recently Deleted for 30 days, as in the Kotlin app; any other file is
    /// only taken off the lists, never deleted.
    pub fn remove(&self, doc: DocId) -> Result<()> {
        let path = self.path(doc).ok_or(BackendError::NoDocument)?;
        // Incognito's copy goes for good, and the library forgets it was there.
        if is_private(&path) {
            let _ = std::fs::remove_file(&path);
            if let Ok(mut inner) = self.inner.lock() {
                inner.saved.files.retain(|e| e.id != doc.0);
                inner.saved.recents.retain(|r| *r != doc.0);
                inner.docs = listing(&inner.saved);
                self.save(&inner.saved);
            }
            return Ok(());
        }
        // A copy of a phone folder's file is not the app's to delete: it follows
        // its folder (the original stays on the phone).
        let device = self.dirs.state.join("device");
        if path.starts_with(&self.dirs.state) && !path.starts_with(self.trash()) && !path.starts_with(&device) {
            let starred = self.documents().iter().any(|d| d.id == doc && d.starred);
            let folder = path.parent().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned());
            let stamp =
                SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
            let dir = self.trash().join(format!("{stamp}-{}", doc.0));
            let fail = |e: std::io::Error| BackendError::Failed(format!("Could not delete: {e}"));
            std::fs::create_dir_all(&dir).map_err(fail)?;
            let entry = Deleted {
                id: dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                name: file_name(&path),
                folder: folder.unwrap_or_default(),
                original: path.clone(),
                starred,
                expires: stamp + RETENTION_SECS,
            };
            let json = serde_json::to_vec_pretty(&entry).map_err(|e| BackendError::Failed(e.to_string()))?;
            std::fs::write(dir.join("entry.json"), json).map_err(fail)?;
            std::fs::rename(&path, dir.join("payload")).map_err(fail)?;
            // The file left its place: the library forgets it (a new file there
            // later is a new document, not one hidden for good; a restore
            // registers it again with its star).
            if let Ok(mut inner) = self.inner.lock() {
                inner.saved.files.retain(|e| e.id != doc.0);
                inner.saved.recents.retain(|r| *r != doc.0);
                inner.docs = listing(&inner.saved);
                self.save(&inner.saved);
            }
            return Ok(());
        }
        self.update(doc, |e| e.hidden = true);
        if let Ok(mut inner) = self.inner.lock() {
            inner.saved.recents.retain(|r| *r != doc.0);
            self.save(&inner.saved);
        }
        Ok(())
    }

    fn trash(&self) -> PathBuf {
        self.dirs.state.join("Recently Deleted")
    }

    /// The files in Recently Deleted, soonest to expire first; expired ones
    /// are deleted for good on the way.
    pub fn deleted(&self) -> Vec<Deleted> {
        let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let mut out = Vec::new();
        for e in std::fs::read_dir(self.trash()).into_iter().flatten().flatten() {
            let entry: Option<Deleted> =
                std::fs::read(e.path().join("entry.json")).ok().and_then(|b| serde_json::from_slice(&b).ok());
            match entry {
                Some(d) if d.expires > now => out.push(d),
                _ => {
                    let _ = std::fs::remove_dir_all(e.path());
                }
            }
        }
        out.sort_by_key(|d| d.expires);
        out
    }

    /// Puts a file back where it was (beside it with a number if that name
    /// is taken) and returns its id.
    pub fn restore(&self, id: &str) -> Result<DocId> {
        let d = self.deleted().into_iter().find(|d| d.id == id).ok_or(BackendError::NoDocument)?;
        let dir = self.trash().join(&d.id);
        let mut target = d.original.clone();
        let mut n = 2;
        while target.exists() {
            let stem = d.original.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let ext = d.original.extension().map(|s| format!(".{}", s.to_string_lossy())).unwrap_or_default();
            target = d.original.with_file_name(format!("{stem} ({n}){ext}"));
            n += 1;
        }
        let fail = |e: std::io::Error| BackendError::Failed(format!("Could not restore: {e}"));
        if let Some(p) = target.parent() {
            std::fs::create_dir_all(p).map_err(fail)?;
        }
        std::fs::rename(dir.join("payload"), &target).map_err(fail)?;
        let _ = std::fs::remove_dir_all(&dir);
        let id = self.add_path(&target)?;
        if d.starred {
            self.set_starred(id, true);
        }
        Ok(id)
    }

    /// Deletes a file in Recently Deleted for good.
    pub fn purge(&self, id: &str) -> Result<()> {
        if id.is_empty() || id.contains(['/', '\\', '.']) {
            return Err(BackendError::NoDocument);
        }
        std::fs::remove_dir_all(self.trash().join(id)).map_err(|e| BackendError::Failed(e.to_string()))
    }

    fn update(&self, doc: DocId, f: impl FnOnce(&mut Entry)) {
        let Ok(mut inner) = self.inner.lock() else { return };
        if let Some(e) = inner.saved.files.iter_mut().find(|e| e.id == doc.0) {
            f(e);
        }
        inner.docs = listing(&inner.saved);
        self.save(&inner.saved);
    }

    fn save(&self, saved: &Saved) {
        let _ = std::fs::create_dir_all(&self.dirs.state);
        if let Ok(bytes) = serde_json::to_vec_pretty(saved) {
            // Through a temporary file, so a crash never leaves half a file.
            let tmp = self.file.with_extension("json.tmp");
            if std::fs::write(&tmp, bytes).is_ok() {
                let _ = std::fs::rename(&tmp, &self.file);
            }
        }
    }
}

/// The id of `path`, registering it when new.
fn id_for(saved: &mut Saved, path: &Path, scanned: bool) -> u32 {
    let key = normalize(path);
    if let Some(e) = saved.files.iter_mut().find(|e| normalize(&e.path) == key) {
        e.scanned |= scanned;
        return e.id;
    }
    let id = saved.next_id;
    saved.next_id += 1;
    saved.files.push(Entry { id, path: path.to_path_buf(), scanned, ..Default::default() });
    id
}

fn normalize(path: &Path) -> String {
    let s = path.to_string_lossy().replace('\\', "/");
    if cfg!(windows) { s.to_lowercase() } else { s }
}

fn file_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Files the app opens in `dir`, `depth` folders deep.
fn collect(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let Ok(t) = e.file_type() else { continue };
        let hidden =
            p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with('.') || n.starts_with("~$"));
        if hidden {
            continue;
        }
        if t.is_dir() {
            if depth > 0 {
                collect(&p, depth - 1, out);
            }
        } else if kind_of(&p).is_some() {
            out.push(p);
        }
    }
}

/// The documents of the library that exist, newest first.
/// Where Incognito's own copies of picked files are kept.
pub const PRIVATE_DIR: &str = "artefact-incognito";

pub fn is_private(path: &Path) -> bool {
    path.components().any(|c| c.as_os_str() == PRIVATE_DIR)
}

fn listing(saved: &Saved) -> Vec<Document> {
    let now = SystemTime::now();
    let mut docs: Vec<(SystemTime, Document)> = saved
        .files
        .iter()
        .filter(|e| !e.hidden)
        .filter_map(|e| {
            let meta = std::fs::metadata(&e.path).ok()?;
            let kind = kind_of(&e.path)?;
            let modified = meta.modified().unwrap_or(now);
            let minutes = now.duration_since(modified).map(|d| d.as_secs() / 60).unwrap_or(0);
            let folder = e
                .path
                .parent()
                .and_then(|p| p.file_name())
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            Some((
                modified,
                Document {
                    id: DocId(e.id),
                    name: file_name(&e.path),
                    kind,
                    pages: e.pages.max(1),
                    size_kb: (meta.len().div_ceil(1024)).min(u32::MAX as u64) as u32,
                    modified: Stamp::minutes(minutes.min(u32::MAX as u64) as u32),
                    starred: e.starred,
                    folder,
                },
            ))
        })
        .collect();
    docs.sort_by(|a, b| b.0.cmp(&a.0));
    docs.into_iter().map(|(_, d)| d).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_recents_and_stars_persist() {
        let root = std::env::temp_dir().join(format!("artefact-lib-{}", std::process::id()));
        let docs = root.join("docs");
        std::fs::create_dir_all(&docs).unwrap();
        std::fs::write(docs.join("a.pdf"), b"%PDF-1.4").unwrap();
        std::fs::write(docs.join("b.txt"), b"hi").unwrap();
        std::fs::write(docs.join("c.exe"), b"no").unwrap();
        let dirs = AppDirs { state: root.join("state"), documents: vec![docs.clone()] };
        let lib = Library::open(&dirs);
        let list = lib.documents();
        assert_eq!(list.len(), 2);
        let a = list.iter().find(|d| d.name == "a.pdf").unwrap().id;
        lib.set_starred(a, true);
        lib.touch_recent(a);
        drop(lib);
        let lib = Library::open(&dirs);
        let again = lib.documents();
        let a2 = again.iter().find(|d| d.name == "a.pdf").unwrap();
        assert_eq!(a2.id, a);
        assert!(a2.starred);
        assert_eq!(lib.recents(), vec![a]);
        lib.rename(a, "renamed.pdf").unwrap();
        assert!(docs.join("renamed.pdf").exists());
        // Outside the state folder a delete only hides the file.
        lib.remove(a).unwrap();
        assert!(docs.join("renamed.pdf").exists());
        assert!(lib.documents().iter().all(|d| d.id != a));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn app_files_go_to_recently_deleted_and_come_back_phone_copies_never() {
        let root = std::env::temp_dir().join(format!("artefact-lib-trash-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let state = root.join("files");
        let docs = state.join("Documents");
        let device = state.join("device").join("Work");
        std::fs::create_dir_all(&docs).unwrap();
        std::fs::create_dir_all(&device).unwrap();
        std::fs::write(docs.join("a.pdf"), b"%PDF-1.4").unwrap();
        std::fs::write(device.join("b.pdf"), b"%PDF-1.4").unwrap();
        let lib = Library::open(&AppDirs { state: state.clone(), documents: vec![docs.clone()] });
        let a = lib.documents().iter().find(|d| d.name == "a.pdf").unwrap().id;
        let b = lib.add_path(&device.join("b.pdf")).unwrap();
        lib.set_starred(a, true);
        lib.touch_recent(a);
        // The app's own file moves to Recently Deleted, star remembered.
        lib.remove(a).unwrap();
        assert!(!docs.join("a.pdf").exists());
        assert!(lib.recents().is_empty());
        let gone = lib.deleted();
        assert_eq!(gone.len(), 1);
        assert!(gone[0].starred);
        // Restored where it was, with its star.
        let a = lib.restore(&gone[0].id).unwrap();
        assert!(docs.join("a.pdf").exists());
        assert!(lib.documents().iter().any(|d| d.id == a && d.starred));
        assert!(lib.deleted().is_empty());
        // A restore never writes over a file that took the name meanwhile.
        lib.remove(a).unwrap();
        std::fs::write(docs.join("a.pdf"), b"new").unwrap();
        let id = lib.deleted()[0].id.clone();
        lib.restore(&id).unwrap();
        assert_eq!(std::fs::read(docs.join("a.pdf")).unwrap(), b"new");
        assert!(docs.join("a (2).pdf").exists());
        // The new file at the old place is listed (not hidden with the deleted one).
        lib.rescan();
        assert!(lib.documents().iter().any(|d| d.name == "a.pdf"));
        // Purged for good.
        let a2 = lib.add_path(&docs.join("a (2).pdf")).unwrap();
        lib.remove(a2).unwrap();
        let id = lib.deleted()[0].id.clone();
        lib.purge(&id).unwrap();
        assert!(lib.deleted().is_empty());
        // A phone folder's copy is only taken off the lists, and never renamed.
        assert!(lib.rename(b, "c.pdf").is_err());
        lib.remove(b).unwrap();
        assert!(device.join("b.pdf").exists());
        assert!(lib.documents().iter().all(|d| d.id != b));
        let _ = std::fs::remove_dir_all(&root);
    }
}
