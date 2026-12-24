//! The card's other states: a picture, a mind map, a locked file and a file
//! that would not open. They follow QuickPreview.kt: the picture pinches from
//! 1 to 6 times, pans while zoomed and double taps between 1 and 2.5; the map
//! pans, pinches from 0.5 to 5 times and double taps back to fitted; a locked
//! file asks for its password in the card (a ghost that needs you, sad when
//! it was wrong); a failed one shows a puddle, the reason and Close.
//!
//! What a file is comes from its name, as the rest of the preview's stand-in
//! content does (`mock`): a picture by its extension, a map by `.mm` and the
//! like, a locked one by "locked" or "protected" in its name, a broken one by
//! "corrupt" or "broken". The password of a stand-in is `1234`.

use rust_glass::input::Key;
use rust_glass::prelude::*;

use super::{HEADER, SKY};
use crate::kit::fonts::Face;
use crate::kit::mascot::{self, Mood};
use crate::mock::{Data, Document, MapNode, MindMap};

/// What the card shows of a file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    /// Pages, a deck or a grid.
    #[default]
    Ready,
    Picture,
    Map,
    Password,
    Failed,
}

/// The password a stand-in locked file opens with.
pub const PASSWORD: &str = "1234";

/// Room for the Edit pill under a picture or a map.
const PILL_ROOM: f32 = 84.0;

/// Which state a file shows, by its name; `unlocked` once its password was given.
pub fn view_of(doc: &Document, unlocked: bool) -> View {
    let name = doc.name.to_ascii_lowercase();
    let ext = name.rsplit_once('.').map_or("", |(_, e)| e);
    if ["corrupt", "broken", "damaged"].iter().any(|w| name.contains(w)) {
        View::Failed
    } else if !unlocked && ["locked", "protected", "encrypted"].iter().any(|w| name.contains(w)) {
        View::Password
    } else {
        match ext {
            "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "heic" => View::Picture,
            "mm" | "mindmap" | "xmind" | "opml" => View::Map,
            _ => View::Ready,
        }
    }
}

/// Why a broken file did not open.
pub fn failure() -> &'static str {
    "This file is damaged, so it cannot be read."
}

/// The pinch, the pan and the double tap of a picture or a map.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub zoom: f32,
    pub pan: Vec2,
    /// Where a double tap is taking the view.
    goal: Option<(f32, Vec2)>,
}

impl Default for Look {
    fn default() -> Self {
        Self { zoom: 1.0, pan: Vec2::ZERO, goal: None }
    }
}

impl Look {
    /// Reads this frame's fingers over `body`. `range` is the zoom's reach;
    /// `tap_zoom` is where a double tap goes from fitted (a second tap comes
    /// back), `None` for a double tap that only fits again; `extent` is the
    /// size of what is shown at zoom 1, which keeps the pan inside it (none
    /// for a map, which pans anywhere).
    pub fn run(
        &mut self,
        ui: &mut Ui,
        id: Id,
        body: Rect,
        range: (f32, f32),
        tap_zoom: Option<f32>,
        extent: Option<Vec2>,
    ) {
        let r = ui.interact(id, body, Sense::Drag);
        let pinch = ui.pinch(id.with("pinch"), body);
        let centre = body.center();
        if let Some(p) = pinch {
            self.goal = None;
            let z = (self.zoom * p.scale_delta).clamp(range.0, range.1);
            let k = z / self.zoom;
            let rel = p.center - centre;
            self.pan = rel + p.pan_delta + (self.pan - rel) * k;
            self.zoom = z;
            ui.ctx.request_repaint();
        } else if r.held && !ui.ctx.pinching() && (extent.is_none() || self.zoom > 1.01) && r.delta != Vec2::ZERO {
            self.goal = None;
            self.pan += r.delta;
            ui.ctx.request_repaint();
        }
        if r.double_clicked {
            let to = match tap_zoom {
                Some(t) if self.zoom <= 1.05 => t,
                _ => 1.0,
            };
            self.goal = Some((to.clamp(range.0, range.1), Vec2::ZERO));
            if tap_zoom.is_some() {
                ui.ctx.haptic(Feel::Tap);
            }
        }
        // A double tap glides there.
        if let Some((gz, gp)) = self.goal {
            let a = if ui.ctx.theme.reduce_motion { 1.0 } else { 1.0 - (-ui.ctx.dt * 14.0).exp() };
            self.zoom += (gz - self.zoom) * a;
            self.pan += (gp - self.pan) * a;
            if (gz - self.zoom).abs() < 0.002 && (gp - self.pan).length() < 0.3 {
                self.zoom = gz;
                self.pan = gp;
                self.goal = None;
            } else {
                ui.ctx.request_repaint();
            }
        }
        if let Some(size) = extent {
            if self.zoom <= 1.01 && self.goal.is_none() {
                self.pan = Vec2::ZERO;
            } else {
                let lim = size * ((self.zoom - 1.0).max(0.0) * 0.5);
                self.pan = vec2(self.pan.x.clamp(-lim.x, lim.x), self.pan.y.clamp(-lim.y, lim.y));
            }
        }
    }
}

