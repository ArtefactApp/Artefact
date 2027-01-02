//! The home desk and the create dock.
//!
//! Top to bottom: the Artefact mark and the menu button, the big title of the
//! shelf, the filter chips, and a two column desk of cards that can be dragged
//! into a new order. The create dock floats over the foot of it.

mod art;
pub(crate) mod cards;
pub mod create_menu;
mod dock;
pub(crate) mod links;
pub(crate) mod model;
mod pages;
mod resize;

use crate::i18n::tr;
use crate::kit::menu::{MenuActions, menu_divider};
use rust_glass::animation::Spring2d;
use rust_glass::context::PinchPhase;
use rust_glass::input::Key;
use rust_glass::motion::{self, fluid, tween};
use rust_glass::prelude::*;
use rust_glass::widgets::popup::popup_progress;
use rust_glass::widgets::press::{LONG_PRESS, flat_press};
use rust_glass::widgets::scroll::{scroll_offset, set_scroll_offset};

use crate::kit::fonts::Face;
use crate::kit::mascot::Mood;
use crate::kit::glyphs::{self, Glyph};
use crate::kit::text::{backdrop_dark, hero_text, shaded_text};
use crate::mock::{Category, Data, ThemeChoice};
use crate::screens::files::Tab;
use crate::shell::{Nav, Route};
use cards::Action;
use model::Card;

/// Space at both sides of the desk.
pub(crate) const MARGIN: f32 = 16.0;
/// Space between cards, across and down.
pub(crate) const GAP: f32 = 12.0;
/// The narrowest a card column is allowed to get, and the widest the desk's
/// content grows: a phone gets two columns, a tablet and a desktop window as
/// many as fit, so a card is about as wide everywhere.
const MIN_COLUMN: f32 = 190.0;
pub(crate) const CONTENT_MAX: f32 = 1240.0;

/// How many card columns fit in `width`: two at the least.
pub(crate) fn columns(width: f32) -> usize {
    (((width + GAP) / (MIN_COLUMN + GAP)).floor() as usize).clamp(2, 8)
}

/// How wide each of `n` columns is in `width`.
pub(crate) fn column_width(width: f32, n: usize) -> f32 {
    ((width - GAP * (n as f32 - 1.0)) / n as f32).floor()
}
/// How far from the top or bottom edge of the screen a carried card starts
/// to scroll the desk, in points, and how fast it goes at the edge, per second.
const EDGE_ZONE: f32 = 120.0;
const EDGE_SPEED: f32 = 1100.0;
/// Room under the last card for the dock.
const DOCK_CLEARANCE: f32 = 120.0;

/// A press on a card that may turn into a drag.
struct Press {
    key: String,
    since: f64,
    origin: Vec2,
    /// Held still for the long press time.
    long: bool,
}

/// A card being carried to a new place.
struct Drag {
    key: String,
    /// Where the card was grabbed, from its top left corner.
    grab: Vec2,
    /// The keys in the order the desk shows them now.
    order: Vec<String>,
    /// The card the carried one last swapped with, so a pair of different
    /// heights does not flip back and forth.
    last_over: Option<String>,
    /// How fast the desk scrolls under the carried card, in points per second.
    speed: f32,
}

pub struct State {
    /// The phone folder whose documents the desk shows.
    phone: Option<String>,
    /// The shelf shown.
    pub filter: Category,
    /// The id of the region the desk's scroll area is in, to reach its scroll
    /// position from inside its content.
    desk_region: Option<Id>,
    /// Where the desk is to scroll to before it is next drawn (the scroll
    /// area reads its position as it starts).
    scroll_to: Option<Vec2>,
    /// The filter the title shows, and when the one before it started to leave.
    title_from: Option<(Category, f64)>,
    /// The cards rise in from here.
    intro_start: f64,
    press: Option<Press>,
    drag: Option<Drag>,
    resize: resize::State,
    dock: dock::State,
    pages: pages::Pages,
    /// The tab the Files screen should open on, asked for by a card.
    files_tab: Option<Tab>,
    /// The popup of the ⋯ menu, to hold the desk still while it opens.
    header_menu: Option<Id>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            phone: None,
            filter: Category::All,
            desk_region: None,
            scroll_to: None,
            title_from: None,
            intro_start: f64::NEG_INFINITY,
            press: None,
            drag: None,
            resize: resize::State::default(),
            dock: dock::State::default(),
            pages: pages::Pages::default(),
            files_tab: None,
            header_menu: None,
        }
    }
}

impl State {
    /// Whether the create items are out (for captures).
    pub fn dock_open(&self) -> bool {
        self.dock.is_open()
    }

    /// Where the card that shows its resize frame is (for captures).
    pub fn framed_rect(&self) -> Option<Rect> {
        self.resize.framed_rect()
    }

    /// What the desk asked of the Files screen since the last call: the tab
    /// to open on, and whether to focus its search (the dock's search button).
    pub fn take_files_requests(&mut self) -> (Option<Tab>, bool) {
        (self.files_tab.take(), self.dock.take_search())
    }

    /// Starts the rise in of the cards at `time` (for captures).
    pub fn intro_start_now(&mut self, time: f64) {
        self.intro_start = time;
    }
}

/// The Today page of the desk.
/// Plays, pauses or resumes a voice note's card in place (also for captures).
pub fn play_voice(id: crate::mock::VoiceId) {
    cards::toggle_inline(id);
}

/// The note whose lock waits for the owner to be known.
fn unlocking() -> Id {
    Id::new("desk note to unlock")
}

/// Takes the lock off once the fingerprint or PIN passed. Called every frame.
pub fn ask_unlock(ctx: &mut Context, data: &mut Data) {
    let Some(id) = ctx.get::<Option<crate::mock::NoteId>>(unlocking()) else { return };
    if let Some(passed) = crate::host::take_auth() {
        ctx.set(unlocking(), None::<crate::mock::NoteId>);
        if passed && let Some(note) = data.note_mut(id) {
            note.locked = false;
        }
        ctx.request_repaint();
    }
}

pub fn show_today(state: &mut State, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data) {
    pages::today(state, ctx, area, nav, data);
}

/// The Thought of the day page of the desk.
pub fn show_thoughts(state: &mut State, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data) {
    pages::thoughts(state, ctx, area, nav, data);
}

