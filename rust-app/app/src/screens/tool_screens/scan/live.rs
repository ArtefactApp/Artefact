//! The scan's camera, after the iPhone's document camera: the picture live
//! with the sheet it finds marked on it, Close, the torch and Auto/Manual on
//! top, the pages taken, the shutter and Save at the foot. In Auto a page is
//! taken once the found sheet holds still; it then waits for the sheet to
//! move away before taking the next. Each picture goes the way the camera
//! app's went (`read_photos`), so the review after it is unchanged. A phone
//! whose camera sends nothing falls back to the camera app.

use std::path::Path;

use rust_glass::accessibility::Role;
use rust_glass::input::Key;
use rust_glass::path::{Path as Shape, Stroke};
use rust_glass::prelude::*;
use rust_glass::widgets::press::flat_press;

use crate::backend::Ticket;
use crate::kit::doc_shell::{self as shell, Metrics, Symbol};
use crate::mock::{Data, DocId};

/// The pictures of the shutter, as `take_files` names them.
pub const SHOT: &str = "scan-shot";
/// Seconds without a frame before the camera app is used instead.
const NO_CAMERA: f32 = 6.0;
/// Seconds between two looks for the sheet.
const LOOK: f64 = 0.5;
/// How far a corner may move between two looks, as a fraction of the picture,
/// for the sheet to count as still.
const STILL: f32 = 0.025;
/// How far it must move after a shot before Auto takes again.
const MOVED: f32 = 0.12;

#[derive(Default)]
pub struct Live {
    /// The page being retaken.
    pub retake: Option<u32>,
    image: Option<ImageId>,
    size: (usize, usize),
    pub(super) frame: Vec<u8>,
    waited: f32,
    manual: bool,
    torch: bool,
    /// The shutter was pressed and its picture has not arrived.
    pub shooting: bool,
    finding: Option<Ticket>,
    looked: f64,
    quad: Option<[Vec2; 4]>,
    /// Looks in a row the sheet held still.
    steady: u32,
    /// The sheet the last picture was taken of.
    taken: Option<[Vec2; 4]>,
}

/// What the camera asks of the scan.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Out {
    Stay,
    Close,
    Done,
    /// No frames: use the camera app.
    Fallback,
}

/// The farthest any corner of `a` is from its own in `b`.
fn apart(a: &[Vec2; 4], b: &[Vec2; 4]) -> f32 {
    a.iter().zip(b).map(|(a, b)| (*a - *b).length()).fold(0.0, f32::max)
}

impl Live {
    pub fn new(retake: Option<u32>) -> Self {
        Self { retake, ..Self::default() }
    }

    /// Lets go of the camera and its picture.
    pub fn close(&mut self, ctx: &mut Context) {
        crate::host::camera_stop(ctx);
        if let Some(id) = self.image.take() {
            ctx.remove_image(id);
        }
    }

    /// A frame from the camera.
    pub fn frame(&mut self, ctx: &mut Context, w: usize, h: usize, rgba: Vec<u8>) {
        if w == 0 || h == 0 || rgba.len() != w * h * 4 {
            return;
        }
        self.waited = 0.0;
        self.size = (w, h);
        self.frame.clone_from(&rgba);
        match self.image {
            Some(id) => ctx.update_image(id, w as u32, h as u32, rgba),
            None => self.image = Some(ctx.add_image(w as u32, h as u32, rgba)),
        }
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

    fn shoot(&mut self, ctx: &mut Context) {
        if !self.shooting && self.image.is_some() {
            self.shooting = true;
            self.taken = self.quad;
            ctx.haptic(Feel::Confirm);
            crate::host::camera_shutter(ctx);
        }
    }

    /// One look for the sheet at a time, on a copy of the newest frame.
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
        if self.frame.is_empty() || ctx.time - self.looked < LOOK {
            return;
        }
        self.looked = ctx.time;
        let (w, h) = self.size;
        let rgb: Vec<u8> = self.frame.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
        self.frame.clear();
        let path = dir.join("live.jpg");
        let _ = std::fs::create_dir_all(dir);
        if image::RgbImage::from_raw(w as u32, h as u32, rgb).is_some_and(|i| i.save(&path).is_ok()) {
            let args = serde_json::json!({ "path": path.to_string_lossy() });
            self.finding = Some(data.backend.tool(doc, "photo_find_document", &args.to_string()));
        }
    }
}

