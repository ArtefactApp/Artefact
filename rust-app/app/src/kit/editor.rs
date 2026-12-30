//! The frame the note and the to-do editors share: a page that scrolls, a
//! Back button and a More menu above it, the title and the date, the row of
//! pictures, and the glass toolbar that floats over the keyboard.

use rust_glass::Painter;
use rust_glass::prelude::*;
use rust_glass::widgets::press::flat_press;
use rust_glass::widgets::scroll::{scroll_offset, set_scroll_offset};

use super::field::Field;
use super::glyph_button::GlyphGroup;
use super::glyphs::Glyph;
use super::text;
use crate::mock::Stamp;
use crate::screens::photo_editor::thumb::{self, Thumb};

/// Space at both sides of the page.
pub const MARGIN: f32 = 16.0;
/// Space between the toolbar and the foot of the screen (or the keyboard).
const TOOLBAR_GAP: f32 = 14.0;

/// The ink of text that sits on the wallpaper.
pub fn ink(ctx: &Context) -> Color {
    Surface::Content { dark: ctx.theme.dark }.text_color()
}

/// Where the toolbar of `n` buttons goes: centered, at the foot of `area`.
pub fn toolbar_rect(ctx: &Context, area: Rect, n: usize) -> Rect {
    let (h, cell, _) = super::glyph_button::group_metrics(ctx, true);
    let w = cell * n as f32;
    let bottom = area.max.y - TOOLBAR_GAP;
    Rect::from_min_size(vec2(area.center().x - w * 0.5, bottom - h), vec2(w, h))
}

/// How far the page keeps clear of the toolbar at its foot.
pub fn toolbar_clearance(ctx: &Context) -> f32 {
    super::glyph_button::group_metrics(ctx, true).0 + TOOLBAR_GAP + 24.0
}

/// The toolbar: one piece of glass with a button per item (glyph, label,
/// whether it has anything to do). Returns the index of the one tapped.
pub fn toolbar(ctx: &mut Context, area: Rect, items: &[(Glyph, &str, bool)]) -> Option<usize> {
    let rect = toolbar_rect(ctx, area, items.len());
    let id = Id::new("editor toolbar");
    let layer = ctx.layer(id, Order::Bar);
    let mut ui = Ui::new(ctx, layer, id, rect);
    GlyphGroup::new(items).large().show(&mut ui)
}

/// The scrolling page of an editor in `area`. `f` draws the content; it may
/// ask for a caret to be kept in sight with [`reveal`].
pub fn page<R>(ctx: &mut Context, area: Rect, id: &'static str, f: impl FnOnce(&mut Ui) -> R) -> R {
    let rect = Rect { min: area.min + vec2(MARGIN, 0.0), max: area.max - vec2(MARGIN, 0.0) };
    let clear = toolbar_clearance(ctx);
    region(ctx, id, rect, |ui| {
        let out = ScrollArea::new()
            .id("editor page")
            .fade(20.0, 28.0)
            .hide_bars()
            .insets(8.0, clear)
            .content_width(560.0)
            .show(ui, |ui| {
                ui.spacing = 6.0;
                f(ui)
            });
        // The caret the content asked to see: scroll to it, from out here,
        // where the area is named.
        let want: Option<Rect> = ui.ctx.take(Id::new("editor reveal"));
        if let Some(caret) = want {
            let clear = toolbar_clearance(ui.ctx);
            follow_caret(ui, rect.min.y + 60.0, rect.max.y - clear - 8.0, caret);
        }
        out
    })
}

/// A page as [`page`] draws it, on a whole `screen` under the document
/// viewers' bars: it keeps `top` and `bottom` clear and `margin` at the sides.
/// The caret asked for with [`reveal`] stays between them.
pub fn page_in<R>(
    ctx: &mut Context,
    screen: Rect,
    id: &'static str,
    (top, bottom): (f32, f32),
    margin: f32,
    f: impl FnOnce(&mut Ui) -> R,
) -> R {
    let rect = Rect { min: screen.min + vec2(margin, 0.0), max: screen.max - vec2(margin, 0.0) };
    region(ctx, id, rect, |ui| {
        let out = ScrollArea::new()
            .id("editor page")
            // The shell's band softens the top edge.
            .fade(0.0, 28.0)
            .hide_bars()
            .insets(top, bottom)
            .content_width(560.0)
            .show(ui, |ui| {
                ui.spacing = 6.0;
                f(ui)
            });
        let want: Option<Rect> = ui.ctx.take(Id::new("editor reveal"));
        if let Some(caret) = want {
            follow_caret(ui, rect.min.y + top, rect.max.y - bottom, caret);
        }
        out
    })
}

/// Asks the page to scroll so that `caret` (in points) stays clear of the
/// toolbar and the keyboard. Call it from the content of [`page`].
pub fn reveal(ctx: &mut Context, caret: Rect) {
    ctx.set(Id::new("editor reveal"), Some(caret));
}

