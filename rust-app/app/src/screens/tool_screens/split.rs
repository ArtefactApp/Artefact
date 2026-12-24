//! Split PDF: one file into several, a part for every page, every few pages,
//! or each top-level bookmark. The parts are saved beside the original.

use rust_glass::prelude::*;

use super::common::{self, file_card};
use super::export::choice_row;
use super::frame::{self, Action, Foot, Title};
use super::job::{self, Job};
use crate::kit::{rows, text};
use crate::mock::Data;
use crate::shell::Nav;

pub struct State {
    /// 0 single pages, 1 every few, 2 at the bookmarks.
    mode: usize,
    every: u32,
}

impl Default for State {
    fn default() -> Self {
        Self { mode: 0, every: 2 }
    }
}

/// How many files `every` pages a part makes.
fn parts(pages: u32, every: u32) -> u32 {
    pages.div_ceil(every.max(1))
}

fn files(n: u32) -> String {
    if n == 1 { "1 file".into() } else { format!("{n} files") }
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
    let pages = doc.pages.max(1);
    state.every = state.every.clamp(1, (pages.saturating_sub(1)).max(1));
    let busy = job.is_some();
    let action = Action { label: "Split", enabled: !busy && pages > 1, foot: Foot::Right };
    let out = frame::show(
        ctx,
        area,
        "tool split",
        Title::Large("Split PDF"),
        action,
        |_| {},
        |ui, _| {
            ui.space(6.0);
            file_card(ui, &doc);
            text::section_heading(ui, "How to split", false);
            let rows_text = [
                ("Every page on its own".to_string(), files(pages)),
                (format!("Every {} pages", state.every), files(parts(pages, state.every))),
                ("At the bookmarks".to_string(), "One file for each top-level bookmark".to_string()),
            ];
            rows::panel(ui, |ui, list| {
                for (i, (label, _)) in rows_text.iter().enumerate() {
                    let r = list.custom(ui, 50.0, ("split mode", i), rows::PAD);
                    choice_row(ui, &r, label, state.mode == i);
                    if r.clicked {
                        state.mode = i;
                        ui.ctx.haptic(Feel::Tick);
                    }
                }
            });
            let (_, about) = &rows_text[state.mode];
            ui.space(8.0);
            ui.styled_text(about, TextStyle::new(ui.ctx.theme.caption_size + 1.0), ui.surface.secondary_color());
            if state.mode == 1 {
                ui.space(8.0);
                let width = ui.available_width();
                let each = (width - 12.0) / 2.0;
                ui.horizontal(|ui| {
                    ui.spacing = 12.0;
                    if ui.add(Button::new("Fewer").width(each)).clicked() && state.every > 1 {
                        state.every -= 1;
                        ui.ctx.haptic(Feel::Tick);
                    }
                    if ui.add(Button::new("More").width(each)).clicked() && state.every + 1 < pages {
                        state.every += 1;
                        ui.ctx.haptic(Feel::Tick);
                    }
                });
            }
        },
    );
    if out.back && !busy {
        nav.back();
    }
    if out.action {
        let dir = job::out_dir(data.backend.as_ref(), doc.id);
        let mut args = serde_json::json!({ "out_dir": dir.to_string_lossy() });
        match state.mode {
            2 => args["bookmarks"] = true.into(),
            1 => args["every"] = state.every.into(),
            _ => args["every"] = 1.into(),
        }
        let ticket = data.backend.tool(doc.id, "doc_split", &args.to_string());
        let made = match state.mode {
            0 => pages,
            1 => parts(pages, state.every),
            _ => 0,
        };
        let done = if made > 0 { format!("Saved {}", files(made)) } else { "Saved the parts".to_string() };
        *job = Some(Job::ticket(ctx, "Splitting\u{2026}", ticket, Icon::Check, done));
    }
    if let Some(done) = job::show(ctx, job, data.backend.as_mut()) {
        if done.ok {
            data.backend.rescan();
            nav.back();
        }
        ctx.toast(Some(done.icon), done.message);
    }
}
