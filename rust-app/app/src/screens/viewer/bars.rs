//! The viewer's bars, on the shared shell (`kit::doc_shell`), as Preview's:
//! Thumbnails, Back, the title with its document menu and More at the top;
//! the document's tools and Info, Share, Find in two groups at the bottom;
//! and the page scrubbers. Each returns what was asked for as an
//! [`Action`]; the screen does it.

use crate::kit::menu::MenuActions;
use rust_glass::accessibility::Role;
use rust_glass::prelude::*;
use rust_glass::widgets::menu::menu_divider;

use super::quick::{self, QuickTool};
use crate::kit::doc_shell::{self as shell, Item, MenuOf, Metrics, Placement, Symbol};
use crate::screens::viewer::icons::Glyph;

pub use crate::kit::doc_shell::Swap;

/// A round button of the modes' bars (Find, Measure, Add link).
pub const BUTTON: f32 = 42.0;
/// The modes' top row, below the status bar.
pub const TOP_H: f32 = 64.0;
/// Space between the modes' bars and the screen's sides.
pub const SIDE: f32 = 12.0;
/// The menus' width, as Preview's.
const MENU_W: f32 = 250.0;

/// What a bar asks the screen for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Back,
    /// The thumbnail sidebar, in or out.
    Thumbnails,
    Info,
    Find,
    Share,
    /// Open another file.
    Open,
    Undo,
    Redo,
    Menu(MenuAction),
    /// A tool of the bar or of More ▸ Tools.
    Tool(QuickTool),
    /// More ▸ Customize Toolbar.
    Customize,
    /// Go to Page.
    GoTo,
    /// The scrubber was dragged to this fraction of the document.
    Scrub(f32),
    /// The sideways scrubber was dragged onto this page.
    ScrubPage(usize),
    /// The More button (it opens a menu; never asked for).
    More,
    /// The tinted button of Markup or Edit Text mode: leave the mode.
    Done,
}

/// The rows of the document menu and of More.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAction {
    Star,
    Rename,
    Move,
    Bookmark,
    ReadAloud,
    Present,
    SlideNotes,
    Print,
    ViewSettings,
    Night,
    Pages,
    Bookmarks,
    Tabs,
    Comments,
    Signatures,
    Attachments,
    ExportHighlights,
    ExportAs,
    Compress,
    Combine,
    Split,
    SetPassword,
    SaveCopy,
    Undo,
    Redo,
}

/// Runs `f` with the modes' button size.
pub fn sized<R>(ui: &mut Ui, f: impl FnOnce(&mut Ui) -> R) -> R {
    let saved = ui.ctx.theme.control_height;
    ui.ctx.theme.control_height = BUTTON;
    let out = f(ui);
    ui.ctx.theme.control_height = saved;
    out
}

/// What the bars show.
pub struct Bars<'a> {
    pub title: &'a str,
    pub pdf: bool,
    pub slides: bool,
    /// Under the name in the document menu: "PDF · 2.4 MB · 19 pages".
    pub about: &'a str,
    /// A page of the document and its size in points, for the document menu.
    pub thumb: Option<ImageId>,
    pub thumb_size: Vec2,
    /// Undo and Redo, with what they would do.
    pub undo: Option<&'a str>,
    pub redo: Option<&'a str>,
    /// Open PDF tabs.
    pub tabs: usize,
    /// The document menu offers Open Another File (Settings).
    pub open: bool,
    pub starred: bool,
    pub bookmarked: bool,
    pub night: bool,
    /// The document has files attached.
    pub attachments: bool,
    /// Copying is allowed: Export Highlights.
    pub highlights: bool,
    /// The document's tools on the bar, and those More ▸ Tools lists.
    pub tools: &'a [QuickTool],
    pub more_tools: &'a [QuickTool],
    /// The tool that is on.
    pub active: Option<QuickTool>,
    /// Find in the bottom group (not in Reading Mode).
    pub find: bool,
    /// Customize Toolbar in More (PDFs).
    pub customize: bool,
    /// The title and More, fading while Find takes the row.
    pub content: f32,
    /// How far the thumbnail sidebar is in, and where it ends on screen.
    pub sidebar: f32,
    pub cover: f32,
    /// How far Markup mode has the screen, 0 to 1, and whether its Undo and
    /// Redo would do anything.
    pub markup: f32,
    /// How far Edit Text mode has the screen, 0 to 1.
    pub edit: f32,
    pub can_undo: bool,
    pub can_redo: bool,
}

