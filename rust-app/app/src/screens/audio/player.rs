//! The player bar of Read aloud: a glass bar with the voice badge, the title
//! and where it is reading, the speed menu, a wavy progress line, and the
//! transport (back 15 seconds, play or pause, forward 15 seconds) with Stop at
//! the corner. It owns no state: the caller says what is playing and takes
//! what was tapped, so the PDF viewer can show the same bar over its pages.

use rust_glass::prelude::*;
use rust_glass::widgets::menu::{MenuButton, MenuItem};
use rust_glass::widgets::panel::Panel;

use super::waveform::{self, SKY};
use crate::kit::fonts::Face;
use crate::kit::line_group::LineButton;
use crate::kit::line_icons::{self, Line};

/// The speeds of the menu.
pub const SPEEDS: [f32; 7] = [0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0];

/// "1.0x" or "1.25x": one decimal when the speed has no more.
pub fn speed_label(speed: f32) -> String {
    let tenths = speed * 10.0;
    if (tenths - tenths.round()).abs() < 1e-4 { format!("{speed:.1}x") } else { format!("{speed:.2}x") }
}

/// How tall the bar is.
pub const HEIGHT: f32 = 150.0;

/// What the bar shows.
pub struct Bar<'a> {
    pub title: &'a str,
    pub caption: &'a str,
    pub playing: bool,
    pub finished: bool,
    pub speed: usize,
    /// The progress drawn, 0 to 1 (the caller eases it).
    pub progress: f32,
    /// How far the wave has drifted, in radians.
    pub phase: f32,
    /// A problem to show under the transport, in Tomato.
    pub problem: Option<&'a str>,
}

/// What was tapped.
#[derive(Default, Debug, PartialEq)]
pub struct Out {
    pub toggle: bool,
    pub back: bool,
    pub forward: bool,
    pub stop: bool,
    pub speed: Option<usize>,
}

/// The rectangle of the bar at the foot of `area`.
pub fn rect(area: Rect) -> Rect {
    Rect::from_min_size(vec2(area.min.x + 12.0, area.max.y - 8.0 - HEIGHT), vec2(area.width() - 24.0, HEIGHT))
}

