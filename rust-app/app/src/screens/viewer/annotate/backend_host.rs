//! The tools' [`EditHost`] over the app's [`Backend`]. It reads the
//! document's annotations, form fields and text from the backend once a frame
//! (`sync`), keeps what the user does in an outbox, and sends it (`flush`).
//! Nothing here blocks: the lists are the last ones the backend delivered, and
//! an edit shows when the backend's generation moves.
//!
//! What the backend has no call for yet (replies, the marks of Fill & Sign,
//! digital signatures, digital IDs) is kept in a [`MemoryHost`] beside it and
//! shown as if the document had it; the engine's own tools take over there
//! when they land (`comment_reply`, `fill_sign_add`, `sign_document`).

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use rust_glass::prelude::*;

use super::host::EditHost;
use super::memory::MemoryHost;
use super::model::*;
use crate::backend::{
    self, AnnotEdit, AnnotKind, AnnotRef, Annotation, Backend, DocInfo, Fetch, FieldKind as BFieldKind, FormField,
    MarkupKind as BMarkup, NewAnnotation, PtRect, Ticket,
};
use crate::mock::DocId;

/// Which of the two stores took an edit, for undo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Origin {
    Backend,
    Local,
}

/// What the user did, until `flush` sends it.
enum Cmd {
    Add(NewAnnotation),
    Edit(AnnotRef, AnnotEdit),
    Delete(AnnotRef),
    Fields(Vec<(String, backend::FieldValue)>),
    Undo,
    Redo,
}

/// See the module.
pub struct BackendHost {
    doc: DocId,
    info: Option<Arc<DocInfo>>,
    raw: Option<Arc<Vec<Annotation>>>,
    from_backend: Vec<Annot>,
    merged: Option<Shared<Annot>>,
    merged_rev: u64,
    rev: u64,
    fields: Shared<Field>,
    raw_fields: Option<Arc<Vec<FormField>>>,
    glyphs: HashMap<usize, Arc<PageGlyphs>>,
    wanted_text: HashSet<usize>,
    outbox: Vec<Cmd>,
    tickets: Vec<Ticket>,
    messages: Vec<String>,
    history: Vec<Origin>,
    redo_history: Vec<Origin>,
    /// What the backend has no call for.
    local: MemoryHost,
    author: String,
    /// Backend "mock": the replies, fill marks and signatures stay local.
    mock: bool,
}

impl BackendHost {
    pub fn new(doc: DocId) -> Self {
        Self {
            doc,
            info: None,
            raw: None,
            from_backend: Vec::new(),
            merged: None,
            merged_rev: u64::MAX,
            rev: 0,
            fields: Arc::new(Vec::new()),
            raw_fields: None,
            glyphs: HashMap::new(),
            wanted_text: HashSet::new(),
            outbox: Vec::new(),
            tickets: Vec::new(),
            messages: Vec::new(),
            history: Vec::new(),
            redo_history: Vec::new(),
            local: MemoryHost::empty(),
            author: String::new(),
            mock: true,
        }
    }

    pub fn doc(&self) -> DocId {
        self.doc
    }

    /// How many annotations of the backend are on `page`.
    fn backend_count(&self, page: usize) -> usize {
        self.from_backend.iter().filter(|a| a.id.page == page).count()
    }

    /// The merged id of the local annotation `a`.
    fn merged_id(&self, a: &Annot) -> AnnotId {
        AnnotId { page: a.id.page, index: self.backend_count(a.id.page) + a.id.index }
    }

    /// The local id of a merged id that is past the backend's annotations.
    fn local_id(&self, id: AnnotId) -> Option<AnnotId> {
        let n = self.backend_count(id.page);
        (id.index >= n).then_some(AnnotId { page: id.page, index: id.index - n })
    }

    fn rebuild(&mut self) {
        let local = self.local.annots();
        let mut all = self.from_backend.clone();
        for a in local.iter() {
            let mut b = a.clone();
            b.id = self.merged_id(a);
            all.push(b);
        }
        all.sort_by_key(|a| (a.id.page, a.id.index));
        self.merged = Some(Arc::new(all));
        self.merged_rev = self.rev;
    }

    fn bump(&mut self) {
        self.rev += 1;
    }

