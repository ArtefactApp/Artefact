//! Saved links: the web addresses kept from the desk menu (Kotlin
//! `desk/SavedLinksScreen.kt`). A page with the link folders and the links
//! of the open folder; New folder, Add link, and per row Copy, Edit, Move to
//! folder, Delete. The store keeps them between starts.

use rust_glass::prelude::*;
use rust_glass::widgets::dialog::{alert, modal, sheet};
use rust_glass::widgets::menu::{MenuButton, MenuItem};

use crate::i18n::tr;
use crate::kit::field::Field;
use crate::kit::fonts::Face;
use crate::kit::mascot::{self, Mood};
use crate::kit::menu::{MenuActions, menu_divider};
use crate::kit::rows::{self, Row};
use crate::kit::text::hero_text;
use crate::mock::Data;
use crate::screens::home::{CONTENT_MAX, MARGIN};
use crate::shell::Nav;

/// One saved address with an optional name and folder.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SavedLink {
    #[serde(default)]
    pub id: String,
    pub url: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub folder: Option<String>,
}

/// A folder of links.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LinkFolder {
    pub id: String,
    pub name: String,
}

/// Every saved link (newest first) and the folders they are sorted into.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LinkLibrary {
    #[serde(default)]
    pub links: Vec<SavedLink>,
    #[serde(default)]
    pub folders: Vec<LinkFolder>,
}

/// A usable web address from what was typed: http(s) with a host, or a bare
/// `name.tld` that gets https.
pub fn address(text: &str) -> Option<String> {
    let t = text.trim();
    if t.is_empty() || t.contains(char::is_whitespace) {
        return None;
    }
    let full = if t.contains("://") { t.to_string() } else { format!("https://{t}") };
    let rest = full.strip_prefix("https://").or_else(|| full.strip_prefix("http://"))?;
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    (host.len() > 2 && host.contains('.') && !host.starts_with('.') && !host.ends_with('.')).then_some(full)
}

fn host_of(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |x| x.1);
    rest.split(['/', '?', '#']).next().unwrap_or(rest)
}

#[derive(Clone, Default, PartialEq)]
enum Dlg {
    #[default]
    None,
    /// Add (None) or edit a link.
    Edit(Option<String>),
    /// New (None) or rename a folder.
    Folder(Option<String>),
    Move(String),
    DeleteLink(String),
    DeleteFolder(String),
    /// The in-app link preview: the address, Open in browser, Copy link.
    Preview(String),
}

#[derive(Clone, Default)]
struct Ask {
    dlg: Dlg,
    open_folder: Option<String>,
    url: String,
    name: String,
    focus: u32,
}

fn with<R>(ctx: &mut Context, f: impl FnOnce(&mut Ask) -> R) -> R {
    let key = Id::new("artefact saved links");
    let mut a: Ask = ctx.get(key);
    let out = f(&mut a);
    ctx.set(key, a);
    out
}

/// Opens the page on its top level.
pub fn reset(ctx: &mut Context) {
    with(ctx, |a| *a = Ask::default());
}

pub fn show(ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data) {
    let mut a: Ask = ctx.get(Id::new("artefact saved links"));
    let page = Rect { min: vec2(area.min.x, ctx.screen.min.y), max: vec2(area.max.x, ctx.screen.max.y) };
    let top = area.min.y - ctx.screen.min.y;
    let bottom = ctx.screen.max.y - area.max.y;
    if a.open_folder.as_ref().is_some_and(|f| !data.saved_links.folders.iter().any(|x| &x.id == f)) {
        a.open_folder = None;
    }
    let mut back = false;
    region(ctx, "saved links", page, |ui| {
        ScrollArea::new()
            .id("saved links scroll")
            .insets(0.0, bottom + 24.0)
            .content_width(CONTENT_MAX)
            .hide_bars()
            .fade(top + 16.0, bottom + 40.0)
            .show(ui, |ui| {
                ui.spacing = 0.0;
                ui.space(top + 8.0);
                ui.padded(vec2(MARGIN, 0.0), |ui| {
                    back = header(ui, &mut a, data);
                    let name = a
                        .open_folder
                        .as_ref()
                        .and_then(|f| data.saved_links.folders.iter().find(|x| &x.id == f))
                        .map_or_else(|| tr("saved_links").to_string(), |f| f.name.clone());
                    title(ui, &name);
                    ui.space(18.0);
                    body(ui, &mut a, data);
                });
            });
    });
    dialogs(ctx, data, &mut a);
    if back {
        if a.open_folder.is_some() {
            a.open_folder = None;
        } else {
            nav.back();
        }
    }
    ctx.set(Id::new("artefact saved links"), a);
}

