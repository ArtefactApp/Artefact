//! One card of the desk resized as a widget on a phone's home screen: two
//! fingers stretch or pinch it, and then it shows a frame whose edges and
//! corners one finger (or a mouse) drags. The card is laid out at the live
//! size and the other cards make room as it goes.

use rust_glass::animation::Spring2d;
use rust_glass::context::{Cursor, Pinch, PinchPhase};
use rust_glass::prelude::*;

use super::{GAP, cards};
use crate::mock::CardSize;

/// How much wider than a column a card is stretched before it takes two.
const WIDE_AT: f32 = 1.25;
/// How far from a framed card's edge a finger still takes hold of it.
const REACH: f32 = 22.0;
/// Fingers nearer than this along an axis do not stretch the card along it.
const MIN_SPREAD: f32 = 44.0;
/// How far the fingers move apart or together before the card follows.
const SLOP: f32 = 8.0;

const LEFT: u8 = 1;
const RIGHT: u8 = 2;
const TOP: u8 = 4;
const BOTTOM: u8 = 8;

/// What holds the card.
#[derive(Clone, Copy)]
enum Hold {
    /// Two fingers, by id, this far apart when the card began to follow.
    Fingers { ids: [u64; 2], spread: Vec2, moved: bool },
    /// Its frame, by these edges, from this point.
    Edges { edges: u8, from: Vec2 },
}

/// The card under the fingers.
struct Live {
    key: String,
    start: Vec2,
    size: Vec2,
    /// Its right side stays put and the left one moves, not the other way
    /// round.
    right: bool,
    desk_w: f32,
    hold: Hold,
}

#[derive(Default)]
pub struct State {
    live: Option<Live>,
    /// The card that shows its frame.
    framed: Option<String>,
    /// Where it rests.
    framed_at: Option<Rect>,
    /// The card gliding from where the fingers left it into its place.
    settling: Option<String>,
    /// The press on the screen resized a card: it is no tap and no swipe.
    spent: bool,
    /// Where the desk was scrolled to when the frame came up.
    scrolled: Option<f32>,
}

impl State {
    /// The press on the screen belongs to a card being resized.
    pub fn busy(&self) -> bool {
        self.live.is_some() || self.spent
    }

    /// Where the card that shows its frame is.
    pub fn framed_rect(&self) -> Option<Rect> {
        self.framed_at.filter(|_| self.framed.is_some())
    }

    /// Takes the frame away.
    pub fn unframe(&mut self) {
        self.framed = None;
    }

    /// The card drawn over the others.
    pub fn on_top(&self) -> Option<&str> {
        let live = self.live.as_ref().map(|l| &l.key);
        live.or(self.settling.as_ref()).or(self.framed.as_ref()).map(String::as_str)
    }

    /// How card `key` is laid out now: across two columns or not, its width
    /// and its least height.
    pub fn layout(&self, key: &str, saved: Option<&CardSize>, col_w: f32) -> (bool, f32, f32) {
        if let Some(l) = self.live.as_ref().filter(|l| l.key == key) {
            return (l.size.x > col_w * WIDE_AT, l.size.x, l.size.y);
        }
        let s = saved.copied().unwrap_or_default();
        (s.wide, if s.wide { col_w * 2.0 + GAP } else { col_w }, s.height)
    }

