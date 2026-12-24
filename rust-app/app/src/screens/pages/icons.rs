//! The icons of the Pages screen that rust-glass's set does not have: the two
//! turns, a page with a plus, a page sending one out, the crop marks, the six
//! dots of a grip and the two arrows of Undo and Redo. They are vector paths
//! on the library's 24 point grid with its round strokes, drawn straight with
//! the painter, which rasterizes and caches them at the size they are used.

use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI};

use rust_glass::path::{LineCap, LineJoin, Path, Stroke, Transform};
use rust_glass::prelude::*;

/// An icon of this module.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Glyph {
    RotateLeft,
    RotateRight,
    /// A page with a plus: insert a page.
    FilePlus,
    /// A page with an arrow out of it: extract.
    FileOut,
    /// A blank page.
    File,
    Crop,
    Grip,
    Undo,
    Redo,
    /// A speech bubble with a plus: add a comment.
    CommentPlus,
    /// A capital T: add text.
    TextT,
    /// A signature squiggle over a line.
    Signature,
    /// Corner marks around lines of text: recognize text.
    ScanText,
    /// A picture with a plus at its corner: add an image.
    ImagePlus,
}

/// What an icon slot shows: one of the library's icons, or one of ours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Lib(Icon),
    Own(Glyph),
}

impl From<Icon> for Mark {
    fn from(icon: Icon) -> Self {
        Mark::Lib(icon)
    }
}

impl From<Glyph> for Mark {
    fn from(glyph: Glyph) -> Self {
        Mark::Own(glyph)
    }
}

/// A page's outline with its folded corner, on the 24 point grid.
fn page(p: &mut Path) {
    p.move_to(vec2(14.0, 2.0))
        .line_to(vec2(6.0, 2.0))
        .quad_to(vec2(4.0, 2.0), vec2(4.0, 4.0))
        .line_to(vec2(4.0, 20.0))
        .quad_to(vec2(4.0, 22.0), vec2(6.0, 22.0))
        .line_to(vec2(18.0, 22.0))
        .quad_to(vec2(20.0, 22.0), vec2(20.0, 20.0))
        .line_to(vec2(20.0, 8.0))
        .close();
    p.move_to(vec2(14.0, 2.0)).line_to(vec2(14.0, 8.0)).line_to(vec2(20.0, 8.0));
}

/// A turn: nearly a full circle with an arrow head at its end, clockwise.
fn turn(p: &mut Path) {
    let c = vec2(12.0, 12.5);
    let r = 8.0;
    let (start, sweep) = (-FRAC_PI_4 - 0.1, 1.5 * PI);
    p.arc(c, r, start, sweep);
    let end = start + sweep;
    let at = c + vec2(end.cos(), end.sin()) * r;
    // Straight back along the way it came, and the two sides of the head.
    let back = vec2(end.sin(), -end.cos());
    let turned = |a: f32| vec2(back.x * a.cos() - back.y * a.sin(), back.x * a.sin() + back.y * a.cos());
    p.move_to(at + turned(0.62) * 5.5).line_to(at).line_to(at + turned(-0.62) * 5.5);
}

