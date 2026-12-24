//! The backend contract, on the mock and on the real engine: open, pages,
//! tiles, text, search, annotations round trip, sheets.

use std::time::{Duration, Instant};

use artefact_app::backend::*;
use artefact_app::mock::Data;

/// Polls `backend` until `f` gives a value (the threaded backends).
fn wait<T>(backend: &mut dyn Backend, mut f: impl FnMut(&mut dyn Backend) -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        backend.poll();
        if let Some(v) = f(backend) {
            return v;
        }
        assert!(start.elapsed() < Duration::from_secs(60), "the backend took too long");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn ready<T: Clone>(f: Fetch<T>) -> Option<T> {
    match f {
        Fetch::Ready(v) => Some(v),
        Fetch::Pending => None,
        Fetch::Failed(e) => panic!("failed: {e}"),
    }
}

fn done(backend: &mut dyn Backend, t: Ticket) -> std::result::Result<String, BackendError> {
    wait(backend, |b| b.take_done(t))
}

fn mock() -> (Box<dyn Backend>, Data) {
    let data = Data::new();
    (Box::new(MockBackend::with_documents(data.documents.clone())), data)
}

const Q3: DocId = DocId(1);

#[test]
fn mock_opens_draws_and_finds() {
    let (mut b, data) = mock();
    let info = ready(b.info(Q3)).expect("inline: ready at once");
    assert_eq!(info.page_count(), data.doc(Q3).unwrap().pages);
    assert_eq!(info.kind, DocKind::Pdf);
    let page = info.page(0).unwrap();
    assert_eq!((page.width, page.height), (595.0, 842.0));

    // A tile at 2x, then the whole page.
    let tile = TileKey {
        page: 0,
        scale: Scale::new(2.0),
        rect: Some(PxRect { x: 0, y: 0, width: 512, height: 512 }),
        generation: info.generation,
    };
    b.request_tiles(Q3, &[tile]);
    let tiles = b.take_tiles(Q3);
    assert_eq!(tiles.len(), 1);
    let img = tiles[0].1.as_ref().unwrap();
    assert_eq!((img.width, img.height), (512, 512));
    assert_eq!(img.rgba.len(), 512 * 512 * 4);
    // Not all white: the heading and text are drawn.
    assert!(img.rgba.chunks(4).any(|p| p[0] < 128));
    // Deterministic.
    b.request_tiles(Q3, &[tile]);
    assert_eq!(b.take_tiles(Q3)[0].1.as_ref().unwrap(), img);

    let text = ready(b.page_text(Q3, 0)).unwrap();
    assert!(text.len() > 100);
    assert!(text.plain_text().starts_with("Q3 report"));
    let w = text.word_at(text.glyphs[0].rect.x0 + 1.0, text.glyphs[0].rect.y0 + 2.0, 2.0).unwrap();
    assert_eq!(text.text(w), "Q3");

    b.search(Q3, "artefact", SearchOptions::default(), 0);
    let s = b.search_state(Q3).unwrap();
    assert!(s.done);
    assert_eq!(s.pages_done, info.page_count());
    assert!(s.hits.len() >= info.page_count() as usize, "every page mentions Artefact");
    assert!(s.hits[0].context.contains("Artefact"));
}

#[test]
fn mock_annotation_round_trip_and_undo() {
    let (mut b, _) = mock();
    let g0 = ready(b.info(Q3)).unwrap().generation;
    let text = ready(b.page_text(Q3, 0)).unwrap();
    let range = text.find("artefact", false, false)[0].clone();
    let t = b.add_annotation(
        Q3,
        NewAnnotation::Markup {
            page: 0,
            kind: MarkupKind::Highlight,
            rects: text.rects(range),
            color: 0xFFE066,
            opacity: 1.0,
            contents: String::new(),
        },
    );
    done(&mut *b, t).unwrap();
    let info = ready(b.info(Q3)).unwrap();
    assert!(info.generation > g0);
    assert!(info.dirty);
    assert_eq!(info.undo.as_deref(), Some("Add highlight"));
    let list = ready(b.annotations(Q3)).unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].kind, AnnotKind::Highlight);

    let t = b.edit_annotation(Q3, list[0].at, AnnotEdit { color: Some(0x00FF00), ..Default::default() });
    done(&mut *b, t).unwrap();
    assert_eq!(ready(b.annotations(Q3)).unwrap()[0].color, Some(0x00FF00));

    let t = b.save(Q3);
    done(&mut *b, t).unwrap();
    assert!(!ready(b.info(Q3)).unwrap().dirty);

    let t = b.delete_annotation(Q3, list[0].at);
    done(&mut *b, t).unwrap();
    assert!(ready(b.annotations(Q3)).unwrap().is_empty());
    let t = b.undo(Q3);
    done(&mut *b, t).unwrap();
    assert_eq!(ready(b.annotations(Q3)).unwrap().len(), 1);

    // A reply, a Fill & Sign tick, a signature.
    let first = ready(b.annotations(Q3)).unwrap()[0].at;
    let t = b.reply(Q3, first, "Agreed");
    done(&mut *b, t).unwrap();
    let list = ready(b.annotations(Q3)).unwrap();
    assert!(list.iter().any(|a| a.reply_to == Some(first.index) && a.contents == "Agreed"));
    let mark = FillSign {
        page: 0,
        kind: FillSignKind::Check,
        at: [100.0, 700.0],
        text: None,
        image: None,
        font_size: None,
    };
    let t = b.fill_sign(Q3, mark);
    done(&mut *b, t).unwrap();
    assert_eq!(ready(b.annotations(Q3)).unwrap().len(), 3);
    assert!(ready(b.signatures(Q3)).unwrap().is_empty());
    let req = SignRequest {
        id: "id.p12".into(),
        password: "pw".into(),
        page: Some(0),
        rect: Some(PtRect::new(50.0, 700.0, 250.0, 760.0)),
        ..Default::default()
    };
    let t = b.sign(Q3, req);
    done(&mut *b, t).unwrap();
    assert!(ready(b.signatures(Q3)).unwrap()[0].signed);
}

