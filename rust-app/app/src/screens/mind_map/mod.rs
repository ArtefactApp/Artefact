//! The mind map: a canvas you pan and zoom, the ideas as glass on it, joined
//! by branches, with a bar of glass over it at the top and one at the foot.
//!
//! One screen for `Route::MindMap(id)`. The map lives in `mock::Data`, so the
//! desk card follows every edit; what the screen needs beside it (folds,
//! drag offsets, undo) is kept per map in [`State`].
//!
//! Tap an idea to pick it, tap it again to type; drag it to move it, or drop
//! it on another idea to move it there; drag the paper to pan; the wheel and
//! the +/- buttons zoom.

mod bars;
#[cfg(test)]
mod captures;
mod draw;
mod model;

use std::collections::HashMap;

use rust_glass::input::{ImeState, Key};
use rust_glass::paint::Feather;
use rust_glass::prelude::*;

use crate::kit::canvas::{Canvas, Gesture};
use crate::mock::{Data, MapId, MindMap};
use crate::shell::{Nav, Route};
use bars::Action;
use draw::Scene;
use model::{Layout, PALETTE, Remap, Work};

/// What a press on the canvas landed on.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Press {
    Badge(usize),
    Idea(usize),
    Paper,
}

/// An idea being typed.
struct Typing {
    node: usize,
    text: String,
    /// The idea was just added: its undo step is the add.
    fresh: bool,
}

/// An idea that is to be deleted once asked.
struct Ask {
    node: usize,
    title: String,
    message: String,
}

#[derive(Default)]
pub struct State {
    current: Option<MapId>,
    /// When the screen was last drawn, to tell a new visit from a frame.
    seen: f64,
    works: HashMap<MapId, Work>,
    canvas: Canvas,
    fitted: bool,
    refit: bool,
    /// The idea to bring into view, once placed.
    show_idea: bool,
    open_new: bool,
    selected: Option<usize>,
    typing: Option<Typing>,
    /// The field is to take the keyboard, with its text selected.
    focus: bool,
    field: Option<Id>,
    field_focused: bool,
    keyboard_up: bool,
    keyboard_gone: Option<f64>,
    press: Option<Press>,
    /// The idea being carried.
    drag: Option<usize>,
    /// The idea last carried, while it settles back.
    lift_node: Option<usize>,
    target: Option<usize>,
    ask: Option<Ask>,
    ask_open: bool,
    dirty: bool,
    /// A map dropped as the screen leaves, drawn until it has gone.
    ghost: Option<MindMap>,
    /// The bar at the foot as it was drawn, and the one it is turning into.
    foot_shown: Option<bars::Kind>,
    foot_from: Option<bars::Kind>,
    foot_t: Spring,
    /// The ideas on screen, in points, by index: for captures.
    pub rects: Vec<Rect>,
}

/// The map being edited and what is kept beside it.
struct Doc<'a> {
    map: &'a mut MindMap,
    work: &'a mut Work,
}

/// The words the desk gives the centre of a map made on the spot.
const PLACEHOLDER: &str = "Main idea";

/// The root is not one of the 400 ideas Kotlin keeps when opening a map.
const MAX_IDEAS: usize = 400;

/// How much one tap of the zoom buttons zooms.
const ZOOM_STEP: f32 = 1.25;

