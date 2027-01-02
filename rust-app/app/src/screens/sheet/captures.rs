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

/// Turns to sheet `i`, as picking it in the tab's menu does.
fn turn_to(rig: &mut Rig, i: usize) {
    rig.app.screens.sheet.core.grid.show(i);
    rig.settle(2.0);
}

/// The Edit word on the top bar.
fn edit(rig: &mut Rig) {
    let at = rig.app.screens.sheet.rects().edit.center();
    rig.click(at);
    rig.settle(1.2);
    assert!(rig.app.screens.sheet.editing_view(), "Edit turns to the editing view");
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
    edit(&mut rig);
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
    // The backend's chart is on the first sheet, below the cells; its picture
    // is on the second, to the right of them.
    rig.click(rig.app.screens.sheet.rects().done.center());
    rig.settle(1.0);
    assert!(!rig.app.screens.sheet.editing_view(), "Done goes back to reading");
    rig.step(&[Event::PointerMoved(vec2(200.0, 400.0)), Event::Scroll(vec2(-330.0, 600.0))]);
    rig.settle(1.5);
    shot(&rig, "03-backend-chart")?;
    turn_to(&mut rig, 1);
    rig.step(&[Event::PointerMoved(vec2(200.0, 400.0)), Event::Scroll(vec2(-560.0, 0.0))]);
    rig.settle(1.5);
    shot(&rig, "04-backend-picture")?;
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
    let (a, b) = (cell(&rig, 8, 1), cell(&rig, 11, 3));
    rig.press(a);
    rig.drag(a, b, 12);
    rig.release();
    rig.settle(1.5);
    assert_eq!(rig.app.screens.sheet.chosen(), "B9:D12");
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
fn sheet_typing_and_format() -> Result<(), String> {
    let mut rig = open(false, 4, "Budget 2027.xlsx")?;
    // Reading: a second tap on a cell shows its menu, not the keyboard.
    rig.click(cell(&rig, 3, 1));
    rig.settle(0.8);
    rig.click(cell(&rig, 3, 1));
    rig.settle(1.0);
    assert!(!rig.app.screens.sheet.editing(), "reading view does not type");
    shot(&rig, "30-reading-menu")?;
    edit(&mut rig);
    shot(&rig, "30-editing-view")?;
    rig.click(cell(&rig, 3, 1));
    rig.settle(1.0);
    assert!(rig.app.screens.sheet.editing());
    rig.step(&[Event::Text("0".into())]);
    rig.settle(0.3);
    shot(&rig, "31-typed")?;
    let before = rig.app.screens.sheet.cell_text(12, 1);
    rig.key(Key::Enter);
    rig.settle(1.5);
    assert!(!rig.app.screens.sheet.editing(), "Enter wrote it");
    let after = rig.app.screens.sheet.cell_text(12, 1);
    assert_ne!(before, after, "the total follows the edit");
    shot(&rig, "32-written")?;
    // Format: Bold, the first key.
    let dock = rig.app.screens.sheet.rects().dock;
    rig.click(vec2(dock.min.x + 26.4, dock.center().y));
    rig.settle(1.5);
    shot(&rig, "33-format")?;
    rig.click(vec2(60.0, 572.0));
    rig.settle(1.2);
    shot(&rig, "34-format-bold")?;
    assert!(rig.app.screens.sheet.cell_bold(3, 1), "Bold reached the cell");
    rig.key(Key::Escape);
    rig.settle(1.5);
    Ok(())
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn sheet_find_tabs_menus() -> Result<(), String> {
    let mut rig = open(false, 4, "Budget 2027.xlsx")?;
    let r = rig.app.screens.sheet.rects();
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
    rig.key(Key::Escape);
    rig.settle(1.2);
    assert!(!rig.app.screens.sheet.searching());
    // The tab's menu.
    let t = rig.app.screens.sheet.rects().tabs;
    rig.click(t.center());
    rig.settle(1.5);
    shot(&rig, "43-tab-menu")?;
    rig.key(Key::Escape);
    rig.settle(1.5);
    // More.
    let more = rig.app.screens.sheet.rects().more;
    rig.click(more.center());
    rig.settle(1.5);
    shot(&rig, "45-more")?;
    rig.key(Key::Escape);
    rig.settle(1.5);
    Ok(())
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn sheet_many_tabs_and_charts() -> Result<(), String> {
    let mut rig = open(false, 10, "Sales by region.xlsx")?;
    shot(&rig, "50-sales")?;
    let t = rig.app.screens.sheet.rects().tabs;
    rig.click(t.center());
    rig.wait(16);
    shot(&rig, "51-sheet-menu-opening")?;
    rig.settle(1.5);
    shot(&rig, "51-sheet-menu")?;
    rig.key(Key::Escape);
    rig.settle(1.5);
    Ok(())
}

/// The spreadsheet in each glass mode, light and dark: reading, a cell and a
/// range, the editing view with its sheets and menus, Find.
#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn sheet_modes() -> Result<(), String> {
    for mode in ["plain", "legacy", "experimental"] {
        for dark in [false, true] {
            let tag = if dark { format!("{mode}-dark") } else { mode.to_string() };
            let mut rig = open(dark, 4, "Budget 2027.xlsx")?;
            rig.host.ctx.theme.legacy_glass = mode == "legacy";
            rig.host.ctx.theme.experimental_glass = mode == "experimental";
            rig.settle(1.0);
            shot(&rig, &format!("90-rest-{tag}"))?;
            rig.click(cell(&rig, 4, 2));
            rig.settle(1.2);
            shot(&rig, &format!("91-cell-{tag}"))?;
            let (a, b) = (cell(&rig, 8, 1), cell(&rig, 11, 3));
            rig.press(a);
            rig.drag(a, b, 12);
            rig.release();
            rig.park_pointer();
            rig.settle(1.5);
            shot(&rig, &format!("92-range-{tag}"))?;
            edit(&mut rig);
            rig.park_pointer();
            rig.settle(1.0);
            shot(&rig, &format!("93-editing-{tag}"))?;
            let dock = rig.app.screens.sheet.rects().dock;
            rig.click(vec2(dock.min.x + 26.4, dock.center().y));
            rig.park_pointer();
            rig.settle(1.5);
            shot(&rig, &format!("94-format-{tag}"))?;
            rig.key(Key::Escape);
            rig.settle(1.5);
            rig.click(dock.center());
            rig.park_pointer();
            rig.settle(1.5);
            shot(&rig, &format!("95-insert-{tag}"))?;
            rig.key(Key::Escape);
            rig.settle(1.5);
            let done = rig.app.screens.sheet.rects().done;
            rig.click(done.center());
            rig.park_pointer();
            rig.settle(1.5);
            assert!(!rig.app.screens.sheet.editing_view());
            let find = rig.app.screens.sheet.rects().find;
            rig.click(find.center());
            rig.settle(1.0);
            rig.step(&[Event::Text("o".into())]);
            rig.park_pointer();
            rig.settle(1.5);
            shot(&rig, &format!("96-find-{tag}"))?;
            rig.key(Key::Escape);
            rig.settle(1.5);
            let t = rig.app.screens.sheet.rects().tabs;
            rig.click(t.center());
            rig.park_pointer();
            rig.settle(1.5);
            shot(&rig, &format!("97-tabs-{tag}"))?;
            rig.key(Key::Escape);
            rig.settle(1.5);
            let dock = rig.app.screens.sheet.rects().dock;
            rig.click(vec2(dock.min.x + 26.4, dock.center().y));
            rig.park_pointer();
            rig.settle(1.5);
            shot(&rig, &format!("98-info-{tag}"))?;
        }
    }
    Ok(())
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn sheet_touch_pan() -> Result<(), String> {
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
    // A tap on a cell chooses it, and brings it out from under the bars.
    rig.click(cell(&rig, 24, 2));
    rig.settle(1.5);
    assert_eq!(rig.app.screens.sheet.chosen(), "C25");
    shot(&rig, "61-touch-tap")?;
    Ok(())
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn sheet_touch_range() -> Result<(), String> {
    let mut rig = open(false, 4, "Budget 2027.xlsx")?;
    rig.step(&[Event::Touch(true)]);
    // A held finger chooses a range that follows it.
    let (a, b) = (cell(&rig, 9, 1), cell(&rig, 12, 3));
    rig.press(a);
    rig.wait(36);
    rig.drag(a, b, 10);
    shot(&rig, "65-long-press-range")?;
    rig.release();
    rig.settle(1.5);
    let name = rig.app.screens.sheet.chosen();
    println!("range by long press: {name}");
    assert_eq!(name, "B10:D13", "the range follows the finger");
    shot(&rig, "66-range-chosen")?;
    // Drag the bottom right handle one cell further.
    let handle = {
        let s = &rig.app.screens.sheet;
        let r = s.cell_rect(s.rects().view, 12, 3).ok_or("the last cell is on screen")?;
        r.max
    };
    let target = cell(&rig, 14, 4);
    rig.press(handle);
    rig.drag(handle, target, 8);
    rig.release();
    rig.settle(1.0);
    let name = rig.app.screens.sheet.chosen();
    println!("after the handle: {name}");
    assert_eq!(name, "B10:E15", "the handle drags the corner");
    shot(&rig, "67-handle-dragged")?;
    Ok(())
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn sheet_pinch() -> Result<(), String> {
    let mut rig = open(false, 4, "Budget 2027.xlsx")?;
    rig.step(&[Event::Touch(true)]);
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
    assert_eq!(rig.app.screens.sheet.chosen(), "", "a pinch is not a tap");
    shot(&rig, "63-zoomed")?;
    // And back out, past the least zoom.
    let (c0, d0) = (vec2(100.0, 400.0), vec2(320.0, 500.0));
    rig.step(&[
        Event::Touch(true),
        finger(3, TouchPhase::Started, c0),
        Event::PointerMoved(c0),
        Event::PointerDown,
    ]);
    rig.step(&[finger(4, TouchPhase::Started, d0)]);
    let (c1, d1) = (vec2(195.0, 440.0), vec2(215.0, 460.0));
    for i in 1..=30 {
        let t = i as f32 / 30.0;
        let (c, d) = (c0.lerp(c1, t), d0.lerp(d1, t));
        rig.step(&[finger(3, TouchPhase::Moved, c), Event::PointerMoved(c), finger(4, TouchPhase::Moved, d)]);
    }
    rig.step(&[
        finger(3, TouchPhase::Ended, c1),
        Event::PointerMoved(c1),
        Event::PointerUp,
        Event::PointerLeft,
        finger(4, TouchPhase::Ended, d1),
    ]);
    rig.settle(1.0);
    let out = rig.app.screens.sheet.zoom();
    println!("zoom out to {out}");
    assert!((out - 0.4).abs() < 0.01, "the least zoom is 0.4");
    shot(&rig, "64-zoomed-out")?;
    Ok(())
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn sheet_link_and_find_arrows() -> Result<(), String> {
    let mut rig = open(false, 4, "Budget 2027.xlsx")?;
    // A cell with a link shows Open link; it goes to the place.
    rig.click(cell(&rig, 23, 0));
    rig.settle(1.5);
    assert_eq!(rig.app.screens.sheet.chosen(), "A24");
    shot(&rig, "80-link-cell")?;
    let f = rig.app.screens.sheet.rects().formula;
    rig.click(vec2(f.max.x - 50.0, f.center().y));
    rig.settle(2.0);
    assert_eq!(rig.app.screens.sheet.sheet(), 1, "the link went to Summary");
    assert_eq!(rig.app.screens.sheet.chosen(), "A1");
    // Back to Budget, and a search with several hits.
    turn_to(&mut rig, 0);
    rig.click(rig.app.screens.sheet.rects().find.center());
    rig.settle(1.0);
    rig.step(&[Event::Text("o".into())]);
    rig.settle(1.5);
    let n = rig.app.screens.sheet.hits().len();
    assert!(n > 3, "several hits: {n}");
    shot(&rig, "81-find-arrows")?;
    assert_eq!(rig.app.screens.sheet.hit_index(), 0);
    // Previous and Next at the foot.
    let bar = rig.app.screens.sheet.rects().find_bar;
    rig.click(vec2(bar.max.x - 22.0, bar.center().y));
    rig.settle(1.2);
    assert_eq!(rig.app.screens.sheet.hit_index(), 1, "Next went to the second hit");
    rig.click(vec2(bar.max.x - 66.0, bar.center().y));
    rig.settle(1.2);
    assert_eq!(rig.app.screens.sheet.hit_index(), 0, "Previous came back");
    Ok(())
}

/// Milliseconds of the UI thread a frame took, from the host's own timing.
fn ui_ms(rig: &Rig) -> f32 {
    rig.host.info.last.ui_ms
}

fn summary(name: &str, mut ms: Vec<f32>) -> (f32, f32, f32) {
    ms.sort_by(|a, b| a.total_cmp(b));
    let avg = ms.iter().sum::<f32>() / ms.len().max(1) as f32;
    let p95 = ms[(ms.len() * 95 / 100).min(ms.len() - 1)];
    let max = ms.last().copied().unwrap_or(0.0);
    println!("{name}: {} frames, ui avg {avg:.2} ms, p95 {p95:.2} ms, max {max:.2} ms", ms.len());
    (avg, p95, max)
}

#[test]
#[ignore = "renders on the GPU: run with --release for real numbers"]
fn sheet_perf() -> Result<(), String> {
    let mut rig = open(false, 4, "Budget 2027.xlsx")?;
    // The Data sheet: four hundred rows of twenty-six columns.
    turn_to(&mut rig, 2);
    assert_eq!(rig.app.screens.sheet.sheet(), 2);
    rig.step(&[Event::Touch(true)]);
    // A throw down the sheet, frame by frame.
    let mut down = Vec::new();
    let from = vec2(250.0, 700.0);
    rig.press(from);
    for i in 1..=8 {
        rig.move_to(from - vec2(0.0, 55.0 * i as f32));
        down.push(ui_ms(&rig));
    }
    rig.release();
    for _ in 0..150 {
        rig.step(&[]);
        down.push(ui_ms(&rig));
    }
    println!("pan after the throw down: {:?}", rig.app.screens.sheet.pan());
    summary("throw down", down.clone());
    shot(&rig, "70-data-thrown")?;
    // A throw across.
    let mut across = Vec::new();
    let from = vec2(330.0, 500.0);
    rig.press(from);
    for i in 1..=8 {
        rig.move_to(from - vec2(45.0 * i as f32, 0.0));
        across.push(ui_ms(&rig));
    }
    rig.release();
    for _ in 0..150 {
        rig.step(&[]);
        across.push(ui_ms(&rig));
    }
    summary("throw across", across.clone());
    // The wheel.
    let mut wheel = Vec::new();
    for _ in 0..60 {
        rig.step(&[Event::PointerMoved(vec2(200.0, 450.0)), Event::Scroll(vec2(0.0, 24.0))]);
        wheel.push(ui_ms(&rig));
    }
    summary("wheel", wheel.clone());
    // A pinch from 1 to 3.
    let mut pinch = Vec::new();
    let (a0, b0) = (vec2(180.0, 450.0), vec2(230.0, 450.0));
    rig.step(&[finger(1, TouchPhase::Started, a0), Event::PointerMoved(a0), Event::PointerDown]);
    rig.step(&[finger(2, TouchPhase::Started, b0)]);
    let mut last = (a0, b0);
    for i in 1..=40 {
        let k = 1.0 + 0.05 * i as f32;
        let (a, b) = (vec2(205.0 - 25.0 * k, 450.0), vec2(205.0 + 25.0 * k, 450.0));
        rig.step(&[finger(1, TouchPhase::Moved, a), Event::PointerMoved(a), finger(2, TouchPhase::Moved, b)]);
        pinch.push(ui_ms(&rig));
        last = (a, b);
    }
    rig.step(&[
        finger(1, TouchPhase::Ended, last.0),
        Event::PointerMoved(last.0),
        Event::PointerUp,
        Event::PointerLeft,
        finger(2, TouchPhase::Ended, last.1),
    ]);
    summary("pinch", pinch.clone());
    let zoomed = rig.app.screens.sheet.zoom();
    println!("zoom after the pinch: {zoomed}");
    assert!(zoomed > 2.5, "the pinch zoomed the sheet");
    shot(&rig, "71-data-pinched")?;
    // Zoomed right out, a screen holds the most cells.
    let mut out = Vec::new();
    let from = vec2(250.0, 600.0);
    rig.step(&[Event::PointerUp, Event::PointerLeft]);
    rig.settle(0.5);
    let (c0, d0) = (vec2(90.0, 450.0), vec2(330.0, 450.0));
    rig.step(&[finger(5, TouchPhase::Started, c0), Event::PointerMoved(c0), Event::PointerDown]);
    rig.step(&[finger(6, TouchPhase::Started, d0)]);
    for i in 1..=40 {
        let k = 1.0 - 0.02 * i as f32;
        let (a, b) = (vec2(210.0 - 120.0 * k, 450.0), vec2(210.0 + 120.0 * k, 450.0));
        rig.step(&[finger(5, TouchPhase::Moved, a), Event::PointerMoved(a), finger(6, TouchPhase::Moved, b)]);
        out.push(ui_ms(&rig));
    }
    rig.step(&[
        finger(5, TouchPhase::Ended, vec2(210.0, 450.0)),
        Event::PointerUp,
        Event::PointerLeft,
        finger(6, TouchPhase::Ended, vec2(210.0, 450.0)),
    ]);
    println!("zoom after pinching out: {}", rig.app.screens.sheet.zoom());
    rig.press(from);
    for i in 1..=8 {
        rig.move_to(from - vec2(0.0, 40.0 * i as f32));
        out.push(ui_ms(&rig));
    }
    rig.release();
    for _ in 0..120 {
        rig.step(&[]);
        out.push(ui_ms(&rig));
    }
    summary("zoomed out", out.clone());
    shot(&rig, "72-data-zoomed-out")?;
    // 120 frames a second is 8.3 ms: the UI thread must leave the GPU its share.
    let worst = [down, across, wheel, pinch]
        .iter()
        .map(|v| v.iter().sum::<f32>() / v.len() as f32)
        .fold(0.0, f32::max);
    assert!(worst < 8.0, "the average UI frame while moving was {worst:.2} ms");
    Ok(())
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn sheet_filter() -> Result<(), String> {
    let mut rig = open(false, 4, "Budget 2027.xlsx")?;
    // The editing view, where the Filter button sits beside Format and Insert.
    edit(&mut rig);
    shot(&rig, "90-filter-button")?;
    // The panel, on the Category column, every value ticked.
    rig.app.screens.sheet.open_filter();
    rig.settle(1.5);
    assert!(rig.app.screens.sheet.filter_open(), "the panel is up");
    shot(&rig, "91-filter-panel")?;
    // One category kept: the list narrows to it, ticked, and the rest unticked.
    let mut criteria = super::filter::Criteria::default();
    criteria.values = Some([super::filter::fold("Software")].into_iter().collect());
    criteria.text = "Soft".into();
    rig.app.screens.sheet.set_filter(0, criteria);
    rig.settle(1.2);
    shot(&rig, "92-filter-ticks")?;
    // The panel away: the rows the filter leaves out are gone, and so are their
    // numbers, the way Excel hides them.
    rig.app.screens.sheet.close_filter();
    rig.settle(1.2);
    shot(&rig, "93-filter-applied")?;
    assert!(!rig.app.screens.sheet.row_shows(2), "Salaries is hidden");
    assert!(rig.app.screens.sheet.row_shows(4), "Software stays");
    Ok(())
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn sheet_sort() -> Result<(), String> {
    let mut rig = open(false, 4, "Budget 2027.xlsx")?;
    // The filter on Q1 gives the panel its table; the sort is the panel's.
    rig.app.screens.sheet.set_filter(1, super::filter::Criteria::default());
    rig.settle(1.5);
    shot(&rig, "94-before-sort")?;
    rig.app.screens.sheet.sort_table(super::filter::Order::Ascending);
    rig.settle(3.0);
    shot(&rig, "95-sorted")?;
    assert_eq!(
        rig.app.screens.sheet.cell_text(2, 0).as_deref(),
        Some("Misc"),
        "the smallest Q1 comes first"
    );
    Ok(())
}
