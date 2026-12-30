//! Settings: every app-wide preference in sections of rows, with the pages
//! that slide in over it (App language, Read aloud language, Categories and
//! the open source licences). Liquid glass & motion is a screen of its own
//! (`Route::GlassAndMotion`).
//!
//! Values are mock: they live in [`State`] and in `mock::Data` (theme, owner
//! name, categories). The theme, haptics and the glass and motion settings
//! that other screens feel are the live ones of `ctx.theme`.

mod app_lock;
#[cfg(test)]
mod captures;
mod data;
mod dock_page;
mod dialogs;
mod export;
mod host_rows;
mod pages;
mod pickers;
mod whatsnew;

use crate::i18n::{tr, trf};
use rust_glass::context::HostCommand;
use rust_glass::input::Key;
use rust_glass::prelude::*;
use rust_glass::widgets::press::PressEffect;

use crate::host;
use crate::screens::home::create_menu;
use crate::kit::header;
use crate::kit::rows::{self, Row};
use crate::kit::text;
use crate::mock::{Category, Data, ThemeChoice};
use crate::shell::{Nav, Route};

use dialogs::Answer;
#[cfg(target_os = "android")]
pub(crate) use app_lock::locked;
pub use app_lock::cover as app_lock_cover;
pub use pickers::{AppFont, Wallpaper};

/// The page of Settings on show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Page {
    #[default]
    Root,
    AppLanguage,
    ReadAloud,
    Categories,
    Licences,
    Ocr,
    WhatsNew,
}

pub struct State {
    /// The page asked for. Back and Escape return it to the root.
    page: Page,
    /// The sub-page drawn, which stays while it slides away.
    shown: Page,
    /// 0 on the root page, 1 on a sub-page.
    slide: Spring,
    name_open: bool,
    name_text: String,
    author_open: bool,
    author_text: String,
    leaving_open: bool,
    leaving_url: &'static str,
    /// The credit whose licence is open.
    licence: Option<&'static str>,
    logo: Option<ImageId>,
    /// The Liquid tile's picture (light, dark) and the gallery picture's, as kept for the tiles.
    liquid_tile: [Option<(ImageId, Vec2)>; 2],
    gallery_tile: Option<(String, Option<(ImageId, Vec2)>)>,
    /// A language file or a gallery picture was asked for and has not come back.
    ocr_pending: bool,
    gallery_pending: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            page: Page::Root,
            shown: Page::Root,
            slide: Spring::new(0.0),
            name_open: false,
            name_text: String::new(),
            author_open: false,
            author_text: String::new(),
            leaving_open: false,
            leaving_url: "",
            licence: None,
            logo: None,
            liquid_tile: [None, None],
            gallery_tile: None,
            ocr_pending: false,
            gallery_pending: false,
        }
    }
}

impl State {
    /// Opens Settings straight on a page, as Arrange categories does.
    pub fn open_on(&mut self, page: Page) {
        self.page = page;
        self.shown = page;
        self.slide = Spring::new((page != Page::Root) as u32 as f32);
    }
}

/// The pictures on the Liquid and Gallery tiles, made when first needed.
fn wallpaper_thumbs(state: &mut State, ctx: &mut Context, data: &Data) -> [Option<(ImageId, Vec2)>; 2] {
    let dark = ctx.theme.dark as usize;
    if state.liquid_tile[dark].is_none() {
        state.liquid_tile[dark] = crate::wallpaper::liquid_thumb(dark == 1)
            .map(|(w, h, px)| (ctx.add_image(w, h, px), vec2(w as f32, h as f32)));
    }
    let name = data.prefs.wallpaper_picture.clone();
    if state.gallery_tile.as_ref().map(|t| &t.0) != name.as_ref() {
        if let Some((_, Some((old, _)))) = state.gallery_tile.take() {
            ctx.remove_image(old);
        }
        if let (Some(name), Some(dir)) = (name, &data.data_dir) {
            let thumb = crate::wallpaper::file_thumb(&dir.join(&name))
                .map(|(w, h, px)| (ctx.add_image(w, h, px), vec2(w as f32, h as f32)));
            state.gallery_tile = Some((name, thumb));
        }
    }
    [state.liquid_tile[dark], state.gallery_tile.as_ref().and_then(|t| t.1)]
}

