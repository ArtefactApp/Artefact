//! What a finished tool hands back: the file kept in the app's documents (so
//! Files lists it), a copy in Downloads, and a toast with "Open".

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

/// Where a tool writes: a free name in the app's documents, else the temp
/// folder (a desktop without a data folder, a test).
pub fn out_path(data: &Data, stem: &str, ext: &str) -> PathBuf {
    let dir = data
        .data_dir
        .as_ref()
        .map(|d| d.join("Documents"))
        .filter(|d| std::fs::create_dir_all(d).is_ok())
        .unwrap_or_else(std::env::temp_dir);
    job::free_path(&dir, stem, ext)
}

/// The name a path ends in.
pub fn name_of(path: &Path) -> String {
    path.file_name().map_or_else(|| crate::i18n::tr("tools_export_document").into(), |n| n.to_string_lossy().into_owned())
}

/// "Saved as X.pdf in Downloads (1.2 MB)".
fn saved_line(name: &str, bytes: u64) -> String {
    let kb = ((bytes + 512) / 1024).max(1).min(u32::MAX as u64) as u32;
    crate::i18n::trf("msg_saved_downloads_size", &[&name, &size_text(kb)])
}

/// Takes `path` into the library: its id, when the backend knows the kind.
pub fn keep(data: &mut Data, path: &Path) -> Option<DocId> {
    let id = data.backend.add_path(path).ok();
    data.backend.rescan();
    id
}

/// Delivers the written file at `path`: into Downloads and the library, then
/// says so with "Open". Returns its document id.
pub fn file(ctx: &mut Context, data: &mut Data, path: &Path) -> Option<DocId> {
    let bytes = std::fs::metadata(path).map_or(0, |m| m.len());
    let name = name_of(path);
    let id = keep(data, path);
    let Some(shown) = host::save_download(ctx, data.data_dir.as_deref(), path, &name) else {
        ctx.toast(Some(Icon::Warning), crate::i18n::tr("files_error_save_downloads"));
        return id;
    };
    let pdf = host::mime_of(&name) == "application/pdf";
    let opens = match id {
        Some(id) if pdf => Opens::Doc(id),
        _ => Opens::File(path.to_path_buf(), name),
    };
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = Some(opens);
    ctx.toast_with_action(Some(Icon::Check), saved_line(&shown, bytes), crate::i18n::tr("common_open"), OPEN);
    id
}

/// Opens what the last toast offered, when its button was tapped. Called once
/// a frame, whichever screen is up.
pub fn poll(ctx: &mut Context, data: &mut Data) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_name_and_size() {
        assert_eq!(saved_line("a.pdf", 2 * 1024 * 1024), "Saved as a.pdf in Downloads (2.0 MB)");
        assert_eq!(saved_line("a.txt", 3), "Saved as a.txt in Downloads (1 KB)");
    }
}
