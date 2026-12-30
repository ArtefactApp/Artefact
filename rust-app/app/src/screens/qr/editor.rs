//! The editor under a code: its picture, how it looks (ink and paper, rounded
//! modules, frame, logo, caption, size), and what comes out of it: a PNG, a
//! PDF at a size in millimetres, or the code stamped into a page of one of
//! the app's PDFs. The Kotlin app's `QrEditor.kt`.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rust_glass::prelude::*;

use super::art::{self, Art, Logo, Style};
use super::export;
use crate::backend::{DocId, Fetch, PxRect, Scale, Ticket, TileKey};
use crate::host;
use crate::kit::chips;
use crate::mock::{Data, DocKind};

/// The sizes of the picture, in pixels.
pub const SIZES: [usize; 3] = [512, 768, 1536];
/// The inks of the presets (black, blue, green), on white paper.
pub const INKS: [(&str, u32); 3] = [("Black", 0x17212B), ("Blue", 0x17477C), ("Green", 0x19523D)];
/// The side of the picture on the screen, in pixels.
const SHOWN: usize = 512;
const PLATE_MAX: f32 = 260.0;

const RETRY: &str = "This style may not read. Try another ink or paper.";

#[cfg(not(target_os = "android"))]
static LOGO: Mutex<Option<Option<PathBuf>>> = Mutex::new(None);

/// The code being put in a PDF.
struct Stamp {
    doc: DocId,
    page: u32,
    width: f32,
    at: (f32, f32),
    stage: Stage,
    png: PathBuf,
    out: PathBuf,
    /// What the code holds, to check it reads once drawn on the page.
    content: String,
    /// Where the code is on the page (points from the top left) and how it is drawn to check it.
    rect: [f32; 4],
    scale: f32,
    key: Option<TileKey>,
}

enum Stage {
    Info,
    Add(Ticket),
    /// The page is drawn back and the code read from it.
    Render,
    Save(Ticket),
}

#[derive(Default)]
pub struct Editor {
    pub style: Style,
    pub resolution: usize,
    shown: Option<(String, Style)>,
    art: Option<Art>,
    image: Option<ImageId>,
    reads: bool,
    invalid: bool,
    ink_hex: String,
    paper_hex: String,
    mm: String,
    page: String,
    x: f32,
    y: f32,
    logo_pending: bool,
    stamp: Option<Stamp>,
    pub choosing_doc: bool,
}

impl Editor {
    /// Starts on `style` for a new code.
    pub fn open(&mut self, mut style: Style) {
        style.hydrate();
        self.set_style(style);
        self.resolution = 768;
        self.mm = "40".into();
        self.page = "1".into();
        (self.x, self.y) = (0.5, 0.5);
        self.shown = None;
    }

    pub fn set_style(&mut self, style: Style) {
        self.ink_hex = format!("{:06X}", style.ink);
        self.paper_hex = format!("{:06X}", style.paper);
        self.style = style;
    }

    /// Whether the picture was checked to read back.
    pub fn reads(&self) -> bool {
        self.reads
    }

    /// Whether something is writing a file.
    pub fn busy(&self) -> bool {
        self.stamp.is_some()
    }

    /// Draws the picture again when the code or its style changed.
    fn refresh(&mut self, ctx: &mut Context, content: &str) {
        if self.shown.as_ref().is_some_and(|(c, s)| c == content && *s == self.style) {
            return;
        }
        self.shown = Some((content.to_string(), self.style.clone()));
        self.art = art::artwork(content, &self.style, SHOWN);
        self.invalid = self.art.is_none();
        self.reads = self.art.as_ref().is_some_and(|a| a.reads_as(content));
        if let Some(a) = &self.art {
            match self.image {
                Some(id) => ctx.update_image(id, a.w as u32, a.h as u32, a.rgba.clone()),
                None => self.image = Some(ctx.add_dynamic_image(a.w as u32, a.h as u32, a.rgba.clone())),
            }
        }
    }

