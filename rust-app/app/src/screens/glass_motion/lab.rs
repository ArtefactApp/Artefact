//! Glass: the style every glass wears, the accessibility switches that change
//! it, taken over from the showcase pages
//! `lab.rs` and `settings.rs`. They edit the live `ctx.theme`, so the whole
//! app follows.

use crate::i18n::tr;
use rust_glass::prelude::*;

use super::util::{Param, card, group, hint, section};
use crate::kit::rows::{self, Row};


/// The glass of the Kotlin app's Crystal (`GlassStyle.Crystal`): blur 0.3, lens
/// 1.5 high and 1.6 strong, domed, a prismatic rim, milkiness 0.6. Kotlin's
/// saturation is absolute (default 1.5, Crystal 1.7); rust-glass's multiplies.
pub const LEGACY: GlassStyle = GlassStyle {
    blur: 0.3,
    refraction_height: 1.5,
    refraction_amount: 1.6,
    depth_effect: true,
    chromatic_aberration: true,
    saturation: 1.7 / 1.5,
    brightness: 0.0,
    tint: 0.6,
    highlight: 1.0,
};

/// Kotlin's own saturation slider runs 0.5 to 2.5 (default 1.5); as rust-glass's multiplier.
const LEGACY_SATURATION: (f32, f32) = (0.5 / 1.5, 2.5 / 1.5);

/// What Legacy leaves out, because the Kotlin app has no such setting: the
/// system wide clear-to-tinted glass, Increase Contrast and the Material lab's
/// materials are put back to the library's defaults, and the page greys
/// their controls. Called every frame while Legacy is on.
pub fn enforce_legacy(ctx: &mut Context) {
    let d = Theme::default();
    let t = &mut ctx.theme;
    t.glass_tint = d.glass_tint;
    t.increase_contrast = false;
    t.regular = d.regular;
    t.clear = d.clear;
    t.thick = d.thick;
    t.lens = d.lens;
    t.blob = d.blob;
    t.blob_labels = d.blob_labels;
}

#[derive(Default)]
pub struct Lab {
    /// The glass style last picked, lit while one tuned by hand matches none.
    last_style: usize,
}

