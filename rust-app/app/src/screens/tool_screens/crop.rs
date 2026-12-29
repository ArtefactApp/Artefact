//! Crop pages: a rectangle dragged over the page by its corners and edges,
//! for the page shown or for every page.

use rust_glass::prelude::*;

use super::common;
use super::pagepic::Pic;
use super::frame::{self, Action, Foot, Title};
use super::job::{self, Job};
use crate::backend::ThumbKey;
use crate::kit::rows;
use crate::mock::{Data, DocId, Document};
use crate::shell::Nav;

/// Room around the page for the handles that stand out of it.
const MARGIN: f32 = 32.0;
/// The least the rectangle may be, as a fraction of the page.
const LEAST: f32 = 0.1;
/// How near a press must be to a corner, and to an edge, in points.
const NEAR_CORNER: f32 = 30.0;
const NEAR_EDGE: f32 = 22.0;
/// A page's width over its height (A4).
const RATIO: f32 = 0.7066;
/// The whole page.
const WHOLE: [f32; 4] = [0.0, 0.0, 1.0, 1.0];

/// What a finger took hold of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Grab {
    /// 0 top left, 1 top right, 2 bottom right, 3 bottom left.
    Corner(usize),
    /// 0 left, 1 top, 2 right, 3 bottom.
    Edge(usize),
    Move,
}

pub struct State {
    /// The page shown, from 1.
    page: i32,
    all: bool,
    /// Left, top, right and bottom, as fractions of the page.
    rect: [f32; 4],
    grab: Option<Grab>,
    last: Vec2,
    /// The page shown, drawn by the engine.
    pic: Pic,
    /// "Crop this page?" is asked.
    asking: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            page: 1,
            all: false,
            rect: WHOLE,
            grab: None,
            last: Vec2::ZERO,
            pic: Pic::default(),
            asking: false,
        }
    }
}

impl State {
    /// Lets the page picture go.
    pub fn release(&mut self, ctx: &mut Context) {
        self.pic.release(ctx);
    }

    /// Asks the engine for the picture of the page shown, 1200 px at most.
    fn draw_page(&mut self, ctx: &mut Context, data: &mut Data, doc: DocId, generation: u64) {
        let page = self.page as u32 - 1;
        let key = (doc.0, page, generation);
        if self.pic.holds(key) {
            return;
        }
        let want = ThumbKey { page, max_side: 1200, generation };
        data.backend.request_thumbnails(doc, &[want]);
        for (got, img) in data.backend.take_thumbnails(doc) {
            if got == want
                && let Ok(img) = img
            {
                self.pic.set(ctx, key, &img);
                return;
            }
        }
        ctx.request_repaint();
    }

    fn changed(&self) -> bool {
        self.rect != WHOLE
    }

    /// What is under `at`, in points from the page's top left.
    fn pick(&self, at: Vec2, size: Vec2) -> Option<Grab> {
        let [l, t, r, b] = self.rect;
        let (x0, y0, x1, y1) = (l * size.x, t * size.y, r * size.x, b * size.y);
        let corners = [vec2(x0, y0), vec2(x1, y0), vec2(x1, y1), vec2(x0, y1)];
        if let Some(i) = corners.iter().position(|c| (at - *c).length() < NEAR_CORNER) {
            return Some(Grab::Corner(i));
        }
        let within_y = at.y > y0 - NEAR_EDGE && at.y < y1 + NEAR_EDGE;
        let within_x = at.x > x0 - NEAR_EDGE && at.x < x1 + NEAR_EDGE;
        if (at.x - x0).abs() < NEAR_EDGE && within_y {
            return Some(Grab::Edge(0));
        }
        if (at.y - y0).abs() < NEAR_EDGE && within_x {
            return Some(Grab::Edge(1));
        }
        if (at.x - x1).abs() < NEAR_EDGE && within_y {
            return Some(Grab::Edge(2));
        }
        if (at.y - y1).abs() < NEAR_EDGE && within_x {
            return Some(Grab::Edge(3));
        }
        (at.x > x0 && at.x < x1 && at.y > y0 && at.y < y1).then_some(Grab::Move)
    }

