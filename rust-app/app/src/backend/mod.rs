//! Everything a screen needs from documents, behind one trait.
//!
//! Screens never call the engine. They call [`Backend`] through
//! `data.backend` (a `Box<dyn Backend>` in [`crate::mock::Data`]):
//!
//! - [`MockBackend`]: fake documents whose pages are drawn (a heading, lines
//!   of text, a picture block), deterministic, no files. The default, and what
//!   captures use.
//! - [`EngineBackend`]: the real engine (`engine/mobile`, crate
//!   `artefact-mobile`), called directly on worker threads (feature `engine`).
//!
//! Units: PDF points, origin at the top left of the displayed page, y down;
//! pages are 0-based.
//!
//! The model is immediate mode. Nothing blocks the frame:
//! - Queries (`info`, `page_text`, `annotations`, `sheet_cells`...) return a
//!   [`Fetch`]: `Pending` on the first call (the work starts), then `Ready`
//!   from the cache on later calls. Ask every frame; the cache is cleared for a
//!   document whenever its `generation` changes (after every edit).
//! - Pixels: post the tiles you want each frame with
//!   [`Backend::request_tiles`] (most wanted first; it replaces the last
//!   list, so tiles no longer wanted are skipped), and take finished ones with
//!   [`Backend::take_tiles`]. Thumbnails the same way.
//! - Edits (`add_annotation`, `save`, `set_cell`...) return a [`Ticket`];
//!   [`Backend::take_done`] gives its result once. The document's info and
//!   caches refresh by themselves.
//! - The app calls [`Backend::poll`] once a frame (in `lib.rs`), which moves
//!   finished work in. While [`Backend::busy`] the app keeps repainting.

mod edit;
mod hub;
pub(crate) mod library;
mod mock;
mod source;
mod sync;
mod text;

#[cfg(feature = "engine")]
mod engine;

/// The text recognition language Settings chose (the model file's code, empty for English).
pub static OCR_LANGUAGE: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// Tells the engine which folders it may read font files from (the phone's
/// font folders and the app's own). No-op when built without the `engine` feature.
pub fn allow_font_dirs(dirs: Vec<String>) {
    #[cfg(feature = "engine")]
    artefact::allow_font_dirs(dirs);
    #[cfg(not(feature = "engine"))]
    let _ = dirs;
}

use std::path::{Path, PathBuf};
use std::sync::Arc;

pub use crate::mock::{DocId, DocKind, Document};
pub use edit::{EditAlign, EditFont, PageImage, ParagraphEdit, StyleRange, StyleRun};
pub use hub::Hub;
pub use library::{Deleted, Library};
pub use mock::{MockSource, PROTECTED, PROTECTED_PASSWORD};
pub use sync::LibrarySync;
pub use text::{Glyph, PageText};

#[cfg(feature = "engine")]
pub use engine::EngineSource;

/// Fake documents with drawn pages (see the module docs).
pub type MockBackend = Hub<MockSource>;

/// The real engine on worker threads.
#[cfg(feature = "engine")]
pub type EngineBackend = Hub<EngineSource>;

/// What `data.backend` holds.
pub type Handle = Box<dyn Backend>;

// ------------------------------------------------------------------ basics

/// A rectangle in PDF points: top left `(x0, y0)`, bottom right `(x1, y1)`,
/// origin at the top left of the displayed page, y down.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PtRect {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

impl PtRect {
    pub const fn new(x0: f32, y0: f32, x1: f32, y1: f32) -> Self {
        Self { x0, y0, x1, y1 }
    }
    pub fn width(&self) -> f32 {
        self.x1 - self.x0
    }
    pub fn height(&self) -> f32 {
        self.y1 - self.y0
    }
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x0 && x <= self.x1 && y >= self.y0 && y <= self.y1
    }
    /// The smallest rectangle holding both.
    pub fn union(&self, o: &PtRect) -> PtRect {
        PtRect::new(self.x0.min(o.x0), self.y0.min(o.y0), self.x1.max(o.x1), self.y1.max(o.y1))
    }
    /// Distance from a point to the rectangle (0 inside).
    pub fn distance(&self, x: f32, y: f32) -> f32 {
        let dx = (self.x0 - x).max(x - self.x1).max(0.0);
        let dy = (self.y0 - y).max(y - self.y1).max(0.0);
        (dx * dx + dy * dy).sqrt()
    }
}

