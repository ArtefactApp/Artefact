//! What a finger or a mouse does to the grid: a tap chooses a cell or a
//! whole column or row, a held press chooses a range that follows the finger,
//! the handles of the choice drag its corners, one finger pans and throws,
//! two fingers (or a touchpad, or the wheel with Ctrl) zoom, the wheel
//! scrolls.
//!
//! A mouse has no long press: a drag from a cell chooses a range, and the
//! wheel and the touchpad scroll.

use rust_glass::haptics::Feel;
use rust_glass::prelude::*;
use rust_glass::widgets::press::TOUCH_SLOP;

use super::Core;
use super::data::{Command, Span};
use super::geo::{Geo, Hit};
use super::model::Layout;
use super::view;

/// How near a handle a press grabs it, in points.
const GRAB: f32 = 26.0;
/// How quickly a throw slows down: its speed is e^(-FRICTION t).
const FRICTION: f32 = 2.4;
/// The speed under which a lifted finger throws nothing, points a second.
const THROW_MIN: f32 = 50.0;
/// How near an edge a drag scrolls the grid, and how fast.
const EDGE: f32 = 28.0;
const EDGE_SPEED: f32 = 700.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Mode {
    #[default]
    Idle,
    /// Down, not moved past the slop yet: a tap, a pan or a long press.
    Pending,
    Pan,
    /// A range follows the pointer.
    Select,
    /// A whole run of columns (`true`) or rows follows the pointer.
    Lines(bool),
    /// A column (`true`) or row edge is dragged.
    Resize(bool),
}

#[derive(Default)]
pub(super) struct Motion {
    pub mode: Mode,
    origin: Vec2,
    last: Vec2,
    down: Hit,
    samples: Vec<(f64, Vec2)>,
    /// The speed of a throw, points a second.
    pub fling: Vec2,
    /// Where the pan is going: the wheel's smoothed scroll, or a reveal.
    pub goal: Option<Vec2>,
    /// When the grid last zoomed.
    pub zoomed_at: f64,
    /// A handle is held, for it to grow.
    pub held_handle: bool,
    /// Where the held handle is from the finger, so a drag keeps its offset.
    grab: Vec2,
    /// The column or row being resized: its index, its start on the screen and where it is dragged to.
    resize: (u32, f32, f32),
    /// The guide last drawn: rows or columns, and where (kept while it fades).
    guide: Option<(bool, f32)>,
}

impl Motion {
    fn stop(&mut self) {
        self.fling = Vec2::ZERO;
        self.goal = None;
    }

    /// Whether the grid still moves of its own accord.
    pub fn gliding(&self) -> bool {
        self.fling != Vec2::ZERO || self.goal.is_some()
    }
}

impl Core {
    fn layout(&self) -> &Layout {
        self.grid.layout.as_ref().expect("a grid that is drawn has its layout")
    }

    pub(super) fn make_geo(&self, view: Rect) -> Option<Geo> {
        let layout = self.grid.layout.as_ref()?;
        let info = self.grid.info()?;
        Some(Geo::new(view, self.grid.zoom, self.grid.pan, (info.frozen_rows, info.frozen_cols), layout))
    }

