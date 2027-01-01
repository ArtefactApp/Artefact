//! Markup mode, as iOS 27's Preview: the palette at the foot (pen, marker,
//! text marker, eraser, lasso, ruler, the colour button and Add), the
//! popovers that grow out of a tool tapped a second time, the colours, the
//! Add menu (text, signature, shapes, notes, a picture, a link), the ruler
//! on the page, the lasso, and the edit menu over a selected mark.
//!
//! Everything the old Draw, Highlight, Comment and Text bars offered is
//! here: ink colour, opacity and thickness, Snap to Shape, the eraser's size
//! (and Apple's object eraser), highlight, underline and strike through with
//! their colours, sticky and voice notes, text boxes with their size and
//! colour.

use rust_glass::accessibility::Role;
use rust_glass::geometry::smoothstep;
use rust_glass::path::{LineCap, LineJoin, Path, Stroke as Pen};
use rust_glass::prelude::*;
use rust_glass::widgets::menu::menu_divider;
use rust_glass::widgets::popup::{hand_over, popup, popup_from, publish_fill, publish_plain};
use rust_glass::widgets::press::flat_press;

use super::bar::{self, Face, Item};
use super::commit::{NotePrompt, TextPrompt, stroke_bounds};
use super::glyph::Mark;
use super::host::{EditHost, PageMap};
use super::layers::Ev;
use super::model::*;
use super::pickers;
use super::tools::*;
use super::{Annotator, Chrome};
use crate::kit::menu::{Cell, cells};
use crate::kit::markup_palette::{self as palette, Art, Look, Palette, Slot, TextMark};
use rust_glass::widgets::menu::MenuItem;

/// What Markup asks of the viewer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ask {
    /// A picture from Photos or the camera, at this point of this page.
    Image(usize, Vec2),
    /// Add Link: the viewer's own tool.
    Link,
}

/// Something of the Add menu, asked for from outside (a tool of the bar).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Add {
    Text,
    Note,
    VoiceNote,
    Signature,
    Shape(Shape),
}

/// A shape of Add Shape: lines of ink, so they move like a drawing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Line,
    Arrow,
    Rectangle,
    Oval,
    Bubble,
    Star,
}

impl Shape {
    const ALL: [Shape; 6] = [Shape::Line, Shape::Arrow, Shape::Rectangle, Shape::Oval, Shape::Bubble, Shape::Star];

    fn label(self) -> &'static str {
        match self {
            Shape::Line => "Line",
            Shape::Arrow => "Arrow",
            Shape::Rectangle => "Rectangle",
            Shape::Oval => "Oval",
            Shape::Bubble => "Speech Bubble",
            Shape::Star => "Star",
        }
    }

    fn mark(self) -> Mark {
        match self {
            Shape::Line => Mark::ShapeLine,
            Shape::Arrow => Mark::ShapeArrow,
            Shape::Rectangle => Mark::ShapeRect,
            Shape::Oval => Mark::ShapeOval,
            Shape::Bubble => Mark::ShapeBubble,
            Shape::Star => Mark::ShapeStar,
        }
    }

    /// Its strokes in a box `size` big about `c`.
    fn strokes(self, c: Vec2, size: Vec2) -> Vec<Vec<Vec2>> {
        let (w, h) = (size.x * 0.5, size.y * 0.5);
        let ellipse = |n: usize, rx: f32, ry: f32, at: Vec2| -> Vec<Vec2> {
            (0..=n)
                .map(|i| {
                    let a = i as f32 / n as f32 * std::f32::consts::TAU;
                    at + vec2(a.cos() * rx, a.sin() * ry)
                })
                .collect()
        };
        match self {
            Shape::Line => vec![vec![c - vec2(w, 0.0), c + vec2(w, 0.0)]],
            Shape::Arrow => {
                let tip = c + vec2(w, 0.0);
                let head = h.min(w) * 0.5;
                vec![vec![c - vec2(w, 0.0), tip], vec![tip + vec2(-head, -head), tip, tip + vec2(-head, head)]]
            }
            Shape::Rectangle => vec![vec![
                c + vec2(-w, -h),
                c + vec2(w, -h),
                c + vec2(w, h),
                c + vec2(-w, h),
                c + vec2(-w, -h),
            ]],
            Shape::Oval => vec![ellipse(64, w, h, c)],
            Shape::Bubble => {
                let body = h * 0.8;
                let mut ring = ellipse(56, w, body, c - vec2(0.0, h - body));
                // A tail out of the lower left of the oval.
                let at = c - vec2(0.0, h - body);
                let foot_a = at + vec2(-w * 0.45, body * 0.86);
                let foot_b = at + vec2(-w * 0.15, body * 0.99);
                let tail = c + vec2(-w * 0.62, h);
                ring.truncate(ring.len().saturating_sub(1));
                let k = ring
                    .iter()
                    .enumerate()
                    .min_by(|a, b| (*a.1 - foot_b).length().total_cmp(&(*b.1 - foot_b).length()))
                    .map_or(0, |e| e.0);
                let mut out: Vec<Vec2> = ring[k..].to_vec();
                out.extend_from_slice(&ring[..k]);
                let j = out
                    .iter()
                    .enumerate()
                    .min_by(|a, b| (*a.1 - foot_a).length().total_cmp(&(*b.1 - foot_a).length()))
                    .map_or(0, |e| e.0);
                let mut path: Vec<Vec2> = out[..=j].to_vec();
                path.push(tail);
                path.push(out[0]);
                vec![path]
            }
            Shape::Star => {
                let r = w.min(h);
                let mut pts: Vec<Vec2> = (0..10)
                    .map(|i| {
                        let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
                        let k = if i % 2 == 0 { r } else { r * 0.42 };
                        c + vec2(a.cos() * k, a.sin() * k)
                    })
                    .collect();
                pts.push(pts[0]);
                vec![pts]
            }
        }
    }
}

/// The ruler on the page, as Apple's Markup has it: one finger moves it, two
/// turn it (about the fingers), it holds at 0°, 45°, 90° and 135° with a tick,
/// its angle shows in the middle, marks along its edges are millimetres and
/// centimetres of the page, a line drawn along an edge keeps to it (and the
/// middle shows the line's length), and the Ruler tool puts it away.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Ruler {
    pub on: bool,
    pub center: Option<Vec2>,
    /// The angle it lies at (held at a snap angle when near one).
    pub angle: f32,
    /// Where the fingers turned it to, before the snap.
    raw: f32,
    /// The snap angle it is held at (degrees), to tick once on entering.
    held: Option<i32>,
    pinching: bool,
    drag: Option<Vec2>,
}

/// The ruler's band, and how far from its edges a stroke follows it.
const RULER_H: f32 = 64.0;
const RULER_GRIP: f32 = RULER_H * 0.5 - 8.0;
const RULER_SNAP: f32 = 22.0;
/// How close (degrees) to a multiple of 45° the ruler is held there.
const ANGLE_SNAP: f32 = 3.0;
/// Page points in a millimetre.
const PT_PER_MM: f32 = 72.0 / 25.4;

/// The ruler's angle after the snap, and the snap angle in degrees (0..360)
/// when it holds at one.
pub(super) fn snap_angle(raw: f32) -> (f32, Option<i32>) {
    let deg = raw.to_degrees();
    let nearest = (deg / 45.0).round() * 45.0;
    if (deg - nearest).abs() <= ANGLE_SNAP {
        (nearest.to_radians(), Some((nearest as i32).rem_euclid(360)))
    } else {
        (raw, None)
    }
}

