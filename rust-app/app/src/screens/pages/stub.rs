//! A stand-in for the document backend, until `crate::backend` is wired: a
//! few documents whose pages are drawn (a heading, lines of text, a chart),
//! thumbnails drawn on a worker thread a few milliseconds each, and page
//! edits with undo. It keeps the contract's manners: nothing blocks, edits
//! finish a little later, thumbnails come back as they are drawn.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use super::backend::{DocInfo, Fetch, Image, PageBackend, PageInfo, PageOp, ThumbKey, Ticket};
use crate::mock::{Data, DocId, DocKind};

/// How long the worker takes over one thumbnail, to make the loading
/// visible the way a real engine does.
const DRAW_MS: u64 = 14;
/// How long an edit takes, and an extraction.
const EDIT_MS: u64 = 60;
const EXTRACT_MS: u64 = 700;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Look {
    Report,
    Slides,
    Sheet,
}

/// One page of a document.
#[derive(Clone)]
struct Slot {
    /// Which drawn page it is (what it looks like).
    source: u32,
    /// Size before rotation, in points.
    width: f32,
    height: f32,
    rotation: u16,
    blank: bool,
    look: Look,
}

impl Slot {
    fn displayed(&self) -> (f32, f32) {
        if self.rotation % 180 == 90 { (self.height, self.width) } else { (self.width, self.height) }
    }
}

struct Model {
    pages: Vec<Slot>,
    generation: u64,
    undo: Vec<(String, Vec<Slot>)>,
    redo: Vec<(String, Vec<Slot>)>,
    info: Arc<DocInfo>,
}

impl Model {
    fn refresh(&mut self) {
        self.generation += 1;
        self.info = Arc::new(DocInfo {
            pages: self
                .pages
                .iter()
                .enumerate()
                .map(|(i, s)| {
                    let (width, height) = s.displayed();
                    PageInfo { width, height, label: (i + 1).to_string(), rotation: s.rotation }
                })
                .collect(),
            generation: self.generation,
            undo: self.undo.last().map(|u| u.0.clone()),
            redo: self.redo.last().map(|u| u.0.clone()),
            read_only: None,
        });
    }
}

struct Job {
    doc: DocId,
    key: ThumbKey,
    slot: Slot,
}

#[derive(Default)]
struct Shared {
    wanted: VecDeque<Job>,
    drawing: Option<(DocId, ThumbKey)>,
    done: Vec<(DocId, ThumbKey, Option<Image>)>,
    quit: bool,
}

type Queue = Arc<(Mutex<Shared>, Condvar)>;

/// The stand-in backend.
pub struct StubBackend {
    docs: HashMap<DocId, Model>,
    seeds: HashMap<DocId, (DocKind, u32)>,
    queue: Queue,
    worker: Option<std::thread::JoinHandle<()>>,
    /// Edits not yet reported, and when they are.
    tickets: Vec<(Ticket, Instant, Result<String, String>)>,
    next_ticket: u64,
    wake: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl StubBackend {
    /// The stand-in with the documents of the mock data.
    pub fn new(data: &Data, wake: Option<Arc<dyn Fn() + Send + Sync>>) -> Self {
        let queue: Queue = Arc::new((Mutex::new(Shared::default()), Condvar::new()));
        let worker = {
            let queue = queue.clone();
            let wake = wake.clone();
            std::thread::Builder::new().name("pages thumbnails".into()).spawn(move || work(queue, wake)).ok()
        };
        let seeds = data.documents.iter().map(|d| (d.id, (d.kind, d.pages.max(1)))).collect();
        Self { docs: HashMap::new(), seeds, queue, worker, tickets: Vec::new(), next_ticket: 1, wake }
    }

    /// The model of `doc`, made on first use.
    fn model(&mut self, doc: DocId) -> &mut Model {
        let seed = self.seeds.get(&doc).copied().unwrap_or((DocKind::Pdf, 6));
        self.docs.entry(doc).or_insert_with(|| {
            let (kind, n) = seed;
            let look = match kind {
                DocKind::Slides => Look::Slides,
                DocKind::Sheets => Look::Sheet,
                _ => Look::Report,
            };
            let pages = (0..n)
                .map(|i| {
                    let (width, height) = match look {
                        Look::Slides => (960.0, 540.0),
                        Look::Sheet => (842.0, 595.0),
                        // A report with two landscape pages for its charts.
                        Look::Report if doc == DocId(1) && (i == 2 || i == 7) => (842.0, 595.0),
                        Look::Report => (595.0, 842.0),
                    };
                    Slot { source: i, width, height, rotation: 0, blank: false, look }
                })
                .collect();
            let mut m = Model {
                pages,
                generation: 0,
                undo: Vec::new(),
                redo: Vec::new(),
                info: Arc::new(DocInfo::default()),
            };
            m.refresh();
            m
        })
    }

    fn finish(&mut self, delay: u64, result: Result<String, String>) -> Ticket {
        let t = Ticket(self.next_ticket);
        self.next_ticket += 1;
        self.tickets.push((t, Instant::now() + Duration::from_millis(delay), result));
        if let Some(w) = &self.wake {
            // A frame to see the edit, and one when it is reported.
            w();
        }
        t
    }
}

impl Drop for StubBackend {
    fn drop(&mut self) {
        let (lock, cv) = &*self.queue;
        if let Ok(mut s) = lock.lock() {
            s.quit = true;
        }
        cv.notify_all();
        if let Some(h) = self.worker.take() {
            let _ = h.join();
        }
    }
}

impl PageBackend for StubBackend {
    fn poll(&mut self) -> bool {
        let now = Instant::now();
        self.tickets.iter().any(|t| t.1 <= now)
            || self.queue.0.lock().is_ok_and(|s| !s.done.is_empty())
    }

