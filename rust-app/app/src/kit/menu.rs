//! The long-press menus, laid out as iOS lays out its context menus: quick
//! actions on top, thin dividers between groups, each row's icon in a column
//! before its label, and what deletes last, in red.
//!
//! The library's [`MenuItem`] and [`MenuActions`] draw the library's icons
//! only; the app also has glyphs of its own, so [`Row`] and [`cells`] put
//! those in the same places.

use rust_glass::accessibility::Role;
use rust_glass::context::Cursor;
use rust_glass::prelude::*;
pub use rust_glass::widgets::menu::{MenuActions, menu_divider};

use crate::screens::files::glyphs as files;
use crate::kit::line_icons::{self, Line};
use crate::screens::pages::icons as pages;
use crate::screens::viewer::annotate::glyph as viewer;

// The library's menu metrics, in points at the iOS body size.
const ICON_X: f32 = 39.3;
const ICON_SIZE: f32 = 20.0;
/// How much further in a label starts after an icon than without one.
const INDENT: f32 = 64.2 - 20.0;
/// The room a menu keeps at each side of its rows; rows draw over it.
const INSET: f32 = 8.0;
const ACTION_HEIGHT: f32 = 49.0;
const ACTION_PAD: f32 = 6.5;
const ACTION_ICON_Y: f32 = 15.7;
const ACTION_LABEL_Y: f32 = 36.3;
const ACTION_ICON_SIZE: f32 = 22.0;

/// An icon of a menu: the library's, or one of the app's glyphs.
#[derive(Clone, Copy)]
pub enum Art {
    Files(files::Mark),
    Pages(pages::Mark),
    Viewer(viewer::Mark),
    Line(Line),
    /// A filled dot (Fill & Sign's).
    Dot,
    /// Nothing, keeping the column: a choice that is off beside one checked.
    None,
}

impl From<Icon> for Art {
    fn from(icon: Icon) -> Self {
        Art::Files(icon.into())
    }
}

impl From<viewer::Mark> for Art {
    fn from(mark: viewer::Mark) -> Self {
        Art::Viewer(mark)
    }
}

impl From<files::Mark> for Art {
    fn from(mark: files::Mark) -> Self {
        Art::Files(mark)
    }
}

impl From<files::Glyph> for Art {
    fn from(glyph: files::Glyph) -> Self {
        Art::Files(glyph.into())
    }
}

impl From<pages::Glyph> for Art {
    fn from(glyph: pages::Glyph) -> Self {
        Art::Pages(glyph.into())
    }
}

fn draw(ui: &mut Ui, center: Vec2, size: f32, art: Art, color: Color) {
    match art {
        Art::Files(mark) => files::draw(ui, center, size, mark, color),
        Art::Pages(mark) => pages::draw(&mut ui.painter(), center, size, mark, color),
        Art::Viewer(mark) => viewer::draw(ui, center, size, mark, color),
        Art::Line(line) => line_icons::draw(ui, center, size, line, color),
        Art::Dot => ui.painter().fill(Rect::from_center_size(center, Vec2::splat(size * 0.36)), Corner::Capsule, color),
        Art::None => {}
    }
}

/// How much larger than iOS's body text the theme's is, never below 1.
fn scale(ui: &Ui) -> f32 {
    (ui.ctx.theme.body_size / 17.0).max(1.0)
}

/// A menu row with its icon before the label.
pub struct Row<'a> {
    label: &'a str,
    art: Art,
    chevron: bool,
    destructive: bool,
    disabled: bool,
    expands: Option<bool>,
}

impl<'a> Row<'a> {
    pub fn new(label: &'a str, art: impl Into<Art>) -> Self {
        Self { label, art: art.into(), chevron: false, destructive: false, disabled: false, expands: None }
    }

    /// A row that opens more rows under it in place (a submenu), open or
    /// shut: a tap is reported at once and the menu stays.
    pub fn expands(mut self, open: bool) -> Self {
        self.expands = Some(open);
        self
    }

    /// A chevron at the end, on a row that leads to more choices.
    pub fn chevron(mut self, chevron: bool) -> Self {
        self.chevron = chevron;
        self
    }