    fn poll_logo(&mut self, ctx: &mut Context, dir: Option<&Path>) {
        if !self.logo_pending {
            return;
        }
        #[cfg(target_os = "android")]
        if let Some(p) = host::take_picked() {
            self.logo_pending = false;
            match p {
                host::Picked::Image { w, h, rgba } => self.style.set_logo(Logo::new(w, h, &rgba), dir),
                host::Picked::Cancelled => {}
                host::Picked::Failed => ctx.toast(Some(Icon::Warning), "Couldn\u{2019}t read this image."),
            }
        }
        #[cfg(not(target_os = "android"))]
        if let Some(path) = LOGO.lock().unwrap_or_else(|e| e.into_inner()).take() {
            self.logo_pending = false;
            if let Some(path) = path {
                match image::open(&path) {
                    Ok(img) => {
                        let rgba = img.to_rgba8();
                        self.style.set_logo(Logo::new(rgba.width() as usize, rgba.height() as usize, rgba.as_raw()), dir);
                    }
                    Err(_) => ctx.toast(Some(Icon::Warning), "Couldn\u{2019}t read this image."),
                }
            }
        }
        let _ = (ctx, dir);
    }

    fn pick_logo(&mut self, ctx: &mut Context) {
        self.logo_pending = true;
        #[cfg(target_os = "android")]
        host::pick_image(ctx);
        #[cfg(not(target_os = "android"))]
        {
            let waker = ctx.waker();
            std::thread::spawn(move || {
                rust_glass::worker_thread();
                let path = rfd::FileDialog::new()
                    .add_filter("Pictures", &["jpg", "jpeg", "png"])
                    .pick_file();
                *LOGO.lock().unwrap_or_else(|e| e.into_inner()) = Some(path);
                if let Some(w) = waker {
                    w.wake();
                }
            });
        }
    }

    /// The picture at the chosen size, checked to read; says so when it does not.
    fn export_art(&self, ctx: &mut Context, content: &str) -> Option<Art> {
        let art = art::artwork(content, &self.style, self.resolution).filter(|a| a.reads_as(content));
        if art.is_none() {
            ctx.haptic(Feel::Reject);
            ctx.toast(Some(Icon::Warning), RETRY);
        }
        art
    }
}

/// Where files for the share sheet go.
pub fn share_dir(data: &Data) -> PathBuf {
    let dir = data.data_dir.clone().unwrap_or_else(std::env::temp_dir).join("share");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// A name in `dir` that is not taken: `qr-code.png`, `qr-code (2).png`.
fn free(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let first = dir.join(format!("{stem}.{ext}"));
    if !first.exists() {
        return first;
    }
    (2..1000).map(|n| dir.join(format!("{stem} ({n}).{ext}"))).find(|p| !p.exists()).unwrap_or(first)
}

/// Hands a finished file over: the share sheet on Android (it can save to
/// Files or send it on), the Downloads folder on a desktop.
pub fn deliver(ctx: &mut Context, file: &Path, mime: &str) {
    if host::ANDROID {
        host::share(ctx, file, mime, "");
        return;
    }
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from);
    let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let done = home.map(|h| h.join("Downloads")).and_then(|dir| {
        std::fs::create_dir_all(&dir).ok()?;
        let stem = file.file_stem()?.to_string_lossy().into_owned();
        let ext = file.extension()?.to_string_lossy().into_owned();
        let to = free(&dir, &stem, &ext);
        std::fs::copy(file, &to).ok().map(|_| to)
    });
    match done {
        Some(to) => {
            let shown = to.file_name().map_or(name, |n| n.to_string_lossy().into_owned());
            ctx.toast(Some(Icon::Check), &format!("Saved {shown} to Downloads"));
        }
        None => ctx.toast(Some(Icon::Warning), "Couldn\u{2019}t save the file."),
    }
}

/// What the editor's buttons asked for, for the page to act on.
#[derive(Default)]
pub struct Asked {
    pub save_code: bool,
    pub save_design: bool,
    pub choose_design: bool,
}

