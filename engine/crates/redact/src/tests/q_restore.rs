//! `Q` inside a text object restores the text and text line matrices (ISO 32000-2 §9.4.1 as
//! corrected by the PDF Association's errata, issue 368; PdfCraft #4831), as the renderer does.
//! While the redaction walk carried the pen across `Q`, it measured the text after it elsewhere
//! than it is drawn: a mark over that text on screen removed nothing, and the check agreed.

use super::*;

/// "AA" at 10 pt ends at x = 20; the move inside `q`/`Q` is undone, so SECRET is drawn from x = 20
/// to 50, not from 120.
#[test]
fn text_after_a_q_q_pair_inside_its_text_object_is_where_the_renderer_draws_it() {
    for src in [
        &b"BT /F1 10 Tf 10 100 Td (AA) Tj q 100 0 Td Q (SECRET) Tj ET"[..],
        // A font change inside `q`/`Q` is undone too.
        b"BT /F1 10 Tf 10 100 Td (AA) Tj q /F1 30 Tf (B) Tj Q (SECRET) Tj ET",
    ] {
        let mut doc = one_page(src, "", vec![]);
        mark(&mut doc, 0, &[[20.0, 95.0, 50.0, 110.0]], "");
        let r = apply(&mut doc, None).unwrap();
        let c = content(&doc, 0);
        assert!(!c.contains("SECRET"), "{}: {c}", String::from_utf8_lossy(src));
        assert!(c.contains("(AA)"), "the text before the mark stays: {c}");
        assert!(r.glyphs >= 6, "{r:?}");
        assert!(!write_full(&doc, &SaveOptions::default()).unwrap().windows(6).any(|w| w == b"SECRET"));
    }
}

/// The text line matrix is restored as well: `T*` after `Q` starts the next line from the line
/// before `q`, at y = 100 - 14.
#[test]
fn the_next_line_after_q_starts_from_the_line_before_q() {
    let mut doc = one_page(b"BT /F1 10 Tf 14 TL 10 100 Td (AA) Tj q 100 0 Td Q T* (SECRET) Tj ET", "", vec![]);
    mark(&mut doc, 0, &[[10.0, 82.0, 40.0, 96.0]], "");
    apply(&mut doc, None).unwrap();
    assert!(!content(&doc, 0).contains("SECRET"), "{}", content(&doc, 0));
}
