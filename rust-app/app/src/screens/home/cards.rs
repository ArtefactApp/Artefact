//! The cards of the desk: how tall each is for a given width, and how it is
//! drawn. Glass cards are the library's glass tinted with its own named
//! colours; the plain ones use the library's card fill.

use crate::i18n::tr;
use std::rc::Rc;

use rust_glass::prelude::*;
use rust_glass::text::TextLayout;
use rust_glass::widgets::press::PressEffect;

use super::model::Card;
use crate::kit::fonts::Face;
use crate::kit::glyphs::{self, Glyph};
use crate::kit::line_icons::{self, Line};
use crate::kit::tone::{self, CardTone, Tone};
use crate::kit::clean;
use crate::mock::{Category, Data, DocKind, Document, MindMap, Note, PhotoId, Stamp, VoiceId};
use crate::screens::photo_editor::thumb::{self, Thumb};

/// Corner radius of every card.
pub const RADIUS: f32 = 26.0;
/// Space between the edge of a card and its content.
const PAD: f32 = 16.0;

/// What a tap inside a card asks the desk for.
#[derive(Clone, Copy, Debug)]
pub enum Action {
    /// Show the Files screen.
    Files,
    /// Switch the desk to a shelf.
    Shelf(Category),
    /// A line of a list was ticked: the tap is spent.
    Ticked,
}

fn style(size: f32, weight: Weight) -> TextStyle {
    TextStyle::new(size).weight(weight)
}

fn wrapped(ui: &mut Ui, text: &str, size: f32, weight: Weight, width: f32, lines: u16) -> Rc<TextLayout> {
    ui.layout_text(text, &style(size, weight).wrap(width.max(24.0)).max_lines(lines))
}

fn single(ui: &mut Ui, text: &str, size: f32, weight: Weight, width: f32) -> Rc<TextLayout> {
    ui.layout_text(text, &style(size, weight).truncate(width.max(24.0)))
}

/// One line in one of the Kotlin app's faces (see [`Face`]).
fn single_in(ui: &mut Ui, text: &str, face: Face, size: f32, width: f32) -> Rc<TextLayout> {
    ui.layout_text(text, &face.at(size).truncate(width.max(24.0)))
}

// The desk's wordmarks are the Kotlin app's branding: its faces, sizes and
// colours (ClearType.DotTitle, SerifWord and CardTitle, in the tones of
// ClearTheme.kt), light and dark.

/// A Kotlin colour by theme.
fn kotlin(ui: &Ui, light: u32, dark: u32) -> Color {
    Color::hex(if ui.ctx.theme.dark { dark } else { light })
}

/// Clean appearance: every card is the same solid paper, with the Paper
/// tone's ink and blue accent. `None` in the liquid glass look.
fn plain(ui: &mut Ui) -> Option<CardTone> {
    let dark = ui.ctx.theme.dark;
    clean::on(ui.ctx).then(|| Tone::Paper.card(dark))
}

/// The ink on a card painted on `surface`.
fn card_ink(ui: &mut Ui, surface: Surface) -> Color {
    plain(ui).map_or_else(|| surface.text_color(), |t| t.ink)
}

/// The height of a collection or folder card in Clean, a single row.
const ROW: f32 = 64.0;

/// ClearType.Title, the face of every card's title in Clean.
fn clean_title(ui: &mut Ui, text: &str, width: f32, lines: u16) -> TextStyle {
    word_fit(ui, text, Face::Outfit(700), 18.0, width, lines).line_height(22.0 / 18.0)
}

/// `text` in `face` at `size`, shrunk so its widest word fits on a line of
/// `width`, as Kotlin's WordFitText does, wrapped to `lines` lines.
fn word_fit(ui: &mut Ui, text: &str, face: Face, size: f32, width: f32, lines: u16) -> TextStyle {
    let width = width.max(24.0);
    let widest = text
        .split(char::is_whitespace)
        .filter(|w| !w.is_empty())
        .map(|w| ui.layout_text(w, &face.at(size)).size.x)
        .fold(0.0, f32::max);
    let scale = if widest <= width { 1.0 } else { (width / widest * 0.98).max(0.5) };
    face.at((size * scale * 2.0).floor() / 2.0).wrap(width).max_lines(lines)
}

/// A list's title: Doto's dots at 30, fitted and centred (ClearType.DotTitle).
fn list_title(ui: &mut Ui, text: &str, width: f32) -> Rc<TextLayout> {
    let style = if clean::on(ui.ctx) {
        clean_title(ui, text, width, 3)
    } else {
        word_fit(ui, text, Face::Doto, 30.0, width, 3)
    };
    let style = style.align(TextAlign::Center);
    ui.layout_text(text, &style)
}

/// A note's or a map's title: Outfit at 800, 27 points, fitted
/// (ClearType.CardTitle).
fn card_title(ui: &mut Ui, text: &str, width: f32, lines: u16) -> Rc<TextLayout> {
    let style = if clean::on(ui.ctx) {
        clean_title(ui, text, width, lines)
    } else {
        word_fit(ui, text, Face::Outfit(800), 27.0, width, lines)
    };
    ui.layout_text(text, &style)
}

/// The tone of a glass card: a library colour, lightened so the card reads as
/// a pastel and not as a solid colour.
fn tone_glass(ui: &mut Ui, tone: Color) -> Material {
    // Clean: the theme's card is the solid paper, and it takes no tone.
    if clean::on(ui.ctx) {
        return ui.ctx.theme.card;
    }
    let dark = ui.ctx.theme.dark;
    let tint = if dark { tone.alpha(0.5) } else { tone.lerp(Color::WHITE, 0.42).alpha(0.66) };
    ui.ctx.theme.card.tinted(tint)
}

/// Paints a tinted glass card and returns the surface for its content.
fn glass_card(ui: &mut Ui, key: &str, rect: Rect, tone: Color) -> Surface {
    let id = ui.make_id(("desk card", key));
    let material = tone_glass(ui, tone);
    card_glass(ui, id, rect, material)
}

/// A desk card's glass: kept as it is under Experimental liquid glass, which
/// changes only the buttons and chips on it.
fn card_glass(ui: &mut Ui, id: Id, rect: Rect, material: Material) -> Surface {
    ui.glass_element(id, Glass::new(rect, RADIUS, material).classic(), false)
}

/// The fill of a plain (paper) card.
fn paper_fill(ui: &mut Ui) -> Color {
    if clean::on(ui.ctx) {
        return tone::paper(ui.ctx.theme.dark);
    }
    let solid = ui.ctx.theme.reduce_transparency;
    if ui.ctx.theme.dark {
        Color::gray(0.13).alpha(if solid { 1.0 } else { 0.88 })
    } else {
        Color::white(if solid { 1.0 } else { 0.86 })
    }
}