    /// Reads the pointer over the grid. `room` is the space kept under the
    /// last row for the bars; `safe` is the part of the grid no bar covers.
    pub(super) fn gestures(&mut self, ui: &mut Ui, view: Rect, safe: Rect, room: f32) {
        let Some(geo) = self.make_geo(view) else { return };
        let id = Id::new("sheet grid input");
        let touch = ui.ctx.input.touch;
        let now = ui.ctx.time;
        let r = ui.interact(id, view, Sense::Drag);
        let pinch = ui.pinch(id.with("pinch"), view);
        let wheel = ui.scroll_wheel(id.with("wheel"), view, true, true);

        // Two fingers, a touchpad or Ctrl and the wheel: zoom about them.
        if let Some(p) = pinch {
            self.motion.mode = Mode::Idle;
            self.motion.stop();
            let (z, pan) = geo.zoomed(self.layout(), p.scale_delta, p.center, p.pan_delta, room);
            self.grid.zoom = z;
            self.grid.pan = pan;
            self.motion.zoomed_at = now;
            ui.ctx.request_repaint();
            return;
        }
        if ui.ctx.pinching() {
            self.motion.mode = Mode::Idle;
            return;
        }

        // The wheel and the touchpad scroll, a little smoothed.
        if wheel != Vec2::ZERO {
            self.motion.fling = Vec2::ZERO;
            let goal = self.motion.goal.unwrap_or(geo.pan) + wheel;
            let goal = geo.clamp_pan(goal, self.layout(), room);
            if ui.ctx.theme.reduce_motion {
                self.grid.pan = goal;
                self.motion.goal = None;
            } else {
                self.motion.goal = Some(goal);
            }
            ui.ctx.request_repaint();
        }

        if r.pressed {
            let at = r.pointer.unwrap_or(view.center());
            self.motion.stop();
            self.motion.mode = Mode::Pending;
            self.motion.origin = at;
            self.motion.last = at;
            self.motion.samples.clear();
            self.motion.down = geo.hit(self.layout(), at);
            self.motion.held_handle = false;
            self.motion.grab = Vec2::ZERO;
            // Down on the edge of a heading: it resizes.
            {
                let l = self.layout();
                let edge = |scrolls: bool, i: u32, rows: bool| {
                    if rows { geo.y(l, scrolls, i) } else { geo.x(l, scrolls, i) }
                };
                let near = |v: f32, e: f32| (v - e).abs() <= 9.0;
                let found = match self.motion.down {
                    Hit::Col(c) => {
                        let (s, n) = (c >= geo.fc, c + 1);
                        if near(at.x, edge(s, n, false)) {
                            Some((false, c, edge(s, c, false)))
                        } else if c > 0 && near(at.x, edge(s, c, false)) {
                            Some((false, c - 1, edge(c - 1 >= geo.fc, c - 1, false)))
                        } else {
                            None
                        }
                    }
                    Hit::Row(r) => {
                        let (s, n) = (r >= geo.fr, r + 1);
                        if near(at.y, edge(s, n, true)) {
                            Some((true, r, edge(s, r, true)))
                        } else if r > 0 && near(at.y, edge(s, r, true)) {
                            Some((true, r - 1, edge(r - 1 >= geo.fr, r - 1, true)))
                        } else {
                            None
                        }
                    }
                    _ => None,
                };
                if let Some((rows, i, start)) = found {
                    self.motion.mode = Mode::Resize(rows);
                    self.motion.resize = (i, start, if rows { at.y } else { at.x });
                    ui.ctx.claim_touch(r.id);
                    ui.ctx.haptic(Feel::Press);
                }
            }
            // Down on a handle of the choice: it drags, the far corner stays.
            if let Some(pts) = view::handles(&self.grid, &geo)
                && let Some(sel) = self.grid.sel
            {
                let (d0, d1) = ((pts[0] - at).length(), (pts[1] - at).length());
                let far = if d0 <= GRAB && d0 <= d1 {
                    self.motion.grab = pts[0] - at + vec2(1.5, 1.5);
                    Some((sel.span.row1, sel.span.col1))
                } else if d1 <= GRAB {
                    self.motion.grab = pts[1] - at - vec2(1.5, 1.5);
                    Some((sel.span.row0, sel.span.col0))
                } else {
                    None
                };
                if let Some(anchor) = far {
                    if let Some(s) = &mut self.grid.sel {
                        s.anchor = anchor;
                    }
                    self.motion.mode = Mode::Select;
                    self.motion.held_handle = true;
                    ui.ctx.claim_touch(r.id);
                    ui.ctx.haptic(Feel::Press);
                }
            }
        }

        if self.motion.mode == Mode::Idle {
            return;
        }
        if let Mode::Resize(rows) = self.motion.mode {
            let at = r.pointer.or(ui.ctx.input.pointer).unwrap_or(self.motion.origin);
            self.motion.resize.2 = if rows { at.y } else { at.x };
            ui.ctx.request_repaint();
            if r.released || (!r.held && !r.pressed) {
                let (i, start, _) = self.motion.resize;
                let dragged = self.resize_to(rows);
                self.motion.mode = Mode::Idle;
                // A press on an edge that did not move changes nothing.
                let Some(to) = dragged else { return };
                let pts = (to - start) / geo.z;
                let pts = pts.max(if rows { 8.0 } else { 14.0 });
                let (span, cmd) = if rows {
                    (Span { row0: i, col0: 0, row1: i, col1: 0 }, Command::RowHeight(pts / 0.75))
                } else {
                    (Span { row0: 0, col0: i, row1: 0, col1: i }, Command::ColumnWidth(pts / 0.75))
                };
                self.actions.push(super::Act::CommandAt(span, cmd));
                ui.ctx.haptic(Feel::Tick);
            }
            return;
        }
        let at = r.pointer.or(ui.ctx.input.pointer).unwrap_or(self.motion.origin);
        let ended = r.released || (!r.held && !r.pressed);
        let slop = (at - self.motion.origin).length() > TOUCH_SLOP;

        if self.motion.mode == Mode::Pending {
            if slop {
                self.motion.mode = match (touch, self.motion.down) {
                    (true, _) => Mode::Pan,
                    (false, Hit::Cell(row, col)) => {
                        self.grid.choose(Span::cell(row, col), (row, col));
                        Mode::Select
                    }
                    (false, Hit::Col(col)) => {
                        self.grid.choose_line(None, Some(col));
                        Mode::Lines(true)
                    }
                    (false, Hit::Row(row)) => {
                        self.grid.choose_line(Some(row), None);
                        Mode::Lines(false)
                    }
                    (false, _) => Mode::Pan,
                };
                if matches!(self.motion.mode, Mode::Select | Mode::Lines(_)) {
                    ui.ctx.haptic(Feel::Press);
                }
            } else if touch
                && !ended
                && ui.ctx.claim_after_long_press(&r)
                && let Hit::Cell(row, col) = self.motion.down
            {
                // Held still: the cell is the anchor of a range.
                self.grid.choose(Span::cell(row, col), (row, col));
                self.motion.mode = Mode::Select;
                self.menu_on = true;
                ui.ctx.haptic(Feel::Press);
            }
        }

        match self.motion.mode {
            Mode::Pan => {
                let d = at - self.motion.last;
                self.motion.last = at;
                let g = self.make_geo(view).unwrap_or(geo);
                self.grid.pan = g.clamp_pan(g.pan + d, self.layout(), room);
                self.motion.samples.push((now, at));
                self.motion.samples.retain(|(t, _)| now - t < 0.1);
                ui.ctx.request_repaint();
            }
            Mode::Select => {
                let g = self.make_geo(view).unwrap_or(geo);
                let cell = g.cell_near(self.layout(), at + self.motion.grab);
                if self.grid.extend(cell) {
                    ui.ctx.haptic(Feel::Tick);
                }
                self.edge_scroll(ui, &g, at, safe, room);
                ui.ctx.request_repaint();
            }
            Mode::Lines(cols) => {
                let g = self.make_geo(view).unwrap_or(geo);
                let (row, col) = g.cell_near(self.layout(), at);
                let (rows, ncols) = (self.layout().rows, self.layout().cols);
                let anchor = self.grid.sel.map_or((row, col), |s| s.anchor);
                let span = if cols {
                    Span { row0: 0, col0: anchor.1.min(col), row1: rows - 1, col1: anchor.1.max(col) }
                } else {
                    Span { row0: anchor.0.min(row), col0: 0, row1: anchor.0.max(row), col1: ncols - 1 }
                };
                if self.grid.sel.map(|s| s.span) != Some(span) {
                    ui.ctx.haptic(Feel::Tick);
                    self.grid.sel = Some(super::model::Sel { span, active: (span.row0, span.col0), anchor });
                }
                self.edge_scroll(ui, &g, at, safe, room);
                ui.ctx.request_repaint();
            }
            _ => {}
        }

        if ended {
            let mode = self.motion.mode;
            self.motion.mode = Mode::Idle;
            self.motion.held_handle = false;
            match mode {
                Mode::Pending => {
                    let down = self.motion.down;
                    self.tap(ui.ctx, down);
                }
                Mode::Pan => {
                    let s = &self.motion.samples;
                    if let (Some(&(t0, p0)), Some(&(t1, p1))) = (s.first(), s.last())
                        && t1 - t0 > 0.005
                        && now - t1 < 0.08
                    {
                        let v = (p1 - p0) * (1.0 / (t1 - t0) as f32);
                        if v.length() >= THROW_MIN && !ui.ctx.theme.reduce_motion {
                            let k = (8000.0 / v.length()).min(1.0);
                            self.motion.fling = v * k;
                        }
                    }
                }
                // A range or lines dragged out have their menu.
                Mode::Select | Mode::Lines(_) => self.menu_on = true,
                _ => {}
            }
        }
    }

