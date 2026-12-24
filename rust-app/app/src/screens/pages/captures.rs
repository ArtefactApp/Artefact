//! Renders the Pages screen to `rust-app/captures` without a window and plays
//! its taps and drags:
//! `cargo test -p artefact-app pages_ -- --ignored --nocapture --test-threads=1`.

use rust_glass::input::Event;
use rust_glass::prelude::*;

use super::{Format, Mode};
use crate::ArtefactApp;
use crate::backend::{Fetch, MockBackend};
use crate::capture::{PHONE, Rig};
use crate::mock::{DocId, DocKind, Document, Stamp};
use crate::shell::Route;

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../captures");

fn shoot(rig: &Rig, name: &str) -> Result<(), String> {
    std::fs::create_dir_all(DIR).map_err(|e| e.to_string())?;
    rig.save(&format!("{DIR}/pages-{name}.png"))
}

/// A rig on Pages of `doc`, opened in `mode` at `page`.
fn rig(doc: u32, page: usize, mode: Mode, dark: bool, size: (u32, u32, f32)) -> Result<Rig, String> {
    let mut app = ArtefactApp::over_home(Route::Pages(DocId(doc)));
    app.screens.pages.open(DocId(doc), page, mode);
    app.screens.pages.set_output_dir(std::path::PathBuf::from(DIR).join("pages-output"));
    if dark {
        app.data.theme = crate::mock::ThemeChoice::Dark;
    }
    let mut r = Rig::new(app, size)?;
    r.step(&[Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))]);
    r.settle(3.0);
    // Pictures come from a thread: give them their moment.
    for _ in 0..30 {
        r.wait(2);
        std::thread::sleep(std::time::Duration::from_millis(8));
    }
    r.settle(2.0);
    Ok(r)
}

fn card(r: &Rig, page: usize) -> Vec2 {
    r.app.screens.pages.seen.iter().find(|c| c.0 == page).map(|c| c.1.center()).unwrap_or_else(|| {
        panic!("page {page} is not on screen: {:?}", r.app.screens.pages.seen.iter().map(|c| c.0).collect::<Vec<_>>())
    })
}

fn visible(r: &Rig) -> Vec<usize> {
    r.app.screens.pages.seen.iter().map(|c| c.0).collect()
}

