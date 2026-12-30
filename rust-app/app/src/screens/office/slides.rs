//! The slides view: the deck in a pager that snaps to one slide at a time, the
//! speaker notes of the slide under it, and Present, which fills the screen
//! with the slides on black.

use rust_glass::accessibility::Role;
use rust_glass::input::Key;
use rust_glass::prelude::*;

use super::content::Pics;
use super::word::Cx;
use crate::kit::fonts::Face;
use crate::kit::pager::Pager;
use crate::mock_office::Slide;

/// A slide is 16 by 9 unless the deck says otherwise.
const RATIO: f32 = 16.0 / 9.0;

pub struct State {
    pub pager: Pager,
    /// Present mode: the slides fill the screen.
    pub present: bool,
    pub show: Pager,
    /// Close the show on the next frame (after a tap past the last slide).
    leave: bool,
    /// The pictures of the slides.
    pub pics: Pics,
    /// Width over height of a slide.
    pub ratio: f32,
}

impl Default for State {
    fn default() -> Self {
        Self::for_deck(1)
    }
}

impl State {
    /// A state for a deck of `n` slides.
    pub fn for_deck(n: usize) -> Self {
        Self {
            pager: Pager::new(n),
            present: false,
            show: Pager::new(n),
            leave: false,
            pics: Pics::default(),
            ratio: RATIO,
        }
    }

    /// The slide in front.
    pub fn page(&self) -> usize {
        self.pager.page()
    }

    /// Starts the show at the slide in front.
    pub fn start_show(&mut self, ctx: &Context) {
        self.present = true;
        self.leave = false;
        self.show.reset();
        let to = self.pager.page();
        self.show.go_to(ctx, to);
    }
}

/// The colours of slide `i`: the paper and the ink, from a hue that follows the index.
fn colors(i: usize, dark: bool) -> (Color, Color, Color, Color) {
    let hue = (0.58 + i as f32 * 0.071).fract();
    if i == 0 {
        (
            Color::from_hsv(hue, 0.62, 0.86),
            Color::from_hsv(hue + 0.1, 0.7, 0.58),
            Color::WHITE,
            Color::white(0.82),
        )
    } else if dark {
        (
            Color::from_hsv(hue, 0.35, 0.3),
            Color::from_hsv(hue + 0.06, 0.4, 0.2),
            Color::rgb(0.95, 0.95, 0.97),
            Color::white(0.78),
        )
    } else {
        (
            Color::from_hsv(hue, 0.1, 0.99),
            Color::from_hsv(hue + 0.06, 0.2, 0.93),
            Color::rgb(0.1, 0.11, 0.14),
            Color::rgb(0.25, 0.27, 0.32),
        )
    }
}

