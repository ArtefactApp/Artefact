//! How the app was started, and what it remembers between starts: the theme
//! and the Quick Preview switch, in a small file in the app's own folder, so
//! the floating card (a separate activity of the same app) wears the theme
//! the user chose, and so a file another app opens can be told to skip the
//! card. The Android activities hand over what they need as environment
//! variables, which [`Launch::from_env`] reads.

use std::path::{Path, PathBuf};

use crate::mock::{Data, DocKind, ThemeChoice};
use crate::shell::Route;

/// The name of the file the choices are kept in.
const FILE: &str = "prefs.txt";
/// A file that exists while Quick Preview is switched off: the activity that
/// receives a file checks it before it starts anything (it cannot run Rust yet).
const OFF_MARKER: &str = "quick_preview_off";

/// What is kept between starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Prefs {
    pub theme: ThemeChoice,
    pub quick_preview: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self { theme: ThemeChoice::System, quick_preview: true }
    }
}

impl Prefs {
    /// Reads the file in `dir`; what is missing or unreadable is the default.
    pub fn load(dir: &Path) -> Self {
        let mut p = Prefs::default();
        let Ok(text) = std::fs::read_to_string(dir.join(FILE)) else { return p };
        for line in text.lines() {
            match line.split_once('=') {
                Some(("theme", "light")) => p.theme = ThemeChoice::Light,
                Some(("theme", "dark")) => p.theme = ThemeChoice::Dark,
                Some(("theme", "system")) => p.theme = ThemeChoice::System,
                Some(("quick_preview", v)) => p.quick_preview = v.trim() != "off",
                _ => {}
            }
        }
        p
    }

    /// Writes the file and the marker.
    pub fn save(&self, dir: &Path) {
        let theme = match self.theme {
            ThemeChoice::System => "system",
            ThemeChoice::Light => "light",
            ThemeChoice::Dark => "dark",
        };
        let q = if self.quick_preview { "on" } else { "off" };
        let _ = std::fs::create_dir_all(dir);
        let _ = std::fs::write(dir.join(FILE), format!("theme={theme}\nquick_preview={q}\n"));
        let marker = dir.join(OFF_MARKER);
        if self.quick_preview {
            let _ = std::fs::remove_file(marker);
        } else {
            let _ = std::fs::write(marker, "");
        }
    }
}

/// A file another app handed over: where its copy is, and its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Handed {
    pub path: PathBuf,
    pub name: String,
}

/// How this start of the app came about.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Launch {
    /// The app's own folder, where the choices are kept.
    pub data_dir: Option<PathBuf>,
    /// The system is in dark mode.
    pub system_dark: bool,
    /// Started by the quick preview activity: show the card for this file.
    pub preview: Option<Handed>,
    /// Started to open this file in full.
    pub open: Option<Handed>,
}

impl Launch {
    /// From the environment variables the activities set; `get` reads one.
    pub fn from_env(data_dir: Option<PathBuf>, get: impl Fn(&str) -> Option<String>) -> Self {
        let handed = |path: &str, name: &str| {
            let path = get(path).filter(|p| !p.is_empty())?;
            let name = get(name).filter(|n| !n.is_empty()).unwrap_or_else(|| {
                Path::new(&path).file_name().map_or("File".into(), |n| n.to_string_lossy().into_owned())
            });
            Some(Handed { path: PathBuf::from(path), name })
        };
        Self {
            data_dir,
            system_dark: get("ARTEFACT_SYSTEM_DARK").is_some_and(|v| v == "1"),
            preview: handed("ARTEFACT_PREVIEW", "ARTEFACT_PREVIEW_NAME"),
            open: handed("RUST_GLASS_ARTEFACT_OPEN", "RUST_GLASS_ARTEFACT_OPEN_NAME"),
        }
    }
}

/// The screen that shows `kind` in full.
pub fn full_route(kind: DocKind, id: crate::mock::DocId) -> Route {
    match kind {
        DocKind::Sheets => Route::Sheet(id),
        DocKind::Word | DocKind::Slides | DocKind::Text => Route::Office(id),
        DocKind::Pdf => Route::Viewer(id),
    }
}

impl Data {
    /// Applies what was remembered.
    pub fn apply(&mut self, p: Prefs) {
        self.theme = p.theme;
        self.quick_preview = p.quick_preview;
    }

