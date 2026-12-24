//! The Artefact bot: a small friendly mascot with a glossy body, a face and a
//! few moods. The 18 bodies are in [`super::mascot_bodies`].
//!
//! rust-glass cannot fill an arbitrary path with a gradient, so each bot is
//! drawn once on the CPU with `zeno` (the library's own path rasterizer) into
//! an image at the size it is shown, lit the way the Kotlin app lights it
//! (a key light top left, a shade at the belly, a faint rim), and uploaded.
//! The image is then moved and squashed per frame on rust-glass's springs: it
//! breathes, hops now and then (Happy) and jumps when tapped. A candidate to
//! move into the library.

use std::collections::HashMap;
use std::hash::Hash;

use rust_glass::motion::glass;
use rust_glass::prelude::*;
use zeno::{Cap, Fill, Join, Mask, Stroke, Transform};

use super::mascot_bodies::{BODIES, Body};

/// What the bot's face says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mood {
    /// Round eyes and a small smile.
    Idle,
    /// Smiling eyes, a grin and blushing cheeks, with sparkles.
    Happy,
    /// Round eyes and a flat sideways mouth.
    Thinking,
    /// Round eyes and a small open mouth.
    Working,
    /// Round eyes and a small round mouth.
    NeedsYou,
    /// Round eyes and a frown.
    Sad,
    /// Closed eyes and a small mouth.
    Sleeping,
}

/// Which part of the bot a picture holds: all of it, or one of the three layers
/// of a bot whose face moves (the body, the cheeks and mouth, the eyes).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Layer {
    All,
    Body,
    Face,
    Eyes,
}

/// Moods whose round eyes blink and whose face looks around.
fn lively(mood: Mood) -> bool {
    !matches!(mood, Mood::Happy | Mood::Sleeping)
}

/// A body by name, `flower` when there is none of that name.
pub fn body(name: &str) -> &'static Body {
    BODIES.iter().find(|b| b.name == name).unwrap_or(&BODIES[1])
}

fn index_of(name: &str) -> usize {
    BODIES.iter().position(|b| b.name == name).unwrap_or(1)
}

// ------------------------------------------------------------ painting

/// Pixels being painted: premultiplied colour and coverage, in 0 to 1.
struct Canvas {
    w: u32,
    h: u32,
    /// Pixels per unit of the 100 unit box.
    k: f32,
    px: Vec<[f32; 4]>,
}

type Rgb = [f32; 3];