/// A rectangle in device pixels of a page rendered at some scale.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct PxRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// Straight (not premultiplied) RGBA8 pixels, row-major, ready for
/// `ctx.add_image(width, height, rgba)`. Pages are flattened on white, so
/// they are opaque.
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

/// Why something failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BackendError {
    /// The document is protected: ask for a password and call
    /// [`Backend::unlock`].
    NeedsPassword,
    /// The password given to [`Backend::unlock`] was wrong.
    WrongPassword,
    /// Not open, or not this kind of document (sheet calls on a PDF...).
    NoDocument,
    /// Anything else, as a sentence for a toast.
    Failed(String),
}

impl std::fmt::Display for BackendError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BackendError::NeedsPassword => f.write_str("This document needs a password"),
            BackendError::WrongPassword => f.write_str("That password is not right"),
            BackendError::NoDocument => f.write_str("The document is not open"),
            BackendError::Failed(s) => f.write_str(s),
        }
    }
}

impl std::error::Error for BackendError {}

pub type Result<T> = std::result::Result<T, BackendError>;

/// The state of a query: ask again next frame while `Pending`.
#[derive(Clone, Debug, PartialEq)]
pub enum Fetch<T> {
    Pending,
    Ready(T),
    Failed(BackendError),
}

impl<T> Fetch<T> {
    /// The value when ready.
    pub fn ready(self) -> Option<T> {
        match self {
            Fetch::Ready(v) => Some(v),
            _ => None,
        }
    }
    pub fn is_pending(&self) -> bool {
        matches!(self, Fetch::Pending)
    }
    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> Fetch<U> {
        match self {
            Fetch::Pending => Fetch::Pending,
            Fetch::Ready(v) => Fetch::Ready(f(v)),
            Fetch::Failed(e) => Fetch::Failed(e),
        }
    }
}

/// An edit or a save in flight; [`Backend::take_done`] gives its result.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Ticket(pub u64);

// ------------------------------------------------------------------ documents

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

/// An open document.
#[derive(Clone, Debug, PartialEq)]
pub struct DocInfo {
    pub id: DocId,
    pub kind: DocKind,
    pub name: String,
    pub path: Option<PathBuf>,
    pub pages: Vec<PageInfo>,
    /// Bumped by every change: key your caches (tiles!) on it.
    pub generation: u64,
    /// Unsaved edits.
    pub dirty: bool,
    /// Why it can't be edited (slides, permissions), if it can't.
    pub read_only: Option<String>,
    /// What Undo / Redo would do, if anything.
    pub undo: Option<String>,
    pub redo: Option<String>,
    pub encrypted: bool,
    pub can_annotate: bool,
    pub can_fill_forms: bool,
    pub can_copy: bool,
    /// Form fields in the document.
    pub fields: u32,
    pub has_outline: bool,
    pub title: Option<String>,
    pub author: Option<String>,
    pub file_size: u64,
    pub subject: Option<String>,
    pub keywords: Option<String>,
    pub creator: Option<String>,
    pub producer: Option<String>,
    /// "1.7", empty when not a PDF.
    pub pdf_version: String,
    pub tagged: bool,
    pub signed: bool,
    /// Files attached to the document itself.
    pub attachments: u32,
    /// Formats [`Backend::export`] can write ("pdf", "docx"...). Empty for PDFs.
    pub export_formats: Vec<String>,
}

impl DocInfo {
    pub fn page_count(&self) -> u32 {
        self.pages.len() as u32
    }
    pub fn page(&self, page: u32) -> Option<&PageInfo> {
        self.pages.get(page as usize)
    }
}

/// A bookmark (PDF) or heading (Word), flattened in reading order.
#[derive(Clone, Debug, PartialEq)]
pub struct OutlineEntry {
    pub title: String,
    /// 0 = top level.
    pub level: u32,
    pub page: Option<u32>,
}

/// A link on a page.
#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    pub rect: PtRect,
    /// A web or mail address.
    pub uri: Option<String>,
    /// A page of this document, and the point from its top.
    pub page: Option<u32>,
    pub top: Option<f32>,
}

// ------------------------------------------------------------------ pixels

/// Device pixels per point, kept as thousandths so keys can be hashed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Scale(pub u32);

impl Scale {
    pub fn new(pixels_per_point: f32) -> Scale {
        Scale((pixels_per_point.max(0.001) * 1000.0).round() as u32)
    }
    pub fn get(self) -> f32 {
        self.0 as f32 / 1000.0
    }
}

