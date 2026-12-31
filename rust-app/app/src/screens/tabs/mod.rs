//! The tab overview, after Safari's on iOS 26 and Chrome's: the open
//! documents and pictures as a grid of real page previews, each with its name
//! under it and a ✕ on it, a search field over them, and at the foot "+", the
//! Tabs / Incognito switch and Done (✓).
//!
//! The motion is the point of it:
//! - Opening, the page on screen shrinks from exactly the screen into its
//!   own card. It is the document screen itself, drawn once into a cached
//!   texture by the shell (`Shell::update` gets [`Role::Framed`]) and only
//!   moved, cropped and rounded on the GPU (`Context::cached_layer_framed`).
//!   The other cards are the same grid seen through one camera that starts
//!   zoomed onto that card, so they settle in around it; the document's bars
//!   fade as the tab bar comes ([`chrome`]); the sky dims a little.
//! - A card tapped is the reverse: its document is shown at once under the
//!   overview (`Nav::replace_quietly`) and grows from its card to the screen,
//!   the card's picture fading off it, at the place it was left.
//! - "+" grows the chosen file out of its picture on the picker's row.
//! - ✕ or a swipe to the left throws a card off; the others slide into the
//!   gap. A swipe follows the finger.
//! - The switch slides the whole grid across to the dark Incognito grid.
//!
//! Springs throughout, critically damped (no bounce), retargeted from where
//! they are when interrupted. Nothing is laid out again per frame but the
//! cards' places; pictures are textures made once.

pub mod capture;
pub mod grid;
pub mod picker;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use rust_glass::accessibility::Role as AccessRole;
use rust_glass::animation::Spring2d;
use rust_glass::geometry::smoothstep;
use rust_glass::input::Key;
use rust_glass::paint::Feather;
use rust_glass::prelude::*;

use crate::kit::doc_shell::{BUTTON, GROUP_H, Metrics};
use crate::mock::{Data, DocKind};
use crate::shell::{Nav, Route, Shell};
use crate::tabs::{Group, Target};
use grid::Grid;

// ------------------------------------------------------------------ the screens' side

static REQUEST: AtomicBool = AtomicBool::new(false);
/// 1.0 in f32 bits.
static CHROME: AtomicU32 = AtomicU32::new(0x3f80_0000);
static QUIET: AtomicBool = AtomicBool::new(false);

/// A document screen asks for the tab overview (its Tabs button or menu row).
pub fn request() {
    REQUEST.store(true, Ordering::Relaxed);
}

/// How much of a document screen's own bars show, 0 to 1: they fade out
/// while the page shrinks into its card, and back as it grows again.
pub fn chrome() -> f32 {
    f32::from_bits(CHROME.load(Ordering::Relaxed))
}

/// The tab overview is up: a document screen opened under it skips its own
/// opening motion (the overview grows it out of its card).
pub fn quiet() -> bool {
    QUIET.load(Ordering::Relaxed)
}

fn set_chrome(v: f32) {
    CHROME.store(v.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
}

/// How the shell draws a route this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Role {
    /// As always.
    Plain,
    /// As the page of the tab overview: framed into a card.
    Framed(PageFrame),
    /// Not at all: covered by the overview.
    Hidden,
}

/// Where the page is shown: `part` of the screen, scaled into `to`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageFrame {
    pub part: Rect,
    pub to: Rect,
    pub radius: f32,
    pub opacity: f32,
}

/// Draws a route as the overview's page: a cached texture moved and cropped
/// into its card, with no input (the overview has the screen).
pub fn framed(ctx: &mut Context, f: PageFrame, draw: impl FnOnce(&mut Context)) {
    let saved = ctx.input.clone();
    {
        let i = &mut ctx.input;
        i.pointer = None;
        i.delta = Vec2::ZERO;
        i.down = false;
        i.pressed = false;
        i.released = false;
        i.secondary_clicked = false;
        i.double_clicked = false;
        i.scroll = Vec2::ZERO;
        i.keys.clear();
        i.text.clear();
        i.fingers.clear();
        i.zoom = 1.0;
        i.rotate = 0.0;
    }
    ctx.cached_layer_framed("tabs page", f.part, f.to, f.radius, f.opacity, None, draw);
    ctx.input = saved;
}

// ------------------------------------------------------------------ motion

/// The page's spring: critically damped, about as long as Safari's zoom.
const ZOOM: Tuning = Tuning::new(0.44, 1.0);
/// The grid sliding to the other group.
const SLIDE: Tuning = Tuning::new(0.42, 1.0);
/// Cards moving to new places (a gap closing, search results).
const SETTLE: Tuning = Tuning::new(0.36, 1.0);
/// A card thrown off.
const THROW: Tuning = Tuning::new(0.3, 1.0);
/// How fast a motion leaves, as a share of its spring's own pace: it moves
/// from the very frame of the tap, with no wind-up, and still cannot overshoot.
const KICK: f32 = 0.6;

/// What the page grows out of, or shrinks into.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Focus {
    #[default]
    None,
    /// The card of this tab.
    Card(u32),
    /// A picture on the "+" picker.
    Rect(Rect),
}

#[derive(Clone, Copy)]
struct Card {
    /// Top left in the grid's content.
    pos: Spring2d,
    alpha: Spring,
    /// A swipe's offset, while it springs back.
    swipe: Spring,
}

/// A closed card on its way off.
#[derive(Clone, Copy)]
struct Ghost {
    target: Target,
    group: Group,
    /// Where it was, in the grid's content.
    rect: Rect,
    dx: Spring,
    /// It was the page under the overview, which leaves with it.
    live: bool,
}

/// Where the overview's controls were last frame, in points (captures and
/// tests tap them).
#[derive(Clone, Debug, Default)]
pub struct Spots {
    /// Each card of the group in front, and its ✕.
    pub cards: Vec<(u32, Rect, Rect)>,
    pub plus: Rect,
    pub done: Rect,
    pub switch: Rect,
    pub search: Rect,
}

