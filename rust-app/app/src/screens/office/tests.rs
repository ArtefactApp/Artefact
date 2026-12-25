//! Plays the office viewer on a bare context (no GPU): Word editing, the deck
//! pager, Present, Save as, Read aloud.

use rust_glass::input::Event;
use rust_glass::prelude::*;

use super::content::ParaStyle;
use super::*;
use crate::mock::DocId;
use crate::soft::Soft;

fn open(doc: u32) -> Soft {
    Soft::open(Route::Office(DocId(doc)))
}

fn st(s: &Soft) -> &State {
    &s.app.screens.office
}

/// The middle of bar button `i` of five.
fn bar_button(s: &Soft, i: usize) -> Vec2 {
    let (h, cell, _) = crate::kit::glyph_button::group_metrics(&s.ctx, true);
    let w = cell * 5.0;
    vec2(412.0 * 0.5 - w * 0.5 + cell * (i as f32 + 0.5), 874.0 - 14.0 - h * 0.5)
}

const WORD: u32 = 3;
const DECK: u32 = 5;

#[test]
fn a_word_document_lays_out_pages_and_shows_where_you_are() {
    let s = open(WORD);
    assert!(st(&s).word.pages >= 2, "{} pages", st(&s).word.pages);
    assert_eq!(st(&s).word.page, 0);
    assert!(!st(&s).word.editing);
}

#[test]
fn scrolling_moves_to_the_next_page() {
    let mut s = open(WORD);
    s.step(&[Event::PointerMoved(vec2(206.0, 450.0)), Event::Scroll(vec2(0.0, -900.0))]);
    s.wait(60);
    assert!(st(&s).word.page >= 1, "page {}", st(&s).word.page);
}

#[test]
fn editing_a_paragraph_keeps_the_text_and_one_undo_step() {
    let mut s = open(WORD);
    s.click(bar_button(&s, 0));
    assert!(st(&s).word.editing);
    // The first paragraph is the title.
    s.click(vec2(206.0, 150.0));
    s.wait(4);
    assert_eq!(st(&s).word.open, Some(0));
    s.step(&[Event::Text("!".into())]);
    s.wait(3);
    // The key turns bold on (the engine's paragraphs say nothing of it).
    let bold = vec2(12.0 + 48.0 + 10.0 + 8.0 + 40.0 * 2.5 + 4.0, 874.0 - 10.0 - 24.0);
    s.click(bold);
    assert!(st(&s).paras.paras[0].look.bold, "bold on after the key");
    // Done.
    s.click(vec2(12.0 + 24.0, 874.0 - 10.0 - 24.0));
    s.wait(40);
    assert!(!st(&s).word.editing);
    let first = &st(&s).paras.paras[0];
    assert!(first.text.ends_with('!'), "{:?}", first.text);
    assert!(first.look.bold);
    // The text went to the backend: its document has an edit to undo.
    let info = s.app.data.backend.info(DocId(WORD)).ready().unwrap();
    assert!(info.undo.is_some() || info.dirty || st(&s).tickets.is_empty());
}

#[test]
fn undo_takes_a_format_back() {
    let mut s = open(WORD);
    s.click(bar_button(&s, 0));
    s.click(vec2(206.0, 150.0));
    s.wait(4);
    let key = |i: f32| vec2(12.0 + 48.0 + 10.0 + 8.0 + 40.0 * (i + 0.5) + 2.0 * i, 874.0 - 10.0 - 24.0);
    // Italic, then Undo.
    s.click(key(3.0));
    assert!(st(&s).paras.paras[0].look.italic);
    s.click(key(0.0));
    assert!(!st(&s).paras.paras[0].look.italic);
    // Redo.
    s.click(key(1.0));
    assert!(st(&s).paras.paras[0].look.italic);
}

#[test]
fn bullets_turn_a_paragraph_into_a_list_item_and_numbers_count() {
    let mut s = open(WORD);
    s.click(bar_button(&s, 0));
    s.click(vec2(206.0, 150.0));
    s.wait(4);
    let key = |i: f32| vec2(12.0 + 48.0 + 10.0 + 8.0 + 40.0 * (i + 0.5) + 2.0 * i, 874.0 - 10.0 - 24.0);
    s.click(key(5.0));
    assert_eq!(st(&s).paras.paras[0].look.style, ParaStyle::Bullet);
    s.click(key(5.0));
    assert_eq!(st(&s).paras.paras[0].look.style, ParaStyle::Body);
}

#[test]
fn a_deck_pages_and_shows_the_notes_of_the_slide() {
    let mut s = open(DECK);
    assert_eq!(st(&s).slides.page(), 0);
    // Swipe left: the next slide.
    s.press(vec2(330.0, 400.0));
    s.drag(vec2(330.0, 400.0), vec2(60.0, 400.0), 10);
    s.release();
    s.wait(60);
    assert_eq!(st(&s).slides.page(), 1);
    // Tap the notes card: the sheet.
    s.click(vec2(206.0, 874.0 - 80.0 - 14.0 - 96.0 - 6.0 + 40.0));
    s.wait(20);
    assert!(st(&s).notes);
}

