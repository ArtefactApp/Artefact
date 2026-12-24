//! The touch layers of the tools: one finger draws, marks or taps, a second
//! finger cancels it and pinches the canvas instead. Each tool turns the
//! finger's events into marks; nothing here knows how pages are drawn beyond
//! [`PageMap`].

use rust_glass::prelude::*;

use super::host::{EditHost, PageMap};
use super::ink::{self, Live};
use super::model::*;
use super::snap;
use super::tools::*;
use super::{Annotator, MARKUP_NO_TEXT};

/// How far a finger may stray from where it went down and still tap, in
/// points.
pub const SLOP: f32 = 8.0;
/// How long a finger rests before a stroke snaps, in seconds, and how still
/// it must stay, in points.
const HOLD_TIME: f64 = 0.5;
const HOLD_SLOP: f32 = 8.0;

/// A finger on the layer.
#[derive(Clone, Copy, Debug)]
pub(super) struct Press {
    origin: Vec2,
    moved: bool,
}

/// What the finger did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Ev {
    Down(Vec2),
    Move(Vec2),
    /// Lifted at the point; `true` when it moved past the slop on the way.
    Up(Vec2, bool),
    /// A second finger came: whatever the first started is dropped.
    Cancel,
}

/// A stroke not yet put in the document.
#[derive(Clone, Debug)]
pub(super) struct Stroke {
    pub page: usize,
    pub live: Live,
    /// The shape it would snap to, while the finger rests.
    pub preview: Option<Live>,
}

/// The finger's rest, for snapping by holding.
#[derive(Clone, Copy, Debug, Default)]
struct Hold {
    anchor: Vec2,
    since: f64,
}

/// The distance of `p` from the segment `a`-`b`.
fn seg_dist(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let l2 = ab.x * ab.x + ab.y * ab.y;
    let t = if l2 <= 1e-9 { 0.0 } else { (((p - a).x * ab.x + (p - a).y * ab.y) / l2).clamp(0.0, 1.0) };
    (p - (a + ab * t)).length()
}

/// The state of Draw.
#[derive(Default)]
pub(super) struct DrawState {
    pub strokes: Vec<Stroke>,
    pub redo: Vec<Stroke>,
    current: Option<usize>,
    hold: Hold,
    /// The eraser is on: a drag removes the strokes it crosses.
    pub erasing: bool,
}

impl DrawState {
    pub fn can_undo(&self) -> bool {
        !self.strokes.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self) {
        if let Some(s) = self.strokes.pop() {
            self.redo.push(s);
        }
        self.current = None;
    }

    pub fn redo(&mut self) {
        if let Some(s) = self.redo.pop() {
            self.strokes.push(s);
        }
    }

    pub fn clear(&mut self) {
        self.strokes.clear();
        self.redo.clear();
        self.current = None;
    }
}

/// The state of Markup.
#[derive(Default)]
pub(super) struct MarkupState {
    anchor: Option<(usize, usize)>,
    /// The rectangles of the text under the finger, in page points.
    pub rects: Vec<Rect>,
    pub page: usize,
}

impl Annotator {
    /// Reads the finger on `rect` (the view of the pages) into events.
    pub(super) fn finger(&mut self, ui: &mut Ui, rect: Rect) -> Vec<Ev> {
        let id = Id::new("annotate tool layer");
        let r = ui.interact(id, rect, Sense::Drag);
        let mut out = Vec::new();
        // Two fingers belong to the canvas: it pinches and pans.
        if ui.ctx.pinching() || ui.ctx.input.fingers_down() >= 2 {
            if self.press.take().is_some() {
                out.push(Ev::Cancel);
            }
            return out;
        }
        if r.pressed {
            let at = r.pointer.unwrap_or(rect.center());
            self.press = Some(Press { origin: at, moved: false });
            out.push(Ev::Down(at));
        }
        if let Some(mut press) = self.press {
            let at = r.pointer.or(ui.ctx.input.pointer).unwrap_or(press.origin);
            if (at - press.origin).length() > SLOP {
                press.moved = true;
            }
            if r.released {
                out.push(Ev::Move(at));
                out.push(Ev::Up(at, press.moved));
                self.press = None;
            } else if r.held {
                if r.delta != Vec2::ZERO && !r.pressed {
                    out.push(Ev::Move(at));
                }
                self.press = Some(press);
            } else if !r.pressed {
                // Lost without a lift: the window lost focus.
                out.push(Ev::Cancel);
                self.press = None;
            }
        }
        out
    }

