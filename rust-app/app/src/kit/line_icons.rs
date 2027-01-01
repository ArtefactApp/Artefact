//! Line icons the library and the other kits lack (a crop frame, a pen, an
//! italic I, a presentation board, the 15 second arrows...), drawn as vector
//! paths with rust-glass's `Painter::stroke_path` on a 24 point grid, so they
//! stay sharp at any size and need no texture. Each path is parsed once. A
//! candidate to move into `Icon`.

use std::cell::RefCell;

use rust_glass::Painter;
use rust_glass::path::{LineCap, LineJoin, Path, Stroke, Transform};
use rust_glass::prelude::*;

/// An icon of this module.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Line {
    Adjust,
    Crop,
    Blur,
    Pixelate,
    Eraser,
    Pen,
    TextT,
    Exposure,
    Contrast,
    Highlights,
    Shadows,
    Whites,
    Blacks,
    Vibrance,
    Saturation,
    Clarity,
    Sharpen,
    Vignette,
    Texture,
    RotateCw,
    RotateCcw,
    Flip,
    Undo,
    Redo,
    Stop,
    Speech,
    Bold,
    Italic,
    Underline,
    Bullets,
    Numbering,
    AlignLeft,
    AlignCenter,
    AlignRight,
    Heading,
    Body,
    Present,
    EditDoc,
    FilePdf,
    SaveAs,
    Printer,
    Notes,
    Mic,
    Trash,
    Check,
    Close,
    Plus,
    Play,
    Pause,
    Restart,
    Share,
    FolderOpen,
    Pin,
    Unpin,
    CheckCircle,
    ArrowRight,
}

const ALL: &[Line] = &[
    Line::Adjust,
    Line::Crop,
    Line::Blur,
    Line::Pixelate,
    Line::Eraser,
    Line::Pen,
    Line::TextT,
    Line::Exposure,
    Line::Contrast,
    Line::Highlights,
    Line::Shadows,
    Line::Whites,
    Line::Blacks,
    Line::Vibrance,
    Line::Saturation,
    Line::Clarity,
    Line::Sharpen,
    Line::Vignette,
    Line::Texture,
    Line::RotateCw,
    Line::RotateCcw,
    Line::Flip,
    Line::Undo,
    Line::Redo,
    Line::Stop,
    Line::Speech,
    Line::Bold,
    Line::Italic,
    Line::Underline,
    Line::Bullets,
    Line::Numbering,
    Line::AlignLeft,
    Line::AlignCenter,
    Line::AlignRight,
    Line::Heading,
    Line::Body,
    Line::Present,
    Line::EditDoc,
    Line::FilePdf,
    Line::SaveAs,
    Line::Printer,
    Line::Notes,
    Line::Mic,
    Line::Trash,
    Line::Check,
    Line::Close,
    Line::Plus,
    Line::Play,
    Line::Pause,
    Line::Restart,
    Line::Share,
    Line::FolderOpen,
    Line::Pin,
    Line::Unpin,
    Line::CheckCircle,
    Line::ArrowRight,
];

/// What an icon is made of: stroked outlines and filled shapes, in grid points.
struct Shape {
    strokes: &'static [&'static str],
    fills: &'static [&'static str],
}

