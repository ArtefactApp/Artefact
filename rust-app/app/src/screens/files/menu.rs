//! The two menus of the screen: the file menu (a header with the file, its
//! quick actions and the rest in groups of rows) and the ⋯ menu of the header.

use crate::i18n::tr;
use crate::kit::menu::{self, MenuActions, menu_divider};
use rust_glass::prelude::*;

use super::actions::{self, Act};
use super::glyphs::{self, Glyph, Mark};
use super::model::{Kind, Tab};
use super::rows;
use crate::mock::{Data, DocId};
use crate::shell::Nav;

/// The width of the file menu.
pub const WIDTH: f32 = 232.0;

/// [`WIDTH`], or more where the words under the quick actions need it.
pub fn width(ctx: &mut Context) -> f32 {
    let words = [tr("common_share"), tr("home_star"), tr("common_rename")];
    menu::width_for(ctx, &words, WIDTH)
}

/// A menu row: the label, and its icon at the end of the row. Returns whether
/// it was chosen.
fn row(ui: &mut Ui, label: &str, mark: impl Into<Mark>, destructive: bool) -> bool {
    let mut item = MenuItem::new(label);
    if destructive {
        item = item.destructive();
    }
    let r = ui.add(item);
    let color = if destructive { Color::RED } else { ui.surface.secondary_color() };
    glyphs::draw(ui, vec2(r.rect.max.x - 22.0, r.rect.center().y), 18.0, mark, color);
    r.clicked
}

/// The file menu of `doc` on a long press or secondary click of `target`
/// (the Home desk's cards use it). Call [`super::overlays`] every frame too.
pub fn doc_menu(
    ctx: &mut Context,
    target: &Response,
    doc: DocId,
    recent: bool,
    data: &mut Data,
    nav: &mut Nav,
) {
    let menu = target.id.with("ctx");
    let width = width(ctx);
    context_menu(ctx, target, width, |ui| file_menu(ui, menu, doc, recent, data, nav));
}

/// The file menu of `doc`: put it in the rows of a popup or a context menu
/// (`menu` is the id of that popup). `recent` offers "Remove from recent".
/// A choice runs once the menu has folded back. Call [`super::overlays`] every
/// frame too, for the dialogs Rename and Delete open.
pub fn file_menu(ui: &mut Ui, menu: Id, doc: DocId, recent: bool, data: &mut Data, nav: &mut Nav) {
    let Some(d) = data.doc(doc).cloned() else { return };
    // Short: the file is already on screen, so no header; the rarer actions
    // wait under More.
    let star = if d.starred { tr("home_unstar") } else { tr("home_star") };
    let cells = [
        (Icon::Share, tr("common_share")),
        (Icon::Star, star),
        (Icon::Pencil, tr("common_rename")),
    ];
    match MenuActions::new(&cells).show(ui) {
        Some(0) => actions::perform(ui.ctx, nav, data, doc, Act::Share),
        Some(1) => {
            if let Some(m) = data.documents.iter_mut().find(|m| m.id == doc) {
                m.starred = !m.starred;
            }
        }
        Some(_) => actions::perform(ui.ctx, nav, data, doc, Act::Rename),
        None => {}
    }

    // Shut again each time the menu opens.
    let key = menu.with("more rows");
    let (mut open, seen): (bool, f64) = ui.ctx.get(key);
    // A tapped row is carried out after the menu folds: still open then.
    if ui.ctx.time - seen > 1.0 {
        open = false;
    }
    let item = |ui: &mut Ui, data: &mut Data, nav: &mut Nav, act: Act, label: &str| {
        let chevron = matches!(
            act,
            Act::OpenWith | Act::AddToFolder | Act::Export | Act::Compress | Act::SetPassword
        );
        let row = menu::Row::new(label, actions::mark(act)).chevron(chevron).destructive(act == Act::Delete);
        if row.show(ui) {
            actions::perform(ui.ctx, nav, data, doc, act);
        }
    };
    menu_divider(ui);
    item(ui, data, nav, Act::EditPdf, tr("common_tool_edit_pdf"));
    item(ui, data, nav, Act::Duplicate, tr("home_duplicate"));
    item(ui, data, nav, Act::AddToFolder, tr("folder_add"));
    item(ui, data, nav, Act::Export, tr("home_export_as"));
    if ui.add(MenuItem::new(if open { "Less" } else { "More" }).chevron()).clicked() {
        open = !open;
    }
    if open {
        item(ui, data, nav, Act::OpenWith, tr("home_open_with"));
        if ui.ctx.screen.width() >= 600.0 {
            item(ui, data, nav, Act::NewWindow, tr("home_open_in_new_window"));
        }
        item(ui, data, nav, Act::Print, tr("home_print"));
        item(ui, data, nav, Act::ReadAloud, tr("common_tool_read_aloud"));
        item(ui, data, nav, Act::CopyFilename, tr("home_copy_filename"));
        item(ui, data, nav, Act::SaveCopy, tr("common_save_copy"));
        item(ui, data, nav, Act::Compress, tr("common_tool_compress"));
        item(ui, data, nav, Act::SetPassword, tr("common_tool_set_password"));
    }
    ui.ctx.set(key, (open, ui.ctx.time));
    menu_divider(ui);
    if recent {
        item(ui, data, nav, Act::RemoveFromRecent, tr("home_remove_from_recent"));
    }
    item(ui, data, nav, Act::Delete, tr("common_delete"));
}

