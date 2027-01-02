//! The viewer's glyphs the library's `Icon` does not have (the tools of the
//! dock, a wrench, a printer...), as vector paths on a 24 point grid, in
//! Lucide's style: drawn with rust-glass's paths, so they stay sharp at any
//! size and can turn (the wrench of More tools turns while its menu is out).
//!
//! The paths are SVG path data, parsed once per glyph.

use std::collections::HashMap;

use rust_glass::path::{FillRule, LineCap, LineJoin, Path, Stroke, Transform};
use rust_glass::prelude::*;

/// A glyph of the viewer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Glyph {
    Back,
    Search,
    Share,
    More,
    Undo,
    Redo,
    /// Edit PDF: a file with a pen.
    FilePen,
    /// Comment: a speech bubble with lines.
    Comment,
    Highlighter,
    /// Draw: a pen on a line.
    Pen,
    Signature,
    Wrench,
    FileOutput,
    Combine,
    Archive,
    Lock,
    Grid,
    Crop,
    ScanText,
    FilePlus,
    Type,
    Camera,
    Speech,
    Presentation,
    Printer,
    SaveAs,
    Sliders,
    Star,
    Bookmark,
    BookOpen,
    Moon,
    Pages,
    Info,
    Close,
    Check,
    ChevronUp,
    ChevronDown,
    Copy,
    Hash,
    Page,
    Columns,
    Paperclip,
    Folder,
    Ruler,
    Link,
    Plus,
    Minus,
    ImagePlus,
    CommentPlus,
    /// Thumbnails: a window with a column on its leading side.
    Sidebar,
    /// Format: a paint brush.
    Brush,
    /// Markup: a nib in a circle.
    Markup,
    /// Fill & Sign: a field with a pen over it.
    FormFill,
    /// Edit Text: a T with a pen.
    EditText,
    /// Info on a bar: a bare i.
    InfoMark,
    /// Share on a bar: a tray with an arrow out of it.
    ShareBox,
    /// Back on a bar: a heavier chevron, a little left of the middle.
    BackBar,
    /// Find on a bar: a ring and a heavier handle.
    Magnifier,
    /// Two circles and their lines: a checklist.
    Checklist,
    /// "Aa": text styles.
    TextFormat,
    /// A column's filter: a funnel.
    Funnel,
}

