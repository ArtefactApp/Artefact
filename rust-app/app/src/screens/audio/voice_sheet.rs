//! The voice comment sheet: it records as soon as it opens (the microphone,
//! or a mock with levels from a timer when there is none), stops on the red button, then lets you listen to the
//! recording on its waveform (tap or drag to seek) before Post, Delete or
//! Record again. Closing the sheet while recording posts what was recorded;
//! closing after stopping throws it away. A microphone that was refused gets
//! Kotlin's toast, or, refused before, the "Use the microphone?" dialog with
//! Open settings; under 60 MB free the recording does not start.

use rust_glass::prelude::*;
use rust_glass::widgets::dialog;

use super::waveform::{self, SKY, TOMATO, Wave};
use crate::kit::line_group::LineButton;
use crate::kit::line_icons::Line;
use crate::voice::{Player, Recorder, Refusal};

/// The longest a comment can be, in milliseconds, and when the warning comes.
pub const MAX_MS: f32 = 30.0 * 60.0 * 1000.0;
pub const WARN_MS: f32 = 29.0 * 60.0 * 1000.0;

/// What the sheet is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Phase {
    #[default]
    Closed,
    Recording,
    Recorded,
}

#[derive(Default)]
pub struct VoiceSheet {
    /// The microphone is recording (else the mock).
    real: bool,
    rec: Recorder,
    player: Player,
    /// The WAV, once recorded with the microphone.
    pub path: Option<std::path::PathBuf>,
    pub phase: Phase,
    pub open: bool,
    /// Milliseconds recorded.
    pub elapsed: f32,
    /// Recording is paused (keeps the recording so far).
    pub paused: bool,
    levels: Vec<f32>,
    next_level: f32,
    seed: u32,
    warned: bool,
    /// Playback.
    pub playing: bool,
    pub position: f32,
    /// "Use the microphone?" is up.
    pub rationale: bool,
}

/// What the person is told when the microphone did not record. `true` when
/// the dialog should explain instead (it was refused before).
pub fn tell_refusal(ctx: &mut Context, why: Refusal) -> bool {
    match why {
        Refusal::None => {}
        Refusal::Denied => ctx.toast(Some(Icon::Warning), crate::i18n::tr("msg_voice_no_mic")),
        Refusal::NoStorage => {
            ctx.toast(Some(Icon::Warning), crate::i18n::tr("msg_voice_no_storage"))
        }
        Refusal::Failed => {
            ctx.toast(Some(Icon::Warning), crate::i18n::tr("voice_mic_failed"))
        }
        Refusal::AskedBefore => return true,
    }
    ctx.haptic(Feel::Reject);
    false
}

/// "Use the microphone?" (Kotlin `MicRationaleDialog`): Open settings takes
/// the person to the app's page in the phone's settings.
pub fn rationale_dialog(ctx: &mut Context, open: &mut bool) {
    if !*open {
        return;
    }
    let pick = dialog::alert(
        ctx,
        Id::new("voice mic rationale"),
        open,
        "Use the microphone?",
        "Artefact needs the microphone to record voice comments. You can allow it in the app's settings.",
        &["Not now", "Open settings"],
    );
    if pick == Some(1) {
        if crate::host::ANDROID {
            crate::voice::bridge::ask("rec-settings", &[]);
        } else {
            ctx.toast(Some(Icon::Phone), "The app's settings open on the phone");
        }
    }
}

/// The microphone was refused once already (the second refusal explains).
static REFUSED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// What the sheet gave back this frame.
#[derive(Debug, PartialEq)]
pub enum Outcome {
    None,
    /// Post: the length and the levels.
    Posted {
        ms: u32,
        /// The WAV (None for a mock recording).
        path: Option<std::path::PathBuf>,
    },
    Deleted,
}

