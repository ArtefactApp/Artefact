//! Create PDF: where the pages come from, and Text to PDF.

use rust_glass::prelude::*;

use super::frame::{self, Action, Foot, Title};
use super::job::{self, Job};
use crate::kit::rows::{self, Row};
use crate::kit::text;
use crate::mock::Data;
use crate::shell::{Nav, Route, ToolKind};

#[derive(Default)]
pub struct State {
    /// The "Type or paste text" panel is open.
    pub typing: bool,
    /// It was opened because Text to PDF was asked for.
    pub asked: bool,
    name: String,
    body: String,
}

pub fn show(
    state: &mut State,
    job: &mut Option<Job>,
    ctx: &mut Context,
    area: Rect,
    nav: &mut Nav,
    data: &mut Data,
    open_text: bool,
) {
    // Text to PDF starts on its panel, once.
    if open_text && !state.asked {
        state.asked = true;
        state.typing = true;
    }
    let busy = job.is_some();
    let mut start: Option<String> = None;
    let mut scan = false;
    let typing = &mut state.typing;
    let action = Action { label: "", enabled: false, foot: Foot::None };
    let out = frame::show(
        ctx,
        area,
        "tool create",
        Title::Bar("Choose files to make a PDF", 0.0),
        action,
        |_| {},
        |ui, _| {
            ui.space(4.0);
            rows::panel(ui, |ui, list| {
                let row = Row::new("Photos").icon(Icon::Photo, Color::ORANGE).chevron();
                if list.nav(ui, row).clicked && !busy {
                    start = Some("Photos.pdf".into());
                }
                let row = Row::new("Browse files").icon(Icon::Folder, Color::INDIGO).chevron();
                if list.nav(ui, row).clicked && !busy {
                    start = Some("Combined files.pdf".into());
                }
            });
            text::section_heading(ui, "Or make a new one", false);
            rows::panel(ui, |ui, list| {
                let row = Row::new("Type or paste text").icon(Icon::Keyboard, Color::BLUE).chevron();
                if list.nav(ui, row).clicked {
                    *typing = true;
                }
                let row = Row::new("Scan a document").icon(Icon::Camera, Color::RED).chevron();
                if list.nav(ui, row).clicked {
                    scan = true;
                }
            });
        },
    );
    if out.back && !busy {
        nav.back();
    }
    if scan {
        nav.replace(Route::ToolScreen(ToolKind::Scan));
    }
    if let Some(file) = start {
        let dir = std::env::temp_dir();
        let stem = file.strip_suffix(".pdf").unwrap_or(&file);
        let path = job::free_path(&dir, stem, "pdf");
        let args = serde_json::json!({ "from": "blank", "pages": 1, "name": stem });
        let doc = super::common::picked(data).map_or(crate::mock::DocId(1), |d| d.id);
        let ticket = data.backend.tool(doc, "doc_create", &args.to_string());
        let done = format!("Saved as {file} (1.1 MB)");
        *job = Some(Job::ticket(ctx, "Creating PDF\u{2026}", ticket, Icon::Check, done).with_output(path));
    }
    // The text panel.
    let mut create = false;
    ask_text(ctx, &mut state.typing, &mut state.name, &mut state.body, &mut create);
    if create {
        let title = if state.name.trim().is_empty() {
            let first =
                state.body.lines().map(|l| l.trim().trim_start_matches('#').trim()).find(|l| !l.is_empty());
            first.map_or("Text".to_string(), |l| l.chars().take(40).collect())
        } else {
            state.name.trim().to_string()
        };
        let doc = super::common::picked(data).map_or(crate::mock::DocId(1), |d| d.id);
        let dir = job::out_dir(data.backend.as_ref(), doc);
        let path = job::free_path(&dir, &title, "pdf");
        let args = serde_json::json!({
            "text": state.body,
            "title": title,
            "path": path.to_string_lossy(),
        });
        let ticket = data.backend.tool(doc, "artefact_text_to_pdf", &args.to_string());
        let done = format!("Saved as {title}.pdf");
        *job = Some(Job::ticket(ctx, "Creating PDF\u{2026}", ticket, Icon::Check, done).with_output(path));
        state.name.clear();
        state.body.clear();
    }
    if let Some(done) = job::show(ctx, job, data.backend.as_mut()) {
        if let Some(path) = done.output.as_deref()
            && path.exists()
            && let Ok(id) = data.backend.add_path(path)
        {
            data.backend.rescan();
            data.touch_recent(id);
            nav.replace(Route::Viewer(id));
            ctx.toast(Some(done.icon), done.message);
            return;
        }
        if done.ok {
            nav.back();
        }
        ctx.toast(Some(done.icon), done.message);
    }
}

/// "Type or paste text": a name, the text, and two buttons.
fn ask_text(ctx: &mut Context, open: &mut bool, name: &mut String, body: &mut String, create: &mut bool) {
    let mut cancel = false;
    modal(ctx, Id::new("text to pdf"), open, 340.0, |ui| {
        ui.spacing = 12.0;
        let ink = ui.surface.text_color();
        let title = TextStyle::new(20.0).weight(Weight::Bold);
        ui.styled_text("Type or paste text", title, ink);
        let width = ui.available_width();
        ui.add(TextEdit::new(name).hint("Name (optional)").width(width));
        ui.add(TextEdit::new(body).hint("Write or paste the text here").rows(6).width(width));
        ui.space(2.0);
        let gap = 10.0;
        let each = (width - gap) / 2.0;
        ui.spacing = gap;
        ui.horizontal(|ui| {
            if ui.add(Button::new("Cancel").width(each)).clicked() {
                cancel = true;
            }
            let ready = !body.trim().is_empty();
            if ui.add_enabled(ready, |ui| ui.add(Button::new("Create PDF").prominent().width(each))).clicked()
            {
                *create = true;
            }
        });
    });
    if cancel || *create {
        *open = false;
    }
}
