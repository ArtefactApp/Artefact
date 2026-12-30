//! The Markup palette, after iOS 27's on the owner's iPhone: one wide panel
//! of glass 20 points in from the sides and 21 above the foot, 100 tall with
//! a small grabber, the drawing tools standing in a row that scrolls
//! sideways (the chosen one raised), then the colour button and Add (+).
//!
//! It grows out of the bottom bar's two groups as one drop of glass when a
//! viewer enters Markup (`Palette::mode` with the groups' places in
//! `Palette::from`) and folds back into them when it leaves. The grabber, or
//! a swipe down, folds it into a round button at the leading corner that
//! shows the tool in use; a tap opens it again.
//!
//! The caller says what the tools are ([`Slot`]) and draws the popovers out
//! of the places [`Out`] gives. Sizes measured on the owner's iPhone (O6):
//! panel 388 by 100 on a 428 point screen, tools 48 points apart, the first
//! 64 in, an idle tool's top 28 below the panel's, the chosen one 14 higher;
//! the colour button's middle 71 from the end, Add's 33, each 28.6 across.

use rust_glass::accessibility::Role;
use rust_glass::context::Cursor;
use rust_glass::geometry::smoothstep;
use rust_glass::material::GlassShape;
use rust_glass::motion::glass;
use rust_glass::path::{LineCap, Path, Stroke};
use rust_glass::prelude::*;
use rust_glass::widgets::popup::{fill_alpha, fold_offset, glyph_alpha};
use rust_glass::widgets::press::{PressEffect, flat_press};

pub use crate::kit::tool_art::{Art, Look, TextMark};
use crate::kit::tool_art;

/// Room from the screen's sides and foot.
pub const SIDE: f32 = 20.0;
pub const FOOT: f32 = 21.0;
/// The panel's height and corners.
pub const HEIGHT: f32 = 100.0;
const CORNER: f32 = 31.0;
/// The tools: the first one's middle from the panel's start, between two.
const FIRST: f32 = 64.2;
const PITCH: f32 = 48.0;

/// The id of the palette's popover `which`, so a button can follow its menu.
pub fn popover_id(which: &'static str) -> Id {
    Id::new(("markup popover", which))
}

/// The + button's flat disc.
pub fn plus_fill(dark: bool) -> Color {
    if dark { Color::white(0.24) } else { Color::black(0.12) }
}
/// An idle tool's top under the panel's top; the chosen one stands higher.
const REST_TOP: f32 = 28.3;
const RAISE: f32 = 14.0;
/// The colour button's and Add's middles from the panel's end, and their size.
const WHEEL_END: f32 = 71.1;
const PLUS_END: f32 = 33.2;
const BUTTON: f32 = 28.6;
/// The grabber: its size and its middle under the panel's top.
const GRABBER: Vec2 = Vec2 { x: 21.5, y: 2.9 };
const GRABBER_Y: f32 = 6.6;
/// The folded palette: a round button this size at the leading corner.
pub const FOLDED: f32 = 80.0;

/// A tool of the palette.
#[derive(Clone, Copy, Debug)]
pub struct Slot<'a> {
    pub art: Art,
    /// Its name, which a screen reader says.
    pub label: &'a str,
    pub look: Look,
    /// The tool in use (or a ruler that is out): it stands raised.
    pub raised: bool,
}

/// What the palette shows.
pub struct Palette<'a> {
    pub tools: &'a [Slot<'a>],
    /// The colour in use, in the colour button's middle.
    pub color: Color,
    /// Folded into the round button.
    pub folded: bool,
    /// 0: still the bottom bar's groups; 1: the palette.
    pub mode: f32,
    /// Where the bottom bar's two groups are, for it to grow out of.
    pub from: [Option<Rect>; 2],
    /// 0 in place; 1 stepped down out of the way (a keyboard, a note bar).
    pub aside: f32,
    /// The tool the folded button shows.
    pub current: usize,
}

/// What the palette did, and where its parts are for popovers.
#[derive(Clone, Debug, Default)]
pub struct Out {
    /// A tool was tapped.
    pub tool: Option<usize>,
    pub wheel: bool,
    pub plus: bool,
    /// Asked to fold away (`true`) or to open (`false`).
    pub fold: Option<bool>,
    /// Each tool's place on screen.
    pub tools: Vec<Rect>,
    pub wheel_rect: Rect,
    pub plus_rect: Rect,
    /// The panel at rest.
    pub rect: Rect,
}

