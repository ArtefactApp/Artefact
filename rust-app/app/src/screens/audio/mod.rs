//! The audio screens: Read aloud (the player bar over the reading, the words
//! said by the phone's voice) and Voice notes (the recorder, the cards, the
//! voice comment sheet). The pieces they share, the waveform and the wavy
//! progress, are [`waveform`]; the player bar is [`player`].

pub mod player;
pub mod read_aloud;
pub mod thoughts;
pub mod voice_notes;
pub mod voice_sheet;
pub mod waveform;

#[cfg(test)]
mod tests;

use rust_glass::prelude::*;

use crate::mock::Data;
use crate::shell::Nav;

#[derive(Default)]
pub struct State {
    pub read_aloud: read_aloud::State,
    pub voice_notes: voice_notes::State,
}

/// The language tag Read aloud speaks in: Settings ▸ Read aloud language,
/// "" for the phone's own.
pub fn speech_lang(data: &Data) -> &'static str {
    static TAGS: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());
    let Some(tag) = data.prefs.speech_tag.as_deref() else { return "" };
    let mut tags = TAGS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(known) = tags.iter().find(|k| **k == tag) {
        return known;
    }
    // Leaked once per language ever chosen: the players hold the tag as &'static.
    let kept: &'static str = Box::leak(tag.to_string().into_boxed_str());
    tags.push(kept);
    kept
}

/// Read aloud's speed (an index of [`player::SPEEDS`]), the same in the
/// viewer and on the Read aloud screen, kept between sessions.
pub fn saved_speed(data: &Data) -> usize {
    data.viewer_prefs.aloud_speed.unwrap_or(2).min(player::SPEEDS.len() - 1)
}

/// What kind of audio a file holds, by its first bytes: the extension it
/// leaves the app with ("wav", "mp3", "m4a", "ogg", "flac"; "audio" unknown).
pub fn audio_kind(path: &std::path::Path) -> &'static str {
    use std::io::Read;
    let mut head = [0u8; 12];
    let n = std::fs::File::open(path).and_then(|mut f| f.read(&mut head)).unwrap_or(0);
    let h = &head[..n];
    if h.len() >= 12 && &h[..4] == b"RIFF" && &h[8..12] == b"WAVE" {
        "wav"
    } else if h.starts_with(b"ID3") || (h.len() >= 2 && h[0] == 0xFF && h[1] & 0xE0 == 0xE0) {
        "mp3"
    } else if h.len() >= 8 && &h[4..8] == b"ftyp" {
        "m4a"
    } else if h.starts_with(b"OggS") {
        "ogg"
    } else if h.starts_with(b"fLaC") {
        "flac"
    } else {
        "audio"
    }
}

/// How long the audio at `path` plays, in milliseconds: from a WAV's header,
/// else (on the phone) from its player. `None` when it can't be played here.
pub fn audio_duration(path: &std::path::Path) -> Option<u32> {
    if let Ok(w) = crate::voice::wav::read(path) {
        return Some(w.duration_ms());
    }
    if !crate::host::ANDROID {
        return None;
    }
    let mut p = crate::voice::Player::new();
    p.open(path).ok()?;
    let ms = p.duration_ms();
    p.close();
    Some(ms)
}

/// The name a voice note leaves the app with: its title and the extension of
/// what it holds. `encode` (Save to Downloads on a phone) asks for `.m4a`
/// for a WAV, which the phone encodes on the way (`AudioExport.java`).
pub fn voice_file_name(title: &str, path: &std::path::Path, encode: bool) -> String {
    let base: String = title.chars().map(|c| if "\\/:*?\"<>|".contains(c) || c.is_control() { ' ' } else { c }).collect();
    let base = if base.trim().is_empty() { "Voice note".to_string() } else { base.trim().to_string() };
    let ext = match audio_kind(path) {
        "wav" if encode => "m4a",
        other => other,
    };
    format!("{base}.{ext}")
}

/// The Read aloud screen (`ToolKind::ReadAloud`).
pub fn show_read_aloud(state: &mut State, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data) {
    read_aloud::show(&mut state.read_aloud, ctx, area, nav, data);
}

/// The Voice notes screen (`ToolKind::VoiceNotes`).
pub fn show_voice_notes(state: &mut State, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data) {
    voice_notes::show(&mut state.voice_notes, ctx, area, nav, data);
}
