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
pub mod customize;
pub mod desk;
pub mod edit;
pub mod aloud;
pub mod icons;
pub mod measure;
pub mod present;
pub mod quick;
pub mod reading;
mod remember;
pub mod search;
pub mod tabs;
pub mod select;
pub mod sheets;
pub mod source;
pub mod tiles;

#[cfg(test)]
mod captures;

use std::sync::Arc;

use rust_glass::geometry::smoothstep;
use rust_glass::motion::{fluid, glass};
use rust_glass::prelude::*;

use crate::backend::{BackendError, DocInfo, Fetch};
use crate::mock::{Data, DocId, DocKind};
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
    /// The text reflowed to the screen.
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

/// The viewer of one document at a time.
#[derive(Default)]
pub struct State {
    doc: Option<DocId>,
    canvas: Canvas,
    sizes: Vec<Vec2>,
    opened_at: Option<f64>,
    view: View,
    reading: reading::State,
    present: present::State,
    night: bool,
    remember: remember::Mem,
    /// The bars are hidden by a tap or a scroll.
    hidden: bool,
    bars: Spring,
    /// Scroll since the direction last changed (positive: towards the end).
    travel: f32,
    swap: bars::Swap,
    dock: quick::Dock,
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
    settings_open: bool,
    notes_open: bool,
    reading_blocked: bool,
    contents: contents::Contents,
    tabs: tabs::Tabs,
    customize: customize::Customize,
    sheets: sheets::Sheets,
    /// The page to show once this tab's document is laid out.
    restore: Option<usize>,
    /// A tool of the page the annotation tools are asked to start.
    pending_tool: Option<QuickTool>,
    /// The annotation tools, over the pages.
    annot: Option<annotate::State>,
    /// Edit PDF, over the pages.
    edit: edit::EditPdf,
    /// Measure and Add link, over the pages.
    tools: measure::Tools,
    find: search::Search,
    select: select::Select,
    /// The page menu of a long press: page, page point, screen point.
    page_menu: Option<(usize, Vec2, Vec2)>,
    menu: crate::screens::pages::PageMenu,
    /// Read aloud, while its bar shows.
    aloud: Option<aloud::Aloud>,
}

impl State {
    fn open(&mut self, doc: DocId) {
        if self.doc != Some(doc) {
            *self =
                State { doc: Some(doc), annot: Some(annotate::State::for_doc(doc)), ..Default::default() };
        }
    }

    /// The canvas, for captures and tests.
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
            View::Reading => self.reading.current_page(),
            View::Present => self.present.page(),
            View::Pages => self.canvas.current_page(),
        }
    }

    fn set_bars(&mut self, shown: bool) {
        self.hidden = !shown;
        self.travel = 0.0;
    }
}

