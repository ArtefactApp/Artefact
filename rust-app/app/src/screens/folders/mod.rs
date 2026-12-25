//! Folders on the desk (Kotlin `DeskFolders.kt`, #192): a folder's own page
//! (Back, its ⋯ menu, its name as the desk's big title, its notes and
//! documents as desk cards, or a sleepy mascot when it is empty), and the
//! dialogs every page can ask for: naming a folder, its icon, deleting it, and
//! the picker that puts a note in one.
//!
//! The folders live in `mock::Data::folders` and are kept by `store.rs`.

#[cfg(test)]
mod tests;

use rust_glass::prelude::*;
use rust_glass::widgets::dialog::{alert, modal, sheet};
use rust_glass::widgets::menu::{MenuButton, MenuItem, context_menu};
use rust_glass::widgets::press::flat_press;

use crate::kit::field::Field;
use crate::kit::fonts::Face;
use crate::kit::mascot::{self, Mood};
use crate::kit::rows;
use crate::kit::text::{backdrop_dark, hero_text};
use crate::mock::{Data, FOLDER_ICONS, FolderId};
use crate::screens::home::cards;
use crate::screens::home::model::{self, Card};
use crate::screens::home::{GAP, MARGIN, column_width, columns, masonry};
use crate::shell::{Nav, Route};

/// The line icon drawn for each of the Kotlin app's folder emoji.
const ICONS: [Icon; 16] = [
    Icon::Folder,
    Icon::Layers,
    Icon::Pencil,
    Icon::Star,
    Icon::Eye,
    Icon::Drop,
    Icon::Grid,
    Icon::Sliders,
    Icon::Flash,
    Icon::Sun,
    Icon::Palette,
    Icon::Music,
    Icon::Calendar,
    Icon::Home,
    Icon::Plane,
    Icon::Heart,
];

/// The pictures folders wear as icons, uploaded once.
#[derive(Clone, Default)]
struct Pics(std::collections::HashMap<String, Option<ImageId>>);

/// Draws a folder's icon centred at `at`, `size` points: its line icon, or the owner's own picture
/// (`img:` and a file in the data folder) as a rounded square.
pub fn draw_icon(ui: &mut Ui, data_dir: Option<&std::path::Path>, at: Vec2, size: f32, emoji: &str, tint: Color) {
    if let Some(file) = emoji.strip_prefix("img:") {
        let key = Id::new("artefact folder pictures");
        let mut pics: Pics = ui.ctx.get(key);
        if !pics.0.contains_key(file) {
            let loaded = data_dir.and_then(|d| image::open(d.join(file)).ok()).map(|img| {
                let rgba = img.to_rgba8();
                ui.ctx.add_dynamic_image(rgba.width(), rgba.height(), rgba.into_raw())
            });
            pics.0.insert(file.to_string(), loaded);
        }
        let shown = pics.0.get(file).copied().flatten();
        ui.ctx.set(key, pics);
        let r = Rect::from_center_size(at, Vec2::splat(size));
        match shown {
            Some(i) => ui.painter().image(r, size * 0.22, i, rust_glass::rect(0.0, 0.0, 1.0, 1.0), Color::WHITE),
            None => ui.painter().icon(at, size, Icon::Folder, tint),
        }
    } else {
        let icon = match emoji {
            "plus" => Icon::Plus,
            "minus" => Icon::Minus,
            e => icon_of(e),
        };
        ui.painter().icon(at, size, icon, tint);
    }
}

/// Keeps the picture the owner picked as folder `id`'s icon: a square of 192 pixels in the data folder.
fn keep_picture(data: &mut Data, id: FolderId, w: usize, h: usize, rgba: Vec<u8>) -> bool {
    let Some(dir) = data.data_dir.clone() else { return false };
    let Some(img) = image::RgbaImage::from_raw(w as u32, h as u32, rgba) else { return false };
    let side = w.min(h) as u32;
    let sq = image::imageops::crop_imm(&img, (w as u32 - side) / 2, (h as u32 - side) / 2, side, side).to_image();
    let sq = image::imageops::resize(&sq, 192, 192, image::imageops::FilterType::Triangle);
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    let name = format!("folder-icons/{}-{stamp}.png", id.0);
    let path = dir.join(&name);
    if let Some(p) = path.parent() {
        let _ = std::fs::create_dir_all(p);
    }
    if sq.save(&path).is_err() {
        return false;
    }
    if let Some(f) = data.folder_mut(id) {
        if let Some(old) = f.icon.strip_prefix("img:") {
            let _ = std::fs::remove_file(dir.join(old));
        }
        f.icon = format!("img:{name}");
    }
    true
}