/// A piece of a page to draw: the page at `scale`, all of it (`rect: None`)
/// or a tile in device pixels at that scale. Put the document's
/// `generation` in the key so an edited page draws again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TileKey {
    pub page: u32,
    pub scale: Scale,
    pub rect: Option<PxRect>,
    pub generation: u64,
}

/// A whole page fitted in `max_side` pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ThumbKey {
    pub page: u32,
    pub max_side: u32,
    pub generation: u64,
}

// ------------------------------------------------------------------ search

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SearchOptions {
    pub case_sensitive: bool,
    pub whole_words: bool,
}

/// One match: a rectangle per line it covers, and its line as context.
#[derive(Clone, Debug, PartialEq)]
pub struct SearchHit {
    pub page: u32,
    pub rects: Vec<PtRect>,
    pub context: String,
}

/// A search running or done, page by page from the page it started on.
#[derive(Clone, Debug, PartialEq)]
pub struct SearchState {
    pub query: String,
    pub hits: Arc<Vec<SearchHit>>,
    pub pages_done: u32,
    pub pages_total: u32,
    pub done: bool,
}

// ------------------------------------------------------------------ annotations

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MarkupKind {
    Highlight,
    Underline,
    Strikeout,
}

/// What an annotation is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AnnotKind {
    Highlight,
    Underline,
    Strikeout,
    Squiggly,
    /// A sticky note (drawn by the app as a fixed-size icon).
    Note,
    TextBox,
    Ink,
    Shape,
    Stamp,
    Sound,
    Other,
}

/// Which annotation: its page and its index on that page (0-based).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AnnotRef {
    pub page: u32,
    pub index: u32,
}

/// An annotation (comment) on a page.
#[derive(Clone, Debug, PartialEq)]
pub struct Annotation {
    pub at: AnnotRef,
    pub kind: AnnotKind,
    /// The PDF subtype ("Highlight", "FreeText"...).
    pub subtype: String,
    pub rect: PtRect,
    /// 0xRRGGBB.
    pub color: Option<u32>,
    pub contents: String,
    pub author: String,
    /// 0..1.
    pub opacity: f32,
    pub width: Option<f32>,
    /// Raw PDF date.
    pub modified: String,
    /// The annotation this one replies to, on the same page.
    pub reply_to: Option<u32>,
    pub locked: bool,
}

/// A new annotation. Colours are 0xRRGGBB.
#[derive(Clone, Debug, PartialEq)]
pub enum NewAnnotation {
    /// Marks text: one rectangle per line (from [`PageText::rects`]).
    Markup { page: u32, kind: MarkupKind, rects: Vec<PtRect>, color: u32, opacity: f32, contents: String },
    /// A sticky note at a point.
    Note { page: u32, at: [f32; 2], contents: String, color: u32 },
    /// A box of typed text.
    TextBox { page: u32, rect: PtRect, contents: String, color: u32, font_size: f32 },
    /// Freehand strokes, each a list of points.
    Ink { page: u32, strokes: Vec<Vec<[f32; 2]>>, color: u32, opacity: f32, width: f32 },
    /// A voice comment: the icon at a point, the sound a 16-bit PCM WAV file.
    Sound { page: u32, at: [f32; 2], path: String },
}

impl NewAnnotation {
    pub fn page(&self) -> u32 {
        match self {
            NewAnnotation::Markup { page, .. }
            | NewAnnotation::Note { page, .. }
            | NewAnnotation::TextBox { page, .. }
            | NewAnnotation::Ink { page, .. }
            | NewAnnotation::Sound { page, .. } => *page,
        }
    }
}

/// Changes to an annotation; `None` keeps a value.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AnnotEdit {
    pub color: Option<u32>,
    pub contents: Option<String>,
    pub opacity: Option<f32>,
    pub width: Option<f32>,
    /// Move by this many points.
    pub offset: Option<[f32; 2]>,
    /// New bounds (resize).
    pub rect: Option<PtRect>,
}

/// What Fill & Sign places.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FillSignKind {
    Text,
    Cross,
    Check,
    Dot,
    Line,
    Signature,
    Initials,
}

/// A Fill & Sign mark at a point of a page.
#[derive(Clone, Debug, PartialEq)]
pub struct FillSign {
    pub page: u32,
    pub kind: FillSignKind,
    pub at: [f32; 2],
    /// The text of `Text`.
    pub text: Option<String>,
    /// The picture (PNG) of `Signature` / `Initials`.
    pub image: Option<PathBuf>,
    pub font_size: Option<f32>,
}

