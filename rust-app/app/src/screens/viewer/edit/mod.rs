//! Edit PDF (doc 41): the viewer's tool that changes a PDF's own text.
//!
//! Over the pages ([`Overlay`]): dashed outlines of the paragraphs while none
//! is picked; a tap picks one (a frame with corner handles and a menu: Edit
//! text, Select all, Delete); dragging the frame moves the paragraph, a
//! corner rewraps it; a tap on the frame opens the editor in place (a text
//! box on the paper, in the paragraph's face, size and colour). At the foot:
//! the tools bar (Organize pages, Add text) or, with a paragraph picked, the
//! format bar (Bold, Italic, Text size, Font, Colour, Align) whose panels
//! grow out of it. Every change goes to the engine through
//! [`Backend::edit_paragraph`]; Undo and Redo through the document's
//! history.
//!
//! The screen calls, each frame: [`EditPdf::prefetch`] before the canvas,
//! the overlay inside it, then [`EditPdf::chrome`] and [`EditPdf::flush`].

pub mod capture;
pub mod logic;
pub mod panels;

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use rust_glass::input::Key;
use rust_glass::path::{Path, Stroke};
use rust_glass::prelude::*;
use rust_glass::widgets::popup::popup;

use super::annotate::bar::{self, Face, Item, Top};
use super::annotate::glyph::Mark;
use super::canvas::{Overlay, PageMap};
use crate::backend::{Backend, EditAlign, EditFont, Fetch, Paragraph, ParagraphEdit, Ticket};
use crate::kit::field::{self, Field};
use crate::mock::DocId;
use logic::{Format, Look};

/// The frame sits this far (screen points) outside the paragraph.
const PAD: f32 = 3.0;
/// The editor's inner padding.
const INNER: f32 = 3.0;
const HANDLE: f32 = 7.0;
/// Text typed with Add text: 12 pt Helvetica, this wide (Kotlin
/// `page_add_text` defaults).
const NEW_SIZE: f32 = 12.0;
const NEW_WIDTH: f32 = 200.0;

/// What the editor is typing into.
#[derive(Clone, Debug, PartialEq)]
enum Target {
    /// The picked paragraph.
    Paragraph,
    /// New text at a point of a page (Add text).
    New { page: usize, at: Vec2 },
}

struct Typing {
    target: Target,
    draft: String,
    /// Ask for the keyboard in the next frame.
    focus: bool,
    select_all: bool,
    keyboard: f32,
}

#[derive(Clone)]
struct Sel {
    page: usize,
    para: Paragraph,
    look: Look,
}

/// What the screen is asked to do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Out {
    /// Open the Pages screen.
    Organize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Select,
    AddText,
}

/// Edit PDF's state, one per open document.
pub struct EditPdf {
    on: bool,
    mode: Mode,
    generation: u64,
    paragraphs: HashMap<usize, Arc<Vec<Paragraph>>>,
    sel: Option<Sel>,
    typing: Option<Typing>,
    /// Font and alignment picked per (page, paragraph): the engine does not
    /// report them back.
    picked: HashMap<(usize, u32), (Option<EditFont>, EditAlign)>,
    /// The frame dragged this far (screen points); kept after the release
    /// until the page's paragraphs come back moved.
    drag: Vec2,
    /// A corner dragged sideways: (corner 0..4, dx).
    corner: Option<(usize, f32)>,
    /// The paragraphs moved: hold the frame where it was let go until then.
    settling: bool,
    /// The Size panel's slider.
    size_value: f32,
    edits: Vec<(usize, u32, ParagraphEdit, String)>,
    adds: Vec<(usize, Vec2, String)>,
    undo: u8,
    redo: u8,
    tickets: Vec<Ticket>,
    goto: Option<(usize, Vec2, f32)>,
    /// The bars and panels of the last frame: a press there keeps the
    /// editor's keyboard.
    bar_rect: Rect,
    outs: Vec<Out>,
    /// A paragraph was picked by a tap: the haptic plays in the next chrome.
    tick: bool,
    /// Where the format bar's items were in the last frame (captures).
    format_rects: Vec<Rect>,
    /// The editor's box or the picked frame in the last frame: the canvas's
    /// own (late) tap there must not close what the tap opened.
    own_rect: Rect,
}

