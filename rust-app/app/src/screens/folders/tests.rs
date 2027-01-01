//! Folders on a bare context (no GPU): the desk card, the page, the dialogs.
//! Captures: `cargo test -p artefact-app folder_captures -- --ignored --nocapture`.

use rust_glass::input::Event;
use rust_glass::prelude::*;

use crate::capture::{PHONE, Rig, rig_at};
use crate::mock::{Category, Data};
use crate::screens::home::model::{self, Card};
use crate::shell::Route;
use crate::soft::Soft;

/// A folder holding the first note and the first list.
fn filled(data: &mut Data) -> crate::mock::FolderId {
    let f = data.new_folder("School").unwrap();
    let note = data.notes[0].id;
    let list = data.todos[0].id;
    data.put_in_folder(&Card::Note(note).key(), Some(f));
    data.put_in_folder(&Card::Todo(list).key(), Some(f));
    f
}

fn labels(s: &Soft) -> Vec<String> {
    s.ctx.access_nodes().iter().map(|n| n.label.clone()).collect()
}

#[test]
fn a_note_in_a_folder_leaves_the_desk_and_the_folder_card_comes() {
    let mut d = Data::new();
    let note = d.notes[0].id;
    let before = model::cards(&d, Category::All);
    assert!(before.contains(&Card::Note(note)));
    let f = filled(&mut d);
    let after = model::cards(&d, Category::All);
    assert!(!after.contains(&Card::Note(note)));
    assert!(after.contains(&Card::Folder(f)));
    // The kinds' shelves still show it.
    assert!(model::cards(&d, Category::Notes).contains(&Card::Note(note)));
    assert_eq!(model::folder_count(&d, f), 2);
    assert_eq!(model::folder_cards(&d, f).len(), 2);
}

#[test]
fn a_note_is_in_one_folder_at_most_and_deleting_a_folder_frees_it() {
    let mut d = Data::new();
    let f = filled(&mut d);
    let g = d.new_folder("Trips").unwrap();
    let key = Card::Note(d.notes[0].id).key();
    d.put_in_folder(&key, Some(g));
    assert_eq!(d.folder_holding(&key), Some(g));
    assert_eq!(model::folder_count(&d, f), 1);
    d.delete_folder(g);
    assert_eq!(d.folder_holding(&key), None);
    assert!(model::cards(&d, Category::All).contains(&Card::Note(d.notes[0].id)));
}

#[test]
fn the_page_shows_the_name_and_its_cards() {
    let mut s = Soft::open(Route::Home);
    let f = filled(&mut s.app.data);
    s.app.nav.start_at(Route::Folder(f));
    s.wait(40);
    let l = labels(&s);
    assert!(l.iter().any(|x| x == "School"), "{l:?}");
}

#[test]
fn an_empty_folder_offers_a_note_that_lands_in_it() {
    let mut s = Soft::open(Route::Home);
    let f = s.app.data.new_folder("Empty").unwrap();
    s.app.nav.start_at(Route::Folder(f));
    s.wait(40);
    let at = s.ctx.access_nodes().iter().find(|n| n.label == crate::i18n::tr("create_note")).map(|n| n.rect.center());
    s.click(at.expect("a New note button"));
    s.wait(10);
    let Route::Note(n) = s.app.nav.current() else { panic!("no note opened: {:?}", s.app.nav.current()) };
    assert_eq!(s.app.data.folder_holding(&Card::Note(n).key()), Some(f));
}

#[test]
fn a_deleted_folder_leaves_its_page() {
    let mut s = Soft::open(Route::Home);
    let f = filled(&mut s.app.data);
    s.app.nav.push(Route::Folder(f));
    s.wait(30);
    s.app.data.delete_folder(f);
    s.wait(30);
    assert_eq!(s.app.nav.current(), Route::Home);
}

fn rig(route: Route, dark: bool, f: impl FnOnce(&mut Data) -> Route) -> Result<Rig, String> {
    let mut r = rig_at(route, dark, PHONE)?;
    r.host.ctx.set_insets([0.0, 28.0, 0.0, 18.0, 0.0]);
    r.app.data.onboarded = true;
    let to = f(&mut r.app.data);
    r.app.nav.start_at(to);
    r.step(&[Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))]);
    r.settle(1.5);
    Ok(r)
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn folder_captures() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../captures");
    for dark in [false, true] {
        let sfx = if dark { "-dark" } else { "" };
        let r = rig(Route::Home, dark, |d| Route::Folder(filled(d))).unwrap();
        r.save(&format!("{dir}/folder-page{sfx}.png")).unwrap();
        let r = rig(Route::Home, dark, |d| Route::Folder(d.new_folder("Trips").unwrap())).unwrap();
        r.save(&format!("{dir}/folder-empty{sfx}.png")).unwrap();
        let r = rig(Route::Home, dark, |d| {
            filled(d);
            Route::Home
        })
        .unwrap();
        r.save(&format!("{dir}/folder-desk{sfx}.png")).unwrap();
    }
}
