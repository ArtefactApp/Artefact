//! Renders the note editor to `rust-app/captures` without a window and plays
//! what a person does with it:
//! `cargo test -p artefact-app note_ -- --ignored --nocapture`.

use rust_glass::input::{Event, Key, Modifiers};
use rust_glass::prelude::*;

use crate::ArtefactApp;
use crate::capture::{PHONE, Rig};
use crate::mock::NoteId;
use crate::shell::Route;

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../captures");

/// Phone insets: status bar, gesture bar and, when `keyboard`, the keyboard.
fn insets(rig: &mut Rig, keyboard: f32) {
    rig.host.ctx.set_insets([0.0, 28.0, 0.0, 18.0, keyboard]);
}

fn start(mut app: ArtefactApp, dark: bool) -> Result<Rig, String> {
    if dark {
        app.data.theme = crate::mock::ThemeChoice::Dark;
    }
    let mut rig = Rig::new(app, PHONE)?;
    insets(&mut rig, 0.0);
    rig.step(&[Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))]);
    rig.settle(2.5);
    Ok(rig)
}

/// The desk with the note on top of it, so Back works.
fn open(id: NoteId) -> ArtefactApp {
    let mut app = ArtefactApp::new();
    app.nav.push(Route::Note(id));
    app
}

fn save(rig: &Rig, name: &str) -> Result<(), String> {
    rig.save(&format!("{DIR}/{name}.png"))
}

