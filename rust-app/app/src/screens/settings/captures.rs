//! Renders Settings to `rust-app/captures` without a window:
//! `cargo test -p artefact-app settings_captures -- --ignored --nocapture`.

use rust_glass::input::Key;
use rust_glass::prelude::*;

use super::Page;
use crate::capture::{PHONE, Rig, rig_at};
use crate::shell::Route;

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../captures");

/// Saves the screen, then scrolls a screen at a time until it stops moving.
fn shoot_scrolling(rig: &mut Rig, name: &str) -> Result<(), String> {
    let screen = rig.host.ctx.screen;
    let over = vec2(screen.width() * 0.5, screen.height() * 0.5);
    let mut last = Vec::new();
    for k in 0..12 {
        let pixels = rig.host.pixels();
        if pixels == last {
            break;
        }
        rig.save(&format!("{DIR}/{name}_{k:02}.png"))?;
        last = pixels;
        rig.scroll(over, screen.height() * 0.62);
        rig.park_pointer();
        rig.settle(0.6);
    }
    Ok(())
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn settings_captures() -> Result<(), String> {
    std::fs::create_dir_all(DIR).map_err(|e| e.to_string())?;
    for (dark, tag) in [(false, "settings"), (true, "settings-dark")] {
        let mut rig = rig_at(Route::Settings, dark, PHONE)?;
        shoot_scrolling(&mut rig, tag)?;
    }

    for (page, name) in [
        (Page::AppLanguage, "language"),
        (Page::ReadAloud, "read-aloud"),
        (Page::Categories, "categories"),
        (Page::Licences, "licences"),
    ] {
        let mut rig = rig_at(Route::Settings, false, PHONE)?;
        rig.app.screens.settings.open_on(page);
        rig.settle(2.0);
        shoot_scrolling(&mut rig, &format!("settings-{name}"))?;
    }

    // A licence opened.
    let mut rig = rig_at(Route::Settings, false, PHONE)?;
    rig.app.screens.settings.open_on(Page::Licences);
    rig.app.screens.settings.licence = Some("PdfCraft");
    rig.settle(2.0);
    rig.save(&format!("{DIR}/settings-licence-open.png"))?;

    // The dialogs.
    let mut rig = rig_at(Route::Settings, false, PHONE)?;
    rig.app.screens.settings.name_text = "Chethan".into();
    rig.app.screens.settings.name_open = true;
    rig.settle(2.0);
    rig.save(&format!("{DIR}/settings-dialog-name.png"))?;
    rig.key(Key::Escape);
    rig.settle(1.0);
    rig.app.screens.settings.leaving_url = "https://github.com/ArtefactApp/Artefact";
    rig.app.screens.settings.leaving_open = true;
    rig.settle(2.0);
    rig.save(&format!("{DIR}/settings-dialog-leaving.png"))?;
    Ok(())
}

#[test]
#[ignore = "renders on the GPU"]
fn settings_taps() -> Result<(), String> {
    let mut rig = rig_at(Route::Settings, false, PHONE)?;
    let at = |rig: &Rig, label: &str| {
        rig.host.ctx.access_nodes().iter().find(|n| n.label == label).map(|n| n.rect.center()).expect("a row")
    };
    rig.host.ctx.set_accessibility(true);
    rig.settle(0.5);
    // App language opens its page, and Escape comes back.
    let row = at(&rig, crate::i18n::tr("settings_language"));
    rig.click(row);
    rig.settle(1.5);
    assert_eq!(rig.app.screens.settings.page, Page::AppLanguage);
    rig.key(Key::Escape);
    rig.settle(1.5);
    assert_eq!(rig.app.screens.settings.page, Page::Root);
    assert_eq!(rig.app.nav.current(), Route::Settings);
    // The haptics row flips its switch from anywhere on the row.
    assert!(rig.host.ctx.theme.haptics);
    let row = at(&rig, crate::i18n::tr("settings_haptics"));
    rig.click(row);
    rig.settle(1.0);
    assert!(!rig.host.ctx.theme.haptics);
    // Liquid glass & motion is a screen of its own.
    let row = at(&rig, crate::i18n::tr("settings_glass_motion"));
    rig.click(row);
    rig.settle(2.0);
    assert_eq!(rig.app.nav.current(), Route::GlassAndMotion);
    Ok(())
}