/// The icon a folder wears for its `emoji` (the plain folder for any other).
pub fn icon_of(emoji: &str) -> Icon {
    FOLDER_ICONS.iter().position(|e| *e == emoji).map_or(Icon::Folder, |i| ICONS[i])
}

#[derive(Default)]
pub struct State {
    /// When the page was opened, for the cards' fade in.
    shown_at: Option<(FolderId, f64)>,
    /// A card carried by its grip.
    drag: Option<Drag>,
}

/// A card being carried to a new place in its folder.
struct Drag {
    key: String,
    /// The pointer's place on the card when it was picked up.
    grab: Vec2,
    /// The live order of the cards' keys.
    order: Vec<String>,
    last_over: Option<String>,
}

/// The grip of a card: the corner it is picked up by.
fn grip_of(card: Rect) -> Rect {
    Rect::from_center_size(vec2(card.max.x - 22.0, card.min.y + 22.0), Vec2::splat(36.0))
}

// ------------------------------------------------------------ the dialogs

/// What naming a folder is for.
#[derive(Clone, Debug, PartialEq, Default)]
enum Naming {
    #[default]
    None,
    /// A new folder, which then takes the note with this desk key in, or opens.
    New(Option<String>),
    Rename(FolderId),
}

/// The dialogs asked for, kept in the context so any page can ask.
#[derive(Clone, Default)]
struct Ask {
    naming: Naming,
    name: String,
    focus: u32,
    icon_for: Option<FolderId>,
    /// The folder waiting for the picture the photo picker is to give.
    picture_for: Option<FolderId>,
    deleting: Option<FolderId>,
    /// The picker, open for the note with this desk key.
    picking: Option<String>,
}

fn with<R>(ctx: &mut Context, f: impl FnOnce(&mut Ask) -> R) -> R {
    let key = Id::new("artefact folders ask");
    let mut a: Ask = ctx.get(key);
    let out = f(&mut a);
    ctx.set(key, a);
    out
}

/// Opens the folder picker for the note with desk key `key`.
pub fn pick_for(ctx: &mut Context, key: String) {
    with(ctx, |a| a.picking = Some(key));
}

/// Opens the New folder dialog (the new folder opens when made).
pub fn ask_new(ctx: &mut Context) {
    with(ctx, |a| {
        a.naming = Naming::New(None);
        a.name.clear();
        a.focus = 0;
    });
}

/// The rows of a folder's menu: on its own page, ways to make something in it
/// first; on the desk, Open. Returns true when a row was chosen.
pub fn folder_menu(ui: &mut Ui, id: FolderId, nav: &mut Nav, on_page: bool) -> bool {
    let mut close = false;
    if on_page {
        for (label, icon, what) in [
            ("New note", Icon::Pencil, 0u8),
            ("New to-do list", Icon::Check, 1),
            ("New mind map", Icon::Layers, 2),
        ] {
            if ui.add(MenuItem::new(label).icon(icon)).clicked() {
                with(ui.ctx, |a| a.picking = None);
                ui.ctx.set(Id::new("artefact folders make"), Some((id, what)));
                close = true;
            }
        }
    } else if ui.add(MenuItem::new("Open").icon(Icon::Folder)).clicked() {
        nav.push(Route::Folder(id));
        close = true;
    }
    if ui.add(MenuItem::new("Rename").icon(Icon::Pencil)).clicked() {
        with(ui.ctx, |a| {
            a.naming = Naming::Rename(id);
            a.name.clear();
            a.focus = 0;
        });
        close = true;
    }
    if ui.add(MenuItem::new("Change icon").icon(Icon::Palette)).clicked() {
        with(ui.ctx, |a| a.icon_for = Some(id));
        close = true;
    }
    ui.separator();
    if ui.add(MenuItem::new("Delete folder").icon(Icon::Trash).destructive()).clicked() {
        with(ui.ctx, |a| a.deleting = Some(id));
        close = true;
    }
    close
}