/// What the ⋯ menu of the header asks the screen to do.
pub enum Pick {
    SortFlip,
    ReverseFlip,
    Kind(Kind),
    ClearRecent,
    Refresh,
    AddFolder,
    /// Pick several documents to add to the library.
    AddFiles,
    StopListing(String),
}

/// The rows of the ⋯ menu of the header. Returns the row chosen.
pub fn more_rows(
    ui: &mut Ui,
    tab: Tab,
    sort_by_name: bool,
    reverse: bool,
    kind: Kind,
    can_clear: bool,
    folders: &[String],
) -> Option<Pick> {
    let mut pick = None;
    let label = if sort_by_name { tr("home_sort_by_date") } else { tr("home_sort_by_name") };
    if row(ui, label, Glyph::Sort, false) {
        pick = Some(Pick::SortFlip);
    }
    let rev = ui.add(MenuItem::new(crate::i18n::tr("files_menu_reverse")));
    if reverse {
        glyphs::draw(
            ui,
            vec2(rev.rect.max.x - 22.0, rev.rect.center().y),
            18.0,
            Icon::Check,
            ui.surface.text_color(),
        );
    }
    if rev.clicked {
        pick = Some(Pick::ReverseFlip);
    }
    let key = Id::new("files kinds open");
    let (mut open, seen): (bool, f64) = ui.ctx.get(key);
    // A tapped row is carried out after the menu folds: still open then.
    if ui.ctx.time - seen > 1.0 {
        open = false;
    }
    if ui.add(MenuItem::new(kind.label()).chevron()).clicked() {
        open = !open;
    }
    ui.ctx.set(key, (open, ui.ctx.time));
    for k in Kind::ALL.into_iter().filter(|_| open) {
        let item = MenuItem::new(k.label());
        let r = ui.add(item);
        let c = ui.surface.secondary_color();
        if k == kind {
            glyphs::draw(
                ui,
                vec2(r.rect.max.x - 22.0, r.rect.center().y),
                18.0,
                Icon::Check,
                ui.surface.text_color(),
            );
        } else {
            glyphs::draw(ui, vec2(r.rect.max.x - 22.0, r.rect.center().y), 18.0, k.mark(), c);
        }
        if r.clicked {
            pick = Some(Pick::Kind(k));
        }
    }
    ui.separator();
    if row(ui, crate::i18n::tr("tools_add_files"), Icon::Plus, false) {
        pick = Some(Pick::AddFiles);
    }
    if tab == Tab::Recent && can_clear {
        ui.separator();
        if row(ui, tr("home_clear_recent"), Glyph::RemoveCircle, false) {
            pick = Some(Pick::ClearRecent);
        }
    }
    if tab == Tab::Device {
        ui.separator();
        if row(ui, tr("home_refresh"), Glyph::Refresh, false) {
            pick = Some(Pick::Refresh);
        }
        if row(ui, tr("home_add_folder"), Glyph::AddFolder, false) {
            pick = Some(Pick::AddFolder);
        }
        for f in folders {
            if row(ui, &format!("Stop listing {f}"), Icon::Folder, false) {
                pick = Some(Pick::StopListing(f.clone()));
            }
        }
    }
    pick
}
