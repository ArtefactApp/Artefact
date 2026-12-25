//! The glass over the pages: the top bar (Back, the title pill with the page
//! and Find, Undo, Share, More), the page scrubbers and the file-name chip.
//! Each returns what was asked for as an [`Action`]; the screen does it.
//!
//! The bars slide away and back as one finished picture
//! (`ctx.cached_layer`), so their glass is not blurred again on every frame
//! of the slide.

use rust_glass::accessibility::Role;
use rust_glass::context::Cursor;
use rust_glass::geometry::smoothstep;
use rust_glass::prelude::*;
use rust_glass::widgets::button::tinted;
use rust_glass::widgets::popup::popup_progress;
use rust_glass::widgets::press::PressEffect;

use super::icons::{self, Glyph};
use super::quick::QuickTool;

/// A round button of the bars.
pub const BUTTON: f32 = 42.0;
/// The title pill.
pub const PILL: f32 = 50.0;
/// The top bar's row, below the status bar.
pub const TOP_H: f32 = 64.0;
/// Space between the bars and the screen's sides.
pub const SIDE: f32 = 12.0;

/// What a bar asks the screen for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Back,
    /// The title pill: the document's info.
    Info,
    Find,
    Share,
    /// Open another file (Settings puts it in Share's place).
    Open,
    /// The tabs button: the sheet of open PDFs.
    Tabs,
    Undo,
    Redo,
    Menu(MenuAction),
    /// A tool of the dock or of More tools.
    Tool(QuickTool),
    /// More tools ▸ Customize toolbar.
    Customize,
    /// The page indicator was tapped: Go to page.
    GoTo,
    /// The scrubber was dragged to this fraction of the document.
    Scrub(f32),
    /// The sideways scrubber was dragged onto this page.
    ScrubPage(usize),
}

/// The rows of the More menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAction {
    Star,
    Bookmark,
    ReadAloud,
    EditPdf,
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
    SetPassword,
    SaveCopy,
    Undo,
    Redo,
}

/// Runs `f` with the bars' button size.
pub fn sized<R>(ui: &mut Ui, f: impl FnOnce(&mut Ui) -> R) -> R {
    let saved = ui.ctx.theme.control_height;
    ui.ctx.theme.control_height = BUTTON;
    let out = f(ui);
    ui.ctx.theme.control_height = saved;
    out
}

// ------------------------------------------------------------------ buttons

/// A round glass button with one of the viewer's glyphs, like
/// `Button::icon_only`: the same glass, press, haptic and focus ring.
pub fn glyph_button(
    ui: &mut Ui,
    rect: Rect,
    id: Id,
    glyph: Glyph,
    label: &str,
    tint: Option<Color>,
) -> Response {
    let r = ui.interact(id, rect, Sense::Click);
    let gel = PressEffect::update(ui.ctx, &r, 1.0);
    if r.clicked {
        ui.ctx.haptic(Feel::Tap);
    }
    if let Some(n) = ui.access(id, Role::Button, rect) {
        n.label(label);
    }
    ui.ctx.focusable(id);
    if r.hovered {
        ui.ctx.cursor = Cursor::Pointer;
    }
    let mut m = ui.ctx.theme.regular;
    if let Some(c) = tint {
        m = tinted(m, c);
    }
    let mut g = Glass::new(gel.rect, Corner::Capsule, m);
    let a = ui.ctx.prepare_glass(id, &mut g, true);
    gel.apply(&mut g);
    ui.painter().glass(&g);
    let ink = if tint.is_some() { Color::WHITE } else { a.surface().text_color() };
    icons::draw(ui, gel.rect.center(), 20.0 * gel.scale, glyph, ink, 0.0);
    ui.focus_ring(id, gel.rect, Corner::Capsule);
    r
}

