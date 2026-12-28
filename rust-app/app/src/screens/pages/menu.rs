//! The two menus of this screen's tools.
//!
//! - [`grid`]: what a long press on a thumbnail opens, a morph menu with the
//!   page tools (select, turn, insert, extract, delete).
//! - [`PageMenu`]: the Kotlin app's page menu, for the office screen. A long press
//!   on a bare spot of a page opens it under the finger: four tools that
//!   start at that point, then page tools. The viewer opens it with
//!   [`PageMenu::open`] and draws it every frame with [`PageMenu::show`].

use rust_glass::prelude::*;
use rust_glass::widgets::popup::popup;

use super::icons::Glyph;
use crate::i18n::{tk, tr};
use crate::kit::menu::{Art, Cell, Row, cells, menu_divider, width_for};

// ------------------------------------------------------------------ the grid's menu

/// What the menu of a thumbnail chose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GridAction {
    /// Start organizing with this page ticked.
    Organize,
    /// Tick or untick the page.
    Toggle,
    RotateLeft,
    RotateRight,
    InsertAfter,
    Extract,
    Delete,
}

/// What the menu needs to know about the page it is for.
#[derive(Clone, Copy)]
pub struct GridMenu {
    /// Organizing: the menu offers to tick the page.
    pub organizing: bool,
    pub ticked: bool,
    /// The pages can be changed at all.
    pub editable: bool,
    /// More than one page: one can be deleted.
    pub can_delete: bool,
}

/// How long after a quick action its choice is returned: the menu has folded
/// back by then, as it has when a row's choice is.
const AFTER_FOLD: f64 = 0.22;

/// The menu of a long press on a thumbnail, as a morph out of the finger
/// (or out of a button-sized target): turn and extract side by side, then
/// select and insert, and Delete last. Returns the choice, in the frame the
/// menu has folded back.
pub fn grid(ctx: &mut Context, target: &Response, spec: GridMenu) -> Option<GridAction> {
    let menu = target.id.with("ctx");
    let pending = menu.with("chosen");
    let mut chosen = None;
    let mut quick = None;
    let labels = [tr("pages_rotate_left"), tr("pages_rotate_right"), tr("pages_extract")];
    let width = width_for(ctx, &labels, 232.0);
    context_menu(ctx, target, width, |ui| {
        let turns = [
            (GridAction::RotateLeft, Glyph::RotateLeft, labels[0], tk("rs_rotate_left"), spec.editable),
            (GridAction::RotateRight, Glyph::RotateRight, labels[1], tk("rs_rotate_right"), spec.editable),
            (GridAction::Extract, Glyph::FileOut, labels[2], tk("pages_extract"), true),
        ];
        let shown = turns.map(|(_, glyph, label, name, enabled)| Cell {
            art: glyph.into(),
            label,
            name: tr(name),
            enabled,
        });
        if let Some(i) = cells(ui, &shown) {
            quick = Some(turns[i].0);
        }
        menu_divider(ui);
        let mut pick = |action: GridAction, hit: bool| {
            if hit {
                chosen = Some(action);
            }
        };
        if spec.organizing {
            let (label, mark) =
                if spec.ticked { (tk("rs_deselect"), Icon::Close) } else { (tk("rs_select"), Icon::Check) };
            pick(GridAction::Toggle, Row::new(tr(label), mark).show(ui));
        } else {
            let row = Row::new(tr("rs_select_pages"), Icon::Check).disabled(!spec.editable);
            pick(GridAction::Organize, row.show(ui));
        }
        let row = Row::new(tr("rs_insert_page_after"), Glyph::FilePlus).disabled(!spec.editable);
        pick(GridAction::InsertAfter, row.show(ui));
        menu_divider(ui);
        let row = Row::new(tr("common_delete"), Icon::Trash)
            .destructive(true)
            .disabled(!(spec.editable && spec.can_delete));
        pick(GridAction::Delete, row.show(ui));
    });
    // A quick action is taken at once: keep it until the menu is back.
    if let Some(action) = quick {
        ctx.set(pending, Some((ctx.time + AFTER_FOLD, action)));
        ctx.set_popup(menu, false);
    }
    if let Some((due, action)) = ctx.get::<Option<(f64, GridAction)>>(pending) {
        if ctx.time >= due {
            ctx.set(pending, None::<(f64, GridAction)>);
            chosen = Some(action);
        } else {
            ctx.request_repaint();
        }
    }
    if chosen.is_some() {
        ctx.set_popup(menu, false);
    }
    chosen
}

// ------------------------------------------------------------------ the viewer's page menu

