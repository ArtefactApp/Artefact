//! A Markdown file opened from the lists, read and written as a note (#136):
//! one flowing page of its blocks. A tap on a block writes it in place as
//! Markdown, a tick ticks at once, and the file is saved as you go.

use std::path::{Path, PathBuf};

use rust_glass::input::Key;
use rust_glass::prelude::*;

use rust_glass::widgets::menu::MenuItem;

use super::md_file::{self, Align, Block, Kind, Span};
use crate::kit::doc_shell::{self as shell, Item, Metrics, Placement, Swap, Symbol};
use crate::kit::editor;
use crate::kit::field::{self, Field};
use crate::mock::{Data, DocId};
use crate::screens::viewer::annotate::bar::{self, Face, Item as BarItem};
use crate::screens::viewer::icons::Glyph;
use crate::shell::Nav;

/// What is being written: a block of the file, or a new paragraph after one
/// (`None`: at the end).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Writing {
    Block(usize),
    New(Option<usize>),
}

/// The file's blocks and the one under the pen.
struct Page {
    doc: md_file::Doc,
    writing: Option<Writing>,
    text: String,
    /// The writer takes the keyboard in the next frame.
    focus: bool,
}

impl Page {
    fn new(source: String) -> Page {
        Page { doc: md_file::open(source), writing: None, text: String::new(), focus: false }
    }

    fn apply(&mut self, edit: md_file::Result<md_file::Doc>) -> bool {
        match edit {
            Ok(d) => {
                self.doc = d;
                true
            }
            Err(_) => false,
        }
    }

    /// Writes what is being written into the file. Returns how many blocks
    /// that added (or took away).
    fn commit(&mut self) -> isize {
        let Some(w) = self.writing.take() else { return 0 };
        let before = self.doc.blocks.len() as isize;
        let text = std::mem::take(&mut self.text);
        match w {
            // A new paragraph with nothing but a heading's marks is not written.
            Writing::New(after) => {
                if !text.trim().trim_start_matches('#').trim().is_empty() {
                    let e = md_file::insert_paragraph(self.doc.source.clone(), after, &text);
                    self.apply(e);
                }
            }
            Writing::Block(i) => {
                if self.doc.blocks.get(i).is_some_and(|b| b.edit != text) {
                    let e = md_file::set_text(self.doc.source.clone(), i, &text);
                    self.apply(e);
                }
            }
        }
        self.doc.blocks.len() as isize - before
    }

    /// Commits, and says where block `index` (as the page showed it) is now.
    fn commit_moved(&mut self, index: usize) -> usize {
        let w = self.writing;
        let shift = self.commit();
        let after = match w {
            Some(Writing::Block(i)) => index > i,
            Some(Writing::New(Some(i))) => index > i,
            _ => false,
        };
        if after { index.saturating_add_signed(shift) } else { index }
    }

    fn write_block(&mut self, i: usize) {
        if let Some(b) = self.doc.blocks.get(i) {
            self.text = b.edit.clone();
            self.writing = Some(Writing::Block(i));
            self.focus = true;
        }
    }

    fn write(&mut self, index: usize) {
        if self.writing == Some(Writing::Block(index)) {
            return;
        }
        let i = self.commit_moved(index);
        self.write_block(i);
    }

    fn write_new(&mut self, after: Option<usize>, text: &str) {
        self.commit();
        self.text = text.to_string();
        self.writing = Some(Writing::New(after));
        self.focus = true;
    }

    fn tick(&mut self, index: usize) {
        let i = self.commit_moved(index);
        let e = md_file::toggle_task(self.doc.source.clone(), i);
        self.apply(e);
    }

    /// A task after the last one, or a first one at the end.
    fn add_task(&mut self) {
        self.commit();
        let last = self.doc.blocks.len().checked_sub(1);
        let e = match last.filter(|&i| self.doc.blocks[i].checked.is_some()) {
            Some(i) => md_file::add_item(self.doc.source.clone(), i, ""),
            None => md_file::insert_paragraph(self.doc.source.clone(), None, "- [ ] "),
        };
        if self.apply(e)
            && let Some(n) = self.doc.focus
        {
            self.write_block(n);
        }
    }