impl Glyph {
    /// SVG path data on a 24 grid, stroked 2 wide with round ends. A path that
    /// starts with `F ` is filled; with `w0.8 ` it is stroked 0.8 times as wide.
    fn data(self) -> &'static [&'static str] {
        match self {
            Glyph::Back => &["M15 18 L9 12 L15 6"],
            Glyph::Search => &["M11 3 A8 8 0 1 0 11 19 A8 8 0 1 0 11 3 Z", "M21 21 L16.65 16.65"],
            Glyph::Share => &[
                "M18 2 A3 3 0 1 0 18 8 A3 3 0 1 0 18 2 Z",
                "M6 9 A3 3 0 1 0 6 15 A3 3 0 1 0 6 9 Z",
                "M18 16 A3 3 0 1 0 18 22 A3 3 0 1 0 18 16 Z",
                "M8.59 13.51 L15.42 17.49",
                "M15.41 6.51 L8.59 10.49",
            ],
            Glyph::More => &[
                "M12 11 A1 1 0 1 0 12 13 A1 1 0 1 0 12 11 Z",
                "M19 11 A1 1 0 1 0 19 13 A1 1 0 1 0 19 11 Z",
                "M5 11 A1 1 0 1 0 5 13 A1 1 0 1 0 5 11 Z",
            ],
            Glyph::Undo => {
                &["M9 14 L4 9 L9 4", "M4 9 L14.5 9 A5.5 5.5 0 0 1 20 14.5 A5.5 5.5 0 0 1 14.5 20 L11 20"]
            }
            Glyph::Redo => {
                &["M15 14 L20 9 L15 4", "M20 9 L9.5 9 A5.5 5.5 0 0 0 4 14.5 A5.5 5.5 0 0 0 9.5 20 L13 20"]
            }
            Glyph::FilePen => &[
                "M12.5 22 L18 22 A2 2 0 0 0 20 20 L20 7 L15 2 L6 2 A2 2 0 0 0 4 4 L4 13.5",
                "M14 2 L14 8 L20 8",
                "M10.42 12.61 A2.1 2.1 0 1 1 13.39 15.58 L7.95 21 L4 22 L4.99 18.05 Z",
            ],
            Glyph::Comment => &[
                "M21 15 A2 2 0 0 1 19 17 L7 17 L3 21 L3 5 A2 2 0 0 1 5 3 L19 3 A2 2 0 0 1 21 5 Z",
                "M13 8 L7 8",
                "M17 12 L7 12",
            ],
            Glyph::Highlighter => &[
                "M9 11 L3 17 L3 20 L12 20 L15 17",
                "M22 12 L17.4 16.6 A2 2 0 0 1 14.6 16.6 L9.4 11.4 A2 2 0 0 1 9.4 8.6 L14 4",
            ],
            Glyph::Pen => &["M12 20 L21 20", "M16.5 3.5 A2.12 2.12 0 0 1 19.5 6.5 L7 19 L3 20 L4 16 Z"],
            Glyph::Signature => &[
                "M3 17 C5 15 7 9 9 9 C11 9 8 17 10 17 C12 17 13 12 14.5 12 C16 12 15 16 16.5 16 C18 16 19 14 21 14",
                "M3 21 L21 21",
            ],
            Glyph::Wrench => &[
                "M14.7 6.3 A1 1 0 0 0 14.7 7.7 L16.3 9.3 A1 1 0 0 0 17.7 9.3 L21.47 5.53 A6 6 0 0 1 13.53 13.47 L6.62 20.38 A2.12 2.12 0 0 1 3.62 17.38 L10.53 10.47 A6 6 0 0 1 18.47 2.53 Z",
            ],
            Glyph::FileOutput => &[
                "M14 2 L6 2 A2 2 0 0 0 4 4 L4 20 A2 2 0 0 0 6 22 L18 22 A2 2 0 0 0 20 20 L20 8 Z",
                "M14 2 L14 8 L20 8",
                "M8 15 L15 15",
                "M12 12 L15 15 L12 18",
            ],
            Glyph::Combine => &["M3 3 L13 3 L13 13 L3 13 Z", "M11 11 L21 11 L21 21 L11 21 Z"],
            Glyph::Archive => &[
                "M3 3 L21 3 L21 8 L3 8 Z",
                "M5 8 L5 19 A2 2 0 0 0 7 21 L17 21 A2 2 0 0 0 19 19 L19 8",
                "M10 12 L14 12",
            ],
            Glyph::Lock => &[
                "M5 11 L19 11 A2 2 0 0 1 21 13 L21 20 A2 2 0 0 1 19 22 L5 22 A2 2 0 0 1 3 20 L3 13 A2 2 0 0 1 5 11 Z",
                "M7 11 L7 7 A5 5 0 0 1 17 7 L17 11",
            ],
            Glyph::Grid => &[
                "M3 3 L10 3 L10 10 L3 10 Z",
                "M14 3 L21 3 L21 10 L14 10 Z",
                "M14 14 L21 14 L21 21 L14 21 Z",
                "M3 14 L10 14 L10 21 L3 21 Z",
            ],
            Glyph::Crop => &["M6 2 L6 16 A2 2 0 0 0 8 18 L22 18", "M18 22 L18 8 A2 2 0 0 0 16 6 L2 6"],
            Glyph::ScanText => &[
                "M3 7 L3 5 A2 2 0 0 1 5 3 L7 3",
                "M17 3 L19 3 A2 2 0 0 1 21 5 L21 7",
                "M21 17 L21 19 A2 2 0 0 1 19 21 L17 21",
                "M7 21 L5 21 A2 2 0 0 1 3 19 L3 17",
                "M7 8 L15 8",
                "M7 12 L17 12",
                "M7 16 L13 16",
            ],
            Glyph::FilePlus => &[
                "M14 2 L6 2 A2 2 0 0 0 4 4 L4 20 A2 2 0 0 0 6 22 L18 22 A2 2 0 0 0 20 20 L20 8 Z",
                "M14 2 L14 8 L20 8",
                "M12 18 L12 12",
                "M9 15 L15 15",
            ],
            Glyph::Type => &["M4 7 L4 4 L20 4 L20 7", "M9 20 L15 20", "M12 4 L12 20"],
            Glyph::Camera => &[
                "M14.5 4 L9.5 4 L7 7 L4 7 A2 2 0 0 0 2 9 L2 18 A2 2 0 0 0 4 20 L20 20 A2 2 0 0 0 22 18 L22 9 A2 2 0 0 0 20 7 L17 7 Z",
                "M12 10 A3 3 0 1 0 12 16 A3 3 0 1 0 12 10 Z",
            ],
            Glyph::Speech => &[
                "M8.8 20 L8.8 20 C6 18.2 4 15.4 4 12 A8 8 0 0 1 20 12",
                "M12 8 A4 4 0 1 0 12 16",
                "M19 15 L22 18",
                "M17 18 L19 22",
            ],
            Glyph::Presentation => &[
                "M2 3 L22 3",
                "M3 3 L3 14 A2 2 0 0 0 5 16 L19 16 A2 2 0 0 0 21 14 L21 3",
                "M7 21 L12 16 L17 21",
            ],
            Glyph::Printer => &[
                "M6 9 L6 2 L18 2 L18 9",
                "M6 18 L4 18 A2 2 0 0 1 2 16 L2 11 A2 2 0 0 1 4 9 L20 9 A2 2 0 0 1 22 11 L22 16 A2 2 0 0 1 20 18 L18 18",
                "M6 14 L18 14 L18 22 L6 22 Z",
            ],
            Glyph::SaveAs => &[
                "M15.2 3 A2 2 0 0 1 16.6 3.6 L20.4 7.4 A2 2 0 0 1 21 8.8 L21 19 A2 2 0 0 1 19 21 L5 21 A2 2 0 0 1 3 19 L3 5 A2 2 0 0 1 5 3 Z",
                "M17 21 L17 14 L7 14 L7 21",
                "M7 3 L7 8 L15 8",
            ],
            Glyph::Sliders => &[
                "M21 4 L14 4",
                "M10 4 L3 4",
                "M21 12 L12 12",
                "M8 12 L3 12",
                "M21 20 L16 20",
                "M12 20 L3 20",
                "M14 2 L14 6",
                "M8 10 L8 14",
                "M16 18 L16 22",
            ],
            Glyph::Star => &[
                "M12 2 L15.09 8.26 L22 9.27 L17 14.14 L18.18 21.02 L12 17.77 L5.82 21.02 L7 14.14 L2 9.27 L8.91 8.26 Z",
            ],
            Glyph::Bookmark => &["M19 21 L12 17 L5 21 L5 5 A2 2 0 0 1 7 3 L17 3 A2 2 0 0 1 19 5 Z"],
            Glyph::BookOpen => &[
                "M12 7 L12 21",
                "M3 18 A1 1 0 0 1 2 17 L2 4 A1 1 0 0 1 3 3 L8 3 A4 4 0 0 1 12 7 A4 4 0 0 1 16 3 L21 3 A1 1 0 0 1 22 4 L22 17 A1 1 0 0 1 21 18 L15 18 A3 3 0 0 0 12 21 A3 3 0 0 0 9 18 Z",
            ],
            Glyph::Moon => &["M12 3 A6 6 0 0 0 21 12 A9 9 0 1 1 12 3 Z"],
            Glyph::Pages => &[
                "M8 2 L18 2 A2 2 0 0 1 20 4 L20 16 A2 2 0 0 1 18 18 L8 18 A2 2 0 0 1 6 16 L6 4 A2 2 0 0 1 8 2 Z",
                "M6 6 L5 6 A2 2 0 0 0 3 8 L3 20 A2 2 0 0 0 5 22 L15 22 A2 2 0 0 0 17 20 L17 18",
            ],
            Glyph::Info => {
                &["M12 2 A10 10 0 1 0 12 22 A10 10 0 1 0 12 2 Z", "M12 16 L12 12", "M12 8 L12.01 8"]
            }
            Glyph::Close => &["M18 6 L6 18", "M6 6 L18 18"],
            Glyph::Check => &["M20 6 L9 17 L4 12"],
            Glyph::ChevronUp => &["M18 15 L12 9 L6 15"],
            Glyph::ChevronDown => &["M6 9 L12 15 L18 9"],
            Glyph::Copy => &[
                "M10 8 L20 8 A2 2 0 0 1 22 10 L22 20 A2 2 0 0 1 20 22 L10 22 A2 2 0 0 1 8 20 L8 10 A2 2 0 0 1 10 8 Z",
                "M4 16 A2 2 0 0 1 2 14 L2 4 A2 2 0 0 1 4 2 L14 2 A2 2 0 0 1 16 4",
            ],
            Glyph::Hash => &["M4 9 L20 9", "M4 15 L20 15", "M10 3 L8 21", "M16 3 L14 21"],
            Glyph::Page => &[
                "M14 2 L6 2 A2 2 0 0 0 4 4 L4 20 A2 2 0 0 0 6 22 L18 22 A2 2 0 0 0 20 20 L20 8 Z",
                "M14 2 L14 8 L20 8",
            ],
            Glyph::Columns => &["M5 3 L19 3 A2 2 0 0 1 21 5 L21 19 A2 2 0 0 1 19 21 L5 21 A2 2 0 0 1 3 19 L3 5 A2 2 0 0 1 5 3 Z", "M12 3 L12 21"],
            Glyph::Paperclip => &["M16 6 L8 14.6 A2 2 0 0 0 10.9 17.4 L19.3 9 A4 4 0 0 0 13.6 3.3 L5.2 11.7 A6 6 0 0 0 13.7 20.2 L21 13"],
            Glyph::Folder => &["M20 20 A2 2 0 0 0 22 18 L22 8 A2 2 0 0 0 20 6 L12 6 L9.5 3 L4 3 A2 2 0 0 0 2 5 L2 18 A2 2 0 0 0 4 20 Z"],
            Glyph::Ruler => &[
                "M21.3 15.3 A2.4 2.4 0 0 1 21.3 18.7 L18.7 21.3 A2.4 2.4 0 0 1 15.3 21.3 L2.7 8.7 A2.4 2.4 0 0 1 2.7 5.3 L5.3 2.7 A2.4 2.4 0 0 1 8.7 2.7 Z",
                "M14.5 12.5 L16.5 10.5",
                "M11.5 9.5 L13.5 7.5",
                "M8.5 6.5 L10.5 4.5",
                "M17.5 15.5 L19.5 13.5",
            ],
            Glyph::Link => &[
                "M10 13 A5 5 0 0 0 17.54 13.54 L20.54 10.54 A5 5 0 0 0 13.47 3.47 L11.75 5.18",
                "M14 11 A5 5 0 0 0 6.46 10.46 L3.46 13.46 A5 5 0 0 0 10.53 20.53 L12.24 18.82",
            ],
            Glyph::Plus => &["M5 12 L19 12", "M12 5 L12 19"],
            Glyph::Minus => &["M5 12 L19 12"],
            Glyph::ImagePlus => &[
                "M16 5 L22 5",
                "M19 2 L19 8",
                "M21 11.5 L21 19 A2 2 0 0 1 19 21 L5 21 A2 2 0 0 1 3 19 L3 5 A2 2 0 0 1 5 3 L12.5 3",
                "M21 15 L17.9 11.9 A2 2 0 0 0 15.1 11.9 L6 21",
                "M9 7 A2 2 0 1 0 9 11 A2 2 0 1 0 9 7 Z",
            ],
            Glyph::CommentPlus => &[
                "M21 15 A2 2 0 0 1 19 17 L7 17 L3 21 L3 5 A2 2 0 0 1 5 3 L19 3 A2 2 0 0 1 21 5 Z",
                "M9 10 L15 10",
                "M12 7 L12 13",
            ],
            Glyph::Sidebar => &[
                "M5.69 5.6 L18.67 5.6 A3.29 3.29 0 0 1 21.96 8.89 L21.96 16.88 A3.29 3.29 0 0 1 18.67 20.17 L5.69 20.17 A3.29 3.29 0 0 1 2.4 16.88 L2.4 8.89 A3.29 3.29 0 0 1 5.69 5.6 Z",
                "M8.84 5.6 L8.84 20.17",
                "w0.65 M5.24 9.11 L6.67 9.11",
                "w0.65 M5.24 11.33 L6.67 11.33",
                "w0.65 M5.24 13.77 L6.67 13.77",
            ],
            Glyph::BackBar => &["M14.1 5.78 L8.13 12 L14.1 18.22"],
            Glyph::Checklist => &[
                "M5.5 3 A3.5 3.5 0 1 0 5.5 10 A3.5 3.5 0 1 0 5.5 3 Z",
                "M5.5 14 A3.5 3.5 0 1 0 5.5 21 A3.5 3.5 0 1 0 5.5 14 Z",
                "M13 6.5 L21 6.5",
                "M13 17.5 L21 17.5",
            ],
            Glyph::TextFormat => &[
                "M2 19 L7.5 5 L13 19",
                "M4.2 14 L10.8 14",
                "M18.5 11 A4 4 0 1 0 18.5 19 A4 4 0 1 0 18.5 11 Z",
                "M22.5 11 L22.5 19",
            ],
            Glyph::Markup => &[
                "M12 3.81 A8.42 8.42 0 1 0 12 20.65 A8.42 8.42 0 1 0 12 3.81 Z",
                "F M12 7.72 L15.35 14.14 L8.65 14.14 Z",
                "w0.8 M8.84 14.0 L8.37 19.83",
                "w0.8 M15.16 14.0 L15.63 19.83",
            ],
            Glyph::FormFill => &[
                "M17.77 8.91 L3.1 8.91 A2.23 2.23 0 0 0 0.87 11.14 L0.87 16.99 A2.23 2.23 0 0 0 3.1 19.22 L18.43 19.22 A2.23 2.23 0 0 0 20.66 16.99 L20.66 10.97",
                "F M4.37 12.83 A1.03 1.03 0 1 0 4.37 14.89 A1.03 1.03 0 1 0 4.37 12.83 Z",
                "F M7.67 12.83 A1.03 1.03 0 1 0 7.67 14.89 A1.03 1.03 0 1 0 7.67 12.83 Z",
                "F M11.38 12.83 A1.03 1.03 0 1 0 11.38 14.89 A1.03 1.03 0 1 0 11.38 12.83 Z",
                "w1.1 M14.89 14.31 L21.24 7.38",
                "w1.3 M22.97 5.48 L23.88 4.66",
            ],
            Glyph::EditText => &[
                "M2.5 5 L14.5 5",
                "M8.5 5 L8.5 19.5",
                "w1.1 M12.4 18.9 L19.0 12.3",
                "w1.3 M20.5 10.8 L21.3 10.0",
            ],
            Glyph::Brush => &[
                "M18.4 2.9 A2 2 0 0 1 21.2 5.7 L13 14.4 L9.8 11.2 Z",
                "M9.8 11.4 C6.8 11.2 5.6 13.4 5.5 15.6 C5.4 17.4 4.3 18.6 3 19.2 C4.9 20.8 11.9 21.6 12.8 15.9 L12.9 14.3",
            ],
            Glyph::InfoMark => &[
                "M8.62 10 L12.22 10 L12.22 19.78",
                "M8.44 19.78 L15.56 19.78",
                "F M11.78 3.11 A1.56 1.56 0 1 0 11.78 6.23 A1.56 1.56 0 1 0 11.78 3.11 Z",
            ],
            Glyph::ShareBox => &[
                "M12 14.2 L12 3.18",
                "M8.78 5.89 L12 3.18 L15.22 5.89",
                "M9.24 8.4 L7.63 8.4 A2.2 2.2 0 0 0 5.43 10.6 L5.43 18.49 A2.2 2.2 0 0 0 7.63 20.69 L16.37 20.69 A2.2 2.2 0 0 0 18.57 18.49 L18.57 10.6 A2.2 2.2 0 0 0 16.37 8.4 L14.76 8.4",
            ],
            Glyph::Magnifier => &["M10.5 3.35 A7 7 0 1 0 10.5 17.35 A7 7 0 1 0 10.5 3.35 Z", "w1.3 M15.45 15.3 L20.4 20.6"],
            Glyph::Funnel => &["M3.4 4.6 L20.6 4.6 L13.7 12.7 L13.7 19.1 L10.3 21.0 L10.3 12.7 Z"],
        }
    }

    /// The name a screen reader says, for a glyph that stands alone.
    pub fn name(self) -> &'static str {
        match self {
            Glyph::Back => "Back",
            Glyph::Checklist => "Checklist",
            Glyph::TextFormat => "Format",
            Glyph::Search => "Find in document",
            Glyph::Share => "Share",
            Glyph::More => "More options",
            Glyph::Undo => "Undo",
            Glyph::Redo => "Redo",
            Glyph::Wrench => "More tools",
            Glyph::Close => "Close",
            _ => "",
        }
    }
}