/// The colours of a kind of document.
fn kind_color(kind: DocKind) -> Color {
    match kind {
        DocKind::Pdf => Color::RED,
        DocKind::Word => Color::BLUE,
        DocKind::Sheets => Color::GREEN,
        DocKind::Slides => Color::ORANGE,
        DocKind::Text => Color::gray(0.45),
    }
}

/// No picture: the mock scene of seed 1.
const NO_PHOTO: Thumb = Thumb { id: PhotoId(0), seed: 1, edit: None, real: false };

/// A page of paper with grey lines, and a badge for its kind.
fn paper(ui: &mut Ui, rect: Rect, kind: DocKind, badge: bool) {
    let dark = ui.ctx.theme.dark;
    let w = rect.width();
    let mut p = ui.painter();
    p.shadow(rect.translate(vec2(0.0, 3.0)), 8.0, 10.0, Color::black(0.16));
    p.fill(rect, 8.0, if dark { Color::gray(0.93) } else { Color::WHITE });
    p.stroke(rect, 8.0, 1.0, Color::black(0.07));
    let line = Color::black(0.10);
    let x = rect.min.x + w * 0.16;
    let inner = w * 0.68;
    let mut y = rect.min.y + rect.height() * 0.13;
    p.fill(
        Rect::from_min_size(vec2(x, y), vec2(inner * 0.62, rect.height() * 0.05)),
        Corner::Capsule,
        line.fade(1.6),
    );
    y += rect.height() * 0.11;
    for i in 0..4 {
        let k = if i == 3 { 0.5 } else { 1.0 };
        p.fill(Rect::from_min_size(vec2(x, y), vec2(inner * k, rect.height() * 0.03)), Corner::Capsule, line);
        y += rect.height() * 0.07;
    }
    if badge {
        let c = kind_color(kind);
        let size = (w * 0.115).clamp(7.0, 13.0);
        let l = ui.layout_text(kind.badge(), &style(size, Weight::Bold));
        let pad = vec2(5.0, 2.0);
        let r = Rect::from_min_size(
            vec2(
                rect.max.x - w * 0.08 - l.size.x - pad.x * 2.0,
                rect.max.y - w * 0.08 - l.size.y - pad.y * 2.0,
            ),
            l.size + pad * 2.0,
        );
        let mut p = ui.painter();
        p.fill(r, 4.0, c);
        p.text(r.min + pad, &l, Color::WHITE);
    }
}

/// The height of `card` laid out `w` points wide.
pub fn height(ui: &mut Ui, data: &Data, card: Card, w: f32, index: usize) -> f32 {
    let _ = index;
    let inner = w - 2.0 * PAD;
    match card {
        Card::Todo(id) => {
            let Some(list) = data.todo(id) else { return 120.0 };
            let title = list_name(list);
            let t = list_title(ui, &title, w - 28.0);
            let items = list.items.iter().filter(|i| !i.text.trim().is_empty()).count();
            let shown = items.min(4) as f32;
            let body = if items == 0 {
                24.0
            } else {
                shown * 38.0 + (shown - 1.0) * 8.0 + if items > 4 { 8.0 + 16.0 } else { 0.0 }
            };
            18.0 + t.size.y + 14.0 + body + 14.0
        }
        Card::Note(id) => {
            let Some(note) = data.note(id) else { return 150.0 };
            note_content(ui, note, inner).total.max(150.0)
        }
        Card::Map(id) => {
            let Some(map) = data.map(id) else { return 156.0 };
            let title = if map.title.trim().is_empty() { tr("mindmap_title") } else { map.title.trim() };
            let t = card_title(ui, title, inner, 3);
            (PAD + 16.0 + 6.0 + t.size.y + 10.0 + 92.0 + 12.0 + 14.0 + PAD).max(156.0)
        }
        Card::Voice(_) => 92.0,
        Card::Picture(_) | Card::Highlights => 214.0,
        Card::Snapshots => 196.0,
        Card::Files | Card::Folder(_) | Card::Pdfs if clean::on(ui.ctx) => ROW,
        Card::Files | Card::Folder(_) => 150.0,
        Card::Pdfs => 136.0,
        Card::Recent => 226.0,
        Card::Doc(id) => {
            let Some(doc) = data.doc(id) else { return 200.0 };
            let name = single_wrapped_name(ui, doc, w - 28.0);
            14.0 + 150.0 + 10.0 + name.size.y + 2.0 + 14.0 + 14.0
        }
    }
}

fn single_wrapped_name(ui: &mut Ui, doc: &Document, width: f32) -> Rc<TextLayout> {
    wrapped(ui, &doc.title(), 14.0, Weight::Semibold, width, 2)
}

fn list_name(list: &crate::mock::TodoList) -> String {
    if list.title.trim().is_empty() { tr("desk_filter_todo").into() } else { list.title.trim().to_string() }
}

/// Everything a note card lays out.
struct NoteContent {
    title: Rc<TextLayout>,
    body: Option<Rc<TextLayout>>,
    total: f32,
}

fn note_content(ui: &mut Ui, note: &Note, inner: f32) -> NoteContent {
    let title_text = note.display_title();
    let title = card_title(ui, &title_text, inner, 4);
    // The body shows under a short, real title only; a locked note shows its
    // title and "Locked", never what is in it.
    let body = (note.locked || (!note.title.trim().is_empty() && note.title.trim().chars().count() < 40))
        .then(|| if note.locked { tr("lock_note_locked").to_string() } else { note.preview() })
        .filter(|b| !b.is_empty())
        .map(|b| {
            // A thought's quote is slanted, as Kotlin sets it.
            let face = if note.thought { Face::OutfitItalic(400) } else { Face::Outfit(400) };
            ui.layout_text(&b, &face.at(13.0).wrap(inner.max(24.0)).max_lines(3))
        });
    let mut total = PAD + title.size.y;
    if let Some(b) = &body {
        total += 8.0 + b.size.y;
    }
    if !note.pictures.is_empty() && !note.locked {
        total += 12.0 + 86.0;
    }
    total += 12.0 + 14.0 + PAD;
    NoteContent { title, body, total }
}