    /// Follows the fingers, before the desk is laid out. Returns the card
    /// that was let go of in this frame, and the size it was left at.
    pub fn follow(
        &mut self,
        ctx: &mut Context,
        pinch: Option<Pinch>,
        col_w: f32,
        max_h: f32,
    ) -> Option<(String, CardSize)> {
        let (down, pointer) = (ctx.input.down, ctx.input.pointer);
        if !down && !ctx.input.released && ctx.input.fingers.is_empty() {
            self.spent = false;
        }
        let l = self.live.as_mut()?;
        let was_wide = l.size.x > col_w * WIDE_AT;
        let held = match &mut l.hold {
            Hold::Fingers { ids, spread, moved } => {
                let at = |id: u64| ctx.input.finger(id).map(|f| f.pos);
                if let (Some(a), Some(b)) = (at(ids[0]), at(ids[1])) {
                    let now = (a - b).abs();
                    let by = (now - *spread).abs();
                    if !*moved && by.x.max(by.y) > SLOP {
                        (*moved, *spread) = (true, now);
                        self.framed = Some(l.key.clone());
                        (self.scrolled, self.framed_at) = (None, None);
                        ctx.haptic(Feel::Press);
                    }
                    if *moved {
                        l.size = stretched(l.start, *spread, now);
                    }
                }
                pinch.is_some_and(|p| p.touch && p.phase != PinchPhase::Ended)
            }
            Hold::Edges { edges, from } => {
                if let Some(p) = pointer {
                    l.size = dragged(l.start, *edges, p - *from);
                }
                down
            }
        };
        l.size.x = l.size.x.clamp(col_w * 0.85, col_w * 2.0 + GAP);
        l.size.y = l.size.y.clamp(0.0, max_h.max(l.start.y));
        let wide = l.size.x > col_w * WIDE_AT;
        if wide != was_wide {
            ctx.haptic(Feel::Tick);
        }
        ctx.request_repaint();
        if held {
            return None;
        }
        let l = self.live.take()?;
        self.settling = Some(l.key.clone());
        // Two fingers that only rested on a card changed nothing.
        if matches!(l.hold, Hold::Fingers { moved: false, .. }) {
            return None;
        }
        ctx.haptic(Feel::Confirm);
        Some((l.key, CardSize { wide, height: l.size.y }))
    }

    /// Two fingers pinch the desk: the first one's card, shown at `rect`, is
    /// theirs.
    pub fn take(&mut self, ui: &mut Ui, desk: Rect, key: &str, rect: Rect) {
        let mut down = ui.ctx.input.fingers.iter().filter(|f| f.is_down());
        if let (Some(a), Some(b)) = (down.next(), down.next()) {
            let hold = Hold::Fingers { ids: [a.id, b.id], spread: (a.pos - b.pos).abs(), moved: false };
            self.begin(ui, desk, key, rect, hold);
        }
    }

    fn begin(&mut self, ui: &mut Ui, desk: Rect, key: &str, rect: Rect, hold: Hold) {
        let right = match hold {
            // The edge under the finger is the one that moves.
            Hold::Edges { edges, .. } if edges & (LEFT | RIGHT) != 0 => edges & LEFT != 0,
            // Two fingers grow a card in the right half to the left.
            _ => rect.center().x > desk.center().x,
        };
        let anchor = vec2(if right { rect.max.x } else { rect.min.x }, rect.min.y);
        let id = ui.make_id(("desk card", key)).with("anchor");
        ui.ctx.set(id, Spring2d::new(anchor - desk.min));
        let (key, size) = (key.to_string(), rect.size());
        self.live = Some(Live { key, start: size, size, right, desk_w: desk.width(), hold });
        self.settling = None;
        self.spent = true;
        ui.ctx.request_repaint();
    }

    /// Where card `key` shows, given its place `slot` (both from the desk's
    /// corner): under the fingers it grows from its own place, let go it
    /// glides into it. `None` for a card that is not being resized.
    pub fn place(&mut self, ui: &mut Ui, key: &str, slot: Rect, tuning: Tuning) -> Option<Rect> {
        let id = ui.make_id(("desk card", key));
        if let Some(l) = self.live.as_ref().filter(|l| l.key == key) {
            let to = vec2(if l.right { slot.max.x } else { slot.min.x }, slot.min.y);
            let at = ui.ctx.animate_vec2(id.with("anchor"), to, tuning).value();
            let x = inside(if l.right { at.x - l.size.x } else { at.x }, l.size.x, l.desk_w);
            let r = Rect::from_min_size(vec2(x, at.y), vec2(l.size.x, slot.height()));
            // Let go, it starts from here.
            ui.ctx.set(id.with("pos"), Spring2d::new(r.min));
            ui.ctx.set(id.with("size"), Spring2d::new(r.size()));
            return Some(r);
        }
        if self.settling.as_deref() != Some(key) {
            return None;
        }
        let at = ui.ctx.animate_vec2(id.with("pos"), slot.min, tuning).value();
        let size = ui.ctx.animate_vec2(id.with("size"), slot.size(), tuning).value();
        if (at - slot.min).length() < 0.1 && (size - slot.size()).length() < 0.1 {
            self.settling = None;
        }
        Some(Rect::from_min_size(at, size))
    }