/// Draws slide `i` in `rect`: title in Fraunces, bullets in Jakarta, all
/// scaled with the rectangle, so it is the same slide at any size.
pub fn paint(ui: &mut Ui, rect: Rect, slide: &Slide, i: usize, count: usize, dark: bool, radius: f32) {
    let k = rect.width() / 360.0;
    let (a, b, ink, soft) = colors(i, dark);
    ui.painter().gradient(rect, radius, a, b, vec2(0.6, 1.0));
    let pad = 22.0 * k;
    if i == 0 {
        // The title slide: the title large, the lines under it.
        let t =
            ui.layout_text(&slide.title, &Face::FrauncesSlides.at(34.0 * k).wrap(rect.width() - pad * 2.0));
        let sub: Vec<_> = slide
            .bullets
            .iter()
            .map(|s| ui.layout_text(s, &Face::Jakarta(500).at(13.0 * k).wrap(rect.width() - pad * 2.0)))
            .collect();
        let total = t.size.y + 10.0 * k + sub.iter().map(|l| l.size.y + 3.0 * k).sum::<f32>();
        let mut y = rect.center().y - total * 0.5;
        ui.painter().text(vec2(rect.min.x + pad, y), &t, ink);
        y += t.size.y + 10.0 * k;
        for l in &sub {
            ui.painter().text(vec2(rect.min.x + pad, y), l, soft);
            y += l.size.y + 3.0 * k;
        }
    } else {
        // A bar of the slide's colour, the title, then the points.
        let bar = Rect::from_min_size(vec2(rect.min.x + pad, rect.min.y + pad), vec2(26.0 * k, 4.0 * k));
        ui.painter().fill(bar, Corner::Capsule, colors(i, false).1.fade(0.9));
        let t =
            ui.layout_text(&slide.title, &Face::FrauncesSlides.at(25.0 * k).wrap(rect.width() - pad * 2.0));
        let mut y = rect.min.y + pad + 14.0 * k;
        ui.painter().text(vec2(rect.min.x + pad, y), &t, ink);
        y += t.size.y + 14.0 * k;
        for s in &slide.bullets {
            let l =
                ui.layout_text(s, &Face::Jakarta(400).at(14.5 * k).wrap(rect.width() - pad * 2.0 - 16.0 * k));
            ui.painter().fill(
                Rect::from_center_size(vec2(rect.min.x + pad + 3.0 * k, y + 9.0 * k), Vec2::splat(5.0 * k)),
                Corner::Capsule,
                soft,
            );
            ui.painter().text(vec2(rect.min.x + pad + 16.0 * k, y), &l, soft);
            y += l.size.y + 8.0 * k;
        }
    }
    let n =
        ui.layout_text(&format!("{} / {}", i + 1, count), &TextStyle::new(10.0 * k).weight(Weight::Medium));
    ui.painter().text(
        vec2(rect.max.x - pad - n.size.x, rect.max.y - pad * 0.7 - n.size.y),
        &n,
        soft.fade(0.7),
    );
}

/// Draws a slide in `rect`: its picture over the paper it is drawn on, which
/// shows while the picture is on its way and fades as it comes.
pub fn paint_pic(ui: &mut Ui, rect: Rect, pic: Option<(ImageId, f32)>, dark: bool, radius: f32) {
    let paper = if dark { Color::rgb(0.14, 0.14, 0.16) } else { Color::rgb(0.94, 0.95, 0.97) };
    ui.painter().fill(rect, radius, paper);
    if let Some((image, a)) = pic {
        ui.painter().image(rect, radius, image, rust_glass::rect(0.0, 0.0, 1.0, 1.0), Color::WHITE.fade(a));
    }
}

/// The slide rectangle inside `area`, centered, as large as fits.
pub fn card(area: Rect, ratio: f32) -> Rect {
    let (w, h) = (area.width().max(1.0), area.height().max(1.0));
    let size = if w / h > ratio { vec2(h * ratio, h) } else { vec2(w, w / ratio) };
    Rect::from_center_size(area.center(), size)
}

/// Asks for the slides near `page`, `width` points wide, and takes what came.
fn pictures(st: &mut State, ctx: &mut Context, cx: &mut Cx, page: usize, width: f32) {
    if st.pics.receive(ctx, cx.be, cx.id, cx.info.generation) {
        ctx.request_repaint();
    }
    let n = cx.info.pages.len();
    let near: Vec<u32> =
        [page, page + 1, page.wrapping_sub(1)].into_iter().filter(|p| *p < n).map(|p| p as u32).collect();
    st.pics.trim(ctx, page);
    st.pics.want(ctx, cx.be, cx.id, cx.info, &near, width);
    if cx.be.busy() {
        ctx.request_repaint();
    }
}

/// The room under the slide the presenter notes keep, when shown.
const NOTES_ROOM: f32 = 170.0;
/// The room over the slide for "3 of 18".
const COUNT_ROOM: f32 = 34.0;

