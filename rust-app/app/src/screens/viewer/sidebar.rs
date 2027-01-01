//! The viewer's thumbnail sidebar ([`crate::kit::thumb_sidebar`]): its
//! pictures, asked of the backend for the pages on screen only; the page menu
//! (Select Pages for the full grid, then rotate, crop, insert, extract and
//! delete, as section 5.1 of the study maps them); and the page edits it
//! asks for, each answered by a toast with Undo.

use std::path::PathBuf;

use rust_glass::prelude::*;

use crate::backend::{PageOp, Ticket};
use crate::kit::thumb_sidebar::{MenuRow, Out, Sidebar, View};
use crate::mock::{Data, DocId};
use crate::screens::pages::{self, icons::Glyph as PageGlyph, thumbs::Thumbs};
use crate::shell::{Nav, Route, ToolKind};

/// The file picker's answer for Insert from File.
const INSERT_PICK: &str = "viewer-insert";
/// Pages asked for above and below the ones on screen.
const MARGIN: usize = 3;

/// A row of the page menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageAct {
    Select,
    RotateLeft,
    RotateRight,
    Crop,
    InsertBlank,
    InsertFile,
    InsertScan,
    Extract,
    Delete,
}

/// An edit running in the backend.
enum Job {
    Rotate,
    Delete,
    Move { from: usize, to: usize },
    Insert { at: usize, pages: usize },
    Extract(PathBuf),
}

/// What the viewer is to do for the sidebar.
pub enum Ask {
    Go(usize),
}

#[derive(Default)]
pub struct Thumbnails {
    pub bar: Sidebar,
    pictures: Thumbs,
    posted_at: f64,
    job: Option<(Ticket, Job)>,
    insert_at: Option<usize>,
    was_current: bool,
    held: bool,
}

/// What the document lets the menu offer.
pub struct Allowed {
    pub edit: bool,
    pub pages: usize,
    /// Reading: the thumbnails only, with nothing to change the pages.
    pub viewing: bool,
}

impl Thumbnails {
    /// Lets go of the pictures (another document, or the column is gone).
    pub fn release(&mut self, ctx: &mut Context) {
        self.pictures.clear(ctx);
        self.held = false;
    }