    /// One frame of the active tool's layer: reads the finger and acts.
    pub(super) fn tool_layer(&mut self, ui: &mut Ui, map: &dyn PageMap, host: &mut dyn EditHost, tool: Tool) {
        let view = map.view().intersect(ui.clip);
        let events = self.finger(ui, view);
        let now = ui.ctx.time;
        for ev in events {
            match tool {
                Tool::Draw => self.draw_event(ev, ui, map),
                Tool::Markup(kind) => self.markup_event(ev, ui, map, host, kind),
                Tool::Comment(mode) => {
                    self.tap_event(ev, map, |a, page, at| a.comment_tap(mode, page, at, now))
                }
                Tool::Text => self.tap_event(ev, map, |a, page, at| a.text_tap(page, at)),
                Tool::FillSign => self.fill_event(ev, ui, map, host),
                Tool::Measure => self.measure_event(ev, map),
                Tool::AddLink => self.link_event(ev, map),
            }
        }
        if tool == Tool::Draw {
            self.draw_tick(ui);
        }
    }

    // ----- Draw

    fn draw_event(&mut self, ev: Ev, ui: &mut Ui, map: &dyn PageMap) {
        let now = ui.ctx.time;
        if self.draw.erasing {
            if let Ev::Down(at) | Ev::Move(at) | Ev::Up(at, _) = ev
                && let Some(page) = map.page_at(at)
            {
                let pt = map.to_page(page, at);
                let reach = 12.0 / map.scale(page).max(1e-3);
                let before = self.draw.strokes.len();
                self.draw.strokes.retain(|s| {
                    s.page != page
                        || !s.live.points.windows(2).any(|w| seg_dist(pt, w[0], w[1]) <= reach)
                            && !s.live.points.first().is_some_and(|p| (*p - pt).length() <= reach)
                });
                if self.draw.strokes.len() != before {
                    ui.ctx.haptic(Feel::Tick);
                    ui.ctx.request_repaint();
                }
            }
            return;
        }
        match ev {
            Ev::Down(at) => {
                let Some(page) = map.page_at(at) else { return };
                let pt = map.to_page(page, at);
                self.draw.redo.clear();
                self.draw.strokes.push(Stroke { page, live: Live::new(pt), preview: None });
                self.draw.current = Some(self.draw.strokes.len() - 1);
                self.draw.hold = Hold { anchor: at, since: now };
            }
            Ev::Move(at) => {
                let Some(i) = self.draw.current else { return };
                let page = self.draw.strokes[i].page;
                // A finger that leaves the page adds nothing until it is back.
                if map.page_rect(page).is_some_and(|r| r.contains(at)) {
                    let pt = map.to_page(page, at);
                    let s = &mut self.draw.strokes[i];
                    let min = 0.9 / map.scale(page).max(1e-3);
                    if s.live.points.last().is_none_or(|l| (*l - pt).length() >= min) {
                        s.live.push(pt);
                    }
                }
                if (at - self.draw.hold.anchor).length() > HOLD_SLOP {
                    self.draw.hold = Hold { anchor: at, since: now };
                    self.draw.strokes[i].preview = None;
                }
            }
            Ev::Up(..) => {
                let Some(i) = self.draw.current.take() else { return };
                let snap_on = self.prefs.snap;
                let s = &mut self.draw.strokes[i];
                if let Some(p) = s.preview.take() {
                    s.live = p;
                } else if snap_on && let Some(shape) = snap::recognise(&s.live.points) {
                    s.live.set(snap::outline(&shape));
                }
                if s.live.points.len() < 2 {
                    self.draw.strokes.remove(i);
                } else {
                    let pts = std::mem::take(&mut s.live.points);
                    s.live.set(ink::thin(&pts, 0.25));
                    s.live.finish();
                }
            }
            Ev::Cancel => {
                if let Some(i) = self.draw.current.take() {
                    self.draw.strokes.remove(i);
                }
            }
        }
    }

