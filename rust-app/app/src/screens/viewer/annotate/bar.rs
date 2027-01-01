//! The bars of a tool: the top bar (Done, the document's title, Undo and
//! Redo), the sub-toolbar at the foot (the tool's choices on one piece of
//! glass), and the hint that says how a tool works. Built from rust-glass's
//! glass, press and morph, like its button group.

use rust_glass::motion::tween;
use rust_glass::path::{Path, Stroke};
use rust_glass::prelude::*;
use rust_glass::widgets::popup::{fill_alpha, fold_offset, glyph_alpha, hand_over, publish_fill};
use rust_glass::widgets::press::PressEffect;

use super::glyph::{self, Mark};
use super::model::*;
use crate::kit::fonts::Face as Font;

/// What an item shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Face {
    Mark(Mark),
    Icon(Icon),
    /// A capital A in a dashed square: add text.
    A,
    /// A filled dot.
    Dot,
    /// A few letters in a serif face (Edit PDF's Bold, Italic, Font).
    Letter { text: &'static str, bold: bool, italic: bool },
    /// Four lines aligned left, centre, right or justified (0..=3).
    Align(u8),
}

/// One item of the sub-toolbar.
#[derive(Clone, Copy, Debug)]
pub enum Item<'a> {
    /// A choice of the tool; lit with the accent when `on`.
    Tool {
        face: Face,
        label: &'a str,
        on: bool,
    },
    /// A property whose picker opens above it: shaded while the picker is out.
    /// `popup` is the picker's id, for the morph.
    Prop {
        face: Face,
        label: &'a str,
        popup: Option<Id>,
    },
    /// A colour swatch that opens the colour picker.
    Dot {
        rgb: Rgb,
        label: &'a str,
        popup: Option<Id>,
    },
    Divider,
}

impl Item<'_> {
    fn width(&self) -> f32 {
        match self {
            Item::Tool { .. } => 46.0,
            Item::Prop { .. } | Item::Dot { .. } => 44.0,
            Item::Divider => 12.0,
        }
    }
}

/// What the sub-toolbar did.
#[derive(Default)]
pub struct BarOut {
    /// The index of the item that was tapped.
    pub tapped: Option<usize>,
    /// Where each item is, for pickers to grow out of.
    pub rects: Vec<Rect>,
    /// The bar.
    pub rect: Rect,
}

/// The height of the sub-toolbar and the gap under it.
pub const BAR_HEIGHT: f32 = 52.0;
pub const BAR_GAP: f32 = 10.0;

/// The room the page keeps clear of the sub-toolbar at the foot of `area`.
pub fn bar_clearance() -> f32 {
    BAR_HEIGHT + BAR_GAP
}

/// Draws the sub-toolbar at the foot of `area`. `appear` runs from 0 (gone)
/// to 1 (at rest): the bar rises out of the edge as it comes.
pub fn sub_bar(ctx: &mut Context, area: Rect, id: Id, items: &[Item], appear: f32) -> BarOut {
    sub_bar_sized(ctx, area, id, items, appear, BAR_HEIGHT)
}

/// The disc an item of the bar is drawn on: what its picker grows out of.
pub fn disc(cell: Rect) -> Rect {
    Rect::from_center_size(cell.center(), Vec2::splat(cell.height()))
}