impl Bar<'_> {
    fn speed_menu(&self, ui: &mut Ui, pill: Rect, label: &str) -> Option<usize> {
        let mut picked = None;
        let mut close = false;
        ui.in_rect("read aloud speed", pill, |ui| {
            let m = MenuButton::new(label).chevron().menu_width(120.0).show(ui, |ui| {
                for (i, s) in SPEEDS.iter().enumerate() {
                    if ui.add(MenuItem::new(&speed_label(*s)).checked(i == self.speed)).clicked() {
                        picked = Some(i);
                        close = true;
                    }
                }
            });
            if close {
                ui.ctx.set_popup(m.id, false);
            }
        });
        picked
    }

    /// A selection ends on its own. Keep the controls on one row, without skips.
    pub fn show_selection(self, ctx: &mut Context, area: Rect) -> Out {
        let extra = if self.problem.is_some() { 22.0 } else { 0.0 };
        let height = 68.0 + extra;
        let width = (area.width() - 24.0).min(380.0);
        let r = Rect::from_center_size(vec2(area.center().x, area.max.y - height * 0.5 - 8.0), vec2(width, height));
        let mut out = Out::default();
        Panel::new("read selection", r).corner(30.0).material(ctx.theme.regular).padding(0.0).show(ctx, |ui| {
            let cy = r.min.y + 34.0;
            let pill = Rect::from_center_size(vec2(r.min.x + 56.0, cy), vec2(76.0, 36.0));
            out.speed = self.speed_menu(ui, pill, &speed_label(SPEEDS[self.speed.min(6)]));
            let play = Rect::from_center_size(vec2(r.center().x, cy), Vec2::splat(52.0));
            let (icon, label) = if self.playing { (Line::Pause, "Pause") } else { (Line::Play, "Play") };
            out.toggle = ui.in_rect("selection play", play, |ui| {
                ui.add(LineButton::new(icon, label).diameter(52.0).icon_size(24.0).tinted(SKY)).clicked()
            });
            let stop = Rect::from_center_size(vec2(r.max.x - 36.0, cy), Vec2::splat(44.0));
            out.stop = ui.in_rect("selection stop", stop, |ui| {
                ui.add(LineButton::new(Line::Stop, crate::i18n::tr("read_aloud_stop_reading")).diameter(44.0)).clicked()
            });
            if let Some(problem) = self.problem {
                let t = ui.layout_text(problem, &TextStyle::new(11.5).truncate(width - 36.0));
                ui.painter().text(vec2(r.min.x + 18.0, r.max.y - 22.0), &t, waveform::TOMATO);
            }
        });
        out
    }

    pub fn show(self, ctx: &mut Context, area: Rect) -> Out {
        // A problem gets its own line under the transport: the bar grows.
        let extra = if self.problem.is_some() { 22.0 } else { 0.0 };
        let r = rect(area).translate(vec2(0.0, -extra));
        let panel = Rect::from_min_size(r.min, vec2(r.width(), r.height() + extra));
        let mut out = Out::default();
        Panel::new("read aloud bar", panel).corner(30.0).material(ctx.theme.regular).padding(0.0).show(
            ctx,
            |ui| {
                let ink = ui.surface.text_color();
                // The header: badge, title and caption, speed.
                let top = r.min.y + 12.0;
                let badge = Rect::from_min_size(vec2(r.min.x + 14.0, top), Vec2::splat(36.0));
                ui.painter().fill(badge, Corner::Capsule, SKY);
                line_icons::draw(ui, badge.center(), 18.0, Line::Speech, Color::WHITE);
                let label = speed_label(SPEEDS[self.speed.min(SPEEDS.len() - 1)]);
                let pill_w = 76.0;
                let text_w = r.width() - 14.0 - 36.0 - 10.0 - 8.0 - pill_w - 12.0;
                let t = ui.layout_text(self.title, &Face::Jakarta(600).at(15.0).truncate(text_w));
                let c = ui.layout_text(self.caption, &TextStyle::new(11.5).truncate(text_w));
                let ty = badge.center().y - (t.size.y + c.size.y) * 0.5;
                ui.painter().text(vec2(badge.max.x + 10.0, ty), &t, ink);
                ui.painter().text(vec2(badge.max.x + 10.0, ty + t.size.y), &c, ink.fade(0.65));
                let pill = Rect::from_min_size(vec2(r.max.x - 12.0 - pill_w, top), vec2(pill_w, 36.0));
                out.speed = self.speed_menu(ui, pill, &label);
                // The wave.
                let wave =
                    Rect::from_min_size(vec2(r.min.x + 18.0, top + 36.0 + 10.0), vec2(r.width() - 36.0, 9.0));
                waveform::wavy(ui, wave, self.progress, self.phase, SKY, ink.fade(0.18));
                // The transport.
                let cy = wave.max.y + 8.0 + 28.0;
                let cx = r.center().x;
                let skip = |ui: &mut Ui, x: f32, icon: Line, label: &str| {
                    ui.in_rect(
                        label.to_string(),
                        Rect::from_center_size(vec2(x, cy), Vec2::splat(46.0)),
                        |ui| {
                            ui.add(LineButton::new(icon, label).diameter(46.0).icon_size(26.0).badge("15"))
                                .clicked()
                        },
                    )
                };
                out.back = skip(ui, cx - 76.0, Line::RotateCcw, "Back 15 seconds");
                out.forward = skip(ui, cx + 76.0, Line::RotateCw, "Forward 15 seconds");
                let (icon, label) = if self.playing {
                    (Line::Pause, "Pause")
                } else if self.finished {
                    (Line::Restart, "Read again")
                } else {
                    (Line::Play, "Play")
                };
                out.toggle = ui.in_rect(
                    "read aloud play",
                    Rect::from_center_size(vec2(cx, cy), Vec2::splat(56.0)),
                    |ui| {
                        ui.add(LineButton::new(icon, label).diameter(56.0).icon_size(25.0).tinted(SKY))
                            .clicked()
                    },
                );
                // Stop, in the corner.
                let stop = Rect::from_center_size(
                    vec2(r.max.x - 12.0 - 17.0, r.max.y - 10.0 - 17.0),
                    Vec2::splat(34.0),
                );
                out.stop = ui.in_rect("read aloud stop", stop, |ui| {
                    ui.add(LineButton::new(Line::Stop, crate::i18n::tr("read_aloud_stop_reading")).diameter(34.0).icon_size(13.0))
                        .clicked()
                });
                if let Some(p) = self.problem {
                    let l = ui.layout_text(p, &TextStyle::new(11.5));
                    ui.painter().text(vec2(r.min.x + 18.0, r.max.y + 2.0), &l, waveform::TOMATO);
                }
            },
        );
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speeds_read_like_the_kotlin_labels() {
        assert_eq!(speed_label(0.5), "0.5x");
        assert_eq!(speed_label(1.0), "1.0x");
        assert_eq!(speed_label(0.75), "0.75x");
        assert_eq!(speed_label(1.25), "1.25x");
        assert_eq!(speed_label(2.0), "2.0x");
    }
}