/// Draws `card` in `rect`. Returns what a tap inside it asked for.
///
/// `body` is the response of the whole card, which owns every press on it: a
/// tap on a line of a to-do list is read from it, so a long press anywhere on
/// the card can lift it. `locked` while a long press is on, so letting go does
/// not tick anything.
pub fn draw(
    ui: &mut Ui,
    data: &mut Data,
    card: Card,
    rect: Rect,
    index: usize,
    body: Option<&Response>,
    locked: bool,
) -> Option<Action> {
    let key = card.key();
    match card {
        Card::Todo(_) => todo(ui, data, card, &key, rect, body, locked),
        Card::Note(id) => {
            note(ui, data, id, rect);
            None
        }
        Card::Map(id) => {
            map(ui, data, id, &key, rect);
            None
        }
        Card::Voice(id) => voice(ui, data, id, &key, rect),
        Card::Picture(id) => {
            let (title, sub) = match data.note(id) {
                Some(n) => (n.display_title(), n.updated.short_date()),
                None => (tr("desk_filter_images").into(), String::new()),
            };
            let seed = data.note(id).and_then(|n| Thumb::first(data, &n.pictures)).unwrap_or(NO_PHOTO);
            let extra = data.note(id).map_or(0, |n| n.pictures.len().saturating_sub(1));
            stack(
                ui,
                &key,
                rect,
                &title,
                &sub,
                seed,
                [Color::PINK, Color::ORANGE],
                false,
                extra,
                Some(Category::Images),
                None,
            )
        }
        Card::Highlights => {
            let newest = data.notes.iter().filter(|n| !n.pictures.is_empty()).min_by_key(|n| n.updated);
            let sub = newest.map_or(String::new(), |n| n.updated.short_date());
            let seed = newest.and_then(|n| Thumb::first(data, &n.pictures)).unwrap_or(NO_PHOTO);
            let count: usize = data.notes.iter().map(|n| n.pictures.len()).sum();
            stack(
                ui,
                &key,
                rect,
                tr("photo_highlights"),
                &sub,
                seed,
                [Color::PINK, Color::ORANGE],
                false,
                count.saturating_sub(1),
                Some(Category::Images),
                Some(tr("home_photos")),
            )
        }
        Card::Snapshots => {
            let scans: Vec<&Document> = data.recent_docs().into_iter().filter(|d| d.is_scan()).collect();
            let sub = scans.first().map_or(String::new(), |d| d.modified.when_label());
            stack(
                ui,
                &key,
                rect,
                tr("desk_snapshots"),
                &sub,
                Thumb { seed: 5, ..NO_PHOTO },
                [Color::YELLOW, Color::ORANGE],
                true,
                scans.len().saturating_sub(1),
                None,
                None,
            )
        }
        Card::Files => {
            // Kotlin's Butter tone's accent: a warm brown gold.
            let word = kotlin(ui, 0xB0862C, 0xFFD66B);
            collection(ui, &key, rect, "Files", Color::YELLOW, word, super::art::files);
            None
        }
        Card::Pdfs => {
            // Kotlin's Orchid tone's accent: a magenta.
            let word = kotlin(ui, 0xC0258A, 0xF0A6FF);
            collection(ui, &key, rect, "Pdf", Color::PURPLE, word, super::art::pdf);
            None
        }
        Card::Recent => recent(ui, data, &key, rect),
        Card::Folder(id) => {
            folder(ui, data, id, &key, rect);
            None
        }
        Card::Doc(id) => {
            doc_card(ui, data, id, &key, rect, index);
            None
        }
    }
}

// ------------------------------------------------------------ to-do list

fn todo(
    ui: &mut Ui,
    data: &mut Data,
    card: Card,
    key: &str,
    rect: Rect,
    body: Option<&Response>,
    locked: bool,
) -> Option<Action> {
    let Card::Todo(id) = card else { return None };
    let surface = glass_card(ui, key, rect, Color::TEAL);
    let plain = plain(ui);
    let ink = card_ink(ui, surface);
    let soft = plain.map_or_else(|| surface.secondary_color(), |t| t.ink.alpha(0.6));
    let list = data.todo(id)?;
    let items: Vec<(usize, String, bool)> = list
        .items
        .iter()
        .enumerate()
        .filter(|(_, i)| !i.text.trim().is_empty())
        .map(|(n, i)| (n, i.text.clone(), i.done))
        .collect();
    let title = list_name(list);
    let t = list_title(ui, &title, rect.width() - 28.0);
    // Kotlin's Sage tone: its ink at 0.92.
    let dots = plain.map_or_else(|| kotlin(ui, 0x12302B, 0xEAFBF6), |t| t.ink).fade(0.92);
    ui.painter().text(vec2(rect.min.x + 14.0, rect.min.y + 18.0), &t, dots);
    let mut y = rect.min.y + 18.0 + t.size.y + 14.0;
    if items.is_empty() {
        let l = single(ui, tr("notes_list_empty"), 13.0, Weight::Medium, rect.width() - 28.0);
        ui.painter().text(vec2(rect.center().x - l.size.x * 0.5, y + 2.0), &l, soft);
        return None;
    }
    let _ = body;
    let mut toggled = None;
    let mut rows = RowPress::default();
    for (n, text, done) in items.iter().take(4) {
        let slot = Rect::from_min_size(vec2(rect.min.x + 10.0, y), vec2(rect.width() - 20.0, 38.0));
        // Each row is a target of its own: a tap ticks it and nothing else
        // reacts; the card around it neither sinks nor opens. A long press on
        // a row still lifts the whole card (the desk follows `rows`).
        let r = ui.interact(ui_id(ui, key, *n), if locked { Rect::NOTHING } else { slot }, Sense::Click);
        let sink = rust_glass::widgets::press::flat_press(ui.ctx, &r);
        let pill = slot.scale_from_center(sink, sink);
        if r.clicked {
            toggled = Some((*n, *done));
        }
        rows.pressed |= r.pressed;
        rows.held |= r.held;
        rows.claimed |= ui.ctx.claim_after_long_press(&r);
        let tick = ui.ctx.animate_bool(ui_id(ui, key, *n).with("tick"), *done, Tuning::SNAP).clamp(0.0, 1.0);
        let dark = ui.ctx.theme.dark;
        // A ticked row darkens; in Clean an open one is bare paper.
        let wash = match plain {
            Some(t) if !dark => t.ink.alpha(0.58),
            Some(_) => Color::black(0.34),
            None => Color::TEAL.lerp(Color::BLACK, if dark { 0.7 } else { 0.55 }).alpha(0.88),
        };
        let glassy = if plain.is_some() { 0.0 } else { 1.0 - tick };
        let fill = Color::white(0.20 * glassy);
        let mark = match plain {
            Some(_) if dark => tone::paper(true),
            Some(t) => t.ink,
            None if dark => Color::TEAL,
            None => ink,
        };
        let label_ink = ink.lerp(Color::WHITE, tick);
        let label = single(ui, text, 14.0, Weight::Regular, pill.width() - 8.0 - 24.0 - 10.0 - 12.0);
        // Under Experimental or Legacy liquid glass an open row is that glass.
        let liquid = plain.is_none() && (ui.ctx.theme.experimental_glass || ui.ctx.theme.legacy_glass);
        if liquid && glassy > 0.01 {
            let mut g = Glass::new(pill, Corner::Capsule, ui.ctx.theme.regular).presence(glassy);
            ui.ctx.prepare_glass(ui_id(ui, key, *n).with("glass"), &mut g, true);
            ui.painter().glass(&g);
        }
        let mut p = ui.painter();
        if !liquid {
            p.fill(pill, Corner::Capsule, fill);
            p.stroke(pill, Corner::Capsule, 1.0, Color::white(0.28 * glassy));
        }
        p.fill(pill, Corner::Capsule, wash.fade(tick));
        let c = vec2(pill.min.x + 8.0 + 12.0, pill.center().y);
        let ring = Rect::from_center_size(c, Vec2::splat(24.0));
        p.stroke(ring, Corner::Capsule, 1.6, ink.fade(0.75 * (1.0 - tick)));
        if tick > 0.01 {
            let d = Rect::from_center_size(c, Vec2::splat(24.0 * tick));
            p.fill(d, Corner::Capsule, Color::WHITE);
            p.icon(c, 14.0 * tick, Icon::Check, mark);
        }
        let text_at = vec2(pill.min.x + 8.0 + 24.0 + 10.0, pill.center().y - label.size.y * 0.5);
        p.text(text_at, &label, label_ink);
        if tick > 0.01 {
            // Ticked: struck through, the line drawing across the words.
            let y_line = pill.center().y;
            p.line(
                vec2(text_at.x, y_line),
                vec2(text_at.x + label.size.x * tick, y_line),
                1.4,
                label_ink.fade(0.9),
            );
        }
        y += 38.0 + 8.0;
    }
    if items.len() > 4 {
        let l = single(ui, &format!("{} more", items.len() - 4), 11.5, Weight::Regular, rect.width() - 40.0);
        ui.painter().text(vec2(rect.min.x + 20.0, y + 0.0), &l, soft);
    }
    ui.ctx.set(row_press_id(key), rows);
    if let Some((n, done)) = toggled {
        data.toggle_todo(
            match card {
                Card::Todo(id) => id,
                _ => return None,
            },
            n,
        );
        ui.ctx.haptic(if done { Feel::ToggleOff } else { Feel::ToggleOn });
        return Some(Action::Ticked);
    }
    None
}

