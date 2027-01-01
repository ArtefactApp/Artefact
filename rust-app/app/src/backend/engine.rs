//! The real engine: `artefact-mobile`'s `MobileSession`, called directly
//! (no UniFFI). Its methods take `&self` and lock inside, so the worker
//! threads of [`super::Hub`] share one session. Documents are the files of
//! the [`Library`]; the engine reads and writes them in place.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use artefact::{DocumentKind, MobileError, MobileSession, TextRange, TileRect};
use serde_json::{Value, json};

use super::library::{Library, kind_of};
use super::source::Source;
use super::*;

/// The engine over the files of a [`Library`].
pub struct EngineSource {
    session: Arc<MobileSession>,
    library: Library,
    /// Our ids to the session's.
    open: Mutex<HashMap<DocId, u64>>,
    /// Passwords used to open protected documents, for temporary copy operations.
    passwords: Mutex<HashMap<DocId, String>>,
    author: Mutex<String>,
}

impl EngineSource {
    pub fn new(library: Library) -> Self {
        artefact::init_logging();
        let session = MobileSession::new();
        session.set_locale("en-US".into());
        EngineSource {
            session,
            library,
            open: Mutex::new(HashMap::new()),
            passwords: Mutex::new(HashMap::new()),
            author: Mutex::new("You".into()),
        }
    }

    /// The library under the engine.
    pub fn library(&self) -> &Library {
        &self.library
    }

    /// The session's id of an open document.
    fn id(&self, doc: DocId) -> Result<u64> {
        self.open.lock().ok().and_then(|m| m.get(&doc).copied()).ok_or(BackendError::NoDocument)
    }

    fn kind(&self, doc: DocId) -> Result<DocumentKind> {
        Ok(self.session.document(self.id(doc)?).map_err(err)?.kind)
    }

    /// Runs tool `name` on the document with `args` (an object; `doc` is added).
    fn run(&self, doc: DocId, name: &str, mut args: Value) -> Result<String> {
        let id = self.id(doc)?;
        if let Some(o) = args.as_object_mut() {
            o.insert("doc".into(), json!(id));
            // Supply the phone's own fonts for scripts beyond the engine's bundled faces.
            if matches!(name, "page_add_text" | "content_update" | "comment_add") && !o.contains_key("fonts") {
                let text_key = if name == "comment_add" {
                    (o.get("type").and_then(Value::as_str) == Some("textbox")).then_some("contents")
                } else {
                    Some("text")
                };
                if let Some(text) = text_key.and_then(|k| o.get(k)).and_then(Value::as_str) {
                    let fonts = crate::host::phone_fonts_for(text);
                    if !fonts.is_empty() {
                        let list: Vec<Value> = fonts.into_iter().map(|(path, index)| json!({ "path": path, "index": index })).collect();
                        o.insert("fonts".into(), Value::Array(list));
                    }
                }
            }
        }
        self.session.execute(name.into(), args.to_string()).map_err(err)
    }

    fn to_info(&self, doc: DocId, i: artefact::DocumentInfo) -> DocInfo {
        let path = i.path.as_ref().map(PathBuf::from);
        let kind = match i.kind {
            DocumentKind::Pdf => DocKind::Pdf,
            DocumentKind::Word => match path.as_deref().and_then(kind_of) {
                Some(DocKind::Text) => DocKind::Text,
                _ => DocKind::Word,
            },
            DocumentKind::Slides => DocKind::Slides,
            DocumentKind::Sheets => DocKind::Sheets,
        };
        DocInfo {
            id: doc,
            kind,
            export_formats: self.session.export_formats(i.id),
            name: i.name,
            path,
            pages: i
                .pages
                .into_iter()
                .map(|p| PageInfo { width: p.width, height: p.height, label: p.label, rotation: p.rotation })
                .collect(),
            generation: i.generation,
            dirty: i.dirty,
            read_only: i.read_only_reason,
            undo: i.undo,
            redo: i.redo,
            encrypted: i.encrypted,
            can_annotate: i.allows_annotation && i.kind == DocumentKind::Pdf,
            can_fill_forms: i.allows_form_filling,
            can_copy: i.allows_copying,
            fields: i.fields,
            has_outline: i.has_outline,
            title: i.title,
            author: i.author,
            file_size: i.file_size,
            subject: i.subject,
            keywords: i.keywords,
            creator: i.creator,
            producer: i.producer,
            pdf_version: i.pdf_version,
            tagged: i.tagged,
            signed: i.signed,
            attachments: i.attachments,
        }
    }

    /// The paragraph rectangles of a Word page: its reading blocks.
    fn word_paragraphs(&self, id: u64, page: u32) -> Result<Vec<Paragraph>> {
        let blocks = self.session.reading_blocks(id, page).map_err(err)?;
        Ok(blocks
            .into_iter()
            .enumerate()
            .filter_map(|(i, b)| {
                let rects = self.session.text_rects(id, b.range.clone()).ok()?;
                let rect = rects.chunks_exact(4).map(rect4).reduce(|a, r| a.union(&r))?;
                let size = rects.chunks_exact(4).next().map_or(11.0, |r| (r[3] - r[1]).max(1.0) / 1.2);
                Some(Paragraph {
                    page,
                    index: i as u32,
                    text: b.text,
                    rect,
                    size,
                    bold: false,
                    italic: false,
                    color: 0,
                    font: String::new(),
                    runs: Vec::new(),
                })
            })
            .collect())
    }
}

