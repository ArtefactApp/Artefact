//! Office documents beside the PDFs: Word documents ([`crate::word`], WordCraft's engine) and
//! PowerPoint presentations ([`crate::slides`], DeckCraft's).
//!
//! Each lives in the same [`MobileSession`](crate::MobileSession) as the PDFs, under a document id
//! of its own ([`OFFICE_IDS`] and up), so the viewer's page, thumbnail, search, selection and Read
//! Aloud paths work unchanged: the session sends each call for such an id to the document's
//! [`OfficeDoc`]. Their text layers are built from the engines' positioned glyphs into the PDF
//! engine's [`PageText`], whose search, word and line logic is then shared.

use std::sync::Arc;

use pdfcraft_render::{PageText, TextGlyph};

use crate::{DocumentInfo, LinkInfo, MobileError, RenderedImage, TileRect};

/// The first document id given to an office document: far above the PDF engine's ids (which count
/// up from 1), so the two never meet.
pub(crate) const OFFICE_IDS: u64 = 1 << 40;

/// The largest file opened (the PDF side has the same 2 GB bound in its reader).
const MAX_FILE: u64 = 2 << 30;

/// An open office document, as the session uses it: pages (Word's pages, a deck's slides) drawn and
/// read like a PDF's.
pub(crate) trait OfficeDoc: Send + Sync {
    /// The document as the viewer's title, menus and properties show it, under id `id`.
    fn info(&self, id: u64) -> DocumentInfo;
    /// Page `page` at `scale` pixels per point: all of it, or `tile` of it (pixels at that scale).
    fn render_page(&self, page: u32, scale: f32, tile: Option<TileRect>) -> Result<RenderedImage, MobileError>;
    /// Page `page`'s text layer.
    fn page_text(&self, page: u32) -> Result<Arc<PageText>, MobileError>;
    /// The web and mail links on page `page`.
    fn links(&self, page: u32) -> Result<Vec<LinkInfo>, MobileError>;
    /// Drop what can be built again (the system is short of memory).
    fn release_memory(&self);

    /// The document written as `format` (`pdf`, or one its engine writes: see [`formats`]).
    fn export(&self, format: &str) -> Result<Vec<u8>, MobileError>;

    /// Write the document, edits and all, to `path` in its own format (what Save does).
    fn save(&self, _path: &str) -> Result<(), MobileError> {
        Err(MobileError::Command("this document can't be edited yet, so there is nothing to save".into()))
    }

    /// The speaker notes of slide `page` (presentations only).
    fn notes(&self, _page: u32) -> Option<String> {
        None
    }

    /// The document's headings, for its outline (Word only).
    fn outline(&self) -> Vec<crate::OutlineEntry> {
        Vec::new()
    }

    /// A Word document, which the app edits with WordCraft's commands.
    fn as_word(&self) -> Option<&crate::word::WordDocument> {
        None
    }

    /// A workbook, whose sheets the app draws as a grid of its own.
    fn as_sheets(&self) -> Option<&crate::sheets::SheetBook> {
        None
    }

    /// Page 1 drawn to fit `max_side` pixels, for file lists.
    fn thumbnail(&self, max_side: u32) -> Result<RenderedImage, MobileError> {
        let page = self.info(0).pages.into_iter().next().ok_or_else(|| MobileError::Open("the document has no pages".into()))?;
        let scale = (max_side.clamp(16, 2048) as f32 / page.width.max(page.height).max(1.0)).max(0.01);
        self.render_page(0, scale, None)
    }
}