    fn done(&mut self, be: &mut dyn Backend) {
        self.tickets.retain(|t| match be.take_done(*t) {
            None => true,
            Some(Ok(_)) => false,
            Some(Err(e)) => {
                self.messages.push(e.to_string());
                false
            }
        });
    }
}

fn pt(r: PtRect) -> Rect {
    Rect { min: vec2(r.x0, r.y0), max: vec2(r.x1, r.y1) }
}

fn ptr(r: Rect) -> PtRect {
    PtRect::new(r.min.x, r.min.y, r.max.x, r.max.y)
}

/// Seconds since the epoch of a PDF date ("D:20261223143000Z"), 0 if it
/// cannot be read.
fn pdf_time(s: &str) -> i64 {
    let d: Vec<i64> = s
        .trim_start_matches("D:")
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect::<Vec<_>>()
        .chunks(2)
        .map(|c| c.iter().collect::<String>().parse().unwrap_or(0))
        .collect();
    if d.len() < 4 {
        return 0;
    }
    let (y, m, day) = (d[0] * 100 + d[1], d[2].max(1), d[3].max(1));
    let (h, mi, sec) = (d.get(4).copied().unwrap_or(0), d.get(5).copied().unwrap_or(0), d.get(6).copied().unwrap_or(0));
    // Days from civil, as in Howard Hinnant's algorithm.
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    days * 86_400 + h * 3600 + mi * 60 + sec
}

fn convert(a: &Annotation) -> Annot {
    let kind = match a.kind {
        AnnotKind::Highlight => Kind::Highlight,
        AnnotKind::Underline | AnnotKind::Squiggly => Kind::Underline,
        AnnotKind::Strikeout => Kind::StrikeOut,
        AnnotKind::Note => Kind::Note,
        AnnotKind::TextBox => Kind::FreeText,
        AnnotKind::Ink => Kind::Ink,
        AnnotKind::Shape => {
            if a.subtype == "Circle" {
                Kind::Circle
            } else {
                Kind::Square
            }
        }
        AnnotKind::Stamp => Kind::Stamp,
        AnnotKind::Sound => Kind::Sound,
        AnnotKind::Other => Kind::Other,
    };
    let rect = pt(a.rect);
    let mut out = Annot::new(a.at.page as usize, kind);
    out.id.index = a.at.index as usize;
    out.rgb = a.color.unwrap_or(0xFFD100);
    out.opacity = a.opacity;
    out.width = a.width.unwrap_or(1.0);
    out.rect = rect;
    if kind.is_markup() {
        out.quads = vec![rect];
    }
    out.text = a.contents.clone();
    out.author = a.author.clone();
    out.time = pdf_time(&a.modified);
    out.reply_to = a.reply_to.map(|i| i as usize);
    out.locked = a.locked;
    out
}

fn convert_field(f: &FormField) -> Field {
    Field {
        name: f.name.clone(),
        kind: match f.kind {
            BFieldKind::Text => FieldKind::Text,
            BFieldKind::Checkbox => FieldKind::Checkbox,
            BFieldKind::Radio => FieldKind::Radio,
            BFieldKind::Button => FieldKind::Button,
            BFieldKind::Combo => FieldKind::Combo,
            BFieldKind::List => FieldKind::List,
            BFieldKind::Signature => FieldKind::Signature,
        },
        page: f.page as usize,
        rect: pt(f.rect),
        value: f.value.clone(),
        on: f.on,
        export: f.export.clone(),
        options: f.options.clone(),
        read_only: f.read_only,
        multiline: f.multiline,
        password: f.password,
        max_length: f.max_length.map(|n| n as usize),
        signed: false,
    }
}