/// Makes a note, list or map (`what` 0, 1, 2) in folder `id` and opens it.
fn make_in(data: &mut Data, nav: &mut Nav, id: FolderId, what: u8) {
    let (key, route) = match what {
        1 => {
            let l = data.new_todo();
            (Card::Todo(l).key(), Route::Todo(l))
        }
        2 => {
            let m = data.new_map();
            (Card::Map(m).key(), Route::MindMap(m))
        }
        _ => {
            let n = data.new_note();
            (Card::Note(n).key(), Route::Note(n))
        }
    };
    data.put_in_folder(&key, Some(id));
    nav.push(route);
}

/// The folders' dialogs, from any page. Drawn after the screens.
pub fn overlays(ctx: &mut Context, nav: &mut Nav, data: &mut Data) {
    // Something to make in a folder, asked by its page's menu.
    let make: Option<(FolderId, u8)> = ctx.get(Id::new("artefact folders make"));
    if let Some((id, what)) = make {
        ctx.set(Id::new("artefact folders make"), None::<(FolderId, u8)>);
        make_in(data, nav, id, what);
    }
    let mut a = with(ctx, |a| a.clone());
    if let (Some(f), Some(p)) = (a.picture_for, a.picture_for.and(crate::host::take_picked())) {
        a.picture_for = None;
        match p {
            crate::host::Picked::Image { w, h, rgba } => {
                if keep_picture(data, f, w, h, rgba) {
                    ctx.haptic(Feel::Confirm);
                } else {
                    ctx.toast(Some(Icon::Warning), "Couldn’t keep this picture.");
                }
            }
            crate::host::Picked::Cancelled => {}
            crate::host::Picked::Failed => ctx.toast(Some(Icon::Warning), "Couldn’t read this picture."),
        }
    }
    naming(ctx, nav, data, &mut a);
    icon_sheet(ctx, data, &mut a);
    delete_alert(ctx, nav, data, &mut a);
    picker(ctx, nav, data, &mut a);
    with(ctx, |s| *s = a);
}

/// Naming a new folder, or renaming one.
fn naming(ctx: &mut Context, nav: &mut Nav, data: &mut Data, a: &mut Ask) {
    let id = Id::new("folder name dialog");
    let mut open = a.naming != Naming::None;
    if !open && !ctx.popup_open(id) {
        return;
    }
    let renaming = match a.naming {
        Naming::Rename(f) => Some(f),
        _ => None,
    };
    if open && a.focus == 0 && let Some(f) = renaming.and_then(|f| data.folder(f)) {
        a.name = f.name.clone();
    }
    let first = a.focus < 3;
    if open {
        a.focus += 1;
    }
    let mut answer = None;
    let mut name = std::mem::take(&mut a.name);
    modal(ctx, id, &mut open, 320.0, |ui| {
        ui.spacing = 12.0;
        ui.align = Align::Center;
        let tile = ui.allocate(Vec2::splat(rows::TILE + 8.0));
        let (icon, tone) = if renaming.is_some() { (Icon::Pencil, Color::PURPLE) } else { (Icon::Folder, Color::GREEN) };
        rows::icon_tile(ui, tile.center(), icon, tone);
        let ink = ui.surface.text_color();
        let title = if renaming.is_some() { "Rename" } else { "New folder" };
        ui.styled_text(title, TextStyle::new(17.0).weight(Weight::Semibold).align(TextAlign::Center), ink);
        ui.align = Align::Start;
        let width = ui.available_width();
        let field = ui.allocate(vec2(width, 46.0));
        ui.painter().fill(field, 14.0, ink.fade(0.08));
        let valid = !name.trim().is_empty();
        ui.in_rect("folder name field", field.shrink2(vec2(14.0, 0.0)), |ui| {
            let fid = ui.make_id("folder name");
            let out = Field::new(fid, &mut name)
                .style(TextStyle::new(16.0))
                .hint("Folder name")
                .focus(first)
                .caret_at_end(true)
                .width(width - 28.0)
                .show(ui);
            if out.enter && valid {
                answer = Some(true);
            }
        });
        if name.chars().count() > 80 {
            name = name.chars().take(80).collect();
        }
        ui.space(2.0);
        let gap = 10.0;
        let each = (width - gap) / 2.0;
        ui.spacing = gap;
        ui.horizontal(|ui| {
            if ui.add(Button::new("Cancel").width(each)).clicked {
                answer = Some(false);
            }
            let label = if renaming.is_some() { "Done" } else { "Create" };
            let ok = ui.add_enabled(valid, |ui| ui.add(Button::new(label).prominent().width(each)));
            if ok.clicked {
                answer = Some(true);
            }
        });
    });
    if answer == Some(true) {
        match a.naming.clone() {
            Naming::Rename(f) => {
                if data.rename_folder(f, &name) {
                    ctx.haptic(Feel::Confirm);
                }
            }
            Naming::New(then) => {
                if let Some(f) = data.new_folder(&name) {
                    ctx.haptic(Feel::Confirm);
                    match then {
                        Some(key) => {
                            data.put_in_folder(&key, Some(f));
                            let n = data.folder(f).map_or_else(String::new, |f| f.name.clone());
                            ctx.toast(Some(Icon::Folder), format!("Added to {n}"));
                        }
                        None => nav.push(Route::Folder(f)),
                    }
                }
            }
            Naming::None => {}
        }
    }
    if answer.is_some() || !open {
        a.naming = Naming::None;
        a.focus = 0;
        name.clear();
    }
    a.name = name;
}

