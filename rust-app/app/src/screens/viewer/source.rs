//! Where the canvas gets its pixels: tiles asked for by key, rendered off the
//! UI thread, taken back when done.
//!
//! The types mirror `crate::backend` (`TileKey`, `Scale`, `PxRect`,
//! `Image`) field for field, so the canvas is written against the
//! backend's tile model. [`TileSource`] is all the canvas needs; the
//! [`Standin`] below draws fake pages on a worker thread until the
//! backend is wired into `Data`.

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};

use rust_glass::prelude::*;

/// Device pixels per point, kept as thousandths so keys can be hashed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Scale(pub u32);

impl Scale {
    pub fn new(pixels_per_point: f32) -> Scale {
        Scale((pixels_per_point.max(0.001) * 1000.0).round() as u32)
    }
    pub fn get(self) -> f32 {
        self.0 as f32 / 1000.0
    }
}

/// A rectangle in device pixels of a page rendered at some scale.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct PxRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// A piece of a page: all of it (`rect: None`) or a tile, at `scale`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TileKey {
    pub page: u32,
    pub scale: Scale,
    pub rect: Option<PxRect>,
    pub generation: u64,
}

/// Straight RGBA8 pixels, opaque (pages are flattened on white).
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// The pixels of one document.
pub trait TileSource {
    /// The tiles wanted now, most wanted first. Replaces the last list:
    /// tiles no longer asked for are skipped (cancelled).
    fn request_tiles(&mut self, wanted: &[TileKey]);
    /// Finished tiles, each given once; `None` for a failed render.
    fn take_tiles(&mut self, out: &mut Vec<(TileKey, Option<Image>)>);
    /// Called from the worker when a tile is done, to wake the frame.
    fn set_waker(&mut self, wake: Arc<dyn Fn() + Send + Sync>);
}

// ------------------------------------------------------------------ stand-in

/// A word on a fake page, in points.
#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub rect: Rect,
    pub text: &'static str,
    pub heading: bool,
}

/// What a fake page holds: words and coloured blocks, in points.
#[derive(Clone, Debug, Default)]
pub struct PageModel {
    pub size: Vec2,
    pub words: Vec<Word>,
    pub blocks: Vec<(Rect, [u8; 3])>,
}

const VOCAB: [&str; 40] = [
    "Artefact", "keeps", "documents,", "notes", "and", "to-dos", "on", "one", "glass", "desk.", "This",
    "report", "covers", "the", "quarter's", "progress,", "reading", "experience,", "tools", "for",
    "editing,", "signing", "sharing", "PDF", "files.", "Every", "page", "renders", "in", "tiles", "at",
    "zoom", "level", "sharp", "while", "you", "pinch", "scroll", "through", "pages.",
];

/// A small hash for the fake text, so a page is the same every time.
fn mix(a: u64) -> u64 {
    let mut x = a.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x >> 31;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^ (x >> 29)
}