pub fn show(state: &mut State, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data) {
    if state.intro_start == f64::NEG_INFINITY {
        state.intro_start = ctx.time;
    }
    // A shelf another page asked for.
    if let Some(c) = data.desk_shelf.take()
        && !data.hidden_categories.contains(&c)
        && c != state.filter
    {
        state.title_from = Some((state.filter, ctx.time));
        state.filter = c;
        state.intro_start = ctx.time;
    }
    // A shelf that was hidden while shown: back to All.
    if state.filter != Category::All && data.hidden_categories.contains(&state.filter) {
        state.filter = Category::All;
    }
    // The page is the whole screen, so cards scroll under the bars; the
    // content keeps clear of them with the insets.
    let page = Rect { min: vec2(area.min.x, ctx.screen.min.y), max: vec2(area.max.x, ctx.screen.max.y) };
    let top = area.min.y - ctx.screen.min.y;
    let bottom = ctx.screen.max.y - area.max.y;
    // While the dock's items move, the desk under them is drawn once and held
    // as a picture (a hair under opaque asks for it), so they cost little.
    // The ⋯ menu needs no picture: its glass captures the still desk once and
    // keeps it, and holding the desk drew all of it again as the menu opened
    // and once more as it closed.
    let held = if state.dock.holds_still() { 0.998 } else { 1.0 };
    // Read before the desk, which lets go of both as the finger lifts.
    let holding =
        state.drag.is_some() || state.resize.busy() || state.press.as_ref().is_some_and(|p| p.long);
    ctx.cached_layer("home page", Vec2::ZERO, held, |ctx| {
        region(ctx, "home", page, |ui| {
            state.desk_region = Some(ui.id);
            if let Some(to) = state.scroll_to.take() {
                set_scroll_offset(ui, "desk", to);
            }
            // No bars; the cards dissolve under the status bar and the dock.
            let scroll = ScrollArea::new()
                .id("desk")
                .insets(0.0, DOCK_CLEARANCE + bottom)
                .content_width(CONTENT_MAX)
                .hide_bars();
            scroll.fade(top + 16.0, bottom + 72.0).show(ui, |ui| {
                ui.spacing = 0.0;
                ui.space(top + 8.0);
                let mut title_box = None;
                ui.padded(vec2(MARGIN, 0.0), |ui| {
                    header(state, ui, nav, data);
                    title_box = Some(title_room(ui, data));
                });
                chips(state, ui, nav, data);
                // Drawn after the chips, so a chip tapped in this frame shows its
                // title in this frame too.
                if let Some(b) = title_box {
                    title(state, ui, b);
                }
                ui.padded(vec2(MARGIN, 0.0), |ui| {
                    ui.space(10.0);
                    desk(state, ui, nav, data);
                    ui.space(6.0);
                });
            });
        });
    });
    swipe_shelf(state, ctx, area, data, holding);
    voice_rename(ctx, data);
    imported_audio(ctx, data);
    dock::show(&mut state.dock, ctx, Rect { min: area.min, max: area.max }, nav, data);
}

/// A swipe sideways over the cards moves to the next or the previous shelf,
/// as in the Kotlin app. A card being carried, or held for its long press,
/// is not a swipe. `holding` says so as of the start of the frame: the desk
/// forgets both in the frame the finger lifts.
fn swipe_shelf(state: &mut State, ctx: &mut Context, area: Rect, data: &Data, holding: bool) {
    if !ctx.input.released || holding || state.dock.holds_still() {
        return;
    }
    let (Some(end), origin) = (ctx.input.pointer, ctx.input.press_origin) else { return };
    // Under the title and the chips, above the dock.
    if origin.y < area.min.y + 200.0 || origin.y > area.max.y - 100.0 {
        return;
    }
    let d = end - origin;
    if d.x.abs() < 90.0 || d.y.abs() > d.x.abs() * 0.45 {
        return;
    }
    let shown: Vec<Category> = std::iter::once(Category::All).chain(data.desk_categories()).collect();
    let at = shown.iter().position(|c| *c == state.filter).unwrap_or(0);
    // Swiping left shows the next shelf.
    let to = if d.x < 0.0 { at + 1 } else { at.wrapping_sub(1) };
    let Some(c) = shown.get(to).copied() else { return };
    state.title_from = Some((state.filter, ctx.time));
    state.filter = c;
    state.intro_start = ctx.time;
    state.press = None;
    state.resize.unframe();
    ctx.haptic(Feel::Tick);
    state.scroll_to = Some(Vec2::ZERO);
    ctx.request_repaint();
}

// ------------------------------------------------------------ header

fn header(state: &mut State, ui: &mut Ui, nav: &mut Nav, data: &mut Data) {
    let _ = state;
    let w = ui.available_width();
    let h = 50.0;
    let rect = ui.allocate(vec2(w, h));
    let dark = backdrop_dark(ui.ctx);
    let ink = if crate::kit::clean::on(ui.ctx) {
        crate::kit::tone::ink(dark)
    } else if dark {
        Color::gray(0.97)
    } else {
        Color::WHITE
    };
    // The mark, in the ink the wallpaper's text uses.
    let mark = vec2(rect.min.x + 6.0 + 28.0, rect.center().y);
    glyphs::draw(ui, mark, 44.0, Glyph::Mark, ink);
    let button = ui.ctx.theme.control_height;
    let at = Rect::from_min_size(
        vec2(rect.max.x - button - 2.0, rect.center().y - button * 0.5),
        Vec2::splat(button),
    );
    ui.in_rect("header menu", at, |ui| {
        let mut close = false;
        let menu = crate::kit::header::dots_menu(ui, 236.0, |ui| {
            let cells = [
                (Icon::Sun, crate::i18n::tr("common_today")),
                (Icon::Folder, crate::i18n::tr("home_tab_files")),
                (Icon::Sliders, crate::i18n::tr("home_tab_tools")),
            ];
            if let Some(i) = crate::kit::menu::MenuActions::new(&cells).show(ui) {
                nav.push([Route::Today, Route::Files, Route::Tools][i]);
                close = true;
            }
            crate::kit::menu::menu_divider(ui);
            if ui.add(MenuItem::new(crate::i18n::tr("thought_title")).icon(Icon::Star)).clicked() {
                nav.push(Route::Thoughts);
                close = true;
            }
            if ui.add(MenuItem::new(crate::i18n::tr("saved_links")).icon(Icon::Link)).clicked() {
                links::reset(ui.ctx);
                nav.push(Route::SavedLinks);
                close = true;
            }
            if !data.hidden_categories.contains(&Category::Audio)
                && ui.add(MenuItem::new(crate::i18n::tr("voice_import")).icon(Icon::Music)).clicked()
            {
                import_audio(ui.ctx, data);
                close = true;
            }
            let trash_n = data.backend.recently_deleted().len();
            let trash_label = if trash_n > 0 {
                format!("Recently Deleted ({trash_n})")
            } else {
                tr("whatsnew_f_deleted").to_string()
            };
            if ui.add(MenuItem::new(&trash_label).icon(Icon::Trash)).clicked() {
                crate::screens::files::open_trash(ui.ctx);
                close = true;
            }
            if ui.add(MenuItem::new(crate::i18n::tr("home_settings")).icon(Icon::Gear)).clicked() {
                nav.push(Route::Settings);
                close = true;
            }
        });
        if close {
            ui.ctx.set_popup(menu.id, false);
        }
        state.header_menu = Some(menu.id);
    });
}

fn import_audio(ctx: &mut Context, _data: &mut Data) {
    crate::host::pick_files(ctx, "audio", &["audio/*"], false);
}

/// A picked audio file becomes a voice card.
fn imported_audio(ctx: &mut Context, data: &mut Data) {
    let Some(files) = crate::host::take_files("audio") else { return };
    let Some(path) = files.first() else { return };
    let id = crate::mock::VoiceId(data.new_id());
    let to = crate::voice::note_path(id.0);
    if let Some(dir) = to.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if std::fs::copy(path, &to).is_err() {
        ctx.toast(Some(Icon::Warning), "Couldn\u{2019}t use that audio file");
        return;
    }
    // Its length from the file (a WAV's header, or the phone's player).
    let Some(duration_ms) = crate::screens::audio::audio_duration(&to) else {
        let _ = std::fs::remove_file(&to);
        ctx.toast(Some(Icon::Warning), "This audio can\u{2019}t be played here. On a computer, choose a WAV file.");
        return;
    };
    let title = path.file_stem().map_or("Imported audio".to_string(), |s| s.to_string_lossy().into_owned());
    data.voices.push(crate::mock::Voice {
        id,
        title,
        duration_ms,
        updated: crate::mock::Stamp::now(),
        pinned: false,
    });
    ctx.toast(Some(Icon::Check), tr("voice_imported"));
}

// ------------------------------------------------------------ title

