//! Text to speech with word events.
//!
//! Desktop: the `tts` crate. It reports when an utterance begins and ends but
//! not the words, so the word events are estimated from the rate and
//! corrected by the real begin and end (the clock restarts at the begin, the
//! last word waits for the end, and the end finishes the utterance whatever
//! the estimate said).
//!
//! # Android hooks (for the host agent; `cfg(target_os = "android")` below is a stub)
//!
//! Implement with `android.speech.tts.TextToSpeech` through the Java bridge:
//!
//! - `ttsAvailable() -> bool`: the engine initialised (`OnInitListener` SUCCESS).
//! - `ttsVoices() -> [(id, name, lang_tag)]`: `getVoices()`.
//! - `ttsSpeak(text: String, rate: f32, lang: String, utteranceId: String)`:
//!   `setLanguage(Locale.forLanguageTag(lang))`, `setSpeechRate(rate)`,
//!   `speak(text, QUEUE_FLUSH, null, utteranceId)`.
//! - `ttsStop()`: `stop()`. Pause and resume are done here by stop and
//!   re-speak from the current word, so no `pause` call is needed.
//! - Events back to Rust, one call each, from `UtteranceProgressListener`:
//!   `onStart(utteranceId)` -> [`SpeechEvent::Started`],
//!   `onRangeStart(utteranceId, start, end, frame)` -> [`SpeechEvent::Word`]
//!   (`start`/`end` are UTF-16 offsets into the spoken text: convert to byte
//!   ranges, API 26+; below that estimation takes over),
//!   `onDone(utteranceId)` -> [`SpeechEvent::Finished`], `onError` -> [`SpeechEvent::Failed`].
//!   The host feeds them with [`Speech::push_host_event`].

use std::collections::VecDeque;

/// A voice the engine offers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VoiceInfo {
    pub id: String,
    pub name: String,
    /// A language tag such as `en-US`.
    pub lang: String,
}

/// What speech reports, polled each frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpeechEvent {
    /// The first sound.
    Started,
    /// The word being said, as a byte range of the text given to `speak`.
    Word { start: usize, end: usize },
    /// The text was said to its end.
    Finished,
    /// The engine failed; the screen should fall back.
    Failed,
}

