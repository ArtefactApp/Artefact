//! Edit PDF without pixels: which paragraph a tap names, what a commit
//! sends, the look of the paragraph being edited, the format panels' values.
//! Kept apart from drawing so it is tested.

use rust_glass::prelude::*;

use crate::backend::{EditAlign, EditFont, Paragraph, ParagraphEdit};

/// A tap finds a paragraph whose box, grown by this much (points) each side,
/// holds it (Kotlin `editTap`).
pub const HIT_SLOP: f32 = 4.0;
/// The Size panel's range and step (Kotlin `Edit.kt:323-348`).
pub const SIZE_MIN: f32 = 6.0;
pub const SIZE_MAX: f32 = 66.0;
pub const SIZE_STEP: f32 = 2.0;
/// A rewrap narrower than this (points) is refused.
pub const MIN_WIDTH: f32 = 12.0;
/// A move or rewrap of less than this many screen points is no change.
pub const MIN_DRAG: f32 = 2.0;

/// The Colour panel, in the Kotlin order (`Edit.kt:160-165`).
pub const COLORS: [(u32, &str); 9] = [
    (0xff0000, "Red"),
    (0xffff00, "Yellow"),
    (0x0000ff, "Blue"),
    (0x00ff00, "Light green"),
    (0x9900ff, "Purple"),
    (0x00ffff, "Cyan"),
    (0x009900, "Green"),
    (0xffffff, "White"),
    (0x000000, "Black"),
];

pub fn pt_rect(p: &Paragraph) -> Rect {
    Rect { min: vec2(p.rect.x0, p.rect.y0), max: vec2(p.rect.x1, p.rect.y1) }
}

/// The paragraph at `pt` (page points): the first whose box grown by
/// [`HIT_SLOP`] holds it.
pub fn hit(paragraphs: &[Paragraph], pt: Vec2) -> Option<&Paragraph> {
    paragraphs.iter().find(|p| !p.text.trim().is_empty() && pt_rect(p).expand(HIT_SLOP).contains(pt))
}

/// A size the Size panel shows: even, within its range.
pub fn snap_size(size: f32) -> f32 {
    let s = (size / SIZE_STEP).round() * SIZE_STEP;
    s.clamp(SIZE_MIN, SIZE_MAX)
}

/// How the paragraph being edited looks: what the engine said, with what was
/// changed since on top. Font and alignment the engine does not report back,
/// so they are only known once picked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub font: Option<EditFont>,
    pub bold: bool,
    pub italic: bool,
    pub size: f32,
    pub color: u32,
    pub align: EditAlign,
}

impl Look {
    pub fn of(p: &Paragraph) -> Self {
        Look {
            font: None,
            bold: p.bold,
            italic: p.italic,
            size: p.size,
            color: p.color,
            align: EditAlign::Left,
        }
    }

    /// The face the editor draws in: the picked one, else the nearest to the
    /// PDF's font.
    pub fn face(&self, source_font: &str) -> EditFont {
        self.font.unwrap_or_else(|| EditFont::guess(source_font))
    }
}

/// One tap of the format bar or a panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Format {
    Bold,
    Italic,
    Size(f32),
    Font(EditFont),
    Color(u32),
    Align(EditAlign),
}

/// Applies `f` to `look` and gives the edit that sends it. `draft` is the
/// text being typed, if the editor is open: it goes along when it differs
/// from the paragraph's own (Kotlin `styleParagraph`). `None` when nothing
/// would change.
pub fn format(look: &mut Look, f: Format, original: &str, draft: Option<&str>) -> Option<ParagraphEdit> {
    let mut e = ParagraphEdit::default();
    match f {
        Format::Bold => {
            look.bold = !look.bold;
            e.bold = Some(look.bold);
        }
        Format::Italic => {
            look.italic = !look.italic;
            e.italic = Some(look.italic);
            // Italic goes with a family and its weight.
            e.bold = Some(look.bold);
            e.font = look.font;
        }
        Format::Size(s) => {
            let s = snap_size(s);
            if (s - look.size).abs() < 0.01 {
                return None;
            }
            look.size = s;
            e.size = Some(s);
        }
        Format::Font(font) => {
            if look.font == Some(font) {
                return None;
            }
            look.font = Some(font);
            e.font = Some(font);
            e.bold = Some(look.bold);
            e.italic = Some(look.italic);
        }
        Format::Color(c) => {
            if look.color == c {
                return None;
            }
            look.color = c;
            e.color = Some(c);
        }
        Format::Align(a) => {
            if look.align == a {
                return None;
            }
            look.align = a;
            e.align = Some(a);
        }
    }
    if let Some(d) = draft
        && d != original
    {
        e.text = Some(d.to_string());
    }
    Some(e)
}

/// What closing the editor sends: the text, only when it changed.
pub fn commit(original: &str, draft: &str) -> Option<ParagraphEdit> {
    (draft != original).then(|| ParagraphEdit::text(draft))
}

/// A move of the paragraph by `screen` points on a page drawn at `scale`
/// screen points per page point. `None` for a nudge under [`MIN_DRAG`].
pub fn moved(screen: Vec2, scale: f32) -> Option<ParagraphEdit> {
    if screen.length() <= MIN_DRAG || scale <= 0.0 {
        return None;
    }
    Some(ParagraphEdit { offset: Some((screen.x / scale, screen.y / scale)), ..Default::default() })
}