/// A folder's icon: one of sixteen.
fn icon_sheet(ctx: &mut Context, data: &mut Data, a: &mut Ask) {
    let id = Id::new("folder icon sheet");
    let mut open = a.icon_for.is_some();
    if !open && !ctx.popup_open(id) {
        return;
    }
    let target = a.icon_for;
    let (name, current) =
        target.and_then(|f| data.folder(f)).map_or((String::new(), String::new()), |f| (f.name.clone(), f.icon.clone()));
    let mut chosen: Option<&'static str> = None;
    let mut want_picture = false;
    sheet(ctx, id, &mut open, 380.0, 470.0, |ui| {
        ui.heading("Folder icon");
        ui.secondary(&name);
        ui.space(10.0);
        let w = ui.available_width();
        let gap = 8.0;
        let cell = vec2((w - gap * 3.0) / 4.0, 58.0);
        let grid = ui.allocate(vec2(w, cell.y * 4.0 + gap * 3.0));
        let ink = ui.surface.text_color();
        for (i, emoji) in FOLDER_ICONS.iter().enumerate() {
            let at = grid.min + vec2((i % 4) as f32 * (cell.x + gap), (i / 4) as f32 * (cell.y + gap));
            let r = Rect::from_min_size(at, cell);
            let hit = ui.interact(ui.make_id(("folder icon", i)), r, Sense::Click);
            let sink = flat_press(ui.ctx, &hit);
            let shown = r.scale_from_center(sink, sink);
            let on = current == *emoji;
            let mut p = ui.painter();
            if on {
                p.fill(shown, 18.0, Color::BLUE.fade(0.18));
                p.stroke(shown, 18.0, 2.0, Color::BLUE);
            } else {
                p.fill(shown, 18.0, ink.fade(0.05));
            }
            p.icon(shown.center(), 28.0, ICONS[i], if on { Color::BLUE } else { ink.fade(0.85) });
            if hit.clicked {
                chosen = Some(*emoji);
            }
        }
        ui.space(10.0);
        if ui.add(Button::new("Choose a picture").large()).clicked() {
            want_picture = true;
        }
    });
    if want_picture && let Some(f) = target {
        crate::host::pick_image(ctx);
        a.picture_for = Some(f);
        open = false;
    }
    if let (Some(e), Some(f)) = (chosen, target) {
        if let Some(folder) = data.folder_mut(f) {
            folder.icon = e.to_string();
        }
        ctx.haptic(Feel::Tap);
        open = false;
    }
    if !open {
        a.icon_for = None;
    }
}

/// Deleting a folder: what was in it goes back to the desk.
fn delete_alert(ctx: &mut Context, nav: &mut Nav, data: &mut Data, a: &mut Ask) {
    let Some(f) = a.deleting else { return };
    let name = data.folder(f).map_or_else(String::new, |f| f.name.clone());
    let mut open = true;
    let body = format!("What's in {name} goes back to the desk. No note or file is deleted.");
    let picked =
        alert(ctx, Id::new("folder delete alert"), &mut open, "Delete this folder?", &body, &["Cancel", "Delete"]);
    if picked == Some(1) {
        data.delete_folder(f);
        ctx.haptic(Feel::Reject);
        if nav.current() == Route::Folder(f) {
            nav.back();
        }
    }
    if !open || picked.is_some() {
        a.deleting = None;
    }
}

