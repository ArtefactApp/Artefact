//! The fonts the Kotlin app bundles, and its faces by name.
//!
//! Outfit is the interface's face, so it becomes the theme's sans: every
//! text without a family of its own is set in it. The others are the
//! accents of particular places (a list's dots, a collection's serif word,
//! the shelves' titles). Kotlin sets some of them on more axes than weight
//! (Doto's ROND, Fraunces' SOFT, WONK and optical size, Bricolage's width);
//! cosmic-text varies only weight, so those come as static instances made
//! from the bundled variable fonts by `assets/fonts/instance.py`.

use rust_glass::prelude::*;

/// The family of the interface's face (ClearType's Body, Title, Label...).
pub const OUTFIT: &str = "Outfit";
const JAKARTA: &str = "Plus Jakarta Sans";
const DM_SERIF: &str = "DM Serif Display";
const DOTO: &str = "Artefact Doto";
const FRAUNCES_NOTES: &str = "Artefact Fraunces Notes";
const FRAUNCES_SLIDES: &str = "Artefact Fraunces Slides";
const FRAUNCES_TOOLS: &str = "Artefact Fraunces Tools";
const BRICOLAGE_SHEETS: &str = "Artefact Bricolage Sheets";
const BRICOLAGE_AUDIO: &str = "Artefact Bricolage Audio";

/// The font files, in `assets/fonts`.
const FILES: [&[u8]; 13] = [
    include_bytes!("../../assets/fonts/outfit.ttf"),
    include_bytes!("../../assets/fonts/jakarta.ttf"),
    include_bytes!("../../assets/fonts/jakarta_italic.ttf"),
    include_bytes!("../../assets/fonts/dm_serif.ttf"),
    include_bytes!("../../assets/fonts/dm_serif_italic.ttf"),
    include_bytes!("../../assets/fonts/doto_800_rond60.ttf"),
    include_bytes!("../../assets/fonts/fraunces_notes.ttf"),
    include_bytes!("../../assets/fonts/fraunces_slides.ttf"),
    include_bytes!("../../assets/fonts/fraunces_tools.ttf"),
    include_bytes!("../../assets/fonts/bricolage_sheets.ttf"),
    include_bytes!("../../assets/fonts/bricolage_audio.ttf"),
    // Arabic: none of the faces above has an Arabic glyph, and a phone's own
    // fallback is not there to borrow on a desktop or in a capture.
    include_bytes!("../../assets/fonts/cairo.ttf"),
    include_bytes!("../../assets/fonts/cairo_bold.ttf"),
];

/// Adds the fonts and makes Outfit the interface's face. Call once, at setup.
pub fn register(ctx: &mut Context) {
    for bytes in FILES {
        ctx.text.add_font(bytes.to_vec());
    }
    let _ = SYSTEM.set(ctx.text.sans.clone());
    ctx.text.sans = OUTFIT.into();
    CURRENT.store(0, std::sync::atomic::Ordering::Relaxed);
}

/// The platform's own interface face, found before Outfit replaced it.
static SYSTEM: std::sync::OnceLock<String> = std::sync::OnceLock::new();
/// Which [`AppFont`](crate::screens::settings::AppFont) is on the text engine.
static CURRENT: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Puts the interface face Settings chose (App font) on the text engine:
/// Outfit, Plus Jakarta Sans, or the phone's own face. A change makes every
/// text lay out again.
pub fn apply(ctx: &mut Context, font: crate::screens::settings::AppFont) {
    use crate::screens::settings::AppFont;
    let n = font as u8;
    if CURRENT.swap(n, std::sync::atomic::Ordering::Relaxed) == n {
        return;
    }
    ctx.text.sans = match font {
        AppFont::Outfit => OUTFIT.into(),
        AppFont::Jakarta => JAKARTA.into(),
        AppFont::System => SYSTEM.get().cloned().unwrap_or_else(|| "sans-serif".into()),
    };
    // Adding a font again empties the layouts, which were made in the old face.
    ctx.text.add_font(FILES[0].to_vec());
    ctx.request_repaint();
    ctx.request_relayout();
}