/// Where the slide sits in `area`, which keeps `top` and `bottom` clear for
/// the bars; `notes` (0 to 1) moves it up to make room for them.
pub fn place(area: Rect, top: f32, bottom: f32, ratio: f32, notes: f32) -> Rect {
    let avail = (area.height() - top - bottom - COUNT_ROOM - NOTES_ROOM * notes).max(80.0);
    let w = (area.width() - 20.0).clamp(80.0, super::SLIDE_MAX);
    let size = if w / avail > ratio { vec2(avail * ratio, avail) } else { vec2(w, w / ratio) };
    let y = area.min.y + top + COUNT_ROOM + avail * 0.5;
    Rect::from_center_size(vec2(area.center().x, y), size)
}

/// What was tapped on a slide's page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tapped {
    /// "3 of 18": the slides side by side.
    Count,
    /// The presenter notes: all of them.
    Notes,
}

/// The pager of slides: each slide on the desk, with its number over it and,
/// `notes_t` (0 to 1), its presenter notes under it as plain text.
pub fn show(
    st: &mut State,
    ctx: &mut Context,
    area: Rect,
    (top, bottom): (f32, f32),
    notes_t: f32,
    cx: &mut Cx,
) -> Option<Tapped> {
    let dark = ctx.theme.dark;
    let ratio = st.ratio;
    let rect = place(area, top, bottom, ratio, notes_t);
    let page_now = st.pager.page();
    pictures(st, ctx, cx, page_now, rect.width());
    let count = cx.info.pages.len();
    let generation = cx.info.generation;
    // The notes of the slide in front and its neighbours, which a swipe shows.
    let near: Vec<(usize, Option<String>)> = if notes_t > 0.001 {
        [page_now, page_now + 1, page_now.wrapping_sub(1)]
            .into_iter()
            .filter(|p| *p < count)
            .map(|p| (p, super::notes_ready(cx.be, cx.id, p)))
            .collect()
    } else {
        Vec::new()
    };
    let pics = &st.pics;
    let grey = if dark { Color::white(0.55) } else { Color::black(0.45) };
    let ink = if dark { Color::white(0.92) } else { Color::black(0.86) };
    let mut tapped = None;
    st.pager.show(ctx, "office slides", area, |ctx, page| {
        if page.index >= count {
            return;
        }
        let pic = pics.get(ctx, page.index);
        let gone = pic.is_none() && pics.failed(page.index, generation);
        // Each page is drawn at rest: the pager moves it.
        region(ctx, ("office slide", page.index), area, |ui| {
            let mut p = ui.painter();
            p.shadow(rect.translate(vec2(0.0, 4.0)), 6.0, 14.0, Color::black(if dark { 0.45 } else { 0.14 }));
            paint_pic(ui, rect, pic, dark, 6.0);
            if gone {
                let l = ui.layout_text("This slide couldn\u{2019}t be drawn.", &TextStyle::new(14.0).wrap(rect.width() - 32.0));
                ui.painter().text(rect.center() - l.size * 0.5, &l, grey);
            }
            let text = format!("{} of {}", page.index + 1, count);
            let l = ui.layout_text(&text, &TextStyle::new(13.0).weight(Weight::Medium));
            let at = vec2(rect.center().x, rect.min.y - COUNT_ROOM * 0.5);
            let label = Rect::from_center_size(at, l.size);
            ui.painter().text_centered(label, &l, grey, 1.0);
            if let Some(n) = ui.access(Id::new(("office count", page.index)), Role::Button, label.expand(12.0)) {
                n.label(format!("Slide {text}, show the slides"));
            }
            if page.tap.is_some_and(|t| label.expand(14.0).contains(t)) {
                tapped = Some(Tapped::Count);
            }
            if notes_t <= 0.001 {
                return;
            }
            let room = Rect {
                min: vec2(rect.min.x + 10.0, rect.max.y + 22.0),
                max: vec2(rect.max.x - 10.0, area.max.y - bottom),
            };
            let notes = near.iter().find(|n| n.0 == page.index).and_then(|n| n.1.as_deref());
            let head = ui.layout_text("Presenter Notes", &TextStyle::new(13.0).weight(Weight::Semibold));
            ui.painter().text(room.min, &head, grey.fade(notes_t));
            let (text, tone) = match notes {
                Some("") => ("This slide has no speaker notes.", grey),
                Some(n) => (n, ink),
                None => ("", grey),
            };
            let below = room.min.y + head.size.y + 8.0;
            let lines = ((room.max.y - below) / 20.0).floor().max(1.0) as usize;
            let l = ui.layout_text(text, &TextStyle::new(15.0).wrap(room.width()).max_lines(lines.min(100) as u16));
            ui.painter().text(vec2(room.min.x, below), &l, tone.fade(notes_t));
            if let Some(n) = ui.access(Id::new(("office notes", page.index)), Role::Button, room) {
                n.label("Speaker notes");
            }
            if page.tap.is_some_and(|t| room.contains(t)) {
                tapped = Some(Tapped::Notes);
            }
        });
    });
    tapped
}

