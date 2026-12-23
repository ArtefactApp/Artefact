//! Renders the to-do editor to `rust-app/captures` without a window and
//! plays what a person does with it:
//! `cargo test -p artefact-app todo_ -- --ignored --nocapture`.

use rust_glass::accessibility::Role;
use rust_glass::input::{Event, Key};
use rust_glass::prelude::*;

use crate::ArtefactApp;
use crate::capture::{PHONE, Rig};
use crate::mock::ListId;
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
    rig.host.ctx.set_accessibility(true);
    insets(&mut rig, 0.0);
    rig.step(&[Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))]);
    rig.settle(2.5);
    Ok(rig)
}

/// The desk with the list on top of it, so Back works.
fn open(id: ListId) -> ArtefactApp {
    let mut app = ArtefactApp::new();
    app.nav.push(Route::Todo(id));
    app
}

fn save(rig: &Rig, name: &str) -> Result<(), String> {
    rig.save(&format!("{DIR}/{name}.png"))
}

fn type_text(rig: &mut Rig, text: &str) {
    rig.step(&[Event::Text(text.into())]);
    rig.wait(2);
}

/// Where the ticks are, top to bottom.
fn ticks(rig: &mut Rig) -> Vec<Vec2> {
    let mut v: Vec<Vec2> = rig
        .host
        .ctx
        .access_nodes()
        .iter()
        .filter(|n| n.role == Role::CheckBox)
        .map(|n| n.rect.center())
        .collect();
    v.sort_by(|a, b| a.y.total_cmp(&b.y));
    v
}

fn texts(rig: &Rig, id: ListId) -> Vec<String> {
    rig.app.data.todo(id).map(|l| l.items.iter().map(|i| i.text.clone()).collect()).unwrap_or_default()
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn todo_captures() -> Result<(), String> {
    std::fs::create_dir_all(DIR).map_err(|e| e.to_string())?;

    for (dark, tag) in [(false, "todo-view"), (true, "todo-view-dark")] {
        let rig = start(open(ListId(1)), dark)?;
        save(&rig, tag)?;
    }

    // A new list: the title has the keyboard, one empty row below it.
    let mut app = ArtefactApp::new();
    let id = app.data.new_todo();
    app.nav.push(Route::Todo(id));
    let mut rig = start(app, false)?;
    insets(&mut rig, 300.0);
    rig.settle(1.5);
    save(&rig, "todo-new")?;

    // Typing: the title, Enter into the first row, Enter for the next ones.
    type_text(&mut rig, "Groceries");
    rig.key(Key::Enter);
    rig.wait(3);
    for (i, item) in ["Milk", "Eggs", "Bread", "Coffee", "Olive oil"].iter().enumerate() {
        type_text(&mut rig, item);
        if i < 4 {
            rig.key(Key::Enter);
            rig.wait(3);
        }
    }
    rig.settle(1.0);
    save(&rig, "todo-typing")?;
    assert_eq!(texts(&rig, id), ["Milk", "Eggs", "Bread", "Coffee", "Olive oil"]);

    // Enter makes a row, Backspace on it takes it away again and the row
    // above has the keyboard.
    rig.key(Key::Enter);
    rig.wait(3);
    assert_eq!(texts(&rig, id).len(), 6);
    save(&rig, "todo-new-row")?;
    rig.key(Key::Backspace);
    rig.wait(3);
    assert_eq!(texts(&rig, id), ["Milk", "Eggs", "Bread", "Coffee", "Olive oil"]);
    type_text(&mut rig, "!");
    assert_eq!(texts(&rig, id)[4], "Olive oil!");
    rig.key(Key::Backspace);
    rig.wait(2);

    // The keyboard goes down; tick Milk and Bread.
    rig.key(Key::Escape);
    rig.wait(2);
    insets(&mut rig, 0.0);
    rig.settle(2.0);
    let t = ticks(&mut rig);
    assert_eq!(t.len(), 5, "{t:?}");
    rig.click(t[0]);
    rig.settle(1.0);
    rig.click(t[2]);
    rig.settle(1.5);
    save(&rig, "todo-ticked")?;
    let done: Vec<bool> = rig.app.data.todo(id).map(|l| l.items.iter().map(|i| i.done).collect()).unwrap_or_default();
    assert_eq!(done, [true, false, true, false, false]);

    // The More menu.
    rig.click(vec2(376.0, 46.0));
    rig.wait(70);
    save(&rig, "todo-menu")?;
    rig.key(Key::Escape);
    rig.settle(1.5);

    // Clear ticked items: the second button of the toolbar.
    rig.click(vec2(184.0, 858.0));
    rig.settle(1.5);
    save(&rig, "todo-cleared")?;
    assert_eq!(texts(&rig, id), ["Eggs", "Coffee", "Olive oil"]);

    // Add an item, and a photo.
    rig.click(vec2(140.0, 858.0));
    rig.settle(1.0);
    assert_eq!(texts(&rig, id).len(), 4);
    rig.key(Key::Escape);
    rig.wait(2);
    rig.click(vec2(272.0, 858.0));
    rig.settle(1.5);
    save(&rig, "todo-photo")?;
    assert_eq!(rig.app.data.todo(id).map(|l| l.pictures.len()), Some(1));

    // Back leaves; the empty row stays in the list.
    rig.key(Key::Escape);
    rig.settle(2.0);
    assert_eq!(rig.app.nav.current(), Route::Home);
    assert!(rig.app.data.todo(id).is_some());
    save(&rig, "todo-home")?;
    Ok(())
}

#[test]
#[ignore = "renders on the GPU"]
fn todo_empty_is_thrown_away() -> Result<(), String> {
    let mut app = ArtefactApp::new();
    let id = app.data.new_todo();
    app.nav.push(Route::Todo(id));
    let mut rig = start(app, false)?;
    rig.key(Key::Escape);
    rig.wait(2);
    rig.key(Key::Escape);
    rig.settle(2.0);
    assert_eq!(rig.app.nav.current(), Route::Home);
    assert!(rig.app.data.todo(id).is_none(), "an empty list is not kept");
    Ok(())
}

/// From the desk: the list opens, a tick written there shows on the desk card.
#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn todo_from_the_desk() -> Result<(), String> {
    let mut rig = start(ArtefactApp::new(), false)?;
    // The title of the Onboarding card.
    rig.click(vec2(110.0, 245.0));
    rig.settle(1.5);
    assert_eq!(rig.app.nav.current(), Route::Todo(ListId(2)));
    save(&rig, "todo-from-desk")?;
    rig.host.ctx.set_accessibility(true);
    rig.settle(0.3);
    let t = ticks(&mut rig);
    assert_eq!(t.len(), 3, "{t:?}");
    rig.click(t[1]);
    rig.settle(1.0);
    assert!(rig.app.data.todo(ListId(2)).is_some_and(|l| l.items[1].done));
    rig.key(Key::Escape);
    rig.settle(2.0);
    assert_eq!(rig.app.nav.current(), Route::Home);
    save(&rig, "todo-back-on-desk")?;
    Ok(())
}
