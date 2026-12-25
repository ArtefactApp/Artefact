//! The soft sky behind every screen: a gradient with a few light blooms,
//! drawn once on the CPU at a small size and stretched over the window, so
//! the glass in front has something to bend. Its mood follows the route.

use std::collections::HashMap;

use rust_glass::prelude::*;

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
            Route::Thoughts => Mood::Thoughts,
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

/// Liquid's pixels: a teal to indigo slope with a pale bloom and a pink one.
fn liquid(dark: bool, w: u32, h: u32) -> Vec<u8> {
    let (a, b) = if dark { (hex(0x0E3B4A), hex(0x1B1F5C)) } else { (hex(0x5BC8D8), hex(0x4B4FC0)) };
    let blooms = [(0.2, 0.3, 0.8, [1.0, 1.0, 1.0], 0.35), (0.85, 0.7, 0.9, hex(0xFF5C93), 0.35)];
    let mut out = vec![255u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let (fx, fy) = (x as f32 / w as f32, y as f32 / h as f32);
            let mut c = mix(a, b, (fy * 0.8 + fx * 0.2).clamp(0.0, 1.0));
            for (bx, by, r, col, s) in blooms {
                let d = (((fx - bx) as f32).powi(2) + (((fy - by) as f32) * h as f32 / w as f32).powi(2)).sqrt() / (r * 0.6);
                let k = (1.0 - d).max(0.0);
                c = mix(c, col, k * k * (3.0 - 2.0 * k) * s * if dark { 0.5 } else { 1.0 });
            }
            let i = ((y * w + x) * 4) as usize;
            for k in 0..3 {
                out[i + k] = (c[k].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            }
        }
    }
    out
}

