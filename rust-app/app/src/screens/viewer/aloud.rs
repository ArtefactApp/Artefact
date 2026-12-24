//! Read aloud over the pages, like the Kotlin `ReadAloud`: the page's text in
//! paragraphs, said by the phone's voice ([`crate::voice::Speech`]) a
//! paragraph at a time. The paragraph being read is marked pale yellow, its
//! current word stronger; the pages scroll to follow and turn when a page is
//! done. Without a voice a timer paces the words, so the bar still works.

use std::sync::Arc;

use rust_glass::prelude::*;

use super::canvas::{Canvas, Overlay, PageMap};
use crate::backend::{Backend, Fetch, PageText, PtRect};
use crate::mock::DocId;
use crate::screens::audio::player::{Bar, SPEEDS};
use crate::voice::{Speech, SpeechEvent};

/// Words a voice says a second at 1x (160 a minute), for the timer.
const WORDS_PER_SECOND: f32 = 160.0 / 60.0;
/// Words in fifteen seconds at 1x.
const SKIP_WORDS: f32 = 15.0 * 128.0 / 60.0;

struct Word {
    /// Byte range in the block's text.
    b: (usize, usize),
    /// Glyph range on the page.
    g: (usize, usize),
}

struct Block {
    text: String,
    words: Vec<Word>,
    /// One box per line, points.
    lines: Vec<PtRect>,
}

struct Loaded {
    page: usize,
    text: Arc<PageText>,
    blocks: Vec<Block>,
}

/// The page's text as paragraphs of words.
fn blocks_of(t: &PageText) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    let mut prev: Option<PtRect> = None;
    for line in t.lines() {
        let gl = &t.glyphs[line.clone()];
        let boxes: Vec<&PtRect> = gl.iter().filter(|g| !g.ch.is_whitespace()).map(|g| &g.rect).collect();
        let Some(first) = boxes.first() else { continue };
        let rect = boxes.iter().fold(**first, |a, b| a.union(b));
        let h = rect.height().max(1.0);
        // A new paragraph after a gap taller than part of a line.
        let gap = prev.map_or(0.0, |p| rect.y0 - p.y1);
        if out.is_empty() || gap > h * 0.6 {
            out.push(Block { text: String::new(), words: Vec::new(), lines: Vec::new() });
        }
        prev = Some(rect);
        let b = out.last_mut().unwrap();
        b.lines.push(rect);
        let mut start: Option<usize> = None;
        let flush = |b: &mut Block, s: usize, e: usize| {
            if !b.text.is_empty() {
                b.text.push(' ');
            }
            let b0 = b.text.len();
            for g in &t.glyphs[s..e] {
                b.text.push(g.ch);
            }
            b.words.push(Word { b: (b0, b.text.len()), g: (s, e) });
        };
        for i in line.clone() {
            let g = &t.glyphs[i];
            let apart = i > line.start && !g.ch.is_whitespace() && {
                let p = &t.glyphs[i - 1];
                !p.ch.is_whitespace() && g.rect.x0 - p.rect.x1 > g.rect.height().max(1.0) * 0.3
            };
            if g.ch.is_whitespace() || apart {
                if let Some(s) = start.take() {
                    flush(b, s, i);
                }
            }
            if !g.ch.is_whitespace() && start.is_none() {
                start = Some(i);
            }
        }
        if let Some(s) = start {
            flush(b, s, line.end);
        }
    }
    out.retain(|b| !b.words.is_empty());
    out
}

fn union(t: &PageText, g: (usize, usize)) -> Option<PtRect> {
    t.glyphs[g.0..g.1].iter().filter(|g| !g.ch.is_whitespace()).map(|g| g.rect).reduce(|a, b| a.union(&b))
}

