//! The scan's two screens after Files' Scan Documents on iOS 27. Review: the
//! page large on the system background (swipe for the next), the pages in a
//! strip under it, Back, the file's name (its menu renames it) and a tinted
//! Save at the top, and Retake, Crop, Filters and Delete in the shell's glass
//! at the foot. Crop: the photo with its four corners, a loupe on the one a
//! finger holds, Cancel and Done.

use rust_glass::input::Key;
use rust_glass::prelude::*;
use rust_glass::widgets::press::{TOUCH_SLOP, flat_press};

use super::sheet;
use super::*;
use crate::kit::doc_shell::{self as shell, Item, MenuOf, Metrics, Placement, Symbol, Top};
use crate::screens::photo_editor::{chrome, controls};
use crate::screens::viewer::icons::Glyph;

#[derive(Clone, Copy, PartialEq)]
enum Act {
    Back,
    Save,
    Retake,
    Crop,
    Filters,
    Delete,
}

/// What the review screen came to.
#[derive(Default)]
pub(super) struct Done {
    pub back: bool,
    pub save: bool,
}

/// Height of the strip of pages.
const STRIP: f32 = 76.0;

fn ground(dark: bool) -> Color {
    if dark { Color::BLACK } else { Color::hex(0xF2F2F7) }
}

pub(super) fn show(
    state: &mut State,
    ctx: &mut Context,
    area: Rect,
    ask: &mut Ask,
    named: bool,
    busy: bool,
) -> Done {
    let mut out = Done::default();
    let m = Metrics::new(ctx, area);
    let screen = ctx.screen;
    let dark = ctx.theme.dark;
    let has = !state.pages.is_empty();
    let (top_pad, _) = m.content_pads();
    let strip = Rect {
        min: vec2(screen.min.x, m.bottom_row().min.y - 12.0 - STRIP),
        max: vec2(screen.max.x, m.bottom_row().min.y - 12.0),
    };
    let page = Rect {
        min: vec2(screen.min.x + 20.0, screen.min.y + top_pad + 4.0),
        max: vec2(screen.max.x - 20.0, strip.min.y - 40.0),
    };
    // The strip is drawn in the ground's own layer. In a layer of its own it
    // vanished: a touch on the page (a swipe) raises the layer touched to the
    // top of its order, and the ground's fill then covered the strip.
    region(ctx, "scan ground", screen, |ui| {
        ui.painter().fill(screen, 0.0, ground(dark));
        page_view(state, ui, page);
        if has {
            let text = crate::i18n::trf("tools_page_of", &[&(state.current + 1), &state.pages.len()]);
            let l = ui.layout_text(&text, &TextStyle::new(13.0).weight(Weight::Medium));
            let at = vec2(screen.center().x, page.max.y + 18.0);
            let c = controls::ink(dark).fade(0.55);
            ui.painter().text(at - l.size * 0.5, &l, c);
        }
        pages_strip(state, ui, strip, ask);
    });

    // The bars.
    let title = if named && has {
        state.name.clone()
    } else if has {
        crate::i18n::trf("tools_page_of", &[&(state.current + 1), &state.pages.len()])
    } else {
        "Scan".to_string()
    };
    let items = [Item::new(Act::Back, crate::i18n::tr("common_back"), Symbol::Glyph(Glyph::BackBar), Placement::Leading)
        .back()];
    let top = Top {
        items: &items,
        title: &title,
        title_menu: (named && has).then_some(230.0),
        content: 1.0,
        sidebar: 0.0,
        mode: None,
        word: (has && !busy).then_some((Act::Save, "Save PDF")),
    };
    shell::tint_word(ctx);
    let mut rename = false;
    let hit = shell::top_bar(ctx, &m, 1.0, &top, &mut state.title, &mut |ui, of| {
        if !matches!(of, MenuOf::Title) {
            return false;
        }
        if ui.add(MenuItem::new("Rename").icon(Icon::Pencil)).clicked() {
            rename = true;
            return true;
        }
        false
    });
    ask.name |= rename;

    let foot = [
        Item::new(Act::Retake, "Retake", Symbol::Glyph(Glyph::Camera), Placement::BottomLeading).enabled(has),
        Item::new(Act::Crop, "Crop", Symbol::Glyph(Glyph::Crop), Placement::BottomLeading).enabled(has),
        Item::new(Act::Filters, "Filters", Symbol::Glyph(Glyph::Sliders), Placement::BottomLeading)
            .menu(220.0)
            .enabled(has),
        Item::new(Act::Delete, "Delete", Symbol::Icon(Icon::Trash), Placement::BottomTrailing).enabled(has),
    ];
    let mut look = None;
    let current = state.look;
    let bars = shell::bottom_bar_as(ctx, "scan foot", &m, 1.0, &foot, 0.0, 0.0, &mut |ui, _| {
        let mut close = false;
        for (i, name) in LOOKS.iter().enumerate() {
            if ui.add(MenuItem::new(crate::i18n::tt(name)).checked(i == current)).clicked() {
                look = Some(i);
                close = true;
            }
        }
        close
    });
    if let Some(i) = look {
        state.look = i;
        ctx.haptic(Feel::Tick);
        ctx.request_repaint();
    }
    match hit.or(bars.hit) {
        Some(Act::Back) if !busy => out.back = true,
        Some(Act::Save) => out.save = true,
        Some(Act::Retake) => ask.retake = true,
        Some(Act::Crop) => ask.crop = true,
        Some(Act::Delete) => ask.delete = true,
        _ => {}
    }
    // Asked after the bars, so an open menu takes Back first.
    if ctx.input.take_key(Key::Escape) && !busy {
        out.back = true;
    }
    out
}

