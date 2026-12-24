//! The viewer's information sheets, each opened from More: Document info
//! (kind, size, page size, who made it, yes/no facts), Attachments (the
//! files inside a PDF) and Export highlights (the marked words as a text or
//! Markdown file). Each has a back arrow in its header that returns to More.

use std::sync::Arc;

use rust_glass::prelude::*;
use rust_glass::widgets::press::flat_press;

use crate::backend::{AnnotKind, DocInfo, Fetch, Ticket};
use crate::host::{self, Hand};
use crate::mock::{Data, DocId};

/// Which sheet shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    Info,
    Attachments,
    Highlights,
}

impl Which {
    fn id(self) -> Id {
        match self {
            Which::Info => Id::new("viewer sheet info"),
            Which::Attachments => Id::new("viewer sheet attachments"),
            Which::Highlights => Id::new("viewer sheet highlights"),
        }
    }
    fn title(self) -> &'static str {
        match self {
            Which::Info => "Document info",
            Which::Attachments => "Attachments",
            Which::Highlights => "Export highlights",
        }
    }
}

/// What the engine says about the document beyond [`DocInfo`].
#[derive(Default)]
struct Facts {
    doc: Option<DocId>,
    generation: u64,
    ticket: Option<Ticket>,
    json: Option<serde_json::Value>,
}

impl Facts {
    /// Asks for `doc_info` once per document state, and takes the answer.
    fn poll(&mut self, data: &mut Data, doc: DocId, generation: u64) {
        if self.doc != Some(doc) || self.generation != generation {
            self.doc = Some(doc);
            self.generation = generation;
            self.json = None;
            self.ticket = Some(data.backend.tool(doc, "doc_info", "{}"));
        }
        if let Some(t) = self.ticket {
            if let Some(done) = data.backend.take_done(t) {
                self.ticket = None;
                self.json = Some(
                    done.ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(serde_json::Value::Null),
                );
            }
        }
    }

    fn text(&self, key: &str) -> Option<String> {
        let s = self.json.as_ref()?.get(key)?.as_str()?.trim().to_string();
        (!s.is_empty()).then_some(s)
    }

    fn flag(&self, key: &str) -> bool {
        self.json.as_ref().and_then(|j| j.get(key)).and_then(|v| v.as_bool()).unwrap_or(false)
    }

    /// The document's own attached files: name, description, size in bytes.
    fn attachments(&self) -> Vec<(String, String, u64)> {
        let Some(list) = self.json.as_ref().and_then(|j| j.get("attachments")).and_then(|v| v.as_array()) else {
            return Vec::new();
        };
        list.iter()
            .map(|a| {
                (
                    a.get("name").and_then(|v| v.as_str()).unwrap_or("File").to_string(),
                    a.get("description").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    a.get("size").and_then(|v| v.as_u64()).unwrap_or(0),
                )
            })
            .collect()
    }
}

/// The sheets' state.
#[derive(Default)]
pub struct Sheets {
    which: Option<Which>,
    /// The last one shown, so it can fold away after closing.
    last: Option<Which>,
    /// Opened from More: the back arrow returns there.
    from_more: bool,
    facts: Facts,
    /// Highlights: include the notes written on them.
    notes: bool,
    /// Highlights: a file is being written (Markdown?, notes?).
    export: Option<(bool, bool)>,
}

/// A size, as the files list shows it.
pub fn size_text(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} bytes")
    } else if bytes < 1024 * 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / 1024.0 / 1024.0)
    }
}

