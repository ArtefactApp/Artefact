//! Playing a voice comment (Kotlin `VoiceCommentPlayer`): under the comment in
//! the panel, a round play button, a line to tap to seek, and "0:03 / 0:12".
//! The recording is taken out of the PDF by the engine into a WAV in the
//! temporary folder (`annotation_sound`), then played by [`Player`].

use std::path::PathBuf;

use rust_glass::prelude::*;
use serde_json::json;

use super::bar;
use super::glyph::Mark;
use super::model::*;
use super::service::{Answer, Job, Purpose};
use super::Annotator;
use crate::voice::Player;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Load {
    Loading,
    Ready,
    Failed,
}

/// The player of the comment the panel shows.
pub(super) struct VoicePlayer {
    for_id: Option<AnnotId>,
    load: Load,
    player: Player,
    path: PathBuf,
    /// The job to send, once.
    ask: Option<Job>,
}

impl Default for VoicePlayer {
    fn default() -> Self {
        Self {
            for_id: None,
            load: Load::Loading,
            player: Player::new(),
            path: std::env::temp_dir().join("artefact-voice-comment.wav"),
            ask: None,
        }
    }
}

/// "0:05" for 5000 ms.
pub(super) fn clock(ms: u32) -> String {
    let s = ms / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

/// Where in the track a tap at `x` of a line from `x0` to `x1` lands, 0 to 1.
pub(super) fn seek_fraction(x: f32, x0: f32, x1: f32) -> f32 {
    if x1 <= x0 { 0.0 } else { ((x - x0) / (x1 - x0)).clamp(0.0, 1.0) }
}

impl VoicePlayer {
    /// Stops and forgets the comment (the panel closed or moved on).
    pub fn release(&mut self) {
        self.player.close();
        self.for_id = None;
    }

    pub fn is_open_for(&self, id: AnnotId) -> bool {
        self.for_id == Some(id)
    }

    /// The job that takes the recording out of the document, if one is due.
    pub fn take_job(&mut self) -> Option<Job> {
        self.ask.take()
    }

    /// The row under a voice comment. Starts loading it the first time.
    pub fn row(&mut self, ui: &mut Ui, a: &Annot) {
        let width = ui.available_width();
        let rect = ui.allocate(vec2(width, 52.0));
        if self.for_id != Some(a.id) {
            self.player.close();
            self.for_id = Some(a.id);
            self.load = Load::Loading;
            let args = json!({
                "page": a.id.page,
                "index": a.id.index,
                "path": self.path.to_string_lossy(),
            });
            self.ask = Some(Job { tool: "annotation_sound", args, purpose: Purpose::Sound });
        }
        let ink = ui.surface.text_color();
        let sec = ui.surface.secondary_color();
        let accent = ui.ctx.theme.accent;
        let left = rect.min.x + 56.0;
        if self.load == Load::Failed {
            let t = ui.layout_text("This voice comment can't be played.", &TextStyle::new(14.0));
            ui.painter().text(vec2(left, rect.center().y - t.size.y * 0.5), &t, sec);
            return;
        }
        let ready = self.load == Load::Ready;
        let playing = ready && self.player.is_playing();
        let btn = Rect::from_center_size(vec2(left + 20.0, rect.center().y), Vec2::splat(40.0));
        let res = ui.interact(ui.make_id(("voice play", a.id.page, a.id.index)), btn, Sense::Click);
        if res.clicked && ready {
            if playing {
                self.player.pause();
            } else {
                self.player.play();
            }
            ui.ctx.haptic(Feel::Tap);
        }
        if let Some(n) = ui.access(res.id, rust_glass::accessibility::Role::Button, btn) {
            n.label(if playing { "Pause" } else { "Play audio" });
        }
        let k = rust_glass::widgets::press::flat_press(ui.ctx, &res);
        ui.painter().fill(btn.scale_from_center(k, k), Corner::Capsule, accent.fade(if ready { 1.0 } else { 0.4 }));
        bar::face_draw(
            ui,
            btn.center(),
            20.0 * k,
            bar::Face::Mark(if playing { Mark::Pause } else { Mark::Play }),
            Color::WHITE,
        );

        let dur = self.player.duration_ms();
        let pos = if ready { self.player.position_ms().min(dur) } else { 0 };
        let label = format!("{} / {}", clock(pos), clock(dur));
        let t = ui.layout_text(&label, &TextStyle::new(13.0));
        let line = Rect {
            min: vec2(btn.max.x + 12.0, rect.center().y - 12.0),
            max: vec2((rect.max.x - 16.0 - t.size.x - 12.0).max(btn.max.x + 40.0), rect.center().y + 12.0),
        };
        let seek = ui.interact(ui.make_id(("voice seek", a.id.page, a.id.index)), line, Sense::Click);
        if seek.clicked && ready && dur > 0 {
            let x = seek.pointer.unwrap_or(line.center()).x;
            let f = seek_fraction(x, line.min.x, line.max.x);
            self.player.seek_ms((f * dur as f32) as u32);
        }
        let progress = if dur > 0 { pos as f32 / dur as f32 } else { 0.0 };
        let mid = line.center().y;
        let track = Rect::from_min_size(vec2(line.min.x, mid - 2.0), vec2(line.width(), 4.0));
        let done = Rect::from_min_size(track.min, vec2(track.width() * progress, 4.0));
        {
            let mut p = ui.painter();
            p.fill(track, Corner::Capsule, ink.fade(0.14));
            if done.width() > 0.5 {
                p.fill(done, Corner::Capsule, accent);
            }
            p.text(vec2(rect.max.x - 16.0 - t.size.x, mid - t.size.y * 0.5), &t, sec);
        }
        if playing {
            ui.ctx.request_repaint();
        }
    }

    /// The recording is on disk (or could not be).
    pub fn loaded(&mut self, ok: bool) {
        if ok && self.player.open(&self.path).is_ok() {
            self.load = Load::Ready;
        } else {
            self.load = Load::Failed;
        }
    }
}

impl Annotator {
    /// What the engine answered about a recording.
    pub(super) fn sound_answer(&mut self, _ctx: &mut Context, a: &Answer) {
        if a.purpose == Purpose::Sound {
            self.sound.loaded(a.result.is_ok());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clocks() {
        assert_eq!(clock(0), "0:00");
        assert_eq!(clock(5_400), "0:05");
        assert_eq!(clock(72_000), "1:12");
    }

    #[test]
    fn a_tap_seeks_inside_the_line() {
        assert_eq!(seek_fraction(50.0, 0.0, 100.0), 0.5);
        assert_eq!(seek_fraction(-5.0, 0.0, 100.0), 0.0);
        assert_eq!(seek_fraction(500.0, 0.0, 100.0), 1.0);
        assert_eq!(seek_fraction(3.0, 5.0, 5.0), 0.0);
    }
}
