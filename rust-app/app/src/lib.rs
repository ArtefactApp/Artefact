//! Artefact's UI on rust-glass: every screen of the Kotlin app laid out the
//! same way, drawn with the library's own look and motion, on mock data.
//!
//! ```text
//! cargo run -p artefact-app
//! cargo run -p artefact-app -- --capture captures            # every route to PNG
//! cargo run -p artefact-app -- --capture captures --route home --dark
//! ```
//!
//! `--scenario NAME [--out DIR]` plays a scripted state of a screen.
//! `--capture DIR` renders the routes without a window. `--route NAME` picks
//! one, `--dark` renders in dark, `--size WxH@PPP` sets the size (default a
//! phone: 412x892 points at 2).
//!
//! The window runs on the engine (`backend`), over the files in Documents and
//! Downloads plus the folders in `ARTEFACT_DOCS`; `--mock` runs it on the mock
//! documents. Captures always use the mock.

pub mod backend;
pub mod capture;
#[cfg(not(target_os = "android"))]
mod desktop_folders;
pub mod host;
pub mod i18n;
pub mod kit;
mod kotlin_import;
pub mod launch;
pub mod mock;
pub mod mock_office;
pub mod perf;
pub mod screens;
pub mod shell;
pub mod store;
pub mod tabs;
pub mod thoughts;
mod thoughts_i18n;
#[cfg(test)]
mod rest_captures;
#[cfg(test)]
mod soft;
pub mod voice;
pub mod wallpaper;
pub mod widgets;

use rust_glass::prelude::*;

use mock::{Data, ThemeChoice};
use shell::{Nav, Route, Shell};

/// Milliseconds since this was first called (the app calls it first thing at
/// start): for the startup log.
pub fn startup_ms() -> u128 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_millis()
}

/// The whole app: the shell, the back stack, every screen's state and the
/// mock data.
pub struct ArtefactApp {
    pub shell: Shell,
    pub nav: Nav,
    pub screens: screens::Screens,
    pub data: Data,
    pub wallpaper: wallpaper::Wallpaper,
    /// The wallpaper choice Settings showed last frame.
    wall_seen: Option<screens::settings::Wallpaper>,
    /// Keeps `data`'s documents and the backend's library in step.
    pub library: backend::LibrarySync,
    /// The backend was given the window's waker.
    waking: bool,
    /// The language the phone speaks (what "System default" follows).
    system_tag: String,
    /// When a finger last touched the screen (the screen stays on 30 minutes after).
    last_touch: f64,
    /// The choices as last saved, to save when they change.
    saved: launch::Prefs,
    /// The user's glass, while the Clean appearance wears solid paper over it.
    clean: kit::clean::Clean,
    /// The user's own content, kept between starts (none in captures).
    store: Option<store::Store>,
    /// The backend, still being made (see `use_backend_early`).
    starting: Option<backend::Starting>,
    /// Frames drawn so far (the first ones tell the platform the app is up).
    frames: u32,
    /// Frames still to draw, back from the background, before the platform
    /// takes its picture of the last screen off the new, still black window.
    returning: u8,
    /// When the launch's splash began, while it plays.
    splash: Option<f64>,
    /// A launcher shortcut that needs the library (a document): done in the first frame.
    pending_go: Option<launch::Go>,
    /// The recent documents last handed to the launcher icon's menu.
    published: Vec<host::RecentShortcut>,
    host_watching: bool,
    /// This install had no saved content before this start (the Kotlin
    /// app's settings may come in), and whether the Kotlin import was looked at.
    fresh_store: bool,
    kotlin_checked: bool,
    /// The file another app handed over at the start: taken into the real
    /// library once it is up (until then a stand-in shows).
    pending_open: Option<launch::Handed>,
    /// The home-screen widgets' file, kept up to date.
    widgets: widgets::Export,
    /// The tab overview, over whatever document is open.
    pub tabs_ui: screens::tabs::Overview,
}

impl Default for ArtefactApp {
    fn default() -> Self {
        Self::new()
    }
}

impl ArtefactApp {
    /// The app on its home screen.
    pub fn new() -> Self {
        Self::at(Route::Home)
    }