/// What the rows of a list card did this frame, for the desk: a row was
/// pressed, is held, or its press was claimed after a long press (so the card
/// can be lifted from a row too).
#[derive(Clone, Copy, Default)]
pub struct RowPress {
    pub pressed: bool,
    pub held: bool,
    pub claimed: bool,
}

/// Where [`RowPress`] of the card `key` is kept.
pub fn row_press_id(key: &str) -> Id {
    Id::new(("desk card rows", key))
}

fn ui_id(ui: &Ui, key: &str, n: usize) -> Id {
    ui.make_id(("desk pill", key, n))
}

// ------------------------------------------------------------ note

fn note(ui: &mut Ui, data: &Data, id: crate::mock::NoteId, rect: Rect) {
    let Some(n) = data.note(id) else { return };
    let inner = rect.width() - 2.0 * PAD;
    let c = note_content(ui, n, inner);
    let dark = ui.ctx.theme.dark;
    let accent = ui.ctx.theme.accent;
    let (soft, faint) = match plain(ui) {
        Some(t) => (t.ink.alpha(0.82), t.ink.alpha(0.75)),
        None => {
            let s = Surface::Content { dark };
            (s.secondary_color(), s.tertiary_color())
        }
    };
    let fill = paper_fill(ui);
    ui.painter().fill(rect, RADIUS, fill);
    let x = rect.min.x + PAD;
    let mut y = rect.min.y + PAD;
    // Kotlin's Paper tone: its InkBlue.
    let _ = accent;
    let title_ink = kotlin(ui, 0x2C6DB5, 0x9DB8FF);
    ui.painter().text(vec2(x, y), &c.title, title_ink);
    y += c.title.size.y;
    if let Some(b) = &c.body {
        y += 8.0;
        ui.painter().text(vec2(x, y), b, soft);
        y += b.size.y;
    }
    if let Some(first) = n.pictures.first().filter(|_| !n.locked) {
        y += 12.0;
        let thumb = Thumb::first(data, &n.pictures).unwrap_or(NO_PHOTO);
        let _ = first;
        let r = Rect::from_min_size(vec2(x, y), vec2(inner, 86.0));
        thumb::paint(ui, r, 16.0, &thumb);
    }
    let date = single(ui, &n.updated.short_date(), 10.5, Weight::Regular, inner);
    let pos = vec2(rect.max.x - PAD - date.size.x, rect.max.y - PAD - date.size.y);
    ui.painter().text(pos, &date, faint);
}

// ------------------------------------------------------------ mind map

/// Where each node of a map sits: a step left (-) or right (+) of the root in
/// x, and up or down in y, in steps of one node. The root is in the middle,
/// its children left and right, their children further out.
fn map_layout(map: &MindMap) -> Vec<Vec2> {
    let n = map.nodes.len();
    let mut pos = vec![vec2(0.0, 0.0); n];
    for side in [-1i8, 1] {
        let level1: Vec<usize> =
            (1..n).filter(|&i| map.nodes[i].parent == Some(0) && map.nodes[i].side == side).collect();
        for (k, &i) in level1.iter().enumerate() {
            let y = (k as f32 + 0.5) / level1.len() as f32 - 0.5;
            pos[i] = vec2(side as f32, y);
        }
        for (k, i) in (1..n)
            .filter(|&i| map.nodes[i].parent.is_some_and(|p| p != 0) && map.nodes[i].side == side)
            .enumerate()
        {
            let parent = map.nodes[i].parent.unwrap_or(0);
            let base = pos[parent];
            pos[i] = vec2(2.0 * side as f32, base.y + 0.3 * (k as f32 + 1.0));
        }
    }
    pos
}

fn map(ui: &mut Ui, data: &Data, id: crate::mock::MapId, key: &str, rect: Rect) {
    let Some(m) = data.map(id) else { return };
    let surface = glass_card(ui, key, rect, Color::INDIGO);
    let ink = card_ink(ui, surface);
    let title_ink = plain(ui).map_or(ink, |t| t.accent);
    let inner = rect.width() - 2.0 * PAD;
    let x = rect.min.x + PAD;
    let mut y = rect.min.y + PAD;
    glyphs::draw(ui, vec2(x + 7.0, y + 8.0), 14.0, Glyph::MindMap, ink.fade(0.75));
    let eyebrow = single(ui, tr("mindmap_title"), 11.0, Weight::Regular, inner);
    ui.painter().text(vec2(x + 20.0, y + 8.0 - eyebrow.size.y * 0.5), &eyebrow, ink.fade(0.75));
    y += 16.0 + 6.0;
    let title = if m.title.trim().is_empty() { tr("mindmap_title") } else { m.title.trim() };
    let t = card_title(ui, title, inner, 3);
    ui.painter().text(vec2(x, y), &t, title_ink);
    y += t.size.y + 10.0;
    let well = Rect::from_min_size(vec2(x, y), vec2(inner, 92.0));
    let dark = ui.ctx.theme.dark;
    ui.painter().fill(well, 16.0, if dark { Color::black(0.30) } else { Color::white(0.55) });
    draw_map(ui, m, well.shrink(8.0));
    let date = single(ui, &m.updated.short_date(), 10.5, Weight::Regular, inner);
    ui.painter().text(
        vec2(rect.max.x - PAD - date.size.x, rect.max.y - PAD - date.size.y),
        &date,
        ink.fade(0.55),
    );
}

