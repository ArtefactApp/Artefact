//! My QR code: a sheet with the owner's contact as a QR code (name, the code,
//! the phone, email and link it holds), Edit, Save and Share. The first time
//! it asks for the details; they are kept in `data.contact`.
//!
//! The code is not just shown. When the sheet has risen, a distortion wave of
//! the library runs up through it from the buttons (the payment demo's wave,
//! calmer), and each line of the code appears as the front passes it. The same
//! happens when the details change and Show my QR code is tapped: once per
//! code, never on a loop.

use rust_glass::geometry::smoothstep;
use rust_glass::prelude::*;
use rust_glass::wave::{DistortionWave, WavePalette, WaveStyle, WaveType};
use rust_glass::widgets::dialog;

use super::payload;
use crate::host;
use crate::kit::qr::Matrix;
use crate::mock::{Contact, Data};

/// The sheet's width.
const WIDTH: f32 = 380.0;
/// The most the code and its plate may take, and the empty modules round it.
const PLATE_MAX: f32 = 232.0;
const QUIET: usize = 4;
/// How long after the sheet opens the wave starts: the sheet has risen.
const RISEN: f64 = 0.42;
/// How long a line takes to come in once the front has passed it.
const COME_IN: f64 = 0.6;
/// Heights of the pieces of the sheet, for its own height.
const TITLE: f32 = 24.0;
const BUTTON: f32 = 48.0;
const FRAME: f32 = 34.0 + 20.0;

/// The wave's part of the story.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Phase {
    /// No code on the sheet (closed, or asking for the details).
    #[default]
    Idle,
    /// The sheet is rising; the wave starts in a moment.
    Waiting,
    /// The wave is crossing: lines appear as it passes them.
    Waving,
    /// The wave is over; everything is shown.
    Settled,
}

pub struct MyQr {
    open: bool,
    /// The details are being asked for.
    editing: bool,
    draft: Contact,
    /// The code on the sheet, and what it was made of.
    code: Option<Matrix>,
    shown: Contact,
    phase: Phase,
    opened_at: Option<f64>,
    wave: DistortionWave,
    /// When the front first passed each line: the rows of the code, then the
    /// name, the caption and the three lines of details. Negative: not yet.
    seen: Vec<f64>,
    /// How much of each row of the code shows this frame.
    rows: Vec<f32>,
    /// Where the buttons were drawn last: the wave leaves from there.
    buttons: Rect,
    /// The sheet's height, moving between the form's and the card's.
    height: Spring,
    /// The height is set at once, not moved to: the sheet was just opened.
    snap_height: bool,
}

impl Default for MyQr {
    fn default() -> Self {
        Self {
            open: false,
            editing: true,
            draft: Contact::default(),
            code: None,
            shown: Contact::default(),
            phase: Phase::Idle,
            opened_at: None,
            wave: DistortionWave::new(reveal_wave()),
            seen: Vec::new(),
            rows: Vec::new(),
            buttons: Rect::NOTHING,
            height: Spring::new(0.0),
            snap_height: true,
        }
    }
}

/// The library's vertical wave, quieter: a short gather, a gentle lens, few
/// sparks, in the ocean palette.
fn reveal_wave() -> WaveStyle {
    let mut style = WaveStyle::new(WaveType::Vertical);
    style.anticipation = 0.3;
    style.travel = 3.0;
    style.amplitude = 24.0;
    style.swell = 14.0;
    style.particle_count = 28;
    style.palette = WavePalette::ocean();
    style
}