/// How a digital signature looks on the page.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum SignLook {
    /// The signer's name and details only.
    #[default]
    Name,
    /// This text as the signature.
    Text(String),
    /// This picture (PNG) as the signature.
    Image(PathBuf),
}

/// Signing a document with a digital ID (.p12/.pfx).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SignRequest {
    pub id: PathBuf,
    pub password: String,
    pub reason: Option<String>,
    pub location: Option<String>,
    /// An existing signature field, else a new one on `page` at `rect`.
    pub field: Option<String>,
    pub page: Option<u32>,
    pub rect: Option<PtRect>,
    pub look: SignLook,
}

/// A signature field and what its signature checks out as (`sign_list`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Signature {
    pub field: String,
    pub signed: bool,
    /// valid, unknown (intact, signer not trusted), invalid or unsigned.
    pub status: String,
    pub signer: Option<String>,
    pub date: Option<String>,
    pub reason: Option<String>,
    pub location: Option<String>,
    pub page: Option<u32>,
    pub rect: Option<PtRect>,
    /// 1..3 when it certifies the document.
    pub certify: Option<u8>,
    /// none, allowed or disallowed changes after signing.
    pub modification: String,
    /// The whole entry as the engine gave it (certificate, details...).
    pub json: String,
}

// ------------------------------------------------------------------ forms

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FieldKind {
    Text,
    Checkbox,
    Radio,
    Button,
    Combo,
    List,
    Signature,
}

/// One widget of a form field (a radio group has one per button).
#[derive(Clone, Debug, PartialEq)]
pub struct FormField {
    /// The field's full name, what [`Backend::set_fields`] takes.
    pub name: String,
    pub kind: FieldKind,
    pub page: u32,
    pub rect: PtRect,
    pub value: Option<String>,
    /// Check box or radio button on.
    pub on: bool,
    /// The value a check box or radio button sets.
    pub export: Option<String>,
    /// Choices: (export value, label).
    pub options: Vec<(String, String)>,
    pub read_only: bool,
    pub multiline: bool,
    pub password: bool,
    pub max_length: Option<u32>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum FieldValue {
    Text(String),
    /// A check box.
    On(bool),
    /// A radio button's export value or a choice.
    Choice(String),
}

// ------------------------------------------------------------------ pages

/// A change to the pages of a PDF.
#[derive(Clone, Debug, PartialEq)]
pub enum PageOp {
    /// Degrees: -90, 90 or 180.
    Rotate {
        pages: Vec<u32>,
        degrees: i32,
    },
    Delete {
        pages: Vec<u32>,
    },
    /// Move page `from` so it ends up at index `to` (both 0-based, `to` in
    /// the order after the move).
    Move {
        from: u32,
        to: u32,
    },
    /// A blank page at index `at` (0 = before the first).
    InsertBlank {
        at: u32,
    },
    /// Every page of another file at index `at`.
    InsertFile {
        path: PathBuf,
        at: u32,
    },
    /// Copies these pages into a new PDF at `out`.
    Extract {
        pages: Vec<u32>,
        out: PathBuf,
    },
}

// ------------------------------------------------------------------ sheets

#[derive(Clone, Debug, PartialEq)]
pub struct SheetInfo {
    pub name: String,
    /// Used area from A1.
    pub rows: u32,
    pub cols: u32,
    pub frozen_rows: u32,
    pub frozen_cols: u32,
    pub gridlines: bool,
    pub hidden: bool,
    pub tab_color: Option<u32>,
}

/// Column widths and row heights in points (0 = hidden).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SheetAxes {
    pub col_widths: Vec<f32>,
    pub row_heights: Vec<f32>,
}

/// A window of a sheet: `rows` rows from `row0`, `cols` columns from `col0`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CellWindow {
    pub sheet: u32,
    pub row0: u32,
    pub rows: u32,
    pub col0: u32,
    pub cols: u32,
}

/// Cells `row0..=row1`, `col0..=col1`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CellSpan {
    pub row0: u32,
    pub col0: u32,
    pub row1: u32,
    pub col1: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum HAlign {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum VAlign {
    Top,
    Center,
    #[default]
    Bottom,
}

/// How a cell border is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LineStyle {
    #[default]
    Solid,
    Dashed,
    Dotted,
    Double,
    Hair,
}

/// One border of a cell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct CellEdge {
    /// 0 none, 1 thin, 2 medium, 3 thick.
    pub weight: u8,
    /// 0xRRGGBB.
    pub color: u32,
    pub line: LineStyle,
}

/// The kind of face a cell's text is set in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FontFace {
    #[default]
    Sans,
    Serif,
    Mono,
}

