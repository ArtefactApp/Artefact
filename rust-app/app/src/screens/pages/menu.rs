//! The two menus of this screen's tools.
//!
//! - [`grid`]: what a long press on a thumbnail opens, a morph menu with the
//!   page tools (select, turn, insert, extract, delete).
//! - [`PageMenu`]: the Kotlin app's page menu, for the office screen. A long press
//!   on a bare spot of a page opens it under the finger: four tools that
//!   start at that point, then page tools. The viewer opens it with
//!   [`PageMenu::open`] and draws it every frame with [`PageMenu::show`].

use rust_glass::accessibility::Role;
use rust_glass::context::Cursor;
use rust_glass::prelude::*;
use rust_glass::widgets::popup::popup;
use rust_glass::widgets::press::PressEffect;

use super::icons::{self, Glyph, Mark};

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

/// A row: the label, and its icon at the end of the row.
fn row(ui: &mut Ui, label: &str, mark: impl Into<Mark>, destructive: bool, enabled: bool) -> bool {
    let mut item = MenuItem::new(label);
    if destructive {
        item = item.destructive();
    }
    let r = ui.add_enabled(enabled, |ui| ui.add(item));
    let color = if destructive { Color::RED } else { ui.surface.secondary_color() };
    let color = if enabled { color } else { color.fade(0.4) };
    icons::draw(&mut ui.painter(), vec2(r.rect.max.x - 22.0, r.rect.center().y), 18.0, mark, color);
    r.clicked
}

/// The menu of a long press on a thumbnail, as a morph out of the finger
/// (or out of a button-sized target). Returns the choice, in the frame the
/// menu has folded back.
pub fn grid(ctx: &mut Context, target: &Response, spec: GridMenu) -> Option<GridAction> {
    let menu = target.id.with("ctx");
    let mut chosen = None;
    context_menu(ctx, target, 232.0, |ui| {
        let mut pick = |action: GridAction, hit: bool| {
            if hit {
                chosen = Some(action);
            }
        };
        if spec.organizing {
            let (label, mark) = if spec.ticked { ("Deselect", Icon::Close) } else { ("Select", Icon::Check) };
            pick(GridAction::Toggle, row(ui, label, mark, false, true));
        } else {
            pick(GridAction::Organize, row(ui, "Select pages", Icon::Check, false, spec.editable));
        }
        ui.separator();
        pick(GridAction::RotateLeft, row(ui, "Rotate left", Glyph::RotateLeft, false, spec.editable));
        pick(GridAction::RotateRight, row(ui, "Rotate right", Glyph::RotateRight, false, spec.editable));
        ui.separator();
        pick(GridAction::InsertAfter, row(ui, "Insert page after", Glyph::FilePlus, false, spec.editable));
        pick(GridAction::Extract, row(ui, "Extract", Glyph::FileOut, false, true));
        ui.separator();
        pick(GridAction::Delete, row(ui, "Delete", Icon::Trash, true, spec.editable && spec.can_delete));
    });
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
        popup(ctx, id, anchor, WIDTH, |ui| {
            if spec.pdf {
                let tools: [(PageTool, Mark, &str, bool); 4] = [
                    (PageTool::AddComment, Glyph::CommentPlus.into(), "Add comment", spec.can_annotate),
                    (PageTool::Draw, Icon::Pencil.into(), "Draw", spec.can_annotate),
                    (PageTool::AddText, Glyph::TextT.into(), "Add text", spec.can_annotate),
                    (PageTool::Sign, Glyph::Signature.into(), "Sign", spec.can_fill || spec.can_annotate),
                ];
                let shown: Vec<_> = tools.iter().filter(|t| t.0 != PageTool::Sign || t.3).collect();
                icon_row(ui, &shown, &mut chosen, spec);
                ui.space(2.0);
                ui.separator();
                ui.space(2.0);
                if !spec.page_has_text && page_row(ui, "Recognize text", Glyph::ScanText, true) {
                    chosen = Some(PageTool::RecognizeText);
                }
                if page_row(ui, "Crop pages", Glyph::Crop, true) {
                    chosen = Some(PageTool::CropPages);
                }
                if page_row(ui, "Edit PDF", Icon::Pencil, true) {
                    chosen = Some(PageTool::EditPdf);
                }
                if page_row(ui, "Add image", Glyph::ImagePlus, true) {
                    chosen = Some(PageTool::AddImage);
                }
            } else {
                if spec.word && page_row(ui, "Edit document", Icon::Pencil, true) {
                    chosen = Some(PageTool::EditDocument);
                }
                if page_row(ui, "Read aloud", Icon::Volume, true) {
                    chosen = Some(PageTool::ReadAloud);
                }
                if page_row(ui, "Export as PDF", Icon::Download, true) {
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

/// A row of the page menu: the label, a glyph at 65 percent at the end.
fn page_row(ui: &mut Ui, label: &str, mark: impl Into<Mark>, enabled: bool) -> bool {
    row(ui, label, mark, false, enabled)
}

/// The row of round tools: each a 44 point box with a 24 point glyph,
/// spread evenly; one that is not allowed is drawn at 35 percent.
fn icon_row(
    ui: &mut Ui,
    tools: &[&(PageTool, Mark, &str, bool)],
    chosen: &mut Option<PageTool>,
    _spec: PageMenuSpec,
) {
    let w = ui.available_width();
    let n = tools.len().max(1) as f32;
    let rect = ui.allocate(vec2(w, 56.0));
    let id = ui.next_id();
    for (i, (tool, mark, label, enabled)) in tools.iter().map(|t| &**t).enumerate() {
        let cx = rect.min.x + w * (i as f32 + 0.5) / n;
        let cell = Rect::from_center_size(vec2(cx, rect.center().y), Vec2::splat(44.0));
        let res = ui.interact(id.with(i), cell, Sense::Click);
        if let Some(node) = ui.access(res.id, Role::Button, cell) {
            node.label(*label);
        }
        if *enabled {
            ui.ctx.focusable(res.id);
        }
        if res.hovered && *enabled {
            ui.ctx.cursor = Cursor::Pointer;
        }
        let g = PressEffect::update(ui.ctx, &res, if *enabled { 1.0 } else { 0.0 });
        if res.clicked && *enabled {
            *chosen = Some(*tool);
            ui.ctx.haptic(Feel::Tap);
        }
        let hover = ui.ctx.animate_bool(res.id.with("hover"), res.hovered && *enabled, Tuning::SNAP);
        let ink = ui.surface.text_color().fade(if *enabled { 1.0 } else { 0.35 });
        let wash = ui.surface.fill_color();
        let mut p = ui.painter();
        p.fill(
            Rect::from_center_size(cell.center(), cell.size() * g.scale),
            Corner::Capsule,
            wash.fade(hover),
        );
        icons::draw(&mut p, cell.center(), 24.0 * g.scale, *mark, ink);
    }
}
