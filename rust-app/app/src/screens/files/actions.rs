//! What a file can be asked to do, the dialogs some of those ask for, and the
//! state that must outlive the menu that started them. It all lives in the
//! context, not in the screen, so the Home desk can open the same menu and
//! the same dialogs (see [`super::file_menu`] and [`super::overlays`]).

use rust_glass::prelude::*;

use super::glyphs::Glyph;
use crate::kit::rows;
use crate::mock::{Data, DocId, DocKind, Document, Stamp};
use crate::shell::{Nav, Route, ToolKind};

/// How long after a quick action was chosen it runs: the menu has folded
/// back by then.
const AFTER_FOLD: f64 = 0.22;

/// A thing to do to one file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Open,
    Share,
    Rename,
    CopyFilename,
    Print,
    OpenWith,
    NewWindow,
    AddToFolder,
    EditPdf,
    ReadAloud,
    Export,
    Compress,
    SetPassword,
    Duplicate,
    SaveCopy,
    RemoveFromRecent,
    Delete,
}

/// An action waiting for the menu to fold away.
#[derive(Clone, Copy, Debug)]
struct Pending {
    due: f64,
    doc: DocId,
    act: Act,
}

/// The state shared by every screen that shows the file menu.
#[derive(Clone, Default)]
pub struct Shared {
    /// The files ticked in multi-select.
    pub selection: Vec<DocId>,
    rename_open: bool,
    rename_doc: Option<DocId>,
    rename_text: String,
    delete_open: bool,
    delete_doc: Option<DocId>,
    delete_many_open: bool,
    delete_many: Vec<DocId>,
    clear_open: bool,
    trash_open: bool,
    /// Until when the closed Recently Deleted sheet is still drawn, to leave.
    trash_until: f64,
    purge_id: Option<(String, String)>,
    pending: Option<Pending>,
    /// The frame the overlays were last drawn in.
    drawn_in: u64,
}

/// Opens the Recently Deleted sheet (from Home's menu or Files).
pub fn open_trash(ctx: &mut Context) {
    with(ctx, |s| s.trash_open = true);
}

fn key() -> Id {
    Id::new("artefact files shared")
}

/// Reads and changes the shared state in one step.
pub fn with<R>(ctx: &mut Context, f: impl FnOnce(&mut Shared) -> R) -> R {
    let mut s: Shared = ctx.get(key());
    let out = f(&mut s);
    ctx.set(key(), s);
    out
}

impl Shared {
    pub fn toggle(&mut self, id: DocId) {
        match self.selection.iter().position(|d| *d == id) {
            Some(i) => {
                self.selection.remove(i);
            }
            None => self.selection.push(id),
        }
    }

    /// Asks to clear the recent list.
    pub fn ask_clear_recent(&mut self) {
        self.clear_open = true;
    }

    /// Whether a dialog is open.
    #[cfg(test)]
    pub fn dialog_open(&self) -> bool {
        self.rename_open || self.delete_open || self.delete_many_open || self.clear_open
    }

    /// Asks to delete the ticked files.
    pub fn ask_delete_selected(&mut self) {
        self.delete_many = self.selection.clone();
        self.delete_many_open = true;
    }
}

