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
mod link;
pub mod measure;
pub mod memory;
pub mod model;
pub mod paint;
pub mod pickers;
mod reveal;
mod screen;
mod select;
mod service;
mod sigpad;
mod spellbar;
mod voiceplay;
pub mod snap;
pub mod textbox;
pub mod tools;

use rust_glass::prelude::*;

use crate::backend::Backend;
use crate::screens::viewer::canvas::{self, Overlay};

pub use backend_host::BackendHost;
pub use commit::{NotePrompt, TextPrompt};
pub use host::{EditHost, PageMap};
pub use measure::MeasureMode;
pub use memory::MemoryHost;
pub use tools::{CommentMode, MarkupKind, Tool, ToolPrefs};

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
    measure: measure::MeasureState,
    link: link::LinkState,
    /// Engine tool calls to make, and what they answered.
    jobs: Vec<service::Job>,
    answers: Vec<service::Answer>,
    leave_after_link: bool,
    /// Words typed into form fields before, newest first.
    suggestions: Vec<String>,
    offer_suggestions: bool,
    sound: voiceplay::VoicePlayer,
    reveal_kb: f32,
    announced: bool,
    announce_until: Option<f64>,
    spell_text: spellbar::Speller,
    spell_note: spellbar::Speller,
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
            measure: Default::default(),
            link: Default::default(),
            jobs: Vec::new(),
            answers: Vec::new(),
            leave_after_link: false,
            suggestions: Vec::new(),
            offer_suggestions: true,
            sound: Default::default(),
            reveal_kb: 0.0,
            announced: false,
            announce_until: None,
            spell_text: Default::default(),
            spell_note: Default::default(),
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
            self.tool_layer(ui, map, host, tool);
            match tool {
                Tool::Draw => self.draw_live(ui, map),
                Tool::Markup(kind) => self.markup_live(ui, map, kind),
                Tool::FillSign => self.cert_overlay(ui, map),
                Tool::Measure => self.measure_live(ui, map),
                Tool::AddLink => self.link_live(ui, map),
                _ => {}
            }
        }
        // After the tool's layer, so a finger on the selection moves it.
        self.selection_overlay(ui, map, host, &annots);
    }

    /// A tap on the pages while no tool is on: selects the comment under
    /// it. `true` takes the tap.
    pub(crate) fn tap(&mut self, map: &dyn PageMap, host: &mut dyn EditHost, at: Vec2) -> bool {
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
    /// The document, for the engine tools (measuring, links, voice comments).
    doc: Option<crate::mock::DocId>,
    tickets: Vec<(crate::backend::Ticket, service::Purpose)>,
    prefs_loaded: bool,
    /// The author as Settings and the tools last agreed on it.
    author_seen: String,
}

impl State {
    /// Tools over `host`.
    pub fn new(host: Box<dyn EditHost>) -> Self {
        Self {
            tools: Annotator::new(),
            host,
            doc: None,
            tickets: Vec::new(),
            prefs_loaded: false,
            author_seen: String::new(),
        }
    }

    /// Tools over the backend's document `doc`.
    pub fn for_doc(doc: crate::mock::DocId) -> Self {
        let mut s = Self::new(Box::new(BackendHost::new(doc)));
        s.doc = Some(doc);
        s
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
        self.host.set_author(self.tools.prefs.author_name().unwrap_or_default());
        self.host.flush(backend);
        self.run_jobs(backend);
    }

    /// Sends the engine tool calls the tools queued and collects the answers.
    fn run_jobs(&mut self, backend: &mut dyn Backend) {
        for job in std::mem::take(&mut self.tools.jobs) {
            match self.doc {
                Some(doc) => {
                    let t = backend.tool(doc, job.tool, &job.args.to_string());
                    self.tickets.push((t, job.purpose));
                }
                None => self.tools.answers.push(service::Answer {
                    purpose: job.purpose,
                    result: Err("This can't be done here.".into()),
                }),
            }
        }
        if self.doc.is_none() {
            return;
        }
        for (ticket, purpose) in std::mem::take(&mut self.tickets) {
            match backend.take_done(ticket) {
                Some(done) => {
                    let result = done.map_err(|e| e.to_string()).map(|text| {
                        serde_json::from_str(&text).unwrap_or(serde_json::Value::Null)
                    });
                    self.tools.answers.push(service::Answer { purpose, result });
                }
                None => self.tickets.push((ticket, purpose)),
            }
        }
    }

    /// Starts the Measure tool (distance, perimeter, area, scale).
    pub fn start_measure(&mut self) {
        self.start(Tool::Measure);
    }

    /// Starts the Add link tool (drag a box, choose where it goes).
    pub fn start_add_link(&mut self) {
        self.start(Tool::AddLink);
    }

    /// Keeps the tools' settings, the author's name and the form suggestions
    /// in step with the app's saved data. Once a frame.
    pub fn sync_prefs(&mut self, data: &mut crate::mock::Data) {
        self.host.set_data_dir(data.data_dir.clone());
        if !self.prefs_loaded {
            self.prefs_loaded = true;
            if !data.viewer_prefs.tools.is_empty() {
                self.tools.prefs = ToolPrefs::from_json(&data.viewer_prefs.tools);
            }
            self.tools.suggestions = data.viewer_prefs.suggestions.clone();
            if !data.prefs.author.trim().is_empty() {
                self.tools.prefs.author = data.prefs.author.clone();
                self.tools.prefs.author_asked = true;
            }
            self.author_seen = data.prefs.author.clone();
        }
        // The name is Settings' too: whichever side changed wins.
        if data.prefs.author != self.author_seen {
            self.tools.prefs.author = data.prefs.author.clone();
            self.author_seen = data.prefs.author.clone();
        } else if self.tools.prefs.author != self.author_seen {
            data.prefs.author = self.tools.prefs.author.clone();
            self.author_seen = self.tools.prefs.author.clone();
        }
        self.tools.offer_suggestions = data.prefs.offer_suggestions;
        let json = self.tools.prefs.to_json();
        if json != data.viewer_prefs.tools {
            data.viewer_prefs.tools = json;
        }
        if data.viewer_prefs.suggestions != self.tools.suggestions {
            if data.prefs.offer_suggestions {
                data.viewer_prefs.suggestions = self.tools.suggestions.clone();
            } else {
                // Settings cleared them (or turned them off): forget ours too.
                self.tools.suggestions = data.viewer_prefs.suggestions.clone();
            }
        }
    }

    /// Starts a tool, as from the quick toolbar. Tapping the active tool
    /// leaves it.
    pub fn start(&mut self, tool: Tool) {
        self.tools.queued_tool = Some(tool);
    }

    /// A tool, a field, the comment list or a sheet has the top and bottom
    /// bars: the viewer's own stay away.
    pub fn owns_bars(&self) -> bool {
        self.tools.tool.is_some() || self.tools.last_tool.is_some() || self.tools.editing_field()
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
    pub fn mark_text(&mut self, kind: MarkupKind, page: usize, rects: Vec<Rect>) {
        if !rects.is_empty() && self.host.can_annotate() {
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
        self.tools.tool.is_some()
    }

    fn show(&mut self, ui: &mut Ui, map: &canvas::PageMap) {
        self.tools.overlay(ui, map, &mut *self.host);
    }

    fn tap(&mut self, map: &canvas::PageMap, at: Vec2) -> bool {
        self.tools.tap(map, &mut *self.host, at)
    }
}
