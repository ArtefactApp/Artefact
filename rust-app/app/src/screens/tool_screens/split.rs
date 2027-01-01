//! Split PDF: one file into several, a part for every page, every few pages,
//! or each top-level bookmark. The parts are saved to Downloads, or shared.

use std::path::PathBuf;

use rust_glass::prelude::*;

use super::common::{Card, file_card};
use super::deliver;
use super::frame::{self, Action, Foot, Title};
use super::job::{self, Job};
use crate::kit::{rows, text};
use crate::mock::{Data, Document};
use crate::shell::Nav;

pub struct State {
    /// 0 single pages, 1 every few, 2 at the bookmarks.
    mode: usize,
    every: u32,
    /// Hand the parts to the share sheet instead of saving them.
    share: bool,
    /// Where the engine writes the parts while it works.
    work: Option<PathBuf>,
}

impl Default for State {
    fn default() -> Self {
        Self { mode: 0, every: 2, share: false, work: None }
    }
}

/// How many files `every` pages a part makes.
fn parts(pages: u32, every: u32) -> u32 {
    pages.div_ceil(every.max(1))
}

fn files(n: u32) -> String {
    if n == 1 { "1 file".into() } else { format!("{n} files") }
}

fn saved(n: usize) -> String {
    crate::i18n::plural("msg_split_saved", n as i64)
}

/// The paths of the parts in the engine's answer.
fn made(raw: &str) -> Vec<PathBuf> {
    let v: serde_json::Value = serde_json::from_str(raw).unwrap_or_default();
    let list = v.get("files").and_then(|f| f.as_array());
    list.into_iter()
        .flatten()
        .filter_map(|f| f.get("path").and_then(|p| p.as_str()).map(PathBuf::from))
        .collect()
}

#[allow(clippy::too_many_arguments)]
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
    let info = data.backend.info(doc.id).ready();
    let pages = info.map_or(doc.pages, |i| i.page_count()).max(1);
    state.every = state.every.clamp(1, pages.saturating_sub(1).max(1));
    let busy = job.is_some();
    let action = Action { label: crate::i18n::tr("tool_split"), enabled: !busy && pages > 1, foot: Foot::Right };
    let out = frame::show(
        ctx,
        area,
        "tool split",
        Title::Large(crate::i18n::tr("rs_split_pdf")),
        action,
        |_| {},
        |ui, _| {
            ui.space(6.0);
            file_card(ui, card);
            text::section_heading(ui, crate::i18n::tr("tools_split_how"), false);
            let how = [
                (crate::i18n::tr("tools_split_pages").to_string(), files(pages)),
                (crate::i18n::trf("tools_split_every", &[&state.every]), files(parts(pages, state.every))),
                (crate::i18n::tr("tools_split_bookmarks").to_string(), crate::i18n::tr("tools_split_bookmarks_desc").to_string()),
            ];
            rows::panel(ui, |ui, list| {
                for (i, (label, about)) in how.iter().enumerate() {
                    let r = list.custom(ui, 62.0, ("split mode", i), rows::PAD);
                    radio_row(ui, &r, label, Some(about), state.mode == i);
                    if r.clicked && state.mode != i {
                        state.mode = i;
                        ui.ctx.haptic(Feel::Tick);
                    }
                }
            });
            // The stepper of "every N pages" fades in with its row.
            let id = ui.make_id("split stepper");
            let shown = ui.ctx.animate_bool(id, state.mode == 1, Tuning::SMOOTH).clamp(0.0, 1.0);
            if shown > 0.01 {
                let size = ui.ctx.theme.control_height;
                let row = ui.allocate(vec2(ui.available_width(), (size + 12.0) * shown));
                let old = ui.opacity;
                ui.opacity = old * shown;
                let at = |x: f32, w: f32| {
                    Rect::from_min_size(vec2(row.min.x + x, row.center().y - size * 0.5), vec2(w, size))
                };
                let live = state.mode == 1;
                let fewer = ui.in_rect("split fewer", at(16.0, size), |ui| {
                    let b = Button::icon_only(Icon::Minus);
                    ui.add_enabled(live && state.every > 1, |ui| ui.add(b)).clicked()
                });
                let number = ui.layout_text(
                    &state.every.to_string(),
                    &TextStyle::new(18.0).weight(Weight::Semibold),
                );
                let ink = ui.surface.text_color();
                let mid = vec2(row.min.x + 16.0 + size + 28.0, row.center().y);
                ui.painter().text(mid - number.size * 0.5, &number, ink.fade(shown));
                let more = ui.in_rect("split more", at(16.0 + size + 56.0, size), |ui| {
                    let b = Button::icon_only(Icon::Plus);
                    ui.add_enabled(live && state.every + 1 < pages, |ui| ui.add(b)).clicked()
                });
                ui.opacity = old;
                if fewer {
                    state.every -= 1;
                    ui.ctx.haptic(Feel::Tick);
                }
                if more {
                    state.every += 1;
                    ui.ctx.haptic(Feel::Tick);
                }
            }
            text::section_heading(ui, crate::i18n::tr("tools_split_then"), false);
            rows::panel(ui, |ui, list| {
                for (i, label) in [crate::i18n::tr("voice_export"), crate::i18n::tr("common_share")].iter().enumerate() {
                    let r = list.custom(ui, 50.0, ("split then", i), rows::PAD);
                    radio_row(ui, &r, label, None, state.share == (i == 1));
                    if r.clicked && state.share != (i == 1) {
                        state.share = i == 1;
                        ui.ctx.haptic(Feel::Tick);
                    }
                }
            });
            if pages <= 1 {
                let style = TextStyle::new(ui.ctx.theme.body_size);
                ui.padded(vec2(10.0, 8.0), |ui| ui.styled_text(crate::i18n::tr("tools_split_one_page"), style, Color::RED));
            }
        },
    );
    if out.back && !busy {
        nav.back();
    }
    if out.action {
        // A folder of its own: the engine would write over parts of the same
        // name.
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let dir = std::env::temp_dir().join(format!("artefact-split-{stamp}"));
        let _ = std::fs::create_dir_all(&dir);
        let mut args = serde_json::json!({ "out_dir": dir.to_string_lossy() });
        match state.mode {
            2 => args["bookmarks"] = true.into(),
            1 => args["every"] = state.every.into(),
            _ => args["every"] = 1.into(),
        }
        state.work = Some(dir);
        let ticket = data.backend.tool(doc.id, "doc_split", &args.to_string());
        let done = match state.mode {
            0 => saved(pages as usize),
            1 => saved(parts(pages, state.every) as usize),
            _ => crate::i18n::tr("rs_split_saved").to_string(),
        };
        *job = Some(Job::ticket(ctx, "Splitting\u{2026}", ticket, Icon::Check, done));
    }
    if let Some(done) = job::show(ctx, job, data.backend.as_mut()) {
        if !done.ok {
            ctx.toast(Some(done.icon), done.message);
            return;
        }
        nav.back();
        let made = made(&done.raw);
        if made.is_empty() {
            ctx.toast(Some(done.icon), done.message);
        } else if state.share {
            // The share sheet reads the parts after this frame: they stay.
            crate::host::share_copies(ctx, data.data_dir.as_deref(), &made, "application/pdf");
        } else {
            let mut count = 0;
            for part in &made {
                let name = deliver::name_of(part);
                let stem = name.strip_suffix(".pdf").unwrap_or(&name);
                let to = deliver::out_path(data, stem, "pdf");
                if std::fs::copy(part, &to).is_err() {
                    continue;
                }
                deliver::keep(data, &to);
                let dir = data.data_dir.clone();
                if crate::host::save_download(ctx, dir.as_deref(), &to, &deliver::name_of(&to)).is_some() {
                    count += 1;
                }
            }
            if let Some(dir) = state.work.take() {
                let _ = std::fs::remove_dir_all(dir);
            }
            if count == made.len() {
                ctx.toast(Some(Icon::Check), saved(count));
            } else {
                ctx.toast(Some(Icon::Warning), "Some files couldn\u{2019}t be saved to Downloads.");
            }
        }
    }
}

