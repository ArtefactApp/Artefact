//! The QR scanner: a dark viewfinder with four corner brackets, a prompt and
//! Scan from image; a decoded code opens a dialog that names what it holds
//! and offers what fits (open a link, copy the text).
//!
//! There is no camera on a desktop, so the screen is built on a mock: Scan
//! from image reads a sample picture (links, Wi-Fi, a contact, plain text, in
//! turn) through the very reader the phone uses ([`crate::kit::qr`], `rqrr`),
//! on a worker thread so the frame never waits for it.
//!
//! On Android the camera and the picker are the activity's ([`crate::host`]):
//! `camera_watch` asks for the camera each frame the scanner is on screen (the
//! activity asks for the permission, runs Camera2 at about 640 by 480 and ten
//! frames a second, and stops by itself when the asking stops); the frames
//! (greyscale, upright) come back through `host::take_frame`, are drawn grey in
//! the viewfinder and go to [`State::feed_frame`]. Scan from image opens the
//! system photo picker, and the picked pixels go to [`State::feed_image`].

use std::sync::mpsc::{Receiver, channel};

use rust_glass::geometry::{lerp, smoothstep};
use rust_glass::prelude::*;
use rust_glass::widgets::dialog;

use super::payload::{self, Kind};
use crate::host;
use crate::kit::glyphs::{self, Glyph};
use crate::kit::{qr, rows};
use crate::mock::Data;
use crate::shell::{Nav, Route, ToolKind};

/// How long the sweep takes down and back up, in seconds.
const SWEEP: f64 = 2.8;
/// What the sample picker takes a moment over, in seconds.
const PICKING: f64 = 0.5;

/// What the status line under the prompt says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Status {
    #[default]
    Ready,
    Reading,
    NoCode,
    Failed,
}

impl Status {
    fn text(self, camera: bool) -> &'static str {
        match self {
            Status::Reading => "Scanning image\u{2026}",
            Status::NoCode => crate::i18n::tr("qr_image_empty"),
            Status::Failed => "Couldn\u{2019}t read this image. Try another image.",
            Status::Ready if camera => "",
            Status::Ready => crate::i18n::tr("qr_camera_unavailable"),
        }
    }
}

/// What a worker found in a picture.
enum Found {
    Code(String),
    Nothing,
    Broken,
}

pub struct State {
    /// The last text put in the scan history.
    recorded: Option<String>,
    /// The torch and the zoom asked of the camera.
    torch: bool,
    zoom: f32,
    /// When the scanner was last drawn, and since when it has been on screen:
    /// the camera starts once the page has finished sliding in.
    seen_at: f64,
    shown_since: f64,
    camera: bool,
    status: Status,
    /// The decoded text in the result dialog, kept while it folds away.
    result: Option<String>,
    /// The result dialog is open.
    open: bool,
    reading: Option<Receiver<Found>>,
    /// The mock picker is "choosing": when the sample arrives.
    picking_until: Option<f64>,
    /// Which sample the mock picker hands over next.
    sample: usize,
    /// When the screen was first drawn, so the sweep starts at its top.
    since: Option<f64>,
    /// The system photo picker is open (Android).
    picking: bool,
    /// The last camera frame, as the viewfinder's picture, and when it came.
    preview: Option<Preview>,
    /// When the camera's pictures began to come, for fading them in.
    lit_at: f64,
    frame_at: f64,
    /// The camera was asked for and not stopped.
    asked: bool,
    /// The camera was stopped as the page left: the last frame stays, still.
    frozen: bool,
    /// Save code: naming the code that was read.
    naming: bool,
    name: String,
}

/// The camera picture in the viewfinder.
struct Preview {
    id: ImageId,
    w: usize,
    h: usize,
}

