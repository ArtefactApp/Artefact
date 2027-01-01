//! Charts floating over a sheet. The engine lays a chart out as drawing steps
//! (rectangles, lines, polygons, wedges, circles and text) in the chart's own
//! points; they are drawn here straight as vector paths and glass-library
//! shapes, at any zoom, sharp, without first painting them to a picture.

use std::f32::consts::{FRAC_PI_2, TAU};
use std::rc::Rc;

use rust_glass::paint::Painter;
use rust_glass::path::{FillRule, LineCap, LineJoin, Path, Stroke, Transform};
use rust_glass::prelude::*;
use rust_glass::text::{TextEngine, TextLayout};

use super::data::{Chart, Prim, Rgba, TextAlign, TextBase};
use crate::kit::fonts::Face;

/// A chart with its paths built and its text laid out once.
pub struct ChartView {
    pub chart: Chart,
    paths: Vec<Option<Path>>,
    texts: Vec<Option<Rc<TextLayout>>>,
    prepared: bool,
}

fn color(c: Rgba) -> Color {
    Color::rgba(c[0], c[1], c[2], c[3])
}

fn polyline(pts: &[[f32; 2]], close: bool) -> Path {
    let mut p = Path::new();
    for (i, q) in pts.iter().enumerate() {
        let v = vec2(q[0], q[1]);
        if i == 0 {
            p.move_to(v);
        } else {
            p.line_to(v);
        }
    }
    if close {
        p.close();
    }
    p
}

/// A ring's slice: angles are from 12 o'clock, clockwise.
fn wedge(cx: f32, cy: f32, outer: f32, inner: f32, a0: f32, a1: f32) -> (Path, FillRule) {
    let c = vec2(cx, cy);
    let sweep = a1 - a0;
    let mut p = Path::new();
    if sweep >= TAU - 0.0002 {
        p.circle(c, outer);
        if inner > 0.0 {
            p.circle(c, inner);
        }
        return (p, FillRule::EvenOdd);
    }
    let start = a0 - FRAC_PI_2;
    p.arc(c, outer, start, sweep);
    if inner > 0.0 {
        p.arc(c, inner, start + sweep, -sweep);
    } else {
        p.line_to(c);
    }
    p.close();
    (p, FillRule::NonZero)
}

impl ChartView {
    pub fn new(chart: Chart) -> Self {
        let n = chart.prims.len();
        Self { chart, paths: vec![None; n], texts: vec![None; n], prepared: false }
    }

    /// Builds the paths and lays out the text. Call before drawing, once; it
    /// does nothing again.
    pub fn prepare(&mut self, text: &mut TextEngine) {
        if self.prepared {
            return;
        }
        self.prepared = true;
        for (i, prim) in self.chart.prims.iter().enumerate() {
            match prim {
                Prim::Line { pts, .. } if pts.len() >= 2 => self.paths[i] = Some(polyline(pts, false)),
                Prim::Polygon { pts, .. } if pts.len() >= 3 => self.paths[i] = Some(polyline(pts, true)),
                Prim::Wedge { cx, cy, r_outer, r_inner, a0, a1, .. } => {
                    self.paths[i] = Some(wedge(*cx, *cy, *r_outer, *r_inner, *a0, *a1).0);
                }
                Prim::Text { text: t, size, bold, .. } => {
                    let style = Face::Jakarta(if *bold { 650 } else { 450 }).at(size.max(1.0));
                    self.texts[i] = Some(text.layout(t, &style));
                }
                _ => {}
            }
        }
    }

    /// Draws the chart with its top left corner at `at`, `scale` screen
    /// points to a point of the chart, inside `clip`.
    pub fn draw(&self, p: &mut Painter, at: Vec2, scale: f32, clip: Rect) {
        let c = &self.chart;
        let whole = Rect::from_min_size(at, vec2(c.chart_width, c.chart_height) * scale);
        if !whole.intersects(&clip) {
            return;
        }
        let old = p.clip;
        p.clip = clip.intersect(old);
        let tr = Transform::scale(scale).then_translate(at);
        for (i, prim) in c.prims.iter().enumerate() {
            match prim {
                Prim::Rect { x, y, w, h, radius, fill, stroke } => {
                    let r = Rect::from_min_size(at + vec2(*x, *y) * scale, vec2(*w, *h) * scale);
                    if let Some(f) = fill {
                        p.fill(r, *radius * scale, color(*f));
                    }
                    if let Some((s, width)) = stroke {
                        p.stroke(r, *radius * scale, *width * scale, color(*s));
                    }
                }
                Prim::Line { pts, color: col, width, dash } => {
                    let w = width.max(0.5);
                    if pts.len() == 2 && !dash {
                        let (a, b) = (
                            at + vec2(pts[0][0], pts[0][1]) * scale,
                            at + vec2(pts[1][0], pts[1][1]) * scale,
                        );
                        p.line(a, b, w * scale, color(*col));
                    } else if let Some(path) = &self.paths[i] {
                        let mut pen = Stroke::new(w).cap(LineCap::Round).join(LineJoin::Round);
                        if *dash {
                            pen = pen.dash(&[4.0 * w, 3.0 * w], 0.0);
                        }
                        p.stroke_path_transformed(path, tr, &pen, color(*col));
                    }
                }
                Prim::Polygon { fill, stroke, .. } => {
                    if let Some(path) = &self.paths[i] {
                        if let Some(f) = fill {
                            p.fill_path_transformed(path, tr, FillRule::NonZero, color(*f));
                        }
                        if let Some((s, width)) = stroke {
                            let pen = Stroke::new(*width).cap(LineCap::Round).join(LineJoin::Round);
                            p.stroke_path_transformed(path, tr, &pen, color(*s));
                        }
                    }
                }
                Prim::Wedge { r_outer, r_inner, a0, a1, fill, stroke, cx, cy } => {
                    if let Some(path) = &self.paths[i] {
                        let rule = wedge(*cx, *cy, *r_outer, *r_inner, *a0, *a1).1;
                        if let Some(f) = fill {
                            p.fill_path_transformed(path, tr, rule, color(*f));
                        }
                        if let Some((s, width)) = stroke {
                            let pen = Stroke::new(*width).cap(LineCap::Round).join(LineJoin::Round);
                            p.stroke_path_transformed(path, tr, &pen, color(*s));
                        }
                    }
                }
                Prim::Circle { cx, cy, r, fill, stroke } => {
                    let r =
                        Rect::from_center_size(at + vec2(*cx, *cy) * scale, Vec2::splat(*r * 2.0 * scale));
                    if let Some(f) = fill {
                        p.fill(r, Corner::Capsule, color(*f));
                    }
                    if let Some((s, width)) = stroke {
                        p.stroke(r, Corner::Capsule, *width * scale, color(*s));
                    }
                }
                Prim::Text { color: col, align, valign, x, y, .. } => {
                    let Some(l) = &self.texts[i] else { continue };
                    let size = l.size * scale;
                    let px = match align {
                        TextAlign::Left => 0.0,
                        TextAlign::Center => size.x * 0.5,
                        TextAlign::Right => size.x,
                    };
                    let py = match valign {
                        TextBase::Top => 0.0,
                        TextBase::Middle => size.y * 0.5,
                        TextBase::Bottom => size.y,
                    };
                    let pos = at + vec2(*x, *y) * scale - vec2(px, py);
                    p.text_scaled(pos, l, color(*col), scale, pos);
                }
            }
        }
        p.clip = old;
    }
}