impl EditHost for BackendHost {
    fn sync(&mut self, be: &mut dyn Backend) {
        self.done(be);
        self.mock = be.name() == "mock";
        let doc = self.doc;
        if let Fetch::Ready(info) = be.info(doc) {
            let changed = self.info.as_ref().is_none_or(|i| i.generation != info.generation);
            if changed {
                self.bump();
            }
            self.local.ensure_pages(info.pages.len());
            self.info = Some(info);
        }
        if let Fetch::Ready(list) = be.annotations(doc)
            && self.raw.as_ref().is_none_or(|r| !Arc::ptr_eq(r, &list))
        {
            self.from_backend = list.iter().map(convert).collect();
            self.from_backend.sort_by_key(|a| (a.id.page, a.id.index));
            self.raw = Some(list);
            self.bump();
        }
        if let Fetch::Ready(list) = be.form_fields(doc)
            && self.raw_fields.as_ref().is_none_or(|r| !Arc::ptr_eq(r, &list))
        {
            let signed: HashSet<String> =
                self.local.signatures().iter().filter(|s| s.status != SigStatus::Unsigned).map(|s| s.field.clone()).collect();
            let mut fields: Vec<Field> = list.iter().map(convert_field).collect();
            for f in &mut fields {
                f.signed = signed.contains(&f.name);
            }
            self.fields = Arc::new(fields);
            self.raw_fields = Some(list);
        }
        let wanted: Vec<usize> = self.wanted_text.iter().copied().collect();
        for page in wanted {
            if self.glyphs.contains_key(&page) {
                continue;
            }
            if let Fetch::Ready(t) = be.page_text(doc, page as u32) {
                let glyphs: Vec<Glyph> = t.glyphs.iter().map(|g| Glyph { ch: g.ch, rect: pt(g.rect) }).collect();
                let mut starts: Vec<usize> = t.lines().map(|l| l.start).collect();
                starts.push(glyphs.len());
                self.glyphs.insert(page, Arc::new(PageGlyphs { glyphs, line_starts: starts }));
            }
        }
    }

    fn flush(&mut self, be: &mut dyn Backend) {
        let doc = self.doc;
        if !self.outbox.is_empty() && !self.author.is_empty() {
            be.set_author(&self.author);
        }
        for cmd in std::mem::take(&mut self.outbox) {
            let t = match cmd {
                Cmd::Add(n) => be.add_annotation(doc, n),
                Cmd::Edit(at, e) => be.edit_annotation(doc, at, e),
                Cmd::Delete(at) => be.delete_annotation(doc, at),
                Cmd::Fields(v) => be.set_fields(doc, v),
                Cmd::Undo => be.undo(doc),
                Cmd::Redo => be.redo(doc),
            };
            self.tickets.push(t);
        }
        self.done(be);
    }

    fn take_messages(&mut self) -> Vec<String> {
        std::mem::take(&mut self.messages)
    }

    fn generation(&self) -> u64 {
        self.info.as_ref().map_or(0, |i| i.generation) + self.local.generation() * 1_000_003 + self.rev
    }

    fn can_annotate(&self) -> bool {
        self.info.as_ref().is_some_and(|i| i.can_annotate)
    }

    fn can_fill_forms(&self) -> bool {
        self.info.as_ref().is_some_and(|i| i.can_fill_forms)
    }

    fn read_only(&self) -> Option<String> {
        self.info.as_ref().and_then(|i| i.read_only.clone())
    }

    fn tiles_show_annotations(&self) -> bool {
        true
    }

    fn tiles_show(&self, a: &Annot) -> bool {
        // What the backend holds; the local replies, marks of Fill & Sign and
        // signature boxes the overlay draws itself.
        a.id.index < self.backend_count(a.id.page)
    }

    fn tiles_will_show(&self, kind: Kind) -> bool {
        matches!(kind, Kind::Highlight | Kind::Underline | Kind::StrikeOut | Kind::Ink | Kind::FreeText | Kind::Note)
    }

    fn set_author(&mut self, name: &str) {
        self.author = name.to_string();
    }

    fn annots(&mut self) -> Shared<Annot> {
        if self.merged.is_none() || self.merged_rev != self.rev + self.local.generation() * 7919 {
            self.rebuild();
            self.merged_rev = self.rev + self.local.generation() * 7919;
        }
        self.merged.clone().unwrap_or_default()
    }