/// The tab overview.
#[derive(Default)]
pub struct Overview {
    /// Where its controls were last frame.
    pub spots: Spots,
    /// It is wanted up (the spring heads to 1).
    shown: bool,
    /// It is drawn at all.
    active: bool,
    /// 0: the page fills the screen; 1: the page is its card in the grid.
    t: Spring,
    focus: Focus,
    /// The tab whose screen is under the overview, and that screen.
    live: Option<u32>,
    live_route: Option<Route>,
    /// A tab chosen here whose screen was not under the overview: its
    /// picture covers the page for the start of its growth.
    switched: Option<u32>,
    group: Group,
    /// 0 the ordinary grid, 1 Incognito's.
    g: Spring,
    query: String,
    cards: HashMap<u32, Card>,
    ghosts: Vec<Ghost>,
    /// The card under a finger: its id and how far it was dragged.
    drag: Option<(u32, f32, f32)>,
    /// Where the card under the finger was when it went down.
    drag_from: f32,
    picker: picker::Picker,
    /// The text of each tab's document, lowercase, for "found in text".
    text: HashMap<Target, String>,
    scroll_to: Option<u32>,
    /// Frames `scroll_to` has been asked for: it gives up after a few.
    scroll_tries: u32,
    /// Where the page goes this frame.
    page: Option<PageFrame>,
    /// The first frame: cards start in their places.
    fresh: bool,
    /// A card's corner radius at rest, on this screen.
    radius: f32,
    /// "Found in Text": where it is and how much it shows.
    head_y: Spring,
    head_a: Spring,
}

/// Starts `s` towards `to` with some speed, so it moves from this frame on.
fn kick(s: &mut Spring, to: f32, tuning: Tuning) {
    let w = std::f32::consts::TAU / tuning.response.max(0.01);
    s.velocity = (to - s.value) * w * KICK;
}

/// The page shown in `r`, `t` of the way to a card: the top of the screen
/// (below the status bar once a card), cropped to `r`'s shape.
fn frame_at(ctx: &Context, r: Rect, t: f32, opacity: f32, radius: f32) -> PageFrame {
    let screen = ctx.screen;
    let part_h = (r.height() * screen.width() / r.width().max(1.0)).min(screen.height());
    let top = (ctx.safe_area.min.y * t).min(screen.height() - part_h);
    let part = Rect::from_min_size(vec2(screen.min.x, screen.min.y + top), vec2(screen.width(), part_h));
    PageFrame { part, to: r, radius: radius * t, opacity }
}

fn lerp_rect(a: Rect, b: Rect, t: f32) -> Rect {
    Rect { min: a.min + (b.min - a.min) * t, max: a.max + (b.max - a.max) * t }
}

impl Overview {
    /// Where the picker's row for `target` shows its picture (captures).
    pub fn picker_row(&self, target: Target) -> Option<Rect> {
        self.picker.rows.iter().find(|r| r.0 == target).map(|r| r.1)
    }

    /// The overview is up or on its way.
    pub fn active(&self) -> bool {
        self.active
    }

    /// How the shell draws `route` this frame.
    pub fn role(&self, route: Route) -> Role {
        if !self.active {
            return Role::Plain;
        }
        if Some(route) == self.live_route {
            return self.page.map_or(Role::Hidden, Role::Framed);
        }
        if Target::of(route).is_some() { Role::Hidden } else { Role::Plain }
    }

    /// Opens the overview on the document on screen.
    pub fn open(&mut self, ctx: &mut Context, nav: &Nav, data: &mut Data) {
        if let Some(t) = Target::of(nav.current()) {
            data.tabs.track(t);
        }
        let cur = data.tabs.current();
        self.live = cur.map(|c| c.0.id);
        self.live_route = Target::of(nav.current()).map(|_| nav.current());
        self.group = cur.map_or(Group::Normal, |c| c.1);
        self.g = Spring::new(if self.group == Group::Incognito { 1.0 } else { 0.0 });
        self.focus = self.live.map_or(Focus::None, Focus::Card);
        self.t = Spring::new(0.0);
        kick(&mut self.t, 1.0, ctx.tuning(ZOOM));
        self.shown = true;
        self.active = true;
        self.query.clear();
        self.cards.clear();
        self.ghosts.clear();
        self.drag = None;
        self.switched = None;
        self.scroll_to = self.live;
        self.scroll_tries = 0;
        self.fresh = true;
        self.head_a = Spring::new(0.0);
        self.picker.open = false;
        ctx.haptic(Feel::Tap);
        ctx.request_repaint();
    }

    /// Grows tab `id` out of its card and leaves the overview on it.
    fn enter(&mut self, ctx: &mut Context, nav: &mut Nav, data: &mut Data, id: u32) {
        let Some((tab, _)) = data.tabs.get(id) else { return };
        data.tabs.select(id);
        if self.live != Some(id) || self.live_route.is_none() {
            let route = tab.target.route(data);
            nav.replace_quietly(route);
            self.live = Some(id);
            self.live_route = Some(route);
            self.switched = Some(id);
        }
        self.focus = Focus::Card(id);
        self.shown = false;
        self.picker.open = false;
        // From this very frame the page is at its card, not where the last one was.
        if let Some(r) = self.spots.cards.iter().find(|c| c.0 == id).map(|c| c.1) {
            self.page = Some(frame_at(ctx, r, self.t.value.clamp(0.0, 1.0), 1.0, self.radius));
        }
        ctx.set_focus(None);
        kick(&mut self.t, 0.0, ctx.tuning(ZOOM));
        ctx.haptic(Feel::Tap);
        ctx.request_repaint();
    }

    /// Done: the tab in front of this group grows back; with none, the
    /// overview fades to what was under the document.
    fn done(&mut self, ctx: &mut Context, nav: &mut Nav, data: &mut Data) {
        let tabs = data.tabs.tabs(self.group);
        let pick = self
            .live
            .filter(|l| tabs.iter().any(|t| t.id == *l))
            .or_else(|| data.tabs.last_of(self.group))
            .or_else(|| tabs.first().map(|t| t.id));
        match pick {
            Some(id) => self.enter(ctx, nav, data, id),
            None => {
                if self.live_route.is_some_and(|r| r == nav.current()) {
                    nav.back_quietly();
                }
                self.live = None;
                self.live_route = None;
                self.focus = Focus::None;
                self.shown = false;
                ctx.set_focus(None);
                kick(&mut self.t, 0.0, ctx.tuning(ZOOM));
            }
        }
    }