/// What kind of office document a file is, and the extension its engine reads it by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OfficeFile {
    Word(&'static str),
    Slides,
    Sheets(&'static str),
    /// A PowerPoint 97-2003 presentation (.ppt): its slides' text (see `ppt.rs`).
    LegacySlides,
}

const WORD_EXTENSIONS: &[&str] = &["docx", "docm", "dotx", "dotm", "doc", "dot", "odt", "ott", "rtf"];
const SLIDE_EXTENSIONS: &[&str] = &["pptx", "pptm", "ppsx", "ppsm", "potx", "potm"];
const SHEET_EXTENSIONS: &[&str] = &["xlsx", "xlsm", "xltx", "xltm", "xlsb", "xls", "xlt", "ods", "csv", "tsv"];

const MAX_ZIP_ENTRIES: usize = 65_536;
const EOCD_SEARCH_LEN: usize = 65_557;
const ODF_SHEET_MIME: &[u8] = b"application/vnd.oasis.opendocument.spreadsheet";
const ODF_TEXT_MIME: &[u8] = b"application/vnd.oasis.opendocument.text";

fn u16_le(bytes: &[u8], at: usize) -> Option<u16> {
    let s = bytes.get(at..at.checked_add(2)?)?;
    Some(u16::from_le_bytes([s[0], s[1]]))
}

fn u32_le(bytes: &[u8], at: usize) -> Option<u32> {
    let s = bytes.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

/// Inspect an uncompressed `mimetype` ZIP entry at local header offset `lh_offset`.
fn read_stored_mimetype(bytes: &[u8], lh_offset: usize) -> Option<&[u8]> {
    if bytes.get(lh_offset..lh_offset.checked_add(4)?) != Some(b"PK\x03\x04") {
        return None;
    }
    let method = u16_le(bytes, lh_offset.checked_add(8)?)?;
    if method != 0 {
        return None;
    }
    let comp_size = usize::try_from(u32_le(bytes, lh_offset.checked_add(18)?)?).ok()?;
    let name_len = usize::from(u16_le(bytes, lh_offset.checked_add(26)?)?);
    let extra_len = usize::from(u16_le(bytes, lh_offset.checked_add(28)?)?);
    let data_start = lh_offset.checked_add(30)?.checked_add(name_len)?.checked_add(extra_len)?;
    if comp_size > 256 {
        return None;
    }
    bytes.get(data_start..data_start.checked_add(comp_size)?)
}

fn classify_zip_parts(
    has_word: bool,
    has_slides: bool,
    has_sheets_xml: bool,
    has_sheets_bin: bool,
    mime: Option<&[u8]>,
    word_named: Option<&'static str>,
    sheets_named: Option<&'static str>,
) -> Option<OfficeFile> {
    if has_word {
        return Some(OfficeFile::Word(match word_named {
            Some(e @ ("docm" | "dotx" | "dotm")) => e,
            _ => "docx",
        }));
    }
    if has_slides {
        return Some(OfficeFile::Slides);
    }
    if has_sheets_xml {
        return Some(OfficeFile::Sheets(match sheets_named {
            Some(e @ ("xlsm" | "xltx" | "xltm")) => e,
            _ => "xlsx",
        }));
    }
    if has_sheets_bin {
        return Some(OfficeFile::Sheets("xlsb"));
    }
    if mime == Some(ODF_SHEET_MIME) {
        return Some(OfficeFile::Sheets("ods"));
    }
    if mime == Some(ODF_TEXT_MIME) {
        return Some(OfficeFile::Word(if word_named == Some("ott") { "ott" } else { "odt" }));
    }
    None
}

/// Inspect exact top-level ZIP entry names rather than scanning raw payload bytes, so embedded
/// `.docx` parts inside `.pptx`/`.xlsx` or nested archives inside plain `.zip` files do not
/// masquerade as the outer package. Returns `None` only when `bytes` has no valid ZIP structure.
fn zip_root_kind(bytes: &[u8], word_named: Option<&'static str>, sheets_named: Option<&'static str>) -> Option<Option<OfficeFile>> {
    let mut has_word = false;
    let mut has_slides = false;
    let mut has_sheets_xml = false;
    let mut has_sheets_bin = false;
    let mut mime: Option<&[u8]> = None;
    let mut record = |name: &[u8], lh_offset: usize| match name {
        b"word/document.xml" => has_word = true,
        b"ppt/presentation.xml" => has_slides = true,
        b"xl/workbook.xml" => has_sheets_xml = true,
        b"xl/workbook.bin" => has_sheets_bin = true,
        b"mimetype" if mime.is_none() => {
            mime = read_stored_mimetype(bytes, lh_offset).map(|m| m.trim_ascii());
        }
        _ => {}
    };

    // Prefer the Central Directory when an End of Central Directory record is present.
    let search_start = bytes.len().saturating_sub(EOCD_SEARCH_LEN);
    let tail = bytes.get(search_start..).unwrap_or_default();
    if let Some(rel) = tail.windows(4).rposition(|w| w == b"PK\x05\x06")
        && let Some(eocd) = search_start.checked_add(rel)
        && let (Some(total), Some(cd_offset)) = (u16_le(bytes, eocd.checked_add(10)?), u32_le(bytes, eocd.checked_add(16)?))
        && let Ok(mut at) = usize::try_from(cd_offset)
        && total > 0
        && bytes.get(at..at.checked_add(4)?) == Some(b"PK\x01\x02")
    {
        let mut parsed = 0usize;
        for _ in 0..usize::from(total).min(MAX_ZIP_ENTRIES) {
            if bytes.get(at..at.checked_add(4)?) != Some(b"PK\x01\x02") {
                break;
            }
            let Some(name_len) = u16_le(bytes, at.checked_add(28)?).map(usize::from) else { break };
            let Some(extra_len) = u16_le(bytes, at.checked_add(30)?).map(usize::from) else { break };
            let Some(comment_len) = u16_le(bytes, at.checked_add(32)?).map(usize::from) else { break };
            let Some(lh_offset) = u32_le(bytes, at.checked_add(42)?).and_then(|v| usize::try_from(v).ok()) else { break };
            let Some(name_start) = at.checked_add(46) else { break };
            let Some(name) = bytes.get(name_start..name_start.checked_add(name_len)?) else { break };
            record(name, lh_offset);
            parsed += 1;
            let Some(next) = name_start.checked_add(name_len)?.checked_add(extra_len)?.checked_add(comment_len) else { break };
            at = next;
        }
        if parsed > 0 {
            return Some(classify_zip_parts(has_word, has_slides, has_sheets_xml, has_sheets_bin, mime, word_named, sheets_named));
        }
    }

    // Fallback: walk sequential local file headers (handles archives without a trailing EOCD).
    let mut at = 0usize;
    let mut parsed = 0usize;
    while parsed < MAX_ZIP_ENTRIES && bytes.get(at..at.checked_add(4)?) == Some(b"PK\x03\x04") {
        let Some(flags) = u16_le(bytes, at.checked_add(6)?) else { break };
        let Some(comp_size) = u32_le(bytes, at.checked_add(18)?).and_then(|v| usize::try_from(v).ok()) else { break };
        let Some(name_len) = u16_le(bytes, at.checked_add(26)?).map(usize::from) else { break };
        let Some(extra_len) = u16_le(bytes, at.checked_add(28)?).map(usize::from) else { break };
        let Some(name_start) = at.checked_add(30) else { break };
        let Some(name) = bytes.get(name_start..name_start.checked_add(name_len)?) else { break };
        record(name, at);
        parsed += 1;
        // Data-descriptor entries store size after payload, so stop walking after recording this entry.
        if flags & 0x0008 != 0 {
            break;
        }
        let Some(next) = name_start.checked_add(name_len)?.checked_add(extra_len)?.checked_add(comp_size) else { break };
        at = next;
    }
    if parsed > 0 {
        return Some(classify_zip_parts(has_word, has_slides, has_sheets_xml, has_sheets_bin, mime, word_named, sheets_named));
    }
    None
}

/// What the bytes of a file are, as far as office documents go, or `None` when it is not one (a
/// PDF, or anything else). An encrypted package is a compound file whatever the application: its
/// name decides.
pub(crate) fn sniff(bytes: &[u8], path: &str) -> Option<OfficeFile> {
    let head = bytes.get(..bytes.len().min(1024)).unwrap_or_default();
    if head.windows(5).any(|w| w == b"%PDF-") {
        return None;
    }
    let ext = std::path::Path::new(path).extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase);
    let word_named = ext.as_deref().and_then(|e| WORD_EXTENSIONS.iter().find(|w| **w == e).copied());
    let slides_named = ext.as_deref().is_some_and(|e| SLIDE_EXTENSIONS.contains(&e));
    let sheets_named = ext.as_deref().and_then(|e| SHEET_EXTENSIONS.iter().find(|w| **w == e).copied());
    let contains = |needle: &[u8]| bytes.windows(needle.len()).any(|w| w == needle);
    if bytes.starts_with(b"PK\x03\x04") {
        if let Some(kind) = zip_root_kind(bytes, word_named, sheets_named) {
            return kind;
        }
        // Fallback for truncated synthetic buffers without valid ZIP headers.
        return classify_zip_parts(
            contains(b"word/document.xml"),
            contains(b"ppt/presentation.xml"),
            contains(b"xl/workbook.xml"),
            contains(b"xl/workbook.bin"),
            if contains(ODF_SHEET_MIME) {
                Some(ODF_SHEET_MIME)
            } else if contains(ODF_TEXT_MIME) {
                Some(ODF_TEXT_MIME)
            } else {
                None
            },
            word_named,
            sheets_named,
        );
    }
    if bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]) {
        // Check root-level streams first so embedded Word objects or UTF-16 cell/slide text
        // containing "WordDocument" never shadow a workbook or presentation.
        if let Ok(comp) = cfb::CompoundFile::open(std::io::Cursor::new(bytes)) {
            if comp.is_stream("/WordDocument") {
                return Some(OfficeFile::Word(if word_named == Some("dot") { "dot" } else { "doc" }));
            }
            if comp.is_stream("/Workbook") || (comp.is_stream("/Book") && sheets_named.is_some()) {
                return Some(OfficeFile::Sheets(if sheets_named == Some("xlt") { "xlt" } else { "xls" }));
            }
            if comp.is_stream("/PowerPoint Document") {
                return Some(OfficeFile::LegacySlides);
            }
            if comp.is_stream("/EncryptedPackage") {
                if slides_named {
                    return Some(OfficeFile::Slides);
                }
                if let Some(e @ ("xlsx" | "xlsm" | "xltx" | "xltm" | "xlsb")) = sheets_named {
                    return Some(OfficeFile::Sheets(e));
                }
                return word_named.filter(|e| matches!(*e, "docx" | "docm" | "dotx" | "dotm")).map(OfficeFile::Word);
            }
            return None;
        }
        // Fallback for truncated synthetic headers that do not form a full compound file.
        let utf16 = |s: &str| s.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>();
        if contains(&utf16("WordDocument")) {
            return Some(OfficeFile::Word(if word_named == Some("dot") { "dot" } else { "doc" }));
        }
        if contains(&utf16("Workbook")) || (contains(&utf16("Book")) && sheets_named.is_some()) {
            return Some(OfficeFile::Sheets(if sheets_named == Some("xlt") { "xlt" } else { "xls" }));
        }
        if contains(&utf16("PowerPoint Document")) {
            return Some(OfficeFile::LegacySlides);
        }
        if contains(&utf16("EncryptedPackage")) {
            if slides_named {
                return Some(OfficeFile::Slides);
            }
            if let Some(e @ ("xlsx" | "xlsm" | "xltx" | "xltm" | "xlsb")) = sheets_named {
                return Some(OfficeFile::Sheets(e));
            }
            return word_named.filter(|e| matches!(*e, "docx" | "docm" | "dotx" | "dotm")).map(OfficeFile::Word);
        }
        return None;
    }
    if head.starts_with(b"{\\rtf") {
        return Some(OfficeFile::Word("rtf"));
    }
    // plain text is known by its name alone: tables, and prose the Word engine reads
    if head.contains(&0) {
        return None;
    }
    if let Some(e @ ("csv" | "tsv")) = sheets_named {
        return Some(OfficeFile::Sheets(e));
    }
    match ext.as_deref() {
        Some("txt") => Some(OfficeFile::Word("txt")),
        Some("md" | "markdown") => Some(OfficeFile::Word("md")),
        _ => None,
    }
}

