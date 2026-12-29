//! The pages that slide in over Settings: App language, Read aloud language,
//! Categories and the open source licences.

use crate::i18n::{tr, trf, tt};
use rust_glass::context::HostCommand;
use rust_glass::prelude::*;

use super::State;
use super::data::{GROUPS, LANGUAGES, VOICES};
use crate::kit::rows::{self, Row};
use crate::kit::text;
use crate::mock::{Category, Data};

/// The rows with the word "Selected" under the chosen one.
fn choice_icon(selected: bool, other: Icon) -> Icon {
    if selected { Icon::Check } else { other }
}

/// App language: the phone's, or one of the twelve the interface is translated to.
pub fn language(ui: &mut Ui, data: &mut Data) {
    text::intro(ui, tr("settings_language_body"));
    text::section_heading(ui, tr("settings_language"), false);
    rows::panel(ui, |ui, list| {
        let system = trf("settings_language_system", &[&crate::i18n::system_name()]);
        let on = data.prefs.language.is_none();
        let row = Row::new(&system).note_if(on.then_some(tr("read_aloud_language_selected")));
        let row = if on { row.icon(Icon::Check, Color::BLUE) } else { row.globe(Color::BLUE) };
        if list.nav(ui, row).clicked {
            data.prefs.language = None;
            ui.ctx.request_relayout();
        }
        for (i, language) in LANGUAGES.iter().enumerate() {
            let on = data.prefs.language == Some(i);
            let tile = if on { Color::BLUE } else { Color::INDIGO };
            let row = Row::new(language.name).note_if(on.then_some(tr("read_aloud_language_selected")));
            let row = if on { row.icon(Icon::Check, tile) } else { row.globe(tile) };
            if list.nav(ui, row).clicked {
                data.prefs.language = Some(i);
                // Every text is laid out again in the new language, with no restart.
                ui.ctx.request_relayout();
            }
        }
    });
}

fn selected_voice(preference: Option<usize>, default_tag: &str) -> Option<usize> {
    use crate::screens::audio::VOICE_TAGS;
    preference.filter(|&i| i < VOICE_TAGS.len()).or_else(|| {
        VOICE_TAGS.iter().position(|tag| default_tag.eq_ignore_ascii_case(tag))
            .or_else(|| VOICE_TAGS.iter().position(|tag| default_tag.split('-').next() == Some(*tag)))
    })
}

/// Read aloud language: the phone's, or one of the voices it has.
pub fn read_aloud(ui: &mut Ui, data: &mut Data) {
    text::intro(ui, tr("settings_read_aloud_language_body"));
    text::section_heading(ui, tr("common_tool_read_aloud"), false);
    rows::panel(ui, |ui, list| {
        let default_tag = crate::voice::bridge::default_voice_tag();
        let selected = selected_voice(data.prefs.voice, &default_tag);
        let on = data.prefs.voice.is_none_or(|i| i >= VOICES.len());
        let row = Row::new(tr("read_aloud_system_default"))
            .icon(choice_icon(on, Icon::Volume), Color::BLUE)
            .note_if(on.then_some(tr("read_aloud_language_selected")));
        if list.nav(ui, row).clicked {
            data.prefs.voice = None;
        }
        if VOICES.is_empty() {
            let none = "There is no voice on this phone. Install one in the phone's voice settings.";
            ui.padded(vec2(18.0, 12.0), |ui| ui.caption(none));
        }
        for (i, name) in VOICES.iter().enumerate() {
            let on = selected == Some(i);
            let tile = if on { Color::BLUE } else { Color::INDIGO };
            let row =
                Row::new(name).icon(choice_icon(on, Icon::Volume), tile).note_if(on.then_some(tr("read_aloud_language_selected")));
            if list.nav(ui, row).clicked {
                data.prefs.voice = Some(i);
            }
        }
        let row = Row::new(tr("read_aloud_voice_settings")).icon(Icon::Gear, Color::TEAL);
        if list.nav(ui, row).clicked {
            super::host_rows::ask(ui.ctx, "voice_settings", "Voice settings open on the phone");
        }
    });
}

/// The icon of a category's row.
fn category_icon(category: Category) -> Icon {
    match category {
        Category::All => Icon::Grid,
        Category::Notes => Icon::Pencil,
        Category::Todo => Icon::Check,
        Category::Pdfs => Icon::Copy,
        Category::Word => Icon::Keyboard,
        Category::Sheets => Icon::Grid,
        Category::Slides => Icon::Window,
        Category::Images => Icon::Photo,
        Category::Audio => Icon::Music,
        Category::Folders => Icon::Folder,
    }
}