/// Draws the editor into `ui` for `content`.
pub fn show(ed: &mut Editor, ui: &mut Ui, data: &mut Data, content: &str) -> Asked {
    let mut asked = Asked::default();
    let dir = data.data_dir.clone();
    ed.poll_logo(ui.ctx, dir.as_deref());
    ed.refresh(ui.ctx, content);
    work(ed, ui.ctx, data);
    let w = ui.available_width();
    let ink = ui.surface.text_color();
    let soft = ui.surface.secondary_color();

    // Choose a design.
    if ui.add(Button::new("Choose design").icon(Icon::Layers).width(w)).clicked {
        asked.choose_design = true;
    }
    ui.space(2.0);

    // The picture.
    if let (Some(a), Some(id)) = (&ed.art, ed.image) {
        let side = w.min(PLATE_MAX);
        let slot = ui.allocate(vec2(w, side * a.h as f32 / a.w as f32));
        let plate = Rect::from_min_size(vec2(slot.center().x - side * 0.5, slot.min.y), vec2(side, slot.height()));
        ui.painter().shadow(plate.translate(vec2(0.0, 2.0)), 22.0, 14.0, Color::black(0.12));
        ui.painter().image(plate, 22.0, id, Rect { min: vec2(0.0, 0.0), max: vec2(1.0, 1.0) }, Color::WHITE);
    } else {
        ui.space(12.0);
        ui.secondary("This style can\u{2019}t be drawn. Pick a darker ink on a lighter paper.");
    }
    let (icon, text, c) = if ed.reads {
        (Icon::Check, crate::i18n::tr("qr_pass"), Color::GREEN)
    } else {
        (Icon::Warning, RETRY, Color::ORANGE)
    };
    ui.space(4.0);
    let l = ui.layout_text(text, &TextStyle::new(14.0).weight(Weight::Medium).truncate(w - 30.0));
    let r = ui.allocate(vec2(w, 22.0));
    let x = r.center().x - (24.0 + l.size.x) * 0.5;
    ui.painter().icon(vec2(x + 9.0, r.center().y), 16.0, icon, c);
    ui.painter().text(vec2(x + 24.0, r.center().y - l.size.y * 0.5), &l, c);
    let held = ui.layout_text(&content.replace(['\r', '\n'], " "), &TextStyle::new(13.0).truncate(w));
    let r = ui.allocate(vec2(w, held.size.y + 2.0));
    ui.painter().text(vec2(r.center().x - held.size.x * 0.5, r.min.y), &held, soft);

    // Appearance.
    ui.space(10.0);
    ui.secondary(crate::i18n::tr("qr_appearance"));
    let row = ui.allocate(vec2(w, 40.0));
    let (dot, gap) = (30.0, 18.0);
    let total = INKS.len() as f32 * dot + (INKS.len() - 1) as f32 * gap;
    for (i, (name, hex)) in INKS.iter().enumerate() {
        let c = vec2(row.center().x - total * 0.5 + dot * 0.5 + i as f32 * (dot + gap), row.center().y);
        let cell = Rect::from_center_size(c, Vec2::splat(40.0));
        let r = ui.interact(ui.make_id(("qr ink", i)), cell, Sense::Click);
        let on = ed.style.ink == *hex && ed.style.paper == 0xFFFFFF;
        let t = ui.ctx.animate_bool(ui.make_id(("qr ink on", i)), on, Tuning::new(0.3, 0.9));
        ui.painter().fill(Rect::from_center_size(c, Vec2::splat(dot)), Corner::Capsule, Color::hex(*hex));
        ui.painter().stroke(
            Rect::from_center_size(c, Vec2::splat(dot + 8.0)),
            Corner::Capsule,
            2.0,
            ink.fade(0.55 * rust_glass::geometry::smoothstep(0.0, 1.0, t)),
        );
        if let Some(n) = ui.access(r.id, rust_glass::accessibility::Role::Button, cell) {
            n.label(*name);
        }
        if r.clicked {
            let mut s = ed.style.clone();
            (s.ink, s.paper) = (*hex, 0xFFFFFF);
            ed.set_style(s);
            ui.ctx.haptic(Feel::Tap);
        }
    }
    let each = (w - 10.0) / 2.0;
    ui.spacing = 10.0;
    ui.horizontal(|ui| {
        for (text, hint, slot) in [(&mut ed.ink_hex, "Ink (hex)", 0), (&mut ed.paper_hex, "Paper (hex)", 1)] {
            ui.add(TextEdit::new(text).hint(hint).width(each));
            text.retain(|c| c.is_ascii_hexdigit() || c == '#');
            let hex = text.trim_start_matches('#').to_string();
            if let Some(v) = art::parse_hex(&hex) {
                if slot == 0 && v != ed.style.ink {
                    ed.style.ink = v;
                } else if slot == 1 && v != ed.style.paper {
                    ed.style.paper = v;
                }
            }
        }
    });
    if !art::legible(ed.style.ink, ed.style.paper) {
        ui.styled_text("The ink must be darker than the paper, with a contrast of at least 4.5.", TextStyle::new(13.0), Color::ORANGE);
    }
    ui.spacing = 8.0;
    ui.horizontal(|ui| {
        let (a, b) = (ed.style.rounded, ed.style.frame);
        if chips::add(ui, ui.make_id("qr chip rounded"), "Rounded", a, false).clicked {
            ed.style.rounded = !a;
        }
        if chips::add(ui, ui.make_id("qr chip frame"), crate::i18n::tr("qr_frame"), b, false).clicked {
            ed.style.frame = !b;
        }
        let label = if ed.style.logo.is_some() { "Change logo" } else { "Logo" };
        if chips::add(ui, ui.make_id("qr chip logo"), label, ed.style.logo.is_some(), false).clicked {
            ed.pick_logo(ui.ctx);
        }
    });
    if ed.style.logo.is_some() && ui.add(Button::new("Remove logo").width(w)).clicked {
        ed.style.set_logo(None, None);
    }
    let mut caption = ed.style.caption.clone();
    ui.add(TextEdit::new(&mut caption).hint("Caption under the code").width(w));
    ed.style.caption = caption.chars().take(100).collect();
    ui.spacing = 8.0;
    ui.horizontal(|ui| {
        for px in SIZES {
            if chips::add(ui, ui.make_id(("qr size", px)), &format!("{px} px"), ed.resolution == px, false).clicked {
                ed.resolution = px;
            }
        }
    });

    // Output.
    ui.space(10.0);
    ui.secondary("Save and share");
    let each = (w - 10.0) / 2.0;
    ui.spacing = 10.0;
    let ready = ed.reads && !ed.busy();
    let (mut png, mut share, mut code, mut design) = (false, false, false, false);
    ui.horizontal(|ui| {
        png = ui.add_enabled(ready, |ui| ui.add(Button::new("Save image").icon(Icon::Download).width(each))).clicked;
        share = ui.add_enabled(ready, |ui| ui.add(Button::new(crate::i18n::tr("common_share")).icon(Icon::Share).width(each))).clicked;
    });
    ui.horizontal(|ui| {
        code = ui.add_enabled(ready, |ui| ui.add(Button::new("Save to library").prominent().width(each))).clicked;
        design = ui.add_enabled(ready, |ui| ui.add(Button::new(crate::i18n::tr("qr_save_design")).width(each))).clicked;
    });
    asked.save_code = code;
    asked.save_design = design;
    if png || share {
        if let Some(png_bytes) = ed.export_art(ui.ctx, content).and_then(|a| a.png()) {
            let file = free(&share_dir(data), "qr-code", "png");
            if std::fs::write(&file, png_bytes).is_ok() {
                ui.ctx.haptic(Feel::Confirm);
                if png {
                    host::save_image(ui.ctx, &file, "qr-code.png");
                } else {
                    host::share(ui.ctx, &file, "image/png", if host::ANDROID { "" } else { content });
                }
            } else {
                ui.ctx.toast(Some(Icon::Warning), "Couldn\u{2019}t save the image.");
            }
        }
    }

    // PDF.
    ui.space(6.0);
    ui.secondary(crate::i18n::tr("format_pdf"));
    let mm = ed.mm.trim().parse::<f32>().ok().filter(|v| (10.0..=180.0).contains(v));
    ui.add(TextEdit::new(&mut ed.mm).hint("Size on paper (mm, 10 to 180)").width(w));
    ed.mm.retain(|c| c.is_ascii_digit() || c == '.');
    ed.mm.truncate(5);
    if ui.add_enabled(ready && mm.is_some(), |ui| ui.add(Button::new(crate::i18n::tr("mindmap_save_pdf")).icon(Icon::Download).width(w))).clicked
        && let (Some(mm), Some(a)) = (mm, ed.export_art(ui.ctx, content))
    {
        let slot = export::print_slot(&a, export::points(mm));
        match export::pdf(&[vec![(&a, slot)]]) {
            Some(bytes) => {
                let file = free(&share_dir(data), "qr-code", "pdf");
                if std::fs::write(&file, bytes).is_ok() {
                    ui.ctx.haptic(Feel::Confirm);
                    deliver(ui.ctx, &file, "application/pdf");
                } else {
                    ui.ctx.toast(Some(Icon::Warning), "Couldn\u{2019}t save the PDF.");
                }
            }
            None => ui.ctx.toast(Some(Icon::Warning), "Couldn\u{2019}t make the PDF."),
        }
    }
    ui.space(4.0);
    ui.styled_text("Put the code on a page of one of your PDFs", TextStyle::new(14.0), ink);
    let mut page = std::mem::take(&mut ed.page);
    ui.add(TextEdit::new(&mut page).hint("Page number").width(w));
    page.retain(|c| c.is_ascii_digit());
    page.truncate(6);
    ed.page = page;
    for (label, value) in [("Across", &mut ed.x), ("Down", &mut ed.y)] {
        ui.styled_text(&format!("{label}: {}%", (*value * 100.0).round() as i32), TextStyle::new(13.0), soft);
        let slot = ui.allocate(vec2(w, 32.0));
        ui.in_rect(("qr place", label), slot, |ui| {
            ui.add(Slider::new(value, 0.0..=1.0).width(w));
        });
    }
    let page_ok = ed.page.parse::<u32>().is_ok_and(|p| p > 0);
    if ui
        .add_enabled(ready && mm.is_some() && page_ok, |ui| ui.add(Button::new("Put it in a PDF").icon(Icon::Plus).width(w)))
        .clicked
    {
        ed.choosing_doc = true;
    }
    asked
}

