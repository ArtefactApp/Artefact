//! An [`EditHost`] that keeps everything in memory: annotations, a small
//! form, signatures, undo. It is the backend of the tools until the engine's
//! is wired, and what the tests and captures of this module run on. It also
//! knows a demo document: text laid out line by line, so Markup has glyphs to
//! mark.

use std::sync::Arc;

use rust_glass::prelude::*;

use super::host::EditHost;
use super::model::*;

/// A page of the demo document: US Letter.
pub const PAGE: Vec2 = vec2(612.0, 792.0);

/// Characters per line and the width and height of one, in points, in the
/// demo text.
pub const COLUMNS: usize = 76;
pub const ADVANCE: f32 = 6.1;
pub const LINE_HEIGHT: f32 = 17.0;
pub const FONT: f32 = 10.5;
pub const TOP: f32 = 118.0;
pub const LEFT: f32 = 72.0;
pub const LINES: usize = 36;

const WORDS: &[&str] = &[
    "Artefact", "keeps", "documents", "notes", "and", "to-dos", "on", "one", "glass", "desk.", "This", "report",
    "covers", "the", "quarter's", "progress,", "the", "reading", "experience,", "and", "the", "tools", "for",
    "editing,", "signing", "and", "sharing", "PDF", "files.",
];

/// The text of line `line` of page `page` of the demo document.
pub fn demo_line(page: usize, line: usize) -> String {
    let mut out = String::new();
    let mut w = (page * 7 + line * 5) % WORDS.len();
    // A blank line between paragraphs.
    if line % 7 == 6 {
        return out;
    }
    loop {
        let word = WORDS[w % WORDS.len()];
        if out.len() + word.len() + 1 > COLUMNS {
            break;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
        w += 1;
    }
    out
}

/// The glyph layer of the demo page `page`.
pub fn demo_glyphs(page: usize) -> PageGlyphs {
    let mut glyphs = Vec::new();
    let mut starts = Vec::new();
    for line in 0..LINES {
        let text = demo_line(page, line);
        if text.is_empty() {
            continue;
        }
        starts.push(glyphs.len());
        let y = TOP + line as f32 * LINE_HEIGHT;
        for (i, ch) in text.chars().enumerate() {
            let x = LEFT + i as f32 * ADVANCE;
            glyphs.push(Glyph { ch, rect: Rect { min: vec2(x, y), max: vec2(x + ADVANCE, y + 13.0) } });
        }
    }
    starts.push(glyphs.len());
    PageGlyphs { glyphs, line_starts: starts }
}

#[derive(Clone, Default)]
struct Doc {
    pages: Vec<Vec<Annot>>,
    fields: Vec<Field>,
    sigs: Vec<SigInfo>,
}

/// See the module.
pub struct MemoryHost {
    doc: Doc,
    undo: Vec<(String, Doc)>,
    redo: Vec<(String, Doc)>,
    generation: u64,
    cache: Option<Shared<Annot>>,
    ids: Arc<Vec<DigitalId>>,
    scribbles: [Option<Scribble>; 2],
    sign_done: Option<Result<(), String>>,
    glyphs: Vec<Arc<PageGlyphs>>,
    pub can_annotate: bool,
    pub can_fill: bool,
    /// What the host answers to `tiles_show_annotations`.
    pub tiles_draw_annots: bool,
}

impl MemoryHost {
    /// No pages yet; [`Self::ensure_pages`] adds them.
    pub fn empty() -> Self {
        let mut h = Self::demo(0);
        h.glyphs.clear();
        h
    }

    /// At least `n` pages.
    pub fn ensure_pages(&mut self, n: usize) {
        if self.doc.pages.len() < n {
            self.doc.pages.resize(n, Vec::new());
        }
    }

    /// A document of `pages` pages of text, a form on the third page.
    pub fn demo(pages: usize) -> Self {
        let mut doc = Doc { pages: vec![Vec::new(); pages], ..Default::default() };
        let field = |name: &str, kind: FieldKind, page: usize, r: Rect| Field {
            name: name.into(),
            kind,
            page,
            rect: r,
            value: None,
            on: false,
            export: None,
            options: Vec::new(),
            read_only: false,
            multiline: false,
            password: false,
            max_length: None,
            signed: false,
        };
        if pages > 2 {
            let at = |y: f32, h: f32| Rect { min: vec2(LEFT, y), max: vec2(LEFT + 230.0, y + h) };
            doc.fields.push(field("name", FieldKind::Text, 2, at(160.0, 22.0)));
            doc.fields.push(field("email", FieldKind::Text, 2, at(196.0, 22.0)));
            let mut notes = field("notes", FieldKind::Text, 2, at(232.0, 62.0));
            notes.multiline = true;
            doc.fields.push(notes);
            let mut agree = field("agree", FieldKind::Checkbox, 2, Rect::from_min_size(vec2(LEFT, 312.0), vec2(16.0, 16.0)));
            agree.export = Some("Yes".into());
            doc.fields.push(agree);
            for (i, who) in ["Monthly", "Yearly"].iter().enumerate() {
                let mut radio = field(
                    "plan",
                    FieldKind::Radio,
                    2,
                    Rect::from_min_size(vec2(LEFT + 100.0 * i as f32, 346.0), vec2(16.0, 16.0)),
                );
                radio.export = Some((*who).into());
                doc.fields.push(radio);
            }
            let mut pick = field("country", FieldKind::Combo, 2, at(380.0, 22.0));
            pick.options = ["India", "Norway", "Peru", "Japan"].iter().map(|c| ((*c).into(), (*c).into())).collect();
            doc.fields.push(pick);
            let mut locked = field("ref", FieldKind::Text, 2, at(416.0, 22.0));
            locked.read_only = true;
            locked.value = Some("Q4-2026".into());
            doc.fields.push(locked);
            doc.fields.push(field("signature", FieldKind::Signature, 2, Rect::from_min_size(vec2(LEFT, 600.0), vec2(220.0, 64.0))));
            doc.sigs.push(SigInfo {
                field: "signature".into(),
                status: SigStatus::Unsigned,
                signer: String::new(),
                date: String::new(),
                reason: String::new(),
                location: String::new(),
                page: Some(2),
                rect: Some(Rect::from_min_size(vec2(LEFT, 600.0), vec2(220.0, 64.0))),
                certified: false,
                self_signed: false,
                issuer: String::new(),
                valid_until: String::new(),
                trusted: false,
                details: Vec::new(),
            });
        }
        let glyphs = (0..pages).map(|p| Arc::new(demo_glyphs(p))).collect();
        Self {
            doc,
            undo: Vec::new(),
            redo: Vec::new(),
            generation: 1,
            cache: None,
            ids: Arc::new(vec![DigitalId {
                name: "Ada Lovelace".into(),
                issuer: String::new(),
                self_signed: true,
                valid_until: "Dec 23, 2031".into(),
                problem: None,
            }]),
            scribbles: [None, None],
            sign_done: None,
            glyphs,
            can_annotate: true,
            can_fill: true,
            tiles_draw_annots: false,
        }
    }

    fn touch(&mut self, label: &str) {
        self.undo.push((label.to_string(), self.doc.clone()));
        self.redo.clear();
        self.changed();
    }

    fn changed(&mut self) {
        self.generation += 1;
        self.cache = None;
    }

    fn annot_mut(&mut self, id: AnnotId) -> Option<&mut Annot> {
        self.doc.pages.get_mut(id.page)?.get_mut(id.index)
    }

    /// The form field named `name`, as filled.
    pub fn field(&self, name: &str) -> Option<&Field> {
        self.doc.fields.iter().find(|f| f.name == name)
    }

    /// The annotation `removed` of `page` is gone from another store: its
    /// replies go, and the replies of the ones after it move up.
    pub fn parent_removed(&mut self, page: usize, removed: usize) {
        let Some(list) = self.doc.pages.get_mut(page) else { return };
        if !list.iter().any(|a| a.reply_to.is_some_and(|r| r >= removed)) {
            return;
        }
        list.retain(|a| a.reply_to != Some(removed));
        for (i, a) in list.iter_mut().enumerate() {
            a.id.index = i;
            if let Some(r) = a.reply_to
                && r > removed
            {
                a.reply_to = Some(r - 1);
            }
        }
        self.changed();
    }

    /// Replaces the annotations (a capture's starting state).
    pub fn set_annots(&mut self, annots: Vec<Annot>) {
        for p in &mut self.doc.pages {
            p.clear();
        }
        for mut a in annots {
            let page = a.id.page;
            if let Some(list) = self.doc.pages.get_mut(page) {
                a.id.index = list.len();
                list.push(a);
            }
        }
        self.changed();
    }
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

fn add_label(kind: Kind) -> &'static str {
    match kind {
        Kind::Highlight => "Add highlight",
        Kind::Underline => "Add underline",
        Kind::StrikeOut => "Add strikethrough",
        Kind::Ink | Kind::Square | Kind::Circle => "Add drawing",
        Kind::Note | Kind::Sound => "Add comment",
        Kind::FreeText => "Add text",
        Kind::Stamp | Kind::Other => "Add stamp",
        Kind::Fill(_) => "Add to form",
    }
}

fn bounds_of(a: &Annot) -> Rect {
    if a.kind.is_markup() && !a.quads.is_empty() {
        return a.quads.iter().fold(a.quads[0], |r, q| r.union(*q));
    }
    if a.kind == Kind::Ink && !a.strokes.is_empty() {
        let pts = a.strokes.iter().flatten();
        let (mut lo, mut hi) = (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY));
        for p in pts {
            lo = lo.min(*p);
            hi = hi.max(*p);
        }
        if lo.x <= hi.x {
            return Rect { min: lo, max: hi };
        }
    }
    a.rect
}

