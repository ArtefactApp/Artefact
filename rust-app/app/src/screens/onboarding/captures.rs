//! Renders the welcome to `rust-app/captures` without a window:
//! `cargo test -p artefact-app onboarding_captures -- --ignored --nocapture`.

use rust_glass::input::Event;
use rust_glass::prelude::*;

use crate::ArtefactApp;
use crate::capture::{PHONE, Rig};
use crate::mock::ThemeChoice;
use crate::shell::Route;

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../captures");

/// Where Continue is on a phone of 412 by 892 points.
const CONTINUE: Vec2 = vec2(206.0, 844.0);

fn fresh(dark: bool) -> Result<Rig, String> {
    let mut app = ArtefactApp::at(Route::Onboarding);
    if dark {
        app.data.theme = ThemeChoice::Dark;
    }
    let mut rig = Rig::new(app, PHONE)?;
    rig.step(&[Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))]);
    Ok(rig)
}

fn shot(rig: &Rig, name: &str) -> Result<(), String> {
    rig.save(&format!("{DIR}/onboarding-{name}.png"))
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn onboarding_captures() -> Result<(), String> {
    std::fs::create_dir_all(DIR).map_err(|e| e.to_string())?;
    for dark in [false, true] {
        let tag = if dark { "-dark" } else { "" };
        let mut rig = fresh(dark)?;
        // The cards flying in.
        if !dark {
            rig.wait(12);
            shot(&rig, "fly-a")?;
            rig.wait(14);
            shot(&rig, "fly-b")?;
        }
        rig.wait(150);
        shot(&rig, &format!("1{tag}"))?;
        // Continue turns the pages.
        for page in 2..=4 {
            rig.click(CONTINUE);
            rig.park_pointer();
            rig.wait(if page == 2 && !dark { 18 } else { 170 });
            if page == 2 && !dark {
                shot(&rig, "turning")?;
                rig.wait(150);
            }
            shot(&rig, &format!("{page}{tag}"))?;
        }
    }

    // A tap on the mascot makes it hop.
    let mut rig = fresh(false)?;
    rig.wait(150);
    rig.click(vec2(302.0, 520.0));
    rig.park_pointer();
    rig.wait(12);
    shot(&rig, "mascot-hop")?;

    // A swipe, half way, and the page it leaves.
    let mut rig = fresh(false)?;
    rig.wait(150);
    let from = vec2(330.0, 520.0);
    rig.press(from);
    rig.drag(from, vec2(150.0, 520.0), 14);
    shot(&rig, "swipe")?;
    rig.release();
    rig.wait(120);
    shot(&rig, "swiped")?;

    // Get started: the wave, and the desk after it.
    let mut rig = fresh(false)?;
    rig.wait(30);
    for _ in 0..3 {
        rig.click(CONTINUE);
        rig.park_pointer();
        rig.wait(80);
    }
    rig.wait(60);
    rig.click(CONTINUE);
    rig.park_pointer();
    for (k, frames) in [(0, 20), (1, 25), (2, 25), (3, 40), (4, 60)] {
        rig.wait(frames);
        println!(
            "after wave frame group {k}: route {:?}, onboarded {}",
            rig.app.nav.current(),
            rig.app.data.onboarded
        );
        shot(&rig, &format!("wave-{k}"))?;
    }

    // Skip.
    let mut rig = fresh(false)?;
    rig.wait(60);
    rig.click(vec2(370.0, 22.0));
    rig.wait(90);
    println!("after Skip: route {:?}, onboarded {}", rig.app.nav.current(), rig.app.data.onboarded);
    shot(&rig, "after-skip")?;
    // Open again, as Settings does.
    rig.app.data.onboarded = false;
    rig.app.nav.replace(Route::Onboarding);
    rig.wait(120);
    shot(&rig, "again")?;
    Ok(())
}