    /// The app showing `route` first (for captures and for working on a
    /// screen). Back from it leaves the app.
    pub fn at(route: Route) -> Self {
        Self {
            shell: Shell::new(route),
            nav: Nav::new(route),
            screens: screens::Screens::default(),
            data: Data::new(),
            wallpaper: wallpaper::Wallpaper::new(),
            wall_seen: None,
            library: backend::LibrarySync::default(),
            waking: false,
            system_tag: i18n::system_tag(),
            last_touch: 0.0,
            saved: launch::Prefs::default(),
            clean: kit::clean::Clean::default(),
            store: None,
            starting: None,
            frames: 0,
            returning: 0,
            splash: None,
            pending_go: None,
            published: Vec::new(),
            host_watching: false,
            fresh_store: false,
            kotlin_checked: false,
            pending_open: None,
            widgets: widgets::Export::default(),
            tabs_ui: screens::tabs::Overview::default(),
        }
    }

    /// Runs the app on `backend` (the engine, from `backend::start`): its
    /// documents and recents replace the mock's.
    pub fn use_backend(&mut self, backend: backend::Handle) {
        self.data.backend = backend;
        self.waking = false;
        self.library.pull(&mut self.data);
    }

    /// Like `use_backend`, for a backend whose scan began on another thread: it
    /// is taken in the first frame, once the window is up and the scan has
    /// (very likely) finished, so starting the engine costs the first frame
    /// nothing it would not wait for anyway.
    pub fn use_backend_early(&mut self, backend: backend::Starting) {
        self.starting = Some(backend);
    }

    /// Keeps the user's content in `dir`: what was saved is loaded now, before
    /// the first frame (the mock content only seeds a first run).
    pub fn keep_in(&mut self, dir: &std::path::Path) {
        let mut store = store::Store::new(dir);
        let how = store.load(&mut self.data);
        log::info!("artefact: content {how:?} at {} ms", startup_ms());
        self.fresh_store = how != store::Loaded::Saved;
        // An update of the Kotlin app whose welcome was done: no welcome again.
        if how == store::Loaded::Seed && kotlin_import::kotlin_onboarded(dir) {
            store::start_fresh(&mut self.data);
            self.data.onboarded = true;
        } else if how == store::Loaded::Seed {
            // A first start: the welcome first, on an empty desk.
            store::start_fresh(&mut self.data);
            if self.nav.stack().len() == 1 && self.nav.current() == Route::Home {
                self.nav = Nav::new(Route::Onboarding);
                self.shell = Shell::new(Route::Onboarding);
            }
        }
        self.data.data_dir.get_or_insert_with(|| dir.to_path_buf());
        self.store = Some(store);
    }

    /// Where a launcher shortcut goes. `quietly` at the start of the app (no
    /// page move); a running app fades to the page.
    pub fn go(&mut self, go: launch::Go, quietly: bool) {
        let route = match go {
            launch::Go::Files => Route::Files,
            launch::Go::Todo | launch::Go::QuickTodo => {
                self.data.quick_todo = matches!(go, launch::Go::QuickTodo);
                let list = self.data.todos.iter().find(|l| l.pinned).or(self.data.todos.first()).map(|l| l.id);
                Route::Todo(list.unwrap_or_else(|| self.data.new_todo()))
            }
            launch::Go::Doc(id) => {
                let Some(kind) = self.data.doc(id).map(|d| d.kind) else { return };
                self.data.touch_recent(id);
                launch::full_route(kind, id)
            }
        };
        if quietly {
            self.nav.start_at(route);
        } else {
            self.nav.jump_to(route);
        }
    }