pub fn show(state: &mut State, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data) {
    let Route::MindMap(id) = nav.current() else { return };
    let at = data.maps.iter().position(|m| m.id == id);
    let entering = state.current != Some(id) || ctx.time - state.seen > 1.0;
    if entering && let Some(i) = at {
        cap_loaded_map(&mut data.maps[i]);
    }
    // A map dropped because it was left empty is drawn from its last look
    // until the page has slid away.
    let mut ghost = state.ghost.take().filter(|g| g.id == id);
    let present = at.map(|i| &data.maps[i]).or(ghost.as_ref());
    let Some(present) = present else { return };
    // A new visit, or another map: start from a fitted view.
    if entering {
        state.open(id, present);
    }
    state.seen = ctx.time;
    let mut work = state.works.remove(&id).unwrap_or_default();
    let map = match at {
        Some(i) => &mut data.maps[i],
        None => ghost.as_mut().expect("the map is here or in the ghost"),
    };
    let leave = state.frame(&mut Doc { map, work: &mut work }, ctx, area);
    let empty = {
        let m = at.map(|i| &data.maps[i]).or(ghost.as_ref());
        m.is_some_and(|m| m.nodes.len() <= 1 && m.nodes.first().is_none_or(|n| n.text.trim().is_empty()))
    };
    state.works.insert(id, work);
    if leave {
        if empty && let Some(i) = at {
            // A map left empty is not kept.
            ghost = Some(data.maps.remove(i));
            state.works.remove(&id);
        }
        nav.back();
        ctx.request_repaint();
        ctx.request_relayout();
    }
    if at.is_none() || leave {
        state.ghost = ghost;
    }
}

fn cap_loaded_map(map: &mut MindMap) {
    map.nodes.truncate(MAX_IDEAS + 1);
}

#[cfg(test)]
mod load_cap_tests {
    use super::*;

    #[test]
    fn opening_a_map_keeps_400_ideas_after_its_root() {
        let mut data = Data::new();
        let id = data.new_map();
        let map = data.map_mut(id).unwrap();
        map.nodes.extend((0..450).map(|i| crate::mock::MapNode {
            text: format!("Idea {i}"),
            parent: Some(0),
            side: 1,
            color: 0x0A84FF,
        }));

        cap_loaded_map(map);

        assert_eq!(map.nodes.len(), MAX_IDEAS + 1);
        assert_eq!(map.nodes[0].parent, None);
        assert_eq!(map.nodes[MAX_IDEAS].text, "Idea 399");
    }
}

impl State {
    fn open(&mut self, id: MapId, map: &MindMap) {
        let keep = std::mem::take(&mut self.works);
        *self = State { current: Some(id), works: keep, ..State::default() };
        // A map made just now: its centre is empty, or still the placeholder
        // the desk gave it, and is typed at once.
        self.open_new = map.nodes.len() <= 1
            && map.nodes.first().is_none_or(|n| {
                n.text.trim().is_empty() || (map.title.trim().is_empty() && n.text == PLACEHOLDER)
            });
    }

