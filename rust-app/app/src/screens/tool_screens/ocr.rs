//! Recognize text (OCR): makes scanned pages searchable and selectable via
//! the engine's `ocr_recognize` tool.

use rust_glass::prelude::*;

use super::common::{Card, file_card, note_card};
use super::frame::{self, Action, Foot, Title};
use super::job::{self, Job};
use crate::mock::{Data, Document};
use crate::shell::Nav;

#[derive(Default)]
pub struct State {
    pub skip_text_pages: bool,
    /// The wave is on its way up: the file opens as it passes.
    reveal: bool,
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
    let action = Action { label: crate::i18n::tr("common_tool_recognize_text"), enabled: !busy, foot: Foot::Wide };
    let skip = &mut state.skip_text_pages;
    let out = frame::show(
        ctx,
        area,
        "tool ocr",
        Title::Large(crate::i18n::tr("common_tool_recognize_text")),
        action,
        |_| {},
        |ui, _| {
            ui.space(6.0);
            file_card(ui, card);
            ui.space(6.0);
            note_card(
                ui,
                "ocr about",
                crate::i18n::tr("rs_ocr_title"),
                crate::i18n::tr("rs_ocr_about"),
            );
            ui.space(6.0);
            ui.add(Toggle::new(skip).label(crate::i18n::tr("rs_ocr_skip")));
        },
    );
    if out.back && !busy {
        nav.back();
    }
    if out.action {
        let args = serde_json::json!({ "skip_text_pages": state.skip_text_pages });
        let ticket = data.backend.tool(doc.id, "ocr_recognize", &args.to_string());
        *job = Some(Job::ticket(ctx, "Recognizing text\u{2026}", ticket, Icon::Check, crate::i18n::tr("rs_ocr_done")));
    }
    if let Some(done) = job::show(ctx, job, data.backend.as_mut()) {
        let mut message = done.message;
        if done.ok {
            if recognized(&done.raw) == Some(0) {
                message = crate::i18n::tr("msg_ocr_nothing").into();
                nav.back();
            } else {
                if crate::kit::flourish::start(ctx) {
                    state.reveal = true;
                } else {
                    super::to_viewer(nav, doc.id);
                }
            }
        }
        ctx.toast(Some(done.icon), message);
    }
    if state.reveal {
        if crate::kit::flourish::passed(ctx) {
            state.reveal = false;
            super::to_viewer(nav, doc.id);
        } else {
            ctx.request_repaint();
        }
    }
}

/// How many pages the engine read (`None` when it didn't list them).
fn recognized(raw: &str) -> Option<usize> {
    let v: serde_json::Value = serde_json::from_str(raw).ok()?;
    let pages = v.get("pages")?.as_array()?;
    (!pages.is_empty()).then(|| pages.iter().filter(|p| p.get("skipped").is_none()).count())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_the_pages_read() {
        assert_eq!(recognized(r#"{"pages":[{"page":1},{"page":2,"skipped":"has text"}]}"#), Some(1));
        assert_eq!(recognized(r#"{"pages":[{"skipped":"x"}]}"#), Some(0));
        assert_eq!(recognized(r#"{"pages":[]}"#), None);
    }
}
