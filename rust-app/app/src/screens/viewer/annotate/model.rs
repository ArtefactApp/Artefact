//! What the annotation tools talk about: annotations on pages, form fields,
//! signatures, and the tools' own settings. Plain data, in PDF points with the
//! origin at the top left of the displayed page and y down (the backend's
//! units), pages 0-based.

use std::sync::Arc;

use rust_glass::prelude::*;

/// A colour as 0xRRGGBB.
pub type Rgb = u32;

/// The colour of `rgb`, opaque.
pub fn color_of(rgb: Rgb) -> Color {
    Color::hex(rgb)
}

/// The 18 swatches of every colour picker, three rows of six, with names.
pub const PALETTE: [(Rgb, &str); 18] = [
    (0x0000FF, "Blue"),
    (0x6AD928, "Green"),
    (0xFFD100, "Yellow"),
    (0xFF7002, "Orange"),
    (0xE52237, "Red"),
    (0xA33086, "Purple"),
    (0x38E5FF, "Light blue"),
    (0xC5FB72, "Light green"),
    (0xFCF485, "Light yellow"),
    (0xFFC09E, "Light orange"),
    (0xFF809D, "Pink"),
    (0xFB88FF, "Light purple"),
    (0xFFFFFF, "White"),
    (0xCCCCCC, "Pale grey"),
    (0xAAAAAA, "Light grey"),
    (0x777777, "Medium grey"),
    (0x444444, "Dark grey"),
    (0x000000, "Black"),
];

/// The line widths of the thickness picker, in points.
pub const WIDTHS: [f32; 7] = [1.0, 2.0, 3.0, 4.0, 6.0, 8.0, 10.0];

/// The name of a palette colour, or its hex.
pub fn color_name(rgb: Rgb) -> String {
    PALETTE.iter().find(|(c, _)| *c == rgb).map_or_else(|| format!("#{rgb:06X}"), |(_, n)| (*n).to_string())
}

/// Which annotation: its page and its index on that page (0-based). This is
/// the backend's `AnnotRef`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AnnotId {
    pub page: usize,
    pub index: usize,
}

/// The marks of Fill & Sign.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FillKind {
    Text,
    Cross,
    Check,
    Dot,
    Line,
    Box,
    Signature,
    Initials,
}

/// What an annotation is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Highlight,
    Underline,
    StrikeOut,
    Ink,
    Square,
    Circle,
    Note,
    Sound,
    FreeText,
    Stamp,
    /// Something the tools do not know (a link, a popup): not drawn, not
    /// listed, not selected.
    Other,
    /// An element of Fill & Sign: kept out of the comment list.
    Fill(FillKind),
}

impl Kind {
    /// Marked text: it has no frame of its own and does not move.
    pub fn is_markup(self) -> bool {
        matches!(self, Kind::Highlight | Kind::Underline | Kind::StrikeOut)
    }

    /// Sticky notes and voice notes: drawn at a fixed size on screen.
    pub fn is_note(self) -> bool {
        matches!(self, Kind::Note | Kind::Sound)
    }

    /// Corner handles resize it.
    pub fn resizable(self) -> bool {
        matches!(self, Kind::Square | Kind::Circle | Kind::FreeText | Kind::Stamp | Kind::Fill(FillKind::Box))
    }

    /// An element of Fill & Sign.
    pub fn is_fill(self) -> bool {
        matches!(self, Kind::Fill(_))
    }

    /// What the comment list says it did, in the comment's own words.
    pub fn action(self) -> &'static str {
        match self {
            Kind::Highlight => "Highlighted",
            Kind::Underline => "Underlined",
            Kind::StrikeOut => "Struck out text",
            Kind::Ink => "Drew freehand",
            Kind::Square => "Drew a rectangle",
            Kind::Circle => "Drew an oval",
            Kind::Note => "Added a note",
            Kind::Sound => "Recorded a voice note",
            Kind::FreeText => "Added a text box",
            Kind::Stamp => "Stamped the page",
            Kind::Other => "Commented",
            Kind::Fill(_) => "Filled in",
        }
    }
}

