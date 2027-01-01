//! The viewer for Word, text and slide documents (`Route::Office`). The
//! PDF viewer is built elsewhere; this one is for what the engine draws with
//! WordCraft and DeckCraft: pages of paper that scroll for a Word or text
//! file, a pager of slides for a deck. It wears the viewers' shared shell
//! (`chrome`): the title and its document menu, More, Present, and Edit, Info
//! and Share at the foot. A deck can be shown full screen (Present).

mod chrome;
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

use crate::backend::{Backend, DocInfo, Fetch, Ticket};
use crate::kit::doc_shell::{self, Metrics, Swap};
use crate::kit::editor;
use crate::kit::line_icons::{self, Line};
use crate::kit::thumb_sidebar::{MenuRow, Out, Sidebar, View};
use crate::mock::{Data, DocId, DocKind, Document};
use crate::screens::files::Act as FileAct;
use crate::screens::pages::thumbs::Thumbs;
use crate::screens::pages::{PageMenu, PageMenuSpec, PageTool};
use crate::screens::viewer::{canvas, sheets};
use crate::shell::{Nav, Route, ToolKind};
use word::Cx;

const SKY: Color = word::SKY;
/// The widest a slide is drawn in the pager.
const SLIDE_MAX: f32 = 1240.0;

#[derive(Default)]
pub struct State {
    opened: Option<DocId>,
    leave: crate::kit::leave::Leave,
    left: Option<f64>,
    word: word::State,
    slides: slides::State,
    save_as: bool,
    /// The presenter notes under the slide are put away.
    notes_hidden: bool,
    /// The sheet with all of a slide's notes.
    notes: bool,
    /// The slides side by side, at the leading edge.
    sidebar: Sidebar,
    thumbs: Thumbs,
    thumbs_asked: f64,
    /// The title as it changes.
    swap: Swap,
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
    /// Where its tab was left, until the document is here to go back to it.
    restore: Option<crate::tabs::Place>,
}

/// What a ticket was for.
#[derive(Clone, Debug)]
enum Task {
    /// The edits of Word, written to the file.
    Saved,
    /// A copy written next to the file.
    Wrote(std::path::PathBuf),
}

/// What a tap of the screen asked for, done once the frame is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    Back,
    Thumbnails,
    Edit,
    Done,
    Undo,
    Redo,
    Info,
    Rename,
    Move,
    Tabs,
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

/// The speaker notes of slide `page` ("" until they come).
fn notes_of(be: &mut dyn Backend, id: DocId, page: usize) -> String {
    notes_ready(be, id, page).unwrap_or_default()
}

/// The same, `None` while they are on their way.
fn notes_ready(be: &mut dyn Backend, id: DocId, page: usize) -> Option<String> {
    match be.slide_notes(id, page as u32) {
        Fetch::Ready(n) => Some(n.as_str().to_string()),
        Fetch::Pending => None,
        Fetch::Failed(_) => Some(String::new()),
    }
}

/// Where a copy of the file goes: next to it under `title` and `ext`, at a
/// free name (never over a file that is there, the original included). A copy
/// of a phone folder's file goes with the app's documents: those copies
/// follow their folder and would take it away.
fn out_path(info: &DocInfo, title: &str, ext: &str) -> std::path::PathBuf {
    let parent =
        info.path.as_deref().and_then(|p| p.parent()).map_or_else(std::env::temp_dir, |p| p.to_path_buf());
    let dir = parent
        .ancestors()
        .find(|a| a.file_name().is_some_and(|n| n == "device"))
        .and_then(|d| d.parent())
        .map_or(parent.clone(), |files| files.join("Documents"));
    let _ = std::fs::create_dir_all(&dir);
    crate::screens::tool_screens::free_path(&dir, title, ext)
}

/// Writes the document as `ext` next to the file; the toast comes when it is written.
fn write_copy(state: &mut State, be: &mut dyn Backend, info: &DocInfo, id: DocId, title: &str, ext: &str) {
    let path = out_path(info, title, ext);
    let native = info.path.as_deref().and_then(|p| p.extension()).and_then(|e| e.to_str());
    let ticket = if native.is_some_and(|n| n.eq_ignore_ascii_case(ext)) {
        be.save_as(id, &path)
    } else {
        be.export(id, ext, &path)
    };
    state.tickets.push((ticket, Task::Wrote(path)));
}

/// Says how the saves ended; the copies written, to be listed and delivered.
fn settle(state: &mut State, ctx: &mut Context, be: &mut dyn Backend) -> Vec<std::path::PathBuf> {
    let mut wrote = Vec::new();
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
            (Ok(_), Task::Wrote(path)) => {
                wrote.push(path.clone());
                ctx.haptic(Feel::Confirm);
            }
            (Err(e), _) => ctx.toast(Some(Icon::Close), format!("Could not save: {e}")),
        }
        false
    });
    wrote
}

