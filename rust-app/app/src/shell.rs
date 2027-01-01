//! The shell: routes, the back stack, page transitions, the Back key and the
//! insets every screen is laid out in.
//!
//! Screens never open each other. A tap that goes elsewhere calls
//! `nav.push(Route::...)`; Back calls `nav.back()`. The shell draws the top
//! route, and while a page comes or goes it draws both pages as cached layers
//! sliding on rust-glass's screen curve (`theme.motion_curve`, scaled by
//! `theme.motion_duration`).

use crate::i18n::tr;
use rust_glass::input::Key;
use rust_glass::motion::{fluid, tween};
use rust_glass::prelude::*;

pub use crate::mock::{DocId, ListId, MapId, NoteId, PhotoId};

/// Which tool a tool screen is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ToolKind {
    Merge,
    Split,
    Compress,
    Rotate,
    Organize,
    Extract,
    ImagesToPdf,
    PdfToImages,
    Scan,
    Ocr,
    Sign,
    Protect,
    Unlock,
    Watermark,
    PageNumbers,
    Convert,
    Qr,
    ReadAloud,
    VoiceNotes,
    Redact,
    Compare,
    /// Export a PDF as a document or as images.
    Export,
    /// Crop one page or every page.
    Crop,
    /// Create PDF: the sources page.
    Create,
    /// Create PDF with the "Type or paste text" dialog open.
    TextToPdf,
}

impl ToolKind {
    pub fn title(self) -> &'static str {
        match self {
            ToolKind::Export => tr("common_tool_export"),
            ToolKind::Crop => tr("common_tool_crop"),
            ToolKind::Create => tr("common_tool_create_pdf"),
            ToolKind::TextToPdf => tr("tool_text_to_pdf"),
            ToolKind::Merge => tr("common_tool_combine"),
            ToolKind::Split => tr("tool_split"),
            ToolKind::Compress => tr("common_tool_compress"),
            ToolKind::Rotate => tr("photo_rotate"),
            ToolKind::Organize => tr("common_tool_organize"),
            ToolKind::Extract => "Extract pages",
            ToolKind::ImagesToPdf => "Images to PDF",
            ToolKind::PdfToImages => "PDF to images",
            ToolKind::Scan => tr("common_tool_scan"),
            ToolKind::Ocr => tr("common_tool_recognize_text"),
            ToolKind::Sign => tr("common_sign"),
            ToolKind::Protect => tr("tool_encryption"),
            ToolKind::Unlock => tr("preview_unlock"),
            ToolKind::Watermark => "Watermark",
            ToolKind::PageNumbers => "Page numbers",
            ToolKind::Convert => tr("home_category_convert"),
            ToolKind::Qr => tr("whatsnew_f_qr"),
            ToolKind::ReadAloud => tr("common_tool_read_aloud"),
            ToolKind::VoiceNotes => "Voice notes",
            ToolKind::Redact => "Redact",
            ToolKind::Compare => "Compare",
        }
    }
}

/// A screen of the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Route {
    Home,
    /// The desk page with the greeting.
    Today,
    Files,
    Tools,
    Settings,
    /// Material Lab and Motion & Haptics.
    GlassAndMotion,
    Onboarding,
    Viewer(DocId),
    Pages(DocId),
    Note(NoteId),
    Todo(ListId),
    MindMap(MapId),
    PhotoEditor(PhotoId),
    /// A picture full screen, pinch to zoom (Kotlin's PhotoPreview).
    PhotoPreview(PhotoId),
    Sheet(DocId),
    /// A Word, text or slides document.
    Office(DocId),
    /// The floating card a file other apps open shows first.
    QuickPreview(DocId),
    ToolScreen(ToolKind),
    /// The thought of the day page.
    Thoughts,
    /// The saved web links (from the desk menu).
    SavedLinks,
    /// The QR scanner (the camera, and Scan from image).
    QrScanner,
    /// A folder's own page: its notes and documents.
    Folder(crate::mock::FolderId),
}

impl Route {
    /// How deep the screen is: a push to the same or a deeper level slides in
    /// from the right, a pop slides back.
    pub fn depth(self) -> u32 {
        match self {
            Route::Onboarding | Route::Home => 0,
            Route::Today | Route::Thoughts | Route::SavedLinks | Route::Files | Route::Tools | Route::Folder(_) => 1,
            _ => 2,
        }
    }

