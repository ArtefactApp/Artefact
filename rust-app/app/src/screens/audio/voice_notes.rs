//! Voice notes: the notes you recorded as cards, and the recorder. The mic
//! circle at the foot turns into a dark capsule while recording (Cancel, a
//! pulsing dot, the time, a live wave, Stop); Stop asks for a name and the
//! note joins the list. A card plays on tap (a timer is the player) and its
//! menu renames, saves to Downloads (as .m4a on a phone, which encodes the
//! WAV recording; as the .wav itself on a desktop), pins and deletes. With no
//! microphone the levels come from a timer and nothing is recorded.

use std::collections::HashMap;

use rust_glass::motion::fluid;
use rust_glass::prelude::*;
use rust_glass::widgets::button::tinted;
use rust_glass::widgets::dialog;
use rust_glass::widgets::menu::{MenuButton, MenuItem};
use rust_glass::widgets::panel::Panel;

use super::voice_sheet::{self, Outcome, VoiceSheet};
use super::waveform::{self, SKY, TOMATO, Wave};
use crate::kit::field::Field;
use crate::kit::fonts::Face;
use crate::kit::header;
use crate::kit::line_icons::{self, Line};
use crate::mock::{Data, Stamp, Voice, VoiceId};
use crate::shell::Nav;
use crate::voice::{Player, Recorded, Recorder, note_path};

/// A note shorter than this is not kept.
const TOO_SHORT_MS: f32 = 600.0;
/// The recorder's size, and the mic circle's.
const CAPSULE: f32 = 340.0;
const MIC: f32 = 54.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Rec {
    Idle,
    Recording,
}

/// What the name sheet is for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Naming {
    New,
    Rename(VoiceId),
}

pub struct State {
    rec: Rec,
    morph: Spring,
    elapsed: f32,
    levels: Vec<f32>,
    next_level: f32,
    seed: u32,
    pulse: f32,
    /// The name sheet.
    naming: Option<Naming>,
    name_open: bool,
    name: String,
    name_ms: u32,
    focus: u32,
    /// The mock player.
    playing: Option<VoiceId>,
    position: f32,
    /// The bars of each note.
    waves: HashMap<VoiceId, Vec<f32>>,
    /// The microphone (a mock when there is none) and the player of the notes.
    mic: Recorder,
    real: bool,
    player: Player,
    real_play: bool,
    /// Play the note again when it ends (also the notification's Loop).
    looping: bool,
    /// The note just recorded, until it is named.
    pending: Option<Recorded>,
    /// The voice comment sheet, opened from the menu.
    comment: VoiceSheet,
    /// How many comments were posted, for the toast and the tests.
    pub comments: u32,
    /// "Use the microphone?" is up (refused before).
    rationale: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            rec: Rec::Idle,
            morph: Spring::new(0.0),
            elapsed: 0.0,
            levels: Vec::new(),
            next_level: 0.0,
            seed: 1,
            pulse: 0.0,
            naming: None,
            name_open: false,
            name: String::new(),
            name_ms: 0,
            focus: 0,
            playing: None,
            position: 0.0,
            waves: HashMap::new(),
            mic: Recorder::new(),
            real: false,
            player: Player::new(),
            real_play: false,
            looping: false,
            pending: None,
            comment: VoiceSheet::default(),
            comments: 0,
            rationale: false,
        }
    }
}

impl State {
    fn wave(&mut self, v: &Voice) -> Vec<f32> {
        self.waves
            .entry(v.id)
            .or_insert_with(|| waveform::wave_for(v.id.0 + 2, v.duration_ms as f32 / 1000.0, 48))
            .clone()
    }

    /// Files the just-recorded note under `id` and gives its bars.
    fn keep_pending(&mut self, id: VoiceId) -> Vec<f32> {
        let mut wave = waveform::wave_for(id.0 + 2, self.name_ms as f32 / 1000.0, 48);
        if let Some(r) = self.pending.take() {
            let to = note_path(id.0);
            if std::fs::rename(&r.path, &to).is_ok() || std::fs::copy(&r.path, &to).is_ok() {
                let _ = std::fs::remove_file(&r.path);
                if !r.levels.is_empty() {
                    wave = (0..48).map(|i| r.levels[i * r.levels.len() / 48].clamp(0.08, 1.0)).collect();
                }
            }
        }
        wave
    }

