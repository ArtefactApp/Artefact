//! The filter chips of the desk and the tools: 46 points tall, 16 point
//! labels and 22 points at the sides, as in the Kotlin app. They are the
//! library's large button, at a control height that makes it that tall.

use rust_glass::widgets::popup::{fold_offset, glyph_alpha, hand_over, over_morph, publish_look};
use rust_glass::accessibility::Role;
use rust_glass::prelude::*;
use std::rc::Rc;
use rust_glass::text::TextLayout;
use rust_glass::widgets::press::PressEffect;

use super::{clean, tone};

/// How tall a filter chip is, in points.
pub const HEIGHT: f32 = 46.0;
/// The row that holds chips: the chip and room above and below it for its swell.
pub const ROW: f32 = HEIGHT + 20.0;

/// How far a plain glass chip shows beyond its rectangle: its rim and the
/// light it bends past the edge. A chip filled with the accent (the chosen
/// one) shows none, so the plain ones are laid out this much smaller on every
/// side, and look exactly as big as the chosen one.
pub const OVERHANG: f32 = 1.1;

/// The chosen chip's wash, the Kotlin app's `Candy.Chip` (#EEF27E).
pub const CHIP: Color = Color::rgb(0.933, 0.949, 0.494);
/// The ink on it (#1C2433).
const CHOSEN_INK: Color = Color::rgb(0.11, 0.141, 0.2);
/// The Clean appearance's chosen chip is paper washed with a little of the
/// Kotlin app's `Candy.Sky` (#0A84FF).
pub(crate) const CLEAN_CHOSEN: Color = Color::rgb(0.039, 0.518, 1.0);

/// A chip laid out and waiting to be drawn.
struct Item {
    id: Id,
    gel: PressEffect,
    text: Rc<TextLayout>,
    selected: bool,
}

/// Lays out a chip and reads its input: the shared half of [`add`] and
/// [`Row::add`].
fn place(ui: &mut Ui, id: Id, label: &str, selected: bool, long_press: bool) -> (Response, Item) {
    let text = ui.layout_text(label, &TextStyle::new(16.0).weight(Weight::Regular));
    let slot = ui.allocate(vec2(text.size.x + 44.0, HEIGHT));
    let mut r = ui.interact(id, slot, Sense::Click);
    let gel = PressEffect::update_with(ui.ctx, &r, 1.0, long_press);
    if long_press && r.clicked && gel.bloomed {
        r.clicked = false;
        r.long_pressed = true;
    }
    if r.clicked {
        ui.ctx.haptic(Feel::Tick);
    }
    if let Some(n) = ui.access(id, Role::Button, slot) {
        n.label(label);
        if selected {
            n.selected(true);
        }
    }
    ui.ctx.focusable(id);
    // A context menu morphs out of the chip: its shape now.
    ui.ctx.set(id.with("ctx").with("shape"), Some((ui.ctx.frame, gel.rect)));
    (r, Item { id, gel, text, selected })
}

/// The glass of a chip alone: plain glass shows its rim beyond its rectangle,
/// the chosen one and solid paper (Clean) do not.
fn solo(ui: &mut Ui, it: &Item) {
    let gel = &it.gel;
    let clean = clean::on(ui.ctx);
    let dark = ui.ctx.theme.dark;
    let shape = if it.selected || clean { gel.rect } else { gel.rect.shrink(OVERHANG) };
    // The fold pushes its button past its place and lets it settle: the chip
    // rides along, or the menu lands beside it.
    let off = fold_offset(ui.ctx, it.id.with("ctx"));
    // The menu folds back to the size the chip is drawn at.
    ui.ctx.set(it.id.with("ctx").with("shape"), Some((ui.ctx.frame, shape)));
    let mut m = ui.ctx.theme.regular;
    if it.selected && clean {
        m = clean::solid(tone::paper(dark).lerp(CLEAN_CHOSEN, 0.16));
    } else if it.selected {
        // A flat wash, as Kotlin fills it: the glass does not brighten it.
        m.tint = Some(CHIP.alpha(0.94));
        m.tint_follow = 0.0;
        m.inner_glow = 0.04;
    }
    let mut g = Glass::new(shape.translate(off), Corner::Capsule, m);
    let a = ui.ctx.prepare_glass(it.id, &mut g, true);
    // While its menu is out the chip has become the menu, which folds back
    // into the chip's own glass.
    let menu = it.id.with("ctx");
    if hand_over(ui.ctx, menu) {
        publish_look(ui.ctx, menu, m, &g);
        let shown = glyph_alpha(ui.ctx, menu, 0.22);
        if shown > 0.01 {
            let ink = if it.selected { CHOSEN_INK } else { a.surface().text_color() };
            // Above the morph's glass, as the library's buttons draw theirs:
            // under it the returning label was blurred until the fold ended.
            over_morph(ui, menu).text_centered(gel.rect.translate(off), &it.text, ink.fade(shown), gel.scale);
        }
        return;
    }
    gel.apply(&mut g);
    ui.painter().glass(&g);
    let ink = if clean {
        tone::ink(dark)
    } else if it.selected {
        CHOSEN_INK
    } else {
        a.surface().text_color()
    };
    ui.painter().text_centered(gel.rect.translate(off), &it.text, ink, gel.scale);
    ui.focus_ring(it.id, shape, Corner::Capsule);
}