    /// "+" picked a file: it opens as a tab of this group and grows out of
    /// its picture.
    fn add(&mut self, ctx: &mut Context, nav: &mut Nav, data: &mut Data, p: picker::Picked) {
        let route = crate::tabs::open_in(data, p.target, self.group);
        nav.replace_quietly(route);
        self.live = data.tabs.current_id();
        self.live_route = Some(route);
        self.switched = None;
        self.focus = Focus::Rect(p.from);
        self.shown = false;
        self.page = Some(frame_at(ctx, p.from, 1.0, 0.0, self.radius));
        // From the picture's size: the spring starts at the card end.
        self.t = Spring::new(1.0);
        kick(&mut self.t, 0.0, ctx.tuning(ZOOM));
        ctx.haptic(Feel::Rise);
        ctx.request_repaint();
    }

    /// Throws card `id` off, from `rect` (content) and a swipe `dx` moving at `v`.
    fn close(&mut self, ctx: &mut Context, data: &mut Data, id: u32, rect: Rect, dx: f32, v: f32) {
        let Some((tab, group)) = data.tabs.get(id) else { return };
        data.tabs.close(id);
        let live = self.live == Some(id);
        if live {
            self.live = None;
        }
        self.cards.remove(&id);
        self.text.remove(&tab.target);
        let mut s = Spring::new(dx);
        s.velocity = v.min(-400.0);
        self.ghosts.push(Ghost { target: tab.target, group, rect, dx: s, live });
        ctx.haptic(Feel::Tap);
        ctx.request_repaint();
    }

    /// The overview, this frame: its sky, the grids, the bars and the picker.
    /// Call before the shell draws, which then asks [`Self::role`].
    pub fn show(&mut self, ctx: &mut Context, nav: &mut Nav, data: &mut Data, page_moving: bool) {
        // Incognito is dark whatever the app's look: its ink, its glass and
        // its sheet with it, not only the backdrop.
        let own = (self.active && self.group == Group::Incognito).then(|| ctx.theme.clone());
        if own.is_some() {
            ctx.theme.dark = true;
            if crate::kit::clean::on(ctx) {
                let paper = crate::kit::clean::solid(crate::kit::tone::paper(true));
                let t = &mut ctx.theme;
                [t.regular, t.card, t.thick, t.menu, t.clear] = [paper; 5];
            }
        }
        self.paint(ctx, nav, data, page_moving);
        if let Some(theme) = own {
            ctx.theme = theme;
        }
    }

    /// Whether the tabs in front are Incognito's.
    pub fn private(&self) -> bool {
        self.group == Group::Incognito
    }

    /// A file picked from the device for a new tab: it grows out of its tile.
    pub fn add_picked(&mut self, ctx: &mut Context, nav: &mut Nav, data: &mut Data, target: Target) {
        let from = self.picker.from;
        self.add(ctx, nav, data, picker::Picked { target, from });
    }

    fn paint(&mut self, ctx: &mut Context, nav: &mut Nav, data: &mut Data, page_moving: bool) {
        if REQUEST.swap(false, Ordering::Relaxed) && !page_moving && !self.shown {
            self.open(ctx, nav, data);
        }
        self.page = None;
        if !self.active {
            set_chrome(1.0);
            QUIET.store(false, Ordering::Relaxed);
            return;
        }
        let dt = ctx.dt;
        // Back is the overview's while it is up or on its way.
        if ctx.input.take_key(Key::Escape) && self.shown {
            if self.picker.open {
                self.picker.open = false;
            } else {
                self.done(ctx, nav, data);
            }
        }
        let goal = if self.shown { 1.0 } else { 0.0 };
        if self.t.step_within(goal, ctx.tuning(ZOOM), dt, 0.0005) {
            ctx.request_repaint();
        }
        let gg = if self.group == Group::Incognito { 1.0 } else { 0.0 };
        if self.g.step_within(gg, ctx.tuning(SLIDE), dt, 0.0005) {
            ctx.request_repaint();
        }
        let t = self.t.value.clamp(0.0, 1.0);
        if !self.shown && t <= 0.0 && self.ghosts.is_empty() {
            // Settled on the page: the overview is gone.
            self.active = false;
            self.switched = None;
            self.focus = Focus::None;
            self.cards.clear();
            set_chrome(1.0);
            QUIET.store(false, Ordering::Relaxed);
            return;
        }
        QUIET.store(true, Ordering::Relaxed);
        set_chrome(1.0 - smoothstep(0.0, 0.45, t));

        let screen = ctx.screen;
        let area = Shell::area(ctx);
        let m = Metrics::new(ctx, area);
        let grid = Grid::new(screen.width());
        self.radius = grid.radius();
        let top_inset = m.top + BUTTON + 18.0 - screen.min.y;
        let bottom_inset = screen.max.y - (m.bottom - GROUP_H) + 18.0;
        let g = self.g.value.clamp(0.0, 1.0);
        let bars_a = smoothstep(0.35, 1.0, t);

        // ----- the sky: the screen behind dims; Incognito's is dark
        let back = ctx.layer(Id::new("tabs sky"), Order::Background);
        let dim = if ctx.theme.dark { 0.34 } else { 0.16 };
        {
            let mut p = ctx.painter(back, screen.expand(64.0));
            p.fill(screen.expand(64.0), 0.0, Color::black(dim * t));
            p.fill(screen.expand(64.0), 0.0, Color::rgb(0.055, 0.058, 0.07).fade(0.95 * g * t));
        }

        // ----- the grids, sliding across
        let layer = ctx.layer(Id::new("tabs grid"), Order::Window);
        {
            let mut ui = Ui::new(ctx, layer, Id::new("tabs grid block"), screen);
            // Nothing under the overview takes a touch.
            let block = ui.make_id("tabs block");
            ui.interact(block, screen, Sense::Hover);
        }
        let mut shadow = None;
        self.spots.cards.clear();
        for group in [Group::Normal, Group::Incognito] {
            let off = match group {
                Group::Normal => -g,
                Group::Incognito => 1.0 - g,
            } * screen.width();
            if off.abs() >= screen.width() - 0.5 {
                continue;
            }
            let rect = screen.translate(vec2(off, 0.0));
            let mut ui = Ui::new(ctx, layer, Id::new(("tabs grid", group == Group::Incognito)), rect);
            let r = self.group_grid(&mut ui, nav, data, group, &grid, (top_inset, bottom_inset), t, g);
            if r.is_some() {
                shadow = r;
            }
        }
        if let Some((r, radius, a)) = shadow {
            let mut p = ctx.painter(back, screen.expand(64.0));
            p.shadow(r, radius, 18.0, Color::black(0.2 * a));
        }
        self.fresh = false;

        // ----- the bars
        self.bars(ctx, nav, data, &m, bars_a, g);

        // ----- "+"
        if let Some(p) = self.picker.ui(ctx, data, self.group) {
            self.add(ctx, nav, data, p);
        }
    }

