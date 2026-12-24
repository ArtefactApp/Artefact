//! Compress PDF: one of three levels, then a smaller copy in Downloads.

use rust_glass::prelude::*;

use super::common::{self, file_card, note_card};
use super::frame::{self, Action, Foot, Title};
use super::job::{self, Job};
use crate::kit::text;
use crate::mock::Data;
use crate::shell::Nav;

/// The levels: name, what it does, and how small the copy gets (the mock's
/// guess).
const LEVELS: [(&str, &str, f32); 3] = [
    ("High compression", "Smallest file, images softer", 0.30),
    ("Medium compression", "Balanced file size and quality", 0.55),
    ("Low compression", "Bigger file, images sharpest", 0.80),
];

pub struct State {
    pub level: usize,
}

impl Default for State {
    fn default() -> Self {
        Self { level: 1 }
    }
}

pub fn show(
    state: &mut State,
    job: &mut Option<Job>,
    ctx: &mut Context,
    area: Rect,
    nav: &mut Nav,
    data: &mut Data,
) {
    let Some(doc) = common::picked(data).cloned() else { return };
    let busy = job.is_some();
    let action = Action { label: "Compress", enabled: !busy, foot: Foot::Right };
    let out = frame::show(
        ctx,
        area,
        "tool compress",
        Title::Large("Compress PDF"),
        action,
        |_| {},
        |ui, _| {
            ui.space(6.0);
            file_card(ui, &doc);
            text::section_heading(ui, "Compression level", false);
            let width = ui.available_width();
            ui.add(Segmented::new(&mut state.level, &["High", "Medium", "Low"]).width(width));
            ui.space(4.0);
            let (name, about, _) = LEVELS[state.level.min(2)];
            note_card(ui, "compress level", name, about);
        },
    );
    if out.back && !busy {
        nav.back();
    }
    if out.action {
        let (ppi, above, quality) = match state.level.min(2) {
            0 => (72, 108, 40),
            2 => (300, 450, 80),
            _ => (150, 225, 60),
        };
        let dir = job::out_dir(data.backend.as_ref(), doc.id);
        let path = job::free_path(&dir, &format!("{}_compressed", doc.title()), "pdf");
        let orig_bytes = data
            .backend
            .path(doc.id)
            .and_then(|p| std::fs::metadata(p).ok())
            .map(|m| m.len())
            .unwrap_or(doc.size_kb as u64 * 1024);
        let args = serde_json::json!({
            "path": path.to_string_lossy(),
            "color": { "downsample": true, "ppi": ppi, "above_ppi": above, "compression": "jpeg", "quality": quality },
            "gray": { "downsample": true, "ppi": ppi, "above_ppi": above, "compression": "jpeg", "quality": quality },
            "discard_thumbnails": true,
            "remove_unreferenced_dests": true,
        });
        let ticket = data.backend.tool(doc.id, "doc_optimize", &args.to_string());
        let kb = (doc.size_kb as f32 * LEVELS[state.level.min(2)].2) as u32;
        let done =
            format!("Saved as {}_compressed.pdf ({})", doc.title(), common::size_text(kb));
        *job = Some(
            Job::ticket(ctx, "Compressing\u{2026}", ticket, Icon::Check, done)
                .with_output(path)
                .check_smaller(orig_bytes),
        );
    }
    if let Some(done) = job::show(ctx, job, data.backend.as_mut()) {
        if let Some(path) = done.output.as_deref()
            && path.exists()
        {
            let _ = data.backend.add_path(path);
            data.backend.rescan();
        }
        if done.ok {
            nav.back();
        }
        ctx.toast(Some(done.icon), done.message);
    }
}
