//! Real files through the engine, rendered to `rust-app/captures`:
//! `OFFICE_DOCS=<folder with a .docx, .pptx, .txt> cargo test -p artefact-app office_real -- --ignored --nocapture`.

use rust_glass::input::{Event, Key, TouchPhase};
use rust_glass::prelude::*;

use crate::ArtefactApp;
use crate::backend::{self, AppDirs};
use crate::capture::{PHONE, Rig};
use crate::mock::{DocKind, ThemeChoice};
use crate::shell::Route;

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../captures");

fn rig(folder: &str, kind: DocKind, ext: &str, dark: bool) -> Result<Rig, String> {
    let state = std::env::temp_dir().join("artefact-office-real");
    let dirs = AppDirs { state, documents: vec![folder.into()] };
    let mut app = ArtefactApp::new();
    app.use_backend(backend::start(&dirs, false));
    if dark {
        app.data.theme = ThemeChoice::Dark;
    }
    let id = app
        .data
        .documents
        .iter()
        .find(|d| d.kind == kind && d.name.to_lowercase().ends_with(ext))
        .map(|d| d.id)
        .ok_or("no such file in the folder")?;
    app.nav.start_at(Route::Office(id));
    let mut rig = Rig::new(app, PHONE)?;
    rig.host.ctx.set_accessibility(true);
    rig.step(&[Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))]);
    // The engine opens and reads on its threads.
    for _ in 0..40 {
        rig.wait(15);
        std::thread::sleep(std::time::Duration::from_millis(60));
    }
    Ok(rig)
}

fn shoot(rig: &Rig, name: &str, dark: bool) -> Result<(), String> {
    std::fs::create_dir_all(DIR).map_err(|e| e.to_string())?;
    rig.save(&format!("{DIR}/office-real-{name}{}.png", if dark { "-dark" } else { "" }))
}

#[test]
#[ignore = "needs OFFICE_DOCS"]
fn office_real_word_and_deck() {
    let Ok(folder) = std::env::var("OFFICE_DOCS") else { return };
    for dark in [false, true] {
        let mut word = rig(&folder, DocKind::Word, ".docx", dark).unwrap();
        shoot(&word, "word", dark).unwrap();
        // Edit, tap the first paragraph, type, bold, Done: saved to the file.
        click(&mut word, "Edit");
        word.wait(20);
        word.click(vec2(150.0, 113.0));
        word.wait(20);
        word.step(&[Event::Text(" (edited)".into())]);
        word.wait(10);
        click(&mut word, "Bold");
        word.wait(10);
        shoot(&word, "word-editing", dark).unwrap();
        click(&mut word, "Done");
        for _ in 0..20 {
            word.wait(10);
            std::thread::sleep(std::time::Duration::from_millis(60));
        }
        shoot(&word, "word-saved", dark).unwrap();
        println!(
            "after Done: {:?} {}",
            word.app.screens.office.test_first_text(),
            word.app.screens.office.test_state()
        );
        // A fresh open reads the saved file.
        let mut again = rig(&folder, DocKind::Word, ".docx", dark).unwrap();
        println!("reopened: {:?}", again.app.screens.office.test_first_text());
        // Export as PDF writes a PDF next to the file.
        let pdf = std::path::Path::new(&folder).join("sample.pdf");
        let _ = std::fs::remove_file(&pdf);
        click(&mut again, "Aperture, document menu");
        again.wait(30);
        click(&mut again, "Export as PDF");
        for _ in 0..40 {
            again.wait(5);
            std::thread::sleep(std::time::Duration::from_millis(60));
        }
        shoot(&again, "word-exported", dark).unwrap();
        println!("exported pdf: {}", pdf.is_file());

        let deck = rig(&folder, DocKind::Slides, ".pptx", dark).unwrap();
        shoot(&deck, "deck", dark).unwrap();
        let txt = rig(&folder, DocKind::Text, ".txt", dark).unwrap();
        shoot(&txt, "text", dark).unwrap();
    }
}

