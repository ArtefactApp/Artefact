//! The editor in each glass mode, light and dark, on a real picture:
//! `cargo test -p artefact-app photo_edit_modes -- --ignored --nocapture`.

use rust_glass::input::{Event, Key};
use rust_glass::prelude::*;

use crate::capture::Rig;
use crate::mock::PhotoId;
use crate::screens::photo_preview::captures::{MODES, rig, run, save, tap};
use crate::shell::Route;

/// The middle of mode `i` on the mode bar of a 428 pt screen.
fn mode(i: usize) -> Vec2 {
    vec2(32.0 + 72.8 * (i as f32 + 0.5), 868.5)
}

fn drag(rig: &mut Rig, from: Vec2, to: Vec2) {
    rig.press(from);
    rig.drag(from, to, 10);
    rig.release();
    rig.park_pointer();
    run(rig, 40);
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn photo_edit_modes() -> Result<(), String> {
    for (m, dark) in MODES.iter().flat_map(|m| [(*m, false), (*m, true)]) {
        let tag = if dark { format!("{m}-dark") } else { m.to_string() };
        let mut rig = rig(Route::PhotoEditor(PhotoId(1)), m, dark)?;
        drag(&mut rig, vec2(270.0, 809.0), vec2(190.0, 809.0));
        save(&mut rig, &format!("photo-20-adjust-{tag}"))?;
        tap(&mut rig, vec2(386.0, 123.0));
        run(&mut rig, 70);
        save(&mut rig, &format!("photo-21-more-{tag}"))?;
        rig.key(Key::Escape);
        run(&mut rig, 60);
        tap(&mut rig, vec2(60.0, 69.0));
        run(&mut rig, 70);
        save(&mut rig, &format!("photo-22-cancel-{tag}"))?;
        rig.key(Key::Escape);
        run(&mut rig, 60);
        tap(&mut rig, mode(1));
        run(&mut rig, 90);
        drag(&mut rig, vec2(250.0, 809.0), vec2(214.0, 809.0));
        save(&mut rig, &format!("photo-23-crop-{tag}"))?;
        tap(&mut rig, mode(2));
        run(&mut rig, 60);
        drag(&mut rig, vec2(120.0, 560.0), vec2(320.0, 600.0));
        save(&mut rig, &format!("photo-24-blur-{tag}"))?;
        tap(&mut rig, mode(3));
        run(&mut rig, 60);
        drag(&mut rig, vec2(120.0, 320.0), vec2(300.0, 420.0));
        save(&mut rig, &format!("photo-25-draw-{tag}"))?;
        tap(&mut rig, mode(4));
        run(&mut rig, 60);
        save(&mut rig, &format!("photo-26-text-{tag}"))?;
        tap(&mut rig, vec2(214.0, 420.0));
        run(&mut rig, 20);
        rig.step(&[Event::Text("Lisbon".into())]);
        run(&mut rig, 30);
        save(&mut rig, &format!("photo-27-typing-{tag}"))?;
        rig.key(Key::Escape);
        run(&mut rig, 40);
        save(&mut rig, &format!("photo-28-word-{tag}"))?;
    }
    Ok(())
}
