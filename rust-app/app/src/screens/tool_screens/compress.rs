//! Compress PDF: one of three levels, then a smaller copy in Downloads.

use rust_glass::prelude::*;

use super::common::{self, Card, file_card, note_card};
use super::deliver;
use super::frame::{self, Action, Foot, Title};
use super::job::{self, Job};
use crate::kit::text;
use crate::mock::{Data, Document};
use crate::shell::Nav;

/// The levels: name and what it does.
const LEVELS: [(&str, &str); 3] = [
    ("High compression", "Smallest file, images softer"),
    ("Medium compression", "Balanced file size and quality"),
    ("Low compression", "Bigger file, images sharpest"),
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
    doc: &Document,
    card: &Card,
) {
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
            file_card(ui, card);
            text::section_heading(ui, "Compression level", false);
            let width = ui.available_width();
            ui.add(Segmented::new(&mut state.level, &["High", "Medium", "Low"]).width(width));
            ui.space(4.0);
            let (name, about) = LEVELS[state.level.min(2)];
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
        let path = deliver::out_path(data, &format!("{}_compressed", doc.title()), "pdf");
        let orig_bytes = common::bytes_of(data, doc);
        let args = serde_json::json!({
            "path": path.to_string_lossy(),
            "color": { "downsample": true, "ppi": ppi, "above_ppi": above, "compression": "jpeg", "quality": quality },
            "gray": { "downsample": true, "ppi": ppi, "above_ppi": above, "compression": "jpeg", "quality": quality },
            "discard_thumbnails": true,
            "remove_unreferenced_dests": true,
        });
        let ticket = data.backend.tool(doc.id, "doc_optimize", &args.to_string());
        let done = format!("Saved as {}_compressed.pdf in Downloads", doc.title());
        *job = Some(
            Job::ticket(ctx, "Compressing\u{2026}", ticket, Icon::Check, done)
                .with_output(path)
                .check_smaller(orig_bytes),
        );
    }
    if let Some(done) = job::show(ctx, job, data.backend.as_mut()) {
        if done.ok {
            nav.back();
        }
        match done.output.as_deref().filter(|p| p.is_file()) {
            Some(path) => {
                deliver::file(ctx, data, path);
            }
            None => ctx.toast(Some(done.icon), done.message),
        }
    }
}
