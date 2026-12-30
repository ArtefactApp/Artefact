//! Renders the viewer to `rust-app/captures` without a window and plays what
//! a person does with it: open, tap, scroll and throw, pinch with two
//! fingers, double tap, the menus, the modes, a protected file.
//! `cargo test -p artefact-app viewer_ -- --ignored --nocapture`.

use rust_glass::input::TouchPhase::{Ended, Moved, Started};
use rust_glass::input::{Event, Key};
use rust_glass::prelude::*;

use super::View;
use super::canvas::Mode;
use crate::ArtefactApp;
use crate::capture::{PHONE, Rig};
use crate::mock::DocId;
use crate::shell::Route;

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../captures");

#[test]
#[ignore = "offscreen tablet capture"]
fn selection_hold_and_drag() -> Result<(), String> {
    let mut rig = start_sized(1, true, (1024, 720), 24.0, 18.0, None)?;
    let crate::backend::Fetch::Ready(text) = rig.app.data.backend.page_text(DocId(1), 0) else {
        panic!("sample text missing");
    };
    let map = rig.app.screens.viewer.canvas.map();
    let start = text.lines().nth(1).unwrap().start;
    let point = |i: usize| {
        let r = text.glyphs[start + i].rect;
        map.to_screen(0, vec2((r.x0 + r.x1) * 0.5, (r.y0 + r.y1) * 0.5))
    };
    let (first, at, last) = (point(1), point(11), point(17));
    hold(&mut rig, at, 40);
    assert_eq!(rig.app.screens.viewer.select.selected_text().as_deref(), Some("keeps"));
    rig.step(&[finger(9, Moved, last), Event::PointerMoved(last)]);
    assert!(rig.app.screens.viewer.select.selected_text().unwrap().starts_with("keeps "));
    save(&rig, "hold-drag")?;
    rig.step(&[finger(9, Moved, first), Event::PointerMoved(first)]);
    rig.step(&[finger(9, Ended, first), Event::PointerUp]);
    rig.wait(30);
    assert_eq!(rig.app.screens.viewer.select.selected_text().as_deref(), Some("Artefact keeps"));
    save(&rig, "hold-reversed")
}


fn start(doc: u32, dark: bool) -> Result<Rig, String> {
    let mut app = ArtefactApp::new();
    if dark {
        app.data.theme = crate::mock::ThemeChoice::Dark;
    }
    app.nav.push(Route::Viewer(DocId(doc)));
    let mut rig = Rig::new(app, PHONE)?;
    rig.host.ctx.set_insets([0.0, 28.0, 0.0, 18.0, 0.0]);
    rig.step(&[Event::Touch(true), Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))]);
    pump(&mut rig, 3.5);
    Ok(rig)
}

/// Runs frames, in real time too, until the tiles are in and nothing moves.
fn pump(rig: &mut Rig, seconds: f64) {
    let end = std::time::Instant::now() + std::time::Duration::from_secs_f64(seconds + 3.0);
    let mut frames = 0.0;
    loop {
        rig.step(&[]);
        frames += crate::capture::DT;
        let pending = rig.app.screens.viewer.canvas().pending_tiles();
        let moving = rig.app.screens.viewer.canvas().is_moving();
        if (frames >= seconds && pending == 0 && !moving) || std::time::Instant::now() > end {
            break;
        }
        if pending > 0 {
            std::thread::sleep(std::time::Duration::from_millis(4));
        }
    }
    rig.settle(1.0);
}

fn save(rig: &Rig, name: &str) -> Result<(), String> {
    let path = format!("{DIR}/viewer-{name}.png");
    rig.save(&path)?;
    println!("{path}");
    Ok(())
}

fn finger(id: u64, phase: rust_glass::input::TouchPhase, pos: Vec2) -> Event {
    Event::Finger { id, phase, pos }
}

fn tap(rig: &mut Rig, at: Vec2) {
    rig.step(&[finger(9, Started, at), Event::PointerMoved(at), Event::PointerDown]);
    rig.step(&[finger(9, Ended, at), Event::PointerUp]);
}

/// One finger from `from` to `to` in `frames` frames, lifted at the end.
fn swipe(rig: &mut Rig, from: Vec2, to: Vec2, frames: usize) {
    rig.step(&[finger(7, Started, from), Event::PointerMoved(from), Event::PointerDown]);
    for i in 1..=frames {
        let p = from.lerp(to, i as f32 / frames as f32);
        rig.step(&[finger(7, Moved, p), Event::PointerMoved(p)]);
    }
    rig.step(&[finger(7, Ended, to), Event::PointerUp]);
}

#[test]
#[ignore = "offscreen tablet capture"]
fn selection_handles_cross() -> Result<(), String> {
    let mut rig = start_sized(1, false, (1024, 720), 24.0, 18.0, None)?;
    let crate::backend::Fetch::Ready(text) = rig.app.data.backend.page_text(DocId(1), 0) else {
        panic!("sample text missing");
    };
    let map = rig.app.screens.viewer.canvas.map();
    let bounds = |i: usize| {
        let r = text.glyphs[i].rect;
        map.rect_to_screen(0, Rect::from_min_size(vec2(r.x0, r.y0), vec2(r.width(), r.height())))
    };
    let start = text.lines().nth(1).unwrap().start;
    let at = bounds(start + 2).center();
    let handle = bounds(start).min - Vec2::splat(9.0);
    let target = handle + (bounds(start + 12).center() - bounds(start).center());
    hold(&mut rig, at, 40);
    rig.step(&[finger(9, Ended, at), Event::PointerUp]);
    rig.wait(30);
    assert_eq!(rig.app.screens.viewer.select.selected_text().as_deref(), Some("Artefact"));
    save(&rig, "handles-before")?;
    swipe(&mut rig, handle, target, 12);
    rig.wait(30);
    assert_eq!(rig.app.screens.viewer.select.selected_text().unwrap().trim(), "keep");
    save(&rig, "handles-crossed")
}