/// A round morph-menu button showing one of the viewer's glyphs: the
/// library's `MenuButton` (its drip morph, its rows), with the glyph drawn
/// over it, fading as the menu forms and turning by `turn` radians while it
/// is out.
pub fn glyph_menu(
    ui: &mut Ui,
    glyph: Glyph,
    tint: Option<Color>,
    width: f32,
    turn: f32,
    f: impl FnOnce(&mut Ui),
) -> Response {
    let mut b = MenuButton::new("").menu_width(width);
    if let Some(c) = tint {
        b = b.tinted(c);
    }
    let r = b.show(ui, f);
    let t = popup_progress(ui.ctx, r.id);
    let gone = if tint.is_some() { 0.4 } else { 0.22 };
    let fade = 1.0 - smoothstep(0.0, gone, t);
    if fade > 0.001 {
        let ink = if tint.is_some() { Color::WHITE } else { ui.ctx.theme.text_color() };
        // The glass under it reads what is behind; take its ink.
        let ink = if tint.is_none() { adaptive_ink(ui, r.rect).unwrap_or(ink) } else { ink };
        icons::draw(ui, r.rect.center(), 21.0, glyph, ink.fade(fade), turn * t.clamp(0.0, 1.0));
    }
    if let Some(n) = ui.access(r.id, Role::Button, r.rect) {
        n.label(glyph.name());
    }
    r
}

/// The ink the library gives glass over `rect`, from the backdrop.
fn adaptive_ink(ui: &mut Ui, rect: Rect) -> Option<Color> {
    let id = Id::new(("viewer ink", (rect.min.x as i32, rect.min.y as i32)));
    let mut g = Glass::new(rect, Corner::Capsule, ui.ctx.theme.regular);
    Some(ui.ctx.prepare_glass(id, &mut g, true).surface().text_color())
}

// ------------------------------------------------------------------ text swap

/// A line of text that changes now and then (the page): the old one slides
/// up and is gone within a tenth of a second, the new one comes in from
/// below. Nothing is ever left half faded.
#[derive(Default)]
pub struct Swap {
    now: String,
    old: String,
    at: f64,
}

const SWAP: f64 = 0.2;

impl Swap {
    /// Sets the text; a change starts the swap.
    pub fn set(&mut self, ctx: &Context, text: &str) {
        if self.now != text {
            if ctx.time - self.at > SWAP * 0.5 {
                self.old = std::mem::take(&mut self.now);
            }
            self.now.clear();
            self.now.push_str(text);
            self.at = if self.old.is_empty() { f64::NEG_INFINITY } else { ctx.time };
        }
    }

    /// Draws it with its top left at `at`.
    pub fn draw(&self, ui: &mut Ui, at: Vec2, style: &TextStyle, color: Color) {
        let t = ((ui.ctx.time - self.at) / SWAP).clamp(0.0, 1.0) as f32;
        if t < 1.0 {
            ui.ctx.request_repaint();
        }
        let new = ui.layout_text(&self.now, style);
        if t < 0.5 {
            let old = ui.layout_text(&self.old, style);
            let a = 1.0 - t * 2.0;
            ui.painter().text(at - vec2(0.0, 5.0 * t), &old, color.fade(a * a));
        }
        let a = smoothstep(0.25, 1.0, t);
        ui.painter().text(at + vec2(0.0, 5.0 * (1.0 - a)), &new, color.fade(a));
    }
}

// ------------------------------------------------------------------ top bar

/// What the top bar shows.
pub struct Top<'a> {
    pub title: &'a str,
    /// "Page 3 of 12".
    pub subtitle: &'a str,
    /// Find in the pill (not in Reading Mode).
    pub find: bool,
    /// Undo is possible: the Undo button, with its menu of undo and redo.
    pub undo: Option<&'a str>,
    pub redo: Option<&'a str>,
    pub pdf: bool,
    /// Open PDF tabs.
    pub tabs: usize,
    /// The Share button is Open (Settings); holding it shares.
    pub open_button: bool,
    pub slides: bool,
    pub starred: bool,
    pub bookmarked: bool,
    pub night: bool,
    /// Share's place holds Open; holding it shares.
    pub open: bool,
    /// The document has files attached; More offers them.
    pub attachments: bool,
    /// Copying is allowed; More offers Export highlights.
    pub highlights: bool,
    /// Fading the pill, Undo, Share and More while Find takes the bar.
    pub content: f32,
}

/// Draws the top bar `shown` (0 away, 1 in place) under `area.min.y`.
pub fn top(ctx: &mut Context, area: Rect, shown: f32, bar: &Top, swap: &mut Swap, out: &mut Vec<Action>) {
    if shown <= 0.002 {
        return;
    }
    let row = Rect::from_min_size(area.min, vec2(area.width(), TOP_H));
    // Up and away, as far as the bar and what is above it.
    let away = (1.0 - shown).max(0.0);
    let over = (shown - 1.0).max(0.0) * 10.0;
    let offset = vec2(0.0, -(away * (TOP_H + area.min.y - ctx.screen.min.y) * 0.8) + over);
    ctx.cached_layer("viewer top bar", offset, shown.clamp(0.0, 1.0), |ctx| {
        let id = Id::new("viewer top bar");
        let layer = ctx.layer(id, Order::Bar);
        let mut ui = Ui::new(ctx, layer, id, row);
        sized(&mut ui, |ui| top_row(ui, row, bar, swap, out));
    });
}

