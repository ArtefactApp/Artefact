//! The grid of pages: where each card sits, how a card looks, taps, long
//! presses and the drag that moves a page.
//!
//! Cards are laid out on a uniform grid, so a slot's place is arithmetic and
//! only the rows on screen (and the card being carried) are touched, however
//! long the document. A card sits on a spring for its place; while a page is
//! carried the others slide to make room, and the order is committed once,
//! when the page is let go.

use std::collections::{BTreeSet, HashMap};
use std::ops::Range;

use rust_glass::animation::Spring2d;
use rust_glass::motion::{glass, spring};
use rust_glass::prelude::*;
use rust_glass::widgets::press::{LONG_PRESS, TOUCH_SLOP, flat_press};

use super::icons::{self, Glyph};
use super::menu::{self, GridAction, GridMenu};
use super::thumbs::Thumbs;
use crate::kit::fonts::Face;

/// A page of the grid: who it is for the springs (a number that follows the
/// page through reordering) and how big it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageView {
    pub id: u64,
    pub width: f32,
    pub height: f32,
    pub rotation: u16,
}

/// Where the cards go.
#[derive(Clone, Copy, Debug)]
pub struct Geometry {
    pub width: f32,
    pub cols: usize,
    /// The left edge of the first column.
    pub left: f32,
    pub gap: f32,
    pub row_gap: f32,
    pub card: Vec2,
    /// Room under a card for its number.
    pub label: f32,
    pub top: f32,
    pub bottom: f32,
}

/// A card is this much taller than it is wide: Kotlin's 136 by 162.
const CARD_RATIO: f32 = 162.0 / 136.0;
/// How far the page sits in from the card's sides and its top and bottom, as
/// fractions of the card (Kotlin's 100 by 116 in 136 by 162).
const PAGE_INSET: Vec2 = Vec2 { x: 0.132, y: 0.142 };

impl Geometry {
    /// Two columns upright and four sideways on a phone; more where the
    /// room is, with the cards no wider than they are.
    pub fn new(width: f32, landscape: bool) -> Self {
        let side = if landscape { 48.0 } else { 20.0 };
        let gap = if landscape { 22.0 } else { 16.0 };
        let least = if landscape { 4 } else { 2 };
        let fit = ((width - 2.0 * side + gap) / (150.0 + gap)).floor().max(1.0) as usize;
        let cols = fit.clamp(least, 8);
        let card_w = ((width - 2.0 * side - gap * (cols as f32 - 1.0)) / cols as f32).clamp(60.0, 188.0);
        let used = card_w * cols as f32 + gap * (cols as f32 - 1.0);
        Self {
            width,
            cols,
            left: ((width - used) * 0.5).max(0.0),
            gap,
            row_gap: 10.0,
            card: vec2(card_w, card_w * CARD_RATIO),
            label: 30.0,
            top: 8.0,
            bottom: 12.0,
        }
    }

    /// A row: the card, its number, and the space before the next row.
    pub fn row_height(&self) -> f32 {
        self.card.y + self.label + self.row_gap
    }

    pub fn total_height(&self, pages: usize) -> f32 {
        let rows = pages.div_ceil(self.cols);
        self.top + rows as f32 * self.row_height() - self.row_gap + self.bottom
    }

    /// The card of slot `s`, from the top left of the content.
    pub fn card_at(&self, s: usize) -> Rect {
        let (row, col) = (s / self.cols, s % self.cols);
        let x = self.left + col as f32 * (self.card.x + self.gap);
        let y = self.top + row as f32 * self.row_height();
        Rect::from_min_size(vec2(x, y), self.card)
    }

    /// The slots whose rows touch `y0..y1` of the content.
    pub fn slots_between(&self, y0: f32, y1: f32, pages: usize) -> Range<usize> {
        let first = ((y0 - self.top) / self.row_height()).floor().max(0.0) as usize;
        let last = ((y1 - self.top) / self.row_height()).floor().max(0.0) as usize + 1;
        (first * self.cols).min(pages)..(last * self.cols).min(pages)
    }

