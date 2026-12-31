//! The bars of the Word, text and slides viewer, on the shared shell
//! (`kit::doc_shell`) as the PDF viewer's, after Preview, Pages and Keynote on
//! iOS 27: Back (and Thumbnails for a deck), the title with its document menu,
//! More (and Present) at the top; Edit, Info and Share in glass groups at the
//! foot. In Edit mode More grows into Done, with Undo and Redo beside it.

use rust_glass::prelude::*;
use rust_glass::widgets::menu::{MenuItem, menu_divider};

use super::Act;
use crate::kit::doc_shell::{self as shell, Item, MenuOf, Metrics, Placement, Swap, Symbol};
use crate::kit::menu::MenuActions;
use crate::screens::viewer::bars::doc_header;
use crate::screens::viewer::icons::Glyph;

/// The menus' width, as the viewer's.
const MENU_W: f32 = 250.0;

/// What the bars show.
pub(super) struct Chrome<'a> {
    pub title: &'a str,
    /// "PPTX · 5.2 MB · 18 slides", under the name in the document menu.
    pub about: &'a str,
    pub deck: bool,
    pub starred: bool,
    /// The speaker notes are under the slide.
    pub notes: bool,
    /// The first slide, for the document menu (a blank page without one).
    pub thumb: Option<ImageId>,
    pub thumb_size: Vec2,
    /// How far Edit mode has the screen, 0 to 1.
    pub edit: f32,
    pub can_undo: bool,
    pub can_redo: bool,
    /// How far the thumbnail sidebar is in, and where it ends on screen.
    pub sidebar: f32,
    pub cover: f32,
    /// The document is open: its tools are there.
    pub ready: bool,
    /// Open tabs, in the group of the one in front.
    pub tabs: usize,
}

pub(super) fn top(ctx: &mut Context, m: &Metrics, c: &Chrome, swap: &mut Swap, act: &mut Option<Act>) {
    let mut items = Vec::with_capacity(4);
    if c.deck {
        items.push(
            Item::new(Act::Thumbnails, "Thumbnails", Symbol::Glyph(Glyph::Sidebar), Placement::Leading)
                .enabled(c.ready),
        );
    }
    items.push(Item::new(Act::Back, "Back", Symbol::Glyph(Glyph::BackBar), Placement::Leading).back());
    if c.ready {
        items.push(Item::new(Act::Back, "More", Symbol::More, Placement::Trailing).menu(MENU_W));
        if c.deck {
            items.push(Item::new(Act::Present, "Present", Symbol::Icon(Icon::Play), Placement::Trailing));
        }
    }
    let mode = Some(shell::Mode {
        t: c.edit,
        button: Item::new(Act::Done, "Done", Symbol::Glyph(Glyph::EditText), Placement::Trailing).active(true),
        undo: Item::new(Act::Undo, "Undo", Symbol::Glyph(Glyph::Undo), Placement::Trailing).enabled(c.can_undo),
        redo: Item::new(Act::Redo, "Redo", Symbol::Glyph(Glyph::Redo), Placement::Trailing).enabled(c.can_redo),
    });
    let top = shell::Top {
        items: &items,
        title: c.title,
        title_menu: c.ready.then_some(MENU_W),
        content: 1.0,
        sidebar: c.sidebar,
        mode,
        word: None,
    };
    let mut picked = None;
    let shown = crate::screens::tabs::chrome();
    let hit = shell::top_bar(ctx, m, shown, &top, swap, &mut |ui, which| match which {
        MenuOf::Title => doc_menu(ui, c, &mut picked),
        MenuOf::Item(_) => more_menu(ui, c, &mut picked),
    });
    *act = picked.or(hit).or(*act);
}

/// The groups at the foot, `shown` 0 to 1.
pub(super) fn bottom(ctx: &mut Context, m: &Metrics, shown: f32, c: &Chrome, act: &mut Option<Act>) {
    let mut items = Vec::with_capacity(3);
    if !c.deck {
        items.push(Item::new(Act::Edit, "Edit", Symbol::Glyph(Glyph::EditText), Placement::BottomLeading));
    }
    let trail = Placement::BottomTrailing;
    items.push(Item::new(Act::Info, "Info", Symbol::Glyph(Glyph::InfoMark), trail).priority(60));
    if c.ready {
        let n = c.tabs.clamp(1, u16::MAX as usize) as u16;
        items.push(Item::new(Act::Tabs, "Tabs", Symbol::Count(n), trail).priority(70));
    }
    let shown = shown * crate::screens::tabs::chrome();
    let out = shell::bottom_bar(ctx, m, shown, &items, c.cover, 0.0, &mut |_, _| false);
    *act = out.hit.or(*act);
}

/// The document menu, out of the title: what acts on the file.
fn doc_menu(ui: &mut Ui, c: &Chrome, act: &mut Option<Act>) -> bool {
    let mut chosen = None;
    if doc_header(ui, c.title, c.about, c.thumb, c.thumb_size) {
        *act = Some(Act::Share);
        return true;
    }
    let star = if c.starred { "Unstar" } else { "Star" };
    let cells = [(Icon::Star, star), (Icon::Pencil, "Rename"), (Icon::Window, "Tabs")];
    match MenuActions::new(&cells).show(ui) {
        Some(0) => chosen = Some(Act::Star),
        Some(1) => chosen = Some(Act::Rename),
        Some(_) => chosen = Some(Act::Tabs),
        None => {}
    }
    menu_divider(ui);
    row(ui, &mut chosen, "Move\u{2026}", Icon::Folder, Act::Move);
    row(ui, &mut chosen, "Export as PDF", Icon::Document, Act::ExportPdf);
    row(ui, &mut chosen, "Export\u{2026}", Icon::Share, Act::SaveAs);
    row(ui, &mut chosen, "Print\u{2026}", Icon::Printer, Act::Print);
    row(ui, &mut chosen, "Save to Downloads", Icon::Download, Act::Downloads);
    pick(chosen, act)
}

/// More: how the document is seen.
fn more_menu(ui: &mut Ui, c: &Chrome, act: &mut Option<Act>) -> bool {
    let mut chosen = None;
    row(ui, &mut chosen, "Read Aloud", Icon::Volume, Act::ReadAloud);
    if c.deck {
        let notes = if c.notes { "Hide Presenter Notes" } else { "Show Presenter Notes" };
        row(ui, &mut chosen, notes, Icon::Info, Act::Notes);
    }
    row(ui, &mut chosen, "Quick Preview", Icon::Eye, Act::QuickPreview);
    pick(chosen, act)
}

fn pick(chosen: Option<Act>, act: &mut Option<Act>) -> bool {
    if chosen.is_some() {
        *act = chosen;
        return true;
    }
    false
}

/// A row of a menu with an icon.
fn row(ui: &mut Ui, chosen: &mut Option<Act>, label: &str, icon: Icon, a: Act) {
    if ui.add(MenuItem::new(label).icon(icon)).clicked() {
        *chosen = Some(a);
    }
}
