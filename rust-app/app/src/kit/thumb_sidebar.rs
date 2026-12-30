//! The thumbnail sidebar of a document viewer, as iOS 27 Preview's on the
//! iPhone: a narrow column of page thumbnails that slides in from the leading
//! edge and pushes the pages aside. The current page wears a grey veil and a
//! ••• button; a tap goes to a page, a touch and hold (or the •••) opens the
//! page menu out of that button, and holding on and moving carries the page
//! to a new place. Only the thumbnails on screen are laid out and asked for.
//!
//! Sizes are the owner's iPhone's (Preview, 428 points wide): the column
//! 134.5 wide, thumbnails 111 wide, 12 in from the edge and 12 apart, the
//! first 22 below the top bar, corners of 8, the veil black at a fifth, the
//! ••• a 20 point circle of glass.
//!
//! The caller owns the pictures (it asks for [`Sidebar::visible`]) and the
//! menu's rows, and does what [`Out`] says. [`Sidebar::open_now`] keeps it as
//! a column that does not slide, for wide screens.

use std::collections::HashMap;
use std::ops::Range;

use rust_glass::accessibility::Role;
use rust_glass::context::Cursor;
use rust_glass::geometry::smoothstep;
use rust_glass::motion::{glass, spring};
use rust_glass::prelude::*;
use crate::kit::menu::Cell;
use rust_glass::widgets::menu::menu_divider;
use rust_glass::widgets::popup::{fold_offset, glyph_alpha, hand_over, popup, popup_from, popup_progress, publish_look};
use rust_glass::widgets::press::{PressEffect, TOUCH_SLOP};
use rust_glass::widgets::scroll::{scroll_offset, set_scroll_offset};

use crate::kit::menu::{Art, Row};

/// The column's width.
pub const WIDTH: f32 = 134.5;
const THUMB: f32 = 111.0;
const INSET: f32 = 12.0;
const GAP: f32 = 12.0;
const RADIUS: f32 = 8.0;
const BELOW_BAR: f32 = 22.0;
const VEIL: f32 = 0.2;
/// The ••• button: its circle, its dots and their spacing, its target.
const DOTS: f32 = 20.0;
const DOT: f32 = 2.9;
const DOT_STEP: f32 = 4.6;
const TARGET: f32 = 44.0;
/// The page menu: its width, its title, and the library's row metrics.
const MENU_W: f32 = 250.0;
const TITLE_H: f32 = 38.0;
const TITLE_X: f32 = 27.0;
const ROW_H: f32 = 40.0;
const DIVIDER_H: f32 = 21.4;
const MENU_PAD: f32 = 9.0;
const ROWS: &str = "thumb sidebar rows";

/// The picture of a page, if it is in, and how far it has faded in.
pub type Pictures<'a> = &'a dyn Fn(&Context, usize) -> Option<(ImageId, f32)>;

/// One row of the page menu.
#[derive(Clone, Copy)]
pub struct MenuRow<'a, A> {
    pub action: A,
    pub label: &'a str,
    /// One word, under its icon where it stands side by side with others.
    pub short: &'a str,
    pub art: Art,
    pub destructive: bool,
}

/// What the sidebar shows this frame.
pub struct View<'a, A> {
    /// Each page's size in points, in the document's order.
    pub sizes: &'a [Vec2],
    /// The document's version: a move or a delete shown ahead of the
    /// document lasts until it changes.
    pub generation: u64,
    pub current: usize,
    pub can_move: bool,
    /// The top bar's lower edge, and the room the navigation bar keeps.
    pub below: f32,
    pub foot: f32,
    /// The page menu, in groups; none when empty.
    pub menu: &'a [&'a [MenuRow<'a, A>]],
}

/// What happened in the sidebar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Out<A> {
    /// Go to this page of the document.
    Go(usize),
    /// A row of the menu of this page.
    Menu(usize, A),
    /// A page was carried from one place to another.
    Moved { from: usize, to: usize },
}

#[derive(Clone, Copy)]
struct Press {
    slot: usize,
    origin: Vec2,
    long: bool,
}

struct Drag {
    slot: usize,
    /// The finger's height on the card when it was picked up.
    grab: f32,
    /// The slots by place, as the column shows them now, and their tops.
    order: Vec<usize>,
    tops: Vec<f32>,
}