    /// The app as it was started: with what it remembers, and the file another
    /// app handed over, if any. A file to preview opens the floating card (as
    /// the first screen, so Back or Close leaves the app); a file to open
    /// shows in full above the desk.
    pub fn launched(l: launch::Launch) -> Self {
        #[cfg(not(test))]
        mock::use_real_clock();
        let mut app = Self::new();
        app.data.system_dark = l.system_dark;
        if let Some(dir) = &l.data_dir {
            let prefs = launch::Prefs::load(dir);
            app.data.apply(prefs);
            app.saved = prefs;
        }
        app.data.data_dir = l.data_dir.clone();
        if let Some(dir) = &l.data_dir {
            app.keep_in(dir);
        }
        let size = |p: &std::path::Path| std::fs::metadata(p).map_or(1, |m| (m.len() / 1024) as u32);
        if let Some(h) = l.preview {
            let id = app.data.add_external(&h.name, size(&h.path));
            let kind = app.data.doc(id).map_or(mock::DocKind::Pdf, |d| d.kind);
            let first =
                if app.data.quick_preview { Route::QuickPreview(id) } else { launch::full_route(kind, id) };
            screens::quick_preview::hand(id, h.path.clone());
            app.data.preview_external = true;
            app.shell = Shell::new(first);
            app.nav = Nav::new(first);
        } else if let Some(h) = l.open {
            let id = app.data.add_external(&h.name, size(&h.path));
            let kind = app.data.doc(id).map_or(mock::DocKind::Pdf, |d| d.kind);
            app.data.touch_recent(id);
            app.nav.push(launch::full_route(kind, id));
            app.pending_open = Some(h);
        } else if let Some(go) = l.go {
            // A document needs the library, which comes in the first frame.
            if matches!(go, launch::Go::Doc(_)) {
                app.pending_go = Some(go);
            } else {
                app.go(go, true);
            }
        } else if l.data_dir.as_deref().is_some_and(screens::tool_screens::scan_waiting) {
            // Android closed the app in the middle of a scan: it carries on.
            app.nav.push(Route::ToolScreen(shell::ToolKind::Scan));
        }
        app
    }

    /// Opens a file that came in (another app's, or from the file picker): in
    /// the real library when there is one, else as a stand-in document.
    /// Returns its id.
    pub fn take_in(&mut self, path: &std::path::Path, name: &str) -> Option<mock::DocId> {
        if self.library.active() {
            match self.data.backend.add_path(path) {
                Ok(id) => {
                    self.library.pull(&mut self.data);
                    Some(id)
                }
                Err(e) => {
                    log::warn!("artefact: cannot take in {}: {e}", path.display());
                    None
                }
            }
        } else {
            let kb = std::fs::metadata(path).map_or(1, |m| (m.len() / 1024) as u32);
            Some(self.data.add_external(name, kb))
        }
    }

    /// Files that came in while the app runs: the first opens, the others are
    /// in the library.
    fn take_in_all(&mut self, ctx: &mut Context) {
        let came = host::take_opened();
        if came.is_empty() {
            return;
        }
        // A picture on its own goes to the photo editor.
        if let [(path, name)] = came.as_slice()
            && let Some(id) = screens::photo_editor::open_file(&mut self.data, path, name)
        {
            self.nav.push(Route::PhotoEditor(id));
            return;
        }
        let ids: Vec<mock::DocId> = came.iter().filter_map(|(p, n)| self.take_in(p, n)).collect();
        match ids.first() {
            Some(&id) => {
                launch::open_doc(&mut self.nav, &mut self.data, id);
                if ids.len() > 1 {
                    ctx.toast(Some(Icon::Check), format!("Added {} files", ids.len()));
                }
            }
            None => ctx.toast(Some(Icon::Warning), "Artefact can\u{2019}t open this file."),
        }
    }

    /// A file the tab overview asked the device for: one more tab.
    fn take_in_tab(&mut self, ctx: &mut Context) {
        let (files, private) = match host::take_files("tab") {
            Some(f) => (f, false),
            None => match host::take_files("tab-private") {
                Some(f) => (f, true),
                None => return,
            },
        };
        let Some(mut path) = files.into_iter().next() else { return };
        let name = path.file_name().map_or_else(|| "Document".into(), |n| n.to_string_lossy().into_owned());
        // A desktop's picker hands over the file itself: Incognito takes a copy
        // of its own, which it may delete.
        if private && !backend::library::is_private(&path) {
            let dir = std::env::temp_dir().join(backend::library::PRIVATE_DIR);
            let copy = dir.join(&name);
            if std::fs::create_dir_all(&dir).and_then(|()| std::fs::copy(&path, &copy)).is_err() {
                ctx.toast(Some(Icon::Warning), "Artefact can\u{2019}t open this file.");
                return;
            }
            path = copy;
        }
        let target = match screens::photo_editor::open_file(&mut self.data, &path, &name) {
            Some(id) => {
                if private {
                    self.data.private_photos.push(id);
                    let _ = std::fs::remove_file(&path);
                }
                Some(crate::tabs::Target::Photo(id))
            }
            None => self.take_in(&path, &name).map(crate::tabs::Target::Doc),
        };
        match target {
            Some(t) => self.tabs_ui.add_picked(ctx, &mut self.nav, &mut self.data, t),
            None => ctx.toast(Some(Icon::Warning), "Artefact can\u{2019}t open this file."),
        }
    }

