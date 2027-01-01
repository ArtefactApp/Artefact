//! The non-blocking side of a backend: caches, tickets and worker threads
//! over a blocking [`Source`]. Both backends are a `Hub`; only their source
//! differs.
//!
//! Threads (like the Kotlin app's pools): one serial thread for opening,
//! queries and edits, in the order they were asked; `renderers` threads for
//! tiles, page thumbnails and file thumbnails; a thread per search, stopped
//! between pages when a new search starts. With `renderers == 0` everything
//! runs inline on the calling thread (the mock in captures and tests:
//! deterministic, ready on the next call).

use std::any::Any;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex};

use super::source::Source;
use super::*;

type Wake = Arc<dyn Fn() + Send + Sync>;
type AnyArc = Arc<dyn Any + Send + Sync>;
type Job<S> = Box<dyn FnOnce(&S) -> Msg + Send>;

/// What a cached query was.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Key {
    PageText(u32),
    Outline,
    Links(u32),
    Annotations,
    Fields,
    Sheets,
    Axes(u32, u32, u32),
    Cells(CellWindow),
    Merges(u32),
    Input(u32, u32, u32),
    Paragraphs(u32),
    WordMarks(u32),
    PageImages(u32),
    SlideNotes(u32),
    Signatures,
    Pictures(u32),
    Charts(u32),
    Stats(u32, CellSpan),
    Find(u32, String, bool, u32),
}

enum Slot<T> {
    Pending,
    Ready(T),
    Failed(BackendError),
}

/// Work for the render threads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Px {
    Tile(TileKey),
    Thumb(ThumbKey),
}

/// A finished piece of work, sent from a worker to the UI thread.
enum Msg {
    Info { doc: DocId, info: Result<DocInfo> },
    Query { doc: DocId, key: Key, generation: u64, value: Result<AnyArc> },
    Done { ticket: Ticket, doc: DocId, result: Result<String>, info: Option<Result<DocInfo>>, closed: bool },
    Pixels { doc: DocId, px: Px, image: Result<Image> },
    FileThumb { doc: DocId, max_side: u32, image: Result<Image> },
    Search { doc: DocId, serial: u64, hits: Vec<SearchHit>, done: bool },
}

#[derive(Default)]
struct RenderState {
    /// Per document, most wanted first.
    wanted: HashMap<DocId, Vec<Px>>,
    in_flight: HashSet<(DocId, Px)>,
    file_thumbs: VecDeque<(DocId, u32)>,
    stop: bool,
}

impl RenderState {
    fn next(&mut self) -> Option<Job2> {
        for (doc, list) in self.wanted.iter_mut() {
            if let Some(i) = list.iter().position(|p| !self.in_flight.contains(&(*doc, *p))) {
                let px = list.remove(i);
                self.in_flight.insert((*doc, px));
                return Some(Job2::Px(*doc, px));
            }
        }
        self.file_thumbs.pop_front().map(|(d, m)| Job2::File(d, m))
    }
    fn has_work(&self) -> bool {
        !self.in_flight.is_empty()
            || !self.file_thumbs.is_empty()
            || self.wanted.values().any(|l| !l.is_empty())
    }
}

enum Job2 {
    Px(DocId, Px),
    File(DocId, u32),
}

struct Render {
    state: Mutex<RenderState>,
    cv: Condvar,
}

struct DocState {
    info: Slot<Arc<DocInfo>>,
    generation: u64,
    cache: HashMap<Key, Slot<AnyArc>>,
    tiles: Vec<(TileKey, Result<Image>)>,
    thumbs: Vec<(ThumbKey, Result<Image>)>,
}

impl DocState {
    fn new() -> Self {
        DocState {
            info: Slot::Pending,
            generation: 0,
            cache: HashMap::new(),
            tiles: Vec::new(),
            thumbs: Vec::new(),
        }
    }
}

struct SearchSlot {
    serial: u64,
    state: SearchState,
}