fn path(glyph: Glyph) -> Path {
    let mut p = Path::new();
    match glyph {
        Glyph::RotateRight | Glyph::RotateLeft => turn(&mut p),
        Glyph::FilePlus => {
            page(&mut p);
            p.move_to(vec2(12.0, 18.0)).line_to(vec2(12.0, 12.0));
            p.move_to(vec2(9.0, 15.0)).line_to(vec2(15.0, 15.0));
        }
        Glyph::FileOut => {
            page(&mut p);
            p.move_to(vec2(12.0, 18.0)).line_to(vec2(12.0, 11.5));
            p.move_to(vec2(9.0, 14.0)).line_to(vec2(12.0, 11.0)).line_to(vec2(15.0, 14.0));
        }
        Glyph::File => page(&mut p),
        Glyph::Crop => {
            p.move_to(vec2(6.0, 2.0))
                .line_to(vec2(6.0, 16.0))
                .quad_to(vec2(6.0, 18.0), vec2(8.0, 18.0))
                .line_to(vec2(22.0, 18.0));
            p.move_to(vec2(18.0, 22.0))
                .line_to(vec2(18.0, 8.0))
                .quad_to(vec2(18.0, 6.0), vec2(16.0, 6.0))
                .line_to(vec2(2.0, 6.0));
        }
        Glyph::Grip => {
            for x in [9.0, 15.0] {
                for y in [6.0, 12.0, 18.0] {
                    p.circle(vec2(x, y), 1.1);
                }
            }
        }
        Glyph::Undo => {
            p.move_to(vec2(9.0, 14.0)).line_to(vec2(4.0, 9.0)).line_to(vec2(9.0, 4.0));
            p.move_to(vec2(4.0, 9.0)).line_to(vec2(14.5, 9.0));
            p.arc(vec2(14.5, 14.5), 5.5, -FRAC_PI_2, PI).line_to(vec2(11.0, 20.0));
        }
        Glyph::Redo => {
            p.move_to(vec2(15.0, 14.0)).line_to(vec2(20.0, 9.0)).line_to(vec2(15.0, 4.0));
            p.move_to(vec2(20.0, 9.0)).line_to(vec2(9.5, 9.0));
            p.arc(vec2(9.5, 14.5), 5.5, -FRAC_PI_2, -PI).line_to(vec2(13.0, 20.0));
        }
        Glyph::CommentPlus => {
            p.move_to(vec2(11.0, 3.5))
                .line_to(vec2(5.0, 3.5))
                .quad_to(vec2(3.0, 3.5), vec2(3.0, 5.5))
                .line_to(vec2(3.0, 21.0))
                .line_to(vec2(7.0, 17.0))
                .line_to(vec2(18.5, 17.0))
                .quad_to(vec2(20.5, 17.0), vec2(20.5, 15.0))
                .line_to(vec2(20.5, 12.0));
            p.move_to(vec2(17.0, 2.5)).line_to(vec2(17.0, 9.5));
            p.move_to(vec2(13.5, 6.0)).line_to(vec2(20.5, 6.0));
        }
        Glyph::TextT => {
            p.move_to(vec2(5.5, 8.0))
                .line_to(vec2(5.5, 5.0))
                .line_to(vec2(18.5, 5.0))
                .line_to(vec2(18.5, 8.0));
            p.move_to(vec2(12.0, 5.0)).line_to(vec2(12.0, 19.0));
            p.move_to(vec2(9.0, 19.0)).line_to(vec2(15.0, 19.0));
        }
        Glyph::Signature => {
            p.move_to(vec2(3.0, 16.5)).cubic_to(vec2(5.0, 8.0), vec2(7.0, 5.0), vec2(8.5, 7.5)).cubic_to(
                vec2(10.5, 11.0),
                vec2(7.0, 17.0),
                vec2(9.5, 16.5),
            );
            p.cubic_to(vec2(12.5, 16.0), vec2(12.0, 11.0), vec2(14.5, 11.0)).cubic_to(
                vec2(16.5, 11.0),
                vec2(15.5, 15.0),
                vec2(17.5, 15.0),
            );
            p.cubic_to(vec2(19.0, 15.0), vec2(19.5, 14.0), vec2(21.0, 12.0));
            p.move_to(vec2(3.0, 20.5)).line_to(vec2(21.0, 20.5));
        }
        Glyph::ScanText => {
            p.move_to(vec2(3.0, 8.0))
                .line_to(vec2(3.0, 5.0))
                .quad_to(vec2(3.0, 3.0), vec2(5.0, 3.0))
                .line_to(vec2(8.0, 3.0));
            p.move_to(vec2(16.0, 3.0))
                .line_to(vec2(19.0, 3.0))
                .quad_to(vec2(21.0, 3.0), vec2(21.0, 5.0))
                .line_to(vec2(21.0, 8.0));
            p.move_to(vec2(21.0, 16.0))
                .line_to(vec2(21.0, 19.0))
                .quad_to(vec2(21.0, 21.0), vec2(19.0, 21.0))
                .line_to(vec2(16.0, 21.0));
            p.move_to(vec2(8.0, 21.0))
                .line_to(vec2(5.0, 21.0))
                .quad_to(vec2(3.0, 21.0), vec2(3.0, 19.0))
                .line_to(vec2(3.0, 16.0));
            p.move_to(vec2(7.5, 8.5)).line_to(vec2(16.5, 8.5));
            p.move_to(vec2(7.5, 12.0)).line_to(vec2(16.5, 12.0));
            p.move_to(vec2(7.5, 15.5)).line_to(vec2(13.0, 15.5));
        }
        Glyph::ImagePlus => {
            p.move_to(vec2(12.5, 3.5))
                .line_to(vec2(6.0, 3.5))
                .quad_to(vec2(4.0, 3.5), vec2(4.0, 5.5))
                .line_to(vec2(4.0, 18.5))
                .quad_to(vec2(4.0, 20.5), vec2(6.0, 20.5))
                .line_to(vec2(18.0, 20.5))
                .quad_to(vec2(20.0, 20.5), vec2(20.0, 18.5))
                .line_to(vec2(20.0, 12.0));
            p.move_to(vec2(4.5, 17.0))
                .line_to(vec2(9.0, 12.5))
                .line_to(vec2(13.0, 16.5))
                .line_to(vec2(15.5, 14.0))
                .line_to(vec2(20.0, 18.5));
            p.move_to(vec2(17.0, 2.5)).line_to(vec2(17.0, 9.5));
            p.move_to(vec2(13.5, 6.0)).line_to(vec2(20.5, 6.0));
        }
    }
    p
}

/// Draws `glyph` `size` points across, centered on `center`, in `color`.
pub fn draw_glyph(p: &mut rust_glass::Painter, center: Vec2, size: f32, glyph: Glyph, color: Color) {
    let k = size / 24.0;
    let origin = center - Vec2::splat(size * 0.5);
    let mirrored = glyph == Glyph::RotateLeft;
    let flip = if mirrored {
        Transform::scale_xy(-1.0, 1.0).then_translate(vec2(24.0, 0.0))
    } else {
        Transform::IDENTITY
    };
    let t = flip.then(Transform::scale(k)).then_translate(origin);
    let shape = path(glyph);
    if glyph == Glyph::Grip {
        p.fill_path_transformed(&shape, t, rust_glass::path::FillRule::NonZero, color);
    } else {
        let pen = Stroke::new(1.9).cap(LineCap::Round).join(LineJoin::Round);
        p.stroke_path_transformed(&shape, t, &pen, color);
    }
}

/// Draws a mark, a library icon or one of ours.
pub fn draw(p: &mut rust_glass::Painter, center: Vec2, size: f32, mark: impl Into<Mark>, color: Color) {
    match mark.into() {
        Mark::Lib(icon) => p.icon(center, size, icon, color),
        Mark::Own(glyph) => draw_glyph(p, center, size, glyph, color),
    }
}
