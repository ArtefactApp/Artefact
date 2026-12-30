//! Export PDF: save the PDF as a document, or as pictures of its pages.

use rust_glass::prelude::*;

use super::deliver;
use super::frame::{self, Action, Foot, Title};
use super::job::{self, Job};
use super::tabs;
use crate::kit::rows;
use crate::mock::{Data, Document};
use crate::shell::Nav;

/// The document formats: label and extension.
const DOCUMENTS: [(&str, &str); 6] = [
    (crate::i18n::tk("tools_format_word"), "docx"),
    (crate::i18n::tk("tools_format_rtf"), "rtf"),
    (crate::i18n::tk("tools_format_excel"), "xlsx"),
    (crate::i18n::tk("tools_format_powerpoint"), "pptx"),
    ("Markdown (md)", "md"),
    (crate::i18n::tk("tools_format_text"), "txt"),
];
/// The picture formats.
const IMAGES: [(&str, &str); 2] = [(crate::i18n::tk("tools_format_jpeg"), "jpg"), (crate::i18n::tk("tools_format_png"), "png")];

#[derive(Default)]
pub struct State {
    /// 0 a document, 1 pictures.
    tab: usize,
    /// The chosen format on each tab.
    format: [usize; 2],
    /// The picture format of last time is chosen.
    remembered: bool,
}

/// Where the last picture format is kept.
fn format_file(data: &Data) -> Option<std::path::PathBuf> {
    data.data_dir.as_ref().map(|d| d.join("image-format"))
}

pub fn show(
    state: &mut State,
    job: &mut Option<Job>,
    ctx: &mut Context,
    area: Rect,
    nav: &mut Nav,
    data: &mut Data,
    doc: &Document,
) {
    if !state.remembered {
        state.remembered = true;
        let last = format_file(data).and_then(|f| std::fs::read_to_string(f).ok());
        state.format[1] = usize::from(last.is_some_and(|l| l.trim() == "png"));
    }
    // A file whose owner forbids copying says so.
    let barred = data.backend.info(doc.id).ready().is_some_and(|i| i.encrypted && !i.can_copy);
    let busy = job.is_some();
    let action = Action { label: crate::i18n::tr("tools_export_action"), enabled: !busy, foot: Foot::Right };
    let State { tab, format, .. } = &mut *state;
    let out = frame::show(
        ctx,
        area,
        "tool export",
        Title::Large(crate::i18n::tr("common_tool_export")),
        action,
        |_| {},
        |ui, _| {
            ui.space(4.0);
            let next = tabs::show(ui, "export tabs", &[crate::i18n::tr("tools_export_document"), crate::i18n::tr("fill_tab_image")], *tab);
            if next != *tab {
                *tab = next;
                ui.ctx.request_repaint();
            }
            ui.space(6.0);
            if barred && *tab == 0 {
                let style = TextStyle::new(ui.ctx.theme.body_size).wrap(ui.available_width() - 20.0);
                ui.padded(vec2(10.0, 4.0), |ui| {
                    ui.styled_text(
                        "This document\u{2019}s security settings don\u{2019}t allow exporting its text. Export images of its pages instead.",
                        style,
                        Color::RED,
                    );
                });
            }
            let formats: &[(&str, &str)] = if *tab == 0 { &DOCUMENTS } else { &IMAGES };
            let chosen = &mut format[(*tab).min(1)];
            rows::panel(ui, |ui, list| {
                for (i, (label, _)) in formats.iter().enumerate() {
                    let r = list.custom(ui, 50.0, ("export format", *tab, i), rows::PAD);
                    choice_row(ui, &r, crate::i18n::tt(label), *chosen == i);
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
            if let Some(f) = format_file(data) {
                let _ = std::fs::write(f, picked.1);
            }
            // Image export chooses pages from the Pages grid.
            nav.replace(crate::shell::Route::Pages(doc.id));
            ctx.toast(Some(Icon::Photo), crate::i18n::trf("rs_choose_pages_export", &[&picked.1.to_uppercase()]));
            return;
        }
        let path = deliver::out_path(data, &doc.title(), picked.1);
        let busy_text = crate::i18n::trf("rs_exporting_as", &[&picked.1.to_uppercase()]);
        let done = crate::i18n::trf("msg_saved_downloads", &[&format!("{}.{}", doc.title(), picked.1)]);
        let ticket = data.backend.export(doc.id, picked.1, &path);
        *job = Some(Job::ticket(ctx, busy_text, ticket, Icon::Check, done).with_output(path));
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