const REPO: &str = "https://github.com/ArtefactApp/Artefact";
const ISSUES: &str = "https://github.com/ArtefactApp/Artefact/issues";
const ENGINE: &str = "0.1.0";
/// What turning on Documents only hides from Home.
const NOT_DOCUMENTS: [Category; 4] = [Category::Notes, Category::Todo, Category::Images, Category::Audio];

pub fn show(state: &mut State, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data) {
    if state.logo.is_none() {
        state.logo = load_logo(ctx);
    }
    host_rows::poll(state, ctx, data);
    // A sub-page slides in over the root page, which moves back a little.
    if state.page != Page::Root {
        state.shown = state.page;
    }
    let target = (state.page != Page::Root) as u32 as f32;
    let tuning = ctx.tuning(Tuning::new(0.34, 1.0));
    if state.slide.step_within(target, tuning, ctx.dt, 0.0005) {
        ctx.request_repaint();
    }
    let t = state.slide.value.clamp(0.0, 1.0);
    let width = ctx.screen.width();
    if t < 0.999 || state.page == Page::Root {
        ctx.cached_layer("settings root", vec2(-0.25 * width * t, 0.0), 1.0 - t, |ctx| {
            root_screen(state, ctx, area, nav, data)
        });
    }
    if state.page != Page::Root || t > 0.001 {
        ctx.cached_layer("settings page", vec2(width * (1.0 - t), 0.0), 1.0, |ctx| {
            sub_screen(state, ctx, area, data)
        });
    }

    create_menu::overlay(ctx, data);
    let dialog_open = state.name_open || state.author_open || state.leaving_open;
    dialogs_of(state, ctx, data);
    // Back from a sub-page goes to the root page; on the root page the shell
    // takes the key.
    if !dialog_open && state.page != Page::Root && ctx.input.take_key(Key::Escape) {
        state.page = Page::Root;
        ctx.request_repaint();
    }
}

fn root_screen(state: &mut State, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data) {
    if header::page(ctx, area, "settings root page", tr("home_settings"), |ui| root(state, ui, nav, data)) {
        nav.back();
    }
}

fn sub_screen(state: &mut State, ctx: &mut Context, area: Rect, data: &mut Data) {
    let back = match state.shown {
        Page::AppLanguage => {
            header::page(ctx, area, "settings language page", tr("settings_language"), |ui| pages::language(ui, data))
        }
        Page::ReadAloud => header::page(ctx, area, "settings read aloud page", tr("settings_read_aloud_language"), |ui| {
            pages::read_aloud(ui, data)
        }),
        Page::Categories => header::page(ctx, area, "settings categories page", tr("settings_home_categories"), |ui| {
            pages::categories(ui, data)
        }),
        Page::Licences => header::page(ctx, area, "settings licences page", tr("home_licences"), |ui| {
            pages::licences(state, ui)
        }),
        Page::Ocr => header::page(ctx, area, "settings ocr page", tr("ocr_language"), |ui| {
            pages::ocr(state, ui, data)
        }),
        Page::WhatsNew => header::page(ctx, area, "settings whats new page", tr("whatsnew_row"), |ui| {
            whatsnew::page(ui)
        }),
        Page::Root => false,
    };
    if back {
        state.page = Page::Root;
    }
}

/// The glass preset the style matches, or "Custom".
fn glass_name(style: &GlassStyle) -> &'static str {
    GlassStyle::PRESETS.iter().find(|p| p.1 == *style).map_or("Custom", |p| p.0)
}

/// The motion preset the style matches, or "Custom".
fn motion_name(style: &MotionStyle) -> &'static str {
    MotionStyle::PRESETS.iter().find(|p| p.1 == *style).map_or("Custom", |p| p.0)
}