fn top_row(ui: &mut Ui, row: Rect, bar: &Top, swap: &mut Swap, out: &mut Vec<Action>) {
    let cy = row.center().y;
    let b = Vec2::splat(BUTTON);
    let back = Rect::from_center_size(vec2(row.min.x + SIDE + BUTTON * 0.5, cy), b);
    let mut right = row.max.x - SIDE;
    let more = Rect::from_center_size(vec2(right - BUTTON * 0.5, cy), b);
    right = more.min.x - 8.0;
    let share = Rect::from_center_size(vec2(right - BUTTON * 0.5, cy), b);
    right = share.min.x - 8.0;
    let tabs = (bar.tabs >= 2 && bar.pdf).then(|| {
        let r = Rect::from_center_size(vec2(right - BUTTON * 0.5, cy), b);
        right = r.min.x - 8.0;
        r
    });
    let undo = bar.undo.map(|_| {
        let r = Rect::from_center_size(vec2(right - BUTTON * 0.5, cy), b);
        right = r.min.x - 8.0;
        r
    });
    let pill = Rect { min: vec2(back.max.x + 8.0, cy - PILL * 0.5), max: vec2(right, cy + PILL * 0.5) };

    ui.in_rect("back", back, |ui| {
        if ui.add(Button::icon_only(Icon::ChevronLeft).back_beat()).clicked() {
            out.push(Action::Back);
            ui.ctx.request_repaint();
            ui.ctx.request_relayout();
        }
    });
    let c = bar.content;
    ui.opacity = c;
    if c > 0.01 {
        title_pill(ui, pill, bar, swap, out);
        if let Some(r) = undo {
            ui.in_rect("undo", r, |ui| {
                let mut chosen = None;
                let m = glyph_menu(ui, Glyph::Undo, None, 240.0, 0.0, |ui| {
                    let undo = format!("Undo {}", bar.undo.unwrap_or_default());
                    if ui.add(MenuItem::new(undo.trim())).clicked() {
                        chosen = Some(Action::Undo);
                    }
                    if let Some(r) = bar.redo {
                        let redo = format!("Redo {r}");
                        if ui.add(MenuItem::new(redo.trim())).clicked() {
                            chosen = Some(Action::Redo);
                        }
                    }
                });
                if let Some(a) = chosen {
                    ui.ctx.set_popup(m.id, false);
                    out.push(a);
                }
            });
        }
        if let Some(r) = tabs {
            ui.in_rect("tabs", r, |ui| {
                let label = bar.tabs.to_string();
                if ui.add(Button::new(&label).width(BUTTON)).clicked() {
                    out.push(Action::Tabs);
                }
            });
        }
        if bar.open {
            let id = ui.make_id("open another");
            let r = glyph_button(ui, share, id, Glyph::Folder, "Open another file", None);
            if ui.ctx.claim_after_long_press(&r) {
                ui.ctx.haptic(Feel::Bloom);
                out.push(Action::Share);
            } else if r.clicked {
                out.push(Action::Open);
            }
        } else {
            ui.in_rect("share", share, |ui| {
                if ui.add(Button::icon_only(Icon::Share)).clicked() {
                    out.push(Action::Share);
                }
            });
        }
        ui.in_rect("more", more, |ui| more_menu(ui, bar, out));
    }
    ui.opacity = 1.0;
}

