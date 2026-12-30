//! How the app was started, and what it remembers between starts: the theme
//! and the Quick Preview switch, in a small file in the app's own folder, so
//! the floating card (a separate activity of the same app) wears the theme
//! the user chose, and so a file another app opens can be told to skip the
//! card. The Android activities hand over what they need as environment
//! variables, which [`Launch::from_env`] reads.

use std::path::{Path, PathBuf};

use rust_glass::prelude::*;

use crate::mock::{Data, DocKind, ThemeChoice};
use crate::shell::{Nav, Route};

/// The name of the file the choices are kept in.
const FILE: &str = "prefs.txt";
/// A file that exists while Quick Preview is switched off: the activity that
/// receives a file checks it before it starts anything (it cannot run Rust yet).
const OFF_MARKER: &str = "quick_preview_off";

/// The liquid glass and accessibility settings: what Settings ▸ Liquid glass
/// & motion changes in the theme, kept so the quick preview card, another
/// activity, is drawn in the glass the user chose.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub style: GlassStyle,
    pub legacy: bool,
    pub glass_tint: f32,
    pub adaptive: bool,
    pub reduce_transparency: bool,
    pub reduce_motion: bool,
    pub increase_contrast: bool,
    /// Advanced liquid glass is on: `custom` replaces the library's materials.
    pub advanced: bool,
    /// Experimental liquid glass: Apple's glass as measured, in place of the
    /// style and the materials, which are kept as they are.
    pub experimental: bool,
    /// Clear to tinted under experimental glass, 0.5 being Apple's default.
    pub experimental_tint: f32,
    /// Refraction and thickness under experimental glass, 1 being Apple's.
    pub experimental_refraction: f32,
    pub experimental_depth: f32,
    /// Legacy liquid glass and its surface (0 is transparent).
    pub legacy_liquid: bool,
    pub legacy_surface: f32,
    pub legacy_shadows: bool,
    pub experimental_shadows: bool,
    /// The materials tuned in the Material Lab, in [`GLASSES`] order. Kept
    /// while Advanced is off.
    pub custom: Glasses,
}

/// The glasses the Material Lab tunes apart: buttons and controls, cards,
/// open menus, sheets and dialogs, clear glass.
pub type Glasses = [Material; 5];

/// The names of the [`Glasses`], in order.
pub const GLASSES: [&str; 5] = ["Buttons", "Cards", "Menus", "Sheets", "Clear"];

/// The library's own [`Glasses`].
pub fn default_glasses() -> Glasses {
    let d = Theme::default();
    [d.regular, d.card, d.menu, d.thick, d.clear]
}

/// Puts the glasses on `theme`: the tuned ones while Advanced is on, the
/// library's otherwise.
pub fn put_glasses(theme: &mut Theme, advanced: bool, custom: &Glasses) {
    let [regular, card, menu, thick, clear] = if advanced { *custom } else { default_glasses() };
    theme.regular = regular;
    theme.card = card;
    theme.menu = menu;
    theme.thick = thick;
    theme.clear = clear;
}

impl Default for Look {
    fn default() -> Self {
        let d = Theme::default();
        Self {
            style: d.glass_style,
            legacy: false,
            glass_tint: d.glass_tint,
            adaptive: d.adaptive,
            reduce_transparency: d.reduce_transparency,
            reduce_motion: d.reduce_motion,
            increase_contrast: d.increase_contrast,
            advanced: false,
            experimental: d.experimental_glass,
            experimental_tint: d.experimental_tint,
            experimental_refraction: d.experimental_refraction,
            experimental_depth: d.experimental_depth,
            legacy_liquid: d.legacy_glass,
            legacy_surface: d.legacy_surface,
            legacy_shadows: d.legacy_shadows,
            experimental_shadows: d.experimental_shadows,
            custom: default_glasses(),
        }
    }
}

