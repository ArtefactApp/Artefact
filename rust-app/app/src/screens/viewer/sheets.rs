//! The viewer's sheets that More opens: the document's info, its attachments,
//! Export highlights and View settings. Every sheet of the viewer wears one
//! header ([`header`]): Close at the leading end, the title in the middle,
//! and Done at the trailing end where something is saved. None goes back
//! into a menu.

use rust_glass::accessibility::Role;
use rust_glass::prelude::*;
use rust_glass::widgets::dialog::sheet_detents;
use rust_glass::widgets::press::flat_press;

use super::icons::{self, Glyph};
use crate::backend::{DocInfo, Ticket};
use crate::mock::{Data, DocId, DocKind, Stamp};

/// What a sheet asks the screen for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Out {
    None,
    /// A layout card: 0 continuous, 1 single, 2 two pages, 3 reading.
    Layout(usize),
}

/// The colour of a chosen card (Kotlin `Candy.Sky`).
const SKY: Color = Color::hex(0x2E9BFF);
const MINT: Color = Color::hex(0x22C58B);
const GRAPE: Color = Color::hex(0x8F6CF5);
const TOMATO: Color = Color::hex(0xF2554B);

/// How far a flat surface is pressed, 0 at rest to 1 held. (The library's
/// `flat_press` gives the scale to draw at, which is 1 at rest.)
pub fn pressed(ctx: &mut Context, r: &Response) -> f32 {
    let scale = flat_press(ctx, r);
    ((1.0 - scale) / (1.0 - rust_glass::motion::fluid::PRESSED_SCALE)).clamp(0.0, 1.0)
}

/// What a sheet's header was asked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Head {
    pub close: bool,
    pub done: bool,
}

/// The header of a sheet: a Close disc, the title in the middle and, with
/// `done` (its name for a screen reader), a blue tick. Flat discs: glass on
/// the sheet's glass would cost a pass.
pub fn header(ui: &mut Ui, title: &str, done: Option<&str>) -> Head {
    let ink = ui.surface.text_color();
    let width = ui.available_width();
    let rect = ui.allocate(vec2(width, 44.0));
    let disc = |ui: &mut Ui, x: f32, key: &str, glyph: Glyph, fill: Color, ink: Color, label: &str| {
        let area = Rect::from_center_size(vec2(x, rect.center().y), Vec2::splat(44.0));
        let id = ui.make_id(key);
        let r = ui.interact(id, area, Sense::Click);
        let k = pressed(ui.ctx, &r);
        if r.clicked {
            ui.ctx.haptic(Feel::Tap);
        }
        if let Some(n) = ui.access(id, Role::Button, area) {
            n.label(label);
        }
        let d = area.shrink(6.0 + k);
        ui.painter().fill(d, Corner::Capsule, fill.fade(1.0 - 0.25 * k));
        icons::draw(ui, d.center(), 17.0, glyph, ink, 0.0);
        r.clicked
    };
    let close = disc(ui, rect.min.x + 16.0, "sheet close", Glyph::Close, ink.alpha(0.09), ink, "Close");
    let done = done.is_some_and(|label| {
        disc(ui, rect.max.x - 16.0, "sheet done", Glyph::Check, Color::BLUE, Color::WHITE, label)
    });
    let t = ui.layout_text(title, &TextStyle::new(17.0).weight(Weight::Semibold).truncate(width - 96.0));
    ui.painter().text(rect.center() - t.size * 0.5, &t, ink);
    Head { close, done }
}

/// What the attachment list holds.
#[derive(Clone, Debug, PartialEq)]
pub struct Attachment {
    pub index: u32,
    pub name: String,
    pub size: Option<u64>,
    pub on_page: bool,
}