/// An annotation (a comment, a mark of Fill & Sign) on a page.
#[derive(Clone, Debug, PartialEq)]
pub struct Annot {
    pub id: AnnotId,
    pub kind: Kind,
    pub rgb: Rgb,
    pub opacity: f32,
    /// Ink line width in points.
    pub width: f32,
    /// Text size in points.
    pub font_size: f32,
    /// Bounds in page points. A note sits at `rect.min`.
    pub rect: Rect,
    /// Marked text: a rectangle per line.
    pub quads: Vec<Rect>,
    /// Ink: strokes of points in page points.
    pub strokes: Vec<Vec<Vec2>>,
    pub text: String,
    pub author: String,
    /// Seconds since the epoch, 0 when unknown.
    pub time: i64,
    /// The annotation of the same page this one replies to (its index).
    pub reply_to: Option<usize>,
    pub locked: bool,
}

impl Annot {
    /// A new annotation of `kind` on `page`, for `Host::add`; the host gives
    /// it its index.
    pub fn new(page: usize, kind: Kind) -> Self {
        Self {
            id: AnnotId { page, index: usize::MAX },
            kind,
            rgb: 0xFFD100,
            opacity: 1.0,
            width: 1.0,
            font_size: 16.0,
            rect: Rect::default(),
            quads: Vec::new(),
            strokes: Vec::new(),
            text: String::new(),
            author: String::new(),
            time: 0,
            reply_to: None,
            locked: false,
        }
    }

    pub fn color(&self) -> Color {
        color_of(self.rgb)
    }

    /// The part of the page it covers, for taps (grown by `slop` points).
    pub fn hit_rect(&self, slop: f32) -> Rect {
        match self.kind {
            k if k.is_markup() && !self.quads.is_empty() => {
                self.quads.iter().fold(self.quads[0], |a, q| a.union(*q)).expand(slop)
            }
            _ => self.rect.expand(slop),
        }
    }

    /// Whether a tap at `p` (page points) lands on it.
    pub fn hit(&self, p: Vec2, slop: f32) -> bool {
        match self.kind {
            k if k.is_markup() => self.quads.iter().any(|q| q.expand(slop).contains(p)),
            Kind::Ink => {
                let reach = self.width * 0.5 + slop;
                // Ink whose strokes are not known (the engine's) is its box.
                self.rect.expand(reach).contains(p)
                    && (self.strokes.is_empty() || self.strokes.iter().any(|s| {
                        s.windows(2).any(|w| segment_distance(p, w[0], w[1]) <= reach)
                            || s.len() == 1 && (s[0] - p).length() <= reach
                    }))
            }
            _ => self.rect.expand(slop).contains(p),
        }
    }
}

/// How far `p` is from the segment `a`-`b`.
pub fn segment_distance(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let len2 = ab.dot(ab);
    if len2 <= 1e-9 {
        return (p - a).length();
    }
    let t = ((p - a).dot(ab) / len2).clamp(0.0, 1.0);
    (p - (a + ab * t)).length()
}

/// A change to an annotation.
#[derive(Clone, Debug, PartialEq)]
pub enum Edit {
    Color(Rgb),
    Opacity(f32),
    Width(f32),
    Text(String),
    /// Move by this many page points.
    Move(Vec2),
    /// New bounds.
    Resize(Rect),
    /// Scale about the top left corner.
    Scale(f32),
}

// ------------------------------------------------------------------ text

/// One glyph of a page's text layer: its character and its box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glyph {
    pub ch: char,
    pub rect: Rect,
}

/// The glyphs of a page in reading order, with the line each is on.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageGlyphs {
    pub glyphs: Vec<Glyph>,
    /// The first glyph of each line (ascending), and `glyphs.len()` last.
    pub line_starts: Vec<usize>,
}

impl PageGlyphs {
    pub fn is_empty(&self) -> bool {
        self.glyphs.is_empty()
    }

    /// The glyph nearest `p` that is not a space.
    pub fn nearest(&self, p: Vec2) -> Option<usize> {
        let dist = |r: &Rect| {
            let dx = (r.min.x - p.x).max(p.x - r.max.x).max(0.0);
            let dy = (r.min.y - p.y).max(p.y - r.max.y).max(0.0);
            dx * dx + dy * dy
        };
        self.glyphs
            .iter()
            .enumerate()
            .filter(|(_, g)| !g.ch.is_whitespace())
            .min_by(|a, b| dist(&a.1.rect).total_cmp(&dist(&b.1.rect)))
            .map(|(i, _)| i)
    }