/// A rewrap by a corner dragged `dx` screen points sideways: `left` for the
/// left corners, which move the left edge. `None` for a nudge, or a width
/// under [`MIN_WIDTH`].
pub fn rewrapped(p: &Paragraph, dx: f32, left: bool, scale: f32) -> Option<ParagraphEdit> {
    if dx.abs() <= MIN_DRAG || scale <= 0.0 {
        return None;
    }
    let d = dx / scale;
    let width = (p.rect.x1 - p.rect.x0) + if left { -d } else { d };
    if width <= MIN_WIDTH {
        return None;
    }
    Some(ParagraphEdit {
        width: Some(width),
        offset: left.then_some((d, 0.0)),
        ..Default::default()
    })
}

/// The frame of a paragraph while a corner is dragged `dx` screen points.
pub fn resized_frame(frame: Rect, dx: f32, left: bool) -> Rect {
    let mut r = frame;
    if left {
        r.min.x = (r.min.x + dx).min(r.max.x - 8.0);
    } else {
        r.max.x = (r.max.x + dx).max(r.min.x + 8.0);
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::PtRect;

    fn para(index: u32, rect: [f32; 4], text: &str) -> Paragraph {
        Paragraph {
            page: 0,
            index,
            text: text.into(),
            rect: PtRect::new(rect[0], rect[1], rect[2], rect[3]),
            size: 11.0,
            bold: false,
            italic: false,
            color: 0x111111,
            font: "Helvetica".into(),
        }
    }

    #[test]
    fn taps_find_paragraphs_with_slop() {
        let ps = vec![para(1, [10.0, 10.0, 100.0, 30.0], "One"), para(2, [10.0, 40.0, 100.0, 60.0], "Two")];
        assert_eq!(hit(&ps, vec2(50.0, 20.0)).map(|p| p.index), Some(1));
        assert_eq!(hit(&ps, vec2(103.0, 62.0)).map(|p| p.index), Some(2), "within 4 pt");
        assert_eq!(hit(&ps, vec2(50.0, 35.0)), None, "between them");
        assert_eq!(hit(&ps, vec2(200.0, 20.0)), None);
        let blank = vec![para(1, [0.0, 0.0, 50.0, 50.0], "  ")];
        assert_eq!(hit(&blank, vec2(10.0, 10.0)), None, "an emptied paragraph is gone");
    }

    #[test]
    fn sizes_snap_even_within_range() {
        assert_eq!(snap_size(11.0), 12.0);
        assert_eq!(snap_size(10.9), 10.0);
        assert_eq!(snap_size(2.0), 6.0);
        assert_eq!(snap_size(90.0), 66.0);
    }

    #[test]
    fn commit_sends_only_changes() {
        assert_eq!(commit("Hello", "Hello"), None);
        assert_eq!(commit("Hello", "Hello!"), Some(ParagraphEdit::text("Hello!")));
        assert_eq!(commit("Hello", ""), Some(ParagraphEdit::text("")), "emptied: deleted");
    }

    #[test]
    fn format_toggles_and_carries_the_draft() {
        let p = para(1, [0.0, 0.0, 10.0, 10.0], "Hi");
        let mut look = Look::of(&p);
        let e = format(&mut look, Format::Bold, "Hi", None).unwrap();
        assert!(look.bold);
        assert_eq!(e, ParagraphEdit { bold: Some(true), ..Default::default() });
        let e = format(&mut look, Format::Italic, "Hi", Some("Hi there")).unwrap();
        assert!(look.italic);
        assert_eq!((e.italic, e.bold, e.text.as_deref()), (Some(true), Some(true), Some("Hi there")));
        assert_eq!(format(&mut look, Format::Color(0x111111), "Hi", None), None, "same colour");
        let e = format(&mut look, Format::Size(17.0), "Hi", Some("Hi")).unwrap();
        assert_eq!((e.size, e.text), (Some(18.0), None), "snapped, draft unchanged");
        let e = format(&mut look, Format::Font(EditFont::Serif), "Hi", None).unwrap();
        assert_eq!((e.font, e.bold, e.italic), (Some(EditFont::Serif), Some(true), Some(true)));
        assert_eq!(look.face("Helvetica"), EditFont::Serif);
        assert_eq!(format(&mut look, Format::Align(EditAlign::Left), "Hi", None), None);
        assert!(format(&mut look, Format::Align(EditAlign::Center), "Hi", None).is_some());
    }

    #[test]
    fn moves_and_rewraps_in_points() {
        assert_eq!(moved(vec2(1.0, 1.0), 2.0), None);
        let e = moved(vec2(20.0, -10.0), 2.0).unwrap();
        assert_eq!(e.offset, Some((10.0, -5.0)));
        let p = para(1, [10.0, 0.0, 110.0, 20.0], "x");
        let e = rewrapped(&p, 20.0, false, 2.0).unwrap();
        assert_eq!((e.width, e.offset), (Some(110.0), None));
        let e = rewrapped(&p, 20.0, true, 2.0).unwrap();
        assert_eq!((e.width, e.offset), (Some(90.0), Some((10.0, 0.0))));
        assert_eq!(rewrapped(&p, -190.0, false, 2.0), None, "too narrow");
        assert_eq!(rewrapped(&p, 1.0, false, 2.0), None);
    }

    #[test]
    fn frames_follow_a_corner() {
        let f = Rect { min: vec2(0.0, 0.0), max: vec2(100.0, 20.0) };
        assert_eq!(resized_frame(f, 10.0, true).min.x, 10.0);
        assert_eq!(resized_frame(f, -30.0, false).max.x, 70.0);
        assert_eq!(resized_frame(f, -200.0, false).max.x, 8.0);
    }
}