/// Adds a filter chip labelled `label`: [`HEIGHT`] tall as it looks, whether it
/// is the chosen one or not. As in Kotlin the label is Outfit Regular at 16
/// points; the chosen chip is glass washed with [`CHIP`] and its label is dark,
/// the others are plain glass in the surface's ink. `long_press` lets a long
/// press open a context menu on the returned response.
pub fn add(ui: &mut Ui, id: Id, label: &str, selected: bool, long_press: bool) -> Response {
    let (r, it) = place(ui, id, label, selected, long_press);
    solo(ui, &it);
    r
}

/// How the row moved last frame, kept between frames.
#[derive(Clone, Copy, Default)]
struct RowState {
    x: f32,
    has_x: bool,
    chosen: Option<Id>,
    changed_at: f64,
    moving: f32,
}

/// A row of chips that behave like the dock's drops: while the row scrolls or
/// flings, or the chosen chip changes, neighbours pull together and fuse as
/// one piece of liquid glass; at rest each is its own glass, as [`add`] draws
/// it. Add the chips with [`Row::add`] and call [`Row::finish`] after the last.
pub struct Row {
    key: Id,
    items: Vec<Item>,
}

impl Row {
    /// Starts a row; `key` names it for its state.
    pub fn new(ui: &Ui, key: &str) -> Self {
        Self { key: ui.make_id(("chip row", key)), items: Vec::new() }
    }

    /// Adds a chip, as [`add`] does; it is drawn by [`Row::finish`].
    pub fn add(&mut self, ui: &mut Ui, id: Id, label: &str, selected: bool, long_press: bool) -> Response {
        // The owner wants the original chips back: each chip is its own glass,
        // drawn at once, with no fusing while the row moves.
        add(ui, id, label, selected, long_press)
    }

    /// Nothing left to draw: every chip was drawn by [`Row::add`].
    pub fn finish(self, _ui: &mut Ui) {}

    #[allow(dead_code)]
    fn finish_fused(self, ui: &mut Ui) {
        let Row { key, items } = self;
        let mut s: RowState = ui.ctx.get(key);
        let dt = ui.ctx.dt.max(1e-4);
        let first = items.first().map(|i| i.gel.rect.min.x);
        // How fast the row slid since last frame, in points per second.
        let speed = match (first, s.has_x) {
            (Some(x), true) => ((x - s.x) / dt).abs(),
            _ => 0.0,
        };
        if let Some(x) = first {
            s.x = x;
            s.has_x = true;
        }
        let chosen = items.iter().find(|i| i.selected).map(|i| i.id);
        if s.has_x && chosen != s.chosen && s.chosen.is_some() {
            s.changed_at = ui.ctx.time;
        }
        s.chosen = chosen;
        let kick = (1.0 - (ui.ctx.time - s.changed_at) / 0.5).clamp(0.0, 1.0) as f32;
        let want = rust_glass::geometry::smoothstep(30.0, 600.0, speed).max(kick);
        // Ease toward it: quick to gather, slower to part.
        let rate = if want > s.moving { 14.0 } else { 7.0 };
        s.moving += (want - s.moving) * (1.0 - (-dt * rate).exp());
        if s.moving < 0.004 && want == 0.0 {
            s.moving = 0.0;
        }
        let moving = s.moving;
        ui.ctx.set(key, s);
        if moving > 0.0 {
            ui.ctx.request_repaint();
        }
        if moving <= 0.0 || items.len() < 2 {
            for it in &items {
                solo(ui, it);
            }
            return;
        }
        // One piece of glass for the chips in view; the pull exists only while they move.
        let clip = ui.clip.expand(40.0);
        let shown: Vec<&Item> = items.iter().filter(|i| i.gel.rect.intersects(&clip)).collect();
        if shown.is_empty() {
            return;
        }
        let pull = rust_glass::geometry::smoothstep(0.02, 0.5, moving);
        let shapes: Vec<GlassShape> = shown
            .iter()
            .map(|i| {
                let mut r = if i.selected { i.gel.rect } else { i.gel.rect.shrink(OVERHANG) };
                // Drawn a little wider toward both neighbours: they draw together.
                r.min.x -= 4.5 * pull;
                r.max.x += 4.5 * pull;
                GlassShape::new(r, Corner::Capsule).tint(i.selected.then(|| CHIP.alpha(0.86)))
            })
            .collect();
        let fuse = 14.0 * pull;
        let mut g = Glass::group(shapes, ui.ctx.theme.regular).fuse(fuse.max(0.001));
        let a = ui.ctx.prepare_glass(shown[0].id, &mut g, true);
        g.glow = shown.iter().filter_map(|i| i.gel.glow).max_by(|a, b| a.1.total_cmp(&b.1));
        g.brightness = 0.02 * shown.iter().map(|i| i.gel.amount).fold(0.0, f32::max).max(0.0);
        ui.painter().glass(&g);
        for i in &shown {
            let ink = if i.selected { CHOSEN_INK } else { a.surface().text_color() };
            ui.painter().text_centered(i.gel.rect, &i.text, ink, i.gel.scale);
        }
        for i in &shown {
            let r = if i.selected { i.gel.rect } else { i.gel.rect.shrink(OVERHANG) };
            ui.focus_ring(i.id, r, Corner::Capsule);
        }
    }
}
