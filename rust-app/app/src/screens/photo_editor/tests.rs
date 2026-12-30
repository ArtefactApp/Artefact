//! Plays the photo editor on a bare context (no GPU) and checks what the
//! state came to. The positions are those of a 412 by 892 point phone with a
//! 28 point status bar and an 18 point gesture bar.

use rust_glass::input::Event;
use rust_glass::prelude::*;

use super::*;
use crate::mock::PhotoId;
use crate::shell::Route;
use crate::soft::Soft;

fn open() -> Soft {
    Soft::open(Route::PhotoEditor(PhotoId(1)))
}

fn st(s: &Soft) -> &State {
    &s.app.screens.photo_editor
}

/// The middle of mode `i` on the mode bar.
fn mode_cell(i: usize) -> Vec2 {
    vec2(32.0 + 348.0 / 5.0 * (i as f32 + 0.5), 834.5)
}

const PICTURE: Vec2 = vec2(206.0, 414.0);
/// The middle of the ruler's row.
const RULER: f32 = 775.5;

/// The middle of the control named `label`.
fn named(s: &Soft, label: &str) -> Vec2 {
    s.ctx
        .access_nodes()
        .iter()
        .find(|n| n.label == label)
        .map(|n| n.rect.center())
        .unwrap_or_else(|| panic!("no control named {label}"))
}

fn click(s: &mut Soft, label: &str) {
    let at = named(s, label);
    s.click(at);
}

/// Drags the ruler `dx` points and lets it settle.
fn slide(s: &mut Soft, dx: f32) {
    let from = vec2(250.0, RULER);
    s.press(from);
    s.drag(from, from + vec2(dx, 0.0), 10);
    s.release();
    s.wait(10);
}

#[test]
fn opens_in_adjust_with_nothing_changed() {
    let s = open();
    assert_eq!(s.route(), Route::PhotoEditor(PhotoId(1)));
    assert_eq!(st(&s).mode, ADJUST);
    assert!(!st(&s).changed());
    assert!(st(&s).normal.is_some());
}

#[test]
fn the_switch_picks_every_mode() {
    let mut s = open();
    for i in [CROP, BLUR, DRAW, TEXT, ADJUST] {
        s.click(mode_cell(i));
        s.wait(30);
        assert_eq!(st(&s).mode, i);
        assert!((st(&s).thumb.value - i as f32).abs() < 0.05, "the thumb settles on {i}");
    }
}

#[test]
fn a_ruler_drag_adjusts_the_chosen_value() {
    let mut s = open();
    slide(&mut s, -90.0);
    assert!(st(&s).adj[0] > 0.3, "exposure {}", st(&s).adj[0]);
    assert!(st(&s).changed());
}

#[test]
fn undo_and_redo_step_through_the_edits() {
    let mut s = open();
    slide(&mut s, -60.0);
    let first = st(&s).adj[0];
    slide(&mut s, -60.0);
    let second = st(&s).adj[0];
    assert!(second > first);
    click(&mut s, "Undo");
    s.wait(5);
    assert_eq!(st(&s).adj[0], first);
    click(&mut s, "Undo");
    s.wait(5);
    assert!(!st(&s).changed());
    click(&mut s, "Redo");
    s.wait(5);
    assert_eq!(st(&s).adj[0], first);
}

#[test]
fn revert_in_more_goes_back_to_the_original() {
    let mut s = open();
    slide(&mut s, -90.0);
    click(&mut s, "More");
    s.wait(60);
    click(&mut s, "Revert to Original");
    s.wait(60);
    assert!(!st(&s).changed());
}

#[test]
fn holding_the_picture_compares_with_the_original() {
    let mut s = open();
    s.press(PICTURE);
    s.wait(30);
    assert!(st(&s).compare > 0.5);
    s.release();
    s.wait(3);
    assert!(st(&s).compare < 0.5);
}

#[test]
fn rotate_and_mirror_turn_the_frame() {
    let mut s = open();
    s.click(mode_cell(CROP));
    s.wait(30);
    click(&mut s, "Rotate");
    assert_eq!(st(&s).turns, 1);
    click(&mut s, "Mirror");
    assert!(st(&s).mirror);
    assert!(st(&s).changed());
}

#[test]
fn a_shape_crops_to_its_ratio() {
    let mut s = open();
    s.click(mode_cell(CROP));
    s.wait(30);
    click(&mut s, "1:1");
    s.wait(5);
    assert_eq!(st(&s).shape, 2);
    let c = st(&s).crop;
    let ratio = (c.width() * 1.0) / (c.height() * 0.75);
    assert!((ratio - 1.0).abs() < 0.03, "{c:?} {ratio}");
}

#[test]
fn the_ruler_straightens_and_the_crop_stays_on_the_picture() {
    let mut s = open();
    s.click(mode_cell(CROP));
    s.wait(30);
    slide(&mut s, -100.0);
    let a = st(&s).angle;
    assert!(a > 5.0, "angle {a}");
    let c = st(&s).crop;
    assert!(geometry::fits(c, Dim::of_ratio(4.0 / 3.0), a.to_radians()), "{c:?}");
    assert!(c.width() < 1.0);
}

