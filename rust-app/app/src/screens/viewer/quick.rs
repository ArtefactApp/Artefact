//! The reader's tools as data: what each is called, its glyph, its group,
//! which the bottom bar holds (the document's tools, three at most, as
//! Preview's leading group) and which More ▸ Tools lists.

use rust_glass::prelude::*;

use super::icons::Glyph;
use crate::mock::DocKind;

/// A tool of the bottom bar or of More.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum QuickTool {
    /// The annotation tools under one button: Draw, Highlight, Comment,
    /// Text.
    Markup,
    Edit,
    Comment,
    Highlight,
    Draw,
    FillSign,
    Export,
    Combine,
    Compress,
    Protect,
    Organize,
    Crop,
    Ocr,
    Create,
    Text,
    Scan,
    ReadAloud,
    Present,
    ExportPdf,
    SaveAs,
    Print,
    Measure,
    AddLink,
}

/// The fixed groups of tools, in the order they show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    EditAndMarkUp,
    Pages,
    Convert,
    Security,
    /// Tools without a group (Read aloud, Print...).
    Other,
}

impl Group {
    pub fn label(self) -> &'static str {
        match self {
            Group::EditAndMarkUp => "Edit and mark up",
            Group::Pages => "Pages",
            Group::Convert => "Convert",
            Group::Security => "Security",
            Group::Other => "",
        }
    }
}

impl QuickTool {
    pub fn group(self) -> Group {
        use QuickTool::*;
        match self {
            Markup | Edit | Comment | Highlight | Draw | FillSign | Text | Measure | AddLink => {
                Group::EditAndMarkUp
            }
            Combine | Organize | Crop | Create | Scan => Group::Pages,
            Export | Compress | Ocr => Group::Convert,
            Protect => Group::Security,
            _ => Group::Other,
        }
    }

    /// The tool's own colour (Kotlin `ToolHues`), for Customize toolbar.
    pub fn hue(self) -> Color {
        use QuickTool::*;
        Color::hex(match self {
            Combine | Protect => 0x8F8CF5,
            Compress | Scan => 0x3CC8C2,
            Organize => 0x9FD848,
            Crop | ReadAloud | Present | Measure => 0x6E9BF2,
            Ocr => 0x5BCB6B,
            Create | Export | ExportPdf | SaveAs | Print => 0xF2615C,
            Text | Comment | Highlight => 0xF2A93B,
            Edit | AddLink => 0xEC5BA6,
            Markup | Draw | FillSign => 0x9B7CF2,
        })
    }

    pub fn glyph(self) -> Glyph {
        match self {
            QuickTool::Markup => Glyph::Markup,
            QuickTool::Edit => Glyph::EditText,
            QuickTool::Comment => Glyph::Comment,
            QuickTool::Highlight => Glyph::Highlighter,
            QuickTool::Draw => Glyph::Pen,
            QuickTool::FillSign => Glyph::FormFill,
            QuickTool::Export => Glyph::FileOutput,
            QuickTool::Combine => Glyph::Combine,
            QuickTool::Compress => Glyph::Archive,
            QuickTool::Protect => Glyph::Lock,
            QuickTool::Organize => Glyph::Grid,
            QuickTool::Crop => Glyph::Crop,
            QuickTool::Ocr => Glyph::ScanText,
            QuickTool::Create => Glyph::FilePlus,
            QuickTool::Text => Glyph::Type,
            QuickTool::Scan => Glyph::Camera,
            QuickTool::ReadAloud => Glyph::Speech,
            QuickTool::Present => Glyph::Presentation,
            QuickTool::ExportPdf => Glyph::FileOutput,
            QuickTool::SaveAs => Glyph::SaveAs,
            QuickTool::Print => Glyph::Printer,
            QuickTool::Measure => Glyph::Ruler,
            QuickTool::AddLink => Glyph::Link,
        }
    }