fn root(state: &mut State, ui: &mut Ui, nav: &mut Nav, data: &mut Data) {
    // ---- Look & feel
    text::section_heading(ui, tr("settings_look"), false);
    rows::panel(ui, |ui, list| {
        let theme = match data.theme {
            ThemeChoice::System => 0,
            ThemeChoice::Light => 1,
            ThemeChoice::Dark => 2,
        };
        if let Some(i) = ui.padded(vec2(14.0, 10.0), |ui| pickers::theme_tiles(ui, theme)) {
            data.theme = [ThemeChoice::System, ThemeChoice::Light, ThemeChoice::Dark][i];
        }
        ui.padded(vec2(18.0, 2.0), |ui| ui.caption(tr("settings_app_appearance")));
        list.block();
        for (clean, name, note) in
            [(false, tr("app_style_glass"), tr("app_style_glass_detail")), (true, "Clean", tr("app_style_clean_detail"))]
        {
            let on = data.prefs.clean == clean;
            let icon = if on { Icon::Check } else { Icon::Layers };
            let row = Row::new(name).icon(icon, if on { Color::BLUE } else { Color::INDIGO }).note(note);
            if list.nav(ui, row).clicked && !on {
                data.prefs.clean = clean;
                // Clean is solid surfaces: the glass setting that does that.
                ui.ctx.theme.reduce_transparency = clean;
            }
        }
        ui.padded(vec2(18.0, 2.0), |ui| ui.caption("App font"));
        if let Some(i) = ui.padded(vec2(14.0, 6.0), |ui| pickers::font_tiles(ui, data.prefs.font as usize)) {
            data.prefs.font = AppFont::ALL[i];
        }
        list.block();
        let row = Row::new(tr("settings_toolbar_labels"))
            .icon(Icon::Keyboard, Color::TEAL)
            .note(tr("settings_toolbar_labels_body"))
            .tint(Color::TEAL);
        list.toggle(ui, row, &mut data.prefs.toolbar_labels);
        let quick = Row::new(tr("quick_todo_add_tile")).icon(Icon::Check, Color::TEAL);
        if host::ANDROID && list.nav(ui, quick).clicked {
            host_rows::ask(ui.ctx, "quick_todo_tile", "");
        }
        let language = data.prefs.language.map_or(crate::i18n::system_name(), |i| data::LANGUAGES[i].name);
        let row = Row::new(tr("settings_language")).globe(Color::BLUE).note(language).chevron();
        if list.nav(ui, row).clicked {
            state.page = Page::AppLanguage;
        }
        let both = format!(
            "{} · {}",
            if ui.ctx.theme.experimental_glass {
                tr("rs_experimental_glass")
            } else if data.glass_legacy {
                "Legacy"
            } else {
                glass_name(&ui.ctx.theme.glass_style)
            },
            motion_name(&ui.ctx.theme.motion_style())
        );
        let row = Row::new(tr("settings_glass_motion")).icon(Icon::Drop, Color::INDIGO).note(&both).chevron();
        if list.nav(ui, row).clicked {
            nav.push(Route::GlassAndMotion);
        }
        let mut haptics = ui.ctx.theme.haptics;
        let row = Row::new(tr("settings_haptics")).icon(Icon::Phone, Color::PINK).tint(Color::TEAL);
        if list.toggle(ui, row, &mut haptics) {
            ui.ctx.theme.haptics = haptics;
        }
    });

    // ---- Personalization
    text::section_heading(ui, tr("settings_personalization"), false);
    rows::panel(ui, |ui, list| {
        let name = data.owner_name.clone();
        let row = Row::new(tr("settings_your_name")).icon(Icon::User, Color::ORANGE).note_if(Some(&name)).chevron();
        if list.nav(ui, row).clicked {
            state.name_text = data.owner_name.clone();
            state.name_open = true;
        }
        let row = Row::new(tr("lock_app"))
            .icon(Icon::Eye, Color::PURPLE)
            .note(tr("lock_app_body"))
            .tint(Color::TEAL);
        if list.toggle(ui, row, &mut data.prefs.app_lock) {
            host_rows::tell(ui.ctx, "app_lock", data.prefs.app_lock);
            if !host::ANDROID {
                ui.ctx.toast(Some(Icon::Phone), "App lock asks for your fingerprint, face or PIN on the phone");
            }
        }
        if !data.prefs.clean {
            ui.padded(vec2(18.0, 2.0), |ui| ui.caption(tr("settings_wallpaper")));
        }
        let selected = Wallpaper::ALL.iter().position(|w| *w == data.prefs.wallpaper).unwrap_or(0);
        let picked = if data.prefs.clean {
            None
        } else {
            let tiles = wallpaper_thumbs(state, ui.ctx, data);
            ui.padded(vec2(14.0, 6.0), |ui| pickers::wallpaper_tiles(ui, selected, tiles))
        };
        if let Some(i) = picked {
            // The Gallery tile picks a new picture every time; the others switch at once.
            if Wallpaper::ALL[i] == Wallpaper::Gallery {
                state.gallery_pending = true;
                if host::ANDROID {
                    host::pick_image(ui.ctx);
                } else {
                    host::pick_files(ui.ctx, "wallpaper", &["image/*"], false);
                }
            } else {
                data.prefs.wallpaper = Wallpaper::ALL[i];
            }
        }
        list.block();
    });

    // ---- Home
    text::section_heading(ui, "Home", false);
    rows::panel(ui, |ui, list| {
        let mut documents_only = NOT_DOCUMENTS.iter().all(|c| data.hidden_categories.contains(c));
        let row = Row::new("Documents only")
            .icon(Icon::Folder, Color::BLUE)
            .note("Hide notes, lists, voice notes and images from Home")
            .tint(Color::TEAL);
        if list.toggle(ui, row, &mut documents_only) {
            for category in NOT_DOCUMENTS {
                data.hidden_categories.retain(|c| *c != category);
                if documents_only {
                    data.hidden_categories.push(category);
                }
            }
            data.prefs.dock_search = documents_only;
        }
        let shown = pages::shown_names(data);
        let row = Row::new(tr("settings_home_categories")).icon(Icon::Sliders, Color::INDIGO).note_if(Some(&shown)).chevron();
        if list.nav(ui, row).clicked {
            state.page = Page::Categories;
        }
        let row = Row::new("Search button beside +")
            .icon(Icon::Search, Color::ORANGE)
            .note("Instead of the microphone that records a voice note")
            .tint(Color::TEAL);
        list.toggle(ui, row, &mut data.prefs.dock_search);
        dock_page::row(ui, list, data);
        let row = Row::new(tr("rs_plus_menu")).icon(Icon::Plus, Color::GREEN).note(tr("rs_plus_menu_note")).chevron();
        if list.nav(ui, row).clicked {
            create_menu::request(ui.ctx);
        }
        let names = [tr("voice_note"), tr("home_scan_qr"), tr("create_note"), "None"];
        let row = Row::new(tr("settings_home_shortcut"))
            .icon(Icon::Sliders, Color::PURPLE)
            .note(names[data.home_shortcut.min(3)])
            .tint(Color::TEAL);
        if list.nav(ui, row).clicked {
            data.home_shortcut = (data.home_shortcut + 1) % names.len();
            ui.ctx.haptic(Feel::Tick);
        }
    });

    // ---- Reading
    text::section_heading(ui, tr("settings_reading"), false);
    rows::panel(ui, |ui, list| {
        let ocr = data.prefs.ocr_model.as_deref().map_or("English".to_string(), host_rows::model_label);
        let row = Row::new(tr("ocr_language")).icon(Icon::Keyboard, Color::BLUE).note(&ocr).chevron();
        if list.nav(ui, row).clicked {
            state.page = Page::Ocr;
        }
        let voice = match &data.prefs.speech_tag {
            None => trf("settings_language_system", &[&crate::i18n::system_name()]),
            Some(tag) => pages::speech_languages().into_iter().find(|(t, _)| t == tag).map_or_else(|| tag.clone(), |(_, n)| n),
        };
        let row = Row::new(tr("settings_read_aloud_language")).icon(Icon::Volume, Color::INDIGO).note(&voice).chevron();
        if list.nav(ui, row).clicked {
            state.page = Page::ReadAloud;
        }
        let s = &mut data.prefs;
        let mut quick_preview = data.quick_preview;
        let toggles: [(&str, &str, Icon, Color, &mut bool); 10] = [
            (
                tr("settings_open_in_night_mode"),
                tr("settings_open_in_night_mode_body"),
                Icon::Moon,
                Color::INDIGO,
                &mut s.night_mode,
            ),
            (
                tr("settings_quick_preview"),
                tr("settings_quick_preview_body"),
                Icon::Window,
                Color::BLUE,
                &mut quick_preview,
            ),
            (
                tr("settings_keep_copies"),
                tr("settings_keep_copies_body"),
                Icon::Copy,
                Color::TEAL,
                &mut s.keep_copies,
            ),
            (
                "Phone folders on Home",
                "A chip for each folder you added in Files.",
                Icon::Folder,
                Color::BLUE,
                &mut s.folder_chips,
            ),
            (
                tr("settings_open_button"),
                tr("settings_open_button_body"),
                Icon::Folder,
                Color::BLUE,
                &mut s.open_button,
            ),
            (
                tr("settings_pdf_recents_cards"),
                tr("settings_pdf_recents_cards_body"),
                Icon::Window,
                Color::BLUE,
                &mut s.pdf_recents_cards,
            ),
            (
                tr("home_keep_screen_on"),
                tr("home_keep_screen_on_body"),
                Icon::Sun,
                Color::ORANGE,
                &mut s.keep_screen_on,
            ),
            (
                tr("home_status_bar_in_documents"),
                tr("home_status_bar_in_documents_body"),
                Icon::Phone,
                Color::BLUE,
                &mut s.status_bar,
            ),
            (
                tr("home_search_count"),
                tr("home_search_count_body"),
                Icon::Info,
                Color::TEAL,
                &mut s.search_count,
            ),
            (
                tr("home_keyboard_shortcuts"),
                tr("home_keyboard_shortcuts_body"),
                Icon::Keyboard,
                Color::INDIGO,
                &mut s.shortcuts,
            ),
        ];
        for (label, body, icon, tile, on) in toggles {
            if list.toggle(ui, Row::new(label).icon(icon, tile).note(body).tint(Color::TEAL), on)
                && label == tr("settings_pdf_recents_cards")
            {
                host_rows::tell(ui.ctx, "pdf_recents_cards", *on);
            }
            if label == tr("settings_quick_preview") && *on {
                let row = Row::new(tr("preview_preferred_apps")).icon(Icon::Folder, Color::BLUE).chevron();
                if list.nav(ui, row).clicked {
                    host_rows::ask(ui.ctx, "preferred_apps", "Choose the apps on the phone");
                }
            }
        }
        data.quick_preview = quick_preview;
    });

    // ---- Forms
    text::section_heading(ui, tr("settings_forms"), false);
    rows::panel(ui, |ui, list| {
        let author = if data.prefs.author.is_empty() {
            tr("home_author_hint")
        } else {
            data.prefs.author.as_str()
        };
        let row = Row::new(tr("home_author_title")).icon(Icon::User, Color::BLUE).note(author).chevron();
        if list.nav(ui, row).clicked {
            state.author_text = data.prefs.author.clone();
            state.author_open = true;
        }
        let row = Row::new(tr("home_offer_suggestions"))
            .icon(Icon::Pencil, Color::ORANGE)
            .tint(Color::TEAL);
        list.toggle(ui, row, &mut data.prefs.offer_suggestions);
        let row = Row::new(tr("home_clear_suggestions")).icon(Icon::Trash, Color::RED);
        if list.nav(ui, row).clicked {
            crate::screens::viewer::annotate::clear_suggestions(data.data_dir.as_deref());
            ui.ctx.toast(Some(Icon::Check), tr("msg_suggestions_cleared"));
        }
    });

    // ---- Export
    ui.space(12.0);
    rows::panel(ui, |ui, list| {
        let row = Row::new(tr("settings_export_library")).icon(Icon::Download, Color::BLUE);
        if list.nav(ui, row).clicked {
            match export::write(data) {
                Some(zip) => {
                    host::hand_file(ui.ctx, data.data_dir.as_deref(), &zip, "Artefact-library.zip", host::Hand::Downloads)
                }
                None => ui.ctx.toast(Some(Icon::Warning), tr("settings_export_library_failed")),
            }
        }
        ui.padded(vec2(18.0, 6.0), |ui| {
            ui.caption(tr("settings_export_library_scope"))
        });
        list.block();
    });

    // ---- About
    text::section_heading(ui, tr("settings_about"), false);
    rows::panel(ui, |ui, list| {
        if list.nav(ui, Row::new(tr("whatsnew_row")).icon(Icon::Star, Color::PINK)).clicked {
            state.page = Page::WhatsNew;
        }
        if list.nav(ui, Row::new(tr("settings_show_welcome")).icon(Icon::Star, Color::BLUE)).clicked {
            data.onboarded = false;
            nav.home();
            nav.replace(Route::Onboarding);
        }
        let row = Row::new(tr("home_report_problem")).icon(Icon::Mail, Color::RED).chevron();
        if list.nav(ui, row).clicked {
            state.leaving_url = ISSUES;
            state.leaving_open = true;
        }
        let row = Row::new(tr("home_source_code")).icon(Icon::Layers, Color::INDIGO).chevron();
        if list.nav(ui, row).clicked {
            ui.ctx.host_commands.push(HostCommand::OpenUrl(REPO.into()));
        }
        let row = Row::new(tr("licences_row")).icon(Icon::Heart, Color::TEAL).chevron();
        if list.nav(ui, row).clicked {
            state.page = Page::Licences;
        }
    });

    footer(state, ui);
}