/// The face of a shelf's big title, as Kotlin's `deskFace`: each in the
/// voice of what the shelf holds.
fn title_face(c: Category) -> Face {
    match c {
        Category::All => Face::Outfit(500),
        Category::Notes => Face::FrauncesNotes,
        Category::Todo => Face::Doto,
        Category::Pdfs => Face::Serif,
        Category::Word => Face::SerifItalic,
        Category::Sheets => Face::BricolageSheets,
        Category::Slides => Face::FrauncesSlides,
        Category::Images => Face::JakartaItalic(300),
        Category::Audio => Face::BricolageAudio,
        Category::Folders => Face::Outfit(500),
    }
}

/// Where the big title goes, and the one size every shelf's title is set at.
#[derive(Clone, Copy)]
struct TitleBox {
    rect: Rect,
    size: f32,
}

/// The face a shelf's title is set in: the Clean appearance writes them all
/// alike, as Kotlin's `ClearType.Display`.
fn face_of(ui: &mut Ui, c: Category) -> Face {
    if crate::kit::clean::on(ui.ctx) { Face::Outfit(600) } else { title_face(c) }
}

/// Makes room for the big title: one size for every shelf's title, the
/// largest that lets the widest fit, so switching chips moves nothing below.
fn title_room(ui: &mut Ui, data: &Data) -> TitleBox {
    let width = ui.available_width();
    let shown: Vec<Category> = std::iter::once(Category::All).chain(data.desk_categories()).collect();
    let mut size = if crate::kit::clean::on(ui.ctx) { 42.0 } else { 44.0 };
    while size > 24.0 {
        let widest = shown
            .iter()
            .map(|c| {
                let face = face_of(ui, *c);
                ui.layout_text(c.title(), &face.at(size)).size.x
            })
            .fold(0.0, f32::max);
        if widest <= width {
            break;
        }
        size -= 1.0;
    }
    let face = face_of(ui, Category::All);
    let line = ui.layout_text("Ag", &face.at(size)).size.y;
    ui.space(14.0);
    TitleBox { rect: ui.allocate(vec2(width, line + 10.0)), size }
}

/// The big title of the shelf. It changes with the chip at once: the old one
/// slides up as it fades out quickly, the new one rises into its place as it
/// fades in. Both fade as a whole, their shade with them, so nothing of the
/// old one is left behind.
fn title(state: &mut State, ui: &mut Ui, b: TitleBox) {
    let TitleBox { rect, size } = b;
    let box_h = rect.height();
    let at = vec2(rect.min.x + 2.0, rect.min.y);
    let face = face_of(ui, state.filter);
    let current = ui.layout_text(state.filter.title(), &face.at(size));
    let Some((from, t0)) = state.title_from else {
        hero_text(ui, at, &current, 1.0);
        access_title(state, ui, rect);
        return;
    };
    let (m, curve) = (ui.ctx.theme.motion_duration, ui.ctx.theme.motion_curve);
    // Counted from the frame of the tap, which is already shown.
    let t = (ui.ctx.time - t0) as f32 + ui.ctx.dt;
    let p = tween(t, fluid::PUSH, m, &curve);
    // The old one is gone in a tenth of a second; the new one comes in as
    // it leaves, a beat later, so the two are never both clearly there.
    let fade_out = tween(t, fluid::FADE * 0.5, m, &fluid::FADE_CURVE);
    let fade_in = tween(t - 0.05 * m, fluid::QUICK, m, &fluid::FADE_CURVE);
    let face = face_of(ui, from);
    let old = ui.layout_text(from.title(), &face.at(size));
    let opacity = ui.opacity;
    if fade_out < 1.0 {
        ui.opacity = opacity * (1.0 - fade_out);
        hero_text(ui, at + vec2(0.0, -box_h * 0.25 * p), &old, 1.0);
    }
    ui.opacity = opacity * fade_in;
    hero_text(ui, at + vec2(0.0, (1.0 - p) * box_h / 3.0), &current, 1.0);
    ui.opacity = opacity;
    if p >= 1.0 && fade_in >= 1.0 {
        state.title_from = None;
    } else {
        ui.ctx.request_repaint();
    }
    access_title(state, ui, rect);
}

fn access_title(state: &State, ui: &mut Ui, rect: Rect) {
    let id = ui.next_id();
    if let Some(n) = ui.access(id, rust_glass::accessibility::Role::Heading, rect) {
        n.label(state.filter.title());
    }
}

// ------------------------------------------------------------ chips

fn chips(state: &mut State, ui: &mut Ui, nav: &mut Nav, data: &mut Data) {
    ui.space(8.0);
    let shown: Vec<Category> = std::iter::once(Category::All).chain(data.desk_categories()).collect();
    let mut picked = None;
    let mut hide = None;
    let mut arrange = false;
    crate::screens::files::phone::sync(ui.ctx, data);
    let row = ScrollArea::horizontal().id("desk chips").height(crate::kit::chips::ROW).hide_bars();
    row.fade_sides(28.0, 28.0).show(ui, |ui| {
        ui.spacing = 10.0;
        ui.space(MARGIN + 4.0);
        let mut chips = crate::kit::chips::Row::new(ui, "desk");
        for c in &shown {
            let selected = *c == state.filter;
            let id = ui.make_id(("desk chip", *c as u32));
            let r = chips.add(ui, id, c.chip(), selected, *c != Category::All);
            if r.clicked {
                picked = Some(*c);
            }
            if *c != Category::All {
                context_menu(ui.ctx, &r, 230.0, |ui| {
                    let mut close = false;
                    let label = tr("rs_hide_category");
                    if ui.add(MenuItem::new(label).icon(Icon::Eye)).clicked() {
                        hide = Some(*c);
                        close = true;
                    }
                    let label = tr("rs_arrange_categories");
                    if ui.add(MenuItem::new(label).icon(Icon::Sliders).chevron()).clicked() {
                        arrange = true;
                        close = true;
                    }
                    if close {
                        ui.ctx.set_popup(r.id.with("ctx"), false);
                    }
                });
            }
        }
        // The phone's folders, after the categories.
        for name in data.phone_folders.iter().filter(|_| data.prefs.folder_chips) {
            let selected = state.phone.as_deref() == Some(name.as_str());
            let id = ui.make_id(("phone chip", name.as_str()));
            if chips.add(ui, id, name, selected, false).clicked {
                state.phone = (!selected).then(|| name.clone());
                state.filter = Category::All;
                state.intro_start = ui.ctx.time;
            }
        }
        chips.finish(ui);
        ui.space(MARGIN);
    });
    if picked.is_some() {
        state.phone = None;
    }
    if let Some(c) = picked
        && c != state.filter
    {
        state.title_from = Some((state.filter, ui.ctx.time));
        state.filter = c;
        state.intro_start = ui.ctx.time;
        state.drag = None;
        state.press = None;
        state.resize.unframe();
        ui.ctx.haptic(Feel::Tick);
        // The new shelf starts at the top.
        state.scroll_to = Some(Vec2::ZERO);
    }
    if let Some(c) = hide {
        if !data.hidden_categories.contains(&c) {
            data.hidden_categories.push(c);
        }
        if state.filter == c {
            state.filter = Category::All;
            state.title_from = Some((c, ui.ctx.time));
        }
    }
    if arrange {
        nav.push(Route::Settings);
    }
}

// ------------------------------------------------------------ the desk