#[derive(Default)]
pub struct Sidebar {
    open: bool,
    slide: Spring,
    laid: Vec<Vec2>,
    laid_base: Vec<usize>,
    tops: Vec<f32>,
    sizes: Vec<Vec2>,
    total: f32,
    /// The document's pages by slot: the order shown ahead of the document
    /// after a move or a delete, until the document changes.
    base: Vec<usize>,
    base_gen: Option<u64>,
    press: Option<Press>,
    drag: Option<Drag>,
    springs: HashMap<usize, Spring>,
    veils: HashMap<usize, Spring>,
    /// The page whose menu is out, and whether it opened above the page.
    menu: Option<(usize, bool)>,
    menu_idle: u8,
    follow: Option<(Spring, f32)>,
    current: Option<usize>,
    reveal: bool,
    visible: Range<usize>,
    speed: f32,
    /// Where the column's content started on screen last frame.
    origin: Vec2,
    /// The rows were laid out in the scroll area in the frame before.
    measured: bool,
    /// The menu fits on neither side of its page: the column scrolls the
    /// page up this far once the finger is off it.
    shift: f32,
}

fn thumb_size(page: Vec2) -> Vec2 {
    let a = (page.y / page.x.max(1.0)).max(0.05);
    let h = (THUMB * a).clamp(24.0, THUMB * 1.8);
    vec2((h / a).min(THUMB), h)
}

fn tops_of(sizes: &[Vec2], order: &[usize]) -> Vec<f32> {
    let mut y = 0.0;
    order
        .iter()
        .map(|s| {
            let top = y;
            y += sizes[*s].y + GAP;
            top
        })
        .collect()
}

/// Where slot `i` goes when `from` moves to `to`.
fn remap(i: usize, from: usize, to: usize) -> usize {
    if i == from {
        to
    } else if from < to && i > from && i <= to {
        i - 1
    } else if to < from && i >= to && i < from {
        i + 1
    } else {
        i
    }
}

impl Sidebar {
    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn set_open(&mut self, open: bool) {
        if open && !self.open {
            self.reveal = true;
        }
        self.open = open;
    }

    pub fn toggle(&mut self) {
        self.set_open(!self.open);
    }

    /// Opens or closes it at once, without the slide.
    pub fn open_now(&mut self, open: bool) {
        self.set_open(open);
        self.slide = Spring::new(open as u32 as f32);
    }

    /// How far it is in, 0 to 1.
    pub fn progress(&self) -> f32 {
        self.slide.value.clamp(0.0, 1.0)
    }

    /// In or out, and still.
    pub fn settled(&self) -> bool {
        let to = self.open as u32 as f32;
        (self.slide.value - to).abs() < 1e-3 && self.slide.velocity.abs() < 1e-2
    }

    /// Moves the slide one frame. Call before laying out the pages.
    pub fn step(&mut self, ctx: &mut Context) {
        let to = self.open as u32 as f32;
        if self.slide.step_within(to, ctx.tuning(spring(1.0, 340.0)), ctx.dt, glass::REST) {
            ctx.request_repaint();
        }
    }

    /// The width the pages give up now. With Reduce Motion the pages move
    /// at once and the column fades.
    pub fn push(&self, ctx: &Context) -> f32 {
        if ctx.theme.reduce_motion {
            if self.open { WIDTH } else { 0.0 }
        } else {
            WIDTH * self.progress()
        }
    }

    /// The pages on screen, by the document's index, to ask pictures for.
    pub fn visible(&self) -> Range<usize> {
        self.visible.clone()
    }

    /// The long side to ask thumbnails at, in pixels.
    pub fn picture_px(ctx: &Context) -> u32 {
        (((THUMB * 1.42 * ctx.pixels_per_point) / 32.0).ceil() * 32.0).clamp(128.0, 768.0) as u32
    }

    /// Where slot `s`'s thumbnail was on screen last frame, at rest.
    pub fn card(&self, s: usize) -> Option<Rect> {
        (s < self.tops.len()).then(|| self.card_rect(self.origin, s, self.tops[s]))
    }

    /// A page being carried.
    pub fn carrying(&self) -> bool {
        self.drag.is_some()
    }