fn hex(v: u32) -> Rgb {
    [((v >> 16) & 255) as f32 / 255.0, ((v >> 8) & 255) as f32 / 255.0, (v & 255) as f32 / 255.0]
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

impl Canvas {
    fn new(px: u32) -> Self {
        let n = px.max(8);
        Self { w: n, h: n, k: n as f32 / 100.0, px: vec![[0.0; 4]; (n * n) as usize] }
    }

    fn coverage(&self, path: &str, tf: Transform, stroke: Option<f32>) -> Vec<u8> {
        let mut buf = vec![0u8; (self.w * self.h) as usize];
        match stroke {
            Some(width) => {
                Mask::new(path)
                    .size(self.w, self.h)
                    .transform(Some(tf))
                    .style(Stroke::new(width).cap(Cap::Round).join(Join::Round))
                    .render_into(&mut buf, None);
            }
            None => {
                Mask::new(path)
                    .size(self.w, self.h)
                    .transform(Some(tf))
                    .style(Fill::NonZero)
                    .render_into(&mut buf, None);
            }
        }
        buf
    }

    /// The path in the 100 unit box.
    fn unit(&self) -> Transform {
        Transform::scale(self.k, self.k)
    }

    /// The path in face units: `scale` times the unit, centred on `at`.
    fn face(&self, at: (f32, f32), scale: f32) -> Transform {
        Transform::scale(self.k * scale, self.k * scale).then_translate(at.0 * self.k, at.1 * self.k)
    }

    /// Paints `colour(u, v)` over every pixel by `cov`. `u` and `v` are in units.
    fn paint(&mut self, cov: &[u8], colour: impl Fn(f32, f32) -> ([f32; 3], f32)) {
        for y in 0..self.h {
            for x in 0..self.w {
                let i = (y * self.w + x) as usize;
                let c = cov[i] as f32 / 255.0;
                if c <= 0.0 {
                    continue;
                }
                let (rgb, a) = colour((x as f32 + 0.5) / self.k, (y as f32 + 0.5) / self.k);
                let sa = c * a;
                let d = &mut self.px[i];
                for j in 0..3 {
                    d[j] = rgb[j] * sa + d[j] * (1.0 - sa);
                }
                d[3] = sa + d[3] * (1.0 - sa);
            }
        }
    }

    fn flat(&mut self, cov: &[u8], rgb: Rgb, alpha: f32) {
        self.paint(cov, |_, _| (rgb, alpha));
    }

    fn rgba(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.px.len() * 4);
        for p in &self.px {
            let a = p[3];
            let un = |v: f32| if a > 0.0 { (v / a).clamp(0.0, 1.0) } else { 0.0 };
            out.extend_from_slice(&[
                (un(p[0]) * 255.0 + 0.5) as u8,
                (un(p[1]) * 255.0 + 0.5) as u8,
                (un(p[2]) * 255.0 + 0.5) as u8,
                (a.clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
            ]);
        }
        out
    }
}

/// An ellipse as path data, centred on the origin.
fn ellipse(rx: f32, ry: f32) -> String {
    format!("M{} 0 A{rx} {ry} 0 1 0 {} 0 A{rx} {ry} 0 1 0 {} 0 Z", -rx, rx, -rx)
}

/// Draws a bot of `body` with `mood`, `px` pixels across.
fn render(body: &Body, mood: Mood, px: u32, layer: Layer) -> Vec<u8> {
    let with = |l: Layer| layer == Layer::All || layer == l;
    let mut c = Canvas::new(px);
    let base = hex(body.color);
    let unit = c.unit();

    if with(Layer::Body) {
        // Parts behind the body, a little darker.
        if let Some(parts) = body.parts {
            let cov = c.coverage(parts, unit, None);
            c.flat(&cov, mix(base, [0.0; 3], 0.18), 1.0);
        }
        // The body, lit from the top left and shaded at the belly.
        let cov = c.coverage(body.path, unit, None);
        c.flat(&cov, base, 1.0);
        c.paint(&cov, |u, v| {
            let d = ((u - 34.0).powi(2) + (v - 26.0).powi(2)).sqrt() / 52.0;
            ([1.0; 3], 0.42 * (1.0 - d).clamp(0.0, 1.0))
        });
        c.paint(&cov, |_, v| ([0.0; 3], 0.20 * ((v - 48.0) / 48.0).clamp(0.0, 1.0)));
        let rim = c.coverage(body.path, unit, Some(0.9));
        c.flat(&rim, [1.0; 3], 0.18);
    }

    // The face.
    let (fx, fy, fs) = body.face;
    let s = 0.58 * fs;
    let at = (fx, fy - 3.0);
    let luma = 0.299 * base[0] + 0.587 * base[1] + 0.114 * base[2];
    let dark_body = luma < 0.06;
    let ink = if dark_body { hex(0xF8F8FA) } else { hex(0x15161A) };
    let mouth_fill = if dark_body { hex(0x4A1A33) } else { ink };
    let blush = if mood == Mood::Happy { 0.9 } else { 0.6 };

    // Cheeks.
    for side in [-1.0f32, 1.0] {
        if !with(Layer::Face) {
            break;
        }
        let tf = c.face((at.0 + side * 19.0 * s, at.1 + 9.0 * s), s);
        let cov = c.coverage(&ellipse(4.4, 2.5), tf, None);
        c.flat(&cov, hex(0xFF7096), 0.85 * blush);
    }
    // Eyes.
    let (rx, ry) = (6.3, 8.6);
    for side in [-1.0f32, 1.0] {
        if !with(Layer::Eyes) {
            break;
        }
        let tf = c.face((at.0 + side * 12.5 * s, at.1), s);
        match mood {
            Mood::Happy => {
                let cov = c.coverage(
                    &format!("M{} {} Q0 {} {} {}", -0.95 * rx, 0.25 * ry, -1.05 * ry, 0.95 * rx, 0.25 * ry),
                    tf,
                    Some(4.2),
                );
                c.flat(&cov, ink, 1.0);
            }
            Mood::Sleeping => {
                let cov = c.coverage(
                    &format!("M{} {} Q0 {} {} {}", -0.95 * rx, -0.2 * ry, 0.9 * ry, 0.95 * rx, -0.2 * ry),
                    tf,
                    Some(3.6),
                );
                c.flat(&cov, ink, 1.0);
            }
            _ => {
                let cov = c.coverage(&ellipse(rx, ry), tf, None);
                c.flat(&cov, ink, 1.0);
                // Catchlights.
                let hi = if dark_body { [1.0; 3] } else { hex(0x1E1A33) };
                let big = c.coverage(
                    &ellipse(0.36 * rx + 1.0, 0.36 * rx + 1.0),
                    c.face((at.0 + side * 12.5 * s - 0.3 * rx * s, at.1 - 0.36 * ry * s), s),
                    None,
                );
                c.flat(&big, if dark_body { hi } else { [1.0; 3] }, if dark_body { 1.0 } else { 0.95 });
                let small = c.coverage(
                    &ellipse(0.17 * rx, 0.17 * rx),
                    c.face((at.0 + side * 12.5 * s + 0.32 * rx * s, at.1 + 0.36 * ry * s), s),
                    None,
                );
                c.flat(&small, [1.0; 3], 0.85);
            }
        }
    }
    // Mouth, under the eyes.
    if !with(Layer::Face) {
        return c.rgba();
    }
    let tf = c.face((at.0, at.1 + 13.5 * s), s);
    match mood {
        Mood::Happy => {
            let d = "M-6.2 -1.8 L6.2 -1.8 Q0 10.5 -6.2 -1.8 Z";
            let cov = c.coverage(d, tf, None);
            c.flat(&cov, mouth_fill, 1.0);
            // A tongue, kept inside the mouth.
            let tongue_tf = c.face((at.0 + 0.0, at.1 + 13.5 * s + 4.2 * s), s);
            let tongue = c.coverage(&ellipse(3.8, 2.6), tongue_tf, None);
            let both: Vec<u8> =
                tongue.iter().zip(&cov).map(|(a, b)| ((*a as u16 * *b as u16) / 255) as u8).collect();
            c.flat(&both, hex(0xFF7D93), 1.0);
            let outline = c.coverage(d, tf, Some(1.6));
            c.flat(&outline, ink, 1.0);
        }
        Mood::Idle => {
            let cov = c.coverage("M-5 -1 Q0 4.6 5 -1", tf, Some(3.2));
            c.flat(&cov, ink, 1.0);
        }
        Mood::Sad => {
            let cov = c.coverage("M-5 3 Q0 -2.6 5 3", tf, Some(3.2));
            c.flat(&cov, ink, 1.0);
        }
        Mood::Thinking => {
            let cov = c.coverage("M-3 1 L5 0", tf, Some(3.0));
            c.flat(&cov, ink, 1.0);
        }
        Mood::Sleeping => {
            let cov = c.coverage("M-2.5 1 Q0 3 2.5 1", tf, Some(2.6));
            c.flat(&cov, ink, 1.0);
        }
        Mood::Working | Mood::NeedsYou => {
            let (a, b) = if mood == Mood::Working { (3.6, 2.6) } else { (2.8, 3.2) };
            let cov = c.coverage(&ellipse(a, b), tf, None);
            c.flat(&cov, mouth_fill, 1.0);
        }
    }
    c.rgba()
}

/// A four pointed sparkle, white, 32 pixels across.
fn sparkle() -> Vec<u8> {
    let n = 32u32;
    let mut buf = vec![0u8; (n * n) as usize];
    let tf = Transform::scale(15.0, 15.0).then_translate(16.0, 16.0);
    Mask::new("M1 0 Q0.18 0.18 0 1 Q-0.18 0.18 -1 0 Q-0.18 -0.18 0 -1 Q0.18 -0.18 1 0 Z")
        .size(n, n)
        .transform(Some(tf))
        .style(Fill::NonZero)
        .render_into(&mut buf, None);
    buf.iter().flat_map(|a| [255, 255, 255, *a]).collect()
}

// ------------------------------------------------------------ images

#[derive(Clone, Default)]
struct Images {
    bots: HashMap<(usize, Layer, Mood, u32), ImageId>,
    sparkle: Option<ImageId>,
}

/// The picture of one layer. The body and the eyes look the same in every
/// lively mood, so they are drawn once for all of them.
fn layer_image(all: &mut Images, ctx: &mut Context, bot: usize, layer: Layer, mood: Mood, px: u32) -> ImageId {
    let mood = if matches!(layer, Layer::Body | Layer::Eyes) { Mood::Idle } else { mood };
    *all.bots.entry((bot, layer, mood, px)).or_insert_with(|| {
        ctx.add_image(px, px, render(&BODIES[bot], mood, px, layer))
    })
}

/// The pictures of a bot: one (all of it), or three (body, face, eyes) for a
/// bot whose face moves.
fn images(ctx: &mut Context, bot: usize, mood: Mood, px: u32) -> ([ImageId; 3], bool, ImageId) {
    let key = Id::new("artefact mascot images");
    let mut all: Images = ctx.get(key);
    let layered = lively(mood);
    let pics = if layered {
        [
            layer_image(&mut all, ctx, bot, Layer::Body, mood, px),
            layer_image(&mut all, ctx, bot, Layer::Face, mood, px),
            layer_image(&mut all, ctx, bot, Layer::Eyes, mood, px),
        ]
    } else {
        let i = layer_image(&mut all, ctx, bot, Layer::All, mood, px);
        [i, i, i]
    };
    let sparkle = match all.sparkle {
        Some(i) => i,
        None => {
            let i = ctx.add_image(32, 32, sparkle());
            all.sparkle = Some(i);
            i
        }
    };
    ctx.set(key, all);
    (pics, layered, sparkle)
}

// ------------------------------------------------------------ motion

#[derive(Clone, Copy)]
struct Motion {
    /// Height of the hop in units, and since when it flies.
    hop_from: Option<(f64, f32)>,
    /// How squashed (below 1) or stretched (above 1) it is.
    squash: Spring,
    /// When the next hop of a Happy bot starts.
    next_hop: f64,
    /// Waiting to play the heavy landing after a tap.
    thud: bool,
    /// Where the face looks (units of the box), where it is going, when it next
    /// glances elsewhere.
    look: Vec2,
    look_to: Vec2,
    next_look: f64,
    /// When the next blink starts, when the one under way started, and whether
    /// it is followed by a second.
    next_blink: f64,
    blink_from: Option<f64>,
    double: bool,
    /// A small random state, so every bot blinks and glances on its own time.
    seed: u32,
}

impl Motion {
    /// A random number in 0 to 1.
    fn rand(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 8) as f32 / (1u32 << 24) as f32
    }
}

