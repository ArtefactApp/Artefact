//! Tools: every tool as a tinted glass tile in a two column bento of uneven
//! heights, under a title and the chips that filter them. A tile opens its
//! tool: most of the tools start on a file, which a picker would return; the
//! mock takes the newest PDF.

#[cfg(test)]
mod captures;
mod catalog;
mod tile;

use rust_glass::motion::tween;
use rust_glass::prelude::*;
use rust_glass::widgets::press::flat_press;
use rust_glass::widgets::scroll::set_scroll_offset;

use crate::kit::fonts::Face;
use crate::kit::text;
use crate::mock::{Data, DocId, DocKind, PhotoId};
use crate::shell::{Nav, Route, ToolKind};
use catalog::{Filter, Go, Tool};

/// Space at both sides of the page.
const MARGIN: f32 = 16.0;
/// Space between tiles, across and down.
const GAP: f32 = 12.0;
/// Room under the last tile.
const FOOT: f32 = 40.0;
/// How far the tiles dissolve into the top and the foot of the page.
const FADE_TOP: f32 = 20.0;
const FADE_FOOT: f32 = 28.0;

pub struct State {
    pub filter: Filter,
    /// The tiles rise in from here.
    intro_start: f64,
}

impl Default for State {
    fn default() -> Self {
        Self { filter: Filter::All, intro_start: f64::NEG_INFINITY }
    }
}

impl State {
    /// Starts the rise in of the tiles at `time` (for captures).
    pub fn intro_start_now(&mut self, time: f64) {
        self.intro_start = time;
    }
}

pub fn show(state: &mut State, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data) {
    if state.intro_start == f64::NEG_INFINITY {
        state.intro_start = ctx.time;
    }
    // The page runs from under the status bar to the foot of the screen, so
    // the tiles scroll under both and dissolve into them.
    let page = Rect { min: area.min, max: vec2(area.max.x, ctx.screen.max.y) };
    let bottom = ctx.screen.max.y - area.max.y;
    let mut back = false;
    region(ctx, "tools", page, |ui| {
        let scroll = ScrollArea::new().id("tools").hide_bars();
        scroll.fade(FADE_TOP, FADE_FOOT + bottom).insets(FADE_TOP, FOOT + bottom).show(ui, |ui| {
            ui.spacing = 0.0;
            ui.padded(vec2(MARGIN, 0.0), |ui| back = header(ui));
            chips(state, ui);
            ui.padded(vec2(MARGIN, 0.0), |ui| bento(state, ui, nav, data));
        });
    });
    if back {
        nav.back();
    }
}

/// The back button and the big title, in the face the Kotlin app sets it in.
/// Returns `true` on the beat after Back was tapped.
fn header(ui: &mut Ui) -> bool {
    ui.space(10.0);
    let back = ui.add(Button::icon_only(Icon::ChevronLeft).back_beat()).clicked();
    ui.space(2.0);
    ui.padded(vec2(4.0, 0.0), |ui| {
        text::hero_on_wallpaper(ui, "Tools", Face::FrauncesTools.at(44.0));
    });
    if back {
        ui.ctx.request_repaint();
        ui.ctx.request_relayout();
    }
    back
}

/// The category chips, in a row that scrolls sideways under a fade.
fn chips(state: &mut State, ui: &mut Ui) {
    ui.space(10.0);
    let mut picked = None;
    ScrollArea::horizontal()
        .id("tools chips")
        .height(crate::kit::chips::ROW)
        .fade_sides(28.0, 28.0)
        .hide_bars()
        .show(ui, |ui| {
            ui.spacing = 8.0;
            ui.space(MARGIN + 4.0);
            let mut row = crate::kit::chips::Row::new(ui, "tools");
            for f in Filter::ALL {
                let id = ui.make_id(("tools chip", f as u32));
                if row.add(ui, id, f.label(), f == state.filter, false).clicked() {
                    picked = Some(f);
                }
            }
            row.finish(ui);
            ui.space(MARGIN);
        });
    if let Some(f) = picked
        && f != state.filter
    {
        state.filter = f;
        state.intro_start = ui.ctx.time;
        ui.ctx.haptic(Feel::Tick);
        set_scroll_offset(ui, "tools", Vec2::ZERO);
    }
}