    fn start(&mut self, ctx: &mut Context) {
        self.rec = Rec::Recording;
        self.elapsed = 0.0;
        self.levels.clear();
        self.next_level = 0.0;
        self.seed = (ctx.time * 10.0) as u32 % 89 + 3;
        self.playing = None;
        self.player.close();
        self.real = self.mic.start().is_ok();
        ctx.haptic(Feel::Rise);
    }

    /// Stops; a note under 0.6 seconds is not kept.
    fn finish(&mut self, ctx: &mut Context, keep: bool, count: usize) {
        self.rec = Rec::Idle;
        if self.real {
            self.real = false;
            if keep {
                if let Some(r) = self.mic.stop() {
                    self.elapsed = r.ms as f32;
                    self.pending = Some(r);
                } else {
                    self.elapsed = 0.0;
                }
            } else {
                self.mic.cancel();
            }
        }
        if !keep {
            return;
        }
        if self.elapsed < TOO_SHORT_MS {
            if let Some(r) = self.pending.take() {
                let _ = std::fs::remove_file(r.path);
            }
            ctx.toast(Some(Icon::Warning), crate::i18n::tr("voice_too_short"));
            ctx.haptic(Feel::Reject);
            return;
        }
        self.name = format!("Voice note {}", count + 1);
        self.name_ms = self.elapsed as u32;
        self.naming = Some(Naming::New);
        self.name_open = true;
        self.focus = 0;
    }
}

/// Save to Downloads (Kotlin `exportVoiceNote`): a phone encodes the WAV to
/// AAC in an .m4a (`AudioExport.java`, or keeps the .wav when it can't); a
/// desktop has no encoder and saves the .wav.
pub(crate) fn save_to_downloads(ctx: &mut Context, data: &mut Data, id: VoiceId) {
    let title = data.voice(id).map(|v| v.title.clone()).unwrap_or_default();
    let path = note_path(id.0);
    if !path.is_file() {
        ctx.haptic(Feel::Reject);
        ctx.toast(Some(Icon::Warning), "This voice note has no recording to save.");
        return;
    }
    let name = super::voice_file_name(&title, &path, crate::host::ANDROID);
    match crate::host::save_download(ctx, data.data_dir.as_deref(), &path, &name) {
        Some(saved) => ctx.toast(Some(Icon::Download), format!("Saved {saved} to Downloads")),
        None => ctx.toast(Some(Icon::Warning), "Couldn\u{2019}t save to Downloads."),
    }
}

/// The card's colours: periwinkle, lighter in light mode.
fn card_colors(dark: bool) -> (Color, Color, Color) {
    if dark {
        (Color::rgb(0.384, 0.345, 0.902), Color::rgb(0.545, 0.455, 0.949), Color::WHITE)
    } else {
        (Color::rgb(0.639, 0.667, 0.941), Color::rgb(0.761, 0.773, 0.969), Color::rgb(0.11, 0.14, 0.2))
    }
}