// ------------------------------------------------------------------ top

/// The top bar `shown` (0 away, 1 in place).
pub fn top(ctx: &mut Context, m: &Metrics, shown: f32, bars: &Bars, swap: &mut Swap, out: &mut Vec<Action>) {
    let items = [
        Item::new(Action::Thumbnails, "Thumbnails", Symbol::Glyph(Glyph::Sidebar), Placement::Leading)
            .priority(60),
        Item::new(Action::Back, "Back", Symbol::Glyph(Glyph::BackBar), Placement::Leading)
            .back()
            .priority(100),
        Item::new(Action::More, "More", Symbol::More, Placement::Trailing).menu(MENU_W).priority(100),
    ];
    // Markup and Edit Text take the top bar the same way: the mode's button,
    // tinted, beside More, and Undo and Redo before them.
    let (t, name, glyph) = if bars.edit > 0.001 {
        (bars.edit, "Edit Text", Glyph::EditText)
    } else {
        (bars.markup, "Markup", Glyph::Markup)
    };
    let mode = (t > 0.001).then(|| shell::Mode {
        t,
        button: Item::new(Action::Done, name, Symbol::Glyph(glyph), Placement::Trailing).active(true),
        undo: Item::new(Action::Undo, "Undo", Symbol::Glyph(Glyph::Undo), Placement::Trailing)
            .enabled(bars.can_undo),
        redo: Item::new(Action::Redo, "Redo", Symbol::Glyph(Glyph::Redo), Placement::Trailing)
            .enabled(bars.can_redo),
    });
    let top = shell::Top {
        items: &items,
        title: bars.title,
        title_menu: Some(MENU_W),
        content: bars.content,
        sidebar: bars.sidebar,
        mode,
        word: None,
    };
    let mut picked = Vec::new();
    let hit = shell::top_bar(ctx, m, shown, &top, swap, &mut |ui, which| match which {
        MenuOf::Title => doc_menu(ui, bars, &mut picked),
        MenuOf::Item(_) => more_menu(ui, bars, &mut picked),
    });
    if let Some(a) = hit {
        out.push(a);
    }
    out.append(&mut picked);
}

/// The top bar before the document is open (loading, a password, a file
/// that won't open): Back and the name, Thumbnails dimmed in its place.
pub fn not_open(ctx: &mut Context, m: &Metrics, title: &str, swap: &mut Swap, out: &mut Vec<Action>) {
    let items = [
        Item::new(Action::Thumbnails, "Thumbnails", Symbol::Glyph(Glyph::Sidebar), Placement::Leading)
            .enabled(false),
        Item::new(Action::Back, "Back", Symbol::Glyph(Glyph::BackBar), Placement::Leading).back(),
    ];
    let top = shell::Top { items: &items, title, title_menu: None, content: 1.0, sidebar: 0.0, mode: None, word: None };
    if let Some(a) = shell::top_bar(ctx, m, 1.0, &top, swap, &mut |_, _| false) {
        out.push(a);
    }
}

/// Whether More ▸ Tools is open, and the frame More was last drawn.
#[derive(Clone, Copy, Default)]
struct ToolsOpen {
    open: bool,
    frame: u64,
}

