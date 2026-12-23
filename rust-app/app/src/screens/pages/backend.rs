//! What the Pages screen asks of a document, as a small trait of its own.
//!
//! The shapes here are those of `crate::backend` (`DocInfo`, `PageInfo`,
//! `ThumbKey`, `PageOp`, `Ticket`, `Fetch`) cut down to what a page grid
//! uses, so wiring the real backend is `impl PageBackend for dyn Backend`
//! and nothing in the screen changes. Until then [`super::stub`] answers.
//!
//! The model is the backend contract's: nothing blocks the frame. `info` is
//! asked every frame and is `Pending` until the document is open; thumbnails
//! are posted as the list of what is wanted now (most wanted first, replacing
//! the last list) and taken when finished; an edit returns a [`Ticket`] and
//! `take_done` gives its result once. Pages are 0-based, sizes are PDF points
//! after rotation.

use std::path::PathBuf;
use std::sync::Arc;

use crate::mock::DocId;

/// One page: its displayed size in points (after rotation).
#[derive(Clone, Debug, PartialEq)]
pub struct PageInfo {
    pub width: f32,
    pub height: f32,
    /// The page label, else the 1-based number.
    pub label: String,
    /// 0, 90, 180 or 270.
    pub rotation: u16,
}

/// An open document, as far as the grid cares.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DocInfo {
    pub pages: Vec<PageInfo>,
    /// Bumped by every change: thumbnails are keyed on it.
    pub generation: u64,
    /// What Undo and Redo would do, if anything.
    pub undo: Option<String>,
    pub redo: Option<String>,
    /// Why the pages can't be rearranged (permissions), if they can't.
    pub read_only: Option<String>,
}

/// A whole page fitted in `max_side` pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ThumbKey {
    pub page: u32,
    pub max_side: u32,
    pub generation: u64,
}

/// Straight RGBA8 pixels, row-major, ready for `ctx.add_image`.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl std::fmt::Debug for Image {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Image({}x{})", self.width, self.height)
    }
}

/// A change to the pages of a PDF.
#[derive(Clone, Debug, PartialEq)]
pub enum PageOp {
    /// Degrees: -90, 90 or 180.
    Rotate { pages: Vec<u32>, degrees: i32 },
    Delete { pages: Vec<u32> },
    /// Move page `from` so it ends up at index `to` (both 0-based, `to` in
    /// the order after the move).
    Move { from: u32, to: u32 },
    /// A blank page at index `at` (0 = before the first).
    InsertBlank { at: u32 },
    /// Every page of another file at index `at`.
    InsertFile { path: PathBuf, at: u32 },
    /// Copies these pages into a new PDF at `out`.
    Extract { pages: Vec<u32>, out: PathBuf },
}

impl PageOp {
    /// What Undo calls the change, and a toast says it did.
    pub fn name(&self) -> &'static str {
        match self {
            PageOp::Rotate { .. } => "Rotate pages",
            PageOp::Delete { .. } => "Delete pages",
            PageOp::Move { .. } => "Move page",
            PageOp::InsertBlank { .. } => "Insert page",
            PageOp::InsertFile { .. } => "Insert pages",
            PageOp::Extract { .. } => "Extract pages",
        }
    }
}

/// An edit in flight; [`PageBackend::take_done`] gives its result.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Ticket(pub u64);

/// The state of a query: ask again next frame while `Pending`.
#[derive(Clone, Debug, PartialEq)]
pub enum Fetch<T> {
    Pending,
    Ready(T),
    Failed(String),
}

/// What the Pages screen needs from documents.
pub trait PageBackend {
    /// Moves finished work in; once a frame. True when something arrived.
    fn poll(&mut self) -> bool;
    /// Work is in flight: keep repainting.
    fn busy(&self) -> bool;
    /// The document's info; opens it on first call.
    fn info(&mut self, doc: DocId) -> Fetch<Arc<DocInfo>>;
    /// The thumbnails wanted now, most wanted first. Replaces the last list:
    /// thumbnails not asked for any more are skipped.
    fn request_thumbnails(&mut self, doc: DocId, wanted: &[ThumbKey]);
    /// Finished thumbnails (each given once); `None` when drawing failed.
    fn take_thumbnails(&mut self, doc: DocId) -> Vec<(ThumbKey, Option<Image>)>;
    /// Changes the pages.
    fn page_op(&mut self, doc: DocId, op: PageOp) -> Ticket;
    fn undo(&mut self, doc: DocId) -> Ticket;
    fn redo(&mut self, doc: DocId) -> Ticket;
    /// The result of an edit, once. `None` while it runs.
    fn take_done(&mut self, ticket: Ticket) -> Option<Result<String, String>>;
}
