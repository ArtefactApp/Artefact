//! The voice layer: speech, the microphone and playback behind a small
//! platform-neutral API the screens use. Every piece can say it is not there
//! (no device, no voice), and the screens then keep their mock.
//!
//! - [`Speech`]: speak text with word events, pause, resume, stop, voices.
//! - [`Recorder`]: the microphone to a 16 kHz mono 16-bit WAV, with a live level.
//! - [`Player`]: play, pause, seek a WAV.
//!
//! Desktop: `tts` (SAPI/WinRT, AVSpeech, speech-dispatcher) and `cpal`.
//! Android: stubs that report "not available" until the Java bridge hooks
//! listed at the top of `speech.rs`, `recorder.rs` and `player.rs` exist.
//!
//! Nothing here touches a device while testing or when `ARTEFACT_NO_AUDIO`
//! is set, or after [`disable`] (captures call it).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

pub mod player;
pub mod recorder;
pub mod speech;
pub mod wav;

pub use player::Player;
pub use recorder::{Recorded, Recorder};
pub use speech::{Speech, SpeechEvent, VoiceInfo};

static DISABLED: AtomicBool = AtomicBool::new(false);

/// Turns every device off (headless captures).
pub fn disable() {
    DISABLED.store(true, Ordering::Relaxed);
}

/// Whether devices may be opened.
pub fn enabled() -> bool {
    !cfg!(test) && !DISABLED.load(Ordering::Relaxed) && std::env::var_os("ARTEFACT_NO_AUDIO").is_none()
}

/// Where recordings go: `<data dir>/Artefact/voice`. On Android the host sets
/// it once with [`set_dir`] (the app's `files/voice`).
pub fn dir() -> PathBuf {
    if let Some(d) = DIR.get() {
        return d.clone();
    }
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from);
    let data = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_DATA_HOME").map(PathBuf::from))
        .or_else(|| home.map(|h| h.join(".local").join("share")))
        .unwrap_or_else(std::env::temp_dir);
    data.join("Artefact").join("voice")
}

static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// Sets the recordings folder (Android: `filesDir/voice`).
pub fn set_dir(dir: PathBuf) {
    let _ = DIR.set(dir);
}

/// A fresh file name for a recording, `voice-<millis>.wav`.
pub fn new_path() -> PathBuf {
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    dir().join(format!("voice-{ms}.wav"))
}

/// Where the recording of the desk's voice note `id` is kept.
pub fn note_path(id: u32) -> PathBuf {
    dir().join(format!("note-{id}.wav"))
}
