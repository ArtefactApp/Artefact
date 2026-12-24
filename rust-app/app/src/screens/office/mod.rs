//! The viewer for Word, text and slide documents (`Route::Office`). The
//! PDF viewer is built elsewhere; this one is for what the engine draws with
//! WordCraft and DeckCraft: pages of paper that scroll for a Word or text
//! file, a pager of slides for a deck. Its bottom bar is the office one (Edit
//! or Present, Read aloud, Export as PDF, Save as, Print); More holds Star,
//! Present and Speaker notes. A deck can be shown full screen (Present).

pub(crate) mod slides;
mod word;

#[cfg(test)]
mod tests;

use rust_glass::input::Key;
use rust_glass::prelude::*;
use rust_glass::widgets::menu::{MenuButton, MenuItem};

use crate::kit::editor;
use crate::kit::fonts::Face;
use crate::kit::line_group::LineGroup;
use crate::kit::line_icons::{self, Line};
use crate::mock::{Data, DocId, DocKind, Document};
use crate::mock_office::OfficeDoc;
use crate::shell::{Nav, Route, ToolKind};

const SKY: Color = word::SKY;
/// Where the header ends, below the safe area's top.
const HEADER: f32 = 64.0;
/// The widest the header, the notes and the dock get; wider windows centre them.
const COLUMN: f32 = 840.0;
/// The widest a slide is drawn in the pager.
const SLIDE_MAX: f32 = 1240.0;

#[derive(Default)]
pub struct State {
    opened: Option<DocId>,
    word: word::State,
    slides: slides::State,
    save_as: bool,
    notes: bool,
    /// The last slide whose notes the card showed, to put the new one in at once.
    notes_page: usize,
}

/// What a tap of the screen asked for, done once the frame is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    Back,
    Edit,
    Present,
    ReadAloud,
    ExportPdf,
    SaveAs,
    Print,
    Star,
    Notes,
    QuickPreview,
}

/// The formats Save as offers, by kind: name and extension.
fn formats(kind: DocKind) -> &'static [(&'static str, &'static str)] {
    match kind {
        DocKind::Slides => &[("PDF", "pdf"), ("PowerPoint presentation", "pptx")],
        _ => &[
            ("PDF", "pdf"),
            ("Word document", "docx"),
            ("OpenDocument text", "odt"),
            ("Rich text", "rtf"),
            ("Web page", "html"),
            ("Markdown", "md"),
            ("Plain text", "txt"),
        ],
    }
}