/// A page size by its paper name when it is one, else in millimetres.
pub fn page_size_name(w: f32, h: f32) -> String {
    let (a, b) = if w <= h { (w, h) } else { (h, w) };
    let near = |x: f32, y: f32| (a - x).abs() < 3.0 && (b - y).abs() < 3.0;
    let paper = if near(595.0, 842.0) {
        Some("A4")
    } else if near(420.0, 595.0) {
        Some("A5")
    } else if near(842.0, 1191.0) {
        Some("A3")
    } else if near(612.0, 792.0) {
        Some("Letter")
    } else if near(612.0, 1008.0) {
        Some("Legal")
    } else {
        None
    };
    let mm = format!("{:.0} \u{d7} {:.0} mm", w / 72.0 * 25.4, h / 72.0 * 25.4);
    match paper {
        Some(p) => format!("{p} \u{b7} {mm}"),
        None => mm,
    }
}

/// What made a file, as people know it.
fn made_by(producer: String) -> String {
    if producer.trim().eq_ignore_ascii_case("pdfcraft") { "Artefact".to_string() } else { producer }
}

impl Sheets {
    /// Shows `which`; `from_more` gives it a back arrow to More.
    pub fn show(&mut self, which: Which, from_more: bool) {
        self.which = Some(which);
        self.last = Some(which);
        self.from_more = from_more;
        self.export = None;
    }

    /// Whether a sheet is out (or folding away).
    pub fn is_open(&self, ctx: &Context) -> bool {
        self.which.is_some() || self.last.is_some_and(|w| ctx.popup_open(w.id()))
    }

    /// Whether the document has files attached (More shows the row).
    pub fn has_attachments(&self) -> bool {
        !self.facts.attachments().is_empty()
    }

    /// Looks at the document in the background so More can offer Attachments.
    pub fn watch(&mut self, data: &mut Data, doc: DocId, generation: u64) {
        self.facts.poll(data, doc, generation);
    }

    pub fn ui(&mut self, ctx: &mut Context, data: &mut Data, doc: DocId, info: &Arc<DocInfo>, title: &str) {
        self.facts.poll(data, doc, info.generation);
        let Some(shown) = self.which.or(self.last) else { return };
        if self.which.is_none() && !ctx.popup_open(shown.id()) {
            self.last = None;
            return;
        }
        let mut open = self.which.is_some();
        let mut back = false;
        let w = (ctx.screen.width() - 16.0).min(480.0);
        let h = match shown {
            Which::Info => (ctx.screen.height() * 0.8).min(640.0),
            Which::Attachments => (ctx.screen.height() * 0.6).min(480.0),
            Which::Highlights => 280.0,
        };
        let from_more = self.from_more;
        let size_label = data.doc(doc).map(|d| d.size_label());
        let signed = match data.backend.signatures(doc) {
            Fetch::Ready(s) => s.iter().any(|x| x.signed),
            _ => false,
        };
        let mut export = None;
        let mut notes = self.notes;
        let facts = &self.facts;
        sheet(ctx, shown.id(), &mut open, w, h, |ui| {
            let ink = ui.surface.text_color();
            let sec = ui.surface.secondary_color();
            if header(ui, shown.title(), from_more) {
                back = true;
            }
            ui.space(8.0);
            match shown {
                Which::Info => info_body(ui, info, facts, title, size_label.as_deref(), signed, ink, sec),
                Which::Attachments => attachments_body(ui, facts, ink, sec),
                Which::Highlights => {
                    ui.add(Toggle::new(&mut notes).label("Include my notes"));
                    ui.space(10.0);
                    let width = ui.available_width();
                    if ui.add(Button::new("Save as text (.txt)").width(width)).clicked() {
                        export = Some((false, notes));
                    }
                    ui.space(6.0);
                    if ui.add(Button::new("Save as Markdown (.md)").width(width)).clicked() {
                        export = Some((true, notes));
                    }
                }
            }
        });
        self.notes = notes;
        if let Some(e) = export {
            self.export = Some(e);
            open = false;
        }
        if back {
            open = false;
            if from_more
                && let Some(id) = ctx.try_get::<Option<Id>>(Id::new("viewer more id")).flatten()
            {
                ctx.set_popup(id, true);
            }
        }
        if !open {
            self.which = None;
        }
        self.run_export(ctx, data, doc, title);
    }

