//! A tiny WAV reader and writer: 16-bit PCM only, which is all the app makes
//! and all the engine's sound annotation takes.

use std::io::Write;
use std::path::Path;

/// The sample rate of recordings.
pub const RATE: u32 = 16_000;

/// A decoded WAV: interleaved 16-bit samples.
pub struct Wav {
    pub rate: u32,
    pub channels: u16,
    pub samples: Vec<i16>,
}

impl Wav {
    pub fn frames(&self) -> usize {
        self.samples.len() / self.channels.max(1) as usize
    }
    pub fn duration_ms(&self) -> u32 {
        (self.frames() as u64 * 1000 / self.rate.max(1) as u64) as u32
    }
}

/// Writes 16 kHz mono 16-bit PCM.
pub fn write(path: &Path, samples: &[i16]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut out = std::io::BufWriter::new(std::fs::File::create(path)?);
    let bytes = (samples.len() * 2) as u32;
    out.write_all(b"RIFF")?;
    out.write_all(&(36 + bytes).to_le_bytes())?;
    out.write_all(b"WAVEfmt ")?;
    out.write_all(&16u32.to_le_bytes())?;
    out.write_all(&1u16.to_le_bytes())?; // PCM
    out.write_all(&1u16.to_le_bytes())?; // mono
    out.write_all(&RATE.to_le_bytes())?;
    out.write_all(&(RATE * 2).to_le_bytes())?;
    out.write_all(&2u16.to_le_bytes())?;
    out.write_all(&16u16.to_le_bytes())?;
    out.write_all(b"data")?;
    out.write_all(&bytes.to_le_bytes())?;
    for s in samples {
        out.write_all(&s.to_le_bytes())?;
    }
    out.flush()
}

/// How long a PCM WAV plays, from its chunk headers alone (no samples read).
pub fn duration_ms(path: &Path) -> Option<u32> {
    use std::io::{Read as _, Seek as _, SeekFrom};
    let mut f = std::fs::File::open(path).ok()?;
    let size = f.metadata().ok()?.len();
    let mut head = [0u8; 12];
    f.read_exact(&mut head).ok()?;
    if &head[0..4] != b"RIFF" || &head[8..12] != b"WAVE" {
        return None;
    }
    let mut per_second = 0u64;
    loop {
        let mut chunk = [0u8; 8];
        f.read_exact(&mut chunk).ok()?;
        let len = u64::from(u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]));
        let at = f.stream_position().ok()?;
        if &chunk[0..4] == b"fmt " && len >= 16 {
            let mut fmt = [0u8; 16];
            f.read_exact(&mut fmt).ok()?;
            per_second = u64::from(u32::from_le_bytes([fmt[8], fmt[9], fmt[10], fmt[11]]));
        } else if &chunk[0..4] == b"data" {
            let bytes = len.min(size.saturating_sub(at));
            return (per_second > 0).then(|| (bytes * 1000 / per_second) as u32);
        }
        f.seek(SeekFrom::Start(at + len + (len & 1))).ok()?;
    }
}

/// Reads a 16-bit PCM WAV.
pub fn read(path: &Path) -> Result<Wav, String> {
    let b = std::fs::read(path).map_err(|e| e.to_string())?;
    if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return Err("not a WAV file".into());
    }
    let (mut rate, mut channels, mut bits, mut format) = (0u32, 0u16, 0u16, 0u16);
    let mut i = 12;
    while i + 8 <= b.len() {
        let id = &b[i..i + 4];
        let len = u32::from_le_bytes([b[i + 4], b[i + 5], b[i + 6], b[i + 7]]) as usize;
        let body = i + 8;
        let end = (body + len).min(b.len());
        if id == b"fmt " && end - body >= 16 {
            format = u16::from_le_bytes([b[body], b[body + 1]]);
            channels = u16::from_le_bytes([b[body + 2], b[body + 3]]);
            rate = u32::from_le_bytes([b[body + 4], b[body + 5], b[body + 6], b[body + 7]]);
            bits = u16::from_le_bytes([b[body + 14], b[body + 15]]);
        } else if id == b"data" {
            if format != 1 || bits != 16 || channels == 0 || rate == 0 {
                return Err("only 16-bit PCM WAV is supported".into());
            }
            let samples = b[body..end].as_chunks::<2>().0.iter().map(|c| i16::from_le_bytes(*c)).collect();
            return Ok(Wav { rate, channels, samples });
        }
        i = body + len + (len & 1);
    }
    Err("no audio in the file".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wav_round_trips() {
        let path = std::env::temp_dir().join("artefact-voice-test.wav");
        let s: Vec<i16> = (0..1600).map(|i| (i * 7) as i16).collect();
        write(&path, &s).unwrap();
        let w = read(&path).unwrap();
        assert_eq!((w.rate, w.channels, w.duration_ms()), (RATE, 1, 100));
        assert_eq!(w.samples, s);
        let _ = std::fs::remove_file(path);
    }
}
