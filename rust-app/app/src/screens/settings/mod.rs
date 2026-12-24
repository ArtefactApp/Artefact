//! Settings: every app-wide preference in sections of rows, with the pages
//! that slide in over it (App language, Read aloud language, Categories and
//! the open source licences). Liquid glass & motion is a screen of its own
//! (`Route::GlassAndMotion`).
//!
//! Values are mock: they live in [`State`] and in `mock::Data` (theme, owner
//! name, categories). The theme, haptics and the glass and motion settings
//! that other screens feel are the live ones of `ctx.theme`.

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

use rust_glass::context::HostCommand;
use rust_glass::input::Key;
use rust_glass::prelude::*;
use rust_glass::widgets::press::PressEffect;

use crate::host;
use crate::kit::header;
use crate::kit::rows::{self, Row};
use crate::kit::text;
use crate::mock::{Category, Data, ThemeChoice};
use crate::shell::{Nav, Route};

use dialogs::Answer;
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
    if header::page(ctx, area, "settings root page", "Settings", |ui| root(state, ui, nav, data)) {
        nav.back();
    }
}

fn sub_screen(state: &mut State, ctx: &mut Context, area: Rect, data: &mut Data) {
    let back = match state.shown {
        Page::AppLanguage => {
            header::page(ctx, area, "settings language page", "App language", |ui| pages::language(ui, data))
        }
        Page::ReadAloud => header::page(ctx, area, "settings read aloud page", "Read aloud language", |ui| {
            pages::read_aloud(ui, data)
        }),
        Page::Categories => header::page(ctx, area, "settings categories page", "Categories", |ui| {
            pages::categories(ui, data)
        }),
        Page::Licences => header::page(ctx, area, "settings licences page", "Open-source licences", |ui| {
            pages::licences(state, ui)
        }),
        Page::Ocr => header::page(ctx, area, "settings ocr page", "Text recognition language", |ui| {
            pages::ocr(state, ui, data)
        }),
        Page::WhatsNew => header::page(ctx, area, "settings whats new page", "What’s new", |ui| {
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
    text::section_heading(ui, "Look & feel", false);
    rows::panel(ui, |ui, list| {
        let theme = match data.theme {
            ThemeChoice::System => 0,
            ThemeChoice::Light => 1,
            ThemeChoice::Dark => 2,
        };
        if let Some(i) = ui.padded(vec2(14.0, 10.0), |ui| pickers::theme_tiles(ui, theme)) {
            data.theme = [ThemeChoice::System, ThemeChoice::Light, ThemeChoice::Dark][i];
        }
        ui.padded(vec2(18.0, 2.0), |ui| ui.caption("App appearance"));
        list.block();
        for (clean, name, note) in
            [(false, "Liquid Glass", "Default · Translucent surfaces"), (true, "Clean", "Solid surfaces")]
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
        let row = Row::new("Toolbar labels")
            .icon(Icon::Keyboard, Color::TEAL)
            .note("Name each tool under its glyph in the bars.")
            .tint(Color::TEAL);
        list.toggle(ui, row, &mut data.prefs.toolbar_labels);
        let quick = Row::new("To-do tile in Quick Settings").icon(Icon::Check, Color::TEAL);
        if host::ANDROID && list.nav(ui, quick).clicked {
            host_rows::ask(ui.ctx, "quick_todo_tile", "");
        }
        let language = data.prefs.language.map_or(data::SYSTEM_LANGUAGE, |i| data::LANGUAGES[i].name);
        let row = Row::new("App language").globe(Color::BLUE).note(language).chevron();
        if list.nav(ui, row).clicked {
            state.page = Page::AppLanguage;
        }
        let both = format!(
            "{} · {}",
            if data.glass_legacy { "Legacy" } else { glass_name(&ui.ctx.theme.glass_style) },
            motion_name(&ui.ctx.theme.motion_style())
        );
        let row = Row::new("Liquid glass & motion").icon(Icon::Drop, Color::INDIGO).note(&both).chevron();
        if list.nav(ui, row).clicked {
            nav.push(Route::GlassAndMotion);
        }
        let mut haptics = ui.ctx.theme.haptics;
        let row = Row::new("Haptic feedback").icon(Icon::Phone, Color::PINK).tint(Color::TEAL);
        if list.toggle(ui, row, &mut haptics) {
            ui.ctx.theme.haptics = haptics;
        }
    });

    // ---- Personalization
    text::section_heading(ui, "Personalization", false);
    rows::panel(ui, |ui, list| {
        let name = data.owner_name.clone();
        let row = Row::new("Your name").icon(Icon::User, Color::ORANGE).note_if(Some(&name)).chevron();
        if list.nav(ui, row).clicked {
            state.name_text = data.owner_name.clone();
            state.name_open = true;
        }
        let row = Row::new("App lock")
            .icon(Icon::Eye, Color::PURPLE)
            .note("Ask for your fingerprint, face or phone PIN when Artefact opens")
            .tint(Color::TEAL);
        if list.toggle(ui, row, &mut data.prefs.app_lock) {
            host_rows::tell(ui.ctx, "app_lock", data.prefs.app_lock);
            if !host::ANDROID {
                ui.ctx.toast(Some(Icon::Phone), "App lock asks for your fingerprint, face or PIN on the phone");
            }
        }
        if !data.prefs.clean {
            ui.padded(vec2(18.0, 2.0), |ui| ui.caption("Wallpaper"));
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
        let row = Row::new("Categories").icon(Icon::Sliders, Color::INDIGO).note_if(Some(&shown)).chevron();
        if list.nav(ui, row).clicked {
            state.page = Page::Categories;
        }
        let row = Row::new("Search button beside +")
            .icon(Icon::Search, Color::ORANGE)
            .note("Instead of the microphone that records a voice note")
            .tint(Color::TEAL);
        list.toggle(ui, row, &mut data.prefs.dock_search);
        dock_page::row(ui, list, data);
        let names = ["Voice note", "Scan QR code", "New note", "None"];
        let row = Row::new("Home shortcut")
            .icon(Icon::Sliders, Color::PURPLE)
            .note(names[data.home_shortcut.min(3)])
            .tint(Color::TEAL);
        if list.nav(ui, row).clicked {
            data.home_shortcut = (data.home_shortcut + 1) % names.len();
            ui.ctx.haptic(Feel::Tick);
        }
    });

    // ---- Reading
    text::section_heading(ui, "Reading", false);
    rows::panel(ui, |ui, list| {
        let ocr = data.prefs.ocr_model.as_deref().map_or("English".to_string(), host_rows::model_label);
        let row = Row::new("Text recognition language").icon(Icon::Keyboard, Color::BLUE).note(&ocr).chevron();
        if list.nav(ui, row).clicked {
            state.page = Page::Ocr;
        }
        let voice = data.prefs.voice.map_or_else(
            || format!("System default ({})", data::SYSTEM_LANGUAGE),
            |i| data::VOICES[i].to_string(),
        );
        let row = Row::new("Read aloud language").icon(Icon::Volume, Color::INDIGO).note(&voice).chevron();
        if list.nav(ui, row).clicked {
            state.page = Page::ReadAloud;
        }
        let s = &mut data.prefs;
        let mut quick_preview = data.quick_preview;
        let toggles: [(&str, &str, Icon, Color, &mut bool); 9] = [
            (
                "Always open PDFs and documents in night mode",
                "Open each PDF and document with night mode enabled.",
                Icon::Moon,
                Color::INDIGO,
                &mut s.night_mode,
            ),
            (
                "Quick Preview",
                "Files other apps open show in a floating card over them first",
                Icon::Window,
                Color::BLUE,
                &mut quick_preview,
            ),
            (
                "Keep copies for Recent",
                "Keeps a copy of files other apps lend for one visit, so Recent can open them later.",
                Icon::Copy,
                Color::TEAL,
                &mut s.keep_copies,
            ),
            (
                "Open button in documents",
                "In a document, the Share button becomes Open, for another file. Hold it to share.",
                Icon::Folder,
                Color::BLUE,
                &mut s.open_button,
            ),
            (
                "Separate PDF cards in Android Recents",
                "Open each PDF in its own card on Android’s recent apps screen.",
                Icon::Window,
                Color::BLUE,
                &mut s.pdf_recents_cards,
            ),
            (
                "Keep the screen on",
                "Keeps the screen on while you read, for up to 30 minutes without a touch.",
                Icon::Sun,
                Color::ORANGE,
                &mut s.keep_screen_on,
            ),
            (
                "Show the status bar in documents",
                "The status bar shows with the toolbars.",
                Icon::Phone,
                Color::BLUE,
                &mut s.status_bar,
            ),
            (
                "Show the number of search results",
                "Find in a document shows which result you're on and how many there are, such as 3 of 12.",
                Icon::Info,
                Color::TEAL,
                &mut s.search_count,
            ),
            (
                "Keyboard shortcuts",
                "With a keyboard connected: N or Page Down for the next page, P or Page Up for the previous one.",
                Icon::Keyboard,
                Color::INDIGO,
                &mut s.shortcuts,
            ),
        ];
        for (label, body, icon, tile, on) in toggles {
            if list.toggle(ui, Row::new(label).icon(icon, tile).note(body).tint(Color::TEAL), on)
                && label.starts_with("Separate PDF")
            {
                host_rows::tell(ui.ctx, "pdf_recents_cards", *on);
            }
            if label == "Quick Preview" && *on {
                let row = Row::new("Preferred apps for Quick Preview").icon(Icon::Folder, Color::BLUE).chevron();
                if list.nav(ui, row).clicked {
                    host_rows::ask(ui.ctx, "preferred_apps", "Choose the apps on the phone");
                }
            }
        }
        data.quick_preview = quick_preview;
    });

    // ---- Forms
    text::section_heading(ui, "Forms", false);
    rows::panel(ui, |ui, list| {
        let author = if data.prefs.author.is_empty() {
            "Tap to enter your name, to show on your comments"
        } else {
            data.prefs.author.as_str()
        };
        let row = Row::new("Your name on comments").icon(Icon::User, Color::BLUE).note(author).chevron();
        if list.nav(ui, row).clicked {
            state.author_text = data.prefs.author.clone();
            state.author_open = true;
        }
        let row = Row::new("Offer words you used before when filling in forms")
            .icon(Icon::Pencil, Color::ORANGE)
            .tint(Color::TEAL);
        list.toggle(ui, row, &mut data.prefs.offer_suggestions);
        let row = Row::new("Clear suggestions").icon(Icon::Trash, Color::RED);
        if list.nav(ui, row).clicked {
            ui.ctx.toast(Some(Icon::Check), "Suggestions cleared");
        }
    });

    // ---- Export
    ui.space(12.0);
    rows::panel(ui, |ui, list| {
        let row = Row::new("Export library").icon(Icon::Download, Color::BLUE);
        if list.nav(ui, row).clicked {
            match export::write(data) {
                Some(zip) => {
                    host::hand_file(ui.ctx, data.data_dir.as_deref(), &zip, "Artefact-library.zip", host::Hand::Downloads)
                }
                None => ui.ctx.toast(Some(Icon::Warning), "Could not export the library."),
            }
        }
        ui.padded(vec2(18.0, 6.0), |ui| {
            ui.caption("Save notes, folders and their media as a ZIP. Locked notes, linked documents and settings are excluded.")
        });
        list.block();
    });

    // ---- About
    text::section_heading(ui, "About", false);
    rows::panel(ui, |ui, list| {
        if list.nav(ui, Row::new("What’s new").icon(Icon::Star, Color::PINK)).clicked {
            state.page = Page::WhatsNew;
        }
        if list.nav(ui, Row::new("Show the welcome again").icon(Icon::Star, Color::BLUE)).clicked {
            data.onboarded = false;
            nav.home();
            nav.replace(Route::Onboarding);
        }
        let row = Row::new("Report a problem or request a feature").icon(Icon::Mail, Color::RED).chevron();
        if list.nav(ui, row).clicked {
            state.leaving_url = ISSUES;
            state.leaving_open = true;
        }
        let row = Row::new("Source code").icon(Icon::Layers, Color::INDIGO).chevron();
        if list.nav(ui, row).clicked {
            ui.ctx.host_commands.push(HostCommand::OpenUrl(REPO.into()));
        }
        let row = Row::new("Built with open source").icon(Icon::Heart, Color::TEAL).chevron();
        if list.nav(ui, row).clicked {
            state.page = Page::Licences;
        }
    });

    footer(state, ui);
}

/// The logo, the name, the version and the credits. A long press copies the
/// version.
fn footer(state: &State, ui: &mut Ui) {
    let version = format!("Version {} (engine {ENGINE})", env!("CARGO_PKG_VERSION"));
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
        let credits = "Artefact is built on open source: storytold's PdfCraft, WordCraft, DeckCraft, GridCraft and LightCraft engines, PdfCraft for Android by the ArtCraft Team, and the rust-glass liquid glass.";
        text::on_wallpaper(ui, credits, centered(caption), 0.78);
        ui.space(2.0);
        let legal = "Artefact is built on the Rust engine of PdfCraft by storytold, and on PdfCraft for Android by the ArtCraft Team. MIT OR Apache-2.0. Artefact is not affiliated with Adobe; Acrobat is a trademark of Adobe Inc.";
        text::on_wallpaper(ui, legal, centered(caption), 0.55);
    });
    let hit = Rect::from_min_size(shown.min, vec2(ui.available_width().max(shown.width()), shown.height()));
    let r = ui.interact(ui.make_id("settings footer"), hit, Sense::Click);
    let press = PressEffect::update_with(ui.ctx, &r, 0.0, true);
    if r.clicked && press.bloomed {
        ui.ctx.copy_text(version);
        ui.ctx.toast(Some(Icon::Copy), "Version copied");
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
        "Your name",
        "Shown above Today's greeting",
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
        "Your name on comments",
        "Your name",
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
