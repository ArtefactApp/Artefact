//! Fake documents for screens to work on before (and without) the engine.
//!
//! Every page is laid out from blocks (a heading, paragraphs of text, a
//! picture, form fields) and drawn from that layout, so the pixels, the text
//! layer, the paragraphs and the search hits agree. Text is drawn "greeked":
//! a bar per character, at its glyph box. All of it is deterministic: the
//! same document id gives the same pages.
//!
//! Edits (annotations, page changes, paragraph text, cells, form values) are
//! kept in memory with undo and redo; saving clears `dirty` and writes
//! nothing. `DocId(99)` is a protected PDF (password "artefact").

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use super::source::Source;
use super::*;

/// The id of the mock's password-protected PDF.
pub const PROTECTED: DocId = DocId(99);
/// Its password.
pub const PROTECTED_PASSWORD: &str = "artefact";

const INK: u32 = 0x1C2433;
const BODY: u32 = 0x5A6272;

const WORDS: [&str; 48] = [
    "the",
    "glass",
    "desk",
    "holds",
    "every",
    "page",
    "and",
    "note",
    "with",
    "quiet",
    "light",
    "report",
    "for",
    "quarter",
    "numbers",
    "show",
    "steady",
    "growth",
    "across",
    "regions",
    "team",
    "review",
    "plan",
    "draft",
    "clear",
    "simple",
    "tools",
    "make",
    "work",
    "flow",
    "while",
    "documents",
    "stay",
    "close",
    "at",
    "hand",
    "a",
    "brief",
    "summary",
    "of",
    "key",
    "points",
    "follows",
    "below",
    "in",
    "order",
    "each",
    "section",
];

#[derive(Clone, Copy, Debug, PartialEq)]
struct PageRef {
    /// The page of the original document, `None` for a blank page.
    src: Option<u32>,
    rot: u16,
}

/// An annotation and, for ink, its strokes.
#[derive(Clone, Debug)]
struct MockAnnot {
    a: Annotation,
    strokes: Vec<Vec<[f32; 2]>>,
}

/// A picture moved, turned or deleted.
#[derive(Clone, Copy, Debug, Default)]
struct ImgOver {
    rect: Option<PtRect>,
    gone: bool,
}

#[derive(Clone, Debug, Default)]
struct Edits {
    pages: Vec<PageRef>,
    annots: Vec<MockAnnot>,
    /// Paragraph text by (source page, paragraph index).
    paragraphs: HashMap<(u32, u32), String>,
    /// Edit PDF formatting by (source page, paragraph index).
    para_styles: HashMap<(u32, u32), ParagraphEdit>,
    /// Edit PDF pictures: changes to the page's own by (source page, number
    /// from 1), and the ones added to a source page.
    img_over: HashMap<(u32, u32), ImgOver>,
    img_added: Vec<(u32, PtRect)>,
    /// Cell inputs by (sheet, row, col).
    cells: HashMap<(u32, u32, u32), String>,
    fields: HashMap<String, FieldValue>,
    signatures: Vec<Signature>,
}

struct MockDoc {
    meta: Document,
    edits: Edits,
    undo: Vec<(String, Edits)>,
    redo: Vec<(String, Edits)>,
    generation: u64,
    dirty: bool,
    open: bool,
}

#[derive(Default)]
struct State {
    catalog: Vec<Document>,
    docs: HashMap<DocId, MockDoc>,
    recents: Vec<DocId>,
    author: String,
    /// Removed documents, for Recently Deleted.
    deleted: Vec<Document>,
}

/// The mock's documents (see the module docs).
pub struct MockSource {
    state: Mutex<State>,
}

impl MockBackend {
    /// The mock with the app's fake documents, everything inline.
    pub fn mock() -> Self {
        Self::with_documents(Vec::new())
    }

    /// The mock knowing `documents` (names, kinds, page counts), inline.
    pub fn with_documents(documents: Vec<Document>) -> Self {
        Hub::new(MockSource::new(documents), 0)
    }

    /// The mock on worker threads, like the engine (tests of the async path).
    pub fn threaded(documents: Vec<Document>) -> Self {
        Hub::new(MockSource::new(documents), 2)
    }
}

impl MockSource {
    pub fn new(catalog: Vec<Document>) -> Self {
        MockSource { state: Mutex::new(State { catalog, author: "You".into(), ..Default::default() }) }
    }

    fn meta(state: &State, doc: DocId) -> Document {
        if let Some(d) = state.catalog.iter().find(|d| d.id == doc) {
            return d.clone();
        }
        let protected = doc == PROTECTED;
        Document {
            id: doc,
            name: if protected { "Protected.pdf".into() } else { format!("Document {}.pdf", doc.0) },
            kind: DocKind::Pdf,
            pages: 3,
            size_kb: 120,
            modified: crate::mock::Stamp::days(1),
            starred: false,
            folder: "Documents".into(),
        }
    }

    fn with<T>(&self, doc: DocId, f: impl FnOnce(&mut MockDoc, &str) -> Result<T>) -> Result<T> {
        let mut st = self.state.lock().map_err(|_| BackendError::Failed("poisoned".into()))?;
        if !st.docs.contains_key(&doc) {
            let meta = Self::meta(&st, doc);
            let pages = (0..meta.pages.max(1)).map(|p| PageRef { src: Some(p), rot: 0 }).collect();
            st.docs.insert(
                doc,
                MockDoc {
                    meta,
                    edits: Edits { pages, ..Default::default() },
                    undo: Vec::new(),
                    redo: Vec::new(),
                    generation: 1,
                    dirty: false,
                    open: false,
                },
            );
        }
        let author = st.author.clone();
        let d = st.docs.get_mut(&doc).expect("inserted");
        f(d, &author)
    }

    /// Runs an edit with an undo step.
    fn edit(
        &self,
        doc: DocId,
        label: &str,
        f: impl FnOnce(&mut Edits, &str) -> Result<String>,
    ) -> Result<String> {
        self.with(doc, |d, author| {
            if let Some(why) = read_only(d.meta.kind) {
                return Err(BackendError::Failed(why.into()));
            }
            let before = d.edits.clone();
            let out = f(&mut d.edits, author)?;
            d.undo.push((label.to_string(), before));
            d.redo.clear();
            d.generation += 1;
            d.dirty = true;
            Ok(out)
        })
    }

    fn layout_of(&self, doc: DocId, page: u32) -> Result<(Layout, PageRef, (f32, f32))> {
        self.with(doc, |d, _| {
            let r =
                *d.edits.pages.get(page as usize).ok_or_else(|| out_of_range(page, d.edits.pages.len()))?;
            let size = base_size(d.meta.kind);
            let layout = match r.src {
                Some(src) => layout(&d.meta, src, &d.edits),
                None => Layout::default(),
            };
            Ok((layout, r, size))
        })
    }
}

fn read_only(kind: DocKind) -> Option<&'static str> {
    (kind == DocKind::Slides).then_some("Presentations open for viewing in this version")
}

fn out_of_range(page: u32, count: usize) -> BackendError {
    BackendError::Failed(format!("page {} is out of range: the document has {count} pages", page + 1))
}

/// The unrotated page size in points.
fn base_size(kind: DocKind) -> (f32, f32) {
    match kind {
        DocKind::Pdf => (595.0, 842.0),
        DocKind::Word | DocKind::Text => (612.0, 792.0),
        DocKind::Slides => (960.0, 540.0),
        DocKind::Sheets => (842.0, 595.0),
    }
}

fn displayed(size: (f32, f32), rot: u16) -> (f32, f32) {
    if rot % 180 == 90 { (size.1, size.0) } else { size }
}

/// A point of the unrotated page on the displayed page.
fn rotate_pt(x: f32, y: f32, size: (f32, f32), rot: u16) -> (f32, f32) {
    let (w, h) = size;
    match rot % 360 {
        90 => (h - y, x),
        180 => (w - x, h - y),
        270 => (y, w - x),
        _ => (x, y),
    }
}

fn rotate_rect(r: PtRect, size: (f32, f32), rot: u16) -> PtRect {
    let (ax, ay) = rotate_pt(r.x0, r.y0, size, rot);
    let (bx, by) = rotate_pt(r.x1, r.y1, size, rot);
    PtRect::new(ax.min(bx), ay.min(by), ax.max(bx), ay.max(by))
}

// ------------------------------------------------------------------ layout

enum Block {
    Heading(String),
    Para(String),
    Picture(f32, u32),
    Fields,
}

struct LaidPara {
    rect: PtRect,
    text: String,
    size: f32,
    bold: bool,
}

#[derive(Default)]
struct Layout {
    glyphs: Vec<(Glyph, bool, f32)>,
    paragraphs: Vec<LaidPara>,
    pictures: Vec<(PtRect, u32)>,
    fields: Vec<FormField>,
    /// Sheets draw a grid.
    grid: bool,
}

fn rng(seed: u64) -> impl FnMut() -> u64 {
    let mut s = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    move || {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        s
    }
}

fn sentence(next: &mut impl FnMut() -> u64, words: usize) -> String {
    let mut out = String::new();
    for i in 0..words {
        let w = WORDS[(next() % WORDS.len() as u64) as usize];
        if i == 0 {
            let mut c = w.chars();
            if let Some(f) = c.next() {
                out.extend(f.to_uppercase());
                out.push_str(c.as_str());
            }
        } else {
            out.push(' ');
            out.push_str(w);
        }
    }
    out.push('.');
    out
}

