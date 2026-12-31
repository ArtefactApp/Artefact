//! Pages: the document's pages as a grid of thumbnails.
//!
//! Viewing, a tap goes to that page. Organizing, pages are ticked and then
//! turned, deleted or extracted, and new ones are inserted. In both, a page is
//! picked up by holding it (or, organizing, by its grip) and carried to a new
//! place; the grid scrolls when the finger nears its edge. A long press also
//! opens a menu of page tools. The same grid picks the pages of an export as
//! pictures.
//!
//! Everything about the document goes through `data.backend`: `info` for the
//! pages and their sizes, thumbnails posted as the list of what is on screen
//! (and a margin) and taken as they are drawn, `page_op` for the edits with
//! their tickets, `undo` and `redo`. Nothing blocks the frame.
//!
//! Other screens drive it with [`request`] (right before pushing
//! `Route::Pages`: the mode to open in and the page being read) and read what
//! it leaves with [`take_jump`], [`take_follow_up`] and
//! [`take_insert_scan_at`]. The page menu of Word, slides and text is [`PageMenu`].

mod bar;
mod export;
mod grid;
pub(crate) mod icons;
mod insert;
mod menu;
pub(crate) mod thumbs;
mod undo;

#[cfg(test)]
mod captures;

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

use rust_glass::input::Key;
use rust_glass::motion::tween;
use rust_glass::prelude::*;
use rust_glass::widgets::scroll::{scroll_offset, set_scroll_offset};

use crate::backend::{Backend, DocInfo, Fetch, PageOp, Result as BackendResult, Ticket};
use crate::kit::fonts::Face;
use crate::kit::text::shaded_text;
use crate::mock::{Data, DocId};
use crate::kit::doc_shell::{self, BUTTON, Metrics, Symbol};
use crate::screens::viewer::icons::Glyph as Glyph2;
use crate::shell::{Nav, Route, ToolKind};
use grid::{Ev, Geometry, Grid, PageView, View};
use icons::Glyph;
use insert::{Insert, Source, Spot};
use menu::GridAction;

pub use export::Format;
pub use menu::{PageMenu, PageMenuSpec, PageTool};

/// The id of the scroll area of the grid.
const GRID: &str = "pages grid";

/// The tag of the file picker's answer for "From another file".
const INSERT_PICK: &str = "pages-insert";

/// What another screen asks of Pages before pushing `Route::Pages`, and what
/// Pages leaves for it after it closes. They are kept per thread (the UI's),
/// so a screen that has no access to this one's state can still use them.
type Request = (DocId, usize, Mode);

#[derive(Clone, Copy, Default)]
struct Outbox {
    jump: Option<(DocId, usize)>,
    follow: Option<(DocId, FollowUp)>,
    scan_at: Option<(DocId, usize)>,
}

thread_local! {
    static INBOX: std::cell::Cell<Option<Request>> = const { std::cell::Cell::new(None) };
    /// A file to put into a document when Pages is drawn again: (document,
    /// file, index).
    static QUEUED: std::cell::RefCell<Option<(DocId, PathBuf, usize)>> = const { std::cell::RefCell::new(None) };
    static OUTBOX: std::cell::Cell<Outbox> = const { std::cell::Cell::new(Outbox { jump: None, follow: None, scan_at: None }) };
}

/// Asks for Pages to open on `doc` at `page` (the page being read) in
/// `mode`. Call it right before `nav.push(Route::Pages(doc))`.
pub fn request(doc: DocId, page: usize, mode: Mode) {
    INBOX.set(Some((doc, page, mode)));
}

/// The page the user tapped to go to in `doc`, once, after Pages closed.
pub fn take_jump(doc: DocId) -> Option<usize> {
    let mut o = OUTBOX.get();
    let page = o.jump.take().filter(|j| j.0 == doc).map(|j| j.1);
    OUTBOX.set(o);
    page
}

/// What the viewer of `doc` is to do after Pages closed, once.
pub fn take_follow_up(doc: DocId) -> Option<FollowUp> {
    let mut o = OUTBOX.get();
    let f = o.follow.take().filter(|f| f.0 == doc).map(|f| f.1);
    OUTBOX.set(o);
    f
}

/// Where the pages of a scan are to go in `doc`, once Scan is done, 0-based.
pub fn take_insert_scan_at(doc: DocId) -> Option<usize> {
    let mut o = OUTBOX.get();
    let at = o.scan_at.take().filter(|s| s.0 == doc).map(|s| s.1);
    OUTBOX.set(o);
    at
}

/// Asks for the pages of a scan to go into `doc` at `at` (0-based), from a
/// screen other than this one (the viewer's thumbnails); push Scan after.
/// That screen takes them with [`take_queued`] once Scan is back.
pub fn request_scan(doc: DocId, at: usize) {
    leave(|o| o.scan_at = Some((doc, at)));
}

/// A scanned file that is to go into `doc`, once: the file and the index.
pub fn take_queued(doc: DocId) -> Option<(PathBuf, usize)> {
    QUEUED.with_borrow_mut(|q| q.take_if(|q| q.0 == doc)).map(|q| (q.1, q.2))
}

/// The document a scan's pages are to go into (Pages ▸ Insert ▸ From a scan),
/// while Scan is open for it.
pub fn scan_target() -> Option<DocId> {
    OUTBOX.get().scan_at.map(|s| s.0)
}

/// Scan saved its pages as the PDF at `path` for the document of
/// [`scan_target`]: they go into it where Insert said (when Pages is back), and
/// no new file is made.
pub fn deliver_scan(path: std::path::PathBuf) {
    let Some((doc, at)) = OUTBOX.get().scan_at else { return };
    QUEUED.set(Some((doc, path, at)));
    leave(|o| o.scan_at = None);
}