    /// A name for placeholders and logs.
    pub fn name(self) -> String {
        match self {
            Route::Home => "Home".into(),
            Route::Today => tr("common_today").into(),
            Route::Files => tr("home_tab_files").into(),
            Route::Tools => tr("home_tab_tools").into(),
            Route::Settings => tr("home_settings").into(),
            Route::GlassAndMotion => "Glass and motion".into(),
            Route::Onboarding => "Welcome".into(),
            Route::Viewer(d) => format!("Viewer {}", d.0),
            Route::Pages(d) => format!("Pages {}", d.0),
            Route::Note(n) => format!("Note {}", n.0),
            Route::Todo(l) => format!("To-do list {}", l.0),
            Route::MindMap(m) => format!("Mind map {}", m.0),
            Route::PhotoEditor(p) => format!("Photo editor {}", p.0),
            Route::PhotoPreview(p) => format!("Photo {}", p.0),
            Route::Sheet(d) => format!("Sheet {}", d.0),
            Route::Office(d) => format!("Document {}", d.0),
            Route::QuickPreview(d) => format!("Quick preview {}", d.0),
            Route::ToolScreen(t) => t.title().into(),
            Route::Thoughts => tr("seed_note_title").into(),
            Route::SavedLinks => tr("saved_links").into(),
            Route::QrScanner => tr("qr_scanner").into(),
            Route::Folder(f) => format!("Folder {}", f.0),
        }
    }
}

/// How the top of the stack changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Push,
    Back,
    Replace,
}

/// The back stack. Screens call `push`, `back` and `replace`; the shell
/// animates the change.
#[derive(Clone, Debug)]
pub struct Nav {
    stack: Vec<Route>,
    /// The last change, and the route that was on top before it.
    pending: Option<(Move, Route)>,
}

impl Nav {
    pub fn new(first: Route) -> Self {
        Self { stack: vec![first], pending: None }
    }

    /// The route on top.
    pub fn current(&self) -> Route {
        *self.stack.last().expect("the stack is never empty")
    }

    /// The routes from the first to the current.
    pub fn stack(&self) -> &[Route] {
        &self.stack
    }

    /// Opens `route` above the current one.
    pub fn push(&mut self, route: Route) {
        if self.current() == route {
            return;
        }
        self.pending = Some((Move::Push, self.current()));
        self.stack.push(route);
    }

    /// Goes back one screen. Returns `false` at the first screen.
    pub fn back(&mut self) -> bool {
        if self.stack.len() <= 1 {
            return false;
        }
        let from = self.stack.pop().expect("checked");
        self.pending = Some((Move::Back, from));
        true
    }

    /// Shows `route` in place of the current one.
    pub fn replace(&mut self, route: Route) {
        let from = self.current();
        *self.stack.last_mut().expect("never empty") = route;
        self.pending = Some((Move::Replace, from));
    }

    /// Shows `route` in place of the current one at once, with no page move:
    /// the tab overview draws the change itself (a tab grows out of its card).
    pub fn replace_quietly(&mut self, route: Route) {
        *self.stack.last_mut().expect("never empty") = route;
    }

    /// Goes back one screen at once, with no page move (the tab overview,
    /// once its last tab is closed, fades to what was under the document).
    pub fn back_quietly(&mut self) -> bool {
        if self.stack.len() <= 1 {
            return false;
        }
        self.stack.pop();
        true
    }

    /// Puts `route` above the first screen without a move: the start of the app
    /// when a launcher shortcut asked for it.
    pub fn start_at(&mut self, route: Route) {
        self.stack.truncate(1);
        if self.current() != route {
            self.stack.push(route);
        }
        self.pending = None;
    }

    /// From wherever the app is to `route` above the first screen, fading from
    /// the page on screen: what a launcher shortcut does to the running app.
    pub fn jump_to(&mut self, route: Route) {
        let from = self.current();
        if from == route {
            return;
        }
        self.stack.truncate(1);
        self.stack.push(route);
        self.pending = Some((Move::Replace, from));
    }

    /// Goes back to the first screen.
    pub fn home(&mut self) {
        while self.stack.len() > 1 {
            self.back();
        }
    }

    pub fn can_back(&self) -> bool {
        self.stack.len() > 1
    }

    /// The change since the shell last looked, if any.
    fn take_change(&mut self) -> Option<(Move, Route)> {
        self.pending.take()
    }

    pub fn changed(&self) -> bool {
        self.pending.is_some()
    }
}

/// A page sliding out or in.
struct Transition {
    mv: Move,
    /// The page that was on top before the change.
    from: Route,
    started: f64,
    /// The page coming back has not been drawn yet in this move.
    settle: std::cell::Cell<bool>,
}

