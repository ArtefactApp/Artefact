//! The headless scenario `--scenario edit-pdf`: the tool on, a paragraph
//! picked, the editor open with typing, the Text size and Colour panels.

use rust_glass::input::TouchPhase::{Ended, Started};
use rust_glass::input::Event;
use rust_glass::prelude::*;

use crate::capture::Rig;

fn tap(rig: &mut Rig, at: Vec2) {
    rig.step(&[Event::Finger { id: 9, phase: Started, pos: at }, Event::PointerMoved(at), Event::PointerDown]);
    rig.step(&[Event::Finger { id: 9, phase: Ended, pos: at }, Event::PointerUp]);
}

/// Runs frames until the paragraphs are in (the backend may be threaded).
fn pump(rig: &mut Rig, frames: usize) {
    for _ in 0..frames {
        rig.step(&[]);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

/// The middle of the second paragraph with text on the current page, on screen.
fn paragraph_point(rig: &mut Rig) -> Option<Vec2> {
    let v = &mut rig.app.screens.viewer;
    let page = v.canvas().map().current_page();
    let list = v.edit_mut().paragraphs.get(&page)?.clone();
    let p = list.iter().filter(|p| !p.text.trim().is_empty()).nth(1)?;
    Some(v.canvas().map().rect_to_screen(page, super::logic::pt_rect(p)).center())
}

pub fn run(rig: &mut Rig, save: &dyn Fn(&Rig, &str) -> Result<(), String>) -> Result<(), String> {
    rig.host.ctx.set_insets([0.0, 28.0, 0.0, 18.0, 0.0]);
    rig.step(&[Event::Touch(true)]);
    pump(rig, 60);
    rig.app.screens.viewer.edit_mut().start();
    pump(rig, 60);
    rig.settle(1.0);
    save(rig, "edit-pdf-outlines")?;
    let at = paragraph_point(rig).ok_or("no paragraph on screen")?;
    tap(rig, at);
    pump(rig, 40);
    rig.settle(1.0);
    save(rig, "edit-pdf-picked")?;
    // A tap on the frame opens the editor.
    tap(rig, at);
    pump(rig, 30);
    if !rig.app.screens.viewer.edit_mut().is_typing() {
        return Err("the editor did not open".into());
    }
    rig.step(&[Event::Text(" Edited here.".into())]);
    pump(rig, 30);
    rig.settle(1.0);
    save(rig, "edit-pdf-editor")?;
    // Bold, then the Text size and Colour panels.
    let rects = rig.app.screens.viewer.edit_mut().format_rects.clone();
    if let Some(b) = rects.first() {
        tap(rig, b.center());
        pump(rig, 30);
    }
    if let Some(r) = rects.get(3) {
        tap(rig, r.center());
        pump(rig, 40);
        rig.settle(1.0);
        save(rig, "edit-pdf-size")?;
    }
    if let Some(r) = rects.get(5) {
        tap(rig, r.center());
        pump(rig, 40);
        rig.settle(1.0);
        save(rig, "edit-pdf-colour")?;
    }
    Ok(())
}
