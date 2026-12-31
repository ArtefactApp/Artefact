//! Settings, Glass & motion, Folders, Tools, QR, Pages, Audio, Onboarding and
//! Quick Preview in every glass mode, light and dark, to
//! `rust-app/captures/rest`:
//! `cargo test -p artefact-app rest_captures -- --ignored --nocapture`.
//! `REST=settings,tools` picks scenes by the start of their names,
//! `REST_MODES=plain` picks glass modes, `REST_SIZE=1600x2560@2` another
//! window (its pictures then go to `rest/<size>`).

use rust_glass::input::Event;
use rust_glass::prelude::*;

use crate::capture::{PHONE, Rig, rig_at};
use crate::mock::{DocId, FolderId, MapId, NoteId};
use crate::screens::home::model::Card;
use crate::shell::{Route, ToolKind};

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../captures/rest");

type Setup = fn(&mut Rig);

fn none(_: &mut Rig) {}

/// Scrolls `screens` of 0.62 of the screen down.
fn scroll(rig: &mut Rig, screens: usize) {
    let s = rig.host.ctx.screen;
    for _ in 0..screens {
        rig.scroll(vec2(s.width() * 0.5, s.height() * 0.5), s.height() * 0.62);
    }
}

/// Taps the control a screen reader calls `label`.
fn tap(rig: &mut Rig, label: &str) {
    let at = rig.host.ctx.access_nodes().iter().find(|n| n.label.starts_with(label)).map(|n| n.rect.center());
    match at {
        Some(at) => {
            rig.click(at);
            rig.park_pointer();
            rig.settle(2.0);
        }
        None => println!("no control labelled {label}"),
    }
}

/// Lets worker threads deliver their pictures.
fn land(rig: &mut Rig) {
    for _ in 0..30 {
        rig.wait(2);
        std::thread::sleep(std::time::Duration::from_millis(8));
    }
    rig.settle(1.5);
}

fn folder(rig: &mut Rig, filled: bool) {
    let data = &mut rig.app.data;
    let f: FolderId = data.new_folder("School").expect("a folder");
    if filled {
        let note = data.notes[0].id;
        let list = data.todos[0].id;
        data.put_in_folder(&Card::Note(note).key(), Some(f));
        data.put_in_folder(&Card::Todo(list).key(), Some(f));
        data.put_in_folder(&Card::Map(MapId(1)).key(), Some(f));
    }
    rig.app.nav.start_at(Route::Folder(f));
    rig.settle(2.0);
}

fn scenes() -> Vec<(&'static str, Route, Setup)> {
    let qr = Route::ToolScreen(ToolKind::Qr);
    let voice = Route::ToolScreen(ToolKind::VoiceNotes);
    vec![
        ("settings", Route::Settings, none as Setup),
        ("settings-2", Route::Settings, |r| scroll(r, 1)),
        ("settings-3", Route::Settings, |r| scroll(r, 2)),
        ("settings-4", Route::Settings, |r| scroll(r, 4)),
        ("settings-categories", Route::Settings, |r| {
            r.app.screens.settings.open_on(crate::screens::settings::Page::Categories);
            r.settle(2.0);
        }),
        ("settings-language", Route::Settings, |r| {
            r.app.screens.settings.open_on(crate::screens::settings::Page::AppLanguage);
            r.settle(2.0);
        }),
        ("glass", Route::GlassAndMotion, none),
        ("glass-2", Route::GlassAndMotion, |r| scroll(r, 1)),
        ("glass-3", Route::GlassAndMotion, |r| scroll(r, 2)),
        ("folders-page", Route::Home, |r| folder(r, true)),
        ("folders-empty", Route::Home, |r| folder(r, false)),
        ("folders-menu", Route::Home, |r| {
            folder(r, true);
            tap(r, "Menu");
        }),
        ("tools", Route::Tools, none),
        ("tools-2", Route::Tools, |r| scroll(r, 1)),
        ("qr", qr, none),
        ("qr-details", qr, |r| tap(r, "Wi")),
        ("qr-library", qr, |r| tap(r, "QR library")),
        ("qr-scanner", Route::QrScanner, none),
        ("pages", Route::Pages(DocId(1)), |r| land(r)),
        ("pages-organize", Route::Pages(DocId(1)), |r| {
            r.app.screens.pages.open(DocId(1), 0, crate::screens::pages::Mode::Organizing);
            land(r);
        }),
        ("audio-voice", voice, none),
        ("audio-recording", voice, |r| {
            tap(r, crate::i18n::tr("create_voice"));
            r.wait(90);
        }),
        ("audio-read", Route::ToolScreen(ToolKind::ReadAloud), none),
        ("audio-thoughts", Route::Thoughts, none),
        ("note-tasks", Route::Note(NoteId(1)), |r| {
            if let Some(n) = r.app.data.note_mut(NoteId(1)) {
                n.body = "Before the trip\n- [ ] Tickets\n- [x] Passport\n  - [ ] A long line that has to wrap onto a second one to see where it goes".into();
                n.pictures.clear();
            }
            r.settle(1.5);
        }),
        ("onboarding-1", Route::Onboarding, none),
        ("onboarding-2", Route::Onboarding, |r| tap(r, "Continue")),
        ("onboarding-3", Route::Onboarding, |r| {
            tap(r, "Continue");
            tap(r, "Continue");
        }),
        ("onboarding-4", Route::Onboarding, |r| {
            tap(r, "Continue");
            tap(r, "Continue");
            tap(r, "Continue");
        }),
        ("quick_preview", Route::QuickPreview(DocId(3)), |r| land(r)),
        ("quick_preview-pdf", Route::QuickPreview(DocId(1)), |r| land(r)),
    ]
}

