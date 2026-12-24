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

/// The skies made so far, and the one being faded to.
pub struct Wallpaper {
    images: HashMap<(Mood, bool), ImageId>,
    shown: Option<(Mood, bool)>,
    previous: Option<(Mood, bool)>,
    blend: Spring,
    /// The fade followed a page move in the last frame.
    synced: bool,
}

impl Default for Wallpaper {
    fn default() -> Self {
        Self::new()
    }
}

impl Wallpaper {
    pub fn new() -> Self {
        Self { images: HashMap::new(), shown: None, previous: None, blend: Spring::new(1.0), synced: false }
    }

    fn image(&mut self, ctx: &mut Context, key: (Mood, bool)) -> ImageId {
        *self.images.entry(key).or_insert_with(|| {
            let (w, h) = (96, 192);
            ctx.add_image(w, h, render(key.0, key.1, w, h))
        })
    }

    /// Where the sky is drawn: a little larger than the window, so glass at
    /// the edge has something to bend.
    fn rect(ctx: &Context) -> Rect {
        Rect { min: ctx.screen.min - vec2(64.0, 64.0), max: ctx.screen.max + vec2(64.0, 64.0) }
    }

    /// The sky of `mood` and where it is drawn, for the glass of a page that
    /// moves to read (`Context::cached_layer_over`).
    pub fn backdrop(&mut self, ctx: &mut Context, mood: Mood) -> (ImageId, Rect) {
        let key = (mood, ctx.theme.dark);
        (self.image(ctx, key), Self::rect(ctx))
    }

    /// Draws the sky of `mood` behind everything, covering the window. While
    /// a page moves, `moving` is how far, 0 to 1: the sky fades to the new
    /// one with the page, so it is the new one when the page comes to rest.
    pub fn draw(&mut self, ctx: &mut Context, mood: Mood, moving: Option<f32>) {
        let key = (mood, ctx.theme.dark);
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
