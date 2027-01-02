//! Renders the app without a window: a route to a PNG (`--capture`), and a
//! small rig to script taps, drags and waits for screens that need more than
//! a still picture.

use rust_glass::headless::Headless;
use rust_glass::input::{Event, Key};
use rust_glass::prelude::*;

use crate::ArtefactApp;
use crate::mock::{DocId, ListId, MapId, NoteId, PhotoId};
use crate::shell::{Route, ToolKind};

/// One frame at 60 Hz.
pub const DT: f64 = 1.0 / 60.0;

/// What `--capture` renders.
#[derive(Default)]
pub struct Options {
    /// One route by name (see [`route_named`]); every route when `None`.
    pub route: Option<String>,
    pub dark: bool,
    /// Pixels and pixels per point; a phone, 412x892 points at 2, by default.
    pub size: Option<(u32, u32, f32)>,
}

/// Reads `WxH@PPP`.
pub fn parse_size(s: &str) -> Option<(u32, u32, f32)> {
    let (wh, ppp) = s.split_once('@')?;
    let (w, h) = wh.split_once('x')?;
    Some((w.parse().ok()?, h.parse().ok()?, ppp.parse().ok()?))
}

/// The default capture size: a 412 by 892 point phone at 2 pixels per point.
pub const PHONE: (u32, u32, f32) = (824, 1784, 2.0);

/// The route a name stands for: `home`, `files`, `note`, `viewer`...
pub fn route_named(name: &str) -> Option<Route> {
    Some(match name.to_ascii_lowercase().as_str() {
        "home" => Route::Home,
        "today" => Route::Today,
        "thoughts" => Route::Thoughts,
        "folder" => Route::Folder(crate::mock::FolderId(1)),
        "qrscanner" | "scanner" => Route::QrScanner,
        "qr" | "codes" => Route::ToolScreen(ToolKind::Qr),
        "files" => Route::Files,
        "tools" => Route::Tools,
        "settings" => Route::Settings,
        "glass" | "glassandmotion" => Route::GlassAndMotion,
        "onboarding" | "welcome" => Route::Onboarding,
        "viewer" => Route::Viewer(DocId(1)),
        "pages" => Route::Pages(DocId(1)),
        "sheet" => Route::Sheet(DocId(4)),
        "preview" | "quickpreview" => Route::QuickPreview(DocId(3)),
        "office" | "word" => Route::Office(DocId(3)),
        "slides" | "deck" => Route::Office(DocId(5)),
        "note" => Route::Note(NoteId(1)),
        "todo" => Route::Todo(ListId(1)),
        "mindmap" => Route::MindMap(MapId(1)),
        "photo" => Route::PhotoEditor(PhotoId(1)),
        "tool" | "combine" | "merge" => Route::ToolScreen(ToolKind::Merge),
        "compress" => Route::ToolScreen(ToolKind::Compress),
        "encryption" | "protect" => Route::ToolScreen(ToolKind::Protect),
        "export" => Route::ToolScreen(ToolKind::Export),
        "create" => Route::ToolScreen(ToolKind::Create),
        "texttopdf" => Route::ToolScreen(ToolKind::TextToPdf),
        "crop" => Route::ToolScreen(ToolKind::Crop),
        "scan" => Route::ToolScreen(ToolKind::Scan),
        "readaloud" | "read" => Route::ToolScreen(ToolKind::ReadAloud),
        "voice" | "voicenotes" => Route::ToolScreen(ToolKind::VoiceNotes),
        _ => return None,
    })
}

/// The routes `--capture` renders without `--route`, with their file names.
pub const ALL: [(&str, Route); 11] = [
    ("home", Route::Home),
    ("today", Route::Today),
    ("thoughts", Route::Thoughts),
    ("files", Route::Files),
    ("tools", Route::Tools),
    ("settings", Route::Settings),
    ("glass", Route::GlassAndMotion),
    ("note", Route::Note(NoteId(1))),
    ("todo", Route::Todo(ListId(1))),
    ("mindmap", Route::MindMap(MapId(1))),
    ("viewer", Route::Viewer(DocId(1))),
];

/// A headless app with helpers to drive it.
pub struct Rig {
    pub host: Headless,
    pub app: ArtefactApp,
}

impl Rig {
    /// `app` rendered at `width` by `height` pixels and `ppp` pixels per point.
    pub fn new(app: ArtefactApp, (width, height, ppp): (u32, u32, f32)) -> Result<Self, String> {
        let mut host = Headless::new(width, height, ppp)?;
        let mut app = app;
        app.setup(&mut host.ctx);
        Ok(Self { host, app })
    }

    pub fn step(&mut self, events: &[Event]) {
        self.host.step(&mut self.app, DT, events);
    }

    pub fn wait(&mut self, frames: usize) {
        for _ in 0..frames {
            self.step(&[]);
        }
    }

    /// Runs frames until nothing moves, for at most `seconds`.
    pub fn settle(&mut self, seconds: f64) {
        self.host.settle(&mut self.app, seconds);
    }

    pub fn move_to(&mut self, at: Vec2) {
        self.step(&[Event::PointerMoved(at)]);
    }

    pub fn press(&mut self, at: Vec2) {
        self.move_to(at);
        self.step(&[Event::PointerDown]);
    }

    pub fn release(&mut self) {
        self.step(&[Event::PointerUp]);
    }

    pub fn click(&mut self, at: Vec2) {
        self.press(at);
        self.release();
    }

    /// Presses at `at` and holds for `frames` frames.
    pub fn hold(&mut self, at: Vec2, frames: usize) {
        self.press(at);
        self.wait(frames);
    }

    /// Moves the held pointer from `from` to `to` in `frames` eased steps.
    pub fn drag(&mut self, from: Vec2, to: Vec2, frames: usize) {
        for i in 1..=frames {
            let t = i as f32 / frames as f32;
            self.move_to(from.lerp(to, t * t * (3.0 - 2.0 * t)));
        }
    }

    /// Scrolls by `dy` points with the pointer at `at`.
    pub fn scroll(&mut self, at: Vec2, dy: f32) {
        self.move_to(at);
        self.step(&[Event::Scroll(vec2(0.0, -dy))]);
        self.settle(1.5);
    }

    pub fn key(&mut self, key: Key) {
        self.step(&[Event::Key(key)]);
    }

    /// The pointer leaves the window, so nothing is hovered.
    pub fn park_pointer(&mut self) {
        self.step(&[Event::PointerMoved(vec2(-50.0, -50.0))]);
    }

    /// Writes the last frame to a PNG.
    pub fn save(&self, path: &str) -> Result<(), String> {
        let (w, h) = self.host_size();
        image::save_buffer(path, &self.host.pixels(), w, h, image::ColorType::Rgba8)
            .map_err(|e| e.to_string())
    }

    /// The part of the last frame below `top` points, scaled down, for a
    /// contact sheet of a motion.
    pub fn grab(&self, top: f32, scale: f32) -> image::RgbaImage {
        let (w, h) = self.host_size();
        let full = image::RgbaImage::from_raw(w, h, self.host.pixels()).expect("a frame of the right size");
        let y0 = ((top * self.host.ctx.pixels_per_point) as u32).min(h - 1);
        let part = image::imageops::crop_imm(&full, 0, y0, w, h - y0).to_image();
        image::imageops::resize(
            &part,
            (w as f32 * scale) as u32,
            ((h - y0) as f32 * scale) as u32,
            image::imageops::FilterType::Triangle,
        )
    }

    fn host_size(&self) -> (u32, u32) {
        let s = self.host.ctx.screen.size() * self.host.ctx.pixels_per_point;
        (s.x.round() as u32, s.y.round() as u32)
    }
}

/// Lays `frames` out in rows of `cols` and writes them to `path`.
pub fn sheet(frames: &[image::RgbaImage], cols: usize, path: &str) -> Result<(), String> {
    let Some(first) = frames.first() else { return Ok(()) };
    let (w, h) = first.dimensions();
    let rows = frames.len().div_ceil(cols) as u32;
    let mut out = image::RgbaImage::from_pixel(w * cols as u32, h * rows, image::Rgba([20, 20, 28, 255]));
    for (i, f) in frames.iter().enumerate() {
        let (x, y) = ((i % cols) as u32 * w, (i / cols) as u32 * h);
        image::imageops::replace(&mut out, f, x as i64, y as i64);
    }
    out.save(path).map_err(|e| e.to_string())
}

/// A rig on `route`, settled, with the pointer out of the way.
pub fn rig_at(route: Route, dark: bool, size: (u32, u32, f32)) -> Result<Rig, String> {
    let mut app = ArtefactApp::at(route);
    if dark {
        app.data.theme = crate::mock::ThemeChoice::Dark;
    }
    let mut rig = Rig::new(app, size)?;
    rig.step(&[Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))]);
    rig.settle(2.5);
    Ok(rig)
}

