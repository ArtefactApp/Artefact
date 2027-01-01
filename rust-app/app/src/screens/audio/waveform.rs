//! The waveform of the audio screens: bars of the loudness, newest on the
//! right while recording, the whole recording squeezed to the width after it,
//! with what has played in colour. The levels are the mock's: no microphone
//! is involved anywhere yet.

use rust_glass::prelude::*;

use crate::kit::line_icons;

/// The accent of the voice screens, Sky.
pub const SKY: Color = Color::rgb(0.039, 0.518, 1.0);
/// Tomato, for recording and deleting.
pub const TOMATO: Color = Color::rgb(1.0, 0.357, 0.31);

/// A pseudo random number from 0 to 1 for `n`, the same each time.
pub fn noise(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B1) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297A_2D39);
    x ^= x >> 15;
    (x & 0xFFFF) as f32 / 65535.0
}

/// The loudness of a mock voice at `t` seconds: phrases with gaps, from 0 to 1.
pub fn level_at(seed: u32, t: f32) -> f32 {
    let step = (t * 20.0) as u32;
    let phrase = ((t * 0.9 + seed as f32 * 1.7).sin() * 0.5 + 0.5).powf(0.7);
    let syllable = (t * 11.0 + seed as f32).sin().abs();
    (0.08 + 0.85 * phrase * (0.35 + 0.65 * syllable) * (0.55 + 0.45 * noise(step.wrapping_add(seed * 977))))
        .clamp(0.02, 1.0)
}

/// `n` bars for a finished mock voice of `seconds`: each the loudest of its
/// slice, scaled so the loudest is 1, never under 0.12 (as the Kotlin app's
/// `waveOf`).
pub fn wave_for(seed: u32, seconds: f32, n: usize) -> Vec<f32> {
    let raw: Vec<f32> = (0..n).map(|i| level_at(seed, seconds * (i as f32 + 0.5) / n as f32)).collect();
    let peak = raw.iter().copied().fold(0.02, f32::max);
    raw.iter().map(|v| 0.12 + 0.88 * (v / peak)).collect()
}

/// What a waveform draws.
pub enum Wave<'a> {
    /// Live: the newest levels fill the width, all in colour.
    Live(&'a [f32]),
    /// Recorded: all of it squeezed to the width, `progress` of it played.
    Played(&'a [f32], f32),
}

/// Draws the waveform in `rect` (bars 2 points wide every 4 points, round
/// ends, centred) and returns where a tap landed as 0 to 1 of the width, for
/// seeking, when `seek` is set.
pub fn show(ui: &mut Ui, rect: Rect, wave: Wave, seek: bool, color: Color, rest: Color) -> Option<f32> {
    let step = 4.0;
    let count = (rect.width() / step).floor().max(1.0) as usize;
    let mid = rect.center().y;
    let height = rect.height();
    let (levels, played): (Vec<f32>, Option<f32>) = match wave {
        Wave::Live(l) => (l.iter().rev().take(count).rev().copied().collect(), None),
        Wave::Played(l, p) => {
            // Each bar is the loudest of its slice of the recording.
            let n = l.len().max(1);
            let bars = (0..count)
                .map(|i| {
                    let (a, b) = (i * n / count, (((i + 1) * n / count).max(i * n / count + 1)).min(n));
                    l.get(a..b).map_or(0.0, |s| s.iter().copied().fold(0.0, f32::max))
                })
                .collect();
            (bars, Some(p.clamp(0.0, 1.0)))
        }
    };
    let shown = levels.len();
    // Live bars are pushed to the right so the newest sits at the edge.
    let offset = match played {
        None => (count - shown.min(count)) as f32 * step,
        Some(_) => 0.0,
    };
    let mut p = ui.painter();
    for (i, v) in levels.iter().enumerate() {
        let h = (v.sqrt() * height).clamp(2.0, height);
        let x = rect.min.x + offset + step * (i as f32 + 0.5);
        let on = played.is_none_or(|pr| (i as f32) < shown as f32 * pr);
        p.line(vec2(x, mid - h * 0.5), vec2(x, mid + h * 0.5), 2.0, if on { color } else { rest });
    }
    if !seek {
        return None;
    }
    let r = ui.interact(ui.make_id(("wave seek", rect.min.x as i32, rect.min.y as i32)), rect, Sense::Drag);
    if r.pressed || r.held {
        let at = r.pointer.or(ui.ctx.input.pointer)?;
        return Some(((at.x - rect.min.x) / rect.width()).clamp(0.0, 1.0));
    }
    None
}

/// `m:ss`, minutes not padded.
pub fn clock(ms: u32) -> String {
    let s = ms / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

/// A wavy line for progress (Material Expressive's wavy indicator): the
/// played part is a sine wave in `color` that drifts while `phase` moves, the
/// rest a flat line in `rest`.
pub fn wavy(ui: &mut Ui, rect: Rect, progress: f32, phase: f32, color: Color, rest: Color) {
    use rust_glass::path::{LineCap, Path, Stroke};
    let progress = progress.clamp(0.0, 1.0);
    let x0 = rect.min.x + 2.0;
    let x1 = rect.max.x - 2.0;
    let split = x0 + (x1 - x0) * progress;
    let mid = rect.center().y;
    let amp = (rect.height() * 0.5 - 2.0).max(1.0);
    let wavelength = 18.0;
    let mut wave = Path::new();
    let mut x = x0;
    wave.move_to(vec2(x, mid + (phase).sin() * amp * 0.0));
    // Eased in at the start so the wave grows out of the line.
    while x < split {
        x = (x + 2.0).min(split);
        let grow = ((x - x0) / 14.0).clamp(0.0, 1.0);
        wave.line_to(vec2(
            x,
            mid + ((x - x0) / wavelength * std::f32::consts::TAU - phase).sin() * amp * grow,
        ));
    }
    let mut p = ui.painter();
    if split < x1 {
        let mut line = Path::new();
        line.move_to(vec2(split, mid)).line_to(vec2(x1, mid));
        p.stroke_path(&line, &Stroke::new(4.0).cap(LineCap::Round), rest);
    }
    if split > x0 {
        p.stroke_path(&wave, &Stroke::new(4.0).cap(LineCap::Round), color);
    } else {
        p.fill(Rect::from_center_size(vec2(x0, mid), Vec2::splat(4.0)), Corner::Capsule, color);
    }
}

/// A small play or pause mark for the cards, drawn in `color`.
pub fn play_mark(ui: &mut Ui, center: Vec2, size: f32, playing: bool, color: Color) {
    line_icons::draw(
        ui,
        center,
        size,
        if playing { line_icons::Line::Pause } else { line_icons::Line::Play },
        color,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clocks_do_not_pad_minutes() {
        assert_eq!(clock(0), "0:00");
        assert_eq!(clock(65_000), "1:05");
        assert_eq!(clock(600_000), "10:00");
    }

    #[test]
    fn a_wave_has_n_bars_between_the_floor_and_one() {
        let w = wave_for(3, 42.0, 48);
        assert_eq!(w.len(), 48);
        assert!(w.iter().all(|v| (0.12..=1.0001).contains(v)));
        assert!((w.iter().copied().fold(0.0, f32::max) - 1.0).abs() < 1e-4);
        assert_eq!(wave_for(3, 42.0, 48), w, "the same every time");
        assert_ne!(wave_for(4, 42.0, 48), w);
    }

    #[test]
    fn levels_stay_in_range() {
        for i in 0..2000 {
            let v = level_at(5, i as f32 * 0.05);
            assert!((0.0..=1.0).contains(&v));
        }
    }
}