#[test]
fn mock_pages_password_sheets_and_paragraphs() {
    let (mut b, _) = mock();
    // Rotate then move: sizes swap, the count stays.
    ready(b.info(Q3)).unwrap();
    let t = b.page_op(Q3, PageOp::Rotate { pages: vec![0], degrees: 90 });
    done(&mut *b, t).unwrap();
    let info = ready(b.info(Q3)).unwrap();
    assert_eq!((info.pages[0].width, info.pages[0].rotation), (842.0, 90));
    let t = b.page_op(Q3, PageOp::Delete { pages: vec![1] });
    done(&mut *b, t).unwrap();
    assert_eq!(ready(b.info(Q3)).unwrap().page_count(), 11);

    // The protected document.
    assert_eq!(b.info(PROTECTED), Fetch::Failed(BackendError::NeedsPassword));
    b.unlock(PROTECTED, "nope");
    assert_eq!(b.info(PROTECTED), Fetch::Failed(BackendError::WrongPassword));
    b.unlock(PROTECTED, PROTECTED_PASSWORD);
    assert!(ready(b.info(PROTECTED)).unwrap().encrypted);

    // A workbook.
    let budget = DocId(4);
    let sheets = ready(b.sheets(budget)).unwrap();
    assert_eq!(sheets[0].name, "Summary");
    let w = CellWindow { sheet: 0, row0: 0, rows: 50, col0: 0, cols: 20 };
    let cells = ready(b.sheet_cells(budget, w)).unwrap();
    assert!(cells.iter().any(|c| c.row == 0 && c.text == "Item" && c.bold));
    assert!(ready(b.sheet_input(budget, 0, 1, 5)).unwrap().starts_with("=SUM"));
    let t = b.set_cell(budget, 0, 1, 1, "1000");
    done(&mut *b, t).unwrap();
    let cells = ready(b.sheet_cells(budget, w)).unwrap();
    assert!(cells.iter().any(|c| c.row == 1 && c.col == 1 && c.text == "1000"));
    assert!(b.sheets(Q3).is_pending() || matches!(b.sheets(Q3), Fetch::Failed(BackendError::NoDocument)));
    let header = cells.iter().find(|c| c.row == 0 && c.col == 1).unwrap();
    assert_eq!(header.bottom.weight, 2);
    assert!(cells.iter().any(|c| c.col == 5 && c.bar > 0.0));
    let charts = ready(b.sheet_charts(budget, 0)).unwrap();
    assert_eq!(charts.len(), 1);
    assert!(charts[0].prims.contains("\"Rect\""));
    let pics = ready(b.sheet_pictures(budget, 1)).unwrap();
    assert!(pics[0].data.starts_with(&[0x89, b'P', b'N', b'G']));
    let stats = ready(b.sheet_stats(budget, 0, CellSpan { row0: 1, col0: 1, row1: 2, col1: 1 })).unwrap();
    assert_eq!((stats.filled, stats.numbers), (2, 2));
    assert_eq!(stats.max, 1000.0);
    assert!(stats.sum > 1000.0 && stats.min < 1000.0);
    let found = ready(b.sheet_find(budget, 0, "item 1", false, 100)).unwrap();
    assert!(found.len() >= 2, "Item 1, Item 10..");

    // Word paragraphs.
    let minutes = DocId(3);
    let paras = ready(b.paragraphs(minutes, 0)).unwrap();
    assert_eq!(paras[0].text, "Meeting minutes");
    let t = b.set_paragraph_text(minutes, 0, 0, "Minutes");
    done(&mut *b, t).unwrap();
    assert_eq!(ready(b.paragraphs(minutes, 0)).unwrap()[0].text, "Minutes");
}

