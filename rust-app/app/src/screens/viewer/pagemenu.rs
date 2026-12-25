//! The menu of a long press on an empty part of a page (Kotlin `PageMenu`): the
//! commenting tools that start at the pressed point (comment, draw, text,
//! sign) over the page's tools (recognise text, crop, edit, add image). It
//! unfolds out of the finger and folds back into it.

use rust_glass::accessibility::Role;
use rust_glass::prelude::*;
use super::sheets::pressed;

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
const ICONS_H: f32 = 64.0;
const ROW_H: f32 = 46.0;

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
        let rows: Vec<(Pick, Glyph, &str)> = [
            (!a.has_text && a.edit).then_some((Pick::Recognize, Glyph::ScanText, "Recognize text")),
            a.edit.then_some((Pick::Crop, Glyph::Crop, "Crop pages")),
            a.edit.then_some((Pick::Edit, Glyph::FilePen, "Edit PDF")),
            a.edit.then_some((Pick::Image, Glyph::ImagePlus, "Add image")),
        ]
        .into_iter()
        .flatten()
        .collect();
        let icons_h = if a.annotate || a.fill { ICONS_H } else { 0.0 };
        let h = 12.0 + icons_h + rows.len() as f32 * ROW_H;

        let screen = ctx.screen;
        let x = (at.screen.x - W * 0.5).clamp(screen.min.x + 8.0, (screen.max.x - 8.0 - W).max(screen.min.x + 8.0));
        let below = at.screen.y + 24.0;
        let y = if below + h < screen.max.y - 80.0 { below } else { (at.screen.y - h - 24.0).max(screen.min.y + 40.0) };
        let full = Rect::from_min_size(vec2(x, y), vec2(W, h));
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
        let mut chosen = None;
        let mut y = full.min.y + 6.0;
        if icons_h > 0.0 {
            let mut items = vec![];
            if a.annotate {
                items.push((Pick::Comment, Glyph::CommentPlus, "Add comment"));
                items.push((Pick::Draw, Glyph::Pen, "Draw"));
                items.push((Pick::Text, Glyph::Type, "Add text"));
            }
            if a.fill {
                items.push((Pick::Sign, Glyph::Signature, "Sign"));
            }
            let cell = (W - 12.0) / items.len().max(1) as f32;
            for (i, (pick, glyph, label)) in items.into_iter().enumerate() {
                let r = map(Rect::from_min_size(vec2(full.min.x + 6.0 + cell * i as f32, y), vec2(cell, 56.0)));
                if tap(&mut ui, id.with(("icon", i)), r, label, ink, self.open) {
                    chosen = Some(pick);
                }
                icons::draw(&mut ui, r.center(), 23.0, glyph, ink.fade(alpha), 0.0);
            }
            y += 56.0;
            let line = map(Rect::from_min_size(vec2(full.min.x + 16.0, y + 2.0), vec2(W - 32.0, 1.0)));
            ui.painter().fill(line, 0.0, ink.alpha(0.12));
            y += 8.0;
        }
        for (i, (pick, glyph, label)) in rows.into_iter().enumerate() {
            let r = map(Rect::from_min_size(vec2(full.min.x + 6.0, y), vec2(W - 12.0, ROW_H)));
            if tap(&mut ui, id.with(("row", i)), r, label, ink, self.open) {
                chosen = Some(pick);
            }
            icons::draw(&mut ui, vec2(r.min.x + 22.0, r.center().y), 20.0, glyph, ink.fade(alpha), 0.0);
            let l = ui.layout_text(label, &TextStyle::new(15.0).weight(Weight::Medium));
            ui.painter().text(vec2(r.min.x + 44.0, r.center().y - l.size.y * 0.5), &l, ink);
            y += ROW_H;
        }
        let out = chosen.map(|c| (c, at.page, at.pt));
        if out.is_some() {
            self.open = false;
        }
        out
    }
}

/// A pressable cell of the menu.
fn tap(ui: &mut Ui, id: Id, r: Rect, label: &str, ink: Color, live: bool) -> bool {
    let res = ui.interact(id, r, Sense::Click);
    let k = pressed(ui.ctx, &res);
    if k > 0.0 {
        ui.painter().fill(r, 16.0, ink.alpha(0.09 * k));
    }
    if let Some(n) = ui.access(id, Role::Button, r) {
        n.label(label);
    }
    if res.clicked && live {
        ui.ctx.haptic(Feel::Tap);
        return true;
    }
    false
}
