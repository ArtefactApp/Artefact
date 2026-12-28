//! File kinds, and listing the documents On this Mac.
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Kind { All, Pdf, Word, Slides, Sheets, Text, Images, Maps }

impl Kind {
    pub const ALL: [Kind; 8] = [Kind::All, Kind::Pdf, Kind::Word, Kind::Slides, Kind::Sheets, Kind::Text, Kind::Images, Kind::Maps];
    pub fn short(self) -> &'static str {
        match self { Kind::All => "All", Kind::Pdf => "PDFs", Kind::Word => "Docs", Kind::Slides => "Slides", Kind::Sheets => "Sheets", Kind::Text => "Text", Kind::Images => "Photos", Kind::Maps => "Maps" }
    }
    pub fn label(self) -> &'static str {
        match self { Kind::All => "All files", Kind::Pdf => "PDFs", Kind::Word => "Word documents", Kind::Slides => "Presentations", Kind::Sheets => "Spreadsheets", Kind::Text => "Text files", Kind::Images => "Photos", Kind::Maps => "Mind maps" }
    }
    pub fn icon(self) -> &'static str {
        match self { Kind::All => "file", Kind::Pdf => "file-text", Kind::Word => "file-pen-line", Kind::Slides => "presentation", Kind::Sheets => "sheet", Kind::Text => "type", Kind::Images => "images", Kind::Maps => "layout-grid" }
    }
}

const WORD: &[&str] = &["docx", "docm", "dotx", "dotm", "doc", "dot", "odt", "ott", "rtf"];
const SLIDES: &[&str] = &["pptx", "pptm", "ppsx", "ppsm", "potx", "potm", "ppt", "pps", "pot"];
const SHEETS: &[&str] = &["xlsx", "xlsm", "xltx", "xltm", "xlsb", "xls", "xlt", "ods", "csv", "tsv"];
const TEXT: &[&str] = &["txt", "md", "markdown"];
const IMAGES: &[&str] = &["jpg", "jpeg", "png"];
const MAPS: &[&str] = &["opml", "excalidraw"];

pub fn ext(name: &str) -> String {
    Path::new(name).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}
pub fn kind_of(name: &str) -> Kind {
    let e = ext(name);
    let e = e.as_str();
    if WORD.contains(&e) { Kind::Word } else if SLIDES.contains(&e) { Kind::Slides } else if SHEETS.contains(&e) { Kind::Sheets } else if TEXT.contains(&e) { Kind::Text } else if IMAGES.contains(&e) { Kind::Images } else if MAPS.contains(&e) { Kind::Maps } else { Kind::Pdf }
}
/// The kinds "All files" shows: documents. Text files and pictures have their own places.
pub fn is_document(k: Kind) -> bool { matches!(k, Kind::Pdf | Kind::Word | Kind::Slides | Kind::Sheets) }

pub fn is_openable(name: &str) -> bool {
    let e = ext(name);
    let e = e.as_str();
    e == "pdf" || WORD.contains(&e) || SLIDES.contains(&e) || SHEETS.contains(&e) || TEXT.contains(&e) || IMAGES.contains(&e)
}
/// What the engine reads as pages (the rest open as notes or pictures).
pub fn engine_reads(name: &str) -> bool {
    matches!(kind_of(name), Kind::Pdf | Kind::Word | Kind::Slides | Kind::Sheets)
}
pub const PICK_EXTS: &[&str] = &["pdf", "docx", "doc", "odt", "rtf", "pptx", "ppt", "xlsx", "xls", "xlsb", "ods", "csv", "txt", "md", "png", "jpg", "jpeg"];

#[derive(Clone, Debug)]
pub struct Entry {
    pub path: String,
    pub size: u64,
    pub modified: i64,
}

