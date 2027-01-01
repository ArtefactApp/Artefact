//! The create dock: the library's [`SplitPill`] at the foot of the desk, a
//! glass capsule with two drops in it, a + and a microphone.
//!
//! The + turns into a cross and fans the ways to make something up out of
//! the dock, one glass capsule each, nearest first: the Kotlin app's ten, in
//! its order unless the user arranged them (see `create_menu`). The capsules
//! shrink to fit a short phone (down to 640 points). The microphone opens the
//! pill into the recorder: the + becomes its cancel button and the
//! microphone's drop its stop button, with the time and the live wave between
//! them.
//!
//! Cost: while the items move, the desk under them is held as one picture
//! (the caller asks with [`State::holds_still`]) and each item is drawn once
//! and moved as a picture, so a frame of the fan is a few quads, not eight
//! glass elements over the whole desk.

use super::create_menu::{self, PHONE_WIDTH};
use crate::i18n::tk;
use crate::i18n::{tr, tt};
use rust_glass::geometry::{lerp, smoothstep};
use rust_glass::input::Key;
use rust_glass::prelude::*;
use rust_glass::widgets::press::PressEffect;

use crate::kit::glyphs::{self, Glyph};
use crate::kit::{clean, tone};
use crate::mock::{Category, Data, Stamp, Voice, VoiceId};
use crate::shell::{Nav, Route, ToolKind};

/// The recorder's ground in the Clean appearance: Kotlin's `DockInk`.
const DOCK_INK: Color = Color::rgb(0.11, 0.141, 0.2);
/// Diameter of the pill's two drops.
const D: f32 = 52.0;
/// Height of a fan capsule, the disc in it and the space between capsules,
/// when there is room for all of them; on a short screen the capsules shrink
/// to [`CHIP_MIN`] and the gap to [`GAP_MIN`].
const CHIP_H: f32 = 54.0;
const CHIP_MIN: f32 = 40.0;
const CHIP_GAP: f32 = 10.0;
const GAP_MIN: f32 = 6.0;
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
    /// How long the recording has run and its wave, kept after it ends for
    /// the bar to show while it closes.
    elapsed: f64,
    levels: Vec<f32>,
    /// The pill is changing shape.
    moving: bool,
    /// The create items are out.
    open: bool,
    /// Some item is still on its way, in or out.
    alive: bool,
    /// The search button was tapped: Files opens with its search focused.
    search: bool,
    /// A finger is down on the + or the microphone's drop.
    pressing: bool,
    /// An item opened a page while the fan was out: shut it when the desk is
    /// back.
    shut_on_return: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            recording: None,
            rec: crate::voice::Recorder::new(),
            real: false,
            elapsed: 0.0,
            levels: Vec::new(),
            moving: false,
            shut_on_return: false,
            open: false,
            alive: false,
            search: false,
            pressing: false,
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
        self.pressing || self.open || self.alive || self.moving
    }

    pub fn is_recording(&self) -> bool {
        self.recording.is_some()
    }

    /// Starts a voice note (the pill opens into the recorder).
    pub fn start_recording(&mut self, ctx: &mut Context) {
        if self.recording.is_none() {
            self.recording = Some(ctx.time);
            self.real = self.rec.start().is_ok();
            self.elapsed = 0.0;
            self.levels.clear();
            ctx.haptic(Feel::Rise);
        }
    }

    /// Whether the search button was tapped since the last call.
    pub fn take_search(&mut self) -> bool {
        std::mem::take(&mut self.search)
    }
}

/// How an item of the fan is drawn.
#[derive(Clone, Copy)]
pub(super) enum Face {
    Icon(Icon),
    Glyph(Glyph),
}

/// A way to make something: its face, label, colour, what it does (the index
/// `create` knows) and the category that must be shown for it to be offered.
pub(super) struct Item {
    pub(super) face: Face,
    pub(super) label: &'static str,
    pub(super) color: Color,
    action: usize,
    /// Its name in the kept order and switches.
    pub(super) key: &'static str,
    pub(super) needs: Option<Category>,
}