impl Default for State {
    fn default() -> Self {
        Self {
            recorded: None,
            torch: false,
            zoom: 1.0,
            seen_at: -1.0,
            shown_since: 0.0,
            camera: false,
            status: Status::Ready,
            result: None,
            open: false,
            reading: None,
            picking_until: None,
            sample: 0,
            since: None,
            picking: false,
            preview: None,
            lit_at: 0.0,
            frame_at: 0.0,
            asked: false,
            frozen: false,
            naming: false,
            name: String::new(),
        }
    }
}

impl State {
    /// The camera is running (Android, once its permission is granted).
    pub fn set_camera(&mut self, on: bool) {
        self.camera = on;
    }

    pub fn status(&self) -> Status {
        self.status
    }

    /// The text of the code that was read, while the result is on screen.
    pub fn result(&self) -> Option<&str> {
        self.result.as_deref().filter(|_| self.open)
    }

    /// A picked image's pixels (RGBA, `w` by `h`): read on a worker.
    pub fn feed_image(&mut self, ctx: &mut Context, w: usize, h: usize, rgba: Vec<u8>) {
        self.status = Status::Reading;
        self.read_on_worker(ctx, move || {
            if rgba.len() < w * h * 4 {
                Found::Broken
            } else {
                qr::decode_rgba(w, h, &rgba).map_or(Found::Nothing, Found::Code)
            }
        });
    }

    /// A camera preview frame (greyscale, `w` by `h`). Frames that arrive
    /// while one is being read, or while a result is shown, are dropped.
    pub fn feed_frame(&mut self, ctx: &mut Context, w: usize, h: usize, luma: Vec<u8>) {
        if self.reading.is_some() || self.open {
            return;
        }
        let keep = self.status;
        self.read_on_worker(ctx, move || qr::decode_luma(w, h, &luma).map_or(Found::Nothing, Found::Code));
        // A frame without a code says nothing: the status stays as it was.
        self.status = keep;
    }

    fn read_on_worker(&mut self, ctx: &mut Context, work: impl FnOnce() -> Found + Send + 'static) {
        let (tx, rx) = channel();
        let waker = ctx.waker();
        std::thread::spawn(move || {
            rust_glass::worker_thread();
            let _ = tx.send(work());
            if let Some(w) = waker {
                w.wake();
            }
        });
        self.reading = Some(rx);
    }

    /// What the activity left: camera frames and the picker's answer.
    fn poll_host(&mut self, ctx: &mut Context) {
        if !host::ANDROID {
            return;
        }
        // Starting the camera while the page still slides in stalls the slide:
        // it starts once the scanner has been on screen for a moment.
        if ctx.time - self.seen_at > 0.5 {
            self.shown_since = ctx.time;
            self.frozen = false;
            self.camera = false;
        }
        self.seen_at = ctx.time;
        // While the page slides in or out it holds still: no new picture and
        // no sweep, so the slide's cached layer stays valid. The camera is
        // stopped the moment the page starts leaving, not when the watch runs out.
        if crate::shell::page_moving() {
            if self.asked {
                host::camera_stop(ctx);
                self.asked = false;
                self.frozen = self.camera;
                self.camera = false;
            }
            return;
        }
        if ctx.time - self.shown_since < 0.45 {
            ctx.request_repaint();
            return;
        }
        host::camera_watch(ctx);
        self.asked = true;
        self.frozen = false;
        if let Some(f) = host::take_frame() {
            if !self.camera {
                self.lit_at = ctx.time;
            }
            self.camera = true;
            self.frame_at = ctx.time;
            // The RGBA buffer comes back from the last upload: no allocation per frame.
            let mut rgba = ctx.take_recycled_image_buffer().unwrap_or_default();
            rgba.clear();
            rgba.reserve(f.luma.len() * 4);
            rgba.extend(f.luma.iter().flat_map(|v| [*v, *v, *v, 255]));
            let (w, h) = (f.w, f.h);
            match &self.preview {
                Some(p) => ctx.update_image(p.id, w as u32, h as u32, rgba),
                None => {
                    let id = ctx.add_dynamic_image(w as u32, h as u32, rgba);
                    self.preview = Some(Preview { id, w, h });
                }
            }
            if let Some(p) = &mut self.preview {
                (p.w, p.h) = (w, h);
            }
            self.feed_frame(ctx, w, h, f.luma);
        } else if self.camera && ctx.time - self.frame_at > 1.5 {
            // Frames stopped (the app was away, or the camera failed).
            self.camera = false;
        }
        if self.camera {
            ctx.request_repaint();
        }
        if let Some(p) = host::take_picked() {
            self.picking = false;
            match p {
                host::Picked::Image { w, h, rgba } => self.feed_image(ctx, w, h, rgba),
                host::Picked::Cancelled => self.status = Status::Ready,
                host::Picked::Failed => {
                    self.status = Status::Failed;
                    ctx.haptic(Feel::Reject);
                }
            }
        }
    }