/// Scrolls the page of an editor so the caret stays in view between `top`
/// and `bottom`. `ui` is the one that holds the page.
fn follow_caret(ui: &mut Ui, top: f32, bottom: f32, caret: Rect) {
    let shift = if caret.min.y < top {
        caret.min.y - top
    } else if caret.max.y > bottom {
        caret.max.y - bottom
    } else {
        0.0
    };
    if shift.abs() > 0.5 {
        let at = scroll_offset(ui, "editor page");
        set_scroll_offset(ui, "editor page", vec2(at.x, (at.y + shift).max(0.0)));
        ui.ctx.request_repaint();
    }
}

/// The Back button at the left and the More menu at the right. `menu` draws
/// the items of the menu. Returns `true` on the beat after Back was tapped,
/// and the id of the menu button (close the menu with it).
pub fn header(ui: &mut Ui, menu: impl FnOnce(&mut Ui)) -> (bool, Id) {
    ui.space(10.0);
    let h = ui.ctx.theme.control_height;
    let row = ui.allocate(vec2(ui.available_width(), h));
    let mut back = false;
    ui.in_rect("editor back", Rect::from_min_size(row.min, Vec2::splat(h)), |ui| {
        back = ui.add(Button::icon_only(Icon::ChevronLeft).back_beat()).clicked();
    });
    let at = Rect::from_min_size(vec2(row.max.x - h - 2.0, row.min.y), Vec2::splat(h));
    let mut menu_id = Id::new("editor more");
    ui.in_rect("editor more", at, |ui| {
        menu_id = MenuButton::new("").icon(Icon::Ellipsis).menu_width(236.0).show(ui, menu).id;
    });
    if back {
        // The page leaves on the next frame: ask for it now.
        ui.ctx.request_repaint();
        ui.ctx.request_relayout();
    }
    (back, menu_id)
}

/// The title of the note or list: big and bold, straight on the wallpaper.
pub fn title<'a>(ui: &mut Ui, id: Id, text: &'a mut String, hint: &'a str) -> Field<'a> {
    let ink = ink(ui.ctx);
    let size = ui.ctx.theme.title_size + 12.0;
    Field::new(id, text)
        .hint(hint)
        .style(TextStyle::new(size).weight(Weight::ExtraBold))
        .ink(ink)
        .hint_ink(ink.fade(0.32))
        .shaded(true)
}

/// The line under the title: when it was last edited.
pub fn date_line(ui: &mut Ui, stamp: Stamp) {
    ui.space(4.0);
    let style = TextStyle::new(ui.ctx.theme.caption_size + 1.0);
    ui.padded(vec2(0.0, 0.0), |ui| {
        text::on_wallpaper(ui, &stamp.date_time(), style, 0.6);
    });
}

/// A picture for the mock notes: a soft gradient from the seed.
pub fn mock_picture(p: &mut Painter, rect: Rect, corner: impl Into<Corner>, seed: u32) {
    let h = (seed as f32 * 0.137).fract();
    let a = Color::from_hsv(h, 0.42, 0.97);
    let b = Color::from_hsv((h + 0.14).fract(), 0.6, 0.86);
    p.gradient(rect, corner, a, b, vec2(0.7, 1.0));
}

/// What was done to the pictures of a note.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picture {
    /// Tapped: open it in the photo editor. The index in the row.
    Open(usize),
    /// Its remove button was tapped.
    Remove(usize),
}

/// A row of pictures that scrolls sideways, each with a remove button.
pub fn pictures(ui: &mut Ui, thumbs: &[Thumb]) -> Option<Picture> {
    if thumbs.is_empty() {
        return None;
    }
    ui.space(16.0);
    let (w, h) = (150.0, 120.0);
    let mut done = None;
    ScrollArea::horizontal().id("editor pictures").height(h + 12.0).hide_bars().show(ui, |ui| {
        ui.spacing = 12.0;
        for (i, thumb) in thumbs.iter().enumerate() {
            let rect = ui.allocate(vec2(w, h));
            let hit = ui.interact(ui.make_id(("picture", i)), rect, Sense::Click);
            let sink = flat_press(ui.ctx, &hit);
            let shown = rect.scale_from_center(sink, sink);
            thumb::paint(ui, shown, 22.0, thumb);
            if let Some(n) = ui.access(hit.id, rust_glass::accessibility::Role::Button, rect) {
                n.label("Open the picture");
            }
            if hit.clicked {
                done = Some(Picture::Open(i));
            }
            let b = ui.ctx.theme.control_height * 0.8;
            let at = Rect::from_min_size(vec2(shown.max.x - b - 6.0, shown.min.y + 6.0), Vec2::splat(b));
            ui.in_rect(("remove picture", i), at, |ui| {
                if ui.add(Button::icon_only(Icon::Close).small().clear()).clicked() {
                    done = Some(Picture::Remove(i));
                }
            });
        }
    });
    done
}