/// The page as it will be saved; a sideways swipe turns to the next one. A
/// change of look, crop or page cross-fades.
fn page_view(state: &mut State, ui: &mut Ui, room: Rect) {
    let now_shown = state.pages.get(state.current).and_then(|page| match state.previews.get(&page.key(state.look)) {
        Some(&(img, ratio)) if ratio > 0.0 => Some(Shown::Made(img, ratio)),
        _ => page.image(state.look).map(|img| Shown::Photo(img, page.corners, page.ratio())),
    });
    if now_shown != state.shown_now {
        state.shown_before = state.shown_now;
        state.shown_now = now_shown;
        state.shown_at = ui.ctx.time;
    }
    let t = ((ui.ctx.time - state.shown_at) / FADE).clamp(0.0, 1.0) as f32;
    if t < 1.0 {
        ui.ctx.request_repaint();
    }
    let ease = t * t * (3.0 - 2.0 * t);
    let draw = |p: &mut rust_glass::Painter, shown: Shown, alpha: f32| match shown {
        Shown::Made(img, ratio) => {
            let w = room.width().min(room.height() * ratio);
            let r = Rect::from_center_size(room.center(), vec2(w, w / ratio));
            p.shadow(r.translate(vec2(0.0, 3.0)), 3.0, 14.0, Color::black(0.18 * alpha));
            p.image(r, 3.0, img, rust_glass::rect(0.0, 0.0, 1.0, 1.0), Color::WHITE.fade(alpha));
        }
        Shown::Photo(img, c, ratio) => {
            let r = page_rect(room, c, ratio);
            p.shadow(r.translate(vec2(0.0, 3.0)), 3.0, 14.0, Color::black(0.18 * alpha));
            p.image(r, 3.0, img, bounds(c), Color::WHITE.fade(alpha));
        }
    };
    let Some(page) = state.pages.get(state.current) else {
        let t = ui.layout_text("Take a photo of each page", &TextStyle::new(ui.ctx.theme.body_size));
        let c = controls::ink(ui.ctx.theme.dark).fade(0.55);
        ui.painter().text(room.center() - t.size * 0.5, &t, c);
        return;
    };
    let mut p = ui.painter();
    match state.shown_now {
        Some(now) => {
            if let Some(before) = state.shown_before.filter(|_| t < 1.0) {
                draw(&mut p, before, 1.0 - ease);
            }
            draw(&mut p, now, ease);
        }
        None => {
            // A page drawn from its seed (a desktop has no camera).
            let photo = page_rect(room, page.corners, page.ratio());
            p.shadow(photo.translate(vec2(0.0, 3.0)), 3.0, 14.0, Color::black(0.18));
            draw_page(&mut p, photo, page, state.look);
        }
    }
    let id = ui.make_id("scan swipe");
    let r = ui.interact(id, room, Sense::Drag);
    if r.pressed {
        state.swipe = r.pointer.map(|p| p.x);
    }
    if r.released
        && let (Some(from), Some(to)) = (state.swipe.take(), r.pointer.or(ui.ctx.input.pointer))
    {
        let dx = to.x - from;
        if dx.abs() > TOUCH_SLOP * 4.0 {
            let next = if dx < 0.0 { state.current + 1 } else { state.current.saturating_sub(1) };
            if next < state.pages.len() && next != state.current {
                state.current = next;
                ui.ctx.haptic(Feel::Tick);
                ui.ctx.request_repaint();
            }
        }
    }
}

