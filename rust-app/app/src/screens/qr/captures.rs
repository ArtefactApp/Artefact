//! Renders the QR screens and the ten item fan to `rust-app/captures` without
//! a window: `cargo test -p artefact-app qr_captures -- --ignored --nocapture`.
//! The folder can be set with the ARTEFACT_CAPTURES variable.

use rust_glass::input::Event;
use rust_glass::prelude::*;

use super::Phase;
use crate::capture::{PHONE, Rig, rig_at};
use crate::mock::Contact;
use crate::shell::{Route, ToolKind};

/// 360 by 640 points at 2 pixels a point.
const SMALL: (u32, u32, f32) = (720, 1280, 2.0);
/// A desktop window, 1280 by 800 points.
const WIDE: (u32, u32, f32) = (1280, 800, 1.0);
/// The phone of the owner's screenshots, 360 by 800 points.
const NARROW: (u32, u32, f32) = (720, 1600, 2.0);

fn dir() -> String {
    std::env::var("ARTEFACT_CAPTURES")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/../captures").into())
}

fn shoot(rig: &Rig, name: &str) -> Result<(), String> {
    let path = format!("{}/{name}.png", dir());
    rig.save(&path)?;
    println!("{path}");
    Ok(())
}

fn rig(route: Route, dark: bool, size: (u32, u32, f32)) -> Result<Rig, String> {
    let mut r = rig_at(route, dark, size)?;
    r.host.ctx.set_insets([0.0, 28.0, 0.0, 18.0, 0.0]);
    // The taps find their buttons by name.
    r.host.ctx.set_accessibility(true);
    r.app.data.onboarded = true;
    r.settle(1.0);
    Ok(r)
}

/// The + of the dock, in points.
fn plus(size: (u32, u32, f32)) -> Vec2 {
    let (w, h) = (size.0 as f32 / size.2, size.1 as f32 / size.2);
    vec2(w * 0.5 - 30.0, h - 68.0)
}

fn node(r: &Rig, label: &str) -> Option<Vec2> {
    r.host.ctx.access_nodes().iter().find(|n| n.label == label).map(|n| n.rect.center())
}