    /// Writes the highlights file once every page's text is in.
    fn run_export(&mut self, ctx: &mut Context, data: &mut Data, doc: DocId, title: &str) {
        let Some((markdown, notes)) = self.export else { return };
        let marks = match data.backend.annotations(doc) {
            Fetch::Ready(a) => a,
            Fetch::Pending => {
                ctx.request_repaint();
                return;
            }
            Fetch::Failed(_) => {
                self.export = None;
                ctx.toast(Some(Icon::Warning), "The highlights couldn\u{2019}t be read.");
                return;
            }
        };
        let mut found: Vec<(u32, f32, String, String)> = Vec::new();
        for a in marks.iter().filter(|a| a.kind == AnnotKind::Highlight) {
            let text = match data.backend.page_text(doc, a.at.page) {
                Fetch::Ready(t) => {
                    let mut words = String::new();
                    for g in t.glyphs.iter() {
                        let c = vec2((g.rect.x0 + g.rect.x1) * 0.5, (g.rect.y0 + g.rect.y1) * 0.5);
                        if c.x >= a.rect.x0 && c.x <= a.rect.x1 && c.y >= a.rect.y0 && c.y <= a.rect.y1 {
                            words.push(g.ch);
                        }
                    }
                    words
                }
                Fetch::Pending => {
                    ctx.request_repaint();
                    return;
                }
                Fetch::Failed(_) => String::new(),
            };
            let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
            if !text.is_empty() {
                found.push((a.at.page, a.rect.y0, text, if notes { a.contents.trim().to_string() } else { String::new() }));
            }
        }
        self.export = None;
        if found.is_empty() {
            ctx.toast(Some(Icon::Info), "There are no highlights to export.");
            return;
        }
        found.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let mut out = String::new();
        if markdown {
            out.push_str(&format!("# {title}\n\n"));
        } else {
            out.push_str(&format!("{title}\n\n"));
        }
        let mut page = u32::MAX;
        for (p, _, text, note) in &found {
            if *p != page {
                page = *p;
                if markdown {
                    out.push_str(&format!("## Page {}\n\n", p + 1));
                } else {
                    out.push_str(&format!("Page {}\n", p + 1));
                }
            }
            if markdown {
                out.push_str(&format!("> {text}\n\n"));
                if !note.is_empty() {
                    out.push_str(&format!("{note}\n\n"));
                }
            } else {
                out.push_str(&format!("- {text}\n"));
                if !note.is_empty() {
                    out.push_str(&format!("  Note: {note}\n"));
                }
            }
        }
        let name = format!("{title} highlights.{}", if markdown { "md" } else { "txt" });
        let dir = data.data_dir.clone().unwrap_or_else(std::env::temp_dir);
        let path = dir.join(&name);
        match std::fs::write(&path, out) {
            Ok(()) => host::hand_file(ctx, Some(dir.as_path()), &path, &name, Hand::Downloads),
            Err(_) => ctx.toast(Some(Icon::Warning), "The file couldn\u{2019}t be saved."),
        }
    }
}

/// The sheet's title, with a back arrow at its start when it came from More.
fn header(ui: &mut Ui, title: &str, back: bool) -> bool {
    let mut clicked = false;
    ui.horizontal(|ui| {
        if back && ui.add(Button::icon_only(Icon::ChevronLeft)).clicked() {
            clicked = true;
        }
        let ink = ui.surface.text_color();
        ui.styled_text(title, TextStyle::new(17.0).weight(Weight::Semibold), ink);
    });
    clicked
}