impl Default for EditPdf {
    fn default() -> Self {
        Self {
            on: false,
            mode: Mode::Select,
            generation: u64::MAX,
            paragraphs: HashMap::new(),
            sel: None,
            typing: None,
            picked: HashMap::new(),
            drag: Vec2::ZERO,
            corner: None,
            settling: false,
            size_value: 12.0,
            edits: Vec::new(),
            adds: Vec::new(),
            undo: 0,
            redo: 0,
            tickets: Vec::new(),
            goto: None,
            bar_rect: Rect::NOTHING,
            outs: Vec::new(),
            tick: false,
            format_rects: Vec::new(),
            own_rect: Rect::NOTHING,
        }
    }
}

fn field_id(t: &Target, sel: Option<&Sel>) -> Id {
    match (t, sel) {
        (Target::Paragraph, Some(s)) => Id::new("edit pdf field").with((s.page, s.para.index)),
        (Target::New { page, at }, _) => Id::new("edit pdf new").with((*page, at.x as i32, at.y as i32)),
        _ => Id::new("edit pdf field"),
    }
}

impl EditPdf {
    pub fn is_on(&self) -> bool {
        self.on
    }

    /// Starts the tool (the Edit tile, Edit PDF in the More menu).
    pub fn start(&mut self) {
        self.on = true;
        self.mode = Mode::Select;
        self.sel = None;
        self.typing = None;
    }

    /// Opens the editor on the paragraph at `pt` of `page` (Edit text in the
    /// selection menu), starting the tool if it is off.
    pub fn edit_at(&mut self, page: usize, pt: Vec2) {
        if !self.on {
            self.start();
        }
        if let Some(p) = self.paragraphs.get(&page).and_then(|ps| logic::hit(ps, pt)).cloned() {
            self.pick(page, p);
            self.open_editor(false);
        }
    }

    /// Done, or Back with nothing smaller to close: sends what was typed and
    /// leaves the tool.
    pub fn leave(&mut self) {
        self.commit();
        self.sel = None;
        self.corner = None;
        self.drag = Vec2::ZERO;
        self.on = false;
        self.mode = Mode::Select;
    }

    /// Back: closes the editor, then the pick, then the tool. `true` when it
    /// took it.
    pub fn back(&mut self) -> bool {
        if !self.on {
            return false;
        }
        if self.typing.is_some() {
            self.commit();
        } else if self.sel.is_some() {
            self.sel = None;
        } else if self.mode != Mode::Select {
            self.mode = Mode::Select;
        } else {
            self.leave();
        }
        true
    }

    /// The editor is open.
    pub fn is_typing(&self) -> bool {
        self.typing.is_some()
    }

    pub fn take_outs(&mut self) -> Vec<Out> {
        std::mem::take(&mut self.outs)
    }

    /// Where the pages should scroll to (page, page point, from the top).
    pub fn take_goto(&mut self) -> Option<(usize, Vec2, f32)> {
        self.goto.take()
    }

    fn pick(&mut self, page: usize, p: Paragraph) {
        let mut look = Look::of(&p);
        if let Some((f, a)) = self.picked.get(&(page, p.index)) {
            look.font = *f;
            look.align = *a;
        }
        self.size_value = logic::snap_size(look.size);
        self.sel = Some(Sel { page, para: p, look });
        self.drag = Vec2::ZERO;
        self.corner = None;
        self.settling = false;
    }

