//! "Add to folder" in the file menu: a sheet listing the folders (a tick by
//! the one the file is in), New folder and Take out of folder. The folders
//! themselves (their page, icons, delete) belong to `screens/folders`.

use crate::i18n::tr;
use rust_glass::prelude::*;
use rust_glass::widgets::dialog::{modal, sheet};
use rust_glass::widgets::press::flat_press;

use crate::kit::field::Field;
use crate::mock::{Data, DocId, FolderFile, FolderId};
use crate::screens::folders::icon_of;

#[derive(Clone, Default)]
struct Ask {
    doc: Option<DocId>,
    naming: bool,
    name: String,
    focus: u32,
}

fn key() -> Id {
    Id::new("artefact files to folder")
}

fn with<R>(ctx: &mut Context, f: impl FnOnce(&mut Ask) -> R) -> R {
    let mut a: Ask = ctx.get(key());
    let out = f(&mut a);
    ctx.set(key(), a);
    out
}

/// Opens the folder picker for `doc`.
pub fn ask(ctx: &mut Context, doc: DocId) {
    with(ctx, |a| a.doc = Some(doc));
}

fn file_of(data: &Data, doc: DocId) -> Option<FolderFile> {
    let d = data.doc(doc)?;
    let path = data.backend.path(doc).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    Some(FolderFile { name: d.name.clone(), path, size: u64::from(d.size_kb) * 1024 })
}