fn paragraph(next: &mut impl FnMut() -> u64, sentences: usize, mention: bool) -> String {
    let mut p = Vec::new();
    for i in 0..sentences {
        let n = 6 + (next() % 8) as usize;
        let mut s = sentence(next, n);
        if mention && i == 0 {
            s = format!("Artefact keeps {}", s[..1].to_lowercase() + &s[1..]);
        }
        p.push(s);
    }
    p.join(" ")
}

fn blocks(meta: &Document, src: u32) -> Vec<Block> {
    let mut next = rng(meta.id.0 as u64 * 1000 + src as u64);
    let title = meta.title();
    let last = src + 1 == meta.pages.max(1);
    match meta.kind {
        DocKind::Sheets => Vec::new(),
        DocKind::Slides => {
            let head =
                if src == 0 { title } else { sentence(&mut next, 3).trim_end_matches('.').to_string() };
            vec![
                Block::Heading(head),
                Block::Para(sentence(&mut next, 7)),
                Block::Para(sentence(&mut next, 6)),
                Block::Picture(170.0, (meta.id.0 * 31 + src) as u32),
            ]
        }
        _ if meta.is_scan() => vec![Block::Picture(640.0, meta.id.0 * 7 + src)],
        _ => {
            let head = if src == 0 { title } else { format!("Section {}", src + 1) };
            let mut b = vec![Block::Heading(head), Block::Para(paragraph(&mut next, 3, true))];
            if src % 2 == 0 {
                b.push(Block::Picture(150.0, meta.id.0 * 13 + src));
            }
            b.push(Block::Para(paragraph(&mut next, 4, false)));
            if last && meta.name.to_ascii_lowercase().contains("agreement") {
                b.push(Block::Heading("Signature".into()));
                b.push(Block::Fields);
            } else {
                b.push(Block::Para(paragraph(&mut next, 3, false)));
                if src % 2 == 1 {
                    b.push(Block::Para(paragraph(&mut next, 4, false)));
                }
            }
            b
        }
    }
}

fn layout(meta: &Document, src: u32, edits: &Edits) -> Layout {
    let (w, _) = base_size(meta.kind);
    let slides = meta.kind == DocKind::Slides;
    let margin = if slides { 56.0 } else { 64.0 };
    let mut out = Layout { grid: meta.kind == DocKind::Sheets, ..Default::default() };
    let mut y = if slides { 60.0 } else { 72.0 };
    let mut index = 0u32;
    for block in blocks(meta, src) {
        match block {
            Block::Heading(text) => {
                let text = edits.paragraphs.get(&(src, index)).cloned().unwrap_or(text);
                let st = edits.para_styles.get(&(src, index));
                let size = st.and_then(|s| s.size).unwrap_or(if slides { 34.0 } else { 22.0 });
                let bold = st.and_then(|s| s.bold).unwrap_or(true);
                y = flow(&mut out, &text, size, bold, margin, w - margin, y);
                y += size * 0.6;
                index += 1;
            }
            Block::Para(text) => {
                let text = edits.paragraphs.get(&(src, index)).cloned().unwrap_or(text);
                let st = edits.para_styles.get(&(src, index));
                let size = st.and_then(|s| s.size).unwrap_or(if slides { 18.0 } else { 10.5 });
                let bold = st.and_then(|s| s.bold).unwrap_or(false);
                y = flow(&mut out, &text, size, bold, margin, w - margin, y);
                y += size * 1.1;
                index += 1;
            }
            Block::Picture(h, seed) => {
                let r = if slides {
                    PtRect::new(w - margin - 300.0, y - 10.0, w - margin, y - 10.0 + h)
                } else {
                    PtRect::new(margin, y, w - margin, y + h)
                };
                out.pictures.push((r, seed));
                y = r.y1 + 18.0;
            }
            Block::Fields => {
                let mut field = |name: &str, kind: FieldKind, r: PtRect, options: Vec<(String, String)>| {
                    let value = edits.fields.get(name);
                    let (value, on) = match value {
                        Some(FieldValue::Text(t)) | Some(FieldValue::Choice(t)) => (Some(t.clone()), false),
                        Some(FieldValue::On(b)) => (None, *b),
                        None => (None, false),
                    };
                    out.fields.push(FormField {
                        name: name.into(),
                        kind,
                        page: 0,
                        rect: r,
                        value,
                        on,
                        export: (kind == FieldKind::Checkbox).then(|| "Yes".to_string()),
                        options,
                        read_only: false,
                        multiline: false,
                        password: false,
                        max_length: None,
                    });
                };
                field("Full name", FieldKind::Text, PtRect::new(margin, y, margin + 260.0, y + 22.0), vec![]);
                field("Date", FieldKind::Text, PtRect::new(margin + 280.0, y, w - margin, y + 22.0), vec![]);
                field(
                    "I agree",
                    FieldKind::Checkbox,
                    PtRect::new(margin, y + 36.0, margin + 14.0, y + 50.0),
                    vec![],
                );
                let plans = ["Monthly", "Yearly"].iter().map(|p| (p.to_string(), p.to_string())).collect();
                field(
                    "Plan",
                    FieldKind::Combo,
                    PtRect::new(margin + 280.0, y + 32.0, w - margin, y + 54.0),
                    plans,
                );
                y += 72.0;
            }
        }
    }
    // Edit PDF pictures: the page's own as changed, then the added ones.
    let own = std::mem::take(&mut out.pictures);
    for (i, (r, seed)) in own.into_iter().enumerate() {
        let o = edits.img_over.get(&(src, i as u32 + 1)).copied().unwrap_or_default();
        if !o.gone {
            out.pictures.push((o.rect.unwrap_or(r), seed));
        }
    }
    for (k, (_, r)) in edits.img_added.iter().enumerate().filter(|(_, (s, _))| *s == src) {
        let o = edits.img_over.get(&(src, 1000 + k as u32)).copied().unwrap_or_default();
        if !o.gone {
            out.pictures.push((o.rect.unwrap_or(*r), 5 + k as u32));
        }
    }
    out
}

/// Lays `text` out in lines from `y`; returns the y below it.
fn flow(out: &mut Layout, text: &str, size: f32, bold: bool, left: f32, right: f32, mut y: f32) -> f32 {
    let advance = size * if bold { 0.56 } else { 0.5 };
    let line_h = size * 1.45;
    let top = y;
    let mut x = left;
    let mut widest: f32 = left;
    for (n, word) in text.split(' ').enumerate() {
        let len = word.chars().count() as f32 * advance;
        if n > 0 {
            if x + advance + len > right {
                x = left;
                y += line_h;
            } else {
                let r = PtRect::new(x, y, x + advance, y + size);
                out.glyphs.push((Glyph { ch: ' ', rect: r }, bold, size));
                x += advance;
            }
        }
        for ch in word.chars() {
            let r = PtRect::new(x, y, x + advance, y + size);
            out.glyphs.push((Glyph { ch, rect: r }, bold, size));
            x += advance;
        }
        widest = widest.max(x);
    }
    out.paragraphs.push(LaidPara {
        rect: PtRect::new(left, top, widest, y + size),
        text: text.to_string(),
        size,
        bold,
    });
    y + line_h
}

// ------------------------------------------------------------------ drawing

struct Canvas {
    img: Image,
    scale: f32,
    ox: f32,
    oy: f32,
}

impl Canvas {
    fn new(width: u32, height: u32, scale: f32, ox: u32, oy: u32) -> Canvas {
        Canvas {
            img: Image { width, height, rgba: vec![255; width as usize * height as usize * 4] },
            scale,
            ox: ox as f32,
            oy: oy as f32,
        }
    }

    /// Fills a rectangle of the displayed page with `color` at `alpha`,
    /// with coverage at its edges.
    fn fill(&mut self, r: PtRect, color: u32, alpha: f32) {
        let (x0, y0) = (r.x0 * self.scale - self.ox, r.y0 * self.scale - self.oy);
        let (x1, y1) = (r.x1 * self.scale - self.ox, r.y1 * self.scale - self.oy);
        let (w, h) = (self.img.width as f32, self.img.height as f32);
        if x1 <= 0.0 || y1 <= 0.0 || x0 >= w || y0 >= h || x1 <= x0 || y1 <= y0 {
            return;
        }
        let c = [(color >> 16) as f32, ((color >> 8) & 0xFF) as f32, (color & 0xFF) as f32];
        let (px0, py0) = (x0.max(0.0).floor() as u32, y0.max(0.0).floor() as u32);
        let (px1, py1) = (x1.min(w).ceil() as u32, y1.min(h).ceil() as u32);
        for py in py0..py1 {
            let cy = (y1.min(py as f32 + 1.0) - y0.max(py as f32)).clamp(0.0, 1.0);
            let row = py as usize * self.img.width as usize;
            for px in px0..px1 {
                let cx = (x1.min(px as f32 + 1.0) - x0.max(px as f32)).clamp(0.0, 1.0);
                let a = alpha * cx * cy;
                if a <= 0.0 {
                    continue;
                }
                let i = (row + px as usize) * 4;
                for k in 0..3 {
                    let d = self.img.rgba[i + k] as f32;
                    self.img.rgba[i + k] = (d + (c[k] - d) * a).round() as u8;
                }
            }
        }
    }

