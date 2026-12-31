//! The frame of a page that scrolls: a glass back button, the title large on
//! the wallpaper below it, and a column that keeps to a readable width.

use rust_glass::geometry::smoothstep;
use rust_glass::prelude::*;
use rust_glass::widgets::menu::MenuButton;
use rust_glass::widgets::scroll::scroll_offset;

use super::doc_shell::{self, BUTTON, Metrics, Symbol};
use super::fonts::Face;
use super::text;
use crate::screens::viewer::icons::Glyph;

/// The scrolling page every screen of a stack of settings shares, after
/// iOS 26: a glass Back circle that stays put, the large title scrolling
/// away under it and coming back small beside it. `f` draws the content
/// under the title. Returns `true` on the beat after Back was tapped.
pub fn page(ctx: &mut Context, area: Rect, id: &'static str, title: &str, f: impl FnOnce(&mut Ui)) -> bool {
    let rect = Rect { min: area.min + vec2(16.0, 0.0), max: area.max - vec2(16.0, 0.0) };
    let mut back = false;
    let top = scroll_top(ctx, area);
    region(ctx, id, Rect { min: vec2(rect.min.x, top), max: rect.max }, |ui| {
        let off = scroll_offset(ui, id).y;
        ScrollArea::new().id(id).fade(FADE, 28.0).hide_bars().insets(FADE, 28.0).content_width(560.0).show(
            ui,
            |ui| {
                ui.spacing = 6.0;
                large_title(ui, title, Face::Outfit(600));
                f(ui);
                ui.space(28.0);
            },
        );
        back = bar(ui, area, id, title, Face::Outfit(600), off);
    });
    back
}

/// How far content dissolves under the bar.
pub const FADE: f32 = 28.0;

/// Where a page under [`bar`] starts scrolling: halfway down the Back circle,
/// so nothing runs sharply under it or the small title.
pub fn scroll_top(ctx: &Context, area: Rect) -> f32 {
    Metrics::new(ctx, area).top + BUTTON * 0.5 + 2.0
}

/// The large title at the head of a page's scrolling column.
pub fn large_title(ui: &mut Ui, title: &str, face: Face) {
    text::page_title_in(ui, title, face);
}

/// The navigation bar over a page: the Back circle, and the title small in
/// the middle once the large one has scrolled (`off` points) out of sight.
/// Returns `true` on the beat after Back was tapped.
pub fn bar(ui: &mut Ui, area: Rect, id: &str, title: &str, face: Face, off: f32) -> bool {
    let m = Metrics::new(ui.ctx, area);
    let back_at = m.leading(0);
    let clip = ui.clip;
    ui.clip = ui.ctx.screen;
    let back = doc_shell::circle(
        ui,
        back_at,
        Id::new(("screen back", id)),
        Symbol::Glyph(Glyph::BackBar),
        crate::i18n::tr("common_back"),
        false,
        true,
    );
    small_title(ui, area, title, face, smoothstep(34.0, 54.0, off));
    ui.clip = clip;
    if back {
        // The page leaves on the next frame: ask for it now.
        ui.ctx.request_repaint();
        ui.ctx.request_relayout();
    }
    back
}

/// The title in the middle of the navigation bar, `t` (0..1) shown: there
/// only once the large one is gone, so the two are never both half seen.
pub fn small_title(ui: &mut Ui, area: Rect, title: &str, face: Face, t: f32) {
    if t <= 0.01 {
        return;
    }
    let m = Metrics::new(ui.ctx, area);
    let room = (area.width() - 2.0 * (m.side + BUTTON + 12.0)).max(60.0);
    let l = ui.layout_text(title, &face.at(doc_shell::TITLE).truncate(room));
    let at = vec2(area.center().x, m.leading(0).center().y) - l.size * 0.5;
    let dark = text::backdrop_dark(ui.ctx);
    ui.painter().text(at, &l, doc_shell::title_ink(dark).fade(t));
}

/// The menu button at the top right of the desk and its pages: the library's
/// menu button, with the Kotlin app's four dots in place of three.
pub fn dots_menu(ui: &mut Ui, width: f32, f: impl FnOnce(&mut Ui)) -> Response {
    let response = MenuButton::new("").icon(Icon::FourDots).menu_width(width).show(ui, f);
    ui.ctx.access_label(response.id, "Menu");
    response
}

/// The middle of `area` when it is wider than `max` points: a column, as the
/// bars and rows of a phone-sized layout keep to on a tablet or a desktop
/// window. A narrower `area` is returned as it is.
pub fn column(area: Rect, max: f32) -> Rect {
    if area.width() <= max {
        return area;
    }
    Rect {
        min: vec2(area.center().x - max * 0.5, area.min.y),
        max: vec2(area.center().x + max * 0.5, area.max.y),
    }
}
