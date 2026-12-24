//! Quick preview (Quick Look): the file another app opens with Artefact shows
//! first in a floating card, not in the full viewer. The card has the pages
//! (or a deck, a sheet), the name, kind, page count and size, a More menu
//! (Share, Save to Downloads, Open with) and an Open button that hands the
//! file to the full screen. Drag its header down to close, up to open.
//!
//! This is the card, in Rust, on the library's liquid glass: its header
//! buttons, menu, Open pill and toast are the library's own glass, so the
//! card follows every glass and motion setting (Default, Frosted, Crystal,
//! Lite, Legacy, the fine-tune sliders) with nothing of its own to set. What
//! lies behind it is the wallpaper, dimmed; on Android it is meant to run
//! in a translucent activity over the other app (see CLOUD-NOTES.md).

mod states;
#[cfg(test)]
mod tests;

use states::View;

use rust_glass::input::Key;
use rust_glass::motion::{fluid, tween};
use rust_glass::prelude::*;
use rust_glass::widgets::menu::{MenuButton, MenuItem};

use crate::kit::fonts::Face;
use crate::mock::{Data, DocId, DocKind, Document};
use crate::screens::office::slides;
use crate::shell::{Nav, Route};

const SKY: Color = Color::rgb(0.039, 0.518, 1.0);
/// The paper of the card, dark and light.
const PAPER_DARK: Color = Color::rgb(0.067, 0.102, 0.122);
const PAPER_LIGHT: Color = Color::rgb(0.902, 0.925, 0.957);
/// The header's height, and the Open pill's room at the foot.
const HEADER: f32 = 84.0;
const FOOT: f32 = 92.0;
/// How far the header drags before it closes (down) or opens (up).
const CLOSE_DRAG: f32 = 110.0;
const OPEN_DRAG: f32 = 88.0;
/// The widest the card gets on a tablet or a desktop window.
const WIDEST: f32 = 640.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Leave {
    Close,
    Open,
}

#[derive(Default)]
pub struct State {
    opened: Option<DocId>,
    since: f64,
    leaving: Option<(f64, Leave)>,
    /// How far the header is dragged: down is positive.
    drag: f32,
    /// -1 past the open threshold, 1 past the close one, else 0.
    crossed: i8,
    held: bool,
    /// The card has asked its activity to end or expand: nothing more is drawn.
    gone: bool,
    /// Pinch, pan and double tap of a picture or a map.
    look: states::Look,
    /// What is shown, and since when: a change fades in from the paper.
    shown: View,
    shown_since: f64,
    /// A locked file: what was typed, whether it was wrong, whether it opened.
    pw: String,
    wrong: bool,
    unlocked: bool,
}

/// What the card asks of the activity it runs in. The activity (Java) listens
/// for these web addresses on the library's open-link channel, which is the
/// only one the host has: it never reaches a browser, because only a preview
/// started by that activity ever sends them.
const BRIDGE: &str = "https://artefact.preview/";

fn ask(ctx: &mut Context, what: &str) {
    ctx.host_commands.push(rust_glass::context::HostCommand::OpenUrl(format!("{BRIDGE}{what}")));
}

/// What the card shows of a document.
fn subtitle(doc: &Document) -> String {
    let pages = if doc.pages == 1 { "1 page".to_string() } else { format!("{} pages", doc.pages) };
    format!("{}  \u{b7}  {pages}  \u{b7}  {}", doc.kind.badge(), doc.size_label())
}

