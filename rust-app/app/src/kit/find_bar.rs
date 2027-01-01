//! Find at the foot, as Preview's, for any document viewer: a Close circle,
//! the field with the count and Clear (and, where the search has them, its
//! options out of the magnifier), and Previous and Next in one capsule, on the
//! shell's bottom row or over the keyboard.

use rust_glass::accessibility::Role;
use rust_glass::input::Key;
use rust_glass::prelude::*;
use rust_glass::widgets::popup::{glyph_alpha, hand_over, popup_from, publish_fill};
use rust_glass::widgets::press::{PressEffect, flat_press};

use crate::kit::doc_shell::{self as shell, Metrics, Symbol};
use crate::kit::field::{self, Field};
use crate::kit::menu::{Art, Row};

/// The bar's height, the gap between its pieces, its margin and its room
/// over the keyboard, measured on the owner's iPhone.
pub const HEIGHT: f32 = 48.0;
const SPACE: f32 = 8.0;
const SIDE: f32 = 16.0;
const STEPS_W: f32 = 88.0;
const OPTIONS_W: f32 = 200.0;

/// What the bar shows and edits.
pub struct Find<'a> {
    pub query: &'a mut String,
    /// Set to give the field the keyboard; taken.
    pub focus: &'a mut bool,
    pub hint: &'a str,
    /// "3 of 12", "No matches".
    pub count: Option<&'a str>,
    /// Nothing was found: the count and the words turn red.
    pub none: bool,
    /// There is something to step through.
    pub steps: bool,
    /// Match Case and Whole Words, where the search has them.
    pub options: Option<(&'a mut bool, &'a mut bool)>,
}

/// What was done.
#[derive(Default)]
pub struct Out {
    pub changed: bool,
    /// -1 previous, 1 next (also Enter).
    pub step: Option<i32>,
    /// The Close circle, or Escape.
    pub close: bool,
}

/// Where the bar is: `shown` (0 to 1) is how far it has come up.
pub fn rect(ctx: &Context, m: &Metrics, shown: f32) -> Rect {
    let foot = m.bottom.min(ctx.usable_area().max.y - SPACE);
    Rect { min: vec2(m.screen.min.x + SIDE, foot - HEIGHT), max: vec2(m.screen.max.x - SIDE, foot) }
        .translate(vec2(0.0, (1.0 - shown) * (HEIGHT + 24.0)))
}

/// Draws the bar. `rise` (0 to 1) is how far Find is open; the bar comes in
/// its second half, once the groups it replaces have left, so glass never
/// crosses glass.
pub fn show(ctx: &mut Context, m: &Metrics, id: Id, rise: f32, mut find: Find) -> Out {
    let mut out = Out::default();
    let shown = ((rise - 0.5) * 2.0).clamp(0.0, 1.0);
    if shown <= 0.002 {
        return out;
    }
    let row = rect(ctx, m, shown);
    let layer = ctx.layer(id, Order::Bar);
    let mut ui = Ui::new(ctx, layer, id, row);
    ui.opacity = shown;
    let close = Rect::from_min_size(row.min, Vec2::splat(HEIGHT));
    let steps_rect = Rect { min: vec2(row.max.x - STEPS_W, row.min.y), max: row.max };
    let field_rect = Rect {
        min: vec2(close.max.x + SPACE, row.min.y),
        max: vec2(steps_rect.min.x - SPACE, row.max.y),
    };
    // The bar takes its touches: none reach what is under it.
    ui.interact(id.with("block"), row, Sense::Hover);
    if shell::circle(&mut ui, close, id.with("close"), Symbol::Icon(Icon::Close), "Close", false, false) {
        out.close = true;
    }
    field_capsule(&mut ui, id, field_rect, &mut find, &mut out);
    steps(&mut ui, id, steps_rect, find.steps, &mut out);
    // After the bar: an open menu takes Escape before Find does.
    if ui.ctx.input.take_key(Key::Escape) {
        out.close = true;
    }
    out
}

