//! Playback of a WAV: play, pause, seek, position, duration.
//!
//! Desktop: `cpal` output. The file is decoded to mono, resampled on the fly
//! to the device's rate.
//!
//! # Android hooks (for the host agent; the `cfg(target_os = "android")` stub reports no output)
//!
//! Implement with `android.media.MediaPlayer` (or `AudioTrack`) on the file path:
//!
//! - `playOpen(path: String) -> bool` (`setDataSource`, `prepare`), `playDuration() -> ms`.
//! - `playPlay()`, `playPause()`, `playSeek(ms)`, `playClose()`.
//! - `playPosition() -> ms` and `playIsPlaying() -> bool`, polled by Rust each
//!   frame, or pushed with [`Player::set_host_state`] (position, playing). The
//!   end of the file is `playing == false` with the position at the duration
//!   (`OnCompletionListener`).

use std::path::Path;
#[cfg(not(target_os = "android"))]
use std::sync::Arc;
#[cfg(not(target_os = "android"))]
use std::sync::atomic::AtomicU32;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

#[cfg(not(target_os = "android"))]
struct Core {
    mono: Vec<f32>,
    rate: u32,
    /// The play head, in file frames (an f64 in the bits).
    pos: AtomicU64,
    playing: AtomicBool,
    /// The loudest sample of the last buffer (f32 bits).
    level: AtomicU32,
}

pub struct Player {
    #[cfg(not(target_os = "android"))]
    core: Option<Arc<Core>>,
    #[cfg(not(target_os = "android"))]
    stream: Option<cpal::Stream>,
    // Host-driven state (Android).
    host_ms: AtomicU64,
    host_playing: AtomicBool,
    duration: u32,
    /// Android: the loudest of each 50 ms of the file, for `level`, read
    /// from the file on a thread of its own so opening does not wait for it.
    #[cfg(target_os = "android")]
    peaks: std::sync::Arc<std::sync::Mutex<Vec<f32>>>,
}

impl Default for Player {
    fn default() -> Self {
        Self::new()
    }
}

impl Player {
    pub fn new() -> Self {
        Self {
            #[cfg(not(target_os = "android"))]
            core: None,
            #[cfg(not(target_os = "android"))]
            stream: None,
            host_ms: AtomicU64::new(0),
            host_playing: AtomicBool::new(false),
            duration: 0,
            #[cfg(target_os = "android")]
            peaks: Default::default(),
        }
    }

    /// Opens a WAV. Err says why not; the screen keeps its mock timer.
    pub fn open(&mut self, path: &Path) -> Result<(), String> {
        self.close();
        if !super::enabled() {
            return Err("audio is off".into());
        }
        self.load(path)
    }

    #[cfg(target_os = "android")]
    fn load(&mut self, path: &Path) -> Result<(), String> {
        // The levels come from the file, the sound from the activity's
        // MediaPlayer, which also plays what is not a WAV (an imported MP3,
        // M4A...): that has no levels.
        // Reading the whole file took long enough to hold up the first tap,
        // so it happens on a thread; `level` is 0 until it is done.
        let peaks = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        self.peaks = peaks.clone();
        let file = path.to_path_buf();
        std::thread::spawn(move || {
            let Ok(w) = super::wav::read(&file) else { return };
            let step = (w.rate as usize * w.channels as usize / 20).max(1);
            let p: Vec<f32> = w
                .samples
                .chunks(step)
                .map(|c| (c.iter().map(|&s| (s as i32).abs()).max().unwrap_or(0) as f32 / 32768.0 * 2.5).min(1.0))
                .collect();
            if let Ok(mut out) = peaks.lock() {
                *out = p;
            }
        });
        if !path.is_file() {
            return Err("no such file".into());
        }
        super::bridge::play_open(&path.to_string_lossy());
        // Open from now on; a length not in the file's header comes with the player's answer.
        self.duration = super::wav::duration_ms(path).filter(|&ms| ms > 0).unwrap_or(u32::MAX);
        Ok(())
    }

    #[cfg(not(target_os = "android"))]
    fn load(&mut self, path: &Path) -> Result<(), String> {
        use cpal::SampleFormat;
        use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
        let w = super::wav::read(path)?;
        self.duration = w.duration_ms();
        let ch = w.channels as usize;
        let mono: Vec<f32> = w
            .samples
            .chunks(ch)
            .map(|f| f.iter().map(|&s| s as f32 / 32768.0).sum::<f32>() / ch as f32)
            .collect();
        let core = Arc::new(Core {
            mono,
            rate: w.rate,
            pos: AtomicU64::new(0f64.to_bits()),
            playing: AtomicBool::new(false),
            level: AtomicU32::new(0),
        });
        let device = cpal::default_host().default_output_device().ok_or("no speaker")?;
        let config = device.default_output_config().map_err(|e| e.to_string())?;
        let (out_rate, channels) = (config.sample_rate() as f64, config.channels() as usize);
        let step = core.rate as f64 / out_rate;
        let c = core.clone();
        macro_rules! build {
            ($t:ty) => {
                device.build_output_stream(
                    config.clone().into(),
                    move |data: &mut [$t], _: &_| {
                        use cpal::Sample;
                        let playing = c.playing.load(Ordering::Relaxed);
                        let mut pos = f64::from_bits(c.pos.load(Ordering::Relaxed));
                        let mut peak = 0.0f32;
                        for frame in data.chunks_mut(channels) {
                            let mut v = 0.0f32;
                            if playing && (pos as usize) < c.mono.len() {
                                let i = pos as usize;
                                let f = (pos - i as f64) as f32;
                                let a = c.mono[i];
                                let b = c.mono.get(i + 1).copied().unwrap_or(a);
                                v = a + (b - a) * f;
                                pos += step;
                                peak = peak.max(v.abs());
                            }
                            for s in frame.iter_mut() {
                                *s = <$t>::from_sample(v);
                            }
                        }
                        c.level.store(peak.to_bits(), Ordering::Relaxed);
                        if playing && pos as usize >= c.mono.len() {
                            c.playing.store(false, Ordering::Relaxed);
                            pos = c.mono.len() as f64;
                        }
                        if playing {
                            c.pos.store(pos.to_bits(), Ordering::Relaxed);
                        }
                    },
                    |_| {},
                    None,
                )
            };
        }
        let stream = match config.sample_format() {
            SampleFormat::F32 => build!(f32),
            SampleFormat::I16 => build!(i16),
            SampleFormat::U16 => build!(u16),
            SampleFormat::I32 => build!(i32),
            f => return Err(format!("unsupported output format {f}")),
        }
        .map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;
        self.stream = Some(stream);
        self.core = Some(core);
        Ok(())
    }