/// [`sub_bar`] `height` tall.
pub fn sub_bar_sized(ctx: &mut Context, area: Rect, id: Id, items: &[Item], appear: f32, height: f32) -> BarOut {
    let mut out = BarOut::default();
    if appear <= 0.001 {
        return out;
    }
    let natural: f32 = items.iter().map(|i| i.width()).sum::<f32>() + 8.0;
    let room = (area.width() - 24.0).max(120.0);
    let fit = (room / natural).min(1.0);
    let width = natural * fit;
    let rise = (1.0 - appear) * height * 0.9;
    let top = area.max.y - BAR_GAP - height + rise;
    let rect = Rect::from_min_size(vec2(area.center().x - width * 0.5, top), vec2(width, height));
    out.rect = rect;
    let layer = ctx.layer(id, Order::Bar);
    let mut ui = Ui::new(ctx, layer, id, rect);
    ui.opacity = appear.clamp(0.0, 1.0);
    // Blocks the page under it, so a touch on the bar draws nothing.
    ui.ctx.interact(id.with("block"), rect, Rect::EVERYTHING, layer, Sense::Hover);

    let mut x = rect.min.x + 4.0 * fit;
    let h = height - 8.0;
    let mut cells = Vec::with_capacity(items.len());
    for (i, item) in items.iter().enumerate() {
        let w = item.width() * fit;
        let r = Rect::from_min_size(vec2(x, rect.min.y + 4.0), vec2(w, h));
        x += w;
        let tappable = !matches!(item, Item::Divider);
        let res = if tappable { Some(ui.interact(id.with(("item", i)), r, Sense::Click)) } else { None };
        let gel = res.as_ref().map(|res| PressEffect::update(ui.ctx, res, 1.0));
        if let Some(res) = &res {
            ui.ctx.focusable(res.id);
            if res.clicked {
                out.tapped = Some(i);
                ui.ctx.haptic(Feel::Tap);
            }
        }
        out.rects.push(r);
        cells.push((r, res, gel));
    }

    // The bar swells around the pressed item.
    let mut bar = rect;
    let mut press: f32 = 0.0;
    for (_, _, gel) in &cells {
        if let Some(g) = gel {
            press = press.max(g.amount);
            if g.amount.abs() > 0.001 {
                bar = bar.union(g.rect.shrink2(vec2(0.0, 1.0)));
            }
        }
    }
    let mut glass = Glass::new(bar, Corner::Capsule, ui.ctx.theme.regular).presence(appear.clamp(0.0, 1.0));
    let backdrop = ui.ctx.prepare_glass(id, &mut glass, true);
    glass.brightness = 0.02 * press;
    glass.glow = cells.iter().filter_map(|c| c.2.and_then(|g| g.glow)).max_by(|a, b| a.1.total_cmp(&b.1));
    let surface = backdrop.surface();
    let ink = surface.text_color();
    let accent = ui.ctx.theme.accent;
    ui.surface = surface;
    ui.painter().glass(&glass);

    for (i, (r, res, gel)) in cells.iter().enumerate() {
        let c = r.center();
        match items[i] {
            Item::Divider => {
                let line = Rect::from_center_size(c, vec2(1.0, 26.0));
                ui.painter().fill(line, 0.0, surface.fill_color());
            }
            Item::Tool { face, label, on } => {
                let (Some(res), Some(g)) = (res, gel) else { continue };
                let lit = ui.ctx.animate_bool(res.id.with("lit"), on, Tuning::SMOOTH);
                let disc = Rect::from_center_size(c, Vec2::splat(r.height().min(r.width() + 2.0)) * g.scale);
                let hover = surface.fill_color().fade(g.hover * 0.8 * (1.0 - lit));
                ui.painter().fill(disc, Corner::Capsule, hover);
                if lit > 0.002 {
                    ui.painter().fill(
                        disc.scale_from_center(0.82 + 0.18 * lit, 0.82 + 0.18 * lit),
                        Corner::Capsule,
                        accent.fade(lit),
                    );
                }
                let color = ink.lerp(Color::WHITE, lit);
                face_draw(&mut ui, c, 22.0 * g.scale, face, color);
                tip(&mut ui, res, label);
            }
            Item::Prop { face, label, popup } => {
                let (Some(res), Some(g)) = (res, gel) else { continue };
                let open = popup.is_some_and(|p| ui.ctx.popup_open(p));
                let shade = ui.ctx.animate_bool(res.id.with("shade"), open, Tuning::SMOOTH);
                let d = Rect::from_center_size(c, Vec2::splat(r.height()) * g.scale);
                let fill = surface.fill_color().fade(g.hover * 0.8 + shade);
                // The picker grows out of this disc and lands back in it.
                let (mut under, mut glyph, mut nudge) = (1.0, 1.0, Vec2::ZERO);
                if let Some(p) = popup {
                    ui.ctx.set(p.with("shape"), Some((ui.ctx.frame, disc(*r))));
                    if hand_over(ui.ctx, p) {
                        publish_fill(ui.ctx, p, surface.fill_color());
                        under = fill_alpha(ui.ctx, p);
                        glyph = glyph_alpha(ui.ctx, p, 0.22);
                        nudge = fold_offset(ui.ctx, p);
                    }
                }
                let draw = |ui: &mut Ui| {
                    ui.painter().fill(d.translate(nudge), Corner::Capsule, fill.fade(under));
                    face_draw(ui, c + nudge, 22.0 * g.scale, face, ink.fade(glyph));
                };
                match popup {
                    Some(p) => rust_glass::widgets::popup::above_morph(&mut ui, p, draw),
                    None => draw(&mut ui),
                }
                tip(&mut ui, res, label);
            }
            Item::Dot { rgb, label, popup } => {
                let (Some(res), Some(g)) = (res, gel) else { continue };
                let open = popup.is_some_and(|p| ui.ctx.popup_open(p));
                let ring = ui.ctx.animate_bool(res.id.with("ring"), open, Tuning::SMOOTH);
                let col = color_of(rgb);
                let (mut under, mut nudge) = (1.0, Vec2::ZERO);
                // The picker's morph starts as this dot.
                if let Some(p) = popup {
                    ui.ctx.set(p.with("tint"), Some(col));
                    let dot = Rect::from_center_size(c, Vec2::splat(26.0));
                    ui.ctx.set(p.with("shape"), Some((ui.ctx.frame, dot)));
                    if hand_over(ui.ctx, p) {
                        publish_fill(ui.ctx, p, col);
                        under = fill_alpha(ui.ctx, p);
                        nudge = fold_offset(ui.ctx, p);
                    }
                }
                let d = 26.0 * g.scale;
                let draw = |ui: &mut Ui| {
                    let mut p = ui.painter();
                    let dot = Rect::from_center_size(c + nudge, Vec2::splat(d));
                    p.fill(dot, Corner::Capsule, col.fade(under));
                    p.stroke(dot, Corner::Capsule, 2.0, Color::white(0.85 * under));
                    if ring > 0.002 {
                        let big = Rect::from_center_size(c, Vec2::splat(34.0 + 4.0 * ring) * g.scale);
                        p.stroke(big, Corner::Capsule, 2.0, ink.fade(0.5 * ring * under));
                    }
                };
                match popup {
                    Some(pid) => rust_glass::widgets::popup::above_morph(&mut ui, pid, draw),
                    None => draw(&mut ui),
                }
                tip(&mut ui, res, label);
            }
        }
    }
    // A screen reader says what each item is.
    if ui.ctx.accessibility() {
        for (i, (r, res, _)) in cells.iter().enumerate() {
            let Some(res) = res else { continue };
            let label = match items[i] {
                Item::Tool { label, .. } | Item::Prop { label, .. } | Item::Dot { label, .. } => label,
                Item::Divider => "",
            };
            if let Some(n) = ui.access(res.id, rust_glass::accessibility::Role::Button, *r) {
                n.label(label);
                if matches!(items[i], Item::Tool { on: true, .. }) {
                    n.selected(true);
                }
            }
        }
    }
    out
}

