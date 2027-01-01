//! What a finished tool hands back: the file kept in the library (so Files,
//! Home and Recent list it at once), a copy in Downloads where the user can
//! find it outside the app, and a toast that says where, with "Open".
//!
//! Where the file is written ([`out_path`]):
//! - Android: the app's documents (`files/Documents`, what the library
//!   lists), and a copy goes to the phone's Downloads through MediaStore.
//! - Desktop: straight into the user's Downloads folder (one of the folders
//!   the library lists), so there is one file, not two.
//! - No data folder (tests, captures): the temp folder.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rust_glass::prelude::*;

use super::common::size_text;
use super::job;
use crate::host::{self, Hand};
use crate::mock::{Data, DocId};

/// The id of the toast's "Open" button.
const OPEN: &str = "tool open";

/// What "Open" opens.
enum Opens {
    Doc(DocId),
    File(PathBuf, String),
}

static LAST: Mutex<Option<Opens>> = Mutex::new(None);

/// Files written by screens that have no hold of the app's data (Pages'
/// extract, the viewer's attachments and highlights), delivered next frame.
static LATER: Mutex<Vec<(PathBuf, String)>> = Mutex::new(Vec::new());

/// Delivers a copy of `path` (written somewhere passing, such as `share/`)
/// on the next frame: kept with the app's documents under its own name (a
/// free one), listed, a copy in Downloads on a phone, and a toast with Open.
pub fn copy_later(path: PathBuf) {
    let name = name_of(&path);
    copy_later_as(path, name);
}

/// [`copy_later`] under the name `name` (made free where it lands).
pub fn copy_later_as(path: PathBuf, name: String) {
    LATER.lock().unwrap_or_else(|e| e.into_inner()).push((path, name));
}

/// The folder a tool writes into (see the module docs).
pub fn out_dir(data: &Data) -> PathBuf {
    let Some(base) = data.data_dir.as_ref() else { return std::env::temp_dir() };
    if !host::ANDROID
        && let Some(dir) = host::downloads_dir().filter(|d| std::fs::create_dir_all(d).is_ok())
    {
        return dir;
    }
    let dir = base.join("Documents");
    if std::fs::create_dir_all(&dir).is_ok() { dir } else { std::env::temp_dir() }
}

/// Where a tool writes: a free name (never over a file that is there) in
/// [`out_dir`].
pub fn out_path(data: &Data, stem: &str, ext: &str) -> PathBuf {
    job::free_path(&out_dir(data), stem, ext)
}

/// The name a path ends in.
pub fn name_of(path: &Path) -> String {
    path.file_name().map_or_else(|| crate::i18n::tr("tools_export_document").into(), |n| n.to_string_lossy().into_owned())
}

/// "Saved as X.pdf in Downloads (1.2 MB)".
fn saved_line(name: &str, bytes: u64) -> String {
    crate::i18n::trf("msg_saved_downloads_size", &[&name, &size_text(kb_of(bytes))])
}

fn kb_of(bytes: u64) -> u32 {
    ((bytes + 512) / 1024).max(1).min(u32::MAX as u64) as u32
}

/// Takes `path` into the library, listed at once and first in Recent: its
/// id, when the library opens that kind of file.
pub fn keep(data: &mut Data, path: &Path) -> Option<DocId> {
    data.adopt_file(path, true)
}

/// The file is already in the desktop's Downloads (no copy needed).
fn in_downloads(path: &Path) -> bool {
    !host::ANDROID && host::downloads_dir().is_some_and(|d| path.parent() == Some(d.as_path()))
}

/// A copy of `path` in the phone's Downloads (through MediaStore), where the
/// person finds it outside the app: the name it is shown under, `None` when it
/// failed. A desktop's file is already in a folder of the person's own.
pub fn downloads_copy(ctx: &mut Context, data: &Data, path: &Path) -> Option<String> {
    let name = name_of(path);
    if !host::ANDROID {
        return Some(name);
    }
    host::save_download(ctx, data.data_dir.as_deref(), path, &name)
}