/// Where the palette rests on a screen whose safe area is `area`: over the
/// gesture bar's room as iOS's sits over the home indicator's (21 points up
/// with 34 of inset), but clear of a navigation bar of buttons.
pub fn place(screen: Rect, area: Rect) -> Rect {
    let below = (screen.max.y - area.max.y).max(0.0);
    let foot = if below > 36.0 { below + 8.0 } else { FOOT };
    Rect {
        min: vec2(screen.min.x + SIDE, screen.max.y - foot - HEIGHT),
        max: vec2(screen.max.x - SIDE, screen.max.y - foot),
    }
}

fn lerp_rect(a: Rect, b: Rect, t: f32) -> Rect {
    Rect { min: a.min + (b.min - a.min) * t, max: a.max + (b.max - a.max) * t }
}

/// The folded button, at the leading corner of the panel's foot.
fn folded_rect(rest: Rect) -> Rect {
    Rect::from_min_size(vec2(rest.min.x, rest.max.y - FOLDED), Vec2::splat(FOLDED))
}

/// Draws the palette over the screen whose safe area is `area`.
pub fn show(ctx: &mut Context, area: Rect, p: &Palette) -> Out {
    let id = Id::new("markup palette");
    let screen = ctx.screen;
    let rest = place(screen, area);
    let mut out = Out { rect: rest, ..Default::default() };
    let mode = p.mode;
    if mode <= 0.002 {
        return out;
    }
    // Settles straight into place: no swing past it.
    let tune = ctx.tuning(Tuning::new(0.34, 1.0));
    let fold = ctx.animate_bool(id.with("fold"), p.folded, tune);
    let aside = p.aside.clamp(0.0, 1.0);
    let drop = aside * (screen.max.y - rest.min.y + 12.0);
    let body = lerp_rect(rest, folded_rect(rest), fold).translate(vec2(0.0, drop));
    let corner = CORNER + (FOLDED * 0.5 - CORNER) * fold;

    let layer = ctx.layer(id, Order::Bar);
    let mut ui = Ui::new(ctx, layer, id, screen);
    let live = mode > 0.9 && aside < 0.1;
    if live {
        // The pages under it take no touch.
        ui.ctx.interact(id.with("block"), body, Rect::EVERYTHING, layer, Sense::Hover);
    }

    // One drop of glass: the two groups grow into the panel and fuse.
    let m = mode.clamp(0.0, 1.0);
    let shapes: Vec<GlassShape> = if m < 0.999 && p.from.iter().any(Option::is_some) {
        p.from
            .iter()
            .flatten()
            .map(|r| {
                let r = lerp_rect(*r, body, m);
                // Round ended all the way, easing to the panel's own corners only as it lands:
                // never a box on the way.
                let ends = r.height() * 0.5;
                let c = ends + (corner - ends) * smoothstep(0.75, 1.0, m);
                GlassShape::new(r, Corner::Radius(c.min(r.height() * 0.5)))
            })
            .collect()
    } else {
        vec![GlassShape::new(body, Corner::Radius(corner))]
    };
    let presence = if p.from.iter().any(Option::is_some) { 1.0 } else { smoothstep(0.0, 0.5, mode) };
    let mut g = Glass::group(shapes, ui.ctx.theme.regular).fuse(16.0).presence(presence * (1.0 - aside));
    let a = ui.ctx.prepare_glass(id, &mut g, true);
    ui.painter().glass(&g);
    let dark = ui.ctx.theme.dark;
    let ink = a.surface().text_color();

    // What it holds comes in once the glass has most of its shape, and
    // leaves first.
    let content = smoothstep(0.45, 0.95, mode) * (1.0 - aside);
    let open = content * (1.0 - smoothstep(0.0, 0.45, fold));
    let shut = content * smoothstep(0.55, 1.0, fold);
    let rise = (1.0 - smoothstep(0.45, 0.95, mode)) * 18.0;

    let wheel_c = vec2(body.max.x - WHEEL_END, body.center().y + rise);
    let plus_c = vec2(body.max.x - PLUS_END, body.center().y + rise);
    out.wheel_rect = Rect::from_center_size(wheel_c, Vec2::splat(44.0));
    out.plus_rect = Rect::from_center_size(plus_c, Vec2::splat(44.0));

    if open > 0.004 {
        ui.opacity = open;
        // The grabber, and a swipe down from the top, fold it away.
        let grab = Rect::from_center_size(vec2(body.center().x, body.min.y + GRABBER_Y), GRABBER);
        let grabber_ink = if dark { Color::white(0.3) } else { Color::black(0.16) };
        ui.painter().fill(grab, Corner::Capsule, grabber_ink);
        // A 44 point target round it; the tools, laid out after, keep their
        // tips where the two meet.
        let hit = Rect::from_center_size(grab.center(), vec2(120.0, 44.0));
        let gid = id.with("grabber");
        let r = ui.interact(gid, hit, Sense::Drag);
        if let Some(n) = ui.access(gid, Role::Button, hit) {
            n.label("Minimize the tools");
        }
        let down = r.pointer.or(ui.ctx.input.pointer).map_or(0.0, |q| q.y - ui.ctx.input.press_origin.y);
        if live && (r.clicked || (r.released && down > 16.0)) {
            ui.ctx.haptic(Feel::Tap);
            out.fold = Some(true);
        }

        // The tools, in a row that scrolls sideways under the colour button.
        let strip = Rect {
            min: vec2(body.min.x, body.min.y + 14.0),
            max: vec2(wheel_c.x - BUTTON * 0.5 - 10.0, body.max.y),
        };
        let n = p.tools.len().max(1);
        let roomy = FIRST * 2.0 + PITCH * (n - 1) as f32 - 28.0;
        // Tighter on a narrow phone, so every tool shows whole and nothing scrolls.
        let (first, pitch, content_w) = if roomy <= strip.width() {
            (FIRST, PITCH, roomy)
        } else {
            (28.0, ((strip.width() - 56.0) / (n - 1).max(1) as f32).min(PITCH), strip.width())
        };
        let mut tapped = None;
        let mut rects = Vec::with_capacity(p.tools.len());
        ui.in_rect("tools", strip, |ui| {
            ScrollArea::horizontal()
                .id("markup palette tools")
                .width(strip.width())
                .height(strip.height())
                .content_width(content_w)
                .fade_sides(0.0, 0.0)
                .hide_bars()
                .show(ui, |ui| {
                    let row = ui.allocate(vec2(content_w, strip.height()));
                    for (i, slot) in p.tools.iter().enumerate() {
                        let x = row.min.x + first + pitch * i as f32;
                        let cell = Rect { min: vec2(x - pitch * 0.5, row.min.y), max: vec2(x + pitch * 0.5, row.max.y) };
                        let tid = ui.make_id(("tool", i));
                        let res = ui.interact(tid, cell, Sense::Click);
                        if let Some(n) = ui.access(tid, Role::Button, cell) {
                            n.label(slot.label);
                            if slot.raised {
                                n.selected(true);
                            }
                        }
                        ui.ctx.focusable(tid);
                        if res.hovered {
                            ui.ctx.cursor = Cursor::Pointer;
                        }
                        if res.clicked && live {
                            ui.ctx.haptic(Feel::Tick);
                            tapped = Some(i);
                        }
                        let up = ui.ctx.animate_bool(tid.with("up"), slot.raised, tune);
                        let k = flat_press(ui.ctx, &res);
                        let top = body.min.y + REST_TOP - RAISE * up + rise + (1.0 - k) * 6.0;
                        let text = slot.look.opacity.map(|o| {
                            ui.layout_text(&format!("{o}"), &TextStyle::new(9.5).weight(Weight::Semibold))
                        });
                        let mut pt = ui.painter();
                        // Cut off at the panel's own outline, as Preview cuts them.
                        let inside = pt.add_mask(body, Corner::Radius(corner), false, Default::default());
                        pt.with_mask(inside, |pt| tool_art::draw(pt, slot.art, x, top, body.max.y, &slot.look, text));
                        rects.push(Rect { min: vec2(x - 24.0, top), max: vec2(x + 24.0, body.max.y) });
                    }
                });
        });
        out.tool = tapped;
        out.tools = rects;

        // The colour in use, and Add.
        let wid = id.with("wheel");
        let wr = ui.interact(wid, out.wheel_rect, Sense::Click);
        let wg = PressEffect::update(ui.ctx, &wr, 1.0);
        if let Some(n) = ui.access(wid, Role::ColorWell, out.wheel_rect) {
            n.label("Colors");
        }
        ui.ctx.focusable(wid);
        if wr.clicked && live {
            ui.ctx.haptic(Feel::Tap);
            out.wheel = true;
        }
        // Each button is its menu while that is out, and comes back with it.
        let wheel_id = popover_id("color");
        let wheel_shown = glyph_alpha(ui.ctx, wheel_id, 0.22);
        let wheel_at = wheel_c + fold_offset(ui.ctx, wheel_id);
        let opacity = ui.opacity;
        ui.opacity = opacity * wheel_shown;
        let mut pt = ui.painter();
        tool_art::color_wheel(&mut pt, wheel_at, BUTTON * wg.scale, p.color, dark);
        ui.opacity = opacity;

        let pid = id.with("plus");
        let pr = ui.interact(pid, out.plus_rect, Sense::Click);
        let pg = PressEffect::update(ui.ctx, &pr, 1.0);
        if let Some(n) = ui.access(pid, Role::Button, out.plus_rect) {
            n.label("Add");
        }
        ui.ctx.focusable(pid);
        if pr.clicked && live {
            ui.ctx.haptic(Feel::Tap);
            out.plus = true;
        }
        let d = BUTTON * pg.scale;
        let add_id = popover_id("add");
        let under = fill_alpha(ui.ctx, add_id);
        let shown = glyph_alpha(ui.ctx, add_id, 0.22);
        let at = plus_c + fold_offset(ui.ctx, add_id);
        let disc = Rect::from_center_size(at, Vec2::splat(d));
        let fill = plus_fill(dark);
        let mut pt = ui.painter();
        pt.fill(disc, Corner::Capsule, fill.fade(under));
        plus(&mut pt, at, 12.0 * pg.scale, ink.fade(shown));
        ui.opacity = 1.0;
    }

    // Folded: the tool in use in a round button; a tap opens it again.
    if shut > 0.004 {
        ui.opacity = shut;
        let fid = id.with("folded");
        let fr = ui.interact(fid, body, Sense::Click);
        if let Some(n) = ui.access(fid, Role::Button, body) {
            n.label("Show the tools");
        }
        ui.ctx.focusable(fid);
        if fr.clicked && live {
            ui.ctx.haptic(Feel::Tap);
            out.fold = Some(false);
        }
        if let Some(slot) = p.tools.get(p.current) {
            let mut pt = ui.painter();
            let m = pt.add_mask(body, Corner::Capsule, false, Default::default());
            pt.with_mask(m, |pt| {
                tool_art::draw(pt, slot.art, body.center().x, body.min.y + 16.0, body.max.y + 4.0, &slot.look, None);
            });
        }
    }
    out
}

