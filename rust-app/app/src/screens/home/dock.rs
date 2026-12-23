//! The create dock: two glass pills at the foot of the desk, a + and a
//! microphone, that behave like the library's split button: they are drops
//! of one liquid glass, and they pull together and part again as they move.
//!
//! The + turns into a cross and fans the ways to make something out of
//! itself, one glass capsule each, nearest first. The microphone widens into
//! the recorder while the + becomes its cancel button; the pills only move,
//! none of them fades.

use rust_glass::geometry::{lerp, smoothstep};
use rust_glass::input::Key;
use rust_glass::motion;
use rust_glass::prelude::*;
use rust_glass::widgets::press::PressEffect;

use crate::kit::glyphs::{self, Glyph};
use crate::mock::{Category, Data, Stamp, Voice, VoiceId};
use crate::shell::{Nav, Route, ToolKind};

/// Diameter of the pills, and the height of the recorder.
const D: f32 = 52.0;
/// Space between the two pills.
const GAP: f32 = 8.0;
/// Height of a fan capsule, the disc in it and the space between capsules.
const CHIP_H: f32 = 54.0;
const DISC: f32 = 38.0;
const CHIP_GAP: f32 = 10.0;

/// What the dock remembers.
pub struct State {
    /// When the recording started, while one runs.
    recording: Option<f64>,
    /// 0 idle, 1 the recorder.
    morph: Spring,
    /// The create items are out.
    open: bool,
    /// The search button was tapped: Files opens with its search focused.
    search: bool,
}

impl Default for State {
    fn default() -> Self {
        Self { recording: None, morph: Spring::new(0.0), open: false, search: false }
    }
}

impl State {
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
const ITEMS: [Item; 7] = [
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
    Item { face: Face::Icon(Icon::Camera), label: "New scan", color: Color::RED, action: 3, needs: None },
    Item { face: Face::Icon(Icon::Folder), label: "Open file", color: Color::PURPLE, action: 4, needs: None },
    Item {
        face: Face::Icon(Icon::Photo),
        label: "Photos to PDF",
        color: Color::ORANGE,
        action: 5,
        needs: None,
    },
    Item { face: Face::Icon(Icon::Copy), label: "Combine files", color: Color::PINK, action: 6, needs: None },
];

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

    let layer = ctx.layer(Id::new("create dock"), Order::Bar);
    let screen = ctx.screen;
    let mut ui = Ui::new(ctx, layer, Id::new("create dock ui"), screen);
    let ui = &mut ui;

    // The two pills. Idle they sit side by side, centred; recording the group
    // widens: the + (now cancel) goes to the left end and the microphone's
    // pill stretches into the recorder.
    let idle_w = D * 2.0 + GAP;
    let rec_w = (area.width() - 32.0).min(330.0);
    let w = lerp(idle_w, rec_w, t);
    let left = area.center().x - w * 0.5;
    let top = area.max.y - 18.0 - D;
    let plus_rest = Rect::from_min_size(vec2(left, top), Vec2::splat(D));
    let mic_rest = Rect { min: vec2(left + D + GAP, top), max: vec2(left + w, top + D) };
    let recording = state.recording.is_some();

    // The scrim and the fan, under the pills.
    let open = state.open && !recording;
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
    let shown: Vec<&Item> =
        ITEMS.iter().filter(|i| i.needs.is_none_or(|c| !data.hidden_categories.contains(&c))).collect();
    let mut chosen = None;
    fan(ui, &shown, open, plus_rest, top, &mut chosen);

    // Interaction.
    let plus = ui.interact(ui.make_id("dock plus"), plus_rest, Sense::Click);
    let mic =
        ui.interact(ui.make_id("dock mic"), if recording { Rect::NOTHING } else { mic_rest }, Sense::Click);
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