/// A card of two tiles side by side: a small name over a bigger value.
fn tile_row(ui: &mut Ui, items: &[(&str, String)], ink: Color, sec: Color) {
    let width = ui.available_width();
    let gap = 8.0;
    let n = items.len().max(1) as f32;
    let tw = (width - gap * (n - 1.0)) / n;
    let row = ui.allocate(vec2(width, 62.0));
    for (i, (label, value)) in items.iter().enumerate() {
        let r = Rect::from_min_size(vec2(row.min.x + (tw + gap) * i as f32, row.min.y), vec2(tw, 62.0));
        ui.painter().fill(r, Corner::Radius(16.0), ink.fade(0.06));
        let l = ui.layout_text(label, &TextStyle::new(12.0).truncate(tw - 24.0));
        let v = ui.layout_text(value, &TextStyle::new(16.0).weight(Weight::Semibold).truncate(tw - 24.0));
        ui.painter().text(vec2(r.min.x + 12.0, r.min.y + 9.0), &l, sec);
        ui.painter().text(vec2(r.min.x + 12.0, r.min.y + 9.0 + l.size.y + 4.0), &v, ink);
    }
    ui.space(8.0);
}

/// A yes or no fact: lit when it holds.
fn fact_row(ui: &mut Ui, items: &[(&str, bool)], ink: Color, sec: Color) {
    let width = ui.available_width();
    let gap = 8.0;
    let n = items.len().max(1) as f32;
    let tw = (width - gap * (n - 1.0)) / n;
    let row = ui.allocate(vec2(width, 52.0));
    for (i, (label, on)) in items.iter().enumerate() {
        let r = Rect::from_min_size(vec2(row.min.x + (tw + gap) * i as f32, row.min.y), vec2(tw, 52.0));
        let tint = if *on { Color::rgb(0.2, 0.78, 0.55) } else { ink };
        ui.painter().fill(r, Corner::Radius(16.0), tint.fade(if *on { 0.16 } else { 0.05 }));
        let l = ui.layout_text(label, &TextStyle::new(13.0).weight(Weight::Medium).truncate(tw - 16.0));
        let s = ui.layout_text(if *on { "Yes" } else { "No" }, &TextStyle::new(12.0));
        let colour = if *on { ink } else { sec };
        ui.painter().text(vec2(r.center().x - l.size.x * 0.5, r.min.y + 9.0), &l, colour);
        ui.painter().text(
            vec2(r.center().x - s.size.x * 0.5, r.min.y + 9.0 + l.size.y + 3.0),
            &s,
            if *on { tint } else { sec },
        );
    }
    ui.space(8.0);
}