/// The angle the readout shows: how far the ruler leans from level, 0° to 90°
/// either way (a ruler turned half round is the same ruler).
pub(super) fn shown_degrees(angle: f32) -> i32 {
    let d = angle.to_degrees().rem_euclid(180.0).round() as i32 % 180;
    if d > 90 { 180 - d } else { d }
}

/// A length in page points, as the readout says it: "4.2 cm".
pub(super) fn length_label(points: f32) -> String {
    let cm = points / PT_PER_MM / 10.0;
    if cm < 10.0 { format!("{cm:.1} cm") } else { format!("{cm:.0} cm") }
}
/// The popovers' widths.
const OPTIONS_W: f32 = 270.0;
const MENU_W: f32 = 250.0;
const COLORS_W: f32 = 216.0;
/// The marker's widths, in points.
pub const MARKER_WIDTHS: [f32; 5] = [4.0, 7.0, 10.0, 15.0, 22.0];
/// The pixel eraser's sizes (radii), in points.
const ERASER_SIZES: [f32; 5] = [3.0, 6.0, 10.0, 16.0, 24.0];

fn popover(which: &'static str) -> Id {
    palette::popover_id(which)
}

/// A popover of the palette: it grows out of `home` (a tool, the colour
/// button, Add), which has no glass of its own, and is placed by `place`.
fn popover_from(ctx: &mut Context, id: Id, home: Rect, place: Rect, width: f32, f: impl FnOnce(&mut Ui)) {
    ctx.set(id.with("shape"), Some((ctx.frame, home)));
    if hand_over(ctx, id) {
        // The + lands as its own flat disc; a tool or the wheel just clears.
        if id == popover("add") {
            publish_fill(ctx, id, palette::plus_fill(ctx.theme.dark));
        } else {
            publish_plain(ctx, id);
        }
    }
    popup_from(ctx, id, place, home, width, f);
}

/// Where a popover of the palette goes: its foot 6 points above the
/// palette, as Preview's Add menu; at the screen's trailing edge (11.6 in)
/// for what is at the palette's end, from `x` for a tool.
fn above(palette: Rect, screen: Rect, x: Option<f32>) -> Rect {
    let foot = palette.min.y - 6.0;
    match x {
        Some(x) => {
            let x0 = (x - 36.0).max(screen.min.x + 12.0);
            Rect { min: vec2(x0, foot - 44.0), max: vec2(x0 + 44.0, foot) }
        }
        None => {
            let x1 = screen.max.x - 11.6;
            Rect { min: vec2(x1 - 120.0, foot - 44.0), max: vec2(x1, foot) }
        }
    }
}

/// Where `v` is between the first and last of `steps`, 0 to 1.
fn fraction(v: f32, steps: &[f32]) -> f32 {
    let (lo, hi) = (steps[0], steps[steps.len() - 1]);
    ((v - lo) / (hi - lo).max(1e-3)).clamp(0.0, 1.0)
}

/// The middle of the pages on screen: a page and a point on it, to put what
/// is added.
fn view_point(map: &dyn PageMap) -> Option<(usize, Vec2)> {
    let v = map.view();
    let c = v.center() - vec2(0.0, v.height() * 0.08);
    let page = map.page_at(c).or_else(|| {
        map.visible().min_by(|a, b| {
            let d = |p: usize| map.page_rect(p).map_or(f32::MAX, |r| (r.center() - c).length());
            d(*a).total_cmp(&d(*b))
        })
    })?;
    let r = map.page_rect(page)?;
    let on = vec2(c.x.clamp(r.min.x, r.max.x), c.y.clamp(r.min.y, r.max.y));
    Some((page, map.to_page(page, on)))
}

impl Annotator {
    /// The palette's tool in use, or the one last used while none is.
    pub(super) fn palette_current(&self) -> PaletteTool {
        match self.tool {
            Some(Tool::Draw) if self.draw.erasing => PaletteTool::Eraser,
            Some(Tool::Draw) if self.draw.marker => PaletteTool::Marker,
            Some(Tool::Draw) => PaletteTool::Pen,
            Some(Tool::Markup(_)) => PaletteTool::TextMarker,
            Some(Tool::Select) => PaletteTool::Lasso,
            _ => self.prefs.palette_tool,
        }
    }

    /// The tool of the palette `t` as the annotator's: sets the pen's flags
    /// and returns the tool to start.
    pub(super) fn palette_tool(&mut self, t: PaletteTool) -> Tool {
        let t = if t == PaletteTool::Ruler { PaletteTool::Pen } else { t };
        self.draw.erasing = t == PaletteTool::Eraser;
        self.draw.marker = t == PaletteTool::Marker;
        match t {
            PaletteTool::TextMarker => Tool::Markup(self.prefs.text_mark),
            PaletteTool::Lasso => Tool::Select,
            _ => Tool::Draw,
        }
    }

    /// The style a palette tool draws in (its colour, its opacity).
    fn palette_style(&self, t: PaletteTool) -> Style {
        match t {
            PaletteTool::Marker => Style::Marker,
            PaletteTool::TextMarker => self.prefs.text_mark.style(),
            _ => Style::Ink,
        }
    }

    fn close_popovers(&self, ctx: &mut Context) {
        for w in ["pen", "marker", "text", "eraser", "color", "add", "text size", "text color"] {
            ctx.set_popup(popover(w), false);
        }
    }

    fn toggle_popover(&self, ctx: &mut Context, which: &'static str) {
        let id = popover(which);
        let open = ctx.popup_open(id);
        self.close_popovers(ctx);
        if !open {
            ctx.set_popup(id, true);
        }
    }

    /// The palette's tools as they look now.
    fn slots(&self, dark: bool) -> Vec<(PaletteTool, Art, Look)> {
        let look = |rgb: Rgb, weight: f32, opacity: Option<u8>| Look { ink: color_of(rgb), weight, opacity, dark };
        let pct = |o: f32| (o * 100.0).round() as u8;
        let (ink, ink_o) = self.prefs.style(Style::Ink);
        let (mk, mk_o) = self.prefs.style(Style::Marker);
        let kind = self.prefs.text_mark;
        let (tx, _) = self.prefs.style(kind.style());
        let mark = match kind {
            MarkupKind::Highlight => TextMark::Highlight,
            MarkupKind::Underline => TextMark::Underline,
            MarkupKind::Strike => TextMark::Strike,
        };
        vec![
            (
                PaletteTool::Pen,
                Art::Pen,
                look(ink, fraction(self.prefs.ink_width, &WIDTHS), (ink_o < 0.995).then(|| pct(ink_o))),
            ),
            (PaletteTool::Marker, Art::Marker, look(mk, fraction(self.prefs.marker_width, &MARKER_WIDTHS), Some(pct(mk_o)))),
            (PaletteTool::TextMarker, Art::TextMarker(mark), look(tx, 0.5, None)),
            (PaletteTool::Eraser, Art::Eraser, look(0, 0.0, None)),
            (PaletteTool::Lasso, Art::Lasso, look(0, 0.0, None)),
            (PaletteTool::Ruler, Art::Ruler, look(0, 0.0, None)),
        ]
    }

