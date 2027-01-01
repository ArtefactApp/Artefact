//! The tools' [`EditHost`] over the app's [`Backend`]. It reads the
//! document's annotations, form fields, signatures and text from the backend
//! once a frame (`sync`), keeps what the user does in an outbox, and sends it
//! (`flush`). Nothing here blocks: the lists are the last ones the backend
//! delivered, and an edit shows when the backend's generation moves.
//!
//! Replies, Fill & Sign marks and digital signatures are the backend's
//! (`reply`, `fill_sign`, `sign`). Only what lives on the device stays here:
//! the saved signature and initials, the digital IDs and which signers are
//! trusted. (Digital IDs are in memory: there is no call yet to create or
//! import a .p12, so signing passes a placeholder path for the ID's file.)

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use rust_glass::prelude::*;

use super::host::EditHost;
use super::model::*;
use crate::backend::{
    self, AnnotEdit, AnnotKind, AnnotRef, Annotation, Backend, DocInfo, Fetch, FieldKind as BFieldKind,
    FillSign, FillSignKind, FormField, MarkupKind as BMarkup, NewAnnotation, PtRect, Signature, Ticket,
};
use crate::mock::DocId;

/// What the user did, until `flush` sends it.
enum Cmd {
    Add(NewAnnotation),
    Edit(AnnotRef, AnnotEdit),
    Delete(AnnotRef),
    Reply(AnnotRef, String),
    Fill(FillSign),
    Fields(Vec<(String, backend::FieldValue)>),
    Sign(backend::SignRequest),
    Undo,
    Redo,
    Erase(String),
    Sound(AnnotId, PathBuf),
    Trust(String),
}

/// See the module.
pub struct BackendHost {
    doc: DocId,
    info: Option<Arc<DocInfo>>,
    raw: Option<Arc<Vec<Annotation>>>,
    annots: Shared<Annot>,
    rev: u64,
    fields: Shared<Field>,
    raw_fields: Option<Arc<Vec<FormField>>>,
    sigs: Shared<SigInfo>,
    raw_sigs: Option<Arc<Vec<Signature>>>,
    glyphs: HashMap<usize, Arc<PageGlyphs>>,
    wanted_text: HashSet<usize>,
    outbox: Vec<Cmd>,
    tickets: Vec<Ticket>,
    sign_ticket: Option<Ticket>,
    sign_result: Option<Result<(), String>>,
    erase_tickets: Vec<Ticket>,
    sounds: HashMap<(usize, usize), Option<Result<PathBuf, String>>>,
    sound_tickets: Vec<(Ticket, (usize, usize), PathBuf)>,
    trust_tickets: Vec<Ticket>,
    /// The kept certificates have been given to the engine for this document.
    trust_sent: bool,
    erased: Vec<bool>,
    messages: Vec<String>,
    author: String,
    // What lives on the device.
    ids: Shared<DigitalId>,
    id_files: Vec<PathBuf>,
    data_dir: Option<PathBuf>,
    trusted: HashSet<String>,
    scribbles: [Option<Scribble>; 2],
    png_seq: u32,
}

impl BackendHost {
    fn push_id(&mut self, file: PathBuf, info: &crate::host::ids::Info) {
        let mut ids = (*self.ids).clone();
        let until = info.valid_to;
        ids.push(DigitalId {
            name: info.name.clone(),
            issuer: info.issuer.clone(),
            self_signed: info.self_signed,
            valid_until: format!("{}", 1970 + until / 31_556_952),
            problem: info.problem.clone(),
        });
        self.ids = Arc::new(ids);
        self.id_files.push(file);
    }

