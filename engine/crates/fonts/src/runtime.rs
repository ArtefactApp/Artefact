//! Fonts loaded at run time from files: a phone's own fonts, or a file the user chose. Text written
//! into PDFs that no bundled face can draw (Devanagari, Bengali, Tamil, Chinese, Korean, …: GitHub
//! issue 142, where it came out as `?`) is shaped with them and drawn as their outlines, so the
//! file itself is never embedded and the PDF shows the same everywhere.
//!
//! A face is loaded once (the file read whole) and stays for the rest of the run; its number is
//! what [`crate::ShapedScript::Face`] carries. Callers name the files (the app knows which of the
//! phone's fonts draw the text being typed), so nothing here searches the disk.

use std::path::{Path, PathBuf};
use std::sync::RwLock;

use harfrust::ShaperData;
use skrifa::raw::TableProvider;

use crate::{ShapedCluster, ShapedScript};
use skrifa::string::StringId;
use skrifa::{FontRef, MetadataProvider};

/// A font file's face: its path and its index in a collection (0 for a single font).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FontFile {
    pub path: String,
    pub index: u32,
}

impl FontFile {
    pub fn new(path: impl Into<String>, index: u32) -> Self {
        FontFile { path: path.into(), index }
    }
}

struct Face {
    file: FontFile,
    /// Its real path: the same file named another way is the same face.
    real: PathBuf,
    family: &'static str,
    font: (FontRef<'static>, ShaperData),
}

static FACES: RwLock<Vec<&'static Face>> = RwLock::new(Vec::new());

/// The folders font files are loaded from ([`allow_font_dirs`]), as their real paths.
static DIRS: RwLock<Vec<PathBuf>> = RwLock::new(Vec::new());

/// Most faces loaded in one run: each stays in memory until it ends.
const MAX_FACES: usize = 24;

/// The largest font file loaded (a CJK collection is 20–30 MB).
const MAX_FILE_BYTES: u64 = 64 << 20;

/// Allow font files in `dirs` (a phone's font folders, the app's own folder of fonts the user
/// added). Nothing outside them is ever read: added text keeps the paths of its fonts in the
/// document, so a document could otherwise make the engine read any file it names. Folders that
/// don't exist are left out; calling again replaces the list.
pub fn allow_font_dirs(dirs: &[PathBuf]) {
    let real: Vec<PathBuf> = dirs.iter().filter_map(|d| d.canonicalize().ok()).filter(|d| d.is_dir()).collect();
    if let Ok(mut allowed) = DIRS.write() {
        *allowed = real;
    }
}

/// `path` as a real path inside an allowed folder, naming a regular font file; else `None`.
fn allowed(path: &str) -> Option<PathBuf> {
    let real = Path::new(path).canonicalize().ok()?;
    let font = real.extension().and_then(|e| e.to_str()).is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "ttf" | "otf" | "ttc" | "otc"));
    let inside = DIRS.read().ok()?.iter().any(|d| real.starts_with(d));
    (font && inside && real.metadata().ok()?.is_file()).then_some(real)
}

/// At most [`MAX_FILE_BYTES`] of the file at `path`; `None` when it is longer or can't be read.
fn read_bounded(path: &Path) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut bytes = Vec::new();
    std::fs::File::open(path).ok()?.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= MAX_FILE_BYTES).then_some(bytes)
}

