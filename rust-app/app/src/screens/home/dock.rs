//! The create dock: a glass capsule at the foot of the desk with two glass
//! drops in it, a + and a microphone. The drops behave like the library's
//! split button: they are one liquid, and pull together and part again as
//! they move.
//!
//! The + turns into a cross and fans the ways to make something up out of
//! the dock, one glass capsule each, nearest first: the Kotlin app's ten, in
//! its order. The capsules shrink to fit a short phone (down to 640 points). The microphone's drop
//! widens into the recorder while the + becomes its cancel button; the drops
//! only move, none of them fades.
//!
//! Cost: while the items move, the desk under them is held as one picture
//! (the caller asks with [`State::holds_still`]) and each item is drawn once
//! and moved as a picture, so a frame of the fan is a few quads, not eight
//! glass elements over the whole desk.

use rust_glass::geometry::{lerp, smoothstep};
use rust_glass::input::Key;
use rust_glass::motion;
use rust_glass::prelude::*;
use rust_glass::widgets::press::PressEffect;

use crate::kit::field::Field;
use crate::kit::glyphs::{self, Glyph};
use crate::kit::rows;
use crate::mock::{Category, Data, Stamp, Voice, VoiceId};
use crate::shell::{Nav, Route, ToolKind};

/// Diameter of the pills, and the height of the recorder.
const D: f32 = 52.0;
/// Space between the two pills.
const GAP: f32 = 8.0;
/// Height of a fan capsule, the disc in it and the space between capsules,
/// when there is room for all of them; on a short screen the capsules shrink
/// to [`CHIP_MIN`] and the gap to [`GAP_MIN`].
const CHIP_H: f32 = 54.0;
const CHIP_MIN: f32 = 40.0;
const CHIP_GAP: f32 = 10.0;
const GAP_MIN: f32 = 6.0;
/// Space between the dock capsule and the drops in it.
const PAD: f32 = 6.0;
/// Space between the dock and the nearest item, and the bottom of the screen.
const FAN_GAP: f32 = 14.0;
const BOTTOM: f32 = 18.0;

/// What the dock remembers.
pub struct State {
    /// When the recording started, while one runs.
    recording: Option<f64>,
    /// The microphone, and whether it is really recording (else a mock timer).
    rec: crate::voice::Recorder,
    real: bool,
    /// 0 idle, 1 the recorder.
    morph: Spring,
    /// The create items are out.
    open: bool,
    /// Some item is still on its way, in or out.
    alive: bool,
    /// The search button was tapped: Files opens with its search focused.
    search: bool,
    /// A finger is down on the + or the microphone's drop.
    pressing: bool,
    /// The New folder dialog is open, what was typed, and for how many frames
    /// its field has been asked for focus.
    naming: bool,
    folder_name: String,
    focus: u32,
}

impl Default for State {
    fn default() -> Self {
        Self {
            recording: None,
            rec: crate::voice::Recorder::new(),
            real: false,
            morph: Spring::new(0.0),
            open: false,
            alive: false,
            search: false,
            pressing: false,
            naming: false,
            folder_name: String::new(),
            focus: 0,
        }
    }
}

impl State {
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// The dock is moving the glass around: the desk under it can be held
    /// as one picture until it stops.
    ///
    /// It also holds while a finger is down on the +: a finger is down for a
    /// few frames before the items start to leave, and the desk is put into
    /// its picture then, so the one frame that costs is not the first of the
    /// animation.
    pub fn holds_still(&self) -> bool {
        self.pressing || self.open || self.alive || (self.morph.value > 0.001 && self.morph.value < 0.999)
    }

    pub fn is_recording(&self) -> bool {
        self.recording.is_some()
    }

    /// Whether the search button was tapped since the last call.
    pub fn take_search(&mut self) -> bool {
        std::mem::take(&mut self.search)
    }
}

/// How an item of the fan is drawn.
#[derive(Clone, Copy)]
enum Face {
    Icon(Icon),
    Glyph(Glyph),
}