impl Line {
    fn shape(self) -> Shape {
        let (strokes, fills): (&'static [&'static str], &'static [&'static str]) = match self {
            Line::Adjust => {
                (&["M4 7 L11 7 M15 7 L20 7 M4 17 L7 17 M11 17 L20 17 M13 4.5 L13 9.5 M9 14.5 L9 19.5"], &[])
            }
            Line::Crop => (&["M7 3 L7 17 L21 17 M3 7 L17 7 L17 21"], &[]),
            Line::Blur => (
                &[
                    "M12 3.5 C12 3.5 5.5 10.2 5.5 14.5 C5.5 18.1 8.4 20.5 12 20.5 C15.6 20.5 18.5 18.1 18.5 14.5 C18.5 10.2 12 3.5 12 3.5 Z",
                ],
                &["M12 14 L12 14.01"],
            ),
            Line::Pixelate => (
                &["M4 4 L20 4 L20 20 L4 20 Z M4 12 L20 12 M12 4 L12 20"],
                &["M4 4 L12 4 L12 12 L4 12 Z M12 12 L20 12 L20 20 L12 20 Z"],
            ),
            Line::Eraser => (
                &[
                    "M8 20 L20 20 M4.5 14 L13 5.5 C13.8 4.7 15 4.7 15.8 5.5 L19 8.7 C19.8 9.5 19.8 10.7 19 11.5 L11 19.5 C10.5 20 10 20 9.5 20 L8 20 C7.5 20 7 19.8 6.6 19.4 L4.5 17.3 C3.7 16.5 3.7 14.8 4.5 14 Z M9.5 9 L15.5 15",
                ],
                &[],
            ),
            Line::Pen => (
                &[
                    "M12 20 L21 20 M16.5 3.5 C17.3 2.7 18.6 2.7 19.4 3.5 L20.5 4.6 C21.3 5.4 21.3 6.7 20.5 7.5 L8 20 L3.5 20.5 L4 16 Z M14.5 5.5 L18.5 9.5",
                ],
                &[],
            ),
            Line::TextT => (&["M5 6.5 L5 5 L19 5 L19 6.5 M12 5 L12 19 M9 19 L15 19"], &[]),
            Line::Exposure => (
                &[
                    "M12 7 L12 7 M12 3 L12 5 M12 19 L12 21 M3 12 L5 12 M19 12 L21 12 M5.6 5.6 L7 7 M17 17 L18.4 18.4 M5.6 18.4 L7 17 M17 7 L18.4 5.6 M16 12 A4 4 0 1 1 8 12 A4 4 0 1 1 16 12 Z",
                ],
                &[],
            ),
            Line::Contrast => (
                &["M20.5 12 A8.5 8.5 0 1 1 3.5 12 A8.5 8.5 0 1 1 20.5 12 Z"],
                &["M12 3.5 A8.5 8.5 0 0 1 12 20.5 Z"],
            ),
            Line::Highlights => (
                &["M6.5 12 L9 12 M15 12 L17.5 12 M12 4 L12 6 M5 5 L6.7 6.7 M19 5 L17.3 6.7"],
                &["M16 16 A4 4 0 0 0 8 16 L8 17 L16 17 Z"],
            ),
            Line::Shadows => (
                &["M12 4 L12 6 M5 5 L6.7 6.7 M19 5 L17.3 6.7 M16.5 12 L17.5 12 M6.5 12 L7.5 12"],
                &["M16 17 A4 4 0 1 0 8 17 Z"],
            ),
            Line::Whites => (
                &[
                    "M16 12 A4 4 0 1 1 8 12 A4 4 0 1 1 16 12 Z M12 3 L12 5 M12 19 L12 21 M3 12 L5 12 M19 12 L21 12",
                ],
                &[],
            ),
            Line::Blacks => (&["M20 14.5 A8 8 0 1 1 9.5 4 A6.5 6.5 0 0 0 20 14.5 Z"], &[]),
            Line::Vibrance => (
                &[
                    "M12 3.5 C7.3 3.5 3.5 7 3.5 11.5 C3.5 15.6 6.4 18 9 18 C10.4 18 10.8 17.2 10.8 16.4 C10.8 15.3 11.5 14.8 12.4 14.8 L14.5 14.8 C17.6 14.8 20.5 13.3 20.5 10.5 C20.5 6.6 16.6 3.5 12 3.5 Z M8 10 L8 10.01 M12 7.5 L12 7.51 M16 10 L16 10.01",
                ],
                &[],
            ),
            Line::Saturation => (
                &[
                    "M12 3.5 C12 3.5 5.5 10.2 5.5 14.5 C5.5 18.1 8.4 20.5 12 20.5 C15.6 20.5 18.5 18.1 18.5 14.5 C18.5 10.2 12 3.5 12 3.5 Z M12 20.5 L12 3.5",
                ],
                &["M12 3.5 C12 3.5 18.5 10.2 18.5 14.5 C18.5 18.1 15.6 20.5 12 20.5 Z"],
            ),
            Line::Clarity => (
                &[
                    "M12 3 C12.6 8 14 9.4 19 10 C14 10.6 12.6 12 12 17 C11.4 12 10 10.6 5 10 C10 9.4 11.4 8 12 3 Z M19 16 L19 20 M17 18 L21 18",
                ],
                &[],
            ),
            Line::Sharpen => (&["M12 4 L21 19 L3 19 Z M12 10 L12 14"], &[]),
            Line::Vignette => {
                (&["M3.5 6 L20.5 6 L20.5 18 L3.5 18 Z M16 12 A4 3 0 1 1 8 12 A4 3 0 1 1 16 12 Z"], &[])
            }
            Line::Texture => {
                (&["M4 8 C7 5 9 11 12 8 C15 5 17 11 20 8 M4 16 C7 13 9 19 12 16 C15 13 17 19 20 16"], &[])
            }
            Line::RotateCw => (&["M20 12 A8 8 0 1 1 17.7 6.3 M20 4 L20 8.5 L15.5 8.5"], &[]),
            Line::RotateCcw => (&["M4 12 A8 8 0 1 0 6.3 6.3 M4 4 L4 8.5 L8.5 8.5"], &[]),
            Line::Flip => (&["M12 3 L12 21 M9 7 L4 17 L9 17 Z M15 7 L20 17 L15 17 Z"], &[]),
            Line::Undo => (
                &["M9 14 L4 9 L9 4 M4 9 L14.5 9 C18 9 20.5 11.5 20.5 15 C20.5 18.5 18 20 14.5 20 L9 20"],
                &[],
            ),
            Line::Redo => {
                (&["M15 14 L20 9 L15 4 M20 9 L9.5 9 C6 9 3.5 11.5 3.5 15 C3.5 18.5 6 20 9.5 20 L15 20"], &[])
            }
            Line::Stop => (
                &[],
                &[
                    "M7 4.5 L17 4.5 C18.4 4.5 19.5 5.6 19.5 7 L19.5 17 C19.5 18.4 18.4 19.5 17 19.5 L7 19.5 C5.6 19.5 4.5 18.4 4.5 17 L4.5 7 C4.5 5.6 5.6 4.5 7 4.5 Z",
                ],
            ),
            Line::Speech => (&["M4 10 L4 14 M8 7 L8 17 M12 4 L12 20 M16 8 L16 16 M20 10.5 L20 13.5"], &[]),
            Line::Bold => (
                &[
                    "M7 4.5 L7 19.5 M7 4.5 L13 4.5 C15.5 4.5 17 6 17 8 C17 10 15.5 11.5 13 11.5 L7 11.5 M13 11.5 C15.8 11.5 17.5 13 17.5 15.2 C17.5 17.5 15.8 19.5 13 19.5 L7 19.5",
                ],
                &[],
            ),
            Line::Italic => (&["M10 4.5 L18 4.5 M6 19.5 L14 19.5 M15 4.5 L9 19.5"], &[]),
            Line::Underline => (&["M7 4 L7 11 C7 14 9 16 12 16 C15 16 17 14 17 11 L17 4 M5 20 L19 20"], &[]),
            Line::Bullets => (
                &[
                    "M9.5 6.5 L20 6.5 M9.5 12 L20 12 M9.5 17.5 L20 17.5 M4.5 6.5 L4.5 6.51 M4.5 12 L4.5 12.01 M4.5 17.5 L4.5 17.51",
                ],
                &[],
            ),
            Line::Numbering => (
                &[
                    "M11 6.5 L20.5 6.5 M11 12 L20.5 12 M11 17.5 L20.5 17.5 M4.5 5 L5.8 4.2 L5.8 8.8 M3.8 14 C3.8 12.6 6.2 12.6 6.2 14 C6.2 15.2 3.8 16 3.8 17.2 L6.4 17.2",
                ],
                &[],
            ),
            Line::AlignLeft => (&["M4 6 L20 6 M4 10.5 L14 10.5 M4 15 L20 15 M4 19.5 L14 19.5"], &[]),
            Line::AlignCenter => (&["M4 6 L20 6 M7 10.5 L17 10.5 M4 15 L20 15 M7 19.5 L17 19.5"], &[]),
            Line::AlignRight => (&["M4 6 L20 6 M10 10.5 L20 10.5 M4 15 L20 15 M10 19.5 L20 19.5"], &[]),
            Line::Heading => (&["M6 4.5 L6 19.5 M18 4.5 L18 19.5 M6 12 L18 12"], &[]),
            Line::Body => (&["M4 6.5 L20 6.5 M4 11 L20 11 M4 15.5 L20 15.5 M4 20 L12 20"], &[]),
            Line::Present => (
                &[
                    "M3.5 4.5 L20.5 4.5 M5 4.5 L5 15 C5 15.8 5.4 16.2 6.2 16.2 L17.8 16.2 C18.6 16.2 19 15.8 19 15 L19 4.5 M12 16.2 L12 20 M8 20.5 L16 20.5 M9.5 12 L9.5 9 M12.5 12 L12.5 7 M15.5 12 L15.5 10",
                ],
                &[],
            ),
            Line::EditDoc => (
                &[
                    "M13 3.5 L7 3.5 C5.6 3.5 4.5 4.6 4.5 6 L4.5 18 C4.5 19.4 5.6 20.5 7 20.5 L11 20.5 M13 3.5 L18.5 9 L18.5 11 M13 3.5 L13 8 C13 8.6 13.4 9 14 9 L18.5 9 M20.5 14 L15 19.5 L12.5 20 L13 17.5 L18.5 12 C19.1 11.4 20 11.4 20.5 12 C21 12.6 21 13.4 20.5 14 Z",
                ],
                &[],
            ),
            Line::FilePdf => (
                &[
                    "M13 3.5 L7 3.5 C5.6 3.5 4.5 4.6 4.5 6 L4.5 18 C4.5 19.4 5.6 20.5 7 20.5 L17 20.5 C18.4 20.5 19.5 19.4 19.5 18 L19.5 10 Z M13 3.5 L13 8.5 C13 9.3 13.7 10 14.5 10 L19.5 10 M8.5 17.5 L8.5 13.5 L9.8 13.5 C10.6 13.5 11 14 11 14.6 C11 15.2 10.6 15.7 9.8 15.7 L8.5 15.7",
                ],
                &[],
            ),
            Line::SaveAs => (
                &[
                    "M5 3.5 L16 3.5 L20.5 8 L20.5 18 C20.5 19.4 19.4 20.5 18 20.5 L6 20.5 C4.6 20.5 3.5 19.4 3.5 18 L3.5 6 C3.5 4.6 4.1 3.5 5 3.5 Z M7.5 3.5 L7.5 8 L14.5 8 L14.5 3.5 M7.5 20.5 L7.5 14 L16.5 14 L16.5 20.5",
                ],
                &[],
            ),
            Line::Printer => (
                &[
                    "M7 8.5 L7 3.5 L17 3.5 L17 8.5 M7 17 L5.5 17 C4.4 17 3.5 16.1 3.5 15 L3.5 10.5 C3.5 9.4 4.4 8.5 5.5 8.5 L18.5 8.5 C19.6 8.5 20.5 9.4 20.5 10.5 L20.5 15 C20.5 16.1 19.6 17 18.5 17 L17 17 M7 14 L17 14 L17 20.5 L7 20.5 Z",
                ],
                &[],
            ),
            Line::Notes => (
                &[
                    "M5 4.5 L19 4.5 C20.1 4.5 21 5.4 21 6.5 L21 15.5 C21 16.6 20.1 17.5 19 17.5 L10 17.5 L6 21 L6 17.5 L5 17.5 C3.9 17.5 3 16.6 3 15.5 L3 6.5 C3 5.4 3.9 4.5 5 4.5 Z M7.5 9 L16.5 9 M7.5 13 L13.5 13",
                ],
                &[],
            ),
            Line::Mic => (
                &[
                    "M12 3.2 C10.3 3.2 9 4.5 9 6.2 L9 11.8 C9 13.5 10.3 14.8 12 14.8 C13.7 14.8 15 13.5 15 11.8 L15 6.2 C15 4.5 13.7 3.2 12 3.2 Z M5.5 11 C5.5 14.6 8.4 17.5 12 17.5 C15.6 17.5 18.5 14.6 18.5 11 M12 17.5 L12 21",
                ],
                &[],
            ),
            Line::Trash => (
                &[
                    "M4 6.5 L20 6.5 M9 6.5 L9 4.5 C9 3.6 9.4 3.2 10.3 3.2 L13.7 3.2 C14.6 3.2 15 3.6 15 4.5 L15 6.5 M6 6.5 L6.8 18.6 C6.9 20.1 7.6 20.8 9.1 20.8 L14.9 20.8 C16.4 20.8 17.1 20.1 17.2 18.6 L18 6.5 M10 10.5 L10.3 16.8 M14 10.5 L13.7 16.8",
                ],
                &[],
            ),
            Line::Check => (&["M5 12.5 L10 17.5 L19.5 7"], &[]),
            Line::Close => (&["M6 6 L18 18 M18 6 L6 18"], &[]),
            Line::Plus => (&["M12 5 L12 19 M5 12 L19 12"], &[]),
            Line::Play => (
                &[],
                &[
                    "M8 5.2 C8 4.4 8.9 3.9 9.6 4.3 L19.2 10.8 C19.8 11.3 19.8 12.7 19.2 13.2 L9.6 19.7 C8.9 20.1 8 19.6 8 18.8 Z",
                ],
            ),
            Line::Pause => (
                &[],
                &[
                    "M7.5 4.5 L10.5 4.5 C11.1 4.5 11.5 4.9 11.5 5.5 L11.5 18.5 C11.5 19.1 11.1 19.5 10.5 19.5 L7.5 19.5 C6.9 19.5 6.5 19.1 6.5 18.5 L6.5 5.5 C6.5 4.9 6.9 4.5 7.5 4.5 Z M13.5 4.5 L16.5 4.5 C17.1 4.5 17.5 4.9 17.5 5.5 L17.5 18.5 C17.5 19.1 17.1 19.5 16.5 19.5 L13.5 19.5 C12.9 19.5 12.5 19.1 12.5 18.5 L12.5 5.5 C12.5 4.9 12.9 4.5 13.5 4.5 Z",
                ],
            ),
            Line::Restart => (&["M4 12 A8 8 0 1 0 6.3 6.3 M4 4 L4 8.5 L8.5 8.5"], &[]),
            Line::FolderOpen => (
                &["M6 14 L7.5 11.1 A2 2 0 0 1 9.24 10 L20 10 A2 2 0 0 1 21.94 12.5 L20.4 18.5 A2 2 0 0 1 18.45 20 L4 20 A2 2 0 0 1 2 18 L2 5 A2 2 0 0 1 4 3 L7.9 3 A2 2 0 0 1 9.59 3.9 L10.4 5.1 A2 2 0 0 0 12.07 6 L18 6 A2 2 0 0 1 20 8 L20 10"],
                &[],
            ),
            Line::Pin => (&["M8.5 3.5 L15.5 3.5 M10 3.5 L10 9.2 L7 13.2 L17 13.2 L14 9.2 L14 3.5 M12 13.2 L12 20.5"], &[]),
            Line::Unpin => (
                &["M8.5 3.5 L15.5 3.5 M10 3.5 L10 9.2 L7 13.2 L17 13.2 L14 9.2 L14 3.5 M12 13.2 L12 20.5 M4 4 L20 20"],
                &[],
            ),
            Line::CheckCircle => (&["M3 12 A9 9 0 1 0 21 12 A9 9 0 1 0 3 12 Z M8 12.3 L11 15.2 L16.2 9.4"], &[]),
            Line::ArrowRight => (&["M4 12 L19.5 12 M13.5 6 L19.5 12 L13.5 18"], &[]),
            Line::Share => (
                &[
                    "M12 15 L12 3.5 M8 7 L12 3 L16 7 M6 11 L5.5 11 C4.7 11 4 11.7 4 12.5 L4 19 C4 19.8 4.7 20.5 5.5 20.5 L18.5 20.5 C19.3 20.5 20 19.8 20 19 L20 12.5 C20 11.7 19.3 11 18.5 11 L18 11",
                ],
                &[],
            ),
        };
        Shape { strokes, fills }
    }
}