    /// A page carried or a menu out: the caller keeps its edits waiting.
    pub fn busy(&self, ctx: &Context) -> bool {
        self.drag.is_some() || ctx.popup_open(Id::new("thumb sidebar menu"))
    }

    fn lay_out(&mut self, sizes: &[Vec2], generation: u64) {
        let stale = self.base_gen.is_some_and(|g| g != generation)
            || self.base.iter().any(|p| *p >= sizes.len())
            || (self.base_gen.is_none() && self.base.len() != sizes.len());
        if stale {
            self.base_gen = None;
            self.base.clear();
            self.base.extend(0..sizes.len());
            self.springs.clear();
        }
        if self.laid == sizes && self.laid_base == self.base {
            return;
        }
        self.laid = sizes.to_vec();
        self.laid_base.clone_from(&self.base);
        self.sizes = self.base.iter().map(|p| thumb_size(sizes[*p])).collect();
        let order: Vec<usize> = (0..self.base.len()).collect();
        self.tops = tops_of(&self.sizes, &order);
        self.total = self.tops.last().map_or(0.0, |t| t + self.sizes.last().map_or(0.0, |s| s.y));
    }

    /// The scroll that shows slot `s`, from `off`.
    fn offset_for(&self, s: usize, off: f32, view_h: f32, top: f32, bottom: f32) -> f32 {
        let max = (top + self.total + bottom - view_h).max(0.0);
        let Some(&t) = self.tops.get(s) else { return off };
        let h = self.sizes[s].y;
        // On screen between the first thumbnail's place and the foot.
        let lo = t;
        let hi = t + h + top + bottom + 8.0 - view_h;
        let want = if off > lo { lo } else if off < hi { hi } else { off };
        want.clamp(0.0, max)
    }

    fn open_menu(&mut self, ctx: &mut Context, slot: usize, card: Rect, rows: usize, groups: usize, top: f32) {
        let k = (ctx.theme.body_size / 17.0).max(1.0);
        let h = 2.0 * MENU_PAD
            + (TITLE_H + rows as f32 * ROW_H + groups.saturating_sub(1) as f32 * DIVIDER_H) * k;
        let area = ctx.usable_area();
        let below = card.max.y + 6.0 + h <= area.max.y - 8.0;
        let above = !below && card.min.y - 6.0 - h >= area.min.y + 8.0;
        // Neither: the page goes up until the menu fits under it, as far as
        // the top of the column.
        self.shift = if below || above {
            0.0
        } else {
            (card.min.y - (area.max.y - 14.0 - h - card.height()).max(top)).max(0.0)
        };
        self.menu = Some((slot, above));
        self.menu_idle = 0;
        ctx.set_popup(Id::new("thumb sidebar menu"), true);
    }

