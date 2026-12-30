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

/// The Legacy glass style, for screens that test it.
#[cfg(test)]
pub fn legacy_style() -> GlassStyle {
    lab::LEGACY
}

pub fn show(state: &mut State, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data) {
    // Experimental liquid glass ignores the style, so Legacy has nothing to
    // put back while it is on (and Increase Contrast is Apple's).
    let experimental = ctx.theme.experimental_glass;
    if data.glass_legacy && !experimental {
        lab::enforce_legacy(ctx);
    }
    let phone = area.width() < PHONE;
    if header::page(ctx, area, "glass and motion page", "Liquid glass & motion", |ui| {
        lab::experimental_section(ui);
        stage(state, ui);
        lab::glass_section(&mut state.lab, ui, &mut data.glass_legacy);
        lab::accessibility_section(ui, data.glass_legacy && !ui.ctx.theme.experimental_glass);
        lab::material_section(
            &mut state.lab,
            ui,
            data.glass_legacy,
            &mut data.glass_advanced,
            &mut data.glass_custom,
        );
        motion::style_section(&mut state.motion, ui);
        motion::haptics_section(ui, phone);
        motion::press_section(&mut state.motion, ui);
        motion::menus_section(&mut state.motion, ui, nav, phone);
        motion::transitions_section(&mut state.motion, ui);
        reset(state, ui, data);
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
fn reset(state: &mut State, ui: &mut Ui, data: &mut Data) {
    ui.space(10.0);
    rows::panel(ui, |ui, list| {
        let row = Row::new("Reset to defaults").icon(Icon::Backward, Color::RED);
        if list.nav(ui, row).clicked {
            data.glass_legacy = false;
            data.glass_advanced = false;
            data.glass_custom = crate::launch::default_glasses();
            let d = Theme::default();
            let t = &mut ui.ctx.theme;
            t.experimental_glass = d.experimental_glass;
            t.legacy_glass = d.legacy_glass;
            t.legacy_surface = d.legacy_surface;
            t.legacy_shadows = d.legacy_shadows;
            t.experimental_shadows = d.experimental_shadows;
            t.experimental_tint = d.experimental_tint;
            t.experimental_refraction = d.experimental_refraction;
            t.experimental_depth = d.experimental_depth;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::Route;
    use crate::soft::Soft;

    /// The Kotlin Crystal's numbers, from `GlassStyle.Crystal` (saturation 1.7 on a default of 1.5).
    #[test]
    fn legacy_is_the_kotlin_crystal() {
        let l = lab::LEGACY;
        assert_eq!((l.blur, l.refraction_height, l.refraction_amount, l.tint), (0.3, 1.5, 1.6, 0.6));
        assert!(l.depth_effect && l.chromatic_aberration);
        assert!((l.saturation * 1.5 - 1.7).abs() < 1e-5);
    }

    #[test]
    fn legacy_puts_back_what_kotlin_never_had_and_keeps_doing_so() {
        let mut s = Soft::open(Route::GlassAndMotion);
        s.app.data.glass_legacy = true;
        s.ctx.theme.glass_tint = 0.9;
        s.ctx.theme.increase_contrast = true;
        s.ctx.theme.regular.blur = 99.0;
        s.wait(3);
        let d = Theme::default();
        assert_eq!(s.ctx.theme.glass_tint, d.glass_tint);
        assert!(!s.ctx.theme.increase_contrast);
        assert_eq!(s.ctx.theme.regular, d.regular);
        // Outside Legacy nothing is forced.
        s.app.data.glass_legacy = false;
        s.ctx.theme.glass_tint = 0.9;
        s.wait(3);
        assert_eq!(s.ctx.theme.glass_tint, 0.9);
    }
}