/// Where each tile goes: tool `i` of the shown list is in column `i % 2`, as
/// tall as the rhythm says. Returns the rectangles and the height of the
/// taller column.
fn masonry(count: usize, width: f32) -> (Vec<Rect>, f32) {
    let col_w = ((width - GAP) / 2.0).floor();
    let mut col_y = [0.0f32; 2];
    let mut slots = Vec::with_capacity(count);
    for i in 0..count {
        let col = i % 2;
        let h = tile::RHYTHM[(i / 2 + col * 3) % tile::RHYTHM.len()];
        slots.push(Rect::from_min_size(vec2(col as f32 * (col_w + GAP), col_y[col]), vec2(col_w, h)));
        col_y[col] += h + GAP;
    }
    let total = col_y[0].max(col_y[1]) - if count == 0 { 0.0 } else { GAP };
    (slots, total.max(0.0))
}

fn bento(state: &mut State, ui: &mut Ui, nav: &mut Nav, data: &mut Data) {
    ui.space(6.0);
    let width = ui.available_width();
    let tools = catalog::shown(state.filter);
    let (slots, total) = masonry(tools.len(), width);
    let area = ui.allocate(vec2(width, total + 6.0));
    // One size for every name, whatever the chip: from the whole catalog.
    let col_w = ((width - GAP) / 2.0).floor();
    let name_size = tile::name_size(ui, col_w);
    let now = ui.ctx.time;
    let curve = ui.ctx.theme.motion_curve;
    let multiplier = ui.ctx.theme.motion_duration;
    for (i, tool) in tools.iter().enumerate() {
        let slot = slots[i].translate(area.min);
        // The rise in of the tiles, each a little after the one before.
        let delay = 0.035 * i.min(8) as f64;
        let p = tween((now - state.intro_start - delay) as f32, 0.52, multiplier, &curve);
        if p < 0.999 {
            ui.ctx.request_repaint();
        }
        let rise = vec2(0.0, (1.0 - p) * 28.0);
        let id = ui.make_id(("tool tile hit", tool.key));
        let hit = ui.interact(id, slot.translate(rise), Sense::Click);
        ui.ctx.focusable(id);
        if let Some(n) = ui.access(id, rust_glass::accessibility::Role::Button, slot) {
            n.label(format!("{}. {}", tool.label, tool.about));
        }
        let sink = flat_press(ui.ctx, &hit);
        let shown = slot.translate(rise).scale_from_center(sink, sink);
        let old = ui.opacity;
        ui.opacity = old * p;
        tile::draw(ui, tool, shown, name_size);
        ui.focus_ring(id, shown, tile::RADIUS);
        ui.opacity = old;
        if hit.clicked {
            ui.ctx.haptic(Feel::Tap);
            open(tool, nav, data);
        }
    }
}

/// The newest PDF: what a file picker would have returned.
fn picked_pdf(data: &Data) -> Option<DocId> {
    data.recent_docs().into_iter().find(|d| d.kind == DocKind::Pdf).map(|d| d.id)
}

/// What a tap on `tool` opens.
fn open(tool: &Tool, nav: &mut Nav, data: &mut Data) {
    match tool.go {
        Go::Screen(kind) => nav.push(Route::ToolScreen(kind)),
        Go::Viewer => {
            if let Some(id) = picked_pdf(data) {
                crate::launch::open_doc(nav, data, id);
            }
        }
        Go::ReadAloud => {
            data.read_aloud_doc = picked_pdf(data);
            nav.push(Route::ToolScreen(ToolKind::ReadAloud));
        }
        Go::Pages => {
            if let Some(id) = picked_pdf(data) {
                nav.push(Route::Pages(id));
            }
        }
        Go::Photo => nav.push(Route::PhotoEditor(data.photos.first().map_or(PhotoId(1), |p| p.id))),
    }
}

#[cfg(test)]
mod routing {
    use super::*;

    #[test]
    fn read_aloud_hands_over_the_newest_pdf() {
        let mut data = Data::default();
        let tool = catalog::TOOLS.iter().find(|t| t.key == "read").unwrap();
        let mut nav = Nav::new(Route::Tools);
        open(tool, &mut nav, &mut data);
        assert_eq!(nav.current(), Route::ToolScreen(ToolKind::ReadAloud));
        assert_eq!(data.read_aloud_doc, picked_pdf(&data));
        assert!(data.read_aloud_doc.is_some());
    }
}