/// A non-empty cell as shown.
#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    pub row: u32,
    pub col: u32,
    /// The value as displayed (number formats applied).
    pub text: String,
    pub fill: Option<u32>,
    /// Text colour 0xRRGGBB.
    pub ink: u32,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    /// Points.
    pub size: f32,
    pub align: HAlign,
    pub valign: VAlign,
    pub wrap: bool,
    pub face: FontFace,
    /// Indent steps from the aligned edge.
    pub indent: u8,
    /// Degrees the text is turned (-90..=90); 255 = stacked top to bottom.
    pub rotation: i16,
    /// A data bar: the share of the cell's width it fills (0 = none), and its colour.
    pub bar: f32,
    pub bar_color: u32,
    /// A web or mail address, or a place in the workbook ("Sheet2!A1").
    pub link: Option<String>,
    pub left: CellEdge,
    pub top: CellEdge,
    pub right: CellEdge,
    pub bottom: CellEdge,
}

/// A picture floating over a sheet: where (points from A1's top left) and
/// its encoded bytes (PNG or JPEG).
#[derive(Clone, Debug, PartialEq)]
pub struct SheetPicture {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub data: Vec<u8>,
}

/// A chart floating over a sheet: where it sits (as a picture), its own size
/// in points, and GridCraft's drawing steps in those points (JSON of
/// `gridcraft_chart::Prim`: `[{"Rect":{"x","y","w","h","fill":[r,g,b,a]|null,
/// "stroke":[[r,g,b,a],w]|null,"radius"}}, {"Line":{"pts","color","width","dash"}},
/// {"Polygon":..}, {"Wedge":..}, {"Circle":..}, {"Text":{"x","y","text","size","color",
/// "bold","align":"Left|Center|Right","valign":"Top|Middle|Bottom","rotation"}}]`).
#[derive(Clone, Debug, PartialEq)]
pub struct SheetChart {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub chart_width: f32,
    pub chart_height: f32,
    pub prims: String,
}

/// What a range of cells holds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SheetStats {
    /// Non-empty cells.
    pub filled: u32,
    /// Cells holding numbers, and their sum, least and greatest.
    pub numbers: u32,
    pub sum: f64,
    pub min: f64,
    pub max: f64,
}

// ------------------------------------------------------------------ text editing

/// A mark of a Word page that is not text: a cell fill, a table line or a picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WordMark {
    /// 0 fill, 1 line, 2 picture.
    pub kind: u8,
    pub rect: PtRect,
    pub width: f32,
    /// 0xRRGGBB.
    pub color: u32,
}

/// A paragraph of a page: Word paragraphs, or a PDF's text blocks (Edit PDF).
#[derive(Clone, Debug, PartialEq)]
pub struct Paragraph {
    pub page: u32,
    /// Its index on the page, what [`Backend::set_paragraph_text`] takes.
    pub index: u32,
    pub text: String,
    pub rect: PtRect,
    /// Points.
    pub size: f32,
    pub bold: bool,
    pub italic: bool,
    pub color: u32,
    /// The PDF font name ("" when unknown).
    pub font: String,
    /// Where the weight or slant changes inside `text` (empty when it is all
    /// one style).
    pub runs: Vec<StyleRun>,
}

// ------------------------------------------------------------------ the trait

/// Everything a screen needs from documents. See the module docs for the
/// model (queries return [`Fetch`], pixels go through request/take, edits
/// return a [`Ticket`]).
pub trait Backend {
    /// "mock" or "engine".
    fn name(&self) -> &'static str;

    /// Moves finished work in: once a frame, from the app. True when
    /// something arrived (repaint).
    fn poll(&mut self) -> bool;

    /// Work is in flight: keep repainting (or wait for the waker).
    fn busy(&self) -> bool;

    /// Called from another thread when work finishes, to ask for a frame
    /// (`ctx.waker()`).
    fn set_waker(&mut self, wake: Arc<dyn Fn() + Send + Sync>);

    // ----- library

    /// The documents the backend knows (files found in its folders, and
    /// any opened by path), newest first, with starred flags. `None` for the
    /// mock, whose documents are `data.documents` as they are.
    fn library(&mut self) -> Option<Vec<Document>>;

    /// Looks again for files (after a file was added outside the app).
    fn rescan(&mut self);

    /// Recently opened documents, newest first (persisted by the engine).
    fn recents(&self) -> Vec<DocId>;