    pub fn close(&mut self) {
        #[cfg(not(target_os = "android"))]
        {
            self.stream = None;
            self.core = None;
        }
        #[cfg(target_os = "android")]
        if self.duration > 0 {
            super::bridge::ask("play-close", &[]);
            super::bridge::play_set(0, false);
            self.peaks = Default::default();
        }
        self.duration = 0;
        self.host_playing.store(false, Ordering::Relaxed);
    }

    /// Something is open.
    pub fn is_open(&self) -> bool {
        #[cfg(not(target_os = "android"))]
        return self.core.is_some();
        #[cfg(target_os = "android")]
        return self.duration > 0;
    }

    pub fn play(&self) {
        #[cfg(not(target_os = "android"))]
        if let Some(c) = &self.core {
            // From the end, again from the start.
            if c.pos.load(Ordering::Relaxed) == (c.mono.len() as f64).to_bits() {
                c.pos.store(0f64.to_bits(), Ordering::Relaxed);
            }
            c.playing.store(true, Ordering::Relaxed);
        }
        #[cfg(target_os = "android")]
        if self.duration > 0 {
            let (ms, _) = super::bridge::play_state();
            super::bridge::play_set(if ms + 50 >= self.duration { 0 } else { ms }, true);
            super::bridge::ask("play-play", &[]);
        }
    }

    pub fn pause(&self) {
        #[cfg(not(target_os = "android"))]
        if let Some(c) = &self.core {
            c.playing.store(false, Ordering::Relaxed);
        }
        #[cfg(target_os = "android")]
        if self.duration > 0 {
            let (ms, _) = super::bridge::play_state();
            super::bridge::play_set(ms, false);
            super::bridge::ask("play-pause", &[]);
        }
    }

    pub fn seek_ms(&self, ms: u32) {
        #[cfg(not(target_os = "android"))]
        if let Some(c) = &self.core {
            let f = (ms as f64 / 1000.0 * c.rate as f64).min(c.mono.len() as f64);
            c.pos.store(f.to_bits(), Ordering::Relaxed);
        }
        #[cfg(target_os = "android")]
        if self.duration > 0 {
            let (_, playing) = super::bridge::play_state();
            super::bridge::play_set(ms.min(self.duration), playing);
            super::bridge::ask("play-seek", &[("ms", &ms.to_string())]);
        }
    }

    pub fn is_playing(&self) -> bool {
        #[cfg(not(target_os = "android"))]
        if let Some(c) = &self.core {
            return c.playing.load(Ordering::Relaxed);
        }
        if cfg!(target_os = "android") {
            return super::bridge::play_state().1;
        }
        self.host_playing.load(Ordering::Relaxed)
    }

    pub fn position_ms(&self) -> u32 {
        #[cfg(not(target_os = "android"))]
        if let Some(c) = &self.core {
            return (f64::from_bits(c.pos.load(Ordering::Relaxed)) * 1000.0 / c.rate as f64) as u32;
        }
        if cfg!(target_os = "android") {
            return super::bridge::play_state().0;
        }
        self.host_ms.load(Ordering::Relaxed) as u32
    }

    /// How loud it is now, 0 to 1 (0 when there is no output).
    pub fn level(&self) -> f32 {
        #[cfg(not(target_os = "android"))]
        if let Some(c) = &self.core {
            return f32::from_bits(c.level.load(Ordering::Relaxed));
        }
        #[cfg(target_os = "android")]
        {
            let (ms, playing) = super::bridge::play_state();
            if playing {
                // Never waits for the thread that reads the file.
                return self.peaks.try_lock().ok().and_then(|p| p.get(ms as usize / 50).copied()).unwrap_or(0.0);
            }
        }
        0.0
    }

    pub fn duration_ms(&self) -> u32 {
        #[cfg(target_os = "android")]
        if self.duration > 0 {
            let told = super::bridge::play_duration();
            if told > 0 {
                return told;
            }
        }
        if self.duration == u32::MAX { 0 } else { self.duration }
    }

    /// The host (Android) reports where its player is.
    pub fn set_host_state(&mut self, position_ms: u32, playing: bool, duration_ms: u32) {
        self.host_ms.store(position_ms as u64, Ordering::Relaxed);
        self.host_playing.store(playing, Ordering::Relaxed);
        self.duration = duration_ms;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn with_no_output_the_player_says_so() {
        let mut p = Player::new();
        assert!(p.open(Path::new("nope.wav")).is_err());
        assert!(!p.is_open() && !p.is_playing());
        assert_eq!(p.position_ms(), 0);
    }
}