/// A backend: a [`Source`] behind caches and worker threads.
pub struct Hub<S: Source> {
    src: Arc<S>,
    inline: bool,
    commands: Option<Sender<Job<S>>>,
    render: Arc<Render>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    wake: Arc<Mutex<Option<Wake>>>,
    docs: HashMap<DocId, DocState>,
    file_thumbs: HashMap<(DocId, u32), Slot<Arc<Image>>>,
    done: HashMap<Ticket, Result<String>>,
    pending: usize,
    next_ticket: u64,
    searches: HashMap<DocId, SearchSlot>,
    search_serial: Arc<AtomicU64>,
    /// Saves into a document's own file still running, and the files saved
    /// since the app last asked ([`Backend::take_saved`]).
    saves: HashMap<Ticket, DocId>,
    saved: Vec<PathBuf>,
}

impl<S: Source> Hub<S> {
    /// A backend over `source` with `renderers` render threads (0 = inline).
    pub fn new(source: S, renderers: usize) -> Self {
        let src = Arc::new(source);
        let (tx, rx) = channel::<Msg>();
        let wake: Arc<Mutex<Option<Wake>>> = Arc::new(Mutex::new(None));
        let render = Arc::new(Render { state: Mutex::new(RenderState::default()), cv: Condvar::new() });
        let inline = renderers == 0;
        let mut commands = None;
        if !inline {
            let (ctx, crx) = channel::<Job<S>>();
            let (s, t, w) = (src.clone(), tx.clone(), wake.clone());
            std::thread::Builder::new()
                .name("artefact-commands".into())
                .spawn(move || {
                    rust_glass::worker_thread();
                    while let Ok(job) = crx.recv() {
                        let msg = job(&s);
                        if t.send(msg).is_err() {
                            break;
                        }
                        ping(&w);
                    }
                })
                .expect("spawn the command thread");
            commands = Some(ctx);
            for n in 0..renderers {
                let (s, t, w, r) = (src.clone(), tx.clone(), wake.clone(), render.clone());
                std::thread::Builder::new()
                    .name(format!("artefact-render-{n}"))
                    .spawn(move || {
                        rust_glass::worker_thread();
                        render_loop(&*s, &r, &t, &w)
                    })
                    .expect("spawn a render thread");
            }
        }
        Hub {
            src,
            inline,
            commands,
            render,
            tx,
            rx,
            wake,
            docs: HashMap::new(),
            file_thumbs: HashMap::new(),
            done: HashMap::new(),
            pending: 0,
            next_ticket: 0,
            searches: HashMap::new(),
            search_serial: Arc::new(AtomicU64::new(0)),
            saves: HashMap::new(),
            saved: Vec::new(),
        }
    }

    /// The source, for tests.
    pub fn source(&self) -> &S {
        &self.src
    }

    fn run(&mut self, job: Job<S>) {
        self.pending += 1;
        if self.inline {
            let msg = job(&self.src);
            self.apply(msg);
        } else if let Some(c) = &self.commands {
            let _ = c.send(job);
        }
    }

    fn ticket(&mut self) -> Ticket {
        self.next_ticket += 1;
        Ticket(self.next_ticket)
    }

    /// Runs an edit: its result, then the document's new info.
    fn edit(&mut self, doc: DocId, f: impl FnOnce(&S, DocId) -> Result<String> + Send + 'static) -> Ticket {
        let ticket = self.ticket();
        self.run(Box::new(move |s: &S| {
            let result = f(s, doc);
            let info = Some(s.info(doc));
            Msg::Done { ticket, doc, result, info, closed: false }
        }));
        ticket
    }

    /// The doc's state once its info is ready (opening it on first ask).
    fn ready_doc(&mut self, doc: DocId) -> std::result::Result<u64, Fetch<()>> {
        match self.info(doc) {
            Fetch::Ready(i) => Ok(i.generation),
            Fetch::Pending => Err(Fetch::Pending),
            Fetch::Failed(e) => Err(Fetch::Failed(e)),
        }
    }

