//! The rows of the list: a paper thumbnail, the name and when it was
//! changed, a star and a ⋯ that opens the file menu, or a tick circle while
//! files are being selected.

use crate::i18n::tr;
use rust_glass::haptics::Feel;
use rust_glass::motion::{fluid, glass};
use rust_glass::prelude::*;
use rust_glass::widgets::popup::{popup, popup_progress};
use rust_glass::widgets::press::LONG_PRESS;

use super::actions;
use super::glyphs::{self, Glyph, Mark};
use super::menu;
use super::model;
use crate::kit::rows::List;
use crate::mock::{Data, DocKind, Document};
use crate::shell::Nav;

/// Height of a row.
pub const ROW_H: f32 = 76.0;
/// Size of the paper thumbnail.
const THUMB: Vec2 = Vec2 { x: 40.0, y: 52.0 };
/// A tap target at the end of a row.
const BOX: f32 = 44.0;
/// Where the text of a row starts, so the hairlines can start there too.
const TEXT_AT: f32 = 14.0 + 40.0 + 14.0;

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
    let mut p = ui.painter();
    p.fill(rect, 6.0, paper);
    let inner = rect.shrink2(vec2(6.0, 7.0));
    match kind {
        DocKind::Sheets => {
            // A grid, with a header band.
            let head = Rect::from_min_size(inner.min, vec2(inner.width(), 5.0));
            p.fill(head, 1.5, accent.fade(0.85));
            for i in 1..5 {
                let y = inner.min.y + 5.0 + i as f32 * 6.0;
                p.fill(Rect::from_min_size(vec2(inner.min.x, y), vec2(inner.width(), 1.0)), 0.0, line);
            }
            let x = inner.min.x + inner.width() * 0.42;
            p.fill(Rect::from_min_size(vec2(x, inner.min.y + 5.0), vec2(1.0, 30.0)), 0.0, line);
        }
        DocKind::Slides => {
            let slide = Rect::from_min_size(inner.min, vec2(inner.width(), inner.width() * 0.62));
            p.fill(slide, 3.0, accent.fade(0.25));
            p.fill(
                Rect::from_min_size(slide.min + vec2(3.0, 3.5), vec2(slide.width() * 0.5, 3.0)),
                1.5,
                accent,
            );
            for i in 0..3 {
                let w = if i == 2 { 0.55 } else { 1.0 };
                let y = slide.max.y + 5.0 + i as f32 * 5.0;
                p.fill(Rect::from_min_size(vec2(inner.min.x, y), vec2(inner.width() * w, 2.5)), 1.25, line);
            }
        }
        _ => {
            if kind != DocKind::Text {
                p.fill(Rect::from_min_size(inner.min, vec2(inner.width() * 0.62, 3.5)), 1.75, accent);
            }
            for i in 0..5 {
                let w = if i == 4 { 0.55 } else { 1.0 };
                let y = inner.min.y + 8.0 + i as f32 * 5.5;
                p.fill(Rect::from_min_size(vec2(inner.min.x, y), vec2(inner.width() * w, 2.5)), 1.25, line);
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

/// One row. While selecting, a tick circle replaces the star and ⋯; `recent`
/// is whether the file menu offers "Remove from recent".
pub fn file_row(
    ui: &mut Ui,
    list: &mut List,
    nav: &mut Nav,
    data: &mut Data,
    doc: &Document,
    select: Select,
    recent: bool,
) {
    let (selecting, selected) = (select.on, select.chosen);
    // Clean appearance: the hairline runs from the panel's edge, not from the name.
    let hairline = if data.prefs.clean { 14.0 } else { TEXT_AT };
    let r = list.custom(ui, ROW_H, ("file row", doc.id.0), hairline);
    let rect = r.rect;

    // A finger that rests on the row selects it.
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

    // The look: a highlight while pressed or chosen.
    let accent = ui.ctx.theme.accent;
    let held = ui.ctx.animate_bool(r.id.with("held"), r.held, rust_glass::animation::Tuning::SNAP);
    let chosen = ui.ctx.animate_bool(r.id.with("chosen"), selected, rust_glass::animation::Tuning::SNAP);
    let fill = ui.surface.fill_color();
    let (ink, soft) = (ui.surface.text_color(), ui.surface.secondary_color());
    let hl = rect.shrink2(vec2(6.0, 2.0));
    {
        let mut p = ui.painter();
        p.fill(hl, 14.0, accent.alpha(0.14 * chosen));
        p.fill(hl, 14.0, fill.fade(held));
    }

    // The trailing controls: the star and the ⋯, or the tick circle.
    let trailing = if selecting { BOX } else { BOX + 40.0 };
    let end =
        Rect::from_min_size(vec2(rect.max.x - 2.0 - BOX, rect.center().y - BOX * 0.5), Vec2::splat(BOX));
    let thumb_rect = Rect::from_min_size(vec2(rect.min.x + 14.0, rect.center().y - THUMB.y * 0.5), THUMB);
    thumb(ui, thumb_rect, doc.kind);

    // The name and its meta.
    let x = rect.min.x + TEXT_AT;
    let text_w = (rect.max.x - trailing - 8.0 - x).max(40.0);
    let name = ui.layout_text(
        &doc.title(),
        &TextStyle::new(ui.ctx.theme.body_size + 1.0).weight(Weight::Semibold).wrap(text_w).max_lines(2),
    );
    let meta = ui
        .layout_text(&model::meta(doc), &TextStyle::new(ui.ctx.theme.caption_size).wrap(text_w).max_lines(1));
    let block = name.size.y + 2.0 + meta.size.y;
    let top = rect.center().y - block * 0.5;
    {
        let mut p = ui.painter();
        p.text(vec2(x, top), &name, ink);
        p.text(vec2(x, top + name.size.y + 2.0), &meta, soft);
    }

    let id = r.id;
    if selecting {
        tick(ui, id, end.center(), selected);
    } else {
        // The star, then the ⋯ that opens the file menu.
        let more = end;
        let star_at = Rect::from_min_size(vec2(more.min.x - 40.0, more.min.y), vec2(40.0, BOX));
        if star(ui, id.with("star"), star_at, doc.starred, false)
            && let Some(d) = data.documents.iter_mut().find(|d| d.id == doc.id)
        {
            d.starred = !d.starred;
        }
        let menu_id = id.with("menu");
        let b = ui.interact(id.with("more"), more, Sense::Click);
        if let Some(n) = ui.access(b.id, rust_glass::accessibility::Role::Button, more) {
            n.label(format!("More options for {}", doc.title()));
        }
        if b.clicked {
            ui.ctx.set_popup(menu_id, true);
        }
        let sink = ui.ctx.animate(b.id.with("sink"), if b.held { 0.85 } else { 1.0 }, fluid::press_in());
        let gone = rust_glass::geometry::smoothstep(0.0, 0.22, popup_progress(ui.ctx, menu_id));
        let dots_color = soft.fade(1.0 - gone);
        let c = more.center();
        {
            let mut p = ui.painter();
            for dy in [-5.5f32, 0.0, 5.5] {
                p.fill(
                    Rect::from_center_size(c + vec2(0.0, dy * sink), Vec2::splat(3.6 * sink)),
                    Corner::Capsule,
                    dots_color,
                );
            }
        }
        let doc_id = doc.id;
        let width = menu::width(ui.ctx);
        popup(ui.ctx, menu_id, more, width, |ui| {
            menu::file_menu(ui, menu_id, doc_id, recent, data, nav)
        });
    }

    // What the tap does.
    if long {
        actions::with(ui.ctx, |s| s.toggle(doc.id));
    } else if r.clicked && !fired {
        if selecting {
            actions::with(ui.ctx, |s| s.toggle(doc.id));
        } else {
            actions::open(nav, data, doc.id);
        }
    }
    if let Some(n) = ui.access(r.id, rust_glass::accessibility::Role::Button, rect) {
        n.label(doc.title());
    }
}