    /// With the last Incognito tab gone (or at the next start, if the app was
    /// stopped), what was picked into it is deleted.
    fn drop_private(&mut self) {
        if (self.data.private.is_empty() && self.data.private_photos.is_empty())
            || self.data.tabs.len(crate::tabs::Group::Incognito) > 0
        {
            return;
        }
        for d in std::mem::take(&mut self.data.private) {
            let _ = self.data.backend.remove(d.id);
        }
        let photos = std::mem::take(&mut self.data.private_photos);
        screens::note::forget_photos(&mut self.data, &photos);
    }

    /// A tap on a home-screen widget: the note, the list, or Files on its tab.
    pub fn widget_tap(&mut self, tap: widgets::Tap, quietly: bool) {
        // A list the Quick to-do panel made (or items it added) a moment ago, before Open in Artefact:
        // its changes come in first, so the list is there to open.
        if let (widgets::Tap::List(_), Some(dir)) = (tap, self.data.data_dir.clone()) {
            widgets::take_ticks(&dir, &mut self.data);
        }
        let route = match tap {
            widgets::Tap::Note(id) if self.data.notes.iter().any(|n| n.id == id) => Route::Note(id),
            widgets::Tap::List(id) if self.data.todos.iter().any(|l| l.id == id) => Route::Todo(id),
            widgets::Tap::Note(_) | widgets::Tap::List(_) => return,
            widgets::Tap::Recent | widgets::Tap::Starred => {
                let tab = if tap == widgets::Tap::Starred {
                    screens::files::Tab::Starred
                } else {
                    screens::files::Tab::Recent
                };
                self.screens.files.open_tab(tab);
                Route::Files
            }
        };
        if quietly {
            self.nav.start_at(route);
        } else {
            self.nav.jump_to(route);
        }
    }

    /// The app on the home screen with `route` pushed above it, so Back works.
    pub fn over_home(route: Route) -> Self {
        let mut app = Self::new();
        app.nav.push(route);
        app
    }
}

impl ArtefactApp {
    /// Saves every open document with changes into its file, waiting (at most
    /// a few seconds) until the writes are done: the strokes being drawn go in
    /// first. The saves written back to another app's file follow through
    /// `take_saved` (and the activity's own sweep when it stops).
    fn save_open_documents(&mut self) {
        use std::time::{Duration, Instant};
        let start = Instant::now();
        self.screens.viewer.commit_drawing(self.data.backend.as_mut());
        // Edits still queued land first, so the documents know they changed.
        while self.data.backend.commands_pending() && start.elapsed() < Duration::from_millis(1200) {
            self.data.backend.poll();
            std::thread::sleep(Duration::from_millis(8));
        }
        self.data.backend.poll();
        let dirty = self.data.backend.open_dirty();
        if dirty.is_empty() {
            return;
        }
        let mut left: Vec<backend::Ticket> = dirty.iter().map(|d| self.data.backend.save(*d)).collect();
        while !left.is_empty() && start.elapsed() < Duration::from_millis(3500) {
            self.data.backend.poll();
            left.retain(|t| match self.data.backend.take_done(*t) {
                None => true,
                Some(Err(e)) => {
                    log::warn!("artefact: saving on the way out failed: {e}");
                    false
                }
                Some(Ok(_)) => false,
            });
            if !left.is_empty() {
                std::thread::sleep(Duration::from_millis(8));
            }
        }
        log::info!("artefact: saved {} open document(s) in {} ms", dirty.len(), start.elapsed().as_millis());
    }

    /// Keeps the launcher icon's menu on the documents last opened.
    fn publish_recents(&mut self, ctx: &mut Context) {
        if !host::ANDROID || !self.library.active() {
            return;
        }
        let now: Vec<host::RecentShortcut> = self
            .data
            .recent_docs()
            .iter()
            .take(2)
            .map(|d| host::RecentShortcut {
                id: d.id.0,
                name: d.name.clone(),
                kind: match d.kind {
                    mock::DocKind::Pdf => "pdf",
                    mock::DocKind::Word => "word",
                    mock::DocKind::Sheets => "sheets",
                    mock::DocKind::Slides => "slides",
                    mock::DocKind::Text => "text",
                },
            })
            .collect();
        if now != self.published {
            host::publish_recents(ctx, &now);
            self.published = now;
        }
    }
}

