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

/// The look of a stroke: its colour, opacity and width (a pen's or the
/// marker's).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct InkStyle {
    pub rgb: Rgb,
    pub opacity: f32,
    pub width: f32,
}

impl Default for InkStyle {
    fn default() -> Self {
        Self { rgb: Style::Ink.default_color(), opacity: 1.0, width: 1.0 }
    }
}

/// A stroke not yet put in the document.
#[derive(Clone, Debug)]
pub(super) struct Stroke {
    pub page: usize,
    pub live: Live,
    /// The shape it would snap to, while the finger rests.
    pub preview: Option<Live>,
    pub style: InkStyle,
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

/// One step of Draw's own undo: a stroke drawn, or an erase (which may also
/// have rubbed out ink that is already in the document).
#[derive(Clone, Debug)]
pub(super) enum InkEdit {
    Added(Stroke),
    Erased { before: Vec<Stroke>, after: Vec<Stroke>, document: bool },
}

/// The eraser's gesture under way, or waiting for the document's answer.
#[derive(Clone, Debug)]
pub(super) struct Erasing {
    page: usize,
    before: Vec<Stroke>,
    /// The path of the finger, in page points.
    path: Vec<Vec2>,
}

/// The state of Draw.
#[derive(Default)]
pub(super) struct DrawState {
    pub strokes: Vec<Stroke>,
    done: Vec<InkEdit>,
    undone: Vec<InkEdit>,
    current: Option<usize>,
    hold: Hold,
    /// The eraser is on: a drag removes what it crosses.
    pub erasing: bool,
    /// The marker is the pen: wide, see-through ink.
    pub marker: bool,
    /// The stroke follows the ruler's edge: a point on the edge and its
    /// direction, on screen.
    ruled: Option<(Vec2, Vec2)>,
    eraser: Option<Erasing>,
    /// Erases sent to the document, waiting to hear whether they took ink.
    waiting: std::collections::VecDeque<(Vec<Stroke>, Vec<Stroke>)>,
    /// Where the eraser is on screen, while a finger is down.
    cursor: Option<Vec2>,
}

impl DrawState {
    pub fn can_undo(&self) -> bool {
        !self.done.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }

    fn record(&mut self, e: InkEdit) {
        self.done.push(e);
        self.undone.clear();
    }

    /// Undoes one step. `true` when the document's undo has to follow.
    #[must_use]
    pub fn undo(&mut self) -> bool {
        self.current = None;
        let Some(e) = self.done.pop() else { return false };
        let mut document = false;
        match &e {
            InkEdit::Added(_) => {
                self.strokes.pop();
            }
            InkEdit::Erased { before, document: d, .. } => {
                self.strokes = before.clone();
                document = *d;
            }
        }
        self.undone.push(e);
        document
    }

    /// Redoes one step. `true` when the document's redo has to follow.
    #[must_use]
    pub fn redo(&mut self) -> bool {
        let Some(e) = self.undone.pop() else { return false };
        let mut document = false;
        match &e {
            InkEdit::Added(s) => self.strokes.push(s.clone()),
            InkEdit::Erased { after, document: d, .. } => {
                self.strokes = after.clone();
                document = *d;
            }
        }
        self.done.push(e);
        document
    }

    /// The document answered an erase: `took` when it rubbed out saved ink.
    pub fn erased(&mut self, took: bool) {
        if let Some((before, after)) = self.waiting.pop_front()
            && (took || !same_strokes(&before, &after))
        {
            self.record(InkEdit::Erased { before, after, document: took });
        }
    }

    /// The length in page points of the line being drawn along the ruler.
    pub fn ruled_length(&self) -> Option<f32> {
        self.ruled?;
        let pts = &self.strokes.get(self.current?)?.live.points;
        Some((*pts.last()? - *pts.first()?).length())
    }

    pub fn clear(&mut self) {
        self.strokes.clear();
        self.done.clear();
        self.undone.clear();
        self.eraser = None;
        self.waiting.clear();
        self.cursor = None;
        self.current = None;
    }
}

fn same_strokes(a: &[Stroke], b: &[Stroke]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.page == y.page && x.live.points == y.live.points)
}

