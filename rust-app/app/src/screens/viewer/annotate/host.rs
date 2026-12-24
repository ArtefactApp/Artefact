//! What the annotation tools need from the viewer and from the backend, as
//! two small traits. The viewer's canvas implements [`PageMap`] (where pages
//! are on screen); the backend implements [`EditHost`] (the annotations,
//! form fields and signatures of the open document). Nothing else of the
//! viewer or the backend is known here.

use std::ops::Range;
use std::sync::Arc;

use rust_glass::prelude::*;

use super::model::*;
use crate::backend::Backend;

/// Where the pages of the document are on screen right now. Pages are in
/// PDF points, the origin at the top left, y down; on screen they are
/// scaled by [`PageMap::scale`] and placed at [`PageMap::page_rect`]. A page
/// is shown upright (rotation is applied on both sides).
pub trait PageMap {
    fn page_count(&self) -> usize;

    /// The page's size in points.
    fn page_size(&self, page: usize) -> Vec2;

    /// Where the page is on screen (it may reach past the view), or `None`
    /// while it has no place.
    fn page_rect(&self, page: usize) -> Option<Rect>;

    /// The pages that are at least partly in the view.
    fn visible(&self) -> Range<usize>;

    /// The part of the screen that shows pages: tools take input only there.
    fn view(&self) -> Rect;

    /// The page `tile` shows the current state of the document: the tiles
    /// have caught up with the last edit, so a mark drawn by hand for the
    /// time between can go. Pages whose tiles are not known to the map say
    /// `true`.
    fn up_to_date(&self, _page: usize) -> bool {
        true
    }

    // ----- provided

    /// Screen points per page point.
    fn scale(&self, page: usize) -> f32 {
        match (self.page_rect(page), self.page_size(page)) {
            (Some(r), s) if s.x > 0.0 => r.width() / s.x,
            _ => 1.0,
        }
    }

    /// The page under a screen point.
    fn page_at(&self, p: Vec2) -> Option<usize> {
        self.visible().find(|&i| self.page_rect(i).is_some_and(|r| r.contains(p)))
    }

    /// Where a page point lies on screen.
    fn to_screen(&self, page: usize, p: Vec2) -> Vec2 {
        match self.page_rect(page) {
            Some(r) => r.min + p * self.scale(page),
            None => p,
        }
    }

    /// The page point under a screen point.
    fn to_page(&self, page: usize, s: Vec2) -> Vec2 {
        match self.page_rect(page) {
            Some(r) => (s - r.min) / self.scale(page).max(1e-6),
            None => s,
        }
    }

    /// Where a rectangle of a page lies on screen.
    fn rect_to_screen(&self, page: usize, r: Rect) -> Rect {
        Rect { min: self.to_screen(page, r.min), max: self.to_screen(page, r.max) }
    }

    /// `p` on `page`, held inside the page (for a finger that left it).
    fn clamp_to_page(&self, page: usize, s: Vec2) -> Vec2 {
        let size = self.page_size(page);
        let p = self.to_page(page, s);
        vec2(p.x.clamp(0.0, size.x), p.y.clamp(0.0, size.y))
    }
}

/// The open document's annotations, form fields and signatures. Lists are
/// cheap shared handles: ask every frame; a host that is still fetching
/// returns what it had. A change shows in [`EditHost::generation`].
pub trait EditHost {
    /// Reads the document's state from the backend, once a frame before the
    /// canvas. A host that keeps its own state does nothing.
    fn sync(&mut self, _backend: &mut dyn Backend) {}

    /// Sends what the user did since the last frame to the backend, once a
    /// frame after the chrome.
    fn flush(&mut self, _backend: &mut dyn Backend) {}

    /// What went wrong since last asked, as sentences for a toast.
    fn take_messages(&mut self) -> Vec<String> {
        Vec::new()
    }

    /// Bumped by every change of the document.
    fn generation(&self) -> u64;

    /// The document allows annotating (permissions, not a read-only kind).
    fn can_annotate(&self) -> bool {
        true
    }

    /// The document allows filling forms.
    fn can_fill_forms(&self) -> bool {
        true
    }

    /// Why nothing can be changed, if so.
    fn read_only(&self) -> Option<String> {
        None
    }

    /// Whether the tiles of the pages already show every annotation. When
    /// `false` the overlay draws them, as [`MemoryHost`](super::MemoryHost)
    /// does.
    fn tiles_show_annotations(&self) -> bool {
        true
    }

