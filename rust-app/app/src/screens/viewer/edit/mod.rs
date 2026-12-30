//! Edit PDF (doc 41): the viewer's tool that changes a PDF's own text.
//!
//! Over the pages ([`Overlay`]): dashed outlines of the paragraphs while none
//! is picked; a tap picks one (a frame with corner handles and a menu: Edit
//! text, Select all, Delete); dragging the frame moves the paragraph, a
//! corner rewraps it; a tap on the frame opens the editor in place (a text
//! box on the paper, in the paragraph's face, size and colour). At the foot:
//! the shell's groups (Add with its menu, Organize pages; Share) or, with a
//! paragraph picked, the format bar (Bold, Italic, Text size, Font, Colour, Align) whose panels
//! grow out of it. Every change goes to the engine through
//! [`Backend::edit_paragraph`]; Undo and Redo through the document's
//! history.
//!
//! The screen calls, each frame: [`EditPdf::prefetch`] before the canvas,
//! the overlay inside it, then [`EditPdf::chrome`] and [`EditPdf::flush`].

pub mod capture;
pub mod logic;
pub mod panels;
pub mod pick;
pub mod spell;

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use rust_glass::input::Key;
use rust_glass::path::{Path, Stroke};
use rust_glass::prelude::*;
use rust_glass::widgets::popup::popup_from;

use crate::kit::doc_shell::{self as shell, Item as ShellItem, Metrics, Placement, Symbol};
use crate::kit::menu::Row;
use crate::screens::viewer::icons::Glyph;

use super::annotate::bar::{self, Face, Item, Top};
use super::annotate::glyph::Mark;
use super::canvas::{Overlay, PageMap};
use crate::backend::{
    Backend, EditAlign, EditFont, Fetch, Image, PageImage, Paragraph, ParagraphEdit, PtRect, ThumbKey, Ticket,
};
use crate::kit::field::{self, Field};
use crate::mock::DocId;
use logic::{Format, Look, Runs, Which};

/// The width of Add's menu in Edit Text's foot.
const FOOT_MENU_W: f32 = 220.0;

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
    /// The style of every character of the draft.
    runs: Runs,
    /// The draft as of the last frame, to see what a change was.
    prev: String,
    /// Some words were styled by hand: the commit sends every stretch's style.
    dirty: bool,
    /// When the text last changed (spell check waits for a pause).
    changed: f64,
    /// The misspelt words of `spell_for`, as byte ranges.
    spell: Vec<(usize, usize)>,
    spell_for: String,
    /// The page's own colour behind the paragraph, once sampled.
    paper: Option<u32>,
    /// The suggestions of the misspelt word the caret is in.
    sugg: (String, Vec<String>),
}

impl Typing {
    fn new(target: Target, draft: String, select_all: bool, runs: Runs) -> Self {
        Typing {
            target,
            prev: draft.clone(),
            draft,
            focus: true,
            select_all,
            keyboard: 0.0,
            runs,
            dirty: false,
            changed: 0.0,
            spell: Vec::new(),
            spell_for: String::new(),
            paper: None,
            sugg: (String::new(), Vec::new()),
        }
    }
}

/// The picked picture.
#[derive(Clone, Copy)]
struct Pic {
    page: usize,
    image: PageImage,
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
    Share,
}

/// An item of Edit Text's bottom groups.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Foot {
    Add,
    Organize,
    Share,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Select,
    AddText,
    AddImage,
}

/// Edit PDF's state, one per open document.
pub struct EditPdf {
    on: bool,
    mode: Mode,
    generation: u64,
    paragraphs: HashMap<usize, Arc<Vec<Paragraph>>>,
    sel: Option<Sel>,
    typing: Option<Typing>,
    images: HashMap<usize, Arc<Vec<PageImage>>>,
    pic: Option<Pic>,
    /// Page sizes (points) seen by the overlay, for placing a new picture.
    page_sizes: HashMap<usize, Vec2>,
    /// The picture dragged this far (screen points), and a corner dragged:
    /// (corner 0..4, dx).
    pic_drag: Vec2,
    pic_corner: Option<(usize, f32)>,
    /// Where the picture's centre should be once the page is listed again.
    pic_wait: Option<Vec2>,
    /// Add image: the picker is open for a picture to put here.
    add_at: Option<(usize, Vec2)>,
    want_pick: bool,
    /// Add image: the Photos or Camera sheet is up.
    choosing: bool,
    /// Other engine tools to run in the next flush (picture edits).
    tools: Vec<(&'static str, serde_json::Value)>,
    /// Whole-page thumbnails to sample the paper from, by (page, generation).
    thumbs: HashMap<(u32, u64), Arc<Image>>,
    thumb_asked: Vec<(u32, u64)>,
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
    /// The frame's fade, and where it was last (it fades out there).
    frame_alpha: f32,
    ghost: Rect,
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
            images: HashMap::new(),
            pic: None,
            page_sizes: HashMap::new(),
            pic_drag: Vec2::ZERO,
            pic_corner: None,
            pic_wait: None,
            add_at: None,
            want_pick: false,
            choosing: false,
            tools: Vec::new(),
            thumbs: HashMap::new(),
            thumb_asked: Vec::new(),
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
            frame_alpha: 0.0,
            ghost: Rect::NOTHING,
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
        self.pic = None;
        self.corner = None;
        self.drag = Vec2::ZERO;
        self.on = false;
        self.mode = Mode::Select;
        if std::mem::take(&mut self.choosing) {
            self.add_at = None;
        }
    }