/// Scripted states of screens, by name, for `--scenario NAME`. Positions are
/// in points on a phone of 412 by 892.
pub fn scenario(name: &str, dir: &str, dark: bool, size: (u32, u32, f32)) -> Result<(), String> {
    crate::voice::disable();
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let suffix = if dark { "-dark" } else { "" };
    let save = |rig: &Rig, tag: &str| -> Result<(), String> {
        let path = format!("{dir}/{tag}{suffix}.png");
        rig.save(&path)?;
        println!("{path}");
        Ok(())
    };
    match name {
        // The tab overview's motions, frame by frame (`screens::tabs::capture`).
        n if n == "tabs" || n.starts_with("tabs-") => crate::screens::tabs::capture::run(n, dir, dark, size),
        "edit-pdf" => {
            let mut rig = rig_at(Route::Viewer(DocId(1)), dark, size)?;
            crate::screens::viewer::edit::capture::run(&mut rig, &save)
        }
        // Experimental liquid glass against the glass as it is: the desk with
        // its dock, and the top of Liquid glass & motion with the switch.
        "experimental-glass" => {
            for (on, tag) in [(false, "classic"), (true, "experimental")] {
                let mut rig = rig_at(Route::Home, dark, size)?;
                rig.host.ctx.theme.experimental_glass = on;
                rig.settle(2.5);
                save(&rig, &format!("home-{tag}"))?;
                let mut rig = rig_at(Route::GlassAndMotion, dark, size)?;
                rig.host.ctx.theme.experimental_glass = on;
                rig.settle(2.5);
                save(&rig, &format!("glass-page-{tag}"))?;
            }
            // Its clear to tinted slider at both ends and in the middle.
            for tint in [0.0, 0.5, 1.0] {
                let mut rig = rig_at(Route::GlassAndMotion, dark, size)?;
                rig.host.ctx.theme.experimental_glass = true;
                rig.host.ctx.theme.experimental_tint = tint;
                rig.settle(2.5);
                save(&rig, &format!("glass-page-tint-{tint:.1}"))?;
            }
            Ok(())
        }
        // Legacy liquid glass over the desk: at rest, its menu opening and
        // closing frame by frame, and a chip held and dragged far.
        // The viewer's ••• menu opening and closing, in each glass mode.
        "viewer-more" => {
            for tag in ["plain", "legacy", "experimental"] {
                let mut rig = rig_at(Route::Viewer(DocId(1)), dark, size)?;
                rig.host.ctx.theme.legacy_glass = tag == "legacy";
                rig.host.ctx.theme.experimental_glass = tag == "experimental";
                rig.step(&[Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))]);
                rig.settle(2.5);
                save(&rig, &format!("{tag}-viewer"))?;
                let mut frames = Vec::new();
                for at in [vec2(412.0 - 38.0, 38.0), vec2(30.0, 700.0)] {
                    rig.click(at);
                    for _ in 0..12 {
                        rig.wait(3);
                        frames.push(rig.grab(0.0, 0.5));
                    }
                    rig.settle(1.0);
                }
                let (w, h) = (frames[0].width(), frames[0].height());
                let mut sheet = image::RgbaImage::new(w * 12, h * 2);
                for (i, f) in frames.iter().enumerate() {
                    image::imageops::overlay(&mut sheet, f, (i as u32 % 12 * w) as i64, (i as u32 / 12 * h) as i64);
                }
                sheet.save(format!("{dir}/{tag}-more.png")).map_err(|e| e.to_string())?;
            }
            Ok(())
        }
        // Menus shrinking back into their buttons, frame by frame, in each
        // glass mode: a desk chip, the desk's +, and the viewer's More.
        "shrink" => {
            let still = [Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))];
            let env = |k: &str, d: f32| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
            for tag in ["plain", "legacy", "experimental"] {
                for what in ["chip", "dock", "more"] {
                    let mut rig = if what == "more" {
                        rig_at(Route::Viewer(DocId(1)), dark, size)?
                    } else {
                        let mut app = crate::ArtefactApp::at(Route::Home);
                        app.data.onboarded = true;
                        app.data.home_shortcut = 0;
                        Rig::new(app, size)?
                    };
                    rig.host.ctx.theme.legacy_glass = tag == "legacy";
                    rig.host.ctx.theme.experimental_glass = tag == "experimental";
                    rig.step(&still);
                    rig.settle(2.5);
                    let (band, shut) = match what {
                        "chip" => {
                            let at = vec2(env("CHIP_X", 135.0), env("CHIP_Y", 180.0));
                            rig.step(&[Event::PointerMoved(at), Event::PointerDown]);
                            rig.wait(50);
                            rig.step(&[Event::PointerUp]);
                            ((0.1, 0.45), vec2(380.0, 860.0))
                        }
                        "dock" => {
                            let at = vec2(env("PLUS_X", 176.0), env("PLUS_Y", 850.0));
                            rig.click(at);
                            ((0.45, 1.0), at)
                        }
                        _ => {
                            rig.click(vec2(412.0 - 38.0, 38.0));
                            ((0.0, 0.45), vec2(30.0, 700.0))
                        }
                    };
                    rig.step(&still);
                    rig.settle(1.5);
                    save(&rig, &format!("{tag}-{what}-open"))?;
                    rig.click(shut);
                    let mut frames = vec![rig.grab(band.0, band.1)];
                    for _ in 0..23 {
                        rig.wait(2);
                        frames.push(rig.grab(band.0, band.1));
                    }
                    let (w, h) = (frames[0].width(), frames[0].height());
                    let mut sheet = image::RgbaImage::new(w * 8, h * 3);
                    for (i, f) in frames.iter().enumerate() {
                        let (x, y) = ((i as u32 % 8 * w) as i64, (i as u32 / 8 * h) as i64);
                        image::imageops::overlay(&mut sheet, f, x, y);
                    }
                    sheet.save(format!("{dir}/{tag}-{what}-shut.png")).map_err(|e| e.to_string())?;
                }
            }
            Ok(())
        }
        // Markup and the sheet's Edit entered and left frame by frame, the
        // Info sheet at both heights and Markup's Add menu, in each glass mode.
        "modes" => {
            let still = [Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))];
            let strip = |rig: &mut Rig, name: String| -> Result<(), String> {
                let mut frames = vec![rig.grab(0.0, 0.12)];
                for _ in 0..19 {
                    rig.wait(2);
                    frames.push(rig.grab(0.0, 0.12));
                }
                let (w, h) = (frames[0].width(), frames[0].height());
                let mut sheet = image::RgbaImage::new(w * 4, h * 5);
                for (i, f) in frames.iter().enumerate() {
                    let (x, y) = ((i as u32 % 4 * w) as i64, (i as u32 / 4 * h) as i64);
                    image::imageops::overlay(&mut sheet, f, x, y);
                }
                sheet.save(format!("{dir}/{name}.png")).map_err(|e| e.to_string())
            };
            for tag in ["plain", "legacy", "experimental"] {
                let open = |route: Route| -> Result<Rig, String> {
                    let mut rig = rig_at(route, dark, size)?;
                    rig.host.ctx.theme.legacy_glass = tag == "legacy";
                    rig.host.ctx.theme.experimental_glass = tag == "experimental";
                    rig.step(&still);
                    rig.settle(2.5);
                    Ok(rig)
                };
                let mut rig = open(Route::Viewer(DocId(1)))?;
                rig.click(vec2(52.0, 837.0));
                rig.step(&still);
                rig.settle(2.0);
                save(&rig, &format!("{tag}-markup-on"))?;
                rig.click(vec2(360.0, 822.0));
                rig.step(&still);
                rig.settle(1.5);
                save(&rig, &format!("{tag}-add-menu"))?;
                rig.click(vec2(60.0, 250.0));
                rig.settle(1.5);
                rig.click(vec2(330.0, 38.0));
                strip(&mut rig, format!("{tag}-markup-exit"))?;

                let mut rig = open(Route::Sheet(DocId(4)))?;
                rig.click(vec2(308.0, 35.0));
                strip(&mut rig, format!("{tag}-sheet-edit"))?;
                rig.step(&still);
                rig.settle(1.5);
                rig.click(vec2(330.0, 38.0));
                strip(&mut rig, format!("{tag}-sheet-done"))?;

                let mut rig = open(Route::Viewer(DocId(1)))?;
                rig.click(vec2(272.0, 837.0));
                rig.step(&still);
                rig.settle(2.0);
                save(&rig, &format!("{tag}-info-half"))?;
                rig.step(&[Event::PointerMoved(vec2(200.0, 600.0)), Event::PointerDown]);
                for y in [520.0, 400.0, 280.0, 180.0] {
                    rig.step(&[Event::PointerMoved(vec2(200.0, y))]);
                    rig.wait(2);
                }
                rig.step(&still);
                rig.settle(2.0);
                save(&rig, &format!("{tag}-info-full"))?;
            }
            Ok(())
        }
        // View Settings in the three glass modes and Clean, light and dark.
        "view-settings" => {
            for tag in ["plain", "legacy", "experimental", "clean"] {
                for night in [false, true] {
                    let mut rig = rig_at(Route::Viewer(DocId(1)), night, size)?;
                    rig.host.ctx.theme.legacy_glass = tag == "legacy";
                    rig.host.ctx.theme.experimental_glass = tag == "experimental";
                    rig.app.data.prefs.clean = tag == "clean";
                    rig.host.ctx.set_accessibility(true);
                    rig.step(&[Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))]);
                    rig.settle(2.5);
                    rig.click(vec2(412.0 - 38.0, 38.0));
                    rig.settle(1.5);
                    let row = rig.host.ctx.access_nodes().iter().find(|n| n.label.starts_with("View Options")).map(|n| n.rect.center());
                    let Some(row) = row else { return Err("no View Options row".into()) };
                    rig.click(row);
                    rig.settle(2.0);
                    save(&rig, &format!("{tag}-{}-view", if night { "dark" } else { "light" }))?;
                }
            }
            Ok(())
        }
        // The welcome: each scene part way through and played out.
        // The welcome: each page while its cards fly in and at rest.
        "story" => {
            let next = vec2(360.0, 840.0);
            let mut rig = rig_at(Route::Onboarding, dark, size)?;
            rig.step(&[Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))]);
            for page in 1..=4 {
                rig.wait(24);
                save(&rig, &format!("{page}-mid"))?;
                rig.settle(3.0);
                save(&rig, &format!("{page}-end"))?;
                if page < 4 {
                    rig.click(next);
                    rig.step(&[Event::PointerMoved(vec2(-50.0, -50.0))]);
                }
            }
            Ok(())
        }
        // The note's "Aa" opening and closing, the bar under it every frame.
        "aa" => {
            let away = [Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))];
            for tag in ["plain", "legacy", "surface", "experimental"] {
                let id = crate::ArtefactApp::at(Route::Home).data.notes.first().map(|n| n.id).ok_or("no note")?;
                let mut rig = rig_at(Route::Note(id), dark, size)?;
                rig.host.ctx.theme.legacy_glass = tag == "legacy" || tag == "surface";
                if tag == "surface" {
                    rig.host.ctx.theme.legacy_surface = 0.7;
                }
                rig.host.ctx.theme.experimental_glass = tag == "experimental";
                rig.step(&away);
                rig.settle(3.0);
                let shot = |rig: &Rig, n: usize| -> Result<(), String> {
                    let full = rig.grab(0.0, 1.0);
                    let (w, h) = (full.width(), full.height());
                    image::imageops::crop_imm(&full, 0, h * 7 / 8, w, h / 8)
                        .to_image()
                        .save(format!("{dir}/{tag}-{n:02}.png"))
                        .map_err(|e| e.to_string())
                };
                shot(&rig, 0)?;
                let aa = vec2(355.0, 858.0);
                rig.step(&[Event::PointerMoved(aa), Event::PointerDown]);
                shot(&rig, 1)?;
                rig.step(&[Event::PointerUp]);
                rig.step(&away);
                for n in 2..30 {
                    shot(&rig, n)?;
                    rig.wait(1);
                }
                rig.key(Key::Escape);
                for n in 30..58 {
                    rig.wait(1);
                    shot(&rig, n)?;
                }
            }
            Ok(())
        }
        // Each of the viewer's three modes: into it, and out by the blue button.
        "edit" => {
            let away = Event::PointerMoved(vec2(-50.0, -50.0));
            for (mode, x) in [("markup", 52.0), ("form", 108.0), ("text", 164.0)] {
                let mut rig = rig_at(Route::Viewer(DocId(1)), dark, size)?;
                rig.host.ctx.theme.legacy_glass = true;
                rig.host.ctx.theme.legacy_surface = 0.7;
                rig.step(&[Event::PointerUp, away.clone()]);
                rig.settle(2.5);
                let shot = |rig: &Rig, tag: &str, n: usize| -> Result<(), String> {
                    rig.grab(0.0, 0.5).save(format!("{dir}/{mode}-{tag}-{n:02}.png")).map_err(|e| e.to_string())
                };
                rig.click(vec2(x, 837.0));
                rig.step(&[away.clone()]);
                rig.settle(2.5);
                shot(&rig, "in", 0)?;
                rig.step(&[Event::PointerMoved(vec2(330.0, 38.0)), Event::PointerDown]);
                rig.step(&[Event::PointerUp]);
                rig.step(&[away.clone()]);
                for n in 0..36 {
                    shot(&rig, "out", n)?;
                    rig.wait(1);
                }
            }
            Ok(())
        }
        // The Markup capsule's ••• opening and folding back, every frame, in each mode.
        "capsule-menu" => {
            let away = Event::PointerMoved(vec2(-50.0, -50.0));
            for tag in ["plain", "legacy", "surface", "experimental", "clean"] {
                let mut rig = rig_at(Route::Viewer(DocId(1)), dark, size)?;
                rig.host.ctx.theme.legacy_glass = tag == "legacy" || tag == "surface";
                if tag == "surface" {
                    rig.host.ctx.theme.legacy_surface = 0.7;
                }
                rig.host.ctx.theme.experimental_glass = tag == "experimental";
                rig.app.data.prefs.clean = tag == "clean";
                rig.step(&[Event::PointerUp, away.clone()]);
                rig.settle(2.5);
                rig.click(vec2(52.0, 837.0));
                rig.step(&[away.clone()]);
                rig.settle(3.0);
                let shot = |rig: &Rig, n: usize| -> Result<(), String> {
                    let full = rig.grab(0.0, 1.0);
                    let w = full.width();
                    image::imageops::crop_imm(&full, w * 55 / 100, 30, w * 45 / 100, 140)
                        .to_image()
                        .save(format!("{dir}/{tag}-{n:02}.png"))
                        .map_err(|e| e.to_string())
                };
                shot(&rig, 0)?;
                rig.step(&[Event::PointerMoved(vec2(374.0, 38.0)), Event::PointerDown]);
                rig.step(&[Event::PointerUp]);
                rig.step(&[away.clone()]);
                for n in 1..31 {
                    shot(&rig, n)?;
                    rig.wait(1);
                }
                rig.settle(2.0);
                rig.key(Key::Escape);
                for n in 31..71 {
                    shot(&rig, n)?;
                    rig.wait(1);
                }
            }
            Ok(())
        }
        // Cards of the desk held down: the menu under or over each.
        "float" => {
            let away = Event::PointerMoved(vec2(-50.0, -50.0));
            for (n, at) in [vec2(110.0, 330.0), vec2(300.0, 250.0), vec2(110.0, 640.0), vec2(300.0, 700.0)].into_iter().enumerate() {
                let mut rig = rig_at(Route::Home, dark, size)?;
                rig.step(&[Event::PointerUp, away.clone()]);
                rig.settle(3.0);
                rig.step(&[Event::Touch(true), Event::PointerMoved(at), Event::PointerDown]);
                rig.wait(70);
                rig.step(&[Event::PointerUp]);
                rig.step(&[away.clone()]);
                rig.settle(2.0);
                save(&rig, &format!("held-{n}"))?;
            }
            Ok(())
        }
        // The empty Incognito grid and its New Tab sheet.
        "incognito" => {
            let away = [Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))];
            for tag in ["light", "dark", "clean", "clean-dark"] {
                let mut rig = rig_at(Route::Viewer(DocId(1)), tag.ends_with("dark"), size)?;
                rig.app.data.prefs.clean = tag.starts_with("clean");
                rig.host.ctx.set_accessibility(true);
                rig.step(&away);
                rig.settle(2.0);
                crate::screens::tabs::request();
                rig.settle(2.0);
                let press = |rig: &mut Rig, label: &str| -> Result<(), String> {
                    let at = rig.host.ctx.access_nodes().iter().find(|n| n.label.starts_with(label)).map(|n| n.rect.center());
                    let at = at.ok_or_else(|| {
                        let all: Vec<String> = rig.host.ctx.access_nodes().iter().map(|n| n.label.clone()).collect();
                        format!("no {label} in {all:?}")
                    })?;
                    rig.click(at);
                    rig.step(&[Event::PointerMoved(vec2(-50.0, -50.0))]);
                    rig.settle(2.0);
                    Ok(())
                };
                press(&mut rig, "Incognito")?;
                save(&rig, &format!("{tag}-empty"))?;
                press(&mut rig, "New Incognito Tab")?;
                save(&rig, &format!("{tag}-sheet"))?;
            }
            Ok(())
        }
        // The top capsule leaving Markup, every frame, in each appearance.
        "capsule" => {
            for tag in ["plain", "legacy", "experimental", "clean"] {
                let mut rig = rig_at(Route::Viewer(DocId(1)), dark, size)?;
                rig.host.ctx.theme.legacy_glass = tag == "legacy";
                rig.host.ctx.theme.experimental_glass = tag == "experimental";
                rig.app.data.prefs.clean = tag == "clean";
                rig.step(&[Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))]);
                rig.settle(2.0);
                rig.click(vec2(52.0, 837.0));
                rig.step(&[Event::PointerMoved(vec2(-50.0, -50.0))]);
                rig.settle(2.0);
                rig.step(&[Event::PointerMoved(vec2(330.0, 38.0)), Event::PointerDown]);
                rig.step(&[Event::PointerUp]);
                rig.step(&[Event::PointerMoved(vec2(-50.0, -50.0))]);
                for i in 0..40 {
                    image::imageops::crop_imm(&rig.grab(0.0, 1.0), 400, 24, 424, 104).to_image().save(format!("{dir}/{tag}-{i:02}.png")).map_err(|e| e.to_string())?;
                    rig.wait(1);
                }
            }
            Ok(())
        }
        // The desk's + and microphone at rest, held, open and closing.
        "fab" => {
            let away = [Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))];
            for tag in ["plain", "legacy", "surface", "experimental", "clean"] {
                let mut rig = rig_at(Route::Home, dark, size)?;
                rig.host.ctx.theme.legacy_glass = tag == "legacy" || tag == "surface";
                if tag == "surface" {
                    rig.host.ctx.theme.legacy_surface = 0.7;
                }
                rig.host.ctx.theme.experimental_glass = tag == "experimental";
                rig.app.data.prefs.clean = tag == "clean";
                rig.step(&away);
                rig.settle(3.0);
                let plus = vec2(176.0, 830.0);
                let mut shot = |rig: &mut Rig, name: &str| -> Result<(), String> {
                    let full = rig.grab(0.0, 1.0);
                    let (w, h) = (full.width(), full.height());
                    image::imageops::crop_imm(&full, 0, h * 2 / 5, w, h - h * 2 / 5)
                        .to_image()
                        .save(format!("{dir}/{tag}-{name}.png"))
                        .map_err(|e| e.to_string())
                };
                shot(&mut rig, "0rest")?;
                rig.step(&[Event::PointerMoved(plus), Event::PointerDown]);
                rig.step(&[Event::PointerUp]);
                rig.step(&away);
                rig.settle(2.0);
                shot(&mut rig, "1open")?;
                rig.step(&[Event::PointerMoved(plus), Event::PointerDown]);
                rig.wait(40);
                shot(&mut rig, "2held")?;
                rig.step(&[Event::PointerUp]);
                rig.wait(4);
                shot(&mut rig, "3let-go")?;
                rig.wait(8);
                shot(&mut rig, "4closing")?;
            }
            Ok(())
        }
        // Markup's colour menu: opened, then shut by taps on the page and on
        // the toolbar.
        "markup-pop" => {
            let mut rig = rig_at(Route::Viewer(DocId(1)), dark, size)?;
            rig.step(&[Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))]);
            rig.settle(2.0);
            rig.click(vec2(52.0, 837.0));
            rig.settle(2.0);
            save(&rig, "1-markup")?;
            let wheel = vec2(std::env::var("WHEEL_X").ok().and_then(|v| v.parse().ok()).unwrap_or(318.0),
                std::env::var("WHEEL_Y").ok().and_then(|v| v.parse().ok()).unwrap_or(830.0));
            for (name, away) in [("page", vec2(60.0, 250.0)), ("toolbar", vec2(wheel.x - 90.0, wheel.y - 30.0))] {
                rig.click(wheel);
                rig.settle(1.5);
                save(&rig, &format!("2-{name}-open"))?;
                rig.click(away);
                rig.settle(1.5);
                save(&rig, &format!("3-{name}-shut"))?;
            }
            // A second tap on the button it came from shuts it too.
            rig.click(wheel);
            rig.settle(1.5);
            rig.click(wheel);
            rig.settle(1.5);
            save(&rig, "4-same-button-shut")?;
            Ok(())
        }
        // A toast with its button, and a tap on the button, in each glass mode.
        "toast-modes" => {
            for tag in ["plain", "legacy", "experimental"] {
                let mut rig = rig_at(Route::Viewer(DocId(1)), dark, size)?;
                rig.host.ctx.theme.legacy_glass = tag == "legacy";
                rig.host.ctx.theme.experimental_glass = tag == "experimental";
                rig.step(&[Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))]);
                rig.settle(2.0);
                rig.host.ctx.toast_with_action(Some(rust_glass::prelude::Icon::Check), "Saved", "Undo", "shot undo");
                rig.wait(60);
                save(&rig, &format!("{tag}-toast"))?;
                rig.click(vec2(263.0, 47.0));
                rig.wait(8);
                save(&rig, &format!("{tag}-toast-tapped"))?;
                println!("{tag} undo taken: {}", rig.host.ctx.toast_taken("shot undo"));
            }
            Ok(())
        }
        // A row's menu in Files, and the long-press menus of the desk.
        // The note's Aa menu opened and closed, every frame at 120 Hz, in
        // each glass mode: the bar around it, and the mean brightness of the
        // leading capsule per frame (a dark flash shows as a dip). The Aa
        // button's place comes from `AA_X` and `AA_Y` (points) if set.
        // Menus folding back into their buttons, every frame at 120 Hz, in
        // each appearance, light and dark: the viewer's More, the note's Aa and
        // the desk's chip menu, cropped round the button. A button must come
        // back whole, never seen through the fold's glass.
        "folds" => {
            let still = [Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))];
            for tag in ["plain", "legacy-surface", "legacy-clear", "experimental", "clean"] {
                for night in [false, true] {
                    for what in ["more", "aa", "chip"] {
                        // FOLDS_ONLY=what:tag:light|dark records one of them.
                        let me = format!("{what}:{tag}:{}", if night { "dark" } else { "light" });
                        if std::env::var("FOLDS_ONLY").is_ok_and(|o| o != me) {
                            continue;
                        }
                        let route = match what {
                            "more" => Route::Viewer(DocId(1)),
                            "aa" => Route::Note(NoteId(1)),
                            _ => Route::Home,
                        };
                        let mut app = crate::ArtefactApp::at(route);
                        app.data.onboarded = true;
                        app.data.home_shortcut = 0;
                        if night {
                            app.data.theme = crate::mock::ThemeChoice::Dark;
                        }
                        let mut rig = Rig::new(app, size)?;
                        rig.host.ctx.theme.legacy_glass = tag.starts_with("legacy");
                        rig.host.ctx.theme.legacy_surface = if tag == "legacy-clear" { 0.0 } else { 0.3 };
                        rig.host.ctx.theme.experimental_glass = tag == "experimental";
                        rig.app.data.prefs.clean = tag == "clean";
                        rig.step(&still);
                        rig.settle(2.5);
                        let (at, shut, top) = match what {
                            "more" => (vec2(412.0 - 38.0, 38.0), vec2(60.0, 700.0), 0.0),
                            "aa" => (vec2(356.0, 842.0), vec2(60.0, 420.0), 780.0),
                            _ => (vec2(135.0, 180.0), vec2(380.0, 860.0), 130.0),
                        };
                        if what == "chip" {
                            rig.step(&[Event::PointerMoved(at), Event::PointerDown]);
                            rig.wait(50);
                            rig.step(&[Event::PointerUp]);
                        } else {
                            rig.click(at);
                        }
                        rig.step(&still);
                        rig.settle(1.5);
                        rig.click(shut);
                        let mut frames = Vec::new();
                        for _ in 0..40 {
                            rig.wait(1);
                            let f = rig.grab(top, 1.0);
                            let x0 = ((at.x - 70.0).max(0.0) * 2.0) as u32;
                            let w = (140.0 * 2.0) as u32;
                            let h = (110.0 * 2.0f32).min(f.height() as f32) as u32;
                            frames.push(image::imageops::crop_imm(&f, x0.min(f.width() - w), 0, w, h).to_image());
                        }
                        sheet(&frames, 10, &format!("{dir}/fold-{what}-{tag}-{}.png", if night { "dark" } else { "light" }))?;
                    }
                }
            }
            Ok(())
        }
        "note-aa" => {
            let env = |k: &str, d: f32| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
            let still = [Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))];
            for tag in ["plain", "legacy", "experimental"] {
                let mut rig = rig_at(Route::Note(NoteId(1)), dark, size)?;
                rig.host.ctx.theme.legacy_glass = tag == "legacy";
                rig.host.ctx.theme.experimental_glass = tag == "experimental";
                rig.step(&still);
                rig.settle(2.5);
                save(&rig, &format!("note-aa-{tag}-rest"))?;
                let at = vec2(env("AA_X", 376.0), env("AA_Y", 852.0));
                let ppp = rig.host.ctx.pixels_per_point;
                let (w, _) = rig.host_size();
                // The leading capsule: the left half of the bar.
                let band = |rig: &Rig| -> f32 {
                    let (fw, fh) = rig.host_size();
                    let px = rig.host.pixels();
                    let y0 = ((at.y - 8.0) * ppp) as u32;
                    let y1 = (((at.y + 8.0) * ppp) as u32).min(fh - 1);
                    let (x0, x1) = ((30.0 * ppp) as u32, (fw / 2).min(w));
                    let mut sum = 0u64;
                    let mut n = 0u64;
                    for y in y0..y1 {
                        for x in x0..x1 {
                            let i = ((y * fw + x) * 4) as usize;
                            sum += px[i] as u64 + px[i + 1] as u64 + px[i + 2] as u64;
                            n += 3;
                        }
                    }
                    sum as f32 / n.max(1) as f32
                };
                rig.click(at);
                rig.settle(1.5);
                save(&rig, &format!("note-aa-{tag}-open"))?;
                // Closed by a tap above the bar, outside the menu.
                rig.click(vec2(60.0, 420.0));
                let mut frames = Vec::new();
                let mut line = format!("{tag}:");
                for _ in 0..60 {
                    rig.wait(1);
                    line += &format!(" {:.0}", band(&rig));
                    frames.push(rig.grab(at.y - 60.0, 0.5));
                }
                println!("{line}");
                sheet(&frames, 10, &format!("{dir}/note-aa-{tag}-shut{}.png", if dark { "-dark" } else { "" }))?;
            }
            Ok(())
        }
        "menus" => {
            let still = [Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))];
            let mut rig = rig_at(Route::Files, dark, size)?;
            rig.step(&still);
            rig.settle(2.0);
            rig.click(vec2(371.0, 241.0));
            rig.settle(1.5);
            save(&rig, "file-menu")?;
            for (name, at) in [("chip", vec2(135.0, 180.0)), ("card", vec2(83.0, 500.0))] {
                let mut app = crate::ArtefactApp::at(Route::Home);
                app.data.onboarded = true;
                app.data.home_shortcut = 0;
                let mut rig = Rig::new(app, size)?;
                rig.step(&still);
                rig.settle(2.0);
                rig.step(&[Event::PointerMoved(at), Event::PointerDown]);
                rig.wait(50);
                rig.step(&[Event::PointerUp]);
                let mut frames = Vec::new();
                for close in [false, true] {
                    if close {
                        rig.settle(1.0);
                        rig.click(vec2(380.0, 860.0));
                    }
                    for _ in 0..8 {
                        rig.wait(3);
                        frames.push(rig.grab(0.0, 0.75));
                    }
                }
                let (w, h) = (frames[0].width(), frames[0].height());
                let mut sheet = image::RgbaImage::new(w * 8, h * 2);
                for (i, f) in frames.iter().enumerate() {
                    image::imageops::overlay(&mut sheet, f, (i as u32 % 8 * w) as i64, (i as u32 / 8 * h) as i64);
                }
                sheet.save(format!("{dir}/{name}.png")).map_err(|e| e.to_string())?;
            }
            Ok(())
        }
        // A tool's options opened out of the palette and shut again.
        "tool-pop" => {
            for tag in ["plain", "legacy"] {
                let mut rig = rig_at(Route::Viewer(DocId(1)), dark, size)?;
                rig.host.ctx.theme.legacy_glass = tag == "legacy";
                rig.step(&[Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))]);
                rig.settle(2.0);
                rig.click(vec2(52.0, 837.0));
                rig.settle(3.5);
                let pen = vec2(48.0, 805.0);
                // The first tap picks the pen if another tool is in use.
                rig.click(pen);
                rig.settle(1.0);
                save(&rig, &format!("{tag}-tool-first"))?;
                save(&rig, &format!("{tag}-tool-open"))?;
                rig.click(vec2(200.0, 250.0));
                let mut frames = Vec::new();
                for _ in 0..12 {
                    rig.wait(3);
                    frames.push(rig.grab(0.6, 1.0));
                }
                let (w, h) = (frames[0].width(), frames[0].height());
                let mut sheet = image::RgbaImage::new(w * 6, h * 2);
                for (i, f) in frames.iter().enumerate() {
                    image::imageops::overlay(&mut sheet, f, (i as u32 % 6 * w) as i64, (i as u32 / 6 * h) as i64);
                }
                sheet.save(format!("{dir}/{tag}-tool.png")).map_err(|e| e.to_string())?;
            }
            Ok(())
        }
        // A document pouring out of its tile in Files, and back into it.
        "genie" => {
            let mut rig = rig_at(Route::Files, dark, size)?;
            rig.step(&[Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))]);
            rig.settle(2.0);
            let mut frames = Vec::new();
            for at in [vec2(76.0, 272.0), vec2(82.0, 28.0)] {
                rig.click(at);
                for _ in 0..32 {
                    rig.wait(2);
                    frames.push(rig.grab(0.0, 1.0));
                }
                rig.settle(1.5);
            }
            let (w, h) = (frames[0].width(), frames[0].height());
            let mut sheet = image::RgbaImage::new(w * 32, h * 2);
            for (i, f) in frames.iter().enumerate() {
                image::imageops::overlay(&mut sheet, f, (i as u32 % 32 * w) as i64, (i as u32 / 32 * h) as i64);
            }
            sheet.save(format!("{dir}/genie.png")).map_err(|e| e.to_string())?;
            Ok(())
        }
        "legacy-glass" => {
            for tag in ["legacy", "experimental"] {
            let mut app = crate::ArtefactApp::at(Route::Home);
            app.data.onboarded = true;
            app.data.home_shortcut = 0;
            let mut rig = Rig::new(app, size)?;
            rig.host.ctx.theme.legacy_glass = tag == "legacy";
            rig.host.ctx.theme.experimental_glass = tag == "experimental";
            rig.step(&[Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))]);
            rig.settle(2.5);
            save(&rig, &format!("{tag}-home"))?;
            let menu = vec2(412.0 - 40.0, 40.0);
            let mut frames = Vec::new();
            for step in 0..2 {
                if step == 0 {
                    rig.click(menu);
                } else {
                    rig.click(vec2(30.0, 400.0));
                }
                for _ in 0..12 {
                    rig.wait(3);
                    frames.push(rig.grab(0.0, 0.35));
                }
                rig.settle(1.0);
            }
            let (w, h) = (frames[0].width(), frames[0].height());
            let mut sheet = image::RgbaImage::new(w * 12, h * 2);
            for (i, f) in frames.iter().enumerate() {
                image::imageops::overlay(&mut sheet, f, (i as u32 % 12 * w) as i64, (i as u32 / 12 * h) as i64);
            }
            sheet.save(format!("{dir}/{tag}-morph.png")).map_err(|e| e.to_string())?;
            }
            Ok(())
        }
        // The dock's recorder, frame by frame, with the glass as it is and
        // with Experimental liquid glass: start, cancel, start again, stop.
        "dock-record" => {
            let (w, h, d) = (412.0, 892.0 - 18.0, 52.0);
            let plus = vec2(w * 0.5 - (d * 2.0 + 8.0) * 0.5 + d * 0.5, h - 18.0 - 6.0 - d * 0.5);
            let mic = plus + vec2(d + 8.0, 0.0);
            let cross = vec2(w * 0.5 - 330.0 * 0.5 + d * 0.5, mic.y);
            let stop = vec2(w * 0.5 + 330.0 * 0.5 - d * 0.5, mic.y);
            for (on, tag) in [(false, "off"), (true, "on")] {
                let mut app = crate::ArtefactApp::at(Route::Home);
                app.data.onboarded = true;
                app.data.home_shortcut = 0;
                if dark {
                    app.data.theme = crate::mock::ThemeChoice::Dark;
                }
                let mut rig = Rig::new(app, size)?;
                rig.host.ctx.theme.experimental_glass = on;
                rig.step(&[Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))]);
                rig.settle(2.5);
                let mut frames = Vec::new();
                let film = |rig: &mut Rig, n: usize, frames: &mut Vec<image::RgbaImage>| {
                    for _ in 0..n {
                        rig.wait(3);
                        frames.push(rig.grab(780.0, 0.5));
                    }
                };
                rig.click(mic);
                film(&mut rig, 16, &mut frames);
                rig.click(cross);
                film(&mut rig, 16, &mut frames);
                rig.settle(1.0);
                rig.click(mic);
                film(&mut rig, 16, &mut frames);
                rig.click(stop);
                film(&mut rig, 16, &mut frames);
                sheet(&frames, 8, &format!("{dir}/dock-record-{tag}.png"))?;
            }
            Ok(())
        }
        "home" => {
            let mut rig = rig_at(Route::Home, dark, size)?;
            save(&rig, "home")?;
            // Scrolled down by a page.
            rig.scroll(vec2(206.0, 500.0), 640.0);
            save(&rig, "home-scrolled")?;
            rig.scroll(vec2(206.0, 500.0), -3000.0);
            // The header menu.
            rig.click(vec2(376.0, 33.0));
            rig.wait(70);
            save(&rig, "home-header-menu")?;
            rig.key(Key::Escape);
            rig.settle(2.0);
            // The create menu.
            rig.click(vec2(178.0, 842.0));
            rig.wait(70);
            save(&rig, "home-create-menu")?;
            rig.key(Key::Escape);
            rig.settle(2.0);
            // The recorder.
            rig.click(vec2(236.0, 842.0));
            rig.wait(90);
            save(&rig, "home-recording")?;
            // Cancel it.
            rig.click(vec2(50.0, 842.0));
            rig.settle(2.0);
            // A shelf.
            rig.click(vec2(188.0, 175.0));
            rig.settle(2.0);
            save(&rig, "home-todo")?;
            rig.click(vec2(130.0, 175.0));
            rig.settle(2.0);
            save(&rig, "home-notes")?;
            rig.click(vec2(40.0, 175.0));
            rig.settle(2.0);
            Ok(())
        }
        "voice-card" => {
            // The desk's voice card, at rest and playing in place.
            let mut rig = rig_at(Route::Home, dark, size)?;
            rig.app.screens.home.filter = crate::mock::Category::Audio;
            rig.settle(1.0);
            save(&rig, "voice-card-idle")?;
            crate::screens::home::play_voice(crate::mock::VoiceId(2));
            rig.wait(40);
            save(&rig, "voice-card-playing-a")?;
            rig.wait(37);
            save(&rig, "voice-card-playing-b")?;
            crate::screens::home::play_voice(crate::mock::VoiceId(2));
            rig.settle(1.0);
            save(&rig, "voice-card-paused")?;
            Ok(())
        }
        "pages" => {
            let mut rig = rig_at(Route::Today, dark, size)?;
            save(&rig, "today")?;
            let mut rig2 = rig_at(Route::Thoughts, dark, size)?;
            save(&rig2, "thoughts")?;
            // Swipe the front card away.
            let from = vec2(206.0, 450.0);
            rig2.press(from);
            rig2.drag(from, vec2(20.0, 450.0), 12);
            save(&rig2, "thoughts-swipe")?;
            rig2.release();
            rig2.settle(2.0);
            save(&rig2, "thoughts-next")?;
            // Another shelf.
            rig2.click(vec2(206.0, 248.0));
            rig2.settle(2.0);
            save(&rig2, "thoughts-images")?;
            rig.key(Key::Escape);
            Ok(())
        }
        "home-taps" => {
            let mut rig = rig_at(Route::Home, dark, size)?;
            // Tick the first line of the Onboarding list: only the line reacts.
            rig.click(vec2(118.0, 410.0));
            rig.settle(1.0);
            let done = rig.app.data.todo(crate::mock::ListId(2)).is_some_and(|l| l.items[0].done);
            println!("first line ticked: {done}, route {:?}", rig.app.nav.current());
            save(&rig, "home-ticked")?;
            // The title of the card opens the list.
            rig.click(vec2(100.0, 355.0));
            rig.settle(1.0);
            println!("route after tapping the card's title: {:?}", rig.app.nav.current());
            Ok(())
        }
        "home-touch" => {
            // A finger on a touch screen: a swipe on a card scrolls the desk,
            // a held finger that then moves carries the card.
            let mut rig = rig_at(Route::Home, dark, size)?;
            rig.step(&[Event::Touch(true)]);
            let from = vec2(100.0, 520.0);
            rig.press(from);
            rig.drag(from, vec2(100.0, 220.0), 8);
            rig.release();
            rig.settle(2.0);
            save(&rig, "touch-swipe-scrolls")?;
            rig.scroll(vec2(206.0, 500.0), -3000.0);
            rig.settle(2.0);
            let from = vec2(100.0, 520.0);
            rig.press(from);
            rig.wait(40);
            rig.drag(from, vec2(300.0, 420.0), 24);
            save(&rig, "touch-drag-carries")?;
            rig.release();
            rig.settle(2.0);
            save(&rig, "touch-drag-dropped")?;
            Ok(())
        }
        "dock-frames" => {
            // Open, close and open during close, a frame at a time; `--touch`
            // is not needed: the rig sends the pointer of a finger.
            let mut rig = rig_at(Route::Home, dark, size)?;
            rig.step(&[Event::Touch(true)]);
            let plus = vec2(176.0, 848.0);
            let top = 400.0;
            let mut frames = Vec::new();
            rig.click(plus);
            for _ in 0..22 {
                rig.wait(1);
                frames.push(rig.grab(top, 0.26));
            }
            sheet(&frames, 8, &format!("{dir}/dock-open-frames{suffix}.png"))?;
            rig.settle(2.0);
            frames.clear();
            rig.click(plus);
            for _ in 0..22 {
                rig.wait(1);
                frames.push(rig.grab(top, 0.26));
            }
            sheet(&frames, 8, &format!("{dir}/dock-close-frames{suffix}.png"))?;
            rig.settle(2.0);
            // Open, then tap again after 4 frames (close during open), then
            // again after 5 more (open during close).
            frames.clear();
            rig.click(plus);
            for i in 0..26 {
                if i == 4 || i == 9 {
                    rig.click(plus);
                } else {
                    rig.wait(1);
                }
                frames.push(rig.grab(top, 0.26));
            }
            sheet(&frames, 8, &format!("{dir}/dock-race-frames{suffix}.png"))?;
            rig.settle(2.0);
            println!("fan open after the race: {}", rig.app.screens.home.dock_open());
            Ok(())
        }
        "desk-drag-scroll" => {
            // A finger: lift the bottom card, carry it to the top edge, hold
            // there while the desk scrolls, drop it in the first place.
            let mut rig = rig_at(Route::Home, dark, size)?;
            rig.step(&[Event::Touch(true)]);
            // Show the end of the desk.
            rig.scroll(vec2(206.0, 500.0), 3000.0);
            rig.settle(2.0);
            save(&rig, "dd-1-bottom")?;
            let order = |rig: &Rig| rig.app.data.desk_order.get(&crate::mock::Category::All).cloned();
            println!("order before: {:?}", order(&rig));
            // The last card on the right, near the bottom of the screen.
            let from = vec2(300.0, 600.0);
            rig.press(from);
            rig.wait(40);
            save(&rig, "dd-2-held")?;
            // A little movement lifts it, then up to the top edge.
            rig.drag(from, vec2(300.0, 560.0), 6);
            save(&rig, "dd-3-lifted")?;
            rig.drag(vec2(300.0, 560.0), vec2(200.0, 30.0), 30);
            let mut frames = Vec::new();
            for i in 0..150 {
                rig.wait(1);
                if i % 10 == 0 {
                    frames.push(rig.grab(0.0, 0.2));
                }
            }
            sheet(&frames, 8, &format!("{dir}/dd-4-scrolling{suffix}.png"))?;
            save(&rig, "dd-5-at-top")?;
            // Down to the first slot and drop.
            rig.drag(vec2(200.0, 30.0), vec2(100.0, 250.0), 20);
            rig.wait(10);
            save(&rig, "dd-6-over-first")?;
            rig.release();
            rig.settle(2.0);
            save(&rig, "dd-7-dropped")?;
            println!("order after: {:?}", order(&rig));
            Ok(())
        }
        "desk-drag-down" => {
            // From the top: lift the first card and carry it to the bottom
            // edge; the desk scrolls to its end and stops there.
            let mut rig = rig_at(Route::Home, dark, size)?;
            rig.step(&[Event::Touch(true)]);
            let from = vec2(100.0, 520.0);
            rig.press(from);
            rig.wait(40);
            rig.drag(from, vec2(100.0, 560.0), 6);
            rig.drag(vec2(100.0, 560.0), vec2(200.0, 880.0), 30);
            rig.wait(160);
            save(&rig, "dd-down-at-end")?;
            rig.release();
            rig.settle(2.0);
            println!("order after: {:?}", rig.app.data.desk_order.get(&crate::mock::Category::All));
            Ok(())
        }
        "desk-resize" => {
            // Two fingers stretch the first card over both columns, then one
            // finger drags its frame's foot down, then its side back in.
            use rust_glass::input::TouchPhase::{Ended, Moved, Started};
            let finger = |id, phase, pos| Event::Finger { id, phase, pos };
            let mut rig = rig_at(Route::Home, dark, size)?;
            rig.step(&[Event::Touch(true)]);
            save(&rig, "resize-1-before")?;
            let (a, b) = (vec2(60.0, 300.0), vec2(120.0, 304.0));
            rig.step(&[finger(1, Started, a), Event::PointerMoved(a), Event::PointerDown]);
            rig.step(&[finger(2, Started, b)]);
            let mut frames = Vec::new();
            for i in 1..=16 {
                rig.step(&[finger(2, Moved, b + vec2(6.0 * i as f32, 0.0))]);
                frames.push(rig.grab(200.0, 0.3));
            }
            save(&rig, "resize-2-stretching")?;
            rig.step(&[finger(2, Ended, b + vec2(96.0, 0.0))]);
            rig.step(&[finger(1, Ended, a), Event::PointerUp, Event::PointerLeft]);
            for _ in 0..16 {
                rig.wait(1);
                frames.push(rig.grab(200.0, 0.3));
            }
            sheet(&frames, 8, &format!("{dir}/resize-frames{suffix}.png"))?;
            rig.settle(1.0);
            save(&rig, "resize-3-wide-framed")?;
            let Some(r) = rig.app.screens.home.framed_rect() else { return Err("no frame".into()) };
            let foot = vec2(r.center().x, r.max.y);
            rig.press(foot);
            rig.drag(foot, foot + vec2(0.0, 120.0), 12);
            save(&rig, "resize-4-foot-dragged")?;
            rig.release();
            rig.settle(1.0);
            let Some(r) = rig.app.screens.home.framed_rect() else { return Err("no frame".into()) };
            let side = vec2(r.max.x, r.center().y);
            rig.press(side);
            rig.drag(side, side - vec2(200.0, 0.0), 12);
            rig.release();
            rig.settle(1.0);
            save(&rig, "resize-5-one-column-tall")?;
            println!("sizes: {:?}", rig.app.data.card_sizes);
            Ok(())
        }
        "chips-fuse" => {
            // The Recent card's two chips at rest, lifted and carried, and
            // after the drop.
            let mut rig = rig_at(Route::Home, dark, size)?;
            rig.step(&[Event::Touch(true)]);
            save(&rig, "chips-rest")?;
            let from = vec2(300.0, 300.0);
            rig.press(from);
            rig.wait(40);
            rig.drag(from, vec2(260.0, 330.0), 4);
            rig.wait(3);
            save(&rig, "chips-lifted")?;
            rig.drag(vec2(260.0, 330.0), vec2(120.0, 520.0), 10);
            save(&rig, "chips-carried")?;
            rig.release();
            let mut frames = Vec::new();
            for _ in 0..18 {
                rig.wait(1);
                frames.push(rig.grab(250.0, 0.3));
            }
            sheet(&frames, 6, &format!("{dir}/chips-landing{suffix}.png"))?;
            rig.settle(2.0);
            save(&rig, "chips-dropped")?;
            Ok(())
        }
        "chips-click" => {
            let mut rig = rig_at(Route::Home, dark, size)?;
            // The "PDFs" chip of the Recent card, then the "Photos" chip of Highlights.
            rig.click(vec2(307.0, 411.0));
            rig.settle(1.5);
            println!("after the PDFs chip: {:?}", rig.app.nav.current());
            rig.app.nav.back();
            rig.settle(1.5);
            rig.click(vec2(307.0, 799.0));
            rig.settle(1.5);
            println!(
                "after the Photos chip: {:?}, shelf {:?}",
                rig.app.nav.current(),
                rig.app.screens.home.filter
            );
            Ok(())
        }
        "dock-glass-frames" => {
            // Every frame of the first and last 150 ms of the fan, near the dock.
            let mut rig = rig_at(Route::Home, dark, size)?;
            let plus = vec2(176.0, 848.0);
            let mut frames = Vec::new();
            rig.click(plus);
            for _ in 0..12 {
                rig.wait(1);
                frames.push(rig.grab(560.0, 0.45));
            }
            sheet(&frames, 6, &format!("{dir}/fan-open-glass{suffix}.png"))?;
            rig.settle(2.0);
            frames.clear();
            rig.click(plus);
            for _ in 0..30 {
                rig.wait(1);
                if frames.len() < 18 {
                    frames.push(rig.grab(560.0, 0.45));
                }
            }
            sheet(&frames, 6, &format!("{dir}/fan-close-glass{suffix}.png"))?;
            Ok(())
        }
        "dock-mic-frames" => {
            // The microphone follows its drop: pressed, while the fan opens
            // and closes, and while the recorder opens.
            let mut rig = rig_at(Route::Home, dark, size)?;
            let mic = vec2(236.0, 848.0);
            let plus = vec2(176.0, 848.0);
            let top = 790.0;
            let mut frames = Vec::new();
            rig.move_to(mic);
            rig.step(&[Event::PointerDown]);
            for _ in 0..9 {
                rig.wait(1);
                frames.push(rig.grab(top, 0.5));
            }
            rig.step(&[Event::PointerMoved(vec2(-50.0, 50.0))]);
            rig.step(&[Event::PointerUp]);
            rig.settle(1.0);
            sheet(&frames, 3, &format!("{dir}/mic-press{suffix}.png"))?;
            frames.clear();
            rig.click(plus);
            for _ in 0..12 {
                rig.wait(1);
                frames.push(rig.grab(top, 0.5));
            }
            rig.settle(1.5);
            rig.click(plus);
            for _ in 0..12 {
                rig.wait(1);
                frames.push(rig.grab(top, 0.5));
            }
            sheet(&frames, 4, &format!("{dir}/mic-fan{suffix}.png"))?;
            rig.settle(1.5);
            frames.clear();
            rig.click(mic);
            for _ in 0..24 {
                rig.wait(1);
                frames.push(rig.grab(top, 0.5));
            }
            sheet(&frames, 4, &format!("{dir}/mic-recorder{suffix}.png"))?;
            Ok(())
        }
        "chips-size" => {
            // The chip rows of the desk and the tools, with the first chip
            // and then the second one selected, cropped to the row.
            use crate::mock::Category;
            let mut frames = Vec::new();
            let mut rig = rig_at(Route::Home, dark, size)?;
            frames.push(rig.grab(150.0, 0.9));
            rig.app.screens.home.filter = Category::Notes;
            rig.settle(2.0);
            save(&rig, "chips-notes-selected")?;
            frames.push(rig.grab(150.0, 0.9));
            let mut rig = rig_at(Route::Tools, dark, size)?;
            frames.push(rig.grab(130.0, 0.9));
            rig.click(vec2(132.0, 167.0));
            rig.settle(2.0);
            frames.push(rig.grab(130.0, 0.9));
            let cropped: Vec<_> = frames
                .iter()
                .map(|f| image::imageops::crop_imm(f, 0, 0, f.width(), (62.0 * 2.0 * 0.9) as u32).to_image())
                .collect();
            sheet(&cropped, 1, &format!("{dir}/chips-size{suffix}.png"))?;
            Ok(())
        }
        "chips-tap" => {
            // A tapped chip, with the finger gone and with the pointer left on it.
            let mut rig = rig_at(Route::Home, dark, size)?;
            rig.step(&[Event::Touch(true)]);
            let notes = vec2(137.0, 175.0);
            rig.move_to(notes);
            rig.step(&[Event::PointerDown]);
            rig.wait(4);
            rig.step(&[Event::PointerUp]);
            rig.step(&[Event::PointerLeft]);
            rig.settle(2.0);
            save(&rig, "chips-tapped-touch")?;
            let mut rig = rig_at(Route::Home, dark, size)?;
            rig.click(notes);
            rig.settle(2.0);
            save(&rig, "chips-tapped-mouse")?;
            Ok(())
        }
        "fan-phone" => {
            // The fan on phone sizes with system bars: every item must be out.
            let sizes: [((u32, u32, f32), &str, [f32; 5]); 3] = [
                ((1240, 2772, 3.5), "1240x2772", [0.0, 36.0, 0.0, 24.0, 0.0]),
                ((1080, 1920, 3.0), "1080x1920", [0.0, 28.0, 0.0, 20.0, 0.0]),
                ((720, 1280, 2.0), "720x1280", [0.0, 24.0, 0.0, 16.0, 0.0]),
            ];
            for (sz, name, insets) in sizes {
                let mut rig = rig_at(Route::Home, dark, sz)?;
                rig.host.ctx.set_insets(insets);
                rig.settle(1.0);
                let h = rig.host.ctx.screen.height();
                let plus_y = rig.host.ctx.safe_area.max.y - 18.0 - 6.0 - 26.0;
                let plus = vec2(rig.host.ctx.screen.center().x - 30.0, plus_y);
                let mut frames = Vec::new();
                rig.click(plus);
                for i in 0..36 {
                    rig.wait(1);
                    if i % 3 == 0 {
                        frames.push(rig.grab(0.0, 0.18));
                    }
                }
                sheet(&frames, 6, &format!("{dir}/fan-phone-{name}{suffix}.png"))?;
                rig.settle(2.0);
                save(&rig, &format!("fan-phone-{name}-open"))?;
                println!("{name}: {} points tall, open {}", h, rig.app.screens.home.dock_open());
            }
            Ok(())
        }
        "plus-close" => {
            // The + while the fan closes, every frame at 120 Hz, close up.
            let mut rig = rig_at(Route::Home, dark, size)?;
            let plus = vec2(176.0, 848.0);
            let step = |rig: &mut Rig| rig.host.step(&mut rig.app, 1.0 / 120.0, &[]);
            let zoom = |rig: &Rig| {
                let f = rig.grab(780.0, 1.0);
                image::imageops::crop_imm(&f, 120, 0, 280, f.height()).to_image()
            };
            rig.click(plus);
            rig.settle(2.0);
            let mut frames = Vec::new();
            rig.click(plus);
            for i in 0..96 {
                step(&mut rig);
                if i % 2 == 0 {
                    frames.push(zoom(&rig));
                }
            }
            sheet(&frames, 8, &format!("{dir}/plus-close-120{suffix}.png"))?;
            Ok(())
        }
        // The desk's menu button pressed, held, let go and its menu opening,
        // at 120 Hz in each glass mode: how much the picture around the
        // button changes from frame to frame, to find frames where the motion
        // stops, and what each frame costs.
        "morph-press" => {
            let button = vec2(376.0, 33.0);
            for tag in ["plain", "legacy", "experimental"] {
                let mut app = crate::ArtefactApp::at(Route::Home);
                app.data.onboarded = true;
                app.data.home_shortcut = 0;
                if dark {
                    app.data.theme = crate::mock::ThemeChoice::Dark;
                }
                let mut rig = Rig::new(app, size)?;
                rig.host.ctx.theme.legacy_glass = tag == "legacy";
                rig.host.ctx.theme.experimental_glass = tag == "experimental";
                rig.step(&[Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))]);
                rig.settle(2.5);
                let zoom = |rig: &Rig| {
                    let f = rig.grab(0.0, 1.0);
                    image::imageops::crop_imm(&f, 480, 0, 344, 420).to_image()
                };
                let fast = 1.0 / 120.0;
                let mut frames = Vec::new();
                let mut last = zoom(&rig);
                println!("{tag}: frame phase motion ui_ms encode_ms");
                for i in 0..48 {
                    let events: Vec<Event> = match i {
                        0 => vec![Event::Touch(true), Event::PointerMoved(button), Event::PointerDown],
                        12 => vec![Event::PointerUp],
                        _ => vec![],
                    };
                    rig.host.step(&mut rig.app, fast, &events);
                    let now = zoom(&rig);
                    let diff: u64 = now.as_raw().iter().zip(last.as_raw()).map(|(a, b)| a.abs_diff(*b) as u64).sum();
                    let motion = diff as f64 / now.as_raw().len() as f64;
                    let phase = if i < 12 { "held" } else { "open" };
                    let info = rig.host.info.last;
                    println!("{tag}: {i:2} {phase} {motion:6.3} {:5.2} {:5.2}", info.ui_ms, info.encode_ms);
                    if i >= 8 && i < 32 {
                        frames.push(now.clone());
                    }
                    last = now;
                }
                sheet(&frames, 8, &format!("{dir}/morph-press-{tag}{suffix}.png"))?;
            }
            Ok(())
        }
        "menu-dots" => {
            // The four dots while the desk's menu opens and closes, 60 Hz.
            let mut rig = rig_at(Route::Home, dark, size)?;
            let button = vec2(376.0, 33.0);
            let zoom = |rig: &Rig| {
                let f = rig.grab(0.0, 1.0);
                image::imageops::crop_imm(&f, 560, 0, 264, 340).to_image()
            };
            let mut frames = Vec::new();
            rig.click(button);
            for _ in 0..16 {
                rig.wait(1);
                frames.push(zoom(&rig));
            }
            rig.settle(2.0);
            rig.key(Key::Escape);
            for _ in 0..16 {
                rig.wait(1);
                frames.push(zoom(&rig));
            }
            sheet(&frames, 8, &format!("{dir}/menu-dots{suffix}.png"))?;
            Ok(())
        }
        "chips-row" => {
            // The Home chip row: at rest, a fling sideways, and a new choice.
            let mut rig = rig_at(Route::Home, dark, size)?;
            rig.step(&[Event::Touch(true)]);
            let y = 180.0;
            let strip = |rig: &Rig| {
                let f = rig.grab(0.0, 0.6);
                image::imageops::crop_imm(&f, 0, (y * 0.6 * 2.0 - 40.0) as u32, f.width(), 100).to_image()
            };
            let mut frames = vec![strip(&rig)];
            rig.press(vec2(300.0, y));
            for i in 1..=14 {
                rig.move_to(vec2(300.0 - 18.0 * i as f32, y));
                frames.push(strip(&rig));
            }
            rig.release();
            for _ in 0..14 {
                rig.wait(2);
                frames.push(strip(&rig));
            }
            rig.settle(2.0);
            frames.push(strip(&rig));
            rig.click(vec2(60.0, y));
            for _ in 0..12 {
                rig.wait(2);
                frames.push(strip(&rig));
            }
            rig.settle(2.0);
            frames.push(strip(&rig));
            sheet(&frames, 4, &format!("{dir}/chips-row{suffix}.png"))?;
            Ok(())
        }
        "dots-slide" => {
            // The top strip while Home slides to Thoughts and back, and while
            // the menu opens and closes: one set of dots, always.
            let mut rig = rig_at(Route::Home, dark, size)?;
            let strip = |rig: &Rig| {
                let f = rig.grab(0.0, 0.5);
                image::imageops::crop_imm(&f, 0, 0, f.width(), 110).to_image()
            };
            let mut frames = Vec::new();
            rig.app.nav.push(Route::Thoughts);
            for _ in 0..28 {
                rig.wait(1);
                frames.push(strip(&rig));
            }
            rig.settle(1.0);
            rig.app.nav.back();
            for _ in 0..28 {
                rig.wait(1);
                frames.push(strip(&rig));
            }
            rig.settle(1.0);
            rig.app.nav.push(Route::Thoughts);
            rig.settle(1.5);
            rig.click(vec2(376.0, 33.0));
            for _ in 0..20 {
                rig.wait(1);
                frames.push(strip(&rig));
            }
            rig.settle(1.0);
            rig.key(Key::Escape);
            for _ in 0..20 {
                rig.wait(1);
                frames.push(strip(&rig));
            }
            sheet(&frames, 8, &format!("{dir}/dots-slide{suffix}.png"))?;
            Ok(())
        }
        "dock-tap" => {
            // A finger's tap: down for several frames, a little jitter.
            let mut rig = rig_at(Route::Home, dark, size)?;
            rig.step(&[Event::Touch(true)]);
            let plus = vec2(176.0, 848.0);
            for round in 0..3 {
                rig.move_to(plus);
                rig.step(&[Event::PointerDown]);
                rig.wait(4);
                rig.move_to(plus + vec2(1.5, -1.0));
                rig.step(&[Event::PointerUp]);
                rig.wait(40);
                println!("round {round}: open {}", rig.app.screens.home.dock_open());
            }
            Ok(())
        }
        "dock-cost" => {
            // What each frame of the fan costs.
            let mut rig = rig_at(Route::Home, dark, size)?;
            let plus = vec2(176.0, 848.0);
            let line = |rig: &Rig, tag: &str, i: usize| {
                let g = rig.host.info.gpu;
                println!(
                    "{tag} {i:>2}: ui {:.2} ms, encode {:.2} ms, gpu {} ms, {} glass, {} passes, {} shapes, {} kpx redrawn, {} kpx captured",
                    rig.host.info.ui_ms,
                    rig.host.info.encode_ms,
                    g.gpu_ms.map_or("n/a".to_string(), |ms| format!("{ms:.2}")),
                    g.glasses,
                    g.passes,
                    g.shapes,
                    g.redrawn_px / 1000,
                    g.captured_px / 1000
                );
            };
            rig.wait(3);
            line(&rig, "idle ", 0);
            rig.click(plus);
            for i in 0..24 {
                rig.wait(1);
                if i % 2 == 0 {
                    line(&rig, "open ", i);
                }
            }
            rig.settle(2.0);
            line(&rig, "rest ", 0);
            rig.click(plus);
            for i in 0..24 {
                rig.wait(1);
                if i % 2 == 0 {
                    line(&rig, "close", i);
                }
            }
            Ok(())
        }
        "dock-rec-frames" => {
            let mut rig = rig_at(Route::Home, dark, size)?;
            let mut frames = Vec::new();
            rig.click(vec2(236.0, 848.0));
            for _ in 0..24 {
                rig.wait(1);
                frames.push(rig.grab(700.0, 0.4));
            }
            sheet(&frames, 6, &format!("{dir}/dock-rec-frames{suffix}.png"))?;
            rig.settle(1.0);
            frames.clear();
            rig.click(vec2(67.0, 848.0));
            for _ in 0..24 {
                rig.wait(1);
                frames.push(rig.grab(700.0, 0.4));
            }
            sheet(&frames, 6, &format!("{dir}/dock-rec-close-frames{suffix}.png"))?;
            // With Notes hidden the fan offers what is left.
            rig.settle(1.0);
            rig.app.data.hidden_categories.push(crate::mock::Category::Notes);
            rig.click(vec2(176.0, 848.0));
            rig.settle(2.0);
            save(&rig, "dock-notes-hidden")?;
            Ok(())
        }
        "dock" => {
            let mut rig = rig_at(Route::Home, dark, size)?;
            save(&rig, "dock-idle")?;
            rig.click(vec2(176.0, 848.0));
            rig.wait(5);
            save(&rig, "dock-fan-5")?;
            rig.wait(8);
            save(&rig, "dock-fan-13")?;
            rig.settle(2.0);
            // Choose "Mind map".
            rig.click(vec2(206.0, 527.0));
            rig.settle(2.0);
            println!("route after the fan: {:?}", rig.app.nav.current());
            rig.app.nav.back();
            rig.settle(2.0);
            rig.click(vec2(236.0, 848.0));
            rig.wait(8);
            save(&rig, "dock-rec-8")?;
            rig.wait(12);
            save(&rig, "dock-rec-20")?;
            Ok(())
        }
        "home-docmenu" => {
            use crate::mock::Category;
            let mut rig = rig_at(Route::Home, dark, size)?;
            rig.app.screens.home.filter = Category::Pdfs;
            rig.settle(2.0);
            // Hold a document card: the file menu of the Files screen.
            rig.hold(vec2(300.0, 500.0), 40);
            rig.wait(60);
            save(&rig, "home-docmenu")?;
            rig.release();
            rig.settle(1.0);
            // The Recent card opens Files on its Recent tab.
            rig.app.screens.home.filter = Category::All;
            rig.settle(2.0);
            rig.click(vec2(310.0, 300.0));
            rig.settle(2.0);
            println!("route after the Recent card: {:?}", rig.app.nav.current());
            save(&rig, "home-to-files")?;
            Ok(())
        }
        "home-empty" => {
            use crate::mock::Category;
            let mut rig = rig_at(Route::Home, dark, size)?;
            rig.app.data.notes.clear();
            rig.app.data.maps.clear();
            rig.app.screens.home.filter = Category::Notes;
            rig.settle(2.0);
            save(&rig, "home-empty")?;
            Ok(())
        }
        "home-shelves" => {
            use crate::mock::Category;
            let mut rig = rig_at(Route::Home, dark, size)?;
            for c in Category::ALL {
                rig.app.screens.home.filter = c;
                rig.app.screens.home.intro_start_now(rig.host.ctx.time);
                rig.settle(2.0);
                save(&rig, &format!("shelf-{}", c.chip().to_lowercase().replace('-', "")))?;
            }
            Ok(())
        }
        "home-chip-switch" => {
            // Every frame of a switch from All to Notes and on to To-Do,
            // for 0.6 s each: the title and the cards changing over.
            let mut rig = rig_at(Route::Home, dark, size)?;
            for (chip, at) in [("notes", vec2(130.0, 175.0)), ("todo", vec2(188.0, 175.0))] {
                rig.click(at);
                for i in 0..36 {
                    save(&rig, &format!("chip-{chip}-{i:02}"))?;
                    rig.step(&[]);
                }
                rig.settle(2.0);
                save(&rig, &format!("chip-{chip}-settled"))?;
            }
            Ok(())
        }
        "home-drag" => {
            let mut rig = rig_at(Route::Home, dark, size)?;
            // Lift the first card on the left, hold, then carry it right.
            let from = vec2(118.0, 410.0);
            rig.press(from);
            rig.wait(40);
            save(&rig, "home-longpress")?;
            rig.drag(from, vec2(300.0, 600.0), 30);
            save(&rig, "home-dragging")?;
            rig.wait(20);
            rig.release();
            rig.settle(2.0);
            save(&rig, "home-dropped")?;
            println!(
                "order after a drag from a row: {:?}",
                rig.app.data.desk_order.get(&crate::mock::Category::All)
            );
            Ok(())
        }
        // The scan camera in each appearance, light and dark (a desktop has
        // no camera: the frame is drawn): no page yet, pages taken, the
        // shutter held, 2× chosen, the ••• menu open and a page's wave.
        "scan-camera" => {
            let still = [Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))];
            for tag in ["plain", "legacy-surface", "legacy-clear", "experimental", "clean"] {
                for night in [false, true] {
                    let open = |pages: usize| -> Result<Rig, String> {
                        let mut rig = rig_at(Route::ToolScreen(ToolKind::Scan), night, size)?;
                        rig.host.ctx.set_insets([0.0, 36.0, 0.0, 24.0, 0.0]);
                        rig.host.ctx.theme.legacy_glass = tag.starts_with("legacy");
                        rig.host.ctx.theme.legacy_surface = if tag == "legacy-clear" { 0.0 } else { 0.3 };
                        rig.host.ctx.theme.experimental_glass = tag == "experimental";
                        rig.app.data.prefs.clean = tag == "clean";
                        rig.app.screens.tool_screens.scan_camera_demo(&mut rig.host.ctx, pages);
                        rig.step(&still);
                        rig.settle(1.5);
                        Ok(rig)
                    };
                    let name = |what: &str| format!("scan-{tag}-{}-{what}", if night { "dark" } else { "light" });
                    let rig = open(0)?;
                    save(&rig, &name("empty"))?;
                    let mut rig = open(3)?;
                    save(&rig, &name("pages"))?;
                    // The shutter held, then 2×, then the menu.
                    let shutter = vec2(206.0, 892.0 - 59.0 - 97.0);
                    rig.press(shutter);
                    rig.wait(20);
                    save(&rig, &name("held"))?;
                    rig.release();
                    rig.park_pointer();
                    rig.settle(1.0);
                    rig.click(vec2(206.0 + 38.0, shutter.y - 91.0));
                    rig.park_pointer();
                    rig.settle(1.0);
                    save(&rig, &name("zoom2"))?;
                    rig.click(vec2(412.0 - 46.0, 36.0 + 24.0));
                    rig.park_pointer();
                    rig.settle(1.5);
                    save(&rig, &name("menu"))?;
                    if tag == "plain" {
                        // A page taken: the wave leaves the shutter.
                        let mut rig = open(1)?;
                        rig.click(shutter);
                        rig.park_pointer();
                        let mut frames = Vec::new();
                        for _ in 0..8 {
                            rig.wait(6);
                            frames.push(rig.grab(0.0, 0.4));
                        }
                        sheet(&frames, 4, &format!("{dir}/{}.png", name("wave")))?;
                    }
                }
            }
            Ok(())
        }
        // The scan's review (a desktop begins with two drawn pages), then the
        // page swiped to the next and back: the strip of pages stays.
        "scan-review" => {
            let mut rig = rig_at(Route::ToolScreen(ToolKind::Scan), dark, size)?;
            rig.host.ctx.set_insets([0.0, 36.0, 0.0, 24.0, 0.0]);
            rig.step(&[Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))]);
            rig.settle(1.0);
            save(&rig, "scan-review")?;
            let mid = rig.host.ctx.screen.center() - vec2(0.0, 80.0);
            rig.press(mid);
            rig.drag(mid, mid - vec2(160.0, 0.0), 8);
            rig.release();
            rig.park_pointer();
            rig.settle(1.0);
            save(&rig, "scan-review-swiped")?;
            rig.press(mid);
            rig.drag(mid, mid + vec2(160.0, 0.0), 8);
            rig.release();
            rig.park_pointer();
            rig.settle(1.0);
            save(&rig, "scan-review-swiped-back")?;
            Ok(())
        }
        other => Err(format!("no scenario named {other}")),
    }
}

/// `--capture`: renders the routes to PNGs in `dir`.
pub fn run(dir: &str, opts: &Options) -> Result<(), String> {
    crate::voice::disable();
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let size = opts.size.unwrap_or(PHONE);
    let routes: Vec<(String, Route)> = match &opts.route {
        Some(name) => {
            vec![(name.clone(), route_named(name).ok_or_else(|| format!("no route named {name}"))?)]
        }
        None => ALL.iter().map(|(n, r)| (n.to_string(), *r)).collect(),
    };
    for (name, route) in routes {
        let rig = rig_at(route, opts.dark, size)?;
        let suffix = if opts.dark { "-dark" } else { "" };
        let path = format!("{dir}/{name}{suffix}.png");
        rig.save(&path)?;
        println!("{path}  ({})", rig.host.describe());
    }
    Ok(())
}