    /// Enter in an item makes the next item (on an empty one it ends the
    /// list); in a heading it starts a paragraph. `at` is the new line's byte.
    fn entered(&mut self, i: usize, at: usize) {
        let Some(kind) = self.doc.blocks.get(i).map(|b| b.kind) else { return };
        let head = self.text[..at].to_string();
        let tail = self.text[at + 1..].replace('\n', " ");
        self.writing = None;
        self.text.clear();
        if kind == Kind::Item && head.trim().is_empty() && tail.trim().is_empty() {
            let e = md_file::remove(self.doc.source.clone(), i);
            self.apply(e);
            return;
        }
        let e = md_file::set_text(self.doc.source.clone(), i, &head);
        if !self.apply(e) {
            return;
        }
        if kind == Kind::Heading {
            self.write_new(Some(i), &tail);
            return;
        }
        let e = md_file::add_item(self.doc.source.clone(), i, &tail);
        if self.apply(e)
            && let Some(n) = self.doc.focus
        {
            self.write_block(n);
        }
    }

    /// Backspace on an empty item takes it out and goes back to the one before.
    fn erase(&mut self, i: usize) {
        self.writing = None;
        self.text.clear();
        let e = md_file::remove(self.doc.source.clone(), i);
        if self.apply(e)
            && let Some(p) = self.doc.focus
            && self.doc.blocks.get(p).is_some_and(|b| {
                matches!(b.kind, Kind::Item | Kind::Paragraph | Kind::Heading)
            })
        {
            self.write_block(p);
        }
    }
}

struct Open {
    doc: DocId,
    path: PathBuf,
    page: Page,
    /// What the file holds.
    saved: String,
    /// The source seen last and when it changed, for the save's delay.
    last: String,
    changed_at: f64,
}

impl Open {
    fn save(&mut self) -> bool {
        if self.page.doc.source == self.saved {
            return true;
        }
        let ok = write_file(&self.path, &self.page.doc.source);
        if ok {
            self.saved.clone_from(&self.page.doc.source);
        }
        ok
    }
}

/// Writes through a temporary file, so a failure leaves the old one.
fn write_file(path: &Path, text: &str) -> bool {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".saving");
    let tmp = PathBuf::from(tmp);
    let ok = std::fs::write(&tmp, text).and_then(|()| std::fs::rename(&tmp, path)).is_ok();
    if !ok {
        let _ = std::fs::remove_file(&tmp);
    }
    ok
}

#[derive(Default)]
pub struct State {
    open: Option<Open>,
    /// A file the user asked to see as pages (the viewer).
    as_pages: Option<DocId>,
    /// The title as it changes.
    swap: Swap,
    /// Where the format bar is: a press there keeps the keyboard.
    bar_zone: Option<Rect>,
}

impl State {
    /// Whether `doc` is a Markdown file to draw as a note. Reads it when new.
    pub fn wants(&mut self, data: &Data, doc: DocId) -> bool {
        if self.as_pages == Some(doc) {
            return false;
        }
        if self.open.as_ref().is_some_and(|o| o.doc == doc) {
            return true;
        }
        let markdown = data.doc(doc).is_some_and(|d| {
            let n = d.name.to_ascii_lowercase();
            n.ends_with(".md") || n.ends_with(".markdown")
        });
        if !markdown {
            return false;
        }
        let Some(path) = data.backend.path(doc) else { return false };
        let Ok(source) = std::fs::read_to_string(&path) else { return false };
        self.flush();
        self.open = Some(Open {
            doc,
            path,
            saved: source.clone(),
            last: source.clone(),
            page: Page::new(source),
            changed_at: 0.0,
        });
        true
    }

