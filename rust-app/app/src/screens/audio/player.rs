//! The player bar of Read aloud: a glass bar with the voice badge, the title
//! and where it is reading, the speed menu, a wavy progress line, and the
//! transport (back 15 seconds, play or pause, forward 15 seconds) with Stop at
//! the corner. It owns no state: the caller says what is playing and takes
//! what was tapped, so the PDF viewer can show the same bar over its pages.

use rust_glass::prelude::*;
use rust_glass::accessibility::Role;
use rust_glass::widgets::menu::{MenuButton, MenuItem};
use rust_glass::widgets::panel::Panel;
use rust_glass::widgets::popup::{glyph_alpha, hand_over, popup_from, publish_fill, fill_alpha};
use rust_glass::widgets::press::flat_press;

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
    // A column in the middle of a wide window.
    let w = (area.width() - 24.0).min(560.0);
    Rect::from_min_size(vec2(area.center().x - w * 0.5, area.max.y - 8.0 - HEIGHT), vec2(w, HEIGHT))
}

/// The viewer's accessory: its height, and the speed menu's width and rows
/// (the rest under More).
pub const ACCESSORY_H: f32 = 68.0;
const SPEED_W: f32 = 160.0;
const COMMON: [usize; 4] = [2, 3, 4, 6];

/// A flat button on the accessory's glass: its hit area, whether it was
/// tapped, and the scale to draw at.
fn flat(ui: &mut Ui, id: Id, at: Vec2, size: f32, label: &str) -> (bool, f32) {
    let r = Rect::from_center_size(at, Vec2::splat(size));
    let res = ui.interact(id, r, Sense::Click);
    let k = flat_press(ui.ctx, &res);
    ui.ctx.focusable(id);
    if let Some(n) = ui.access(id, Role::Button, r) {
        n.label(label);
    }
    if res.clicked {
        ui.ctx.haptic(Feel::Tap);
    }
    (res.clicked, k)
}