    /// Markup's palette and all that opens out of it, `info.mode` of the way
    /// in.
    pub(super) fn markup_chrome(&mut self, ctx: &mut Context, info: &Chrome, map: &dyn PageMap, host: &mut dyn EditHost) {
        if let Some(add) = self.queued_add.take()
            && self.tool.is_some_and(Tool::in_markup)
        {
            self.add_item(ctx, map, host, add);
        }
        // Leaving Markup puts the ruler away (switching tools keeps it).
        if !self.tool.is_some_and(Tool::in_markup) {
            self.ruler.on = false;
            self.lasso = None;
        }
        let current = self.palette_current();
        let dark = ctx.theme.dark;
        let slots = self.slots(dark);
        let shown: Vec<Slot> = slots
            .iter()
            .map(|(t, art, look)| Slot {
                art: *art,
                label: t.label(),
                look: *look,
                raised: *t == current || (*t == PaletteTool::Ruler && self.ruler.on),
            })
            .collect();
        let tools = PaletteTool::ALL;
        let at = tools.iter().position(|t| *t == current).unwrap_or(0);
        let (rgb, _) = self.prefs.style(self.palette_style(current));
        // Typing, a note bar, the signature pad: the palette steps down.
        let busy = self.text.is_some() || self.note.is_some() || self.pad.is_some();
        let aside = ctx.animate_bool(Id::new("markup palette aside"), busy, Tuning::new(0.34, 1.0));
        let p = Palette {
            tools: &shown,
            color: color_of(rgb),
            folded: self.prefs.palette_folded,
            mode: info.mode,
            from: info.dock,
            aside,
            current: at,
        };
        let out = palette::show(ctx, info.area, &p);
        if !self.tool.is_some_and(Tool::in_markup) {
            return;
        }
        if let Some(f) = out.fold {
            self.prefs.palette_folded = f;
            self.close_popovers(ctx);
        }
        if let Some(i) = out.tool {
            self.palette_tap(ctx, host, map, tools[i]);
        }
        if out.dismiss {
            self.close_popovers(ctx);
        }
        if out.wheel {
            self.toggle_popover(ctx, "color");
        }
        if out.plus {
            if !ctx.popup_open(popover("add")) {
                ctx.set(Id::new("markup add shapes"), false);
            }
            self.toggle_popover(ctx, "add");
        }
        self.popovers(ctx, map, host, &out, current);
        self.text_accessory(ctx);
    }

    /// A tool of the palette tapped: another tool starts; the one in use
    /// opens its options; the ruler comes out or goes.
    fn palette_tap(&mut self, ctx: &mut Context, host: &mut dyn EditHost, map: &dyn PageMap, t: PaletteTool) {
        if t == PaletteTool::Ruler {
            self.ruler.on = !self.ruler.on;
            if self.ruler.on && self.ruler.center.is_none() {
                self.ruler.raw = 0.0;
                self.ruler.held = Some(0);
                let v = map.view();
                self.ruler.center = Some(v.center());
                self.ruler.angle = 0.0;
            }
            self.close_popovers(ctx);
            return;
        }
        let current = self.palette_current();
        if t == current {
            match t {
                PaletteTool::Pen => self.toggle_popover(ctx, "pen"),
                PaletteTool::Marker => self.toggle_popover(ctx, "marker"),
                PaletteTool::TextMarker => self.toggle_popover(ctx, "text"),
                PaletteTool::Eraser => self.toggle_popover(ctx, "eraser"),
                _ => {}
            }
            return;
        }
        self.close_popovers(ctx);
        self.prefs.palette_tool = t;
        let tool = self.palette_tool(t);
        if self.tool != Some(tool) {
            self.start_tool(ctx, host, tool);
        }
    }

    // ----- the popovers

