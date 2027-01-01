//! Frame costs of the moves that must be smooth (`--perf [ROUNDS]`): page
//! transitions from the desk and back, and flings of the scrolling pages, on
//! the owner's phone size (1240 by 2772 pixels at 3.5) at 120 Hz, without a
//! window. Prints, per scenario, the UI time (CPU), the time to send the frame
//! to the GPU, the GPU time and the heap allocations of a frame.
//!
//! `--perf-gpu` also times each frame's GPU work drawn in full, back to back,
//! which matches the phone better than single frames on a desktop GPU.

use rust_glass::headless::Headless;
use rust_glass::input::{Event, Key};
use rust_glass::prelude::*;

use crate::ArtefactApp;
use crate::shell::Route;

/// A frame at 120 Hz.
const DT: f64 = 1.0 / 120.0;
/// The phone: 1240 by 2772 pixels at 3.5 pixels per point.
const PHONE: (u32, u32, f32) = (1240, 2772, 3.5);

/// Counts heap allocations, to find frames that allocate.
struct Counting;

static ALLOCATIONS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

// SAFETY: every call goes to the system allocator unchanged.
unsafe impl std::alloc::GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: std::alloc::Layout) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        // SAFETY: same contract as the caller's.
        unsafe { std::alloc::System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: std::alloc::Layout) {
        // SAFETY: same contract as the caller's.
        unsafe { std::alloc::System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: std::alloc::Layout, size: usize) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        // SAFETY: same contract as the caller's.
        unsafe { std::alloc::System.realloc(ptr, layout, size) }
    }
}

#[cfg(not(target_os = "android"))]
#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn allocations() -> u64 {
    ALLOCATIONS.load(std::sync::atomic::Ordering::Relaxed)
}

/// The frames of one scenario.
#[derive(Default)]
struct Frames {
    ui: Vec<f32>,
    encode: Vec<f32>,
    gpu: Vec<f32>,
    full_gpu: Vec<f32>,
    allocs: Vec<u64>,
    passes: Vec<u32>,
    render_passes: Vec<u32>,
    glasses: Vec<u32>,
    captured: Vec<u64>,
    redrawn: Vec<u64>,
}

struct Rig {
    host: Headless,
    app: ArtefactApp,
    full_gpu: bool,
}

impl Rig {
    fn step(&mut self, f: &mut Frames, events: &[Event]) {
        let before = allocations();
        self.host.step(&mut self.app, DT, events);
        f.allocs.push(allocations() - before);
        let i = self.host.info;
        f.ui.push(i.last.ui_ms);
        f.encode.push(i.last.encode_ms);
        if let Some(g) = i.last.gpu_ms {
            f.gpu.push(g);
        }
        if std::env::var_os("PERF_FRAMES").is_some() {
            println!(
                "  frame ui {:5.2} enc {:5.2} gpu {:6.2} redrawn {:5} kpx captured {:5} kpx passes {} rp {} glass {} repaint {} parts {:?} levels {:?}",
                i.last.ui_ms,
                i.last.encode_ms,
                i.last.gpu_ms.unwrap_or(-1.0),
                i.gpu.redrawn_px / 1000,
                i.gpu.captured_px / 1000,
                i.gpu.passes,
                i.gpu.render_passes,
                i.gpu.glasses,
                self.host.ctx.wants_repaint(),
                i.gpu.gpu_parts.map(|v| (v * 100.0).round() / 100.0),
                i.gpu.gpu_levels.map(|v| (v * 100.0).round() / 100.0),
            );
        }
        f.passes.push(i.gpu.passes);
        f.render_passes.push(i.gpu.render_passes);
        f.captured.push(i.gpu.captured_px);
        f.redrawn.push(i.gpu.redrawn_px);
        f.glasses.push(i.gpu.glasses);
        if self.full_gpu {
            f.full_gpu.push(self.host.redraw_timed(4) as f32);
        }
    }