fn type_text(rig: &mut Rig, text: &str) {
    rig.step(&[Event::Text(text.into())]);
    rig.wait(2);
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn note_captures() -> Result<(), String> {
    std::fs::create_dir_all(DIR).map_err(|e| e.to_string())?;

    // A note with its pictures, light and dark, and the one with bold.
    for (dark, tag) in [(false, "note-pictures"), (true, "note-pictures-dark")] {
        let rig = start(open(NoteId(3)), dark)?;
        save(&rig, tag)?;
    }
    let rig = start(open(NoteId(2)), false)?;
    save(&rig, "note-bold")?;

    // A new note: the title has the keyboard.
    let mut app = ArtefactApp::new();
    let id = app.data.new_note();
    app.nav.push(Route::Note(id));
    let mut rig = start(app, false)?;
    insets(&mut rig, 300.0);
    rig.settle(1.5);
    save(&rig, "note-new")?;

    // Typing: the title, Enter into the body, a heading and a bold run.
    type_text(&mut rig, "Design review");
    rig.key(Key::Enter);
    rig.wait(3);
    type_text(&mut rig, "Agenda");
    // Heading in the toolbar (second button).
    rig.click(vec2(162.0, 548.0));
    rig.settle(0.5);
    rig.key(Key::Enter);
    rig.wait(2);
    type_text(&mut rig, "The glass desk needs a softer shadow and the menu morph should feel like a drip.");
    rig.key(Key::Enter);
    rig.wait(2);
    // Bold in the toolbar (first button): the caret lands between the marks.
    rig.click(vec2(118.0, 548.0));
    rig.settle(0.5);
    type_text(&mut rig, "Important:");
    rig.key(Key::Right);
    rig.key(Key::Right);
    type_text(&mut rig, " ship the viewer first. Then the notes and the to-do widget.");
    rig.settle(1.0);
    save(&rig, "note-typing")?;
    {
        let n = rig.app.data.note(id).ok_or("the note is gone")?;
        assert_eq!(n.title, "Design review");
        assert!(n.body.starts_with("# Agenda\nThe glass desk"), "{:?}", n.body);
        assert!(n.body.contains("**Important:** ship"), "{:?}", n.body);
        assert_eq!(n.updated, crate::mock::Stamp::NOW);
    }

    // Back hides the keyboard first.
    rig.key(Key::Escape);
    rig.wait(2);
    insets(&mut rig, 0.0);
    rig.settle(2.0);
    save(&rig, "note-keyboard-down")?;
    assert_eq!(rig.app.nav.current(), Route::Note(id));

    // The More menu.
    rig.click(vec2(376.0, 46.0));
    rig.wait(70);
    save(&rig, "note-menu")?;
    rig.key(Key::Escape);
    rig.settle(1.5);

    // Two pictures in a note: Add a photo is the last button.
    rig.click(vec2(294.0, 858.0));
    rig.settle(1.0);
    rig.click(vec2(294.0, 858.0));
    rig.settle(1.5);
    save(&rig, "note-photos")?;
    assert_eq!(rig.app.data.note(id).map(|n| n.pictures.len()), Some(2));
    // Its remove button.
    let before = rig.app.data.note(id).map_or(0, |n| n.pictures.len());
    rig.click(vec2(127.0, 482.0));
    rig.settle(1.0);
    let after = rig.app.data.note(id).map_or(0, |n| n.pictures.len());
    println!("pictures {before} -> {after}");

    // Pin and delete from the menu.
    rig.click(vec2(376.0, 46.0));
    rig.wait(70);
    rig.click(vec2(300.0, 78.0));
    rig.settle(1.5);
    assert!(rig.app.data.note(id).is_some_and(|n| n.pinned), "pinned");
    rig.click(vec2(376.0, 46.0));
    rig.wait(70);
    rig.click(vec2(300.0, 160.0));
    rig.settle(2.0);
    assert!(rig.app.data.note(id).is_none(), "deleted");
    assert_eq!(rig.app.nav.current(), Route::Home);
    save(&rig, "note-deleted-home")?;
    Ok(())
}

#[test]
#[ignore = "renders on the GPU"]
fn note_empty_is_thrown_away() -> Result<(), String> {
    let mut app = ArtefactApp::new();
    let id = app.data.new_note();
    app.nav.push(Route::Note(id));
    let mut rig = start(app, false)?;
    rig.key(Key::Escape);
    rig.wait(2);
    // The first Escape hides the keyboard, the second leaves.
    rig.key(Key::Escape);
    rig.settle(2.0);
    assert_eq!(rig.app.nav.current(), Route::Home);
    assert!(rig.app.data.note(id).is_none(), "an empty note is not kept");
    Ok(())
}

/// Bold on a selection, undo, a click that puts the caret, and a long note
/// that scrolls to keep the caret in sight.
#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn note_editing() -> Result<(), String> {
    let mut app = ArtefactApp::new();
    let id = app.data.new_note();
    app.nav.push(Route::Note(id));
    let mut rig = start(app, false)?;
    insets(&mut rig, 300.0);
    rig.settle(1.5);
    type_text(&mut rig, "A title");
    rig.key(Key::Enter);
    rig.wait(3);
    type_text(&mut rig, "make it loud");
    let body = |rig: &Rig| rig.app.data.note(id).map(|n| n.body.clone()).unwrap_or_default();

    // Select the last word with Shift+Left, then Bold twice.
    let shift = Modifiers { shift: true, ..Default::default() };
    rig.step(&[Event::Modifiers(shift)]);
    for _ in 0..4 {
        rig.key(Key::Left);
    }
    rig.step(&[Event::Modifiers(Modifiers::default())]);
    rig.click(vec2(118.0, 548.0));
    rig.settle(0.5);
    assert_eq!(body(&rig), "make it **loud**");
    rig.click(vec2(118.0, 548.0));
    rig.settle(0.5);
    assert_eq!(body(&rig), "make it loud");
    // Ctrl+Z brings the bold back, the keyboard stays up throughout.
    rig.step(&[Event::Modifiers(Modifiers { ctrl: true, command: true, ..Default::default() })]);
    rig.key(Key::Char('z'));
    rig.step(&[Event::Modifiers(Modifiers::default())]);
    rig.wait(2);
    assert_eq!(body(&rig), "make it **loud**");
    assert!(rig.host.ctx.ime_field.is_some(), "the keyboard is still up");

    // A click in the text puts the caret there.
    rig.click(vec2(40.0, 228.0));
    rig.wait(2);
    type_text(&mut rig, "Z");
    println!("after a click: {:?}", body(&rig));
    assert!(body(&rig).contains('Z') && !body(&rig).ends_with('Z'), "{:?}", body(&rig));

    // A long note: the page follows the caret.
    for i in 0..30 {
        rig.step(&[Event::Text(format!("
Line number {i} of a long note"))]);
        rig.wait(2);
    }
    rig.settle(1.5);
    save(&rig, "note-long")?;

    // A picture opens in the photo editor.
    let mut app = ArtefactApp::new();
    app.nav.push(Route::Note(NoteId(3)));
    let mut rig = start(app, false)?;
    rig.click(vec2(60.0, 520.0));
    rig.settle(2.0);
    assert!(matches!(rig.app.nav.current(), Route::PhotoEditor(_)), "{:?}", rig.app.nav.current());
    Ok(())
}

/// A selection over wrapped lines and bold marks, and a finger's long press.
#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn note_selection() -> Result<(), String> {
    let mut app = ArtefactApp::new();
    app.nav.push(Route::Note(NoteId(2)));
    let mut rig = start(app, false)?;
    // A click in the text, then Shift+Down and Shift+Right select over lines.
    rig.click(vec2(70.0, 252.0));
    rig.wait(2);
    let shift = Modifiers { shift: true, ..Default::default() };
    rig.step(&[Event::Modifiers(shift)]);
    rig.key(Key::Down);
    for _ in 0..6 {
        rig.key(Key::Right);
    }
    rig.step(&[Event::Modifiers(Modifiers::default())]);
    rig.wait(30);
    save(&rig, "note-selection")?;
    let (a, b) = crate::kit::field::selection(&mut rig.host.ctx, Id::new(("note body", NoteId(2))));
    assert!(b > a + 10, "a selection over two lines: {a}..{b}");

    // A finger: a tap puts the caret, a long press selects the word with its handles.
    let mut app = ArtefactApp::new();
    app.nav.push(Route::Note(NoteId(2)));
    let mut rig = start(app, false)?;
    rig.step(&[Event::Touch(true)]);
    rig.click(vec2(120.0, 230.0));
    rig.wait(3);
    assert!(rig.host.ctx.ime_field.is_some(), "a tap brings the keyboard");
    rig.hold(vec2(120.0, 230.0), 40);
    save(&rig, "note-touch-select")?;
    rig.release();
    rig.wait(3);
    let (a, b) = crate::kit::field::selection(&mut rig.host.ctx, Id::new(("note body", NoteId(2))));
    assert!(b > a, "a long press selects a word: {a}..{b}");
    assert!(rig.host.ctx.text_toolbar.is_some(), "and asks for the system's text toolbar");
    Ok(())
}

/// From the desk and back to it: what was written shows on the desk card.
#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn note_from_the_desk() -> Result<(), String> {
    let mut rig = start(ArtefactApp::new(), false)?;
    // The Design review card of the desk.
    rig.click(vec2(100.0, 500.0));
    rig.settle(1.5);
    assert_eq!(rig.app.nav.current(), Route::Note(NoteId(1)));
    save(&rig, "note-from-desk")?;
    // Change the title at its end.
    rig.click(vec2(200.0, 150.0));
    rig.wait(2);
    rig.key(Key::End);
    type_text(&mut rig, " 2027");
    assert_eq!(rig.app.data.note(NoteId(1)).map(|n| n.title.clone()).as_deref(), Some("Design review 2027"));
    rig.key(Key::Escape);
    rig.wait(2);
    rig.key(Key::Escape);
    rig.settle(2.0);
    assert_eq!(rig.app.nav.current(), Route::Home);
    save(&rig, "note-back-on-desk")?;
    Ok(())
}
