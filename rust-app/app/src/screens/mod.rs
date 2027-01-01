//! One module per screen, each owned by one agent. A screen is
//!
//! ```ignore
//! #[derive(Default)] pub struct State { .. }
//! pub fn show(state: &mut State, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data);
//! ```
//!
//! To add one: `pub mod name;`, a field in [`Screens`], and an arm in
//! [`Screens::show`]. Routes nobody built yet show [`placeholder`].

use rust_glass::prelude::*;

use crate::mock::Data;
use crate::shell::{Nav, Route, ToolKind};

pub mod audio;
pub mod files;
pub mod folders;
pub mod glass_motion;
pub mod home;
pub mod mind_map;
pub mod note;
pub mod office;
pub mod onboarding;
pub mod pages;
pub mod photo_editor;
pub mod photo_preview;
pub mod qr;
pub mod quick_preview;
pub mod settings;
pub mod sheet;
pub mod tabs;
pub mod todo;
pub mod tool_screens;
pub mod tools;
pub mod viewer;

/// The state of every screen, so it survives while another one is shown.
#[derive(Default)]
pub struct Screens {
    pub audio: audio::State,
    pub files: files::State,
    pub folders: folders::State,
    pub home: home::State,
    pub mind_map: mind_map::State,
    pub onboarding: onboarding::State,
    pub pages: pages::State,
    pub photo_editor: photo_editor::State,
    pub photo_preview: photo_preview::State,
    pub settings: settings::State,
    pub sheet: sheet::State,
    pub glass_motion: glass_motion::State,
    pub note: note::State,
    pub office: office::State,
    pub qr: qr::State,
    pub quick_preview: quick_preview::State,
    pub todo: todo::State,
    pub tools: tools::State,
    pub tool_screens: tool_screens::State,
    pub viewer: viewer::State,
}

impl Screens {
    /// Draws `route` into `area`.
    pub fn show(&mut self, route: Route, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data) {
        let from_desk = matches!(route, Route::Home | Route::Today | Route::Thoughts | Route::SavedLinks | Route::Folder(_));
        if !matches!(route, Route::Viewer(_) | Route::Office(_)) {
            self.note.md.leave();
        }
        match route {
            Route::Files => files::show(&mut self.files, ctx, area, nav, data),
            Route::Home => home::show(&mut self.home, ctx, area, nav, data),
            Route::Folder(id) => folders::show(&mut self.folders, id, ctx, area, nav, data),
            Route::Onboarding => onboarding::show(&mut self.onboarding, ctx, area, nav, data),
            Route::Today => home::show_today(&mut self.home, ctx, area, nav, data),
            Route::SavedLinks => home::links::show(ctx, area, nav, data),
            Route::Thoughts => home::show_thoughts(&mut self.home, ctx, area, nav, data),
            Route::Settings => settings::show(&mut self.settings, ctx, area, nav, data),
            Route::GlassAndMotion => glass_motion::show(&mut self.glass_motion, ctx, area, nav, data),
            Route::Note(_) => note::show(&mut self.note, ctx, area, nav, data),
            Route::Todo(_) => todo::show(&mut self.todo, ctx, area, nav, data),
            Route::MindMap(_) => mind_map::show(&mut self.mind_map, ctx, area, nav, data),
            Route::Sheet(_) => sheet::show(&mut self.sheet, ctx, area, nav, data),
            Route::Pages(_) => pages::show(&mut self.pages, ctx, area, nav, data),
            Route::PhotoEditor(_) => photo_editor::show(&mut self.photo_editor, ctx, area, nav, data),
            Route::PhotoPreview(_) => photo_preview::show(&mut self.photo_preview, ctx, area, nav, data),
            // A Markdown file is written as a note, not set on pages.
            Route::Viewer(doc) | Route::Office(doc) if self.note.md.wants(data, doc) => {
                note::md_screen::show(&mut self.note.md, ctx, area, nav, data, doc)
            }
            Route::Office(_) => office::show(&mut self.office, ctx, area, nav, data),
            Route::ToolScreen(ToolKind::ReadAloud) => {
                audio::show_read_aloud(&mut self.audio, ctx, area, nav, data)
            }
            Route::ToolScreen(ToolKind::VoiceNotes) => {
                audio::show_voice_notes(&mut self.audio, ctx, area, nav, data)
            }
            Route::ToolScreen(ToolKind::Qr) => qr::show_codes(&mut self.qr, ctx, area, nav, data),
            Route::QrScanner => qr::show_scanner(&mut self.qr, ctx, area, nav, data),
            Route::QuickPreview(_) => quick_preview::show(&mut self.quick_preview, ctx, area, nav, data),
            Route::Tools => tools::show(&mut self.tools, ctx, area, nav, data),
            Route::ToolScreen(kind) => {
                tool_screens::show(&mut self.tool_screens, kind, ctx, area, nav, data);
                if kind == ToolKind::Scan {
                    pages::after_scan(nav, data);
                }
            }
            Route::Viewer(doc) => {
                // What the Pages screen left for the viewer under it.
                if let Some(page) = pages::take_jump(doc) {
                    self.viewer.canvas_mut().go_to_page(page);
                }
                if pages::take_follow_up(doc) == Some(pages::FollowUp::EditPdf) {
                    self.viewer.edit_mut().start();
                }
                viewer::show(&mut self.viewer, ctx, area, nav, data, doc);
            }
        }
        // What the desk asked of the Files screen.
        if from_desk {
            let (tab, search) = self.home.take_files_requests();
            if let Some(tab) = tab {
                self.files.open_tab(tab);
            }
            if search {
                self.files.focus_search();
            }
        }
    }
}

/// A page for a route nobody built yet: its name, and a Back button.
pub fn placeholder(ctx: &mut Context, area: Rect, nav: &mut Nav, route: Route) {
    let id = ("placeholder", route);
    region(ctx, id, area, |ui| {
        ui.padded(vec2(16.0, 8.0), |ui| {
            ui.space(8.0);
            if nav.can_back() && ui.add(Button::new("").icon(Icon::ChevronLeft).back_beat()).clicked() {
                nav.back();
            }
            ui.space(24.0);
            ui.heading(&route.name());
            ui.secondary("Not built yet.");
            if !nav.can_back() {
                ui.space(12.0);
                if ui.button(crate::i18n::tr("voice_open_settings")).clicked() {
                    nav.push(Route::Settings);
                }
            }
        });
    });
}
