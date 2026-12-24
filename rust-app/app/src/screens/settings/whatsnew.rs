//! What's new: the Kotlin app's release notes (`whatsnew_*` strings) as a page
//! of sections, each change a row with its words under it.

use rust_glass::prelude::*;

use crate::kit::rows::{self, Row};
use crate::kit::text;

const NEW: [(&str, &str, Icon); 11] = [
    ("QR codes", "Make and style QR codes in Tools, save favourites, export PNG or PDF, make batches from a CSV, and scan one from an image.", Icon::Grid),
    ("PDF tabs", "Switch between open PDFs, each kept just where you left it.", Icon::Window),
    ("Typed signatures", "Type your name in Fill & Sign instead of drawing it.", Icon::Pencil),
    ("Export highlights", "Save a PDF’s highlights and underlines as text or Markdown.", Icon::Download),
    ("Links in PDFs", "Add web links and links to other pages in the PDF editor.", Icon::Link),
    ("Recently Deleted", "Deleted files wait there before they go, and saving a copy keeps the original.", Icon::Trash),
    ("Link previews", "Preview links in notes and PDFs, and keep them in Saved Links.", Icon::Link),
    ("To-do archive", "Cleared tasks are kept in each list’s archive.", Icon::Check),
    ("Draw eraser", "Erase whole strokes or just parts of them, with one Undo for everything.", Icon::Pencil),
    ("Export your library", "Save notes, folders and their media as a ZIP from Settings.", Icon::Folder),
    ("Your music keeps playing", "Audio carries on while you read and when Artefact is in the background.", Icon::Music),
];

const BETTER: [(&str, &str); 10] = [
    ("Home, your way", "A Folders filter, swipe between categories, and choose the shortcut beside +."),
    ("Quicker Files", "File type chips under search, Copy filename, and Recent from the app icon."),
    ("Calmer reading", "Lock the brightness, hide the tool dock, and copy as an image."),
    ("Livelier notes", "Markdown shows as you type, lists carry on, links can be tapped, and text copies in one tap."),
    ("Resize sheet columns", "Drag a row or column header to resize it."),
    ("Quick Preview apps", "Choose which apps Open offers in Quick Preview."),
    ("Zoom in the photo editor", "Pinch the preview to check details while you edit."),
    ("Serbian text recognition", "Cyrillic and Latin scans, recognised offline."),
    ("Smoother Home", "Card menus no longer stutter as you scroll."),
    ("Turkish", "Artefact now speaks Turkish, and every language is filled in."),
];

const FIXED: [&str; 10] = [
    "Cropping all pages of a PDF works again.",
    "PDF text stays sharp after you turn to landscape.",
    "Retyped PDF text no longer goes invisible.",
    "Chinese in a text box shows as written, not as question marks.",
    "Files shared from other apps open again from Recent.",
    "Long sheet names stay inside their tabs.",
    "Hidden reader buttons no longer react to taps.",
    "Photo edits are kept if saving fails.",
    "Text reads clearly over custom wallpapers.",
    "Quick to-do opens over your home screen with no black flash.",
];

pub fn page(ui: &mut Ui) {
    text::intro(
        ui,
        &format!("QR codes you design, PDF tabs, typed signatures, Recently Deleted and lots more. Here is what changed in {}.", env!("CARGO_PKG_VERSION")),
    );
    text::section_heading(ui, "New features", false);
    rows::panel(ui, |ui, list| {
        for (title, body, icon) in NEW {
            list.nav(ui, Row::new(title).icon(icon, Color::BLUE).note(body));
        }
    });
    text::section_heading(ui, "Enhancements", false);
    rows::panel(ui, |ui, list| {
        for (title, body) in BETTER {
            list.nav(ui, Row::new(title).icon(Icon::Star, Color::INDIGO).note(body));
        }
    });
    text::section_heading(ui, "Bugs fixed", false);
    rows::panel(ui, |ui, list| {
        for line in FIXED {
            list.nav(ui, Row::new(line).icon(Icon::Check, Color::GREEN));
        }
    });
    ui.space(10.0);
    text::intro(
        ui,
        "Thanks to Kzyube, Suryakarthik-1, the-abhishekroy, Behdad-kanaani, HiccupHaddock30 and FeiLiuEM for their pull requests, and to everyone who reported issues and tested.",
    );
}