pub fn show(st: &mut State, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data) {
    let Route::QuickPreview(id) = nav.current() else { return };
    let Some(doc) = data.doc(id).cloned() else {
        if nav.can_back() {
            nav.back();
        }
        return;
    };
    if st.opened != Some(id) {
        *st = State { opened: Some(id), since: ctx.time, shown_since: -1.0e9, ..State::default() };
    }
    if st.gone {
        return;
    }
    let (mult, curve) = (ctx.theme.motion_duration, ctx.theme.motion_curve);
    // The card comes in on the drawer curve and goes out quicker.
    let appear = match st.leaving {
        None => tween((ctx.time - st.since) as f32, fluid::RISE, mult, &curve),
        Some((t0, _)) => 1.0 - tween((ctx.time - t0) as f32, fluid::DISMISS, mult, &curve),
    };
    if st.leaving.is_some() || appear < 0.999 {
        ctx.request_repaint();
    }
    // The drag eases back when let go.
    if !st.held && st.drag != 0.0 {
        st.drag *= 1.0 - (ctx.dt * 14.0).min(1.0);
        if st.drag.abs() < 0.2 {
            st.drag = 0.0;
        }
        ctx.request_repaint();
    }

    let dark = ctx.theme.dark;
    let screen = ctx.screen;
    let paper = if dark { PAPER_DARK } else { PAPER_LIGHT };
    let ink = if dark { Color::WHITE } else { Color::rgb(0.11, 0.141, 0.2) };
    let mut leave: Option<Leave> = None;

    // What is behind: dimmed. A tap on it closes.
    region(ctx, "quick preview dim", screen, |ui| {
        let a = (if dark { 0.50 } else { 0.32 }) * appear.clamp(0.0, 1.0);
        ui.painter().fill(screen, 0.0, Color::black(a));
        if ui.interact(ui.make_id("dim"), screen, Sense::Click).clicked && st.leaving.is_none() {
            leave = Some(Leave::Close);
        }
    });

    // The card: bottom centre, 84 % of the height, in a column on wide windows.
    let inset = screen.max.y - ctx.safe_area.max.y;
    let width = (area.width() - 20.0).min(WIDEST);
    let height = 0.84 * screen.height() - inset;
    let drag_up = (-st.drag).max(0.0);
    let rest = Rect::from_min_size(
        vec2(area.center().x - width * 0.5, screen.max.y - 10.0 - inset - height),
        vec2(width, height),
    );
    let slide = (1.0 - appear) * (height + 10.0 + inset) + st.drag.max(0.0);
    let stretch = 1.0 + drag_up / screen.height() * 0.04;
    let card = rest.translate(vec2(0.0, slide)).scale_from_center(stretch, stretch);

    let layer = ctx.layer(Id::new("quick preview card"), Order::Modal);
    let mut ui = Ui::new(ctx, layer, Id::new("quick preview card ui"), card);
    ui.clip = card;
    // The card swallows taps.
    ui.interact(ui.make_id("swallow"), card, Sense::Hover);
    ui.painter().fill(card, 34.0, paper);

    let view = states::view_of(&doc, st.unlocked);
    if view != st.shown {
        // A change of state (a file unlocked) fades in from the paper.
        st.shown_since = ui.ctx.time;
        st.shown = view;
    }
    match view {
        View::Ready => content(&mut ui, card, &doc, data, ink, paper),
        View::Picture => states::picture(&mut ui, &mut st.look, card),
        View::Map => states::map(&mut ui, &mut st.look, card, &doc, data, ink),
        View::Password => {
            if states::password(&mut ui, &mut st.pw, &mut st.wrong, card, ink) {
                st.unlocked = true;
            }
        }
        View::Failed => {
            if states::failed(&mut ui, card, ink) && st.leaving.is_none() {
                leave = Some(Leave::Close);
            }
        }
    }
    let fade = ((ui.ctx.time - st.shown_since) / 0.28).clamp(0.0, 1.0) as f32;
    if fade < 1.0 {
        ui.ctx.request_repaint();
        ui.painter().fill(card, 34.0, paper.fade(1.0 - fade));
    }

    // The header's ground, then the header over it.
    let ground = Rect::from_min_size(card.min, vec2(card.width(), HEADER));
    ui.painter().gradient(ground, Corner::Radius(34.0), paper, paper.fade(0.0), vec2(0.0, 1.0));
    let more_out = header(&mut ui, st, card, &doc, ink, &mut leave);

    // Open, at the foot.
    let open = Rect::from_center_size(vec2(card.center().x, card.max.y - 18.0 - 25.0), vec2(150.0, 50.0));
    if matches!(view, View::Ready | View::Picture | View::Map) {
        ui.in_rect("qp open", open, |ui| {
            // A picture is opened to edit it.
            let b = if view == View::Picture {
                Button::new("Edit").icon(Icon::Sliders)
            } else {
                Button::new("Open")
            };
            if ui.add(b.tinted(SKY).large()).clicked() && st.leaving.is_none() {
                leave = Some(Leave::Open);
            }
        });
    }

    // Share, Save and Open with belong to the activity the card runs in; in
    // the app itself they only say what they would do.
    let external = data.preview_external;
    match more_out {
        Some(i) if external => ask(ctx, ["share", "save", "with"][i.min(2)]),
        Some(0) => ctx.toast(Some(Icon::Share), "Choose where to share"),
        Some(1) => {
            ctx.toast(Some(Icon::Download), "Saved to Downloads");
            ctx.haptic(Feel::Confirm);
        }
        Some(_) => ctx.toast(Some(Icon::Link), "Choose an app to open it with"),
        None => {}
    }
    if ctx.input.take_key(Key::Escape) && st.leaving.is_none() {
        leave = Some(Leave::Close);
    }
    if let Some(l) = leave.filter(|_| st.leaving.is_none()) {
        st.leaving = Some((ctx.time, l));
        ctx.haptic(if l == Leave::Open { Feel::Tap } else { Feel::Fall });
    }
    // Gone: the screen it was opened over, or the full one.
    if let Some((t0, l)) = st.leaving
        && (ctx.time - t0) as f32 >= fluid::DISMISS * mult * if l == Leave::Open { 0.5 } else { 1.0 }
    {
        st.opened = None;
        match l {
            // Started by another app: Close ends the card's activity, Open
            // hands the file to the app's own.
            Leave::Close if external => {
                st.gone = true;
                ctx.host_commands.push(rust_glass::context::HostCommand::Close);
            }
            Leave::Open if external => {
                st.gone = true;
                ask(ctx, "expand");
            }
            Leave::Close => {
                if !nav.back() {
                    nav.replace(Route::Home);
                }
            }
            Leave::Open => {
                data.touch_recent(id);
                // A picture goes to the photo editor, a map to the map, a
                // file to the screen that shows its kind.
                let route = match view {
                    View::Picture => data.photos.first().map(|p| Route::PhotoEditor(p.id)),
                    View::Map => data.maps.first().map(|m| Route::MindMap(m.id)),
                    _ => None,
                };
                nav.replace(route.unwrap_or_else(|| crate::launch::full_route(doc.kind, id)));
            }
        }
    }
}