pub fn show(state: &mut State, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data) {
    let Route::Office(id) = nav.current() else { return };
    let Some(doc) = data.doc(id).cloned() else {
        if nav.can_back() {
            nav.back();
        }
        return;
    };
    if state.opened != Some(id) {
        *state = State::default();
        state.opened = Some(id);
        let n = data.office(id).map_or(1, |d| d.slides.len().max(1));
        state.slides = slides::State::for_deck(n);
    }
    let Some(content) = data.office(id).map(|c| c.clone()) else { return };
    let deck = doc.kind == DocKind::Slides;
    let mut content = content;
    let mut act: Option<Act> = None;

    // Present takes the whole screen.
    if deck && state.slides.present {
        if slides::present(&mut state.slides, ctx, &content) {
            ctx.haptic(Feel::Tick);
        }
        return;
    }

    let header_h = HEADER;
    let bottom_h = 8.0 + ctx.theme.control_height + 4.0 + 14.0 + 6.0;
    let body_top = area.min.y + header_h;

    if deck {
        deck_body(state, ctx, area, body_top, bottom_h, &content, &mut act);
    } else {
        word::show(&mut state.word, ctx, area, header_h + 4.0, bottom_h + 12.0, &mut content);
    }
    header(state, ctx, area, &doc, &content, &mut act);

    // The bottom: the office bar, or the format dock while editing.
    if !deck && state.word.editing {
        if word::dock(&mut state.word, ctx, area, &mut content) {
            let changed = word::finish(&mut state.word, &mut content);
            if changed {
                content.saved += 1;
                ctx.toast(Some(Icon::Check), "Changes saved");
                ctx.haptic(Feel::Confirm);
            }
        }
    } else {
        let first = if deck { (Line::Present, "Present") } else { (Line::EditDoc, "Edit") };
        let items = [
            (first.0, first.1, true),
            (Line::Speech, "Read aloud", true),
            (Line::FilePdf, "Export as PDF", true),
            (Line::SaveAs, "Save as", true),
            (Line::Printer, "Print", true),
        ];
        let rect = editor::toolbar_rect(ctx, area, items.len());
        let layer = ctx.layer(Id::new("office bar"), Order::Bar);
        let mut ui = Ui::new(ctx, layer, Id::new("office bar"), rect);
        if let Some(i) = LineGroup::new(&items).show(&mut ui) {
            act = Some(
                [
                    if deck { Act::Present } else { Act::Edit },
                    Act::ReadAloud,
                    Act::ExportPdf,
                    Act::SaveAs,
                    Act::Print,
                ][i],
            );
        }
    }

    // Sheets.
    save_as_sheet(state, ctx, &doc);
    notes_sheet(state, ctx, &content);

    // What was asked.
    match act {
        Some(Act::Back) => {
            nav.back();
        }
        Some(Act::Edit) => word::start(&mut state.word, ctx),
        Some(Act::Present) => {
            state.slides.start_show(ctx);
            ctx.haptic(Feel::Rise);
        }
        Some(Act::ReadAloud) => {
            data.read_aloud_doc = Some(id);
            nav.push(Route::ToolScreen(ToolKind::ReadAloud));
        }
        Some(Act::ExportPdf) => {
            ctx.toast(Some(Icon::Download), format!("Saved as {}.pdf in Downloads", doc.title()))
        }
        Some(Act::SaveAs) => state.save_as = true,
        Some(Act::Print) => ctx.toast(Some(Icon::Check), "Sent to the printer"),
        Some(Act::Star) => {
            if let Some(d) = data.documents.iter_mut().find(|d| d.id == id) {
                d.starred = !d.starred;
                ctx.haptic(Feel::Tap);
            }
        }
        Some(Act::Notes) => state.notes = true,
        Some(Act::QuickPreview) => nav.push(Route::QuickPreview(id)),
        None => {}
    }
    // The edits go back to the mock.
    if let Some(slot) = data.office.get_mut(&id) {
        *slot = content;
    }
}