    /// The sample picture of the mock picker: a code, or (the last one) none.
    fn sample_picture(&mut self) -> (usize, usize, Vec<u8>) {
        const SAMPLES: [&str; 4] = [
            "https://artefact.app/qr",
            "WIFI:T:WPA;S:Studio guest;P:artefact-2026;;",
            "BEGIN:VCARD\r\nVERSION:3.0\r\nN:Asha Rao;;;;\r\nFN:Asha Rao\r\nTEL:+91 98450 12345\r\nEND:VCARD\r\n",
            "Meet at the north gate at 9.",
        ];
        let text = SAMPLES[self.sample % SAMPLES.len()];
        self.sample += 1;
        let code = qr::Matrix::encode(text).expect("a sample fits a code");
        let (w, h, luma) = code.render(5, 4);
        let rgba = luma.iter().flat_map(|v| [*v, *v, *v, 255]).collect();
        (w, h, rgba)
    }

    /// Takes what a worker found and, when it is time, the mock picker's
    /// sample.
    fn poll(&mut self, ctx: &mut Context) {
        self.poll_host(ctx);
        if self.picking_until.is_some_and(|t| ctx.time >= t) {
            self.picking_until = None;
            let (w, h, rgba) = self.sample_picture();
            self.feed_image(ctx, w, h, rgba);
        }
        let Some(rx) = &self.reading else { return };
        match rx.try_recv() {
            Ok(Found::Code(text)) => {
                self.reading = None;
                self.status = Status::Ready;
                self.result = Some(text);
                self.open = true;
                crate::host::beep(ctx);
                ctx.haptic(Feel::Confirm);
            }
            Ok(Found::Nothing) => {
                self.reading = None;
                // A camera frame without a code is not news.
                if self.status == Status::Reading {
                    self.status = Status::NoCode;
                    ctx.haptic(Feel::Reject);
                }
            }
            Ok(Found::Broken) | Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.reading = None;
                self.status = Status::Failed;
                ctx.haptic(Feel::Reject);
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
        }
        if self.reading.is_some() || self.picking_until.is_some() {
            ctx.request_repaint();
        }
    }
}

