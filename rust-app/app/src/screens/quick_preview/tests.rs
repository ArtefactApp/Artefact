//! Plays the quick preview card on a bare context (no GPU).

use rust_glass::prelude::*;

use super::*;
use crate::soft::Soft;

fn open(doc: u32) -> Soft {
    let mut s = Soft::open(Route::QuickPreview(DocId(doc)));
    s.wait(60);
    s
}

fn st(s: &Soft) -> &State {
    &s.app.screens.quick_preview
}

/// The card's header on a 412 by 892 phone with an 18 point gesture bar.
const HEADER_MID: Vec2 = vec2(150.0, 892.0 - 18.0 - 10.0 - 0.84 * 892.0 + 24.0);

#[test]
fn every_kind_opens_in_the_card() {
    for doc in [1, 3, 4, 5, 6] {
        let s = open(doc);
        assert_eq!(s.route(), Route::QuickPreview(DocId(doc)));
        assert!(st(&s).leaving.is_none());
    }
}

#[test]
fn the_subtitle_says_kind_pages_and_size() {
    let data = Data::new();
    assert_eq!(subtitle(data.doc(DocId(3)).unwrap()), "DOCX  \u{b7}  4 pages  \u{b7}  96 KB");
    assert_eq!(subtitle(data.doc(DocId(8)).unwrap()), "PDF  \u{b7}  1 page  \u{b7}  74 KB");
}

#[test]
fn close_and_a_tap_on_the_dim_and_escape_go_back() {
    // The close button, top right of the card.
    let mut s = open(3);
    let w = 412.0f32.min(WIDEST + 20.0) - 20.0;
    s.click(vec2(206.0 + w * 0.5 - 14.0 - 19.0, HEADER_MID.y - 24.0 + 8.0 + 5.0 + 8.0 + 19.0));
    s.wait(80);
    assert_eq!(s.route(), Route::Home);
    // The dim above the card.
    let mut s = open(3);
    s.click(vec2(206.0, 60.0));
    s.wait(80);
    assert_eq!(s.route(), Route::Home);
    // Escape.
    let mut s = open(3);
    s.key(rust_glass::input::Key::Escape);
    s.wait(80);
    assert_eq!(s.route(), Route::Home);
}

#[test]
fn a_drag_down_past_the_threshold_closes_and_a_short_one_springs_back() {
    let mut s = open(3);
    s.press(HEADER_MID);
    s.drag(HEADER_MID, HEADER_MID + vec2(0.0, 50.0), 6);
    assert!(st(&s).drag > 30.0);
    s.release();
    s.wait(60);
    assert_eq!(st(&s).drag, 0.0, "back in place");
    assert_eq!(s.route(), Route::QuickPreview(DocId(3)));
    s.press(HEADER_MID);
    s.drag(HEADER_MID, HEADER_MID + vec2(0.0, 160.0), 10);
    s.release();
    s.wait(80);
    assert_eq!(s.route(), Route::Home);
}

#[test]
fn a_drag_up_or_the_open_button_hands_the_file_to_the_full_screen() {
    let mut s = open(3);
    s.press(HEADER_MID);
    s.drag(HEADER_MID, HEADER_MID - vec2(0.0, 120.0), 10);
    s.release();
    s.wait(80);
    assert_eq!(s.route(), Route::Office(DocId(3)));

    for (doc, expect) in
        [(1, Route::Viewer(DocId(1))), (4, Route::Sheet(DocId(4))), (5, Route::Office(DocId(5)))]
    {
        let mut s = open(doc);
        // The Open pill at the foot of the card.
        s.click(vec2(206.0, 892.0 - 18.0 - 10.0 - 18.0 - 25.0));
        s.wait(80);
        assert_eq!(s.route(), expect, "doc {doc}");
    }
}

#[test]
fn the_card_takes_the_glass_settings_and_sits_in_a_column_on_a_wide_window() {
    // Every glass preset, and Legacy, draw it without trouble.
    let mut s = open(3);
    for style in GlassStyle::PRESETS.iter().map(|p| p.1).chain([crate::screens::glass_motion::legacy_style()])
    {
        s.ctx.theme.glass_style = style;
        s.wait(5);
    }
    let mut s = Soft::open_sized(Route::QuickPreview(DocId(5)), vec2(1600.0, 900.0));
    s.wait(60);
    use rust_glass::accessibility::Role;
    let buttons: Vec<_> =
        s.ctx.access_nodes().iter().filter(|n| n.role == Role::Button).map(|n| n.rect).collect();
    assert!(buttons.len() >= 3);
    assert!(
        buttons
            .iter()
            .all(|r| r.min.x >= 800.0 - WIDEST * 0.5 - 1.0 && r.max.x <= 800.0 + WIDEST * 0.5 + 1.0),
        "{buttons:?}"
    );
}

#[test]
fn a_protected_file_asks_for_its_password_in_the_card() {
    // The protected file of the mock backend, which the desk does not list.
    let mut s = Soft::open(Route::Home);
    let mut locked = s.app.data.documents[0].clone();
    locked.id = DocId(99);
    s.app.data.documents.push(locked);
    s.app.nav.push(Route::QuickPreview(DocId(99)));
    s.wait(60);
    assert!(matches!(st(&s).body, Body::Locked { wrong: false }));
    let doc = crate::mock::DocId(99);
    s.app.data.backend.unlock(doc, "nope");
    s.wait(20);
    assert!(matches!(st(&s).body, Body::Locked { wrong: true }));
    s.app.data.backend.unlock(doc, "artefact");
    s.wait(20);
    assert!(matches!(st(&s).body, Body::Pages(_)));
}

/// Opens the card on a handed file written to a temporary folder.
fn handed(name: &str, bytes: &[u8]) -> Soft {
    let dir = std::env::temp_dir().join(format!("artefact-qp-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    let mut s = Soft::open(Route::Home);
    let id = s.app.data.add_external(name, 1);
    hand(id, path);
    s.app.nav.push(Route::QuickPreview(id));
    s.wait(40);
    s
}

#[test]
fn a_mind_map_and_a_broken_one() {
    let s = handed("plan.opml", br#"<opml><body><outline text="Plan"><outline text="a"/><outline text="b"/></outline></body></opml>"#);
    assert!(matches!(&st(&s).body, Body::Map(m) if m.ideas == 3));
    let s = handed("broken.opml", b"not a map");
    assert!(matches!(st(&s).body, Body::Failed(_)));
}

#[test]
fn a_picture_is_read_and_its_size_said() {
    let img = image::RgbaImage::from_pixel(40, 20, image::Rgba([200, 30, 30, 255]));
    let mut png = std::io::Cursor::new(Vec::new());
    img.write_to(&mut png, image::ImageFormat::Png).unwrap();
    let mut s = handed("shot.png", png.get_ref());
    for _ in 0..200 {
        if matches!(&st(&s).body, Body::Picture(p) if p.size.0 > 0) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
        s.wait(1);
    }
    assert!(matches!(&st(&s).body, Body::Picture(p) if p.size == (40, 20)));
}