    /// Red, for what deletes.
    pub fn destructive(mut self, destructive: bool) -> Self {
        self.destructive = destructive;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Shows the row. Returns whether it was chosen, once the menu has folded
    /// back.
    pub fn show(self, ui: &mut Ui) -> bool {
        let k = scale(ui);
        let style = TextStyle::new(ui.ctx.theme.body_size);
        // The library indents a label only for its own icons: spaces make the
        // same room for the app's.
        let space =
            (ui.layout_text("x x x x x", &style).size.x - ui.layout_text("xxxxx", &style).size.x) / 4.0;
        let count = (INDENT * k / space.max(1.0)).round() as usize;
        let room = " ".repeat(count);
        // In a right-to-left language, while the layout is not mirrored, the
        // spaces would move to the other end of the line: a left-to-right mark
        // keeps them first, and the label is isolated so that it still reads
        // its own way.
        let padded = if crate::i18n::rtl() && !ui.ctx.theme.rtl {
            format!("\u{200E}{room}\u{2067}{}\u{2069}", self.label)
        } else {
            format!("{room}{}", self.label)
        };
        let mut item = MenuItem::new(&padded).disabled(self.disabled);
        if self.chevron {
            item = item.chevron();
        }
        if self.destructive {
            item = item.destructive();
        }
        if let Some(open) = self.expands {
            item = item.expands(open);
        }
        let r = ui.add(item);
        ui.ctx.access_label(r.id, self.label);
        let color = if self.disabled {
            ui.surface.tertiary_color()
        } else if self.destructive {
            Color::RED
        } else {
            ui.surface.text_color()
        };
        let x = if ui.ctx.theme.rtl { r.rect.max.x - ICON_X * k } else { r.rect.min.x + ICON_X * k };
        draw(ui, vec2(x, r.rect.center().y), ICON_SIZE * k, self.art, color);
        r.clicked
    }
}

/// One quick action of [`cells`].
pub struct Cell<'a> {
    pub art: Art,
    /// The short word under the icon.
    pub label: &'a str,
    /// What the action is called in full, for screen readers.
    pub name: &'a str,
    pub enabled: bool,
}

/// [`MenuActions`] for the app's own glyphs: a row of quick actions at the top
/// of a menu. Returns the one tapped, at once; the caller closes the menu.
pub fn cells(ui: &mut Ui, cells: &[Cell]) -> Option<usize> {
    let n = cells.len();
    if n == 0 {
        return None;
    }
    let k = scale(ui);
    let w = ui.available_width();
    let slot = ui.allocate(vec2(w, ACTION_HEIGHT * k));
    let row = slot.expand2(vec2(INSET, 0.0)).shrink2(vec2(ACTION_PAD, 0.0));
    let cell_w = row.width() / n as f32;
    let style = TextStyle::new(ui.ctx.theme.caption_size).weight(Weight::Medium);
    let mut picked = None;
    for (i, c) in cells.iter().enumerate() {
        let col = if ui.ctx.theme.rtl { n - 1 - i } else { i };
        let cell = Rect::from_min_size(
            vec2(row.min.x + cell_w * col as f32, row.min.y),
            vec2(cell_w, row.height()),
        );
        let id = ui.make_id(("menu cell", c.name, i));
        let r = ui.interact(id, cell, if c.enabled { Sense::Click } else { Sense::Hover });
        if let Some(node) = ui.access(r.id, Role::MenuItem, cell) {
            node.label(c.name);
        }
        let live = c.enabled && r.hovered;
        if c.enabled {
            ui.ctx.focusable(r.id);
            if r.clicked {
                ui.ctx.haptic(Feel::Tap);
                picked = Some(i);
            }
        }
        if live {
            ui.ctx.cursor = Cursor::Pointer;
        }
        let hover = ui.ctx.animate_bool(r.id, live, Tuning::SNAP);
        let ink = if c.enabled { ui.surface.text_color() } else { ui.surface.tertiary_color() };
        let label = ui.layout_text(c.label, &style.truncate((cell_w - 6.0).max(20.0)));
        let wash = ui.surface.fill_color();
        ui.painter().fill(cell.shrink2(vec2(2.0, 3.0)), 14.0, wash.fade(hover));
        draw(ui, vec2(cell.center().x, cell.min.y + ACTION_ICON_Y * k), ACTION_ICON_SIZE * k, c.art, ink);
        let y = cell.min.y + ACTION_LABEL_Y * k - label.size.y * 0.5;
        ui.painter().text(vec2(cell.center().x - label.size.x * 0.5, y), &label, ink);
        ui.focus_ring(r.id, cell.shrink2(vec2(2.0, 3.0)), 14.0);
    }
    picked
}

/// A menu width, at least `least`, that keeps the words under [`cells`] whole.
pub fn width_for(ctx: &mut Context, labels: &[&str], least: f32) -> f32 {
    let style = TextStyle::new(ctx.theme.caption_size).weight(Weight::Medium);
    let widest = labels.iter().map(|l| ctx.text.layout(l, &style).size.x).fold(0.0f32, f32::max);
    let need = (widest + 16.0) * labels.len() as f32 + 2.0 * ACTION_PAD;
    least.max(need).min((ctx.screen.width() - 16.0).max(least))
}