/// Call after the Scan screen is drawn. When a scan was asked for from the
/// Insert sheet and has been saved, its pages go into that document and Pages
/// comes back; leaving the scanner any other way forgets the request.
pub fn after_scan(nav: &mut Nav, data: &mut Data) {
    let Some((doc, at)) = OUTBOX.get().scan_at else { return };
    match nav.current() {
        Route::ToolScreen(ToolKind::Scan) => return,
        Route::Viewer(new) if new != doc => {
            if let Some(path) = data.backend.path(new) {
                QUEUED.set(Some((doc, path, at)));
                nav.back();
            }
        }
        _ => {}
    }
    leave(|o| o.scan_at = None);
}

fn leave(f: impl FnOnce(&mut Outbox)) {
    let mut o = OUTBOX.get();
    f(&mut o);
    OUTBOX.set(o);
}

/// What the screen is for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// Looking: a tap goes to the page.
    #[default]
    Viewing,
    /// Ticking pages to turn, delete, extract; inserting.
    Organizing,
    /// Ticking the pages to save as pictures.
    PickImages(Format),
}

impl Mode {
    fn selecting(self) -> bool {
        self != Mode::Viewing
    }
}

/// What the viewer should do once Pages has closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FollowUp {
    /// Enter Edit PDF.
    EditPdf,
}

/// An edit running in the backend.
struct Pending {
    ticket: Ticket,
    what: What,
}

enum What {
    Edit(PageOp),
    Undo,
    Redo,
}

/// A change the user is asked to confirm first, as in the Kotlin app: moving
/// a page, turning pages, deleting pages.
#[derive(Clone, Debug, PartialEq)]
enum Ask {
    /// The grid already shows the move; "no" puts the page back.
    Move {
        from: usize,
        to: usize,
    },
    Rotate {
        pages: Vec<u32>,
        degrees: i32,
    },
    Delete {
        pages: Vec<u32>,
    },
}

/// What the drawn frame asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Act {
    /// Back, or Done.
    Lead,
    Undo(undo::Choice),
    /// "All" or "None" of the picker.
    TickAll(bool),
    Bar(usize),
    Grid(Ev),
}

/// The screen's state.
#[derive(Default)]
pub struct State {
    doc: Option<DocId>,
    mode: Mode,
    /// Opened straight into organizing or picking: Back leaves.
    from_organizing: bool,
    /// The page being read, highlighted when viewing.
    current: usize,
    pages: Vec<PageView>,
    next_id: u64,
    info: Option<Arc<DocInfo>>,
    /// The generation the page list was last made from.
    info_gen: u64,
    synced: bool,
    /// The next sync makes new ids (undo, a refused edit, a new file).
    fresh_ids: bool,
    ticks: BTreeSet<usize>,
    /// Organizing begins with the page being read ticked.
    tick_first: bool,
    thumbs: thumbs::Thumbs,
    grid: Grid,
    pending: Vec<Pending>,
    insert: Insert,
    /// The pages the Delete alert is about.
    ask: Option<Ask>,
    ask_open: bool,
    /// The alert was open last frame: closing without Delete, Rotate or Move
    /// is a "no".
    ask_was_open: bool,
    export: export::Export,
    export_out: Option<export::Outcome>,
    /// Where extracted files and pictures go, instead of the usual folders.
    out_dir: Option<PathBuf>,
    scroll_to: Option<usize>,
    closed_at: Option<f64>,
    failure: Option<String>,
    /// Where the file being picked is to go.
    file_at: Option<usize>,
    /// The app's files (`data.data_dir`).
    data_dir: Option<PathBuf>,
    #[cfg(test)]
    seen: Vec<(usize, Rect)>,
}

impl State {
    /// [`request`], from the state.
    pub fn open(&mut self, doc: DocId, page: usize, mode: Mode) {
        request(doc, page, mode);
    }

    /// The page the user tapped to go to, once, after Pages closed.
    pub fn take_jump(&mut self) -> Option<usize> {
        self.doc.and_then(take_jump)
    }

    /// What the viewer is to do after Pages closed, once.
    pub fn take_follow_up(&mut self) -> Option<FollowUp> {
        self.doc.and_then(take_follow_up)
    }

    /// Where the pages of a scan are to go, once Scan is done, 0-based.
    pub fn take_insert_scan_at(&mut self) -> Option<usize> {
        self.doc.and_then(take_insert_scan_at)
    }

    /// Sends extracted files and pictures to `dir` instead of Downloads and
    /// Pictures.
    pub fn set_output_dir(&mut self, dir: PathBuf) {
        self.out_dir = Some(dir);
    }

    /// Lets go of the thumbnails held (the screen is not on top).
    pub fn release(&mut self, ctx: &mut Context) {
        self.thumbs.clear(ctx);
    }

    /// The mode it is in.
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// The pages ticked, in order.
    pub fn ticked(&self) -> Vec<usize> {
        self.ticks.iter().copied().collect()
    }

    /// How many pages the grid shows.
    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    /// Whether an edit is still running.
    pub fn editing(&self) -> bool {
        !self.pending.is_empty()
    }

    /// How many thumbnails are held, for tests.
    #[cfg(test)]
    pub fn held_pictures(&self) -> usize {
        self.thumbs.count()
    }

