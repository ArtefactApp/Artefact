//! Plays the audio screens on a bare context (no GPU): the player bar, the
//! mock reading, the recorder and the voice comment sheet.

use rust_glass::prelude::*;

use super::*;
use crate::mock::DocId;
use crate::shell::{Route, ToolKind};
use crate::soft::Soft;

fn read_aloud() -> Soft {
    Soft::open(Route::ToolScreen(ToolKind::ReadAloud))
}

fn voice_notes() -> Soft {
    Soft::open(Route::ToolScreen(ToolKind::VoiceNotes))
}

fn ra(s: &Soft) -> &read_aloud::State {
    &s.app.screens.audio.read_aloud
}

fn vn(s: &Soft) -> &voice_notes::State {
    &s.app.screens.audio.voice_notes
}

// The bar of 150 points at the foot of a 874 point area: its transport row.
const PLAY: Vec2 = vec2(206.0, 819.0);
const BACK: Vec2 = vec2(130.0, 819.0);
const FORWARD: Vec2 = vec2(282.0, 819.0);
const STOP: Vec2 = vec2(412.0 - 12.0 - 12.0 - 17.0, 874.0 - 8.0 - 10.0 - 17.0);

#[test]
fn read_aloud_waits_to_be_played_and_reads_by_the_clock() {
    let mut s = read_aloud();
    assert!(!ra(&s).is_playing());
    assert_eq!(ra(&s).position(), (0, 0));
    s.click(PLAY);
    assert!(ra(&s).is_playing());
    s.wait(60 * 6);
    assert!(ra(&s).position() != (0, 0), "moved on: {:?}", ra(&s).position());
    // Pause.
    s.click(PLAY);
    assert!(!ra(&s).is_playing());
    let at = ra(&s).position();
    s.wait(120);
    assert_eq!(ra(&s).position(), at, "paused stays");
}

#[test]
fn skip_buttons_move_fifteen_seconds_of_words_and_stop_rewinds() {
    let mut s = read_aloud();
    s.click(FORWARD);
    let moved = ra(&s).position();
    assert!(moved != (0, 0), "{moved:?}");
    s.click(BACK);
    assert_eq!(ra(&s).position(), (0, 0));
    s.click(PLAY);
    s.wait(120);
    s.click(STOP);
    assert!(!ra(&s).is_playing());
    assert_eq!(ra(&s).position(), (0, 0));
}

#[test]
fn a_tap_on_the_text_moves_the_reading() {
    let mut s = read_aloud();
    let mut y = 260.0;
    while !ra(&s).has_started() && y < 700.0 {
        s.click(vec2(150.0, y));
        y += 24.0;
    }
    assert!(ra(&s).has_started(), "a tap landed on a paragraph");
}

#[test]
fn reading_a_document_to_the_end_finishes_it() {
    let mut s = read_aloud();
    s.app.data.read_aloud_doc = Some(DocId(6));
    s.wait(2);
    s.click(PLAY);
    // Fast: 2.0x for as long as it takes.
    for _ in 0..200 {
        for _ in 0..60 * 5 {
            s.step(&[]);
        }
        if !ra(&s).is_playing() {
            break;
        }
    }
    assert!(ra(&s).is_finished(), "it ended");
}

#[test]
fn back_leaves_and_stops() {
    let mut s = read_aloud();
    s.click(PLAY);
    s.click(vec2(14.0 + 22.0, 28.0 + 10.0 + 22.0));
    s.wait(40);
    assert_eq!(s.route(), Route::Home);
    assert!(!ra(&s).is_playing());
}

#[test]
fn the_voice_notes_list_the_mock_notes() {
    let s = voice_notes();
    assert_eq!(s.app.data.voices.len(), 3);
    assert!(!vn(&s).recording());
}

