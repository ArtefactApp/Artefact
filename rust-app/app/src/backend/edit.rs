//! Edit PDF: one change to a paragraph of a page (its text, formatting,
//! place or width), sent through [`super::Backend::edit_paragraph`]. The
//! engine runs it as `text_edit` with the arguments of [`ParagraphEdit::args`].

use serde_json::{Map, Value, json};

/// The three standard faces the engine writes a paragraph in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EditFont {
    Sans,
    Serif,
    Mono,
}

impl EditFont {
    pub const ALL: [EditFont; 3] = [EditFont::Sans, EditFont::Serif, EditFont::Mono];

    /// The engine's name: `helvetica`, `times`, `courier`.
    pub fn engine_name(self) -> &'static str {
        match self {
            EditFont::Sans => "helvetica",
            EditFont::Serif => "times",
            EditFont::Mono => "courier",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            EditFont::Sans => "Sans serif",
            EditFont::Serif => "Serif",
            EditFont::Mono => "Monospace",
        }
    }

    /// The nearest face to a PDF font name (Kotlin `Edit.kt:797-805`).
    pub fn guess(font: &str) -> EditFont {
        let f = font.to_ascii_lowercase();
        if ["courier", "mono", "consol"].iter().any(|k| f.contains(k)) {
            EditFont::Mono
        } else if f.contains("times")
            || (f.contains("serif") && !f.contains("sans"))
            || ["roman", "georgia", "garamond", "minion"].iter().any(|k| f.contains(k))
        {
            EditFont::Serif
        } else {
            EditFont::Sans
        }
    }
}

/// How a paragraph's lines line up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum EditAlign {
    #[default]
    Left,
    Center,
    Right,
    Justify,
}

impl EditAlign {
    /// In the order of the Kotlin Align panel.
    pub const ALL: [EditAlign; 4] = [EditAlign::Left, EditAlign::Right, EditAlign::Center, EditAlign::Justify];

    pub fn engine_name(self) -> &'static str {
        match self {
            EditAlign::Left => "left",
            EditAlign::Center => "center",
            EditAlign::Right => "right",
            EditAlign::Justify => "justify",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            EditAlign::Left => "Align left",
            EditAlign::Center => "Align center",
            EditAlign::Right => "Align right",
            EditAlign::Justify => "Align justify",
        }
    }
}

/// Bold, italic and underline on a stretch of a paragraph's text (byte
/// offsets into the new text), what the engine's `ranges` take.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StyleRange {
    pub start: usize,
    pub end: usize,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    /// The family to set these words in; `None` keeps the text's own face.
    pub font: Option<EditFont>,
}

/// Where a paragraph's weight or slant changes, as the engine reports it
/// (byte offsets into the paragraph's text).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StyleRun {
    pub start: usize,
    pub end: usize,
    pub bold: bool,
    pub italic: bool,
}

/// A picture (or a group of artwork) a page draws, in page points, y down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageImage {
    /// The engine's number (1-based), valid until the page changes.
    pub index: u32,
    /// Its full placement.
    pub rect: super::PtRect,
    /// What shows after clipping.
    pub visible: super::PtRect,
    /// Grouped artwork rather than a raster picture.
    pub form: bool,
}

impl PageImage {
    /// What a tap lands on: the visible part.
    pub fn hit(&self, x: f32, y: f32) -> bool {
        self.visible.contains(x, y)
    }
}

/// One change to a paragraph. `None` leaves that part as it is. An empty
/// `text` deletes the paragraph.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParagraphEdit {
    pub text: Option<String>,
    pub font: Option<EditFont>,
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    /// Points.
    pub size: Option<f32>,
    /// 0xRRGGBB.
    pub color: Option<u32>,
    pub align: Option<EditAlign>,
    /// A move in points, y down (the page's own coordinates).
    pub offset: Option<(f32, f32)>,
    /// A new width in points: the text rewraps to it.
    pub width: Option<f32>,
    pub underline: Option<bool>,
    /// Styles of some words only; needs `text` (the draft they refer to).
    pub ranges: Vec<StyleRange>,
}

impl ParagraphEdit {
    pub fn text(text: impl Into<String>) -> Self {
        Self { text: Some(text.into()), ..Default::default() }
    }

