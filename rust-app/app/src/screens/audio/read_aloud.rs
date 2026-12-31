//! Read aloud of Word documents and slides (a PDF goes to the viewer, which
//! reads over its pages: `viewer::aloud`). The document is read paragraph by
//! paragraph; the paragraph being read is tinted pale yellow and the word a
//! stronger yellow, the page follows the reading, a tap on a word moves it
//! there. The words are spoken by [`crate::voice::Speech`] and the highlight
//! follows its word events; with no voice a timer says them instead (about 160
//! a minute at 1.0x). The player bar is [`super::player`].

use rust_glass::prelude::*;
use rust_glass::widgets::scroll::{scroll_offset, set_scroll_offset};

use super::player::{self, Bar, SPEEDS};
use super::waveform::SKY;
use crate::kit::fonts::Face;
use crate::kit::header;
use crate::mock::{Data, DocId};
use crate::mock_office::OfficeDoc;
use crate::shell::Nav;
use crate::voice::{Speech, SpeechEvent};

/// Words a minute at 1.0x.
const WORDS_PER_SECOND: f32 = 160.0 / 60.0;
/// What 15 seconds are, in words, at 1.0x (128 words a minute).
const SKIP_WORDS: f32 = 15.0 * 128.0 / 60.0;
const START_OVER: &str = "read aloud screen start over";

/// One paragraph: its words as byte ranges, and the page it is on.
struct Block {
    text: String,
    words: Vec<(usize, usize)>,
    page: usize,
}