/// Puts the note with desk key `key`, or the document `file` ("file:" keys), in a folder.
fn put_in(data: &mut Data, key: &str, file: &Option<String>, to: Option<FolderId>) {
    match file {
        None => data.put_in_folder(key, to),
        Some(name) => {
            let doc = data.documents.iter().find(|d| d.name == *name).map(|d| (d.id, u64::from(d.size_kb) * 1024));
            let path = doc
                .and_then(|(id, _)| data.backend.path(id))
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default();
            let size = doc.map_or(0, |d| d.1);
            data.put_file_in_folder(crate::mock::FolderFile { name: name.clone(), path, size }, to);
        }
    }
}

/// Which folder: the folders (icon and name, a tick by the one it is in), a
/// new one, and Take out of folder when it is in one.
fn picker(ctx: &mut Context, nav: &mut Nav, data: &mut Data, a: &mut Ask) {
    let id = Id::new("folder picker");
    let mut open = a.picking.is_some();
    if !open && !ctx.popup_open(id) {
        return;
    }
    let key = a.picking.clone().unwrap_or_default();
    let file = key.strip_prefix("file:").map(String::from);
    let current = match &file {
        Some(name) => data.folder_holding_file(name),
        None => data.folder_holding(&key),
    };
    let rows_n = data.folders.len() + 1 + usize::from(current.is_some());
    let height = (110.0 + rows_n as f32 * 52.0).min(ctx.screen.height() * 0.7);
    enum Pick {
        Into(FolderId),
        New,
        Out,
    }
    let mut pick = None;
    let folders: Vec<(FolderId, String, String)> =
        data.folders.iter().rev().map(|f| (f.id, f.name.clone(), f.icon.clone())).collect();
    sheet(ctx, id, &mut open, 380.0, height, |ui| {
        ui.heading(if current.is_some() { "Move to folder" } else { "Add to folder" });
        ui.space(6.0);
        ScrollArea::new().id("folder picker rows").hide_bars().fade(8.0, 16.0).show(ui, |ui| {
            let ink = ui.surface.text_color();
            let dir = data.data_dir.clone();
            let row = |ui: &mut Ui, n: usize, icon: &str, label: &str, ticked: bool| -> bool {
                let rect = ui.allocate(vec2(ui.available_width(), 48.0));
                let r = ui.interact(ui.make_id(("pick row", n)), rect, Sense::Click);
                let sink = flat_press(ui.ctx, &r);
                let shown = rect.scale_from_center(sink, sink);
                draw_icon(ui, dir.as_deref(), vec2(shown.min.x + 22.0, shown.center().y), 20.0, icon, ink.fade(0.85));
                let l = ui.layout_text(label, &TextStyle::new(16.0).truncate(shown.width() - 90.0));
                ui.painter().text(vec2(shown.min.x + 48.0, shown.center().y - l.size.y * 0.5), &l, ink);
                if ticked {
                    ui.painter().icon(vec2(shown.max.x - 20.0, shown.center().y), 18.0, Icon::Check, Color::BLUE);
                }
                r.clicked
            };
            for (i, (fid, name, icon)) in folders.iter().enumerate() {
                if row(ui, i, icon, name, current == Some(*fid)) {
                    pick = Some(Pick::Into(*fid));
                }
            }
            if row(ui, 1000, "plus", "New folder…", false) {
                pick = Some(Pick::New);
            }
            if current.is_some() && row(ui, 1001, "minus", "Take out of folder", false) {
                pick = Some(Pick::Out);
            }
        });
    });
    match pick {
        Some(Pick::Into(f)) => {
            let moved = current.is_some();
            put_in(data, &key, &file, Some(f));
            let n = data.folder(f).map_or_else(String::new, |f| f.name.clone());
            ctx.haptic(Feel::Confirm);
            ctx.toast(Some(Icon::Folder), if moved { format!("Moved to {n}") } else { format!("Added to {n}") });
            open = false;
        }
        Some(Pick::New) => {
            a.naming = Naming::New(Some(key.clone()));
            a.name.clear();
            a.focus = 0;
            open = false;
        }
        Some(Pick::Out) => {
            put_in(data, &key, &file, None);
            ctx.haptic(Feel::Tap);
            if let Route::Folder(_) = nav.current() {
                ctx.toast(Some(Icon::Folder), "Back on the desk");
            }
            open = false;
        }
        None => {}
    }
    if !open {
        a.picking = None;
    }
}