/// The logo, the name, the version and the credits. A long press copies the
/// version.
fn footer(state: &State, ui: &mut Ui) {
    let version = trf("home_version", &[&env!("CARGO_PKG_VERSION"), &ENGINE]);
    ui.space(22.0);
    let (_, shown) = ui.scope(|ui| {
        ui.spacing = 6.0;
        ui.align = Align::Center;
        if let Some(logo) = state.logo {
            ui.image(logo, vec2(44.0, 44.0), 10.0);
        }
        let title = TextStyle::new(ui.ctx.theme.body_size + 2.0).weight(Weight::Semibold);
        text::on_wallpaper(ui, "Artefact", title, 1.0);
        let wrap = (ui.available_width() - 40.0).max(120.0);
        let centered = |size: f32| TextStyle::new(size).wrap(wrap).align(TextAlign::Center);
        let caption = ui.ctx.theme.caption_size;
        text::on_wallpaper(ui, &version, centered(caption), 0.78);
        ui.space(8.0);
        let credits = tr("settings_credits_body");
        text::on_wallpaper(ui, credits, centered(caption), 0.78);
        ui.space(2.0);
        let legal = tr("home_legal_notice");
        text::on_wallpaper(ui, legal, centered(caption), 0.55);
    });
    let hit = Rect::from_min_size(shown.min, vec2(ui.available_width().max(shown.width()), shown.height()));
    let r = ui.interact(ui.make_id("settings footer"), hit, Sense::Click);
    let press = PressEffect::update_with(ui.ctx, &r, 0.0, true);
    if r.clicked && press.bloomed {
        ui.ctx.copy_text(version);
        ui.ctx.toast(Some(Icon::Copy), tr("home_version_copied"));
    }
}

