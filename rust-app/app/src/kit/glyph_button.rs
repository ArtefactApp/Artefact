//! Glass buttons that carry one of the app's own glyphs (`kit::glyphs`), for
//! the icons the library's `Icon` set does not have. They are `Button::icon_only`
//! and `ButtonGroup` again, with the glyph drawn in place of the icon: the same
//! glass, the same press, the same haptic, the same focus ring.

use rust_glass::accessibility::Role;
use rust_glass::context::Cursor;
use rust_glass::prelude::*;
use rust_glass::widgets::button::tinted;
use rust_glass::widgets::press::PressEffect;

use super::glyphs::{self, Glyph};

/// Width of the glyph, in points: what `Button` gives its icon.
const GLYPH: f32 = 17.0;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Glass,
    Prominent,
    Tinted(Color),
}

/// A round glass button with a glyph. Like `Button::icon_only`.
pub struct GlyphButton<'a> {
    glyph: Glyph,
    label: &'a str,
    kind: Kind,
    dim: f32,
    large: bool,
}

impl<'a> GlyphButton<'a> {
    /// A button showing `glyph`; `label` is what a screen reader says.
    pub fn new(glyph: Glyph, label: &'a str) -> Self {
        Self { glyph, label, kind: Kind::Glass, dim: 1.0, large: false }
    }
    /// The large size of `Button`: 136 percent of the control height.
    pub fn large(mut self) -> Self {
        self.large = true;
        self
    }
    /// Glass in the accent color, for the main action.
    pub fn prominent(mut self) -> Self {
        self.kind = Kind::Prominent;
        self
    }
    /// Glass tinted with `color`.
    pub fn tinted(mut self, color: Color) -> Self {
        self.kind = Kind::Tinted(color);
        self
    }
    /// Draws the glyph at this strength, from 0 to 1, for a button that has
    /// nothing to do right now but still takes the tap.
    pub fn dim(mut self, strength: f32) -> Self {
        self.dim = strength;
        self
    }
}

impl Widget for GlyphButton<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let h = ui.ctx.theme.control_height * if self.large { 1.36 } else { 1.0 };
        let rect = ui.allocate(vec2(h, h));
        let id = ui.next_id();
        let r = ui.interact(id, rect, Sense::Click);
        let strength = if ui.enabled { 1.0 } else { 0.0 };
        let gel = PressEffect::update(ui.ctx, &r, strength);
        if r.clicked {
            ui.ctx.haptic(Feel::Tap);
        }
        if let Some(n) = ui.access(id, Role::Button, rect) {
            n.label(self.label);
        }
        if ui.enabled {
            ui.ctx.focusable(id);
        }
        if r.hovered {
            ui.ctx.cursor = Cursor::Pointer;
        }
        let accent = ui.ctx.theme.accent;
        let fill = match self.kind {
            Kind::Prominent => Some(accent),
            Kind::Tinted(c) => Some(c),
            Kind::Glass => None,
        };
        let mut color = ui.surface.text_color();
        if ui.surface.is_glass() {
            // Glass on glass muddies both: on a glass surface a button is a fill.
            let base = fill.unwrap_or(ui.surface.fill_color());
            let lit = Color::white(0.05 * gel.hover + 0.08 * gel.amount.max(0.0));
            let mut p = ui.painter();
            p.fill(gel.rect, Corner::Capsule, base);
            p.fill(gel.rect, Corner::Capsule, lit);
            if fill.is_some() {
                color = Color::WHITE;
            }
        } else {
            let mut m = ui.ctx.theme.regular;
            if let Some(c) = fill {
                m = tinted(m, c);
            }
            let mut g = Glass::new(gel.rect, Corner::Capsule, m);
            let a = ui.ctx.prepare_glass(id, &mut g, true);
            gel.apply(&mut g);
            color = if fill.is_some() { Color::WHITE } else { a.surface().text_color() };
            ui.painter().glass(&g);
        }
        let size = if self.large { GLYPH + 4.0 } else { GLYPH };
        glyphs::draw(ui, gel.rect.center(), size * gel.scale, self.glyph, color.fade(self.dim));
        ui.focus_ring(id, gel.rect, Corner::Capsule);
        r
    }
}

/// A row of glyph buttons on one piece of glass, like `ButtonGroup`. Each item
/// is a glyph, what a screen reader says, and whether it has anything to do:
/// one that has not is drawn faint and still takes the tap.
pub struct GlyphGroup<'a> {
    items: &'a [(Glyph, &'a str, bool)],
    large: bool,
}

/// The size of a [`GlyphGroup`]: bar height, the width of each item, the glyph.
pub fn group_metrics(ctx: &Context, large: bool) -> (f32, f32, f32) {
    let h = ctx.theme.control_height + 4.0;
    if large {
        // A toolbar at the foot of a page, as iOS draws one: taller, roomier, larger glyphs.
        let h = (h * 1.25).round();
        (h, h + 18.0, 22.0)
    } else {
        (h, h + 4.0, 18.0)
    }
}

impl<'a> GlyphGroup<'a> {
    pub fn new(items: &'a [(Glyph, &'a str, bool)]) -> Self {
        Self { items, large: false }
    }

    /// The larger size, for a page's toolbar.
    pub fn large(mut self) -> Self {
        self.large = true;
        self
    }

    /// Returns the index of the item tapped.
    pub fn show(self, ui: &mut Ui) -> Option<usize> {
        let (h, cell, glyph) = group_metrics(ui.ctx, self.large);
        let n = self.items.len() as f32;
        let rect = ui.allocate(vec2(cell * n, h));
        let id = ui.next_id();
        let mut clicked = None;
        let mut gels = Vec::with_capacity(self.items.len());
        let mut bar = rect;
        let mut press: f32 = 0.0;
        for (i, item) in self.items.iter().enumerate() {
            let r = Rect::from_min_size(vec2(rect.min.x + cell * i as f32, rect.min.y), vec2(cell, h));
            let res = ui.interact(id.with(i), r, Sense::Click);
            if let Some(node) = ui.access(res.id, Role::Button, r) {
                node.label(item.1);
            }
            ui.ctx.focusable(res.id);
            if res.clicked {
                clicked = Some(i);
                ui.ctx.haptic(Feel::Tap);
            }
            let g = PressEffect::update(ui.ctx, &res, 1.0);
            press = press.max(g.amount);
            if g.amount.abs() > 0.001 {
                // The whole bar swells around the pressed item.
                bar = bar.union(g.rect.shrink2(vec2(0.0, 1.0)));
            }
            if res.hovered {
                rust_glass::widgets::popup::tooltip(ui.ctx, res.id, r, item.1);
            }
            gels.push((g, r));
        }
        let m = ui.ctx.theme.regular;
        let mut glass = Glass::new(bar, Corner::Capsule, m);
        let a = ui.ctx.prepare_glass(id, &mut glass, true);
        glass.brightness = 0.02 * press;
        glass.glow = gels.iter().filter_map(|g| g.0.glow).max_by(|a, b| a.1.total_cmp(&b.1));
        let color = a.surface().text_color();
        let hl = a.surface().fill_color();
        {
            let mut p = ui.painter();
            p.glass(&glass);
            for (g, r) in &gels {
                p.fill(r.shrink(4.0), Corner::Capsule, hl.fade(g.hover * 0.8));
            }
        }
        for (i, (g, _)) in gels.iter().enumerate() {
            let dim = if self.items[i].2 { 1.0 } else { 0.4 };
            glyphs::draw(ui, g.rect.center(), glyph * g.scale, self.items[i].0, color.fade(dim));
        }
        clicked
    }
}