    /// Moves a document to the top of the recents.
    fn touch_recent(&mut self, doc: DocId);

    /// Replaces the recents (after the user removed some or cleared them).
    fn set_recents(&mut self, list: &[DocId]);

    fn set_starred(&mut self, doc: DocId, starred: bool);

    /// Renames the file in its folder (`name` with its extension).
    fn rename(&mut self, doc: DocId, name: &str) -> Result<()>;

    /// Deletes a file the app made (in its own folder); a file elsewhere is
    /// only taken off the lists.
    fn remove(&mut self, doc: DocId) -> Result<()>;

    /// Files in Recently Deleted (kept 30 days), soonest to go first.
    fn recently_deleted(&mut self) -> Vec<Deleted>;
    /// Puts a deleted file back; its (new) id.
    fn restore(&mut self, id: &str) -> Result<DocId>;
    /// Deletes a file in Recently Deleted for good.
    fn purge(&mut self, id: &str) -> Result<()>;

    /// A file at `path` (from a picker or "Open with"): its id, registered
    /// in the library. Open it with [`Backend::info`].
    fn add_path(&mut self, path: &Path) -> Result<DocId>;

    /// Where the document is on disk, if it is a file.
    fn path(&self, doc: DocId) -> Option<PathBuf>;

    /// The first page of a file, fitted in `max_side` px, without opening it
    /// (rows and cards of Files and Home).
    fn file_thumbnail(&mut self, doc: DocId, max_side: u32) -> Fetch<Arc<Image>>;

    /// The name an author gives to annotations.
    fn set_author(&mut self, name: &str);

    // ----- open documents

    /// The document's info; opens it on first call.
    fn info(&mut self, doc: DocId) -> Fetch<Arc<DocInfo>>;

    /// Opens a protected document with its password (after
    /// `BackendError::NeedsPassword`); `info` then gives the result.
    fn unlock(&mut self, doc: DocId, password: &str);

    /// Closes it, dropping unsaved edits when `discard` (else refused while
    /// dirty: save first).
    fn close(&mut self, doc: DocId, discard: bool) -> Ticket;

    // ----- pixels

    /// The tiles the screen wants now, most wanted first. Replaces the
    /// last list for this document: tiles not asked for any more are not
    /// drawn. A tile already drawn and not yet taken is not drawn again.
    fn request_tiles(&mut self, doc: DocId, wanted: &[TileKey]);

    /// Finished tiles of this document (each given once).
    fn take_tiles(&mut self, doc: DocId) -> Vec<(TileKey, Result<Image>)>;

    /// The same for page thumbnails (page grid, page strip).
    fn request_thumbnails(&mut self, doc: DocId, wanted: &[ThumbKey]);
    fn take_thumbnails(&mut self, doc: DocId) -> Vec<(ThumbKey, Result<Image>)>;

    // ----- text

    /// The glyphs of a page with their boxes (selection, markup, read aloud).
    /// Empty for a scan without OCR and for sheets.
    fn page_text(&mut self, doc: DocId, page: u32) -> Fetch<Arc<PageText>>;

    /// Starts a search from `from_page` (wrapping), replacing any running
    /// one. Blank `query` clears it.
    fn search(&mut self, doc: DocId, query: &str, options: SearchOptions, from_page: u32);
    /// The running or finished search.
    fn search_state(&self, doc: DocId) -> Option<SearchState>;
    fn cancel_search(&mut self, doc: DocId);

    fn outline(&mut self, doc: DocId) -> Fetch<Arc<Vec<OutlineEntry>>>;
    fn links(&mut self, doc: DocId, page: u32) -> Fetch<Arc<Vec<Link>>>;

    // ----- annotations

    /// Every annotation of the document, page by page.
    fn annotations(&mut self, doc: DocId) -> Fetch<Arc<Vec<Annotation>>>;
    fn add_annotation(&mut self, doc: DocId, annotation: NewAnnotation) -> Ticket;
    fn edit_annotation(&mut self, doc: DocId, at: AnnotRef, edit: AnnotEdit) -> Ticket;
    fn delete_annotation(&mut self, doc: DocId, at: AnnotRef) -> Ticket;
    /// Adds a reply to an annotation's thread.
    fn reply(&mut self, doc: DocId, to: AnnotRef, text: &str) -> Ticket;
    /// Places a Fill & Sign mark.
    fn fill_sign(&mut self, doc: DocId, mark: FillSign) -> Ticket;

    // ----- digital signatures

