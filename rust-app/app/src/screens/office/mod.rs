//! The viewer for Word, text and slide documents (`Route::Office`). The
//! PDF viewer is built elsewhere; this one is for what the engine draws with
//! WordCraft and DeckCraft: pages of paper that scroll for a Word or text
//! file, a pager of slides for a deck. Its bottom bar is the office one (Edit
//! or Present, Read aloud, Export as PDF, Save as, Print); More holds Star,
//! Present and Speaker notes. A deck can be shown full screen (Present).

mod content;
mod info;
pub(crate) mod slides;
mod word;

#[cfg(test)]
mod captures;
#[cfg(test)]
mod tests;

use rust_glass::input::Key;
use rust_glass::prelude::*;
use rust_glass::widgets::menu::{MenuButton, MenuItem};

use crate::backend::{Backend, DocInfo, Fetch, Ticket};
use crate::kit::editor;
use crate::kit::fonts::Face;
use crate::kit::line_group::LineGroup;
use crate::kit::line_icons::{self, Line};
use crate::mock::{Data, DocId, DocKind, Document};
use crate::screens::pages::{PageMenu, PageMenuSpec, PageTool};
use crate::shell::{Nav, Route, ToolKind};
use word::Cx;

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
    /// The document info sheet (a tap on the title).
    about: bool,
    /// The long-press menu of a page.
    menu: PageMenu,
    /// The paragraphs of a Word or text file, as the engine has them.
    paras: content::Words,
    /// Saves and exports on their way, and what to say when they end.
    tickets: Vec<(Ticket, Task)>,
    /// The slide count the pagers were made for.
    deck_len: usize,
    /// The document's info as last read, kept while a new one is coming.
    info: Option<std::sync::Arc<DocInfo>>,
}

/// What a ticket was for.
#[derive(Clone, Debug)]
enum Task {
    /// The edits of Word, written to the file.
    Saved,
    /// A copy written next to the file: its name.
    Wrote(String),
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
    Share,
    Downloads,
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

impl State {
    /// Where editing and saving stand (for the real-file captures).
    #[cfg(test)]
    pub(crate) fn test_state(&self) -> String {
        format!("editing {} tickets {}", self.word.editing, self.tickets.len())
    }

    /// The text of the first paragraph read (for the real-file captures).
    #[cfg(test)]
    pub(crate) fn test_first_text(&self) -> Option<String> {
        self.paras.paras.first().map(|p| p.text.clone())
    }
}

/// The speaker notes of slide `page` ("" until they come).
/// The document's own text for Read aloud: its paragraphs, or the text of each slide. `Ok(None)`
/// on the mock backend (it keeps its sample text); `Err` while the text is still coming.
fn real_text(
    words: &content::Words,
    be: &mut dyn Backend,
    id: DocId,
    info: &DocInfo,
    deck: bool,
) -> Result<Option<crate::mock_office::OfficeDoc>, ()> {
    use crate::mock_office::{Para, ParaStyle, Slide};
    if be.name() == "mock" {
        return Ok(None);
    }
    let mut out = crate::mock_office::OfficeDoc::default();
    if deck {
        for page in 0..info.pages.len() {
            let Fetch::Ready(t) = be.page_text(id, page as u32) else {
                if matches!(be.page_text(id, page as u32), Fetch::Failed(_)) {
                    continue;
                }
                return Err(());
            };
            let text = t.plain_text();
            let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from);
            let title = lines.next().unwrap_or_default();
            out.slides.push(Slide { title, bullets: lines.collect(), notes: notes_of(be, id, page) });
        }
    } else {
        if words.loading {
            return Err(());
        }
        for p in words.paras.iter().filter(|p| p.picture.is_none() && !p.text.trim().is_empty()) {
            let style = if p.look.style == content::ParaStyle::Heading { ParaStyle::Heading } else { ParaStyle::Body };
            out.paras.push(Para { text: p.text.clone(), style, bold: false, italic: false, underline: false, align: Default::default() });
        }
    }
    Ok(Some(out))
}

fn notes_of(be: &mut dyn Backend, id: DocId, page: usize) -> String {
    match be.slide_notes(id, page as u32) {
        Fetch::Ready(n) => n.as_str().to_string(),
        _ => String::new(),
    }
}