/// The room a picture or a map has: under the header, over the Edit pill.
fn room(card: Rect, side: f32) -> Rect {
    Rect { min: card.min + vec2(side, HEADER), max: card.max - vec2(side, PILL_ROOM) }
}

// ---------------------------------------------------------------- picture

/// The picture, fitted in its room with its corners rounded. A stand-in
/// sunset in the shape of a photo until the file's own pixels are handed over.
pub fn picture(ui: &mut Ui, look: &mut Look, card: Rect) {
    let body = room(card, 14.0);
    let (aw, ah) = (4.0, 3.0);
    let fit = (body.width() / aw).min(body.height() / ah);
    let size = vec2(aw * fit, ah * fit);
    look.run(ui, Id::new("qp picture"), body, (1.0, 6.0), Some(2.5), Some(size));
    let base = Rect::from_center_size(body.center(), size);
    let shown = base.scale_from_center(look.zoom, look.zoom).translate(look.pan);
    let saved = ui.clip;
    ui.clip = body;
    let radius = 22.0 * look.zoom;
    {
    let mut p = ui.painter();
    p.gradient(
        shown,
        Corner::Radius(radius),
        Color::rgb(0.99, 0.74, 0.42),
        Color::rgb(0.36, 0.26, 0.58),
        vec2(0.3, 1.0),
    );
    let w = shown.width();
    let sun = Rect::from_center_size(shown.min + vec2(w * 0.68, shown.height() * 0.38), Vec2::splat(w * 0.2));
    p.fill(sun, Corner::Capsule, Color::WHITE.fade(0.85));
    for (cx, cy, d, a) in [(0.22, 0.62, 0.34, 0.18), (0.5, 0.78, 0.5, 0.22), (0.85, 0.7, 0.3, 0.16)] {
        let c = Rect::from_center_size(
            shown.min + vec2(w * cx, shown.height() * cy),
            Vec2::splat(w * d),
        );
        p.fill(c, Corner::Capsule, Color::rgb(0.2, 0.12, 0.36).fade(a));
    }
    }
    ui.clip = saved;
}

// ---------------------------------------------------------------- map

/// An idea of the map, placed in map units.
#[derive(Clone, Debug)]
pub struct Placed {
    /// The idea's place in the map's list.
    pub index: usize,
    pub rect: Rect,
    pub parent: Option<usize>,
    pub depth: u32,
    pub colour: u32,
    pub right: bool,
}

const REACH: f32 = 44.0;
const GAP: f32 = 8.0;

struct Lay<'a> {
    kids: &'a [Vec<usize>],
    size: &'a [Vec2],
    rects: Vec<Rect>,
    depth: Vec<u32>,
    done: Vec<usize>,
}