    fn flush(&mut self) {
        if let Some(o) = &mut self.open {
            o.page.commit();
            o.save();
        }
    }

    /// Another screen is up: what was written goes to the file.
    pub fn leave(&mut self) {
        self.flush();
        self.open = None;
        self.as_pages = None;
    }
}

const LINK: u32 = 0x2E9BFF;

/// Words of several styles, wrapped. Returns the link tapped.
fn rich(
    ui: &mut Ui,
    spans: &[Span],
    base: TextStyle,
    indent: f32,
    width: f32,
    ink: Color,
    align: Align,
) -> Option<String> {
    let line_h = (base.size * 1.55).round();
    // (x, row, span, layout, advance)
    let mut frags = Vec::new();
    let mut widths = vec![0.0f32];
    let mut x = 0.0f32;
    let mut row = 0usize;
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
                widths.push(0.0);
                x = 0.0;
            }
            for word in piece.split_inclusive(' ') {
                let mut rest = word;
                while !rest.is_empty() {
                    let mut cut = rest.len();
                    let mut layout = ui.layout_text(rest, &style);
                    let mut adv = layout.caret(rest.len()).0;
                    if x > 0.0 && x + adv > width + 0.5 && !rest.trim().is_empty() {
                        row += 1;
                        widths.push(0.0);
                        x = 0.0;
                    }
                    if x == 0.0 && adv > width + 0.5 {
                        // Wider than a line: broken where it must.
                        cut = 0;
                        for (ci, c) in rest.char_indices() {
                            let to = ci + c.len_utf8();
                            if cut > 0 && ui.layout_text(&rest[..to], &style).caret(to).0 > width {
                                break;
                            }
                            cut = to;
                        }
                        layout = ui.layout_text(&rest[..cut], &style);
                        adv = layout.caret(cut).0;
                    }
                    frags.push((x, row, si, layout, adv));
                    x += adv;
                    widths[row] = x;
                    rest = &rest[cut..];
                }
            }
        }
    }
    let mut rect = ui.allocate(vec2(width + indent, line_h * (row + 1) as f32));
    rect.min.x += indent;
    let mut tapped = None;
    for (n, (x, row, si, layout, adv)) in frags.iter().enumerate() {
        let span = &spans[*si];
        let shift = match align {
            Align::Center => (width - widths[*row]).max(0.0) * 0.5,
            Align::Right => (width - widths[*row]).max(0.0),
            _ => 0.0,
        };
        let at = rect.min + vec2(*x + shift, *row as f32 * line_h + (line_h - layout.size.y) * 0.5);
        let color = if span.link.is_none() {
            ink
        } else if crate::kit::clean::on(ui.ctx) {
            crate::kit::tone::Tone::Paper.card(ui.ctx.theme.dark).accent
        } else {
            Color::hex(LINK)
        };
        if span.code {
            let back = Rect::from_min_size(at, vec2(*adv, layout.size.y));
            ui.painter().fill(back, 4.0, ink.fade(0.10));
        }
        ui.painter().text(at, layout, color);
        if span.strike {
            let y = at.y + layout.size.y * 0.55;
            ui.painter().line(vec2(at.x, y), vec2(at.x + adv, y), 1.3, color);
        }
        if let Some(url) = &span.link {
            let y = at.y + layout.size.y - 1.0;
            ui.painter().line(vec2(at.x, y), vec2(at.x + adv, y), 1.0, color);
            let hit = Rect::from_min_size(vec2(at.x, rect.min.y + *row as f32 * line_h), vec2(*adv, line_h));
            if ui.interact(ui.make_id(("md link", n)), hit, Sense::Click).clicked {
                tapped = Some(url.clone());
            }
        }
    }
    tapped
}

fn heading_size(level: u8, body: f32) -> f32 {
    body + match level {
        1 => 11.0,
        2 => 6.0,
        3 => 3.0,
        _ => 1.0,
    }
}