/// Lets the worker threads and the edits land.
fn land(r: &mut Rig) {
    for _ in 0..40 {
        r.wait(3);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    r.settle(2.0);
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn pages_viewing() -> Result<(), String> {
    for (dark, tag) in [(false, ""), (true, "-dark")] {
        let mut r = rig(1, 1, Mode::Viewing, dark, PHONE)?;
        shoot(&r, &format!("viewing{tag}"))?;
        // Down the list.
        r.scroll(vec2(206.0, 500.0), 700.0);
        land(&mut r);
        shoot(&r, &format!("viewing-scrolled{tag}"))?;
        // A tap goes to the page and closes the screen.
        r.scroll(vec2(206.0, 500.0), -3000.0);
        land(&mut r);
        let at = card(&r, 3);
        r.click(at);
        r.settle(2.0);
        assert_eq!(r.app.screens.pages.take_jump(), Some(3), "the tapped page");
        println!("route after the tap: {:?}", r.app.nav.current());
        assert_ne!(r.app.nav.current(), Route::Pages(DocId(1)));
    }
    Ok(())
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn pages_landscape_and_slides() -> Result<(), String> {
    // A deck: sixteen by nine pages; and the phone turned on its side.
    let r = rig(5, 0, Mode::Viewing, false, PHONE)?;
    shoot(&r, "slides")?;
    let r = rig(1, 0, Mode::Viewing, false, (1784, 824, 2.0))?;
    shoot(&r, "landscape")?;
    assert_eq!(visible(&r).len() % 4, 0, "four columns sideways: {:?}", visible(&r));
    Ok(())
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn pages_organize() -> Result<(), String> {
    for (dark, tag) in [(false, ""), (true, "-dark")] {
        let mut r = rig(1, 0, Mode::Organizing, dark, PHONE)?;
        assert_eq!(r.app.screens.pages.ticked(), vec![0], "organizing starts with the page being read ticked");
        shoot(&r, &format!("organize{tag}"))?;
        // Tick two more.
        for p in [1, 2] {
            let at = card(&r, p);
            r.click(at);
            r.settle(1.0);
        }
        assert_eq!(r.app.screens.pages.ticked(), vec![0, 1, 2]);
        shoot(&r, &format!("organize-selected{tag}"))?;
        // Turn them right: the pages swap their sizes.
        let before = visible(&r).len();
        r.click(vec2(330.0, 840.0));
        r.wait(60);
        shoot(&r, &format!("organize-rotate-alert{tag}"))?;
        r.click(vec2(273.0, 480.0));
        land(&mut r);
        shoot(&r, &format!("organize-rotated{tag}"))?;
        let _ = before;
        // Delete asks first.
        r.click(vec2(206.0, 840.0));
        r.wait(80);
        shoot(&r, &format!("organize-delete-alert{tag}"))?;
        r.click(vec2(244.0, 484.0));
        land(&mut r);
        shoot(&r, &format!("organize-deleted{tag}"))?;
        println!("pages after delete: {}", r.app.screens.pages.page_count());
    }
    Ok(())
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn pages_undo_menu() -> Result<(), String> {
    let mut r = rig(1, 0, Mode::Organizing, false, PHONE)?;
    // Move a page, so there is something to undo, by dragging it.
    let from = card(&r, 0);
    let to = card(&r, 3);
    r.press(from);
    r.wait(40);
    r.drag(from, to, 20);
    r.wait(10);
    r.release();
    r.wait(60);
    r.click(vec2(273.0, 480.0));
    land(&mut r);
    // The Undo button appears at the far end.
    shoot(&r, "undo-button")?;
    r.click(vec2(380.0, 26.0));
    r.wait(80);
    shoot(&r, "undo-menu")?;
    // Undo.
    r.click(vec2(300.0, 82.0));
    land(&mut r);
    shoot(&r, "undone")?;
    Ok(())
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn pages_drag_reorder() -> Result<(), String> {
    for (dark, tag) in [(false, ""), (true, "-dark")] {
        let mut r = rig(1, 0, Mode::Viewing, dark, PHONE)?;
        let from = card(&r, 1);
        let to = card(&r, 4);
        // A finger: held still, then moved. The grid does not scroll under it.
        r.step(&[Event::Touch(true)]);
        r.press(from);
        r.wait(40);
        shoot(&r, &format!("drag-held{tag}"))?;
        r.drag(from, to, 24);
        r.wait(20);
        shoot(&r, &format!("drag-carried{tag}"))?;
        r.release();
        // The page shows in its new place while the question is asked.
        r.wait(60);
        shoot(&r, &format!("drag-confirm{tag}"))?;
        // The pictures went with their pages: the new second card is the old third,
        // which has a chart. (They are not drawn again from the unchanged document.)
        println!("held while asked: {}", r.app.screens.pages.held_pictures());
        r.click(vec2(273.0, 480.0));
        land(&mut r);
        shoot(&r, &format!("drag-dropped{tag}"))?;
        let info = match r.app.data.backend.info(DocId(1)) {
            Fetch::Ready(i) => i,
            other => return Err(format!("{other:?}")),
        };
        assert_eq!(info.undo.as_deref(), Some("Move page"), "the move reached the backend");
    }
    Ok(())
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn pages_drag_scrolls_at_the_edge() -> Result<(), String> {
    // Twelve pages: more than the screen holds.
    let mut r = rig(1, 0, Mode::Viewing, false, PHONE)?;
    r.step(&[Event::Touch(true)]);
    let first = visible(&r);
    let from = card(&r, 0);
    r.press(from);
    r.wait(40);
    r.drag(from, vec2(206.0, 520.0), 12);
    // Down to the bottom edge, and hold there.
    r.drag(vec2(206.0, 520.0), vec2(206.0, 870.0), 16);
    let mut frames = Vec::new();
    for i in 0..120 {
        r.wait(1);
        if i % 12 == 0 {
            frames.push(r.grab(0.0, 0.2));
        }
    }
    crate::capture::sheet(&frames, 5, &format!("{DIR}/pages-drag-autoscroll.png"))?;
    shoot(&r, "drag-at-bottom")?;
    let later = visible(&r);
    println!("on screen before {first:?} and after {later:?}");
    assert!(later.iter().min() > first.iter().min(), "the grid scrolled under the carried page");
    r.release();
    land(&mut r);
    shoot(&r, "drag-at-bottom-dropped")?;
    Ok(())
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn pages_long_press_menu() -> Result<(), String> {
    for (dark, tag) in [(false, ""), (true, "-dark")] {
        let mut r = rig(1, 0, Mode::Viewing, dark, PHONE)?;
        // No finger movement: the menu opens under the finger.
        let at = card(&r, 1);
        r.step(&[Event::Touch(true)]);
        r.press(at);
        r.wait(60);
        r.release();
        r.wait(50);
        shoot(&r, &format!("menu{tag}"))?;
        // Choose "Select pages": organizing, with that page ticked. The title,
        // the lead button and the bar change over, frame by frame.
        r.click(vec2(195.0, 197.0));
        // The choice runs once the menu has folded back into its place.
        r.wait(16);
        let mut frames = Vec::new();
        for _ in 0..21 {
            r.wait(1);
            frames.push(r.grab(0.0, 0.2));
        }
        crate::capture::sheet(&frames, 7, &format!("{DIR}/pages-select-transition{tag}.png"))?;
        land(&mut r);
        assert_eq!(r.app.screens.pages.mode(), Mode::Organizing);
        assert_eq!(r.app.screens.pages.ticked(), vec![1]);
        shoot(&r, &format!("menu-selected{tag}"))?;
        // Done goes back to looking, with the ticks gone.
        r.click(vec2(30.0, 26.0));
        land(&mut r);
        assert_eq!(r.app.screens.pages.mode(), Mode::Viewing);
        assert!(r.app.screens.pages.ticked().is_empty());
    }
    Ok(())
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn pages_insert_sheet() -> Result<(), String> {
    let mut r = rig(1, 2, Mode::Organizing, false, PHONE)?;
    // Insert Page, the first of the bar.
    r.click(vec2(82.0, 840.0));
    r.wait(80);
    shoot(&r, "insert-sheet")?;
    let before = r.app.screens.pages.page_count();
    // "Blank page", the first row.
    r.click(vec2(150.0, 699.0));
    land(&mut r);
    shoot(&r, "insert-done")?;
    println!("pages {} -> {}", before, r.app.screens.pages.page_count());
    assert_eq!(r.app.screens.pages.page_count(), before + 1);
    Ok(())
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn pages_export_images() -> Result<(), String> {
    let mut r = rig(1, 0, Mode::PickImages(Format::Png), false, PHONE)?;
    shoot(&r, "export-pick")?;
    for p in [1, 2] {
        let at = card(&r, p);
        r.click(at);
        r.settle(1.0);
    }
    shoot(&r, "export-picked")?;
    // Save, the first of the bar.
    r.click(vec2(206.0 - 31.0 + 6.0, 840.0));
    r.wait(30);
    shoot(&r, "export-saving")?;
    land(&mut r);
    let dir = std::path::PathBuf::from(DIR).join("pages-output");
    let mut files: Vec<_> = std::fs::read_dir(&dir).map_err(|e| e.to_string())?.flatten().collect();
    files.sort_by_key(|f| f.file_name());
    println!("written: {:?}", files.iter().map(|f| f.file_name()).collect::<Vec<_>>());
    assert!(files.iter().filter(|f| f.file_name().to_string_lossy().ends_with(".png")).count() >= 3);
    Ok(())
}

#[test]
#[ignore = "renders on the GPU"]
fn pages_a_long_document_only_loads_what_is_near() -> Result<(), String> {
    let docs = vec![Document {
        id: DocId(1),
        name: "Long.pdf".into(),
        kind: DocKind::Pdf,
        pages: 400,
        size_kb: 9000,
        modified: Stamp::NOW,
        starred: false,
        folder: "Documents".into(),
    }];
    let mut app = ArtefactApp::over_home(Route::Pages(DocId(1)));
    app.data.backend = Box::new(MockBackend::with_documents(docs));
    app.screens.pages.open(DocId(1), 0, Mode::Viewing);
    let mut r = Rig::new(app, PHONE)?;
    r.step(&[Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))]);
    r.settle(3.0);
    land(&mut r);
    let held = r.app.screens.pages.held_pictures();
    println!("pictures held at the top of 400 pages: {held}");
    assert!(held <= 24, "only the screen and a margin: {held}");
    // A long way down: the pictures at the top are let go.
    for _ in 0..40 {
        r.scroll(vec2(206.0, 500.0), 1400.0);
    }
    land(&mut r);
    shoot(&r, "long-document")?;
    let held = r.app.screens.pages.held_pictures();
    println!("pictures held far down: {held}, on screen {:?}", visible(&r));
    assert!(held <= 64);
    Ok(())
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn pages_loading_and_touch_scroll() -> Result<(), String> {
    // The first frames: paper where the pictures are still coming.
    let mut app = ArtefactApp::over_home(Route::Pages(DocId(1)));
    app.screens.pages.open(DocId(1), 0, Mode::Viewing);
    let mut r = Rig::new(app, PHONE)?;
    r.step(&[Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))]);
    r.wait(24);
    let mut frames = Vec::new();
    for _ in 0..14 {
        r.wait(2);
        std::thread::sleep(std::time::Duration::from_millis(12));
        frames.push(r.grab(60.0, 0.3));
    }
    crate::capture::sheet(&frames, 7, &format!("{DIR}/pages-loading-frames.png"))?;
    land(&mut r);

    // A finger that swipes scrolls the grid: no page is taken, none opened.
    r.step(&[Event::Touch(true)]);
    let from = vec2(300.0, 600.0);
    let first = visible(&r);
    r.press(from);
    r.drag(from, vec2(300.0, 200.0), 8);
    r.release();
    land(&mut r);
    shoot(&r, "touch-scrolled")?;
    println!("on screen before {first:?}, after the swipe {:?}", visible(&r));
    assert!(visible(&r).iter().min() > first.iter().min(), "the swipe scrolled the grid");
    assert_eq!(r.app.nav.current(), Route::Pages(DocId(1)), "a swipe is not a tap");
    assert!(r.app.screens.pages.take_jump().is_none());
    Ok(())
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn pages_move_can_be_refused() -> Result<(), String> {
    let mut r = rig(1, 0, Mode::Viewing, false, PHONE)?;
    let (from, to) = (card(&r, 1), card(&r, 4));
    r.press(from);
    r.wait(40);
    r.drag(from, to, 20);
    r.release();
    r.wait(60);
    // "Cancel": the page goes back, and the backend never heard of it.
    r.click(vec2(138.0, 480.0));
    land(&mut r);
    shoot(&r, "move-refused")?;
    let info = match r.app.data.backend.info(DocId(1)) {
        Fetch::Ready(i) => i,
        other => return Err(format!("{other:?}")),
    };
    assert_eq!(info.undo, None, "nothing was done to the document");
    Ok(())
}