    fn open_editor(&mut self, select_all: bool) {
        let Some(s) = &self.sel else { return };
        self.typing = Some(Typing {
            target: Target::Paragraph,
            draft: s.para.text.clone(),
            focus: true,
            select_all,
            keyboard: 0.0,
        });
    }

    /// Sends what the editor holds, if it changed, and closes it.
    fn commit(&mut self) {
        let Some(t) = self.typing.take() else { return };
        match t.target {
            Target::Paragraph => {
                if let Some(s) = &mut self.sel
                    && let Some(e) = logic::commit(&s.para.text, &t.draft)
                {
                    self.edits.push((s.page, s.para.index, e, s.para.font.clone()));
                    s.para.text = t.draft;
                }
            }
            Target::New { page, at } => {
                if !t.draft.trim().is_empty() {
                    self.adds.push((page, at, t.draft));
                }
            }
        }
    }

    fn apply(&mut self, f: Format) {
        let draft = self.typing.as_ref().filter(|t| t.target == Target::Paragraph).map(|t| t.draft.clone());
        let Some(s) = &mut self.sel else { return };
        if let Some(e) = logic::format(&mut s.look, f, &s.para.text, draft.as_deref()) {
            if let Some(t) = &e.text {
                s.para.text = t.clone();
            }
            self.picked.insert((s.page, s.para.index), (s.look.font, s.look.align));
            self.edits.push((s.page, s.para.index, e, s.para.font.clone()));
        }
    }

    /// Asks for the paragraphs of the pages on screen. Call it before the
    /// canvas draws.
    pub fn prefetch(&mut self, backend: &mut dyn Backend, doc: DocId, pages: Range<usize>, generation: u64) {
        if !self.on {
            return;
        }
        if generation != self.generation {
            self.paragraphs.clear();
            self.generation = generation;
        }
        let mut want: Vec<usize> = pages.collect();
        if let Some(s) = &self.sel
            && !want.contains(&s.page)
        {
            want.push(s.page);
        }
        for p in want {
            if self.paragraphs.contains_key(&p) {
                continue;
            }
            if let Fetch::Ready(list) = backend.paragraphs(doc, p as u32) {
                // The pick follows its paragraph's new text, place and style.
                if let Some(s) = &mut self.sel
                    && s.page == p
                {
                    match list.iter().find(|q| q.index == s.para.index) {
                        Some(q) if !q.text.trim().is_empty() => {
                            let (font, align) = (s.look.font, s.look.align);
                            s.look = Look { font, align, ..Look::of(q) };
                            let typing = self.typing.as_ref().is_some_and(|t| t.target == Target::Paragraph);
                            if !typing {
                                s.para = q.clone();
                            } else {
                                s.para.rect = q.rect;
                            }
                            if self.settling {
                                self.drag = Vec2::ZERO;
                                self.corner = None;
                                self.settling = false;
                            }
                        }
                        _ => {
                            if self.typing.as_ref().is_none_or(|t| t.target == Target::Paragraph) {
                                self.sel = None;
                                self.typing = None;
                            }
                        }
                    }
                }
                self.paragraphs.insert(p, list);
            }
        }
        if self.paragraphs.len() > 24 {
            let keep = self.sel.as_ref().map(|s| s.page);
            self.paragraphs.retain(|p, _| Some(*p) == keep);
        }
    }