pub fn show(state: &mut State, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data) {
    let Route::Office(id) = nav.current() else { return };
    let Some(doc) = data.doc(id).cloned() else {
        if nav.can_back() {
            nav.back();
        }
        return;
    };
    let stale = state.left.is_some_and(|at| ctx.time - at > 0.7);
    if state.opened != Some(id) || stale {
        state.slides.pics.clear(ctx);
        state.word.clear(ctx);
        state.thumbs.clear(ctx);
        *state = State::default();
        state.opened = Some(id);
        state.restore = data.tabs.place_of(crate::tabs::Target::Doc(id)).filter(|p| p.page > 0 || p.y > 0.0);
    }
    data.backend.poll();
    let deck = doc.kind == DocKind::Slides;
    let mut act: Option<Act> = None;
    let m = Metrics::new(ctx, area);
    let screen = ctx.screen;
    let title = doc.title();

    let fetched = data.backend.info(id);
    if let Fetch::Ready(i) = &fetched {
        state.info = Some(i.clone());
    }
    let info = match (fetched, state.info.clone()) {
        (Fetch::Ready(i), _) | (Fetch::Pending, Some(i)) => i,
        (other, _) => {
            // Not open yet, or it would not open: the header and what happened.
            desk(ctx);
            let said = match other {
                Fetch::Failed(e) => e.to_string(),
                _ => {
                    ctx.request_repaint();
                    "Opening".to_string()
                }
            };
            let l = ctx.text.layout(&said, &TextStyle::new(15.0).wrap(screen.width() - 48.0));
            let ink = editor::ink(ctx).fade(0.6);
            region(ctx, "office status", screen, |ui| {
                ui.painter().text_centered(Rect::from_center_size(screen.center(), l.size), &l, ink, 1.0);
            });
            let bars = chrome::Chrome {
                title: &title,
                about: "",
                deck,
                starred: doc.starred,
                notes: false,
                thumb: None,
                thumb_size: vec2(612.0, 792.0),
                edit: 0.0,
                can_undo: false,
                can_redo: false,
                sidebar: 0.0,
                cover: 0.0,
                ready: false,
                tabs: 0,
            };
            doc_shell::edge_bands(ctx, &m, crate::screens::tabs::chrome(), 0.0);
            chrome::top(ctx, &m, &bars, &mut state.swap, &mut act);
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
    if deck
        && count > 0
        && let Some(p) = state.restore.take()
    {
        state.slides.pager.go_to(ctx, (p.page as usize).min(count - 1));
    }
    for path in settle(state, ctx, data.backend.as_mut()) {
        // Listed at once, a copy in Downloads on a phone, and a toast with Open.
        crate::screens::tool_screens::deliver_file(ctx, data, &path);
    }
    let mut cx = Cx { be: data.backend.as_mut(), id, info: &info };

    // Present takes the whole screen.
    if deck && state.slides.present {
        if slides::present(&mut state.slides, ctx, &mut cx) {
            ctx.haptic(Feel::Tick);
        }
        return;
    }

    let plain = doc.kind == DocKind::Text;
    state.word.plain = plain;
    // A plain file's paper runs to the screen's edges.
    if plain {
        let c = word::paper(ctx.theme.dark).0;
        fill_desk(ctx, c);
    } else {
        desk(ctx);
    }
    let edit_t = ctx.animate_bool(Id::new("office edit mode"), state.word.editing, Tuning::new(0.35, 0.9));
    state.sidebar.step(ctx);
    let push = state.sidebar.push(ctx);
    let body = Rect { min: vec2(screen.min.x + push, screen.min.y), max: screen.max };
    let (top_pad, bottom_pad) = m.content_pads();

    if deck {
        let notes_t =
            ctx.animate_bool(Id::new("office notes shown"), !state.notes_hidden, Tuning::new(0.35, 0.9));
        match slides::show(&mut state.slides, ctx, body, (top_pad, bottom_pad), notes_t, &mut cx) {
            Some(slides::Tapped::Count) => act = Some(Act::Thumbnails),
            Some(slides::Tapped::Notes) => state.notes = true,
            None => {}
        }
        thumbnails(state, ctx, &m, area, &mut cx);
    } else {
        // Back where its tab was left, once there is something to scroll.
        if let Some(p) = state.restore
            && !state.paras.loading
            && !state.paras.paras.is_empty()
        {
            region(ctx, "office word", body, |ui| {
                rust_glass::widgets::scroll::set_scroll_offset(ui, "office word scroll", vec2(0.0, p.y));
            });
            state.restore = None;
        }
        word::show(&mut state.word, ctx, body, top_pad, bottom_pad, &mut state.paras, &mut cx);
    }
    // The tab keeps where it is: the slide, or how far the pages are scrolled.
    if state.restore.is_none() {
        let place = if deck {
            crate::tabs::Place::page(state.slides.page())
        } else {
            crate::tabs::Place { page: state.word.page as u32, x: 0.0, y: state.word.offset().round() }
        };
        data.tabs.set_place(crate::tabs::Target::Doc(id), place);
    }

    // The bars.
    let about = about_of(doc.kind, &info);
    let (thumb, thumb_size) = if deck {
        (state.slides.pics.get(ctx, 0).map(|p| p.0), vec2(state.slides.ratio, 1.0))
    } else {
        (None, vec2(612.0, 792.0))
    };
    let bars = chrome::Chrome {
        title: &title,
        about: &about,
        deck,
        starred: doc.starred,
        notes: !state.notes_hidden,
        thumb,
        thumb_size,
        edit: edit_t,
        can_undo: info.undo.is_some() || state.word.typed(&state.paras),
        can_redo: info.redo.is_some(),
        sidebar: state.sidebar.progress(),
        cover: push,
        ready: true,
        tabs: data.tabs.len(if data.tabs.incognito_now() { crate::tabs::Group::Incognito } else { crate::tabs::Group::Normal }),
    };
    doc_shell::edge_bands(ctx, &m, crate::screens::tabs::chrome(), 0.0);
    chrome::top(ctx, &m, &bars, &mut state.swap, &mut act);
    if edit_t < 0.999 {
        chrome::bottom(ctx, &m, 1.0 - edit_t, &bars, &mut act);
    }

    // The format bar while editing.
    if !deck {
        if word::format_bar(&mut state.word, ctx, area, &m, edit_t, &mut state.paras, &mut cx) {
            act = Some(Act::Done);
        }
        word::indicator(&state.word, ctx, &m);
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
    if state.sidebar.is_open() && ctx.input.take_key(Key::Escape) {
        state.sidebar.set_open(false);
    }

    // Sheets.
    info::sheet(ctx, &mut state.about, &doc, &info);
    if let Some(ext) = save_as_sheet(state, ctx, &doc, &info) {
        write_copy(state, cx.be, &info, id, &title, ext);
    }
    let page = state.slides.page();
    let notes = if deck && state.notes { notes_of(cx.be, id, page) } else { String::new() };
    notes_sheet(state, ctx, &notes);

    let typing = state.word.editing;
    if act.is_none() && state.leave.taken(ctx, cx.be, id, typing && info.undo.is_some()) {
        act = Some(Act::Back);
    }

    // What was asked.
    match act {
        Some(Act::Back) => {
            state.menu.close(ctx);
            let pending = word::hold(&mut state.word, &mut state.paras, &mut cx);
            if state.leave.back(cx.be, id, pending) {
                state.slides.pics.clear(ctx);
                state.word.clear(ctx);
                state.thumbs.clear(ctx);
                nav.back();
            }
        }
        Some(Act::Thumbnails) => state.sidebar.toggle(),
        Some(Act::Edit) => match &info.read_only {
            Some(why) => ctx.toast(Some(Icon::Close), why.clone()),
            None => word::start(&mut state.word, ctx),
        },
        Some(Act::Done) => {
            if let Some(t) = word::finish(&mut state.word, &mut state.paras, &mut cx) {
                state.tickets.push((t, Task::Saved));
            }
        }
        Some(a @ (Act::Undo | Act::Redo)) => {
            word::history(&mut state.word, &mut state.paras, &mut cx, a == Act::Redo)
        }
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
        Some(Act::Info) => state.about = true,
        Some(Act::ExportPdf) => write_copy(state, data.backend.as_mut(), &info, id, &title, "pdf"),
        Some(Act::SaveAs) => state.save_as = true,
        Some(Act::Print) => crate::host::hand_doc(ctx, data, id, crate::host::Hand::Print),
        Some(Act::Share) => crate::host::hand_doc(ctx, data, id, crate::host::Hand::Share),
        Some(Act::Downloads) => crate::host::hand_doc(ctx, data, id, crate::host::Hand::Downloads),
        Some(Act::Rename) => crate::screens::files::perform(ctx, nav, data, id, FileAct::Rename),
        Some(Act::Move) => crate::screens::files::perform(ctx, nav, data, id, FileAct::AddToFolder),
        Some(Act::Tabs) => crate::screens::tabs::request(),
        Some(Act::Star) => {
            if let Some(d) = data.documents.iter_mut().find(|d| d.id == id) {
                d.starred = !d.starred;
                ctx.haptic(Feel::Tap);
            }
        }
        Some(Act::Notes) => state.notes_hidden = !state.notes_hidden,
        Some(Act::QuickPreview) => nav.push(Route::QuickPreview(id)),
        None => {}
    }
    if state.leave.show(ctx, data.backend.as_mut(), id) {
        state.left = Some(ctx.time);
        nav.back();
        ctx.request_repaint();
        ctx.request_relayout();
    }
}

/// The ground the pages and slides lie on, as the PDF viewer's.
fn desk(ctx: &mut Context) {
    let c = canvas::desk(ctx.theme.dark);
    fill_desk(ctx, c);
}

fn fill_desk(ctx: &mut Context, c: Color) {
    let screen = ctx.screen;
    let layer = ctx.layer(Id::new("office desk"), Order::Content);
    ctx.painter(layer, screen).fill(screen.expand(2.0), 0.0, c);
}

/// "PPTX · 5.2 MB · 18 slides".
fn about_of(kind: DocKind, info: &DocInfo) -> String {
    let n = info.pages.len();
    let unit = match (kind, n == 1) {
        (DocKind::Slides, true) => "slide",
        (DocKind::Slides, false) => "slides",
        (_, true) => "page",
        _ => "pages",
    };
    // A deck leaves its size to Info: the line stays whole in the menu.
    if info.file_size == 0 || kind == DocKind::Slides {
        return format!("{} \u{b7} {n} {unit}", kind.badge());
    }
    format!("{} \u{b7} {} \u{b7} {n} {unit}", kind.badge(), sheets::format_size(info.file_size))
}

/// The thumbnail sidebar of a deck: its pictures, for the slides on screen.
fn thumbnails(state: &mut State, ctx: &mut Context, m: &Metrics, area: Rect, cx: &mut Cx) {
    if !state.sidebar.is_open() && state.sidebar.progress() <= 0.001 {
        return;
    }
    let sizes: Vec<Vec2> = cx.info.pages.iter().map(|p| vec2(p.width, p.height)).collect();
    let menu: [&[MenuRow<()>]; 0] = [];
    let view = View {
        sizes: &sizes,
        generation: cx.info.generation,
        current: state.slides.page(),
        can_move: false,
        below: m.top + doc_shell::BUTTON,
        foot: (ctx.screen.max.y - area.max.y).max(0.0),
        menu: &menu,
    };
    let thumbs = &state.thumbs;
    let screen = ctx.screen;
    let outs = state.sidebar.show(ctx, screen, &view, &|c, s| thumbs.picture(c, s as u32).map(|p| (p.0, p.1)));
    for (key, image) in cx.be.take_thumbnails(cx.id) {
        state.thumbs.ingest(ctx, key, image);
    }
    if state.thumbs.waiting > 0 && ctx.time - state.thumbs_asked > 0.6 {
        state.thumbs.forget_posted();
        state.thumbs_asked = ctx.time;
    }
    let px = Sidebar::picture_px(ctx);
    let visible = state.sidebar.visible();
    state.thumbs.want(ctx, cx.be, cx.id, cx.info.generation, sizes.len(), visible, 3, px);
    if state.thumbs.waiting > 0 {
        ctx.request_repaint_after(std::time::Duration::from_millis(60));
    }
    if state.thumbs.fading(ctx) {
        ctx.request_repaint();
    }
    for o in outs {
        if let Out::Go(p) = o {
            state.slides.pager.go_to(ctx, p);
        }
    }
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
    let height = 130.0 + fmts.len() as f32 * 52.0;
    let mut closed = false;
    rust_glass::widgets::dialog::sheet(ctx, Id::new("office save as"), &mut open, 380.0, height, |ui| {
        closed |= sheets::header(ui, "Export", None).close;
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
    if picked.is_some() || closed {
        state.save_as = false;
    }
    picked
}

/// The speaker notes sheet: the notes of the slide in front, scrolling.
fn notes_sheet(state: &mut State, ctx: &mut Context, notes: &str) {
    let mut open = state.notes;
    let page = state.slides.page();
    let h = (ctx.screen.height() * 0.6).min(520.0);
    let mut closed = false;
    rust_glass::widgets::dialog::sheet(ctx, Id::new("office notes"), &mut open, 380.0, h, |ui| {
        closed |= sheets::header(ui, &format!("Slide {} Notes", page + 1), None).close;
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
    if open && (closed || ctx.input.take_key(Key::Escape)) {
        open = false;
    }
    state.notes = open;
}
