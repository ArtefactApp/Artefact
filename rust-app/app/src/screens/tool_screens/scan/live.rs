//! The scan's camera, laid out as iOS 27's Camera: the picture edge to edge,
//! with the sheet it finds marked on it; Close and a ••• menu (Flash, Auto
//! capture, Choose from Photos) at the top; the zoom buttons (.5, 1×, 2, 5,
//! as far as the camera goes) over a liquid glass shutter; at the foot the
//! newest page (the gallery before the first) and Done. In Auto a page is
//! taken once the found sheet holds still; it then waits for the sheet to
//! move away before taking the next. A page taken sends the welcome's wave
//! out of the shutter (`kit::flourish`); a retake's review opens as it
//! passes. Each picture goes the way the camera app's went (`read_photos`),
//! so the review after it is unchanged. A phone whose camera sends nothing
//! falls back to the camera app.

use std::path::Path;

use rust_glass::accessibility::Role;
use rust_glass::input::Key;
use rust_glass::paint::Feather;
use rust_glass::path::{Path as Shape, Stroke};
use rust_glass::prelude::*;
use rust_glass::widgets::popup::glyph_alpha;
use rust_glass::widgets::press::{PressEffect, flat_press};

use crate::backend::Ticket;
use crate::kit::flourish;
use crate::kit::menu::menu_divider;
use crate::mock::{Data, DocId};

/// The pictures of the shutter, as `take_files` names them.
pub const SHOT: &str = "scan-shot";
/// Seconds without a frame before the camera app is used instead.
const NO_CAMERA: f32 = 6.0;
/// Seconds the camera's first picture takes to fade in.
const FADE_IN: f32 = 0.25;
/// Seconds the page rests before the camera is asked for.
const CAMERA_AFTER: f64 = 0.1;
/// Seconds between two looks for the sheet.
const LOOK: f64 = 0.5;
/// How far a corner may move between two looks, as a fraction of the picture,
/// for the sheet to count as still.
const STILL: f32 = 0.025;
/// How far it must move after a shot before Auto takes again.
const MOVED: f32 = 0.12;

// Sizes and places, in points, measured from iOS 27's Camera.
/// The shutter's glass ring, and the white disc in it.
const SHUTTER: f32 = 78.0;
const DISC: f32 = 67.0;
/// The foot's row (the page and Done): its middle from the screen's foot,
/// and at least this far above the safe area's.
const ROW_FOOT: f32 = 59.0;
const ROW_SAFE: f32 = 30.0;
/// The shutter's middle above the row's, and the zooms' above the shutter's.
const SHUTTER_UP: f32 = 97.0;
const ZOOM_UP: f32 = 91.0;
/// From one zoom to the next, and the glass lens on the zoom in use.
const ZOOM_STEP: f32 = 38.0;
const LENS: f32 = 37.0;
/// The newest page, and Done; their middles from the screen's sides.
const THUMB: f32 = 50.0;
const DONE: f32 = 47.0;
const FOOT_SIDE: f32 = 51.5;
/// The top circles, their middles from the sides, and below the safe area.
const TOP: f32 = 36.0;
const TOP_SIDE: f32 = 46.0;
const TOP_DOWN: f32 = 24.0;
/// A finger gets at least this much room on a small circle.
const HIT: f32 = 44.0;
/// The yellow of the zoom in use.
const YELLOW: Color = Color::hex(0xFFD60A);

#[derive(Default)]
pub struct Live {
    /// The page being retaken.
    pub retake: Option<u32>,
    image: Option<ImageId>,
    size: (usize, usize),
    pub(super) frame: Vec<u8>,
    waited: f32,
    /// The camera is asked for: not while the page slides in or out.
    watching: bool,
    /// When the page last came to rest, for starting the camera a moment
    /// after it has.
    still_since: Option<f64>,
    /// When the first picture came, for fading it in.
    first_at: Option<f64>,
    manual: bool,
    torch: bool,
    /// The shutter was pressed and its picture has not arrived.
    pub shooting: bool,
    finding: Option<Ticket>,
    /// The frame for the next look, being written for the engine on a thread.
    writing: Option<std::sync::mpsc::Receiver<bool>>,
    looked: f64,
    quad: Option<[Vec2; 4]>,
    /// Looks in a row the sheet held still.
    steady: u32,
    /// The sheet the last picture was taken of.
    taken: Option<[Vec2; 4]>,
    /// The zoom asked for, and the smallest and largest the camera has (once
    /// it has said).
    zoom: f32,
    zooms: Option<(f32, f32)>,
    /// Where the lens over the zoom in use is.
    lens_x: Option<Spring>,
    /// Where the shutter is: the wave of a page taken leaves it.
    shutter: Rect,
    /// A retake's picture arrived: the review opens once the wave has passed.
    pub leaving: bool,
}