/// Read aloud, while its bar shows.
pub struct Aloud {
    pub page: usize,
    pub speed: usize,
    playing: bool,
    finished: bool,
    speech: Speech,
    /// A voice is speaking and drives the words (else the timer does).
    live: bool,
    resync: bool,
    loaded: Option<Loaded>,
    block: usize,
    word: usize,
    word_t: f32,
    /// Byte offset in the block's text where the speech began.
    base: usize,
    shown: f32,
    /// Start at the block holding this glyph, once the page is in.
    start_glyph: Option<usize>,
    /// Start at this paragraph and word of the page (a remembered place).
    start_at: Option<(usize, usize)>,
    /// The block the pages were last scrolled for.
    followed: Option<(usize, usize)>,
    problem: Option<&'static str>,
    titled: bool,
}

impl Drop for Aloud {
    fn drop(&mut self) {
        self.speech.stop();
        crate::host::read_aloud_end();
    }
}

impl Aloud {
    /// Starts reading at the top of `page`, or at `glyph` of it.
    pub fn new(page: usize, glyph: Option<usize>) -> Self {
        Self {
            page,
            speed: 2,
            playing: true,
            finished: false,
            speech: Speech::new(),
            live: false,
            resync: true,
            loaded: None,
            block: 0,
            word: 0,
            word_t: 0.0,
            base: 0,
            shown: 0.0,
            start_glyph: glyph,
            start_at: None,
            followed: None,
            problem: None,
            titled: false,
        }
    }

    /// Starts where the reading was left: `place` is page, paragraph, word.
    pub fn resume(place: [u32; 3]) -> Self {
        let mut a = Self::new(place[0] as usize, None);
        a.start_at = Some((place[1] as usize, place[2] as usize));
        a
    }

    /// Where the reading is: page, paragraph, word. `None` once it is done.
    pub fn position(&self) -> Option<[u32; 3]> {
        if self.finished {
            return None;
        }
        Some([self.page as u32, self.block as u32, self.word as u32])
    }

    /// Moves the reading to `glyph` of `page` (Read from here).
    pub fn restart_at(&mut self, page: usize, glyph: usize) {
        self.speech.stop();
        self.live = false;
        self.page = page;
        self.loaded = None;
        self.start_glyph = Some(glyph);
        self.finished = false;
        self.playing = true;
        self.resync = true;
    }

    fn speak_here(&mut self) -> bool {
        let Some(l) = &self.loaded else { return false };
        let Some(b) = l.blocks.get(self.block) else { return false };
        let at = b.words.get(self.word).map_or(0, |w| w.b.0);
        self.base = at;
        let text = b.text[at..].to_string();
        self.speech.speak(&text, SPEEDS[self.speed.min(6)], "")
    }

    fn halt(&mut self) {
        self.speech.stop();
        self.live = false;
    }

    /// The page is read: the next one with text, or the end.
    fn next_page(&mut self, count: usize) {
        self.halt();
        if self.page + 1 < count {
            self.page += 1;
            self.loaded = None;
            self.block = 0;
            self.word = 0;
            self.resync = true;
        } else {
            self.playing = false;
            self.finished = true;
            self.page = 0;
            self.loaded = None;
        }
    }

    /// Steps words on or back across paragraphs and pages.
    fn step(&mut self, forward: bool, words: usize, count: usize) {
        self.finished = false;
        let Some(l) = &self.loaded else { return };
        let mut left = words;
        let (mut blk, mut w) = (self.block, self.word);
        while left > 0 {
            if forward {
                let room = l.blocks[blk].words.len().saturating_sub(w + 1);
                if left <= room {
                    w += left;
                    break;
                }
                left -= room + 1;
                if blk + 1 >= l.blocks.len() {
                    if self.page + 1 < count {
                        self.halt();
                        self.page += 1;
                        self.loaded = None;
                        self.block = 0;
                        self.word = 0;
                        self.resync = self.playing;
                        return;
                    }
                    w = l.blocks[blk].words.len().saturating_sub(1);
                    break;
                }
                blk += 1;
                w = 0;
            } else {
                if left <= w {
                    w -= left;
                    break;
                }
                left -= w + 1;
                if blk == 0 {
                    w = 0;
                    break;
                }
                blk -= 1;
                w = l.blocks[blk].words.len().saturating_sub(1);
            }
        }
        self.block = blk;
        self.word = w;
        self.word_t = 0.0;
        self.halt();
        self.resync = self.playing;
    }