/// A real .xlsx through the engine (`SHEET_DOCS` names its folder): its
/// thumbnail in Files, then the reading and editing views.
#[test]
#[ignore = "needs SHEET_DOCS"]
fn rest_sheet_real() -> Result<(), String> {
    let Ok(folder) = std::env::var("SHEET_DOCS") else { return Ok(()) };
    crate::voice::disable();
    std::fs::create_dir_all(DIR).map_err(|e| e.to_string())?;
    let open = |route: Option<Route>| -> Result<Rig, String> {
        let dirs = crate::backend::AppDirs {
            state: std::env::temp_dir().join("artefact-sheet-real"),
            documents: vec![folder.clone().into()],
        };
        let mut app = crate::ArtefactApp::new();
        app.use_backend(crate::backend::start(&dirs, false));
        app.data.onboarded = true;
        let id = app.data.documents.iter().find(|d| d.name.ends_with(".xlsx")).map(|d| d.id).ok_or("no .xlsx")?;
        app.data.touch_recent(id);
        app.nav.start_at(route.unwrap_or(Route::Sheet(id)));
        let mut rig = Rig::new(app, PHONE)?;
        rig.host.ctx.set_insets([0.0, 36.0, 0.0, 20.0, 0.0]);
        rig.host.ctx.set_accessibility(true);
        rig.step(&[Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))]);
        for _ in 0..40 {
            rig.wait(10);
            std::thread::sleep(std::time::Duration::from_millis(60));
        }
        Ok(rig)
    };
    // The desk's Sheets shelf, where the workbook's picture is.
    let mut files = open(Some(Route::Home))?;
    files.app.screens.home.filter = crate::mock::Category::Sheets;
    land(&mut files);
    files.save(&format!("{DIR}/sheet-real-files.png"))?;
    open(Some(Route::Files))?.save(&format!("{DIR}/sheet-real-recent.png"))?;
    let mut rig = open(None)?;
    rig.save(&format!("{DIR}/sheet-real-view.png"))?;
    tap(&mut rig, "Edit");
    land(&mut rig);
    rig.save(&format!("{DIR}/sheet-real-edit.png"))?;
    Ok(())
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn rest_captures() -> Result<(), String> {
    crate::voice::disable();
    let size = std::env::var("REST_SIZE").ok().and_then(|s| crate::capture::parse_size(&s));
    let dir = match size {
        Some((w, h, _)) => format!("{DIR}/{w}x{h}"),
        None => DIR.to_string(),
    };
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let only = std::env::var("REST").unwrap_or_default();
    let modes = std::env::var("REST_MODES").unwrap_or_else(|_| "plain,legacy,experimental".into());
    for (name, route, setup) in scenes() {
        if !only.is_empty() && !only.split(',').any(|o| name.starts_with(o)) {
            continue;
        }
        for mode in modes.split(',') {
            for dark in [false, true] {
                let mut rig = rig_at(route, dark, size.unwrap_or(PHONE))?;
                rig.host.ctx.set_insets([0.0, 36.0, 0.0, 20.0, 0.0]);
                rig.host.ctx.set_accessibility(true);
                rig.host.ctx.theme.legacy_glass = mode == "legacy";
                rig.host.ctx.theme.experimental_glass = mode == "experimental";
                rig.step(&[Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))]);
                rig.settle(2.0);
                setup(&mut rig);
                rig.park_pointer();
                rig.settle(1.0);
                let tag = if dark { "-dark" } else { "" };
                rig.save(&format!("{dir}/{name}-{mode}{tag}.png"))?;
            }
        }
        println!("{name}");
    }
    Ok(())
}