impl Look {
    /// The look of `theme`.
    pub fn of(theme: &Theme, legacy: bool, advanced: bool, custom: Glasses) -> Self {
        Self {
            style: theme.glass_style,
            legacy,
            glass_tint: theme.glass_tint,
            adaptive: theme.adaptive,
            reduce_transparency: theme.reduce_transparency,
            reduce_motion: theme.reduce_motion,
            increase_contrast: theme.increase_contrast,
            advanced,
            experimental: theme.experimental_glass,
            experimental_tint: theme.experimental_tint,
            experimental_refraction: theme.experimental_refraction,
            experimental_depth: theme.experimental_depth,
            legacy_liquid: theme.legacy_glass,
            legacy_surface: theme.legacy_surface,
            legacy_shadows: theme.legacy_shadows,
            experimental_shadows: theme.experimental_shadows,
            custom,
        }
    }

    /// Puts it on `theme`.
    pub fn put_on(&self, theme: &mut Theme) {
        theme.glass_style = self.style;
        theme.glass_tint = self.glass_tint;
        theme.adaptive = self.adaptive;
        theme.reduce_transparency = self.reduce_transparency;
        theme.reduce_motion = self.reduce_motion;
        theme.increase_contrast = self.increase_contrast;
        theme.experimental_glass = self.experimental;
        theme.experimental_tint = self.experimental_tint;
        theme.experimental_refraction = self.experimental_refraction;
        theme.experimental_depth = self.experimental_depth;
        theme.legacy_glass = self.legacy_liquid;
        theme.legacy_surface = self.legacy_surface;
        theme.legacy_shadows = self.legacy_shadows;
        theme.experimental_shadows = self.experimental_shadows;
        put_glasses(theme, self.advanced, &self.custom);
    }

    fn line(&self) -> String {
        let s = &self.style;
        format!(
            "glass={},{},{},{},{},{},{},{},{}\nglass_more={},{},{},{},{},{}\n",
            s.blur,
            s.refraction_height,
            s.refraction_amount,
            s.depth_effect as u8,
            s.chromatic_aberration as u8,
            s.saturation,
            s.brightness,
            s.tint,
            s.highlight,
            self.legacy as u8,
            self.glass_tint,
            self.adaptive as u8,
            self.reduce_transparency as u8,
            self.reduce_motion as u8,
            self.increase_contrast as u8,
        ) + &format!(
            "glass_advanced={}
glass_custom={}
glass_experimental={}
glass_experimental_tint={}
glass_experimental_bend={},{}
glass_legacy_liquid={},{}
glass_shadows={},{}
",
            self.advanced as u8,
            self.custom.iter().map(material_line).collect::<Vec<_>>().join(";"),
            self.experimental as u8,
            self.experimental_tint,
            self.experimental_refraction,
            self.experimental_depth,
            self.legacy_liquid as u8,
            self.legacy_surface,
            self.legacy_shadows as u8,
            self.experimental_shadows as u8,
        )
    }

    fn parse_style(v: &str) -> Option<GlassStyle> {
        let n: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        if n.len() != 9 || n.iter().any(|x| !x.is_finite()) {
            return None;
        }
        Some(GlassStyle {
            blur: n[0],
            refraction_height: n[1],
            refraction_amount: n[2],
            depth_effect: n[3] != 0.0,
            chromatic_aberration: n[4] != 0.0,
            saturation: n[5],
            brightness: n[6],
            tint: n[7],
            highlight: n[8],
        })
    }

    fn parse_more(&mut self, v: &str) {
        let n: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        if n.len() == 6 && n.iter().all(|x| x.is_finite()) {
            self.legacy = n[0] != 0.0;
            self.glass_tint = n[1].clamp(0.0, 1.0);
            self.adaptive = n[2] != 0.0;
            self.reduce_transparency = n[3] != 0.0;
            self.reduce_motion = n[4] != 0.0;
            self.increase_contrast = n[5] != 0.0;
        }
    }
}

/// What is kept between starts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prefs {
    pub theme: ThemeChoice,
    pub quick_preview: bool,
    pub look: Look,
}

