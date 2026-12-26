//! Proof that an Arabic paragraph set in a stripped subset becomes editable once the app imports
//! the full face and names it as the paragraph's font.
//!
//! The fixture is the shape a PowerPoint export has: a PDF whose Arabic paragraph is set in a
//! subset of a face that holds only the text's glyphs, with GSUB and GPOS stripped and the family
//! name anonymised, so the editor cannot shape Arabic out of it. Point ARABIC_SUBSET_PDF at one.
//! The test runs the app's two calls in order (text_font_import, then text_edit with
//! font_resource) and renders the page before and after.
//!
//! Needs the bundled faces (`CRAFT_FONTS_DIR`) and the fixture:
//!
//! ```text
//! CRAFT_FONTS_DIR=engine/fonts-craft ARABIC_SUBSET_PDF=target/proof/arabic-subset.pdf \
//!   cargo test -p pdfcraft-engine --test it arabic_subset_proof -- --nocapture
//! ```
use pdfcraft_engine::{BlockStyle, Edit, Session};
use pdfcraft_render::{PageRenderer, RenderRequest};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The text the fixture is set in, and the text the edit puts there: the same characters in the
/// other order, so the edit stays inside what the subset holds and the refusal is the one the app
/// showed him (a face that cannot shape), not a face that is simply missing a glyph.
const BEFORE: &str = "سَلَام عَلَيْكُم";
const AFTER: &str = "عَلَيْكُم سَلَام";
/// A second edit, once the full face is in the page: a mark and digits the subset never had.
const EXTRA: &str = "سَلَامٌ عَلَيْكُم ١٢٣";

fn proof_dir() -> PathBuf {
    let dir = PathBuf::from(std::env::var("PROOF_DIR").unwrap_or_else(|_| "target/proof".into()));
    std::fs::create_dir_all(&dir).expect("proof dir");
    dir
}

fn fixture() -> Option<Arc<Vec<u8>>> {
    let path = std::env::var("ARABIC_SUBSET_PDF").ok()?;
    Some(Arc::new(std::fs::read(&path).unwrap_or_else(|e| panic!("read {path}: {e}"))))
}

/// The page as a PPM (P6): this test binary has no image crate, and the workflow turns it into a
/// PNG. Premultiplied RGBA is composited over white, the way a page is shown.
fn render(bytes: Arc<Vec<u8>>, path: &Path) {
    let mut renderer = PageRenderer::new(bytes, Default::default());
    let page = renderer.render(RenderRequest { page: 0, scale: 3.0, ..Default::default() });
    assert!(page.error.is_none(), "{:?}", page.error);
    let mut out = format!("P6\n{} {}\n255\n", page.width, page.height).into_bytes();
    for px in page.rgba.chunks_exact(4) {
        let a = u32::from(px[3]);
        for c in &px[..3] {
            out.push((u32::from(*c) + 255 * (255 - a) / 255).min(255) as u8);
        }
    }
    std::fs::write(path, out).expect("ppm");
    println!("rendered {} ({}x{})", path.display(), page.width, page.height);
}

fn is_arabic(c: char) -> bool {
    ('\u{0600}'..='\u{06FF}').contains(&c)
}

