//! A rig for tests that need no GPU: it runs the app's frames on a bare
//! context (layout, input, state) and draws nothing. Use it to play what a
//! person does with a screen and check what the state came to. Pixels need
//! `capture::Rig`.

use rust_glass::input::{Event, Key};
use rust_glass::prelude::*;

use crate::ArtefactApp;
use crate::capture::PHONE;
use crate::shell::Route;

pub struct Soft {
    pub ctx: Context,
    pub app: ArtefactApp,
    pub time: f64,
    /// The window, in points.
    pub size: Vec2,
    info: FrameInfo,
}

impl Soft {
    /// The app on the home screen with `route` pushed above it, settled.
    pub fn open(route: Route) -> Self {
        Self::open_sized(route, Self::size())
    }

    /// The same in a window of `size` points: a tablet, a desktop.
    pub fn open_sized(route: Route, size: Vec2) -> Self {
        let mut ctx = Context::new();
        let mut app = ArtefactApp::over_home(route);
        app.setup(&mut ctx);
        ctx.set_insets([0.0, 28.0, 0.0, 18.0, 0.0]);
        let mut s = Self { ctx, app, time: 0.0, size, info: FrameInfo::default() };
        s.ctx.set_accessibility(true);
        s.step(&[Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))]);
        s.wait(60);
        s
    }

    /// The rig around an app that was started its own way.
    pub fn with_app(app: ArtefactApp) -> Self {
        let mut s = Self::open(Route::Home);
        s.app = app;
        s.ctx = Context::new();
        s.ctx.set_accessibility(true);
        s.ctx.set_insets([0.0, 28.0, 0.0, 18.0, 0.0]);
        s.app.setup(&mut s.ctx);
        s.step(&[Event::PointerUp, Event::PointerMoved(vec2(-50.0, -50.0))]);
        s.wait(30);
        s
    }

    /// The web addresses the app asked the host to open since the last call.
    pub fn take_host_urls(&mut self) -> Vec<String> {
        let mut urls = Vec::new();
        self.ctx.host_commands.retain(|c| match c {
            rust_glass::context::HostCommand::OpenUrl(u) => {
                urls.push(u.clone());
                false
            }
            _ => true,
        });
        urls
    }

    pub fn size() -> Vec2 {
        vec2(PHONE.0 as f32 / PHONE.2, PHONE.1 as f32 / PHONE.2)
    }

    pub fn step(&mut self, events: &[Event]) {
        self.time += 1.0 / 60.0;
        self.ctx.begin_frame(self.size, PHONE.2, self.time, events);
        self.app.update(&mut self.ctx, &self.info);
        self.ctx.end_frame();
    }

    pub fn wait(&mut self, frames: usize) {
        for _ in 0..frames {
            self.step(&[]);
        }
    }

    pub fn move_to(&mut self, at: Vec2) {
        self.step(&[Event::PointerMoved(at)]);
    }

    pub fn press(&mut self, at: Vec2) {
        self.move_to(at);
        self.step(&[Event::PointerDown]);
    }

    pub fn release(&mut self) {
        self.step(&[Event::PointerUp]);
    }

    pub fn click(&mut self, at: Vec2) {
        self.press(at);
        self.release();
        self.wait(2);
    }

    pub fn drag(&mut self, from: Vec2, to: Vec2, frames: usize) {
        for i in 1..=frames {
            let t = i as f32 / frames as f32;
            self.move_to(from.lerp(to, t));
        }
    }

    pub fn key(&mut self, key: Key) {
        self.step(&[Event::Key(key)]);
    }

    /// The route on top.
    pub fn route(&self) -> Route {
        self.app.nav.current()
    }
}

#[cfg(test)]
mod bench {
    use super::*;
    use rust_glass::input::Event;

    /// `cargo test --release -p artefact-app desk_scroll_cost -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn desk_scroll_cost() {
        let mut s = Soft::open(Route::Home);
        s.app.data.onboarded = true;
        s.wait(120);
        eprintln!("route {:?}", s.route());
        let mut times = Vec::new();
        for i in 0..240 {
            let t = std::time::Instant::now();
            s.step(&[
                Event::PointerMoved(vec2(200.0, 500.0)),
                Event::Scroll(vec2(0.0, if i % 120 < 60 { -14.0 } else { 14.0 })),
            ]);
            times.push(t.elapsed().as_secs_f64() * 1000.0);
        }
        times.sort_by(f64::total_cmp);
        eprintln!(
            "desk scroll frame: median {:.2} ms, p95 {:.2} ms, max {:.2} ms",
            times[120], times[228], times[239]
        );
    }
}