/// The ways to make something, top to bottom. The last one is nearest the +.
pub(super) const ITEMS: [Item; 10] = [
    Item {
        face: Face::Icon(Icon::Pencil),
        label: tk("create_note"),
        color: Color::BLUE,
        action: 0,
        key: "note",
        needs: Some(Category::Notes),
    },
    Item {
        face: Face::Glyph(Glyph::Checklist),
        label: tk("create_list"),
        color: Color::TEAL,
        action: 1,
        key: "todo",
        needs: Some(Category::Todo),
    },
    Item {
        face: Face::Glyph(Glyph::MindMap),
        label: tk("mindmap_title"),
        color: Color::INDIGO,
        action: 2,
        key: "mindmap",
        needs: Some(Category::Notes),
    },
    Item {
        face: Face::Glyph(Glyph::FolderPlus),
        label: tk("folder_new"),
        color: Color::GREEN,
        action: 3,
        key: "folder",
        needs: None,
    },
    Item {
        face: Face::Glyph(Glyph::QrScan),
        label: tk("rs_qr_scanner"),
        color: Color::BLUE,
        action: 4,
        key: "qr_scan",
        needs: None,
    },
    Item {
        face: Face::Glyph(Glyph::UserRound),
        label: tk("rs_my_qr"),
        color: Color::TEAL,
        action: 5,
        key: "my_qr",
        needs: None,
    },
    Item {
        face: Face::Icon(Icon::Camera),
        label: tk("home_new_scan"),
        color: Color::RED,
        action: 6,
        key: "scan",
        needs: None,
    },
    Item {
        face: Face::Icon(Icon::Folder),
        label: tk("home_open_file"),
        color: Color::PURPLE,
        action: 7,
        key: "open",
        needs: None,
    },
    Item {
        face: Face::Icon(Icon::Photo),
        label: tk("desk_photos_to_pdf"),
        color: Color::ORANGE,
        action: 8,
        key: "photos_pdf",
        needs: None,
    },
    Item {
        face: Face::Icon(Icon::Copy),
        label: tk("common_tool_combine"),
        color: Color::PINK,
        action: 9,
        key: "combine",
        needs: None,
    },
];

/// Draws the dock at the bottom of `area`.
pub fn show(state: &mut State, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data) {
    // An item opened a page: the desk left with the fan as it was. When the
    // desk is live again (coming back), the fan is shut at once instead of
    // closing over the page as it slides back in.
    if state.shut_on_return && ctx.dt > 0.0 && !nav.changed() {
        state.shut_on_return = false;
        let dt = std::mem::replace(&mut ctx.dt, 30.0);
        show_dock(state, ctx, area, nav, data);
        ctx.dt = dt;
        return;
    }
    show_dock(state, ctx, area, nav, data);
    if nav.changed() && (state.open || state.alive) {
        state.shut_on_return = true;
    }
}