    /// Moves what is held by `d`, a fraction of the page.
    fn drag(&mut self, grab: Grab, d: Vec2) {
        let [mut l, mut t, mut r, mut b] = self.rect;
        match grab {
            Grab::Corner(i) => {
                if i == 0 || i == 3 {
                    l += d.x;
                } else {
                    r += d.x;
                }
                if i == 0 || i == 1 {
                    t += d.y;
                } else {
                    b += d.y;
                }
            }
            Grab::Edge(0) => l += d.x,
            Grab::Edge(1) => t += d.y,
            Grab::Edge(2) => r += d.x,
            Grab::Edge(_) => b += d.y,
            Grab::Move => {
                let (w, h) = (r - l, b - t);
                l = (l + d.x).clamp(0.0, 1.0 - w);
                t = (t + d.y).clamp(0.0, 1.0 - h);
                r = l + w;
                b = t + h;
            }
        }
        // Never smaller than the least, never off the page.
        let moves_l = matches!(grab, Grab::Corner(0 | 3) | Grab::Edge(0));
        let moves_t = matches!(grab, Grab::Corner(0 | 1) | Grab::Edge(1));
        let moves_r = matches!(grab, Grab::Corner(1 | 2) | Grab::Edge(2));
        let moves_b = matches!(grab, Grab::Corner(2 | 3) | Grab::Edge(3));
        if moves_l {
            l = l.clamp(0.0, r - LEAST);
        }
        if moves_r {
            r = r.clamp(l + LEAST, 1.0);
        }
        if moves_t {
            t = t.clamp(0.0, b - LEAST);
        }
        if moves_b {
            b = b.clamp(t + LEAST, 1.0);
        }
        self.rect = [l, t, r, b];
    }
}

pub fn show(
    state: &mut State,
    job: &mut Option<Job>,
    ctx: &mut Context,
    area: Rect,
    nav: &mut Nav,
    data: &mut Data,
    doc: &Document,
) {
    let info = data.backend.info(doc.id).ready();
    let pages = info.as_ref().map_or(doc.pages, |i| i.page_count()).max(1) as i32;
    if let Some(p) = data.tool_page.take() {
        state.page = p as i32 + 1;
    }
    state.page = state.page.clamp(1, pages);
    // The page's own shape and picture.
    let mut ratio = RATIO;
    let mut key = (doc.id.0, state.page as u32 - 1, 0);
    if let Some(info) = &info {
        if let Some(p) = info.page(state.page as u32 - 1).filter(|p| p.height > 0.0) {
            ratio = (p.width / p.height).clamp(0.2, 5.0);
        }
        key.2 = info.generation;
        state.draw_page(ctx, data, doc.id, info.generation);
    }
    let title = if state.all { crate::i18n::tr("tools_all_pages") } else { crate::i18n::tr("tools_current_page") };
    let busy = job.is_some();
    let changed = state.changed() && !busy;
    let action = Action { label: "", enabled: false, foot: Foot::None };
    let mut save = false;
    let out = frame::show(
        ctx,
        area,
        "tool crop",
        Title::Bar(title, 110.0),
        action,
        |ui| save = frame::bar_action(ui, crate::i18n::tr("common_save"), changed),
        |ui, room| body(state, ui, room, pages, ratio, key),
    );
    if out.back && !busy {
        nav.back();
    }
    if save {
        // A page's shape is not changed without being asked.
        state.asking = true;
    }
    let question = if state.all { crate::i18n::tr("confirm_crop_all") } else { crate::i18n::tr("confirm_crop_page") };
    let answer = alert(
        ctx,
        Id::new("crop ask"),
        &mut state.asking,
        question,
        "",
        &[crate::i18n::tr("common_cancel"), crate::i18n::tr("common_tool_crop")],
    );
    if answer == Some(1) {
        let mut args = serde_json::json!({
            "rect_fractions": state.rect.iter().map(|v| *v as f64).collect::<Vec<_>>(),
        });
        if !state.all {
            args["pages"] = serde_json::json!([state.page]);
        }
        let ticket = data.backend.tool(doc.id, "page_set_box", &args.to_string());
        let msg = if state.all { crate::i18n::tr("msg_crop_all") } else { crate::i18n::tr("msg_crop_page") };
        *job = Some(Job::ticket(ctx, "Cropping\u{2026}", ticket, Icon::Check, msg));
    }
    if let Some(done) = job::show(ctx, job, data.backend.as_mut()) {
        if done.ok {
            super::to_viewer(nav, doc.id);
        }
        ctx.toast(Some(done.icon), done.message);
    }
}

