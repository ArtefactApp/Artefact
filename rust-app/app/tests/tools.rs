//! What the tool screens ask of the real engine: split, export to text,
//! Markdown to PDF, several files into one.
#![cfg(feature = "engine")]

use std::path::Path;
use std::time::{Duration, Instant};

use artefact_app::backend::*;

fn wait<T>(b: &mut dyn Backend, mut f: impl FnMut(&mut dyn Backend) -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        b.poll();
        if let Some(v) = f(b) {
            return v;
        }
        assert!(start.elapsed() < Duration::from_secs(60), "the backend took too long");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn done(b: &mut dyn Backend, t: Ticket) -> std::result::Result<String, BackendError> {
    wait(b, |b| b.take_done(t))
}

fn pages(b: &mut dyn Backend, path: &Path) -> u32 {
    let id = b.add_path(path).unwrap();
    wait(b, |b| match b.info(id) {
        Fetch::Ready(i) => Some(i.page_count()),
        Fetch::Pending => None,
        Fetch::Failed(e) => panic!("{e}"),
    })
}

#[test]
fn tool_screens_on_the_engine() {
    let root = std::env::temp_dir().join(format!("artefact-tools-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let docs = root.join("docs");
    std::fs::create_dir_all(&docs).unwrap();
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../engine/mobile/tests/data/highlights-evince.pdf");
    let pdf = docs.join("sample.pdf");
    std::fs::copy(source, &pdf).unwrap();
    let dirs = AppDirs { state: root.join("state"), documents: vec![docs.clone()] };
    let mut b: Box<dyn Backend> = Box::new(EngineBackend::new(EngineSource::new(Library::open(&dirs)), 2));
    let doc = b.add_path(&pdf).unwrap();

    // Text to PDF, Markdown set as such.
    let typed = docs.join("typed.pdf");
    let args = serde_json::json!({ "text": "# Title\n\nSome **bold** words.", "title": "Typed", "path": typed.to_string_lossy() });
    let t = b.tool(doc, "artefact_text_to_pdf", &args.to_string());
    done(&mut *b, t).expect("text to PDF");
    assert_eq!(pages(&mut *b, &typed), 1);

    // Export to plain text: the words, without the Markdown marks.
    let id = b.add_path(&typed).unwrap();
    let txt = docs.join("typed.txt");
    let t = b.export(id, "txt", &txt);
    done(&mut *b, t).expect("export txt");
    let words = std::fs::read_to_string(&txt).unwrap();
    assert!(words.contains("Title") && words.contains("bold") && !words.contains("**"), "{words:?}");

    // Several files into one (Create PDF, Combine with a picture among them).
    let png = docs.join("pic.png");
    image::RgbImage::from_pixel(40, 40, image::Rgb([9, 9, 9])).save(&png).unwrap();
    let joined = docs.join("joined.pdf");
    let args = serde_json::json!({
        "paths": [typed.to_string_lossy(), png.to_string_lossy()],
        "out": joined.to_string_lossy(),
        "mode": "combine",
    });
    let t = b.tool(doc, "doc_create_multiple", &args.to_string());
    done(&mut *b, t).expect("create multiple");
    assert_eq!(pages(&mut *b, &joined), 2);

    // Split into single pages.
    let id = b.add_path(&joined).unwrap();
    let out = docs.join("parts");
    let args = serde_json::json!({ "out_dir": out.to_string_lossy(), "every": 1 });
    let t = b.tool(id, "doc_split", &args.to_string());
    let raw = done(&mut *b, t).expect("split");
    let v: serde_json::Value = serde_json::from_str(&raw).unwrap();
    let parts = v["files"].as_array().unwrap();
    assert_eq!(parts.len(), 2);
    assert!(parts.iter().all(|p| Path::new(p["path"].as_str().unwrap()).is_file()));

    drop(b);
    let _ = std::fs::remove_dir_all(&root);
}
