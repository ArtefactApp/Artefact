//! What's new: the Kotlin app's release notes (`whatsnew_*` strings) as a page
//! of sections, each change a row with its words under it.

use rust_glass::prelude::*;

use crate::i18n::{tr, trf};
use crate::kit::rows::{self, Row};
use crate::kit::text;

fn new() -> [(&'static str, &'static str, Icon); 11] {
    [
        (tr("whatsnew_f_qr"), tr("whatsnew_f_qr_body"), Icon::Grid),
        (tr("whatsnew_f_tabs"), tr("whatsnew_f_tabs_body"), Icon::Window),
        (tr("whatsnew_f_typed_sign"), tr("whatsnew_f_typed_sign_body"), Icon::Pencil),
        (tr("whatsnew_f_highlights"), tr("whatsnew_f_highlights_body"), Icon::Download),
        (tr("whatsnew_f_links"), tr("whatsnew_f_links_body"), Icon::Link),
        (tr("whatsnew_f_deleted"), tr("whatsnew_f_deleted_body"), Icon::Trash),
        (tr("whatsnew_f_saved_links"), tr("whatsnew_f_saved_links_body"), Icon::Link),
        (tr("whatsnew_f_archive"), tr("whatsnew_f_archive_body"), Icon::Check),
        (tr("whatsnew_f_eraser"), tr("whatsnew_f_eraser_body"), Icon::Pencil),
        (tr("whatsnew_f_library"), tr("whatsnew_f_library_body"), Icon::Folder),
        (tr("whatsnew_f_audio"), tr("whatsnew_f_audio_body"), Icon::Music),
    ]
}

fn better() -> [(&'static str, &'static str); 10] {
    [
        (tr("whatsnew_e_home"), tr("whatsnew_e_home_body")),
        (tr("whatsnew_e_files"), tr("whatsnew_e_files_body")),
        (tr("whatsnew_e_reader"), tr("whatsnew_e_reader_body")),
        (tr("whatsnew_e_notes"), tr("whatsnew_e_notes_body")),
        (tr("whatsnew_e_sheets"), tr("whatsnew_e_sheets_body")),
        (tr("whatsnew_e_preview"), tr("whatsnew_e_preview_body")),
        (tr("whatsnew_e_photo"), tr("whatsnew_e_photo_body")),
        (tr("whatsnew_e_ocr"), tr("whatsnew_e_ocr_body")),
        (tr("whatsnew_e_smooth"), tr("whatsnew_e_smooth_body")),
        (tr("whatsnew_e_languages"), tr("whatsnew_e_languages_body")),
    ]
}

fn fixed() -> [&'static str; 10] {
    [
        tr("whatsnew_x_crop"),
        tr("whatsnew_x_rotate"),
        tr("whatsnew_x_retyped"),
        tr("whatsnew_x_chinese"),
        tr("whatsnew_x_recent"),
        tr("whatsnew_x_tabs"),
        tr("whatsnew_x_hidden"),
        tr("whatsnew_x_photo_save"),
        tr("whatsnew_x_wallpaper"),
        tr("whatsnew_x_quick_todo"),
    ]
}

pub fn page(ui: &mut Ui) {
    text::intro(
        ui,
        &trf("whatsnew_hello_body", &[&env!("CARGO_PKG_VERSION")]),
    );
    text::section_heading(ui, tr("whatsnew_new_eyebrow"), false);
    rows::panel(ui, |ui, list| {
        for (title, body, icon) in new() {
            list.nav(ui, Row::new(title).icon(icon, Color::BLUE).note(body));
        }
    });
    text::section_heading(ui, tr("whatsnew_better_eyebrow"), false);
    rows::panel(ui, |ui, list| {
        for (title, body) in better() {
            list.nav(ui, Row::new(title).icon(Icon::Star, Color::INDIGO).note(body));
        }
    });
    text::section_heading(ui, tr("whatsnew_fixed_eyebrow"), false);
    rows::panel(ui, |ui, list| {
        for line in fixed() {
            list.nav(ui, Row::new(line).icon(Icon::Check, Color::GREEN));
        }
    });
    ui.space(10.0);
    text::intro(
        ui,
        tr("whatsnew_done_body"),
    );
}
