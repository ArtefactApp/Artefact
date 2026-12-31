//! The scan's review and crop in each glass mode, light and dark, on photos of
//! a sheet on a desk:
//! `cargo test -p artefact-app scan_modes -- --ignored --nocapture`.

use rust_glass::input::{Event, Key};
use rust_glass::prelude::*;

use super::*;
use crate::ArtefactApp;
use crate::capture::Rig;
use crate::screens::photo_preview::captures::{MODES, run, save, tap};
use crate::shell::Route;
use crate::screens::tool_screens::ToolKind;

/// A photo of a written sheet lying a little askew on a wooden desk.
fn photo(path: &Path, seed: u32) {
    let (w, h) = (900u32, 1200u32);
    let quad = [vec2(0.11, 0.09), vec2(0.90, 0.12), vec2(0.88, 0.91), vec2(0.08, 0.88)];
    let img = image::RgbImage::from_fn(w, h, |x, y| {
        let p = vec2(x as f32 / w as f32, y as f32 / h as f32);
        let inside = span(&quad, p.y).is_some_and(|(a, b)| p.x >= a && p.x <= b);
        if !inside {
            let grain = ((x + seed * 37) / 23 % 3) as u8 * 6;
            return image::Rgb([96 + grain, 66 + grain, 44 + grain]);
        }
        let row = y / 38;
        let text = y % 38 < 9 && (4..26).contains(&row) && row % 6 != 3;
        let end = 0.76 - ((row * 7 + seed) % 5) as f32 * 0.05;
        if text && p.x > 0.2 && p.x < end { image::Rgb([60, 60, 70]) } else { image::Rgb([238, 236, 228]) }
    });
    img.save(path).expect("photo written");
}

fn open(mode: &str, dark: bool) -> Result<Rig, String> {
    let mut app = ArtefactApp::over_home(Route::ToolScreen(ToolKind::Scan));
    if dark {
        app.data.theme = crate::mock::ThemeChoice::Dark;
    }
    let data = std::env::temp_dir().join(format!("artefact-scan-capture-{}-{mode}-{dark}", std::process::id()));
    let dir = scan_dir(Some(&data));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let found = [vec2(0.11, 0.09), vec2(0.90, 0.12), vec2(0.88, 0.91), vec2(0.08, 0.88)];
    let pages = (0..3)
        .map(|i| {
            let file = dir.join(format!("page-{i}.jpg"));
            photo(&file, i);
            (file, found, Some(found))
        })
        .collect();
    let session = Session { shot: false, retake: None, name: "Scan 2026-12-30 10.24.00".into(), pages };
    std::fs::write(dir.join(SESSION), session.encode()).map_err(|e| e.to_string())?;
    app.data.data_dir = Some(data);
    let mut rig = Rig::new(app, (856, 1852, 2.0))?;
    rig.host.ctx.set_insets([0.0, 47.0, 0.0, 20.0, 0.0]);
    rig.step(&[Event::Touch(true), Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))]);
    rig.host.ctx.theme.legacy_glass = mode == "legacy";
    rig.host.ctx.theme.experimental_glass = mode == "experimental";
    run(&mut rig, 200);
    Ok(rig)
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn scan_modes() -> Result<(), String> {
    for (mode, dark) in MODES.iter().flat_map(|m| [(*m, false), (*m, true)]) {
        let tag = if dark { format!("{mode}-dark") } else { mode.to_string() };
        let mut rig = open(mode, dark)?;
        save(&mut rig, &format!("scan-10-review-{tag}"))?;
        // Filters, out of its place in the group.
        tap(&mut rig, vec2(169.0, 873.5));
        run(&mut rig, 70);
        save(&mut rig, &format!("scan-11-filters-{tag}"))?;
        rig.key(Key::Escape);
        run(&mut rig, 70);
        // The name's menu.
        tap(&mut rig, vec2(150.0, 69.0));
        run(&mut rig, 70);
        save(&mut rig, &format!("scan-12-title-{tag}"))?;
        tap(&mut rig, vec2(214.0, 500.0));
        run(&mut rig, 70);
        // Crop, then a corner held under the loupe.
        tap(&mut rig, vec2(111.7, 873.5));
        run(&mut rig, 90);
        save(&mut rig, &format!("scan-13-crop-{tag}"))?;
        // The top left corner of the sheet in the fitted photo.
        let corner = vec2(28.0 + 372.0 * 0.11, 201.0 + 496.0 * 0.09);
        rig.press(corner);
        rig.drag(corner, corner + vec2(10.0, 8.0), 6);
        run(&mut rig, 20);
        let path = format!("{}/scan-14-loupe-{tag}.png", crate::screens::photo_preview::captures::DIR);
        rig.save(&path)?;
        rig.release();
        rig.park_pointer();
        rig.key(Key::Escape);
        run(&mut rig, 30);
        assert_eq!(rig.app.nav.current(), Route::ToolScreen(ToolKind::Scan), "Back leaves the crop, not the screen");
        assert!(rig.app.screens.tool_screens.scan_cropping().is_none());
    }
    Ok(())
}

/// The scan camera with a frame and the sheet found in it (a desktop has no
/// camera: the frame is the photo of the other captures).
#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn scan_camera() -> Result<(), String> {
    for (mode, dark) in MODES.iter().map(|m| (*m, false)) {
        let mut rig = open(mode, dark)?;
        let file = std::env::temp_dir().join("artefact-scan-live.jpg");
        photo(&file, 1);
        let small = image::imageops::resize(
            &image::open(&file).map_err(|e| e.to_string())?.to_rgba8(),
            480,
            640,
            image::imageops::FilterType::Triangle,
        );
        let mut cam = live::Live::new(None);
        cam.frame(&mut rig.host.ctx, 480, 640, small.into_raw());
        // The mock finds no sheet: no look is taken, and the one given stays.
        cam.frame.clear();
        cam.found(Some([vec2(0.11, 0.09), vec2(0.90, 0.12), vec2(0.88, 0.91), vec2(0.08, 0.88)]));
        rig.app.screens.tool_screens.scan.live = Some(cam);
        run(&mut rig, 60);
        save(&mut rig, &format!("scan-20-camera-{mode}"))?;
    }
    Ok(())
}