impl Entry {
    /// The file name (a slice of the path: no second string kept per file).
    pub fn name(&self) -> &str { self.path.rsplit('/').next().unwrap_or("") }
    /// The name of the folder it is in.
    pub fn folder(&self) -> &str { self.path.rsplit('/').nth(1).unwrap_or("") }
    pub fn from_path(p: &Path) -> Option<Entry> {
        let md = std::fs::metadata(p).ok()?;
        let modified = md.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as i64;
        Some(Entry {
            path: p.to_string_lossy().into_owned(),
            size: md.len(),
            modified,
        })
    }
}

const MAX_ENTRIES: usize = 20_000;
const MAX_DEPTH: usize = 6;

/// Every openable document under `roots` (hidden folders, app bundles and libraries skipped), newest first.
pub fn scan(roots: &[String]) -> Vec<Entry> {
    let mut out = Vec::new();
    let mut looked = 0usize;
    let mut queue: std::collections::VecDeque<(PathBuf, usize)> = roots.iter().map(|r| (PathBuf::from(r), 0)).collect();
    while let Some((dir, depth)) = queue.pop_front() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            looked += 1;
            if looked > MAX_ENTRIES { break; }
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') { continue; }
            let p = e.path();
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                let skip = name.ends_with(".app") || name == "Library" || name == "node_modules" || name == "target";
                if !skip && depth + 1 <= MAX_DEPTH { queue.push_back((p, depth + 1)); }
            } else if is_openable(&name) {
                if let Some(en) = Entry::from_path(&p) { out.push(en); }
            }
        }
    }
    out.sort_by(|a, b| b.modified.cmp(&a.modified));
    out
}

const SPOTLIGHT_EXTS: &[&str] = &["pdf", "docx", "doc", "odt", "rtf", "pptx", "ppt", "xlsx", "xls", "xlsb", "ods", "csv", "txt", "md", "png", "jpg", "jpeg"];

/// Every openable document in the user's home folder (and iCloud Drive), found through Spotlight:
/// the whole Mac without walking it. Hidden folders, app bundles, caches and developer folders are left out.
pub fn scan_spotlight() -> Vec<Entry> {
    let home = std::env::var("HOME").unwrap_or_default();
    let q = SPOTLIGHT_EXTS.iter().map(|e| format!("kMDItemFSName == '*.{e}'c")).collect::<Vec<_>>().join(" || ");
    let Ok(out) = std::process::Command::new("mdfind").args(["-onlyin", &home, &q]).output() else { return vec![] };
    let mut v: Vec<Entry> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter(|p| {
            let rel = p.strip_prefix(&home).unwrap_or(p);
            let in_lib = rel.starts_with("/Library/") && !rel.starts_with("/Library/Mobile Documents/");
            !in_lib
                && !rel.split('/').any(|c| c.starts_with('.') || c.ends_with(".app") || c.ends_with(".photoslibrary") || c == "node_modules" || c == "target" || c == "site-packages" || c == ".git")
                && !rel.contains("/Applications/")
        })
        .filter_map(|p| Entry::from_path(Path::new(p)))
        // small pictures are icons and assets, not photos the user keeps
        .filter(|e| kind_of(e.name()) != Kind::Images || e.size >= 60_000)
        .collect();
    v.sort_by(|a, b| b.modified.cmp(&a.modified));
    // each kind keeps its own share, so thousands of pictures never push the documents out
    let mut per: std::collections::HashMap<Kind, usize> = Default::default();
    v.retain(|e| {
        let n = per.entry(kind_of(e.name())).or_default();
        *n += 1;
        *n <= if matches!(kind_of(e.name()), Kind::Images | Kind::Text) { 4000 } else { 10_000 }
    });
    v
}

/// Documents, Downloads and Desktop: what "Allow access" adds (macOS asks once per folder).
pub fn standard_folders() -> Vec<String> {
    let home = std::env::var("HOME").unwrap_or_default();
    ["Documents", "Downloads", "Desktop"].iter().map(|f| format!("{home}/{f}")).filter(|p| Path::new(p).is_dir()).collect()
}
