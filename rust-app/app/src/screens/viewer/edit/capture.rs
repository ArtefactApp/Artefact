//! The headless scenario `--scenario edit-pdf`: the tool on, a paragraph
//! picked, the editor open with typing, the Text size and Colour panels.

use rust_glass::input::TouchPhase::{Ended, Started};
use rust_glass::input::Event;
use rust_glass::prelude::*;

use crate::capture::Rig;
use crate::kit::field;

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
    if let Some(r) = rects.get(4) {
        tap(rig, r.center());
        pump(rig, 40);
        rig.settle(1.0);
        save(rig, "edit-pdf-size")?;
    }
    if let Some(r) = rects.get(6) {
        tap(rig, r.center());
        pump(rig, 40);
        rig.settle(1.0);
        save(rig, "edit-pdf-colour")?;
    }
    rig.key(rust_glass::input::Key::Escape);
    pump(rig, 30);
    // Bold, underline and italic on one word only.
    {
        let e = rig.app.screens.viewer.edit_mut();
        let id = super::field_id(&super::Target::Paragraph, e.sel.as_ref());
        let draft = e.typing.as_ref().map(|t| t.draft.clone()).unwrap_or_default();
        let (a, b) = word_range(&draft, 1);
        rig.step(&[]);
        field::set_selection(&mut rig.host.ctx, id, a, b);
    }
    pump(rig, 5);
    let rects = rig.app.screens.viewer.edit_mut().format_rects.clone();
    for i in [0usize, 2] {
        if let Some(r) = rects.get(i) {
            tap(rig, r.center());
            pump(rig, 10);
        }
    }
    rig.settle(1.0);
    save(rig, "edit-pdf-partial")?;
    // A bullet list.
    if let Some(r) = rects.get(8) {
        tap(rig, r.center());
        pump(rig, 40);
        rig.settle(1.0);
        save(rig, "edit-pdf-list-panel")?;
    }
    rig.app.screens.viewer.edit_mut().apply(super::Format::List(super::logic::ListStyle::Bullet));
    pump(rig, 20);
    rig.settle(1.0);
    save(rig, "edit-pdf-list")?;
    rig.app.screens.viewer.edit_mut().leave();
    pump(rig, 30);
    pictures(rig, save)
}

/// The byte range of the `n`th word of `text`.
fn word_range(text: &str, n: usize) -> (usize, usize) {
    let w = super::spell::words(text);
    *w.get(n).or(w.first()).unwrap_or(&(0, 0))
}

/// Add a picture, pick it, turn it.
fn pictures(rig: &mut Rig, save: &dyn Fn(&Rig, &str) -> Result<(), String>) -> Result<(), String> {
    let e = rig.app.screens.viewer.edit_mut();
    e.start();
    let page = 0;
    e.tools.push(("page_add_image", serde_json::json!({ "page": 1, "path": "x.png", "rect": [150.0, 520.0, 330.0, 610.0] })));
    pump(rig, 60);
    rig.settle(1.0);
    save(rig, "edit-pdf-picture-added")?;
    let at = {
        let v = &mut rig.app.screens.viewer;
        let list = v.edit_mut().images.get(&page).cloned().ok_or("no pictures listed")?;
        let img = list.last().ok_or("no picture")?;
        let r = Rect { min: vec2(img.rect.x0, img.rect.y0), max: vec2(img.rect.x1, img.rect.y1) };
        v.canvas().map().rect_to_screen(page, r).center()
    };
    tap(rig, at);
    pump(rig, 30);
    rig.settle(1.0);
    if rig.app.screens.viewer.edit_mut().pic.is_none() {
        return Err("the picture was not selected".into());
    }
    save(rig, "edit-pdf-picture")?;
    let e = rig.app.screens.viewer.edit_mut();
    if let Some(p) = e.pic {
        e.tools.push(("image_edit", serde_json::json!({ "page": 1, "image": p.image.index, "action": "rotate", "quarters": 1 })));
        e.pic_wait = Some(vec2((p.image.rect.x0 + p.image.rect.x1) / 2.0, (p.image.rect.y0 + p.image.rect.y1) / 2.0));
    }
    pump(rig, 60);
    rig.settle(1.0);
    save(rig, "edit-pdf-picture-turned")?;
    Ok(())
}