/// Categories: which chips the desk shows, and in what order.
pub fn categories(ui: &mut Ui, data: &mut Data) {
    text::intro(ui, tr("settings_home_categories_body"));
    let accents = [
        Color::BLUE,
        Color::TEAL,
        Color::RED,
        Color::INDIGO,
        Color::ORANGE,
        Color::PINK,
        Color::GREEN,
        Color::BLUE,
    ];
    let order = data.category_order.clone();
    let last = order.len().saturating_sub(1);
    let mut swap = None;
    let mut flip = None;
    ui.space(4.0);
    rows::panel(ui, |ui, list| {
        for (i, category) in order.iter().enumerate() {
            let shown = !data.hidden_categories.contains(category);
            let r = list.custom(ui, 58.0, ("category", i), rows::TEXT_AT);
            let c = r.rect.center();
            let tile = vec2(r.rect.min.x + rows::PAD + rows::TILE * 0.5, c.y);
            let tint = accents[Category::ALL.iter().position(|k| k == category).unwrap_or(0) % accents.len()];
            rows::icon_tile(ui, tile, category_icon(*category), tint);
            let style = TextStyle::new(ui.ctx.theme.body_size);
            let label = ui.layout_text(category.chip(), &style);
            let ink = if shown { ui.surface.text_color() } else { ui.surface.tertiary_color() };
            ui.painter().text(vec2(r.rect.min.x + rows::TEXT_AT, c.y - label.size.y * 0.5), &label, ink);

            // Up and down on one piece of glass, then the switch.
            let (switch_w, group_w, gap) = (60.0, 2.0 * (ui.ctx.theme.control_height + 8.0), 10.0);
            let group_h = ui.ctx.theme.control_height + 4.0;
            let at = vec2(r.rect.max.x - rows::PAD - switch_w - gap - group_w, c.y - group_h * 0.5);
            let group = Rect::from_min_size(at, vec2(group_w, group_h));
            let moves = [(Icon::ChevronUp, tr("home_category_move_up")), (Icon::ChevronDown, tr("home_category_move_down"))];
            if let Some(k) = ui.in_rect(("move", i), group, |ui| ButtonGroup::new(&moves).show(ui)) {
                if k == 0 && i > 0 {
                    swap = Some((i, i - 1));
                } else if k == 1 && i < last {
                    swap = Some((i, i + 1));
                }
            }
            let at = Rect::from_min_size(
                vec2(r.rect.max.x - rows::PAD - switch_w, c.y - 15.5),
                vec2(switch_w, 31.0),
            );
            let mut on = shown;
            let from = ui.ctx.access_nodes().len();
            if ui.in_rect(("shown", i), at, |ui| ui.add(Toggle::new(&mut on).tint(Color::TEAL))).changed {
                flip = Some(*category);
            }
            ui.ctx.access_label_since(from, category.chip());
        }
    });
    if let Some((a, b)) = swap {
        data.category_order.swap(a, b);
        ui.ctx.haptic(Feel::Tick);
    }
    if let Some(category) = flip {
        if let Some(at) = data.hidden_categories.iter().position(|k| *k == category) {
            data.hidden_categories.remove(at);
        } else {
            data.hidden_categories.push(category);
        }
    }
}

/// The names of the shown categories after All, for the value under the row.
pub fn shown_names(data: &Data) -> String {
    data.shown_categories().iter().map(|c| c.chip()).collect::<Vec<_>>().join(", ")
}

