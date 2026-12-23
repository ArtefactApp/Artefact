//! A tool that is working: a panel with a spinner, what it is doing and a
//! bar that fills. There is no backend yet, so the work is a few seconds of
//! made up progress, then the result as a toast.

use rust_glass::prelude::*;

/// Work in progress.
#[derive(Clone, Debug)]
pub struct Job {
    started: f64,
    seconds: f64,
    /// "Compressing...", shown in the panel.
    busy: String,
    /// The message of the toast when it is done.
    done: String,
    icon: Icon,
    /// When it ended, while its panel closes.
    ended: Option<f64>,
}

/// What a finished job leaves behind: the toast to show.
pub struct Finished {
    pub icon: Icon,
    pub message: String,
}

impl Job {
    pub fn new(
        ctx: &Context,
        busy: impl Into<String>,
        seconds: f64,
        icon: Icon,
        done: impl Into<String>,
    ) -> Self {
        Self { started: ctx.time, seconds, busy: busy.into(), done: done.into(), icon, ended: None }
    }

    /// How far along the job is, from 0 to 1. It speeds up and slows down as
    /// real work does.
    fn progress(&self, now: f64) -> f32 {
        let t = ((now - self.started) / self.seconds).clamp(0.0, 1.0) as f32;
        t * t * (3.0 - 2.0 * t)
    }
}

/// Shows the panel while `job` runs and returns what it left in the frame it
/// ends. Call it every frame, with the job the screen holds.
pub fn show(ctx: &mut Context, job: &mut Option<Job>) -> Option<Finished> {
    let j = job.as_mut()?;
    let now = ctx.time;
    let mut finished = None;
    let p = j.progress(now);
    if p >= 1.0 && j.ended.is_none() {
        j.ended = Some(now);
        finished = Some(Finished { icon: j.icon, message: j.done.clone() });
    }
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
    finished
}
