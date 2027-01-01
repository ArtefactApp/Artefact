//! The annotation and editing tools of the viewer: Markup, Draw, Comment
//! (sticky notes), Text boxes, Fill & Sign, form fields, the comment list and
//! panel, signatures. They are an overlay on the canvas: they draw on the
//! pages through the canvas's [`PageMap`](crate::screens::viewer::canvas::PageMap)
//! and take one finger while a tool is on (two fingers still pan and zoom the
//! canvas), and put their bars, pickers and sheets above it.
//!
//! # Using it from the viewer
//!
//! ```ignore
//! // The viewer's state:  annot: annotate::State,   (annotate::State::new(doc))
//!
//! // Each frame, in the viewer:
//! state.annot.sync(data.backend.as_mut());                       // read the document's marks
//! state.canvas.show(ctx, screen, pads, &mut source, &mut [&mut state.annot]);
//! if !state.annot.owns_bars() { /* the viewer's own bars */ }
//! state.annot.chrome(ctx, &annotate::Chrome { area, title, subtitle }, &state.canvas.map());
//! state.annot.flush(data.backend.as_mut());                      // send what the user did
//!
//! // From the quick tools / More menu:
//! state.annot.start(annotate::Tool::Draw);   // Markup(Highlight), Comment(Text), Text, FillSign
//! state.annot.open_comments();               // the Comment List
//! state.annot.open_signatures();             // the Signatures sheet
//!
//! // Back / Escape: `if state.annot.back() { /* it took it */ }`
//! // Where a comment is, for "go to": `if let Some(g) = state.annot.take_goto() { canvas.go_to(..) }`
//! ```
//!
//! Everything the user does is a call on [`EditHost`]; [`BackendHost`] is the
//! one over the app's `Backend`.

pub mod backend_host;
pub mod bar;
mod canvas_map;
mod chrome;
mod comments;
mod commit;
mod digital;
mod drawer;
mod fillsign;
mod forms;
pub mod glyph;
pub mod host;
pub mod ink;
mod layers;
mod markup;
pub mod memory;
pub mod model;
pub mod paint;
pub mod pickers;
mod screen;
mod select;
mod sigpad;
pub mod snap;
mod suggest;
pub mod textbox;
pub mod tools;

use rust_glass::prelude::*;

use crate::backend::Backend;
use crate::screens::viewer::canvas::{self, Overlay};

pub use backend_host::BackendHost;
pub use chrome::SUGGESTIONS;
mod reveal;
pub use commit::{NotePrompt, TextPrompt};
pub use host::{EditHost, PageMap};
pub use memory::MemoryHost;
pub use markup::{Add, Ask, Shape};
pub use tools::{CommentMode, MarkupKind, PaletteTool, Tool, ToolPrefs};

use bar::Hint;
use ink::InkCache;
use layers::{DrawState, MarkupState, Press};
use model::*;

/// What Markup says on a page that has no text to mark.
pub const MARKUP_NO_TEXT: &str =
    "This page has no text to mark. Recognize text first (More tools \u{25B8} Recognize text).";

/// Where the viewer should take the reading: a page and a point on it, and
/// how far from the top of the screen to put it, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Goto {
    pub page: usize,
    pub at: Vec2,
    pub from_top: f32,
}

/// What the chrome needs of the viewer.
pub struct Chrome<'a> {
    /// The safe area of the screen.
    pub area: Rect,
    /// The document's name and the line under it ("Page 1 of 6").
    pub title: &'a str,
    pub subtitle: &'a str,
    /// How far Markup mode has the screen, 0 to 1, and where the bottom
    /// bar's two groups are, which its palette grows out of.
    pub mode: f32,
    pub dock: [Option<Rect>; 2],
}

/// A mark just made, drawn by hand until the tiles show it.
pub(crate) struct Pending {
    pub generation: u64,
    pub annot: Annot,
    pub at: f64,
}

