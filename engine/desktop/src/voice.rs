//! Voice notes: record from the microphone (cpal) to a WAV, play back with the system player.
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use iced::Task;

use crate::store::{self, Kind, Note};
use crate::{App, Msg};

pub struct Recorder {
    stream: cpal::Stream,
    samples: Arc<Mutex<Vec<f32>>>,
    rate: u32,
    channels: u16,
    started: std::time::Instant,
}

fn write_wav(path: &std::path::Path, mono: &[i16], rate: u32) -> std::io::Result<()> {
    use std::io::Write;
    let mut f = std::io::BufWriter::new(std::fs::File::create(path)?);
    let data_len = (mono.len() * 2) as u32;
    f.write_all(b"RIFF")?;
    f.write_all(&(36 + data_len).to_le_bytes())?;
    f.write_all(b"WAVEfmt ")?;
    f.write_all(&16u32.to_le_bytes())?;
    f.write_all(&1u16.to_le_bytes())?;
    f.write_all(&1u16.to_le_bytes())?;
    f.write_all(&rate.to_le_bytes())?;
    f.write_all(&(rate * 2).to_le_bytes())?;
    f.write_all(&2u16.to_le_bytes())?;
    f.write_all(&16u16.to_le_bytes())?;
    f.write_all(b"data")?;
    f.write_all(&data_len.to_le_bytes())?;
    for s in mono { f.write_all(&s.to_le_bytes())?; }
    Ok(())
}

impl App {
    pub fn rec_toggle(&mut self) -> Task<Msg> {
        if let Some(r) = self.rec.take() { return self.finish_recording(r); }
        let host = cpal::default_host();
        let Some(dev) = host.default_input_device() else { self.toast = Some("No microphone found".into()); return Task::none() };
        let Ok(cfg) = dev.default_input_config() else { self.toast = Some("The microphone can't be used".into()); return Task::none() };
        let samples = Arc::new(Mutex::new(Vec::<f32>::new()));
        let (s2, channels, rate) = (samples.clone(), cfg.channels(), cfg.sample_rate().0);
        let err = |e| eprintln!("mic: {e}");
        let stream = match cfg.sample_format() {
            cpal::SampleFormat::F32 => dev.build_input_stream(&cfg.clone().into(), move |d: &[f32], _| { if let Ok(mut v) = s2.lock() { v.extend_from_slice(d); } }, err, None),
            cpal::SampleFormat::I16 => dev.build_input_stream(&cfg.clone().into(), move |d: &[i16], _| { if let Ok(mut v) = s2.lock() { v.extend(d.iter().map(|x| *x as f32 / 32768.0)); } }, err, None),
            _ => { self.toast = Some("Unsupported microphone format".into()); return Task::none(); }
        };
        match stream {
            Ok(stream) => match stream.play() {
                Ok(_) => { self.rec = Some(Recorder { stream, samples, rate, channels, started: std::time::Instant::now() }); self.toast = Some("Recording… tap the mic again to stop".into()); }
                Err(e) => self.toast = Some(format!("Couldn't start recording: {e}")),
            },
            Err(e) => self.toast = Some(format!("Couldn't start recording: {e}")),
        }
        Task::none()
    }

    fn finish_recording(&mut self, r: Recorder) -> Task<Msg> {
        drop(r.stream);
        let raw = r.samples.lock().map(|v| v.clone()).unwrap_or_default();
        let ch = r.channels.max(1) as usize;
        let mono: Vec<i16> = raw.chunks(ch).map(|c| (c.iter().sum::<f32>() / c.len() as f32 * 32767.0).clamp(-32768.0, 32767.0) as i16).collect();
        if mono.len() < (r.rate as usize) / 5 { self.toast = Some("That was too short".into()); return Task::none(); }
        let name = format!("{}.wav", store::new_id());
        if write_wav(&store::media_dir().join(&name), &mono, r.rate).is_err() { self.toast = Some("Couldn't save the recording".into()); return Task::none(); }
        let bins = 40;
        let per = (mono.len() / bins).max(1);
        let mut wave: Vec<f32> = mono.chunks(per).take(bins).map(|c| (c.iter().map(|s| (*s as f32).abs()).sum::<f32>() / c.len() as f32 / 6000.0).min(1.0)).collect();
        let peak = wave.iter().cloned().fold(0.01, f32::max);
        for w in wave.iter_mut() { *w = (*w / peak).max(0.08); }
        let mut n = Note::new(Kind::Voice);
        n.audio = Some(name);
        n.duration_ms = r.started.elapsed().as_millis() as u64;
        n.wave = wave;
        n.title = format!("Voice note {}", store::human_date(store::now_ms()));
        self.store.notes.push(n);
        self.store.save_notes();
        self.toast = Some("Voice note saved".into());
        Task::none()
    }

    pub fn play_voice(&mut self, id: String) -> Task<Msg> {
        if let Some((cur, mut child)) = self.playing.take() {
            let _ = child.kill();
            if cur == id { return Task::none(); }
        }
        let Some(audio) = self.store.note(&id).and_then(|n| n.audio.clone()) else { return Task::none() };
        if let Ok(child) = std::process::Command::new("afplay").arg(store::media_dir().join(audio)).spawn() { self.playing = Some((id, child)); }
        Task::none()
    }

    pub fn is_playing(&self, id: &str) -> bool {
        self.playing.as_ref().map(|(p, _)| p == id).unwrap_or(false)
    }
}