impl Lay<'_> {
    /// Places idea `i` and what hangs from it, the leaves one under another
    /// from `cursor`; returns the middle of the idea.
    fn place(&mut self, i: usize, depth: u32, right: bool, edge: f32, cursor: &mut f32) -> f32 {
        let s = self.size[i];
        let min_x = if right { edge + REACH } else { edge - REACH - s.x };
        let own_edge = if right { min_x + s.x } else { min_x };
        self.depth[i] = depth;
        self.done.push(i);
        let kids = self.kids[i].clone();
        let mid = if kids.is_empty() {
            let y = *cursor + s.y * 0.5;
            *cursor += s.y + GAP;
            y
        } else {
            let ys: Vec<f32> = kids.iter().map(|&k| self.place(k, depth + 1, right, own_edge, cursor)).collect();
            (ys[0] + ys[ys.len() - 1]) * 0.5
        };
        self.rects[i] = Rect::from_min_size(vec2(min_x, mid - s.y * 0.5), s);
        mid
    }
}

/// Places every idea: the first at the middle, its children to the right or
/// the left by their side, each side centred on the first. `size` is the
/// size of each idea's box.
pub fn lay_out(nodes: &[MapNode], size: &[Vec2]) -> Vec<Placed> {
    let n = nodes.len();
    if n == 0 {
        return Vec::new();
    }
    let mut kids = vec![Vec::new(); n];
    for (i, nd) in nodes.iter().enumerate().skip(1) {
        if let Some(p) = nd.parent.filter(|&p| p < n && p != i) {
            kids[p].push(i);
        }
    }
    let mut lay = Lay {
        kids: &kids,
        size,
        rects: vec![Rect::from_min_size(Vec2::ZERO, Vec2::ZERO); n],
        depth: vec![u32::MAX; n],
        done: Vec::new(),
    };
    let root = Rect::from_center_size(Vec2::ZERO, size[0]);
    lay.rects[0] = root;
    lay.depth[0] = 0;
    let mut right_of = vec![true; n];
    for right in [true, false] {
        let mut cursor = 0.0;
        let first = lay.done.len();
        let edge = if right { root.max.x } else { root.min.x };
        for &k in &kids[0] {
            if (nodes[k].side >= 0) == right {
                lay.place(k, 1, right, edge, &mut cursor);
            }
        }
        // This side, centred on the first idea.
        let shift = -(cursor - GAP).max(0.0) * 0.5;
        for &i in &lay.done[first..] {
            lay.rects[i] = lay.rects[i].translate(vec2(0.0, shift));
            right_of[i] = right;
        }
    }
    (0..n)
        .filter(|&i| lay.depth[i] != u32::MAX)
        .map(|i| Placed {
            index: i,
            rect: lay.rects[i],
            parent: if i == 0 { None } else { nodes[i].parent },
            depth: lay.depth[i],
            colour: nodes[i].color,
            right: right_of[i],
        })
        .collect()
}

/// The map the card draws for a file: the one of the file's title, the first
/// one there is, or a small one made of the file's name.
fn map_for(doc: &Document, data: &Data) -> MindMap {
    let title = doc.title();
    if let Some(m) = data.maps.iter().find(|m| m.title.eq_ignore_ascii_case(&title)).or(data.maps.first()) {
        return m.clone();
    }
    let node = |text: &str, parent: Option<usize>, side: i8, color: u32| MapNode {
        text: text.to_string(),
        parent,
        side,
        color,
    };
    MindMap {
        id: crate::mock::MapId(0),
        title: title.clone(),
        nodes: vec![
            node(&title, None, 1, 0x0A84FF),
            node("Ideas", Some(0), 1, 0x30D158),
            node("Notes", Some(0), 1, 0xFF9F0A),
            node("Next steps", Some(0), -1, 0xBF5AF2),
        ],
        updated: crate::mock::Stamp::now(),
        pinned: false,
    }
}

/// The idea's colour, the sky when it has none.
fn tone(c: u32) -> Color {
    if c == 0 { SKY } else { Color::hex(c) }
}