/// The slides: the pager, the count, and the notes of the slide in front.
fn deck_body(
    state: &mut State,
    ctx: &mut Context,
    area: Rect,
    top: f32,
    bottom: f32,
    deck: &OfficeDoc,
    act: &mut Option<Act>,
) {
    let notes_h = 96.0;
    let pager_area =
        Rect { min: vec2(area.min.x, top), max: vec2(area.max.x, area.max.y - bottom - notes_h - 24.0) };
    slides::show(&mut state.slides, ctx, pager_area, deck);

    let page = state.slides.page();
    let count = deck.slides.len();
    let ink = editor::ink(ctx);
    // "3 of 18" under the slide.
    let l =
        ctx.text.layout(&format!("{} of {}", page + 1, count), &TextStyle::new(13.0).weight(Weight::Medium));
    let card = slides::card(crate::kit::header::column(pager_area, SLIDE_MAX).shrink2(vec2(18.0, 0.0)));
    let at = vec2(area.center().x, card.max.y + 22.0);
    region(ctx, "office count", Rect::from_center_size(at, l.size).expand(8.0), |ui| {
        let r = Rect::from_center_size(at, l.size);
        ui.painter().text_centered(r, &l, ink.fade(0.7), 1.0);
    });

    // The notes card: a glass panel with the notes, or what there is not.
    let notes_rect = Rect::from_min_size(
        vec2(area.min.x + 16.0, area.max.y - bottom - notes_h - 6.0),
        vec2(area.width() - 32.0, notes_h),
    );
    let notes = deck.slides.get(page).map(|s| s.notes.as_str()).unwrap_or("");
    state.notes_page = page;
    let mut tapped = false;
    rust_glass::widgets::panel::Panel::new("office notes card", notes_rect)
        .corner(22.0)
        .material(ctx.theme.regular)
        .padding(14.0)
        .show(ctx, |ui| {
            let hit = ui.interact(ui.make_id("notes card"), notes_rect, Sense::Click);
            tapped = hit.clicked;
            let head = ui.layout_text("Speaker notes", &TextStyle::new(12.0).weight(Weight::Semibold));
            let c = ui.surface.text_color();
            let o = notes_rect.min + vec2(14.0, 12.0);
            ui.painter().text(o + vec2(24.0, 0.0), &head, c.fade(0.7));
            slides::notes_icon(ui, o + vec2(8.0, head.size.y * 0.5), c.fade(0.7));
            let (text, tone) = if notes.is_empty() {
                ("This slide has no speaker notes.", c.fade(0.55))
            } else {
                (notes, c)
            };
            let l = ui.layout_text(text, &TextStyle::new(14.0).wrap(notes_rect.width() - 28.0).max_lines(3));
            ui.painter().text(o + vec2(0.0, head.size.y + 6.0), &l, tone);
        });
    if tapped {
        *act = Some(Act::Notes);
    }
}

/// The Back button, the title and the More menu.
fn header(
    state: &mut State,
    ctx: &mut Context,
    area: Rect,
    doc: &Document,
    content: &OfficeDoc,
    act: &mut Option<Act>,
) {
    let col = crate::kit::header::column(area, COLUMN);
    let row = Rect::from_min_size(vec2(col.min.x + 14.0, area.min.y + 8.0), vec2(col.width() - 28.0, 48.0));
    let h = ctx.theme.control_height;
    let ink = editor::ink(ctx);
    let deck = doc.kind == DocKind::Slides;
    let title = doc.title();
    let sub = if deck {
        format!("{} · {} slides", doc.kind.badge(), content.slides.len())
    } else if state.word.pages > 0 {
        format!("{} · Page {} of {}", doc.kind.badge(), state.word.page + 1, state.word.pages)
    } else {
        doc.kind.badge().to_string()
    };
    let tl = ctx.text.layout(&title, &Face::Jakarta(600).at(16.0).truncate(row.width() - (h + 12.0) * 2.0));
    let sl = ctx.text.layout(&sub, &TextStyle::new(11.5));
    region(ctx, "office header", row, |ui| {
        let back = Rect::from_min_size(vec2(row.min.x, row.center().y - h * 0.5), Vec2::splat(h));
        ui.in_rect("office back", back, |ui| {
            if ui.add(Button::icon_only(Icon::ChevronLeft).back_beat()).clicked() {
                *act = Some(Act::Back);
            }
        });
        // The title and what the document is, centred.
        let mid = row.center().x;
        let total = tl.size.y + sl.size.y;
        let top = row.center().y - total * 0.5;
        ui.painter().text(vec2(mid - tl.size.x * 0.5, top), &tl, ink);
        ui.painter().text(vec2(mid - sl.size.x * 0.5, top + tl.size.y), &sl, ink.fade(0.65));
        let more = Rect::from_min_size(vec2(row.max.x - h, row.center().y - h * 0.5), Vec2::splat(h));
        ui.in_rect("office more", more, |ui| {
            let mut close = false;
            let m = MenuButton::new("").icon(Icon::Ellipsis).menu_width(220.0).show(ui, |ui| {
                let star = if doc.starred { "Remove star" } else { "Star" };
                if ui.add(MenuItem::new(star).icon(Icon::Star)).clicked() {
                    *act = Some(Act::Star);
                    close = true;
                }
                if deck {
                    if ui.add(MenuItem::new("Present").icon(Icon::Play)).clicked() {
                        *act = Some(Act::Present);
                        close = true;
                    }
                    if ui.add(MenuItem::new("Speaker notes").icon(Icon::Copy)).clicked() {
                        *act = Some(Act::Notes);
                        close = true;
                    }
                }
                if ui.add(MenuItem::new("Read aloud").icon(Icon::Volume)).clicked() {
                    *act = Some(Act::ReadAloud);
                    close = true;
                }
                if ui.add(MenuItem::new("Quick preview").icon(Icon::Eye)).clicked() {
                    *act = Some(Act::QuickPreview);
                    close = true;
                }
                if ui.add(MenuItem::new("Print").icon(Icon::Share)).clicked() {
                    *act = Some(Act::Print);
                    close = true;
                }
            });
            if close {
                ui.ctx.set_popup(m.id, false);
            }
        });
    });
}

