//! Icons the library does not have and the tool screens need (a padlock, a
//! crop mark, a grip, a file with a pencil...), drawn from vector paths on a
//! 24 point grid like the built in ones: each is rasterized once into a white
//! mask, uploaded as an image and tinted when drawn. A glyph can also be drawn
//! turned, as the tool tiles do with their big faded picture. A candidate to
//! move into `Icon`.

use std::collections::HashMap;

use rust_glass::prelude::*;
use zeno::{Cap, Fill, Join, Mask, Stroke, Transform};

/// An icon of this module.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ToolGlyph {
    Lock,
    LockOpen,
    EyeOff,
    Crop,
    FileText,
    Grip,
    Type,
    Signature,
    Comment,
    Maximize,
    Sparkles,
    Archive,
    FileOutput,
    FilePlus,
    Combine,
    EditNote,
    Camera,
    Grid,
    Photo,
    Speaker,
    Trash,
    Pencil,
    Folder,
    Retake,
    QrCode,
    // The Kotlin app's tool icons (Material Rounded, filled), path data as
    // compiled into its icon library.
    RoundCamera,
    RoundEditNote,
    RoundGesture,
    RoundComment,
    RoundVoice,
    RoundNoteAdd,
    RoundMerge,
    RoundGrid,
    RoundCrop,
    RoundCut,
    RoundFolderZip,
    RoundUpload,
    RoundLock,
    RoundPhotos,
    RoundQrScanner,
}

struct Shape {
    strokes: &'static [&'static str],
    fills: &'static [&'static str],
}