    if plus.clicked {
        if recording {
            // Cancel.
            state.recording = None;
            ui.ctx.haptic(Feel::Reject);
        } else {
            state.open = !state.open;
            ui.ctx.haptic(if state.open { Feel::Rise } else { Feel::Fall });
        }
    }
    // With voice notes hidden the microphone is a search button.
    let search = data.hidden_categories.contains(&Category::Audio);
    if mic.clicked && !recording {
        state.open = false;
        if search {
            state.search = true;
            nav.push(Route::Files);
            ui.ctx.haptic(Feel::Tap);
        } else {
            state.recording = Some(ui.ctx.time);
            ui.ctx.haptic(Feel::Rise);
        }
    }
    let elapsed = state.recording.map_or(0.0, |s| (ui.ctx.time - s).max(0.0));
    if stop.clicked && recording {
        state.recording = None;
        if elapsed >= 0.6 {
            let id = VoiceId(data.new_id());
            data.voices.push(Voice {
                id,
                title: format!("Voice note {}", data.voices.len() + 1),
                duration_ms: (elapsed * 1000.0) as u32,
                updated: Stamp::NOW,
                pinned: false,
            });
            ui.ctx.haptic(Feel::Confirm);
            ui.ctx.toast(Some(Icon::Check), "Voice note saved");
        } else {
            ui.ctx.haptic(Feel::Reject);
            ui.ctx.toast(Some(Icon::Warning), "Too short to keep. Hold on a little longer.");
        }
    }
    if let Some(i) = chosen {
        state.open = false;
        create(i, nav, data, ui.ctx);
    }

    // One piece of glass for both pills. They pull together while they
    // move, as a split button's drops do, and are plain drops at rest.
    let pull = 16.0 * (std::f32::consts::PI * t).sin().max(0.0);
    let id = ui.make_id("dock glass");
    let white = Color::WHITE.alpha(if ui.ctx.theme.dark { 0.82 } else { 0.9 });
    let shapes = vec![
        GlassShape::new(plus_gel.rect, Corner::Capsule).tint(Some(white)),
        GlassShape::new(Rect { min: mic_gel.rect.min, max: mic_gel.rect.max }, Corner::Capsule),
    ];
    let m = ui.ctx.theme.regular;
    let mut g = Glass::group(shapes, m).fuse(pull.max(0.001));
    let a = ui.ctx.prepare_glass(id, &mut g, true);
    g.glow = [plus_gel.glow, mic_gel.glow].into_iter().flatten().max_by(|a, b| a.1.total_cmp(&b.1));
    g.brightness = 0.02 * plus_gel.amount.max(mic_gel.amount).max(0.0);
    ui.painter().glass(&g);
    let ink = a.surface().text_color();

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

    // The microphone's pill: the microphone, and once it has widened, the
    // recorder in it.
    let glyph_c = vec2(mic_rest.min.x + D * 0.5, mic_rest.center().y);
    let mic_glyph = 1.0 - smoothstep(0.0, 0.3, t);
    if mic_glyph > 0.01 {
        let c = if search {
            ui.painter().icon(glyph_c, 22.0 * mic_gel.scale, Icon::Search, ink.fade(mic_glyph));
            None
        } else {
            Some(glyph_c)
        };
        if let Some(c) = c {
            let old = ui.opacity;
            ui.opacity = old * mic_glyph;
            glyphs::draw(ui, c, 22.0 * mic_gel.scale, Glyph::Mic, ink);
            ui.opacity = old;
        }
    }
    if let Some(n) = ui.access(mic.id, rust_glass::accessibility::Role::Button, mic_rest)
        && !recording
    {
        n.label(if search { "Search your files" } else { "Record a voice note" });
    }
    let rec_alpha = smoothstep(0.55, 1.0, t);
    if rec_alpha > 0.01 {
        let old = ui.opacity;
        ui.opacity = old * rec_alpha;
        recorder(ui, mic_rest, stop_gel.rect, elapsed, ink);
        ui.opacity = old;
    }
    if recording || t > 0.001 {
        ui.ctx.request_repaint();
    }
}