/// A way to make something: its face, label, colour, what it does (the index
/// `create` knows) and the category that must be shown for it to be offered.
struct Item {
    face: Face,
    label: &'static str,
    color: Color,
    action: usize,
    needs: Option<Category>,
}

/// The ways to make something, top to bottom. The last one is nearest the +.
const ITEMS: [Item; 10] = [
    Item {
        face: Face::Icon(Icon::Pencil),
        label: "New note",
        color: Color::BLUE,
        action: 0,
        needs: Some(Category::Notes),
    },
    Item {
        face: Face::Glyph(Glyph::Checklist),
        label: "To-do list",
        color: Color::TEAL,
        action: 1,
        needs: Some(Category::Todo),
    },
    Item {
        face: Face::Glyph(Glyph::MindMap),
        label: "Mind map",
        color: Color::INDIGO,
        action: 2,
        needs: Some(Category::Notes),
    },
    Item {
        face: Face::Glyph(Glyph::FolderPlus),
        label: "New folder",
        color: Color::GREEN,
        action: 3,
        needs: None,
    },
    Item {
        face: Face::Glyph(Glyph::QrScan),
        label: "QR scanner",
        color: Color::BLUE,
        action: 4,
        needs: None,
    },
    Item { face: Face::Glyph(Glyph::UserRound), label: "My QR", color: Color::TEAL, action: 5, needs: None },
    Item { face: Face::Icon(Icon::Camera), label: "New scan", color: Color::RED, action: 6, needs: None },
    Item { face: Face::Icon(Icon::Folder), label: "Open file", color: Color::PURPLE, action: 7, needs: None },
    Item {
        face: Face::Icon(Icon::Photo),
        label: "Photos to PDF",
        color: Color::ORANGE,
        action: 8,
        needs: None,
    },
    Item { face: Face::Icon(Icon::Copy), label: "Combine files", color: Color::PINK, action: 9, needs: None },
];

/// Narrower windows than this are phones.
const PHONE_WIDTH: f32 = 600.0;
/// What a phone leaves out of the fan: New folder, Photos to PDF, Combine files.
const PHONE_HIDES: [usize; 3] = [3, 8, 9];