/// Draws the camera over the whole screen. `pages` is how many are taken,
/// `last` the newest one's picture.
#[allow(clippy::too_many_arguments)]
pub fn show(
    live: &mut Live,
    ctx: &mut Context,
    area: Rect,
    data: &mut Data,
    dir: &Path,
    doc: DocId,
    pages: usize,
    last: Option<ImageId>,
) -> Out {
    crate::host::scan_camera_watch(ctx);
    if let Some((w, h, rgba)) = crate::host::take_color_frame() {
        live.frame(ctx, w, h, rgba);
    }
    if live.image.is_none() {
        live.waited += ctx.dt.min(0.1);
        ctx.request_repaint();
        if live.waited > NO_CAMERA {
            return Out::Fallback;
        }
    }
    live.look(ctx, data, dir, doc);

    let mut out = Out::Stay;
    let screen = ctx.screen;
    let m = Metrics::new(ctx, area);
    region(ctx, "scan camera", screen, |ui| {
        ui.painter().fill(screen, 0.0, Color::BLACK);
        // The picture, whole, between the two bars.
        let room = Rect {
            min: vec2(screen.min.x, m.top + shell::BUTTON + 12.0),
            max: vec2(screen.max.x, area.max.y - 112.0),
        };
        if let Some(id) = live.image {
            let (w, h) = (live.size.0 as f32, live.size.1 as f32);
            let k = (room.width() / w).min(room.height() / h);
            let at = Rect::from_center_size(room.center(), vec2(w * k, h * k));
            let whole = rust_glass::rect(0.0, 0.0, 1.0, 1.0);
            ui.painter().image(at, 12.0, id, whole, Color::WHITE);
            if let Some(q) = live.quad {
                let tint = ui.ctx.theme.accent;
                let mut shape = Shape::new();
                for (i, c) in q.iter().enumerate() {
                    let key = Id::new(("scan corner", i));
                    let to = at.min + vec2(c.x * at.width(), c.y * at.height());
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
            ui.painter().text(room.center() - l.size * 0.5, &l, Color::white(0.6));
        }

        if shell::circle(ui, m.leading(0), Id::new("scan close"), Symbol::Icon(Icon::Close), "Close", false, true) {
            out = Out::Close;
        }
        let torch = m.leading(1);
        if shell::circle(ui, torch, Id::new("scan torch"), Symbol::Icon(Icon::Flash), "Flash", live.torch, false) {
            live.torch = !live.torch;
            crate::host::camera_torch(ui.ctx, live.torch);
        }
        let end = m.trailing(0);
        let mode = Rect { min: vec2(end.max.x - 96.0, end.min.y), max: end.max };
        ui.in_rect("scan mode", mode, |ui| {
            let label = if live.manual { "Manual" } else { "Auto" };
            if ui.add(Button::new(label).width(96.0)).clicked() {
                live.manual = !live.manual;
            }
        });

        // The foot: the newest page, the shutter, Save.
        let y = area.max.y - 56.0;
        let thumb = Rect::from_center_size(vec2(screen.min.x + m.side + 28.0, y), vec2(52.0, 68.0));
        if let Some(id) = last {
            let whole = rust_glass::rect(0.0, 0.0, 1.0, 1.0);
            ui.painter().image(thumb, 8.0, id, whole, Color::WHITE);
        } else if pages > 0 {
            ui.painter().fill(thumb, 8.0, Color::white(0.85));
        }
        if pages > 0 {
            let badge = Rect::from_center_size(vec2(thumb.max.x, thumb.min.y), Vec2::splat(22.0));
            let l = ui.layout_text(&pages.to_string(), &TextStyle::new(12.0).weight(Weight::Bold));
            let accent = ui.ctx.theme.accent;
            let mut p = ui.painter();
            p.fill(badge, Corner::Capsule, accent);
            p.text(badge.center() - l.size * 0.5, &l, Color::WHITE);
        }

        let shutter = Rect::from_center_size(vec2(screen.center().x, y), Vec2::splat(74.0));
        let id = ui.make_id("scan shutter");
        let r = ui.interact(id, shutter, Sense::Click);
        if let Some(n) = ui.access(id, Role::Button, shutter) {
            n.label("Take page");
        }
        let sink = flat_press(ui.ctx, &r);
        let ready = if live.shooting || live.image.is_none() { 0.45 } else { 1.0 };
        let mut p = ui.painter();
        p.stroke(shutter, Corner::Capsule, 3.5, Color::white(ready));
        p.fill(Rect::from_center_size(shutter.center(), Vec2::splat(60.0 * sink)), Corner::Capsule, Color::white(ready));
        if r.clicked {
            live.shoot(ui.ctx);
        }

        if pages > 0 {
            let w = 104.0;
            let save = Rect::from_center_size(vec2(screen.max.x - m.side - w * 0.5, y), vec2(w, shell::BUTTON));
            ui.in_rect("scan done", save, |ui| {
                if ui.add(Button::new(crate::i18n::tr("common_done")).prominent().width(w)).clicked() {
                    out = Out::Done;
                }
            });
        }
    });
    if ctx.input.take_key(Key::Escape) {
        out = Out::Close;
    }
    out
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
}