/// Two fingers about `center` from `d0` apart to `d1` apart.
fn pinch(rig: &mut Rig, center: Vec2, d0: f32, d1: f32, frames: usize, lift: bool) {
    let (a0, b0) = (center - vec2(0.0, d0 * 0.5), center + vec2(0.0, d0 * 0.5));
    rig.step(&[finger(1, Started, a0), Event::PointerMoved(a0), Event::PointerDown]);
    rig.step(&[finger(2, Started, b0)]);
    let mut last = (a0, b0);
    for i in 1..=frames {
        let d = d0 + (d1 - d0) * i as f32 / frames as f32;
        let (a, b) = (center - vec2(0.0, d * 0.5), center + vec2(0.0, d * 0.5));
        rig.step(&[finger(1, Moved, a), Event::PointerMoved(a), finger(2, Moved, b)]);
        last = (a, b);
    }
    if lift {
        rig.step(&[finger(1, Ended, last.0), Event::PointerUp, finger(2, Ended, last.1)]);
    }
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn viewer_captures() -> Result<(), String> {
    std::fs::create_dir_all(DIR).map_err(|e| e.to_string())?;
    for dark in [false, true] {
        let rig = start(1, dark)?;
        save(&rig, if dark { "01-open-dark" } else { "01-open" })?;
    }

    // A tap hides the bars, another brings them back.
    let mut rig = start(1, false)?;
    tap(&mut rig, vec2(206.0, 500.0));
    pump(&mut rig, 1.0);
    assert!(!rig.app.screens.viewer.bars_shown(), "a tap hides the bars");
    save(&rig, "02-bars-hidden")?;
    tap(&mut rig, vec2(206.0, 500.0));
    pump(&mut rig, 1.0);
    assert!(rig.app.screens.viewer.bars_shown(), "a second tap shows them");

    // A throw: the pages glide on and slow down, the scrubber shows.
    swipe(&mut rig, vec2(206.0, 700.0), vec2(206.0, 380.0), 6);
    rig.wait(8);
    save(&rig, "03-throw-moving")?;
    let moving = rig.app.screens.viewer.canvas().is_moving();
    assert!(moving, "a throw keeps moving after the finger lifts");
    pump(&mut rig, 0.6);
    save(&rig, "04-throw-settled-scrubber")?;
    let page = rig.app.screens.viewer.canvas().current_page();
    assert!(page >= 1, "the throw went down the document (page {page})");

    // Pulled past the top, the pages give and spring back.
    let mut rig = start(1, false)?;
    rig.step(&[
        finger(7, Started, vec2(206.0, 300.0)),
        Event::PointerMoved(vec2(206.0, 300.0)),
        Event::PointerDown,
    ]);
    for i in 1..=12 {
        let p = vec2(206.0, 300.0 + 25.0 * i as f32);
        rig.step(&[finger(7, Moved, p), Event::PointerMoved(p)]);
    }
    save(&rig, "05-rubber-band")?;
    rig.step(&[finger(7, Ended, vec2(206.0, 600.0)), Event::PointerUp]);
    pump(&mut rig, 0.8);
    assert!(rig.app.screens.viewer.canvas().at_start(), "it springs back to the top");

    // Two fingers spread: a zoom about them. Mid-pinch the old pixels stand
    // in, then the sharp tiles come.
    pinch(&mut rig, vec2(160.0, 300.0), 80.0, 260.0, 18, false);
    save(&rig, "06-pinch-held")?;
    let z = rig.app.screens.viewer.canvas().zoom();
    assert!(z > 2.5, "the spread zoomed in to {z}");
    rig.step(&[finger(1, Ended, vec2(160.0, 170.0)), Event::PointerUp, finger(2, Ended, vec2(160.0, 430.0))]);
    pump(&mut rig, 1.0);
    save(&rig, "07-pinch-sharp")?;
    println!(
        "tiles held: {} images, {:.1} MB",
        rig.app.screens.viewer.canvas().pending_tiles(),
        rig.app.screens.viewer.canvas().tile_bytes() as f64 / 1048576.0
    );

    // Pinched far out: zoom springs back to the limit.
    pinch(&mut rig, vec2(206.0, 450.0), 300.0, 10.0, 24, true);
    pump(&mut rig, 1.0);
    let z = rig.app.screens.viewer.canvas().zoom();
    assert!(z >= super::canvas::MIN_ZOOM - 1e-3, "zoom stays within its limit: {z}");
    save(&rig, "08-pinched-out")?;

    // A double tap zooms to 2.5 about the tap, another back to fit.
    let mut rig = start(1, false)?;
    tap(&mut rig, vec2(120.0, 400.0));
    rig.wait(3);
    tap(&mut rig, vec2(120.0, 400.0));
    pump(&mut rig, 1.0);
    let z = rig.app.screens.viewer.canvas().zoom();
    assert!((z - 2.5).abs() < 0.01, "double tap zooms to 2.5: {z}");
    save(&rig, "09-double-tap")?;

    // The More menu, and Markup's palette; Escape leaves Markup.
    let mut rig = start(1, false)?;
    tap(&mut rig, vec2(374.0, 66.0));
    rig.wait(70);
    save(&rig, "10-more-menu")?;
    rig.key(Key::Escape);
    pump(&mut rig, 1.0);
    tap(&mut rig, vec2(56.0, 840.0));
    rig.wait(70);
    save(&rig, "11-markup")?;
    rig.key(Key::Escape);
    pump(&mut rig, 1.0);
    assert!(!rig.app.screens.viewer.markup_on(), "Escape leaves Markup");

    // Go to page.
    rig.app.screens.viewer.go_to = true;
    rig.wait(40);
    save(&rig, "12-go-to-page")?;
    rig.step(&[Event::Text("7".into())]);
    rig.key(Key::Enter);
    pump(&mut rig, 1.0);
    assert_eq!(rig.app.screens.viewer.canvas().current_page(), 6, "Go to page 7");
    save(&rig, "13-page-7")?;

    // Find: the search button stretches into a bar, matches are painted.
    let mut rig = start(1, false)?;
    rig.app.screens.viewer.find.start();
    rig.wait(40);
    rig.step(&[Event::Text("glass".into())]);
    pump(&mut rig, 1.5);
    rig.wait(30);
    save(&rig, "26-find")?;
    rig.key(Key::Escape);
    pump(&mut rig, 1.0);

    // A long press selects a word: handles, and Copy / Share above it.
    let at = vec2(150.0, 268.0);
    rig.step(&[finger(9, Started, at), Event::PointerMoved(at), Event::PointerDown]);
    rig.wait(40);
    rig.step(&[finger(9, Ended, at), Event::PointerUp]);
    pump(&mut rig, 0.6);
    println!("selected: {}", rig.app.screens.viewer.select.is_active());
    save(&rig, "27-selection")?;

    // Single page and two pages, Night Mode.
    let mut rig = start(1, false)?;
    rig.app.screens.viewer.canvas_mut().set_mode(Mode::Single);
    pump(&mut rig, 1.0);
    save(&rig, "14-single-page")?;
    swipe(&mut rig, vec2(330.0, 450.0), vec2(150.0, 450.0), 6);
    pump(&mut rig, 1.0);
    assert_eq!(rig.app.screens.viewer.canvas().current_page(), 1, "a swipe turns one page");
    save(&rig, "15-single-page-turned")?;
    rig.app.screens.viewer.canvas_mut().set_mode(Mode::TwoPages);
    pump(&mut rig, 1.0);
    save(&rig, "16-two-pages")?;
    rig.app.screens.viewer.canvas_mut().set_mode(Mode::Continuous);
    rig.app.screens.viewer.night = true;
    pump(&mut rig, 1.0);
    save(&rig, "17-night")?;

    // View settings and Reading Mode.
    let mut rig = start(1, false)?;
    rig.app.screens.viewer.sheets.settings = true;
    rig.wait(50);
    save(&rig, "18-view-settings")?;
    rig.app.screens.viewer.sheets.settings = false;
    super::set_view(&mut rig.app.screens.viewer, true, None);
    pump(&mut rig, 1.5);
    assert_eq!(rig.app.screens.viewer.view(), View::Reading);
    save(&rig, "19-reading")?;

    // Read aloud: the bar and the marked paragraph and word.
    let mut rig = start(1, false)?;
    rig.app.screens.viewer.aloud = Some(super::aloud::Aloud::new(0, None));
    pump(&mut rig, 2.0);
    rig.wait(60);
    assert!(rig.app.screens.viewer.aloud.as_ref().is_some_and(|a| a.highlight().is_some()), "a paragraph is marked");
    save(&rig, "19b-read-aloud")?;
    rig.app.screens.viewer.aloud = None;

    // Present (decks open in the office screen now; any document presents).
    let mut rig = start(1, false)?;
    save(&rig, "20-before-present")?;
    rig.app.screens.viewer.present.enter(&mut rig.host.ctx, 0);
    rig.app.screens.viewer.view = View::Present;
    pump(&mut rig, 1.0);
    save(&rig, "21-present")?;
    tap(&mut rig, vec2(330.0, 450.0));
    pump(&mut rig, 1.0);
    assert_eq!(rig.app.screens.viewer.present.page(), 1, "a tap on the right goes on");
    save(&rig, "22-present-next")?;

    // A protected file: the password prompt, a wrong one, the right one.
    let mut rig = start(99, false)?;
    rig.wait(40);
    save(&rig, "23-password")?;
    rig.step(&[Event::Text("nope".into())]);
    rig.key(Key::Enter);
    pump(&mut rig, 1.0);
    rig.wait(30);
    save(&rig, "24-password-wrong")?;
    rig.step(&[Event::Text("artefact".into())]);
    rig.key(Key::Enter);
    pump(&mut rig, 2.0);
    save(&rig, "25-unlocked")?;
    Ok(())
}

#[test]
#[ignore = "renders the tablet viewer offscreen"]
fn tablet_navigation() -> Result<(), String> {
    use rust_glass::input::Modifiers;
    let mut rig = start_sized(1, false, (1024, 720), 24.0, 18.0, None)?;
    rig.app.data.prefs.shortcuts = true;
    let ctrl = Modifiers { ctrl: true, command: true, ..Default::default() };
    rig.step(&[Event::Modifiers(ctrl), Event::Key(Key::Char('g')), Event::Modifiers(Modifiers::default())]);
    rig.wait(45);
    assert!(rig.app.screens.viewer.go_to);
    rig.step(&[Event::Text("2".into())]);
    rig.wait(12);
    save(&rig, "tablet-jump")?;
    rig.key(Key::Enter);
    rig.wait(40);
    assert_eq!(rig.app.screens.viewer.page(), 1);
    save(&rig, "tablet-page")?;
    rig.key(Key::Home);
    rig.wait(10);
    assert_eq!(rig.app.screens.viewer.page(), 0);
    Ok(())
}

/// The viewer on a phone `w` by `h` points with the status bar `top` and the
/// navigation bar `foot` points tall (20 is Android's gesture bar, 48 its
/// three buttons).
fn start_sized(
    doc: u32,
    dark: bool,
    (w, h): (u32, u32),
    top: f32,
    foot: f32,
    name: Option<&str>,
) -> Result<Rig, String> {
    let mut app = ArtefactApp::new();
    if dark {
        app.data.theme = crate::mock::ThemeChoice::Dark;
    }
    if let Some(n) = name
        && let Some(d) = app.data.documents.iter_mut().find(|d| d.id == DocId(doc))
    {
        d.name = n.to_string();
    }
    app.nav.push(Route::Viewer(DocId(doc)));
    let mut rig = Rig::new(app, (w * 2, h * 2, 2.0))?;
    rig.host.ctx.set_insets([0.0, top, 0.0, foot, 0.0]);
    rig.step(&[Event::Touch(true), Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))]);
    pump(&mut rig, 3.5);
    Ok(rig)
}

