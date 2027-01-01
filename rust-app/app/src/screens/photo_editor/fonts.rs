//! The user's own fonts for text on a picture (Kotlin's `LabelFonts`): a
//! `.ttf` or `.otf` is copied into `label_fonts/` of the app's folder, keeps
//! the order it was added in, and follows the four built-in faces in the
//! font list. A file that is not a usable font is not kept.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use cosmic_text::fontdb;
use rust_glass::prelude::*;

/// The built-in faces of `marks::label_style`.
pub const BUILTIN: u8 = 4;
/// Not bigger than this to be a font (Kotlin: 64 MB).
const MAX_BYTES: u64 = 64 << 20;

struct Custom {
    shown: String,
    family: &'static str,
    path: PathBuf,
}

static LIST: Mutex<Vec<Custom>> = Mutex::new(Vec::new());
static READY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn list() -> std::sync::MutexGuard<'static, Vec<Custom>> {
    LIST.lock().unwrap_or_else(|e| e.into_inner())
}

fn dir(data_dir: &Path) -> PathBuf {
    data_dir.join("label_fonts")
}

/// The family name of a font file's bytes, or `None` when it is no font.
fn family_of(bytes: &[u8]) -> Option<String> {
    let mut db = fontdb::Database::new();
    db.load_font_data(bytes.to_vec());
    db.faces().next().and_then(|f| f.families.first().map(|n| n.0.clone()))
}

/// The name in the list: the file's, after the time it was added.
fn shown(file: &Path) -> String {
    let name = file.file_name().and_then(|n| n.to_str()).unwrap_or(crate::i18n::tr("edit_font"));
    let name = name.split_once('_').map_or(name, |(_, n)| n);
    name.rsplit_once('.').map_or(name, |(n, _)| n).to_string()
}

fn put(ctx: &mut Context, path: PathBuf) -> bool {
    let Ok(bytes) = std::fs::read(&path) else { return false };
    let Some(family) = family_of(&bytes) else { return false };
    ctx.text.add_font(bytes);
    // A family name lives as long as the app; fonts are few.
    let family: &'static str = Box::leak(family.into_boxed_str());
    list().push(Custom { shown: shown(&path), family, path });
    true
}

/// Reads the fonts kept from before, once.
pub fn init(ctx: &mut Context, data_dir: Option<&Path>) {
    if READY.swap(true, std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    let Some(d) = data_dir else { return };
    let mut files: Vec<PathBuf> =
        std::fs::read_dir(dir(d)).map(|r| r.flatten().map(|e| e.path()).filter(|p| p.is_file()).collect()).unwrap_or_default();
    files.sort();
    for f in files {
        put(ctx, f);
    }
}

/// Copies a picked font in; its index in the list, or `None` when the file
/// is not a font the app can draw with (nothing is kept then).
pub fn add(ctx: &mut Context, data_dir: Option<&Path>, source: &Path) -> Option<u8> {
    let d = dir(data_dir?);
    let meta = std::fs::metadata(source).ok()?;
    if meta.len() == 0 || meta.len() > MAX_BYTES || BUILTIN as usize + list().len() >= 250 {
        return None;
    }
    std::fs::create_dir_all(&d).ok()?;
    let name = source.file_name()?.to_str()?;
    let safe: String =
        name.chars().filter(|c| c.is_ascii_alphanumeric() || " ._-".contains(*c)).take(60).collect();
    let safe = if safe.trim().is_empty() { "Font.ttf".to_string() } else { safe };
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_millis());
    let file = d.join(format!("{at}_{safe}"));
    std::fs::copy(source, &file).ok()?;
    if !put(ctx, file.clone()) {
        let _ = std::fs::remove_file(&file);
        return None;
    }
    Some(BUILTIN + (list().len() - 1) as u8)
}

/// How many faces the list has.
pub fn count() -> u8 {
    BUILTIN + list().len() as u8
}

/// The name of face `i` in the list.
pub fn name(i: u8) -> String {
    match i {
        0 => "Outfit".into(),
        1 => "DM Serif".into(),
        2 => "Mono".into(),
        3 => "Jakarta".into(),
        _ => list().get((i - BUILTIN) as usize).map(|c| c.shown.clone()).unwrap_or_else(|| "Outfit".into()),
    }
}

/// The family and file of a custom face, or `None` for a built-in one (or
/// one gone: it is drawn in the first face then).
pub fn custom(i: u8) -> Option<(&'static str, PathBuf)> {
    let i = i.checked_sub(BUILTIN)?;
    list().get(i as usize).map(|c| (c.family, c.path.clone()))
}

/// The files of every custom font, for the exporter's own font set.
pub fn files() -> Vec<PathBuf> {
    list().iter().map(|c| c.path.clone()).collect()
}