/// Draws the picker and the New folder dialog (once a frame, from `overlays`).
pub fn overlays(ctx: &mut Context, data: &mut Data) {
    let a: Ask = ctx.get(key());
    let id = Id::new("files folder picker");
    let mut open = a.doc.is_some() && !a.naming;
    if !crate::kit::showing(ctx, id, open) && !a.naming {
        return;
    }
    let Some(doc) = a.doc else { return };
    let Some(file) = file_of(data, doc) else {
        with(ctx, |a| *a = Ask::default());
        return;
    };
    let current = data.folder_holding_file(&file.name);

    enum Pick {
        Into(FolderId),
        New,
        Out,
    }
    let mut pick = None;
    if !a.naming {
        let folders: Vec<(FolderId, String, Icon)> =
            data.folders.iter().rev().map(|f| (f.id, f.name.clone(), icon_of(&f.icon))).collect();
        let rows_n = folders.len() + 1 + usize::from(current.is_some());
        let height = (110.0 + rows_n as f32 * 52.0).min(ctx.screen.height() * 0.7);
        sheet(ctx, id, &mut open, 380.0, height, |ui| {
            ui.heading(if current.is_some() { tr("folder_move") } else { tr("folder_add") });
            ui.space(6.0);
            ScrollArea::new().id("files folder picker rows").hide_bars().fade(8.0, 16.0).show(ui, |ui| {
                let ink = ui.surface.text_color();
                let row = |ui: &mut Ui, n: usize, icon: Icon, label: &str, ticked: bool| -> bool {
                    let rect = ui.allocate(vec2(ui.available_width(), 48.0));
                    let r = ui.interact(ui.make_id(("to folder row", n)), rect, Sense::Click);
                    let sink = flat_press(ui.ctx, &r);
                    let shown = rect.scale_from_center(sink, sink);
                    ui.painter().icon(vec2(shown.min.x + 22.0, shown.center().y), 20.0, icon, ink.fade(0.85));
                    let l = ui.layout_text(label, &TextStyle::new(16.0).truncate(shown.width() - 90.0));
                    ui.painter().text(vec2(shown.min.x + 48.0, shown.center().y - l.size.y * 0.5), &l, ink);
                    if ticked {
                        ui.painter().icon(vec2(shown.max.x - 20.0, shown.center().y), 18.0, Icon::Check, Color::BLUE);
                    }
                    r.clicked
                };
                for (i, (fid, name, icon)) in folders.iter().enumerate() {
                    if row(ui, i, *icon, name, current == Some(*fid)) {
                        pick = Some(Pick::Into(*fid));
                    }
                }
                if row(ui, 1000, Icon::Plus, "New folder\u{2026}", false) {
                    pick = Some(Pick::New);
                }
                if current.is_some() && row(ui, 1001, Icon::Minus, tr("folder_take_out"), false) {
                    pick = Some(Pick::Out);
                }
            });
        });
    }
    match pick {
        Some(Pick::Into(f)) => {
            let moved = current.is_some();
            data.put_file_in_folder(file, Some(f));
            let n = data.folder(f).map_or_else(String::new, |f| f.name.clone());
            ctx.haptic(Feel::Confirm);
            ctx.toast(Some(Icon::Folder), if moved { format!("Moved to {n}") } else { format!("Added to {n}") });
            open = false;
        }
        Some(Pick::New) => {
            with(ctx, |a| {
                a.naming = true;
                a.name.clear();
                a.focus = 0;
            });
            open = false;
        }
        Some(Pick::Out) => {
            data.put_file_in_folder(file.clone(), None);
            ctx.haptic(Feel::Tap);
            ctx.toast(Some(Icon::Folder), "Taken out of the folder");
            open = false;
        }
        None => {}
    }

    // The name of a new folder.
    let a: Ask = ctx.get(key());
    if a.naming {
        let mut name = a.name.clone();
        let mut naming = true;
        let mut answer = None;
        let mut focus = a.focus;
        modal(ctx, Id::new("files new folder dialog"), &mut naming, 320.0, |ui| {
            ui.spacing = 12.0;
            let ink = ui.surface.text_color();
            ui.styled_text(tr("folder_new"), TextStyle::new(17.0).weight(Weight::Semibold), ink);
            let width = ui.available_width();
            let field = ui.allocate(vec2(width, 46.0));
            ui.painter().fill(field, 14.0, ink.fade(0.08));
            let first = focus == 0;
            focus = 1;
            ui.in_rect("files folder name field", field.shrink2(vec2(14.0, 0.0)), |ui| {
                let fid = ui.make_id("files folder name");
                let out = Field::new(fid, &mut name)
                    .style(TextStyle::new(16.0))
                    .hint(crate::i18n::tr("folder_name_hint"))
                    .focus(first)
                    .caret_at_end(true)
                    .width(width - 28.0)
                    .min_height(46.0)
                    .centered()
                    .show(ui);
                if out.enter && !out_text_blank(&name) {
                    answer = Some(true);
                }
            });
            if name.chars().count() > 80 {
                name = name.chars().take(80).collect();
            }
            let gap = 10.0;
            let each = (width - gap) / 2.0;
            ui.spacing = gap;
            let valid = !name.trim().is_empty();
            ui.horizontal(|ui| {
                if ui.add(Button::new(crate::i18n::tr("common_cancel")).width(each)).clicked() {
                    answer = Some(false);
                }
                if ui.add_enabled(valid, |ui| ui.add(Button::new(crate::i18n::tr("common_create")).prominent().width(each))).clicked() {
                    answer = Some(true);
                }
            });
        });
        if answer == Some(true)
            && let Some(f) = data.new_folder(&name)
            && let Some(file) = file_of(data, doc)
        {
            let n = data.folder(f).map_or_else(String::new, |f| f.name.clone());
            data.put_file_in_folder(file, Some(f));
            ctx.haptic(Feel::Confirm);
            ctx.toast(Some(Icon::Folder), format!("Added to {n}"));
        }
        if answer.is_some() || !naming {
            with(ctx, |a| *a = Ask::default());
        } else {
            with(ctx, |a| {
                a.name = name;
                a.focus = focus;
            });
        }
        return;
    }
    if !open {
        with(ctx, |a| a.doc = None);
    }
}

fn out_text_blank(s: &str) -> bool {
    s.trim().is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screens::files::actions::{self, Act};
    use crate::shell::Route;
    use crate::soft::Soft;

    #[test]
    fn the_picker_opens_and_a_file_goes_into_a_folder() {
        let mut s = Soft::open(Route::Files);
        s.wait(20);
        let doc = s.app.data.documents.first().map(|d| d.id).expect("a document");
        let folder = s.app.data.new_folder("Work").expect("folder");
        let mut nav = crate::shell::Nav::new(Route::Files);
        actions::perform(&mut s.ctx, &mut nav, &mut s.app.data, doc, Act::AddToFolder);
        s.wait(30);
        assert!(s.ctx.get::<Ask>(key()).doc == Some(doc));
        let file = file_of(&s.app.data, doc).unwrap();
        s.app.data.put_file_in_folder(file.clone(), Some(folder));
        assert_eq!(s.app.data.folder_holding_file(&file.name), Some(folder));
        s.wait(10);
    }
}