impl App for ArtefactApp {
    fn close_requested(&mut self, ctx: &mut Context) -> bool {
        // Nothing drawn or typed is lost with the window.
        self.save_open_documents();
        // Incognito tabs leave with the app.
        self.data.tabs.forget_incognito();
        self.drop_private();
        self.paused(ctx);
        true
    }

    /// A file dropped on the window: opened like one another app handed over.
    fn file_dropped(&mut self, ctx: &mut Context, path: &std::path::Path) {
        if path.is_file() {
            host::push_files("open", &format!("{}\t\n", path.display()));
        } else if path.is_dir() {
            host::add_dropped_folder(path);
            ctx.toast(Some(Icon::Folder), "Folder added to On device");
        }
        ctx.request_repaint();
    }

    fn paused(&mut self, _ctx: &mut Context) {
        // Android may end a backgrounded app without a word: the open documents'
        // changes are saved now, as the Kotlin app does (`AppViewModel.onPause`).
        // (A desktop loses focus often; it saves when the window closes.)
        if host::ANDROID {
            self.save_open_documents();
        }
        self.returning = 2;
        if let Some(store) = &mut self.store {
            store.flush(&self.data);
        }
    }

    fn setup(&mut self, ctx: &mut Context) {
        // The Kotlin app's fonts; Outfit becomes the interface's face.
        log::info!("artefact: setup at {} ms", startup_ms());
        kit::fonts::register(ctx);
        log::info!("artefact: fonts in at {} ms", startup_ms());
        // Glass always at its full look. The library's automatic step took the
        // shadows off menus a few frames into a slow opening and drew the whole
        // window again at each step, down and back up.
        ctx.quality = rust_glass::Quality::Full;
        // A gentler swing than the library's own default; Settings has the others.
        ctx.theme.motion.get_or_insert(rust_glass::motion::MotionStyle::NORMAL);
    }

