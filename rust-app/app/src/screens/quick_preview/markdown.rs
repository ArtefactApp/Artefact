//! A Markdown file in the card, read-only, as Kotlin's Quick Look shows it:
//! the file's blocks one under the other (headings, lists, ticks, quotes,
//! code, tables, rules, pictures as their words). Links are drawn, not
//! followed from here.

use rust_glass::prelude::*;

use crate::screens::note::md_file::{self, Align, Block, Doc, Kind, Span};

/// Larger than this is not read.
pub const MAX_BYTES: u64 = 2 << 20;
const LINK: u32 = 0x2E9BFF;

/// The names shown as Markdown.
pub fn is_markdown(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.ends_with(".md") || n.ends_with(".markdown")
}

pub fn parse(text: String) -> Doc {
    md_file::open(text)
}

/// Words of several styles, wrapped to `width`, starting `indent` in.
fn rich(ui: &mut Ui, spans: &[Span], base: TextStyle, indent: f32, width: f32, ink: Color) {
    let line_h = (base.size * 1.55).round();
    let mut frags = Vec::new();
    let (mut x, mut row) = (0.0f32, 0usize);
    for (si, span) in spans.iter().enumerate() {
        let mut style = base;
        if span.bold {
            style = style.weight(Weight::Bold);
        }
        if span.italic {
            style = style.italic();
        }
        if span.code {
            style = style.mono();
        }
        for (li, piece) in span.text.split('\n').enumerate() {
            if li > 0 {
                row += 1;
                x = 0.0;
            }
            for word in piece.split_inclusive(' ') {
                let layout = ui.layout_text(word, &style);
                let adv = layout.caret(word.len()).0;
                if x > 0.0 && x + adv > width + 0.5 && !word.trim().is_empty() {
                    row += 1;
                    x = 0.0;
                }
                frags.push((x, row, si, layout, adv));
                x += adv;
            }
        }
    }
    let mut rect = ui.allocate(vec2(width + indent, line_h * (row + 1) as f32));
    rect.min.x += indent;
    if !rect.intersects(&ui.clip.expand(60.0)) {
        return;
    }
    for (x, row, si, layout, adv) in &frags {
        let span = &spans[*si];
        let at = rect.min + vec2(*x, *row as f32 * line_h + (line_h - layout.size.y) * 0.5);
        let color = if span.link.is_some() { Color::hex(LINK) } else { ink };
        if span.code {
            ui.painter().fill(Rect::from_min_size(at, vec2(*adv, layout.size.y)), 4.0, ink.fade(0.10));
        }
        ui.painter().text(at, layout, color);
        let line = |y: f32| (vec2(at.x, y), vec2(at.x + adv, y));
        if span.strike {
            let (a, b) = line(at.y + layout.size.y * 0.55);
            ui.painter().line(a, b, 1.3, color);
        }
        if span.link.is_some() {
            let (a, b) = line(at.y + layout.size.y - 1.0);
            ui.painter().line(a, b, 1.0, color);
        }
    }
}

fn heading_size(level: u8, body: f32) -> f32 {
    body + match level {
        1 => 11.0,
        2 => 6.0,
        3 => 3.0,
        _ => 1.0,
    }
}

