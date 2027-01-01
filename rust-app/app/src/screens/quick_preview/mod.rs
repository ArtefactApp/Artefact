//! Quick preview (Quick Look): the file another app opens with Artefact shows
//! first in a floating card, not in the full viewer. The card has the pages
//! (or a deck, a sheet), the name, kind, page count and size, a More menu
//! (Share, Save to Downloads, Open with) and an Open button that hands the
//! file to the full screen. Drag its header down to close, up to open.
//!
//! This is the card, in Rust, on the library's liquid glass: its header
//! buttons, menu, Open pill and toast are the library's own glass, so the
//! card follows every glass and motion setting (Default, Frosted, Crystal,
//! Lite, Legacy, the fine-tune sliders) with nothing of its own to set. What
//! lies behind it is the wallpaper, dimmed; on Android it is meant to run
//! in a translucent activity over the other app (see CLOUD-NOTES.md).

mod map;
mod markdown;
mod opml;
mod pages;
mod picture;
#[cfg(test)]
mod tests;
pub(crate) mod zoom;

use std::path::PathBuf;
use std::sync::Arc;

use rust_glass::input::Key;
use rust_glass::motion::{fluid, tween};
use rust_glass::prelude::*;
use rust_glass::widgets::menu::{MenuButton, MenuItem};

use crate::backend::{BackendError, DocInfo, Fetch};
use crate::kit::fonts::Face;
use crate::kit::mascot::{self, Mood};
use crate::mock::{Data, DocId, DocKind, Document};
use crate::host::Hand;
use crate::screens::office::slides;
use crate::shell::{Nav, Route};

const SKY: Color = Color::rgb(0.039, 0.518, 1.0);
/// The paper of the card, dark and light.
const PAPER_DARK: Color = Color::rgb(0.067, 0.102, 0.122);
const PAPER_LIGHT: Color = Color::rgb(0.902, 0.925, 0.957);
/// The header's height, and the Open pill's room at the foot.
const HEADER: f32 = 84.0;
const FOOT: f32 = 92.0;
/// How far the header drags before it closes (down) or opens (up).
const CLOSE_DRAG: f32 = 110.0;
const OPEN_DRAG: f32 = 88.0;
/// The widest the card gets on a tablet or a desktop window.
const WIDEST: f32 = 640.0;
/// The largest mind map file read.
const MAP_BYTES: u64 = 4 << 20;

std::thread_local! {
    static HANDED: std::cell::RefCell<Option<(DocId, PathBuf)>> = const { std::cell::RefCell::new(None) };
}

/// The file behind a document handed over by another app, which the library
/// does not have. Call before the card is first drawn.
pub fn hand(doc: DocId, path: PathBuf) {
    HANDED.set(Some((doc, path)));
}

/// What the card holds, worked out from the file each frame.
#[derive(Default)]
enum Body {
    #[default]
    Loading,
    /// The mock's drawn pages, or a real file's.
    Pages(Option<Arc<DocInfo>>),
    Picture(picture::Picture),
    Map(Box<map::Map>),
    /// A Markdown file's blocks.
    Markdown(Box<crate::screens::note::md_file::Doc>),
    Locked {
        wrong: bool,
    },
    Failed(String),
}

impl Body {
    fn kind(&self) -> u8 {
        match self {
            Body::Loading => 0,
            Body::Pages(_) => 1,
            Body::Picture(_) => 2,
            Body::Map(_) => 3,
            Body::Markdown(_) => 7,
            Body::Locked { wrong: false } => 4,
            Body::Locked { wrong: true } => 5,
            Body::Failed(_) => 6,
        }
    }