    /// One frame. Returns `true` when the screen is to close.
    fn frame(&mut self, doc: &mut Doc, ctx: &mut Context, area: Rect) -> bool {
        doc.work.sync(doc.map);
        self.dirty = false;
        if self.selected.is_some_and(|i| i >= doc.map.nodes.len()) {
            self.selected = None;
        }
        let screen = ctx.screen;
        let view = Rect { min: vec2(area.min.x, screen.min.y), max: vec2(area.max.x, screen.max.y) };
        let fit_view = Rect {
            min: vec2(area.min.x + 20.0, area.min.y + 100.0),
            max: vec2(area.max.x - 20.0, (area.max.y - 130.0).max(area.min.y + 140.0)),
        };
        // A larger window fits the map larger: ideas stay as readable as on a phone.
        let fit_limits =
            (draw::FIT.0, draw::FIT.1 * (area.width().min(area.height()) / 412.0).clamp(1.0, 1.7));
        let mut layout = Layout::new(ctx, doc.map, doc.work);

        // The camera: fitted at first, then following what it is told.
        self.canvas.step(ctx);
        if !self.fitted && layout.bounds.is_positive() {
            let (s, p) = Canvas::fit(layout.bounds, fit_view, fit_limits);
            self.canvas.set(s, p);
            self.fitted = true;
            if self.open_new {
                self.open_new = false;
                if doc.map.nodes.first().is_some_and(|n| n.text == PLACEHOLDER) {
                    model::set_text(doc.map, 0, "");
                    layout = Layout::new(ctx, doc.map, doc.work);
                }
                self.start_typing(doc, ctx, 0, true);
            }
        }

        // The pointer over the paper.
        let mut gesture = Gesture::default();
        let canvas_id = Id::new("mind map canvas");
        region(ctx, "mind map canvas", view, |ui| {
            ui.clip = view;
            gesture = self.canvas.gesture(ui, canvas_id, view);
        });
        self.pointer(doc, ctx, &layout, gesture);
        if self.dirty {
            layout = Layout::new(ctx, doc.map, doc.work);
            self.dirty = false;
        }

        // The bars, and what they ask for.
        let mut asks: Vec<Action> = Vec::new();
        self.bars(doc, ctx, area, &mut asks);
        let mut leave = false;
        for a in asks {
            leave |= self.act(doc, ctx, a, view, fit_view);
        }
        self.keyboard(doc, ctx);
        if self.dirty {
            layout = Layout::new(ctx, doc.map, doc.work);
        }

        // Bring the idea being typed into view, or fit the map.
        if self.show_idea {
            self.show_idea = false;
            if let Some(i) = self.typing.as_ref().map(|t| t.node).filter(|&i| i < layout.nodes.len()) {
                let scale = self.canvas.target().0.clamp(0.85, 1.6);
                let want = vec2(screen.center().x, screen.min.y + screen.height() * 0.30);
                let (s, p) = Canvas::bring(layout.nodes[i].rect.center(), want, scale);
                self.canvas.glide_to(s, p);
            }
        }
        if self.refit {
            self.refit = false;
            let (s, p) = Canvas::fit(layout.bounds, fit_view, fit_limits);
            self.canvas.glide_to(s, p);
        }

        // The idea being carried rises under the finger, and settles when
        // it is let go.
        if let Some(d) = self.drag {
            self.lift_node = Some(d);
        }
        let lift = ctx.animate(Id::new("mind map lift"), self.drag.is_some() as u32 as f32, Tuning::SNAP);
        if lift < 0.01 && self.drag.is_none() {
            self.lift_node = None;
        }

        // The paper, the branches and the ideas. They fade out under the bars
        // instead of ending sharply beneath them.
        let scene = Scene {
            layout: &layout,
            canvas: &self.canvas,
            view,
            selected: self.selected,
            target: self.target,
            lifted: self.lift_node,
            lift,
        };
        let fade = Rect { min: vec2(view.min.x, area.min.y + 10.0), max: vec2(view.max.x, area.max.y - 6.0) };
        region(ctx, "mind map canvas", view, |ui| {
            ui.clip = view;
            let feather = Feather { top: 44.0, bottom: 64.0, ..Default::default() };
            ui.mask = ui.painter().add_mask(fade, 0.0, false, feather);
            draw::dots(ui, scene.canvas, view);
            draw::branches(ui, &scene);
            let id = ui.make_id("ideas");
            draw::ideas(ui, &scene, id);
        });
        self.rects = layout.nodes.iter().map(|p| self.canvas.rect_to_screen(p.rect)).collect();

        self.delete_alert(doc, ctx);
        // Back: finish typing, then drop the selection, then leave.
        if !self.ask_open && ctx.input.take_key(Key::Escape) {
            if self.typing.is_some() {
                self.finish_typing(doc, ctx);
            } else if self.selected.is_some() {
                self.select(ctx, None);
            } else {
                leave = true;
            }
        }
        if self.canvas.target().0 != self.canvas.scale {
            ctx.request_repaint();
        }
        leave
    }

    // ------------------------------------------------------------ pointer