    fn popovers(&mut self, ctx: &mut Context, map: &dyn PageMap, host: &mut dyn EditHost, out: &palette::Out, current: PaletteTool) {
        let screen = ctx.screen;
        let tool_rect = |t: PaletteTool| {
            let i = PaletteTool::ALL.iter().position(|x| *x == t).unwrap_or(0);
            out.tools.get(i).copied().unwrap_or(out.rect)
        };
        let tool_home = |t: PaletteTool| {
            let r = tool_rect(t);
            Rect::from_center_size(vec2(r.center().x, r.min.y + 22.0), Vec2::splat(44.0))
        };
        let tool_place = |t: PaletteTool| above(out.rect, screen, Some(tool_rect(t).center().x));
        // Pen and marker: their thickness, opacity and Snap to Shape.
        for (which, t, style) in [("pen", PaletteTool::Pen, Style::Ink), ("marker", PaletteTool::Marker, Style::Marker)] {
            let (home, place) = (tool_home(t), tool_place(t));
            let widths: &[f32] = if t == PaletteTool::Pen { &WIDTHS } else { &MARKER_WIDTHS };
            let mut width = if t == PaletteTool::Pen { self.prefs.ink_width } else { self.prefs.marker_width };
            let (rgb, mut opacity) = self.prefs.style(style);
            let mut snap = self.prefs.snap;
            let mut moved = false;
            popover_from(ctx, popover(which), home, place, OPTIONS_W, |ui| {
                if let Some(w) = weights(ui, widths, width, rgb) {
                    width = w;
                }
                ui.space(4.0);
                moved = pickers::opacity_slider(ui, rgb, &mut opacity);
                ui.space(2.0);
                ui.in_rect("snap", Rect::from_min_size(ui.next_pos() + vec2(10.0, 0.0), vec2(ui.available_width() - 20.0, 40.0)), |ui| {
                    ui.add(Toggle::new(&mut snap).label("Snap to Shape"));
                });
                ui.allocate(vec2(ui.available_width(), 40.0));
            });
            if t == PaletteTool::Pen {
                self.prefs.ink_width = width;
            } else {
                self.prefs.marker_width = width;
            }
            if moved {
                self.prefs.set_opacity(style, opacity);
            }
            self.prefs.snap = snap;
        }
        // The text marker: what it does, and its opacity.
        {
            let (home, place) = (tool_home(PaletteTool::TextMarker), tool_place(PaletteTool::TextMarker));
            let kind = self.prefs.text_mark;
            let (rgb, mut opacity) = self.prefs.style(kind.style());
            let mut chosen = None;
            let mut moved = false;
            popover_from(ctx, popover("text"), home, place, OPTIONS_W, |ui| {
                for (k, mark) in [
                    (MarkupKind::Highlight, Mark::Highlighter),
                    (MarkupKind::Underline, Mark::Underline),
                    (MarkupKind::Strike, Mark::Strikethrough),
                ] {
                    if check_row(ui, k.label(), mark, k == kind) {
                        chosen = Some(k);
                    }
                }
                menu_divider(ui);
                moved = pickers::opacity_slider(ui, rgb, &mut opacity);
            });
            if moved {
                self.prefs.set_opacity(kind.style(), opacity);
            }
            if let Some(k) = chosen
                && k != kind
            {
                self.prefs.text_mark = k;
                self.switch_markup(ctx, k);
            }
        }
        // The eraser: pixel or object, and the pixel eraser's size.
        {
            let (home, place) = (tool_home(PaletteTool::Eraser), tool_place(PaletteTool::Eraser));
            let mut object = self.prefs.eraser_object;
            let mut radius = self.prefs.eraser_radius;
            popover_from(ctx, popover("eraser"), home, place, OPTIONS_W, |ui| {
                if check_row(ui, "Pixel Eraser", Mark::Eraser, !object) {
                    object = false;
                }
                if check_row(ui, "Object Eraser", Mark::ShapePair, object) {
                    object = true;
                }
                if !object {
                    menu_divider(ui);
                    let ink = ui.surface.text_color();
                    if let Some(r) = weights(ui, &ERASER_SIZES, radius, ink.to_hex() >> 8) {
                        radius = r;
                    }
                }
            });
            self.prefs.eraser_object = object;
            self.prefs.eraser_radius = radius;
        }
        // The colours of the tool in use.
        {
            let style = self.palette_style(current);
            let (rgb, mut opacity) = self.prefs.style(style);
            let mut chosen = None;
            let mut moved = false;
            let with_opacity = true;
            let home = Rect::from_center_size(out.wheel_rect.center(), Vec2::splat(30.0));
            popover_from(ctx, popover("color"), home, above(out.rect, screen, None), COLORS_W, |ui| {
                let (c, m) = colors(ui, rgb, with_opacity.then_some(&mut opacity));
                chosen = c;
                moved = m;
            });
            if let Some(c) = chosen {
                self.prefs.set_color(style, c);
            }
            if moved {
                self.prefs.set_opacity(style, opacity);
            }
        }
        // Add.
        {
            let mut picked = None;
            // Shut again each time Add opens, never while the menu folds: a
            // chosen row is reported once it has folded, by its place.
            let key = Id::new("markup add shapes");
            let mut shapes: bool = ctx.get(key);
            let home = Rect::from_center_size(out.plus_rect.center(), Vec2::splat(30.0));
            popover_from(ctx, popover("add"), home, above(out.rect, screen, None), MENU_W, |ui| {
                let cell = |art: Mark, label: &'static str, name: &'static str| Cell {
                    art: art.into(),
                    label,
                    name,
                    enabled: true,
                };
                let top = [
                    cell(Mark::TextBox, "Text", "Add Text"),
                    cell(Mark::Signature, "Signature", "Add Signature"),
                    cell(Mark::Note, "Note", "Add Note"),
                ];
                if let Some(i) = cells(ui, &top) {
                    picked = Some([Add::Text, Add::Signature, Add::Note][i]);
                }
                let low = [
                    cell(Mark::Image, "Image", "Add Image"),
                    cell(Mark::Mic, "Voice", "Add Voice Note"),
                    Cell { art: Icon::Link.into(), label: "Link", name: "Add Link", enabled: true },
                ];
                match cells(ui, &low) {
                    Some(0) => {
                        if let Some((page, at)) = view_point(map) {
                            self.asks.push(Ask::Image(page, at));
                        }
                        ui.ctx.set_popup(popover("add"), false);
                    }
                    Some(1) => picked = Some(Add::VoiceNote),
                    Some(_) => {
                        self.asks.push(Ask::Link);
                        ui.ctx.set_popup(popover("add"), false);
                    }
                    None => {}
                }
                menu_divider(ui);
                if row(ui, "Add Shape", Mark::ShapePair.into(), Some(shapes)) {
                    shapes = !shapes;
                }
                if shapes {
                    for three in Shape::ALL.chunks(3) {
                        let tiles: Vec<Cell> = three
                            .iter()
                            .map(|s| {
                                let short = if *s == Shape::Bubble { "Bubble" } else { s.label() };
                                cell(s.mark(), short, s.label())
                            })
                            .collect();
                        if let Some(i) = cells(ui, &tiles) {
                            picked = Some(Add::Shape(three[i]));
                        }
                    }
                }
            });
            ctx.set(key, shapes);
            if let Some(a) = picked {
                ctx.set_popup(popover("add"), false);
                self.add_item(ctx, map, host, a);
            }
        }
    }

    // ----- adding

    /// Puts what Add chose in the middle of the pages on screen.
    pub(super) fn add_item(&mut self, ctx: &mut Context, map: &dyn PageMap, host: &mut dyn EditHost, add: Add) {
        let Some((page, at)) = view_point(map) else { return };
        if !host.can_annotate() {
            let why = host.read_only().unwrap_or_else(|| super::chrome::BLOCKED.to_string());
            ctx.toast(Some(Icon::Warning), why);
            return;
        }
        let scale = map.scale(page).max(1e-3);
        let size = map.page_size(page);
        // The first note asks for the name it carries.
        if matches!(add, Add::Note | Add::VoiceNote) && !self.prefs.author_asked && self.prefs.author.is_empty() {
            self.author_open = true;
        }
        match add {
            Add::Text => {
                let at = vec2((at.x - 60.0 / scale).max(4.0), at.y);
                self.pending_text_start = Some(TextPrompt { page, at });
            }
            Add::Note => {
                self.note = Some(NotePrompt { page, at, selection: Vec::new(), reply_to: None });
                self.note_text.clear();
                self.note_focus = true;
            }
            Add::VoiceNote => self.voice_start = Some((page, at)),
            Add::Signature => match host.scribble(false) {
                Some(s) => {
                    self.place_scribble(host, page, at, false, &s, size);
                    let h = 40.0;
                    let w = (s.aspect * h).clamp(h * 0.5, 240.0);
                    let min = vec2(
                        (at.x - w * 0.5).clamp(0.0, (size.x - w).max(0.0)),
                        (at.y - h * 0.5).clamp(0.0, (size.y - h).max(0.0)),
                    );
                    self.pending_select = Some((page, Rect::from_min_size(min, vec2(w, h)), ctx.time));
                }
                None => {
                    self.fill.place_at = Some((page, at, FillKind::Signature));
                    self.open_pad(false);
                }
            },
            Add::Shape(shape) => {
                let box_size = vec2(120.0, 84.0) / scale;
                let c = vec2(
                    at.x.clamp(box_size.x * 0.5, (size.x - box_size.x * 0.5).max(box_size.x * 0.5)),
                    at.y.clamp(box_size.y * 0.5, (size.y - box_size.y * 0.5).max(box_size.y * 0.5)),
                );
                let style = self.ink_style_of(Style::Ink, self.prefs.ink_width.max(1.5));
                let strokes = shape.strokes(c, box_size);
                let mut a = self.base(page, Kind::Ink);
                a.rgb = style.0;
                a.opacity = style.1;
                a.width = style.2;
                a.rect = stroke_bounds(&strokes, a.width * 0.5);
                a.strokes = strokes;
                self.pending_select = Some((page, a.rect, ctx.time));
                self.add(host, a, ctx.time);
            }
        }
    }

    fn ink_style_of(&self, style: Style, width: f32) -> (Rgb, f32, f32) {
        let (rgb, o) = self.prefs.style(style);
        (rgb, o, width)
    }

    /// Selects what was just added once the document has it.
    pub(super) fn select_added(&mut self, annots: &[Annot], now: f64) {
        let Some((page, rect, at)) = self.pending_select else { return };
        if now - at > 4.0 {
            self.pending_select = None;
            return;
        }
        let near = |a: &Annot| {
            (a.rect.center() - rect.center()).length() < 4.0
                && (a.rect.width() - rect.width()).abs() < 8.0
                && (a.rect.height() - rect.height()).abs() < 8.0
        };
        if let Some(a) = super::paint::on_page(annots, page).iter().rev().find(|a| a.id.index < usize::MAX / 2 && near(a)) {
            self.selected = Some(a.id);
            self.pending_select = None;
        }
    }

