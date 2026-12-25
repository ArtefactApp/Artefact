//! Every tool of the Tools screen: its name, what it does, its glyph, the
//! library colour it is tinted with, the chips it shows under and where a tap
//! on it leads.

use crate::i18n::tr;
use rust_glass::prelude::*;

use crate::kit::tool_icons::ToolGlyph;
use crate::screens::viewer::quick::QuickTool;
use crate::shell::ToolKind;

/// The chips under the title.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Filter {
    #[default]
    All,
    Read,
    Create,
    Edit,
    Convert,
}

impl Filter {
    pub const ALL: [Filter; 5] = [Filter::All, Filter::Read, Filter::Create, Filter::Edit, Filter::Convert];

    pub fn label(self) -> &'static str {
        match self {
            Filter::All => tr("home_category_all"),
            Filter::Read => tr("home_category_read"),
            Filter::Create => tr("common_create"),
            Filter::Edit => tr("home_category_edit"),
            Filter::Convert => tr("home_category_convert"),
        }
    }
}

/// Where a tap on a tile leads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Go {
    /// A tool screen of its own.
    Screen(ToolKind),
    /// The viewer, on the file a picker would have returned, with a tool started.
    ViewerWith(QuickTool),
    /// The pages of that file.
    Pages,
    /// Read aloud, on the newest PDF.
    ReadAloud,
    /// The photo editor.
    Photo,
}

pub struct Tool {
    pub key: &'static str,
    pub label: &'static str,
    pub about: &'static str,
    pub glyph: ToolGlyph,
    pub tone: Color,
    /// The chips it shows under, besides All.
    pub filters: &'static [Filter],
    pub go: Go,
}

/// In the order of the bento.
pub const TOOLS: [Tool; 15] = [
    Tool {
        key: "edit",
        label: "Edit PDF",
        about: "Change the text and pictures",
        glyph: ToolGlyph::EditNote,
        tone: Color::PINK,
        filters: &[Filter::Edit],
        go: Go::ViewerWith(QuickTool::Edit),
    },
    Tool {
        key: "sign",
        label: "Fill & Sign",
        about: "Fill in forms and sign them",
        glyph: ToolGlyph::Signature,
        tone: Color::INDIGO,
        filters: &[],
        go: Go::ViewerWith(QuickTool::FillSign),
    },
    Tool {
        key: "codes",
        label: "QR codes",
        about: "Scan, make and keep QR codes",
        glyph: ToolGlyph::QrCode,
        tone: Color::BLUE,
        filters: &[Filter::Create, Filter::Read],
        go: Go::Screen(ToolKind::Qr),
    },
    Tool {
        key: "scan",
        label: "New scan",
        about: "Scan paper with the camera",
        glyph: ToolGlyph::Camera,
        tone: Color::ORANGE,
        filters: &[Filter::Create],
        go: Go::Screen(ToolKind::Scan),
    },
    Tool {
        key: "combine",
        label: "Combine files",
        about: "Join several files into one PDF",
        glyph: ToolGlyph::Combine,
        tone: Color::BLUE,
        filters: &[Filter::Create, Filter::Edit],
        go: Go::Screen(ToolKind::Merge),
    },
    Tool {
        key: "split",
        label: "Split PDF",
        about: "Cut a PDF into several files",
        glyph: ToolGlyph::Combine,
        tone: Color::PINK,
        filters: &[Filter::Edit],
        go: Go::Screen(ToolKind::Split),
    },
    Tool {
        key: "comment",
        label: "Add comment",
        about: "Comment, highlight and draw",
        glyph: ToolGlyph::Comment,
        tone: Color::YELLOW,
        filters: &[],
        go: Go::ViewerWith(QuickTool::Comment),
    },
    Tool {
        key: "read",
        label: "Read aloud",
        about: "Listen to a PDF",
        glyph: ToolGlyph::Speaker,
        tone: Color::GREEN,
        filters: &[Filter::Read],
        go: Go::ReadAloud,
    },
    Tool {
        key: "organize",
        label: "Organize pages",
        about: "Reorder, rotate, delete and insert pages",
        glyph: ToolGlyph::Grid,
        tone: Color::INDIGO,
        filters: &[Filter::Edit],
        go: Go::Pages,
    },
    Tool {
        key: "compress",
        label: "Compress PDF",
        about: "Make a PDF smaller",
        glyph: ToolGlyph::Archive,
        tone: Color::ORANGE,
        filters: &[Filter::Convert],
        go: Go::Screen(ToolKind::Compress),
    },
    Tool {
        key: "export",
        label: "Export PDF",
        about: "Save a PDF as a document, spreadsheet, slides or images",
        glyph: ToolGlyph::FileOutput,
        tone: Color::PURPLE,
        filters: &[Filter::Convert],
        go: Go::Screen(ToolKind::Export),
    },
    Tool {
        key: "crop",
        label: "Crop pages",
        about: "Trim margins or change page size",
        glyph: ToolGlyph::Crop,
        tone: Color::BLUE,
        filters: &[Filter::Edit],
        go: Go::Screen(ToolKind::Crop),
    },
    Tool {
        key: "protect",
        label: "Encryption",
        about: "Set a PDF's password, or remove it for good",
        glyph: ToolGlyph::Lock,
        tone: Color::GREEN,
        filters: &[Filter::Edit],
        go: Go::Screen(ToolKind::Protect),
    },
    Tool {
        key: "create",
        label: "Create PDF",
        about: "Turn images and text into PDFs",
        glyph: ToolGlyph::FilePlus,
        tone: Color::YELLOW,
        filters: &[Filter::Create],
        go: Go::Screen(ToolKind::Create),
    },
    Tool {
        key: "photo",
        label: "Edit photo",
        about: "Crop, straighten and adjust a picture",
        glyph: ToolGlyph::Photo,
        tone: Color::INDIGO,
        filters: &[Filter::Edit],
        go: Go::Photo,
    },
];

/// The tools a chip shows, in order.
pub fn shown(filter: Filter) -> Vec<&'static Tool> {
    TOOLS.iter().filter(|t| filter == Filter::All || t.filters.contains(&filter)).collect()
}
