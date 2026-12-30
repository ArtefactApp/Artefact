//! Glass: the style every glass wears, the accessibility switches that change
//! it, and the Material Lab, all taken over from the showcase pages
//! `lab.rs` and `settings.rs`. They edit the live `ctx.theme`, so the whole
//! app follows.

use crate::i18n::tr;
use rust_glass::animation::Spring2d;
use rust_glass::prelude::*;

use super::util::{Param, card, group, hint, section};
use crate::kit::rows::{self, Row};
use crate::kit::text;
use crate::launch::{GLASSES, Glasses, default_glasses, put_glasses};

/// The materials the lens starts from.
const MATERIALS: [(&str, Material); 4] = [
    ("Regular", Material::REGULAR),
    ("Clear", Material::CLEAR),
    ("Thick", Material::THICK),
    ("Lens", Material::LENS),
];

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

/// Height of the stage the lens moves on.
const STAGE_HEIGHT: f32 = 250.0;

pub struct Lab {
    pub material: Material,
    /// Center of the lens, from the top left of the stage. `None` until the
    /// stage is first drawn.
    position: Option<Vec2>,
    /// Height of the lens. It is 1.7 times as wide.
    pub size: f32,
    /// The material preset last picked, into [`MATERIALS`].
    preset: usize,
    /// The glass style last picked, lit while one tuned by hand matches none.
    last_style: usize,
    /// Which of the app's glasses the lab edits, into [`GLASSES`].
    target: usize,
    /// When the target last changed, so its caption fades in.
    target_at: f64,
    /// The lens holds the target's material (false until first shown, and
    /// after the target or the switch changes).
    synced: bool,
}