    // ----- text boxes

    /// While a text box of Markup is typed: its size and colour over the
    /// keyboard.
    fn text_accessory(&mut self, ctx: &mut Context) {
        let typing = self.text.is_some() && !self.text_fill;
        let appear = ctx.animate_bool(Id::new("markup text bar"), typing, Tuning::new(0.3, 1.0));
        if appear < 0.003 {
            return;
        }
        let dot = self.prefs.color(Style::FreeText);
        let items = [
            Item::Prop { face: Face::Mark(Mark::TextSize), label: "Text size", popup: Some(popover("text size")) },
            Item::Dot { rgb: dot, label: "Colour", popup: Some(popover("text color")) },
        ];
        let area = ctx.usable_area();
        let out = bar::sub_bar(ctx, area, Id::new("markup text bar"), &items, appear);
        if let Some(i) = out.tapped {
            self.toggle_popover(ctx, if i == 0 { "text size" } else { "text color" });
        }
        if let Some(r) = out.rects.first() {
            let mut size = self.prefs.text_size;
            popup(ctx, popover("text size"), *r, pickers::WIDTH, |ui| {
                pickers::size_picker(ui, &mut size);
            });
            self.prefs.text_size = size;
        }
        if let Some(r) = out.rects.get(1) {
            let mut chosen = None;
            popup(ctx, popover("text color"), *r, pickers::WIDTH, |ui| {
                chosen = pickers::color_picker(ui, Style::FreeText.picker_title(), dot, None).0;
            });
            if let Some(c) = chosen {
                self.prefs.set_color(Style::FreeText, c);
            }
        }
    }

    // ----- the ruler

    /// The ruler's middle, its direction along and across, on screen.
    fn ruler_frame(&self) -> Option<(Vec2, Vec2, Vec2)> {
        let c = self.ruler.center.filter(|_| self.ruler.on)?;
        let d = vec2(self.ruler.angle.cos(), self.ruler.angle.sin());
        Some((c, d, vec2(-d.y, d.x)))
    }

    /// A finger on the ruler moves it. `true` when it took the event.
    pub(super) fn ruler_event(&mut self, ev: Ev, ui: &mut Ui) -> bool {
        let Some((c, _, n)) = self.ruler_frame() else { return false };
        match ev {
            Ev::Down(at) if (at - c).dot(n).abs() <= RULER_GRIP => {
                self.ruler.drag = Some(at);
                ui.ctx.haptic(Feel::Tap);
                true
            }
            Ev::Move(at) => {
                let Some(last) = self.ruler.drag else { return false };
                self.ruler.center = Some(c + (at - last));
                self.ruler.drag = Some(at);
                ui.ctx.request_repaint();
                true
            }
            Ev::Up(..) | Ev::Cancel => self.ruler.drag.take().is_some(),
            _ => false,
        }
    }

    /// The ruler's edge a stroke starting at `at` follows: a point on it, its
    /// direction, and the way out of the ruler across it.
    pub(super) fn ruler_edge(&self, at: Vec2) -> Option<(Vec2, Vec2, Vec2)> {
        let (c, d, n) = self.ruler_frame()?;
        let off = (at - c).dot(n);
        let from_edge = off.abs() - RULER_H * 0.5;
        let out = n * off.signum();
        (from_edge > -8.0 && from_edge < RULER_SNAP).then(|| (c + out * (RULER_H * 0.5), d, out))
    }

    /// The ruler on the pages: a long band with marks along its edges and its
    /// angle in the middle. Two fingers on it turn it.
    pub(super) fn ruler_overlay(&mut self, ui: &mut Ui, map: &dyn PageMap) {
        let shown = ui.ctx.animate_bool(Id::new("markup ruler"), self.ruler.on && self.tool.is_some_and(Tool::in_markup), Tuning::new(0.2, 1.0));
        if shown <= 0.004 {
            return;
        }
        let Some(c0) = self.ruler.center else { return };
        let view = map.view();
        // Two fingers anywhere on it turn it about them and move it: the band is
        // covered by overlapping pieces, each the box round a stretch of it.
        let d0 = vec2(self.ruler.angle.cos(), self.ruler.angle.sin());
        let reach0 = (view.width().powi(2) + view.height().powi(2)).sqrt() * 0.6;
        let mut pinch = None;
        if self.ruler.on {
            let (piece, step) = (RULER_H * 5.0, RULER_H * 2.5);
            let along = (view.center() - c0).dot(d0);
            let (from, to) = (((along - reach0) / step).floor() as i32, ((along + reach0) / step).ceil() as i32);
            for k in from..=to {
                let mid = c0 + d0 * (k as f32 * step);
                let half = vec2(d0.x.abs(), d0.y.abs()) * (piece * 0.5) + vec2(d0.y.abs(), d0.x.abs()) * (RULER_H * 0.75);
                let grip = Rect::from_center_size(mid, half * 2.0);
                if let Some(p) = ui.pinch(Id::new("markup ruler pinch"), grip) {
                    pinch = Some(p);
                }
            }
        }
        match pinch {
            Some(p) => {
                if !self.ruler.pinching {
                    self.ruler.pinching = true;
                    self.ruler.raw = self.ruler.angle;
                    self.ruler.drag = None;
                }
                let before = self.ruler.angle;
                self.ruler.raw += p.rotation_delta;
                let (angle, held) = snap_angle(self.ruler.raw);
                if held.is_some() && held != self.ruler.held {
                    ui.ctx.haptic(Feel::Tap);
                }
                self.ruler.angle = angle;
                self.ruler.held = held;
                // Turned about the middle of the fingers, as a ruler under two fingers turns.
                let turn = angle - before;
                let (sin, cos) = turn.sin_cos();
                let r = c0 - p.center;
                self.ruler.center = Some(p.center + vec2(r.x * cos - r.y * sin, r.x * sin + r.y * cos) + p.pan_delta);
                ui.ctx.request_repaint();
            }
            None => self.ruler.pinching = false,
        }
        // Never lost off the screen.
        let c = self.ruler.center.unwrap_or(c0);
        let c = vec2(c.x.clamp(view.min.x, view.max.x), c.y.clamp(view.min.y, view.max.y));
        self.ruler.center = Some(c);
        let d = vec2(self.ruler.angle.cos(), self.ruler.angle.sin());
        let n = vec2(-d.y, d.x);
        let len = view.width().max(view.height()) * 2.4;
        let (h, l) = (RULER_H * 0.5, len * 0.5);
        let corners = [c - d * l - n * h, c + d * l - n * h, c + d * l + n * h, c - d * l + n * h];
        let dark = ui.ctx.theme.dark;
        let (fill, edge, tick) = if dark {
            (Color::hex(0x3A3A3C).alpha(0.9), Color::white(0.28), Color::white(0.6))
        } else {
            (Color::hex(0xE8E8ED).alpha(0.9), Color::black(0.28), Color::black(0.55))
        };
        let mut p = ui.painter();
        p.opacity = shown;
        let mut band = Path::new();
        band.move_to(corners[0]);
        for q in &corners[1..] {
            band.line_to(*q);
        }
        band.close();
        p.fill_path(&band, fill);
        p.stroke_path(&band, &Pen::new(0.6).join(LineJoin::Miter), edge);
        // Millimetres and centimetres of the page under it (so a line drawn along
        // it measures the page), longer every 5 mm and every cm, on both edges,
        // where the screen is. Zoomed far out, the millimetres give way.
        let page = map.page_at(c).unwrap_or(map.visible().start);
        let mm = (map.scale(page) * PT_PER_MM).max(0.5);
        let unit = if mm >= 3.5 { 1 } else { 5 };
        let spacing = mm * unit as f32;
        let reach = (view.width().powi(2) + view.height().powi(2)).sqrt() * 0.6;
        let along = (view.center() - c).dot(d);
        let (from, to) = (((along - reach) / spacing).floor() as i32, ((along + reach) / spacing).ceil() as i32);
        let most = (l / spacing) as i32;
        for k in from.max(-most)..=to.min(most) {
            let t = k as f32 * spacing;
            let at_mm = k * unit;
            let size = if at_mm % 10 == 0 { 14.0 } else if at_mm % 5 == 0 { 10.0 } else { 6.0 };
            for side in [-1.0f32, 1.0] {
                let a = c + d * t + n * (h * side);
                p.line(a, a - n * (size * side), if size > 10.0 { 1.0 } else { 0.8 }, tick);
            }
        }
        // The length of a line being drawn along it, else its angle.
        let text = match self.draw.ruled_length() {
            Some(points) => length_label(points),
            None => format!("{}\u{b0}", shown_degrees(self.ruler.angle)),
        };
        let label = ui.layout_text(&text, &TextStyle::new(15.0).weight(Weight::Semibold));
        let mut p = ui.painter();
        p.opacity = shown;
        p.text(c - label.size * 0.5, &label, if dark { Color::WHITE } else { Color::BLACK });
    }