/// The files attached to the document itself, from the backend's JSON.
pub fn parse_attachments(json: &str) -> Vec<Attachment> {
    let Ok(serde_json::Value::Array(list)) = serde_json::from_str(json) else { return Vec::new() };
    list.iter()
        .filter_map(|v| {
            Some(Attachment {
                index: v.get("index")?.as_u64()? as u32,
                name: v.get("name")?.as_str()?.to_string(),
                size: v.get("size").and_then(|s| s.as_u64()),
                on_page: v.get("on_page").and_then(|s| s.as_bool()).unwrap_or(false),
            })
        })
        .filter(|a| !a.on_page)
        .collect()
}

pub fn format_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} bytes")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / 1024.0 / 1024.0)
    }
}

/// A page size by its paper name when it is one, and in millimetres.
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

/// Files the app made before it was renamed say PdfCraft.
pub fn made_by(producer: &str) -> &str {
    if producer.trim().eq_ignore_ascii_case("PdfCraft") { "Artefact" } else { producer }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Job {
    List,
    Open(u32),
    Save(u32),
    Highlights { markdown: bool },
}

/// The sheets' state.
#[derive(Default)]
pub struct Sheets {
    pub info: bool,
    pub attachments: bool,
    pub highlights: bool,
    pub settings: bool,
    notes: bool,
    files: Option<Vec<Attachment>>,
    pending: Option<(Ticket, Job, std::path::PathBuf, String)>,
}

impl Sheets {
    pub fn show_attachments(&mut self) {
        self.attachments = true;
        self.files = None;
    }

    pub fn any_open(&self) -> bool {
        self.info || self.attachments || self.highlights || self.settings
    }

    /// Draws whichever sheet is open and finishes backend work.
    #[allow(clippy::too_many_arguments)]
    pub fn ui(
        &mut self,
        ctx: &mut Context,
        data: &mut Data,
        doc: DocId,
        info: &DocInfo,
        title: &str,
        layout: usize,
        night: &mut bool,
    ) -> Out {
        let mut bright = data.viewer_prefs.brightness;
        self.poll(ctx, data, doc);
        let mut out = Out::None;
        self.info_sheet(ctx, data, doc, info, title);
        self.attachments_sheet(ctx, data, doc);
        self.highlights_sheet(ctx, data, doc, title);
        self.settings_sheet(ctx, layout, night, &mut bright, &mut out);
        data.viewer_prefs.brightness = bright;
        out
    }

    fn scratch(data: &Data) -> std::path::PathBuf {
        let dir = data.data_dir.clone().unwrap_or_else(std::env::temp_dir).join("share");
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    fn start(&mut self, data: &mut Data, doc: DocId, tool: &str, args: serde_json::Value, job: Job, path: std::path::PathBuf, name: String) {
        let ticket = data.backend.tool(doc, tool, &args.to_string());
        self.pending = Some((ticket, job, path, name));
    }

    fn poll(&mut self, ctx: &mut Context, data: &mut Data, doc: DocId) {
        if self.attachments && self.files.is_none() && self.pending.is_none() {
            self.start(data, doc, "artefact_attachments", serde_json::json!({}), Job::List, Default::default(), String::new());
        }
        let Some((ticket, _, _, _)) = &self.pending else { return };
        let Some(result) = data.backend.take_done(*ticket) else {
            ctx.request_repaint_after(std::time::Duration::from_millis(30));
            return;
        };
        let (_, job, path, name) = self.pending.take().expect("checked");
        ctx.request_repaint();
        match (job, result) {
            (Job::List, Ok(json)) => self.files = Some(parse_attachments(&json)),
            (Job::List, Err(_)) => self.files = Some(Vec::new()),
            (Job::Open(_), Ok(_)) => {
                crate::host::hand_file(ctx, data.data_dir.as_deref(), &path, &name, crate::host::Hand::OpenWith)
            }
            (Job::Save(_), Ok(_)) => {
                crate::host::hand_file(ctx, data.data_dir.as_deref(), &path, &name, crate::host::Hand::Downloads)
            }
            (Job::Highlights { .. }, Ok(text)) => {
                if text.trim().is_empty() {
                    ctx.toast(Some(Icon::Info), "There are no highlights to export.");
                } else if std::fs::write(&path, text).is_ok() {
                    crate::host::hand_file(ctx, data.data_dir.as_deref(), &path, &name, crate::host::Hand::Downloads);
                } else {
                    ctx.toast(Some(Icon::Warning), "The file couldn\u{2019}t be written.");
                }
            }
            (_, Err(e)) => ctx.toast(Some(Icon::Warning), e.to_string()),
        }
    }

    fn info_sheet(&mut self, ctx: &mut Context, data: &mut Data, doc: DocId, info: &DocInfo, title: &str) {
        let id = Id::new("viewer info sheet");
        if !crate::kit::showing(ctx, id, self.info) {
            return;
        }
        let mut open = self.info;
        let w = (ctx.screen.width() - 16.0).min(480.0);
        let medium = ctx.screen.height() * 0.55;
        let size = data.doc(doc).map(|d| d.size_label()).unwrap_or_else(|| format_size(info.file_size));
        let path = data.backend.path(doc);
        let meta = path.as_deref().and_then(|p| std::fs::metadata(p).ok());
        let day = |t: std::io::Result<std::time::SystemTime>| {
            let secs = t.ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
            Some(Stamp((secs / 60) as u32).short_date())
        };
        let shown = data.doc(doc).cloned();
        let facts = Facts {
            size,
            place: path
                .as_deref()
                .and_then(|p| p.parent()?.file_name().map(|n| n.to_string_lossy().into_owned())),
            created: meta.as_ref().and_then(|m| day(m.created())),
            modified: meta.as_ref().and_then(|m| day(m.modified())),
        };
        let mut close = false;
        sheet_detents(ctx, id, &mut open, w, medium, |ui, full| {
            close = header(ui, "Info", None).close;
            let mut body = |ui: &mut Ui| {
                let at = ui.max_rect;
                let picture = shown.as_ref().and_then(|d| crate::screens::files::rows::picture(ui, data, d, at));
                info_body(ui, info, title, picture, &facts);
            };
            if full {
                let height = (ui.max_rect.max.y - ui.next_pos().y).max(80.0);
                ScrollArea::new().id("viewer info scroll").height(height).hide_bars().fade(14.0, 18.0).show(ui, body);
            } else {
                body(ui);
            }
        });
        self.info = open && !close;
    }

    fn attachments_sheet(&mut self, ctx: &mut Context, data: &mut Data, doc: DocId) {
        let id = Id::new("viewer attachments sheet");
        if !crate::kit::showing(ctx, id, self.attachments) {
            return;
        }
        let mut open = self.attachments;
        let w = (ctx.screen.width() - 16.0).min(480.0);
        let h = (ctx.screen.height() * 0.6).min(520.0);
        let files = self.files.clone();
        let mut close = false;
        let mut pick: Option<(Attachment, bool)> = None;
        sheet(ctx, id, &mut open, w, h, |ui| {
            close = header(ui, "Attachments", None).close;
            let ink = ui.surface.text_color();
            let sec = ui.surface.secondary_color();
            let width = ui.available_width();
            let height = (ui.max_rect.max.y - ui.next_pos().y).max(80.0);
            ScrollArea::new().id("viewer attachments scroll").height(height).hide_bars().fade(14.0, 14.0).show(ui, |ui| {
                ui.spacing = 0.0;
                match &files {
                    None => note(ui, "Loading...", sec),
                    Some(list) if list.is_empty() => note(ui, "This document has no attachments.", sec),
                    Some(list) => {
                        for a in list {
                            let size = a.size.map(format_size).unwrap_or_default();
                            let (open_it, save) = attachment_row(ui, width, &a.name, &size, ink, sec);
                            if open_it {
                                pick = Some((a.clone(), false));
                            }
                            if save {
                                pick = Some((a.clone(), true));
                            }
                        }
                    }
                }
            });
        });
        if let Some((a, save)) = pick
            && self.pending.is_none()
        {
            let name = a.name.rsplit(['/', '\\']).next().unwrap_or("attachment").to_string();
            let path = Self::scratch(data).join(&name);
            let args = serde_json::json!({ "index": a.index, "path": path.to_string_lossy() });
            let job = if save { Job::Save(a.index) } else { Job::Open(a.index) };
            self.start(data, doc, "artefact_save_attachment", args, job, path, name);
            if !save {
                open = false;
            }
        }
        self.attachments = open && !close;
    }

    fn highlights_sheet(&mut self, ctx: &mut Context, data: &mut Data, doc: DocId, title: &str) {
        let id = Id::new("viewer highlights sheet");
        if !crate::kit::showing(ctx, id, self.highlights) {
            return;
        }
        let mut open = self.highlights;
        let w = (ctx.screen.width() - 16.0).min(480.0);
        let mut close = false;
        let mut pick = None;
        let mut notes = self.notes;
        sheet(ctx, id, &mut open, w, 280.0, |ui| {
            close = header(ui, "Export Highlights", None).close;
            ui.space(6.0);
            ui.add(Toggle::new(&mut notes).label("Include notes"));
            ui.space(12.0);
            let width = ui.available_width();
            if ui.add(Button::new("Save as text (.txt)").width(width)).clicked() {
                pick = Some(false);
            }
            ui.space(8.0);
            if ui.add(Button::new("Save as Markdown (.md)").width(width)).clicked() {
                pick = Some(true);
            }
        });
        self.notes = notes;
        if let Some(markdown) = pick
            && self.pending.is_none()
        {
            let ext = if markdown { "md" } else { "txt" };
            let name = format!("{title}-highlights.{ext}");
            let path = Self::scratch(data).join(format!("highlights.{ext}"));
            let args = serde_json::json!({ "markdown": markdown, "notes": notes });
            self.start(data, doc, "artefact_highlights", args, Job::Highlights { markdown }, path, name);
            open = false;
        }
        self.highlights = open && !close;
    }

    fn settings_sheet(&mut self, ctx: &mut Context, layout: usize, night: &mut bool, bright: &mut f32, out: &mut Out) {
        let id = Id::new("viewer settings");
        if !crate::kit::showing(ctx, id, self.settings) {
            return;
        }
        let mut open = self.settings;
        let w = (ctx.screen.width() - 16.0).min(480.0);
        let mut close = false;
        let mut chosen = None;
        let mut on = *night;
        let mut level = *bright;
        let h = if level > 0.0 { 330.0 } else { 290.0 };
        sheet(ctx, id, &mut open, w, h, |ui| {
            close = header(ui, "View Settings", None).close;
            ui.space(2.0);
            chosen = layout_strip(ui, layout);
            ui.space(12.0);
            // One card for the switches, as iOS groups its settings.
            let width = ui.available_width();
            let rows = if level > 0.0 { 3.0 } else { 2.0 };
            let card = ui.allocate(vec2(width, 46.0 * rows));
            let ink = ui.surface.text_color();
            ui.painter().fill(card, 18.0, ink.alpha(0.05));
            let row = |n: f32| {
                Rect::from_min_size(card.min + vec2(0.0, 46.0 * n), vec2(width, 46.0)).shrink2(vec2(16.0, 0.0))
            };
            let line = |ui: &mut Ui, n: f32| {
                let at = Rect::from_min_size(card.min + vec2(16.0, 46.0 * n), vec2(width - 32.0, 1.0));
                ui.painter().fill(at, 0.0, ink.alpha(0.08));
            };
            let mut locked = level > 0.0;
            ui.in_rect("night mode", row(0.0).shrink2(vec2(0.0, 7.0)), |ui| {
                ui.add(Toggle::new(&mut on).label("Night Mode"));
            });
            line(ui, 1.0);
            ui.in_rect("lock brightness", row(1.0).shrink2(vec2(0.0, 7.0)), |ui| {
                ui.add(Toggle::new(&mut locked).label("Lock Brightness"));
            });
            if level > 0.0 {
                line(ui, 2.0);
                ui.in_rect("brightness", row(2.0).shrink2(vec2(0.0, 9.0)), |ui| {
                    let w = ui.available_width();
                    ui.add(Slider::new(&mut level, 0.05..=1.0).width(w));
                });
            }
            if locked != (level > 0.0) {
                level = if locked { 0.5 } else { 0.0 };
            }
        });
        *night = on;
        *bright = level;
        self.settings = open && !close && chosen.is_none();
        if let Some(i) = chosen
            && i != layout
        {
            *out = Out::Layout(i);
        }
    }
}

/// The ways the pages can run, as one slim segmented strip: a pill slides
/// under the chosen one. Returns the one tapped.
fn layout_strip(ui: &mut Ui, chosen: usize) -> Option<usize> {
    const HIGH: f32 = 58.0;
    let cells = [
        (Glyph::Pages, "Continuous"),
        (Glyph::Page, "Single"),
        (Glyph::Columns, "Two Pages"),
        (Glyph::BookOpen, "Reading"),
    ];
    let width = ui.available_width();
    let track = ui.allocate(vec2(width, HIGH));
    let ink = ui.surface.text_color();
    let sec = ui.surface.secondary_color();
    let dark = ui.surface.darkness() > 0.5;
    ui.painter().fill(track, 18.0, ink.alpha(0.06));
    let inner = track.shrink(3.0);
    let cell = inner.width() / cells.len() as f32;
    let at = ui.ctx.animate(ui.make_id("layout pill"), chosen.min(3) as f32, Tuning::new(0.3, 1.0));
    let pill = Rect::from_min_size(inner.min + vec2(cell * at, 0.0), vec2(cell, inner.height()));
    let mut p = ui.painter();
    p.shadow(pill, 15.0, 6.0, Color::black(if dark { 0.3 } else { 0.10 }));
    p.fill(pill, 15.0, if dark { Color::white(0.16) } else { Color::WHITE });
    let accent = ui.ctx.theme.accent;
    let mut picked = None;
    for (i, (glyph, label)) in cells.into_iter().enumerate() {
        let r = Rect::from_min_size(inner.min + vec2(cell * i as f32, 0.0), vec2(cell, inner.height()));
        let id = ui.make_id(("layout cell", i));
        let res = ui.interact(id, r, Sense::Click);
        let k = pressed(ui.ctx, &res);
        if res.clicked {
            ui.ctx.haptic(Feel::Tap);
            picked = Some(i);
        }
        if let Some(n) = ui.access(id, Role::Button, r) {
            n.label(label);
            n.selected(i == chosen);
        }
        // How much of the pill is under this one: the colour travels with it.
        let lit = (1.0 - (at - i as f32).abs()).clamp(0.0, 1.0);
        let fade = 1.0 - 0.4 * k;
        icons::draw(ui, vec2(r.center().x, r.min.y + 18.0), 20.0, glyph, sec.lerp(accent, lit).fade(fade), 0.0);
        let l = ui.layout_text(label, &TextStyle::new(11.0).weight(Weight::Medium).truncate(cell - 4.0));
        ui.painter().text(vec2(r.center().x - l.size.x * 0.5, r.min.y + 32.0), &l, ink.lerp(accent, lit).fade(fade));
    }
    picked
}

fn note(ui: &mut Ui, text: &str, color: Color) {
    ui.space(16.0);
    ui.styled_text(text, TextStyle::new(14.0).wrap(ui.available_width() - 8.0), color);
}

/// A file: (open it, save it).
fn attachment_row(ui: &mut Ui, width: f32, name: &str, size: &str, ink: Color, sec: Color) -> (bool, bool) {
    let id = ui.next_id();
    let rect = ui.allocate(vec2(width, 58.0));
    let res = ui.interact(id, rect, Sense::Click);
    let save = Rect::from_center_size(vec2(rect.max.x - 34.0, rect.center().y), vec2(64.0, 44.0));
    let sr = ui.interact(id.with("save"), save, Sense::Click);
    let k = pressed(ui.ctx, &res);
    if res.clicked || sr.clicked {
        ui.ctx.haptic(Feel::Tap);
    }
    let t = ui.layout_text(name, &TextStyle::new(15.0).weight(Weight::Medium).truncate(width - 130.0));
    let s = ui.layout_text(size, &TextStyle::new(12.0));
    let a = ui.layout_text("Save", &TextStyle::new(13.0).weight(Weight::Semibold));
    if k > 0.0 {
        ui.painter().fill(rect, 12.0, ink.alpha(0.07 * k));
    }
    let x = rect.min.x + 46.0;
    let y = rect.center().y - (t.size.y + s.size.y) * 0.5;
    let tile = Rect::from_center_size(vec2(rect.min.x + 22.0, rect.center().y), Vec2::splat(32.0));
    ui.painter().fill(tile, 9.0, GRAPE);
    icons::draw(ui, tile.center(), 18.0, Glyph::Paperclip, Color::WHITE, 0.0);
    ui.painter().text(vec2(x, y), &t, ink);
    ui.painter().text(vec2(x, y + t.size.y), &s, sec);
    ui.painter().text(save.center() - a.size * 0.5, &a, SKY);
    (res.clicked && !sr.clicked, sr.clicked)
}

/// What Info knows of the file beyond what is in it.
struct Facts {
    size: String,
    place: Option<String>,
    created: Option<String>,
    modified: Option<String>,
}

/// The page, the name, then iOS's grouped rows.
fn info_body(ui: &mut Ui, info: &DocInfo, title: &str, picture: Option<(ImageId, Vec2)>, facts: &Facts) {
    ui.spacing = 0.0;
    let ink = ui.surface.text_color();
    let sec = ui.surface.secondary_color();
    let width = ui.available_width();
    let pdf = info.kind == DocKind::Pdf;

    let frame = vec2(104.0, 136.0);
    let slot = ui.allocate(vec2(width, frame.y));
    let size = picture.map_or(frame, |(_, s)| s * (frame.x / s.x).min(frame.y / s.y));
    let page = Rect::from_center_size(slot.center(), size);
    let mut p = ui.painter();
    p.shadow(page, 8.0, 14.0, Color::black(0.16));
    p.fill(page, 6.0, Color::WHITE);
    if let Some((image, _)) = picture {
        p.image(page, 6.0, image, rust_glass::rect(0.0, 0.0, 1.0, 1.0), Color::WHITE);
    }
    p.stroke(page, 6.0, 1.0, Color::black(0.12));
    ui.space(12.0);
    let style = TextStyle::new(17.0).weight(Weight::Semibold).wrap(width).max_lines(3).align(TextAlign::Center);
    ui.styled_text(title, style, ink);
    ui.space(3.0);
    let kind = format!("{} Document", info.kind.badge());
    let under = format!("{kind} \u{b7} {}", facts.size);
    ui.styled_text(&under, TextStyle::new(13.0).wrap(width).align(TextAlign::Center), sec);

    let count = if info.kind == DocKind::Slides { "Slides" } else { "Pages" };
    let text = |v: &Option<String>| v.clone().filter(|v| !v.trim().is_empty());
    let yes = |on: bool| Some(if on { "Yes" } else { "No" }.to_string());
    group(ui, "Information", vec![
        ("Kind", Some(kind)),
        ("Size", Some(facts.size.clone())),
        (count, Some(info.pages.len().to_string())),
        ("Page Size", info.pages.first().map(|p| page_size_name(p.width, p.height))),
        ("Where", facts.place.clone()),
        ("Created", facts.created.clone()),
        ("Modified", facts.modified.clone()),
    ]);
    group(ui, "Document", vec![
        ("Title", text(&info.title)),
        ("Author", text(&info.author)),
        ("Subject", text(&info.subject)),
        ("Keywords", text(&info.keywords)),
        ("Creator", text(&info.creator)),
        ("Producer", text(&info.producer).map(|p| made_by(&p).to_string())),
        ("PDF Version", (pdf && !info.pdf_version.is_empty()).then(|| info.pdf_version.clone())),
    ]);
    group(ui, "Security", vec![
        ("Protected", yes(info.encrypted)),
        ("Signed", yes(info.signed).filter(|_| pdf)),
        ("Accessible", yes(info.tagged).filter(|_| pdf)),
        ("Form Fields", (pdf && info.fields > 0).then(|| info.fields.to_string())),
        ("Attachments", (pdf && info.attachments > 0).then(|| info.attachments.to_string())),
        ("Read Only", text(&info.read_only)),
    ]);
    ui.space(14.0);
}

/// A titled card of rows: a name, and its value at the far side.
fn group(ui: &mut Ui, heading: &str, rows: Vec<(&str, Option<String>)>) {
    let rows: Vec<(&str, String)> = rows.into_iter().filter_map(|(k, v)| v.map(|v| (k, v))).collect();
    if rows.is_empty() {
        return;
    }
    let ink = ui.surface.text_color();
    let sec = ui.surface.secondary_color();
    let width = ui.available_width();
    ui.space(20.0);
    ui.styled_text(heading, TextStyle::new(13.0).weight(Weight::Semibold), sec);
    ui.space(7.0);
    let value_w = width * 0.6 - 16.0;
    let laid: Vec<_> = rows
        .iter()
        .map(|(k, v)| {
            (
                ui.layout_text(k, &TextStyle::new(15.0)),
                ui.layout_text(v, &TextStyle::new(15.0).wrap(value_w).max_lines(4).align(TextAlign::Right)),
            )
        })
        .collect();
    let tall = |v: f32| (v + 24.0).max(44.0);
    let card = ui.allocate(vec2(width, laid.iter().map(|(_, v)| tall(v.size.y)).sum()));
    ui.painter().fill(card, 20.0, ink.alpha(0.05));
    let mut y = card.min.y;
    for (i, (k, v)) in laid.iter().enumerate() {
        let h = tall(v.size.y);
        if i > 0 {
            let line = Rect::from_min_size(vec2(card.min.x + 16.0, y), vec2(width - 32.0, 1.0));
            ui.painter().fill(line, 0.0, ink.alpha(0.08));
        }
        ui.painter().text(vec2(card.min.x + 16.0, y + (h - k.size.y) * 0.5), k, ink);
        ui.painter().text(vec2(card.max.x - 16.0 - v.size.x, y + (h - v.size.y) * 0.5), v, sec);
        y += h;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paper_sizes_are_named() {
        assert_eq!(page_size_name(595.0, 842.0), "A4 \u{b7} 210 \u{d7} 297 mm");
        assert_eq!(page_size_name(792.0, 612.0), "Letter \u{b7} 279 \u{d7} 216 mm");
        assert_eq!(page_size_name(100.0, 100.0), "35 \u{d7} 35 mm");
    }

    #[test]
    fn only_the_documents_own_files_are_listed() {
        let list = parse_attachments(
            r#"[{"index":0,"name":"a.txt","size":5,"on_page":false},{"index":1,"name":"b","size":null,"on_page":true}]"#,
        );
        assert_eq!(list, vec![Attachment { index: 0, name: "a.txt".into(), size: Some(5), on_page: false }]);
        assert!(parse_attachments("nonsense").is_empty());
    }

    #[test]
    fn sizes_and_producer() {
        assert_eq!(format_size(12), "12 bytes");
        assert_eq!(format_size(2048), "2.0 KB");
        assert_eq!(format_size(3 * 1024 * 1024), "3.0 MB");
        assert_eq!(made_by("PdfCraft"), "Artefact");
        assert_eq!(made_by("Word"), "Word");
    }
}
