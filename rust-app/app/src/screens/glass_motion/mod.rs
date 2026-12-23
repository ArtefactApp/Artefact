//! Liquid glass & motion: one page, laid out as the Kotlin one is (a stage of
//! controls, Glass, Button motion, Screen transitions, Reset), with the
//! controls of rust-glass's showcase: its Material Lab, its Motion & Haptics
//! page and the settings of its Settings page. Every control edits the live
//! `ctx.theme`, so the whole app follows at once.

mod graphs;
mod lab;
mod motion;
mod util;

#[cfg(test)]
mod captures;

use rust_glass::prelude::*;

use crate::kit::header;
use crate::kit::rows::{self, Row};
use crate::mock::Data;
use crate::shell::Nav;

/// The page is laid out for a phone below this width, in points.
const PHONE: f32 = 600.0;

pub struct State {
    lab: lab::Lab,
    motion: motion::Motion,
    /// The switch of the stage of buttons, which does nothing else.
    stage_on: bool,
}

impl Default for State {
    fn default() -> Self {
        Self { lab: lab::Lab::default(), motion: motion::Motion::default(), stage_on: true }
    }
}

pub fn show(state: &mut State, ctx: &mut Context, area: Rect, nav: &mut Nav, _data: &mut Data) {
    let phone = area.width() < PHONE;
    if header::page(ctx, area, "glass and motion page", "Liquid glass & motion", |ui| {
        stage(state, ui);
        lab::glass_section(&mut state.lab, ui);
        lab::accessibility_section(ui);
        lab::material_section(&mut state.lab, ui);
        motion::style_section(&mut state.motion, ui);
        motion::haptics_section(ui, phone);
        motion::press_section(&mut state.motion, ui);
        motion::menus_section(&mut state.motion, ui, nav, phone);
        motion::transitions_section(&mut state.motion, ui);
        reset(state, ui);
    }) {
        nav.back();
    }
}

/// A card of glass controls that already move the way the settings below say.
fn stage(state: &mut State, ui: &mut Ui) {
    ui.space(4.0);
    ui.card(|ui| {
        ui.spacing = 12.0;
        ui.horizontal(|ui| {
            ui.add(Button::new("Press me").prominent().long_press());
            ui.add(Button::icon_only(Icon::Star).long_press());
            ui.add(Button::new("Chip").long_press());
        });
        let label = "These buttons move the way you set them below. Press and hold them.";
        ui.add(Toggle::new(&mut state.stage_on).label(label));
    });
}

/// Puts every setting of this page back to the library's default.
fn reset(state: &mut State, ui: &mut Ui) {
    ui.space(10.0);
    rows::panel(ui, |ui, list| {
        let row = Row::new("Reset to defaults").icon(Icon::Backward, Color::RED);
        if list.nav(ui, row).clicked {
            let d = Theme::default();
            let t = &mut ui.ctx.theme;
            t.glass_style = d.glass_style;
            t.glass_tint = d.glass_tint;
            t.adaptive = d.adaptive;
            t.reduce_transparency = d.reduce_transparency;
            t.reduce_motion = d.reduce_motion;
            t.increase_contrast = d.increase_contrast;
            t.motion = d.motion;
            t.motion_duration = d.motion_duration;
            t.motion_curve = d.motion_curve;
            t.haptics = d.haptics;
            t.regular = d.regular;
            t.clear = d.clear;
            t.thick = d.thick;
            t.lens = d.lens;
            t.blob = d.blob;
            t.blob_labels = d.blob_labels;
            state.lab.reset();
            state.motion.reset();
            state.stage_on = true;
            ui.ctx.toast(Some(Icon::Check), "Reset to defaults");
        }
    });
}
