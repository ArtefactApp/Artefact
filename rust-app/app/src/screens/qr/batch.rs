//! The library's batch tab: a CSV of `label,url` rows becomes a ZIP of PNG
//! pictures or PDF contact sheets (12 codes a page), each code captioned with
//! its label and checked to read. The Kotlin app's `QrBatch.kt`.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use rust_glass::prelude::*;

use super::art::{Art, Style, artwork};
use super::editor::{deliver, share_dir};
use super::export::{self, Row};
use crate::kit::chips;
use crate::mock::Data;

type Done = Arc<Mutex<Option<Result<PathBuf, &'static str>>>>;

#[derive(Default)]
pub struct Batch {
    csv: String,
    sheets: bool,
    /// The design in `data.qr_designs` to wear, if any.
    design: Option<usize>,
    error: Option<&'static str>,
    running: Option<(Done, Arc<AtomicUsize>, usize)>,
    #[cfg(not(target_os = "android"))]
    file: Arc<Mutex<Option<String>>>,
}

/// Makes the files: the codes at 512 px, captioned, each checked.
fn run(rows: Vec<Row>, style: Style, sheets: bool, dir: PathBuf, count: Arc<AtomicUsize>) -> Result<PathBuf, &'static str> {
    const FAIL: &str = "A code in the list would not read. Try another design.";
    let mut arts: Vec<(String, Art)> = Vec::new();
    for row in &rows {
        let s = Style { caption: row.label.clone(), ..style.clone() };
        let art = artwork(&row.url, &s, 512).filter(|a| a.reads_as(&row.url)).ok_or(FAIL)?;
        arts.push((row.label.clone(), art));
        count.fetch_add(1, Ordering::Relaxed);
    }
    let (name, bytes) = if sheets {
        let pages: Vec<Vec<(&Art, [f32; 4])>> = arts
            .chunks(export::PER_SHEET)
            .map(|c| c.iter().enumerate().map(|(i, (_, a))| (a, export::sheet_slot(i, a))).collect())
            .collect();
        ("qr-labels.pdf", export::pdf(&pages).ok_or(FAIL)?)
    } else {
        let files: Option<Vec<(String, Vec<u8>)>> = arts
            .iter()
            .enumerate()
            .map(|(i, (label, a))| Some((format!("{}-{}.png", i + 1, export::safe_name(label)), a.png()?)))
            .collect();
        ("qr-images.zip", export::zip(&files.ok_or(FAIL)?))
    };
    let file = dir.join(name);
    std::fs::write(&file, bytes).map_err(|_| "Couldn\u{2019}t save the file.")?;
    Ok(file)
}

pub fn show(b: &mut Batch, ui: &mut Ui, data: &mut Data) {
    let w = ui.available_width();
    let soft = ui.surface.secondary_color();
    ui.styled_text(
        "Make many codes at once from a CSV with label,url rows and a header line (up to 300 rows). Each code is captioned with its label.",
        TextStyle::new(13.0).wrap(w),
        soft,
    );
    #[cfg(not(target_os = "android"))]
    if let Some(text) = b.file.lock().unwrap_or_else(|e| e.into_inner()).take() {
        b.csv = text;
    }
    ui.spacing = 8.0;
    ui.horizontal(|ui| {
        if chips::add(ui, ui.make_id("qr batch zip"), "ZIP of images", !b.sheets, false).clicked {
            b.sheets = false;
        }
        if chips::add(ui, ui.make_id("qr batch sheet"), "PDF sheets", b.sheets, false).clicked {
            b.sheets = true;
        }
    });
    if !data.qr_designs.is_empty() {
        ui.horizontal(|ui| {
            if chips::add(ui, ui.make_id("qr batch plain"), "Default style", b.design.is_none(), false).clicked {
                b.design = None;
            }
            for (i, (name, _)) in data.qr_designs.iter().enumerate().take(4) {
                if chips::add(ui, ui.make_id(("qr batch design", i)), name, b.design == Some(i), false).clicked {
                    b.design = Some(i);
                }
            }
        });
    }
    ui.add(TextEdit::new(&mut b.csv).hint("label,url").rows(6).width(w));
    #[cfg(not(target_os = "android"))]
    if ui.add(Button::new("Import a CSV file").icon(Icon::Download).width(w)).clicked {
        let (slot, waker) = (b.file.clone(), ui.ctx.waker());
        std::thread::spawn(move || {
            if let Some(p) = rfd::FileDialog::new().add_filter("CSV", &["csv", "txt"]).pick_file()
                && let Ok(meta) = std::fs::metadata(&p)
                && meta.len() <= export::MAX_BYTES as u64
                && let Ok(text) = std::fs::read_to_string(p)
            {
                *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(text);
            }
            if let Some(w) = waker {
                w.wake();
            }
        });
    }
    if let Some(e) = b.error {
        ui.styled_text(e, TextStyle::new(13.0), Color::ORANGE);
    }
    // A run in flight.
    if let Some((done, count, total)) = &b.running {
        let l = format!("Making codes\u{2026} {} of {total}", count.load(Ordering::Relaxed));
        ui.secondary(&l);
        let result = done.lock().unwrap_or_else(|e| e.into_inner()).take();
        match result {
            Some(Ok(file)) => {
                b.running = None;
                b.error = None;
                ui.ctx.haptic(Feel::Confirm);
                deliver(ui.ctx, &file, if b.sheets { "application/pdf" } else { "application/zip" });
            }
            Some(Err(e)) => {
                b.running = None;
                b.error = Some(e);
                ui.ctx.haptic(Feel::Reject);
            }
            None => ui.ctx.request_repaint_after(std::time::Duration::from_millis(100)),
        }
        return;
    }
    let ready = !b.csv.trim().is_empty();
    if ui.add_enabled(ready, |ui| ui.add(Button::new("Make the codes").prominent().width(w))).clicked {
        match export::csv_rows(&b.csv) {
            Err(e) => {
                b.error = Some(e);
                ui.ctx.haptic(Feel::Reject);
            }
            Ok(rows) => {
                b.error = None;
                let style = b.design.and_then(|i| data.qr_designs.get(i)).map(|d| d.1.clone()).unwrap_or_default();
                let mut style = style;
                style.hydrate();
                let (done, count) = (Done::default(), Arc::new(AtomicUsize::new(0)));
                let total = rows.len();
                let (d2, c2, dir, sheets) = (done.clone(), count.clone(), share_dir(data), b.sheets);
                let waker = ui.ctx.waker();
                std::thread::spawn(move || {
                    let r = run(rows, style, sheets, dir, c2);
                    *d2.lock().unwrap_or_else(|e| e.into_inner()) = Some(r);
                    if let Some(w) = waker {
                        w.wake();
                    }
                });
                b.running = Some((done, count, total));
            }
        }
    }
}
