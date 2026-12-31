//! Leaving a document with changes: Save, Discard Changes or Cancel. Shared
//! by the screens that edit one.

use rust_glass::input::Key;
use rust_glass::prelude::*;
use rust_glass::widgets::dialog::alert;

use crate::backend::{Backend, Fetch, Ticket};
use crate::mock::DocId;

#[derive(Default)]
pub struct Leave {
    asking: bool,
    saving: Option<Ticket>,
}

/// The engine holds changes the file does not.
pub fn unsaved(be: &mut dyn Backend, doc: DocId) -> bool {
    matches!(be.info(doc), Fetch::Ready(i) if i.dirty)
}

impl Leave {
    /// Back was asked. True when the screen may go now; else it asks first.
    /// `pending` is a change not yet with the engine.
    pub fn back(&mut self, be: &mut dyn Backend, doc: DocId, pending: bool) -> bool {
        if self.saving.is_some() {
            return false;
        }
        self.asking = pending || unsaved(be, doc);
        !self.asking
    }

    /// The system's Back, which nothing else took, while there are changes.
    /// Call it last in the screen, or the shell leaves without asking.
    pub fn taken(&mut self, ctx: &mut Context, be: &mut dyn Backend, doc: DocId, pending: bool) -> bool {
        !self.asking && (pending || unsaved(be, doc)) && ctx.input.take_key(Key::Escape)
    }

    /// Draws the question. True once the screen should go.
    pub fn show(&mut self, ctx: &mut Context, be: &mut dyn Backend, doc: DocId) -> bool {
        if let Some(t) = self.saving {
            match be.take_done(t) {
                None => ctx.request_repaint(),
                Some(Ok(_)) => {
                    self.saving = None;
                    ctx.haptic(Feel::Confirm);
                    return true;
                }
                Some(Err(e)) => {
                    self.saving = None;
                    ctx.toast(Some(Icon::Warning), format!("Could not save: {e}"));
                }
            }
            return false;
        }
        let picked = alert(
            ctx,
            Id::new("leave document"),
            &mut self.asking,
            "Save Changes?",
            "This document has changes that are not saved yet.",
            &["Cancel", "Discard Changes", "Save"],
        );
        match picked {
            Some(1) => {
                be.close(doc, true);
                true
            }
            Some(2) => {
                self.saving = Some(be.save(doc));
                false
            }
            _ => false,
        }
    }
}