pub fn show(st: &mut State, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data) {
    let dt = ctx.dt;
    voice_sheet::rationale_dialog(ctx, &mut st.rationale);
    // The mock microphone.
    if st.rec == Rec::Recording && st.real {
        st.elapsed = st.mic.elapsed_ms() as f32;
        let bars = st.mic.new_bars();
        st.levels.extend(bars);
        if st.levels.len() > 600 {
            let extra = st.levels.len() - 600;
            st.levels.drain(..extra);
        }
        st.pulse += dt * (std::f32::consts::TAU / 0.7);
        let why = if st.mic.failed() { st.mic.refusal() } else { crate::voice::Refusal::None };
        if why != crate::voice::Refusal::None && st.elapsed < 300.0 {
            // It never started (refused, busy, no room): say why, no note.
            st.finish(ctx, false, 0);
            st.rationale = voice_sheet::tell_refusal(ctx, why);
        } else if st.mic.failed() || st.mic.capped() {
            let n = data.voices.len();
            st.finish(ctx, true, n);
        }
        ctx.request_repaint();
    } else if st.rec == Rec::Recording {
        st.elapsed += dt * 1000.0;
        st.next_level -= dt * 1000.0;
        while st.next_level <= 0.0 {
            st.next_level += 50.0;
            st.levels.push(waveform::level_at(st.seed, st.elapsed / 1000.0));
            if st.levels.len() > 600 {
                st.levels.remove(0);
            }
        }
        st.pulse += dt * (std::f32::consts::TAU / 0.7);
        if st.elapsed >= voice_sheet::MAX_MS {
            let n = data.voices.len();
            st.finish(ctx, true, n);
        }
        ctx.request_repaint();
    }
    let target = if st.rec == Rec::Recording { 1.0 } else { 0.0 };
    if st.morph.step(target, ctx.tuning(fluid::follow()), dt) {
        ctx.request_repaint();
    }
    // The mock player.
    if let Some(id) = st.playing {
        let ms = data.voice(id).map_or(0, |v| v.duration_ms) as f32;
        if st.real_play {
            st.position = st.player.position_ms() as f32;
            if !st.player.is_playing() {
                if st.looping {
                    st.position = 0.0;
                    st.player.seek_ms(0);
                    st.player.play();
                } else {
                    st.playing = None;
                    st.position = 0.0;
                    st.player.close();
                }
            }
        } else {
            st.position += dt * 1000.0;
            if st.position >= ms {
                st.position = 0.0;
                if !st.looping {
                    st.playing = None;
                }
            }
        }
        ctx.request_repaint();
    }

    let dark = ctx.theme.dark;
    let (a, b, ink) = card_colors(dark);
    let pad_rect = Rect { min: area.min + vec2(16.0, 0.0), max: vec2(area.max.x - 16.0, area.max.y) };
    let mut back = false;
    let mut tap_card: Option<VoiceId> = None;
    let mut seek: Option<(VoiceId, f32)> = None;
    let mut act: Option<(VoiceId, u8)> = None;
    let mut comment = false;
    let mut order: Vec<Voice> = data.voices.clone();
    order.sort_by_key(|v| (!v.pinned, v.updated));
    let waves: Vec<Vec<f32>> = order.iter().map(|v| st.wave(v)).collect();
    let (playing, position, looping) = (st.playing, st.position, st.looping);
    let mut loop_now: Option<bool> = None;
    region(ctx, "voice notes page", pad_rect, |ui| {
        ScrollArea::new()
            .id("voice notes scroll")
            .fade(20.0, 40.0)
            .hide_bars()
            .insets(8.0, 120.0)
            .content_width(560.0)
            .show(ui, |ui| {
                ui.spacing = 6.0;
                back = header::screen_header_in(ui, "Voice notes", Face::BricolageAudio);
                if !order.is_empty() {
                    let mut on = looping;
                    if ui.checkbox(&mut on, "Play again when it ends").changed {
                        loop_now = Some(on);
                    }
                }
                if order.is_empty() {
                    ui.space(40.0);
                    ui.secondary("No voice notes yet. Tap the microphone to record one.");
                }
                for (i, v) in order.iter().enumerate() {
                    ui.space(6.0);
                    let rect = ui.allocate(vec2(ui.available_width(), 108.0));
                    let hit = ui.interact(ui.make_id(("voice card", v.id.0)), rect, Sense::Click);
                    let sink = rust_glass::widgets::press::flat_press(ui.ctx, &hit);
                    let shown = rect.scale_from_center(sink, sink);
                    let now = playing == Some(v.id);
                    {
                        let mut p = ui.painter();
                        p.gradient(shown, 22.0, a, b, vec2(0.6, 1.0));
                    }
                    // The play mark in a soft circle.
                    let mark = Rect::from_min_size(shown.min + vec2(14.0, 12.0), Vec2::splat(36.0));
                    ui.painter().fill(mark, Corner::Capsule, Color::white(0.28));
                    waveform::play_mark(ui, mark.center(), 16.0, now, ink);
                    let t = ui.layout_text(
                        &v.title,
                        &TextStyle::new(15.0)
                            .weight(Weight::Semibold)
                            .truncate(shown.width() - 14.0 - 36.0 - 12.0 - 56.0),
                    );
                    let len = if now {
                        format!("{} / {}", waveform::clock(position as u32), waveform::clock(v.duration_ms))
                    } else {
                        format!("{}  \u{b7}  {}", waveform::clock(v.duration_ms), v.updated.when_label())
                    };
                    let c = ui.layout_text(&len, &TextStyle::new(12.0));
                    let ty = mark.center().y - (t.size.y + c.size.y) * 0.5;
                    ui.painter().text(vec2(mark.max.x + 12.0, ty), &t, ink);
                    ui.painter().text(vec2(mark.max.x + 12.0, ty + t.size.y), &c, ink.fade(0.7));
                    if v.pinned {
                        line_icons::draw(
                            ui,
                            vec2(shown.max.x - 14.0 - 44.0, mark.center().y),
                            14.0,
                            Line::Check,
                            ink.fade(0.7),
                        );
                    }
                    // The wave, with what has played in the ink.
                    let wr = Rect::from_min_size(
                        vec2(shown.min.x + 16.0, shown.max.y - 14.0 - 32.0),
                        vec2(shown.width() - 32.0, 32.0),
                    );
                    let progress = if now { position / v.duration_ms.max(1) as f32 } else { 0.0 };
                    let s =
                        waveform::show(ui, wr, Wave::Played(&waves[i], progress), now, ink, ink.fade(0.35));
                    if let Some(f) = s {
                        seek = Some((v.id, f));
                    }
                    if hit.clicked && s.is_none() && !wr.contains(hit.pointer.unwrap_or(Vec2::ZERO)) {
                        tap_card = Some(v.id);
                    }
                    // The menu.
                    let menu_rect = Rect::from_min_size(
                        vec2(shown.max.x - 10.0 - 40.0, shown.min.y + 10.0),
                        Vec2::splat(40.0),
                    );
                    ui.in_rect(("voice menu", v.id.0), menu_rect, |ui| {
                        let mut close = false;
                        let m = MenuButton::new("").icon(Icon::Ellipsis).menu_width(220.0).show(ui, |ui| {
                            if ui.add(MenuItem::new(crate::i18n::tr("common_rename")).icon(Icon::Pencil)).clicked() {
                                act = Some((v.id, 0));
                                close = true;
                            }
                            if ui.add(MenuItem::new(crate::i18n::tr("voice_export")).icon(Icon::Download)).clicked() {
                                act = Some((v.id, 1));
                                close = true;
                            }
                            let pin = if v.pinned { "Unpin" } else { "Pin" };
                            if ui.add(MenuItem::new(pin).icon(Icon::Star)).clicked() {
                                act = Some((v.id, 2));
                                close = true;
                            }
                            if ui.add(MenuItem::new(crate::i18n::tr("common_delete")).icon(Icon::Trash).destructive()).clicked() {
                                act = Some((v.id, 3));
                                close = true;
                            }
                        });
                        if close {
                            ui.ctx.set_popup(m.id, false);
                        }
                    });
                }
                ui.space(12.0);
                let l =
                    ui.layout_text("Record a voice comment", &TextStyle::new(14.0).weight(Weight::Medium));
                let r = ui.allocate(vec2(ui.available_width(), 40.0));
                let hit = ui.interact(ui.make_id("voice comment link"), r, Sense::Click);
                let c = crate::kit::editor::ink(ui.ctx);
                ui.painter().text(
                    vec2(r.center().x - l.size.x * 0.5, r.center().y - l.size.y * 0.5),
                    &l,
                    c.fade(0.7),
                );
                comment = hit.clicked;
            });
    });

    // The recorder at the foot.
    let rec_out = recorder(st, ctx, area);

    // Sheets.
    name_sheet(st, ctx, data);
    match voice_sheet::show(&mut st.comment, ctx) {
        Outcome::Posted { ms, path } => {
            // Not in a document here: the sound is not kept.
            if let Some(p) = path {
                let _ = std::fs::remove_file(p);
            }
            st.comments += 1;
            ctx.toast(Some(Icon::Check), format!("Voice comment posted ({})", waveform::clock(ms)));
        }
        Outcome::Deleted | Outcome::None => {}
    }

    if let Some(on) = loop_now {
        st.looping = on;
        crate::host::audio_loop(on);
        ctx.haptic(Feel::Tap);
    }
    // Previous / Next on the notification: the note before or after the playing one.
    for step in crate::host::take_audio_nav() {
        let Some(at) = st.playing.and_then(|p| order.iter().position(|v| v.id == p)) else { continue };
        let to = match step {
            crate::host::AudioNav::Next => (at + 1).min(order.len() - 1),
            crate::host::AudioNav::Previous => at.saturating_sub(1),
        };
        let id = order[to].id;
        st.playing = Some(id);
        st.position = 0.0;
        st.real_play = st.player.open(&note_path(id.0)).is_ok();
        if st.real_play {
            st.player.play();
        }
    }
    // What was tapped.
    if let Some(id) = tap_card {
        if st.playing == Some(id) {
            st.playing = None;
            st.player.close();
        } else {
            st.playing = Some(id);
            st.position = 0.0;
            st.real_play = st.player.open(&note_path(id.0)).is_ok();
            if st.real_play {
                st.player.play();
            }
        }
        ctx.haptic(Feel::Tap);
    }
    if let Some((id, f)) = seek {
        let ms = data.voice(id).map_or(0, |v| v.duration_ms) as f32;
        if st.playing != Some(id) {
            st.real_play = st.player.open(&note_path(id.0)).is_ok();
            if st.real_play {
                st.player.play();
            }
        }
        st.playing = Some(id);
        st.position = f * ms;
        if st.real_play {
            st.player.seek_ms(st.position as u32);
        }
    }
    if let Some((id, what)) = act {
        match what {
            0 => {
                st.name = data.voice(id).map(|v| v.title.clone()).unwrap_or_default();
                st.naming = Some(Naming::Rename(id));
                st.name_open = true;
                st.focus = 0;
            }
            1 => save_to_downloads(ctx, data, id),
            2 => {
                if let Some(v) = data.voices.iter_mut().find(|v| v.id == id) {
                    v.pinned = !v.pinned;
                }
            }
            _ => {
                data.voices.retain(|v| v.id != id);
                if st.playing == Some(id) {
                    st.playing = None;
                }
                ctx.haptic(Feel::Reject);
            }
        }
    }
    if comment {
        st.comment.begin(ctx);
    }
    match rec_out {
        Some(RecAct::Start) => st.start(ctx),
        Some(RecAct::Stop) => {
            let n = data.voices.len();
            st.finish(ctx, true, n);
        }
        Some(RecAct::Cancel) => {
            st.finish(ctx, false, 0);
            ctx.haptic(Feel::Tap);
        }
        None => {}
    }
    if back {
        if st.rec == Rec::Recording {
            // Leaving while recording keeps what was recorded.
            let n = data.voices.len();
            st.finish(ctx, true, n);
        }
        nav.back();
    }
}