impl ToolGlyph {
    fn shape(self) -> Shape {
        let (strokes, fills): (&'static [&'static str], &'static [&'static str]) = match self {
            ToolGlyph::QrCode => (
                &[
                    "M3 3 H8 V8 H3 Z",
                    "M16 3 H21 V8 H16 Z",
                    "M3 16 H8 V21 H3 Z",
                    "M21 16 H18 C16.9 16 16 16.9 16 18 V21",
                    "M12 7 V10 C12 11.1 11.1 12 10 12 H7",
                    "M3 12 H3.1 M12 3 H12.1 M12 16 V16.1 M16 12 H17 M21 12 V12.1 M12 21 V20 M21 21 V21.1",
                ],
                &[],
            ),
            ToolGlyph::Lock => (
                &["M7.5 10.5 L7.5 7.5 A4.5 4.5 0 0 1 16.5 7.5 L16.5 10.5"],
                &[
                    "M5.5 10.5 L18.5 10.5 C19.9 10.5 21 11.6 21 13 L21 19 C21 20.4 19.9 21.5 18.5 21.5 L5.5 21.5 C4.1 21.5 3 20.4 3 19 L3 13 C3 11.6 4.1 10.5 5.5 10.5 Z",
                ],
            ),
            ToolGlyph::LockOpen => (
                &["M7.5 10.5 L7.5 7.5 A4.5 4.5 0 0 1 16 5.5"],
                &[
                    "M5.5 10.5 L18.5 10.5 C19.9 10.5 21 11.6 21 13 L21 19 C21 20.4 19.9 21.5 18.5 21.5 L5.5 21.5 C4.1 21.5 3 20.4 3 19 L3 13 C3 11.6 4.1 10.5 5.5 10.5 Z",
                ],
            ),
            ToolGlyph::EyeOff => (
                &[
                    "M9.88 9.88 A3 3 0 1 0 14.12 14.12",
                    "M10.73 5.08 A10.43 10.43 0 0 1 12 5 C19 5 22 12 22 12 A13.16 13.16 0 0 1 20.33 14.68",
                    "M6.61 6.61 A13.16 13.16 0 0 0 2 12 C2 12 5 19 12 19 A9.74 9.74 0 0 0 17.39 17.39",
                    "M2 2 L22 22",
                ],
                &[],
            ),
            ToolGlyph::Crop => {
                (&["M6 2 L6 16 A2 2 0 0 0 8 18 L22 18 M18 22 L18 8 A2 2 0 0 0 16 6 L2 6"], &[])
            }
            ToolGlyph::FileText => (
                &[
                    "M14.5 2 L6 2 A2 2 0 0 0 4 4 L4 20 A2 2 0 0 0 6 22 L18 22 A2 2 0 0 0 20 20 L20 7.5 Z M14 2 L14 7 A1 1 0 0 0 15 8 L20 8 M16 13 L8 13 M16 17 L8 17 M10 9 L8 9",
                ],
                &[],
            ),
            ToolGlyph::Grip => (
                &[],
                &[
                    "M10.5 5 A1.5 1.5 0 1 1 7.5 5 A1.5 1.5 0 1 1 10.5 5 Z",
                    "M16.5 5 A1.5 1.5 0 1 1 13.5 5 A1.5 1.5 0 1 1 16.5 5 Z",
                    "M10.5 12 A1.5 1.5 0 1 1 7.5 12 A1.5 1.5 0 1 1 10.5 12 Z",
                    "M16.5 12 A1.5 1.5 0 1 1 13.5 12 A1.5 1.5 0 1 1 16.5 12 Z",
                    "M10.5 19 A1.5 1.5 0 1 1 7.5 19 A1.5 1.5 0 1 1 10.5 19 Z",
                    "M16.5 19 A1.5 1.5 0 1 1 13.5 19 A1.5 1.5 0 1 1 16.5 19 Z",
                ],
            ),
            ToolGlyph::Type => (&["M4 7 L4 4 L20 4 L20 7 M9 20 L15 20 M12 4 L12 20"], &[]),
            ToolGlyph::Signature => (
                &[
                    "M3 18 C4.5 18 6 16 7 12 C8 8 9.2 5.5 10.6 6 C12 6.5 10.5 12 9.8 15.5 C9.4 17.5 11 18 12 16.5 C13.2 14.8 14 12.2 15.2 12.2 C16.4 12.2 15.2 16.5 17 16.5 C18.4 16.5 19.4 14 21 14",
                    "M3 21.5 L21 21.5",
                ],
                &[],
            ),
            ToolGlyph::Comment => (
                &[
                    "M21 15 A2 2 0 0 1 19 17 L7 17 L3 21 L3 5 A2 2 0 0 1 5 3 L19 3 A2 2 0 0 1 21 5 Z M7 8 L17 8 M7 12 L13 12",
                ],
                &[],
            ),
            ToolGlyph::Maximize => (
                &[
                    "M8 3 L5 3 A2 2 0 0 0 3 5 L3 8 M21 8 L21 5 A2 2 0 0 0 19 3 L16 3 M16 21 L19 21 A2 2 0 0 0 21 19 L21 16 M3 16 L3 19 A2 2 0 0 0 5 21 L8 21",
                ],
                &[],
            ),
            ToolGlyph::Sparkles => (
                &[],
                &[
                    "M12 2.5 C12.5 7 13.5 10.5 21.5 12 C13.5 13.5 12.5 17 12 21.5 C11.5 17 10.5 13.5 2.5 12 C10.5 10.5 11.5 7 12 2.5 Z",
                ],
            ),
            ToolGlyph::Archive => (
                &[
                    "M14.5 2 L6 2 A2 2 0 0 0 4 4 L4 20 A2 2 0 0 0 6 22 L18 22 A2 2 0 0 0 20 20 L20 7.5 Z M14 2 L14 7 A1 1 0 0 0 15 8 L20 8 M10 5 L12 5 M12 8.5 L10 8.5 M10 12 L12 12 M10 12 L10 16 C10 17.2 10.5 18 11 18 C11.5 18 12 17.2 12 16 L12 12",
                ],
                &[],
            ),
            ToolGlyph::FileOutput => (
                &[
                    "M4 22 L18 22 A2 2 0 0 0 20 20 L20 7 L15 2 L6 2 A2 2 0 0 0 4 4 L4 7 M14 2 L14 6 A2 2 0 0 0 16 8 L20 8 M2 15 L12 15 M9 18 L12 15 L9 12",
                ],
                &[],
            ),
            ToolGlyph::FilePlus => (
                &[
                    "M4 22 L18 22 A2 2 0 0 0 20 20 L20 7 L15 2 L6 2 A2 2 0 0 0 4 4 L4 7 M14 2 L14 6 A2 2 0 0 0 16 8 L20 8 M3 15 L9 15 M6 12 L6 18",
                ],
                &[],
            ),
            ToolGlyph::Combine => (&["M4 4 L12 11 L20 4 M12 11 L12 20 M8.2 16.4 L12 20.2 L15.8 16.4"], &[]),
            ToolGlyph::EditNote => (
                &[
                    "M3 6 L14 6 M3 11 L11 11 M3 16 L8 16",
                    "M12.5 21 L13.3 17.6 L20.2 10.7 C20.9 10 21.9 10 22.6 10.7 L22.9 11 C23.6 11.7 23.6 12.7 22.9 13.4 L16 20.3 Z",
                ],
                &[],
            ),
            ToolGlyph::Camera => (
                &[
                    "M3 9 C3 7.6 3.6 7 5 7 L7.5 7 L9 4.8 L15 4.8 L16.5 7 L19 7 C20.4 7 21 7.6 21 9 L21 17.5 C21 18.9 20.4 19.5 19 19.5 L5 19.5 C3.6 19.5 3 18.9 3 17.5 Z M15.6 13 A3.6 3.6 0 1 1 8.4 13 A3.6 3.6 0 1 1 15.6 13 Z",
                ],
                &[],
            ),
            ToolGlyph::Grid => (
                &[],
                &[
                    "M5.5 3.5 L9 3.5 C10.2 3.5 11 4.3 11 5.5 L11 9 C11 10.2 10.2 11 9 11 L5.5 11 C4.3 11 3.5 10.2 3.5 9 L3.5 5.5 C3.5 4.3 4.3 3.5 5.5 3.5 Z",
                    "M15 3.5 L18.5 3.5 C19.7 3.5 20.5 4.3 20.5 5.5 L20.5 9 C20.5 10.2 19.7 11 18.5 11 L15 11 C13.8 11 13 10.2 13 9 L13 5.5 C13 4.3 13.8 3.5 15 3.5 Z",
                    "M5.5 13 L9 13 C10.2 13 11 13.8 11 15 L11 18.5 C11 19.7 10.2 20.5 9 20.5 L5.5 20.5 C4.3 20.5 3.5 19.7 3.5 18.5 L3.5 15 C3.5 13.8 4.3 13 5.5 13 Z",
                    "M15 13 L18.5 13 C19.7 13 20.5 13.8 20.5 15 L20.5 18.5 C20.5 19.7 19.7 20.5 18.5 20.5 L15 20.5 C13.8 20.5 13 19.7 13 18.5 L13 15 C13 13.8 13.8 13 15 13 Z",
                ],
            ),
            ToolGlyph::Photo => (
                &[
                    "M5.5 4.5 L18.5 4.5 C20.2 4.5 21 5.3 21 7 L21 17 C21 18.7 20.2 19.5 18.5 19.5 L5.5 19.5 C3.8 19.5 3 18.7 3 17 L3 7 C3 5.3 3.8 4.5 5.5 4.5 Z M3.5 17 L8.5 12 L12 15.5 L15.5 12.5 L20.5 17.2 M10 8.8 A1.5 1.5 0 1 1 7 8.8 A1.5 1.5 0 1 1 10 8.8 Z",
                ],
                &[],
            ),
            ToolGlyph::Speaker => (
                &["M16 9 C17.6 10.7 17.6 13.3 16 15 M18.8 6.4 C21.8 9.5 21.8 14.5 18.8 17.6"],
                &[
                    "M11.5 5.2 L7.2 8.8 L4.6 8.8 C3.5 8.8 2.8 9.5 2.8 10.6 L2.8 13.4 C2.8 14.5 3.5 15.2 4.6 15.2 L7.2 15.2 L11.5 18.8 C12.2 19.4 13.1 19 13.1 18 L13.1 6 C13.1 5 12.2 4.6 11.5 5.2 Z",
                ],
            ),
            ToolGlyph::Trash => (
                &[
                    "M4 6.5 L20 6.5 M9 6.5 L9 4.5 C9 3.6 9.4 3.2 10.3 3.2 L13.7 3.2 C14.6 3.2 15 3.6 15 4.5 L15 6.5 M6 6.5 L6.8 18.6 C6.9 20.1 7.6 20.8 9.1 20.8 L14.9 20.8 C16.4 20.8 17.1 20.1 17.2 18.6 L18 6.5 M10 10.5 L10.3 16.8 M14 10.5 L13.7 16.8",
                ],
                &[],
            ),
            ToolGlyph::Pencil => (
                &[
                    "M4 20 L5 15.5 L16 4.5 C16.8 3.7 18 3.7 18.8 4.5 L19.5 5.2 C20.3 6 20.3 7.2 19.5 8 L8.5 19 Z M14 6.5 L17.5 10",
                ],
                &[],
            ),
            ToolGlyph::Folder => (
                &[
                    "M3 7 C3 5.6 3.6 5 5 5 L8.6 5 C9.4 5 9.9 5.2 10.4 5.8 L11.6 7 L19 7 C20.4 7 21 7.6 21 9 L21 17 C21 18.4 20.4 19 19 19 L5 19 C3.6 19 3 18.4 3 17 Z",
                ],
                &[],
            ),
            ToolGlyph::Retake => (
                &[
                    "M3 9 C3 7.6 3.6 7 5 7 L7.5 7 L9 4.8 L15 4.8 L16.5 7 L19 7 C20.4 7 21 7.6 21 9 L21 17.5 C21 18.9 20.4 19.5 19 19.5 L5 19.5 C3.6 19.5 3 18.9 3 17.5 Z",
                ],
                &["M15.6 13 A3.6 3.6 0 1 1 8.4 13 A3.6 3.6 0 1 1 15.6 13 Z"],
            ),
            ToolGlyph::RoundCamera => (
                &[],
                &[
                    "M12 12 m-3 0 a3 3 0 1 1 6 0 a3 3 0 1 1 -6 0",
                    "M20 4 h-3.17 l-1.24 -1.35 c-0.37 -0.41 -0.91 -0.65 -1.47 -0.65 L9.88 2 c-0.56 0 -1.1 0.24 -1.48 0.65 L7.17 4 L4 4 c-1.1 0 -2 0.9 -2 2 v12 c0 1.1 0.9 2 2 2 h16 c1.1 0 2 -0.9 2 -2 L22 6 c0 -1.1 -0.9 -2 -2 -2 Z M12 17 c-2.76 0 -5 -2.24 -5 -5 s2.24 -5 5 -5 s5 2.24 5 5 s-2.24 5 -5 5 Z",
                ],
            ),
            ToolGlyph::RoundEditNote => (
                &[],
                &[
                    "M14 11 c0 0.55 -0.45 1 -1 1 H4 c-0.55 0 -1 -0.45 -1 -1 s0.45 -1 1 -1 h9 C13.55 10 14 10.45 14 11 Z M3 7 c0 0.55 0.45 1 1 1 h9 c0.55 0 1 -0.45 1 -1 s-0.45 -1 -1 -1 H4 C3.45 6 3 6.45 3 7 Z M10 15 c0 -0.55 -0.45 -1 -1 -1 H4 c-0.55 0 -1 0.45 -1 1 s0.45 1 1 1 h5 C9.55 16 10 15.55 10 15 Z M18.01 12.87 l0.71 -0.71 c0.39 -0.39 1.02 -0.39 1.41 0 l0.71 0.71 c0.39 0.39 0.39 1.02 0 1.41 l-0.71 0.71 L18.01 12.87 Z M17.3 13.58 l-5.16 5.16 C12.05 18.83 12 18.95 12 19.09 v1.41 c0 0.28 0.22 0.5 0.5 0.5 h1.41 c0.13 0 0.26 -0.05 0.35 -0.15 l5.16 -5.16 L17.3 13.58 Z",
                ],
            ),
            ToolGlyph::RoundGesture => (
                &[],
                &[
                    "M3.72 6.04 c0.47 0.46 1.21 0.48 1.71 0.06 c0.37 -0.32 0.69 -0.51 0.87 -0.43 c0.5 0.2 0 1.03 -0.3 1.52 c-0.25 0.42 -2.86 3.89 -2.86 6.31 c0 1.28 0.48 2.34 1.34 2.98 c0.75 0.56 1.74 0.73 2.64 0.46 c1.07 -0.31 1.95 -1.4 3.06 -2.77 c1.21 -1.49 2.83 -3.44 4.08 -3.44 c1.63 0 1.65 1.01 1.76 1.79 c-3.78 0.64 -5.38 3.67 -5.38 5.37 c0 1.7 1.44 3.09 3.21 3.09 c1.63 0 4.29 -1.33 4.69 -6.1 h1.21 c0.69 0 1.25 -0.56 1.25 -1.25 s-0.56 -1.25 -1.25 -1.25 h-1.22 c-0.15 -1.65 -1.09 -4.2 -4.03 -4.2 c-2.25 0 -4.18 1.91 -4.94 2.84 c-0.58 0.73 -2.06 2.48 -2.29 2.72 c-0.25 0.3 -0.68 0.84 -1.11 0.84 c-0.45 0 -0.72 -0.83 -0.36 -1.92 c0.35 -1.09 1.4 -2.86 1.85 -3.52 c0.78 -1.14 1.3 -1.92 1.3 -3.28 C8.95 3.69 7.31 3 6.44 3 c-1.09 0 -2.04 0.63 -2.7 1.22 c-0.53 0.48 -0.53 1.32 -0.02 1.82 Z M13.88 18.55 c-0.31 0 -0.74 -0.26 -0.74 -0.72 c0 -0.6 0.73 -2.2 2.87 -2.76 c-0.3 2.69 -1.43 3.48 -2.13 3.48 Z",
                ],
            ),
            ToolGlyph::RoundComment => (
                &[],
                &[
                    "M21.99 4 c0 -1.1 -0.89 -2 -1.99 -2 L4 2 c-1.1 0 -2 0.9 -2 2 v12 c0 1.1 0.9 2 2 2 h14 l4 4 l-0.01 -18 Z M17 14 L7 14 c-0.55 0 -1 -0.45 -1 -1 s0.45 -1 1 -1 h10 c0.55 0 1 0.45 1 1 s-0.45 1 -1 1 Z M17 11 L7 11 c-0.55 0 -1 -0.45 -1 -1 s0.45 -1 1 -1 h10 c0.55 0 1 0.45 1 1 s-0.45 1 -1 1 Z M17 8 L7 8 c-0.55 0 -1 -0.45 -1 -1 s0.45 -1 1 -1 h10 c0.55 0 1 0.45 1 1 s-0.45 1 -1 1 Z",
                ],
            ),
            ToolGlyph::RoundVoice => (
                &[],
                &[
                    "M9 9 m-4 0 a4 4 0 1 1 8 0 a4 4 0 1 1 -8 0",
                    "M9 15 c-2.67 0 -8 1.34 -8 4 v1 c0 0.55 0.45 1 1 1 h14 c0.55 0 1 -0.45 1 -1 v-1 c0 -2.66 -5.33 -4 -8 -4 Z M15.47 7.77 c0.32 0.79 0.32 1.67 0 2.46 c-0.19 0.47 -0.11 1 0.25 1.36 l0.03 0.03 c0.58 0.58 1.57 0.46 1.95 -0.27 c0.76 -1.45 0.76 -3.15 -0.02 -4.66 c-0.38 -0.74 -1.38 -0.88 -1.97 -0.29 l-0.01 0.01 c-0.34 0.35 -0.42 0.89 -0.23 1.36 Z M19.18 2.89 c-0.4 0.4 -0.46 1.02 -0.13 1.48 c1.97 2.74 1.96 6.41 -0.03 9.25 c-0.32 0.45 -0.25 1.07 0.14 1.46 l0.03 0.03 c0.49 0.49 1.32 0.45 1.74 -0.1 c2.75 -3.54 2.76 -8.37 0 -12.02 c-0.42 -0.55 -1.26 -0.59 -1.75 -0.1 Z",
                ],
            ),
            ToolGlyph::RoundNoteAdd => (
                &[],
                &[
                    "M14.59 2.59 c-0.38 -0.38 -0.89 -0.59 -1.42 -0.59 L6 2 c-1.1 0 -2 0.9 -2 2 v16 c0 1.1 0.89 2 1.99 2 L18 22 c1.1 0 2 -0.9 2 -2 L20 8.83 c0 -0.53 -0.21 -1.04 -0.59 -1.41 l-4.82 -4.83 Z M15 16 h-2 v2 c0 0.55 -0.45 1 -1 1 s-1 -0.45 -1 -1 v-2 L9 16 c-0.55 0 -1 -0.45 -1 -1 s0.45 -1 1 -1 h2 v-2 c0 -0.55 0.45 -1 1 -1 s1 0.45 1 1 v2 h2 c0.55 0 1 0.45 1 1 s-0.45 1 -1 1 Z M13 8 L13 3.5 L18.5 9 L14 9 c-0.55 0 -1 -0.45 -1 -1 Z",
                ],
            ),
            ToolGlyph::RoundMerge => (
                &[],
                &[
                    "M17.7 19.7 c0.39 -0.39 0.39 -1.02 0 -1.41 l-2.7 -2.7 L13.59 17 l2.7 2.7 c0.39 0.39 1.03 0.39 1.41 0 Z M8.71 8 H11 v5.59 l-4.71 4.7 c-0.39 0.39 -0.39 1.02 0 1.41 c0.39 0.39 1.02 0.39 1.41 0 l4.71 -4.7 c0.38 -0.38 0.59 -0.88 0.59 -1.41 V8 h2.29 c0.45 0 0.67 -0.54 0.35 -0.85 l-3.29 -3.29 c-0.2 -0.2 -0.51 -0.2 -0.71 0 L8.35 7.15 c-0.31 0.31 -0.09 0.85 0.36 0.85 Z",
                ],
            ),
            ToolGlyph::RoundGrid => (
                &[],
                &[
                    "M5 11 h4 c1.1 0 2 -0.9 2 -2 V5 c0 -1.1 -0.9 -2 -2 -2 H5 C3.9 3 3 3.9 3 5 v4 C3 10.1 3.9 11 5 11 Z",
                    "M5 21 h4 c1.1 0 2 -0.9 2 -2 v-4 c0 -1.1 -0.9 -2 -2 -2 H5 c-1.1 0 -2 0.9 -2 2 v4 C3 20.1 3.9 21 5 21 Z",
                    "M13 5 v4 c0 1.1 0.9 2 2 2 h4 c1.1 0 2 -0.9 2 -2 V5 c0 -1.1 -0.9 -2 -2 -2 h-4 C13.9 3 13 3.9 13 5 Z",
                    "M15 21 h4 c1.1 0 2 -0.9 2 -2 v-4 c0 -1.1 -0.9 -2 -2 -2 h-4 c-1.1 0 -2 0.9 -2 2 v4 C13 20.1 13.9 21 15 21 Z",
                ],
            ),
            ToolGlyph::RoundCrop => (
                &[],
                &[
                    "M17 15 h2 L19 7 c0 -1.1 -0.9 -2 -2 -2 L9 5 v2 h7 c0.55 0 1 0.45 1 1 v7 Z M8 17 c-0.55 0 -1 -0.45 -1 -1 L7 2 c0 -0.55 -0.45 -1 -1 -1 s-1 0.45 -1 1 v3 L2 5 c-0.55 0 -1 0.45 -1 1 s0.45 1 1 1 h3 v10 c0 1.1 0.9 2 2 2 h10 v3 c0 0.55 0.45 1 1 1 s1 -0.45 1 -1 v-3 h3 c0.55 0 1 -0.45 1 -1 s-0.45 -1 -1 -1 L8 17 Z",
                ],
            ),
            ToolGlyph::RoundCut => (
                &[],
                &[
                    "M9.64 7.64 c0.29 -0.62 0.42 -1.33 0.34 -2.09 c-0.19 -1.73 -1.54 -3.2 -3.26 -3.49 c-2.77 -0.48 -5.14 1.89 -4.66 4.65 c0.3 1.72 1.76 3.07 3.49 3.26 c0.76 0.08 1.46 -0.05 2.09 -0.34 L10 12 l-2.36 2.36 c-0.62 -0.29 -1.33 -0.42 -2.09 -0.34 c-1.73 0.19 -3.2 1.54 -3.49 3.26 c-0.48 2.77 1.89 5.13 4.65 4.65 c1.72 -0.3 3.07 -1.76 3.26 -3.49 c0.08 -0.76 -0.05 -1.46 -0.34 -2.09 L12 14 l7.59 7.59 c0.89 0.89 2.41 0.26 2.41 -1 v-0.01 c0 -0.37 -0.15 -0.73 -0.41 -1 L9.64 7.64 Z M6 8 c-1.1 0 -2 -0.89 -2 -2 s0.9 -2 2 -2 s2 0.89 2 2 s-0.9 2 -2 2 Z M6 20 c-1.1 0 -2 -0.89 -2 -2 s0.9 -2 2 -2 s2 0.89 2 2 s-0.9 2 -2 2 Z M12 12.5 c-0.28 0 -0.5 -0.22 -0.5 -0.5 s0.22 -0.5 0.5 -0.5 s0.5 0.22 0.5 0.5 s-0.22 0.5 -0.5 0.5 Z M19.59 2.41 L13 9 l2 2 l6.59 -6.59 c0.26 -0.26 0.41 -0.62 0.41 -1 L22 3.4 c0 -1.25 -1.52 -1.88 -2.41 -0.99 Z",
                ],
            ),
            ToolGlyph::RoundFolderZip => (
                &[],
                &[
                    "M20 6 h-8 l-1.41 -1.41 C10.21 4.21 9.7 4 9.17 4 H4 C2.9 4 2.01 4.9 2.01 6 L2 18 c0 1.1 0.9 2 2 2 h16 c1.1 0 2 -0.9 2 -2 V8 C22 6.9 21.1 6 20 6 Z M18 12 h-2 v2 h2 v2 h-2 v2 h-2 v-2 h2 v-2 h-2 v-2 h2 v-2 h-2 V8 h2 v2 h2 V12 Z",
                ],
            ),
            ToolGlyph::RoundUpload => (
                &[],
                &[
                    "M7.4 10 h1.59 v5 c0 0.55 0.45 1 1 1 h4 c0.55 0 1 -0.45 1 -1 v-5 h1.59 c0.89 0 1.34 -1.08 0.71 -1.71 L12.7 3.7 c-0.39 -0.39 -1.02 -0.39 -1.41 0 L6.7 8.29 C6.07 8.92 6.51 10 7.4 10 Z M5 19 c0 0.55 0.45 1 1 1 h12 c0.55 0 1 -0.45 1 -1 s-0.45 -1 -1 -1 H6 C5.45 18 5 18.45 5 19 Z",
                ],
            ),
            ToolGlyph::RoundLock => (
                &[],
                &[
                    "M18 8 h-1 L17 6 c0 -2.76 -2.24 -5 -5 -5 S7 3.24 7 6 v2 L6 8 c-1.1 0 -2 0.9 -2 2 v10 c0 1.1 0.9 2 2 2 h12 c1.1 0 2 -0.9 2 -2 L20 10 c0 -1.1 -0.9 -2 -2 -2 Z M12 17 c-1.1 0 -2 -0.9 -2 -2 s0.9 -2 2 -2 s2 0.9 2 2 s-0.9 2 -2 2 Z M9 8 L9 6 c0 -1.66 1.34 -3 3 -3 s3 1.34 3 3 v2 L9 8 Z",
                ],
            ),
            ToolGlyph::RoundPhotos => (
                &[],
                &[
                    "M22 16 L22 4 c0 -1.1 -0.9 -2 -2 -2 L8 2 c-1.1 0 -2 0.9 -2 2 v12 c0 1.1 0.9 2 2 2 h12 c1.1 0 2 -0.9 2 -2 Z M11.4 12.53 l1.63 2.18 l2.58 -3.22 c0.2 -0.25 0.58 -0.25 0.78 0 l2.96 3.7 c0.26 0.33 0.03 0.81 -0.39 0.81 L9 16 c-0.41 0 -0.65 -0.47 -0.4 -0.8 l2 -2.67 c0.2 -0.26 0.6 -0.26 0.8 0 Z M2 7 v13 c0 1.1 0.9 2 2 2 h13 c0.55 0 1 -0.45 1 -1 s-0.45 -1 -1 -1 L5 20 c-0.55 0 -1 -0.45 -1 -1 L4 7 c0 -0.55 -0.45 -1 -1 -1 s-1 0.45 -1 1 Z",
                ],
            ),
            ToolGlyph::RoundQrScanner => (
                &[],
                &[
                    "M9.5 6.5 v3 h-3 v-3 H9.5 M11 5 H5 v6 h6 V5 L11 5 Z M9.5 14.5 v3 h-3 v-3 H9.5 M11 13 H5 v6 h6 V13 L11 13 Z M17.5 6.5 v3 h-3 v-3 H17.5 M19 5 h-6 v6 h6 V5 L19 5 Z M13 13 h1.5 v1.5 H13 V13 Z M14.5 14.5 H16 V16 h-1.5 V14.5 Z M16 13 h1.5 v1.5 H16 V13 Z M13 16 h1.5 v1.5 H13 V16 Z M14.5 17.5 H16 V19 h-1.5 V17.5 Z M16 16 h1.5 v1.5 H16 V16 Z M17.5 14.5 H19 V16 h-1.5 V14.5 Z M17.5 17.5 H19 V19 h-1.5 V17.5 Z M21 7 L21 7 c-0.55 0 -1 -0.45 -1 -1 V4 h-2 c-0.55 0 -1 -0.45 -1 -1 v0 c0 -0.55 0.45 -1 1 -1 h3 c0.55 0 1 0.45 1 1 v3 C22 6.55 21.55 7 21 7 Z M22 21 v-3 c0 -0.55 -0.45 -1 -1 -1 h0 c-0.55 0 -1 0.45 -1 1 v2 h-2 c-0.55 0 -1 0.45 -1 1 v0 c0 0.55 0.45 1 1 1 h3 C21.55 22 22 21.55 22 21 Z M3 22 h3 c0.55 0 1 -0.45 1 -1 v0 c0 -0.55 -0.45 -1 -1 -1 H4 v-2 c0 -0.55 -0.45 -1 -1 -1 h0 c-0.55 0 -1 0.45 -1 1 v3 C2 21.55 2.45 22 3 22 Z M2 3 v3 c0 0.55 0.45 1 1 1 h0 c0.55 0 1 -0.45 1 -1 V4 h2 c0.55 0 1 -0.45 1 -1 v0 c0 -0.55 -0.45 -1 -1 -1 H3 C2.45 2 2 2.45 2 3 Z",
                ],
            ),
        };
        Shape { strokes, fills }
    }

    /// Width of the picture over its height: a turned glyph needs a larger
    /// square than the grid it is drawn on.
    pub fn canvas(turn: i32) -> f32 {
        if turn == 0 { 24.0 } else { 28.0 }
    }

    /// Pixels of a white mask, `scale` pixels per grid point, turned by
    /// `turn` degrees about the center of the grid.
    fn rasterize(self, scale: f32, turn: i32) -> (Vec<u8>, u32, u32) {
        let s = self.shape();
        let side = Self::canvas(turn);
        let n = (side * scale).ceil() as u32;
        let t = if turn == 0 {
            Transform::scale(scale, scale)
        } else {
            // Built by hand: chaining translate and rotate with `then` moves the glyph off centre.
            let (sin, cos) = (turn as f32).to_radians().sin_cos();
            let mid = side * 0.5;
            Transform::new(
                cos * scale,
                sin * scale,
                -sin * scale,
                cos * scale,
                (mid - 12.0 * cos + 12.0 * sin) * scale,
                (mid - 12.0 * sin - 12.0 * cos) * scale,
            )
        };
        let mut coverage = vec![0u8; (n * n) as usize];
        let mut merge = |buf: &[u8]| {
            for (c, b) in coverage.iter_mut().zip(buf) {
                *c = (*c).max(*b);
            }
        };
        for path in s.strokes {
            let mut buf = vec![0u8; (n * n) as usize];
            Mask::new(*path)
                .size(n, n)
                .transform(Some(t))
                .style(Stroke::new(if turn == 0 { 2.0 } else { 2.9 }).cap(Cap::Round).join(Join::Round))
                .render_into(&mut buf, None);
            merge(&buf);
        }
        for path in s.fills {
            let mut buf = vec![0u8; (n * n) as usize];
            Mask::new(*path).size(n, n).transform(Some(t)).style(Fill::NonZero).render_into(&mut buf, None);
            merge(&buf);
        }
        let mut rgba = Vec::with_capacity(coverage.len() * 4);
        for c in coverage {
            rgba.extend_from_slice(&[255, 255, 255, c]);
        }
        (rgba, n, n)
    }
}

/// The uploaded masks, kept in the context.
type Cache = HashMap<(ToolGlyph, i32), ImageId>;

/// The image of `glyph` turned by `turn` degrees, uploaded on first use.
pub fn image(ctx: &mut Context, glyph: ToolGlyph, turn: i32) -> ImageId {
    let id = Id::new("artefact tool glyphs");
    // Moved out and back, so the cache is not copied every time a glyph is drawn.
    let mut cache: Cache = ctx.take(id);
    let image = *cache.entry((glyph, turn)).or_insert_with(|| {
        let (rgba, w, h) = glyph.rasterize(4.0 * ctx.pixels_per_point.max(2.0), turn);
        ctx.add_image(w, h, rgba)
    });
    ctx.set(id, cache);
    image
}

/// Draws `glyph` `size` points tall, centered on `center`, in `color`.
pub fn draw(ui: &mut Ui, center: Vec2, size: f32, glyph: ToolGlyph, color: Color) {
    let img = image(ui.ctx, glyph, 0);
    let rect = Rect::from_center_size(center, Vec2::splat(size));
    ui.painter().image(rect, 0.0, img, rust_glass::rect(0.0, 0.0, 1.0, 1.0), color);
}