fn show_dock(state: &mut State, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data) {
    // Back or Escape puts the items away before it leaves the screen.
    if state.open && ctx.input.take_key(Key::Escape) {
        state.open = false;
        ctx.haptic(Feel::Fall);
    }

    let layer = ctx.layer(Id::new("create dock"), Order::Bar);
    let screen = ctx.screen;
    let mut ui = Ui::new(ctx, layer, Id::new("create dock ui"), screen);
    let ui = &mut ui;

    // None as the shortcut takes the button away: the drop shrinks into the +.
    let shortcut = data.home_shortcut.min(3);
    // With voice notes hidden the microphone is a search button.
    let search = data.hidden_categories.contains(&Category::Audio);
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

    // The pill: the + and the microphone, which opens into the recorder.
    // Clean: the drops are flat paper, and the recorder sits on the dark ink.
    let flat = clean::on(ui.ctx);
    let dark = ui.ctx.theme.dark;
    let trail_label = match shortcut {
        _ if recording => tr("voice_stop_recording"),
        1 => "Scan a QR code",
        2 => tr("create_note"),
        _ if search => tr("home_search_your_files"),
        _ => tr("create_voice"),
    };
    let mut pill = SplitPill::new("create dock pill", vec2(area.center().x, area.max.y - BOTTOM))
        .disc(D)
        .trail(shortcut != 3)
        .turned(open)
        .expanded(recording)
        .labels(if recording { tr("common_cancel") } else { tr("common_create") }, trail_label);
    if flat {
        pill = pill.bar_color(DOCK_INK);
    }
    let pill = pill.interact(ui);
    state.pressing = pill.holding;
    state.moving = pill.moving;

    // The create items: drops of the same glass as the +, on a split button's
    // springs.
    let mut chosen = None;
    let was_alive = std::mem::take(&mut state.alive);
    // What Settings left on, in its order.
    let shown: Vec<&Item> = create_menu::offered(data, ui.ctx.screen.width());
    let mut fan = Fan::default();
    if open || was_alive || scrim > 0.003 {
        fan = fan_drops(ui, &shown, open, pill.lead.center(), pill.body.min.y - FAN_GAP, &mut chosen);
        state.alive = open || fan.alive;
    }

    if pill.lead_clicked {
        if recording {
            // Cancel.
            state.recording = None;
            state.rec.cancel();
            ui.ctx.haptic(Feel::Reject);
        } else if shown.is_empty() {
            // Nothing to fan out: the list that switches items on.
            create_menu::request(ui.ctx);
            ui.ctx.haptic(Feel::Tap);
        } else {
            state.open = !state.open;
            ui.ctx.haptic(if state.open { Feel::Rise } else { Feel::Fall });
            if state.open {
                // A tick for each item as it leaves.
                ui.ctx.haptic_cascade(shown.len() as u32, 28);
            }
        }
    }
    if pill.trail_clicked {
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
            state.start_recording(ui.ctx);
        }
    }
    let mut elapsed = state.recording.map_or(0.0, |s| (ui.ctx.time - s).max(0.0));
    if state.recording.is_some() && state.real {
        // The real length; a microphone that stopped working or ran out ends it.
        elapsed = state.rec.elapsed_ms() as f64 / 1000.0;
        state.levels.extend(state.rec.new_bars());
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
    // The time and the wave are kept after the end: the bar shows them while
    // it closes.
    if state.recording.is_some() {
        state.elapsed = elapsed;
        // No microphone: the wave is made up from the time, a bar each 50 ms.
        while !state.real && state.levels.len() < (elapsed * 20.0) as usize {
            let at = state.levels.len() as f32 * 0.05;
            state.levels.push(crate::screens::audio::waveform::level_at(7, at));
        }
    }
    if pill.stop_clicked && recording {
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
            ui.ctx.toast_with_action(Some(Icon::Check), tr("voice_saved"), tr("voice_name_it"), "name voice");
        } else {
            ui.ctx.haptic(Feel::Reject);
            ui.ctx.toast(Some(Icon::Warning), tr("voice_too_short"));
        }
    }
    if let Some(i) = chosen {
        state.open = false;
        match i {
            // The name is asked for first (screens::folders); the folder opens when made.
            3 => crate::screens::folders::ask_new(ui.ctx),
            // My QR code opens as a sheet over the desk (screens::qr).
            5 => crate::screens::qr::request_my_qr(ui.ctx),
            _ => create(i, nav, data, ui.ctx),
        }
    }

    // The pill and the fan's drops are one piece of glass. The split button's
    // pull joins them from the first drop leaving until the last has parted.
    let part = smoothstep(0.55, 0.96, fan.tail);
    let mut neck = 22.0 * smoothstep(0.0, 0.25, fan.lead) * (1.0 - part);
    // Closing, every drop heads into the + at once and they shrink as they
    // go, so a neck between them melted the whole fan into one column that
    // the +'s white ran up. They fuse with the + only once the last of them
    // is nearly home, where it takes them in.
    if !open {
        neck *= 1.0 - smoothstep(0.04, 0.18, fan.lead);
    }
    let glow = fan.drops.iter().filter_map(|d| d.gel.glow).max_by(|a, b| a.1.total_cmp(&b.1));
    let drops = fan.drops.iter().map(|d| GlassShape::new(d.gel.rect, Corner::Capsule));
    let bar = PillBar { seconds: state.elapsed, levels: &state.levels };
    let ink = pill.drops(drops, neck, glow).show(ui, bar, |ui, c, scale, ink| {
        let ink = if flat { tone::ink(dark) } else { ink };
        let size = 22.0 * scale;
        match shortcut {
            1 => ui.painter().icon(c, size, Icon::Grid, ink),
            2 => ui.painter().icon(c, size, Icon::Pencil, ink),
            3 => {}
            _ if search => ui.painter().icon(c, size, Icon::Search, ink),
            _ => glyphs::draw(ui, c, size, Glyph::Mic, ink),
        }
    });
    let ink = if flat { tone::ink(dark) } else { ink };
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
    create_menu::overlay(ui.ctx, data);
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
            .map(|i| ui.ctx.text.layout(tt(i.label), &TextStyle::new(15.0).weight(Weight::Semibold)).size.x)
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
        let label = ui.ctx.text.layout(tt(item.label), &TextStyle::new(15.0).weight(Weight::Semibold));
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
            node.label(tt(item.label));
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::soft::Soft;

    /// Space between the two drops, and between them and the capsule.
    const GAP: f32 = 8.0;
    const PAD: f32 = 6.0;

    /// The + of the dock, on a 412 by 892 point phone with the insets of the rig.
    fn plus_at() -> Vec2 {
        let (w, h) = (412.0, 892.0 - 18.0);
        let left = w * 0.5 - (D * 2.0 + GAP) * 0.5;
        vec2(left + D * 0.5, h - BOTTOM - PAD - D * 0.5)
    }

    /// The microphone, and the stop button it becomes.
    fn mic_at() -> Vec2 {
        plus_at() + vec2(D + GAP, 0.0)
    }

    #[test]
    fn the_microphone_opens_the_recorder_and_the_cross_closes_it() {
        let mut s = Soft::open(Route::Home);
        s.app.data.onboarded = true;
        s.app.data.home_shortcut = 0;
        s.wait(30);
        s.click(mic_at());
        s.wait(120);
        let dock = &s.app.screens.home.dock;
        assert!(dock.is_recording() && !dock.holds_still());
        assert!(dock.elapsed > 0.5 && !dock.levels.is_empty());
        // The cross is at the left end of the bar now.
        s.click(vec2(412.0 * 0.5 - 330.0 * 0.5 + D * 0.5, mic_at().y));
        s.wait(2);
        assert!(!s.app.screens.home.dock.is_recording());
        // The bar still has its time while it closes.
        assert!(s.app.screens.home.dock.elapsed > 0.5);
        s.wait(240);
        assert!(!s.app.screens.home.dock.holds_still());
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
