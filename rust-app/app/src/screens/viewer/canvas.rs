//! The pages: laid out continuous, one at a time or two side by side, on a
//! desk colour, moved by a finger (with a throw that slows down and edges
//! that give and spring back), zoomed by two fingers about where they are,
//! by a double tap, by a double tap held and dragged, by ctrl and the wheel,
//! and drawn from tiles the [`TileSource`] renders off the UI thread.
//!
//! Coordinates: the layout places each page in "layout points" (screen
//! points at zoom 1). On screen a layout point `l` is at
//! `area.min + l * zoom - scroll`. A page's own points (PDF points) are
//! `layout = slot.min + p * scale[page]`.
//!
//! Other modules see the pages through [`PageMap`] and draw and take input
//! on top of them through [`Overlay`].

use std::ops::Range;
use std::sync::Arc;

use rust_glass::context::{Pinch, PinchPhase};
use rust_glass::geometry::lerp;
use rust_glass::motion::{self, fluid};
use rust_glass::prelude::*;
use rust_glass::widgets::press::{LONG_PRESS, TOUCH_SLOP, rubber_band};

use super::source::{TileKey, TileSource};
use super::tiles::{self, Tiles};

/// How pages are laid out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Mode {
    /// One column, scrolling down.
    #[default]
    Continuous,
    /// One page at a time, sideways, each fitted whole.
    Single,
    /// Two columns, an open book.
    TwoPages,
}

/// Zoom 1 is the page fitting the width. Continuous pages zoom out to this.
pub const MIN_ZOOM: f32 = 0.25;
pub const MAX_ZOOM: f32 = 10.0;
/// One step of the zoom buttons and ctrl + / -.
pub const ZOOM_STEP: f32 = 0.25;
/// A pinch let go between this and 1 settles on 1 (fit width).
const SNAP_TO_FIT: f32 = 0.9;
/// A second tap within this many seconds is a double tap; a single tap waits
/// this long before it counts.
const DOUBLE_TAP: f64 = 0.28;
/// How far apart the taps of a double tap may be, in points.
const DOUBLE_TAP_SLOP: f32 = 40.0;
/// A throw slows down as `exp(-FRICTION * t)`, as the library's lists do.
const FRICTION: f32 = 2.0;
/// Past an edge it stops quickly, then springs back.
const FRICTION_PAST_END: f32 = 24.0;
/// A sideways throw faster than this (points per second) always turns a
/// page in single page mode.
const SNAP_SPEED: f32 = 220.0;
/// Space between pages, in pixels (two pages and single page).
const GAP_PX: f32 = 4.0;
/// Continuous pages, as Preview's: a margin each side and the gap between
/// them, in points.
const MARGIN: f32 = 3.0;
const GAP: f32 = 7.0;

/// The colour around the pages, as Preview's grouped background.
pub fn desk(dark: bool) -> Color {
    if dark { Color::hex(0x101012) } else { Color::hex(0xF2F2F2) }
}
/// Tiles are kept up to this many bytes.
const BUDGET: usize = 160 << 20;

/// What happened on the pages this frame, for the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// A single tap no overlay took (after the double tap wait).
    Tap(Vec2),
    /// A double tap zoomed.
    DoubleTap(Vec2),
    /// A finger rested; no overlay took it.
    LongPress(Vec2),
    /// The pages moved by this much (points, positive: towards the end).
    Scrolled(Vec2),
}

/// Something drawn over the pages that may take input: the annotation tools,
/// search hits, the text selection.
pub trait Overlay {
    /// A tool is on: one finger is the overlay's (it draws, places, drags)
    /// and the pages move only with two fingers, the wheel and the
    /// scrubber.
    fn takes_touch(&self) -> bool {
        false
    }
    /// Draws over the pages, above the tiles and below the bars, and reads
    /// input. `ui` covers the canvas on its layer; what it registers comes
    /// after the canvas's own drag area, so it wins where it is.
    fn show(&mut self, ui: &mut Ui, map: &PageMap);
    /// A tap on the pages (after the double tap wait): `true` takes it, so
    /// the screen does not toggle its bars. Overlays are asked in order.
    fn tap(&mut self, _map: &PageMap, _at: Vec2) -> bool {
        false
    }
    /// A drag with the mouse's main button from `from`, now at `to`, while no
    /// tool is on: `true` takes it (selecting text), so the pages stay put.
    fn drag_select(&mut self, _map: &PageMap, _from: Vec2, _to: Vec2) -> bool {
        false
    }
    /// A finger held on a word stays with the selection until lift.
    fn extend_hold(&mut self, _map: &PageMap, _origin: Vec2, _at: Vec2, _held: bool) {}
    /// A long press on the pages: `true` takes it.
    fn long_press(&mut self, _map: &PageMap, _at: Vec2) -> bool {
        false
    }
}

/// Where the pages are on screen, this frame. Positions are screen points;
/// page points are PDF points from the page's top left, y down.
#[derive(Clone, Copy)]
pub struct PageMap<'a> {
    area: Rect,
    zoom: f32,
    scroll: Vec2,
    slots: &'a [Rect],
    scales: &'a [f32],
    sizes: &'a [Vec2],
    visible: (usize, usize),
    current: usize,
    /// The page images drawn this frame: page, where on screen, the image.
    drawn: &'a [(usize, Rect, ImageId)],
}

impl<'a> PageMap<'a> {
    /// Multiplies `color` into the page's pixels inside `r` (screen points),
    /// as Compose's `BlendMode.Multiply`: the page images under `r` are drawn
    /// again there, tinted. White paper takes the colour, black ink stays
    /// black. Read aloud marks its paragraph and word this way.
    pub fn multiply(&self, p: &mut rust_glass::Painter, page: usize, r: Rect, color: Color) {
        for (pg, at, img) in self.drawn {
            if *pg != page {
                continue;
            }
            let part = at.intersect(r);
            if !part.is_positive() {
                continue;
            }
            let size = at.size();
            let f = |v: Vec2| vec2((v.x - at.min.x) / size.x.max(1e-6), (v.y - at.min.y) / size.y.max(1e-6));
            let uv = Rect { min: f(part.min), max: f(part.max) };
            p.image(part, 0.0, *img, uv, color);
        }
    }