    /// Sends the edits of this frame and reports what came back.
    pub fn flush(&mut self, ctx: &mut Context, backend: &mut dyn Backend, doc: DocId) {
        for (page, index, e, _font) in self.edits.drain(..) {
            self.tickets.push(backend.edit_paragraph(doc, page as u32, index, &e));
        }
        for (page, at, text) in self.adds.drain(..) {
            let args = serde_json::json!({
                "page": page + 1,
                "text": text,
                "at": [at.x, at.y],
                "width": NEW_WIDTH,
                "size": NEW_SIZE,
                "font": "helvetica",
            });
            self.tickets.push(backend.tool(doc, "page_add_text", &args.to_string()));
        }
        for _ in 0..std::mem::take(&mut self.undo) {
            self.tickets.push(backend.undo(doc));
        }
        for _ in 0..std::mem::take(&mut self.redo) {
            self.tickets.push(backend.redo(doc));
        }
        let mut failed = None;
        self.tickets.retain(|t| match backend.take_done(*t) {
            Some(Err(e)) => {
                failed = Some(e.to_string());
                false
            }
            Some(Ok(_)) => false,
            None => true,
        });
        if let Some(msg) = failed {
            ctx.haptic(Feel::Reject);
            ctx.toast(Some(Icon::Warning), msg);
            // What the engine refused leaves the page as it was.
            self.drag = Vec2::ZERO;
            self.corner = None;
            self.settling = false;
        }
        if !self.tickets.is_empty() {
            ctx.request_repaint();
        }
    }