/// A document screen (the page that rises over the desk).
fn is_document(r: Route) -> bool {
    matches!(r, Route::Viewer(_) | Route::Office(_) | Route::Sheet(_))
}

/// Scale, corner radius (points) and opacity of the document `v` of the way up.
fn reveal_of(v: f32) -> (f32, f32, f32) {
    let v = v.clamp(0.0, 1.0);
    (0.3 + 0.7 * v, (1.0 - v) * 44.0, (v * 2.5).min(1.0))
}

/// How long a document takes to pour out of, or into, its thumbnail.
const GENIE_SECONDS: f64 = 0.44;

/// Dims the screen behind a pouring page, as macOS does behind a window on
/// its way to the Dock: `amount` 1 while the page covers it, 0 once it has gone.
fn shade(ctx: &mut Context, amount: f32) {
    let screen = ctx.screen;
    let layer = ctx.layer(Id::new("pour shade"), rust_glass::context::Order::Popup);
    ctx.painter(layer, screen).fill(screen, 0.0, Color::black(0.22 * amount.clamp(0.0, 1.0)));
}

/// While a document closes: how long it would have been open at the matching
/// moment of its opening, so it can play that backwards.
static CLOSING_AGE: std::sync::Mutex<Option<f64>> = std::sync::Mutex::new(None);

pub fn closing_age() -> Option<f64> {
    CLOSING_AGE.lock().ok().and_then(|a| *a)
}

static TOUCH: std::sync::Mutex<Option<(f32, f32)>> = std::sync::Mutex::new(None);
/// Where the open document rose from.
static OPENED_AT: std::sync::Mutex<Option<Rect>> = std::sync::Mutex::new(None);
/// The thumbnail tapped to open a document, until the move takes it.
static TAPPED: std::sync::Mutex<Option<Rect>> = std::sync::Mutex::new(None);

/// Call with the thumbnail's rectangle when a tap on it opens a document: the
/// document pours out of it, and back into it when it closes.
pub fn opening_from(thumbnail: Rect) {
    if let Ok(mut t) = TAPPED.lock() {
        *t = Some(thumbnail);
    }
}

/// Where the finger last was: the spot a document grows out of (the middle
/// when nothing touched the screen).
fn last_touch(ctx: &Context) -> Vec2 {
    if let Some(p) = ctx.input.pointer {
        if let Ok(mut t) = TOUCH.lock() {
            *t = Some((p.x, p.y));
        }
    }
    match TOUCH.lock().ok().and_then(|t| *t) {
        Some((x, y)) => vec2(x, y),
        None => ctx.screen.center(),
    }
}

/// A page slides in or out this frame. Pages with live content (the scanner's
/// camera) hold still meanwhile, so the slide's cached layers stay valid.
static PAGE_MOVING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn page_moving() -> bool {
    PAGE_MOVING.load(std::sync::atomic::Ordering::Relaxed)
}

/// Draws the current route and animates the changes of the stack.
pub struct Shell {
    transition: Option<Transition>,
    /// A page that was pushed under another, and since when the one on top
    /// has rested: it is settled once, out of sight (see `ready_under`).
    under: Option<(Route, f64)>,
}

impl Shell {
    pub fn new(first: Route) -> Self {
        let _ = first;
        Self { transition: None, under: None }
    }

    /// The area screens are laid out in: the safe area, above the soft keyboard.
    pub fn area(ctx: &Context) -> Rect {
        let safe = ctx.safe_area;
        let bottom = safe.max.y.min(ctx.screen.max.y - ctx.keyboard_height);
        Rect { min: safe.min, max: vec2(safe.max.x, bottom.max(safe.min.y + 1.0)) }
    }

    /// Progress of a move, 0 to 1, on the screen curve.
    fn eased(ctx: &Context, t: &Transition) -> f32 {
        let base = if t.mv == Move::Back { fluid::POP } else { fluid::PUSH };
        let p =
            tween((ctx.time - t.started) as f32, base, ctx.theme.motion_duration, &ctx.theme.motion_curve);
        if ctx.theme.reduce_motion { 1.0 } else { p }
    }

    /// How far the page move of this frame has come, 0 to 1, or `None`
    /// while no page moves. A change of the stack not yet started is 0.
    pub fn progress(&self, ctx: &Context, nav: &Nav) -> Option<f32> {
        if nav.changed() {
            return Some(0.0);
        }
        let p = Self::eased(ctx, self.transition.as_ref()?);
        (p < 0.999).then_some(p)
    }