impl EditHost for MemoryHost {
    fn generation(&self) -> u64 {
        self.generation
    }

    fn can_annotate(&self) -> bool {
        self.can_annotate
    }

    fn can_fill_forms(&self) -> bool {
        self.can_fill
    }

    fn read_only(&self) -> Option<String> {
        (!self.can_annotate).then(|| "This document can't be changed.".to_string())
    }

    fn tiles_show_annotations(&self) -> bool {
        self.tiles_draw_annots
    }

    fn annots(&mut self) -> Shared<Annot> {
        if let Some(c) = &self.cache {
            return c.clone();
        }
        let all: Vec<Annot> = self.doc.pages.iter().flatten().cloned().collect();
        let out = Arc::new(all);
        self.cache = Some(out.clone());
        out
    }

    fn add(&mut self, mut annot: Annot) {
        let page = annot.id.page;
        if page >= self.doc.pages.len() {
            return;
        }
        let label = add_label(annot.kind);
        self.touch(label);
        annot.rect = bounds_of(&annot);
        if annot.time == 0 {
            annot.time = now();
        }
        let list = &mut self.doc.pages[page];
        annot.id.index = list.len();
        list.push(annot);
    }

    fn reply(&mut self, to: AnnotId, text: &str, author: &str) {
        let Some(parent) = self.doc.pages.get(to.page).and_then(|p| p.get(to.index)).cloned() else { return };
        self.touch("Add reply");
        let mut a = Annot::new(to.page, Kind::Note);
        a.rect = parent.rect;
        a.rgb = parent.rgb;
        a.text = text.to_string();
        a.author = author.to_string();
        a.time = now();
        a.reply_to = Some(to.index);
        let list = &mut self.doc.pages[to.page];
        a.id.index = list.len();
        list.push(a);
    }

