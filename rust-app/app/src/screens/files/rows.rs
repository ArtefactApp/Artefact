//! The rows of the list: a paper thumbnail, the name and when it was
//! changed, a star and a ⋯ that opens the file menu, or a tick circle while
//! files are being selected.

use crate::i18n::tr;
use rust_glass::haptics::Feel;
use rust_glass::motion::{fluid, glass};
use rust_glass::prelude::*;
use rust_glass::widgets::popup::{popup};
use rust_glass::widgets::press::LONG_PRESS;

use super::actions;
use super::glyphs::{self, Glyph, Mark};
use super::menu;
use super::model;
use crate::kit::rows::List;
use crate::mock::{Data, DocKind, Document};
use crate::shell::Nav;

/// Height of a row.
pub const ROW_H: f32 = 64.0;
/// Size of the paper thumbnail.
const THUMB: Vec2 = Vec2 { x: 34.0, y: 44.0 };
/// A tap target at the end of a row.
const BOX: f32 = 44.0;
/// Where the text of a row starts, so the hairlines can start there too.
const TEXT_AT: f32 = 14.0 + 34.0 + 14.0;

/// The colour a kind of file is marked with on its thumbnail.
pub fn kind_color(kind: DocKind) -> Color {
    match kind {
        DocKind::Pdf => Color::RED,
        DocKind::Word => Color::BLUE,
        DocKind::Sheets => Color::GREEN,
        DocKind::Slides => Color::ORANGE,
        DocKind::Text => Color::gray(0.55),
    }
}

/// A small page of paper with a mark of its kind and lines of text.
pub fn thumb(ui: &mut Ui, rect: Rect, kind: DocKind) {
    let paper = Color::rgb(0.985, 0.98, 0.97);
    let line = Color::black(0.10);
    let accent = kind_color(kind);
    let k = rect.height() / 52.0;
    let mut p = ui.painter();
    p.fill(rect, 6.0, paper);
    let inner = rect.shrink2(vec2(6.0, 7.0) * k);
    match kind {
        DocKind::Sheets => {
            // A grid, with a header band.
            let head = Rect::from_min_size(inner.min, vec2(inner.width(), 5.0 * k));
            p.fill(head, 1.5, accent.fade(0.85));
            for i in 1..5 {
                let y = inner.min.y + (5.0 + i as f32 * 6.0) * k;
                p.fill(Rect::from_min_size(vec2(inner.min.x, y), vec2(inner.width(), 1.0)), 0.0, line);
            }
            let x = inner.min.x + inner.width() * 0.42;
            p.fill(Rect::from_min_size(vec2(x, inner.min.y + 5.0 * k), vec2(1.0, 30.0 * k)), 0.0, line);
        }
        DocKind::Slides => {
            let slide = Rect::from_min_size(inner.min, vec2(inner.width(), inner.width() * 0.62));
            p.fill(slide, 3.0, accent.fade(0.25));
            p.fill(
                Rect::from_min_size(slide.min + vec2(3.0, 3.5) * k, vec2(slide.width() * 0.5, 3.0 * k)),
                1.5,
                accent,
            );
            for i in 0..3 {
                let w = if i == 2 { 0.55 } else { 1.0 };
                let y = slide.max.y + (5.0 + i as f32 * 5.0) * k;
                p.fill(Rect::from_min_size(vec2(inner.min.x, y), vec2(inner.width() * w, 2.5 * k)), 1.25 * k, line);
            }
        }
        _ => {
            if kind != DocKind::Text {
                p.fill(Rect::from_min_size(inner.min, vec2(inner.width() * 0.62, 3.5 * k)), 1.75 * k, accent);
            }
            for i in 0..5 {
                let w = if i == 4 { 0.55 } else { 1.0 };
                let y = inner.min.y + (8.0 + i as f32 * 5.5) * k;
                p.fill(Rect::from_min_size(vec2(inner.min.x, y), vec2(inner.width() * w, 2.5 * k)), 1.25 * k, line);
            }
        }
    }
    p.stroke(rect, 6.0, 1.0, Color::black(0.12));
}