    /// The canvas on screen.
    pub fn area(&self) -> Rect {
        self.area
    }
    pub fn page_count(&self) -> usize {
        self.slots.len()
    }
    /// The pages at least partly on screen.
    pub fn visible(&self) -> Range<usize> {
        self.visible.0..self.visible.1
    }
    /// The page being read: under a third of the height (continuous), or
    /// the one in the middle (single page).
    pub fn current_page(&self) -> usize {
        self.current
    }
    /// The zoom, 1 being fit to width.
    pub fn zoom(&self) -> f32 {
        self.zoom
    }
    /// A page's size in PDF points.
    pub fn page_size(&self, page: usize) -> Vec2 {
        self.sizes.get(page).copied().unwrap_or(Vec2::ZERO)
    }
    /// Screen points per PDF point on `page`.
    pub fn scale(&self, page: usize) -> f32 {
        self.scales.get(page).copied().unwrap_or(1.0) * self.zoom
    }
    /// The page on screen.
    pub fn page_rect(&self, page: usize) -> Rect {
        let Some(s) = self.slots.get(page) else { return Rect::NOTHING };
        Rect { min: self.layout_to_screen(s.min), max: self.layout_to_screen(s.max) }
    }
    /// A point of `page` on screen.
    pub fn to_screen(&self, page: usize, p: Vec2) -> Vec2 {
        let Some(s) = self.slots.get(page) else { return Vec2::ZERO };
        self.layout_to_screen(s.min + p * self.scales[page])
    }
    /// A rectangle of `page` on screen.
    pub fn rect_to_screen(&self, page: usize, r: Rect) -> Rect {
        Rect { min: self.to_screen(page, r.min), max: self.to_screen(page, r.max) }
    }
    /// The point of `page` under a screen point (outside the page too).
    pub fn to_page(&self, page: usize, screen: Vec2) -> Vec2 {
        let Some(s) = self.slots.get(page) else { return Vec2::ZERO };
        (self.screen_to_layout(screen) - s.min) / self.scales[page].max(1e-6)
    }
    /// The page under a screen point, and the point on it.
    pub fn hit(&self, screen: Vec2) -> Option<(usize, Vec2)> {
        let page = self.visible().find(|&i| self.page_rect(i).contains(screen))?;
        Some((page, self.to_page(page, screen)))
    }
    /// The visible page nearest to a screen point, and the point on it
    /// clamped to the page: for a drag that leaves the page.
    pub fn nearest(&self, screen: Vec2) -> Option<(usize, Vec2)> {
        let page = self.visible().min_by(|&a, &b| {
            let d = |i: usize| {
                let r = self.page_rect(i);
                let c = screen.max(r.min).min(r.max);
                (c - screen).length()
            };
            d(a).total_cmp(&d(b))
        })?;
        let size = self.page_size(page);
        Some((page, self.to_page(page, screen).max(Vec2::ZERO).min(size)))
    }
    fn layout_to_screen(&self, l: Vec2) -> Vec2 {
        self.area.min + l * self.zoom - self.scroll
    }
    fn screen_to_layout(&self, s: Vec2) -> Vec2 {
        (s - self.area.min + self.scroll) / self.zoom
    }
}

/// A spring at `value` already moving at `velocity`.
fn spring_at(value: f32, velocity: f32) -> Spring {
    let mut s = Spring::new(value);
    s.velocity = velocity;
    s
}

fn get(v: Vec2, axis: usize) -> f32 {
    if axis == 0 { v.x } else { v.y }
}

fn put(v: &mut Vec2, axis: usize, value: f32) {
    if axis == 0 {
        v.x = value;
    } else {
        v.y = value;
    }
}

fn mul(a: Vec2, b: Vec2) -> Vec2 {
    vec2(a.x * b.x, a.y * b.y)
}

fn div(a: Vec2, b: Vec2) -> Vec2 {
    vec2(a.x / b.x, a.y / b.y)
}

/// A finger on the pages.
struct Press {
    origin: Vec2,
    last: Vec2,
    time: f64,
    dragging: bool,
    /// The second press of a double tap: a drag zooms.
    double: bool,
    /// A long press fired.
    long: bool,
    /// It stopped a throw: no tap.
    caught: bool,
    /// The scroll the finger asks for, past the edges too.
    raw: Vec2,
    samples: Vec<(f64, Vec2)>,
}

/// How one axis moves on its own.
#[derive(Clone, Copy, Debug)]
enum Glide {
    Rest,
    /// Thrown at this speed (points per second, in scroll).
    Throw(f32),
    /// Springing to a place: back inside an edge, or onto a page.
    Back(Spring, f32),
}

/// A zoom to a place: a double tap, the end of a pinch, the buttons.
#[derive(Clone, Copy, Debug)]
struct ZoomTo {
    start: f64,
    from: (f32, Vec2),
    to: (f32, Vec2),
}

/// The pages and how they are seen.
pub struct Canvas {
    mode: Mode,
    sizes: Vec<Vec2>,
    generation: u64,
    /// Layout: each page's place, its scale (layout points per PDF point),
    /// the whole size.
    slots: Vec<Rect>,
    scales: Vec<f32>,
    content: Vec2,
    view: Vec2,
    pads: (f32, f32),
    laid_out: Option<(Vec2, Mode, (f32, f32), usize, u32)>,
    zoom: f32,
    scroll: Vec2,
    /// Where a mouse selection drag began, while it lasts.
    selecting: Option<Vec2>,
    press: Option<Press>,
    glide: [Glide; 2],
    zoom_to: Option<ZoomTo>,
    /// The zoom the fingers ask for while pinching, past the limits too,
    /// and the zoom when they began.
    pinch_zoom: Option<f32>,
    /// The pinch is two fingers, not ctrl and the wheel.
    pinch_touch: bool,
    pinch_from: f32,
    /// Something slides beside the pages and resizes them each frame.
    resizing: bool,
    pending_tap: Option<(f64, Vec2)>,
    pending_page: Option<usize>,
    events: Vec<Event>,
    tiles: Tiles,
    detail: Vec<TileKey>,
    last_view: (f32, Vec2),
    moved_at: f64,
    origin: Vec2,
    area: Rect,
    night: bool,
    waker_set: bool,
    /// The page images drawn this frame ([`PageMap::multiply`]).
    drawn: Vec<(usize, Rect, ImageId)>,
}

impl Default for Canvas {
    fn default() -> Self {
        Self::new()
    }
}

impl Canvas {
    pub fn new() -> Self {
        Self {
            mode: Mode::Continuous,
            sizes: Vec::new(),
            generation: 0,
            slots: Vec::new(),
            scales: Vec::new(),
            content: Vec2::ZERO,
            view: Vec2::ZERO,
            pads: (0.0, 0.0),
            laid_out: None,
            zoom: 1.0,
            scroll: Vec2::ZERO,
            selecting: None,
            press: None,
            glide: [Glide::Rest; 2],
            zoom_to: None,
            pinch_zoom: None,
            pinch_touch: false,
            pinch_from: 1.0,
            resizing: false,
            pending_tap: None,
            pending_page: None,
            events: Vec::new(),
            tiles: Tiles::new(BUDGET),
            detail: Vec::new(),
            last_view: (1.0, Vec2::ZERO),
            moved_at: f64::NEG_INFINITY,
            origin: Vec2::ZERO,
            area: Rect::NOTHING,
            night: false,
            waker_set: false,
            drawn: Vec::new(),
        }
    }