// ------------------------------------------------------------ the page

pub fn show(state: &mut State, id: FolderId, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data) {
    let Some(folder) = data.folder(id).cloned() else {
        if nav.can_back() {
            nav.back();
        }
        return;
    };
    if state.shown_at.is_none_or(|(f, _)| f != id) {
        state.shown_at = Some((id, ctx.time));
    }
    let since = (ctx.time - state.shown_at.map_or(ctx.time, |s| s.1)) as f32;
    let page = Rect { min: vec2(area.min.x, ctx.screen.min.y), max: vec2(area.max.x, ctx.screen.max.y) };
    let top = area.min.y - ctx.screen.min.y;
    let bottom = ctx.screen.max.y - area.max.y;
    let mut back = false;
    region(ctx, ("folder page", id.0), page, |ui| {
        ScrollArea::new()
            .id("folder page scroll")
            .insets(0.0, bottom + 24.0)
            .content_width(crate::screens::home::CONTENT_MAX)
            .hide_bars()
            .fade(top + 16.0, bottom + 40.0)
            .show(ui, |ui| {
                ui.spacing = 0.0;
                ui.space(top + 8.0);
                ui.padded(vec2(MARGIN, 0.0), |ui| {
                    back = header(ui, id, nav);
                    title(ui, &folder.name);
                    ui.space(18.0);
                    let cards = model::folder_cards(data, id);
                    if cards.is_empty() {
                        empty(ui, nav, data, id, since);
                    } else {
                        grid(ui, state, id, nav, data, &cards, since);
                    }
                });
            });
    });
    if back {
        nav.back();
    }
}

/// Back where the desk's mark is, the folder's ⋯ menu where the desk's menu is.
fn header(ui: &mut Ui, id: FolderId, nav: &mut Nav) -> bool {
    let w = ui.available_width();
    let rect = ui.allocate(vec2(w, 50.0));
    let h = ui.ctx.theme.control_height;
    let mut back = false;
    let b = Rect::from_min_size(vec2(rect.min.x + 2.0, rect.center().y - h * 0.5), Vec2::splat(h));
    ui.in_rect("folder back", b, |ui| {
        if ui.add(Button::icon_only(Icon::ChevronLeft).back_beat()).clicked() {
            back = true;
        }
    });
    let m = Rect::from_min_size(vec2(rect.max.x - h - 2.0, rect.center().y - h * 0.5), Vec2::splat(h));
    ui.in_rect("folder more", m, |ui| {
        let mut close = false;
        let menu = MenuButton::new("").icon(Icon::Ellipsis).menu_width(230.0).show(ui, |ui| {
            close = folder_menu(ui, id, nav, true);
        });
        if close {
            ui.ctx.set_popup(menu.id, false);
        }
    });
    back
}

/// The folder's name in the desk's big title (the All shelf's face), on one
/// line at the largest size that fits, down to 24.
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
    let id = ui.next_id();
    if let Some(n) = ui.access(id, rust_glass::accessibility::Role::Heading, r) {
        n.label(name);
    }
}

/// How far the page's content has faded in, `since` seconds after it opened.
fn fade_in(ui: &mut Ui, since: f32, delay: f32) -> f32 {
    use rust_glass::motion::{fluid, tween};
    let m = ui.ctx.theme.motion_duration;
    let p = tween(since - delay, fluid::FADE, m, &fluid::FADE_CURVE);
    if p < 1.0 {
        ui.ctx.request_repaint();
    }
    p
}

