//! `--scenario tabs` (and `tabs-legacy`, `tabs-experimental`): the tab
//! overview's motions frame by frame, from a PDF open over the desk with tabs
//! of every kind: opening, choosing a card, ✕, a swipe, search, Incognito and
//! Done. Each motion is a contact sheet (`tabs-<motion>.png`, every second
//! frame at 60 Hz, left to right) and its end a still.

use rust_glass::input::TouchPhase::{Ended, Moved, Started};
use rust_glass::input::{Event, Key};
use rust_glass::prelude::*;

use crate::capture::{Rig, sheet};
use crate::mock::{DocId, PhotoId};
use crate::shell::Route;
use crate::tabs::{Group, Place, Target};

/// Frames of a motion: every second one at 60 Hz.
const FRAMES: usize = 18;

pub fn run(name: &str, dir: &str, dark: bool, size: (u32, u32, f32)) -> Result<(), String> {
    let mode = name.strip_prefix("tabs-").unwrap_or("plain");
    let tag = |t: &str| format!("{dir}/tabs-{mode}-{t}{}.png", if dark { "-dark" } else { "" });
    let mut app = crate::ArtefactApp::over_home(Route::Viewer(DocId(1)));
    app.data.onboarded = true;
    if dark {
        app.data.theme = crate::mock::ThemeChoice::Dark;
    }
    // Its tab was left on page 4: it comes back there, with its bars.
    app.data.tabs.open_new(Target::Doc(DocId(1)), Group::Normal, Place::page(3));
    let mut rig = Rig::new(app, size)?;
    rig.host.ctx.theme.legacy_glass = mode == "legacy";
    rig.host.ctx.theme.experimental_glass = mode == "experimental";
    rig.app.data.glass_legacy = mode == "legacy";
    // A phone: the status bar and the gesture bar, and a finger.
    rig.host.ctx.set_insets([0.0, 47.0, 0.0, 20.0, 0.0]);
    rig.step(&[Event::Touch(true), Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))]);
    rig.settle(2.5);
    save(&rig, &tag("0-viewer"))?;

    // The document menu: Star, Rename, Tabs; Move below.
    tap(&mut rig, vec2(166.0, 69.0));
    rig.park_pointer();
    rig.wait(70);
    save(&rig, &tag("0-doc-menu"))?;
    rig.key(Key::Escape);
    rig.settle(1.5);
    if !matches!(rig.app.nav.current(), Route::Viewer(DocId(1))) {
        return Err(format!("left the viewer: {:?}", rig.app.nav.current()));
    }
    rig.park_pointer();
    rig.settle(1.0);

    // Tabs of every kind, one in Incognito, the PDF on screen last.
    let t = &mut rig.app.data.tabs;
    t.close_all(Group::Normal);
    t.open_new(Target::Doc(DocId(3)), Group::Normal, Place::default());
    t.open_new(Target::Doc(DocId(5)), Group::Normal, Place::page(2));
    t.open_new(Target::Doc(DocId(4)), Group::Normal, Place::default());
    t.open_new(Target::Doc(DocId(7)), Group::Normal, Place::page(1));
    t.open_new(Target::Photo(PhotoId(1)), Group::Normal, Place::default());
    t.open_new(Target::Doc(DocId(6)), Group::Normal, Place::default());
    t.open_new(Target::Doc(DocId(8)), Group::Incognito, Place::default());
    t.open(Target::Doc(DocId(1)), Group::Normal);

    // Opening.
    crate::screens::tabs::request();
    motion(&mut rig, &tag("1-open"), |_| {})?;
    save(&rig, &tag("1-grid"))?;

    // A card chosen: Meeting minutes grows to the screen.
    let word = card(&mut rig, Target::Doc(DocId(3))).ok_or_else(|| {
        format!(
            "no Word card: route {:?}, active {}, tabs {:?}, spots {:?}",
            rig.app.nav.current(),
            rig.app.tabs_ui.active(),
            rig.app.data.tabs.tabs(Group::Normal).iter().map(|t| (t.id, t.target)).collect::<Vec<_>>(),
            rig.app.tabs_ui.spots.cards
        )
    })?;
    tap(&mut rig, word.1.center());
    rig.park_pointer();
    motion(&mut rig, &tag("2-select"), |_| {})?;
    save(&rig, &tag("2-selected"))?;
    if !matches!(rig.app.nav.current(), Route::Office(DocId(3))) {
        return Err(format!("chose the Word tab, on {:?}", rig.app.nav.current()));
    }

    // Back to the grid, then ✕ on the lease.
    crate::screens::tabs::request();
    rig.wait(1);
    rig.settle(1.5);
    let lease = card(&mut rig, Target::Doc(DocId(7))).ok_or("no lease card")?;
    tap(&mut rig, lease.2.center());
    rig.park_pointer();
    motion(&mut rig, &tag("3-close"), |_| {})?;

    // A swipe to the left throws the release notes off, following the finger.
    let notes = card(&mut rig, Target::Doc(DocId(6))).ok_or("no notes card")?;
    let from = notes.1.center();
    rig.step(&[finger(7, Started, from), Event::PointerMoved(from), Event::PointerDown]);
    let mut frames = Vec::new();
    let mut at = from;
    for i in 1..=8 {
        at = from - vec2(26.0 * i as f32, 0.0);
        rig.step(&[finger(7, Moved, at), Event::PointerMoved(at)]);
        frames.push(rig.grab(0.0, 0.5));
    }
    rig.step(&[finger(7, Ended, at), Event::PointerUp]);
    for _ in 0..FRAMES - 8 {
        rig.wait(2);
        frames.push(rig.grab(0.0, 0.5));
    }
    sheet(&frames, 9, &tag("4-swipe"))?;
    rig.park_pointer();
    rig.settle(1.5);
    save(&rig, &tag("4-after-close"))?;
    let normal = rig.app.data.tabs.len(Group::Normal);
    if normal != 5 {
        return Err(format!("two closed of seven, {normal} left"));
    }

    // Search: the cards that do not match leave, the rest slide together.
    let search = rig.app.tabs_ui.spots.search;
    tap(&mut rig, search.center());
    let mut frames = Vec::new();
    for ch in "de".chars() {
        rig.step(&[Event::Text(ch.to_string())]);
        for _ in 0..FRAMES / 2 {
            rig.wait(2);
            frames.push(rig.grab(0.0, 0.5));
        }
    }
    sheet(&frames, 9, &tag("5-search"))?;
    rig.settle(1.5);
    save(&rig, &tag("5-search-end"))?;
    for _ in 0..2 {
        rig.key(Key::Backspace);
    }
    rig.host.ctx.set_focus(None);
    rig.park_pointer();
    rig.settle(1.5);

    // "+": the picker, and a file growing out of its picture into a new tab.
    let plus = rig.app.tabs_ui.spots.plus;
    tap(&mut rig, plus.center());
    rig.park_pointer();
    rig.settle(1.5);
    save(&rig, &tag("8-picker"))?;
    let row = rig.app.tabs_ui.picker_row(Target::Doc(DocId(2))).ok_or("no scan row")?;
    tap(&mut rig, row.center());
    rig.park_pointer();
    motion(&mut rig, &tag("8-plus"), |_| {})?;
    save(&rig, &tag("8-new-tab"))?;
    if !matches!(rig.app.nav.current(), Route::Viewer(DocId(2))) {
        return Err(format!("+ opened {:?}", rig.app.nav.current()));
    }
    if rig.app.data.tabs.tabs(Group::Normal).last().map(|t| t.target) != Some(Target::Doc(DocId(2))) {
        return Err("the new tab is not last".into());
    }
    crate::screens::tabs::request();
    rig.wait(1);
    rig.settle(1.5);

    // Incognito: the grid slides across to the dark one.
    let sw = rig.app.tabs_ui.spots.switch;
    tap(&mut rig, vec2(sw.max.x - sw.width() * 0.25, sw.center().y));
    rig.park_pointer();
    motion(&mut rig, &tag("6-incognito"), |_| {})?;
    save(&rig, &tag("6-incognito-grid"))?;

    // Done: the Incognito tab grows, and leaves no trace.
    let recents = rig.app.data.recents.clone();
    let done = rig.app.tabs_ui.spots.done;
    tap(&mut rig, done.center());
    rig.park_pointer();
    motion(&mut rig, &tag("7-done"), |_| {})?;
    save(&rig, &tag("7-incognito-tab"))?;
    if rig.app.data.recents != recents {
        return Err("an Incognito tab joined Recents".into());
    }
    if !rig.app.data.tabs.incognito_now() {
        return Err("Done did not open the Incognito tab".into());
    }
    Ok(())
}