/// Parses `M L C Q A Z` commands (absolute, with `A` taken as an arc with
/// the endpoint given) into a path. `A rx ry rot large sweep x y` is drawn as
/// a circular arc of radius `rx` through the endpoint.
fn parse(d: &str) -> Path {
    let mut p = Path::new();
    let mut nums: Vec<f32> = Vec::new();
    let mut cmd = ' ';
    let mut pen = Vec2::ZERO;
    let flush = |p: &mut Path, cmd: char, nums: &mut Vec<f32>, pen: &mut Vec2| {
        let n = |i: usize| nums.get(i).copied().unwrap_or(0.0);
        match cmd {
            'M' if nums.len() >= 2 => {
                *pen = vec2(n(0), n(1));
                p.move_to(*pen);
            }
            'L' if nums.len() >= 2 => {
                *pen = vec2(n(0), n(1));
                p.line_to(*pen);
            }
            'C' if nums.len() >= 6 => {
                *pen = vec2(n(4), n(5));
                p.cubic_to(vec2(n(0), n(1)), vec2(n(2), n(3)), *pen);
            }
            'Q' if nums.len() >= 4 => {
                *pen = vec2(n(2), n(3));
                p.quad_to(vec2(n(0), n(1)), *pen);
            }
            'A' if nums.len() >= 7 => {
                let (r, large, sweep, to) = (n(0).max(0.01), n(3) > 0.5, n(4) > 0.5, vec2(n(5), n(6)));
                arc_to(p, *pen, to, r, large, sweep);
                *pen = to;
            }
            _ => {}
        }
        nums.clear();
    };
    let mut cur = String::new();
    let chars = d.chars();
    for c in chars {
        if c.is_ascii_alphabetic() {
            if !cur.is_empty() {
                nums.push(cur.parse().unwrap_or(0.0));
                cur.clear();
            }
            if cmd != ' ' && !nums.is_empty() {
                flush(&mut p, cmd, &mut nums, &mut pen);
            }
            cmd = c.to_ascii_uppercase();
            if cmd == 'Z' {
                p.close();
            }
        } else if c == ' ' || c == ',' {
            if !cur.is_empty() {
                nums.push(cur.parse().unwrap_or(0.0));
                cur.clear();
            }
        } else {
            cur.push(c);
        }
    }
    if !cur.is_empty() {
        nums.push(cur.parse().unwrap_or(0.0));
    }
    if !nums.is_empty() {
        flush(&mut p, cmd, &mut nums, &mut pen);
    }
    p
}

