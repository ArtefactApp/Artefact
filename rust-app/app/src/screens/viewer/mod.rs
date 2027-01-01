//! The document viewer: the pages on the desk ([`canvas`]), the glass bars
//! that float over them and hide with a tap or a scroll ([`bars`], the
//! quick tools dock in [`quick`]), and the viewer's modes: Reading Mode
//! ([`reading`]) and Present ([`present`]).
//!
//! Everything about the document comes from `data.backend`: its info (pages,
//! generation), its tiles, its text. The annotation tools draw and take
//! input over the pages through [`canvas::Overlay`] and [`canvas::PageMap`].

pub mod annotate;
pub mod bars;
pub mod canvas;
pub mod contents;
pub mod edit;
pub mod aloud;
pub mod icons;
pub mod keys;
pub mod link;
pub mod measure;
pub mod pagemenu;
pub mod present;
pub mod quick;
mod remember;
pub mod search;
pub mod sheets;
pub mod sidebar;
pub mod select;
pub mod source;
pub mod tiles;
pub mod toolbar;

#[cfg(test)]
mod captures;

use std::sync::Arc;

use rust_glass::geometry::smoothstep;
use rust_glass::motion::{fluid, glass};
use rust_glass::prelude::*;

use crate::backend::{BackendError, DocInfo, Fetch};
use crate::kit::doc_shell::{self, Metrics};
use crate::mock::{Data, DocId, DocKind};
use crate::screens::files::Act;
use crate::shell::{Nav, Route, ToolKind};
use bars::{Action, MenuAction};
use canvas::{Canvas, Event, Mode};
use quick::QuickTool;
use source::DocTiles;

/// How the document is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    /// The rendered pages.
    #[default]
    Pages,
    /// The pages to read only: exactly as designed, with no tools to change them.
    Reading,
    /// Slides, full screen.
    Present,
}

/// Steady scrolling this far towards the end hides the bars; back this far
/// shows them (points).
const HIDE_TRAVEL: f32 = 36.0;
const SHOW_TRAVEL: f32 = 18.0;
/// The page indicator stays this long after the pages last moved.
const INDICATOR: f64 = 2.0;
/// The loader shows only if opening takes longer than this.
const LOADER_AFTER: f64 = 0.35;
/// A jump this recent offers "Back to page" in Go to page.
const PREVIOUS_PAGE: f64 = 30.0 * 60.0;
/// How long the document takes to rise over the desk.
const REVEAL: f64 = 0.36;
/// The Undo button of the "Saved" toast.
const UNDO_TOAST: &str = "viewer undo";

/// The viewer of one document at a time.
#[derive(Default)]
pub struct State {
    doc: Option<DocId>,
    canvas: Canvas,
    sizes: Vec<Vec2>,
    opened_at: Option<f64>,
    leave: crate::kit::leave::Leave,
    /// When it was left by the question: the next visit starts afresh.
    left: Option<f64>,
    view: View,
    present: present::State,
    night: bool,
    /// The night mode setting last taken over.
    seen_night: Option<bool>,
    /// When the screen was last touched (Keep the screen on).
    last_touch: f64,
    remember: remember::Mem,
    /// The bars are hidden by a tap or a scroll.
    hidden: bool,
    bars: Spring,
    /// Scroll since the direction last changed (positive: towards the end).
    travel: f32,
    swap: bars::Swap,
    actions: Vec<Action>,
    /// When the scrubber was last dragged.
    scrubbed_at: f64,
    // Dialogs and sheets.
    go_to: bool,
    go_to_text: String,
    go_to_error: bool,
    previous: Option<(usize, f64)>,
    password: String,
    password_open: bool,
    password_wrong: bool,
    unlocking: bool,
    sheets: sheets::Sheets,
    measure: measure::Measure,
    link: link::LinkTool,
    notes_open: bool,
    reading_blocked: bool,
    contents: contents::Contents,
    /// Where to show this tab's document once it is laid out.
    restore: Option<crate::tabs::Place>,
    /// Frames whose scrolling is the jump back to that place, not the reader's.
    restored_frames: u8,
    /// A tool of the page the annotation tools are asked to start.
    pending_tool: Option<QuickTool>,
    /// The annotation tools, over the pages.
    annot: Option<annotate::State>,
    /// Edit PDF, over the pages.
    edit: edit::EditPdf,
    find: search::Search,
    select: select::Select,
    /// The page menu of a long press.
    page_menu: pagemenu::PageMenu,
    /// Where an image picked from the page menu goes: page, page point.
    add_image: Option<(usize, Vec2)>,
    /// The Photos / Camera sheet of that image is up.
    image_sheet: bool,
    /// The "Saved" toast of a change made here is up.
    saving: Option<crate::backend::Ticket>,
    /// Read aloud, while its bar shows.
    aloud: Option<aloud::Aloud>,
    /// The thumbnail sidebar.
    thumbnails: sidebar::Thumbnails,
}

impl State {
    fn open(&mut self, ctx: &mut Context, doc: DocId) {
        // Not while it is still being drawn on its way out.
        let stale = self.left.is_some_and(|at| ctx.time - at > 0.7);
        if self.doc != Some(doc) || stale {
            self.thumbnails.release(ctx);
            *self =
                State { doc: Some(doc), annot: Some(annotate::State::for_doc(doc)), ..Default::default() };
        }
    }

    /// The thumbnail sidebar (captures and tests open it).
    pub fn sidebar_mut(&mut self) -> &mut crate::kit::thumb_sidebar::Sidebar {
        &mut self.thumbnails.bar
    }

    /// The app is going away: what is being drawn goes into the document.
    pub(crate) fn commit_drawing(&mut self, backend: &mut dyn crate::backend::Backend) {
        if let Some(a) = &mut self.annot {
            a.commit_drawing(backend);
        }
    }

    #[cfg(target_os = "android")]
    pub(crate) fn find_open(&self) -> bool {
        self.find.is_shown()
    }

    /// A sheet, dialog or typing has the keys and the taps.
    fn busy(&self) -> bool {
        self.go_to
            || self.password_open
            || self.notes_open
            || self.reading_blocked
            || self.sheets.any_open()
            || self.contents.open
            || self.find.is_shown()
            || self.page_menu.is_open()
            || self.page_tool()
    }

    /// Measure or Add link has the pages.
    fn page_tool(&self) -> bool {
        self.measure.on || self.link.on
    }

    /// The canvas, for captures and tests.
    /// Find is open (the captures ask).
    #[cfg(test)]
    pub fn finding(&self) -> bool {
        self.find.open
    }

    pub fn canvas(&self) -> &Canvas {
        &self.canvas
    }

    pub fn canvas_mut(&mut self) -> &mut Canvas {
        &mut self.canvas
    }

    /// Edit PDF (captures and tests drive it).
    pub fn edit_mut(&mut self) -> &mut edit::EditPdf {
        &mut self.edit
    }

    pub fn view(&self) -> View {
        self.view
    }

    /// Whether the bars are meant to show.
    pub fn bars_shown(&self) -> bool {
        !self.hidden
    }

    /// The tool of the page asked for from the dock or the menu, once. The
    /// annotation tools take it.
    pub fn take_tool(&mut self) -> Option<QuickTool> {
        self.pending_tool.take()
    }

    fn page(&self) -> usize {
        match self.view {
            View::Present => self.present.page(),
            View::Pages | View::Reading => self.canvas.current_page(),
        }
    }

    fn set_bars(&mut self, shown: bool) {
        self.hidden = !shown;
        self.travel = 0.0;
    }

    /// The tool that is on, which the bar tints.
    fn active_tool(&self) -> Option<QuickTool> {
        use annotate::Tool;
        if self.edit.is_on() {
            return Some(QuickTool::Edit);
        }
        self.annot.as_ref()?.tool().map(|t| match t {
            Tool::Markup(_) => QuickTool::Highlight,
            Tool::Draw | Tool::Select => QuickTool::Draw,
            Tool::Comment(_) => QuickTool::Comment,
            Tool::Text => QuickTool::Text,
            Tool::FillSign => QuickTool::FillSign,
        })
    }

