//! Renders the sheet screen to `rust-app/captures/sheet-*.png` without a
//! window and scripts it: `cargo test -p artefact-app sheet_ -- --ignored --nocapture`.
//!
//! The screen draws the backend's workbook; most captures give it a workbook
//! of its own (`MockBook`), which carries borders, data bars, links and
//! charts the backend's cells do not.

use rust_glass::input::{Event, Key, TouchPhase};
use rust_glass::prelude::*;

use super::MockBook;
use crate::ArtefactApp;
use crate::capture::{PHONE, Rig, rig_at};
use crate::mock::{DocId, ThemeChoice};
use crate::shell::Route;

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../captures");

fn shot(rig: &Rig, name: &str) -> Result<(), String> {
    rig.save(&format!("{DIR}/sheet-{name}.png"))
}

/// The sheet screen with the screen's own workbook, settled.
fn open(dark: bool, doc: u32, name: &str) -> Result<Rig, String> {
    std::fs::create_dir_all(DIR).map_err(|e| e.to_string())?;
    let mut app = ArtefactApp::at(Route::Sheet(DocId(doc)));
    if dark {
        app.data.theme = ThemeChoice::Dark;
    }
    app.screens.sheet.use_book(Box::new(MockBook::for_document(name)));
    let mut rig = Rig::new(app, PHONE)?;
    rig.step(&[Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))]);
    rig.settle(2.5);
    Ok(rig)
}

fn cell(rig: &Rig, row: u32, col: u32) -> Vec2 {
    let s = &rig.app.screens.sheet;
    s.cell_rect(s.rects().view, row, col).map(|r| r.center()).unwrap_or(vec2(-100.0, -100.0))
}