fn find(faces: &[&'static Face], file: &FontFile) -> Option<u16> {
    faces.iter().position(|f| f.file == *file).and_then(|i| u16::try_from(i).ok())
}

/// The number of `file`'s face, loading it the first time. `None` when it is outside the allowed
/// folders ([`allow_font_dirs`]), can't be read, isn't a font, has no outlines to draw (a colour
/// emoji font) or too many faces are loaded already.
pub fn load_face(file: &FontFile) -> Option<u16> {
    if let Some(i) = FACES.read().ok().and_then(|faces| find(&faces, file)) {
        return Some(i);
    }
    let real = allowed(&file.path)?;
    let mut faces = FACES.write().ok()?;
    // Another thread may have loaded it meanwhile, or under another name.
    if let Some(i) = find(&faces, file).or_else(|| faces.iter().position(|f| f.real == real && f.file.index == file.index).and_then(|i| u16::try_from(i).ok())) {
        return Some(i);
    }
    if faces.len() >= MAX_FACES {
        return None;
    }
    let bytes = read_bounded(&real)?;
    // Checked before the bytes are kept for good.
    let family = {
        let font = FontRef::from_index(&bytes, file.index).ok()?;
        if font.glyf().is_err() && font.cff().is_err() && font.cff2().is_err() {
            return None;
        }
        let name = font.localized_strings(StringId::FAMILY_NAME).english_or_first().map(|s| s.to_string()).unwrap_or_default();
        if name.trim().is_empty() { "Font".to_string() } else { name }
    };
    let bytes: &'static [u8] = Box::leak(bytes.into_boxed_slice());
    let font = FontRef::from_index(bytes, file.index).ok()?;
    let data = ShaperData::new(&font);
    let face: &'static Face = Box::leak(Box::new(Face { file: file.clone(), real, family: Box::leak(family.into_boxed_str()), font: (font, data) }));
    faces.push(face);
    u16::try_from(faces.len() - 1).ok()
}

/// The faces of `files` that load, in order (each once).
pub fn load_faces(files: &[FontFile]) -> Vec<u16> {
    let mut out = Vec::new();
    for id in files.iter().filter_map(load_face) {
        if !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

fn get(id: u16) -> Option<&'static Face> {
    FACES.read().ok()?.get(usize::from(id)).copied()
}

/// The font and shaper data of loaded face `id`.
pub(crate) fn face_font(id: u16) -> Option<&'static (FontRef<'static>, ShaperData)> {
    get(id).map(|f| &f.font)
}

/// Whether loaded face `id` has a glyph for `c`.
pub fn face_has(id: u16, c: char) -> bool {
    get(id).is_some_and(|f| f.font.0.charmap().map(c).is_some())
}

/// The first of `faces` that has a glyph for `c`.
pub fn face_for(faces: &[u16], c: char) -> Option<u16> {
    faces.iter().copied().find(|id| face_has(*id, c))
}

/// Loaded face `id`'s family name ("Noto Sans Devanagari").
pub fn face_family(id: u16) -> Option<&'static str> {
    get(id).map(|f| f.family)
}

/// The file loaded face `id` came from.
pub fn face_file(id: u16) -> Option<FontFile> {
    get(id).map(|f| f.file.clone())
}

// ---- text drawn as outlines (generated appearances: text boxes) ---------------------------------

/// The face that draws `c` in text drawn as outlines: Inter when it has it, else the first of
/// `faces` that does. `None`: nothing can, and it is left out.
fn outline_script(c: char, faces: &[u16]) -> Option<ShapedScript> {
    if crate::inter_has(c) {
        Some(ShapedScript::Inter)
    } else {
        face_for(faces, c).map(ShapedScript::Face)
    }
}

/// Whether `s` needs one of `faces`: some character in it is beyond WinAnsiEncoding and Inter, and
/// the faces draw every such one. Generated appearances then draw it with [`outline_path`].
pub fn needs_faces(s: &str, faces: &[u16]) -> bool {
    let mut any = false;
    for c in s.chars().filter(|c| !matches!(c, '\n' | '\r' | '\t') && !crate::win_ansi_encodable(*c) && !crate::inter_has(*c)) {
        if face_for(faces, c).is_none() {
            return false;
        }
        any = true;
    }
    any
}

/// [`crate::first_undrawable_inter`] where `faces` draw what Inter lacks ([`needs_faces`]): the
/// first character that would still come out as `?`, or `None`.
pub fn first_undrawable_with(s: &str, faces: &[u16]) -> Option<char> {
    if needs_faces(s, faces) || crate::needs_inter(s) { None } else { crate::first_undrawable(s) }
}

/// One line of `s` shaped for drawing as outlines, its clusters in drawing order: the Unicode
/// bidirectional algorithm orders its runs, and each run is cut where its face changes. A space or
/// punctuation stays with the face of the text before it when that face has it, so a word in one
/// script is shaped whole.
fn outline_clusters(s: &str, faces: &[u16]) -> Vec<ShapedCluster> {
    let s = s.replace('\t', " ");
    // unicode-bidi indexes the first level of a line, so an empty one would panic.
    if s.is_empty() {
        return Vec::new();
    }
    let info = unicode_bidi::ParagraphBidiInfo::new(&s, None);
    let (levels, runs) = info.visual_runs(0..s.len());
    let mut out = Vec::new();
    for run in runs {
        let rtl = levels.get(run.start).is_some_and(|l| l.is_rtl());
        let Some(text) = s.get(run) else { continue };
        let mut segments: Vec<(ShapedScript, String)> = Vec::new();
        for c in text.chars() {
            let script = match segments.last() {
                Some((ShapedScript::Face(id), _)) if !c.is_alphanumeric() && face_has(*id, c) => ShapedScript::Face(*id),
                _ => match outline_script(c, faces) {
                    Some(script) => script,
                    None => continue,
                },
            };
            match segments.last_mut() {
                Some((kind, t)) if *kind == script => t.push(c),
                _ => segments.push((script, c.to_string())),
            }
        }
        if rtl {
            segments.reverse();
        }
        for (script, t) in segments {
            if let Ok(clusters) = crate::shaping::shape_script(&t, rtl, script) {
                out.extend(clusters);
            }
        }
    }
    out
}