/// Draws the scanner into `area`.
pub fn show(st: &mut State, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data) {
    st.poll(ctx);
    // A new code goes in the history, when the owner keeps one (newest first, 100).
    if data.qr_keep_history
        && let Some(text) = st.result.clone().filter(|t| st.recorded.as_deref() != Some(t.as_str()))
    {
        data.qr_history.retain(|h| *h != text);
        data.qr_history.insert(0, text.clone());
        data.qr_history.truncate(100);
        st.recorded = Some(text);
    }
    // The sweep starts once the page is at rest: moving with the page, it
    // drew the page's cached layer, and every glass on it, again on every
    // frame of the slide.
    // (A page leaving is drawn with its time stopped: dt is 0 then.)
    if crate::shell::page_moving() && ctx.dt > 0.0 {
        st.since = Some(ctx.time);
    }
    let since = *st.since.get_or_insert(ctx.time);
    let mut back = false;
    let mut make = false;
    let mut pick = false;
    region(ctx, "qr scanner", area, |ui| {
        let screen = ui.ctx.screen;
        // The dark the camera shows in.
        let mut p = ui.painter();
        p.clip = Rect::EVERYTHING;
        p.gradient(screen, 0.0, Color::gray(0.1), Color::gray(0.02), vec2(0.0, 1.0));

        let w = area.width();
        // The title in the middle of the top bar; Back at the left.
        let bar = Rect::from_min_size(area.min + vec2(0.0, 8.0), vec2(w, 48.0));
        let title = ui.layout_text(crate::i18n::tr("qr_scanner"), &TextStyle::new(17.0).weight(Weight::Semibold));
        ui.painter().text(
            vec2(bar.center().x - title.size.x * 0.5, bar.center().y - title.size.y * 0.5),
            &title,
            Color::WHITE,
        );
        back = ui
            .in_rect("qr back", Rect::from_min_size(bar.min + vec2(16.0, 2.0), vec2(44.0, 44.0)), |ui| {
                ui.add(Button::icon_only(Icon::ChevronLeft).back_beat())
            })
            .clicked;

        // The maker of codes, at the other end of the bar: an icon on a phone
        // (the title keeps the middle), the pill on a wide window.
        make = if w < 600.0 {
            let slot = Rect::from_min_size(vec2(bar.max.x - 16.0 - 44.0, bar.min.y + 2.0), vec2(44.0, 44.0));
            let r = ui.in_rect("qr make", slot, |ui| ui.add(Button::icon_only(Icon::Plus)));
            if let Some(node) =
                ui.access(Id::new("qr make code"), rust_glass::accessibility::Role::Button, slot)
            {
                node.label("Make a code");
            }
            r.clicked
        } else {
            ui.in_rect(
                "qr make",
                Rect::from_min_size(vec2(bar.max.x - 16.0 - 112.0, bar.min.y + 7.0), vec2(112.0, 34.0)),
                |ui| ui.add(Button::new("Make a code").small().width(112.0)),
            )
            .clicked
        };

        // The viewfinder, a little above the middle.
        let side = (w * 0.7).clamp(200.0, 300.0);
        let view = Rect::from_center_size(
            vec2(area.center().x, area.min.y + (area.height() * 0.40).max(side * 0.5 + 72.0)),
            Vec2::splat(side),
        );
        let t = ui.ctx.time - since;
        // The camera's pictures fade in as they begin; a frozen one stays.
        let lit = if st.frozen { 1.0 } else { smoothstep(0.0, 0.25, (ui.ctx.time - st.lit_at) as f32) };
        if st.camera && lit < 1.0 {
            ui.ctx.request_repaint();
        }
        viewfinder(ui, view, st.camera, st.frozen, st.preview.as_ref(), t, lit);

        // The prompt and the status.
        let prompt = ui.layout_text(
            crate::i18n::tr("qr_scan_prompt"),
            &TextStyle::new(16.0).weight(Weight::Medium).align(TextAlign::Center).wrap(w - 64.0),
        );
        let y = view.max.y + 28.0;
        ui.painter().text(vec2(area.center().x - prompt.size.x * 0.5, y), &prompt, Color::white(0.92));
        let note = st.status.text(st.camera);
        if !note.is_empty() {
            let l = ui.layout_text(note, &TextStyle::new(14.0).align(TextAlign::Center).wrap(w - 64.0));
            ui.painter().text(
                vec2(area.center().x - l.size.x * 0.5, y + prompt.size.y + 8.0),
                &l,
                Color::white(0.55),
            );
        }

        // The torch and the zoom, above the foot, while the camera is on.
        if !st.camera {
            (st.torch, st.zoom) = (false, 1.0);
        }
        if st.camera {
            let bw = (w - 48.0).min(320.0);
            let row = Rect::from_center_size(vec2(area.center().x, area.max.y - 24.0 - 52.0 - 14.0 - 22.0), vec2(bw, 44.0));
            let before = (st.torch, st.zoom);
            ui.in_rect("qr camera tools", row, |ui| {
                ui.spacing = 12.0;
                ui.horizontal(|ui| {
                    // The screen is dark whatever the theme: a pale disc under the torch.
                    ui.painter().fill(Rect::from_min_size(row.min, Vec2::splat(44.0)), Corner::Capsule, Color::white(0.16));
                    let mut b = Button::icon_only(Icon::Flash);
                    if st.torch {
                        b = b.prominent();
                    }
                    if ui.add(b).clicked {
                        st.torch = !st.torch;
                    }
                    ui.add(Slider::new(&mut st.zoom, 1.0..=5.0).width(bw - 56.0).track_color(Color::white(0.3)));
                });
            });
            if st.torch != before.0 {
                host::torch(ui.ctx, st.torch);
                ui.ctx.haptic(Feel::Tap);
            }
            if (st.zoom - before.1).abs() > 0.01 {
                host::zoom(ui.ctx, st.zoom);
            }
        }

        // Scan from image, at the foot.
        let busy = st.status == Status::Reading;
        let bw = (w - 48.0).min(320.0);
        let slot = Rect::from_center_size(vec2(area.center().x, area.max.y - 24.0 - 26.0), vec2(bw, 52.0));
        ui.in_rect("qr from image", slot, |ui| {
            let r = ui
                .add_enabled(!busy, |ui| ui.add(Button::new(crate::i18n::tr("qr_from_image")).icon(Icon::Photo).width(bw)));
            pick = r.clicked;
        });
    });

    if pick {
        st.status = Status::Reading;
        if host::ANDROID {
            // The system photo picker answers through `host::take_picked`.
            st.picking = true;
            host::pick_image(ctx);
        } else {
            // The system picker takes a moment on a phone; the mock does too.
            st.picking_until = Some(ctx.time + PICKING);
        }
        ctx.haptic(Feel::Tap);
    }
    if back {
        nav.back();
    }
    if make {
        nav.push(Route::ToolScreen(ToolKind::Qr));
    }
    result_dialog(st, ctx, data);
}

