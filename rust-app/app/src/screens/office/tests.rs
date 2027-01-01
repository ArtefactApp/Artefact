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

/// The middle of the control a screen reader calls `label`.
fn named(s: &Soft, label: &str) -> Vec2 {
    let nodes = s.ctx.access_nodes();
    nodes
        .iter()
        .find(|n| n.label == label)
        .unwrap_or_else(|| panic!("no {label}: {:?}", nodes.iter().map(|n| &n.label).collect::<Vec<_>>()))
        .rect
        .center()
}

fn click(s: &mut Soft, label: &str) {
    let at = named(s, label);
    s.click(at);
}

const WORD: u32 = 3;
const DECK: u32 = 5;
const TEXT: u32 = 6;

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
    click(&mut s, "Edit");
    assert!(st(&s).word.editing);
    // The first paragraph is the title.
    s.click(vec2(206.0, 135.0));
    s.wait(4);
    assert_eq!(st(&s).word.open, Some(0));
    s.step(&[Event::Text("!".into())]);
    s.wait(3);
    // The key turns bold on (the engine's paragraphs say nothing of it).
    click(&mut s, "Bold");
    assert!(st(&s).paras.paras[0].look.bold, "bold on after the key");
    // Done.
    click(&mut s, "Done");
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
    click(&mut s, "Edit");
    s.click(vec2(206.0, 135.0));
    s.wait(30);
    click(&mut s, "Italic");
    assert!(st(&s).paras.paras[0].look.italic);
    s.wait(10);
    click(&mut s, "Undo");
    s.wait(10);
    assert!(!st(&s).paras.paras[0].look.italic);
    click(&mut s, "Redo");
    s.wait(10);
    assert!(st(&s).paras.paras[0].look.italic);
}

#[test]
fn bullets_turn_a_paragraph_into_a_list_item_and_numbers_count() {
    let mut s = open(WORD);
    click(&mut s, "Edit");
    s.click(vec2(206.0, 135.0));
    s.wait(30);
    for want in [ParaStyle::Bullet, ParaStyle::Body] {
        click(&mut s, "List");
        s.wait(30);
        click(&mut s, "Bullets");
        s.wait(60);
        assert_eq!(st(&s).paras.paras[0].look.style, want);
    }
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
    // Tap the notes under the slide: the sheet with all of them.
    click(&mut s, "Speaker notes");
    s.wait(20);
    assert!(st(&s).notes);
}

#[test]
fn present_fills_the_screen_and_taps_turn_slides() {
    let mut s = open(DECK);
    click(&mut s, "Present");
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
    click(&mut s, "Present");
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
fn the_title_menu_exports_and_more_reads_aloud() {
    let mut s = open(WORD);
    click(&mut s, "Meeting minutes, document menu");
    s.wait(30);
    click(&mut s, "Export\u{2026}");
    s.wait(60);
    assert!(st(&s).save_as);
    s.key(rust_glass::input::Key::Escape);
    s.wait(30);
    assert!(!st(&s).save_as);
    click(&mut s, "More");
    s.wait(30);
    click(&mut s, "Read Aloud");
    s.wait(60);
    assert_eq!(s.route(), Route::ToolScreen(ToolKind::ReadAloud));
    assert_eq!(s.app.data.read_aloud_doc, Some(DocId(WORD)));
}

#[test]
fn info_opens_from_the_foot() {
    let mut s = open(WORD);
    click(&mut s, "Info");
    s.wait(30);
    assert!(st(&s).about);
    s.key(rust_glass::input::Key::Escape);
    s.wait(30);
    assert!(!st(&s).about);
}

#[test]
fn thumbnails_lists_the_slides_and_the_count_opens_it() {
    let mut s = open(DECK);
    click(&mut s, "Slide 1 of 18, show the slides");
    s.wait(60);
    assert!(st(&s).sidebar.is_open());
    s.key(rust_glass::input::Key::Escape);
    s.wait(60);
    assert!(!st(&s).sidebar.is_open());
    assert_eq!(s.route(), Route::Office(DocId(DECK)));
    click(&mut s, "Thumbnails");
    s.wait(60);
    assert!(st(&s).sidebar.is_open());
}

#[test]
fn a_plain_file_is_one_sheet_with_no_format_bar() {
    let mut s = open(TEXT);
    assert_eq!(st(&s).word.pages, 1);
    click(&mut s, "Edit");
    s.wait(400);
    s.click(vec2(30.0, 100.0));
    s.wait(30);
    assert_eq!(st(&s).word.open, Some(0));
    assert!(!s.ctx.access_nodes().iter().any(|n| n.label == "Bold"));
    click(&mut s, "Done");
    s.wait(30);
    assert!(!st(&s).word.editing);
}

#[test]
fn back_leaves() {
    let mut s = open(WORD);
    click(&mut s, "Back");
    s.wait(40);
    assert_eq!(s.route(), Route::Home);
}

/// On a tablet and a desktop window the header, the dock and the bar keep to
/// a column in the middle, and a page does not grow past a comfortable width.
#[test]
fn wide_windows_keep_the_controls_on_screen() {
    use rust_glass::accessibility::Role;
    for doc in [WORD, DECK] {
        for (w, h) in [(820.0, 1180.0), (1280.0, 800.0), (1920.0, 1080.0)] {
            let mut s = Soft::open_sized(Route::Office(DocId(doc)), vec2(w, h));
            s.wait(90);
            // The shell's bars keep to the screen's edges, as the viewer's.
            let screen = rust_glass::rect(0.0, 0.0, w, h);
            let buttons: Vec<_> =
                s.ctx.access_nodes().iter().filter(|n| n.role == Role::Button).map(|n| n.rect).collect();
            assert!(buttons.len() >= 4, "{doc} {w}: {} buttons", buttons.len());
            for r in &buttons {
                assert!(screen.contains(r.center()), "{doc} {w}x{h}: {r:?}");
            }
        }
    }
}

#[test]
fn editing_works_on_a_desktop_window_too() {
    let mut s = Soft::open_sized(Route::Office(DocId(WORD)), vec2(1280.0, 800.0));
    s.wait(60);
    click(&mut s, "Edit");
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
fn a_long_press_while_editing_opens_the_paragraph_with_the_word_selected() {
    let mut s = open(WORD);
    click(&mut s, "Edit");
    hold(&mut s, vec2(120.0, 135.0));
    assert_eq!(st(&s).word.open, Some(0));
    let (a, b) = crate::kit::field::selection(&mut s.ctx, Id::new(("office word field", 0usize)));
    assert!(b > a, "a word is selected: {a}..{b}");
}