#[test]
fn arabic_subset_proof() {
    // A plain `cargo test` has neither the fixture nor the bundled faces: skip, as the document
    // font tests do, rather than fail a run that never meant to prove this.
    let Some(original) = fixture() else {
        eprintln!("set ARABIC_SUBSET_PDF to the fixture to run this proof");
        return;
    };
    if pdfcraft_fonts::embedding::matching_faces("Cairo").is_empty() {
        eprintln!("set CRAFT_FONTS_DIR to a checkout with the bundled Cairo to run this proof");
        return;
    }
    let dir = proof_dir();
    render(original.clone(), &dir.join("before.ppm"));

    let mut s = Session::new();
    let id = s.open("arabic-subset.pdf", None, original, None).expect("open fixture");

    // The paragraph to edit: the Arabic run, whose family is the anonymised "10".
    let blocks = s.get(id).unwrap().text_blocks(0);
    let block = blocks
        .iter()
        .position(|b| b.editor_text.chars().any(is_arabic))
        .expect("the fixture has an Arabic paragraph");
    println!(
        "page: {} paragraph(s); editing #{}: {} chars, font {:?}, reads back as the fixture's text: {}",
        blocks.len(),
        block + 1,
        blocks[block].editor_text.chars().count(),
        blocks[block].base_font,
        blocks[block].editor_text == BEFORE
    );

    // 1) Without the full face the engine refuses: the message the app showed him.
    let refusal = s.apply(id, Edit::EditTextBlock { page: 0, block, text: AFTER.into(), style: BlockStyle::default() });
    let message = refusal.expect_err("the stripped subset cannot shape Arabic").to_string();
    println!("refused with: {message}");
    assert!(
        message.contains("complex text needs the complete source TrueType/OpenType face"),
        "unexpected refusal: {message}"
    );

    // 2) The app's import: the bundled full Cairo Bold, registered on the page.
    let bold = pdfcraft_fonts::embedding::matching_faces("Cairo")
        .into_iter()
        .find(|f| f.style == "Bold")
        .expect("the bundled Cairo Bold is in this build");
    let bytes = bold.bytes.to_vec();
    s.apply(id, Edit::RegisterTextFont { page: 0, bytes: Arc::new(bytes.clone()) }).expect("import Cairo Bold");
    let resource = s
        .get(id)
        .unwrap()
        .text_editor_fonts(0)
        .into_iter()
        .find(|f| f.bytes == bytes)
        .expect("the imported face is a page font")
        .resource;
    println!("imported as {resource}");
    for f in s.get(id).unwrap().text_editor_fonts(0) {
        println!("  editor font {:?}: face {:?}, {} bytes", f.resource, f.face, f.bytes.len());
    }

    // 3) The app's edit: the same paragraph, that face named, new text.
    let style = BlockStyle { resource: Some(resource.clone()), ..Default::default() };
    s.apply(id, Edit::EditTextBlock { page: 0, block, text: AFTER.into(), style: style.clone() }).expect("edit with the full face");

    let after = s.get(id).unwrap().text_blocks(0);
    let edited = after.iter().find(|b| b.editor_text == AFTER).unwrap_or_else(|| {
        panic!("the edit did not land: {:?}", after.iter().map(|b| (b.editor_text.chars().count(), b.base_font.clone())).collect::<Vec<_>>())
    });
    println!("after the edit: {} paragraph(s); the edited one is set in {:?}", after.len(), edited.base_font);
    assert!(edited.base_font.contains("Cairo"), "the paragraph is set in the imported Cairo: {:?}", edited.base_font);

    // 4) Saved, reopened: the text and the face are still there, and a second edit needs no import.
    let saved = s.save_bytes(id).expect("save");
    std::fs::write(dir.join("edited.pdf"), &saved[..]).expect("write the edited pdf");
    render(saved.clone(), &dir.join("after.ppm"));

    let re = s.open("edited.pdf", None, saved.clone(), None).expect("reopen");
    let reopened = s.get(re).unwrap().text_blocks(0);
    let kept = reopened.iter().find(|b| b.editor_text == AFTER).unwrap_or_else(|| {
        panic!("the text did not survive the save: {:?}", reopened.iter().map(|b| b.editor_text.chars().count()).collect::<Vec<_>>())
    });
    println!("after save and reopen: {:?} in {:?}", kept.editor_text.chars().count(), kept.base_font);

    // 5) A second edit on the saved file needs no import at all, and reaches characters the
    // subset never held: a mark and digits.
    let again = reopened.iter().position(|b| b.editor_text == AFTER).expect("the edited paragraph");
    s.apply(re, Edit::EditTextBlock { page: 0, block: again, text: EXTRA.into(), style }).expect("second edit");
    let last = s.get(re).unwrap().text_blocks(0);
    assert!(last.iter().any(|b| b.editor_text == EXTRA), "the second edit landed");
    println!("second edit on the saved file, with a mark and digits: ok");

    // 6) Justified: the same paragraph re-set to a narrow width with align justify. Every row but
    // the last has to fill that width; the last one stays short, as a justified paragraph does.
    let long = "سَلَامٌ عَلَيْكُم وَرَحْمَةُ اللهِ وَبَرَكَاتُهُ";
    let justify = BlockStyle {
        resource: Some(resource.clone()),
        align: Some(pdfcraft_engine::TextAlign::Justify),
        width: Some(150.0),
        ..Default::default()
    };
    let now = s.get(re).unwrap().text_blocks(0);
    let target = now.iter().position(|b| b.editor_text == EXTRA).expect("the paragraph to justify");
    s.apply(re, Edit::EditTextBlock { page: 0, block: target, text: long.into(), style: justify.clone() }).expect("justify the paragraph");
    let rows = s.get(re).unwrap().text_lines(0);
    assert!(rows.len() >= 2, "the justified paragraph wraps into rows: {} row(s)", rows.len());
    let filled: Vec<f64> = rows.iter().take(rows.len() - 1).map(|l| l.rect[2] - l.rect[0]).collect();
    let last_row = rows.last().map(|l| l.rect[2] - l.rect[0]).unwrap_or(0.0);
    println!("justified: {} row(s), filled widths {:?}, last {last_row:.1}", rows.len(), filled);
    assert!(filled.iter().all(|w| (w - 150.0).abs() < 4.0), "every row but the last fills the width: {filled:?}");
    assert!(last_row < 150.0 - 4.0, "the last row is not stretched: {last_row}");
    let saved_justified = s.save_bytes(re).expect("save the justified document");
    std::fs::write(dir.join("justified.pdf"), &saved_justified[..]).expect("write the justified pdf");
    render(saved_justified.clone(), &dir.join("justified.ppm"));
    let jr = s.open("justified.pdf", None, saved_justified, None).expect("reopen the justified document");
    let kept_rows = s.get(jr).unwrap().text_lines(0);
    assert!(
        kept_rows.iter().take(kept_rows.len().saturating_sub(1)).all(|l| (l.rect[2] - l.rect[0] - 150.0).abs() < 4.0),
        "the justification survives a save and reopen"
    );
    println!("justified rows still fill the width after save and reopen: ok");

    // 7) Direction: the same paragraph forced right to left and then left to right. The rows are
    // placed differently, which is what the toggle is for, and the text survives either way.
    let mixed = "سَلَام 123";
    let mut rtl = justify.clone();
    rtl.align = Some(pdfcraft_engine::TextAlign::Right);
    rtl.direction = Some(true);
    let block_now = s.get(jr).unwrap().text_blocks(0);
    let mixed_at = block_now.first().map(|_| 0).unwrap_or(0);
    s.apply(jr, Edit::EditTextBlock { page: 0, block: mixed_at, text: mixed.into(), style: rtl.clone() }).expect("right-to-left");
    let rtl_pixels = s.get(jr).unwrap().display.clone();
    let mut ltr = rtl.clone();
    ltr.direction = Some(false);
    s.apply(jr, Edit::EditTextBlock { page: 0, block: mixed_at, text: mixed.into(), style: ltr }).expect("left-to-right");
    let ltr_pixels = s.get(jr).unwrap().display.clone();
    assert_ne!(rtl_pixels, ltr_pixels, "forcing the direction changes where the row is drawn");
    let saved_dir = s.save_bytes(jr).expect("save the directed document");
    std::fs::write(dir.join("directed.pdf"), &saved_dir[..]).expect("write the directed pdf");
    render(saved_dir.clone(), &dir.join("directed.ppm"));
    let dr = s.open("directed.pdf", None, saved_dir, None).expect("reopen the directed document");
    assert!(
        s.get(dr).unwrap().text_blocks(0).iter().any(|b| b.editor_text == mixed),
        "the directed paragraph reads back after a save and reopen"
    );
    println!("direction forced both ways, saved, reopened: ok");
}