    fn pointer(&mut self, doc: &mut Doc, ctx: &mut Context, layout: &Layout, g: Gesture) {
        let s = self.canvas.scale;
        if g.cancelled {
            // A second finger took the press: nothing is tapped or dropped.
            self.press = None;
            self.drag = None;
            self.target = None;
            self.dirty = true;
        }
        if let Some(at) = g.press {
            let p = self.canvas.to_map(at);
            self.press = Some(if let Some(b) = layout.badge_at(p, (22.0 / s).max(17.0)) {
                Press::Badge(b)
            } else if let Some(i) = layout.hit(p, 6.0 / s, None) {
                Press::Idea(i)
            } else {
                Press::Paper
            });
        }
        if g.drag_started.is_some()
            && let Some(Press::Idea(i)) = self.press
            && i != 0
        {
            // Lifted: the idea follows the finger from here.
            self.finish_typing(doc, ctx);
            doc.work.keep(doc.map);
            self.select(ctx, Some(i));
            self.drag = Some(i);
            ctx.haptic(Feel::Press);
        }
        if let Some((at, delta)) = g.drag {
            match self.drag {
                Some(i) if i < doc.work.extras.len() => {
                    doc.work.extras[i].dx += delta.x / s;
                    doc.work.extras[i].dy += delta.y / s;
                    // Another idea under the finger, not its own branch or its parent.
                    let p = self.canvas.to_map(at);
                    let parent = doc.map.nodes[i].parent;
                    let over = layout.hit(p, 0.0, Some(i)).filter(|&t| Some(t) != parent);
                    if over != self.target {
                        if over.is_some() {
                            ctx.haptic(Feel::Tick);
                        }
                        self.target = over;
                    }
                    self.dirty = true;
                }
                _ => self.canvas.pan_by(delta),
            }
            ctx.request_repaint();
        }
        if let Some((_, dragged)) = g.release {
            let press = self.press.take();
            if dragged {
                if let Some(i) = self.drag.take() {
                    if let Some(t) = self.target.take()
                        && let Some(remap) = model::reparent(doc.map, doc.work, i, t)
                    {
                        self.remap(&remap);
                        ctx.haptic(Feel::Confirm);
                    }
                    self.dirty = true;
                }
            } else if let Some(p) = press {
                self.tap(doc, ctx, p);
            }
        }
    }

    fn tap(&mut self, doc: &mut Doc, ctx: &mut Context, press: Press) {
        match press {
            Press::Badge(b) => self.fold(doc, ctx, b),
            Press::Idea(i) => {
                if self.typing.as_ref().is_some_and(|t| t.node == i) {
                    return;
                }
                if self.typing.is_some() {
                    self.finish_typing(doc, ctx);
                    self.select(ctx, Some(i));
                } else if self.selected == Some(i) {
                    self.start_typing(doc, ctx, i, false);
                } else {
                    self.select(ctx, Some(i));
                    ctx.haptic(Feel::Tick);
                }
            }
            Press::Paper => {
                self.finish_typing(doc, ctx);
                self.select(ctx, None);
            }
        }
    }

    // ------------------------------------------------------------ bars

    fn bars(&mut self, doc: &mut Doc, ctx: &mut Context, area: Rect, out: &mut Vec<Action>) {
        // On a wide screen the glass keeps to a column in the middle.
        let area = bars::column(area);
        let top = bars::Top {
            title: doc.map.nodes.first().map_or("", |n| n.text.as_str()),
            can_undo: doc.work.can_undo(),
            can_redo: doc.work.can_redo(),
            one_sided: doc.work.one_sided,
        };
        bars::top(ctx, area, top, out);

        // What the bar at the foot is now; when it is another bar, it turns
        // into it over a moment.
        let tools = self.selected.filter(|_| self.typing.is_none()).map(|i| {
            let node = &doc.map.nodes[i];
            let palette_slot = doc
                .work
                .extras
                .get(i)
                .is_some_and(|e| e.picked)
                .then(|| PALETTE.iter().position(|c| c.to_hex() == node.color))
                .flatten();
            bars::Tools {
                centre: i == 0,
                has_kids: doc.map.nodes.iter().any(|n| n.parent == Some(i)),
                folded: doc.work.extras.get(i).is_some_and(|e| e.collapsed),
                colour: Color::hex(node.color),
                palette_slot,
            }
        });
        let kind = match (&self.typing, &tools) {
            (Some(t), _) => bars::Kind::Typing { centre: t.node == 0, text: t.text.clone() },
            (None, Some(t)) => bars::Kind::Tools(t.clone()),
            (None, None) => bars::Kind::Hint,
        };
        if self.foot_shown.as_ref().is_some_and(|k| !k.same_shape(&kind)) {
            self.foot_from = self.foot_shown.take();
            self.foot_t = Spring::new(0.0);
        }
        if self.foot_t.step(1.0, ctx.tuning(Tuning::new(0.38, 1.0)), ctx.dt) {
            ctx.request_repaint();
        } else {
            self.foot_from = None;
        }
        self.foot_shown = Some(kind);

        if let Some(t) = &mut self.typing
            && self.focus
            && let Some(id) = self.field
        {
            // The keyboard up, and the whole text selected.
            self.focus = false;
            ctx.set_focus(Some(id));
            ctx.input.ime_edit =
                Some(ImeState { text: t.text.clone(), selection: (0, t.text.len()), composing: None });
        }
        let hint = match self.typing.as_ref().map(|t| t.node) {
            Some(0) => "Central idea",
            _ => "New idea",
        };
        let now = match (&mut self.typing, &tools) {
            (Some(t), _) => bars::Live::Typing { centre: t.node == 0, text: &mut t.text, hint },
            (None, Some(t)) => bars::Live::Tools(t),
            (None, None) => bars::Live::Hint,
        };
        let foot = bars::Foot { now, from: self.foot_from.as_ref(), t: self.foot_t.value };
        let (focused, id) = bars::foot(ctx, area, foot, out);
        if let Some(t) = &mut self.typing {
            // Enter finishes, as Done does.
            if self.field_focused && ctx.input.key(Key::Enter) {
                out.push(Action::Done);
            }
            self.field = Some(id);
            self.field_focused = focused;
            t.text = t.text.replace(['\n', '\r'], " ");
            model::set_text(doc.map, t.node, &t.text);
            self.dirty = true;
        }
    }