    /// Runs the reading for a frame and draws the bar. Returns `true` when it
    /// is stopped.
    pub fn show(
        &mut self,
        ctx: &mut Context,
        area: Rect,
        backend: &mut dyn Backend,
        doc: DocId,
        title: &str,
        count: usize,
        canvas: &mut Canvas,
    ) -> bool {
        if !self.titled {
            self.titled = true;
            crate::host::read_aloud_title(title);
        }
        if self.loaded.as_ref().is_none_or(|l| l.page != self.page) {
            match backend.page_text(doc, self.page as u32) {
                Fetch::Pending => ctx.request_repaint_after(std::time::Duration::from_millis(40)),
                got => {
                    let text = match got {
                        Fetch::Ready(t) => t,
                        _ => Arc::new(PageText::default()),
                    };
                    let blocks = blocks_of(&text);
                    self.block = 0;
                    self.word = 0;
                    if let Some((b, w)) = self.start_at.take() {
                        if let Some(blk) = blocks.get(b) {
                            self.block = b;
                            self.word = w.min(blk.words.len().saturating_sub(1));
                        }
                    }
                    if let Some(g) = self.start_glyph.take() {
                        'find: for (i, b) in blocks.iter().enumerate() {
                            for (j, w) in b.words.iter().enumerate() {
                                if w.g.1 > g {
                                    self.block = i;
                                    self.word = j;
                                    break 'find;
                                }
                            }
                        }
                    }
                    self.loaded = Some(Loaded { page: self.page, text, blocks });
                    self.followed = None;
                    if canvas.current_page() != self.page {
                        canvas.go_to_page(self.page);
                    }
                }
            }
        }
        let empty = self.loaded.as_ref().is_some_and(|l| l.blocks.is_empty());
        if empty && self.playing {
            // A page with no text (a scan): on to the next.
            self.next_page(count);
        }
        self.pump(ctx.dt, count);
        if self.playing {
            crate::host::keep_screen_on(true);
        }
        self.follow(canvas, ctx.screen);
        if self.playing {
            ctx.request_repaint();
        }