    /// The tabs of `group` shown: all of them, or those the search finds by
    /// name, then those it finds in their text.
    fn found(&mut self, data: &mut Data, group: Group) -> (Vec<u32>, Vec<u32>) {
        let q = self.query.trim().to_lowercase();
        let tabs: Vec<(u32, Target)> = data.tabs.tabs(group).iter().map(|t| (t.id, t.target)).collect();
        if q.is_empty() {
            return (tabs.iter().map(|t| t.0).collect(), Vec::new());
        }
        let mut by_name = Vec::new();
        let mut by_text = Vec::new();
        for (id, target) in tabs {
            if crate::tabs::title(data, target).to_lowercase().contains(&q) {
                by_name.push(id);
            } else if self.text_of(data, target).is_some_and(|t| t.contains(&q)) {
                by_text.push(id);
            }
        }
        (by_name, by_text)
    }

    /// The text of a tab's document, once the engine has it (its first pages).
    fn text_of(&mut self, data: &mut Data, target: Target) -> Option<&str> {
        if !self.text.contains_key(&target) {
            let Target::Doc(d) = target else {
                self.text.insert(target, String::new());
                return self.text.get(&target).map(String::as_str);
            };
            if crate::tabs::kind(data, target) == Some(DocKind::Sheets) {
                self.text.insert(target, String::new());
            } else {
                let pages = match data.backend.info(d) {
                    crate::backend::Fetch::Ready(i) => i.pages.len().min(40),
                    crate::backend::Fetch::Pending => return None,
                    crate::backend::Fetch::Failed(_) => 0,
                };
                let mut all = String::new();
                for p in 0..pages {
                    match data.backend.page_text(d, p as u32) {
                        crate::backend::Fetch::Ready(t) => {
                            all.push_str(&t.plain_text().to_lowercase());
                            all.push('\n');
                        }
                        crate::backend::Fetch::Pending => return None,
                        crate::backend::Fetch::Failed(_) => {}
                    }
                }
                self.text.insert(target, all);
            }
        }
        self.text.get(&target).map(String::as_str)
    }

