//! The viewer's sheets that More opens: the document's info, its attachments,
//! Export highlights and View settings. Each has a back arrow that returns to
//! More (Kotlin `ViewerSheets`).

use rust_glass::accessibility::Role;
use rust_glass::prelude::*;
use rust_glass::widgets::press::flat_press;

use super::icons::{self, Glyph};
use crate::backend::{DocInfo, Ticket};
use crate::mock::{Data, DocId, DocKind};

/// What a sheet asks the screen for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Out {
    None,
    /// The back arrow: open More again.
    BackToMore,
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

/// A back arrow and the sheet's title. True when the arrow was tapped.
pub fn header(ui: &mut Ui, title: &str) -> bool {
    let ink = ui.surface.text_color();
    let width = ui.available_width();
    let rect = ui.allocate(vec2(width, 40.0));
    let back = Rect::from_min_size(vec2(rect.min.x - 8.0, rect.min.y), Vec2::splat(40.0));
    let id = ui.make_id("sheet back");
    let r = ui.interact(id, back, Sense::Click);
    let k = pressed(ui.ctx, &r);
    if r.clicked {
        ui.ctx.haptic(Feel::Tap);
    }
    if let Some(n) = ui.access(id, Role::Button, back) {
        n.label("Back to More");
    }
    let t = ui.layout_text(title, &TextStyle::new(17.0).weight(Weight::Semibold).truncate(width - 48.0));
    ui.painter().fill(back.shrink(3.0), Corner::Capsule, ink.alpha(0.07 + 0.07 * k));
    icons::draw(ui, back.center(), 18.0, Glyph::Back, ink, 0.0);
    ui.painter().text(vec2(back.max.x + 8.0, rect.center().y - t.size.y * 0.5), &t, ink);
    ui.space(6.0);
    r.clicked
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
    pub shortcuts: bool,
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
        self.shortcuts || self.info || self.attachments || self.highlights || self.settings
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
        self.shortcut_sheet(ctx);
        self.info_sheet(ctx, data, doc, info, title, &mut out);
        self.attachments_sheet(ctx, data, doc, &mut out);
        self.highlights_sheet(ctx, data, doc, title, &mut out);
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

    fn shortcut_sheet(&mut self, ctx: &mut Context) {
        use crate::i18n::tr;
        use rust_glass::input::Key;
        use rust_glass::widgets::scroll::{scroll_offset, set_scroll_offset};
        let id = Id::new("viewer shortcuts");
        if !self.shortcuts && !ctx.popup_open(id) {
            return;
        }
        let mut open = self.shortcuts && !super::keys::take_help(ctx);
        let width = (ctx.screen.width() - 16.0).min(530.0);
        let height = ctx.screen.height() * 0.86;
        let mut close = false;
        sheet(ctx, id, &mut open, width, height, |ui| {
            close = header(ui, tr("home_keyboard_shortcuts"));
            let height = (ui.max_rect.max.y - ui.next_pos().y).max(80.0);
            const LIST: &str = "shortcut rows";
            let input = &mut ui.ctx.input;
            let delta = if input.take_key(Key::PageDown) || input.take_key(Key::Space) {
                height * 0.85
            } else if input.take_key(Key::PageUp) {
                -height * 0.85
            } else if input.take_key(Key::Down) {
                44.0
            } else if input.take_key(Key::Up) {
                -44.0
            } else {
                0.0
            };
            if delta != 0.0 {
                let y = (scroll_offset(ui, LIST).y + delta).max(0.0);
                set_scroll_offset(ui, LIST, vec2(0.0, y));
            }
            ScrollArea::new().id(LIST).height(height).fade(6.0, 14.0).show(ui, |ui| {
                for (action, keys) in [
                    (tr("viewer_copy_text"), "Ctrl+C"),
                    (tr("rs_shortcut_select"), "Ctrl+A"),
                    (tr("common_undo"), "Ctrl+Z"),
                    (tr("common_redo"), "Ctrl+Y / Ctrl+Shift+Z"),
                    (tr("common_delete"), "Delete"),
                    (tr("common_open"), "Ctrl+O"),
                    (tr("common_save"), "Ctrl+S"),
                    (tr("common_save_copy"), "Ctrl+Shift+S"),
                    (tr("sheet_print"), "Ctrl+P"),
                    (tr("viewer_close"), "Ctrl+W"),
                    (tr("common_cancel"), "Esc"),
                    (tr("viewer_find_in_document"), "Ctrl+F"),
                    (tr("viewer_find_next"), "Enter / F3"),
                    (tr("viewer_find_previous"), "Shift+Enter / Shift+F3"),
                    (tr("viewer_go_to_page"), "Ctrl+G"),
                    (tr("tools_previous_page"), "P / PgUp / Shift+Space"),
                    (tr("tools_next_page"), "N / PgDn / Space"),
                    (tr("rs_shortcut_first"), "Home"),
                    (tr("rs_shortcut_last"), "End"),
                    (tr("rs_shortcut_scroll"), "← ↑ ↓ →"),
                    (tr("viewer_zoom_in"), "Ctrl++"),
                    (tr("viewer_zoom_out"), "Ctrl+−"),
                    (tr("rs_shortcut_reset"), "Ctrl+0"),
                    (tr("rs_shortcut_actual"), "Ctrl+1"),
                    (tr("rs_shortcut_width"), "Ctrl+2"),
                ] {
                    let w = ui.available_width();
                    let ink = ui.surface.text_color();
                    let chord = ui.layout_text(keys, &TextStyle::new(13.0).weight(Weight::Semibold));
                    let name = ui.layout_text(action, &TextStyle::new(15.0).wrap((w - chord.size.x - 32.0).max(60.0)));
                    let row = ui.allocate(vec2(w, (name.size.y + 12.0).max(34.0)));
                    let cap = Rect::from_center_size(vec2(row.max.x - chord.size.x * 0.5 - 9.0, row.center().y), chord.size + vec2(16.0, 8.0));
                    ui.painter().fill(cap, 7.0, ink.fade(0.08));
                    ui.painter().text(cap.min + vec2(8.0, 4.0), &chord, ink);
                    ui.painter().text(vec2(row.min.x, row.center().y - name.size.y * 0.5), &name, ink);
                }
            });
        });
        self.shortcuts = open && !close;
    }

    fn info_sheet(&mut self, ctx: &mut Context, data: &Data, doc: DocId, info: &DocInfo, title: &str, out: &mut Out) {
        let id = Id::new("viewer info sheet");
        if !self.info && !ctx.popup_open(id) {
            return;
        }
        let mut open = self.info;
        let w = (ctx.screen.width() - 16.0).min(480.0);
        let h = ctx.screen.height() * 0.86;
        let size = data.doc(doc).map(|d| d.size_label()).unwrap_or_else(|| format_size(info.file_size));
        let place = data
            .backend
            .path(doc)
            .and_then(|p| p.parent().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()));
        let mut back = false;
        sheet(ctx, id, &mut open, w, h, |ui| {
            back = header(ui, "Document info");
            let height = (ui.max_rect.max.y - ui.next_pos().y).max(80.0);
            ScrollArea::new().id("viewer info scroll").height(height).hide_bars().fade(14.0, 18.0).show(ui, |ui| {
                info_body(ui, info, title, &size, place.as_deref());
            });
        });
        self.info = open && !back;
        if back {
            *out = Out::BackToMore;
        }
    }

    fn attachments_sheet(&mut self, ctx: &mut Context, data: &mut Data, doc: DocId, out: &mut Out) {
        let id = Id::new("viewer attachments sheet");
        if !self.attachments && !ctx.popup_open(id) {
            return;
        }
        let mut open = self.attachments;
        let w = (ctx.screen.width() - 16.0).min(480.0);
        let h = (ctx.screen.height() * 0.6).min(520.0);
        let files = self.files.clone();
        let mut back = false;
        let mut pick: Option<(Attachment, bool)> = None;
        sheet(ctx, id, &mut open, w, h, |ui| {
            back = header(ui, "Attachments");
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
        self.attachments = open && !back;
        if back {
            *out = Out::BackToMore;
        }
    }

    fn highlights_sheet(&mut self, ctx: &mut Context, data: &mut Data, doc: DocId, title: &str, out: &mut Out) {
        let id = Id::new("viewer highlights sheet");
        if !self.highlights && !ctx.popup_open(id) {
            return;
        }
        let mut open = self.highlights;
        let w = (ctx.screen.width() - 16.0).min(480.0);
        let mut back = false;
        let mut pick = None;
        let mut notes = self.notes;
        sheet(ctx, id, &mut open, w, 280.0, |ui| {
            back = header(ui, "Export highlights");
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
        self.highlights = open && !back;
        if back {
            *out = Out::BackToMore;
        }
    }

    fn settings_sheet(&mut self, ctx: &mut Context, layout: usize, night: &mut bool, bright: &mut f32, out: &mut Out) {
        let id = Id::new("viewer settings");
        if !self.settings && !ctx.popup_open(id) {
            return;
        }
        let mut open = self.settings;
        let w = (ctx.screen.width() - 16.0).min(480.0);
        let mut back = false;
        let mut chosen = None;
        let mut on = *night;
        let mut level = *bright;
        let h = if level > 0.0 { 370.0 } else { 320.0 };
        sheet(ctx, id, &mut open, w, h, |ui| {
            back = header(ui, "View settings");
            ui.space(6.0);
            let width = ui.available_width();
            let gap = 8.0;
            let cell = (width - gap * 3.0) / 4.0;
            let row = ui.allocate(vec2(width, 96.0));
            let cards = [
                (Glyph::Pages, "Continuous"),
                (Glyph::Page, "Single page"),
                (Glyph::Columns, "Two pages"),
                (Glyph::BookOpen, "Reading"),
            ];
            for (i, (glyph, label)) in cards.into_iter().enumerate() {
                let r = Rect::from_min_size(row.min + vec2((cell + gap) * i as f32, 0.0), vec2(cell, 96.0));
                if layout_card(ui, i, r, glyph, label, i == layout) {
                    chosen = Some(i);
                }
            }
            ui.space(14.0);
            ui.add(Toggle::new(&mut on).label("Night Mode"));
            ui.space(10.0);
            let mut locked = level > 0.0;
            ui.add(Toggle::new(&mut locked).label("Lock brightness"));
            if locked != (level > 0.0) {
                level = if locked { 0.5 } else { 0.0 };
            }
            if level > 0.0 {
                ui.space(10.0);
                ui.add(Slider::new(&mut level, 0.05..=1.0).width(width));
            }
        });
        *night = on;
        *bright = level;
        self.settings = open && !back && chosen.is_none();
        if back {
            *out = Out::BackToMore;
        }
        if let Some(i) = chosen
            && i != layout
        {
            *out = Out::Layout(i);
        }
    }
}

/// A way for the pages to run: a card with its glyph and name; the chosen one
/// is lit in blue.
fn layout_card(ui: &mut Ui, i: usize, rect: Rect, glyph: Glyph, label: &str, chosen: bool) -> bool {
    let id = ui.make_id(("layout card", i));
    let r = ui.interact(id, rect, Sense::Click);
    let k = pressed(ui.ctx, &r);
    if r.clicked {
        ui.ctx.haptic(Feel::Tap);
    }
    if let Some(n) = ui.access(id, Role::Button, rect) {
        n.label(label);
    }
    let lit = ui.ctx.animate_bool(id.with("lit"), chosen, Tuning::new(0.25, 1.0));
    let ink = ui.surface.text_color();
    let sec = ui.surface.secondary_color();
    let fill = ink.alpha(0.06 + 0.05 * k).lerp(SKY.alpha(0.18), lit);
    let text = ui.layout_text(label, &TextStyle::new(12.5).weight(Weight::Medium).truncate(rect.width() - 6.0));
    ui.painter().fill(rect, 22.0, fill);
    if lit > 0.01 {
        ui.painter().stroke(rect, 22.0, 1.5, SKY.fade(lit));
    }
    icons::draw(ui, rect.center() - vec2(0.0, 12.0), 26.0, glyph, sec.lerp(SKY, lit), 0.0);
    ui.painter().text(vec2(rect.center().x - text.size.x * 0.5, rect.center().y + 14.0), &text, ink.lerp(SKY, lit));
    r.clicked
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

/// A coloured capsule with a word.
fn chip(ui: &mut Ui, at: Vec2, text: &str, color: Color) -> f32 {
    let l = ui.layout_text(text, &TextStyle::new(12.0).weight(Weight::Semibold));
    let r = Rect::from_min_size(at, l.size + vec2(20.0, 8.0));
    ui.painter().fill(r, Corner::Capsule, color.alpha(0.16));
    ui.painter().text(r.min + vec2(10.0, 4.0), &l, color);
    r.width()
}

fn info_body(ui: &mut Ui, info: &DocInfo, title: &str, size: &str, place: Option<&str>) {
    ui.spacing = 0.0;
    let ink = ui.surface.text_color();
    let sec = ui.surface.secondary_color();
    let width = ui.available_width();
    let pdf = info.kind == DocKind::Pdf;

    // The document: a little paper, its name and kind.
    let name = ui.layout_text(title, &TextStyle::new(19.0).weight(Weight::Bold).wrap(width - 90.0).max_lines(3));
    let head = ui.allocate(vec2(width, (name.size.y + 36.0).max(90.0)));
    paper_glyph(ui, Rect::from_min_size(head.min + vec2(4.0, 2.0), vec2(62.0, 82.0)), info.kind.badge());
    let x = head.min.x + 82.0;
    ui.painter().text(vec2(x, head.min.y + 6.0), &name, ink);
    let kind = if pdf && !info.pdf_version.is_empty() {
        format!("{} {}", info.kind.badge(), info.pdf_version)
    } else {
        info.kind.badge().to_string()
    };
    let at = vec2(x, head.min.y + 12.0 + name.size.y);
    let used = chip(ui, at, &kind, TOMATO);
    if info.encrypted {
        chip(ui, at + vec2(used + 6.0, 0.0), "Protected", GRAPE);
    }
    ui.space(12.0);

    // The numbers, as tiles two to a row.
    let mut tiles: Vec<(Glyph, &str, String)> = vec![
        (Glyph::Page, if info.kind == DocKind::Slides { "Slides" } else { "Pages" }, info.pages.len().to_string()),
        (Glyph::Archive, "Size", size.to_string()),
    ];
    if let Some(p) = info.pages.first() {
        tiles.push((Glyph::Crop, "Page size", page_size_name(p.width, p.height)));
    }
    if let Some(p) = place {
        tiles.push((Glyph::Folder, "Where", p.to_string()));
    }
    tile_rows(ui, &tiles);

    // What the file says about itself.
    let about: Vec<(&str, String)> = [
        ("Title", info.title.clone()),
        ("Author", info.author.clone()),
        ("Subject", info.subject.clone()),
        ("Keywords", info.keywords.clone()),
        ("Creator", info.creator.clone()),
        ("Producer", info.producer.as_deref().map(|p| made_by(p).to_string())),
        ("Read only", info.read_only.clone()),
    ]
    .into_iter()
    .filter_map(|(k, v)| v.filter(|v| !v.trim().is_empty()).map(|v| (k, v)))
    .collect();
    if !about.is_empty() {
        ui.space(18.0);
        ui.styled_text("ABOUT", TextStyle::new(11.5).weight(Weight::Bold), sec);
        ui.space(6.0);
        let value_w = width * 0.6 - 16.0;
        let layouts: Vec<_> = about
            .iter()
            .map(|(k, v)| {
                (
                    ui.layout_text(k, &TextStyle::new(13.0).weight(Weight::Medium)),
                    ui.layout_text(v, &TextStyle::new(14.0).wrap(value_w).max_lines(4).align(TextAlign::Right)),
                )
            })
            .collect();
        let total: f32 = layouts.iter().map(|(_, v)| v.size.y + 22.0).sum();
        let card = ui.allocate(vec2(width, total));
        ui.painter().fill(card, 20.0, ink.alpha(0.05));
        let mut y = card.min.y;
        for (i, (k, v)) in layouts.iter().enumerate() {
            if i > 0 {
                let line = Rect::from_min_size(vec2(card.min.x + 16.0, y), vec2(width - 16.0, 1.0));
                ui.painter().fill(line, 0.0, ink.alpha(0.07));
            }
            ui.painter().text(vec2(card.min.x + 16.0, y + 11.0), k, sec);
            ui.painter().text(vec2(card.max.x - 16.0 - v.size.x, y + 11.0), v, ink);
            y += v.size.y + 22.0;
        }
    }

    // Yes or no facts.
    ui.space(16.0);
    let mut facts = vec![(Glyph::Lock, "Protected", info.encrypted)];
    if pdf {
        facts.push((Glyph::Signature, "Signed", info.signed));
        facts.push((Glyph::Info, "Accessible", info.tagged));
    }
    let gap = 8.0;
    let cell = (width - gap * (facts.len() as f32 - 1.0)) / facts.len() as f32;
    let row = ui.allocate(vec2(width, 68.0));
    for (i, (glyph, label, on)) in facts.into_iter().enumerate() {
        let r = Rect::from_min_size(row.min + vec2((cell + gap) * i as f32, 0.0), vec2(cell, 68.0));
        let tint = if on { MINT } else { sec };
        ui.painter().fill(r, 18.0, if on { MINT.alpha(0.14) } else { ink.alpha(0.04) });
        icons::draw(ui, r.center() - vec2(0.0, 12.0), 22.0, glyph, tint, 0.0);
        let badge = Rect::from_center_size(r.center() - vec2(-12.0, 4.0), Vec2::splat(13.0));
        ui.painter().fill(badge, Corner::Capsule, if on { MINT } else { sec.fade(0.5) });
        if on {
            icons::draw(ui, badge.center(), 10.0, Glyph::Check, Color::WHITE, 0.0);
        } else {
            ui.painter().fill(Rect::from_center_size(badge.center(), vec2(6.0, 1.5)), 0.0, Color::WHITE);
        }
        let l = ui.layout_text(label, &TextStyle::new(12.0));
        ui.painter().text(vec2(r.center().x - l.size.x * 0.5, r.max.y - 22.0), &l, if on { ink } else { sec });
    }
    if pdf && (info.fields > 0 || info.attachments > 0) {
        ui.space(8.0);
        let mut tiles = Vec::new();
        if info.fields > 0 {
            tiles.push((Glyph::FilePen, "Form fields", info.fields.to_string()));
        }
        if info.attachments > 0 {
            tiles.push((Glyph::Paperclip, "Attachments", info.attachments.to_string()));
        }
        tile_rows(ui, &tiles);
    }
    ui.space(14.0);
}

/// Tiles of a number about the document, two to a row.
fn tile_rows(ui: &mut Ui, tiles: &[(Glyph, &str, String)]) {
    let ink = ui.surface.text_color();
    let sec = ui.surface.secondary_color();
    let width = ui.available_width();
    let cell = (width - 8.0) / 2.0;
    for (n, pair) in tiles.chunks(2).enumerate() {
        if n > 0 {
            ui.space(8.0);
        }
        let laid: Vec<_> = pair
            .iter()
            .map(|(_, _, v)| ui.layout_text(v, &TextStyle::new(16.0).weight(Weight::Semibold).wrap(cell - 28.0).max_lines(2)))
            .collect();
        let h = 50.0 + laid.iter().map(|l| l.size.y).fold(0.0, f32::max);
        let row = ui.allocate(vec2(width, h));
        for (i, ((glyph, label, _), value)) in pair.iter().zip(&laid).enumerate() {
            let r = Rect::from_min_size(row.min + vec2((cell + 8.0) * i as f32, 0.0), vec2(cell, h));
            ui.painter().fill(r, 20.0, ink.alpha(0.05));
            icons::draw(ui, r.min + vec2(21.0, 21.0), 15.0, *glyph, sec, 0.0);
            let l = ui.layout_text(label, &TextStyle::new(12.0).truncate(cell - 40.0));
            ui.painter().text(vec2(r.min.x + 34.0, r.min.y + 21.0 - l.size.y * 0.5), &l, sec);
            ui.painter().text(vec2(r.min.x + 14.0, r.min.y + 36.0), value, ink);
        }
    }
}

/// A document as a little paper with grey lines and a red corner.
fn paper_glyph(ui: &mut Ui, rect: Rect, badge: &str) {
    ui.painter().shadow(rect, 8.0, 8.0, Color::black(0.16));
    ui.painter().fill(rect, 8.0, Color::WHITE);
    for k in 0..5 {
        let w = (rect.width() - 16.0) * if k == 4 { 0.6 } else { 1.0 };
        let line = Rect::from_min_size(rect.min + vec2(8.0, 12.0 + k as f32 * 8.0), vec2(w, 3.0));
        ui.painter().fill(line, Corner::Capsule, Color::black(0.14));
    }
    let l = ui.layout_text(badge, &TextStyle::new(9.0).weight(Weight::Bold));
    let r = Rect::from_min_size(rect.max - l.size - vec2(12.0, 10.0), l.size + vec2(8.0, 4.0));
    ui.painter().fill(r, 4.0, TOMATO);
    ui.painter().text(r.min + vec2(4.0, 2.0), &l, Color::WHITE);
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