/// The viewer at rest, to compare one to one with the owner's iPhone
/// screenshots (a 428 by 926 point screen), on the sizes Android phones have,
/// in light and dark, with a long name, scrolled, and with its menus out.
#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn viewer_shell_rest() -> Result<(), String> {
    std::fs::create_dir_all(DIR).map_err(|e| e.to_string())?;
    let iphone = (428, 926);
    for (dark, name) in [(false, "40-rest-428"), (true, "41-rest-428-dark")] {
        let rig = start_sized(1, dark, iphone, 47.0, 20.0, None)?;
        save(&rig, name)?;
    }
    let rig = start_sized(1, false, (402, 874), 62.0, 34.0, None)?;
    save(&rig, "42-rest-402")?;
    let rig = start_sized(1, false, (360, 780), 24.0, 16.0, None)?;
    save(&rig, "43-rest-360")?;
    let long = "Quarterly budget review and forecast for 2026, final draft.pdf";
    let rig = start_sized(1, false, (360, 780), 24.0, 16.0, Some(long))?;
    save(&rig, "44-long-name-360")?;
    let rig = start_sized(1, true, (412, 892), 28.0, 48.0, Some(long))?;
    save(&rig, "45-long-name-412-dark-3button")?;
    // Documents hide the status bar: the bar keeps to the safe area (here a
    // camera cutout), as Preview's.
    let rig = start_sized(1, false, (412, 892), 26.0, 20.0, None)?;
    save(&rig, "45b-no-status-bar-412")?;

    // Scrolled: the page indicator under the bar, the scrubber's grip.
    let mut rig = start_sized(1, false, iphone, 47.0, 20.0, None)?;
    swipe(&mut rig, vec2(214.0, 700.0), vec2(214.0, 420.0), 14);
    pump(&mut rig, 0.5);
    swipe(&mut rig, vec2(214.0, 420.0), vec2(214.0, 480.0), 10);
    rig.wait(60);
    save(&rig, "46-scrolled-428")?;
    assert!(rig.app.screens.viewer.bars_shown(), "scrolling back brings the bars");

    // The document menu out of the title, More, More ▸ Tools, Markup.
    let mut rig = start_sized(1, false, iphone, 47.0, 20.0, None)?;
    tap(&mut rig, vec2(170.0, 69.0));
    rig.park_pointer();
    rig.wait(70);
    save(&rig, "47-doc-menu-428")?;
    rig.key(Key::Escape);
    pump(&mut rig, 1.0);
    tap(&mut rig, vec2(386.0, 69.0));
    rig.park_pointer();
    rig.wait(70);
    save(&rig, "48-more-menu-428")?;
    // More opens in place, the menu stays out.
    tap(&mut rig, vec2(238.0, 314.0));
    rig.park_pointer();
    rig.wait(40);
    save(&rig, "48b-more-tools-428")?;
    rig.key(Key::Escape);
    pump(&mut rig, 1.0);
    tap(&mut rig, vec2(56.0, 874.0));
    rig.park_pointer();
    rig.wait(70);
    save(&rig, "49-markup-428")?;
    // Markup starts the palette with its pen (the tool used last).
    let tool = rig.app.screens.viewer.annot.as_ref().and_then(|a| a.tool());
    assert_eq!(tool, Some(super::annotate::Tool::Draw), "Markup starts the pen");
    let mut rig = start_sized(1, true, iphone, 47.0, 20.0, None)?;
    tap(&mut rig, vec2(386.0, 69.0));
    rig.park_pointer();
    rig.wait(70);
    save(&rig, "50-more-menu-428-dark")?;

    // A tap hides the bars and the bands with them.
    let mut rig = start_sized(1, false, iphone, 47.0, 20.0, None)?;
    tap(&mut rig, vec2(214.0, 500.0));
    pump(&mut rig, 1.0);
    assert!(!rig.app.screens.viewer.bars_shown());
    save(&rig, "51-hidden-428")?;
    // Coming back, the glass reads the pages as it slides, never the wallpaper.
    tap(&mut rig, vec2(214.0, 500.0));
    rig.wait(22);
    save(&rig, "51b-sliding-back-428")?;

    // Thumbnails, Info and Find do what they say.
    let mut rig = start_sized(1, false, iphone, 47.0, 20.0, None)?;
    tap(&mut rig, vec2(267.0, 874.0));
    rig.wait(30);
    assert!(rig.app.screens.viewer.sheets.info, "Info opens the document's info");
    let mut rig = start_sized(1, false, iphone, 47.0, 20.0, None)?;
    tap(&mut rig, vec2(374.0, 874.0));
    rig.wait(30);
    assert!(rig.app.screens.viewer.find.is_shown(), "Find starts Find");
    let mut rig = start_sized(1, false, iphone, 47.0, 20.0, None)?;
    tap(&mut rig, vec2(42.0, 69.0));
    rig.wait(30);
    assert!(rig.app.screens.viewer.thumbnails.bar.is_open(), "Thumbnails opens the sidebar");

    // The password state keeps Back and the name.
    let rig = start_sized(99, false, iphone, 47.0, 20.0, None)?;
    save(&rig, "52-password-428")?;
    Ok(())
}