/// One thing the page menu can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageTool {
    AddComment,
    Draw,
    AddText,
    Sign,
    RecognizeText,
    CropPages,
    EditPdf,
    AddImage,
    /// Word only.
    EditDocument,
    ReadAloud,
    ExportPdf,
}

/// What the document allows, which sets what the menu offers.
#[derive(Clone, Copy, Debug)]
pub struct PageMenuSpec {
    /// A PDF, else an office document (Word, slides, sheet).
    pub pdf: bool,
    /// Word: Edit document is offered.
    pub word: bool,
    /// The page has text: Recognize text is not offered.
    pub page_has_text: bool,
    pub can_annotate: bool,
    pub can_fill: bool,
}

/// The page menu of the viewer. Keep one per viewer; open it at a point
/// with [`Self::open`] and call [`Self::show`] every frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct PageMenu {
    at: Option<Vec2>,
}

/// Width of the menu.
const WIDTH: f32 = 236.0;

impl PageMenu {
    /// Opens the menu under the finger at `at` (screen points).
    pub fn open(&mut self, ctx: &mut Context, at: Vec2) {
        self.at = Some(at);
        ctx.set_popup(Id::new("page menu"), true);
    }

    /// Whether it is open.
    pub fn is_open(&self, ctx: &Context) -> bool {
        ctx.popup_open(Id::new("page menu"))
    }

    /// Closes it.
    pub fn close(&mut self, ctx: &mut Context) {
        ctx.set_popup(Id::new("page menu"), false);
    }

    /// Draws the menu, unfolding from the point it was opened at, below the
    /// finger when it fits and above it when it does not. Returns the tool
    /// chosen, once the menu has folded away.
    pub fn show(&mut self, ctx: &mut Context, spec: PageMenuSpec) -> Option<PageTool> {
        let id = Id::new("page menu");
        let at = self.at?;
        let anchor = Rect::from_center_size(at, Vec2::splat(18.0));
        let mut chosen = None;
        let labels = [
            tr("common_tool_comment"),
            tr("common_tool_draw"),
            tr("toolbar_tool_text"),
            tr("common_sign"),
        ];
        let width = if spec.pdf { width_for(ctx, &labels, WIDTH) } else { WIDTH };
        popup(ctx, id, anchor, width, |ui| {
            if spec.pdf {
                let sign = spec.can_fill || spec.can_annotate;
                let tools = [
                    (PageTool::AddComment, Art::from(Glyph::CommentPlus), labels[0], tk("viewer_add_comment"), spec.can_annotate),
                    (PageTool::Draw, Art::from(Icon::Pencil), labels[1], tk("common_tool_draw"), spec.can_annotate),
                    (PageTool::AddText, Art::from(Glyph::TextT), labels[2], tk("viewer_add_text"), spec.can_annotate),
                    (PageTool::Sign, Art::from(Glyph::Signature), labels[3], tk("common_sign"), sign),
                ];
                let shown: Vec<_> = tools.into_iter().filter(|t| t.0 != PageTool::Sign || t.4).collect();
                let row: Vec<Cell> = shown
                    .iter()
                    .map(|&(_, art, label, name, enabled)| Cell { art, label, name: tr(name), enabled })
                    .collect();
                if let Some(i) = cells(ui, &row) {
                    chosen = Some(shown[i].0);
                }
                menu_divider(ui);
                if !spec.page_has_text
                    && Row::new(tr("common_tool_recognize_text"), Glyph::ScanText).show(ui)
                {
                    chosen = Some(PageTool::RecognizeText);
                }
                if Row::new(tr("common_tool_crop"), Glyph::Crop).show(ui) {
                    chosen = Some(PageTool::CropPages);
                }
                menu_divider(ui);
                if Row::new(tr("common_tool_edit_pdf"), Icon::Pencil).show(ui) {
                    chosen = Some(PageTool::EditPdf);
                }
                if Row::new(tr("viewer_add_image"), Glyph::ImagePlus).show(ui) {
                    chosen = Some(PageTool::AddImage);
                }
            } else {
                if spec.word && Row::new(tr("word_edit"), Icon::Pencil).show(ui) {
                    chosen = Some(PageTool::EditDocument);
                }
                if Row::new(tr("common_tool_read_aloud"), Icon::Volume).show(ui) {
                    chosen = Some(PageTool::ReadAloud);
                }
                menu_divider(ui);
                if Row::new(tr("office_export_pdf"), Icon::Download).show(ui) {
                    chosen = Some(PageTool::ExportPdf);
                }
            }
        });
        if chosen.is_some() {
            ctx.set_popup(id, false);
        }
        chosen
    }
}
