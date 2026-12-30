//! The two pages of the desk: Today (a greeting and three cards) and the
//! Thought of the day (a deck of notes to swipe through).

use crate::i18n::tr;
use crate::screens::photo_editor::thumb::{self, Thumb};
use rust_glass::geometry::smoothstep;
use rust_glass::motion;
use rust_glass::prelude::*;
use rust_glass::widgets::press::flat_press;

use super::cards::{self, RADIUS};
use super::model::Card;
use super::{State, dock};
use crate::kit::fonts::Face;
use crate::kit::glyphs::{self, Glyph};
use crate::kit::text::{backdrop_dark, hero_text, shaded_text};
use crate::kit::tone::{self, Tone};
use crate::kit::{chips, clean};
use crate::mock::{Category, Data, NoteId, Stamp, VoiceId, now_hour};
use crate::shell::{Nav, Route};

/// Space at both sides of a page.
const MARGIN: f32 = 20.0;
/// Height of the room reserved at the foot for the dock.
const DOCK_CLEARANCE: f32 = 120.0;

/// What the pages remember.
pub struct Pages {
    /// The name dialog of Today is open, and what is typed in it.
    name_open: bool,
    name_draft: String,
    /// The shelf of the thoughts page: 0 Text, 1 Images, 2 Audios.
    shelf: usize,
    /// Which note is at the front of the deck.
    front: usize,
    /// How far the front card is dragged sideways, and whether it is held.
    drag_x: f32,
    thrown: Option<f32>,
}

impl Default for Pages {
    fn default() -> Self {
        Self { name_open: false, name_draft: String::new(), shelf: 0, front: 0, drag_x: 0.0, thrown: None }
    }
}

/// The ink of text straight on the wallpaper.
fn ink(ui: &mut Ui) -> (Color, bool) {
    let dark = backdrop_dark(ui.ctx);
    if clean::on(ui.ctx) {
        return (tone::ink(dark), dark);
    }
    (if dark { Color::gray(0.97) } else { Color::gray(0.04) }, dark)
}

/// The row at the top: the left control, and the menu at the right. Returns
/// `true` when the left control was tapped.
fn top_row(ui: &mut Ui, back_button: bool, menu: impl FnOnce(&mut Ui) -> bool) -> bool {
    let w = ui.available_width();
    let rect = ui.allocate(vec2(w, 50.0));
    let h = ui.ctx.theme.control_height;
    let mut tapped = false;
    if back_button {
        ui.in_rect(
            "page back",
            Rect::from_min_size(vec2(rect.min.x, rect.center().y - h * 0.5), Vec2::splat(h)),
            |ui| {
                tapped = ui.add(Button::icon_only(Icon::ChevronLeft).back_beat()).clicked();
            },
        );
    } else {
        // The mark: tap it to go back to the desk.
        let r = ui.interact(
            ui.make_id("page mark"),
            Rect::from_min_size(rect.min, vec2(70.0, 50.0)),
            Sense::Click,
        );
        let s = flat_press(ui.ctx, &r);
        let on_dark = backdrop_dark(ui.ctx);
        let c = if clean::on(ui.ctx) {
            tone::ink(on_dark)
        } else if on_dark {
            Color::gray(0.97)
        } else {
            Color::WHITE
        };
        glyphs::draw(ui, vec2(rect.min.x + 34.0, rect.center().y), 44.0 * s, Glyph::Mark, c);
        tapped = r.clicked;
    }
    ui.in_rect(
        "page menu",
        Rect::from_min_size(vec2(rect.max.x - h - 2.0, rect.center().y - h * 0.5), Vec2::splat(h)),
        |ui| {
            let mut close = false;
            let b = crate::kit::header::dots_menu(ui, 236.0, |ui| close = menu(ui));
            if close {
                ui.ctx.set_popup(b.id, false);
            }
        },
    );
    tapped
}

/// Centered text on the wallpaper, wrapped to the page.
fn centered(ui: &mut Ui, text: &str, size: f32, weight: Weight, fade: f32) -> Rect {
    let w = ui.available_width();
    let (c, dark) = ink(ui);
    let l =
        ui.layout_text(text, &TextStyle::new(size).weight(weight).wrap(w - 16.0).align(TextAlign::Center));
    let r = ui.allocate(vec2(w, l.size.y));
    if size >= 28.0 {
        // The greeting is a hero title: white over its soft shade.
        hero_text(ui, vec2(r.min.x + 8.0, r.min.y), &l, fade);
    } else {
        shaded_text(ui, vec2(r.min.x + 8.0, r.min.y), &l, c.fade(fade), dark);
    }
    r
}

// ------------------------------------------------------------ Today

/// The greeting for the hour.
fn greeting(hour: u32) -> &'static str {
    match hour {
        5..=11 => tr("today_morning"),
        12..=16 => tr("today_afternoon"),
        17..=21 => tr("today_evening"),
        _ => tr("today_night"),
    }
}