    // ----- the lasso

    /// The lasso: a tap selects the mark under it; a loop drawn round marks
    /// selects the one it holds.
    pub(super) fn lasso_event(&mut self, ev: Ev, ui: &mut Ui, map: &dyn PageMap, host: &mut dyn EditHost) {
        match ev {
            Ev::Down(at) => {
                let Some(page) = map.page_at(at) else { return };
                self.lasso = Some((page, vec![at]));
            }
            Ev::Move(at) => {
                if let Some((_, path)) = &mut self.lasso
                    && path.last().is_none_or(|l| (*l - at).length() > 2.0)
                    && path.len() < 2048
                {
                    path.push(at);
                    ui.ctx.request_repaint();
                }
            }
            Ev::Up(at, moved) => {
                let Some((page, path)) = self.lasso.take() else { return };
                let annots = host.annots();
                let on = super::paint::on_page(&annots, page);
                let found = if !moved {
                    let pt = map.to_page(page, at);
                    let slop = 6.0 / map.scale(page).clamp(0.25, 1.0);
                    on.iter().rev().find(|a| a.reply_to.is_none() && a.hit(pt, slop)).map(|a| a.id)
                } else {
                    on.iter()
                        .rev()
                        .filter(|a| a.reply_to.is_none() && !a.kind.is_markup())
                        .find(|a| inside(&path, map.rect_to_screen(page, a.rect).center()))
                        .map(|a| a.id)
                };
                if found.is_some() {
                    ui.ctx.haptic(Feel::Tick);
                }
                self.selected = found;
            }
            Ev::Cancel => self.lasso = None,
        }
    }

    /// The loop being drawn, as marching ants.
    pub(super) fn lasso_live(&self, ui: &mut Ui) {
        let Some((_, path)) = &self.lasso else { return };
        if path.len() < 2 {
            return;
        }
        let mut line = Path::new();
        line.move_to(path[0]);
        for q in &path[1..] {
            line.line_to(*q);
        }
        let dark = ui.ctx.theme.dark;
        let ink = if dark { Color::WHITE } else { Color::BLACK };
        let pen = Pen::new(1.5).cap(LineCap::Butt).join(LineJoin::Round).dash(&[5.0, 4.0], (ui.ctx.time * 18.0) as f32 % 9.0);
        let mut p = ui.painter();
        p.stroke_path(&line, &Pen::new(3.0).cap(LineCap::Round).join(LineJoin::Round), if dark { Color::black(0.5) } else { Color::white(0.7) });
        p.stroke_path(&line, &pen, ink.fade(0.85));
        ui.ctx.request_repaint();
    }

    // ----- the selected mark's edit menu

    /// Over a mark selected in Markup: Duplicate and Delete, as iOS's edit
    /// menu, a capsule above it.
    pub(super) fn edit_menu(&mut self, ctx: &mut Context, map: &dyn PageMap, host: &mut dyn EditHost) {
        let open = self.selected.is_some() && self.tool.is_some_and(Tool::in_markup) && self.drag.is_none();
        let id = Id::new("markup edit menu");
        let t = ctx.animate_bool(id, open, Tuning::new(0.18, 1.0));
        if t < 0.004 {
            return;
        }
        let annots = host.annots();
        let sel = self.selected.and_then(|s| annots.iter().find(|a| a.id == s)).cloned();
        let sel = match sel {
            Some(a) => {
                ctx.set(id.with("last"), Some(a.clone()));
                a
            }
            None => match ctx.get::<Option<Annot>>(id.with("last")) {
                Some(a) => a,
                None => return,
            },
        };
        if map.page_rect(sel.id.page).is_none() {
            return;
        }
        let screen = map.rect_to_screen(sel.id.page, sel.hit_rect(0.0));
        let layer = ctx.layer(id, Order::Bar);
        let labels = ["Duplicate", "Delete"];
        let style = TextStyle::new(15.0);
        let ls: Vec<_> = labels.iter().map(|l| ctx.text.layout(l, &style)).collect();
        let pad = 16.0;
        let w: f32 = ls.iter().map(|l| l.size.x + pad * 2.0).sum();
        let h = 40.0;
        let usable = ctx.usable_area();
        let top_room = usable.min.y + 64.0;
        let y = if screen.min.y - 12.0 - h > top_room { screen.min.y - 12.0 - h } else { screen.max.y + 12.0 };
        let x = (screen.center().x - w * 0.5).clamp(usable.min.x + 8.0, usable.max.x - 8.0 - w);
        let rect = Rect::from_min_size(vec2(x, y), vec2(w, h)).scale_from_center(0.9 + 0.1 * t, 0.9 + 0.1 * t);
        let mut ui = Ui::new(ctx, layer, id, rect);
        ui.opacity = t.clamp(0.0, 1.0);
        let mut g = Glass::new(rect, Corner::Capsule, ui.ctx.theme.regular).presence(t.clamp(0.0, 1.0));
        let a = ui.ctx.prepare_glass(id, &mut g, true);
        ui.painter().glass(&g);
        let ink = a.surface().text_color();
        let mut cx = rect.min.x;
        let mut chosen = None;
        for (i, l) in ls.iter().enumerate() {
            let cell = Rect::from_min_size(vec2(cx, rect.min.y), vec2(l.size.x + pad * 2.0, h));
            let rid = id.with(i);
            let r = ui.interact(rid, cell, Sense::Click);
            if let Some(n) = ui.access(rid, Role::MenuItem, cell) {
                n.label(labels[i]);
            }
            ui.ctx.focusable(rid);
            let k = flat_press(ui.ctx, &r);
            ui.painter().text_centered(cell, l, ink, k);
            if i > 0 {
                ui.painter().fill(Rect::from_min_size(vec2(cell.min.x - 0.25, rect.min.y + 11.0), vec2(0.5, h - 22.0)), 0.0, ink.fade(0.25));
            }
            if r.clicked && open && t > 0.6 {
                ui.ctx.haptic(Feel::Tap);
                chosen = Some(i);
            }
            cx = cell.max.x;
        }
        match chosen {
            Some(0) => {
                let mut copy = sel.clone();
                let size = map.page_size(sel.id.page);
                let step = vec2(12.0, 12.0);
                let step = vec2(
                    if copy.rect.max.x + step.x > size.x { -step.x } else { step.x },
                    if copy.rect.max.y + step.y > size.y { -step.y } else { step.y },
                );
                copy.id = AnnotId { page: sel.id.page, index: usize::MAX };
                copy.rect = copy.rect.translate(step);
                copy.quads = copy.quads.iter().map(|q| q.translate(step)).collect();
                copy.strokes = copy.strokes.iter().map(|s| s.iter().map(|p| *p + step).collect()).collect();
                copy.reply_to = None;
                copy.locked = false;
                self.pending_select = Some((sel.id.page, copy.rect, ui.ctx.time));
                let now = ui.ctx.time;
                self.add(host, copy, now);
                self.selected = None;
            }
            Some(_) => {
                host.delete(sel.id);
                self.selected = None;
            }
            None => {}
        }
    }
}

