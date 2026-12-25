//! Digital signatures: dragging a box where the signature goes, signing with
//! a digital ID (the screen with the ID, the look, the reason and the
//! password), creating an ID, and the sheet that lists and checks the
//! signatures of the document. Signing here is the mock's: the host decides.

use rust_glass::path::{Path, Stroke};
use rust_glass::prelude::*;
use rust_glass::widgets::dialog::{alert, modal, sheet};
use rust_glass::widgets::press::flat_press;

use super::glyph::{self, Mark};
use super::host::{EditHost, PageMap};
use super::layers::Ev;
use super::model::*;
use super::paint::status_color;
use super::screen::{self, Header};
use super::{Annotator, Chrome, Goto, Tool};

/// The state of digital signing.
#[derive(Default)]
pub(super) struct Cert {
    /// The box is being dragged out.
    pub placing: bool,
    pub drag: Option<(usize, Vec2, Vec2)>,
    pub sign: Option<SignScreen>,
    pub create: Option<CreateScreen>,
    pub sheet: bool,
    expanded: Option<usize>,
    /// An empty signature field was tapped: its name.
    pub field_choice: Option<String>,
    remove: Option<usize>,
}

/// Where a signature goes.
#[derive(Clone, Debug)]
pub(super) struct Target {
    pub field: Option<String>,
    pub page: usize,
    pub rect: Rect,
}

/// The screen that signs.
#[derive(Clone, Debug)]
pub(super) struct SignScreen {
    pub id: usize,
    pub look: usize,
    pub reason: String,
    pub location: String,
    pub password: String,
    pub error: Option<String>,
    pub target: Target,
    pub open: bool,
    /// Signing is under way.
    pub busy: bool,
    /// A digital ID file the picker returned, and its password.
    pub adding: Option<std::path::PathBuf>,
    pub add_pw: String,
    pub picking: bool,
}

/// The screen that makes an ID.
#[derive(Clone, Debug, Default)]
pub(super) struct CreateScreen {
    pub name: String,
    pub email: String,
    pub organisation: String,
    pub password: String,
    pub again: String,
    pub open: bool,
}

/// The size of a box a tap makes, and the least a dragged one is.
const TAP_BOX: Vec2 = vec2(180.0, 54.0);
const MIN_BOX: Vec2 = vec2(40.0, 16.0);

/// `from` and `to`, page points, as a box held inside the page; a small one
/// (or a tap) becomes the default box centred there.
pub fn fit_box(from: Vec2, to: Vec2, page: Vec2) -> Rect {
    let (lo, hi) = (from.min(to), from.max(to));
    let size = hi - lo;
    let mut r = if size.x < MIN_BOX.x || size.y < MIN_BOX.y {
        Rect::from_center_size((from + to) * 0.5, TAP_BOX)
    } else {
        Rect { min: lo, max: hi }
    };
    let (w, h) = (r.width().min(page.x), r.height().min(page.y));
    r.min = vec2(r.min.x.clamp(0.0, (page.x - w).max(0.0)), r.min.y.clamp(0.0, (page.y - h).max(0.0)));
    r.max = r.min + vec2(w, h);
    r
}

impl Annotator {
    /// Opens the Signatures sheet.
    pub fn open_signatures(&mut self) {
        self.cert.sheet = true;
    }

    pub(super) fn sign_field_tapped(&mut self, f: &Field) {
        if f.signed {
            self.cert.sheet = true;
            self.cert.expanded = None;
        } else {
            self.cert.field_choice = Some(f.name.clone());
        }
    }

    /// "Sign with a digital ID" started from the sign panel or the menu of
    /// More: enter Fill & Sign if need be, and drag a box.
    pub(super) fn start_cert_placing(&mut self, ctx: &mut Context, host: &mut dyn EditHost) {
        if let Some(why) = host.read_only() {
            let _ = why;
            ctx.toast(Some(Icon::Warning), "This document can't be changed, so it can't be signed.");
            return;
        }
        if self.tool != Some(Tool::FillSign) {
            self.queued_tool_set(Tool::FillSign);
        }
        self.fill.sign_panel = false;
        self.selected = None;
        self.cert.placing = true;
    }