/// Draws the dock at the bottom of `area`.
pub fn show(state: &mut State, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data) {
    // The recorder: one calm spring, no bounce.
    let target = state.recording.is_some() as u32 as f32;
    let tuning = ctx.tuning(motion::glass::morph_close_fixed());
    if state.morph.step_within(target, tuning, ctx.dt, 0.002) {
        ctx.request_repaint();
    }
    let t = state.morph.value.clamp(0.0, 1.0);
    // Back or Escape puts the items away before it leaves the screen.
    if state.open && ctx.input.take_key(Key::Escape) {
        state.open = false;
        ctx.haptic(Feel::Fall);
    }

    folder_dialog(state, ctx, data);

    let layer = ctx.layer(Id::new("create dock"), Order::Bar);
    let screen = ctx.screen;
    let mut ui = Ui::new(ctx, layer, Id::new("create dock ui"), screen);
    let ui = &mut ui;

    // The drops. Idle they sit side by side in the capsule, centred;
    // recording, the group widens: the + (now cancel) goes to the left end
    // and the microphone's drop stretches into the recorder.
    // None as the shortcut takes the button away: the drop shrinks into the + and fades.
    let shortcut = data.home_shortcut.min(3);
    let vis = ui.ctx.animate_bool(Id::new("dock shortcut"), shortcut != 3 || state.recording.is_some(), Tuning::new(0.36, 0.95));
    let idle_w = D + (D + GAP) * vis;
    let rec_w = (area.width() - 2.0 * (16.0 + PAD)).min(330.0);
    let w = lerp(idle_w, rec_w, t);
    let left = area.center().x - w * 0.5;
    let top = area.max.y - BOTTOM - PAD - D;
    let plus_rest = Rect::from_min_size(vec2(left, top), Vec2::splat(D));
    let mic_rest = Rect { min: vec2(left + D + GAP * vis, top), max: vec2(left + w, top + D) };
    let mic_here = vis > 0.5;
    let capsule = Rect { min: plus_rest.min - Vec2::splat(PAD), max: mic_rest.max + Vec2::splat(PAD) };
    let recording = state.recording.is_some();
    let open = state.open && !recording;

    // The scrim, under everything of the dock.
    let scrim = ui.ctx.animate_bool(Id::new("dock scrim"), open, Tuning::SNAP);
    if scrim > 0.003 {
        let dark = ui.ctx.theme.dark;
        let a = (if dark { 0.45 } else { 0.24 }) * scrim.clamp(0.0, 1.0);
        ui.painter().fill(screen, 0.0, Color::black(a));
        let tap = ui.interact(
            ui.make_id("dock scrim hit"),
            if open { screen } else { Rect::NOTHING },
            Sense::Click,
        );
        if tap.clicked {
            state.open = false;
            ui.ctx.haptic(Feel::Fall);
        }
    }

    // Interaction.
    let plus = ui.interact(ui.make_id("dock plus"), plus_rest, Sense::Click);
    let mic =
        ui.interact(ui.make_id("dock mic"), if recording || !mic_here { Rect::NOTHING } else { mic_rest }, Sense::Click);
    state.pressing = plus.held || plus.pressed || mic.held || mic.pressed;
    let stop_rest =
        Rect::from_center_size(vec2(mic_rest.max.x - 4.0 - 22.0, mic_rest.center().y), Vec2::splat(44.0));
    let stop = ui.interact(
        ui.make_id("dock stop"),
        if recording && t > 0.8 { stop_rest } else { Rect::NOTHING },
        Sense::Click,
    );
    let plus_gel = PressEffect::update(ui.ctx, &Response { rect: plus_rest, ..plus }, 1.0);
    let mic_gel =
        PressEffect::update(ui.ctx, &Response { rect: mic_rest, ..mic }, if recording { 0.0 } else { 1.0 });
    let stop_gel = PressEffect::update(ui.ctx, &Response { rect: stop_rest, ..stop }, 1.0);

    // The create items: drops of the same glass as the +, on a split button's
    // springs.
    let mut chosen = None;
    let was_alive = std::mem::take(&mut state.alive);
    // A phone (under 600 points) offers seven; wide windows all ten.
    let phone = ui.ctx.screen.width() < PHONE_WIDTH;
    let shown: Vec<&Item> = ITEMS
        .iter()
        .filter(|i| !(phone && PHONE_HIDES.contains(&i.action)))
        .filter(|i| i.needs.is_none_or(|c| !data.hidden_categories.contains(&c)))
        .collect();
    let mut fan = Fan::default();
    if open || was_alive || scrim > 0.003 {
        fan = fan_drops(ui, &shown, open, plus_gel.rect.center(), capsule.min.y - FAN_GAP, &mut chosen);
        state.alive = open || fan.alive;
    }

    if plus.clicked {
        if recording {
            // Cancel.
            state.recording = None;
            state.rec.cancel();
            ui.ctx.haptic(Feel::Reject);
        } else {
            state.open = !state.open;
            ui.ctx.haptic(if state.open { Feel::Rise } else { Feel::Fall });
            if state.open {
                // A tick for each item as it leaves.
                ui.ctx.haptic_cascade(shown.len() as u32, 28);
            }
        }
    }
    // With voice notes hidden the microphone is a search button.
    let search = data.hidden_categories.contains(&Category::Audio);
    if mic.clicked && !recording {
        state.open = false;
        if shortcut == 1 {
            nav.push(Route::QrScanner);
            ui.ctx.haptic(Feel::Tap);
        } else if shortcut == 2 {
            let id = data.new_note();
            nav.push(Route::Note(id));
            ui.ctx.haptic(Feel::Tap);
        } else if shortcut == 3 {
        } else if search {
            state.search = true;
            nav.push(Route::Files);
            ui.ctx.haptic(Feel::Tap);
        } else {
            state.recording = Some(ui.ctx.time);
            state.real = state.rec.start().is_ok();
            ui.ctx.haptic(Feel::Rise);
        }
    }
    let mut elapsed = state.recording.map_or(0.0, |s| (ui.ctx.time - s).max(0.0));
    if state.recording.is_some() && state.real {
        // The real length; a microphone that stopped working or ran out ends it.
        elapsed = state.rec.elapsed_ms() as f64 / 1000.0;
        if state.rec.failed() || state.rec.capped() {
            let failed = state.rec.failed();
            state.recording = None;
            state.rec.cancel();
            if failed {
                ui.ctx.toast(Some(Icon::Warning), "Could not record. Check the microphone permission.");
            }
        }
        ui.ctx.request_repaint();
    }
    if stop.clicked && recording {
        state.recording = None;
        let real = if state.real { state.rec.stop() } else { None };
        if state.real {
            elapsed = real.as_ref().map_or(0.0, |r| r.ms as f64 / 1000.0);
        }
        if elapsed >= 0.6 {
            let id = VoiceId(data.new_id());
            if let Some(r) = &real {
                let to = crate::voice::note_path(id.0);
                if std::fs::rename(&r.path, &to).is_ok() || std::fs::copy(&r.path, &to).is_ok() {
                    let _ = std::fs::remove_file(&r.path);
                }
            }
            data.voices.push(Voice {
                id,
                title: format!("Voice note {}", data.voices.len() + 1),
                duration_ms: (elapsed * 1000.0) as u32,
                updated: Stamp::now(),
                pinned: false,
            });
            ui.ctx.haptic(Feel::Confirm);
            ui.ctx.set(Id::new("voice just saved"), Some(id));
            ui.ctx.toast_with_action(Some(Icon::Check), "Voice note saved", "Name it", "name voice");
        } else {
            ui.ctx.haptic(Feel::Reject);
            ui.ctx.toast(Some(Icon::Warning), "Too short to keep. Hold on a little longer.");
        }
    }
    if let Some(i) = chosen {
        state.open = false;
        match i {
            // The name is asked for first; the folder is made on Create.
            3 => {
                state.naming = true;
                state.folder_name.clear();
                state.focus = 0;
            }
            // My QR code opens as a sheet over the desk (screens::qr).
            5 => crate::screens::qr::request_my_qr(ui.ctx),
            _ => create(i, nav, data, ui.ctx),
        }
    }

    // The capsule that holds the drops.
    let cap_id = ui.make_id("dock capsule");
    let mut cap = Glass::new(capsule, Corner::Capsule, ui.ctx.theme.regular);
    ui.ctx.prepare_glass(cap_id, &mut cap, true);
    ui.painter().glass(&cap);

    // One piece of glass for both drops. They pull together while they
    // move, as a split button's drops do, and are plain drops at rest.
    let pull = 16.0 * (std::f32::consts::PI * t).sin().max(0.0);
    // The split button's pull: from the first drop leaving until the last has
    // parted, none at rest.
    let part = smoothstep(0.55, 0.96, fan.tail);
    let neck = 22.0 * smoothstep(0.0, 0.25, fan.lead) * (1.0 - part);
    let id = ui.make_id("dock glass");
    let white = Color::WHITE.alpha(if ui.ctx.theme.dark { 0.82 } else { 0.9 });
    let mut shapes = vec![
        GlassShape::new(plus_gel.rect, Corner::Capsule).tint(Some(white)),
    ];
    if vis > 0.02 {
        shapes.push(GlassShape::new(mic_gel.rect, Corner::Capsule).tint(Some(Color::white(0.16 * vis))));
    }
    shapes.extend(fan.drops.iter().map(|d| GlassShape::new(d.gel.rect, Corner::Capsule)));
    let mut g = Glass::group(shapes, ui.ctx.theme.regular).fuse(pull.max(neck).max(0.001));
    let a = ui.ctx.prepare_glass(id, &mut g, true);
    g.glow = [plus_gel.glow, mic_gel.glow]
        .into_iter()
        .chain(fan.drops.iter().map(|d| d.gel.glow))
        .flatten()
        .max_by(|a, b| a.1.total_cmp(&b.1));
    g.brightness = 0.02 * plus_gel.amount.max(mic_gel.amount).max(0.0);
    ui.painter().glass(&g);
    let ink = a.surface().text_color();
    // What is written on the drops, once each is most of the way out.
    for d in &fan.drops {
        let k = ((d.t - 0.35) / 0.5).clamp(0.0, 1.0);
        if k <= 0.0 {
            continue;
        }
        let old = ui.opacity;
        ui.opacity = old * k;
        let s = d.gel.scale * d.grow;
        let r = d.gel.rect;
        let disc = fan.chip_h - 16.0;
        let disc_c = vec2(r.min.x + (8.0 + disc * 0.5) * s, r.center().y);
        ui.painter().fill(
            Rect::from_center_size(disc_c, Vec2::splat(disc * s)),
            Corner::Capsule,
            d.item.color,
        );
        match d.item.face {
            Face::Icon(icon) => ui.painter().icon(disc_c, disc * 0.5 * s, icon, Color::WHITE),
            Face::Glyph(gl) => glyphs::draw(ui, disc_c, disc * 0.5 * s, gl, Color::WHITE),
        }
        let at = vec2(r.min.x + (8.0 + disc + 12.0) * s, r.center().y - d.label.size.y * 0.5 * s);
        ui.painter().text_scaled(at, &d.label, ink, s, at);
        ui.opacity = old;
    }

    // The + turns into a cross while the items are out, and into the cancel
    // button while it records.
    let turned = ui.ctx.animate_bool(id.with("turn"), open || recording, Tuning::new(0.36, 0.9));
    {
        let c = plus_gel.rect.center();
        let a0 = turned * std::f32::consts::FRAC_PI_4;
        let mut p = ui.painter();
        for k in 0..2 {
            let a = a0 + k as f32 * std::f32::consts::FRAC_PI_2;
            let v = vec2(a.cos(), a.sin()) * 9.5 * plus_gel.scale;
            p.line(c - v, c + v, 2.6, Color::gray(0.1));
        }
    }
    if let Some(n) = ui.access(plus.id, rust_glass::accessibility::Role::Button, plus_rest) {
        n.label(if recording { "Cancel" } else { "Create" }).expanded(open);
    }

    // The microphone's drop: the microphone, and once it has widened, the
    // recorder in it.
    // Centred on the first half of its drop as the drop is drawn now: the press
    // swell, the pull towards the + and the widening all move it.
    let drop = mic_gel.rect;
    let glyph_c = vec2(drop.min.x + drop.height() * 0.5, drop.center().y);
    let mic_glyph = (1.0 - smoothstep(0.0, 0.3, t)) * smoothstep(0.4, 1.0, vis);
    if mic_glyph > 0.01 {
        if shortcut == 1 {
            ui.painter().icon(glyph_c, 22.0 * mic_gel.scale, Icon::Grid, ink.fade(mic_glyph));
        } else if shortcut == 2 {
            ui.painter().icon(glyph_c, 22.0 * mic_gel.scale, Icon::Pencil, ink.fade(mic_glyph));
        } else if shortcut == 3 {
        } else if search {
            ui.painter().icon(glyph_c, 22.0 * mic_gel.scale, Icon::Search, ink.fade(mic_glyph));
        } else {
            let old = ui.opacity;
            ui.opacity = old * mic_glyph;
            glyphs::draw(ui, glyph_c, 22.0 * mic_gel.scale, Glyph::Mic, ink);
            ui.opacity = old;
        }
    }
    if let Some(n) = ui.access(mic.id, rust_glass::accessibility::Role::Button, mic_rest)
        && !recording
        && mic_here
    {
        n.label(match shortcut {
            1 => "Scan a QR code",
            2 => "New note",
            3 => "No shortcut",
            _ if search => "Search your files",
            _ => "Record a voice note",
        });
    }
    let rec_alpha = smoothstep(0.55, 1.0, t);
    if rec_alpha > 0.01 {
        let old = ui.opacity;
        ui.opacity = old * rec_alpha;
        recorder(ui, mic_gel.rect, stop_gel.rect, elapsed, ink);
        ui.opacity = old;
    }
    if recording {
        ui.ctx.request_repaint();
    }
}