impl VoiceSheet {
    /// Opens the sheet and starts recording at once.
    pub fn begin(&mut self, ctx: &mut Context) {
        // Under 60 MB free there is no room to record.
        if !crate::voice::export::enough_storage(&crate::voice::dir()) {
            ctx.toast(Some(Icon::Warning), crate::i18n::tr("msg_voice_no_storage"));
            ctx.haptic(Feel::Reject);
            return;
        }
        *self = Self {
            open: true,
            phase: Phase::Recording,
            seed: (ctx.time * 10.0) as u32 % 97 + 1,
            ..Self::default()
        };
        self.real = self.rec.start().is_ok();
        ctx.haptic(Feel::Rise);
    }

    /// Pauses or resumes the active recording without losing what was captured.
    pub fn toggle_pause(&mut self, ctx: &mut Context) {
        if self.phase != Phase::Recording {
            return;
        }
        self.paused = !self.paused;
        if self.real {
            self.rec.set_paused(self.paused);
        }
        ctx.haptic(Feel::Tap);
    }

    /// Stops recording; a recording with nothing in it is thrown away.
    pub fn stop(&mut self, ctx: &mut Context) {
        if self.phase != Phase::Recording {
            return;
        }
        self.paused = false;
        if self.real {
            self.rec.set_paused(false);
            match self.rec.stop() {
                Some(r) => {
                    self.elapsed = r.ms as f32;
                    self.levels = r.levels;
                    if self.player.open(&r.path).is_err() {
                        self.real = false;
                    }
                    self.path = Some(r.path);
                }
                None => self.elapsed = 0.0,
            }
        }
        if self.elapsed < 300.0 {
            self.phase = Phase::Closed;
            self.open = false;
            ctx.toast(Some(Icon::Warning), crate::i18n::tr("voice_nothing_recorded"));
            ctx.haptic(Feel::Reject);
        } else {
            self.phase = Phase::Recorded;
            self.position = 0.0;
            self.playing = false;
        }
    }

    /// Throws the recording away: the file, the player, the microphone.
    fn discard(&mut self) {
        self.rec.cancel();
        self.player.close();
        if let Some(p) = self.path.take() {
            let _ = std::fs::remove_file(p);
        }
    }

    pub fn levels(&self) -> &[f32] {
        &self.levels
    }

    fn progress(&self) -> f32 {
        if self.elapsed <= 0.0 { 0.0 } else { (self.position / self.elapsed).clamp(0.0, 1.0) }
    }
}

fn subtitle(phase: Phase, paused: bool, playing: bool) -> &'static str {
    match (phase, paused, playing) {
        (Phase::Recording, true, _) => "Paused",
        (Phase::Recording, false, _) => "Recording\u{2026}",
        (Phase::Recorded, _, true) => "Playing\u{2026}",
        (Phase::Recorded, _, false) => "Listen before posting",
        _ => "",
    }
}

/// The explanation after a second refusal: "Use the microphone?" with the app's settings.
fn mic_rationale(st: &mut VoiceSheet, ctx: &mut Context) {
    if !st.rationale {
        return;
    }
    let mut open = true;
    let pick = dialog::alert(
        ctx,
        Id::new("mic rationale"),
        &mut open,
        "Use the microphone?",
        "Artefact needs the microphone to record voice comments. You can allow it in the app’s settings.",
        &["Not now", "Open settings"],
    );
    if pick == Some(1) {
        crate::voice::export::open_app_settings(ctx);
    }
    if !open {
        st.rationale = false;
    }
}

