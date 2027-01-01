//! The menu of a long press on an empty part of a page (Kotlin `PageMenu`): the
//! commenting tools that start at the pressed point (comment, draw, text,
//! sign) over the page's tools (recognise text, crop, edit, add image). It
//! unfolds out of the finger and folds back into it. It is laid out as the
//! app's other long-press menus are.

use rust_glass::accessibility::Role;
use rust_glass::prelude::*;
use super::sheets::pressed;
use crate::i18n::tr;
use crate::kit::menu::width_for;

use super::icons::{self, Glyph};

/// What was chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    Comment,
    Draw,
    Text,
    Sign,
    Recognize,
    Crop,
    Edit,
    Image,
}

/// What the menu needs to know about the page and document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Allowed {
    /// The page has words: no "Recognize text".
    pub has_text: bool,
    pub annotate: bool,
    pub fill: bool,
    /// The document can be changed (Edit PDF, Crop, Add image).
    pub edit: bool,
}

#[derive(Clone, Copy)]
struct At {
    page: usize,
    pt: Vec2,
    screen: Vec2,
    allowed: Allowed,
}

#[derive(Default)]
pub struct PageMenu {
    at: Option<At>,
    open: bool,
    t: Spring,
}

const W: f32 = 236.0;
// The library's menu metrics, in points at the iOS body size.
const PAD: f32 = 9.0;
const ICONS_H: f32 = 49.0;
const ROW_H: f32 = 40.0;
const ICON_X: f32 = 39.3;
const LABEL_X: f32 = 64.2;
const END_PAD: f32 = 20.0;
const DIVIDER_H: f32 = 21.4;
const DIVIDER_INSET: f32 = 24.3;