/// Taps the control a screen reader calls `label`.
fn click(rig: &mut Rig, label: &str) {
    let nodes = rig.host.ctx.access_nodes();
    let at = nodes
        .iter()
        .find(|n| n.label == label)
        .unwrap_or_else(|| panic!("no {label}: {:?}", nodes.iter().map(|n| &n.label).collect::<Vec<_>>()))
        .rect
        .center();
    tap(rig, at);
}

fn tap(rig: &mut Rig, at: Vec2) {
    let finger = |phase| Event::Finger { id: 9, phase, pos: at };
    // The pointer is there before it goes down, or the pager reads a drag.
    rig.step(&[Event::PointerMoved(at)]);
    rig.step(&[finger(TouchPhase::Started), Event::PointerMoved(at), Event::PointerDown]);
    rig.step(&[finger(TouchPhase::Ended), Event::PointerUp]);
    rig.park_pointer();
}

/// The glass modes each screen is checked in: plain, Legacy, Experimental.
const GLASS_MODES: [&str; 3] = ["plain", "legacy", "experimental"];

/// `doc` on the owner's iPhone size, mock backend.
pub(crate) fn phone(route: Route, dark: bool, mode: &str) -> Rig {
    let mut app = ArtefactApp::new();
    if dark {
        app.data.theme = ThemeChoice::Dark;
    }
    app.nav.push(route);
    let mut rig = Rig::new(app, (856, 1852, 2.0)).unwrap();
    rig.host.ctx.set_insets([0.0, 47.0, 0.0, 20.0, 0.0]);
    rig.host.ctx.set_accessibility(true);
    rig.host.ctx.theme.legacy_glass = mode == "legacy";
    rig.host.ctx.theme.experimental_glass = mode == "experimental";
    rig.step(&[Event::Touch(true), Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))]);
    run(&mut rig, 90);
    rig
}

/// Frames in real time, so the pictures come in.
fn run(rig: &mut Rig, frames: usize) {
    for i in 0..frames {
        rig.step(&[]);
        if i % 6 == 0 {
            std::thread::sleep(std::time::Duration::from_millis(12));
        }
    }
}

fn save(rig: &Rig, name: &str) {
    std::fs::create_dir_all(DIR).unwrap();
    rig.save(&format!("{DIR}/office-{name}.png")).unwrap();
}

