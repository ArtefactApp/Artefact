//! Runs every tool the Mac app offers against real files, with the same JSON the UI sends.
use serde_json::{json, Value};
use std::path::PathBuf;

fn main() {
    let dir = PathBuf::from(std::env::args().nth(1).expect("work dir"));
    let sample = dir.join("work.pdf");
    std::fs::copy(dir.join("sample.pdf"), &sample).unwrap();
    let s = artefact::MobileSession::new();
    let fails = std::cell::Cell::new(0);
    let run = |name: &str, tool: &str, args: Value| -> Option<Value> {
        match s.execute(tool.into(), args.to_string()) {
            Ok(r) => { println!("PASS {name}"); serde_json::from_str(&r).ok() }
            Err(e) => { println!("FAIL {name}: {e}"); fails.set(fails.get() + 1); None }
        }
    };
    let d = s.open(sample.to_string_lossy().into(), None).expect("open");
    let id = d.id;
    println!("opened {} pages={} kind={:?}", d.name, d.pages.len(), d.kind);
    // text layer, selection, search
    let n = s.glyph_count(id, 0).unwrap_or(0);
    println!("{} glyphs", n);
    let g = s.nearest_glyph(id, 0, 90.0, 120.0).ok().flatten();
    println!("nearest glyph {:?}", g);
    let range = artefact::TextRange { page: 0, start: 0, end: 12 };
    let rects = s.text_rects(id, range.clone()).unwrap_or_default();
    println!("sel text {:?} rects {:?}", s.text_of(id, range).unwrap_or_default(), rects);
    let hits = s.find_in_page(id, 0, "sample".into(), false, false).map(|h| h.len()).unwrap_or(0);
    println!("find 'sample' -> {hits} hits");
    let quads: Vec<Vec<f32>> = rects.chunks(4).map(|r| vec![r[0], r[1], r[2], r[1], r[0], r[3], r[2], r[3]]).collect();
    run("highlight", "comment_add", json!({"doc": id, "page": 1, "type": "highlight", "quads": quads, "color": "#FFEB3B", "opacity": 0.4, "author": null}));
    run("underline", "comment_add", json!({"doc": id, "page": 1, "type": "underline", "quads": quads, "color": "#FF5B4F", "opacity": 1.0, "author": "Tester"}));
    run("strikeout", "comment_add", json!({"doc": id, "page": 1, "type": "strikeout", "quads": quads, "color": "#0A84FF", "opacity": 1.0, "author": null}));
    run("note", "comment_add", json!({"doc": id, "page": 1, "type": "note", "at": [100.0, 300.0], "contents": "hello", "author": null, "color": "#FFEB3B"}));
    run("ink", "comment_add", json!({"doc": id, "page": 1, "type": "ink", "strokes": [[[100.0,400.0],[150.0,420.0],[200.0,400.0]]], "color": "#FF4F8B", "width": 2.0, "author": null}));
    run("fill text", "fill_sign_add", json!({"doc": id, "page": 1, "type": "text", "at": [100.0, 500.0], "text": "Typed", "font_size": 14, "author": null}));
    run("fill date", "fill_sign_add", json!({"doc": id, "page": 1, "type": "date", "at": [200.0, 500.0], "author": null}));
    run("fill check", "fill_sign_add", json!({"doc": id, "page": 1, "type": "check", "at": [300.0, 500.0], "author": null}));
    run("fill cross", "fill_sign_add", json!({"doc": id, "page": 1, "type": "cross", "at": [350.0, 500.0], "author": null}));
    // signature: make a png
    {
        let sig = dir.join("sig.png");
        let f = std::fs::File::create(&sig).unwrap();
        let mut e = png::Encoder::new(std::io::BufWriter::new(f), 460, 180);
        e.set_color(png::ColorType::Rgba); e.set_depth(png::BitDepth::Eight);
        let mut w = e.write_header().unwrap();
        let px: Vec<u8> = (0..460*180).flat_map(|i| if (i / 460 + i % 460) % 31 < 3 { [0, 0, 60, 255] } else { [0, 0, 0, 0] }).collect();
        w.write_image_data(&px).unwrap();
        drop(w);
        run("fill signature", "fill_sign_add", json!({"doc": id, "page": 1, "type": "signature", "at": [150.0, 600.0], "path": sig.to_string_lossy(), "author": null}));
    }
    // text edit
    let paras = run("text_paragraphs", "text_paragraphs", json!({"doc": id, "page": 1}));
    if let Some(p) = paras.as_ref().and_then(|v| v.get("paragraphs")).and_then(|v| v.as_array()).and_then(|a| a.iter().find(|p| p.get("text").and_then(|t| t.as_str()).map(|t| t.contains("quick")).unwrap_or(false))) {
        let num = p["paragraph"].as_u64().unwrap();
        let text = p.get("edit_text").or(p.get("text")).and_then(|t| t.as_str()).unwrap().replace("quick", "SLOW");
        run("text_edit", "text_edit", json!({"doc": id, "page": 1, "paragraph": num, "text": text}));
    } else { println!("FAIL no paragraph found: {}", paras.map(|v| v.to_string().chars().take(600).collect::<String>()).unwrap_or_default()); fails.set(fails.get() + 1); }
    run("undo", "edit_undo", json!({"doc": id}));
    run("redo", "edit_redo", json!({"doc": id}));
    // pages
    run("insert blank", "page_insert_blank", json!({"doc": id, "at": 2}));
    run("insert blank 2", "page_insert_blank", json!({"doc": id, "at": 3}));
    run("rotate", "page_rotate", json!({"doc": id, "degrees": 90, "pages": [2]}));
    run("page_move", "page_move", json!({"doc": id, "pages": [3], "to": 1}));
    run("page_delete", "page_delete", json!({"doc": id, "pages": [3]}));
    run("page_extract", "page_extract", json!({"doc": id, "pages": [1], "out": dir.join("extract.pdf").to_string_lossy()}));
    run("crop", "page_set_box", json!({"doc": id, "box": "crop", "margins": [18.0, 18.0, 18.0, 18.0]}));
    run("watermark", "doc_watermark", json!({"doc": id, "text": "DRAFT", "opacity": 0.35, "font_size": 64}));
    run("save", "doc_save", json!({"doc": id}));
    run("compress", "doc_reduce", json!({"doc": id, "path": dir.join("small.pdf").to_string_lossy()}));
    for ext in ["docx", "xlsx", "pptx", "html", "rtf"] {
        run(&format!("export {ext}"), "doc_export_office", json!({"doc": id, "path": dir.join(format!("out.{ext}")).to_string_lossy()}));
    }
    run("ocr", "ocr_recognize", json!({"doc": id}));
    let sp = dir.join("split"); std::fs::create_dir_all(&sp).unwrap();
    run("split", "doc_split", json!({"doc": id, "out_dir": sp.to_string_lossy(), "every": 1}));
    run("protect", "doc_protect", json!({"doc": id, "open_password": "secret123", "compatibility": "aes-256"}));
    run("save protected", "doc_save", json!({"doc": id, "path": dir.join("protected.pdf").to_string_lossy(), "full": true}));
    run("undo protect", "edit_undo", json!({"doc": id}));
    run("save copy", "doc_save", json!({"doc": id, "path": dir.join("copy.pdf").to_string_lossy(), "full": true}));
    // render after everything
    match s.render_page(id, 0, 1.0, None) { Ok(i) => println!("PASS render {}x{}", i.width, i.height), Err(e) => { println!("FAIL render {e}"); fails.set(fails.get() + 1) } }
    let again = s.document(id).unwrap();
    println!("final pages={} dirty={}", again.pages.len(), again.dirty);
    // reopen protected
    match s.open(dir.join("protected.pdf").to_string_lossy().into(), None) { Err(artefact::MobileError::NeedsPassword) => println!("PASS protected needs password"), other => { println!("FAIL protected open: {:?}", other.map(|d| d.pages.len())); fails.set(fails.get() + 1) } }
    match s.open(dir.join("protected.pdf").to_string_lossy().into(), Some("secret123".into())) { Ok(d) => println!("PASS protected opens with password ({} pages)", d.pages.len()), Err(e) => { println!("FAIL protected pw: {e}"); fails.set(fails.get() + 1) } }
    // combine
    run("combine", "doc_combine", json!({"paths": [dir.join("sample.pdf").to_string_lossy(), dir.join("extract.pdf").to_string_lossy(), dir.join("out.docx").to_string_lossy()], "out": dir.join("combined.pdf").to_string_lossy()}));
    run("create from one image", "doc_create_multiple", json!({"paths": [dir.join("sig.png").to_string_lossy()], "mode": "combine", "out": dir.join("fromimg.pdf").to_string_lossy()}));
    run("create from txt+pdf", "doc_create_multiple", json!({"paths": [dir.join("lorem.txt").to_string_lossy(), dir.join("sample.pdf").to_string_lossy()], "mode": "combine", "out": dir.join("mixed.pdf").to_string_lossy()}));
    run("combine xlsx+pdf", "doc_combine", json!({"paths": [dir.join("out.xlsx").to_string_lossy(), dir.join("sample.pdf").to_string_lossy()], "out": dir.join("combined2.pdf").to_string_lossy()}));
    // office
    for f in ["out.docx", "out.pptx", "sample.csv", "out.xlsx"] {
        match s.open(dir.join(f).to_string_lossy().into(), None) { Ok(d) => println!("PASS open {f}: kind={:?} pages={}", d.kind, d.pages.len()), Err(e) => { println!("FAIL open {f}: {e}"); fails.set(fails.get() + 1) } }
    }
    println!("{} failures", fails.get());
}