/// The picture at `path`, decoded once: none when it can't be read.
fn picture(ctx: &mut Context, path: &Path) -> Option<(ImageId, f32)> {
    let key = Id::new(("md picture", path));
    let cached: Option<Option<(ImageId, f32)>> = ctx.get(key);
    cached.unwrap_or_else(|| {
        let made = image::open(path).ok().map(|img| {
            let img = img.thumbnail(1080, 1080).to_rgba8();
            let (w, h) = img.dimensions();
            (ctx.add_image(w, h, img.into_raw()), w as f32 / h.max(1) as f32)
        });
        ctx.set(key, Some(made));
        made
    })
}

/// What a tap in a block asked for.
enum Tap {
    Write(usize),
    Tick(usize),
    Link(String),
}

/// One block, read.
fn block(ui: &mut Ui, i: usize, b: &Block, folder: &Path, ink: Color, taps: &mut Vec<Tap>) {
    let body = ui.ctx.theme.body_size + 1.0;
    let indent = 22.0 * b.depth as f32;
    let full = ui.available_width();
    // Behind the links and the tick: a tap anywhere else writes the block.
    let top = ui.allocate(vec2(full, 0.0));
    let height_key = ui.make_id(("md height", i));
    let height: f32 = ui.ctx.get(height_key);
    let area = Rect::from_min_size(top.min, vec2(full, height));
    if ui.interact(ui.make_id(("md block", i)), area, Sense::Click).clicked {
        taps.push(Tap::Write(i));
    }
    let width = (full - indent).max(40.0);
    let mut link = None;
    match b.kind {
        Kind::Heading => {
            let style = TextStyle::new(heading_size(b.level, body)).weight(Weight::Bold);
            link = rich(ui, &b.spans, style, 0.0, full, ink, Align::Left);
        }
        Kind::Paragraph => {
            link = rich(ui, &b.spans, TextStyle::new(body), indent, width, ink, Align::Left);
        }
        Kind::Item => {
            ui.horizontal(|ui| {
                ui.spacing = 8.0;
                ui.allocate(vec2(indent, 1.0));
                match (b.checked, b.number) {
                    (Some(done), _) => {
                        let mut v = done;
                        if ui.checkbox(&mut v, "").changed {
                            taps.push(Tap::Tick(i));
                        }
                    }
                    (None, number) => {
                        let mark = number.map_or("\u{2022}".to_string(), |n| format!("{n}."));
                        let spans = [Span { text: mark, ..Span::default() }];
                        rich(ui, &spans, TextStyle::new(body), 0.0, 24.0, ink, Align::Right);
                    }
                }
                let ink = if b.checked == Some(true) { ink.fade(0.5) } else { ink };
                let mut spans = b.spans.clone();
                if b.checked == Some(true) {
                    spans.iter_mut().for_each(|s| s.strike = true);
                }
                let w = ui.available_width();
                link = rich(ui, &spans, TextStyle::new(body), 0.0, w, ink, Align::Left);
            });
        }
        Kind::Quote => {
            let top = ui.allocate(vec2(full, 0.0)).min;
            link = rich(ui, &b.spans, TextStyle::new(body), indent + 14.0, width - 14.0, ink.fade(0.8), Align::Left);
            let end = ui.allocate(vec2(full, 0.0)).min;
            let h = (end.y - top.y - ui.spacing).max(8.0);
            let bar = Rect::from_min_size(top + vec2(indent, ui.spacing), vec2(3.0, h - ui.spacing));
            ui.painter().fill(bar, 1.5, ink.fade(0.35));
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
                let line = cells
                    .iter()
                    .map(|c| {
                        let style = TextStyle::new(body - 2.0).wrap(col - 12.0);
                        ui.layout_text(&md_file::words(&c.spans), &style).size.y
                    })
                    .fold(0.0f32, f32::max);
                let rect = ui.allocate(vec2(full, line + 12.0));
                for c in cells {
                    let mut style = TextStyle::new(body - 2.0).wrap(col - 12.0);
                    if c.header {
                        style = style.weight(Weight::Bold);
                    }
                    let layout = ui.layout_text(&md_file::words(&c.spans), &style);
                    let free = (col - 12.0 - layout.size.x).max(0.0);
                    let shift = match b.aligns.get(c.col) {
                        Some(Align::Center) => free * 0.5,
                        Some(Align::Right) => free,
                        _ => 0.0,
                    };
                    let at = rect.min + vec2(indent + col * c.col as f32 + 6.0 + shift, 6.0);
                    ui.painter().text(at, &layout, ink);
                }
                let y = rect.max.y;
                ui.painter().line(vec2(rect.min.x + indent, y), vec2(rect.max.x, y), 1.0, ink.fade(0.2));
            }
        }
        Kind::Image => {
            let shown = (!b.src.contains("://")).then(|| picture(ui.ctx, &folder.join(&b.src))).flatten();
            match shown {
                Some((img, ratio)) => {
                    let h = (width / ratio.max(0.05)).min(420.0);
                    let rect = ui.allocate(vec2(full, h));
                    let w = (h * ratio).min(width);
                    let at = Rect::from_min_size(rect.min + vec2(indent, 0.0), vec2(w, w / ratio.max(0.05)));
                    ui.painter().image(at, 16.0, img, rust_glass::rect(0.0, 0.0, 1.0, 1.0), Color::WHITE);
                }
                None => {
                    let words = if b.alt.is_empty() { &b.src } else { &b.alt };
                    let spans = [Span { text: words.clone(), italic: true, ..Span::default() }];
                    rich(ui, &spans, TextStyle::new(body), indent, width, ink.fade(0.6), Align::Left);
                }
            }
        }
        Kind::Rule => {
            let rect = ui.allocate(vec2(full, 18.0));
            let y = rect.center().y;
            ui.painter().line(vec2(rect.min.x, y), vec2(rect.max.x, y), 1.0, ink.fade(0.3));
        }
    }
    let bottom = ui.allocate(vec2(full, 0.0));
    let now = bottom.min.y - top.min.y;
    if (now - height).abs() > 0.5 {
        ui.ctx.set(height_key, now);
        ui.ctx.request_repaint();
    }
    if let Some(url) = link {
        taps.retain(|t| !matches!(t, Tap::Write(_)));
        taps.push(Tap::Link(url));
    }
}