/// The fake page `page` of a document of `size` points.
pub fn page_model(page: usize, size: Vec2) -> PageModel {
    let mut m = PageModel { size, ..Default::default() };
    let unit = size.x / 612.0;
    let margin = 64.0 * unit;
    let body = 10.5 * unit;
    let line = body * 1.45;
    let char_w = body * 0.5;
    let right = size.x - margin;
    let mut y = margin + 6.0 * unit;
    let heading = ["Chapter", "1:", "Section", "heading"];
    let num = ["1:", "2:", "3:", "4:", "5:", "6:", "7:", "8:", "9:", "10:", "11:", "12:"];
    // The heading.
    let hs = 22.0 * unit;
    let mut x = margin;
    for (i, w) in heading.iter().enumerate() {
        let text = if i == 1 { num[page % num.len()] } else { w };
        let ww = text.len() as f32 * hs * 0.55;
        m.words.push(Word { rect: Rect::from_min_size(vec2(x, y), vec2(ww, hs)), text, heading: true });
        x += ww + hs * 0.3;
    }
    y += hs * 2.2;
    let mut seed = mix(page as u64 + 1);
    let mut paragraph = 0;
    while y + line < size.y - margin * 1.4 {
        // A picture block in the second paragraph of every page.
        if paragraph == 2 && size.y > size.x {
            let h = 110.0 * unit;
            m.blocks.push((Rect::from_min_size(vec2(margin, y), vec2(150.0 * unit, h)), [80, 125, 255]));
            m.blocks.push((
                Rect::from_min_size(vec2(margin + 165.0 * unit, y + 28.0 * unit), vec2(90.0 * unit, h - 28.0 * unit)),
                [255, 138, 80],
            ));
            y += h + line;
            paragraph += 1;
            continue;
        }
        let lines = 4 + (mix(seed) % 4) as usize;
        for l in 0..lines {
            if y + line >= size.y - margin * 1.4 {
                break;
            }
            let mut x = margin;
            let end = if l + 1 == lines { margin + (right - margin) * 0.55 } else { right };
            loop {
                seed = mix(seed);
                let text = VOCAB[(seed % VOCAB.len() as u64) as usize];
                let ww = text.len() as f32 * char_w;
                if x + ww > end {
                    break;
                }
                m.words.push(Word {
                    rect: Rect::from_min_size(vec2(x, y + body * 0.18), vec2(ww, body * 0.82)),
                    text,
                    heading: false,
                });
                x += ww + char_w * 0.9;
            }
            y += line;
        }
        y += line * 0.8;
        paragraph += 1;
    }
    // The page number at the foot.
    let foot = format!("{}", page + 1);
    let fw = (foot.len() as f32 + 5.0) * char_w;
    m.words.push(Word {
        rect: Rect::from_min_size(vec2(margin, size.y - margin * 0.9), vec2(fw, body * 0.82)),
        text: "Page",
        heading: false,
    });
    m
}

/// Draws `model` into a tile at `scale` px per point: white paper, words as
/// ink strokes, blocks as colour.
fn render(model: &PageModel, scale: f32, rect: PxRect) -> Image {
    let (w, h) = (rect.width.max(1), rect.height.max(1));
    let mut rgba = vec![255u8; (w * h * 4) as usize];
    let ox = rect.x as f32;
    let oy = rect.y as f32;
    let mut fill = |r: Rect, color: [u8; 3], alpha: f32| {
        let x0 = r.min.x * scale - ox;
        let y0 = r.min.y * scale - oy;
        let x1 = r.max.x * scale - ox;
        let y1 = r.max.y * scale - oy;
        if x1 <= 0.0 || y1 <= 0.0 || x0 >= w as f32 || y0 >= h as f32 {
            return;
        }
        let (px0, py0) = (x0.floor().max(0.0) as u32, y0.floor().max(0.0) as u32);
        let (px1, py1) = (x1.ceil().min(w as f32) as u32, y1.ceil().min(h as f32) as u32);
        for py in py0..py1 {
            let cy = ((py as f32 + 1.0).min(y1) - (py as f32).max(y0)).clamp(0.0, 1.0);
            for px in px0..px1 {
                let cx = ((px as f32 + 1.0).min(x1) - (px as f32).max(x0)).clamp(0.0, 1.0);
                let a = cx * cy * alpha;
                let i = ((py * w + px) * 4) as usize;
                for c in 0..3 {
                    let d = rgba[i + c] as f32;
                    rgba[i + c] = (d + (color[c] as f32 - d) * a).round() as u8;
                }
            }
        }
    };
    for (r, c) in &model.blocks {
        fill(*r, *c, 1.0);
    }
    for word in &model.words {
        if word.heading {
            fill(word.rect, [20, 22, 30], 1.0);
        } else {
            // A word as a line of ink, a little lighter than solid black.
            fill(word.rect, [36, 38, 46], 0.62);
        }
    }
    Image { width: w, height: h, rgba }
}

