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
use rust_glass::widgets::menu::{MenuItem, context_menu};
use rust_glass::widgets::press::flat_press;
use rust_glass::widgets::scroll::scroll_offset;

use crate::i18n::tr;
use crate::kit::doc_shell::{self, Metrics, Symbol};
use crate::kit::field::Field;
use crate::kit::fonts::Face;
use crate::kit::mascot::{self, Mood};
use crate::kit::menu::{MenuActions, menu_divider};
use crate::kit::header;
use crate::kit::rows::{self, Row};
use crate::kit::text::{backdrop_dark, hero_text};
use crate::mock::{Data, FOLDER_ICONS, FolderId};
use crate::screens::home::cards;
use crate::screens::viewer::icons::Glyph;
use crate::screens::viewer::sheets;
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

/// A folder icon that is the owner's own picture: `pic:` and the file's name in the
/// app's `folder-icons` folder.
pub const PIC: &str = "pic:";

/// The picture of an own-picture icon, read once and kept in the context.
pub fn picture(ctx: &mut Context, data: &Data, icon: &str) -> Option<ImageId> {
    let name = icon.strip_prefix(PIC)?;
    let key = Id::new("folder icon pictures");
    let mut cache: std::collections::HashMap<String, Option<ImageId>> = ctx.get(key);
    let found = *cache.entry(name.to_string()).or_insert_with(|| {
        let path = data.data_dir.as_ref()?.join("folder-icons").join(name);
        let img = image::open(path).ok()?.to_rgba8();
        let side = img.width().min(img.height());
        let square = image::imageops::crop_imm(&img, (img.width() - side) / 2, (img.height() - side) / 2, side, side)
            .to_image();
        let small = image::imageops::resize(&square, 192, 192, image::imageops::FilterType::Triangle);
        Some(ctx.add_image(192, 192, small.into_raw()))
    });
    ctx.set(key, cache);
    found
}

/// Keeps the picture chosen for a folder's icon and returns the icon text for it.
fn keep_picture(data: &Data, w: u32, h: u32, rgba: Vec<u8>) -> Option<String> {
    let dir = data.data_dir.as_ref()?.join("folder-icons");
    std::fs::create_dir_all(&dir).ok()?;
    let img = image::RgbaImage::from_raw(w, h, rgba)?;
    let side = img.width().min(img.height());
    let square = image::imageops::crop_imm(&img, (img.width() - side) / 2, (img.height() - side) / 2, side, side)
        .to_image();
    let small = image::imageops::resize(&square, 192, 192, image::imageops::FilterType::Triangle);
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let name = format!("icon-{stamp}.png");
    small.save(dir.join(&name)).ok()?;
    Some(format!("{PIC}{name}"))
}

/// The icon a folder wears for its `emoji` (the plain folder for any other).
pub fn icon_of(emoji: &str) -> Icon {
    FOLDER_ICONS.iter().position(|e| *e == emoji).map_or(Icon::Folder, |i| ICONS[i])
}

#[derive(Default)]
pub struct State {
    /// When the page was opened, for the cards' fade in.
    shown_at: Option<(FolderId, f64)>,
    /// A press on a card that may turn into a drag (key, when, where).
    press: Option<(String, f64, Vec2, bool)>,
    /// The card being carried: key, where it was grabbed, the keys in the live order,
    /// the card it last swapped with.
    drag: Option<Carry>,
}