/// More: View, Navigate, Read, Review, Tools, then Undo, Redo and
/// Customize Toolbar. Returns true when a row was picked.
fn more_menu(ui: &mut Ui, bars: &Bars, out: &mut Vec<Action>) -> bool {
    let key = Id::new("viewer more tools");
    let mut tools: ToolsOpen = ui.ctx.get(key);
    if tools.frame + 1 < ui.ctx.frame {
        tools.open = false;
    }
    tools.frame = ui.ctx.frame;
    let mut chosen = None;
    let c = &mut chosen;
    // Short, so the glass stays small: three side by side, four rows, and
    // the rest under More.
    let night = if bars.night { "Day" } else { "Night" };
    let mark = if bars.bookmarked { "Unmark" } else { "Bookmark" };
    let night_icon = if bars.night { Icon::Sun } else { Icon::Moon };
    let cells = [(night_icon, night), (Icon::Bookmark, mark), (Icon::Volume, "Read")];
    match MenuActions::new(&cells).show(ui) {
        Some(0) => *c = Some(Action::Menu(MenuAction::Night)),
        Some(1) => *c = Some(Action::Menu(MenuAction::Bookmark)),
        Some(_) => *c = Some(Action::Menu(MenuAction::ReadAloud)),
        None => {}
    }
    menu_divider(ui);
    row(ui, c, "Go to Page\u{2026}", Icon::Hash, Action::GoTo);
    row(ui, c, "Contents & Bookmarks\u{2026}", Icon::List, Action::Menu(MenuAction::Bookmarks));
    row(ui, c, "View Options\u{2026}", Icon::Eye, Action::Menu(MenuAction::ViewSettings));
    row(ui, c, "Organize Pages", Icon::Grid, Action::Menu(MenuAction::Pages));
    // In Markup, Undo and Redo are on the bar: one action, one place.
    let history = bars.markup <= 0.001 && bars.edit <= 0.001;
    if ui.add(MenuItem::new("More").icon(Icon::Ellipsis).expands(tools.open)).clicked() {
        tools.open = !tools.open;
    }
    if tools.open {
        if bars.slides {
            row(ui, c, "Present", Icon::Play, Action::Menu(MenuAction::Present));
            row(ui, c, "Slide Notes", Icon::Info, Action::Menu(MenuAction::SlideNotes));
        }
        if bars.pdf {
            row(ui, c, "Comments\u{2026}", Icon::Bubble, Action::Menu(MenuAction::Comments));
            row(ui, c, "Signatures\u{2026}", Icon::Signature, Action::Menu(MenuAction::Signatures));
            if bars.highlights {
                row(ui, c, "Export Highlights\u{2026}", Icon::Download, Action::Menu(MenuAction::ExportHighlights));
            }
            if bars.attachments {
                row(ui, c, "Attachments\u{2026}", Icon::Paperclip, Action::Menu(MenuAction::Attachments));
            }
        }
        for t in bars.more_tools {
            row(ui, c, t.title(), t.icon(), Action::Tool(*t));
        }
        if let Some(u) = bars.undo.filter(|_| history) {
            let label = format!("Undo {u}");
            row(ui, c, label.trim(), Icon::Undo, Action::Undo);
        }
        if let Some(r) = bars.redo.filter(|_| history) {
            let label = format!("Redo {r}");
            row(ui, c, label.trim(), Icon::Redo, Action::Redo);
        }
        if bars.customize {
            row(ui, c, "Customize Toolbar\u{2026}", Icon::Sliders, Action::Customize);
        }
    }
    ui.ctx.set(key, tools);
    if let Some(a) = chosen {
        out.push(a);
        return true;
    }
    false
}

/// The document menu, out of the title: the document (a page of it, its
/// name, kind and size, Share), then what acts on the file as a whole.
fn doc_menu(ui: &mut Ui, bars: &Bars, out: &mut Vec<Action>) -> bool {
    let mut chosen = None;
    if doc_header(ui, bars.title, bars.about, bars.thumb, bars.thumb_size) {
        out.push(Action::Share);
        return true;
    }
    // Short, so it opens quickly: three side by side, a few rows, the rest
    // under More.
    let key = Id::new("viewer doc more");
    let (mut open, seen): (bool, u64) = ui.ctx.get(key);
    if ui.ctx.frame > seen + 1 {
        open = false;
    }
    let c = &mut chosen;
    let star = if bars.starred { "Unstar" } else { "Star" };
    let cells = [(Icon::Star, star), (Icon::Pencil, "Rename"), (Icon::Folder, "Move")];
    match MenuActions::new(&cells).show(ui) {
        Some(0) => *c = Some(Action::Menu(MenuAction::Star)),
        Some(1) => *c = Some(Action::Menu(MenuAction::Rename)),
        Some(_) => *c = Some(Action::Menu(MenuAction::Move)),
        None => {}
    }
    menu_divider(ui);
    row(ui, c, "Duplicate", Icon::Copy, Action::Menu(MenuAction::SaveCopy));
    row(ui, c, "Export\u{2026}", Icon::Share, Action::Menu(MenuAction::ExportAs));
    row(ui, c, "Print\u{2026}", Icon::Printer, Action::Menu(MenuAction::Print));
    if ui.add(MenuItem::new("More").icon(Icon::Ellipsis).expands(open)).clicked() {
        open = !open;
    }
    if open {
        if bars.pdf {
            row(ui, c, "Compress\u{2026}", Icon::Archive, Action::Menu(MenuAction::Compress));
            row(ui, c, "Combine With\u{2026}", Icon::Layers, Action::Menu(MenuAction::Combine));
            row(ui, c, "Split\u{2026}", Icon::Scissors, Action::Menu(MenuAction::Split));
            row(ui, c, "Lock\u{2026}", Icon::Lock, Action::Menu(MenuAction::SetPassword));
        }
        if bars.pdf && bars.tabs > 0 {
            let label = format!("Tabs ({})\u{2026}", bars.tabs);
            row(ui, c, &label, Icon::Window, Action::Menu(MenuAction::Tabs));
        }
        if bars.open {
            row(ui, c, "Open Another File\u{2026}", Icon::Document, Action::Open);
        }
    }
    ui.ctx.set(key, (open, ui.ctx.frame));
    if let Some(a) = chosen {
        out.push(a);
        return true;
    }
    false
}