/// A plus, `size` points across, in heavy strokes.
fn plus(p: &mut rust_glass::Painter, c: Vec2, size: f32, color: Color) {
    let h = size * 0.5;
    let mut path = Path::new();
    path.move_to(c - vec2(h, 0.0));
    path.line_to(c + vec2(h, 0.0));
    path.move_to(c - vec2(0.0, h));
    path.line_to(c + vec2(0.0, h));
    p.stroke_path(&path, &Stroke::new(2.2).cap(LineCap::Round), color);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_sits_where_the_iphone_puts_it() {
        // The owner's iPhone, 428 by 926: 19.7 to 407.7 across, 805.1 to
        // 905.2 down.
        let screen = rust_glass::rect(0.0, 0.0, 428.0, 926.0);
        let area = rust_glass::rect(0.0, 47.0, 428.0, 859.0);
        let r = place(screen, area);
        assert!((r.min.x - 20.0).abs() < 0.5 && (r.max.x - 408.0).abs() < 0.5, "{r:?}");
        assert!((r.max.y - 905.0).abs() < 0.5 && (r.height() - 100.0).abs() < 0.5, "{r:?}");
        // Clear of a three button navigation bar.
        let area = rust_glass::rect(0.0, 28.0, 412.0, 816.0);
        let r = place(rust_glass::rect(0.0, 0.0, 412.0, 892.0), area);
        assert!((r.max.y - 836.0).abs() < 0.5, "{r:?}");
    }
}
