//! The slides view: the deck in a pager that snaps to one slide at a time, the
//! speaker notes of the slide under it, and Present, which fills the screen
//! with the slides on black.

use rust_glass::input::Key;
use rust_glass::prelude::*;

use crate::kit::fonts::Face;
use crate::kit::line_icons::{self, Line};
use crate::kit::pager::Pager;
use crate::mock_office::{OfficeDoc, Slide};

/// A slide is 16 by 9.
const RATIO: f32 = 16.0 / 9.0;

pub struct State {
    pub pager: Pager,
    /// Present mode: the slides fill the screen.
    pub present: bool,
    pub show: Pager,
    /// Close the show on the next frame (after a tap past the last slide).
    leave: bool,
}

impl Default for State {
    fn default() -> Self {
        Self { pager: Pager::new(1), present: false, show: Pager::new(1), leave: false }
    }
}

impl State {
    /// A state for a deck of `n` slides.
    pub fn for_deck(n: usize) -> Self {
        Self { pager: Pager::new(n), present: false, show: Pager::new(n), leave: false }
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

/// The slide rectangle inside `area`, centered, as large as fits.
pub fn card(area: Rect) -> Rect {
    let (w, h) = (area.width().max(1.0), area.height().max(1.0));
    let size = if w / h > RATIO { vec2(h * RATIO, h) } else { vec2(w, w / RATIO) };
    Rect::from_center_size(area.center(), size)
}

/// The pager of slides in `area`: each slide a card with a soft shadow.
pub fn show(st: &mut State, ctx: &mut Context, area: Rect, deck: &OfficeDoc) {
    let dark = ctx.theme.dark;
    let count = deck.slides.len();
    let slot = crate::kit::header::column(area, super::SLIDE_MAX).shrink2(vec2(18.0, 0.0));
    st.pager.show(ctx, "office slides", area, |ctx, page| {
        let Some(slide) = deck.slides.get(page.index) else { return };
        let rect = card(slot.translate(Vec2::ZERO));
        // Each page is drawn at rest: the pager moves it.
        region(ctx, ("office slide", page.index), area, |ui| {
            let mut p = ui.painter();
            p.shadow(rect.translate(vec2(0.0, 6.0)), 16.0, 22.0, Color::black(if dark { 0.5 } else { 0.22 }));
            paint(ui, rect, slide, page.index, count, dark, 16.0);
        });
    });
}

/// Present: black, the slides fitted to the screen, a Close circle, the
/// count. A tap on the right 65% goes on, the left 35% goes back, a tap past
/// the last slide ends the show. Returns `true` when it ended.
pub fn present(st: &mut State, ctx: &mut Context, deck: &OfficeDoc) -> bool {
    let screen = ctx.screen;
    let dark = ctx.theme.dark;
    let count = deck.slides.len().max(1);
    region(ctx, "office present ground", screen, |ui| {
        ui.painter().fill(screen, 0.0, Color::BLACK);
    });
    let mut tap = None;
    st.show.show(ctx, "office show", screen, |ctx, page| {
        if page.tap.is_some() {
            tap = page.tap;
        }
        let Some(slide) = deck.slides.get(page.index) else { return };
        let rect = card(screen);
        region(ctx, ("office show slide", page.index), screen, |ui| {
            paint(ui, rect, slide, page.index, count, dark, 0.0);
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

/// A small icon button used by the notes card.
pub fn notes_icon(ui: &mut Ui, center: Vec2, color: Color) {
    line_icons::draw(ui, center, 18.0, Line::Notes, color);
}
