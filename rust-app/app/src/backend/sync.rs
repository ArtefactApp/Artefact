//! Keeps the app's lists (`data.documents`, `data.recents`) and a real
//! backend's library in step, so the screens can go on editing `data` as they
//! do: a star, a rename, a removal or a change to the recents is passed to the
//! backend (and so to disk) on the next frame.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use super::DocId;
use crate::mock::Data;

/// What was last given to (or taken from) the backend.
#[derive(Default)]
pub struct LibrarySync {
    /// The backend has a library of its own (the engine); off for the mock.
    active: bool,
    fingerprint: u64,
    docs: Vec<(DocId, String, bool)>,
    recents: Vec<DocId>,
}

impl LibrarySync {
    /// The backend has a library of its own (a real one).
    pub fn active(&self) -> bool {
        self.active
    }

    /// Takes the backend's documents and recents into `data`. The mock has
    /// no library of its own, so `data` keeps its fake documents.
    pub fn pull(&mut self, data: &mut Data) {
        self.active = false;
        if let Some(docs) = data.backend.library() {
            data.documents = docs;
            data.recents = data.backend.recents();
            self.active = true;
            // Incognito's own files are in no list.
            let backend = &data.backend;
            let secret = |d: &crate::mock::Document| backend.path(d.id).is_some_and(|p| super::library::is_private(&p));
            let (private, listed): (Vec<_>, Vec<_>) = std::mem::take(&mut data.documents).into_iter().partition(secret);
            data.recents.retain(|r| !private.iter().any(|d| d.id == *r));
            data.documents = listed;
            data.private = private;
            // The app's own files (made by its tools, scans, copies of what other
            // apps lent, the Kotlin app's working copies) are one group, whatever
            // folder inside the app they sit in.
            if let Some(own) = data.data_dir.clone() {
                let device = own.join("device");
                let backend = &data.backend;
                for d in &mut data.documents {
                    if backend.path(d.id).is_some_and(|p| p.starts_with(&own) && !p.starts_with(&device)) {
                        d.folder = crate::screens::files::APP_FOLDER.to_string();
                    }
                }
            }
            for (id, folder) in &data.device_files {
                if let Some(d) = data.documents.iter_mut().find(|d| d.id == *id) {
                    d.folder = folder.clone();
                }
            }
        }
        self.remember(data);
    }

    /// Passes what the screens changed in `data` to the backend. Cheap when
    /// nothing changed (a hash of the lists, no allocation).
    pub fn push(&mut self, data: &mut Data) {
        if !self.active {
            return;
        }
        let fp = fingerprint(data);
        if fp == self.fingerprint {
            return;
        }
        for (id, name, starred) in std::mem::take(&mut self.docs) {
            match data.documents.iter_mut().find(|d| d.id == id) {
                None => {
                    let _ = data.backend.remove(id);
                }
                Some(d) => {
                    if d.name != name && data.backend.rename(id, &d.name).is_err() {
                        // Refused (open, or a name already there): undo it.
                        d.name = name;
                    }
                    if d.starred != starred {
                        data.backend.set_starred(id, d.starred);
                    }
                }
            }
        }
        if data.recents != self.recents {
            data.backend.set_recents(&data.recents);
        }
        self.remember(data);
    }

    fn remember(&mut self, data: &Data) {
        self.docs = data.documents.iter().map(|d| (d.id, d.name.clone(), d.starred)).collect();
        self.recents = data.recents.clone();
        self.fingerprint = fingerprint(data);
    }
}

fn fingerprint(data: &Data) -> u64 {
    let mut h = DefaultHasher::new();
    for d in &data.documents {
        d.id.hash(&mut h);
        d.name.hash(&mut h);
        d.starred.hash(&mut h);
    }
    data.recents.hash(&mut h);
    h.finish()
}