/// The document menu's head: a page, the name, what it is, and Share.
/// True when Share was tapped.
pub(crate) fn doc_header(
    ui: &mut Ui,
    title: &str,
    about: &str,
    thumb: Option<ImageId>,
    thumb_size: Vec2,
) -> bool {
    let w = ui.available_width();
    // Preview's first row starts 82.3 points below the menu's top.
    let r = ui.allocate(vec2(w, 73.3));
    let ink = ui.surface.text_color();
    let sec = ui.surface.secondary_color();
    // Preview's: 29 points wide, as tall as the page is, about the same middle.
    let tall = (29.0 * thumb_size.y / thumb_size.x.max(1.0)).clamp(20.0, 40.0);
    let page = Rect::from_center_size(r.min + vec2(9.3 + 14.5, 7.7 + 18.8), vec2(29.0, tall));
    let mut p = ui.painter();
    p.shadow(page, 2.0, 3.0, Color::black(0.12));
    p.fill(page, 2.0, Color::WHITE);
    if let Some(img) = thumb {
        p.image(page, 2.0, img, rust_glass::rect(0.0, 0.0, 1.0, 1.0), Color::WHITE);
    }
    p.stroke(page, 2.0, 0.5, Color::black(0.14));
    let share = Rect::from_center_size(vec2(r.max.x - 24.6, r.min.y + 27.0), Vec2::splat(34.0));
    let x = r.min.x + 47.5;
    let room = (share.min.x - 8.0 - x).max(24.0);
    let name = ui.layout_text(title, &TextStyle::new(17.0).weight(Weight::Semibold).truncate(room));
    let about = ui.layout_text(about, &TextStyle::new(15.0).truncate(room));
    ui.painter().text(vec2(x, r.min.y + 18.9 - name.size.y * 0.5), &name, ink);
    ui.painter().text(vec2(x, r.min.y + 38.5 - about.size.y * 0.5), &about, sec);
    let id = ui.make_id("doc menu share");
    let res = ui.interact(id, share.expand(5.0), Sense::Click);
    let held = ui.ctx.animate_bool(id, res.held, Tuning::new(0.12, 1.0));
    let fill = ui.surface.fill_color();
    ui.painter().fill(share, Corner::Capsule, fill.fade(1.6 + 0.8 * held));
    ui.painter().icon(share.center() - vec2(0.0, 0.5), 19.0, Icon::Share, ink);
    if let Some(n) = ui.access(id, Role::Button, share) {
        n.label("Share");
    }
    if res.clicked {
        ui.ctx.haptic(Feel::Tap);
    }
    res.clicked
}

/// A row of a menu with an icon: a pick sets `chosen`.
fn row(ui: &mut Ui, chosen: &mut Option<Action>, label: &str, icon: Icon, a: Action) {
    if ui.add(MenuItem::new(label).icon(icon)).clicked() {
        *chosen = Some(a);
    }
}

// ------------------------------------------------------------------ bottom

/// How many of the document's tools the bottom groups hold on this screen,
/// at their own size; the rest go to More ▸ Tools.
pub fn tools_that_fit(m: &Metrics, tools: &[QuickTool], find: bool) -> usize {
    let lead: Vec<(f32, u8)> = tools
        .iter()
        .enumerate()
        .map(|(i, t)| (Symbol::Glyph(t.glyph()).ink(), 70u8.saturating_sub(i as u8 * 5)))
        .collect();
    let mut trail = vec![(Symbol::Glyph(Glyph::InfoMark).ink(), 60), (Symbol::Glyph(Glyph::ShareBox).ink(), 90)];
    if find {
        trail.push((Symbol::Glyph(Glyph::Magnifier).ink(), 80));
    }
    let gone = shell::bottom_layout(m, &lead, &trail).dropped.iter().filter(|d| d.0).count();
    tools.len() - gone
}