/// The bare star of a row, or the star in a disc of the menu: a tap flips
/// it, and it pops. Returns whether it was tapped.
pub fn star(ui: &mut Ui, id: Id, rect: Rect, starred: bool, disc: bool) -> bool {
    let r = ui.interact(id, rect, Sense::Click);
    if let Some(n) = ui.access(r.id, rust_glass::accessibility::Role::Button, rect) {
        n.label(if starred { tr("home_unstar") } else { tr("home_star") });
    }
    let motion = ui.ctx.motion();
    let sink = ui.ctx.animate(id.with("sink"), if r.held { 0.86 } else { 1.0 }, fluid::press_in());
    // The pop: it snaps small, then springs back.
    let mut pop: Spring = ui.ctx.get(id.with("pop"));
    if r.clicked {
        pop.set(0.72);
        ui.ctx.haptic(if starred { Feel::Fall } else { Feel::Rise });
    }
    if pop.step(1.0, glass::pop(&motion), ui.ctx.dt) {
        ui.ctx.request_repaint();
    }
    ui.ctx.set(id.with("pop"), pop);
    let scale = sink * pop.value;
    let tone = ui.ctx.animate_bool(id.with("tone"), starred, rust_glass::animation::Tuning::SNAP);
    let c = rect.center();
    let mut glyph_color = ui.surface.tertiary_color().lerp(Color::YELLOW, tone);
    if disc {
        let well = ui.surface.fill_color().lerp(Color::YELLOW, tone);
        ui.painter().fill(
            Rect::from_center_size(c, Vec2::splat(rect.height() * 0.82 * scale)),
            Corner::Capsule,
            well,
        );
        glyph_color = ui.surface.secondary_color().lerp(Color::gray(0.12), tone);
    }
    let mark: Mark = if starred { Icon::Star.into() } else { Glyph::StarOutline.into() };
    glyphs::draw(ui, c, rect.height() * 0.46 * scale + if disc { 0.0 } else { 3.0 }, mark, glyph_color);
    r.clicked
}

/// The circle of a selection: filled with a tick when chosen.
fn tick(ui: &mut Ui, id: Id, c: Vec2, on: bool) {
    let t = ui.ctx.animate_bool(id.with("tick"), on, glass::pop(&ui.ctx.motion()));
    let accent = ui.ctx.theme.accent;
    let d = Rect::from_center_size(c, Vec2::splat(24.0));
    let faint = ui.surface.tertiary_color();
    let mut p = ui.painter();
    p.stroke(d.shrink(1.0), Corner::Capsule, 2.0, faint.fade(1.0 - t.clamp(0.0, 1.0)));
    if t > 0.01 {
        p.fill(d.scale_from_center(t, t), Corner::Capsule, accent);
        p.icon(c, 14.0 * t, Icon::Check, Color::WHITE);
    }
}

/// What the finger resting on a row has done.
#[derive(Clone, Copy, Default)]
struct Hold {
    since: f64,
    fired: bool,
}

/// Whether files are being selected, and whether this row is one of them.
#[derive(Clone, Copy)]
pub struct Select {
    pub on: bool,
    pub chosen: bool,
}

/// The first page of `doc` as a texture and its size, once the file has been
/// drawn; asked for only while its tile is on screen.
pub(crate) fn picture(ui: &mut Ui, data: &mut Data, doc: &Document, at: Rect) -> Option<(ImageId, Vec2)> {
    // A changed file asks again.
    let key = Id::new(("file picture", doc.id.0, doc.modified.0));
    let (mut held, failed): (Option<(ImageId, Vec2)>, bool) = ui.ctx.get(key);
    if held.is_none() && !failed && at.intersect(ui.ctx.screen).is_positive() {
        let mut failed = false;
        match data.backend.file_thumbnail(doc.id, 320) {
            crate::backend::Fetch::Ready(img) if img.width > 0 && img.height > 0 => {
                let size = vec2(img.width as f32, img.height as f32);
                let id = ui.ctx.add_image(img.width, img.height, img.rgba.clone());
                held = Some((id, size));
            }
            crate::backend::Fetch::Pending => {
                ui.ctx.request_repaint_after(std::time::Duration::from_millis(80));
            }
            _ => failed = true,
        }
        ui.ctx.set(key, (held, failed));
    }
    held
}

/// Height of a tile of the grid: the page, its name and its date.
pub const TILE_H: f32 = 182.0;
/// The page on a tile.
const PAGE: Vec2 = Vec2 { x: 82.0, y: 108.0 };