    // ------------------------------------------------------------ settings

    /// The document's pages, sizes in PDF points. A new `generation` (an
    /// edit) draws them again; the old pixels stand in meanwhile.
    pub fn set_pages(&mut self, sizes: &[Vec2], generation: u64) {
        if self.sizes != sizes {
            self.sizes.clear();
            self.sizes.extend_from_slice(sizes);
            self.laid_out = None;
        }
        self.generation = generation;
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// Switches the layout, keeping the page; zoom goes back to 1.
    pub fn set_mode(&mut self, mode: Mode) {
        if mode != self.mode {
            let page = self.current_page();
            self.mode = mode;
            self.laid_out = None;
            self.zoom = 1.0;
            self.stop();
            self.pending_page = Some(page);
        }
    }

    /// Night Mode: pages drawn inverted.
    pub fn set_night(&mut self, ctx: &mut Context, night: bool) {
        if self.night != night {
            self.night = night;
            self.tiles.set_night(ctx, night);
            // The gap between pages changes with it.
            self.laid_out = None;
        }
    }

    pub fn night(&self) -> bool {
        self.night
    }

    /// While something slides beside the pages (the thumbnail sidebar) and
    /// resizes them every frame: no new tiles are asked for, the ones held
    /// stretch, and the sharp ones come once it rests; zoomed in, the pages
    /// keep their size rather than their share of the width.
    pub fn set_resizing(&mut self, on: bool) {
        self.resizing = on;
    }

    /// While two fingers pinch, how much they have zoomed since they began.
    pub fn pinch_growth(&self) -> Option<f32> {
        self.pinch_zoom.filter(|_| self.pinch_touch).map(|_| self.zoom / self.pinch_from.max(1e-3))
    }

    // ------------------------------------------------------------ reading

    pub fn page_count(&self) -> usize {
        self.sizes.len()
    }

    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    /// When the pages last moved (scroll or zoom), in `ctx.time` seconds.
    /// The picture of `page` drawn this frame, if it is on screen.
    pub fn image_of(&self, page: usize) -> Option<ImageId> {
        self.drawn.iter().find(|d| d.0 == page).map(|d| d.2)
    }

    pub fn moved_at(&self) -> f64 {
        self.moved_at
    }

    /// Something moves on its own (a throw, a spring, a zoom) or a finger
    /// holds the pages.
    pub fn is_moving(&self) -> bool {
        self.zoom_to.is_some()
            || self.pinch_zoom.is_some()
            || self.glide.iter().any(|g| !matches!(g, Glide::Rest))
            || self.press.as_ref().is_some_and(|p| p.dragging)
    }

    /// Tiles asked for and not arrived.
    pub fn pending_tiles(&self) -> usize {
        self.tiles.pending()
    }

    /// Bytes of page images held.
    pub fn tile_bytes(&self) -> usize {
        self.tiles.bytes()
    }

    /// What happened since the last call.
    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    /// The page being read.
    pub fn current_page(&self) -> usize {
        if let Some(p) = self.pending_page {
            return p;
        }
        let n = self.slots.len();
        if n == 0 {
            return 0;
        }
        match self.mode {
            Mode::Single => {
                let w = self.view.x.max(1.0) * self.zoom;
                (((self.scroll.x + self.view.x * 0.5) / w).floor().max(0.0) as usize).min(n - 1)
            }
            Mode::Continuous | Mode::TwoPages => {
                let y = (self.scroll.y + self.view.y * 0.33) / self.zoom;
                let i = self.slots.partition_point(|s| s.max.y < y);
                i.min(n - 1)
            }
        }
    }

    /// The view is at the very start of the document (the bars always show
    /// there).
    pub fn at_start(&self) -> bool {
        let a = self.main_axis();
        get(self.scroll, a) <= self.bounds(a, self.zoom).0 + 8.0
    }

    /// How far down (or along) the document the view is, 0 to 1.
    pub fn progress(&self) -> f32 {
        let a = self.main_axis();
        let (lo, hi) = self.bounds(a, self.zoom);
        if hi - lo < 1.0 { 0.0 } else { ((get(self.scroll, a) - lo) / (hi - lo)).clamp(0.0, 1.0) }
    }

    /// Puts the view at `progress` (0 to 1) of the document, for a scrubber.
    pub fn set_progress(&mut self, progress: f32) {
        self.stop();
        let a = self.main_axis();
        let (lo, hi) = self.bounds(a, self.zoom);
        put(&mut self.scroll, a, lerp(lo, hi, progress.clamp(0.0, 1.0)));
        if self.mode == Mode::Single {
            // A page, not between two.
            let page = (progress * (self.slots.len().max(1) - 1) as f32).round() as usize;
            self.go_to_page(page);
        }
    }

    /// The map of this frame, for drawing and hit tests outside `show`.
    pub fn map(&self) -> PageMap<'_> {
        let visible = self.visible();
        PageMap {
            area: self.area,
            zoom: self.zoom,
            scroll: self.scroll,
            slots: &self.slots,
            scales: &self.scales,
            sizes: &self.sizes,
            visible: (visible.start, visible.end),
            current: self.current_page(),
            drawn: &self.drawn,
        }
    }

    // ------------------------------------------------------------ moving

    /// Jumps to a page: its top just under the top padding (continuous), or
    /// the page itself (single page).
    pub fn go_to_page(&mut self, page: usize) {
        if self.laid_out.is_none() || self.slots.is_empty() {
            self.pending_page = Some(page);
            return;
        }
        self.stop();
        let page = page.min(self.slots.len() - 1);
        match self.mode {
            Mode::Single => {
                self.zoom = 1.0;
                self.scroll = vec2(self.slots_x(page), self.bounds(1, 1.0).0);
            }
            Mode::Continuous | Mode::TwoPages => {
                self.scroll.y = self.slots[page].min.y * self.zoom - self.pads.0 * self.zoom.min(1.0);
            }
        }
        self.clamp_now();
    }

