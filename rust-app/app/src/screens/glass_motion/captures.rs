//! Renders Liquid glass & motion to `rust-app/captures` without a window:
//! `cargo test -p artefact-app glass_motion_captures -- --ignored --nocapture`.

use rust_glass::prelude::*;

use crate::capture::{PHONE, Rig, rig_at};
use crate::shell::Route;

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../captures");

/// Saves the screen, then scrolls a screen at a time until it stops moving.
fn shoot_scrolling(rig: &mut Rig, name: &str) -> Result<(), String> {
    let screen = rig.host.ctx.screen;
    let over = vec2(screen.width() * 0.5, screen.height() * 0.5);
    let mut last = Vec::new();
    for k in 0..10 {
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
fn glass_motion_captures() -> Result<(), String> {
    std::fs::create_dir_all(DIR).map_err(|e| e.to_string())?;
    let mut rig = rig_at(Route::GlassAndMotion, false, PHONE)?;
    // Everything open, so each control shows.
    shoot_scrolling(&mut rig, "glass")?;
    let rig = rig_at(Route::GlassAndMotion, true, PHONE)?;
    rig.save(&format!("{DIR}/glass-dark.png"))?;

    // The glass fine-tune open.
    let mut rig = rig_at(Route::GlassAndMotion, false, PHONE)?;
    rig.click(vec2(116.0, 500.0));
    rig.park_pointer();
    rig.settle(1.5);
    rig.save(&format!("{DIR}/glass-fine-glass.png"))?;

    // The motion fine-tune open, after three screens of scrolling.
    let mut rig = rig_at(Route::GlassAndMotion, false, PHONE)?;
    let screen = rig.host.ctx.screen;
    let over = vec2(screen.width() * 0.5, screen.height() * 0.5);
    for _ in 0..3 {
        rig.scroll(over, screen.height() * 0.62);
    }
    rig.click(vec2(116.0, 815.0));
    rig.park_pointer();
    rig.settle(1.5);
    rig.save(&format!("{DIR}/glass-fine-motion.png"))?;

    // A morph menu, a moment after it opens.
    let mut rig = rig_at(Route::GlassAndMotion, false, PHONE)?;
    for _ in 0..5 {
        rig.scroll(over, screen.height() * 0.62);
    }
    rig.click(vec2(75.0, 333.0));
    rig.wait(45);
    rig.save(&format!("{DIR}/glass-menu.png"))?;
    Ok(())
}

#[test]
#[ignore = "renders on the GPU"]
fn glass_motion_taps() -> Result<(), String> {
    use rust_glass::prelude::GlassStyle;
    let mut rig = rig_at(Route::GlassAndMotion, false, PHONE)?;
    // Crystal in the glass style picker changes the glass of the whole app.
    rig.click(vec2(249.0, 430.0));
    rig.settle(1.5);
    assert_eq!(rig.host.ctx.theme.glass_style, GlassStyle::CRYSTAL);
    // Jelly in the motion picker, three screens down.
    let screen = rig.host.ctx.screen;
    let over = vec2(screen.width() * 0.5, screen.height() * 0.5);
    for _ in 0..3 {
        rig.scroll(over, screen.height() * 0.62);
    }
    rig.click(vec2(335.0, 487.0));
    rig.settle(1.5);
    assert_eq!(rig.host.ctx.theme.motion, Some(rust_glass::motion::MotionStyle::JELLY));
    Ok(())
}