/// Read the file at `path` within the size bound.
pub(crate) fn read(path: &str) -> Result<Vec<u8>, MobileError> {
    let size = std::fs::metadata(path).map_err(|e| MobileError::Open(format!("{path}: {e}")))?.len();
    if size > MAX_FILE {
        return Err(MobileError::Open(format!("{path}: the file is larger than 2 GB")));
    }
    std::fs::read(path).map_err(|e| MobileError::Open(format!("{path}: {e}")))
}

/// The office document at `path`, if it is one, with its bytes. Only the first bytes are read of a
/// file that can't be one (a PDF).
pub(crate) fn file_at(path: &str) -> Result<Option<(OfficeFile, Vec<u8>)>, MobileError> {
    use std::io::Read;
    let mut head = [0u8; 8];
    let n = std::fs::File::open(path).and_then(|mut f| f.read(&mut head)).map_err(|e| MobileError::Open(format!("{path}: {e}")))?;
    let head = head.get(..n).unwrap_or_default();
    let ext = std::path::Path::new(path).extension().and_then(|e| e.to_str()).unwrap_or_default();
    let plain = ["csv", "tsv", "txt", "md", "markdown"].iter().any(|e| ext.eq_ignore_ascii_case(e));
    if !(plain || head.starts_with(b"PK\x03\x04") || head.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) || head.starts_with(b"{\\rtf")) {
        return Ok(None);
    }
    let bytes = read(path)?;
    Ok(sniff(&bytes, path).map(|kind| (kind, bytes)))
}

