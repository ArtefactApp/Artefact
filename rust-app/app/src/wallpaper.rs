//! The soft sky behind every screen: a gradient with a few light blooms,
//! drawn once on the CPU at a small size and stretched over the window, so
//! the glass in front has something to bend. Its mood follows the route.
//! Settings can swap the sky for Liquid (the old ClearPDF's picture), for a
//! picture from the gallery, or for the Clean look's one flat colour.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rust_glass::prelude::*;

use crate::screens::settings::Wallpaper as Kind;
use crate::shell::Route;

/// Which sky to paint.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mood {
    Desk,
    Today,
    Thoughts,
    Files,
    Tools,
    Settings,
    Note,
    Welcome,
}

impl Mood {
    pub fn of(route: Route) -> Mood {
        match route {
            Route::Home | Route::Folder(_) => Mood::Desk,
            Route::Today => Mood::Today,
            Route::Thoughts | Route::SavedLinks => Mood::Thoughts,
            Route::Files => Mood::Files,
            Route::Tools => Mood::Tools,
            Route::Settings | Route::GlassAndMotion => Mood::Settings,
            Route::Note(_) | Route::Todo(_) | Route::MindMap(_) => Mood::Note,
            Route::Onboarding => Mood::Welcome,
            _ => Mood::Tools,
        }
    }
}

type V3 = [f32; 3];

fn hex(v: u32) -> V3 {
    [((v >> 16) & 255) as f32 / 255.0, ((v >> 8) & 255) as f32 / 255.0, (v & 255) as f32 / 255.0]
}