    fn update(&mut self, ctx: &mut Context, _info: &FrameInfo) {
        // The theme as the user chose it, before anything reads or saves it.
        self.clean.take_off(&mut ctx.theme);
        self.frames = self.frames.saturating_add(1);
        if self.frames <= 2 {
            log::info!("artefact: frame {} at {} ms", self.frames, startup_ms());
        }
        if let Some(starting) = self.starting.take() {
            self.use_backend(starting.finish());
            log::info!("artefact: library in at {} ms", startup_ms());
        }
        // Once, with the library up: what the Kotlin app kept about documents.
        if !self.kotlin_checked && self.library.active() && self.store.is_some() {
            self.kotlin_checked = true;
            if let Some(dir) = self.data.data_dir.clone()
                && let Some(r) = kotlin_import::run(&mut self.data, &dir, self.fresh_store)
            {
                log::info!(
                    "artefact: Kotlin import: {} recent, {} starred, {} made, {} bookmarks, settings {}",
                    r.recents, r.starred, r.created, r.bookmarks, r.settings
                );
                host::kotlin_import(ctx, &r.ties, &r.fetch);
            }
        }
        kotlin_import::take_fetched(&mut self.data);
        if !self.host_watching {
            host::watch(ctx);
            self.host_watching = true;
        }
        if let Some(go) = self.pending_go.take() {
            self.go(go, true);
        }
        // The file handed over at the start, into the real library (it replaces the stand-in).
        if let Some(h) = self.pending_open.take()
            && self.library.active()
            && let Some(id) = self.take_in(&h.path, &h.name)
        {
            self.data.touch_recent(id);
            let kind = self.data.doc(id).map_or(mock::DocKind::Pdf, |d| d.kind);
            self.nav.replace(launch::full_route(kind, id));
        }
        if std::mem::take(&mut self.data.pull_library) {
            self.library.pull(&mut self.data);
            ctx.request_repaint();
        }
        self.take_in_all(ctx);
        self.drop_private();
        self.take_in_tab(ctx);
        screens::home::ask_unlock(ctx, &mut self.data);
        host::poll_docs(ctx, &mut self.data);
        // Choices the viewer's find bar reads, and its "Recognize text" button.
        ctx.set(rust_glass::context::Id::new(screens::viewer::search::SHOW_COUNT), self.data.prefs.search_count);
        ctx.set(rust_glass::context::Id::new(screens::viewer::annotate::SUGGESTIONS), self.data.prefs.offer_suggestions);
        if ctx.toast_taken(screens::viewer::search::RECOGNIZE) {
            self.nav.push(Route::ToolScreen(shell::ToolKind::Ocr));
        }
        for text in host::take_go() {
            if let Some(tap) = widgets::Tap::parse(&text) {
                self.widget_tap(tap, self.frames <= 2);
            } else if let Some(go) = launch::Go::parse(&text) {
                self.go(go, false);
            }
        }
        // The first frame is drawn after this update: the platform may take its splash
        // away once it is on the display. The desk's cards rise in as that
        // handover starts, not before it.
        if self.frames == 1 {
            // The person's own start, not a capture or a test.
            let desk = matches!(self.nav.current(), Route::Home | Route::Onboarding);
            if self.store.is_some() && desk && !ctx.theme.reduce_motion {
                self.splash = Some(ctx.time);
            }
            ctx.request_repaint();
        } else if self.frames == 2 {
            let wait = if let Some(since) = &mut self.splash {
                *since = ctx.time + 0.06;
                splash_wait()
            } else {
                0.06
            };
            self.screens.home.intro_start_now(ctx.time + wait);
            host::first_frame(ctx);
            ctx.request_repaint();
        } else if self.frames >= 4 {
            self.publish_recents(ctx);
        }
        if self.frames > 2 && self.returning > 0 {
            self.returning -= 1;
            if self.returning == 0 {
                host::first_frame(ctx);
            }
            ctx.request_repaint();
        }
        // Finished document work comes in; workers wake the window when
        // they finish, and without a waker the frames keep coming instead.
        if !self.waking
            && let Some(w) = ctx.waker()
        {
            self.data.backend.set_waker(std::sync::Arc::new(move || w.wake()));
            self.waking = true;
        }
        self.data.backend.poll();
        // A document lent by another app goes back to it once saved.
        for path in self.data.backend.take_saved() {
            host::save_back(ctx, &path);
        }
        store::poll_photo(ctx, &mut self.data);
        if let Some(store) = &mut self.store
            && store.tick(&self.data, ctx.time)
        {
            ctx.request_repaint();
        }
        voice::bridge::remember_waker(ctx.waker());
        // The home-screen widgets show the lists, notes and documents as they are now.
        if host::ANDROID
            && let Some(dir) = self.data.data_dir.clone()
            && self.widgets.tick(&dir, &mut self.data, ctx.theme.dark, ctx.time)
        {
            host::refresh_widgets(ctx);
        }
        // Light, dark, or the system's (light until the platform says).
        ctx.theme.dark = match self.data.theme {
            ThemeChoice::Dark => true,
            ThemeChoice::Light => false,
            ThemeChoice::System => self.data.system_dark,
        };
        // What the user chose is kept, for the next start and for the quick
        // preview, which is another activity of the app: the theme, the
        // switch, and the glass.
        if let Some(look) = self.data.pending_look.take() {
            look.put_on(&mut ctx.theme);
        }
        let now = launch::Prefs {
            theme: self.data.theme,
            quick_preview: self.data.quick_preview,
            look: launch::Look::of(&ctx.theme, self.data.glass_legacy),
        };
        if now != self.saved {
            self.saved = now;
            if let Some(dir) = &self.data.data_dir {
                now.save(dir);
            }
        }
        // Clean appearance: every glass is solid paper for this frame.
        kit::clean::set(ctx, self.data.prefs.clean);
        if self.data.prefs.clean {
            self.clean.put_on(&mut ctx.theme);
        }
        // The sky fades to the next screen's as the page moves, and each
        // moving page's glass reads its own sky, so the pages are only
        // composited while they slide (see `Shell::update`).
        let moving = self.shell.progress(ctx, &self.nav);
        let gallery = self
            .data
            .data_dir
            .as_ref()
            .zip(self.data.prefs.wallpaper_picture.as_ref())
            .map(|(dir, name)| dir.join(name));
        self.wallpaper.choose(self.data.prefs.wallpaper, self.data.prefs.clean, gallery);
        kit::fonts::apply(ctx, self.data.prefs.font);
        i18n::choose(self.data.prefs.language, &self.system_tag);
        host::follow_language(ctx, self.data.prefs.language);
        self.wallpaper.draw(ctx, wallpaper::Mood::of(self.nav.current()), moving);
        let Self { shell, nav, screens, data, wallpaper, library, waking, last_touch, tabs_ui, frames, splash, .. } = self;
        #[cfg(target_os = "android")]
        host::drain_keys(ctx);
        // The tab overview first: it decides where the document on screen is
        // drawn (framed into its card) before the shell draws it.
        tabs_ui.show(ctx, nav, data, moving.is_some());
        shell.update(
            ctx,
            nav,
            |ctx, route| wallpaper.backdrop(ctx, wallpaper::Mood::of(route)),
            |ctx, route, area, nav| match tabs_ui.role(route) {
                screens::tabs::Role::Plain => screens.show(route, ctx, area, nav, data),
                screens::tabs::Role::Framed(f) => {
                    screens::tabs::framed(ctx, f, |ctx| screens.show(route, ctx, area, nav, data))
                }
                screens::tabs::Role::Hidden => {}
            },
        );
        // Every document or picture on screen is a tab, where it was left.
        if !tabs_ui.active()
            && let Some(t) = tabs::Target::of(nav.current())
        {
            data.tabs.track(t);
        }
        if library.active() && frames.is_multiple_of(120) {
            let gone: std::collections::HashSet<tabs::Target> = [tabs::Group::Normal, tabs::Group::Incognito]
                .iter()
                .flat_map(|g| data.tabs.tabs(*g).iter().map(|t| t.target))
                .filter(|t| !tabs::exists(data, *t))
                .collect();
            if !gone.is_empty() {
                data.tabs.prune(|t| !gone.contains(&t));
            }
        }
        // The rename and delete dialogs of the file menu, from any page, and
        // the welcome's wave, finishing over the desk.
        screens::files::overlays(ctx, data);
        screens::folders::overlays(ctx, nav, data);
        screens::onboarding::overlay(&mut screens.onboarding, ctx);
        kit::flourish::overlay(ctx);
        if let Some(since) = *splash {
            if nav.current() == Route::Onboarding && ctx.time < since + kit::splash::LEAVES {
                screens.onboarding.hold();
            }
            if kit::splash::show(ctx, since) {
                ctx.request_repaint();
            } else {
                *splash = None;
            }
        }
        screens::qr::overlays(&mut screens.qr, ctx, data);
        screens::settings::app_lock_cover(ctx, data);
        // Keep the screen on while a document is open: up to 30 minutes without a touch.
        if ctx.input.fingers_down() > 0 || *last_touch == 0.0 {
            *last_touch = ctx.time;
        }
        let document = matches!(
            nav.current(),
            Route::Viewer(_) | Route::Sheet(_) | Route::Office(_) | Route::Pages(_)
        );
        if data.prefs.keep_screen_on && document {
            let idle = ctx.time - *last_touch;
            if idle < KEEP_AWAKE {
                host::keep_screen_on(true);
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(KEEP_AWAKE - idle + 0.5));
            }
        }
        #[cfg(target_os = "android")]
        host::route_keys(
            data.prefs.shortcuts && matches!(nav.current(), Route::Viewer(_)) && !screens::settings::locked(ctx),
            screens.viewer.find_open(),
        );
        // The viewer's keyboard shortcuts, with a keyboard connected and no field typing.
        if data.prefs.shortcuts && matches!(nav.current(), Route::Viewer(_)) && ctx.ime_area.is_none() {
            viewer_keys(ctx, data);
        }
        // Full screen and the screen kept on, as the screens asked this frame.
        host::apply_window(ctx);
        // Stars, renames, removals and recents go to the backend's library.
        library.push(data);
        // What speech, the microphone and the player asked of the platform.
        for url in voice::bridge::drain() {
            ctx.host_commands.push(rust_glass::context::HostCommand::OpenUrl(url));
        }
        if !*waking && data.backend.busy() {
            ctx.request_repaint();
        }
        if self.frames <= 2 {
            log::info!("artefact: frame {} updated at {} ms", self.frames, startup_ms());
        }
    }
}