#[test]
fn mock_edits_pdf_paragraphs() {
    let (mut b, _) = mock();
    let paras = ready(b.paragraphs(Q3, 0)).unwrap();
    assert!(paras.len() >= 2);
    let p = &paras[1];
    assert!(!p.font.is_empty());
    let edit = ParagraphEdit {
        text: Some("Changed text".into()),
        size: Some(16.0),
        bold: Some(true),
        italic: Some(true),
        color: Some(0xff0000),
        ..Default::default()
    };
    let t = b.edit_paragraph(Q3, 0, p.index, &edit);
    done(&mut *b, t).unwrap();
    let after = ready(b.paragraphs(Q3, 0)).unwrap();
    let q = after.iter().find(|q| q.index == p.index).unwrap();
    assert_eq!(q.text, "Changed text");
    assert_eq!((q.size, q.bold, q.italic, q.color), (16.0, true, true, 0xff0000));
    let info = ready(b.info(Q3)).unwrap();
    assert_eq!(info.undo.as_deref(), Some("Edit text"));
    let t = b.undo(Q3);
    done(&mut *b, t).unwrap();
    assert_eq!(ready(b.paragraphs(Q3, 0)).unwrap()[1].text, p.text);
}

#[test]
fn mock_threaded_is_async() {
    let data = Data::new();
    let mut b: Box<dyn Backend> = Box::new(MockBackend::threaded(data.documents.clone()));
    let info = wait(&mut *b, |b| ready(b.info(Q3)));
    let key = ThumbKey { page: 2, max_side: 200, generation: info.generation };
    b.request_thumbnails(Q3, &[key]);
    let thumbs = wait(&mut *b, |b| Some(b.take_thumbnails(Q3)).filter(|t| !t.is_empty()));
    let img = thumbs[0].1.as_ref().unwrap();
    assert_eq!(img.height, 200);
    b.search(Q3, "section", SearchOptions::default(), 3);
    let s = wait(&mut *b, |b| b.search_state(Q3).filter(|s| s.done));
    assert!(s.hits.len() >= 11, "pages 2..12 have a Section heading");
    assert!(!b.busy());
}

// ------------------------------------------------------------------ engine

#[cfg(feature = "engine")]
mod engine {
    use std::path::{Path, PathBuf};

    use super::*;