/// The name a document is shown with: its title without the extension.
fn title_of(data: &Data, doc: DocId, info: Option<&DocInfo>) -> String {
    if let Some(d) = data.doc(doc) {
        return d.title();
    }
    let name = info.map_or("Document", |i| i.name.as_str());
    name.rsplit_once('.').map_or(name, |(s, _)| s).replace('_', " ")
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
    state.open(doc);
    if state.opened_at.is_none() {
        state.restore = data.pdf_tabs.iter().find(|t| t.0 == doc).map(|t| t.1).filter(|p| *p > 0);
    }
    data.backend.poll();
    let now = ctx.time;
    let opened = *state.opened_at.get_or_insert(now);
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
    // What Pages left behind: the page tapped, and Edit PDF from its bar.
    if let Some(p) = crate::screens::pages::take_jump(doc) {
        state.canvas.go_to_page(p.min(count.saturating_sub(1)));
    }
    if let Some(crate::screens::pages::FollowUp::EditPdf) = crate::screens::pages::take_follow_up(doc) {
        tool(state, ctx, nav, doc, QuickTool::Edit);
    }
    remember::sync(state, data, doc);
    if let Some(a) = &mut state.annot {
        a.set_data_dir(data.data_dir.clone());
    }
    let title = title_of(data, doc, Some(&info));
    let below = screen.max.y - area.max.y;

    // ----- the pages
    let mut events = Vec::new();
    match state.view {
        View::Pages | View::Present => {
            if state.view == View::Pages {
                let pads = (area.min.y - screen.min.y, quick::DOCK_H + below);
                if let Some(a) = &mut state.annot {
                    a.sync(data.backend.as_mut());
                }
                let visible = state.canvas.map().visible();
                state.select.prefetch(data.backend.as_mut(), doc, visible.clone(), info.generation);
                state.edit.prefetch(data.backend.as_mut(), doc, visible, info.generation);
                let from = state.canvas.current_page();
                state.select.set_perms(select::Perms {
                    copy: info.can_copy,
                    annotate: info.can_annotate,
                    edit: info.read_only.as_deref().is_none_or(|w| w.is_empty()),
                    reading: state.aloud.is_some(),
                });
                state.find.show_count = data.prefs.search_count;
                state.find.update(ctx, data.backend.as_mut(), doc, from);
                if state.find.untold_empty() {
                    let mut pictures = count > 0;
                    for p in 0..count.min(3) {
                        match data.backend.page_text(doc, p as u32) {
                            Fetch::Ready(t) if t.glyphs.is_empty() => {}
                            _ => pictures = false,
                        }
                    }
                    if pictures {
                        ctx.toast_with_action(
                            Some(Icon::Search),
                            "These words are pictures.",
                            "Recognize text",
                            "viewer recognize",
                        );
                    }
                }
                if ctx.toast_taken("viewer recognize") {
                    nav.push(Route::ToolScreen(ToolKind::Ocr));
                }
                if let Some(search::Ask::Reveal(page, r)) = state.find.take_reveal() {
                    let map = state.canvas.map();
                    let on = map.rect_to_screen(page, r);
                    let view = Rect {
                        min: vec2(screen.min.x, area.min.y + bars::TOP_H),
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
                    Some(a) => state.canvas.show(
                        ctx,
                        screen,
                        pads,
                        &mut tiles,
                        &mut [
                            &mut state.select as &mut dyn canvas::Overlay,
                            &mut hits,
                            spoken,
                            &mut state.edit,
                            &mut state.tools,
                            a,
                        ],
                    ),
                    None => {
                        state.canvas.show(ctx, screen, pads, &mut tiles, &mut [&mut state.select, &mut hits, spoken, &mut state.edit, &mut state.tools])
                    }
                }
                events = state.canvas.take_events();
                for ask in state.select.take_asks() {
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
                        select::Ask::Mark(kind, page, rects) => {
                            if let Some(a) = &mut state.annot {
                                a.mark_text(kind, page, rects);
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
        View::Reading => {
            let top = area.min.y + bars::TOP_H;
            let out = reading::show(
                &mut state.reading,
                ctx,
                screen,
                top,
                below,
                data.backend.as_mut(),
                doc,
                count,
                info.generation,
                state.night,
            );
            if out.tap {
                events.push(Event::Tap(Vec2::ZERO));
            }
            if out.scrolled != 0.0 {
                events.push(Event::Scrolled(vec2(0.0, out.scrolled)));
            }
            if out.at_top {
                state.hidden = false;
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

    // ----- what the pages did to the bars
    let locked = state.go_to || state.settings_open || state.sheets.is_open(ctx) || state.contents.open || state.find.is_shown();
    if state.view == View::Pages
        && !locked
        && !state.edit.is_typing()
        && !state.annot.as_ref().is_some_and(|a| a.owns_bars())
        && desk::keys(ctx, &mut state.canvas) == desk::Shortcut::Print
    {
        crate::host::hand_doc(ctx, data, doc, crate::host::Hand::Print);
    }
    for e in events {
        match e {
            Event::Tap(at) if !locked => {
                let tooled = state.annot.as_ref().is_some_and(|a| a.owns_bars()) || state.edit.is_on() || state.tools.is_on();
                if state.view == View::Pages && !tooled && !state.select.is_active() {
                    if let Some((pg, pt)) = state.canvas.map().hit(at) {
                        if follow_link(state, ctx, data, doc, pg, pt) {
                            continue;
                        }
                    }
                }
                let c = &mut state.canvas;
                let strip = (screen.width() * 0.18).min(150.0);
                let edge = state.view == View::Pages && c.mode() == Mode::Single && c.zoom() <= 1.01;
                if edge && at.x < screen.min.x + strip {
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
            Event::Scrolled(d) if !locked => {
                let dy =
                    if state.canvas.mode() == Mode::Single && state.view == View::Pages { d.x } else { d.y };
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
                if state.view == View::Pages && state.canvas.at_start() {
                    state.hidden = false;
                }
            }
            // A long press on the page, not on a word: the page menu.
            Event::LongPress(at) if state.view == View::Pages => {
                if let Some((page, pt)) = state.canvas.map().hit(at) {
                    state.page_menu = Some((page, pt, at));
                    state.menu.open(ctx, at);
                    ctx.haptic(Feel::Bloom);
                }
            }
            _ => {}
        }
    }
    if state.find.is_shown() {
        state.hidden = false;
    }

    // ----- the bars
    let m = ctx.motion();
    let tuning = if state.hidden { ctx.tuning(fluid::follow()) } else { ctx.tuning(glass::unfold(&m)) };
    if state.bars.step_within(if state.hidden { 0.0 } else { 1.0 }, tuning, ctx.dt, glass::REST) {
        ctx.request_repaint();
    }
    let mut shown = if ctx.theme.reduce_motion { (!state.hidden) as u8 as f32 } else { state.bars.value };
    // A tool has the bars: its own top bar and sub-toolbar take their place.
    let tool_bars = state.view == View::Pages
        && (state.annot.as_ref().is_some_and(|a| a.owns_bars()) || state.edit.is_on() || state.tools.is_on());
    if tool_bars {
        state.hidden = false;
        shown = 0.0;
    }
    let restored = state.restore.take();
    if let Some(p) = restored {
        state.canvas.go_to_page(p.min(count.saturating_sub(1)));
    }
    let page = state.page().min(count.saturating_sub(1));
    if restored.is_none() && data.doc(doc).is_some_and(|d| d.kind == DocKind::Pdf) {
        tabs::track(data, doc, page);
    }
    let subtitle = format!("Page {} of {}", page + 1, count.max(1));
    let starred = data.doc(doc).is_some_and(|d| d.starred);
    let undo = info.undo.clone();
    let redo = info.redo.clone();
    let top = bars::Top {
        title: &title,
        subtitle: &subtitle,
        find: state.view == View::Pages,
        undo: undo.as_deref(),
        redo: redo.as_deref(),
        pdf: kind == DocKind::Pdf,
        tabs: data.pdf_tabs.len(),
        slides: kind == DocKind::Slides,
        starred,
        bookmarked: bookmarks_of(data, doc).iter().any(|b| b.0 == page),
        night: state.night,
        attachments: state.sheets.has_attachments(),
        content: 1.0
            - ctx.animate_bool(Id::new("viewer find shown"), state.find.is_shown(), Tuning::new(0.2, 1.0)),
    };
    let mut actions = std::mem::take(&mut state.actions);
    actions.clear();

    // The page indicator: shown for a while after the pages move, and while
    // it is dragged.
    if state.view == View::Pages && count >= 3 {
        let moved = state.canvas.moved_at().max(opened).max(state.scrubbed_at);
        let on = now - moved < INDICATOR;
        if on {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(INDICATOR - (now - moved) + 0.01));
        }
        let fade = if on { Tuning::new(0.15, 1.0) } else { Tuning::new(0.3, 1.0) };
        let alpha = ctx.animate_bool(Id::new("viewer indicator"), on, fade);
        if state.canvas.mode() == Mode::Single {
            let y = area.max.y - quick::DOCK_H * shown - 12.0 - 18.0;
            let track =
                Rect { min: vec2(screen.min.x + 24.0, y - 18.0), max: vec2(screen.max.x - 24.0, y + 18.0) };
            bars::page_scrubber(ctx, track, alpha, page, count, &mut actions);
        } else {
            let track = Rect {
                min: vec2(screen.max.x - 80.0, area.min.y + bars::TOP_H + 8.0),
                max: vec2(screen.max.x, area.max.y - quick::DOCK_H - 8.0),
            };
            bars::scrubber(ctx, track, alpha, page, count, state.canvas.progress(), &mut actions);
        }
    }

    // The file's name, a moment after opening.
    let chip_on = (0.9..2.9).contains(&(now - opened));
    if now - opened < 3.0 {
        ctx.request_repaint_after(std::time::Duration::from_millis(50));
    }
    let chip = ctx.animate_bool(Id::new("viewer chip"), chip_on, Tuning::new(0.26, 1.0));
    let badge = data.doc(doc).map_or(kind.badge(), |d| d.kind.badge());
    bars::file_chip(ctx, vec2(screen.center().x, area.min.y + bars::TOP_H + 10.0), chip, &title, badge);

    bars::top(ctx, area, shown, &top, &mut state.swap, &mut actions);
    if state.view == View::Pages && !tool_bars {
        let row = Rect::from_min_size(area.min, vec2(area.width(), bars::TOP_H));
        let left = area.min.x + bars::SIDE + bars::BUTTON + 8.0;
        if state.find.bar(ctx, row, left) {
            state.find.close(data.backend.as_mut(), doc);
        }
    }
    read_aloud(state, ctx, area, data, doc, &title, count);
    if state.view == View::Pages && !state.find.is_shown() && state.aloud.is_none() {
        let pdf = kind == DocKind::Pdf;
        let (tools, more): (Vec<QuickTool>, Vec<QuickTool>) = if pdf {
            customize::arrangement(&data.viewer_prefs)
        } else {
            (quick::bar_for(kind).to_vec(), Vec::new())
        };
        quick::dock(ctx, area, shown, &tools, &more, pdf, &mut state.dock, &mut actions);
    }

    for a in actions.drain(..) {
        act(state, ctx, nav, data, doc, kind, a);
    }
    state.actions = actions;

    if state.view == View::Pages && !tool_bars && state.aloud.is_none() {
        desk::zoom_buttons(ctx, area, shown, &mut state.canvas);
    }
    page_menu(state, ctx, nav, doc, &info, data);

    // The annotation tools' bars, pickers and dialogs, then what they did.
    if state.view == View::Pages
        && let Some(a) = &mut state.annot
    {
        if let Some(t) = state.pending_tool.take() {
            let extra = match t {
                QuickTool::Measure => Some(measure::Tool::Measure),
                QuickTool::AddLink => Some(measure::Tool::Link),
                _ => None,
            };
            if let Some(x) = extra {
                a.leave_tool();
                state.select.clear();
                state.edit.leave();
                state.tools.start(x);
            }
            match annot_tool(t) {
                Some(tool) => {
                    state.edit.leave();
                    state.tools.leave();
                    a.start(tool)
                }
                None if t == QuickTool::Edit => match &info.read_only {
                    Some(why) => {
                        ctx.haptic(Feel::Reject);
                        ctx.toast(Some(Icon::Warning), why.clone());
                    }
                    None => {
                        a.leave_tool();
                        state.tools.leave();
                        state.select.clear();
                        state.edit.start();
                    }
                },
                None => {}
            }
        }
        let chrome = annotate::Chrome { area, title: &title, subtitle: &subtitle };
        a.chrome(ctx, &chrome, &state.canvas.map());
        a.flush(data.backend.as_mut());
        if let Some(g) = a.take_goto() {
            state.canvas.go_to_point(g.page, g.at, g.from_top);
        }
    }
    if state.view == View::Pages {
        state.tools.chrome(ctx, area, data.backend.as_mut(), doc, count);
        state.edit.chrome(ctx, area, undo.is_some(), redo.is_some());
        state.edit.flush(ctx, data.backend.as_mut(), doc);
        if let Some((page, at, from_top)) = state.edit.take_goto() {
            state.canvas.go_to_point(page, at, from_top);
        }
        for o in state.edit.take_outs() {
            match o {
                edit::Out::Organize => open_pages(state, nav, doc, crate::screens::pages::Mode::Organizing),
            }
        }
    }

    dialogs(state, ctx, nav, data, doc, &info, &title);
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
    match a {
        Action::Back => {
            if state.find.is_shown() {
                state.find.close(data.backend.as_mut(), doc);
            } else if state.tools.back() || state.edit.back() || state.annot.as_mut().is_some_and(|a| a.back()) {
                // The tools took it.
            } else {
                nav.back();
            }
        }
        Action::Info => state.sheets.show(sheets::Which::Info, false),
        Action::Find => {
            state.select.clear();
            state.find.start();
        }
        Action::Tabs => state.tabs.show(),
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
        Action::Customize => state.customize.open = true,
        Action::Tool(QuickTool::Print) => crate::host::hand_doc(ctx, data, doc, crate::host::Hand::Print),
        Action::Tool(QuickTool::SaveAs) => crate::host::hand_doc(ctx, data, doc, crate::host::Hand::Downloads),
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
            MenuAction::EditPdf => tool(state, ctx, nav, doc, QuickTool::Edit),
            MenuAction::Present => enter_present(state, ctx),
            MenuAction::SlideNotes => state.notes_open = true,
            MenuAction::Print => crate::host::hand_doc(ctx, data, doc, crate::host::Hand::Print),
            MenuAction::ViewSettings => state.settings_open = true,
            MenuAction::Night => state.night = !state.night,
            MenuAction::Pages => open_pages(state, nav, doc, crate::screens::pages::Mode::Viewing),
            MenuAction::Bookmarks => state.contents.show(),
            MenuAction::Tabs => state.tabs.show(),
            MenuAction::Comments => match &mut state.annot {
                Some(a) => a.open_comments(),
                None => ctx.toast(Some(Icon::Mail), "The comment list opens here"),
            },
            MenuAction::Signatures => match &mut state.annot {
                Some(a) => a.open_signatures(),
                None => ctx.toast(Some(Icon::Check), "Signatures open here"),
            },
            MenuAction::ExportAs => nav.push(Route::ToolScreen(ToolKind::Export)),
            MenuAction::Compress => nav.push(Route::ToolScreen(ToolKind::Compress)),
            MenuAction::Combine => nav.push(Route::ToolScreen(ToolKind::Merge)),
            MenuAction::SetPassword => nav.push(Route::ToolScreen(ToolKind::Protect)),
            MenuAction::SaveCopy => crate::host::hand_doc(ctx, data, doc, crate::host::Hand::Downloads),
            MenuAction::Info => state.sheets.show(sheets::Which::Info, true),
            MenuAction::Attachments => state.sheets.show(sheets::Which::Attachments, true),
            MenuAction::ExportHighlights => state.sheets.show(sheets::Which::Highlights, true),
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

/// A tool of the dock or of More tools.
fn tool(state: &mut State, ctx: &mut Context, nav: &mut Nav, doc: DocId, t: QuickTool) {
    if t.on_page() {
        if state.view == View::Reading {
            state.reading_blocked = true;
            return;
        }
        // The annotation tools take it from here (`State::take_tool`).
        state.pending_tool = Some(t);
        return;
    }
    match t {
        QuickTool::Present => enter_present(state, ctx),
        QuickTool::ReadAloud => {
            state.aloud = Some(remember::aloud_new(state))
        }
        QuickTool::Export | QuickTool::ExportPdf => nav.push(Route::ToolScreen(ToolKind::Export)),
        QuickTool::Combine => nav.push(Route::ToolScreen(ToolKind::Merge)),
        QuickTool::Compress => nav.push(Route::ToolScreen(ToolKind::Compress)),
        QuickTool::Protect => nav.push(Route::ToolScreen(ToolKind::Protect)),
        QuickTool::Organize => open_pages(state, nav, doc, crate::screens::pages::Mode::Organizing),
        QuickTool::Crop => nav.push(Route::ToolScreen(ToolKind::Crop)),
        QuickTool::Ocr => nav.push(Route::ToolScreen(ToolKind::Ocr)),
        QuickTool::Create => nav.push(Route::ToolScreen(ToolKind::Create)),
        QuickTool::Scan => nav.push(Route::ToolScreen(ToolKind::Scan)),
        QuickTool::SaveAs => ctx.toast(Some(Icon::Folder), "Save as opens here"),
        QuickTool::Print => ctx.toast(Some(Icon::Download), "The print dialog opens here"),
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
    if a.show(ctx, area, data.backend.as_mut(), doc, title, count, &mut state.canvas) {
        state.aloud = None;
    }
}

/// Opens Pages on the page being read, in `mode`.
fn open_pages(state: &State, nav: &mut Nav, doc: DocId, mode: crate::screens::pages::Mode) {
    crate::screens::pages::request(doc, state.canvas.current_page(), mode);
    nav.push(Route::Pages(doc));
}

/// The menu of a long press on a page (the Pages screen's [`PageMenu`]): Add
/// comment, Draw, Add text, Sign, then Recognize text, Crop pages, Edit PDF
/// and Add image.
fn page_menu(
    state: &mut State,
    ctx: &mut Context,
    nav: &mut Nav,
    doc: DocId,
    info: &DocInfo,
    data: &mut Data,
) {
    let Some((page, pt, _)) = state.page_menu else { return };
    if !state.menu.is_open(ctx) {
        state.page_menu = None;
        return;
    }
    let has_text = match data.backend.page_text(doc, page as u32) {
        Fetch::Ready(t) => !t.glyphs.is_empty(),
        _ => true,
    };
    let spec = crate::screens::pages::PageMenuSpec {
        pdf: info.kind == DocKind::Pdf,
        word: false,
        page_has_text: has_text,
        can_annotate: info.can_annotate,
        can_fill: info.can_fill_forms,
    };
    let Some(chosen) = state.menu.show(ctx, spec) else { return };
    state.page_menu = None;
    use crate::screens::pages::PageTool;
    match chosen {
        PageTool::AddComment => {
            if let Some(a) = &mut state.annot {
                a.note_at(page, pt);
            }
        }
        PageTool::AddText => {
            if let Some(a) = &mut state.annot {
                a.text_at(page, pt);
            }
        }
        PageTool::Draw => tool(state, ctx, nav, doc, QuickTool::Draw),
        PageTool::Sign => tool(state, ctx, nav, doc, QuickTool::FillSign),
        PageTool::RecognizeText => tool(state, ctx, nav, doc, QuickTool::Ocr),
        PageTool::CropPages => tool(state, ctx, nav, doc, QuickTool::Crop),
        PageTool::EditPdf => tool(state, ctx, nav, doc, QuickTool::Edit),
        PageTool::AddImage => {
            tool(state, ctx, nav, doc, QuickTool::Edit);
            ctx.toast(Some(Icon::Info), "Choose Add image in the format bar.");
        }
        PageTool::EditDocument => {}
        PageTool::ReadAloud => state.aloud = Some(remember::aloud_new(state)),
        PageTool::ExportPdf => tool(state, ctx, nav, doc, QuickTool::ExportPdf),
    }
}

/// The annotation tool of a quick tool, if it is one (Edit PDF is not).
fn annot_tool(t: QuickTool) -> Option<annotate::Tool> {
    use annotate::{CommentMode, MarkupKind, Tool};
    Some(match t {
        QuickTool::Comment => Tool::Comment(CommentMode::Text),
        QuickTool::Highlight => Tool::Markup(MarkupKind::Highlight),
        QuickTool::Draw => Tool::Draw,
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
    let page = state.page();
    if reading {
        if state.view != View::Reading {
            state.reading.enter(page);
            state.view = View::Reading;
        }
    } else {
        if state.view == View::Reading {
            state.canvas.go_to_page(page);
        }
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
    let dark = ui.ctx.theme.dark;
    let desk = if dark { Color::rgb(0.035, 0.04, 0.094) } else { Color::rgb(0.863, 0.89, 0.933) };
    ui.painter().fill(screen.expand(2.0), 0.0, desk);
    drop(ui);
    let title = title_of(data, doc, None);
    let mut actions = Vec::new();
    let top = bars::Top {
        title: &title,
        subtitle: "",
        find: false,
        undo: None,
        redo: None,
        pdf: false,
        tabs: 0,
        slides: false,
        starred: false,
        bookmarked: false,
        night: false,
        attachments: false,
        content: 0.0,
    };
    bars::top(ctx, area, 1.0, &top, &mut state.swap, &mut actions);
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
            ui.styled_text("Go to page", TextStyle::new(17.0).weight(Weight::Semibold), ink);
            ui.styled_text(&format!("1 - {count}"), TextStyle::new(14.0), ui.surface.secondary_color());
            ui.space(4.0);
            let w = ui.available_width();
            let had_key = Id::new("viewer go to had focus");
            let had: bool = ui.ctx.get(had_key);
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
            let submit = had && ui.ctx.input.take_key(rust_glass::input::Key::Enter);
            ui.space(4.0);
            let bw = (w - 10.0) * 0.5;
            ui.spacing = 10.0;
            ui.horizontal(|ui| {
                if ui.add(Button::new("Cancel").width(bw)).clicked() {
                    go = Some(None);
                }
                let ready = !state.go_to_text.is_empty();
                let ok =
                    ui.add_enabled(ready, |ui| ui.add(Button::new("OK").prominent().width(bw)).clicked());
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
                if state.view == View::Reading {
                    state.reading.enter(p);
                } else {
                    state.canvas.go_to_page(p);
                }
                state.go_to = false;
            }
            Some(None) => state.go_to = false,
            None => state.go_to = open,
        }
    }

    // ----- Customize toolbar
    state.customize.ui(ctx, &mut data.viewer_prefs);

    // ----- PDF tabs
    if let tabs::Out::Switch(d) = state.tabs.ui(ctx, data, doc) {
        if !data.pdf_tabs.iter().any(|t| t.0 == d) {
            data.pdf_tabs.push((d, 0));
        }
        nav.replace(Route::Viewer(d));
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
        if let contents::Out::Page(p) = out {
            state.canvas.go_to_page(p);
            state.contents.open = false;
        }
    }

    // ----- Info, Attachments and Export highlights
    state.sheets.ui(ctx, data, doc, info, title);

    // ----- View settings
    if state.settings_open || ctx.popup_open(Id::new("viewer settings")) {
        let mut open = state.settings_open;
        let mut layout = match (state.view, state.canvas.mode()) {
            (View::Reading, _) => 3,
            (_, Mode::Continuous) => 0,
            (_, Mode::Single) => 1,
            (_, Mode::TwoPages) => 2,
        };
        let was = layout;
        let mut night = state.night;
        let w = (ctx.screen.width() - 16.0).min(480.0);
        sheet(ctx, Id::new("viewer settings"), &mut open, w, 270.0, |ui| {
            let ink = ui.surface.text_color();
            ui.styled_text("View settings", TextStyle::new(17.0).weight(Weight::Semibold), ink);
            ui.space(10.0);
            sheets::layout_cards(ui, &mut layout);
            ui.space(14.0);
            ui.add(Toggle::new(&mut night).label("Night Mode"));
        });
        state.settings_open = open;
        state.night = night;
        if layout != was {
            match layout {
                0 => set_view(state, false, Some(Mode::Continuous)),
                1 => set_view(state, false, Some(Mode::Single)),
                2 => set_view(state, false, Some(Mode::TwoPages)),
                _ => {
                    set_view(state, true, None);
                    ctx.toast(None, "Pinch or double-tap to make the text bigger.");
                }
            }
        }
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
            "Reading Mode",
            "Tools work on the page itself. Choose Continuous or Single page in View settings to use this one.",
            &["OK"],
        );
        state.reading_blocked = open;
    }
}
