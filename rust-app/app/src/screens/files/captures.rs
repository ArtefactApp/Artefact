//! Renders the Files screen to `rust-app/captures` without a window, and
//! plays its taps:
//! `cargo test -p artefact-app files_ -- --ignored --nocapture --test-threads=1`.

use rust_glass::input::{Event, Key};
use rust_glass::prelude::*;

use super::actions::{self, Act};
use super::model::Tab;
use crate::capture::{PHONE, Rig, rig_at};
use crate::mock::DocId;
use crate::shell::Route;

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../captures");

fn shoot(rig: &Rig, name: &str) -> Result<(), String> {
    std::fs::create_dir_all(DIR).map_err(|e| e.to_string())?;
    rig.save(&format!("{DIR}/files-{name}.png"))
}

fn files(dark: bool) -> Result<Rig, String> {
    rig_at(Route::Files, dark, PHONE)
}

/// The header's ⋯, the row ⋯ of the first row and so on, in points.
const MORE: Vec2 = Vec2 { x: 378.0, y: 28.0 };
const SEARCH: Vec2 = Vec2 { x: 34.0, y: 162.0 };
const STARRED: Vec2 = Vec2 { x: 228.0, y: 162.0 };
const ON_DEVICE: Vec2 = Vec2 { x: 340.0, y: 162.0 };
const ROW_MORE: Vec2 = Vec2 { x: 372.0, y: 279.0 };
const ROW_STAR: Vec2 = Vec2 { x: 330.0, y: 279.0 };
const ROW_BODY: Vec2 = Vec2 { x: 150.0, y: 279.0 };

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn files_tabs() -> Result<(), String> {
    for (dark, tag) in [(false, ""), (true, "-dark")] {
        let mut rig = files(dark)?;
        shoot(&rig, &format!("recent{tag}"))?;
        rig.scroll(vec2(206.0, 500.0), 900.0);
        shoot(&rig, &format!("recent-more-places{tag}"))?;
        rig.scroll(vec2(206.0, 500.0), -3000.0);
        rig.click(STARRED);
        rig.settle(2.0);
        shoot(&rig, &format!("starred{tag}"))?;
        rig.click(ON_DEVICE);
        rig.settle(2.0);
        shoot(&rig, &format!("on-device{tag}"))?;
    }
    Ok(())
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn files_menus() -> Result<(), String> {
    for (dark, tag) in [(false, ""), (true, "-dark")] {
        let mut rig = files(dark)?;
        rig.click(MORE);
        rig.wait(80);
        shoot(&rig, &format!("more-menu{tag}"))?;
        rig.key(Key::Escape);
        rig.settle(2.0);
        // The file menu of the first row.
        rig.click(ROW_MORE);
        rig.wait(90);
        shoot(&rig, &format!("file-menu{tag}"))?;
        // Starring from the menu keeps it open.
        rig.click(vec2(370.0, 80.0));
        rig.wait(30);
        rig.key(Key::Escape);
        rig.settle(2.0);
    }
    // The ⋯ menu on On device, with a kind chosen.
    let mut rig = files(false)?;
    rig.click(ON_DEVICE);
    rig.settle(2.0);
    rig.click(MORE);
    rig.wait(80);
    shoot(&rig, "more-menu-device")?;
    Ok(())
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn files_search() -> Result<(), String> {
    let mut rig = files(false)?;
    rig.click(SEARCH);
    rig.wait(14);
    shoot(&rig, "search-opening")?;
    rig.wait(40);
    shoot(&rig, "search-open")?;
    rig.step(&[Event::Text("re".into())]);
    rig.settle(1.5);
    shoot(&rig, "search-results")?;
    rig.step(&[Event::Text("zzzq".into())]);
    rig.settle(1.5);
    shoot(&rig, "search-none")?;
    Ok(())
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn files_selection() -> Result<(), String> {
    for (dark, tag) in [(false, ""), (true, "-dark")] {
        let mut rig = files(dark)?;
        // A long press starts selecting; taps add to it.
        rig.hold(ROW_BODY, 50);
        rig.release();
        rig.settle(1.0);
        rig.click(vec2(150.0, 299.0));
        rig.click(vec2(150.0, 439.0));
        rig.settle(1.5);
        shoot(&rig, &format!("selection{tag}"))?;
        let n = actions::with(&mut rig.host.ctx, |s| s.selection.len());
        println!("selected: {n}");
        // Delete asks first.
        rig.click(vec2(378.0, 38.0));
        rig.settle(2.0);
        shoot(&rig, &format!("selection-delete{tag}"))?;
    }
    Ok(())
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn files_dialogs() -> Result<(), String> {
    let mut rig = files(false)?;
    for (act, name) in [(Act::Rename, "rename"), (Act::Delete, "delete")] {
        {
            let ctx = &mut rig.host.ctx;
            actions::perform(ctx, &mut rig.app.nav, &mut rig.app.data, DocId(3), act);
        }
        rig.settle(2.0);
        shoot(&rig, &format!("dialog-{name}"))?;
        rig.key(Key::Escape);
        rig.settle(1.5);
    }
    // Clear recent.
    actions::with(&mut rig.host.ctx, |s| s.ask_clear_recent());
    rig.settle(2.0);
    shoot(&rig, "dialog-clear-recent")?;
    rig.key(Key::Escape);
    rig.settle(1.5);
    // Rename, typed and confirmed.
    {
        let ctx = &mut rig.host.ctx;
        actions::perform(ctx, &mut rig.app.nav, &mut rig.app.data, DocId(3), Act::Rename);
    }
    rig.settle(2.0);
    rig.click(vec2(206.0, 464.0));
    rig.step(&[Event::Text(" v2".into())]);
    rig.settle(1.0);
    shoot(&rig, "dialog-rename-typed")?;
    Ok(())
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn files_empty() -> Result<(), String> {
    let mut rig = files(false)?;
    rig.app.data.recents.clear();
    rig.settle(1.5);
    shoot(&rig, "empty-recent")?;
    rig.click(STARRED);
    rig.settle(1.5);
    for d in &mut rig.app.data.documents {
        d.starred = false;
    }
    rig.settle(1.5);
    shoot(&rig, "empty-starred")?;
    rig.click(ON_DEVICE);
    rig.settle(1.5);
    rig.app.screens.files.folders.clear();
    rig.settle(2.0);
    shoot(&rig, "empty-device")?;
    // Adding a folder looks for files first.
    rig.app.screens.files.folders.push("Downloads".into());
    rig.app.data.documents.retain(|d| d.folder != "Downloads");
    rig.app.screens.files.scanning_until = rig.host.ctx.time + 3.0;
    rig.wait(10);
    shoot(&rig, "empty-device-scanning")?;
    rig.settle(4.0);
    shoot(&rig, "empty-device-none")?;
    // A kind with nothing in it.
    rig.app.screens.files.kind = super::model::Kind::MindMaps;
    rig.app.screens.files.tab = Tab::Recent;
    rig.settle(1.5);
    shoot(&rig, "empty-kind")?;
    Ok(())
}

#[test]
#[ignore = "renders on the GPU"]
fn files_taps() -> Result<(), String> {
    let mut rig = files(false)?;
    // The star of the first row flips.
    let before = rig.app.data.doc(DocId(1)).map(|d| d.starred);
    rig.click(ROW_STAR);
    rig.settle(1.0);
    let after = rig.app.data.doc(DocId(1)).map(|d| d.starred);
    println!("star: {before:?} -> {after:?}");
    assert_ne!(before, after);
    // A tap on the row opens the viewer.
    rig.click(ROW_BODY);
    rig.settle(2.0);
    println!("route: {:?}", rig.app.nav.current());
    assert_eq!(rig.app.nav.current(), Route::Viewer(DocId(1)));
    Ok(())
}

#[test]
#[ignore = "renders on the GPU"]
fn files_actions() -> Result<(), String> {
    let mut rig = files(false)?;
    // The ⋯ menu: Sort by name, and a kind. Each acts once the menu has folded.
    rig.click(MORE);
    rig.wait(80);
    rig.click(vec2(260.0, 37.0));
    rig.settle(2.0);
    assert!(rig.app.screens.files.sort_by_name, "sort by name");
    rig.click(MORE);
    rig.wait(80);
    rig.click(vec2(260.0, 116.0));
    rig.settle(2.0);
    println!("kind: {:?}", rig.app.screens.files.kind);
    assert_eq!(rig.app.screens.files.kind, super::model::Kind::Pdfs);
    shoot(&rig, "filtered-pdfs-by-name")?;
    rig.app.screens.files.kind = super::model::Kind::All;
    rig.app.screens.files.sort_by_name = false;
    rig.settle(1.5);

    // The quick action Rename opens its dialog a moment after the menu closes.
    rig.click(ROW_MORE);
    rig.wait(90);
    rig.click(vec2(213.0, 360.0));
    rig.settle(2.0);
    assert!(actions::with(&mut rig.host.ctx, |s| s.dialog_open()), "rename dialog open");
    rig.key(Key::Escape);
    rig.settle(1.5);

    // Delete from the menu rows, then confirm in the alert.
    let before = rig.app.data.documents.len();
    rig.click(ROW_MORE);
    rig.wait(90);
    rig.click(vec2(140.0, 741.0));
    rig.settle(2.0);
    assert!(actions::with(&mut rig.host.ctx, |s| s.dialog_open()), "delete alert open");
    shoot(&rig, "dialog-delete-from-menu")?;
    rig.click(vec2(273.0, 490.0));
    rig.settle(2.0);
    println!("documents: {before} -> {}", rig.app.data.documents.len());
    assert_eq!(rig.app.data.documents.len(), before - 1);
    shoot(&rig, "after-delete")?;
    Ok(())
}