    /// Where the resized edge is on the screen, once the finger has moved
    /// along its axis, no nearer to the line's start than its smallest size.
    fn resize_to(&self, rows: bool) -> Option<f32> {
        let (_, start, to) = self.motion.resize;
        let down = if rows { self.motion.origin.y } else { self.motion.origin.x };
        ((to - down).abs() > TOUCH_SLOP * 0.5)
            .then(|| to.max(start + if rows { 8.0 } else { 14.0 } * self.grid.zoom))
    }

    /// The line that shows where a dragged column or row edge will land.
    pub(super) fn resize_guide(&mut self, ui: &mut Ui, geo: &Geo, color: Color) {
        let live = match self.motion.mode {
            Mode::Resize(rows) => self.resize_to(rows).map(|at| (rows, at)),
            _ => None,
        };
        if let Some(l) = live {
            self.motion.guide = Some(l);
        }
        // The line fades in and out.
        let a = ui.ctx.animate_bool(Id::new("sheet resize guide"), live.is_some(), Tuning::SNAP);
        let Some((rows, at)) = self.motion.guide else { return };
        if a <= 0.004 {
            return;
        }
        let v = geo.view;
        let line = if rows {
            Rect { min: vec2(v.min.x, at - 1.0), max: vec2(v.max.x, at + 1.0) }
        } else {
            Rect { min: vec2(at - 1.0, geo.origin.y), max: vec2(at + 1.0, v.max.y) }
        };
        let mut p = ui.painter();
        p.clip = v;
        p.fill(line, 1.0, color.fade(a));
    }