#[test]
#[ignore = "writes PNGs"]
fn viewer_shell_captures() -> Result<(), String> {
    let mut rig = start(1, false)?;
    rig.app.screens.viewer.sheets.info = true;
    rig.wait(50);
    save(&rig, "30-info")?;
    rig.app.screens.viewer.sheets.info = false;
    rig.wait(50);
    rig.app.screens.viewer.sheets.settings = true;
    rig.wait(50);
    save(&rig, "31-view-settings")?;
    rig.app.screens.viewer.sheets.settings = false;
    rig.wait(50);
    rig.app.screens.viewer.sheets.show_attachments();
    pump(&mut rig, 1.0);
    save(&rig, "32-attachments")?;
    rig.app.screens.viewer.sheets.attachments = false;
    rig.wait(50);
    rig.app.screens.viewer.customize.open = true;
    rig.wait(50);
    save(&rig, "33-customize")?;
    rig.app.screens.viewer.customize.open = false;
    rig.wait(50);
    rig.app.screens.viewer.page_menu.show_at(
        0,
        vec2(100.0, 100.0),
        vec2(195.0, 300.0),
        super::pagemenu::Allowed { has_text: false, annotate: true, fill: true, edit: true },
    );
    rig.wait(40);
    save(&rig, "34-page-menu")?;
    rig.app.screens.viewer.page_menu.close();
    rig.wait(40);
    rig.app.screens.viewer.measure.start();
    rig.wait(30);
    tap(&mut rig, vec2(100.0, 300.0));
    pump(&mut rig, 0.5);
    tap(&mut rig, vec2(250.0, 420.0));
    pump(&mut rig, 0.5);
    save(&rig, "35-measure")?;
    rig.app.screens.viewer.measure.leave();
    rig.app.screens.viewer.link.start();
    rig.wait(30);
    swipe(&mut rig, vec2(80.0, 250.0), vec2(280.0, 320.0), 10);
    rig.wait(50);
    save(&rig, "36-add-link")?;
    Ok(())
}

/// The middle of slot `s`'s thumbnail in the sidebar, last frame.
fn thumb_at(rig: &Rig, s: usize) -> Vec2 {
    rig.app.screens.viewer.thumbnails.bar.card(s).map_or(Vec2::ZERO, |r| r.center())
}

/// A finger held on `at` for `frames` frames, not lifted.
fn hold(rig: &mut Rig, at: Vec2, frames: usize) {
    rig.step(&[finger(9, Started, at), Event::PointerMoved(at), Event::PointerDown]);
    for _ in 0..frames {
        rig.step(&[finger(9, Moved, at), Event::PointerMoved(at)]);
    }
}

/// The thumbnail sidebar, to compare with the owner's iPhone (its O7 shot):
/// half way in, open, a page chosen, its page menu out of the ••• and out of
/// a long press, a page carried, pinched away; dark; a narrow phone; a long
/// document.
#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn viewer_sidebar() -> Result<(), String> {
    use crate::kit::thumb_sidebar::WIDTH;
    std::fs::create_dir_all(DIR).map_err(|e| e.to_string())?;
    let iphone = (428, 926);
    let mut rig = start_sized(1, false, iphone, 47.0, 20.0, None)?;
    tap(&mut rig, vec2(42.0, 69.0));
    rig.park_pointer();
    rig.wait(7);
    save(&rig, "60-sidebar-sliding-428")?;
    let p = rig.app.screens.viewer.thumbnails.bar.progress();
    assert!(p > 0.15 && p < 0.9, "half way in: {p}");
    pump(&mut rig, 1.5);
    save(&rig, "61-sidebar-428")?;
    let area = rig.app.screens.viewer.canvas().map().area();
    assert!((area.min.x - WIDTH).abs() < 0.5, "the pages moved aside: {area:?}");
    let first = rig.app.screens.viewer.thumbnails.bar.card(0).unwrap_or(Rect::NOTHING);
    println!("first thumbnail {first:?}");
    assert!((first.min.x - 12.0).abs() < 0.5 && (first.min.y - 113.0).abs() < 0.5, "{first:?}");

    // A tap on the third page goes there; its thumbnail takes the veil.
    let at = thumb_at(&rig, 2);
    tap(&mut rig, at);
    rig.park_pointer();
    pump(&mut rig, 1.0);
    assert_eq!(rig.app.screens.viewer.canvas().current_page(), 2, "the tapped page");
    save(&rig, "62-sidebar-page-3-428")?;

    // Its ••• opens the page menu.
    let at = thumb_at(&rig, 2);
    tap(&mut rig, at);
    rig.park_pointer();
    rig.wait(70);
    save(&rig, "63-sidebar-menu-428")?;
    rig.key(Key::Escape);
    pump(&mut rig, 1.0);

    // Touch and hold another page: its menu; moved on, the page is carried.
    let at = thumb_at(&rig, 1);
    hold(&mut rig, at, 45);
    rig.wait(0);
    save(&rig, "64-sidebar-hold-428")?;
    for i in 1..=24 {
        let p = at + vec2(0.0, 14.0 * i as f32);
        rig.step(&[finger(9, Moved, p), Event::PointerMoved(p)]);
    }
    assert!(rig.app.screens.viewer.thumbnails.bar.carrying(), "held and moved, the page is carried");
    save(&rig, "64b-sidebar-carry-428")?;
    let end = at + vec2(0.0, 14.0 * 24.0);
    rig.step(&[finger(9, Ended, end), Event::PointerUp]);
    rig.park_pointer();
    pump(&mut rig, 1.5);
    save(&rig, "64c-sidebar-moved-428")?;

    // Two fingers spread on the pages put it away.
    pinch(&mut rig, vec2(280.0, 480.0), 80.0, 240.0, 16, true);
    pump(&mut rig, 1.5);
    assert!(!rig.app.screens.viewer.thumbnails.bar.is_open(), "a spread puts the sidebar away");
    save(&rig, "65-sidebar-pinched-away-428")?;

    // The page count opens it too.
    let mut rig = start_sized(1, true, iphone, 47.0, 20.0, None)?;
    rig.app.screens.viewer.sidebar_mut().set_open(true);
    pump(&mut rig, 1.5);
    save(&rig, "66-sidebar-428-dark")?;
    let at = thumb_at(&rig, 0);
    tap(&mut rig, at);
    rig.park_pointer();
    rig.wait(70);
    save(&rig, "67-sidebar-menu-428-dark")?;

    // A narrow phone.
    let mut rig = start_sized(1, false, (360, 780), 24.0, 16.0, None)?;
    tap(&mut rig, vec2(38.0, 46.0));
    rig.park_pointer();
    pump(&mut rig, 1.5);
    assert!(rig.app.screens.viewer.thumbnails.bar.is_open());
    save(&rig, "68-sidebar-360")?;

    // A long document: only the thumbnails on screen are asked for.
    let mut app = ArtefactApp::new();
    if let Some(d) = app.data.documents.iter_mut().find(|d| d.id == DocId(1)) {
        d.pages = 900;
    }
    app.data.backend = Box::new(crate::backend::MockBackend::with_documents(app.data.documents.clone()));
    app.nav.push(Route::Viewer(DocId(1)));
    let mut rig = Rig::new(app, (856, 1852, 2.0))?;
    rig.host.ctx.set_insets([0.0, 47.0, 0.0, 20.0, 0.0]);
    rig.step(&[Event::Touch(true), Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))]);
    pump(&mut rig, 2.0);
    let n = rig.app.screens.viewer.canvas().page_count();
    rig.app.screens.viewer.canvas_mut().go_to_page(n / 2);
    rig.app.screens.viewer.sidebar_mut().set_open(true);
    pump(&mut rig, 1.5);
    let seen = rig.app.screens.viewer.thumbnails.bar.visible();
    println!("{n} pages, thumbnails asked for: {seen:?}");
    assert!(seen.len() <= 8 && seen.contains(&(n / 2)), "{seen:?} of {n}");
    swipe(&mut rig, vec2(67.0, 700.0), vec2(67.0, 200.0), 8);
    rig.wait(10);
    save(&rig, "69-sidebar-long-428")?;
    Ok(())
}