    /// Frames until nothing moves, at most `max`.
    fn settle(&mut self, f: &mut Frames, max: usize) {
        let mut quiet = 0;
        for _ in 0..max {
            self.step(f, &[]);
            quiet = if self.host.ctx.wants_repaint() { 0 } else { quiet + 1 };
            if quiet >= 3 {
                break;
            }
        }
    }

    /// Settles without recording.
    fn rest(&mut self) {
        self.host.settle(&mut self.app, 3.0);
    }

    /// A finger flicks the page at `at` by `dy` points a frame for eight
    /// frames, lets go while moving, and the page coasts to rest.
    /// The same sideways.
    fn fling_x(&mut self, f: &mut Frames, at: Vec2, dx: f32) {
        self.step(f, &[Event::Touch(true), Event::PointerMoved(at), Event::PointerDown]);
        let mut p = at;
        for _ in 0..8 {
            p.x += dx;
            self.step(f, &[Event::PointerMoved(p)]);
        }
        self.step(f, &[Event::PointerUp]);
        self.settle(f, 400);
    }

    fn fling(&mut self, f: &mut Frames, at: Vec2, dy: f32) {
        self.step(f, &[Event::Touch(true), Event::PointerMoved(at), Event::PointerDown]);
        let mut p = at;
        for _ in 0..8 {
            p.y += dy;
            self.step(f, &[Event::PointerMoved(p)]);
        }
        self.step(f, &[Event::PointerUp]);
        self.settle(f, 400);
    }
}

fn percentile(v: &[f32], q: f32) -> f32 {
    if v.is_empty() {
        return 0.0;
    }
    let mut s = v.to_vec();
    s.sort_by(f32::total_cmp);
    s[((s.len() - 1) as f32 * q).round() as usize]
}

fn report(name: &str, f: &Frames) {
    let budget = (DT * 1000.0) as f32;
    let over = f.ui.iter().zip(&f.encode).filter(|(u, e)| *u + *e > budget).count();
    let allocs = f.allocs.iter().sum::<u64>() as f32 / f.allocs.len().max(1) as f32;
    let max_allocs = f.allocs.iter().max().copied().unwrap_or(0);
    let gpu = if f.full_gpu.is_empty() { &f.gpu } else { &f.full_gpu };
    println!(
        "{name:<22} {:>4} fr | kpx/fr redrawn {:5} captured {:5} | ui med {:5.2} p95 {:5.2} max {:6.2} | enc p95 {:5.2} | gpu med {:5.2} p95 {:5.2} max {:6.2} | cpu>8.3ms {:>3} | allocs/fr {:7.0} max {:6} | passes p95 {:3.0} glass {:3.0} | gpu passes mean {:4.1} p95 {:3.0}",
        f.ui.len(),
        f.redrawn.iter().sum::<u64>() / f.redrawn.len().max(1) as u64 / 1000,
        f.captured.iter().sum::<u64>() / f.captured.len().max(1) as u64 / 1000,
        percentile(&f.ui, 0.5),
        percentile(&f.ui, 0.95),
        percentile(&f.ui, 1.0),
        percentile(&f.encode, 0.95),
        percentile(gpu, 0.5),
        percentile(gpu, 0.95),
        percentile(gpu, 1.0),
        over,
        allocs,
        max_allocs,
        percentile(&f.passes.iter().map(|&p| p as f32).collect::<Vec<_>>(), 0.95),
        percentile(&f.glasses.iter().map(|&p| p as f32).collect::<Vec<_>>(), 0.95),
        f.render_passes.iter().sum::<u32>() as f32 / f.render_passes.len().max(1) as f32,
        percentile(&f.render_passes.iter().map(|&p| p as f32).collect::<Vec<_>>(), 0.95),
    );
}