    fn stroke_rect(&mut self, r: PtRect, color: u32, width: f32) {
        self.fill(PtRect::new(r.x0, r.y0, r.x1, r.y0 + width), color, 1.0);
        self.fill(PtRect::new(r.x0, r.y1 - width, r.x1, r.y1), color, 1.0);
        self.fill(PtRect::new(r.x0, r.y0, r.x0 + width, r.y1), color, 1.0);
        self.fill(PtRect::new(r.x1 - width, r.y0, r.x1, r.y1), color, 1.0);
    }

    /// A picture: a sky gradient over hills, from `seed`.
    fn picture(&mut self, r: PtRect, seed: u32, size: (f32, f32), rot: u16) {
        let mut next = rng(seed as u64);
        let hue = (next() % 360) as f32;
        let top = hsl(hue, 0.55, 0.78);
        let bottom = hsl(hue + 30.0, 0.5, 0.55);
        let hill = hsl(hue + 140.0, 0.35, 0.42);
        let bands = 24;
        for b in 0..bands {
            let t = b as f32 / bands as f32;
            let y0 = r.y0 + r.height() * t;
            let y1 = r.y0 + r.height() * (t + 1.0 / bands as f32);
            self.fill(rotate_rect(PtRect::new(r.x0, y0, r.x1, y1), size, rot), mix(top, bottom, t), 1.0);
        }
        // A hill: columns of rising height.
        let cols = 48;
        let peak = (next() % 100) as f32 / 100.0;
        for c in 0..cols {
            let t = c as f32 / cols as f32;
            let hgt = 0.45 - (t - peak).abs() * 0.5;
            let x0 = r.x0 + r.width() * t;
            let x1 = r.x0 + r.width() * (t + 1.0 / cols as f32);
            let y0 = r.y1 - r.height() * hgt.max(0.1);
            self.fill(rotate_rect(PtRect::new(x0, y0, x1, r.y1), size, rot), hill, 1.0);
        }
    }
}

fn hsl(h: f32, s: f32, l: f32) -> u32 {
    let h = h.rem_euclid(360.0) / 60.0;
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    let to = |v: f32| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u32;
    (to(r) << 16) | (to(g) << 8) | to(b)
}

fn mix(a: u32, b: u32, t: f32) -> u32 {
    let ch = |s: u32| {
        let (x, y) = (((a >> s) & 0xFF) as f32, ((b >> s) & 0xFF) as f32);
        ((x + (y - x) * t).round() as u32) << s
    };
    ch(16) | ch(8) | ch(0)
}

fn draw(
    lay: &Layout,
    annots: &[Annotation],
    size: (f32, f32),
    rot: u16,
    scale: f32,
    tile: Option<PxRect>,
) -> Image {
    let (dw, dh) = displayed(size, rot);
    let full = PxRect { x: 0, y: 0, width: (dw * scale).ceil() as u32, height: (dh * scale).ceil() as u32 };
    let t = tile.unwrap_or(full);
    let width = t.width.min(full.width.saturating_sub(t.x)).max(1);
    let height = t.height.min(full.height.saturating_sub(t.y)).max(1);
    let mut c = Canvas::new(width, height, scale, t.x, t.y);
    let rr = |r: PtRect| rotate_rect(r, size, rot);
    if lay.grid {
        // A sheet printed: a header band and grid lines.
        let (w, h) = size;
        c.fill(rr(PtRect::new(36.0, 36.0, w - 36.0, 58.0)), 0xEEF2F7, 1.0);
        let mut y = 36.0;
        while y <= h - 36.0 {
            c.fill(rr(PtRect::new(36.0, y, w - 36.0, y + 0.6)), 0xC9CFD8, 1.0);
            y += 22.0;
        }
        let mut x = 36.0;
        while x <= w - 36.0 {
            c.fill(rr(PtRect::new(x, 36.0, x + 0.6, h - 36.0)), 0xC9CFD8, 1.0);
            x += 96.0;
        }
    }
    // Highlights go under the text.
    for a in annots.iter().filter(|a| a.kind == AnnotKind::Highlight) {
        c.fill(a.rect, a.color.unwrap_or(0xFFE066), a.opacity.clamp(0.1, 1.0) * 0.55);
    }
    for (r, seed) in &lay.pictures {
        c.picture(*r, *seed, size, rot);
    }
    for (g, bold, sz) in &lay.glyphs {
        if g.ch.is_whitespace() {
            continue;
        }
        let r = g.rect;
        let (pad_x, top, bottom) = if g.ch.is_uppercase() || g.ch.is_ascii_digit() {
            (0.08, 0.12, 0.18)
        } else if g.ch.is_ascii_punctuation() {
            (0.3, 0.62, 0.18)
        } else {
            (0.06, 0.34, 0.18)
        };
        let w = r.width();
        let bar = PtRect::new(r.x0 + w * pad_x, r.y0 + sz * top, r.x1 - w * pad_x, r.y1 - sz * bottom);
        c.fill(rr(bar), if *bold { INK } else { BODY }, if *bold { 1.0 } else { 0.85 });
    }
    for f in &lay.fields {
        let r = rr(f.rect);
        c.fill(r, 0xE8F0FE, 1.0);
        c.stroke_rect(r, 0x8FA8D8, 0.8);
        if f.on {
            let d = r.width().min(r.height()) * 0.25;
            c.fill(PtRect::new(r.x0 + d, r.y0 + d, r.x1 - d, r.y1 - d), INK, 1.0);
        }
        if let Some(v) = &f.value {
            let mut x = r.x0 + 4.0;
            for ch in v.chars() {
                if !ch.is_whitespace() {
                    c.fill(PtRect::new(x + 0.4, r.y0 + 7.0, x + 4.6, r.y1 - 6.0), INK, 1.0);
                }
                x += 5.5;
            }
        }
    }
    for a in annots {
        let col = a.color.unwrap_or(0xE5484D);
        let r = a.rect;
        match a.kind {
            AnnotKind::Underline => c.fill(PtRect::new(r.x0, r.y1 - 1.2, r.x1, r.y1), col, a.opacity),
            AnnotKind::Strikeout => {
                let m = (r.y0 + r.y1) / 2.0;
                c.fill(PtRect::new(r.x0, m - 0.6, r.x1, m + 0.6), col, a.opacity)
            }
            AnnotKind::TextBox => {
                c.stroke_rect(r, col, 1.0);
                let mut x = r.x0 + 4.0;
                let mut y = r.y0 + 4.0;
                for ch in a.contents.chars() {
                    if x > r.x1 - 6.0 {
                        x = r.x0 + 4.0;
                        y += 14.0;
                    }
                    if !ch.is_whitespace() && y + 10.0 < r.y1 {
                        c.fill(PtRect::new(x + 0.4, y + 3.0, x + 5.0, y + 10.0), col, 1.0);
                    }
                    x += 6.0;
                }
            }
            // Fill & Sign: text without a box, or a mark.
            AnnotKind::Stamp if a.subtype.starts_with("FillSign") => {
                if a.subtype.ends_with("text") {
                    let mut x = r.x0;
                    for ch in a.contents.chars() {
                        if !ch.is_whitespace() {
                            c.fill(PtRect::new(x + 0.4, r.y0 + 3.0, x + 5.0, r.y1 - 2.0), col, 1.0);
                        }
                        x += 6.0;
                    }
                } else if a.subtype.ends_with("line") {
                    let m = (r.y0 + r.y1) / 2.0;
                    c.fill(PtRect::new(r.x0, m - 0.75, r.x1, m + 0.75), col, 1.0);
                } else if a.subtype.ends_with("signature") || a.subtype.ends_with("initials") {
                    // A scribble: a wave of dots across the box.
                    let steps = (r.width() * 2.0) as usize;
                    for i in 0..steps {
                        let t = i as f32 / steps.max(1) as f32;
                        let x = r.x0 + r.width() * t;
                        let y = (r.y0 + r.y1) / 2.0 + (t * 18.0).sin() * r.height() * 0.3;
                        c.fill(PtRect::new(x - 0.8, y - 0.8, x + 0.8, y + 0.8), col, 1.0);
                    }
                } else {
                    let d = r.width().min(r.height()) * 0.2;
                    c.fill(PtRect::new(r.x0 + d, r.y0 + d, r.x1 - d, r.y1 - d), col, 1.0);
                }
            }
            _ => {}
        }
    }
    c.img
}

/// Ink strokes are kept as dots along their path in `Annotation::rect`'s
/// stead: the mock keeps the points on the side.
fn draw_ink(img: &mut Image, strokes: &[(Vec<[f32; 2]>, u32, f32, f32)], scale: f32, tile: Option<PxRect>) {
    let (ox, oy) = tile.map_or((0, 0), |t| (t.x, t.y));
    let mut c = Canvas { img: std::mem::take(img), scale, ox: ox as f32, oy: oy as f32 };
    for (pts, color, opacity, width) in strokes {
        for seg in pts.windows(2) {
            let (a, b) = (seg[0], seg[1]);
            let len = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
            let steps = (len / (width * 0.5).max(0.3)).ceil().max(1.0) as usize;
            for s in 0..=steps {
                let t = s as f32 / steps as f32;
                let (x, y) = (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t);
                let h = width / 2.0;
                c.fill(PtRect::new(x - h, y - h, x + h, y + h), *color, opacity.min(1.0));
            }
        }
    }
    *img = c.img;
}

// ------------------------------------------------------------------ sheets