/// Where each card sits for the order `cards`, in a box `width` wide. A card
/// that is `wide` takes two columns.
pub(crate) fn masonry(heights: &[f32], wide: &[bool], width: f32) -> (Vec<Rect>, f32) {
    let n = columns(width);
    let col_w = column_width(width, n);
    let mut col_y = vec![0.0f32; n];
    let mut slots = Vec::with_capacity(heights.len());
    for (i, h) in heights.iter().enumerate() {
        let span = if wide.get(i) == Some(&true) { 2 } else { 1 };
        // The shortest column; the left one when they are level.
        let top = |c: usize| col_y[c..c + span].iter().copied().fold(0.0, f32::max);
        let c = (0..=n - span).fold(0, |best, i| if top(i) < top(best) { i } else { best });
        let (x, y) = (c as f32 * (col_w + GAP), top(c));
        let w = col_w * span as f32 + GAP * (span as f32 - 1.0);
        slots.push(Rect::from_min_size(vec2(x, y), vec2(w, *h)));
        col_y[c..c + span].fill(y + h + GAP);
    }
    let total = col_y.iter().copied().fold(0.0, f32::max) - if heights.is_empty() { 0.0 } else { GAP };
    (slots, total.max(0.0))
}

/// What opens when a card is tapped.
pub(crate) fn open(
    card: Card,
    filter: Category,
    nav: &mut Nav,
    data: &mut Data,
    state_filter: &mut Option<Category>,
    files_tab: &mut Option<Tab>,
) {
    match card {
        Card::Note(id) => {
            if data.note(id).is_some_and(|n| n.thought || n.title == tr("seed_note_title")) {
                nav.push(Route::Thoughts);
            } else {
                nav.push(Route::Note(id));
            }
        }
        Card::Todo(id) => nav.push(Route::Todo(id)),
        Card::Map(id) => nav.push(Route::MindMap(id)),
        Card::Voice(id) => cards::toggle_inline(id),
        Card::Picture(id) => {
            let photo = data.note(id).and_then(|n| n.pictures.first().copied());
            match (filter, photo) {
                (Category::Images, Some(p)) => nav.push(Route::PhotoPreview(p)),
                _ => nav.push(Route::Note(id)),
            }
        }
        Card::Files => {
            nav.push(Route::Files);
            *files_tab = Some(Tab::Device);
        }
        Card::Recent | Card::Snapshots => {
            nav.push(Route::Files);
            *files_tab = Some(Tab::Recent);
        }
        Card::Pdfs => nav.push(Route::Files),
        Card::Highlights => *state_filter = Some(Category::Images),
        Card::Doc(id) => crate::launch::open_doc(nav, data, id),
        Card::Folder(id) => nav.push(Route::Folder(id)),
    }
}