    /// A tool of Markup is on: its palette has the foot of the screen.
    fn markup_on(&self) -> bool {
        self.view == View::Pages && self.annot.as_ref().is_some_and(|a| a.markup_on())
    }
}

/// What the document menu says under the name: "PDF · 2.4 MB · 19 pages".
fn about_of(kind: DocKind, bytes: u64, pages: usize) -> String {
    let unit = if pages == 1 { "page" } else { "pages" };
    if bytes == 0 {
        return format!("{} \u{b7} {pages} {unit}", kind.badge());
    }
    format!("{} \u{b7} {} \u{b7} {pages} {unit}", kind.badge(), sheets::format_size(bytes))
}

/// The name a document is shown with.
fn title_of(data: &Data, doc: DocId, info: Option<&DocInfo>) -> String {
    let name = data.doc(doc).map(|d| d.name.as_str()).or(info.map(|i| i.name.as_str()));
    let name = name.unwrap_or("Document");
    // As Preview: the file's own name, underscores and all, without its extension.
    name.rsplit_once('.').map_or(name, |(s, _)| s).to_string()
}

/// The bookmarks of `doc`: page and name, by page.
fn bookmarks_of(data: &Data, doc: DocId) -> Vec<(usize, String)> {
    let k = remember::key(data, doc);
    let mut v: Vec<_> =
        data.viewer_prefs.bookmarks.iter().filter(|e| e.0 == k).map(|e| (e.1 as usize, e.2.clone())).collect();
    v.sort_by_key(|e| e.0);
    v
}

/// A tap on a link of the page: jumps to its page or opens its address.
fn follow_link(state: &mut State, ctx: &mut Context, data: &mut Data, doc: DocId, page: usize, pt: Vec2) -> bool {
    let Fetch::Ready(links) = data.backend.links(doc, page as u32) else { return false };
    let Some(link) = links.iter().find(|l| pt.x >= l.rect.x0 && pt.x <= l.rect.x1 && pt.y >= l.rect.y0 && pt.y <= l.rect.y1)
    else {
        return false;
    };
    if let Some(p) = link.page {
        ctx.haptic(Feel::Tap);
        state.canvas.go_to_point(p as usize, vec2(0.0, link.top.unwrap_or(0.0)), 24.0);
        return true;
    }
    if let Some(u) = &link.uri {
        let lower = u.to_ascii_lowercase();
        if (lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("mailto:"))
            && !crate::host::is_command(u)
        {
            ctx.haptic(Feel::Tap);
            ctx.host_commands.push(rust_glass::context::HostCommand::OpenUrl(u.clone()));
            return true;
        }
    }
    false
}

