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
    Print,
    OpenWith,
    NewWindow,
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
    pending: Option<Pending>,
    /// The frame the overlays were last drawn in.
    drawn_in: u64,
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
        Act::Share => ctx.toast(Some(Icon::Share), "Share sheet opens here"),
        Act::Rename => with(ctx, |s| {
            s.rename_doc = Some(doc);
            s.rename_text = d.title();
            s.rename_open = true;
        }),
        Act::Print => ctx.toast(Some(Icon::Check), "The print dialog opens here"),
        Act::OpenWith => ctx.toast(Some(Icon::Link), "The app chooser opens here"),
        Act::NewWindow => ctx.toast(Some(Icon::Window), "Opens in a new window"),
        Act::EditPdf | Act::ReadAloud => open(nav, data, doc),
        Act::Export => nav.push(Route::ToolScreen(ToolKind::Convert)),
        Act::Compress => nav.push(Route::ToolScreen(ToolKind::Compress)),
        Act::SetPassword => nav.push(Route::ToolScreen(ToolKind::Protect)),
        Act::Duplicate => duplicate(ctx, data, &d),
        Act::SaveCopy => ctx.toast(Some(Icon::Download), "Saved a copy"),
        Act::RemoveFromRecent => data.recents.retain(|r| *r != doc),
        Act::Delete => with(ctx, |s| {
            s.delete_doc = Some(doc);
            s.delete_open = true;
        }),
    }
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
        _ => nav.push(Route::Viewer(doc)),
    }
}

fn duplicate(ctx: &mut Context, data: &mut Data, d: &Document) {
    let id = DocId(data.new_id());
    let name = format!("{} copy.{}", d.title(), d.kind.extension());
    data.documents.push(Document {
        id,
        name: name.clone(),
        modified: Stamp::NOW,
        starred: false,
        folder: "Downloads".into(),
        ..d.clone()
    });
    ctx.toast(Some(Icon::Copy), format!("Duplicated as {name} in Downloads"));
}

/// Removes files from every list.
fn delete(ctx: &mut Context, data: &mut Data, ids: &[DocId]) {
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
        ui.add(TextEdit::new(&mut text).hint("Enter name").width(width));
        ui.space(2.0);
        let gap = 10.0;
        let each = (width - gap) / 2.0;
        ui.spacing = gap;
        let trimmed = text.trim();
        let valid = !trimmed.is_empty() && !trimmed.starts_with('.');
        ui.horizontal(|ui| {
            if ui.add(Button::new("Cancel").width(each)).clicked() {
                answer = Some(false);
            }
            let done = ui.add_enabled(valid, |ui| ui.add(Button::new("Done").prominent().width(each)));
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
        Some(d) => format!("Are you sure you want to permanently delete '{}'?", d.name),
        None => "Are you sure you want to permanently delete this file?".to_string(),
    };
    let picked =
        alert(ctx, Id::new("files delete alert"), &mut open, "Delete file?", &message, &["Cancel", "Delete"]);
    with(ctx, |s| s.delete_open = open);
    if picked == Some(1)
        && let Some(d) = doc
    {
        delete(ctx, data, &[d.id]);
        ctx.toast(Some(Icon::Trash), format!("{} deleted", d.name));
    }

    // Delete the ticked files.
    let mut open = s.delete_many_open;
    let ids = s.delete_many.clone();
    let title =
        if ids.len() == 1 { "Delete 1 file?".to_string() } else { format!("Delete {} files?", ids.len()) };
    let picked = alert(
        ctx,
        Id::new("files delete many alert"),
        &mut open,
        &title,
        "They are removed from this phone.",
        &["Cancel", "Delete"],
    );
    with(ctx, |s| s.delete_many_open = open);
    if picked == Some(1) {
        delete(ctx, data, &ids);
        let n = ids.len();
        ctx.toast(
            Some(Icon::Trash),
            if n == 1 { "1 file deleted".to_string() } else { format!("{n} files deleted") },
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
}

/// The marks of the actions, for the menu rows and quick actions.
pub fn mark(act: Act) -> super::glyphs::Mark {
    use super::glyphs::Mark;
    match act {
        Act::Open => Mark::Lib(Icon::Window),
        Act::Share => Mark::Lib(Icon::Share),
        Act::Rename => Mark::Lib(Icon::Pencil),
        Act::Print => Glyph::Print.into(),
        Act::OpenWith => Glyph::OpenWith.into(),
        Act::NewWindow => Mark::Lib(Icon::Window),
        Act::EditPdf => Glyph::EditNote.into(),
        Act::ReadAloud => Glyph::ReadAloud.into(),
        Act::Export => Glyph::Export.into(),
        Act::Compress => Glyph::Compress.into(),
        Act::SetPassword => Glyph::Lock.into(),
        Act::Duplicate => Mark::Lib(Icon::Copy),
        Act::SaveCopy => Mark::Lib(Icon::Download),
        Act::RemoveFromRecent => Glyph::RemoveCircle.into(),
        Act::Delete => Mark::Lib(Icon::Trash),
    }
}