    /// Puts the point `at` (PDF points) of `page` `from_top` points below the
    /// top of the canvas (a comment picked in a list, a link's target).
    pub fn go_to_point(&mut self, page: usize, at: Vec2, from_top: f32) {
        if self.laid_out.is_none() || self.slots.is_empty() {
            self.pending_page = Some(page);
            return;
        }
        let page = page.min(self.slots.len() - 1);
        if self.mode == Mode::Single {
            self.go_to_page(page);
            return;
        }
        self.stop();
        let l = self.slots[page].min + at * self.scales[page];
        self.scroll.y = l.y * self.zoom - from_top;
        if self.zoom > 1.0 {
            self.scroll.x = l.x * self.zoom - self.view.x * 0.5;
        }
        self.clamp_now();
    }

    /// Turns one page forward (+1) or back (-1) in single page mode, on a
    /// spring.
    pub fn turn_page(&mut self, dir: i32) {
        if self.slots.is_empty() {
            return;
        }
        let page = (self.current_page() as i32 + dir).clamp(0, self.slots.len() as i32 - 1) as usize;
        if self.mode != Mode::Single {
            self.go_to_page(page);
            return;
        }
        self.zoom_to = None;
        let x = self.slots_x(page);
        self.glide[0] = Glide::Back(Spring::new(self.scroll.x), x);
    }

    /// Zooms by one step (`dir` +1 in, -1 out) about the middle, animated.
    pub fn zoom_step(&mut self, ctx: &Context, dir: i32) {
        let z1 = (self.zoom + ZOOM_STEP * dir as f32).clamp(self.min_zoom(), MAX_ZOOM);
        self.animate_zoom(ctx, z1, self.view * 0.5);
    }

    /// Restore the layout, show PDF points at display scale, or fit this page to the viewport.
    pub(super) fn preset(&mut self, ctx: &Context, key: char) {
        let page = self.current_page();
        let Some(slot) = self.slots.get(page) else { return };
        let target = match key {
            '0' => 1.0,
            '1' => {
                // Desktop logical pixels use 96 dpi. Android reports the physical density.
                let dpi = std::env::var("ARTEFACT_XDPI").ok().and_then(|s| s.parse::<f32>().ok())
                    .filter(|d| d.is_finite() && *d > 0.0)
                    .map_or(96.0, |d| d / ctx.pixels_per_point);
                dpi / (72.0 * self.scales[page])
            }
            '2' => self.view.x / slot.width(),
            _ => return,
        };
        self.animate_zoom(ctx, target.clamp(self.min_zoom(), MAX_ZOOM), self.view * 0.5);
    }

    /// Moves the view by a share of its size (the arrow keys).
    pub fn scroll_by(&mut self, share: Vec2) {
        self.stop();
        let by = mul(share, self.view);
        self.scroll = self.clamp_scroll(self.scroll + by, self.zoom);
    }

    /// Stops every motion where it is.
    pub fn stop(&mut self) {
        self.glide = [Glide::Rest; 2];
        self.zoom_to = None;
    }

    // ------------------------------------------------------------ geometry

    fn main_axis(&self) -> usize {
        if self.mode == Mode::Single { 0 } else { 1 }
    }

    fn min_zoom(&self) -> f32 {
        if self.mode == Mode::Single { 1.0 } else { MIN_ZOOM }
    }

    /// The left of a page's slot in scroll (single page, zoom 1).
    fn slots_x(&self, page: usize) -> f32 {
        page as f32 * self.view.x
    }

    /// The scroll range of an axis at `zoom`: centered when the content is
    /// smaller than the view.
    fn bounds(&self, axis: usize, zoom: f32) -> (f32, f32) {
        let c = get(self.content, axis) * zoom;
        let v = get(self.view, axis);
        if c <= v { ((c - v) * 0.5, (c - v) * 0.5) } else { (0.0, c - v) }
    }

    /// An axis the content fits in: it does not move.
    fn locked(&self, axis: usize) -> bool {
        let (lo, hi) = self.bounds(axis, self.zoom);
        hi - lo < 0.5
    }

    fn clamp_scroll(&self, s: Vec2, zoom: f32) -> Vec2 {
        let (x0, x1) = self.bounds(0, zoom);
        let (y0, y1) = self.bounds(1, zoom);
        vec2(s.x.clamp(x0, x1), s.y.clamp(y0, y1))
    }

    fn clamp_now(&mut self) {
        self.scroll = self.clamp_scroll(self.scroll, self.zoom);
    }

    /// The scroll for a finger that asks for `raw`: past an edge it gives
    /// less and less.
    fn rubberize(&self, raw: Vec2) -> Vec2 {
        let mut out = raw;
        for a in 0..2 {
            let (lo, hi) = self.bounds(a, self.zoom);
            if self.locked(a) {
                put(&mut out, a, lo);
                continue;
            }
            let inside = get(raw, a).clamp(lo, hi);
            put(&mut out, a, inside + rubber_band(get(raw, a) - inside, get(self.view, a) * 0.3));
        }
        out
    }

    /// Lays the pages out for a view of `view` points, `gap` apart.
    fn layout(&mut self, gap: f32) {
        let n = self.sizes.len();
        self.slots.clear();
        self.scales.clear();
        let (top, bottom) = self.pads;
        let v = self.view;
        match self.mode {
            Mode::Continuous => {
                let widest = self.sizes.iter().map(|s| s.x).fold(1.0, f32::max);
                let s = (v.x - 2.0 * MARGIN).max(1.0) / widest;
                let mut y = top;
                for size in &self.sizes {
                    let w = size.x * s;
                    let r = Rect::from_min_size(vec2((v.x - w) * 0.5, y), *size * s);
                    y = r.max.y + gap;
                    self.slots.push(r);
                    self.scales.push(s);
                }
                self.content = vec2(v.x, y - gap + bottom);
            }
            Mode::TwoPages => {
                let col = (v.x - gap) * 0.5;
                let widest = self.sizes.iter().map(|s| s.x).fold(1.0, f32::max);
                let s = col / widest;
                let mut y = top;
                for pair in self.sizes.chunks(2) {
                    let h = pair.iter().map(|p| p.y * s).fold(0.0, f32::max);
                    for (k, size) in pair.iter().enumerate() {
                        let w = size.x * s;
                        // The left page hugs the spine from the left, the right from the right.
                        let x = if k == 0 { col - w } else { col + gap };
                        let x = if pair.len() == 1 { (v.x - w) * 0.5 } else { x };
                        self.slots.push(Rect::from_min_size(vec2(x, y + (h - size.y * s) * 0.5), *size * s));
                        self.scales.push(s);
                    }
                    y += h + gap;
                }
                self.content = vec2(v.x, y - gap + bottom);
            }
            Mode::Single => {
                let room = vec2(v.x, (v.y - top - bottom).max(1.0));
                // A wide window fits pages by width and scrolls down them.
                let by_width = v.x > v.y * 1.15;
                let mut tallest: f32 = 0.0;
                for (i, size) in self.sizes.iter().enumerate() {
                    let s = if by_width { room.x / size.x } else { (room.x / size.x).min(room.y / size.y) };
                    let d = *size * s;
                    let y = if by_width { top } else { top + (room.y - d.y) * 0.5 };
                    self.slots.push(Rect::from_min_size(vec2(i as f32 * v.x + (v.x - d.x) * 0.5, y), d));
                    self.scales.push(s);
                    tallest = tallest.max(d.y);
                }
                let h = if by_width { top + tallest + bottom } else { v.y };
                self.content = vec2(n as f32 * v.x, h);
            }
        }
    }