/// The handle, the name and what it is, More and Close; the vertical drag.
/// Returns the item of the More menu that was picked.
fn header(
    ui: &mut Ui,
    st: &mut State,
    card: Rect,
    doc: &Document,
    ink: Color,
    leave: &mut Option<Leave>,
) -> Option<usize> {
    let top = card.min.y;
    // The drag of the header.
    let head = Rect::from_min_size(card.min, vec2(card.width(), HEADER));
    let r = ui.interact(ui.make_id("header drag"), head, Sense::Drag);
    st.held = r.held;
    if r.held {
        st.drag += r.delta.y;
        let now = if st.drag > CLOSE_DRAG {
            1
        } else if st.drag < -OPEN_DRAG {
            -1
        } else {
            0
        };
        if now != st.crossed {
            ui.ctx.haptic(Feel::Tick);
            st.crossed = now;
        }
    }
    if r.released && st.leaving.is_none() {
        *leave = match st.crossed {
            1 => Some(Leave::Close),
            -1 => Some(Leave::Open),
            _ => None,
        };
        st.crossed = 0;
    }
    // The handle.
    ui.painter().fill(
        Rect::from_center_size(vec2(card.center().x, top + 8.0 + 2.5), vec2(36.0, 5.0)),
        Corner::Capsule,
        ink.fade(0.2),
    );
    // The buttons: Close at the end, More before it, 38 points each.
    let b = 38.0;
    let y = top + 8.0 + 5.0 + 8.0;
    let close = Rect::from_min_size(vec2(card.max.x - 14.0 - b, y), Vec2::splat(b));
    let more = Rect::from_min_size(vec2(close.min.x - 8.0 - b, y), Vec2::splat(b));
    ui.in_rect("qp close", close, |ui| {
        if ui.add(Button::icon_only(Icon::Close).back_beat()).clicked() && st.leaving.is_none() {
            *leave = Some(Leave::Close);
        }
    });
    let mut picked = None;
    ui.in_rect("qp more", more, |ui| {
        let mut done = false;
        let m = MenuButton::new("").icon(Icon::Ellipsis).menu_width(230.0).show(ui, |ui| {
            for (i, (label, icon)) in
                [("Share", Icon::Share), ("Save to Downloads", Icon::Download), ("Open with", Icon::Link)]
                    .iter()
                    .enumerate()
            {
                if ui.add(MenuItem::new(label).icon(*icon)).clicked() {
                    picked = Some(i);
                    done = true;
                }
            }
        });
        if done {
            ui.ctx.set_popup(m.id, false);
        }
    });
    // The title and what it is.
    let text_w = more.min.x - (card.min.x + 22.0) - 12.0;
    let t = ui.layout_text(&doc.title(), &Face::Outfit(600).at(15.0).truncate(text_w));
    let s = ui.layout_text(&subtitle(doc), &TextStyle::new(11.5).truncate(text_w));
    let ty = y + b * 0.5 - (t.size.y + s.size.y) * 0.5;
    ui.painter().text(vec2(card.min.x + 22.0, ty), &t, ink);
    ui.painter().text(vec2(card.min.x + 22.0, ty + t.size.y), &s, ink.fade(0.65));
    picked
}