struct Queue {
    jobs: VecDeque<TileKey>,
    done: Vec<(TileKey, Option<Image>)>,
    /// Keys being drawn right now.
    busy: Vec<TileKey>,
    quit: bool,
    wake: Option<Arc<dyn Fn() + Send + Sync>>,
}

struct Shared {
    queue: Mutex<Queue>,
    cv: Condvar,
    sizes: Vec<Vec2>,
    /// A pause per tile, to show low resolution first in captures.
    delay_ms: u64,
}

/// Fake pages drawn by two workers, the way the backend's mock does it.
pub struct Standin {
    shared: Arc<Shared>,
    workers: Vec<std::thread::JoinHandle<()>>,
}

impl Standin {
    /// A document of pages of `sizes` points.
    pub fn new(sizes: Vec<Vec2>, delay_ms: u64) -> Self {
        let shared = Arc::new(Shared {
            queue: Mutex::new(Queue { jobs: VecDeque::new(), done: Vec::new(), busy: Vec::new(), quit: false, wake: None }),
            cv: Condvar::new(),
            sizes,
            delay_ms,
        });
        let workers = (0..2)
            .map(|_| {
                let s = shared.clone();
                std::thread::spawn(move || work(s))
            })
            .collect();
        Self { shared, workers }
    }

    pub fn sizes(&self) -> &[Vec2] {
        &self.shared.sizes
    }

    /// Tiles queued or being drawn.
    pub fn pending(&self) -> usize {
        let q = self.shared.queue.lock().expect("queue");
        q.jobs.len() + q.busy.len()
    }
}

fn work(s: Arc<Shared>) {
    let mut models: std::collections::HashMap<u32, Arc<PageModel>> = Default::default();
    loop {
        let key = {
            let mut q = s.queue.lock().expect("queue");
            loop {
                if q.quit {
                    return;
                }
                if let Some(k) = q.jobs.pop_front() {
                    q.busy.push(k);
                    break k;
                }
                q = s.cv.wait(q).expect("queue");
            }
        };
        if s.delay_ms > 0 {
            std::thread::sleep(std::time::Duration::from_millis(s.delay_ms));
        }
        let size = s.sizes.get(key.page as usize).copied();
        let image = size.map(|size| {
            let model = models.entry(key.page).or_insert_with(|| Arc::new(page_model(key.page as usize, size)));
            let scale = key.scale.get();
            let rect = key.rect.unwrap_or(PxRect {
                x: 0,
                y: 0,
                width: (size.x * scale).round() as u32,
                height: (size.y * scale).round() as u32,
            });
            render(model, scale, rect)
        });
        let wake = {
            let mut q = s.queue.lock().expect("queue");
            q.busy.retain(|k| *k != key);
            q.done.push((key, image));
            q.wake.clone()
        };
        if let Some(w) = wake {
            w();
        }
    }
}

impl Drop for Standin {
    fn drop(&mut self) {
        self.shared.queue.lock().expect("queue").quit = true;
        self.shared.cv.notify_all();
        for w in self.workers.drain(..) {
            let _ = w.join();
        }
    }
}

impl TileSource for Standin {
    fn request_tiles(&mut self, wanted: &[TileKey]) {
        let mut q = self.shared.queue.lock().expect("queue");
        let Queue { jobs, done, busy, .. } = &mut *q;
        jobs.clear();
        for k in wanted {
            if !busy.contains(k) && !done.iter().any(|(d, _)| d == k) {
                jobs.push_back(*k);
            }
        }
        drop(q);
        self.shared.cv.notify_all();
    }

    fn take_tiles(&mut self, out: &mut Vec<(TileKey, Option<Image>)>) {
        out.append(&mut self.shared.queue.lock().expect("queue").done);
    }

    fn set_waker(&mut self, wake: Arc<dyn Fn() + Send + Sync>) {
        self.shared.queue.lock().expect("queue").wake = Some(wake);
    }
}