pub fn today(state: &mut State, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data) {
    let trash_label = match data.backend.recently_deleted().len() {
        0 => tr("whatsnew_f_deleted").to_string(),
        n => format!("Recently Deleted ({n})"),
    };
    let page = Rect { min: vec2(area.min.x, ctx.screen.min.y), max: vec2(area.max.x, ctx.screen.max.y) };
    let top = area.min.y - ctx.screen.min.y;
    let bottom = ctx.screen.max.y - area.max.y;
    let mut go: Option<Route> = None;
    let mut leave = false;
    region(ctx, "today", page, |ui| {
        let scroll = ScrollArea::new().id("today").insets(0.0, DOCK_CLEARANCE + bottom).hide_bars();
        scroll.fade(top + 16.0, bottom + 72.0).show(ui, |ui| {
            ui.spacing = 0.0;
            ui.space(top + 8.0);
            ui.padded(vec2(MARGIN, 0.0), |ui| {
                if top_row(ui, false, |ui| {
                    let mut close = false;
                    if ui.add(MenuItem::new(crate::i18n::tr("thought_title")).icon(Icon::Star)).clicked() {
                        go = Some(Route::Thoughts);
                        close = true;
                    }
                    if ui.add(MenuItem::new(crate::i18n::tr("home_tab_files")).icon(Icon::Folder)).clicked() {
                        go = Some(Route::Files);
                        leave = true;
                        close = true;
                    }
                    if ui.add(MenuItem::new(crate::i18n::tr("home_tab_tools")).icon(Icon::Sliders)).clicked() {
                        go = Some(Route::Tools);
                        leave = true;
                        close = true;
                    }
                    if ui.add(MenuItem::new(crate::i18n::tr("home_settings")).icon(Icon::Gear)).clicked() {
                        go = Some(Route::Settings);
                        close = true;
                    }
                    if ui.add(MenuItem::new(&trash_label).icon(Icon::Trash)).clicked() {
                        crate::screens::files::open_trash(ui.ctx);
                        close = true;
                    }
                    close
                }) {
                    nav.back();
                }
                today_body(state, ui, nav, data);
            });
        });
    });
    // The name dialog.
    name_dialog(&mut state.pages, ctx, data);
    if let Some(r) = go {
        if leave {
            nav.home();
        }
        nav.push(r);
    }
    dock::show(&mut state.dock, ctx, area, nav, data);
}

fn name_dialog(pages: &mut Pages, ctx: &mut Context, data: &mut Data) {
    let mut open = pages.name_open;
    let mut done = false;
    let mut cancel = false;
    let mut draft = std::mem::take(&mut pages.name_draft);
    modal(ctx, Id::new("today name"), &mut open, 300.0, |ui| {
        ui.heading(crate::i18n::tr("common_your_name"));
        ui.secondary(tr("settings_your_name_hint"));
        ui.space(8.0);
        ui.text_edit(&mut draft, tr("common_your_name"));
        ui.space(10.0);
        ui.horizontal(|ui| {
            if ui.button(tr("common_cancel")).clicked() {
                cancel = true;
            }
            if ui.prominent_button(tr("common_done")).clicked() {
                done = true;
            }
        });
    });
    if done {
        data.owner_name = draft.trim().to_string();
    }
    if done || cancel {
        open = false;
    }
    pages.name_open = open;
    pages.name_draft = draft;
}

/// The words of the open to-dos, the newest list's first.
fn open_todos(data: &Data) -> Vec<String> {
    let mut lists: Vec<_> = data.todos.iter().collect();
    lists.sort_by_key(|l| std::cmp::Reverse(l.updated));
    lists
        .iter()
        .flat_map(|l| l.items.iter())
        .filter(|i| !i.done && !i.text.trim().is_empty())
        .map(|i| i.text.clone())
        .collect()
}

/// A flat panel of the Clean Today: its lines one under the other. Returns
/// `true` when it was tapped.
fn panel(ui: &mut Ui, key: &str, lines: &[(&str, TextStyle, Color)]) -> bool {
    let width = ui.available_width();
    let layouts: Vec<_> = lines
        .iter()
        .filter(|(text, _, _)| !text.is_empty())
        .map(|(text, style, color)| (ui.layout_text(text, &style.wrap(width - 32.0)), *color))
        .collect();
    let height = 32.0 + layouts.iter().map(|(l, _)| l.size.y).sum::<f32>();
    let rect = ui.allocate(vec2(width, height));
    let id = ui.make_id(key);
    let hit = ui.interact(id, rect, Sense::Click);
    let s = flat_press(ui.ctx, &hit);
    let paper = tone::paper(ui.ctx.theme.dark);
    let shown = rect.scale_from_center(s, s);
    ui.painter().fill(shown, 16.0, paper);
    let mut y = shown.min.y + 16.0;
    for (layout, color) in &layouts {
        ui.painter().text(vec2(shown.min.x + 16.0, y), layout, *color);
        y += layout.size.y;
    }
    if let Some(node) = ui.access(id, rust_glass::accessibility::Role::Button, rect) {
        node.label(lines.first().map_or("", |l| l.0));
    }
    hit.clicked
}