/// The parsed paths with their weight (0 for a filled one), kept in the
/// context.
type Cache = HashMap<Glyph, std::rc::Rc<Vec<(Path, f32)>>>;

fn paths(ctx: &mut Context, glyph: Glyph) -> std::rc::Rc<Vec<(Path, f32)>> {
    let id = Id::new("viewer glyph paths");
    let mut cache: Cache = ctx.take(id);
    let parse_all = || std::rc::Rc::new(glyph.data().iter().map(|d| styled(d)).collect());
    let out = cache.entry(glyph).or_insert_with(parse_all).clone();
    ctx.set(id, cache);
    out
}

/// A path of [`Glyph::data`] and its weight: 0 for `F `, the number of `w…`.
fn styled(d: &str) -> (Path, f32) {
    if let Some(rest) = d.strip_prefix("F ") {
        return (parse(rest), 0.0);
    }
    if let Some(rest) = d.strip_prefix('w')
        && let Some((k, path)) = rest.split_once(' ')
    {
        return (parse(path), k.parse().unwrap_or(1.0));
    }
    (parse(d), 1.0)
}

/// Draws `glyph` `size` points across, centered on `center`, turned by
/// `turn` radians, on `layer`'s painter `p`.
pub fn draw(ui: &mut Ui, center: Vec2, size: f32, glyph: Glyph, color: Color, turn: f32) {
    stroked(ui, center, size, glyph, color, turn, size / 12.0);
}

