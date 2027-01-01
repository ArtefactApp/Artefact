//! A dev rig for the annotation tools: the real viewer canvas on the mock
//! backend with the tools as its overlay, a window to try them in, and
//! scripted scenarios that write PNGs (`--scenario NAME --out DIR [--dark]`).
//!
//! ```text
//! cargo run -p artefact-app --example annotate_dev                      # a window
//! cargo run -p artefact-app --example annotate_dev -- --scenario list   # the scenarios
//! cargo run -p artefact-app --example annotate_dev -- --scenario draw --out captures/annotate
//! ```
//!
//! The tools' module is included by path, so this builds before the viewer
//! lists it. Once `viewer/mod.rs` has `pub mod annotate;` this is only a rig.

#![allow(dead_code, unused_imports)]

use artefact_app::mock::{Data, DocId};
use artefact_app::{backend, host, i18n, kit, mock, voice};
use rust_glass::headless::Headless;
use rust_glass::input::{Event, Key, TouchPhase};
use rust_glass::prelude::*;

mod screens {
    pub use artefact_app::screens::audio;
    pub mod viewer {
        pub use artefact_app::screens::viewer::{canvas, edit, source};
    }
}

#[path = "../../src/screens/viewer/annotate/mod.rs"]
mod annotate;

mod scenarios;

use annotate::{Chrome, State, Tool};
use artefact_app::backend::Fetch;
use screens::viewer::canvas::Canvas;
use screens::viewer::source::DocTiles;

/// The phone: 412 by 892 points at 2.
pub const PHONE: (u32, u32, f32) = (824, 1784, 2.0);
pub const DT: f64 = 1.0 / 60.0;

pub struct Dev {
    pub data: Data,
    pub doc: DocId,
    pub canvas: Canvas,
    pub annot: State,
    sizes: Vec<Vec2>,
    pub dark: bool,
}

impl Dev {
    pub fn new(doc: u32) -> Self {
        let doc = DocId(doc);
        Self {
            data: Data::new(),
            doc,
            canvas: Canvas::default(),
            annot: State::for_doc(doc),
            sizes: Vec::new(),
            dark: false,
        }
    }
}

impl App for Dev {
    fn setup(&mut self, ctx: &mut Context) {
        kit::fonts::register(ctx);
    }

    fn update(&mut self, ctx: &mut Context, _info: &FrameInfo) {
        ctx.theme.dark = self.dark;
        ctx.set_insets([0.0, 36.0, 0.0, 20.0, ctx.keyboard_height]);
        let screen = ctx.screen;
        // A sky for the glass to bend, like the app's.
        let (a, b) = if self.dark {
            (Color::rgb(0.10, 0.11, 0.24), Color::rgb(0.20, 0.12, 0.30))
        } else {
            (Color::rgb(0.74, 0.80, 0.95), Color::rgb(0.86, 0.78, 0.94))
        };
        ctx.background().gradient(screen.expand(64.0), 0.0, a, b, vec2(0.4, 1.0));
        let area = ctx.safe_area;
        self.data.backend.poll();
        self.annot.sync(self.data.backend.as_mut());
        let pads = (area.min.y + 56.0, 96.0 + (screen.max.y - area.max.y));
        let doc = self.doc;
        let mut title = String::from("Document");
        if let Fetch::Ready(info) = self.data.backend.info(doc) {
            self.sizes.clear();
            self.sizes.extend(info.pages.iter().map(|p| vec2(p.width, p.height)));
            self.canvas.set_pages(&self.sizes, info.generation);
            title = info.name.clone();
            let mut source = DocTiles { backend: self.data.backend.as_mut(), doc };
            self.canvas.show(ctx, screen, pads, &mut source, &mut [&mut self.annot]);
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(30));
        }
        let subtitle = format!("Page {} of {}", self.canvas.current_page() + 1, self.sizes.len().max(1));
        if !self.annot.owns_bars() {
            self.quick_bar(ctx, area);
        }
        let map = self.canvas.map();
        // No viewer bars here: Markup's palette shows on its own.
        let mode = if self.annot.tool().is_some_and(Tool::in_markup) { 1.0 } else { 0.0 };
        let chrome = Chrome { area, title: &title, subtitle: &subtitle, mode, dock: [None, None] };
        self.annot.chrome(ctx, &chrome, &map);
        self.annot.flush(self.data.backend.as_mut());
        let _ = self.canvas.take_events();
        if let Some(g) = self.annot.take_goto() {
            self.canvas.go_to_page(g.page);
        }
    }
}

impl Dev {
    /// Stand-in for the viewer's quick toolbar: one button per tool.
    fn quick_bar(&mut self, ctx: &mut Context, area: Rect) {
        let items = [
            (Icon::Pencil, "Draw"),
            (Icon::Palette, "Highlight"),
            (Icon::Share, "Comment"),
            (Icon::Keyboard, "Text"),
            (Icon::Check, "Fill & Sign"),
        ];
        let w = 5.0 * 48.0;
        let rect = Rect::from_min_size(vec2(area.center().x - w * 0.5, area.max.y - 62.0), vec2(w, 48.0));
        let id = Id::new("dev quick bar");
        let layer = ctx.layer(id, Order::Bar);
        let mut ui = Ui::new(ctx, layer, id, rect);
        if let Some(i) = ButtonGroup::new(&items).show(&mut ui) {
            self.annot.start(match i {
                0 => Tool::Draw,
                1 => Tool::Markup(annotate::MarkupKind::Highlight),
                2 => Tool::Comment(annotate::CommentMode::Text),
                3 => Tool::Text,
                _ => Tool::FillSign,
            });
        }
    }
}