fn header(ui: &mut Ui, a: &mut Ask, data: &Data) -> bool {
    let _ = data;
    let w = ui.available_width();
    let rect = ui.allocate(vec2(w, 50.0));
    let h = ui.ctx.theme.control_height;
    let mut back = false;
    let b = Rect::from_min_size(vec2(rect.min.x + 2.0, rect.center().y - h * 0.5), Vec2::splat(h));
    ui.in_rect("links back", b, |ui| {
        if ui.add(Button::icon_only(Icon::ChevronLeft).back_beat()).clicked() {
            back = true;
        }
    });
    let mut x = rect.max.x - 2.0;
    let add_w = 96.0;
    x -= add_w;
    ui.in_rect("links add", Rect::from_min_size(vec2(x, rect.center().y - h * 0.5), vec2(add_w, h)), |ui| {
        if ui.add(Button::new(tr("edit_add_link")).prominent().width(add_w)).clicked {
            a.dlg = Dlg::Edit(None);
            a.url.clear();
            a.name.clear();
            a.focus = 0;
        }
    });
    if a.open_folder.is_none() {
        x -= h + 8.0;
        ui.in_rect("links new folder", Rect::from_min_size(vec2(x, rect.center().y - h * 0.5), Vec2::splat(h)), |ui| {
            if ui.add(Button::icon_only(Icon::Plus)).clicked() {
                a.dlg = Dlg::Folder(None);
                a.name.clear();
                a.focus = 0;
            }
        });
    }
    back
}

fn title(ui: &mut Ui, name: &str) {
    let width = ui.available_width() - 8.0;
    let mut size = 44.0;
    while size > 24.0 && ui.layout_text(name, &Face::Outfit(500).at(size)).size.x > width {
        size -= 1.0;
    }
    ui.space(14.0);
    let l = ui.layout_text(name, &Face::Outfit(500).at(size).truncate(width));
    let r = ui.allocate(vec2(width, l.size.y + 10.0));
    hero_text(ui, vec2(r.min.x + 2.0, r.min.y), &l, 1.0);
}