    fn busy(&self) -> bool {
        let working = self.queue.0.lock().is_ok_and(|s| !s.wanted.is_empty() || s.drawing.is_some());
        working || !self.tickets.is_empty()
    }

    fn info(&mut self, doc: DocId) -> Fetch<Arc<DocInfo>> {
        Fetch::Ready(self.model(doc).info.clone())
    }

    fn request_thumbnails(&mut self, doc: DocId, wanted: &[ThumbKey]) {
        let generation = self.model(doc).generation;
        let jobs: Vec<Job> = wanted
            .iter()
            .filter(|k| k.generation == generation)
            .filter_map(|k| {
                let slot = self.docs.get(&doc)?.pages.get(k.page as usize)?.clone();
                Some(Job { doc, key: *k, slot })
            })
            .collect();
        let (lock, cv) = &*self.queue;
        if let Ok(mut s) = lock.lock() {
            let drawing = s.drawing;
            let done: HashSet<_> = s.done.iter().map(|d| (d.0, d.1)).collect();
            s.wanted.retain(|j| j.doc != doc);
            for j in jobs {
                if drawing != Some((doc, j.key)) && !done.contains(&(doc, j.key)) {
                    s.wanted.push_back(j);
                }
            }
            cv.notify_one();
        }
    }

    fn take_thumbnails(&mut self, doc: DocId) -> Vec<(ThumbKey, Option<Image>)> {
        let Ok(mut s) = self.queue.0.lock() else { return Vec::new() };
        let (mine, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut s.done).into_iter().partition(|d| d.0 == doc);
        s.done = rest;
        mine.into_iter().map(|(_, k, i)| (k, i)).collect()
    }

    fn page_op(&mut self, doc: DocId, op: PageOp) -> Ticket {
        let name = op.name().to_string();
        let m = self.model(doc);
        let before = m.pages.clone();
        let n = m.pages.len();
        let mut delay = EDIT_MS;
        let result: Result<String, String> = match &op {
            PageOp::Rotate { pages, degrees } => {
                for &p in pages {
                    if let Some(s) = m.pages.get_mut(p as usize) {
                        s.rotation = ((s.rotation as i32 + degrees).rem_euclid(360)) as u16;
                    }
                }
                Ok(String::new())
            }
            PageOp::Delete { pages } => {
                if pages.len() >= n {
                    Err("A document needs at least one page.".into())
                } else {
                    let mut gone: Vec<usize> = pages.iter().map(|p| *p as usize).collect();
                    gone.sort_unstable();
                    gone.dedup();
                    for p in gone.into_iter().rev() {
                        if p < m.pages.len() {
                            m.pages.remove(p);
                        }
                    }
                    Ok(String::new())
                }
            }
            PageOp::Move { from, to } => {
                let (from, to) = (*from as usize, *to as usize);
                if from < n && to < n {
                    let s = m.pages.remove(from);
                    m.pages.insert(to, s);
                    Ok(String::new())
                } else {
                    Err("That page is not there.".into())
                }
            }
            PageOp::InsertBlank { at } => {
                let at = (*at as usize).min(n);
                let like = m.pages.get(at.saturating_sub(1)).or(m.pages.first()).cloned();
                if let Some(like) = like {
                    m.pages.insert(
                        at,
                        Slot { source: 1000 + m.generation as u32, rotation: 0, blank: true, ..like },
                    );
                }
                Ok(String::new())
            }
            PageOp::InsertFile { at, .. } => {
                let at = (*at as usize).min(n);
                if let Some(like) = m.pages.first().cloned() {
                    for k in 0..2 {
                        let s = Slot { source: 500 + k, rotation: 0, blank: false, ..like.clone() };
                        m.pages.insert(at + k as usize, s);
                    }
                }
                Ok(String::new())
            }
            PageOp::Extract { out, .. } => {
                delay = EXTRACT_MS;
                Ok(out.display().to_string())
            }
        };
        let changed = result.is_ok() && !matches!(op, PageOp::Extract { .. });
        if changed {
            m.undo.push((name, before));
            m.redo.clear();
            m.refresh();
        }
        self.finish(delay, result)
    }