    fn query<T: Send + Sync + 'static>(
        &mut self,
        doc: DocId,
        key: Key,
        f: impl FnOnce(&S, DocId) -> Result<T> + Send + 'static,
    ) -> Fetch<Arc<T>> {
        let generation = match self.ready_doc(doc) {
            Ok(g) => g,
            Err(Fetch::Failed(e)) => return Fetch::Failed(e),
            Err(_) => return Fetch::Pending,
        };
        let state = self.docs.get_mut(&doc).expect("open document");
        if !state.cache.contains_key(&key) {
            state.cache.insert(key.clone(), Slot::Pending);
            let k = key.clone();
            self.run(Box::new(move |s: &S| {
                let value = f(s, doc).map(|v| Arc::new(v) as AnyArc);
                Msg::Query { doc, key: k, generation, value }
            }));
        }
        // Inline, the value is in already.
        match self.docs.get(&doc).and_then(|d| d.cache.get(&key)) {
            Some(Slot::Ready(v)) => match v.clone().downcast::<T>() {
                Ok(v) => Fetch::Ready(v),
                Err(_) => {
                    Fetch::Failed(BackendError::Failed("internal: a cached value of another type".into()))
                }
            },
            Some(Slot::Failed(e)) => Fetch::Failed(e.clone()),
            _ => Fetch::Pending,
        }
    }

    fn apply(&mut self, msg: Msg) {
        match msg {
            Msg::Info { doc, info } => {
                self.pending = self.pending.saturating_sub(1);
                self.set_info(doc, info);
            }
            Msg::Query { doc, key, generation, value } => {
                self.pending = self.pending.saturating_sub(1);
                if let Some(d) = self.docs.get_mut(&doc) {
                    if d.generation == generation {
                        d.cache.insert(
                            key,
                            match value {
                                Ok(v) => Slot::Ready(v),
                                Err(e) => Slot::Failed(e),
                            },
                        );
                    } else {
                        // Asked before an edit: ask again.
                        d.cache.remove(&key);
                    }
                }
            }
            Msg::Done { ticket, doc, result, info, closed } => {
                self.pending = self.pending.saturating_sub(1);
                if closed && result.is_ok() {
                    self.docs.remove(&doc);
                    self.searches.remove(&doc);
                    if let Ok(mut r) = self.render.state.lock() {
                        r.wanted.remove(&doc);
                    }
                } else if let Some(info) = info {
                    if self.docs.contains_key(&doc) {
                        self.set_info(doc, info);
                    }
                }
                if let Some(saved) = self.saves.remove(&ticket)
                    && result.is_ok()
                    && let Some(path) = self.src.path(saved)
                {
                    self.saved.push(path);
                }
                self.done.insert(ticket, result);
            }
            Msg::Pixels { doc, px, image } => {
                if let Ok(mut r) = self.render.state.lock() {
                    r.in_flight.remove(&(doc, px));
                }
                if let Some(d) = self.docs.get_mut(&doc) {
                    match px {
                        Px::Tile(k) => d.tiles.push((k, image)),
                        Px::Thumb(k) => d.thumbs.push((k, image)),
                    }
                }
            }
            Msg::FileThumb { doc, max_side, image } => {
                self.file_thumbs.insert(
                    (doc, max_side),
                    match image {
                        Ok(i) => Slot::Ready(Arc::new(i)),
                        Err(e) => Slot::Failed(e),
                    },
                );
            }
            Msg::Search { doc, serial, hits, done } => {
                if let Some(s) = self.searches.get_mut(&doc).filter(|s| s.serial == serial) {
                    if !hits.is_empty() {
                        let mut all = (*s.state.hits).clone();
                        all.extend(hits);
                        s.state.hits = Arc::new(all);
                    }
                    s.state.pages_done += 1;
                    s.state.done = done;
                }
            }
        }
    }

    fn set_info(&mut self, doc: DocId, info: Result<DocInfo>) {
        let d = self.docs.entry(doc).or_insert_with(DocState::new);
        match info {
            Ok(i) => {
                if i.generation != d.generation || !matches!(d.info, Slot::Ready(_)) {
                    d.cache.clear();
                }
                d.generation = i.generation;
                d.info = Slot::Ready(Arc::new(i));
            }
            Err(e) => d.info = Slot::Failed(e),
        }
    }

    fn post_render(&mut self, doc: DocId, wanted: Vec<Px>) {
        if self.inline {
            // A few a call, so a frame never draws many pages.
            let held: HashSet<Px> = self
                .docs
                .get(&doc)
                .map(|d| {
                    d.tiles
                        .iter()
                        .map(|t| Px::Tile(t.0))
                        .chain(d.thumbs.iter().map(|t| Px::Thumb(t.0)))
                        .collect()
                })
                .unwrap_or_default();
            for px in wanted.into_iter().filter(|p| !held.contains(p)).take(4) {
                let image = render_px(&*self.src, doc, px);
                self.apply(Msg::Pixels { doc, px, image });
            }
            return;
        }
        let Ok(mut r) = self.render.state.lock() else { return };
        // Keep the other kind's list (tiles vs thumbnails) of this document.
        let is_tile = matches!(wanted.first(), Some(Px::Tile(_)));
        let mut list: Vec<Px> = r
            .wanted
            .remove(&doc)
            .unwrap_or_default()
            .into_iter()
            .filter(|p| matches!(p, Px::Tile(_)) != is_tile)
            .collect();
        let held: HashSet<Px> = self
            .docs
            .get(&doc)
            .map(|d| {
                d.tiles.iter().map(|t| Px::Tile(t.0)).chain(d.thumbs.iter().map(|t| Px::Thumb(t.0))).collect()
            })
            .unwrap_or_default();
        let fresh = wanted.into_iter().filter(|p| !held.contains(p) && !r.in_flight.contains(&(doc, *p)));
        if is_tile {
            // Tiles go before thumbnails.
            let rest = std::mem::take(&mut list);
            list.extend(fresh);
            list.extend(rest);
        } else {
            list.extend(fresh);
        }
        r.wanted.insert(doc, list);
        drop(r);
        self.render.cv.notify_all();
    }

    fn clear_render(&mut self, doc: DocId, tiles: bool) {
        if let Ok(mut r) = self.render.state.lock() {
            if let Some(l) = r.wanted.get_mut(&doc) {
                l.retain(|p| matches!(p, Px::Tile(_)) != tiles);
            }
        }
    }
}