/// Open the office document `kind` from `bytes` (read from `path`).
pub(crate) fn open(
    path: &str,
    kind: OfficeFile,
    bytes: &[u8],
    password: Option<&str>,
    locale: Option<&str>,
) -> Result<Arc<dyn OfficeDoc>, MobileError> {
    Ok(match kind {
        OfficeFile::Word(ext) => Arc::new(crate::word::WordDocument::open(path, ext, bytes, password, locale)?),
        OfficeFile::Slides => Arc::new(crate::slides::SlideDeck::open(path, bytes, password)?),
        OfficeFile::Sheets(ext) => Arc::new(crate::sheets::SheetBook::open(path, ext, bytes, password)?),
        // its slides' text, read by Artefact's own .ppt reader (DeckCraft reads .pptx only)
        OfficeFile::LegacySlides => Arc::new(crate::slides::SlideDeck::open_ppt(path, bytes)?),
    })
}

/// The formats an office document of `kind` can be written as, PDF first.
pub(crate) fn formats(kind: crate::DocumentKind) -> &'static [&'static str] {
    match kind {
        crate::DocumentKind::Word => &["pdf", "docx", "odt", "rtf", "html", "md", "txt"],
        crate::DocumentKind::Slides => &["pdf", "pptx"],
        crate::DocumentKind::Sheets => &["pdf", "xlsx", "csv"],
        crate::DocumentKind::Pdf => &[],
    }
}