/// What the camera asks of the scan.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Out {
    Stay,
    Close,
    Done,
    /// Pictures from the gallery.
    Gallery,
    /// No frames: use the camera app.
    Fallback,
}

/// The farthest any corner of `a` is from its own in `b`.
fn apart(a: &[Vec2; 4], b: &[Vec2; 4]) -> f32 {
    a.iter().zip(b).map(|(a, b)| (*a - *b).length()).fold(0.0, f32::max)
}

/// The zoom buttons a camera from `lo` to `hi` gets, as iOS's: the ultra
/// wide (.5) when it has one, 1×, then 2 and 5 as far as it reaches. A lone
/// 1× is no choice: none then.
pub fn stops((lo, hi): (f32, f32)) -> Vec<f32> {
    let mut v = Vec::new();
    if lo < 0.95 {
        v.push(lo.max(0.5));
    }
    v.push(1.0);
    v.extend([2.0, 5.0].into_iter().filter(|s| hi >= s - 0.01));
    if v.len() < 2 { Vec::new() } else { v }
}

/// A zoom button's word: ".5", "1", "2"; the one in use with its "×".
pub fn zoom_word(z: f32, on: bool) -> String {
    let mut s = if z < 0.995 {
        format!(".{}", ((z * 10.0).round() as u32).clamp(1, 9))
    } else {
        format!("{}", z.round() as u32)
    };
    if on {
        s.push('\u{d7}');
    }
    s
}

/// Where the parts go on this screen.
struct Places {
    close: Rect,
    more: Rect,
    zoom_y: f32,
    shutter: Rect,
    thumb: Rect,
    done: Rect,
}

fn places(screen: Rect, area: Rect) -> Places {
    let top = area.min.y.max(screen.min.y + 12.0) + TOP_DOWN;
    let row = (screen.max.y - ROW_FOOT).min(area.max.y - ROW_SAFE);
    let shutter = Rect::from_center_size(vec2(screen.center().x, row - SHUTTER_UP), Vec2::splat(SHUTTER));
    Places {
        close: Rect::from_center_size(vec2(screen.min.x + TOP_SIDE, top), Vec2::splat(TOP)),
        more: Rect::from_center_size(vec2(screen.max.x - TOP_SIDE, top), Vec2::splat(TOP)),
        zoom_y: shutter.center().y - ZOOM_UP,
        shutter,
        thumb: Rect::from_center_size(vec2(screen.min.x + FOOT_SIDE, row), Vec2::splat(THUMB)),
        done: Rect::from_center_size(vec2(screen.max.x - FOOT_SIDE, row), Vec2::splat(DONE)),
    }
}

impl Live {
    pub fn new(retake: Option<u32>) -> Self {
        Self { retake, zoom: 1.0, ..Self::default() }
    }

