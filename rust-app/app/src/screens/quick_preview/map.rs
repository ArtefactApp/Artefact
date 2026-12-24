//! A mind map in the card: the centre, its ideas to both sides, drawn fitted
//! under the header. Pinch to look closer, drag about, double tap to fit.

use std::rc::Rc;

use rust_glass::prelude::*;
use rust_glass::text::TextLayout;

use super::opml::Idea;
use super::zoom::{self, Zoom};
use crate::kit::fonts::Face;

const COLOURS: [Color; 8] = [
    Color::BLUE,
    Color::PINK,
    Color::TEAL,
    Color::ORANGE,
    Color::INDIGO,
    Color::YELLOW,
    Color::RED,
    Color::GREEN,
];
const PAD: Vec2 = Vec2 { x: 12.0, y: 7.0 };
const GAP: Vec2 = Vec2 { x: 34.0, y: 10.0 };

struct Node {
    rect: Rect,
    parent: Option<usize>,
    colour: Color,
    depth: usize,
    text: Rc<TextLayout>,
}

/// The boxes of a map, the centre first, around the origin.
#[derive(Default)]
pub struct Map {
    nodes: Vec<Node>,
    bounds: Rect,
    pub ideas: usize,
    pub zoom: Zoom,
}

struct Sized {
    text: Rc<TextLayout>,
    size: Vec2,
    /// The room it needs with all under it.
    tall: f32,
    kids: Vec<Sized>,
}

fn measure(ui: &mut Ui, idea: &Idea, depth: usize) -> Sized {
    let style = match depth {
        0 => Face::Outfit(700).at(17.0),
        1 => Face::Outfit(600).at(14.0),
        _ => Face::Outfit(400).at(13.0),
    };
    let text = ui.layout_text(&idea.text, &style.wrap(150.0));
    let size = vec2(text.size.x + PAD.x * 2.0, text.size.y + PAD.y * 2.0);
    let kids: Vec<Sized> = idea.kids.iter().map(|k| measure(ui, k, depth + 1)).collect();
    let under: f32 = kids.iter().map(|k| k.tall + GAP.y).sum::<f32>() - GAP.y;
    Sized { text, size, tall: under.max(size.y), kids }
}

fn place(out: &mut Vec<Node>, s: Sized, parent: usize, side: f32, top: f32, depth: usize, colour: Color) {
    let from = out[parent].rect;
    let x = if side > 0.0 { from.max.x + GAP.x } else { from.min.x - GAP.x - s.size.x };
    let rect = Rect::from_min_size(vec2(x, top + (s.tall - s.size.y) * 0.5), s.size);
    let at = out.len();
    out.push(Node { rect, parent: Some(parent), colour, depth, text: s.text });
    let under: f32 = s.kids.iter().map(|k| k.tall + GAP.y).sum::<f32>() - GAP.y;
    let mut y = top + (s.tall - under.max(0.0)) * 0.5;
    for kid in s.kids {
        let tall = kid.tall;
        place(out, kid, at, side, y, depth + 1, colour);
        y += tall + GAP.y;
    }
}

impl Map {
    pub fn new(ui: &mut Ui, root: &Idea) -> Self {
        let sized = measure(ui, root, 0);
        let mut nodes = vec![Node {
            rect: Rect::from_center_size(Vec2::ZERO, sized.size),
            parent: None,
            colour: Color::BLUE,
            depth: 0,
            text: sized.text,
        }];
        // The first half to the right, the rest to the left, as the editor lays them.
        let right = sized.kids.len().div_ceil(2);
        let mut kids = sized.kids.into_iter();
        for (side, group) in [(1.0, kids.by_ref().take(right).collect::<Vec<_>>()), (-1.0, kids.collect())] {
            let tall: f32 = group.iter().map(|k| k.tall + GAP.y).sum::<f32>() - GAP.y;
            let mut y = -tall * 0.5;
            for (i, kid) in group.into_iter().enumerate() {
                let n = if side > 0.0 { i } else { right + i };
                let h = kid.tall;
                place(&mut nodes, kid, 0, side, y, 1, COLOURS[n % COLOURS.len()]);
                y += h + GAP.y;
            }
        }
        let bounds = nodes.iter().skip(1).fold(nodes[0].rect, |b, n| b.union(n.rect));
        Self { nodes, bounds, ideas: root.count(), zoom: Zoom::default() }
    }

    pub fn show(&mut self, ui: &mut Ui, body: Rect, ink: Color) {
        self.zoom.input(ui, "qp map", body, zoom::MAP);
        let b = self.bounds;
        let fit = (body.width() * 0.92 / b.width().max(1.0))
            .min(body.height() * 0.92 / b.height().max(1.0))
            .min(1.2);
        let k = fit * self.zoom.scale;
        let origin = body.center() + self.zoom.pan - b.center() * k;
        let to = |p: Vec2| origin + p * k;
        let dark = ui.ctx.theme.dark;
        let card = if dark { Color::gray(0.16) } else { Color::WHITE };
        let mut p = ui.painter();
        p.clip = Rect { min: p.clip.min.max(body.min), max: p.clip.max.min(body.max) };
        for node in &self.nodes {
            let Some(parent) = node.parent.map(|i| &self.nodes[i]) else { continue };
            let right = node.rect.center().x > parent.rect.center().x;
            let (a, z) = if right {
                (vec2(parent.rect.max.x, parent.rect.center().y), vec2(node.rect.min.x, node.rect.center().y))
            } else {
                (vec2(parent.rect.min.x, parent.rect.center().y), vec2(node.rect.max.x, node.rect.center().y))
            };
            // A soft S from the parent to the idea.
            let mid = (a.x + z.x) * 0.5;
            let at = |t: f32| {
                let u = 1.0 - t;
                let (c0, c1) = (vec2(mid, a.y), vec2(mid, z.y));
                a * (u * u * u) + c0 * (3.0 * u * u * t) + c1 * (3.0 * u * t * t) + z * (t * t * t)
            };
            let width = (if node.depth == 1 { 3.0 } else { 2.0 } * k).max(1.0);
            let mut last = to(a);
            for i in 1..=12 {
                let next = to(at(i as f32 / 12.0));
                p.line(last, next, width, node.colour);
                last = next;
            }
        }
        for node in &self.nodes {
            let r = Rect { min: to(node.rect.min), max: to(node.rect.max) };
            if !r.intersects(&body) {
                continue;
            }
            let corner = Corner::Radius(11.0 * k);
            let (fill, words) = match node.depth {
                0 => (ink.fade(0.9), card),
                1 => (node.colour, if node.colour.luma() > 0.62 { Color::gray(0.1) } else { Color::WHITE }),
                _ => (card, ink),
            };
            p.fill(r, corner, fill);
            if node.depth >= 2 {
                p.stroke(r, corner, (1.6 * k).max(1.0), node.colour);
            }
            p.text_scaled(r.center() - node.text.size * 0.5, &node.text, words, k, r.center());
        }
    }
}