/// The picture of a menu row: one of the annotator's glyphs or a library
/// icon.
#[derive(Clone, Copy)]
enum RowArt {
    Mark(Mark),
    Icon(Icon),
}

impl From<Mark> for RowArt {
    fn from(m: Mark) -> Self {
        RowArt::Mark(m)
    }
}

/// A menu row with its picture in the icon column, as `kit::menu::Row`
/// lays out the app's glyphs: the library indents a label only for its
/// own icons, so spaces make the room. `expands` opens rows under it in
/// place. Returns whether it was chosen (once folded, unless it expands).
fn row(ui: &mut Ui, label: &str, art: RowArt, expands: Option<bool>) -> bool {
    let k = (ui.ctx.theme.body_size / 17.0).max(1.0);
    let style = TextStyle::new(ui.ctx.theme.body_size);
    let space = (ui.layout_text("x x x x x", &style).size.x - ui.layout_text("xxxxx", &style).size.x) / 4.0;
    let room = " ".repeat((44.2 * k / space.max(1.0)).round() as usize);
    let padded = format!("{room}{label}");
    let mut item = MenuItem::new(&padded);
    if let Some(open) = expands {
        item = item.expands(open);
    }
    let r = ui.add(item);
    ui.ctx.access_label(r.id, label);
    let color = ui.surface.text_color();
    let c = vec2(r.rect.min.x + 39.3 * k, r.rect.center().y);
    match art {
        RowArt::Mark(m) => super::glyph::draw(ui, c, 20.0 * k, m, color),
        RowArt::Icon(i) => ui.painter().icon(c, 20.0 * k, i, color),
    }
    r.clicked
}

/// Whether `p` is inside the loop `path` (closed back to its start).
fn inside(path: &[Vec2], p: Vec2) -> bool {
    let mut odd = false;
    let n = path.len();
    for i in 0..n {
        let (a, b) = (path[i], path[(i + 1) % n]);
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            odd = !odd;
        }
    }
    odd
}

/// A row of a popover with a glyph and a check when it is the one in use.
/// A tap is reported at once; the popover stays.
fn check_row(ui: &mut Ui, label: &str, mark: Mark, on: bool) -> bool {
    let w = ui.available_width();
    let r = ui.allocate(vec2(w, 44.0));
    let id = ui.make_id(("check row", label));
    let res = ui.interact(id, r, Sense::Click);
    if let Some(n) = ui.access(id, Role::RadioButton, r) {
        n.label(label);
        n.selected(on);
    }
    ui.ctx.focusable(id);
    let hover = ui.ctx.animate_bool(id, res.held || res.hovered, Tuning::SNAP);
    let ink = ui.surface.text_color();
    let fill = ui.surface.fill_color();
    ui.painter().fill(r.shrink2(vec2(0.0, 2.0)), 12.0, fill.fade(hover));
    super::glyph::draw(ui, vec2(r.min.x + 22.0, r.center().y), 20.0, mark, ink);
    let l = ui.layout_text(label, &TextStyle::new(ui.ctx.theme.body_size));
    ui.painter().text(vec2(r.min.x + 50.0, r.center().y - l.size.y * 0.5), &l, ink);
    if on {
        ui.painter().icon(vec2(r.max.x - 20.0, r.center().y), 17.0, Icon::Check, ink);
    }
    if res.clicked {
        ui.ctx.haptic(Feel::Tick);
    }
    res.clicked
}

/// A row of line widths as dots of their size, the one in use ringed.
/// Returns the one chosen.
fn weights(ui: &mut Ui, steps: &[f32], current: f32, rgb: Rgb) -> Option<f32> {
    let mut chosen = None;
    let row = ui.allocate(vec2(ui.available_width(), 48.0));
    let n = steps.len();
    let cell = (row.width() / n as f32).min(48.0);
    let x0 = row.center().x - cell * n as f32 * 0.5;
    let ink = color_of(rgb);
    let accent = ui.ctx.theme.accent;
    let (lo, hi) = (steps[0], steps[n - 1]);
    // The step nearest what is in use is the one ringed.
    let near = steps
        .iter()
        .enumerate()
        .min_by(|a, b| (a.1 - current).abs().total_cmp(&(b.1 - current).abs()))
        .map_or(0, |e| e.0);
    for (i, w) in steps.iter().enumerate() {
        let r = Rect::from_min_size(vec2(x0 + cell * i as f32, row.min.y), vec2(cell, 48.0));
        let id = ui.make_id(("weight", i));
        let res = ui.interact(id, r, Sense::Click);
        if let Some(n) = ui.access(id, Role::RadioButton, r) {
            n.label(format!("Width {}", *w as i32));
            n.selected(i == near);
        }
        ui.ctx.focusable(id);
        if res.clicked {
            ui.ctx.haptic(Feel::Tick);
            chosen = Some(*w);
        }
        let k = flat_press(ui.ctx, &res);
        let d = 5.0 + 17.0 * ((w - lo) / (hi - lo).max(1e-3));
        let on = ui.ctx.animate_bool(id.with("on"), i == near, Tuning::SMOOTH);
        let dot = Rect::from_center_size(r.center(), Vec2::splat(d * k));
        let mut p = ui.painter();
        p.fill(dot, Corner::Capsule, ink.alpha(1.0));
        if ink.luma() > 0.86 {
            p.stroke(dot, Corner::Capsule, 0.5, Color::black(0.25));
        }
        if on > 0.002 {
            p.stroke(Rect::from_center_size(r.center(), Vec2::splat(32.0)), Corner::Capsule, 2.0, accent.fade(on));
        }
    }
    chosen
}

/// A colour of the grid: hue `h` (degrees) at lightness `l`, saturation `s`.
fn hsl(h: f32, s: f32, l: f32) -> Rgb {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = (h.rem_euclid(360.0)) / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r, g, b) = match hp as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c * 0.5;
    let to = |v: f32| ((v + m).clamp(0.0, 1.0) * 255.0).round() as u32;
    (to(r) << 16) | (to(g) << 8) | to(b)
}

