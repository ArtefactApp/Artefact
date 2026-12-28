//! A whole-page redaction removes everything the page holds, not only what its crop box shows:
//! text outside the crop box or beyond the media box, annotations, the thumbnail, private data,
//! tags, form values and drawings only this page uses. Other pages and what they share stay.
//! A partial redaction takes the thumbnail, and the fill patterns it leaves unused.

use std::io::Read as _;

use pdfcraft_automation::{Automation, Content};
use serde_json::{Value, json};

fn stream(dict: &str, data: &str) -> String {
    format!("<< {dict} /Length {} >>\nstream\n{data}\nendstream", data.len())
}

fn form(text: &str) -> String {
    stream(
        "/Type /XObject /Subtype /Form /BBox [0 0 400 400] /Resources << /Font << /F1 5 0 R >> >>",
        &format!("BT /F1 12 Tf 100 250 Td ({text}) Tj ET"),
    )
}

/// A tiling pattern that writes `text`.
fn pattern(text: &str) -> String {
    stream(
        "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 50 20] /XStep 50 /YStep 20 /Resources << /Font << /F1 5 0 R >> >>",
        &format!("BT /F1 8 Tf 1 1 Td ({text}) Tj ET"),
    )
}

/// Two pages sharing one resource dictionary. Page 1 is 400 × 400 cropped to [50 60 350 340] and
/// holds "SECRET" words everywhere a page can; page 2 holds only "PUBLIC" words.
fn pdf() -> Vec<u8> {
    let first = "BT /F1 12 Tf 100 200 Td (SECRETSHOWN) Tj ET \
                 BT /F1 8 Tf 2 200 Td (SECRETLEFT) Tj ET \
                 BT /F1 12 Tf 100 20 Td (SECRETBELOW) Tj ET \
                 BT /F1 12 Tf 900 900 Td (SECRETBEYOND) Tj ET \
                 /P << /MCID 0 >> BDC BT /F1 12 Tf -500 -500 Td (SECRETTAGGED) Tj ET EMC \
                 q /Fm1 Do Q                  q /Pattern cs /P1 scn 100 180 50 20 re f Q                  q /G1 gs 100 100 50 20 re f Q                  q /Pattern cs /P3 scn 100 150 50 20 re f Q";
    let second = "BT /F1 12 Tf 100 200 Td (PUBLICTEXT) Tj ET q /Fm2 Do Q q /Pattern cs /P2 scn 100 180 50 20 re f Q q /Pattern cs /P3 scn 100 150 50 20 re f Q";
    let objects = [
        // 1
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [13 0 R] >> /StructTreeRoot 14 0 R /MarkInfo << /Marked true >> >>".to_owned(),
        // 2
        "<< /Type /Pages /Kids [3 0 R 7 0 R] /Count 2 /MediaBox [0 0 400 400] >>".to_owned(),
        // 3
        "<< /Type /Page /Parent 2 0 R /CropBox [50 60 350 340] /Contents 4 0 R /Resources 6 0 R \
         /Annots [11 0 R 12 0 R 13 0 R] /Thumb 16 0 R /PieceInfo << /App << /Private (SECRETPIECE) >> >> /StructParents 0 >>"
            .to_owned(),
        // 4
        stream("", first),
        // 5
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        // 6
        "<< /Font << /F1 5 0 R >> /XObject << /Fm1 9 0 R /Fm2 10 0 R >> /Pattern << /P1 17 0 R /P2 18 0 R /P3 22 0 R >> /ExtGState << /G1 19 0 R >> >>"
            .to_owned(),
        // 7
        "<< /Type /Page /Parent 2 0 R /Contents 8 0 R /Resources 6 0 R >>".to_owned(),
        // 8
        stream("", second),
        // 9
        form("SECRETFORM"),
        // 10
        form("PUBLICFORM"),
        // 11: a comment wholly outside the crop box.
        "<< /Type /Annot /Subtype /Text /Rect [0 0 20 20] /Contents (SECRETNOTE) >>".to_owned(),
        // 12: a link beyond the media box.
        "<< /Type /Annot /Subtype /Link /Rect [900 900 950 950] /A << /S /URI /URI (https://example.com/SECRETLINK) >> >>".to_owned(),
        // 13: a form field outside the crop box.
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /V (SECRETFIELD) /Rect [0 370 40 390] /P 3 0 R >>".to_owned(),
        // 14
        "<< /Type /StructTreeRoot /K [15 0 R] >>".to_owned(),
        // 15
        "<< /Type /StructElem /S /P /P 14 0 R /Pg 3 0 R /K 0 /Alt (SECRETALT) /ActualText (SECRETACTUAL) /T (SECRETTITLE) >>".to_owned(),
        // 16
        stream("/Width 1 /Height 1 /ColorSpace /DeviceGray /BitsPerComponent 8", "SECRETTHUMB"),
        // 17, 18
        stream(
            "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 50 20] /XStep 50 /YStep 20              /Resources << /Font << /F1 5 0 R >> /XObject << /In 21 0 R >> /Pattern << /Again 17 0 R >> >>",
            "BT /F1 8 Tf 1 1 Td (SECRETPATTERN) Tj ET /In Do",
        ),
        pattern("PUBLICPATTERN"),
        // 19: a soft mask drawn by a form.
        "<< /Type /ExtGState /SMask << /S /Luminosity /G 20 0 R >> >>".to_owned(),
        // 20
        stream(
            "/Type /XObject /Subtype /Form /BBox [0 0 400 400] /Group << /S /Transparency /CS /DeviceGray >> /Resources << /Font << /F1 5 0 R >> >>",
            "BT /F1 12 Tf 100 100 Td (SECRETMASK) Tj ET",
        ),
        // 21: drawn by pattern 17.
        form("SECRETNESTED"),
        // 22: painted by both pages.
        pattern("PUBLICSHARED"),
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

fn find(hay: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    hay.get(from..)?.windows(needle.len()).position(|w| w == needle).map(|i| i + from)
}

/// The raw bytes of `file` and each of its streams inflated.
fn readable(file: &[u8]) -> Vec<u8> {
    let mut all = file.to_vec();
    let mut at = 0;
    while let Some(start) = find(file, b"stream", at) {
        let body = start + 6;
        let body = body + file[body..].iter().take_while(|b| matches!(b, b'\r' | b'\n')).count();
        let Some(end) = find(file, b"endstream", body) else { break };
        let mut inflated = Vec::new();
        if flate2::read::ZlibDecoder::new(&file[body..end]).read_to_end(&mut inflated).is_ok() {
            all.push(b'\n');
            all.extend_from_slice(&inflated);
        }
        at = end + 9;
    }
    all
}

/// Every "SECRET" word the file holds, by what follows "SECRET".
const ALL: [&str; 17] = [
    "SHOWN", "LEFT", "BELOW", "BEYOND", "TAGGED", "FORM", "NOTE", "LINK", "FIELD", "ALT", "ACTUAL", "TITLE", "PIECE", "THUMB", "PATTERN", "MASK",
    "NESTED",
];

/// Mark page 1 with `mark`, apply, save, and check what is left in the file.
fn redact_first_page(name: &str, mark: Value, gone: &[&str]) {
    let dir = std::env::temp_dir().join(format!("pdfcraft-redact-whole-page-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("in.pdf"), pdf()).unwrap();
    let mut a = Automation::new().with_root(&dir).unwrap();
    let doc = ok(&mut a, "doc_open", json!({ "path": "in.pdf" }))["doc"].clone();
    let mut args = mark;
    args["doc"] = doc.clone();
    ok(&mut a, "redact_mark", args);
    ok(&mut a, "redact_apply", json!({ "doc": doc }));
    ok(&mut a, "doc_save", json!({ "doc": doc, "path": "out.pdf" }));
    let all = readable(&std::fs::read(dir.join("out.pdf")).unwrap());
    let left: Vec<String> = gone.iter().map(|w| format!("SECRET{w}")).filter(|w| find(&all, w.as_bytes(), 0).is_some()).collect();
    assert!(left.is_empty(), "still in the saved file: {left:?}");
    for kept in ["PUBLICTEXT", "PUBLICFORM", "PUBLICPATTERN", "PUBLICSHARED"] {
        assert!(find(&all, kept.as_bytes(), 0).is_some(), "{kept} of the other page is gone");
    }
    // Only page 2 still writes it: page 1 has a copy without text, or nothing.
    let shared = all.windows(12).filter(|w| *w == b"PUBLICSHARED").count();
    assert_eq!(shared, 1, "PUBLICSHARED");
    let reopened = ok(&mut a, "doc_open", json!({ "path": "out.pdf" }))["doc"].clone();
    let text = ok(&mut a, "text_extract", json!({ "doc": reopened, "pages": [2] }))["pages"][0]["text"].as_str().unwrap().to_owned();
    assert!(text.contains("PUBLICTEXT") && text.contains("PUBLICFORM"), "{text:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn whole_page_redaction_removes_everything_the_page_holds() {
    redact_first_page("whole", json!({ "whole_pages": true, "pages": [1] }), &ALL);
}

/// An area mark drawn over all the page shows is a whole-page redaction too.
#[test]
fn a_mark_over_all_the_page_shows_removes_everything_it_holds() {
    redact_first_page("rect", json!({ "page": 1, "rect": [0, 0, 300, 280] }), &ALL);
}

/// An area mark over part of the page: the thumbnail pictures what was under it, and the pattern
/// and the soft mask over removed paths are no longer drawn.
#[test]
fn a_partial_redaction_removes_the_thumbnail_and_the_patterns_it_leaves_unused() {
    redact_first_page("part", json!({ "page": 1, "rect": [40, 110, 210, 250] }), &["SHOWN", "THUMB", "PATTERN", "MASK"]);
}

/// A mark over part of shapes filled with a pattern and drawn through a soft mask: they stay
/// painted, but neither keeps text of its own.
#[test]
fn a_pattern_or_soft_mask_still_painted_on_a_marked_page_keeps_no_text() {
    redact_first_page("painted", json!({ "page": 1, "rect": [40, 140, 30, 100] }), &["THUMB", "PATTERN", "MASK", "NESTED"]);
}