/// Runs every scenario `rounds` times and prints the costs.
pub fn run(rounds: usize, full_gpu: bool, only: Option<&str>) -> Result<(), String> {
    let (w, h, ppp) = PHONE;
    let mut host = Headless::new(w, h, ppp)?;
    // The phone's status bar and gesture bar.
    host.ctx.set_insets([0.0, 139.0 / ppp, 0.0, 56.0 / ppp, 0.0]);
    let mut app = ArtefactApp::new();
    // PERF_DARK=1 and PERF_GLASS=legacy|experimental pick the theme and the glass.
    if std::env::var_os("PERF_DARK").is_some() {
        app.data.theme = crate::mock::ThemeChoice::Dark;
    }
    app.data.onboarded = true;
    app.setup(&mut host.ctx);
    let glass = std::env::var("PERF_GLASS").unwrap_or_default();
    host.ctx.theme.legacy_glass = glass == "legacy";
    host.ctx.theme.experimental_glass = glass == "experimental";
    // PERF_SHADOWS=0 turns the Legacy and Experimental shadows off, PERF_CLEAN=1
    // paints every glass as solid paper, PERF_SURFACE=0 picks Legacy's
    // transparent look.
    if std::env::var("PERF_SHADOWS").is_ok_and(|v| v == "0") {
        host.ctx.theme.legacy_shadows = false;
        host.ctx.theme.experimental_shadows = false;
    }
    if std::env::var("PERF_SURFACE").is_ok_and(|v| v == "0") {
        host.ctx.theme.legacy_surface = 0.0;
    }
    if std::env::var_os("PERF_CLEAN").is_some() {
        app.data.prefs.clean = true;
    }
    let mut rig = Rig { host, app, full_gpu };
    rig.host.step(&mut rig.app, DT, &[Event::Touch(true), Event::PointerMoved(vec2(-50.0, -50.0))]);
    rig.rest();
    println!("{} dark={} glass={glass}", rig.host.describe(), rig.host.ctx.theme.dark);

    let size = rig.host.ctx.screen.size();
    let mid = vec2(size.x * 0.5, size.y * 0.55);
    let want = |name: &str| only.is_none_or(|o| name.contains(o));

    for (name, route) in [("files", Route::Files), ("settings", Route::Settings), ("tools", Route::Tools), ("scanner", Route::QrScanner), ("viewer", Route::Viewer(crate::mock::DocId(1)))] {
        let label = format!("home->{name}->back");
        if !want(&label) {
            continue;
        }
        let mut f = Frames::default();
        for _ in 0..rounds {
            rig.app.nav.push(route);
            rig.settle(&mut f, 240);
            rig.step(&mut f, &[Event::Key(Key::Escape)]);
            rig.settle(&mut f, 240);
        }
        report(&label, &f);
    }

    let flings = |rig: &mut Rig, label: &str, route: Option<Route>| {
        if !want(label) {
            return;
        }
        if let Some(r) = route {
            rig.app.nav.push(r);
            rig.rest();
        }
        let mut f = Frames::default();
        for _ in 0..rounds {
            rig.fling(&mut f, mid, -40.0);
            rig.fling(&mut f, mid, 40.0);
        }
        report(label, &f);
        if route.is_some() {
            rig.step(&mut Frames::default(), &[Event::Key(Key::Escape)]);
            rig.rest();
        }
    };
    if want("menu") {
        // The ⋯ menu of the desk opens and closes.
        let mut f = Frames::default();
        let at = vec2(size.x - 16.0 - 2.0 - 22.0, 139.0 / ppp + 8.0 + 25.0);
        for _ in 0..rounds {
            rig.step(&mut f, &[Event::Touch(true), Event::PointerMoved(at), Event::PointerDown]);
            rig.step(&mut f, &[Event::PointerUp]);
            rig.settle(&mut f, 240);
            rig.step(&mut f, &[Event::Key(Key::Escape)]);
            rig.settle(&mut f, 240);
        }
        report("menu", &f);
    }
    if want("fan") {
        // The + lets its create items out and takes them back.
        let mut f = Frames::default();
        let at = vec2(size.x * 0.5 - 30.0, size.y - 42.0);
        let mut opened = 0;
        for _ in 0..rounds {
            for _ in 0..2 {
                rig.step(&mut f, &[Event::Touch(true), Event::PointerMoved(at), Event::PointerDown]);
                rig.step(&mut f, &[Event::PointerUp]);
                rig.settle(&mut f, 240);
                opened += rig.app.screens.home.dock_open() as u32;
            }
        }
        eprintln!("fan opened {opened} of {rounds}");
        report("fan", &f);
    }
    if want("float") {
        // A long press on a desk card lifts it with its menu over the blur;
        // a tap elsewhere puts it away.
        let mut f = Frames::default();
        let at = vec2(size.x * 0.27, 139.0 / ppp + 8.0 + 50.0 + 14.0 + 60.0 + 36.0 + 120.0);
        let away = vec2(size.x * 0.5, size.y - 160.0);
        for _ in 0..rounds {
            rig.step(&mut f, &[Event::Touch(true), Event::PointerMoved(at), Event::PointerDown]);
            for _ in 0..80 {
                rig.step(&mut f, &[]);
            }
            rig.step(&mut f, &[Event::PointerUp]);
            rig.settle(&mut f, 240);
            rig.step(&mut f, &[Event::PointerMoved(away), Event::PointerDown]);
            rig.step(&mut f, &[Event::PointerUp]);
            rig.settle(&mut f, 240);
        }
        report("float", &f);
    }
    flings(&mut rig, "fling desk", None);
    if want("chips") {
        // The filter chips scroll sideways.
        let mut f = Frames::default();
        let chips = vec2(size.x * 0.6, 139.0 / ppp + 8.0 + 50.0 + 14.0 + 60.0 + 36.0);
        for _ in 0..rounds {
            rig.fling_x(&mut f, chips, -40.0);
            rig.fling_x(&mut f, chips, 40.0);
        }
        report("fling chips", &f);
    }
    // A tap that opens a menu at `at` on `route`, and Escape that shuts it.
    let menu_on = |rig: &mut Rig, label: &str, route: Route, at: Vec2| {
        if !want(label) {
            return;
        }
        rig.app.nav.push(route);
        rig.rest();
        let mut f = Frames::default();
        for _ in 0..rounds {
            rig.step(&mut f, &[Event::Touch(true), Event::PointerMoved(at), Event::PointerDown]);
            rig.step(&mut f, &[Event::PointerUp]);
            // PERF_SHOT=DIR keeps a picture of the menu opening, to see what was timed.
            if let Ok(dir) = std::env::var("PERF_SHOT") {
                for _ in 0..12 {
                    rig.step(&mut f, &[]);
                }
                let (w, h, _) = PHONE;
                let path = format!("{dir}/{}.png", label.replace(' ', "-"));
                let _ = image::save_buffer(&path, &rig.host.pixels(), w, h, image::ColorType::Rgba8);
            }
            rig.settle(&mut f, 240);
            rig.step(&mut f, &[Event::Key(Key::Escape)]);
            rig.settle(&mut f, 240);
        }
        report(label, &f);
        rig.step(&mut Frames::default(), &[Event::Key(Key::Escape)]);
        rig.rest();
    };
    menu_on(&mut rig, "files menu", Route::Files, vec2(size.x - 34.0, 67.0));
    menu_on(&mut rig, "viewer menu", Route::Viewer(crate::mock::DocId(1)), vec2(size.x - 36.0, 62.0));
    flings(&mut rig, "fling viewer", Some(Route::Viewer(crate::mock::DocId(1))));
    flings(&mut rig, "fling files", Some(Route::Files));
    flings(&mut rig, "fling settings", Some(Route::Settings));
    flings(&mut rig, "fling tools", Some(Route::Tools));

    // The desk with many cards: the owner's phone has dozens.
    if want("crowded") {
        crowd(&mut rig.app.data, 48);
        rig.app.nav.push(Route::Files);
        rig.rest();
        rig.step(&mut Frames::default(), &[Event::Key(Key::Escape)]);
        rig.rest();
        let mut f = Frames::default();
        for _ in 0..rounds {
            rig.fling(&mut f, mid, -60.0);
            rig.fling(&mut f, mid, 60.0);
        }
        report("fling crowded desk", &f);
        let mut f = Frames::default();
        for _ in 0..rounds {
            rig.app.nav.push(Route::Files);
            rig.settle(&mut f, 240);
            rig.step(&mut f, &[Event::Key(Key::Escape)]);
            rig.settle(&mut f, 240);
        }
        report("crowded->files->back", &f);
    }

    // At rest: a frame where nothing moves should not be drawn at all.
    if want("idle") {
        let mut f = Frames::default();
        rig.settle(&mut f, 120);
        println!("idle: {} frames until rest", f.ui.len());
    }
    Ok(())
}