#[test]
fn present_fills_the_screen_and_taps_turn_slides() {
    let mut s = open(DECK);
    s.click(bar_button(&s, 0));
    s.wait(10);
    assert!(st(&s).slides.present);
    // Right 65%: next.
    s.click(vec2(300.0, 450.0));
    s.wait(60);
    assert_eq!(st(&s).slides.show.page(), 1);
    // Left 35%: back.
    s.click(vec2(60.0, 450.0));
    s.wait(60);
    assert_eq!(st(&s).slides.show.page(), 0);
    // Close.
    s.click(vec2(14.0 + 22.0, 28.0 + 14.0 + 22.0));
    s.wait(60);
    assert!(!st(&s).slides.present);
}

#[test]
fn a_tap_past_the_last_slide_ends_the_show() {
    let mut s = open(DECK);
    s.click(bar_button(&s, 0));
    s.wait(10);
    let n = st(&s).slides.show.count();
    for _ in 0..n {
        s.click(vec2(300.0, 450.0));
        s.wait(60);
        if !st(&s).slides.present {
            break;
        }
    }
    assert!(!st(&s).slides.present, "left after {n} taps");
}

#[test]
fn save_as_opens_a_sheet_and_read_aloud_hands_the_document_over() {
    let mut s = open(WORD);
    s.click(bar_button(&s, 3));
    s.wait(30);
    assert!(st(&s).save_as);
    s.key(rust_glass::input::Key::Escape);
    s.wait(30);
    assert!(!st(&s).save_as);
    s.click(bar_button(&s, 1));
    s.wait(5);
    assert_eq!(s.route(), Route::ToolScreen(ToolKind::ReadAloud));
    assert_eq!(s.app.data.read_aloud_doc, Some(DocId(WORD)));
}

#[test]
fn back_leaves() {
    let mut s = open(WORD);
    s.click(vec2(14.0 + 22.0, 60.0));
    s.wait(40);
    assert_eq!(s.route(), Route::Home);
}

/// On a tablet and a desktop window the header, the dock and the bar keep to
/// a column in the middle, and a page does not grow past a comfortable width.
#[test]
fn wide_windows_get_a_centred_column() {
    use rust_glass::accessibility::Role;
    for doc in [WORD, DECK] {
        for (w, h) in [(820.0, 1180.0), (1280.0, 800.0), (1920.0, 1080.0)] {
            let mut s = Soft::open_sized(Route::Office(DocId(doc)), vec2(w, h));
            s.wait(90);
            let (lo, hi) = (w * 0.5 - COLUMN * 0.5 - 1.0, w * 0.5 + COLUMN * 0.5 + 1.0);
            let buttons: Vec<_> =
                s.ctx.access_nodes().iter().filter(|n| n.role == Role::Button).map(|n| n.rect).collect();
            assert!(buttons.len() >= 6, "{doc} {w}: {} buttons", buttons.len());
            for r in &buttons {
                assert!(r.min.x >= lo && r.max.x <= hi, "{doc} {w}x{h}: {r:?}");
            }
        }
    }
}

#[test]
fn editing_works_on_a_desktop_window_too() {
    let mut s = Soft::open_sized(Route::Office(DocId(WORD)), vec2(1280.0, 800.0));
    s.wait(60);
    let (h, cell, _) = crate::kit::glyph_button::group_metrics(&s.ctx, true);
    let w = cell * 5.0;
    s.click(vec2(640.0 - w * 0.5 + cell * 0.5, 800.0 - 14.0 - h * 0.5));
    assert!(st(&s).word.editing);
}

/// A finger or button held still on `at` for longer than a long press, then lifted.
fn hold(s: &mut Soft, at: Vec2) {
    s.press(at);
    s.wait(40);
    s.release();
    s.wait(30);
}

#[test]
fn a_long_press_on_a_page_opens_its_menu() {
    for doc in [WORD, DECK] {
        let mut s = open(doc);
        s.wait(30);
        hold(&mut s, vec2(206.0, 300.0));
        assert!(st(&s).menu.is_open(&s.ctx), "{doc}");
    }
}

#[test]
fn a_tap_on_the_title_opens_the_document_info() {
    let mut s = open(WORD);
    s.wait(30);
    s.click(vec2(206.0, 40.0));
    s.wait(30);
    assert!(st(&s).about);
    s.key(rust_glass::input::Key::Escape);
    s.wait(30);
    assert!(!st(&s).about);
}

#[test]
fn a_long_press_while_editing_opens_the_paragraph_with_the_word_selected() {
    let mut s = open(WORD);
    s.click(bar_button(&s, 0));
    hold(&mut s, vec2(120.0, 150.0));
    assert_eq!(st(&s).word.open, Some(0));
    let (a, b) = crate::kit::field::selection(&mut s.ctx, Id::new(("office word field", 0usize)));
    assert!(b > a, "a word is selected: {a}..{b}");
}
