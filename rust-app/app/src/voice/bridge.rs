//! What the voice pieces share with the Android host (`VoiceBridge.java`).
//!
//! Rust to Java: a queue of host-command addresses (see [`crate::host`]) that
//! the app hands to the library every frame ([`drain`]). Java to Rust: the
//! JNI calls in `android/src/lib.rs` fill the slots below from other threads;
//! [`super::Speech`], [`super::Recorder`] and [`super::Player`] read them on
//! the UI thread. Nothing here is used on a desktop except the tests.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use rust_glass::context::Waker;

use super::speech::VoiceInfo;

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

static OUT: Mutex<Vec<String>> = Mutex::new(Vec::new());
static WAKER: Mutex<Option<Waker>> = Mutex::new(None);

fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Queues one command for the activity.
pub fn ask(what: &str, args: &[(&str, &str)]) {
    let mut url = format!("{}{what}", crate::host::PREFIX);
    for (i, (k, v)) in args.iter().enumerate() {
        url.push(if i == 0 { '?' } else { '&' });
        url.push_str(&format!("{k}={}", escape(v)));
    }
    lock(&OUT).push(url);
    wake();
}

/// The commands queued since the last call.
pub fn drain() -> Vec<String> {
    std::mem::take(&mut *lock(&OUT))
}

/// Remembers the window's waker, so what Java reports draws a frame.
pub fn remember_waker(w: Option<Waker>) {
    if w.is_some() {
        *lock(&WAKER) = w;
    }
}

fn wake() {
    if let Some(w) = lock(&WAKER).as_ref() {
        w.wake();
    }
}

// ----- speech -----

/// The engine: 0 not asked yet, 1 starting, 2 ready, 3 failed.
static TTS: AtomicU64 = AtomicU64::new(0);
static DEFAULT_TAG: Mutex<String> = Mutex::new(String::new());
static VOICES: Mutex<Vec<VoiceInfo>> = Mutex::new(Vec::new());
/// What the engine reported, with the utterance it is about.
static SPEECH: Mutex<VecDeque<(u64, Said)>> = Mutex::new(VecDeque::new());

/// One report of `UtteranceProgressListener`; ranges are UTF-16 offsets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Said {
    Started,
    Range(usize, usize),
    Done,
    Error,
}

/// Asks for the engine once. False once it has failed.
pub fn tts_open() -> bool {
    if TTS.compare_exchange(0, 1, Ordering::Relaxed, Ordering::Relaxed).is_ok() {
        ask("tts-init", &[]);
    }
    TTS.load(Ordering::Relaxed) != 3
}

pub fn tts_ready() -> bool {
    TTS.load(Ordering::Relaxed) == 2
}

pub fn tts_voices() -> Vec<VoiceInfo> {
    lock(&VOICES).clone()
}

/// The speech engine's default language, independent of the display locale.
pub fn default_voice_tag() -> String {
    #[cfg(target_os = "android")]
    tts_open();
    lock(&DEFAULT_TAG).clone()
}

/// From Java: the engine is up (`true`) or is not there, with its voices.
pub fn on_tts(ok: bool, voices: Vec<VoiceInfo>, default_tag: String) {
    *lock(&DEFAULT_TAG) = default_tag;
    *lock(&VOICES) = voices;
    TTS.store(if ok { 2 } else { 3 }, Ordering::Relaxed);
    wake();
}

/// From Java: something happened to utterance `id`.
pub fn on_speech(id: u64, said: Said) {
    lock(&SPEECH).push_back((id, said));
    wake();
}

pub fn take_speech() -> Vec<(u64, Said)> {
    lock(&SPEECH).drain(..).collect()
}

/// UTF-16 offset in `text` to a byte offset (clamped to the end).
pub fn byte_of(text: &str, utf16: usize) -> usize {
    let mut n = 0;
    for (i, c) in text.char_indices() {
        if n >= utf16 {
            return i;
        }
        n += c.len_utf16();
    }
    text.len()
}

// ----- the microphone -----

static SAMPLES: Mutex<Vec<i16>> = Mutex::new(Vec::new());
/// 0 nothing, 1 recording, below 0 it cannot: -1 the microphone failed,
/// -2 its permission was refused, -3 refused before (the app explains), -4
/// under 60 MB free.
static REC: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

pub fn rec_reset() {
    lock(&SAMPLES).clear();
    REC.store(0, Ordering::Relaxed);
}

/// From Java: 16 kHz mono samples.
pub fn on_samples(s: &[i16]) {
    lock(&SAMPLES).extend_from_slice(s);
    wake();
}

pub fn take_samples() -> Vec<i16> {
    std::mem::take(&mut *lock(&SAMPLES))
}

/// From Java: 1 recording, below 0 it cannot (see `REC`).
pub fn on_rec(status: i32) {
    REC.store(status.clamp(-4, 1), Ordering::Relaxed);
    wake();
}

pub fn rec_failed() -> bool {
    REC.load(Ordering::Relaxed) < 0
}

/// Why the microphone could not record: the last status from Java.
pub fn rec_status() -> i32 {
    REC.load(Ordering::Relaxed)
}

// ----- playback -----

#[derive(Clone, Copy, Default)]
struct Play {
    ms: u32,
    playing: bool,
    duration: u32,
    /// 0 waiting, 1 opened, -1 failed.
    opened: i32,
}

static PLAY: Mutex<Play> = Mutex::new(Play { ms: 0, playing: false, duration: 0, opened: 0 });
static PLAY_OPENED: std::sync::Condvar = std::sync::Condvar::new();

/// Opens `path` in the activity's player and waits a moment for its answer.
/// The duration in milliseconds, or None.
pub fn play_open(path: &str) -> Option<u32> {
    *lock(&PLAY) = Play::default();
    ask("play-open", &[("path", path)]);
    let mut p = lock(&PLAY);
    let end = std::time::Instant::now() + std::time::Duration::from_millis(1500);
    while p.opened == 0 {
        let left = end.saturating_duration_since(std::time::Instant::now());
        if left.is_zero() {
            break;
        }
        p = PLAY_OPENED.wait_timeout(p, left).unwrap_or_else(|e| e.into_inner()).0;
    }
    (p.opened == 1).then_some(p.duration)
}

/// From Java: the file opened (`duration` ms) or not (`duration` < 0).
pub fn on_play_open(duration: i32) {
    let mut p = lock(&PLAY);
    p.opened = if duration >= 0 { 1 } else { -1 };
    p.duration = duration.max(0) as u32;
    PLAY_OPENED.notify_all();
}

/// From Java: where the player is.
pub fn on_play_state(ms: i32, playing: bool) {
    let mut p = lock(&PLAY);
    p.ms = ms.max(0) as u32;
    p.playing = playing;
    drop(p);
    wake();
}

/// Position and whether it plays.
pub fn play_state() -> (u32, bool) {
    let p = lock(&PLAY);
    (p.ms, p.playing)
}

/// Moves the position at once (a seek is answered a moment later).
pub fn play_set(ms: u32, playing: bool) {
    let mut p = lock(&PLAY);
    p.ms = ms;
    p.playing = playing;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_offsets_become_byte_offsets() {
        let t = "a\u{e9}\u{1F600}b";
        assert_eq!(byte_of(t, 0), 0);
        assert_eq!(byte_of(t, 1), 1);
        assert_eq!(byte_of(t, 2), 3);
        assert_eq!(byte_of(t, 4), 7);
        assert_eq!(byte_of(t, 99), t.len());
    }
}
