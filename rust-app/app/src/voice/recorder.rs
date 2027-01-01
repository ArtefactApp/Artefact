//! The microphone to a 16 kHz mono 16-bit WAV.
//!
//! Desktop: `cpal`. The input is mixed to mono and resampled to 16 kHz as it
//! arrives; the file is written when it stops. 30 minutes at most.
//!
//! # Android hooks (for the host agent; the `cfg(target_os = "android")` stub reports no microphone)
//!
//! Implement with `android.media.AudioRecord` (`RECORD_AUDIO` permission
//! requested first; denied means `start` returns Err and the mock stays):
//!
//! - `recStart() -> bool`: `AudioRecord(MIC, 16000, CHANNEL_IN_MONO, ENCODING_PCM_16BIT, buf)`,
//!   `startRecording()`, a thread reading shorts.
//! - `recPush(samples: short[], n)` into Rust (JNI) for each read:
//!   [`Recorder::push_host_samples`] (16 kHz mono; it computes the level and
//!   enforces the cap).
//! - `recStop()` / `recCancel()`: `stop()` and `release()`.
//!
//! Rust then writes the WAV under [`super::dir`] (the host calls
//! [`super::set_dir`] with `filesDir/voice` at start-up).

use std::path::PathBuf;

use super::wav::{self, RATE};

/// The longest recording.
pub const MAX_MS: u32 = 30 * 60 * 1000;
/// One waveform bar is this long.
pub const BAR_MS: u32 = 50;

/// A finished recording.
#[derive(Clone, Debug)]
pub struct Recorded {
    pub path: PathBuf,
    pub ms: u32,
    /// One level (0 to 1) per [`BAR_MS`], for drawing the waveform.
    pub levels: Vec<f32>,
}

#[derive(Default)]
struct Shared {
    samples: Vec<i16>,
    /// Peak since the last `level()` call.
    peak: f32,
    /// Levels per bar, and the running peak of the bar in progress.
    bars: Vec<f32>,
    bar_peak: f32,
    bar_n: u32,
    paused: bool,
    failed: bool,
}

impl Shared {
    fn push(&mut self, s: i16) {
        if self.paused || self.samples.len() as u32 >= MAX_MS / 1000 * RATE {
            return;
        }
        self.samples.push(s);
        let a = (s as f32 / 32768.0).abs();
        self.peak = self.peak.max(a);
        self.bar_peak = self.bar_peak.max(a);
        self.bar_n += 1;
        if self.bar_n >= RATE * BAR_MS / 1000 {
            // A little gain so speech fills the bars.
            self.bars.push((self.bar_peak * 2.5).min(1.0).sqrt());
            self.bar_peak = 0.0;
            self.bar_n = 0;
        }
    }
}

pub struct Recorder {
    shared: std::sync::Arc<std::sync::Mutex<Shared>>,
    #[cfg(not(target_os = "android"))]
    stream: Option<cpal::Stream>,
    live: bool,
    seen_bars: usize,
}

impl Default for Recorder {
    fn default() -> Self {
        Self::new()
    }
}

/// Why the microphone did not record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    None,
    /// It could not start (another app has it, no device).
    Failed,
    /// The person said no to the permission.
    Denied,
    /// They said no before: the app explains first ("Use the microphone?").
    AskedBefore,
    /// Under 60 MB free where the recording goes.
    NoStorage,
}

impl Recorder {
    pub fn new() -> Self {
        Self {
            shared: Default::default(),
            #[cfg(not(target_os = "android"))]
            stream: None,
            live: false,
            seen_bars: 0,
        }
    }

    /// Starts recording. Err says why not (no microphone, no permission); the
    /// screen then keeps its mock.
    pub fn start(&mut self) -> Result<(), String> {
        self.cancel();
        if !super::enabled() {
            return Err("audio is off".into());
        }
        *self.shared.lock().unwrap() = Shared::default();
        self.seen_bars = 0;
        self.open()?;
        self.live = true;
        Ok(())
    }

    #[cfg(target_os = "android")]
    fn open(&mut self) -> Result<(), String> {
        // The activity asks for the permission first; a refusal comes back
        // as `failed()`, a moment later.
        super::bridge::rec_reset();
        super::bridge::ask("rec-start", &[]);
        Ok(())
    }

    #[cfg(not(target_os = "android"))]
    fn open(&mut self) -> Result<(), String> {
        use cpal::SampleFormat;
        use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
        let device = cpal::default_host().default_input_device().ok_or("no microphone")?;
        let config = device.default_input_config().map_err(|e| e.to_string())?;
        let (rate, channels) = (config.sample_rate() as f64, config.channels() as usize);
        let shared = self.shared.clone();
        let failed = self.shared.clone();
        let err = move |_| failed.lock().unwrap().failed = true;
        let mut resampler = Resampler::new(rate);
        macro_rules! build {
            ($t:ty) => {
                device.build_input_stream(
                    config.clone().into(),
                    move |data: &[$t], _: &_| {
                        use cpal::Sample;
                        let mut s = shared.lock().unwrap();
                        for frame in data.chunks(channels) {
                            let mono: f32 =
                                frame.iter().map(|&x| f32::from_sample(x)).sum::<f32>() / frame.len() as f32;
                            if let Some(o) = resampler.feed(mono) {
                                s.push((o.clamp(-1.0, 1.0) * 32767.0) as i16);
                            }
                        }
                    },
                    err,
                    None,
                )
            };
        }
        let stream = match config.sample_format() {
            SampleFormat::F32 => build!(f32),
            SampleFormat::I16 => build!(i16),
            SampleFormat::U16 => build!(u16),
            SampleFormat::I32 => build!(i32),
            f => return Err(format!("unsupported microphone format {f}")),
        }
        .map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;
        self.stream = Some(stream);
        Ok(())
    }