fn tap(r: &mut Rig, label: &str) {
    let at = node(r, label).unwrap_or_else(|| panic!("no {label} on screen"));
    r.click(at);
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn qr_captures() -> Result<(), String> {
    std::fs::create_dir_all(dir()).map_err(|e| e.to_string())?;
    for dark in [false, true] {
        let tag = if dark { "-dark" } else { "" };

        // The fan with its ten items, on the smallest phone and on a big one.
        for (name, size) in [("small", SMALL), ("phone", PHONE), ("narrow", NARROW), ("wide", WIDE)] {
            let mut r = rig(Route::Home, dark, size)?;
            r.click(plus(size));
            r.settle(3.0);
            shoot(&r, &format!("qr-fan-{name}{tag}"))?;
        }

        // My QR: the wave halfway, then settled.
        let mut r = rig(Route::Home, dark, PHONE)?;
        r.app.data.contact = Contact {
            name: "Asha Rao".into(),
            phone: "+91 98450 12345".into(),
            email: "asha@artefact.app".into(),
            link: "https://artefact.app/asha".into(),
        };
        r.click(plus(PHONE));
        r.settle(2.0);
        tap(&mut r, "My QR");
        // The sheet rises, then the wave leaves the buttons.
        let mut frames = 0;
        while r.app.screens.qr.my_qr.phase() != Phase::Waving && frames < 300 {
            r.wait(1);
            frames += 1;
        }
        // The wave gathers for 0.3 s, then its front crosses the sheet in a
        // fraction of a second while the lines come in behind it.
        r.wait(15);
        shoot(&r, &format!("qr-myqr-wave-1-gather{tag}"))?;
        r.wait(8);
        shoot(&r, &format!("qr-myqr-wave-2-front{tag}"))?;
        r.wait(6);
        shoot(&r, &format!("qr-myqr-wave-3-mid{tag}"))?;
        r.wait(10);
        shoot(&r, &format!("qr-myqr-wave-4-after{tag}"))?;
        r.wait(40);
        shoot(&r, &format!("qr-myqr-wave-5-linger{tag}"))?;
        r.settle(6.0);
        assert_eq!(r.app.screens.qr.my_qr.phase(), Phase::Settled);
        shoot(&r, &format!("qr-myqr-settled{tag}"))?;
        if !dark {
            // The form it opens on the first time.
            let mut f = rig(Route::Home, dark, PHONE)?;
            f.click(plus(PHONE));
            f.settle(2.0);
            tap(&mut f, "My QR");
            f.settle(2.0);
            shoot(&f, "qr-myqr-form")?;
        }

        // My QR on the 360 point phone and on a desktop window.
        for (name, size) in [("narrow", NARROW), ("wide", WIDE)] {
            let mut r = rig(Route::Home, dark, size)?;
            r.app.data.contact = Contact {
                name: "Asha Rao".into(),
                phone: "+91 98450 12345".into(),
                email: "asha@artefact.app".into(),
                link: "https://artefact.app/asha".into(),
            };
            r.click(plus(size));
            r.settle(2.0);
            tap(&mut r, "My QR");
            r.settle(6.0);
            shoot(&r, &format!("qr-myqr-{name}{tag}"))?;
        }

        // The scanner: without a camera, with one, and a result.
        let r = rig(Route::QrScanner, dark, NARROW)?;
        shoot(&r, &format!("qr-scanner-narrow{tag}"))?;
        let r = rig(Route::QrScanner, dark, WIDE)?;
        shoot(&r, &format!("qr-scanner-wide{tag}"))?;
        let mut r = rig(Route::QrScanner, dark, PHONE)?;
        shoot(&r, &format!("qr-scanner{tag}"))?;
        r.app.screens.qr.scanner.set_camera(true);
        r.wait(100);
        shoot(&r, &format!("qr-scanner-camera{tag}"))?;
        r.app.screens.qr.scanner.set_camera(false);
        tap(&mut r, "Scan from image");
        r.wait(20);
        shoot(&r, &format!("qr-scanner-reading{tag}"))?;
        for _ in 0..400 {
            r.wait(2);
            if r.app.screens.qr.scanner.result().is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        r.settle(2.0);
        shoot(&r, &format!("qr-scanner-result{tag}"))?;

        // The maker: the kinds, its fields, the code, the library.
        let mut r = rig(Route::ToolScreen(ToolKind::Qr), dark, PHONE)?;
        shoot(&r, &format!("qr-codes-pick{tag}"))?;
        tap(&mut r, "Wi-Fi");
        r.settle(1.5);
        shoot(&r, &format!("qr-codes-details{tag}"))?;
        tap(&mut r, "Network name");
        r.step(&[Event::Text("Studio guest".into())]);
        tap(&mut r, "Password");
        r.step(&[Event::Text("artefact-2026".into())]);
        r.wait(4);
        tap(&mut r, "Create code");
        r.settle(1.5);
        shoot(&r, &format!("qr-codes-preview{tag}"))?;
        let mut r = rig(Route::ToolScreen(ToolKind::Qr), dark, PHONE)?;
        tap(&mut r, "QR library");
        r.settle(1.5);
        shoot(&r, &format!("qr-codes-library{tag}"))?;
        tap(&mut r, "Batch");
        r.settle(1.5);
        shoot(&r, &format!("qr-codes-batch{tag}"))?;

        // The New folder dialog (wide windows only: a phone's fan has no New folder).
        let mut r = rig(Route::Home, dark, WIDE)?;
        r.click(plus(WIDE));
        r.settle(2.0);
        tap(&mut r, "New folder");
        r.wait(30);
        r.step(&[Event::Text("Trips 2026".into())]);
        r.settle(1.5);
        shoot(&r, &format!("qr-folder-dialog{tag}"))?;
    }
    Ok(())
}
