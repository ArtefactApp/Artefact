//! The document info sheet of a Word, text or slide file (Kotlin
//! `DocumentInfoSheet`): the paper, its name and kind, tiles for pages, size,
//! page size and folder, what the file says about itself, and whether it has
//! a password. Office files have no signatures or accessibility tags.

use rust_glass::prelude::*;

use crate::backend::DocInfo;
use crate::kit::fonts::Face;
use crate::mock::{DocKind, Document};

/// A page size by its paper name when it is one (A4, Letter ...), else in millimetres.
pub(super) fn page_size_name(w: f32, h: f32) -> String {
    let (a, b) = if w <= h { (w, h) } else { (h, w) };
    let near = |x: f32, y: f32| (a - x).abs() < 3.0 && (b - y).abs() < 3.0;
    let paper = [(595.0, 842.0, "A4"), (420.0, 595.0, "A5"), (842.0, 1191.0, "A3"), (612.0, 792.0, "Letter"), (612.0, 1008.0, "Legal")]
        .iter()
        .find(|(x, y, _)| near(*x, *y))
        .map(|p| p.2);
    let mm = format!("{:.0} \u{d7} {:.0} mm", w / 72.0 * 25.4, h / 72.0 * 25.4);
    paper.map_or_else(|| mm.clone(), |p| format!("{p} \u{b7} {mm}"))
}

/// The file's size as people say it.
pub(super) fn size_text(bytes: u64) -> String {
    let kb = bytes as f64 / 1024.0;
    if kb >= 1024.0 { format!("{:.1} MB", kb / 1024.0) } else { format!("{:.0} KB", kb.ceil()) }
}

/// The tiles: what each is, and its value.
pub(super) fn tiles(doc: &Document, info: &DocInfo) -> Vec<(&'static str, String)> {
    let deck = doc.kind == DocKind::Slides;
    let mut out = vec![(if deck { crate::i18n::tr("info_slides") } else { crate::i18n::tr("pages_title") }, info.pages.len().to_string())];
    let size = if info.file_size > 0 { size_text(info.file_size) } else { doc.size_label() };
    out.push((crate::i18n::tr("info_size"), size));
    if let Some(p) = info.pages.first() {
        out.push((crate::i18n::tr("info_page_size"), page_size_name(p.width, p.height)));
    }
    let folder = info.path.as_deref().and_then(|p| p.parent()).and_then(|p| p.file_name());
    if let Some(f) = folder {
        out.push((crate::i18n::tr("info_where"), f.to_string_lossy().into_owned()));
    }
    out
}