/// The pages, the deck or the grid, scrolling under the header and the pill.
fn content(ui: &mut Ui, card: Rect, doc: &Document, data: &mut Data, ink: Color, paper: Color) {
    let dark = ui.ctx.theme.dark;
    let page_paper = if dark { Color::rgb(0.118, 0.141, 0.165) } else { Color::WHITE };
    let body = Rect { min: card.min + vec2(12.0, 0.0), max: card.max - vec2(12.0, 0.0) };
    let id = doc.id;
    let office =
        (doc.kind != DocKind::Pdf && doc.kind != DocKind::Sheets).then(|| data.office(id).cloned()).flatten();
    let doc = doc.clone();
    ui.in_rect("qp content", body, |ui| {
        ScrollArea::new().id("qp scroll").hide_bars().insets(HEADER, FOOT).show(ui, |ui| {
            ui.spacing = 10.0;
            let w = ui.available_width();
            match (&office, doc.kind) {
                (Some(o), DocKind::Slides) => {
                    for (i, s) in o.slides.iter().enumerate() {
                        let r = ui.allocate(vec2(w, w / (16.0 / 9.0)));
                        if r.intersects(&ui.clip) {
                            ui.painter().shadow(r.translate(vec2(0.0, 3.0)), 12.0, 12.0, Color::black(0.2));
                            slides::paint(ui, r, s, i, o.slides.len(), dark, 12.0);
                        }
                    }
                }
                (Some(o), _) => {
                    // One long sheet of paper: headings in the serif, the rest in Jakarta.
                    let inner = w - 36.0;
                    let mut layouts = Vec::new();
                    for p in &o.paras {
                        let style = if p.style == crate::mock_office::ParaStyle::Heading {
                            Face::Serif.at(20.0)
                        } else {
                            Face::Jakarta(400).at(13.5)
                        };
                        layouts.push(ui.layout_text(&p.text, &style.wrap(inner)));
                    }
                    let total: f32 = layouts.iter().map(|l| l.size.y + 8.0).sum::<f32>() + 36.0;
                    let r = ui.allocate(vec2(w, total));
                    ui.painter().fill(r, 8.0, page_paper);
                    let mut y = r.min.y + 18.0;
                    for l in &layouts {
                        if y + l.size.y > ui.clip.min.y - 40.0 && y < ui.clip.max.y + 40.0 {
                            ui.painter().text(vec2(r.min.x + 18.0, y), l, ink);
                        }
                        y += l.size.y + 8.0;
                    }
                }
                (None, DocKind::Sheets) => grid(ui, w, page_paper, ink, paper),
                (None, _) => {
                    // A PDF's pages, drawn as the mock draws them: a title bar and lines of text.
                    for page in 0..doc.pages.max(1) {
                        let r = ui.allocate(vec2(w, w * 1.294));
                        if !r.intersects(&ui.clip) {
                            continue;
                        }
                        ui.painter().shadow(r.translate(vec2(0.0, 2.0)), 6.0, 10.0, Color::black(0.16));
                        ui.painter().fill(r, 6.0, page_paper);
                        let line = ink.fade(0.12);
                        ui.painter().fill(
                            Rect::from_min_size(r.min + vec2(w * 0.1, w * 0.1), vec2(w * 0.45, 12.0)),
                            3.0,
                            ink.fade(0.45),
                        );
                        let mut y = r.min.y + w * 0.1 + 34.0;
                        let mut k = page * 7 + 3;
                        while y < r.max.y - w * 0.1 {
                            k = k.wrapping_mul(1103515245).wrapping_add(12345);
                            let len = 0.55 + ((k >> 16) % 40) as f32 / 100.0;
                            ui.painter().fill(
                                Rect::from_min_size(vec2(r.min.x + w * 0.1, y), vec2((w * 0.8) * len, 6.0)),
                                3.0,
                                line,
                            );
                            y += 15.0;
                        }
                    }
                }
            }
        });
    });
}

