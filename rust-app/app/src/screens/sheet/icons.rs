//! The dock's icons that the library's set does not have, drawn as stroked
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
    /// A page with a folded corner and lines: a document as a file.
    File,
    /// A disk with a notch: save a copy.
    SaveAs,
    Printer,
    Italic,
    /// A tilted bucket pouring: fill colour.
    Bucket,
    AlignLeft,
    AlignCenter,
    AlignRight,
    /// A line of text that turns back on itself.
    Wrap,
    Percent,
    /// A hash: the thousands separator.
    Hash,
    /// A column with a plus beside it.
    ColumnsAdd,
}

impl Glyph {
    fn source(self) -> &'static str {
        match self {
            Glyph::File => {
                "M6 3.5 L14 3.5 L19 8.5 L19 19.5 C19 20.1 18.6 20.5 18 20.5 L6 20.5 C5.4 20.5 5 20.1 5 19.5 L5 4.5 C5 3.9 5.4 3.5 6 3.5 Z M14 3.5 L14 8.5 L19 8.5 M8.5 13 L15.5 13 M8.5 16.5 L13.5 16.5"
            }
            Glyph::SaveAs => {
                "M5 4.5 L16.5 4.5 L19.5 7.5 L19.5 18.5 C19.5 19.1 19.1 19.5 18.5 19.5 L5.5 19.5 C4.9 19.5 4.5 19.1 4.5 18.5 L4.5 5 C4.5 4.7 4.7 4.5 5 4.5 Z M8 4.5 L8 9 L15 9 L15 4.5 M8 19.5 L8 14 L16 14 L16 19.5"
            }
            Glyph::Printer => {
                "M7 8.5 L7 4 L17 4 L17 8.5 M7 16.5 L5.5 16.5 C4.7 16.5 4 15.8 4 15 L4 10 C4 9.2 4.7 8.5 5.5 8.5 L18.5 8.5 C19.3 8.5 20 9.2 20 10 L20 15 C20 15.8 19.3 16.5 18.5 16.5 L17 16.5 M7 13.5 L17 13.5 L17 20 L7 20 Z"
            }
            Glyph::Italic => "M10 4.5 L18 4.5 M6 19.5 L14 19.5 M14.5 4.5 L9.5 19.5",
            Glyph::Bucket => {
                "M5.5 11.5 L11 6 L17 12 L11.5 17.5 C11 18 10 18 9.5 17.5 L5.5 13.5 C5 13 5 12 5.5 11.5 Z M9.5 8 L13.5 4 M19.5 15.5 C19.5 16.6 18.8 17.5 18 17.5 C17.2 17.5 16.5 16.6 16.5 15.5 C16.5 14.5 17.5 13.5 18 12.5 C18.5 13.5 19.5 14.5 19.5 15.5 Z"
            }
            Glyph::AlignLeft => {
                "M4.5 6.5 L19.5 6.5 M4.5 10.5 L14 10.5 M4.5 14.5 L19.5 14.5 M4.5 18.5 L14 18.5"
            }
            Glyph::AlignCenter => {
                "M4.5 6.5 L19.5 6.5 M7.5 10.5 L16.5 10.5 M4.5 14.5 L19.5 14.5 M7.5 18.5 L16.5 18.5"
            }
            Glyph::AlignRight => {
                "M4.5 6.5 L19.5 6.5 M10 10.5 L19.5 10.5 M4.5 14.5 L19.5 14.5 M10 18.5 L19.5 18.5"
            }
            Glyph::Wrap => {
                "M4.5 7 L19.5 7 M4.5 12 L16 12 C18.5 12 18.5 17 16 17 L12 17 M13.8 15 L11.8 17 L13.8 19 M4.5 17 L8 17"
            }
            Glyph::Percent => "M18 6 L6 18 O7.5 7.5 2.2 O16.5 16.5 2.2",
            Glyph::Hash => "M9.5 4.5 L7.5 19.5 M16.5 4.5 L14.5 19.5 M4.5 9 L19.5 9 M4 15 L19 15",
            Glyph::ColumnsAdd => {
                "M4.5 5.5 C4.5 4.9 4.9 4.5 5.5 4.5 L11.5 4.5 C12.1 4.5 12.5 4.9 12.5 5.5 L12.5 18.5 C12.5 19.1 12.1 19.5 11.5 19.5 L5.5 19.5 C4.9 19.5 4.5 19.1 4.5 18.5 Z M18 8.5 L18 15.5 M14.5 12 L21.5 12"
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
            Glyph::File,
            Glyph::SaveAs,
            Glyph::Printer,
            Glyph::Italic,
            Glyph::Bucket,
            Glyph::AlignLeft,
            Glyph::AlignCenter,
            Glyph::AlignRight,
            Glyph::Wrap,
            Glyph::Percent,
            Glyph::Hash,
            Glyph::ColumnsAdd,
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