/// The pages, then Add page and Scan from gallery.
fn pages_strip(state: &mut State, ui: &mut Ui, strip: Rect, ask: &mut Ask) {
    let n = state.pages.len() as f32;
    let content = n * 66.0 + 2.0 * 56.0;
    let lead = ((strip.width() - content) * 0.5).max(16.0);
    let mut picked = None;
    ui.in_rect("scan pages", strip, |ui| {
        ScrollArea::horizontal().id("scan pages").height(strip.height()).fade_sides(20.0, 20.0).hide_bars().show(
            ui,
            |ui| {
                ui.spacing = 10.0;
                ui.space(lead - 10.0);
                let accent = ui.ctx.theme.accent;
                for (i, page) in state.pages.iter().enumerate() {
                    let slot = ui.allocate(vec2(56.0, strip.height()));
                    let thumb = Rect::from_center_size(slot.center(), vec2(56.0, 72.0));
                    let id = ui.make_id(("scan thumb", page.id));
                    let r = ui.interact(id, thumb, Sense::Click);
                    ui.ctx.focusable(id);
                    if let Some(n) = ui.access(id, rust_glass::accessibility::Role::Button, thumb) {
                        n.label(crate::i18n::trf("tools_page_number", &[&(i + 1)])).selected(i == state.current);
                    }
                    let on = ui.ctx.animate_bool(id.with("on"), i == state.current, Tuning::SNAP).clamp(0.0, 1.0);
                    let mut p = ui.painter();
                    let mask = p.add_mask(thumb, 8.0, false, rust_glass::paint::Feather::default());
                    p.with_mask(mask, |p| {
                        p.fill(thumb, 0.0, Color::gray(0.55));
                        draw_page(p, page_rect(thumb, page.corners, page.ratio()), page, state.look);
                    });
                    p.stroke(thumb.shrink(1.0), 8.0, 2.5, accent.fade(on));
                    if r.clicked {
                        picked = Some(i);
                    }
                }
                let tile = |ui: &mut Ui, icon: Icon, label: &str| {
                    let slot = ui.allocate(vec2(46.0, strip.height()));
                    let area = Rect::from_center_size(slot.center(), Vec2::splat(46.0));
                    let id = ui.make_id(("scan tile", label));
                    let r = ui.interact(id, area, Sense::Click);
                    if let Some(n) = ui.access(id, rust_glass::accessibility::Role::Button, area) {
                        n.label(label);
                    }
                    ui.ctx.focusable(id);
                    let sink = flat_press(ui.ctx, &r);
                    if r.clicked {
                        ui.ctx.haptic(Feel::Tap);
                    }
                    let dark = ui.ctx.theme.dark;
                    let shown = area.scale_from_center(sink, sink);
                    ui.painter().fill(shown, Corner::Capsule, controls::fill(dark));
                    ui.painter().icon(shown.center(), 20.0 * sink, icon, controls::ink(dark));
                    r.clicked
                };
                if tile(ui, Icon::Plus, "Add page") {
                    ask.add = true;
                }
                if tile(ui, Icon::Photo, "Scan from gallery") {
                    ask.gallery = true;
                }
                ui.space(16.0);
            },
        );
    });
    if let Some(i) = picked {
        state.current = i;
    }
}

/// The box of the corners, as the part of the photo it covers.
fn bounds(c: [Vec2; 4]) -> Rect {
    let (x0, x1) = (c.iter().map(|c| c.x).fold(1.0, f32::min), c.iter().map(|c| c.x).fold(0.0, f32::max));
    let (y0, y1) = (c.iter().map(|c| c.y).fold(1.0, f32::min), c.iter().map(|c| c.y).fold(0.0, f32::max));
    rust_glass::rect(x0, y0, x1, y1)
}