#[test]
fn recording_stops_asks_for_a_name_and_keeps_the_note() {
    let mut s = voice_notes();
    s.click(vec2(206.0, 874.0 - 14.0 - 27.0));
    assert!(vn(&s).recording());
    s.wait(150);
    // The stop button at the right of the capsule.
    s.click(vec2(206.0 + 170.0 - 8.0 - 27.0, 874.0 - 14.0 - 33.0));
    s.wait(10);
    assert!(!vn(&s).recording());
    assert!(vn(&s).naming_open(), "asked for a name");
    s.wait(40);
    // Save, the wide button of the sheet: near the sheet's foot.
    s.step(&[rust_glass::input::Event::Key(rust_glass::input::Key::Enter)]);
    s.wait(10);
    assert_eq!(s.app.data.voices.len(), 4);
    assert_eq!(s.app.data.voices[0].title, "Voice note 4");
    assert!(s.app.data.voices[0].duration_ms >= 2000);
}

#[test]
fn cancel_keeps_nothing() {
    let mut s = voice_notes();
    s.click(vec2(206.0, 874.0 - 14.0 - 27.0));
    s.wait(100);
    s.click(vec2(206.0 - 170.0 + 8.0 + 25.0, 874.0 - 14.0 - 33.0));
    s.wait(10);
    assert!(!vn(&s).recording());
    assert!(!vn(&s).naming_open());
    assert_eq!(s.app.data.voices.len(), 3);
}

#[test]
fn a_tap_on_a_card_plays_it_and_a_second_tap_pauses() {
    let mut s = voice_notes();
    // The cards start under the header: find the first by tapping down the left edge.
    let mut y = 190.0;
    while vn(&s).playing_id().is_none() && y < 500.0 {
        s.click(vec2(60.0, y));
        y += 12.0;
    }
    let id = vn(&s).playing_id().expect("a card played");
    s.wait(60);
    s.click(vec2(60.0, y - 12.0));
    assert_ne!(vn(&s).playing_id(), Some(id));
}

#[test]
fn the_voice_comment_records_listens_and_posts() {
    let mut ctx = Context::new();
    let mut sheet = voice_sheet::VoiceSheet::default();
    let frame = |ctx: &mut Context, t: &mut f64, sheet: &mut voice_sheet::VoiceSheet| {
        *t += 1.0 / 60.0;
        ctx.begin_frame(vec2(412.0, 892.0), 2.0, *t, &[]);
        let out = voice_sheet::show(sheet, ctx);
        ctx.end_frame();
        out
    };
    let mut t = 0.0;
    frame(&mut ctx, &mut t, &mut sheet);
    assert_eq!(sheet.phase, voice_sheet::Phase::Closed);
    sheet.begin(&mut ctx);
    for _ in 0..120 {
        frame(&mut ctx, &mut t, &mut sheet);
    }
    assert_eq!(sheet.phase, voice_sheet::Phase::Recording);
    assert!(sheet.elapsed > 1500.0, "{}", sheet.elapsed);
    assert!(!sheet.levels().is_empty());
    sheet.stop(&mut ctx);
    assert_eq!(sheet.phase, voice_sheet::Phase::Recorded);
    // Listening moves the position and ends at the start.
    sheet.playing = true;
    for _ in 0..30 {
        frame(&mut ctx, &mut t, &mut sheet);
    }
    assert!(sheet.position > 200.0);
    for _ in 0..400 {
        frame(&mut ctx, &mut t, &mut sheet);
    }
    assert!(!sheet.playing && sheet.position == 0.0, "played to the end");
}

#[test]
fn a_too_short_comment_is_thrown_away() {
    let mut ctx = Context::new();
    let mut sheet = voice_sheet::VoiceSheet::default();
    sheet.begin(&mut ctx);
    ctx.begin_frame(vec2(412.0, 892.0), 2.0, 0.0, &[]);
    voice_sheet::show(&mut sheet, &mut ctx);
    ctx.end_frame();
    sheet.stop(&mut ctx);
    assert_eq!(sheet.phase, voice_sheet::Phase::Closed);
}