    /// The top bar, the tools or format bar and its panels. `area` is the
    /// screen's content area.
    pub fn chrome(&mut self, ctx: &mut Context, area: Rect, can_undo: bool, can_redo: bool) {
        let appear = ctx.animate(Id::new("edit pdf bars"), self.on as u32 as f32, Tuning::new(0.42, 0.84));
        if appear < 0.002 {
            self.bar_rect = Rect::NOTHING;
            return;
        }
        if std::mem::take(&mut self.tick) {
            ctx.haptic(Feel::Tap);
        }
        let top = Top { title: "Edit PDF", subtitle: "", back: false, can_undo, can_redo };
        let t = bar::top_bar(ctx, area, Id::new("edit pdf top"), &top, appear);
        if t.done && self.on {
            ctx.haptic(Feel::Tap);
            self.leave();
            return;
        }
        if t.undo && can_undo {
            self.commit();
            self.undo += 1;
        }
        if t.redo && can_redo {
            self.commit();
            self.redo += 1;
        }
        if self.on && self.typing.is_none() && ctx.input.take_key(Key::Escape) {
            self.back();
        }

        // The foot rides above the keyboard while typing.
        let usable = ctx.usable_area();
        let foot = Rect { min: area.min, max: vec2(area.max.x, area.max.y.min(usable.max.y)) };
        let picked = self.sel.is_some() && self.on;
        let fmt = ctx.animate_bool(Id::new("edit pdf format"), picked, Tuning::new(0.3, 0.9));

        let tools = [
            Item::Tool { face: Face::Icon(Icon::Grid), label: "Organize pages", on: false },
            Item::Tool { face: Face::A, label: "Add text", on: self.mode == Mode::AddText },
        ];
        let out = bar::sub_bar(ctx, foot, Id::new("edit pdf tools"), &tools, appear * (1.0 - fmt));
        let mut bar_rect = out.rect;
        match out.tapped {
            Some(0) => self.outs.push(Out::Organize),
            Some(1) => {
                self.mode = if self.mode == Mode::AddText { Mode::Select } else { Mode::AddText };
                if self.mode == Mode::AddText {
                    ctx.toast(Some(Icon::Pencil), "Tap the page where the text should go");
                }
            }
            _ => {}
        }

        let size_id = Id::new("edit pdf size panel");
        let font_id = Id::new("edit pdf font panel");
        let color_id = Id::new("edit pdf colour panel");
        let align_id = Id::new("edit pdf align panel");
        let look = self.sel.as_ref().map(|s| s.look);
        if !picked {
            for id in [size_id, font_id, color_id, align_id] {
                ctx.set_popup(id, false);
            }
        }
        if let Some(look) = look
            && fmt > 0.002
        {
            let items = [
                Item::Tool { face: Face::Letter { text: "B", bold: true, italic: false }, label: "Bold", on: look.bold },
                Item::Tool {
                    face: Face::Letter { text: "I", bold: false, italic: true },
                    label: "Italic",
                    on: look.italic,
                },
                Item::Divider,
                Item::Prop { face: Face::Mark(Mark::TextSize), label: "Text size", popup: Some(size_id) },
                Item::Prop {
                    face: Face::Letter { text: "Ag", bold: false, italic: false },
                    label: "Font",
                    popup: Some(font_id),
                },
                Item::Dot { rgb: look.color, label: "Colour", popup: Some(color_id) },
                Item::Prop {
                    face: Face::Align(panels::align_code(look.align)),
                    label: "Align text",
                    popup: Some(align_id),
                },
            ];
            let out = bar::sub_bar(ctx, foot, Id::new("edit pdf format bar"), &items, appear * fmt);
            bar_rect = bar_rect.union(out.rect);
            self.format_rects.clone_from(&out.rects);
            match out.tapped {
                Some(0) => self.apply(Format::Bold),
                Some(1) => self.apply(Format::Italic),
                Some(i) => {
                    if let Some(Item::Prop { popup: Some(id), .. } | Item::Dot { popup: Some(id), .. }) =
                        items.get(i)
                    {
                        let open = ctx.popup_open(*id);
                        for p in [size_id, font_id, color_id, align_id] {
                            ctx.set_popup(p, false);
                        }
                        if !open {
                            if *id == size_id {
                                self.size_value = logic::snap_size(look.size);
                            }
                            ctx.set_popup(*id, true);
                        }
                    }
                }
                None => {}
            }
            let mut chosen = None;
            let anchor = |i: usize, side: f32| {
                out.rects.get(i).map(|r| Rect::from_center_size(r.center(), Vec2::splat(side)))
            };
            if let Some(a) = anchor(3, 40.0) {
                let mut v = self.size_value;
                popup(ctx, size_id, a, panels::WIDTH, |ui| chosen = chosen.or(panels::size(ui, &mut v)));
                self.size_value = v;
            }
            if let Some(a) = anchor(4, 40.0) {
                popup(ctx, font_id, a, panels::WIDTH, |ui| chosen = chosen.or(panels::font(ui, &look)));
            }
            if let Some(a) = anchor(5, 34.0) {
                ctx.set(color_id.with("tint"), Some(Color::hex(look.color)));
                popup(ctx, color_id, a, panels::WIDTH, |ui| chosen = chosen.or(panels::color(ui, look.color)));
            }
            if let Some(a) = anchor(6, 40.0) {
                popup(ctx, align_id, a, panels::WIDTH, |ui| chosen = chosen.or(panels::align(ui, look.align)));
            }
            if let Some(f) = chosen {
                self.apply(f);
            }
            // The panels sit above the bar: a press there keeps the keyboard.
            if [size_id, font_id, color_id, align_id].iter().any(|p| ctx.popup_open(*p)) {
                bar_rect = bar_rect.union(Rect {
                    min: vec2(out.rect.center().x - panels::WIDTH * 0.5 - 16.0, out.rect.min.y - 320.0),
                    max: vec2(out.rect.center().x + panels::WIDTH * 0.5 + 16.0, out.rect.min.y),
                });
            }
        }
        self.bar_rect = bar_rect;
        if self.on && (self.drag != Vec2::ZERO || !self.tickets.is_empty()) {
            ctx.request_repaint();
        }
    }

    /// The frame of the picked paragraph on screen, with the drag on it.
    fn frame(&self, s: &Sel, map: &PageMap) -> Rect {
        let r = map.rect_to_screen(s.page, logic::pt_rect(&s.para)).expand(PAD).translate(self.drag);
        match self.corner {
            Some((c, dx)) => logic::resized_frame(r, dx, c % 2 == 0),
            None => r,
        }
    }