/// A mind map, fitted under the header on its dotted paper. Pinch to look
/// closer, drag to move about, double tap to fit again.
pub fn map(ui: &mut Ui, look: &mut Look, card: Rect, doc: &Document, data: &Data, ink: Color) {
    let body = room(card, 0.0);
    look.run(ui, Id::new("qp map"), body, (0.5, 5.0), None, None);
    let mm = map_for(doc, data);
    let style = |depth: u32, k: f32| match depth {
        0 => Face::Outfit(700).at(17.0 * k),
        1 => Face::Outfit(600).at(14.0 * k),
        _ => Face::Jakarta(500).at(12.5 * k),
    };
    // Each idea's box from its words.
    let mut depths = vec![2u32; mm.nodes.len()];
    for (i, nd) in mm.nodes.iter().enumerate() {
        depths[i] = match (i, nd.parent) {
            (0, _) => 0,
            (_, Some(0)) => 1,
            _ => 2,
        };
    }
    let size: Vec<Vec2> = mm
        .nodes
        .iter()
        .zip(&depths)
        .map(|(nd, &d)| {
            let l = ui.layout_text(&nd.text, &style(d, 1.0).truncate(190.0));
            let pad = match d {
                0 => vec2(40.0, 26.0),
                1 => vec2(28.0, 18.0),
                _ => vec2(22.0, 14.0),
            };
            (l.size + pad).max(vec2(48.0, 0.0))
        })
        .collect();
    let placed = lay_out(&mm.nodes, &size);
    if placed.is_empty() {
        return;
    }
    let mut bounds = Rect::NOTHING;
    for p in &placed {
        bounds = bounds.union(p.rect);
    }
    let fit = (body.width() * 0.92 / bounds.width().max(1.0))
        .min(body.height() * 0.92 / bounds.height().max(1.0))
        .min(1.2);
    let k = fit * look.zoom;
    let origin = body.center() + look.pan - bounds.center() * k;
    let to = |v: Vec2| origin + v * k;

    let saved = ui.clip;
    ui.clip = body;
    // The dotted paper.
    {
        let mut step = 26.0 * k;
        while step < 14.0 {
            step *= 2.0;
        }
        let dot = ink.fade(0.16);
        let x0 = body.min.x + (origin.x - body.min.x).rem_euclid(step);
        let y0 = body.min.y + (origin.y - body.min.y).rem_euclid(step);
        let mut p = ui.painter();
        let mut y = y0;
        while y < body.max.y {
            let mut x = x0;
            while x < body.max.x {
                p.fill(Rect::from_center_size(vec2(x, y), Vec2::splat(2.4)), Corner::Capsule, dot);
                x += step;
            }
            y += step;
        }
    }
    let rect_of = |i: usize| placed.iter().find(|q| q.index == i).map(|q| q.rect);
    {
        let mut p = ui.painter();
        for pl in &placed {
            let Some(parent) = pl.parent.and_then(rect_of) else { continue };
            let side = if pl.right { 1.0 } else { -1.0 };
            let sx = if pl.depth == 1 {
                parent.center().x + side * 0.3 * parent.width()
            } else if pl.right {
                parent.max.x
            } else {
                parent.min.x
            };
            let ex = if pl.right { pl.rect.min.x } else { pl.rect.max.x };
            let (a, b) = (to(vec2(sx, parent.center().y)), to(vec2(ex, pl.rect.center().y)));
            let (w0, w1) = match pl.depth {
                1 => (7.0, 3.0),
                2 => (3.6, 2.0),
                _ => (2.6, 1.5),
            };
            let mid = (a.x + b.x) * 0.5;
            let steps = 14;
            let mut prev = a;
            for s in 1..=steps {
                let t = s as f32 / steps as f32;
                let u = 1.0 - t;
                let c = vec2(
                    u * u * u * a.x + 3.0 * u * u * t * mid + 3.0 * u * t * t * mid + t * t * t * b.x,
                    u * u * u * a.y + 3.0 * u * u * t * a.y + 3.0 * u * t * t * b.y + t * t * t * b.y,
                );
                p.line(prev, c, ((w0 + (w1 - w0) * t) * k).max(1.0), tone(pl.colour).fade(0.85));
                prev = c;
            }
        }
    }
    for pl in &placed {
        let r = Rect { min: to(pl.rect.min), max: to(pl.rect.max) };
        if !r.intersects(&body) {
            continue;
        }
        let c = tone(pl.colour);
        let corner = Corner::Radius((r.height() * 0.5).min(26.0 * k));
        let text = &mm.nodes[pl.index].text;
        let scaled = style(pl.depth, k);
        let ink_on = if pl.depth == 0 { if c.luma() > 0.62 { Color::gray(0.1) } else { Color::WHITE } } else { ink };
        if pl.depth == 0 {
            ui.painter().fill(r, corner, c);
        } else {
            ui.painter().fill(r, corner, c.fade(0.2));
            ui.painter().stroke(r, corner, (1.5 * k).max(1.0), c.fade(0.75));
        }
        let l = ui.layout_text(text, &scaled.truncate((r.width() - 12.0 * k).max(8.0)));
        ui.painter().text(r.center() - l.size * 0.5, &l, ink_on);
    }
    ui.clip = saved;
}