/// Today in the Clean appearance, as the Kotlin app's: the name and the
/// greeting at the left, then a column of flat panels.
fn today_clean(state: &mut State, ui: &mut Ui, nav: &mut Nav, data: &mut Data) {
    let width = ui.available_width();
    let dark = ui.ctx.theme.dark;
    let (ink, soft) = (tone::ink(dark), tone::ink_soft(dark));
    ui.space(30.0);
    let name = if data.owner_name.is_empty() {
        tr("settings_your_name").to_string()
    } else {
        data.owner_name.clone()
    };
    let l = ui.layout_text(&name, &Face::Outfit(500).at(13.0).truncate(width));
    let r = ui.allocate(vec2(width, l.size.y + 16.0));
    let hit = ui.interact(
        ui.make_id("today name"),
        Rect::from_min_size(r.min, vec2(l.size.x + 16.0, r.height())),
        Sense::Click,
    );
    let pressed = flat_press(ui.ctx, &hit);
    ui.painter().text(r.min + vec2(0.0, 8.0), &l, soft.fade(pressed));
    if hit.clicked {
        state.pages.name_draft = data.owner_name.clone();
        state.pages.name_open = true;
    }
    ui.space(12.0);
    let hello =
        ui.layout_text(greeting(now_hour()), &Face::Outfit(600).at(42.0).wrap(width).line_height(46.0 / 42.0));
    let r = ui.allocate(vec2(width, hello.size.y));
    ui.painter().text(r.min, &hello, ink);
    ui.space(12.0);

    let title = Face::Outfit(700).at(18.0).line_height(22.0 / 18.0);
    let body = Face::Outfit(400).at(15.0).line_height(22.0 / 15.0);
    let thought = crate::mock::thought_for_day(Stamp::now().epoch_day());
    let words = format!("{} {}", thought.quote, thought.reflection).replace("**", "");
    if panel(ui, "today thought", &[(tr("thought_title"), title, ink), (&words, body, soft)]) {
        nav.push(Route::Thoughts);
    }
    ui.space(12.0);

    // The pictures: one row.
    let rect = ui.allocate(vec2(width, 52.0));
    let id = ui.make_id("today picture");
    let hit = ui.interact(id, rect, Sense::Click);
    let s = flat_press(ui.ctx, &hit);
    let shown = rect.scale_from_center(s, s);
    let label = ui.layout_text(tr("desk_highlights"), &Face::Outfit(600).at(15.0).truncate(width - 84.0));
    {
        let mut p = ui.painter();
        p.fill(shown, 16.0, tone::paper(dark));
        let blob = Rect::from_min_size(vec2(shown.min.x + 18.0, shown.center().y - 17.0), Vec2::splat(34.0));
        p.fill(blob, 11.0, chips::CLEAN_CHOSEN.alpha(if dark { 0.26 } else { 0.16 }));
        p.icon(blob.center(), 19.0, Icon::Photo, chips::CLEAN_CHOSEN);
        p.text(vec2(blob.max.x + 14.0, shown.center().y - label.size.y * 0.5), &label, ink);
    }
    if let Some(node) = ui.access(id, rust_glass::accessibility::Role::Button, rect) {
        node.label(tr("desk_highlights"));
    }
    if hit.clicked {
        data.desk_shelf = Some(Category::Images);
        nav.back();
    }
    ui.space(12.0);

    let open = open_todos(data);
    let date = Stamp::now().short_date();
    let left = if open.is_empty() {
        tr("today_all_done").to_string()
    } else {
        format!("{} to-dos left", open.len())
    };
    let next = open.first().map_or("", String::as_str);
    if panel(ui, "today date", &[(&date, title, ink), (&left, body, soft), (next, body, ink)]) {
        if !open.is_empty() {
            data.desk_shelf = Some(Category::Todo);
        }
        nav.back();
    }
}

fn today_body(state: &mut State, ui: &mut Ui, nav: &mut Nav, data: &mut Data) {
    if clean::on(ui.ctx) {
        today_clean(state, ui, nav, data);
        return;
    }
    let width = ui.available_width();
    let (c, dark) = ink(ui);
    // The name, then the greeting.
    ui.space(34.0);
    let name =
        if data.owner_name.is_empty() { tr("common_your_name").to_string() } else { data.owner_name.to_uppercase() };
    let l = ui.layout_text(&name, &TextStyle::new(15.0).weight(Weight::Light));
    let r = ui.allocate(vec2(width, l.size.y + 12.0));
    let hit = ui.interact(
        ui.make_id("today name"),
        Rect::from_center_size(r.center(), vec2(l.size.x + 40.0, r.height() + 8.0)),
        Sense::Click,
    );
    let sink = flat_press(ui.ctx, &hit);
    let fade = if data.owner_name.is_empty() { 0.55 } else { 0.9 };
    shaded_text(
        ui,
        vec2(r.center().x - l.size.x * 0.5, r.center().y - l.size.y * 0.5),
        &l,
        c.fade(fade * sink),
        dark,
    );
    if hit.clicked {
        state.pages.name_draft = data.owner_name.clone();
        state.pages.name_open = true;
    }
    ui.space(6.0);
    centered(ui, greeting(now_hour()), 56.0, Weight::Medium, 0.62);
    ui.space(26.0);

    // Three cards: the thought, the picture, the day.
    let gap = 16.0;
    let col = (width - gap) / 2.0;
    let area = ui.allocate(vec2(width, 560.0));
    let thought = Rect::from_min_size(area.min + vec2(0.0, 0.0), vec2(col, col * 0.98));
    let picture = Rect::from_min_size(area.min + vec2(col + gap, col * 0.30), vec2(col, col * 1.22));
    let date = Rect::from_min_size(area.min + vec2(col * 0.18, col * 1.12), vec2(col * 1.05, col * 0.98));
    thought_card(ui, thought, data, nav);
    picture_card(ui, state, picture, data, nav);
    date_card(ui, state, date, data, nav);
}