/// A card being carried to a new place in the folder.
struct Carry {
    key: String,
    grab: Vec2,
    order: Vec<String>,
    last_over: Option<String>,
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
    /// A picture was asked for from the phone, for the icon of `icon_for`.
    pic_pending: bool,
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

/// The rows of a folder's menu: the most used side by side (on its own page,
/// ways to make something in it; on the desk, Open, Rename and Change icon),
/// then the rest, Delete last. Returns true when something was chosen.
pub fn folder_menu(ui: &mut Ui, id: FolderId, nav: &mut Nav, on_page: bool) -> bool {
    let mut close = false;
    let (mut rename, mut icon) = (false, false);
    if on_page {
        let make = [
            (Icon::Pencil, tr("create_note")),
            (Icon::Check, tr("create_list")),
            (Icon::Layers, tr("mindmap_title")),
        ];
        if let Some(what) = MenuActions::new(&make).show(ui) {
            with(ui.ctx, |a| a.picking = None);
            ui.ctx.set(Id::new("artefact folders make"), Some((id, what as u8)));
            close = true;
        }
        menu_divider(ui);
        rename = ui.add(MenuItem::new(tr("common_rename")).icon(Icon::Pencil)).clicked();
        icon = ui.add(MenuItem::new(tr("folder_change_icon")).icon(Icon::Palette).chevron()).clicked();
    } else {
        let quick = [
            (Icon::Folder, tr("common_open")),
            (Icon::Pencil, tr("common_rename")),
            (Icon::Palette, tr("folder_change_icon")),
        ];
        match MenuActions::new(&quick).show(ui) {
            Some(0) => {
                nav.push(Route::Folder(id));
                close = true;
            }
            Some(1) => rename = true,
            Some(_) => icon = true,
            None => {}
        }
    }
    if rename {
        with(ui.ctx, |a| {
            a.naming = Naming::Rename(id);
            a.name.clear();
            a.focus = 0;
        });
        close = true;
    }
    if icon {
        with(ui.ctx, |a| a.icon_for = Some(id));
        close = true;
    }
    menu_divider(ui);
    if ui.add(MenuItem::new(tr("folder_delete")).icon(Icon::Trash).destructive()).clicked() {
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
    if !crate::kit::showing(ctx, id, open) {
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
                .min_height(46.0)
                .centered()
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
    if !crate::kit::showing(ctx, id, open) {
        return;
    }
    let target = a.icon_for;
    let (name, current) =
        target.and_then(|f| data.folder(f)).map_or((String::new(), String::new()), |f| (f.name.clone(), f.icon.clone()));
    let mut chosen: Option<&'static str> = None;
    let mut ask_picture = false;
    let mut dismiss = false;
    sheet(ctx, id, &mut open, 380.0, 500.0, |ui| {
        dismiss |= sheets::header(ui, "Folder icon", None).close;
        ui.secondary(&name);
        ui.space(10.0);
        let w = ui.available_width();
        let label = if current.starts_with(PIC) { "Choose another picture" } else { "Choose a picture" };
        if ui.add(Button::new(label).width(w)).clicked {
            ask_picture = true;
        }
        ui.space(10.0);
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
    });
    if ask_picture {
        a.pic_pending = true;
        if crate::host::ANDROID {
            crate::host::pick_image(ctx);
        } else {
            crate::host::pick_files(ctx, "folder-icon", &["image/*"], false);
        }
    }
    if a.pic_pending {
        // The phone's photo picker answers with pixels, a desktop's file dialog with a file.
        let answer = if crate::host::ANDROID {
            crate::host::take_picked()
        } else {
            crate::host::take_files("folder-icon").map(|files| match files.first() {
                None => crate::host::Picked::Cancelled,
                Some(f) => match image::open(f) {
                    Ok(img) => {
                        let rgba = img.to_rgba8();
                        crate::host::Picked::Image {
                            w: rgba.width() as usize,
                            h: rgba.height() as usize,
                            rgba: rgba.into_raw(),
                        }
                    }
                    Err(_) => crate::host::Picked::Failed,
                },
            })
        };
        match answer {
            Some(crate::host::Picked::Image { w, h, rgba }) => {
                a.pic_pending = false;
                match (keep_picture(data, w as u32, h as u32, rgba), target) {
                    (Some(icon), Some(f)) => {
                        if let Some(folder) = data.folder_mut(f) {
                            folder.icon = icon;
                        }
                        ctx.haptic(Feel::Confirm);
                        open = false;
                    }
                    _ => ctx.toast(Some(Icon::Warning), "Couldn\u{2019}t use that picture"),
                }
            }
            Some(crate::host::Picked::Cancelled) => a.pic_pending = false,
            Some(crate::host::Picked::Failed) => {
                a.pic_pending = false;
                ctx.toast(Some(Icon::Warning), "Couldn\u{2019}t use that picture");
            }
            None => {}
        }
    }
    if let (Some(e), Some(f)) = (chosen, target) {
        if let Some(folder) = data.folder_mut(f) {
            folder.icon = e.to_string();
        }
        ctx.haptic(Feel::Tap);
        open = false;
    }
    if dismiss {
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

/// Which folder: the folders (icon and name, a tick by the one it is in), a
/// new one, and Take out of folder when it is in one.
fn picker(ctx: &mut Context, nav: &mut Nav, data: &mut Data, a: &mut Ask) {
    let id = Id::new("folder picker");
    let mut open = a.picking.is_some();
    if !crate::kit::showing(ctx, id, open) {
        return;
    }
    let key = a.picking.clone().unwrap_or_default();
    let current = data.folder_holding(&key);
    let rows_n = data.folders.len() + 1 + usize::from(current.is_some());
    let height = (150.0 + rows_n as f32 * 52.0).min(ctx.screen.height() * 0.7);
    enum Pick {
        Into(FolderId),
        New,
        Out,
    }
    let mut pick = None;
    let folders: Vec<(FolderId, String, Icon)> =
        data.folders.iter().rev().map(|f| (f.id, f.name.clone(), icon_of(&f.icon))).collect();
    let mut dismiss = false;
    sheet(ctx, id, &mut open, 380.0, height, |ui| {
        let title = if current.is_some() { "Move to folder" } else { "Add to folder" };
        dismiss |= sheets::header(ui, title, None).close;
        ui.space(6.0);
        ScrollArea::new().id("folder picker rows").hide_bars().fade(8.0, 16.0).show(ui, |ui| {
            if !folders.is_empty() {
                rows::panel(ui, |ui, list| {
                    for (fid, name, icon) in &folders {
                        let row = Row::new(name).icon(*icon, Color::BLUE).checked(current == Some(*fid));
                        if list.nav(ui, row).clicked {
                            pick = Some(Pick::Into(*fid));
                        }
                    }
                });
                ui.space(12.0);
            }
            rows::panel(ui, |ui, list| {
                if list.nav(ui, Row::new("New folder\u{2026}").icon(Icon::Plus, Color::GREEN)).clicked {
                    pick = Some(Pick::New);
                }
                if current.is_some() {
                    let row = Row::new("Take out of folder").icon(Icon::Minus, Color::ORANGE);
                    if list.nav(ui, row).clicked {
                        pick = Some(Pick::Out);
                    }
                }
            });
        });
    });
    if dismiss {
        open = false;
    }
    match pick {
        Some(Pick::Into(f)) => {
            let moved = current.is_some();
            data.put_in_folder(&key, Some(f));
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
            data.put_in_folder(&key, None);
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
        let off = scroll_offset(ui, "folder page scroll").y;
        ScrollArea::new()
            .id("folder page scroll")
            .insets(0.0, bottom + 24.0)
            .content_width(crate::screens::home::CONTENT_MAX)
            .hide_bars()
            .fade(top + 40.0, bottom + 40.0)
            .show(ui, |ui| {
                ui.spacing = 0.0;
                ui.space(top + 8.0);
                ui.padded(vec2(MARGIN, 0.0), |ui| {
                    // The bar's room.
                    ui.allocate(vec2(ui.available_width(), 50.0));
                    title(ui, &folder.name);
                    ui.space(18.0);
                    let cards = model::folder_cards(data, id);
                    if cards.is_empty() {
                        empty(ui, nav, data, id, since);
                    } else {
                        grid(state, ui, nav, data, id, &cards, since);
                    }
                });
            });
        back = bar(ui, area, id, &folder.name, nav, off);
    });
    if back {
        nav.back();
    }
}

/// The bar: Back, the folder's menu, and its name small between them once
/// the big one has scrolled away.
fn bar(ui: &mut Ui, area: Rect, id: FolderId, name: &str, nav: &mut Nav, off: f32) -> bool {
    let m = Metrics::new(ui.ctx, area);
    let back = doc_shell::circle(
        ui,
        m.leading(0),
        Id::new(("folder back", id.0)),
        Symbol::Glyph(Glyph::BackBar),
        tr("common_back"),
        false,
        true,
    );
    ui.in_rect("folder more", m.trailing(0), |ui| {
        let mut close = false;
        let menu = doc_shell::menu_circle(ui, Symbol::More, "Menu", 230.0, |ui| {
            close = folder_menu(ui, id, nav, true);
        });
        if close {
            ui.ctx.set_popup(menu.id, false);
        }
    });
    header::small_title(ui, area, name, Face::Outfit(600), rust_glass::geometry::smoothstep(64.0, 92.0, off));
    back
}

/// The folder's name in the desk's big title (the All shelf's face), on one
/// line at the largest size that fits, down to 24.
fn title(ui: &mut Ui, name: &str) {
    let width = ui.available_width() - 8.0;
    let mut size = 44.0;
    // Clean writes a folder's name as it writes every title (Kotlin's Display).
    let weight = if crate::kit::clean::on(ui.ctx) { 600 } else { 500 };
    while size > 24.0 && ui.layout_text(name, &Face::Outfit(weight).at(size)).size.x > width {
        size -= 1.0;
    }
    ui.space(14.0);
    let l = ui.layout_text(name, &Face::Outfit(weight).at(size).truncate(width));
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

/// The folder's cards, two columns as on the desk. A card held still and then
/// moved is lifted and carried; where it is let go it stays (the notes, then
/// the documents, each in the order shown).
fn grid(state: &mut State, ui: &mut Ui, nav: &mut Nav, data: &mut Data, fid: FolderId, list: &[Card], since: f32) {
    use rust_glass::widgets::press::LONG_PRESS;
    let mut list: Vec<Card> = list.to_vec();
    if let Some(d) = &state.drag {
        let mut ordered: Vec<Card> = d.order.iter().filter_map(|k| list.iter().find(|c| &c.key() == k).copied()).collect();
        for c in &list {
            if !ordered.contains(c) {
                ordered.push(*c);
            }
        }
        list = ordered;
    }
    let list = &list[..];
    let width = ui.available_width();
    let col_w = column_width(width, columns(width));
    let heights: Vec<f32> = list.iter().enumerate().map(|(i, c)| cards::height(ui, data, *c, col_w, i)).collect();
    let (slots, total) = masonry(&heights, &[], width);
    let area = ui.allocate(vec2(width, total + GAP));
    let pointer = ui.ctx.input.pointer;
    let down = ui.ctx.input.down;
    let now = ui.ctx.time;
    let mouse = !ui.ctx.input.touch;
    let tuning = rust_glass::motion::spring(0.82, 420.0);
    let mut carried: Option<(Card, usize, Rect)> = None;
    let mut start_drag: Option<(String, Vec2)> = None;
    let mut swap: Option<(usize, usize)> = None;
    for (i, card) in list.iter().enumerate() {
        let key = card.key();
        let is_carried = state.drag.as_ref().is_some_and(|d| d.key == key);
        let hid = ui.make_id(("folder card", key.as_str()));
        // Cards slide to their places when the order changes.
        let sp = ui.ctx.animate_vec2(hid.with("pos"), slots[i].min, tuning);
        let rest = Rect::from_min_size(sp.value() + area.min, slots[i].size());
        if is_carried {
            carried = Some((*card, i, rest));
            continue;
        }
        let p = fade_in(ui, since, 0.02 * i.min(6) as f32);
        let rise = vec2(0.0, (1.0 - p) * 14.0);
        let hit = ui.interact(hid, rest.translate(rise), Sense::Click);
        let sink = flat_press(ui.ctx, &hit);
        let shown = rest.translate(rise).scale_from_center(sink, sink);
        // Held still: lifted by the next move.
        let claimed = ui.ctx.claim_after_long_press(&hit);
        if hit.pressed {
            state.press = Some((key.clone(), now, hit.pointer.unwrap_or(hit.rect.center()), false));
        }
        if let Some(pr) = &mut state.press
            && pr.0 == key
            && !pr.3
        {
            let moved = hit.pointer.map(|pt| (pt - pr.2).length());
            if claimed
                || (hit.held && moved.is_some_and(|m| m <= 8.0) && now - pr.1 >= LONG_PRESS)
                || (mouse && hit.held && moved.is_some_and(|m| m > 6.0))
            {
                pr.3 = true;
            }
        }
        let held_long = state.press.as_ref().is_some_and(|pr| pr.0 == key && pr.3);
        if mouse && held_long && hit.held {
            ui.ctx.claim_touch(hid);
        }
        let old = ui.opacity;
        ui.opacity = old * p;
        let on_screen = shown.expand(64.0).intersects(&ui.clip);
        let action = if on_screen { cards::draw(ui, data, *card, shown, i, Some(&hit), held_long) } else { None };
        ui.opacity = old;
        // A long press: open it, or take it out of the folder.
        context_menu(ui.ctx, &hit, 230.0, |ui| {
            let menu = hit.id.with("ctx");
            let mut close = false;
            if ui.add(MenuItem::new(tr("common_open")).icon(Icon::Window)).clicked() {
                crate::screens::home::open(*card, crate::mock::Category::All, nav, data, &mut None, &mut None);
                close = true;
            }
            menu_divider(ui);
            if let Card::Doc(d) = card {
                if ui.add(MenuItem::new(tr("folder_take_out")).icon(Icon::Minus)).clicked() {
                    let name = data.doc(*d).map_or_else(String::new, |d| d.name.clone());
                    data.put_file_in_folder(crate::mock::FolderFile { name, ..Default::default() }, None);
                    close = true;
                }
            } else if ui.add(MenuItem::new(tr("folder_move")).icon(Icon::Folder).chevron()).clicked() {
                pick_for(ui.ctx, key.clone());
                close = true;
            }
            if close {
                ui.ctx.set_popup(menu, false);
            }
        });
        if action.is_none() && hit.clicked && !held_long {
            crate::screens::home::open(*card, crate::mock::Category::All, nav, data, &mut None, &mut None);
        }
        if let (Some(pr), Some(pt)) = (&state.press, pointer)
            && pr.0 == key
            && pr.3
            && down
            && state.drag.is_none()
            && (pt - pr.2).length() > 8.0
        {
            start_drag = Some((key.clone(), pr.2 - shown.min));
        }
    }
    if let Some((card, i, rest)) = carried
        && let Some(d) = &state.drag
    {
        let at = pointer.map_or(rest.min, |p| p - d.grab);
        let lifted = Rect::from_min_size(at, rest.size());
        let scaled = lifted.scale_from_center(1.05, 1.05);
        ui.painter().shadow(scaled.translate(vec2(0.0, 10.0)), cards::RADIUS, 24.0, Color::black(0.22));
        let hid = ui.make_id(("folder card", d.key.as_str()));
        let _ = ui.interact(hid, lifted, Sense::Click);
        cards::draw(ui, data, card, scaled, i, None, true);
        if let Some(pt) = pointer {
            for (j, other) in list.iter().enumerate() {
                if j == i {
                    continue;
                }
                let target = slots[j].translate(area.min);
                let mid = target.shrink2(vec2(target.width() * 0.18, target.height() * 0.18));
                let k = other.key();
                if mid.contains(pt) && d.last_over.as_deref() != Some(k.as_str()) {
                    swap = Some((i, j));
                    break;
                }
            }
        }
        ui.ctx.request_repaint();
        if !down {
            // Let go: the order is kept, notes then documents.
            let d = state.drag.take().unwrap();
            if let Some(f) = data.folder_mut(fid) {
                let pos = |k: &str| d.order.iter().position(|o| o == k).unwrap_or(usize::MAX);
                f.notes.sort_by_key(|k| pos(k));
                let docs: Vec<(String, usize)> = list
                    .iter()
                    .filter_map(|c| if let Card::Doc(id) = c { Some(*id) } else { None })
                    .filter_map(|id| data.documents.iter().find(|x| x.id == id).map(|x| x.name.clone()))
                    .enumerate()
                    .map(|(n, name)| (name, n))
                    .collect();
                if let Some(f) = data.folder_mut(fid) {
                    f.files.sort_by_key(|file| docs.iter().find(|(n, _)| *n == file.name).map_or(usize::MAX, |d| d.1));
                }
            }
            ui.ctx.haptic(Feel::Confirm);
        }
    }
    if let Some((key, grab)) = start_drag {
        let order: Vec<String> = list.iter().map(|c| c.key()).collect();
        state.drag = Some(Carry { key, grab, order, last_over: None });
        ui.ctx.haptic(Feel::Press);
        for c in list {
            ui.ctx.set_popup(ui.make_id(("folder card", c.key().as_str())).with("ctx"), false);
        }
    }
    if let Some((from, to)) = swap
        && let Some(d) = &mut state.drag
    {
        let k = d.order.remove(from.min(d.order.len() - 1));
        d.order.insert(to.min(d.order.len()), k);
        d.last_over = list.get(to).map(|c| c.key());
        ui.ctx.haptic(Feel::Tick);
    }
    if !down {
        state.press = None;
        state.drag = None;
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