    fn act(&mut self, doc: &mut Doc, ctx: &mut Context, a: Action, view: Rect, fit_view: Rect) -> bool {
        let _ = fit_view;
        match a {
            Action::Back => {
                self.finish_typing(doc, ctx);
                return true;
            }
            Action::Undo | Action::Redo => {
                self.finish_typing(doc, ctx);
                let done = if a == Action::Undo { doc.work.undo(doc.map) } else { doc.work.redo(doc.map) };
                if done {
                    doc.work.sync(doc.map);
                    if self.selected.is_some_and(|i| i >= doc.map.nodes.len()) {
                        self.select(ctx, None);
                    }
                    ctx.haptic(Feel::Tick);
                    self.dirty = true;
                }
            }
            Action::Fit => self.refit = true,
            Action::ToggleSides => {
                self.finish_typing(doc, ctx);
                doc.work.keep(doc.map);
                let one = !doc.work.one_sided;
                model::set_one_sided(doc.map, doc.work, one);
                self.dirty = true;
                self.refit = true;
            }
            Action::Export(kind) => {
                let name = model::file_stem(doc.map);
                let ext = match kind {
                    "png" => "png",
                    "pdf" => "pdf",
                    _ => "opml",
                };
                ctx.toast(Some(Icon::Check), format!("Saved as {name}.{ext} in Downloads"));
            }
            Action::ZoomIn => self.canvas.glide_zoom(ZOOM_STEP, view.center()),
            Action::ZoomOut => self.canvas.glide_zoom(1.0 / ZOOM_STEP, view.center()),
            Action::Child => {
                if self.blank_typing() {
                    ctx.haptic(Feel::Reject);
                    return false;
                }
                let parent = self.typing.as_ref().map(|t| t.node).or(self.selected).unwrap_or(0);
                self.finish_typing(doc, ctx);
                self.add_child(doc, ctx, parent);
            }
            Action::AddIdea => self.add_child(doc, ctx, 0),
            Action::Sibling => {
                if self.blank_typing() {
                    ctx.haptic(Feel::Reject);
                    return false;
                }
                let n = self.typing.as_ref().map(|t| t.node).or(self.selected);
                self.finish_typing(doc, ctx);
                if let Some(n) = n.filter(|&n| n != 0) {
                    self.add_sibling(doc, ctx, n);
                }
            }
            Action::Edit => {
                if let Some(i) = self.selected {
                    self.start_typing(doc, ctx, i, false);
                }
            }
            Action::Colour(slot) => {
                if let Some(i) = self.selected {
                    doc.work.keep(doc.map);
                    model::set_colour(doc.map, doc.work, i, slot.map(|k| PALETTE[k]));
                    ctx.haptic(Feel::Tick);
                    self.dirty = true;
                }
            }
            Action::Fold => {
                if let Some(i) = self.selected {
                    self.fold(doc, ctx, i);
                }
            }
            Action::Delete => {
                if let Some(i) = self.selected {
                    self.delete(doc, ctx, i);
                }
            }
            Action::Done => self.finish_typing(doc, ctx),
        }
        false
    }