#[test]
fn dragging_a_crop_corner_resizes_the_frame() {
    let mut s = open();
    s.click(mode_cell(CROP));
    s.wait(60);
    let frame = fit(Rect { min: vec2(12.0, 138.0), max: vec2(400.0, 689.5) }.shrink(22.0), 4.0 / 3.0);
    let corner = frame.max - vec2(2.0, 2.0);
    s.press(corner);
    s.drag(corner, corner - vec2(80.0, 60.0), 8);
    s.release();
    s.wait(5);
    let c = st(&s).crop;
    assert!(c.x1 < 0.9 && c.y1 < 0.9, "{c:?}");
    assert!(!c.is_whole());
}

#[test]
fn drawing_adds_a_stroke_and_undo_takes_it_back() {
    let mut s = open();
    s.click(mode_cell(DRAW));
    s.wait(30);
    s.press(vec2(100.0, 350.0));
    s.drag(vec2(100.0, 350.0), vec2(300.0, 450.0), 12);
    s.release();
    s.wait(3);
    assert_eq!(st(&s).marks.pens.len(), 1);
    assert!(st(&s).marks.pens[0].pts.len() > 4);
    click(&mut s, "Undo");
    s.wait(3);
    assert!(st(&s).marks.pens.is_empty());
}

#[test]
fn blurring_paints_a_mask_and_the_picture_is_developed_again() {
    let mut s = open();
    s.click(mode_cell(BLUR));
    s.wait(30);
    let before = st(&s).normal.map(|i| i.key);
    s.press(vec2(150.0, 380.0));
    s.drag(vec2(150.0, 380.0), vec2(260.0, 420.0), 8);
    s.release();
    s.wait(3);
    assert_eq!(st(&s).marks.smudges.len(), 1);
    assert!(st(&s).fx.is_some());
    assert_ne!(st(&s).normal.map(|i| i.key), before);
}

#[test]
fn a_tap_in_text_mode_writes_a_word() {
    let mut s = open();
    s.click(mode_cell(TEXT));
    s.wait(30);
    s.click(PICTURE);
    s.wait(4);
    assert!(st(&s).typing.is_some(), "typing started");
    s.step(&[Event::Text("Hi".into())]);
    s.wait(3);
    assert_eq!(st(&s).marks.labels.last().map(|l| l.text.as_str()), Some("Hi"));
    // Escape finishes; the word stays and is chosen.
    s.key(rust_glass::input::Key::Escape);
    s.wait(3);
    assert!(st(&s).typing.is_none());
    assert_eq!(st(&s).marks.labels.len(), 1);
    assert_eq!(st(&s).chosen, Some(0));
}

#[test]
fn a_blank_word_is_dropped() {
    let mut s = open();
    s.click(mode_cell(TEXT));
    s.wait(30);
    s.click(PICTURE);
    s.wait(4);
    s.key(rust_glass::input::Key::Escape);
    s.wait(3);
    assert!(st(&s).marks.labels.is_empty());
}

#[test]
fn done_saves_to_the_mock_and_goes_back() {
    let mut s = open();
    slide(&mut s, -80.0);
    click(&mut s, "Done");
    s.wait(60);
    assert_eq!(s.route(), Route::Home);
    let edit = s.app.data.photo_edits.get(&PhotoId(1)).copied().expect("saved");
    assert!(edit.adj[0] > 0.0);
    assert_eq!(edit.saved, 1);
}

/// Cancel, asked about, then thrown away.
fn discard(s: &mut Soft) {
    click(s, "Cancel");
    s.wait(60);
    assert!(st(s).discard_open, "the question opens when edited");
    click(s, "Discard Changes");
    s.wait(90);
}

#[test]
fn cancel_throws_the_edit_away() {
    let mut s = open();
    slide(&mut s, -80.0);
    discard(&mut s);
    assert_eq!(s.route(), Route::Home);
    assert!(s.app.data.photo_edits.is_empty());
}

#[test]
fn pinch_zoom_is_clamped_and_comes_back() {
    let mut s = open();
    s.app.screens.photo_editor.canvas.zoom_about(2.0, PICTURE);
    s.wait(5);
    assert!(st(&s).canvas.scale > 1.5);
    s.app.screens.photo_editor.canvas.zoom_about(0.2, PICTURE);
    s.wait(120);
    assert!((st(&s).canvas.scale - 1.0).abs() < 0.02, "{}", st(&s).canvas.scale);
}

#[test]
fn opening_it_again_starts_afresh() {
    let mut s = open();
    slide(&mut s, -80.0);
    discard(&mut s);
    assert_eq!(s.route(), Route::Home);
    s.app.nav.push(Route::PhotoEditor(PhotoId(1)));
    s.wait(60);
    assert!(!st(&s).changed(), "the cancelled edit is gone");
    assert_eq!(st(&s).mode, ADJUST);
}