/// Draws the viewer of `doc`.
pub fn show(state: &mut State, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data, doc: DocId) {
    // Word documents, slides and text files have their own screen.
    if data.doc(doc).is_some_and(|d| matches!(d.kind, DocKind::Word | DocKind::Slides | DocKind::Text)) {
        nav.replace(Route::Office(doc));
        ctx.request_repaint();
        return;
    }
    state.open(ctx, doc);
    // A document wears the night mode chosen last, here or in Settings.
    if state.seen_night != Some(data.prefs.night_mode) {
        state.seen_night = Some(data.prefs.night_mode);
        state.night = data.prefs.night_mode;
    }
    keep_awake(state, ctx, data);
    if let Some(t) = data.start_tool.take() {
        state.pending_tool = Some(t);
    }
    let target = crate::tabs::Target::Doc(doc);
    if state.opened_at.is_none() {
        state.restore = data.tabs.place_of(target).filter(|p| p.page > 0 || p.y > 0.0);
    }
    data.backend.poll();
    let now = ctx.time;
    // Grown out of its card by the tab overview: no rise of its own.
    let start = if crate::screens::tabs::quiet() { now - 10.0 } else { now };
    let opened = *state.opened_at.get_or_insert(start);
    let screen = ctx.screen;

    let info = match data.backend.info(doc) {
        Fetch::Ready(info) => {
            state.unlocking = false;
            state.password_open = false;
            Ok(info)
        }
        Fetch::Pending => Err(None),
        Fetch::Failed(e) => Err(Some(e)),
    };
    let info = match info {
        Ok(info) => info,
        Err(e) => {
            not_open(state, ctx, area, nav, data, doc, e, now - opened);
            return;
        }
    };

    state.sizes.clear();
    state.sizes.extend(info.pages.iter().map(|p| vec2(p.width, p.height)));
    state.canvas.set_pages(&state.sizes, info.generation);
    state.canvas.set_night(ctx, state.night);
    let kind = info.kind;
    let count = state.sizes.len();
    // An Incognito tab remembers nothing of the document.
    if !data.tabs.is_incognito(target) {
        remember::sync(state, data, doc);
    }
    aloud::take_start(state);
    if data.viewer_prefs.brightness > 0.0 {
        crate::host::set_brightness(data.viewer_prefs.brightness);
    }
    if let Some(a) = &mut state.annot {
        a.set_data_dir(data.data_dir.clone());
    }
    let title = title_of(data, doc, Some(&info));
    let below = screen.max.y - area.max.y;
    let m = Metrics::new(ctx, area);
    // The document rises over the desk as it opens.
    let reveal = if ctx.theme.reduce_motion {
        1.0
    } else {
        let age = crate::shell::closing_age().unwrap_or(now - opened);
        smoothstep(0.0, 1.0, (age / REVEAL) as f32)
    };
    if reveal < 1.0 {
        ctx.request_repaint();
    }
    // Markup: the bottom bar grows into the palette and the top bar takes
    // the mode's buttons, on the bars' morph spring.
    let markup_on = state.markup_on();
    let markup_t = ctx.animate(Id::new("viewer markup"), markup_on as u32 as f32, ctx.tuning(Tuning::new(0.34, 1.0)));
    let markup = markup_on || markup_t > 0.002;
    // Edit Text the same way on the top bar; its own bar takes the foot.
    let edit_on = state.view == View::Pages && state.edit.is_on();
    let edit_t = ctx.animate(Id::new("viewer edit mode"), edit_on as u32 as f32, ctx.tuning(Tuning::new(0.34, 1.0)));
    let edit_mode = edit_on || edit_t > 0.002;
    // Fill & Sign keeps the bars, its tool tinted, as Preview's form filling.
    let fill_on = state.annot.as_ref().is_some_and(|a| a.tool() == Some(annotate::Tool::FillSign));
    // The thumbnail sidebar pushes the pages aside; a tool, Find, Reading
    // Mode and Present have the whole screen.
    let tooled = state.annot.as_ref().is_some_and(|a| a.owns_bars()) || state.edit.is_on() || state.page_tool();
    let sidebar_ok = matches!(state.view, View::Pages | View::Reading) && !tooled && !markup_on && !state.find.is_shown();
    if !sidebar_ok && state.thumbnails.bar.is_open() {
        state.thumbnails.bar.set_open(false);
    }
    state.thumbnails.bar.step(ctx);
    let push = state.thumbnails.bar.push(ctx);
    let side = state.thumbnails.bar.progress();
    state.canvas.set_resizing(!state.thumbnails.bar.settled());
    let pages_area = Rect { min: vec2(screen.min.x + push, screen.min.y), max: screen.max }
        .translate(vec2(0.0, (1.0 - reveal) * 48.0));

    // ----- the pages
    let mut events = Vec::new();
    match state.view {
        View::Pages | View::Present | View::Reading => {
            if state.view != View::Present {
                let read_only = state.view == View::Reading;
                let mut pads = m.content_pads();
                // The palette is taller than the bar: the last page can rise
                // above it.
                pads.1 += (crate::kit::markup_palette::HEIGHT - doc_shell::GROUP_H) * markup_t.clamp(0.0, 1.0);
                if let Some(a) = &mut state.annot {
                    a.sync(data.backend.as_mut());
                }
                let visible = state.canvas.map().visible();
                state.select.prefetch(data.backend.as_mut(), doc, visible.clone(), info.generation);
                state.select.set_mouse_select(!state.edit.is_on());
                state.select.set_reading(state.aloud.is_some());
                state.edit.prefetch(data.backend.as_mut(), doc, visible, info.generation);
                let from = state.canvas.current_page();
                state.find.update(ctx, data.backend.as_mut(), doc, from);
                if let Some(search::Ask::Reveal(page, r)) = state.find.take_reveal() {
                    let map = state.canvas.map();
                    let on = map.rect_to_screen(page, r);
                    let view = Rect {
                        min: vec2(screen.min.x, m.top_row().max.y),
                        max: vec2(screen.max.x, area.max.y - 40.0),
                    };
                    if !view.contains(on.center()) {
                        state.canvas.go_to_point(page, r.min, screen.height() * 0.33);
                    }
                }
                let mut tiles = DocTiles { backend: data.backend.as_mut(), doc };
                let mut hits = state.find.overlay();
                let mut spoken = state.aloud.as_ref().and_then(|a| a.highlight());
                let mut none = aloud::Highlight::none();
                let spoken: &mut dyn canvas::Overlay = match &mut spoken {
                    Some(h) => h,
                    None => &mut none,
                };
                match &mut state.annot {
                    Some(a) if !read_only => state.canvas.show(
                        ctx,
                        pages_area,
                        pads,
                        &mut tiles,
                        &mut [
                            &mut state.select as &mut dyn canvas::Overlay,
                            &mut hits,
                            spoken,
                            &mut state.edit,
                            a,
                            &mut state.measure,
                            &mut state.link,
                        ],
                    ),
                    _ => state.canvas.show(
                        ctx,
                        pages_area,
                        pads,
                        &mut tiles,
                        &mut [&mut state.select, &mut hits, spoken, &mut state.edit, &mut state.measure, &mut state.link],
                    ),
                }
                events = state.canvas.take_events();
                for ask in state.select.take_asks() {
                    if read_only && !matches!(ask, select::Ask::Copy(_) | select::Ask::Read(..)) {
                        ctx.haptic(Feel::Reject);
                        ctx.toast(Some(Icon::Eye), "Reading is view only");
                        state.select.clear();
                        continue;
                    }
                    match ask {
                        select::Ask::Copy(t) => {
                            if info.can_copy {
                                ctx.copy_text(t);
                                ctx.toast(Some(Icon::Copy), "Copied");
                            } else {
                                ctx.haptic(Feel::Reject);
                                ctx.toast(Some(Icon::Warning), "Copying isn't allowed in this document.");
                            }
                            state.select.clear();
                        }
                        select::Ask::Read(page, glyph) => {
                            match &mut state.aloud {
                                Some(a) => a.restart_at(page, glyph),
                                None => state.aloud = Some(aloud::Aloud::new(page, Some(glyph))),
                            }
                            state.select.clear();
                        }
                        select::Ask::Mark(kind, page, rects, color) => {
                            if let Some(a) = &mut state.annot {
                                a.mark_text(kind, page, rects, color);
                            }
                            state.select.clear();
                        }
                        select::Ask::EditText(page, at) => {
                            if let Some(why) = info.read_only.as_deref().filter(|w| !w.is_empty()) {
                                ctx.haptic(Feel::Reject);
                                ctx.toast(Some(Icon::Warning), why.to_string());
                            } else {
                                state.edit.edit_at(page, at);
                            }
                            state.select.clear();
                        }
                        select::Ask::Bold(page, rects, words) => {
                            let pt: Vec<crate::backend::PtRect> =
                                rects.iter().map(|r| crate::backend::PtRect::new(r.min.x, r.min.y, r.max.x, r.max.y)).collect();
                            match edit::bold_selection(data.backend.as_mut(), doc, page as u32, &words, &pt) {
                                Ok(_) => ctx.haptic(Feel::Tap),
                                Err(msg) => {
                                    ctx.haptic(Feel::Reject);
                                    ctx.toast(Some(Icon::Warning), msg);
                                }
                            }
                            state.select.clear();
                        }
                        select::Ask::Comment(page, rects) => {
                            if let Some(a) = &mut state.annot {
                                a.comment_on_text(page, rects);
                            }
                            state.select.clear();
                        }
                    }
                }
            }
        }
    }
    // Two fingers spread on the pages put the sidebar away.
    if state.thumbnails.bar.is_open() && state.canvas.pinch_growth().is_some_and(|g| g > 1.12) {
        state.thumbnails.bar.set_open(false);
    }
    let edit_pages = kind == DocKind::Pdf && info.read_only.is_none();
    let current = state.canvas.current_page();
    let column = sidebar::Allowed {
        edit: edit_pages,
        pages: count,
        viewing: state.view == View::Reading,
    };
    let asks = state.thumbnails.show(
        ctx,
        nav,
        data,
        doc,
        screen,
        (m.top_row().max.y, below),
        &state.sizes,
        info.generation,
        current,
        column,
        &title,
    );
    for a in asks {
        match a {
            sidebar::Ask::Go(p) => {
                state.canvas.go_to_page(p);
            }
        }
    }

    if state.view == View::Present {
        let mut tiles = DocTiles { backend: data.backend.as_mut(), doc };
        if present::show(&mut state.present, ctx, &state.sizes, info.generation, &mut tiles) {
            state.view = View::Pages;
            state.set_bars(true);
        }
        return;
    }

    if reveal < 1.0 && state.view == View::Pages {
        desk_veil(ctx, 1.0 - reveal);
    }

    // ----- what the pages did to the bars
    let locked = state.go_to || state.sheets.any_open() || state.contents.open || state.find.is_shown();
    for e in events {
        match e {
            // In Markup the bars stay: the page is for the tools.
            Event::Tap(_) | Event::DoubleTap(_) | Event::Scrolled(_) if markup || edit_mode || fill_on => {
                state.travel = 0.0
            }
            Event::Tap(at) if !locked => {
                let tooled = state.annot.as_ref().is_some_and(|a| a.owns_bars()) || state.edit.is_on() || state.page_tool();
                if state.view != View::Present && !tooled && !state.select.is_active() {
                    if let Some((pg, pt)) = state.canvas.map().hit(at) {
                        if follow_link(state, ctx, data, doc, pg, pt) {
                            continue;
                        }
                    }
                }
                let c = &mut state.canvas;
                let strip = (pages_area.width() * 0.18).min(150.0);
                let edge = state.view != View::Present && c.mode() == Mode::Single && c.zoom() <= 1.01;
                if edge && at.x < pages_area.min.x + strip {
                    c.turn_page(-1);
                    state.set_bars(false);
                } else if edge && at.x > screen.max.x - strip {
                    c.turn_page(1);
                    state.set_bars(false);
                } else {
                    state.set_bars(state.hidden);
                }
            }
            Event::DoubleTap(_) if !locked => state.set_bars(false),
            // With the sidebar in, the bars stay: its button is on them.
            Event::Scrolled(_) if state.thumbnails.bar.is_open() => state.travel = 0.0,
            // Back at the tab's place: that jump hides nothing.
            Event::Scrolled(_) if state.restored_frames > 0 => state.travel = 0.0,
            Event::Scrolled(d) if !locked => {
                let dy =
                    if state.canvas.mode() == Mode::Single && state.view != View::Present { d.x } else { d.y };
                if dy == 0.0 {
                    continue;
                }
                if (dy > 0.0) != (state.travel > 0.0) {
                    state.travel = 0.0;
                }
                state.travel += dy;
                if state.travel > HIDE_TRAVEL {
                    state.hidden = true;
                    state.travel = 0.0;
                } else if state.travel < -SHOW_TRAVEL {
                    state.hidden = false;
                    state.travel = 0.0;
                }
                // Scrolled back to the very top, the bars always show.
                if state.view != View::Present && state.canvas.at_start() {
                    state.hidden = false;
                }
            }
            // A long press on the page, not on a word: the page menu.
            Event::LongPress(at) if state.view == View::Pages => {
                if let Some((page, pt)) = state.canvas.map().hit(at) {
                    let has_text = !matches!(data.backend.page_text(doc, page as u32), Fetch::Ready(t) if t.glyphs.is_empty());
                    let edit = info.read_only.is_none() && kind == DocKind::Pdf;
                    let allowed = pagemenu::Allowed {
                        has_text,
                        annotate: info.can_annotate,
                        fill: info.can_fill_forms || info.can_annotate,
                        edit,
                    };
                    state.page_menu.show_at(page, pt, at, allowed);
                    ctx.haptic(Feel::Bloom);
                }
            }
            _ => {}
        }
    }
    if state.find.is_shown() || markup {
        state.hidden = false;
    }
    state.restored_frames = state.restored_frames.saturating_sub(1);

    // ----- the bars
    let mo = ctx.motion();
    let tuning = if state.hidden { ctx.tuning(fluid::follow()) } else { ctx.tuning(glass::unfold(&mo)) };
    if state.bars.step_within(if state.hidden { 0.0 } else { 1.0 }, tuning, ctx.dt, glass::REST) {
        ctx.request_repaint();
    }
    let mut shown = if ctx.theme.reduce_motion { (!state.hidden) as u8 as f32 } else { state.bars.value };
    // The tab overview takes the bars' place while the page shrinks into its card.
    shown *= crate::screens::tabs::chrome();
    // A tool has the bars: its own top bar and sub-toolbar take their place.
    let tool_bars =
        state.view == View::Pages && (state.annot.as_ref().is_some_and(|a| a.owns_bars()) || state.page_tool());
    if tool_bars {
        state.hidden = false;
        shown = 0.0;
    }
    let restored = state.restore.take();
    let top_pad = m.content_pads().0;
    if let Some(p) = restored {
        let page = (p.page as usize).min(count.saturating_sub(1));
        if p.y > 0.0 && state.view == View::Pages {
            state.canvas.go_to_point(page, vec2(0.0, p.y), top_pad);
        } else {
            state.canvas.go_to_page(page);
        }
        state.restored_frames = 4;
        state.set_bars(true);
    }
    let page = state.page().min(count.saturating_sub(1));
    if restored.is_none() {
        // The tab keeps where it is: the page, and the point of it at the top.
        let mut place = crate::tabs::Place::page(page);
        if state.view == View::Pages
            && let Some((pg, pt)) = state.canvas.map().hit(vec2(screen.center().x, screen.min.y + top_pad + 1.0))
            && pg == page
        {
            place.y = pt.y.max(0.0).round();
        }
        data.tabs.set_place(target, place);
    }
    let subtitle = format!("Page {} of {}", page + 1, count.max(1));
    let starred = data.doc(doc).is_some_and(|d| d.starred);
    let undo = info.undo.clone();
    let redo = info.redo.clone();
    let (can_undo, can_redo) = if edit_mode {
        (info.undo.is_some(), info.redo.is_some())
    } else {
        state.annot.as_ref().map_or((false, false), |a| (a.can_undo(), a.can_redo()))
    };
    let pdf = kind == DocKind::Pdf;
    // The document's tools on the bar; More ▸ Tools lists the rest.
    let (tools, more_tools): (Vec<QuickTool>, Vec<QuickTool>) = if pdf {
        let slots = quick::slots(screen.width());
        let mut bar = quick::PDF_BAR.to_vec();
        bar.truncate(slots);
        let off = quick::tools_off(&bar);
        (bar, off)
    } else {
        let all = quick::bar_for(kind);
        let n = all.len().min(quick::slots(screen.width()));
        (all[..n].to_vec(), all[n..].to_vec())
    };
    // Tools the bottom groups have no room for at their own size join More ▸ Tools.
    let (tools, more_tools) = {
        let fit = bars::tools_that_fit(&m, &tools, state.view != View::Present);
        let mut more = tools[fit..].to_vec();
        more.extend(more_tools);
        (tools[..fit].to_vec(), more)
    };
    let viewing = state.view == View::Reading;
    let (tools, more_tools) = if viewing { (Vec::new(), Vec::new()) } else { (tools, more_tools) };
    let about = about_of(kind, info.file_size, count);
    let bars = bars::Bars {
        viewing,
        title: &title,
        pdf,
        slides: kind == DocKind::Slides,
        about: &about,
        thumb: state.canvas.image_of(0).or_else(|| state.canvas.image_of(page)),
        thumb_size: state.sizes.first().copied().unwrap_or(vec2(612.0, 792.0)),
        undo: undo.as_deref(),
        redo: redo.as_deref(),
        tabs: data.tabs.len(if data.tabs.incognito_now() { crate::tabs::Group::Incognito } else { crate::tabs::Group::Normal }),
        open: data.prefs.open_button,
        starred,
        bookmarked: bookmarks_of(data, doc).iter().any(|b| b.0 == page),
        night: state.night,
        attachments: pdf && info.attachments > 0,
        highlights: pdf && info.can_copy,
        tools: &tools,
        more_tools: &more_tools,
        active: state.active_tool(),
        find: state.view != View::Present,
        signed: info.signed,
        content: 1.0,
        sidebar: side,
        cover: screen.min.x + push,
        markup: if markup { markup_t } else { 0.0 },
        edit: if edit_mode { edit_t } else { 0.0 },
        can_undo,
        can_redo,
    };
    let find_t = state.find.rise();
    let mut actions = std::mem::take(&mut state.actions);
    actions.clear();

    // The soft band the pages pass under at the top, with the bars. Preview
    // has none under its bottom groups.
    doc_shell::edge_bands(ctx, &m, shown, 0.0);

    // The page indicator and the scrubber: shown for a while after the pages
    // move, and while the scrubber is dragged.
    if state.view != View::Present && count >= 2 && !tool_bars && !markup {
        let moved = state.canvas.moved_at().max(opened).max(state.scrubbed_at);
        let on = now - moved < INDICATOR;
        if on {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(INDICATOR - (now - moved) + 0.01));
        }
        let fade = if on { Tuning::new(0.15, 1.0) } else { Tuning::new(0.3, 1.0) };
        let alpha = ctx.animate_bool(Id::new("viewer indicator"), on, fade) * crate::screens::tabs::chrome();
        if doc_shell::page_indicator(ctx, &m, alpha * (1.0 - find_t) * (1.0 - side), page, count) {
            actions.push(Action::Thumbnails);
        }
        if count >= 3 {
            if state.canvas.mode() == Mode::Single {
                let foot = area.max.y + (m.bottom_row().min.y - area.max.y) * shown;
                let y = foot - 12.0 - 18.0;
                let track = Rect {
                    min: vec2(pages_area.min.x + 24.0, y - 18.0),
                    max: vec2(screen.max.x - 24.0, y + 18.0),
                };
                bars::page_scrubber(ctx, track, alpha, page, count, &mut actions);
            } else {
                let track = Rect {
                    min: vec2(screen.max.x - 80.0, m.top_row().max.y + 8.0),
                    max: vec2(screen.max.x, m.bottom_row().min.y - 8.0),
                };
                bars::scrubber(ctx, track, alpha, page, count, state.canvas.progress(), &mut actions);
            }
        }
    }

    if data.prefs.shortcuts && state.view != View::Present && !tool_bars && !markup {
        if state.find.open {
            state.find.keyboard(ctx);
        } else if !state.busy() && ctx.ime_area.is_none() {
            keys::navigate(state, ctx, &mut actions);
        }
    }
    bars::top(ctx, &m, shown, &bars, &mut state.swap, &mut actions);
    if state.view != View::Present && !tool_bars {
        if state.find.bar(ctx, &m) {
            state.find.close(data.backend.as_mut(), doc);
        }
    }
    // Read aloud's player floats over the bottom groups, which stay in use.
    let foot = area.max.y + (m.bottom_row().min.y - 6.0 - area.max.y) * shown;
    let over = Rect { min: area.min, max: vec2(area.max.x, foot) };
    read_aloud(state, ctx, over, data, doc, &title, count);
    let mut dock = [None, None];
    if state.view != View::Present {
        // A mode's bar, and Find's, come once these have left.
        let taken = (edit_t.max(state.find.rise()) * 2.0).clamp(0.0, 1.0);
        let bottom = shown * (1.0 - taken);
        dock = bars::bottom(ctx, &m, bottom, &bars, &mut actions);
    }

    let drawn = state.annot.as_ref().is_some_and(|a| a.can_undo());
    if state.leave.taken(ctx, data.backend.as_mut(), doc, drawn) {
        actions.push(Action::Back);
    }
    for a in actions.drain(..) {
        act(state, ctx, nav, data, doc, kind, a);
    }
    state.actions = actions;

    if state.view == View::Pages {
        state.measure.chrome(ctx, area);
        state.link.chrome(ctx, area, count);
        if let Some(t) = state.measure.flush(ctx, data.backend.as_mut(), doc) {
            state.saving = Some(t);
        }
        if let Some(t) = state.link.flush(data.backend.as_mut(), doc) {
            state.saving = Some(t);
        }
    }

    page_menu(state, ctx, nav, data, doc, &info);
    add_image(state, ctx, data, doc, &info);
    saved(state, ctx, data, doc);
    if data.prefs.shortcuts && state.view != View::Present && !tool_bars && !markup && !state.busy() {
        keys::handle(state, ctx, data, doc);
    }

    // The annotation tools' bars, pickers and dialogs, then what they did.
    if state.view == View::Pages
        && let Some(a) = &mut state.annot
    {
        if let Some(t) = state.pending_tool.take() {
            use annotate::{Add, PaletteTool};
            let markup_tool = match t {
                QuickTool::Markup => Some(None),
                QuickTool::Draw => Some(Some(PaletteTool::Pen)),
                QuickTool::Highlight => Some(Some(PaletteTool::TextMarker)),
                _ => None,
            };
            if markup_tool.is_some() || matches!(t, QuickTool::Comment | QuickTool::Text) {
                state.edit.leave();
            }
            match annot_tool(t) {
                _ if markup_tool.is_some() => a.start_markup(markup_tool.flatten()),
                _ if t == QuickTool::Comment => a.markup_add(Add::Note),
                _ if t == QuickTool::Text => a.markup_add(Add::Text),
                Some(tool) => {
                    state.edit.leave();
                    a.start(tool)
                }
                None if t == QuickTool::Edit => match &info.read_only {
                    Some(why) => {
                        ctx.haptic(Feel::Reject);
                        ctx.toast(Some(Icon::Warning), why.clone());
                    }
                    None => {
                        a.leave_tool();
                        state.select.clear();
                        state.edit.start();
                    }
                },
                None => {}
            }
        }
        let chrome = annotate::Chrome {
            area,
            title: &title,
            subtitle: &subtitle,
            mode: if markup { markup_t } else { 0.0 },
            dock,
        };
        a.chrome(ctx, &chrome, &state.canvas.map());
        a.flush(data.backend.as_mut());
        if let Some(g) = a.take_goto() {
            state.canvas.go_to_point(g.page, g.at, g.from_top);
        }
        let asks = a.take_asks();
        for ask in asks {
            match ask {
                annotate::Ask::Image(page, at) if info.read_only.is_none() => {
                    state.add_image = Some((page, at));
                    state.image_sheet = true;
                }
                annotate::Ask::Image(..) => {}
                annotate::Ask::Link => tool(state, ctx, nav, doc, QuickTool::AddLink),
            }
        }
    }
    if state.view == View::Pages {
        state.edit.chrome(ctx, area, undo.is_some(), redo.is_some(), Some(&m));
        state.edit.flush(ctx, data.backend.as_mut(), doc);
        if let Some((page, at, from_top)) = state.edit.take_goto() {
            state.canvas.go_to_point(page, at, from_top);
        }
        for o in state.edit.take_outs() {
            match o {
                edit::Out::Organize => nav.push(Route::Pages(doc)),
                edit::Out::Share => act(state, ctx, nav, data, doc, kind, bars::Action::Share),
            }
        }
    }

    dialogs(state, ctx, nav, data, doc, &info, &title);
    if state.leave.show(ctx, data.backend.as_mut(), doc) {
        state.left = Some(ctx.time);
        nav.back();
        ctx.request_repaint();
        ctx.request_relayout();
    }
}

