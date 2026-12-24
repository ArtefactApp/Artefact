//! What a person does with the create dock's QR and folder items, played on
//! the bare rig (no GPU): see `captures.rs` for the pictures.

use rust_glass::input::Event;
use rust_glass::prelude::*;

use super::{Phase, request_my_qr};
use crate::mock::Contact;
use crate::shell::{Route, ToolKind};
use crate::soft::Soft;

/// A 360 by 640 point phone, the smallest the fan must fit.
const SMALL: Vec2 = Vec2 { x: 360.0, y: 640.0 };
/// Wide enough (600 pt or more) for the whole fan.
const WIDE: Vec2 = Vec2 { x: 700.0, y: 900.0 };

/// The names of the fan's items, top to bottom (the Kotlin app's order).
const FAN: [&str; 10] = [
    "New note",
    "To-do list",
    "Mind map",
    "New folder",
    "QR scanner",
    "My QR",
    "New scan",
    "Open file",
    "Photos to PDF",
    "Combine files",
];

fn home(size: Vec2) -> Soft {
    let mut s = Soft::open_sized(Route::Home, size);
    s.app.data.onboarded = true;
    s.wait(30);
    s
}

/// The + of the dock, with the insets of the rig.
fn plus(size: Vec2) -> Vec2 {
    vec2(size.x * 0.5 - 30.0, size.y - 18.0 - 18.0 - 6.0 - 26.0)
}

/// The centre of the node called `label`.
fn node(s: &Soft, label: &str) -> Option<Rect> {
    s.ctx.access_nodes().iter().find(|n| n.label == label).map(|n| n.rect)
}

fn tap(s: &mut Soft, label: &str) {
    let r = node(s, label).unwrap_or_else(|| panic!("no {label} on screen"));
    s.click(r.center());
}

/// Taps `label`, scrolling the page up first until it is on the screen.
fn tap_scrolled(s: &mut Soft, label: &str) {
    for _ in 0..30 {
        if node(s, label).is_some_and(|r| r.center().y > 60.0 && r.center().y < 560.0) {
            break;
        }
        s.step(&[Event::PointerMoved(vec2(180.0, 300.0)), Event::Scroll(vec2(0.0, -120.0))]);
        s.wait(3);
    }
    tap(s, label);
}

fn fan_rects(s: &Soft) -> Vec<(String, Rect)> {
    let mut out: Vec<_> = s
        .ctx
        .access_nodes()
        .iter()
        .filter(|n| FAN.contains(&n.label.as_str()))
        .map(|n| (n.label.clone(), n.rect))
        .collect();
    out.sort_by(|a, b| a.1.min.y.total_cmp(&b.1.min.y));
    out
}

#[test]
fn ten_items_fit_a_small_phone_in_kotlins_order() {
    for size in [SMALL, vec2(412.0, 892.0), WIDE] {
        let mut s = home(size);
        s.click(plus(size));
        s.wait(240);
        let items = fan_rects(&s);
        let names: Vec<&str> = items.iter().map(|(n, _)| n.as_str()).collect();
        // A phone shows seven; New folder, Photos to PDF and Combine need 600 pt.
        let want: Vec<&str> = if size.x >= 600.0 {
            FAN.to_vec()
        } else {
            FAN.iter().copied().filter(|n| !["New folder", "Photos to PDF", "Combine files"].contains(n)).collect()
        };
        assert_eq!(names, want, "the fan, in order, at {size:?}");
        let top = s.ctx.safe_area.min.y;
        let dock_top = size.y - 18.0 - 18.0 - 12.0 - 52.0;
        assert!(items[0].1.min.y >= top, "the first clears the status bar: {:?}", items[0].1);
        assert!(items[items.len() - 1].1.max.y <= dock_top, "the last clears the dock: {:?}", items[9].1);
        for pair in items.windows(2) {
            assert!(pair[0].1.max.y <= pair[1].1.min.y + 0.5, "no overlap: {pair:?}");
        }
        for (name, r) in &items {
            assert!(r.min.x >= 0.0 && r.max.x <= size.x, "{name} is on the screen: {r:?}");
            assert!(r.height() >= 40.0, "{name} is big enough to hit: {r:?}");
        }
    }
}

#[test]
fn my_qr_waves_once_and_settles() {
    let mut s = home(SMALL);
    s.app.data.contact =
        Contact { name: "Asha Rao".into(), phone: "+91 98450 12345".into(), ..Default::default() };
    s.click(plus(SMALL));
    s.wait(120);
    tap(&mut s, "My QR");
    s.wait(10);
    assert!(s.app.screens.qr.my_qr.is_open());
    assert!(!s.app.screens.qr.my_qr.is_editing(), "saved details show the card");
    assert_eq!(s.app.screens.qr.my_qr.phase(), Phase::Waiting, "the sheet rises first");
    let mut waved = false;
    for _ in 0..600 {
        s.wait(1);
        waved |= s.app.screens.qr.my_qr.waving();
        if s.app.screens.qr.my_qr.phase() == Phase::Settled {
            break;
        }
    }
    assert!(waved, "a wave ran");
    assert_eq!(s.app.screens.qr.my_qr.phase(), Phase::Settled);
    assert!(!s.app.screens.qr.my_qr.waving(), "and it is over");
    s.wait(60);
    assert_eq!(s.app.screens.qr.my_qr.phase(), Phase::Settled, "it does not run again");
}