    /// One group's grid in `ui` (its rect slides with the switch). Returns
    /// the live card's rectangle, corner and opacity, for its shadow.
    #[allow(clippy::too_many_arguments)]
    fn group_grid(
        &mut self,
        ui: &mut Ui,
        nav: &mut Nav,
        data: &mut Data,
        group: Group,
        grid: &Grid,
        insets: (f32, f32),
        t: f32,
        g: f32,
    ) -> Option<(Rect, f32, f32)> {
        let (by_name, by_text) = self.found(data, group);
        if !self.query.trim().is_empty() && by_name.len() + by_text.len() < data.tabs.len(group) {
            // Still reading some text: look again soon.
            ui.ctx.request_repaint_after(std::time::Duration::from_millis(60));
        }
        let (slots, heading, content_h) = grid::layout(grid, by_name.len(), by_text.len());
        let order: Vec<u32> = by_name.iter().chain(&by_text).copied().collect();
        let sid = if group == Group::Incognito { "tabs grid incognito" } else { "tabs grid normal" };
        let screen = ui.ctx.screen;
        let view_h = screen.height() - insets.0 - insets.1;
        // The live card in view. Asked again until the area keeps it: in its
        // first frame the area does not know how tall the grid is yet.
        let mut wanted = None;
        if let Some(want) = self.scroll_to
            && group == self.group
            && let Some(i) = order.iter().position(|id| *id == want)
        {
            let s = slots[i];
            let now = rust_glass::widgets::scroll::scroll_offset(ui, sid).y;
            let low = (s.max.y + grid::LABEL - view_h).max(0.0);
            let y = now.clamp(low, s.min.y.max(0.0));
            rust_glass::widgets::scroll::set_scroll_offset(ui, sid, vec2(0.0, y));
            wanted = Some(y);
        }
        let dt = ui.ctx.dt;
        let settle = ui.ctx.tuning(SETTLE);
        let fresh = self.fresh;
        let radius = grid.radius();
        let dark = ui.ctx.theme.dark;
        // The ink of the names: the theme's, white on the dark grid.
        let day = if dark { Color::WHITE } else { Color::rgb(0.08, 0.08, 0.1) };
        let ink = day.lerp(Color::WHITE, if group == Group::Incognito { 1.0 } else { 0.0 });
        let front = self
            .live
            .filter(|l| data.tabs.tabs(group).iter().any(|t| t.id == *l))
            .or_else(|| data.tabs.last_of(group));
        let mut out = None;
        let mut moving = false;
        let mut new_tab = false;
        let mut asks: Vec<Ask> = Vec::new();
        let empty = order.is_empty() && !self.ghosts.iter().any(|gh| gh.group == group);
        ScrollArea::new().id(sid).hide_bars().insets(insets.0, insets.1).show(ui, |ui| {
            // While the area is being put where the live card shows, the
            // cards are laid out from there: in its first frame the area
            // pulls back, as it does not know the grid's height yet.
            let origin = match wanted {
                Some(y) => vec2(ui.next_pos().x, screen.min.y + insets.0 - y),
                None => ui.next_pos(),
            };
            let full = ui.allocate(vec2(screen.width(), content_h.max(view_h)));
            let _ = full;
            // Each card heads for its place; new ones fade in where they belong.
            for (i, id) in order.iter().enumerate() {
                let slot = slots[i].min;
                let c = self.cards.entry(*id).or_insert_with(|| Card {
                    pos: Spring2d::new(slot),
                    alpha: Spring::new(if fresh { 1.0 } else { 0.0 }),
                    swipe: Spring::new(0.0),
                });
                moving |= c.pos.step_within(slot, settle, dt, 0.05);
                moving |= c.alpha.step_within(1.0, settle, dt, 0.002);
                if self.drag.map(|d| d.0) != Some(*id) {
                    moving |= c.swipe.step_within(0.0, settle, dt, 0.05);
                }
            }
            // Cards the search left out fade where they are.
            let gone: Vec<u32> = self
                .cards
                .keys()
                .filter(|id| !order.contains(id) && data.tabs.get(**id).is_some_and(|x| x.1 == group))
                .copied()
                .collect();
            for id in &gone {
                if let Some(c) = self.cards.get_mut(id) {
                    moving |= c.alpha.step_within(0.0, settle, dt, 0.002);
                }
            }
            // The camera: zoomed onto the page's card while it grows or shrinks.
            let card_of = |pos: Vec2| Rect::from_min_size(origin + pos, grid.card);
            let mut cam: Option<(Rect, Rect)> = None;
            let mut page_rect = None;
            match self.focus {
                Focus::Card(f) if self.cards.contains_key(&f) && data.tabs.get(f).is_some_and(|x| x.1 == group) => {
                    let c = self.cards[&f];
                    let dx = self.drag.filter(|d| d.0 == f).map_or(c.swipe.value, |d| rubber(d.1));
                    let s = card_of(c.pos.value()).translate(vec2(dx, 0.0));
                    let p = lerp_rect(screen, s, t);
                    if t < 0.9995 {
                        cam = Some((s, p));
                    }
                    let away = (dx.abs() / (grid.card.x * 1.4)).clamp(0.0, 0.6);
                    page_rect = Some((p, c.alpha.value * (1.0 - away)));
                }
                Focus::Rect(r) if self.live.is_some_and(|l| data.tabs.get(l).is_some_and(|x| x.1 == group)) => {
                    page_rect = Some((lerp_rect(screen, r, t), 1.0 - smoothstep(0.86, 1.0, t)));
                }
                _ => {}
            }
            let view = |r: Rect| -> Rect {
                match cam {
                    Some((s, p)) => {
                        let z = p.width() / s.width().max(1.0);
                        Rect::from_min_size(p.min + (r.min - s.min) * z, r.size() * z)
                    }
                    None => r,
                }
            };
            // A file growing out of the picker has the screen: the grid
            // leaves before the page is large enough to pass under it.
            let zoom_in = match self.focus {
                Focus::Card(_) => smoothstep(0.1, 0.75, t),
                Focus::Rect(_) => smoothstep(0.72, 1.0, t),
                Focus::None => smoothstep(0.0, 0.6, t),
            };
            let label_a = match self.focus {
                Focus::Rect(_) => smoothstep(0.8, 1.0, t),
                _ => smoothstep(0.55, 1.0, t),
            };

            // The heading over what was found in the text: it fades, and
            // moves with the cards as the search changes.
            let head_on = heading.is_some() && group == self.group;
            if let Some(h) = heading {
                if self.head_a.value <= 0.004 {
                    self.head_y = Spring::new(h);
                }
                moving |= self.head_y.step_within(h, settle, dt, 0.05);
            }
            if group == self.group {
                moving |= self.head_a.step_within(head_on as u32 as f32, settle, dt, 0.002);
            }
            if self.head_a.value > 0.004 && group == self.group {
                let l = ui.layout_text("Found in Text", &TextStyle::new(15.0).weight(Weight::Semibold));
                let at = view(Rect::from_min_size(origin + vec2(grid.left, self.head_y.value + 10.0), l.size));
                ui.painter().text(at.min, &l, ink.fade(0.72 * label_a * self.head_a.value));
            }

            // The page, framed into its card.
            if let Some((p, a)) = page_rect {
                let f = frame_at(ui.ctx, p, t, a, radius);
                self.page = Some(f);
                out = Some((p, f.radius, a * smoothstep(0.2, 1.0, t)));
            }

            // The cards.
            let ids: Vec<u32> = order.iter().chain(gone.iter()).copied().collect();
            for id in ids {
                let Some(c) = self.cards.get(&id).copied() else { continue };
                let Some((tab, _)) = data.tabs.get(id) else { continue };
                let base = card_of(c.pos.value());
                let dragged = self.drag.filter(|d| d.0 == id).map_or(c.swipe.value, |d| rubber(d.1));
                let r = view(base.translate(vec2(dragged, 0.0)));
                let is_focus = self.focus == Focus::Card(id);
                let away = (dragged.abs() / (grid.card.x * 1.4)).clamp(0.0, 0.6);
                let a = c.alpha.value * (1.0 - away) * if is_focus { 1.0 } else { zoom_in };
                if a <= 0.004 || !r.intersects(&ui.clip.expand(4.0)) {
                    if !is_focus {
                        continue;
                    }
                }
                let live_page = Some(id) == self.live && self.live_route.is_some();
                if !live_page {
                    card_face(ui, data, tab.target, r, radius * (r.width() / grid.card.x), a);
                } else if self.switched == Some(id) {
                    // The picture of a tab just chosen covers its page while the
                    // document opens; one already open shows itself at once (two
                    // pictures of the page crossing would ghost its text).
                    let ready = match tab.target {
                        Target::Doc(d) => matches!(data.backend.info(d), crate::backend::Fetch::Ready(_)),
                        Target::Photo(_) => true,
                    };
                    let cover = if ready { smoothstep(0.97, 1.0, t) } else { smoothstep(0.4, 1.0, t) } * a;
                    if cover > 0.004 {
                        card_face(ui, data, tab.target, r, radius * (r.width() / grid.card.x), cover);
                    }
                }
                if group == self.group && order.contains(&id) {
                    self.spots.cards.push((id, r, x_rect(r)));
                }
                if front == Some(id) {
                    let ring = r.expand(4.0);
                    let accent = ui.ctx.theme.accent;
                    ui.painter().stroke(ring, radius + 4.0, 2.5, accent.fade(a * label_a));
                }
                // Its name, and ✕.
                let la = label_a * c.alpha.value * (1.0 - away);
                label(ui, data, tab.target, r, ink, la);
                let x = x_rect(r);
                // A finger on the card: a tap enters it, a swipe to the left throws it off.
                if t > 0.98 && c.alpha.value > 0.5 && self.shown {
                    let cid = ui.make_id(("tabs card", id));
                    let res = ui.interact(cid, r, Sense::Drag);
                    ui.ctx.drags_sideways(cid);
                    if res.pressed {
                        self.drag = Some((id, dragged, 0.0));
                        self.drag_from = dragged;
                    }
                    // Measured from where the finger went down: a finger that
                    // lands is no move, whatever the pointer did before it.
                    if res.held
                        && !res.pressed
                        && let Some(d) = &mut self.drag
                        && d.0 == id
                        && let Some(at) = ui.ctx.input.pointer
                    {
                        let dx = self.drag_from + (at.x - ui.ctx.input.press_origin.x);
                        if dt > 0.0 {
                            d.2 = d.2 * 0.5 + (dx - d.1) / dt * 0.5;
                        }
                        d.1 = dx;
                        moving = true;
                    }
                    if res.released
                        && let Some(d) = self.drag.take()
                        && d.0 == id
                    {
                        let still = d.1.abs() < 8.0;
                        if !still && (d.1 < -grid.card.x * 0.38 || d.2 < -900.0) {
                            asks.push(Ask::Close(id, Rect::from_min_size(c.pos.value(), grid.card), rubber(d.1), d.2));
                        } else if still {
                            asks.push(Ask::Enter(id));
                        } else if let Some(cm) = self.cards.get_mut(&id) {
                            cm.swipe = Spring::new(rubber(d.1));
                            cm.swipe.velocity = d.2;
                        }
                    }
                    if !res.held && self.drag.is_some_and(|d| d.0 == id) && !ui.ctx.input.down {
                        self.drag = None;
                    }
                    if let Some(n) = ui.access(cid, AccessRole::Button, r) {
                        n.label(format!("Tab: {}", crate::tabs::title(data, tab.target)));
                    }
                    let xid = ui.make_id(("tabs card close", id));
                    let xr = ui.interact(xid, x.expand(6.0), Sense::Click);
                    if xr.clicked {
                        asks.push(Ask::Close(id, Rect::from_min_size(c.pos.value(), grid.card), dragged, -1600.0));
                    }
                    if let Some(n) = ui.access(xid, AccessRole::Button, x) {
                        n.label(format!("Close {}", crate::tabs::title(data, tab.target)));
                    }
                }
                close_mark(ui, x, la);
            }

            // Closed cards fly off and fade.
            let throw = ui.ctx.tuning(THROW);
            let w = screen.width();
            let mut keep = Vec::with_capacity(self.ghosts.len());
            for mut gh in std::mem::take(&mut self.ghosts) {
                if gh.group != group {
                    keep.push(gh);
                    continue;
                }
                let flying = gh.dx.step_within(-w * 1.05, throw, dt, 0.5);
                let a = (1.0 - gh.dx.value.abs() / (w * 0.8)).clamp(0.0, 1.0);
                let r = Rect::from_min_size(origin + gh.rect.min, gh.rect.size()).translate(vec2(gh.dx.value, 0.0));
                if gh.live {
                    self.page = Some(frame_at(ui.ctx, r, 1.0, a, radius));
                    out = Some((r, radius, a));
                } else {
                    card_face(ui, data, gh.target, r, radius, a);
                }
                label(ui, data, gh.target, r, ink, a * label_a);
                if flying && a > 0.002 {
                    moving = true;
                    keep.push(gh);
                }
            }
            self.ghosts = keep;

            // Nothing here: what this place is, and the way to fill it.
            if empty {
                let searching = !self.query.trim().is_empty();
                let private = group == Group::Incognito;
                let (title, body) = if searching {
                    ("No Results", "No tab here has that in its name or text.")
                } else if private {
                    ("Incognito", "Not added to Recents, no page remembered. These tabs close when Artefact closes.")
                } else {
                    ("No Open Tabs", "Open a file to keep it a tap away.")
                };
                let wide = (screen.width() - 80.0).min(300.0);
                let tl = ui.layout_text(title, &TextStyle::new(22.0).weight(Weight::Bold));
                let bl = ui.layout_text(body, &TextStyle::new(15.0).wrap(wide).align(TextAlign::Center));
                let mid = vec2(origin.x + screen.width() * 0.5, screen.min.y + insets.0 + view_h * 0.40);
                let a = label_a;
                let disc = Rect::from_center_size(mid - vec2(0.0, 62.0), Vec2::splat(68.0));
                ui.painter().fill(disc, Corner::Capsule, ink.fade(0.09 * a));
                if searching {
                    ui.painter().icon(disc.center(), 28.0, Icon::Search, ink.fade(0.85 * a));
                } else if private {
                    crate::kit::glyphs::draw(ui, disc.center(), 30.0, crate::kit::glyphs::Glyph::EyeOff, ink.fade(0.85 * a));
                } else {
                    ui.painter().icon(disc.center(), 28.0, Icon::Document, ink.fade(0.85 * a));
                }
                ui.painter().text(mid - vec2(tl.size.x * 0.5, 12.0), &tl, ink.fade(a));
                let under = mid.y - 12.0 + tl.size.y + 8.0;
                ui.painter().text(vec2(mid.x - bl.size.x * 0.5, under), &bl, ink.fade(0.62 * a));
                if !searching && a > 0.5 {
                    let label = if private { "New Incognito Tab" } else { "New Tab" };
                    let at = Rect::from_center_size(vec2(mid.x, under + bl.size.y + 46.0), vec2(230.0, 50.0));
                    ui.in_rect("tabs empty new", at, |ui| {
                        ui.opacity = a;
                        new_tab = ui.add(Button::new(label).large().width(at.width())).clicked() && self.shown;
                    });
                }
            }
        });
        if new_tab {
            self.picker.open = true;
        }
        let _ = g;
        if let Some(y) = wanted {
            self.scroll_tries += 1;
            let kept = (rust_glass::widgets::scroll::scroll_offset(ui, sid).y - y).abs() < 0.5;
            if (kept && self.scroll_tries > 1) || self.scroll_tries > 6 {
                self.scroll_to = None;
            }
        }
        if moving {
            ui.ctx.request_repaint();
        }
        for ask in asks {
            match ask {
                Ask::Enter(id) => self.enter(ui.ctx, nav, data, id),
                Ask::Close(id, rect, dx, v) => self.close(ui.ctx, data, id, rect, dx, v),
            }
        }
        out
    }