    fn undo(&mut self, doc: DocId) -> Ticket {
        let m = self.model(doc);
        let result = match m.undo.pop() {
            Some((name, pages)) => {
                let now = std::mem::replace(&mut m.pages, pages);
                m.redo.push((name, now));
                m.refresh();
                Ok(String::new())
            }
            None => Err("Nothing to undo.".into()),
        };
        self.finish(EDIT_MS, result)
    }

    fn redo(&mut self, doc: DocId) -> Ticket {
        let m = self.model(doc);
        let result = match m.redo.pop() {
            Some((name, pages)) => {
                let now = std::mem::replace(&mut m.pages, pages);
                m.undo.push((name, now));
                m.refresh();
                Ok(String::new())
            }
            None => Err("Nothing to redo.".into()),
        };
        self.finish(EDIT_MS, result)
    }

    fn take_done(&mut self, ticket: Ticket) -> Option<Result<String, String>> {
        let at = self.tickets.iter().position(|t| t.0 == ticket)?;
        if self.tickets[at].1 > Instant::now() {
            return None;
        }
        Some(self.tickets.remove(at).2)
    }
}

// ------------------------------------------------------------------ the worker

fn work(queue: Queue, wake: Option<Arc<dyn Fn() + Send + Sync>>) {
    let (lock, cv) = &*queue;
    loop {
        let job = {
            let Ok(mut s) = lock.lock() else { return };
            loop {
                if s.quit {
                    return;
                }
                if let Some(j) = s.wanted.pop_front() {
                    s.drawing = Some((j.doc, j.key));
                    break j;
                }
                s = match cv.wait(s) {
                    Ok(s) => s,
                    Err(_) => return,
                };
            }
        };
        std::thread::sleep(Duration::from_millis(DRAW_MS));
        let image = draw(&job.slot, job.key.max_side, job.key.page);
        if let Ok(mut s) = lock.lock() {
            s.drawing = None;
            s.done.push((job.doc, job.key, Some(image)));
        }
        if let Some(w) = &wake {
            w();
        }
    }
}

/// A small deterministic generator, so a page looks the same every time.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 32) as u32
    }
    fn below(&mut self, n: u32) -> u32 {
        self.next() % n.max(1)
    }
}

/// An RGBA canvas with the few shapes a page is made of.
struct Canvas {
    w: u32,
    h: u32,
    px: Vec<u8>,
}

impl Canvas {
    fn new(w: u32, h: u32, color: [u8; 3]) -> Self {
        let mut px = Vec::with_capacity((w * h * 4) as usize);
        for _ in 0..w * h {
            px.extend_from_slice(&[color[0], color[1], color[2], 255]);
        }
        Self { w, h, px }
    }

    fn fill(&mut self, x: f32, y: f32, w: f32, h: f32, color: [u8; 3]) {
        let (x0, y0) = (x.round().max(0.0) as u32, y.round().max(0.0) as u32);
        let (x1, y1) = (((x + w).round().max(0.0) as u32).min(self.w), ((y + h).round().max(0.0) as u32).min(self.h));
        for yy in y0..y1 {
            for xx in x0..x1 {
                let i = ((yy * self.w + xx) * 4) as usize;
                self.px[i..i + 3].copy_from_slice(&color);
            }
        }
    }

    /// Turns the canvas a quarter turn clockwise, `turns` times.
    fn turned(self, turns: u16) -> Canvas {
        let mut c = self;
        for _ in 0..turns % 4 {
            let mut out = Canvas::new(c.h, c.w, [255, 255, 255]);
            for y in 0..c.h {
                for x in 0..c.w {
                    let from = ((y * c.w + x) * 4) as usize;
                    let to = ((x * c.h + (c.h - 1 - y)) * 4) as usize;
                    out.px[to..to + 4].copy_from_slice(&c.px[from..from + 4]);
                }
            }
            c = out;
        }
        c
    }
}

