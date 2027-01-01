//! The folders of the phone the user added: their documents join the library,
//! under the folder's name.

use std::sync::atomic::{AtomicBool, Ordering};

use rust_glass::prelude::*;

use crate::mock::Data;

/// Call every frame where the folders show: looks through them once a run and
/// takes in what a look found.
pub fn sync(ctx: &mut Context, data: &mut Data) {
    static SCANNED: AtomicBool = AtomicBool::new(false);
    if !SCANNED.swap(true, Ordering::Relaxed) {
        crate::host::scan_folders(ctx);
    }
    let Some(found) = crate::host::take_folder_files() else { return };
    let mut names: Vec<String> = Vec::new();
    let mut added = Vec::new();
    for (path, folder) in &found {
        if let Ok(id) = data.backend.add_path(path) {
            added.push((id, folder.clone()));
        }
        if !names.contains(folder) {
            names.push(folder.clone());
        }
    }
    data.backend.rescan();
    for (id, folder) in &added {
        if let Some(d) = data.documents.iter_mut().find(|d| d.id == *id) {
            d.folder = folder.clone();
        }
    }
    data.device_files = added;
    data.pull_library = true;
    names.sort();
    data.phone_folders = names;
    ctx.request_repaint();
}