fn body(ui: &mut Ui, a: &mut Ask, data: &mut Data) {
    let lib = data.saved_links.clone();
    let here = a.open_folder.clone();
    let links: Vec<&SavedLink> = lib.links.iter().filter(|l| l.folder == here).collect();
    let folders: &[LinkFolder] = if here.is_none() { &lib.folders } else { &[] };
    if links.is_empty() && folders.is_empty() {
        ui.space(30.0);
        let w = ui.available_width();
        let m = ui.allocate(vec2(w, 110.0));
        mascot::show(ui, "links empty bot", Rect::from_center_size(m.center(), Vec2::splat(96.0)), "square", Mood::Idle, false, None, 1.0);
        ui.space(8.0);
        let ink = ui.surface.text_color();
        ui.styled_text(
            tr("saved_links_empty"),
            TextStyle::new(15.0).align(TextAlign::Center),
            ink.fade(0.6),
        );
        return;
    }
    rows::panel(ui, |ui, list| {
        for f in folders {
            let r = list.nav(ui, Row::new(&f.name).icon(Icon::Folder, Color::ORANGE).chevron());
            if r.clicked {
                a.open_folder = Some(f.id.clone());
            }
            more(ui, r.rect, ("folder more", f.id.as_str()), |ui| {
                let mut close = false;
                if ui.add(MenuItem::new(tr("common_rename")).icon(Icon::Pencil)).clicked() {
                    a.dlg = Dlg::Folder(Some(f.id.clone()));
                    a.name = f.name.clone();
                    a.focus = 0;
                    close = true;
                }
                menu_divider(ui);
                if ui.add(MenuItem::new(tr("folder_delete")).icon(Icon::Trash).destructive()).clicked() {
                    a.dlg = Dlg::DeleteFolder(f.id.clone());
                    close = true;
                }
                close
            });
        }
        for l in &links {
            let host = host_of(&l.url);
            let (label, note) = if l.title.trim().is_empty() { (host, l.url.as_str()) } else { (l.title.as_str(), host) };
            let r = list.nav(ui, Row::new(label).note(note).icon(Icon::Link, Color::BLUE));
            if r.clicked {
                ui.ctx.host_commands.push(rust_glass::context::HostCommand::OpenUrl(l.url.clone()));
            }
            more(ui, r.rect, ("link more", l.id.as_str()), |ui| {
                let mut close = false;
                let quick = [
                    (Icon::Search, tr("photo_preview")),
                    (Icon::Copy, tr("rs_copy")),
                    (Icon::Pencil, tr("preview_edit")),
                ];
                match MenuActions::new(&quick).show(ui) {
                    Some(0) => {
                        a.dlg = Dlg::Preview(l.url.clone());
                        close = true;
                    }
                    Some(1) => {
                        ui.ctx.copy_text(l.url.clone());
                        ui.ctx.toast(Some(Icon::Copy), tr("msg_copied"));
                        close = true;
                    }
                    Some(_) => {
                        a.dlg = Dlg::Edit(Some(l.id.clone()));
                        a.url = l.url.clone();
                        a.name = l.title.clone();
                        a.focus = 0;
                        close = true;
                    }
                    None => {}
                }
                menu_divider(ui);
                if ui.add(MenuItem::new(tr("home_open_with")).icon(Icon::Share).chevron()).clicked() {
                    open_with(ui.ctx, &l.url);
                    close = true;
                }
                if ui.add(MenuItem::new(tr("folder_move")).icon(Icon::Folder).chevron()).clicked() {
                    a.dlg = Dlg::Move(l.id.clone());
                    close = true;
                }
                menu_divider(ui);
                if ui.add(MenuItem::new(tr("common_delete")).icon(Icon::Trash).destructive()).clicked() {
                    a.dlg = Dlg::DeleteLink(l.id.clone());
                    close = true;
                }
                close
            });
        }
    });
}

/// Opens the address in an app the person picks (Kotlin `openWebLink(chooseApp = true)`):
/// the host's chooser on Android, the default browser elsewhere.
fn open_with(ctx: &mut Context, url: &str) {
    let go = if crate::host::ANDROID {
        let mut q = String::new();
        for b in url.bytes() {
            if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                q.push(b as char);
            } else {
                q.push_str(&format!("%{b:02X}"));
            }
        }
        format!("{}openurl?choose=1&url={q}", crate::host::PREFIX)
    } else {
        url.to_string()
    };
    ctx.host_commands.push(rust_glass::context::HostCommand::OpenUrl(go));
}

/// The ⋯ menu at the end of a row.
fn more(ui: &mut Ui, row: Rect, id: impl std::hash::Hash, rows_fn: impl FnOnce(&mut Ui) -> bool) {
    let at = Rect::from_center_size(vec2(row.max.x - 26.0, row.center().y), Vec2::splat(36.0));
    let id = ui.make_id(id);
    ui.in_rect(id, at, |ui| {
        let mut close = false;
        let menu = MenuButton::new("").icon(Icon::Ellipsis).menu_width(220.0).show(ui, |ui| {
            close = rows_fn(ui);
        });
        if close {
            ui.ctx.set_popup(menu.id, false);
        }
    });
}

