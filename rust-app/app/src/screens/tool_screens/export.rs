//! Export PDF: save the PDF as a document, or as pictures of its pages.

use rust_glass::prelude::*;

use super::common;
use super::frame::{self, Action, Foot, Title};
use super::job::{self, Job};
use crate::kit::rows;
use crate::mock::Data;
use crate::shell::Nav;

/// The document formats: label and extension.
const DOCUMENTS: [(&str, &str); 5] = [
    ("Word (docx)", "docx"),
    ("Rich Text Format (rtf)", "rtf"),
    ("Excel (xlsx)", "xlsx"),
    ("PowerPoint (pptx)", "pptx"),
    ("Plain text (txt)", "txt"),
];
/// The picture formats.
const IMAGES: [(&str, &str); 2] = [("JPEG (jpeg)", "jpg"), ("PNG (png)", "png")];

#[derive(Default)]
pub struct State {
    /// 0 a document, 1 pictures.
    tab: usize,
    /// The chosen format on each tab.
    format: [usize; 2],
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
    let action = Action { label: "Export", enabled: !busy, foot: Foot::Right };
    let State { tab, format } = &mut *state;
    let out = frame::show(
        ctx,
        area,
        "tool export",
        Title::Large("Export PDF"),
        action,
        |_| {},
        |ui, _| {
            ui.space(4.0);
            let width = ui.available_width();
            ui.add(Segmented::new(tab, &["Document", "Image"]).width(width));
            ui.space(6.0);
            let formats: &[(&str, &str)] = if *tab == 0 { &DOCUMENTS } else { &IMAGES };
            let chosen = &mut format[(*tab).min(1)];
            rows::panel(ui, |ui, list| {
                for (i, (label, _)) in formats.iter().enumerate() {
                    let r = list.custom(ui, 50.0, ("export format", *tab, i), rows::PAD);
                    choice_row(ui, &r, label, *chosen == i);
                    if r.clicked {
                        *chosen = i;
                        ui.ctx.haptic(Feel::Tick);
                    }
                }
            });
        },
    );
    if out.back && !busy {
        nav.back();
    }
    if out.action {
        let picked = if state.tab == 0 { DOCUMENTS[state.format[0]] } else { IMAGES[state.format[1]] };
        if state.tab == 1 {
            // Image export chooses pages from the Pages grid.
            nav.replace(crate::shell::Route::Pages(doc.id));
            ctx.toast(Some(Icon::Photo), format!("Choose pages to export as {}", picked.1.to_uppercase()));
            return;
        }
        let dir = job::out_dir(data.backend.as_ref(), doc.id);
        let path = job::free_path(&dir, &doc.title(), picked.1);
        let busy_text = format!("Exporting to {}\u{2026}", picked.1.to_uppercase());
        let done = format!(
            "Saved as {}.{} ({})",
            doc.title(),
            picked.1,
            common::size_text((doc.size_kb * 3 / 4).max(1))
        );
        let ticket = data.backend.export(doc.id, picked.1, &path);
        *job = Some(Job::ticket(ctx, busy_text, ticket, Icon::Check, done).with_output(path));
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

/// A row of a list of formats: its name, and a tick on the chosen one.
pub fn choice_row(ui: &mut Ui, r: &Response, label: &str, chosen: bool) {
    let on = ui.ctx.animate_bool(r.id.with("on"), chosen, Tuning::SNAP).clamp(0.0, 1.0);
    let held = ui.ctx.animate_bool(r.id.with("held"), r.held, Tuning::SNAP);
    let (ink, accent) = (ui.surface.text_color(), ui.ctx.theme.accent);
    let fill = ui.surface.fill_color();
    let style = TextStyle::new(ui.ctx.theme.body_size + 1.0).weight(if chosen {
        Weight::Semibold
    } else {
        Weight::Regular
    });
    let text = ui.layout_text(label, &style);
    let c = r.rect.center();
    let mut p = ui.painter();
    p.fill(r.rect.shrink2(vec2(6.0, 1.0)), 14.0, fill.fade(held));
    p.text(vec2(r.rect.min.x + rows::PAD + 2.0, c.y - text.size.y * 0.5), &text, ink);
    p.icon(vec2(r.rect.max.x - rows::PAD - 8.0, c.y), 20.0 * (0.6 + 0.4 * on), Icon::Check, accent.fade(on));
    if let Some(n) = ui.access(r.id, rust_glass::accessibility::Role::Button, r.rect) {
        n.label(label).selected(chosen);
    }
}
