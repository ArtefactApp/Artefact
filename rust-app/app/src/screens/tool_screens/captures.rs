//! Renders the tool screens to `rust-app/captures` without a window:
//! `cargo test -p artefact-app tool_screens_captures -- --ignored --nocapture`.
//! The folder can be set with the ARTEFACT_CAPTURES variable.

use rust_glass::input::{Event, Key};
use rust_glass::prelude::*;

use crate::ArtefactApp;
use crate::capture::{PHONE, Rig};
use crate::mock::ThemeChoice;
use crate::shell::{Route, ToolKind};

fn dir() -> String {
    std::env::var("ARTEFACT_CAPTURES")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/../captures").into())
}

/// A rig on `kind`'s screen with Home under it, so Back has somewhere to go.
fn rig(kind: ToolKind, dark: bool) -> Result<Rig, String> {
    rig_sized(kind, dark, PHONE)
}

fn rig_sized(kind: ToolKind, dark: bool, size: (u32, u32, f32)) -> Result<Rig, String> {
    let mut app = ArtefactApp::over_home(Route::ToolScreen(kind));
    if dark {
        app.data.theme = ThemeChoice::Dark;
    }
    let mut rig = Rig::new(app, size)?;
    rig.step(&[Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))]);
    rig.settle(2.5);
    Ok(rig)
}

fn shoot(rig: &Rig, name: &str) -> Result<(), String> {
    let path = format!("{}/{name}.png", dir());
    rig.save(&path)?;
    println!("{path}");
    Ok(())
}

fn tap(rig: &mut Rig, x: f32, y: f32) {
    rig.click(vec2(x, y));
    rig.settle(1.0);
}