    fn reset(&mut self, ctx: &mut Context) {
        self.thumbs.clear(ctx);
        self.grid.reset();
        self.doc = None;
        self.mode = Mode::Viewing;
        self.from_organizing = false;
        self.current = 0;
        self.pages.clear();
        self.info = None;
        self.info_gen = 0;
        self.synced = false;
        self.fresh_ids = false;
        self.ticks.clear();
        self.tick_first = false;
        self.pending.clear();
        self.insert = Insert::default();
        self.ask = None;
        self.ask_open = false;
        self.ask_was_open = false;
        self.export = export::Export::default();
        self.export_out = None;
        self.scroll_to = None;
        self.closed_at = None;
        self.failure = None;
        self.file_at = None;
    }

    fn enter(&mut self, ctx: &mut Context, doc: DocId) {
        // A closed screen is made new when it is opened again, once the old
        // page has left.
        if self.closed_at.is_some_and(|t| ctx.time - t > 0.8) {
            self.reset(ctx);
        }
        let asked = INBOX.get().filter(|r| r.0 == doc);
        if let Some((_, page, mode)) = asked {
            INBOX.set(None);
            self.reset(ctx);
            self.doc = Some(doc);
            self.current = page;
            self.mode = mode;
            self.from_organizing = mode.selecting();
            self.tick_first = mode.selecting();
            self.scroll_to = Some(page);
        } else if self.doc != Some(doc) {
            self.reset(ctx);
            self.doc = Some(doc);
        }
    }

    fn selecting(&self) -> bool {
        self.mode.selecting()
    }

    fn fresh_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    /// Makes the page list from the document's info.
    fn sync(&mut self, info: &Arc<DocInfo>) {
        self.info = Some(info.clone());
        if self.synced && info.generation == self.info_gen {
            return;
        }
        let n = info.pages.len();
        if self.synced && !self.fresh_ids && self.pages.len() == n {
            // The same pages, in the order they were put in: only sizes.
            for (v, p) in self.pages.iter_mut().zip(&info.pages) {
                v.width = p.width;
                v.height = p.height;
                v.rotation = p.rotation;
            }
        } else {
            let views: Vec<PageView> = info
                .pages
                .iter()
                .map(|p| PageView { id: 0, width: p.width, height: p.height, rotation: p.rotation })
                .collect();
            self.pages = views
                .into_iter()
                .map(|mut v| {
                    v.id = self.fresh_id();
                    v
                })
                .collect();
            self.grid.prune(&self.pages);
            self.ticks.retain(|i| *i < n);
        }
        self.fresh_ids = false;
        self.info_gen = info.generation;
        if !self.synced {
            self.current = self.current.min(n.saturating_sub(1));
            if self.tick_first && self.ticks.is_empty() && n > 0 {
                self.ticks.insert(self.current);
            }
            self.tick_first = false;
        }
        self.synced = true;
    }

    /// Takes in what the backend finished: edits, the info, pictures.
    fn pump(&mut self, ctx: &mut Context, data: &mut Data, doc: DocId) {
        self.data_dir.clone_from(&data.data_dir);
        {
            let backend: &mut dyn Backend = &mut *data.backend;
            let mut i = 0;
            while i < self.pending.len() {
                match backend.take_done(self.pending[i].ticket) {
                    Some(result) => {
                        let p = self.pending.remove(i);
                        self.finished(ctx, p, result);
                    }
                    None => i += 1,
                }
            }
            match backend.info(doc) {
                Fetch::Ready(info) => {
                    if self.pending.is_empty() {
                        self.sync(&info);
                    } else {
                        self.info = Some(info);
                    }
                }
                Fetch::Failed(e) => self.failure = Some(e.to_string()),
                Fetch::Pending => {}
            }
            for (key, image) in backend.take_thumbnails(doc) {
                if !self.export.accept(&key, &image) {
                    self.thumbs.ingest(ctx, key, image);
                }
            }
            if let Some(info) = self.info.clone()
                && let Some(out) = self.export.step(backend, &info)
            {
                self.export_out = Some(out);
                self.thumbs.forget_posted();
            }
        }
        // The files list shows the page count the document has now.
        if self.synced
            && self.pending.is_empty()
            && let Some(d) = data.documents.iter_mut().find(|d| d.id == doc)
            && d.pages as usize != self.pages.len()
        {
            d.pages = self.pages.len() as u32;
        }
        if !self.pending.is_empty() || self.export.active() || data.backend.busy() {
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        }
    }

    /// An edit came back.
    fn finished(&mut self, ctx: &mut Context, p: Pending, result: BackendResult<String>) {
        match result {
            Ok(_) => match p.what {
                What::Edit(PageOp::Move { from, to }) => {
                    ctx.toast(Some(Icon::Check), format!("Page {} moved to {}", from + 1, to + 1));
                }
                What::Edit(PageOp::Delete { pages }) => {
                    let n = pages.len();
                    ctx.toast(
                        Some(Icon::Trash),
                        if n == 1 { "Page deleted".into() } else { format!("{n} pages deleted") },
                    );
                }
                What::Edit(PageOp::Extract { out, .. }) => {
                    let name = out.file_name().map_or_else(String::new, |f| f.to_string_lossy().into_owned());
                    if self.out_dir.is_some() {
                        ctx.toast(Some(Icon::Check), format!("Saved {name} to the output folder"));
                    } else {
                        // Into Downloads, which says so itself.
                        crate::host::hand_file(
                            ctx,
                            self.data_dir.as_deref(),
                            &out,
                            &name,
                            crate::host::Hand::Downloads,
                        );
                    }
                }
                What::Edit(PageOp::InsertBlank { .. } | PageOp::InsertFile { .. }) => {
                    ctx.toast(Some(Icon::Check), "Page added");
                }
                _ => {}
            },
            Err(e) => {
                ctx.toast(Some(Icon::Warning), e.to_string());
                // What was shown ahead of the backend is not what is there.
                self.fresh_ids = true;
                self.info_gen = u64::MAX;
            }
        }
    }