fn finger(id: u64, phase: TouchPhase, pos: Vec2) -> Event {
    Event::Finger { id, phase, pos }
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn sheet_backend() -> Result<(), String> {
    // The workbook the backend serves, untouched.
    std::fs::create_dir_all(DIR).map_err(|e| e.to_string())?;
    let mut rig = rig_at(Route::Sheet(DocId(4)), false, PHONE)?;
    shot(&rig, "00-backend")?;
    let s = &rig.app.screens.sheet;
    assert!(s.cell_text(0, 0).is_some_and(|t| t == "Item"), "the backend's cells arrived");
    rig.click(cell(&rig, 3, 2));
    rig.settle(1.2);
    shot(&rig, "01-backend-selected")?;
    assert_eq!(rig.app.screens.sheet.chosen(), "C4");
    // An edit goes to the backend and comes back.
    let before = rig.app.screens.sheet.cell_text(3, 2);
    rig.click(cell(&rig, 3, 2));
    rig.settle(0.8);
    assert!(rig.app.screens.sheet.editing(), "a second tap types");
    rig.step(&[Event::Text("1".into())]);
    rig.settle(0.4);
    let done = rig.app.screens.sheet.rects().formula;
    rig.click(vec2(done.max.x - 26.0, done.center().y));
    rig.settle(1.5);
    let after = rig.app.screens.sheet.cell_text(3, 2);
    println!("backend edit: {before:?} -> {after:?}");
    assert_ne!(before, after, "the edit reached the backend and came back");
    shot(&rig, "02-backend-edited")?;
    Ok(())
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn sheet_captures() -> Result<(), String> {
    let mut rig = open(false, 4, "Budget 2027.xlsx")?;
    shot(&rig, "10-rich")?;
    let r = rig.app.screens.sheet.rects();
    println!("view {:?}\nformula {:?}\ndock {:?}", r.view, r.formula, r.dock);
    // A cell.
    rig.click(cell(&rig, 4, 2));
    rig.settle(1.2);
    assert_eq!(rig.app.screens.sheet.chosen(), "C5");
    shot(&rig, "11-cell")?;
    // A whole column, by its letter.
    let v = rig.app.screens.sheet.rects().view;
    rig.click(vec2(cell(&rig, 4, 3).x, v.min.y + 9.0));
    rig.settle(1.2);
    assert_eq!(rig.app.screens.sheet.chosen(), "D:D");
    shot(&rig, "12-column")?;
    // A range, dragged with the mouse.
    let (a, b) = (cell(&rig, 3, 1), cell(&rig, 6, 3));
    rig.press(a);
    rig.drag(a, b, 12);
    rig.release();
    rig.settle(1.5);
    assert_eq!(rig.app.screens.sheet.chosen(), "B4:D7");
    shot(&rig, "13-range")?;
    println!("stats {:?}", rig.app.screens.sheet.stats_words());
    assert!(rig.app.screens.sheet.stats_words().is_some(), "the numbers of the range were read");
    Ok(())
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn sheet_dark() -> Result<(), String> {
    let mut rig = open(true, 4, "Budget 2027.xlsx")?;
    shot(&rig, "20-dark")?;
    rig.click(cell(&rig, 3, 1));
    rig.settle(1.2);
    shot(&rig, "21-dark-cell")?;
    Ok(())
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn sheet_typing_and_dock() -> Result<(), String> {
    let mut rig = open(false, 4, "Budget 2027.xlsx")?;
    rig.click(cell(&rig, 3, 1));
    rig.settle(0.8);
    rig.click(cell(&rig, 3, 1));
    rig.settle(1.0);
    assert!(rig.app.screens.sheet.editing());
    shot(&rig, "30-typing")?;
    rig.step(&[Event::Text("0".into())]);
    rig.settle(0.3);
    shot(&rig, "31-typed")?;
    let before = rig.app.screens.sheet.cell_text(12, 1);
    rig.key(Key::Enter);
    rig.settle(1.5);
    assert!(!rig.app.screens.sheet.editing(), "Enter wrote it");
    let after = rig.app.screens.sheet.cell_text(12, 1);
    println!("total {before:?} -> {after:?}");
    assert_ne!(before, after, "the total follows the edit");
    shot(&rig, "32-written")?;
    // Bold from the dock: the third key.
    let dock = rig.app.screens.sheet.rects().dock;
    rig.click(vec2(dock.min.x + 6.0 + 40.0 * 2.5, dock.center().y));
    rig.settle(1.2);
    assert!(rig.app.screens.sheet.cell_bold(3, 1), "Bold reached the cell");
    shot(&rig, "33-bold")?;
    // Undo, the first key, takes it back.
    rig.click(vec2(dock.min.x + 6.0 + 40.0 * 0.5, dock.center().y));
    rig.settle(1.2);
    assert!(!rig.app.screens.sheet.cell_bold(3, 1), "Undo took the bold back");
    // The Fill menu morphs out of its key.
    rig.click(vec2(dock.min.x + 6.0 + 40.0 * 4.5, dock.center().y));
    rig.wait(14);
    shot(&rig, "34-fill-opening")?;
    rig.settle(1.5);
    shot(&rig, "34-fill")?;
    rig.key(Key::Escape);
    rig.settle(1.5);
    Ok(())
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn sheet_find_tabs_menus() -> Result<(), String> {
    let mut rig = open(false, 4, "Budget 2027.xlsx")?;
    let r = rig.app.screens.sheet.rects();
    // Find: open, type, hit.
    rig.click(r.find.center());
    rig.settle(1.0);
    assert!(rig.app.screens.sheet.searching());
    shot(&rig, "40-find-open")?;
    rig.step(&[Event::Text("mark".into())]);
    rig.settle(1.5);
    assert_eq!(rig.app.screens.sheet.hits(), &[(6, 0)], "Marketing was found");
    shot(&rig, "41-find-hit")?;
    rig.step(&[Event::Text("zzz".into())]);
    rig.settle(1.5);
    shot(&rig, "42-find-none")?;
    rig.click(rig.app.screens.sheet.rects().find.center());
    rig.settle(1.2);
    assert!(!rig.app.screens.sheet.searching());
    // The tabs.
    let t = rig.app.screens.sheet.rects().tabs;
    rig.click(vec2(t.min.x + t.width() * 0.5, t.center().y));
    rig.settle(1.5);
    assert_eq!(rig.app.screens.sheet.sheet(), 1, "the second tab");
    shot(&rig, "43-summary")?;
    // The pie chart is on this sheet; the Data sheet has ten thousand cells.
    rig.click(vec2(t.min.x + t.width() * 0.84, t.center().y));
    rig.settle(1.5);
    assert_eq!(rig.app.screens.sheet.sheet(), 2);
    shot(&rig, "44-data")?;
    // More.
    rig.click(rig.app.screens.sheet.rects().more.center());
    rig.wait(14);
    shot(&rig, "45-more-opening")?;
    rig.settle(1.5);
    shot(&rig, "45-more")?;
    rig.key(Key::Escape);
    rig.settle(1.5);
    Ok(())
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn sheet_many_tabs_and_charts() -> Result<(), String> {
    // Five sheets: a pill and a menu in place of the tabs.
    let mut rig = open(false, 10, "Sales by region.xlsx")?;
    shot(&rig, "50-sales")?;
    let t = rig.app.screens.sheet.rects().tabs;
    rig.click(vec2(t.min.x + 80.0, t.min.y + 22.0));
    rig.wait(16);
    shot(&rig, "51-sheet-menu-opening")?;
    rig.settle(1.5);
    shot(&rig, "51-sheet-menu")?;
    rig.key(Key::Escape);
    rig.settle(1.5);
    Ok(())
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn sheet_touch() -> Result<(), String> {
    let mut rig = open(false, 4, "Budget 2027.xlsx")?;
    rig.step(&[Event::Touch(true)]);
    // One finger pans and throws.
    let from = vec2(250.0, 560.0);
    rig.press(from);
    rig.drag(from, vec2(250.0, 340.0), 8);
    let at_lift = rig.app.screens.sheet.pan();
    rig.release();
    rig.wait(2);
    let early = rig.app.screens.sheet.pan();
    rig.settle(3.0);
    let end = rig.app.screens.sheet.pan();
    println!("pan at lift {at_lift:?}, two frames on {early:?}, at rest {end:?}");
    assert!(at_lift.y < -150.0, "the sheet followed the finger");
    assert!(end.y < at_lift.y - 5.0, "and was thrown on");
    shot(&rig, "60-panned")?;
    assert_eq!(rig.app.screens.sheet.chosen(), "", "a pan chooses nothing");
    // A held finger chooses a range that follows it.
    rig.press(cell(&rig, 14, 1));
    rig.wait(36);
    rig.drag(cell(&rig, 14, 1), cell(&rig, 17, 3), 10);
    shot(&rig, "61-long-press-range")?;
    rig.release();
    rig.settle(1.5);
    let name = rig.app.screens.sheet.chosen();
    println!("range by long press: {name}");
    assert!(name.contains(':'), "a range was chosen: {name}");
    // Two fingers zoom.
    let before = rig.app.screens.sheet.zoom();
    let (a0, b0) = (vec2(150.0, 400.0), vec2(250.0, 480.0));
    rig.step(&[finger(1, TouchPhase::Started, a0), Event::PointerMoved(a0), Event::PointerDown]);
    rig.step(&[finger(2, TouchPhase::Started, b0)]);
    let (a1, b1) = (a0 - vec2(60.0, 40.0), b0 + vec2(60.0, 50.0));
    for i in 1..=20 {
        let t = i as f32 / 20.0;
        let (a, b) = (a0.lerp(a1, t), b0.lerp(b1, t));
        rig.step(&[finger(1, TouchPhase::Moved, a), Event::PointerMoved(a), finger(2, TouchPhase::Moved, b)]);
    }
    shot(&rig, "62-pinch")?;
    rig.step(&[
        finger(1, TouchPhase::Ended, a1),
        Event::PointerMoved(a1),
        Event::PointerUp,
        Event::PointerLeft,
        finger(2, TouchPhase::Ended, b1),
    ]);
    rig.settle(1.0);
    let after = rig.app.screens.sheet.zoom();
    println!("zoom {before} -> {after}");
    assert!(after > before * 1.5, "spreading zooms in");
    shot(&rig, "63-zoomed")?;
    Ok(())
}