/// Built with open source: groups of credits, each opening to its licence.
pub fn licences(state: &mut State, ui: &mut Ui) {
    text::intro(
        ui,
        tr("licences_intro"),
    );
    for group in &GROUPS {
        text::section_heading(ui, tt(group.title), false);
        rows::panel(ui, |ui, list| {
            for credit in group.credits {
                let open = state.licence == Some(credit.name);
                let w = ui.available_width();
                let (body, caption) = (ui.ctx.theme.body_size, ui.ctx.theme.caption_size);
                let text_w = w - 36.0 - 44.0;
                let name =
                    ui.layout_text(credit.name, &TextStyle::new(body).weight(Weight::Semibold).wrap(text_w));
                let role = ui.layout_text(tt(credit.role), &TextStyle::new(caption).wrap(text_w));
                let terms = ui.layout_text(credit.terms, &TextStyle::new(caption - 0.5).wrap(w - 36.0));
                let licence = open.then(|| {
                    ui.layout_text(
                        tr("licences_text_at_source"),
                        &TextStyle::new(caption - 1.0).wrap(w - 36.0),
                    )
                });
                let h = 12.0
                    + name.size.y
                    + role.size.y
                    + 2.0
                    + terms.size.y
                    + licence.as_ref().map_or(0.0, |l| 10.0 + l.size.y)
                    + 12.0;
                let r = list.custom(ui, h, ("credit", credit.name), 18.0);
                if r.clicked {
                    state.licence = if open { None } else { Some(credit.name) };
                    ui.ctx.haptic(Feel::Tap);
                }
                let (ink, soft, faint) =
                    (ui.surface.text_color(), ui.surface.secondary_color(), ui.surface.tertiary_color());
                let x = r.rect.min.x + 18.0;
                let mut y = r.rect.min.y + 12.0;
                let mut p = ui.painter();
                p.text(vec2(x, y), &name, ink);
                p.text(vec2(x, y + name.size.y), &role, soft);
                y += name.size.y + role.size.y + 2.0;
                p.text(vec2(x, y), &terms, faint);
                if let Some(l) = &licence {
                    p.text(vec2(x, y + terms.size.y + 10.0), l, soft);
                }
                // The arrow opens the source without opening the licence.
                let arrow = Rect::from_center_size(
                    vec2(r.rect.max.x - 18.0 - 14.0, r.rect.min.y + 12.0 + (name.size.y + role.size.y) * 0.5),
                    Vec2::splat(36.0),
                );
                let go = ui.interact(r.id.with("source"), arrow, Sense::Click);
                if let Some(n) = ui.access(go.id, rust_glass::accessibility::Role::Link, arrow) {
                    n.label(format!("{} source", credit.name));
                }
                if go.clicked {
                    ui.ctx.haptic(Feel::Tap);
                    ui.ctx.host_commands.push(HostCommand::OpenUrl(credit.url.into()));
                }
                let tone = if go.hovered || go.held { ink } else { soft };
                ui.painter().icon(arrow.center(), 18.0, Icon::Link, tone);
            }
        });
    }
}

/// Text recognition language: English, the language files imported, and Import.
pub fn ocr(state: &mut State, ui: &mut Ui, data: &mut Data) {
    text::intro(
        ui,
        tr("ocr_import_hint"),
    );
    let mut remove = None;
    let mut choose = None;
    rows::panel(ui, |ui, list| {
        let on = data.prefs.ocr_model.is_none();
        let row = Row::new("English").icon(choice_icon(on, Icon::Keyboard), Color::BLUE).note_if(on.then_some(tr("read_aloud_language_selected")));
        if list.nav(ui, row).clicked {
            choose = Some(None);
        }
        for name in &data.prefs.ocr_models {
            let on = data.prefs.ocr_model.as_deref() == Some(name.as_str());
            let label = super::host_rows::model_label(name);
            let row = Row::new(&label).icon(choice_icon(on, Icon::Keyboard), Color::BLUE).note_if(on.then_some(tr("read_aloud_language_selected")));
            if list.nav(ui, row).clicked {
                choose = Some(Some(name.clone()));
            }
            let remove_label = trf("ocr_remove_model", &[&label]);
            let row = Row::new(&remove_label).icon(Icon::Trash, Color::RED);
            if list.nav(ui, row).clicked {
                remove = Some(name.clone());
            }
        }
        let row = Row::new(tr("ocr_import_model")).icon(Icon::Folder, Color::BLUE);
        if list.nav(ui, row).clicked {
            state.ocr_pending = true;
            crate::host::pick_files(ui.ctx, "ocr", &[], false);
        }
    });
    if let Some(c) = choose {
        data.prefs.ocr_model = c;
    }
    if let Some(name) = remove {
        data.prefs.ocr_models.retain(|n| *n != name);
        if data.prefs.ocr_model.as_deref() == Some(name.as_str()) {
            data.prefs.ocr_model = None;
        }
        if let Some(dir) = &data.data_dir {
            let _ = std::fs::remove_file(dir.join("ocr").join(&name));
        }
        ui.ctx.haptic(Feel::Tick);
    }
}

#[test]
fn speech_language_follows_the_engine_unless_overridden() {
    use crate::screens::audio::VOICE_TAGS;
    assert_eq!(VOICE_TAGS.len(), VOICES.len());
    assert_eq!(selected_voice(None, "ar-EG"), Some(0));
    assert_eq!(selected_voice(None, "en-gb"), Some(4));
    assert_eq!(selected_voice(Some(5), "fr-FR"), Some(5));
    assert_eq!(selected_voice(None, ""), None);
    assert_eq!(selected_voice(Some(99), "fr-FR"), Some(6));
}