/// A headless rig on the dev app.
pub struct Rig {
    pub host: Headless,
    pub app: Dev,
}

impl Rig {
    pub fn new(doc: u32, dark: bool, (w, h, ppp): (u32, u32, f32)) -> Result<Self, String> {
        let mut host = Headless::new(w, h, ppp)?;
        let mut app = Dev::new(doc);
        app.dark = dark;
        app.setup(&mut host.ctx);
        let mut rig = Self { host, app };
        rig.step(&[Event::Touch(true), Event::PointerMoved(vec2(-50.0, -50.0))]);
        rig.settle(3.0);
        Ok(rig)
    }

    pub fn step(&mut self, events: &[Event]) {
        self.host.step(&mut self.app, DT, events);
    }

    pub fn wait(&mut self, frames: usize) {
        for _ in 0..frames {
            self.step(&[]);
        }
    }

    pub fn settle(&mut self, seconds: f64) {
        self.host.settle(&mut self.app, seconds);
    }

    pub fn move_to(&mut self, at: Vec2) {
        self.step(&[Event::PointerMoved(at)]);
    }

    /// One finger down at `at` (a touch screen: the pointer and the finger).
    pub fn down(&mut self, at: Vec2) {
        self.step(&[Event::PointerMoved(at), Event::Finger { id: 1, phase: TouchPhase::Started, pos: at }]);
        self.step(&[Event::PointerDown]);
    }

    pub fn drag_to(&mut self, at: Vec2) {
        self.step(&[Event::PointerMoved(at), Event::Finger { id: 1, phase: TouchPhase::Moved, pos: at }]);
    }

    pub fn up(&mut self, at: Vec2) {
        self.step(&[Event::Finger { id: 1, phase: TouchPhase::Ended, pos: at }, Event::PointerUp]);
    }

    pub fn tap(&mut self, at: Vec2) {
        self.down(at);
        self.wait(2);
        self.up(at);
    }

    /// A finger from `a` through `points` to the last, lifting there.
    pub fn stroke(&mut self, points: &[Vec2]) {
        let Some(first) = points.first().copied() else { return };
        self.down(first);
        for p in &points[1..] {
            self.drag_to(*p);
        }
        self.up(*points.last().unwrap_or(&first));
    }

    /// A second finger joins, then both spread: a pinch about `center`.
    pub fn pinch(&mut self, center: Vec2, from: f32, to: f32, frames: usize) {
        let at = |half: f32| (center - vec2(half, 0.0), center + vec2(half, 0.0));
        let (a, b) = at(from * 0.5);
        self.step(&[Event::PointerMoved(a), Event::Finger { id: 1, phase: TouchPhase::Started, pos: a }]);
        self.step(&[Event::PointerDown]);
        self.step(&[Event::Finger { id: 2, phase: TouchPhase::Started, pos: b }]);
        for i in 1..=frames {
            let t = i as f32 / frames as f32;
            let (a, b) = at((from + (to - from) * t) * 0.5);
            self.step(&[
                Event::PointerMoved(a),
                Event::Finger { id: 1, phase: TouchPhase::Moved, pos: a },
                Event::Finger { id: 2, phase: TouchPhase::Moved, pos: b },
            ]);
        }
        let (a, b) = at(to * 0.5);
        self.step(&[
            Event::Finger { id: 2, phase: TouchPhase::Ended, pos: b },
            Event::Finger { id: 1, phase: TouchPhase::Ended, pos: a },
            Event::PointerUp,
        ]);
    }

    pub fn key(&mut self, key: Key) {
        self.step(&[Event::Key(key)]);
    }

    pub fn text(&mut self, s: &str) {
        self.step(&[Event::Text(s.to_string())]);
    }

    pub fn save(&self, path: &str) -> Result<(), String> {
        let s = self.host.ctx.screen.size() * self.host.ctx.pixels_per_point;
        image::save_buffer(
            path,
            &self.host.pixels(),
            s.x.round() as u32,
            s.y.round() as u32,
            image::ColorType::Rgba8,
        )
        .map_err(|e| e.to_string())
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let value = |flag: &str| {
        let i = args.iter().position(|a| a == flag)?;
        args.get(i + 1).cloned()
    };
    if let Some(name) = value("--scenario") {
        let out = value("--out").unwrap_or_else(|| "captures/annotate".into());
        let dark = args.iter().any(|a| a == "--dark");
        if let Err(e) = scenarios::run(&name, &out, dark) {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    let options = Options { title: "Artefact annotate".into(), size: (390.0, 800.0), ..Default::default() };
    if let Err(e) = run(options, Dev::new(1)) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

#[allow(unused_imports)]
use backend::Backend as _;
#[allow(unused_imports)]
use mock as _;