    /// The slot whose middle part `at` (from the top left of the content) is
    /// in, if any: the middle only, so a card the pointer grazes does not
    /// take it.
    pub fn slot_under(&self, at: Vec2, pages: usize) -> Option<usize> {
        let row = ((at.y - self.top) / self.row_height()).floor();
        let col = ((at.x - self.left) / (self.card.x + self.gap)).floor();
        if row < 0.0 || col < 0.0 || col as usize >= self.cols {
            return None;
        }
        let s = row as usize * self.cols + col as usize;
        if s >= pages {
            return None;
        }
        let card = self.card_at(s);
        let middle = card.shrink2(vec2(card.width() * 0.16, card.height() * 0.16));
        middle.contains(at).then_some(s)
    }

    /// The offset that puts the row of `slot` near the top of a view.
    pub fn offset_of(&self, slot: usize) -> f32 {
        (self.top + (slot / self.cols) as f32 * self.row_height() - self.row_height() * 0.5).max(0.0)
    }
}

/// What the grid tells the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ev {
    /// A tap on a page.
    Tap(usize),
    /// A choice of the page menu.
    Menu(usize, GridAction),
    /// A page was let go at a new place: from, to.
    Moved(usize, usize),
}

/// A press on a card that may become a long press and a drag.
#[derive(Clone, Copy, Debug)]
struct Press {
    id: u64,
    origin: Vec2,
    since: f64,
    long: bool,
    /// Taken by the grip: no long press needed.
    grip: bool,
}

/// A page being carried.
struct Drag {
    id: u64,
    /// The page's index when it was picked up.
    from: usize,
    /// How far from the card's top left corner it was taken.
    grab: Vec2,
    /// The pages by slot, as the grid shows them now.
    order: Vec<usize>,
}

impl Drag {
    fn slot_of(&self, page: usize) -> usize {
        self.order.iter().position(|p| *p == page).unwrap_or(page)
    }
}

/// What the grid needs to know each frame.
pub struct View<'a> {
    pub geo: &'a Geometry,
    pub pages: &'a [PageView],
    pub ticks: &'a BTreeSet<usize>,
    pub organizing: bool,
    /// The page being read, highlighted when viewing.
    pub current: usize,
    pub thumbs: &'a Thumbs,
    /// Cards can be picked up and moved.
    pub can_drag: bool,
    /// Pages can be turned, inserted and deleted.
    pub editable: bool,
    /// An edit is running: the cards wait.
    pub busy: bool,
    /// The scroll area's visible rectangle, in screen points.
    pub viewport: Rect,
}

/// The grid's own state.
#[derive(Default)]
pub struct Grid {
    slots: HashMap<u64, Spring2d>,
    press: Option<Press>,
    drag: Option<Drag>,
    /// How fast the grid scrolls under a carried page, points per second.
    speed: f32,
    /// A scroll the screen applies before the area is next shown.
    pub nudge: f32,
    /// The cards drawn this frame, by page: for tests.
    #[cfg(test)]
    pub seen: Vec<(usize, Rect)>,
}

impl Grid {
    /// Forgets the springs of pages that are gone.
    pub fn prune(&mut self, pages: &[PageView]) {
        if self.slots.len() > pages.len() {
            self.slots.retain(|id, _| pages.iter().any(|p| p.id == *id));
        }
    }

    /// Forgets everything about a carry and a press (a new document, a mode).
    pub fn reset(&mut self) {
        self.press = None;
        self.drag = None;
        self.speed = 0.0;
        self.nudge = 0.0;
        self.slots.clear();
    }