    /// While a card grows or shrinks under the fingers, the cards below it in
    /// their columns move with its edge, not after it on a spring. Call it for
    /// every other card (its `id`, its place from the desk's corner) before
    /// its spring steps.
    pub fn push(&self, ctx: &mut Context, id: Id, to: Vec2) {
        let was: Vec2 = ctx.get(id.with("to"));
        ctx.set(id.with("to"), to);
        let by = moved_along(was, to);
        if self.live.is_some() && by != 0.0 {
            let mut at: Spring2d = ctx.get(id.with("pos"));
            at.y.value += by;
            ctx.set(id.with("pos"), at);
        }
    }

    /// The frame of card `key`, shown at `rect`, and its edges under a finger
    /// or the mouse. Drawn after the card.
    pub fn frame(&mut self, ui: &mut Ui, desk: Rect, key: &str, rect: Rect) {
        let id = ui.make_id(("desk card", key)).with("frame");
        let framed = self.framed.as_deref() == Some(key);
        let shown = ui.ctx.animate_bool(id, framed, Tuning::SNAP).clamp(0.0, 1.0);
        if shown > 0.01 {
            let ink = ui.ctx.theme.accent.fade(shown);
            let (c, long, thick) = (rect.center(), 28.0, 6.0);
            let mut p = ui.painter();
            p.stroke(rect, cards::RADIUS, 2.0, ink);
            for (at, size) in [
                (vec2(rect.min.x, c.y), vec2(thick, long)),
                (vec2(rect.max.x, c.y), vec2(thick, long)),
                (vec2(c.x, rect.min.y), vec2(long, thick)),
                (vec2(c.x, rect.max.y), vec2(long, thick)),
            ] {
                p.fill(Rect::from_center_size(at, size), Corner::Capsule, ink);
            }
        }
        if !framed {
            return;
        }
        // At rest only: the sides do not move under a finger that holds them.
        if self.live.is_none() && self.settling.is_none() {
            self.framed_at = Some(rect);
        }
        if let Some(at) = self.framed_at {
            crate::host::keep_back_off(ui.ctx, at);
        }
        // A strip along each edge; where two meet, the corner is held. On a
        // small card they leave its middle half for the card's own taps.
        let reach = vec2(REACH.min(rect.width() * 0.25), REACH.min(rect.height() * 0.25));
        let (outer, inner) = (rect.expand(REACH), rect.shrink2(reach));
        let strips = [
            Rect { min: outer.min, max: vec2(inner.min.x, outer.max.y) },
            Rect { min: vec2(inner.max.x, outer.min.y), max: outer.max },
            Rect { min: outer.min, max: vec2(outer.max.x, inner.min.y) },
            Rect { min: vec2(outer.min.x, inner.max.y), max: outer.max },
        ];
        let mut grabbed = false;
        for (i, strip) in strips.into_iter().enumerate() {
            let r = ui.interact(id.with(i), strip, Sense::Drag);
            if r.hovered {
                ui.ctx.cursor = if i < 2 { Cursor::ResizeHorizontal } else { Cursor::Grab };
            }
            if r.pressed
                && let Some(from) = r.pointer
            {
                grabbed = true;
                let edges = edges_at(from, inner);
                self.begin(ui, desk, key, rect, Hold::Edges { edges, from });
            }
        }
        if self.live.is_some() {
            return;
        }
        // A press anywhere else takes the frame away, and so does a scroll.
        let input = &ui.ctx.input;
        let away = input.pressed && !grabbed && input.pointer.is_some_and(|p| !rect.contains(p));
        let moved = self.scrolled.is_some_and(|y| (y - desk.min.y).abs() > 2.0);
        if away || moved {
            self.framed = None;
        }
        // Letting go may scroll a desk that got shorter: not yet.
        self.scrolled = if self.settling.is_some() { None } else { Some(desk.min.y) };
    }