    /// The search field at the top and the tab bar at the foot, where the
    /// document's own bars were, so one hands over to the other.
    fn bars(&mut self, ctx: &mut Context, nav: &mut Nav, data: &mut Data, m: &Metrics, a: f32, g: f32) {
        let layer = ctx.layer(Id::new("tabs bars"), Order::Modal);
        if a <= 0.004 {
            return;
        }
        let screen = ctx.screen;
        let dark_now = ctx.theme.dark || g > 0.5;
        let wash = if dark_now { Color::BLACK } else { Color::WHITE };
        {
            // Soft edges where the cards pass under the bars: one blur each.
            let mut p = ctx.painter(layer, screen);
            let end = m.top + BUTTON + 12.0;
            let band = Rect { min: screen.min - vec2(0.0, 1.0), max: vec2(screen.max.x, end) };
            let feather = Feather { left: 0.0, top: 0.0, right: 0.0, bottom: 28.0 };
            let mask = p.add_mask(band, 0.0, false, feather);
            p.with_mask(mask, |p| p.blur(band, 0.0, 7.0 * a));
            p.gradient(band, 0.0, wash.fade(0.34 * a), wash.fade(0.0), vec2(0.0, 1.0));
            let start = m.bottom - GROUP_H - 26.0;
            let foot = Rect { min: vec2(screen.min.x, start), max: screen.max + vec2(0.0, 1.0) };
            let feather = Feather { left: 0.0, top: 28.0, right: 0.0, bottom: 0.0 };
            let mask = p.add_mask(foot, 0.0, false, feather);
            p.with_mask(mask, |p| p.blur(foot, 0.0, 7.0 * a));
            p.gradient(foot, 0.0, wash.fade(0.0), wash.fade(0.3 * a), vec2(0.0, 1.0));
        }

        // ----- search
        let field = Rect::from_min_size(vec2(screen.min.x + m.side, m.top), vec2(screen.width() - m.side * 2.0, BUTTON));
        let id = Id::new("tabs search");
        let mut glass = Glass::new(field, Corner::Capsule, ctx.theme.regular).presence(a);
        let look = ctx.prepare_glass(id, &mut glass, true);
        let ink = look.surface().text_color();
        ctx.painter(layer, screen).glass(&glass);
        {
            let mut ui = Ui::new(ctx, layer, id, field);
            ui.opacity = a;
            ui.painter().icon(vec2(field.min.x + 22.0, field.center().y), 17.0, Icon::Search, ink.fade(0.72 * a));
            let inner = Rect { min: vec2(field.min.x + 34.0, field.min.y), max: vec2(field.max.x - 8.0, field.max.y) };
            let mut ui = Ui::new(&mut *ui.ctx, layer, id.with("field"), inner);
            ui.opacity = a;
            let saved = ui.ctx.theme.control_height;
            ui.ctx.theme.control_height = BUTTON;
            let hint = "Search Tabs";
            let before = self.query.clone();
            ui.add(TextEdit::new(&mut self.query).search().frameless().hint(hint).width(inner.width()));
            ui.ctx.theme.control_height = saved;
            if self.query != before {
                ui.ctx.request_repaint();
            }
        }

        // ----- the tab bar: +, the switch, Done
        let row = m.bottom_row();
        let y = row.center().y;
        let side = m.side + 8.0;
        let plus = Rect::from_center_size(vec2(screen.min.x + side + GROUP_H * 0.5, y), Vec2::splat(GROUP_H));
        let done = Rect::from_center_size(vec2(screen.max.x - side - GROUP_H * 0.5, y), Vec2::splat(GROUP_H));
        let saved = ctx.theme.control_height;
        ctx.theme.control_height = GROUP_H;
        let plus_hit = {
            let mut ui = Ui::new(ctx, layer, Id::new("tabs plus"), plus);
            ui.opacity = a;
            ui.add(Button::icon_only(Icon::Plus)).clicked() && self.shown
        };
        let done_hit = {
            let mut ui = Ui::new(ctx, layer, Id::new("tabs done"), done);
            ui.opacity = a;
            ui.add(Button::icon_only(Icon::Check)).clicked() && self.shown
        };
        ctx.theme.control_height = saved;
        let n = data.tabs.len(Group::Normal);
        let tabs_label = if n == 1 { "1 Tab".to_string() } else { format!("{n} Tabs") };
        let labels = [tabs_label.as_str(), "Incognito"];
        let sw = (done.min.x - plus.max.x - 24.0).min(236.0).max(150.0);
        let seg = Rect::from_center_size(vec2(screen.center().x, y), vec2(sw, 36.0));
        let mut sel = if self.group == Group::Incognito { 1 } else { 0 };
        {
            let mut ui = Ui::new(ctx, layer, Id::new("tabs switch"), seg);
            ui.opacity = a;
            ui.add(Segmented::new(&mut sel, &labels).width(sw));
        }
        self.spots.plus = plus;
        self.spots.done = done;
        self.spots.switch = seg;
        self.spots.search = field;
        let want = if sel == 1 { Group::Incognito } else { Group::Normal };
        if want != self.group && self.shown {
            self.group = want;
            self.drag = None;
            ctx.request_repaint();
        }
        if plus_hit {
            self.picker.open = true;
        }
        if done_hit {
            self.done(ctx, nav, data);
        }
    }
}