/// All the tools' state, apart from the document's marks (those are the
/// host's).
pub struct Annotator {
    pub prefs: ToolPrefs,
    tool: Option<Tool>,
    /// The tool whose bars are leaving.
    last_tool: Option<Tool>,
    queued_tool: Option<Tool>,
    back_pressed: bool,
    clock: f64,
    page_sizes: Vec<Vec2>,
    pending_text_start: Option<TextPrompt>,
    text_focus: bool,
    note_focus: bool,
    ink_cache: InkCache,
    pending: Vec<Pending>,
    pending_cache: InkCache,
    pending_rev: u64,
    pending_seq: usize,
    press: Option<Press>,
    draw: DrawState,
    markup: MarkupState,
    note: Option<NotePrompt>,
    note_text: String,
    text: Option<TextPrompt>,
    text_text: String,
    hint: Hint,
    selected: Option<AnnotId>,
    field_edit: Option<forms::FieldEdit>,
    choice: Option<forms::Choice>,
    fill: fillsign::FillState,
    pad: Option<sigpad::Pad>,
    cert: digital::Cert,
    text_fill: bool,
    voice: crate::screens::audio::voice_sheet::VoiceSheet,
    voice_start: Option<(usize, Vec2)>,
    /// Where the open voice sheet's comment goes.
    voice_at: (usize, Vec2),
    fill_pending_scribble: Option<Scribble>,
    list: comments::ListState,
    panel: comments::PanelState,
    panel_menu: Option<AnnotId>,
    drag: Option<select::Drag>,
    dropped: Option<select::Dropped>,
    goto: Option<Goto>,
    toasts: Vec<(Option<Icon>, String)>,
    author_open: bool,
    author_text: String,
    /// The signatures were announced for this document.
    announced: bool,
    /// Whether typed form values are offered again (Settings).
    suggest_on: bool,
    /// Markup: the ruler, the lasso being drawn, what was just added (to
    /// select once the document has it), an Add asked for from outside, and
    /// what the viewer is asked for.
    ruler: markup::Ruler,
    lasso: Option<(usize, Vec<Vec2>)>,
    pending_select: Option<(usize, Rect, f64)>,
    queued_add: Option<Add>,
    asks: Vec<Ask>,
}

impl Default for Annotator {
    fn default() -> Self {
        Self {
            prefs: ToolPrefs::default(),
            tool: None,
            last_tool: None,
            queued_tool: None,
            back_pressed: false,
            clock: 0.0,
            page_sizes: Vec::new(),
            pending_text_start: None,
            text_focus: false,
            note_focus: false,
            ink_cache: InkCache::default(),
            pending: Vec::new(),
            pending_cache: InkCache::default(),
            pending_rev: 0,
            pending_seq: 0,
            press: None,
            draw: DrawState::default(),
            markup: MarkupState::default(),
            note: None,
            note_text: String::new(),
            text: None,
            text_text: String::new(),
            hint: Hint::default(),
            selected: None,
            field_edit: None,
            choice: None,
            fill: Default::default(),
            pad: None,
            cert: Default::default(),
            text_fill: false,
            voice: Default::default(),
            voice_start: None,
            voice_at: (0, Vec2::ZERO),
            fill_pending_scribble: None,
            list: Default::default(),
            panel: Default::default(),
            panel_menu: None,
            drag: None,
            dropped: None,
            goto: None,
            toasts: Vec::new(),
            author_open: false,
            author_text: String::new(),
            announced: false,
            suggest_on: true,
            ruler: Default::default(),
            lasso: None,
            pending_select: None,
            queued_add: None,
            asks: Vec::new(),
        }
    }
}