/// Copies the notes, lists and maps of `data` until the desk has `more`
/// more cards.
pub fn crowd(data: &mut crate::mock::Data, more: usize) {
    let (notes, todos, maps) = (data.notes.clone(), data.todos.clone(), data.maps.clone());
    let mut added = 0;
    while added < more {
        for n in &notes {
            let mut n = n.clone();
            n.id = crate::mock::NoteId(data.new_id());
            n.thought = false;
            n.pinned = false;
            data.notes.push(n);
            added += 1;
        }
        for l in &todos {
            let mut l = l.clone();
            l.id = crate::mock::ListId(data.new_id());
            l.pinned = false;
            data.todos.push(l);
            added += 1;
        }
        for m in &maps {
            let mut m = m.clone();
            m.id = crate::mock::MapId(data.new_id());
            m.pinned = false;
            data.maps.push(m);
            added += 1;
        }
    }
}

/// The GPU time of a whole frame of each page at rest, drawn in full, at
/// full and at lower glass quality, to see what costs what.
pub fn breakdown() -> Result<(), String> {
    let (w, h, ppp) = PHONE;
    for (name, route, crowded) in [
        ("home", Route::Home, false),
        ("home crowded", Route::Home, true),
        ("files", Route::Files, false),
        ("settings", Route::Settings, false),
        ("tools", Route::Tools, false),
        ("today", Route::Today, false),
        ("viewer", Route::Viewer(crate::mock::DocId(1)), false),
    ] {
        let mut host = Headless::new(w, h, ppp)?;
        host.ctx.set_insets([0.0, 139.0 / ppp, 0.0, 56.0 / ppp, 0.0]);
        let mut app = ArtefactApp::at(route);
        if crowded {
            crowd(&mut app.data, 48);
        }
        if std::env::var_os("PERF_DARK").is_some() {
            app.data.theme = crate::mock::ThemeChoice::Dark;
        }
        app.data.onboarded = true;
        app.setup(&mut host.ctx);
        let glass = std::env::var("PERF_GLASS").unwrap_or_default();
        host.ctx.theme.legacy_glass = glass == "legacy";
        host.ctx.theme.experimental_glass = glass == "experimental";
        host.step(&mut app, DT, &[Event::Touch(true), Event::PointerMoved(vec2(-50.0, -50.0))]);
        host.settle(&mut app, 3.0);
        let mut line = format!("{name:<14}");
        for (q, quality) in [("full", Quality::Full), ("reduced", Quality::Reduced), ("low", Quality::Low)] {
            host.ctx.quality = quality;
            host.ctx.request_repaint();
            host.step(&mut app, DT, &[]);
            host.step(&mut app, DT, &[]);
            let ms = host.redraw_timed(40);
            line += &format!(" {q} {ms:5.2}");
        }
        let g = host.info.gpu;
        line += &format!(" ms | {} passes {} glass {} shapes", g.passes, g.glasses, g.shapes);
        println!("{line}");
    }
    Ok(())
}