/// What a card asked for, done once the grid is drawn.
enum Ask {
    Enter(u32),
    Close(u32, Rect, f32, f32),
}

/// ✕ on a card at `r`.
fn x_rect(r: Rect) -> Rect {
    Rect::from_center_size(vec2(r.max.x - 19.0, r.min.y + 19.0), Vec2::splat(26.0))
}

/// A swipe to the right gives way, a little.
fn rubber(dx: f32) -> f32 {
    if dx > 0.0 { dx * 0.25 } else { dx }
}

/// ✕ on a card: a small dark disc, plain (no glass: a grid of them would
/// each blur what is under it).
fn close_mark(ui: &mut Ui, r: Rect, a: f32) {
    if a <= 0.004 {
        return;
    }
    let mut p = ui.painter();
    p.fill(r, Corner::Capsule, Color::black(0.44 * a));
    p.icon(r.center(), 11.0, Icon::Close, Color::WHITE.fade(a));
}

/// A tab's name under its card, after a small symbol of what it is.
fn label(ui: &mut Ui, data: &Data, target: Target, r: Rect, ink: Color, a: f32) {
    if a <= 0.004 {
        return;
    }
    let icon = match crate::tabs::kind(data, target) {
        Some(k) => picker::kind_icon(k),
        None => Icon::Photo,
    };
    let name = crate::tabs::title(data, target);
    let room = (r.width() - 20.0).max(20.0);
    let l = ui.layout_text(&name, &TextStyle::new(13.0).weight(Weight::Medium).truncate(room));
    let w = l.size.x + 18.0;
    let x = r.center().x - w * 0.5;
    let y = r.max.y + 9.0;
    let mut p = ui.painter();
    p.icon(vec2(x + 6.0, y + l.size.y * 0.5), 12.0, icon, ink.fade(0.6 * a));
    p.text(vec2(x + 18.0, y), &l, ink.fade(0.88 * a));
}