// ---------------------------------------------------------------- locked, failed

/// Draws `text` centred at `cx` in `width`, from `y`; returns its height.
fn centred(ui: &mut Ui, text: &str, style: TextStyle, cx: f32, y: f32, width: f32, color: Color) -> f32 {
    let l = ui.layout_text(text, &style.wrap(width).align(TextAlign::Center));
    ui.painter().text(vec2(cx - width * 0.5, y), &l, color);
    l.size.y
}

/// A locked file: its password, asked for right in the card. Returns true
/// when the right one was given.
pub fn password(ui: &mut Ui, pw: &mut String, wrong: &mut bool, card: Rect, ink: Color) -> bool {
    let cx = card.center().x;
    let w = card.width() - 56.0;
    let mut y = (card.center().y - 170.0).max(card.min.y + HEADER);
    let mood = if *wrong { Mood::Sad } else { Mood::NeedsYou };
    mascot::show(ui, "qp ghost", Rect::from_center_size(vec2(cx, y + 48.0), Vec2::splat(96.0)), "ghost", mood, false, None, 1.0);
    y += 96.0 + 16.0;
    y += centred(ui, "Enter the password", Face::Outfit(600).at(20.0), cx, y, w, ink) + 6.0;
    let (msg, tint) = if *wrong {
        ("Wrong password. Try again.", Color::RED)
    } else {
        ("This file is locked. Type its password to look inside.", ink.fade(0.65))
    };
    y += centred(ui, msg, TextStyle::new(14.0), cx, y, w, tint) + 18.0;
    let field = Rect::from_min_size(vec2(cx - w * 0.5, y), vec2(w, ui.ctx.theme.control_height));
    let mut focused = false;
    let before = pw.len();
    ui.in_rect("qp password", field, |ui| {
        focused = ui.add(TextEdit::new(pw).hint("Password").password().width(w)).focused;
    });
    if pw.len() != before {
        *wrong = false;
    }
    let pill = Rect::from_min_size(vec2(cx - w * 0.5, field.max.y + 14.0), vec2(w, 50.0));
    let mut go = focused && ui.ctx.input.take_key(Key::Enter);
    ui.in_rect("qp unlock", pill, |ui| {
        if ui.add(Button::new("Unlock").tinted(SKY).large()).clicked() {
            go = true;
        }
    });
    if go && !pw.is_empty() {
        if pw.as_str() == PASSWORD {
            ui.ctx.haptic(Feel::Confirm);
            return true;
        }
        *wrong = true;
        ui.ctx.haptic(Feel::Reject);
    }
    false
}

/// Something went wrong: a sad puddle, the reason and Close. Returns true
/// when Close is pressed.
pub fn failed(ui: &mut Ui, card: Rect, ink: Color) -> bool {
    let cx = card.center().x;
    let w = card.width() - 56.0;
    let mut y = (card.center().y - 130.0).max(card.min.y + HEADER);
    mascot::show(ui, "qp puddle", Rect::from_center_size(vec2(cx, y + 50.0), Vec2::splat(100.0)), "puddle", Mood::Sad, false, None, 1.0);
    y += 100.0 + 16.0;
    y += centred(ui, "Could not open this file", Face::Outfit(600).at(20.0), cx, y, w, ink) + 6.0;
    y += centred(ui, failure(), TextStyle::new(14.0), cx, y, w, ink.fade(0.65)) + 18.0;
    let pill = Rect::from_center_size(vec2(cx, y + 25.0), vec2(150.0, 50.0));
    let mut close = false;
    ui.in_rect("qp failed close", pill, |ui| {
        close = ui.add(Button::new("Close").large()).clicked();
    });
    close
}