fn thought_card(ui: &mut Ui, rect: Rect, _data: &Data, nav: &mut Nav) {
    let hit = ui.interact(ui.make_id("today thought"), rect, Sense::Click);
    let s = flat_press(ui.ctx, &hit);
    let rect = rect.scale_from_center(s, s);
    let solid = ui.ctx.theme.reduce_transparency;
    let dark = ui.ctx.theme.dark;
    let fill =
        if dark { Color::gray(0.13).alpha(0.88) } else { Color::white(if solid { 1.0 } else { 0.86 }) };
    let accent = ui.ctx.theme.accent;
    let (soft, faint) = {
        let s = Surface::Content { dark };
        (s.text_color(), s.tertiary_color())
    };
    ui.painter().shadow(rect.translate(vec2(0.0, 4.0)), RADIUS, 14.0, Color::black(0.10));
    ui.painter().fill(rect, RADIUS * 0.85, fill);
    let x = rect.min.x + 16.0;
    let inner = rect.width() - 30.0;
    let title =
        ui.layout_text(tr("seed_note_title"), &TextStyle::new(14.0).weight(Weight::Medium).truncate(inner));
    let today = ui.layout_text(&Stamp::now().short_date(), &TextStyle::new(10.5).truncate(inner));
    let thought = crate::mock::thought_for_day(Stamp::now().epoch_day());
    let text = format!("{} {}", thought.quote, thought.reflection).replace("**", "");
    let body = ui.layout_text(&text, &TextStyle::new(12.0).wrap(inner).max_lines(5));
    let mut p = ui.painter();
    p.text(vec2(x, rect.min.y + 16.0), &title, accent);
    p.text(vec2(x, rect.min.y + 16.0 + title.size.y + 2.0), &today, faint);
    p.text(vec2(x, rect.min.y + 16.0 + title.size.y + today.size.y + 12.0), &body, soft);
    if hit.clicked {
        nav.push(Route::Thoughts);
    }
}

fn picture_card(ui: &mut Ui, _state: &mut State, rect: Rect, data: &mut Data, nav: &mut Nav) {
    let hit = ui.interact(ui.make_id("today picture"), rect, Sense::Click);
    let s = flat_press(ui.ctx, &hit);
    let rect = rect.scale_from_center(s, s);
    let newest = data.notes.iter().filter(|n| !n.pictures.is_empty()).min_by_key(|n| n.updated);
    let seed = newest.and_then(|n| n.pictures.first()).and_then(|p| data.photo(*p)).map_or(7, |p| p.seed);
    let date = newest.map_or(Stamp::now().short_date(), |n| n.updated.short_date());
    {
        let mut p = ui.painter();
        p.shadow(rect.translate(vec2(0.0, 4.0)), RADIUS, 12.0, Color::black(0.14));
        let h = (seed as f32 * 0.137).fract();
        p.gradient(
            rect,
            RADIUS,
            Color::from_hsv(h, 0.42, 0.97),
            Color::from_hsv((h + 0.14).fract(), 0.6, 0.86),
            vec2(0.7, 1.0),
        );
        p.gradient(
            Rect::from_min_size(rect.min, vec2(rect.width(), 80.0)),
            RADIUS,
            Color::black(0.30),
            Color::black(0.0),
            vec2(0.0, 1.0),
        );
    }
    let t = ui.layout_text(tr("photo_highlights"), &TextStyle::new(14.0).weight(Weight::Medium));
    let d = ui.layout_text(&date, &TextStyle::new(11.0).weight(Weight::Medium));
    let mut p = ui.painter();
    p.text(rect.min + vec2(18.0, 18.0), &t, Color::WHITE);
    p.text(rect.min + vec2(18.0, 18.0 + t.size.y + 2.0), &d, Color::white(0.9));
    if hit.clicked {
        data.desk_shelf = Some(Category::Images);
        nav.back();
    }
}

