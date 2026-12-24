//! The blocking side of a backend: what the worker threads of [`super::Hub`]
//! call. One implementation fakes documents ([`super::MockSource`]), the
//! other calls the engine ([`super::EngineSource`]). Every method may be
//! called from any thread at the same time.

use super::*;
use std::path::{Path, PathBuf};

pub trait Source: Send + Sync + 'static {
    fn name(&self) -> &'static str;

    // ----- library (cheap: called on the UI thread)

    /// The documents found, or `None` when the app's own list is the library
    /// (the mock).
    fn library(&self) -> Option<Vec<Document>>;
    fn rescan(&self);
    fn recents(&self) -> Vec<DocId>;
    fn touch_recent(&self, doc: DocId);
    fn set_recents(&self, list: &[DocId]);
    fn set_starred(&self, doc: DocId, starred: bool);
    fn rename(&self, doc: DocId, name: &str) -> Result<()>;
    fn remove(&self, doc: DocId) -> Result<()>;
    fn recently_deleted(&self) -> Vec<Deleted>;
    fn restore(&self, id: &str) -> Result<DocId>;
    fn purge(&self, id: &str) -> Result<()>;
    fn add_path(&self, path: &Path) -> Result<DocId>;
    fn path(&self, doc: DocId) -> Option<PathBuf>;
    fn set_author(&self, name: &str);

    // ----- blocking work (worker threads)

    fn file_thumbnail(&self, doc: DocId, max_side: u32) -> Result<Image>;
    fn open(&self, doc: DocId, password: Option<&str>) -> Result<DocInfo>;
    /// The current info of an open document.
    fn info(&self, doc: DocId) -> Result<DocInfo>;
    fn close(&self, doc: DocId, discard: bool) -> Result<()>;
    fn render(&self, doc: DocId, page: u32, scale: f32, rect: Option<PxRect>) -> Result<Image>;
    fn thumbnail(&self, doc: DocId, page: u32, max_side: u32) -> Result<Image>;
    fn page_text(&self, doc: DocId, page: u32) -> Result<PageText>;
    fn find(&self, doc: DocId, page: u32, query: &str, options: SearchOptions) -> Result<Vec<SearchHit>>;
    fn outline(&self, doc: DocId) -> Result<Vec<OutlineEntry>>;
    fn links(&self, doc: DocId, page: u32) -> Result<Vec<Link>>;
    fn annotations(&self, doc: DocId) -> Result<Vec<Annotation>>;
    fn add_annotation(&self, doc: DocId, a: &NewAnnotation) -> Result<String>;
    fn edit_annotation(&self, doc: DocId, at: AnnotRef, edit: &AnnotEdit) -> Result<String>;
    fn delete_annotation(&self, doc: DocId, at: AnnotRef) -> Result<String>;
    fn reply(&self, doc: DocId, to: AnnotRef, text: &str) -> Result<String>;
    fn fill_sign(&self, doc: DocId, mark: &FillSign) -> Result<String>;
    fn signatures(&self, doc: DocId) -> Result<Vec<Signature>>;
    fn sign(&self, doc: DocId, request: &SignRequest) -> Result<String>;
    fn form_fields(&self, doc: DocId) -> Result<Vec<FormField>>;
    fn set_fields(&self, doc: DocId, values: &[(String, FieldValue)]) -> Result<String>;
    fn undo(&self, doc: DocId) -> Result<String>;
    fn redo(&self, doc: DocId) -> Result<String>;
    fn page_op(&self, doc: DocId, op: &PageOp) -> Result<String>;
    fn save(&self, doc: DocId, to: Option<&Path>) -> Result<String>;
    fn export(&self, doc: DocId, format: &str, path: &Path) -> Result<String>;
    fn tool(&self, doc: DocId, name: &str, args_json: &str) -> Result<String>;
    fn sheets(&self, doc: DocId) -> Result<Vec<SheetInfo>>;
    fn sheet_axes(&self, doc: DocId, sheet: u32, rows: u32, cols: u32) -> Result<SheetAxes>;
    fn sheet_cells(&self, doc: DocId, w: CellWindow) -> Result<Vec<Cell>>;
    fn sheet_merges(&self, doc: DocId, sheet: u32) -> Result<Vec<CellSpan>>;
    fn sheet_input(&self, doc: DocId, sheet: u32, row: u32, col: u32) -> Result<String>;
    fn set_cell(&self, doc: DocId, sheet: u32, row: u32, col: u32, input: &str) -> Result<String>;
    fn sheet_pictures(&self, doc: DocId, sheet: u32) -> Result<Vec<SheetPicture>>;
    fn sheet_charts(&self, doc: DocId, sheet: u32) -> Result<Vec<SheetChart>>;
    fn sheet_stats(&self, doc: DocId, sheet: u32, area: CellSpan) -> Result<SheetStats>;
    fn sheet_find(
        &self,
        doc: DocId,
        sheet: u32,
        query: &str,
        case_sensitive: bool,
        limit: u32,
    ) -> Result<Vec<CellSpan>>;
    fn sheet_command(
        &self,
        doc: DocId,
        sheet: u32,
        area: CellSpan,
        command: &str,
        params: &str,
    ) -> Result<String>;
    fn paragraphs(&self, doc: DocId, page: u32) -> Result<Vec<Paragraph>>;
    fn page_images(&self, doc: DocId, page: u32) -> Result<Vec<PageImage>>;
    fn word_marks(&self, doc: DocId, page: u32) -> Result<Vec<WordMark>>;
    fn set_paragraph_text(&self, doc: DocId, page: u32, index: u32, text: &str) -> Result<String>;
    fn edit_paragraph(&self, doc: DocId, page: u32, index: u32, edit: &ParagraphEdit) -> Result<String>;
    fn word_command(&self, doc: DocId, command: &str, params: &str) -> Result<String>;
    fn slide_notes(&self, doc: DocId, page: u32) -> Result<String>;
}