#[test]
fn my_qr_asks_for_the_details_first_and_waves_when_they_are_shown() {
    let mut s = home(SMALL);
    s.click(plus(SMALL));
    s.wait(120);
    tap(&mut s, "My QR");
    s.wait(60);
    assert!(s.app.screens.qr.my_qr.is_editing(), "no details yet: the form");
    assert_eq!(s.app.screens.qr.my_qr.phase(), Phase::Idle);
    tap(&mut s, "Your name");
    s.step(&[Event::Text("Asha Rao".into())]);
    s.wait(4);
    tap(&mut s, "Show my QR code");
    assert_eq!(s.app.data.contact.name, "Asha Rao", "the details are kept");
    assert_eq!(s.app.screens.qr.my_qr.phase(), Phase::Waving);
    s.wait(600);
    assert_eq!(s.app.screens.qr.my_qr.phase(), Phase::Settled);
    // Edit goes back to the form, with what was typed.
    tap(&mut s, "Edit");
    s.wait(10);
    assert!(s.app.screens.qr.my_qr.is_editing());
    request_my_qr(&mut s.ctx);
}

#[test]
fn a_new_folder_is_named_then_made() {
    let mut s = home(WIDE);
    s.click(plus(WIDE));
    s.wait(120);
    tap(&mut s, "New folder");
    s.wait(60);
    assert!(s.app.data.folders.is_empty());
    // The + of the dock is called Create too: the dialog's button is the one
    // above the dock.
    let button = |s: &Soft| {
        s.ctx
            .access_nodes()
            .iter()
            .find(|n| n.label == "Create" && n.rect.center().y < WIDE.y - 120.0)
            .map(|n| n.rect.center())
    };
    s.step(&[Event::Text("Trips".into())]);
    s.wait(4);
    let at = button(&s).expect("the dialog's Create");
    s.click(at);
    s.wait(30);
    assert_eq!(s.app.data.folders.len(), 1);
    assert_eq!(s.app.data.folders[0].name, "Trips");
}

#[test]
fn the_scanner_reads_a_picked_image_and_offers_the_link() {
    let mut s = Soft::open(Route::QrScanner);
    s.wait(30);
    tap(&mut s, "Scan from image");
    for _ in 0..400 {
        s.wait(2);
        if s.app.screens.qr.scanner.result().is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(s.app.screens.qr.scanner.result(), Some("https://artefact.app/qr"));
    s.wait(40);
    tap(&mut s, "Open link");
    assert_eq!(s.take_host_urls(), vec!["https://artefact.app/qr".to_string()]);
}

#[test]
fn a_picture_without_a_code_says_so() {
    let mut s = Soft::open(Route::QrScanner);
    s.wait(10);
    let ctx = &mut s.ctx;
    s.app.screens.qr.scanner.feed_image(ctx, 64, 64, vec![200u8; 64 * 64 * 4]);
    for _ in 0..400 {
        s.wait(2);
        if s.app.screens.qr.scanner.status() != super::scanner::Status::Reading {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(s.app.screens.qr.scanner.status(), super::scanner::Status::NoCode);
    assert!(s.app.screens.qr.scanner.result().is_none());
}

#[test]
fn the_maker_refuses_what_is_not_a_web_address() {
    use super::codes::Step;
    let mut s = Soft::open(Route::ToolScreen(ToolKind::Qr));
    s.wait(30);
    assert_eq!(s.app.screens.qr.codes.step(), Step::Pick);
    tap(&mut s, "Link");
    s.wait(20);
    assert_eq!(s.app.screens.qr.codes.step(), Step::Details);
    // Something that is not a web address is refused, and the page stays.
    tap(&mut s, "Web address");
    s.step(&[Event::Text("artefact".into())]);
    s.wait(4);
    tap(&mut s, "Create code");
    s.wait(10);
    assert_eq!(s.app.screens.qr.codes.step(), Step::Details);
}

#[test]
fn a_made_code_is_checked_and_goes_into_the_library() {
    use super::codes::Step;
    let mut s = Soft::open(Route::ToolScreen(ToolKind::Qr));
    s.wait(30);
    tap(&mut s, "Link");
    s.wait(20);
    tap(&mut s, "Web address");
    s.step(&[Event::Text("https://artefact.app/hello".into())]);
    s.wait(4);
    tap(&mut s, "Create code");
    s.wait(10);
    assert_eq!(s.app.screens.qr.codes.step(), Step::Preview);
    assert!(s.app.screens.qr.codes.reads(), "the made code reads back as made");
    let before = s.app.data.qr_library.len();
    tap_scrolled(&mut s, "Save to library");
    s.wait(40);
    s.step(&[Event::Text("Hello".into())]);
    s.wait(4);
    tap(&mut s, "Save");
    s.wait(30);
    assert_eq!(s.app.data.qr_library.len(), before + 1);
    assert_eq!(s.app.data.qr_library.last().map(|c| c.content.as_str()), Some("https://artefact.app/hello"));
}