/// The map drawn small, to fit `area`.
fn draw_map(ui: &mut Ui, m: &MindMap, area: Rect) {
    let pos = map_layout(m);
    let (step_x, step_y) = (60.0, 58.0);
    let at1 = |p: Vec2| vec2(p.x * step_x, p.y * step_y);
    // The size it would have at full size, to find the scale that fits.
    let mut bounds = Rect::NOTHING;
    for (i, node) in m.nodes.iter().enumerate() {
        let l = single(ui, &node.text, 8.0, Weight::Semibold, 80.0);
        bounds = bounds.union(Rect::from_center_size(at1(pos[i]), l.size + vec2(10.0, 6.0)));
    }
    let k = ((area.width()) / bounds.width()).min(area.height() / bounds.height()).min(1.0);
    let centre = area.center() - bounds.center() * k;
    let at = |p: Vec2| centre + at1(p) * k;
    {
        let mut p = ui.painter();
        for (i, node) in m.nodes.iter().enumerate() {
            if let Some(parent) = node.parent {
                p.line(at(pos[parent]), at(pos[i]), 1.3, Color::hex(node.color).fade(0.8));
            }
        }
    }
    for (i, node) in m.nodes.iter().enumerate() {
        let l = single(ui, &node.text, 8.0 * k, Weight::Semibold, 80.0 * k);
        let r = Rect::from_center_size(at(pos[i]), l.size + vec2(10.0, 6.0) * k);
        let mut p = ui.painter();
        p.fill(r, Corner::Capsule, Color::hex(node.color));
        p.text(r.min + vec2(5.0, 3.0) * k, &l, Color::WHITE);
    }
}

// ------------------------------------------------------------ voice

/// The desk's inline voice player: one note plays at a time, on the desk.
struct Inline {
    id: Option<VoiceId>,
    player: crate::voice::Player,
    real: bool,
    playing: bool,
    pos_ms: f32,
    /// How much the bars move, eased 0 to 1.
    amp: f32,
    level: f32,
    t: f32,
}

thread_local! {
    static INLINE: std::cell::RefCell<Inline> = std::cell::RefCell::new(Inline {
        id: None,
        player: crate::voice::Player::new(),
        real: false,
        playing: false,
        pos_ms: 0.0,
        amp: 0.0,
        level: 0.0,
        t: 0.0,
    });
}

thread_local! {
    /// A haptic the voice cards owe, played by the next card drawn (it holds a context).
    static FEEL: std::cell::Cell<Option<Feel>> = const { std::cell::Cell::new(None) };
}

fn tap_feel(f: Feel) {
    FEEL.with(|c| c.set(Some(f)));
}

/// A tap on a voice card: play it, pause it, or resume it, in place.
pub fn toggle_inline(id: VoiceId) {
    INLINE.with(|c| {
        let s = &mut *c.borrow_mut();
        if s.id == Some(id) {
            s.playing = !s.playing;
            if s.real {
                if s.playing { s.player.play() } else { s.player.pause() }
            }
            tap_feel(Feel::Tap);
            return;
        }
        s.player.close();
        s.id = Some(id);
        s.pos_ms = 0.0;
        s.playing = true;
        s.real = s.player.open(&crate::voice::note_path(id.0)).is_ok();
        if s.real {
            s.player.play();
        }
        tap_feel(Feel::Tap);
    });
}

/// Whether the desk is playing voice note `id` now.
#[cfg(test)]
pub fn inline_playing(id: VoiceId) -> bool {
    INLINE.with(|c| {
        let s = c.borrow();
        s.id == Some(id) && s.playing
    })
}