impl Bar<'_> {
    /// Read aloud over the viewer's bottom groups: one capsule of glass with
    /// flat buttons on it (back, play, forward; title and page; speed; stop)
    /// and the progress along its foot. `appear` runs from 0 to 1.
    pub fn accessory(self, ctx: &mut Context, area: Rect, appear: f32) -> Out {
        let mut out = Out::default();
        if appear <= 0.002 {
            return out;
        }
        let side = if area.width() >= 400.0 { 28.0 } else { 16.0 };
        let extra = if self.problem.is_some() { 20.0 } else { 0.0 };
        let h = ACCESSORY_H + extra;
        let r = Rect::from_min_size(
            vec2(area.min.x + side, area.max.y - 2.0 - h + (1.0 - appear) * 12.0),
            vec2(area.width() - 2.0 * side, h),
        );
        let id = Id::new("read aloud accessory");
        let layer = ctx.layer(id, Order::Bar);
        ctx.interact(id.with("block"), r, Rect::EVERYTHING, layer, Sense::Hover);
        let mut g = Glass::new(r, Corner::Radius(ACCESSORY_H * 0.5), ctx.theme.regular).presence(appear);
        let a = ctx.prepare_glass(id, &mut g, true);
        ctx.painter(layer, Rect::EVERYTHING).glass(&g);
        let mut ui = Ui::new(ctx, layer, id, r);
        ui.surface = a.surface();
        ui.opacity = appear.clamp(0.0, 1.0);
        let ink = ui.surface.text_color();
        let cy = r.min.y + 30.0;

        // The transport, at the leading end.
        let skip = [
            (r.min.x + 30.0, Line::RotateCcw, "read_aloud_back_15"),
            (r.min.x + 118.0, Line::RotateCw, "read_aloud_forward_15"),
        ];
        for (i, (x, icon, key)) in skip.into_iter().enumerate() {
            let c = vec2(x, cy);
            let (hit, k) = flat(&mut ui, id.with(key), c, 40.0, crate::i18n::tr(key));
            line_icons::draw(&mut ui, c, 24.0 * k, icon, ink);
            let l = ui.layout_text("15", &TextStyle::new(7.5).weight(Weight::Semibold));
            ui.painter().text(c + vec2(0.0, 0.5) - l.size * 0.5, &l, ink);
            if hit && i == 0 {
                out.back = true;
            } else if hit {
                out.forward = true;
            }
        }
        let (icon, label) = if self.playing {
            (Line::Pause, crate::i18n::tr("common_pause"))
        } else if self.finished {
            (Line::Restart, crate::i18n::tr("read_aloud_read_again"))
        } else {
            (Line::Play, crate::i18n::tr("common_play"))
        };
        let c = vec2(r.min.x + 74.0, cy);
        let (hit, k) = flat(&mut ui, id.with("play"), c, 44.0, label);
        ui.painter().fill(Rect::from_center_size(c, Vec2::splat(42.0 * k)), Corner::Capsule, SKY);
        line_icons::draw(&mut ui, c, 20.0 * k, icon, Color::WHITE);
        out.toggle = hit;

        // Stop at the far end, the speed before it.
        let c = vec2(r.max.x - 24.0, cy);
        let (hit, k) = flat(&mut ui, id.with("stop"), c, 36.0, crate::i18n::tr("read_aloud_stop_reading"));
        ui.painter().icon(c, 14.0 * k, Icon::Close, ink);
        out.stop = hit;
        let pill = Rect::from_min_size(vec2(r.max.x - 44.0 - 46.0, cy - 15.0), vec2(46.0, 30.0));
        self.speed_menu(&mut ui, id.with("speed"), pill, &mut out);

        // The title and where it is, in what is left.
        let x = r.min.x + 148.0;
        let width = pill.min.x - 8.0 - x;
        if width > 24.0 {
            let t = ui.layout_text(self.title, &Face::Jakarta(600).at(14.0).truncate(width));
            let c = ui.layout_text(self.caption, &TextStyle::new(11.5).truncate(width));
            let ty = cy - (t.size.y + c.size.y) * 0.5;
            ui.painter().text(vec2(x, ty), &t, ink);
            ui.painter().text(vec2(x, ty + t.size.y), &c, ink.fade(0.65));
        }
        let wave = Rect::from_min_size(
            vec2(r.min.x + 30.0, r.min.y + ACCESSORY_H - 13.0),
            vec2(r.width() - 60.0, 7.0),
        );
        waveform::wavy(&mut ui, wave, self.progress, self.phase, SKY, ink.fade(0.14));
        if let Some(p) = self.problem {
            let l = ui.layout_text(p, &TextStyle::new(11.5).truncate(r.width() - 40.0));
            ui.painter().text(vec2(r.center().x - l.size.x * 0.5, r.max.y - 22.0), &l, waveform::TOMATO);
        }
        out
    }

    /// The speed on a flat capsule; its menu grows out of it.
    fn speed_menu(&self, ui: &mut Ui, id: Id, pill: Rect, out: &mut Out) {
        let ink = ui.surface.text_color();
        let res = ui.interact(id.with("button"), pill, Sense::Click);
        let k = flat_press(ui.ctx, &res);
        ui.ctx.focusable(res.id);
        let label = speed_label(SPEEDS[self.speed.min(SPEEDS.len() - 1)]);
        if let Some(n) = ui.access(res.id, Role::Button, pill) {
            n.label(format!("Speed {label}"));
        }
        if res.clicked && !ui.ctx.popup_open(id) {
            ui.ctx.haptic(Feel::Tap);
            ui.ctx.set_popup(id, true);
        }
        let fill = ink.fade(0.09);
        ui.ctx.set(id.with("shape"), Some((ui.ctx.frame, pill)));
        if hand_over(ui.ctx, id) {
            publish_fill(ui.ctx, id, fill);
        }
        let (under, shown) = (fill_alpha(ui.ctx, id), glyph_alpha(ui.ctx, id, 0.22));
        let l = ui.layout_text(&label, &TextStyle::new(13.0).weight(Weight::Semibold));
        rust_glass::widgets::popup::above_morph(ui, id, |ui| {
            ui.painter().fill(pill.scale_from_center(k, k), Corner::Capsule, ink.fade(0.09 * under));
            ui.painter().text(pill.center() - l.size * 0.5, &l, ink.fade(shown));
        });
        let more_id = id.with("more");
        let mut more: bool = ui.ctx.get(more_id);
        let mut chosen = None;
        let speed = self.speed;
        popup_from(ui.ctx, id, pill, pill, SPEED_W, |m| {
            let mut row = |m: &mut Ui, i: usize| {
                if m.add(MenuItem::new(&speed_label(SPEEDS[i])).checked(i == speed)).clicked() {
                    chosen = Some(i);
                }
            };
            for i in COMMON {
                row(m, i);
            }
            if m.add(MenuItem::new("More").expands(more)).clicked() {
                more = !more;
            }
            if more {
                for i in (0..SPEEDS.len()).filter(|i| !COMMON.contains(i)) {
                    row(m, i);
                }
            }
        });
        if let Some(i) = chosen {
            out.speed = Some(i);
            ui.ctx.set_popup(id, false);
        }
        more &= ui.ctx.popup_open(id);
        ui.ctx.set(more_id, more);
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
                let mut close = false;
                ui.in_rect("read aloud speed", pill, |ui| {
                    let m = MenuButton::new(&label).chevron().menu_width(120.0).show(ui, |ui| {
                        for (i, s) in SPEEDS.iter().enumerate() {
                            if ui.add(MenuItem::new(&speed_label(*s)).checked(i == self.speed)).clicked() {
                                out.speed = Some(i);
                                close = true;
                            }
                        }
                    });
                    if close {
                        ui.ctx.set_popup(m.id, false);
                    }
                });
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
                out.back = skip(ui, cx - 76.0, Line::RotateCcw, crate::i18n::tr("read_aloud_back_15"));
                out.forward = skip(ui, cx + 76.0, Line::RotateCw, crate::i18n::tr("read_aloud_forward_15"));
                let (icon, label) = if self.playing {
                    (Line::Pause, crate::i18n::tr("common_pause"))
                } else if self.finished {
                    (Line::Restart, crate::i18n::tr("read_aloud_read_again"))
                } else {
                    (Line::Play, crate::i18n::tr("common_play"))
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