/// The weight and slant runs of a `text_paragraphs` entry: byte ranges of
/// `editor_text`, kept only when `text` is the same bytes (the editor joins
/// some rows with a space where the source broke them).
fn engine_runs(p: &Value, text: &str) -> Vec<StyleRun> {
    let editor = p.get("editor_text").and_then(Value::as_str).unwrap_or_default();
    if editor.len() != text.len() || editor.replace('\n', " ") != text.replace('\n', " ") {
        return Vec::new();
    }
    p.get("runs")
        .and_then(Value::as_array)
        .map(|runs| {
            runs.iter()
                .filter_map(|r| {
                    let range = r.get("range")?.as_array()?;
                    let a = range.first()?.as_u64()? as usize;
                    let b = range.get(1)?.as_u64()? as usize;
                    (a < b && b <= text.len() && text.is_char_boundary(a) && text.is_char_boundary(b)).then(|| StyleRun {
                        start: a,
                        end: b,
                        bold: r.get("bold").and_then(Value::as_bool).unwrap_or(false),
                        italic: r.get("italic").and_then(Value::as_bool).unwrap_or(false),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The pictures of a `page_images` answer.
fn parse_images(out: &str) -> Vec<PageImage> {
    let v: Value = serde_json::from_str(out).unwrap_or(Value::Null);
    let rect = |o: &Value, k: &str| -> Option<PtRect> {
        let r: Vec<f32> = o.get(k)?.as_array()?.iter().filter_map(|x| x.as_f64().map(|f| f as f32)).collect();
        (r.len() >= 4).then(|| rect4(&r))
    };
    v.get("images")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|o| {
                    let full = rect(o, "rect")?;
                    Some(PageImage {
                        index: o.get("image")?.as_u64()? as u32,
                        rect: full,
                        visible: rect(o, "visible_rect").unwrap_or(full),
                        form: o.get("kind").and_then(Value::as_str) == Some("form"),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn err(e: MobileError) -> BackendError {
    match e {
        MobileError::NeedsPassword => BackendError::NeedsPassword,
        MobileError::WrongPassword => BackendError::WrongPassword,
        MobileError::NoDocument(_) => BackendError::NoDocument,
        MobileError::Command(s) | MobileError::Open(s) | MobileError::Render(s) => BackendError::Failed(s),
    }
}

fn rect4(v: &[f32]) -> PtRect {
    PtRect::new(v[0], v[1], v[2], v[3])
}

fn rect_of(v: &[f32]) -> PtRect {
    if v.len() >= 4 { rect4(v) } else { PtRect::default() }
}

fn edge(e: artefact::CellEdge) -> CellEdge {
    CellEdge {
        weight: e.weight,
        color: e.color,
        line: match e.line {
            1 => LineStyle::Dashed,
            2 => LineStyle::Dotted,
            3 => LineStyle::Double,
            4 => LineStyle::Hair,
            _ => LineStyle::Solid,
        },
    }
}

fn span(a: CellSpan) -> artefact::CellSpan {
    artefact::CellSpan { row0: a.row0, col0: a.col0, row1: a.row1, col1: a.col1 }
}

fn hex(c: u32) -> String {
    format!("#{:06X}", c & 0xFF_FFFF)
}

/// The engine's premultiplied pixels laid on white: opaque, straight RGBA.
fn on_white(img: artefact::RenderedImage) -> Image {
    let mut rgba = img.rgba;
    for px in rgba.chunks_exact_mut(4) {
        let a = px[3];
        if a != 255 {
            let back = 255 - a;
            px[0] = px[0].saturating_add(back);
            px[1] = px[1].saturating_add(back);
            px[2] = px[2].saturating_add(back);
            px[3] = 255;
        }
    }
    Image { width: img.width, height: img.height, rgba }
}

fn annot_kind(subtype: &str) -> AnnotKind {
    match subtype {
        "Highlight" => AnnotKind::Highlight,
        "Underline" => AnnotKind::Underline,
        "StrikeOut" => AnnotKind::Strikeout,
        "Squiggly" => AnnotKind::Squiggly,
        "Text" => AnnotKind::Note,
        "FreeText" => AnnotKind::TextBox,
        "Ink" => AnnotKind::Ink,
        "Square" | "Circle" | "Line" | "Polygon" | "PolyLine" => AnnotKind::Shape,
        "Stamp" => AnnotKind::Stamp,
        "Sound" => AnnotKind::Sound,
        _ => AnnotKind::Other,
    }
}

fn field_kind(k: &str) -> FieldKind {
    match k {
        "checkbox" => FieldKind::Checkbox,
        "radio" => FieldKind::Radio,
        "button" => FieldKind::Button,
        "combo" => FieldKind::Combo,
        "list" => FieldKind::List,
        "signature" => FieldKind::Signature,
        _ => FieldKind::Text,
    }
}

impl Source for EngineSource {
    fn name(&self) -> &'static str {
        "engine"
    }

    fn library(&self) -> Option<Vec<Document>> {
        Some(self.library.documents())
    }

    fn rescan(&self) {
        self.library.rescan();
    }

    fn recents(&self) -> Vec<DocId> {
        self.library.recents()
    }

    fn touch_recent(&self, doc: DocId) {
        self.library.touch_recent(doc);
    }

    fn set_recents(&self, list: &[DocId]) {
        self.library.set_recents(list);
    }

    fn set_starred(&self, doc: DocId, starred: bool) {
        self.library.set_starred(doc, starred);
    }

    fn rename(&self, doc: DocId, name: &str) -> Result<()> {
        if self.id(doc).is_ok() {
            return Err(BackendError::Failed("Close the document before renaming it".into()));
        }
        self.library.rename(doc, name)
    }

    fn remove(&self, doc: DocId) -> Result<()> {
        if let Ok(id) = self.id(doc) {
            let _ = self.session.close(id, true);
            if let Ok(mut m) = self.open.lock() {
                m.remove(&doc);
            }
        }
        self.library.remove(doc)
    }

    fn recently_deleted(&self) -> Vec<Deleted> {
        self.library.deleted()
    }

    fn restore(&self, id: &str) -> Result<DocId> {
        self.library.restore(id)
    }

    fn purge(&self, id: &str) -> Result<()> {
        self.library.purge(id)
    }

    fn add_path(&self, path: &Path) -> Result<DocId> {
        self.library.add_path(path)
    }

    fn path(&self, doc: DocId) -> Option<PathBuf> {
        self.library.path(doc)
    }

    fn set_author(&self, name: &str) {
        if let Ok(mut a) = self.author.lock() {
            *a = name.to_string();
        }
    }

    fn file_thumbnail(&self, doc: DocId, max_side: u32) -> Result<Image> {
        let path = self.library.path(doc).ok_or(BackendError::NoDocument)?;
        artefact::file_thumbnail(path.to_string_lossy().into_owned(), max_side).map(on_white).map_err(err)
    }

    fn open(&self, doc: DocId, password: Option<&str>) -> Result<DocInfo> {
        if let Ok(id) = self.id(doc) {
            return Ok(self.to_info(doc, self.session.document(id).map_err(err)?));
        }
        let path = self.library.path(doc).ok_or(BackendError::NoDocument)?;
        let info = self
            .session
            .open(path.to_string_lossy().into_owned(), password.map(String::from))
            .map_err(err)?;
        if let Ok(mut m) = self.open.lock() {
            m.insert(doc, info.id);
        }
        if let Some(pw) = password
            && let Ok(mut p) = self.passwords.lock()
        {
            p.insert(doc, pw.to_string());
        }
        self.library.set_pages(doc, info.pages.len() as u32);
        Ok(self.to_info(doc, info))
    }

    fn info(&self, doc: DocId) -> Result<DocInfo> {
        let id = self.id(doc)?;
        Ok(self.to_info(doc, self.session.document(id).map_err(err)?))
    }

    fn close(&self, doc: DocId, discard: bool) -> Result<()> {
        let id = self.id(doc)?;
        self.session.close(id, discard).map_err(err)?;
        if let Ok(mut m) = self.open.lock() {
            m.remove(&doc);
        }
        if let Ok(mut p) = self.passwords.lock() {
            p.remove(&doc);
        }
        Ok(())
    }

    fn render(&self, doc: DocId, page: u32, scale: f32, rect: Option<PxRect>) -> Result<Image> {
        let tile = rect.map(|r| TileRect { x: r.x, y: r.y, width: r.width, height: r.height });
        self.session.render_page(self.id(doc)?, page, scale, tile).map(on_white).map_err(err)
    }

    fn thumbnail(&self, doc: DocId, page: u32, max_side: u32) -> Result<Image> {
        let id = self.id(doc)?;
        let info = self.session.document(id).map_err(err)?;
        let p = info.pages.get(page as usize).ok_or_else(|| {
            BackendError::Failed(format!(
                "page {} is out of range: the document has {} pages",
                page + 1,
                info.pages.len()
            ))
        })?;
        let scale = max_side.clamp(16, 2048) as f32 / p.width.max(p.height).max(1.0);
        self.session.render_page(id, page, scale, None).map(on_white).map_err(err)
    }

    fn page_text(&self, doc: DocId, page: u32) -> Result<PageText> {
        let id = self.id(doc)?;
        if self.kind(doc)? == DocumentKind::Sheets {
            return Ok(PageText::new(page, Vec::new()));
        }
        let n = self.session.glyph_count(id, page).map_err(err)? as usize;
        let mut chars = vec![None; n];
        for b in self.session.reading_blocks(id, page).map_err(err)? {
            for (ch, g) in b.text.chars().zip(b.glyph_of_char.iter()) {
                if let Some(slot) = chars.get_mut(*g as usize)
                    && slot.is_none()
                {
                    *slot = Some(ch);
                }
            }
        }
        let mut glyphs = Vec::with_capacity(n);
        for (i, ch) in chars.into_iter().enumerate() {
            let rect = rect_of(&self.session.glyph_rect(id, page, i as u32).map_err(err)?);
            let ch = match ch {
                Some(c) => c,
                None => self
                    .session
                    .text_of(id, TextRange { page, start: i as u32, end: i as u32 + 1 })
                    .ok()
                    .and_then(|s| s.chars().next())
                    .unwrap_or(' '),
            };
            glyphs.push(Glyph { ch, rect });
        }
        Ok(PageText::new(page, glyphs))
    }

    fn find(&self, doc: DocId, page: u32, query: &str, options: SearchOptions) -> Result<Vec<SearchHit>> {
        let hits = self
            .session
            .find_in_page(self.id(doc)?, page, query.into(), options.case_sensitive, options.whole_words)
            .map_err(err)?;
        Ok(hits
            .into_iter()
            .map(|h| SearchHit {
                page,
                rects: h.rects.chunks_exact(4).map(rect4).collect(),
                context: h.context,
            })
            .collect())
    }

    fn outline(&self, doc: DocId) -> Result<Vec<OutlineEntry>> {
        Ok(self
            .session
            .outline(self.id(doc)?)
            .map_err(err)?
            .into_iter()
            .map(|o| OutlineEntry { title: o.title, level: o.level, page: o.page })
            .collect())
    }

    fn links(&self, doc: DocId, page: u32) -> Result<Vec<Link>> {
        Ok(self
            .session
            .links(self.id(doc)?, page)
            .map_err(err)?
            .into_iter()
            .map(|l| Link { rect: rect_of(&l.rect), uri: l.uri, page: l.page, top: l.top })
            .collect())
    }

    fn annotations(&self, doc: DocId) -> Result<Vec<Annotation>> {
        let all = self.session.comments(self.id(doc)?).map_err(err)?;
        let names: HashMap<(u32, String), u32> =
            all.iter().filter_map(|c| Some(((c.page, c.name.clone()?), c.index))).collect();
        Ok(all
            .iter()
            .map(|c| Annotation {
                at: AnnotRef { page: c.page, index: c.index },
                kind: annot_kind(&c.subtype),
                subtype: c.subtype.clone(),
                rect: rect_of(&c.rect),
                color: c.color,
                contents: c.contents.clone().unwrap_or_default(),
                author: c.author.clone().unwrap_or_default(),
                opacity: c.opacity,
                width: c.width,
                modified: c.modified.clone().unwrap_or_default(),
                reply_to: c.reply_to.as_ref().and_then(|r| names.get(&(c.page, r.clone())).copied()),
                locked: c.locked,
            })
            .collect())
    }

    fn add_annotation(&self, doc: DocId, a: &NewAnnotation) -> Result<String> {
        let author = self.author.lock().map(|a| a.clone()).unwrap_or_default();
        let page = a.page() + 1;
        let args = match a {
            NewAnnotation::Markup { kind, rects, color, opacity, contents, .. } => {
                let quads: Vec<[f32; 8]> =
                    rects.iter().map(|r| [r.x0, r.y0, r.x1, r.y0, r.x0, r.y1, r.x1, r.y1]).collect();
                let kind = match kind {
                    MarkupKind::Highlight => "highlight",
                    MarkupKind::Underline => "underline",
                    MarkupKind::Strikeout => "strikeout",
                };
                json!({ "page": page, "type": kind, "quads": quads, "color": hex(*color), "opacity": opacity,
                        "contents": contents, "author": author })
            }
            NewAnnotation::Note { at, contents, color, .. } => {
                json!({ "page": page, "type": "note", "at": at, "contents": contents, "color": hex(*color), "author": author })
            }
            NewAnnotation::TextBox { rect, contents, color, font_size, .. } => json!({
                "page": page, "type": "textbox", "rect": [rect.x0, rect.y0, rect.x1, rect.y1], "contents": contents,
                "color": hex(*color), "font_size": font_size, "author": author
            }),
            NewAnnotation::Ink { strokes, color, opacity, width, .. } => json!({
                "page": page, "type": "ink", "strokes": strokes, "color": hex(*color), "opacity": opacity,
                "width": width, "author": author
            }),
            NewAnnotation::Sound { at, path, .. } => {
                json!({ "page": page, "type": "sound", "at": at, "path": path, "author": author })
            }
        };
        self.run(doc, "comment_add", args)
    }

    fn edit_annotation(&self, doc: DocId, at: AnnotRef, edit: &AnnotEdit) -> Result<String> {
        let mut args = json!({ "page": at.page + 1, "index": at.index + 1 });
        let o = args.as_object_mut().expect("an object");
        if let Some(c) = edit.color {
            o.insert("color".into(), json!(hex(c)));
        }
        if let Some(t) = &edit.contents {
            o.insert("contents".into(), json!(t));
        }
        if let Some(v) = edit.opacity {
            o.insert("opacity".into(), json!(v));
        }
        if let Some(v) = edit.width {
            o.insert("width".into(), json!(v));
        }
        if let Some(v) = edit.offset {
            o.insert("move".into(), json!(v));
        }
        if let Some(r) = edit.rect {
            o.insert("rect".into(), json!([r.x0, r.y0, r.x1, r.y1]));
        }
        self.run(doc, "comment_edit", args)
    }

    fn delete_annotation(&self, doc: DocId, at: AnnotRef) -> Result<String> {
        self.run(doc, "comment_delete", json!({ "page": at.page + 1, "index": at.index + 1 }))
    }

    fn reply(&self, doc: DocId, to: AnnotRef, text: &str) -> Result<String> {
        let author = self.author.lock().map(|a| a.clone()).unwrap_or_default();
        self.run(
            doc,
            "comment_reply",
            json!({ "page": to.page + 1, "index": to.index + 1, "text": text, "author": author }),
        )
    }

    fn fill_sign(&self, doc: DocId, m: &FillSign) -> Result<String> {
        let author = self.author.lock().map(|a| a.clone()).unwrap_or_default();
        let kind = match m.kind {
            FillSignKind::Text => "text",
            FillSignKind::Cross => "cross",
            FillSignKind::Check => "check",
            FillSignKind::Dot => "dot",
            FillSignKind::Line => "line",
            FillSignKind::Signature => "signature",
            FillSignKind::Initials => "initials",
        };
        let mut args = json!({ "page": m.page + 1, "type": kind, "at": m.at, "author": author });
        let o = args.as_object_mut().expect("an object");
        if let Some(t) = &m.text {
            o.insert("text".into(), json!(t));
        }
        if let Some(p) = &m.image {
            o.insert("path".into(), json!(p.to_string_lossy()));
        }
        if let Some(s) = m.font_size {
            o.insert("font_size".into(), json!(s));
        }
        self.run(doc, "fill_sign_add", args)
    }

    fn signatures(&self, doc: DocId) -> Result<Vec<Signature>> {
        let out = self.run(doc, "sign_list", json!({}))?;
        let v: Value = serde_json::from_str(&out).unwrap_or(Value::Null);
        let text =
            |s: &Value, k: &str| s.get(k).and_then(Value::as_str).filter(|t| !t.is_empty()).map(String::from);
        Ok(v.get("signatures")
            .and_then(Value::as_array)
            .map(|list| {
                list.iter()
                    .map(|s| {
                        let rect: Vec<f32> = s
                            .get("rect")
                            .and_then(Value::as_array)
                            .map(|r| r.iter().filter_map(|x| x.as_f64().map(|f| f as f32)).collect())
                            .unwrap_or_default();
                        let cert_name =
                            s.get("certificate").and_then(|c| text(c, "name").or_else(|| text(c, "subject")));
                        Signature {
                            field: text(s, "field").unwrap_or_default(),
                            signed: s.get("signed").and_then(Value::as_bool).unwrap_or(false),
                            status: text(s, "status").unwrap_or_else(|| "unsigned".into()),
                            signer: text(s, "signer").or(cert_name),
                            date: text(s, "date"),
                            reason: text(s, "reason"),
                            location: text(s, "location"),
                            page: s
                                .get("page")
                                .and_then(Value::as_u64)
                                .filter(|p| *p >= 1)
                                .map(|p| p as u32 - 1),
                            rect: (rect.len() == 4).then(|| rect4(&rect)),
                            certify: s
                                .get("certify")
                                .and_then(Value::as_u64)
                                .filter(|c| (1..=3).contains(c))
                                .map(|c| c as u8),
                            modification: text(s, "modification").unwrap_or_else(|| "none".into()),
                            json: s.to_string(),
                        }
                    })
                    .collect()
            })
            .unwrap_or_default())
    }

    fn sign(&self, doc: DocId, r: &SignRequest) -> Result<String> {
        let id = self.id(doc)?;
        let out = self
            .session
            .document(id)
            .map_err(err)?
            .path
            .ok_or(BackendError::Failed("the document has no file".into()))?;
        let mut args = json!({ "id": r.id.to_string_lossy(), "password": r.password, "out": out });
        let o = args.as_object_mut().expect("an object");
        if let Some(t) = &r.reason {
            o.insert("reason".into(), json!(t));
        }
        if let Some(t) = &r.location {
            o.insert("location".into(), json!(t));
        }
        match (&r.field, r.page, r.rect) {
            (Some(f), _, _) => {
                o.insert("field".into(), json!(f));
            }
            (None, Some(p), rect) => {
                o.insert("page".into(), json!(p + 1));
                if let Some(q) = rect {
                    o.insert("rect".into(), json!([q.x0, q.y0, q.x1, q.y1]));
                }
            }
            _ => return Err(BackendError::Failed("say which field to sign, or where".into())),
        }
        match &r.look {
            SignLook::Name => {}
            SignLook::Text(t) => {
                o.insert("graphic".into(), json!({ "text": t }));
            }
            SignLook::Image(p) => {
                o.insert("graphic".into(), json!({ "image": p.to_string_lossy() }));
            }
        }
        self.run(doc, "sign_document", args)
    }

    fn form_fields(&self, doc: DocId) -> Result<Vec<FormField>> {
        Ok(self
            .session
            .widgets(self.id(doc)?)
            .map_err(err)?
            .into_iter()
            .map(|w| FormField {
                name: w.field,
                kind: field_kind(&w.kind),
                page: w.page,
                rect: rect_of(&w.rect),
                value: w.value,
                on: w.on,
                export: w.export,
                options: w.options.chunks_exact(2).map(|p| (p[0].clone(), p[1].clone())).collect(),
                read_only: w.read_only,
                multiline: w.multiline,
                password: w.password,
                max_length: w.max_length,
            })
            .collect())
    }

    fn set_fields(&self, doc: DocId, values: &[(String, FieldValue)]) -> Result<String> {
        let map: serde_json::Map<String, Value> = values
            .iter()
            .map(|(k, v)| {
                let v = match v {
                    FieldValue::Text(t) | FieldValue::Choice(t) => json!(t),
                    FieldValue::On(b) => json!(b),
                };
                (k.clone(), v)
            })
            .collect();
        self.run(doc, "form_fill", json!({ "values": map }))
    }

    fn undo(&self, doc: DocId) -> Result<String> {
        let id = self.id(doc)?;
        match self.kind(doc)? {
            DocumentKind::Word => {
                self.session.word_command(id, "edit.undo".into(), String::new()).map_err(err)
            }
            DocumentKind::Sheets => self
                .session
                .sheet_command(
                    id,
                    0,
                    artefact::CellSpan { row0: 0, col0: 0, row1: 0, col1: 0 },
                    "edit.undo".into(),
                    String::new(),
                )
                .map_err(err),
            _ => self.run(doc, "edit_undo", json!({})),
        }
    }

    fn redo(&self, doc: DocId) -> Result<String> {
        let id = self.id(doc)?;
        match self.kind(doc)? {
            DocumentKind::Word => {
                self.session.word_command(id, "edit.redo".into(), String::new()).map_err(err)
            }
            DocumentKind::Sheets => self
                .session
                .sheet_command(
                    id,
                    0,
                    artefact::CellSpan { row0: 0, col0: 0, row1: 0, col1: 0 },
                    "edit.redo".into(),
                    String::new(),
                )
                .map_err(err),
            _ => self.run(doc, "edit_redo", json!({})),
        }
    }

    fn page_op(&self, doc: DocId, op: &PageOp) -> Result<String> {
        let one = |p: &[u32]| p.iter().map(|x| x + 1).collect::<Vec<_>>();
        match op {
            PageOp::Rotate { pages, degrees } => {
                self.run(doc, "page_rotate", json!({ "pages": one(pages), "degrees": degrees }))
            }
            PageOp::Delete { pages } => self.run(doc, "page_delete", json!({ "pages": one(pages) })),
            PageOp::Move { from, to } => {
                // The engine counts `to` before the move: after a later page is one further on.
                let target = if to > from { to + 2 } else { to + 1 };
                self.run(doc, "page_move", json!({ "pages": [from + 1], "to": target }))
            }
            PageOp::InsertBlank { at } => self.run(doc, "page_insert_blank", json!({ "at": at + 1 })),
            PageOp::InsertFile { path, at } => {
                self.run(doc, "page_insert_file", json!({ "path": path.to_string_lossy(), "at": at + 1 }))
            }
            PageOp::Extract { pages, out } => {
                self.run(doc, "page_extract", json!({ "pages": one(pages), "out": out.to_string_lossy() }))
            }
        }
    }

    fn save(&self, doc: DocId, to: Option<&Path>) -> Result<String> {
        let id = self.id(doc)?;
        let info = self.session.document(id).map_err(err)?;
        if info.kind == DocumentKind::Pdf {
            return match to {
                None => self.run(doc, "doc_save", json!({})),
                Some(p) => self.run(doc, "doc_save", json!({ "path": p.to_string_lossy(), "full": true })),
            };
        }
        let path = match to {
            Some(p) => p.to_string_lossy().into_owned(),
            None => info.path.ok_or(BackendError::Failed("the document has no file".into()))?,
        };
        self.session.save_office(id, path).map_err(err).map(|_| String::new())
    }

    fn export(&self, doc: DocId, format: &str, path: &Path) -> Result<String> {
        let id = self.id(doc)?;
        let format = format.to_ascii_lowercase();
        if self.kind(doc)? == DocumentKind::Pdf {
            if format == "txt" {
                // The words of every page, a blank line between pages.
                let n = self.session.document(id).map_err(err)?.pages.len() as u32;
                let mut pages = Vec::with_capacity(n as usize);
                for p in 0..n {
                    pages.push(self.session.page_plain_text(id, p).map_err(err)?.trim().to_string());
                }
                if pages.iter().all(String::is_empty) {
                    return Err(BackendError::Failed("no text to export".into()));
                }
                std::fs::write(path, pages.join("\n\n")).map_err(|e| BackendError::Failed(e.to_string()))?;
                return Ok(String::new());
            }
            return if format == "pdf" {
                self.run(doc, "doc_save", json!({ "path": path.to_string_lossy(), "full": true }))
            } else {
                self.run(doc, "doc_export_office", json!({ "path": path.to_string_lossy() }))
            };
        }
        self.session
            .export_office(id, format, path.to_string_lossy().into_owned())
            .map_err(err)
            .map(|_| String::new())
    }

    fn tool(&self, doc: DocId, name: &str, args_json: &str) -> Result<String> {
        let mut args: Value = if args_json.trim().is_empty() {
            json!({})
        } else {
            serde_json::from_str(args_json)
                .map_err(|e| BackendError::Failed(format!("{name}: bad arguments: {e}")))?
        };
        match name {
            // The viewer's own queries (not engine tools).
            "artefact_attachments" => {
                let list = self.session.attachments(self.id(doc)?).map_err(err)?;
                Ok(Value::Array(
                    list.into_iter()
                        .enumerate()
                        .map(|(i, a)| json!({ "index": i, "name": a.name, "size": a.size, "on_page": a.on_page }))
                        .collect(),
                )
                .to_string())
            }
            "artefact_save_attachment" => {
                let index = args.get("index").and_then(Value::as_u64).unwrap_or(0) as u32;
                let path = args.get("path").and_then(Value::as_str).unwrap_or_default().to_string();
                self.session.save_attachment(self.id(doc)?, index, path).map_err(err)
            }
            // The recording of a voice comment as a WAV file at `path`.
            "artefact_sound" => {
                let n = |k: &str| args.get(k).and_then(Value::as_u64).unwrap_or(0) as u32;
                let path = args.get("path").and_then(Value::as_str).unwrap_or_default().to_string();
                self.session.save_sound(self.id(doc)?, n("page"), n("index"), path).map_err(err).map(|_| String::new())
            }
            // Trusted signers: certificates kept in `dir`, `field`'s added (or
            // removed), then all given to the engine.
            "artefact_trust" => {
                let id = self.id(doc)?;
                let dir = PathBuf::from(args.get("dir").and_then(Value::as_str).unwrap_or_default());
                std::fs::create_dir_all(&dir).map_err(|e| BackendError::Failed(e.to_string()))?;
                let file_of = |der: &[u8]| {
                    use std::hash::{Hash as _, Hasher as _};
                    let mut h = std::collections::hash_map::DefaultHasher::new();
                    der.hash(&mut h);
                    dir.join(format!("{:016x}.cer", h.finish()))
                };
                if let Some(field) = args.get("field").and_then(Value::as_str)
                    && let Some(der) = self.session.signer_certificate(id, field.to_string()).map_err(err)?
                {
                    if args.get("remove").and_then(Value::as_bool).unwrap_or(false) {
                        let _ = std::fs::remove_file(file_of(&der));
                    } else {
                        std::fs::write(file_of(&der), &der).map_err(|e| BackendError::Failed(e.to_string()))?;
                    }
                }
                let paths: Vec<String> = std::fs::read_dir(&dir)
                    .into_iter()
                    .flatten()
                    .flatten()
                    .map(|e| e.path().to_string_lossy().into_owned())
                    .collect();
                self.session
                    .execute("sign_trust".into(), json!({ "clear": true, "paths": paths }).to_string())
                    .map_err(err)?;
                let fields: Vec<String> = self
                    .signatures(doc)?
                    .into_iter()
                    .filter(|s| {
                        s.signed
                            && self
                                .session
                                .signer_certificate(id, s.field.clone())
                                .ok()
                                .flatten()
                                .is_some_and(|der| file_of(&der).is_file())
                    })
                    .map(|s| s.field)
                    .collect();
                Ok(json!({ "fields": fields }).to_string())
            }
            "artefact_highlights" => {
                let flag = |k: &str| args.get(k).and_then(Value::as_bool).unwrap_or(false);
                self.session.export_highlights(self.id(doc)?, flag("markdown"), flag("notes")).map_err(err)
            }
            // Document-less tools: do not require `doc` to be open or inject it.
            "doc_combine" | "doc_create" | "doc_create_multiple" | "ocr_status" => {
                self.session.execute(name.into(), args.to_string()).map_err(err)
            }
            // Write a protected or unlocked copy without modifying the open document.
            "doc_protect" | "doc_unprotect" if args.get("path").and_then(Value::as_str).is_some() => {
                let out_path = args["path"].as_str().unwrap_or_default().to_string();
                let id = self.id(doc)?;
                let info = self.session.document(id).map_err(err)?;
                let src = info
                    .path
                    .ok_or_else(|| BackendError::Failed("the document has no file".into()))?;
                let pw = self.passwords.lock().ok().and_then(|p| p.get(&doc).cloned());
                let mut open_args = json!({ "path": src });
                if let (Some(pw), Some(o)) = (pw, open_args.as_object_mut()) {
                    o.insert("password".into(), json!(pw));
                }
                let opened = self
                    .session
                    .execute("doc_open".into(), open_args.to_string())
                    .map_err(err)?;
                let copy = serde_json::from_str::<Value>(&opened)
                    .ok()
                    .and_then(|v| v.get("doc").and_then(Value::as_u64))
                    .ok_or_else(|| BackendError::Failed("could not open a copy".into()))?;
                let mut tool_args = args.clone();
                if let Some(o) = tool_args.as_object_mut() {
                    o.remove("path");
                    o.insert("doc".into(), json!(copy));
                }
                let res = (|| {
                    self.session.execute(name.into(), tool_args.to_string()).map_err(err)?;
                    self.session
                        .execute(
                            "doc_save".into(),
                            json!({ "doc": copy, "path": out_path, "full": true }).to_string(),
                        )
                        .map_err(err)?;
                    Ok(json!({ "path": out_path }).to_string())
                })();
                let _ = self.session.execute(
                    "doc_close".into(),
                    json!({ "doc": copy, "discard_changes": true }).to_string(),
                );
                res
            }
            // The recording of a voice comment, written to a WAV file for the player.
            "annotation_sound" => {
                let id = self.id(doc)?;
                let n = |k: &str| args.get(k).and_then(Value::as_u64).unwrap_or(0) as u32;
                let path = args
                    .get("path")
                    .and_then(Value::as_str)
                    .ok_or_else(|| BackendError::Failed("missing output path".into()))?
                    .to_string();
                self.session.save_sound(id, n("page"), n("index"), path).map_err(err)?;
                Ok("{}".into())
            }
            // Convert typed or pasted text (Markdown/plain) into a saved PDF.
            "artefact_text_to_pdf" => {
                let text = args.get("text").and_then(Value::as_str).unwrap_or_default();
                let out_path = args
                    .get("path")
                    .and_then(Value::as_str)
                    .ok_or_else(|| BackendError::Failed("missing output path".into()))?;
                let tmp = std::env::temp_dir().join(format!(
                    "artefact-text-{}.md",
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map_or(0, |d| d.as_nanos())
                ));
                std::fs::write(&tmp, text)
                    .map_err(|e| BackendError::Failed(format!("could not write text: {e}")))?;
                // Laid out by the Word engine, so Markdown headings, lists and
                // emphasis are set as such.
                let res = self
                    .session
                    .open(tmp.to_string_lossy().into_owned(), None)
                    .map_err(err)
                    .and_then(|d| {
                        let out = self.session.export_office(d.id, "pdf".into(), out_path.to_string()).map_err(err);
                        let _ = self.session.close(d.id, true);
                        out
                    });
                let _ = std::fs::remove_file(&tmp);
                res?;
                Ok(json!({ "path": out_path }).to_string())
            }
            // Scan's preview of one page: the photo at `path` (small) cropped to `corners` (shares),
            // straightened and in the look (`mode`, `level`) as the save makes it, as a PNG at `out`.
            "artefact_scan_preview" => {
                let s = |k: &str| args.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
                let (src, out, mode) = (s("path"), s("out"), s("mode"));
                let level = args.get("level").and_then(Value::as_f64).unwrap_or(0.0);
                let shares: Vec<f64> = args
                    .get("corners")
                    .and_then(Value::as_array)
                    .map(|a| a.iter().filter_map(Value::as_f64).collect())
                    .unwrap_or_default();
                let created = self
                    .session
                    .execute("doc_create".into(), json!({ "from": "images", "paths": [src], "name": "Preview" }).to_string())
                    .map_err(err)?;
                let id = serde_json::from_str::<Value>(&created)
                    .ok()
                    .and_then(|v| v.get("doc").and_then(Value::as_u64))
                    .ok_or_else(|| BackendError::Failed("could not read the photo".into()))?;
                let res = (|| {
                    let info = self.session.execute("doc_info".into(), json!({ "doc": id }).to_string()).map_err(err)?;
                    let page = serde_json::from_str::<Value>(&info).ok().and_then(|v| v["pages"].get(0).cloned());
                    let w = page.as_ref().and_then(|p| p["width"].as_f64()).unwrap_or(0.0);
                    let h = page.as_ref().and_then(|p| p["height"].as_f64()).unwrap_or(0.0);
                    let whole = shares.len() != 8 || shares == [0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0];
                    if !(mode == "original" && whole) {
                        let pts: Vec<f64> = if shares.len() == 8 {
                            shares.iter().enumerate().map(|(k, v)| v * if k % 2 == 0 { w } else { h }).collect()
                        } else {
                            vec![0.0, 0.0, w, 0.0, w, h, 0.0, h]
                        };
                        self.session
                            .execute(
                                "page_enhance_camera".into(),
                                json!({ "doc": id, "page": 1, "corners": pts, "mode": mode, "level": level }).to_string(),
                            )
                            .map_err(err)?;
                    }
                    let info = self.session.execute("doc_info".into(), json!({ "doc": id }).to_string()).map_err(err)?;
                    let page = serde_json::from_str::<Value>(&info).ok().and_then(|v| v["pages"].get(0).cloned());
                    let side = page.map_or(w.max(h), |p| p["width"].as_f64().unwrap_or(w).max(p["height"].as_f64().unwrap_or(h)));
                    let scale = (900.0 / side.max(1.0)).clamp(0.2, 4.0) as f32;
                    let img = self.session.render_page(id, 0, scale, None).map(on_white).map_err(err)?;
                    let png = image::RgbaImage::from_raw(img.width, img.height, img.rgba)
                        .ok_or_else(|| BackendError::Failed("could not draw the page".into()))?;
                    png.save(&out).map_err(|e| BackendError::Failed(e.to_string()))?;
                    Ok(json!({ "path": out }).to_string())
                })();
                let _ = self.session.execute("doc_close".into(), json!({ "doc": id, "discard_changes": true }).to_string());
                res
            }
            // Build a PDF from scan image paths, apply crop/look, run OCR if available, and save.
            "artefact_scan_save" => {
                let out_path = args
                    .get("path")
                    .and_then(Value::as_str)
                    .ok_or_else(|| BackendError::Failed("missing output path".into()))?
                    .to_string();
                let paths = args
                    .get("paths")
                    .and_then(Value::as_array)
                    .cloned()
                    .ok_or_else(|| BackendError::Failed("no scan pages".into()))?;
                if paths.is_empty() {
                    return Err(BackendError::Failed("no scan pages".into()));
                }
                let title = args.get("title").and_then(Value::as_str).unwrap_or("Scan");
                let mode = args.get("mode").and_then(Value::as_str).unwrap_or("auto");
                let level = args.get("level").and_then(Value::as_f64).unwrap_or(0.0);
                let corners = args.get("corners").and_then(Value::as_array).cloned().unwrap_or_default();
                let created = self
                    .session
                    .execute(
                        "doc_create".into(),
                        json!({ "from": "images", "paths": paths, "name": title }).to_string(),
                    )
                    .map_err(err);
                for p in &paths {
                    if let Some(s) = p.as_str()
                        && s.contains("artefact-scan-")
                    {
                        let _ = std::fs::remove_file(s);
                    }
                }
                let created = created?;
                let id = serde_json::from_str::<Value>(&created)
                    .ok()
                    .and_then(|v| v.get("doc").and_then(Value::as_u64))
                    .ok_or_else(|| BackendError::Failed("could not create scan PDF".into()))?;
                let res = (|| {
                    let info = self.session.execute("doc_info".into(), json!({ "doc": id }).to_string()).ok();
                    let page_sizes = info
                        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
                        .and_then(|v| v.get("pages").and_then(Value::as_array).cloned())
                        .unwrap_or_default();
                    for (i, sz) in page_sizes.iter().enumerate() {
                        let w = sz.get("width").and_then(Value::as_f64).unwrap_or(0.0);
                        let h = sz.get("height").and_then(Value::as_f64).unwrap_or(0.0);
                        let c = corners.get(i).and_then(Value::as_array);
                        let whole = c.is_none_or(|arr| arr.len() < 8);
                        if mode == "original" && whole {
                            continue;
                        }
                        let mut pts = Vec::with_capacity(8);
                        if let Some(arr) = c.filter(|a| a.len() >= 8) {
                            for (k, v) in arr.iter().take(8).enumerate() {
                                pts.push(v.as_f64().unwrap_or(0.0) * if k % 2 == 0 { w } else { h });
                            }
                        } else {
                            pts.extend([0.0, 0.0, w, 0.0, w, h, 0.0, h]);
                        }
                        let _ = self.session.execute(
                            "page_enhance_camera".into(),
                            json!({
                                "doc": id,
                                "page": i + 1,
                                "corners": pts,
                                "mode": mode,
                                "level": level
                            })
                            .to_string(),
                        );
                    }
                    let ocr_ok = self
                        .session
                        .execute("ocr_status".into(), "{}".into())
                        .ok()
                        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
                        .and_then(|v| v.get("available").and_then(Value::as_bool))
                        .unwrap_or(false);
                    if ocr_ok {
                        // The language Settings chose; the engine refuses one it has no model for.
                        let lang = super::OCR_LANGUAGE.lock().map(|l| l.clone()).unwrap_or_default();
                        let chosen = (!lang.is_empty()).then(|| {
                            self.session.execute(
                                "ocr_recognize".into(),
                                json!({ "doc": id, "language": lang }).to_string(),
                            )
                        });
                        if !matches!(chosen, Some(Ok(_))) {
                            let _ = self
                                .session
                                .execute("ocr_recognize".into(), json!({ "doc": id }).to_string());
                        }
                    }
                    self.session
                        .execute(
                            "doc_save".into(),
                            json!({ "doc": id, "path": out_path, "full": true }).to_string(),
                        )
                        .map_err(err)?;
                    Ok(json!({ "path": out_path }).to_string())
                })();
                let _ = self.session.execute(
                    "doc_close".into(),
                    json!({ "doc": id, "discard_changes": true }).to_string(),
                );
                res
            }
            // Strip any accidental null fields before forwarding to `run`.
            _ => {
                if let Some(o) = args.as_object_mut() {
                    o.retain(|_, v| !v.is_null());
                }
                self.run(doc, name, args)
            }
        }
    }

    fn sheets(&self, doc: DocId) -> Result<Vec<SheetInfo>> {
        Ok(self
            .session
            .sheets(self.id(doc)?)
            .map_err(err)?
            .into_iter()
            .map(|s| SheetInfo {
                name: s.name,
                rows: s.rows,
                cols: s.cols,
                frozen_rows: s.frozen_rows,
                frozen_cols: s.frozen_cols,
                gridlines: s.gridlines,
                hidden: s.hidden,
                tab_color: s.tab_color,
            })
            .collect())
    }

    fn sheet_axes(&self, doc: DocId, sheet: u32, rows: u32, cols: u32) -> Result<SheetAxes> {
        let a = self.session.sheet_axes(self.id(doc)?, sheet, 0, rows, 0, cols).map_err(err)?;
        Ok(SheetAxes { col_widths: a.col_widths, row_heights: a.row_heights })
    }

    fn sheet_cells(&self, doc: DocId, w: CellWindow) -> Result<Vec<Cell>> {
        let cells =
            self.session.sheet_cells(self.id(doc)?, w.sheet, w.row0, w.rows, w.col0, w.cols).map_err(err)?;
        Ok(cells
            .into_iter()
            .map(|c| Cell {
                row: c.row,
                col: c.col,
                text: c.text,
                fill: c.fill,
                ink: c.ink,
                bold: c.bold,
                italic: c.italic,
                underline: c.underline,
                strike: c.strike,
                size: c.size,
                align: match c.align.as_str() {
                    "c" => HAlign::Center,
                    "r" => HAlign::Right,
                    _ => HAlign::Left,
                },
                valign: match c.valign.as_str() {
                    "t" => VAlign::Top,
                    "c" => VAlign::Center,
                    _ => VAlign::Bottom,
                },
                wrap: c.wrap,
                face: match c.face {
                    1 => FontFace::Serif,
                    2 => FontFace::Mono,
                    _ => FontFace::Sans,
                },
                indent: c.indent,
                rotation: c.rotation,
                bar: c.bar,
                bar_color: c.bar_color,
                link: c.link,
                left: edge(c.left),
                top: edge(c.top),
                right: edge(c.right),
                bottom: edge(c.bottom),
            })
            .collect())
    }

    fn sheet_pictures(&self, doc: DocId, sheet: u32) -> Result<Vec<SheetPicture>> {
        Ok(self
            .session
            .sheet_pictures(self.id(doc)?, sheet)
            .map_err(err)?
            .into_iter()
            .map(|p| SheetPicture { x: p.x, y: p.y, width: p.width, height: p.height, data: p.data })
            .collect())
    }

    fn sheet_charts(&self, doc: DocId, sheet: u32) -> Result<Vec<SheetChart>> {
        Ok(self
            .session
            .sheet_charts(self.id(doc)?, sheet)
            .map_err(err)?
            .into_iter()
            .map(|c| SheetChart {
                x: c.x,
                y: c.y,
                width: c.width,
                height: c.height,
                chart_width: c.chart_width,
                chart_height: c.chart_height,
                prims: c.prims,
            })
            .collect())
    }

    fn sheet_stats(&self, doc: DocId, sheet: u32, area: CellSpan) -> Result<SheetStats> {
        let s = self.session.sheet_stats(self.id(doc)?, sheet, span(area)).map_err(err)?;
        Ok(SheetStats { filled: s.filled, numbers: s.numbers, sum: s.sum, min: s.min, max: s.max })
    }

    fn sheet_find(
        &self,
        doc: DocId,
        sheet: u32,
        query: &str,
        case_sensitive: bool,
        limit: u32,
    ) -> Result<Vec<CellSpan>> {
        Ok(self
            .session
            .sheet_find(self.id(doc)?, sheet, query.into(), case_sensitive, limit)
            .map_err(err)?
            .into_iter()
            .map(|m| CellSpan { row0: m.row0, col0: m.col0, row1: m.row1, col1: m.col1 })
            .collect())
    }

    fn sheet_merges(&self, doc: DocId, sheet: u32) -> Result<Vec<CellSpan>> {
        Ok(self
            .session
            .sheet_merges(self.id(doc)?, sheet)
            .map_err(err)?
            .into_iter()
            .map(|m| CellSpan { row0: m.row0, col0: m.col0, row1: m.row1, col1: m.col1 })
            .collect())
    }

    fn sheet_input(&self, doc: DocId, sheet: u32, row: u32, col: u32) -> Result<String> {
        self.session.sheet_input(self.id(doc)?, sheet, row, col).map_err(err)
    }

    fn set_cell(&self, doc: DocId, sheet: u32, row: u32, col: u32, input: &str) -> Result<String> {
        self.session
            .sheet_set_cell(self.id(doc)?, sheet, row, col, input.into())
            .map_err(err)
            .map(|_| String::new())
    }

    fn sheet_command(
        &self,
        doc: DocId,
        sheet: u32,
        area: CellSpan,
        command: &str,
        params: &str,
    ) -> Result<String> {
        self.session
            .sheet_command(self.id(doc)?, sheet, span(area), command.into(), params.into())
            .map_err(err)
    }

    fn paragraphs(&self, doc: DocId, page: u32) -> Result<Vec<Paragraph>> {
        let id = self.id(doc)?;
        match self.kind(doc)? {
            DocumentKind::Pdf => {
                let out = self.run(doc, "text_paragraphs", json!({ "page": page + 1 }))?;
                let v: Value = serde_json::from_str(&out).unwrap_or(Value::Null);
                let list = v.get("paragraphs").and_then(Value::as_array).cloned().unwrap_or_default();
                Ok(list
                    .iter()
                    .filter_map(|p| {
                        let rect: Vec<f32> = p
                            .get("rect")?
                            .as_array()?
                            .iter()
                            .filter_map(|x| x.as_f64().map(|f| f as f32))
                            .collect();
                        let font = p.get("font").and_then(Value::as_str).unwrap_or_default();
                        let text = p
                            .get("edit_text")
                            .and_then(Value::as_str)
                            .filter(|t| !t.is_empty())
                            .or_else(|| p.get("text").and_then(Value::as_str))
                            .unwrap_or_default();
                        let color = p
                            .get("color")
                            .and_then(Value::as_str)
                            .and_then(|c| u32::from_str_radix(c.trim_start_matches('#'), 16).ok())
                            .unwrap_or(0);
                        Some(Paragraph {
                            page,
                            index: p.get("paragraph")?.as_u64()? as u32,
                            text: text.to_string(),
                            rect: (rect.len() >= 4).then(|| rect4(&rect))?,
                            size: p.get("size").and_then(Value::as_f64).unwrap_or(12.0) as f32,
                            bold: p.get("bold").and_then(Value::as_bool).unwrap_or(font.contains("Bold")),
                            italic: p
                                .get("italic")
                                .and_then(Value::as_bool)
                                .unwrap_or(font.contains("Italic")),
                            color,
                            font: font.to_string(),
                            runs: engine_runs(p, text),
                        })
                    })
                    .collect())
            }
            DocumentKind::Word => self.word_paragraphs(id, page),
            _ => Ok(Vec::new()),
        }
    }

    fn word_marks(&self, doc: DocId, page: u32) -> Result<Vec<WordMark>> {
        if self.kind(doc)? != DocumentKind::Word {
            return Ok(Vec::new());
        }
        let marks = self.session.word_marks(self.id(doc)?, page).map_err(err)?;
        Ok(marks
            .into_iter()
            .map(|m| WordMark { kind: m.kind, rect: PtRect::new(m.x0, m.y0, m.x1, m.y1), width: m.width, color: m.color })
            .collect())
    }

    fn page_images(&self, doc: DocId, page: u32) -> Result<Vec<PageImage>> {
        match self.kind(doc)? {
            DocumentKind::Pdf => {
                let out = self.run(doc, "page_images", json!({ "page": page + 1 }))?;
                Ok(parse_images(&out))
            }
            _ => Ok(Vec::new()),
        }
    }

    fn set_paragraph_text(&self, doc: DocId, page: u32, index: u32, text: &str) -> Result<String> {
        let id = self.id(doc)?;
        match self.kind(doc)? {
            DocumentKind::Pdf => {
                self.run(doc, "text_edit", json!({ "page": page + 1, "paragraph": index, "text": text }))
            }
            DocumentKind::Word => {
                let p = self
                    .word_paragraphs(id, page)?
                    .into_iter()
                    .find(|p| p.index == index)
                    .ok_or(BackendError::Failed("no such paragraph".into()))?;
                let (x, y) = ((p.rect.x0 + p.rect.x1) / 2.0, (p.rect.y0 + p.rect.y1) / 2.0);
                self.session.word_paragraph_at(id, page, x, y).map_err(err)?;
                self.session
                    .word_command(id, "text.insert".into(), json!({ "text": text }).to_string())
                    .map_err(err)
            }
            _ => Err(BackendError::Failed("this document has no editable text".into())),
        }
    }

    fn edit_paragraph(&self, doc: DocId, page: u32, index: u32, edit: &ParagraphEdit) -> Result<String> {
        match self.kind(doc)? {
            DocumentKind::Pdf => {
                let font = self
                    .paragraphs(doc, page)
                    .ok()
                    .and_then(|ps| ps.into_iter().find(|p| p.index == index))
                    .map(|p| p.font)
                    .unwrap_or_default();
                self.run(doc, "text_edit", edit.args(page, index, &font))
            }
            _ => match &edit.text {
                Some(t) => self.set_paragraph_text(doc, page, index, t),
                None => Err(BackendError::Failed("only a PDF's paragraphs take formatting here".into())),
            },
        }
    }

    fn word_command(&self, doc: DocId, command: &str, params: &str) -> Result<String> {
        self.session.word_command(self.id(doc)?, command.into(), params.into()).map_err(err)
    }

    fn slide_notes(&self, doc: DocId, page: u32) -> Result<String> {
        self.session.slide_notes(self.id(doc)?, page).map_err(err)
    }
}