    pub fn new(doc: DocId) -> Self {
        Self {
            doc,
            info: None,
            raw: None,
            annots: Arc::new(Vec::new()),
            rev: 0,
            fields: Arc::new(Vec::new()),
            raw_fields: None,
            sigs: Arc::new(Vec::new()),
            raw_sigs: None,
            glyphs: HashMap::new(),
            wanted_text: HashSet::new(),
            outbox: Vec::new(),
            tickets: Vec::new(),
            sign_ticket: None,
            sign_result: None,
            erase_tickets: Vec::new(),
            sounds: HashMap::new(),
            sound_tickets: Vec::new(),
            trust_tickets: Vec::new(),
            trust_sent: false,
            erased: Vec::new(),
            messages: Vec::new(),
            author: String::new(),
            ids: Arc::new(Vec::new()),
            id_files: Vec::new(),
            data_dir: None,
            trusted: HashSet::new(),
            scribbles: [None, None],
            png_seq: 0,
        }
    }

    pub fn doc(&self) -> DocId {
        self.doc
    }

    /// Writes `s` as a PNG with a transparent background in the colour of
    /// the ink, for the backend to place; returns its path.
    fn png_of(&mut self, s: &Scribble, rgb: Rgb) -> Option<PathBuf> {
        let h = 160u32;
        let w = ((s.aspect * h as f32).ceil() as u32 + 24).clamp(24, 2400);
        let (px, py) = (12.0, 12.0);
        let k = (h as f32 - 24.0).max(1.0);
        let mut coverage = vec![0u8; (w * h) as usize];
        for stroke in s.strokes.iter().filter(|st| st.len() >= 2) {
            let mut d = String::new();
            for (i, p) in stroke.iter().enumerate() {
                use std::fmt::Write as _;
                let _ =
                    write!(d, "{}{:.2} {:.2} ", if i == 0 { "M" } else { "L" }, px + p.x * k, py + p.y * k);
            }
            let mut buf = vec![0u8; coverage.len()];
            zeno::Mask::new(d.as_str())
                .size(w, h)
                .style(zeno::Stroke::new(6.0).cap(zeno::Cap::Round).join(zeno::Join::Round))
                .render_into(&mut buf, None);
            for (c, b) in coverage.iter_mut().zip(&buf) {
                *c = (*c).max(*b);
            }
        }
        let (r, g, b) = ((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8);
        let rgba: Vec<u8> = coverage.iter().flat_map(|a| [r, g, b, *a]).collect();
        self.png_seq += 1;
        let path =
            std::env::temp_dir().join(format!("artefact-sign-{}-{}.png", std::process::id(), self.png_seq));
        image::save_buffer(&path, &rgba, w, h, image::ColorType::Rgba8).ok()?;
        Some(path)
    }

    /// Where the certificates of trusted signers are kept.
    fn trust_dir(&self) -> Option<PathBuf> {
        self.data_dir.as_ref().map(|d| d.join("trusted"))
    }

    fn scribble_file(&self) -> Option<PathBuf> {
        self.data_dir.as_ref().map(|d| d.join("annotate").join("signatures.json"))
    }

    /// The saved signature and initials, from the app's files.
    fn load_scribbles(&mut self) {
        let Some(text) = self.scribble_file().and_then(|p| std::fs::read_to_string(p).ok()) else { return };
        let Ok(list) = serde_json::from_str::<[Option<(f32, Vec<Vec<[f32; 2]>>)>; 2]>(&text) else { return };
        self.scribbles = list.map(|s| {
            s.map(|(aspect, strokes)| Scribble {
                aspect,
                strokes: strokes.iter().map(|st| st.iter().map(|p| vec2(p[0], p[1])).collect()).collect(),
            })
        });
    }

    fn save_scribbles(&self) {
        let Some(path) = self.scribble_file() else { return };
        let list: Vec<Option<(f32, Vec<Vec<[f32; 2]>>)>> = self
            .scribbles
            .iter()
            .map(|s| {
                s.as_ref().map(|s| {
                    (s.aspect, s.strokes.iter().map(|st| st.iter().map(|p| [p.x, p.y]).collect()).collect())
                })
            })
            .collect();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(json) = serde_json::to_string(&list) {
            let _ = std::fs::write(path, json);
        }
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
        while let Some(t) = self.erase_tickets.first().copied() {
            let Some(r) = be.take_done(t) else { break };
            self.erase_tickets.remove(0);
            match r {
                Ok(out) => self.erased.push(took_ink(&out)),
                Err(e) => {
                    self.messages.push(e.to_string());
                    self.erased.push(false);
                }
            }
        }
        let mut i = 0;
        while i < self.sound_tickets.len() {
            let (t, at, _) = self.sound_tickets[i];
            match be.take_done(t) {
                None => i += 1,
                Some(r) => {
                    let (_, _, path) = self.sound_tickets.remove(i);
                    let ok = r.is_ok() && path.is_file();
                    self.sounds.insert(
                        at,
                        Some(if ok { Ok(path) } else { Err("This recording can\u{2019}t be played.".into()) }),
                    );
                }
            }
        }
        let mut i = 0;
        while i < self.trust_tickets.len() {
            match be.take_done(self.trust_tickets[i]) {
                None => i += 1,
                Some(r) => {
                    self.trust_tickets.remove(i);
                    match r {
                        Ok(out) => {
                            if let Some(fields) = trusted_fields(&out) {
                                self.trusted = fields;
                                self.sigs = Arc::new(Vec::new());
                            }
                        }
                        Err(e) => self.messages.push(e.to_string()),
                    }
                }
            }
        }
        if let Some(t) = self.sign_ticket
            && let Some(r) = be.take_done(t)
        {
            self.sign_ticket = None;
            self.sign_result = Some(match r {
                Ok(_) => Ok(()),
                Err(e) => {
                    let m = e.to_string();
                    Err(if m.to_lowercase().contains("password is incorrect") {
                        "The password is incorrect.".to_string()
                    } else {
                        m
                    })
                }
            });
        }
    }
}

/// The signature fields `artefact_trust` says are signed by a trusted signer.
fn trusted_fields(answer: &str) -> Option<HashSet<String>> {
    let v: serde_json::Value = serde_json::from_str(answer).ok()?;
    let list = v.get("fields")?.as_array()?;
    Some(list.iter().filter_map(|f| f.as_str().map(str::to_string)).collect())
}

/// Whether `comment_erase` said it rubbed something out (it answers
/// `{"erased":0}` when the path missed).
fn took_ink(answer: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(answer)
        .ok()
        .is_none_or(|v| v.get("erased").and_then(serde_json::Value::as_u64) != Some(0))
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
    let (h, mi, sec) =
        (d.get(4).copied().unwrap_or(0), d.get(5).copied().unwrap_or(0), d.get(6).copied().unwrap_or(0));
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

/// The kind of mark a Stamp the backend made for Fill & Sign is.
fn fill_kind(subtype: &str) -> Option<FillKind> {
    Some(match subtype.strip_prefix("FillSign:")?.to_ascii_lowercase().as_str() {
        "text" => FillKind::Text,
        "cross" => FillKind::Cross,
        "check" => FillKind::Check,
        "dot" => FillKind::Dot,
        "line" => FillKind::Line,
        "signature" => FillKind::Signature,
        "initials" => FillKind::Initials,
        _ => FillKind::Text,
    })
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
        AnnotKind::Stamp => fill_kind(&a.subtype).map_or(Kind::Stamp, Kind::Fill),
        AnnotKind::Sound => Kind::Sound,
        AnnotKind::Other => Kind::Other,
    };
    let rect = pt(a.rect);
    let mut out = Annot::new(a.at.page as usize, kind);
    out.id.index = a.at.index as usize;
    out.rgb = a.color.unwrap_or(if kind.is_fill() { 0x000000 } else { 0xFFD100 });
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

/// A signature as the tools show it; the engine's own entry is read for the
/// certificate and the details.
fn convert_sig(s: &Signature, trusted: &HashSet<String>) -> SigInfo {
    let mut status = match s.status.as_str() {
        "valid" => SigStatus::Valid,
        "invalid" => SigStatus::Invalid,
        "unknown" => SigStatus::Unknown,
        _ => {
            if s.signed {
                SigStatus::Unknown
            } else {
                SigStatus::Unsigned
            }
        }
    };
    if !s.signed {
        status = SigStatus::Unsigned;
    }
    let json: serde_json::Value = serde_json::from_str(&s.json).unwrap_or(serde_json::Value::Null);
    let cert = json.get("certificate");
    let text = |v: Option<&serde_json::Value>, k: &str| {
        v.and_then(|c| c.get(k)).and_then(|x| x.as_str()).unwrap_or("").to_string()
    };
    let issuer = text(cert, "issuer");
    let self_signed = cert.and_then(|c| c.get("self_signed")).and_then(|x| x.as_bool()).unwrap_or(false);
    let details: Vec<String> = json
        .get("details")
        .and_then(|d| d.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
        .unwrap_or_default();
    let is_trusted = trusted.contains(&s.field);
    if is_trusted && status == SigStatus::Unknown {
        status = SigStatus::Valid;
    }
    SigInfo {
        field: s.field.clone(),
        status,
        signer: s.signer.clone().unwrap_or_default(),
        date: s.date.clone().unwrap_or_default(),
        reason: s.reason.clone().unwrap_or_default(),
        location: s.location.clone().unwrap_or_default(),
        page: s.page.map(|p| p as usize),
        rect: s.rect.map(pt),
        certified: s.certify.is_some(),
        self_signed: self_signed || issuer.is_empty(),
        issuer,
        valid_until: text(cert, "valid_to"),
        trusted: is_trusted,
        details,
    }
}

/// The points of a rounded box 4r by 2r with corner radius 0.6r around
/// `c`, a point every 15 degrees on the corners, closed: how Fill & Sign
/// makes a box (an ink stroke).
fn rounded_box(c: Vec2, r: f32) -> Vec<[f32; 2]> {
    let (hw, hh, k) = (2.0 * r, r, 0.6 * r);
    let corners = [
        (vec2(c.x + hw - k, c.y - hh + k), -90.0f32),
        (vec2(c.x + hw - k, c.y + hh - k), 0.0),
        (vec2(c.x - hw + k, c.y + hh - k), 90.0),
        (vec2(c.x - hw + k, c.y - hh + k), 180.0),
    ];
    let mut out = Vec::new();
    for (centre, from) in corners {
        for i in 0..=6 {
            let a = (from + 15.0 * i as f32).to_radians();
            out.push([centre.x + a.cos() * k, centre.y + a.sin() * k]);
        }
    }
    out.push(out[0]);
    out
}

impl EditHost for BackendHost {
    fn sync(&mut self, be: &mut dyn Backend) {
        self.done(be);
        let doc = self.doc;
        if let Fetch::Ready(info) = be.info(doc) {
            if self.info.as_ref().is_none_or(|i| i.generation != info.generation) {
                self.bump();
            }
            self.info = Some(info);
        }
        if let Fetch::Ready(list) = be.annotations(doc)
            && self.raw.as_ref().is_none_or(|r| !Arc::ptr_eq(r, &list))
        {
            let mut all: Vec<Annot> = list.iter().map(convert).collect();
            all.sort_by_key(|a| (a.id.page, a.id.index));
            self.annots = Arc::new(all);
            self.raw = Some(list);
            self.bump();
        }
        if let Fetch::Ready(list) = be.signatures(doc)
            && self.raw_sigs.as_ref().is_none_or(|r| !Arc::ptr_eq(r, &list))
        {
            self.raw_sigs = Some(list);
            self.sigs = Arc::new(Vec::new());
        }
        if let Some(list) = &self.raw_sigs
            && self.sigs.len() != list.len()
        {
            self.sigs = Arc::new(list.iter().map(|s| convert_sig(s, &self.trusted)).collect());
            self.raw_fields = None;
        }
        if let Fetch::Ready(list) = be.form_fields(doc)
            && self.raw_fields.as_ref().is_none_or(|r| !Arc::ptr_eq(r, &list))
        {
            let signed: HashSet<&str> = self
                .sigs
                .iter()
                .filter(|s| s.status != SigStatus::Unsigned)
                .map(|s| s.field.as_str())
                .collect();
            let mut fields: Vec<Field> = list.iter().map(convert_field).collect();
            for f in &mut fields {
                f.signed = signed.contains(f.name.as_str());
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
                let glyphs: Vec<Glyph> =
                    t.glyphs.iter().map(|g| Glyph { ch: g.ch, rect: pt(g.rect) }).collect();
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
            match cmd {
                Cmd::Sign(r) => self.sign_ticket = Some(be.sign(doc, r)),
                Cmd::Erase(args) => self.erase_tickets.push(be.tool(doc, "comment_erase", &args)),
                Cmd::Sound(at, path) => {
                    let args = serde_json::json!({
                        "page": at.page, "index": at.index, "path": path.to_string_lossy(),
                    });
                    let t = be.tool(doc, "artefact_sound", &args.to_string());
                    self.sound_tickets.push((t, (at.page, at.index), path));
                }
                Cmd::Trust(args) => self.trust_tickets.push(be.tool(doc, "artefact_trust", &args)),
                other => {
                    let t = match other {
                        Cmd::Add(n) => be.add_annotation(doc, n),
                        Cmd::Edit(at, e) => be.edit_annotation(doc, at, e),
                        Cmd::Delete(at) => be.delete_annotation(doc, at),
                        Cmd::Reply(to, text) => be.reply(doc, to, &text),
                        Cmd::Fill(m) => be.fill_sign(doc, m),
                        Cmd::Fields(v) => be.set_fields(doc, v),
                        Cmd::Undo => be.undo(doc),
                        Cmd::Redo => be.redo(doc),
                        Cmd::Sign(_) | Cmd::Erase(_) | Cmd::Sound(..) | Cmd::Trust(_) => continue,
                    };
                    self.tickets.push(t);
                }
            }
        }
        self.done(be);
    }

    fn take_messages(&mut self) -> Vec<String> {
        std::mem::take(&mut self.messages)
    }

    fn generation(&self) -> u64 {
        self.info.as_ref().map_or(0, |i| i.generation) + self.rev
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

    fn tiles_will_show(&self, _kind: Kind) -> bool {
        true
    }

    fn set_author(&mut self, name: &str) {
        self.author = name.to_string();
    }

    fn annots(&mut self) -> Shared<Annot> {
        self.annots.clone()
    }

    fn add_sound(&mut self, page: usize, at: Vec2, path: &std::path::Path) -> bool {
        self.outbox.push(Cmd::Add(NewAnnotation::Sound {
            page: page as u32,
            at: [at.x - 10.0, at.y - 10.0],
            path: path.to_string_lossy().into_owned(),
        }));
        true
    }

    fn add(&mut self, annot: Annot) {
        let page = annot.id.page as u32;
        match annot.kind {
            Kind::Highlight | Kind::Underline | Kind::StrikeOut => {
                let kind = match annot.kind {
                    Kind::Highlight => BMarkup::Highlight,
                    Kind::Underline => BMarkup::Underline,
                    _ => BMarkup::Strikeout,
                };
                self.outbox.push(Cmd::Add(NewAnnotation::Markup {
                    page,
                    kind,
                    rects: annot.quads.iter().map(|q| ptr(*q)).collect(),
                    color: annot.rgb,
                    opacity: annot.opacity,
                    contents: annot.text.clone(),
                }));
            }
            // The engine puts the icon's corner at the point: the bubble is
            // drawn on its centre.
            Kind::Note => self.outbox.push(Cmd::Add(NewAnnotation::Note {
                page,
                at: [annot.rect.min.x - 10.0, annot.rect.min.y - 10.0],
                contents: annot.text.clone(),
                color: annot.rgb,
            })),
            Kind::FreeText => self.outbox.push(Cmd::Add(NewAnnotation::TextBox {
                page,
                rect: ptr(annot.rect),
                contents: annot.text.clone(),
                color: annot.rgb,
                font_size: annot.font_size,
            })),
            Kind::Ink => self.outbox.push(Cmd::Add(NewAnnotation::Ink {
                page,
                strokes: annot.strokes.iter().map(|s| s.iter().map(|p| [p.x, p.y]).collect()).collect(),
                color: annot.rgb,
                opacity: annot.opacity,
                width: annot.width,
            })),
            Kind::Fill(FillKind::Box) => self.outbox.push(Cmd::Add(NewAnnotation::Ink {
                page,
                strokes: vec![rounded_box(annot.rect.center(), annot.font_size.max(3.0))],
                color: annot.rgb,
                opacity: 1.0,
                width: 1.5,
            })),
            Kind::Fill(f) => {
                let c = annot.rect.center();
                let mut mark = FillSign {
                    page,
                    kind: FillSignKind::Text,
                    at: [c.x, c.y],
                    text: None,
                    image: None,
                    font_size: Some(annot.font_size),
                };
                match f {
                    FillKind::Text => {
                        mark.kind = FillSignKind::Text;
                        mark.at = [annot.rect.min.x, annot.rect.min.y];
                        mark.text = Some(annot.text.clone());
                    }
                    FillKind::Cross => mark.kind = FillSignKind::Cross,
                    FillKind::Check => mark.kind = FillSignKind::Check,
                    FillKind::Dot => mark.kind = FillSignKind::Dot,
                    FillKind::Line => mark.kind = FillSignKind::Line,
                    FillKind::Signature | FillKind::Initials => {
                        mark.kind = if f == FillKind::Signature {
                            FillSignKind::Signature
                        } else {
                            FillSignKind::Initials
                        };
                        // The strokes of the mark, as a picture.
                        let r = annot.rect;
                        let h = r.height().max(1.0);
                        let s = Scribble {
                            strokes: annot
                                .strokes
                                .iter()
                                .map(|st| st.iter().map(|p| (*p - r.min) / h).collect())
                                .collect(),
                            aspect: r.width() / h,
                        };
                        mark.image = self.png_of(&s, annot.rgb);
                    }
                    FillKind::Box => {}
                }
                self.outbox.push(Cmd::Fill(mark));
            }
            Kind::Square | Kind::Circle | Kind::Stamp | Kind::Sound | Kind::Other => return,
        }
        self.bump();
    }

    fn reply(&mut self, to: AnnotId, text: &str, author: &str) {
        if !author.is_empty() {
            self.author = author.to_string();
        }
        self.outbox
            .push(Cmd::Reply(AnnotRef { page: to.page as u32, index: to.index as u32 }, text.to_string()));
        self.bump();
    }

    fn edit(&mut self, id: AnnotId, edit: Edit) {
        let at = AnnotRef { page: id.page as u32, index: id.index as u32 };
        let rect = self.annots.iter().find(|a| a.id == id).map(|a| a.rect);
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
        self.bump();
    }

    fn delete(&mut self, id: AnnotId) {
        self.outbox.push(Cmd::Delete(AnnotRef { page: id.page as u32, index: id.index as u32 }));
        self.bump();
    }

    fn undo(&mut self) {
        self.outbox.push(Cmd::Undo);
        self.bump();
    }

    fn redo(&mut self) {
        self.outbox.push(Cmd::Redo);
        self.bump();
    }

    fn undo_label(&self) -> Option<String> {
        self.info.as_ref().and_then(|i| i.undo.clone())
    }

    fn redo_label(&self) -> Option<String> {
        self.info.as_ref().and_then(|i| i.redo.clone())
    }

    fn page_glyphs(&mut self, page: usize) -> Option<Arc<PageGlyphs>> {
        self.wanted_text.insert(page);
        self.glyphs.get(&page).cloned()
    }

    fn erase_ink(&mut self, page: usize, path: &[Vec2], radius: f32) -> bool {
        // Only when there is ink near the path at all.
        let mut bounds = Rect { min: Vec2::splat(f32::INFINITY), max: Vec2::splat(f32::NEG_INFINITY) };
        for p in path {
            bounds.min = bounds.min.min(*p);
            bounds.max = bounds.max.max(*p);
        }
        let bounds = bounds.expand(radius);
        let any = self.annots.iter().any(|a| {
            a.kind == Kind::Ink && !a.locked && a.id.page == page && a.rect.intersect(bounds).is_positive()
        });
        if !any {
            return false;
        }
        let args = serde_json::json!({
            "page": page + 1,
            "path": path.iter().map(|p| [p.x, p.y]).collect::<Vec<_>>(),
            "radius": radius,
        });
        self.outbox.push(Cmd::Erase(args.to_string()));
        self.bump();
        true
    }
    fn take_erased(&mut self) -> Vec<bool> {
        std::mem::take(&mut self.erased)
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
        self.bump();
    }

    fn sound_file(&mut self, id: AnnotId) -> Option<Result<PathBuf, String>> {
        match self.sounds.get(&(id.page, id.index)) {
            Some(r) => r.clone(),
            None => {
                // Must live under `crate::voice::dir()` (`files/voice` on Android),
                // because `VoiceBridge.playOpen` rejects paths outside that folder.
                let dir = crate::voice::dir();
                let _ = std::fs::create_dir_all(&dir);
                let path =
                    dir.join(format!("artefact-sound-{}-{}-{}.wav", std::process::id(), id.page, id.index));
                let _ = std::fs::remove_file(&path);
                self.sounds.insert((id.page, id.index), None);
                self.outbox.push(Cmd::Sound(id, path));
                None
            }
        }
    }

    fn signatures_settled(&mut self) -> bool {
        if self.raw_sigs.is_none() {
            return false;
        }
        // The signers trusted before are taken in first, so a signed document
        // is not announced as unverified.
        if !self.trust_sent && self.sigs.iter().any(|s| s.status != SigStatus::Unsigned) {
            self.trust_sent = true;
            if let Some(dir) = self.trust_dir()
                && std::fs::read_dir(&dir).is_ok_and(|mut d| d.next().is_some())
            {
                self.outbox
                    .push(Cmd::Trust(serde_json::json!({ "dir": dir.to_string_lossy() }).to_string()));
                return false;
            }
        }
        self.trust_tickets.is_empty() && !self.outbox.iter().any(|c| matches!(c, Cmd::Trust(_)))
    }

    fn signatures(&mut self) -> Shared<SigInfo> {
        self.sigs.clone()
    }

    fn digital_ids(&mut self) -> Shared<DigitalId> {
        self.ids.clone()
    }

    fn sign(&mut self, request: &SignRequest) -> Result<(), String> {
        let id = self.ids.get(request.id).cloned().ok_or("Choose a digital ID first.")?;
        if let Some(problem) = &id.problem {
            return Err(problem.clone());
        }
        let file = self.id_files.get(request.id).cloned().unwrap_or_default();
        let look = match request.look {
            Look::NameOnly => backend::SignLook::Name,
            Look::Typed => backend::SignLook::Text(id.name.clone()),
            Look::Drawn => match self.scribbles[0].clone().and_then(|s| self.png_of(&s, 0x000000)) {
                Some(p) => backend::SignLook::Image(p),
                None => backend::SignLook::Name,
            },
        };
        let blank = |s: &String| (!s.trim().is_empty()).then(|| s.trim().to_string());
        self.sign_result = None;
        self.outbox.push(Cmd::Sign(backend::SignRequest {
            id: file,
            password: request.password.clone(),
            reason: blank(&request.reason),
            location: blank(&request.location),
            field: request.field.clone(),
            page: request.field.is_none().then_some(request.page as u32),
            rect: request.field.is_none().then(|| ptr(request.rect)),
            look,
        }));
        self.bump();
        Ok(())
    }

    fn sign_result(&mut self) -> Option<Result<(), String>> {
        self.sign_result.take()
    }

    fn create_id(
        &mut self,
        name: &str,
        _email: &str,
        _organisation: &str,
        password: &str,
    ) -> Result<(), String> {
        if password.chars().count() < 8 {
            return Err("The password needs at least 8 characters.".into());
        }
        if let Some(d) = self.data_dir.clone() {
            match crate::host::ids::create(&d, name, _email, _organisation, password) {
                Ok((to, info)) => {
                    self.push_id(to, &info);
                    return Ok(());
                }
                Err(e) if cfg!(feature = "engine") => return Err(e),
                Err(_) => {}
            }
        }
        let mut ids = (*self.ids).clone();
        ids.push(DigitalId {
            name: name.into(),
            issuer: String::new(),
            self_signed: true,
            valid_until: "5 years".into(),
            problem: None,
        });
        self.ids = Arc::new(ids);
        self.id_files.push(std::env::temp_dir().join(format!("artefact-id-{}.p12", name.replace(' ', "-"))));
        Ok(())
    }

    fn set_data_dir(&mut self, dir: Option<PathBuf>) {
        if self.data_dir.is_some() || dir.is_none() {
            return;
        }
        self.data_dir = dir;
        self.load_scribbles();
        // The IDs kept from before: named by their file (the password opens them when signing).
        let Some(d) = self.data_dir.clone() else { return };
        let mut ids = (*self.ids).clone();
        for p in crate::host::ids::list(&d) {
            if self.id_files.contains(&p) {
                continue;
            }
            let name = p.file_stem().map(|s| s.to_string_lossy().replace('-', " ")).unwrap_or_default();
            ids.push(DigitalId { name, issuer: String::new(), self_signed: false, valid_until: "unknown".into(), problem: None });
            self.id_files.push(p);
        }
        self.ids = Arc::new(ids);
    }

    fn add_id_file(&mut self, path: &std::path::Path, password: &str) -> Result<(), String> {
        let Some(d) = self.data_dir.clone() else { return Err("The app's folder isn't known.".into()) };
        let (to, info) = crate::host::ids::import(&d, path, password)?;
        self.push_id(to, &info);
        Ok(())
    }

    fn remove_id(&mut self, index: usize) {
        if let (Some(d), Some(p)) = (&self.data_dir, self.id_files.get(index)) {
            crate::host::ids::remove(d, p);
        }
        let mut ids = (*self.ids).clone();
        if index < ids.len() {
            ids.remove(index);
            self.id_files.remove(index);
            self.ids = Arc::new(ids);
        }
    }

    fn set_trusted(&mut self, field: &str, trusted: bool) {
        if let Some(dir) = self.trust_dir() {
            self.outbox.push(Cmd::Trust(
                serde_json::json!({ "dir": dir.to_string_lossy(), "field": field, "remove": !trusted }).to_string(),
            ));
        }
        if trusted {
            self.trusted.insert(field.to_string());
        } else {
            self.trusted.remove(field);
        }
        self.sigs = Arc::new(Vec::new());
    }

    fn scribble(&self, initials: bool) -> Option<Scribble> {
        self.scribbles[initials as usize].clone()
    }

    fn set_scribble(&mut self, initials: bool, scribble: Option<Scribble>) {
        self.scribbles[initials as usize] = scribble;
        self.save_scribbles();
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

    #[test]
    fn a_box_is_a_closed_rounded_outline() {
        let p = rounded_box(vec2(100.0, 100.0), 12.0);
        assert_eq!(p.first(), p.last());
        let (min_x, max_x) = p.iter().fold((f32::MAX, f32::MIN), |(a, b), q| (a.min(q[0]), b.max(q[0])));
        assert!((max_x - min_x - 48.0).abs() < 0.5, "4r wide: {}", max_x - min_x);
    }

    #[test]
    fn fill_stamps_are_known() {
        assert_eq!(fill_kind("FillSign:Check"), Some(FillKind::Check));
        assert_eq!(fill_kind("Stamp"), None);
    }
}
