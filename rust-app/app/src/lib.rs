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
pub mod host;
pub mod kit;
pub mod launch;
pub mod mock;
pub mod mock_office;
pub mod perf;
pub mod screens;
pub mod shell;
pub mod voice;
#[cfg(test)]
mod soft;
pub mod wallpaper;

use rust_glass::prelude::*;

use mock::{Data, ThemeChoice};
use shell::{Nav, Route, Shell};

/// The whole app: the shell, the back stack, every screen's state and the
/// mock data.
pub struct ArtefactApp {
    pub shell: Shell,
    pub nav: Nav,
    pub screens: screens::Screens,
    pub data: Data,
    pub wallpaper: wallpaper::Wallpaper,
    /// Keeps `data`'s documents and the backend's library in step.
    pub library: backend::LibrarySync,
    /// The backend was given the window's waker.
    waking: bool,
    /// The choices as last saved, to save when they change.
    saved: launch::Prefs,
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
            library: backend::LibrarySync::default(),
            waking: false,
            saved: launch::Prefs::default(),
        }
    }

    /// Runs the app on `backend` (the engine, from `backend::start`): its
    /// documents and recents replace the mock's.
    pub fn use_backend(&mut self, backend: backend::Handle) {
        self.data.backend = backend;
        self.waking = false;
        self.library.pull(&mut self.data);
    }

    /// The app as it was started: with what it remembers, and the file another
    /// app handed over, if any. A file to preview opens the floating card (as
    /// the first screen, so Back or Close leaves the app); a file to open
    /// shows in full above the desk.
    pub fn launched(l: launch::Launch) -> Self {
        let mut app = Self::new();
        app.data.system_dark = l.system_dark;
        if let Some(dir) = &l.data_dir {
            let prefs = launch::Prefs::load(dir);
            app.data.apply(prefs);
            app.saved = prefs;
        }
        app.data.data_dir = l.data_dir.clone();
        let size = |p: &std::path::Path| std::fs::metadata(p).map_or(1, |m| (m.len() / 1024) as u32);
        if let Some(h) = l.preview {
            let id = app.data.add_external(&h.name, size(&h.path));
            let kind = app.data.doc(id).map_or(mock::DocKind::Pdf, |d| d.kind);
            let first = if app.data.quick_preview { Route::QuickPreview(id) } else { launch::full_route(kind, id) };
            app.data.preview_external = true;
            app.shell = Shell::new(first);
            app.nav = Nav::new(first);
        } else if let Some(h) = l.open {
            let id = app.data.add_external(&h.name, size(&h.path));
            let kind = app.data.doc(id).map_or(mock::DocKind::Pdf, |d| d.kind);
            app.data.touch_recent(id);
            app.nav.push(launch::full_route(kind, id));
        }
        app
    }

    /// The app on the home screen with `route` pushed above it, so Back works.
    pub fn over_home(route: Route) -> Self {
        let mut app = Self::new();
        app.nav.push(route);
        app
    }
}

impl App for ArtefactApp {
    fn setup(&mut self, ctx: &mut Context) {
        // The Kotlin app's fonts; Outfit becomes the interface's face.
        kit::fonts::register(ctx);
    }

    fn update(&mut self, ctx: &mut Context, _info: &FrameInfo) {
        // Finished document work comes in; workers wake the window when
        // they finish, and without a waker the frames keep coming instead.
        if !self.waking && let Some(w) = ctx.waker() {
            self.data.backend.set_waker(std::sync::Arc::new(move || w.wake()));
            self.waking = true;
        }
        self.data.backend.poll();
        voice::bridge::remember_waker(ctx.waker());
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
            look: launch::Look::of(&ctx.theme, self.data.glass_legacy, self.data.glass_advanced, self.data.glass_custom),
        };
        if now != self.saved {
            self.saved = now;
            if let Some(dir) = &self.data.data_dir {
                now.save(dir);
            }
        }
        // The sky fades to the next screen's as the page moves, and each
        // moving page's glass reads its own sky, so the pages are only
        // composited while they slide (see `Shell::update`).
        let moving = self.shell.progress(ctx, &self.nav);
        self.wallpaper.draw(ctx, wallpaper::Mood::of(self.nav.current()), moving);
        let Self { shell, nav, screens, data, wallpaper, library, waking, .. } = self;
        shell.update(
            ctx,
            nav,
            |ctx, route| wallpaper.backdrop(ctx, wallpaper::Mood::of(route)),
            |ctx, route, area, nav| screens.show(route, ctx, area, nav, data),
        );
        // The rename and delete dialogs of the file menu, from any page, and
        // the welcome's wave, finishing over the desk.
        screens::files::overlays(ctx, nav, data);
        screens::onboarding::overlay(&mut screens.onboarding, ctx);
        screens::qr::overlays(&mut screens.qr, ctx, data);
        // Stars, renames, removals and recents go to the backend's library.
        library.push(data);
        // What speech, the microphone and the player asked of the platform.
        for url in voice::bridge::drain() {
            ctx.host_commands.push(rust_glass::context::HostCommand::OpenUrl(url));
        }
        if !*waking && data.backend.busy() {
            ctx.request_repaint();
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
        if let Err(e) = capture::scenario(&name, &dir, args.iter().any(|a| a == "--dark"), size) {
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
    let mut app = ArtefactApp::new();
    #[cfg(not(target_os = "android"))]
    app.use_backend(backend::start(&backend::AppDirs::desktop(), args.iter().any(|a| a == "--mock")));
    #[cfg(not(target_os = "android"))]
    if let Err(e) = run(options(), app) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