/// What a bar asked for.
fn act(
    state: &mut State,
    ctx: &mut Context,
    nav: &mut Nav,
    data: &mut Data,
    doc: DocId,
    kind: DocKind,
    a: Action,
) {
    let page = state.page();
    let markup = state.markup_on();
    match a {
        // In Markup, Back still leaves the document, with what was drawn.
        Action::Back if markup => {
            if let Some(an) = &mut state.annot {
                an.leave_tool();
            }
            go_back(state, nav, data, doc);
        }
        Action::Done if state.edit.is_on() => state.edit.leave(),
        Action::Done => {
            if let Some(an) = &mut state.annot {
                an.leave_tool();
            }
        }
        Action::Undo if state.edit.is_on() => state.edit.ask_undo(),
        Action::Redo if state.edit.is_on() => state.edit.ask_redo(),
        Action::Undo if markup => {
            if let Some(an) = &mut state.annot {
                an.undo();
            }
        }
        Action::Redo if markup => {
            if let Some(an) = &mut state.annot {
                an.redo();
            }
        }
        Action::Back => {
            if state.find.is_shown() {
                state.find.close(data.backend.as_mut(), doc);
            } else if state.page_tool() {
                state.measure.leave();
                state.link.leave();
            } else if state.edit.back() || state.annot.as_mut().is_some_and(|a| a.back()) {
                // The tools took it.
            } else {
                go_back(state, nav, data, doc);
            }
        }
        Action::Info => state.sheets.info = true,
        Action::Tabs => crate::screens::tabs::request(),
        Action::Thumbnails => {
            state.find.close(data.backend.as_mut(), doc);
            if state.view != View::Present && !state.page_tool() && !state.edit.is_on() {
                state.thumbnails.bar.toggle();
            }
        }
        Action::More => {}
        Action::Find => {
            state.select.clear();
            state.find.start();
        }
        Action::Open => crate::host::pick_documents(ctx),
        Action::Share => crate::host::hand_doc(ctx, data, doc, crate::host::Hand::Share),
        Action::Undo => {
            data.backend.undo(doc);
        }
        Action::Redo => {
            data.backend.redo(doc);
        }
        Action::GoTo => {
            state.go_to = true;
            state.go_to_text.clear();
            state.go_to_error = false;
        }
        Action::Scrub(f) => {
            state.canvas.set_progress(f);
            state.scrubbed_at = ctx.time;
        }
        Action::ScrubPage(p) => {
            state.canvas.go_to_page(p);
            state.scrubbed_at = ctx.time;
        }
        Action::Tool(QuickTool::Print) => crate::host::hand_doc(ctx, data, doc, crate::host::Hand::Print),
        Action::Tool(QuickTool::SaveAs) => crate::host::hand_doc(ctx, data, doc, crate::host::Hand::SaveAs),
        Action::Tool(t) => tool(state, ctx, nav, doc, t),
        Action::Menu(m) => match m {
            MenuAction::Star => {
                let on = data.doc(doc).is_some_and(|d| !d.starred);
                if let Some(d) = data.documents.iter_mut().find(|d| d.id == doc) {
                    d.starred = on;
                }
                data.backend.set_starred(doc, on);
                ctx.toast(Some(Icon::Star), if on { "Added a star" } else { "Removed the star" });
            }
            MenuAction::Bookmark => {
                let k = remember::key(data, doc);
                let b = &mut data.viewer_prefs.bookmarks;
                if let Some(pos) = b.iter().position(|e| e.0 == k && e.1 as usize == page) {
                    b.remove(pos);
                    ctx.toast(None, format!("Page {} bookmark removed", page + 1));
                } else {
                    b.push((k, page as u32, String::new()));
                    ctx.toast(None, format!("Page {} bookmark added", page + 1));
                }
            }
            MenuAction::ReadAloud => {
                state.aloud = Some(remember::aloud_new(state))
            }
            MenuAction::Rename => crate::screens::files::perform(ctx, nav, data, doc, Act::Rename),
            MenuAction::Move => crate::screens::files::perform(ctx, nav, data, doc, Act::AddToFolder),
            MenuAction::Present => enter_present(state, ctx),
            MenuAction::SlideNotes => state.notes_open = true,
            MenuAction::Print => crate::host::hand_doc(ctx, data, doc, crate::host::Hand::Print),
            MenuAction::ViewSettings => state.sheets.settings = true,
            MenuAction::Attachments => state.sheets.show_attachments(),
            MenuAction::ExportHighlights => state.sheets.highlights = true,
            MenuAction::Night => {
                state.night = !state.night;
                data.prefs.night_mode = state.night;
                state.seen_night = Some(state.night);
            }
            MenuAction::Pages => nav.push(Route::Pages(doc)),
            MenuAction::Bookmarks => state.contents.show(),
            MenuAction::Tabs => crate::screens::tabs::request(),
            MenuAction::Comments => match &mut state.annot {
                Some(a) => a.open_comments(),
                None => ctx.toast(Some(Icon::Info), "This document has no comments to show."),
            },
            MenuAction::Signatures => match &mut state.annot {
                Some(a) => a.open_signatures(),
                None => ctx.toast(Some(Icon::Info), "This document has no signatures to show."),
            },
            MenuAction::ExportAs => tool_screen(nav, data, doc, ToolKind::Export),
            MenuAction::Compress => tool_screen(nav, data, doc, ToolKind::Compress),
            MenuAction::Combine => tool_screen(nav, data, doc, ToolKind::Merge),
            MenuAction::Split => tool_screen(nav, data, doc, ToolKind::Split),
            MenuAction::SetPassword => tool_screen(nav, data, doc, ToolKind::Protect),
            // "Duplicate": a copy beside it in the library (with the changes), Open offered.
            MenuAction::SaveCopy => crate::screens::files::perform(ctx, nav, data, doc, Act::Duplicate),
            MenuAction::Undo => {
                data.backend.undo(doc);
            }
            MenuAction::Redo => {
                data.backend.redo(doc);
            }
        },
    }
    let _ = kind;
}