    /// Draws one frame of the shell. `draw` draws a route into the area it is
    /// given; it gets a `Nav` that is the real one for the page on top and a
    /// throwaway one for a page that is leaving, so a tap on a leaving page
    /// goes nowhere. `backdrop` gives a route's wallpaper and where it is
    /// drawn: while a page moves, its glass reads that one, so the window's
    /// wallpaper can fade between them without drawing the pages again.
    pub fn update(
        &mut self,
        ctx: &mut Context,
        nav: &mut Nav,
        mut backdrop: impl FnMut(&mut Context, Route) -> (ImageId, Rect),
        mut draw: impl FnMut(&mut Context, Route, Rect, &mut Nav),
    ) {
        let _ = last_touch(ctx);
        if let Some((mv, from)) = nav.take_change() {
            // A change while another page still moves: the old move is dropped.
            self.transition = Some(Transition { mv, from, started: ctx.time, settle: std::cell::Cell::new(true) });
            // A document opening notes its thumbnail, once, and keeps it until
            // the next one opens: the close flies the whole way to one place.
            if matches!(mv, Move::Push) && is_document(nav.current()) && !is_document(from) {
                let at = last_touch(ctx);
                let tapped = TAPPED.lock().ok().and_then(|mut t| t.take());
                if let Ok(mut o) = OPENED_AT.lock() {
                    *o = Some(tapped.unwrap_or_else(|| Rect::from_center_size(at, vec2(84.0, 108.0))));
                }
            }
        }
        let area = Self::area(ctx);
        let width = ctx.screen.width();

        // Progress of the move, 0 to 1, on the screen curve.
        let mut p = 1.0;
        if let Some(t) = &self.transition {
            // A document pours on its own clock: the screens' curve does most
            // of its travel in the first frames, which reads as a jump here.
            let pours = match t.mv {
                Move::Push => is_document(nav.current()) && !is_document(t.from),
                Move::Back => is_document(t.from) && !is_document(nav.current()),
                _ => false,
            };
            p = if pours && !ctx.theme.reduce_motion {
                let x = ((ctx.time - t.started) / GENIE_SECONDS).clamp(0.0, 1.0) as f32;
                if let Ok(mut a) = CLOSING_AGE.lock() {
                    *a = matches!(t.mv, Move::Back).then(|| (1.0 - f64::from(x)) * GENIE_SECONDS);
                }
                x * x * x * (x * (x * 6.0 - 15.0) + 10.0)
            } else {
                Self::eased(ctx, t)
            };
            if p >= 0.999 {
                if matches!(t.mv, Move::Push) {
                    self.under = Some((t.from, ctx.time));
                }
                self.transition = None;
                p = 1.0;
                if let Ok(mut a) = CLOSING_AGE.lock() {
                    *a = None;
                }
            } else {
                ctx.request_repaint();
            }
        }

        PAGE_MOVING.store(self.transition.is_some(), std::sync::atomic::Ordering::Relaxed);
        match &self.transition {
            None => {
                let route = nav.current();
                // While a menu morphs, the page under it is drawn once and
                // held as a picture, as the
                // Kotlin app does: each frame only the menu is drawn again
                // and the page is composited, instead of all of it under
                // the menu's travel with every glass of it.
                if ctx.morph_near() && hold_under_menus() {
                    ctx.still_layer(("page", route), |ctx| draw(ctx, route, area, nav));
                } else {
                    draw(ctx, route, area, nav);
                }
                // The page left under it finishes its stopped motions now,
                // out of sight, into its picture: coming back, it was drawn
                // again in the first frame of the slide (the + fan shutting,
                // some 60 ms of GPU on the phone).
                if let Some((under, since)) = self.under
                    && nav.current() != under
                {
                    if ctx.time - since >= READY_UNDER {
                        self.under = None;
                        let under_sky = backdrop(ctx, under);
                        ready_under(ctx, under, area, under_sky, &mut draw);
                    } else {
                        ctx.request_repaint();
                    }
                } else {
                    self.under = None;
                }
            }
            Some(t) => {
                let to = nav.current();
                let from = t.from;
                let mv = t.mv;
                let started = t.started;
                // The page coming back left with its motions stopped where
                // they were (see `still`): they finish at once, in the first
                // frame, instead of playing over the slide and drawing its
                // glass again on every frame of it.
                let settle = t.settle.replace(false) && matches!(mv, Move::Back);
                let mut scratch = Nav::new(from);
                let (under_from, under_to) = (backdrop(ctx, from), backdrop(ctx, to));
                let from_doc = is_document(from);
                let to_doc = is_document(to);
                let spot = last_touch(ctx);
                let small = |at: Vec2| Rect::from_center_size(at, vec2(84.0, 108.0));
                let home = OPENED_AT.lock().ok().and_then(|o| *o).unwrap_or_else(|| small(spot));
                match mv {
                    // A document rises out of the touch over the desk, which stays
                    // (Kotlin's Reveal: scale 0.3 to 1, corners 44 to 0, fading in).
                    // Both are drawn once and only composited: each page's glass
                    // reads its own sky, not the one fading behind them, which
                    // made every glass of the desk and the document read again
                    // on every frame of the move.
                    Move::Push if to_doc && !from_doc => {
                        ctx.held_layer_over(("page", from), under_from, |ctx| still(ctx, started, |ctx| draw(ctx, from, area, &mut scratch)));
                        // Outside the held page, so the page is not drawn again for it.
                        shade(ctx, p);
                        let at = OPENED_AT.lock().ok().and_then(|o| *o).unwrap_or_else(|| small(spot));
                        if genie() {
                            ctx.grounded(|ctx| {
                                ctx.cached_layer_genie_over(("page", to), at, 1.0 - p, under_to, |ctx| draw(ctx, to, area, nav))
                            });
                        } else {
                            card_page(ctx, ("page", to), at, p, under_to, |ctx| draw(ctx, to, area, nav));
                        }
                    }
                    // and falls back into the same spot.
                    Move::Back if from_doc && !to_doc => {
                        ctx.held_layer_over(("page", to), under_to, |ctx| settled(ctx, settle, |ctx| draw(ctx, to, area, nav)));
                        shade(ctx, 1.0 - p);
                        if genie() {
                            ctx.grounded(|ctx| {
                                ctx.cached_layer_genie_over(("page", from), home, p, under_from, |ctx| {
                                    still(ctx, started, |ctx| draw(ctx, from, area, &mut scratch))
                                })
                            });
                        } else {
                            card_page(ctx, ("page", from), home, 1.0 - p, under_from, |ctx| {
                                still(ctx, started, |ctx| draw(ctx, from, area, &mut scratch))
                            });
                        }
                    }
                    // The new page comes in from the right over the old one.
                    Move::Push => {
                        let off = vec2(-0.10 * width * p, 0.0);
                        let alpha = (1.0 - p * 1.6).clamp(0.0, 1.0);
                        // Gone once faded: its glass was drawn and read on
                        // to the end of the slide all the same.
                        if alpha > 0.002 {
                            ctx.cached_layer_over(("page", from), off, alpha, under_from, |ctx| {
                                still(ctx, started, |ctx| draw(ctx, from, area, &mut scratch))
                            });
                        }
                        let off = vec2(0.24 * width * (1.0 - p), 0.0);
                        let alpha = (p * 1.25).clamp(0.0, 1.0);
                        ctx.cached_layer_over(("page", to), off, alpha, under_to, |ctx| {
                            draw(ctx, to, area, nav)
                        });
                    }
                    // The old page goes away to the right, uncovering the new one.
                    Move::Back => {
                        let off = vec2(-0.10 * width * (1.0 - p), 0.0);
                        let alpha = (p * 1.25).clamp(0.0, 1.0);
                        ctx.cached_layer_over(("page", to), off, alpha, under_to, |ctx| {
                            settled(ctx, settle, |ctx| draw(ctx, to, area, nav))
                        });
                        let off = vec2(0.24 * width * p, 0.0);
                        let alpha = (1.0 - p * 1.6).clamp(0.0, 1.0);
                        if alpha > 0.002 {
                            ctx.cached_layer_over(("page", from), off, alpha, under_from, |ctx| {
                                still(ctx, started, |ctx| draw(ctx, from, area, &mut scratch))
                            });
                        }
                    }
                    Move::Replace => {
                        ctx.cached_layer_over(("page", from), Vec2::ZERO, 1.0 - p, under_from, |ctx| {
                            still(ctx, started, |ctx| draw(ctx, from, area, &mut scratch))
                        });
                        ctx.cached_layer_over(("page", to), Vec2::ZERO, p, under_to, |ctx| {
                            draw(ctx, to, area, nav)
                        });
                    }
                }
            }
        }

        // A tap in this frame changed the stack: draw again with the move
        // started, or the screen waits for the next touch.
        if nav.changed() {
            ctx.request_repaint();
            ctx.request_relayout();
        }

        // Back: what no overlay took closes the page; at the first page it
        // leaves the app on Android.
        if ctx.input.take_key(Key::Escape) {
            if nav.back() {
                ctx.request_repaint();
                ctx.request_relayout();
            } else if cfg!(target_os = "android") {
                ctx.host_commands.push(rust_glass::context::HostCommand::Close);
            }
        }
    }
}