    /// Nothing would change.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// The arguments of the engine's `text_edit` (without `doc`). `page` is
    /// 0-based here and 1-based there. `source_font` is the paragraph's own
    /// font name: italic needs a family, so the nearest one is named when
    /// none was picked.
    pub fn args(&self, page: u32, index: u32, source_font: &str) -> Value {
        let mut o = Map::new();
        o.insert("page".into(), json!(page + 1));
        o.insert("paragraph".into(), json!(index));
        if let Some(t) = &self.text {
            o.insert("text".into(), json!(t));
        }
        let font = self.font.or_else(|| self.italic.map(|_| EditFont::guess(source_font)));
        if let Some(f) = font {
            o.insert("font".into(), json!(f.engine_name()));
            // With a family the engine reads bold and italic as the face's.
            o.insert("italic".into(), json!(self.italic.unwrap_or(false)));
        }
        if let Some(b) = self.bold {
            o.insert("bold".into(), json!(b));
        }
        if let Some(s) = self.size {
            o.insert("size".into(), json!(s));
        }
        if let Some(c) = self.color {
            o.insert("color".into(), json!(format!("#{:06x}", c & 0xff_ffff)));
        }
        if let Some(a) = self.align {
            o.insert("align".into(), json!(a.engine_name()));
        }
        if let Some((dx, dy)) = self.offset {
            // The engine's y is up.
            o.insert("dx".into(), json!(dx));
            o.insert("dy".into(), json!(-dy));
        }
        if let Some(w) = self.width {
            o.insert("width".into(), json!(w));
        }
        if let Some(u) = self.underline {
            o.insert("underline".into(), json!(u));
        }
        if !self.ranges.is_empty() {
            // In the text's own face unless a family was picked.
            let list: Vec<Value> = self
                .ranges
                .iter()
                .map(|r| {
                    let mut m = Map::new();
                    m.insert("range".into(), json!([r.start, r.end]));
                    if let Some(f) = r.font {
                        m.insert("font".into(), json!(f.engine_name()));
                    }
                    m.insert("bold".into(), json!(r.bold));
                    m.insert("italic".into(), json!(r.italic));
                    m.insert("underline".into(), json!(r.underline));
                    Value::Object(m)
                })
                .collect();
            o.insert("ranges".into(), Value::Array(list));
        }
        Value::Object(o)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guesses_the_family() {
        assert_eq!(EditFont::guess("Courier-Bold"), EditFont::Mono);
        assert_eq!(EditFont::guess("ABCDEF+Consolas"), EditFont::Mono);
        assert_eq!(EditFont::guess("Times-Roman"), EditFont::Serif);
        assert_eq!(EditFont::guess("NotoSerif-Regular"), EditFont::Serif);
        assert_eq!(EditFont::guess("NotoSans-Regular"), EditFont::Sans);
        assert_eq!(EditFont::guess("PTSerifSans"), EditFont::Sans);
        assert_eq!(EditFont::guess("Helvetica"), EditFont::Sans);
        assert_eq!(EditFont::guess(""), EditFont::Sans);
    }

    #[test]
    fn text_only_args() {
        let a = ParagraphEdit::text("Hello").args(0, 3, "Helvetica");
        assert_eq!(a, json!({ "page": 1, "paragraph": 3, "text": "Hello" }));
    }

    #[test]
    fn format_args() {
        let e = ParagraphEdit {
            size: Some(18.0),
            color: Some(0xff0000),
            align: Some(EditAlign::Center),
            bold: Some(true),
            ..Default::default()
        };
        let a = e.args(2, 1, "Helvetica");
        assert_eq!(a["page"], json!(3));
        assert_eq!(a["size"], json!(18.0));
        assert_eq!(a["color"], json!("#ff0000"));
        assert_eq!(a["align"], json!("center"));
        assert_eq!(a["bold"], json!(true));
        assert!(a.get("font").is_none(), "bold alone keeps the source family");
    }

    #[test]
    fn italic_names_the_nearest_family() {
        let e = ParagraphEdit { italic: Some(true), ..Default::default() };
        let a = e.args(0, 1, "Times-Bold");
        assert_eq!(a["font"], json!("times"));
        assert_eq!(a["italic"], json!(true));
        let e = ParagraphEdit { font: Some(EditFont::Mono), ..Default::default() };
        assert_eq!(e.args(0, 1, "Times")["font"], json!("courier"));
    }

    #[test]
    fn moves_flip_y() {
        let e = ParagraphEdit { offset: Some((5.0, 10.0)), width: Some(200.0), ..Default::default() };
        let a = e.args(0, 1, "");
        assert_eq!(a["dx"], json!(5.0));
        assert_eq!(a["dy"], json!(-10.0));
        assert_eq!(a["width"], json!(200.0));
    }

    #[test]
    fn ranges_and_underline() {
        let e = ParagraphEdit {
            text: Some("one two".into()),
            underline: Some(true),
            ranges: vec![StyleRange { start: 4, end: 7, bold: true, ..Default::default() }],
            ..Default::default()
        };
        let a = e.args(0, 2, "Helvetica");
        assert_eq!(a["underline"], json!(true));
        assert_eq!(a["ranges"][0]["range"], json!([4, 7]));
        assert_eq!(a["ranges"][0]["bold"], json!(true));
        assert!(a["ranges"][0].get("font").is_none(), "the text's own face unless one was picked");
    }

    #[test]
    fn empty() {
        assert!(ParagraphEdit::default().is_empty());
        assert!(!ParagraphEdit::text("").is_empty());
    }
}
