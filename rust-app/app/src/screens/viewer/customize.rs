//! Customize toolbar: which PDF tools sit on the dock and in what order; the
//! rest wait in More tools. The choice is kept in `ViewerPrefs::bar`.

use rust_glass::prelude::*;
use rust_glass::widgets::press::flat_press;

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
}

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
                "Tools on the bar, in order. Tap a row to move it between the bar and More tools.",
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
                    for (i, t) in bar.iter().enumerate() {
                        match line(ui, width, *t, true, i > 0, i + 1 < bar.len(), ink, sec) {
                            Some(Do::Toggle) => act = Some((i, true, 0)),
                            Some(Do::Up) => act = Some((i, true, -1)),
                            Some(Do::Down) => act = Some((i, true, 1)),
                            None => {}
                        }
                    }
                    ui.space(10.0);
                    header(ui, "More tools", sec);
                    for (i, t) in more.iter().enumerate() {
                        if let Some(Do::Toggle) = line(ui, width, *t, false, false, false, ink, sec) {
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
    Up,
    Down,
}

fn header(ui: &mut Ui, text: &str, color: Color) {
    ui.space(6.0);
    ui.styled_text(text, TextStyle::new(12.0).weight(Weight::Semibold), color);
    ui.space(4.0);
}

#[allow(clippy::too_many_arguments)]
fn line(ui: &mut Ui, width: f32, t: QuickTool, on_bar: bool, up: bool, down: bool, ink: Color, sec: Color) -> Option<Do> {
    let id = ui.next_id();
    let rect = ui.allocate(vec2(width, 46.0));
    let res = ui.interact(id, rect, Sense::Click);
    let k = flat_press(ui.ctx, &res);
    let u = Rect::from_center_size(vec2(rect.max.x - 76.0, rect.center().y), vec2(44.0, 44.0));
    let d = Rect::from_center_size(vec2(rect.max.x - 28.0, rect.center().y), vec2(44.0, 44.0));
    let ur = if on_bar && up { Some(ui.interact(id.with("up"), u, Sense::Click)) } else { None };
    let dr = if on_bar && down { Some(ui.interact(id.with("down"), d, Sense::Click)) } else { None };
    let name = ui.layout_text(t.title(), &TextStyle::new(15.0).weight(Weight::Medium));
    let state = ui.layout_text(if on_bar { "Remove" } else { "Add" }, &TextStyle::new(12.0));
    let a = ui.layout_text("Up", &TextStyle::new(12.0));
    let b = ui.layout_text("Down", &TextStyle::new(12.0));
    let mut p = ui.painter();
    if k > 0.0 {
        p.fill(rect, 10.0, ink.alpha(0.07 * k));
    }
    let cy = rect.center().y;
    p.text(vec2(rect.min.x + 8.0, cy - name.size.y * 0.5), &name, ink);
    let sx = if on_bar { rect.max.x - 160.0 - state.size.x } else { rect.max.x - 10.0 - state.size.x };
    p.text(vec2(sx, cy - state.size.y * 0.5), &state, sec);
    if ur.is_some() {
        p.text(vec2(u.center().x - a.size.x * 0.5, cy - a.size.y * 0.5), &a, sec);
    }
    if dr.is_some() {
        p.text(vec2(d.center().x - b.size.x * 0.5, cy - b.size.y * 0.5), &b, sec);
    }
    if ur.as_ref().is_some_and(|r| r.clicked) {
        return Some(Do::Up);
    }
    if dr.as_ref().is_some_and(|r| r.clicked) {
        return Some(Do::Down);
    }
    res.clicked.then_some(Do::Toggle)
}