/// Present: black, the slides fitted to the screen, a Close circle, the
/// count. A tap on the right 65% goes on, the left 35% goes back, a tap past
/// the last slide ends the show. Returns `true` when it ended.
pub fn present(st: &mut State, ctx: &mut Context, cx: &mut Cx) -> bool {
    crate::host::set_immersive(true);
    crate::host::keep_screen_on(true);
    let screen = ctx.screen;
    let dark = ctx.theme.dark;
    let count = cx.info.pages.len().max(1);
    let ratio = st.ratio;
    let front = st.show.page();
    pictures(st, ctx, cx, front, card(screen, ratio).width());
    region(ctx, "office present ground", screen, |ui| {
        ui.painter().fill(screen, 0.0, Color::BLACK);
    });
    let mut tap = None;
    let pics = &st.pics;
    st.show.show(ctx, "office show", screen, |ctx, page| {
        if page.tap.is_some() {
            tap = page.tap;
        }
        if page.index >= count {
            return;
        }
        let rect = card(screen, ratio);
        let pic = pics.get(ctx, page.index);
        region(ctx, ("office show slide", page.index), screen, |ui| {
            paint_pic(ui, rect, pic, dark, 0.0);
        });
    });
    let index = st.show.page();
    if let Some(at) = tap {
        if at.x > screen.min.x + screen.width() * 0.35 {
            if index + 1 >= count {
                st.leave = true;
            } else {
                st.show.go_to(ctx, index + 1);
            }
        } else if index > 0 {
            st.show.go_to(ctx, index - 1);
        }
    }
    // The counter, at the foot.
    let text = format!("{} of {}", index + 1, count);
    let l = ctx.text.layout(&text, &TextStyle::new(13.0).weight(Weight::Medium));
    let foot =
        Rect::from_center_size(vec2(screen.center().x, ctx.safe_area.max.y - 18.0 - l.size.y * 0.5), l.size);
    region(ctx, "office show count", foot.expand(6.0), |ui| {
        ui.painter().text_centered(foot, &l, Color::white(0.7), 1.0);
    });
    // Close, top left.
    let at = vec2(ctx.safe_area.min.x + 14.0, ctx.safe_area.min.y + 14.0);
    let size = ctx.theme.control_height;
    // On a layer above the pager's, so the pager does not take the press.
    let id = Id::new("office show close");
    let layer = ctx.layer(id, Order::Bar);
    let mut ui = Ui::new(ctx, layer, id, Rect::from_min_size(at, Vec2::splat(size)));
    let close = ui.add(Button::icon_only(Icon::Close).back_beat()).clicked();
    let escape = ctx.input.take_key(Key::Escape);
    let done = close || escape || st.leave;
    if done {
        st.present = false;
        st.leave = false;
    }
    done
}