fn modes() -> impl Iterator<Item = (&'static str, bool, String)> {
    GLASS_MODES.iter().flat_map(|m| {
        [(*m, false, m.to_string()), (*m, true, format!("{m}-dark"))]
    })
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn office_slides() {
    for (mode, dark, tag) in modes() {
        let route = Route::Office(crate::mock::DocId(5));
        let mut rig = phone(route, dark, mode);
        save(&rig, &format!("10-deck-{tag}"));
        click(&mut rig, "More");
        run(&mut rig, 70);
        save(&rig, &format!("11-deck-more-{tag}"));
        rig.key(Key::Escape);
        run(&mut rig, 60);
        click(&mut rig, "Pitch deck, document menu");
        run(&mut rig, 70);
        save(&rig, &format!("12-deck-title-{tag}"));
        rig.key(Key::Escape);
        run(&mut rig, 60);
        click(&mut rig, "Thumbnails");
        run(&mut rig, 120);
        save(&rig, &format!("13-deck-sidebar-{tag}"));
        rig.key(Key::Escape);
        run(&mut rig, 90);
        click(&mut rig, "Present");
        run(&mut rig, 90);
        save(&rig, &format!("14-deck-present-{tag}"));
        rig.key(Key::Escape);
        run(&mut rig, 60);
        click(&mut rig, "Info");
        run(&mut rig, 90);
        save(&rig, &format!("15-deck-info-{tag}"));
        rig.key(Key::Escape);
        run(&mut rig, 90);
        click(&mut rig, "Speaker notes");
        run(&mut rig, 90);
        save(&rig, &format!("16-deck-notes-{tag}"));
        rig.key(Key::Escape);
        run(&mut rig, 90);
        click(&mut rig, "Pitch deck, document menu");
        run(&mut rig, 60);
        click(&mut rig, "Export\u{2026}");
        run(&mut rig, 120);
        save(&rig, &format!("17-deck-export-{tag}"));
    }
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn office_text() {
    for (mode, dark, tag) in modes() {
        let mut rig = phone(Route::Office(crate::mock::DocId(6)), dark, mode);
        save(&rig, &format!("30-text-{tag}"));
        click(&mut rig, "More");
        run(&mut rig, 70);
        save(&rig, &format!("31-text-more-{tag}"));
        rig.key(Key::Escape);
        run(&mut rig, 60);
        click(&mut rig, "Edit");
        run(&mut rig, 90);
        tap(&mut rig, vec2(30.0, 118.0));
        run(&mut rig, 90);
        save(&rig, &format!("32-text-typing-{tag}"));
    }
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn office_word() {
    for (mode, dark, tag) in modes() {
        let mut rig = phone(Route::Office(crate::mock::DocId(3)), dark, mode);
        save(&rig, &format!("20-word-{tag}"));
        rig.scroll(vec2(214.0, 500.0), 420.0);
        run(&mut rig, 20);
        save(&rig, &format!("21-word-scrolled-{tag}"));
        rig.scroll(vec2(214.0, 500.0), -4000.0);
        run(&mut rig, 150);
        click(&mut rig, "Edit");
        run(&mut rig, 90);
        save(&rig, &format!("22-word-edit-{tag}"));
        tap(&mut rig, vec2(214.0, 190.0));
        run(&mut rig, 90);
        save(&rig, &format!("23-word-typing-{tag}"));
        for (panel, n) in [("Paragraph style", 24), ("Align text", 25), ("List", 26)] {
            click(&mut rig, panel);
            run(&mut rig, 70);
            save(&rig, &format!("{n}-word-panel-{tag}"));
            rig.key(Key::Escape);
            run(&mut rig, 60);
        }
        click(&mut rig, "Done");
        run(&mut rig, 260);
        save(&rig, &format!("27-word-done-{tag}"));
    }
}

/// A Markdown file is read from disk, so this one runs on the engine.
#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn office_markdown() {
    let folder = std::env::temp_dir().join("artefact-md-capture");
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let text = "# Trip to Hampi

Take the **night train** and book the *ferry* early.

- [x] Tickets
- [ ] Sunscreen

## Plan

1. Temples
2. River

> Carry water.

```
budget = 12000
```
";
    for (mode, dark, tag) in modes() {
        std::fs::write(folder.join("Trip.md"), text).unwrap();
        let dirs = AppDirs { state: folder.join("state"), documents: vec![folder.clone()] };
        let mut app = ArtefactApp::new();
        app.use_backend(backend::start(&dirs, false));
        if dark {
            app.data.theme = ThemeChoice::Dark;
        }
        let id = app.data.documents.iter().find(|d| d.name.ends_with(".md")).unwrap().id;
        app.nav.push(Route::Office(id));
        let mut rig = Rig::new(app, (856, 1852, 2.0)).unwrap();
        rig.host.ctx.set_insets([0.0, 47.0, 0.0, 20.0, 0.0]);
        rig.host.ctx.set_accessibility(true);
        rig.host.ctx.theme.legacy_glass = mode == "legacy";
        rig.host.ctx.theme.experimental_glass = mode == "experimental";
        rig.step(&[Event::Touch(true), Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))]);
        run(&mut rig, 120);
        save(&rig, &format!("40-md-{tag}"));
        click(&mut rig, "Add");
        run(&mut rig, 70);
        save(&rig, &format!("41-md-add-{tag}"));
        rig.key(Key::Escape);
        run(&mut rig, 60);
        click(&mut rig, "More");
        run(&mut rig, 70);
        save(&rig, &format!("42-md-more-{tag}"));
        rig.key(Key::Escape);
        run(&mut rig, 60);
        tap(&mut rig, vec2(60.0, 222.0));
        run(&mut rig, 90);
        save(&rig, &format!("43-md-writing-{tag}"));
    }
}