    /// The host feeds 16 kHz mono samples (Android).
    pub fn push_host_samples(&mut self, samples: &[i16]) {
        let mut s = self.shared.lock().unwrap();
        for &x in samples {
            s.push(x);
        }
    }

    /// Takes in what the activity's microphone sent (Android).
    fn pump(&self) {
        #[cfg(target_os = "android")]
        if self.live {
            let got = super::bridge::take_samples();
            if !got.is_empty() {
                let mut s = self.shared.lock().unwrap();
                for x in got {
                    s.push(x);
                }
            }
        }
    }

    pub fn is_recording(&self) -> bool {
        self.live
    }

    pub fn set_paused(&mut self, paused: bool) {
        self.pump();
        self.shared.lock().unwrap().paused = paused;
    }

    pub fn is_paused(&self) -> bool {
        self.shared.lock().unwrap().paused
    }

    /// The microphone stopped working.
    pub fn failed(&self) -> bool {
        #[cfg(target_os = "android")]
        if self.live && super::bridge::rec_failed() {
            return true;
        }
        self.shared.lock().unwrap().failed
    }

    /// Why the recording could not start or stopped, once [`Self::failed`].
    pub fn refusal(&self) -> Refusal {
        #[cfg(target_os = "android")]
        if self.live {
            return match super::bridge::rec_status() {
                -2 => Refusal::Denied,
                -3 => Refusal::AskedBefore,
                -4 => Refusal::NoStorage,
                s if s < 0 => Refusal::Failed,
                _ => Refusal::None,
            };
        }
        if self.shared.lock().unwrap().failed { Refusal::Failed } else { Refusal::None }
    }

    pub fn elapsed_ms(&self) -> u32 {
        self.pump();
        (self.shared.lock().unwrap().samples.len() as u64 * 1000 / RATE as u64) as u32
    }

    /// The 30 minutes are used up.
    pub fn capped(&self) -> bool {
        self.elapsed_ms() >= MAX_MS
    }

    /// The loudest it has been since the last call, 0 to 1 (the live waveform).
    pub fn level(&mut self) -> f32 {
        self.pump();
        let mut s = self.shared.lock().unwrap();
        std::mem::take(&mut s.peak)
    }

    /// The bars finished since the last call, for a live waveform.
    pub fn new_bars(&mut self) -> Vec<f32> {
        self.pump();
        let s = self.shared.lock().unwrap();
        let out = s.bars[self.seen_bars.min(s.bars.len())..].to_vec();
        drop(s);
        self.seen_bars += out.len();
        out
    }

    fn close(&mut self) {
        #[cfg(not(target_os = "android"))]
        {
            self.stream = None;
        }
        #[cfg(target_os = "android")]
        if self.live {
            // The last samples come in before the microphone is let go.
            self.pump();
            super::bridge::ask("rec-stop", &[]);
        }
        self.live = false;
    }

    /// Stops and writes the WAV; None when nothing was recorded or the write failed.
    pub fn stop(&mut self) -> Option<Recorded> {
        if !self.live {
            return None;
        }
        self.close();
        let mut s = self.shared.lock().unwrap();
        let samples = std::mem::take(&mut s.samples);
        let levels = std::mem::take(&mut s.bars);
        drop(s);
        if samples.is_empty() {
            return None;
        }
        let path = super::new_path();
        wav::write(&path, &samples).ok()?;
        Some(Recorded { path, ms: (samples.len() as u64 * 1000 / RATE as u64) as u32, levels })
    }

    /// Stops and throws it away.
    pub fn cancel(&mut self) {
        self.close();
        *self.shared.lock().unwrap() = Shared::default();
    }
}

/// Linear resampling to 16 kHz, one sample at a time.
#[cfg_attr(target_os = "android", allow(dead_code))]
struct Resampler {
    step: f64,
    pos: f64,
    last: f32,
}

impl Resampler {
    fn new(from: f64) -> Self {
        Self { step: from / RATE as f64, pos: 0.0, last: 0.0 }
    }

    /// Takes an input sample; gives an output sample when one falls in it.
    fn feed(&mut self, x: f32) -> Option<f32> {
        let out = if self.pos < 1.0 {
            let o = self.last + (x - self.last) * self.pos as f32;
            self.pos += self.step;
            Some(o)
        } else {
            None
        };
        self.pos -= 1.0;
        self.last = x;
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resampling_keeps_the_duration() {
        let mut r = Resampler::new(48_000.0);
        let n = (0..48_000).filter_map(|_| r.feed(0.5)).count();
        assert!((15_990..=16_010).contains(&n), "{n}");
    }

    #[test]
    fn no_microphone_means_an_error_and_the_mock_stays() {
        let mut r = Recorder::new();
        assert!(r.start().is_err());
        assert!(!r.is_recording());
        assert!(r.stop().is_none());
    }

    #[test]
    fn host_samples_make_bars_and_a_file() {
        let mut r = Recorder::new();
        r.live = true;
        r.push_host_samples(&vec![8000; 16_000]);
        assert_eq!(r.elapsed_ms(), 1000);
        assert_eq!(r.new_bars().len(), 20);
        let rec = r.stop().unwrap();
        assert_eq!(rec.ms, 1000);
        let _ = std::fs::remove_file(rec.path);
    }
}