fn block(ui: &mut Ui, b: &Block, ink: Color) {
    let body = ui.ctx.theme.body_size + 1.0;
    let indent = 22.0 * b.depth as f32;
    let full = ui.available_width();
    let width = (full - indent).max(40.0);
    match b.kind {
        Kind::Heading => {
            let style = TextStyle::new(heading_size(b.level, body)).weight(Weight::Bold);
            rich(ui, &b.spans, style, 0.0, full, ink);
        }
        Kind::Paragraph => rich(ui, &b.spans, TextStyle::new(body), indent, width, ink),
        Kind::Item => {
            let top = ui.allocate(vec2(full, 0.0)).min;
            let mark = match (b.checked, b.number) {
                (Some(true), _) => "\u{2611}".to_string(),
                (Some(false), _) => "\u{2610}".to_string(),
                (None, Some(n)) => format!("{n}."),
                (None, None) => "\u{2022}".to_string(),
            };
            let mut spans = b.spans.clone();
            let done = b.checked == Some(true);
            if done {
                spans.iter_mut().for_each(|s| s.strike = true);
            }
            let ink = if done { ink.fade(0.5) } else { ink };
            rich(ui, &spans, TextStyle::new(body), indent + 28.0, width - 28.0, ink);
            let m = [Span { text: mark, ..Span::default() }];
            let slot = Rect::from_min_size(top + vec2(indent, 0.0), vec2(26.0, 40.0));
            ui.in_rect("md mark", slot, |ui| rich(ui, &m, TextStyle::new(body), 0.0, 26.0, ink));
        }
        Kind::Quote => {
            let top = ui.allocate(vec2(full, 0.0)).min;
            rich(ui, &b.spans, TextStyle::new(body), indent + 14.0, width - 14.0, ink.fade(0.8));
            let end = ui.allocate(vec2(full, 0.0)).min;
            let h = (end.y - top.y - ui.spacing).max(8.0);
            ui.painter().fill(Rect::from_min_size(top + vec2(indent, 0.0), vec2(3.0, h)), 1.5, ink.fade(0.35));
        }
        Kind::Code | Kind::Raw => {
            let style = TextStyle::new(body - 3.0).mono().wrap(width - 24.0);
            let layout = ui.layout_text(&b.edit, &style);
            let rect = ui.allocate(vec2(full, layout.size.y + 20.0));
            let panel = Rect { min: rect.min + vec2(indent, 0.0), max: rect.max };
            ui.painter().fill(panel, 14.0, ink.fade(0.09));
            ui.painter().text(panel.min + vec2(12.0, 10.0), &layout, ink);
        }
        Kind::Table => {
            let col = width / b.columns.max(1) as f32;
            for row in 0.. {
                let cells: Vec<_> = b.cells.iter().filter(|c| c.row == row).collect();
                if cells.is_empty() {
                    break;
                }
                let layouts: Vec<_> = cells
                    .iter()
                    .map(|c| {
                        let mut style = TextStyle::new(body - 2.0).wrap(col - 12.0);
                        if c.header {
                            style = style.weight(Weight::Bold);
                        }
                        ui.layout_text(&md_file::words(&c.spans), &style)
                    })
                    .collect();
                let line = layouts.iter().map(|l| l.size.y).fold(0.0f32, f32::max);
                let rect = ui.allocate(vec2(full, line + 12.0));
                for (c, layout) in cells.iter().zip(&layouts) {
                    let free = (col - 12.0 - layout.size.x).max(0.0);
                    let shift = match b.aligns.get(c.col) {
                        Some(Align::Center) => free * 0.5,
                        Some(Align::Right) => free,
                        _ => 0.0,
                    };
                    let at = rect.min + vec2(indent + col * c.col as f32 + 6.0 + shift, 6.0);
                    ui.painter().text(at, layout, ink);
                }
                let y = rect.max.y;
                ui.painter().line(vec2(rect.min.x + indent, y), vec2(rect.max.x, y), 1.0, ink.fade(0.2));
            }
        }
        Kind::Image => {
            // Kotlin's preview lists a picture as its words.
            let words = if b.alt.is_empty() { &b.src } else { &b.alt };
            let spans = [Span { text: words.clone(), italic: true, ..Span::default() }];
            rich(ui, &spans, TextStyle::new(body), indent, width, ink.fade(0.6));
        }
        Kind::Rule => {
            let rect = ui.allocate(vec2(full, 18.0));
            let y = rect.center().y;
            ui.painter().line(vec2(rect.min.x, y), vec2(rect.max.x, y), 1.0, ink.fade(0.3));
        }
    }
}

/// The blocks, in the scroll area the card gives.
pub fn show(ui: &mut Ui, doc: &Doc, ink: Color) {
    ui.spacing = 10.0;
    ui.allocate(vec2(1.0, 4.0));
    for b in &doc.blocks {
        block(ui, b, ink);
    }
    ui.allocate(vec2(1.0, 8.0));
}