    /// A drag near an edge scrolls the grid, towards the right and the
    /// bottom always, towards the left and the top once it has scrolled.
    fn edge_scroll(&mut self, ui: &mut Ui, geo: &Geo, at: Vec2, safe: Rect, room: f32) {
        // Not until the finger has moved: a press held at an edge does not run away.
        if (at - self.motion.origin).length() <= TOUCH_SLOP {
            return;
        }
        let step = EDGE_SPEED * ui.ctx.dt.min(0.05);
        let body = geo.body();
        let mut d = Vec2::ZERO;
        if at.x > safe.max.x - EDGE {
            d.x -= step;
        } else if at.x < body.min.x + EDGE && geo.pan.x < 0.0 {
            d.x += step;
        }
        if at.y > safe.max.y - EDGE {
            d.y -= step;
        } else if at.y < body.min.y + EDGE && geo.pan.y < 0.0 {
            d.y += step;
        }
        if d != Vec2::ZERO {
            self.grid.pan = geo.clamp_pan(geo.pan + d, self.layout(), room);
        }
    }

    /// A tap: a column letter or a row number chooses the whole column or
    /// row; a cell is chosen. A cell already chosen is typed into in the
    /// editing view, and shows its menu while reading.
    fn tap(&mut self, ctx: &mut Context, hit: Hit) {
        match hit {
            Hit::Col(c) => {
                self.leave_text(ctx);
                self.grid.choose_line(None, Some(c));
                self.menu_on = true;
                ctx.haptic(Feel::Tick);
            }
            Hit::Row(r) => {
                self.leave_text(ctx);
                self.grid.choose_line(Some(r), None);
                self.menu_on = true;
                ctx.haptic(Feel::Tick);
            }
            Hit::Cell(row, col) => {
                let first = self.layout().merge_of(row, col).map_or((row, col), |m| (m.row0, m.col0));
                let chosen = self.grid.single() && self.grid.sel.is_some_and(|s| s.active == first);
                if chosen && !self.editing {
                    if self.editing_view {
                        self.menu_on = false;
                        self.start_editing(ctx);
                    } else {
                        self.menu_on = !self.menu_on;
                    }
                } else {
                    self.menu_on = false;
                    self.leave_text(ctx);
                    self.grid.choose(Span::cell(row, col), (row, col));
                    ctx.haptic(Feel::Tick);
                }
            }
            Hit::Corner | Hit::None => {}
        }
    }