/// The loupe's radius and how much it magnifies.
const LOUPE: f32 = 56.0;
const ZOOM: f32 = 2.5;

/// The crop of one page: the whole photo with a quad dragged by its corners.
pub(super) fn crop(state: &mut State, ctx: &mut Context, area: Rect) {
    let Some(index) = state.cropping else { return };
    // The Back key leaves the crop, not the screen.
    if ctx.input.take_key(Key::Escape) {
        state.pages[index].corners = state.before;
        state.cropping = None;
        return;
    }
    let m = Metrics::new(ctx, area);
    let screen = ctx.screen;
    let dark = ctx.theme.dark;
    let mut again = None;
    let mut corners = state.pages[index].corners;
    let seed = state.pages[index].seed;
    let ratio = state.pages[index].ratio();
    let detected = state.pages[index].detected;
    let whole = state.pages[index].image(state.look);
    let (top_pad, _) = m.content_pads();
    let chips_y = m.bottom_row().center().y;
    let panel = Rect {
        min: vec2(screen.min.x + 28.0, screen.min.y + top_pad + 16.0),
        max: vec2(screen.max.x - 28.0, m.bottom_row().min.y - 24.0),
    };
    region(ctx, "scan crop", screen, |ui| {
        ui.painter().fill(screen, 0.0, ground(dark));
        let w = panel.width().min(panel.height() * ratio);
        let photo = Rect::from_center_size(panel.center(), vec2(w, w / ratio));
        if let Some(img) = whole {
            ui.painter().image(photo, 4.0, img, rust_glass::rect(0.0, 0.0, 1.0, 1.0), Color::WHITE);
        } else {
            let mut p = ui.painter();
            p.fill(photo, 4.0, Color::hex(0x4A4F5C));
            let sheet_rect = Rect {
                min: photo.min + vec2(SHEET[0].x * photo.width(), SHEET[0].y * photo.height()),
                max: photo.min + vec2(SHEET[2].x * photo.width(), SHEET[2].y * photo.height()),
            };
            sheet(&mut p, sheet_rect, seed, 0);
        }
        let at = |c: Vec2| photo.min + vec2(c.x * photo.width(), c.y * photo.height());
        // The finger takes the nearest corner within reach.
        let id = ui.make_id("scan crop touch");
        let r = ui.interact(id, photo.expand(24.0), Sense::Drag);
        if r.pressed
            && let Some(pt) = r.pointer
        {
            let near = (0..4)
                .map(|i| (i, (at(corners[i]) - pt).length()))
                .filter(|(_, d)| *d < 48.0)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            state.held = near.map(|(i, _)| i);
            state.last = pt;
            if state.held.is_some() {
                ui.ctx.haptic(Feel::Tick);
            }
        }
        if r.held
            && let (Some(i), Some(pt)) = (state.held, r.pointer)
        {
            let d = pt - state.last;
            let d = vec2(d.x / photo.width(), d.y / photo.height());
            let mut next = corners;
            next[i] = vec2((next[i].x + d.x).clamp(0.0, 1.0), (next[i].y + d.y).clamp(0.0, 1.0));
            if convex(&next) {
                corners = next;
            }
            state.last = pt;
        }
        if !r.held {
            state.held = None;
        }
        // Dim what is cut away, outline what stays, handles on the corners.
        let quad = [at(corners[0]), at(corners[1]), at(corners[2]), at(corners[3])];
        let accent = ui.ctx.theme.accent;
        let ppp = ui.ctx.pixels_per_point;
        let mut p = ui.painter();
        let dim = Color::black(0.5);
        // In bands whole device pixels tall, so the bands meet without a seam.
        let step = 4.0 / ppp;
        let mut y = photo.min.y;
        let first = (photo.min.y * ppp).ceil() / ppp;
        if first > y {
            p.fill(Rect { min: vec2(photo.min.x, y), max: vec2(photo.max.x, first) }, 0.0, dim);
            y = first;
        }
        while y < photo.max.y {
            let band = step.min(photo.max.y - y);
            match span(&quad, y + band * 0.5) {
                Some((lo, hi)) => {
                    let (lo, hi) = (lo.clamp(photo.min.x, photo.max.x), hi.clamp(photo.min.x, photo.max.x));
                    p.fill(Rect { min: vec2(photo.min.x, y), max: vec2(lo, y + band) }, 0.0, dim);
                    p.fill(Rect { min: vec2(hi, y), max: vec2(photo.max.x, y + band) }, 0.0, dim);
                }
                None => p.fill(Rect { min: vec2(photo.min.x, y), max: vec2(photo.max.x, y + band) }, 0.0, dim),
            }
            y += band;
        }
        for i in 0..4 {
            p.line(quad[i], quad[(i + 1) % 4], 2.0, accent);
        }
        for (i, c) in quad.iter().enumerate() {
            let h = Rect::from_center_size(*c, Vec2::splat(22.0));
            let held = state.held == Some(i);
            p.fill(h, Corner::Capsule, if held { accent } else { Color::WHITE });
            p.stroke(h, Corner::Capsule, 2.5, accent);
        }
        // The held corner, magnified, on the other side of the finger.
        if let (Some(i), Some(img)) = (state.held, whole) {
            let c = corners[i];
            let x = if c.x < 0.5 { screen.max.x - 20.0 - LOUPE } else { screen.min.x + 20.0 + LOUPE };
            let lens = Rect::from_center_size(vec2(x, panel.min.y + LOUPE), Vec2::splat(LOUPE * 2.0));
            let half = vec2(LOUPE / ZOOM / photo.width(), LOUPE / ZOOM / photo.height());
            let uv = Rect { min: c - half, max: c + half };
            p.shadow(lens.translate(vec2(0.0, 3.0)), LOUPE, 14.0, Color::black(0.3));
            p.image(lens, Corner::Capsule, img, uv, Color::WHITE);
            p.stroke(lens, Corner::Capsule, 2.0, Color::WHITE);
            let mid = lens.center();
            p.line(mid - vec2(10.0, 0.0), mid + vec2(10.0, 0.0), 1.5, accent);
            p.line(mid - vec2(0.0, 10.0), mid + vec2(0.0, 10.0), 1.5, accent);
        }
        // Auto-detect (only when the edges were found) and No crop.
        let auto_w = controls::chip_width(ui, "Auto-detect", false);
        let none_w = controls::chip_width(ui, "No crop", false);
        let total = none_w + if detected.is_some() { auto_w + 10.0 } else { 0.0 };
        let mut x = screen.center().x - total * 0.5;
        if let Some(q) = detected {
            let at = Rect::from_min_size(vec2(x, chips_y - controls::CHIP * 0.5), vec2(auto_w, controls::CHIP));
            if controls::chip(ui, at, "Auto-detect", None, false).clicked {
                again = Some(q);
            }
            x += auto_w + 10.0;
        }
        let at = Rect::from_min_size(vec2(x, chips_y - controls::CHIP * 0.5), vec2(none_w, controls::CHIP));
        if controls::chip(ui, at, "No crop", None, false).clicked {
            again = Some(WHOLE);
        }
    });
    state.pages[index].corners = again.unwrap_or(corners);

    // Cancel and Done, and what this is.
    let id = Id::new("scan crop top");
    let layer = ctx.layer(id, Order::Bar);
    let mut ui = Ui::new(ctx, layer, id, m.top_row());
    let style = TextStyle::new(17.0).weight(Weight::Semibold);
    let (cancel, done) = (crate::i18n::tr("common_cancel"), crate::i18n::tr("common_done"));
    let cw = ui.layout_text(cancel, &style).size.x + 32.0;
    let dw = ui.layout_text(done, &style).size.x + 36.0;
    let cancel_at = Rect::from_min_size(vec2(screen.min.x + m.side, m.top), vec2(cw, shell::BUTTON));
    let done_at = Rect::from_min_size(vec2(screen.max.x - m.side - dw, m.top), vec2(dw, shell::BUTTON));
    let title = ui.layout_text("Crop", &style);
    let ink = controls::ink(dark);
    ui.painter().text(vec2(screen.center().x, m.top + shell::BUTTON * 0.5) - title.size * 0.5, &title, ink);
    if chrome::word(&mut ui, cancel_at, cancel, None, None) {
        state.pages[index].corners = state.before;
        state.cropping = None;
    }
    let accent = ui.ctx.theme.accent;
    if chrome::word(&mut ui, done_at, done, Some(accent), None) {
        state.cropping = None;
    }
}