/// The bottom groups `shown`: the document's tools, and Info, Share, Find.
/// In Markup they hand their glass to the palette, which grows out of them:
/// their places come back for it.
pub fn bottom(
    ctx: &mut Context,
    m: &Metrics,
    shown: f32,
    bars: &Bars,
    out: &mut Vec<Action>,
) -> [Option<Rect>; 2] {
    let mut items: Vec<Item<Action>> = Vec::with_capacity(6);
    for (i, t) in bars.tools.iter().enumerate() {
        let mut item =
            Item::new(Action::Tool(*t), t.label(), Symbol::Glyph(t.glyph()), Placement::BottomLeading)
                .priority(70u8.saturating_sub(i as u8 * 5))
                .active(bars.active == Some(*t));
        // In Markup the tint is the top bar's: the bar hands its place over.
        if *t == QuickTool::Markup {
            item = item.active(bars.markup <= 0.0 && bars.active.is_some_and(|a| quick::MARKUP.contains(&a)));
        }
        items.push(item);
    }
    let trail = Placement::BottomTrailing;
    items.push(Item::new(Action::Info, "Info", Symbol::Glyph(Glyph::InfoMark), trail).priority(60));
    items.push(Item::new(Action::Share, "Share", Symbol::Glyph(Glyph::ShareBox), trail).priority(90));
    if bars.find {
        items.push(Item::new(Action::Find, "Find", Symbol::Glyph(Glyph::Magnifier), trail).priority(80));
    }
    let b = shell::bottom_bar(ctx, m, shown, &items, bars.cover, bars.markup, &mut |_, _| false);
    if let Some(a) = b.hit {
        out.push(a);
    }
    [b.lead, b.trail]
}

// ------------------------------------------------------------------ scrubbers

/// The ink the library gives glass over `rect`, from the backdrop.
fn adaptive_ink(ui: &mut Ui, rect: Rect) -> Option<Color> {
    let id = Id::new(("viewer ink", (rect.min.x as i32, rect.min.y as i32)));
    let mut g = Glass::new(rect, Corner::Capsule, ui.ctx.theme.regular);
    Some(ui.ctx.prepare_glass(id, &mut g, true).surface().text_color())
}

/// The page scrubber at the right edge (continuous): a slim grip of glass,
/// flush with the screen, that rides the document's length while the pages
/// move, and grows into a pill with the page number while it is dragged.
/// `track` is where it may go; `alpha` its fade.
pub fn scrubber(
    ctx: &mut Context,
    track: Rect,
    alpha: f32,
    page: usize,
    count: usize,
    progress: f32,
    out: &mut Vec<Action>,
) {
    if alpha <= 0.004 {
        return;
    }
    let id = Id::new("viewer scrubber");
    let held: Option<f32> = ctx.try_get::<Option<f32>>(id.with("drag")).flatten();
    let layer = ctx.layer(id, Order::Bar);
    let mut ui = Ui::new(ctx, layer, id, track);
    let grow = ui.ctx.animate_bool(id.with("grow"), held.is_some(), Tuning::new(0.22, 0.9));
    let label = format!("{}", page + 1);
    let full = if page + 1 >= 100 { 54.0 } else { 44.0 };
    let w = 10.0 + (full - 10.0) * grow;
    let h = 34.0;
    let y = track.min.y + held.unwrap_or(progress).clamp(0.0, 1.0) * (track.height() - h);
    // Its right half is off the screen: only the left end is round.
    let pill = Rect::from_min_size(vec2(track.max.x - w, y), vec2(w + h, h));
    let hit = Rect::from_min_size(vec2(track.max.x - full - 12.0, y - 8.0), vec2(full + 12.0, h + 16.0));
    let r = ui.interact(id, hit, Sense::Drag);
    ui.ctx.claim_touch(id);
    let mut g = Glass::new(pill, Corner::Capsule, ui.ctx.theme.regular).presence(alpha);
    let a = ui.ctx.prepare_glass(id, &mut g, true);
    ui.painter().glass(&g);
    if grow > 0.01 {
        let l = ui.layout_text(&label, &TextStyle::new(15.0).weight(Weight::Semibold));
        let tx = track.max.x - w + (w - l.size.x) * 0.5 - 1.0;
        ui.painter().text(
            vec2(tx, y + (h - l.size.y) * 0.5),
            &l,
            a.surface().text_color().fade(alpha * grow),
        );
    }
    if let Some(n) = ui.access(id, Role::Slider, pill) {
        n.label(format!("Page {} of {}", page + 1, count));
    }
    // Drag: the pill follows the finger, the document follows the pill.
    let room = (track.height() - h).max(1.0);
    let key = id.with("drag");
    if r.held {
        let mut f = ui.ctx.get::<Option<f32>>(key).unwrap_or(progress);
        if r.delta.y != 0.0 {
            f = (f + r.delta.y / room).clamp(0.0, 1.0);
            out.push(Action::Scrub(f));
        }
        ui.ctx.set(key, Some(f));
    } else {
        ui.ctx.set::<Option<f32>>(key, None);
    }
    // The claimed press never "clicks": a release where the finger went
    // down is the tap.
    if tapped(&ui, &r) {
        out.push(Action::GoTo);
    }
}

