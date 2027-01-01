//! Pieces more than one tool screen uses: the file a tool works on, its card,
//! a drawn page, and the card colour.

use rust_glass::prelude::*;

use crate::mock::{Data, DocKind, Document};

/// The file the tool works on: what a picker would have returned, the newest
/// PDF.
pub fn picked(data: &Data) -> Option<&Document> {
    if let Some(d) = data.tool_doc.and_then(|id| data.documents.iter().find(|d| d.id == id)) {
        return Some(d);
    }
    data.recent_docs()
        .into_iter()
        .find(|d| d.kind == DocKind::Pdf)
        .or_else(|| data.documents.iter().find(|d| d.kind == DocKind::Pdf))
}

/// The fill of a card of content, as Settings has it.
pub fn card_fill(ctx: &mut Context, dark: bool) -> Color {
    if crate::kit::clean::on(ctx) {
        return crate::kit::tone::paper(dark);
    }
    let solid = ctx.theme.reduce_transparency;
    if dark {
        Color::gray(0.13).alpha(if solid { 1.0 } else { 0.88 })
    } else {
        Color::white(if solid { 1.0 } else { 0.86 })
    }
}

/// A page of paper, drawn: a heading, lines of text and a picture, shown
/// while the page's own picture is on the way.
pub fn page(p: &mut rust_glass::Painter, rect: Rect, ink: Color, picture: bool) {
    let w = rect.width();
    let h = rect.height();
    let r = (w * 0.05).clamp(2.0, 6.0);
    p.fill(rect, r, Color::WHITE);
    let x = rect.min.x + w * 0.12;
    let inner = w * 0.76;
    let mut y = rect.min.y + h * 0.10;
    p.fill(Rect::from_min_size(vec2(x, y), vec2(inner * 0.55, h * 0.035)), Corner::Capsule, ink.fade(0.85));
    y += h * 0.075;
    let line = h * 0.016;
    let step = h * 0.034;
    let mut rows = 0;
    while y + line < rect.max.y - h * 0.1 {
        // A picture in the lower part of a large page.
        if picture && rows == 14 {
            let pic = Rect::from_min_size(vec2(x, y + step * 0.4), vec2(inner * 0.5, h * 0.12));
            p.fill(pic, r * 0.5, Color::BLUE.lerp(Color::WHITE, 0.15));
            p.fill(
                Rect::from_min_size(
                    vec2(x + inner * 0.34, pic.min.y + h * 0.05),
                    vec2(inner * 0.3, h * 0.085),
                ),
                r * 0.5,
                Color::ORANGE.lerp(Color::WHITE, 0.1),
            );
            y += h * 0.18;
            rows += 1;
            continue;
        }
        let gap = rows % 6 == 5;
        if !gap {
            let k = if rows % 6 == 4 { 0.6 } else { 1.0 };
            p.fill(Rect::from_min_size(vec2(x, y), vec2(inner * k, line)), Corner::Capsule, ink.fade(0.32));
        }
        y += step;
        rows += 1;
    }
}

/// What the card of a tool's file shows.
pub struct Card {
    pub title: String,
    pub size: String,
    /// The first page, and how far it has faded in.
    pub page: Option<(ImageId, f32)>,
}

/// The card of the file a tool works on: its first page, its name and its
/// size.
pub fn file_card(ui: &mut Ui, card: &Card) {
    let w = ui.available_width();
    let rect = ui.allocate(vec2(w, 72.0));
    let dark = ui.ctx.theme.dark;
    let fill = card_fill(ui.ctx, dark);
    let (ink, soft) = (ui.surface.text_color(), ui.surface.secondary_color());
    let name = ui.layout_text(
        &card.title,
        &TextStyle::new(ui.ctx.theme.body_size + 2.0).weight(Weight::Semibold).truncate(w - 96.0),
    );
    let size = ui.layout_text(
        &format!("PDF \u{2022} {}", card.size),
        &TextStyle::new(ui.ctx.theme.caption_size + 1.0),
    );
    let mut p = ui.painter();
    p.fill(rect, 20.0, fill);
    let thumb = Rect::from_min_size(vec2(rect.min.x + 16.0, rect.center().y - 24.0), vec2(38.0, 48.0));
    p.shadow(thumb.translate(vec2(0.0, 2.0)), 4.0, 8.0, Color::black(0.16));
    p.fill(thumb, 3.0, Color::WHITE);
    if let Some((image, t)) = card.page {
        p.image(thumb, 3.0, image, rust_glass::rect(0.0, 0.0, 1.0, 1.0), Color::WHITE.fade(t));
    }
    let x = thumb.max.x + 14.0;
    let total = name.size.y + 2.0 + size.size.y;
    let y = rect.center().y - total * 0.5;
    p.text(vec2(x, y), &name, ink);
    p.text(vec2(x, y + name.size.y + 2.0), &size, soft);
    let id = ui.next_id();
    if let Some(n) = ui.access(id, rust_glass::accessibility::Role::Label, rect) {
        n.label(format!("{}, PDF, {}", card.title, card.size));
    }
}

/// The size of the file of `doc`: of the real file when the engine has it.
pub fn bytes_of(data: &mut Data, doc: &Document) -> u64 {
    data.backend
        .path(doc.id)
        .and_then(|p| std::fs::metadata(p).ok())
        .map_or(doc.size_kb as u64 * 1024, |m| m.len())
}

/// "1.2 MB" for a size in kilobytes.
pub fn size_text(kb: u32) -> String {
    if kb >= 1024 { format!("{:.1} MB", kb as f32 / 1024.0) } else { format!("{kb} KB") }
}

/// A card with a title and a line under it: what the chosen option means.
/// When the option changes the two lines swap, the old one leaving as the new
/// one comes in.
pub fn note_card(ui: &mut Ui, id: &str, title: &str, body: &str) {
    let w = ui.available_width();
    let dark = ui.ctx.theme.dark;
    let fill = card_fill(ui.ctx, dark);
    let (ink, soft) = (ui.surface.text_color(), ui.surface.secondary_color());
    let inner = w - 36.0;
    let title_style = TextStyle::new(ui.ctx.theme.body_size + 1.0).weight(Weight::Semibold).wrap(inner);
    let body_style = TextStyle::new(ui.ctx.theme.body_size).wrap(inner);
    let t = ui.layout_text(title, &title_style);
    let b = ui.layout_text(body, &body_style);
    let rect = ui.allocate(vec2(w, 18.0 + t.size.y + 4.0 + b.size.y + 18.0));
    ui.painter().fill(rect, 20.0, fill);
    let top = rect.min + vec2(18.0, 18.0);
    super::swap::text(ui, (id, "title"), title, &title_style, top, ink, false, dark);
    super::swap::text(
        ui,
        (id, "body"),
        body,
        &body_style,
        top + vec2(0.0, t.size.y + 4.0),
        soft,
        false,
        dark,
    );
}

/// The fill of a panel a picture sits on: a wash of the control fill, so the
/// white of a page stands out from it.
pub fn wash(ui: &Ui) -> Color {
    ui.surface.fill_color().fade(1.7)
}