/// Zoom on a desktop, now that no buttons float over the pages: ctrl and the
/// wheel, then ctrl + and ctrl - (Settings ▸ Keyboard shortcuts).
#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn viewer_desktop_zoom() -> Result<(), String> {
    use rust_glass::input::Modifiers;
    let mut rig = start_sized(1, false, (428, 926), 47.0, 20.0, None)?;
    rig.app.data.prefs.shortcuts = true;
    rig.step(&[Event::Touch(false), Event::PointerMoved(vec2(214.0, 450.0))]);
    let ctrl = Modifiers { ctrl: true, ..Default::default() };
    rig.step(&[Event::Modifiers(ctrl)]);
    for _ in 0..6 {
        rig.step(&[Event::Scroll(vec2(0.0, 40.0))]);
    }
    rig.step(&[Event::Modifiers(Modifiers::default())]);
    pump(&mut rig, 1.0);
    let z = rig.app.screens.viewer.canvas().zoom();
    assert!((z - 1.0).abs() > 0.1, "ctrl and the wheel zoom: {z}");
    assert!(!rig.app.screens.viewer.canvas().is_moving(), "a wheel zoom comes to rest");
    save(&rig, "53-desktop-wheel-zoom")?;
    rig.step(&[Event::Modifiers(ctrl), Event::Key(Key::Char('='))]);
    rig.step(&[Event::Modifiers(Modifiers::default())]);
    pump(&mut rig, 1.0);
    let z1 = rig.app.screens.viewer.canvas().zoom();
    assert!(z1 > z + 0.1, "ctrl + zooms in: {z} to {z1}");
    rig.step(&[Event::Modifiers(ctrl), Event::Key(Key::Char('-'))]);
    rig.step(&[Event::Modifiers(Modifiers::default())]);
    pump(&mut rig, 1.0);
    let z2 = rig.app.screens.viewer.canvas().zoom();
    assert!(z2 < z1 - 0.1, "ctrl - zooms out: {z1} to {z2}");
    Ok(())
}

/// The document menu grows out of the title and its chevron, and folds back
/// into them: frames of the opening and of the dismissal.
#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn viewer_doc_menu_morph() -> Result<(), String> {
    std::fs::create_dir_all(DIR).map_err(|e| e.to_string())?;
    let mut rig = start_sized(1, false, (428, 926), 47.0, 20.0, None)?;
    tap(&mut rig, vec2(170.0, 69.0));
    rig.park_pointer();
    let mut seen = 0;
    for (i, at) in [1usize, 3, 5, 8, 12, 40].into_iter().enumerate() {
        rig.wait(at - seen);
        seen = at;
        save(&rig, &format!("70-doc-menu-open-{i}"))?;
    }
    rig.key(Key::Escape);
    let mut seen = 0;
    for (i, at) in [2usize, 6, 10, 15, 22, 40].into_iter().enumerate() {
        rig.wait(at - seen);
        seen = at;
        save(&rig, &format!("71-doc-menu-close-{i}"))?;
    }
    Ok(())
}

/// The bars at the widths Android phones have, and at the owner's phone's
/// shape (lo3, 620 by 1386), each with the glass as it is and with
/// Experimental liquid glass, beside the iPhone's at 428.
#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn viewer_bars_widths() -> Result<(), String> {
    std::fs::create_dir_all(DIR).map_err(|e| e.to_string())?;
    let sizes = [((428, 926), 47.0, 20.0), ((412, 915), 28.0, 20.0), ((392, 871), 28.0, 20.0), ((360, 805), 24.0, 16.0)];
    for ((w, h), top, foot) in sizes {
        for (on, tag) in [(false, "classic"), (true, "experimental")] {
            let mut rig = start_sized(1, false, (w, h), top, foot, None)?;
            rig.host.ctx.theme.experimental_glass = on;
            pump(&mut rig, 1.0);
            save(&rig, &format!("80-bars-{w}-{tag}"))?;
        }
    }
    Ok(())
}

/// Markup with the start hints off, as a person who has seen them.
fn quiet(rig: &mut Rig) {
    if let Some(a) = rig.app.screens.viewer.annot.as_mut() {
        a.tools.prefs.hints_off();
        a.tools.prefs.author_asked = true;
    }
}