/// The field: search options, the words, how many, and Clear.
fn field_capsule(ui: &mut Ui, id: Id, rect: Rect, find: &mut Find, out: &mut Out) {
    let mut g = Glass::new(rect, Corner::Capsule, ui.ctx.theme.regular);
    let a = ui.ctx.prepare_glass(id.with("field"), &mut g, true);
    ui.painter().glass(&g);
    let surface = a.surface();
    let outer = ui.surface;
    ui.surface = surface;
    let ink = surface.text_color();
    let grey = surface.secondary_color();
    let text_id = id.with("text");
    // The bar's other buttons leave the keyboard up: before the field is drawn.
    field::keep_focus(ui.ctx, text_id, rect.expand2(vec2(rect.min.x + SPACE, 0.0)));
    // A tap anywhere in the capsule writes in it.
    if ui.interact(id.with("field tap"), rect, Sense::Click).clicked {
        *find.focus = true;
    }

    let home = Rect::from_center_size(vec2(rect.min.x + 27.0, rect.center().y), Vec2::splat(40.0));
    if let Some((case, whole)) = &mut find.options {
        // Search options, out of the magnifier.
        let menu = id.with("options");
        let r = ui.interact(menu.with("button"), home, Sense::Click);
        let k = flat_press(ui.ctx, &r);
        ui.ctx.focusable(r.id);
        if let Some(n) = ui.access(r.id, Role::Button, home) {
            n.label("Search options");
        }
        if r.clicked && !ui.ctx.popup_open(menu) {
            ui.ctx.haptic(Feel::Tap);
            ui.ctx.set_popup(menu, true);
        }
        ui.ctx.set(menu.with("shape"), Some((ui.ctx.frame, home)));
        if hand_over(ui.ctx, menu) {
            publish_fill(ui.ctx, menu, surface.fill_color().fade(0.0));
        }
        let glyph = ink.fade(glyph_alpha(ui.ctx, menu, 0.22));
        let c = home.center();
        rust_glass::widgets::popup::above_morph(ui, menu, |ui| {
            ui.painter().icon(c, 22.0 * k, Icon::Search, glyph);
            ui.painter().icon(c + vec2(13.0, 1.0), 11.0 * k, Icon::ChevronDown, glyph);
        });
        popup_from(ui.ctx, menu, home, home, OPTIONS_W, |ui| {
            let mark = |on: bool| if on { Art::from(Icon::Check) } else { Art::None };
            if Row::new("Match Case", mark(**case)).show(ui) {
                **case = !**case;
            }
            if Row::new("Whole Words", mark(**whole)).show(ui) {
                **whole = !**whole;
            }
        });
    } else {
        ui.painter().icon(home.center(), 22.0, Icon::Search, ink);
    }

    // Clear at the end, the count before it.
    let mut end = rect.max.x - 10.0;
    let typed = !find.query.is_empty();
    let t = ui.ctx.animate_bool(id.with("clear"), typed, Tuning::new(0.2, 1.0));
    if t > 0.01 {
        let cr = Rect::from_center_size(vec2(end - 16.0, rect.center().y), Vec2::splat(36.0));
        let res = ui.interact(id.with("clear button"), cr, Sense::Click);
        ui.painter().icon(cr.center(), 13.0, Icon::Close, grey.fade(t * if res.held { 0.6 } else { 1.0 }));
        if let Some(n) = ui.access(res.id, Role::Button, cr) {
            n.label("Clear");
        }
        if res.clicked && typed {
            ui.ctx.haptic(Feel::Tap);
            find.query.clear();
            out.changed = true;
            *find.focus = true;
        }
        end -= 34.0 * t;
    }
    let red = Color::hex(0xE5484D);
    let count_t = ui.ctx.animate_bool(id.with("count shown"), find.count.is_some(), Tuning::new(0.2, 1.0));
    if let Some(count) = find.count.filter(|_| count_t > 0.01) {
        let mut l = ui.layout_text(count, &TextStyle::new(13.0));
        // A narrow bar says 0 where the words would run into what is typed.
        if end - l.size.x - rect.min.x < 180.0 {
            let short = count.replace("No matches", "0").replace("Searching...", "\u{2026}");
            l = ui.layout_text(&short, &TextStyle::new(13.0));
        }
        let c = if find.none { red } else { grey };
        ui.painter().text(vec2(end - 4.0 - l.size.x, rect.center().y - l.size.y * 0.5), &l, c.fade(count_t));
        end -= (l.size.x + 10.0) * count_t;
    }

    let x = rect.min.x + 62.0;
    let h = 24.0;
    let at = Rect {
        min: vec2(x, rect.center().y - h * 0.5),
        max: vec2(end.max(x + 40.0), rect.center().y + h * 0.5),
    };
    let focus = std::mem::take(find.focus);
    let query = &mut *find.query;
    let hint = find.hint;
    let words = if find.none { red } else { ink };
    let typed = ui.in_rect("find words", at, |ui| {
        Field::new(text_id, query)
            .single_line()
            .hint(hint)
            .style(TextStyle::new(18.0))
            .ink(words)
            .hint_ink(grey)
            .width(at.width())
            .focus(focus)
            .show(ui)
    });
    out.changed |= typed.changed;
    if typed.enter {
        out.step = Some(1);
    }
    ui.surface = outer;
}

/// Previous and Next, one capsule.
fn steps(ui: &mut Ui, id: Id, rect: Rect, any: bool, out: &mut Out) {
    let half = rect.width() * 0.5;
    let cells = [(Icon::ChevronUp, "Previous match", -1), (Icon::ChevronDown, "Next match", 1)];
    let mut press: f32 = 0.0;
    let mut drawn = Vec::with_capacity(2);
    for (i, (icon, label, dir)) in cells.into_iter().enumerate() {
        let cell = Rect::from_min_size(rect.min + vec2(half * i as f32, 0.0), vec2(half, rect.height()));
        let r = ui.interact(id.with(label), cell, Sense::Click);
        let gel = PressEffect::update(ui.ctx, &r, 1.0);
        press = press.max(gel.amount);
        ui.ctx.focusable(r.id);
        if let Some(n) = ui.access(r.id, Role::Button, cell) {
            n.label(label);
        }
        if r.clicked && any {
            ui.ctx.haptic(Feel::Tap);
            out.step = Some(dir);
        }
        drawn.push((icon, cell.center(), gel.scale));
    }
    let mut g = Glass::new(rect, Corner::Capsule, ui.ctx.theme.regular);
    let a = ui.ctx.prepare_glass(id.with("steps"), &mut g, true);
    g.brightness = 0.02 * press;
    ui.painter().glass(&g);
    let ink = a.surface().text_color().fade(if any { 1.0 } else { 0.35 });
    for (icon, c, scale) in drawn {
        ui.painter().icon(c, 20.0 * scale, icon, ink);
    }
}