impl Annotator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn tool(&self) -> Option<Tool> {
        self.tool
    }

    /// How many strokes of Draw are not in the document yet.
    pub fn pending_strokes(&self) -> usize {
        self.draw.strokes.len()
    }

    /// Starts `tool` at the next frame.
    pub(crate) fn queued_tool_set(&mut self, tool: Tool) {
        self.queued_tool = Some(tool);
    }

    /// Takes the toasts the tools have to say, for the chrome to show.
    fn flush_toasts(&mut self, ctx: &mut Context) {
        for (icon, text) in self.toasts.drain(..) {
            ctx.toast(icon, text);
        }
    }

    /// Drops what the tiles show by now.
    fn sync(&mut self, ctx_time: f64, map: &dyn PageMap, host: &dyn EditHost) {
        self.clock = ctx_time;
        let generation = host.generation();
        let before = self.pending.len();
        self.pending.retain(|p| {
            let caught_up = generation > p.generation && map.up_to_date(p.annot.id.page);
            !(caught_up || ctx_time - p.at > 4.0)
        });
        if self.pending.len() != before {
            self.pending_rev += 1;
        }
    }

    /// One frame of the overlay on the canvas: the marks the tiles do not
    /// show, sticky notes, the selection, and the active tool's touch layer.
    pub(crate) fn overlay(&mut self, ui: &mut Ui, map: &dyn PageMap, host: &mut dyn EditHost) {
        self.sync(ui.ctx.time, map, host);
        let generation = host.generation();
        let annots = host.annots();
        {
            // What the tiles do not show: drawn by hand.
            let h: &dyn EditHost = &*host;
            paint::annotations(ui, map, &annots, generation, &mut self.ink_cache, |a| !h.tiles_show(a));
        }
        if !self.pending.is_empty() {
            let shown: Vec<Annot> = self.pending.iter().map(|p| p.annot.clone()).collect();
            paint::annotations(ui, map, &shown, self.pending_rev, &mut self.pending_cache, |_| true);
            paint::notes(ui, map, &shown, None);
        }
        paint::notes(ui, map, &annots, self.selected);

        // Form fields and signatures, while no tool is in the way.
        if matches!(self.tool, None | Some(Tool::FillSign)) && host.can_fill_forms() {
            let fields = host.fields();
            paint::field_tints(ui, map, &fields);
        }
        if self.tool.is_none() {
            let sigs = host.signatures();
            paint::signature_badges(ui, map, &sigs);
        }

        // Markup needs the text of the pages in view before a finger lands.
        if matches!(self.tool, Some(Tool::Markup(_))) {
            for page in map.visible() {
                host.page_glyphs(page);
            }
        }
        if let Some(tool) = self.tool {
            // Fill & Sign takes taps only, so pages scroll under one finger,
            // unless a digital signature's box is being placed.
            if tool != Tool::FillSign || self.cert.placing {
                self.tool_layer(ui, map, host, tool);
            }
            match tool {
                Tool::Draw => self.draw_live(ui, map, host),
                Tool::Markup(kind) => self.markup_live(ui, map, kind),
                Tool::FillSign => self.cert_overlay(ui, map),
                Tool::Select => self.lasso_live(ui),
                _ => {}
            }
        }
        self.ruler_overlay(ui, map);
        self.select_added(&annots, ui.ctx.time);
        // After the tool's layer, so a finger on the selection moves it.
        self.selection_overlay(ui, map, host, &annots);
    }

    /// A tap on the pages while no tool is on: selects the comment under
    /// it. `true` takes the tap.
    pub(crate) fn tap(&mut self, map: &dyn PageMap, host: &mut dyn EditHost, at: Vec2) -> bool {
        if self.tool == Some(Tool::FillSign) {
            return self.fill_tap(map, host, at);
        }
        if self.tool.is_some() {
            return false;
        }
        let Some(page) = map.page_at(at) else { return self.selected.take().is_some() };
        let pt = map.to_page(page, at);
        // A form field takes the tap first.
        if host.can_fill_forms() && self.tap_field_at(host, page, pt) {
            return true;
        }
        let annots = host.annots();
        let scale = map.scale(page).max(1e-3);
        let mut found = None;
        for a in paint::on_page(&annots, page).iter().rev() {
            if a.reply_to.is_some() || a.kind.is_fill() {
                continue;
            }
            let hit = if a.kind.is_note() {
                {
                    let d = (map.to_screen(page, paint::note_center(a)) - at).abs();
                    d.x.max(d.y) <= 22.0
                }
            } else {
                a.hit(pt, 4.0 / scale.clamp(0.25, 1.0))
            };
            if hit {
                found = Some(a.id);
                break;
            }
        }
        match found {
            Some(id) => {
                self.selected = Some(id);
                true
            }
            None => self.selected.take().is_some(),
        }
    }
}

/// The tools as the viewer's overlay: the [`Annotator`] and the host it talks
/// to.
pub struct State {
    pub tools: Annotator,
    host: Box<dyn EditHost>,
    /// Where the tools' settings are kept, and what was last written there.
    prefs_file: Option<std::path::PathBuf>,
    saved: ToolPrefs,
    /// The last "Clear suggestions" taken in.
    cleared: u32,
}

/// Counts "Clear suggestions", so tools already open forget theirs too.
static CLEARED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Settings' "Clear suggestions": empties the saved form values.
pub fn clear_suggestions(data_dir: Option<&std::path::Path>) {
    CLEARED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let Some(path) = data_dir.map(|d| d.join("annotate").join("prefs.json")) else { return };
    let Ok(text) = std::fs::read_to_string(&path) else { return };
    let mut prefs = ToolPrefs::default();
    prefs.read_json(&text);
    prefs.suggestions.clear();
    let _ = std::fs::write(path, prefs.to_json());
}