/// Whether `p` is within `radius` of the eraser's path.
fn near_path(p: Vec2, path: &[Vec2], radius: f32) -> bool {
    match path {
        [] => false,
        [a] => (p - *a).length() <= radius,
        _ => path.windows(2).any(|w| seg_dist(p, w[0], w[1]) <= radius),
    }
}

/// `strokes` with the parts under the eraser's `path` on `page` taken out: a
/// stroke crossed in the middle becomes two (as Kotlin's `eraseDraftInk`).
pub(super) fn erase_strokes(strokes: &[Stroke], page: usize, path: &[Vec2], radius: f32) -> Vec<Stroke> {
    let mut out = Vec::new();
    for s in strokes {
        if s.page != page || path.is_empty() {
            out.push(s.clone());
            continue;
        }
        let source = &s.live.points;
        let mut sampled = Vec::new();
        for w in source.windows(2) {
            let steps = (((w[1] - w[0]).length() / (radius / 2.0)) as usize).clamp(1, 2000);
            for k in 0..steps {
                sampled.push(w[0] + (w[1] - w[0]) * (k as f32 / steps as f32));
            }
        }
        sampled.extend(source.last().copied());
        if !sampled.iter().any(|p| near_path(*p, path, radius)) {
            out.push(s.clone());
            continue;
        }
        let mut run: Vec<Vec2> = Vec::new();
        for p in sampled.iter().copied().chain([Vec2::splat(f32::NAN)]) {
            if p.x.is_nan() || near_path(p, path, radius) {
                if run.len() >= 2 {
                    let mut live = Live::default();
                    live.set(std::mem::take(&mut run));
                    live.finish();
                    out.push(Stroke { page, live, preview: None, style: s.style });
                }
                run.clear();
            } else {
                run.push(p);
            }
        }
    }
    out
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

    /// The look of the next stroke: the pen's or the marker's.
    pub(super) fn ink_style(&self) -> InkStyle {
        let (style, width) =
            if self.draw.marker { (Style::Marker, self.prefs.marker_width) } else { (Style::Ink, self.prefs.ink_width) };
        let (rgb, opacity) = self.prefs.style(style);
        InkStyle { rgb, opacity, width }
    }

    /// One frame of the active tool's layer: reads the finger and acts.
    pub(super) fn tool_layer(&mut self, ui: &mut Ui, map: &dyn PageMap, host: &mut dyn EditHost, tool: Tool) {
        let view = map.view().intersect(ui.clip);
        let events = self.finger(ui, view);
        let now = ui.ctx.time;
        for ev in events {
            // In Markup a finger on the ruler moves it, and a tap off a
            // selected mark lets it go.
            if tool.in_markup() {
                if self.ruler_event(ev, ui) {
                    continue;
                }
                if matches!(ev, Ev::Up(_, false)) && tool != Tool::Select {
                    self.selected = None;
                }
            }
            match tool {
                Tool::Draw => self.draw_event(ev, ui, map, host),
                Tool::Markup(kind) => self.markup_event(ev, ui, map, host, kind),
                Tool::Comment(mode) => {
                    self.tap_event(ev, map, |a, page, at| a.comment_tap(mode, page, at, now))
                }
                Tool::Text => self.tap_event(ev, map, |a, page, at| a.text_tap(page, at)),
                Tool::FillSign => self.fill_event(ev, ui, map, host),
                Tool::Select => self.lasso_event(ev, ui, map, host),
            }
        }
        if tool == Tool::Draw {
            self.draw_tick(ui);
        }
    }

    // ----- Draw

    fn draw_event(&mut self, ev: Ev, ui: &mut Ui, map: &dyn PageMap, host: &mut dyn EditHost) {
        let now = ui.ctx.time;
        if self.draw.erasing {
            self.erase_event(ev, ui, map, host);
            return;
        }
        match ev {
            Ev::Down(at) => {
                let Some(page) = map.page_at(at) else { return };
                // Started along the ruler, the line keeps to its edge, the ink
                // laid beside the edge (not under the ruler), with a tick.
                let half = self.ink_style().width * map.scale(page) * 0.5;
                self.draw.ruled = self.ruler_edge(at).map(|(a, d, out)| (a + out * half, d));
                if self.draw.ruled.is_some() {
                    ui.ctx.haptic(Feel::Tap);
                }
                let at = self.draw.ruled.map_or(at, |(a, d)| a + d * (at - a).dot(d));
                let pt = map.to_page(page, at);
                self.draw.undone.clear();
                let style = self.ink_style();
                self.draw.strokes.push(Stroke { page, live: Live::new(pt), preview: None, style });
                self.draw.current = Some(self.draw.strokes.len() - 1);
                self.draw.hold = Hold { anchor: at, since: now };
            }
            Ev::Move(at) if self.draw.ruled.is_some() => {
                let Some(i) = self.draw.current else { return };
                let Some((a, d)) = self.draw.ruled else { return };
                let page = self.draw.strokes[i].page;
                let end = map.clamp_to_page(page, a + d * (at - a).dot(d));
                let s = &mut self.draw.strokes[i];
                let start = s.live.points[0];
                s.live.set(vec![start, end]);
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
                let snap_on = self.prefs.snap && self.draw.ruled.take().is_none();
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
                    let drawn = s.clone();
                    self.draw.record(InkEdit::Added(drawn));
                }
            }
            Ev::Cancel => {
                self.draw.ruled = None;
                if let Some(i) = self.draw.current.take() {
                    self.draw.strokes.remove(i);
                }
            }
        }
    }

    /// The eraser: rubs out what it passes over, the strokes not yet in the
    /// document as it goes, the saved ink when the finger lifts. The object
    /// eraser takes whole marks.
    fn erase_event(&mut self, ev: Ev, ui: &mut Ui, map: &dyn PageMap, host: &mut dyn EditHost) {
        if self.prefs.eraser_object {
            self.object_erase_event(ev, ui, map, host);
            return;
        }
        let radius = self.prefs.eraser_radius;
        match ev {
            Ev::Down(at) => {
                let Some(page) = map.page_at(at) else { return };
                let pt = map.to_page(page, at);
                self.draw.cursor = Some(at);
                self.draw.eraser = Some(Erasing { page, before: self.draw.strokes.clone(), path: vec![pt] });
                self.draw.strokes = erase_strokes(&self.draw.strokes, page, &[pt], radius);
            }
            Ev::Move(at) | Ev::Up(at, _) => {
                let Some(mut e) = self.draw.eraser.take() else { return };
                self.draw.cursor = Some(at);
                let pt = map.clamp_to_page(e.page, at);
                let last = *e.path.last().unwrap_or(&pt);
                if (pt - last).length() >= 0.75 && e.path.len() < 4096 {
                    e.path.push(pt);
                    let before = self.draw.strokes.len();
                    self.draw.strokes = erase_strokes(&self.draw.strokes, e.page, &[last, pt], radius);
                    if self.draw.strokes.len() != before {
                        ui.ctx.haptic(Feel::Tick);
                    }
                }
                if matches!(ev, Ev::Up(..)) {
                    self.draw.cursor = None;
                    let after = erase_strokes(&e.before, e.page, &e.path, radius);
                    self.draw.strokes = after.clone();
                    if host.erase_ink(e.page, &e.path, radius) {
                        self.draw.waiting.push_back((e.before, after));
                    } else if !same_strokes(&e.before, &after) {
                        self.draw.record(InkEdit::Erased { before: e.before, after, document: false });
                    }
                } else {
                    self.draw.eraser = Some(e);
                }
            }
            Ev::Cancel => {
                self.draw.cursor = None;
                if let Some(e) = self.draw.eraser.take() {
                    self.draw.strokes = e.before;
                }
            }
        }
        ui.ctx.request_repaint();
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

    /// The object eraser: whatever mark the finger passes over goes whole,
    /// the strokes not yet in the document at once, the document's marks
    /// when the finger lifts (each one step of Undo).
    fn object_erase_event(&mut self, ev: Ev, ui: &mut Ui, map: &dyn PageMap, host: &mut dyn EditHost) {
        let radius = 6.0;
        match ev {
            Ev::Down(at) => {
                let Some(page) = map.page_at(at) else { return };
                self.draw.cursor = Some(at);
                let pt = map.to_page(page, at);
                self.draw.eraser = Some(Erasing { page, before: self.draw.strokes.clone(), path: vec![pt] });
            }
            Ev::Move(at) | Ev::Up(at, _) => {
                let Some(mut e) = self.draw.eraser.take() else { return };
                self.draw.cursor = Some(at);
                let pt = map.clamp_to_page(e.page, at);
                e.path.push(pt);
                let r = radius / map.scale(e.page).max(1e-3);
                let before = self.draw.strokes.len();
                let path = e.path.clone();
                self.draw.strokes.retain(|s| {
                    s.page != e.page || !s.live.points.iter().any(|p| near_path(*p, &path[path.len().saturating_sub(2)..], r))
                });
                if self.draw.strokes.len() != before {
                    ui.ctx.haptic(Feel::Tick);
                }
                if matches!(ev, Ev::Up(..)) {
                    self.draw.cursor = None;
                    let after = self.draw.strokes.clone();
                    if !same_strokes(&e.before, &after) {
                        self.draw.record(InkEdit::Erased { before: e.before, after, document: false });
                    }
                    let annots = host.annots();
                    let hit: Vec<AnnotId> = super::paint::on_page(&annots, e.page)
                        .iter()
                        .filter(|a| matches!(a.kind, Kind::Ink) || a.kind.is_markup())
                        .filter(|a| !a.locked && e.path.iter().any(|p| a.hit(*p, r)))
                        .map(|a| a.id)
                        .collect();
                    for id in hit {
                        host.delete(id);
                    }
                } else {
                    self.draw.eraser = Some(e);
                }
            }
            Ev::Cancel => {
                self.draw.cursor = None;
                if let Some(e) = self.draw.eraser.take() {
                    self.draw.strokes = e.before;
                }
            }
        }
        ui.ctx.request_repaint();
    }

    /// The strokes not yet in the document, each in its own look.
    pub(super) fn draw_live(&mut self, ui: &mut Ui, map: &dyn PageMap, host: &mut dyn EditHost) {
        for took in host.take_erased() {
            self.draw.erased(took);
        }
        if let (Some(at), Some(e)) = (self.draw.cursor, &self.draw.eraser) {
            let r = if self.prefs.eraser_object { 6.0 } else { self.prefs.eraser_radius * map.scale(e.page) };
            let ring = Rect::from_center_size(at, Vec2::splat(r * 2.0));
            let mut p = ui.painter();
            p.fill(ring, Corner::Capsule, Color::white(0.13));
            p.stroke(ring, Corner::Capsule, 1.5, Color::hex(0xE52237));
        }
        if self.draw.strokes.is_empty() {
            return;
        }
        let mut p = ui.painter();
        for s in &self.draw.strokes {
            let Some(r) = map.page_rect(s.page) else { continue };
            let xf = ink::page_transform(r.min, map.scale(s.page));
            let live = s.preview.as_ref().unwrap_or(&s.live);
            let pen = ink::pen(s.style.width);
            let color = color_of(s.style.rgb).fade(s.style.opacity);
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

#[cfg(test)]
mod eraser_tests {
    use super::*;

    fn line(page: usize, y: f32) -> Stroke {
        let mut live = Live::default();
        live.set((0..=20).map(|i| vec2(i as f32 * 5.0, y)).collect());
        Stroke { page, live, preview: None, style: InkStyle::default() }
    }

    #[test]
    fn a_crossing_eraser_cuts_a_stroke_in_two() {
        let s = vec![line(0, 10.0), line(1, 10.0), line(0, 90.0)];
        let out = erase_strokes(&s, 0, &[vec2(50.0, 0.0), vec2(50.0, 20.0)], 4.0);
        assert_eq!(out.len(), 4);
        assert!(out[0].live.points.iter().all(|p| p.x < 50.0));
        assert!(out[1].live.points.iter().all(|p| p.x > 50.0));
        assert!(same_strokes(&out[2..], &s[1..]));
    }

    #[test]
    fn draw_undo_brings_erased_ink_back() {
        let mut d = DrawState::default();
        d.strokes.push(line(0, 10.0));
        d.record(InkEdit::Added(d.strokes[0].clone()));
        d.waiting.push_back((d.strokes.clone(), Vec::new()));
        d.strokes.clear();
        d.erased(true);
        assert!(d.undo());
        assert_eq!(d.strokes.len(), 1);
        assert!(!d.undo());
        assert!(d.strokes.is_empty());
        assert!(!d.redo());
        assert!(d.redo());
        assert!(d.strokes.is_empty());
    }
}