/// The grid's colours: a row of greys, then twelve hues from deep to pale.
fn grid_color(row: usize, col: usize) -> Rgb {
    if row == 0 {
        let v = 1.0 - col as f32 / 11.0;
        let g = (v * 255.0).round() as u32;
        return (g << 16) | (g << 8) | g;
    }
    const HUES: [f32; 12] = [192.0, 212.0, 236.0, 268.0, 296.0, 334.0, 4.0, 22.0, 36.0, 50.0, 62.0, 92.0];
    let t = (row - 1) as f32 / 8.0;
    let l = 0.16 + 0.72 * t;
    let s = 1.0 - 0.25 * smoothstep(0.6, 1.0, t);
    hsl(HUES[col], s, l)
}

/// The colours: a grid of hues and greys, the opacity, and the saved
/// swatches. Returns the colour chosen, and whether the opacity changed.
fn colors(ui: &mut Ui, current: Rgb, opacity: Option<&mut f32>) -> (Option<Rgb>, bool) {
    let mut chosen = None;
    let ink = ui.surface.text_color();
    // Every other shade or so: a short grid keeps the menu small.
    const SHADES: [usize; 7] = [0, 2, 3, 4, 5, 6, 8];
    let (cols, rows) = (12usize, SHADES.len());
    let w = ui.available_width();
    let cell = (w / cols as f32).floor();
    let grid = Rect::from_min_size(ui.next_pos() + vec2((w - cell * cols as f32) * 0.5, 0.0), vec2(cell * cols as f32, cell * rows as f32));
    ui.allocate(vec2(w, grid.height()));
    {
        let mut p = ui.painter();
        let m = p.add_mask(grid, 8.0, false, Default::default());
        p.with_mask(m, |p| {
            for r in 0..rows {
                for c in 0..cols {
                    let q = Rect::from_min_size(grid.min + vec2(c as f32 * cell, r as f32 * cell), Vec2::splat(cell));
                    p.fill(q.expand(0.3), 0.0, color_of(grid_color(SHADES[r], c)));
                }
            }
        });
    }
    let gid = ui.make_id("color grid");
    let res = ui.interact(gid, grid, Sense::Click);
    if let Some(n) = ui.access(gid, Role::ColorWell, grid) {
        n.label("Color grid");
    }
    if res.clicked
        && let Some(pt) = res.pointer
    {
        let c = (((pt.x - grid.min.x) / cell) as usize).min(cols - 1);
        let r = (((pt.y - grid.min.y) / cell) as usize).min(rows - 1);
        chosen = Some(grid_color(SHADES[r], c));
        ui.ctx.haptic(Feel::Tick);
    }
    // The cell of the colour in use, ringed.
    let now = chosen.unwrap_or(current);
    for r in 0..rows {
        for c in 0..cols {
            if grid_color(SHADES[r], c) == now {
                let q = Rect::from_min_size(grid.min + vec2(c as f32 * cell, r as f32 * cell), Vec2::splat(cell));
                let mut p = ui.painter();
                p.stroke(q.shrink(1.0), 3.0, 2.4, Color::WHITE);
                p.stroke(q.shrink(2.6), 2.0, 0.8, Color::black(0.4));
            }
        }
    }
    let mut changed = false;
    if let Some(o) = opacity {
        ui.space(10.0);
        changed = pickers::opacity_slider(ui, now, o);
    }
    // One row of saved swatches: the first eight of the app's.
    ui.space(8.0);
    let per = 8usize;
    let d = 20.0;
    let gap = (w - d * per as f32) / (per as f32 - 1.0);
    let area = ui.allocate(vec2(w, d + 4.0));
    for (i, (rgb, name)) in PALETTE.iter().take(per).enumerate() {
        let q = Rect::from_min_size(area.min + vec2(i as f32 * (d + gap), 2.0), Vec2::splat(d));
        let id = ui.make_id(("saved", i));
        let res = ui.interact(id, q.expand(4.0), Sense::Click);
        if let Some(n) = ui.access(id, Role::RadioButton, q) {
            n.label(*name);
            n.selected(*rgb == now);
        }
        ui.ctx.focusable(id);
        if res.clicked {
            chosen = Some(*rgb);
            ui.ctx.haptic(Feel::Tick);
        }
        let k = flat_press(ui.ctx, &res);
        let col = color_of(*rgb);
        let s = q.scale_from_center(k, k);
        let mut p = ui.painter();
        p.fill(s, Corner::Capsule, col);
        if col.luma() > 0.8 {
            p.stroke(s, Corner::Capsule, 0.6, Color::black(0.18));
        }
        if *rgb == now {
            p.stroke(s.expand(3.0), Corner::Capsule, 2.0, ink);
        }
    }
    ui.space(2.0);
    (chosen, changed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_loop_holds_what_is_inside_it() {
        let square = [vec2(0.0, 0.0), vec2(10.0, 0.0), vec2(10.0, 10.0), vec2(0.0, 10.0)];
        assert!(inside(&square, vec2(5.0, 5.0)));
        assert!(!inside(&square, vec2(15.0, 5.0)));
    }

    #[test]
    fn shapes_fit_their_box() {
        for s in Shape::ALL {
            let strokes = s.strokes(vec2(100.0, 100.0), vec2(60.0, 40.0));
            let b = stroke_bounds(&strokes, 0.0);
            assert!(b.width() <= 60.5 && b.height() <= 40.5 && b.width() > 10.0, "{s:?} {b:?}");
        }
    }

    #[test]
    fn the_grid_runs_from_white_to_black_then_deep_to_pale() {
        assert_eq!(grid_color(0, 0), 0xFFFFFF);
        assert_eq!(grid_color(0, 11), 0x000000);
        let luma = |rgb: Rgb| color_of(rgb).luma();
        assert!(luma(grid_color(1, 3)) < luma(grid_color(9, 3)));
    }
}

#[cfg(test)]
mod ruler_tests {
    use super::*;

    #[test]
    fn holds_at_the_eighths_of_a_turn() {
        let (a, held) = snap_angle(2.0f32.to_radians());
        assert_eq!((a, held), (0.0, Some(0)));
        let (a, held) = snap_angle(46.5f32.to_radians());
        assert!((a.to_degrees() - 45.0).abs() < 1e-3);
        assert_eq!(held, Some(45));
        let (a, held) = snap_angle(30.0f32.to_radians());
        assert!((a.to_degrees() - 30.0).abs() < 1e-3);
        assert_eq!(held, None);
        assert_eq!(snap_angle((-91.0f32).to_radians()).1, Some(270));
    }

    #[test]
    fn reads_the_lean_from_level() {
        assert_eq!(shown_degrees(0.0), 0);
        assert_eq!(shown_degrees(30f32.to_radians()), 30);
        assert_eq!(shown_degrees(150f32.to_radians()), 30);
        assert_eq!(shown_degrees((-30f32).to_radians()), 30);
        assert_eq!(shown_degrees(90f32.to_radians()), 90);
        assert_eq!(shown_degrees(180f32.to_radians()), 0);
    }

    #[test]
    fn says_lengths_in_centimetres() {
        // An inch is 72 points, 2.54 cm.
        assert_eq!(length_label(72.0), "2.5 cm");
        assert_eq!(length_label(72.0 * 10.0), "25 cm");
    }
}