fn voice(ui: &mut Ui, data: &Data, id: VoiceId, key: &str, rect: Rect) -> Option<Action> {
    let v = data.voice(id)?;
    // A vivid violet with white content; in Clean, paper with blue bars.
    let gid = ui.make_id(("desk card", key));
    let plain = plain(ui);
    let m = match plain {
        Some(_) => ui.ctx.theme.card,
        None => ui.ctx.theme.card.tinted(Color::INDIGO.lerp(Color::PURPLE, 0.35).alpha(0.82)),
    };
    card_glass(ui, gid, rect, m);
    let ink = plain.map_or(Color::WHITE, |t| t.ink);
    let bar_ink = plain.map_or(Color::WHITE, |t| t.accent);
    let inner = rect.width() - 30.0;
    let action = None;
    // The playing state of this card.
    let dt = ui.ctx.dt.min(0.1);
    let (playing, amp, level, t, pos) = INLINE.with(|c| {
        let s = &mut *c.borrow_mut();
        if s.id == Some(id) {
            s.t += dt;
            if s.playing {
                if s.real {
                    s.pos_ms = s.player.position_ms() as f32;
                    s.level = s.level * 0.7 + s.player.level().min(1.0) * 0.3;
                    if !s.player.is_playing() {
                        s.playing = false; // the end of the file
                        tap_feel(Feel::Fall);
                        s.pos_ms = v.duration_ms as f32;
                    }
                } else {
                    s.pos_ms += dt * 1000.0;
                    s.level = 0.55 + 0.25 * (s.t * 2.3).sin();
                    if s.pos_ms >= v.duration_ms as f32 {
                        s.playing = false;
                        s.pos_ms = v.duration_ms as f32;
                        tap_feel(Feel::Fall);
                    }
                }
            }
        }
        let on = s.id == Some(id) && s.playing;
        let target = if on { 1.0 } else { 0.0 };
        if s.id == Some(id) || s.amp > 0.0 {
            s.amp += (target - s.amp) * (1.0 - (-dt * 9.0).exp());
            if !on && s.amp < 0.01 {
                s.amp = 0.0;
                // Played to the end: the card rests at the start, and the
                // player stays open, so playing it again starts at once from
                // the top instead of opening the file anew.
                if s.id == Some(id) && s.pos_ms >= v.duration_ms as f32 - 1.0 {
                    s.pos_ms = 0.0;
                }
            }
        }
        (on, if s.id == Some(id) { s.amp } else { 0.0 }, s.level, s.t, s.pos_ms)
    });
    if let Some(f) = FEEL.with(|c| c.take()) {
        ui.ctx.haptic(f);
    }
    if playing || amp > 0.0 {
        ui.ctx.request_repaint();
    }
    let title_w = inner - 60.0;
    let secs =
        if playing { (v.duration_ms as f32 - pos).max(0.0) as u32 / 1000 } else { v.duration_ms / 1000 };
    let title = single(ui, &v.title, 12.0, Weight::Medium, title_w);
    let time = single(ui, &format!("{}:{:02}", secs / 60, secs % 60), 10.5, Weight::Regular, 50.0);
    let y = rect.min.y + 13.0;
    let icon = if playing { Icon::Pause } else { Icon::Play };
    {
        let mut p = ui.painter();
        p.icon(vec2(rect.min.x + 16.0 + 6.0, y + 7.0), 13.0, icon, ink.fade(0.95));
        p.text(vec2(rect.max.x - 14.0 - time.size.x, y + 1.0), &time, ink.fade(0.78));
    }
    let tx = rect.min.x + 16.0 + 21.0;
    let full = ui.layout_text(&v.title, &style(12.0, Weight::Medium));
    if playing && full.size.x > title_w {
        // A marquee: slow, looping, with soft edges.
        let gap = 36.0;
        let off = (t * 22.0) % (full.size.x + gap);
        let view = Rect::from_min_size(vec2(tx, y - 2.0), vec2(title_w, full.size.y + 4.0));
        let old = ui.clip;
        let fade = 14.0;
        let slice = 2.0;
        let n = (fade / slice) as usize;
        for i in 0..(2 * n + 1) {
            let (x0, x1, a) = if i < n {
                (
                    view.min.x + i as f32 * slice,
                    view.min.x + (i + 1) as f32 * slice,
                    (i as f32 + 0.5) / n as f32,
                )
            } else if i == n {
                (view.min.x + fade, view.max.x - fade, 1.0)
            } else {
                let k = i - n - 1;
                (
                    view.max.x - fade + k as f32 * slice,
                    view.max.x - fade + (k + 1) as f32 * slice,
                    1.0 - (k as f32 + 0.5) / n as f32,
                )
            };
            let r = Rect { min: vec2(x0, view.min.y), max: vec2(x1, view.max.y) };
            ui.clip = Rect {
                min: vec2(old.min.x.max(r.min.x), old.min.y.max(r.min.y)),
                max: vec2(old.max.x.min(r.max.x), old.max.y.min(r.max.y)),
            };
            let mut p = ui.painter();
            p.text(vec2(tx - off, y), &full, ink.fade(0.95 * a));
            p.text(vec2(tx - off + full.size.x + gap, y), &full, ink.fade(0.95 * a));
        }
        ui.clip = old;
    } else {
        ui.painter().text(vec2(tx, y), &title, ink.fade(0.95));
    }
    // Fifteen bars: a bell, with a little texture. Playing, they follow the level.
    let bars = 15;
    // Capped, or on a wide window the bars turn into discs.
    let box_w = (rect.width() * 0.46).min(140.0);
    let box_h = 40.0;
    let area =
        Rect::from_center_size(vec2(rect.center().x, rect.max.y - 14.0 - box_h * 0.5), vec2(box_w, box_h));
    let gap = box_w / bars as f32 * 0.26;
    let bw = ((box_w - gap * (bars - 1) as f32) / bars as f32).max(1.5);
    let texture = [0.94, 1.0, 0.9, 1.0, 0.96, 1.0, 0.92];
    let mut p = ui.painter();
    for i in 0..bars {
        let x = (i as f32 + 0.5) / bars as f32;
        let bell = 0.26 + 0.74 * (std::f32::consts::PI * x).sin().sqrt();
        let still = (box_h * bell * texture[i % texture.len()]).max(bw);
        let wob =
            0.5 + 0.5 * (t * 7.0 + i as f32 * 0.9).sin() * (0.6 + 0.4 * (t * 3.1 + i as f32 * 1.7).sin());
        let live = (box_h * bell * (0.25 + 0.75 * wob * (0.35 + 0.65 * level.clamp(0.0, 1.0)))).max(bw);
        let h = still + (live - still) * amp;
        let cx = area.min.x + bw * 0.5 + i as f32 * (bw + gap);
        p.fill(
            Rect::from_center_size(vec2(cx, area.center().y), vec2(bw, h)),
            Corner::Capsule,
            bar_ink.fade(0.95),
        );
    }
    action
}

// ------------------------------------------------------------ stacks

#[allow(clippy::too_many_arguments)]
fn stack(
    ui: &mut Ui,
    key: &str,
    rect: Rect,
    title: &str,
    sub: &str,
    seed: Thumb,
    behind: [Color; 2],
    page: bool,
    extra: usize,
    shelf: Option<Category>,
    kind_chip: Option<&str>,
) -> Option<Action> {
    let ready = thumb::prepare(ui.ctx, &seed);
    // Cards behind peek out below.
    let paper_behind = plain(ui).map(|_| tone::paper(ui.ctx.theme.dark));
    {
        let mut p = ui.painter();
        for (i, c) in behind.iter().enumerate() {
            let k = 1.0 + i as f32;
            let r = Rect {
                min: vec2(rect.min.x + 12.0 * k, rect.min.y + 8.0),
                max: vec2(rect.max.x - 12.0 * k, rect.max.y + 4.0 + 5.0 * k),
            };
            p.fill(r, RADIUS, paper_behind.unwrap_or_else(|| c.lerp(Color::WHITE, 0.4).alpha(0.8)));
        }
    }
    let _ = key;
    {
        let mut p = ui.painter();
        p.shadow(rect.translate(vec2(0.0, 4.0)), RADIUS, 14.0, Color::black(0.12));
        if page {
            // The newest scan, filling the card.
            p.fill(rect, RADIUS, Color::WHITE);
            let x = rect.min.x + rect.width() * 0.14;
            let w = rect.width() * 0.72;
            let mut y = rect.min.y + 74.0;
            p.fill(Rect::from_min_size(vec2(x, y), vec2(w * 0.6, 7.0)), Corner::Capsule, Color::black(0.16));
            y += 22.0;
            while y < rect.max.y - 24.0 {
                let k = if (y as i32) % 5 == 0 { 0.7 } else { 1.0 };
                p.fill(
                    Rect::from_min_size(vec2(x, y), vec2(w * k, 4.0)),
                    Corner::Capsule,
                    Color::black(0.09),
                );
                y += 13.0;
            }
        } else {
            thumb::draw(&mut p, rect, RADIUS, &seed, ready);
        }
        // A shade at the top for the title.
        let shade = Rect::from_min_size(rect.min, vec2(rect.width(), 86.0));
        p.gradient(shade, Corner::Radius(RADIUS), Color::black(0.34), Color::black(0.0), vec2(0.0, 1.0));
        p.stroke(rect, RADIUS, 1.0, Color::white(0.35));
    }
    let t = single(ui, title, 17.0, Weight::Bold, rect.width() - 32.0);
    let s = single(ui, sub, 10.5, Weight::Regular, rect.width() - 32.0);
    let mut p = ui.painter();
    p.text(vec2(rect.min.x + 16.0, rect.min.y + 14.0), &t, Color::WHITE);
    p.text(vec2(rect.min.x + 16.0, rect.min.y + 14.0 + t.size.y + 1.0), &s, Color::white(0.85));
    // Chips at the bottom: how many more, and what they are.
    let mut specs: Vec<(String, Option<Icon>)> = Vec::new();
    if extra > 0 {
        specs.push((format!("+{extra}"), None));
    }
    if let Some(label) = kind_chip {
        specs.push((label.to_string(), Some(Icon::Photo)));
    }
    let clicked = chip_pair(ui, key, rect, &specs, true);
    if clicked.iter().any(|c| *c) { Some(shelf.map_or(Action::Files, Action::Shelf)) } else { None }
}