/// The PDFs to choose from.
pub fn pdfs(data: &mut Data) -> Vec<(DocId, String)> {
    data.documents.iter().filter(|d| d.kind == DocKind::Pdf).map(|d| (d.id, d.name.clone())).collect()
}

/// Starts stamping the code into `doc` (called when a document was chosen).
pub fn stamp_into(ed: &mut Editor, ctx: &mut Context, data: &mut Data, doc: DocId, content: &str) {
    let (Some(mm), Ok(page)) = (ed.mm.trim().parse::<f32>().ok(), ed.page.parse::<u32>()) else { return };
    let Some(art) = ed.export_art(ctx, content) else { return };
    let dir = share_dir(data);
    let png = free(&dir, "qr-stamp", "png");
    if art.png().is_none_or(|b| std::fs::write(&png, b).is_err()) {
        ctx.toast(Some(Icon::Warning), "Couldn\u{2019}t make the picture.");
        return;
    }
    let out = free(&dir, "qr-copy", "pdf");
    ed.stamp = Some(Stamp { doc, page, width: export::points(mm), at: (ed.x, ed.y), stage: Stage::Info, png, out, content: content.to_string(), rect: [0.0; 4], scale: 1.0, key: None });
    let _ = data;
    ctx.request_repaint();
}

/// Moves a stamp on: the document's info, the picture added, a copy saved.
fn work(ed: &mut Editor, ctx: &mut Context, data: &mut Data) {
    let Some(mut s) = ed.stamp.take() else { return };
    let ratio = ed.art.as_ref().map_or(1.0, |a| a.h as f32 / a.w as f32);
    let fail = |ctx: &mut Context, data: &mut Data, s: &Stamp, text: &str| {
        let _ = data.backend.close(s.doc, true);
        let _ = std::fs::remove_file(&s.png);
        ctx.haptic(Feel::Reject);
        ctx.toast(Some(Icon::Warning), text);
    };
    match s.stage {
        Stage::Info => match data.backend.info(s.doc) {
            Fetch::Pending => {}
            Fetch::Failed(_) => return fail(ctx, data, &s, "Couldn\u{2019}t open that document."),
            Fetch::Ready(info) => {
                let Some(bounds) = info.pages.get(s.page as usize - 1).filter(|_| info.read_only.is_none()) else {
                    return fail(ctx, data, &s, "That page can\u{2019}t take the code.");
                };
                let h = s.width * ratio;
                if s.width > bounds.width || h > bounds.height {
                    return fail(ctx, data, &s, "The code is bigger than the page.");
                }
                let (x, y) = ((bounds.width - s.width) * s.at.0, (bounds.height - h) * s.at.1);
                let args = serde_json::json!({
                    "page": s.page, "path": s.png.to_string_lossy(), "rect": [x, y, x + s.width, y + h],
                });
                s.rect = [x, y, s.width, h];
                s.stage = Stage::Add(data.backend.tool(s.doc, "page_add_image", &args.to_string()));
            }
        },
        Stage::Add(t) => match data.backend.take_done(t) {
            None => {}
            Some(Err(_)) => return fail(ctx, data, &s, "Couldn\u{2019}t put the code on the page."),
            Some(Ok(_)) => {
                s.scale = (720.0 / s.width).min(8.0);
                s.stage = Stage::Render;
            }
        },
        Stage::Render => {
            let Fetch::Ready(info) = data.backend.info(s.doc) else {
                return fail(ctx, data, &s, "Couldn\u{2019}t check the code on the page.");
            };
            let key = match s.key {
                Some(k) => k,
                None => {
                    let [x, y, w, h] = s.rect;
                    let rect = PxRect {
                        x: (x * s.scale).floor() as u32,
                        y: (y * s.scale).floor() as u32,
                        width: (w * s.scale).ceil() as u32,
                        height: (h * s.scale).ceil() as u32,
                    };
                    let k = TileKey {
                        page: s.page - 1,
                        scale: Scale::new(s.scale),
                        rect: Some(rect),
                        generation: info.generation,
                    };
                    s.key = Some(k);
                    k
                }
            };
            data.backend.request_tiles(s.doc, &[key]);
            if let Some((_, tile)) = data.backend.take_tiles(s.doc).into_iter().find(|(k, _)| *k == key) {
                let read = tile.ok().and_then(|img| {
                    let luma: Vec<u8> = img
                        .rgba
                        .chunks_exact(4)
                        .map(|p| ((p[0] as u32 * 299 + p[1] as u32 * 587 + p[2] as u32 * 114) / 1000) as u8)
                        .collect();
                    crate::kit::qr::decode_luma(img.width as usize, img.height as usize, &luma)
                });
                if read.as_deref() == Some(s.content.as_str()) {
                    s.stage = Stage::Save(data.backend.save_as(s.doc, &s.out));
                } else {
                    return fail(ctx, data, &s, "The code did not read on the page. Try another style.");
                }
            }
        }
        Stage::Save(t) => match data.backend.take_done(t) {
            None => {}
            Some(Err(_)) => return fail(ctx, data, &s, "Couldn\u{2019}t save the copy."),
            Some(Ok(_)) => {
                let _ = data.backend.close(s.doc, true);
                let _ = std::fs::remove_file(&s.png);
                ctx.haptic(Feel::Confirm);
                deliver(ctx, &s.out, "application/pdf");
                return;
            }
        },
    }
    ed.stamp = Some(s);
    ctx.request_repaint();
}