enum RecAct {
    Start,
    Stop,
    Cancel,
}

/// The mic circle that becomes the recorder capsule.
fn recorder(st: &mut State, ctx: &mut Context, area: Rect) -> Option<RecAct> {
    let m = st.morph.value.clamp(0.0, 1.15);
    let mm = m.clamp(0.0, 1.0);
    let full = CAPSULE.min(area.width() - 32.0);
    let w = MIC + (full - MIC) * m;
    let h = MIC + 12.0 * mm;
    let rect = Rect::from_min_size(vec2(area.center().x - w * 0.5, area.max.y - 14.0 - h), vec2(w, h));
    let mut act = None;
    let (elapsed, pulse) = (st.elapsed, st.pulse);
    let recorder_alpha = ((mm - 0.3) / 0.7).clamp(0.0, 1.0);
    let idle_alpha = (1.0 - mm * 2.2).clamp(0.0, 1.0);
    let levels: Vec<f32> = st.levels.iter().rev().take(22).rev().copied().collect();
    let dark_glass = tinted(ctx.theme.regular, Color::rgb(0.15, 0.2, 0.29));
    let material = if mm > 0.02 { dark_glass } else { ctx.theme.regular };
    let recording = st.rec == Rec::Recording;
    Panel::new("voice recorder", rect).corner(Corner::Capsule).material(material).padding(0.0).show(
        ctx,
        |ui| {
            if idle_alpha > 0.01 {
                let r = ui.interact(ui.make_id("mic"), rect, Sense::Click);
                if let Some(n) = ui.access(r.id, rust_glass::accessibility::Role::Button, rect) {
                    n.label(crate::i18n::tr("create_voice"));
                }
                let sink = rust_glass::widgets::press::flat_press(ui.ctx, &r);
                let ink = ui.surface.text_color();
                line_icons::draw(ui, rect.center(), 22.0 * sink, Line::Mic, ink.fade(idle_alpha));
                if r.clicked && !recording {
                    act = Some(RecAct::Start);
                }
            }
            if recorder_alpha > 0.01 {
                let y = rect.center().y;
                let a = recorder_alpha;
                // Cancel, 50 points, at the left.
                let cancel = Rect::from_center_size(vec2(rect.min.x + 8.0 + 25.0, y), Vec2::splat(50.0));
                let r = ui.interact(ui.make_id("cancel recording"), cancel, Sense::Click);
                if let Some(n) = ui.access(r.id, rust_glass::accessibility::Role::Button, cancel) {
                    n.label(crate::i18n::tr("common_cancel"));
                }
                ui.painter().fill(cancel, Corner::Capsule, Color::white(0.82 * a));
                line_icons::draw(ui, cancel.center(), 20.0, Line::Close, Color::rgb(0.11, 0.14, 0.2).fade(a));
                if r.clicked && recording {
                    act = Some(RecAct::Cancel);
                }
                // The pulsing dot and the time.
                let dot_x = cancel.max.x + 10.0 + 5.0;
                let glow = 0.675 + 0.325 * pulse.sin();
                ui.painter().fill(
                    Rect::from_center_size(vec2(dot_x, y), Vec2::splat(10.0)),
                    Corner::Capsule,
                    TOMATO.fade(glow * a),
                );
                let t = ui.layout_text(&waveform::clock(elapsed as u32), &Face::Outfit(700).at(17.0));
                ui.painter().text(vec2(dot_x + 5.0 + 8.0, y - t.size.y * 0.5), &t, Color::white(a));
                // Stop, 54 points, at the right.
                let stop = Rect::from_center_size(vec2(rect.max.x - 8.0 - 27.0, y), Vec2::splat(54.0));
                let r = ui.interact(ui.make_id("stop voice"), stop, Sense::Click);
                if let Some(n) = ui.access(r.id, rust_glass::accessibility::Role::Button, stop) {
                    n.label(crate::i18n::tr("voice_stop_recording"));
                }
                let sink = rust_glass::widgets::press::flat_press(ui.ctx, &r);
                let shown = stop.scale_from_center(sink, sink);
                ui.painter().fill(shown, Corner::Capsule, Color::white(a));
                ui.painter().fill(
                    Rect::from_center_size(shown.center(), Vec2::splat(18.0)),
                    5.0,
                    TOMATO.fade(a),
                );
                if r.clicked && recording {
                    act = Some(RecAct::Stop);
                }
                // The live wave: 22 bars, newest on the right, between the time and Stop.
                let wave = Rect::from_min_size(vec2(stop.min.x - 10.0 - 112.0, y - 17.0), vec2(112.0, 34.0));
                if wave.min.x > t.size.x + dot_x + 14.0 {
                    let peak = levels.iter().copied().fold(0.08, f32::max);
                    let bw = (112.0 - 63.0) / 22.0;
                    let mut p = ui.painter();
                    for (i, v) in levels.iter().enumerate() {
                        let slot = 22 - levels.len() + i;
                        let hh = (34.0 * (0.12 + 0.88 * v / peak)).max(bw);
                        let x = wave.min.x + slot as f32 * (bw + 3.0);
                        p.fill(
                            Rect::from_center_size(vec2(x + bw * 0.5, y), vec2(bw, hh)),
                            bw * 0.5,
                            Color::white(a),
                        );
                    }
                }
            }
        },
    );
    act
}