/// How much a card is moving, 0 to 1: lifted, carried, landing or sliding to
/// a new place. The desk writes it for every card; it is 0 if nobody did.
pub fn motion_id(key: &str) -> Id {
    Id::new(("desk card motion", key))
}

/// The small glass chips along the foot of a card (a count and a kind): two
/// drops of one piece of glass, like the dock's. At rest they sit apart, each
/// as a small button would; while the card moves they draw together and fuse,
/// as a split button's drops do, and part again when it settles. `clear` is
/// the material over photos. Returns which of them were tapped.
fn chip_pair(ui: &mut Ui, key: &str, rect: Rect, specs: &[(String, Option<Icon>)], clear: bool) -> [bool; 2] {
    let mut clicked = [false; 2];
    if specs.is_empty() {
        return clicked;
    }
    let moving = ui.ctx.get::<f32>(motion_id(key)).clamp(0.0, 1.0);
    // What a small button is: 80 percent of the control height, 12 point
    // semibold text, a 14 point icon, 11 points at the sides.
    let h = ui.ctx.theme.control_height * 0.8;
    let style = TextStyle::new(12.0).weight(Weight::Semibold);
    let gap = 8.0 - 5.0 * moving;
    let top = rect.max.y - 12.0 - 30.0;
    let mut x = rect.min.x + 12.0;
    let mut chips = Vec::with_capacity(2);
    for (i, (label, icon)) in specs.iter().enumerate().take(2) {
        let text = ui.layout_text(label, &style);
        let between = if icon.is_some() { 7.0 } else { 0.0 };
        let icon_w = if icon.is_some() { 14.0 } else { 0.0 };
        let w = (text.size.x + between + icon_w + 22.0).max(h);
        let at = Rect::from_min_size(vec2(x, top), vec2(w, h));
        let id = ui.make_id(("desk chip", key, i));
        let r = ui.interact(id, at, Sense::Click);
        let gel = PressEffect::update(ui.ctx, &r, if ui.enabled { 1.0 } else { 0.0 });
        if r.clicked {
            clicked[i] = true;
            ui.ctx.haptic(Feel::Tap);
        }
        if r.hovered {
            ui.ctx.cursor = rust_glass::context::Cursor::Pointer;
        }
        if let Some(n) = ui.access(id, rust_glass::accessibility::Role::Button, at) {
            n.label(label);
        }
        chips.push((gel, text, *icon, between, icon_w, id));
        x += w + gap;
    }
    // One piece of glass for both; the pull exists only while they move.
    let material = if clear { ui.ctx.theme.clear } else { ui.ctx.theme.regular };
    let shapes: Vec<GlassShape> = chips.iter().map(|c| GlassShape::new(c.0.rect, Corner::Capsule)).collect();
    let fuse = 14.0 * rust_glass::geometry::smoothstep(0.04, 0.6, moving);
    let mut g = Glass::group(shapes, material).fuse(fuse.max(0.001));
    let a = ui.ctx.prepare_glass(chips[0].5, &mut g, true);
    g.glow = chips.iter().filter_map(|c| c.0.glow).max_by(|a, b| a.1.total_cmp(&b.1));
    g.brightness = 0.02 * chips.iter().map(|c| c.0.amount).fold(0.0, f32::max).max(0.0);
    ui.painter().glass(&g);
    let ink = a.surface().text_color();
    let mut p = ui.painter();
    for (gel, text, icon, between, icon_w, _) in &chips {
        let c = gel.rect.center();
        let total = (text.size.x + between + icon_w) * gel.scale;
        let mut cx = c.x - total * 0.5;
        if let Some(i) = icon {
            p.icon(vec2(cx + icon_w * gel.scale * 0.5, c.y), 14.0 * gel.scale, *i, ink);
            cx += (icon_w + between) * gel.scale;
        }
        let tr = Rect::from_center_size(vec2(cx + text.size.x * gel.scale * 0.5, c.y), text.size);
        p.text_centered(tr, text, ink, gel.scale);
    }
    clicked
}

// ------------------------------------------------------------ files and pdf

/// A collection ("Files", "Pdf"): its word big in DM Serif Display in
/// `word_ink`, and its picture (`art`) at the top right.
fn collection(
    ui: &mut Ui,
    key: &str,
    rect: Rect,
    word: &str,
    tone: Color,
    word_ink: Color,
    art: fn(&mut Ui, &str, Rect),
) {
    glass_card(ui, key, rect, tone);
    if let Some(t) = plain(ui) {
        // Clean: one row, an open folder and the word.
        let at = vec2(rect.min.x + 14.0 + 10.0, rect.center().y);
        line_icons::draw(ui, at, 20.0, Line::FolderOpen, t.accent);
        let title = clean_title(ui, word, rect.width() - 58.0, 1);
        let l = ui.layout_text(word, &title);
        ui.painter().text(vec2(rect.min.x + 44.0, rect.center().y - l.size.y * 0.5), &l, t.ink);
        return;
    }
    art(ui, key, rect);
    // ClearType.SerifWord: 52 points, its baseline 32 points above the
    // card's foot, as Kotlin sets it.
    let size = 52.0;
    let l = single_in(ui, word, Face::Serif, size, rect.width() - 28.0);
    // From the top of a line to its baseline, as cosmic-text centres DM
    // Serif Display's ascent (1.036 em) and descent (0.335 em) in 1.28 em.
    let baseline = size * (0.64 + (1.036 - 0.335) / 2.0);
    ui.painter().text(vec2(rect.min.x + 16.0, rect.max.y - 32.0 - baseline), &l, word_ink);
}

// ------------------------------------------------------------ folder

/// The tones a folder's card can take, one kept for each folder (Kotlin's
/// `FolderTones`: Sky, Peach, Sage, Blush, Butter, Orchid, Lavender).
const FOLDER_TONES: [Color; 7] =
    [Color::BLUE, Color::ORANGE, Color::GREEN, Color::PINK, Color::YELLOW, Color::PURPLE, Color::INDIGO];

/// The tone of folder `id`'s card.
pub fn folder_tone(id: crate::mock::FolderId) -> Color {
    FOLDER_TONES[id.0 as usize % FOLDER_TONES.len()]
}