    // ------------------------------------------------------------ edits

    fn doc_title(&self) -> String {
        self.info
            .as_ref()
            .map(|i| {
                i.title.clone().filter(|t| !t.trim().is_empty()).unwrap_or_else(|| strip_extension(&i.name))
            })
            .unwrap_or_else(|| "Pages".into())
    }

    /// Shows an edit in the grid at once and asks the backend for it.
    fn run(&mut self, ctx: &mut Context, backend: &mut dyn Backend, op: PageOp) {
        self.local(ctx, &op);
        self.send(ctx, backend, op);
    }

    /// Asks the backend for an edit the grid already shows.
    fn send(&mut self, ctx: &mut Context, backend: &mut dyn Backend, op: PageOp) {
        let Some(doc) = self.doc else { return };
        let ticket = backend.page_op(doc, op.clone());
        self.pending.push(Pending { ticket, what: What::Edit(op) });
        ctx.request_repaint();
    }

    /// What an edit does to the grid before the backend has answered.
    fn local(&mut self, ctx: &mut Context, op: &PageOp) {
        let n = self.pages.len();
        match op {
            PageOp::Rotate { pages, degrees } => {
                for &p in pages {
                    if let Some(v) = self.pages.get_mut(p as usize) {
                        if degrees.rem_euclid(180) != 0 {
                            std::mem::swap(&mut v.width, &mut v.height);
                        }
                        v.rotation = ((v.rotation as i32 + degrees).rem_euclid(360)) as u16;
                    }
                }
                // A turned page's picture is wrong now; its paper waits for
                // the new one.
                self.thumbs.follow(ctx, |i| if pages.contains(&i) { None } else { Some(i) });
            }
            PageOp::Delete { pages } => {
                let mut gone: Vec<usize> = pages.iter().map(|p| *p as usize).collect();
                gone.sort_unstable();
                gone.dedup();
                for p in gone.iter().rev() {
                    if *p < self.pages.len() {
                        self.pages.remove(*p);
                    }
                }
                self.ticks.clear();
                self.thumbs.follow(ctx, |i| {
                    let i = i as usize;
                    if gone.contains(&i) {
                        None
                    } else {
                        Some((i - gone.iter().filter(|g| **g < i).count()) as u32)
                    }
                });
                self.current = self.current.min(self.pages.len().saturating_sub(1));
            }
            PageOp::Move { from, to } => {
                let (from, to) = (*from as usize, (*to as usize).min(n.saturating_sub(1)));
                if from < n {
                    let v = self.pages.remove(from);
                    self.pages.insert(to, v);
                    let at = |i: usize| remap_move(i, from, to);
                    self.ticks = self.ticks.iter().map(|i| at(*i)).collect();
                    self.thumbs.follow(ctx, |i| Some(at(i as usize) as u32));
                    self.current = at(self.current);
                }
            }
            PageOp::InsertBlank { at } => {
                let at = (*at as usize).min(n);
                let like = self.pages.get(at.saturating_sub(1)).or(self.pages.first()).copied();
                if let Some(like) = like {
                    let id = self.fresh_id();
                    self.pages.insert(at, PageView { id, rotation: 0, ..like });
                    self.ticks = self.ticks.iter().map(|i| if *i >= at { i + 1 } else { *i }).collect();
                    self.thumbs.follow(ctx, |i| Some(if i as usize >= at { i + 1 } else { i }));
                    if self.current >= at {
                        self.current += 1;
                    }
                }
            }
            // The pages are not known until the backend says.
            PageOp::InsertFile { .. } => self.fresh_ids = true,
            PageOp::Extract { .. } => {}
        }
    }

    /// The pages an action on `page` is for: the ticked ones when it is one
    /// of them, else it alone.
    fn targets(&self, page: usize) -> Vec<u32> {
        if self.selecting() && self.ticks.contains(&page) {
            self.ticks.iter().map(|p| *p as u32).collect()
        } else {
            vec![page as u32]
        }
    }

    fn rotate(&mut self, pages: Vec<u32>, degrees: i32) {
        if !pages.is_empty() {
            self.ask = Some(Ask::Rotate { pages, degrees });
            self.ask_open = true;
        }
    }

    fn ask_delete(&mut self, pages: Vec<u32>) {
        if !pages.is_empty() && pages.len() < self.pages.len() {
            self.ask = Some(Ask::Delete { pages });
            self.ask_open = true;
        }
    }

    fn extract(&mut self, ctx: &mut Context, backend: &mut dyn Backend, pages: Vec<u32>) {
        if pages.is_empty() {
            return;
        }
        let dir = self.out_dir.clone().unwrap_or_else(|| share_dir(self.data_dir.as_deref()));
        let _ = std::fs::create_dir_all(&dir);
        let out = dir.join(format!("Pages from {}.pdf", self.doc_title()));
        self.run(ctx, backend, PageOp::Extract { pages, out });
    }

    fn undo(&mut self, ctx: &mut Context, backend: &mut dyn Backend, redo: bool) {
        let Some(doc) = self.doc else { return };
        let (ticket, what) =
            if redo { (backend.redo(doc), What::Redo) } else { (backend.undo(doc), What::Undo) };
        self.pending.push(Pending { ticket, what });
        self.fresh_ids = true;
        self.ticks.clear();
        ctx.request_repaint();
    }

