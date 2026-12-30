//! The map as an outline (Kotlin `MindOutline`): every idea a line, stepped in
//! under the one it belongs to and typed where it is, with keys at the foot to
//! step a line in or out and to go back to the map.

use rust_glass::prelude::*;

use super::model::{self, Row};
use crate::mock::MindMap;

/// What the outline asks of the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ask {
    In(usize),
    Out(usize),
    New(usize),
    Close,
}

/// How far a line steps in per level, and a line's height.
const STEP: f32 = 22.0;
const ROW: f32 = 40.0;

#[derive(Default)]
pub struct Outline {
    /// The line last typed in.
    pub at: usize,
    /// The line to take the keyboard.
    pub focus: Option<usize>,
}

impl Outline {
    /// The list in `area`, between the top bar and the keys. Returns `true`
    /// when a line's words changed.
    pub fn show(&mut self, ctx: &mut Context, area: Rect, map: &mut MindMap, rtl: bool, asks: &mut Vec<Ask>) -> bool {
        let rows: Vec<Row> = model::outline_rows(&map.nodes);
        let list = Rect { min: vec2(area.min.x + 12.0, area.min.y + 72.0), max: vec2(area.max.x - 12.0, area.max.y - 76.0) };
        let mut changed = false;
        region(ctx, "mind map outline", list, |ui| {
            ScrollArea::new().id("mind map outline rows").hide_bars().fade(16.0, 24.0).show(ui, |ui| {
                for row in &rows {
                    let n = row.node;
                    let width = ui.available_width();
                    let r = ui.allocate(vec2(width, ROW));
                    let step = (row.depth.min(8) as f32) * STEP;
                    let ink = ui.surface.text_color();
                    let dot_x = if rtl { r.max.x - step - 8.0 } else { r.min.x + step + 8.0 };
                    let dot = Rect::from_center_size(vec2(dot_x, r.center().y), Vec2::splat(7.0));
                    let colour = if n == 0 { ink } else { Color::hex(map.nodes[n].color) };
                    ui.painter().fill(dot, Corner::Capsule, colour);
                    let field = if rtl {
                        Rect { min: r.min, max: vec2(dot_x - 8.0, r.max.y) }
                    } else {
                        Rect { min: vec2(dot_x + 8.0, r.min.y), max: r.max }
                    };
                    let mut text = map.nodes[n].text.clone();
                    // A TextEdit is a control high, a little less than the row.
                    let middle =
                        Rect::from_center_size(field.center(), vec2(field.width(), ui.ctx.theme.control_height));
                    ui.in_rect(("outline row", n), middle, |ui| {
                        let hint = if n == 0 { crate::i18n::tr("mindmap_root_hint") } else { crate::i18n::tr("mindmap_node_hint") };
                        let edit = ui.add(TextEdit::new(&mut text).hint(hint).frameless().width(field.width()));
                        if self.focus == Some(n) {
                            self.focus = None;
                            ui.ctx.set_focus(Some(edit.id));
                        }
                        if edit.focused {
                            self.at = n;
                            if ui.ctx.input.take_key(rust_glass::input::Key::Enter) {
                                asks.push(Ask::New(n));
                            }
                        }
                    });
                    let text = text.replace(['\n', '\r'], " ");
                    if text != map.nodes[n].text {
                        model::set_text(map, n, &text);
                        changed = true;
                    }
                }
            });
        });
        let keys = Rect { min: vec2(area.min.x + 12.0, area.max.y - 62.0), max: vec2(area.max.x - 12.0, area.max.y - 10.0) };
        let at = self.at.min(map.nodes.len().saturating_sub(1));
        region(ctx, "mind map outline keys", keys, |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing = 8.0;
                if ui.add(Button::new(crate::i18n::tr("mindmap_outdent"))).clicked() {
                    asks.push(Ask::Out(at));
                }
                if ui.add(Button::new(crate::i18n::tr("mindmap_indent"))).clicked() {
                    asks.push(Ask::In(at));
                }
                if ui.add(Button::icon_only(Icon::Plus)).clicked() {
                    asks.push(Ask::New(at));
                }
                if ui.add(Button::new(crate::i18n::tr("mindmap_map_view")).prominent()).clicked() {
                    asks.push(Ask::Close);
                }
            });
        });
        changed
    }
}