impl State {
    /// Tools over `host`.
    pub fn new(host: Box<dyn EditHost>) -> Self {
        let cleared = CLEARED.load(std::sync::atomic::Ordering::Relaxed);
        Self { tools: Annotator::new(), host, prefs_file: None, saved: ToolPrefs::default(), cleared }
    }

    /// Tools over the backend's document `doc`.
    pub fn for_doc(doc: crate::mock::DocId) -> Self {
        Self::new(Box::new(BackendHost::new(doc)))
    }

    pub fn host(&mut self) -> &mut dyn EditHost {
        &mut *self.host
    }

    /// Reads the document's marks, form fields and signatures from the
    /// backend. Once a frame, before the canvas.
    pub fn sync(&mut self, backend: &mut dyn Backend) {
        self.host.sync(backend);
    }

    /// Sends what the user did to the backend. Once a frame, after the
    /// chrome.
    pub fn flush(&mut self, backend: &mut dyn Backend) {
        let cleared = CLEARED.load(std::sync::atomic::Ordering::Relaxed);
        if self.cleared != cleared {
            self.cleared = cleared;
            self.tools.prefs.suggestions.clear();
            self.saved.suggestions.clear();
        }
        self.host.set_author(self.tools.prefs.author_name().unwrap_or_default());
        self.host.flush(backend);
        self.save_prefs();
    }

    fn save_prefs(&mut self) {
        let Some(path) = &self.prefs_file else { return };
        if self.tools.prefs != self.saved {
            self.saved = self.tools.prefs.clone();
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::write(path, self.saved.to_json());
        }
    }

    /// The tool that is on.
    pub fn tool(&self) -> Option<Tool> {
        self.tools.tool()
    }

    /// Starts a tool, as from the quick toolbar. Tapping the active tool
    /// leaves it.
    pub fn start(&mut self, tool: Tool) {
        self.tools.queued_tool = Some(tool);
    }

    /// A tool, a field, the comment list or a sheet has the top and bottom
    /// bars: the viewer's own stay away. In Markup the viewer keeps its top
    /// bar and its palette takes the bottom one's place ([`Self::markup_on`]);
    /// in Fill & Sign it keeps both, its tool tinted, as Preview's form filling.
    pub fn owns_bars(&self) -> bool {
        let t = &self.tools;
        let other = |x: Tool| !x.in_markup() && x != Tool::FillSign;
        t.tool.is_some_and(other) || (t.tool.is_none() && t.last_tool.is_some_and(other)) || t.editing_field()
    }

    /// A tool of Markup mode is on.
    pub fn markup_on(&self) -> bool {
        self.tools.tool.is_some_and(Tool::in_markup)
    }

    /// Markup mode with `with` in hand, or the tool used last.
    pub fn start_markup(&mut self, with: Option<PaletteTool>) {
        let t = with.unwrap_or(self.tools.prefs.palette_tool);
        if with.is_some() {
            self.tools.prefs.palette_tool = t;
        }
        let tool = self.tools.palette_tool(t);
        if self.tools.tool != Some(tool) {
            self.tools.queued_tool = Some(tool);
        }
    }

    /// Markup mode, with `add` put in the middle of the pages on screen.
    pub fn markup_add(&mut self, add: Add) {
        if !self.markup_on() {
            self.start_markup(None);
        }
        self.tools.queued_add = Some(add);
    }

    /// The app is going away (background, closed): strokes still being drawn
    /// go into the document now, so none are lost if Android ends the app.
    pub fn commit_drawing(&mut self, backend: &mut dyn Backend) {
        if self.tools.tool == Some(Tool::Draw) && !self.tools.draw.strokes.is_empty() {
            let clock = self.tools.clock;
            self.tools.commit_ink(self.host.as_mut(), clock);
            self.host.flush(backend);
        }
    }

    /// Whether Markup's Undo and Redo would do anything.
    pub fn can_undo(&self) -> bool {
        (self.tools.tool == Some(Tool::Draw) && self.tools.draw.can_undo()) || self.host.undo_label().is_some()
    }

    pub fn can_redo(&self) -> bool {
        (self.tools.tool == Some(Tool::Draw) && self.tools.draw.can_redo()) || self.host.redo_label().is_some()
    }

    /// Markup's Undo: the stroke drawn last, or the document's last change.
    pub fn undo(&mut self) {
        let t = &mut self.tools;
        if t.tool == Some(Tool::Draw) && t.draw.can_undo() {
            if t.draw.undo() {
                self.host.undo();
            }
        } else if self.host.undo_label().is_some() {
            self.host.undo();
        }
    }