/// Frames of a page move from the desk to Files and back, to PNGs in `dir`,
/// to check the slide still looks as it should.
pub fn shots(dir: &str) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let (w, h, ppp) = PHONE;
    let mut host = Headless::new(w, h, ppp)?;
    host.ctx.set_insets([0.0, 139.0 / ppp, 0.0, 56.0 / ppp, 0.0]);
    let mut app = ArtefactApp::new();
    // PERF_DARK=1 and PERF_GLASS=legacy|experimental, as for `--perf`.
    if std::env::var_os("PERF_DARK").is_some() {
        app.data.theme = crate::mock::ThemeChoice::Dark;
    }
    app.data.onboarded = true;
    app.setup(&mut host.ctx);
    let glass = std::env::var("PERF_GLASS").unwrap_or_default();
    host.ctx.theme.legacy_glass = glass == "legacy";
    host.ctx.theme.experimental_glass = glass == "experimental";
    host.step(&mut app, DT, &[Event::Touch(true), Event::PointerMoved(vec2(-50.0, -50.0))]);
    host.settle(&mut app, 3.0);
    let save = |host: &Headless, name: &str| -> Result<(), String> {
        let path = format!("{dir}/{name}.png");
        image::save_buffer(&path, &host.pixels(), w, h, image::ColorType::Rgba8)
            .map_err(|e| e.to_string())?;
        println!("{path}");
        Ok(())
    };
    // Every few frames of a page moving in and back out.
    for (name, route) in [("files", Route::Files), ("viewer", Route::Viewer(crate::mock::DocId(1)))] {
        app.nav.push(route);
        for i in 0..60 {
            host.step(&mut app, DT, &[]);
            if i % 4 == 2 && i < 50 {
                save(&host, &format!("{name}-push-{i:02}"))?;
            }
        }
        host.settle(&mut app, 3.0);
        save(&host, name)?;
        host.step(&mut app, DT, &[Event::Key(Key::Escape)]);
        for i in 0..60 {
            host.step(&mut app, DT, &[]);
            if i % 4 == 2 && i < 50 {
                save(&host, &format!("{name}-back-{i:02}"))?;
            }
        }
        host.settle(&mut app, 3.0);
    }
    // The desk flung up and down, plain and crowded, and its menu opening.
    let (w2, h2) = (w as f32 / ppp, h as f32 / ppp);
    for crowded in [false, true] {
        if crowded {
            crowd(&mut app.data, 48);
            app.nav.push(Route::Files);
            host.settle(&mut app, 3.0);
            host.step(&mut app, DT, &[Event::Key(Key::Escape)]);
            host.settle(&mut app, 3.0);
        }
        let tag = if crowded { "crowded" } else { "desk" };
        for (dir_name, dy) in [("up", -40.0), ("down", 40.0)] {
            let mut p = vec2(w2 * 0.5, h2 * 0.55);
            host.step(&mut app, DT, &[Event::Touch(true), Event::PointerMoved(p), Event::PointerDown]);
            for i in 0..8 {
                p.y += dy;
                host.step(&mut app, DT, &[Event::PointerMoved(p)]);
                if i % 3 == 1 {
                    save(&host, &format!("{tag}-{dir_name}-drag-{i}"))?;
                }
            }
            host.step(&mut app, DT, &[Event::PointerUp]);
            for i in 0..40 {
                host.step(&mut app, DT, &[]);
                if i % 6 == 2 {
                    save(&host, &format!("{tag}-{dir_name}-coast-{i:02}"))?;
                }
            }
            host.settle(&mut app, 3.0);
        }
    }
    let at = vec2(w2 - 16.0 - 2.0 - 22.0, 139.0 / ppp + 8.0 + 25.0);
    host.step(&mut app, DT, &[Event::Touch(true), Event::PointerMoved(at), Event::PointerDown]);
    host.step(&mut app, DT, &[Event::PointerUp]);
    for i in 0..40 {
        host.step(&mut app, DT, &[]);
        if i % 4 == 1 {
            save(&host, &format!("menu-open-{i:02}"))?;
        }
    }
    host.step(&mut app, DT, &[Event::Key(Key::Escape)]);
    for i in 0..40 {
        host.step(&mut app, DT, &[]);
        if i % 4 == 1 {
            save(&host, &format!("menu-close-{i:02}"))?;
        }
    }
    Ok(())
}