fn tip(ui: &mut Ui, res: &Response, label: &str) {
    if res.hovered && !ui.ctx.input.touch {
        rust_glass::widgets::popup::tooltip(ui.ctx, res.id, res.rect, label);
    }
}

/// The picture of an item.
pub fn face_draw(ui: &mut Ui, c: Vec2, size: f32, face: Face, color: Color) {
    match face {
        Face::Mark(m) => glyph::draw(ui, c, size, m, color),
        Face::Icon(i) => ui.painter().icon(c, size * 0.92, i, color),
        Face::Dot => {
            ui.painter().fill(Rect::from_center_size(c, Vec2::splat(size * 0.42)), Corner::Capsule, color);
        }
        Face::Letter { text, bold, italic } => {
            let face = if bold { Font::FrauncesSlides } else { Font::FrauncesNotes };
            let st = face.at(size * 0.95);
            let st = if italic { st.italic() } else { st };
            let t = ui.layout_text(text, &st);
            let r = Rect::from_center_size(c, Vec2::splat(size));
            ui.painter().text_centered(r, &t, color, 1.0);
        }
        Face::Align(mode) => {
            let w = size * 0.8;
            let rows = [1.0, 0.62, 1.0, 0.62];
            let mut p = ui.painter();
            for (i, k) in rows.iter().enumerate() {
                let lw = if mode == 3 { w } else { w * k };
                let x = match mode {
                    1 => c.x - lw * 0.5,
                    2 => c.x + w * 0.5 - lw,
                    _ => c.x - w * 0.5,
                };
                let y = c.y - size * 0.3 + i as f32 * size * 0.2;
                p.fill(Rect::from_min_size(vec2(x, y - 0.9), vec2(lw, 1.8)), Corner::Capsule, color);
            }
        }
        Face::A => {
            let side = size * 0.92;
            let r = Rect::from_center_size(c, Vec2::splat(side));
            let mut path = Path::new();
            path.rect(r.shrink(0.8));
            let dashed = Stroke::new(1.5).dash(&[side * 0.12, side * 0.1], 0.0);
            let t = ui.layout_text("A", &TextStyle::new(side * 0.6).weight(Weight::Semibold));
            let mut p = ui.painter();
            p.stroke_path(&path, &dashed, color);
            p.text_centered(r, &t, color, 1.0);
        }
    }
}