fn date_card(ui: &mut Ui, _state: &mut State, rect: Rect, data: &mut Data, nav: &mut Nav) {
    let hit = ui.interact(ui.make_id("today date"), rect, Sense::Click);
    let s = flat_press(ui.ctx, &hit);
    let rect = rect.scale_from_center(s, s);
    let dark = ui.ctx.theme.dark;
    let solid = ui.ctx.theme.reduce_transparency;
    let fill = if dark { Color::gray(0.13).alpha(0.88) } else { Color::white(if solid { 1.0 } else { 0.8 }) };
    let accent = ui.ctx.theme.accent;
    let surface = Surface::Content { dark };
    let open = open_todos(data);
    ui.painter().shadow(rect.translate(vec2(0.0, 3.0)), RADIUS, 10.0, Color::black(0.10));
    ui.painter().fill(rect, RADIUS, fill);
    let x = rect.min.x + 18.0;
    let inner = rect.width() - 30.0;
    let week =
        ui.layout_text(Stamp::now().weekday(), &TextStyle::new(24.0).weight(Weight::Bold).truncate(inner));
    let day =
        ui.layout_text(&Stamp::now().month_day(), &TextStyle::new(22.0).weight(Weight::Light).truncate(inner));
    let left = if open.is_empty() {
        tr("today_all_done").to_string()
    } else {
        format!("{} to-dos left", open.len())
    };
    let left = ui.layout_text(&left, &TextStyle::new(13.0).weight(Weight::Medium).truncate(inner));
    let next = ui.layout_text(open.first().map_or("", String::as_str), &TextStyle::new(12.0).truncate(inner));
    let overview = ui.layout_text(tr("today_overview"), &TextStyle::new(11.5).truncate(inner));
    let mut y = rect.min.y + 14.0;
    let mut p = ui.painter();
    p.text(vec2(x, y), &week, surface.text_color());
    y += week.size.y;
    p.text(vec2(x, y), &day, surface.secondary_color());
    y += day.size.y + 12.0;
    p.text(vec2(x, y), &left, accent);
    y += left.size.y + 3.0;
    p.text(vec2(x, y), &next, surface.text_color());
    p.text(vec2(x, rect.max.y - 14.0 - overview.size.y), &overview, surface.tertiary_color());
    if hit.clicked {
        if !open.is_empty() {
            data.desk_shelf = Some(Category::Todo);
        }
        nav.back();
    }
}

// ------------------------------------------------------------ Thoughts

/// One entry of the deck.
#[derive(Clone, Copy, PartialEq)]
enum Entry {
    Note(NoteId),
    Voice(VoiceId),
}

fn deck_entries(data: &Data, shelf: usize) -> Vec<Entry> {
    match shelf {
        0 => {
            let mut notes: Vec<_> = data
                .notes
                .iter()
                .filter(|n| !n.body.trim().is_empty() || !n.title.trim().is_empty())
                .collect();
            notes.sort_by_key(|n| (!n.thought, std::cmp::Reverse(n.updated)));
            notes.iter().map(|n| Entry::Note(n.id)).collect()
        }
        1 => {
            let mut notes: Vec<_> = data.notes.iter().filter(|n| !n.pictures.is_empty()).collect();
            notes.sort_by_key(|n| (!n.thought, std::cmp::Reverse(n.updated)));
            notes.iter().map(|n| Entry::Note(n.id)).collect()
        }
        _ => {
            let mut v: Vec<_> = data.voices.iter().collect();
            v.sort_by_key(|n| std::cmp::Reverse(n.updated));
            v.iter().map(|n| Entry::Voice(n.id)).collect()
        }
    }
}

/// The first line, or the first sentence of a single paragraph, and the rest.
fn lead_and_rest(body: &str) -> (String, String) {
    let lines: Vec<&str> =
        body.lines().map(|l| l.trim().trim_start_matches("# ")).filter(|l| !l.is_empty()).collect();
    match lines.as_slice() {
        [] => (String::new(), String::new()),
        [one] => match one.find(". ") {
            Some(i) => (one[..=i].replace("**", ""), one[i + 2..].replace("**", "")),
            None => (one.replace("**", ""), String::new()),
        },
        [first, rest @ ..] => (first.replace("**", ""), rest.join("\n").replace("**", "")),
    }
}