    fn outlines(&self, ui: &mut Ui, map: &PageMap, alpha: f32) {
        let color = ui.ctx.theme.accent.fade(0.6 * alpha);
        let dashed = Stroke::new(1.0).dash(&[8.0, 6.0], 0.0);
        for page in map.visible() {
            let Some(list) = self.paragraphs.get(&page) else { continue };
            for p in list.iter().filter(|p| !p.text.trim().is_empty()) {
                let r = map.rect_to_screen(page, logic::pt_rect(p)).expand(PAD);
                let mut path = Path::new();
                path.rect(r);
                ui.painter().stroke_path(&path, &dashed, color);
            }
        }
    }

    /// The frame, the corner handles and their drags, and the menu.
    fn picked_ui(&mut self, ui: &mut Ui, map: &PageMap) {
        let Some(s) = self.sel.clone() else { return };
        let frame = self.frame(&s, map);
        let accent = ui.ctx.theme.accent;
        let id = Id::new("edit pdf frame");
        let scale = map.scale(s.page);

        // Corners: sideways drags rewrap.
        let corners = [frame.min, vec2(frame.max.x, frame.min.y), vec2(frame.min.x, frame.max.y), frame.max];
        let mut busy = false;
        for (i, c) in corners.iter().enumerate() {
            let hid = id.with(("corner", i));
            let r = ui.interact(hid, Rect::from_center_size(*c, Vec2::splat(44.0)), Sense::Drag);
            if r.pressed || r.held {
                ui.ctx.claim_touch(hid);
            }
            if r.held {
                let dx = self.corner.map_or(0.0, |(_, d)| d) + r.delta.x;
                self.corner = Some((i, dx));
                busy = true;
            } else if r.released
                && let Some((k, dx)) = self.corner.filter(|(k, _)| *k == i)
            {
                let left = k % 2 == 0;
                match logic::rewrapped(&s.para, dx, left, scale) {
                    Some(e) => {
                        self.edits.push((s.page, s.para.index, e, s.para.font.clone()));
                        self.settling = true;
                        ui.ctx.haptic(Feel::Tap);
                    }
                    None => self.corner = None,
                }
            }
        }
        // The body: a tap opens the editor, a drag moves the paragraph.
        if self.corner.is_none() || self.settling {
            let body = ui.interact(id.with("body"), frame.shrink(10.0), Sense::Drag);
            if body.pressed || body.held {
                ui.ctx.claim_touch(id.with("body"));
            }
            if body.held && body.delta != Vec2::ZERO {
                self.settling = false;
                self.drag += body.delta;
                busy = true;
            } else if body.released && self.drag != Vec2::ZERO && !self.settling {
                match logic::moved(self.drag, scale) {
                    Some(e) => {
                        self.edits.push((s.page, s.para.index, e, s.para.font.clone()));
                        self.settling = true;
                        ui.ctx.haptic(Feel::Tap);
                    }
                    None => self.drag = Vec2::ZERO,
                }
            } else if body.clicked && self.drag == Vec2::ZERO {
                ui.ctx.haptic(Feel::Tap);
                self.open_editor(false);
                return;
            }
            if let Some(n) = ui.access(body.id, rust_glass::accessibility::Role::Button, frame) {
                n.label("Selected paragraph");
            }
        }

        let frame = self.frame(&s, map);
        self.own_rect = frame;
        let mut p = ui.painter();
        p.stroke(frame, 0.0, 2.0, accent);
        for c in [frame.min, vec2(frame.max.x, frame.min.y), vec2(frame.min.x, frame.max.y), frame.max] {
            let d = Rect::from_center_size(c, Vec2::splat(HANDLE * 2.0));
            p.fill(d, Corner::Capsule, Color::WHITE);
            p.stroke(d, Corner::Capsule, 2.0, accent);
        }

        // The menu, over the frame (under it when there is no room), hidden
        // while something is dragged.
        let shown = !busy && !self.settling;
        let alpha = ui.ctx.animate_bool(id.with("menu shown"), shown, Tuning::new(0.18, 1.0));
        if alpha < 0.01 {
            return;
        }
        let area = map.area();
        let (w, h) = (300.0_f32.min(area.width() - 24.0), 44.0);
        let y = if frame.min.y - h - 12.0 > area.min.y + 100.0 { frame.min.y - h - 12.0 } else { frame.max.y + 12.0 };
        let x = (frame.center().x - w * 0.5).clamp(area.min.x + 8.0, area.max.x - 8.0 - w);
        let menu = Rect::from_min_size(vec2(x, y + (1.0 - alpha) * 6.0), vec2(w, h));
        let layer = ui.ctx.layer(id.with("menu"), Order::Popup);
        let mut mu = Ui::new(ui.ctx, layer, id.with("menu"), menu);
        mu.opacity = alpha;
        let g = mu.glass(id.with("menu glass"), menu, Corner::Capsule, mu.ctx.theme.regular, true);
        mu.surface = g;
        let labels = ["Edit text", "Select all", "Delete"];
        let cell = w / labels.len() as f32;
        let mut chosen = None;
        for (i, label) in labels.iter().enumerate() {
            let r = Rect::from_min_size(vec2(menu.min.x + cell * i as f32, menu.min.y), vec2(cell, h)).shrink(3.0);
            mu.in_rect(("edit menu", i), r, |ui| {
                if ui.add(Button::new(label).plain().width(r.width())).clicked() {
                    chosen = Some(i);
                }
            });
        }
        let ink = mu.surface.separator_color();
        for i in 1..labels.len() {
            let sx = menu.min.x + cell * i as f32;
            mu.painter().fill(Rect::from_center_size(vec2(sx, menu.center().y), vec2(1.0, h * 0.5)), 0.0, ink);
        }
        match chosen {
            Some(0) => self.open_editor(false),
            Some(1) => self.open_editor(true),
            Some(2) => {
                ui.ctx.haptic(Feel::Reject);
                self.edits.push((s.page, s.para.index, ParagraphEdit::text(""), s.para.font.clone()));
                self.sel = None;
                ui.ctx.toast(Some(Icon::Trash), "Text deleted");
            }
            _ => {}
        }
    }