    /// The finger while the box is being dragged out. Returns `true` while
    /// placing, which takes every touch.
    pub(super) fn cert_event(
        &mut self,
        ev: Ev,
        ui: &mut Ui,
        map: &dyn PageMap,
        host: &mut dyn EditHost,
    ) -> bool {
        if !self.cert.placing {
            return false;
        }
        match ev {
            Ev::Down(at) => {
                if let Some(page) = map.page_at(at) {
                    let p = map.to_page(page, at);
                    self.cert.drag = Some((page, p, p));
                }
            }
            Ev::Move(at) => {
                if let Some((page, _, to)) = &mut self.cert.drag {
                    *to = map.clamp_to_page(*page, at);
                }
            }
            Ev::Up(at, _) => {
                if let Some((page, from, _)) = self.cert.drag.take() {
                    let to = map.clamp_to_page(page, at);
                    let rect = fit_box(from, to, map.page_size(page));
                    self.cert.placing = false;
                    self.open_sign_screen(host, Target { field: None, page, rect });
                }
            }
            Ev::Cancel => self.cert.drag = None,
        }
        let _ = ui;
        true
    }

    /// The box while it is dragged.
    pub(super) fn cert_overlay(&mut self, ui: &mut Ui, map: &dyn PageMap) {
        let Some((page, a, b)) = self.cert.drag else { return };
        let r = map.rect_to_screen(page, Rect { min: a.min(b), max: a.max(b) });
        let accent = ui.ctx.theme.accent;
        let mut p = ui.painter();
        p.fill(r, 2.0, accent.alpha(0.12));
        let mut path = Path::new();
        path.rect(r);
        p.stroke_path(&path, &Stroke::new(2.0).dash(&[6.0, 4.0], 0.0), accent);
    }

    fn open_sign_screen(&mut self, host: &mut dyn EditHost, target: Target) {
        let ids = host.digital_ids();
        let id = ids.iter().rposition(|i| i.problem.is_none()).unwrap_or(0);
        self.cert.sign = Some(SignScreen {
            id,
            look: 0,
            reason: String::new(),
            location: String::new(),
            password: String::new(),
            error: None,
            target,
            open: true,
            busy: false,
            adding: None,
            add_pw: String::new(),
            picking: false,
        });
    }

    // ----- the frame