impl<S: Source> Drop for Hub<S> {
    fn drop(&mut self) {
        if let Ok(mut r) = self.render.state.lock() {
            r.stop = true;
        }
        self.render.cv.notify_all();
        self.search_serial.fetch_add(1, Ordering::SeqCst);
    }
}

fn ping(wake: &Mutex<Option<Wake>>) {
    if let Some(w) = wake.lock().ok().and_then(|w| w.clone()) {
        w();
    }
}

fn render_px<S: Source + ?Sized>(src: &S, doc: DocId, px: Px) -> Result<Image> {
    match px {
        Px::Tile(k) => src.render(doc, k.page, k.scale.get(), k.rect),
        Px::Thumb(k) => src.thumbnail(doc, k.page, k.max_side),
    }
}

fn render_loop<S: Source>(src: &S, render: &Render, tx: &Sender<Msg>, wake: &Mutex<Option<Wake>>) {
    loop {
        let job = {
            let Ok(mut r) = render.state.lock() else { return };
            loop {
                if r.stop {
                    return;
                }
                if let Some(job) = r.next() {
                    break job;
                }
                r = match render.cv.wait(r) {
                    Ok(r) => r,
                    Err(_) => return,
                };
            }
        };
        let msg = match job {
            Job2::Px(doc, px) => Msg::Pixels { doc, px, image: render_px(src, doc, px) },
            Job2::File(doc, max_side) => {
                Msg::FileThumb { doc, max_side, image: src.file_thumbnail(doc, max_side) }
            }
        };
        if tx.send(msg).is_err() {
            return;
        }
        ping(wake);
    }
}

fn slot_fetch<T: Clone>(slot: &Slot<T>) -> Fetch<T> {
    match slot {
        Slot::Pending => Fetch::Pending,
        Slot::Ready(v) => Fetch::Ready(v.clone()),
        Slot::Failed(e) => Fetch::Failed(e.clone()),
    }
}

macro_rules! cached {
    ($self:ident, $doc:expr, $key:expr, |$s:ident, $d:ident| $body:expr) => {{
        let f = $self.query($doc, $key, move |$s: &S, $d: DocId| $body);
        f
    }};
}