    /// The page under a third of the height and where in it, as fractions:
    /// what a new layout keeps in place.
    fn anchor(&self) -> Option<(usize, Vec2)> {
        if self.slots.is_empty() {
            return None;
        }
        let page = self.current_page();
        let s = self.slots[page];
        let at = (self.scroll + vec2(self.view.x * 0.5, 0.0)) / self.zoom;
        Some((page, div(at - s.min, s.size().max(Vec2::splat(1.0)))))
    }

    fn relayout(&mut self, ctx: &Context, area: Rect, pads: (f32, f32)) {
        let key = (area.size(), self.mode, pads, self.sizes.len(), ctx.pixels_per_point.to_bits());
        if self.laid_out == Some(key) {
            return;
        }
        let anchor = if self.laid_out.is_some() { self.anchor() } else { None };
        let old_mode = self.laid_out.map(|k| k.1);
        let old_fit = self.scales.first().copied();
        self.view = area.size();
        self.pads = pads;
        // Gaps are whole pixels: 4, or 3 on Night Mode's dark paper.
        let ppp = ctx.pixels_per_point.max(0.5);
        let px = match self.mode {
            Mode::Continuous => (GAP * ppp).round(),
            _ if self.night => GAP_PX - 1.0,
            _ => GAP_PX,
        };
        self.layout(px / ppp);
        self.laid_out = Some(key);
        if self.mode == Mode::Single {
            self.zoom = 1.0;
        }
        // Resized by a sidebar while zoomed in: the pages keep their size,
        // down to fitting the width.
        if let (true, Some(old), Some(&new)) = (self.resizing, old_fit, self.scales.first())
            && old_mode == Some(self.mode)
            && self.mode != Mode::Single
            && self.zoom > 1.001
        {
            let z = (self.zoom * old / new.max(1e-6)).max(1.0);
            if let Some(p) = &mut self.pinch_zoom {
                *p *= z / self.zoom;
            }
            self.zoom = z;
        }
        self.stop();
        if let Some(page) = self.pending_page.take() {
            self.go_to_page(page);
        } else if let Some((page, f)) = anchor
            && old_mode == Some(self.mode)
        {
            if self.mode == Mode::Single {
                self.go_to_page(page);
            } else {
                let s = self.slots[page];
                let l = s.min + mul(f, s.size());
                self.scroll = vec2(l.x * self.zoom - self.view.x * 0.5, l.y * self.zoom);
            }
        } else {
            self.scroll = vec2(0.0, 0.0);
        }
        self.clamp_now();
        self.last_view = (self.zoom, self.scroll);
    }

    /// The pages on screen.
    fn visible(&self) -> Range<usize> {
        if self.slots.is_empty() || self.laid_out.is_none() {
            return 0..0;
        }
        let z = self.zoom;
        match self.mode {
            Mode::Single => {
                let (x0, x1) = (self.scroll.x / z, (self.scroll.x + self.view.x) / z);
                let a = self.slots.partition_point(|s| s.max.x <= x0);
                let b = self.slots.partition_point(|s| s.min.x < x1);
                a..b.max(a)
            }
            Mode::Continuous | Mode::TwoPages => {
                let (y0, y1) = (self.scroll.y / z, (self.scroll.y + self.view.y) / z);
                let a = self.slots.partition_point(|s| s.max.y <= y0);
                let b = self.slots.partition_point(|s| s.min.y < y1);
                // A two-page row starts with its left page.
                let a = if self.mode == Mode::TwoPages { a - a % 2 } else { a };
                a..b.max(a)
            }
        }
    }

    // ------------------------------------------------------------ zooming

    /// The zoom shown for a pinch that asks for `raw`: past a limit it gives
    /// less and less.
    fn soft_zoom(&self, raw: f32) -> f32 {
        let (lo, hi) = (self.min_zoom(), MAX_ZOOM);
        if raw > hi {
            hi * rubber_band((raw / hi).ln(), 0.4).exp()
        } else if raw < lo {
            lo * rubber_band((raw / lo).ln(), 0.4).exp()
        } else {
            raw
        }
    }

    /// Zooms to `z1` keeping the point at `focus` (relative to the canvas)
    /// where it is, then within the edges, animated.
    fn animate_zoom(&mut self, ctx: &Context, z1: f32, focus: Vec2) {
        let (z0, s0) = (self.zoom, self.scroll);
        let l = (focus + s0) / z0;
        let mut s1 = self.clamp_scroll(l * z1 - focus, z1);
        if self.mode == Mode::Single && z1 <= 1.01 {
            s1.x = self.slots_x(self.current_page());
        }
        self.glide = [Glide::Rest; 2];
        if (z1 - z0).abs() < 1e-4 && (s1 - s0).length() < 0.25 {
            self.zoom = z1;
            self.scroll = s1;
            self.zoom_to = None;
            return;
        }
        self.zoom_to = Some(ZoomTo { start: ctx.time, from: (z0, s0), to: (z1, s1) });
    }

    /// Follows one frame of two fingers.
    fn follow_pinch(&mut self, ctx: &Context, p: &Pinch) {
        self.pinch_touch = p.touch;
        if self.pinch_zoom.is_none() {
            self.stop();
            self.pending_tap = None;
            self.pinch_zoom = Some(self.zoom);
            self.pinch_from = self.zoom;
        }
        let raw = self.pinch_zoom.unwrap_or(self.zoom) * p.scale_delta;
        self.pinch_zoom = Some(raw);
        let z1 = self.soft_zoom(raw);
        let c = p.center - self.origin;
        let l = (c + self.scroll) / self.zoom;
        let c1 = c + p.pan_delta;
        self.scroll = l * z1 - c1;
        self.zoom = z1;
        if p.phase == PinchPhase::Ended {
            self.pinch_zoom = None;
            let mut target = self.zoom.clamp(self.min_zoom(), MAX_ZOOM);
            let fit_mode = self.mode != Mode::Single;
            if fit_mode && (SNAP_TO_FIT..1.0).contains(&target) {
                target = 1.0;
            }
            if self.mode == Mode::Single && target <= 1.01 {
                target = 1.0;
            }
            self.animate_zoom(ctx, target, c1);
        }
    }

