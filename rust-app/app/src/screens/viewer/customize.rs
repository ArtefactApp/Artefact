//! Customize toolbar: which PDF tools sit on the dock and in what order; the
//! rest wait in More tools. The choice is kept in `ViewerPrefs::bar`.

use rust_glass::prelude::*;
use rust_glass::widgets::press::flat_press;

use super::icons;
use super::quick::{QuickTool, PDF_BAR, PDF_MORE};
use crate::mock::ViewerPrefs;

/// Every PDF tool the toolbar can hold.
fn all() -> Vec<QuickTool> {
    PDF_BAR.iter().chain(PDF_MORE.iter()).copied().collect()
}

/// The tools of the dock and of More tools for a PDF, with the choice applied.
pub fn arrangement(prefs: &ViewerPrefs) -> (Vec<QuickTool>, Vec<QuickTool>) {
    if prefs.bar.is_empty() {
        return (PDF_BAR.to_vec(), PDF_MORE.to_vec());
    }
    let every = all();
    let bar: Vec<QuickTool> =
        prefs.bar.iter().filter_map(|n| every.iter().copied().find(|t| t.label() == n)).collect();
    let more = every.iter().copied().filter(|t| !bar.contains(t)).collect();
    (bar, more)
}

#[derive(Default)]
pub struct Customize {
    pub open: bool,
    /// The tool being dragged by its grip, and how far past its row's middle.
    dragging: Option<QuickTool>,
    travel: f32,
}

/// A row's height.
const ROW: f32 = 46.0;

impl Customize {
    pub fn ui(&mut self, ctx: &mut Context, prefs: &mut ViewerPrefs) {
        if !self.open && !ctx.popup_open(Id::new("viewer customize")) {
            return;
        }
        let mut open = self.open;
        let w = (ctx.screen.width() - 16.0).min(480.0);
        let h = (ctx.screen.height() * 0.66).min(580.0);
        let (mut bar, mut more) = arrangement(prefs);
        let before = bar.clone();
        sheet(ctx, Id::new("viewer customize"), &mut open, w, h, |ui| {
            let ink = ui.surface.text_color();
            let sec = ui.surface.secondary_color();
            ui.styled_text("Customize toolbar", TextStyle::new(17.0).weight(Weight::Semibold), ink);
            ui.styled_text(
                "Tools on the bar, in order: drag the grip to reorder. Tap a row to move it between the bar and More tools.",
                TextStyle::new(13.0).wrap(ui.available_width() - 4.0),
                sec,
            );
            ui.space(8.0);
            let width = ui.available_width();
            let area_h = (ui.max_rect.max.y - ui.next_pos().y - 56.0).max(80.0);
            ScrollArea::new().id("viewer customize scroll").height(area_h).hide_bars().fade(12.0, 12.0).show(
                ui,
                |ui| {
                    ui.spacing = 0.0;
                    header(ui, "On the bar", sec);
                    let mut act = None;
                    let lifted = self.dragging;
                    let mut grip = None;
                    for (i, t) in bar.iter().enumerate() {
                        let still = lifted.is_some_and(|d| d != *t);
                        match line(ui, width, *t, true, false, false, lifted == Some(*t), still, ink, sec) {
                            Some(Do::Toggle) => act = Some((i, true, 0)),
                            Some(Do::Drag(dy, held)) => grip = Some((i, *t, dy, held)),
                            None => {}
                        }
                    }
                    // Dragging a grip: the tool follows the finger row by row.
                    match grip {
                        Some((i, t, dy, true)) => {
                            if self.dragging != Some(t) {
                                self.dragging = Some(t);
                                self.travel = 0.0;
                            }
                            self.travel += dy;
                            if self.travel > ROW * 0.5 && i + 1 < bar.len() {
                                self.travel -= ROW;
                                act = Some((i, true, 1));
                            } else if self.travel < -ROW * 0.5 && i > 0 {
                                self.travel += ROW;
                                act = Some((i, true, -1));
                            }
                        }
                        Some((_, _, _, false)) => self.dragging = None,
                        None => {
                            if !ui.ctx.input.down {
                                self.dragging = None;
                            }
                        }
                    }
                    ui.space(10.0);
                    header(ui, "More tools", sec);
                    for (i, t) in more.iter().enumerate() {
                        if let Some(Do::Toggle) = line(ui, width, *t, false, false, false, false, false, ink, sec) {
                            act = Some((i, false, 0));
                        }
                    }
                    if let Some((i, on_bar, d)) = act {
                        match (on_bar, d) {
                            (true, 0) => {
                                if bar.len() > 1 {
                                    let t = bar.remove(i);
                                    more.insert(0, t);
                                }
                            }
                            (true, d) => {
                                let j = (i as i32 + d) as usize;
                                bar.swap(i, j);
                            }
                            (false, _) => {
                                let t = more.remove(i);
                                bar.push(t);
                            }
                        }
                        ui.ctx.haptic(Feel::Tick);
                    }
                },
            );
            ui.space(8.0);
            if ui.add(Button::new("Reset").width(ui.available_width())).clicked() {
                bar = PDF_BAR.to_vec();
                ui.ctx.haptic(Feel::Tap);
            }
        });
        if bar != before {
            prefs.bar = bar.iter().map(|t| t.label().to_string()).collect();
        }
        self.open = open;
    }
}