    /// Draws the cards into the content `ui` of the scroll area and reports
    /// what happened into `out`.
    pub fn show(&mut self, ui: &mut Ui, v: &View, out: &mut Vec<Ev>) {
        let geo = v.geo;
        let n = v.pages.len();
        if n == 0 {
            return;
        }
        let content = ui.allocate(vec2(geo.width, geo.total_height(n)));
        let origin = content.min;
        let now = ui.ctx.time;
        let dt = ui.ctx.dt;
        let pointer = ui.ctx.input.pointer;
        let down = ui.ctx.input.down;
        let tune = ui.ctx.tuning(spring(0.82, 420.0));

        // Which slots are on screen: the visible rows and one around them.
        let clip = ui.clip;
        let rows = geo.slots_between(clip.min.y - origin.y - geo.row_height(), clip.max.y - origin.y + geo.row_height(), n);

        let mut start: Option<(usize, Vec2)> = None;
        let mut moving = false;
        let carried = self.drag.as_ref().map(|d| d.id);
        let mut carry_view: Option<(usize, Rect)> = None;

        for s in rows {
            let page = self.drag.as_ref().map_or(s, |d| d.order[s]);
            let pv = v.pages[page];
            let target = geo.card_at(s).min;
            let sp = self.slots.entry(pv.id).or_insert_with(|| Spring2d::new(target));
            if sp.step(target, tune, dt) {
                moving = true;
            }
            let rest = Rect::from_min_size(origin + sp.value(), geo.card);
            if Some(pv.id) == carried {
                carry_view = Some((page, rest));
                continue;
            }
            self.card(ui, v, page, pv, rest, now, pointer, down, out, &mut start);
        }
        // The page being carried may be out of the rows drawn.
        if let (Some(d), None) = (&self.drag, carry_view) {
            let pv = v.pages[d.from.min(n - 1)];
            let slot = d.slot_of(d.from);
            let rest = Rect::from_min_size(origin + geo.card_at(slot).min, geo.card);
            carry_view = Some((d.from, rest));
            let _ = pv;
        }

        if let Some((page, grab)) = start {
            self.drag = Some(Drag {
                id: v.pages[page].id,
                from: page,
                grab,
                order: (0..n).collect(),
            });
            ui.ctx.haptic(Feel::Press);
            moving = true;
        }

        if let Some((page, rest)) = carry_view {
            self.carry(ui, v, page, rest, origin, now, pointer, down, out);
            moving = true;
        } else if !down {
            self.press = None;
        }
        if !down {
            self.press = None;
        }
        if moving {
            ui.ctx.request_repaint();
        }
    }

