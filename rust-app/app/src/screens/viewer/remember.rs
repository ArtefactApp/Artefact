//! What the viewer keeps between sessions: Reading Mode (on or off for the
//! document, the text size, Night Mode) and where Read aloud was left for
//! each document. It lives in [`crate::mock::ViewerPrefs`], saved by the store.

use super::{aloud, set_view, State, View};
use crate::mock::{Data, DocId};

/// The viewer's side of it.
#[derive(Default)]
pub struct Mem {
    applied: bool,
    /// Where Read aloud was left in this document, for the next start.
    place: Option<[u32; 3]>,
}

pub(super) fn key(data: &Data, doc: DocId) -> String {
    match data.backend.path(doc) {
        Some(p) => p.to_string_lossy().into_owned(),
        None => data.doc(doc).map(|d| d.name.clone()).unwrap_or_default(),
    }
}

/// Called every frame the document is open: puts the remembered choices on the
/// viewer the first time, then keeps them current.
pub(super) fn sync(state: &mut State, data: &mut Data, doc: DocId) {
    let k = key(data, doc);
    if !state.remember.applied {
        state.remember.applied = true;
        let p = &data.viewer_prefs;
        state.night = p.night;
        if p.reading_size > 0.0 {
            state.reading.set_size(p.reading_size);
        }
        if p.reading_docs.contains(&k) && state.view != View::Reading {
            set_view(state, true, None);
        }
    }
    let p = &mut data.viewer_prefs;
    p.night = state.night;
    p.reading_size = state.reading.size();
    let on = state.view == View::Reading;
    match (on, p.reading_docs.iter().position(|d| *d == k)) {
        (true, None) => p.reading_docs.push(k.clone()),
        (false, Some(i)) => {
            p.reading_docs.remove(i);
        }
        _ => {}
    }
    if let Some(a) = state.aloud.as_ref().filter(|a| !a.is_selection()) {
        let at = p.aloud_pos.iter().position(|(d, _)| *d == k);
        match (a.position(), at) {
            (Some(pos), Some(i)) => p.aloud_pos[i].1 = pos,
            (Some(pos), None) => p.aloud_pos.push((k.clone(), pos)),
            (None, Some(i)) => {
                p.aloud_pos.remove(i);
            }
            _ => {}
        }
    }
    state.remember.place = p.aloud_pos.iter().find(|(d, _)| *d == k).map(|(_, v)| *v);
    // Keep the saved list short.
    p.aloud_pos.truncate(200);
    p.reading_docs.truncate(200);
}

/// A new Read aloud: from the remembered place if there is one, else this page.
pub(super) fn aloud_new(state: &State) -> aloud::Aloud {
    match state.remember.place {
        Some(p) => aloud::Aloud::resume(p),
        None => aloud::Aloud::new(state.page(), None),
    }
}