/// Runs `act` on `doc` at once.
pub fn perform(ctx: &mut Context, nav: &mut Nav, data: &mut Data, doc: DocId, act: Act) {
    let Some(d) = data.doc(doc).cloned() else { return };
    match act {
        Act::Open => open(nav, data, doc),
        Act::Share => crate::host::hand_doc(ctx, data, doc, crate::host::Hand::Share),
        Act::Rename => with(ctx, |s| {
            s.rename_doc = Some(doc);
            s.rename_text = d.title();
            s.rename_open = true;
        }),
        Act::CopyFilename => {
            ctx.copy_text(d.name);
            ctx.toast(Some(Icon::Copy), "Filename copied");
        }
        Act::Print => crate::host::hand_doc(ctx, data, doc, crate::host::Hand::Print),
        Act::OpenWith => crate::host::hand_doc(ctx, data, doc, crate::host::Hand::OpenWith),
        Act::NewWindow => crate::host::open_window(ctx, data, doc),
        Act::AddToFolder => super::to_folder::ask(ctx, doc),
        Act::EditPdf => {
            data.start_tool = Some(crate::screens::viewer::quick::QuickTool::Edit);
            open(nav, data, doc);
        }
        Act::ReadAloud => {
            data.read_aloud_doc = Some(doc);
            nav.push(Route::ToolScreen(ToolKind::ReadAloud));
        }
        Act::Export => tool_on(nav, data, doc, ToolKind::Export),
        Act::Compress => tool_on(nav, data, doc, ToolKind::Compress),
        Act::SetPassword => tool_on(nav, data, doc, ToolKind::Protect),
        Act::Duplicate => duplicate(ctx, data, &d),
        Act::SaveCopy => crate::host::hand_doc(ctx, data, doc, crate::host::Hand::Downloads),
        Act::AddToFolder => crate::screens::folders::pick_for(ctx, format!("file:{}", d.name)),
        Act::RemoveFromRecent => data.recents.retain(|r| *r != doc),
        Act::Delete => with(ctx, |s| {
            s.delete_doc = Some(doc);
            s.delete_open = true;
        }),
    }
}

/// Opens a tool screen on `doc`.
fn tool_on(nav: &mut Nav, data: &mut Data, doc: DocId, kind: ToolKind) {
    data.tool_doc = Some(doc);
    nav.push(Route::ToolScreen(kind));
}

/// Runs `act` once the menu has folded away.
pub fn perform_soon(ctx: &mut Context, doc: DocId, act: Act) {
    let due = ctx.time + AFTER_FOLD;
    with(ctx, |s| s.pending = Some(Pending { due, doc, act }));
    ctx.request_repaint_after(std::time::Duration::from_secs_f64(AFTER_FOLD + 0.01));
}

/// Opens a document in its viewer, and it moves to the top of Recent.
pub fn open(nav: &mut Nav, data: &mut Data, doc: DocId) {
    data.touch_recent(doc);
    match data.doc(doc).map(|d| d.kind) {
        Some(DocKind::Sheets) => nav.push(Route::Sheet(doc)),
        Some(DocKind::Word | DocKind::Slides | DocKind::Text) => nav.push(Route::Office(doc)),
        _ => nav.push(Route::Viewer(doc)),
    }
}

fn duplicate(ctx: &mut Context, data: &mut Data, d: &Document) {
    let id = DocId(data.new_id());
    let name = format!("{} copy.{}", d.title(), d.kind.extension());
    data.documents.push(Document {
        id,
        name: name.clone(),
        modified: Stamp::now(),
        starred: false,
        folder: "Downloads".into(),
        ..d.clone()
    });
    ctx.toast(Some(Icon::Copy), format!("Duplicated as {name} in Downloads"));
}

/// Removes files from every list, moving them into Recently Deleted when the
/// backend supports it.
fn delete(ctx: &mut Context, data: &mut Data, ids: &[DocId]) {
    for id in ids {
        let _ = data.backend.remove(*id);
    }
    data.documents.retain(|d| !ids.contains(&d.id));
    data.recents.retain(|r| !ids.contains(r));
    with(ctx, |s| s.selection.retain(|d| !ids.contains(d)));
}

/// The full name a rename gives a file: the new title, the old extension.
fn renamed(d: &Document, title: &str) -> String {
    format!("{}.{}", title.trim(), d.kind.extension())
}