    /// A touchpad's pinch, or ctrl and the wheel, over card `key` brings up
    /// its frame, for the mouse to drag.
    pub fn show_frame(&mut self, key: &str) {
        if self.framed.as_deref() != Some(key) {
            self.framed = Some(key.to_string());
            (self.scrolled, self.framed_at) = (None, None);
        }
    }
}

/// How far down a card whose place went from `was` to `to` in one frame was
/// pushed by the card above it: nothing if it changed columns or went farther
/// than a finger does.
fn moved_along(was: Vec2, to: Vec2) -> f32 {
    let by = to.y - was.y;
    if to.x == was.x && by.abs() < 60.0 { by } else { 0.0 }
}

/// The left side `x` of a card `w` wide, kept on a desk `desk_w` wide: one
/// that cannot grow past the side it is dragged to grows the other way.
fn inside(x: f32, w: f32, desk_w: f32) -> f32 {
    x.min(desk_w - w).max(0.0)
}

/// The size of a card of size `start` once fingers that were `from` apart,
/// across and down, are `to` apart: side by side they change its width, one
/// above the other its height, diagonal both.
fn stretched(start: Vec2, from: Vec2, to: Vec2) -> Vec2 {
    let by = |from: f32, to: f32| if from > MIN_SPREAD { to / from } else { 1.0 };
    vec2(start.x * by(from.x, to.x), start.y * by(from.y, to.y))
}

/// The size of a card of size `start` with its `edges` dragged by `d`.
fn dragged(start: Vec2, edges: u8, d: Vec2) -> Vec2 {
    let on = |edge: u8| if edges & edge != 0 { 1.0 } else { 0.0 };
    vec2(start.x + d.x * (on(RIGHT) - on(LEFT)), start.y + d.y * (on(BOTTOM) - on(TOP)))
}