fn desk(state: &mut State, ui: &mut Ui, nav: &mut Nav, data: &mut Data) {
    let width = ui.available_width();
    let col_w = column_width(width, columns(width));
    let mut cards = model::cards(data, state.filter);
    if let Some(folder) = &state.phone {
        cards = data.documents.iter().filter(|d| &d.folder == folder).map(|d| model::Card::Doc(d.id)).collect();
    }
    if let Some(saved) = data.desk_order.get(&state.filter) {
        model::apply_order(&mut cards, saved);
    }
    // While a card is carried, the order is the live one.
    if let Some(d) = &state.drag {
        let mut ordered: Vec<Card> = Vec::new();
        for key in &d.order {
            if let Some(c) = cards.iter().find(|c| &c.key() == key) {
                ordered.push(*c);
            }
        }
        for c in &cards {
            if !ordered.contains(c) {
                ordered.push(*c);
            }
        }
        cards = ordered;
    }
    if cards.is_empty() {
        empty(state, ui, nav, data);
        return;
    }
    // Two fingers on the desk resize the card under the first.
    let id = ui.make_id("desk pinch");
    let pinch = ui.pinch(id, ui.clip);
    let max_h = ui.ctx.screen.height() * 0.6;
    if let Some((key, size)) = state.resize.follow(ui.ctx, pinch, col_w, max_h) {
        let card = cards.iter().enumerate().find(|(_, c)| c.key() == key);
        let (_, w, _) = state.resize.layout(&key, Some(&size), col_w);
        let own = card.map_or(0.0, |(i, c)| cards::height(ui, data, *c, w, i));
        data.set_card_size(key, size, own);
    }
    let mut heights = Vec::with_capacity(cards.len());
    let mut wide = Vec::with_capacity(cards.len());
    for (i, card) in cards.iter().enumerate() {
        let key = card.key();
        let (two, w, least) = state.resize.layout(&key, data.card_sizes.get(&key), col_w);
        // Never shorter than what is on the card.
        heights.push(cards::height(ui, data, *card, w, i).max(least.min(max_h)));
        wide.push(two);
    }
    let (slots, total) = masonry(&heights, &wide, width);
    let area = ui.allocate(vec2(width, total + 6.0));
    let now = ui.ctx.time;
    let pointer = ui.ctx.input.pointer;
    let down = ui.ctx.input.down;
    let tuning = motion::spring(0.82, 420.0);
    let curve = ui.ctx.theme.motion_curve;
    let multiplier = ui.ctx.theme.motion_duration;

    let mut carried: Option<(Card, usize, Rect)> = None;
    let mut picked_filter = None;
    let mut swap: Option<(usize, usize)> = None;
    let mut start_drag: Option<(String, Vec2)> = None;
    let mut dropped = false;

    // A card being resized is over the others.
    let top = state.resize.on_top().and_then(|k| cards.iter().position(|c| c.key() == k));
    let order = (0..cards.len()).filter(|i| Some(*i) != top).chain(top);
    let first_finger = ui.ctx.input.fingers.first().map(|f| f.pos);
    let mut pinched: Option<(String, Rect)> = None;
    for i in order {
        let card = &cards[i];
        let key = card.key();
        let slot = slots[i].translate(area.min);
        let is_carried = state.drag.as_ref().is_some_and(|d| d.key == key);
        // Cards slide to their places on a spring.
        let id = ui.make_id(("desk card", key.as_str()));
        // In the desk's own coordinates, so a scroll moves every card at once and
        // only a change of order animates.
        state.resize.push(ui.ctx, id, slots[i].min);
        let resized = state.resize.place(ui, &key, slots[i], tuning);
        let sp = match resized {
            Some(r) => Spring2d::new(r.min),
            None => ui.ctx.animate_vec2(id.with("pos"), slots[i].min, tuning),
        };
        let pos = sp.value() + area.min;
        // How much the card is moving (carried, landing, or sliding to a new
        // place, not scrolling): its chips pull together as liquid glass.
        let moving = if is_carried {
            1.0
        } else {
            rust_glass::geometry::smoothstep(8.0, 140.0, sp.velocity().length())
        };
        let moving = ui.ctx.animate(id.with("motion"), moving, Tuning::new(0.22, 1.0));
        ui.ctx.set(cards::motion_id(&key), moving);
        let rest = Rect::from_min_size(pos, resized.map_or(slot.size(), |r| r.size()));
        if is_carried {
            carried = Some((*card, i, rest));
            // Keep its place in the layout animation going without moving it.
            continue;
        }
        // The rise in of a shelf's cards: from the frame of the tap, short
        // and lightly staggered, quickly opaque.
        let t = (now - state.intro_start) as f32 + ui.ctx.dt - 0.02 * i.min(6) as f32;
        let p = tween(t, fluid::RISE, multiplier, &curve);
        let shown_p = tween(t, fluid::FADE, multiplier, &fluid::FADE_CURVE);
        if p < 1.0 {
            ui.ctx.request_repaint();
        }
        let rise = vec2(0.0, (1.0 - p) * 20.0);
        let hit = ui.interact(id, rest.translate(rise), Sense::Click);
        let sink = flat_press(ui.ctx, &hit);
        let shown = rest.translate(rise).scale_from_center(sink, sink);
        // Presses that may become a drag.
        // A finger held still claims the touch: it no longer scrolls the desk
        // and the release is not a tap.
        let claimed = ui.ctx.claim_after_long_press(&hit);
        // The rows of a list card take their own presses; they report here.
        let rows: cards::RowPress = ui.ctx.get(cards::row_press_id(&key));
        let mouse = !ui.ctx.input.touch;
        track_press(state, &hit, &key, now, claimed || rows.claimed, rows, mouse);
        // With a mouse a drag starts as soon as the pointer moves: it takes the
        // press from the desk's scroll, as a held finger does on a touch screen.
        if mouse && state.press.as_ref().is_some_and(|pr| pr.key == key && pr.long) && hit.held {
            ui.ctx.claim_touch(id);
        }
        let held_long = state.press.as_ref().is_some_and(|pr| pr.key == key && pr.long);
        let old = ui.opacity;
        ui.opacity = old * shown_p;
        // A card scrolled out of sight is laid out but not drawn.
        let on_screen = shown.expand(64.0).intersects(&ui.clip);
        let action =
            if on_screen { cards::draw(ui, data, *card, shown, i, Some(&hit), held_long) } else { None };
        ui.opacity = old;
        if on_screen {
            state.resize.frame(ui, area, &key, rest);
        }
        if let Some(p) = pinch {
            let at = if p.touch { first_finger } else { Some(p.center) };
            if at.is_some_and(|at| rest.contains(at)) {
                if p.touch && p.phase == PinchPhase::Started {
                    pinched = Some((key.clone(), rest));
                } else if !p.touch {
                    state.resize.show_frame(&key);
                }
            }
        }
        // Menus on a long press.
        if card.is_note() || matches!(card, Card::Doc(_) | Card::Recent | Card::Folder(_)) {
            card_menu(ui, &hit, held_long, shown, i, *card, data, nav);
        }
        if let Some(a) = action {
            match a {
                Action::Files => {
                    nav.push(Route::Files);
                    state.files_tab = Some(Tab::Recent);
                }
                Action::Shelf(c) => picked_filter = Some(c),
                Action::Ticked => {}
            }
        } else if hit.clicked && !held_long {
            let mut f = None;
            open(*card, state.filter, nav, data, &mut f, &mut state.files_tab);
            picked_filter = picked_filter.or(f);
        }
        // A press held still, then moved: lift the card.
        if let (Some(pr), Some(pt)) = (&state.press, pointer)
            && pr.key == key
            && pr.long
            && down
            && state.drag.is_none()
            && (pt - pr.origin).length() > 8.0
        {
            start_drag = Some((key.clone(), pr.origin - shown.min));
        }
    }

    if let Some((key, rect)) = pinched {
        state.resize.take(ui, area, &key, rect);
        state.press = None;
    }

    // The carried card follows the pointer on top of the rest.
    if let Some((card, i, rest)) = carried
        && let Some(d) = &state.drag
    {
        let at = pointer.map_or(rest.min, |p| p - d.grab);
        let size = rest.size();
        let lifted = Rect::from_min_size(at, size);
        let scaled = lifted.scale_from_center(1.05, 1.05);
        ui.painter().shadow(scaled.translate(vec2(0.0, 10.0)), cards::RADIUS, 24.0, Color::black(0.22));
        let id = ui.make_id(("desk card", d.key.as_str()));
        let _ = ui.interact(id, lifted, Sense::Click);
        cards::draw(ui, data, card, scaled, i, None, true);
        // When the pointer is over the middle of another card, they swap.
        if let Some(pt) = pointer {
            for (j, other) in cards.iter().enumerate() {
                if j == i {
                    continue;
                }
                let target = slots[j].translate(area.min);
                let mid = target.shrink2(vec2(target.width() * 0.18, target.height() * 0.18));
                let k = other.key();
                if mid.contains(pt) && d.last_over.as_deref() != Some(k.as_str()) {
                    swap = Some((i, j));
                    break;
                }
            }
            // Near the top or bottom edge the desk scrolls, faster the closer
            // the finger is; the cards under the finger keep changing, and the
            // carried one swaps with them as it goes.
            let screen = ui.ctx.screen;
            let safe = ui.ctx.safe_area;
            let zone = EDGE_ZONE;
            let top_edge = safe.min.y + 8.0;
            let bottom_edge = screen.max.y - 8.0;
            let up = ((top_edge + zone - pt.y) / zone).clamp(0.0, 1.0);
            let down = ((pt.y - (bottom_edge - zone)) / zone).clamp(0.0, 1.0);
            let wanted = (down * down - up * up) * EDGE_SPEED;
            let dt = ui.ctx.dt;
            let speed = {
                let d = state.drag.as_mut();
                match d {
                    Some(d) => {
                        d.speed += (wanted - d.speed) * (1.0 - (-dt * 14.0).exp());
                        d.speed
                    }
                    None => 0.0,
                }
            };
            if speed.abs() > 1.0 {
                let off = desk_scroll_get(ui, state.desk_region);
                // The desk ends under the dock: the last card stops above it.
                let room =
                    (area.max.y - (screen.max.y - DOCK_CLEARANCE - (screen.max.y - safe.max.y))).max(0.0);
                let next = (off.y + speed * dt).clamp(0.0, off.y + room.max(0.0));
                state.scroll_to = Some(vec2(off.x, next));
            }
        }
        ui.ctx.request_repaint();
        if !down {
            dropped = true;
        }
    }

    if let Some((key, grab)) = start_drag {
        let order: Vec<String> = cards.iter().map(|c| c.key()).collect();
        state.drag = Some(Drag { key, grab, order, last_over: None, speed: 0.0 });
        state.resize.unframe();
        ui.ctx.haptic(Feel::Press);
        // A menu the long press opened closes under the lifted card.
        close_card_menus(ui, &cards);
    }
    if let Some((from, to)) = swap
        && let Some(d) = &mut state.drag
    {
        let k = d.order.remove(from.min(d.order.len() - 1));
        let at = to.min(d.order.len());
        d.order.insert(at, k);
        d.last_over = cards.get(to).map(|c| c.key());
        ui.ctx.haptic(Feel::Tick);
    }
    if dropped && let Some(d) = state.drag.take() {
        data.desk_order.insert(state.filter, d.order);
        ui.ctx.haptic(Feel::Confirm);
    }
    if !down {
        state.press = None;
    }
    if let Some(c) = picked_filter
        && c != state.filter
    {
        state.title_from = Some((state.filter, ui.ctx.time));
        state.filter = c;
        state.intro_start = ui.ctx.time;
        state.scroll_to = Some(Vec2::ZERO);
    }
    let _ = Key::Escape;
}

/// The scroll position of the desk, read from inside its content.
fn desk_scroll_get(ui: &mut Ui, region: Option<Id>) -> Vec2 {
    let Some(id) = region else { return Vec2::ZERO };
    let rect = ui.max_rect;
    let layer = ui.layer;
    let mut at = Ui::new(&mut *ui.ctx, layer, id, rect);
    scroll_offset(&mut at, "desk")
}

/// Follows a press on a card: held still for the long press time it is
/// ready to be lifted.
fn track_press(
    state: &mut State,
    hit: &Response,
    key: &str,
    now: f64,
    claimed: bool,
    rows: cards::RowPress,
    mouse: bool,
) {
    if hit.pressed || rows.pressed {
        state.press = Some(Press {
            key: key.to_string(),
            since: now,
            origin: hit.pointer.unwrap_or(hit.rect.center()),
            long: false,
        });
    }
    if let Some(pr) = &mut state.press
        && pr.key == key
        && (hit.held || rows.held)
        && !pr.long
        && let Some(pt) = hit.pointer
        && (pt - pr.origin).length() <= 8.0
        && now - pr.since >= LONG_PRESS
    {
        pr.long = true;
    }
    // A mouse needs no long press: moving a few points with the button down
    // lifts the card at once, as in any desktop app.
    if mouse
        && let Some(pr) = &mut state.press
        && pr.key == key
        && hit.held
        && !pr.long
        && let Some(pt) = hit.pointer
        && (pt - pr.origin).length() > 6.0
    {
        pr.long = true;
    }
    // The press the library claimed after its long press counts as long, on a
    // touch screen where the finger moved a little first.
    if claimed
        && let Some(pr) = &mut state.press
        && pr.key == key
    {
        pr.long = true;
    }
}