    pub fn redo(&mut self) {
        let t = &mut self.tools;
        if t.tool == Some(Tool::Draw) && t.draw.can_redo() {
            if t.draw.redo() {
                self.host.redo();
            }
        } else if self.host.redo_label().is_some() {
            self.host.redo();
        }
    }

    /// A mark is selected (the lasso's, or one just added).
    pub fn has_selection(&self) -> bool {
        self.tools.selected.is_some()
    }

    /// What Markup asks of the viewer (a picture, Add Link).
    pub fn take_asks(&mut self) -> Vec<Ask> {
        std::mem::take(&mut self.tools.asks)
    }

    /// The Back key or gesture: takes it when something of the tools is open
    /// (a picker, a text, a tool). The viewer leaves when this is `false`.
    pub fn back(&mut self) -> bool {
        let work = self.tools.has_back_work();
        self.tools.back_pressed |= work;
        work
    }

    /// Highlights, underlines or strikes through text, as from the text
    /// selection's menu (`rects` is one per line, in page points).
    /// `color` picked in the selection menu becomes the saved one.
    pub fn mark_text(&mut self, kind: MarkupKind, page: usize, rects: Vec<Rect>, color: Option<model::Rgb>) {
        if !rects.is_empty() && self.host.can_annotate() {
            if let Some(rgb) = color {
                self.tools.prefs.set_color(kind.style(), rgb);
            }
            self.tools.commit_markup(&mut *self.host, kind, page, rects);
        }
    }

    /// "Add comment" on selected text: a note bar whose post makes a
    /// highlight that carries the note.
    pub fn comment_on_text(&mut self, page: usize, rects: Vec<Rect>) {
        if rects.is_empty() || !self.host.can_annotate() {
            return;
        }
        let at = rects[0].min;
        self.tools.note = Some(NotePrompt { page, at, selection: rects, reply_to: None });
        self.tools.note_text.clear();
        self.tools.note_focus = true;
    }

    /// "Add comment" from the page menu: a note bar for a note at `at`.
    pub fn note_at(&mut self, page: usize, at: Vec2) {
        if self.host.can_annotate() {
            self.tools.note = Some(NotePrompt { page, at, selection: Vec::new(), reply_to: None });
            self.tools.note_text.clear();
            self.tools.note_focus = true;
        }
    }

    /// "Add text" from the page menu: a text box typed at `at`.
    pub fn text_at(&mut self, page: usize, at: Vec2) {
        if self.host.can_annotate() {
            self.tools.pending_text_start = Some(TextPrompt { page, at });
        }
    }

    /// Leaves the active tool, committing what it has.
    pub fn leave_tool(&mut self) {
        self.tools.leave(&mut *self.host);
    }

    /// Opens the Comment List (More menu).
    pub fn open_comments(&mut self) {
        self.tools.open_comments();
    }

    /// Tells the host where the app keeps its files (digital IDs).
    pub fn set_data_dir(&mut self, dir: Option<std::path::PathBuf>) {
        if self.prefs_file.is_none()
            && let Some(d) = &dir
        {
            let path = d.join("annotate").join("prefs.json");
            if let Ok(text) = std::fs::read_to_string(&path) {
                self.tools.prefs.read_json(&text);
            }
            self.saved = self.tools.prefs.clone();
            self.prefs_file = Some(path);
        }
        self.host.set_data_dir(dir);
    }

    /// Opens the Signatures sheet (More menu).
    pub fn open_signatures(&mut self) {
        self.tools.open_signatures();
    }

    /// Where the reading should go (a comment picked in the list).
    pub fn take_goto(&mut self) -> Option<Goto> {
        self.tools.goto.take()
    }

    /// Draws the tools' bars, pickers, bars for text, dialogs and sheets over
    /// the canvas.
    pub fn chrome(&mut self, ctx: &mut Context, info: &Chrome, map: &canvas::PageMap) {
        self.tools.chrome(ctx, info, map, &mut *self.host);
    }
}

impl Overlay for State {
    fn takes_touch(&self) -> bool {
        match self.tools.tool {
            Some(Tool::FillSign) => self.tools.cert.placing,
            t => t.is_some(),
        }
    }

    fn show(&mut self, ui: &mut Ui, map: &canvas::PageMap) {
        self.tools.overlay(ui, map, &mut *self.host);
    }

    fn tap(&mut self, map: &canvas::PageMap, at: Vec2) -> bool {
        self.tools.tap(map, &mut *self.host, at)
    }
}
