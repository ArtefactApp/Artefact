//! The image viewer in each glass mode, light and dark:
//! `cargo test -p artefact-app photo_viewer -- --ignored --nocapture`.

use rust_glass::input::Event;
use rust_glass::prelude::*;

use crate::ArtefactApp;
use crate::capture::Rig;
use crate::mock::PhotoId;
use crate::shell::Route;

pub(crate) const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../captures");

/// The three glass modes a screen is checked in.
pub(crate) const MODES: [&str; 3] = ["plain", "legacy", "experimental"];

/// A landscape picture with enough colour and detail for glass to sit on.
pub(crate) fn picture(dir: &std::path::Path) -> std::path::PathBuf {
    let (w, h) = (1200u32, 1600u32);
    let img = image::RgbImage::from_fn(w, h, |x, y| {
        let (u, v) = (x as f32 / w as f32, y as f32 / h as f32);
        let sun = ((u - 0.68).powi(2) + (v - 0.22).powi(2) * 1.7).sqrt() < 0.11;
        let ridge = 0.55 + 0.1 * (u * 9.0).sin() + 0.04 * (u * 31.0).sin();
        let near = 0.76 + 0.07 * (u * 5.0 + 2.0).sin();
        let c = if v > near {
            [30.0 + 40.0 * u, 74.0 + 40.0 * (1.0 - v), 52.0]
        } else if v > ridge {
            [70.0 + 60.0 * v, 92.0, 130.0 - 40.0 * u]
        } else if sun {
            [255.0, 226.0, 150.0]
        } else {
            [110.0 + 140.0 * v, 150.0 + 40.0 * v, 232.0 - 60.0 * v]
        };
        let grain = ((x / 7 + y / 11) % 2) as f32 * 5.0;
        image::Rgb(c.map(|v| (v + grain).min(255.0) as u8))
    });
    let _ = std::fs::create_dir_all(dir);
    let path = dir.join("capture-picture.jpg");
    img.save(&path).expect("picture written");
    path
}

/// A rig on a 428 by 926 point phone at `route`, with photo 1 a real file.
pub(crate) fn rig(route: Route, mode: &str, dark: bool) -> Result<Rig, String> {
    let mut app = ArtefactApp::new();
    if dark {
        app.data.theme = crate::mock::ThemeChoice::Dark;
    }
    let data = std::env::temp_dir().join(format!("artefact-photo-capture-{}-{mode}-{dark}", std::process::id()));
    app.data.data_dir = Some(data.clone());
    let file = picture(&data);
    assert!(crate::store::keep_photo(&mut app.data, PhotoId(1), &file), "the photo is kept");
    app.nav.push(route);
    let mut rig = Rig::new(app, (856, 1852, 2.0))?;
    rig.host.ctx.set_insets([0.0, 47.0, 0.0, 20.0, 0.0]);
    rig.step(&[Event::Touch(true), Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))]);
    rig.host.ctx.theme.legacy_glass = mode == "legacy";
    rig.host.ctx.theme.experimental_glass = mode == "experimental";
    run(&mut rig, 100);
    Ok(rig)
}

/// Frames in real time too, so reading threads finish.
pub(crate) fn run(rig: &mut Rig, frames: usize) {
    for i in 0..frames {
        rig.wait(1);
        if i % 5 == 0 {
            std::thread::sleep(std::time::Duration::from_millis(8));
        }
    }
}

pub(crate) fn save(rig: &mut Rig, name: &str) -> Result<(), String> {
    std::fs::create_dir_all(DIR).map_err(|e| e.to_string())?;
    rig.park_pointer();
    rig.wait(1);
    let path = format!("{DIR}/{name}.png");
    rig.save(&path)?;
    println!("{path}");
    Ok(())
}

pub(crate) fn tap(rig: &mut Rig, at: Vec2) {
    rig.click(at);
    rig.park_pointer();
}

#[test]
#[ignore = "renders on the GPU and writes rust-app/captures"]
fn photo_viewer() -> Result<(), String> {
    for (mode, dark) in MODES.iter().flat_map(|m| [(*m, false), (*m, true)]) {
        let tag = if dark { format!("{mode}-dark") } else { mode.to_string() };
        let mut rig = rig(Route::PhotoPreview(PhotoId(1)), mode, dark)?;
        save(&mut rig, &format!("photo-10-view-{tag}"))?;
        // More, out of its circle.
        tap(&mut rig, vec2(428.0 - 42.0, 69.0));
        run(&mut rig, 70);
        save(&mut rig, &format!("photo-11-more-{tag}"))?;
        rig.key(rust_glass::input::Key::Escape);
        run(&mut rig, 70);
        // Info, the leading item of the trailing group.
        tap(&mut rig, vec2(311.0, 874.0));
        run(&mut rig, 90);
        save(&mut rig, &format!("photo-12-info-{tag}"))?;
        rig.key(rust_glass::input::Key::Escape);
        run(&mut rig, 90);
        // A tap on the picture puts the bars away.
        tap(&mut rig, vec2(214.0, 463.0));
        run(&mut rig, 90);
        save(&mut rig, &format!("photo-13-bare-{tag}"))?;
    }
    Ok(())
}