/// One create item on its way out of the + or back into it.
struct Drop<'a> {
    item: &'a Item,
    /// How far out it is, on the split button's spring: 0 inside the +, 1 at
    /// its place, past that while it swings.
    t: f32,
    /// How grown it is, from a drop to its capsule.
    grow: f32,
    gel: PressEffect,
    label: std::rc::Rc<rust_glass::text::TextLayout>,
}

/// The items of the fan this frame.
#[derive(Default)]
struct Fan<'a> {
    drops: Vec<Drop<'a>>,
    /// The farthest out and the least out of all items, 0 to 1, for the pull
    /// between the drops.
    lead: f32,
    tail: f32,
    /// Some item is still out or on its way.
    alive: bool,
    /// The height of each capsule: smaller when the screen is short.
    chip_h: f32,
}

/// The create items as the split button's drops (see the library's
/// `SplitButton`): each leaves the + on a spring of its own, the nearer ones
/// first, starts as a small drop inside it, grows as it pulls away, swings a
/// little past its place and settles; closing runs the same springs back at
/// once. The caller draws them as shapes of one glass group with the +, joined
/// by a neck while they travel.
fn fan_drops<'a>(
    ui: &mut Ui,
    items: &[&'a Item],
    open: bool,
    plus: Vec2,
    bottom: f32,
    chosen: &mut Option<usize>,
) -> Fan<'a> {
    let n = items.len();
    let center_x = ui.ctx.screen.center().x;
    // All of them between the status bar and the dock: where the screen is
    // short the capsules get lower and closer, never overlapping. The first
    // keeps 8 points under the bar for its swing past rest.
    let room = bottom - (ui.ctx.safe_area.min.y + 8.0);
    let gaps = n.max(2) - 1;
    let chip_h = ((room - gaps as f32 * GAP_MIN) / n.max(1) as f32).clamp(CHIP_MIN, CHIP_H);
    let pitch = ((room - chip_h) / gaps as f32).clamp(chip_h + GAP_MIN, chip_h + CHIP_GAP);
    let disc = chip_h - 16.0;
    let mut fan = Fan { drops: Vec::with_capacity(n), lead: 0.0, tail: 1.0, alive: false, chip_h };
    // On a phone the capsules are one width, so they rest as a clean column
    // (different widths about one centre left their edges ragged).
    let uniform = (ui.ctx.screen.width() < PHONE_WIDTH).then(|| {
        let widest = items
            .iter()
            .map(|i| ui.ctx.text.layout(i.label, &TextStyle::new(15.0).weight(Weight::Semibold)).size.x)
            .fold(0.0_f32, f32::max);
        8.0 + disc + 12.0 + widest + 22.0
    });
    for (i, item) in items.iter().enumerate() {
        // Nearest the + first, each a little later than the one before.
        let rank = n - 1 - i;
        let key = Id::new(("dock item", item.action));
        // A drop that was never out starts inside the +, not at its place.
        if ui.ctx.try_get::<Spring>(key.with("drop")).is_none() {
            ui.ctx.set(key.with("drop"), Spring::new(0.0));
        }
        let t = ui.ctx.animate(
            key.with("drop"),
            open as u32 as f32,
            Tuning::new(0.40 + 0.055 * rank as f32, 0.72),
        );
        let tc = t.clamp(0.0, 1.0);
        fan.lead = fan.lead.max(tc);
        fan.tail = fan.tail.min(tc);
        if t.abs() < 0.004 && !open {
            continue;
        }
        fan.alive = true;
        let label = ui.ctx.text.layout(item.label, &TextStyle::new(15.0).weight(Weight::Semibold));
        let w_full = uniform.unwrap_or(8.0 + disc + 12.0 + label.size.x + 22.0);
        let slot = vec2(center_x, bottom - chip_h * 0.5 - rank as f32 * pitch);
        // Closing, a spring that swings past 0 must not push the drop out the
        // other side of the +: it would show as a wedge at its foot.
        let c = plus.lerp(slot, t.max(0.0));
        // A drop inside the +, growing into its capsule as it pulls away.
        let drop = D * 0.45;
        let size = vec2(lerp(drop, w_full, tc), lerp(drop, chip_h, tc));
        let rect = Rect::from_center_size(c, size);
        let live = open && t > 0.85;
        let r = ui.interact(key, if live { rect } else { Rect::NOTHING }, Sense::Click);
        let gel = PressEffect::update(ui.ctx, &Response { rect, ..r }, if open { 1.0 } else { 0.0 });
        if r.clicked {
            *chosen = Some(item.action);
            ui.ctx.haptic(Feel::Tap);
        }
        if live && let Some(node) = ui.access(key, rust_glass::accessibility::Role::Button, rect) {
            node.label(item.label);
        }
        fan.drops.push(Drop { item, t, grow: 0.45 + 0.55 * tc, gel, label });
    }
    fan
}