fn dialogs(ctx: &mut Context, data: &mut Data, a: &mut Ask) {
    match a.dlg.clone() {
        Dlg::None => {}
        Dlg::Preview(url) => {
            let mut open = true;
            let p = alert(
                ctx,
                Id::new("link preview alert"),
                &mut open,
                host_of(&url),
                &url,
                &[tr("web_copy"), tr("web_open")],
            );
            match p {
                Some(0) => {
                    ctx.copy_text(url.clone());
                    ctx.toast(Some(Icon::Copy), tr("msg_copied"));
                }
                Some(_) => ctx.host_commands.push(rust_glass::context::HostCommand::OpenUrl(url.clone())),
                None => {}
            }
            if !open || p.is_some() {
                a.dlg = Dlg::None;
            }
        }
        Dlg::Edit(id) => edit_dialog(ctx, data, a, id),
        Dlg::Folder(id) => folder_dialog(ctx, data, a, id),
        Dlg::Move(id) => move_sheet(ctx, data, a, id),
        Dlg::DeleteLink(id) => {
            let mut open = true;
            let p = alert(
                ctx,
                Id::new("link delete alert"),
                &mut open,
                tr("saved_links_delete"),
                "",
                &[tr("common_cancel"), tr("common_delete")],
            );
            if p == Some(1) {
                data.saved_links.links.retain(|l| l.id != id);
                ctx.haptic(Feel::Reject);
            }
            if !open || p.is_some() {
                a.dlg = Dlg::None;
            }
        }
        Dlg::DeleteFolder(id) => {
            let mut open = true;
            let p = alert(
                ctx,
                Id::new("link folder delete alert"),
                &mut open,
                tr("folder_delete_title"),
                tr("saved_links_delete_folder_body"),
                &[tr("common_cancel"), tr("common_delete")],
            );
            if p == Some(1) {
                data.saved_links.folders.retain(|f| f.id != id);
                for l in &mut data.saved_links.links {
                    if l.folder.as_deref() == Some(id.as_str()) {
                        l.folder = None;
                    }
                }
                ctx.haptic(Feel::Reject);
            }
            if !open || p.is_some() {
                a.dlg = Dlg::None;
            }
        }
    }
}

/// A dialog with one or two fields, Cancel and Save. Returns Some(true) for Save.
fn fields_dialog(
    ctx: &mut Context,
    key: &'static str,
    heading: &str,
    a: &mut Ask,
    with_url: bool,
    valid: bool,
    hint: &str,
) -> Option<bool> {
    let id = Id::new(key);
    let mut open = true;
    let first = a.focus < 3;
    a.focus += 1;
    let mut answer = None;
    let (mut url, mut name) = (std::mem::take(&mut a.url), std::mem::take(&mut a.name));
    modal(ctx, id, &mut open, 330.0, |ui| {
        ui.spacing = 12.0;
        let ink = ui.surface.text_color();
        ui.styled_text(heading, TextStyle::new(17.0).weight(Weight::Semibold).align(TextAlign::Center), ink);
        let width = ui.available_width();
        let mut field = |ui: &mut Ui, n: &str, text: &mut String, hint: &str, focus: bool| {
            let r = ui.allocate(vec2(width, 46.0));
            ui.painter().fill(r, 14.0, ink.fade(0.08));
            ui.in_rect(n, r.shrink2(vec2(14.0, 0.0)), |ui| {
                let out = Field::new(ui.make_id(n), text)
                    .style(TextStyle::new(16.0))
                    .hint(hint)
                    .focus(focus)
                    .caret_at_end(true)
                    .width(width - 28.0)
                    .min_height(46.0)
                    .centered()
                    .show(ui);
                if out.enter && valid {
                    answer = Some(true);
                }
            });
        };
        if with_url {
            field(ui, "link url", &mut url, tr("edit_link_address"), first);
            if !url.trim().is_empty() && !valid {
                ui.styled_text(tr("saved_links_invalid"), TextStyle::new(12.5), ink.fade(0.6));
            }
            field(ui, "link title", &mut name, hint, false);
        } else {
            field(ui, "link folder name", &mut name, hint, first);
        }
        let gap = 10.0;
        let each = (width - gap) / 2.0;
        ui.horizontal(|ui| {
            if ui.add(Button::new(tr("common_cancel")).width(each)).clicked {
                answer = Some(false);
            }
            let ok = ui.add_enabled(valid, |ui| ui.add(Button::new(tr("common_save")).prominent().width(each)));
            if ok.clicked {
                answer = Some(true);
            }
        });
    });
    if name.chars().count() > 120 {
        name = name.chars().take(120).collect();
    }
    a.url = url;
    a.name = name;
    if !open && answer.is_none() {
        answer = Some(false);
    }
    answer
}