/// The skies made so far, and the one being faded to.
pub struct Wallpaper {
    images: HashMap<Key, ImageId>,
    shown: Option<Key>,
    previous: Option<Key>,
    /// What the desk wears: the sky, Clean's flat canvas or the owner's picture.
    look: Look,
    /// The owner's picture, read from the data folder (name, width, height, pixels).
    picture: Option<(String, u32, u32, Vec<u8>)>,
    blend: Spring,
    /// The fade followed a page move in the last frame.
    synced: bool,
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
            look: Look::Sky,
            picture: None,
            blend: Spring::new(1.0),
            synced: false,
        }
    }

    /// Chooses what is behind the app: `clean` wins; then the `picture` (a file name in `dir`) when
    /// `gallery`; else the sky. A missing or unreadable picture leaves the sky.
    pub fn set_look(&mut self, clean: bool, gallery: bool, picture: Option<&str>, dir: Option<&std::path::Path>) {
        let liquid = picture == Some("@liquid");
        let picture = picture.filter(|p| *p != "@liquid");
        let want = picture.filter(|_| gallery && !clean);
        // The file name and when it was written: a new picture under the same name is read again.
        let stamp = want.map(|n| {
            let t = dir
                .and_then(|d| std::fs::metadata(d.join(n)).ok())
                .and_then(|m| m.modified().ok())
                .and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_millis());
            format!("{n}@{t}")
        });
        match (want, stamp) {
            (Some(_), Some(stamp)) if self.picture.as_ref().is_none_or(|p| p.0 != stamp) => {
                self.picture = dir.and_then(|d| image::open(d.join(name)).ok()).map(|img| {
                    // At most 720 on the long side, enough behind glass.
                    let img = if img.width().max(img.height()) > 720 {
                        img.resize(720, 720, image::imageops::FilterType::Triangle)
                    } else {
                        img
                    };
                    let rgba = img.to_rgba8();
                    (stamp.clone(), rgba.width(), rgba.height(), rgba.into_raw())
                });
                self.images.retain(|k, _| k.2 != Look::Picture);
            }
            (None, _) => self.picture = None,
            _ => {}
        }
        self.look = if clean {
            Look::Clean
        } else if liquid {
            Look::Liquid
        } else if want.is_some() && self.picture.is_some() {
            Look::Picture
        } else {
            Look::Sky
        };
    }

    /// The cache key: the flat and picture looks are one image for every page.
    fn key(&self, mood: Mood, dark: bool) -> Key {
        match self.look {
            Look::Sky => (mood, dark, Look::Sky),
            look => (Mood::Desk, dark, look),
        }
    }

    fn image(&mut self, ctx: &mut Context, key: Key) -> ImageId {
        if let Some(i) = self.images.get(&key) {
            return *i;
        }
        let id = match key.2 {
            Look::Clean => {
                let c = if key.1 { [0x11, 0x14, 0x18, 255] } else { [0xF2, 0xF4, 0xF7, 255] };
                ctx.add_image(2, 2, c.repeat(4))
            }
            Look::Liquid => {
                let (w, h) = (96u32, 192u32);
                ctx.add_image(w, h, liquid(key.1, w, h))
            }
            Look::Picture if self.picture.is_some() => {
                let (_, w, h, px) = self.picture.as_ref().unwrap();
                // Cropped to the window's shape (cover), darker at night.
                let want = ctx.screen.width() / ctx.screen.height().max(1.0);
                let (cw, ch) = if (*w as f32 / *h as f32) > want {
                    (((*h as f32) * want) as u32, *h)
                } else {
                    (*w, ((*w as f32) / want) as u32)
                };
                let (x0, y0) = ((*w - cw.min(*w)) / 2, (*h - ch.min(*h)) / 2);
                let mut out = Vec::with_capacity((cw * ch * 4) as usize);
                let k = if key.1 { 0.55 } else { 1.0 };
                for y in 0..ch.min(*h) {
                    for x in 0..cw.min(*w) {
                        let i = (((y0 + y) * *w + x0 + x) * 4) as usize;
                        out.extend_from_slice(&[(px[i] as f32 * k) as u8, (px[i + 1] as f32 * k) as u8, (px[i + 2] as f32 * k) as u8, 255]);
                    }
                }
                ctx.add_image(cw.min(*w), ch.min(*h), out)
            }
            _ => {
                let (w, h) = (96, 192);
                ctx.add_image(w, h, render(key.0, key.1, w, h))
            }
        };
        self.images.insert(key, id);
        id
    }

    /// Where the sky is drawn: a little larger than the window, so glass at
    /// the edge has something to bend.
    fn rect(ctx: &Context) -> Rect {
        Rect { min: ctx.screen.min - vec2(64.0, 64.0), max: ctx.screen.max + vec2(64.0, 64.0) }
    }

    /// The sky of `mood` and where it is drawn, for the glass of a page that
    /// moves to read (`Context::cached_layer_over`).
    pub fn backdrop(&mut self, ctx: &mut Context, mood: Mood) -> (ImageId, Rect) {
        let key = self.key(mood, ctx.theme.dark);
        (self.image(ctx, key), Self::rect(ctx))
    }

    /// Draws the sky of `mood` behind everything, covering the window. While
    /// a page moves, `moving` is how far, 0 to 1: the sky fades to the new
    /// one with the page, so it is the new one when the page comes to rest.
    pub fn draw(&mut self, ctx: &mut Context, mood: Mood, moving: Option<f32>) {
        let key = self.key(mood, ctx.theme.dark);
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
        let rect = Self::rect(ctx);
        let whole = rect_unit();
        if t < 0.999
            && let Some(prev) = self.previous
        {
            let image = self.image(ctx, prev);
            ctx.background().image(rect, 0.0, image, whole, Color::WHITE);
        }
        let image = self.image(ctx, key);
        let tint = if t < 0.999 && self.previous.is_some() { Color::WHITE.alpha(t) } else { Color::WHITE };
        ctx.background().image(rect, 0.0, image, whole, tint);
    }
}

fn rect_unit() -> Rect {
    rust_glass::rect(0.0, 0.0, 1.0, 1.0)
}