impl Default for Prefs {
    fn default() -> Self {
        Self { theme: ThemeChoice::System, quick_preview: true, look: Look::default() }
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
                Some(("glass", v)) => {
                    if let Some(style) = Look::parse_style(v) {
                        p.look.style = style;
                    }
                }
                Some(("glass_more", v)) => p.look.parse_more(v),
                Some(("glass_advanced", v)) => p.look.advanced = v.trim() == "1",
                Some(("glass_experimental", v)) => p.look.experimental = v.trim() == "1",
                Some(("glass_shadows", v)) => {
                    let mut parts = v.trim().split(',');
                    p.look.legacy_shadows = parts.next() != Some("0");
                    p.look.experimental_shadows = parts.next() != Some("0");
                }
                Some(("glass_legacy_liquid", v)) => {
                    let mut parts = v.trim().split(',');
                    p.look.legacy_liquid = parts.next() == Some("1");
                    if let Some(s) = parts.next().and_then(|s| s.parse::<f32>().ok()).filter(|s| s.is_finite()) {
                        p.look.legacy_surface = s.clamp(0.0, 1.0);
                    }
                }
                Some(("glass_experimental_bend", v)) => {
                    let n: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                    if n.len() == 2 && n.iter().all(|x| x.is_finite()) {
                        p.look.experimental_refraction = n[0].clamp(0.0, 2.0);
                        p.look.experimental_depth = n[1].clamp(0.0, 2.0);
                    }
                }
                Some(("glass_experimental_tint", v)) => {
                    if let Ok(t) = v.trim().parse::<f32>()
                        && t.is_finite()
                    {
                        p.look.experimental_tint = t.clamp(0.0, 1.0);
                    }
                }
                Some(("glass_custom", v)) => {
                    let parts: Vec<&str> = v.split(';').collect();
                    if parts.len() == 5 {
                        for (slot, part) in p.look.custom.iter_mut().zip(parts) {
                            parse_material(part, slot);
                        }
                    } else if parts.len() == 3 {
                        // Saved before cards and menus were tuned apart: controls,
                        // menus and sheets, clear. Cards took the controls' glass.
                        let mut old = [Material::REGULAR; 3];
                        for (slot, part) in old.iter_mut().zip(parts) {
                            parse_material(part, slot);
                        }
                        p.look.custom = [old[0], old[0], old[1], old[1], old[2]];
                    }
                }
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
        let _ =
            std::fs::write(dir.join(FILE), format!("theme={theme}\nquick_preview={q}\n{}", self.look.line()));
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
    /// Started by a launcher shortcut: where it goes.
    pub go: Option<Go>,
}

/// Where a launcher shortcut (a quick action) goes: the name the shortcut's
/// intent carries in `RUST_GLASS_ARTEFACT_GO`, when the app starts and when it is
/// already running.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Go {
    /// A to-do list: the first one, or a new one.
    Todo,
    /// The Quick to-do panel over the desk.
    QuickTodo,
    /// The Files screen.
    Files,
    /// A recent document, by its library id.
    Doc(crate::mock::DocId),
}

impl Go {
    /// `todo`, `files` or `doc:<id>`.
    pub fn parse(text: &str) -> Option<Go> {
        match text.trim() {
            "todo" => Some(Go::Todo),
            "quicktodo" => Some(Go::QuickTodo),
            "files" => Some(Go::Files),
            t => t.strip_prefix("doc:")?.parse().ok().map(|id| Go::Doc(crate::mock::DocId(id))),
        }
    }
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
            go: get("RUST_GLASS_ARTEFACT_GO").as_deref().and_then(Go::parse),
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

/// Opens a document in the screen that shows it in full, and it moves to the
/// top of Recent. The one rule every entry point shares.
pub fn open_doc(nav: &mut Nav, data: &mut Data, id: crate::mock::DocId) {
    data.touch_recent(id);
    let route = data.doc(id).map_or(Route::Viewer(id), |d| full_route(d.kind, id));
    nav.push(route);
}

impl Data {
    /// Applies what was remembered. The glass goes on the theme in the next
    /// frame, which has the context.
    pub fn apply(&mut self, p: Prefs) {
        self.theme = p.theme;
        self.quick_preview = p.quick_preview;
        self.glass_legacy = p.look.legacy;
        self.glass_advanced = p.look.advanced;
        self.glass_custom = p.look.custom;
        self.pending_look = Some(p.look);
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
        let p = Prefs { theme: ThemeChoice::Dark, quick_preview: false, ..Prefs::default() };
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
        assert_eq!(
            l.preview,
            Some(Handed { path: "/cache/preview/Q3 report.pdf".into(), name: "Q3 report.pdf".into() })
        );
        assert_eq!(l.open, None);
        // The name falls back to the file's own.
        let l = Launch::from_env(None, |k| {
            (k == "RUST_GLASS_ARTEFACT_OPEN").then(|| "/c/Budget.xlsx".to_string())
        });
        assert_eq!(l.open.unwrap().name, "Budget.xlsx");
    }