    /// There is something to open: the buttons beside Close and at the foot.
    fn ready(&self) -> bool {
        matches!(self, Body::Pages(_) | Body::Picture(_) | Body::Map(_) | Body::Markdown(_))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Leave {
    Close,
    Open,
}

#[derive(Default)]
pub struct State {
    opened: Option<DocId>,
    since: f64,
    leaving: Option<(f64, Leave)>,
    /// How far the header is dragged: down is positive.
    drag: f32,
    /// -1 past the open threshold, 1 past the close one, else 0.
    crossed: i8,
    held: bool,
    /// The card has asked its activity to end or expand: nothing more is drawn.
    gone: bool,
    body: Body,
    /// When the kind of body last changed, for its fade.
    changed: f64,
    /// The document as the backend knows it (a handed file is added to it).
    source: Option<DocId>,
    path: Option<PathBuf>,
    pages: pages::Pages,
    password: String,
    /// The ideas of a mind map file, for "Make it a mind map".
    map_nodes: Option<Vec<crate::mock::MapNode>>,
}

impl State {
    fn release(&mut self, ctx: &mut Context) {
        self.pages.release(ctx);
        if let Body::Picture(p) = &mut self.body {
            p.release(ctx);
        }
    }

    fn set(&mut self, ctx: &mut Context, body: Body) {
        if self.body.kind() != body.kind() {
            self.changed = ctx.time;
            ctx.request_repaint();
        }
        self.body = body;
    }

    /// Finds out what the file is and how far it has come.
    fn load(&mut self, ctx: &mut Context, data: &mut Data, id: DocId, name: &str) {
        if self.source.is_none() {
            let handed = HANDED.with_borrow(|h| h.as_ref().filter(|h| h.0 == id).map(|h| h.1.clone()));
            let known = data.backend.path(id);
            let is_doc = !picture::is_picture(name) && !is_map(name) && !markdown::is_markdown(name);
            let added = match &handed {
                Some(p) if known.is_none() && is_doc => data.backend.add_path(p).ok(),
                _ => None,
            };
            self.source = Some(added.unwrap_or(id));
            self.path = handed.or(known);
        }
        let source = self.source.unwrap_or(id);
        if picture::is_picture(name) {
            match &mut self.body {
                Body::Loading => match &self.path {
                    Some(p) => {
                        let mut p = picture::Picture::open(ctx, p.clone());
                        match p.poll(ctx) {
                            Ok(true) => self.set(ctx, Body::Picture(p)),
                            Ok(false) => {
                                // Held while it is read; drawn once it is there.
                                self.body = Body::Picture(p);
                                self.changed = ctx.time;
                            }
                            Err(e) => self.set(ctx, Body::Failed(e)),
                        }
                    }
                    None => self.set(ctx, Body::Failed("The picture can\u{2019}t be read.".into())),
                },
                Body::Picture(p) => {
                    let had = p.size.0 > 0;
                    match p.poll(ctx) {
                        Ok(true) if !had => self.changed = ctx.time,
                        Ok(true) => {}
                        Ok(false) => ctx.request_repaint_after(std::time::Duration::from_millis(32)),
                        Err(e) => self.set(ctx, Body::Failed(e)),
                    }
                }
                _ => {}
            }
            return;
        }
        if markdown::is_markdown(name) {
            if matches!(self.body, Body::Loading) {
                let read = self.path.as_ref().and_then(|p| {
                    let small = std::fs::metadata(p).is_ok_and(|m| m.len() <= markdown::MAX_BYTES);
                    small.then(|| std::fs::read_to_string(p).ok()).flatten()
                });
                match read {
                    Some(text) => self.set(ctx, Body::Markdown(Box::new(markdown::parse(text)))),
                    None => self.set(ctx, Body::Failed("This file can\u{2019}t be read as text.".into())),
                }
            }
            return;
        }
        if is_map(name) {
            if matches!(self.body, Body::Loading) {
                let read = self.path.as_ref().and_then(|p| {
                    let small = std::fs::metadata(p).is_ok_and(|m| m.len() <= MAP_BYTES);
                    small.then(|| std::fs::read_to_string(p).ok()).flatten()
                });
                let excalidraw = name.to_ascii_lowercase().ends_with(".excalidraw");
                let nodes = read.as_deref().and_then(|t| {
                    if excalidraw {
                        crate::screens::mind_map::import::from_excalidraw(t)
                    } else {
                        crate::screens::mind_map::import::from_opml(t)
                    }
                });
                match nodes.as_deref().and_then(opml::from_nodes) {
                    Some(root) => {
                        let body = map_body(ctx, &root);
                        self.map_nodes = nodes;
                        self.set(ctx, body);
                    }
                    None => {
                        let why = if excalidraw { crate::i18n::tr("msg_not_map") } else { crate::i18n::tr("msg_not_opml") };
                        self.set(ctx, Body::Failed(why.into()));
                    }
                }
            }
            return;
        }
        let body = match data.backend.info(source) {
            Fetch::Pending => {
                ctx.request_repaint_after(std::time::Duration::from_millis(32));
                Body::Loading
            }
            Fetch::Ready(info) => Body::Pages(self.path.is_some().then_some(info)),
            Fetch::Failed(BackendError::NeedsPassword) => Body::Locked { wrong: false },
            Fetch::Failed(BackendError::WrongPassword) => Body::Locked { wrong: true },
            // The mock's stand-in for a handed file has nothing to open.
            Fetch::Failed(BackendError::NoDocument) if self.path.is_none() => Body::Pages(None),
            Fetch::Failed(e) => Body::Failed(e.to_string()),
        };
        self.set(ctx, body);
    }
}

fn is_map(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.ends_with(".opml") || n.ends_with(".excalidraw")
}

/// The map's boxes, measured before the card draws it.
fn map_body(ctx: &mut Context, root: &opml::Idea) -> Body {
    let layer = ctx.layer(Id::new("quick preview measure"), Order::Content);
    let mut ui = Ui::new(ctx, layer, Id::new("quick preview measure ui"), Rect::default());
    Body::Map(Box::new(map::Map::new(&mut ui, root)))
}

/// What the card asks of the activity it runs in. The activity (Java) listens
/// for these web addresses on the library's open-link channel, which is the
/// only one the host has: it never reaches a browser, because only a preview
/// started by that activity ever sends them.
const BRIDGE: &str = "https://artefact.preview/";

fn ask(ctx: &mut Context, what: &str) {
    ctx.host_commands.push(rust_glass::context::HostCommand::OpenUrl(format!("{BRIDGE}{what}")));
}

/// What the card shows of a document.
fn subtitle(doc: &Document) -> String {
    let pages = if doc.pages == 1 { "1 page".to_string() } else { format!("{} pages", doc.pages) };
    format!("{}  \u{b7}  {pages}  \u{b7}  {}", doc.kind.badge(), doc.size_label())
}

pub fn show(st: &mut State, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data) {
    let Route::QuickPreview(id) = nav.current() else { return };
    let Some(doc) = data.doc(id).cloned() else {
        if nav.can_back() {
            nav.back();
        }
        return;
    };
    if st.opened != Some(id) {
        st.release(ctx);
        *st = State { opened: Some(id), since: ctx.time, ..State::default() };
    }
    if st.gone {
        return;
    }
    st.load(ctx, data, id, &doc.name);
    let (mult, curve) = (ctx.theme.motion_duration, ctx.theme.motion_curve);
    // The card comes in on the drawer curve and goes out quicker.
    let appear = match st.leaving {
        None => tween((ctx.time - st.since) as f32, fluid::RISE, mult, &curve),
        Some((t0, _)) => 1.0 - tween((ctx.time - t0) as f32, fluid::DISMISS, mult, &curve),
    };
    if st.leaving.is_some() || appear < 0.999 {
        ctx.request_repaint();
    }
    // The drag eases back when let go.
    if !st.held && st.drag != 0.0 {
        st.drag *= 1.0 - (ctx.dt * 14.0).min(1.0);
        if st.drag.abs() < 0.2 {
            st.drag = 0.0;
        }
        ctx.request_repaint();
    }

    let dark = ctx.theme.dark;
    let screen = ctx.screen;
    let paper = if dark { PAPER_DARK } else { PAPER_LIGHT };
    let ink = if dark { Color::WHITE } else { Color::rgb(0.11, 0.141, 0.2) };
    let mut leave: Option<Leave> = None;

    // What is behind: dimmed. A tap on it closes.
    region(ctx, "quick preview dim", screen, |ui| {
        let a = (if dark { 0.50 } else { 0.32 }) * appear.clamp(0.0, 1.0);
        ui.painter().fill(screen, 0.0, Color::black(a));
        if ui.interact(ui.make_id("dim"), screen, Sense::Click).clicked && st.leaving.is_none() {
            leave = Some(Leave::Close);
        }
    });

    // The card: bottom centre, 84 % of the height, in a column on wide windows.
    let inset = screen.max.y - ctx.safe_area.max.y;
    let width = (area.width() - 20.0).min(WIDEST);
    let height = 0.84 * screen.height() - inset;
    let drag_up = (-st.drag).max(0.0);
    let rest = Rect::from_min_size(
        vec2(area.center().x - width * 0.5, screen.max.y - 10.0 - inset - height),
        vec2(width, height),
    );
    let slide = (1.0 - appear) * (height + 10.0 + inset) + st.drag.max(0.0);
    let stretch = 1.0 + drag_up / screen.height() * 0.04;
    let card = rest.translate(vec2(0.0, slide)).scale_from_center(stretch, stretch);

    let layer = ctx.layer(Id::new("quick preview card"), Order::Modal);
    let mut ui = Ui::new(ctx, layer, Id::new("quick preview card ui"), card);
    ui.clip = card;
    // The card swallows taps.
    ui.interact(ui.make_id("swallow"), card, Sense::Hover);
    ui.painter().fill(card, 34.0, paper);

    // What the card holds fades in as it changes.
    let fade = ((ui.ctx.time - st.changed) / 0.22).clamp(0.0, 1.0) as f32;
    if fade < 1.0 {
        ui.ctx.request_repaint();
    }
    let opacity = ui.opacity;
    ui.opacity = opacity * fade;
    let body = Rect { min: card.min + vec2(14.0, HEADER), max: card.max - vec2(14.0, 84.0) };
    match &mut st.body {
        Body::Loading => spinner(&mut ui, card),
        Body::Pages(info) => {
            let info = info.clone();
            content(&mut ui, st, card, &doc, data, info.as_deref(), ink, paper);
        }
        Body::Picture(p) if p.size.0 == 0 => spinner(&mut ui, card),
        Body::Picture(p) => p.show(&mut ui, body),
        Body::Map(m) => m.show(&mut ui, body, ink),
        Body::Markdown(d) => {
            let area = Rect { min: card.min + vec2(24.0, 0.0), max: card.max - vec2(24.0, 0.0) };
            ui.in_rect("qp markdown", area, |ui| {
                ScrollArea::new().id("qp md scroll").hide_bars().insets(HEADER, FOOT).show(ui, |ui| {
                    markdown::show(ui, d, ink);
                });
            });
        }
        &mut Body::Locked { wrong } => {
            if let Some(password) = locked(&mut ui, st, card, ink, wrong) {
                ui.ctx.haptic(Feel::Tap);
                data.backend.unlock(st.source.unwrap_or(id), &password);
            }
        }
        Body::Failed(why) => {
            let why = why.clone();
            if failed(&mut ui, card, ink, &why) && st.leaving.is_none() {
                leave = Some(Leave::Close);
            }
        }
    }
    ui.opacity = opacity;

    // The header's ground, then the header over it.
    let ground = Rect::from_min_size(card.min, vec2(card.width(), HEADER));
    ui.painter().gradient(ground, Corner::Radius(34.0), paper, paper.fade(0.0), vec2(0.0, 1.0));
    let more_out = header(&mut ui, st, card, &doc, ink, fade, &mut leave);

    // Open (Edit for a picture), at the foot.
    let ready = ui.ctx.animate_bool(Id::new("quick preview open"), st.body.ready(), Tuning::SNAP);
    if st.body.ready() && ready > 0.004 {
        let wide = if matches!(st.body, Body::Map(_)) && st.map_nodes.is_some() { 230.0 } else { 150.0 };
        let open = Rect::from_center_size(vec2(card.center().x, card.max.y - 18.0 - 25.0), vec2(wide, 50.0));
        ui.opacity *= ready;
        let picture = matches!(st.body, Body::Picture(_));
        ui.in_rect("qp open", open, |ui| {
            let make = matches!(st.body, Body::Map(_)) && st.map_nodes.is_some();
            let button = if picture {
                Button::new("Edit").icon(Icon::Sliders)
            } else if make {
                Button::new(crate::i18n::tr("mindmap_make"))
            } else {
                Button::new("Open")
            };
            let r = ui.add(button.tinted(SKY).large());
            if picture {
                ui.ctx.access_label(r.id, "Edit the picture");
            }
            if r.clicked && st.leaving.is_none() {
                leave = Some(Leave::Open);
            }
        });
    }

    // Share, Save and Open with: the activity's when the card runs in its own,
    // else the platform's.
    let external = data.preview_external;
    if let Some(i) = more_out {
        if external {
            ask(ctx, ["share", "save", "with"][i.min(2)]);
        } else {
            let how = [Hand::Share, Hand::Downloads, Hand::OpenWith][i.min(2)];
            crate::host::hand_doc(ctx, data, id, how);
        }
    }
    if ctx.input.take_key(Key::Escape) && st.leaving.is_none() {
        leave = Some(Leave::Close);
    }
    if let Some(l) = leave.filter(|_| st.leaving.is_none()) {
        st.leaving = Some((ctx.time, l));
        ctx.haptic(if l == Leave::Open { Feel::Tap } else { Feel::Fall });
    }
    // Gone: the screen it was opened over, or the full one.
    if let Some((t0, l)) = st.leaving
        && (ctx.time - t0) as f32 >= fluid::DISMISS * mult * if l == Leave::Open { 0.5 } else { 1.0 }
    {
        st.opened = None;
        st.release(ctx);
        match l {
            // Started by another app: Close ends the card's activity, Open
            // hands the file to the app's own.
            Leave::Close if external => {
                st.gone = true;
                ctx.host_commands.push(rust_glass::context::HostCommand::Close);
            }
            Leave::Open if external => {
                st.gone = true;
                ask(ctx, "expand");
            }
            Leave::Close => {
                if !nav.back() {
                    nav.replace(Route::Home);
                }
            }
            Leave::Open if st.map_nodes.is_some() && matches!(st.body, Body::Map(_)) => {
                // A mind map file becomes a mind map of the library, opened.
                let map = data.new_map();
                let title = doc.title();
                if let Some(m) = data.maps.iter_mut().find(|m| m.id == map) {
                    m.nodes = st.map_nodes.take().unwrap_or_default();
                    m.title = title;
                }
                nav.replace(Route::MindMap(map));
            }
            Leave::Open => {
                data.touch_recent(id);
                nav.replace(crate::launch::full_route(doc.kind, id));
            }
        }
    }
}

/// The handle, the name and what it is, More and Close; the vertical drag.
/// Returns the item of the More menu that was picked.
fn header(
    ui: &mut Ui,
    st: &mut State,
    card: Rect,
    doc: &Document,
    ink: Color,
    fade: f32,
    leave: &mut Option<Leave>,
) -> Option<usize> {
    let top = card.min.y;
    // The drag of the header.
    let head = Rect::from_min_size(card.min, vec2(card.width(), HEADER));
    let r = ui.interact(ui.make_id("header drag"), head, Sense::Drag);
    st.held = r.held;
    if r.held {
        st.drag += r.delta.y;
        let now = if st.drag > CLOSE_DRAG {
            1
        } else if st.drag < -OPEN_DRAG {
            -1
        } else {
            0
        };
        if now != st.crossed {
            ui.ctx.haptic(Feel::Tick);
            st.crossed = now;
        }
    }
    if r.released && st.leaving.is_none() {
        *leave = match st.crossed {
            1 => Some(Leave::Close),
            -1 => Some(Leave::Open),
            _ => None,
        };
        st.crossed = 0;
    }
    // The handle.
    ui.painter().fill(
        Rect::from_center_size(vec2(card.center().x, top + 8.0 + 2.5), vec2(36.0, 5.0)),
        Corner::Capsule,
        ink.fade(0.2),
    );
    // The buttons: Close at the end, More before it, 38 points each.
    let b = 38.0;
    let y = top + 8.0 + 5.0 + 8.0;
    let close = Rect::from_min_size(vec2(card.max.x - 14.0 - b, y), Vec2::splat(b));
    let more = Rect::from_min_size(vec2(close.min.x - 8.0 - b, y), Vec2::splat(b));
    ui.in_rect("qp close", close, |ui| {
        if ui.add(Button::icon_only(Icon::Close).back_beat()).clicked() && st.leaving.is_none() {
            *leave = Some(Leave::Close);
        }
    });
    let mut picked = None;
    let ready = st.body.ready();
    let shown = ui.ctx.animate_bool(Id::new("quick preview more"), ready, Tuning::SNAP);
    let opacity = ui.opacity;
    ui.opacity = opacity * shown;
    if ready && shown > 0.004 {
        ui.in_rect("qp more", more, |ui| {
            let mut done = false;
            let m = MenuButton::new("").icon(Icon::Ellipsis).menu_width(230.0).show(ui, |ui| {
                for (i, (label, icon)) in
                    [("Share", Icon::Share), ("Save to Downloads", Icon::Download), ("Open with", Icon::Link)]
                        .iter()
                        .enumerate()
                {
                    if ui.add(MenuItem::new(label).icon(*icon)).clicked() {
                        picked = Some(i);
                        done = true;
                    }
                }
            });
            if done {
                ui.ctx.set_popup(m.id, false);
            }
        });
    }
    ui.opacity = opacity;
    // The title and what it is: they come in with what they name.
    let text_w = more.min.x - (card.min.x + 22.0) - 12.0;
    let (title, sub) = match &st.body {
        Body::Pages(_) => (doc.title(), subtitle(doc)),
        Body::Picture(p) if p.size.0 > 0 => {
            let ext = doc.name.rsplit_once('.').map_or(String::new(), |(_, e)| e.to_ascii_uppercase());
            (doc.title(), format!("{ext}  \u{b7}  {} \u{d7} {}  \u{b7}  {}", p.size.0, p.size.1, doc.size_label()))
        }
        Body::Markdown(_) => (doc.title(), format!("Markdown  \u{b7}  {}", doc.size_label())),
        Body::Map(m) => {
            let ideas = if m.ideas == 1 { "1 idea".to_string() } else { format!("{} ideas", m.ideas) };
            (doc.title(), format!("Mind map  \u{b7}  {ideas}  \u{b7}  {}", doc.size_label()))
        }
        _ => ("Quick Preview".to_string(), String::new()),
    };
    let t = ui.layout_text(&title, &Face::Outfit(600).at(15.0).truncate(text_w));
    let s = ui.layout_text(&sub, &TextStyle::new(11.5).truncate(text_w));
    let under = if sub.is_empty() { 0.0 } else { s.size.y };
    let ty = y + b * 0.5 - (t.size.y + under) * 0.5;
    ui.painter().text(vec2(card.min.x + 22.0, ty), &t, ink.fade(fade));
    if !sub.is_empty() {
        ui.painter().text(vec2(card.min.x + 22.0, ty + t.size.y), &s, ink.fade(0.65 * fade));
    }
    picked
}

fn spinner(ui: &mut Ui, card: Rect) {
    let r = Rect::from_center_size(card.center(), Vec2::splat(40.0));
    ui.in_rect("qp loading", r, |ui| {
        ui.spinner();
    });
}

/// A line of words centred under `y`, wrapped to `w`. Returns its foot.
fn centred(ui: &mut Ui, text: &str, style: TextStyle, x: f32, y: f32, w: f32, color: Color) -> f32 {
    let l = ui.layout_text(text, &style.wrap(w));
    ui.painter().text(vec2(x - l.size.x * 0.5, y), &l, color);
    y + l.size.y
}

/// A protected file: its password, asked for in the card. Returns it once
/// Unlock is pressed.
fn locked(ui: &mut Ui, st: &mut State, card: Rect, ink: Color, wrong: bool) -> Option<String> {
    let x = card.center().x;
    let w = (card.width() - 56.0).min(360.0);
    let top = card.center().y - 180.0;
    let bot = Rect::from_center_size(vec2(x, top + 48.0), Vec2::splat(96.0));
    let mood = if wrong { Mood::Sad } else { Mood::NeedsYou };
    mascot::show(ui, "qp locked bot", bot, "ghost", mood, false, None, ui.opacity);
    let y = centred(ui, "Enter password", Face::Outfit(700).at(20.0), x, bot.max.y + 16.0, w, ink);
    let (words, color) = if wrong {
        ("The password is incorrect.", Color::RED)
    } else {
        ("This PDF is locked. Type its password to look inside.", ink.fade(0.65))
    };
    let y = centred(ui, words, TextStyle::new(14.0), x, y + 6.0, w, color);
    let field = Rect::from_min_size(vec2(x - w * 0.5, y + 18.0), vec2(w, 48.0));
    let entered = ui.in_rect("qp password", field, |ui| {
        let r = ui.add(TextEdit::new(&mut st.password).password().hint("Password").width(w));
        r.focused && ui.ctx.input.take_key(Key::Enter)
    });
    let go = Rect::from_min_size(vec2(x - w * 0.5, field.max.y + 14.0), vec2(w, 50.0));
    let pressed = ui.in_rect("qp unlock", go, |ui| {
        ui.add(Button::new("Unlock").tinted(SKY).large().width(w)).clicked
    });
    ((entered || pressed) && !st.password.is_empty()).then(|| std::mem::take(&mut st.password))
}

/// Something went wrong: the reason, and Close.
fn failed(ui: &mut Ui, card: Rect, ink: Color, why: &str) -> bool {
    let x = card.center().x;
    let w = (card.width() - 56.0).min(360.0);
    let top = card.center().y - 140.0;
    let bot = Rect::from_center_size(vec2(x, top + 50.0), Vec2::splat(100.0));
    mascot::show(ui, "qp failed bot", bot, "puddle", Mood::Sad, false, None, ui.opacity);
    let y = centred(ui, "This one won\u{2019}t open", Face::Outfit(700).at(20.0), x, bot.max.y + 16.0, w, ink);
    let y = centred(ui, why, TextStyle::new(14.0), x, y + 6.0, w, ink.fade(0.65));
    let go = Rect::from_center_size(vec2(x, y + 18.0 + 25.0), vec2(140.0, 50.0));
    ui.in_rect("qp failed close", go, |ui| ui.add(Button::new("Close").large().width(140.0)).clicked)
}

/// The pages, the deck or the grid, scrolling under the header and the pill.
#[allow(clippy::too_many_arguments)]
fn content(
    ui: &mut Ui,
    st: &mut State,
    card: Rect,
    doc: &Document,
    data: &mut Data,
    real: Option<&DocInfo>,
    ink: Color,
    paper: Color,
) {
    let dark = ui.ctx.theme.dark;
    let page_paper = if dark { Color::rgb(0.118, 0.141, 0.165) } else { Color::WHITE };
    let body = Rect { min: card.min + vec2(12.0, 0.0), max: card.max - vec2(12.0, 0.0) };
    let id = doc.id;
    // A real file's pages come from the backend; the mock's are drawn here.
    let real = real.filter(|i| !i.pages.is_empty());
    let office = (real.is_none() && doc.kind != DocKind::Pdf && doc.kind != DocKind::Sheets)
        .then(|| data.office(id).cloned())
        .flatten();
    let doc = doc.clone();
    ui.in_rect("qp content", body, |ui| {
        ScrollArea::new().id("qp scroll").hide_bars().insets(HEADER, FOOT).show(ui, |ui| {
            ui.spacing = 10.0;
            let w = ui.available_width();
            if let Some(info) = real {
                let source = st.source.unwrap_or(id);
                st.pages.show(ui, data.backend.as_mut(), source, info, w, page_paper);
                return;
            }
            match (&office, doc.kind) {
                (Some(o), DocKind::Slides) => {
                    for (i, s) in o.slides.iter().enumerate() {
                        let r = ui.allocate(vec2(w, w / (16.0 / 9.0)));
                        if r.intersects(&ui.clip) {
                            ui.painter().shadow(r.translate(vec2(0.0, 3.0)), 12.0, 12.0, Color::black(0.2));
                            slides::paint(ui, r, s, i, o.slides.len(), dark, 12.0);
                        }
                    }
                }
                (Some(o), _) => {
                    // One long sheet of paper: headings in the serif, the rest in Jakarta.
                    let inner = w - 36.0;
                    let mut layouts = Vec::new();
                    for p in &o.paras {
                        let style = if p.style == crate::mock_office::ParaStyle::Heading {
                            Face::Serif.at(20.0)
                        } else {
                            Face::Jakarta(400).at(13.5)
                        };
                        layouts.push(ui.layout_text(&p.text, &style.wrap(inner)));
                    }
                    let total: f32 = layouts.iter().map(|l| l.size.y + 8.0).sum::<f32>() + 36.0;
                    let r = ui.allocate(vec2(w, total));
                    ui.painter().fill(r, 8.0, page_paper);
                    let mut y = r.min.y + 18.0;
                    for l in &layouts {
                        if y + l.size.y > ui.clip.min.y - 40.0 && y < ui.clip.max.y + 40.0 {
                            ui.painter().text(vec2(r.min.x + 18.0, y), l, ink);
                        }
                        y += l.size.y + 8.0;
                    }
                }
                (None, DocKind::Sheets) => grid(ui, w, page_paper, ink, paper),
                (None, _) => {
                    // A PDF's pages, drawn as the mock draws them: a title bar and lines of text.
                    for page in 0..doc.pages.max(1) {
                        let r = ui.allocate(vec2(w, w * 1.294));
                        if !r.intersects(&ui.clip) {
                            continue;
                        }
                        ui.painter().shadow(r.translate(vec2(0.0, 2.0)), 6.0, 10.0, Color::black(0.16));
                        ui.painter().fill(r, 6.0, page_paper);
                        let line = ink.fade(0.12);
                        ui.painter().fill(
                            Rect::from_min_size(r.min + vec2(w * 0.1, w * 0.1), vec2(w * 0.45, 12.0)),
                            3.0,
                            ink.fade(0.45),
                        );
                        let mut y = r.min.y + w * 0.1 + 34.0;
                        let mut k = page * 7 + 3;
                        while y < r.max.y - w * 0.1 {
                            k = k.wrapping_mul(1103515245).wrapping_add(12345);
                            let len = 0.55 + ((k >> 16) % 40) as f32 / 100.0;
                            ui.painter().fill(
                                Rect::from_min_size(vec2(r.min.x + w * 0.1, y), vec2((w * 0.8) * len, 6.0)),
                                3.0,
                                line,
                            );
                            y += 15.0;
                        }
                    }
                }
            }
        });
    });
}

/// A workbook's first sheet: letters over the columns, numbers down the rows.
fn grid(ui: &mut Ui, w: f32, cell_bg: Color, ink: Color, paper: Color) {
    let cols = 4usize;
    let cw = (w / cols as f32).floor();
    let (rows, rh) = (24usize, 34.0);
    let r = ui.allocate(vec2(w, rows as f32 * rh + 30.0));
    ui.painter().fill(r, 8.0, cell_bg);
    let line = ink.fade(0.1);
    for c in 0..cols {
        let l = ui.layout_text(
            &((b'A' + c as u8) as char).to_string(),
            &TextStyle::new(12.0).weight(Weight::Semibold),
        );
        ui.painter().text(
            vec2(r.min.x + c as f32 * cw + cw * 0.5 - l.size.x * 0.5, r.min.y + 7.0),
            &l,
            ink.fade(0.55),
        );
    }
    ui.painter().fill(Rect::from_min_size(r.min, vec2(w, 30.0)), 0.0, paper.fade(0.5));
    for row in 0..rows {
        let y = r.min.y + 30.0 + row as f32 * rh;
        ui.painter().fill(Rect::from_min_size(vec2(r.min.x, y), vec2(w, 1.0)), 0.0, line);
        for c in 0..cols {
            let text = if c == 0 {
                format!("Item {}", row + 1)
            } else {
                format!("{}", (row * 37 + c * 91) % 900 + 100)
            };
            let l = ui.layout_text(&text, &TextStyle::new(13.0));
            ui.painter().text(vec2(r.min.x + c as f32 * cw + 10.0, y + (rh - l.size.y) * 0.5), &l, ink);
        }
    }
    for c in 1..cols {
        ui.painter().fill(
            Rect::from_min_size(vec2(r.min.x + c as f32 * cw, r.min.y), vec2(1.0, r.height())),
            0.0,
            line,
        );
    }
}