/// Markup mode on the owner's iPhone size, to lay beside its O6 shot and
/// Apple's captures: the bar growing into the palette, the tools, their
/// popovers, the colours, Add and its shapes, a stroke, the ruler, the lasso
/// and a shape selected, folded, dark, the narrow phones, and leaving.
#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn viewer_markup() -> Result<(), String> {
    std::fs::create_dir_all(DIR).map_err(|e| e.to_string())?;
    let iphone = (428, 926);
    let mut rig = start_sized(1, false, iphone, 47.0, 20.0, None)?;
    quiet(&mut rig);
    // Markup, at the leading end of the bottom bar.
    tap(&mut rig, vec2(54.0, 874.0));
    rig.park_pointer();
    let mut seen = 0;
    for (i, at) in [2usize, 4, 7, 11, 18].into_iter().enumerate() {
        rig.wait(at - seen);
        seen = at;
        save(&rig, &format!("90-markup-in-{i}"))?;
    }
    pump(&mut rig, 1.0);
    assert!(rig.app.screens.viewer.markup_on(), "Markup starts the palette's tool");
    save(&rig, "90-markup-428")?;

    // The pen tapped again: its thickness, opacity, Snap to Shape.
    tap(&mut rig, vec2(84.0, 870.0));
    rig.park_pointer();
    rig.wait(60);
    save(&rig, "91-markup-pen-options-428")?;
    rig.key(Key::Escape);
    pump(&mut rig, 0.6);
    assert!(rig.app.screens.viewer.markup_on(), "Escape closes the popover, not the mode");

    // The colours.
    tap(&mut rig, vec2(337.0, 855.0));
    rig.park_pointer();
    rig.wait(60);
    save(&rig, "92-markup-colors-428")?;
    rig.key(Key::Escape);
    pump(&mut rig, 0.6);

    // Add, and its shapes.
    tap(&mut rig, vec2(375.0, 855.0));
    rig.park_pointer();
    rig.wait(60);
    save(&rig, "93-markup-add-428")?;
    tap(&mut rig, vec2(300.0, ADD_SHAPE_Y));
    rig.park_pointer();
    rig.wait(30);
    save(&rig, "93b-markup-add-shapes-428")?;
    rig.key(Key::Escape);
    pump(&mut rig, 0.6);

    // A stroke with the pen.
    swipe(&mut rig, vec2(120.0, 420.0), vec2(300.0, 470.0), 16);
    rig.park_pointer();
    pump(&mut rig, 0.5);
    save(&rig, "94-markup-drawn-428")?;
    assert!(rig.app.screens.viewer.annot.as_ref().is_some_and(|a| a.can_undo()), "a stroke can be undone");

    // The marker, the text marker's and the eraser's options.
    tap(&mut rig, vec2(132.0, 870.0));
    pump(&mut rig, 0.5);
    save(&rig, "95-markup-marker-428")?;
    tap(&mut rig, vec2(180.0, 870.0));
    pump(&mut rig, 0.4);
    tap(&mut rig, vec2(180.0, 870.0));
    rig.park_pointer();
    rig.wait(60);
    save(&rig, "96-markup-text-options-428")?;
    rig.key(Key::Escape);
    pump(&mut rig, 0.5);
    tap(&mut rig, vec2(228.0, 870.0));
    pump(&mut rig, 0.4);
    tap(&mut rig, vec2(228.0, 870.0));
    rig.park_pointer();
    rig.wait(60);
    save(&rig, "97-markup-eraser-options-428")?;
    rig.key(Key::Escape);
    pump(&mut rig, 0.5);

    // The ruler (the last tool, scrolled to), out on the page.
    swipe(&mut rig, vec2(250.0, 880.0), vec2(120.0, 880.0), 10);
    pump(&mut rig, 0.5);
    save(&rig, "98-markup-tools-scrolled-428")?;
    tap(&mut rig, vec2(276.0, 870.0));
    pump(&mut rig, 0.5);
    save(&rig, "98b-markup-ruler-428")?;

    // The More menu in Markup: no Undo and Redo, they are on the bar.
    tap(&mut rig, vec2(384.0, 69.0));
    rig.park_pointer();
    rig.wait(70);
    save(&rig, "99-markup-more-428")?;
    rig.key(Key::Escape);
    pump(&mut rig, 0.6);

    // Folded into the corner, and open again.
    tap(&mut rig, vec2(214.0, 811.0));
    pump(&mut rig, 1.0);
    save(&rig, "100-markup-folded-428")?;
    tap(&mut rig, vec2(60.0, 865.0));
    pump(&mut rig, 1.0);

    // Leaving: the tinted Markup button; the palette folds back into the bar.
    tap(&mut rig, vec2(329.0, 69.0));
    rig.park_pointer();
    let mut seen = 0;
    for (i, at) in [3usize, 7, 12].into_iter().enumerate() {
        rig.wait(at - seen);
        seen = at;
        save(&rig, &format!("101-markup-out-{i}"))?;
    }
    pump(&mut rig, 1.0);
    assert!(!rig.app.screens.viewer.markup_on(), "the tinted button leaves Markup");
    save(&rig, "101-markup-left-428")?;

    // A shape from Add, selected, with its edit menu.
    let mut rig = start_sized(1, false, iphone, 47.0, 20.0, None)?;
    quiet(&mut rig);
    tap(&mut rig, vec2(54.0, 874.0));
    pump(&mut rig, 1.0);
    tap(&mut rig, vec2(375.0, 855.0));
    rig.park_pointer();
    rig.wait(60);
    tap(&mut rig, vec2(300.0, ADD_SHAPE_Y));
    rig.park_pointer();
    rig.wait(30);
    tap(&mut rig, vec2(300.0, ADD_RECTANGLE_Y));
    rig.park_pointer();
    pump(&mut rig, 1.5);
    save(&rig, "102-markup-shape-428")?;
    assert!(rig.app.screens.viewer.annot.as_ref().is_some_and(|a| a.has_selection()), "an added shape is selected");

    // A tap off it lets it go; the lasso drawn round a stroke takes it.
    tap(&mut rig, vec2(214.0, 640.0));
    pump(&mut rig, 0.4);
    assert!(!rig.app.screens.viewer.annot.as_ref().is_some_and(|a| a.has_selection()), "a tap lets go");
    swipe(&mut rig, vec2(120.0, 560.0), vec2(300.0, 600.0), 14);
    pump(&mut rig, 0.4);
    tap(&mut rig, vec2(228.0, 870.0));
    pump(&mut rig, 0.4);
    tap(&mut rig, vec2(276.0, 870.0));
    pump(&mut rig, 0.4);
    let lasso: Vec<Vec2> = (0..=24)
        .map(|i| {
            let a = i as f32 / 24.0 * std::f32::consts::TAU;
            vec2(210.0 + 130.0 * a.cos(), 580.0 + 55.0 * a.sin())
        })
        .collect();
    rig.step(&[finger(7, Started, lasso[0]), Event::PointerMoved(lasso[0]), Event::PointerDown]);
    for p in &lasso[1..] {
        rig.step(&[finger(7, Moved, *p), Event::PointerMoved(*p)]);
    }
    save(&rig, "107-markup-lasso-drawing-428")?;
    rig.step(&[finger(7, Ended, lasso[24]), Event::PointerUp]);
    rig.park_pointer();
    pump(&mut rig, 1.0);
    save(&rig, "107b-markup-lasso-selected-428")?;
    assert!(rig.app.screens.viewer.annot.as_ref().is_some_and(|a| a.has_selection()), "the lasso selects the stroke");

    // Undo on the bar.
    assert!(rig.app.screens.viewer.annot.as_ref().is_some_and(|a| a.can_undo()));
    tap(&mut rig, vec2(214.0, 69.0));
    pump(&mut rig, 0.6);
    save(&rig, "107c-markup-undone-428")?;

    // Add Text: a box in the middle, its size and colour over the keyboard.
    tap(&mut rig, vec2(375.0, 855.0));
    rig.park_pointer();
    rig.wait(60);
    tap(&mut rig, vec2(300.0, ADD_TEXT_Y));
    rig.park_pointer();
    pump(&mut rig, 1.0);
    save(&rig, "108-markup-add-text-428")?;

    // Dark, then the narrow phones.
    let mut rig = start_sized(1, true, iphone, 47.0, 20.0, None)?;
    quiet(&mut rig);
    tap(&mut rig, vec2(54.0, 874.0));
    pump(&mut rig, 1.0);
    save(&rig, "103-markup-428-dark")?;
    tap(&mut rig, vec2(375.0, 855.0));
    rig.park_pointer();
    rig.wait(60);
    save(&rig, "103b-markup-add-428-dark")?;
    for ((w, h), top, foot, name) in
        [((402, 874), 62.0, 34.0, "104-markup-402"), ((360, 780), 24.0, 16.0, "105-markup-360")]
    {
        let mut rig = start_sized(1, false, (w, h), top, foot, None)?;
        quiet(&mut rig);
        tap(&mut rig, vec2(54.0, h as f32 - 52.5));
        pump(&mut rig, 1.0);
        assert!(rig.app.screens.viewer.markup_on(), "{name}");
        save(&rig, name)?;
    }
    let long = "Quarterly budget review and forecast for 2026, final draft.pdf";
    let mut rig = start_sized(1, true, (412, 892), 28.0, 48.0, Some(long))?;
    quiet(&mut rig);
    tap(&mut rig, vec2(54.0, 892.0 - 80.0));
    pump(&mut rig, 1.0);
    save(&rig, "106-markup-412-dark-3button")?;
    Ok(())
}