    /// The editor in place: paper, a blue outline, the text in the
    /// paragraph's face, size and colour.
    fn editor_ui(&mut self, ui: &mut Ui, map: &PageMap) {
        let sel = self.sel.clone();
        let bar_rect = self.bar_rect;
        let Some(t) = &mut self.typing else { return };
        let (page, rect, look, font) = match (&t.target, &sel) {
            (Target::Paragraph, Some(s)) => (s.page, logic::pt_rect(&s.para), s.look, s.para.font.as_str()),
            (Target::New { page, at }, _) => {
                let r = Rect::from_min_size(*at, vec2(NEW_WIDTH, NEW_SIZE * 1.2));
                let look = Look {
                    font: Some(EditFont::Sans),
                    bold: false,
                    italic: false,
                    size: NEW_SIZE,
                    color: 0,
                    align: EditAlign::Left,
                };
                (*page, r, look, "Helvetica")
            }
            _ => return,
        };
        let id = field_id(&t.target, sel.as_ref());
        let scale = map.scale(page);
        let frame = map.rect_to_screen(page, rect).expand(PAD);
        let size = (look.size * scale).max(4.0);
        let mut st = panels::style_of(look.face(font), size);
        st.weight = if look.bold { Weight::Bold } else { st.weight };
        st.italic = look.italic;
        st.align = match look.align {
            EditAlign::Center => TextAlign::Center,
            EditAlign::Right => TextAlign::Right,
            _ => TextAlign::Left,
        };
        let accent = ui.ctx.theme.accent;
        let ink = Color::hex(look.color & 0xff_ffff);
        let width = frame.width() - INNER * 2.0;

        // Paper under the text, so the page's own words don't show through;
        // grown to what is typed.
        let lay = ui.layout_text(if t.draft.is_empty() { " " } else { &t.draft }, &st.wrap(width));
        let h = (lay.size.y + INNER * 2.0).max(frame.height());
        let boxr = Rect::from_min_size(frame.min, vec2(frame.width(), h));
        self.own_rect = boxr;
        let appear = ui.ctx.animate_bool(id.with("shown"), true, Tuning::new(0.16, 1.0));
        {
            let mut p = ui.painter();
            p.opacity *= appear;
            p.fill(boxr, 2.0, Color::WHITE);
            p.stroke(boxr, 2.0, 2.0, accent);
        }
        field::keep_focus(ui.ctx, id, bar_rect);
        let focus = std::mem::take(&mut t.focus);
        let inner = boxr.shrink(INNER);
        let out = ui.in_rect(id.with("in"), inner, |ui| {
            Field::new(id, &mut t.draft)
                .style(st)
                .ink(ink)
                .caret_color(accent)
                .newline()
                .width(width)
                .min_height(inner.height())
                .focus(focus)
                .caret_at_end(focus)
                .show(ui)
        });
        if let Some(n) = ui.access(out.response.id, rust_glass::accessibility::Role::TextInput, inner) {
            n.label("Paragraph text");
        }
        if focus && t.select_all {
            let len = t.draft.len();
            field::set_selection(ui.ctx, id, 0, len);
        }
        // The keyboard came up over the box: scroll the page up to it.
        let kb = ui.ctx.keyboard_height;
        if (kb - t.keyboard).abs() > 1.0 {
            t.keyboard = kb;
            let room = ui.ctx.usable_area().max.y - bar::bar_clearance() - 8.0;
            if kb > 1.0 && boxr.max.y > room {
                let from_top = (room - boxr.height()).max(map.area().min.y + 60.0) - map.area().min.y;
                self.goto = Some((page, rect.min, from_top.max(60.0)));
            }
        }
    }
}