/// The folder's cards, two columns as on the desk.
fn grid(ui: &mut Ui, state: &mut State, folder: FolderId, nav: &mut Nav, data: &mut Data, list: &[Card], since: f32) {
    let mut list: Vec<Card> = list.to_vec();
    if let Some(d) = &state.drag {
        let mut ordered: Vec<Card> = d.order.iter().filter_map(|k| list.iter().find(|c| &c.key() == k).copied()).collect();
        let rest: Vec<Card> = list.iter().filter(|c| !ordered.contains(c)).copied().collect();
        ordered.extend(rest);
        list = ordered;
    }
    let list = &list[..];
    let width = ui.available_width();
    let col_w = column_width(width, columns(width));
    let heights: Vec<f32> = list.iter().enumerate().map(|(i, c)| cards::height(ui, data, *c, col_w, i)).collect();
    let (slots, total) = masonry(&heights, width);
    let area = ui.allocate(vec2(width, total + GAP));
    let pointer = ui.ctx.input.pointer;
    let down = ui.ctx.input.down;
    let pressed = ui.ctx.input.pressed;
    let tuning = rust_glass::motion::spring(0.82, 420.0);
    let mut carried: Option<(Card, usize, Rect)> = None;
    let mut start: Option<(String, Vec2)> = None;
    for (i, card) in list.iter().enumerate() {
        let key = card.key();
        let is_carried = state.drag.as_ref().is_some_and(|d| d.key == key);
        let slot = slots[i].translate(area.min);
        let sp = ui.ctx.animate_vec2(ui.make_id(("folder card pos", key.as_str())), slots[i].min, tuning);
        let rest = Rect::from_min_size(sp.value() + area.min, slot.size());
        if is_carried {
            carried = Some((*card, i, rest));
            continue;
        }
        let p = fade_in(ui, since, 0.02 * i.min(6) as f32);
        let rise = vec2(0.0, (1.0 - p) * 14.0);
        let hit = ui.interact(ui.make_id(("folder card", key.as_str())), rest.translate(rise), Sense::Click);
        let sink = if state.drag.is_some() { 1.0 } else { flat_press(ui.ctx, &hit) };
        let shown = rest.translate(rise).scale_from_center(sink, sink);
        let old = ui.opacity;
        ui.opacity = old * p;
        let on_screen = shown.expand(64.0).intersects(&ui.clip);
        let action = if on_screen { cards::draw(ui, data, *card, shown, i, Some(&hit), false) } else { None };
        // The grip, a few quiet lines in the corner: a press on it picks the card up.
        if on_screen && list.len() > 1 {
            let g = grip_of(shown);
            let ink = Color::gray(0.35).fade(0.7);
            for k in 0..3 {
                let y = g.center().y + (k as f32 - 1.0) * 4.0;
                ui.painter().line(vec2(g.center().x - 6.0, y), vec2(g.center().x + 6.0, y), 1.6, ink);
            }
            if pressed && state.drag.is_none() && pointer.is_some_and(|p| g.contains(p)) {
                start = Some((key.clone(), pointer.unwrap_or_default() - shown.min));
            }
        }
        ui.opacity = old;
        // A long press: open it, or take it out of the folder.
        if state.drag.is_none() {
            context_menu(ui.ctx, &hit, 230.0, |ui| {
                let menu = hit.id.with("ctx");
                let mut close = false;
                if ui.add(MenuItem::new("Open").icon(Icon::Window)).clicked() {
                    crate::screens::home::open(*card, crate::mock::Category::All, nav, data, &mut None, &mut None);
                    close = true;
                }
                if let Card::Doc(d) = card {
                    if ui.add(MenuItem::new("Take out of folder").icon(Icon::Minus)).clicked() {
                        let name = data.doc(*d).map_or_else(String::new, |d| d.name.clone());
                        data.put_file_in_folder(crate::mock::FolderFile { name, ..Default::default() }, None);
                        close = true;
                    }
                } else if ui.add(MenuItem::new("Move to folder").icon(Icon::Folder)).clicked() {
                    pick_for(ui.ctx, key.clone());
                    close = true;
                }
                if close {
                    ui.ctx.set_popup(menu, false);
                }
            });
        }
        let on_grip = pointer.is_some_and(|p| grip_of(shown).contains(p));
        if action.is_none() && hit.clicked && state.drag.is_none() && !on_grip {
            crate::screens::home::open(*card, crate::mock::Category::All, nav, data, &mut None, &mut None);
        }
    }
    // The carried card follows the pointer; over the middle of another of its kind, they swap.
    let mut swap: Option<(usize, usize)> = None;
    let mut dropped = false;
    if let Some((card, i, rest)) = carried
        && let Some(d) = &state.drag
    {
        let at = pointer.map_or(rest.min, |p| p - d.grab);
        let lifted = Rect::from_min_size(at, rest.size());
        let scaled = lifted.scale_from_center(1.05, 1.05);
        ui.painter().shadow(scaled.translate(vec2(0.0, 10.0)), cards::RADIUS, 24.0, Color::black(0.22));
        cards::draw(ui, data, card, scaled, i, None, true);
        if let Some(pt) = pointer {
            for (j, other) in list.iter().enumerate() {
                if j == i || matches!(other, Card::Doc(_)) != matches!(card, Card::Doc(_)) {
                    continue;
                }
                let target = slots[j].translate(area.min);
                let mid = target.shrink2(vec2(target.width() * 0.18, target.height() * 0.18));
                if mid.contains(pt) && d.last_over.as_deref() != Some(other.key().as_str()) {
                    swap = Some((i, j));
                    break;
                }
            }
        }
        ui.ctx.request_repaint();
        dropped = !down;
    }
    if let Some((key, grab)) = start {
        let order = list.iter().map(|c| c.key()).collect();
        state.drag = Some(Drag { key, grab, order, last_over: None });
        ui.ctx.haptic(Feel::Press);
    }
    if let Some((from, to)) = swap
        && let Some(d) = &mut state.drag
    {
        let k = d.order.remove(from.min(d.order.len() - 1));
        d.order.insert(to.min(d.order.len()), k);
        d.last_over = list.get(to).map(|c| c.key());
        ui.ctx.haptic(Feel::Tick);
    }
    if dropped && let Some(d) = state.drag.take() {
        keep_order(data, folder, &d.order, list);
        ui.ctx.haptic(Feel::Confirm);
    }
}