/// A refusal of `format` for a document of `kind`.
pub(crate) fn unknown_format(kind: crate::DocumentKind, format: &str) -> MobileError {
    MobileError::Command(format!("a {kind:?} document can't be written as {format}: it can be {}", formats(kind).join(", ")))
}

/// The file name of `path`.
pub(crate) fn file_name(path: &str) -> String {
    std::path::Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.to_string())
}

/// How far above its baseline a glyph's box reaches, and how far below, in ems: the usual ascent
/// and descent of text faces (the box is for highlighting and hit testing, not drawing).
pub(crate) const ASCENT: f32 = 0.8;
pub(crate) const DESCENT: f32 = 0.22;

/// A text glyph showing `text` whose em box runs from `x0` to `x1` along a baseline at `baseline`
/// at `size`, in its own space, which `to_page` maps to page points (a shape's rotation, say).
pub(crate) fn text_glyph(text: String, x0: f64, x1: f64, baseline: f64, size: f64, to_page: kurbo::Affine) -> TextGlyph {
    let (top, bottom) = (baseline - size * f64::from(ASCENT), baseline + size * f64::from(DESCENT));
    let p = |x: f64, y: f64| {
        let q = to_page * kurbo::Point::new(x, y);
        [q.x as f32, q.y as f32]
    };
    // the edge towards the next line (the bottom) first, in the writing direction, then the top back
    let quad = [p(x0, bottom), p(x1, bottom), p(x1, top), p(x0, top)];
    let xs = quad.map(|c| c[0]);
    let ys = quad.map(|c| c[1]);
    let min = |v: [f32; 4]| v.into_iter().fold(f32::INFINITY, f32::min);
    let max = |v: [f32; 4]| v.into_iter().fold(f32::NEG_INFINITY, f32::max);
    let [a, b] = [quad[0], quad[1]];
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = (dx * dx + dy * dy).sqrt();
    let direction = if len > 0.0 { [dx / len, dy / len] } else { [1.0, 0.0] };
    TextGlyph { text, rect: [min(xs), min(ys), max(xs), max(ys)], quad, direction }
}