/// The Save as sheet: a row for each format of the engine.
fn save_as_sheet(state: &mut State, ctx: &mut Context, doc: &Document) {
    let mut open = state.save_as;
    let mut picked: Option<(&str, &str)> = None;
    let fmts = formats(doc.kind);
    let height = 120.0 + fmts.len() as f32 * 52.0;
    rust_glass::widgets::dialog::sheet(ctx, Id::new("office save as"), &mut open, 380.0, height, |ui| {
        ui.heading("Save as");
        ui.space(8.0);
        for (i, (name, ext)) in fmts.iter().enumerate() {
            let rect = ui.allocate(vec2(ui.available_width(), 48.0));
            let r = ui.interact(ui.make_id(("format", i)), rect, Sense::Click);
            let sink = rust_glass::widgets::press::flat_press(ui.ctx, &r);
            let shown = rect.scale_from_center(sink, sink);
            let c = ui.surface.text_color();
            line_icons::draw(
                ui,
                vec2(shown.min.x + 14.0, shown.center().y),
                20.0,
                if *ext == "pdf" { Line::FilePdf } else { Line::EditDoc },
                SKY,
            );
            let l = ui.layout_text(&format!("{name} (.{ext})"), &TextStyle::new(16.0));
            ui.painter().text(vec2(shown.min.x + 40.0, shown.center().y - l.size.y * 0.5), &l, c);
            if r.clicked {
                picked = Some((name, ext));
            }
        }
    });
    state.save_as = open;
    if let Some((_, ext)) = picked {
        state.save_as = false;
        ctx.toast(Some(Icon::Download), format!("Saved as {}.{ext} in Downloads", doc.title()));
        ctx.haptic(Feel::Confirm);
    }
}

/// The speaker notes sheet: the notes of the slide in front, scrolling.
fn notes_sheet(state: &mut State, ctx: &mut Context, deck: &OfficeDoc) {
    let mut open = state.notes;
    let page = state.slides.page();
    let notes = deck.slides.get(page).map(|s| s.notes.clone()).unwrap_or_default();
    let h = (ctx.screen.height() * 0.6).min(520.0);
    rust_glass::widgets::dialog::sheet(ctx, Id::new("office notes"), &mut open, 380.0, h, |ui| {
        ui.heading("Speaker notes");
        ui.secondary(&format!("Slide {}", page + 1));
        ui.space(8.0);
        ScrollArea::new().id("office notes scroll").fade(8.0, 16.0).hide_bars().show(ui, |ui| {
            if notes.is_empty() {
                ui.secondary("This slide has no speaker notes.");
            } else {
                let l = ui.layout_text(&notes, &TextStyle::new(16.0).wrap(ui.available_width()));
                let r = ui.allocate(l.size);
                let c = ui.surface.text_color();
                ui.painter().text(r.min, &l, c);
            }
        });
    });
    if open && ctx.input.take_key(Key::Escape) {
        open = false;
    }
    state.notes = open;
}
