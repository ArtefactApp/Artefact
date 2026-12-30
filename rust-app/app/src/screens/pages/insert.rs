//! The Insert sheet: where the new page goes (before the first ticked page or
//! after the last, or at the start or the end when nothing is ticked) and
//! what it is (a blank page, pages of another file, a scan).

use rust_glass::accessibility::Role;
use rust_glass::prelude::*;
use rust_glass::widgets::press::flat_press;

use super::icons::{self, Glyph, Mark};
use crate::kit::fonts::Face;

/// What the new page is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Blank,
    File,
    Scan,
}

/// The sheet's state.
#[derive(Clone, Copy, Debug)]
pub struct Insert {
    pub open: bool,
    /// After the ticked pages (or at the end), rather than before.
    pub after: bool,
}

impl Default for Insert {
    fn default() -> Self {
        Self { open: false, after: true }
    }
}

/// Where the ticked pages are, which says what the two choices are.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub first: Option<usize>,
    pub last: Option<usize>,
    pub pages: usize,
}

impl Spot {
    /// The labels of "before" and "after".
    pub fn labels(&self) -> [String; 2] {
        match (self.first, self.last) {
            (Some(f), Some(l)) => [format!("Before page {}", f + 1), format!("After page {}", l + 1)],
            _ => [crate::i18n::tr("pages_at_start").into(), crate::i18n::tr("pages_at_end").into()],
        }
    }

    /// The index the new page takes (0 = before the first page).
    pub fn index(&self, after: bool) -> usize {
        match (self.first, self.last, after) {
            (Some(_), Some(l), true) => l + 1,
            (Some(f), _, false) => f,
            (_, _, true) => self.pages,
            _ => 0,
        }
    }
}

/// Draws the sheet. Returns what was chosen and where it goes.
pub fn show(ctx: &mut Context, st: &mut Insert, spot: Spot) -> Option<(Source, usize)> {
    let mut chosen = None;
    let width = (ctx.screen.width() - 28.0).clamp(280.0, 420.0);
    let id = Id::new("pages insert sheet");
    let labels = spot.labels();
    let mut after = st.after as usize;
    let mut open = st.open;
    let mut closed = false;
    sheet(ctx, id, &mut open, width, 372.0, |ui| {
        ui.spacing = 8.0;
        // The title, with Close at the end.
        let w = ui.available_width();
        let head = ui.allocate(vec2(w, 40.0));
        let ink = ui.surface.text_color();
        let title = ui.layout_text(crate::i18n::tr("pages_insert"), &Face::Outfit(700).at(19.0));
        ui.painter().text(
            vec2(head.center().x - title.size.x * 0.5, head.center().y - title.size.y * 0.5),
            &title,
            ink,
        );
        let close = Rect::from_center_size(vec2(head.max.x - 18.0, head.center().y), Vec2::splat(34.0));
        let shut =
            ui.in_rect("insert close", close, |ui| ui.add(Button::icon_only(Icon::Close).small()).clicked());
        closed |= shut;
        ui.space(2.0);
        ui.radio(&mut after, 0, &labels[0]);
        ui.radio(&mut after, 1, &labels[1]);
        ui.space(2.0);
        ui.separator();
        let at = spot.index(after == 1);
        if option(ui, Color::PINK, Glyph::File, crate::i18n::tr("pages_blank_page")) {
            chosen = Some((Source::Blank, at));
        }
        if option(ui, Color::ORANGE, Icon::Copy, crate::i18n::tr("pages_from_file")) {
            chosen = Some((Source::File, at));
        }
        if option(ui, Color::RED, Icon::Camera, crate::i18n::tr("pages_from_scan")) {
            chosen = Some((Source::Scan, at));
        }
    });
    st.after = after == 1;
    if chosen.is_some() || closed {
        open = false;
    }
    st.open = open;
    chosen
}

/// A row of the sheet: a colored tile with an icon, and a label.
fn option(ui: &mut Ui, tint: Color, mark: impl Into<Mark>, label: &str) -> bool {
    let w = ui.available_width();
    let r = ui.allocate_response(vec2(w, 50.0), Sense::Click);
    ui.ctx.focusable(r.id);
    if let Some(n) = ui.access(r.id, Role::Button, r.rect) {
        n.label(label);
    }
    let sink = flat_press(ui.ctx, &r);
    let rect = r.rect.scale_from_center(sink, sink);
    let ink = ui.surface.text_color();
    let wash = ui.surface.fill_color();
    let hover = ui.ctx.animate_bool(r.id.with("hover"), r.hovered || r.held, Tuning::SNAP);
    let tile = Rect::from_center_size(vec2(rect.min.x + 6.0 + 19.0, rect.center().y), Vec2::splat(38.0));
    let text = ui.layout_text(label, &Face::Outfit(500).at(17.0));
    let mut p = ui.painter();
    p.fill(rect, 16.0, wash.fade(hover));
    p.fill(tile, 11.0, tint);
    icons::draw(&mut p, tile.center(), 20.0, mark, Color::WHITE);
    p.text(vec2(tile.max.x + 14.0, rect.center().y - text.size.y * 0.5), &text, ink);
    r.clicked
}