    /// Everything of digital signing above the canvas.
    /// On opening a signed document: whether its signatures hold, with the
    /// details one tap away (Kotlin `announceSignatures`). Looks for a few
    /// seconds while the signatures load; says nothing for a document that
    /// is signed later.
    pub(super) fn announce_signatures(&mut self, ctx: &mut Context, host: &mut dyn EditHost) {
        if ctx.toast_taken("annotate signatures") {
            self.cert.sheet = true;
            self.cert.expanded = None;
        }
        if self.announced {
            return;
        }
        let until = *self.announce_until.get_or_insert(ctx.time + 8.0);
        let sigs = host.signatures();
        if let Some(text) = announce_text(&sigs) {
            self.announced = true;
            ctx.toast_with_action(Some(Icon::Info), text, "Details", "annotate signatures");
        } else if ctx.time > until {
            self.announced = true;
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
    }

    pub(super) fn digital_ui(&mut self, ctx: &mut Context, info: &Chrome, host: &mut dyn EditHost) {
        self.placing_hint(ctx, info);
        self.field_choice_dialog(ctx, host);
        self.sign_screen(ctx, host);
        self.create_screen(ctx, host);
        self.signatures_sheet(ctx, host);
    }

    /// "Drag a box where the signature goes" with Cancel, at the top.
    fn placing_hint(&mut self, ctx: &mut Context, info: &Chrome) {
        let id = Id::new("annotate placing hint");
        let t = ctx.animate_bool(id, self.cert.placing, Tuning::new(0.34, 0.86));
        if t < 0.004 {
            return;
        }
        let w = (info.area.width() - 32.0).min(420.0);
        let rect = Rect::from_min_size(
            vec2(info.area.center().x - w * 0.5, info.area.min.y + 62.0 - (1.0 - t) * 20.0),
            vec2(w, 56.0),
        );
        let layer = ctx.layer(id, Order::Bar);
        ctx.interact(id.with("block"), rect, Rect::EVERYTHING, layer, Sense::Hover);
        let mut g = Glass::new(rect, Corner::Radius(20.0), ctx.theme.thick).presence(t.clamp(0.0, 1.0));
        let a = ctx.prepare_glass(id, &mut g, false);
        ctx.painter(layer, Rect::EVERYTHING).glass(&g);
        let mut ui = Ui::new(ctx, layer, id, rect);
        ui.surface = a.surface();
        ui.opacity = t.clamp(0.0, 1.0);
        let ink = ui.surface.text_color();
        let text =
            ui.layout_text("Drag a box where the signature goes", &TextStyle::new(14.0).wrap(w - 130.0));
        ui.painter().text(vec2(rect.min.x + 16.0, rect.center().y - text.size.y * 0.5), &text, ink);
        let cancel = Rect::from_min_size(vec2(rect.max.x - 100.0, rect.min.y + 8.0), vec2(92.0, 40.0));
        let res = ui.interact(id.with("cancel"), cancel, Sense::Click);
        let accent = ui.ctx.theme.accent;
        let c = ui.layout_text("Cancel", &TextStyle::new(15.0).weight(Weight::Semibold));
        ui.painter().text(cancel.center() - c.size * 0.5, &c, accent.fade(if res.held { 0.6 } else { 1.0 }));
        if res.clicked {
            self.cert.placing = false;
            self.cert.drag = None;
        }
    }

    /// An empty signature field: add your signature, or sign with an ID.
    fn field_choice_dialog(&mut self, ctx: &mut Context, host: &mut dyn EditHost) {
        let id = Id::new("annotate sign field choice");
        let mut open = self.cert.field_choice.is_some();
        let mut pick = None;
        let name = self.cert.field_choice.clone();
        modal(ctx, id, &mut open, 300.0, |ui| {
            for (i, (label, mark)) in
                [("Add your signature", Mark::Signature), ("Sign with a digital ID", Mark::Shield)]
                    .iter()
                    .enumerate()
            {
                let r = ui.allocate(vec2(ui.available_width(), 50.0));
                let res = ui.interact(ui.make_id(("choice", i)), r, Sense::Click);
                let k = flat_press(ui.ctx, &res);
                let ink = ui.surface.text_color();
                let tile = Rect::from_center_size(vec2(r.min.x + 22.0, r.center().y), Vec2::splat(30.0 * k));
                let t = ui.layout_text(label, &TextStyle::new(16.0));
                ui.painter().fill(
                    tile,
                    9.0,
                    if i == 0 { Color::hex(0x9B7CF2) } else { Color::hex(0x5E5CE6) },
                );
                glyph::draw(ui, tile.center(), 17.0, *mark, Color::WHITE);
                ui.painter().text(vec2(tile.max.x + 14.0, r.center().y - t.size.y * 0.5), &t, ink);
                if res.clicked {
                    pick = Some(i);
                }
            }
        });
        if let (Some(i), Some(name)) = (pick, name) {
            self.cert.field_choice = None;
            let fields = host.fields();
            let f = fields.iter().find(|f| f.name == name).cloned();
            if let Some(f) = f {
                if i == 0 {
                    // The signature goes in the middle of the field.
                    self.fill.place_at =
                        Some((f.page, f.rect.center() - vec2(40.0, 10.0), FillKind::Signature));
                    match host.scribble(false) {
                        Some(s) => {
                            let size = self.page_size_of(f.page);
                            self.place_scribble(
                                host,
                                f.page,
                                f.rect.center() - vec2(40.0, 10.0),
                                false,
                                &s,
                                size,
                            );
                            self.fill.place_at = None;
                        }
                        None => self.open_pad(false),
                    }
                } else {
                    self.open_sign_screen(
                        host,
                        Target { field: Some(f.name.clone()), page: f.page, rect: f.rect },
                    );
                }
            }
        } else if !open {
            self.cert.field_choice = None;
        }
    }

    // ----- sign with a digital ID

    fn sign_screen(&mut self, ctx: &mut Context, host: &mut dyn EditHost) {
        let Some(mut s) = self.cert.sign.take() else { return };
        let id = Id::new("annotate sign screen");
        let ids = host.digital_ids();
        let saved = host.scribble(false).is_some();
        let chosen = ids.get(s.id);
        let usable = chosen.is_some_and(|i| i.problem.is_none());
        let header = Header {
            title: "Sign with a digital ID",
            left: "Cancel",
            right: if s.busy { "Signing\u{2026}" } else { "Sign" },
            right_enabled: usable && s.open && !s.busy,
        };
        let mut create = false;
        let mut remove = None;
        if s.picking
            && let Some(picked) = crate::host::take_digital_id()
        {
            s.picking = false;
            s.adding = picked;
            s.add_pw.clear();
        }
        let out = screen::frame(ctx, id, s.open, &header, |ui| {
            ScrollArea::new().id("sign screen").fade(8.0, 16.0).hide_bars().show(ui, |ui| {
                ui.spacing = 6.0;
                section(ui, "Digital ID");
                if ids.is_empty() {
                    note(ui, "You don't have a digital ID yet. Add the .p12 or .pfx file you were given, or create one for yourself.");
                }
                for (i, d) in ids.iter().enumerate() {
                    let r = ui.allocate(vec2(ui.available_width(), 60.0));
                    let res = ui.interact(ui.make_id(("id row", i)), r, Sense::Click);
                    if res.clicked {
                        s.id = i;
                    }
                    let (ink, sec) = (ui.surface.text_color(), ui.surface.secondary_color());
                    let accent = ui.ctx.theme.accent;
                    let who = if d.self_signed { "Self-signed".to_string() } else { format!("Issued by {}", d.issuer) };
                    let until = d.problem.clone().unwrap_or_else(|| format!("Valid until {}", d.valid_until));
                    let name = ui.layout_text(&d.name, &TextStyle::new(16.0).truncate(r.width() - 130.0));
                    let sub = ui.layout_text(&format!("{who} \u{00B7} {until}"), &TextStyle::new(13.0).wrap(r.width() - 130.0));
                    let mut p = ui.painter();
                    let c = vec2(r.min.x + 28.0, r.center().y);
                    let ring = Rect::from_center_size(c, Vec2::splat(22.0));
                    p.stroke(ring, Corner::Capsule, 2.0, if s.id == i { accent } else { sec.fade(0.7) });
                    if s.id == i {
                        p.fill(ring.shrink(5.0), Corner::Capsule, accent);
                    }
                    p.text(vec2(r.min.x + 52.0, r.center().y - (name.size.y + sub.size.y) * 0.5), &name, ink);
                    p.text(vec2(r.min.x + 52.0, r.center().y - (name.size.y + sub.size.y) * 0.5 + name.size.y), &sub, if d.problem.is_some() { Color::hex(0xFF5B4F) } else { sec });
                    let tr = Rect::from_center_size(vec2(r.max.x - 36.0, r.center().y), Vec2::splat(40.0));
                    let tres = ui.interact(ui.make_id(("remove id", i)), tr, Sense::Click);
                    ui.painter().icon(tr.center(), 18.0, Icon::Trash, Color::hex(0xFF5B4F));
                    if tres.clicked {
                        remove = Some(i);
                    }
                }
                if row(ui, "Add a digital ID file", Icon::Folder) {
                    crate::host::pick_digital_id(ui.ctx);
                    s.picking = true;
                }
                if let Some(p) = s.adding.clone() {
                    let file = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    section(ui, &format!("Password of {file}"));
                    ui.padded(vec2(16.0, 0.0), |ui| {
                        ui.add(TextEdit::new(&mut s.add_pw).hint("Password of the file").password());
                    });
                    if row(ui, "Add this digital ID", Icon::Check) {
                        match host.add_id_file(&p, &s.add_pw) {
                            Ok(()) => {
                                s.adding = None;
                                s.add_pw.clear();
                                s.error = None;
                                s.id = ids.len();
                            }
                            Err(e) => s.error = Some(e),
                        }
                    }
                }
                if row(ui, "Create a digital ID", Icon::Plus) {
                    create = true;
                }
                section(ui, "Appearance");
                let before = s.look;
                ui.padded(vec2(16.0, 0.0), |ui| {
                    ui.add(Segmented::new(&mut s.look, &["Name only", "Typed name", "My signature"]).fit());
                });
                if s.look == 2 && !saved {
                    s.look = before.min(1);
                    ui.ctx.toast(Some(Icon::Info), "Make a signature in Fill & Sign first.");
                }
                note(
                    ui,
                    match s.look {
                        0 => "Your name and the date in the box.",
                        1 => "Your name in a script font, with your name and the date beside it.",
                        _ => "Your saved Fill & Sign signature, with your name and the date beside it.",
                    },
                );
                section(ui, "Reason (optional)");
                ui.padded(vec2(16.0, 0.0), |ui| {
                    ui.text_edit(&mut s.reason, "For example: I approve this document");
                });
                section(ui, "Location (optional)");
                ui.padded(vec2(16.0, 0.0), |ui| {
                    ui.text_edit(&mut s.location, "City or place");
                });
                if let Some(d) = ids.get(s.id) {
                    section(ui, &format!("Password for {}", d.name));
                    ui.padded(vec2(16.0, 0.0), |ui| {
                        ui.add(TextEdit::new(&mut s.password).hint("Digital ID password").password());
                    });
                }
                if let Some(e) = &s.error {
                    let c = Color::hex(0xFF5B4F);
                    ui.padded(vec2(20.0, 4.0), |ui| {
                        ui.styled_text(e, TextStyle::new(14.0), c);
                    });
                }
                note(ui, "Signing saves the document. Anyone who opens it can check that it hasn't changed since; changes made after signing are listed with the signature.");
                ui.space(40.0);
            });
        });
        // Remove an ID: asks first.
        if let Some(i) = remove {
            self.cert.remove = Some(i);
        }
        if create {
            self.cert.create = Some(CreateScreen { open: true, ..Default::default() });
        }
        let Some(out) = out else { return };
        if out.left {
            s.open = false;
        }
        if out.right {
            let req = SignRequest {
                id: s.id,
                password: s.password.clone(),
                reason: s.reason.clone(),
                location: s.location.clone(),
                look: match s.look {
                    0 => Look::NameOnly,
                    1 => Look::Typed,
                    _ => Look::Drawn,
                },
                field: s.target.field.clone(),
                page: s.target.page,
                rect: s.target.rect,
            };
            match host.sign(&req) {
                Ok(()) => {
                    s.busy = true;
                    s.error = None;
                }
                Err(e) => s.error = Some(e),
            }
        }
        // The outcome of a signing under way.
        if s.busy {
            ctx.request_repaint_after(std::time::Duration::from_millis(60));
            match host.sign_result() {
                Some(Ok(())) => {
                    s.busy = false;
                    s.open = false;
                    ctx.toast(Some(Icon::Check), "Signed and saved");
                    // Signing leaves Fill & Sign.
                    self.leave(host);
                }
                Some(Err(e)) => {
                    s.busy = false;
                    s.error = Some(e);
                }
                None => {}
            }
        }
        self.remove_id_dialog(ctx, host, &ids, &mut s);
        if s.open || ctx.try_get::<f32>(id.with("rise")).is_some_and(|t| t > 0.004) {
            self.cert.sign = Some(s);
        }
    }

    fn remove_id_dialog(
        &mut self,
        ctx: &mut Context,
        host: &mut dyn EditHost,
        ids: &[DigitalId],
        s: &mut SignScreen,
    ) {
        let id = Id::new("annotate remove id");
        let mut open = self.cert.remove.is_some();
        let name = self.cert.remove.and_then(|i| ids.get(i)).map(|d| d.name.clone()).unwrap_or_default();
        let msg = format!(
            "{name}'s digital ID is removed from Artefact. Documents already signed with it keep their signatures."
        );
        let pick = alert(ctx, id, &mut open, "Remove digital ID?", &msg, &["Cancel", "Remove"]);
        if pick == Some(1)
            && let Some(i) = self.cert.remove
        {
            host.remove_id(i);
            s.id = s.id.saturating_sub(usize::from(s.id >= i && s.id > 0));
        }
        if pick.is_some() || !open {
            self.cert.remove = None;
        }
    }

    fn create_screen(&mut self, ctx: &mut Context, host: &mut dyn EditHost) {
        let Some(mut c) = self.cert.create.take() else { return };
        let id = Id::new("annotate create id");
        let short = !c.password.is_empty() && c.password.chars().count() < 8;
        let mismatch = !c.again.is_empty() && c.again != c.password;
        let ok = !c.name.trim().is_empty() && c.password.chars().count() >= 8 && c.password == c.again;
        let header = Header {
            title: "Create a digital ID",
            left: "Cancel",
            right: "Create",
            right_enabled: ok && c.open,
        };
        let author = self.prefs.author.clone();
        let out = screen::frame(ctx, id, c.open, &header, |ui| {
            ScrollArea::new().id("create id").fade(8.0, 16.0).hide_bars().show(ui, |ui| {
                ui.spacing = 6.0;
                note(ui, "Make a digital ID for yourself. It is self-signed: people who open a document you signed see that it is yours and that it has not changed.");
                section(ui, "Name");
                if c.name.is_empty() && !author.is_empty() && !ui.ctx.try_get::<bool>(id.with("prefilled")).unwrap_or(false) {
                    c.name = author.clone();
                    ui.ctx.set(id.with("prefilled"), true);
                }
                ui.padded(vec2(16.0, 0.0), |ui| ui.text_edit(&mut c.name, "Your name"));
                section(ui, "Email (optional)");
                ui.padded(vec2(16.0, 0.0), |ui| ui.text_edit(&mut c.email, "name@example.com"));
                section(ui, "Organisation (optional)");
                ui.padded(vec2(16.0, 0.0), |ui| ui.text_edit(&mut c.organisation, "Company or organisation"));
                section(ui, "Password");
                ui.padded(vec2(16.0, 0.0), |ui| {
                    ui.add(TextEdit::new(&mut c.password).hint("At least 8 characters").password());
                    ui.space(10.0);
                    ui.add(TextEdit::new(&mut c.again).hint("The password again").password());
                });
                let red = Color::hex(0xFF5B4F);
                if short || mismatch {
                    ui.padded(vec2(20.0, 4.0), |ui| {
                        let text = if short { "The password needs at least 8 characters." } else { "The passwords don't match." };
                        ui.styled_text(text, TextStyle::new(14.0), red);
                    });
                }
                note(ui, "Artefact doesn't keep the password and can't recover it: you type it each time you sign.");
                ui.space(40.0);
            });
        });
        let Some(out) = out else { return };
        if out.left {
            c.open = false;
        }
        if out.right {
            match host.create_id(c.name.trim(), c.email.trim(), c.organisation.trim(), &c.password) {
                Ok(()) => {
                    c.open = false;
                    ctx.toast(Some(Icon::Check), "Digital ID created");
                    // The new one is the last, and chosen.
                    if let Some(s) = &mut self.cert.sign {
                        s.id = host.digital_ids().len().saturating_sub(1);
                    }
                }
                Err(e) => ctx.toast(Some(Icon::Warning), e),
            }
        }
        if c.open || ctx.try_get::<f32>(id.with("rise")).is_some_and(|t| t > 0.004) {
            self.cert.create = Some(c);
        }
    }

    // ----- the signatures of the document

    fn signatures_sheet(&mut self, ctx: &mut Context, host: &mut dyn EditHost) {
        let id = Id::new("annotate signatures sheet");
        let mut open = self.cert.sheet;
        let sigs = host.signatures();
        let mut add = false;
        let mut goto = None;
        let mut trust: Option<(String, bool)> = None;
        let mut sign_field = None;
        let width = (ctx.screen.width() - 16.0).min(560.0);
        let rows = sigs.len().max(1) as f32;
        let extra = if self.cert.expanded.is_some() { 170.0 } else { 0.0 };
        let height =
            (150.0 + 62.0 * rows + extra + 84.0).clamp(280.0, (ctx.screen.height() * 0.85).min(660.0));
        let expanded = &mut self.cert.expanded;
        sheet(ctx, id, &mut open, width, height, |ui| {
            let ink = ui.surface.text_color();
            let h = ui.layout_text("Signatures", &TextStyle::new(20.0).weight(Weight::Semibold));
            let r = ui.allocate(h.size);
            ui.painter().text(r.min, &h, ink);
            ui.space(6.0);
            ScrollArea::new().id("signatures").fade(6.0, 12.0).hide_bars().show(ui, |ui| {
                ui.spacing = 2.0;
                if sigs.is_empty() {
                    note(ui, "This document has no signatures.");
                }
                for (i, s) in sigs.iter().enumerate() {
                    let open = *expanded == Some(i);
                    let r = ui.allocate(vec2(ui.available_width(), 58.0));
                    let res = ui.interact(ui.make_id(("sig row", i)), r, Sense::Click);
                    if res.clicked {
                        *expanded = if open { None } else { Some(i) };
                    }
                    let (label, icon) = match s.status {
                        SigStatus::Unsigned => ("Not signed yet", Icon::Layers),
                        SigStatus::Valid => ("Valid", Icon::Check),
                        SigStatus::Invalid => ("Invalid", Icon::Close),
                        SigStatus::Unknown => ("Signer not verified", Icon::Warning),
                    };
                    let color = if s.status == SigStatus::Unsigned {
                        ui.surface.secondary_color()
                    } else {
                        status_color(s.status)
                    };
                    let title = if s.status == SigStatus::Unsigned {
                        "Empty signature field".to_string()
                    } else if s.signer.is_empty() {
                        "Unknown signer".to_string()
                    } else {
                        s.signer.clone()
                    };
                    let mut sub = vec![label.to_string()];
                    if s.certified && s.status != SigStatus::Unsigned {
                        sub.push("Certified".into());
                    }
                    if !s.date.is_empty() {
                        sub.push(s.date.clone());
                    }
                    if s.status == SigStatus::Unsigned
                        && let Some(p) = s.page
                    {
                        sub.push(format!("Page {}", p + 1));
                    }
                    let t1 = ui.layout_text(&title, &TextStyle::new(16.0).truncate(r.width() - 90.0));
                    let t2 = ui.layout_text(
                        &sub.join(" \u{00B7} "),
                        &TextStyle::new(13.0).truncate(r.width() - 90.0),
                    );
                    let sec = ui.surface.secondary_color();
                    let mut p = ui.painter();
                    p.icon(vec2(r.min.x + 26.0, r.min.y + 28.0), 24.0, icon, color);
                    p.text(vec2(r.min.x + 52.0, r.center().y - (t1.size.y + t2.size.y) * 0.5), &t1, ink);
                    p.text(
                        vec2(r.min.x + 52.0, r.center().y - (t1.size.y + t2.size.y) * 0.5 + t1.size.y),
                        &t2,
                        if s.status == SigStatus::Invalid { color } else { sec },
                    );
                    p.icon(
                        vec2(r.max.x - 22.0, r.center().y),
                        20.0,
                        if open { Icon::ChevronUp } else { Icon::ChevronDown },
                        sec,
                    );
                    if open {
                        ui.padded(vec2(52.0, 0.0), |ui| {
                            ui.spacing = 3.0;
                            let mut lines = Vec::new();
                            if s.status == SigStatus::Unsigned {
                                lines.push("Nobody has signed this field yet.".to_string());
                            } else {
                                if !s.reason.is_empty() {
                                    lines.push(format!("Reason: {}", s.reason));
                                }
                                if !s.location.is_empty() {
                                    lines.push(format!("Location: {}", s.location));
                                }
                                lines.push(if s.self_signed {
                                    "Certificate: self-signed".into()
                                } else {
                                    format!("Certificate: issued by {}", s.issuer)
                                });
                                if !s.valid_until.is_empty() {
                                    lines.push(format!("Valid until: {}", s.valid_until));
                                }
                            }
                            for l in lines {
                                ui.label(&l);
                            }
                            for d in &s.details {
                                ui.secondary(&format!("\u{2022} {d}"));
                            }
                            ui.space(6.0);
                            ui.horizontal(|ui| {
                                if s.page.is_some()
                                    && s.rect.is_some()
                                    && ui.add(Button::new("Go to it")).clicked
                                {
                                    goto = Some((s.page.unwrap_or(0), s.rect.map_or(Vec2::ZERO, |r| r.min)));
                                }
                                if s.status == SigStatus::Valid
                                    && s.trusted
                                    && ui.add(Button::new("Stop trusting")).clicked
                                {
                                    trust = Some((s.field.clone(), false));
                                }
                                if s.status == SigStatus::Unknown
                                    && ui.add(Button::new("Trust this signer").prominent()).clicked
                                {
                                    trust = Some((s.field.clone(), true));
                                }
                                if s.status == SigStatus::Unsigned
                                    && ui.add(Button::new("Sign").prominent()).clicked
                                {
                                    sign_field = Some(s.clone());
                                }
                            });
                            ui.space(8.0);
                        });
                    }
                }
                ui.space(8.0);
                if row(ui, "Add a digital signature", Icon::Plus) {
                    add = true;
                }
                ui.space(24.0);
            });
        });
        self.cert.sheet = open;
        if let Some((field, on)) = trust {
            host.set_trusted(&field, on);
            if on {
                let who = sigs.iter().find(|s| s.field == field).map_or("", |s| s.signer.trim());
                let who = if who.is_empty() { "This signer" } else { who };
                ctx.toast(Some(Icon::Check), format!("{who} is trusted on this device"));
            }
        }
        if let Some((page, at)) = goto {
            self.cert.sheet = false;
            self.goto = Some(Goto { page, at, from_top: 60.0 });
        }
        if let Some(s) = sign_field {
            self.cert.sheet = false;
            if let (Some(page), Some(rect)) = (s.page, s.rect) {
                self.open_sign_screen(host, Target { field: Some(s.field), page, rect });
            }
        }
        if add {
            self.cert.sheet = false;
            self.start_cert_placing(ctx, host);
        }
    }
}

fn section(ui: &mut Ui, title: &str) {
    ui.space(10.0);
    let c = ui.surface.secondary_color();
    ui.padded(vec2(20.0, 0.0), |ui| {
        ui.styled_text(title, TextStyle::new(13.0).weight(Weight::Semibold), c);
    });
}

fn note(ui: &mut Ui, text: &str) {
    let c = ui.surface.secondary_color();
    ui.padded(vec2(20.0, 4.0), |ui| {
        ui.styled_text(text, TextStyle::new(13.0), c);
    });
}

/// A row with an icon tile and a label. `true` when tapped.
fn row(ui: &mut Ui, label: &str, icon: Icon) -> bool {
    let r = ui.allocate(vec2(ui.available_width(), 50.0));
    let res = ui.interact(ui.make_id(("row", label)), r, Sense::Click);
    let k = flat_press(ui.ctx, &res);
    let ink = ui.surface.text_color();
    let accent = ui.ctx.theme.accent;
    let tile = Rect::from_center_size(vec2(r.min.x + 30.0, r.center().y), Vec2::splat(30.0 * k));
    let t = ui.layout_text(label, &TextStyle::new(16.0));
    let mut p = ui.painter();
    p.fill(tile, 9.0, accent);
    p.icon(tile.center(), 17.0, icon, Color::WHITE);
    p.text(vec2(tile.max.x + 14.0, r.center().y - t.size.y * 0.5), &t, ink);
    res.clicked
}

/// The sentence for the signatures of a document just opened: `None` when
/// none of them is signed.
pub(super) fn announce_text(sigs: &[SigInfo]) -> Option<String> {
    let signed: Vec<&SigInfo> = sigs.iter().filter(|s| s.status != SigStatus::Unsigned).collect();
    let one = (signed.len() == 1).then(|| signed[0]);
    let name = one.map(|s| s.signer.trim()).filter(|n| !n.is_empty());
    Some(if signed.is_empty() {
        return None;
    } else if signed.iter().any(|s| s.status == SigStatus::Invalid) {
        if one.is_some() {
            "This document's signature is invalid.".to_string()
        } else {
            "At least one signature in this document is invalid.".to_string()
        }
    } else if signed.iter().all(|s| s.status == SigStatus::Valid) {
        match (one, name) {
            (Some(_), Some(n)) => format!("Signed by {n}. The signature is valid."),
            (Some(_), None) => "Signed by an unknown signer. The signature is valid.".to_string(),
            _ => format!("All {} signatures are valid.", signed.len()),
        }
    } else {
        match (one, name) {
            (Some(_), Some(n)) => {
                format!("Signed by {n}. The document hasn't changed since, but the signer isn't verified.")
            }
            (Some(_), None) => "Signed by an unknown signer. The document hasn't changed since, but the \
                                signer isn't verified."
                .to_string(),
            _ => "Signed. Some of the signers aren't verified.".to_string(),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sig(status: SigStatus, signer: &str) -> SigInfo {
        SigInfo {
            field: "Sig".into(),
            status,
            signer: signer.into(),
            date: String::new(),
            reason: String::new(),
            location: String::new(),
            page: None,
            rect: None,
            certified: false,
            self_signed: false,
            issuer: String::new(),
            valid_until: String::new(),
            trusted: false,
            details: Vec::new(),
        }
    }

    #[test]
    fn the_announcement_says_whether_signatures_hold() {
        assert_eq!(announce_text(&[]), None);
        assert_eq!(announce_text(&[sig(SigStatus::Unsigned, "")]), None);
        assert_eq!(
            announce_text(&[sig(SigStatus::Valid, "Ana")]).as_deref(),
            Some("Signed by Ana. The signature is valid.")
        );
        assert_eq!(
            announce_text(&[sig(SigStatus::Valid, "")]).as_deref(),
            Some("Signed by an unknown signer. The signature is valid.")
        );
        assert_eq!(
            announce_text(&[sig(SigStatus::Valid, "A"), sig(SigStatus::Valid, "B")]).as_deref(),
            Some("All 2 signatures are valid.")
        );
        assert_eq!(
            announce_text(&[sig(SigStatus::Invalid, "A")]).as_deref(),
            Some("This document's signature is invalid.")
        );
        assert_eq!(
            announce_text(&[sig(SigStatus::Valid, "A"), sig(SigStatus::Invalid, "B")]).as_deref(),
            Some("At least one signature in this document is invalid.")
        );
        assert_eq!(
            announce_text(&[sig(SigStatus::Unknown, "A"), sig(SigStatus::Valid, "B")]).as_deref(),
            Some("Signed. Some of the signers aren't verified.")
        );
    }

    #[test]
    fn a_tap_makes_the_default_box_inside_the_page() {
        let page = vec2(612.0, 792.0);
        let r = fit_box(vec2(300.0, 400.0), vec2(302.0, 401.0), page);
        assert_eq!(r.size(), TAP_BOX);
        let corner = fit_box(vec2(5.0, 5.0), vec2(5.0, 5.0), page);
        assert!(corner.min.x >= 0.0 && corner.min.y >= 0.0);
    }

    #[test]
    fn a_dragged_box_is_kept() {
        let page = vec2(612.0, 792.0);
        let r = fit_box(vec2(100.0, 100.0), vec2(300.0, 160.0), page);
        assert_eq!(r, Rect { min: vec2(100.0, 100.0), max: vec2(300.0, 160.0) });
        let back = fit_box(vec2(300.0, 160.0), vec2(100.0, 100.0), page);
        assert_eq!(back, r);
    }
}