    /// A double tap: to fit, to 2.5, and back.
    fn double_tap(&mut self, ctx: &Context, at: Vec2) {
        let z = self.zoom;
        let target = if z < 0.99 {
            1.0
        } else if z < 1.6 {
            2.5
        } else {
            1.0
        };
        self.animate_zoom(ctx, target, at - self.origin);
    }

    // ------------------------------------------------------------ fingers

    /// A mouse drag that an overlay takes as a selection (a finger pans).
    /// `true` while it has the pointer.
    fn follow_mouse_select(&mut self, ctx: &mut Context, r: &Response, overlays: &mut [&mut dyn Overlay]) -> bool {
        if ctx.input.touch {
            self.selecting = None;
            return false;
        }
        let at = r.pointer.or(ctx.input.pointer);
        let from = match (self.selecting, &self.press) {
            (Some(from), _) if !r.pressed => Some(from),
            (_, Some(p)) if !r.pressed && !p.dragging && !p.long && !p.double && r.held => {
                at.filter(|a| (*a - p.origin).length() > TOUCH_SLOP).map(|_| p.origin)
            }
            _ => None,
        };
        let (Some(from), Some(to)) = (from, at) else {
            self.selecting = None;
            return false;
        };
        let map = self.map();
        if !overlays.iter_mut().any(|o| o.drag_select(&map, from, to)) {
            self.selecting = None;
            return false;
        }
        self.press = None;
        self.pending_tap = None;
        self.selecting = (r.held && !r.released).then_some(from);
        true
    }

    fn follow_press(&mut self, ctx: &mut Context, r: &Response) -> Option<Event> {
        let now = ctx.time;
        let mut out = None;
        if r.pressed {
            let at = r.pointer.unwrap_or(r.rect.center());
            let caught = self.glide.iter().any(|g| matches!(g, Glide::Throw(v) if v.abs() > 120.0));
            self.stop();
            let double = self
                .pending_tap
                .take_if(|(t, p)| now - *t < DOUBLE_TAP && (*p - at).length() < DOUBLE_TAP_SLOP)
                .is_some();
            self.press = Some(Press {
                origin: at,
                last: at,
                time: now,
                dragging: false,
                double,
                long: false,
                caught,
                raw: self.scroll,
                samples: vec![(now, at)],
            });
        }
        let view_h = self.view.y.max(1.0);
        let Some(press) = &mut self.press else { return None };
        let at = r.pointer.or(ctx.input.pointer).unwrap_or(press.last);
        let mut moved = Vec2::ZERO;
        if r.held || r.released {
            if !press.dragging && !press.long && (at - press.origin).length() > TOUCH_SLOP {
                press.dragging = true;
                self.pending_tap = None;
                moved = at - press.origin;
            } else if press.dragging {
                moved = at - press.last;
            }
            press.samples.push((now, at));
            press.samples.retain(|(t, _)| now - t < 0.1);
            press.last = at;
            if !press.dragging && !press.long && !press.double && !press.caught {
                let held = now - press.time;
                if held >= LONG_PRESS {
                    press.long = true;
                    out = Some(Event::LongPress(press.origin));
                } else {
                    ctx.request_repaint_after(std::time::Duration::from_secs_f64(LONG_PRESS - held + 0.001));
                }
            }
        }
        let (dragging, double, origin) = (press.dragging, press.double, press.origin);
        if dragging && moved != Vec2::ZERO {
            if double {
                // A double tap held and dragged: down zooms in.
                let f = (moved.y * 5.0 / view_h).exp();
                let z1 = (self.zoom * f).clamp(self.min_zoom(), MAX_ZOOM);
                let c = origin - self.origin;
                let l = (c + self.scroll) / self.zoom;
                self.scroll = l * z1 - c;
                self.zoom = z1;
            } else {
                let mut raw = self.press.as_ref().map_or(self.scroll, |p| p.raw);
                raw -= moved;
                if let Some(p) = &mut self.press {
                    p.raw = raw;
                }
                self.scroll = self.rubberize(raw);
            }
        }
        if r.released || (!r.held && !r.pressed) {
            let press = self.press.take().expect("checked");
            if press.dragging && !press.double {
                let (t0, p0) = press.samples[0];
                let (t1, p1) = press.samples[press.samples.len() - 1];
                let v = if t1 - t0 > 0.005 { (p1 - p0) / (t1 - t0) as f32 } else { Vec2::ZERO };
                self.throw(-v);
            } else if press.dragging {
                let z = self.zoom;
                self.animate_zoom(ctx, z, self.view * 0.5);
            } else if press.double {
                self.double_tap(ctx, press.origin);
                out = Some(Event::DoubleTap(press.origin));
            } else if !press.long && !press.caught {
                self.pending_tap = Some((now, press.origin));
            }
        }
        out
    }

    /// The finger let go at `v` (scroll points per second).
    fn throw(&mut self, v: Vec2) {
        let v = vec2(v.x.clamp(-8000.0, 8000.0), v.y.clamp(-8000.0, 8000.0));
        for a in 0..2 {
            if self.locked(a) {
                self.glide[a] = Glide::Rest;
                let lo = self.bounds(a, self.zoom).0;
                put(&mut self.scroll, a, lo);
                continue;
            }
            if a == 0 && self.mode == Mode::Single && self.zoom <= 1.01 {
                let page = (self.scroll.x / self.view.x.max(1.0)).floor() as i32;
                let frac = self.scroll.x / self.view.x.max(1.0) - page as f32;
                let target = if v.x > SNAP_SPEED {
                    page + 1
                } else if v.x < -SNAP_SPEED {
                    page
                } else {
                    page + (frac > 0.5) as i32
                };
                let target = target.clamp(0, self.slots.len() as i32 - 1) as usize;
                self.glide[0] = Glide::Back(spring_at(self.scroll.x, v.x), self.slots_x(target));
                continue;
            }
            let (lo, hi) = self.bounds(a, self.zoom);
            let s = get(self.scroll, a);
            self.glide[a] = if s < lo || s > hi {
                Glide::Back(spring_at(s, get(v, a)), s.clamp(lo, hi))
            } else if get(v, a).abs() > 30.0 {
                Glide::Throw(get(v, a))
            } else {
                Glide::Rest
            };
        }
    }