/// [`draw`] with lines `weight` points wide, whatever the size.
pub fn stroked(ui: &mut Ui, center: Vec2, size: f32, glyph: Glyph, color: Color, turn: f32, weight: f32) {
    let paths = paths(ui.ctx, glyph);
    let k = size / 24.0;
    let t = Transform::translate(vec2(-12.0, -12.0))
        .then(Transform::rotate(turn))
        .then(Transform::scale(k))
        .then_translate(center);
    let mut p = ui.painter();
    for (path, w) in paths.iter() {
        if *w == 0.0 {
            p.fill_path_transformed(path, t, FillRule::NonZero, color);
        } else {
            let pen = Stroke::new(weight * w / k.max(0.01)).cap(LineCap::Round).join(LineJoin::Round);
            p.stroke_path_transformed(path, t, &pen, color);
        }
    }
}

// ------------------------------------------------------------------ parsing

/// Parses SVG path data with M, L, H, V, C, Q, A and Z (absolute or
/// relative) into a path.
pub fn parse(d: &str) -> Path {
    let mut path = Path::new();
    let mut nums: Vec<f32> = Vec::new();
    let mut cmd = ' ';
    let mut cur = Vec2::ZERO;
    let mut start = Vec2::ZERO;
    let bytes = d.as_bytes();
    let mut i = 0;
    let flush = |cmd: char, nums: &mut Vec<f32>, cur: &mut Vec2, start: &mut Vec2, path: &mut Path| {
        let rel = cmd.is_ascii_lowercase();
        let base = |c: &Vec2| if rel { *c } else { Vec2::ZERO };
        match cmd.to_ascii_uppercase() {
            'M' => {
                for (k, pair) in nums.chunks_exact(2).enumerate() {
                    let p = base(cur) + vec2(pair[0], pair[1]);
                    if k == 0 {
                        path.move_to(p);
                        *start = p;
                    } else {
                        path.line_to(p);
                    }
                    *cur = p;
                }
            }
            'L' => {
                for pair in nums.chunks_exact(2) {
                    let p = base(cur) + vec2(pair[0], pair[1]);
                    path.line_to(p);
                    *cur = p;
                }
            }
            'H' => {
                for x in nums.iter() {
                    let p = vec2(if rel { cur.x + x } else { *x }, cur.y);
                    path.line_to(p);
                    *cur = p;
                }
            }
            'V' => {
                for y in nums.iter() {
                    let p = vec2(cur.x, if rel { cur.y + y } else { *y });
                    path.line_to(p);
                    *cur = p;
                }
            }
            'C' => {
                for c in nums.chunks_exact(6) {
                    let b = base(cur);
                    let (c1, c2, p) = (b + vec2(c[0], c[1]), b + vec2(c[2], c[3]), b + vec2(c[4], c[5]));
                    path.cubic_to(c1, c2, p);
                    *cur = p;
                }
            }
            'Q' => {
                for c in nums.chunks_exact(4) {
                    let b = base(cur);
                    let (c1, p) = (b + vec2(c[0], c[1]), b + vec2(c[2], c[3]));
                    path.quad_to(c1, p);
                    *cur = p;
                }
            }
            'A' => {
                for a in nums.chunks_exact(7) {
                    let p = base(cur) + vec2(a[5], a[6]);
                    arc_to(path, *cur, vec2(a[0], a[1]), a[3] != 0.0, a[4] != 0.0, p);
                    *cur = p;
                }
            }
            'Z' => {
                path.close();
                *cur = *start;
            }
            _ => {}
        }
        nums.clear();
    };
    while i < bytes.len() {
        let c = bytes[i] as char;
        if c.is_ascii_alphabetic() {
            flush(cmd, &mut nums, &mut cur, &mut start, &mut path);
            cmd = c;
            if c == 'Z' || c == 'z' {
                flush(cmd, &mut nums, &mut cur, &mut start, &mut path);
                cmd = ' ';
            }
            i += 1;
        } else if c == '-' || c == '.' || c.is_ascii_digit() {
            let s = i;
            i += 1;
            let mut dot = c == '.';
            while i < bytes.len() {
                let ch = bytes[i] as char;
                if ch.is_ascii_digit() || (ch == '.' && !dot) {
                    dot |= ch == '.';
                    i += 1;
                } else {
                    break;
                }
            }
            nums.push(d[s..i].parse().unwrap_or(0.0));
        } else {
            i += 1;
        }
    }
    flush(cmd, &mut nums, &mut cur, &mut start, &mut path);
    path
}