/// The edges held by a finger at `p`, beside the middle of the card `inner`.
fn edges_at(p: Vec2, inner: Rect) -> u8 {
    let mut edges = 0;
    for (on, edge) in [
        (p.x <= inner.min.x, LEFT),
        (p.x >= inner.max.x, RIGHT),
        (p.y <= inner.min.y, TOP),
        (p.y >= inner.max.y, BOTTOM),
    ] {
        if on {
            edges |= edge;
        }
    }
    edges
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock::Category;
    use crate::shell::Route;
    use crate::soft::Soft;
    use rust_glass::input::{Event, TouchPhase};

    /// On the first card of the desk, in the left column.
    const CARD: Vec2 = vec2(70.0, 300.0);

    fn desk() -> Soft {
        let mut s = Soft::open(Route::Home);
        s.app.data.onboarded = true;
        s.step(&[Event::Touch(true)]);
        s.wait(60);
        s
    }

    fn finger(id: u64, phase: TouchPhase, pos: Vec2) -> Event {
        Event::Finger { id, phase, pos }
    }

    fn first_down(s: &mut Soft, at: Vec2) {
        s.step(&[finger(1, TouchPhase::Started, at), Event::PointerMoved(at), Event::PointerDown]);
    }

    fn first_up(s: &mut Soft, at: Vec2) {
        s.step(&[finger(1, TouchPhase::Ended, at), Event::PointerUp, Event::PointerLeft]);
    }

    /// Two fingers go down at `a` and `b` and move to `a1` and `b1`.
    fn pinch(s: &mut Soft, a: Vec2, b: Vec2, a1: Vec2, b1: Vec2) {
        first_down(s, a);
        s.step(&[finger(2, TouchPhase::Started, b)]);
        for i in 1..=12 {
            let t = i as f32 / 12.0;
            let (p, q) = (a.lerp(a1, t), b.lerp(b1, t));
            s.step(&[
                finger(1, TouchPhase::Moved, p),
                Event::PointerMoved(p),
                finger(2, TouchPhase::Moved, q),
            ]);
        }
    }

    fn lift(s: &mut Soft, a: Vec2, b: Vec2) {
        s.step(&[finger(2, TouchPhase::Ended, b)]);
        first_up(s, a);
        s.wait(60);
    }

    /// Stretches the first card across the desk, and returns its key.
    fn widen(s: &mut Soft) -> String {
        let (a, b) = (CARD, CARD + vec2(60.0, 4.0));
        let b1 = b + vec2(90.0, 0.0);
        pinch(s, a, b, a, b1);
        lift(s, a, b1);
        s.app.screens.home.resize.framed.clone().expect("a stretched card shows its frame")
    }

    #[test]
    fn two_fingers_stretch_one_card_and_nothing_opens() {
        let mut s = desk();
        let key = widen(&mut s);
        assert_eq!(s.app.data.card_sizes.len(), 1, "only that card");
        assert!(s.app.data.card_sizes[&key].wide);
        assert_eq!(s.route(), Route::Home, "a stretch is no tap");
        assert_eq!(s.app.screens.home.filter, Category::All, "and no swipe");
        assert!(!s.app.screens.home.resize.busy());
        // Pinched back to a column, it has no size of its own.
        let (a, b) = (CARD, CARD + vec2(200.0, 4.0));
        let b1 = b - vec2(130.0, 0.0);
        pinch(&mut s, a, b, a, b1);
        lift(&mut s, a, b1);
        assert!(s.app.data.card_sizes.get(&key).is_none_or(|c| !c.wide));
    }

    #[test]
    fn the_edge_under_the_finger_moves_and_the_other_side_stays() {
        let mut s = desk();
        widen(&mut s);
        let r = s.app.screens.home.framed_rect().expect("framed");
        for (x, right) in [(r.min.x, true), (r.max.x, false)] {
            let side = vec2(x, r.center().y);
            first_down(&mut s, side);
            assert_eq!(s.app.screens.home.resize.live.as_ref().map(|l| l.right), Some(right));
            first_up(&mut s, side);
            s.wait(60);
        }
        assert_eq!(inside(40.0, 100.0, 380.0), 40.0);
        assert_eq!(inside(-30.0, 100.0, 380.0), 0.0, "off the left: it grows to the right");
        assert_eq!(inside(200.0, 300.0, 380.0), 80.0, "off the right: it grows to the left");
    }

    #[test]
    fn one_finger_drags_the_frame_and_the_desk_keeps_still() {
        let mut s = desk();
        let key = widen(&mut s);
        let r = s.app.screens.home.framed_rect().expect("framed");
        // The foot goes down: taller, and the desk does not scroll.
        let (foot, d) = (vec2(r.center().x, r.max.y), vec2(0.0, 120.0));
        first_down(&mut s, foot);
        s.drag(foot, foot + d, 10);
        first_up(&mut s, foot + d);
        s.wait(60);
        let size = s.app.data.card_sizes[&key];
        assert!(size.wide && (size.height - r.height() - 120.0).abs() <= 4.0, "{size:?} from {r:?}");
        let r2 = s.app.screens.home.framed_rect().expect("still framed");
        assert!((r2.min - r.min).length() < 1.0, "{r:?} {r2:?}");
        // The side comes back in: one column, and no change of shelf.
        let (side, d) = (vec2(r2.max.x, r2.center().y), vec2(-200.0, 0.0));
        first_down(&mut s, side);
        s.drag(side, side + d, 10);
        first_up(&mut s, side + d);
        s.wait(60);
        assert!(!s.app.data.card_sizes[&key].wide);
        assert_eq!(s.app.screens.home.filter, Category::All);
    }

    #[test]
    fn the_others_make_room_while_the_fingers_are_down() {
        let mut s = desk();
        let (a, b) = (CARD, CARD + vec2(60.0, 4.0));
        pinch(&mut s, a, b, a, b + vec2(90.0, 0.0));
        let live = s.app.screens.home.resize.live.as_ref().expect("live");
        assert!(live.size.x > live.start.x * WIDE_AT);
        assert!(s.app.data.card_sizes.is_empty(), "kept only once let go");
    }

    #[test]
    fn cards_below_move_with_the_edge_and_others_glide() {
        let was = vec2(0.0, 300.0);
        assert_eq!(moved_along(was, vec2(0.0, 312.0)), 12.0);
        assert_eq!(moved_along(was, vec2(196.0, 312.0)), 0.0, "to another column");
        assert_eq!(moved_along(was, vec2(0.0, 500.0)), 0.0, "to another place");
    }

    #[test]
    fn the_frame_goes_with_a_tap_beside_it_or_a_scroll() {
        let mut s = desk();
        widen(&mut s);
        // On the title.
        let at = vec2(200.0, 120.0);
        first_down(&mut s, at);
        first_up(&mut s, at);
        s.wait(2);
        assert!(s.app.screens.home.resize.framed.is_none());
        widen(&mut s);
        let from = vec2(200.0, 320.0);
        first_down(&mut s, from);
        for i in 1..=10 {
            let p = from - vec2(0.0, 12.0 * i as f32);
            s.step(&[finger(1, TouchPhase::Moved, p), Event::PointerMoved(p)]);
        }
        assert!(s.app.screens.home.resize.framed.is_none());
    }

    #[test]
    fn a_long_press_shows_no_frame_and_a_carried_card_is_not_resized() {
        let mut s = desk();
        first_down(&mut s, CARD);
        s.wait(50);
        assert!(s.app.screens.home.resize.framed.is_none());
        // Lifted, then a second finger.
        let to = CARD + vec2(30.0, 30.0);
        for i in 1..=6 {
            let p = CARD.lerp(to, i as f32 / 6.0);
            s.step(&[finger(1, TouchPhase::Moved, p), Event::PointerMoved(p)]);
        }
        assert!(s.app.screens.home.drag.is_some(), "carried");
        let b = to + vec2(60.0, 0.0);
        s.step(&[finger(2, TouchPhase::Started, b)]);
        s.step(&[finger(2, TouchPhase::Moved, b + vec2(80.0, 0.0))]);
        s.wait(3);
        assert!(s.app.screens.home.resize.live.is_none());
        assert!(s.app.screens.home.drag.is_some(), "still carried");
    }

    #[test]
    fn fingers_side_by_side_change_the_width_only() {
        let start = vec2(180.0, 150.0);
        assert_eq!(stretched(start, vec2(100.0, 10.0), vec2(200.0, 40.0)), vec2(360.0, 150.0));
        assert_eq!(stretched(start, vec2(10.0, 100.0), vec2(60.0, 200.0)), vec2(180.0, 300.0));
        assert_eq!(stretched(start, vec2(100.0, 100.0), vec2(200.0, 50.0)), vec2(360.0, 75.0));
    }

    #[test]
    fn an_edge_or_a_corner_follows_the_finger() {
        let inner = Rect::from_min_size(vec2(100.0, 100.0), vec2(100.0, 100.0));
        assert_eq!(edges_at(vec2(90.0, 150.0), inner), LEFT);
        assert_eq!(edges_at(vec2(210.0, 210.0), inner), RIGHT | BOTTOM);
        let start = vec2(180.0, 150.0);
        assert_eq!(dragged(start, LEFT, vec2(-20.0, 9.0)), vec2(200.0, 150.0));
        assert_eq!(dragged(start, RIGHT | BOTTOM, vec2(20.0, 30.0)), vec2(200.0, 180.0));
        assert_eq!(dragged(start, TOP, vec2(5.0, -10.0)), vec2(180.0, 160.0));
    }
}