fn edit_dialog(ctx: &mut Context, data: &mut Data, a: &mut Ask, id: Option<String>) {
    let clean = address(&a.url);
    let heading = tr(if id.is_none() { "edit_add_link" } else { "saved_links_edit" });
    let hint = tr("saved_links_title_hint");
    let Some(save) = fields_dialog(ctx, "link edit dialog", heading, a, true, clean.is_some(), hint) else { return };
    if let (true, Some(url)) = (save, clean) {
        let title = a.name.trim().to_string();
        match id {
            Some(id) => {
                if let Some(l) = data.saved_links.links.iter_mut().find(|l| l.id == id) {
                    l.url = url;
                    l.title = title;
                }
            }
            None => {
                let new = SavedLink { id: format!("l{}", data.new_id()), url, title, folder: a.open_folder.clone() };
                data.saved_links.links.insert(0, new);
            }
        }
        ctx.haptic(Feel::Confirm);
    }
    a.dlg = Dlg::None;
}

fn folder_dialog(ctx: &mut Context, data: &mut Data, a: &mut Ask, id: Option<String>) {
    let valid = !a.name.trim().is_empty();
    let heading = tr(if id.is_none() { "folder_new" } else { "common_rename" });
    let Some(save) = fields_dialog(ctx, "link folder dialog", heading, a, false, valid, tr("folder_name_hint")) else {
        return;
    };
    if save && valid {
        let name = a.name.trim().to_string();
        match id {
            Some(id) => {
                if let Some(f) = data.saved_links.folders.iter_mut().find(|f| f.id == id) {
                    f.name = name;
                }
            }
            None => {
                let f = LinkFolder { id: format!("f{}", data.new_id()), name };
                data.saved_links.folders.push(f);
            }
        }
        ctx.haptic(Feel::Confirm);
    }
    a.dlg = Dlg::None;
}

fn move_sheet(ctx: &mut Context, data: &mut Data, a: &mut Ask, id: String) {
    let mut open = true;
    let folders = data.saved_links.folders.clone();
    let current = data.saved_links.links.iter().find(|l| l.id == id).and_then(|l| l.folder.clone());
    let height = (110.0 + (folders.len() + 1) as f32 * 52.0).min(ctx.screen.height() * 0.7);
    let mut pick: Option<Option<String>> = None;
    sheet(ctx, Id::new("link move sheet"), &mut open, 380.0, height, |ui| {
        ui.heading(tr("folder_move"));
        ui.space(6.0);
        ScrollArea::new().id("link move rows").hide_bars().fade(8.0, 16.0).show(ui, |ui| {
            let ink = ui.surface.text_color();
            let mut row = |ui: &mut Ui, n: usize, icon: Icon, label: &str, ticked: bool| -> bool {
                let rect = ui.allocate(vec2(ui.available_width(), 48.0));
                let r = ui.interact(ui.make_id(("link pick", n)), rect, Sense::Click);
                ui.painter().icon(vec2(rect.min.x + 22.0, rect.center().y), 20.0, icon, ink.fade(0.85));
                let l = ui.layout_text(label, &TextStyle::new(16.0).truncate(rect.width() - 90.0));
                ui.painter().text(vec2(rect.min.x + 48.0, rect.center().y - l.size.y * 0.5), &l, ink);
                if ticked {
                    ui.painter().icon(vec2(rect.max.x - 20.0, rect.center().y), 18.0, Icon::Check, Color::BLUE);
                }
                r.clicked
            };
            if row(ui, 0, Icon::Link, tr("saved_links_no_folder"), current.is_none()) {
                pick = Some(None);
            }
            for (i, f) in folders.iter().enumerate() {
                if row(ui, i + 1, Icon::Folder, &f.name, current.as_deref() == Some(f.id.as_str())) {
                    pick = Some(Some(f.id.clone()));
                }
            }
        });
    });
    if let Some(to) = pick {
        if let Some(l) = data.saved_links.links.iter_mut().find(|l| l.id == id) {
            l.folder = to;
        }
        ctx.haptic(Feel::Confirm);
        open = false;
    }
    if !open {
        a.dlg = Dlg::None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses() {
        assert_eq!(address(" https://a.com/x ").as_deref(), Some("https://a.com/x"));
        assert_eq!(address("a.com").as_deref(), Some("https://a.com"));
        assert_eq!(address("not a link"), None);
        assert_eq!(address("https://"), None);
        assert_eq!(address("localhost"), None);
    }
}