/// On a 428 by 926 screen the Add menu's foot is 6 points above the
/// palette (799): Add Shape is its third row, Rectangle the sixth once the
/// shapes are open (rows 40 apart, 9 of padding, dividers 21.4).
const ADD_TEXT_Y: f32 = 799.0 - (9.0 * 2.0 + 7.0 * 40.0 + 2.0 * 21.4) + 9.0 + 20.0;
const ADD_SHAPE_Y: f32 = 799.0 - (9.0 * 2.0 + 7.0 * 40.0 + 2.0 * 21.4) + 9.0 + 20.0 + 80.0;
const ADD_RECTANGLE_Y: f32 = 799.0 - (9.0 * 2.0 + 13.0 * 40.0 + 2.0 * 21.4) + 9.0 + 20.0 + 200.0;

/// The glass modes a viewer screen is checked in: plain, Legacy, Experimental.
const GLASS_MODES: [&str; 3] = ["plain", "legacy", "experimental"];

fn glass_mode(rig: &mut Rig, mode: &str) {
    rig.host.ctx.theme.legacy_glass = mode == "legacy";
    rig.host.ctx.theme.experimental_glass = mode == "experimental";
}

/// Fill & Sign and Edit Text on the owner's iPhone size, in each glass mode.
#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn viewer_fill_edit() -> Result<(), String> {
    std::fs::create_dir_all(DIR).map_err(|e| e.to_string())?;
    let iphone = (428, 926);
    for (mode, dark) in GLASS_MODES.iter().flat_map(|m| [(*m, false), (*m, true)]) {
        let tag = if dark { format!("{mode}-dark") } else { mode.to_string() };
        let mut rig = start_sized(7, dark, iphone, 47.0, 20.0, None)?;
        glass_mode(&mut rig, mode);
        quiet(&mut rig);
        pump(&mut rig, 0.5);
        tap(&mut rig, vec2(116.0, 874.0));
        rig.park_pointer();
        pump(&mut rig, 1.0);
        save(&rig, &format!("110-fill-{tag}"))?;
        // Off the fields: Add Form Item at the finger.
        tap(&mut rig, vec2(150.0, 520.0));
        rig.park_pointer();
        rig.wait(70);
        save(&rig, &format!("111-fill-menu-{tag}"))?;
        // A row of it puts its mark where the finger was.
        tap(&mut rig, vec2(225.0, 724.0));
        rig.park_pointer();
        pump(&mut rig, 1.0);
        save(&rig, &format!("111b-fill-dot-{tag}"))?;
        assert!(rig.app.screens.viewer.annot.as_ref().is_some_and(|a| a.can_undo()), "the dot is placed");
        // The form's own fields are on the last page.
        while rig.app.screens.viewer.canvas().map().current_page() < 8 {
            swipe(&mut rig, vec2(214.0, 700.0), vec2(214.0, 200.0), 8);
            pump(&mut rig, 0.6);
        }
        for _ in 0..2 {
            swipe(&mut rig, vec2(214.0, 700.0), vec2(214.0, 200.0), 8);
            pump(&mut rig, 0.6);
        }
        rig.park_pointer();
        pump(&mut rig, 1.5);
        save(&rig, &format!("112-fill-fields-{tag}"))?;
        let mut rig = start_sized(7, dark, iphone, 47.0, 20.0, None)?;
        glass_mode(&mut rig, mode);
        quiet(&mut rig);
        pump(&mut rig, 0.5);
        tap(&mut rig, vec2(179.0, 874.0));
        rig.park_pointer();
        pump(&mut rig, 1.0);
        save(&rig, &format!("120-edit-{tag}"))?;
        // Add's menu out of the + button.
        tap(&mut rig, vec2(54.0, 874.0));
        rig.park_pointer();
        rig.wait(70);
        save(&rig, &format!("121-edit-add-{tag}"))?;
        rig.key(Key::Escape);
        pump(&mut rig, 1.0);
        // A paragraph picked: the format bar on the bottom row.
        tap(&mut rig, vec2(214.0, 196.0));
        rig.park_pointer();
        pump(&mut rig, 1.0);
        save(&rig, &format!("122-edit-picked-{tag}"))?;
    }
    Ok(())
}