    fn save_images(&mut self, ctx: &mut Context, format: Format, share: bool) {
        let (Some(doc), Some(info)) = (self.doc, self.info.clone()) else { return };
        if self.ticks.is_empty() || self.export.active() {
            return;
        }
        let pages: Vec<u32> = self.ticks.iter().map(|p| *p as u32).collect();
        // Pictures that go on to the phone's gallery or share sheet are made
        // in `share/` of the app's files.
        let dir = self.out_dir.clone().unwrap_or_else(|| {
            if share || crate::host::ANDROID {
                share_dir(self.data_dir.as_deref())
            } else {
                export::pictures_dir()
            }
        });
        let wake = ctx.waker().map(|w| Arc::new(move || w.wake()) as Arc<dyn Fn() + Send + Sync>);
        self.export.start(doc, info.generation, pages, format, share, &self.doc_title(), dir, wake);
    }

    // ------------------------------------------------------------ the frame

    fn busy_text(&self) -> Option<String> {
        if let Some((k, n)) = self.export.progress() {
            return Some(if n == 1 {
                "Saving the picture\u{2026}".into()
            } else {
                format!("Saving picture {k} of {n}\u{2026}")
            });
        }
        self.pending
            .iter()
            .any(|p| matches!(p.what, What::Edit(PageOp::Extract { .. })))
            .then(|| "Extracting\u{2026}".into())
    }

    fn can_edit(&self) -> bool {
        self.info.as_ref().is_some_and(|i| i.read_only.is_none()) && !matches!(self.mode, Mode::PickImages(_))
    }

    fn title(&self) -> String {
        match self.mode {
            Mode::Viewing => "Pages".into(),
            Mode::Organizing if self.ticks.is_empty() => "Organize".into(),
            _ if self.ticks.is_empty() => "Select pages".into(),
            _ => format!("Selected {}", self.ticks.len()),
        }
    }

    /// The room the grid has, the cards' geometry and the size to ask
    /// thumbnails at.
    fn plan(&self, ctx: &Context, area: Rect) -> Plan {
        let head = Metrics::new(ctx, area).top + BUTTON + 10.0;
        let view = Rect { min: vec2(area.min.x, head), max: area.max };
        let geo = Geometry::new(view.width(), ctx.screen.width() > ctx.screen.height());
        let long = (geo.card.x * 0.736).max(geo.card.y * 0.716);
        let max_side =
            (((long * ctx.pixels_per_point * 1.15) / 32.0).ceil() * 32.0).clamp(128.0, 768.0) as u32;
        Plan { view, geo, room: bar::room(ctx), max_side }
    }

    fn layout(&mut self, ui: &mut Ui, area: Rect, backend: &mut dyn Backend, acts: &mut Vec<Act>) {
        let plan = self.plan(ui.ctx, area);
        self.header(ui, area, acts);
        // A document that would not open says so, where its pages would be.
        if !self.synced
            && let Some(why) = &self.failure
        {
            let dark = ui.ctx.theme.dark;
            let ink = Surface::Content { dark }.secondary_color();
            let l =
                ui.layout_text(why, &Face::Outfit(500).at(16.0).wrap((plan.view.width() - 64.0).max(120.0)));
            let at = plan.view.center() - l.size * 0.5;
            ui.painter().text(at, &l, ink);
        }
        let n = self.pages.len();
        let selecting = self.selecting();
        let editable = self.can_edit() && self.pending.is_empty();
        let can_drag = editable && n > 1 && !self.export.active();
        let view = plan.view;
        let doc = self.doc;
        let mut grid_acts: Vec<Ev> = Vec::new();
        ui.in_rect("pages grid area", view, |ui| {
            let total = plan.geo.total_height(n);
            let max = (total + 4.0 + plan.room - view.height()).max(0.0);
            let mut off = scroll_offset(ui, GRID).y;
            if self.synced
                && let Some(slot) = self.scroll_to.take()
            {
                off = plan.geo.offset_of(slot).min(max);
                set_scroll_offset(ui, GRID, vec2(0.0, off));
            }
            let nudge = std::mem::take(&mut self.grid.nudge);
            if nudge != 0.0 {
                off = (off + nudge).clamp(0.0, max);
                set_scroll_offset(ui, GRID, vec2(0.0, off));
            }
            // Only what is on screen, and a margin of rows around it, is asked
            // for; while an edit runs or a picture export draws, nothing is.
            if let (Some(doc), Some(info)) = (doc, self.info.clone())
                && self.synced
                && self.pending.is_empty()
                && !self.ask_open
                && !self.export.active()
            {
                let visible = plan.geo.slots_between(off, off + view.height(), n);
                let margin = plan.geo.cols * thumbs::MARGIN_ROWS;
                self.thumbs.want(ui.ctx, backend, doc, info.generation, n, visible, margin, plan.max_side);
            }
            #[cfg(test)]
            self.grid.seen.clear();
            let v = View {
                geo: &plan.geo,
                pages: &self.pages,
                ticks: &self.ticks,
                organizing: selecting,
                current: self.current,
                thumbs: &self.thumbs,
                can_drag,
                editable,
                busy: !self.pending.is_empty(),
                viewport: view,
            };
            ScrollArea::new()
                .id(GRID)
                .hide_bars()
                .height(view.height())
                .fade(14.0, plan.room - 6.0)
                .insets(4.0, plan.room)
                .show(ui, |ui| {
                    self.grid.show(ui, &v, &mut grid_acts);
                });
            #[cfg(test)]
            {
                self.seen = std::mem::take(&mut self.grid.seen);
            }
        });
        acts.extend(grid_acts.into_iter().map(Act::Grid));
        // A picture coming in fades in over its paper.
        if self.thumbs.fading(ui.ctx) {
            ui.ctx.request_repaint();
        }

        // The bar at the foot.
        let ticked = self.ticks.len();
        let items: Vec<bar::Item>;
        let key;
        let idle = self.pending.is_empty() && !self.export.active() && self.synced;
        match self.mode {
            Mode::Viewing => {
                key = 1;
                items = vec![
                    bar::Item::new(Icon::Pencil, "Edit PDF", idle && editable),
                    bar::Item::new(Glyph::Crop, "Crop pages", idle),
                ];
            }
            Mode::Organizing => {
                key = 2;
                items = vec![
                    bar::Item::new(Glyph::FilePlus, "Insert page", idle && editable),
                    bar::Item::new(Glyph::FileOut, "Extract", idle && ticked > 0),
                    bar::Item::new(Icon::Trash, "Delete", idle && editable && ticked > 0 && ticked < n),
                    bar::Item::new(Glyph::RotateLeft, "Rotate left", idle && editable && ticked > 0),
                    bar::Item::new(Glyph::RotateRight, "Rotate right", idle && editable && ticked > 0),
                ];
            }
            Mode::PickImages(_) => {
                key = 3;
                items = vec![
                    bar::Item::new(Icon::Download, "Save", idle && ticked > 0),
                    bar::Item::new(Icon::Share, "Share", idle && ticked > 0),
                ];
            }
        }
        if let Some(i) = bar::show(ui, "pages bar", area, key, &items) {
            acts.push(Act::Bar(i));
        }
        // What is taking its time, above the bar.
        if let Some(text) = self.busy_text() {
            busy(ui.ctx, area, plan.room, &text);
        }
    }