pub fn thoughts(state: &mut State, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data) {
    let trash_label = match data.backend.recently_deleted().len() {
        0 => tr("whatsnew_f_deleted").to_string(),
        n => format!("Recently Deleted ({n})"),
    };
    let page = Rect { min: vec2(area.min.x, ctx.screen.min.y), max: vec2(area.max.x, ctx.screen.max.y) };
    let top = area.min.y - ctx.screen.min.y;
    let bottom = ctx.screen.max.y - area.max.y;
    let mut go: Option<Route> = None;
    let mut record = false;
    let mut back = false;
    region(ctx, "thoughts", page, |ui| {
        let scroll = ScrollArea::new().id("thoughts").insets(0.0, DOCK_CLEARANCE + bottom).hide_bars();
        scroll.fade(top + 16.0, bottom + 72.0).show(ui, |ui| {
            ui.spacing = 0.0;
            ui.space(top + 8.0);
            ui.padded(vec2(MARGIN, 0.0), |ui| {
                back = top_row(ui, true, |ui| {
                    let mut close = false;
                    if ui.add(MenuItem::new(crate::i18n::tr("create_note")).icon(Icon::Pencil)).clicked() {
                        let id = data.new_note();
                        go = Some(Route::Note(id));
                        close = true;
                    }
                    if ui.add(MenuItem::new(crate::i18n::tr("create_voice")).icon(Icon::Music)).clicked() {
                        record = true;
                        close = true;
                    }
                    if ui.add(MenuItem::new(crate::i18n::tr("common_today")).icon(Icon::Sun)).clicked() {
                        go = Some(Route::Today);
                        close = true;
                    }
                    if ui.add(MenuItem::new(crate::i18n::tr("home_settings")).icon(Icon::Gear)).clicked() {
                        go = Some(Route::Settings);
                        close = true;
                    }
                    if ui.add(MenuItem::new(&trash_label).icon(Icon::Trash)).clicked() {
                        crate::screens::files::open_trash(ui.ctx);
                        close = true;
                    }
                    close
                });
                // On a tablet or desktop the page stays a centred column; a phone has no room to spare.
                let side = ((ui.available_width() - 640.0) * 0.5).max(0.0);
                ui.padded(vec2(side, 0.0), |ui| {
                ui.space(36.0);
                centered(
                    ui,
                    "Thought of
the day",
                    44.0,
                    Weight::Medium,
                    1.0,
                );
                ui.space(18.0);
                ui.horizontal_centered(|ui| {
                    ui.spacing = 10.0;
                    for (i, label) in [tr("toolbar_tool_text"), tr("desk_filter_images"), tr("thoughts_audios")].iter().enumerate() {
                        let id = ui.make_id(("thought shelf", i));
                        let r = crate::kit::chips::add(ui, id, label, state.pages.shelf == i, false);
                        if r.clicked && state.pages.shelf != i {
                            state.pages.shelf = i;
                            state.pages.front = 0;
                            state.pages.drag_x = 0.0;
                        }
                    }
                });
                ui.space(26.0);
                deck(&mut state.pages, ui, nav, data);
                ui.space(18.0);
                create_new(&mut state.pages, ui, nav, data, &mut record);
                ui.space(10.0);
                });
            });
        });
    });
    if let Some(r) = go {
        nav.push(r);
    }
    if back {
        nav.back();
    }
    let _ = record;
    // The dock only shows while a recording runs here.
    if state.dock.is_recording() {
        dock::show(&mut state.dock, ctx, area, nav, data);
    }
}

fn create_new(pages: &mut Pages, ui: &mut Ui, nav: &mut Nav, data: &mut Data, record: &mut bool) {
    ui.horizontal_centered(|ui| {
        if ui.add(Button::new(crate::i18n::tr("thoughts_create_new")).icon(Icon::Plus).large()).clicked() {
            match pages.shelf {
                0 | 1 => {
                    let id = data.new_note();
                    nav.push(Route::Note(id));
                }
                _ => *record = true,
            }
        }
    });
}

/// The stack of up to three cards, the first of them movable.
fn deck(pages: &mut Pages, ui: &mut Ui, nav: &mut Nav, data: &mut Data) {
    let entries = deck_entries(data, pages.shelf);
    let width = ui.available_width();
    if entries.is_empty() {
        ui.space(20.0);
        let (c, dark) = ink(ui);
        let l = ui.layout_text(
            tr("thoughts_empty"),
            &TextStyle::new(14.0).wrap(width - 40.0).align(TextAlign::Center),
        );
        let r = ui.allocate(vec2(width, l.size.y + 40.0));
        shaded_text(ui, vec2(r.min.x + 20.0, r.min.y + 20.0), &l, c.fade(0.7), dark);
        return;
    }
    let n = entries.len();
    pages.front %= n;
    let shown = n.min(3);
    let card_w = width - 36.0;
    // The front card decides the height of the deck.
    let front = entries[pages.front];
    let front_h = front_height(ui, data, front, card_w);
    let lift = 30.0;
    let height = ui.ctx.animate(Id::new("thought deck height"), front_h, Tuning::new(0.3, 1.0));
    let area = ui.allocate(vec2(width, height + lift * 2.0 + 8.0));
    let motion = ui.ctx.motion();
    let _ = motion;
    let depth_tuning = motion::spring(0.9, 420.0);
    // Back to front.
    for d in (0..shown).rev() {
        let entry = entries[(pages.front + d) % n];
        let key = match entry {
            Entry::Note(i) => ("thought", i.0, 0),
            Entry::Voice(i) => ("thought", i.0, 1),
        };
        let id = ui.make_id(key);
        let depth = ui.ctx.animate(id.with("depth"), d as f32, depth_tuning);
        let lift_now = if depth <= 1.0 { lift * depth } else { lift + 22.0 * (depth - 1.0) };
        let scale = if depth <= 1.0 { 1.0 - 0.137 * depth } else { 0.863 - 0.166 * (depth - 1.0) };
        let w = card_w * scale;
        let x = area.center().x - w * 0.5;
        let top = area.min.y + lift * 2.0 - lift_now;
        let rect = Rect::from_min_size(vec2(x, top), vec2(w, height));
        if d == 0 {
            front_card(pages, ui, rect, entry, data, nav, id);
        } else {
            let dark = ui.ctx.theme.dark;
            // Cream for the second card, pink for the third.
            let tint = if depth <= 1.0 {
                Color::YELLOW.lerp(Color::WHITE, 0.88)
            } else {
                Color::PINK.lerp(Color::WHITE, 0.88)
            };
            let mut base = if dark { Color::gray(0.16) } else { Color::white(0.9) };
            let mut tint = tint;
            let flat = clean::on(ui.ctx);
            if flat {
                (base, tint) = (tone::paper(dark), tone::canvas(dark));
            }
            let alpha = (0.62 * depth).min(0.8);
            let mut p = ui.painter();
            if !flat {
                p.shadow(rect.translate(vec2(0.0, 3.0)), RADIUS * 0.9, 10.0, Color::black(0.08));
            }
            p.fill(rect, RADIUS * 0.9, base);
            p.fill(rect, RADIUS * 0.9, tint.alpha(alpha));
        }
    }
}