/// The dialogs, drawn above every page.
fn dialogs_of(state: &mut State, ctx: &mut Context, data: &mut Data) {
    let asked = dialogs::ask(
        ctx,
        "settings name dialog",
        &mut state.name_open,
        Icon::User,
        Color::ORANGE,
        tr("settings_your_name"),
        tr("settings_your_name_hint"),
        "Done",
        &mut state.name_text,
    );
    if asked == Some(Answer::Confirm) {
        data.owner_name = state.name_text.trim().to_string();
    }
    let asked = dialogs::ask(
        ctx,
        "settings author dialog",
        &mut state.author_open,
        Icon::User,
        Color::BLUE,
        tr("home_author_title"),
        tr("settings_your_name"),
        "OK",
        &mut state.author_text,
    );
    if asked == Some(Answer::Confirm) {
        data.prefs.author = state.author_text.trim().to_string();
    }
    dialogs::leaving(ctx, &mut state.leaving_open, state.leaving_url);
}

/// The logo of the footer, scaled down once.
fn load_logo(ctx: &mut Context) -> Option<ImageId> {
    let bytes = include_bytes!("../../../assets/artefact_logo.png");
    let image = image::load_from_memory(bytes).ok()?;
    let image = image.resize(176, 176, image::imageops::FilterType::Triangle).to_rgba8();
    let (w, h) = image.dimensions();
    Some(ctx.add_image(w, h, image.into_raw()))
}