    /// The bar: Back (or Undo while organizing) at the start, the title in
    /// the middle, Done or All at the end.
    fn header(&mut self, ui: &mut Ui, area: Rect, acts: &mut Vec<Act>) {
        let m = Metrics::new(ui.ctx, area);
        let organizing = self.mode == Mode::Organizing;
        let at = if organizing { m.trailing(0) } else { m.leading(0) };
        let (symbol, label) = if organizing {
            (Symbol::Icon(Icon::Check), "Done")
        } else {
            (Symbol::Glyph(Glyph2::BackBar), "Back")
        };
        let id = ui.make_id(("pages lead", organizing));
        if doc_shell::circle(ui, at, id, symbol, label, organizing, true) {
            ui.ctx.request_repaint();
            ui.ctx.request_relayout();
            acts.push(Act::Lead);
        }

        // The title, swapping without a ghost.
        let dark = ui.ctx.theme.dark;
        let ink = doc_shell::title_ink(dark);
        let style = Face::Outfit(700).at(doc_shell::TITLE);
        let title = self.title();
        let size = ui.layout_text(&title, &style).size;
        let at = vec2(area.center().x, m.leading(0).center().y) - size * 0.5;
        swap_text(ui, "pages title", &title, &style, at, ink, dark);

        match self.mode {
            Mode::Organizing => {
                let (u, r) = self.info.as_ref().map_or((None, None), |i| (i.undo.clone(), i.redo.clone()));
                if (u.is_some() || r.is_some()) && self.synced {
                    let usual = std::mem::replace(&mut ui.ctx.theme.control_height, BUTTON);
                    let choice = ui.in_rect("pages undo", m.leading(0), |ui| {
                        undo::show(ui, u.as_deref(), r.as_deref())
                    });
                    ui.ctx.theme.control_height = usual;
                    if let Some(c) = choice {
                        acts.push(Act::Undo(c));
                    }
                }
            }
            Mode::PickImages(_) => {
                let all = !self.pages.is_empty() && self.ticks.len() == self.pages.len();
                let label = if all { "None" } else { "All" };
                let end = m.trailing(0);
                let rect = Rect { min: vec2(end.max.x - 72.0, end.min.y), max: end.max };
                let tapped =
                    ui.in_rect("pages all", rect, |ui| ui.add(Button::new(label).width(72.0)).clicked());
                if tapped {
                    acts.push(Act::TickAll(!all));
                }
            }
            Mode::Viewing => {}
        }
    }

    // ------------------------------------------------------------ what happened

    fn back(&mut self, ctx: &mut Context, nav: &mut Nav) {
        match self.mode {
            Mode::Organizing if !self.from_organizing => {
                self.mode = Mode::Viewing;
                self.ticks.clear();
                ctx.haptic(Feel::Tap);
            }
            _ => self.close(ctx, nav),
        }
    }

    fn close(&mut self, ctx: &mut Context, nav: &mut Nav) {
        self.closed_at = Some(ctx.time);
        if !nav.back() {
            // Nowhere to go back to: start over, as a new screen.
            self.reset(ctx);
        }
    }

    fn toggle(&mut self, ctx: &mut Context, page: usize) {
        if !self.ticks.remove(&page) {
            self.ticks.insert(page);
        }
        ctx.haptic(Feel::Tick);
    }

    fn handle(&mut self, ctx: &mut Context, nav: &mut Nav, backend: &mut dyn Backend, act: Act) {
        match act {
            Act::Lead => self.back(ctx, nav),
            Act::Undo(c) => self.undo(ctx, backend, c == undo::Choice::Redo),
            Act::TickAll(on) => {
                self.ticks = if on { (0..self.pages.len()).collect() } else { BTreeSet::new() };
                ctx.haptic(Feel::Tick);
            }
            Act::Bar(i) => self.bar(ctx, nav, backend, i),
            Act::Grid(Ev::Tap(page)) => {
                if self.selecting() {
                    self.toggle(ctx, page);
                } else {
                    if let Some(doc) = self.doc {
                        leave(|o| o.jump = Some((doc, page)));
                    }
                    self.close(ctx, nav);
                }
            }
            Act::Grid(Ev::Moved(from, to)) => {
                // The grid shows the page in its new place while the question
                // is asked; "no" puts it back.
                self.local(ctx, &PageOp::Move { from: from as u32, to: to as u32 });
                self.ask = Some(Ask::Move { from, to });
                self.ask_open = true;
            }
            Act::Grid(Ev::Menu(page, action)) => self.menu(ctx, backend, page, action),
        }
    }