    fn add(&mut self, annot: Annot) {
        let page = annot.id.page as u32;
        let n = match annot.kind {
            Kind::Highlight | Kind::Underline | Kind::StrikeOut => {
                let kind = match annot.kind {
                    Kind::Highlight => BMarkup::Highlight,
                    Kind::Underline => BMarkup::Underline,
                    _ => BMarkup::Strikeout,
                };
                Some(NewAnnotation::Markup {
                    page,
                    kind,
                    rects: annot.quads.iter().map(|q| ptr(*q)).collect(),
                    color: annot.rgb,
                    opacity: annot.opacity,
                    contents: annot.text.clone(),
                })
            }
            // The engine puts the icon's corner at the point: the bubble is
            // drawn on its centre.
            Kind::Note => Some(NewAnnotation::Note {
                page,
                at: [annot.rect.min.x - 10.0, annot.rect.min.y - 10.0],
                contents: annot.text.clone(),
                color: annot.rgb,
            }),
            Kind::FreeText => Some(NewAnnotation::TextBox {
                page,
                rect: ptr(annot.rect),
                contents: annot.text.clone(),
                color: annot.rgb,
                font_size: annot.font_size,
            }),
            Kind::Ink => Some(NewAnnotation::Ink {
                page,
                strokes: annot.strokes.iter().map(|s| s.iter().map(|p| [p.x, p.y]).collect()).collect(),
                color: annot.rgb,
                opacity: annot.opacity,
                width: annot.width,
            }),
            _ => None,
        };
        match n {
            Some(n) => {
                self.outbox.push(Cmd::Add(n));
                self.history.push(Origin::Backend);
            }
            None => {
                self.local.add(annot);
                self.history.push(Origin::Local);
            }
        }
        self.redo_history.clear();
        self.bump();
    }

    fn reply(&mut self, to: AnnotId, text: &str, author: &str) {
        // The parent's number is the merged list's, which is the backend's
        // for everything a reply can be to.
        self.local.ensure_pages(to.page + 1);
        let parent = self.annots().iter().find(|a| a.id == to).cloned();
        let mut a = Annot::new(to.page, Kind::Note);
        if let Some(p) = &parent {
            a.rect = p.rect;
            a.rgb = p.rgb;
        }
        a.text = text.to_string();
        a.author = author.to_string();
        a.reply_to = Some(to.index);
        self.local.add(a);
        self.history.push(Origin::Local);
        self.redo_history.clear();
        self.bump();
    }

    fn edit(&mut self, id: AnnotId, edit: Edit) {
        if let Some(local) = self.local_id(id) {
            self.local.edit(local, edit);
            self.history.push(Origin::Local);
        } else {
            let at = AnnotRef { page: id.page as u32, index: id.index as u32 };
            let rect = self.from_backend.iter().find(|a| a.id == id).map(|a| a.rect);
            let mut e = AnnotEdit::default();
            match edit {
                Edit::Color(c) => e.color = Some(c),
                Edit::Opacity(o) => e.opacity = Some(o),
                Edit::Width(w) => e.width = Some(w),
                Edit::Text(t) => e.contents = Some(t),
                Edit::Move(d) => e.offset = Some([d.x, d.y]),
                Edit::Resize(r) => e.rect = Some(ptr(r)),
                Edit::Scale(k) => {
                    if let Some(r) = rect {
                        e.rect = Some(ptr(Rect { min: r.min, max: r.min + (r.max - r.min) * k }));
                    }
                }
            }
            self.outbox.push(Cmd::Edit(at, e));
            self.history.push(Origin::Backend);
        }
        self.redo_history.clear();
        self.bump();
    }

    fn delete(&mut self, id: AnnotId) {
        if let Some(local) = self.local_id(id) {
            self.local.delete(local);
            self.history.push(Origin::Local);
        } else {
            self.outbox.push(Cmd::Delete(AnnotRef { page: id.page as u32, index: id.index as u32 }));
            self.local.parent_removed(id.page, id.index);
            self.history.push(Origin::Backend);
        }
        self.redo_history.clear();
        self.bump();
    }

    fn undo(&mut self) {
        match self.history.pop() {
            Some(Origin::Local) => {
                self.local.undo();
                self.redo_history.push(Origin::Local);
            }
            Some(Origin::Backend) | None => {
                self.outbox.push(Cmd::Undo);
                self.redo_history.push(Origin::Backend);
            }
        }
        self.bump();
    }

    fn redo(&mut self) {
        match self.redo_history.pop() {
            Some(Origin::Local) => {
                self.local.redo();
                self.history.push(Origin::Local);
            }
            Some(Origin::Backend) | None => {
                self.outbox.push(Cmd::Redo);
                self.history.push(Origin::Backend);
            }
        }
        self.bump();
    }