const PAPER: [u8; 3] = [252, 251, 249];
const INK: [u8; 3] = [38, 42, 58];
const LINE: [u8; 3] = [176, 179, 190];
const BLUE: [u8; 3] = [66, 112, 246];
const ORANGE: [u8; 3] = [255, 128, 66];

/// Draws a page fitted in `max_side` pixels: a heading, paragraphs, a chart.
fn draw(slot: &Slot, max_side: u32, page: u32) -> Image {
    let (bw, bh) = (slot.width, slot.height);
    let k = max_side as f32 / bw.max(bh);
    let (w, h) = (((bw * k).round() as u32).max(8), ((bh * k).round() as u32).max(8));
    let mut c = Canvas::new(w, h, PAPER);
    if !slot.blank {
        let mut rng = Rng(0x9E37_79B9_7F4A_7C15 ^ (slot.source as u64 + 1).wrapping_mul(0xD6E8_FEB8_6659_FD93));
        let (wf, hf) = (w as f32, h as f32);
        let m = wf.min(hf) * 0.11;
        match slot.look {
            Look::Report => {
                c.fill(m, hf * 0.08, wf * 0.46, hf * 0.026, INK);
                let line = (hf * 0.011).max(1.0);
                let step = line * 2.3;
                let mut y = hf * 0.15;
                let chart_h = hf * 0.2;
                while y < hf - m - chart_h - hf * 0.04 {
                    // A paragraph, then a gap.
                    let rows = 5 + rng.below(4);
                    for r in 0..rows {
                        if y > hf - m - chart_h - hf * 0.05 {
                            break;
                        }
                        let last = r + 1 == rows;
                        let len = if last { 0.3 + rng.below(40) as f32 / 100.0 } else { 1.0 };
                        c.fill(m, y, (wf - 2.0 * m) * len, line, LINE);
                        y += step;
                    }
                    y += step * 0.9;
                }
                // The chart: two bars of different heights, labels beside.
                let top = hf - m - chart_h;
                c.fill(m, top + chart_h * 0.2, wf * 0.3, chart_h * 0.8, BLUE);
                c.fill(m + wf * 0.31, top + chart_h * 0.45, wf * 0.2, chart_h * 0.55, ORANGE);
                for i in 0..4 {
                    c.fill(m + wf * 0.56, top + i as f32 * chart_h * 0.25, wf * (0.12 + 0.05 * rng.below(5) as f32), line, LINE);
                }
                c.fill(m, hf - m * 0.55, wf * 0.07, line, LINE);
            }
            Look::Slides => {
                c.fill(0.0, 0.0, wf, hf * 0.025, BLUE);
                c.fill(m, hf * 0.16, wf * 0.52, hf * 0.07, INK);
                c.fill(m, hf * 0.28, wf * 0.34, hf * 0.035, LINE);
                for i in 0..3 {
                    c.fill(m, hf * 0.42 + i as f32 * hf * 0.09, wf * (0.4 - 0.05 * i as f32), hf * 0.03, LINE);
                }
                c.fill(wf * 0.56, hf * 0.34, wf * 0.34, hf * 0.42, if rng.below(2) == 0 { BLUE } else { ORANGE });
                c.fill(wf * 0.64, hf * 0.5, wf * 0.2, hf * 0.26, [255, 255, 255]);
            }
            Look::Sheet => {
                c.fill(m * 0.6, m * 0.6, wf - m * 1.2, hf * 0.06, BLUE);
                let rows = 12;
                let ry = (hf - m * 1.2 - hf * 0.06) / rows as f32;
                for r in 0..rows {
                    let y = m * 0.6 + hf * 0.06 + r as f32 * ry;
                    c.fill(m * 0.6, y + ry - 1.0, wf - m * 1.2, 1.0, LINE);
                    for col in 0..5 {
                        let x = m * 0.6 + col as f32 * (wf - m * 1.2) / 5.0 + 4.0;
                        c.fill(x, y + ry * 0.3, (wf - m * 1.2) / 5.0 * (0.25 + 0.4 * rng.below(3) as f32 / 3.0), ry * 0.3, INK);
                    }
                }
            }
        }
    }
    let _ = page;
    let c = c.turned(slot.rotation / 90);
    Image { width: c.w, height: c.h, rgba: c.px }
}