/// The block under the pen, as Markdown.
fn writer(ui: &mut Ui, id: Id, page: &mut Page, ink: Color) {
    let kind = match page.writing {
        Some(Writing::Block(i)) => page.doc.blocks.get(i).map(|b| (i, b.kind, b.level)),
        _ => None,
    };
    let body = ui.ctx.theme.body_size + 1.0;
    let size = match kind {
        Some((_, Kind::Heading, level)) => heading_size(level, body),
        _ => body,
    };
    let code = matches!(kind, Some((_, Kind::Code | Kind::Raw | Kind::Table, _)));
    let head_size = ui.ctx.theme.title_size;
    let before = page.text.clone();
    let focus = std::mem::take(&mut page.focus);
    let style = if code { TextStyle::new(size - 2.0).mono() } else { TextStyle::new(size) };
    let mut field = Field::new(id, &mut page.text)
        .style(style)
        .newline()
        .ink(ink)
        .shaded(true)
        .focus(focus)
        .caret_at_end(focus);
    if !code {
        field = field.markdown(head_size);
    }
    let out = field.show(ui);
    if out.response.focused
        && let Some(c) = out.caret
        && (out.changed || focus)
    {
        editor::reveal(ui.ctx, c);
    }
    let Some((i, kind, _)) = kind else { return };
    if out.changed && matches!(kind, Kind::Item | Kind::Heading) {
        if let Some(at) = super::inserted_newline(&before, &page.text) {
            page.entered(i, at);
        }
    } else if out.backspace_empty && kind == Kind::Item {
        page.erase(i);
    }
}