/// A circular arc of radius `r` from `from` to `to`, on the side `large` and
/// `sweep` pick, as the SVG arc command does for a circle.
fn arc_to(p: &mut Path, from: Vec2, to: Vec2, r: f32, large: bool, sweep: bool) {
    let mid = (from + to) * 0.5;
    let half = (to - from).length() * 0.5;
    if half < 1e-4 {
        return;
    }
    let r = r.max(half);
    let h = (r * r - half * half).max(0.0).sqrt();
    let dir = (to - from) / (half * 2.0);
    let normal = vec2(-dir.y, dir.x);
    // The centre is on one side of the chord, by sweep and size.
    let sign = if large == sweep { -1.0 } else { 1.0 };
    let center = mid + normal * (h * sign);
    let a0 = (from.y - center.y).atan2(from.x - center.x);
    let a1 = (to.y - center.y).atan2(to.x - center.x);
    let tau = std::f32::consts::TAU;
    let mut delta = a1 - a0;
    if sweep {
        while delta < 0.0 {
            delta += tau;
        }
    } else {
        while delta > 0.0 {
            delta -= tau;
        }
    }
    // A circle's endpoints are equal: a full turn.
    if delta.abs() < 1e-4 {
        delta = if sweep { tau } else { -tau };
    }
    p.arc(center, r, a0, delta);
}