        // The bar.
        let (before, total) = match &self.loaded {
            Some(l) if !l.blocks.is_empty() => (
                l.blocks.iter().take(self.block).map(|b| b.words.len()).sum::<usize>() + self.word,
                l.blocks.iter().map(|b| b.words.len()).sum::<usize>().max(1),
            ),
            _ => (0, 1),
        };
        let progress = if self.finished {
            1.0
        } else {
            (self.page as f32 + (before as f32 + self.word_t.max(0.0)) / total as f32) / count.max(1) as f32
        };
        self.shown += (progress - self.shown) * (1.0 - (-ctx.dt * 12.0).exp());
        let caption = format!("Page {} of {}", self.page + 1, count);
        let problem = self.problem;
        let bar = Bar {
            title,
            caption: &caption,
            playing: self.playing,
            finished: self.finished,
            speed: self.speed,
            progress: self.shown.clamp(0.0, 1.0),
            phase: (ctx.time as f32 * 2.0) % std::f32::consts::TAU,
            problem,
        };
        let out = bar.show(ctx, area);
        if out.toggle {
            if self.playing {
                self.playing = false;
                self.halt();
            } else {
                if self.finished {
                    self.finished = false;
                    self.page = 0;
                    self.loaded = None;
                    self.block = 0;
                    self.word = 0;
                }
                self.playing = true;
                self.resync = true;
            }
        }
        let n = ((SKIP_WORDS * SPEEDS[self.speed.min(6)]).round() as usize).max(1);
        if out.back {
            self.step(false, n, count);
        }
        if out.forward {
            self.step(true, n, count);
        }
        if let Some(sp) = out.speed {
            self.speed = sp;
            self.speech.set_rate(SPEEDS[sp.min(6)]);
            if self.playing {
                self.halt();
                self.resync = true;
            }
        }
        out.stop
    }

    fn pump(&mut self, dt: f32, count: usize) {
        if !self.playing {
            return;
        }
        let Some(l) = &self.loaded else { return };
        if l.blocks.is_empty() {
            return;
        }
        if self.resync {
            self.resync = false;
            self.live = self.speak_here();
            self.problem = if self.live || self.speech.available() {
                None
            } else {
                Some("Read aloud needs a text-to-speech voice on this phone.")
            };
        }
        if self.live {
            for e in self.speech.poll(dt) {
                match e {
                    SpeechEvent::Word { start, .. } => {
                        let abs = self.base + start;
                        let Some(l) = &self.loaded else { return };
                        let b = &l.blocks[self.block.min(l.blocks.len() - 1)];
                        let i = b.words.partition_point(|w| w.b.0 < abs);
                        self.word = i.min(b.words.len().saturating_sub(1));
                        self.word_t = 0.0;
                    }
                    SpeechEvent::Finished => {
                        self.block += 1;
                        self.word = 0;
                        let n = self.loaded.as_ref().map_or(0, |l| l.blocks.len());
                        if self.block >= n {
                            self.next_page(count);
                        } else {
                            self.live = self.speak_here();
                        }
                        return;
                    }
                    SpeechEvent::Failed => self.live = false,
                    SpeechEvent::Started => {}
                }
            }
            return;
        }
        // No voice: the words go by on a timer.
        self.word_t += dt * SPEEDS[self.speed.min(6)] * WORDS_PER_SECOND;
        while self.word_t >= 1.0 {
            self.word_t -= 1.0;
            self.word += 1;
            let Some(l) = &self.loaded else { return };
            if self.word >= l.blocks[self.block].words.len() {
                self.word = 0;
                self.block += 1;
                self.word_t = -0.6;
                if self.block >= l.blocks.len() {
                    self.next_page(count);
                    return;
                }
            }
        }
    }

    /// Scrolls so the paragraph being read is in view.
    fn follow(&mut self, canvas: &mut Canvas, screen: Rect) {
        let Some(l) = &self.loaded else { return };
        let key = (l.page, self.block);
        if self.followed == Some(key) {
            return;
        }
        let Some(b) = l.blocks.get(self.block) else { return };
        let Some(first) = b.lines.first() else { return };
        self.followed = Some(key);
        let map = canvas.map();
        let top = map.to_screen(l.page, vec2(first.x0, first.y0)).y;
        let area = map.area();
        if top < area.min.y + 90.0 || top > area.max.y - 260.0 {
            canvas.go_to_point(l.page, vec2(first.x0, (first.y0 - 24.0).max(0.0)), screen.height() * 0.14);
        }
    }

    /// What to paint on the pages: the paragraph and the word.
    pub fn highlight(&self) -> Option<Highlight> {
        let l = self.loaded.as_ref()?;
        let b = l.blocks.get(self.block)?;
        let word = b.words.get(self.word).and_then(|w| union(&l.text, w.g));
        Some(Highlight { page: l.page, block: b.lines.clone(), word })
    }
}

/// The marks on the page being read.
pub struct Highlight {
    page: usize,
    block: Vec<PtRect>,
    word: Option<PtRect>,
}

impl Highlight {
    /// Marks nothing.
    pub fn none() -> Self {
        Self { page: usize::MAX, block: Vec::new(), word: None }
    }
}

impl Overlay for Highlight {
    fn show(&mut self, ui: &mut Ui, map: &PageMap) {
        if !map.visible().contains(&self.page) {
            return;
        }
        let r = |r: &PtRect| {
            map.rect_to_screen(self.page, Rect { min: vec2(r.x0, r.y0), max: vec2(r.x1, r.y1) })
        };
        let mut p = ui.painter();
        for l in &self.block {
            p.fill(r(l).expand(1.0), 2.0, Color::hex(0xFFF27A).alpha(0.42));
        }
        if let Some(w) = &self.word {
            p.fill(r(w).expand(1.5), 2.0, Color::hex(0xF8D904).alpha(0.7));
        }
    }
}