// ------------------------------------------------------------------ top bar

/// What the top bar did.
#[derive(Default)]
pub struct TopOut {
    pub done: bool,
    pub undo: bool,
    pub redo: bool,
}

/// What the top bar shows.
pub struct Top<'a> {
    pub title: &'a str,
    pub subtitle: &'a str,
    /// Back (an arrow) instead of Done (a check).
    pub back: bool,
    pub can_undo: bool,
    pub can_redo: bool,
}

/// The height of the top bar's row.
pub const TOP_HEIGHT: f32 = 48.0;

/// Draws the top bar of a tool in `area`: the round Done button, the title
/// on a pill of glass, and Undo and Redo on one piece of glass. `appear` is
/// 0 (gone) to 1.
pub fn top_bar(ctx: &mut Context, area: Rect, id: Id, top: &Top, appear: f32) -> TopOut {
    let mut out = TopOut::default();
    if appear <= 0.001 {
        return out;
    }
    let slide = (1.0 - appear) * -14.0;
    let row = Rect::from_min_size(
        vec2(area.min.x + 12.0, area.min.y + 6.0 + slide),
        vec2(area.width() - 24.0, TOP_HEIGHT),
    );
    let layer = ctx.layer(id, Order::Bar);
    let mut ui = Ui::new(ctx, layer, id, row);
    ui.opacity = appear.clamp(0.0, 1.0);

    // Done: a round accent button, the same height as the group.
    let btn = 40.0;
    let done_rect = Rect::from_center_size(vec2(row.min.x + btn * 0.5, row.center().y), Vec2::splat(btn));
    let saved = ui.ctx.theme.control_height;
    ui.ctx.theme.control_height = btn;
    let icon = if top.back { Icon::ChevronLeft } else { Icon::Check };
    let b = ui.in_rect(id.with("done"), done_rect, |ui| {
        let b = Button::icon_only(icon);
        if top.back { ui.add(b) } else { ui.add(b.prominent()) }
    });
    ui.ctx.theme.control_height = saved;
    out.done = b.clicked;

    // Undo and Redo: one piece of glass.
    let group_w = (btn + 4.0) * 2.0;
    let group =
        Rect::from_min_size(vec2(row.max.x - group_w, row.center().y - btn * 0.5), vec2(group_w, btn));
    let saved = ui.ctx.theme.control_height;
    ui.ctx.theme.control_height = btn - 4.0;
    let pick = ui.in_rect(id.with("undo"), group, |ui| {
        let items = [(Mark::Undo, "Undo", top.can_undo), (Mark::Redo, "Redo", top.can_redo)];
        history_group(ui, &items)
    });
    ui.ctx.theme.control_height = saved;
    match pick {
        Some(0) => out.undo = true,
        Some(1) => out.redo = true,
        _ => {}
    }

    // The title pill between them.
    let pill = Rect { min: vec2(done_rect.max.x + 8.0, row.min.y), max: vec2(group.min.x - 8.0, row.max.y) };
    if pill.width() > 40.0 {
        let mut g = Glass::new(pill, Corner::Capsule, ui.ctx.theme.regular).presence(appear.clamp(0.0, 1.0));
        let a = ui.ctx.prepare_glass(id.with("pill"), &mut g, true);
        ui.painter().glass(&g);
        let s = a.surface();
        let title =
            ui.layout_text(top.title, &Font::Outfit(600).at(15.5).truncate((pill.width() - 28.0).max(20.0)));
        let sub =
            ui.layout_text(top.subtitle, &TextStyle::new(12.0).truncate((pill.width() - 28.0).max(20.0)));
        let two = !top.subtitle.is_empty();
        let total = title.size.y + if two { sub.size.y } else { 0.0 };
        let y0 = pill.center().y - total * 0.5;
        let cx = pill.center().x;
        let mut p = ui.painter();
        p.text(vec2(cx - title.size.x * 0.5, y0), &title, s.text_color());
        if two {
            p.text(vec2(cx - sub.size.x * 0.5, y0 + title.size.y), &sub, s.secondary_color());
        }
    }
    out
}

