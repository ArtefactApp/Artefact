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
pub const WIDTH: f32 = 292.0;

/// [`WIDTH`], or more where the words under the quick actions need it.
pub fn width(ctx: &mut Context) -> f32 {
    let words = [tr("common_share"), tr("common_rename"), tr("home_duplicate")];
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
    ui.space(2.0);

    // The file: its thumbnail, name and when, and its star.
    let w = ui.available_width();
    let head = ui.allocate(vec2(w, 56.0));
    let thumb = Rect::from_center_size(vec2(head.min.x + 24.0, head.center().y), vec2(36.0, 47.0));
    rows::thumb(ui, thumb, d.kind);
    let star_box = Rect::from_center_size(vec2(head.max.x - 26.0, head.center().y), Vec2::splat(44.0));
    let x = thumb.max.x + 12.0;
    let text_w = (star_box.min.x - 6.0 - x).max(40.0);
    let ink = ui.surface.text_color();
    let soft = ui.surface.secondary_color();
    let name = ui.layout_text(
        &d.title(),
        &TextStyle::new(ui.ctx.theme.body_size + 1.0).weight(Weight::Semibold).wrap(text_w).max_lines(2),
    );
    let meta = ui.layout_text(
        &super::model::meta(&d),
        &TextStyle::new(ui.ctx.theme.caption_size).wrap(text_w).max_lines(1),
    );
    let top = head.center().y - (name.size.y + 2.0 + meta.size.y) * 0.5;
    {
        let mut p = ui.painter();
        p.text(vec2(x, top), &name, ink);
        p.text(vec2(x, top + name.size.y + 2.0), &meta, soft);
    }
    if rows::star(ui, menu.with("star"), star_box, d.starred, true)
        && let Some(m) = data.documents.iter_mut().find(|m| m.id == doc)
    {
        m.starred = !m.starred;
    }

    // The most used, side by side.
    menu_divider(ui);
    let quick = [
        (Act::Share, Icon::Share, tr("common_share")),
        (Act::Rename, Icon::Pencil, tr("common_rename")),
        (Act::Duplicate, Icon::Layers, tr("home_duplicate")),
    ];
    let cells = quick.map(|(_, icon, label)| (icon, label));
    if let Some(i) = MenuActions::new(&cells).show(ui) {
        actions::perform(ui.ctx, nav, data, doc, quick[i].0);
    }

    // The rest, in groups: opening, the file itself, what leads further, and
    // what takes it away.
    let wide = ui.ctx.screen.width() >= 600.0;
    let mut open = vec![(Act::OpenWith, tr("home_open_with"))];
    if wide {
        open.push((Act::NewWindow, tr("home_open_in_new_window")));
    }
    open.push((Act::Print, tr("home_print")));
    let file = vec![
        (Act::EditPdf, tr("common_tool_edit_pdf")),
        (Act::ReadAloud, tr("common_tool_read_aloud")),
        (Act::CopyFilename, tr("home_copy_filename")),
        (Act::SaveCopy, tr("common_save_copy")),
    ];
    let further = vec![
        (Act::AddToFolder, tr("folder_add")),
        (Act::Export, tr("home_export_as")),
        (Act::Compress, tr("common_tool_compress")),
        (Act::SetPassword, tr("common_tool_set_password")),
    ];
    let mut away = Vec::new();
    if recent {
        away.push((Act::RemoveFromRecent, tr("home_remove_from_recent")));
    }
    away.push((Act::Delete, tr("common_delete")));
    for group in [open, file, further, away] {
        menu_divider(ui);
        for (act, label) in group {
            let more = matches!(
                act,
                Act::OpenWith | Act::AddToFolder | Act::Export | Act::Compress | Act::SetPassword
            );
            let row = menu::Row::new(label, actions::mark(act))
                .chevron(more)
                .destructive(act == Act::Delete);
            if row.show(ui) {
                actions::perform(ui.ctx, nav, data, doc, act);
            }
        }
    }
    ui.space(2.0);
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
    ui.separator();
    for k in Kind::ALL {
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
