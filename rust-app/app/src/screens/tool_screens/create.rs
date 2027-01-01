//! Create PDF: where the pages come from, and Text to PDF.

use rust_glass::prelude::*;

use super::deliver;
use super::frame::{self, Action, Foot, Title};
use super::job::{self, Job};
use crate::kit::rows::{self, Row};
use crate::kit::text;
use crate::mock::{Data, DocId};
use crate::shell::{Nav, Route, ToolKind};

#[derive(Default)]
pub struct State {
    /// The "Type or paste text" panel is open.
    pub typing: bool,
    /// It was opened because Text to PDF was asked for.
    pub asked: bool,
    name: String,
    body: String,
    /// The file picker is open.
    picking: bool,
}

/// Files ▸ Photos asked for photos to become a PDF: the picker opens at once.
static FROM_PHOTOS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Opens the photo picker as soon as Create PDF shows.
pub fn from_photos() {
    FROM_PHOTOS.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// Most files made into one PDF at once.
const MOST: usize = 12;
/// What "Browse files" offers.
const TYPES: &[&str] = &[
    "image/*",
    "text/plain",
    "text/markdown",
    "application/pdf",
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    "application/vnd.openxmlformats-officedocument.presentationml.presentation",
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
    "application/rtf",
];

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
    let mut pick: Option<&[&str]> = None;
    let mut scan = false;
    let typing = &mut state.typing;
    let action = Action { label: "", enabled: false, foot: Foot::None };
    let out = frame::show(
        ctx,
        area,
        "tool create",
        Title::Bar(crate::i18n::tr("tools_create_title"), 0.0),
        action,
        |_| {},
        |ui, _| {
            ui.space(4.0);
            rows::panel(ui, |ui, list| {
                let row = Row::new(crate::i18n::tr("home_photos")).icon(Icon::Photo, Color::ORANGE).chevron();
                if list.nav(ui, row).clicked && !busy {
                    pick = Some(&["image/*"]);
                }
                let row = Row::new(crate::i18n::tr("tools_browse_files")).icon(Icon::Folder, Color::INDIGO).chevron();
                if list.nav(ui, row).clicked && !busy {
                    pick = Some(TYPES);
                }
            });
            text::section_heading(ui, crate::i18n::tr("tools_or_make_new"), false);
            rows::panel(ui, |ui, list| {
                let row = Row::new(crate::i18n::tr("tools_create_from_text")).icon(Icon::Keyboard, Color::BLUE).chevron();
                if list.nav(ui, row).clicked {
                    *typing = true;
                }
                let row = Row::new(crate::i18n::tr("tools_scan_document")).icon(Icon::Camera, Color::RED).chevron();
                if list.nav(ui, row).clicked {
                    scan = true;
                }
            });
        },
    );
    if out.back && !busy {
        nav.back();
    }
    if !busy && FROM_PHOTOS.swap(false, std::sync::atomic::Ordering::Relaxed) {
        pick = Some(&["image/*"]);
    }
    if scan {
        nav.replace(Route::ToolScreen(ToolKind::Scan));
    }
    if let Some(types) = pick {
        if data.backend.name() == "mock" {
            // The mock has no files to pick from: a blank page stands in.
            let path = deliver::out_path(data, crate::i18n::tr("home_photos"), "pdf");
            let args = serde_json::json!({ "paths": [], "out": path.to_string_lossy() });
            let ticket = data.backend.tool(picked_id(data), "doc_create_multiple", &args.to_string());
            *job = Some(creating(ctx, ticket, path));
        } else {
            state.picking = true;
            crate::host::pick_files(ctx, "create", types, true);
        }
    }
    // The picker answered.
    if state.picking
        && let Some(files) = crate::host::take_files("create")
    {
        state.picking = false;
        if let Some(first) = files.first() {
            if files.len() > MOST {
                ctx.toast(Some(Icon::Info), crate::i18n::tr("rs_first_12_used"));
            }
            let paths: Vec<String> =
                files.iter().take(MOST).map(|p| p.to_string_lossy().into_owned()).collect();
            let stem = first.file_stem().map_or_else(|| crate::i18n::tr("tools_export_document").into(), |s| s.to_string_lossy().into_owned());
            let path = deliver::out_path(data, &stem, "pdf");
            let args = serde_json::json!({ "paths": paths, "out": path.to_string_lossy(), "mode": "combine" });
            let ticket = data.backend.tool(picked_id(data), "doc_create_multiple", &args.to_string());
            *job = Some(creating(ctx, ticket, path));
        }
    } else if state.picking {
        ctx.request_repaint();
    }
    // The text panel.
    let mut create = false;
    ask_text(ctx, &mut state.typing, &mut state.name, &mut state.body, &mut create);
    if create {
        let title = title_of(&state.name, &state.body);
        let path = deliver::out_path(data, &title, "pdf");
        let args = serde_json::json!({
            "text": state.body,
            "title": title,
            "path": path.to_string_lossy(),
        });
        let ticket = data.backend.tool(picked_id(data), "artefact_text_to_pdf", &args.to_string());
        *job = Some(creating(ctx, ticket, path));
        state.name.clear();
        state.body.clear();
    }
    if let Some(done) = job::show(ctx, job, data.backend.as_mut()) {
        match done.output.as_deref().filter(|p| done.ok && p.is_file()) {
            // Saved, then opened.
            Some(path) => match deliver::file(ctx, data, path) {
                Some(id) => {
                    data.touch_recent(id);
                    nav.replace(Route::Viewer(id));
                }
                None => {
                    nav.back();
                }
            },
            None => {
                if done.ok {
                    nav.back();
                }
                ctx.toast(Some(done.icon), done.message);
            }
        }
    }
}