    /// The camera as a phone shows it, for the screenshots: a drawn frame of
    /// a sheet on a desk, the sheet found, the zooms of a phone with an ultra
    /// wide.
    pub fn demo(ctx: &mut Context) -> Self {
        let mut live = Live::new(None);
        let quad = [vec2(0.17, 0.2), vec2(0.82, 0.17), vec2(0.86, 0.76), vec2(0.13, 0.79)];
        let (w, h) = (480usize, 640usize);
        let mut px = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            for x in 0..w {
                let p = vec2(x as f32 / w as f32, y as f32 / h as f32);
                let inside = super::span(&quad, p.y).is_some_and(|(a, b)| p.x >= a && p.x <= b);
                // Light from the top left, falling off to the corners.
                let lit = 1.0 - 0.45 * ((p - vec2(0.3, 0.25)).length() / 1.0).min(1.0);
                let c = if inside {
                    let u = (p.x - 0.2) / 0.6;
                    let row = ((p.y - 0.28) / 0.032).floor();
                    let line = (p.y - 0.28).rem_euclid(0.032) < 0.008 && (0.0..14.0).contains(&row);
                    let end = 0.9 - ((row as i32 * 7) % 5) as f32 * 0.08;
                    if line && u > 0.0 && u < end && row as i32 % 5 != 4 {
                        [62.0, 62.0, 70.0]
                    } else {
                        [240.0, 238.0, 230.0]
                    }
                } else {
                    let grain = (((x * 7 + y / 3) / 11) % 4) as f32 * 5.0;
                    [104.0 + grain, 70.0 + grain, 46.0 + grain]
                };
                px.extend(c.map(|v| (v * lit).clamp(0.0, 255.0) as u8));
                px.push(255);
            }
        }
        live.frame(ctx, w, h, px);
        live.frame.clear();
        live.quad = Some(quad);
        live.zooms = Some((0.5, 10.0));
        live
    }

    /// Lets go of the camera and its picture.
    pub fn close(&mut self, ctx: &mut Context) {
        crate::host::camera_stop(ctx);
        if let Some(id) = self.image.take() {
            ctx.remove_image(id);
        }
    }

    /// A frame from the camera: written over the picture in place. The
    /// picture has no smaller versions (it is only ever drawn larger), so a
    /// frame is one upload and no work on the CPU; it is kept for a look for
    /// the sheet only when one is due.
    pub fn frame(&mut self, ctx: &mut Context, w: usize, h: usize, rgba: Vec<u8>) {
        if w == 0 || h == 0 || rgba.len() != w * h * 4 {
            return;
        }
        self.waited = 0.0;
        self.size = (w, h);
        if self.look_due(ctx.time) {
            self.frame.clone_from(&rgba);
        }
        match self.image {
            Some(id) => ctx.update_image(id, w as u32, h as u32, rgba),
            None => {
                self.image = Some(ctx.add_dynamic_image(w as u32, h as u32, rgba));
                self.first_at = Some(ctx.time);
            }
        }
    }

    /// A look for the sheet is to be taken on the next frame kept.
    fn look_due(&self, now: f64) -> bool {
        self.frame.is_empty() && self.finding.is_none() && self.writing.is_none() && now - self.looked >= LOOK
    }

    /// Takes in what a look for the sheet found, and says whether Auto should
    /// press the shutter now.
    pub fn found(&mut self, quad: Option<[Vec2; 4]>) -> bool {
        match (quad, self.quad) {
            (Some(new), Some(old)) if apart(&new, &old) <= STILL => self.steady += 1,
            _ => self.steady = 0,
        }
        self.quad = quad;
        if self.taken.is_some_and(|t| quad.is_none_or(|q| apart(&q, &t) > MOVED)) {
            self.taken = None;
        }
        let fire = !self.manual && !self.shooting && self.steady >= 2 && self.taken.is_none() && quad.is_some();
        if fire {
            self.taken = quad;
        }
        fire
    }

    /// Takes a page, and only then sends the wave out of the shutter.
    fn shoot(&mut self, ctx: &mut Context) {
        if !self.shooting && !self.leaving && self.image.is_some() {
            self.shooting = true;
            self.taken = self.quad;
            crate::host::camera_shutter(ctx);
            // The wave plays its own haptic; with motion reduced there is none.
            if !flourish::start_from(ctx, self.shutter) {
                ctx.haptic(Feel::Confirm);
            }
        }
    }

    /// One look for the sheet at a time, on a copy of the newest frame. The
    /// copy is written for the engine on a thread: on the screen's thread it
    /// held up a frame twice a second.
    fn look(&mut self, ctx: &mut Context, data: &mut Data, dir: &Path, doc: DocId) {
        if let Some(ticket) = self.finding {
            let Some(result) = data.backend.take_done(ticket) else { return };
            self.finding = None;
            let quad = result
                .ok()
                .and_then(|j| serde_json::from_str::<serde_json::Value>(&j).ok())
                .filter(|v| v["found"].as_bool().unwrap_or(false))
                .and_then(|v| {
                    let c: Vec<f32> =
                        v["corners"].as_array()?.iter().filter_map(|n| n.as_f64()).map(|n| n as f32).collect();
                    (c.len() == 8)
                        .then(|| [vec2(c[0], c[1]), vec2(c[2], c[3]), vec2(c[4], c[5]), vec2(c[6], c[7])])
                });
            if self.found(quad) {
                self.shoot(ctx);
            }
        }
        let path = dir.join("live.jpg");
        if let Some(rx) = &self.writing {
            match rx.try_recv() {
                Ok(written) => {
                    self.writing = None;
                    if written {
                        let args = serde_json::json!({ "path": path.to_string_lossy() });
                        self.finding = Some(data.backend.tool(doc, "photo_find_document", &args.to_string()));
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.writing = None,
            }
        }
        if self.frame.is_empty() || self.finding.is_some() || ctx.time - self.looked < LOOK {
            return;
        }
        self.looked = ctx.time;
        let (w, h) = self.size;
        let rgba = std::mem::take(&mut self.frame);
        let (tx, rx) = std::sync::mpsc::channel();
        let (wake, dir) = (ctx.waker(), dir.to_path_buf());
        std::thread::spawn(move || {
            rust_glass::worker_thread();
            let rgb: Vec<u8> = rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
            let _ = std::fs::create_dir_all(&dir);
            let ok = image::RgbImage::from_raw(w as u32, h as u32, rgb).is_some_and(|i| i.save(&path).is_ok());
            let _ = tx.send(ok);
            if let Some(w) = wake {
                w.wake();
            }
        });
        self.writing = Some(rx);
    }
}

/// A round glass button over the picture, its ink from what is behind it.
/// A circle smaller than a finger still takes one.
fn round(ui: &mut Ui, rect: Rect, id: Id, label: &str, glyph: impl FnOnce(&mut Ui, Vec2, f32, Color)) -> bool {
    let hit = rect.expand(((HIT - rect.width()) * 0.5).max(0.0));
    let r = ui.interact(id, hit, Sense::Click);
    let gel = PressEffect::update(ui.ctx, &Response { rect, ..r }, 1.0);
    if r.clicked {
        ui.ctx.haptic(Feel::Tap);
    }
    if let Some(n) = ui.access(id, Role::Button, rect) {
        n.label(label);
    }
    ui.ctx.focusable(id);
    let mut g = Glass::new(gel.rect, Corner::Capsule, ui.ctx.theme.regular);
    let a = ui.ctx.prepare_glass(id, &mut g, true);
    gel.apply(&mut g);
    ui.painter().glass(&g);
    glyph(ui, gel.rect.center(), gel.scale, a.surface().text_color());
    ui.focus_ring(id, gel.rect, Corner::Capsule);
    r.clicked
}

/// The ••• of iOS's camera: two rows of three dots.
fn dots(ui: &mut Ui, c: Vec2, color: Color) {
    let mut p = ui.painter();
    for row in [-0.5, 0.5] {
        for col in [-1.0, 0.0, 1.0] {
            p.fill(Rect::from_center_size(c + vec2(col * 6.6, row * 6.4), Vec2::splat(4.3)), Corner::Capsule, color);
        }
    }
}

/// Draws the camera over the whole screen. `last` is the newest page, `pages`
/// how many are taken and `look` the scan's look, for the page's picture.
#[allow(clippy::too_many_arguments)]
pub fn show(
    live: &mut Live,
    ctx: &mut Context,
    area: Rect,
    data: &mut Data,
    dir: &Path,
    doc: DocId,
    last: Option<&super::Page>,
    pages: usize,
    look: usize,
) -> Out {
    // While the page slides in or out the camera is off and its picture
    // holds still, so the slide's cached layer stays valid: starting the
    // camera, and a new picture in every frame, stalled the slide. It starts
    // a moment after the page has come to rest, as the QR scanner's does.
    let rest = if crate::shell::page_moving() {
        live.still_since = None;
        if std::mem::take(&mut live.watching) {
            crate::host::camera_stop(ctx);
        }
        false
    } else {
        let since = *live.still_since.get_or_insert(ctx.time);
        if ctx.time - since < CAMERA_AFTER {
            ctx.request_repaint();
        }
        ctx.time - since >= CAMERA_AFTER
    };
    if rest {
        crate::host::scan_camera_watch(ctx);
        live.watching = true;
    }
    // The buffers of frames already on the GPU go back to the camera's thread to be filled again.
    while let Some(buf) = ctx.take_recycled_image_buffer() {
        crate::host::recycle_color_frame(buf);
    }
    if rest && let Some((w, h, rgba)) = crate::host::take_color_frame() {
        live.frame(ctx, w, h, rgba);
    }
    if let Some((lo, hi)) = crate::host::take_camera_zooms() {
        // The camera started (again): it takes the scan's zoom and torch.
        live.zooms = Some((lo, hi));
        live.zoom = live.zoom.clamp(lo, hi);
        crate::host::camera_zoom(ctx, live.zoom);
        crate::host::camera_torch(ctx, live.torch);
    }
    if live.image.is_none() && rest {
        live.waited += ctx.dt.min(0.1);
        ctx.request_repaint();
        if live.waited > NO_CAMERA {
            return Out::Fallback;
        }
    }
    let screen = ctx.screen;
    let at = places(screen, area);
    live.shutter = at.shutter;
    if live.leaving {
        // A retake's picture is in: the review opens as the wave passes.
        if flourish::passed(ctx) {
            return Out::Done;
        }
        ctx.request_repaint();
    }
    live.look(ctx, data, dir, doc);

    let mut out = Out::Stay;
    region(ctx, "scan camera", screen, |ui| {
        ui.painter().fill(screen, 0.0, Color::BLACK);
        // The picture fills the screen, as the camera's does: no bars.
        if let Some(id) = live.image {
            let (w, h) = (live.size.0 as f32, live.size.1 as f32);
            let k = (screen.width() / w).max(screen.height() / h);
            let pic = Rect::from_center_size(screen.center(), vec2(w * k, h * k));
            let whole = rust_glass::rect(0.0, 0.0, 1.0, 1.0);
            // The first picture fades in out of the dark.
            let fade = live.first_at.map_or(1.0, |t| rust_glass::geometry::smoothstep(0.0, FADE_IN, (ui.ctx.time - t) as f32));
            if fade < 1.0 {
                ui.ctx.request_repaint();
            }
            ui.painter().image(pic, 0.0, id, whole, Color::WHITE.alpha(fade));
            if let Some(q) = live.quad {
                let tint = ui.ctx.theme.accent;
                let mut shape = Shape::new();
                for (i, c) in q.iter().enumerate() {
                    let key = Id::new(("scan corner", i));
                    let to = pic.min + vec2(c.x * pic.width(), c.y * pic.height());
                    let p = ui.ctx.animate_vec2(key, to, Tuning::new(0.25, 1.0)).value();
                    if i == 0 {
                        shape.move_to(p);
                    } else {
                        shape.line_to(p);
                    }
                }
                shape.close();
                let mut p = ui.painter();
                p.fill_path(&shape, tint.fade(0.28));
                p.stroke_path(&shape, &Stroke::new(2.5), tint);
            }
        } else {
            let l = ui.layout_text("Starting the camera\u{2026}", &TextStyle::new(15.0));
            ui.painter().text(screen.center() - l.size * 0.5, &l, Color::white(0.6));
        }

        // The top: Close, and the camera's menu.
        let close = |ui: &mut Ui, c: Vec2, s: f32, ink: Color| {
            ui.painter().icon(c, 15.0 * s, Icon::Close, ink);
        };
        if round(ui, at.close, Id::new("scan close"), "Close", close) {
            out = Out::Close;
        }
        ui.in_rect("scan more", at.more, |ui| {
            let saved = ui.ctx.theme.control_height;
            ui.ctx.theme.control_height = TOP;
            let mut shut = false;
            let r = MenuButton::new("").menu_width(250.0).show(ui, |ui| {
                if ui.add(MenuItem::new("Flash").icon(Icon::Flash).checked(live.torch)).clicked() {
                    live.torch = !live.torch;
                    crate::host::camera_torch(ui.ctx, live.torch);
                    shut = true;
                }
                if ui.add(MenuItem::new("Auto Capture").icon(Icon::ScanText).checked(!live.manual)).clicked() {
                    live.manual = !live.manual;
                    shut = true;
                }
                menu_divider(ui);
                if ui.add(MenuItem::new("Choose from Photos").icon(Icon::Photo)).clicked() {
                    out = Out::Gallery;
                    shut = true;
                }
            });
            ui.ctx.theme.control_height = saved;
            if shut {
                ui.ctx.set_popup(r.id, false);
            }
            let shown = glyph_alpha(ui.ctx, r.id, 0.22);
            if shown > 0.001 {
                let ink = ui.ctx.backdrop(r.id, true).surface().text_color();
                rust_glass::widgets::popup::above_morph(ui, r.id, |ui| dots(ui, r.rect.center(), ink.fade(shown)));
            }
            if let Some(n) = ui.access(r.id, Role::Button, r.rect) {
                n.label("Camera options");
            }
        });

        zoom_buttons(ui, live, &at, screen);
        shutter(ui, live, at.shutter);

        // The foot: the newest page (the gallery before there is one), and Done.
        if let Some(page) = last {
            let id = ui.make_id("scan pages");
            let r = ui.interact(id, at.thumb, Sense::Click);
            if let Some(n) = ui.access(id, Role::Button, at.thumb) {
                n.label(format!("{pages} pages taken, review"));
            }
            let sink = flat_press(ui.ctx, &r);
            let disc = Rect::from_center_size(at.thumb.center(), at.thumb.size() * sink);
            // The page's picture fills the circle, as the camera's last photo does.
            let c = page.corners;
            let (x0, x1) = (c.iter().map(|c| c.x).fold(1.0, f32::min), c.iter().map(|c| c.x).fold(0.0, f32::max));
            let (y0, y1) = (c.iter().map(|c| c.y).fold(1.0, f32::min), c.iter().map(|c| c.y).fold(0.0, f32::max));
            let ratio = page.ratio() * (x1 - x0).max(0.05) / (y1 - y0).max(0.05);
            let d = disc.width();
            let size = if ratio >= 1.0 { vec2(d * ratio, d) } else { vec2(d, d / ratio) };
            {
                let mut p = ui.painter();
                let mask = p.add_mask(disc, Corner::Capsule, false, Feather::default());
                p.with_mask(mask, |p| {
                    p.fill(disc, Corner::Capsule, Color::gray(0.2));
                    super::draw_page(p, Rect::from_center_size(disc.center(), size), page, look);
                });
                p.stroke(disc, Corner::Capsule, 1.0, Color::white(0.22));
            }
            let badge = Rect::from_center_size(disc.center() + vec2(1.0, -1.0) * d * 0.36, Vec2::splat(20.0));
            let l = ui.layout_text(&pages.to_string(), &TextStyle::new(12.0).weight(Weight::Bold));
            let accent = ui.ctx.theme.accent;
            {
                let mut p = ui.painter();
                p.fill(badge, Corner::Capsule, accent);
                p.text(badge.center() - l.size * 0.5, &l, Color::WHITE);
            }
            if r.clicked {
                ui.ctx.haptic(Feel::Tap);
                out = Out::Done;
            }
        } else {
            let photos = |ui: &mut Ui, c: Vec2, s: f32, ink: Color| {
                ui.painter().icon(c, 22.0 * s, Icon::Photo, ink);
            };
            if round(ui, at.thumb, Id::new("scan gallery"), "Choose from Photos", photos) {
                out = Out::Gallery;
            }
        }
        let shown = ui.ctx.animate_bool(Id::new("scan done shown"), pages > 0, Tuning::SNAP);
        if shown > 0.01 {
            let o = ui.opacity;
            ui.opacity *= shown;
            let check = |ui: &mut Ui, c: Vec2, s: f32, ink: Color| {
                ui.painter().icon(c, 20.0 * s, Icon::Check, ink);
            };
            if round(ui, at.done, Id::new("scan done"), &crate::i18n::tr("common_done"), check) && pages > 0 {
                out = Out::Done;
            }
            ui.opacity = o;
        }
    });
    if ctx.input.take_key(Key::Escape) {
        out = Out::Close;
    }
    out
}

/// The zoom buttons over the shutter: 1× straight above it, the others in a
/// row either side; a lens of clear glass sits on the one in use and glides
/// to the next one tapped.
fn zoom_buttons(ui: &mut Ui, live: &mut Live, at: &Places, screen: Rect) {
    let Some(range) = live.zooms else { return };
    let stops = stops(range);
    if stops.is_empty() {
        return;
    }
    let one = stops.iter().position(|z| (z - 1.0).abs() < 0.01).unwrap_or(0);
    let x_of = |i: usize| screen.center().x + (i as f32 - one as f32) * ZOOM_STEP;
    let on = (0..stops.len())
        .min_by(|a, b| (stops[*a] - live.zoom).abs().total_cmp(&(stops[*b] - live.zoom).abs()))
        .unwrap_or(one);
    let y = at.zoom_y;
    let style = TextStyle::new(13.0).weight(Weight::Semibold);
    for (i, z) in stops.iter().enumerate() {
        let c = vec2(x_of(i), y);
        let id = ui.make_id(("scan zoom", i));
        let rect = Rect::from_center_size(c, Vec2::splat(ZOOM_STEP));
        let r = ui.interact(id, rect, Sense::Click);
        if let Some(n) = ui.access(id, Role::Button, rect) {
            n.label(format!("Zoom {}", zoom_word(*z, true)));
            if i == on {
                n.selected(true);
            }
        }
        if r.clicked && i != on {
            ui.ctx.haptic(Feel::Tap);
            live.zoom = *z;
            crate::host::camera_zoom(ui.ctx, *z);
        }
        if i != on {
            let l = ui.layout_text(&zoom_word(*z, false), &style);
            let at = c - l.size * 0.5;
            let mut p = ui.painter();
            p.text_shadow(at, &l, Color::black(0.45), 3.0);
            p.text(at, &l, Color::WHITE);
        }
    }
    // The lens: critically damped, so it lands without a swing.
    let target = x_of(on);
    let spring = live.lens_x.get_or_insert(Spring::new(target));
    if ui.ctx.theme.reduce_motion {
        *spring = Spring::new(target);
    } else if spring.step(target, Tuning::new(0.3, 1.0), ui.ctx.dt) {
        ui.ctx.request_repaint();
    }
    let lens = Rect::from_center_size(vec2(spring.value, y), Vec2::splat(LENS));
    let mut g = Glass::new(lens, Corner::Capsule, ui.ctx.theme.clear);
    let lens_id = ui.make_id("scan zoom lens");
    let a = ui.ctx.prepare_glass(lens_id, &mut g, true);
    ui.painter().glass(&g);
    // Yellow on the dark glass over a picture; a deeper gold where the glass is light (Clean).
    let ink = if a.darkness >= 0.5 { YELLOW } else { Color::hex(0x9A6A00) };
    let l = ui.layout_text(&zoom_word(stops[on], true), &style);
    ui.painter().text(lens.center() - l.size * 0.5, &l, ink);
}

/// The shutter, after iOS 27's: a ring of liquid glass round a white disc.
/// Pressed, the disc draws in and the glass swells a little; let go, both
/// come back without a swing. Busy (a page on its way, no picture yet), the
/// disc dims.
fn shutter(ui: &mut Ui, live: &mut Live, rect: Rect) {
    let id = ui.make_id("scan shutter");
    let r = ui.interact(id, rect, Sense::Click);
    if let Some(n) = ui.access(id, Role::Button, rect) {
        n.label("Take page");
    }
    ui.ctx.focusable(id);
    // A tap, however short, is seen pressed for a moment.
    let now = ui.ctx.time;
    let key = id.with("down");
    let mut down: Option<f64> = ui.ctx.get(key);
    if r.pressed {
        down = Some(now);
    }
    let brief = down.is_some_and(|t| now - t < 0.12);
    if brief && !r.held {
        ui.ctx.request_repaint_after(std::time::Duration::from_millis(30));
    }
    if !r.held && !brief {
        down = None;
    }
    ui.ctx.set(key, down);
    let held = r.held || brief;
    let tuning = if held { Tuning::new(0.1, 1.0) } else { Tuning::new(0.22, 1.0) };
    let press = ui.ctx.animate_bool(id.with("press"), held, tuning);
    let ready = !(live.shooting || live.leaving || live.image.is_none());
    let lit = ui.ctx.animate_bool(id.with("ready"), ready, Tuning::SNAP);
    let still = ui.ctx.theme.reduce_motion;
    let (grow, sink) = if still { (0.0, 0.0) } else { (0.04 * press, 0.12 * press) };
    let c = rect.center();
    let ring = Rect::from_center_size(c, Vec2::splat(SHUTTER * (1.0 + grow)));
    let mut g = Glass::new(ring, Corner::Capsule, ui.ctx.theme.regular);
    let a = ui.ctx.prepare_glass(id, &mut g, true);
    ui.painter().glass(&g);
    let disc = Rect::from_center_size(c, Vec2::splat(DISC * (1.0 - sink)));
    let dim = if still { 0.25 * press } else { 0.0 };
    {
        let mut p = ui.painter();
        p.fill(disc, Corner::Capsule, Color::WHITE.fade((0.5 + 0.5 * lit) * (1.0 - dim)));
        if a.darkness < 0.5 {
            // On light glass (Clean), a hairline keeps the disc apart from its ring.
            p.stroke(disc, Corner::Capsule, 1.0, Color::black(0.14));
        }
    }
    ui.focus_ring(id, ring, Corner::Capsule);
    if r.clicked {
        live.shoot(ui.ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quad(x: f32) -> [Vec2; 4] {
        [vec2(x, 0.1), vec2(x + 0.6, 0.1), vec2(x + 0.6, 0.9), vec2(x, 0.9)]
    }

    #[test]
    fn auto_takes_a_still_sheet_once_and_again_only_after_it_moved() {
        let mut live = Live::new(None);
        assert!(!live.found(Some(quad(0.1))));
        assert!(!live.found(Some(quad(0.11))));
        assert!(live.found(Some(quad(0.1))), "held still for two looks");
        assert!(!live.found(Some(quad(0.1))), "once only");
        // Another sheet laid down.
        assert!(!live.found(Some(quad(0.3))));
        assert!(!live.found(Some(quad(0.3))));
        assert!(live.found(Some(quad(0.3))));
    }

    #[test]
    fn manual_never_takes_by_itself() {
        let mut live = Live { manual: true, ..Live::new(None) };
        for _ in 0..5 {
            assert!(!live.found(Some(quad(0.1))));
        }
    }

    #[test]
    fn zoom_buttons_only_where_the_camera_goes() {
        assert_eq!(stops((0.5, 10.0)), vec![0.5, 1.0, 2.0, 5.0]);
        assert_eq!(stops((0.6, 8.0)), vec![0.6, 1.0, 2.0, 5.0]);
        assert_eq!(stops((1.0, 4.0)), vec![1.0, 2.0]);
        assert_eq!(stops((1.0, 1.0)), Vec::<f32>::new(), "a lone 1x is no choice");
        assert_eq!(stops((0.5, 1.0)), vec![0.5, 1.0]);
        assert_eq!(zoom_word(0.5, false), ".5");
        assert_eq!(zoom_word(1.0, true), "1\u{d7}");
        assert_eq!(zoom_word(5.0, false), "5");
    }

    #[test]
    fn the_foot_sits_at_the_screen_foot_and_clear_of_the_bar() {
        let screen = Rect::from_min_size(Vec2::ZERO, vec2(412.0, 892.0));
        let at = places(screen, screen);
        assert_eq!(at.thumb.center().y, 892.0 - ROW_FOOT);
        assert_eq!(at.shutter.center().x, 206.0);
        // A tall navigation bar pushes the foot up.
        let area = Rect { min: vec2(0.0, 40.0), max: vec2(412.0, 832.0) };
        assert_eq!(places(screen, area).thumb.center().y, 832.0 - ROW_SAFE);
    }
}