    /// One card at rest in its slot, with its taps.
    #[allow(clippy::too_many_arguments)]
    fn card(
        &mut self,
        ui: &mut Ui,
        v: &View,
        page: usize,
        pv: PageView,
        rest: Rect,
        now: f64,
        pointer: Option<Vec2>,
        down: bool,
        out: &mut Vec<Ev>,
        start: &mut Option<(usize, Vec2)>,
    ) {
        let cid = ui.make_id(("page card", pv.id));
        let on_screen = rest.expand(48.0).intersects(&ui.clip);
        let hit = ui.interact(cid, rest, Sense::Click);
        // A finger held still picks the card up: it no longer scrolls the
        // grid and the release is not a tap.
        let claimed = v.can_drag && !v.busy && ui.ctx.claim_after_long_press(&hit);
        // The grip of an organizing card picks it up at once.
        let mut grip_taken = false;
        if v.organizing && v.can_drag && on_screen {
            let grip = grip_rect(rest);
            let g = ui.interact(cid.with("grip"), grip, Sense::Click);
            if g.pressed && !v.busy && ui.ctx.claim_touch(g.id) {
                grip_taken = true;
            }
            if let Some(n) = ui.access(g.id, rust_glass::accessibility::Role::Button, grip) {
                n.label("Move page");
            }
        }
        track(&mut self.press, &hit, pv.id, now, pointer, claimed, grip_taken);
        let held_long = self.press.is_some_and(|p| p.id == pv.id && p.long);
        let sink = if v.busy { 1.0 } else { flat_press(ui.ctx, &hit) };
        let shown = rest.scale_from_center(sink, sink);
        let ticked = v.ticks.contains(&page);
        #[cfg(test)]
        if on_screen {
            self.seen.push((page, shown));
        }
        if on_screen {
            let look = Look {
                selected: ticked,
                current: !v.organizing && page == v.current,
                number: page + 1,
                shown_ticks: v.organizing,
                grip: v.organizing && v.can_drag,
                lifted: 0.0,
            };
            draw_card(ui, v, pv, shown, cid, &look);
        }
        // The long press menu: page tools.
        if on_screen && self.drag.as_ref().is_none_or(|d| d.id != pv.id) {
            let spec = GridMenu {
                organizing: v.organizing,
                ticked,
                editable: v.editable && !v.busy,
                can_delete: v.pages.len() > 1,
            };
            if let Some(a) = menu::grid(ui.ctx, &hit, spec) {
                out.push(Ev::Menu(page, a));
            }
        }
        if let Some(n) = ui.access(hit.id, rust_glass::accessibility::Role::Button, rest) {
            n.label(format!("Page {}", page + 1));
            if ticked {
                n.selected(true);
            }
        }
        if hit.clicked && !held_long && !v.busy {
            out.push(Ev::Tap(page));
        }
        // Held still and then moved: lift it.
        if let (Some(pr), Some(pt)) = (self.press, pointer)
            && pr.id == pv.id
            && pr.long
            && down
            && self.drag.is_none()
            && v.can_drag
            && (pt - pr.origin).length() > if pr.grip { 3.0 } else { TOUCH_SLOP }
        {
            *start = Some((page, pr.origin - shown.min));
        }
    }

    /// The carried card, above the rest, and the moves it makes.
    #[allow(clippy::too_many_arguments)]
    fn carry(
        &mut self,
        ui: &mut Ui,
        v: &View,
        page: usize,
        rest: Rect,
        origin: Vec2,
        now: f64,
        pointer: Option<Vec2>,
        down: bool,
        out: &mut Vec<Ev>,
    ) {
        let geo = v.geo;
        let n = v.pages.len();
        let Some(d) = &mut self.drag else { return };
        let pv = v.pages[page];
        let cid = ui.make_id(("page card", pv.id));
        ui.ctx.set_popup(cid.with("ctx"), false);
        let at = pointer.map_or(rest.min, |p| p - d.grab);
        // Where it lands: the card rises on a spring as it is lifted.
        let lift = ui.ctx.animate(cid.with("lift"), 1.0, glass::pop(&ui.ctx.motion()));
        let lifted = Rect::from_min_size(at, geo.card);
        let scale = 1.0 + 0.06 * lift.min(1.2);
        let shown = lifted.scale_from_center(scale, scale);
        // The slot it would land in: a faint card marks the place.
        let slot = d.slot_of(page);
        let place = Rect::from_min_size(origin + geo.card_at(slot).min, geo.card);
        let accent = ui.ctx.theme.accent;
        {
            let mut p = ui.painter();
            p.fill(place, Corner::Radius(corner(geo.card)), accent.fade(0.10));
            p.stroke(place, Corner::Radius(corner(geo.card)), 2.0, accent.fade(0.55));
        }
        ui.painter().shadow(shown.translate(vec2(0.0, 10.0)), Corner::Radius(corner(geo.card)), 26.0, Color::black(0.24 * lift.min(1.0)));
        let hit = ui.interact(cid, lifted, Sense::Click);
        // The menu the long press opened folds away under the lifted card.
        // It keeps being drawn, or its fold would wait for the drop.
        let spec = GridMenu {
            organizing: v.organizing,
            ticked: v.ticks.contains(&page),
            editable: v.editable,
            can_delete: n > 1,
        };
        let _ = menu::grid(ui.ctx, &hit, spec);
        let look = Look {
            selected: v.ticks.contains(&page),
            current: false,
            number: page + 1,
            shown_ticks: v.organizing,
            grip: false,
            lifted: lift.min(1.0),
        };
        draw_card(ui, v, pv, shown, cid, &look);
        let _ = now;
        // It lands from where it was let go: its place follows the finger.
        if let Some(sp) = self.slots.get_mut(&pv.id) {
            sp.set(lifted.min - origin);
        }

        // The pointer over the middle of another slot: the carried page
        // takes that place and the others move over.
        if let Some(pt) = pointer {
            let local = pt - origin;
            if let Some(target) = geo.slot_under(local, n)
                && target != slot
            {
                let p = d.order.remove(slot);
                d.order.insert(target, p);
                ui.ctx.haptic(Feel::Tick);
            }
            // Near the top or bottom of the view the grid scrolls, faster
            // the nearer the finger is.
            let zone = (v.viewport.height() * 0.22).clamp(56.0, 120.0);
            let up = ((v.viewport.min.y + zone - pt.y) / zone).clamp(0.0, 1.0);
            let dn = ((pt.y - (v.viewport.max.y - zone)) / zone).clamp(0.0, 1.0);
            let wanted = (dn * dn - up * up) * 1100.0;
            self.speed += (wanted - self.speed) * (1.0 - (-ui.ctx.dt * 14.0).exp());
            if self.speed.abs() > 1.0 {
                self.nudge = self.speed * ui.ctx.dt;
            }
        }
        if !down {
            let to = d.slot_of(page);
            let from = d.from;
            self.drag = None;
            self.speed = 0.0;
            self.press = None;
            // The next time it is lifted it rises again.
            ui.ctx.set(cid.with("lift"), Spring::new(0.0));
            ui.ctx.haptic(Feel::Confirm);
            if to != from {
                out.push(Ev::Moved(from, to));
            }
        }
    }
}