/// The document a tool with no document of its own is run on.
fn picked_id(data: &Data) -> DocId {
    super::common::picked(data).map_or(DocId(1), |d| d.id)
}

fn creating(ctx: &Context, ticket: crate::backend::Ticket, path: std::path::PathBuf) -> Job {
    let done = crate::i18n::trf("msg_saved_downloads", &[&deliver::name_of(&path)]);
    Job::ticket(ctx, "Creating PDF\u{2026}", ticket, Icon::Check, done).with_output(path)
}

/// The name of a typed PDF: the one given, else the first line of the text.
fn title_of(name: &str, body: &str) -> String {
    if !name.trim().is_empty() {
        return name.trim().to_string();
    }
    let first = body.lines().map(|l| l.trim().trim_start_matches('#').trim()).find(|l| !l.is_empty());
    first.map_or(crate::i18n::tr("desk_text").to_string(), |l| l.chars().take(40).collect())
}

/// "Type or paste text": a name, the text, and two buttons.
fn ask_text(ctx: &mut Context, open: &mut bool, name: &mut String, body: &mut String, create: &mut bool) {
    let mut cancel = false;
    modal(ctx, Id::new("text to pdf"), open, 340.0, |ui| {
        ui.spacing = 12.0;
        let ink = ui.surface.text_color();
        let title = TextStyle::new(20.0).weight(Weight::Bold);
        ui.styled_text(crate::i18n::tr("tools_create_from_text"), title, ink);
        let width = ui.available_width();
        ui.add(TextEdit::new(name).hint(crate::i18n::tr("tools_text_name")).width(width));
        ui.add(TextEdit::new(body).hint(crate::i18n::tr("tools_text_hint")).rows(6).width(width));
        ui.space(2.0);
        let gap = 10.0;
        let each = (width - gap) / 2.0;
        ui.spacing = gap;
        ui.horizontal(|ui| {
            if ui.add(Button::new(crate::i18n::tr("common_cancel")).width(each)).clicked() {
                cancel = true;
            }
            let ready = !body.trim().is_empty();
            if ui.add_enabled(ready, |ui| ui.add(Button::new(crate::i18n::tr("common_tool_create_pdf")).prominent().width(each))).clicked()
            {
                *create = true;
            }
        });
    });
    if cancel || *create {
        *open = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_a_typed_pdf() {
        assert_eq!(title_of("  Notes ", "x"), "Notes");
        assert_eq!(title_of("", "\n## Heading\ntext"), "Heading");
        assert_eq!(title_of("", "  "), "Text");
        assert_eq!(title_of("", &"a".repeat(60)).len(), 40);
    }
}