    /// Its name on the bar, which a screen reader says.
    pub fn label(self) -> &'static str {
        match self {
            QuickTool::Markup => "Markup",
            QuickTool::Edit => "Edit Text",
            QuickTool::Comment => "Comment",
            QuickTool::Highlight => "Highlight",
            QuickTool::Draw => "Draw",
            QuickTool::FillSign => "Fill & Sign",
            QuickTool::Export => "Export PDF",
            QuickTool::Combine => "Combine",
            QuickTool::Compress => "Compress",
            QuickTool::Protect => "Encryption",
            QuickTool::Organize => "Organize",
            QuickTool::Crop => "Crop",
            QuickTool::Ocr => "Recognize",
            QuickTool::Create => "Create PDF",
            QuickTool::Text => "Add text",
            QuickTool::Scan => "Scan",
            QuickTool::ReadAloud => "Read aloud",
            QuickTool::Present => "Present",
            QuickTool::ExportPdf => "Export as PDF",
            QuickTool::SaveAs => "Save as",
            QuickTool::Print => "Print",
            QuickTool::Measure => "Measure",
            QuickTool::AddLink => "Add link",
        }
    }

    /// The name a chosen toolbar is kept under (Settings files hold it).
    pub fn key(self) -> &'static str {
        match self {
            QuickTool::Edit => "Edit PDF",
            other => other.label(),
        }
    }

    /// Its row in a menu, in Apple's words.
    pub fn title(self) -> &'static str {
        match self {
            QuickTool::Draw => "Draw",
            QuickTool::Highlight => "Highlight Text",
            QuickTool::Comment => "Add Note",
            QuickTool::Text => "Add Text",
            QuickTool::FillSign => "Fill & Sign",
            QuickTool::Combine => "Combine Files",
            QuickTool::Compress => "Compress PDF",
            QuickTool::Organize => "Organize Pages",
            QuickTool::Crop => "Crop Pages",
            QuickTool::Ocr => "Recognize Text",
            QuickTool::Create => "Create PDF\u{2026}",
            QuickTool::Scan => "Scan\u{2026}",
            QuickTool::AddLink => "Add Link",
            QuickTool::ReadAloud => "Read Aloud",
            QuickTool::Export => "Export\u{2026}",
            QuickTool::Protect => "Lock\u{2026}",
            QuickTool::Print => "Print\u{2026}",
            other => other.label(),
        }
    }

    /// The nearest icon of the library, for menu rows.
    pub fn icon(self) -> Icon {
        match self {
            QuickTool::Markup => Icon::Pencil,
            QuickTool::Edit => Icon::Keyboard,
            QuickTool::Comment => Icon::Bubble,
            QuickTool::Highlight => Icon::Palette,
            QuickTool::Draw => Icon::Pencil,
            QuickTool::FillSign => Icon::Signature,
            QuickTool::Export | QuickTool::ExportPdf => Icon::Share,
            QuickTool::Combine => Icon::Layers,
            QuickTool::Compress => Icon::Archive,
            QuickTool::Protect => Icon::Lock,
            QuickTool::Organize => Icon::Grid,
            QuickTool::Crop => Icon::Crop,
            QuickTool::Ocr => Icon::ScanText,
            QuickTool::Create => Icon::Plus,
            QuickTool::Text => Icon::Keyboard,
            QuickTool::Scan => Icon::Camera,
            QuickTool::ReadAloud => Icon::Volume,
            QuickTool::Present => Icon::Play,
            QuickTool::SaveAs => Icon::Folder,
            QuickTool::Print => Icon::Printer,
            QuickTool::Measure => Icon::Ruler,
            QuickTool::AddLink => Icon::Link,
        }
    }

    /// An annotation tool: it opens on the page (the annotate module).
    pub fn on_page(self) -> bool {
        matches!(
            self,
            QuickTool::Edit
                | QuickTool::Comment
                | QuickTool::Highlight
                | QuickTool::Draw
                | QuickTool::FillSign
                | QuickTool::Text
        )
    }
}