impl Overlay for EditPdf {
    fn show(&mut self, ui: &mut Ui, map: &PageMap) {
        let shown = ui.ctx.animate_bool(Id::new("edit pdf outlines"), self.on && self.sel.is_none() && self.typing.is_none(), Tuning::new(0.2, 1.0));
        if shown > 0.002 {
            self.outlines(ui, map, shown);
        }
        self.own_rect = Rect::NOTHING;
        if !self.on {
            return;
        }
        if self.typing.is_some() {
            self.editor_ui(ui, map);
        } else if self.sel.is_some() {
            self.picked_ui(ui, map);
        }
    }

    fn tap(&mut self, map: &PageMap, at: Vec2) -> bool {
        if !self.on {
            return false;
        }
        // On the editor: the field has it. On the picked frame: the tap opens
        // the editor (the frame's own click may have done it already).
        if self.own_rect.contains(at) && (self.typing.is_some() || self.sel.is_some()) {
            if self.typing.is_none() && self.drag == Vec2::ZERO && self.corner.is_none() {
                self.open_editor(false);
                self.tick = true;
            }
            return true;
        }
        self.commit();
        let Some((page, pt)) = map.hit(at) else {
            self.sel = None;
            return true;
        };
        if self.mode == Mode::AddText {
            self.mode = Mode::Select;
            self.sel = None;
            self.typing = Some(Typing {
                target: Target::New { page, at: pt },
                draft: String::new(),
                focus: true,
                select_all: false,
                keyboard: 0.0,
            });
            return true;
        }
        match self.paragraphs.get(&page).and_then(|ps| logic::hit(ps, pt)).cloned() {
            Some(p) => {
                let same = self.sel.as_ref().is_some_and(|s| s.page == page && s.para.index == p.index);
                if !same {
                    self.pick(page, p);
                    self.tick = true;
                }
            }
            None => self.sel = None,
        }
        true
    }

    fn long_press(&mut self, _map: &PageMap, _at: Vec2) -> bool {
        // The page menu needs no tool: it stays shut in Edit PDF.
        self.on
    }
}