/// The advance of one line of `s` drawn with [`outline_path`] at `size` points.
pub fn outline_width(s: &str, size: f64, faces: &[u16]) -> f64 {
    outline_clusters(s, faces).iter().map(|c| c.advance).sum::<f64>() * size
}

/// PDF path operators that draw one line of `s` at `size` points with its baseline starting at
/// (`x`, `y`), as [`crate::inter_path`] does, with `faces` for what Inter lacks and the text shaped
/// (joined letters, conjuncts and marks in place). Fill them (`f`) to show the text.
pub fn outline_path(s: &str, size: f64, x: f64, y: f64, faces: &[u16]) -> String {
    use skrifa::instance::{LocationRef, Size};
    use skrifa::outline::DrawSettings;
    let loc = LocationRef::default();
    let mut out = String::new();
    let mut pen_x = x;
    for c in outline_clusters(s, faces) {
        if let Some((font, _)) = crate::shaping::face(c.script) {
            let scale = size / f64::from(font.metrics(Size::unscaled(), loc).units_per_em.max(1));
            let glyphs = font.outline_glyphs();
            for (id, [dx, dy]) in &c.glyphs {
                let Some(glyph) = glyphs.get(skrifa::GlyphId::new(*id)) else { continue };
                let mut pen = crate::script::PathPen { out: String::new(), scale, x: pen_x + dx * size, y: y + dy * size, last: (0.0, 0.0) };
                let _ = glyph.draw(DrawSettings::unhinted(Size::unscaled(), loc), &mut pen);
                out.push_str(&pen.out);
            }
        }
        pen_x += c.advance * size;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assets() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts")
    }

    fn font(name: &str) -> FontFile {
        FontFile::new(assets().join(name).to_string_lossy(), 0)
    }

    #[test]
    fn faces_load_once_and_only_from_the_allowed_folders() {
        allow_font_dirs(&[assets()]);
        let serif = load_face(&font("SourceSerif4-Regular.ttf")).expect("a bundled font loads");
        assert_eq!(load_face(&font("SourceSerif4-Regular.ttf")), Some(serif), "one face per file");
        // the same file named another way is the same face
        let roundabout = FontFile::new(assets().join("..").join("fonts").join("SourceSerif4-Regular.ttf").to_string_lossy(), 0);
        assert_eq!(load_face(&roundabout), Some(serif));
        assert!(face_family(serif).is_some_and(|f| f.contains("Source Serif")));
        // not a font file, a face a single font doesn't have, or a font outside the folders: never read
        assert_eq!(load_face(&font("OFL-Inter.txt")), None);
        assert_eq!(load_face(&FontFile::new(font("SourceSans3-Regular.ttf").path, 3)), None);
        let outside = std::env::temp_dir().join(format!("artefact-font-test-{}.ttf", std::process::id()));
        std::fs::copy(assets().join("SourceSans3-Regular.ttf"), &outside).unwrap();
        assert_eq!(load_face(&FontFile::new(outside.to_string_lossy(), 0)), None);
        let _ = std::fs::remove_file(&outside);
    }

    #[test]
    fn shapes_and_draws_outlines_from_a_loaded_face() {
        allow_font_dirs(&[assets()]);
        let serif = load_face(&font("SourceSerif4-Regular.ttf")).unwrap();
        assert!(face_has(serif, 'A'));
        assert!(!needs_faces("Привет", &[serif]), "Inter's own text needs no face");
        let shaped = crate::shape_face("A", false, serif).unwrap();
        assert_eq!(shaped.len(), 1);
        assert_eq!(shaped[0].script, ShapedScript::Face(serif));
        assert!(crate::shaped_glyph(shaped[0].script, shaped[0].glyphs[0].0).is_ok());
        // If another bundled font covers a glyph Inter lacks, outline_path and outline_width draw it.
        if let Some(ch) = ['\u{2318}', '\u{25A0}', '\u{2605}', '\u{0192}', '\u{221E}', '\u{2190}'].into_iter().find(|c| !crate::inter_has(*c) && face_has(serif, *c)) {
            let s = format!("X {ch}");
            assert!(needs_faces(&s, &[serif]));
            assert_eq!(first_undrawable_with(&s, &[serif]), None);
            let path = outline_path(&s, 12.0, 10.0, 20.0, &[serif]);
            assert!(path.contains("m\n") && path.contains("h\n"), "{path}");
            let w = outline_width(&s, 12.0, &[serif]);
            assert!(w > outline_width("X ", 12.0, &[serif]) && w < 12.0 * 6.0, "{w}");
        }
    }
}
