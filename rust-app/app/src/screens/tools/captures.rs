//! Renders Tools to `rust-app/captures` without a window:
//! `cargo test -p artefact-app tools_captures -- --ignored --nocapture`.
//! The folder can be set with the ARTEFACT_CAPTURES variable.

use rust_glass::input::Event;
use rust_glass::prelude::*;

use super::catalog::Filter;
use crate::ArtefactApp;
use crate::capture::{PHONE, Rig};
use crate::mock::ThemeChoice;
use crate::shell::{Route, ToolKind};

fn dir() -> String {
    std::env::var("ARTEFACT_CAPTURES")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/../captures").into())
}

fn rig(dark: bool) -> Result<Rig, String> {
    let mut app = ArtefactApp::over_home(Route::Tools);
    if dark {
        app.data.theme = ThemeChoice::Dark;
    }
    let mut rig = Rig::new(app, PHONE)?;
    rig.step(&[Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))]);
    rig.settle(3.0);
    Ok(rig)
}

fn shoot(rig: &Rig, name: &str) -> Result<(), String> {
    let path = format!("{}/{name}.png", dir());
    rig.save(&path)?;
    println!("{path}");
    Ok(())
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn tools_captures() -> Result<(), String> {
    std::fs::create_dir_all(dir()).map_err(|e| e.to_string())?;
    for dark in [false, true] {
        let tag = if dark { "-dark" } else { "" };
        let mut r = rig(dark)?;
        shoot(&r, &format!("tools{tag}"))?;
        // Scrolled, and to the end.
        r.scroll(vec2(206.0, 500.0), 640.0);
        r.park_pointer();
        r.settle(1.0);
        shoot(&r, &format!("tools-scrolled{tag}"))?;
        r.scroll(vec2(206.0, 500.0), 2000.0);
        r.park_pointer();
        r.settle(1.0);
        shoot(&r, &format!("tools-scrolled-end{tag}"))?;
    }

    // The chips.
    let mut r = rig(false)?;
    for (f, x) in
        [(Filter::Read, 107.0), (Filter::Create, 183.0), (Filter::Edit, 256.0), (Filter::Convert, 333.0)]
    {
        r.click(vec2(x, 162.0));
        r.settle(2.5);
        r.park_pointer();
        r.settle(0.5);
        assert_eq!(r.app.screens.tools.filter, f);
        shoot(&r, &format!("tools-filter-{}", f.label().to_lowercase()))?;
    }
    r.click(vec2(43.0, 162.0));
    r.settle(2.5);

    // A tile pressed.
    let mut r = rig(false)?;
    r.press(vec2(300.0, 450.0));
    r.wait(12);
    shoot(&r, "tools-tile-pressed")?;
    r.release();
    r.settle(2.0);
    assert_eq!(r.app.nav.current(), Route::ToolScreen(ToolKind::Merge), "the Combine tile opens Combine");

    // Where each tile leads.
    let mut r = rig(false)?;
    r.click(vec2(100.0, 450.0));
    r.settle(2.0);
    assert_eq!(r.app.nav.current(), Route::ToolScreen(ToolKind::Scan), "the New scan tile opens Scan");
    r.key(rust_glass::input::Key::Escape);
    r.settle(2.0);
    assert_eq!(r.app.nav.current(), Route::Tools);
    Ok(())
}