/// How a card is drawn.
struct Look {
    selected: bool,
    current: bool,
    number: usize,
    shown_ticks: bool,
    grip: bool,
    lifted: f32,
}

/// The radius of a card's corners.
fn corner(card: Vec2) -> f32 {
    (card.x * 0.13).clamp(12.0, 24.0)
}

/// Where the grip of a card is: its top right corner.
fn grip_rect(card: Rect) -> Rect {
    Rect::from_center_size(vec2(card.max.x - 8.0 - 14.0, card.min.y + 8.0 + 14.0), Vec2::splat(36.0))
}

/// Follows a press on a card: it is a long press once it was held still for
/// the long press time (or claimed), and a grip press at once.
fn track(press: &mut Option<Press>, hit: &Response, id: u64, now: f64, pointer: Option<Vec2>, claimed: bool, grip: bool) {
    if hit.pressed {
        *press = Some(Press {
            id,
            origin: pointer.unwrap_or(hit.rect.center()),
            since: now,
            long: false,
            grip: false,
        });
    }
    if let Some(p) = press
        && p.id == id
    {
        if grip {
            p.long = true;
            p.grip = true;
        }
        let still = pointer.is_none_or(|pt| (pt - p.origin).length() <= TOUCH_SLOP);
        if claimed || (hit.held && still && now - p.since >= LONG_PRESS) {
            p.long = true;
        }
    }
}