    /// Draws the column at the leading edge of `screen` and follows the
    /// fingers on it.
    pub fn show<A: Copy>(
        &mut self,
        ctx: &mut Context,
        screen: Rect,
        v: &View<A>,
        pictures: Pictures,
    ) -> Vec<Out<A>> {
        let mut out = Vec::new();
        let menu_id = Id::new("thumb sidebar menu");
        let p = self.progress();
        if p <= 0.001 && !self.open {
            self.visible = 0..0;
            self.press = None;
            self.drag = None;
            self.speed = 0.0;
            self.measured = false;
            if ctx.popup_open(menu_id) {
                ctx.set_popup(menu_id, false);
            }
            self.menu = None;
            return out;
        }
        self.lay_out(v.sizes, v.generation);
        let n = self.base.len();
        let reduce = ctx.theme.reduce_motion;
        let x0 = if reduce { screen.min.x } else { screen.min.x - WIDTH * (1.0 - p) };
        let col = Rect::from_min_size(vec2(x0, screen.min.y), vec2(WIDTH, screen.height()));
        let id = Id::new("thumb sidebar");
        let layer = ctx.layer(id, Order::Content);
        let mut ui = Ui::new(ctx, layer, id, col);
        if reduce {
            ui.opacity = p;
        }
        let dark = ui.ctx.theme.dark;
        ui.painter().fill(col, 0.0, if dark { Color::BLACK } else { Color::WHITE });
        if n == 0 {
            self.visible = 0..0;
            return out;
        }
        let current = v.current.min(n - 1);
        let top = v.below + BELOW_BAR - screen.min.y;
        let bottom = v.foot + 20.0;
        let view_h = col.height();
        let max = (top + self.total + bottom - view_h).max(0.0);

        // The current page stays in sight: placed at once when the column
        // opens, followed as the pages move.
        let off = scroll_offset(&mut ui, ROWS).y;
        let touching = ui.ctx.input.down && col.contains(ui.ctx.input.press_origin);
        if touching {
            self.follow = None;
        }
        // The first frame the rows are not measured yet: placing them waits
        // a frame, while the column is still out of sight.
        if self.reveal && self.measured {
            self.reveal = false;
            self.current = Some(current);
            self.follow = None;
            let want = self.offset_for(current, off, view_h, top, bottom);
            set_scroll_offset(&mut ui, ROWS, vec2(0.0, want));
        } else if !self.reveal && self.current != Some(current) {
            self.current = Some(current);
            let want = self.offset_for(current, off, view_h, top, bottom);
            if !touching && self.drag.is_none() && (want - off).abs() > 0.5 {
                self.follow = Some((Spring::new(off), want));
            }
        }
        if let Some((s, to)) = &mut self.follow {
            let moving = s.step_within(*to, ui.ctx.tuning(spring(1.0, 300.0)), ui.ctx.dt, 0.25);
            set_scroll_offset(&mut ui, ROWS, vec2(0.0, s.value));
            if moving {
                ui.ctx.request_repaint();
            } else {
                self.follow = None;
            }
        }
        if self.shift > 0.0 && !ui.ctx.input.down {
            let off = scroll_offset(&mut ui, ROWS).y;
            self.follow = Some((Spring::new(off), (off + self.shift).clamp(0.0, max)));
            self.shift = 0.0;
        }
        if self.drag.is_some() {
            self.shift = 0.0;
        }
        if self.drag.is_some() && self.speed.abs() > 1.0 {
            let off = scroll_offset(&mut ui, ROWS).y;
            let dt = ui.ctx.dt;
            set_scroll_offset(&mut ui, ROWS, vec2(0.0, (off + self.speed * dt).clamp(0.0, max)));
            ui.ctx.request_repaint();
        }

        let mut menu_card = None;
        let hl = self.menu.map_or(current, |m| m.0.min(n - 1));
        ScrollArea::new()
            .id(ROWS)
            .hide_bars()
            .width(WIDTH)
            .height(view_h)
            .insets(top, bottom)
            .fade((v.below - screen.min.y - 8.0).max(16.0), 24.0)
            .show(&mut ui, |ui| {
                menu_card = self.rows(ui, v, current, hl, pictures, &mut out);
            });
        self.measured = true;

        // The page menu, out of the ••• of its page.
        let rows: usize = v.menu.iter().map(|g| g.len()).sum();
        if let (Some((slot, above)), Some(card)) = (self.menu, menu_card) {
            let anchor = if above {
                Rect { min: vec2(card.min.x, card.min.y - 6.0 - DOTS), max: vec2(card.max.x, card.min.y - 6.0) }
            } else {
                Rect { min: vec2(card.min.x, card.max.y + 6.0), max: vec2(card.max.x, card.max.y + 6.0 + DOTS) }
            };
            let mut chosen = None;
            // Out of the ••• and back into it, though the menu sits beside the page.
            let home = Rect::from_center_size(card.center(), Vec2::splat(DOTS));
            popup_from(ctx, menu_id, anchor, home, MENU_W, |ui| {
                menu_title(ui, &format!("Page {}", slot + 1));
                for (g, group) in v.menu.iter().enumerate() {
                    if g > 0 {
                        menu_divider(ui);
                    }
                    // Three of a kind stand side by side; the menu stays short.
                    let side = if group.len() >= 3 { 3 } else { 0 };
                    let cells: Vec<Cell> = group[..side]
                        .iter()
                        .map(|r| Cell { art: r.art, label: r.short, name: r.label, enabled: true })
                        .collect();
                    if let Some(i) = crate::kit::menu::cells(ui, &cells) {
                        chosen = Some(group[i].action);
                    }
                    for row in group[side..].iter() {
                        if Row::new(row.label, row.art).destructive(row.destructive).show(ui) {
                            chosen = Some(row.action);
                        }
                    }
                }
            });
            if let Some(a) = chosen {
                ctx.set_popup(menu_id, false);
                out.push(Out::Menu(slot, a));
            }
            // Drawn until the fold has landed, or the ••• never gets its glass back.
            let idle = !hand_over(ctx, menu_id);
            self.menu_idle = if idle { self.menu_idle.saturating_add(1) } else { 0 };
            if self.menu_idle >= 3 {
                self.menu = None;
            }
        } else if self.menu.is_some() && rows == 0 {
            self.menu = None;
        }
        out
    }