/// A choice with a line under its name, and a tick on the chosen one.
fn radio_row(ui: &mut Ui, r: &Response, label: &str, about: Option<&str>, chosen: bool) {
    let on = ui.ctx.animate_bool(r.id.with("on"), chosen, Tuning::SNAP).clamp(0.0, 1.0);
    let held = ui.ctx.animate_bool(r.id.with("held"), r.held, Tuning::SNAP);
    let (ink, soft, accent) = (ui.surface.text_color(), ui.surface.secondary_color(), ui.ctx.theme.accent);
    let fill = ui.surface.fill_color();
    let room = r.rect.width() - rows::PAD * 2.0 - 36.0;
    let name = ui.layout_text(label, &TextStyle::new(ui.ctx.theme.body_size + 1.0).weight(Weight::Semibold));
    let about = about.map(|a| {
        ui.layout_text(a, &TextStyle::new(ui.ctx.theme.caption_size + 1.0).truncate(room))
    });
    let c = r.rect.center();
    let total = name.size.y + about.as_ref().map_or(0.0, |a| a.size.y + 3.0);
    let x = r.rect.min.x + rows::PAD + 2.0;
    let mut p = ui.painter();
    p.fill(r.rect.shrink2(vec2(6.0, 1.0)), 14.0, fill.fade(held));
    p.text(vec2(x, c.y - total * 0.5), &name, ink);
    if let Some(a) = &about {
        p.text(vec2(x, c.y - total * 0.5 + name.size.y + 3.0), a, soft);
    }
    p.icon(vec2(r.rect.max.x - rows::PAD - 8.0, c.y), 20.0 * (0.6 + 0.4 * on), Icon::Check, accent.fade(on));
    if let Some(n) = ui.access(r.id, rust_glass::accessibility::Role::Button, r.rect) {
        n.label(label).selected(chosen);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_and_their_paths() {
        assert_eq!(parts(7, 2), 4);
        assert_eq!(parts(6, 3), 2);
        assert_eq!(made(r#"{"files":[{"path":"/a/x-part1.pdf"},{"path":"/a/x-part2.pdf"}]}"#).len(), 2);
        assert!(made("{}").is_empty());
    }
}