/// The corner brackets, the placeholder or the live look, and the sweep.
fn viewfinder(ui: &mut Ui, view: Rect, camera: bool, frozen: bool, preview: Option<&Preview>, t: f64, lit: f32) {
    // Where the preview would be.
    ui.painter().fill(view, 30.0, Color::white(0.05));
    if let (true, Some(p)) = (camera || frozen, preview) {
        // The frame, grey, cropped to the square of the viewfinder.
        let (w, h) = (p.w as f32, p.h as f32);
        let uv = if h >= w {
            let m = (1.0 - w / h) * 0.5;
            Rect { min: vec2(0.0, m), max: vec2(1.0, 1.0 - m) }
        } else {
            let m = (1.0 - h / w) * 0.5;
            Rect { min: vec2(m, 0.0), max: vec2(1.0 - m, 1.0) }
        };
        ui.painter().image(view, 30.0, p.id, uv, Color::white(0.9).alpha(0.9 * lit));
    }
    if camera {
        // One calm sweep, down and back, easing at both ends.
        let phase = ((t / SWEEP) % 1.0) as f32;
        let tri = 1.0 - (2.0 * phase - 1.0).abs();
        let y = lerp(view.min.y + 22.0, view.max.y - 22.0, smoothstep(0.0, 1.0, tri));
        let mut p = ui.painter();
        // The line, with a soft glow that fades away on both sides of it.
        let (x0, x1) = (view.min.x + 28.0, view.max.x - 28.0);
        let glow = 26.0;
        p.gradient(
            Rect { min: vec2(x0, y - glow), max: vec2(x1, y) },
            0.0,
            Color::white(0.0),
            Color::white(0.13),
            vec2(0.0, 1.0),
        );
        p.gradient(
            Rect { min: vec2(x0, y), max: vec2(x1, y + glow) },
            0.0,
            Color::white(0.13),
            Color::white(0.0),
            vec2(0.0, 1.0),
        );
        p.fill(
            Rect::from_center_size(vec2(view.center().x, y), vec2(x1 - x0, 2.0)),
            Corner::Capsule,
            Color::white(0.85),
        );
        ui.ctx.request_repaint();
    } else if !frozen {
        // No camera: the glyph of the scanner, dim. (Frozen: the page slides
        // with the last frame, still, and no sweep.)
        glyphs::draw(ui, view.center(), 64.0, Glyph::QrScan, Color::white(0.16));
    }
    // Each corner: a quarter circle of radius `r`, and an arm of `arm` more
    // along each edge.
    let arm = 22.0;
    let r = 30.0;
    let width = 4.0;
    let c = Color::white(0.96);
    let mut p = ui.painter();
    let (a, b) = (view.min, view.max);
    use std::f32::consts::{FRAC_PI_2, PI};
    // Top left, top right, bottom right, bottom left: an arc and two arms.
    p.arc(vec2(a.x + r, a.y + r), r, width, PI, FRAC_PI_2, c, c);
    p.line(vec2(a.x, a.y + r), vec2(a.x, a.y + r + arm), width, c);
    p.line(vec2(a.x + r, a.y), vec2(a.x + r + arm, a.y), width, c);
    p.arc(vec2(b.x - r, a.y + r), r, width, PI * 1.5, FRAC_PI_2, c, c);
    p.line(vec2(b.x, a.y + r), vec2(b.x, a.y + r + arm), width, c);
    p.line(vec2(b.x - r, a.y), vec2(b.x - r - arm, a.y), width, c);
    p.arc(vec2(b.x - r, b.y - r), r, width, 0.0, FRAC_PI_2, c, c);
    p.line(vec2(b.x, b.y - r), vec2(b.x, b.y - r - arm), width, c);
    p.line(vec2(b.x - r, b.y), vec2(b.x - r - arm, b.y), width, c);
    p.arc(vec2(a.x + r, b.y - r), r, width, FRAC_PI_2, FRAC_PI_2, c, c);
    p.line(vec2(a.x, b.y - r), vec2(a.x, b.y - r - arm), width, c);
    p.line(vec2(a.x + r, b.y), vec2(a.x + r + arm, b.y), width, c);
}

