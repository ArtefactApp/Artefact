//! Damaged files the reader repairs (PdfCraft #6561): a last update without `/Prev` cuts the page
//! tree off the cross-reference chain. Opened as the chain says, the file had no pages, and a save
//! wrote it without them; it is rebuilt from its object headers instead, as the renderer does.

use std::sync::Arc;

use pdfcraft_cos::{Dict, Document, Object, SaveOptions, write_full, write_incremental};

/// The width (`/MediaBox` x1) of each of `pages`, in order.
fn page_widths(pages: &[Dict]) -> Vec<Option<i64>> {
    pages.iter().map(|p| p.get(b"MediaBox").and_then(Object::as_array).and_then(|b| b.get(2)).and_then(Object::as_int)).collect()
}

/// The pages of `doc` in page-tree order, as the dictionaries the document holds.
fn page_tree_pages(doc: &Document) -> Vec<Dict> {
    let catalog = doc.get(doc.root().expect("root"));
    let pages = doc.resolve(catalog.as_dict().and_then(|c| c.get(b"Pages")).expect("/Pages"));
    let kids = pages.as_dict().and_then(|p| p.get(b"Kids")).and_then(Object::as_array).cloned().unwrap_or_default();
    kids.iter().filter_map(|k| doc.resolve(k).as_dict().cloned()).collect()
}

/// ISO 32000-2 §7.5.6 and §7.5.8.2: an update reaches the revisions before it through `/Prev`.
/// One without it cuts them off, page tree and all. The file is rebuilt from its object headers
/// as a damaged one is, so its page tree is found, the newest definition of each object wins, and
/// the repair log says why; a save rewrites it in full, with every page.
#[test]
fn an_update_without_prev_is_rebuilt_with_its_page_tree_and_a_repair_note() {
    let original = pdfcraft_testkit::update_without_prev(false);
    let doc = Document::open(Arc::new(original.clone())).expect("the unlinked file opens");
    let pages = page_tree_pages(&doc);
    assert_eq!(pages.len(), 3);
    assert!(pages.first().is_some_and(|p| p.contains(b"Annots")), "the update's page wins: {pages:?}");
    assert!(doc.reconstructed() && doc.rebuilt_unlinked_update());
    assert!(doc.repair_log().iter().any(|l| l.contains("no /Prev")), "{:?}", doc.repair_log());
    let catalog = doc.get(doc.root().expect("root"));
    assert!(catalog.as_dict().is_some_and(|c| c.contains(b"Lang")), "the update's catalog wins");

    for saved in [write_incremental(&doc, &SaveOptions::default()).expect("saves"), write_full(&doc, &SaveOptions::default()).expect("saves")] {
        let reopened = Document::open(Arc::new(saved)).expect("the saved file opens");
        let pages = page_tree_pages(&reopened);
        assert_eq!(page_widths(&pages), [Some(200), Some(300), Some(400)], "every page is saved, in order");
        assert!(pages.first().is_some_and(|p| p.contains(b"Annots")), "the update's page is saved: {pages:?}");
        let catalog = reopened.get(reopened.root().expect("root"));
        assert!(catalog.as_dict().is_some_and(|c| c.contains(b"Lang")), "the update's catalog is saved");
        assert!(reopened.repair_log().is_empty(), "{:?}", reopened.repair_log());
    }
    // Opening never changes the original bytes.
    assert_eq!(original, pdfcraft_testkit::update_without_prev(false));

    // The same file with `/Prev` reads through its chain, as before.
    let linked = Document::open(Arc::new(pdfcraft_testkit::update_without_prev(true))).expect("the linked file opens");
    assert_eq!(page_tree_pages(&linked).len(), 3);
    assert!(!linked.reconstructed() && !linked.rebuilt_unlinked_update());
    assert_eq!(linked.revisions().len(), 2);
    assert!(linked.repair_log().is_empty(), "{:?}", linked.repair_log());
}

/// A hybrid update (ISO 32000-2 §7.5.8.4) without `/Prev`: its `/XRefStm` stream belongs to the
/// update, so the earlier revision is cut off just the same, and the file is rebuilt.
#[test]
fn a_hybrid_update_without_prev_is_rebuilt_too() {
    let doc = Document::open(Arc::new(pdfcraft_testkit::hybrid_update_without_prev(false))).expect("the unlinked file opens");
    let pages = page_tree_pages(&doc);
    assert_eq!(pages.len(), 3);
    assert!(pages.first().is_some_and(|p| p.contains(b"Annots")), "the update's page wins: {pages:?}");
    assert!(doc.rebuilt_unlinked_update(), "{:?}", doc.repair_log());
    assert!(doc.repair_log().iter().any(|l| l.contains("no /Prev")), "{:?}", doc.repair_log());
    let catalog = doc.get(doc.root().expect("root"));
    assert!(catalog.as_dict().is_some_and(|c| c.contains(b"Lang")), "the update's catalog wins");
    let linked = Document::open(Arc::new(pdfcraft_testkit::hybrid_update_without_prev(true))).expect("the linked file opens");
    assert_eq!(page_tree_pages(&linked).len(), 3);
    assert!(!linked.rebuilt_unlinked_update() && linked.repair_log().is_empty(), "{:?}", linked.repair_log());
    assert_eq!(linked.revisions().len(), 2);
}

/// A healthy file with one revision, and one with an update linked by `/Prev`, read as before:
/// nothing rebuilt, nothing logged.
#[test]
fn healthy_files_are_not_rebuilt() {
    let one = pdfcraft_testkit::Pdf::new()
        .objs(vec![
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_vec(),
        ])
        .build();
    let doc = Document::open(Arc::new(one)).unwrap();
    assert!(!doc.reconstructed() && !doc.rebuilt_unlinked_update() && doc.repair_log().is_empty());
    assert_eq!(page_tree_pages(&doc).len(), 1);
}

/// Hostile shapes around the check: an update without `/Prev` whose catalog has no `/Pages`, or a
/// `/Pages` that is not a dictionary, in a file cut off anywhere, opens or fails without a panic.
#[test]
fn cut_and_broken_unlinked_files_do_not_panic() {
    let file = pdfcraft_testkit::update_without_prev(false);
    for cut in (0..file.len()).step_by(37) {
        let _ = std::panic::catch_unwind(|| Document::open(Arc::new(file[..cut].to_vec()))).expect("no panic");
    }
    for (from, to) in [(&b"/Pages 2 0 R /Lang"[..], &b"/Pages 9 0 R /Lang"[..]), (b"/Pages 2 0 R /Lang", b"/Pages(2 0 R)/Lang")] {
        let pos = file.windows(from.len()).rposition(|w| w == from).unwrap();
        let mut broken = file.clone();
        broken[pos..pos + from.len()].copy_from_slice(to);
        let _ = std::panic::catch_unwind(|| Document::open(Arc::new(broken))).expect("no panic");
    }
}