/// Draws one card: its wash, its page, the number below, the tick and the
/// grip.
fn draw_card(ui: &mut Ui, v: &View, pv: PageView, rect: Rect, cid: Id, look: &Look) {
    let dark = ui.ctx.theme.dark;
    let accent = ui.ctx.theme.accent;
    let radius = corner(rect.size());
    let sel = ui.ctx.animate_bool(cid.with("sel"), look.selected || look.current, Tuning::SNAP);
    let tick = ui.ctx.animate_bool(cid.with("tick"), look.selected, glass::pop(&ui.ctx.motion()));
    let paper_alpha = 1.0;
    // The wash: frosted paper on the sky, as Kotlin's washPanel.
    let (wash, rim) = if dark { (Color::white(0.10), Color::white(0.16)) } else { (Color::white(0.34), Color::white(0.62)) };
    {
        let mut p = ui.painter();
        // A card in the air is solid, so its shadow does not show through it.
        let solid = if dark { Color::gray(0.22) } else { Color::white(0.94) };
        p.fill(rect, Corner::Radius(radius), wash.lerp(solid, look.lifted));
        p.stroke(rect, Corner::Radius(radius), 1.0, rim);
        if sel > 0.002 {
            p.fill(rect, Corner::Radius(radius), accent.fade(0.13 * sel));
            p.stroke(rect, Corner::Radius(radius), 2.0, accent.fade(sel));
        }
    }
    // The page, fitted in the card's middle.
    let inset = vec2(rect.width() * PAGE_INSET.x, rect.height() * PAGE_INSET.y);
    let inner = Rect { min: rect.min + inset, max: rect.max - inset };
    let aspect = (pv.width / pv.height.max(1.0)).clamp(0.2, 5.0);
    let box_aspect = inner.width() / inner.height();
    let size = if aspect > box_aspect { vec2(inner.width(), inner.width() / aspect) } else { vec2(inner.height() * aspect, inner.height()) };
    // Where it is (the index in the document) tells the picture to use.
    let page_index = look.number - 1;
    let paper = Rect::from_center_size(inner.center(), size);
    let r = (paper.width() * 0.022).clamp(1.5, 4.0);
    let sheet = if dark { Color::rgb(0.96, 0.955, 0.945) } else { Color::rgb(0.995, 0.994, 0.99) };
    {
        let mut p = ui.painter();
        p.shadow(paper.translate(vec2(0.0, 2.0)), Corner::Radius(r), 7.0, Color::black(if dark { 0.34 } else { 0.13 }));
        p.fill(paper, Corner::Radius(r), sheet.fade(paper_alpha));
    }
    if let Some((image, k, _)) = v.thumbs.picture(ui.ctx, page_index as u32) {
        let whole = rust_glass::rect(0.0, 0.0, 1.0, 1.0);
        ui.painter().image(paper, Corner::Radius(r), image, whole, Color::WHITE.fade(k));
    }
    ui.painter().stroke(paper, Corner::Radius(r), 1.0, Color::black(if dark { 0.30 } else { 0.07 }));

    // The number, under the card.
    let ink = Surface::Content { dark }.secondary_color();
    let style = Face::Outfit(500).at(13.5);
    let layout = ui.layout_text(&look.number.to_string(), &style);
    let at = vec2(rect.center().x - layout.size.x * 0.5, rect.max.y + 8.0);
    ui.painter().text(at, &layout, ink.fade(1.0 - 0.4 * look.lifted));

    // The tick, at the card's top left.
    if look.shown_ticks {
        let c = rect.min + vec2(8.0 + 12.0, 8.0 + 12.0);
        let ring = Rect::from_center_size(c, Vec2::splat(22.0));
        let faint = Surface::Content { dark }.tertiary_color();
        let mut p = ui.painter();
        let on = tick.clamp(0.0, 1.2);
        p.fill(ring, Corner::Capsule, Color::white(if dark { 0.14 } else { 0.55 }).fade(1.0 - on.min(1.0)));
        p.stroke(ring, Corner::Capsule, 2.0, faint.fade(1.0 - on.min(1.0)));
        if on > 0.01 {
            p.fill(Rect::from_center_size(c, Vec2::splat(22.0 * on)), Corner::Capsule, accent);
            p.icon(c, 14.0 * on, Icon::Check, Color::WHITE);
        }
    }
    if look.grip {
        let g = grip_rect(rect);
        let ink = Surface::Content { dark }.tertiary_color();
        icons::draw_glyph(&mut ui.painter(), g.center(), 16.0, Glyph::Grip, ink);
    }
}