/// The name sheet: for a new note, or to rename one.
fn name_sheet(st: &mut State, ctx: &mut Context, data: &mut Data) {
    let Some(kind) = st.naming else { return };
    let mut open = st.name_open;
    let mut save = false;
    let mut name = std::mem::take(&mut st.name);
    let first = st.focus < 4;
    st.focus += 1;
    let (title, sub) = match kind {
        Naming::New => (
            "Name this voice note",
            format!("{}  \u{b7}  {}", Stamp::now().short_date(), waveform::clock(st.name_ms)),
        ),
        Naming::Rename(_) => ("Rename voice note", String::new()),
    };
    dialog::sheet(ctx, Id::new("voice name sheet"), &mut open, 380.0, 250.0, |ui| {
        ui.heading(title);
        if !sub.is_empty() {
            ui.secondary(&sub);
        }
        ui.space(10.0);
        let w = ui.available_width();
        let field = ui.allocate(vec2(w, 48.0));
        let ink = ui.surface.text_color();
        ui.painter().fill(field, 14.0, ink.fade(0.08));
        ui.in_rect("voice name field", field.shrink2(vec2(14.0, 0.0)), |ui| {
            let id = ui.make_id("voice name");
            let out = Field::new(id, &mut name)
                .style(TextStyle::new(16.0))
                .hint(crate::i18n::tr("voice_name_hint"))
                .focus(first)
                .caret_at_end(true)
                .width(w - 28.0)
                .min_height(48.0)
                .centered()
                .show(ui);
            if out.enter {
                save = true;
            }
        });
        ui.space(16.0);
        let btn = ui.allocate(vec2(w, 46.0));
        let r = ui.interact(ui.make_id("save voice"), btn, Sense::Click);
        let sink = rust_glass::widgets::press::flat_press(ui.ctx, &r);
        let shown = btn.scale_from_center(sink, sink);
        ui.painter().fill(shown, Corner::Capsule, SKY);
        let l = ui.layout_text(crate::i18n::tr("common_save"), &TextStyle::new(16.0).weight(Weight::Semibold));
        ui.painter().text_centered(shown, &l, Color::WHITE, 1.0);
        if r.clicked {
            save = true;
        }
    });
    st.name = name;
    if save {
        let title = st.name.trim().to_string();
        match kind {
            Naming::New => {
                let id = VoiceId(data.new_id());
                let title =
                    if title.is_empty() { format!("Voice note {}", data.voices.len() + 1) } else { title };
                let wave = st.keep_pending(id);
                st.waves.insert(id, wave);
                data.voices.insert(
                    0,
                    Voice { id, title, duration_ms: st.name_ms, updated: Stamp::now(), pinned: false },
                );
            }
            Naming::Rename(id) => {
                if let Some(v) = data.voices.iter_mut().find(|v| v.id == id)
                    && !title.is_empty()
                {
                    v.title = title;
                }
            }
        }
        ctx.haptic(Feel::Confirm);
        st.naming = None;
        st.name_open = false;
        return;
    }
    // Closing the sheet over a new note keeps it with its suggested name.
    if st.name_open && !open {
        if kind == Naming::New {
            let id = VoiceId(data.new_id());
            let title = if st.name.trim().is_empty() {
                format!("Voice note {}", data.voices.len() + 1)
            } else {
                st.name.trim().to_string()
            };
            let wave = st.keep_pending(id);
            st.waves.insert(id, wave);
            data.voices
                .insert(0, Voice { id, title, duration_ms: st.name_ms, updated: Stamp::now(), pinned: false });
            ctx.haptic(Feel::Confirm);
        }
        st.naming = None;
    }
    st.name_open = open;
}

#[cfg(test)]
impl State {
    pub(crate) fn recording(&self) -> bool {
        self.rec == Rec::Recording
    }
    pub(crate) fn playing_id(&self) -> Option<VoiceId> {
        self.playing
    }
    pub(crate) fn naming_open(&self) -> bool {
        self.naming.is_some()
    }
}