    /// The finger rests: after half a second the stroke shows the shape it
    /// would snap to.
    fn draw_tick(&mut self, ui: &mut Ui) {
        let Some(i) = self.draw.current else { return };
        let now = ui.ctx.time;
        if self.draw.strokes[i].preview.is_none() {
            if now - self.draw.hold.since >= HOLD_TIME {
                let s = &mut self.draw.strokes[i];
                if let Some(shape) = snap::recognise(&s.live.points) {
                    let mut l = Live::default();
                    l.set(snap::outline(&shape));
                    s.preview = Some(l);
                    ui.ctx.haptic(Feel::Tick);
                }
            } else {
                ui.ctx.request_repaint_after(std::time::Duration::from_millis(50));
            }
        }
    }

    /// The strokes not yet in the document, in the tool's colour.
    pub(super) fn draw_live(&mut self, ui: &mut Ui, map: &dyn PageMap) {
        if self.draw.strokes.is_empty() {
            return;
        }
        let (rgb, opacity) = self.prefs.style(Style::Ink);
        let color = color_of(rgb).fade(opacity);
        let width = self.prefs.ink_width;
        let pen = ink::pen(width);
        let mut p = ui.painter();
        for s in &self.draw.strokes {
            let Some(r) = map.page_rect(s.page) else { continue };
            let xf = ink::page_transform(r.min, map.scale(s.page));
            let live = s.preview.as_ref().unwrap_or(&s.live);
            live.each(|path| p.stroke_path_transformed(path, xf, &pen, color));
        }
    }

    // ----- Markup

    fn markup_event(
        &mut self,
        ev: Ev,
        ui: &mut Ui,
        map: &dyn PageMap,
        host: &mut dyn EditHost,
        kind: MarkupKind,
    ) {
        match ev {
            Ev::Down(at) => {
                let Some(page) = map.page_at(at) else { return };
                let Some(glyphs) = host.page_glyphs(page) else { return };
                if glyphs.is_empty() {
                    ui.ctx.toast(Some(Icon::Info), MARKUP_NO_TEXT);
                    return;
                }
                let pt = map.to_page(page, at);
                self.markup.anchor = glyphs.nearest(pt).map(|g| (page, g));
                self.markup.page = page;
                self.markup.rects.clear();
            }
            Ev::Move(at) => {
                let Some((page, anchor)) = self.markup.anchor else { return };
                // The finger stays on the page of its first glyph.
                if !map.page_rect(page).is_some_and(|r| r.contains(at)) {
                    return;
                }
                let Some(glyphs) = host.page_glyphs(page) else { return };
                let pt = map.to_page(page, at);
                if let Some(g) = glyphs.nearest(pt) {
                    let (a, b) = (anchor.min(g), anchor.max(g));
                    self.markup.rects = glyphs.rects(a, b + 1);
                }
            }
            Ev::Up(..) => {
                self.markup.anchor = None;
                let rects = std::mem::take(&mut self.markup.rects);
                if !rects.is_empty() {
                    self.commit_markup(host, kind, self.markup.page, rects);
                }
            }
            Ev::Cancel => {
                self.markup.anchor = None;
                self.markup.rects.clear();
            }
        }
    }

    /// The text under the finger, in the colour of the sub-tool.
    pub(super) fn markup_live(&mut self, ui: &mut Ui, map: &dyn PageMap, kind: MarkupKind) {
        if self.markup.rects.is_empty() {
            return;
        }
        let (rgb, opacity) = self.prefs.style(kind.style());
        let color = color_of(rgb);
        let page = self.markup.page;
        let scale = map.scale(page);
        let mut p = ui.painter();
        for q in &self.markup.rects {
            let r = map.rect_to_screen(page, *q);
            match kind {
                MarkupKind::Highlight => p.fill(r, 0.0, color.alpha(0.4 * opacity)),
                MarkupKind::Underline => {
                    let y = r.max.y - 1.0 * scale.max(0.5);
                    p.line(vec2(r.min.x, y), vec2(r.max.x, y), 2.0, color.fade(opacity));
                }
                MarkupKind::Strike => {
                    p.line(
                        vec2(r.min.x, r.center().y),
                        vec2(r.max.x, r.center().y),
                        2.0,
                        color.fade(opacity),
                    );
                }
            }
        }
    }

    // ----- taps

    /// Comment and Text: a tap on a page, not a drag, calls `tap`.
    fn tap_event(&mut self, ev: Ev, map: &dyn PageMap, tap: impl FnOnce(&mut Self, usize, Vec2)) {
        if let Ev::Up(at, false) = ev
            && let Some(page) = map.page_at(at)
        {
            tap(self, page, map.to_page(page, at));
        }
    }
}