fn front_height(ui: &mut Ui, data: &Data, entry: Entry, w: f32) -> f32 {
    match entry {
        Entry::Voice(_) => 92.0,
        Entry::Note(id) => {
            let Some(n) = data.note(id) else { return 200.0 };
            let inner = w - 40.0;
            let name = ui.layout_text(
                &n.display_title(),
                &TextStyle::new(15.0).weight(Weight::Semibold).truncate(inner - 60.0),
            );
            let (lead, rest) = lead_and_rest(&n.body);
            let mut h = 24.0 + name.size.y + 4.0 + 14.0 + 14.0;
            if !lead.is_empty() {
                h +=
                    ui.layout_text(
                        &lead,
                        &TextStyle::new(21.0).weight(Weight::Semibold).wrap(inner).max_lines(3),
                    )
                    .size
                    .y + 10.0;
            }
            if !rest.is_empty() {
                h += ui.layout_text(&rest, &TextStyle::new(14.0).wrap(inner).max_lines(5)).size.y + 10.0;
            }
            if !n.pictures.is_empty() {
                h += 118.0 + 12.0;
            }
            (h + 20.0).max(210.0)
        }
    }
}

/// The card on top: it follows a finger sideways and is thrown to the back.
fn front_card(
    pages: &mut Pages,
    ui: &mut Ui,
    rect: Rect,
    entry: Entry,
    data: &mut Data,
    nav: &mut Nav,
    id: Id,
) {
    let n_entries = deck_entries(data, pages.shelf).len();
    let drag = ui.interact(
        id.with("front"),
        rect.translate(vec2(pages.drag_x, 0.0)),
        if n_entries > 1 { Sense::Drag } else { Sense::Click },
    );
    if n_entries > 1 {
        // Up or down on a touch screen still scrolls the page.
        ui.ctx.drags_sideways(drag.id);
    }
    let width = rect.width();
    let dt = ui.ctx.dt;
    if drag.held && pages.thrown.is_none() {
        pages.drag_x += drag.delta.x;
        ui.ctx.request_repaint();
    } else if let Some(dir) = pages.thrown {
        // Thrown: it goes on to the side and turns back behind the deck.
        let target = dir * width * 1.15;
        pages.drag_x += (target - pages.drag_x) * (1.0 - (-dt * 12.0).exp());
        ui.ctx.request_repaint();
        if (pages.drag_x - target).abs() < 6.0 {
            pages.thrown = None;
            pages.drag_x = 0.0;
            pages.front = (pages.front + 1) % n_entries.max(1);
            ui.ctx.haptic(Feel::Tick);
        }
    } else if drag.released || !drag.held {
        if pages.drag_x.abs() > width * 0.25 {
            pages.thrown = Some(pages.drag_x.signum());
        } else if pages.drag_x.abs() > 0.5 {
            pages.drag_x += (0.0 - pages.drag_x) * (1.0 - (-dt * 14.0).exp());
            ui.ctx.request_repaint();
        } else {
            pages.drag_x = 0.0;
        }
    }
    let s = if n_entries > 1 { 1.0 } else { flat_press(ui.ctx, &drag) };
    let moved = rect.translate(vec2(pages.drag_x, 0.0)).scale_from_center(s, s);
    // It fades a little as it leaves.
    let leave = smoothstep(0.4, 1.1, (pages.drag_x.abs() / width).min(1.2));
    let old = ui.opacity;
    ui.opacity = old * (1.0 - 0.6 * leave);
    match entry {
        Entry::Voice(v) => {
            cards::draw(ui, data, Card::Voice(v), moved, 0, None, true);
            if drag.clicked && pages.drag_x.abs() < 4.0 {
                cards::toggle_inline(v);
            }
        }
        Entry::Note(note) => {
            note_card(ui, data, note, moved, nav, drag.clicked && pages.drag_x.abs() < 4.0);
        }
    }
    ui.opacity = old;
}