impl<S: Source> Backend for Hub<S> {
    fn name(&self) -> &'static str {
        self.src.name()
    }

    fn poll(&mut self) -> bool {
        let mut any = false;
        while let Ok(msg) = self.rx.try_recv() {
            self.apply(msg);
            any = true;
        }
        any
    }

    fn busy(&self) -> bool {
        self.pending > 0
            || self.searches.values().any(|s| !s.state.done)
            || self.file_thumbs.values().any(|s| matches!(s, Slot::Pending))
            || self.render.state.lock().map(|r| r.has_work()).unwrap_or(false)
    }

    fn set_waker(&mut self, wake: Arc<dyn Fn() + Send + Sync>) {
        if let Ok(mut w) = self.wake.lock() {
            *w = Some(wake);
        }
    }

    fn library(&mut self) -> Option<Vec<Document>> {
        self.src.library()
    }

    fn rescan(&mut self) {
        self.src.rescan();
    }

    fn recents(&self) -> Vec<DocId> {
        self.src.recents()
    }

    fn touch_recent(&mut self, doc: DocId) {
        self.src.touch_recent(doc);
    }

    fn set_recents(&mut self, list: &[DocId]) {
        self.src.set_recents(list);
    }

    fn set_starred(&mut self, doc: DocId, starred: bool) {
        self.src.set_starred(doc, starred);
    }

    fn rename(&mut self, doc: DocId, name: &str) -> Result<()> {
        // An open document is closed first (its file changes name under it) and
        // opens again at its new name the next time it is asked for; one with
        // changes not saved is refused, so nothing is lost.
        if let Some(d) = self.docs.get(&doc) {
            match &d.info {
                Slot::Ready(i) if i.dirty => {
                    return Err(BackendError::Failed("Save the changes before renaming the file.".into()));
                }
                Slot::Pending => return Err(BackendError::Failed("The file is opening. Try again in a moment.".into())),
                Slot::Ready(_) => {
                    let _ = self.src.close(doc, false);
                }
                Slot::Failed(_) => {}
            }
            self.cancel_search(doc);
            self.docs.remove(&doc);
            if let Ok(mut r) = self.render.state.lock() {
                r.wanted.remove(&doc);
            }
        }
        self.src.rename(doc, name)
    }

    fn remove(&mut self, doc: DocId) -> Result<()> {
        self.src.remove(doc)
    }

    fn recently_deleted(&mut self) -> Vec<Deleted> {
        self.src.recently_deleted()
    }

    fn restore(&mut self, id: &str) -> Result<DocId> {
        self.src.restore(id)
    }

    fn purge(&mut self, id: &str) -> Result<()> {
        self.src.purge(id)
    }

    fn add_path(&mut self, path: &Path) -> Result<DocId> {
        self.src.add_path(path)
    }

    fn path(&self, doc: DocId) -> Option<PathBuf> {
        self.src.path(doc)
    }

    fn file_thumbnail(&mut self, doc: DocId, max_side: u32) -> Fetch<Arc<Image>> {
        if let Some(s) = self.file_thumbs.get(&(doc, max_side)) {
            return slot_fetch(s);
        }
        self.file_thumbs.insert((doc, max_side), Slot::Pending);
        if self.inline {
            let image = self.src.file_thumbnail(doc, max_side);
            self.apply(Msg::FileThumb { doc, max_side, image });
            return slot_fetch(&self.file_thumbs[&(doc, max_side)]);
        }
        if let Ok(mut r) = self.render.state.lock() {
            r.file_thumbs.push_back((doc, max_side));
        }
        self.render.cv.notify_all();
        Fetch::Pending
    }

    fn set_author(&mut self, name: &str) {
        self.src.set_author(name);
    }

    fn info(&mut self, doc: DocId) -> Fetch<Arc<DocInfo>> {
        if let Some(d) = self.docs.get(&doc) {
            return slot_fetch(&d.info);
        }
        self.docs.insert(doc, DocState::new());
        self.run(Box::new(move |s: &S| Msg::Info { doc, info: s.open(doc, None) }));
        slot_fetch(&self.docs[&doc].info)
    }

    fn unlock(&mut self, doc: DocId, password: &str) {
        let password = password.to_string();
        let d = self.docs.entry(doc).or_insert_with(DocState::new);
        d.info = Slot::Pending;
        self.run(Box::new(move |s: &S| Msg::Info { doc, info: s.open(doc, Some(&password)) }));
    }

    fn close(&mut self, doc: DocId, discard: bool) -> Ticket {
        let ticket = self.ticket();
        self.cancel_search(doc);
        self.run(Box::new(move |s: &S| {
            let result = s.close(doc, discard).map(|_| String::new());
            Msg::Done { ticket, doc, result, info: None, closed: true }
        }));
        ticket
    }

    fn request_tiles(&mut self, doc: DocId, wanted: &[TileKey]) {
        if wanted.is_empty() {
            self.clear_render(doc, true);
            return;
        }
        if !matches!(self.info(doc), Fetch::Ready(_)) {
            return;
        }
        self.post_render(doc, wanted.iter().map(|k| Px::Tile(*k)).collect());
    }

    fn take_tiles(&mut self, doc: DocId) -> Vec<(TileKey, Result<Image>)> {
        self.docs.get_mut(&doc).map(|d| std::mem::take(&mut d.tiles)).unwrap_or_default()
    }

    fn request_thumbnails(&mut self, doc: DocId, wanted: &[ThumbKey]) {
        if wanted.is_empty() {
            self.clear_render(doc, false);
            return;
        }
        if !matches!(self.info(doc), Fetch::Ready(_)) {
            return;
        }
        self.post_render(doc, wanted.iter().map(|k| Px::Thumb(*k)).collect());
    }

    fn take_thumbnails(&mut self, doc: DocId) -> Vec<(ThumbKey, Result<Image>)> {
        self.docs.get_mut(&doc).map(|d| std::mem::take(&mut d.thumbs)).unwrap_or_default()
    }

    fn page_text(&mut self, doc: DocId, page: u32) -> Fetch<Arc<PageText>> {
        cached!(self, doc, Key::PageText(page), |s, d| s.page_text(d, page))
    }

    fn search(&mut self, doc: DocId, query: &str, options: SearchOptions, from_page: u32) {
        let serial = self.search_serial.fetch_add(1, Ordering::SeqCst) + 1;
        if query.trim().is_empty() {
            self.searches.remove(&doc);
            return;
        }
        let pages = match self.info(doc) {
            Fetch::Ready(i) => i.page_count(),
            _ => 0,
        };
        self.searches.insert(
            doc,
            SearchSlot {
                serial,
                state: SearchState {
                    query: query.to_string(),
                    hits: Arc::new(Vec::new()),
                    pages_done: 0,
                    pages_total: pages,
                    done: pages == 0,
                },
            },
        );
        if pages == 0 {
            return;
        }
        let order: Vec<u32> = (0..pages).map(|i| (from_page.min(pages - 1) + i) % pages).collect();
        let query = query.to_string();
        if self.inline {
            for (n, page) in order.iter().enumerate() {
                let hits = self.src.find(doc, *page, &query, options).unwrap_or_default();
                self.apply(Msg::Search { doc, serial, hits, done: n + 1 == order.len() });
            }
            return;
        }
        let (src, tx, wake, current) =
            (self.src.clone(), self.tx.clone(), self.wake.clone(), self.search_serial.clone());
        let _ = std::thread::Builder::new().name("artefact-search".into()).spawn(move || {
            rust_glass::worker_thread();
            for (n, page) in order.iter().enumerate() {
                if current.load(Ordering::SeqCst) != serial {
                    return;
                }
                let hits = src.find(doc, *page, &query, options).unwrap_or_default();
                if tx.send(Msg::Search { doc, serial, hits, done: n + 1 == order.len() }).is_err() {
                    return;
                }
                ping(&wake);
            }
        });
    }

    fn search_state(&self, doc: DocId) -> Option<SearchState> {
        self.searches.get(&doc).map(|s| s.state.clone())
    }

    fn cancel_search(&mut self, doc: DocId) {
        if self.searches.remove(&doc).is_some() {
            self.search_serial.fetch_add(1, Ordering::SeqCst);
        }
    }

    fn outline(&mut self, doc: DocId) -> Fetch<Arc<Vec<OutlineEntry>>> {
        cached!(self, doc, Key::Outline, |s, d| s.outline(d))
    }

    fn links(&mut self, doc: DocId, page: u32) -> Fetch<Arc<Vec<Link>>> {
        cached!(self, doc, Key::Links(page), |s, d| s.links(d, page))
    }

    fn annotations(&mut self, doc: DocId) -> Fetch<Arc<Vec<Annotation>>> {
        cached!(self, doc, Key::Annotations, |s, d| s.annotations(d))
    }

    fn add_annotation(&mut self, doc: DocId, annotation: NewAnnotation) -> Ticket {
        self.edit(doc, move |s, d| s.add_annotation(d, &annotation))
    }

    fn edit_annotation(&mut self, doc: DocId, at: AnnotRef, edit: AnnotEdit) -> Ticket {
        self.edit(doc, move |s, d| s.edit_annotation(d, at, &edit))
    }

    fn delete_annotation(&mut self, doc: DocId, at: AnnotRef) -> Ticket {
        self.edit(doc, move |s, d| s.delete_annotation(d, at))
    }

    fn reply(&mut self, doc: DocId, to: AnnotRef, text: &str) -> Ticket {
        let text = text.to_string();
        self.edit(doc, move |s, d| s.reply(d, to, &text))
    }

    fn fill_sign(&mut self, doc: DocId, mark: FillSign) -> Ticket {
        self.edit(doc, move |s, d| s.fill_sign(d, &mark))
    }

    fn signatures(&mut self, doc: DocId) -> Fetch<Arc<Vec<Signature>>> {
        cached!(self, doc, Key::Signatures, |s, d| s.signatures(d))
    }

    fn sign(&mut self, doc: DocId, request: SignRequest) -> Ticket {
        self.edit(doc, move |s, d| s.sign(d, &request))
    }

    fn form_fields(&mut self, doc: DocId) -> Fetch<Arc<Vec<FormField>>> {
        cached!(self, doc, Key::Fields, |s, d| s.form_fields(d))
    }

    fn set_fields(&mut self, doc: DocId, values: Vec<(String, FieldValue)>) -> Ticket {
        self.edit(doc, move |s, d| s.set_fields(d, &values))
    }

    fn undo(&mut self, doc: DocId) -> Ticket {
        self.edit(doc, |s, d| s.undo(d))
    }

    fn redo(&mut self, doc: DocId) -> Ticket {
        self.edit(doc, |s, d| s.redo(d))
    }

    fn page_op(&mut self, doc: DocId, op: PageOp) -> Ticket {
        self.edit(doc, move |s, d| s.page_op(d, &op))
    }

    fn save(&mut self, doc: DocId) -> Ticket {
        let ticket = self.edit(doc, |s, d| s.save(d, None));
        self.saves.insert(ticket, doc);
        ticket
    }

    fn open_dirty(&self) -> Vec<DocId> {
        self.docs
            .iter()
            .filter(|(_, d)| matches!(&d.info, Slot::Ready(i) if i.dirty))
            .map(|(id, _)| *id)
            .collect()
    }

    fn take_saved(&mut self) -> Vec<PathBuf> {
        std::mem::take(&mut self.saved)
    }

    fn commands_pending(&self) -> bool {
        self.pending > 0
    }

    fn save_as(&mut self, doc: DocId, path: &Path) -> Ticket {
        let path = path.to_path_buf();
        self.edit(doc, move |s, d| s.save(d, Some(&path)))
    }

    fn export(&mut self, doc: DocId, format: &str, path: &Path) -> Ticket {
        let (format, path) = (format.to_string(), path.to_path_buf());
        self.edit(doc, move |s, d| s.export(d, &format, &path))
    }

    fn tool(&mut self, doc: DocId, name: &str, args_json: &str) -> Ticket {
        // Trusting a signer changes the signatures' checks but not the document.
        if name == "artefact_trust"
            && let Some(d) = self.docs.get_mut(&doc)
        {
            d.cache.remove(&Key::Signatures);
        }
        let (name, args) = (name.to_string(), args_json.to_string());
        self.edit(doc, move |s, d| s.tool(d, &name, &args))
    }

    fn take_done(&mut self, ticket: Ticket) -> Option<Result<String>> {
        self.done.remove(&ticket)
    }

    fn sheets(&mut self, doc: DocId) -> Fetch<Arc<Vec<SheetInfo>>> {
        cached!(self, doc, Key::Sheets, |s, d| s.sheets(d))
    }

    fn sheet_axes(&mut self, doc: DocId, sheet: u32, rows: u32, cols: u32) -> Fetch<Arc<SheetAxes>> {
        cached!(self, doc, Key::Axes(sheet, rows, cols), |s, d| s.sheet_axes(d, sheet, rows, cols))
    }

    fn sheet_cells(&mut self, doc: DocId, window: CellWindow) -> Fetch<Arc<Vec<Cell>>> {
        cached!(self, doc, Key::Cells(window), |s, d| s.sheet_cells(d, window))
    }

    fn sheet_merges(&mut self, doc: DocId, sheet: u32) -> Fetch<Arc<Vec<CellSpan>>> {
        cached!(self, doc, Key::Merges(sheet), |s, d| s.sheet_merges(d, sheet))
    }

    fn sheet_input(&mut self, doc: DocId, sheet: u32, row: u32, col: u32) -> Fetch<Arc<String>> {
        cached!(self, doc, Key::Input(sheet, row, col), |s, d| s.sheet_input(d, sheet, row, col))
    }

    fn set_cell(&mut self, doc: DocId, sheet: u32, row: u32, col: u32, input: &str) -> Ticket {
        let input = input.to_string();
        self.edit(doc, move |s, d| s.set_cell(d, sheet, row, col, &input))
    }

    fn sheet_command(
        &mut self,
        doc: DocId,
        sheet: u32,
        area: CellSpan,
        command: &str,
        params_json: &str,
    ) -> Ticket {
        let (command, params) = (command.to_string(), params_json.to_string());
        self.edit(doc, move |s, d| s.sheet_command(d, sheet, area, &command, &params))
    }

    fn sheet_pictures(&mut self, doc: DocId, sheet: u32) -> Fetch<Arc<Vec<SheetPicture>>> {
        cached!(self, doc, Key::Pictures(sheet), |s, d| s.sheet_pictures(d, sheet))
    }

    fn sheet_charts(&mut self, doc: DocId, sheet: u32) -> Fetch<Arc<Vec<SheetChart>>> {
        cached!(self, doc, Key::Charts(sheet), |s, d| s.sheet_charts(d, sheet))
    }

    fn sheet_stats(&mut self, doc: DocId, sheet: u32, area: CellSpan) -> Fetch<Arc<SheetStats>> {
        cached!(self, doc, Key::Stats(sheet, area), |s, d| s.sheet_stats(d, sheet, area))
    }

    fn sheet_find(
        &mut self,
        doc: DocId,
        sheet: u32,
        query: &str,
        case_sensitive: bool,
        limit: u32,
    ) -> Fetch<Arc<Vec<CellSpan>>> {
        let q = query.to_string();
        let key = Key::Find(sheet, q.clone(), case_sensitive, limit);
        cached!(self, doc, key, |s, d| s.sheet_find(d, sheet, &q, case_sensitive, limit))
    }

    fn word_marks(&mut self, doc: DocId, page: u32) -> Fetch<Arc<Vec<WordMark>>> {
        cached!(self, doc, Key::WordMarks(page), |s, d| s.word_marks(d, page))
    }

    fn paragraphs(&mut self, doc: DocId, page: u32) -> Fetch<Arc<Vec<Paragraph>>> {
        cached!(self, doc, Key::Paragraphs(page), |s, d| s.paragraphs(d, page))
    }

    fn page_images(&mut self, doc: DocId, page: u32) -> Fetch<Arc<Vec<PageImage>>> {
        cached!(self, doc, Key::PageImages(page), |s, d| s.page_images(d, page))
    }

    fn set_paragraph_text(&mut self, doc: DocId, page: u32, index: u32, text: &str) -> Ticket {
        let text = text.to_string();
        self.edit(doc, move |s, d| s.set_paragraph_text(d, page, index, &text))
    }

    fn edit_paragraph(&mut self, doc: DocId, page: u32, index: u32, edit: &ParagraphEdit) -> Ticket {
        let edit = edit.clone();
        self.edit(doc, move |s, d| s.edit_paragraph(d, page, index, &edit))
    }

    fn word_command(&mut self, doc: DocId, command: &str, params_json: &str) -> Ticket {
        let (command, params) = (command.to_string(), params_json.to_string());
        self.edit(doc, move |s, d| s.word_command(d, &command, &params))
    }

    fn slide_notes(&mut self, doc: DocId, page: u32) -> Fetch<Arc<String>> {
        cached!(self, doc, Key::SlideNotes(page), |s, d| s.slide_notes(d, page))
    }
}