    /// A rectangle per line covering the glyphs `from..to` (end exclusive).
    pub fn rects(&self, from: usize, to: usize) -> Vec<Rect> {
        let to = to.min(self.glyphs.len());
        let mut out = Vec::new();
        for w in self.line_starts.windows(2) {
            let (s, e) = (w[0].max(from), w[1].min(to));
            if s >= e {
                continue;
            }
            let mut r: Option<Rect> = None;
            for g in &self.glyphs[s..e] {
                if g.ch.is_whitespace() && g.rect.width() <= 0.0 {
                    continue;
                }
                r = Some(r.map_or(g.rect, |r| r.union(g.rect)));
            }
            out.extend(r);
        }
        out
    }
}

// ------------------------------------------------------------------ forms

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FieldKind {
    Text,
    Checkbox,
    Radio,
    Button,
    Combo,
    List,
    Signature,
}

/// One widget of a form field.
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    /// The field's full name.
    pub name: String,
    pub kind: FieldKind,
    pub page: usize,
    pub rect: Rect,
    pub value: Option<String>,
    pub on: bool,
    /// The value a check box or radio button sets.
    pub export: Option<String>,
    /// Choices: (export value, label).
    pub options: Vec<(String, String)>,
    pub read_only: bool,
    pub multiline: bool,
    pub password: bool,
    pub max_length: Option<usize>,
    /// A signature field that carries a signature.
    pub signed: bool,
}

impl Field {
    /// A text, combo or list field one can fill by typing or choosing.
    pub fn is_fillable(&self) -> bool {
        !self.read_only && matches!(self.kind, FieldKind::Text | FieldKind::Combo | FieldKind::List)
    }
}

/// What a form field is set to.
#[derive(Clone, Debug, PartialEq)]
pub enum FieldValue {
    Text(String),
    On(bool),
    Choice(String),
}

// ------------------------------------------------------------------ signatures

/// How a signature checks out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SigStatus {
    Unsigned,
    Valid,
    Invalid,
    /// Intact, but the signer is not trusted.
    Unknown,
}

/// A signature field of the document and what it holds.
#[derive(Clone, Debug, PartialEq)]
pub struct SigInfo {
    pub field: String,
    pub status: SigStatus,
    pub signer: String,
    /// "Dec 23, 2026", or empty.
    pub date: String,
    pub reason: String,
    pub location: String,
    pub page: Option<usize>,
    pub rect: Option<Rect>,
    pub certified: bool,
    pub self_signed: bool,
    pub issuer: String,
    pub valid_until: String,
    pub trusted: bool,
    pub details: Vec<String>,
}

/// A digital ID the user can sign with.
#[derive(Clone, Debug, PartialEq)]
pub struct DigitalId {
    pub name: String,
    pub issuer: String,
    pub self_signed: bool,
    pub valid_until: String,
    /// Why it cannot sign now, if it cannot.
    pub problem: Option<String>,
}

/// How the signature box looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    NameOnly,
    Typed,
    Drawn,
}

/// What to sign with, and where.
#[derive(Clone, Debug, PartialEq)]
pub struct SignRequest {
    pub id: usize,
    pub password: String,
    pub reason: String,
    pub location: String,
    pub look: Look,
    /// An existing empty field, else a box on a page.
    pub field: Option<String>,
    pub page: usize,
    pub rect: Rect,
}

/// The saved Fill & Sign signature or initials: strokes normalised to a box
/// 1 point tall, as wide as they are (so they scale to any size).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scribble {
    pub strokes: Vec<Vec<Vec2>>,
    /// Width over height of the ink.
    pub aspect: f32,
}

impl Scribble {
    pub fn is_empty(&self) -> bool {
        self.strokes.iter().all(|s| s.len() < 2)
    }
}

/// Shared handle for lists the host hands out.
pub type Shared<T> = Arc<Vec<T>>;