    fn undo_label(&self) -> Option<String> {
        match self.history.last() {
            Some(Origin::Local) => self.local.undo_label(),
            _ => self.info.as_ref().and_then(|i| i.undo.clone()),
        }
    }

    fn redo_label(&self) -> Option<String> {
        match self.redo_history.last() {
            Some(Origin::Local) => self.local.redo_label(),
            _ => self.info.as_ref().and_then(|i| i.redo.clone()),
        }
    }

    fn page_glyphs(&mut self, page: usize) -> Option<Arc<PageGlyphs>> {
        self.wanted_text.insert(page);
        self.glyphs.get(&page).cloned()
    }

    fn fields(&mut self) -> Shared<Field> {
        self.fields.clone()
    }

    fn set_field(&mut self, name: &str, value: FieldValue) {
        let v = match value {
            FieldValue::Text(t) => backend::FieldValue::Text(t),
            FieldValue::On(b) => backend::FieldValue::On(b),
            FieldValue::Choice(c) => backend::FieldValue::Choice(c),
        };
        self.outbox.push(Cmd::Fields(vec![(name.to_string(), v)]));
        self.history.push(Origin::Backend);
        self.redo_history.clear();
        self.bump();
    }

    fn reset_form(&mut self) {
        let all: Vec<(String, backend::FieldValue)> = self
            .fields
            .iter()
            .filter(|f| !f.read_only)
            .map(|f| {
                let v = match f.kind {
                    FieldKind::Checkbox | FieldKind::Radio => backend::FieldValue::On(false),
                    _ => backend::FieldValue::Text(String::new()),
                };
                (f.name.clone(), v)
            })
            .collect();
        self.outbox.push(Cmd::Fields(all));
        self.history.push(Origin::Backend);
        self.bump();
    }

    fn signatures(&mut self) -> Shared<SigInfo> {
        // The signature fields of the document that nobody signed yet are
        // listed too.
        let signed = self.local.signatures();
        let mut all: Vec<SigInfo> = signed.iter().cloned().collect();
        for f in self.fields.iter().filter(|f| f.kind == FieldKind::Signature) {
            if !all.iter().any(|s| s.field == f.name) {
                all.push(SigInfo {
                    field: f.name.clone(),
                    status: SigStatus::Unsigned,
                    signer: String::new(),
                    date: String::new(),
                    reason: String::new(),
                    location: String::new(),
                    page: Some(f.page),
                    rect: Some(f.rect),
                    certified: false,
                    self_signed: false,
                    issuer: String::new(),
                    valid_until: String::new(),
                    trusted: false,
                    details: Vec::new(),
                });
            }
        }
        Arc::new(all)
    }

    fn digital_ids(&mut self) -> Shared<DigitalId> {
        self.local.digital_ids()
    }

    fn sign(&mut self, request: &SignRequest) -> Result<(), String> {
        self.local.ensure_pages(request.page + 1);
        let r = self.local.sign(request);
        if r.is_ok() {
            self.history.push(Origin::Local);
            self.redo_history.clear();
            // The field is signed now.
            let mut fields = (*self.fields).clone();
            if let Some(name) = &request.field {
                for f in fields.iter_mut().filter(|f| &f.name == name) {
                    f.signed = true;
                }
            }
            self.fields = Arc::new(fields);
            self.bump();
        }
        r
    }

    fn create_id(&mut self, name: &str, email: &str, organisation: &str, password: &str) -> Result<(), String> {
        self.local.create_id(name, email, organisation, password)
    }

    fn remove_id(&mut self, index: usize) {
        self.local.remove_id(index);
    }

    fn set_trusted(&mut self, field: &str, trusted: bool) {
        self.local.set_trusted(field, trusted);
        self.bump();
    }

    fn scribble(&self, initials: bool) -> Option<Scribble> {
        self.local.scribble(initials)
    }

    fn set_scribble(&mut self, initials: bool, scribble: Option<Scribble>) {
        self.local.set_scribble(initials, scribble);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pdf_dates_read() {
        // 2026-12-23 14:30:00 UTC.
        assert_eq!(pdf_time("D:20261223143000Z"), 1_798_036_200);
        assert_eq!(pdf_time("nonsense"), 0);
    }
}