#[allow(clippy::too_many_arguments)]
fn info_body(
    ui: &mut Ui,
    info: &DocInfo,
    facts: &Facts,
    title: &str,
    size: Option<&str>,
    signed: bool,
    ink: Color,
    sec: Color,
) {
    let width = ui.available_width();
    let area_h = (ui.max_rect.max.y - ui.next_pos().y).max(80.0);
    ScrollArea::new().id("viewer info scroll").height(area_h).hide_bars().fade(14.0, 14.0).show(ui, |ui| {
        ui.spacing = 0.0;
        ui.styled_text(title, TextStyle::new(19.0).weight(Weight::Bold).wrap(width), ink);
        ui.space(6.0);
        let mut kind = info.kind.badge().to_string();
        if kind.is_empty() {
            kind = "PDF".to_string();
        }
        if let Some(v) = facts.text("pdf_version") {
            kind = format!("{kind} {v}");
        }
        if info.encrypted {
            kind = format!("{kind} \u{b7} Protected");
        }
        ui.styled_text(&kind, TextStyle::new(13.0).weight(Weight::Semibold), Color::BLUE);
        ui.space(12.0);
        let slides = info.kind == crate::mock::DocKind::Slides;
        let mut tiles = vec![(if slides { "Slides" } else { "Pages" }, info.pages.len().to_string())];
        let bytes = if info.file_size > 0 { Some(size_text(info.file_size)) } else { size.map(str::to_string) };
        if let Some(s) = bytes {
            tiles.push(("Size", s));
        }
        tile_row(ui, &tiles, ink, sec);
        let mut second: Vec<(&str, String)> = Vec::new();
        if let Some(p) = info.pages.first() {
            second.push(("Page size", page_size_name(p.width, p.height)));
        }
        if let Some(path) = &info.path
            && let Some(dir) = path.parent().and_then(|d| d.file_name())
        {
            second.push(("Where", dir.to_string_lossy().into_owned()));
        }
        if !second.is_empty() {
            tile_row(ui, &second, ink, sec);
        }
        let about: Vec<(&str, String)> = [
            ("Title", info.title.clone().filter(|s| !s.trim().is_empty())),
            ("Author", info.author.clone().filter(|s| !s.trim().is_empty())),
            ("Subject", facts.text("subject")),
            ("Keywords", facts.text("keywords")),
            ("Creator", facts.text("creator")),
            ("Made by", facts.text("producer").map(made_by)),
        ]
        .into_iter()
        .filter_map(|(k, v)| v.map(|v| (k, v)))
        .collect();
        if !about.is_empty() {
            ui.space(6.0);
            ui.styled_text("ABOUT", TextStyle::new(11.5).weight(Weight::Semibold), sec);
            ui.space(6.0);
            for (k, v) in &about {
                ui.horizontal(|ui| {
                    ui.styled_text(k, TextStyle::new(13.0), sec);
                    ui.space(10.0);
                    ui.styled_text(v, TextStyle::new(14.0).weight(Weight::Medium).wrap(width * 0.6), ink);
                });
                ui.space(6.0);
            }
        }
        if let Some(r) = &info.read_only {
            ui.styled_text(&format!("Read only: {r}"), TextStyle::new(13.0).wrap(width), sec);
            ui.space(6.0);
        }
        ui.space(8.0);
        let office = !matches!(info.kind, crate::mock::DocKind::Pdf);
        let mut facts_row = vec![("Protected", info.encrypted)];
        if !office {
            facts_row.push(("Signed", signed));
            facts_row.push(("Tagged", facts.flag("tagged")));
        }
        fact_row(ui, &facts_row, ink, sec);
        if !office {
            let mut extra: Vec<(&str, String)> = Vec::new();
            if info.fields > 0 {
                extra.push(("Form fields", info.fields.to_string()));
            }
            let n = facts.attachments().len();
            if n > 0 {
                extra.push(("Attachments", n.to_string()));
            }
            if !extra.is_empty() {
                tile_row(ui, &extra, ink, sec);
            }
        }
        ui.space(12.0);
    });
}

fn attachments_body(ui: &mut Ui, facts: &Facts, ink: Color, sec: Color) {
    let list = facts.attachments();
    let width = ui.available_width();
    if facts.json.is_none() {
        ui.styled_text("Loading\u{2026}", TextStyle::new(14.0), sec);
        return;
    }
    if list.is_empty() {
        ui.styled_text("This document has no attached files.", TextStyle::new(14.0).wrap(width), sec);
        return;
    }
    let area_h = (ui.max_rect.max.y - ui.next_pos().y).max(80.0);
    ScrollArea::new().id("viewer attachments scroll").height(area_h).hide_bars().fade(12.0, 12.0).show(ui, |ui| {
        ui.spacing = 0.0;
        for (i, (name, description, size)) in list.iter().enumerate() {
            let r = ui.allocate(vec2(width, 58.0));
            let id = ui.next_id();
            let res = ui.interact(id, r, Sense::Click);
            let g = flat_press(ui.ctx, &res);
            ui.painter().fill(r, Corner::Radius(12.0), ink.fade(0.07 * g));
            let l = ui.layout_text(name, &TextStyle::new(15.0).weight(Weight::Medium).truncate(width - 24.0));
            let sub = if description.is_empty() { size_text(*size) } else { format!("{description} \u{b7} {}", size_text(*size)) };
            let s = ui.layout_text(&sub, &TextStyle::new(12.5).truncate(width - 24.0));
            ui.painter().text(vec2(r.min.x + 4.0, r.min.y + 9.0), &l, ink);
            ui.painter().text(vec2(r.min.x + 4.0, r.min.y + 9.0 + l.size.y + 3.0), &s, sec);
            if i + 1 < list.len() {
                ui.painter().fill(
                    Rect::from_min_size(vec2(r.min.x + 4.0, r.max.y - 1.0), vec2(width - 4.0, 1.0)),
                    0.0,
                    ink.fade(0.08),
                );
            }
        }
    });
}