fn body(state: &mut State, ui: &mut Ui, room: f32, pages: i32, ratio: f32, key: super::pagepic::Key) {
    ui.spacing = 10.0;
    // The page and the controls under it.
    let controls = 56.0 + 70.0 + 2.0 * ui.spacing + 16.0;
    let width = ui.available_width();
    let panel_h = (room - controls).clamp(220.0, 640.0);
    let panel = ui.allocate(vec2(width, panel_h));
    let fill = common::wash(ui);
    ui.painter().fill(panel, 26.0, fill);

    // The page, fitted inside the room the handles need.
    let avail = panel.shrink(MARGIN).size();
    let w = avail.x.min(avail.y * ratio).max(60.0);
    let page_rect = Rect::from_center_size(panel.center(), vec2(w, w / ratio));
    paper(ui, page_rect, state.page);
    if let Some((image, t)) = state.pic.get(ui.ctx, key) {
        ui.painter().image(page_rect, 0.0, image, rust_glass::rect(0.0, 0.0, 1.0, 1.0), Color::WHITE.fade(t));
    }

    // The finger.
    let touch = page_rect.expand(MARGIN);
    let id = ui.make_id("crop touch");
    let r = ui.interact(id, touch, Sense::Drag);
    if r.pressed
        && let Some(p) = r.pointer
    {
        state.grab = state.pick(p - page_rect.min, page_rect.size());
        state.last = p;
        if state.grab.is_some() {
            ui.ctx.haptic(Feel::Tick);
        }
    }
    if r.held
        && let (Some(grab), Some(p)) = (state.grab, r.pointer)
    {
        let d = p - state.last;
        let d = vec2(d.x / page_rect.width(), d.y / page_rect.height());
        state.drag(grab, d);
        state.last = p;
    }
    if !r.held {
        state.grab = None;
    }
    overlay(ui, page_rect, state.rect, state.grab);

    // Which page, when every page is cropped.
    ui.space(2.0);
    let all = state.all;
    ui.horizontal_centered(|ui| {
        ui.spacing = 14.0;
        let label = crate::i18n::trf("tools_page_number", &[&state.page]);
        let size = vec2(112.0, ui.ctx.theme.control_height);
        let at = ui.allocate(size);
        let id = ui.make_id("page pill");
        let surface = ui.glass(id, at, Corner::Capsule, ui.ctx.theme.regular, true);
        let t = ui.layout_text(&label, &TextStyle::new(ui.ctx.theme.body_size).weight(Weight::Semibold));
        ui.painter().text(at.center() - t.size * 0.5, &t, surface.text_color());
        if all {
            ui.add(Stepper::new(&mut state.page, 1..=pages));
        }
    });

    // All pages, and Reset.
    rows::panel(ui, |ui, list| {
        let r = list.custom(ui, 58.0, "crop controls", rows::PAD);
        let c = r.rect.center();
        let ink = ui.surface.text_color();
        let label = ui
            .layout_text(crate::i18n::tr("tools_all_pages"), &TextStyle::new(ui.ctx.theme.body_size + 1.0).weight(Weight::Semibold));
        ui.painter().text(vec2(r.rect.min.x + rows::PAD + 2.0, c.y - label.size.y * 0.5), &label, ink);
        let reset_w = 84.0;
        let switch = vec2(60.0, 31.0);
        let at = Rect::from_min_size(
            vec2(r.rect.max.x - rows::PAD - reset_w - 10.0 - switch.x, c.y - switch.y * 0.5),
            switch,
        );
        let mut on = state.all;
        if ui.in_rect("crop all pages", at, |ui| ui.add(Toggle::new(&mut on))).changed {
            state.all = on;
        }
        let at = Rect::from_min_size(
            vec2(r.rect.max.x - rows::PAD - reset_w, c.y - ui.ctx.theme.control_height * 0.5),
            vec2(reset_w, ui.ctx.theme.control_height),
        );
        let changed = state.changed();
        let b = Button::new(crate::i18n::tr("tools_reset")).width(reset_w);
        if ui.in_rect("crop reset", at, |ui| ui.add_enabled(changed, |ui| ui.add(b))).clicked() {
            state.rect = WHOLE;
        }
    });
}