    /// Runs the motions one frame. Returns `true` while something moves.
    fn step(&mut self, ctx: &Context) -> bool {
        let dt = ctx.dt.min(0.05);
        let mut moving = false;
        if let Some(z) = self.zoom_to {
            let e = if ctx.theme.reduce_motion {
                1.0
            } else {
                motion::tween(
                    (ctx.time - z.start) as f32,
                    fluid::QUICK,
                    ctx.theme.motion_duration,
                    &Curve::STANDARD,
                )
            };
            let ((z0, s0), (z1, s1)) = (z.from, z.to);
            let zoom = (lerp(z0.ln(), z1.ln(), e)).exp();
            self.scroll = if (z1 - z0).abs() > 1e-4 {
                let l = (s1 - s0) / (z1 - z0);
                let f = l * z0 - s0;
                l * zoom - f
            } else {
                s0.lerp(s1, e)
            };
            self.zoom = zoom;
            if e >= 1.0 {
                self.zoom = z1;
                self.scroll = s1;
                self.zoom_to = None;
            } else {
                moving = true;
            }
        }
        let tuning = ctx.tuning(fluid::follow());
        for a in 0..2 {
            let (lo, hi) = self.bounds(a, self.zoom);
            match self.glide[a] {
                Glide::Rest => {}
                Glide::Throw(v) => {
                    let s = get(self.scroll, a) + v * dt;
                    let out = s < lo || s > hi;
                    let v = v * (-dt * if out { FRICTION_PAST_END } else { FRICTION }).exp();
                    put(&mut self.scroll, a, s);
                    self.glide[a] = if out && v.abs() < 90.0 {
                        Glide::Back(spring_at(s, v), s.clamp(lo, hi))
                    } else if !out && v.abs() < 8.0 {
                        Glide::Rest
                    } else {
                        Glide::Throw(v)
                    };
                    moving = true;
                }
                Glide::Back(mut spring, target) => {
                    let going = spring.step_within(target, tuning, dt, 0.05);
                    put(&mut self.scroll, a, spring.value);
                    self.glide[a] = if going { Glide::Back(spring, target) } else { Glide::Rest };
                    moving |= going;
                }
            }
        }
        moving
    }

    // ------------------------------------------------------------ the frame

    /// Draws the pages into `area` (the canvas, usually the whole screen)
    /// and follows the fingers. `pads` keep the first page's top and the
    /// last page's bottom clear of bars (top, bottom). Overlays draw on top,
    /// in order.
    pub fn show(
        &mut self,
        ctx: &mut Context,
        area: Rect,
        pads: (f32, f32),
        source: &mut dyn TileSource,
        overlays: &mut [&mut dyn Overlay],
    ) {
        if !self.waker_set {
            if let Some(w) = ctx.waker() {
                source.set_waker(Arc::new(move || w.wake()));
            }
            self.waker_set = true;
        }
        self.origin = area.min;
        self.area = area;
        self.relayout(ctx, area, pads);
        if self.tiles.receive(ctx, source) {
            ctx.request_repaint();
        }

        let id = Id::new("viewer canvas");
        let layer = ctx.layer(id, Order::Content);
        let mut ui = Ui::new(ctx, layer, id, area);
        // Zoomed pages stop at the sidebar instead of running over it.
        ui.clip = ui.clip.intersect(area);
        let now = ui.ctx.time;

        // Fingers, the wheel and the buttons of a mouse.
        let tool = overlays.iter().any(|o| o.takes_touch());
        let r = (!tool).then(|| ui.interact(id, area, Sense::Drag));
        let pinch = ui.pinch(id.with("pinch"), area);
        let mut event = None;
        // A zoom by ctrl and the wheel has no end of its own: it ends with
        // its last step, and settles within the limits.
        if pinch.is_none() && self.pinch_zoom.is_some() && !self.pinch_touch && !ui.ctx.pinching() {
            self.pinch_zoom = None;
            let z = self.zoom.clamp(self.min_zoom(), MAX_ZOOM);
            if (z - self.zoom).abs() > 1e-4 {
                self.animate_zoom(ui.ctx, z, self.view * 0.5);
            }
        }
        if let Some(p) = pinch {
            self.press = None;
            self.follow_pinch(ui.ctx, &p);
            ui.ctx.request_repaint();
        } else if ui.ctx.pinching() {
            self.press = None;
        } else if let Some(r) = r {
            if ui.ctx.input.touch && r.released
                && let Some(p) = self.press.as_ref().filter(|p| p.long)
            {
                for overlay in overlays.iter_mut() {
                    overlay.extend_hold(&self.map(), p.origin, r.pointer.unwrap_or(p.last), false);
                }
            }
            if !self.follow_mouse_select(ui.ctx, &r, overlays) {
                event = self.follow_press(ui.ctx, &r);
            }
        }
        if !ui.ctx.input.touch && !tool {
            let wheel = ui.scroll_wheel(id.with("wheel"), area, true, true);
            if wheel != Vec2::ZERO && self.pinch_zoom.is_none() {
                self.stop();
                self.scroll = self.clamp_scroll(self.scroll - wheel, self.zoom);
            }
        }
        if let Some((t, at)) = self.pending_tap {
            if now - t >= DOUBLE_TAP {
                self.pending_tap = None;
                event = Some(Event::Tap(at));
            } else {
                ui.ctx.request_repaint_after(std::time::Duration::from_secs_f64(
                    DOUBLE_TAP - (now - t) + 0.001,
                ));
            }
        }
        if self.step(ui.ctx) {
            ui.ctx.request_repaint();
        } else if self.press.is_none() && self.pinch_zoom.is_none() {
            self.clamp_now();
        }

        // Overlays see taps and long presses first.
        if let Some(e) = event {
            let map = self.map();
            let taken = match e {
                Event::Tap(at) => overlays.iter_mut().any(|o| o.tap(&map, at)),
                Event::LongPress(at) => overlays.iter_mut().any(|o| o.long_press(&map, at)),
                _ => false,
            };
            if !taken {
                self.events.push(e);
            }
        }

        if ui.ctx.input.touch && let Some(p) = self.press.as_ref().filter(|p| p.long) {
            for overlay in overlays.iter_mut() {
                overlay.extend_hold(&self.map(), p.origin, p.last, true);
            }
        }

        // Moved: the screen hides its bars, shows its page indicator.
        let (z0, s0) = self.last_view;
        if (self.zoom - z0).abs() > 1e-5 || (self.scroll - s0).length() > 0.01 {
            self.moved_at = now;
            if (self.zoom - z0).abs() <= 1e-5 {
                self.events.push(Event::Scrolled(self.scroll - s0));
            }
            self.last_view = (self.zoom, self.scroll);
        }

        self.draw(&mut ui);

        let map = self.map();
        for o in overlays.iter_mut() {
            o.show(&mut ui, &map);
        }
        drop(ui);
        self.tiles.finish(ctx, source);
        if self.tiles.pending() > 0 {
            // The waker brings the next frame; this is in case there is none.
            ctx.request_repaint_after(std::time::Duration::from_millis(120));
        }
    }

