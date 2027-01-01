//! The folders a desktop's user added: Android keeps its own list (the system's
//! folder grants); here it is a file in the app's data, one folder a line, and
//! the documents stay where they are.

use std::path::{Path, PathBuf};

/// As Android's walk (`DocBridge`): how deep, how many, and which files.
const DEPTH: usize = 4;
const MOST: usize = 200;
const KINDS: [&str; 17] = [
    "pdf", "doc", "docx", "odt", "rtf", "ppt", "pptx", "xls", "xlsx", "ods", "csv", "txt", "md", "markdown", "jpg",
    "jpeg", "png",
];

fn list_file() -> PathBuf {
    crate::store::Store::desktop_dir().join("device-folders.txt")
}

fn listed(file: &Path) -> Vec<PathBuf> {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    text.lines().map(str::trim).filter(|l| !l.is_empty()).map(PathBuf::from).collect()
}

fn keep(file: &Path, folders: &[PathBuf]) {
    let text: String = folders.iter().map(|f| format!("{}\n", f.display())).collect();
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Err(e) = std::fs::write(file, text) {
        log::warn!("artefact: cannot keep the folder list: {e}");
    }
}

fn name(folder: &Path) -> String {
    folder.file_name().map_or_else(|| folder.display().to_string(), |n| n.to_string_lossy().into_owned())
}

pub fn add(folder: &Path) {
    let file = list_file();
    let mut all = listed(&file);
    if !all.iter().any(|f| f == folder) {
        all.push(folder.to_path_buf());
        keep(&file, &all);
    }
}

pub fn remove(folder: &str) {
    let file = list_file();
    let mut all = listed(&file);
    all.retain(|f| name(f) != folder);
    keep(&file, &all);
}

/// The documents of every added folder, a line `path TAB folder` each.
pub fn scan() -> String {
    let mut lines = String::new();
    for folder in listed(&list_file()) {
        let mut left = MOST;
        walk(&folder, &name(&folder), 0, &mut left, &mut lines);
    }
    lines
}

fn walk(dir: &Path, folder: &str, depth: usize, left: &mut usize, lines: &mut String) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if *left == 0 {
            return;
        }
        let path = entry.path();
        // Never through a link: it could lead back up.
        let Ok(kind) = entry.file_type() else { continue };
        if entry.file_name().to_string_lossy().starts_with(['.', '~']) {
            continue;
        }
        if kind.is_dir() && depth < DEPTH {
            walk(&path, folder, depth + 1, left, lines);
        } else if kind.is_file()
            && path.extension().is_some_and(|e| KINDS.iter().any(|k| e.eq_ignore_ascii_case(k)))
        {
            lines.push_str(&format!("{}\t{folder}\n", path.display()));
            *left -= 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_lists_its_documents_and_nothing_else() {
        let dir = std::env::temp_dir().join(format!("artefact-walk-{}", std::process::id()));
        let _ = std::fs::create_dir_all(dir.join("inner"));
        for f in ["a.PDF", "b.exe", ".hidden.pdf", "inner/c.docx"] {
            let _ = std::fs::write(dir.join(f), "x");
        }
        let (mut left, mut lines) = (MOST, String::new());
        walk(&dir, "docs", 0, &mut left, &mut lines);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(lines.lines().count(), 2, "{lines}");
        assert!(lines.lines().all(|l| l.ends_with("\tdocs")));
    }
}