/// Draws the dialogs of the file actions and runs the actions waiting for
/// their menu to fold. It does so once a frame, whoever calls it, so the
/// screen that shows a menu and the shell can both call it.
pub fn overlays(ctx: &mut Context, nav: &mut Nav, data: &mut Data) {
    let mut s: Shared = ctx.get(key());
    if s.drawn_in == ctx.frame {
        return;
    }
    s.drawn_in = ctx.frame;
    // The documents a dialog was about may be gone.
    s.selection.retain(|id| data.doc(*id).is_some());
    ctx.set(key(), s.clone());

    // An action waiting for its menu to fold.
    if let Some(p) = s.pending {
        if ctx.time >= p.due {
            with(ctx, |s| s.pending = None);
            perform(ctx, nav, data, p.doc, p.act);
            s = ctx.get(key());
        } else {
            ctx.request_repaint();
        }
    }

    super::to_folder::overlays(ctx, data);

    // Rename.
    let mut open = s.rename_open;
    let doc = s.rename_doc.and_then(|id| data.doc(id).cloned());
    let mut text = s.rename_text.clone();
    let mut answer = None;
    modal(ctx, Id::new("files rename dialog"), &mut open, 320.0, |ui| {
        ui.spacing = 12.0;
        ui.align = Align::Center;
        let tile = ui.allocate(Vec2::splat(rows::TILE + 8.0));
        rows::icon_tile(ui, tile.center(), Icon::Pencil, Color::PURPLE);
        let style = TextStyle::new(17.0).weight(Weight::Semibold).align(TextAlign::Center);
        let ink = ui.surface.text_color();
        ui.styled_text("Rename", style, ink);
        ui.align = Align::Start;
        let width = ui.available_width();
        ui.add(TextEdit::new(&mut text).hint(crate::i18n::tr("home_enter_name")).width(width));
        ui.space(2.0);
        let gap = 10.0;
        let each = (width - gap) / 2.0;
        ui.spacing = gap;
        let trimmed = text.trim();
        let valid = !trimmed.is_empty() && !trimmed.starts_with('.');
        ui.horizontal(|ui| {
            if ui.add(Button::new(crate::i18n::tr("common_cancel")).width(each)).clicked() {
                answer = Some(false);
            }
            let done = ui.add_enabled(valid, |ui| ui.add(Button::new(crate::i18n::tr("common_done")).prominent().width(each)));
            if done.clicked() {
                answer = Some(true);
            }
        });
    });
    if answer.is_some() {
        open = false;
    }
    with(ctx, |s| {
        s.rename_open = open;
        s.rename_text = text.clone();
    });
    if answer == Some(true)
        && let Some(d) = doc
    {
        let name = renamed(&d, &text);
        if data.documents.iter().any(|o| o.id != d.id && o.name.eq_ignore_ascii_case(&name)) {
            ctx.toast(Some(Icon::Warning), format!("A file named {name} is already there."));
        } else if let Some(m) = data.documents.iter_mut().find(|o| o.id == d.id) {
            m.name = name;
            ctx.toast(Some(Icon::Check), "Renamed");
        }
    }

    // Delete one.
    let mut open = s.delete_open;
    let doc = s.delete_doc.and_then(|id| data.doc(id).cloned());
    let message = match &doc {
        Some(d) => format!("'{}' moves to Recently Deleted for 30 days before it is erased.", d.name),
        None => "This file moves to Recently Deleted for 30 days before it is erased.".to_string(),
    };
    let picked = alert(
        ctx,
        Id::new("files delete alert"),
        &mut open,
        "Move to Recently Deleted?",
        &message,
        &["Cancel", "Delete"],
    );
    with(ctx, |s| s.delete_open = open);
    if picked == Some(1)
        && let Some(d) = doc
    {
        delete(ctx, data, &[d.id]);
        ctx.haptic(Feel::Reject);
        ctx.toast(Some(Icon::Trash), format!("{} moved to Recently Deleted", d.name));
    }

    // Delete the ticked files.
    let mut open = s.delete_many_open;
    let ids = s.delete_many.clone();
    let title = if ids.len() == 1 {
        "Move 1 file to Recently Deleted?".to_string()
    } else {
        format!("Move {} files to Recently Deleted?", ids.len())
    };
    let picked = alert(
        ctx,
        Id::new("files delete many alert"),
        &mut open,
        &title,
        "Deleted files stay in Recently Deleted for 30 days before they are erased.",
        &["Cancel", "Delete"],
    );
    with(ctx, |s| s.delete_many_open = open);
    if picked == Some(1) {
        delete(ctx, data, &ids);
        let n = ids.len();
        ctx.haptic(Feel::Reject);
        ctx.toast(
            Some(Icon::Trash),
            if n == 1 {
                "1 file moved to Recently Deleted".to_string()
            } else {
                format!("{n} files moved to Recently Deleted")
            },
        );
    }

    // Clear recent.
    let mut open = s.clear_open;
    let message = "The list of recent files is cleared. The files themselves stay where they are.";
    let picked = alert(
        ctx,
        Id::new("files clear recent alert"),
        &mut open,
        "Clear recent files?",
        message,
        &["Cancel", "Clear"],
    );
    with(ctx, |s| s.clear_open = open);
    if picked == Some(1) {
        // Starred files stay.
        let starred: Vec<DocId> = data.documents.iter().filter(|d| d.starred).map(|d| d.id).collect();
        data.recents.retain(|r| starred.contains(r));
        ctx.toast(Some(Icon::Check), "Recent files cleared");
    }

    // Recently Deleted sheet (kept drawn while closing so it can leave).
    let mut trash_open = s.trash_open;
    let trash_id = Id::new("files recently deleted");
    if trash_open {
        let until = ctx.time + 0.8;
        with(ctx, |s| s.trash_until = until);
    }
    if trash_open || ctx.time < s.trash_until {
        let items = data.backend.recently_deleted();
        let mut restore_item: Option<crate::backend::Deleted> = None;
        let mut ask_purge: Option<(String, String)> = None;
        let mut close_trash = false;
        // As the Kotlin dialog: the title, then each file's name, until when it
        // can be restored, and its Restore and Delete permanently buttons.
        let row_h = 92.0;
        let list_h = if items.is_empty() { 22.0 } else { (items.len() as f32 * (row_h + 6.0)).min(360.0) };
        sheet(ctx, trash_id, &mut trash_open, 380.0, 136.0 + list_h, |ui| {
            ui.spacing = 10.0;
            let ink = ui.surface.text_color();
            let soft = ui.surface.secondary_color();
            ui.styled_text("Recently Deleted", TextStyle::new(20.0).weight(Weight::Bold), ink);
            if items.is_empty() {
                ui.styled_text("No recently deleted files", TextStyle::new(15.0), soft);
            } else {
                // What is left above the Done button.
                let max_h = (ui.max_rect.max.y - ui.next_pos().y - 46.0).max(40.0);
                let w = ui.available_width();
                let area = ui.allocate(vec2(w, max_h));
                ui.in_rect("trash scroll", area, |ui| {
                    ScrollArea::new().id("trash list").hide_bars().fade(12.0, 16.0).show(ui, |ui| {
                        ui.spacing = 6.0;
                        for entry in &items {
                            let until =
                                format!("Recoverable until {}", crate::mock::date_of_secs(entry.expires));
                            let r = ui.allocate(vec2(ui.available_width(), row_h));
                            let row_fill = ui.surface.fill_color().fade(0.6);
                            ui.painter().fill(r, 14.0, row_fill);
                            let text_w = r.width() - 24.0;
                            let name_l = ui.layout_text(
                                &entry.name,
                                &TextStyle::new(15.0).weight(Weight::Semibold).truncate(text_w),
                            );
                            let sub_l = ui.layout_text(&until, &TextStyle::new(13.0).truncate(text_w));
                            let top = r.min.y + 10.0;
                            {
                                let mut p = ui.painter();
                                p.text(vec2(r.min.x + 12.0, top), &name_l, ink);
                                p.text(vec2(r.min.x + 12.0, top + name_l.size.y + 2.0), &sub_l, soft);
                            }
                            let btn_h = 32.0;
                            let y = r.max.y - 8.0 - btn_h;
                            let res_r = Rect::from_min_size(vec2(r.min.x + 6.0, y), vec2(92.0, btn_h));
                            ui.in_rect(("trash restore", entry.id.as_str()), res_r, |ui| {
                                if ui.add(Button::new(crate::i18n::tr("trash_restore")).small().width(92.0)).clicked() {
                                    restore_item = Some(entry.clone());
                                }
                            });
                            let erase_r =
                                Rect::from_min_size(vec2(res_r.max.x + 8.0, y), vec2(164.0, btn_h));
                            ui.in_rect(("trash erase", entry.id.as_str()), erase_r, |ui| {
                                if ui
                                    .add(Button::new(crate::i18n::tr("trash_erase")).small().width(164.0).tinted(Color::RED))
                                    .clicked()
                                {
                                    ask_purge = Some((entry.id.clone(), entry.name.clone()));
                                }
                            });
                        }
                    });
                });
            }
            if ui.add(Button::new(crate::i18n::tr("common_done")).width(ui.available_width())).clicked() {
                close_trash = true;
            }
        });
        if close_trash {
            trash_open = false;
        }
        with(ctx, |s| s.trash_open = trash_open);
        if let Some(entry) = restore_item {
            match data.backend.restore(&entry.id) {
                Ok(doc_id) => {
                    if let Some(docs) = data.backend.library() {
                        data.documents = docs;
                        data.recents = data.backend.recents();
                    } else if data.doc(doc_id).is_none() {
                        let ext = std::path::Path::new(&entry.name)
                            .extension()
                            .and_then(|e| e.to_str())
                            .map(|e| e.to_ascii_lowercase())
                            .unwrap_or_default();
                        let kind = match ext.as_str() {
                            "docx" | "doc" | "odt" | "rtf" => DocKind::Word,
                            "xlsx" | "xls" | "ods" | "csv" => DocKind::Sheets,
                            "pptx" | "ppt" => DocKind::Slides,
                            "txt" | "md" => DocKind::Text,
                            _ => DocKind::Pdf,
                        };
                        data.documents.push(Document {
                            id: doc_id,
                            name: entry.name.clone(),
                            kind,
                            pages: 1,
                            size_kb: 120,
                            modified: Stamp::now(),
                            starred: entry.starred,
                            folder: entry.folder,
                        });
                    }
                    ctx.haptic(Feel::Confirm);
                    ctx.toast(Some(Icon::Check), format!("Restored {}", entry.name));
                }
                Err(_) => {
                    ctx.haptic(Feel::Reject);
                    ctx.toast(Some(Icon::Warning), format!("Couldn't restore {}", entry.name));
                }
            }
        }
        if let Some(p) = ask_purge {
            with(ctx, |s| s.purge_id = Some(p));
        }
    }

    // Confirm permanent erase from Recently Deleted.
    let purge_item = with(ctx, |s| s.purge_id.clone());
    if let Some((pid, pname)) = purge_item {
        let mut open = true;
        let msg = format!("Are you sure you want to permanently delete '{pname}'?");
        let picked =
            alert(ctx, Id::new("files purge alert"), &mut open, "Delete permanently", &msg, &["Cancel", "Delete"]);
        if !open {
            with(ctx, |s| s.purge_id = None);
        }
        if picked == Some(1) {
            with(ctx, |s| s.purge_id = None);
            if data.backend.purge(&pid).is_ok() {
                ctx.haptic(Feel::Reject);
                ctx.toast(Some(Icon::Trash), format!("Deleted {pname}"));
            } else {
                ctx.toast(Some(Icon::Warning), format!("Couldn't delete {pname}"));
            }
        }
    }
}