/// The words of `text` as byte ranges.
pub fn words(text: &str) -> Vec<(usize, usize)> {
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

/// Estimates when each word starts, from its length and the punctuation after it.
#[derive(Clone, Debug, Default)]
pub struct Estimator {
    /// (start, end, seconds at which it starts)
    marks: Vec<(usize, usize, f32)>,
    total: f32,
    emitted: usize,
    clock: f32,
}

/// Characters a second at 1.0x (about 175 words a minute).
const CHARS_PER_SECOND: f32 = 15.0;

impl Estimator {
    /// Words of `text[from..]`, at `rate` (1.0 is normal).
    pub fn new(text: &str, from: usize, rate: f32) -> Self {
        let per = CHARS_PER_SECOND * rate.clamp(0.25, 4.0);
        let mut marks = Vec::new();
        let mut t = 0.0;
        for (s, e) in words(text) {
            if s < from {
                continue;
            }
            marks.push((s, e, t));
            let tail = match text[..e].chars().last() {
                Some('.' | '!' | '?') => 6.0,
                Some(',' | ';' | ':') => 3.0,
                _ => 0.0,
            };
            t += (text[s..e].chars().count() as f32 + 1.5 + tail) / per;
        }
        Self { marks, total: t, emitted: 0, clock: 0.0 }
    }

    pub fn restart_clock(&mut self) {
        self.clock = 0.0;
    }

    /// Moves the clock on and returns the words now begun.
    pub fn advance(&mut self, dt: f32) -> Vec<(usize, usize)> {
        self.clock += dt;
        let mut out = Vec::new();
        while let Some(&(s, e, at)) = self.marks.get(self.emitted) {
            if at > self.clock {
                break;
            }
            out.push((s, e));
            self.emitted += 1;
        }
        out
    }

    /// The estimate has said every word and run out its time.
    pub fn done(&self) -> bool {
        self.emitted >= self.marks.len() && self.clock >= self.total
    }

    /// Where the speech is: the start of the word last said, or `from`.
    pub fn cursor(&self) -> Option<usize> {
        self.emitted.checked_sub(1).and_then(|i| self.marks.get(i)).map(|m| m.0)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mode {
    Idle,
    Speaking,
    Paused,
}

#[cfg(not(target_os = "android"))]
mod desktop {
    use std::sync::{Arc, Mutex};

    use super::VoiceInfo;

    #[derive(Default)]
    pub struct Flags {
        pub began: bool,
        pub ended: bool,
        pub id: Option<tts::UtteranceId>,
    }

    pub struct Backend {
        tts: tts::Tts,
        pub flags: Arc<Mutex<Flags>>,
        pub callbacks: bool,
    }

    impl Backend {
        pub fn open() -> Option<Self> {
            let tts = tts::Tts::default().ok()?;
            let flags = Arc::new(Mutex::new(Flags::default()));
            let features = tts.supported_features();
            let mut callbacks = false;
            if features.utterance_callbacks {
                let (a, b, c) = (flags.clone(), flags.clone(), flags.clone());
                let ok = tts
                    .on_utterance_begin(Some(Box::new(move |_| a.lock().unwrap().began = true)))
                    .is_ok()
                    && tts.on_utterance_end(Some(Box::new(move |_| b.lock().unwrap().ended = true))).is_ok()
                    && tts.on_utterance_stop(Some(Box::new(move |_| c.lock().unwrap().ended = true))).is_ok();
                callbacks = ok;
            }
            Some(Self { tts, flags, callbacks })
        }

        pub fn voices(&self) -> Vec<VoiceInfo> {
            self.tts
                .voices()
                .unwrap_or_default()
                .into_iter()
                .map(|v| VoiceInfo { id: v.id(), name: v.name(), lang: v.language().to_string() })
                .collect()
        }

        pub fn speak(&mut self, text: &str, rate: f32, lang: &str) -> bool {
            if !lang.is_empty()
                && let Ok(vs) = self.tts.voices()
                && let Some(v) = vs.iter().find(|v| v.language().to_string().starts_with(lang))
            {
                let _ = self.tts.set_voice(v);
            }
            if self.tts.supported_features().rate {
                let (min, normal, max) = (self.tts.min_rate(), self.tts.normal_rate(), self.tts.max_rate());
                let r = rate.clamp(0.5, 2.0);
                let v = if r < 1.0 {
                    min + (normal - min) * (r - 0.5) / 0.5
                } else {
                    normal + (max - normal) * (r - 1.0)
                };
                let _ = self.tts.set_rate(v);
            }
            {
                let mut f = self.flags.lock().unwrap();
                f.began = false;
                f.ended = false;
            }
            match self.tts.speak(text, true) {
                Ok(id) => {
                    self.flags.lock().unwrap().id = id;
                    true
                }
                Err(_) => false,
            }
        }

        pub fn stop(&mut self) {
            let _ = self.tts.stop();
            // A stop's own end event must not finish the next utterance.
            let mut f = self.flags.lock().unwrap();
            f.ended = false;
            f.began = false;
        }
    }
}

/// Text to speech. Poll [`Speech::poll`] once a frame.
pub struct Speech {
    #[cfg(not(target_os = "android"))]
    backend: Option<desktop::Backend>,
    #[cfg(not(target_os = "android"))]
    tried: bool,
    host: VecDeque<SpeechEvent>,
    /// The utterance the host's events must be about.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    utt: u64,
    text: String,
    rate: f32,
    lang: String,
    mode: Mode,
    est: Estimator,
    /// Byte offset the current utterance began at.
    from: usize,
    started: bool,
    /// Where a pause stopped.
    resume_at: usize,
    pending: VecDeque<SpeechEvent>,
}

impl Default for Speech {
    fn default() -> Self {
        Self::new()
    }
}

impl Speech {
    /// Opens nothing yet: the engine starts on the first call that needs it.
    pub fn new() -> Self {
        Self {
            #[cfg(not(target_os = "android"))]
            backend: None,
            #[cfg(not(target_os = "android"))]
            tried: false,
            host: VecDeque::new(),
            utt: 0,
            text: String::new(),
            rate: 1.0,
            lang: String::new(),
            mode: Mode::Idle,
            est: Estimator::default(),
            from: 0,
            started: false,
            resume_at: 0,
            pending: VecDeque::new(),
        }
    }

    #[cfg(not(target_os = "android"))]
    fn open(&mut self) -> bool {
        if !self.tried {
            self.tried = true;
            if super::enabled() {
                self.backend = desktop::Backend::open();
            }
        }
        self.backend.is_some()
    }

    #[cfg(target_os = "android")]
    fn open(&mut self) -> bool {
        // Optimistic while the engine starts: the activity holds the first
        // text until it is ready.
        super::enabled() && super::bridge::tts_open()
    }

    /// Whether there is a voice to speak with.
    pub fn available(&mut self) -> bool {
        self.open()
    }

    /// The voices on offer (empty when there are none).
    pub fn voices(&mut self) -> Vec<VoiceInfo> {
        #[cfg(not(target_os = "android"))]
        if self.open() {
            return self.backend.as_ref().map(|b| b.voices()).unwrap_or_default();
        }
        #[cfg(target_os = "android")]
        if self.open() {
            return super::bridge::tts_voices();
        }
        Vec::new()
    }

    /// Says `text` from its start. `rate` is 0.5 to 2.0 (1.0 normal), `lang` a
    /// tag like "en" or empty for the default. False when nothing can speak.
    pub fn speak(&mut self, text: &str, rate: f32, lang: &str) -> bool {
        self.text = text.to_string();
        self.rate = rate;
        self.lang = lang.to_string();
        self.begin(0)
    }

    fn begin(&mut self, from: usize) -> bool {
        if !self.open() {
            return false;
        }
        self.from = from;
        self.resume_at = from;
        self.started = false;
        self.est = Estimator::new(&self.text, from, self.rate);
        #[cfg(not(target_os = "android"))]
        {
            let (t, r, l) = (self.text[from..].to_string(), self.rate, self.lang.clone());
            if !self.backend.as_mut().is_some_and(|b| b.speak(&t, r, &l)) {
                self.mode = Mode::Idle;
                return false;
            }
        }
        #[cfg(target_os = "android")]
        {
            static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
            self.utt = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            super::bridge::take_speech();
            self.host.clear();
            super::bridge::ask(
                "tts-speak",
                &[
                    ("id", &self.utt.to_string()),
                    ("rate", &self.rate.to_string()),
                    ("lang", &self.lang),
                    ("text", &self.text[from..]),
                ],
            );
        }
        self.mode = Mode::Speaking;
        true
    }

    /// Changes the speed; it applies from the next `speak` or `resume`.
    pub fn set_rate(&mut self, rate: f32) {
        self.rate = rate;
    }

    pub fn pause(&mut self) {
        if self.mode != Mode::Speaking {
            return;
        }
        #[cfg(not(target_os = "android"))]
        {
            self.resume_at = self.est.cursor().unwrap_or(self.from);
        }
        self.halt();
        self.mode = Mode::Paused;
    }

    /// Carries on from the word where `pause` stopped.
    pub fn resume(&mut self) {
        if self.mode == Mode::Paused {
            let at = self.resume_at;
            self.begin(at);
        }
    }

    pub fn stop(&mut self) {
        self.halt();
        self.mode = Mode::Idle;
        self.pending.clear();
    }

    fn halt(&mut self) {
        #[cfg(not(target_os = "android"))]
        if let Some(b) = self.backend.as_mut() {
            b.stop();
        }
        #[cfg(target_os = "android")]
        if super::bridge::tts_ready() || self.mode == Mode::Speaking {
            super::bridge::ask("tts-stop", &[]);
        }
    }

    pub fn is_speaking(&self) -> bool {
        self.mode == Mode::Speaking
    }

    pub fn is_paused(&self) -> bool {
        self.mode == Mode::Paused
    }

    /// The host (Android) reports what the engine did.
    pub fn push_host_event(&mut self, e: SpeechEvent) {
        self.host.push_back(e);
    }

    /// The events since the last call. Words are byte ranges of the text given
    /// to `speak`.
    pub fn poll(&mut self, dt: f32) -> Vec<SpeechEvent> {
        let mut out: Vec<SpeechEvent> = self.pending.drain(..).collect();
        #[cfg(target_os = "android")]
        for (id, said) in super::bridge::take_speech() {
            use super::bridge::{Said, byte_of};
            if id != self.utt || self.mode != Mode::Speaking {
                continue;
            }
            let spoken = &self.text[self.from..];
            self.host.push_back(match said {
                Said::Started => SpeechEvent::Started,
                Said::Range(s, e) => SpeechEvent::Word {
                    start: self.from + byte_of(spoken, s),
                    end: self.from + byte_of(spoken, e),
                },
                Said::Done => SpeechEvent::Finished,
                Said::Error => SpeechEvent::Failed,
            });
            if let Some(SpeechEvent::Word { start, .. }) = self.host.back() {
                self.resume_at = *start;
            }
        }
        if self.mode != Mode::Speaking {
            return out;
        }
        let host: Vec<_> = self.host.drain(..).collect();
        let hosted = !host.is_empty();
        for e in host {
            match e {
                SpeechEvent::Finished | SpeechEvent::Failed => self.mode = Mode::Idle,
                _ => {}
            }
            out.push(e);
        }
        // On Android only the engine's own words count: no estimate.
        if hosted || cfg!(target_os = "android") {
            return out;
        }
        #[allow(unused_mut)]
        let (mut began, mut ended, mut callbacks) = (false, false, false);
        #[cfg(not(target_os = "android"))]
        if let Some(b) = &self.backend {
            let f = b.flags.lock().unwrap();
            (began, ended, callbacks) = (f.began, f.ended, b.callbacks);
        }
        if began && !self.started {
            self.est.restart_clock();
        }
        if (began || !callbacks) && !self.started {
            self.started = true;
            out.push(SpeechEvent::Started);
        }
        if self.started {
            for (s, e) in self.est.advance(dt) {
                out.push(SpeechEvent::Word { start: s, end: e });
            }
        }
        // With callbacks the real end finishes; without, the estimate does.
        if (callbacks && ended && self.started) || (!callbacks && self.est.done()) {
            self.mode = Mode::Idle;
            out.push(SpeechEvent::Finished);
        }
        out
    }
}

impl Drop for Speech {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_byte_ranges() {
        assert_eq!(words("ab  cd e"), vec![(0, 2), (4, 6), (7, 8)]);
    }

    #[test]
    fn the_estimate_walks_the_words_and_ends() {
        let mut e = Estimator::new("One two three. Four five", 0, 1.0);
        let mut seen = Vec::new();
        for _ in 0..400 {
            seen.extend(e.advance(0.05));
        }
        assert_eq!(seen.len(), 5);
        assert!(e.done());
        // Faster is shorter.
        let slow = Estimator::new("One two three", 0, 0.5).total;
        let fast = Estimator::new("One two three", 0, 2.0).total;
        assert!(fast < slow);
    }

    #[test]
    fn resuming_starts_at_a_word() {
        let e = Estimator::new("aa bb cc", 3, 1.0);
        assert_eq!(e.marks.first().map(|m| m.0), Some(3));
    }

    #[test]
    fn with_no_device_speech_says_so() {
        let mut s = Speech::new();
        assert!(!s.speak("hello", 1.0, ""));
        assert!(!s.available());
        assert!(s.poll(0.1).is_empty());
    }
}