    /// Typing ends when the keyboard goes away.
    fn keyboard(&mut self, doc: &mut Doc, ctx: &mut Context) {
        if self.typing.is_none() {
            self.keyboard_up = false;
            self.keyboard_gone = None;
            return;
        }
        if ctx.keyboard_height > 1.0 {
            self.keyboard_up = true;
            self.keyboard_gone = None;
        } else if self.keyboard_up {
            // A grace, so moving to the next idea does not end it.
            let since = *self.keyboard_gone.get_or_insert(ctx.time);
            if ctx.time - since > 0.35 {
                self.finish_typing(doc, ctx);
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
        }
    }

    // ------------------------------------------------------------ edits

    /// An idea that is not the centre is being typed and has no words yet:
    /// it would not be kept, so nothing is added beside or under it.
    fn blank_typing(&self) -> bool {
        self.typing.as_ref().is_some_and(|t| t.node != 0 && t.text.trim().is_empty())
    }

    fn select(&mut self, ctx: &mut Context, i: Option<usize>) {
        if self.selected != i {
            ctx.set_popup(bars::colour_tool(), false);
        }
        self.selected = i;
    }

    /// Where the ideas went after an edit that moved them in the list.
    fn remap(&mut self, r: &Remap) {
        let to = |i: usize| r.get(i).copied().flatten();
        self.selected = self.selected.and_then(to);
        if let Some(t) = &mut self.typing {
            match to(t.node) {
                Some(n) => t.node = n,
                None => self.typing = None,
            }
        }
        self.drag = self.drag.and_then(to);
        self.target = None;
        self.press = None;
        self.dirty = true;
    }

    fn start_typing(&mut self, doc: &mut Doc, ctx: &mut Context, i: usize, fresh: bool) {
        if i >= doc.map.nodes.len() {
            return;
        }
        self.finish_typing(doc, ctx);
        if !fresh {
            doc.work.keep(doc.map);
        }
        self.select(ctx, Some(i));
        self.typing = Some(Typing { node: i, text: doc.map.nodes[i].text.clone(), fresh });
        self.focus = true;
        self.show_idea = true;
        self.dirty = true;
    }

    fn finish_typing(&mut self, doc: &mut Doc, ctx: &mut Context) {
        let Some(t) = self.typing.take() else { return };
        ctx.set_focus(None);
        self.dirty = true;
        if t.node >= doc.map.nodes.len() {
            return;
        }
        let words = t.text.trim().to_string();
        if words.is_empty() && t.node != 0 {
            // An empty idea is not kept; its parent is picked.
            let parent = doc.map.nodes[t.node].parent;
            if let Some(remap) = model::delete(doc.map, doc.work, t.node) {
                self.remap(&remap);
                self.selected = parent.and_then(|p| remap.get(p).copied().flatten());
            }
            doc.work.drop_if_unchanged(doc.map);
        } else {
            model::set_text(doc.map, t.node, &words);
            if !t.fresh {
                doc.work.drop_if_unchanged(doc.map);
            }
        }
    }

    fn add_child(&mut self, doc: &mut Doc, ctx: &mut Context, parent: usize) {
        self.finish_typing(doc, ctx);
        if parent >= doc.map.nodes.len() {
            return;
        }
        doc.work.keep(doc.map);
        let (idx, remap) = model::add_child(doc.map, doc.work, parent);
        self.remap(&remap);
        ctx.haptic(Feel::Rise);
        self.start_typing(doc, ctx, idx, true);
    }

    fn add_sibling(&mut self, doc: &mut Doc, ctx: &mut Context, n: usize) {
        if n >= doc.map.nodes.len() {
            return;
        }
        doc.work.keep(doc.map);
        match model::add_sibling(doc.map, doc.work, n) {
            Some((idx, remap)) => {
                self.remap(&remap);
                ctx.haptic(Feel::Rise);
                self.start_typing(doc, ctx, idx, true);
            }
            None => doc.work.drop_if_unchanged(doc.map),
        }
    }

    fn fold(&mut self, doc: &mut Doc, ctx: &mut Context, i: usize) {
        self.finish_typing(doc, ctx);
        if !doc.map.nodes.iter().any(|n| n.parent == Some(i)) {
            return;
        }
        doc.work.keep(doc.map);
        let folded = model::toggle_fold(doc.map, doc.work, i);
        ctx.haptic(if folded { Feel::ToggleOff } else { Feel::ToggleOn });
        // What is under a folded idea cannot stay picked.
        self.dirty = true;
    }

    /// Delete asks first when ideas go with it.
    fn delete(&mut self, doc: &mut Doc, ctx: &mut Context, i: usize) {
        if i == 0 || i >= doc.map.nodes.len() {
            return;
        }
        self.finish_typing(doc, ctx);
        let under = model::descendants(&doc.map.nodes, i).len();
        if under == 0 {
            self.remove(doc, ctx, i);
            return;
        }
        let name = doc.map.nodes[i].text.trim();
        let name = if name.is_empty() { "this idea".to_string() } else { format!("\u{201C}{name}\u{201D}") };
        self.ask = Some(Ask {
            node: i,
            title: "Delete the branch?".into(),
            message: format!(
                "{name} and the {under} idea{} under it will go. You can undo it.",
                if under == 1 { "" } else { "s" }
            ),
        });
        self.ask_open = true;
    }

    fn remove(&mut self, doc: &mut Doc, ctx: &mut Context, i: usize) {
        let parent = doc.map.nodes[i].parent;
        doc.work.keep(doc.map);
        if let Some(remap) = model::delete(doc.map, doc.work, i) {
            self.remap(&remap);
            self.selected = parent.and_then(|p| remap.get(p).copied().flatten());
            ctx.set_popup(bars::colour_tool(), false);
            ctx.haptic(Feel::Fall);
        }
    }

    /// The alert of a delete that takes ideas with it, and the toast after it.
    fn delete_alert(&mut self, doc: &mut Doc, ctx: &mut Context) {
        let Some(ask) = &self.ask else { return };
        let (title, message, node) = (ask.title.clone(), ask.message.clone(), ask.node);
        let picked = alert(
            ctx,
            Id::new("mind map delete"),
            &mut self.ask_open,
            &title,
            &message,
            &["Cancel", "Delete"],
        );
        if picked == Some(1) {
            if node < doc.map.nodes.len() {
                self.remove(doc, ctx, node);
            }
            ctx.toast(Some(Icon::Trash), "Branch deleted");
        }
        if !self.ask_open && picked.is_some() {
            self.ask = None;
        }
        // The alert closed by a press outside or Escape: let it finish folding.
        if !self.ask_open && picked.is_none() && !ctx.is_morphing(Id::new("mind map delete")) {
            self.ask = None;
        }
    }
}

#[cfg(test)]
impl State {
    /// The screen rectangle of idea `i`, for tests.
    pub(crate) fn idea_rect(&self, i: usize) -> Rect {
        self.rects[i]
    }

    /// The bar at the foot is not turning into another.
    pub(crate) fn foot_settled(&self) -> bool {
        self.foot_from.is_none()
    }

    pub(crate) fn zoom(&self) -> f32 {
        self.canvas.scale
    }

    pub(crate) fn selected(&self) -> Option<usize> {
        self.selected
    }

    pub(crate) fn typing_text(&self) -> Option<&str> {
        self.typing.as_ref().map(|t| t.text.as_str())
    }
}