fn words_of(text: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut start = None;
    for (i, c) in text.char_indices() {
        match (c.is_whitespace(), start) {
            (false, None) => start = Some(i),
            (true, Some(s)) => {
                out.push((s, i));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        out.push((s, text.len()));
    }
    out
}

pub struct State {
    doc: Option<DocId>,
    title: String,
    pages: usize,
    blocks: Vec<Block>,
    playing: bool,
    finished: bool,
    started: bool,
    speed: usize,
    block: usize,
    word: usize,
    /// How far into the word, 0 to 1.
    word_t: f32,
    shown_progress: Spring,
    phase: f32,
    /// The block the page is following to, and the page's own movement.
    follow: Option<Spring>,
    follow_to: f32,
    last_block: usize,
    /// Where each block began in the last frame, in content coordinates.
    block_y: Vec<f32>,
    speech: Speech,
    /// A voice is speaking and drives the words (else the timer does).
    live: bool,
    /// The speech must restart from the current word.
    resync: bool,
    /// Byte offset in the block text where the speech began.
    base: usize,
    /// The document the notification was told about.
    title_sent: Option<DocId>,
    /// The key the place is kept under in `Data::aloud_screen`.
    key: String,
    lang: &'static str,
}

impl Default for State {
    fn default() -> Self {
        Self {
            doc: None,
            title: String::new(),
            pages: 1,
            blocks: Vec::new(),
            playing: false,
            finished: false,
            started: false,
            speed: 2,
            block: 0,
            word: 0,
            word_t: 0.0,
            shown_progress: Spring::new(0.0),
            phase: 0.0,
            follow: None,
            follow_to: 0.0,
            last_block: 0,
            block_y: Vec::new(),
            speech: Speech::new(),
            live: false,
            resync: false,
            base: 0,
            title_sent: None,
            key: String::new(),
            lang: "",
        }
    }
}

impl State {
    fn load(&mut self, data: &mut Data, id: DocId) {
        *self = State::default();
        self.doc = Some(id);
        let Some(doc) = data.doc(id).cloned() else { return };
        self.title = doc.title();
        self.pages = doc.pages.max(1) as usize;
        let spoken = data.office(id).map(|d| d.spoken()).unwrap_or_else(|| OfficeDoc::make(&doc).spoken());
        let n = spoken.len().max(1);
        self.blocks = spoken
            .into_iter()
            .filter(|t| !t.trim().is_empty())
            .enumerate()
            .map(|(i, text)| Block { words: words_of(&text), page: i * self.pages / n, text })
            .collect();
        self.block_y = vec![0.0; self.blocks.len()];
        self.speed = super::saved_speed(data);
        self.lang = super::speech_lang(data);
        self.key = match data.backend.path(id) {
            Some(p) => p.to_string_lossy().into_owned(),
            None => doc.name.clone(),
        };
    }

    /// The remembered place of this document: paragraph and word, if any.
    fn saved(&self, data: &Data) -> Option<(usize, usize)> {
        let p = data.aloud_screen.iter().find(|(k, _)| *k == self.key)?.1;
        let b = self.blocks.get(p[0] as usize)?;
        Some((p[0] as usize, (p[1] as usize).min(b.words.len().saturating_sub(1))))
    }

    /// Keeps the place (gone once the reading is over or stopped).
    fn remember(&self, data: &mut Data) {
        let at = data.aloud_screen.iter().position(|(k, _)| *k == self.key);
        let keep = self.started && !self.finished;
        match (keep, at) {
            (true, Some(i)) => data.aloud_screen[i].1 = [self.block as u32, self.word as u32, self.speed as u32],
            (true, None) => {
                data.aloud_screen.push((self.key.clone(), [self.block as u32, self.word as u32, self.speed as u32]))
            }
            (false, Some(i)) if self.finished => {
                data.aloud_screen.remove(i);
            }
            _ => {}
        }
        data.aloud_screen.truncate(200);
    }

    fn total_words(&self) -> usize {
        self.blocks.iter().map(|b| b.words.len()).sum()
    }

    fn words_before(&self, block: usize) -> usize {
        self.blocks.iter().take(block).map(|b| b.words.len()).sum()
    }

    /// Words read so far, as a share of all of them.
    pub fn progress(&self) -> f32 {
        let total = self.total_words().max(1) as f32;
        if self.finished {
            return 1.0;
        }
        ((self.words_before(self.block) + self.word) as f32 + self.word_t) / total
    }

    fn page(&self) -> usize {
        self.blocks.get(self.block).map_or(0, |b| b.page)
    }

    /// Speaks from the current word to the end of its paragraph.
    fn speak_here(&mut self) -> bool {
        let Some(b) = self.blocks.get(self.block) else { return false };
        let at = b.words.get(self.word).map_or(0, |w| w.0);
        self.base = at;
        let (text, rate) = (b.text[at..].to_string(), SPEEDS[self.speed]);
        self.speech.speak(&text, rate, self.lang)
    }

    /// Follows the voice for `dt` seconds, or the timer when there is none.
    fn pump(&mut self, dt: f32) {
        if !self.playing {
            if self.live {
                self.speech.stop();
            }
            return;
        }
        if self.resync {
            self.resync = false;
            self.speech.set_rate(SPEEDS[self.speed]);
            self.live = self.speak_here();
        }
        if self.live {
            for e in self.speech.poll(dt) {
                match e {
                    SpeechEvent::Word { start, .. } => {
                        let abs = self.base + start;
                        if let Some(i) = self.blocks[self.block].words.iter().position(|w| w.0 == abs) {
                            self.word = i;
                            self.word_t = 0.0;
                        }
                    }
                    SpeechEvent::Finished => {
                        self.block += 1;
                        self.word = 0;
                        if self.block >= self.blocks.len() {
                            self.block = 0;
                            self.playing = false;
                            self.finished = true;
                            self.live = false;
                        } else {
                            self.live = self.speak_here();
                        }
                    }
                    SpeechEvent::Failed => self.live = false,
                    SpeechEvent::Started => {}
                }
            }
            return;
        }
        self.advance(dt);
    }

    /// Reads on for `dt` seconds.
    fn advance(&mut self, dt: f32) {
        if !self.playing || self.live {
            return;
        }
        self.word_t += dt * SPEEDS[self.speed] * WORDS_PER_SECOND;
        while self.word_t >= 1.0 {
            self.word_t -= 1.0;
            self.word += 1;
            if self.word >= self.blocks[self.block].words.len() {
                // The next paragraph, after the breath between them.
                self.word = 0;
                self.block += 1;
                self.word_t = -0.6;
                if self.block >= self.blocks.len() {
                    self.block = 0;
                    self.word_t = 0.0;
                    self.playing = false;
                    self.finished = true;
                    return;
                }
            }
        }
    }

    /// Steps `words` words on or back, across paragraphs.
    fn step_words(&mut self, forward: bool, words: usize) {
        self.finished = false;
        let mut left = words;
        while left > 0 {
            if forward {
                let room = self.blocks[self.block].words.len().saturating_sub(self.word + 1);
                if left <= room {
                    self.word += left;
                    break;
                }
                left -= room + 1;
                if self.block + 1 >= self.blocks.len() {
                    // Past the end: the reading is over.
                    self.playing = false;
                    self.finished = true;
                    self.block = self.blocks.len() - 1;
                    self.word = self.blocks[self.block].words.len().saturating_sub(1);
                    return;
                }
                self.block += 1;
                self.word = 0;
            } else {
                if left <= self.word {
                    self.word -= left;
                    break;
                }
                left -= self.word + 1;
                if self.block == 0 {
                    self.word = 0;
                    break;
                }
                self.block -= 1;
                self.word = self.blocks[self.block].words.len().saturating_sub(1);
            }
        }
        self.word_t = 0.0;
    }

    fn skip(&mut self, forward: bool) {
        let n = ((SKIP_WORDS * SPEEDS[self.speed]).round() as usize).max(1);
        self.step_words(forward, n);
    }

    fn play(&mut self) {
        if self.finished {
            self.block = 0;
            self.word = 0;
            self.word_t = 0.0;
            self.finished = false;
        }
        self.started = true;
        self.playing = true;
        self.resync = true;
    }

    fn stop(&mut self) {
        self.speech.stop();
        self.live = false;
        self.resync = false;
        self.playing = false;
        self.finished = false;
        self.block = 0;
        self.word = 0;
        self.word_t = 0.0;
        self.started = false;
    }
}

/// The paper and its ink.
fn paper(dark: bool) -> (Color, Color) {
    if dark {
        (Color::rgb(0.118, 0.118, 0.133), Color::rgb(0.91, 0.91, 0.925))
    } else {
        (Color::WHITE, Color::rgb(0.106, 0.106, 0.122))
    }
}

pub fn show(st: &mut State, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data) {
    let want = data.read_aloud_doc.unwrap_or(DocId(1));
    // A PDF is read over its pages, in the viewer (Kotlin `startPendingTool`).
    if data.read_aloud_doc.is_some() && data.doc(want).is_some_and(|d| d.kind == crate::mock::DocKind::Pdf) {
        data.read_aloud_doc = None;
        data.start_tool = Some(crate::screens::viewer::quick::QuickTool::ReadAloud);
        data.touch_recent(want);
        nav.replace(crate::shell::Route::Viewer(want));
        ctx.request_repaint();
        return;
    }
    if st.doc != Some(want) {
        if let crate::backend::Fetch::Ready(i) = data.backend.info(want)
            && i.encrypted
        {
            ctx.haptic(Feel::Reject);
            ctx.toast(Some(Icon::Warning), crate::i18n::tr("msg_read_aloud_encrypted"));
            data.read_aloud_doc = None;
            nav.back();
            return;
        }
        st.load(data, want);
        if let Some((b, w)) = st.saved(data) {
            st.block = b;
            st.word = w;
            st.last_block = b;
            ctx.toast_with_action(None, crate::i18n::tr("msg_read_aloud_resumed"), crate::i18n::tr("msg_read_aloud_start_over"), START_OVER);
        }
    }
    if ctx.toast_taken(START_OVER) {
        st.speech.stop();
        st.live = false;
        st.block = 0;
        st.word = 0;
        st.word_t = 0.0;
        st.finished = false;
        st.last_block = usize::MAX;
        if st.playing {
            st.resync = true;
        }
        if let Some(i) = data.aloud_screen.iter().position(|(k, _)| *k == st.key) {
            data.aloud_screen.remove(i);
        }
    }
    let dt = ctx.dt;
    st.pump(dt);
    st.remember(data);
    let target = st.progress();
    if st.shown_progress.step(target, ctx.tuning(rust_glass::motion::fluid::follow()), dt) {
        ctx.request_repaint();
    }
    if st.playing {
        st.phase = (st.phase + dt * 5.0) % std::f32::consts::TAU;
        ctx.request_repaint();
    }
    let dark = ctx.theme.dark;
    let (paper_c, ink) = paper(dark);
    let bar_rect = player::rect(area);
    let width = (area.width() - 32.0).clamp(240.0, 560.0);
    let margin = 20.0;
    let mut back = false;
    let mut taps: Option<(usize, usize)> = None;
    let current = (st.block, st.word);
    let playing_now = st.playing;
    let started = st.started;
    let scroll_id = "read aloud scroll";

    // The page follows the reading: when a paragraph starts out of sight.
    if st.block != st.last_block {
        st.last_block = st.block;
        if let Some(y) = st.block_y.get(st.block).copied() {
            st.follow_to = (y - 96.0).max(0.0);
            st.follow = Some(Spring::new(f32::NAN));
        }
    }
    if ctx.input.pressed && ctx.input.pointer.is_some_and(|p| area.contains(p) && p.y < bar_rect.min.y) {
        st.follow = None;
    }

    let mut block_y = st.block_y.clone();
    let pad_rect = Rect { min: area.min + vec2(16.0, 0.0), max: vec2(area.max.x - 16.0, area.max.y) };
    let blocks = &st.blocks;
    let (title, pages) = (st.title.clone(), st.pages);
    let mut follow = st.follow.take();
    let follow_to = st.follow_to;
    let top = header::scroll_top(ctx, area);
    region(ctx, "read aloud page", Rect { min: vec2(pad_rect.min.x, top), max: pad_rect.max }, |ui| {
        let page_off = scroll_offset(ui, scroll_id).y;
        let off = scroll_offset(ui, scroll_id);
        // Follow: the page eases to where the paragraph is.
        if let Some(sp) = &mut follow {
            if sp.value.is_nan() {
                *sp = Spring::new(off.y);
            }
            let moving = sp.step(follow_to, ui.ctx.tuning(rust_glass::motion::fluid::follow()), ui.ctx.dt);
            set_scroll_offset(ui, scroll_id, vec2(0.0, sp.value));
            if moving {
                ui.ctx.request_repaint();
            } else {
                follow = None;
            }
        }
        ScrollArea::new()
            .id(scroll_id)
            .fade(header::FADE, 40.0)
            .hide_bars()
            .insets(header::FADE, bar_rect.height() + 28.0)
            .content_width(width)
            .show(ui, |ui| {
                ui.spacing = 6.0;
                header::large_title(ui, crate::i18n::tr("common_tool_read_aloud"), Face::FrauncesTools);
                // The document's name.
                let l = ui.layout_text(&title, &TextStyle::new(13.0).weight(Weight::Medium));
                let c = crate::kit::editor::ink(ui.ctx);
                let r = ui.allocate(vec2(ui.available_width(), l.size.y + 8.0));
                ui.painter().text(r.min, &l, c.fade(0.7));
                ui.space(6.0);
                // The paper.
                let off_now = scroll_offset(ui, scroll_id);
                let mut y = 0.0;
                let inner = width - margin * 2.0;
                let style = Face::Jakarta(400).at(16.0).wrap(inner);
                let mut layouts = Vec::with_capacity(blocks.len());
                for b in blocks.iter() {
                    let l = ui.layout_text(&b.text, &style);
                    layouts.push(l);
                }
                let total: f32 = layouts.iter().map(|l| l.size.y + 14.0).sum::<f32>() + margin * 2.0 - 14.0;
                let card = ui.allocate(vec2(width, total.max(120.0)));
                {
                    let mut p = ui.painter();
                    p.shadow(card.translate(vec2(0.0, 3.0)), 10.0, 14.0, Color::black(0.16));
                    p.fill(card, 10.0, paper_c);
                }
                for (i, (b, l)) in blocks.iter().zip(&layouts).enumerate() {
                    let at = card.min + vec2(margin, margin + y);
                    let rect = Rect::from_min_size(at, l.size);
                    block_y[i] = rect.min.y + off_now.y;
                    let now = current.0 == i && (playing_now || started);
                    if now {
                        let (pale, strong) = if dark {
                            (Color::rgb(1.0, 0.85, 0.2).fade(0.16), Color::rgb(1.0, 0.85, 0.2).fade(0.5))
                        } else {
                            (Color::rgb(1.0, 1.0, 0.733), Color::rgb(0.973, 0.851, 0.016))
                        };
                        ui.painter().fill(rect.expand(3.0), 3.0, pale);
                        if let Some(&(a, z)) = b.words.get(current.1) {
                            let (x0, top, h) = l.caret(a);
                            let (x1, _, _) = l.caret(z);
                            let w = if x1 > x0 { x1 - x0 } else { (z - a) as f32 * 8.0 };
                            let wr =
                                Rect::from_min_size(at + vec2(x0 - 1.5, top - 1.0), vec2(w + 3.0, h + 2.0));
                            ui.painter().fill(wr, 3.0, strong);
                        }
                    }
                    ui.painter().text(at, l, ink);
                    // A tap on a word moves the reading there.
                    let hit = ui.interact(
                        ui.make_id(("read block", i)),
                        rect.expand2(vec2(0.0, 4.0)),
                        Sense::Click,
                    );
                    if hit.clicked
                        && let Some(p) = hit.pointer
                    {
                        let idx = l.hit(p - at);
                        let w = b
                            .words
                            .iter()
                            .position(|&(a, z)| idx < z && idx >= a)
                            .or_else(|| b.words.iter().rposition(|&(a, _)| a <= idx))
                            .unwrap_or(0);
                        taps = Some((i, w));
                    }
                    y += l.size.y + 14.0;
                }
                // The page numbers under the paper.
                ui.space(8.0);
                let l = ui.layout_text(&format!("{pages} pages"), &TextStyle::new(12.0));
                let r = ui.allocate(vec2(ui.available_width(), l.size.y + 4.0));
                let note_ink = crate::kit::editor::ink(ui.ctx).fade(0.5);
                ui.painter().text(r.min, &l, note_ink);
            });
        back = header::bar(ui, area, "read aloud", crate::i18n::tr("common_tool_read_aloud"), Face::FrauncesTools, page_off);
    });
    st.block_y = block_y;
    st.follow = follow.or(st.follow.take());

    // The notification: its title, its buttons, and the screen stays on.
    let problem = cfg!(target_os = "android") && st.started && !st.live && !st.speech.available();
    crate::host::keep_screen_on(true);
    if st.started && st.title_sent != st.doc {
        st.title_sent = st.doc;
        crate::host::read_aloud_title(&st.title);
    }
    let mut media = (false, false, false, false, false);
    for m in crate::host::take_media() {
        use crate::host::Media::*;
        match m {
            Play => media.0 = true,
            Pause => media.1 = true,
            Back => media.2 = true,
            Forward => media.3 = true,
            Stop => media.4 = true,
        }
    }
    if media.0 && !st.playing {
        st.play();
    }
    if media.1 {
        st.playing = false;
    }
    if media.2 {
        st.skip(false);
        st.resync = true;
    }
    if media.3 {
        st.skip(true);
        st.resync = true;
    }
    if media.4 {
        st.stop();
        st.shown_progress = Spring::new(0.0);
        crate::host::read_aloud_end();
        st.title_sent = None;
    }

    // The bar.
    let caption = format!("Read aloud  \u{b7}  Page {} of {}", st.page() + 1, st.pages);
    let out = Bar {
        title: &st.title,
        caption: &caption,
        playing: st.playing,
        finished: st.finished,
        speed: st.speed,
        progress: st.shown_progress.value,
        phase: st.phase,
        problem: problem.then_some(crate::i18n::tr("read_aloud_no_voice")),
    }
    .show(ctx, area);

    if let Some((b, w)) = taps {
        st.block = b;
        st.word = w;
        st.word_t = 0.0;
        st.finished = false;
        st.started = true;
        st.last_block = b;
        st.resync = true;
        ctx.haptic(Feel::Tick);
    }
    if out.toggle {
        if st.playing {
            st.playing = false;
        } else {
            st.play();
            ctx.haptic(Feel::Tick);
        }
    }
    if out.back {
        st.skip(false);
        st.resync = true;
    }
    if out.forward {
        st.skip(true);
        st.resync = true;
    }
    if let Some(i) = out.speed {
        st.speed = i;
        data.viewer_prefs.aloud_speed = Some(i);
        st.resync = true;
        ctx.haptic(Feel::Tick);
    }
    if out.stop {
        crate::host::read_aloud_end();
        st.title_sent = None;
        st.stop();
        st.shown_progress = Spring::new(0.0);
        ctx.haptic(Feel::Fall);
    }
    st.remember(data);
    if back {
        crate::host::read_aloud_end();
        st.stop();
        nav.back();
    }
    let _ = SKY;
}

#[cfg(test)]
impl State {
    pub(crate) fn is_playing(&self) -> bool {
        self.playing
    }
    pub(crate) fn position(&self) -> (usize, usize) {
        (self.block, self.word)
    }
    pub(crate) fn is_finished(&self) -> bool {
        self.finished
    }
    pub(crate) fn has_started(&self) -> bool {
        self.started
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reader() -> State {
        let mut data = Data::new();
        let mut st = State::default();
        st.load(&mut data, DocId(3));
        st
    }

    #[test]
    fn words_are_byte_ranges() {
        let w = words_of("one  two\nthree");
        assert_eq!(w, vec![(0, 3), (5, 8), (9, 14)]);
        assert!(words_of("  ").is_empty());
    }

    #[test]
    fn reading_moves_through_words_and_paragraphs_and_finishes() {
        let mut st = reader();
        st.play();
        let total_seconds = st.total_words() as f32 / WORDS_PER_SECOND + st.blocks.len() as f32;
        let mut t = 0.0;
        let mut last = 0.0;
        while st.playing && t < total_seconds + 30.0 {
            st.advance(1.0 / 60.0);
            t += 1.0 / 60.0;
            assert!(st.progress() + 0.01 >= last, "progress only goes on");
            last = st.progress();
        }
        assert!(st.finished && !st.playing);
        assert_eq!(st.progress(), 1.0);
    }

    #[test]
    fn a_faster_speed_reads_faster() {
        let mut slow = reader();
        let mut fast = reader();
        slow.speed = 0;
        fast.speed = 6;
        slow.play();
        fast.play();
        for _ in 0..600 {
            slow.advance(1.0 / 60.0);
            fast.advance(1.0 / 60.0);
        }
        assert!(fast.progress() > slow.progress() * 2.0);
    }

    #[test]
    fn skipping_is_fifteen_seconds_of_words_and_never_goes_before_the_start() {
        let mut st = reader();
        st.skip(true);
        let moved = st.words_before(st.block) + st.word;
        assert_eq!(moved, SKIP_WORDS.round() as usize, "32 words at 1.0x");
        st.skip(false);
        assert_eq!((st.block, st.word), (0, 0));
        st.skip(false);
        assert_eq!((st.block, st.word), (0, 0));
        // Past the end: finished.
        for _ in 0..100 {
            st.skip(true);
        }
        assert!(st.finished && !st.playing);
    }

    #[test]
    fn stop_rewinds_and_play_after_the_end_starts_over() {
        let mut st = reader();
        st.play();
        st.advance(10.0);
        assert!(st.progress() > 0.0);
        st.stop();
        assert_eq!(st.progress(), 0.0);
        st.finished = true;
        st.play();
        assert!(st.playing && !st.finished);
    }
}
