//! Renders the mind map to `rust-app/captures/mindmap-*.png` without a window:
//! `cargo test -p artefact-app mindmap_ -- --ignored --nocapture`.

use rust_glass::input::Key;
use rust_glass::prelude::*;

use crate::capture::{PHONE, Rig, rig_at};
use crate::mock::MapId;
use crate::shell::Route;

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../captures");

fn shot(rig: &Rig, name: &str) -> Result<(), String> {
    rig.save(&format!("{DIR}/mindmap-{name}.png"))
}

fn idea(rig: &Rig, i: usize) -> Vec2 {
    rig.app.screens.mind_map.idea_rect(i).center()
}

fn open(dark: bool) -> Result<Rig, String> {
    std::fs::create_dir_all(DIR).map_err(|e| e.to_string())?;
    rig_at(Route::MindMap(MapId(1)), dark, PHONE)
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn mindmap_captures() -> Result<(), String> {
    let mut rig = open(false)?;
    shot(&rig, "01-fitted")?;
    // Pick Hire: the tools of an idea.
    rig.click(idea(&rig, 4));
    rig.settle(1.5);
    assert_eq!(rig.app.screens.mind_map.selected(), Some(4));
    shot(&rig, "02-selected")?;
    // The colour palette opens out of the Colour tool.
    rig.click(vec2(266.0, 839.0));
    rig.wait(14);
    shot(&rig, "03-colour-opening")?;
    rig.settle(1.5);
    shot(&rig, "03-colour")?;
    rig.key(Key::Escape);
    rig.settle(1.5);
    // The More menu.
    rig.click(vec2(382.0, 28.0));
    rig.settle(1.5);
    shot(&rig, "04-more-menu")?;
    rig.key(Key::Escape);
    rig.settle(1.5);
    // Tap the picked idea again: type in it.
    rig.click(idea(&rig, 4));
    rig.settle(1.5);
    shot(&rig, "05-typing")?;
    Ok(())
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn mindmap_dark() -> Result<(), String> {
    let mut rig = open(true)?;
    shot(&rig, "10-dark")?;
    rig.click(idea(&rig, 3));
    rig.settle(1.5);
    shot(&rig, "11-dark-selected")?;
    Ok(())
}

fn nodes(rig: &Rig) -> usize {
    rig.app.data.maps[0].nodes.len()
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn mindmap_flows() -> Result<(), String> {
    use rust_glass::input::Event;
    let mut rig = open(false)?;
    // Pick Design and add a child to it; type; Done.
    rig.click(idea(&rig, 2));
    rig.settle(1.2);
    rig.click(vec2(86.0, 839.0));
    rig.settle(1.5);
    assert_eq!(nodes(&rig), 6, "a child was added");
    rig.step(&[Event::Text("Wireframes".into())]);
    rig.settle(0.6);
    shot(&rig, "20-new-child-typing")?;
    assert_eq!(rig.app.screens.mind_map.typing_text(), Some("Wireframes"));
    rig.click(vec2(375.0, 853.0));
    rig.settle(1.5);
    shot(&rig, "21-new-child-done")?;
    assert!(rig.app.data.maps[0].nodes.iter().any(|n| n.text == "Wireframes"));
    // Undo takes the idea away again.
    rig.click(vec2(290.0, 28.0));
    rig.settle(1.5);
    assert_eq!(nodes(&rig), 5, "undo removed it");
    shot(&rig, "22-undone")?;
    Ok(())
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn mindmap_drag_fold_delete() -> Result<(), String> {
    let mut rig = open(false)?;
    // Carry Hire over Design.
    let from = idea(&rig, 4);
    let to = idea(&rig, 2);
    rig.press(from);
    rig.drag(from, to, 24);
    rig.wait(4);
    shot(&rig, "30-dragging")?;
    rig.release();
    rig.settle(1.5);
    let hire = rig.app.data.maps[0].nodes.iter().position(|n| n.text == "Hire").unwrap_or(0);
    let design = rig.app.data.maps[0].nodes.iter().position(|n| n.text == "Design").unwrap_or(0);
    assert_eq!(rig.app.data.maps[0].nodes[hire].parent, Some(design), "Hire moved under Design");
    shot(&rig, "31-dropped")?;
    // Pick Engineering... it has no ideas now: fold Design instead.
    rig.click(idea(&rig, design));
    rig.settle(1.2);
    shot(&rig, "32-design-picked")?;
    Ok(())
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn mindmap_fold_and_alert() -> Result<(), String> {
    let mut rig = open(false)?;
    rig.click(idea(&rig, 3));
    rig.settle(1.2);
    // Fold.
    rig.click(vec2(296.0, 839.0));
    rig.settle(1.5);
    shot(&rig, "40-folded")?;
    // Unfold with the badge.
    let badge = rig.app.screens.mind_map.idea_rect(3);
    rig.click(vec2(badge.max.x, badge.center().y));
    rig.settle(1.5);
    shot(&rig, "41-unfolded")?;
    // Delete asks first: Hire goes with it.
    rig.click(vec2(356.0, 839.0));
    rig.settle(1.5);
    shot(&rig, "42-delete-alert")?;
    Ok(())
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn mindmap_zoom_and_sides() -> Result<(), String> {
    let mut rig = open(false)?;
    rig.click(vec2(377.0, 74.0));
    rig.settle(1.5);
    shot(&rig, "50-zoomed-in")?;
    rig.scroll(vec2(206.0, 400.0), 120.0);
    shot(&rig, "51-wheel")?;
    // Drag the paper.
    rig.press(vec2(200.0, 300.0));
    rig.drag(vec2(200.0, 300.0), vec2(120.0, 420.0), 12);
    rig.release();
    rig.settle(1.0);
    shot(&rig, "52-panned")?;
    // Branches to the right.
    rig.click(vec2(382.0, 28.0));
    rig.settle(1.5);
    rig.click(vec2(265.0, 75.0));
    rig.settle(2.0);
    shot(&rig, "53-one-sided")?;
    Ok(())
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn mindmap_new_map() -> Result<(), String> {
    use crate::ArtefactApp;
    use rust_glass::input::Event;
    std::fs::create_dir_all(DIR).map_err(|e| e.to_string())?;
    let mut app = ArtefactApp::new();
    let id = app.data.new_map();
    app.nav.push(Route::MindMap(id));
    let before = app.data.maps.len();
    let mut rig = Rig::new(app, PHONE)?;
    rig.settle(2.5);
    shot(&rig, "60-new-map")?;
    assert_eq!(rig.app.screens.mind_map.typing_text(), Some(""), "the centre is typed at once");
    // Left empty, the map is not kept.
    // Back: finish typing, drop the selection, leave.
    for _ in 0..3 {
        rig.key(Key::Escape);
        rig.settle(1.0);
    }
    assert_eq!(rig.app.nav.current(), Route::Home);
    assert_eq!(rig.app.data.maps.len(), before - 1, "an empty map is pruned");

    // With a name, it stays.
    let mut app = ArtefactApp::new();
    let id = app.data.new_map();
    app.nav.push(Route::MindMap(id));
    let before = app.data.maps.len();
    let mut rig = Rig::new(app, PHONE)?;
    rig.settle(2.5);
    rig.step(&[Event::Text("Trip".into())]);
    rig.settle(0.5);
    // Done, then Add idea.
    rig.click(vec2(375.0, 853.0));
    rig.settle(1.5);
    shot(&rig, "61-named")?;
    rig.click(vec2(176.0, 858.0));
    rig.settle(1.5);
    rig.step(&[Event::Text("Flights".into())]);
    rig.settle(0.5);
    shot(&rig, "62-first-idea")?;
    rig.click(vec2(375.0, 853.0));
    rig.settle(1.5);
    shot(&rig, "63-two")?;
    for _ in 0..2 {
        rig.key(Key::Escape);
        rig.settle(1.0);
    }
    assert_eq!(rig.app.data.maps.len(), before);
    assert_eq!(rig.app.data.maps[before - 1].nodes.len(), 2);
    assert_eq!(rig.app.data.maps[before - 1].title, "Trip");
    Ok(())
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn mindmap_desk_card() -> Result<(), String> {
    use crate::ArtefactApp;
    use rust_glass::input::Event;
    std::fs::create_dir_all(DIR).map_err(|e| e.to_string())?;
    let mut rig = Rig::new(ArtefactApp::over_home(Route::MindMap(MapId(1))), PHONE)?;
    rig.settle(2.5);
    rig.click(idea(&rig, 2));
    rig.settle(1.0);
    rig.click(vec2(86.0, 839.0));
    rig.settle(1.2);
    rig.step(&[Event::Text("Wireframes".into())]);
    rig.settle(0.4);
    rig.click(vec2(375.0, 853.0));
    rig.settle(1.0);
    // The Back button of the bar.
    rig.click(vec2(30.0, 28.0));
    rig.settle(2.5);
    assert_eq!(rig.app.nav.current(), Route::Home);
    shot(&rig, "70-desk-after-edit")?;
    Ok(())
}

fn finger(id: u64, phase: rust_glass::input::TouchPhase, pos: Vec2) -> rust_glass::input::Event {
    rust_glass::input::Event::Finger { id, phase, pos }
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn mindmap_pinch() -> Result<(), String> {
    use rust_glass::input::Event;
    use rust_glass::input::TouchPhase::{Ended, Moved, Started};
    let mut rig = open(false)?;
    let before = rig.app.screens.mind_map.zoom();
    // Two fingers go down, the first on an idea, and spread: a zoom in.
    let a0 = idea(&rig, 3);
    let b0 = a0 + vec2(60.0, 20.0);
    rig.step(&[Event::Touch(true), finger(1, Started, a0), Event::PointerMoved(a0), Event::PointerDown]);
    rig.step(&[finger(2, Started, b0)]);
    let (a1, b1) = (a0 - vec2(40.0, 10.0), b0 + vec2(80.0, 40.0));
    for i in 1..=20 {
        let t = i as f32 / 20.0;
        let (a, b) = (a0.lerp(a1, t), b0.lerp(b1, t));
        rig.step(&[finger(1, Moved, a), Event::PointerMoved(a), finger(2, Moved, b)]);
    }
    shot(&rig, "80-pinch-spread")?;
    let spread = rig.app.screens.mind_map.zoom();
    assert!(spread > before * 1.5, "spread zooms in: {before} to {spread}");
    rig.step(&[
        finger(1, Ended, a1),
        Event::PointerMoved(a1),
        Event::PointerUp,
        Event::PointerLeft,
        finger(2, Ended, b1),
    ]);
    rig.settle(1.0);
    assert_eq!(rig.app.screens.mind_map.selected(), None, "a pinch is not a tap");
    // And back together: a zoom out.
    let (c0, d0) = (vec2(120.0, 400.0), vec2(300.0, 480.0));
    rig.step(&[Event::Touch(true), finger(3, Started, c0), Event::PointerMoved(c0), Event::PointerDown]);
    rig.step(&[finger(4, Started, d0)]);
    let (c1, d1) = (vec2(180.0, 430.0), vec2(230.0, 450.0));
    for i in 1..=20 {
        let t = i as f32 / 20.0;
        let (c, d) = (c0.lerp(c1, t), d0.lerp(d1, t));
        rig.step(&[finger(3, Moved, c), Event::PointerMoved(c), finger(4, Moved, d)]);
    }
    rig.step(&[
        finger(3, Ended, c1),
        Event::PointerMoved(c1),
        Event::PointerUp,
        Event::PointerLeft,
        finger(4, Ended, d1),
    ]);
    rig.settle(1.0);
    shot(&rig, "81-pinch-together")?;
    let together = rig.app.screens.mind_map.zoom();
    assert!(together < spread * 0.6, "together zooms out: {spread} to {together}");
    Ok(())
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn mindmap_foot_transition() -> Result<(), String> {
    let mut rig = open(false)?;
    // Hint to tools: the glass grows out of the row of buttons.
    rig.click(idea(&rig, 4));
    rig.wait(3);
    shot(&rig, "90-hint-to-tools-a")?;
    rig.wait(4);
    shot(&rig, "90-hint-to-tools-b")?;
    rig.settle(1.5);
    // Tools to typing: the bar widens, one fades, the other rises.
    rig.click(vec2(206.0, 839.0));
    rig.wait(3);
    shot(&rig, "91-tools-to-typing-a")?;
    rig.wait(4);
    shot(&rig, "91-tools-to-typing-b")?;
    rig.settle(1.5);
    shot(&rig, "91-typing")?;
    // Typing to tools: Done.
    rig.click(vec2(375.0, 853.0));
    rig.wait(4);
    shot(&rig, "92-typing-to-tools")?;
    rig.settle(1.5);
    // Tools to the hint: tap the paper.
    rig.click(vec2(206.0, 300.0));
    rig.wait(4);
    shot(&rig, "93-tools-to-hint")?;
    rig.settle(1.5);
    shot(&rig, "93-hint")?;
    // Everything settled: no ghost of the old bar is left.
    assert!(rig.app.screens.mind_map.foot_settled(), "the bar settled");
    Ok(())
}