/// What each item of the fan does.
fn create(item: usize, nav: &mut Nav, data: &mut Data, ctx: &mut Context) {
    match item {
        0 => {
            let id = data.new_note();
            nav.push(Route::Note(id));
        }
        1 => {
            let id = data.new_todo();
            nav.push(Route::Todo(id));
        }
        2 => {
            let id = data.new_map();
            nav.push(Route::MindMap(id));
        }
        4 => nav.push(Route::QrScanner),
        6 => nav.push(Route::ToolScreen(ToolKind::Scan)),
        7 => crate::host::pick_documents(ctx),
        8 => nav.push(Route::ToolScreen(ToolKind::ImagesToPdf)),
        _ => nav.push(Route::ToolScreen(ToolKind::Merge)),
    }
}

/// The New folder dialog, as Kotlin's: a name, Cancel and Create. Create makes
/// a mock folder in the data (there is no folder page yet to open on it).
fn folder_dialog(state: &mut State, ctx: &mut Context, data: &mut Data) {
    let mut open = state.naming;
    let mut name = std::mem::take(&mut state.folder_name);
    let first = state.focus < 4;
    if open {
        state.focus += 1;
    }
    let mut answer = None;
    rust_glass::widgets::dialog::modal(ctx, Id::new("new folder dialog"), &mut open, 320.0, |ui| {
        ui.spacing = 12.0;
        ui.align = Align::Center;
        let tile = ui.allocate(Vec2::splat(rows::TILE + 8.0));
        rows::icon_tile(ui, tile.center(), Icon::Folder, Color::GREEN);
        let ink = ui.surface.text_color();
        ui.styled_text(
            "New folder",
            TextStyle::new(17.0).weight(Weight::Semibold).align(TextAlign::Center),
            ink,
        );
        ui.align = Align::Start;
        let width = ui.available_width();
        let field = ui.allocate(vec2(width, 46.0));
        ui.painter().fill(field, 14.0, ink.fade(0.08));
        let valid = !name.trim().is_empty();
        ui.in_rect("new folder field", field.shrink2(vec2(14.0, 0.0)), |ui| {
            let id = ui.make_id("new folder name");
            let out = Field::new(id, &mut name)
                .style(TextStyle::new(16.0))
                .hint("Folder name")
                .focus(first)
                .caret_at_end(true)
                .width(width - 28.0)
                .show(ui);
            if out.enter && valid {
                answer = Some(true);
            }
        });
        if name.chars().count() > 80 {
            name = name.chars().take(80).collect();
        }
        ui.space(2.0);
        let gap = 10.0;
        let each = (width - gap) / 2.0;
        ui.spacing = gap;
        ui.horizontal(|ui| {
            if ui.add(Button::new("Cancel").width(each)).clicked {
                answer = Some(false);
            }
            let create = ui.add_enabled(valid, |ui| ui.add(Button::new("Create").prominent().width(each)));
            if create.clicked {
                answer = Some(true);
            }
        });
    });
    if answer.is_some() {
        open = false;
    }
    if answer == Some(true)
        && let Some(id) = data.new_folder(&name)
    {
        let made = data.folders.iter().find(|f| f.id == id).map_or_else(String::new, |f| f.name.clone());
        ctx.haptic(Feel::Confirm);
        ctx.toast(Some(Icon::Folder), format!("Folder \u{201c}{made}\u{201d} created"));
        name.clear();
    }
    state.naming = open;
    state.folder_name = name;
}