/// The card of `target` in the group in front, and its ✕, wholly on screen:
/// the grid is scrolled until it is.
fn card(rig: &mut Rig, target: Target) -> Option<(u32, Rect, Rect)> {
    let id = [Group::Normal, Group::Incognito]
        .iter()
        .flat_map(|g| rig.app.data.tabs.tabs(*g).iter())
        .find(|t| t.target == target)?
        .id;
    let screen = rig.host.ctx.screen;
    let view = Rect { min: vec2(0.0, 60.0), max: vec2(screen.max.x, screen.max.y - 60.0) };
    for step in 0..8 {
        if let Some(c) = rig.app.tabs_ui.spots.cards.iter().find(|c| c.0 == id).copied()
            && view.contains(c.1.min)
            && view.contains(c.1.max)
        {
            rig.park_pointer();
            return Some(c);
        }
        let below = rig.app.tabs_ui.spots.cards.iter().find(|c| c.0 == id).is_some_and(|c| c.1.center().y > screen.center().y);
        let dy = if below || step >= 4 { 160.0 } else { -160.0 };
        rig.scroll(screen.center(), dy);
    }
    None
}

/// Grabs a motion, every second frame, into a contact sheet, then lets it settle.
fn motion(rig: &mut Rig, path: &str, mut each: impl FnMut(&mut Rig)) -> Result<(), String> {
    let mut frames = Vec::with_capacity(FRAMES);
    rig.wait(1);
    for _ in 0..FRAMES {
        frames.push(rig.grab(0.0, 0.5));
        each(rig);
        rig.wait(2);
    }
    sheet(&frames, 9, path)?;
    rig.settle(1.5);
    Ok(())
}

fn finger(id: u64, phase: rust_glass::input::TouchPhase, pos: Vec2) -> Event {
    Event::Finger { id, phase, pos }
}

/// A finger's tap.
fn tap(rig: &mut Rig, at: Vec2) {
    rig.step(&[finger(9, Started, at), Event::PointerMoved(at), Event::PointerDown]);
    rig.step(&[finger(9, Ended, at), Event::PointerUp]);
}

fn save(rig: &Rig, path: &str) -> Result<(), String> {
    rig.save(path)?;
    println!("{path}");
    Ok(())
}