/// A tool screen that works on this document.
fn tool_screen(nav: &mut Nav, data: &mut Data, doc: DocId, kind: ToolKind) {
    data.tool_doc = Some(doc);
    nav.push(Route::ToolScreen(kind));
}

/// A tool of the bar or of More ▸ Tools.
fn tool(state: &mut State, ctx: &mut Context, nav: &mut Nav, doc: DocId, t: QuickTool) {
    if t.on_page() || t == QuickTool::Markup {
        if state.view == View::Reading {
            state.reading_blocked = true;
            return;
        }
        // The annotation tools take it from here (`State::take_tool`).
        state.pending_tool = Some(t);
        return;
    }
    match t {
        QuickTool::Measure | QuickTool::AddLink => {
            if state.view == View::Reading {
                state.reading_blocked = true;
                return;
            }
            state.select.clear();
            state.edit.leave();
            if let Some(a) = &mut state.annot {
                a.leave_tool();
            }
            if t == QuickTool::Measure {
                state.link.leave();
                state.measure.start();
                ctx.toast(None, "Tap points on the page to measure. Set the scale first for real-world units.");
            } else {
                state.measure.leave();
                state.link.start();
            }
        }
        QuickTool::Present => enter_present(state, ctx),
        QuickTool::ReadAloud => {
            state.aloud = Some(remember::aloud_new(state))
        }
        QuickTool::Export | QuickTool::ExportPdf => nav.push(Route::ToolScreen(ToolKind::Export)),
        QuickTool::Combine => nav.push(Route::ToolScreen(ToolKind::Merge)),
        QuickTool::Compress => nav.push(Route::ToolScreen(ToolKind::Compress)),
        QuickTool::Protect => nav.push(Route::ToolScreen(ToolKind::Protect)),
        QuickTool::Organize => nav.push(Route::Pages(doc)),
        QuickTool::Crop => nav.push(Route::ToolScreen(ToolKind::Crop)),
        QuickTool::Ocr => nav.push(Route::ToolScreen(ToolKind::Ocr)),
        QuickTool::Create => nav.push(Route::ToolScreen(ToolKind::Create)),
        QuickTool::Scan => nav.push(Route::ToolScreen(ToolKind::Scan)),
        // Both need the document's file: `Action::Tool` hands them on before this.
        QuickTool::SaveAs | QuickTool::Print => {}
        _ => {}
    }
}

