//! The two menus of the screen: the file menu (a header with the file, four
//! round quick actions and the rest as rows) and the ⋯ menu of the header.

use crate::i18n::tr;
use rust_glass::prelude::*;
use rust_glass::widgets::press::PressEffect;

use super::actions::{self, Act};
use super::glyphs::{self, Glyph, Mark};
use super::model::{Kind, Tab};
use super::rows;
use crate::mock::{Data, DocId};
use crate::shell::Nav;

/// The width of the file menu.
pub const WIDTH: f32 = 292.0;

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
    context_menu(ctx, target, WIDTH, |ui| file_menu(ui, menu, doc, recent, data, nav));
}

/// The file menu of `doc`: put it in the rows of a popup or a context menu
/// (`menu` is the id of that popup). `recent` offers "Remove from recent".
/// A choice runs once the menu has folded back; the quick actions at the top
/// run a moment after it is closed. Call [`super::overlays`] every frame too,
/// for the dialogs Rename and Delete open.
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

    // Four round quick actions.
    ui.space(4.0);
    let quick = [
        (Act::Share, tr("common_share"), Color::BLUE),
        (Act::Rename, tr("common_rename"), Color::PURPLE),
        (Act::Print, tr("home_print"), Color::TEAL),
        (Act::OpenWith, tr("home_open_with"), Color::ORANGE),
    ];
    ui.spacing = 4.0;
    ui.grid(4, 4.0, |ui, i| {
        let (act, label, color) = quick[i];
        if quick_action(ui, menu.with(("quick", i)), label, actions::mark(act), color) {
            actions::perform_soon(ui.ctx, doc, act);
            ui.ctx.set_popup(menu, false);
        }
    });
    ui.spacing = 2.0;
    ui.space(6.0);
    ui.separator();
    ui.space(2.0);

    // The rest, as rows.
    let wide = ui.ctx.screen.width() >= 600.0;
    let mut tools: Vec<(Act, &str, bool)> = Vec::new();
    if wide {
        tools.push((Act::NewWindow, tr("home_open_in_new_window"), false));
    }
    tools.extend([
        (Act::CopyFilename, tr("home_copy_filename"), false),
        (Act::EditPdf, tr("common_tool_edit_pdf"), false),
        (Act::ReadAloud, tr("common_tool_read_aloud"), false),
        (Act::Export, tr("home_export_as"), false),
        (Act::Compress, tr("common_tool_compress"), false),
        (Act::SetPassword, tr("common_tool_set_password"), false),
        (Act::AddToFolder, tr("folder_add"), false),
        (Act::Duplicate, tr("home_duplicate"), false),
        (Act::SaveCopy, tr("common_save_copy"), false),
        (Act::AddToFolder, tr("folder_add"), false),
    ]);
    if recent {
        tools.push((Act::RemoveFromRecent, tr("home_remove_from_recent"), false));
    }
    tools.push((Act::Delete, tr("common_delete"), true));
    for (act, label, destructive) in tools {
        if row(ui, label, actions::mark(act), destructive) {
            actions::perform(ui.ctx, nav, data, doc, act);
        }
    }
    ui.space(2.0);
}

/// A round quick action: a tinted disc with its icon, and its name below.
fn quick_action(ui: &mut Ui, id: Id, label: &str, mark: Mark, color: Color) -> bool {
    let w = ui.available_width();
    let r = ui.allocate_response(vec2(w, 74.0), Sense::Click);
    let _ = id;
    if let Some(n) = ui.access(r.id, rust_glass::accessibility::Role::Button, r.rect) {
        n.label(label);
    }
    if r.hovered {
        ui.ctx.cursor = rust_glass::context::Cursor::Pointer;
    }
    let disc = Rect::from_center_size(vec2(r.rect.center().x, r.rect.min.y + 6.0 + 22.0), Vec2::splat(44.0));
    let gel = PressEffect::update(ui.ctx, &Response { rect: disc, ..r }, 1.0);
    let dark = ui.surface.darkness() > 0.5;
    let tint = if dark { color.lerp(Color::WHITE, 0.25) } else { color };
    let name =
        ui.layout_text(label, &TextStyle::new(ui.ctx.theme.caption_size).weight(Weight::Medium).truncate(w));
    let ink = ui.surface.text_color();
    {
        let mut p = ui.painter();
        p.fill(gel.rect, Corner::Capsule, tint.alpha(0.22 + 0.10 * gel.hover));
        p.text(vec2(r.rect.center().x - name.size.x * 0.5, disc.max.y + 6.0), &name, ink);
    }
    glyphs::draw(ui, gel.rect.center(), 21.0 * gel.scale, mark, tint);
    r.clicked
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
