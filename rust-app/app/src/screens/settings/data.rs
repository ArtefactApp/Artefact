//! The fixed lists of Settings: languages, read aloud voices, and the open
//! source works Artefact is built from.

use crate::i18n::{tk, tr};
/// A language the interface is translated to.
#[allow(dead_code)]
pub struct Language {
    pub tag: &'static str,
    /// Its name in itself.
    pub name: &'static str,
}

pub const LANGUAGES: [Language; 12] = {
    let mut out = [const { Language { tag: "", name: "" } }; 12];
    let mut i = 0;
    while i < 12 {
        out[i] = Language { tag: crate::i18n::TAGS[i], name: crate::i18n::NAMES[i] };
        i += 1;
    }
    out
};

/// The voices the phone's speech engine offers, by name in the current
/// language, sorted.
pub const VOICES: [&str; 14] = [
    "Arabic",
    "Chinese (China)",
    "Dutch (Netherlands)",
    "English (India)",
    "English (United Kingdom)",
    "English (United States)",
    "French (France)",
    "German (Germany)",
    "Italian (Italy)",
    "Japanese (Japan)",
    "Portuguese (Brazil)",
    "Russian (Russia)",
    "Spanish (Spain)",
    "Spanish (United States)",
];

/// The language the phone itself speaks.
pub const SYSTEM_LANGUAGE: &str = "English (United States)";

/// One open source work: its name, what it does here, its licence and
/// authors, and where it lives.
pub struct Credit {
    pub name: &'static str,
    pub role: &'static str,
    pub terms: &'static str,
    pub url: &'static str,
}

pub struct Group {
    pub title: &'static str,
    pub credits: &'static [Credit],
}

const fn credit(name: &'static str, role: &'static str, terms: &'static str, url: &'static str) -> Credit {
    Credit { name, role, terms, url }
}

pub const GROUPS: [Group; 6] = [
    Group {
        title: tk("licences_engines"),
        credits: &[
            credit(
                "PdfCraft",
                tk("licences_role_pdf"),
                "MIT OR Apache-2.0 · storytold, the ArtCraft Team and contributors",
                "https://github.com/storytold/pdfcraft",
            ),
            credit(
                "WordCraft",
                tk("licences_role_word"),
                "MIT OR Apache-2.0 · storytold and contributors",
                "https://github.com/storytold/wordcraft",
            ),
            credit(
                "DeckCraft",
                tk("licences_role_slides"),
                "MIT OR Apache-2.0 · storytold and contributors",
                "https://github.com/storytold/deckcraft",
            ),
            credit(
                "GridCraft",
                tk("licences_role_sheets"),
                "MIT OR Apache-2.0 · storytold and contributors",
                "https://github.com/storytold/gridcraft",
            ),
            credit(
                "LightCraft",
                tk("licences_role_photos"),
                "MIT OR Apache-2.0 · storytold and contributors",
                "https://github.com/storytold/lightcraft",
            ),
            credit(
                "Ocrs",
                tk("licences_role_ocr"),
                "MIT OR Apache-2.0 · Robert Knight; models CC-BY-SA-4.0",
                "https://github.com/robertknight/ocrs",
            ),
        ],
    },
    Group {
        title: tk("licences_interface"),
        credits: &[
            credit(
                "rust-glass",
                "The liquid glass and every control",
                "MIT OR Apache-2.0 · the rust-glass authors",
                "https://github.com/ArtefactApp/rust-glass",
            ),
            credit(
                "PdfCraft for Android",
                tk("licences_role_app"),
                "MIT OR Apache-2.0 · the ArtCraft Team",
                "https://github.com/artcraft-android/pdfcraft-android",
            ),
            credit(
                "AndroidLiquidGlass",
                "The first liquid glass",
                "Apache-2.0 · Kyant0",
                "https://github.com/Kyant0/AndroidLiquidGlass",
            ),
            credit(
                "AndroidLiquidGlassView",
                tk("licences_role_tracker"),
                "MIT · Donny Yale (QmDeve)",
                "https://github.com/QmDeve/AndroidLiquidGlassView",
            ),
            credit(
                "UniFFI",
                tk("licences_role_bridge"),
                "MPL-2.0 · Mozilla",
                "https://github.com/mozilla/uniffi-rs",
            ),
        ],
    },
    Group {
        title: tk("licences_type"),
        credits: &[
            credit(
                "Outfit",
                tk("licences_role_ui_font"),
                "OFL-1.1 · The Outfit Project Authors",
                "https://github.com/Outfitio/Outfit-Fonts",
            ),
            credit(
                "Plus Jakarta Sans",
                tk("licences_role_ui_font"),
                "OFL-1.1 · The Plus Jakarta Sans Project Authors",
                "https://github.com/tokotype/PlusJakartaSans",
            ),
            credit(
                "Bricolage Grotesque",
                tk("licences_role_titles"),
                "OFL-1.1 · The Bricolage Grotesque Project Authors",
                "https://github.com/ateliertriay/bricolage",
            ),
            credit(
                "Fraunces",
                tk("licences_role_titles"),
                "OFL-1.1 · The Fraunces Project Authors",
                "https://github.com/undercasetype/Fraunces",
            ),
            credit(
                "Dancing Script",
                tk("licences_role_signatures"),
                "OFL-1.1 · The Dancing Script Project Authors",
                "https://github.com/googlefonts/DancingScript",
            ),
            credit(
                "Carlito, Caladea, Liberation",
                tk("licences_role_doc_fonts"),
                "OFL-1.1 and Apache-2.0 · tyPoland, Huerta Tipográfica, Red Hat",
                "https://github.com/googlefonts/carlito",
            ),
        ],
    },
    Group {
        title: tk("licences_art"),
        credits: &[
            credit("Lucide", "Icons", "ISC · Lucide Contributors", "https://lucide.dev"),
            credit("bot-avatars", "The mascots", "MIT · Jakub Antalik", "https://github.com/jakubantalik"),
        ],
    },
    Group {
        title: tk("licences_data"),
        credits: &[
            credit(
                "PDFium font data",
                "Fonts for PDFs that don't embed theirs",
                "BSD-3-Clause · Foxit Software Inc. and the PDFium Authors",
                "https://pdfium.googlesource.com/pdfium",
            ),
            credit(
                "Adobe CMaps",
                tk("licences_role_cmaps"),
                "BSD-3-Clause · Adobe",
                "https://github.com/adobe-type-tools/cmap-resources",
            ),
        ],
    },
    Group {
        title: tk("licences_platform"),
        credits: &[credit(
            "Rust and its crates",
            "The engines' language and libraries",
            "MIT, Apache-2.0 and compatible licences; see NOTICE in the source",
            "https://www.rust-lang.org",
        )],
    },
];