    /// Draws the column at the leading edge of `screen` and does what was
    /// asked of it. `below` is the top bar's lower edge, `foot` the room the
    /// navigation bar keeps.
    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        ctx: &mut Context,
        nav: &mut Nav,
        data: &mut Data,
        doc: DocId,
        screen: Rect,
        (below, foot): (f32, f32),
        sizes: &[Vec2],
        generation: u64,
        current: usize,
        allowed: Allowed,
        title: &str,
    ) -> Vec<Ask> {
        let mut asks = Vec::new();
        self.finish(ctx, data, doc, sizes.len(), current, &mut asks);
        self.take_files(ctx, data, doc);
        let here = nav.current() == Route::Viewer(doc);
        if here && !self.was_current {
            self.pictures.forget_posted();
        }
        self.was_current = here;
        if self.bar.progress() <= 0.001 && !self.bar.is_open() {
            if self.held {
                self.release(ctx);
            }
            return asks;
        }

        let edit = allowed.edit && !allowed.viewing;
        let select = [MenuRow { action: PageAct::Select, label: "Select Pages", short: "Select", art: Icon::Check.into(), destructive: false }];
        let turn = [
            MenuRow { action: PageAct::RotateLeft, label: "Rotate Left", short: "Left", art: PageGlyph::RotateLeft.into(), destructive: false },
            MenuRow { action: PageAct::RotateRight, label: "Rotate Right", short: "Right", art: PageGlyph::RotateRight.into(), destructive: false },
            MenuRow { action: PageAct::Crop, label: "Crop Page", short: "Crop", art: PageGlyph::Crop.into(), destructive: false },
        ];
        let insert = [
            MenuRow { action: PageAct::InsertBlank, label: "Insert Blank Page", short: "Blank", art: PageGlyph::FilePlus.into(), destructive: false },
            MenuRow { action: PageAct::InsertFile, label: "Insert from File\u{2026}", short: "File", art: Icon::Folder.into(), destructive: false },
            MenuRow { action: PageAct::InsertScan, label: "Insert from Scan\u{2026}", short: "Scan", art: PageGlyph::ScanText.into(), destructive: false },
            MenuRow { action: PageAct::Extract, label: "Extract Page", short: "Extract", art: PageGlyph::FileOut.into(), destructive: false },
        ];
        let delete = [MenuRow { action: PageAct::Delete, label: "Delete Page", short: "Delete", art: Icon::Trash.into(), destructive: true }];
        let mut groups: Vec<&[MenuRow<PageAct>]> = Vec::with_capacity(4);
        if edit {
            groups.extend([&select[..], &turn[..], &insert[..]]);
            if allowed.pages > 1 {
                groups.push(&delete[..]);
            }
        } else if !allowed.viewing {
            groups.push(&insert[3..]);
        }
        let view = View {
            sizes,
            generation,
            current,
            can_move: edit && self.job.is_none() && sizes.len() > 1,
            below,
            foot,
            menu: &groups,
        };
        let pictures = &self.pictures;
        let outs = self.bar.show(ctx, screen, &view, &|c, s| pictures.picture(c, s as u32).map(|p| (p.0, p.1)));

        // Pictures for the pages on screen, never while an edit runs: the
        // column then shows the document ahead of the backend.
        if here && self.job.is_none() && !self.bar.busy(ctx) {
            for (key, image) in data.backend.take_thumbnails(doc) {
                self.pictures.ingest(ctx, key, image);
            }
            if self.pictures.waiting > 0 && ctx.time - self.posted_at > 0.6 {
                self.pictures.forget_posted();
                self.posted_at = ctx.time;
            }
            let px = Sidebar::picture_px(ctx);
            let visible = self.bar.visible();
            let n = sizes.len();
            self.pictures.want(ctx, data.backend.as_mut(), doc, generation, n, visible, MARGIN, px);
            self.held = true;
            if self.pictures.waiting > 0 {
                ctx.request_repaint_after(std::time::Duration::from_millis(60));
            }
        }
        if self.pictures.fading(ctx) {
            ctx.request_repaint();
        }

        for o in outs {
            match o {
                Out::Go(p) => asks.push(Ask::Go(p)),
                Out::Moved { from, to } => {
                    let ticket = data.backend.page_op(doc, PageOp::Move { from: from as u32, to: to as u32 });
                    self.pictures.follow(ctx, |i| Some(remap(i as usize, from, to) as u32));
                    self.job = Some((ticket, Job::Move { from, to }));
                }
                Out::Menu(p, a) => self.act(ctx, nav, data, doc, p, a, sizes.len(), generation, title),
            }
        }
        asks
    }

    #[allow(clippy::too_many_arguments)]
    fn act(
        &mut self,
        ctx: &mut Context,
        nav: &mut Nav,
        data: &mut Data,
        doc: DocId,
        page: usize,
        a: PageAct,
        count: usize,
        generation: u64,
        title: &str,
    ) {
        let busy = self.job.is_some();
        let edits = matches!(
            a,
            PageAct::RotateLeft | PageAct::RotateRight | PageAct::InsertBlank | PageAct::Delete | PageAct::Extract
        );
        if busy && edits {
            ctx.haptic(Feel::Reject);
            return;
        }
        let p = page as u32;
        match a {
            PageAct::Select => {
                pages::request(doc, page, pages::Mode::Organizing);
                nav.push(Route::Pages(doc));
            }
            PageAct::RotateLeft | PageAct::RotateRight => {
                let degrees = if a == PageAct::RotateLeft { -90 } else { 90 };
                let ticket = data.backend.page_op(doc, PageOp::Rotate { pages: vec![p], degrees });
                // Its picture is wrong now; its paper waits for the new one.
                self.pictures.follow(ctx, |i| (i != p).then_some(i));
                self.job = Some((ticket, Job::Rotate));
            }
            PageAct::Crop => {
                data.tool_doc = Some(doc);
                data.tool_page = Some(p);
                nav.push(Route::ToolScreen(ToolKind::Crop));
            }
            PageAct::InsertBlank => {
                let ticket = data.backend.page_op(doc, PageOp::InsertBlank { at: p + 1 });
                self.job = Some((ticket, Job::Insert { at: page + 1, pages: count }));
            }
            PageAct::InsertFile => {
                self.insert_at = Some(page + 1);
                crate::host::pick_files(ctx, INSERT_PICK, &["application/pdf"], false);
            }
            PageAct::InsertScan => {
                pages::request_scan(doc, page + 1);
                nav.push(Route::ToolScreen(ToolKind::Scan));
            }
            PageAct::Extract => {
                let dir = pages::share_dir(data.data_dir.as_deref());
                let _ = std::fs::create_dir_all(&dir);
                let out = dir.join(format!("Page {} from {}.pdf", page + 1, title));
                let ticket = data.backend.page_op(doc, PageOp::Extract { pages: vec![p], out: out.clone() });
                self.job = Some((ticket, Job::Extract(out)));
            }
            PageAct::Delete => {
                if count < 2 {
                    return;
                }
                let ticket = data.backend.page_op(doc, PageOp::Delete { pages: vec![p] });
                self.pictures.follow(ctx, |i| match i.cmp(&p) {
                    std::cmp::Ordering::Less => Some(i),
                    std::cmp::Ordering::Equal => None,
                    std::cmp::Ordering::Greater => Some(i - 1),
                });
                self.bar.removed(page, generation);
                self.job = Some((ticket, Job::Delete));
            }
        }
    }

    /// A file picked for Insert from File, or a scan back from Scan.
    fn take_files(&mut self, ctx: &mut Context, data: &mut Data, doc: DocId) {
        if self.job.is_some() {
            return;
        }
        let picked = crate::host::take_files(INSERT_PICK).and_then(|f| f.into_iter().next());
        let file = match (picked, self.insert_at) {
            (Some(path), Some(at)) => Some((path, at)),
            _ => pages::take_queued(doc),
        };
        if let Some((path, at)) = file {
            self.insert_at = None;
            let count = data.backend.info(doc).ready().map_or(0, |i| i.pages.len());
            let ticket = data.backend.page_op(doc, PageOp::InsertFile { path, at: at as u32 });
            self.job = Some((ticket, Job::Insert { at, pages: count }));
            ctx.request_repaint();
        }
    }

    /// An edit came back: its toast, and the page the viewer follows.
    fn finish(&mut self, ctx: &mut Context, data: &mut Data, doc: DocId, count: usize, current: usize, asks: &mut Vec<Ask>) {
        let Some((ticket, _)) = &self.job else { return };
        let Some(result) = data.backend.take_done(*ticket) else {
            ctx.request_repaint_after(std::time::Duration::from_millis(30));
            return;
        };
        let Some((_, job)) = self.job.take() else { return };
        let undo = |ctx: &mut Context, icon: Icon, text: String| {
            ctx.toast_with_action(Some(icon), text, "Undo", super::UNDO_TOAST);
        };
        match (result, job) {
            (Ok(_), Job::Rotate) => undo(ctx, Icon::Check, "Page rotated".into()),
            (Ok(_), Job::Delete) => undo(ctx, Icon::Trash, "Page deleted".into()),
            (Ok(_), Job::Move { from, to }) => {
                undo(ctx, Icon::Check, format!("Page {} moved to {}", from + 1, to + 1));
                // The page being read stays in view where it went.
                let now = remap(current, from, to);
                if now != current {
                    asks.push(Ask::Go(now));
                }
            }
            (Ok(_), Job::Insert { at, pages }) => {
                let added = count.saturating_sub(pages).max(1);
                self.pictures.follow(ctx, |i| Some(if i as usize >= at { i + added as u32 } else { i }));
                let text = if added == 1 { "Page added".to_string() } else { format!("{added} pages added") };
                undo(ctx, Icon::Check, text);
            }
            (Ok(_), Job::Extract(out)) => {
                let name = out.file_name().map_or_else(String::new, |f| f.to_string_lossy().into_owned());
                crate::host::hand_file(ctx, data.data_dir.as_deref(), &out, &name, crate::host::Hand::Downloads);
            }
            (Err(e), _) => {
                ctx.toast(Some(Icon::Warning), e.to_string());
                self.pictures.forget_posted();
            }
        }
        let _ = doc;
    }
}

/// Where page `i` goes when page `from` is moved to `to`.
fn remap(i: usize, from: usize, to: usize) -> usize {
    if i == from {
        to
    } else if from < to && i > from && i <= to {
        i - 1
    } else if to < from && i >= to && i < from {
        i + 1
    } else {
        i
    }
}