fn note_card(ui: &mut Ui, data: &Data, id: NoteId, rect: Rect, nav: &mut Nav, tapped: bool) {
    let Some(n) = data.note(id) else { return };
    let dark = ui.ctx.theme.dark;
    let solid = ui.ctx.theme.reduce_transparency;
    let _ = solid;
    let flat = clean::on(ui.ctx);
    let surface = Surface::Content { dark };
    // The card's paper, its ink, the date's ink and the leading line's.
    let (fill, strong, soft, accent) = if flat {
        (tone::paper(dark), tone::ink(dark), tone::ink_soft(dark), Tone::Paper.card(dark).accent)
    } else {
        let fill = if dark { Color::gray(0.13) } else { Color::WHITE };
        (fill, surface.text_color(), surface.secondary_color(), ui.ctx.theme.accent)
    };
    if !flat {
        ui.painter().shadow(rect.translate(vec2(0.0, 5.0)), RADIUS, 16.0, Color::black(0.12));
    }
    ui.painter().fill(rect, RADIUS, fill);
    let x = rect.min.x + 20.0;
    let inner = rect.width() - 40.0;
    let name = ui.layout_text(
        &n.display_title(),
        &TextStyle::new(15.0).weight(Weight::Semibold).truncate(inner - 60.0),
    );
    let date = ui.layout_text(&n.updated.date_time(), &TextStyle::new(11.0).truncate(inner));
    let (lead, rest) = lead_and_rest(&n.body);
    let mut y = rect.min.y + 22.0;
    {
        let mut p = ui.painter();
        p.text(vec2(x, y), &name, strong);
        y += name.size.y + 4.0;
        p.text(vec2(x, y), &date, soft);
        y += date.size.y + 14.0;
    }
    if !lead.is_empty() {
        let l =
            ui.layout_text(&lead, &TextStyle::new(21.0).weight(Weight::Semibold).wrap(inner).max_lines(3));
        ui.painter().text(vec2(x, y), &l, accent);
        y += l.size.y + 10.0;
    }
    if !rest.is_empty() {
        let l = ui.layout_text(&rest, &TextStyle::new(14.0).wrap(inner).max_lines(5));
        ui.painter().text(vec2(x, y), &l, strong);
        y += l.size.y + 10.0;
    }
    if !n.pictures.is_empty() {
        y += 2.0;
        let pics: Vec<Thumb> =
            n.pictures.iter().take(2).filter_map(|p| data.photo(*p)).map(|p| Thumb::of(data, p)).collect();
        // The picture itself; the colours only stand in for a sample with no file.
        let drawn: Vec<_> = pics.iter().map(|t| thumb::prepare(ui.ctx, t)).collect();
        let total = inner - 14.0 * (pics.len().saturating_sub(1)) as f32;
        let weights: Vec<f32> = if pics.len() == 2 { vec![226.0, 136.0] } else { vec![1.0] };
        let sum: f32 = weights.iter().sum();
        let mut px = x;
        let mut p = ui.painter();
        for ((pic, image), wgt) in pics.iter().zip(&drawn).zip(&weights) {
            let w = total * wgt / sum;
            if let Some((image, ratio)) = *image {
                // Cover the slot, cropping the longer side.
                let slot = w / 118.0;
                let (du, dv) = if ratio > slot { (slot / ratio, 1.0) } else { (1.0, ratio / slot) };
                let uv = rust_glass::rect((1.0 - du) * 0.5, (1.0 - dv) * 0.5, du, dv);
                p.image(Rect::from_min_size(vec2(px, y), vec2(w, 118.0)), 16.0, image, uv, Color::WHITE);
                px += w + 14.0;
                continue;
            }
            let h = (pic.seed as f32 * 0.137).fract();
            p.gradient(
                Rect::from_min_size(vec2(px, y), vec2(w, 118.0)),
                16.0,
                Color::from_hsv(h, 0.42, 0.97),
                Color::from_hsv((h + 0.14).fract(), 0.6, 0.86),
                vec2(0.7, 1.0),
            );
            px += w + 14.0;
        }
    }
    // The pencil, at the 44 point touch size.
    let side = 44.0;
    let usual = std::mem::replace(&mut ui.ctx.theme.control_height, side);
    let pencil = Rect::from_min_size(vec2(rect.max.x - 16.0 - side, rect.min.y + 16.0), Vec2::splat(side));
    let button = Button::icon_only(Icon::Pencil).id(ui.make_id(("thought pencil", id.0)));
    let edit = ui.in_rect("thought pencil", pencil, |ui| ui.add(button).clicked);
    ui.ctx.theme.control_height = usual;
    if edit || tapped {
        nav.push(Route::Note(id));
    }
}
