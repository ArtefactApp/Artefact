//! The tool screens: Compress, Encryption, Export, Create PDF (with Text to
//! PDF), Combine, Split, Crop, Recognize text and the Scan review. Each does
//! what its Kotlin screen does, on the real engine through `data.backend`;
//! what a tool writes goes to Downloads and the library (see [`deliver`]).

pub mod combine;
mod common;
mod compress;
mod create;
mod crop;
mod deliver;
mod encryption;
mod export;
mod frame;
mod glyph_button;
mod job;
mod ocr;
mod pagepic;
mod password;
mod scan;
pub use scan::waiting as scan_waiting;
mod split;
mod swap;
mod tabs;
mod unlock;

use rust_glass::prelude::*;

use crate::backend::{BackendError, Fetch};
use crate::mock::{Data, DocId, DocKind};
use crate::shell::{Nav, Route, ToolKind};

pub(crate) use deliver::poll as poll_delivered;
pub(crate) use deliver::{
    copy_later as deliver_copy_later, copy_later_as as deliver_copy_later_as, file as deliver_file, offer_open,
    out_dir as output_dir,
};
pub(crate) use job::free_path;
pub(crate) use create::from_photos as create_from_photos;

#[derive(Default)]
pub struct State {
    /// The frame this screen was last drawn in: a gap means it was left and
    /// is opened afresh.
    last_frame: u64,
    job: Option<job::Job>,
    compress: compress::State,
    encryption: encryption::State,
    export: export::State,
    create: create::State,
    combine: combine::State,
    crop: crop::State,
    ocr: ocr::State,
    scan: scan::State,
    split: split::State,
    unlock: unlock::State,
    /// The file the tool works on, settled when the screen opens.
    doc: Option<DocId>,
    /// The first page on the file card.
    pic: pagepic::Pic,
}

pub fn show(
    state: &mut State,
    kind: ToolKind,
    ctx: &mut Context,
    area: Rect,
    nav: &mut Nav,
    data: &mut Data,
) {
    // Opened again after it was left: nothing of the last visit stays.
    if ctx.frame > state.last_frame + 1 {
        state.pic.release(ctx);
        state.crop.release(ctx);
        *state = State::default();
    }
    state.last_frame = ctx.frame;
    if state.doc.is_none() {
        // The one picked for the tool, else the one whose viewer it was
        // asked from, else the newest PDF.
        let viewed = nav.stack().iter().rev().find_map(|r| match r {
            Route::Viewer(id) => Some(*id),
            _ => None,
        });
        state.doc = data.tool_doc.take().or(viewed).or_else(|| common::picked(data).map(|d| d.id));
    }

    // A tool on one PDF: its card, and its password first when it has one.
    let mut card = None;
    if matches!(
        kind,
        ToolKind::Compress
            | ToolKind::Protect
            | ToolKind::Unlock
            | ToolKind::Export
            | ToolKind::Convert
            | ToolKind::PdfToImages
            | ToolKind::Crop
            | ToolKind::Ocr
            | ToolKind::Split
    ) {
        let Some(doc) = state.doc.and_then(|id| data.doc(id)).cloned() else {
            super::placeholder(ctx, area, nav, Route::ToolScreen(kind));
            return;
        };
        if doc.kind != DocKind::Pdf {
            let what = if kind == ToolKind::Split { crate::i18n::tr("msg_split_pdf_only") } else { crate::i18n::tr("rs_tool_pdf_only") };
            ctx.toast(Some(Icon::Info), what);
            nav.back();
            return;
        }
        let info = data.backend.info(doc.id);
        state.pic.thumbnail(ctx, data, doc.id);
        let bytes = match &info {
            Fetch::Ready(i) if i.file_size > 0 => i.file_size,
            _ => common::bytes_of(data, &doc),
        };
        let shown = common::Card {
            title: doc.title(),
            size: common::size_text(((bytes + 512) / 1024).max(1) as u32),
            page: state.pic.get(ctx, (doc.id.0, 0, 0)),
        };
        if let Fetch::Failed(e @ (BackendError::NeedsPassword | BackendError::WrongPassword)) = &info {
            let wrong = *e == BackendError::WrongPassword;
            unlock::show(&mut state.unlock, ctx, area, nav, data, doc.id, kind.title(), &shown, wrong);
            return;
        }
        card = Some((doc, shown));
    }

    let State { job, compress, encryption, export, create, combine, crop, ocr, scan, split, doc, .. } = state;
    match (kind, card) {
        (ToolKind::Compress, Some((doc, card))) => {
            compress::show(compress, job, ctx, area, nav, data, &doc, &card)
        }
        (ToolKind::Protect | ToolKind::Unlock, Some((doc, card))) => {
            encryption::show(encryption, job, ctx, area, nav, data, &doc, &card)
        }
        (ToolKind::Export | ToolKind::Convert | ToolKind::PdfToImages, Some((doc, _))) => {
            export::show(export, job, ctx, area, nav, data, &doc)
        }
        (ToolKind::Crop, Some((doc, _))) => crop::show(crop, job, ctx, area, nav, data, &doc),
        (ToolKind::Ocr, Some((doc, card))) => ocr::show(ocr, job, ctx, area, nav, data, &doc, &card),
        (ToolKind::Split, Some((doc, card))) => split::show(split, job, ctx, area, nav, data, &doc, &card),
        (ToolKind::Create | ToolKind::ImagesToPdf, _) => {
            create::show(create, job, ctx, area, nav, data, false)
        }
        (ToolKind::TextToPdf, _) => create::show(create, job, ctx, area, nav, data, true),
        (ToolKind::Merge, _) => combine::show(combine, job, ctx, area, nav, data, *doc),
        (ToolKind::Scan, _) => scan::show(scan, job, ctx, area, nav, data),
        // Pages are organized, turned and pulled out on the Pages screen.
        (ToolKind::Organize | ToolKind::Rotate | ToolKind::Extract, _) => {
            if let Some(id) = *doc {
                nav.replace(Route::Pages(id));
            } else {
                super::placeholder(ctx, area, nav, Route::ToolScreen(kind));
            }
        }
        (other, _) => super::placeholder(ctx, area, nav, Route::ToolScreen(other)),
    }
}

/// Back to the document a tool changed: to its viewer under the tool, or the
/// viewer in the tool's place, so the change is there to see and save.
fn to_viewer(nav: &mut Nav, id: DocId) {
    let stack = nav.stack();
    if stack.len() >= 2 && stack[stack.len() - 2] == Route::Viewer(id) {
        nav.back();
    } else {
        nav.replace(Route::Viewer(id));
    }
}

#[cfg(test)]
mod captures;

impl State {
    /// The scan camera as a phone shows it, with `pages` pages taken: a drawn
    /// frame of a sheet on a desk (`--scenario scan-camera`).
    pub(crate) fn scan_camera_demo(&mut self, ctx: &mut Context, pages: usize) {
        self.scan.camera_demo(ctx, pages);
    }
}

#[cfg(test)]
impl State {
    /// Sets whether the PDF of the Encryption screen is protected.
    pub(crate) fn encryption_locked(&mut self, locked: bool) {
        self.encryption.locked = locked;
        self.encryption.tab = None;
    }

    /// The page the Scan screen is cropping.
    pub(crate) fn scan_cropping(&self) -> Option<usize> {
        self.scan.cropping()
    }

    /// The names of the files the Combine screen lists, in order.
    pub(crate) fn combine_names(&self) -> Vec<String> {
        self.combine.names()
    }

    /// How many files the Combine screen lists.
    pub(crate) fn combine_len(&self) -> usize {
        self.combine.len()
    }
}