/// The title, the page under it, and Find, on a capsule of glass. A tap on
/// it opens the document's info.
fn title_pill(ui: &mut Ui, rect: Rect, bar: &Top, swap: &mut Swap, out: &mut Vec<Action>) {
    let id = ui.make_id("title pill");
    let r = ui.interact(id, rect, Sense::Click);
    let gel = PressEffect::update(ui.ctx, &r, 0.5);
    let mut g = Glass::new(gel.rect, Corner::Capsule, ui.ctx.theme.regular);
    let a = ui.ctx.prepare_glass(id, &mut g, true);
    gel.apply(&mut g);
    ui.painter().glass(&g);
    let s = a.surface();
    let ink = s.text_color();
    let find_w = if bar.find { 40.0 } else { 0.0 };
    let room = (rect.width() - 18.0 - 8.0 - find_w).max(24.0);
    let title = ui.layout_text(bar.title, &TextStyle::new(16.0).weight(Weight::Bold).truncate(room));
    let sub_style = TextStyle::new(12.0);
    let sub_h = ui.layout_text("Page", &sub_style).size.y;
    let total = title.size.y + sub_h - 1.0;
    let x = rect.min.x + 18.0;
    let y = rect.center().y - total * 0.5;
    ui.painter().text(vec2(x, y), &title, ink);
    swap.set(ui.ctx, bar.subtitle);
    swap.draw(ui, vec2(x, y + title.size.y - 1.0), &sub_style, ink.fade(0.72));
    if r.clicked && bar.content > 0.5 {
        out.push(Action::Info);
    }
    if let Some(n) = ui.access(id, Role::Button, rect) {
        n.label(format!("{}, {}", bar.title, bar.subtitle));
    }
    if bar.find {
        let f = Rect::from_center_size(vec2(rect.max.x - 8.0 - 18.0, rect.center().y), vec2(36.0, 36.0));
        let fid = id.with("find");
        let fr = ui.interact(fid, f, Sense::Click);
        let press = ui.ctx.animate_bool(fid, fr.held, Tuning::new(0.18, 1.0));
        if fr.clicked && bar.content > 0.5 {
            ui.ctx.haptic(Feel::Tap);
            out.push(Action::Find);
        }
        if let Some(n) = ui.access(fid, Role::Button, f) {
            n.label("Find in document");
        }
        icons::draw(ui, f.center(), 19.0 * (1.0 - 0.12 * press), Glyph::Search, ink, 0.0);
    }
}

/// Where the More menu's id is kept, so a sheet's back arrow can open it again.
pub const MORE_ID: &str = "viewer more id";

/// The More menu, out of its button.
fn more_menu(ui: &mut Ui, bar: &Top, out: &mut Vec<Action>) {
    let mut chosen = None;
    let m = MenuButton::new("").icon(Icon::Ellipsis).menu_width(270.0).show(ui, |ui| {
        let mut row = |ui: &mut Ui, label: &str, icon: Option<Icon>, a: MenuAction| {
            let mut item = MenuItem::new(label);
            if let Some(i) = icon {
                item = item.icon(i);
            }
            if ui.add(item).clicked() {
                chosen = Some(a);
            }
        };
        row(ui, if bar.starred { "Remove star" } else { "Add a star" }, Some(Icon::Star), MenuAction::Star);
        row(
            ui,
            if bar.bookmarked { "Remove bookmark" } else { "Add bookmark" },
            Some(Icon::Flash),
            MenuAction::Bookmark,
        );
        row(ui, "Read aloud", Some(Icon::Volume), MenuAction::ReadAloud);
        if bar.slides {
            row(ui, "Present", Some(Icon::Play), MenuAction::Present);
            row(ui, "Slide notes", Some(Icon::Info), MenuAction::SlideNotes);
        } else if bar.pdf {
            row(ui, "Edit PDF", Some(Icon::Pencil), MenuAction::EditPdf);
        }
        row(ui, "Print", Some(Icon::Download), MenuAction::Print);
        row(ui, "View settings", Some(Icon::Gear), MenuAction::ViewSettings);
        row(
            ui,
            if bar.night { "Night mode on" } else { "Night mode off" },
            Some(Icon::Moon),
            MenuAction::Night,
        );
        if bar.pdf && bar.tabs > 0 {
            let label = format!("PDF tabs ({})", bar.tabs);
            row(ui, &label, Some(Icon::Copy), MenuAction::Tabs);
        }
        row(ui, "Pages", Some(Icon::Grid), MenuAction::Pages);
        row(ui, "Bookmarks & Table of Contents", Some(Icon::Layers), MenuAction::Bookmarks);
        if bar.attachments {
            row(ui, "Attachments", Some(Icon::Link), MenuAction::Attachments);
        }
        if bar.highlights {
            row(ui, "Export highlights", Some(Icon::Download), MenuAction::ExportHighlights);
        }
        if bar.pdf {
            row(ui, "Comment List", Some(Icon::Mail), MenuAction::Comments);
            row(ui, "Signatures", Some(Icon::Check), MenuAction::Signatures);
            row(ui, "Export as...", Some(Icon::Share), MenuAction::ExportAs);
            row(ui, "Compress PDF", Some(Icon::Drop), MenuAction::Compress);
            row(ui, "Combine files", Some(Icon::Copy), MenuAction::Combine);
            row(ui, "Set password", Some(Icon::Eye), MenuAction::SetPassword);
            row(ui, "Save a copy", Some(Icon::Folder), MenuAction::SaveCopy);
        }
        if let Some(u) = bar.undo {
            let label = format!("Undo {u}");
            row(ui, label.trim(), None, MenuAction::Undo);
        }
        if let Some(r) = bar.redo {
            let label = format!("Redo {r}");
            row(ui, label.trim(), None, MenuAction::Redo);
        }
    });
    ui.ctx.set(Id::new(MORE_ID), m.id);
    if let Some(a) = chosen {
        ui.ctx.set_popup(m.id, false);
        out.push(Action::Menu(a));
    }
}