/// What the bars ask for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ask {
    Back,
    More,
    Add,
    Share,
    Pages,
    Paragraph,
    Task,
    Heading,
}

/// The paper and its ink, as the plain text viewer's.
fn paper(dark: bool) -> (Color, Color) {
    if dark {
        (Color::rgb(0.118, 0.118, 0.133), Color::rgb(0.91, 0.91, 0.925))
    } else {
        (Color::WHITE, Color::rgb(0.106, 0.106, 0.122))
    }
}

pub fn show(state: &mut State, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data, doc: DocId) {
    let Some(open) = state.open.as_mut().filter(|o| o.doc == doc) else { return };
    let (title, date) = data
        .doc(doc)
        .map(|d| (d.title(), d.modified.date_time()))
        .unwrap_or_default();
    let folder = open.path.parent().map(Path::to_path_buf).unwrap_or_default();
    let field_id = Id::new(("md writer", doc));
    let writing = open.page.writing.is_some();
    let zone = state.bar_zone.filter(|_| writing).unwrap_or(Rect::NOTHING);
    field::keep_focus(ctx, field_id, zone);

    let m = Metrics::new(ctx, area);
    let screen = ctx.screen;
    let (paper_c, ink) = paper(ctx.theme.dark);
    let ground = ctx.layer(Id::new("markdown ground"), Order::Content);
    ctx.painter(ground, screen).fill(screen.expand(2.0), 0.0, paper_c);

    let mut taps = Vec::new();
    let page = &mut open.page;
    let pads = m.content_pads();
    // Over the keyboard the page keeps clear of the bar on it.
    let keyboard = (screen.max.y - ctx.usable_area().max.y).max(0.0);
    let pads = (pads.0, pads.1.max(keyboard + shell::GROUP_H + 24.0));
    let margin = ((screen.width() - 600.0) * 0.5).max(20.0);
    editor::page_in(ctx, screen, "markdown page", pads, margin, |ui| {
        // The file's name, unless the note opens with its own big title.
        let titled = page.doc.blocks.first().is_some_and(|b| b.kind == Kind::Heading && b.level == 1);
        if !titled {
            let size = ui.ctx.theme.title_size + 8.0;
            let style = TextStyle::new(size).weight(Weight::ExtraBold).wrap(ui.available_width());
            let l = ui.layout_text(&title, &style);
            let r = ui.allocate(l.size);
            ui.painter().text(r.min, &l, ink);
            ui.space(8.0);
        }
        let caption = TextStyle::new(ui.ctx.theme.caption_size + 1.0);
        let l = ui.layout_text(&format!("Markdown  \u{b7}  {date}"), &caption);
        let r = ui.allocate(l.size);
        ui.painter().text(r.min, &l, ink.fade(0.55));
        ui.space(14.0);

        let n = page.doc.blocks.len();
        for i in 0..n {
            if i >= page.doc.blocks.len() {
                break;
            }
            if page.writing == Some(Writing::Block(i)) {
                writer(ui, field_id, page, ink);
            } else {
                let b = page.doc.blocks[i].clone();
                block(ui, i, &b, &folder, ink, &mut taps);
            }
            if page.writing == Some(Writing::New(Some(i))) {
                writer(ui, field_id, page, ink);
            }
            ui.space(6.0);
        }
        if page.writing == Some(Writing::New(None)) {
            writer(ui, field_id, page, ink);
        }
        // The room under the last block: a tap starts a new paragraph there.
        let rest = ui.allocate(vec2(ui.available_width(), 220.0));
        if ui.interact(ui.make_id("md end"), rest, Sense::Click).clicked {
            page.write_new(None, "");
        }
        if page.doc.blocks.is_empty() && page.writing.is_none() {
            let size = ui.ctx.theme.body_size + 2.0;
            let hint = ui.layout_text(crate::i18n::tr("notes_body_hint"), &TextStyle::new(size));
            ui.painter().text(rest.min, &hint, ink.fade(0.55));
        }
    });

    for tap in taps {
        match tap {
            Tap::Write(i) => page.write(i),
            Tap::Tick(i) => {
                page.tick(i);
                ctx.haptic(Feel::Tap);
            }
            Tap::Link(url) => ctx.host_commands.push(rust_glass::context::HostCommand::OpenUrl(url)),
        }
        ctx.request_repaint();
    }

    let paragraph = match page.writing {
        Some(Writing::New(_)) => true,
        Some(Writing::Block(i)) => page.doc.blocks.get(i).is_some_and(Block::is_paragraph),
        None => false,
    };
    let writing = page.writing.is_some();
    let t = ctx.animate_bool(Id::new("md writing"), writing, Tuning::new(0.3, 0.9));
    let mut asked = None;

    // The top bar: Back, the name, More.
    shell::edge_bands(ctx, &m, 1.0, 0.0);
    let items = [
        Item::new(Ask::Back, "Back", Symbol::Glyph(Glyph::BackBar), Placement::Leading).back(),
        Item::new(Ask::More, "More", Symbol::More, Placement::Trailing).menu(230.0),
    ];
    let top = shell::Top { items: &items, title: &title, title_menu: None, content: 1.0, sidebar: 0.0, mode: None };
    let mut picked = None;
    let hit = shell::top_bar(ctx, &m, 1.0, &top, &mut state.swap, &mut |ui, _| {
        if ui.add(MenuItem::new(crate::i18n::tr("common_share")).icon(Icon::Share)).clicked() {
            picked = Some(Ask::Share);
        }
        if ui.add(MenuItem::new(crate::i18n::tr("md_open_as_pages")).icon(Icon::Grid)).clicked() {
            picked = Some(Ask::Pages);
        }
        picked.is_some()
    });
    asked = picked.or(hit).or(asked);

    // At rest: Add and Share in the foot's groups.
    if t < 0.999 {
        let foot = [
            Item::new(Ask::Add, "Add", Symbol::Icon(Icon::Plus), Placement::BottomLeading).menu(220.0),
            Item::new(Ask::Share, "Share", Symbol::Glyph(Glyph::ShareBox), Placement::BottomTrailing),
        ];
        let mut add = None;
        let out = shell::bottom_bar(ctx, &m, 1.0 - t, &foot, 0.0, 0.0, &mut |ui, _| {
            for (label, icon, ask) in [
                ("Paragraph", Icon::Pencil, Ask::Paragraph),
                ("Task", Icon::Check, Ask::Task),
                (crate::i18n::tr("word_heading"), Icon::Hash, Ask::Heading),
            ] {
                if ui.add(MenuItem::new(label).icon(icon)).clicked() {
                    add = Some(ask);
                }
            }
            add.is_some()
        });
        asked = add.or(out.hit).or(asked);
    }

    // While writing: the format bar, over the keyboard.
    state.bar_zone = None;
    let mut done = false;
    if t > 0.002 {
        let letter = |text, bold, italic| Face::Letter { text, bold, italic };
        let mut keys = vec![
            BarItem::Tool { face: Face::Icon(Icon::Check), label: crate::i18n::tr("common_done"), on: false },
            BarItem::Divider,
            BarItem::Tool { face: letter("B", true, false), label: crate::i18n::tr("word_bold"), on: false },
            BarItem::Tool { face: letter("I", false, true), label: crate::i18n::tr("word_italic"), on: false },
            BarItem::Tool { face: letter("<>", false, false), label: crate::i18n::tr("md_code"), on: false },
        ];
        if paragraph {
            keys.push(BarItem::Tool {
                face: letter("H", true, false),
                label: crate::i18n::tr("word_heading"),
                on: false,
            });
        }
        let base = (m.bottom + bar::BAR_GAP).min(ctx.usable_area().max.y);
        let foot = Rect { min: area.min, max: vec2(area.max.x, base) };
        let out = bar::sub_bar_sized(ctx, foot, Id::new("md format bar"), &keys, t, shell::GROUP_H);
        state.bar_zone = Some(out.rect.expand(6.0));
        match out.tapped.filter(|_| writing) {
            Some(0) => done = true,
            Some(k @ 2..=4) => {
                let mark = ["**", "*", "`"][k - 2];
                field::apply(ctx, field_id, &mut page.text, |t, s| md_file::wrap_with(t, s, mark));
                page.focus = true;
            }
            Some(5) => {
                field::apply(ctx, field_id, &mut page.text, |t, s| md_file::start_with(t, s, "# "));
                page.focus = true;
            }
            _ => {}
        }
    }
    if done {
        page.commit();
        ctx.set_focus(None);
    }
    let (mut back, mut share, mut pages) = (false, false, false);
    match asked {
        Some(Ask::Back) => back = true,
        Some(Ask::Share) => share = true,
        Some(Ask::Pages) => pages = true,
        Some(Ask::Paragraph) => page.write_new(None, ""),
        Some(Ask::Task) => page.add_task(),
        Some(Ask::Heading) => page.write_new(None, "## "),
        _ => {}
    }

    // Back puts the pen down first, then leaves.
    if ctx.input.key(Key::Escape) && nav.can_back() {
        ctx.input.take_key(Key::Escape);
        if page.writing.is_some() {
            page.commit();
            ctx.set_focus(None);
        } else {
            back = true;
        }
    }
    if share || pages || back {
        page.commit();
        ctx.set_focus(None);
    }

    // Saved as you go, a moment after the last change.
    if open.page.doc.source != open.last {
        open.last.clone_from(&open.page.doc.source);
        open.changed_at = ctx.time;
    }
    if open.page.doc.source != open.saved {
        let wait = 0.7 - (ctx.time - open.changed_at);
        if wait <= 0.0 || share || pages || back {
            if open.save() {
                crate::host::save_back(ctx, &open.path);
            } else {
                open.changed_at = ctx.time;
                ctx.toast(Some(Icon::Info), "Couldn't save the file.");
            }
        } else {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait));
        }
    }
    if share {
        let path = open.path.clone();
        crate::host::share(ctx, &path, "text/markdown", "");
    }
    if pages {
        state.as_pages = Some(doc);
        state.open = None;
        ctx.request_repaint();
    }
    if back && nav.can_back() {
        nav.back();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(s: &str) -> Page {
        Page::new(s.to_string())
    }

    #[test]
    fn writing_a_block_and_ticking_another() {
        let mut p = page("Hello\n\n- [ ] a\n");
        p.write(0);
        p.text = "One\n\nTwo".into();
        // The tick was drawn at block 1; the paragraph became two.
        p.tick(1);
        assert_eq!(p.doc.source, "One\n\nTwo\n\n- [x] a\n");
    }

    #[test]
    fn enter_in_an_item_makes_the_next_one() {
        let mut p = page("- [ ] ab\n");
        p.write(0);
        p.text = "a\nb".into();
        p.entered(0, 1);
        assert_eq!(p.doc.source, "- [ ] a\n- [ ] b\n");
        assert_eq!(p.writing, Some(Writing::Block(1)));
        p.erase(1);
        assert_eq!(p.writing, Some(Writing::Block(0)));
    }

    #[test]
    fn a_task_is_added_and_an_empty_heading_is_not() {
        let mut p = page("Hi\n");
        p.add_task();
        assert_eq!(p.doc.source, "Hi\n\n- [ ] \n");
        p.add_task();
        assert_eq!(p.doc.blocks.iter().filter(|b| b.checked.is_some()).count(), 2);
        p.write_new(None, "## ");
        let before = p.doc.source.clone();
        p.commit();
        assert_eq!(p.doc.source, before);
    }
}