fn mix(a: V3, b: V3, t: f32) -> V3 {
    let t = t.clamp(0.0, 1.0);
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn ramp(stops: &[(f32, V3)], y: f32) -> V3 {
    if y <= stops[0].0 {
        return stops[0].1;
    }
    for w in stops.windows(2) {
        if y <= w[1].0 {
            return mix(w[0].1, w[1].1, (y - w[0].0) / (w[1].0 - w[0].0));
        }
    }
    stops[stops.len() - 1].1
}

/// A bloom: center in 0..1 of the picture, radius as a fraction of the width.
struct Bloom {
    x: f32,
    y: f32,
    r: f32,
    color: V3,
    strength: f32,
}

fn sky(mood: Mood, dark: bool) -> (Vec<(f32, V3)>, Vec<Bloom>) {
    let b = |x, y, r, c: u32, strength| Bloom { x, y, r, color: hex(c), strength };
    if dark {
        let base = |a: u32, c: u32, d: u32| vec![(0.0, hex(a)), (0.55, hex(c)), (1.0, hex(d))];
        return match mood {
            Mood::Desk | Mood::Today => (
                base(0x0C1A2E, 0x15283F, 0x0A1424),
                vec![
                    b(0.15, 0.50, 0.7, 0x2B6CB0, 0.40),
                    b(0.95, 0.62, 0.55, 0x8A3A66, 0.40),
                    b(0.6, 0.15, 0.6, 0x1D4E89, 0.30),
                ],
            ),
            Mood::Thoughts => (
                base(0x1A1030, 0x2A1A4A, 0x120A24),
                vec![b(0.2, 0.3, 0.7, 0x6A3FB5, 0.45), b(0.9, 0.7, 0.6, 0xB5407F, 0.35)],
            ),
            _ => (
                base(0x0E1822, 0x17242F, 0x0B141C),
                vec![b(0.2, 0.4, 0.7, 0x2A5E8A, 0.35), b(0.9, 0.8, 0.6, 0x35507A, 0.3)],
            ),
        };
    }
    let base = |a: u32, c: u32, d: u32| vec![(0.0, hex(a)), (0.5, hex(c)), (1.0, hex(d))];
    match mood {
        Mood::Desk => (
            base(0x8FB0CF, 0xB9D1EA, 0xA6BEDD),
            vec![
                b(0.12, 0.50, 0.75, 0xD6E8FF, 0.85),
                b(1.0, 0.62, 0.45, 0xF2B3C0, 0.80),
                b(0.55, 0.10, 0.6, 0x7FA3C8, 0.5),
            ],
        ),
        Mood::Today => (
            base(0x9DB7D8, 0xC6D8EE, 0xE3C3D0),
            vec![b(0.15, 0.30, 0.7, 0xE8F1FF, 0.8), b(0.95, 0.75, 0.6, 0xF6B8C6, 0.8)],
        ),
        Mood::Thoughts => (
            base(0xA9A3D6, 0xD3C3E8, 0xF0C4D6),
            vec![b(0.2, 0.25, 0.7, 0xC8C0F2, 0.8), b(0.9, 0.8, 0.6, 0xFFC9D8, 0.8)],
        ),
        Mood::Files => (
            base(0xA9BFD8, 0xD2DFEC, 0xB9CBE0),
            vec![b(0.8, 0.2, 0.7, 0xF3E7B8, 0.55), b(0.1, 0.8, 0.6, 0xC4DAF4, 0.7)],
        ),
        Mood::Tools => (
            base(0x9CB6D3, 0xC4D6EA, 0xB0C5DE),
            vec![b(0.2, 0.3, 0.65, 0xDDEBFF, 0.8), b(0.9, 0.85, 0.55, 0xD9C8F0, 0.6)],
        ),
        Mood::Settings => (base(0xB5C4D6, 0xD6DFEA, 0xC3CFDD), vec![b(0.5, 0.2, 0.7, 0xEEF3FA, 0.7)]),
        Mood::Note => (
            base(0xB7C7DB, 0xDCE5F0, 0xC8D4E2),
            vec![b(0.3, 0.3, 0.7, 0xF5F8FC, 0.7), b(0.9, 0.9, 0.5, 0xF0D9E2, 0.5)],
        ),
        Mood::Welcome => (
            base(0x93B4D8, 0xC3D8F0, 0xE6C9D8),
            vec![b(0.5, 0.35, 0.8, 0xFFFFFF, 0.55), b(0.1, 0.9, 0.6, 0xF7C6D4, 0.7)],
        ),
    }
}

/// RGBA pixels of a sky `w` by `h`.
fn render(mood: Mood, dark: bool, w: u32, h: u32) -> Vec<u8> {
    let (stops, blooms) = sky(mood, dark);
    let mut out = vec![255u8; (w * h * 4) as usize];
    for y in 0..h {
        let fy = y as f32 / h as f32;
        let base = ramp(&stops, fy);
        for x in 0..w {
            let fx = x as f32 / w as f32;
            let mut c = base;
            for bl in &blooms {
                // The radius is a fraction of the width, so blooms stay round.
                let dx = fx - bl.x;
                let dy = (fy - bl.y) * h as f32 / w as f32;
                let d = (dx * dx + dy * dy).sqrt() / bl.r;
                let k = (1.0 - d).max(0.0);
                c = mix(c, bl.color, k * k * (3.0 - 2.0 * k) * bl.strength);
            }
            let i = ((y * w + x) * 4) as usize;
            for k in 0..3 {
                out[i + k] = (c[k].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            }
        }
    }
    out
}

/// What is behind the app: a sky of a mood, Liquid, the gallery picture or
/// the Clean look's flat colour (each also by light and dark).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Sky {
    Mood(Mood, bool),
    Clean(bool),
    Liquid(bool),
    Gallery,
}

const LIQUID_LIGHT: &[u8] = include_bytes!("../assets/wallpaper_liquid_light.jpg");
const LIQUID_DARK: &[u8] = include_bytes!("../assets/wallpaper_liquid_dark.jpg");

/// A picture made for the wallpaper, and its size (0 for a flat colour).
struct Picture {
    id: ImageId,
    size: Vec2,
}

/// The skies made so far, and the one being faded to.
pub struct Wallpaper {
    images: HashMap<Sky, Picture>,
    shown: Option<Sky>,
    previous: Option<Sky>,
    blend: Spring,
    /// The fade followed a page move in the last frame.
    synced: bool,
    kind: Kind,
    clean: bool,
    /// The gallery picture's file, when one is set, and how bright it is.
    gallery: Option<PathBuf>,
    gallery_loaded: Option<PathBuf>,
    brightness: f32,
}

/// The shade the gallery picture takes under the dark theme's white words:
/// as much as brings its bright parts down to where white reads, none for a
/// picture dark enough already (Kotlin `GlassSettings.customShade`).
pub fn shade(brightness: f32) -> f32 {
    if brightness <= 0.34 { 0.0 } else { (1.0 - 0.34 / brightness).clamp(0.0, 0.62) }
}

/// How bright the bright parts of an RGBA picture are: the luminance three
/// quarters of the way up its sorted samples.
fn brightness_of(w: u32, h: u32, rgba: &[u8]) -> f32 {
    let step = ((w * h) as usize / 4096).max(1);
    let mut l: Vec<f32> = rgba
        .chunks_exact(4)
        .step_by(step)
        .map(|p| (0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32) / 255.0)
        .collect();
    if l.is_empty() {
        return 0.0;
    }
    l.sort_by(|a, b| a.total_cmp(b));
    l[l.len() * 3 / 4]
}

/// The Liquid wallpaper as a small RGBA picture (for the Settings tile).
pub fn liquid_thumb(dark: bool) -> Option<(u32, u32, Vec<u8>)> {
    let img = image::load_from_memory(if dark { LIQUID_DARK } else { LIQUID_LIGHT }).ok()?;
    let img = img.resize(240, 400, image::imageops::FilterType::Triangle).to_rgba8();
    Some((img.width(), img.height(), img.into_raw()))
}

/// A picture file as a small RGBA picture (for the Settings tile).
pub fn file_thumb(path: &Path) -> Option<(u32, u32, Vec<u8>)> {
    let img = image::open(path).ok()?.resize(240, 400, image::imageops::FilterType::Triangle).to_rgba8();
    Some((img.width(), img.height(), img.into_raw()))
}

/// Decodes a picture file to RGBA, at most 1600 points on its long side.
fn decode(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut img = image::load_from_memory(bytes).ok()?;
    if img.width().max(img.height()) > 1600 {
        img = img.resize(1600, 1600, image::imageops::FilterType::Triangle);
    }
    let rgba = img.to_rgba8();
    Some((rgba.width(), rgba.height(), rgba.into_raw()))
}

/// Saves a picture (RGBA) as the gallery wallpaper in `dir`, upright and at
/// most 1600 points on its long side. Returns the file's name.
pub fn save_gallery(dir: &Path, w: u32, h: u32, rgba: Vec<u8>) -> Option<String> {
    let mut img = image::DynamicImage::ImageRgba8(image::RgbaImage::from_raw(w, h, rgba)?);
    if img.width().max(img.height()) > 1600 {
        img = img.resize(1600, 1600, image::imageops::FilterType::Triangle);
    }
    // A new name each time, so a new picture is read again; the old one goes.
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let name = format!("wallpaper-{stamp}.jpg");
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.flatten() {
            if e.file_name().to_string_lossy().starts_with("wallpaper-") {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    let rgb = img.to_rgb8();
    let file = std::fs::File::create(dir.join(&name)).ok()?;
    let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(std::io::BufWriter::new(file), 90);
    rgb.write_with_encoder(enc).ok()?;
    Some(name)
}

/// What sits behind the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Look {
    #[default]
    Sky,
    /// Clean appearance: one flat canvas colour, as the Kotlin app's Clean theme.
    Clean,
    /// Liquid: teal and indigo with pink light.
    Liquid,
    /// The picture chosen in Settings (Gallery).
    Picture,
}

type Key = (Mood, bool, Look);

impl Default for Wallpaper {
    fn default() -> Self {
        Self::new()
    }
}

impl Wallpaper {
    pub fn new() -> Self {
        Self {
            images: HashMap::new(),
            shown: None,
            previous: None,
            blend: Spring::new(1.0),
            synced: false,
            kind: Kind::Aurora,
            clean: false,
            gallery: None,
            gallery_loaded: None,
            brightness: 0.0,
        }
    }

    /// What Settings chose: the kind of wallpaper, the Clean look, and the
    /// gallery picture's file (in `dir`) when one was picked.
    pub fn choose(&mut self, kind: Kind, clean: bool, gallery: Option<PathBuf>) {
        self.kind = kind;
        self.clean = clean;
        self.gallery = gallery;
    }

    /// Reads the gallery picture when it changed. A file that cannot be read
    /// leaves the sky as Aurora (Kotlin does the same).
    fn load_gallery(&mut self, ctx: &mut Context) {
        if self.gallery == self.gallery_loaded {
            return;
        }
        self.gallery_loaded = self.gallery.clone();
        if let Some(old) = self.images.remove(&Sky::Gallery) {
            ctx.remove_image(old.id);
        }
        let Some(path) = &self.gallery else { return };
        let Some((w, h, rgba)) = std::fs::read(path).ok().and_then(|b| decode(&b)) else { return };
        self.brightness = brightness_of(w, h, &rgba);
        let id = ctx.add_image(w, h, rgba);
        self.images.insert(Sky::Gallery, Picture { id, size: vec2(w as f32, h as f32) });
    }

    /// The sky for `mood` in the chosen wallpaper.
    fn sky(&self, mood: Mood, dark: bool) -> Sky {
        if self.clean {
            return Sky::Clean(dark);
        }
        match self.kind {
            Kind::Aurora => Sky::Mood(mood, dark),
            Kind::Liquid => Sky::Liquid(dark),
            Kind::Gallery if self.images.contains_key(&Sky::Gallery) => Sky::Gallery,
            Kind::Gallery => Sky::Mood(mood, dark),
        }
    }

    fn image(&mut self, ctx: &mut Context, key: Sky) -> (ImageId, Rect) {
        if !self.images.contains_key(&key) {
            let made = match key {
                Sky::Mood(mood, dark) => {
                    let (w, h) = (96, 192);
                    Picture { id: ctx.add_image(w, h, render(mood, dark, w, h)), size: vec2(w as f32, h as f32) }
                }
                Sky::Clean(dark) => {
                    let c = if dark { [0x11, 0x14, 0x18, 255] } else { [0xF2, 0xF4, 0xF7, 255] };
                    Picture { id: ctx.add_image(2, 2, c.repeat(4)), size: vec2(0.0, 0.0) }
                }
                Sky::Liquid(dark) => {
                    let bytes = if dark { LIQUID_DARK } else { LIQUID_LIGHT };
                    let (w, h, rgba) = decode(bytes).unwrap_or((1, 1, vec![128, 128, 140, 255]));
                    Picture { id: ctx.add_image(w, h, rgba), size: vec2(w as f32, h as f32) }
                }
                Sky::Gallery => Picture { id: ctx.add_image(1, 1, vec![128, 128, 128, 255]), size: Vec2::ZERO },
            };
            self.images.insert(key, made);
        }
        let pic = &self.images[&key];
        (pic.id, Self::cover(ctx, key, pic.size))
    }

    /// Where a sky is drawn: the pictures fill the window cropped (Kotlin
    /// `ContentScale.Crop`); the soft skies a little larger than the window,
    /// so glass at the edge has something to bend.
    fn cover(ctx: &Context, key: Sky, size: Vec2) -> Rect {
        if matches!(key, Sky::Liquid(_) | Sky::Gallery) && size.x > 0.0 && size.y > 0.0 {
            let s = ctx.screen;
            let k = (s.width() / size.x).max(s.height() / size.y);
            return Rect::from_center_size(s.center(), size * k);
        }
        Self::rect(ctx)
    }

    /// Where the sky is drawn: a little larger than the window, so glass at
    /// the edge has something to bend.
    fn rect(ctx: &Context) -> Rect {
        Rect { min: ctx.screen.min - vec2(64.0, 64.0), max: ctx.screen.max + vec2(64.0, 64.0) }
    }

    /// The sky of `mood` and where it is drawn, for the glass of a page that
    /// moves to read (`Context::cached_layer_over`).
    pub fn backdrop(&mut self, ctx: &mut Context, mood: Mood) -> (ImageId, Rect) {
        self.load_gallery(ctx);
        let key = self.sky(mood, ctx.theme.dark);
        self.image(ctx, key)
    }

    /// Draws the sky of `mood` behind everything, covering the window. While
    /// a page moves, `moving` is how far, 0 to 1: the sky fades to the new
    /// one with the page, so it is the new one when the page comes to rest.
    pub fn draw(&mut self, ctx: &mut Context, mood: Mood, moving: Option<f32>) {
        self.load_gallery(ctx);
        let key = self.sky(mood, ctx.theme.dark);
        if self.shown != Some(key) {
            self.previous = self.shown;
            self.shown = Some(key);
            self.blend.set(if self.previous.is_some() { 0.0 } else { 1.0 });
        }
        if let Some(p) = moving.filter(|_| self.blend.value < 0.999) {
            // With the page: every frame between is the page's own, drawn
            // only by compositing.
            self.blend.set(p.clamp(0.0, 1.0).max(self.blend.value));
            self.synced = true;
            ctx.request_repaint();
        } else if std::mem::take(&mut self.synced) {
            // The page came to rest: so does the sky, in the same frame.
            self.blend.set(1.0);
        } else if self.blend.step(1.0, Tuning::new(0.9, 1.0), ctx.dt) {
            ctx.request_repaint();
        }
        let t = self.blend.value.clamp(0.0, 1.0);
        let whole = rect_unit();
        if t < 0.999
            && let Some(prev) = self.previous
        {
            let (image, rect) = self.image(ctx, prev);
            ctx.background().image(rect, 0.0, image, whole, Color::WHITE);
        }
        let (image, rect) = self.image(ctx, key);
        let tint = if t < 0.999 && self.previous.is_some() { Color::WHITE.alpha(t) } else { Color::WHITE };
        ctx.background().image(rect, 0.0, image, whole, tint);
        // A bright picture under the dark theme's white words: shaded just enough to read.
        if key == Sky::Gallery && ctx.theme.dark {
            let s = shade(self.brightness);
            if s > 0.0 {
                let screen = ctx.screen.expand(64.0);
                ctx.background().fill(screen, 0.0, Color::BLACK.alpha(s * t));
            }
        }
    }
}

fn rect_unit() -> Rect {
    rust_glass::rect(0.0, 0.0, 1.0, 1.0)
}
