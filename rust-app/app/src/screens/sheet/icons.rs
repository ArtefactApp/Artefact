//! The Format sheet's icons that the library's set does not have, drawn as stroked
//! vector paths on a 24 by 24 grid like the library's own (round ends, 1.9
//! wide), so they sit with them. A candidate to move into `Icon`.
//!
//! A path is written as `M x y`, `L x y`, `C x1 y1 x2 y2 x y` and `Z`, with
//! `O x y r` for a circle around (x, y). The letters may touch their numbers.

use std::cell::RefCell;
use std::collections::HashMap;

use rust_glass::path::{LineCap, LineJoin, Path, Stroke, Transform};
use rust_glass::prelude::*;

/// An icon of this module.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Glyph {
    Italic,
    AlignLeft,
    AlignCenter,
    AlignRight,
}

impl Glyph {
    fn source(self) -> &'static str {
        match self {
            Glyph::Italic => "M10 4.5 L18 4.5 M6 19.5 L14 19.5 M14.5 4.5 L9.5 19.5",
            Glyph::AlignLeft => {
                "M4.5 6.5 L19.5 6.5 M4.5 10.5 L14 10.5 M4.5 14.5 L19.5 14.5 M4.5 18.5 L14 18.5"
            }
            Glyph::AlignCenter => {
                "M4.5 6.5 L19.5 6.5 M7.5 10.5 L16.5 10.5 M4.5 14.5 L19.5 14.5 M7.5 18.5 L16.5 18.5"
            }
            Glyph::AlignRight => {
                "M4.5 6.5 L19.5 6.5 M10 10.5 L19.5 10.5 M4.5 14.5 L19.5 14.5 M10 18.5 L19.5 18.5"
            }
        }
    }
}

/// Reads a path of the form above. A malformed number is read as 0.
fn parse(src: &str) -> Path {
    let mut path = Path::new();
    // The commands are letters, which may touch their numbers: `M6 3.5`.
    let spaced: String =
        src.chars().flat_map(|c| if c.is_ascii_alphabetic() { vec![' ', c, ' '] } else { vec![c] }).collect();
    let mut t = spaced.split_whitespace().peekable();
    let num = |t: &mut std::iter::Peekable<std::str::SplitWhitespace>| -> f32 {
        t.next().and_then(|v| v.parse().ok()).unwrap_or(0.0)
    };
    while let Some(op) = t.next() {
        match op {
            "M" => {
                let v = vec2(num(&mut t), num(&mut t));
                path.move_to(v);
            }
            "L" => {
                let v = vec2(num(&mut t), num(&mut t));
                path.line_to(v);
            }
            "C" => {
                let a = vec2(num(&mut t), num(&mut t));
                let b = vec2(num(&mut t), num(&mut t));
                let c = vec2(num(&mut t), num(&mut t));
                path.cubic_to(a, b, c);
            }
            "O" => {
                let c = vec2(num(&mut t), num(&mut t));
                let r = num(&mut t);
                path.circle(c, r);
            }
            "Z" => {
                path.close();
            }
            _ => {}
        }
    }
    path
}

thread_local! {
    static PATHS: RefCell<HashMap<Glyph, Path>> = RefCell::new(HashMap::new());
}

/// Draws `glyph` `size` points wide, centred on `center`.
pub fn draw(ui: &mut Ui, center: Vec2, size: f32, glyph: Glyph, color: Color) {
    let path = PATHS.with(|c| c.borrow_mut().entry(glyph).or_insert_with(|| parse(glyph.source())).clone());
    let k = size / 24.0;
    let tr = Transform::scale(k).then_translate(center - Vec2::splat(size * 0.5));
    let pen = Stroke::new(1.9).cap(LineCap::Round).join(LineJoin::Round);
    ui.painter().stroke_path_transformed(&path, tr, &pen, color);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_glyph_parses_to_something() {
        for g in [
            Glyph::Italic,
            Glyph::AlignLeft,
            Glyph::AlignCenter,
            Glyph::AlignRight,
        ] {
            let p = parse(g.source());
            assert!(!p.is_empty(), "{g:?} is empty");
            let b = p.bounds();
            assert!(
                b.min.x >= 0.0 && b.max.x <= 24.0 && b.min.y >= 0.0 && b.max.y <= 24.0,
                "{g:?} leaves the grid: {b:?}"
            );
        }
    }
}