    fn edit(&mut self, id: AnnotId, edit: Edit) {
        let Some(a) = self.doc.pages.get(id.page).and_then(|p| p.get(id.index)) else { return };
        let _ = a;
        let label = match &edit {
            Edit::Move(_) => "Move",
            Edit::Resize(_) | Edit::Scale(_) => "Resize",
            Edit::Text(_) => "Edit comment",
            _ => "Change style",
        };
        self.touch(label);
        let Some(a) = self.annot_mut(id) else { return };
        match edit {
            Edit::Color(c) => a.rgb = c,
            Edit::Opacity(o) => a.opacity = o,
            Edit::Width(w) => a.width = w,
            Edit::Text(t) => a.text = t,
            Edit::Move(d) => {
                a.rect = a.rect.translate(d);
                for q in &mut a.quads {
                    *q = q.translate(d);
                }
                for s in &mut a.strokes {
                    for p in s {
                        *p += d;
                    }
                }
            }
            Edit::Resize(r) => {
                let old = a.rect;
                if a.kind == Kind::Ink || !a.strokes.is_empty() {
                    let (sx, sy) = (r.width() / old.width().max(1e-3), r.height() / old.height().max(1e-3));
                    for s in &mut a.strokes {
                        for p in s {
                            *p = r.min + vec2((p.x - old.min.x) * sx, (p.y - old.min.y) * sy);
                        }
                    }
                }
                a.rect = r;
            }
            Edit::Scale(k) => {
                let o = a.rect.min;
                a.rect = Rect { min: o, max: o + (a.rect.max - o) * k };
                a.font_size = (a.font_size * k).clamp(3.0, 2000.0);
                for s in &mut a.strokes {
                    for p in s {
                        *p = o + (*p - o) * k;
                    }
                }
            }
        }
    }