/// Read aloud: the player bar over the pages ([`aloud`]).
fn read_aloud(
    state: &mut State,
    ctx: &mut Context,
    area: Rect,
    data: &mut Data,
    doc: DocId,
    title: &str,
    count: usize,
) {
    let Some(a) = &mut state.aloud else { return };
    if a.show(ctx, area, data, doc, title, count, &mut state.canvas) {
        state.aloud = None;
    }
}

/// What the long press menu of a page chose.
fn page_menu(state: &mut State, ctx: &mut Context, nav: &mut Nav, data: &mut Data, doc: DocId, info: &DocInfo) {
    let Some((pick, page, pt)) = state.page_menu.ui(ctx) else { return };
    match pick {
        pagemenu::Pick::Comment => {
            if let Some(a) = &mut state.annot {
                a.note_at(page, pt);
            }
        }
        pagemenu::Pick::Text => {
            if let Some(a) = &mut state.annot {
                a.text_at(page, pt);
            }
        }
        pagemenu::Pick::Draw => tool(state, ctx, nav, doc, QuickTool::Draw),
        pagemenu::Pick::Sign => tool(state, ctx, nav, doc, QuickTool::FillSign),
        pagemenu::Pick::Edit => tool(state, ctx, nav, doc, QuickTool::Edit),
        pagemenu::Pick::Recognize => tool(state, ctx, nav, doc, QuickTool::Ocr),
        pagemenu::Pick::Crop => tool(state, ctx, nav, doc, QuickTool::Crop),
        pagemenu::Pick::Image => {
            if info.read_only.is_none() {
                state.add_image = Some((page, pt));
                state.image_sheet = true;
            }
        }
    }
    let _ = data;
}

/// The picture picked from the page menu goes on the page where the press was.
fn add_image(state: &mut State, ctx: &mut Context, data: &mut Data, doc: DocId, info: &DocInfo) {
    // Edit PDF draws the same sheet itself while it is on.
    if state.edit.is_on() {
        return;
    }
    let was = state.image_sheet;
    match edit::pick::source_sheet(ctx, &mut state.image_sheet) {
        Some(edit::pick::Source::Photos) => edit::pick::request(ctx),
        Some(edit::pick::Source::Camera) => {
            edit::pick::camera(ctx);
            if cfg!(not(target_os = "android")) {
                state.add_image = None;
            }
        }
        None if was && !state.image_sheet => state.add_image = None,
        None => {}
    }
    if state.add_image.is_none() || state.image_sheet {
        return;
    }
    ctx.request_repaint_after(std::time::Duration::from_millis(200));
    let Some(got) = edit::pick::poll() else { return };
    let Some((page, at)) = state.add_image.take() else { return };
    let path = match got {
        edit::pick::Pick::Path(p) => p,
        edit::pick::Pick::Cancelled => return,
        edit::pick::Pick::Failed => {
            ctx.toast(Some(Icon::Warning), "The picture couldn\u{2019}t be read.");
            return;
        }
    };
    let size = info.page(page as u32).map_or(vec2(595.0, 842.0), |p| vec2(p.width, p.height));
    let px = edit::pick::size_of(&path).unwrap_or((0, 0));
    let rect = edit::logic::new_picture_rect(size, at, px);
    let args = serde_json::json!({ "page": page + 1, "path": path.to_string_lossy(), "rect": rect });
    state.saving = Some(data.backend.tool(doc, "page_add_image", &args.to_string()));
}

/// Leaves the document, or asks what to do with its changes first.
fn go_back(state: &mut State, nav: &mut Nav, data: &mut Data, doc: DocId) {
    let drawn = state.annot.as_ref().is_some_and(|a| a.can_undo());
    if state.leave.back(data.backend.as_mut(), doc, drawn) {
        nav.back();
    }
}