const SHEET_HEAD: [&str; 6] = ["Item", "Q1", "Q2", "Q3", "Q4", "Total"];

fn sheet_list(kind: DocKind) -> Vec<SheetInfo> {
    if kind != DocKind::Sheets {
        return Vec::new();
    }
    let s = |name: &str, rows, cols| SheetInfo {
        name: name.into(),
        rows,
        cols,
        frozen_rows: 1,
        frozen_cols: 0,
        gridlines: true,
        hidden: false,
        tab_color: None,
    };
    vec![s("Summary", 26, 6), s("Data", 60, 8)]
}

fn number(sheet: u32, row: u32, col: u32) -> i64 {
    ((row as i64 * 37 + col as i64 * 113 + sheet as i64 * 7) % 900) + 100
}

/// The input of a cell as typed (formulas with "=").
fn cell_input(sheet: u32, rows: u32, row: u32, col: u32) -> Option<String> {
    let last = rows - 1;
    match (row, col) {
        (0, c) if (c as usize) < SHEET_HEAD.len() => Some(SHEET_HEAD[c as usize].into()),
        (r, 0) if r == last => Some("Total".into()),
        (r, 0) if r < last => Some(format!("Item {r}")),
        (r, c) if r == last && c <= 5 => {
            let col = (b'A' + c as u8) as char;
            Some(format!("=SUM({col}2:{col}{})", last))
        }
        (r, 5) if r < last => Some(format!("=SUM(B{0}:E{0})", r + 1)),
        (r, c) if r < last && c < 5 => Some(number(sheet, r, c).to_string()),
        _ => None,
    }
}

/// What a cell shows.
fn cell_value(
    sheet: u32,
    rows: u32,
    row: u32,
    col: u32,
    cells: &HashMap<(u32, u32, u32), String>,
) -> Option<String> {
    let input = cells.get(&(sheet, row, col)).cloned().or_else(|| cell_input(sheet, rows, row, col))?;
    if input.is_empty() {
        return None;
    }
    if !input.starts_with('=') {
        return Some(input);
    }
    let num = |r: u32, c: u32| {
        cells
            .get(&(sheet, r, c))
            .cloned()
            .or_else(|| cell_input(sheet, rows, r, c))
            .and_then(|v| v.parse::<f64>().ok())
            .unwrap_or(0.0)
    };
    let last = rows - 1;
    let sum = if row == last {
        (1..last).map(|r| if col == 5 { (1..5).map(|c| num(r, c)).sum() } else { num(r, col) }).sum::<f64>()
    } else {
        (1..5).map(|c| num(row, c)).sum()
    };
    Some(format!("{sum}"))
}

// ------------------------------------------------------------------ the source