    fn launch(preview: bool, name: &str, dir: Option<PathBuf>) -> Launch {
        let h = Some(Handed { path: PathBuf::from("/nope").join(name), name: name.into() });
        Launch {
            data_dir: dir,
            preview: h.clone().filter(|_| preview),
            open: h.filter(|_| !preview),
            ..Launch::default()
        }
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
        let closes = s
            .ctx
            .host_commands
            .iter()
            .filter(|c| matches!(c, rust_glass::context::HostCommand::Close))
            .count();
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
        Prefs { theme: ThemeChoice::Dark, quick_preview: false, ..Prefs::default() }.save(&d);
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

    /// The glass chosen in Settings is what the card is drawn in.
    #[test]
    fn the_glass_chosen_in_settings_is_kept_and_put_on_the_next_start() {
        use crate::ArtefactApp;
        use crate::soft::Soft;
        let d = dir("glass");
        let look = Look {
            style: GlassStyle::FROSTED,
            legacy: true,
            adaptive: true,
            reduce_motion: true,
            ..Look::default()
        };
        Prefs { look, ..Prefs::default() }.save(&d);
        assert_eq!(Prefs::load(&d).look, look, "written and read back as it was");
        // A start with a file to preview wears it.
        let app = ArtefactApp::launched(launch(true, "Q3.pdf", Some(d.clone())));
        assert!(app.data.glass_legacy);
        let mut s = Soft::with_app(app);
        s.wait(3);
        assert_eq!(s.ctx.theme.glass_style, GlassStyle::FROSTED);
        assert!(s.ctx.theme.adaptive && s.ctx.theme.reduce_motion);
        // A change made while it runs is kept for the next start.
        s.ctx.theme.glass_style = GlassStyle::CRYSTAL;
        s.wait(2);
        assert_eq!(Prefs::load(&d).look.style, GlassStyle::CRYSTAL);
        // A damaged file leaves the defaults.
        std::fs::write(d.join(FILE), "glass=1,2,x\nglass_more=\n").unwrap();
        assert_eq!(Prefs::load(&d).look, Look::default());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn experimental_glass_is_kept_and_leaves_the_style_alone() {
        use crate::soft::Soft;
        let d = dir("experimental");
        assert!(!Look::default().experimental, "off by default");
        assert_eq!(Look::default().experimental_tint, 0.5, "Apple's default");
        let look = Look { style: GlassStyle::CRYSTAL, experimental: true, experimental_tint: 0.2, experimental_refraction: 1.5, ..Look::default() };
        Prefs { look, ..Prefs::default() }.save(&d);
        assert_eq!(Prefs::load(&d).look, look);
        let mut s = Soft::open(crate::shell::Route::GlassAndMotion);
        look.put_on(&mut s.ctx.theme);
        s.wait(2);
        assert!(s.ctx.theme.experimental_glass);
        assert_eq!(s.ctx.theme.experimental_tint, 0.2);
        // The style under it is kept for when it is turned off.
        assert_eq!(s.ctx.theme.glass_style, GlassStyle::CRYSTAL);
        s.ctx.theme.experimental_glass = false;
        s.wait(2);
        assert_eq!(s.ctx.theme.glass_style, GlassStyle::CRYSTAL);
        let _ = std::fs::remove_dir_all(&d);
    }
}

/// The Material Lab's parameters of `m`, comma separated.
fn material_line(m: &Material) -> String {
    MATERIAL_FIELDS.iter().map(|f| f(&mut m.clone()).to_string()).collect::<Vec<_>>().join(",")
}

/// Reads what [`material_line`] wrote onto `m`; a malformed line changes nothing.
fn parse_material(v: &str, m: &mut Material) {
    let n: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    if n.len() == MATERIAL_FIELDS.len() && n.iter().all(|x| x.is_finite()) {
        for (f, x) in MATERIAL_FIELDS.iter().zip(n) {
            *f(m) = x;
        }
    }
}

/// The material parameters the Material Lab edits, in a fixed order.
type Field = fn(&mut Material) -> &mut f32;
const MATERIAL_FIELDS: [Field; 19] = [
    |m| &mut m.refraction,
    |m| &mut m.depth,
    |m| &mut m.outer_refraction,
    |m| &mut m.dispersion,
    |m| &mut m.magnify,
    |m| &mut m.blur,
    |m| &mut m.saturation,
    |m| &mut m.light_range.0,
    |m| &mut m.rim,
    |m| &mut m.rim_width,
    |m| &mut m.dark_edge,
    |m| &mut m.light_spill,
    |m| &mut m.inner_glow,
    |m| &mut m.inner_shadow,
    |m| &mut m.shadow,
    |m| &mut m.shadow_tint,
    |m| &mut m.shadow_radius,
    |m| &mut m.liquidity,
    |m| &mut m.style_response,
];

#[cfg(test)]
mod go_tests {
    use super::*;
    use crate::ArtefactApp;
    use crate::mock::DocId;

    #[test]
    fn a_shortcut_names_where_it_goes() {
        assert_eq!(Go::parse("todo"), Some(Go::Todo));
        assert_eq!(Go::parse("files"), Some(Go::Files));
        assert_eq!(Go::parse("doc:1004"), Some(Go::Doc(DocId(1004))));
        assert_eq!(Go::parse("doc:x"), None);
        assert_eq!(Go::parse("https://evil"), None);
        let l = Launch::from_env(None, |k| (k == "RUST_GLASS_ARTEFACT_GO").then(|| "files".to_string()));
        assert_eq!(l.go, Some(Go::Files));
    }

    #[test]
    fn at_the_start_a_shortcut_lands_on_its_screen_with_home_behind_it() {
        let app = ArtefactApp::launched(Launch { go: Some(Go::Files), ..Launch::default() });
        assert_eq!(app.nav.current(), Route::Files);
        assert!(app.nav.can_back());
        let app = ArtefactApp::launched(Launch { go: Some(Go::Todo), ..Launch::default() });
        assert!(matches!(app.nav.current(), Route::Todo(_)));
        // A document waits for the library, which the first frame brings in.
        let app = ArtefactApp::launched(Launch { go: Some(Go::Doc(DocId(1))), ..Launch::default() });
        assert_eq!(app.nav.current(), Route::Home);
    }

    #[test]
    fn a_running_app_goes_to_the_shortcut_from_wherever_it_is() {
        let mut app = ArtefactApp::over_home(Route::Settings);
        app.go(Go::Doc(DocId(3)), false);
        assert!(matches!(app.nav.current(), Route::Office(_)));
        assert_eq!(app.nav.stack().len(), 2, "Back goes to the desk");
        assert_eq!(app.data.recent_docs().first().map(|d| d.id), Some(DocId(3)));
        app.go(Go::Files, false);
        assert_eq!(app.nav.current(), Route::Files);
        assert_eq!(app.nav.stack().len(), 2);
        // A document that is gone leaves it where it is.
        app.go(Go::Doc(DocId(99_999)), false);
        assert_eq!(app.nav.current(), Route::Files);
    }
}

#[cfg(test)]
mod open_doc_tests {
    use super::*;
    use crate::mock::DocId;

    #[test]
    fn one_rule_for_every_entry_point() {
        let mut data = Data::default();
        let mut nav = Nav::new(Route::Home);
        open_doc(&mut nav, &mut data, DocId(3));
        assert_eq!(nav.current(), Route::Office(DocId(3)));
        assert_eq!(data.recent_docs().first().map(|d| d.id), Some(DocId(3)));
    }
}