/// Whether a link goes to the web or to a mail address (the only links the viewer opens).
pub(crate) fn is_web_link(uri: &str) -> bool {
    let lower = uri.trim_start().to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("mailto:")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn office_documents_are_told_from_pdfs_by_their_bytes() {
        assert_eq!(sniff(b"%PDF-1.7\n", "/a/Report.docx"), None);
        assert_eq!(sniff(b"PK\x03\x04....word/document.xml....", "/a/Report.pdf"), Some(OfficeFile::Word("docx")));
        assert_eq!(sniff(b"PK\x03\x04....word/document.xml....", "/a/Letter.dotx"), Some(OfficeFile::Word("dotx")));
        assert_eq!(sniff(b"PK\x03\x04mimetypeapplication/vnd.oasis.opendocument.text", "/a/x"), Some(OfficeFile::Word("odt")));
        assert_eq!(sniff(b"PK\x03\x04....ppt/presentation.xml....", "/a/Deck.pdf"), Some(OfficeFile::Slides));
        assert_eq!(sniff(b"PK\x03\x04xl/workbook.xml", "/a/Book.pdf"), Some(OfficeFile::Sheets("xlsx")));
        assert_eq!(sniff(b"a,b\n1,2\n", "/a/t.csv"), Some(OfficeFile::Sheets("csv")));
        assert_eq!(sniff(b"{\\rtf1\\ansi hello}", "/a/x.txt"), Some(OfficeFile::Word("rtf")));
        assert_eq!(sniff(b"plain words", "/a/notes.docx"), None);
        assert_eq!(sniff(b"plain words", "/a/notes.txt"), Some(OfficeFile::Word("txt")));
        assert_eq!(sniff(b"# Title", "/a/Read me.md"), Some(OfficeFile::Word("md")));
    }

    #[test]
    fn an_encrypted_package_is_what_its_name_says() {
        let mut cfb = vec![0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
        cfb.extend("EncryptedPackage".encode_utf16().flat_map(u16::to_le_bytes));
        assert_eq!(sniff(&cfb, "/a/Locked.docx"), Some(OfficeFile::Word("docx")));
        assert_eq!(sniff(&cfb, "/a/Locked.pptx"), Some(OfficeFile::Slides));
        assert_eq!(sniff(&cfb, "/a/Locked.xlsx"), Some(OfficeFile::Sheets("xlsx")));
        assert_eq!(sniff(&cfb, "/a/Locked.bin"), None);
        let legacy = |stream: &str| {
            let mut b = vec![0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
            b.extend(stream.encode_utf16().flat_map(u16::to_le_bytes));
            b
        };
        assert_eq!(sniff(&legacy("Workbook"), "/a/Old.xls"), Some(OfficeFile::Sheets("xls")));
        assert_eq!(sniff(&legacy("PowerPoint Document"), "/a/Old.ppt"), Some(OfficeFile::LegacySlides));
    }

    fn stored_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut cd = Vec::new();
        for (name, data) in entries {
            let offset = out.len() as u32;
            let nb = name.as_bytes();
            let dl = data.len() as u32;
            out.extend_from_slice(b"PK\x03\x04");
            out.extend_from_slice(&20u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u32.to_le_bytes());
            out.extend_from_slice(&0u32.to_le_bytes());
            out.extend_from_slice(&dl.to_le_bytes());
            out.extend_from_slice(&dl.to_le_bytes());
            out.extend_from_slice(&(nb.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(nb);
            out.extend_from_slice(data);

            cd.extend_from_slice(b"PK\x01\x02");
            cd.extend_from_slice(&20u16.to_le_bytes());
            cd.extend_from_slice(&20u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u32.to_le_bytes());
            cd.extend_from_slice(&0u32.to_le_bytes());
            cd.extend_from_slice(&dl.to_le_bytes());
            cd.extend_from_slice(&dl.to_le_bytes());
            cd.extend_from_slice(&(nb.len() as u16).to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u32.to_le_bytes());
            cd.extend_from_slice(&offset.to_le_bytes());
            cd.extend_from_slice(nb);
        }
        let cd_offset = out.len() as u32;
        let cd_size = cd.len() as u32;
        out.extend_from_slice(&cd);
        let count = entries.len() as u16;
        out.extend_from_slice(b"PK\x05\x06");
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&cd_size.to_le_bytes());
        out.extend_from_slice(&cd_offset.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    #[test]
    fn workbooks_and_decks_with_word_text_or_embedded_word_objects_keep_their_kind() -> Result<(), Box<dyn std::error::Error>> {
        use std::io::Write;

        let word_utf16: Vec<u8> = "WordDocument".encode_utf16().flat_map(u16::to_le_bytes).collect();

        // Real CFB .xls with "WordDocument" inside cell text and an embedded child object.
        let mut xls_buf = std::io::Cursor::new(Vec::new());
        {
            let mut comp = cfb::CompoundFile::create(&mut xls_buf)?;
            comp.create_stream("/Workbook")?.write_all(&word_utf16)?;
            comp.create_storage_all("/ObjectPool/_1")?;
            comp.create_stream("/ObjectPool/_1/WordDocument")?.write_all(b"embedded")?;
        }
        assert_eq!(sniff(&xls_buf.into_inner(), "/a/Sheet.xls"), Some(OfficeFile::Sheets("xls")));

        // Real CFB .ppt with "WordDocument" inside slide text and an embedded child object.
        let mut ppt_buf = std::io::Cursor::new(Vec::new());
        {
            let mut comp = cfb::CompoundFile::create(&mut ppt_buf)?;
            comp.create_stream("/PowerPoint Document")?.write_all(&word_utf16)?;
            comp.create_storage_all("/ObjectPool/_1")?;
            comp.create_stream("/ObjectPool/_1/WordDocument")?.write_all(b"embedded")?;
        }
        assert_eq!(sniff(&ppt_buf.into_inner(), "/a/Deck.ppt"), Some(OfficeFile::LegacySlides));

        // Valid .pptx containing an embedded .docx whose stored bytes include "word/document.xml".
        let embedded = stored_zip(&[("word/document.xml", b"<w:document/>")]);
        let pptx = stored_zip(&[("ppt/embeddings/doc1.docx", &embedded), ("ppt/presentation.xml", b"<p:presentation/>")]);
        assert_eq!(sniff(&pptx, "/a/Deck.pptx"), Some(OfficeFile::Slides));

        // Valid plain .zip containing a nested Word path must not open as a Word document.
        let archive = stored_zip(&[("backup/word/document.xml", b"<w:document/>")]);
        assert_eq!(sniff(&archive, "/a/Archive.zip"), None);
        Ok(())
    }

    #[test]
    fn a_glyph_box_follows_its_transform() {
        let g = text_glyph("a".into(), 0.0, 10.0, 20.0, 10.0, kurbo::Affine::IDENTITY);
        assert_eq!(g.rect, [0.0, 12.0, 10.0, 22.2]);
        assert_eq!(g.direction, [1.0, 0.0]);
        // turned a quarter clockwise, the text runs down the page
        let g = text_glyph("a".into(), 0.0, 10.0, 0.0, 10.0, kurbo::Affine::rotate(std::f64::consts::FRAC_PI_2));
        assert!((g.direction[1] - 1.0).abs() < 1e-5 && g.direction[0].abs() < 1e-5, "{:?}", g.direction);
    }
}
