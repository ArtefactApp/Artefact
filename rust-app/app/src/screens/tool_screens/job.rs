//! A tool that is working: a panel with a spinner, what it is doing and a
//! bar that fills while a real backend [`Ticket`] runs off the UI thread.

use std::path::{Path, PathBuf};

use rust_glass::prelude::*;

use crate::backend::{Backend, DocId, Ticket};

/// Work in progress.
#[derive(Clone, Debug)]
pub struct Job {
    started: f64,
    /// "Compressing...", shown in the panel.
    busy: String,
    /// The message of the toast when it succeeds (fallback if no custom text).
    done: String,
    icon: Icon,
    /// The backend ticket being waited on (`None` for mock timer jobs).
    ticket: Option<Ticket>,
    /// Output path written by the tool, if any.
    pub output: Option<PathBuf>,
    /// Original file size (bytes) for compress-no-gain check.
    pub orig_bytes: Option<u64>,
    /// If true, delete `output` and say "already as small as it can be" when not smaller.
    pub check_smaller: bool,
    /// Seconds for fallback timer jobs (when `ticket` is `None`).
    seconds: f64,
    /// When it ended, while its panel closes.
    ended: Option<f64>,
    /// The result kept while the panel fades out, returned once on finish.
    finished: Option<Finished>,
}

/// What a finished job leaves behind.
#[derive(Clone, Debug)]
pub struct Finished {
    pub ok: bool,
    pub icon: Icon,
    pub message: String,
    pub output: Option<PathBuf>,
    pub raw: String,
}

impl Job {
    /// A real engine job driven by `ticket`.
    pub fn ticket(
        ctx: &Context,
        busy: impl Into<String>,
        ticket: Ticket,
        icon: Icon,
        done: impl Into<String>,
    ) -> Self {
        Self {
            started: ctx.time,
            busy: busy.into(),
            done: done.into(),
            icon,
            ticket: Some(ticket),
            output: None,
            orig_bytes: None,
            check_smaller: false,
            seconds: 1.0,
            ended: None,
            finished: None,
        }
    }

    /// Attaches the expected output path to a job.
    pub fn with_output(mut self, path: PathBuf) -> Self {
        self.output = Some(path);
        self
    }

    /// Marks this job as a compression check against `orig_bytes`.
    pub fn check_smaller(mut self, orig_bytes: u64) -> Self {
        self.orig_bytes = Some(orig_bytes);
        self.check_smaller = true;
        self
    }

    /// A timed fallback job (used only when no engine ticket is available).
    #[allow(dead_code)]
    pub fn new(
        ctx: &Context,
        busy: impl Into<String>,
        seconds: f64,
        icon: Icon,
        done: impl Into<String>,
    ) -> Self {
        Self {
            started: ctx.time,
            busy: busy.into(),
            done: done.into(),
            icon,
            ticket: None,
            output: None,
            orig_bytes: None,
            check_smaller: false,
            seconds,
            ended: None,
            finished: None,
        }
    }

    fn progress(&self, now: f64) -> f32 {
        if self.ended.is_some() {
            return 1.0;
        }
        let elapsed = (now - self.started).max(0.0);
        if self.ticket.is_some() {
            // Smooth asymptotic progress while the worker thread finishes.
            (1.0 - (-elapsed as f32 * 0.9).exp()).min(0.92)
        } else {
            let t = (elapsed / self.seconds).clamp(0.0, 1.0) as f32;
            t * t * (3.0 - 2.0 * t)
        }
    }
}

/// Shows the panel while `job` runs and returns what it left on the frame it
/// ends. Call it every frame, with the job the screen holds.
pub fn show(ctx: &mut Context, job: &mut Option<Job>, backend: &mut dyn Backend) -> Option<Finished> {
    let j = job.as_mut()?;
    let now = ctx.time;
    let mut out = None;

    if j.ended.is_none() {
        let done = if let Some(ticket) = j.ticket {
            backend.take_done(ticket)
        } else if j.progress(now) >= 1.0 {
            Some(Ok("{}".into()))
        } else {
            None
        };
        if let Some(res) = done {
            j.ended = Some(now);
            let fin = match res {
                Ok(raw) => {
                    if j.check_smaller
                        && let (Some(orig), Some(path)) = (j.orig_bytes, j.output.as_deref())
                        && let Ok(meta) = std::fs::metadata(path)
                        && meta.len() >= orig
                    {
                        let _ = std::fs::remove_file(path);
                        Finished {
                            ok: true,
                            icon: Icon::Info,
                            message: "This file is already as small as it can be.".into(),
                            output: None,
                            raw,
                        }
                    } else {
                        let msg = match j.output.as_deref().and_then(|p| std::fs::metadata(p).ok()) {
                            Some(meta) => {
                                let name = j
                                    .output
                                    .as_deref()
                                    .and_then(|p| p.file_name())
                                    .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                                let kb = ((meta.len() + 512) / 1024).max(1) as u32;
                                format!("Saved as {name} ({})", super::common::size_text(kb))
                            }
                            None => j.done.clone(),
                        };
                        Finished { ok: true, icon: j.icon, message: msg, output: j.output.clone(), raw }
                    }
                }
                Err(e) => {
                    ctx.haptic(Feel::Reject);
                    Finished { ok: false, icon: Icon::Warning, message: e.to_string(), output: None, raw: String::new() }
                }
            };
            j.finished = Some(fin.clone());
            out = Some(fin);
        }
    }

    let p = j.progress(now);
    let mut open = j.ended.is_none();
    let busy = j.busy.clone();
    modal(ctx, Id::new("tool job"), &mut open, 280.0, |ui| {
        ui.spacing = 14.0;
        ui.horizontal(|ui| {
            ui.spacing = 14.0;
            ui.spinner();
            ui.strong(&busy);
        });
        ui.progress(p);
    });
    // The panel leaves on its spring before the job is dropped.
    match j.ended {
        Some(t) if now - t > 0.5 => *job = None,
        _ => ctx.request_repaint(),
    }
    out
}

/// Directory to write tool output next to `doc`, falling back to temp dir.
pub fn out_dir(be: &dyn Backend, doc: DocId) -> PathBuf {
    be.path(doc)
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(std::env::temp_dir)
}

/// Sanitises a filename stem and returns a path in `dir` that does not exist yet.
pub fn free_path(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let clean: String = stem
        .trim()
        .chars()
        .map(|c| if r#"\/:*?"<>|"#.contains(c) { '_' } else { c })
        .collect();
    let clean = if clean.is_empty() { "Document" } else { clean.as_str() };
    let first = dir.join(format!("{clean}.{ext}"));
    if !first.exists() {
        return first;
    }
    for n in 2..1000 {
        let cand = dir.join(format!("{clean} ({n}).{ext}"));
        if !cand.exists() {
            return cand;
        }
    }
    first
}