    /// The signature fields with their validation.
    fn signatures(&mut self, doc: DocId) -> Fetch<Arc<Vec<Signature>>>;
    /// Signs the document into its own file (save first: it rewrites it).
    fn sign(&mut self, doc: DocId, request: SignRequest) -> Ticket;

    // ----- forms

    fn form_fields(&mut self, doc: DocId) -> Fetch<Arc<Vec<FormField>>>;
    fn set_fields(&mut self, doc: DocId, values: Vec<(String, FieldValue)>) -> Ticket;

    // ----- edits, saving

    fn undo(&mut self, doc: DocId) -> Ticket;
    fn redo(&mut self, doc: DocId) -> Ticket;
    fn page_op(&mut self, doc: DocId, op: PageOp) -> Ticket;
    /// Saves into the document's own file.
    fn save(&mut self, doc: DocId) -> Ticket;
    /// The open documents with changes not saved yet (no document is opened to
    /// find out).
    fn open_dirty(&self) -> Vec<DocId> {
        Vec::new()
    }
    /// The files a [`Backend::save`] wrote since the last call (to write them
    /// back to where another app lent them from).
    fn take_saved(&mut self) -> Vec<PathBuf> {
        Vec::new()
    }
    /// Edits, saves or queries are still waiting for the command thread.
    fn commands_pending(&self) -> bool {
        false
    }
    /// Writes a copy at `path` (same format), the document stays where it is.
    fn save_as(&mut self, doc: DocId, path: &Path) -> Ticket;
    /// Writes the document as `format` (one of `DocInfo::export_formats`,
    /// or "pdf") at `path`.
    fn export(&mut self, doc: DocId, format: &str, path: &Path) -> Ticket;
    /// Any engine tool by name with JSON arguments (`doc` is added); the
    /// result is the tool's JSON. The escape hatch for what the trait lacks.
    fn tool(&mut self, doc: DocId, name: &str, args_json: &str) -> Ticket;

    /// The result of an edit, once (then forgotten). `None` while running.
    fn take_done(&mut self, ticket: Ticket) -> Option<Result<String>>;

    // ----- sheets

    fn sheets(&mut self, doc: DocId) -> Fetch<Arc<Vec<SheetInfo>>>;
    fn sheet_axes(&mut self, doc: DocId, sheet: u32, rows: u32, cols: u32) -> Fetch<Arc<SheetAxes>>;
    fn sheet_cells(&mut self, doc: DocId, window: CellWindow) -> Fetch<Arc<Vec<Cell>>>;
    fn sheet_merges(&mut self, doc: DocId, sheet: u32) -> Fetch<Arc<Vec<CellSpan>>>;
    /// The formula bar's text of a cell: "=SUM(A1:A3)" or the value as typed.
    fn sheet_input(&mut self, doc: DocId, sheet: u32, row: u32, col: u32) -> Fetch<Arc<String>>;
    fn set_cell(&mut self, doc: DocId, sheet: u32, row: u32, col: u32, input: &str) -> Ticket;
    /// The pictures floating over a sheet.
    fn sheet_pictures(&mut self, doc: DocId, sheet: u32) -> Fetch<Arc<Vec<SheetPicture>>>;
    /// The charts over a sheet, as drawing steps.
    fn sheet_charts(&mut self, doc: DocId, sheet: u32) -> Fetch<Arc<Vec<SheetChart>>>;
    /// Count, sum, least and greatest of a range (the status bar of a selection).
    fn sheet_stats(&mut self, doc: DocId, sheet: u32, area: CellSpan) -> Fetch<Arc<SheetStats>>;
    /// The cells showing `query`, in reading order, at most `limit`.
    fn sheet_find(
        &mut self,
        doc: DocId,
        sheet: u32,
        query: &str,
        case_sensitive: bool,
        limit: u32,
    ) -> Fetch<Arc<Vec<CellSpan>>>;
    /// A GridCraft command ("home.bold", "edit.undo"...) on `area`.
    fn sheet_command(
        &mut self,
        doc: DocId,
        sheet: u32,
        area: CellSpan,
        command: &str,
        params_json: &str,
    ) -> Ticket;

    // ----- Word, slides