/// An elliptical arc from `from` to `to` (SVG's endpoint form, without
/// rotation), as cubic curves.
fn arc_to(path: &mut Path, from: Vec2, r: Vec2, large: bool, sweep: bool, to: Vec2) {
    let (mut rx, mut ry) = (r.x.abs(), r.y.abs());
    if rx < 1e-4 || ry < 1e-4 || (to - from).length() < 1e-5 {
        path.line_to(to);
        return;
    }
    let d = (from - to) * 0.5;
    let lambda = (d.x * d.x) / (rx * rx) + (d.y * d.y) / (ry * ry);
    if lambda > 1.0 {
        let s = lambda.sqrt();
        rx *= s;
        ry *= s;
    }
    let num = (rx * rx * ry * ry - rx * rx * d.y * d.y - ry * ry * d.x * d.x).max(0.0);
    let den = rx * rx * d.y * d.y + ry * ry * d.x * d.x;
    let mut k = if den > 0.0 { (num / den).sqrt() } else { 0.0 };
    if large == sweep {
        k = -k;
    }
    let cp = vec2(k * rx * d.y / ry, -k * ry * d.x / rx);
    let center = cp + (from + to) * 0.5;
    let angle = |v: Vec2| v.y.atan2(v.x);
    let u = vec2((d.x - cp.x) / rx, (d.y - cp.y) / ry);
    let v = vec2((-d.x - cp.x) / rx, (-d.y - cp.y) / ry);
    let theta = angle(u);
    let mut delta = angle(v) - theta;
    if sweep && delta < 0.0 {
        delta += std::f32::consts::TAU;
    } else if !sweep && delta > 0.0 {
        delta -= std::f32::consts::TAU;
    }
    let n = (delta.abs() / std::f32::consts::FRAC_PI_2).ceil().max(1.0) as usize;
    let step = delta / n as f32;
    let h = 4.0 / 3.0 * (step / 4.0).tan();
    let mut a0 = theta;
    for _ in 0..n {
        let a1 = a0 + step;
        let (s0, c0) = a0.sin_cos();
        let (s1, c1) = a1.sin_cos();
        let p0 = center + vec2(rx * c0, ry * s0);
        let p1 = center + vec2(rx * c1, ry * s1);
        let c1p = p0 + vec2(-rx * s0, ry * c0) * h;
        let c2p = p1 - vec2(-rx * s1, ry * c1) * h;
        path.cubic_to(c1p, c2p, p1);
        a0 = a1;
    }
}