/// The create items, one capsule each, out of the + and back into it. The
/// one nearest the + leaves first; they set off small, grow as they pull
/// away and settle, as a split button's drops do.
fn fan(ui: &mut Ui, items: &[&Item], open: bool, plus: Rect, dock_top: f32, chosen: &mut Option<usize>) {
    let n = items.len();
    let center_x = ui.ctx.screen.center().x;
    let mut layout = Vec::with_capacity(n);
    for (i, item) in items.iter().enumerate() {
        let l = ui.layout_text(item.label, &TextStyle::new(15.0).weight(Weight::Semibold));
        layout.push((i, item, l));
    }
    let mut out = Vec::new();
    for (i, item, label) in &layout {
        // Nearest the + first.
        let rank = n - 1 - i;
        let key = ui.make_id(("dock item", item.action));
        let tuning = Tuning::new(0.38 + 0.03 * rank as f32, 0.84);
        let p = ui.ctx.animate_bool(key.with("p"), open, tuning);
        if p.abs() < 0.004 && !open {
            continue;
        }
        let k = p.clamp(0.0, 1.2);
        let w_full = 8.0 + DISC + 12.0 + label.size.x + 22.0;
        let slot_y = dock_top - 14.0 - CHIP_H * 0.5 - (rank as f32) * (CHIP_H + CHIP_GAP);
        let c = vec2(lerp(plus.center().x, center_x, k), lerp(plus.center().y, slot_y, k));
        let grow = 0.45 + 0.55 * k.min(1.0);
        let size = vec2(w_full * grow, CHIP_H * grow);
        let rect = Rect::from_center_size(c, size);
        let hit = if open && p > 0.85 { rect } else { Rect::NOTHING };
        let r = ui.interact(key, hit, Sense::Click);
        let gel = PressEffect::update(ui.ctx, &Response { rect, ..r }, if open { 1.0 } else { 0.0 });
        if r.clicked {
            *chosen = Some(item.action);
        }
        out.push((item, label.clone(), gel, p, grow, key));
    }
    // Farthest first, so the nearest is on top where they cross.
    for (item, label, gel, p, grow, key) in out {
        let mut g =
            Glass::new(gel.rect, Corner::Capsule, ui.ctx.theme.regular).presence(smoothstep(0.0, 0.5, p));
        let a = ui.ctx.prepare_glass(key, &mut g, true);
        gel.apply(&mut g);
        ui.painter().glass(&g);
        // The content comes in once the capsule is most of the way out.
        let alpha = smoothstep(0.45, 0.9, p);
        let old = ui.opacity;
        ui.opacity = old * alpha;
        let s = gel.scale * grow;
        let r = gel.rect;
        let disc_c = vec2(r.min.x + (8.0 + DISC * 0.5) * s, r.center().y);
        {
            let mut pt = ui.painter();
            pt.fill(Rect::from_center_size(disc_c, Vec2::splat(DISC * s)), Corner::Capsule, item.color);
            if let Face::Icon(icon) = item.face {
                pt.icon(disc_c, 19.0 * s, icon, Color::WHITE);
            }
        }
        if let Face::Glyph(gl) = item.face {
            glyphs::draw(ui, disc_c, 19.0 * s, gl, Color::WHITE);
        }
        let at = vec2(r.min.x + (8.0 + DISC + 12.0) * s, r.center().y - label.size.y * 0.5 * s);
        ui.painter().text_scaled(at, &label, a.surface().text_color(), s, at);
        ui.opacity = old;
        if let Some(n) = ui.access(key, rust_glass::accessibility::Role::Button, r) {
            n.label(item.label);
        }
    }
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
        3 => nav.push(Route::ToolScreen(ToolKind::Scan)),
        4 => ctx.toast(Some(Icon::Folder), "The file picker opens here"),
        5 => nav.push(Route::ToolScreen(ToolKind::ImagesToPdf)),
        _ => nav.push(Route::ToolScreen(ToolKind::Merge)),
    }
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