/// `RUST_GLASS_HOLD_MENUS=0` draws the page under a moving menu live, as
/// before, for comparing.
fn hold_under_menus() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("RUST_GLASS_HOLD_MENUS").is_none_or(|v| v != "0"))
}

/// Draws the page that is leaving as it was when it began to: its time
/// stands at `at` and nothing in it moves, so its cached layer is drawn once
/// and only composited as it slides away. A + fan closing on the page it
/// opened redrew that page, with every glass of it, on every frame of the
/// slide.
fn still<R>(ctx: &mut Context, at: f64, f: impl FnOnce(&mut Context) -> R) -> R {
    // RUST_GLASS_STILL_FROM=0 draws it live, for comparing.
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !*ON.get_or_init(|| std::env::var_os("RUST_GLASS_STILL_FROM").is_none_or(|v| v != "0")) {
        return f(ctx);
    }
    let (time, dt) = (ctx.time, ctx.dt);
    ctx.time = at.min(time);
    ctx.dt = 0.0;
    let out = f(ctx);
    ctx.time = time;
    ctx.dt = dt;
    out
}

/// Draws `f` with its springs run to their ends when `on`: a page that left
/// with its motions stopped, coming back.
fn settled<R>(ctx: &mut Context, on: bool, f: impl FnOnce(&mut Context) -> R) -> R {
    if !on {
        return f(ctx);
    }
    let dt = std::mem::replace(&mut ctx.dt, 30.0);
    let out = f(ctx);
    ctx.dt = dt;
    out
}

