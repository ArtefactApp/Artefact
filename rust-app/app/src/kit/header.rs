//! The frame of a page that scrolls: a glass back button, the title large on
//! the wallpaper below it, and a column that keeps to a readable width.

use rust_glass::prelude::*;

use super::fonts::Face;
use super::text;

/// The scrolling page every screen of a stack of settings shares: `f` draws
/// the content under the header. Returns `true` on the beat after Back was
/// tapped.
pub fn page(ctx: &mut Context, area: Rect, id: &'static str, title: &str, f: impl FnOnce(&mut Ui)) -> bool {
    let rect = Rect { min: area.min + vec2(16.0, 0.0), max: area.max - vec2(16.0, 0.0) };
    let mut back = false;
    region(ctx, id, rect, |ui| {
        ScrollArea::new().id(id).fade(20.0, 28.0).hide_bars().insets(8.0, 28.0).content_width(560.0).show(ui, |ui| {
            ui.spacing = 6.0;
            back = screen_header(ui, title);
            f(ui);
            ui.space(28.0);
        });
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