/// One file of the grid: a tap opens it, a long press selects it, and the ⋯
/// by its date opens its menu; `recent` offers "Remove from recent" there.
pub fn file_tile(
    ui: &mut Ui,
    rect: Rect,
    nav: &mut Nav,
    data: &mut Data,
    doc: &Document,
    select: Select,
    recent: bool,
) {
    let r = ui.interact(ui.make_id(("file tile", doc.id.0)), rect, Sense::Click);
    let now = ui.ctx.time;
    let mut hold: Hold = ui.ctx.get(r.id.with("hold"));
    if r.pressed {
        hold = Hold { since: now, fired: false };
    }
    let mut long = false;
    let still = ui.ctx.input.pointer.is_some_and(|p| (p - ui.ctx.input.press_origin).length() <= 8.0);
    if r.held && !hold.fired && still {
        if now - hold.since >= LONG_PRESS {
            hold.fired = true;
            long = true;
            ui.ctx.haptic(Feel::Bloom);
        } else {
            ui.ctx.request_repaint_after(std::time::Duration::from_secs_f64(
                LONG_PRESS - (now - hold.since) + 0.001,
            ));
        }
    }
    let fired = hold.fired;
    if r.released {
        hold.fired = false;
    }
    ui.ctx.set(r.id.with("hold"), hold);

    let dark = crate::screens::files::backdrop_dark(ui.ctx);
    let ink = if dark { Color::gray(0.97) } else { Color::gray(0.04) };
    let sink = ui.ctx.animate(r.id.with("sink"), if r.held { 0.94 } else { 1.0 }, fluid::press_in());
    let page = Rect::from_center_size(vec2(rect.center().x, rect.min.y + PAGE.y * 0.5 + 4.0), PAGE * sink);
    // The file's first page; the drawn paper until it is here.
    match picture(ui, data, doc, rect) {
        Some((image, size)) => {
            let fit = (PAGE.x / size.x).min(PAGE.y / size.y);
            let shown = Rect::from_center_size(page.center(), size * fit * sink);
            let mut p = ui.painter();
            p.shadow(shown, 8.0, 14.0, Color::black(0.16));
            p.fill(shown, 6.0, Color::WHITE);
            p.image(shown, 6.0, image, rust_glass::rect(0.0, 0.0, 1.0, 1.0), Color::WHITE);
            p.stroke(shown, 6.0, 1.0, Color::black(0.12));
        }
        None => {
            ui.painter().shadow(page, 8.0, 14.0, Color::black(0.16));
            thumb(ui, page, doc.kind);
        }
    }
    if select.chosen {
        let accent = ui.ctx.theme.accent;
        ui.painter().stroke(page.expand(2.0), 9.0, 2.5, accent);
    }
    if doc.starred && !select.on {
        ui.painter().icon(page.max - vec2(12.0, 12.0), 14.0, Icon::Star, Color::YELLOW);
    }
    if select.on {
        // A small mark at the page's foot, on white so it reads on any page.
        let at = page.max - vec2(14.0, 14.0);
        ui.painter().fill(Rect::from_center_size(at, Vec2::splat(22.0)), Corner::Capsule, Color::WHITE);
        tick(ui, r.id, at, select.chosen);
    }

    let text_w = rect.width() - 6.0;
    let name = ui.layout_text(
        &doc.title(),
        &TextStyle::new(13.5).weight(Weight::Medium).wrap(text_w).max_lines(2).align(TextAlign::Center),
    );
    let when = ui.layout_text(&doc.modified.when_label(), &TextStyle::new(12.0).wrap(text_w - 26.0).max_lines(1));
    let top = rect.min.y + PAGE.y + 12.0;
    let meta_y = top + name.size.y + 3.0;
    let dots = 24.0;
    let left = rect.center().x - (when.size.x + dots) * 0.5;
    {
        let mut p = ui.painter();
        p.text(vec2(rect.center().x - name.size.x * 0.5, top), &name, ink);
        if !select.on {
            p.text(vec2(left, meta_y), &when, ink.fade(0.6));
        }
    }
    if !select.on {
        let menu_id = r.id.with("menu");
        let c = vec2(left + when.size.x + dots * 0.5 + 2.0, meta_y + when.size.y * 0.5);
        let more = Rect::from_center_size(c, Vec2::splat(30.0));
        let b = ui.interact(r.id.with("more"), more, Sense::Click);
        if let Some(n) = ui.access(b.id, rust_glass::accessibility::Role::Button, more) {
            n.label(format!("More options for {}", doc.title()));
        }
        if b.clicked {
            ui.ctx.set_popup(menu_id, true);
        }
        let shown = rust_glass::widgets::popup::glyph_alpha(ui.ctx, menu_id, 0.22);
        rust_glass::widgets::popup::above_morph(ui, menu_id, |ui| {
            let mut p = ui.painter();
            for dx in [-4.5f32, 0.0, 4.5] {
                p.fill(Rect::from_center_size(c + vec2(dx, 0.0), Vec2::splat(3.0)), Corner::Capsule, ink.fade(0.6 * shown));
            }
        });
        let doc_id = doc.id;
        let width = menu::width(ui.ctx);
        popup(ui.ctx, menu_id, more, width, |ui| menu::file_menu(ui, menu_id, doc_id, recent, data, nav));
    }

    if long {
        actions::with(ui.ctx, |s| s.toggle(doc.id));
    } else if r.clicked && !fired {
        if select.on {
            actions::with(ui.ctx, |s| s.toggle(doc.id));
        } else {
            crate::shell::opening_from(page);
            actions::open(nav, data, doc.id);
        }
    }
    if let Some(n) = ui.access(r.id, rust_glass::accessibility::Role::Button, rect) {
        n.label(doc.title());
    }
}