    /// Moves the grid on by what is left of a throw or a smooth scroll.
    pub(super) fn step_motion(&mut self, ctx: &mut Context, view: Rect, room: f32) {
        let Some(geo) = self.make_geo(view) else { return };
        let dt = ctx.dt.min(0.05);
        let mut pan = geo.pan;
        let mut moving = false;
        if let Some(goal) = self.motion.goal {
            let k = 1.0 - (-dt * 16.0).exp();
            pan += (goal - pan) * k;
            if (goal - pan).length() < 0.25 || ctx.theme.reduce_motion {
                pan = goal;
                self.motion.goal = None;
            }
            moving = true;
        }
        if self.motion.fling != Vec2::ZERO {
            pan += self.motion.fling * dt;
            self.motion.fling = self.motion.fling * (-FRICTION * dt).exp();
            if self.motion.fling.length() < 20.0 {
                self.motion.fling = Vec2::ZERO;
            }
            moving = true;
        }
        if moving {
            let clamped = geo.clamp_pan(pan, self.layout(), room);
            // A throw that reaches an end loses its speed on that axis.
            if (clamped.x - pan.x).abs() > 0.01 {
                self.motion.fling.x = 0.0;
            }
            if (clamped.y - pan.y).abs() > 0.01 {
                self.motion.fling.y = 0.0;
            }
            // A goal beyond the ends that the pan cannot get nearer to is let go.
            if self.motion.goal.is_some()
                && self.motion.fling == Vec2::ZERO
                && (clamped - geo.pan).length() < 0.01
            {
                self.motion.goal = None;
            }
            self.grid.pan = clamped;
            ctx.request_repaint();
        }
    }

    /// Scrolls the cell into the part of the grid nothing covers once the
    /// bars have come or gone. `safe` begins where the grid will begin then;
    /// the cells stay where they are while the bars move, so the cell is
    /// judged where it is, against the grid as it will be.
    pub(super) fn reveal(&mut self, view: Rect, safe: Rect, row: u32, col: u32, room: f32) {
        let Some(now) = self.make_geo(view) else { return };
        let layout = self.layout();
        if row as usize + 1 >= layout.row_y.len() || col as usize + 1 >= layout.col_x.len() {
            return;
        }
        // The grid after the bars: its top moves, and its pan moves back by as much.
        let shift = safe.min.y - view.min.y;
        let later_view = Rect { min: vec2(view.min.x, safe.min.y), max: view.max };
        let later = Geo::new(later_view, now.z, now.pan - vec2(0.0, shift), (now.fr, now.fc), layout);
        let pan = later.clamp_pan(later.bring_into(layout, row, col, safe, 6.0), layout, room);
        let goal = pan + vec2(0.0, shift);
        if (goal - now.pan).length() > 0.5 {
            self.motion.fling = Vec2::ZERO;
            self.motion.goal = Some(goal);
        }
    }

    /// Which way the grid is going, for the blocks to fetch ahead.
    pub(super) fn heading(&self) -> (i32, i32) {
        let v = if self.motion.fling != Vec2::ZERO {
            self.motion.fling
        } else if let Some(g) = self.motion.goal {
            g - self.grid.pan
        } else {
            return (0, 0);
        };
        // The pan goes negative as the sheet moves forward.
        let sign = |x: f32| {
            if x < -15.0 {
                1
            } else if x > 15.0 {
                -1
            } else {
                0
            }
        };
        (sign(v.x), sign(v.y))
    }
}
