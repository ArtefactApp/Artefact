//! The frame every tool screen shares: a Back button, the title (large on
//! the wallpaper, or in the bar beside Back), the content that scrolls, and
//! an action at the foot.

use rust_glass::prelude::*;
use rust_glass::widgets::scroll::{scroll_offset, set_scroll_offset};

use super::swap;
use crate::kit::text;

/// Space at both sides of the page.
pub const MARGIN: f32 = 16.0;
/// Space under the foot of the page.
const FOOT: f32 = 14.0;
/// How far the content dissolves into the top and the bottom of its room.
const FADE_TOP: f32 = 18.0;
const FADE_BOTTOM: f32 = 26.0;

/// Where the title goes.
#[derive(Clone, Copy)]
pub enum Title<'a> {
    /// Large, on the wallpaper under the bar.
    Large(&'a str),
    /// In the bar, beside Back. The number is the room the bar's other end
    /// takes, in points.
    Bar(&'a str, f32),
}

/// How the action at the foot sits.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Foot {
    /// No action.
    None,
    /// At the lower right.
    Right,
    /// Across the page.
    Wide,
}

/// What a frame reports.
#[derive(Default)]
pub struct Out {
    /// Back was tapped (on the beat after the tap).
    pub back: bool,
    /// The action was tapped.
    pub action: bool,
}

/// The action of a frame: its label and whether it can be tapped.
pub struct Action<'a> {
    pub label: &'a str,
    pub enabled: bool,
    pub foot: Foot,
}

/// Lays out one tool screen in `area`. `trailing` fills the bar at its right
/// end; `content` scrolls between the title and the action, and is told how
/// tall the room for it is.
#[allow(clippy::too_many_arguments)]
pub fn show(
    ctx: &mut Context,
    area: Rect,
    id: &'static str,
    title: Title,
    action: Action,
    trailing: impl FnOnce(&mut Ui),
    content: impl FnOnce(&mut Ui, f32),
) -> Out {
    let mut out = Out::default();
    let rect = Rect { min: area.min + vec2(MARGIN, 0.0), max: area.max - vec2(MARGIN, 0.0) };
    let control = ctx.theme.control_height;
    region(ctx, id, rect, |ui| {
        // The foot first: its height says how much room the content has.
        let foot_h = match action.foot {
            Foot::None => 0.0,
            _ => control * 1.36 + 10.0 + FOOT,
        };
        // The head: Back, the title, what trails.
        let head_box = Rect { min: rect.min, max: vec2(rect.max.x, rect.min.y + 400.0) };
        let (back, head) = ui.in_rect_sized("head", head_box, |ui| {
            ui.space(10.0);
            let bar = Rect::from_min_size(ui.next_pos(), vec2(ui.available_width(), control));
            let back = ui.in_rect("back", bar, |ui| {
                ui.add(Button::icon_only(Icon::ChevronLeft).back_beat()).clicked()
            });
            if let Title::Bar(label, reserve) = title {
                let at = Rect { min: bar.min + vec2(control + 14.0, 0.0), max: bar.max - vec2(0.0, 0.0) };
                let style = TextStyle::new(ui.ctx.theme.title_size - 4.0)
                    .weight(Weight::Bold)
                    .truncate((at.width() - reserve).max(60.0));
                let height = ui.layout_text("Ag", &style).size.y;
                let dark = text::backdrop_dark(ui.ctx);
                let ink = Surface::Content { dark }.text_color();
                let top = vec2(at.min.x, at.min.y + (control - height) * 0.5);
                swap::text(ui, "bar title", label, &style, top, ink, true, dark);
            }
            ui.in_rect("trailing", bar, |ui| ui.horizontal_right(trailing));
            ui.allocate(vec2(1.0, control));
            if let Title::Large(label) = title {
                ui.space(2.0);
                text::page_title(ui, label);
            }
            back
        });
        if back {
            out.back = true;
            ui.ctx.request_repaint();
            ui.ctx.request_relayout();
        }
        let top = rect.min.y + head.y + 8.0;
        let bottom = rect.max.y - foot_h;
        let body = Rect { min: vec2(rect.min.x, top), max: vec2(rect.max.x, bottom.max(top + 40.0)) };
        ui.ctx.set(body_id(id), body);
        ui.in_rect("body", body, |ui| {
            // A list being dragged near an edge asks for the area to move.
            let nudge: f32 = ui.ctx.take(nudge_id(id));
            if nudge != 0.0 {
                let at = scroll_offset(ui, id);
                set_scroll_offset(ui, id, vec2(at.x, (at.y + nudge).max(0.0)));
                ui.ctx.request_repaint();
            }
            // What scrolls dissolves into the edges instead of being cut by
            // them; at rest it sits clear of the fade.
            let area = ScrollArea::new().id(id).height(body.height()).hide_bars();
            area.fade(FADE_TOP, FADE_BOTTOM).insets(FADE_TOP, FADE_BOTTOM).show(ui, |ui| {
                ui.spacing = 6.0;
                content(ui, body.height() - FADE_TOP - FADE_BOTTOM);
            });
        });
        if action.foot != Foot::None {
            let big = control * 1.36;
            let strip =
                Rect::from_min_size(vec2(rect.min.x, rect.max.y - FOOT - big), vec2(rect.width(), big));
            ui.in_rect("foot", strip, |ui| {
                let width = match action.foot {
                    Foot::Wide => Some(strip.width()),
                    _ => None,
                };
                let go = |ui: &mut Ui| {
                    let mut b = Button::new(action.label).prominent().large().min_width(120.0);
                    if let Some(w) = width {
                        b = b.width(w);
                    }
                    ui.add_enabled(action.enabled, |ui| ui.add(b)).clicked()
                };
                out.action = if width.is_some() { go(ui) } else { ui.horizontal_right(go) };
            });
        }
    });
    out
}

/// A pill-sized action for the bar: the library's prominent button, quiet
/// until there is something to do.
pub fn bar_action(ui: &mut Ui, label: &str, enabled: bool) -> bool {
    ui.add_enabled(enabled, |ui| ui.add(Button::new(label).prominent().min_width(86.0))).clicked()
}

/// Where a screen's room for its content is, kept for it to read.
fn body_id(id: &'static str) -> Id {
    Id::new(("tool body", id))
}

fn nudge_id(id: &'static str) -> Id {
    Id::new(("tool nudge", id))
}

/// The room the content of the screen `id` had in the last frame.
pub fn body_of(ctx: &mut Context, id: &'static str) -> Option<Rect> {
    ctx.try_get(body_id(id))
}

/// Asks the screen `id` to scroll its content by `dy` points in the next
/// frame: a list dragged to an edge.
pub fn scroll_by(ctx: &mut Context, id: &'static str, dy: f32) {
    ctx.set(nudge_id(id), dy);
    ctx.request_repaint();
}