fn close_card_menus(ui: &mut Ui, cards: &[Card]) {
    for card in cards {
        let id = ui.make_id(("desk card", card.key().as_str()));
        ui.ctx.set_popup(id.with("ctx"), false);
    }
}

/// The menu of a long press on a card, as iOS shows it.
#[allow(clippy::too_many_arguments)]
fn card_menu(ui: &mut Ui, hit: &Response, held: bool, at: Rect, i: usize, card: Card, data: &mut Data, nav: &mut Nav) {
    let menu = hit.id.with("ctx");
    let was: bool = ui.ctx.get(menu.with("held"));
    ui.ctx.set(menu.with("held"), held);
    if (held && !was) || hit.secondary_clicked {
        ui.ctx.set_popup(menu, true);
        ui.ctx.haptic(Feel::Bloom);
    }
    let lift = |ui: &mut Ui, r: Rect, data: &mut Data| {
        let _ = cards::draw(ui, data, card, r, i, None, true);
    };
    crate::kit::float_menu::show(ui.ctx, menu, at, 262.0, data, lift, |ui, data| {
        let mut close = false;
        match card {
            // A document has the file menu of the Files screen.
            Card::Doc(id) => crate::screens::files::file_menu(ui, menu, id, true, data, nav),
            Card::Recent => {
                if ui.add(MenuItem::new(tr("rs_open_recent")).icon(Icon::Folder).chevron()).clicked() {
                    nav.push(Route::Files);
                    close = true;
                }
            }
            Card::Folder(id) => close = crate::screens::folders::folder_menu(ui, id, nav, false),
            _ => close = note_menu(ui, card, data, nav),
        }
        if close {
            ui.ctx.set_popup(menu, false);
        }
    });
}

/// What a quick action of a card's menu does.
#[derive(Clone, Copy)]
enum Quick {
    Open,
    Pin,
    Rename,
    Copy,
}

/// The menu of a note, picture, list, map or voice note: open, pin and copy or
/// rename on top, then what else it can do, and Delete. Returns true when
/// something was chosen.
fn note_menu(ui: &mut Ui, card: Card, data: &mut Data, nav: &mut Nav) -> bool {
    let mut close = false;
    let pinned = is_pinned(data, card);
    // A locked note's words stay behind its lock.
    let locked = matches!(card, Card::Note(n) | Card::Picture(n) if data.note(n).is_some_and(|x| x.locked));
    let text = copy_text_of(data, card).filter(|_| !locked);
    let mut quick = vec![
        (Quick::Open, Icon::Window, tr("common_open")),
        (Quick::Pin, Icon::Heart, if pinned { tr("notes_unpin") } else { tr("rs_pin") }),
    ];
    if matches!(card, Card::Voice(_)) {
        quick.push((Quick::Rename, Icon::Pencil, tr("common_rename")));
    }
    if text.is_some() {
        quick.push((Quick::Copy, Icon::Copy, tr("rs_copy")));
    }
    let cells: Vec<(Icon, &str)> = quick.iter().map(|q| (q.1, q.2)).collect();
    if let Some(i) = MenuActions::new(&cells).show(ui) {
        match quick[i].0 {
            Quick::Open => open(card, Category::All, nav, data, &mut None, &mut None),
            Quick::Pin => set_pinned(data, card, !pinned),
            Quick::Rename => {
                if let Card::Voice(v) = card {
                    let title = data.voice(v).map(|x| x.title.clone()).unwrap_or_default();
                    ui.ctx.set(Id::new("voice rename"), (Some(v), title));
                }
            }
            Quick::Copy => {
                if let Some(text) = text {
                    ui.ctx.copy_text(text);
                    ui.ctx.toast(Some(Icon::Copy), tr("msg_copied"));
                }
            }
        }
        close = true;
    }
    menu_divider(ui);

    let mut middle = false;
    if let Card::Note(n) | Card::Picture(n) = card {
        middle = true;
        let locked = data.note(n).is_some_and(|x| x.locked);
        let label = if locked { tr("lock_note_unlock") } else { tr("lock_note_lock") };
        if ui.add(MenuItem::new(label).icon(Icon::Eye)).clicked() {
            // Taking the lock off asks who it is first (see `ask_unlock`).
            let asked = locked && crate::host::authenticate(ui.ctx, tr("lock_note_unlock"));
            if asked {
                ui.ctx.set(unlocking(), Some(n));
            } else if let Some(x) = data.note_mut(n) {
                x.locked = !locked;
            }
            close = true;
        }
        if let Some(p) = data.note(n).and_then(|x| x.pictures.first().copied())
            && ui.add(MenuItem::new(tr("tool_edit_photo")).icon(Icon::Photo)).clicked()
        {
            nav.push(Route::PhotoEditor(p));
            close = true;
        }
    }
    if let Card::Voice(v) = card {
        middle = true;
        let path = crate::voice::note_path(v.0);
        if ui.add(MenuItem::new(tr("rs_export_voice_note")).icon(Icon::Share)).clicked() {
            if path.exists() {
                let name = crate::screens::audio::voice_file_name(data.voice(v).map_or(tr("voice_export_name"), |x| x.title.as_str()), &path, false);
                crate::host::hand_file(ui.ctx, data.data_dir.as_deref(), &path, &name, crate::host::Hand::Share);
            } else {
                ui.ctx.toast(Some(Icon::Warning), "No recording to export");
            }
            close = true;
        }
    }
    if !matches!(card, Card::Picture(_)) {
        middle = true;
        let in_folder = data.folder_holding(&card.key()).is_some();
        let label = if in_folder { tr("folder_move") } else { tr("folder_add") };
        if ui.add(MenuItem::new(label).icon(Icon::Folder).chevron()).clicked() {
            crate::screens::folders::pick_for(ui.ctx, card.key());
            close = true;
        }
    }
    if middle {
        menu_divider(ui);
    }
    if ui.add(MenuItem::new(tr("common_delete")).icon(Icon::Trash).destructive()).clicked() {
        ui.ctx.haptic(Feel::Reject);
        delete(data, card);
        close = true;
    }
    close
}

fn is_pinned(data: &Data, card: Card) -> bool {
    match card {
        Card::Note(id) | Card::Picture(id) => data.note(id).is_some_and(|n| n.pinned),
        Card::Todo(id) => data.todo(id).is_some_and(|n| n.pinned),
        Card::Map(id) => data.map(id).is_some_and(|n| n.pinned),
        Card::Voice(id) => data.voice(id).is_some_and(|n| n.pinned),
        _ => false,
    }
}

fn set_pinned(data: &mut Data, card: Card, on: bool) {
    match card {
        Card::Note(id) | Card::Picture(id) => {
            if let Some(n) = data.note_mut(id) {
                n.pinned = on;
            }
        }
        Card::Todo(id) => {
            if let Some(n) = data.todo_mut(id) {
                n.pinned = on;
            }
        }
        Card::Map(id) => {
            if let Some(n) = data.map_mut(id) {
                n.pinned = on;
            }
        }
        Card::Voice(id) => {
            if let Some(n) = data.voices.iter_mut().find(|v| v.id == id) {
                n.pinned = on;
            }
        }
        _ => {}
    }
}

