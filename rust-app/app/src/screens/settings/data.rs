//! The fixed lists of Settings: languages, read aloud voices, and the open
//! source works Artefact is built from.

/// A language the interface is translated to.
#[allow(dead_code)]
pub struct Language {
    pub tag: &'static str,
    /// Its name in itself.
    pub name: &'static str,
}

pub const LANGUAGES: [Language; 9] = [
    Language { tag: "en", name: "English" },
    Language { tag: "ar", name: "العربية" },
    Language { tag: "de", name: "Deutsch" },
    Language { tag: "es", name: "Español" },
    Language { tag: "fr", name: "Français" },
    Language { tag: "it", name: "Italiano" },
    Language { tag: "pt", name: "Português" },
    Language { tag: "pt-BR", name: "Português (Brasil)" },
    Language { tag: "ru", name: "Русский" },
];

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
        title: "Document engines",
        credits: &[
            credit(
                "PdfCraft",
                "Reads, draws, edits, signs and saves PDFs",
                "MIT OR Apache-2.0 · storytold, the ArtCraft Team and contributors",
                "https://github.com/storytold/pdfcraft",
            ),
            credit(
                "WordCraft",
                "Word documents, Markdown and text",
                "MIT OR Apache-2.0 · storytold and contributors",
                "https://github.com/storytold/wordcraft",
            ),
            credit(
                "DeckCraft",
                "Presentations and the slide show",
                "MIT OR Apache-2.0 · storytold and contributors",
                "https://github.com/storytold/deckcraft",
            ),
            credit(
                "GridCraft",
                "Spreadsheets and their formulas",
                "MIT OR Apache-2.0 · storytold and contributors",
                "https://github.com/storytold/gridcraft",
            ),
            credit(
                "LightCraft",
                "Develops and edits your pictures",
                "MIT OR Apache-2.0 · storytold and contributors",
                "https://github.com/storytold/lightcraft",
            ),
            credit(
                "Ocrs",
                "Recognises text in scans",
                "MIT OR Apache-2.0 · Robert Knight; models CC-BY-SA-4.0",
                "https://github.com/robertknight/ocrs",
            ),
        ],
    },
    Group {
        title: "Interface",
        credits: &[
            credit(
                "rust-glass",
                "The liquid glass and every control",
                "MIT OR Apache-2.0 · the rust-glass authors",
                "https://github.com/ArtefactApp/rust-glass",
            ),
            credit(
                "PdfCraft for Android",
                "The Android app Artefact grew from",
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
                "The squash and stretch of glass thumbs",
                "MIT · Donny Yale (QmDeve)",
                "https://github.com/QmDeve/AndroidLiquidGlassView",
            ),
            credit(
                "UniFFI",
                "Joins the app to its engines",
                "MPL-2.0 · Mozilla",
                "https://github.com/mozilla/uniffi-rs",
            ),
        ],
    },
    Group {
        title: "Typefaces",
        credits: &[
            credit(
                "Outfit",
                "The interface typeface",
                "OFL-1.1 · The Outfit Project Authors",
                "https://github.com/Outfitio/Outfit-Fonts",
            ),
            credit(
                "Plus Jakarta Sans",
                "The interface typeface",
                "OFL-1.1 · The Plus Jakarta Sans Project Authors",
                "https://github.com/tokotype/PlusJakartaSans",
            ),
            credit(
                "Bricolage Grotesque",
                "Titles on the desk",
                "OFL-1.1 · The Bricolage Grotesque Project Authors",
                "https://github.com/ateliertriay/bricolage",
            ),
            credit(
                "Fraunces",
                "Titles on the desk",
                "OFL-1.1 · The Fraunces Project Authors",
                "https://github.com/undercasetype/Fraunces",
            ),
            credit(
                "Dancing Script",
                "Typed signatures",
                "OFL-1.1 · The Dancing Script Project Authors",
                "https://github.com/googlefonts/DancingScript",
            ),
            credit(
                "Carlito, Caladea, Liberation",
                "Documents set in fonts the phone lacks",
                "OFL-1.1 and Apache-2.0 · tyPoland, Huerta Tipográfica, Red Hat",
                "https://github.com/googlefonts/carlito",
            ),
        ],
    },
    Group {
        title: "Icons and art",
        credits: &[
            credit("Lucide", "Icons", "ISC · Lucide Contributors", "https://lucide.dev"),
            credit("bot-avatars", "The mascots", "MIT · Jakub Antalik", "https://github.com/jakubantalik"),
        ],
    },
    Group {
        title: "Data",
        credits: &[
            credit(
                "PDFium font data",
                "Fonts for PDFs that don't embed theirs",
                "BSD-3-Clause · Foxit Software Inc. and the PDFium Authors",
                "https://pdfium.googlesource.com/pdfium",
            ),
            credit(
                "Adobe CMaps",
                "Chinese, Japanese and Korean text in PDFs",
                "BSD-3-Clause · Adobe",
                "https://github.com/adobe-type-tools/cmap-resources",
            ),
        ],
    },
    Group {
        title: "Platform",
        credits: &[credit(
            "Rust and its crates",
            "The engines' language and libraries",
            "MIT, Apache-2.0 and compatible licences; see NOTICE in the source",
            "https://www.rust-lang.org",
        )],
    },
];
