//! pdfcraft-export — Export a PDF ▸ Word, Excel, PowerPoint, HTML, RTF, Markdown (L4).
//!
//! The engine reduces each page to [`Page`]: paragraphs (text, box, size, bold/italic) and
//! images (encoded bytes and box), in reading order. The writers turn that into a flowing
//! document: headings are the paragraphs set larger than the body text; a block that
//! continues another on its line (an italic word, a link) is a run of that block's paragraph, and
//! a paragraph that wraps onto the next line runs on there. Word keeps pages with
//! rotated text, or text overlapped by artwork or watermark-sized text, as positioned, editable
//! shapes to avoid reflowing overlays; other pages flow with images inline. Excel puts each page
//! on a worksheet (detected tables as cell grids); PowerPoint puts each page on a slide, every
//! paragraph, picture and table where it sits on the page.

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

mod as_docx;
mod as_html;
mod as_markdown;
mod as_rtf;
mod flow;
mod layout;
mod pptx;
mod xlsx;
mod zip;

pub use as_docx::{docx, docx_with_language};
pub use as_html::{html, html_simple, html_simple_with_language, html_with_language};
pub use as_markdown::markdown;
pub use as_rtf::rtf;
pub use layout::{Block, Cell, Image, Page, Table};
pub use pptx::pptx;
pub use xlsx::xlsx;
pub use zip::Zip;

pub(crate) use as_docx::rgb8;
pub(crate) use as_html::{allowed, esc};
pub(crate) use layout::{Item, items, reading_order, tables};

#[cfg(test)]
use as_docx::{MAX_MEDIA, docx_table};
#[cfg(test)]
use as_html::base64;
#[cfg(test)]
use as_markdown::{emphasis, paragraph};
#[cfg(test)]
use flow::list_item;
#[cfg(test)]
use layout::{LOOKUP_STEPS, MAX_COLS, body_size};

/// A text block's width and height before rotation (points, each at least 1 and within
/// ±`limit`): the axis-aligned box for level text, else one line of the font size tall and as
/// wide as the box allows at that angle.
fn rotated_size(b: &Block, limit: f64) -> (f64, f64) {
    let num = |n: f64| if n.is_finite() { n.clamp(-limit, limit) } else { 0.0 };
    let rotation = num(-b.rotation).rem_euclid(360.0);
    let (sin, cos) = rotation.to_radians().sin_cos();
    let (bw, bh) = (num(b.rect[2] - b.rect[0]).max(1.0), num(b.rect[3] - b.rect[1]).max(1.0));
    let h = if b.rotation.abs() > 0.1 { num(b.size).max(1.0) } else { bh };
    // Recover the unrotated width from the axis-aligned box. Use the larger axis so
    // quarter turns and 45-degree watermarks do not divide by (nearly) zero.
    let w = if b.rotation.abs() <= 0.1 {
        bw
    } else if cos.abs() >= sin.abs() {
        (bw - h * sin.abs()) / cos.abs()
    } else {
        (bh - h * cos.abs()) / sin.abs()
    };
    (num(w).max(1.0), h)
}

/// `docProps/core.xml` with the document title.
fn core_xml(title: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:title>{}</dc:title></cp:coreProperties>",
        esc(title)
    )
}

#[cfg(test)]
mod tests;
