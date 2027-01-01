//! Moving and resizing the selected annotation: a finger on it drags it, the
//! round handles on the corners of a square, circle, text box or box resize
//! it. A dashed frame shows where it will land; the edit is one undo step.

use rust_glass::prelude::*;

use super::Annotator;
use super::host::{EditHost, PageMap};
use super::model::*;
use super::paint;

/// What a finger on the selection does.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    Move,
    /// The corner being dragged: 0 top left, 1 top right, 2 bottom right,
    /// 3 bottom left.
    Corner(usize),
}

/// A drag in progress.
#[derive(Clone, Copy, Debug)]
pub(super) struct Drag {
    id: AnnotId,
    mode: Mode,
    /// Where the finger went down, on screen.
    origin: Vec2,
    /// The annotation's rectangle when it did, in page points.
    rect: Rect,
    /// Where it would land, in page points.
    now: Rect,
    moved: bool,
}

/// Where a dropped annotation is shown until the backend delivers it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Dropped {
    id: AnnotId,
    rect: Rect,
    at: f64,
}

/// The smallest a resized annotation gets, in screen points.
const MIN_SIDE: f32 = 12.0;
/// The grab area of a corner handle, in points.
const HANDLE: f32 = 26.0;

fn corner(r: Rect, i: usize) -> Vec2 {
    match i {
        0 => r.min,
        1 => vec2(r.max.x, r.min.y),
        2 => r.max,
        _ => vec2(r.min.x, r.max.y),
    }
}

impl Annotator {
    /// The frame of the selected annotation, and what moves and resizes it.
    pub(super) fn selection_overlay(
        &mut self,
        ui: &mut Ui,
        map: &dyn PageMap,
        host: &mut dyn EditHost,
        annots: &[Annot],
    ) {
        let Some(id) = self.selected else { return };
        let Some(sel) = annots.iter().find(|a| a.id == id) else {
            self.selected = None;
            self.drag = None;
            return;
        };
        let page = sel.id.page;
        // The dropped frame stays until the document shows the annotation
        // where it was put.
        let now = ui.ctx.time;
        let near = |a: Rect, b: Rect| (a.min - b.min).length() < 0.6 && (a.max - b.max).length() < 0.6;
        if self.dropped.is_some_and(|d| d.id != id || near(sel.rect, d.rect) || now - d.at > 3.0) {
            self.dropped = None;
        }
        let tool_ok = self.tool.is_none_or(super::Tool::in_markup)
            || (self.tool == Some(super::Tool::FillSign) && sel.kind.is_fill());
        let editable = tool_ok && host.can_annotate() && !sel.locked && !sel.kind.is_markup();
        let drag = self.drag.filter(|d| d.id == id);
        let dropped = self.dropped.filter(|d| d.id == id);
        let base = dropped.map_or(sel.rect, |d| d.rect);
        let shown = drag.map_or(base, |d| d.now);
        // The selection's frame, at the annotation or where it is being put.
        let offset = shown.min - sel.rect.min;
        paint::selection(ui, map, sel, offset);
        if !editable || map.page_rect(page).is_none() {
            return;
        }
        let scale = map.scale(page).max(1e-3);
        let screen = map.rect_to_screen(page, base);
        let area = if sel.kind.is_note() {
            Rect::from_center_size(
                map.to_screen(page, paint::note_center(sel) + (base.min - sel.rect.min)),
                Vec2::splat(44.0),
            )
        } else {
            screen.expand(14.0)
        };
        let move_id = Id::new(("annotate move", id.page, id.index));
        let r = ui.interact(move_id, area, Sense::Drag);
        let pointer = r.pointer.or(ui.ctx.input.pointer);
        if r.pressed
            && let Some(p) = pointer
        {
            self.drag = Some(Drag { id, mode: Mode::Move, origin: p, rect: base, now: base, moved: false });
        }
        // The corners of resizable ones.
        if sel.kind.resizable() {
            let at = drag.map_or(base, |d| d.now);
            let lift_id = Id::new(("annotate handle", id.page, id.index));
            for i in 0..4 {
                let c = map.to_screen(page, corner(at, i));
                let hr =
                    ui.interact(lift_id.with(i), Rect::from_center_size(c, Vec2::splat(HANDLE)), Sense::Drag);
                let lift = ui.ctx.animate_bool(lift_id.with(("lift", i)), hr.held, Tuning::PRESS);
                if hr.pressed
                    && let Some(p) = hr.pointer
                {
                    self.drag = Some(Drag {
                        id,
                        mode: Mode::Corner(i),
                        origin: p,
                        rect: base,
                        now: base,
                        moved: false,
                    });
                }
                let room = map.rect_to_screen(page, at).size();
                paint::handle(ui, c, lift, room.x.min(room.y));
            }
        }
        let Some(mut d) = self.drag.filter(|d| d.id == id) else { return };
        let held = ui.ctx.input.down;
        if let Some(p) = pointer {
            match d.mode {
                Mode::Move => {
                    let delta = (p - d.origin) / scale;
                    d.now = d.rect.translate(delta);
                }
                Mode::Corner(i) => {
                    let opposite = corner(d.rect, (i + 2) % 4);
                    let min = MIN_SIDE / scale;
                    let mut q = map.to_page(page, p);
                    // The dragged corner keeps its side of the opposite one.
                    let dx = if corner(d.rect, i).x >= opposite.x { 1.0 } else { -1.0 };
                    let dy = if corner(d.rect, i).y >= opposite.y { 1.0 } else { -1.0 };
                    q.x = if dx > 0.0 { q.x.max(opposite.x + min) } else { q.x.min(opposite.x - min) };
                    q.y = if dy > 0.0 { q.y.max(opposite.y + min) } else { q.y.min(opposite.y - min) };
                    d.now = Rect { min: q.min(opposite), max: q.max(opposite) };
                }
            }
            if (p - d.origin).length() > 2.0 {
                d.moved = true;
            }
        }
        if held {
            ui.ctx.request_repaint();
            self.drag = Some(d);
        } else {
            self.drag = None;
            if d.moved {
                // Both corners have to stay on the page.
                let size = map.page_size(page);
                let inside = d.now.min.x >= -1.0
                    && d.now.min.y >= -1.0
                    && d.now.max.x <= size.x + 1.0
                    && d.now.max.y <= size.y + 1.0;
                match d.mode {
                    Mode::Move => {
                        host.edit(id, Edit::Move(d.now.min - d.rect.min));
                        self.dropped = Some(Dropped { id, rect: d.now, at: now });
                    }
                    Mode::Corner(_) if inside => {
                        host.edit(id, Edit::Resize(d.now));
                        self.dropped = Some(Dropped { id, rect: d.now, at: now });
                    }
                    Mode::Corner(_) => {}
                }
            }
        }
        if d.moved {
            let r = map.rect_to_screen(page, d.now);
            let framed = if sel.kind.is_note() {
                Rect::from_center_size(
                    map.to_screen(page, paint::note_center(sel) + (d.now.min - sel.rect.min)),
                    Vec2::splat(paint::NOTE + 6.0),
                )
            } else {
                r
            };
            paint::dashed_frame(ui, framed);
        } else if let Some(dr) = dropped {
            let r = map.rect_to_screen(page, dr.rect);
            if !sel.kind.is_note() {
                paint::dashed_frame(ui, r);
            }
        }
    }
}