impl MyQr {
    /// Opens the sheet: on the card when details are saved, on the form when
    /// not (the name of the Today page is offered).
    pub fn open(&mut self, data: &Data) {
        self.open = true;
        self.snap_height = true;
        self.opened_at = None;
        self.wave.reset();
        self.draft = data.contact.clone();
        if self.draft.name.trim().is_empty() {
            self.draft.name = data.owner_name.clone();
        }
        self.editing = data.contact.name.trim().is_empty();
        if self.editing {
            self.code = None;
            self.phase = Phase::Idle;
        } else {
            self.set_code(&data.contact);
            self.phase = Phase::Waiting;
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// The wave is on screen.
    pub fn waving(&self) -> bool {
        self.wave.is_running()
    }

    /// The details are being asked for.
    pub fn is_editing(&self) -> bool {
        self.editing
    }

    fn set_code(&mut self, contact: &Contact) {
        self.code = Matrix::encode(&payload::vcard(contact));
        self.shown = contact.clone();
        // Rows of the code, then name, caption and three lines of details.
        self.seen.clear();
        self.seen.resize(self.code.as_ref().map_or(0, Matrix::size) + 5, -1.0);
    }

    /// How much of the line in `slot`, centred at `at`, shows: nothing until
    /// the wave's front has passed it, then it comes in over a moment.
    fn reveal(&mut self, slot: usize, at: Vec2, now: f64) -> f32 {
        match self.phase {
            Phase::Settled => 1.0,
            Phase::Idle | Phase::Waiting => 0.0,
            Phase::Waving => {
                let Some(seen) = self.seen.get_mut(slot) else { return 1.0 };
                if *seen < 0.0 && self.wave.reached(at) {
                    *seen = now;
                }
                if *seen < 0.0 { 0.0 } else { smoothstep(0.0, COME_IN as f32, (now - *seen) as f32) }
            }
        }
    }

    /// Sets the wave off from `source`, leaning towards `focus` (where the
    /// button was pressed).
    fn start_wave(&mut self, source: Rect, focus: Option<Vec2>) {
        self.seen.iter_mut().for_each(|s| *s = -1.0);
        self.wave.start(source, focus);
        self.phase = Phase::Waving;
    }
}

/// Draws the sheet and its wave for one frame.
pub fn show(st: &mut MyQr, ctx: &mut Context, data: &mut Data) {
    let now = ctx.time;
    st.wave.light = !ctx.theme.dark;
    if st.open && st.opened_at.is_none() {
        st.opened_at = Some(now);
    }
    // The first code of the sheet waits for the sheet to rise.
    if st.phase == Phase::Waiting
        && st.opened_at.is_some_and(|at| now - at >= RISEN)
        && st.buttons.width() > 1.0
    {
        let source = st.buttons;
        st.start_wave(source, None);
    }

    // Its height follows what it holds, smoothly; at first it is simply right.
    let ppp = ctx.pixels_per_point;
    let target = st.height_for(ppp);
    if std::mem::take(&mut st.snap_height) {
        st.height = Spring::new(target);
    }
    if st.height.step_within(target, ctx.tuning(Tuning::new(0.38, 1.0)), ctx.dt, 0.05) {
        ctx.request_repaint();
    }

    let was_open = st.open;
    let mut open = st.open;
    let mut act = Act::None;
    let height = st.height.value;
    // A scrim under the sheet, over the desk: the library's own dim is light,
    // and the desk's cards must not read through the sheet.
    let dim = ctx.animate(Id::new("my qr scrim"), open as u32 as f32, Tuning::new(0.35, 1.0));
    if dim > 0.003 {
        let layer = ctx.layer(Id::new("my qr scrim layer"), Order::Window);
        let screen = ctx.screen;
        let mut p = ctx.painter(layer, screen.expand(64.0));
        p.fill(screen.expand(64.0), 0.0, Color::black(0.34 * dim.clamp(0.0, 1.0)));
        ctx.request_repaint();
    }
    let width = WIDTH.min(ctx.screen.width() - 28.0);
    dialog::sheet(ctx, Id::new("my qr sheet"), &mut open, width, height, |ui| {
        act = body(st, ui, ppp);
    });
    st.open = open;
    if was_open && !open {
        st.wave.reset();
        st.phase = Phase::Idle;
    }

    match act {
        Act::None => {}
        Act::Show { source, focus } => {
            let contact = Contact {
                name: st.draft.name.trim().to_string(),
                phone: st.draft.phone.trim().to_string(),
                email: st.draft.email.trim().to_string(),
                link: st.draft.link.trim().to_string(),
            };
            data.contact = contact.clone();
            st.set_code(&contact);
            st.editing = false;
            st.start_wave(source, focus);
            ctx.haptic(Feel::Press);
        }
        Act::Edit => {
            st.draft = data.contact.clone();
            st.editing = true;
            st.wave.reset();
            st.phase = Phase::Idle;
            ctx.haptic(Feel::Tap);
        }
        Act::Save => save(st, ctx, data),
        Act::Share => share(st, ctx, data),
    }

    // The wave, over everything, and what it brings.
    let ev = st.wave.show(ctx);
    if ev.launched {
        ctx.haptic(Feel::Rise);
    }
    if ev.finished == Some(true) {
        st.phase = Phase::Settled;
    }
    if st.phase == Phase::Waiting || st.wave.is_running() {
        ctx.request_repaint();
    }
}

/// What the buttons of the sheet asked for.
enum Act {
    None,
    Show { source: Rect, focus: Option<Vec2> },
    Edit,
    Save,
    Share,
}

/// Writes the code as a PNG in `share/` of the app's files (what the share
/// sheet and the gallery read), and returns where.
fn write_png(st: &MyQr, data: &Data) -> Option<std::path::PathBuf> {
    let png = st.code.as_ref().and_then(|m| m.png(12))?;
    let dir = data.data_dir.clone().unwrap_or_else(std::env::temp_dir).join("share");
    std::fs::create_dir_all(&dir).ok()?;
    let file = dir.join("my-qr.png");
    std::fs::write(&file, &png).ok()?;
    Some(file)
}

/// Save: the picture goes to the gallery (Android) or the Pictures folder.
fn save(st: &mut MyQr, ctx: &mut Context, data: &Data) {
    let Some(file) = write_png(st, data) else {
        ctx.toast(Some(Icon::Warning), "Couldn\u{2019}t make the QR image.");
        ctx.haptic(Feel::Reject);
        return;
    };
    ctx.haptic(Feel::Confirm);
    host::save_image(ctx, &file, "my-qr.png");
}

/// Share: the platform's share sheet takes the PNG and the contact text.
fn share(st: &mut MyQr, ctx: &mut Context, data: &Data) {
    let Some(file) = write_png(st, data) else {
        ctx.toast(Some(Icon::Warning), "Couldn\u{2019}t make the QR image.");
        ctx.haptic(Feel::Reject);
        return;
    };
    ctx.haptic(Feel::Tap);
    host::share(ctx, &file, "image/png", &payload::vcard(&st.shown));
}

impl MyQr {
    /// The sheet's height for what it holds now.
    fn height_for(&self, ppp: f32) -> f32 {
        if self.editing || self.code.is_none() {
            // Title, the hint, four fields, the button.
            return FRAME + TITLE + 10.0 + 44.0 + 4.0 * 58.0 + 10.0 + BUTTON;
        }
        let lines =
            [&self.shown.phone, &self.shown.email, &self.shown.link].iter().filter(|s| !s.is_empty()).count();
        let (plate, _) = self.plate(ppp);
        FRAME + TITLE + 10.0 + 28.0 + 20.0 + 12.0 + plate + 12.0 + lines as f32 * 22.0 + 16.0 + BUTTON
    }

    /// The plate under the code and the size of a module on it.
    fn plate(&self, ppp: f32) -> (f32, f32) {
        match &self.code {
            Some(m) => {
                let module = m.module_for(PLATE_MAX, QUIET, ppp);
                ((m.size() + 2 * QUIET) as f32 * module, module)
            }
            None => (PLATE_MAX, 1.0),
        }
    }
}

/// The sheet's content.
fn body(st: &mut MyQr, ui: &mut Ui, ppp: f32) -> Act {
    // A frosted wash over the glass, so the fields and text sit on a calm,
    // even ground whatever is behind the sheet.
    let sheet = {
        let a = ui.available();
        Rect { min: a.min - vec2(24.0, 34.0), max: vec2(a.max.x + 24.0, a.max.y + 20.0) }
    };
    let wash = if ui.ctx.theme.dark { Color::gray(0.10).fade(0.72) } else { Color::gray(0.97).fade(0.74) };
    ui.painter().fill(sheet, 34.0, wash);
    let w = ui.available_width();
    let ink = ui.surface.text_color();
    let soft = ui.surface.secondary_color();
    let now = ui.ctx.time;
    let mut act = Act::None;
    let title = ui.layout_text(crate::i18n::tr("my_qr"), &TextStyle::new(17.0).weight(Weight::Semibold));
    let t = ui.allocate(vec2(w, TITLE));
    ui.painter().text(
        vec2(t.center().x - title.size.x * 0.5, t.center().y - title.size.y * 0.5),
        &title,
        ink,
    );
    ui.space(10.0);

    if st.editing || st.code.is_none() {
        // With the keyboard up the sheet is shorter than the form: the form
        // scrolls inside it, so the button is never cut off.
        ScrollArea::new().id("my qr form").hide_bars().fade(0.0, 18.0).show(ui, |ui| {
            form(st, ui, w, &mut act);
        });
        return act;
    }

    // The card: name, what it is for, the code, the details. Every gap is
    // spelled out, so the sheet's height can be worked out (`height_for`).
    ui.spacing = 0.0;
    let n = st.code.as_ref().map_or(0, Matrix::size);
    let (plate_side, module) = st.plate(ppp);
    let name = ui.layout_text(&st.shown.name, &TextStyle::new(22.0).weight(Weight::Semibold).truncate(w));
    let r = ui.allocate(vec2(w, 28.0));
    let a = st.reveal(n, r.center(), now);
    ui.painter().text(
        vec2(r.center().x - name.size.x * 0.5, r.center().y - name.size.y * 0.5),
        &name,
        ink.fade(a),
    );
    let caption = ui.layout_text(crate::i18n::tr("my_qr_scan"), &TextStyle::new(14.0));
    let r = ui.allocate(vec2(w, 20.0));
    let a = st.reveal(n + 1, r.center(), now);
    ui.painter().text(
        vec2(r.center().x - caption.size.x * 0.5, r.center().y - caption.size.y * 0.5),
        &caption,
        soft.fade(a),
    );
    ui.space(12.0);

    // The plate stays: white paper the code is printed on. The rows of the
    // code come in as the front passes.
    let slot = ui.allocate(vec2(w, plate_side));
    let top_left = snap(vec2(slot.center().x - plate_side * 0.5, slot.min.y), ppp);
    let plate = Rect::from_min_size(top_left, Vec2::splat(plate_side));
    ui.painter().fill(plate, 22.0, Color::WHITE);
    let origin = plate.min + Vec2::splat(QUIET as f32 * module);
    let mid_x = plate.center().x;
    st.rows.clear();
    for row in 0..n {
        let y = origin.y + (row as f32 + 0.5) * module;
        let a = st.reveal(row, vec2(mid_x, y), now);
        st.rows.push(a);
    }
    if let Some(code) = &st.code {
        let rows = &st.rows;
        code.paint(&mut ui.painter(), origin, module, Color::gray(0.07), |r| {
            rows.get(r).copied().unwrap_or(1.0)
        });
    }
    if let Some(node) = ui.access(Id::new("my qr code"), rust_glass::accessibility::Role::Label, plate) {
        node.label("Your QR code, to add you as a contact");
    }
    ui.space(12.0);

    // The details it holds.
    let details = [st.shown.phone.clone(), st.shown.email.clone(), st.shown.link.clone()];
    for (i, text) in details.iter().filter(|s| !s.is_empty()).enumerate() {
        let l = ui.layout_text(text, &TextStyle::new(14.0).truncate(w));
        let r = ui.allocate(vec2(w, 22.0));
        let a = st.reveal(n + 2 + i, r.center(), now);
        ui.painter().text(
            vec2(r.center().x - l.size.x * 0.5, r.center().y - l.size.y * 0.5),
            &l,
            soft.fade(a),
        );
    }
    ui.space(16.0);

    // Edit, Save, Share: the wave leaves from here.
    let gap = 10.0;
    let each = (w - 2.0 * gap) / 3.0;
    let row = ui.allocate(vec2(w, BUTTON));
    st.buttons = row;
    let mut at = row.min.x;
    for (k, (label, icon)) in
        [("Edit", Icon::Pencil), ("Save", Icon::Download), ("Share", Icon::Share)].into_iter().enumerate()
    {
        let cell = Rect::from_min_size(vec2(at, row.min.y), vec2(each, BUTTON));
        at += each + gap;
        let mut button = Button::new(label).icon(icon).width(each);
        if k == 2 {
            button = button.prominent();
        }
        let r = ui.in_rect(("my qr button", k), cell, |ui| ui.add(button));
        if r.clicked {
            act = [Act::Edit, Act::Save, Act::Share].into_iter().nth(k).unwrap_or(Act::None);
        }
    }
    act
}

/// The form: what the code holds, asked for.
fn form(st: &mut MyQr, ui: &mut Ui, w: f32, act: &mut Act) {
    ui.secondary("Choose the contact details to include. They\u{2019}re saved on this device.");
    ui.space(10.0);
    let fields: [(&str, usize); 4] = [
        ("Your name", 100),
        ("Phone (optional)", 50),
        ("Email (optional)", 160),
        ("Profile link (optional)", 240),
    ];
    for (i, (hint, limit)) in fields.into_iter().enumerate() {
        let text = match i {
            0 => &mut st.draft.name,
            1 => &mut st.draft.phone,
            2 => &mut st.draft.email,
            _ => &mut st.draft.link,
        };
        ui.add(TextEdit::new(text).hint(hint).width(w));
        if text.chars().count() > limit {
            *text = text.chars().take(limit).collect();
        }
        ui.space(10.0);
    }
    ui.space(10.0);
    let valid = !st.draft.name.trim().is_empty();
    let r = ui.add_enabled(valid, |ui| ui.add(Button::new(crate::i18n::tr("my_qr_show")).prominent().width(w)));
    if r.clicked {
        *act = Act::Show { source: r.rect, focus: r.pointer };
    }
}

/// `p` on whole device pixels.
fn snap(p: Vec2, ppp: f32) -> Vec2 {
    vec2((p.x * ppp).round() / ppp, (p.y * ppp).round() / ppp)
}
