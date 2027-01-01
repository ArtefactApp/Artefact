//! Text outside a page's CropBox is not shown, so search and copy leave it out, but it is still in
//! the file and anyone can extract it. Find-and-redact must find it, and area redaction must remove
//! it, or a "redacted" file keeps the very words it was asked to remove.

use std::io::Read as _;
use std::sync::Arc;

use pdfcraft_automation::{Automation, Content};
use pdfcraft_render::{PageRenderer, RenderConfig, RenderRequest, RequestKind};
use serde_json::{Value, json};

/// One 400 × 400 page cropped to [50 60 350 340]: "Keep this line" inside the crop, "SECRET01" left
/// of it and "SECRET02" below it (each wholly outside), and "Public01" right of it.
fn pdf() -> Vec<u8> {
    let content = "BT /F1 12 Tf 100 200 Td (Keep this line) Tj ET \
                   BT /F1 8 Tf 2 200 Td (SECRET01) Tj ET \
                   BT /F1 12 Tf 100 20 Td (SECRET02) Tj ET \
                   BT /F1 8 Tf 355 200 Td (Public01) Tj ET";
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /CropBox [50 60 350 340] /Contents 4 0 R \
         /Resources << /Font << /F1 5 0 R >> >> >>"
            .to_owned(),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
    ];
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (i, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{object}\nendobj\n", i + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes());
    for o in offsets {
        out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objects.len() + 1).as_bytes());
    out
}

fn ok(a: &mut Automation, tool: &str, args: Value) -> Value {
    match a.call(tool, &args) {
        Ok(mut c) => match c.remove(0) {
            Content::Json(v) => v,
            other => panic!("{tool}: expected JSON, got {other:?}"),
        },
        Err(e) => panic!("{tool} {args}: {e}"),
    }
}

/// Every byte of `file` a reader could get at: the raw bytes, and each stream inflated (object
/// streams, content streams and the rest).
fn readable(file: &[u8]) -> Vec<u8> {
    let mut all = file.to_vec();
    let mut at = 0;
    while let Some(start) = find(file, b"stream", at) {
        let body = start + 6;
        let body = body + file[body..].iter().take_while(|b| matches!(b, b'\r' | b'\n')).count();
        let Some(end) = find(file, b"endstream", body) else { break };
        let mut inflated = Vec::new();
        if flate2::read::ZlibDecoder::new(&file[body..end]).read_to_end(&mut inflated).is_ok() {
            all.extend_from_slice(b"\n");
            all.extend_from_slice(&inflated);
        }
        at = end + 9;
    }
    all
}

fn find(hay: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    hay.get(from..)?.windows(needle.len()).position(|w| w == needle).map(|i| i + from)
}

fn contains(hay: &[u8], needle: &str) -> bool {
    find(hay, needle.as_bytes(), 0).is_some()
}

/// The page drawn at 2 pixels per point.
fn pixels(bytes: Vec<u8>) -> Vec<u32> {
    let page = PageRenderer::new(Arc::new(bytes), RenderConfig::default()).render(RenderRequest {
        page: 0,
        kind: RequestKind::Pixels,
        tile: None,
        scale: 2.0,
        tag: 0,
        preview: false,
    });
    assert!(page.error.is_none(), "{:?}", page.error);
    page.rgba.into_words()
}

fn workdir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("pdfcraft-redact-outside-crop-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("in.pdf"), pdf()).unwrap();
    dir
}

/// Search and copy keep leaving the cropped-away text out; find-and-redact finds and removes it, and
/// nothing a reader can get at in the saved file still holds it.
#[test]
fn find_and_redact_removes_text_outside_the_crop_box_that_search_does_not_show() {
    let dir = workdir("find");
    let mut a = Automation::new().with_root(&dir).unwrap();
    let doc = ok(&mut a, "doc_open", json!({ "path": "in.pdf" }))["doc"].clone();
    // Search and copy: only what the crop box shows.
    let shown = ok(&mut a, "text_extract", json!({ "doc": doc }))["pages"][0]["text"].as_str().unwrap().to_owned();
    assert!(shown.contains("Keep this line") && !shown.contains("SECRET") && !shown.contains("Public01"), "{shown:?}");
    assert_eq!(ok(&mut a, "text_find", json!({ "doc": doc, "query": "SECRET" }))["count"], 0, "search shows only the crop box");
    // Find-and-redact: both words, though neither is shown.
    assert_eq!(ok(&mut a, "redact_mark", json!({ "doc": doc, "find": "SECRET" }))["marked"], 2);
    ok(&mut a, "redact_apply", json!({ "doc": doc }));
    ok(&mut a, "doc_save", json!({ "doc": doc, "path": "out.pdf" }));
    let saved = std::fs::read(dir.join("out.pdf")).unwrap();
    let all = readable(&saved);
    for gone in ["SECRET", "ECRET0", "SECRET01", "SECRET02"] {
        assert!(!contains(&all, gone), "{gone} is still in the saved file");
    }
    // What was not targeted stays: the shown line, and the other text outside the crop box.
    assert!(contains(&all, "Keep this line") && contains(&all, "Public01"), "untargeted text stays");
    // The page looks exactly as before: the marks lay outside what it shows.
    assert!(pixels(pdf()) == pixels(saved.clone()), "the visible page changed");
    let reopened = ok(&mut a, "doc_open", json!({ "path": "out.pdf" }))["doc"].clone();
    let shown = ok(&mut a, "text_extract", json!({ "doc": reopened }))["pages"][0]["text"].as_str().unwrap().to_owned();
    assert!(shown.contains("Keep this line"), "{shown:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// An area mark over text outside the crop box removes it too, and the renderer's check after
/// applying reads that text (it would refuse the apply if any were still under the mark).
#[test]
fn area_redaction_removes_text_outside_the_crop_box() {
    let dir = workdir("area");
    let mut a = Automation::new().with_root(&dir).unwrap();
    let doc = ok(&mut a, "doc_open", json!({ "path": "in.pdf" }))["doc"].clone();
    // View space starts at the crop box's top-left corner (50, 340): SECRET02 at user (100, 20) lies
    // at view (50, 320) and below; SECRET01 at user (2, 200) at view (-48, 140).
    ok(&mut a, "redact_mark", json!({ "doc": doc, "page": 1, "rect": [40, 310, 140, 335] }));
    ok(&mut a, "redact_mark", json!({ "doc": doc, "page": 1, "rect": [-49, 130, -5, 145] }));
    ok(&mut a, "redact_apply", json!({ "doc": doc }));
    ok(&mut a, "doc_save", json!({ "doc": doc, "path": "out.pdf" }));
    let saved = std::fs::read(dir.join("out.pdf")).unwrap();
    let all = readable(&saved);
    assert!(!contains(&all, "SECRET"), "the text under the marks is gone");
    assert!(contains(&all, "Keep this line") && contains(&all, "Public01"), "untargeted text stays");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The renderer's text for redaction holds the glyphs outside the crop box; the text search and
/// copy use does not.
#[test]
fn uncropped_text_holds_what_the_crop_box_hides() {
    let mut r = PageRenderer::new(Arc::new(pdf()), RenderConfig::default());
    let all = r.uncropped_text(0).unwrap().plain_text();
    assert!(all.contains("SECRET01") && all.contains("SECRET02") && all.contains("Public01") && all.contains("Keep this line"), "{all:?}");
    let shown =
        r.render(RenderRequest { page: 0, kind: RequestKind::Text, tile: None, scale: 1.0, tag: 0, preview: false }).text.unwrap().plain_text();
    assert!(!shown.contains("SECRET") && shown.contains("Keep this line"), "{shown:?}");
}
