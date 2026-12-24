//! A row of round buttons on one piece of glass (the library's `ButtonGroup`)
//! whose icons are the vector line icons of [`super::line_icons`]: the bottom
//! bar of the office viewer, the dock of the audio screens.

use rust_glass::accessibility::Role;
use rust_glass::prelude::*;
use rust_glass::widgets::press::PressEffect;

use super::line_icons::{self, Line};

/// A row of line-icon buttons on one piece of glass, like `ButtonGroup`. Each
/// item is an icon of [`line_icons`], what a screen reader says, and whether it has anything to do:
/// one that has not is drawn faint and still takes the tap.
pub struct LineGroup<'a> {
    items: &'a [(Line, &'a str, bool)],
    large: bool,
}

impl<'a> LineGroup<'a> {
    pub fn new(items: &'a [(Line, &'a str, bool)]) -> Self {
        Self { items, large: false }
    }

    /// The larger size, for a page's toolbar.
    pub fn large(mut self) -> Self {
        self.large = true;
        self
    }

    /// Returns the index of the item tapped.
    pub fn show(self, ui: &mut Ui) -> Option<usize> {
        let (h, cell, glyph) = super::glyph_button::group_metrics(ui.ctx, self.large);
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
            line_icons::draw(
                ui,
                g.rect.center(),
                (if self.large { glyph } else { 20.0 }) * g.scale,
                self.items[i].0,
                color.fade(dim),
            );
        }
        clicked
    }
}

/// A round glass button with a line icon, like `Button::icon_only`, at any
/// size, with an optional tint and a short text drawn over the icon (the "15"
/// of the skip buttons).
pub struct LineButton<'a> {
    icon: Line,
    label: &'a str,
    tint: Option<Color>,
    diameter: Option<f32>,
    badge: Option<&'a str>,
    icon_size: f32,
}

impl<'a> LineButton<'a> {
    /// A button showing `icon`; `label` is what a screen reader says.
    pub fn new(icon: Line, label: &'a str) -> Self {
        Self { icon, label, tint: None, diameter: None, badge: None, icon_size: 19.0 }
    }
    /// Glass tinted with `color`; the icon turns white.
    pub fn tinted(mut self, color: Color) -> Self {
        self.tint = Some(color);
        self
    }
    /// The width and height, in points. The default is the control height.
    pub fn diameter(mut self, d: f32) -> Self {
        self.diameter = Some(d);
        self
    }
    /// Text over the middle of the icon.
    pub fn badge(mut self, text: &'a str) -> Self {
        self.badge = Some(text);
        self
    }
    /// The icon's size in points.
    pub fn icon_size(mut self, size: f32) -> Self {
        self.icon_size = size;
        self
    }
}

impl Widget for LineButton<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let d = self.diameter.unwrap_or(ui.ctx.theme.control_height);
        let rect = ui.allocate(vec2(d, d));
        let id = ui.next_id();
        let r = ui.interact(id, rect, Sense::Click);
        let gel = PressEffect::update(ui.ctx, &r, if ui.enabled { 1.0 } else { 0.0 });
        if r.clicked {
            ui.ctx.haptic(Feel::Tap);
        }
        if let Some(n) = ui.access(id, Role::Button, rect) {
            n.label(self.label);
        }
        if ui.enabled {
            ui.ctx.focusable(id);
        }
        let mut color = ui.surface.text_color();
        if ui.surface.is_glass() {
            let base = self.tint.unwrap_or(ui.surface.fill_color());
            let lit = Color::white(0.05 * gel.hover + 0.08 * gel.amount.max(0.0));
            let mut p = ui.painter();
            p.fill(gel.rect, Corner::Capsule, base);
            p.fill(gel.rect, Corner::Capsule, lit);
            if self.tint.is_some() {
                color = Color::WHITE;
            }
        } else {
            let mut m = ui.ctx.theme.regular;
            if let Some(c) = self.tint {
                m = rust_glass::widgets::button::tinted(m, c);
            }
            let mut g = Glass::new(gel.rect, Corner::Capsule, m);
            let a = ui.ctx.prepare_glass(id, &mut g, true);
            gel.apply(&mut g);
            color = if self.tint.is_some() { Color::WHITE } else { a.surface().text_color() };
            ui.painter().glass(&g);
        }
        line_icons::draw(ui, gel.rect.center(), self.icon_size * gel.scale, self.icon, color);
        if let Some(text) = self.badge {
            let l = ui.layout_text(text, &TextStyle::new(self.icon_size * 0.3).weight(Weight::Semibold));
            let at = gel.rect.center() + vec2(0.0, 0.5);
            ui.painter().text_centered(Rect::from_center_size(at, l.size), &l, color, gel.scale);
        }
        ui.focus_ring(id, gel.rect, Corner::Capsule);
        r
    }
}