    /// The paragraphs of a page (Word; PDFs: their text blocks for Edit PDF).
    fn paragraphs(&mut self, doc: DocId, page: u32) -> Fetch<Arc<Vec<Paragraph>>>;
    /// The pictures a PDF page draws (Edit PDF); add and change them with
    /// the `page_add_image` and `image_edit` tools.
    fn page_images(&mut self, doc: DocId, page: u32) -> Fetch<Arc<Vec<PageImage>>>;
    /// The table lines, cell fills and pictures of a Word page, in page points.
    fn word_marks(&mut self, doc: DocId, page: u32) -> Fetch<Arc<Vec<WordMark>>>;
    /// Replaces a paragraph's text.
    fn set_paragraph_text(&mut self, doc: DocId, page: u32, index: u32, text: &str) -> Ticket;
    /// Edit PDF: changes a paragraph's text, formatting, place or width
    /// (PDFs only; an empty text deletes it).
    fn edit_paragraph(&mut self, doc: DocId, page: u32, index: u32, edit: &ParagraphEdit) -> Ticket;
    /// A WordCraft command ("format.bold", "para.alignCenter"...).
    fn word_command(&mut self, doc: DocId, command: &str, params_json: &str) -> Ticket;
    /// A slide's speaker notes ("" when none).
    fn slide_notes(&mut self, doc: DocId, page: u32) -> Fetch<Arc<String>>;
}

/// The backend the app starts with: the engine on its folders (feature
/// `engine`), unless `mock` is set or the environment says
/// `ARTEFACT_BACKEND=mock`.
pub fn start(dirs: &AppDirs, mock: bool) -> Handle {
    #[cfg(feature = "engine")]
    if !mock && std::env::var("ARTEFACT_BACKEND").map_or(true, |v| v != "mock") {
        return Box::new(Hub::new(EngineSource::new(Library::open(dirs)), 2));
    }
    let _ = (dirs, mock);
    Box::new(MockBackend::mock())
}

/// A backend being made: the library's scan (the slow part of starting) runs
/// on its own thread while the window comes up, and [`Starting::finish`] builds
/// the backend from it on the thread that calls it.
pub struct Starting {
    #[cfg(feature = "engine")]
    scan: Option<std::thread::JoinHandle<Library>>,
}

/// Like [`start`], with the scan of the folders begun at once on another thread.
pub fn start_early(dirs: &AppDirs, mock: bool) -> Starting {
    #[cfg(feature = "engine")]
    if !mock && std::env::var("ARTEFACT_BACKEND").map_or(true, |v| v != "mock") {
        let dirs = dirs.clone();
        let scan = std::thread::Builder::new().name("artefact-scan".into()).spawn(move || Library::open(&dirs));
        return Starting { scan: scan.ok() };
    }
    let _ = (dirs, mock);
    Starting {
        #[cfg(feature = "engine")]
        scan: None,
    }
}

impl Starting {
    /// The backend: waits for the scan if it is still running.
    pub fn finish(self) -> Handle {
        #[cfg(feature = "engine")]
        if let Some(scan) = self.scan
            && let Ok(library) = scan.join()
        {
            return Box::new(Hub::new(EngineSource::new(library), 2));
        }
        Box::new(MockBackend::mock())
    }
}

/// Where the app keeps its state and looks for documents.
#[derive(Clone, Debug, Default)]
pub struct AppDirs {
    /// The app's own folder: `library.json` (ids, recents, starred).
    pub state: PathBuf,
    /// Folders whose documents are listed, searched one level deep.
    pub documents: Vec<PathBuf>,
}

impl AppDirs {
    /// Desktop: state in the user's data folder, documents from Documents
    /// and Downloads, plus `ARTEFACT_DOCS` (folders separated like PATH).
    pub fn desktop() -> AppDirs {
        let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from);
        let data = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("XDG_DATA_HOME").map(PathBuf::from))
            .or_else(|| home.as_ref().map(|h| h.join(".local").join("share")))
            .unwrap_or_else(std::env::temp_dir);
        let mut documents = Vec::new();
        if let Some(extra) = std::env::var_os("ARTEFACT_DOCS") {
            documents.extend(std::env::split_paths(&extra));
        }
        if let Some(home) = home {
            documents.push(home.join("Documents"));
            documents.push(home.join("Downloads"));
        }
        AppDirs { state: data.join("Artefact"), documents }
    }

    /// Android: the app's own files (`files/` holds the state, `files/Documents`
    /// the documents the app made or was given), and its folder on shared
    /// storage (`Android/data/<package>/files/Documents`, reachable with adb
    /// and some file managers, no permission needed).
    pub fn android(internal: &Path, external: Option<&Path>) -> AppDirs {
        let mut documents = vec![internal.join("Documents")];
        if let Some(e) = external {
            documents.push(e.join("Documents"));
        }
        AppDirs { state: internal.to_path_buf(), documents }
    }
}