/// The page shown: paper with a heading, lines and a picture. The number
/// of the page changes a little of it.
fn paper(ui: &mut Ui, rect: Rect, page: i32) {
    let mut p = ui.painter();
    p.shadow(rect.translate(vec2(0.0, 3.0)), 3.0, 14.0, Color::black(0.18));
    common::page(&mut p, rect, Color::BLACK, page % 2 == 1);
}

/// Dims what is cropped away, outlines what stays and draws the handles.
fn overlay(ui: &mut Ui, page: Rect, crop: [f32; 4], grab: Option<Grab>) {
    let [l, t, r, b] = crop;
    let at = |fx: f32, fy: f32| vec2(page.min.x + fx * page.width(), page.min.y + fy * page.height());
    let rect = Rect { min: at(l, t), max: at(r, b) };
    let accent = ui.ctx.theme.accent;
    let dark = ui.ctx.theme.dark;
    let handle = if dark { Color::gray(0.16) } else { Color::gray(0.97) };
    let mut p = ui.painter();
    let dim = Color::black(0.45);
    p.fill(Rect { min: page.min, max: vec2(page.max.x, rect.min.y) }, 0.0, dim);
    p.fill(Rect { min: vec2(page.min.x, rect.max.y), max: page.max }, 0.0, dim);
    p.fill(Rect { min: vec2(page.min.x, rect.min.y), max: vec2(rect.min.x, rect.max.y) }, 0.0, dim);
    p.fill(Rect { min: vec2(rect.max.x, rect.min.y), max: vec2(page.max.x, rect.max.y) }, 0.0, dim);
    p.stroke(rect, 0.0, 2.0, accent);
    let lit = |g: Grab| if grab == Some(g) { accent.lerp(Color::WHITE, 0.0) } else { handle };
    // Edge handles first, so the corners sit on top.
    let edges = [
        (Grab::Edge(0), vec2(rect.min.x, rect.center().y), vec2(18.0, 44.0)),
        (Grab::Edge(1), vec2(rect.center().x, rect.min.y), vec2(44.0, 18.0)),
        (Grab::Edge(2), vec2(rect.max.x, rect.center().y), vec2(18.0, 44.0)),
        (Grab::Edge(3), vec2(rect.center().x, rect.max.y), vec2(44.0, 18.0)),
    ];
    for (g, c, size) in edges {
        let h = Rect::from_center_size(c, size);
        p.fill(h, Corner::Capsule, lit(g));
        p.stroke(h, Corner::Capsule, 2.0, accent);
    }
    let corners = [rect.min, vec2(rect.max.x, rect.min.y), rect.max, vec2(rect.min.x, rect.max.y)];
    for (i, c) in corners.iter().enumerate() {
        let h = Rect::from_center_size(*c, Vec2::splat(18.0));
        p.fill(h, Corner::Capsule, lit(Grab::Corner(i)));
        p.stroke(h, Corner::Capsule, 2.0, accent);
    }
}
