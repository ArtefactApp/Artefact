//! Every tool of the Tools screen: its name, what it does, its glyph, the
//! card tone it is painted in, the chips it shows under and where a tap
//! on it leads.

use crate::i18n::{tk, tr};
use crate::kit::tone::Tone;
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
    pub tone: Tone,
    /// The chips it shows under, besides All.
    pub filters: &'static [Filter],
    pub go: Go,
}

/// In the order of the bento.
pub const TOOLS: [Tool; 15] = [
    Tool {
        key: "edit",
        label: tk("common_tool_edit_pdf"),
        about: tk("home_about_edit"),
        glyph: ToolGlyph::RoundEditNote,
        tone: Tone::Blush,
        filters: &[Filter::Edit],
        go: Go::ViewerWith(QuickTool::Edit),
    },
    Tool {
        key: "sign",
        label: tk("common_tool_fill_sign"),
        about: tk("home_about_fill_sign"),
        glyph: ToolGlyph::RoundGesture,
        tone: Tone::Lavender,
        filters: &[],
        go: Go::ViewerWith(QuickTool::FillSign),
    },
    Tool {
        key: "codes",
        label: tk("code_title"),
        about: tk("code_about"),
        glyph: ToolGlyph::RoundQrScanner,
        tone: Tone::Paper,
        filters: &[Filter::Create, Filter::Read],
        go: Go::Screen(ToolKind::Qr),
    },
    Tool {
        key: "scan",
        label: tk("home_new_scan"),
        about: tk("home_about_scan"),
        glyph: ToolGlyph::RoundCamera,
        tone: Tone::Peach,
        filters: &[Filter::Create],
        go: Go::Screen(ToolKind::Scan),
    },
    Tool {
        key: "combine",
        label: tk("common_tool_combine"),
        about: tk("home_about_combine"),
        glyph: ToolGlyph::RoundMerge,
        tone: Tone::Sky,
        filters: &[Filter::Create, Filter::Edit],
        go: Go::Screen(ToolKind::Merge),
    },
    Tool {
        key: "split",
        label: tk("tool_split"),
        about: tk("home_about_split"),
        glyph: ToolGlyph::RoundCut,
        tone: Tone::Paper,
        filters: &[Filter::Edit],
        go: Go::Screen(ToolKind::Split),
    },
    Tool {
        key: "comment",
        label: tk("home_tool_add_comment"),
        about: tk("home_about_comment"),
        glyph: ToolGlyph::RoundComment,
        tone: Tone::Butter,
        filters: &[],
        go: Go::ViewerWith(QuickTool::Comment),
    },
    Tool {
        key: "read",
        label: tk("common_tool_read_aloud"),
        about: tk("home_about_read_aloud"),
        glyph: ToolGlyph::RoundVoice,
        tone: Tone::Sage,
        filters: &[Filter::Read],
        go: Go::ReadAloud,
    },
    Tool {
        key: "organize",
        label: tk("common_tool_organize"),
        about: tk("home_about_organize"),
        glyph: ToolGlyph::RoundGrid,
        tone: Tone::Lavender,
        filters: &[Filter::Edit],
        go: Go::Pages,
    },
    Tool {
        key: "compress",
        label: tk("common_tool_compress"),
        about: tk("home_about_compress"),
        glyph: ToolGlyph::RoundFolderZip,
        tone: Tone::Peach,
        filters: &[Filter::Convert],
        go: Go::Screen(ToolKind::Compress),
    },
    Tool {
        key: "export",
        label: tk("common_tool_export"),
        about: tk("home_about_export"),
        glyph: ToolGlyph::RoundUpload,
        tone: Tone::Orchid,
        filters: &[Filter::Convert],
        go: Go::Screen(ToolKind::Export),
    },
    Tool {
        key: "crop",
        label: tk("common_tool_crop"),
        about: tk("home_about_crop"),
        glyph: ToolGlyph::RoundCrop,
        tone: Tone::Sky,
        filters: &[Filter::Edit],
        go: Go::Screen(ToolKind::Crop),
    },
    Tool {
        key: "protect",
        label: tk("tool_encryption"),
        about: tk("home_about_encryption"),
        glyph: ToolGlyph::RoundLock,
        tone: Tone::Sage,
        filters: &[Filter::Edit],
        go: Go::Screen(ToolKind::Protect),
    },
    Tool {
        key: "create",
        label: tk("common_tool_create_pdf"),
        about: tk("home_about_create"),
        glyph: ToolGlyph::RoundNoteAdd,
        tone: Tone::Butter,
        filters: &[Filter::Create],
        go: Go::Screen(ToolKind::Create),
    },
    Tool {
        key: "photo",
        label: tk("tool_edit_photo"),
        about: tk("home_about_edit_photo"),
        glyph: ToolGlyph::RoundPhotos,
        tone: Tone::Lavender,
        filters: &[Filter::Edit],
        go: Go::Photo,
    },
];

/// The tools a chip shows, in order.
pub fn shown(filter: Filter) -> Vec<&'static Tool> {
    TOOLS.iter().filter(|t| filter == Filter::All || t.filters.contains(&filter)).collect()
}
