//! Motion and haptics, taken over from the showcase's Motion & Haptics page:
//! the motion style and every number of it, the screen curve and duration,
//! the haptic feels, the glass press and the morph menus, to try them. They
//! edit the live `ctx.theme`, so the whole app moves the way they say.

use crate::i18n::tr;
use rust_glass::context::HostCommand;
use rust_glass::prelude::*;
use rust_glass::widgets::menu::{MenuActions, menu_divider};

use super::graphs::{self, Play};
use super::util::{card, end_of_row, hint, row, section, value_label};
use crate::shell::{Nav, Route};

pub struct Motion {
    /// The motion preset last picked, lit while one tuned by hand matches none.
    preset: usize,
    /// The screen curve last picked, for the same reason.
    curve: usize,
    taps: u32,
    long_presses: u32,
    picked: &'static str,
    spring: Play,
    screen_curve: Play,
}

impl Default for Motion {
    fn default() -> Self {
        Self {
            preset: 2,
            curve: 0,
            taps: 0,
            long_presses: 0,
            picked: "nothing yet",
            spring: Play::default(),
            screen_curve: Play::default(),
        }
    }
}

impl Motion {
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// The rows of the test menus.
fn rows(ui: &mut Ui, picked: &mut &'static str) {
    let quick = [(Icon::Folder, "New Folder"), (Icon::Copy, tr("home_duplicate")), (Icon::Share, tr("common_share"))];
    if let Some(i) = MenuActions::new(&quick).show(ui) {
        *picked = quick[i].1;
    }
    menu_divider(ui);
    if ui.add(MenuItem::new(tr("common_delete")).icon(Icon::Trash).destructive()).clicked {
        *picked = tr("common_delete");
    }
}

/// How bouncy, quick and lively everything moves: the presets, the spring
/// they make, and each number.
pub fn style_section(state: &mut Motion, ui: &mut Ui) {
    let custom = !MotionStyle::PRESETS.iter().any(|p| p.1 == ui.ctx.motion());
    section(ui, tr("settings_motion"), custom, |ui| {
        hint(ui, "How bouncy, quick and lively everything moves. Bouncy is the default.");
        let names: Vec<&str> = MotionStyle::PRESETS.iter().map(|p| p.0).collect();
        let width = ui.available_width();
        let mut picked =
            MotionStyle::PRESETS.iter().position(|p| p.1 == ui.ctx.motion()).unwrap_or(state.preset);
        if ui.add(Segmented::new(&mut picked, &names).width(width)).changed() {
            ui.ctx.theme.motion = Some(MotionStyle::PRESETS[picked].1);
        }
        state.preset = picked;
    });

    card(ui, |ui| {
        ui.subheading(tr("gm_spring"));
        hint(ui, tr("gm_spring_body"));
        graphs::spring(&mut state.spring, ui);
    });

    card(ui, |ui| {
        ui.collapsing(tr("gm_fine_tune"), |ui| {
            let mut m = ui.ctx.motion();
            let mut changed = false;
            // Every row has the same three columns: the name, the slider, which
            // takes what is left, and the value, right aligned at the end.
            let size = ui.ctx.theme.body_size;
            let name_w = ui.ctx.measure(tr("gm_duration"), size, Weight::Regular).x + 12.0;
            let value_w = ui.ctx.measure("×0.00", size, Weight::Regular).x + 2.0;
            let slider_w = (ui.available_width() - name_w - value_w - 2.0 * ui.spacing).clamp(80.0, 260.0);
            for (name, value, lo, hi) in [
                (tr("gm_bounce"), &mut m.bounce, 0.0, 1.0),
                (tr("gm_speed"), &mut m.speed, 0.4, 2.5),
                (tr("gm_press"), &mut m.press, 0.0, 2.5),
                (tr("gm_wobble"), &mut m.wobble, 0.0, 3.0),
                (tr("gm_stretch"), &mut m.stretch, 0.0, 2.5),
                (tr("gm_bloom"), &mut m.bloom, 0.0, 2.5),
            ] {
                ui.horizontal(|ui| {
                    ui.vertical(name_w, |ui| ui.label(name));
                    changed |= ui.add(Slider::new(value, lo..=hi).width(slider_w)).changed();
                    value_label(ui, value_w, &format!("{value:.2}"), size);
                });
            }
            if changed {
                ui.ctx.theme.motion = Some(m);
            }
        });
    });
}

/// Each moment of the interface plays one feel; here they are, to try.
pub fn haptics_section(ui: &mut Ui, phone: bool) {
    section(ui, "Haptics", false, |ui| {
        hint(ui, "Each moment plays one feel. On a phone that supports them they are rich compositions.");
        let mut haptics = ui.ctx.theme.haptics;
        if ui.toggle(&mut haptics, "Haptics").changed() {
            ui.ctx.theme.haptics = haptics;
        }
        let cascade = |ui: &mut Ui| {
            if ui.add(Button::new("Cascade of five").small()).clicked() {
                ui.ctx.host_commands.retain(|c| !matches!(c, HostCommand::Haptic(Feel::Tap)));
                ui.ctx.haptic_cascade(5, 28);
            }
        };
        row(ui, "feels", 40.0, |ui| {
            for feel in Feel::ALL {
                if ui.add(Button::new(feel.name()).small()).clicked() {
                    // Only the feel being tried, not the button's own tap.
                    ui.ctx.host_commands.retain(|c| !matches!(c, HostCommand::Haptic(Feel::Tap)));
                    ui.ctx.haptic(feel);
                }
            }
            // Among the others on a phone, where the row scrolls.
            if phone {
                cascade(ui);
            }
        });
        if !phone {
            cascade(ui);
        }
    });
}

/// The glass press: a tap, a long press that blooms, and a drag across.
pub fn press_section(state: &mut Motion, ui: &mut Ui) {
    section(ui, tr("gm_press"), false, |ui| {
        hint(ui, "Tap, or rest a finger on Hold me until it blooms.");
        row(ui, "press", 56.0, |ui| {
            if ui.add(Button::new("Tap").prominent()).clicked() {
                state.taps += 1;
            }
            let held = ui.add(Button::new("Hold me").icon(Icon::Star).long_press());
            if held.clicked() {
                state.taps += 1;
            }
            if held.long_pressed {
                state.long_presses += 1;
                ui.ctx.toast(Some(Icon::Star), "Long press");
            }
        });
        let counts = format!("{} taps, {} long presses", state.taps, state.long_presses);
        ui.caption(&counts);
        // On a line of its own, outside any row that scrolls sideways, so a
        // finger dragged across it stays with the button.
        hint(
            ui,
            "Press and drag a finger across this one: the glass leans and stretches towards it, and jiggles when you let go.",
        );
        let width = ui.available_width();
        ui.add(Button::new("Drag across me").large().width(width));
    });
}

/// The morph menus: a drop drips out of the button, spreads and pours into
/// the menu, and flows back the same way.
pub fn menus_section(state: &mut Motion, ui: &mut Ui, nav: &mut Nav, phone: bool) {
    section(ui, "Morph menus", false, |ui| {
        hint(
            ui,
            "A drop drips out of the button, spreads and pours into the menu, and flows back the same way.",
        );
        let picked = &mut state.picked;
        ui.horizontal(|ui| {
            MenuButton::new(tr("pages_rotate_left")).icon(Icon::Ellipsis).show(ui, |ui| rows(ui, picked));
            MenuButton::new("Tinted").tinted(Color::BLUE).show(ui, |ui| rows(ui, picked));
            // At the far end of the same row on a phone, so it opens from the
            // right edge without a row of its own.
            if phone {
                end_of_row(ui, |ui| {
                    MenuButton::new("").icon(Icon::Ellipsis).show(ui, |ui| rows(ui, picked));
                });
            }
        });
        if !phone {
            ui.horizontal_right(|ui| {
                MenuButton::new("").icon(Icon::Ellipsis).show(ui, |ui| rows(ui, picked));
            });
        }
        let go = &mut *nav;
        // Side by side they run past the card on a phone: one above the other.
        let mut buttons = |ui: &mut Ui| {
            MenuButton::new("Go to").icon(Icon::ChevronRight).show(ui, |ui| {
                for (name, route) in
                    [(tr("home_tab_files"), Route::Files), (tr("home_tab_tools"), Route::Tools), (tr("home_settings"), Route::Settings)]
                {
                    if ui.add(MenuItem::new(name)).clicked {
                        go.push(route);
                    }
                }
            });
            // Without a button under it: a long press opens it at the finger.
            let target = ui.add(Button::new("Long press for a menu").long_press());
            context_menu(ui.ctx, &target, 220.0, |ui| rows(ui, picked));
        };
        if phone {
            buttons(ui);
        } else {
            ui.horizontal(buttons);
        }
        let picked = format!("Picked: {}", state.picked);
        ui.caption(&picked);
    });

    section(ui, "Near the bottom", false, |ui| {
        hint(ui, "A menu with no room below opens upwards.");
        let picked = &mut state.picked;
        ui.horizontal(|ui| {
            MenuButton::new("Opens up").icon(Icon::ChevronUp).show(ui, |ui| rows(ui, picked));
            if phone {
                end_of_row(ui, |ui| {
                    MenuButton::new("").icon(Icon::Ellipsis).show(ui, |ui| rows(ui, picked));
                });
            }
        });
        if !phone {
            ui.horizontal_right(|ui| {
                MenuButton::new("").icon(Icon::Ellipsis).show(ui, |ui| rows(ui, picked));
            });
        }
    });
}

/// The curve and the duration of screen transitions.
pub fn transitions_section(state: &mut Motion, ui: &mut Ui) {
    let custom = !Curve::SCREEN_CURVES.iter().any(|c| c.1 == ui.ctx.theme.motion_curve);
    // Every row has the same three columns: the name, the slider or picker,
    // which takes what is left, and the value, right aligned at the end.
    let size = ui.ctx.theme.body_size;
    let name_w = ui.ctx.measure(tr("gm_duration"), size, Weight::Regular).x + 12.0;
    let value_w = ui.ctx.measure("×0.00", size, Weight::Regular).x + 2.0;
    section(ui, tr("gm_transitions"), custom, |ui| {
        hint(ui, "The curve screens, sheets and fades travel on. Tap the graph to pause it.");
        graphs::curve(&mut state.screen_curve, ui);
        let slider_w = (ui.available_width() - name_w - value_w - 2.0 * ui.spacing).clamp(80.0, 260.0);
        ui.horizontal(|ui| {
            ui.vertical(name_w, |ui| ui.label("Curve"));
            let names: Vec<&str> = Curve::SCREEN_CURVES.iter().map(|c| c.0).collect();
            let mut picked = Curve::SCREEN_CURVES
                .iter()
                .position(|c| c.1 == ui.ctx.theme.motion_curve)
                .unwrap_or(state.curve);
            if ComboBox::new(&mut picked, &names).width(slider_w + value_w).show(ui) {
                ui.ctx.theme.motion_curve = Curve::SCREEN_CURVES[picked].1;
            }
            state.curve = picked;
        });
    });
    card(ui, |ui| {
        let slider_w = (ui.available_width() - name_w - value_w - 2.0 * ui.spacing).clamp(80.0, 260.0);
        ui.horizontal(|ui| {
            ui.vertical(name_w, |ui| ui.label(tr("gm_duration")));
            let mut d = ui.ctx.theme.motion_duration;
            if ui.add(Slider::new(&mut d, 0.3..=3.0).width(slider_w)).changed() {
                ui.ctx.theme.motion_duration = d;
            }
            value_label(ui, value_w, &format!("×{d:.2}"), size);
        });
    });
}