    fn menu(&mut self, ctx: &mut Context, backend: &mut dyn Backend, page: usize, action: GridAction) {
        match action {
            GridAction::Organize => {
                self.mode = Mode::Organizing;
                self.ticks = BTreeSet::from([page]);
                self.from_organizing = false;
            }
            GridAction::Toggle => self.toggle(ctx, page),
            GridAction::RotateLeft => {
                let t = self.targets(page);
                self.rotate(t, -90);
            }
            GridAction::RotateRight => {
                let t = self.targets(page);
                self.rotate(t, 90);
            }
            GridAction::InsertAfter => {
                self.run(ctx, backend, PageOp::InsertBlank { at: page as u32 + 1 });
            }
            GridAction::Extract => {
                let t = self.targets(page);
                self.extract(ctx, backend, t);
            }
            GridAction::Delete => {
                let t = self.targets(page);
                self.ask_delete(t);
            }
        }
    }

    fn bar(&mut self, ctx: &mut Context, nav: &mut Nav, backend: &mut dyn Backend, i: usize) {
        let ticked: Vec<u32> = self.ticks.iter().map(|p| *p as u32).collect();
        match (self.mode, i) {
            (Mode::Viewing, 0) => {
                if let Some(doc) = self.doc {
                    leave(|o| o.follow = Some((doc, FollowUp::EditPdf)));
                }
                self.close(ctx, nav);
            }
            (Mode::Viewing, _) => {
                self.close(ctx, nav);
                nav.push(Route::ToolScreen(ToolKind::Crop));
            }
            (Mode::Organizing, 0) => {
                self.insert.open = true;
                self.insert.after = true;
            }
            (Mode::Organizing, 1) => self.extract(ctx, backend, ticked),
            (Mode::Organizing, 2) => self.ask_delete(ticked),
            (Mode::Organizing, 3) => self.rotate(ticked, -90),
            (Mode::Organizing, _) => self.rotate(ticked, 90),
            (Mode::PickImages(f), i) => self.save_images(ctx, f, i == 1),
        }
    }

    /// The Delete alert, the Insert sheet and the end of an export.
    fn overlays(&mut self, ctx: &mut Context, nav: &mut Nav, backend: &mut dyn Backend) {
        // The question, kept while the alert folds away so its words stay.
        let (title, message, verb) = match &self.ask {
            Some(Ask::Move { from, to }) => (
                format!("Move page {} to position {}?", from + 1, to + 1),
                "You can move it back with Undo.",
                "Move",
            ),
            Some(Ask::Rotate { pages, .. }) if pages.len() == 1 => {
                ("Rotate this page?".to_string(), "You can turn it back with Undo.", "Rotate")
            }
            Some(Ask::Rotate { pages, .. }) => {
                (format!("Rotate {} pages?", pages.len()), "You can turn them back with Undo.", "Rotate")
            }
            Some(Ask::Delete { pages }) if pages.len() == 1 => {
                (format!("Delete page {}?", pages[0] + 1), "You can bring it back with Undo.", "Delete")
            }
            Some(Ask::Delete { pages }) => {
                (format!("Delete {} pages?", pages.len()), "You can bring them back with Undo.", "Delete")
            }
            None => (String::new(), "", "OK"),
        };
        let picked =
            alert(ctx, Id::new("pages ask alert"), &mut self.ask_open, &title, message, &["Cancel", verb]);
        let closed = self.ask_was_open && !self.ask_open;
        self.ask_was_open = self.ask_open;
        if picked == Some(1) {
            match self.ask.clone() {
                Some(Ask::Move { from, to }) => {
                    ctx.haptic(Feel::Confirm);
                    self.send(ctx, backend, PageOp::Move { from: from as u32, to: to as u32 });
                }
                Some(Ask::Rotate { pages, degrees }) => {
                    ctx.haptic(Feel::Spin);
                    self.run(ctx, backend, PageOp::Rotate { pages, degrees });
                }
                Some(Ask::Delete { pages }) => {
                    ctx.haptic(Feel::Reject);
                    self.run(ctx, backend, PageOp::Delete { pages });
                }
                None => {}
            }
        } else if closed && let Some(Ask::Move { from, to }) = self.ask {
            // No: the page goes back where it was.
            self.local(ctx, &PageOp::Move { from: to as u32, to: from as u32 });
        }

        let first = self.ticks.iter().next().copied();
        let last = self.ticks.iter().next_back().copied();
        let spot = Spot { first, last, pages: self.pages.len() };
        if let Some((source, at)) = insert::show(ctx, &mut self.insert, spot) {
            match source {
                Source::Blank => self.run(ctx, backend, PageOp::InsertBlank { at: at as u32 }),
                Source::File => {
                    self.file_at = Some(at);
                    crate::host::pick_files(ctx, INSERT_PICK, &["application/pdf"], false);
                }
                Source::Scan => {
                    if let Some(doc) = self.doc {
                        leave(|o| o.scan_at = Some((doc, at)));
                    }
                    nav.push(Route::ToolScreen(ToolKind::Scan));
                }
            }
        }

        if let Some(out) = self.export_out.take() {
            match out {
                export::Outcome::Done { files, share } => {
                    let n = files.len();
                    let what = if n == 1 { "picture".to_string() } else { format!("{n} pictures") };
                    if share {
                        share_pictures(ctx, self.data_dir.as_deref(), &files);
                    } else {
                        if crate::host::ANDROID && self.out_dir.is_none() {
                            for f in &files {
                                let name = f.file_name().map_or_else(String::new, |f| f.to_string_lossy().into_owned());
                                crate::host::save_image(ctx, f, &name);
                            }
                        }
                        ctx.toast(Some(Icon::Photo), format!("Saved {what} to Pictures"));
                    }
                    self.close(ctx, nav);
                }
                export::Outcome::Failed(e) => ctx.toast(Some(Icon::Warning), e),
            }
        }
    }
}