/// A release near where the press went down (a claimed press never reports
/// `clicked`).
fn tapped(ui: &Ui, r: &Response) -> bool {
    (r.released && (r.pointer.unwrap_or(Vec2::ZERO) - ui.ctx.input.press_origin).length() < 8.0)
        || (r.clicked && !r.released)
}

/// The scrubber of single page mode: a pill on a hairline along the bottom,
/// one stop per page.
pub fn page_scrubber(
    ctx: &mut Context,
    track: Rect,
    alpha: f32,
    page: usize,
    count: usize,
    out: &mut Vec<Action>,
) {
    if alpha <= 0.004 || count < 2 {
        return;
    }
    let id = Id::new("viewer page scrubber");
    let layer = ctx.layer(id, Order::Bar);
    let mut ui = Ui::new(ctx, layer, id, track);
    let ink = adaptive_ink(&mut ui, track).unwrap_or(Color::BLACK);
    let line = Rect::from_center_size(track.center(), vec2(track.width(), 2.0));
    ui.painter().fill(line, Corner::Capsule, ink.fade(0.22 * alpha));
    let (w, h) = (56.0, 34.0);
    let key = id.with("at");
    let r = ui.interact(id, track.expand(10.0), Sense::Drag);
    ui.ctx.claim_touch(id);
    let mut at: f32 = ui.ctx.try_get(key).unwrap_or(page as f32);
    if r.pressed {
        ui.ctx.haptic(Feel::Press);
        at = page as f32;
    }
    let room = (track.width() - w).max(1.0);
    if r.held {
        at = (at + r.delta.x / room * (count - 1) as f32).clamp(0.0, (count - 1) as f32);
        let p = at.round() as usize;
        if p != page {
            ui.ctx.haptic(Feel::Tick);
            out.push(Action::ScrubPage(p));
        }
        ui.ctx.set(key, at);
    } else {
        at = page as f32;
        ui.ctx.set(key, at);
    }
    let lift = ui.ctx.animate_bool(
        id.with("lift"),
        r.held,
        ui.ctx.tuning(rust_glass::motion::glass::pop(&ui.ctx.motion())),
    );
    let x = track.min.x + at / (count - 1) as f32 * room;
    let pill = Rect::from_min_size(vec2(x, track.center().y - h * 0.5), vec2(w, h))
        .scale_from_center(1.0 + 0.12 * lift, 1.0 + 0.12 * lift);
    let mut g = Glass::new(pill, Corner::Capsule, ui.ctx.theme.regular).presence(alpha);
    let a = ui.ctx.prepare_glass(id, &mut g, true);
    ui.painter().glass(&g);
    let shown = if r.held { at.round() as usize } else { page };
    let l = ui.layout_text(&format!("{}", shown + 1), &TextStyle::new(14.0).weight(Weight::Semibold));
    ui.painter().text(pill.center() - l.size * 0.5, &l, a.surface().text_color().fade(alpha));
    // The claimed press never "clicks": a release where the finger went
    // down is the tap.
    if tapped(&ui, &r) {
        out.push(Action::GoTo);
    }
    if let Some(n) = ui.access(id, Role::Slider, pill) {
        n.label(format!("Page {} of {}", page + 1, count));
    }
}