/// A folder on the desk, set like the collection cards: a pastel card with
/// the folder's icon big in its corner, its name in the collections' serif,
/// and how many things are in it.
fn folder(ui: &mut Ui, data: &Data, id: crate::mock::FolderId, key: &str, rect: Rect) {
    let Some(f) = data.folder(id) else { return };
    let tone = folder_tone(id);
    let surface = glass_card(ui, key, rect, tone);
    if let Some(t) = plain(ui) {
        folder_row(ui, data, id, rect, t);
        return;
    }
    let ink = surface.text_color();
    let accent = if ui.ctx.theme.dark { tone.lerp(Color::WHITE, 0.55) } else { tone.lerp(Color::BLACK, 0.35) };
    let icon = crate::screens::folders::icon_of(&f.icon);
    let at = vec2(rect.min.x + 16.0 + 24.0, rect.min.y + 14.0 + 24.0);
    if let Some(img) = crate::screens::folders::picture(ui.ctx, data, &f.icon) {
        // The owner's own picture, in a rounded square where the glyph would be.
        let r = Rect::from_center_size(at, Vec2::splat(48.0));
        ui.painter().image(r, 12.0, img, rust_glass::rect(0.0, 0.0, 1.0, 1.0), Color::WHITE);
    } else {
        ui.painter().icon(at, 44.0, icon, accent);
    }
    let n = super::model::folder_count(data, id);
    let inside = if n == 1 { "1 item".to_string() } else { format!("{n} items") };
    let cap = single_in(ui, &inside, Face::Jakarta(400), 11.5, rect.width() - 30.0);
    let style = word_fit(ui, &f.name, Face::Serif, 30.0, rect.width() - 30.0, 2);
    let name = ui.layout_text(&f.name, &style);
    let cap_y = rect.max.y - 12.0 - cap.size.y;
    let mut p = ui.painter();
    p.text(vec2(rect.min.x + 16.0, cap_y - name.size.y), &name, accent);
    p.text(vec2(rect.min.x + 16.0, cap_y), &cap, ink.fade(0.62));
}

/// A folder's card in Clean: its icon, its name and how many things are in it,
/// in one row.
fn folder_row(ui: &mut Ui, data: &Data, id: crate::mock::FolderId, rect: Rect, t: CardTone) {
    let Some(f) = data.folder(id) else { return };
    let at = vec2(rect.min.x + 14.0 + 12.0, rect.center().y);
    if let Some(img) = crate::screens::folders::picture(ui.ctx, data, &f.icon) {
        let r = Rect::from_center_size(at, Vec2::splat(24.0));
        ui.painter().image(r, 6.0, img, rust_glass::rect(0.0, 0.0, 1.0, 1.0), Color::WHITE);
    } else {
        ui.painter().icon(at, 24.0, crate::screens::folders::icon_of(&f.icon), t.accent);
    }
    let n = super::model::folder_count(data, id);
    let count = (n > 0).then(|| single_in(ui, &n.to_string(), Face::Outfit(400), 13.0, 60.0));
    let taken = count.as_ref().map_or(0.0, |c| c.size.x + 10.0);
    let title = clean_title(ui, &f.name, rect.width() - 62.0 - taken, 1);
    let name = ui.layout_text(&f.name, &title);
    let mut p = ui.painter();
    p.text(vec2(rect.min.x + 48.0, rect.center().y - name.size.y * 0.5), &name, t.ink);
    if let Some(c) = count {
        p.text(vec2(rect.max.x - 14.0 - c.size.x, rect.center().y - c.size.y * 0.5), &c, t.ink);
    }
}

// ------------------------------------------------------------ recent

fn recent(ui: &mut Ui, data: &Data, key: &str, rect: Rect) -> Option<Action> {
    let docs = data.recent_docs();
    let surface = glass_card(ui, key, rect, Color::BLUE);
    let ink = card_ink(ui, surface);
    let newest = docs.first()?;
    let title = single_in(ui, "Recent", Face::Jakarta(700), 17.0, rect.width() - 32.0);
    let when = single_in(ui, &newest.modified.when_label(), Face::Jakarta(400), 10.5, rect.width() - 32.0);
    let mut p = ui.painter();
    p.text(vec2(rect.min.x + 16.0, rect.min.y + 14.0), &title, ink);
    p.text(vec2(rect.min.x + 16.0, rect.min.y + 14.0 + title.size.y), &when, ink.fade(0.6));
    // Up to three pages, the newest on top.
    let offsets = [(0.0f32, 0.0f32), (26.0, 4.0), (-22.0, 8.0)];
    let centre = vec2(rect.center().x, rect.min.y + 18.0 + 52.0 + 40.0);
    for i in (0..docs.len().min(3)).rev() {
        let (dx, dy) = offsets[i];
        let r = Rect::from_center_size(centre + vec2(dx, dy), vec2(84.0, 110.0));
        paper(ui, r, docs[i].kind, true);
    }
    let mut specs: Vec<(String, Option<Icon>)> = Vec::new();
    if docs.len() > 1 {
        specs.push((format!("+{}", docs.len() - 1), None));
    }
    specs.push((newest.kind.short().to_string(), Some(Icon::Folder)));
    let clicked = chip_pair(ui, key, rect, &specs, false);
    if clicked.iter().any(|c| *c) { Some(Action::Files) } else { None }
}

// ------------------------------------------------------------ document

fn doc_card(ui: &mut Ui, data: &Data, id: crate::mock::DocId, key: &str, rect: Rect, index: usize) {
    let Some(doc) = data.doc(id) else { return };
    let tone = [Color::BLUE, Color::ORANGE, Color::TEAL, Color::YELLOW][index % 4];
    let surface = glass_card(ui, key, rect, tone);
    let ink = card_ink(ui, surface);
    let thumb_area =
        Rect::from_min_size(vec2(rect.min.x + 14.0, rect.min.y + 14.0), vec2(rect.width() - 28.0, 150.0));
    let thumb = Rect::from_center_size(thumb_area.center(), vec2(104.0, 136.0));
    paper(ui, thumb, doc.kind, true);
    if doc.starred {
        let c = vec2(thumb_area.max.x - 13.0, thumb_area.min.y + 13.0);
        let mut p = ui.painter();
        p.fill(Rect::from_center_size(c, Vec2::splat(26.0)), Corner::Capsule, Color::WHITE);
        p.icon(c, 14.0, Icon::Star, Color::YELLOW);
    }
    let name = single_wrapped_name(ui, doc, rect.width() - 28.0);
    let when = single(ui, &doc.modified.when_label(), 11.5, Weight::Regular, rect.width() - 28.0);
    let y = thumb_area.max.y + 10.0;
    let mut p = ui.painter();
    p.text(vec2(rect.min.x + 14.0, y), &name, ink);
    p.text(vec2(rect.min.x + 14.0, y + name.size.y + 2.0), &when, ink.fade(0.6));
}

/// Silences "unused" for items kept for the next steps.
#[allow(dead_code)]
fn _unused(_: Stamp) {}