// ------------------------------------------------------------------ scrubbers

/// The page scrubber at the right edge (continuous): a pill with the page
/// number, flush with the screen, that rides the document's length.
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
    let label = format!("{}", page + 1);
    let w = if page + 1 >= 100 { 54.0 } else { 44.0 };
    let h = 34.0;
    let y = track.min.y + held.unwrap_or(progress).clamp(0.0, 1.0) * (track.height() - h);
    // Its right half is off the screen: only the left end is round.
    let pill = Rect::from_min_size(vec2(track.max.x - w, y), vec2(w + h, h));
    let hit = Rect::from_min_size(vec2(track.max.x - w - 12.0, y - 8.0), vec2(w + 12.0, h + 16.0));
    let r = ui.interact(id, hit, Sense::Drag);
    ui.ctx.claim_touch(id);
    let mut g = Glass::new(pill, Corner::Capsule, ui.ctx.theme.regular).presence(alpha);
    let a = ui.ctx.prepare_glass(id, &mut g, true);
    ui.painter().glass(&g);
    let l = ui.layout_text(&label, &TextStyle::new(15.0).weight(Weight::Semibold));
    let tx = track.max.x - w + (w - l.size.x) * 0.5 - 1.0;
    ui.painter().text(vec2(tx, y + (h - l.size.y) * 0.5), &l, a.surface().text_color().fade(alpha));
    if let Some(n) = ui.access(id, Role::Button, pill) {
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
    (r.released && (r.pointer.unwrap_or(Vec2::ZERO) - ui.ctx.input.press_origin).length() < 8.0) || (r.clicked && !r.released)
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

// ------------------------------------------------------------------ chip

/// The file's name on a small glass chip under the top bar, for a moment
/// after the document opens.
pub fn file_chip(ctx: &mut Context, at: Vec2, alpha: f32, name: &str, kind: &str) {
    if alpha <= 0.004 {
        return;
    }
    let id = Id::new("viewer file chip");
    let layer = ctx.layer(id, Order::Bar);
    let mut ui = Ui::new(ctx, layer, id, Rect::from_center_size(at, vec2(400.0, 40.0)));
    let name_l = ui.layout_text(name, &TextStyle::new(13.0).weight(Weight::Medium).truncate(260.0));
    let kind_l = ui.layout_text(kind, &TextStyle::new(11.0).weight(Weight::Semibold));
    let w = name_l.size.x + 6.0 + kind_l.size.x + 24.0;
    let r = Rect::from_center_size(at + vec2(0.0, 16.0), vec2(w, 32.0));
    let lift = 1.0 - alpha;
    let r = r.translate(vec2(0.0, -6.0 * lift));
    let mut g = Glass::new(r, Corner::Capsule, ui.ctx.theme.regular).presence(alpha);
    let a = ui.ctx.prepare_glass(id, &mut g, true);
    ui.painter().glass(&g);
    let ink = a.surface().text_color().fade(alpha);
    let y = r.center().y;
    ui.painter().text(vec2(r.min.x + 12.0, y - name_l.size.y * 0.5), &name_l, ink);
    ui.painter().text(
        vec2(r.min.x + 12.0 + name_l.size.x + 6.0, y - kind_l.size.y * 0.5),
        &kind_l,
        ink.fade(0.7),
    );
}
