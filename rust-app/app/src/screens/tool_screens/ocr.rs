//! Recognize text (OCR): makes scanned pages searchable and selectable via
//! the engine's `ocr_recognize` tool.

use rust_glass::prelude::*;

use super::common::{self, file_card, note_card};
use super::frame::{self, Action, Foot, Title};
use super::job::{self, Job};
use crate::mock::Data;
use crate::shell::Nav;

#[derive(Default)]
pub struct State {
    pub skip_text_pages: bool,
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
    let action = Action { label: "Recognize text", enabled: !busy, foot: Foot::Wide };
    let skip = &mut state.skip_text_pages;
    let out = frame::show(
        ctx,
        area,
        "tool ocr",
        Title::Large("Recognize text"),
        action,
        |_| {},
        |ui, _| {
            ui.space(6.0);
            file_card(ui, &doc);
            ui.space(6.0);
            note_card(
                ui,
                "ocr about",
                "Searchable PDF",
                "Reads words on scanned pages and adds an invisible text layer so you can search, copy, and mark them up.",
            );
            ui.space(6.0);
            ui.add(Toggle::new(skip).label("Skip pages that already have text"));
        },
    );
    if out.back && !busy {
        nav.back();
    }
    if out.action {
        let args = serde_json::json!({ "skip_text_pages": state.skip_text_pages });
        let ticket = data.backend.tool(doc.id, "ocr_recognize", &args.to_string());
        *job = Some(Job::ticket(ctx, "Recognizing text\u{2026}", ticket, Icon::Check, "Text recognized"));
    }
    if let Some(done) = job::show(ctx, job, data.backend.as_mut()) {
        if done.ok {
            nav.back();
        }
        ctx.toast(Some(done.icon), done.message);
    }
}