    fn delete(&mut self, id: AnnotId) {
        if self.doc.pages.get(id.page).and_then(|p| p.get(id.index)).is_none() {
            return;
        }
        self.touch("Delete comment");
        let list = &mut self.doc.pages[id.page];
        // Its replies go with it; indexes after it move up.
        let mut gone = vec![id.index];
        loop {
            let more: Vec<usize> = list
                .iter()
                .filter(|a| a.reply_to.is_some_and(|r| gone.contains(&r)) && !gone.contains(&a.id.index))
                .map(|a| a.id.index)
                .collect();
            if more.is_empty() {
                break;
            }
            gone.extend(more);
        }
        let remap = |i: usize| i - gone.iter().filter(|g| **g < i).count();
        let kept: Vec<Annot> = list
            .iter()
            .filter(|a| !gone.contains(&a.id.index))
            .cloned()
            .map(|mut a| {
                a.reply_to = a.reply_to.map(remap);
                a.id.index = remap(a.id.index);
                a
            })
            .collect();
        *list = kept;
    }

    fn undo(&mut self) {
        if let Some((label, before)) = self.undo.pop() {
            self.redo.push((label, std::mem::replace(&mut self.doc, before)));
            self.changed();
        }
    }

    fn redo(&mut self) {
        if let Some((label, after)) = self.redo.pop() {
            self.undo.push((label, std::mem::replace(&mut self.doc, after)));
            self.changed();
        }
    }

    fn undo_label(&self) -> Option<String> {
        self.undo.last().map(|(l, _)| l.clone())
    }

    fn redo_label(&self) -> Option<String> {
        self.redo.last().map(|(l, _)| l.clone())
    }

    fn page_glyphs(&mut self, page: usize) -> Option<Arc<PageGlyphs>> {
        self.glyphs.get(page).cloned()
    }

    fn fields(&mut self) -> Shared<Field> {
        Arc::new(self.doc.fields.clone())
    }

    fn set_field(&mut self, name: &str, value: FieldValue) {
        self.touch("Fill in");
        for f in self.doc.fields.iter_mut().filter(|f| f.name == name) {
            match (&value, f.kind) {
                (FieldValue::Text(t), _) => f.value = Some(t.clone()),
                (FieldValue::On(on), FieldKind::Checkbox) => f.on = *on,
                (FieldValue::Choice(c), FieldKind::Radio) => f.on = f.export.as_deref() == Some(c),
                (FieldValue::Choice(c), _) => f.value = Some(c.clone()),
                _ => {}
            }
        }
    }

    fn reset_form(&mut self) {
        self.touch("Clear form");
        for f in &mut self.doc.fields {
            if !f.read_only {
                f.value = None;
                f.on = false;
            }
        }
    }

    fn detect_fields(&mut self) -> usize {
        0
    }

    fn signatures(&mut self) -> Shared<SigInfo> {
        Arc::new(self.doc.sigs.clone())
    }

    fn digital_ids(&mut self) -> Shared<DigitalId> {
        self.ids.clone()
    }

    fn sign(&mut self, req: &SignRequest) -> Result<(), String> {
        let id = self.ids.get(req.id).cloned().ok_or("Choose a digital ID first.")?;
        if let Some(problem) = &id.problem {
            return Err(problem.clone());
        }
        if req.password.is_empty() {
            return Err("The password is incorrect.".into());
        }
        self.touch("Sign");
        let info = |field: String| SigInfo {
            field,
            status: SigStatus::Unknown,
            signer: id.name.clone(),
            date: "Dec 23, 2026".into(),
            reason: req.reason.clone(),
            location: req.location.clone(),
            page: Some(req.page),
            rect: Some(req.rect),
            certified: false,
            self_signed: id.self_signed,
            issuer: id.issuer.clone(),
            valid_until: id.valid_until.clone(),
            trusted: false,
            details: vec!["The document has not changed since it was signed.".into()],
        };
        let name = match &req.field {
            Some(f) => {
                if let Some(s) = self.doc.sigs.iter_mut().find(|s| &s.field == f) {
                    *s = info(f.clone());
                }
                if let Some(fl) = self.doc.fields.iter_mut().find(|x| &x.name == f) {
                    fl.signed = true;
                }
                f.clone()
            }
            None => {
                let name = format!("Signature{}", self.doc.sigs.len() + 1);
                self.doc.sigs.push(info(name.clone()));
                self.doc.fields.push(Field {
                    name: name.clone(),
                    kind: FieldKind::Signature,
                    page: req.page,
                    rect: req.rect,
                    value: None,
                    on: false,
                    export: None,
                    options: Vec::new(),
                    read_only: true,
                    multiline: false,
                    password: false,
                    max_length: None,
                    signed: true,
                });
                name
            }
        };
        let _ = name;
        // The signature's look on the page, until the engine draws its own.
        let mut stamp = Annot::new(req.page, Kind::Stamp);
        stamp.rect = req.rect;
        stamp.rgb = 0x1F3A7A;
        stamp.text = format!("Digitally signed by {}\nDate: Dec 23, 2026", id.name);
        stamp.author = id.name;
        stamp.locked = true;
        stamp.time = now();
        if let Some(list) = self.doc.pages.get_mut(req.page) {
            stamp.id.index = list.len();
            list.push(stamp);
        }
        self.sign_done = Some(Ok(()));
        Ok(())
    }