/// Find at the foot and over the keyboard, with its options, in each glass
/// mode.
#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn viewer_find() -> Result<(), String> {
    std::fs::create_dir_all(DIR).map_err(|e| e.to_string())?;
    let iphone = (428, 926);
    for (mode, dark) in GLASS_MODES.iter().flat_map(|m| [(*m, false), (*m, true)]) {
        let tag = if dark { format!("{mode}-dark") } else { mode.to_string() };
        let mut rig = start_sized(1, dark, iphone, 47.0, 20.0, None)?;
        glass_mode(&mut rig, mode);
        quiet(&mut rig);
        pump(&mut rig, 0.5);
        tap(&mut rig, vec2(374.0, 874.0));
        rig.park_pointer();
        rig.wait(9);
        save(&rig, &format!("130-find-coming-{tag}"))?;
        pump(&mut rig, 1.0);
        save(&rig, &format!("131-find-{tag}"))?;
        // The keyboard comes up: the bar rides on it.
        rig.host.ctx.set_insets([0.0, 47.0, 0.0, 20.0, 300.0]);
        pump(&mut rig, 0.6);
        rig.step(&[Event::Text("the".into())]);
        pump(&mut rig, 1.5);
        save(&rig, &format!("132-find-typed-{tag}"))?;
        tap(&mut rig, vec2(98.0, 594.0));
        rig.park_pointer();
        rig.wait(70);
        save(&rig, &format!("133-find-options-{tag}"))?;
        rig.key(Key::Escape);
        pump(&mut rig, 1.0);
        save(&rig, &format!("134-find-options-closed-{tag}"))?;
        assert!(rig.app.screens.viewer.finding(), "Escape closes the menu before Find");
        // Close: the viewer's groups come back.
        tap(&mut rig, vec2(40.0, 594.0));
        rig.park_pointer();
        rig.host.ctx.set_insets([0.0, 47.0, 0.0, 20.0, 0.0]);
        pump(&mut rig, 1.0);
        save(&rig, &format!("135-find-closed-{tag}"))?;
        assert!(!rig.app.screens.viewer.finding());
    }
    Ok(())
}

/// Text selection's edit menu: the capsule, the highlight colours and the
/// chevron's menu, in each glass mode, and on a narrow phone.
#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn viewer_selection() -> Result<(), String> {
    std::fs::create_dir_all(DIR).map_err(|e| e.to_string())?;
    let phones = [((428, 926), 47.0, 20.0, "428"), ((360, 780), 24.0, 16.0, "360")];
    for (mode, dark) in GLASS_MODES.iter().flat_map(|m| [(*m, false), (*m, true)]) {
        for (size, top, foot, phone) in phones {
            if phone == "360" && (mode != "plain" || dark) {
                continue;
            }
            let tag = format!("{phone}-{mode}{}", if dark { "-dark" } else { "" });
            let mut rig = start_sized(1, dark, size, top, foot, None)?;
            glass_mode(&mut rig, mode);
            quiet(&mut rig);
            pump(&mut rig, 0.5);
            // A long press on a word of the first paragraph below the picture.
            let at = vec2(size.0 as f32 * 0.45, size.0 as f32 * 0.835);
            rig.step(&[finger(9, Started, at), Event::PointerMoved(at), Event::PointerDown]);
            pump(&mut rig, 0.8);
            rig.step(&[finger(9, Ended, at), Event::PointerUp]);
            rig.park_pointer();
            pump(&mut rig, 1.0);
            assert!(rig.app.screens.viewer.select.is_active(), "{tag}: a word is selected");
            save(&rig, &format!("140-select-{tag}"))?;
            let menu = rig.app.screens.viewer.select.menu_rect();
            // The chevron's menu, then Highlight's colours.
            tap(&mut rig, vec2(menu.max.x - 21.0, menu.center().y));
            rig.park_pointer();
            rig.wait(70);
            save(&rig, &format!("141-select-more-{tag}"))?;
            rig.key(Key::Escape);
            pump(&mut rig, 1.0);
            tap(&mut rig, vec2(menu.min.x + 92.0, menu.center().y));
            rig.park_pointer();
            rig.wait(8);
            save(&rig, &format!("142-select-turning-{tag}"))?;
            pump(&mut rig, 1.0);
            save(&rig, &format!("143-select-colors-{tag}"))?;
            // Yellow marks the word and lets the selection go.
            let colors = rig.app.screens.viewer.select.menu_rect();
            tap(&mut rig, vec2(colors.center().x - 120.0, colors.center().y));
            rig.park_pointer();
            pump(&mut rig, 1.0);
            assert!(!rig.app.screens.viewer.select.is_active(), "{tag}");
            assert!(rig.app.screens.viewer.annot.as_ref().is_some_and(|a| a.can_undo()), "{tag}: marked");
            save(&rig, &format!("144-select-marked-{tag}"))?;
        }
    }
    Ok(())
}

/// The viewer's sheets and dialogs, in each glass mode.
#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn viewer_sheets() -> Result<(), String> {
    std::fs::create_dir_all(DIR).map_err(|e| e.to_string())?;
    type Open = fn(&mut super::State);
    let sheets: [(&str, Open); 7] = [
        ("info", |s| s.sheets.info = true),
        ("view", |s| s.sheets.settings = true),
        ("highlights", |s| s.sheets.highlights = true),
        ("contents", |s| s.contents.show()),
        ("tabs", |s| s.tabs.show()),
        ("customize", |s| s.customize.open = true),
        ("goto", |s| s.go_to = true),
    ];
    for (mode, dark) in GLASS_MODES.iter().flat_map(|m| [(*m, false), (*m, true)]) {
        let tag = if dark { format!("{mode}-dark") } else { mode.to_string() };
        for (name, open) in sheets {
            let mut rig = start_sized(1, dark, (428, 926), 47.0, 20.0, None)?;
            glass_mode(&mut rig, mode);
            quiet(&mut rig);
            open(&mut rig.app.screens.viewer);
            pump(&mut rig, 1.5);
            save(&rig, &format!("150-sheet-{name}-{tag}"))?;
        }
    }
    Ok(())
}

/// Read aloud's accessory over the bottom groups, its speed menu and Stop,
/// in each glass mode, and on a narrow phone.
#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn viewer_aloud() -> Result<(), String> {
    std::fs::create_dir_all(DIR).map_err(|e| e.to_string())?;
    crate::voice::disable();
    let phones = [((428, 926), 47.0, 20.0, "428"), ((360, 780), 24.0, 16.0, "360")];
    for (mode, dark) in GLASS_MODES.iter().flat_map(|m| [(*m, false), (*m, true)]) {
        for (size, top, foot, phone) in phones {
            if phone == "360" && (mode != "plain" || dark) {
                continue;
            }
            let tag = format!("{phone}-{mode}{}", if dark { "-dark" } else { "" });
            let mut rig = start_sized(1, dark, size, top, foot, None)?;
            glass_mode(&mut rig, mode);
            quiet(&mut rig);
            rig.app.screens.viewer.aloud = Some(super::aloud::Aloud::new(0, None));
            pump(&mut rig, 2.0);
            save(&rig, &format!("160-aloud-{tag}"))?;
            if phone == "428" {
                tap(&mut rig, vec2(333.0, 803.5));
                rig.park_pointer();
                rig.wait(70);
                save(&rig, &format!("161-aloud-speed-{tag}"))?;
                rig.key(Key::Escape);
                pump(&mut rig, 1.0);
                tap(&mut rig, vec2(376.0, 803.5));
                rig.park_pointer();
                pump(&mut rig, 1.0);
                assert!(rig.app.screens.viewer.aloud.is_none(), "{tag}: Stop puts it away");
            }
        }
    }
    Ok(())
}