/// The PDF bar's tools, as Preview's leading group: Markup, Fill & Sign,
/// Edit Text.
pub const PDF_BAR: [QuickTool; 3] = [QuickTool::Markup, QuickTool::FillSign, QuickTool::Edit];
/// Every other PDF tool Customize toolbar can put on the bar.
pub const PDF_MORE: [QuickTool; 17] = [
    QuickTool::Draw,
    QuickTool::Highlight,
    QuickTool::Comment,
    QuickTool::Text,
    QuickTool::Export,
    QuickTool::Combine,
    QuickTool::Compress,
    QuickTool::Protect,
    QuickTool::Organize,
    QuickTool::Crop,
    QuickTool::Ocr,
    QuickTool::Create,
    QuickTool::Scan,
    QuickTool::ReadAloud,
    QuickTool::Print,
    QuickTool::Measure,
    QuickTool::AddLink,
];
/// What the Markup button holds until its palette comes.
pub const MARKUP: [QuickTool; 4] =
    [QuickTool::Draw, QuickTool::Highlight, QuickTool::Comment, QuickTool::Text];
/// The tools More ▸ Tools may list: those not on the bar.
pub const TOOLS: [QuickTool; 13] = [
    QuickTool::Markup,
    QuickTool::Draw,
    QuickTool::Highlight,
    QuickTool::Comment,
    QuickTool::Text,
    QuickTool::FillSign,
    QuickTool::Edit,
    QuickTool::Ocr,
    QuickTool::Crop,
    QuickTool::Measure,
    QuickTool::AddLink,
    QuickTool::Create,
    QuickTool::Scan,
];
pub const WORD_BAR: [QuickTool; 5] =
    [QuickTool::Edit, QuickTool::ReadAloud, QuickTool::ExportPdf, QuickTool::SaveAs, QuickTool::Print];
pub const SLIDES_BAR: [QuickTool; 5] =
    [QuickTool::Present, QuickTool::ReadAloud, QuickTool::ExportPdf, QuickTool::SaveAs, QuickTool::Print];

/// The bar of a document of `kind`.
pub fn bar_for(kind: DocKind) -> &'static [QuickTool] {
    match kind {
        DocKind::Slides => &SLIDES_BAR,
        DocKind::Word | DocKind::Text => &WORD_BAR,
        _ => &PDF_BAR,
    }
}

/// The tools More ▸ Tools lists beside a bar of `bar`: every tool that is
/// neither on it nor in a Markup on it.
pub fn tools_off(bar: &[QuickTool]) -> Vec<QuickTool> {
    let markup = bar.contains(&QuickTool::Markup);
    TOOLS.iter().copied().filter(|t| !bar.contains(t) && !(markup && MARKUP.contains(t))).collect()
}

/// How many tools the bar holds: three, as Preview's leading group.
pub fn slots(_width: f32) -> usize {
    3
}

/// Room the bottom bar takes over the pages (the desktop zoom buttons keep
/// above it).
pub const DOCK_H: f32 = 76.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_falls_out_of_reach() {
        // Every tool on a bar of the default or a custom choice is on the
        // bar, in its Markup, or in More ▸ Tools.
        for bar in [PDF_BAR.to_vec(), vec![QuickTool::Draw, QuickTool::Ocr, QuickTool::FillSign]] {
            let off = tools_off(&bar);
            for t in TOOLS {
                let reach = bar.contains(&t)
                    || off.contains(&t)
                    || (bar.contains(&QuickTool::Markup) && MARKUP.contains(&t));
                assert!(reach, "{t:?} is out of reach with {bar:?}");
            }
        }
        assert_eq!(
            tools_off(&PDF_BAR),
            vec![
                QuickTool::Ocr,
                QuickTool::Crop,
                QuickTool::Measure,
                QuickTool::AddLink,
                QuickTool::Create,
                QuickTool::Scan
            ]
        );
    }
}