/// A group of two or three round buttons on one piece of glass, like
/// `ButtonGroup`, with marks of this module. A button with nothing to do is
/// drawn faint and still takes the tap.
fn history_group(ui: &mut Ui, items: &[(Mark, &str, bool)]) -> Option<usize> {
    let h = ui.ctx.theme.control_height + 4.0;
    let cell = h + 4.0;
    let rect = ui.allocate(vec2(cell * items.len() as f32, h));
    let id = ui.next_id();
    let mut clicked = None;
    let mut gels = Vec::new();
    let mut bar = rect;
    let mut press: f32 = 0.0;
    for (i, item) in items.iter().enumerate() {
        let r = Rect::from_min_size(vec2(rect.min.x + cell * i as f32, rect.min.y), vec2(cell, h));
        let res = ui.interact(id.with(i), r, Sense::Click);
        ui.ctx.focusable(res.id);
        if res.clicked {
            clicked = Some(i);
            if item.2 {
                ui.ctx.haptic(Feel::Tap);
            }
        }
        let g = PressEffect::update(ui.ctx, &res, if item.2 { 1.0 } else { 0.3 });
        press = press.max(g.amount);
        if g.amount.abs() > 0.001 {
            bar = bar.union(g.rect.shrink2(vec2(0.0, 1.0)));
        }
        if let Some(n) = ui.access(res.id, rust_glass::accessibility::Role::Button, r) {
            n.label(item.1);
        }
        gels.push((g, r));
    }
    let mut glass = Glass::new(bar, Corner::Capsule, ui.ctx.theme.regular);
    let a = ui.ctx.prepare_glass(id, &mut glass, true);
    glass.brightness = 0.02 * press;
    glass.glow = gels.iter().filter_map(|g| g.0.glow).max_by(|a, b| a.1.total_cmp(&b.1));
    let color = a.surface().text_color();
    ui.painter().glass(&glass);
    for (i, (g, _)) in gels.iter().enumerate() {
        let dim = if items[i].2 { 1.0 } else { 0.4 };
        glyph::draw(ui, g.rect.center(), 19.0 * g.scale, items[i].0, color.fade(dim));
    }
    clicked
}

// ------------------------------------------------------------------ hint

/// A short line in the middle of the screen that says how a tool works: it
/// grows in on a spring and fades out.
#[derive(Clone, Debug, Default)]
pub struct Hint {
    text: String,
    since: f64,
    live: bool,
}

/// How long a hint stays, in seconds.
const HINT_TIME: f64 = 2.5;

impl Hint {
    /// Shows `text` from now on.
    pub fn show(&mut self, text: &str, now: f64) {
        self.text = text.to_string();
        self.since = now;
        self.live = true;
    }

    pub fn clear(&mut self) {
        self.live = false;
    }

    /// Sends the hint as a toast, once: from the top, inked for what is behind it.
    pub fn draw(&mut self, ctx: &mut Context, _area: Rect) {
        if std::mem::take(&mut self.live) && ctx.time - self.since < HINT_TIME {
            ctx.toast(None, self.text.clone());
        }
    }
}

/// A round flat button for a glyph, on the glass it sits on: it sinks a
/// little under a finger. A disabled one is faint and does nothing. `tint`
/// colours the glyph (Post, in the accent).
pub fn flat_button(ui: &mut Ui, face: Face, label: &str, enabled: bool, tint: Option<Color>) -> Response {
    let mut r = ui.allocate_response(vec2(44.0, 44.0), Sense::Click);
    if !enabled {
        r.clicked = false;
    }
    let k = rust_glass::widgets::press::flat_press(ui.ctx, &r);
    if r.clicked {
        ui.ctx.haptic(Feel::Tap);
    }
    if let Some(n) = ui.access(r.id, rust_glass::accessibility::Role::Button, r.rect) {
        n.label(label);
    }
    ui.ctx.focusable(r.id);
    let base = tint.unwrap_or(ui.surface.text_color());
    let color = base.fade(if enabled { 1.0 } else { 0.32 });
    face_draw(ui, r.rect.center(), 24.0 * k, face, color);
    r
}