/// Draws the sheet while `open`.
pub(super) fn sheet(ctx: &mut Context, open: &mut bool, doc: &Document, info: &DocInfo) {
    let h = ctx.screen.height() * 0.86;
    let mut closed = false;
    rust_glass::widgets::dialog::sheet(ctx, Id::new("office info"), open, 400.0, h, |ui| {
        ScrollArea::new().id("office info scroll").fade(10.0, 18.0).hide_bars().show(ui, |ui| {
            let ink = ui.surface.text_color();
            let dim = ink.fade(0.62);
            // The document: its paper, a little turned, its name and kind.
            let w = ui.available_width();
            let name = ui.layout_text(&doc.title(), &Face::Jakarta(700).at(19.0).wrap(w - 66.0 - 16.0 - 46.0).max_lines(3));
            let row = ui.allocate(vec2(w, 92.0_f32.max(name.size.y + 34.0)));
            let paper = Rect::from_min_size(row.min + vec2(2.0, 4.0), vec2(62.0, 82.0));
            {
                let mut p = ui.painter();
                p.shadow(paper.translate(vec2(0.0, 3.0)), 8.0, 10.0, Color::black(0.2));
                p.fill(paper, 8.0, Color::WHITE);
                for k in 0..6 {
                    let y = paper.min.y + 14.0 + k as f32 * 10.0;
                    let right = if k % 3 == 2 { paper.max.x - 24.0 } else { paper.max.x - 10.0 };
                    p.line(vec2(paper.min.x + 10.0, y), vec2(right, y), 2.0, Color::black(0.14));
                }
            }
            let x = row.min.x + 80.0;
            ui.painter().text(vec2(x, row.min.y + 4.0), &name, ink);
            let mut chip_x = x;
            let chip_y = row.min.y + 4.0 + name.size.y + 8.0;
            let mut chips = vec![doc.kind.badge()];
            if info.encrypted {
                chips.push("Protected");
            }
            for c in chips {
                let l = ui.layout_text(c, &TextStyle::new(12.0).weight(Weight::Semibold));
                let r = Rect::from_min_size(vec2(chip_x, chip_y), vec2(l.size.x + 20.0, l.size.y + 8.0));
                ui.painter().fill(r, Corner::Capsule, super::SKY.fade(0.16));
                ui.painter().text(r.min + vec2(10.0, 4.0), &l, super::SKY);
                chip_x = r.max.x + 6.0;
            }
            let at = Rect::from_min_size(vec2(row.max.x - 38.0, row.min.y + 2.0), Vec2::splat(38.0));
            ui.in_rect("office info close", at, |ui| {
                if ui.add(Button::icon_only(Icon::Close).back_beat()).clicked() {
                    closed = true;
                }
            });
            ui.space(14.0);
            // The numbers, as tiles.
            for pair in tiles(doc, info).chunks(2) {
                let cell = (w - 8.0) * 0.5;
                let labels: Vec<_> = pair
                    .iter()
                    .map(|(k, v)| {
                        (
                            ui.layout_text(k, &TextStyle::new(12.0)),
                            ui.layout_text(v, &Face::Jakarta(600).at(17.0).wrap(cell - 28.0).max_lines(2)),
                        )
                    })
                    .collect();
                let th = labels.iter().map(|(k, v)| k.size.y + v.size.y + 34.0).fold(0.0, f32::max);
                let row = ui.allocate(vec2(w, th));
                for (i, (k, v)) in labels.iter().enumerate() {
                    let r = Rect::from_min_size(row.min + vec2(i as f32 * (cell + 8.0), 0.0), vec2(cell, th));
                    ui.painter().fill(r, 20.0, ink.fade(0.05));
                    ui.painter().text(r.min + vec2(14.0, 14.0), k, dim);
                    ui.painter().text(r.min + vec2(14.0, 14.0 + k.size.y + 6.0), v, ink);
                }
                ui.space(8.0);
            }
            // What the file says about itself.
            let about: Vec<(&str, &str)> = [(crate::i18n::tr("info_title"), info.title.as_deref()), (crate::i18n::tr("info_author"), info.author.as_deref())]
                .into_iter()
                .filter_map(|(k, v)| v.map(str::trim).filter(|v| !v.is_empty()).map(|v| (k, v)))
                .collect();
            if !about.is_empty() {
                ui.space(10.0);
                let head = ui.layout_text("ABOUT", &TextStyle::new(11.0).weight(Weight::Semibold));
                let r = ui.allocate(vec2(w, head.size.y + 6.0));
                ui.painter().text(r.min + vec2(8.0, 0.0), &head, dim);
                let rows: Vec<_> = about
                    .iter()
                    .map(|(k, v)| {
                        (
                            ui.layout_text(k, &TextStyle::new(13.0).weight(Weight::Medium)),
                            ui.layout_text(v, &TextStyle::new(14.0).wrap(w * 0.62 - 16.0)),
                        )
                    })
                    .collect();
                let total: f32 = rows.iter().map(|(_, v)| v.size.y + 24.0).sum();
                let card = ui.allocate(vec2(w, total));
                ui.painter().fill(card, 20.0, ink.fade(0.05));
                let mut y = card.min.y;
                for (i, (k, v)) in rows.iter().enumerate() {
                    if i > 0 {
                        ui.painter().line(vec2(card.min.x + 16.0, y), vec2(card.max.x, y), 1.0, ink.fade(0.07));
                    }
                    ui.painter().text(vec2(card.min.x + 16.0, y + 12.0), k, dim);
                    ui.painter().text(vec2(card.max.x - 16.0 - v.size.x, y + 12.0), v, ink);
                    y += v.size.y + 24.0;
                }
            }
            // The one yes / no fact of an office file.
            ui.space(16.0);
            let r = ui.allocate(vec2(w, 72.0));
            let on = info.encrypted;
            let mint = Color::rgb(0.2, 0.75, 0.55);
            ui.painter().fill(r, 18.0, if on { mint.fade(0.14) } else { ink.fade(0.04) });
            let c = vec2(r.center().x, r.min.y + 24.0);
            ui.painter().fill(Rect::from_center_size(c, Vec2::splat(22.0)), Corner::Capsule, if on { mint } else { dim.fade(0.5) });
            ui.painter().icon(c, 14.0, if on { Icon::Check } else { Icon::Minus }, Color::WHITE);
            let l = ui.layout_text("Protected", &TextStyle::new(12.0));
            ui.painter().text(vec2(r.center().x - l.size.x * 0.5, r.min.y + 44.0), &l, if on { ink } else { dim });
            ui.space(12.0);
        });
    });
    if closed {
        *open = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_sizes_have_names() {
        assert_eq!(page_size_name(612.0, 792.0), "Letter \u{b7} 216 \u{d7} 279 mm");
        assert_eq!(page_size_name(842.0, 595.0), "A4 \u{b7} 297 \u{d7} 210 mm");
        assert_eq!(page_size_name(720.0, 405.0), "254 \u{d7} 143 mm");
        assert_eq!(size_text(2_500_000), "2.4 MB");
        assert_eq!(size_text(100), "1 KB");
    }
}