/// What the widened pill shows: the pulse, the time, the live wave and the
/// stop button.
fn recorder(ui: &mut Ui, pill: Rect, stop: Rect, elapsed: f64, ink: Color) {
    let cy = pill.center().y;
    let pulse = 0.35 + 0.65 * (0.5 + 0.5 * (ui.ctx.time as f32 * std::f32::consts::TAU / 1.4).sin());
    let dot_x = pill.min.x + 22.0;
    ui.painter().fill(
        Rect::from_center_size(vec2(dot_x, cy), Vec2::splat(10.0)),
        Corner::Capsule,
        Color::RED.fade(pulse),
    );
    let secs = elapsed as u32;
    let time = ui
        .layout_text(&format!("{}:{:02}", secs / 60, secs % 60), &TextStyle::new(17.0).weight(Weight::Bold));
    ui.painter().text(vec2(dot_x + 14.0, cy - time.size.y * 0.5), &time, ink);
    // The newest bar is at the right.
    let wave_left = dot_x + 14.0 + 48.0;
    let wave_right = stop.min.x - 10.0;
    if wave_right > wave_left + 20.0 {
        let n = (((wave_right - wave_left) / 6.0) as usize).clamp(4, 24);
        let bar = 3.0;
        let step = (wave_right - wave_left - bar) / (n.max(2) - 1) as f32;
        let tt = ui.ctx.time as f32;
        let mut p = ui.painter();
        for i in 0..n {
            let phase = tt * 6.0 + i as f32 * 0.8;
            let level = 0.5 + 0.5 * (phase.sin() * (phase * 0.37).cos());
            let h = (30.0 * (0.12 + 0.88 * level)).max(bar);
            let cx = wave_left + bar * 0.5 + i as f32 * step;
            p.fill(Rect::from_center_size(vec2(cx, cy), vec2(bar, h)), Corner::Capsule, ink.fade(0.85));
        }
    }
    let mut p = ui.painter();
    p.shadow(stop.translate(vec2(0.0, 1.5)), Corner::Capsule, 4.0, Color::black(0.12));
    p.fill(stop, Corner::Capsule, Color::WHITE);
    p.fill(Rect::from_center_size(stop.center(), Vec2::splat(16.0)), 5.0, Color::RED);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::soft::Soft;

    /// The + of the dock, on a 412 by 892 point phone with the insets of the rig.
    fn plus_at() -> Vec2 {
        let (w, h) = (412.0, 892.0 - 18.0);
        let left = w * 0.5 - (D * 2.0 + GAP) * 0.5;
        vec2(left + D * 0.5, h - BOTTOM - PAD - D * 0.5)
    }

    #[test]
    fn the_desk_is_held_as_a_picture_from_the_press_not_the_tap() {
        let mut s = Soft::open(Route::Home);
        s.app.data.onboarded = true;
        s.wait(30);
        assert!(!s.app.screens.home.dock.holds_still());
        s.press(plus_at());
        s.wait(2);
        assert!(s.app.screens.home.dock.holds_still(), "held while the finger is down");
        assert!(!s.app.screens.home.dock.is_open());
        s.release();
        s.wait(5);
        assert!(s.app.screens.home.dock.is_open());
        // Closed again and settled: the desk is drawn directly again.
        s.click(plus_at());
        s.wait(240);
        assert!(!s.app.screens.home.dock.holds_still());
    }
}