/// Where a bot of `mood` rests its eyes (Kotlin `Mascot.kt`).
fn gaze(mood: Mood) -> Vec2 {
    match mood {
        Mood::Sad => vec2(-1.0, 2.2),
        Mood::NeedsYou => vec2(0.0, -0.5),
        Mood::Thinking => vec2(2.6, -2.4),
        _ => Vec2::ZERO,
    }
}

impl Default for Motion {
    fn default() -> Self {
        Self {
            hop_from: None,
            squash: Spring::new(1.0),
            next_hop: 0.0,
            thud: false,
            look: Vec2::ZERO,
            look_to: Vec2::ZERO,
            next_look: 0.0,
            next_blink: 0.0,
            blink_from: None,
            double: false,
            seed: 0,
        }
    }
}

/// Draws a bot in `rect` (square; the bot is as wide as the square). Returns
/// `true` when `tap` hit it and it jumped. With `paused` it keeps still and
/// asks for no frames, for a bot on a page that is out of sight.
#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut Ui,
    id: impl Hash,
    rect: Rect,
    name: &str,
    mood: Mood,
    paused: bool,
    tap: Option<Vec2>,
    opacity: f32,
) -> bool {
    let id = ui.make_id(id);
    let ppp = ui.ctx.pixels_per_point;
    let size = rect.width();
    let px = ((size * ppp).round() as u32).clamp(16, 1024);
    let bot = index_of(name);
    let ([image, face_image, eyes_image], layered, sparkle) = images(ui.ctx, bot, mood, px);
    let unit = size / 100.0;
    let m = ui.ctx.motion();
    let now = ui.ctx.time;
    let mut motion: Motion = ui.ctx.get(id);
    let mut jumped = false;

    // A tap makes it jump.
    if tap.is_some_and(|p| rect.contains(p)) && motion.hop_from.is_none() {
        motion.hop_from = Some((now, 18.0));
        motion.thud = true;
        ui.ctx.haptic(Feel::Rise);
        jumped = true;
    }
    // A happy bot hops now and then.
    if !paused && mood == Mood::Happy {
        if motion.next_hop == 0.0 {
            motion.next_hop = now + 0.9;
        }
        if now >= motion.next_hop && motion.hop_from.is_none() {
            motion.hop_from = Some((now, 10.0));
            motion.next_hop = now + 2.6;
        }
    }

    // Blinking and glancing around, as the Kotlin bot: a blink every 2 to 5
    // seconds (now and then a double one), a glance every 1.4 to 4 seconds.
    let mut eye_open = 1.0f32;
    if layered && !paused {
        if motion.seed == 0 {
            motion.seed = {
                use std::hash::Hasher;
                let mut h = std::collections::hash_map::DefaultHasher::new();
                id.hash(&mut h);
                (h.finish() as u32) | 1
            };
            motion.look = gaze(mood);
            motion.look_to = motion.look;
            motion.next_blink = now + 0.8 + 3.0 * motion.rand() as f64;
            motion.next_look = now + 1.4 + 2.6 * motion.rand() as f64;
        }
        if let Some(t0) = motion.blink_from {
            let t = (now - t0) as f32;
            eye_open = if t < 0.07 {
                1.0 - 0.92 * t / 0.07
            } else if t < 0.19 {
                0.08 + 0.92 * (t - 0.07) / 0.12
            } else {
                1.0
            };
            if t >= 0.19 {
                motion.blink_from = None;
                motion.next_blink = if motion.double {
                    motion.double = false;
                    now + 0.12
                } else {
                    now + 2.2 + 3.2 * motion.rand() as f64
                };
            }
        } else if now >= motion.next_blink {
            motion.blink_from = Some(now);
            motion.double = motion.rand() < 0.2;
        }
        if now >= motion.next_look {
            let r = (motion.rand(), motion.rand());
            motion.look_to = match mood {
                Mood::Thinking => vec2(2.4 + r.0 * 0.8, -2.6 + r.1 * 0.6),
                Mood::Sad | Mood::NeedsYou => gaze(mood),
                _ => vec2((r.0 * 2.0 - 1.0) * 3.2, (r.1 * 2.0 - 1.0) * 1.8),
            };
            let wait = if mood == Mood::Thinking { 1.8 + 1.4 * motion.rand() } else { 1.4 + 2.6 * motion.rand() };
            motion.next_look = now + wait as f64;
        }
        let k = 1.0 - (-ui.ctx.dt * 7.0).exp();
        motion.look = motion.look + (motion.look_to - motion.look) * k;
        let animating = motion.blink_from.is_some() || (motion.look_to - motion.look).length() > 0.02;
        if animating {
            ui.ctx.request_repaint();
        } else {
            let next = motion.next_blink.min(motion.next_look);
            ui.ctx.request_repaint_after(std::time::Duration::from_secs_f64((next - now).clamp(0.02, 5.0)));
        }
    } else if layered {
        motion.look = gaze(mood);
    }

    // The hop: up and down on a parabola, stretched while it flies and
    // squashed when it lands, then settling on a spring.
    const FLIGHT: f64 = 0.46;
    let mut lift = 0.0;
    let mut target = 1.0;
    if let Some((t0, height)) = motion.hop_from {
        let u = ((now - t0) / FLIGHT) as f32;
        if u >= 1.0 {
            motion.hop_from = None;
            motion.squash.set(0.88);
            if motion.thud {
                motion.thud = false;
                ui.ctx.haptic(Feel::Thud);
            }
        } else {
            lift = height * 4.0 * u * (1.0 - u);
            target = 1.0 + 0.08 * (u * std::f32::consts::PI).sin();
        }
    }
    let moving = motion.squash.step(target, glass::pop(&m), ui.ctx.dt);

    // Breathing and a gentle bob.
    let (breathe, bob) = if paused {
        (1.0, 0.0)
    } else {
        let phase = (now / 3.0 * std::f64::consts::TAU).sin() as f32;
        (1.0 + 0.012 * phase, if mood == Mood::Idle { 1.2 * phase } else { 0.0 })
    };
    let squash = motion.squash.value;
    let (sx, sy) = ((2.0 - squash) * breathe, squash * breathe);
    // About the feet, (50, 88) of the box.
    let foot = vec2(rect.min.x + size * 0.5, rect.min.y + size * 0.88);
    let up = (lift + bob) * unit;
    let grow = |p: Vec2| foot + vec2((p.x - foot.x) * sx, (p.y - foot.y) * sy) - vec2(0.0, up);
    let body = Rect { min: grow(rect.min), max: grow(rect.max) };

    // The contact shadow on the ground.
    let shrink = 1.0 - (lift / 40.0).clamp(0.0, 0.5);
    let fade = 1.0 - (lift / 30.0).clamp(0.0, 0.6);
    let shadow = Rect::from_center_size(
        vec2(rect.min.x + size * 0.5, rect.min.y + size * 0.93),
        vec2(48.0 * unit * shrink, 6.0 * unit),
    );
    let mut p = ui.painter();
    p.fill(shadow, Corner::Capsule, Color::black(0.16 * fade * opacity));
    let whole = rust_glass::rect(0.0, 0.0, 1.0, 1.0);
    p.image(body, 0.0, image, whole, Color::WHITE.fade(opacity));
    if layered {
        // The face rides over the body: it looks round, and the eyes shut by
        // squashing about their own line.
        let look = motion.look * (body.width() / 100.0);
        let face = body.translate(look);
        p.image(face, 0.0, face_image, whole, Color::WHITE.fade(opacity));
        let cy = face.min.y + (BODIES[bot].face.1 - 3.0) / 100.0 * face.height();
        let open = eye_open.clamp(0.05, 1.0);
        let eyes = Rect {
            min: vec2(face.min.x, cy + (face.min.y - cy) * open),
            max: vec2(face.max.x, cy + (face.max.y - cy) * open),
        };
        p.image(eyes, 0.0, eyes_image, whole, Color::WHITE.fade(opacity));
    }

    // Sparkles, lifted with the body but not squashed.
    if mood == Mood::Happy && size >= 24.0 {
        let beat = (now / 1.3).fract() as f32;
        let stars = [
            (84.0, 12.0, 7.0, Color::YELLOW),
            (14.0, 22.0, 5.0, Color::YELLOW),
            (72.0, 2.0, 4.0, Color::BLUE.lerp(Color::WHITE, 0.5)),
        ];
        for (i, (x, y, r, color)) in stars.into_iter().enumerate() {
            let t = (((beat + 0.33 * i as f32) * std::f32::consts::TAU).sin() + 1.0) / 2.0;
            let radius = r * (0.45 + 0.7 * t) * unit;
            let at = vec2(rect.min.x + x * unit, rect.min.y + y * unit - up);
            p.image(
                Rect::from_center_size(at, Vec2::splat(radius * 2.0)),
                0.0,
                sparkle,
                rust_glass::rect(0.0, 0.0, 1.0, 1.0),
                color.fade((0.55 + 0.45 * t) * opacity),
            );
        }
    }

    ui.ctx.set(id, motion);
    if !paused && (moving || mood == Mood::Happy || mood == Mood::Idle) {
        ui.ctx.request_repaint();
    }
    jumped
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The three layers of a lively bot put together look like the whole bot.
    #[test]
    fn the_layers_make_the_whole_bot() {
        for mood in [Mood::Idle, Mood::Thinking, Mood::Sad, Mood::NeedsYou, Mood::Working] {
            let px = 96;
            let whole = render(&BODIES[1], mood, px, Layer::All);
            let parts = [
                render(&BODIES[1], Mood::Idle, px, Layer::Body),
                render(&BODIES[1], mood, px, Layer::Face),
                render(&BODIES[1], Mood::Idle, px, Layer::Eyes),
            ];
            let mut worst = 0i32;
            for i in 0..(px * px) as usize {
                // Composite the layers over black, straight alpha.
                let mut acc = [0f32; 3];
                for part in &parts {
                    let a = part[i * 4 + 3] as f32 / 255.0;
                    for j in 0..3 {
                        acc[j] = part[i * 4 + j] as f32 * a + acc[j] * (1.0 - a);
                    }
                }
                let a = whole[i * 4 + 3] as f32 / 255.0;
                for j in 0..3 {
                    worst = worst.max((whole[i * 4 + j] as f32 * a - acc[j]).abs() as i32);
                }
            }
            assert!(worst <= 3, "{mood:?}: {worst}");
        }
    }
}
