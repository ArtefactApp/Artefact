//! Real files through the engine, rendered to `rust-app/captures`:
//! `OFFICE_DOCS=<folder with a .docx, .pptx, .txt> cargo test -p artefact-app office_real -- --ignored --nocapture`.

use rust_glass::input::Event;
use rust_glass::prelude::*;

use crate::backend::{self, AppDirs};
use crate::capture::{PHONE, Rig};
use crate::mock::{DocKind, ThemeChoice};
use crate::shell::Route;
use crate::ArtefactApp;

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
        // Edit, tap the first paragraph, type, bold, Done.
        word.click(vec2(206.0, 800.0));
        word.wait(20);
        word.click(vec2(150.0, 190.0));
        word.wait(20);
        word.step(&[Event::Text(" (edited)".into())]);
        word.wait(10);
        shoot(&word, "word-editing", dark).unwrap();
        let text = word.app.screens.office.test_first_text();
        println!("first paragraph: {text:?}");

        let deck = rig(&folder, DocKind::Slides, ".pptx", dark).unwrap();
        shoot(&deck, "deck", dark).unwrap();
        let txt = rig(&folder, DocKind::Text, ".txt", dark).unwrap();
        shoot(&txt, "text", dark).unwrap();
    }
}