/// The desk's cards rise as the splash clears.
fn splash_wait() -> f64 {
    0.06 + kit::splash::LEAVES
}

/// How long a document keeps the screen on without a touch (Kotlin `MainActivity`).
const KEEP_AWAKE: f64 = 30.0 * 60.0;

/// Queues the viewer's shortcut keys: N or Page Down for the next page, P or
/// Page Up for the previous one, the arrows to scroll, Ctrl+P to print, Ctrl
/// and + or - to zoom (Kotlin `AppViewModel.viewerKey`).
fn viewer_keys(ctx: &mut Context, data: &mut Data) {
    use rust_glass::input::Key;
    let ctrl = ctx.input.modifiers.ctrl || ctx.input.modifiers.command;
    let mut push = |k: mock::ViewerKey| {
        if data.viewer_keys.len() < 16 {
            data.viewer_keys.push(k);
        }
    };
    if ctrl {
        if ctx.input.take_key(Key::Char('p')) {
            push(mock::ViewerKey::Print);
        }
        if ctx.input.take_key(Key::Char('=')) || ctx.input.take_key(Key::Char('+')) {
            push(mock::ViewerKey::ZoomIn);
        }
        if ctx.input.take_key(Key::Char('-')) {
            push(mock::ViewerKey::ZoomOut);
        }
        return;
    }
    for (key, out) in [
        (Key::Char('n'), mock::ViewerKey::NextPage),
        (Key::PageDown, mock::ViewerKey::NextPage),
        (Key::Char('p'), mock::ViewerKey::PreviousPage),
        (Key::PageUp, mock::ViewerKey::PreviousPage),
        (Key::Down, mock::ViewerKey::ScrollDown),
        (Key::Up, mock::ViewerKey::ScrollUp),
        (Key::Right, mock::ViewerKey::ScrollRight),
        (Key::Left, mock::ViewerKey::ScrollLeft),
    ] {
        if ctx.input.take_key(key) {
            push(out);
        }
    }
}