/// Writes the dragged order into the folder: its notes and its documents each in the new order.
fn keep_order(data: &mut Data, folder: FolderId, order: &[String], list: &[Card]) {
    let names: Vec<(String, String)> = list
        .iter()
        .filter_map(|c| match c {
            Card::Doc(d) => data.doc(*d).map(|d| (c.key(), d.name.clone())),
            _ => None,
        })
        .collect();
    let Some(f) = data.folder_mut(folder) else { return };
    let notes: Vec<String> = order.iter().filter(|k| f.notes.contains(k)).cloned().collect();
    if notes.len() == f.notes.len() {
        f.notes = notes;
    }
    let mut files = Vec::new();
    for k in order {
        if let Some((_, name)) = names.iter().find(|(key, _)| key == k)
            && let Some(file) = f.files.iter().find(|x| &x.name == name)
        {
            files.push(file.clone());
        }
    }
    if files.len() == f.files.len() {
        f.files = files;
    }
}

/// An empty folder: a sleepy mascot, how to fill it, and a note to start it with.
fn empty(ui: &mut Ui, nav: &mut Nav, data: &mut Data, id: FolderId, since: f32) {
    let p = fade_in(ui, since, 0.0);
    let old = ui.opacity;
    ui.opacity = old * p;
    let w = ui.available_width();
    ui.space(30.0);
    let bot = ui.allocate(vec2(w, 110.0));
    mascot::show(ui, "folder empty bot", Rect::from_center_size(bot.center(), Vec2::splat(110.0)), "square", Mood::Idle, false, None, p);
    ui.space(18.0);
    let dark = backdrop_dark(ui.ctx);
    let t = ui.layout_text("Nothing in here yet", &Face::Outfit(700).at(24.0).align(TextAlign::Center).wrap(w - 48.0));
    let r = ui.allocate(vec2(w, t.size.y));
    hero_text(ui, vec2(r.center().x - t.size.x * 0.5, r.min.y), &t, 1.0);
    ui.space(6.0);
    let body_ink = if dark { Color::gray(0.9).fade(0.8) } else { Color::hex(0x1C2433).fade(0.7) };
    let b = ui.layout_text(
        "Hold a note on the desk and choose Add to folder.",
        &TextStyle::new(15.0).align(TextAlign::Center).wrap(w - 48.0),
    );
    let r = ui.allocate(vec2(w, b.size.y));
    ui.painter().text(vec2(r.center().x - b.size.x * 0.5, r.min.y), &b, body_ink);
    ui.space(18.0);
    let bw = 150.0;
    let r = ui.allocate(vec2(w, ui.ctx.theme.control_height));
    let br = Rect::from_center_size(r.center(), vec2(bw, r.height()));
    ui.in_rect("folder new note", br, |ui| {
        if ui.add(Button::new("New note").prominent().tinted(Color::BLUE).width(bw)).clicked() {
            ui.ctx.haptic(Feel::Tap);
            make_in(data, nav, id, 0);
        }
    });
    ui.opacity = old;
}