fn copy_text_of(data: &Data, card: Card) -> Option<String> {
    match card {
        Card::Note(id) | Card::Picture(id) => {
            let n = data.note(id)?;
            let mut s = String::new();
            if !n.title.trim().is_empty() {
                s.push_str(n.title.trim());
            }
            let body = n.body.replace("**", "");
            if !body.trim().is_empty() {
                if !s.is_empty() {
                    s.push_str("\n\n");
                }
                s.push_str(body.trim());
            }
            (!s.is_empty()).then_some(s)
        }
        Card::Todo(id) => {
            let t = data.todo(id)?;
            let mut lines = Vec::new();
            if !t.title.trim().is_empty() {
                lines.push(t.title.trim().to_string());
            }
            for item in &t.items {
                if !item.text.trim().is_empty() {
                    lines.push(format!("{} {}", if item.done { "\u{2611}" } else { "\u{2610}" }, item.text));
                }
            }
            (!lines.is_empty()).then(|| lines.join("\n"))
        }
        Card::Map(id) => {
            let m = data.map(id)?;
            let lines: Vec<&str> = m.nodes.iter().map(|n| n.text.trim()).filter(|t| !t.is_empty()).collect();
            (!lines.is_empty()).then(|| lines.join("\n"))
        }
        _ => None,
    }
}

fn delete(data: &mut Data, card: Card) {
    match card {
        Card::Note(id) | Card::Picture(id) => data.notes.retain(|n| n.id != id),
        Card::Todo(id) => data.todos.retain(|n| n.id != id),
        Card::Map(id) => data.maps.retain(|n| n.id != id),
        Card::Voice(id) => data.voices.retain(|n| n.id != id),
        _ => {}
    }
}

// ------------------------------------------------------------ empty shelf

fn empty(state: &mut State, ui: &mut Ui, nav: &mut Nav, data: &mut Data) {
    let (title, body, action): (&str, &str, &str) = match state.filter {
        Category::All | Category::Notes => {
            (tr("empty_notes_title"), tr("empty_notes_body"), tr("create_note"))
        }
        Category::Folders => (tr("empty_folders_title"), "Gather notes and files that belong together.", tr("folder_new")),
        Category::Todo => (tr("empty_lists_title"),
            tr("empty_lists_body"),
            tr("create_list"),
        ),
        Category::Pdfs => (tr("empty_pdfs_title"),
            tr("empty_pdfs_body"),
            tr("home_open_file"),
        ),
        Category::Word => ("No documents yet",
            "Open one from your phone or from another app and it will show up here.",
            tr("home_open_file"),
        ),
        Category::Sheets => ("No spreadsheets yet",
            "Open one from your phone or from another app and it will show up here.",
            tr("home_open_file"),
        ),
        Category::Slides => ("No presentations yet",
            "Open one from your phone or from another app and it will show up here.",
            tr("home_open_file"),
        ),
        Category::Images => {
            (tr("empty_images_title"), tr("empty_images_body"), tr("create_photo_note"))
        }
        Category::Audio => (tr("empty_audio_title"),
            tr("empty_audio_body"),
            tr("create_voice"),
        ),
    };
    let dark = backdrop_dark(ui.ctx);
    let ink = if dark { Color::gray(0.97) } else { Color::gray(0.04) };
    ui.space(30.0);
    let w = ui.available_width();
    // Each shelf has its bot, as in the Kotlin app.
    let (bot, mood) = match state.filter {
        Category::All => ("star", Mood::NeedsYou),
        Category::Notes => ("flower", Mood::NeedsYou),
        Category::Todo => ("clover", Mood::Idle),
        Category::Pdfs => ("ghost", Mood::Thinking),
        Category::Word | Category::Sheets | Category::Slides => ("flower", Mood::Sleeping),
        Category::Images => ("cloud", Mood::Sleeping),
        Category::Audio => ("pill", Mood::Happy),
        Category::Folders => ("clover", Mood::Idle),
    };
    let disc = ui.allocate(vec2(w, 110.0));
    let tap = ui.ctx.input.pressed.then_some(ui.ctx.input.pointer).flatten();
    crate::kit::mascot::show(
        ui,
        "empty bot",
        Rect::from_center_size(disc.center(), Vec2::splat(110.0)),
        bot,
        mood,
        false,
        tap,
        1.0,
    );
    ui.space(18.0);
    let t = ui.layout_text(title, &TextStyle::new(26.0).weight(Weight::Bold));
    let r = ui.allocate(vec2(w, t.size.y));
    shaded_text(ui, vec2(r.center().x - t.size.x * 0.5, r.min.y), &t, ink, dark);
    ui.space(6.0);
    let b = ui.layout_text(body, &TextStyle::new(15.0).wrap(w - 48.0).align(TextAlign::Center));
    let r = ui.allocate(vec2(w, b.size.y));
    shaded_text(ui, vec2(r.min.x + 24.0, r.min.y), &b, ink.fade(0.75), dark);
    ui.space(18.0);
    ui.horizontal_centered(|ui| {
        if ui.add(Button::new(action).prominent().large()).clicked() {
            match state.filter {
                Category::All | Category::Notes | Category::Images => {
                    let id = data.new_note();
                    nav.push(Route::Note(id));
                }
                Category::Todo => {
                    let id = data.new_todo();
                    nav.push(Route::Todo(id));
                }
                Category::Audio => state.dock.start_recording(ui.ctx),
                Category::Folders => crate::screens::folders::ask_new(ui.ctx),
                _ => crate::host::pick_documents(ui.ctx),
            }
        }
    });
    let _ = popup_progress;
}

#[cfg(test)]
mod layout_tests {
    use super::*;

    #[test]
    fn the_columns_follow_the_width_and_a_phone_keeps_two() {
        // Phones, tablets, desktop windows: the content width after the margins.
        let n: Vec<usize> =
            [300.0, 380.0, 450.0, 670.0, 800.0, 1100.0, 1208.0].iter().map(|w| columns(*w)).collect();
        assert_eq!(n, vec![2, 2, 2, 3, 4, 5, 6]);
        assert_eq!(columns(50.0), 2, "never fewer than two");
        assert_eq!(columns(10_000.0), 8, "never more than eight");
        // A card is never narrower than a phone's, nor much wider than twice that.
        for w in (300..1240).step_by(20) {
            let w = w as f32;
            let c = column_width(w, columns(w));
            assert!((140.0..MIN_COLUMN * 2.0 + 20.0).contains(&c), "{w}: {c}");
        }
    }

    #[test]
    fn the_masonry_uses_every_column_and_stays_inside_the_width() {
        let heights = [150.0, 90.0, 200.0, 120.0, 160.0, 80.0, 140.0, 100.0, 180.0, 110.0];
        for width in [380.0, 700.0, 1100.0] {
            let (slots, total) = masonry(&heights, &[], width);
            assert_eq!(slots.len(), heights.len());
            assert!(
                slots.iter().all(|r| r.min.x >= 0.0 && r.max.x <= width + 0.5 && r.max.y <= total + 0.5),
                "{width}"
            );
            let xs: std::collections::BTreeSet<i32> = slots.iter().map(|r| r.min.x as i32).collect();
            assert_eq!(xs.len(), columns(width).min(heights.len()), "{width}: a card in every column");
            // Nothing overlaps.
            for (i, a) in slots.iter().enumerate() {
                for b in &slots[i + 1..] {
                    assert!(!a.shrink(0.5).intersects(&b.shrink(0.5)), "{width}: {a:?} {b:?}");
                }
            }
        }
    }

