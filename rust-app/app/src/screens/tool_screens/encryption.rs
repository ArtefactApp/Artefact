//! Encryption: set a password on a copy of the PDF, or remove the password
//! of a protected one.

use rust_glass::prelude::*;

use super::common::{self, file_card};
use super::frame::{self, Action, Foot, Title};
use super::job::{self, Job};
use super::password;
use crate::kit::text;
use crate::kit::tool_icons::{self, ToolGlyph};
use crate::mock::Data;
use crate::shell::Nav;

#[derive(Default)]
pub struct State {
    /// 0 sets a password, 1 removes it. Starts on 1 for a protected file.
    pub tab: Option<usize>,
    /// The PDF is password-protected.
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
) {
    let Some(doc) = common::picked(data).cloned() else { return };
    let busy = job.is_some();
    let tab = *state.tab.get_or_insert(state.locked as usize);
    let (bad_new, mismatch) = (bad(&state.new), !state.repeat.is_empty() && state.repeat != state.new);
    let can_set = !state.new.is_empty() && !state.repeat.is_empty() && !bad_new && !mismatch;
    let (label, enabled) =
        if tab == 0 { ("Set password", can_set) } else { ("Remove password", state.locked) };
    let action = Action { label, enabled: enabled && !busy, foot: Foot::Right };
    let State { tab: tab_state, locked, new, repeat, visible, info } = &mut *state;
    let out = frame::show(
        ctx,
        area,
        "tool encryption",
        Title::Large("Encryption"),
        action,
        |ui| {
            if ui.add(Button::icon_only(Icon::Info)).clicked() {
                *info = true;
            }
        },
        |ui, _| {
            ui.space(6.0);
            file_card(ui, &doc);
            // Locked or not.
            ui.space(4.0);
            ui.horizontal(|ui| {
                ui.spacing = 8.0;
                ui.space(10.0);
                let glyph = if *locked { ToolGlyph::Lock } else { ToolGlyph::LockOpen };
                let at = ui.allocate(Vec2::splat(16.0));
                let ink = Surface::Content { dark: text::backdrop_dark(ui.ctx) }.text_color().fade(0.8);
                tool_icons::draw(ui, at.center(), 15.0, glyph, ink);
                let line =
                    if *locked { "This PDF is password-protected" } else { "This PDF has no password" };
                text::on_wallpaper(ui, line, TextStyle::new(ui.ctx.theme.caption_size + 1.0), 0.85);
            });
            ui.space(8.0);
            let mut t = tab;
            let width = ui.available_width();
            ui.add(Segmented::new(&mut t, &["Set password", "Remove password"]).width(width));
            *tab_state = Some(t);
            ui.space(4.0);
            if t == 0 {
                text::intro(ui, "Save a copy that asks for a password before it opens");
                if password::show(ui, "new password", new, "New password", *visible, bad_new) {
                    *visible = !*visible;
                }
                if bad_new {
                    error(ui, "Use 6 to 128 characters: letters, numbers and symbols, no spaces.");
                }
                if password::show(ui, "repeat password", repeat, "Repeat the password", *visible, mismatch) {
                    *visible = !*visible;
                }
                if mismatch {
                    error(ui, "The passwords don't match.");
                }
            } else if *locked {
                text::intro(
                    ui,
                    "Save a copy that opens without its password, for good. Its restrictions on printing, copying and editing are lifted too.",
                );
            } else {
                text::intro(ui, "This PDF has no password to remove");
            }
        },
    );
    if out.back && !busy {
        nav.back();
    }
    if out.action {
        let dir = job::out_dir(data.backend.as_ref(), doc.id);
        let (busy_text, suffix, tool_name, args) = if tab == 0 {
            let path = job::free_path(&dir, &format!("{}_protected", doc.title()), "pdf");
            (
                "Setting password\u{2026}",
                "protected",
                "doc_protect",
                serde_json::json!({
                    "path": path.to_string_lossy(),
                    "open_password": state.new,
                }),
            )
        } else {
            let path = job::free_path(&dir, &format!("{}_unlocked", doc.title()), "pdf");
            (
                "Removing password\u{2026}",
                "unlocked",
                "doc_unprotect",
                serde_json::json!({ "path": path.to_string_lossy() }),
            )
        };
        let path = std::path::PathBuf::from(args["path"].as_str().unwrap_or_default());
        let ticket = data.backend.tool(doc.id, tool_name, &args.to_string());
        let done = format!("Saved as {}_{suffix}.pdf ({})", doc.title(), common::size_text(doc.size_kb));
        *job = Some(Job::ticket(ctx, busy_text, ticket, Icon::Check, done).with_output(path));
    }
    let body = "The copy is encrypted with AES-256. Keep the password safe: it can't be recovered. To remove the password later, open the copy with it and choose Remove password.";
    alert(ctx, Id::new("about passwords"), &mut state.info, "About passwords", body, &["OK"]);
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

/// What is wrong with a field, under it.
fn error(ui: &mut Ui, message: &str) {
    let size = ui.ctx.theme.caption_size;
    let w = ui.available_width() - 20.0;
    ui.padded(vec2(10.0, 0.0), |ui| {
        ui.styled_text(message, TextStyle::new(size).wrap(w), Color::RED);
    });
}