impl Source for MockSource {
    fn name(&self) -> &'static str {
        "mock"
    }

    fn library(&self) -> Option<Vec<Document>> {
        None
    }

    fn rescan(&self) {}

    fn recents(&self) -> Vec<DocId> {
        self.state.lock().map(|s| s.recents.clone()).unwrap_or_default()
    }

    fn touch_recent(&self, doc: DocId) {
        if let Ok(mut s) = self.state.lock() {
            s.recents.retain(|d| *d != doc);
            s.recents.insert(0, doc);
        }
    }

    fn set_recents(&self, list: &[DocId]) {
        if let Ok(mut s) = self.state.lock() {
            s.recents = list.to_vec();
        }
    }

    fn set_starred(&self, doc: DocId, starred: bool) {
        if let Ok(mut s) = self.state.lock()
            && let Some(d) = s.catalog.iter_mut().find(|d| d.id == doc)
        {
            d.starred = starred;
        }
    }

    fn rename(&self, doc: DocId, name: &str) -> Result<()> {
        let mut s = self.state.lock().map_err(|_| BackendError::Failed("poisoned".into()))?;
        if let Some(d) = s.catalog.iter_mut().find(|d| d.id == doc) {
            d.name = name.to_string();
        }
        if let Some(d) = s.docs.get_mut(&doc) {
            d.meta.name = name.to_string();
        }
        Ok(())
    }

    fn remove(&self, doc: DocId) -> Result<()> {
        let mut s = self.state.lock().map_err(|_| BackendError::Failed("poisoned".into()))?;
        if let Some(i) = s.catalog.iter().position(|d| d.id == doc) {
            let d = s.catalog.remove(i);
            s.deleted.push(d);
        }
        s.docs.remove(&doc);
        s.recents.retain(|d| *d != doc);
        Ok(())
    }

    fn recently_deleted(&self) -> Vec<Deleted> {
        let s = match self.state.lock() {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        s.deleted
            .iter()
            .map(|d| Deleted {
                id: d.id.0.to_string(),
                name: d.name.clone(),
                folder: d.folder.clone(),
                original: PathBuf::from(&d.folder).join(&d.name),
                starred: d.starred,
                expires: 0,
            })
            .collect()
    }

    fn restore(&self, id: &str) -> Result<DocId> {
        let mut s = self.state.lock().map_err(|_| BackendError::Failed("poisoned".into()))?;
        let i = s.deleted.iter().position(|d| d.id.0.to_string() == id).ok_or(BackendError::NoDocument)?;
        let d = s.deleted.remove(i);
        let doc = d.id;
        s.catalog.push(d);
        Ok(doc)
    }

    fn purge(&self, id: &str) -> Result<()> {
        let mut s = self.state.lock().map_err(|_| BackendError::Failed("poisoned".into()))?;
        s.deleted.retain(|d| d.id.0.to_string() != id);
        Ok(())
    }

    fn add_path(&self, path: &Path) -> Result<DocId> {
        let mut s = self.state.lock().map_err(|_| BackendError::Failed("poisoned".into()))?;
        let id = DocId(5000 + s.catalog.len() as u32);
        let name =
            path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "File".into());
        let kind = super::library::kind_of(path).unwrap_or(DocKind::Pdf);
        s.catalog.push(Document {
            id,
            name,
            kind,
            pages: 3,
            size_kb: 64,
            modified: crate::mock::Stamp::now(),
            starred: false,
            folder: "Downloads".into(),
        });
        Ok(id)
    }

    fn path(&self, _doc: DocId) -> Option<PathBuf> {
        None
    }

    fn set_author(&self, name: &str) {
        if let Ok(mut s) = self.state.lock() {
            s.author = name.to_string();
        }
    }

    fn file_thumbnail(&self, doc: DocId, max_side: u32) -> Result<Image> {
        self.thumbnail(doc, 0, max_side)
    }

    fn open(&self, doc: DocId, password: Option<&str>) -> Result<DocInfo> {
        if doc == PROTECTED {
            match password {
                None => return Err(BackendError::NeedsPassword),
                Some(p) if p != PROTECTED_PASSWORD => return Err(BackendError::WrongPassword),
                _ => {}
            }
        }
        self.with(doc, |d, _| {
            d.open = true;
            Ok(())
        })?;
        self.info(doc)
    }

    fn info(&self, doc: DocId) -> Result<DocInfo> {
        self.with(doc, |d, _| {
            if !d.open {
                return Err(BackendError::NoDocument);
            }
            let size = base_size(d.meta.kind);
            let pages = d
                .edits
                .pages
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let (width, height) = displayed(size, p.rot);
                    PageInfo { width, height, label: (i + 1).to_string(), rotation: p.rot }
                })
                .collect();
            let kind = d.meta.kind;
            let editable = read_only(kind).is_none();
            Ok(DocInfo {
                id: d.meta.id,
                kind,
                name: d.meta.name.clone(),
                path: None,
                pages,
                generation: d.generation,
                dirty: d.dirty,
                read_only: read_only(kind).map(String::from),
                undo: d.undo.last().map(|u| u.0.clone()),
                redo: d.redo.last().map(|u| u.0.clone()),
                encrypted: d.meta.id == PROTECTED,
                can_annotate: editable && kind == DocKind::Pdf,
                can_fill_forms: kind == DocKind::Pdf,
                can_copy: true,
                fields: if d.meta.name.to_ascii_lowercase().contains("agreement") { 4 } else { 0 },
                has_outline: kind != DocKind::Sheets,
                title: Some(d.meta.title()),
                author: Some("Artefact".into()),
                file_size: d.meta.size_kb as u64 * 1024,
                subject: None,
                keywords: None,
                creator: Some("Artefact".into()),
                producer: Some("Artefact".into()),
                pdf_version: if kind == DocKind::Pdf { "1.7".into() } else { String::new() },
                tagged: false,
                signed: d.meta.name.to_ascii_lowercase().contains("agreement"),
                attachments: u32::from(kind == DocKind::Pdf && d.meta.name.to_ascii_lowercase().contains("report")),
                export_formats: match kind {
                    DocKind::Pdf => vec![],
                    DocKind::Word | DocKind::Text => {
                        ["pdf", "docx", "odt", "rtf", "html", "md", "txt"].map(String::from).to_vec()
                    }
                    DocKind::Slides => vec!["pdf".into(), "pptx".into()],
                    DocKind::Sheets => vec!["pdf".into(), "xlsx".into(), "csv".into()],
                },
            })
        })
    }

    fn close(&self, doc: DocId, discard: bool) -> Result<()> {
        self.with(doc, |d, _| {
            if d.dirty && !discard {
                return Err(BackendError::Failed("The document has unsaved changes".into()));
            }
            Ok(())
        })?;
        if let Ok(mut s) = self.state.lock() {
            s.docs.remove(&doc);
        }
        Ok(())
    }

    fn render(&self, doc: DocId, page: u32, scale: f32, rect: Option<PxRect>) -> Result<Image> {
        if !(scale.is_finite() && scale > 0.0) {
            return Err(BackendError::Failed(format!("the scale must be a positive number, not {scale}")));
        }
        let scale = scale.min(8.0);
        let (lay, r, size) = self.layout_of(doc, page)?;
        let (annots, ink) = self.with(doc, |d, _| {
            let on: Vec<Annotation> =
                d.edits.annots.iter().filter(|m| m.a.at.page == page).map(|m| m.a.clone()).collect();
            Ok((on, ink_of(&d.edits, page)))
        })?;
        let mut img = draw(&lay, &annots, size, r.rot, scale, rect);
        if !ink.is_empty() {
            draw_ink(&mut img, &ink, scale, rect);
        }
        Ok(img)
    }

    fn thumbnail(&self, doc: DocId, page: u32, max_side: u32) -> Result<Image> {
        let info = self.with(doc, |d, _| {
            let r =
                *d.edits.pages.get(page as usize).ok_or_else(|| out_of_range(page, d.edits.pages.len()))?;
            Ok(displayed(base_size(d.meta.kind), r.rot))
        })?;
        let scale = max_side.clamp(16, 2048) as f32 / info.0.max(info.1);
        self.render(doc, page, scale, None)
    }

    fn page_text(&self, doc: DocId, page: u32) -> Result<PageText> {
        let (lay, r, size) = self.layout_of(doc, page)?;
        let glyphs =
            lay.glyphs.iter().map(|(g, _, _)| Glyph { ch: g.ch, rect: rotate_rect(g.rect, size, r.rot) });
        Ok(PageText::new(page, glyphs.collect()))
    }

    fn find(&self, doc: DocId, page: u32, query: &str, options: SearchOptions) -> Result<Vec<SearchHit>> {
        let text = self.page_text(doc, page)?;
        Ok(text
            .find(query, options.case_sensitive, options.whole_words)
            .into_iter()
            .map(|range| {
                let line = text.line_of(range.start);
                SearchHit { page, rects: text.rects(range), context: text.text(line) }
            })
            .collect())
    }

    fn outline(&self, doc: DocId) -> Result<Vec<OutlineEntry>> {
        let count = self.with(doc, |d, _| Ok(d.edits.pages.len() as u32))?;
        let mut out = Vec::new();
        for page in 0..count {
            let (lay, _, _) = self.layout_of(doc, page)?;
            if let Some(h) = lay.paragraphs.iter().find(|p| p.bold) {
                out.push(OutlineEntry { title: h.text.clone(), level: 0, page: Some(page) });
            }
        }
        Ok(out)
    }

    fn links(&self, _doc: DocId, _page: u32) -> Result<Vec<Link>> {
        Ok(Vec::new())
    }

    fn annotations(&self, doc: DocId) -> Result<Vec<Annotation>> {
        self.with(doc, |d, _| {
            let mut v: Vec<Annotation> = d.edits.annots.iter().map(|m| m.a.clone()).collect();
            v.sort_by_key(|a| (a.at.page, a.at.index));
            Ok(v)
        })
    }

    fn add_annotation(&self, doc: DocId, a: &NewAnnotation) -> Result<String> {
        let label = match a {
            NewAnnotation::Markup { kind: MarkupKind::Highlight, .. } => "Add highlight",
            NewAnnotation::Markup { kind: MarkupKind::Underline, .. } => "Add underline",
            NewAnnotation::Markup { .. } => "Add strikethrough",
            NewAnnotation::Note { .. } => "Add note",
            NewAnnotation::TextBox { .. } => "Add text box",
            NewAnnotation::Ink { .. } => "Add drawing",
            NewAnnotation::Sound { .. } => "Add voice comment",
        };
        let pages = self.with(doc, |d, _| Ok(d.edits.pages.len() as u32))?;
        if a.page() >= pages {
            return Err(out_of_range(a.page(), pages as usize));
        }
        self.edit(doc, label, |e, author| {
            let page = a.page();
            let index = e.annots.iter().filter(|x| x.a.at.page == page).count() as u32;
            let mut strokes = Vec::new();
            let base = |kind, subtype: &str, rect, color, contents: &str, opacity, width| Annotation {
                at: AnnotRef { page, index },
                kind,
                subtype: subtype.into(),
                rect,
                color: Some(color),
                contents: contents.into(),
                author: author.into(),
                opacity,
                width,
                modified: "D:20261223143000Z".into(),
                reply_to: None,
                locked: false,
            };
            let ann = match a {
                NewAnnotation::Markup { kind, rects, color, opacity, contents, .. } => {
                    let rect = rects
                        .iter()
                        .skip(1)
                        .fold(rects.first().copied().unwrap_or_default(), |r, q| r.union(q));
                    let (k, st) = match kind {
                        MarkupKind::Highlight => (AnnotKind::Highlight, "Highlight"),
                        MarkupKind::Underline => (AnnotKind::Underline, "Underline"),
                        MarkupKind::Strikeout => (AnnotKind::Strikeout, "StrikeOut"),
                    };
                    base(k, st, rect, *color, contents, *opacity, None)
                }
                NewAnnotation::Note { at, contents, color, .. } => base(
                    AnnotKind::Note,
                    "Text",
                    PtRect::new(at[0], at[1], at[0] + 20.0, at[1] + 20.0),
                    *color,
                    contents,
                    1.0,
                    None,
                ),
                NewAnnotation::Sound { at, .. } => base(
                    AnnotKind::Note,
                    "Sound",
                    PtRect::new(at[0], at[1], at[0] + 20.0, at[1] + 20.0),
                    0xFFD60A,
                    "",
                    1.0,
                    None,
                ),
                NewAnnotation::TextBox { rect, contents, color, .. } => {
                    base(AnnotKind::TextBox, "FreeText", *rect, *color, contents, 1.0, None)
                }
                NewAnnotation::Ink { strokes: strokes_of, color, opacity, width, .. } => {
                    let mut r: Option<PtRect> = None;
                    for p in strokes_of.iter().flatten() {
                        let q = PtRect::new(p[0], p[1], p[0], p[1]);
                        r = Some(r.map_or(q, |r| r.union(&q)));
                    }
                    let h = width / 2.0;
                    let r = r.unwrap_or_default();
                    strokes = strokes_of.clone();
                    base(
                        AnnotKind::Ink,
                        "Ink",
                        PtRect::new(r.x0 - h, r.y0 - h, r.x1 + h, r.y1 + h),
                        *color,
                        "",
                        *opacity,
                        Some(*width),
                    )
                }
            };
            e.annots.push(MockAnnot { a: ann, strokes });
            Ok(format!("{{\"page\":{},\"index\":{index}}}", page + 1))
        })
    }

    fn edit_annotation(&self, doc: DocId, at: AnnotRef, edit: &AnnotEdit) -> Result<String> {
        self.edit(doc, "Edit comment", |e, _| {
            let m = e
                .annots
                .iter_mut()
                .find(|m| m.a.at == at)
                .ok_or(BackendError::Failed("no such comment".into()))?;
            let a = &mut m.a;
            if let Some(c) = edit.color {
                a.color = Some(c);
            }
            if let Some(t) = &edit.contents {
                a.contents = t.clone();
            }
            if let Some(o) = edit.opacity {
                a.opacity = o.clamp(0.0, 1.0);
            }
            if let Some(w) = edit.width {
                a.width = Some(w);
            }
            if let Some([dx, dy]) = edit.offset {
                a.rect = PtRect::new(a.rect.x0 + dx, a.rect.y0 + dy, a.rect.x1 + dx, a.rect.y1 + dy);
                for p in m.strokes.iter_mut().flatten() {
                    p[0] += dx;
                    p[1] += dy;
                }
            }
            if let Some(r) = edit.rect {
                a.rect = r;
            }
            Ok(String::new())
        })
    }

    fn delete_annotation(&self, doc: DocId, at: AnnotRef) -> Result<String> {
        self.edit(doc, "Delete comment", |e, _| {
            let i = e
                .annots
                .iter()
                .position(|m| m.a.at == at)
                .ok_or(BackendError::Failed("no such comment".into()))?;
            e.annots.remove(i);
            for m in e.annots.iter_mut().filter(|m| m.a.at.page == at.page && m.a.at.index > at.index) {
                m.a.at.index -= 1;
            }
            Ok(String::new())
        })
    }

    fn reply(&self, doc: DocId, to: AnnotRef, text: &str) -> Result<String> {
        self.edit(doc, "Reply", |e, author| {
            let parent = e
                .annots
                .iter()
                .find(|m| m.a.at == to)
                .ok_or(BackendError::Failed("no such comment".into()))?;
            let mut a = parent.a.clone();
            a.at.index = e.annots.iter().filter(|m| m.a.at.page == to.page).count() as u32;
            a.kind = AnnotKind::Note;
            a.subtype = "Text".into();
            a.contents = text.to_string();
            a.author = author.to_string();
            a.reply_to = Some(to.index);
            e.annots.push(MockAnnot { a, strokes: Vec::new() });
            Ok("{}".into())
        })
    }

    fn fill_sign(&self, doc: DocId, m: &FillSign) -> Result<String> {
        let pages = self.with(doc, |d, _| Ok(d.edits.pages.len() as u32))?;
        if m.page >= pages {
            return Err(out_of_range(m.page, pages as usize));
        }
        let (name, w, h) = match m.kind {
            FillSignKind::Text => {
                ("text", m.text.as_deref().unwrap_or("").chars().count() as f32 * 6.0, 14.0)
            }
            FillSignKind::Cross => ("cross", 12.0, 12.0),
            FillSignKind::Check => ("check", 12.0, 12.0),
            FillSignKind::Dot => ("dot", 8.0, 8.0),
            FillSignKind::Line => ("line", 40.0, 6.0),
            FillSignKind::Signature => ("signature", 120.0, 40.0),
            FillSignKind::Initials => ("initials", 50.0, 30.0),
        };
        self.edit(doc, "Fill & Sign", |e, author| {
            let index = e.annots.iter().filter(|x| x.a.at.page == m.page).count() as u32;
            let a = Annotation {
                at: AnnotRef { page: m.page, index },
                kind: AnnotKind::Stamp,
                subtype: format!("FillSign:{name}"),
                rect: PtRect::new(m.at[0], m.at[1], m.at[0] + w.max(6.0), m.at[1] + h),
                color: Some(INK),
                contents: m.text.clone().unwrap_or_default(),
                author: author.to_string(),
                opacity: 1.0,
                width: None,
                modified: "D:20261223143000Z".into(),
                reply_to: None,
                locked: false,
            };
            e.annots.push(MockAnnot { a, strokes: Vec::new() });
            Ok("{}".into())
        })
    }

    fn signatures(&self, doc: DocId) -> Result<Vec<Signature>> {
        self.with(doc, |d, _| Ok(d.edits.signatures.clone()))
    }

    fn sign(&self, doc: DocId, r: &SignRequest) -> Result<String> {
        if r.password.is_empty() {
            return Err(BackendError::Failed("the password is incorrect".into()));
        }
        if r.field.is_none() && r.page.is_none() {
            return Err(BackendError::Failed("say which field to sign, or where".into()));
        }
        self.edit(doc, "Sign", |e, author| {
            let field = r.field.clone().unwrap_or_else(|| format!("Signature{}", e.signatures.len() + 1));
            e.signatures.push(Signature {
                field,
                signed: true,
                status: "unknown".into(),
                signer: Some(author.to_string()),
                date: Some("D:20261223143000Z".into()),
                reason: r.reason.clone(),
                location: r.location.clone(),
                page: r.page,
                rect: r.rect,
                certify: None,
                modification: "none".into(),
                json: "{}".into(),
            });
            Ok("{}".into())
        })
    }

    fn form_fields(&self, doc: DocId) -> Result<Vec<FormField>> {
        let count = self.with(doc, |d, _| Ok(d.edits.pages.len() as u32))?;
        let mut out = Vec::new();
        for page in 0..count {
            let (lay, r, size) = self.layout_of(doc, page)?;
            for mut f in lay.fields {
                f.page = page;
                f.rect = rotate_rect(f.rect, size, r.rot);
                out.push(f);
            }
        }
        Ok(out)
    }

    fn set_fields(&self, doc: DocId, values: &[(String, FieldValue)]) -> Result<String> {
        self.edit(doc, "Fill in form", |e, _| {
            for (k, v) in values {
                e.fields.insert(k.clone(), v.clone());
            }
            Ok("{}".into())
        })
    }

    fn undo(&self, doc: DocId) -> Result<String> {
        self.with(doc, |d, _| {
            let (label, before) = d.undo.pop().ok_or(BackendError::Failed("Nothing to undo".into()))?;
            let now = std::mem::replace(&mut d.edits, before);
            d.redo.push((label.clone(), now));
            d.generation += 1;
            d.dirty = true;
            Ok(label)
        })
    }

    fn redo(&self, doc: DocId) -> Result<String> {
        self.with(doc, |d, _| {
            let (label, after) = d.redo.pop().ok_or(BackendError::Failed("Nothing to redo".into()))?;
            let now = std::mem::replace(&mut d.edits, after);
            d.undo.push((label.clone(), now));
            d.generation += 1;
            d.dirty = true;
            Ok(label)
        })
    }

    fn page_op(&self, doc: DocId, op: &PageOp) -> Result<String> {
        if let PageOp::Extract { .. } = op {
            return Ok("{}".into());
        }
        let label = match op {
            PageOp::Rotate { .. } => "Rotate pages",
            PageOp::Delete { .. } => "Delete pages",
            PageOp::Move { .. } => "Move page",
            _ => "Insert pages",
        };
        self.edit(doc, label, |e, _| {
            let n = e.pages.len() as u32;
            let check = |p: u32| if p < n { Ok(()) } else { Err(out_of_range(p, n as usize)) };
            // Where each old page goes.
            let mut map: Vec<Option<u32>> = (0..n).map(Some).collect();
            match op {
                PageOp::Rotate { pages, degrees } => {
                    for p in pages {
                        check(*p)?;
                        let r = &mut e.pages[*p as usize].rot;
                        *r = ((*r as i32 + degrees).rem_euclid(360)) as u16;
                    }
                }
                PageOp::Delete { pages } => {
                    if pages.len() as u32 >= n {
                        return Err(BackendError::Failed("A document needs at least one page".into()));
                    }
                    let mut sorted = pages.clone();
                    sorted.sort_unstable();
                    sorted.dedup();
                    for p in sorted.iter().rev() {
                        check(*p)?;
                        e.pages.remove(*p as usize);
                    }
                    let mut next = 0;
                    for (old, m) in map.iter_mut().enumerate() {
                        if sorted.contains(&(old as u32)) {
                            *m = None;
                        } else {
                            *m = Some(next);
                            next += 1;
                        }
                    }
                }
                PageOp::Move { from, to } => {
                    check(*from)?;
                    let to = (*to).min(n - 1);
                    let p = e.pages.remove(*from as usize);
                    e.pages.insert(to as usize, p);
                    let mut order: Vec<u32> = (0..n).collect();
                    let x = order.remove(*from as usize);
                    order.insert(to as usize, x);
                    for (new, old) in order.iter().enumerate() {
                        map[*old as usize] = Some(new as u32);
                    }
                }
                PageOp::InsertBlank { at } | PageOp::InsertFile { at, .. } => {
                    let at = (*at).min(n);
                    e.pages.insert(at as usize, PageRef { src: None, rot: 0 });
                    for m in map.iter_mut().flatten() {
                        if *m >= at {
                            *m += 1;
                        }
                    }
                }
                PageOp::Extract { .. } => {}
            }
            e.annots.retain_mut(|m| match map.get(m.a.at.page as usize).copied().flatten() {
                Some(p) => {
                    m.a.at.page = p;
                    true
                }
                None => false,
            });
            Ok("{}".into())
        })
    }

    fn save(&self, doc: DocId, to: Option<&Path>) -> Result<String> {
        self.with(doc, |d, _| {
            if to.is_none() {
                d.dirty = false;
            }
            Ok("{}".into())
        })
    }

    fn export(&self, doc: DocId, format: &str, _path: &Path) -> Result<String> {
        self.with(doc, |d, _| {
            if d.meta.kind == DocKind::Pdf && format != "pdf" {
                return Err(BackendError::Failed(format!("a PDF can't be written as {format} here")));
            }
            Ok("{}".into())
        })
    }

    fn tool(&self, doc: DocId, name: &str, args_json: &str) -> Result<String> {
        let v: serde_json::Value = serde_json::from_str(args_json).unwrap_or_default();
        match name {
            "artefact_attachments" => Ok(r#"[{"index":0,"name":"Budget.xlsx","size":18432,"on_page":false}]"#.into()),
            "artefact_save_attachment" => {
                let path = v.get("path").and_then(|x| x.as_str()).unwrap_or_default();
                std::fs::write(path, b"mock attachment").map_err(|e| BackendError::Failed(e.to_string()))?;
                Ok("Budget.xlsx".into())
            }
            "artefact_highlights" => Ok("Page 1\n- A highlighted line\n".into()),
            "measure_info" => Ok(r#"{"reading":{"label":"12.5 m"}}"#.into()),
            "measure_distance" | "measure_perimeter" | "measure_area" => {
                self.edit(doc, "Add measurement", |_, _| Ok("{}".into()))
            }
            "measure_scale" => self.edit(doc, "Set scale", |_, _| Ok("{}".into())),
            "link_add" => self.edit(doc, "Add link", |_, _| Ok("{}".into())),
            "doc_combine" | "doc_create" | "doc_create_multiple" | "artefact_text_to_pdf"
            | "artefact_scan_save" => {
                let path = v.get("path").or_else(|| v.get("out")).and_then(|x| x.as_str()).unwrap_or("");
                Ok(format!(r#"{{"path":{}}}"#, serde_json::to_string(path).unwrap_or_else(|_| "\"\"".into())))
            }
            "page_add_image" => {
                let page = v.get("page").and_then(|x| x.as_u64()).unwrap_or(1).saturating_sub(1) as u32;
                let rect = v.get("rect").and_then(|x| x.as_array()).filter(|r| r.len() >= 4).map(|r| {
                    let f = |i: usize| r[i].as_f64().unwrap_or(0.0) as f32;
                    PtRect::new(f(0), f(1), f(2), f(3))
                });
                let (src, size) = self.with(doc, |d, _| {
                    let r = d.edits.pages.get(page as usize).ok_or_else(|| out_of_range(page, d.edits.pages.len()))?;
                    Ok((r.src.ok_or(BackendError::Failed("a blank page has no room here".into()))?, base_size(d.meta.kind)))
                })?;
                let rect = rect.unwrap_or_else(|| {
                    let (w, h) = (size.0 / 3.0, size.0 / 4.0);
                    PtRect::new(size.0 / 2.0 - w / 2.0, size.1 / 2.0 - h / 2.0, size.0 / 2.0 + w / 2.0, size.1 / 2.0 + h / 2.0)
                });
                self.edit(doc, "Add image", |e, _| {
                    e.img_added.push((src, rect));
                    Ok("{}".into())
                })
            }
            "image_edit" => {
                let page = v.get("page").and_then(|x| x.as_u64()).unwrap_or(1).saturating_sub(1) as u32;
                let number = v.get("image").and_then(|x| x.as_u64()).unwrap_or(0) as u32;
                let action = v.get("action").and_then(|x| x.as_str()).unwrap_or("").to_string();
                let src = self.with(doc, |d, _| {
                    let r = d.edits.pages.get(page as usize).ok_or_else(|| out_of_range(page, d.edits.pages.len()))?;
                    r.src.ok_or(BackendError::Failed("a blank page has no pictures".into()))
                })?;
                let (lay, ..) = self.layout_of(doc, page)?;
                let rect = v.get("rect").and_then(|x| x.as_array()).filter(|r| r.len() >= 4).map(|r| {
                    let f = |i: usize| r[i].as_f64().unwrap_or(0.0) as f32;
                    PtRect::new(f(0), f(1), f(2), f(3))
                });
                let quarters = v.get("quarters").and_then(|x| x.as_i64()).unwrap_or(1);
                // The numbers of a laid-out page count what is shown; the
                // changes are keyed by the page's own numbers, so find it.
                let own = self.with(doc, |d, _| {
                    let base = {
                        let mut e = d.edits.clone();
                        e.img_over.clear();
                        e.img_added.clear();
                        layout(&d.meta, src, &e).pictures.len() as u32
                    };
                    let mut shown = 0;
                    let mut key = None;
                    for i in 1..=base {
                        if !d.edits.img_over.get(&(src, i)).is_some_and(|o| o.gone) {
                            shown += 1;
                            if shown == number {
                                key = Some(i);
                            }
                        }
                    }
                    for (k, (s, _)) in d.edits.img_added.iter().enumerate() {
                        if *s == src && !d.edits.img_over.get(&(src, 1000 + k as u32)).is_some_and(|o| o.gone) {
                            shown += 1;
                            if shown == number {
                                key = Some(1000 + k as u32);
                            }
                        }
                    }
                    Ok(key)
                })?;
                let key = own.ok_or(BackendError::Failed("no such picture".into()))?;
                let current = lay.pictures.get(number as usize - 1).map(|p| p.0);
                self.edit(doc, "Edit image", |e, _| {
                    let o = e.img_over.entry((src, key)).or_default();
                    match action.as_str() {
                        "move" => o.rect = rect.or(o.rect),
                        "delete" => o.gone = true,
                        "rotate" | "rotate_by" => {
                            if let Some(r) = o.rect.or(current).filter(|_| quarters % 2 != 0 || action == "rotate_by") {
                                let (cx, cy) = ((r.x0 + r.x1) / 2.0, (r.y0 + r.y1) / 2.0);
                                let (hw, hh) = (r.height() / 2.0, r.width() / 2.0);
                                o.rect = Some(PtRect::new(cx - hw, cy - hh, cx + hw, cy + hh));
                            }
                        }
                        _ => {}
                    }
                    Ok("{}".into())
                })
            }
            "ocr_status" => Ok(r#"{"available":true}"#.into()),
            "ocr_recognize" => Ok(r#"{"pages":[]}"#.into()),
            "edit_undo" => {
                self.with(doc, |_, _| Ok(()))?;
                self.undo(doc)
            }
            "edit_redo" => {
                self.with(doc, |_, _| Ok(()))?;
                self.redo(doc)
            }
            _ => {
                self.with(doc, |_, _| Ok(()))?;
                Ok("{}".into())
            }
        }
    }

    fn sheets(&self, doc: DocId) -> Result<Vec<SheetInfo>> {
        self.with(doc, |d, _| {
            if d.meta.kind != DocKind::Sheets {
                return Err(BackendError::NoDocument);
            }
            Ok(sheet_list(d.meta.kind))
        })
    }

    fn sheet_axes(&self, doc: DocId, _sheet: u32, rows: u32, cols: u32) -> Result<SheetAxes> {
        self.sheets(doc)?;
        Ok(SheetAxes {
            col_widths: (0..cols).map(|c| if c == 0 { 120.0 } else { 72.0 }).collect(),
            row_heights: (0..rows).map(|r| if r == 0 { 24.0 } else { 20.0 }).collect(),
        })
    }

    fn sheet_cells(&self, doc: DocId, w: CellWindow) -> Result<Vec<Cell>> {
        let sheets = self.sheets(doc)?;
        let info = sheets.get(w.sheet as usize).ok_or(BackendError::Failed("no such sheet".into()))?.clone();
        self.with(doc, |d, _| {
            let mut out = Vec::new();
            let last = info.rows - 1;
            // The Total column wears a data bar, scaled to its largest value.
            let total_of = |r: u32| {
                cell_value(w.sheet, info.rows, r, 5, &d.edits.cells)
                    .and_then(|v| v.parse::<f64>().ok())
                    .unwrap_or(0.0)
            };
            let most = (1..last).map(total_of).fold(1.0f64, f64::max);
            for row in w.row0..(w.row0 + w.rows).min(info.rows) {
                for col in w.col0..(w.col0 + w.cols).min(info.cols) {
                    let Some(text) = cell_value(w.sheet, info.rows, row, col, &d.edits.cells) else {
                        continue;
                    };
                    let head = row == 0;
                    let total = row == info.rows - 1;
                    out.push(Cell {
                        row,
                        col,
                        align: if col == 0 || text.parse::<f64>().is_err() {
                            HAlign::Left
                        } else {
                            HAlign::Right
                        },
                        text,
                        fill: head.then_some(0xEEF2F7),
                        ink: INK,
                        bold: head || total,
                        italic: false,
                        underline: false,
                        strike: false,
                        size: 11.0,
                        valign: VAlign::Bottom,
                        wrap: false,
                        face: FontFace::Sans,
                        indent: u8::from(col == 0 && !head && !total),
                        rotation: 0,
                        bar: if col == 5 && !head && !total { (total_of(row) / most) as f32 } else { 0.0 },
                        bar_color: 0x63BE7B,
                        link: (w.sheet == 0 && row == 1 && col == 0).then(|| "Data!A1".to_string()),
                        left: CellEdge::default(),
                        top: if total {
                            CellEdge { weight: 1, color: INK, line: LineStyle::Double }
                        } else {
                            CellEdge::default()
                        },
                        right: CellEdge::default(),
                        bottom: if head {
                            CellEdge { weight: 2, color: 0x8A94A6, line: LineStyle::Solid }
                        } else {
                            CellEdge::default()
                        },
                    });
                }
            }
            Ok(out)
        })
    }

    fn sheet_pictures(&self, doc: DocId, sheet: u32) -> Result<Vec<SheetPicture>> {
        self.sheets(doc)?;
        if sheet != 1 {
            return Ok(Vec::new());
        }
        use image::ImageEncoder;
        // A small sky-and-hill picture on the Data sheet, right of its columns.
        let mut c = Canvas::new(240, 160, 1.0, 0, 0);
        c.picture(PtRect::new(0.0, 0.0, 240.0, 160.0), doc.0 * 17, (240.0, 160.0), 0);
        let mut png = Vec::new();
        image::codecs::png::PngEncoder::new(&mut png)
            .write_image(&c.img.rgba, 240, 160, image::ExtendedColorType::Rgba8)
            .map_err(|e| BackendError::Failed(e.to_string()))?;
        Ok(vec![SheetPicture { x: 700.0, y: 30.0, width: 180.0, height: 120.0, data: png }])
    }

    fn sheet_charts(&self, doc: DocId, sheet: u32) -> Result<Vec<SheetChart>> {
        let sheets = self.sheets(doc)?;
        if sheet != 0 {
            return Ok(Vec::new());
        }
        let rows = sheets[0].rows;
        // Column totals Q1..Q4 as bars, drawn the way GridCraft's steps are.
        let totals: Vec<f64> = self.with(doc, |d, _| {
            Ok((1..5)
                .map(|c| {
                    cell_value(0, rows, rows - 1, c, &d.edits.cells)
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(0.0)
                })
                .collect())
        })?;
        let (w, h) = (320.0f32, 200.0f32);
        let most = totals.iter().copied().fold(1.0, f64::max) as f32;
        let mut prims = vec![
            serde_json::json!({ "Rect": { "x": 0.0, "y": 0.0, "w": w, "h": h, "fill": [255, 255, 255, 255],
                "stroke": [[217, 217, 217, 255], 0.75], "radius": 0.0 } }),
            serde_json::json!({ "Text": { "x": w / 2.0, "y": 10.0, "text": "Totals by quarter", "size": 13.0,
                "color": [64, 64, 64, 255], "bold": true, "align": "Center", "valign": "Top", "rotation": 0.0 } }),
            serde_json::json!({ "Line": { "pts": [[36.0, h - 28.0], [w - 12.0, h - 28.0]], "color": [191, 191, 191, 255],
                "width": 0.75, "dash": false } }),
        ];
        let slot = (w - 48.0) / 4.0;
        for (i, t) in totals.iter().enumerate() {
            let bh = (*t as f32 / most) * (h - 70.0);
            let x = 36.0 + slot * i as f32 + slot * 0.2;
            prims.push(serde_json::json!({ "Rect": { "x": x, "y": h - 28.0 - bh, "w": slot * 0.6, "h": bh,
                "fill": [68, 114, 196, 255], "stroke": null, "radius": 0.0 } }));
            prims.push(
                serde_json::json!({ "Text": { "x": x + slot * 0.3, "y": h - 22.0, "text": SHEET_HEAD[i + 1],
                "size": 10.0, "color": [89, 89, 89, 255], "bold": false, "align": "Center", "valign": "Top",
                "rotation": 0.0 } }),
            );
        }
        Ok(vec![SheetChart {
            x: 500.0,
            y: 24.0,
            width: w,
            height: h,
            chart_width: w,
            chart_height: h,
            prims: serde_json::Value::Array(prims).to_string(),
        }])
    }

    fn sheet_stats(&self, doc: DocId, sheet: u32, area: CellSpan) -> Result<SheetStats> {
        let sheets = self.sheets(doc)?;
        let info = sheets.get(sheet as usize).ok_or(BackendError::Failed("no such sheet".into()))?.clone();
        self.with(doc, |d, _| {
            let mut s = SheetStats { min: f64::INFINITY, max: f64::NEG_INFINITY, ..Default::default() };
            for row in area.row0..=area.row1.min(info.rows.saturating_sub(1)) {
                for col in area.col0..=area.col1.min(info.cols.saturating_sub(1)) {
                    let Some(v) = cell_value(sheet, info.rows, row, col, &d.edits.cells) else { continue };
                    s.filled += 1;
                    if let Ok(n) = v.parse::<f64>() {
                        s.numbers += 1;
                        s.sum += n;
                        s.min = s.min.min(n);
                        s.max = s.max.max(n);
                    }
                }
            }
            if s.numbers == 0 {
                (s.min, s.max) = (0.0, 0.0);
            }
            Ok(s)
        })
    }

    fn sheet_find(
        &self,
        doc: DocId,
        sheet: u32,
        query: &str,
        case_sensitive: bool,
        limit: u32,
    ) -> Result<Vec<CellSpan>> {
        let sheets = self.sheets(doc)?;
        let info = sheets.get(sheet as usize).ok_or(BackendError::Failed("no such sheet".into()))?.clone();
        if query.is_empty() {
            return Ok(Vec::new());
        }
        let fold = |t: &str| if case_sensitive { t.to_string() } else { t.to_lowercase() };
        let q = fold(query);
        self.with(doc, |d, _| {
            let mut out = Vec::new();
            for row in 0..info.rows {
                for col in 0..info.cols {
                    if out.len() as u32 >= limit {
                        return Ok(out);
                    }
                    if cell_value(sheet, info.rows, row, col, &d.edits.cells)
                        .is_some_and(|v| fold(&v).contains(&q))
                    {
                        out.push(CellSpan { row0: row, col0: col, row1: row, col1: col });
                    }
                }
            }
            Ok(out)
        })
    }

    fn sheet_merges(&self, doc: DocId, _sheet: u32) -> Result<Vec<CellSpan>> {
        self.sheets(doc)?;
        Ok(Vec::new())
    }

    fn sheet_input(&self, doc: DocId, sheet: u32, row: u32, col: u32) -> Result<String> {
        let sheets = self.sheets(doc)?;
        let rows = sheets.get(sheet as usize).map_or(1, |s| s.rows);
        self.with(doc, |d, _| {
            Ok(d.edits
                .cells
                .get(&(sheet, row, col))
                .cloned()
                .or_else(|| cell_input(sheet, rows, row, col))
                .unwrap_or_default())
        })
    }

    fn set_cell(&self, doc: DocId, sheet: u32, row: u32, col: u32, input: &str) -> Result<String> {
        self.sheets(doc)?;
        self.edit(doc, "Edit cell", |e, _| {
            e.cells.insert((sheet, row, col), input.to_string());
            Ok("{}".into())
        })
    }

    fn sheet_command(
        &self,
        doc: DocId,
        _sheet: u32,
        _area: CellSpan,
        command: &str,
        _params: &str,
    ) -> Result<String> {
        self.sheets(doc)?;
        match command {
            "edit.undo" => self.undo(doc),
            "edit.redo" => self.redo(doc),
            _ => self.edit(doc, command, |_, _| Ok("{}".into())),
        }
    }

    fn word_marks(&self, _doc: DocId, _page: u32) -> Result<Vec<WordMark>> {
        Ok(Vec::new())
    }

    fn paragraphs(&self, doc: DocId, page: u32) -> Result<Vec<Paragraph>> {
        let (lay, r, size) = self.layout_of(doc, page)?;
        let styles = self.with(doc, |d, _| Ok(d.edits.para_styles.clone()))?;
        Ok(lay
            .paragraphs
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let st = r.src.and_then(|src| styles.get(&(src, i as u32)));
                let italic = st.and_then(|s| s.italic).unwrap_or(false);
                let font = match st.and_then(|s| s.font) {
                    Some(EditFont::Serif) => "Times",
                    Some(EditFont::Mono) => "Courier",
                    _ => "Helvetica",
                };
                Paragraph {
                    page,
                    index: i as u32,
                    text: p.text.clone(),
                    rect: rotate_rect(p.rect, size, r.rot),
                    size: p.size,
                    bold: p.bold,
                    italic,
                    color: st.and_then(|s| s.color).unwrap_or(if p.bold { INK } else { BODY }),
                    font: format!("{font}{}", if p.bold { "-Bold" } else { "" }),
                    runs: Vec::new(),
                }
            })
            .collect())
    }

    fn page_images(&self, doc: DocId, page: u32) -> Result<Vec<PageImage>> {
        let (lay, ..) = self.layout_of(doc, page)?;
        Ok(lay
            .pictures
            .iter()
            .enumerate()
            .map(|(i, (r, _))| PageImage { index: i as u32 + 1, rect: *r, visible: *r, form: false })
            .collect())
    }

    fn edit_paragraph(&self, doc: DocId, page: u32, index: u32, edit: &ParagraphEdit) -> Result<String> {
        let src = self.with(doc, |d, _| {
            let r =
                d.edits.pages.get(page as usize).ok_or_else(|| out_of_range(page, d.edits.pages.len()))?;
            r.src.ok_or(BackendError::Failed("a blank page has no text".into()))
        })?;
        let label = if edit.text.as_deref() == Some("") { "Delete text" } else { "Edit text" };
        self.edit(doc, label, |e, _| {
            if let Some(t) = &edit.text {
                e.paragraphs.insert((src, index), t.clone());
            }
            let st = e.para_styles.entry((src, index)).or_default();
            let ParagraphEdit { text: _, font, bold, italic, size, color, align, offset, width, underline, ranges: _ } =
                edit.clone();
            st.underline = underline.or(st.underline);
            st.font = font.or(st.font);
            st.bold = bold.or(st.bold);
            st.italic = italic.or(st.italic);
            st.size = size.or(st.size);
            st.color = color.or(st.color);
            st.align = align.or(st.align);
            st.offset = offset.or(st.offset);
            st.width = width.or(st.width);
            Ok("{}".into())
        })
    }

    fn set_paragraph_text(&self, doc: DocId, page: u32, index: u32, text: &str) -> Result<String> {
        let src = self.with(doc, |d, _| {
            let r =
                d.edits.pages.get(page as usize).ok_or_else(|| out_of_range(page, d.edits.pages.len()))?;
            r.src.ok_or(BackendError::Failed("a blank page has no text".into()))
        })?;
        self.edit(doc, "Edit text", |e, _| {
            e.paragraphs.insert((src, index), text.to_string());
            Ok("{}".into())
        })
    }

    fn word_command(&self, doc: DocId, command: &str, _params: &str) -> Result<String> {
        match command {
            "edit.undo" => self.undo(doc),
            "edit.redo" => self.redo(doc),
            c if c.starts_with("caret.") || c.starts_with("select.") || c == "format.state" => {
                Ok("{\"bold\":false,\"italic\":false,\"underline\":false}".into())
            }
            _ => self.edit(doc, command, |_, _| Ok("{}".into())),
        }
    }

    fn slide_notes(&self, doc: DocId, page: u32) -> Result<String> {
        self.with(doc, |d, _| {
            Ok(if d.meta.kind == DocKind::Slides {
                format!("Slide {}: say it in one breath, then pause.", page + 1)
            } else {
                String::new()
            })
        })
    }
}

fn ink_of(e: &Edits, page: u32) -> Vec<(Vec<[f32; 2]>, u32, f32, f32)> {
    e.annots
        .iter()
        .filter(|m| m.a.at.page == page && m.a.kind == AnnotKind::Ink)
        .flat_map(|m| {
            let (c, o, w) = (m.a.color.unwrap_or(INK), m.a.opacity, m.a.width.unwrap_or(2.0));
            m.strokes.iter().map(move |s| (s.clone(), c, o, w))
        })
        .collect()
}