fn typed(rig: &mut Rig, text: &str) {
    rig.step(&[Event::Text(text.into())]);
    rig.wait(4);
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn tool_screens_captures() -> Result<(), String> {
    std::fs::create_dir_all(dir()).map_err(|e| e.to_string())?;

    // Compress: the level, the busy panel, and the toast after it.
    for dark in [false, true] {
        let tag = if dark { "-dark" } else { "" };
        let mut r = rig(ToolKind::Compress, dark)?;
        shoot(&r, &format!("toolscreen-compress{tag}"))?;
        if !dark {
            tap(&mut r, 79.0, 249.0);
            assert_eq!(r.app.screens.tool_screens.compress.level, 0);
            shoot(&r, "toolscreen-compress-high")?;
            r.click(vec2(336.0, 855.0));
            r.wait(50);
            shoot(&r, "toolscreen-compress-busy")?;
            r.settle(3.0);
            assert_eq!(r.app.nav.current(), Route::Home, "the job ends and the screen closes");
            r.wait(30);
            shoot(&r, "toolscreen-compress-done")?;
        }
    }

    // Encryption: typing, a mismatch, the tab, the alert.
    {
        let mut r = rig(ToolKind::Protect, false)?;
        shoot(&r, "toolscreen-encryption")?;
        tap(&mut r, 206.0, 332.0);
        typed(&mut r, "secret1");
        tap(&mut r, 206.0, 384.0);
        typed(&mut r, "secret2");
        r.park_pointer();
        r.settle(1.0);
        shoot(&r, "toolscreen-encryption-mismatch")?;
        // The eye shows what was typed.
        tap(&mut r, 372.0, 332.0);
        r.park_pointer();
        r.settle(0.6);
        shoot(&r, "toolscreen-encryption-shown")?;
        tap(&mut r, 300.0, 250.0);
        r.park_pointer();
        r.settle(1.0);
        shoot(&r, "toolscreen-encryption-remove")?;
        tap(&mut r, 378.0, 28.0);
        r.wait(40);
        shoot(&r, "toolscreen-encryption-info")?;
        let mut r = rig(ToolKind::Protect, true)?;
        r.app.screens.tool_screens.encryption_locked(true);
        r.settle(1.0);
        shoot(&r, "toolscreen-encryption-locked-dark")?;
    }

    // Export: the formats, the pictures.
    {
        let mut r = rig(ToolKind::Export, false)?;
        shoot(&r, "toolscreen-export")?;
        tap(&mut r, 206.0, 344.0);
        tap(&mut r, 300.0, 136.0);
        r.park_pointer();
        r.settle(1.0);
        shoot(&r, "toolscreen-export-image")?;
        let r = rig(ToolKind::Export, true)?;
        shoot(&r, "toolscreen-export-dark")?;
    }

    // Create PDF and Text to PDF.
    {
        let mut r = rig(ToolKind::Create, false)?;
        shoot(&r, "toolscreen-create")?;
        tap(&mut r, 206.0, 227.0);
        r.wait(40);
        shoot(&r, "toolscreen-create-text")?;
        tap(&mut r, 206.0, 400.0);
        typed(&mut r, "Hello world, this becomes a PDF.");
        r.settle(0.5);
        shoot(&r, "toolscreen-create-text-typed")?;
        let r = rig(ToolKind::TextToPdf, true)?;
        shoot(&r, "toolscreen-text-to-pdf-dark")?;
    }

    // Combine: the list, a drag, a removal, the name.
    {
        let mut r = rig(ToolKind::Merge, false)?;
        shoot(&r, "toolscreen-combine")?;
        tap(&mut r, 343.0, 29.0);
        r.park_pointer();
        r.settle(1.0);
        shoot(&r, "toolscreen-combine-three")?;
        // Pick up the second row by its grip and carry it above the first.
        let names = r.app.screens.tool_screens.combine_names();
        let from = vec2(60.0, 163.0);
        r.press(from);
        r.wait(8);
        r.drag(from, vec2(60.0, 80.0), 18);
        r.wait(6);
        shoot(&r, "toolscreen-combine-dragging")?;
        r.release();
        r.settle(1.5);
        let now = r.app.screens.tool_screens.combine_names();
        assert_eq!((&now[0], &now[1]), (&names[1], &names[0]), "the grip carries a row to a new place");
        shoot(&r, "toolscreen-combine-reordered")?;
        // Remove the first.
        tap(&mut r, 367.0, 109.0);
        r.park_pointer();
        r.settle(1.0);
        assert_eq!(r.app.screens.tool_screens.combine_len(), 2, "a remove button removes its row");
        shoot(&r, "toolscreen-combine-removed")?;
        r.click(vec2(206.0, 855.0));
        r.wait(40);
        shoot(&r, "toolscreen-combine-name")?;
        let r = rig(ToolKind::Merge, true)?;
        shoot(&r, "toolscreen-combine-dark")?;
    }

    // Combine on a short screen with a finger: the list scrolls by its rows,
    // and only the grip reorders; the edges dissolve.
    {
        let mut r = rig_sized(ToolKind::Merge, false, (824, 1000, 2.0))?;
        r.step(&[Event::Touch(true)]);
        for _ in 0..7 {
            tap(&mut r, 343.0, 29.0);
        }
        r.park_pointer();
        r.settle(1.0);
        shoot(&r, "toolscreen-combine-many")?;
        let names = r.app.screens.tool_screens.combine_names();
        assert_eq!(names.len(), 9);
        // A finger on the grip carries the first row down one place.
        let from = vec2(42.0, 109.0);
        r.press(from);
        r.wait(6);
        r.drag(from, vec2(42.0, 206.0), 14);
        r.wait(4);
        shoot(&r, "toolscreen-combine-grip-touch")?;
        r.release();
        r.settle(1.5);
        let after = r.app.screens.tool_screens.combine_names();
        assert_eq!(after[1], names[0], "the grip reorders under a finger");
        // A finger on the body of a row scrolls the list and moves no row.
        let before = r.host.pixels();
        r.step(&[Event::PointerMoved(vec2(200.0, 330.0)), Event::PointerDown]);
        for i in 1..=12 {
            r.step(&[Event::PointerMoved(vec2(200.0, 330.0 - 14.0 * i as f32))]);
        }
        r.step(&[Event::PointerUp, Event::PointerLeft]);
        r.settle(2.0);
        assert_ne!(before, r.host.pixels(), "the list scrolled");
        assert_eq!(after, r.app.screens.tool_screens.combine_names(), "scrolling reorders nothing");
        shoot(&r, "toolscreen-combine-scrolled")?;
        // Carried to the foot of the room, the list scrolls with it.
        let grip = vec2(42.0, 250.0);
        r.press(grip);
        r.wait(6);
        r.drag(grip, vec2(42.0, 430.0), 16);
        r.wait(40);
        shoot(&r, "toolscreen-combine-edge-scroll")?;
        r.release();
        r.settle(2.0);
    }

    // Crop: drag the corner, the page, All pages.
    {
        let mut r = rig(ToolKind::Crop, false)?;
        shoot(&r, "toolscreen-crop")?;
        let from = vec2(48.0, 152.0);
        r.press(from);
        r.drag(from, vec2(110.0, 235.0), 14);
        r.wait(4);
        shoot(&r, "toolscreen-crop-dragging")?;
        r.release();
        r.settle(1.0);
        shoot(&r, "toolscreen-crop-adjusted")?;
        tap(&mut r, 256.0, 788.0);
        r.park_pointer();
        r.settle(1.0);
        shoot(&r, "toolscreen-crop-all-pages")?;
        let r = rig(ToolKind::Crop, true)?;
        shoot(&r, "toolscreen-crop-dark")?;
    }

    // Scan: the review, a look, the crop of a page.
    {
        let mut r = rig(ToolKind::Scan, false)?;
        shoot(&r, "toolscreen-scan")?;
        tap(&mut r, 206.0, 708.0);
        tap(&mut r, 110.0, 632.0);
        r.park_pointer();
        r.settle(1.0);
        shoot(&r, "toolscreen-scan-second")?;
        tap(&mut r, 218.0, 761.0);
        r.park_pointer();
        r.settle(1.5);
        shoot(&r, "toolscreen-scan-crop")?;
        let from = vec2(60.0, 160.0);
        r.press(from);
        r.drag(from, vec2(90.0, 215.0), 12);
        r.wait(3);
        shoot(&r, "toolscreen-scan-crop-dragging")?;
        r.release();
        r.settle(1.0);
        r.key(Key::Escape);
        r.settle(1.0);
        assert_eq!(
            r.app.nav.current(),
            Route::ToolScreen(ToolKind::Scan),
            "Back leaves the crop, not the screen"
        );
        assert!(r.app.screens.tool_screens.scan_cropping().is_none());
        let r = rig(ToolKind::Scan, true)?;
        shoot(&r, "toolscreen-scan-dark")?;
    }
    Ok(())
}