/// Delivers the written file at `path`: into the library and Recent, a copy
/// in Downloads on a phone, then says where with "Open". Returns its
/// document id.
pub fn file(ctx: &mut Context, data: &mut Data, path: &Path) -> Option<DocId> {
    let bytes = std::fs::metadata(path).map_or(0, |m| m.len());
    let name = name_of(path);
    let id = keep(data, path);
    let line = if in_downloads(path) {
        saved_line(&name, bytes)
    } else if data.data_dir.is_none() {
        // A test or a capture: the temp folder is nowhere to point at.
        format!("Saved as {name} ({})", size_text(kb_of(bytes)))
    } else if !host::ANDROID {
        let folder = path.parent().and_then(|p| p.file_name()).map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        format!("Saved as {name} in {folder} ({})", size_text(kb_of(bytes)))
    } else {
        match downloads_copy(ctx, data, path) {
            Some(shown) => saved_line(&shown, bytes),
            // Kept in the app (Files lists it) even when Downloads refused the copy.
            None => format!("Saved as {name} in Artefact\u{2019}s files. Couldn\u{2019}t copy it to Downloads."),
        }
    };
    let opens = match id {
        Some(id) => Opens::Doc(id),
        None => Opens::File(path.to_path_buf(), name),
    };
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = Some(opens);
    ctx.toast_with_action(Some(Icon::Check), line, crate::i18n::tr("common_open"), OPEN);
    id
}

/// Opens what the last toast offered, when its button was tapped. Called once
/// a frame, whichever screen is up.
pub fn poll(ctx: &mut Context, data: &mut Data) {
    let later = std::mem::take(&mut *LATER.lock().unwrap_or_else(|e| e.into_inner()));
    for (from, name) in later {
        let (stem, ext) = match name.rsplit_once('.') {
            Some((s, e)) => (s.to_string(), e.to_string()),
            None => (name.clone(), String::new()),
        };
        let to = out_path(data, &stem, &ext);
        match std::fs::copy(&from, &to) {
            Ok(_) => {
                file(ctx, data, &to);
            }
            Err(e) => {
                log::warn!("deliver {}: {e}", from.display());
                ctx.toast(Some(Icon::Warning), "The file couldn\u{2019}t be saved. Is the phone full?");
            }
        }
    }
    if !ctx.toast_taken(OPEN) {
        return;
    }
    match LAST.lock().unwrap_or_else(|e| e.into_inner()).take() {
        Some(Opens::Doc(id)) => host::push_go(format!("doc:{}", id.0)),
        Some(Opens::File(path, name)) => {
            host::hand_file(ctx, data.data_dir.as_deref(), &path, &name, Hand::OpenWith)
        }
        None => {}
    }
}

/// Offers "Open" on the next toast for a document already in the library
/// (a copy another screen wrote and kept).
pub fn offer_open(ctx: &mut Context, id: DocId, line: impl Into<String>) {
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = Some(Opens::Doc(id));
    ctx.toast_with_action(Some(Icon::Check), line.into(), crate::i18n::tr("common_open"), OPEN);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_name_and_size() {
        assert_eq!(saved_line("a.pdf", 2 * 1024 * 1024), "Saved as a.pdf in Downloads (2.0 MB)");
        assert_eq!(saved_line("a.txt", 3), "Saved as a.txt in Downloads (1 KB)");
    }

    #[test]
    fn output_never_overwrites_and_is_listed_at_once() {
        let root = std::env::temp_dir().join(format!("artefact-deliver-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let mut data = Data::new();
        let first = job::free_path(&root, "Report_compressed", "pdf");
        std::fs::write(&first, b"%PDF-1.4").unwrap();
        let second = job::free_path(&root, "Report_compressed", "pdf");
        assert_ne!(first, second);
        assert_eq!(name_of(&second), "Report_compressed (2).pdf");
        std::fs::write(&second, b"%PDF-1.4").unwrap();
        let id = keep(&mut data, &second).expect("kept");
        // Listed this frame, first in Recent, and the library is read again next frame.
        assert!(data.doc(id).is_some());
        assert_eq!(data.recents.first(), Some(&id));
        assert!(data.pull_library);
        let _ = std::fs::remove_dir_all(&root);
    }
}