/// The colour of a kind's tile.
fn tone(kind: Kind) -> Color {
    match kind {
        Kind::Link => Color::BLUE,
        Kind::Wifi => Color::TEAL,
        Kind::Contact | Kind::Phone | Kind::Sms => Color::GREEN,
        Kind::Email => Color::INDIGO,
        Kind::Location => Color::RED,
        Kind::Event => Color::ORANGE,
        Kind::Text => Color::PURPLE,
    }
}

/// What was read: what it is, the text, and what can be done with it.
fn result_dialog(st: &mut State, ctx: &mut Context, data: &mut Data) {
    let mut open = st.open;
    let text = st.result.clone().unwrap_or_default();
    let kind = Kind::of(&text);
    // A code must not be able to send the activity a host command.
    let link = payload::web_link(&text).filter(|u| !host::is_command(u));
    let mut act = None;
    dialog::modal(ctx, Id::new("qr result"), &mut open, 320.0, |ui| {
        ui.spacing = 12.0;
        ui.align = Align::Center;
        let tile = ui.allocate(Vec2::splat(rows::TILE + 8.0));
        rows::icon_tile(ui, tile.center(), kind.icon(), tone(kind));
        let ink = ui.surface.text_color();
        let headline = payload::headline(&text);
        ui.styled_text(
            &headline,
            TextStyle::new(17.0).weight(Weight::Semibold).align(TextAlign::Center),
            ink,
        );
        let soft = ui.surface.secondary_color();
        ui.styled_text(kind.label(), TextStyle::new(13.0).align(TextAlign::Center), soft);
        ui.align = Align::Start;
        // The text itself, as read.
        let w = ui.available_width();
        let body = ui.layout_text(&text, &TextStyle::new(14.0).wrap(w - 24.0).max_lines(5));
        let box_ = ui.allocate(vec2(w, body.size.y + 20.0));
        ui.painter().fill(box_, 14.0, ink.fade(0.07));
        ui.painter().text(box_.min + vec2(12.0, 10.0), &body, ink);
        ui.space(2.0);
        let gap = 10.0;
        let each = (w - gap) / 2.0;
        if link.is_some() && ui.add(Button::new(crate::i18n::tr("sheet_open_link")).icon(Icon::Link).prominent().width(w)).clicked {
            act = Some(Act::Open);
        }
        ui.spacing = gap;
        if ui.add(Button::new("Save code").icon(Icon::Plus).width(w)).clicked {
            act = Some(Act::Save);
        }
        ui.horizontal(|ui| {
            if ui.add(Button::new(crate::i18n::tr("common_done")).width(each)).clicked {
                act = Some(Act::Done);
            }
            let mut copy = Button::new(crate::i18n::tr("viewer_copy_text")).icon(Icon::Copy).width(each);
            if link.is_none() {
                copy = copy.prominent();
            }
            if ui.add(copy).clicked {
                act = Some(Act::Copy);
            }
        });
    });
    match act {
        Some(Act::Open) => {
            if let Some(url) = link {
                ctx.host_commands.push(rust_glass::context::HostCommand::OpenUrl(url));
            }
            open = false;
        }
        Some(Act::Copy) => {
            ctx.copy_text(text);
            ctx.toast(Some(Icon::Check), crate::i18n::tr("msg_copied"));
            ctx.haptic(Feel::Tap);
            open = false;
        }
        Some(Act::Done) => open = false,
        Some(Act::Save) => {
            st.naming = true;
            st.name = payload::headline(&text).chars().take(100).collect();
            open = false;
        }
        None => {}
    }
    name_dialog(st, ctx, data);
    // The text stays until the next code: the dialog folds away over it.
    st.open = open;
}