    /// The first slot whose foot is at or below `y`.
    fn first_below(&self, y: f32) -> usize {
        let (mut lo, mut hi) = (0, self.tops.len());
        while lo < hi {
            let mid = (lo + hi) / 2;
            if self.tops[mid] + self.sizes[mid].y < y {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        lo
    }

    fn card_rect(&self, origin: Vec2, s: usize, y: f32) -> Rect {
        let ts = self.sizes[s];
        Rect::from_min_size(vec2(origin.x + INSET + (THUMB - ts.x) * 0.5, origin.y + y), ts)
    }

    /// Where slot `s` is meant to be: its place, or its place in the carry.
    fn target(&self, s: usize) -> f32 {
        match &self.drag {
            Some(d) => d.order.iter().position(|o| *o == s).map_or(self.tops[s], |p| d.tops[p]),
            None => self.tops[s],
        }
    }

    /// The thumbnails on screen, the carried one over them. Returns the
    /// card of the page whose menu is out.
    #[allow(clippy::too_many_arguments)]
    fn rows<A: Copy>(
        &mut self,
        ui: &mut Ui,
        v: &View<A>,
        current: usize,
        hl: usize,
        pictures: Pictures,
        out: &mut Vec<Out<A>>,
    ) -> Option<Rect> {
        let n = self.base.len();
        let content = ui.allocate(vec2(WIDTH, self.total));
        let origin = content.min;
        self.origin = origin;
        let clip = ui.clip;
        let dt = ui.ctx.dt;
        let pointer = ui.ctx.input.pointer;
        let down = ui.ctx.input.down;
        let dark = ui.ctx.theme.dark;
        let menu_id = Id::new("thumb sidebar menu");
        let menu_drawn = self.menu.is_some();
        let groups = v.menu.len();
        let rows: usize = v.menu.iter().map(|g| g.len()).sum();

        let reach = if self.drag.is_some() { 200.0 } else { 40.0 };
        let first = self.first_below(clip.min.y - origin.y - reach);
        let last = self.tops.partition_point(|t| *t <= clip.max.y - origin.y + reach).max(first);
        let shown = &self.base[first..last];
        self.visible = shown.iter().copied().min().unwrap_or(0)..shown.iter().copied().max().map_or(0, |m| m + 1);

        let carried = self.drag.as_ref().map(|d| d.slot);
        let tune = ui.ctx.tuning(spring(1.0, 420.0));
        let mut moving = false;
        for s in first..last {
            if Some(s) == carried || (self.drag.is_none() && !self.springs.contains_key(&s)) {
                continue;
            }
            let to = self.target(s);
            let sp = self.springs.entry(s).or_insert_with(|| Spring::new(to));
            if sp.step_within(to, tune, dt, 0.05) {
                moving = true;
            } else if self.drag.is_none() {
                self.springs.remove(&s);
            }
        }
        self.veils.retain(|s, _| (first..last).contains(s));

        let mut menu_card = self.menu.map(|(s, _)| {
            let s = s.min(n - 1);
            self.card_rect(origin, s, self.tops[s])
        });
        for s in first..last {
            if Some(s) == carried {
                continue;
            }
            let y = self.springs.get(&s).map_or(self.tops[s], |sp| sp.value);
            let rect = self.card_rect(origin, s, y);
            if Some(s) == self.menu.map(|m| m.0) {
                menu_card = Some(rect);
            }
            let tid = ui.make_id(("thumb", s));
            let r = ui.interact(tid, rect, Sense::Click);
            let long = ui.ctx.claim_after_long_press(&r);
            if r.pressed {
                self.press = Some(Press { slot: s, origin: pointer.unwrap_or(rect.center()), long: false });
            }
            let held_long = self.press.is_some_and(|p| p.slot == s && p.long);
            if long && let Some(p) = &mut self.press
                && p.slot == s
            {
                p.long = true;
            }
            if (long || r.secondary_clicked) && rows > 0 {
                ui.ctx.haptic(Feel::Bloom);
                self.open_menu(ui.ctx, s, rect, rows, groups, v.below + BELOW_BAR);
            }
            if r.clicked && !held_long {
                ui.ctx.haptic(Feel::Tick);
                out.push(Out::Go(self.base[s]));
            }
            if r.hovered {
                ui.ctx.cursor = Cursor::Pointer;
            }
            ui.ctx.focusable(tid);
            if let Some(node) = ui.access(tid, Role::Button, rect) {
                node.label(format!("Page {}", s + 1));
                if s == current {
                    node.selected(true);
                }
            }
            let on = (s == hl) as u32 as f32;
            let sp = self.veils.entry(s).or_insert_with(|| Spring::new(on));
            if sp.step_within(on, ui.ctx.tuning(spring(1.0, 600.0)), dt, 0.002) {
                moving = true;
            }
            let veil = sp.value.clamp(0.0, 1.0);
            card(ui, rect, pictures(ui.ctx, s), veil, 0.0, dark);
            if veil > 0.01 && rows > 0 && dots(ui, menu_id, rect.center(), veil, s, s == hl, menu_drawn) {
                self.open_menu(ui.ctx, s, rect, rows, groups, v.below + BELOW_BAR);
            }
        }

        // Held, then moved: the page is picked up and its menu goes.
        if let (Some(pr), Some(pt), None) = (self.press, pointer, carried)
            && pr.long
            && down
            && v.can_move
            && pr.slot < n
            && (pt - pr.origin).length() > TOUCH_SLOP
        {
            let y = self.springs.get(&pr.slot).map_or(self.tops[pr.slot], |sp| sp.value);
            let rect = self.card_rect(origin, pr.slot, y);
            ui.ctx.set_popup(menu_id, false);
            let order: Vec<usize> = (0..n).collect();
            self.drag = Some(Drag { slot: pr.slot, grab: pr.origin.y - rect.min.y, tops: self.tops.clone(), order });
            ui.ctx.haptic(Feel::Press);
        }
        if let Some(dropped) = self.carry(ui, v, origin, hl, pictures) {
            let (from, to, lifted) = dropped;
            if to != from {
                out.push(Out::Moved { from, to });
                let p = self.base.remove(from);
                self.base.insert(to, p);
                self.base_gen = Some(v.generation);
                self.springs = self.springs.drain().map(|(k, sp)| (remap(k, from, to), sp)).collect();
                self.veils = self.veils.drain().map(|(k, sp)| (remap(k, from, to), sp)).collect();
                self.laid.clear();
                self.lay_out(v.sizes, v.generation);
            }
            self.springs.insert(to, Spring::new(lifted));
            moving = true;
        }
        if self.drag.is_some() {
            moving = true;
        }
        if !down {
            self.press = None;
        }
        if moving {
            ui.ctx.request_repaint();
        }
        menu_card
    }

    /// The page carried by the finger, over the others, which make room as
    /// its middle passes theirs. Returns (from, to, where it was let go)
    /// once the finger lifts.
    fn carry<A: Copy>(
        &mut self,
        ui: &mut Ui,
        v: &View<A>,
        origin: Vec2,
        hl: usize,
        pictures: Pictures,
    ) -> Option<(usize, usize, f32)> {
        let d = self.drag.as_mut()?;
        let n = d.order.len();
        let s = d.slot;
        let pointer = ui.ctx.input.pointer;
        let lift_id = Id::new("thumb sidebar lift");
        let lift = ui.ctx.animate(lift_id, 1.0, glass::pop(&ui.ctx.motion()));
        let y = pointer.map_or(self.tops[s], |pt| pt.y - d.grab - origin.y);
        let mid = y + self.sizes[s].y * 0.5;
        let mut at = d.order.iter().position(|o| *o == s).unwrap_or(s);
        let mut swapped = false;
        while at + 1 < n && mid > d.tops[at + 1] + self.sizes[d.order[at + 1]].y * 0.5 {
            d.order.swap(at, at + 1);
            at += 1;
            swapped = true;
            d.tops = tops_of(&self.sizes, &d.order);
        }
        while at > 0 && mid < d.tops[at - 1] + self.sizes[d.order[at - 1]].y * 0.5 {
            d.order.swap(at, at - 1);
            at -= 1;
            swapped = true;
            d.tops = tops_of(&self.sizes, &d.order);
        }
        if swapped {
            ui.ctx.haptic(Feel::Tick);
        }
        let dt = ui.ctx.dt;
        // Near the ends of the column it scrolls, faster the nearer.
        if let Some(pt) = pointer {
            let zone = 64.0;
            let up = ((v.below + zone - pt.y) / zone).clamp(0.0, 1.0);
            let dn = ((pt.y - (ui.clip.max.y - v.foot - zone)) / zone).clamp(0.0, 1.0);
            let wanted = (dn * dn - up * up) * 900.0;
            self.speed += (wanted - self.speed) * (1.0 - (-dt * 14.0).exp());
        }
        let rect = self.card_rect(origin, s, y);
        let k = 1.0 + 0.04 * lift.min(1.2);
        let dark = ui.ctx.theme.dark;
        card(ui, rect.scale_from_center(k, k), pictures(ui.ctx, s), (s == hl) as u32 as f32, lift.min(1.0), dark);
        if ui.ctx.input.down {
            return None;
        }
        self.drag = None;
        self.press = None;
        self.speed = 0.0;
        ui.ctx.set(lift_id, Spring::new(0.0));
        ui.ctx.haptic(Feel::Confirm);
        Some((s, at, y))
    }

    /// Shows the document without page `page` until it changes.
    pub fn removed(&mut self, page: usize, generation: u64) {
        if page < self.base.len() {
            self.base.remove(page);
            self.base_gen = Some(generation);
            self.springs.clear();
            self.veils.clear();
        }
    }
}

/// A page: paper with its picture, a soft shadow, the veil of the current
/// page. `lifted` is a page carried by the finger.
fn card(ui: &mut Ui, rect: Rect, picture: Option<(ImageId, f32)>, veil: f32, lifted: f32, dark: bool) {
    let mut p = ui.painter();
    let shade = if dark { 0.45 } else { 0.075 } + 0.14 * lifted;
    p.shadow(rect.translate(vec2(0.0, 1.0 + 7.0 * lifted)), RADIUS, 5.0 + 14.0 * lifted, Color::black(shade));
    p.fill(rect, RADIUS, Color::WHITE);
    if let Some((img, k)) = picture {
        p.image(rect, RADIUS, img, rust_glass::rect(0.0, 0.0, 1.0, 1.0), Color::WHITE.fade(k));
    }
    if veil > 0.001 {
        p.fill(rect, RADIUS, Color::black(VEIL * veil));
    }
}

/// The ••• of the current page: a small circle of glass whose menu morphs
/// out of it. Returns true when tapped. One that is leaving (`live` false)
/// only fades.
fn dots(ui: &mut Ui, id: Id, center: Vec2, alpha: f32, page: usize, live: bool, menu_drawn: bool) -> bool {
    if !live {
        let shape = Rect::from_center_size(center, Vec2::splat(DOTS));
        let mut g = Glass::new(shape, Corner::Capsule, ui.ctx.theme.regular);
        let look = ui.ctx.prepare_glass(id.with(("leaving", page)), &mut g, true);
        g.presence = alpha;
        ui.painter().glass(&g);
        let ink = look.surface().text_color().fade(alpha);
        let mut p = ui.painter();
        for k in [-1.0, 0.0, 1.0] {
            let c = center + vec2(DOT_STEP * k, 0.0);
            p.fill(Rect::from_center_size(c, Vec2::splat(DOT)), Corner::Capsule, ink);
        }
        return false;
    }
    let hit = Rect::from_center_size(center, Vec2::splat(TARGET));
    let r = ui.interact(id, hit, Sense::Click);
    let gel = PressEffect::update(ui.ctx, &r, 1.0);
    // It takes the folding menu's nudge with it and settles back with it.
    let center = center + fold_offset(ui.ctx, id);
    let shape = Rect::from_center_size(center, Vec2::splat(DOTS * gel.scale));
    ui.ctx.set(id.with("shape"), Some((ui.ctx.frame, shape)));
    let handed = menu_drawn && hand_over(ui.ctx, id);
    let m = ui.ctx.theme.regular;
    let mut g = Glass::new(shape, Corner::Capsule, m);
    let look = ui.ctx.prepare_glass(id, &mut g, true);
    if handed {
        publish_look(ui.ctx, id, m, &g);
    }
    g.presence = if handed { 0.0 } else { alpha };
    ui.painter().glass(&g);
    let fade = glyph_alpha(ui.ctx, id, 0.22);
    let ink = look.surface().text_color().fade(alpha * fade);
    let mut p = ui.painter();
    for k in [-1.0, 0.0, 1.0] {
        let c = center + vec2(DOT_STEP * k * gel.scale, 0.0);
        p.fill(Rect::from_center_size(c, Vec2::splat(DOT * gel.scale)), Corner::Capsule, ink);
    }
    if r.hovered {
        ui.ctx.cursor = Cursor::Pointer;
    }
    ui.ctx.focusable(id);
    if let Some(n) = ui.access(id, Role::Button, hit) {
        n.label(format!("More for page {}", page + 1));
    }
    ui.focus_ring(id, shape, Corner::Capsule);
    let tapped = r.clicked && alpha > 0.5 && !ui.ctx.popup_open(id);
    if tapped {
        ui.ctx.haptic(Feel::Tap);
    }
    tapped
}

/// The menu's title, as iOS's: small grey text above the rows.
fn menu_title(ui: &mut Ui, text: &str) {
    let k = (ui.ctx.theme.body_size / 17.0).max(1.0);
    let w = ui.available_width();
    let slot = ui.allocate(vec2(w, TITLE_H * k));
    let style = TextStyle::new(13.0 * k).truncate(w - TITLE_X);
    let l = ui.layout_text(text, &style);
    let ink = ui.surface.secondary_color();
    // The rows reach the menu's edge 8 points past this slot.
    let x = slot.min.x - 8.0 + TITLE_X;
    ui.painter().text(vec2(x, slot.min.y + 17.0 * k - l.size.y * 0.5), &l, ink);
    let id = ui.make_id("menu title");
    if let Some(n) = ui.access(id, Role::Label, slot) {
        n.label(text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_letter_page_is_preview_sized() {
        let t = thumb_size(vec2(612.0, 792.0));
        assert!((t.x - 111.0).abs() < 0.01 && (t.y - 143.6).abs() < 0.2, "{t:?}");
        let wide = thumb_size(vec2(792.0, 612.0));
        assert!((wide.x - 111.0).abs() < 0.01 && wide.y < 90.0);
        let tall = thumb_size(vec2(100.0, 1000.0));
        assert!(tall.y <= THUMB * 1.8 + 0.01 && tall.x < THUMB);
    }

    #[test]
    fn moves_keep_every_page() {
        let mut v: Vec<usize> = (0..6).map(|i| remap(i, 1, 4)).collect();
        v.sort_unstable();
        assert_eq!(v, (0..6).collect::<Vec<_>>());
        assert_eq!(remap(1, 1, 4), 4);
        assert_eq!(remap(4, 1, 4), 3);
        assert_eq!(remap(0, 4, 1), 0);
    }

    #[test]
    fn the_current_page_is_brought_into_sight() {
        let mut s = Sidebar::default();
        let sizes = vec![vec2(612.0, 792.0); 40];
        s.lay_out(&sizes, 1);
        let (top, bottom, view) = (113.0, 40.0, 926.0);
        // Far below: scrolled so its foot is in sight.
        let off = s.offset_for(20, 0.0, view, top, bottom);
        let foot = top + s.tops[20] + s.sizes[20].y - off;
        assert!(foot <= view - bottom && foot > view - bottom - 20.0, "{foot}");
        // Above: its top goes where the first page's is.
        assert!((s.offset_for(3, 2000.0, view, top, bottom) - s.tops[3]).abs() < 0.01);
        // In sight: nothing moves.
        assert!((s.offset_for(1, 0.0, view, top, bottom) - 0.0).abs() < 0.01);
    }
}