impl Lab {
    /// The lens as it starts.
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// Experimental liquid glass, the first row of the page: Apple's iOS 26 glass
/// as measured, in place of the glass style, its fine-tune and the Material
/// lab, which stay as they were and are greyed while it is on.
pub fn experimental_section(ui: &mut Ui) {
    ui.space(4.0);
    rows::panel(ui, |ui, list| {
        let mut on = ui.ctx.theme.experimental_glass;
        let row = Row::new(tr("rs_experimental_glass"))
            .icon(Icon::Layers, Color::BLUE)
            .note(tr("rs_experimental_glass_note"))
            .tint(Color::TEAL);
        if list.toggle(ui, row, &mut on) {
            ui.ctx.theme.experimental_glass = on;
            if on {
                ui.ctx.theme.legacy_glass = false;
            }
        }
        let mut theirs = ui.ctx.theme.legacy_glass;
        let row = Row::new("Legacy liquid glass")
            .icon(Icon::Drop, Color::BLUE)
            .note("Clear buttons with a bent edge. Coloured buttons stay as they are.")
            .tint(Color::TEAL);
        if list.toggle(ui, row, &mut theirs) {
            ui.ctx.theme.legacy_glass = theirs;
            if theirs {
                ui.ctx.theme.experimental_glass = false;
            }
        }
    });
    if ui.ctx.theme.legacy_glass {
        card(ui, |ui| {
            let mut picked = usize::from(ui.ctx.theme.legacy_surface > 0.0);
            let width = ui.available_width();
            if ui.add(Segmented::new(&mut picked, &["Transparent", "Surface"]).width(width)).changed() {
                ui.ctx.theme.legacy_surface = if picked == 1 { 0.3 } else { 0.0 };
            }
        });
        rows::panel(ui, |ui, list| {
            let mut on = ui.ctx.theme.legacy_shadows;
            let row = Row::new("Shadows").icon(Icon::Layers, Color::INDIGO).note("Under every glass piece.").tint(Color::TEAL);
            if list.toggle(ui, row, &mut on) {
                ui.ctx.theme.legacy_shadows = on;
            }
        });
    }
    if ui.ctx.theme.experimental_glass {
        rows::panel(ui, |ui, list| {
            let mut on = ui.ctx.theme.experimental_shadows;
            let row = Row::new("Shadows").icon(Icon::Layers, Color::INDIGO).note("Under menus and sheets.").tint(Color::TEAL);
            if list.toggle(ui, row, &mut on) {
                ui.ctx.theme.experimental_shadows = on;
            }
        });
        // Clear to tinted, as iOS 27's Liquid Glass setting; live while dragged.
        card(ui, |ui| {
            let mut tint = ui.ctx.theme.experimental_tint;
            ui.horizontal(|ui| {
                let style = TextStyle::new(ui.ctx.theme.caption_size);
                let right = ui.layout_text(tr("rs_glass_tinted"), &style).size.x;
                ui.caption(tr("rs_glass_clear"));
                let width = (ui.available_width() - right - ui.spacing).max(40.0);
                ui.add(Slider::new(&mut tint, 0.0..=1.0).width(width));
                ui.caption(tr("rs_glass_tinted"));
            });
            ui.ctx.theme.experimental_tint = tint;
            // How far its edge bends, and how thick it looks; 1 is Apple's.
            let mut bend = ui.ctx.theme.experimental_refraction;
            let mut depth = ui.ctx.theme.experimental_depth;
            for (name, v) in [(tr("rs_glass_refraction"), &mut bend), (tr("rs_glass_thickness"), &mut depth)] {
                ui.horizontal(|ui| {
                    ui.vertical(84.0, |ui| ui.caption(name));
                    let width = ui.available_width().max(40.0);
                    ui.add(Slider::new(v, 0.0..=2.0).width(width));
                });
            }
            ui.ctx.theme.experimental_refraction = bend;
            ui.ctx.theme.experimental_depth = depth;
        });
    }
}

/// The glass style of every glass: the four presets, a fold with the numbers
/// behind them to tune by hand, and Adapt glass to background. Experimental
/// liquid glass greys the style and the fine-tune.
pub fn glass_section(lab: &mut Lab, ui: &mut Ui, legacy: &mut bool) {
    let experimental = ui.ctx.theme.experimental_glass;
    ui.add_enabled(!experimental, |ui| style_section(lab, ui, legacy, experimental));
    rows::panel(ui, |ui, list| {
        let mut adaptive = ui.ctx.theme.adaptive;
        let row = Row::new("Adapt glass to background")
            .icon(Icon::Drop, Color::YELLOW)
            .note("Glass turns light or dark to suit what is behind it.")
            .tint(Color::TEAL);
        if list.toggle(ui, row, &mut adaptive) {
            ui.ctx.theme.adaptive = adaptive;
        }
    });
}

fn style_section(lab: &mut Lab, ui: &mut Ui, legacy: &mut bool, experimental: bool) {
    let custom = if *legacy {
        ui.ctx.theme.glass_style != LEGACY
    } else {
        !GlassStyle::PRESETS.iter().any(|p| p.1 == ui.ctx.theme.glass_style)
    };
    section(ui, tr("settings_glass"), custom, |ui| {
        hint(
            ui,
            "The glass every control, bar and sheet is made of. Lite draws fastest. Legacy is the Kotlin app's Crystal glass, with only the settings that app had.",
        );
        if experimental {
            hint(ui, tr("rs_experimental_glass_on"));
        }
        ui.caption("Glass style of every glass");
        let width = ui.available_width();
        let names = ["Default", tr("settings_glass_frosted"), tr("settings_glass_crystal"), tr("settings_glass_lite"), "Legacy"];
        // A style tuned by hand keeps the last one picked lit.
        let mut picked = if *legacy {
            4
        } else {
            GlassStyle::PRESETS
                .iter()
                .position(|p| p.1 == ui.ctx.theme.glass_style)
                .unwrap_or(lab.last_style.min(3))
        };
        if ui.add(Segmented::new(&mut picked, &names).width(width)).changed() {
            *legacy = picked == 4;
            ui.ctx.theme.glass_style = if *legacy { LEGACY } else { GlassStyle::PRESETS[picked].1 };
            if *legacy {
                enforce_legacy(ui.ctx);
            }
        }
        lab.last_style = picked;
    });

    card(ui, |ui| {
        ui.collapsing(tr("gm_fine_tune"), |ui| {
            ui.spacing = 4.0;
            // The system wide transparency setting: clear to tinted.
            ui.caption(if *legacy {
                "Glass: clear to tinted (not in Legacy)"
            } else {
                "Glass: clear to tinted"
            });
            let mut tint = ui.ctx.theme.glass_tint;
            if ui.add_enabled(!*legacy, |ui| ui.slider(&mut tint, 0.0..=1.0)).changed() {
                ui.ctx.theme.glass_tint = tint;
            }
            let mut style = ui.ctx.theme.glass_style;
            let mut sliders: Vec<Param> = vec![
                (tr("photo_blur"), &mut style.blur, 0.0, 3.0),
                ("Bend width", &mut style.refraction_height, 0.0, if *legacy { 2.5 } else { 2.0 }),
                ("Bend", &mut style.refraction_amount, 0.0, if *legacy { 2.5 } else { 2.0 }),
                (
                    "Color",
                    &mut style.saturation,
                    if *legacy { LEGACY_SATURATION.0 } else { 0.0 },
                    if *legacy { LEGACY_SATURATION.1 } else { 2.0 },
                ),
                (
                    tr("gm_brightness"),
                    &mut style.brightness,
                    if *legacy { -0.3 } else { -0.5 },
                    if *legacy { 0.3 } else { 0.5 },
                ),
                ("Milkiness", &mut style.tint, 0.0, if *legacy { 2.5 } else { 3.0 }),
                (tr("common_tool_highlight"), &mut style.highlight, 0.0, 2.0),
            ];
            group(ui, "Glass style, every glass", &mut sliders);
            // A switch per row, in line with the sliders' names.
            for (name, on) in
                [("Dome", &mut style.depth_effect), (tr("gm_chromatic"), &mut style.chromatic_aberration)]
            {
                ui.horizontal(|ui| {
                    ui.spacing = 8.0;
                    ui.vertical(84.0, |ui| ui.caption(name));
                    ui.add(Toggle::new(on));
                });
            }
            ui.ctx.theme.glass_style = style;
        });
    });
}

/// A hairline between the rows of a list that starts `inset` points in, where
/// the text does, as on iOS.
fn inset_separator(ui: &mut Ui, inset: f32) {
    let line = ui.surface.separator_color();
    let rect = ui.allocate(vec2(ui.available_width(), 1.0));
    ui.painter().fill(Rect { min: rect.min + vec2(inset, 0.0), max: rect.max }, 0.0, line);
}

/// Reduce Transparency, Reduce Motion and Increase Contrast, as the
/// showcase's Settings page has them (Adapt Glass to Background is under
/// Glass).
pub fn accessibility_section(ui: &mut Ui, legacy: bool) {
    /// Where the text of a row starts, after the icon.
    const TEXT_AT: f32 = 40.0;
    section(ui, "Accessibility", false, |ui| {
        ui.spacing = 4.0;
        let mut theme = ui.ctx.theme.clone();
        SettingsRow::new("Reduce Transparency").icon(Icon::Eye, Color::BLUE).show(ui, |ui| {
            ui.add(Toggle::new(&mut theme.reduce_transparency));
        });
        inset_separator(ui, TEXT_AT);
        SettingsRow::new("Reduce Motion").icon(Icon::Flash, Color::GREEN).show(ui, |ui| {
            ui.add(Toggle::new(&mut theme.reduce_motion));
        });
        inset_separator(ui, TEXT_AT);
        let name = if legacy { "Increase Contrast (not in Legacy)" } else { "Increase Contrast" };
        SettingsRow::new(name).icon(Icon::Moon, Color::gray(0.35)).show(ui, |ui| {
            ui.add_enabled(!legacy, |ui| ui.add(Toggle::new(&mut theme.increase_contrast)));
        });
        ui.ctx.theme = theme;
    });
}
