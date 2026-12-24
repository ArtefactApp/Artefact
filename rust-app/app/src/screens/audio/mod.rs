//! The audio screens: Read aloud (the player bar over the reading, with the
//! words lit by a mock voice) and Voice notes (the recorder, the cards, the
//! voice comment sheet). Both are mock: no microphone, no speech. The pieces
//! they share, the waveform and the wavy progress, are [`waveform`]; the
//! player bar is [`player`].

pub mod player;
pub mod read_aloud;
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

/// The Read aloud screen (`ToolKind::ReadAloud`).
pub fn show_read_aloud(state: &mut State, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data) {
    read_aloud::show(&mut state.read_aloud, ctx, area, nav, data);
}

/// The Voice notes screen (`ToolKind::VoiceNotes`).
pub fn show_voice_notes(state: &mut State, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data) {
    voice_notes::show(&mut state.voice_notes, ctx, area, nav, data);
}