/// A face of the Kotlin app: a family, and for the instanced ones, the
/// weight and axes it is pinned at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    /// Outfit (the interface's face) at a weight.
    Outfit(u16),
    /// Outfit at a weight, slanted (it has no italic; Compose slants it too).
    OutfitItalic(u16),
    /// Plus Jakarta Sans at a weight: the Recent card's own face.
    Jakarta(u16),
    /// Plus Jakarta Sans Italic at a weight.
    JakartaItalic(u16),
    /// DM Serif Display: "Files", "Pdf", the PDFs shelf.
    Serif,
    /// DM Serif Display Italic: the Docs shelf.
    SerifItalic,
    /// Doto at 800 with ROND 60: a list's title, the To-Do shelf.
    Doto,
    /// Fraunces 600, SOFT 50, WONK 0, opsz 72: the Notes shelf.
    FrauncesNotes,
    /// Fraunces 900, SOFT 0, WONK 0, opsz 72: the Slides shelf.
    FrauncesSlides,
    /// Fraunces 700, SOFT 100, WONK 1, opsz 72: the Tools screen's title.
    FrauncesTools,
    /// Bricolage Grotesque 650, width 75, opsz 72: the Sheets shelf.
    BricolageSheets,
    /// Bricolage Grotesque 300, width 100, opsz 72: the Audio shelf.
    BricolageAudio,
}

impl Face {
    /// `style` set in this face: its family, weight and slant. Size,
    /// wrapping and the rest stay as they are.
    pub fn on(self, style: TextStyle) -> TextStyle {
        let (family, weight, italic) = match self {
            Face::Outfit(w) => (OUTFIT, w, false),
            Face::OutfitItalic(w) => (OUTFIT, w, true),
            Face::Jakarta(w) => (JAKARTA, w, false),
            Face::JakartaItalic(w) => (JAKARTA, w, true),
            Face::Serif => (DM_SERIF, 400, false),
            Face::SerifItalic => (DM_SERIF, 400, true),
            Face::Doto => (DOTO, 400, false),
            Face::FrauncesNotes => (FRAUNCES_NOTES, 400, false),
            Face::FrauncesSlides => (FRAUNCES_SLIDES, 400, false),
            Face::FrauncesTools => (FRAUNCES_TOOLS, 400, false),
            Face::BricolageSheets => (BRICOLAGE_SHEETS, 400, false),
            Face::BricolageAudio => (BRICOLAGE_AUDIO, 400, false),
        };
        let style = style.family(family).weight(weight_of(weight));
        if italic { style.italic() } else { style }
    }

    /// A one line style of `size` points in this face.
    pub fn at(self, size: f32) -> TextStyle {
        self.on(TextStyle::new(size))
    }
}

/// The library's name for a weight number.
pub fn weight_of(w: u16) -> Weight {
    match w {
        300 => Weight::Light,
        400 => Weight::Regular,
        500 => Weight::Medium,
        600 => Weight::Semibold,
        700 => Weight::Bold,
        800 => Weight::ExtraBold,
        900 => Weight::Black,
        w => Weight::Custom(w),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_glass::text::TextEngine;

    /// Every bundled family is found by its name: its glyphs come from a
    /// face other than the system's interface font.
    #[test]
    fn every_face_is_found_by_name() {
        let mut t = TextEngine::new();
        let system = t.layout("Artefact", &TextStyle::new(20.0));
        for bytes in FILES {
            t.add_font(bytes.to_vec());
        }
        let faces = [
            Face::Outfit(500),
            Face::Jakarta(700),
            Face::JakartaItalic(300),
            Face::Serif,
            Face::SerifItalic,
            Face::Doto,
            Face::FrauncesNotes,
            Face::FrauncesSlides,
            Face::FrauncesTools,
            Face::BricolageSheets,
            Face::BricolageAudio,
        ];
        let mut widths = Vec::new();
        for f in faces {
            let l = t.layout("Artefact", &f.at(20.0));
            assert!(l.size.x > 20.0, "{f:?} laid out nothing");
            assert!((l.size.x - system.size.x).abs() > 0.01, "{f:?} fell back to the system font");
            widths.push(l.size.x);
        }
        // The two widths of Bricolage are different instances.
        assert!(widths[9] < widths[10], "condensed Sheets {} vs Audio {}", widths[9], widths[10]);
    }
}