enum Do {
    Toggle,
    /// The grip moved by this much, and is still held.
    Drag(f32, bool),
}

fn header(ui: &mut Ui, text: &str, color: Color) {
    ui.space(6.0);
    ui.styled_text(text, TextStyle::new(12.0).weight(Weight::Semibold), color);
    ui.space(4.0);
}

#[allow(clippy::too_many_arguments)]
fn line(
    ui: &mut Ui,
    width: f32,
    t: QuickTool,
    on_bar: bool,
    _up: bool,
    _down: bool,
    lifted: bool,
    jiggle: bool,
    ink: Color,
    sec: Color,
) -> Option<Do> {
    let id = Id::new(("viewer customize row", t.label()));
    let rect = ui.allocate(vec2(width, ROW));
    let res = ui.interact(id, rect, Sense::Click);
    let k = flat_press(ui.ctx, &res);
    // The grip at the end of a row on the bar: drag it to reorder.
    let grip = Rect::from_center_size(vec2(rect.max.x - 26.0, rect.center().y), vec2(48.0, ROW));
    let gr = on_bar.then(|| ui.interact(id.with("grip"), grip, Sense::Drag));
    if let Some(g) = &gr
        && (g.pressed || g.held)
    {
        ui.ctx.claim_touch(id.with("grip"));
    }
    let lift = ui.ctx.animate_bool(id.with("lift"), lifted, Tuning::PRESS);
    let name = ui.layout_text(t.title(), &TextStyle::new(15.0).weight(Weight::Medium));
    let state = ui.layout_text(if on_bar { "Remove" } else { "Add" }, &TextStyle::new(12.0));
    let cy = rect.center().y;
    {
        let mut p = ui.painter();
        if lift > 0.0 {
            p.fill(rect.expand2(vec2(4.0, 0.0)), 12.0, ink.alpha(0.1 * lift));
        } else if k > 0.0 {
            p.fill(rect, 10.0, ink.alpha(0.07 * k));
        }
    }
    // The other tools sway a little while one is carried.
    let turn = if jiggle { 0.05 * (ui.ctx.time as f32 * 16.0 + t.label().len() as f32).sin() } else { 0.0 };
    if jiggle {
        ui.ctx.request_repaint();
    }
    icons::draw(ui, vec2(rect.min.x + 22.0, cy), 20.0, t.glyph(), ink, turn);
    let mut p = ui.painter();
    p.text(vec2(rect.min.x + 44.0, cy - name.size.y * 0.5), &name, ink);
    let sx = if on_bar { grip.min.x - 8.0 - state.size.x } else { rect.max.x - 10.0 - state.size.x };
    p.text(vec2(sx, cy - state.size.y * 0.5), &state, sec);
    if on_bar {
        for dy in [-4.0f32, 0.0, 4.0] {
            p.line(vec2(grip.center().x - 7.0, cy + dy), vec2(grip.center().x + 7.0, cy + dy), 2.0, sec.fade(0.7));
        }
    }
    if let Some(g) = gr
        && (g.held || g.released)
    {
        return Some(Do::Drag(g.delta.y, g.held));
    }
    res.clicked.then_some(Do::Toggle)
}