/// What the frame is laid out in.
struct Plan {
    view: Rect,
    geo: Geometry,
    /// The room at the foot for the bar.
    room: f32,
    /// How big thumbnails are asked for, in pixels on the long side.
    max_side: u32,
}

/// Where page `i` goes when page `from` is moved to `to`.
fn remap_move(i: usize, from: usize, to: usize) -> usize {
    if i == from {
        to
    } else if from < to && i > from && i <= to {
        i - 1
    } else if to < from && i >= to && i < from {
        i + 1
    } else {
        i
    }
}

fn strip_extension(name: &str) -> String {
    let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
    stem.replace('_', " ")
}

/// `share/` of the app's files: what the platform may hand on.
pub(crate) fn share_dir(data_dir: Option<&std::path::Path>) -> PathBuf {
    data_dir.map_or_else(|| std::env::temp_dir().join("Artefact").join("Share"), |d| d.join("share"))
}

fn share_pictures(ctx: &mut Context, data_dir: Option<&std::path::Path>, files: &[PathBuf]) {
    match files {
        [one] => {
            let name = one.file_name().map_or_else(String::new, |f| f.to_string_lossy().into_owned());
            crate::host::hand_file(ctx, data_dir, one, &name, crate::host::Hand::Share);
        }
        many => {
            let mime = many.first().map_or("image/*", |f| crate::host::mime_of(&f.to_string_lossy()));
            crate::host::share_files(ctx, many, mime);
        }
    }
}

/// A small glass capsule above the bar that says what is taking time.
fn busy(ctx: &mut Context, area: Rect, room: f32, text: &str) {
    let style = Face::Outfit(600).at(14.5);
    let l = ctx.text.layout(text, &style);
    let size = vec2(l.size.x + 66.0, 44.0);
    let r = Rect::from_center_size(vec2(area.center().x, area.max.y - room - 28.0), size);
    Panel::new("pages busy", r).corner(Corner::Capsule).show(ctx, |ui| {
        ui.horizontal_centered(|ui| {
            ui.spinner();
            ui.label(text);
        });
    });
    ctx.request_repaint();
}

/// Text that changes without a ghost: the old text leaves upward and fades
/// out while the new one rises in, and then the old one is gone for good.
/// (The tool screens' `swap::text`.)
fn swap_text(
    ui: &mut Ui,
    id: &'static str,
    label: &str,
    style: &TextStyle,
    at: Vec2,
    ink: Color,
    dark: bool,
) {
    #[derive(Clone, Default)]
    struct Swap {
        shown: String,
        from: String,
        at: f64,
    }
    let id = ui.make_id(id);
    let now = ui.ctx.time;
    let mut s: Swap = ui.ctx.take(id);
    if s.shown != label {
        s.from = std::mem::take(&mut s.shown);
        s.shown = label.to_string();
        s.at = now;
    }
    let p = if s.from.is_empty() {
        1.0
    } else {
        let curve = ui.ctx.theme.motion_curve;
        let p = tween((now - s.at) as f32, 0.22, ui.ctx.theme.motion_duration, &curve);
        if ui.ctx.theme.reduce_motion { 1.0 } else { p }
    };
    if p >= 0.999 {
        s.from.clear();
    } else {
        ui.ctx.request_repaint();
    }
    let draw = |ui: &mut Ui, text: &str, dy: f32, alpha: f32| {
        let layout = ui.layout_text(text, style);
        shaded_text(ui, at + vec2(0.0, dy), &layout, ink.fade(alpha), dark);
    };
    if !s.from.is_empty() {
        draw(ui, &s.from, -7.0 * p, 1.0 - p);
    }
    draw(ui, &s.shown, 7.0 * (1.0 - p), p);
    ui.ctx.set(id, s);
}

/// Draws the screen of `Route::Pages` into `area`.
pub fn show(state: &mut State, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data) {
    let Route::Pages(doc) = nav.current() else { return };
    state.enter(ctx, doc);
    state.pump(ctx, data, doc);
    // What the picker or the scanner brought back.
    if let Some(files) = crate::host::take_files(INSERT_PICK)
        && let Some(at) = state.file_at.take()
        && let Some(path) = files.into_iter().next()
    {
        state.run(ctx, &mut *data.backend, PageOp::InsertFile { path, at: at as u32 });
    }
    if state.synced && state.pending.is_empty() {
        let queued = QUEUED.with_borrow_mut(|q| q.take_if(|q| q.0 == doc));
        if let Some((_, path, at)) = queued {
            state.run(ctx, &mut *data.backend, PageOp::InsertFile { path, at: at as u32 });
        }
    }
    let mut acts: Vec<Act> = Vec::new();
    {
        let backend: &mut dyn Backend = &mut *data.backend;
        region(ctx, "pages screen", area, |ui| state.layout(ui, area, &mut *backend, &mut acts));
        for act in acts {
            state.handle(ctx, nav, backend, act);
        }
        state.overlays(ctx, nav, backend);
    }
    // Back: Done first returns to looking when organizing began here.
    if ctx.input.take_key(Key::Escape) {
        state.back(ctx, nav);
        ctx.request_repaint();
    }
}
