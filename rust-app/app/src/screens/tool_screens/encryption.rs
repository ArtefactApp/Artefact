//! Encryption: set a password on a copy of the PDF, or remove the password
//! of a protected one.

use rust_glass::prelude::*;

use super::common::{Card, file_card};
use super::deliver;
use super::frame::{self, Action, Foot, Title};
use super::job::{self, Job};
use super::password;
use super::tabs;
use crate::kit::text;
use crate::kit::tool_icons::{self, ToolGlyph};
use crate::mock::{Data, Document};
use crate::shell::Nav;

#[derive(Default)]
pub struct State {
    /// 0 sets a password, 1 removes it. Starts on 1 for a protected file.
    pub tab: Option<usize>,
    /// The PDF is taken to be protected whatever it says (captures).
    pub locked: bool,
    pub new: String,
    pub repeat: String,
    /// The passwords are shown, not dots.
    pub visible: bool,
    pub info: bool,
}

/// Printable ASCII without a space, 6 to 128 of them.
fn bad(pw: &str) -> bool {
    !pw.is_empty()
        && (!(6..=128).contains(&pw.chars().count()) || pw.chars().any(|c| !('!'..='~').contains(&c)))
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
    let info = data.backend.info(doc.id).ready();
    let dirty = info.as_ref().is_some_and(|i| i.dirty);
    let is_locked = state.locked || info.as_ref().is_some_and(|i| i.encrypted);
    // The tab that fits the file opens first, once the file is known.
    let tab = state.tab.unwrap_or(is_locked as usize);
    if info.is_some() {
        state.tab = Some(tab);
    }
    let (bad_new, mismatch) = (bad(&state.new), !state.repeat.is_empty() && state.repeat != state.new);
    let can_set = !state.new.is_empty() && !state.repeat.is_empty() && !bad_new && !mismatch;
    let (label, enabled) =
        if tab == 0 { (crate::i18n::tr("common_tool_set_password"), can_set) } else { (crate::i18n::tr("tools_unlock_action"), is_locked) };
    let action = Action { label, enabled: enabled && !busy, foot: Foot::Right };
    let State { tab: tab_state, new, repeat, visible, info: about, .. } = &mut *state;
    let out = frame::show(
        ctx,
        area,
        "tool encryption",
        Title::Large(crate::i18n::tr("tool_encryption")),
        action,
        |ui| {
            if ui.add(Button::icon_only(Icon::Info)).clicked() {
                *about = true;
            }
        },
        |ui, _| {
            ui.space(6.0);
            file_card(ui, card);
            // Locked or not.
            ui.space(4.0);
            ui.horizontal(|ui| {
                ui.spacing = 8.0;
                ui.space(10.0);
                let glyph = if is_locked { ToolGlyph::Lock } else { ToolGlyph::LockOpen };
                let at = ui.allocate(Vec2::splat(16.0));
                let ink = Surface::Content { dark: text::backdrop_dark(ui.ctx) }.text_color().fade(0.8);
                tool_icons::draw(ui, at.center(), 15.0, glyph, ink);
                let line =
                    if is_locked { crate::i18n::tr("tools_unlock_title") } else { crate::i18n::tr("msg_no_password_yet") };
                text::on_wallpaper(ui, line, TextStyle::new(ui.ctx.theme.caption_size + 1.0), 0.85);
            });
            ui.space(8.0);
            let t = tabs::show(ui, "encryption tabs", &[crate::i18n::tr("common_tool_set_password"), crate::i18n::tr("tools_unlock_action")], tab);
            if t != tab {
                *tab_state = Some(t);
                ui.ctx.request_repaint();
            }
            ui.space(4.0);
            if t == 0 {
                text::intro(ui, crate::i18n::tr("tools_set_password_body"));
                if password::show(ui, "new password", new, crate::i18n::tr("rs_new_password"), *visible, bad_new) {
                    *visible = !*visible;
                }
                if bad_new {
                    error(ui, crate::i18n::tr("tools_password_rule"));
                }
                if password::show(ui, "repeat password", repeat, crate::i18n::tr("rs_repeat_password"), *visible, mismatch) {
                    *visible = !*visible;
                }
                if mismatch {
                    error(ui, crate::i18n::tr("sign_password_mismatch"));
                }
            } else if is_locked {
                text::intro(
                    ui,
                    crate::i18n::tr("tools_unlock_body"),
                );
            } else {
                text::intro(ui, crate::i18n::tr("msg_no_password"));
            }
        },
    );
    if out.back && !busy {
        nav.back();
    }
    if out.action {
        // The copy is made from the file on disk: unsaved changes go in first.
        if dirty {
            data.backend.save(doc.id);
        }
        let (busy_text, suffix, tool_name) = if tab == 0 {
            ("Setting password\u{2026}", "protected", "doc_protect")
        } else {
            ("Removing password\u{2026}", "unlocked", "doc_unprotect")
        };
        let path = deliver::out_path(data, &format!("{}_{suffix}", doc.title()), "pdf");
        let mut args = serde_json::json!({ "path": path.to_string_lossy() });
        if tab == 0 {
            args["open_password"] = state.new.clone().into();
        }
        let ticket = data.backend.tool(doc.id, tool_name, &args.to_string());
        let done = crate::i18n::trf("msg_saved_downloads", &[&format!("{}_{suffix}.pdf", doc.title())]);
        let mut next = Job::ticket(ctx, busy_text, ticket, Icon::Check, done).with_output(path);
        if tab == 1 {
            // A certificate's security, say, can't be lifted.
            next = next.on_fail("This file\u{2019}s protection can\u{2019}t be removed");
        }
        *job = Some(next);
    }
    let body = crate::i18n::tr("tools_about_passwords_body");
    alert(ctx, Id::new("about passwords"), &mut state.info, crate::i18n::tr("tools_about_passwords"), body, &[crate::i18n::tr("common_ok")]);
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

/// What is wrong with a field, under it.
fn error(ui: &mut Ui, message: &str) {
    let size = ui.ctx.theme.caption_size;
    let w = ui.available_width() - 20.0;
    ui.padded(vec2(10.0, 0.0), |ui| {
        ui.styled_text(message, TextStyle::new(size).wrap(w), Color::RED);
    });
}