    /// Whether the tiles show this annotation: a host that keeps some
    /// itself (replies, the marks of Fill & Sign) says no for those, and the
    /// overlay draws them.
    fn tiles_show(&self, _a: &Annot) -> bool {
        self.tiles_show_annotations()
    }

    /// Whether a new annotation of `kind` will be in the tiles once added
    /// (so a hand drawn copy bridges the time until then).
    fn tiles_will_show(&self, _kind: Kind) -> bool {
        self.tiles_show_annotations()
    }

    /// The name that goes on new annotations.
    fn set_author(&mut self, _name: &str) {}

    // ----- annotations

    /// Every annotation, page by page, in the order of their indexes.
    fn annots(&mut self) -> Shared<Annot>;
    /// Adds `annot` (its `id.index` is ignored).
    fn add(&mut self, annot: Annot);

    /// Adds a voice comment: the icon at `at` on `page` (0-based), the sound a
    /// 16-bit PCM WAV file. False when the host keeps no sound annotations.
    fn add_sound(&mut self, _page: usize, _at: Vec2, _path: &std::path::Path) -> bool {
        false
    }
    /// Replies to the annotation `to`.
    fn reply(&mut self, to: AnnotId, text: &str, author: &str);
    fn edit(&mut self, id: AnnotId, edit: Edit);
    fn delete(&mut self, id: AnnotId);
    fn undo(&mut self);
    fn redo(&mut self);
    /// What undo would do ("Add text"), if anything.
    fn undo_label(&self) -> Option<String>;
    fn redo_label(&self) -> Option<String>;

    /// The glyphs of a page, `None` while they load.
    fn page_glyphs(&mut self, page: usize) -> Option<Arc<PageGlyphs>>;

    /// Rubs out the saved ink of `page` under the path of an eraser (page
    /// points). `true` when an answer follows through [`Self::take_erased`].
    fn erase_ink(&mut self, _page: usize, _path: &[Vec2], _radius: f32) -> bool {
        false
    }
    /// The answers to [`Self::erase_ink`], oldest first: whether saved ink
    /// was rubbed out.
    fn take_erased(&mut self) -> Vec<bool> {
        Vec::new()
    }

    // ----- forms

    fn fields(&mut self) -> Shared<Field>;
    fn set_field(&mut self, name: &str, value: FieldValue);
    /// Clears every field.
    fn reset_form(&mut self);
    /// Looks for places to fill in on a flat form; returns how many.
    fn detect_fields(&mut self) -> usize {
        0
    }

    // ----- voice comments

    /// The recording of the voice comment `id` as a WAV file: `None` while it
    /// is being written, `Err` when it can't be played.
    fn sound_file(&mut self, _id: AnnotId) -> Option<Result<std::path::PathBuf, String>> {
        Some(Err("This recording can\u{2019}t be played.".into()))
    }

    // ----- signatures

    /// The signatures' checks are final (trusted signers have been taken in).
    fn signatures_settled(&mut self) -> bool {
        true
    }

    /// The signature fields of the document.
    fn signatures(&mut self) -> Shared<SigInfo>;
    /// The digital IDs on the device.
    fn digital_ids(&mut self) -> Shared<DigitalId>;
    /// Starts signing; an `Err` is a refusal at once. The document is saved
    /// by the backend. The outcome comes from [`Self::sign_result`].
    fn sign(&mut self, request: &SignRequest) -> Result<(), String>;
    /// How the last signing ended, once.
    fn sign_result(&mut self) -> Option<Result<(), String>>;
    /// Makes a self-signed ID.
    fn create_id(
        &mut self,
        name: &str,
        email: &str,
        organisation: &str,
        password: &str,
    ) -> Result<(), String>;
    fn remove_id(&mut self, index: usize);
    /// The app's files folder, where digital IDs are kept.
    fn set_data_dir(&mut self, _dir: Option<std::path::PathBuf>) {}
    /// Keeps the digital ID file `path` once `password` opens it.
    fn add_id_file(&mut self, _path: &std::path::Path, _password: &str) -> Result<(), String> {
        Err("Digital IDs can't be added here.".into())
    }
    fn set_trusted(&mut self, field: &str, trusted: bool);
    /// The saved signature (`initials == false`) or initials.
    fn scribble(&self, initials: bool) -> Option<Scribble>;
    fn set_scribble(&mut self, initials: bool, scribble: Option<Scribble>);
}