    fn sign_result(&mut self) -> Option<Result<(), String>> {
        self.sign_done.take()
    }

    fn create_id(&mut self, name: &str, _email: &str, _organisation: &str, password: &str) -> Result<(), String> {
        if password.chars().count() < 8 {
            return Err("The password needs at least 8 characters.".into());
        }
        let mut ids = (*self.ids).clone();
        ids.push(DigitalId {
            name: name.into(),
            issuer: String::new(),
            self_signed: true,
            valid_until: "Dec 23, 2031".into(),
            problem: None,
        });
        self.ids = Arc::new(ids);
        Ok(())
    }

    fn remove_id(&mut self, index: usize) {
        let mut ids = (*self.ids).clone();
        if index < ids.len() {
            ids.remove(index);
            self.ids = Arc::new(ids);
        }
    }

    fn set_trusted(&mut self, field: &str, trusted: bool) {
        for s in self.doc.sigs.iter_mut().filter(|s| s.field == field) {
            s.trusted = trusted;
            s.status = if trusted { SigStatus::Valid } else { SigStatus::Unknown };
        }
    }

    fn scribble(&self, initials: bool) -> Option<Scribble> {
        self.scribbles[initials as usize].clone()
    }

    fn set_scribble(&mut self, initials: bool, scribble: Option<Scribble>) {
        self.scribbles[initials as usize] = scribble;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deleting_a_comment_takes_its_replies_and_keeps_the_rest_in_line() {
        let mut h = MemoryHost::demo(1);
        let mut a = Annot::new(0, Kind::Note);
        a.rect = Rect { min: vec2(10.0, 10.0), max: vec2(10.0, 10.0) };
        h.add(a.clone());
        h.add(a.clone());
        h.reply(AnnotId { page: 0, index: 0 }, "hello", "Ada");
        h.add(a);
        h.reply(AnnotId { page: 0, index: 3 }, "again", "Ada");
        assert_eq!(h.annots().len(), 5);
        h.delete(AnnotId { page: 0, index: 0 });
        let left = h.annots();
        assert_eq!(left.len(), 3, "the comment and its reply went");
        assert_eq!(left[2].reply_to, Some(1), "the other reply follows its parent");
        h.undo();
        assert_eq!(h.annots().len(), 5);
        h.redo();
        assert_eq!(h.annots().len(), 3);
    }

    #[test]
    fn the_demo_text_has_lines_to_mark() {
        let g = demo_glyphs(0);
        assert!(g.line_starts.len() > 20);
        let n = g.nearest(vec2(LEFT + 20.0, TOP + 4.0)).expect("a glyph");
        let rects = g.rects(n, n + 200);
        assert!(rects.len() >= 2, "a range over lines gives a rectangle per line");
    }

    #[test]
    fn signing_a_field_marks_it() {
        let mut h = MemoryHost::demo(3);
        let r = SignRequest {
            id: 0,
            password: "pw".into(),
            reason: String::new(),
            location: String::new(),
            look: Look::NameOnly,
            field: Some("signature".into()),
            page: 2,
            rect: Rect::from_min_size(vec2(72.0, 600.0), vec2(220.0, 64.0)),
        };
        h.sign(&r).expect("signs");
        assert_eq!(h.signatures()[0].status, SigStatus::Unknown);
        assert!(h.field("signature").is_some_and(|f| f.signed));
    }
}
