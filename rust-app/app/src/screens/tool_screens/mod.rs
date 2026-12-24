//! The tool screens: Compress, Encryption, Export, Create PDF (with Text to
//! PDF), Combine, Crop and the Scan review. Each does what its Kotlin screen
//! does with made up work: a panel with progress, then a toast, and no file
//! is written.

mod combine;
mod common;
mod compress;
mod create;
mod crop;
mod encryption;
mod export;
mod frame;
mod glyph_button;
mod job;
mod ocr;
mod password;
mod scan;
mod split;
mod swap;

use rust_glass::prelude::*;

use crate::mock::Data;
use crate::shell::{Nav, Route, ToolKind};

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
        *state = State::default();
    }
    state.last_frame = ctx.frame;
    let State { job, compress, encryption, export, create, combine, crop, ocr, scan, split, .. } = state;
    match kind {
        ToolKind::Compress => compress::show(compress, job, ctx, area, nav, data),
        ToolKind::Protect | ToolKind::Unlock => encryption::show(encryption, job, ctx, area, nav, data),
        ToolKind::Export | ToolKind::Convert | ToolKind::PdfToImages => {
            export::show(export, job, ctx, area, nav, data)
        }
        ToolKind::Create | ToolKind::ImagesToPdf => create::show(create, job, ctx, area, nav, data, false),
        ToolKind::TextToPdf => create::show(create, job, ctx, area, nav, data, true),
        ToolKind::Merge => combine::show(combine, job, ctx, area, nav, data),
        ToolKind::Crop => crop::show(crop, job, ctx, area, nav, data),
        ToolKind::Ocr => ocr::show(ocr, job, ctx, area, nav, data),
        ToolKind::Split => split::show(split, job, ctx, area, nav, data),
        ToolKind::Scan => scan::show(scan, job, ctx, area, nav, data),
        other => super::placeholder(ctx, area, nav, Route::ToolScreen(other)),
    }
}

#[cfg(test)]
mod captures;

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