    /// Back: closes the editor, then the pick, then the tool. `true` when it
    /// took it.
    pub fn back(&mut self) -> bool {
        if !self.on {
            return false;
        }
        if std::mem::take(&mut self.choosing) {
            self.add_at = None;
        } else if self.typing.is_some() {
            self.commit();
        } else if self.sel.is_some() || self.pic.is_some() {
            self.sel = None;
            self.pic = None;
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
        self.pic = None;
        self.sel = Some(Sel { page, para: p, look });
        self.drag = Vec2::ZERO;
        self.corner = None;
        self.settling = false;
    }

    fn open_editor(&mut self, select_all: bool) {
        let Some(s) = &self.sel else { return };
        let runs = Runs::from_engine(&s.para.text, s.look.flags(), &s.para.runs);
        self.typing = Some(Typing::new(Target::Paragraph, s.para.text.clone(), select_all, runs));
    }

    /// The styles of the words, as the engine takes them: in the picked family.
    fn ranges_of(&self, t: &Typing) -> Vec<crate::backend::StyleRange> {
        let font = self.sel.as_ref().and_then(|s| s.look.font);
        let mut r = t.runs.all_ranges(&t.draft);
        for x in &mut r {
            x.font = font;
        }
        r
    }

    /// Sends what the editor holds, if it changed, and closes it.
    fn commit(&mut self) {
        let Some(t) = self.typing.take() else { return };
        match &t.target {
            Target::Paragraph => {
                let ranges = if t.dirty { self.ranges_of(&t) } else { Vec::new() };
                if let Some(s) = &mut self.sel
                    && (t.draft != s.para.text || t.dirty)
                {
                    let mut e = ParagraphEdit::text(t.draft.clone());
                    e.ranges = ranges;
                    self.edits.push((s.page, s.para.index, e, s.para.font.clone()));
                    s.para.text = t.draft;
                }
            }
            Target::New { page, at } => {
                if !t.draft.trim().is_empty() {
                    self.adds.push((*page, *at, t.draft));
                }
            }
        }
    }

    fn apply(&mut self, f: Format) {
        let draft = self.typing.as_ref().filter(|t| t.target == Target::Paragraph).map(|t| t.draft.clone());
        let Some(s) = &mut self.sel else { return };
        let Some(mut e) = logic::format(&mut s.look, f, &s.para.text, draft.as_deref()) else { return };
        let flags = s.look.flags();
        if let Some(t) = self.typing.as_mut().filter(|t| t.target == Target::Paragraph) {
            match f {
                Format::Bold => t.runs.set_all(Which::Bold, flags.bold),
                Format::Italic => t.runs.set_all(Which::Italic, flags.italic),
                Format::Underline => t.runs.set_all(Which::Underline, flags.underline),
                Format::List(_) => {
                    if let Some(new) = &e.text {
                        t.runs.relist(&t.draft, new, flags);
                        t.draft.clone_from(new);
                        t.prev.clone_from(new);
                        t.dirty = true;
                    }
                }
                _ => {}
            }
            if t.dirty {
                e.text.get_or_insert_with(|| t.draft.clone());
                let font = s.look.font;
                e.ranges = t.runs.all_ranges(&t.draft);
                for r in &mut e.ranges {
                    r.font = font;
                }
            }
        }
        if let Some(t) = &e.text {
            s.para.text = t.clone();
        }
        self.picked.insert((s.page, s.para.index), (s.look.font, s.look.align));
        self.edits.push((s.page, s.para.index, e, s.para.font.clone()));
    }

    /// Bold, italic or underline: on the selected words of the editor, else
    /// on the whole paragraph.
    fn style(&mut self, ctx: &mut Context, w: Which) {
        if let Some(t) = self.typing.as_mut().filter(|t| t.target == Target::Paragraph) {
            let id = field_id(&t.target, self.sel.as_ref());
            let (a, b) = field::selection(ctx, id);
            if a != b {
                let on = !t.runs.all(&t.draft, a, b, w);
                t.runs.set(&t.draft, a, b, w, on);
                t.dirty = true;
                return;
            }
        }
        self.apply(match w {
            Which::Bold => Format::Bold,
            Which::Italic => Format::Italic,
            Which::Underline => Format::Underline,
        });
    }

    /// Whether a style button is lit: the selected words all have it, or (no
    /// selection) the paragraph does.
    fn lit(&self, ctx: &mut Context, w: Which) -> bool {
        let whole = self.sel.as_ref().is_some_and(|s| s.look.flags().get(w));
        match self.typing.as_ref().filter(|t| t.target == Target::Paragraph) {
            Some(t) => {
                let id = field_id(&t.target, self.sel.as_ref());
                let (a, b) = field::selection(ctx, id);
                if a != b { t.runs.all(&t.draft, a, b, w) } else { whole }
            }
            None => whole,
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
            self.images.clear();
            self.thumb_asked.clear();
            self.thumbs.retain(|(_, g), _| *g + 1 >= generation);
            self.generation = generation;
        }
        // The paper behind the picked paragraph is sampled from a thumbnail.
        if let Some(pg) = self.sel.as_ref().map(|s| s.page as u32) {
            let key = (pg, generation);
            if !self.thumb_asked.contains(&key) {
                self.thumb_asked.push(key);
                backend.request_thumbnails(doc, &[ThumbKey { page: pg, max_side: 512, generation }]);
            }
        }
        for (k, r) in backend.take_thumbnails(doc) {
            if let Ok(img) = r {
                self.thumbs.insert((k.page, k.generation), Arc::new(img));
            }
        }
        let mut want: Vec<usize> = pages.collect();
        if let Some(s) = &self.sel
            && !want.contains(&s.page)
        {
            want.push(s.page);
        }
        for p in want {
            if !self.images.contains_key(&p)
                && let Fetch::Ready(list) = backend.page_images(doc, p as u32)
            {
                if self.pic.is_some_and(|k| k.page == p)
                    && let Some(c) = self.pic_wait.take()
                {
                    // The picture again, now its number may have changed.
                    self.pic = logic::image_near(&list, c).map(|image| Pic { page: p, image });
                    self.pic_drag = Vec2::ZERO;
                    self.pic_corner = None;
                }
                self.images.insert(p, list);
            }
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
        for (name, args) in self.tools.drain(..) {
            let mut args = args;
            if let Some(o) = args.as_object_mut() {
                o.insert("page".into(), o.get("page").cloned().unwrap_or(serde_json::json!(1)));
            }
            self.tickets.push(backend.tool(doc, name, &args.to_string()));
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
    /// Undo, as from the top bar: what is being typed goes in first.
    pub fn ask_undo(&mut self) {
        self.commit();
        self.undo += 1;
    }

    /// Redo, as from the top bar.
    pub fn ask_redo(&mut self) {
        self.commit();
        self.redo += 1;
    }

    /// The bars of Edit PDF. `shell` is the viewer's shell in Edit Text mode,
    /// where its top bar holds Done, Undo and Redo: then only the foot is
    /// drawn, as the shell's bottom groups and the format bar on their row.
    pub fn chrome(&mut self, ctx: &mut Context, area: Rect, can_undo: bool, can_redo: bool, shell: Option<&Metrics>) {
        let appear = ctx.animate(Id::new("edit pdf bars"), self.on as u32 as f32, Tuning::new(0.42, 0.84));
        if appear < 0.002 {
            self.bar_rect = Rect::NOTHING;
            return;
        }
        if std::mem::take(&mut self.tick) {
            ctx.haptic(Feel::Tap);
        }
        if shell.is_none() {
            let top = Top { title: "Edit PDF", subtitle: "", back: false, can_undo, can_redo };
            let t = bar::top_bar(ctx, area, Id::new("edit pdf top"), &top, appear);
            if t.done && self.on {
                ctx.haptic(Feel::Tap);
                self.leave();
                return;
            }
            if t.undo && can_undo {
                self.ask_undo();
            }
            if t.redo && can_redo {
                self.ask_redo();
            }
        }
        // The foot rides above the keyboard while typing. On the viewer's row
        // the bar's middle meets the bottom groups' middle.
        let usable = ctx.usable_area();
        // The format bar lies on the bottom groups' row, as tall as they are.
        let base = shell.map_or(area.max.y, |m| m.bottom + bar::BAR_GAP);
        let foot = Rect { min: area.min, max: vec2(area.max.x, base.min(usable.max.y)) };
        let picked = self.sel.is_some() && self.on;
        let fmt = ctx.animate_bool(Id::new("edit pdf format"), picked, Tuning::new(0.3, 0.9));

        // A picture came back from the picker.
        if let Some(got) = pick::poll() {
            self.picked_picture(ctx, got);
        }
        if std::mem::take(&mut self.want_pick) {
            self.choosing = true;
        }
        let was = self.choosing;
        match pick::source_sheet(ctx, &mut self.choosing) {
            Some(pick::Source::Photos) => pick::request(ctx),
            Some(pick::Source::Camera) => pick::camera(ctx),
            // Put away without a choice: the tap is forgotten.
            None if was && !self.choosing => self.add_at = None,
            None => {}
        }
        // The groups come in as the viewer's have left, so glass never
        // crosses glass.
        let shown = ((appear - 0.5) * 2.0).max(0.0) * (1.0 - fmt);
        let mut bar_rect = Rect::NOTHING;
        if let Some(m) = shell {
            let lead = Placement::BottomLeading;
            let items = [
                ShellItem::new(Foot::Add, "Add", Symbol::Icon(Icon::Plus), lead)
                    .menu(FOOT_MENU_W)
                    .active(self.mode != Mode::Select),
                ShellItem::new(Foot::Organize, "Organize pages", Symbol::Icon(Icon::Grid), lead),
                ShellItem::new(Foot::Share, "Share", Symbol::Glyph(Glyph::ShareBox), Placement::BottomTrailing),
            ];
            let mut add = None;
            let mode = self.mode;
            let out = shell::bottom_bar_as(ctx, "edit pdf foot", m, shown, &items, 0.0, 0.0, &mut |ui, _| {
                let text = Row::new("Add Text", Mark::TextBox).show(ui);
                let image = Row::new("Add Image", Mark::Image).show(ui);
                if text {
                    add = Some(if mode == Mode::AddText { Mode::Select } else { Mode::AddText });
                }
                if image {
                    add = Some(if mode == Mode::AddImage { Mode::Select } else { Mode::AddImage });
                }
                text || image
            });
            for r in [out.lead, out.trail].into_iter().flatten() {
                bar_rect = bar_rect.union(r);
            }
            match out.hit {
                Some(Foot::Organize) => self.outs.push(Out::Organize),
                Some(Foot::Share) => {
                    self.commit();
                    self.outs.push(Out::Share);
                }
                _ => {}
            }
            if let Some(mode) = add {
                self.mode = mode;
                match mode {
                    Mode::AddText => {
                        ctx.toast(Some(Icon::Pencil), "Tap the page where the text should go");
                    }
                    Mode::AddImage => {
                        self.sel = None;
                        self.pic = None;
                        ctx.toast(Some(Icon::Photo), "Tap the page where the picture should go");
                    }
                    Mode::Select => {}
                }
            }
        }

        let size_id = Id::new("edit pdf size panel");
        let font_id = Id::new("edit pdf font panel");
        let color_id = Id::new("edit pdf colour panel");
        let align_id = Id::new("edit pdf align panel");
        let list_id = Id::new("edit pdf list panel");
        let panels_all = [size_id, font_id, color_id, align_id, list_id];
        let look = self.sel.as_ref().map(|s| s.look);
        if !picked {
            for id in panels_all {
                ctx.set_popup(id, false);
            }
        }
        let (lit_b, lit_i, lit_u) =
            (self.lit(ctx, Which::Bold), self.lit(ctx, Which::Italic), self.lit(ctx, Which::Underline));
        if let Some(look) = look
            && fmt > 0.002
        {
            let items = [
                Item::Tool { face: Face::Letter { text: "B", bold: true, italic: false }, label: "Bold", on: lit_b },
                Item::Tool {
                    face: Face::Letter { text: "I", bold: false, italic: true },
                    label: "Italic",
                    on: lit_i,
                },
                Item::Tool { face: Face::Mark(Mark::Underline), label: "Underline", on: lit_u },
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
                Item::Prop {
                    face: Face::Letter { text: "1.", bold: false, italic: false },
                    label: "List",
                    popup: Some(list_id),
                },
            ];
            let out = bar::sub_bar_sized(ctx, foot, Id::new("edit pdf format bar"), &items, appear * fmt, shell::GROUP_H);
            bar_rect = bar_rect.union(out.rect);
            self.format_rects.clone_from(&out.rects);
            match out.tapped {
                Some(0) => self.style(ctx, Which::Bold),
                Some(1) => self.style(ctx, Which::Italic),
                Some(2) => self.style(ctx, Which::Underline),
                Some(i) => {
                    if let Some(Item::Prop { popup: Some(id), .. } | Item::Dot { popup: Some(id), .. }) =
                        items.get(i)
                    {
                        let open = ctx.popup_open(*id);
                        for p in panels_all {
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
            // The panels grow out of a strip just above the bar, so they open
            // fully above it, never over it.
            let strip = Rect::from_min_size(
                vec2(out.rect.center().x - panels::WIDTH * 0.5, out.rect.min.y - 44.0),
                vec2(panels::WIDTH, 40.0),
            );
            // Each grows out of its own button and folds back into it.
            let home = |i: usize| bar::disc(out.rects.get(i).copied().unwrap_or(out.rect));
            let mut v = self.size_value;
            popup_from(ctx, size_id, strip, home(4), panels::WIDTH, |ui| chosen = chosen.or(panels::size(ui, &mut v)));
            self.size_value = v;
            popup_from(ctx, font_id, strip, home(5), panels::WIDTH, |ui| chosen = chosen.or(panels::font(ui, &look)));
            popup_from(ctx, color_id, strip, home(6), panels::WIDTH, |ui| {
                chosen = chosen.or(panels::color(ui, look.color))
            });
            popup_from(ctx, align_id, strip, home(7), panels::WIDTH, |ui| {
                chosen = chosen.or(panels::align(ui, look.align))
            });
            popup_from(ctx, list_id, strip, home(8), panels::WIDTH, |ui| chosen = chosen.or(panels::list(ui, look.list)));
            if let Some(f) = chosen {
                self.apply(f);
            }
            // The panels sit above the bar: a press there keeps the keyboard.
            if panels_all.iter().any(|p| ctx.popup_open(*p)) {
                bar_rect = bar_rect.union(Rect {
                    min: vec2(out.rect.center().x - panels::WIDTH * 0.5 - 16.0, out.rect.min.y - 320.0),
                    max: vec2(out.rect.center().x + panels::WIDTH * 0.5 + 16.0, out.rect.min.y),
                });
            }
        }
        self.bar_rect = bar_rect;
        // After the bars: an open menu takes Escape before the mode does.
        if self.on && self.typing.is_none() && ctx.input.take_key(Key::Escape) {
            self.back();
        }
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
            // A claimed touch reports no click, so a tap is a release where
            // it went down.
            let tapped = body.clicked
                || body.released
                    && ui.ctx.input.pointer.or(body.pointer).is_some_and(|p| (p - ui.ctx.input.press_origin).length() < 8.0);
            if body.held && body.delta != Vec2::ZERO && !tapped {
                self.settling = false;
                self.drag += body.delta;
                busy = true;
            } else if tapped && !self.settling {
                self.drag = Vec2::ZERO;
                ui.ctx.haptic(Feel::Tap);
                self.open_editor(false);
                return;
            } else if body.released && self.drag != Vec2::ZERO && !self.settling {
                match logic::moved(self.drag, scale) {
                    Some(e) => {
                        self.edits.push((s.page, s.para.index, e, s.para.font.clone()));
                        self.settling = true;
                        ui.ctx.haptic(Feel::Tap);
                    }
                    None => self.drag = Vec2::ZERO,
                }
            }
            if let Some(n) = ui.access(body.id, rust_glass::accessibility::Role::Button, frame) {
                n.label("Selected paragraph");
            }
        }

        let frame = self.frame(&s, map);
        self.own_rect = frame;
        draw_frame(ui, frame, accent, self.frame_alpha);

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

    /// A picture came back from the picker: it goes on the page where the
    /// tap was.
    fn picked_picture(&mut self, ctx: &mut Context, got: pick::Pick) {
        let Some((page, at)) = self.add_at.take() else { return };
        match got {
            pick::Pick::Path(path) => {
                let size = self.page_sizes.get(&page).copied().unwrap_or(vec2(595.0, 842.0));
                let px = pick::size_of(&path).unwrap_or((0, 0));
                let rect = logic::new_picture_rect(size, at, px);
                self.tools.push((
                    "page_add_image",
                    serde_json::json!({ "page": page + 1, "path": path.to_string_lossy(), "rect": rect }),
                ));
                ctx.haptic(Feel::Tap);
            }
            pick::Pick::Cancelled => {}
            pick::Pick::Failed => ctx.toast(Some(Icon::Warning), "The picture couldn\u{2019}t be read."),
        }
    }

    /// The picture's frame on screen with the drag on it.
    fn pic_frame(&self, p: &Pic, map: &PageMap) -> Rect {
        let r = Rect { min: vec2(p.image.rect.x0, p.image.rect.y0), max: vec2(p.image.rect.x1, p.image.rect.y1) };
        let r = map.rect_to_screen(p.page, r).translate(self.pic_drag);
        match self.pic_corner {
            Some((c, dx)) => {
                let k = logic::pic_scale(r.width(), dx, c % 2 == 0);
                let (w, h) = (r.width() * k, r.height() * k);
                let (x0, x1) = if c % 2 == 0 { (r.max.x - w, r.max.x) } else { (r.min.x, r.min.x + w) };
                let (y0, y1) = if c < 2 { (r.max.y - h, r.max.y) } else { (r.min.y, r.min.y + h) };
                Rect { min: vec2(x0, y0), max: vec2(x1, y1) }
            }
            None => r,
        }
    }

    /// The picked picture: its frame and corners, a drag to move, a corner
    /// drag to resize, and a menu to turn it or delete it.
    fn pic_ui(&mut self, ui: &mut Ui, map: &PageMap) {
        let Some(p) = self.pic else { return };
        let frame = self.pic_frame(&p, map);
        let accent = ui.ctx.theme.accent;
        let id = Id::new("edit pdf picture");
        let scale = map.scale(p.page);
        let mut busy = false;
        let corners = [frame.min, vec2(frame.max.x, frame.min.y), vec2(frame.min.x, frame.max.y), frame.max];
        for (i, c) in corners.iter().enumerate() {
            let hid = id.with(("corner", i));
            let r = ui.interact(hid, Rect::from_center_size(*c, Vec2::splat(44.0)), Sense::Drag);
            if r.pressed || r.held {
                ui.ctx.claim_touch(hid);
            }
            if r.held {
                let dx = self.pic_corner.map_or(0.0, |(_, d)| d) + r.delta.x;
                self.pic_corner = Some((i, dx));
                busy = true;
            } else if r.released
                && let Some((k, dx)) = self.pic_corner.filter(|(k, _)| *k == i)
            {
                let k_scale = logic::pic_scale(p.image.rect.width() * scale, dx, k % 2 == 0);
                match logic::pic_resized(p.image.rect, k, k_scale) {
                    Some(rect) => self.place_picture(ui.ctx, rect),
                    None => self.pic_corner = None,
                }
            }
        }
        if self.pic_corner.is_none() {
            let body = ui.interact(id.with("body"), frame.shrink(12.0), Sense::Drag);
            if body.pressed || body.held {
                ui.ctx.claim_touch(id.with("body"));
            }
            if body.held && body.delta != Vec2::ZERO {
                self.pic_drag += body.delta;
                busy = true;
            } else if body.released && self.pic_drag != Vec2::ZERO && self.pic_wait.is_none() {
                match logic::pic_moved(p.image.rect, self.pic_drag, scale) {
                    Some(rect) => self.place_picture(ui.ctx, rect),
                    None => self.pic_drag = Vec2::ZERO,
                }
            }
            if let Some(n) = ui.access(body.id, rust_glass::accessibility::Role::Button, frame) {
                n.label("Selected picture");
            }
        }
        let frame = self.pic_frame(&p, map);
        self.own_rect = frame;
        draw_frame(ui, frame, accent, self.frame_alpha);
        // The menu: Turn left, Turn right, Delete.
        let alpha = ui.ctx.animate_bool(id.with("menu shown"), !busy && self.pic_wait.is_none(), Tuning::new(0.18, 1.0));
        if alpha < 0.01 {
            return;
        }
        let area = map.area();
        let (w, h) = (3.0 * 52.0 + 8.0, 44.0);
        let y = if frame.min.y - h - 12.0 > area.min.y + 100.0 { frame.min.y - h - 12.0 } else { frame.max.y + 12.0 };
        let x = (frame.center().x - w * 0.5).clamp(area.min.x + 8.0, area.max.x - 8.0 - w);
        let menu = Rect::from_min_size(vec2(x, y + (1.0 - alpha) * 6.0), vec2(w, h));
        let layer = ui.ctx.layer(id.with("menu"), Order::Popup);
        let mut mu = Ui::new(ui.ctx, layer, id.with("menu"), menu);
        mu.opacity = alpha;
        let g = mu.glass(id.with("menu glass"), menu, Corner::Capsule, mu.ctx.theme.regular, true);
        mu.surface = g;
        let ink = mu.surface.text_color();
        let mut chosen = None;
        for (i, label) in ["Turn left", "Turn right", "Delete"].iter().enumerate() {
            let r = Rect::from_min_size(vec2(menu.min.x + 4.0 + 52.0 * i as f32, menu.min.y + 2.0), vec2(52.0, h - 4.0));
            let res = mu.interact(id.with(("menu", i)), r, Sense::Click);
            mu.ctx.focusable(res.id);
            if res.clicked {
                chosen = Some(i);
            }
            if let Some(n) = mu.access(res.id, rust_glass::accessibility::Role::Button, r) {
                n.label(*label);
            }
            let k = rust_glass::widgets::press::flat_press(mu.ctx, &res);
            match i {
                0 => crate::kit::line_icons::draw(&mut mu, r.center(), 24.0 * k, crate::kit::line_icons::Line::RotateCcw, ink),
                1 => crate::kit::line_icons::draw(&mut mu, r.center(), 24.0 * k, crate::kit::line_icons::Line::RotateCw, ink),
                _ => mu.painter().icon(r.center(), 24.0 * k, Icon::Trash, ink),
            }
        }
        match chosen {
            Some(i @ (0 | 1)) => {
                ui.ctx.haptic(Feel::Tap);
                let c = vec2((p.image.rect.x0 + p.image.rect.x1) / 2.0, (p.image.rect.y0 + p.image.rect.y1) / 2.0);
                self.pic_wait = Some(c);
                self.tools.push((
                    "image_edit",
                    serde_json::json!({ "page": p.page + 1, "image": p.image.index, "action": "rotate", "quarters": if i == 0 { 3 } else { 1 } }),
                ));
            }
            Some(_) => {
                ui.ctx.haptic(Feel::Reject);
                self.tools.push((
                    "image_edit",
                    serde_json::json!({ "page": p.page + 1, "image": p.image.index, "action": "delete" }),
                ));
                self.pic = None;
                self.pic_wait = None;
                ui.ctx.toast(Some(Icon::Trash), "Picture deleted");
            }
            None => {}
        }
    }

    /// Moves or resizes the picked picture: the frame follows at once and the
    /// engine's answer confirms it.
    fn place_picture(&mut self, ctx: &mut Context, rect: PtRect) {
        let Some(p) = &mut self.pic else { return };
        p.image.rect = rect;
        self.pic_drag = Vec2::ZERO;
        self.pic_corner = None;
        self.pic_wait = Some(vec2((rect.x0 + rect.x1) / 2.0, (rect.y0 + rect.y1) / 2.0));
        self.tools.push((
            "image_edit",
            serde_json::json!({
                "page": p.page + 1,
                "image": p.image.index,
                "action": "move",
                "rect": [rect.x0, rect.y0, rect.x1, rect.y1],
            }),
        ));
        ctx.haptic(Feel::Tap);
    }

    /// The editor in place: paper (the page's own colour), a blue outline, the
    /// text in the paragraph's face, size and colour, with the styles of its
    /// words and the misspelt ones underlined in red.
    fn editor_ui(&mut self, ui: &mut Ui, map: &PageMap) {
        let sel = self.sel.clone();
        let bar_rect = self.bar_rect;
        let (page, rect, look, font) = {
            let Some(t) = &self.typing else { return };
            match (&t.target, &sel) {
                (Target::Paragraph, Some(s)) => (s.page, logic::pt_rect(&s.para), s.look, s.para.font.clone()),
                (Target::New { page, at }, _) => {
                    let r = Rect::from_min_size(*at, vec2(NEW_WIDTH, NEW_SIZE * 1.2));
                    let look = Look {
                        font: Some(EditFont::Sans),
                        bold: false,
                        italic: false,
                        size: NEW_SIZE,
                        color: 0,
                        align: EditAlign::Left,
                        underline: false,
                        list: logic::ListStyle::None,
                    };
                    (*page, r, look, "Helvetica".to_string())
                }
                _ => return,
            }
        };
        let latest = self
            .thumbs
            .iter()
            .filter(|((p, _), _)| *p == page as u32)
            .max_by_key(|((_, g), _)| *g)
            .map(|(_, i)| i.clone());
        let Some(t) = &mut self.typing else { return };
        if t.paper.is_none()
            && let Some(img) = latest
        {
            t.paper = logic::paper_at(&img, map.page_size(page), rect);
        }
        let id = field_id(&t.target, sel.as_ref());
        let scale = map.scale(page);
        let frame = map.rect_to_screen(page, rect).expand(PAD);
        let size = (look.size * scale).max(4.0);
        let mut st = panels::style_of(look.face(&font), size);
        st.align = match look.align {
            EditAlign::Center => TextAlign::Center,
            EditAlign::Right => TextAlign::Right,
            _ => TextAlign::Left,
        };
        let accent = ui.ctx.theme.accent;
        let ink = Color::hex(look.color & 0xff_ffff);
        let width = frame.width() - INNER * 2.0;

        // Paper under the text, so the page's own words don't show through;
        // grown to what is typed (the field's height of the last frame).
        let hid = id.with("height");
        let last: f32 = ui.ctx.get(hid);
        let h = (last + INNER * 2.0).max(frame.height());
        let boxr = Rect::from_min_size(frame.min, vec2(frame.width(), h));
        self.own_rect = boxr;
        let appear = ui.ctx.animate_bool(id.with("shown"), true, Tuning::new(0.16, 1.0));
        {
            let mut p = ui.painter();
            p.opacity *= appear;
            p.fill(boxr, 2.0, t.paper.map_or(Color::WHITE, |c| Color::hex(c & 0xff_ffff)));
            p.stroke(boxr, 2.0, 2.0, accent);
        }
        field::keep_focus(ui.ctx, id, bar_rect);
        let focus = std::mem::take(&mut t.focus);
        let inner = boxr.shrink(INNER);
        let marks = t.runs.marks(&t.draft);
        let now = ui.ctx.time;
        let squiggles: Vec<(usize, usize)> = if t.spell_for == t.draft { t.spell.clone() } else { Vec::new() };
        let out = ui.in_rect(id.with("in"), inner, |ui| {
            Field::new(id, &mut t.draft)
                .style(st)
                .ink(ink)
                .caret_color(accent)
                .newline()
                .width(width)
                .min_height(inner.height())
                .marks(&marks, size * 1.2)
                .squiggles(&squiggles)
                .focus(focus)
                .caret_at_end(focus)
                .show(ui)
        });
        ui.ctx.set(hid, out.response.rect.height());
        if let Some(n) = ui.access(out.response.id, rust_glass::accessibility::Role::TextInput, inner) {
            n.label("Paragraph text");
        }
        if focus && t.select_all {
            let len = t.draft.len();
            field::set_selection(ui.ctx, id, 0, len);
        }
        if t.draft != t.prev {
            t.runs.sync(&t.prev, &t.draft, look.flags());
            t.prev.clone_from(&t.draft);
            t.changed = now;
        }
        // Spell check waits for a pause in the typing.
        if t.draft != t.spell_for {
            if now - t.changed > 0.6 {
                t.spell = spell::misspelt(&t.draft);
                t.spell_for.clone_from(&t.draft);
            } else {
                ui.ctx.request_repaint();
            }
        }
        // A suggestion bar over the box while the caret sits in a misspelt word.
        let (ca, cb) = field::selection(ui.ctx, id);
        let word = (ca == cb && t.spell_for == t.draft)
            .then(|| t.spell.iter().find(|(s, e)| *s <= ca && ca <= *e).copied())
            .flatten();
        if let Some((ws, we)) = word {
            let w = t.draft[ws..we].to_string();
            if t.sugg.0 != w {
                t.sugg = (w.clone(), spell::suggestions(&w));
            }
            let list = t.sugg.1.clone();
            if !list.is_empty() {
                let pick = suggestion_bar(ui, id, boxr, map.area(), &list);
                if let Some(new) = pick {
                    let text = format!("{}{}{}", &t.draft[..ws], new, &t.draft[we..]);
                    let at = ws + new.len();
                    field::apply(ui.ctx, id, &mut t.draft, |_, _| Some((text, (at, at))));
                    ui.ctx.haptic(Feel::Tap);
                }
            }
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

/// Up to three words to put for a misspelt one, in a glass capsule 48 points
/// over the box (under it when there is no room). The one tapped, if any.
/// The selection frame and its four round handles, at `alpha`.
fn draw_frame(ui: &mut Ui, frame: Rect, accent: Color, alpha: f32) {
    let mut p = ui.painter();
    p.opacity *= alpha;
    p.stroke(frame, 0.0, 2.0, accent);
    for c in [frame.min, vec2(frame.max.x, frame.min.y), vec2(frame.min.x, frame.max.y), frame.max] {
        let d = Rect::from_center_size(c, Vec2::splat(HANDLE * 2.0));
        p.fill(d, Corner::Capsule, Color::WHITE);
        p.stroke(d, Corner::Capsule, 2.0, accent);
    }
}

fn suggestion_bar(ui: &mut Ui, id: Id, boxr: Rect, area: Rect, list: &[String]) -> Option<String> {
    let st = TextStyle::new(15.0).weight(Weight::Semibold);
    let widths: Vec<f32> = list.iter().map(|w| ui.layout_text(w, &st).size.x + 28.0).collect();
    let w: f32 = widths.iter().sum::<f32>() + 8.0;
    let h = 44.0;
    let y = if boxr.min.y - 48.0 > area.min.y + 60.0 { boxr.min.y - 48.0 } else { boxr.max.y + 8.0 };
    let x = boxr.min.x.clamp(area.min.x + 8.0, (area.max.x - 8.0 - w).max(area.min.x + 8.0));
    let bar = Rect::from_min_size(vec2(x, y), vec2(w, h));
    let bid = id.with("suggestions");
    let alpha = ui.ctx.animate_bool(bid, true, Tuning::new(0.18, 1.0));
    let layer = ui.ctx.layer(bid, Order::Popup);
    let mut mu = Ui::new(ui.ctx, layer, bid, bar);
    mu.opacity = alpha;
    let g = mu.glass(bid.with("glass"), bar, Corner::Capsule, mu.ctx.theme.regular, true);
    mu.surface = g;
    let mut x = bar.min.x + 4.0;
    let mut chosen = None;
    for (i, word) in list.iter().enumerate() {
        let r = Rect::from_min_size(vec2(x, bar.min.y + 3.0), vec2(widths[i], h - 6.0));
        mu.in_rect(("suggestion", i), r, |ui| {
            if ui.add(Button::new(word).plain().width(r.width())).clicked() {
                chosen = Some(word.clone());
            }
        });
        x += widths[i];
    }
    chosen
}

impl Overlay for EditPdf {
    fn show(&mut self, ui: &mut Ui, map: &PageMap) {
        let shown = ui.ctx.animate_bool(Id::new("edit pdf outlines"), self.on && self.sel.is_none() && self.pic.is_none() && self.typing.is_none(), Tuning::new(0.2, 1.0));
        if shown > 0.002 {
            self.outlines(ui, map, shown);
        }
        self.own_rect = Rect::NOTHING;
        let framed = self.on && self.typing.is_none() && (self.sel.is_some() || self.pic.is_some());
        self.frame_alpha = ui.ctx.animate_bool(Id::new("edit pdf frame in"), framed, Tuning::new(0.16, 1.0));
        if !framed && self.typing.is_none() && self.frame_alpha > 0.002 && self.ghost != Rect::NOTHING {
            // Let go: the frame fades where it was.
            let accent = ui.ctx.theme.accent;
            draw_frame(ui, self.ghost, accent, self.frame_alpha);
        }
        if !self.on {
            return;
        }
        for page in map.visible() {
            self.page_sizes.insert(page, map.page_size(page));
        }
        if self.typing.is_some() {
            self.editor_ui(ui, map);
        } else if self.sel.is_some() {
            self.picked_ui(ui, map);
        } else if self.pic.is_some() {
            self.pic_ui(ui, map);
        }
        if framed && self.own_rect != Rect::NOTHING {
            self.ghost = self.own_rect;
        }
    }

    fn tap(&mut self, map: &PageMap, at: Vec2) -> bool {
        if !self.on {
            return false;
        }
        // On the editor: the field has it. On the picked frame: the tap opens
        // the editor (the frame's own click may have done it already).
        if self.own_rect.contains(at) && (self.typing.is_some() || self.sel.is_some() || self.pic.is_some()) {
            if self.typing.is_none() && self.sel.is_some() && self.drag == Vec2::ZERO && self.corner.is_none() {
                self.open_editor(false);
                self.tick = true;
            }
            return true;
        }
        self.commit();
        let Some((page, pt)) = map.hit(at) else {
            self.sel = None;
            self.pic = None;
            return true;
        };
        if self.mode == Mode::AddImage {
            self.mode = Mode::Select;
            self.sel = None;
            self.pic = None;
            self.add_at = Some((page, pt));
            self.want_pick = true;
            return true;
        }
        if self.mode == Mode::AddText {
            self.mode = Mode::Select;
            self.sel = None;
            self.typing = Some(Typing::new(
                Target::New { page, at: pt },
                String::new(),
                false,
                Runs::default(),
            ));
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
            None => {
                // No paragraph there: a picture, if one is drawn.
                self.sel = None;
                let found = self.images.get(&page).and_then(|l| logic::image_hit(l, pt));
                if let Some(image) = found {
                    if self.pic.is_none_or(|p| p.page != page || p.image.index != image.index) {
                        self.tick = true;
                    }
                    self.pic = Some(Pic { page, image });
                    self.pic_drag = Vec2::ZERO;
                    self.pic_corner = None;
                    self.pic_wait = None;
                } else {
                    self.pic = None;
                }
            }
        }
        true
    }

    fn long_press(&mut self, _map: &PageMap, _at: Vec2) -> bool {
        // The page menu needs no tool: it stays shut in Edit PDF.
        self.on
    }
}

/// Bold for the words of a reading selection (Kotlin #127): the paragraph that
/// holds them is looked up on `page` and the words toggled bold in the page's
/// own text, without entering Edit PDF. `rects` are the selection's boxes
/// (page points); the first locates the paragraph. Returns the ticket, or why
/// not (`Err` is for a toast).
pub fn bold_selection(
    backend: &mut dyn Backend,
    doc: DocId,
    page: u32,
    picked: &str,
    rects: &[PtRect],
) -> Result<Ticket, &'static str> {
    let Some(first) = rects.first() else { return Err("Those words can\u{2019}t be made bold here") };
    let list = match backend.paragraphs(doc, page) {
        Fetch::Ready(list) => list,
        Fetch::Pending => return Err("Reading the page\u{2026} tap Bold again"),
        Fetch::Failed(_) => return Err("Those words can\u{2019}t be made bold here"),
    };
    let centre = vec2((first.x0 + first.x1) / 2.0, (first.y0 + first.y1) / 2.0);
    match logic::bold_selection(&list, picked, centre) {
        Some((index, edit)) => Ok(backend.edit_paragraph(doc, page, index, &edit)),
        None => Err("Those words can\u{2019}t be made bold here"),
    }
}
