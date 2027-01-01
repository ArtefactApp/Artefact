//! A file whose last update has no `/Prev` (PdfCraft #6561): the viewer's inspection and the editor's
//! document model both rebuild it, so they agree on its three pages and its link, and the viewer
//! says it was rebuilt. A healthy linked copy reads as before, with no warning.

use std::sync::Arc;

#[test]
fn an_update_without_prev_shows_the_page_tree_and_says_it_was_rebuilt() {
    let bytes = Arc::new(pdfcraft_testkit::update_without_prev(false));
    let info = pdfcraft_render::inspect(bytes.clone(), None).expect("the unlinked file opens");
    assert_eq!(info.pages.iter().map(|p| p.width).collect::<Vec<_>>(), [200.0, 300.0, 400.0]);
    assert_eq!(info.warnings.len(), 1, "{:?}", info.warnings);
    assert!(info.warnings[0].contains("no link (/Prev)"), "{:?}", info.warnings);
    // The structure is read from the rebuilt table as well: the second page's link.
    assert_eq!(info.links.len(), 1, "{:?}", info.links);
    let cos = pdfcraft_cos::Document::open(bytes).expect("cos opens it");
    assert!(cos.rebuilt_unlinked_update());
    assert_eq!(pdfcraft_model::pages(&cos).len(), 3, "the editor sees the pages the viewer shows");

    let linked = pdfcraft_render::inspect(Arc::new(pdfcraft_testkit::update_without_prev(true)), None).expect("the linked file opens");
    assert_eq!(linked.pages.len(), 3);
    assert!(linked.warnings.is_empty(), "{:?}", linked.warnings);
    assert_eq!(linked.links.len(), 1);
}

#[test]
fn a_hybrid_update_without_prev_is_rebuilt_as_the_document_model_rebuilds_it() {
    let bytes = Arc::new(pdfcraft_testkit::hybrid_update_without_prev(false));
    let info = pdfcraft_render::inspect(bytes.clone(), None).expect("the unlinked hybrid file opens");
    assert_eq!(info.pages.iter().map(|p| p.width).collect::<Vec<_>>(), [200.0, 300.0, 400.0]);
    assert!(info.warnings.iter().any(|w| w.contains("no link (/Prev)")), "{:?}", info.warnings);
    assert!(pdfcraft_cos::Document::open(bytes).expect("cos opens it").rebuilt_unlinked_update());
    let bytes = Arc::new(pdfcraft_testkit::hybrid_update_without_prev(true));
    let linked = pdfcraft_render::inspect(bytes.clone(), None).expect("the linked hybrid file opens");
    assert_eq!(linked.pages.len(), 3);
    assert!(linked.warnings.is_empty(), "{:?}", linked.warnings);
    assert!(!pdfcraft_cos::Document::open(bytes).expect("cos opens it").rebuilt_unlinked_update());
}