/// Options of the Artefact window: a phone.
pub fn options() -> Options {
    Options { title: "Artefact".into(), size: (390.0, 800.0), min_size: (320.0, 480.0), ..Default::default() }
}

/// Runs the app with command line `args`: a window, or a capture.
pub fn main_with_args(args: Vec<String>) {
    let value = |flag: &str| {
        let i = args.iter().position(|a| a == flag)?;
        Some(args.get(i + 1).cloned().unwrap_or_default())
    };
    if let Some(dir) = value("--perf-shots") {
        if let Err(e) = perf::shots(&dir) {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    if args.iter().any(|a| a == "--perf-breakdown") {
        if let Err(e) = perf::breakdown() {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    if args.iter().any(|a| a == "--perf" || a == "--perf-gpu") {
        let rounds = value("--perf").and_then(|r| r.parse().ok()).unwrap_or(5);
        let only = value("--only");
        if let Err(e) = perf::run(rounds, args.iter().any(|a| a == "--perf-gpu"), only.as_deref()) {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    if let Some(name) = value("--scenario") {
        let dir = value("--out").unwrap_or_else(|| "captures".into());
        let size = value("--size").and_then(|s| capture::parse_size(&s)).unwrap_or(capture::PHONE);
        let dark = args.iter().any(|a| a == "--dark");
        // Its many arms share one stack frame: more than the main thread has.
        let run = std::thread::Builder::new()
            .stack_size(64 << 20)
            .spawn(move || capture::scenario(&name, &dir, dark, size));
        let done = run.map_err(|e| e.to_string()).and_then(|t| t.join().unwrap_or_else(|_| Err("panicked".into())));
        if let Err(e) = done {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    if let Some(dir) = value("--capture") {
        let dir = if dir.is_empty() || dir.starts_with("--") { "captures".to_string() } else { dir };
        let opts = capture::Options {
            route: value("--route"),
            dark: args.iter().any(|a| a == "--dark"),
            size: value("--size").and_then(|s| capture::parse_size(&s)),
        };
        if let Err(e) = capture::run(&dir, &opts) {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    // The engine on the user's documents, unless `--mock` (or the build has
    // no `engine` feature, or ARTEFACT_BACKEND=mock).
    #[cfg(not(target_os = "android"))]
    mock::use_real_clock();
    #[cfg(not(target_os = "android"))]
    let mut app = ArtefactApp::new();
    #[cfg(not(target_os = "android"))]
    if !args.iter().any(|a| a == "--mock") {
        app.keep_in(&store::Store::desktop_dir());
    }
    #[cfg(not(target_os = "android"))]
    app.use_backend(backend::start(&backend::AppDirs::desktop(), args.iter().any(|a| a == "--mock")));
    #[cfg(not(target_os = "android"))]
    if let Err(e) = run(options(), app) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