#[test]
fn voice_sheet_pauses_and_resumes_recording() {
    let mut ctx = Context::new();
    let mut sheet = voice_sheet::VoiceSheet::default();
    let mut t = 0.0;
    let frame = |ctx: &mut Context, t: &mut f64, sheet: &mut voice_sheet::VoiceSheet| {
        *t += 1.0 / 60.0;
        ctx.begin_frame(vec2(412.0, 892.0), 2.0, *t, &[]);
        voice_sheet::show(sheet, ctx);
        ctx.end_frame();
    };
    sheet.begin(&mut ctx);
    for _ in 0..30 {
        frame(&mut ctx, &mut t, &mut sheet);
    }
    let before = sheet.elapsed;
    let bars_before = sheet.levels().len();
    assert!(before > 300.0 && bars_before > 0);
    sheet.toggle_pause(&mut ctx);
    assert!(sheet.paused);
    for _ in 0..30 {
        frame(&mut ctx, &mut t, &mut sheet);
    }
    assert!((sheet.elapsed - before).abs() < 1e-3, "elapsed froze while paused");
    assert_eq!(sheet.levels().len(), bars_before, "bars froze while paused");
    sheet.toggle_pause(&mut ctx);
    assert!(!sheet.paused);
    for _ in 0..30 {
        frame(&mut ctx, &mut t, &mut sheet);
    }
    assert!(sheet.elapsed > before + 300.0);
    assert!(sheet.levels().len() > bars_before);
    sheet.stop(&mut ctx);
    assert_eq!(sheet.phase, voice_sheet::Phase::Recorded);
    assert!(!sheet.paused);
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures/verify"]
fn voice_sheet_captures() -> Result<(), String> {
    use rust_glass::headless::Headless;
    use crate::capture::{DT, PHONE};
    struct Harness {
        sheet: voice_sheet::VoiceSheet,
        start: bool,
        pause: bool,
        stop: bool,
    }
    impl rust_glass::prelude::App for Harness {
        fn setup(&mut self, ctx: &mut Context) {
            crate::kit::fonts::register(ctx);
        }
        fn update(&mut self, ctx: &mut Context, _info: &rust_glass::FrameInfo) {
            ctx.set_insets([0.0, 28.0, 0.0, 18.0, 0.0]);
            let screen = ctx.screen;
            region(ctx, "bg", screen, |ui| {
                ui.painter().fill(screen, 0.0, Color::rgb(0.92, 0.94, 0.97));
                let l = ui.layout_text(
                    "LogPulse review brief — Page 1 of 2",
                    &TextStyle::new(16.0).weight(Weight::Semibold),
                );
                ui.painter().text(vec2(28.0, 120.0), &l, Color::gray(0.18));
                let b = ui.layout_text(
                    "Sample document text behind the voice sheet.",
                    &TextStyle::new(14.0),
                );
                ui.painter().text(vec2(28.0, 152.0), &b, Color::gray(0.4));
            });
            if self.start {
                self.start = false;
                self.sheet.begin(ctx);
            }
            if self.pause {
                self.pause = false;
                self.sheet.toggle_pause(ctx);
            }
            if self.stop {
                self.stop = false;
                self.sheet.stop(ctx);
            }
            voice_sheet::show(&mut self.sheet, ctx);
        }
    }
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../captures/verify");
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let save = |head: &Headless, name: &str| -> Result<(), String> {
        image::save_buffer(
            format!("{dir}/{name}.png"),
            &head.pixels(),
            PHONE.0,
            PHONE.1,
            image::ColorType::Rgba8,
        )
        .map_err(|e| e.to_string())
    };
    let mut head = Headless::new(PHONE.0, PHONE.1, PHONE.2)?;
    let mut app = Harness { sheet: voice_sheet::VoiceSheet::default(), start: true, pause: false, stop: false };
    app.setup(&mut head.ctx);
    for _ in 0..150 {
        head.step(&mut app, DT, &[]);
    }
    save(&head, "voice-recording")?;
    app.pause = true;
    for _ in 0..30 {
        head.step(&mut app, DT, &[]);
    }
    save(&head, "voice-paused")?;
    app.pause = true;
    for _ in 0..30 {
        head.step(&mut app, DT, &[]);
    }
    app.stop = true;
    for _ in 0..30 {
        head.step(&mut app, DT, &[]);
    }
    save(&head, "voice-recorded")?;
    Ok(())
}