    fn engine_data() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../engine/mobile/tests/data")
    }

    /// A fresh folder with the engine's sample files, and a backend on it.
    fn setup(name: &str) -> (PathBuf, AppDirs) {
        let root = std::env::temp_dir().join(format!("artefact-backend-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let docs = root.join("docs");
        std::fs::create_dir_all(&docs).unwrap();
        for f in ["highlights-evince.pdf", "charts.xlsx"] {
            std::fs::copy(engine_data().join(f), docs.join(f)).unwrap();
        }
        let dirs = AppDirs { state: root.join("state"), documents: vec![docs] };
        (root, dirs)
    }

    fn backend(dirs: &AppDirs) -> Box<dyn Backend> {
        Box::new(EngineBackend::new(EngineSource::new(Library::open(dirs)), 2))
    }

    fn find(b: &mut dyn Backend, name: &str) -> DocId {
        b.library().unwrap().iter().find(|d| d.name == name).unwrap_or_else(|| panic!("{name} listed")).id
    }

    #[test]
    fn engine_pdf_round_trip() {
        let (root, dirs) = setup("pdf");
        let mut b = backend(&dirs);
        assert_eq!(b.name(), "engine");
        let doc = find(&mut *b, "highlights-evince.pdf");
        let info = wait(&mut *b, |b| ready(b.info(doc)));
        assert!(info.page_count() >= 1);
        assert_eq!(info.kind, DocKind::Pdf);
        let page = info.page(0).unwrap().clone();
        assert!(page.width > 100.0 && page.height > 100.0);

        // A 256 px tile at 1.5x.
        let key = TileKey {
            page: 0,
            scale: Scale::new(1.5),
            rect: Some(PxRect { x: 0, y: 0, width: 256, height: 256 }),
            generation: info.generation,
        };
        b.request_tiles(doc, &[key]);
        let tiles = wait(&mut *b, |b| Some(b.take_tiles(doc)).filter(|t| !t.is_empty()));
        assert_eq!(tiles[0].0, key);
        let img = tiles[0].1.as_ref().unwrap();
        assert_eq!((img.width, img.height), (256, 256));
        assert!(img.rgba.chunks(4).all(|p| p[3] == 255), "flattened on white");

        // Text boxes, then search for a word of the page.
        let text = wait(&mut *b, |b| ready(b.page_text(doc, 0)));
        assert!(!text.is_empty(), "the sample has text");
        assert!(text.glyphs.iter().all(|g| g.rect.x1 >= g.rect.x0 && g.rect.y1 >= g.rect.y0));
        let plain = text.plain_text();
        let word: String = plain
            .split(|c: char| !c.is_alphanumeric())
            .find(|w| w.chars().count() >= 4)
            .expect("a word on the page")
            .to_string();
        b.search(doc, &word, SearchOptions::default(), 0);
        let s = wait(&mut *b, |b| b.search_state(doc).filter(|s| s.done));
        assert!(!s.hits.is_empty(), "{word} is found");
        assert!(!s.hits[0].rects.is_empty());

        // Add a highlight on the word, save, reopen in a new session: it is there.
        let before = wait(&mut *b, |b| ready(b.annotations(doc))).len();
        let t = b.add_annotation(
            doc,
            NewAnnotation::Markup {
                page: s.hits[0].page,
                kind: MarkupKind::Highlight,
                rects: s.hits[0].rects.clone(),
                color: 0xFFE066,
                opacity: 1.0,
                contents: "from the test".into(),
            },
        );
        done(&mut *b, t).unwrap();
        let after = wait(&mut *b, |b| ready(b.annotations(doc)));
        assert_eq!(after.len(), before + 1);
        assert!(after.iter().any(|a| a.contents == "from the test" && a.kind == AnnotKind::Highlight));
        assert!(wait(&mut *b, |b| ready(b.info(doc))).dirty);
        let t = b.save(doc);
        done(&mut *b, t).unwrap();
        assert!(!wait(&mut *b, |b| ready(b.info(doc))).dirty);
        let t = b.close(doc, false);
        done(&mut *b, t).unwrap();
        drop(b);

        let mut b = backend(&dirs);
        let doc2 = find(&mut *b, "highlights-evince.pdf");
        assert_eq!(doc2, doc, "ids persist");
        let again = wait(&mut *b, |b| ready(b.annotations(doc2)));
        assert_eq!(again.len(), before + 1);
        assert!(again.iter().any(|a| a.contents == "from the test"));
        let t = b.close(doc2, true);
        done(&mut *b, t).unwrap();
        drop(b);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn engine_sheets_and_library() {
        let (root, dirs) = setup("sheets");
        let mut b = backend(&dirs);
        let doc = find(&mut *b, "charts.xlsx");
        let info = wait(&mut *b, |b| ready(b.info(doc)));
        assert_eq!(info.kind, DocKind::Sheets);
        let sheets = wait(&mut *b, |b| ready(b.sheets(doc)));
        assert!(!sheets.is_empty());
        let s = &sheets[0];
        let w = CellWindow { sheet: 0, row0: 0, rows: s.rows.max(1), col0: 0, cols: s.cols.max(1) };
        let cells = wait(&mut *b, |b| ready(b.sheet_cells(doc, w)));
        assert!(!cells.is_empty());

        // Stars and recents persist.
        b.set_starred(doc, true);
        b.touch_recent(doc);
        drop(b);
        let mut b = backend(&dirs);
        assert!(b.library().unwrap().iter().any(|d| d.id == doc && d.starred));
        assert_eq!(b.recents(), vec![doc]);
        drop(b);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn engine_tools_round_trip() {
        let (root, dirs) = setup("tools");
        let docs = dirs.documents[0].clone();
        let mut b = backend(&dirs);
        let doc = find(&mut *b, "highlights-evince.pdf");
        let _ = wait(&mut *b, |b| ready(b.info(doc)));

        // Compress (doc_optimize).
        let compressed = docs.join("compressed.pdf");
        let t = b.tool(
            doc,
            "doc_optimize",
            &serde_json::json!({
                "path": compressed.to_string_lossy(),
                "color": { "downsample": true, "ppi": 150, "above_ppi": 225, "compression": "jpeg", "quality": 60 },
                "gray": { "downsample": true, "ppi": 150, "above_ppi": 225, "compression": "jpeg", "quality": 60 },
                "discard_thumbnails": true,
                "remove_unreferenced_dests": true,
            })
            .to_string(),
        );
        done(&mut *b, t).expect("doc_optimize");
        assert!(compressed.is_file() && std::fs::metadata(&compressed).unwrap().len() > 0);
        let c_id = b.add_path(&compressed).unwrap();
        assert!(wait(&mut *b, |b| ready(b.info(c_id))).page_count() >= 1);

        // Encrypt (doc_protect) and verify NeedsPassword + unlock + unprotect.
        let protected = docs.join("protected.pdf");
        let t = b.tool(
            doc,
            "doc_protect",
            &serde_json::json!({
                "path": protected.to_string_lossy(),
                "open_password": "secret!",
            })
            .to_string(),
        );
        done(&mut *b, t).expect("doc_protect");
        let p_id = b.add_path(&protected).unwrap();
        let err = wait(&mut *b, |b| match b.info(p_id) {
            Fetch::Failed(e) => Some(e),
            Fetch::Ready(i) => panic!("expected NeedsPassword, got ready {:?}", i.name),
            Fetch::Pending => None,
        });
        assert!(matches!(err, BackendError::NeedsPassword), "got {err:?}");
        b.unlock(p_id, "secret!");
        assert!(wait(&mut *b, |b| ready(b.info(p_id))).page_count() >= 1);

        let unlocked = docs.join("unlocked.pdf");
        let t = b.tool(
            p_id,
            "doc_unprotect",
            &serde_json::json!({ "path": unlocked.to_string_lossy() }).to_string(),
        );
        done(&mut *b, t).expect("doc_unprotect");
        let u_id = b.add_path(&unlocked).unwrap();
        assert!(wait(&mut *b, |b| ready(b.info(u_id))).page_count() >= 1);

        // Export to docx.
        let docx = docs.join("out.docx");
        let t = b.export(doc, "docx", &docx);
        done(&mut *b, t).expect("export docx");
        assert!(docx.is_file() && std::fs::metadata(&docx).unwrap().len() > 0);

        // Combine two PDFs.
        let combined = docs.join("combined.pdf");
        let src = b.path(doc).unwrap();
        let t = b.tool(
            doc,
            "doc_combine",
            &serde_json::json!({
                "paths": [src.to_string_lossy(), compressed.to_string_lossy()],
                "out": combined.to_string_lossy(),
            })
            .to_string(),
        );
        done(&mut *b, t).expect("doc_combine");
        let m_id = b.add_path(&combined).unwrap();
        assert!(wait(&mut *b, |b| ready(b.info(m_id))).page_count() >= 2);

        // Crop (page_set_box).
        let t = b.tool(
            c_id,
            "page_set_box",
            &serde_json::json!({ "rect_fractions": [0.1, 0.1, 0.9, 0.9], "pages": [1] }).to_string(),
        );
        done(&mut *b, t).expect("page_set_box");

        // Text to PDF.
        let text_pdf = docs.join("from-text.pdf");
        let t = b.tool(
            doc,
            "artefact_text_to_pdf",
            &serde_json::json!({
                "text": "Hello from Artefact real engine test.",
                "title": "From text",
                "path": text_pdf.to_string_lossy(),
            })
            .to_string(),
        );
        done(&mut *b, t).expect("artefact_text_to_pdf");
        let tx_id = b.add_path(&text_pdf).unwrap();
        assert!(wait(&mut *b, |b| ready(b.info(tx_id))).page_count() >= 1);

        // Scan Save (image -> PDF).
        let scan_jpg = docs.join("scan-page.jpg");
        let img = image::RgbImage::from_pixel(400, 560, image::Rgb([245, 245, 240]));
        img.save(&scan_jpg).unwrap();
        let scan_pdf = docs.join("scan.pdf");
        let t = b.tool(
            doc,
            "artefact_scan_save",
            &serde_json::json!({
                "paths": [scan_jpg.to_string_lossy()],
                "corners": [[0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0]],
                "mode": "original",
                "level": 0,
                "title": "Scan test",
                "path": scan_pdf.to_string_lossy(),
            })
            .to_string(),
        );
        done(&mut *b, t).expect("artefact_scan_save");
        let sc_id = b.add_path(&scan_pdf).unwrap();
        assert_eq!(wait(&mut *b, |b| ready(b.info(sc_id))).page_count(), 1);

        // OCR status check.
        let t = b.tool(doc, "ocr_status", "{}");
        let st = done(&mut *b, t).expect("ocr_status");
        eprintln!("ocr_status: {st}");

        drop(b);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn engine_edits_pdf_paragraphs() {
        let (root, dirs) = setup("edit");
        let docs = dirs.documents[0].clone();
        let mut b = backend(&dirs);
        let doc = find(&mut *b, "highlights-evince.pdf");
        let _ = wait(&mut *b, |b| ready(b.info(doc)));
        let path = docs.join("edit-me.pdf");
        let t = b.tool(
            doc,
            "artefact_text_to_pdf",
            &serde_json::json!({ "text": "First paragraph of text.", "title": "Edit", "path": path.to_string_lossy() })
                .to_string(),
        );
        done(&mut *b, t).expect("artefact_text_to_pdf");
        let id = b.add_path(&path).unwrap();
        let _ = wait(&mut *b, |b| ready(b.info(id)));
        let paras = wait(&mut *b, |b| ready(b.paragraphs(id, 0)));
        let p = paras.iter().find(|p| p.text.contains("First")).expect("the paragraph").clone();
        let edit = ParagraphEdit {
            text: Some("Edited paragraph".into()),
            size: Some(20.0),
            color: Some(0xff0000),
            bold: Some(true),
            ..Default::default()
        };
        let t = b.edit_paragraph(id, 0, p.index, &edit);
        done(&mut *b, t).expect("text_edit");
        let after = wait(&mut *b, |b| ready(b.paragraphs(id, 0)));
        let q = after.iter().find(|q| q.text.contains("Edited")).expect("the edited paragraph");
        assert!((q.size - 20.0).abs() < 0.6, "size {}", q.size);
        assert_eq!(q.color, 0xff0000);
        assert!(q.bold);
        drop(b);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn engine_edits_pdf_pictures_and_word_styles() {
        let (root, dirs) = setup("pictures");
        let docs = dirs.documents[0].clone();
        let mut b = backend(&dirs);
        let doc = find(&mut *b, "highlights-evince.pdf");
        let _ = wait(&mut *b, |b| ready(b.info(doc)));
        let path = docs.join("pics.pdf");
        let t = b.tool(
            doc,
            "artefact_text_to_pdf",
            &serde_json::json!({ "text": "one two three four", "title": "Pics", "path": path.to_string_lossy() }).to_string(),
        );
        done(&mut *b, t).expect("artefact_text_to_pdf");
        let id = b.add_path(&path).unwrap();
        let _ = wait(&mut *b, |b| ready(b.info(id)));
        // A picture goes on, moves, turns and is deleted.
        let png = docs.join("pic.png");
        image::RgbaImage::from_pixel(40, 20, image::Rgba([200, 30, 30, 255])).save(&png).unwrap();
        let args = serde_json::json!({ "page": 1, "path": png.to_string_lossy(), "rect": [100.0, 300.0, 200.0, 350.0] });
        let t = b.tool(id, "page_add_image", &args.to_string());
        done(&mut *b, t).expect("page_add_image");
        let list = wait(&mut *b, |b| ready(b.page_images(id, 0)));
        assert_eq!(list.len(), 1);
        let n = list[0].index;
        let args = serde_json::json!({ "page": 1, "image": n, "action": "move", "rect": [120.0, 320.0, 220.0, 370.0] });
        let t = b.tool(id, "image_edit", &args.to_string());
        done(&mut *b, t).expect("image_edit move");
        let list = wait(&mut *b, |b| ready(b.page_images(id, 0)));
        assert!((list[0].rect.x0 - 120.0).abs() < 1.0, "moved: {:?}", list[0].rect);
        let args = serde_json::json!({ "page": 1, "image": list[0].index, "action": "rotate", "quarters": 1 });
        let t = b.tool(id, "image_edit", &args.to_string());
        done(&mut *b, t).expect("image_edit rotate");
        let list = wait(&mut *b, |b| ready(b.page_images(id, 0)));
        assert!(list[0].rect.height() > list[0].rect.width(), "turned: {:?}", list[0].rect);
        let args = serde_json::json!({ "page": 1, "image": list[0].index, "action": "delete" });
        let t = b.tool(id, "image_edit", &args.to_string());
        done(&mut *b, t).expect("image_edit delete");
        let list = wait(&mut *b, |b| ready(b.page_images(id, 0)));
        assert!(list.is_empty());
        // Bold and underline on some words, underline on all.
        let paras = wait(&mut *b, |b| ready(b.paragraphs(id, 0)));
        let p = paras.iter().find(|p| p.text.contains("one two")).expect("the paragraph").clone();
        let edit = ParagraphEdit {
            text: Some(p.text.clone()),
            ranges: vec![StyleRange { start: 4, end: 7, bold: true, ..Default::default() }],
            ..Default::default()
        };
        let t = b.edit_paragraph(id, 0, p.index, &edit);
        done(&mut *b, t).expect("text_edit ranges");
        let after = wait(&mut *b, |b| ready(b.paragraphs(id, 0)));
        let q = after.iter().find(|q| q.text.contains("one two")).expect("the paragraph again");
        assert!(q.runs.iter().any(|r| r.bold && r.start <= 4 && r.end >= 7), "runs {:?}", q.runs);
        let t = b.edit_paragraph(id, 0, q.index, &ParagraphEdit { underline: Some(true), ..Default::default() });
        done(&mut *b, t).expect("text_edit underline");
        drop(b);
        let _ = std::fs::remove_dir_all(&root);
    }
}