struct Parsed {
    strokes: Vec<Path>,
    fills: Vec<Path>,
}

thread_local! {
    static CACHE: RefCell<Vec<Option<std::rc::Rc<Parsed>>>> = RefCell::new(vec![None; ALL.len()]);
}

fn parsed(icon: Line) -> std::rc::Rc<Parsed> {
    let i = ALL.iter().position(|l| *l == icon).unwrap_or(0);
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        c[i].get_or_insert_with(|| {
            let s = icon.shape();
            std::rc::Rc::new(Parsed {
                strokes: s.strokes.iter().map(|d| parse(d)).collect(),
                fills: s.fills.iter().map(|d| parse(d)).collect(),
            })
        })
        .clone()
    })
}

/// Draws `icon` `size` points square, centered on `center`, in `color`.
pub fn paint(p: &mut Painter, center: Vec2, size: f32, icon: Line, color: Color) {
    let k = size / 24.0;
    let t = Transform::scale(k).then_translate(center - Vec2::splat(size * 0.5));
    let parsed = parsed(icon);
    let stroke = Stroke::new(1.9).cap(LineCap::Round).join(LineJoin::Round);
    for path in &parsed.strokes {
        p.stroke_path_transformed(path, t, &stroke, color);
    }
    for path in &parsed.fills {
        p.fill_path_transformed(path, t, rust_glass::path::FillRule::NonZero, color);
    }
}

/// Draws `icon` from a `Ui`.
pub fn draw(ui: &mut Ui, center: Vec2, size: f32, icon: Line, color: Color) {
    paint(&mut ui.painter(), center, size, icon, color);
}
