//! The frame of a page that scrolls: a glass back button, the title large on
//! the wallpaper below it, and a column that keeps to a readable width.

use rust_glass::prelude::*;
use rust_glass::widgets::menu::MenuButton;

use super::fonts::Face;
use super::text;

/// The scrolling page every screen of a stack of settings shares: `f` draws
/// the content under the header. Returns `true` on the beat after Back was
/// tapped.
pub fn page(ctx: &mut Context, area: Rect, id: &'static str, title: &str, f: impl FnOnce(&mut Ui)) -> bool {
    let rect = Rect { min: area.min + vec2(16.0, 0.0), max: area.max - vec2(16.0, 0.0) };
    let mut back = false;
    region(ctx, id, rect, |ui| {
        ScrollArea::new().id(id).fade(20.0, 28.0).hide_bars().insets(8.0, 28.0).content_width(560.0).show(
            ui,
            |ui| {
                ui.spacing = 6.0;
                back = screen_header(ui, title);
                f(ui);
                ui.space(28.0);
            },
        );
    });
    back
}

/// Draws the back button and the title. Returns `true` on the beat after the
/// button was tapped, so its press is seen before the screen leaves.
pub fn screen_header(ui: &mut Ui, title: &str) -> bool {
    screen_header_in(ui, title, Face::Outfit(600))
}

/// [`screen_header`] with the title in `face`.
pub fn screen_header_in(ui: &mut Ui, title: &str, face: Face) -> bool {
    ui.space(10.0);
    let back = ui.add(Button::icon_only(Icon::ChevronLeft).back_beat()).clicked();
    ui.space(2.0);
    text::page_title_in(ui, title, face);
    if back {
        // The page leaves on the next frame: ask for it now.
        ui.ctx.request_repaint();
        ui.ctx.request_relayout();
    }
    back
}

/// The menu button at the top right of the desk and its pages: the library's
/// menu button, with the Kotlin app's four dots in place of three.
pub fn dots_menu(ui: &mut Ui, width: f32, f: impl FnOnce(&mut Ui)) -> Response {
    let r = MenuButton::new("").menu_width(width).show(ui, f);
    // The dots go early in the morph, as the library's icon does.
    let t = rust_glass::widgets::popup::popup_progress(ui.ctx, r.id);
    let fade = 1.0 - rust_glass::geometry::smoothstep(0.0, 0.22, t);
    let ink = ui.surface.text_color().fade(fade);
    // Four dots of 2 points radius, 4.2 points from the middle (the Kotlin canvas),
    // on the button's glass as it is this frame: swollen by a press, they swell
    // and move with it, as the library's own icon does.
    let shape: Option<(u64, Rect)> = ui.ctx.get(r.id.with("shape"));
    let glass = shape.filter(|s| s.0 == ui.ctx.frame).map_or(r.rect, |s| s.1);
    let c = glass.center();
    let k = (glass.width() / r.rect.width().max(1.0)).clamp(0.8, 1.4);
    // While the menu is out or moving, the dots go above its glass, as the
    // library's icon does (under it they would be blurred). The rest of the
    // time they are plain content of the page, so they slide and are held with
    // it: that layer is not part of a sliding page, and would double the dots.
    let morphing = ui.ctx.popup_open(r.id) || t > 0.001;
    let mut p = if morphing { rust_glass::widgets::popup::over_morph(ui, r.id) } else { ui.painter() };
    for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        p.fill(
            Rect::from_center_size(c + vec2(dx, dy) * 4.2 * k, Vec2::splat(4.0 * k)),
            Corner::Capsule,
            ink,
        );
    }
    r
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
