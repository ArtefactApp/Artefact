//! Settings rows that act on the phone: they ask the host (`artefact.app/host/…`
//! commands the activity answers), or on a desktop say what the phone would do.
//! Also the answers that come back: a language file, a gallery picture.

use crate::i18n::tr;
use rust_glass::context::HostCommand;
use rust_glass::prelude::*;

use super::State;
use crate::host;
use crate::mock::Data;

/// Asks the activity for `what`; on a desktop a toast says so instead.
pub fn ask(ctx: &mut Context, what: &str, desktop: &str) {
    if host::ANDROID {
        ctx.host_commands.push(HostCommand::OpenUrl(format!("{}{what}", host::PREFIX)));
    } else {
        ctx.toast(Some(Icon::Phone), desktop);
    }
}

/// Like [`ask`] with one value, such as `app_lock?on=1`.
pub fn tell(ctx: &mut Context, what: &str, on: bool) {
    if host::ANDROID {
        ctx.host_commands.push(HostCommand::OpenUrl(format!("{}{what}?on={}", host::PREFIX, on as u8)));
    }
}

/// The name a language file is shown by.
pub fn model_label(file: &str) -> String {
    match file {
        "srp.traineddata" => "Serbian (Cyrillic)".into(),
        "srp_latn.traineddata" => "Serbian (Latin)".into(),
        other => other.trim_end_matches(".traineddata").to_string(),
    }
}

/// The picker answers: a language file for text recognition, a wallpaper picture.
pub fn poll(state: &mut State, ctx: &mut Context, data: &mut Data) {
    // Text recognition reads the language file chosen (srp.traineddata: "srp").
    if let Ok(mut l) = crate::backend::OCR_LANGUAGE.lock() {
        *l = data.prefs.ocr_model.as_deref().map(|m| m.trim_end_matches(".traineddata").to_string()).unwrap_or_default();
    }
    if state.ocr_pending {
        if let Some(files) = host::take_files("ocr") {
            state.ocr_pending = false;
            for from in files {
                let Some(name) = from.file_name().map(|n| n.to_string_lossy().into_owned()) else { continue };
                if !name.ends_with(".traineddata") {
                    ctx.toast(Some(Icon::Warning), "Choose a .traineddata language file");
                    continue;
                }
                let kept = data.data_dir.as_ref().is_some_and(|dir| {
                    let to = dir.join("ocr");
                    std::fs::create_dir_all(&to).is_ok() && std::fs::copy(&from, to.join(&name)).is_ok()
                });
                if kept || data.data_dir.is_none() {
                    if !data.prefs.ocr_models.contains(&name) {
                        data.prefs.ocr_models.push(name.clone());
                    }
                    data.prefs.ocr_model = Some(name);
                    ctx.toast(Some(Icon::Check), "Language file imported");
                } else {
                    ctx.toast(Some(Icon::Warning), "Couldn’t import this file");
                }
            }
        }
    }
    if state.gallery_pending {
        // The phone's photo picker answers with pixels, a desktop's file dialog with a file.
        let answer = if host::ANDROID {
            host::take_picked()
        } else {
            host::take_files("wallpaper").map(|files| match files.first() {
                None => host::Picked::Cancelled,
                Some(f) => match image::open(f) {
                    Ok(img) => {
                        let rgba = img.to_rgba8();
                        host::Picked::Image { w: rgba.width() as usize, h: rgba.height() as usize, rgba: rgba.into_raw() }
                    }
                    Err(_) => host::Picked::Failed,
                },
            })
        };
        if let Some(p) = answer {
            state.gallery_pending = false;
            match p {
                host::Picked::Image { w, h, rgba } => {
                    let saved = data
                        .data_dir
                        .as_ref()
                        .and_then(|dir| crate::wallpaper::save_gallery(dir, w as u32, h as u32, rgba));
                    match saved {
                        Some(name) => {
                            data.prefs.wallpaper_picture = Some(name);
                            data.prefs.wallpaper = super::Wallpaper::Gallery;
                        }
                        None => ctx.toast(Some(Icon::Warning), tr("settings_wallpaper_failed")),
                    }
                }
                host::Picked::Cancelled => {}
                host::Picked::Failed => ctx.toast(Some(Icon::Warning), tr("settings_wallpaper_failed")),
            }
        }
    }
}