enum Act {
    Save,
    Open,
    Copy,
    Done,
}

/// Save code: the name the code is kept under in the library.
fn name_dialog(st: &mut State, ctx: &mut Context, data: &mut Data) {
    if !crate::kit::showing(ctx, Id::new("qr save code"), st.naming) {
        return;
    }
    let mut open = st.naming;
    let mut name = st.name.clone();
    let mut answer = None;
    dialog::modal(ctx, Id::new("qr save code"), &mut open, 320.0, |ui| {
        ui.spacing = 12.0;
        let ink = ui.surface.text_color();
        ui.styled_text("Save code", TextStyle::new(17.0).weight(Weight::Semibold), ink);
        let w = ui.available_width();
        ui.add(TextEdit::new(&mut name).hint(crate::i18n::tr("voice_name_hint")).width(w));
        let gap = 10.0;
        let each = (w - gap) / 2.0;
        ui.spacing = gap;
        ui.horizontal(|ui| {
            if ui.add(Button::new(crate::i18n::tr("common_cancel")).width(each)).clicked {
                answer = Some(false);
            }
            if ui.add(Button::new(crate::i18n::tr("common_save")).prominent().width(each)).clicked {
                answer = Some(true);
            }
        });
    });
    st.name = name.clone();
    if answer == Some(true)
        && let Some(content) = st.result.clone()
    {
        let id = data.new_id();
        let name = name.trim();
        data.qr_library.push(crate::mock::SavedQr {
            id,
            name: if name.is_empty() { payload::headline(&content) } else { name.chars().take(100).collect() },
            content,
            favorite: false,
            style: super::Style::default(),
        });
        ctx.haptic(Feel::Confirm);
        ctx.toast(Some(Icon::Check), crate::i18n::tr("qr_saved"));
    }
    if answer.is_some() || !open {
        st.naming = false;
    }
}