/// A document pours out of its card and back into it (the genie);
/// `RUST_GLASS_GENIE=0` scales it straight between the card and the screen
/// instead, as the tab overview does.
fn genie() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("RUST_GLASS_GENIE").is_none_or(|v| v != "0"))
}

/// A document page `k` of the way from its card `card` (0) to the whole
/// screen (1), as a browser's tab grows out of its tab overview: the page
/// only scaled and moved, its top cropped to the card's shape, its corners
/// rounded as the card's, no warping. A cached texture, composited.
fn card_page<R>(
    ctx: &mut Context,
    id: impl std::hash::Hash,
    card: Rect,
    k: f32,
    under: (rust_glass::ImageId, Rect),
    f: impl FnOnce(&mut Context) -> R,
) -> R {
    let screen = ctx.screen;
    let k = k.clamp(0.0, 1.0);
    let lerp_r = |a: Rect, b: Rect| Rect { min: a.min + (b.min - a.min) * k, max: a.max + (b.max - a.max) * k };
    let to = lerp_r(card, screen);
    let part_h = (to.height() * screen.width() / to.width().max(1.0)).min(screen.height());
    let part = Rect::from_min_size(screen.min, vec2(screen.width(), part_h));
    const CARD_RADIUS: f32 = 22.0;
    let radius = CARD_RADIUS * (1.0 - k);
    ctx.cached_layer_framed_on(id, part, to, radius, 1.0, under, f)
}

/// Seconds the page on top rests before the one under it is settled.
const READY_UNDER: f64 = 0.2;

/// Draws `route` once into its cached picture, out of sight (a hair over
/// transparent, under everything), with its springs run to their ends and no
/// input, so it comes back from there as it will be shown.
fn ready_under(
    ctx: &mut Context,
    route: Route,
    area: Rect,
    under: (ImageId, Rect),
    draw: &mut impl FnMut(&mut Context, Route, Rect, &mut Nav),
) {
    let saved = ctx.input.clone();
    {
        let i = &mut ctx.input;
        i.pointer = None;
        i.delta = Vec2::ZERO;
        i.down = false;
        i.pressed = false;
        i.released = false;
        i.secondary_clicked = false;
        i.double_clicked = false;
        i.scroll = Vec2::ZERO;
        i.keys.clear();
        i.text.clear();
        i.fingers.clear();
    }
    let mut scratch = Nav::new(route);
    ctx.cached_layer_over(("page", route), Vec2::ZERO, 0.001, under, |ctx| {
        settled(ctx, true, |ctx| draw(ctx, route, area, &mut scratch))
    });
    ctx.input = saved;
}