/// A card that is not the page under the overview: the document's first page
/// on its ground, or the picture, rounded as a card.
fn card_face(ui: &mut Ui, data: &mut Data, target: Target, r: Rect, radius: f32, a: f32) {
    if a <= 0.004 {
        return;
    }
    let dark = ui.ctx.theme.dark;
    let kind = crate::tabs::kind(data, target);
    let ground = match kind {
        Some(DocKind::Text) | Some(DocKind::Sheets) => {
            if dark {
                Color::rgb(0.11, 0.11, 0.12)
            } else {
                Color::WHITE
            }
        }
        Some(_) => crate::screens::viewer::canvas::desk(dark),
        None => Color::BLACK,
    };
    let mut p = ui.painter();
    p.shadow(r, radius, 16.0, Color::black(0.18 * a));
    p.fill(r, radius, ground.fade(a));
    drop(p);
    match target {
        Target::Doc(d) => {
            let Some(doc) = data.doc(d).cloned() else { return };
            let pic = crate::screens::files::rows::picture(ui, data, &doc, r);
            let Some((img, size)) = pic else {
                ui.painter().icon(r.center(), 26.0, picker::kind_icon(doc.kind), Color::rgb(0.5, 0.5, 0.52).fade(0.6 * a));
                return;
            };
            // As the viewers show it: the page across the screen, from the top.
            let inset = match doc.kind {
                DocKind::Text | DocKind::Sheets => 0.0,
                _ => r.width() * 0.05,
            };
            let w = r.width() - inset * 2.0;
            let h = w * size.y / size.x.max(1.0);
            let top = match doc.kind {
                DocKind::Slides => r.center().y - h * 0.5,
                DocKind::Text | DocKind::Sheets => r.min.y,
                _ => r.min.y + r.width() * 0.16,
            };
            let page = Rect::from_min_size(vec2(r.min.x + inset, top), vec2(w, h));
            let mut p = ui.painter();
            let mask = p.add_mask(r, radius, false, Feather::default());
            p.with_mask(mask, |p| {
                if inset > 0.0 {
                    p.shadow(page, 2.0, 6.0, Color::black(0.12 * a));
                }
                p.image(page, 1.5, img, rust_glass::rect(0.0, 0.0, 1.0, 1.0), Color::WHITE.fade(a));
            });
        }
        Target::Photo(id) => {
            let Some(photo) = data.photo(id).copied() else { return };
            use crate::screens::photo_editor::thumb;
            let t = thumb::Thumb::of(data, &photo);
            let ready = thumb::prepare(ui.ctx, &t);
            let mut p = ui.painter();
            p.opacity *= a;
            thumb::draw(&mut p, r, radius, &t, ready);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kick_never_overshoots() {
        let mut s = Spring::new(0.0);
        kick(&mut s, 1.0, ZOOM);
        let mut first = None;
        let mut max: f32 = 0.0;
        for _ in 0..240 {
            s.step_within(1.0, ZOOM, 1.0 / 120.0, 0.0005);
            first.get_or_insert(s.value);
            max = max.max(s.value);
        }
        assert!(max <= 1.0 + 1e-4, "overshoot {max}");
        // It moves from the first frame: more than a resting spring would.
        assert!(first.unwrap() > 0.02, "first frame {first:?}");
        assert_eq!(s.value, 1.0);
    }
}