    pub fn prefs(&self) -> Prefs {
        Prefs { theme: self.theme, quick_preview: self.quick_preview }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vec2_(x: f32, y: f32) -> rust_glass::Vec2 {
        rust_glass::vec2(x, y)
    }

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("artefact-prefs-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn the_choices_survive_a_restart_and_the_marker_follows_the_switch() {
        let d = dir("roundtrip");
        assert_eq!(Prefs::load(&d), Prefs::default(), "nothing saved yet");
        let p = Prefs { theme: ThemeChoice::Dark, quick_preview: false };
        p.save(&d);
        assert_eq!(Prefs::load(&d), p);
        assert!(d.join(OFF_MARKER).exists());
        Prefs { quick_preview: true, ..p }.save(&d);
        assert!(!d.join(OFF_MARKER).exists());
        assert_eq!(Prefs::load(&d).theme, ThemeChoice::Dark);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_launch_reads_the_handed_file_and_the_system_theme() {
        let vars: std::collections::HashMap<&str, &str> = [
            ("ARTEFACT_PREVIEW", "/cache/preview/Q3 report.pdf"),
            ("ARTEFACT_PREVIEW_NAME", "Q3 report.pdf"),
            ("ARTEFACT_SYSTEM_DARK", "1"),
        ]
        .into();
        let l = Launch::from_env(None, |k| vars.get(k).map(|v| v.to_string()));
        assert!(l.system_dark);
        assert_eq!(l.preview, Some(Handed { path: "/cache/preview/Q3 report.pdf".into(), name: "Q3 report.pdf".into() }));
        assert_eq!(l.open, None);
        // The name falls back to the file's own.
        let l = Launch::from_env(None, |k| (k == "RUST_GLASS_ARTEFACT_OPEN").then(|| "/c/Budget.xlsx".to_string()));
        assert_eq!(l.open.unwrap().name, "Budget.xlsx");
    }

    fn launch(preview: bool, name: &str, dir: Option<PathBuf>) -> Launch {
        let h = Some(Handed { path: PathBuf::from("/nope").join(name), name: name.into() });
        Launch { data_dir: dir, preview: h.clone().filter(|_| preview), open: h.filter(|_| !preview), ..Launch::default() }
    }

    #[test]
    fn a_file_to_preview_starts_the_card_and_the_card_closes_through_the_platform() {
        use crate::ArtefactApp;
        use crate::soft::Soft;
        let app = ArtefactApp::launched(launch(true, "Quarterly.pptx", None));
        let Route::QuickPreview(id) = app.nav.current() else { panic!("{:?}", app.nav.current()) };
        assert_eq!(app.data.doc(id).unwrap().kind, DocKind::Slides);
        assert!(app.data.preview_external);
        assert!(!app.nav.can_back());
        // Close asks the host to close, once, and draws nothing after it.
        let mut s = Soft::with_app(app);
        s.wait(60);
        s.key(rust_glass::input::Key::Escape);
        s.wait(60);
        let closes = s.ctx.host_commands.iter().filter(|c| matches!(c, rust_glass::context::HostCommand::Close)).count();
        assert!(closes <= 1);
    }

    #[test]
    fn the_card_hands_a_file_on_through_the_bridge() {
        use crate::ArtefactApp;
        use crate::soft::Soft;
        let app = ArtefactApp::launched(launch(true, "Budget.xlsx", None));
        let mut s = Soft::with_app(app);
        s.wait(60);
        // The Open pill at the foot of the card.
        s.click(vec2_(206.0, 892.0 - 18.0 - 10.0 - 18.0 - 25.0));
        let mut asked = Vec::new();
        for _ in 0..80 {
            s.step(&[]);
            asked.extend(s.take_host_urls());
        }
        assert_eq!(asked, vec!["https://artefact.preview/expand".to_string()]);
    }

    #[test]
    fn a_file_to_open_shows_in_full_above_the_desk() {
        use crate::ArtefactApp;
        let app = ArtefactApp::launched(launch(false, "Notes.docx", None));
        assert!(matches!(app.nav.current(), Route::Office(_)));
        assert!(app.nav.can_back());
        let app = ArtefactApp::launched(launch(false, "Scan.pdf", None));
        assert!(matches!(app.nav.current(), Route::Viewer(_)));
    }

    #[test]
    fn with_quick_preview_off_the_file_opens_in_full() {
        use crate::ArtefactApp;
        let d = dir("off");
        Prefs { theme: ThemeChoice::Dark, quick_preview: false }.save(&d);
        let app = ArtefactApp::launched(launch(true, "Deck.pptx", Some(d.clone())));
        assert!(matches!(app.nav.current(), Route::Office(_)));
        assert_eq!(app.data.theme, ThemeChoice::Dark, "the remembered theme");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The card and the whole app wear the theme the user chose; "System" follows the system's.
    #[test]
    fn the_theme_follows_the_choice_and_is_saved_when_it_changes() {
        use crate::ArtefactApp;
        use crate::soft::Soft;
        let d = dir("theme");
        let mut l = launch(true, "Q3.pdf", Some(d.clone()));
        l.system_dark = true;
        let app = ArtefactApp::launched(l);
        let mut s = Soft::with_app(app);
        s.wait(5);
        assert!(s.ctx.theme.dark, "System follows the system's dark mode");
        s.app.data.system_dark = false;
        s.wait(2);
        assert!(!s.ctx.theme.dark);
        s.app.data.theme = ThemeChoice::Dark;
        s.wait(2);
        assert!(s.ctx.theme.dark);
        assert_eq!(Prefs::load(&d).theme, ThemeChoice::Dark, "kept for the next start and the card");
        s.app.data.theme = ThemeChoice::Light;
        s.wait(2);
        assert!(!s.ctx.theme.dark);
        let _ = std::fs::remove_dir_all(&d);
    }
}