    #[test]
    fn a_wide_card_takes_two_columns_and_covers_nothing() {
        let heights = [150.0, 90.0, 200.0, 120.0, 160.0, 80.0];
        let wide = [false, true, false, false, true, false];
        for width in [380.0, 700.0, 1100.0] {
            let (slots, _) = masonry(&heights, &wide, width);
            let one = column_width(width, columns(width));
            for (i, a) in slots.iter().enumerate() {
                assert_eq!(a.width(), if wide[i] { one * 2.0 + GAP } else { one });
                assert!(a.max.x <= width + 0.5);
                for b in &slots[i + 1..] {
                    assert!(!a.shrink(0.5).intersects(&b.shrink(0.5)), "{width}: {a:?} {b:?}");
                }
            }
        }
    }
}

#[cfg(test)]
mod wide_tests {
    use crate::shell::Route;
    use crate::soft::Soft;
    use rust_glass::prelude::*;

    fn desk(w: f32, h: f32) -> Soft {
        let mut s = Soft::open_sized(Route::Home, vec2(w, h));
        s.app.data.onboarded = true;
        s.wait(60);
        s
    }

    /// The desk lays out and scrolls at phone, tablet and desktop sizes.
    #[test]
    fn the_desk_runs_at_every_window_size() {
        for (w, h) in [(412.0, 892.0), (820.0, 1180.0), (1280.0, 800.0), (1920.0, 1080.0)] {
            let mut s = desk(w, h);
            s.step(&[
                rust_glass::input::Event::PointerMoved(vec2(w * 0.5, h * 0.5)),
                rust_glass::input::Event::Scroll(vec2(0.0, -300.0)),
            ]);
            s.wait(60);
            assert_eq!(s.route(), Route::Home, "{w}x{h}");
        }
    }

    /// Taps open cards across the whole width of the desk's column, and none
    /// outside it.
    #[test]
    fn cards_open_across_the_column_of_a_wide_window() {
        let (w, h) = (1920.0, 1080.0);
        let column =
            |x: f32| x > w * 0.5 - super::CONTENT_MAX * 0.5 && x < w * 0.5 + super::CONTENT_MAX * 0.5;
        let (mut inside, mut outside) = (std::collections::BTreeSet::new(), 0);
        for x in (20..1900).step_by(140) {
            for y in (200..930).step_by(110) {
                let mut s = desk(w, h);
                s.click(vec2(x as f32, y as f32));
                s.wait(3);
                if s.route() != Route::Home {
                    if column(x as f32) {
                        inside.insert(x / 160);
                    } else {
                        outside += 1;
                    }
                }
            }
        }
        assert_eq!(outside, 0, "cards only in the column");
        assert!(inside.len() >= 5, "cards open in many columns: {inside:?}");
    }
}

#[cfg(test)]
mod routing {
    use super::*;
    use crate::mock::{DocId, VoiceId};

    /// Every document card opens the screen of its kind.
    #[test]
    fn a_document_card_opens_the_screen_for_its_kind() {
        let mut data = Data::default();
        for (doc, want) in [
            (1, Route::Viewer(DocId(1))),
            (3, Route::Office(DocId(3))),
            (4, Route::Sheet(DocId(4))),
            (5, Route::Office(DocId(5))),
        ] {
            let mut nav = Nav::new(Route::Home);
            open(Card::Doc(DocId(doc)), Category::All, &mut nav, &mut data, &mut None, &mut None);
            assert_eq!(nav.current(), want, "doc {doc}");
        }
        let mut nav = Nav::new(Route::Home);
        open(Card::Voice(VoiceId(1)), Category::All, &mut nav, &mut data, &mut None, &mut None);
        // A voice card plays in place: it does not leave the desk.
        assert_eq!(nav.current(), Route::Home);
        assert!(cards::inline_playing(VoiceId(1)));
    }
}

/// The sheet that names a voice note (Kotlin `NameSheet`): the date and length
/// under the title, one field with the name selected and the keyboard up,
/// Cancel and Save. An empty name clears it.
fn voice_rename(ctx: &mut Context, data: &mut Data) {
    if ctx.toast_taken("name voice") {
        let saved: Option<crate::mock::VoiceId> = ctx.get(Id::new("voice just saved"));
        if let Some(v) = saved {
            let title = data.voice(v).map(|x| x.title.clone()).unwrap_or_default();
            ctx.set(Id::new("voice rename"), (Some(v), title));
            ctx.set(Id::new("voice rename frames"), 0u32);
        }
    }
    let (target, mut text): (Option<crate::mock::VoiceId>, String) = ctx.get(Id::new("voice rename"));
    let Some(id) = target else { return };
    let frames: u32 = ctx.get(Id::new("voice rename frames"));
    let field_id = Id::new("voice rename field");
    let sub = data.voice(id).map(|v| {
        let secs = v.duration_ms / 1000;
        if v.duration_ms > 0 {
            format!("{}  \u{b7}  {}:{:02}", v.updated.short_date(), secs / 60, secs % 60)
        } else {
            v.updated.short_date()
        }
    });
    let mut open = true;
    let mut answer = None;
    rust_glass::widgets::dialog::sheet(ctx, Id::new("voice rename sheet"), &mut open, 380.0, 230.0, |ui| {
        ui.spacing = 10.0;
        let ink = ui.surface.text_color();
        let sec = ui.surface.secondary_color();
        ui.styled_text("Name this voice note", TextStyle::new(18.0).weight(Weight::Semibold), ink);
        if let Some(sub) = &sub {
            ui.styled_text(sub, TextStyle::new(13.0), sec);
        }
        let width = ui.available_width();
        let field = ui.allocate(vec2(width, 54.0));
        ui.painter().fill(field, 18.0, ink.fade(0.07));
        crate::kit::glyphs::draw(
            ui,
            vec2(field.min.x + 14.0 + 10.0, field.center().y),
            19.0,
            crate::kit::glyphs::Glyph::Mic,
            Color::PURPLE,
        );
        let inner = Rect { min: vec2(field.min.x + 44.0, field.min.y), max: vec2(field.max.x - 12.0, field.max.y) };
        let mut first = false;
        ui.in_rect("voice rename field box", inner, |ui| {
            // wait a moment for the sheet to rise before the keyboard comes up
            first = frames == 8;
            let out = crate::kit::field::Field::new(field_id, &mut text)
                .style(TextStyle::new(17.0))
                .hint(crate::i18n::tr("home_enter_name"))
                .focus(frames >= 8 && frames < 14)
                .caret_at_end(true)
                .width(inner.width())
                .min_height(54.0)
                .centered()
                .show(ui);
            if out.enter {
                answer = Some(true);
            }
        });
        if first {
            crate::kit::field::set_selection(ui.ctx, field_id, 0, text.len());
        }
        if text.chars().count() > 120 {
            text = text.chars().take(120).collect();
        }
        ui.space(6.0);
        let each = (width - 10.0) / 2.0;
        ui.spacing = 10.0;
        ui.horizontal(|ui| {
            if ui.add(Button::new(crate::i18n::tr("common_cancel")).width(each)).clicked {
                answer = Some(false);
            }
            if ui.add(Button::new(crate::i18n::tr("common_save")).prominent().width(each)).clicked {
                answer = Some(true);
            }
        });
    });
    if answer == Some(true)
        && let Some(v) = data.voices.iter_mut().find(|v| v.id == id)
    {
        v.title = text.trim().to_string();
        ctx.haptic(Feel::Confirm);
    }
    if answer.is_some() || !open {
        ctx.set(Id::new("voice rename"), (None::<crate::mock::VoiceId>, String::new()));
    } else {
        ctx.set(Id::new("voice rename"), (Some(id), text));
        ctx.set(Id::new("voice rename frames"), frames + 1);
        ctx.request_repaint();
    }
}