/// The marks of the actions, for the menu rows and quick actions.
pub fn mark(act: Act) -> super::glyphs::Mark {
    use super::glyphs::Mark;
    match act {
        Act::Open => Mark::Lib(Icon::Window),
        Act::Share => Mark::Lib(Icon::Share),
        Act::Rename => Mark::Lib(Icon::Pencil),
        Act::CopyFilename => Mark::Lib(Icon::Copy),
        Act::Print => Glyph::Print.into(),
        Act::OpenWith => Glyph::OpenWith.into(),
        Act::NewWindow => Mark::Lib(Icon::Window),
        Act::AddToFolder => Mark::Lib(Icon::Folder),
        Act::EditPdf => Glyph::EditNote.into(),
        Act::ReadAloud => Glyph::ReadAloud.into(),
        Act::Export => Glyph::Export.into(),
        Act::Compress => Glyph::Compress.into(),
        Act::SetPassword => Glyph::Lock.into(),
        Act::Duplicate => Mark::Lib(Icon::Copy),
        Act::SaveCopy => Mark::Lib(Icon::Download),
        Act::AddToFolder => Mark::Lib(Icon::Folder),
        Act::RemoveFromRecent => Glyph::RemoveCircle.into(),
        Act::Delete => Mark::Lib(Icon::Trash),
    }
}