    /// The desk, the paper, and the pixels: the base image of each page,
    /// then the tiles of other levels still cached, then this level's.
    fn draw(&mut self, ui: &mut Ui) {
        let ppp = ui.ctx.pixels_per_point;
        let frame = ui.ctx.frame;
        let dark = ui.ctx.theme.dark;
        let area = self.area;
        let desk = desk(dark);
        let paper = if self.night { Color::BLACK } else { Color::WHITE };
        let edge = if dark || self.night { Color::TRANSPARENT } else { Color::black(0.12) };
        ui.painter().fill(area.expand(2.0), 0.0, desk);

        let visible = self.visible();
        self.tiles.begin();
        self.detail.clear();
        self.drawn.clear();
        let full = rust_glass::rect(0.0, 0.0, 1.0, 1.0);
        let snap = |v: f32| (v * ppp).round() / ppp;
        for i in visible.clone() {
            let slot = self.slots[i];
            let k = self.scales[i] * self.zoom;
            let min = area.min + slot.min * self.zoom - self.scroll;
            let r = Rect {
                min: vec2(snap(min.x), snap(min.y)),
                max: vec2(snap(min.x + slot.width() * self.zoom), snap(min.y + slot.height() * self.zoom)),
            };
            let size = self.sizes[i];
            {
                let mut p = ui.painter();
                if self.mode == Mode::Single || self.zoom < 0.999 {
                    p.shadow(r, 0.0, 10.0, Color::black(if dark { 0.35 } else { 0.10 }));
                }
                p.fill(r.expand(1.0 / ppp), 0.0, edge);
                p.fill(r, 0.0, paper);
            }
            let shown = self.scales[i] * ppp;
            let base = tiles::base_scale(size, shown, self.zoom);
            let page = i as u32;
            let generation_now = self.generation;
            let base_key = TileKey { page, scale: base, rect: None, generation: generation_now };
            if !self.resizing {
                self.tiles.want(base_key, frame);
            }
            // The base, or any other base of the page still here.
            let mut base_img = self.tiles.get(&base_key, frame);
            if base_img.is_none() {
                let levels: Vec<_> = self.tiles.levels(page).to_vec();
                let mut best: Option<(f32, TileKey)> = None;
                for s in levels {
                    for g in [generation_now, generation_now.saturating_sub(1)] {
                        let key = TileKey { page, scale: s, rect: None, generation: g };
                        if self.tiles.has(&key) {
                            let d = (s.get() / base.get()).ln().abs();
                            if best.is_none_or(|b| d < b.0) {
                                best = Some((d, key));
                            }
                        }
                    }
                }
                base_img = best.and_then(|(_, key)| self.tiles.get(&key, frame));
            }
            if let Some(img) = base_img {
                ui.painter().image(r, 0.0, img, full, Color::WHITE);
                self.drawn.push((i, r, img));
            }
            // The part of the page on screen, in its points.
            let vis = r.intersect(area);
            if !vis.is_positive() {
                continue;
            }
            let vis_pt = Rect { min: (vis.min - r.min) / k, max: (vis.max - r.min) / k };
            let px_per_pt = k * ppp;
            let detail = tiles::detail_scale(px_per_pt, base);
            // Other tile levels still cached, the farthest first.
            let mut others: Vec<_> = self.tiles.levels(page).to_vec();
            others.retain(|s| Some(*s) != detail && *s != base);
            if let Some(d) = detail {
                others.sort_by(|a, b| {
                    let da = (a.get() / d.get()).ln().abs();
                    let db = (b.get() / d.get()).ln().abs();
                    db.total_cmp(&da)
                });
            } else {
                others.clear();
            }
            for s in others.into_iter().chain(detail) {
                let count = (vis_pt.width() * s.get() / tiles::TILE as f32 + 1.0)
                    * (vis_pt.height() * s.get() / tiles::TILE as f32 + 1.0);
                if count > 48.0 {
                    continue;
                }
                let wanted = Some(s) == detail && !self.resizing;
                let scale = s.get();
                let tiles = &mut self.tiles;
                let detail_list = &mut self.detail;
                let drawn = &mut self.drawn;
                let mut p = ui.painter();
                tiles::cover(size, s, vis_pt, |px| {
                    let key = TileKey { page, scale: s, rect: Some(px), generation: generation_now };
                    if wanted && !tiles.has(&key) {
                        detail_list.push(key);
                    }
                    if let Some(img) = tiles.get(&key, frame) {
                        let at = r.min + vec2(px.x as f32, px.y as f32) / scale * k;
                        let sz = vec2(px.width as f32, px.height as f32) / scale * k;
                        p.image(Rect::from_min_size(at, sz), 0.0, img, full, Color::WHITE);
                        drawn.push((i, Rect::from_min_size(at, sz), img));
                    }
                });
            }
        }
        for key in std::mem::take(&mut self.detail) {
            self.tiles.want(key, frame);
        }
        if self.resizing {
            return;
        }
        // Pages near the screen, so a scroll finds them drawn.
        let ahead = if self.zoom < 0.6 { 0.5 } else { 1.5 };
        let n = self.slots.len();
        let reach = |i: usize| -> bool {
            let s = self.slots[i];
            let a = self.main_axis();
            let lo = get(self.scroll, a) / self.zoom - get(self.view, a) * ahead / self.zoom;
            let hi =
                (get(self.scroll, a) + get(self.view, a)) / self.zoom + get(self.view, a) * ahead / self.zoom;
            get(s.max, a) >= lo && get(s.min, a) <= hi
        };
        let mut near = Vec::new();
        let mut i = visible.start;
        while i > 0 && reach(i - 1) {
            i -= 1;
            near.push(i);
        }
        let mut j = visible.end;
        while j < n && reach(j) {
            near.push(j);
            j += 1;
        }
        for i in near {
            let shown = self.scales[i] * ppp;
            let base = tiles::base_scale(self.sizes[i], shown, self.zoom);
            self.tiles.want(
                TileKey { page: i as u32, scale: base, rect: None, generation: self.generation },
                frame,
            );
        }
    }
}