// ------------------------------------------------------------------ view settings cards

/// The layout cards of View settings: Continuous, Single page, Two pages and
/// Reading Mode, each a small picture of how the pages sit. `layout` is the
/// chosen one; true when the choice changed.
pub fn layout_cards(ui: &mut Ui, layout: &mut usize) -> bool {
    let names = ["Continuous", "Single page", "Two pages", "Reading"];
    let width = ui.available_width();
    let gap = 8.0;
    let cw = (width - gap * 3.0) / 4.0;
    let ch = 96.0;
    let row = ui.allocate(vec2(width, ch));
    let ink = ui.surface.text_color();
    let mut changed = false;
    for (i, name) in names.iter().enumerate() {
        let r = Rect::from_min_size(vec2(row.min.x + (cw + gap) * i as f32, row.min.y), vec2(cw, ch));
        let id = ui.next_id();
        let res = ui.interact(id, r, Sense::Click);
        let g = flat_press(ui.ctx, &res);
        if res.clicked && *layout != i {
            *layout = i;
            changed = true;
            ui.ctx.haptic(Feel::Tap);
        }
        let on = ui.ctx.animate_bool(id.with("on"), *layout == i, Tuning::new(0.22, 1.0));
        let card = r.scale_from_center(1.0 - 0.04 * g, 1.0 - 0.04 * g);
        let blue = Color::BLUE;
        ui.painter().fill(card, Corner::Radius(18.0), ink.fade(0.06).lerp(blue.fade(0.16), on));
        // A little picture of the pages.
        let paper = ink.fade(0.55).lerp(blue, on);
        let c = vec2(card.center().x, card.min.y + 36.0);
        let page = |ui: &mut Ui, at: Vec2, w: f32, h: f32| {
            ui.painter().fill(Rect::from_center_size(at, vec2(w, h)), Corner::Radius(2.5), paper);
        };
        match i {
            0 => {
                page(ui, c + vec2(0.0, -11.0), 22.0, 20.0);
                page(ui, c + vec2(0.0, 12.0), 22.0, 20.0);
            }
            1 => page(ui, c, 24.0, 32.0),
            2 => {
                page(ui, c + vec2(-10.5, 0.0), 19.0, 28.0);
                page(ui, c + vec2(10.5, 0.0), 19.0, 28.0);
            }
            _ => {
                for k in 0..4 {
                    let w = if k == 3 { 14.0 } else { 26.0 };
                    ui.painter().fill(
                        Rect::from_min_size(vec2(c.x - 13.0, c.y - 15.0 + k as f32 * 8.0), vec2(w, 3.5)),
                        Corner::Capsule,
                        paper,
                    );
                }
            }
        }
        let l = ui.layout_text(name, &TextStyle::new(12.0).weight(Weight::Medium).truncate(cw - 8.0));
        let colour = ink.lerp(blue, on);
        ui.painter().text(vec2(card.center().x - l.size.x * 0.5, card.max.y - l.size.y - 12.0), &l, colour);
        if let Some(n) = ui.access(id, rust_glass::accessibility::Role::Button, r) {
            n.label(*name);
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_sizes_are_named() {
        assert!(page_size_name(595.0, 842.0).starts_with("A4 \u{b7} 210"));
        assert!(page_size_name(842.0, 595.0).starts_with("A4"));
        assert!(page_size_name(300.0, 300.0).ends_with("mm"));
    }

    #[test]
    fn sizes_read_plainly() {
        assert_eq!(size_text(512), "512 bytes");
        assert_eq!(size_text(2048), "2 KB");
    }
}