/// A change made here: "Saved" with Undo once the engine has it.
fn saved(state: &mut State, ctx: &mut Context, data: &mut Data, doc: DocId) {
    if ctx.toast_taken(UNDO_TOAST) {
        data.backend.undo(doc);
        ctx.toast(Some(Icon::Check), "Undone");
    }
    let Some(t) = state.saving else { return };
    let Some(result) = data.backend.take_done(t) else {
        ctx.request_repaint_after(std::time::Duration::from_millis(30));
        return;
    };
    state.saving = None;
    match result {
        Ok(_) => ctx.toast_with_action(Some(Icon::Check), "Saved", "Undo", UNDO_TOAST),
        Err(e) => ctx.toast(Some(Icon::Warning), e.to_string()),
    }
}

/// How long without a touch before "Keep the screen on" lets go.
const AWAKE_FOR: f64 = 30.0 * 60.0;

/// Settings ▸ Keep the screen on, while a document is read; and the status
/// bar, hidden unless Settings shows it with the bars.
fn keep_awake(state: &mut State, ctx: &mut Context, data: &Data) {
    if ctx.input.down || ctx.input.released || !ctx.input.keys.is_empty() || state.opened_at.is_none() {
        state.last_touch = ctx.time;
    }
    let left = AWAKE_FOR - (ctx.time - state.last_touch);
    if data.prefs.keep_screen_on && left > 0.0 {
        crate::host::keep_screen_on(true);
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(left + 0.1));
    }
    crate::host::hide_status_bar(!(data.prefs.status_bar && !state.hidden));
}

/// The desk colour fading off the pages as the document opens.
fn desk_veil(ctx: &mut Context, alpha: f32) {
    let id = Id::new("viewer veil");
    let layer = ctx.layer(id, Order::Content);
    let screen = ctx.screen;
    let dark = ctx.theme.dark;
    let desk = if dark { Color::rgb(0.035, 0.04, 0.094) } else { Color::rgb(0.863, 0.89, 0.933) };
    ctx.painter(layer, screen).fill(screen.expand(2.0), 0.0, desk.fade(alpha));
}

/// The annotation tool of a quick tool, if it is one (Edit PDF is not).
fn annot_tool(t: QuickTool) -> Option<annotate::Tool> {
    use annotate::{CommentMode, MarkupKind, Tool};
    Some(match t {
        QuickTool::Comment => Tool::Comment(CommentMode::Text),
        QuickTool::Highlight => Tool::Markup(MarkupKind::Highlight),
        QuickTool::Draw | QuickTool::Markup => Tool::Draw,
        QuickTool::FillSign => Tool::FillSign,
        QuickTool::Text => Tool::Text,
        _ => return None,
    })
}

fn enter_present(state: &mut State, ctx: &mut Context) {
    let page = state.page();
    state.present.enter(ctx, page);
    state.view = View::Present;
}

/// Switches to Reading Mode, or back to the pages in `mode`.
fn set_view(state: &mut State, reading: bool, mode: Option<Mode>) {
    if reading {
        if state.view != View::Reading {
            // Whatever was being done to the page is put away first.
            state.edit.leave();
            state.select.clear();
            state.view = View::Reading;
        }
    } else {
        state.view = View::Pages;
        if let Some(m) = mode {
            state.canvas.set_mode(m);
        }
    }
    state.set_bars(true);
}

// ------------------------------------------------------------------ not open

/// The desk while the document opens, asks for its password, or failed.
#[allow(clippy::too_many_arguments)]
fn not_open(
    state: &mut State,
    ctx: &mut Context,
    area: Rect,
    nav: &mut Nav,
    data: &mut Data,
    doc: DocId,
    error: Option<BackendError>,
    waited: f64,
) {
    let screen = ctx.screen;
    let id = Id::new("viewer opening");
    let layer = ctx.layer(id, Order::Content);
    let mut ui = Ui::new(ctx, layer, id, screen);
    let desk = canvas::desk(ui.ctx.theme.dark);
    ui.painter().fill(screen.expand(2.0), 0.0, desk);
    drop(ui);
    let title = title_of(data, doc, None);
    let mut actions = Vec::new();
    let m = Metrics::new(ctx, area);
    doc_shell::edge_bands(ctx, &m, 1.0, 0.0);
    bars::not_open(ctx, &m, &title, &mut state.swap, &mut actions);
    if actions.contains(&Action::Back) {
        nav.back();
        return;
    }
    match error {
        None => {
            if waited > LOADER_AFTER {
                let id = Id::new("viewer loader");
                let layer = ctx.layer(id, Order::Content);
                let r = Rect::from_center_size(screen.center(), Vec2::splat(76.0));
                let mut ui = Ui::new(ctx, layer, id, r);
                let a = smoothstep(LOADER_AFTER as f32, LOADER_AFTER as f32 + 0.2, waited as f32);
                ui.opacity = a;
                ui.add(Spinner::new().size(40.0));
            } else {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(LOADER_AFTER - waited + 0.01));
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(30));
        }
        Some(BackendError::NeedsPassword) | Some(BackendError::WrongPassword) => {
            // An answer to the password given: it was not the one.
            if state.unlocking {
                state.unlocking = false;
                state.password_wrong = true;
                state.password.clear();
            }
            if !state.unlocking {
                state.password_wrong |= matches!(error, Some(BackendError::WrongPassword));
                if !state.password_open {
                    state.password_open = true;
                    state.password.clear();
                }
            }
            password_prompt(state, ctx, nav, data, doc, &title);
        }
        Some(e) => {
            let id = Id::new("viewer failed");
            let layer = ctx.layer(id, Order::Content);
            let r = Rect::from_center_size(screen.center(), vec2(screen.width() - 64.0, 160.0));
            let mut ui = Ui::new(ctx, layer, id, r);
            ui.align = Align::Center;
            let ink = ui.ctx.theme.text_color();
            ui.styled_text(
                "This document can't be opened",
                TextStyle::new(18.0).weight(Weight::Semibold),
                ink,
            );
            ui.space(6.0);
            let msg = e.to_string();
            ui.styled_text(
                &msg,
                TextStyle::new(14.0).wrap(r.width()).align(TextAlign::Center),
                ink.fade(0.64),
            );
        }
    }
}

/// "Enter password": the document's name, a masked field, Cancel and OK.
fn password_prompt(
    state: &mut State,
    ctx: &mut Context,
    nav: &mut Nav,
    data: &mut Data,
    doc: DocId,
    title: &str,
) {
    let mut open = state.password_open;
    let mut ok = false;
    let mut cancel = false;
    let wrong = state.password_wrong && state.password.is_empty();
    modal(ctx, Id::new("viewer password"), &mut open, 320.0, |ui| {
        ui.align = Align::Center;
        let ink = ui.surface.text_color();
        ui.styled_text("Enter password", TextStyle::new(17.0).weight(Weight::Semibold), ink);
        let body = format!("{title} is protected. Please enter the password to open the document.");
        let w = ui.available_width();
        ui.styled_text(
            &body,
            TextStyle::new(14.0).wrap(w).align(TextAlign::Center),
            ui.surface.secondary_color(),
        );
        ui.space(6.0);
        ui.align = Align::Start;
        // The field lets go of the keyboard on Enter: ask whether it had it.
        let had_key = Id::new("viewer password had focus");
        let had: bool = ui.ctx.get(had_key);
        let r = ui.add(TextEdit::new(&mut state.password).password().hint("Password").width(w));
        ui.ctx.set(had_key, r.focused);
        if !state.unlocking && !r.focused && ui.ctx.input.focused {
            ui.ctx.set_focus(Some(r.id));
        }
        if wrong {
            ui.styled_text("The password is incorrect.", TextStyle::new(12.5), Color::RED);
        }
        if had && ui.ctx.input.take_key(rust_glass::input::Key::Enter) {
            ok = true;
        }
        ui.space(4.0);
        let gap = 10.0;
        let bw = (w - gap) * 0.5;
        ui.spacing = gap;
        ui.horizontal(|ui| {
            if ui.add(Button::new("Cancel").width(bw)).clicked() {
                cancel = true;
            }
            if ui.add(Button::new("OK").prominent().width(bw)).clicked() {
                ok = true;
            }
        });
    });
    if ok {
        if state.password.is_empty() {
            state.password_wrong = true;
        } else {
            data.backend.unlock(doc, &state.password);
            state.unlocking = true;
            state.password_wrong = false;
            state.password.clear();
        }
    }
    if cancel || (!open && !ok) {
        state.password_open = false;
        nav.back();
        return;
    }
    state.password_open = true;
}