/// Runs the sheet for one frame.
pub fn show(st: &mut VoiceSheet, ctx: &mut Context) -> Outcome {
    rationale_dialog(ctx, &mut st.rationale);
    if st.phase == Phase::Closed && !st.open {
        return Outcome::None;
    }
    let dt_ms = ctx.dt * 1000.0;
    let mut out = Outcome::None;
    // Live recording (paused freezes the clock, bars and GPU redraws).
    if st.phase == Phase::Recording && st.real {
        if !st.paused {
            st.elapsed = st.rec.elapsed_ms() as f32;
            let bars = st.rec.new_bars();
            st.levels.extend(bars);
            let why = if st.rec.failed() { st.rec.refusal() } else { Refusal::None };
            if why != Refusal::None && st.elapsed < 300.0 {
                // It never started: say why, and the sheet goes.
                st.discard();
                st.rationale = tell_refusal(ctx, why);
                st.open = false;
                st.phase = Phase::Closed;
                return Outcome::None;
            }
            if st.rec.failed() || st.rec.capped() {
                if st.elapsed >= MAX_MS {
                    ctx.toast(Some(Icon::Info), "Recording stopped at 30 minutes.");
                }
                st.stop(ctx);
            }
            if st.elapsed >= WARN_MS && !st.warned {
                st.warned = true;
                ctx.toast(Some(Icon::Info), crate::i18n::tr("voice_limit_warning"));
            }
            // Bars arrive every 50 ms; redrawing at 20 Hz keeps the waveform smooth
            // without running liquid-glass blur at 60–120 fps.
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
    } else if st.phase == Phase::Recording && !st.paused {
        st.elapsed += dt_ms;
        st.next_level -= dt_ms;
        while st.next_level <= 0.0 {
            st.next_level += 50.0;
            let t = st.elapsed / 1000.0;
            st.levels.push(waveform::level_at(st.seed, t));
        }
        if !st.warned && st.elapsed >= WARN_MS {
            st.warned = true;
            ctx.toast(Some(Icon::Info), crate::i18n::tr("voice_limit_warning"));
        }
        if st.elapsed >= MAX_MS {
            st.stop(ctx);
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(50));
    }
    if st.phase == Phase::Recorded && st.real && st.player.is_open() {
        st.playing = st.player.is_playing();
        st.position = st.player.position_ms() as f32;
        if !st.playing && st.position >= st.elapsed - 1.0 {
            st.position = 0.0;
            st.player.seek_ms(0);
        }
        if st.playing {
            ctx.request_repaint_after(std::time::Duration::from_millis(33));
        }
    } else if st.phase == Phase::Recorded && st.playing {
        st.position += dt_ms;
        if st.position >= st.elapsed {
            st.playing = false;
            st.position = 0.0;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(33));
    }

    let was_open = st.open;
    let mut open = st.open;
    let phase = st.phase;
    let paused = st.paused;
    let (mut post, mut stop, mut delete, mut again, mut toggle, mut pause_toggle) =
        (false, false, false, false, false, false);
    let mut seek = None;
    let playing = st.playing;
    let elapsed = st.elapsed;
    let position = st.position;
    let progress = st.progress();
    let levels = std::mem::take(&mut st.levels);
    // Compact frosted sheet resting on dialog::sheet's own single scrim.
    const WIDTH: f32 = 380.0;
    const HEIGHT: f32 = 432.0;
    let width = WIDTH.min(ctx.screen.width() - 28.0);
    dialog::sheet(ctx, Id::new("voice comment sheet"), &mut open, width, HEIGHT, |ui| {
        // Subtle frosted wash so the document behind never bleeds through.
        let sheet = {
            let a = ui.available();
            Rect { min: a.min - vec2(24.0, 34.0), max: a.max + vec2(24.0, 20.0) }
        };
        let wash = if ui.ctx.theme.dark { Color::gray(0.11).fade(0.76) } else { Color::gray(0.97).fade(0.80) };
        ui.painter().fill(sheet, 34.0, wash);

        let w = ui.available_width();
        let ink = ui.surface.text_color();
        let soft = ui.surface.secondary_color();
        ui.spacing = 0.0;

        // Header: title + subtitle on the left (plenty of width so it never truncates),
        // Post pill anchored on the right.
        let head = ui.allocate(vec2(w, 48.0));
        let pill_w = 68.0;
        let text_w = (w - pill_w - 12.0).max(80.0);
        let title_style = TextStyle::new(18.0).weight(Weight::Semibold).truncate(text_w);
        let title = ui.layout_text(crate::i18n::tr("voice_record_comment"), &title_style);
        let sub_text = subtitle(phase, paused, playing);
        let sub = ui.layout_text(sub_text, &TextStyle::new(13.5).truncate(text_w));
        let block_h = title.size.y + 2.0 + sub.size.y;
        let ty = head.center().y - block_h * 0.5;
        ui.painter().text(vec2(head.min.x, ty), &title, ink);
        let sub_color = if phase == Phase::Recording && !paused { TOMATO } else { soft };
        ui.painter().text(vec2(head.min.x, ty + title.size.y + 2.0), &sub, sub_color);

        let pill = Rect::from_min_size(vec2(head.max.x - pill_w, head.center().y - 19.0), vec2(pill_w, 38.0));
        let ready = phase == Phase::Recorded;
        let r = ui.interact(ui.make_id("post"), pill, Sense::Click);
        let sink = rust_glass::widgets::press::flat_press(ui.ctx, &r);
        let shown = pill.scale_from_center(sink, sink);
        ui.painter().fill(shown, Corner::Capsule, if ready { SKY } else { ink.fade(0.09) });
        let l = ui.layout_text(crate::i18n::tr("common_post"), &TextStyle::new(15.0).weight(Weight::Semibold));
        ui.painter().text_centered(shown, &l, if ready { Color::WHITE } else { ink.fade(0.32) }, 1.0);
        post = r.clicked && ready;

        // Waveform card.
        ui.space(20.0);
        let card = ui.allocate(vec2(w, 148.0));
        let dark = ui.ctx.theme.dark;
        let card_bg = if dark { Color::white(0.06) } else { Color::black(0.04) };
        let card_rim = if dark { Color::white(0.08) } else { Color::black(0.05) };
        ui.painter().fill(card, 22.0, card_bg);
        ui.painter().stroke(card, 22.0, 1.0, card_rim);
        let wave = Rect::from_center_size(card.center(), vec2((card.width() - 32.0).max(40.0), 84.0));
        match phase {
            Phase::Recording => {
                let wave_color = if paused { ink.fade(0.45) } else { SKY };
                waveform::show(ui, wave, Wave::Live(&levels), false, wave_color, ink.fade(0.14));
            }
            _ => {
                if levels.is_empty() {
                    let fallback = [0.1f32];
                    seek = waveform::show(
                        ui,
                        wave,
                        Wave::Played(&fallback, progress),
                        true,
                        SKY,
                        ink.fade(0.14),
                    );
                } else {
                    seek = waveform::show(
                        ui,
                        wave,
                        Wave::Played(&levels, progress),
                        true,
                        SKY,
                        ink.fade(0.14),
                    );
                }
            }
        }

        // Clock with a subtle status dot while actively recording.
        ui.space(18.0);
        let clock = if phase == Phase::Recording {
            waveform::clock(elapsed as u32)
        } else {
            format!("{} / {}", waveform::clock(position as u32), waveform::clock(elapsed as u32))
        };
        let l = ui.layout_text(&clock, &TextStyle::new(26.0).weight(Weight::Semibold));
        let r = ui.allocate(vec2(w, l.size.y));
        if phase == Phase::Recording {
            let dot_r = 4.0;
            let gap = 8.0;
            let total_w = dot_r * 2.0 + gap + l.size.x;
            let x0 = r.center().x - total_w * 0.5;
            let dot_color = if paused { ink.fade(0.35) } else { TOMATO };
            ui.painter().fill(
                Rect::from_center_size(vec2(x0 + dot_r, r.center().y), Vec2::splat(dot_r * 2.0)),
                Corner::Capsule,
                dot_color,
            );
            ui.painter().text(vec2(x0 + dot_r * 2.0 + gap, r.min.y), &l, ink);
        } else {
            ui.painter().text(vec2(r.center().x - l.size.x * 0.5, r.min.y), &l, ink);
        }

        // Push the control row cleanly to the bottom using remaining height (not screen Y).
        let row_h = 80.0;
        let gap = (ui.available_height() - row_h - 4.0).max(16.0);
        ui.space(gap);
        let row = ui.allocate(vec2(w, row_h));
        let cy = row.min.y + 30.0;
        let labelled = |ui: &mut Ui, x: f32, icon: Line, label: &str, tint: Color| -> bool {
            let slot = Rect::from_center_size(vec2(x, cy + 8.0), vec2(88.0, 68.0));
            let r = ui.interact(ui.make_id(("labelled", label)), slot, Sense::Click);
            let sink = rust_glass::widgets::press::flat_press(ui.ctx, &r);
            let disc = Rect::from_center_size(vec2(slot.center().x, cy - 2.0), Vec2::splat(42.0))
                .scale_from_center(sink, sink);
            let disc_bg = if ui.ctx.theme.dark { Color::white(0.10) } else { Color::black(0.06) };
            ui.painter().fill(disc, Corner::Capsule, disc_bg);
            crate::kit::line_icons::draw(ui, disc.center(), 20.0 * sink, icon, tint);
            let l = ui.layout_text(label, &TextStyle::new(12.0).weight(Weight::Medium));
            ui.painter().text(
                vec2(slot.center().x - l.size.x * 0.5, disc.max.y + 6.0),
                &l,
                ink.fade(0.86),
            );
            r.clicked
        };
        let side_offset = (w * 0.34).min(112.0);
        if phase == Phase::Recording {
            delete = labelled(ui, row.center().x - side_offset, Line::Trash, "Cancel", TOMATO);
            let b = Rect::from_center_size(vec2(row.center().x, cy), Vec2::splat(60.0));
            stop = ui.in_rect("stop recording", b, |ui| {
                ui.add(
                    LineButton::new(Line::Stop, crate::i18n::tr("voice_stop_recording"))
                        .diameter(60.0)
                        .icon_size(24.0)
                        .tinted(TOMATO),
                )
                .clicked()
            });
            pause_toggle = labelled(
                ui,
                row.center().x + side_offset,
                if paused { Line::Play } else { Line::Pause },
                if paused { "Resume" } else { "Pause" },
                if paused { SKY } else { ink },
            );
        } else {
            delete = labelled(ui, row.center().x - side_offset, Line::Trash, "Delete", TOMATO);
            let b = Rect::from_center_size(vec2(row.center().x, cy), Vec2::splat(60.0));
            toggle = ui.in_rect("play recording", b, |ui| {
                ui.add(
                    LineButton::new(
                        if playing { Line::Pause } else { Line::Play },
                        if playing { "Pause" } else { "Play" },
                    )
                    .diameter(60.0)
                    .icon_size(24.0)
                    .tinted(SKY),
                )
                .clicked()
            });
            again = labelled(ui, row.center().x + side_offset, Line::RotateCcw, "Record again", ink);
        }
    });
    st.levels = levels;
    // Closing: while recording it posts, after stopping it throws away.
    if was_open && !open {
        match phase {
            Phase::Recording => {
                st.stop(ctx);
                if st.phase == Phase::Recorded {
                    out = Outcome::Posted { ms: st.elapsed as u32, path: st.path.take() };
                    ctx.haptic(Feel::Confirm);
                }
            }
            _ => {
                st.discard();
                out = Outcome::Deleted;
            }
        }
        st.open = false;
        st.phase = Phase::Closed;
        st.paused = false;
        return out;
    }
    st.open = open;
    if let Some(f) = seek {
        st.position = f * st.elapsed;
        if st.real {
            st.player.seek_ms(st.position as u32);
        }
    }
    if pause_toggle {
        st.toggle_pause(ctx);
    }
    if stop {
        st.stop(ctx);
        ctx.haptic(Feel::Tap);
    }
    if toggle {
        if st.real && st.player.is_open() {
            if st.player.is_playing() {
                st.player.pause();
            } else {
                st.player.play();
            }
        } else {
            st.playing = !st.playing;
        }
    }
    if delete {
        st.discard();
        st.open = false;
        st.phase = Phase::Closed;
        ctx.haptic(Feel::Fall);
        return Outcome::Deleted;
    }
    if again {
        st.discard();
        st.begin(ctx);
    }
    if post {
        let ms = st.elapsed as u32;
        let path = st.path.take();
        st.player.close();
        st.open = false;
        st.phase = Phase::Closed;
        ctx.haptic(Feel::Confirm);
        return Outcome::Posted { ms, path };
    }
    out
}