/// A workbook's first sheet: letters over the columns, numbers down the rows.
fn grid(ui: &mut Ui, w: f32, cell_bg: Color, ink: Color, paper: Color) {
    let cols = 4usize;
    let cw = (w / cols as f32).floor();
    let (rows, rh) = (24usize, 34.0);
    let r = ui.allocate(vec2(w, rows as f32 * rh + 30.0));
    ui.painter().fill(r, 8.0, cell_bg);
    let line = ink.fade(0.1);
    for c in 0..cols {
        let l = ui.layout_text(
            &((b'A' + c as u8) as char).to_string(),
            &TextStyle::new(12.0).weight(Weight::Semibold),
        );
        ui.painter().text(
            vec2(r.min.x + c as f32 * cw + cw * 0.5 - l.size.x * 0.5, r.min.y + 7.0),
            &l,
            ink.fade(0.55),
        );
    }
    ui.painter().fill(Rect::from_min_size(r.min, vec2(w, 30.0)), 0.0, paper.fade(0.5));
    for row in 0..rows {
        let y = r.min.y + 30.0 + row as f32 * rh;
        ui.painter().fill(Rect::from_min_size(vec2(r.min.x, y), vec2(w, 1.0)), 0.0, line);
        for c in 0..cols {
            let text = if c == 0 {
                format!("Item {}", row + 1)
            } else {
                format!("{}", (row * 37 + c * 91) % 900 + 100)
            };
            let l = ui.layout_text(&text, &TextStyle::new(13.0));
            ui.painter().text(vec2(r.min.x + c as f32 * cw + 10.0, y + (rh - l.size.y) * 0.5), &l, ink);
        }
    }
    for c in 1..cols {
        ui.painter().fill(
            Rect::from_min_size(vec2(r.min.x + c as f32 * cw, r.min.y), vec2(1.0, r.height())),
            0.0,
            line,
        );
    }
}