// ------------------------------------------------------------------ dialogs

/// Go to page, the document's info, View settings, slide notes, and the
/// Reading Mode notice.
fn dialogs(
    state: &mut State,
    ctx: &mut Context,
    nav: &mut Nav,
    data: &mut Data,
    doc: DocId,
    info: &Arc<DocInfo>,
    title: &str,
) {
    let count = info.pages.len();
    // ----- Go to page
    if state.go_to || ctx.popup_open(Id::new("viewer go to")) {
        let mut open = state.go_to;
        let mut go = None;
        let previous = state.previous.filter(|(_, at)| ctx.time - at < PREVIOUS_PAGE).map(|p| p.0);
        modal(ctx, Id::new("viewer go to"), &mut open, 300.0, |ui| {
            let ink = ui.surface.text_color();
            ui.styled_text("Go to Page", TextStyle::new(17.0).weight(Weight::Semibold), ink);
            ui.styled_text(&format!("1 - {count}"), TextStyle::new(14.0), ui.surface.secondary_color());
            ui.space(4.0);
            let w = ui.available_width();
            let had_key = Id::new("viewer go to had focus");
            let had: bool = ui.ctx.get(had_key);
            let submit = had && ui.ctx.input.take_key(rust_glass::input::Key::Enter);
            let r = ui.add(TextEdit::new(&mut state.go_to_text).hint("Enter page number").width(w));
            ui.ctx.set(had_key, r.focused);
            if !r.focused && state.go_to_text.is_empty() && !state.go_to_error {
                ui.ctx.set_focus(Some(r.id));
            }
            state.go_to_text.retain(|c| c.is_ascii_digit());
            state.go_to_text.truncate(6);
            if state.go_to_error {
                ui.styled_text("Enter a number from the range above.", TextStyle::new(12.5), Color::RED);
            }
            if let Some(p) = previous
                && ui.link(&format!("Back to page {}", p + 1)).clicked()
            {
                go = Some(Some(p));
            }
            ui.space(4.0);
            let bw = (w - 10.0) * 0.5;
            ui.spacing = 10.0;
            ui.horizontal(|ui| {
                if ui.add(Button::new("Cancel").width(bw)).clicked() {
                    go = Some(None);
                }
                let ready = !state.go_to_text.is_empty();
                let ok =
                    ui.add_enabled(ready, |ui| ui.add(Button::new("Go").prominent().width(bw)).clicked());
                if (ok || submit) && ready {
                    match state.go_to_text.parse::<usize>() {
                        Ok(n) if (1..=count).contains(&n) => go = Some(Some(n - 1)),
                        _ => {
                            state.go_to_error = true;
                            state.go_to_text.clear();
                        }
                    }
                }
            });
        });
        match go {
            Some(Some(p)) => {
                state.previous = Some((state.page(), ctx.time));
                state.canvas.go_to_page(p);
                state.go_to = false;
            }
            Some(None) => state.go_to = false,
            None => state.go_to = open,
        }
    }


    // ----- Bookmarks & contents
    if state.contents.open || ctx.popup_open(Id::new("viewer contents")) {
        let outline = match data.backend.outline(doc) {
            Fetch::Ready(o) => Some(o),
            _ => None,
        };
        let k = remember::key(data, doc);
        let marks = bookmarks_of(data, doc);
        let (out, edit) = state.contents.ui(ctx, outline.as_ref(), &marks);
        match edit {
            contents::Edit::None => {}
            contents::Edit::Remove(p) => {
                data.viewer_prefs.bookmarks.retain(|e| !(e.0 == k && e.1 as usize == p));
            }
            contents::Edit::Rename(p, name) => {
                if let Some(e) = data.viewer_prefs.bookmarks.iter_mut().find(|e| e.0 == k && e.1 as usize == p) {
                    e.2 = name;
                }
            }
        }
        match out {
            contents::Out::Page(p) => {
                state.canvas.go_to_page(p);
                state.contents.open = false;
            }
            contents::Out::None => {}
        }
    }

    // ----- Info, attachments, highlights, View settings
    let layout = match (state.view, state.canvas.mode()) {
        (View::Reading, _) => 3,
        (_, Mode::Continuous) => 0,
        (_, Mode::Single) => 1,
        (_, Mode::TwoPages) => 2,
    };
    let mut night = state.night;
    let out = state.sheets.ui(ctx, data, doc, info, title, layout, &mut night);
    if night != state.night {
        state.night = night;
        data.prefs.night_mode = night;
        state.seen_night = Some(night);
    }
    match out {
        sheets::Out::None => {}
        sheets::Out::Layout(i) => match i {
            0 => set_view(state, false, Some(Mode::Continuous)),
            1 => set_view(state, false, Some(Mode::Single)),
            2 => set_view(state, false, Some(Mode::TwoPages)),
            _ => {
                set_view(state, true, None);
                ctx.toast(Some(Icon::Eye), "View only: nothing on the page can be changed.");
            }
        },
    }

    // ----- Slide notes
    if state.notes_open || ctx.popup_open(Id::new("viewer notes")) {
        let page = state.page() as u32;
        let notes = match data.backend.slide_notes(doc, page) {
            Fetch::Ready(n) if !n.trim().is_empty() => n.to_string(),
            Fetch::Pending => String::new(),
            _ => "This slide has no notes.".to_string(),
        };
        let mut open = state.notes_open;
        modal(ctx, Id::new("viewer notes"), &mut open, 320.0, |ui| {
            let ink = ui.surface.text_color();
            ui.styled_text(
                &format!("Slide {} notes", page + 1),
                TextStyle::new(17.0).weight(Weight::Semibold),
                ink,
            );
            ui.styled_text(&notes, TextStyle::new(14.0).wrap(280.0), ui.surface.secondary_color());
            if ui.add(Button::new("Done").prominent().width(ui.available_width())).clicked() {
                state.notes_open = false;
            }
        });
        if state.notes_open {
            state.notes_open = open;
        }
    }

    // ----- Reading Mode blocks the tools of the page
    if state.reading_blocked {
        let mut open = true;
        alert(
            ctx,
            Id::new("viewer reading blocked"),
            &mut open,
            "Reading",
            "Reading is view only. Choose Continuous or Single in View settings to use this tool.",
            &["OK"],
        );
        state.reading_blocked = open;
    }
}

#[cfg(test)]
mod more_menu_tests {
    use super::*;
    use crate::shell::ToolKind;
    use crate::soft::Soft;

    fn tap(s: &mut Soft, label: &str, last: bool) {
        let nodes = s.ctx.access_nodes();
        let mut all = nodes.iter().filter(|n| n.label.starts_with(label)).map(|n| n.rect);
        let r = if last { all.last() } else { all.next() };
        s.click(r.unwrap_or_else(|| panic!("no {label} on screen")).center());
        s.wait(60);
    }

    #[test]
    fn a_row_under_more_is_carried_out() {
        let mut s = Soft::open(Route::Viewer(crate::mock::DocId(1)));
        s.ctx.set_accessibility(true);
        s.wait(90);
        tap(&mut s, "More", false);
        // The menu's own More row, not the bar's button under it.
        let row = s.ctx.access_nodes().iter().filter(|n| n.label == "More" && n.rect.center().y > 90.0).map(|n| n.rect).next();
        let shown: Vec<String> = s.ctx.access_nodes().iter().map(|n| format!("{} {:.0}", n.label, n.rect.center().y)).collect();
        s.click(row.unwrap_or_else(|| panic!("no More row in {shown:?}")).center());
        s.wait(60);
        tap(&mut s, "Recognize Text", false);
        s.wait(60);
        assert_eq!(s.app.nav.current(), Route::ToolScreen(ToolKind::Ocr));
    }
}