impl PageMenu {
    pub fn show_at(&mut self, page: usize, pt: Vec2, screen: Vec2, allowed: Allowed) {
        self.at = Some(At { page, pt, screen, allowed });
        self.open = true;
        self.t = Spring::new(0.0);
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Draws it; the chosen action with its page and page point.
    pub fn ui(&mut self, ctx: &mut Context) -> Option<(Pick, usize, Vec2)> {
        let at = self.at?;
        let id = Id::new("viewer page menu");
        if self.t.step(if self.open { 1.0 } else { 0.0 }, ctx.tuning(Tuning::new(0.32, 0.84)), ctx.dt) {
            ctx.request_repaint();
        }
        let p = self.t.value.max(0.0);
        if !self.open && p < 0.01 {
            self.at = None;
            return None;
        }

        let a = at.allowed;
        // Reading the page, then changing it.
        let groups: Vec<Vec<(Pick, Glyph, &str)>> = [
            vec![
                (!a.has_text && a.edit)
                    .then(|| (Pick::Recognize, Glyph::ScanText, tr("common_tool_recognize_text"))),
                a.edit.then(|| (Pick::Crop, Glyph::Crop, tr("common_tool_crop"))),
            ],
            vec![
                a.edit.then(|| (Pick::Edit, Glyph::FilePen, tr("common_tool_edit_pdf"))),
                a.edit.then(|| (Pick::Image, Glyph::ImagePlus, tr("viewer_add_image"))),
            ],
        ]
        .into_iter()
        .map(|g| g.into_iter().flatten().collect::<Vec<_>>())
        .filter(|g| !g.is_empty())
        .collect();
        // The tools on top: the icon, its word, and its full name.
        let mut items: Vec<(Pick, Glyph, &str, &str)> = Vec::new();
        if a.annotate {
            items.push((Pick::Comment, Glyph::CommentPlus, tr("common_tool_comment"), tr("viewer_add_comment")));
            items.push((Pick::Draw, Glyph::Pen, tr("common_tool_draw"), tr("common_tool_draw")));
            items.push((Pick::Text, Glyph::Type, tr("toolbar_tool_text"), tr("viewer_add_text")));
        }
        if a.fill {
            items.push((Pick::Sign, Glyph::Signature, tr("common_sign"), tr("common_sign")));
        }

        // Wide enough for the longest words of the language.
        let k = (ctx.theme.body_size / 17.0).max(1.0);
        let body = TextStyle::new(ctx.theme.body_size);
        let widest = groups
            .iter()
            .flatten()
            .map(|r| ctx.text.layout(r.2, &body).size.x + (LABEL_X + END_PAD) * k)
            .fold(W, f32::max);
        let words: Vec<&str> = items.iter().map(|i| i.2).collect();
        let w = width_for(ctx, &words, widest).min((ctx.screen.width() - 16.0).max(W));
        let (icons_h, row_h, gap) = (ICONS_H * k, ROW_H * k, DIVIDER_H * k);
        let rows: usize = groups.iter().map(Vec::len).sum();
        let dividers = (groups.len() + usize::from(!items.is_empty())).saturating_sub(1);
        let h = 2.0 * PAD
            + if items.is_empty() { 0.0 } else { icons_h }
            + rows as f32 * row_h
            + dividers as f32 * gap;

        let screen = ctx.screen;
        let x = (at.screen.x - w * 0.5).clamp(screen.min.x + 8.0, (screen.max.x - 8.0 - w).max(screen.min.x + 8.0));
        let below = at.screen.y + 24.0;
        let y = if below + h < screen.max.y - 80.0 { below } else { (at.screen.y - h - 24.0).max(screen.min.y + 40.0) };
        let full = Rect::from_min_size(vec2(x, y), vec2(w, h));
        if self.open && (ctx.pressed_outside(full) || ctx.input.take_key(rust_glass::input::Key::Escape)) {
            self.open = false;
        }
        let origin = vec2(full.center().x, if y > at.screen.y { full.min.y } else { full.max.y });
        let scale = vec2(0.6 + 0.4 * p.min(1.05), 0.4 + 0.6 * p.min(1.05));
        let map = |r: Rect| Rect {
            min: origin + vec2((r.min.x - origin.x) * scale.x, (r.min.y - origin.y) * scale.y),
            max: origin + vec2((r.max.x - origin.x) * scale.x, (r.max.y - origin.y) * scale.y),
        };
        let menu = map(full);
        let alpha = (p * 1.6).clamp(0.0, 1.0);

        let layer = ctx.layer(id, Order::Popup);
        let mut ui = Ui::new(ctx, layer, id, screen);
        let mut g = Glass::new(menu, Corner::Radius(26.0), ui.ctx.theme.regular).presence(alpha);
        let look = ui.ctx.prepare_glass(id.with("glass"), &mut g, true);
        ui.painter().glass(&g);
        ui.surface = look.surface();
        let ink = ui.surface.text_color();
        ui.opacity = alpha;
        let rtl = ui.ctx.theme.rtl;
        let ppp = ui.ctx.pixels_per_point.max(1.0);
        let line = Color::black(0.26).lerp(Color::white(0.24), ui.surface.darkness());
        // A hairline across the middle of the gap that starts at `y`.
        let divider = |ui: &mut Ui, y: f32| {
            let at = map(Rect::from_min_size(
                vec2(full.min.x + DIVIDER_INSET, y + gap * 0.5),
                vec2(w - 2.0 * DIVIDER_INSET, 1.0 / ppp),
            ));
            ui.painter().fill(at, 0.0, line);
        };
        let mut chosen = None;
        let mut y = full.min.y + PAD;
        let mut apart = false;
        if !items.is_empty() {
            let cell = (w - 13.0) / items.len() as f32;
            let count = items.len();
            for (i, (pick, glyph, label, name)) in items.into_iter().enumerate() {
                let col = if rtl { count - 1 - i } else { i };
                let r = map(Rect::from_min_size(
                    vec2(full.min.x + 6.5 + cell * col as f32, y),
                    vec2(cell, icons_h),
                ));
                if tap(&mut ui, id.with(("icon", i)), r, r.shrink2(vec2(2.0, 3.0)), 14.0, name, ink, self.open) {
                    chosen = Some(pick);
                }
                icons::draw(&mut ui, vec2(r.center().x, r.min.y + 15.7 * k), 22.0 * k, glyph, ink.fade(alpha), 0.0);
                let style = TextStyle::new(ui.ctx.theme.caption_size).weight(Weight::Medium);
                let l = ui.layout_text(label, &style.truncate((cell - 6.0).max(20.0)));
                let at = vec2(r.center().x - l.size.x * 0.5, r.min.y + 36.3 * k - l.size.y * 0.5);
                ui.painter().text(at, &l, ink);
            }
            y += icons_h;
            apart = true;
        }
        for (g, group) in groups.into_iter().enumerate() {
            if apart {
                divider(&mut ui, y);
                y += gap;
            }
            apart = true;
            for (i, (pick, glyph, label)) in group.into_iter().enumerate() {
                let r = map(Rect::from_min_size(vec2(full.min.x, y), vec2(w, row_h)));
                if tap(&mut ui, id.with(("row", g, i)), r, r.shrink2(vec2(8.0, 1.0)), 12.0, label, ink, self.open) {
                    chosen = Some(pick);
                }
                let icon_x = if rtl { r.max.x - ICON_X * k } else { r.min.x + ICON_X * k };
                icons::draw(&mut ui, vec2(icon_x, r.center().y), 20.0 * k, glyph, ink.fade(alpha), 0.0);
                let style = TextStyle::new(ui.ctx.theme.body_size);
                let l = ui.layout_text(label, &style.truncate(w - (LABEL_X + END_PAD) * k));
                let x = if rtl { r.max.x - LABEL_X * k - l.size.x } else { r.min.x + LABEL_X * k };
                ui.painter().text(vec2(x, r.center().y - l.size.y * 0.5), &l, ink);
                y += row_h;
            }
        }
        let out = chosen.map(|c| (c, at.page, at.pt));
        if out.is_some() {
            self.open = false;
        }
        out
    }
}

/// A pressable cell of the menu: `wash` is where it lights under the finger.
#[allow(clippy::too_many_arguments)]
fn tap(ui: &mut Ui, id: Id, r: Rect, wash: Rect, round: f32, name: &str, ink: Color, live: bool) -> bool {
    let res = ui.interact(id, r, Sense::Click);
    let k = pressed(ui.ctx, &res);
    if k > 0.0 {
        ui.painter().fill(wash, round, ink.alpha(0.09 * k));
    }
    if let Some(n) = ui.access(id, Role::Button, r) {
        n.label(name);
    }
    if res.clicked && live {
        ui.ctx.haptic(Feel::Tap);
        return true;
    }
    false
}