impl Default for Lab {
    fn default() -> Self {
        Self {
            material: Material::CLEAR,
            position: None,
            size: 100.0,
            preset: 1,
            last_style: 0,
            target: 0,
            target_at: f64::NEG_INFINITY,
            synced: false,
        }
    }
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

/// The Material Lab: a lens to drag over a picture, and a slider for every
/// parameter of its material.
pub fn material_section(
    lab: &mut Lab,
    ui: &mut Ui,
    legacy: bool,
    advanced: &mut bool,
    custom: &mut Glasses,
) {
    text::section_heading(ui, "Material lab", false);
    let experimental = ui.ctx.theme.experimental_glass;
    if experimental {
        hint(ui, tr("rs_experimental_glass_on"));
    } else if legacy {
        hint(ui, "Not in Legacy: the Kotlin app has no material lab.");
    }
    // Experimental liquid glass takes over as Legacy does.
    let legacy = legacy || experimental;
    ui.add_enabled(!legacy, |ui| {
        rows::panel(ui, |ui, list| {
            let row = Row::new("Advanced liquid glass")
                .icon(Icon::Sliders, Color::PURPLE)
                .note("Tune the glass of every control, card and sheet by hand.")
                .tint(Color::TEAL);
            if list.toggle(ui, row, advanced) {
                put_materials(&mut ui.ctx.theme, *advanced, custom);
                lab.synced = false;
            }
        });
    });
    // Off, the lab stays in view, dimmed, so people see what they would get.
    ui.add_enabled(!legacy && *advanced, |ui| material_lab(lab, ui, custom));
}

/// The app's glass: the Material Lab's materials while Advanced is on, the
/// library's otherwise.
pub fn put_materials(theme: &mut Theme, advanced: bool, custom: &Glasses) {
    put_glasses(theme, advanced, custom);
}

/// The library's material for target `i`, into [`GLASSES`].
fn default_material(i: usize) -> Material {
    default_glasses()[i.min(GLASSES.len() - 1)]
}

fn material_lab(lab: &mut Lab, ui: &mut Ui, custom: &mut Glasses) {
    if !lab.synced {
        lab.material = custom[lab.target];
        lab.synced = true;
    }
    stage(lab, ui);
    ui.card(|ui| {
        ui.spacing = 6.0;
        let width = ui.available_width();
        ui.caption("Glass to tune");
        // One chip per glass, in a row that scrolls with faded edges: five
        // names never fit a segmented control on a phone.
        let mut picked = None;
        ScrollArea::horizontal()
            .id("lab glass targets")
            .height(crate::kit::chips::ROW)
            .fade_sides(18.0, 18.0)
            .hide_bars()
            .show(ui, |ui| {
                ui.spacing = 8.0;
                for (i, name) in GLASSES.iter().enumerate() {
                    let id = ui.make_id(("lab glass target", i));
                    if crate::kit::chips::add(ui, id, name, lab.target == i, false).clicked() {
                        picked = Some(i);
                    }
                }
            });
        if let Some(i) = picked
            && i != lab.target
        {
            lab.target = i;
            lab.target_at = ui.ctx.time;
            lab.material = custom[i];
        }
        // What the chosen glass is on, so a change lands where people look for
        // it. The new caption fades in; the old one is gone at once, so the two
        // never show together.
        let caption = match lab.target {
            0 => "Buttons, chips, switches, the dock and the bars.",
            1 => "The desk cards, tool tiles and onboarding cards.",
            2 => "A morph menu once it has opened.",
            3 => "Sheets, dialogs, toasts and panels.",
            _ => "Clear buttons over pictures and video.",
        };
        let t = ((ui.ctx.time - lab.target_at) / 0.22).clamp(0.0, 1.0) as f32;
        if t < 1.0 {
            ui.ctx.request_repaint();
        }
        let ease = t * t * (3.0 - 2.0 * t);
        let ink = ui.surface.secondary_color().fade(ease);
        ui.styled_text(caption, TextStyle::new(ui.ctx.theme.caption_size), ink);
        ui.space(4.0);
        ui.caption("Start from");
        let names = MATERIALS.map(|m| m.0);
        if ui.add(Segmented::new(&mut lab.preset, &names).width(width)).changed() {
            lab.material = MATERIALS[lab.preset].1;
        }
        ui.space(4.0);
        let m = &mut lab.material;
        let groups: Vec<(&str, Vec<Param>)> = vec![
            (
                "Bend",
                vec![
                    ("Refraction", &mut m.refraction, 0.0, 80.0),
                    (tr("gm_depth"), &mut m.depth, 1.0, 60.0),
                    ("Outer ring", &mut m.outer_refraction, 0.0, 20.0),
                    ("Dispersion", &mut m.dispersion, 0.0, 0.5),
                    ("Magnify", &mut m.magnify, 0.6, 2.0),
                ],
            ),
            (
                tr("gm_blur"),
                vec![
                    (tr("photo_blur"), &mut m.blur, 0.0, 24.0),
                    (tr("photo_saturation"), &mut m.saturation, 0.0, 2.5),
                    ("Light floor", &mut m.light_range.0, 0.0, 0.95),
                ],
            ),
            (
                tr("settings_theme_light"),
                vec![
                    ("Rim", &mut m.rim, 0.0, 1.0),
                    ("Rim width", &mut m.rim_width, 0.3, 4.0),
                    ("Dark edge", &mut m.dark_edge, 0.0, 1.0),
                    ("Light spill", &mut m.light_spill, 0.0, 1.0),
                    ("Inner glow", &mut m.inner_glow, 0.0, 1.0),
                    ("Inner shade", &mut m.inner_shadow, 0.0, 0.5),
                ],
            ),
            (
                "Shadow",
                vec![
                    ("Shadow", &mut m.shadow, 0.0, 0.6),
                    ("Color", &mut m.shadow_tint, 0.0, 1.0),
                    (tr("info_size"), &mut m.shadow_radius, 2.0, 60.0),
                ],
            ),
            (
                "Feel",
                vec![("Liquidity", &mut m.liquidity, 0.0, 1.0), ("Lens size", &mut lab.size, 60.0, 260.0)],
            ),
        ];
        for (title, mut sliders) in groups {
            group(ui, title, &mut sliders);
        }
        ui.space(6.0);
        if ui.add(Button::new("Reset this glass").icon(Icon::Backward)).clicked() {
            lab.material = default_material(lab.target);
            ui.ctx.toast(Some(Icon::Check), "Back to the library's glass");
        }
    });
    // Live: what the sliders say is the app's glass at once.
    if lab.material != custom[lab.target] {
        custom[lab.target] = lab.material;
        put_materials(&mut ui.ctx.theme, true, custom);
    }
}

/// The picture the lens bends, and the lens on it.
fn stage(lab: &mut Lab, ui: &mut Ui) {
    let width = ui.available_width();
    let stage = ui.allocate(vec2(width, STAGE_HEIGHT));
    scene(ui, stage);
    lens(lab, ui, stage);
}

/// Something colourful and sharp for the glass to bend.
fn scene(ui: &mut Ui, stage: Rect) {
    let title =
        ui.layout_text("Drag the glass", &TextStyle::new(ui.ctx.theme.title_size).weight(Weight::Bold));
    let mut p = ui.painter();
    p.gradient(stage, 26.0, Color::BLUE, Color::PINK, vec2(0.7, 1.0));
    let step = 22.0;
    let mut x = stage.min.x + 16.0;
    while x < stage.max.x - 12.0 {
        p.line(vec2(x, stage.min.y + 74.0), vec2(x, stage.max.y - 18.0), 3.0, Color::white(0.55));
        x += step;
    }
    for (at, size, color) in [
        (vec2(0.82, 0.3), 70.0, Color::YELLOW),
        (vec2(0.18, 0.78), 54.0, Color::GREEN),
        (vec2(0.55, 0.68), 40.0, Color::ORANGE),
    ] {
        let c = stage.min + vec2(at.x * stage.width(), at.y * stage.height());
        p.fill(Rect::from_center_size(c, Vec2::splat(size)), Corner::Capsule, color.alpha(0.92));
    }
    p.text(stage.min + vec2(18.0, 18.0), &title, Color::WHITE);
}

/// The lens follows the pointer on springs and stretches with its speed.
fn lens(lab: &mut Lab, ui: &mut Ui, stage: Rect) {
    let id = ui.make_id("material lab lens");
    let key = id.with("position");
    let room = stage.size();
    if lab.position.is_none() {
        // Placed there at once, not sprung in from the corner.
        let start = room * 0.5;
        lab.position = Some(start);
        ui.ctx.set(key, Spring2d::new(start));
    }
    let mut position = lab.position.unwrap_or(room * 0.5);
    // Never wider than the space it moves in.
    let height = lab.size.min((stage.width() - 24.0) / 1.7).min(stage.height() - 24.0).max(40.0);
    let size = vec2(height * 1.7, height);
    let rect = Rect::from_center_size(stage.min + position, size);
    let response = ui.interact_touch(id, rect, Sense::Drag);
    if response.held {
        position = (position + response.delta).max(Vec2::ZERO).min(room);
        lab.position = Some(position);
        ui.ctx.request_repaint();
    }
    // Liquid glass trails the pointer on a looser spring and stretches more
    // with its speed. At 0 it follows like a rigid piece.
    let liquidity = lab.material.liquidity.clamp(0.0, 1.0);
    let mix = |a: f32, b: f32| a + (b - a) * liquidity;
    let tuning = Tuning::new(mix(0.14, 0.30), mix(1.0, 0.38));
    let motion = ui.ctx.animate_vec2(key, position, tuning);
    let velocity = motion.velocity();
    let give = 2.0 * liquidity;
    let limit = 0.1 + 0.2 * liquidity;
    let stretch =
        vec2((velocity.x.abs() / 5000.0 * give).min(limit), (velocity.y.abs() / 5000.0 * give).min(limit));
    let body = Rect::from_center_size(
        stage.min + motion.value(),
        vec2(size.x * (1.0 + stretch.x - stretch.y * 0.6), size.y * (1.0 + stretch.y - stretch.x * 0.6)),
    );
    let mut glass = Glass::new(body, Corner::Radius(height * 0.36), lab.material);
    glass.light_bend = (velocity.x / 2500.0).clamp(-0.5, 0.5);
    let backdrop = ui.ctx.prepare_glass(id, &mut glass, true);
    let label = ui.layout_text("Drag me", &TextStyle::new(17.0).weight(Weight::Semibold));
    let mut painter = ui.painter();
    painter.glass(&glass);
    painter.text_centered(body, &label, backdrop.surface().text_color(), 1.0);
}
