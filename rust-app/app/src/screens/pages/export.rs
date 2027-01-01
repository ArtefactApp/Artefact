//! Pages as pictures: the ticked pages drawn one at a time at 200 dpi by the
//! backend, each handed to a worker thread that encodes it (JPEG at 90 on
//! white, or PNG) and writes it to a folder, so neither the drawing nor the
//! encoding is ever on the frame. Only one page is held at a time.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

use crate::backend::{Backend, DocInfo, Image, ThumbKey};
use crate::mock::DocId;

/// The picture format of an export.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Format {
    #[default]
    Jpeg,
    Png,
}

impl Format {
    pub fn extension(self) -> &'static str {
        match self {
            Format::Jpeg => "jpg",
            Format::Png => "png",
        }
    }
}

/// How the export ended.
#[derive(Debug)]
pub enum Outcome {
    Done { files: Vec<PathBuf>, share: bool },
    Failed(String),
}

/// The 200 dpi of Kotlin's export, in pixels per point.
const SCALE: f32 = 200.0 / 72.0;

struct Job {
    doc: DocId,
    pages: Vec<u32>,
    /// The page being drawn, as an index into `pages`.
    next: usize,
    asked: Option<ThumbKey>,
    generation: u64,
    share: bool,
    send: Option<Sender<(usize, Image)>>,
    results: Receiver<Result<PathBuf, String>>,
    written: Vec<PathBuf>,
    failed: Option<String>,
}

/// The export in progress, if any.
#[derive(Default)]
pub struct Export {
    job: Option<Job>,
}

impl Export {
    pub fn active(&self) -> bool {
        self.job.is_some()
    }

    /// How far it is: the page being saved (1-based) and how many there are.
    pub fn progress(&self) -> Option<(usize, usize)> {
        let j = self.job.as_ref()?;
        Some(((j.written.len() + 1).min(j.pages.len()), j.pages.len()))
    }

    /// Starts saving `pages` of `doc` as pictures in `dir`, named after
    /// `title`.
    #[allow(clippy::too_many_arguments)]
    pub fn start(
        &mut self,
        doc: DocId,
        generation: u64,
        pages: Vec<u32>,
        format: Format,
        share: bool,
        title: &str,
        dir: PathBuf,
        wake: Option<Arc<dyn Fn() + Send + Sync>>,
    ) {
        let (send, recv) = channel::<(usize, Image)>();
        let (done, results) = channel();
        let numbers = pages.clone();
        let title = clean(title);
        std::thread::Builder::new()
            .name("pages export".into())
            .spawn(move || {
                rust_glass::worker_thread();
                for (i, image) in recv {
                    let n = numbers.get(i).map_or(i + 1, |p| *p as usize + 1);
                    let path = dir.join(format!("{title}_{n}.{}", format.extension()));
                    let r = write(&dir, &path, &image, format).map(|_| path);
                    let _ = done.send(r);
                    if let Some(w) = &wake {
                        w();
                    }
                }
            })
            .ok();
        self.job = Some(Job {
            doc,
            pages,
            next: 0,
            asked: None,
            generation,
            share,
            send: Some(send),
            results,
            written: Vec::new(),
            failed: None,
        });
    }

    /// Gives the export a picture the backend finished, if it is its own.
    /// Returns whether it was.
    pub fn accept(&mut self, key: &ThumbKey, image: &Result<Image, crate::backend::BackendError>) -> bool {
        let Some(j) = &mut self.job else { return false };
        if j.asked != Some(*key) {
            return false;
        }
        j.asked = None;
        match image {
            Ok(img) => {
                if let Some(s) = &j.send {
                    let _ = s.send((j.next, img.clone()));
                }
                j.next += 1;
            }
            Err(e) => j.failed = Some(e.to_string()),
        }
        true
    }

    /// One frame: asks for the next page, collects what was written.
    /// Returns the outcome once it is over.
    pub fn step(&mut self, backend: &mut dyn Backend, info: &DocInfo) -> Option<Outcome> {
        let j = self.job.as_mut()?;
        while let Ok(r) = j.results.try_recv() {
            match r {
                Ok(p) => j.written.push(p),
                Err(e) => j.failed = Some(e),
            }
        }
        if let Some(e) = j.failed.take() {
            self.job = None;
            return Some(Outcome::Failed(e));
        }
        if j.generation != info.generation {
            self.job = None;
            return Some(Outcome::Failed("The document changed.".into()));
        }
        if j.written.len() == j.pages.len() {
            let done = Outcome::Done { files: std::mem::take(&mut j.written), share: j.share };
            self.job = None;
            return Some(done);
        }
        if j.asked.is_none() && j.next < j.pages.len() {
            let page = j.pages[j.next];
            let Some(p) = info.pages.get(page as usize) else {
                self.job = None;
                return Some(Outcome::Failed("That page is not there.".into()));
            };
            let max_side = (p.width.max(p.height) * SCALE).ceil().max(64.0) as u32;
            let key = ThumbKey { page, max_side, generation: j.generation };
            backend.request_thumbnails(j.doc, &[key]);
            j.asked = Some(key);
        }
        None
    }
}

/// A file name part: nothing a file system minds.
fn clean(title: &str) -> String {
    let s: String = title.chars().map(|c| if "\\/:*?\"<>|".contains(c) { ' ' } else { c }).collect();
    let s = s.trim();
    if s.is_empty() { "Pages".into() } else { s.to_string() }
}

/// Writes one picture.
fn write(dir: &Path, path: &Path, image: &Image, format: Format) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let (w, h) = (image.width, image.height);
    match format {
        Format::Png => {
            image::save_buffer(path, &image.rgba, w, h, image::ColorType::Rgba8).map_err(|e| e.to_string())
        }
        Format::Jpeg => {
            // On white: the page is opaque, but a clear pixel would be black.
            let mut rgb = Vec::with_capacity((w * h * 3) as usize);
            for px in image.rgba.as_chunks::<4>().0 {
                let a = px[3] as u32;
                for c in &px[..3] {
                    rgb.push(((*c as u32 * a + 255 * (255 - a)) / 255) as u8);
                }
            }
            let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
            let mut out = std::io::BufWriter::new(file);
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 90)
                .encode(&rgb, w, h, image::ExtendedColorType::Rgb8)
                .map_err(|e| e.to_string())
        }
    }
}

/// Where pictures go: the Pictures folder, in a folder of the app's own.
pub fn pictures_dir() -> PathBuf {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from);
    match home {
        Some(h) if !cfg!(target_os = "android") => h.join("Pictures").join("Artefact"),
        _ => std::env::temp_dir().join("Artefact").join("Pictures"),
    }
}