/// Where a copy of the file goes: next to it, under `title` and `ext`.
fn out_path(info: &DocInfo, title: &str, ext: &str) -> std::path::PathBuf {
    let dir =
        info.path.as_deref().and_then(|p| p.parent()).map_or_else(std::env::temp_dir, |p| p.to_path_buf());
    let name: String = title.chars().map(|c| if r#"\/:*?"<>|"#.contains(c) { '_' } else { c }).collect();
    let path = dir.join(format!("{name}.{ext}"));
    if info.path.as_deref() == Some(path.as_path()) { dir.join(format!("{name} copy.{ext}")) } else { path }
}

/// Writes the document as `ext` next to the file; the toast comes when it is written.
fn write_copy(state: &mut State, be: &mut dyn Backend, info: &DocInfo, id: DocId, title: &str, ext: &str) {
    let path = out_path(info, title, ext);
    let native = info.path.as_deref().and_then(|p| p.extension()).and_then(|e| e.to_str());
    let name = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let ticket = if native.is_some_and(|n| n.eq_ignore_ascii_case(ext)) {
        be.save_as(id, &path)
    } else {
        be.export(id, ext, &path)
    };
    state.tickets.push((ticket, Task::Wrote(name)));
}

/// Says how the saves and exports ended.
fn settle(state: &mut State, ctx: &mut Context, be: &mut dyn Backend) {
    state.tickets.retain(|(t, task)| {
        let Some(done) = be.take_done(*t) else {
            ctx.request_repaint();
            return true;
        };
        match (done, task) {
            (Ok(_), Task::Saved) => {
                ctx.toast(Some(Icon::Check), "Changes saved");
                ctx.haptic(Feel::Confirm);
            }
            (Ok(_), Task::Wrote(name)) => {
                ctx.toast(Some(Icon::Download), format!("Saved as {name}"));
                ctx.haptic(Feel::Confirm);
            }
            (Err(e), _) => ctx.toast(Some(Icon::Close), format!("Could not save: {e}")),
        }
        false
    });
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
        state.slides.pics.clear(ctx);
        state.word.clear(ctx);
        *state = State::default();
        state.opened = Some(id);
    }
    data.backend.poll();
    let deck = doc.kind == DocKind::Slides;
    let mut act: Option<Act> = None;

    let fetched = data.backend.info(id);
    if let Fetch::Ready(i) = &fetched {
        state.info = Some(i.clone());
    }
    let info = match (fetched, state.info.clone()) {
        (Fetch::Ready(i), _) | (Fetch::Pending, Some(i)) => i,
        (other, _) => {
            // Not open yet, or it would not open: the header and what happened.
            header(state, ctx, area, &doc, 0, &mut act);
            let said = match other {
                Fetch::Failed(e) => e.to_string(),
                _ => {
                    ctx.request_repaint();
                    "Opening".to_string()
                }
            };
            let l = ctx.text.layout(&said, &TextStyle::new(15.0));
            let ink = editor::ink(ctx).fade(0.6);
            region(ctx, "office status", area, |ui| {
                ui.painter().text_centered(Rect::from_center_size(area.center(), l.size), &l, ink, 1.0);
            });
            if act == Some(Act::Back) {
                nav.back();
            }
            return;
        }
    };
    let count = info.pages.len();
    if deck && state.deck_len != count {
        state.deck_len = count;
        state.slides.pics.clear(ctx);
        state.slides = slides::State::for_deck(count.max(1));
        state.slides.ratio =
            info.page(0).map_or(16.0 / 9.0, |p| (p.width / p.height.max(1.0)).clamp(0.5, 3.0));
    }
    settle(state, ctx, data.backend.as_mut());
    let mut cx = Cx { be: data.backend.as_mut(), id, info: &info };

    // Present takes the whole screen.
    if deck && state.slides.present {
        if slides::present(&mut state.slides, ctx, &mut cx) {
            ctx.haptic(Feel::Tick);
        }
        return;
    }

    let header_h = HEADER;
    let bottom_h = 8.0 + ctx.theme.control_height + 4.0 + 14.0 + 6.0;
    let body_top = area.min.y + header_h;

    if deck {
        deck_body(state, ctx, area, body_top, bottom_h, &mut cx, &mut act);
    } else {
        word::show(&mut state.word, ctx, area, header_h + 4.0, bottom_h + 12.0, &mut state.paras, &mut cx);
    }
    header(state, ctx, area, &doc, count, &mut act);

    // The bottom: the office bar, or the format dock while editing.
    if !deck && state.word.editing {
        if word::dock(&mut state.word, ctx, area, &mut state.paras, &mut cx)
            && let Some(t) = word::finish(&mut state.word, &mut state.paras, &mut cx)
        {
            state.tickets.push((t, Task::Saved));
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
        if let Some(i) = LineGroup::new(&items).large().show(&mut ui) {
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

    // A long press on a page (not while typing) opens its menu under the finger.
    let pressed_at = if deck { state.slides.pager.take_held() } else { state.word.held.take() };
    if let Some(at) = pressed_at {
        state.menu.open(ctx, at);
    }
    let spec = PageMenuSpec {
        pdf: false,
        word: !deck && doc.kind != DocKind::Sheets,
        page_has_text: true,
        can_annotate: false,
        can_fill: false,
    };
    match state.menu.show(ctx, spec) {
        Some(PageTool::EditDocument) => act = Some(Act::Edit),
        Some(PageTool::ReadAloud) => act = Some(Act::ReadAloud),
        Some(PageTool::ExportPdf) => act = Some(Act::ExportPdf),
        _ => {}
    }

    // Sheets.
    info::sheet(ctx, &mut state.about, &doc, &info);
    let title = doc.title();
    if let Some(ext) = save_as_sheet(state, ctx, &doc, &info) {
        write_copy(state, cx.be, &info, id, &title, ext);
    }
    let page = state.slides.page();
    let notes = if deck && state.notes { notes_of(cx.be, id, page) } else { String::new() };
    notes_sheet(state, ctx, &notes);

    // What was asked.
    match act {
        Some(Act::Back) => {
            state.menu.close(ctx);
            state.slides.pics.clear(ctx);
            state.word.clear(ctx);
            nav.back();
        }
        Some(Act::Edit) => match &info.read_only {
            Some(why) => ctx.toast(Some(Icon::Close), why.clone()),
            None => word::start(&mut state.word, ctx),
        },
        Some(Act::Present) => {
            state.slides.start_show(ctx);
            ctx.haptic(Feel::Rise);
        }
        Some(Act::ReadAloud) => match real_text(&state.paras, data.backend.as_mut(), id, &info, deck) {
            Err(()) => {
                ctx.toast(Some(Icon::Volume), "Getting the text ready");
                ctx.request_repaint();
            }
            Ok(real) => {
                if let Some(real) = real {
                    data.office.insert(id, real);
                }
                data.read_aloud_doc = Some(id);
                nav.push(Route::ToolScreen(ToolKind::ReadAloud));
            }
        },
        Some(Act::ExportPdf) => write_copy(state, data.backend.as_mut(), &info, id, &title, "pdf"),
        Some(Act::SaveAs) => state.save_as = true,
        Some(Act::Print) => crate::host::hand_doc(ctx, data, id, crate::host::Hand::Print),
        Some(Act::Share) => crate::host::hand_doc(ctx, data, id, crate::host::Hand::Share),
        Some(Act::Downloads) => crate::host::hand_doc(ctx, data, id, crate::host::Hand::Downloads),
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
}

/// The slides: the pager, the count, and the notes of the slide in front.
fn deck_body(
    state: &mut State,
    ctx: &mut Context,
    area: Rect,
    top: f32,
    bottom: f32,
    cx: &mut Cx,
    act: &mut Option<Act>,
) {
    let notes_h = 96.0;
    let pager_area =
        Rect { min: vec2(area.min.x, top), max: vec2(area.max.x, area.max.y - bottom - notes_h - 24.0) };
    slides::show(&mut state.slides, ctx, pager_area, cx);

    let page = state.slides.page();
    let count = cx.info.pages.len();
    let ink = editor::ink(ctx);
    // "3 of 18" under the slide.
    let l =
        ctx.text.layout(&format!("{} of {}", page + 1, count), &TextStyle::new(13.0).weight(Weight::Medium));
    let card = slides::card(
        crate::kit::header::column(pager_area, SLIDE_MAX).shrink2(vec2(18.0, 0.0)),
        state.slides.ratio,
    );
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
    let notes = notes_of(cx.be, cx.id, page);
    let notes = notes.as_str();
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
    pages: usize,
    act: &mut Option<Act>,
) {
    let col = crate::kit::header::column(area, COLUMN);
    let row = Rect::from_min_size(vec2(col.min.x + 14.0, area.min.y + 8.0), vec2(col.width() - 28.0, 48.0));
    let h = ctx.theme.control_height;
    let ink = editor::ink(ctx);
    let deck = doc.kind == DocKind::Slides;
    let title = doc.title();
    let sub = if deck {
        format!("{} · {} slides", doc.kind.badge(), pages)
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
        let title_w = tl.size.x.max(sl.size.x) + 16.0;
        let title_hit = Rect::from_center_size(vec2(mid, row.center().y), vec2(title_w, row.height()));
        let hit = ui.interact(ui.make_id("office title"), title_hit, Sense::Click);
        if let Some(n) = ui.access(hit.id, rust_glass::accessibility::Role::Button, title_hit) {
            n.label("Document info");
        }
        if hit.clicked {
            ui.ctx.haptic(Feel::Tap);
            state.about = true;
        }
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
                if ui.add(MenuItem::new("Share").icon(Icon::Share)).clicked() {
                    *act = Some(Act::Share);
                    close = true;
                }
                if ui.add(MenuItem::new("Save to Downloads").icon(Icon::Download)).clicked() {
                    *act = Some(Act::Downloads);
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
/// Returns the extension picked.
fn save_as_sheet(
    state: &mut State,
    ctx: &mut Context,
    doc: &Document,
    info: &DocInfo,
) -> Option<&'static str> {
    let mut open = state.save_as;
    let mut picked: Option<&'static str> = None;
    let fmts: Vec<_> = formats(doc.kind)
        .iter()
        .filter(|(_, e)| {
            *e == "pdf" || info.export_formats.is_empty() || info.export_formats.iter().any(|f| f == e)
        })
        .collect();
    let height = 120.0 + fmts.len() as f32 * 52.0;
    rust_glass::widgets::dialog::sheet(ctx, Id::new("office save as"), &mut open, 380.0, height, |ui| {
        ui.heading("Save as");
        ui.space(8.0);
        for (i, &&(name, ext)) in fmts.iter().enumerate() {
            let rect = ui.allocate(vec2(ui.available_width(), 48.0));
            let r = ui.interact(ui.make_id(("format", i)), rect, Sense::Click);
            let sink = rust_glass::widgets::press::flat_press(ui.ctx, &r);
            let shown = rect.scale_from_center(sink, sink);
            let c = ui.surface.text_color();
            line_icons::draw(
                ui,
                vec2(shown.min.x + 14.0, shown.center().y),
                20.0,
                if ext == "pdf" { Line::FilePdf } else { Line::EditDoc },
                SKY,
            );
            let l = ui.layout_text(&format!("{name} (.{ext})"), &TextStyle::new(16.0));
            ui.painter().text(vec2(shown.min.x + 40.0, shown.center().y - l.size.y * 0.5), &l, c);
            if r.clicked {
                picked = Some(ext);
            }
        }
    });
    state.save_as = open;
    if picked.is_some() {
        state.save_as = false;
    }
    picked
}

/// The speaker notes sheet: the notes of the slide in front, scrolling.
fn notes_sheet(state: &mut State, ctx: &mut Context, notes: &str) {
    let mut open = state.notes;
    let page = state.slides.page();
    let h = (ctx.screen.height() * 0.6).min(520.0);
    rust_glass::widgets::dialog::sheet(ctx, Id::new("office notes"), &mut open, 380.0, h, |ui| {
        ui.heading("Speaker notes");
        ui.secondary(&format!("Slide {}", page + 1));
        ui.space(8.0);
        ScrollArea::new().id("office notes scroll").fade(8.0, 16.0).hide_bars().show(ui, |ui| {
            if notes.is_empty() {
                ui.secondary("This slide has no speaker notes.");
            } else {
                let l = ui.layout_text(notes, &TextStyle::new(16.0).wrap(ui.available_width()));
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
