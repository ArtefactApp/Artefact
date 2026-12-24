//! Edit PDF without pixels: which paragraph a tap names, what a commit
//! sends, the look of the paragraph being edited, the format panels' values.
//! Kept apart from drawing so it is tested.

use rust_glass::prelude::*;

use crate::backend::{EditAlign, EditFont, Paragraph, ParagraphEdit, StyleRange, StyleRun};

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
    pub underline: bool,
    pub list: ListStyle,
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
            underline: false,
            list: ListStyle::of(&p.text),
        }
    }

    /// Bold, italic and underline of the paragraph as a whole.
    pub fn flags(&self) -> Flags {
        Flags { bold: self.bold, italic: self.italic, underline: self.underline }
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
    Underline,
    List(ListStyle),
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
        Format::Underline => {
            look.underline = !look.underline;
            e.underline = Some(look.underline);
        }
        Format::List(l) => {
            let now = draft.unwrap_or(original);
            let text = l.apply(now);
            look.list = l;
            if text == now {
                return None;
            }
            e.text = Some(text);
            return Some(e);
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

// ------------------------------------------------------------ lists

/// The List panel's styles (Kotlin `EditLists.kt`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ListStyle {
    #[default]
    None,
    Bullet,
    Dash,
    Number,
    Lower,
    Upper,
    Roman,
}

impl ListStyle {
    pub const ALL: [ListStyle; 7] = [
        ListStyle::None,
        ListStyle::Bullet,
        ListStyle::Dash,
        ListStyle::Number,
        ListStyle::Lower,
        ListStyle::Upper,
        ListStyle::Roman,
    ];

    /// What the panel's button shows.
    pub fn face(self) -> &'static str {
        match self {
            ListStyle::None => "None",
            ListStyle::Bullet => "\u{2022}",
            ListStyle::Dash => "\u{2013}",
            ListStyle::Number => "1.",
            ListStyle::Lower => "a.",
            ListStyle::Upper => "A.",
            ListStyle::Roman => "i.",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ListStyle::None => "List None",
            ListStyle::Bullet => "List Bullet",
            ListStyle::Dash => "List Dash",
            ListStyle::Number => "List Number",
            ListStyle::Lower => "List Lower",
            ListStyle::Upper => "List Upper",
            ListStyle::Roman => "List Roman",
        }
    }

    /// The marker of the `n`th item (from 1), a space after it.
    pub fn marker(self, n: usize) -> String {
        match self {
            ListStyle::None => String::new(),
            ListStyle::Bullet => "\u{2022} ".into(),
            ListStyle::Dash => "\u{2013} ".into(),
            ListStyle::Number => format!("{n}. "),
            ListStyle::Lower => format!("{}. ", letters(n, false)),
            ListStyle::Upper => format!("{}. ", letters(n, true)),
            ListStyle::Roman => format!("{}. ", roman(n)),
        }
    }

    /// The marker at the start of `line`, with its length in bytes.
    fn lead(self, line: &str) -> Option<usize> {
        let (digits, body): (&dyn Fn(char) -> bool, usize) = match self {
            ListStyle::None => return None,
            ListStyle::Bullet => return line.strip_prefix('\u{2022}').and_then(space_after).map(|n| n + 3),
            ListStyle::Dash => return line.strip_prefix('\u{2013}').and_then(space_after).map(|n| n + 3),
            ListStyle::Number => (&|c: char| c.is_ascii_digit(), 3),
            ListStyle::Roman => (&|c: char| "ivxlcdm".contains(c), 7),
            ListStyle::Lower => (&|c: char| c.is_ascii_lowercase(), 2),
            ListStyle::Upper => (&|c: char| c.is_ascii_uppercase(), 2),
        };
        let n = line.chars().take_while(|c| digits(*c)).count();
        if n == 0 || n > body {
            return None;
        }
        let rest = line[n..].strip_prefix('.')?;
        space_after(rest).map(|k| n + 1 + k)
    }

    /// The style `text` is in: every line with words has this style's marker
    /// (numbered ones in order). Tried as the Kotlin panel does.
    pub fn of(text: &str) -> ListStyle {
        let lines: Vec<&str> = text.split('\n').filter(|l| !l.trim().is_empty()).collect();
        if lines.is_empty() {
            return ListStyle::None;
        }
        [ListStyle::Bullet, ListStyle::Dash, ListStyle::Number, ListStyle::Roman, ListStyle::Lower, ListStyle::Upper]
            .into_iter()
            .find(|s| {
                lines.iter().enumerate().all(|(i, l)| match s.lead(l) {
                    Some(n) => match s {
                        ListStyle::Bullet | ListStyle::Dash => true,
                        _ => l[..n].trim_end() == s.marker(i + 1).trim_end(),
                    },
                    None => false,
                })
            })
            .unwrap_or(ListStyle::None)
    }

    /// `text` with every line's old marker taken off and this style's put on;
    /// blank lines stay blank and are not counted.
    pub fn apply(self, text: &str) -> String {
        let mut n = 0;
        text.split('\n')
            .map(|line| {
                let body = strip_marker(line);
                if body.trim().is_empty() {
                    return line.to_string();
                }
                n += 1;
                format!("{}{}", self.marker(n), body)
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// The bytes of whitespace at the start of `s` (at least one).
fn space_after(s: &str) -> Option<usize> {
    let n = s.len() - s.trim_start().len();
    (n > 0 && !s.trim().is_empty()).then_some(n)
}

/// A line without any list marker.
pub fn strip_marker(line: &str) -> &str {
    for s in [
        ListStyle::Bullet,
        ListStyle::Dash,
        ListStyle::Number,
        ListStyle::Roman,
        ListStyle::Lower,
        ListStyle::Upper,
    ] {
        if let Some(n) = s.lead(line) {
            return &line[n..];
        }
    }
    line
}

fn letters(mut n: usize, upper: bool) -> String {
    let mut out = Vec::new();
    while n > 0 {
        n -= 1;
        out.push(b'a' + (n % 26) as u8);
        n /= 26;
    }
    out.reverse();
    let s = String::from_utf8(out).unwrap_or_default();
    if upper { s.to_uppercase() } else { s }
}

fn roman(mut n: usize) -> String {
    let table = [(1000, "m"), (900, "cm"), (500, "d"), (400, "cd"), (100, "c"), (90, "xc"), (50, "l"), (40, "xl"), (10, "x"), (9, "ix"), (5, "v"), (4, "iv"), (1, "i")];
    let mut s = String::new();
    for (v, r) in table {
        while n >= v {
            s.push_str(r);
            n -= v;
        }
    }
    s
}

// ------------------------------------------------------------ partial styles

/// Bold, italic and underline of one character.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Flags {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
}

/// Which of the three a tap changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    Bold,
    Italic,
    Underline,
}

impl Flags {
    pub fn get(self, w: Which) -> bool {
        match w {
            Which::Bold => self.bold,
            Which::Italic => self.italic,
            Which::Underline => self.underline,
        }
    }
    fn put(&mut self, w: Which, on: bool) {
        match w {
            Which::Bold => self.bold = on,
            Which::Italic => self.italic = on,
            Which::Underline => self.underline = on,
        }
    }
    /// The bits the field draws.
    fn bits(self) -> u8 {
        self.bold as u8 | (self.italic as u8) << 1 | (self.underline as u8) << 2
    }
}

/// The style of every character of the text being typed. Follows the typing:
/// text before and after a change keeps its style, typed characters take the
/// style of the character before them (Kotlin `StyleRun.shift`, #127).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Runs {
    chars: Vec<Flags>,
}

impl Runs {
    pub fn uniform(text: &str, f: Flags) -> Runs {
        Runs { chars: vec![f; text.chars().count()] }
    }

    /// From the engine's runs (byte ranges of `text`) over a base style.
    pub fn from_engine(text: &str, base: Flags, runs: &[StyleRun]) -> Runs {
        let mut r = Runs::uniform(text, base);
        for run in runs {
            let (a, b) = (char_at(text, run.start), char_at(text, run.end));
            for f in r.chars.iter_mut().take(b).skip(a) {
                f.bold = run.bold;
                f.italic = run.italic;
            }
        }
        r
    }

    pub fn len(&self) -> usize {
        self.chars.len()
    }

    pub fn is_empty(&self) -> bool {
        self.chars.is_empty()
    }

    /// The text changed from `old` to `new` by a typed edit: keeps the styles
    /// of what stayed and gives new characters the style next to them.
    pub fn sync(&mut self, old: &str, new: &str, fallback: Flags) {
        if old == new {
            return;
        }
        if self.chars.len() != old.chars().count() {
            *self = Runs::uniform(new, fallback);
            return;
        }
        let o: Vec<char> = old.chars().collect();
        let n: Vec<char> = new.chars().collect();
        let mut pre = o.iter().zip(&n).take_while(|(a, b)| a == b).count();
        let max_suf = o.len().min(n.len()) - pre;
        let suf = o.iter().rev().zip(n.iter().rev()).take(max_suf).take_while(|(a, b)| a == b).count();
        // A change inside a run keeps its characters: slide the cut to the end.
        pre = pre.min(o.len() - suf).min(n.len() - suf);
        let fill = if pre > 0 {
            self.chars[pre - 1]
        } else if o.len() > suf {
            self.chars[pre.min(self.chars.len() - 1)]
        } else {
            self.chars.get(pre).copied().unwrap_or(fallback)
        };
        let mut out = Vec::with_capacity(n.len());
        out.extend_from_slice(&self.chars[..pre]);
        out.extend(std::iter::repeat_n(fill, n.len() - pre - suf));
        out.extend_from_slice(&self.chars[o.len() - suf..]);
        self.chars = out;
    }

    /// Every character of the bytes `a..b` has the flag (a bare caret: none).
    pub fn all(&self, text: &str, a: usize, b: usize, w: Which) -> bool {
        let (a, b) = (char_at(text, a), char_at(text, b));
        a < b && self.chars.iter().take(b).skip(a).all(|f| f.get(w))
    }

    /// Sets or clears the flag on the bytes `a..b`.
    pub fn set(&mut self, text: &str, a: usize, b: usize, w: Which, on: bool) {
        let (a, b) = (char_at(text, a), char_at(text, b));
        for f in self.chars.iter_mut().take(b).skip(a) {
            f.put(w, on);
        }
    }

    /// The whole paragraph.
    pub fn set_all(&mut self, w: Which, on: bool) {
        for f in &mut self.chars {
            f.put(w, on);
        }
    }

    /// Whether any character differs from the paragraph's own style.
    pub fn is_plain(&self, base: Flags) -> bool {
        self.chars.iter().all(|f| *f == base)
    }

    /// The stretches that differ from the paragraph's own style, as the engine
    /// takes them (byte ranges of `text`).
    pub fn ranges(&self, text: &str, base: Flags) -> Vec<StyleRange> {
        let mut out: Vec<StyleRange> = Vec::new();
        let mut at = 0;
        for (i, c) in text.chars().enumerate() {
            let end = at + c.len_utf8();
            if let Some(f) = self.chars.get(i).filter(|f| **f != base) {
                match out.last_mut() {
                    Some(r) if r.end == at && (r.bold, r.italic, r.underline) == (f.bold, f.italic, f.underline) => {
                        r.end = end
                    }
                    _ => out.push(StyleRange {
                        start: at,
                        end,
                        bold: f.bold,
                        italic: f.italic,
                        underline: f.underline,
                        font: None,
                    }),
                }
            }
            at = end;
        }
        out
    }

    /// Every stretch of `text` with its style, for a text whose styles were
    /// changed by hand (the engine then holds nothing of the old ones).
    pub fn all_ranges(&self, text: &str) -> Vec<StyleRange> {
        let mut out: Vec<StyleRange> = Vec::new();
        let mut at = 0;
        for (i, c) in text.chars().enumerate() {
            let end = at + c.len_utf8();
            let f = self.chars.get(i).copied().unwrap_or_default();
            match out.last_mut() {
                Some(r) if (r.bold, r.italic, r.underline) == (f.bold, f.italic, f.underline) => r.end = end,
                _ => out.push(StyleRange { start: at, end, bold: f.bold, italic: f.italic, underline: f.underline, font: None }),
            }
            at = end;
        }
        out
    }

    /// Every character's style as (start, end, bits) byte ranges, for the
    /// field: bit 1 bold, 2 italic, 4 underline.
    pub fn marks(&self, text: &str) -> Vec<(usize, usize, u8)> {
        let mut out: Vec<(usize, usize, u8)> = Vec::new();
        let mut at = 0;
        for (i, c) in text.chars().enumerate() {
            let end = at + c.len_utf8();
            let bits = self.chars.get(i).map_or(0, |f| f.bits());
            match out.last_mut() {
                Some(m) if m.2 == bits && m.1 == at => m.1 = end,
                _ => out.push((at, end, bits)),
            }
            at = end;
        }
        out
    }

    /// The styles after the list markers of every line changed from `old` to
    /// `new`: each line's words keep theirs, a marker takes its first word's.
    pub fn relist(&mut self, old: &str, new: &str, fallback: Flags) {
        let (ol, nl): (Vec<&str>, Vec<&str>) = (old.split('\n').collect(), new.split('\n').collect());
        if ol.len() != nl.len() || self.chars.len() != old.chars().count() {
            *self = Runs::uniform(new, fallback);
            return;
        }
        let mut out = Vec::with_capacity(new.chars().count());
        let mut at = 0;
        for (o, n) in ol.iter().zip(&nl) {
            let oc = o.chars().count();
            let line = &self.chars[at..at + oc];
            let body = strip_marker(o).chars().count();
            let words = &line[oc - body..];
            let lead = words.first().or(line.first()).copied().unwrap_or(fallback);
            let nb = strip_marker(n).chars().count();
            let marker = n.chars().count() - nb;
            out.extend(std::iter::repeat_n(lead, marker));
            if body == 0 {
                out.extend(std::iter::repeat_n(lead, nb));
            } else {
                out.extend_from_slice(words);
            }
            at += oc + 1;
            if at <= self.chars.len() && out.len() < new.chars().count() {
                out.push(Flags::default());
                // The newline between lines takes the style of the line.
                if let Some(l) = out.len().checked_sub(2).and_then(|i| out.get(i)).copied() {
                    let k = out.len() - 1;
                    out[k] = l;
                }
            }
        }
        out.truncate(new.chars().count());
        while out.len() < new.chars().count() {
            out.push(fallback);
        }
        self.chars = out;
    }
}

/// The character index of byte `b` of `text`.
pub fn char_at(text: &str, b: usize) -> usize {
    let b = b.min(text.len());
    text.char_indices().take_while(|(i, _)| *i < b).count()
}

/// The first place the words of `picked` follow each other in `text`, with
/// any whitespace between them: byte range. (Kotlin `boldSelection`.)
pub fn find_words(text: &str, picked: &str) -> Option<(usize, usize)> {
    let words: Vec<&str> = picked.split_whitespace().collect();
    let first = *words.first()?;
    let mut from = 0;
    while let Some(rel) = text[from..].find(first) {
        let start = from + rel;
        let mut at = start + first.len();
        let mut ok = true;
        for w in &words[1..] {
            let rest = &text[at..];
            let gap = rest.len() - rest.trim_start().len();
            if gap == 0 || !rest[gap..].starts_with(w) {
                ok = false;
                break;
            }
            at += gap + w.len();
        }
        if ok {
            return Some((start, at));
        }
        from = start + first.len().max(1);
        while !text.is_char_boundary(from) {
            from += 1;
        }
    }
    None
}

/// Bold for the words of a reading selection (#127): the paragraph under the
/// first selected rectangle (2 pt of slack) that holds them, else any that
/// does; toggled bold, un-bold if all of it already was. Returns the page's
/// paragraph index with the edit.
pub fn bold_selection(paras: &[Paragraph], picked: &str, first: Vec2) -> Option<(u32, ParagraphEdit)> {
    let inside = |p: &Paragraph| pt_rect(p).expand(2.0).contains(first);
    let has = |p: &&Paragraph| find_words(&p.text, picked).is_some();
    let para = paras.iter().filter(|p| inside(p)).find(has).or_else(|| paras.iter().find(has))?;
    let (a, b) = find_words(&para.text, picked)?;
    let base = Flags { bold: para.bold, italic: para.italic, underline: false };
    let mut runs = Runs::from_engine(&para.text, base, &para.runs);
    let on = !runs.all(&para.text, a, b, Which::Bold);
    runs.set(&para.text, a, b, Which::Bold, on);
    Some((
        para.index,
        ParagraphEdit { text: Some(para.text.clone()), ranges: runs.ranges(&para.text, base), ..Default::default() },
    ))
}

// ------------------------------------------------------------ paper

/// The page's own colour just outside a paragraph (4 pt up and left of its
/// box), sampled from a thumbnail of the page, as 0xRRGGBB; nothing when the
/// pixel is clear.
pub fn paper_at(img: &crate::backend::Image, page: Vec2, rect: Rect) -> Option<u32> {
    if img.width == 0 || img.height == 0 || page.x <= 0.0 || page.y <= 0.0 {
        return None;
    }
    let x = (((rect.min.x - 4.0) / page.x) * img.width as f32).clamp(0.0, img.width as f32 - 1.0) as usize;
    let y = (((rect.min.y - 4.0) / page.y) * img.height as f32).clamp(0.0, img.height as f32 - 1.0) as usize;
    let i = (y * img.width as usize + x) * 4;
    let px = img.rgba.get(i..i + 4)?;
    (px[3] > 200).then(|| (px[0] as u32) << 16 | (px[1] as u32) << 8 | px[2] as u32)
}

// ------------------------------------------------------------ pictures

/// A move of a picture by `screen` points (`None` under [`MIN_DRAG`]): the
/// new full placement, in page points.
pub fn pic_moved(rect: crate::backend::PtRect, screen: Vec2, scale: f32) -> Option<crate::backend::PtRect> {
    if screen.length() <= MIN_DRAG || scale <= 0.0 {
        return None;
    }
    let d = screen / scale;
    Some(crate::backend::PtRect::new(rect.x0 + d.x, rect.y0 + d.y, rect.x1 + d.x, rect.y1 + d.y))
}

/// The scale of a picture whose corner was dragged `dx` screen points
/// sideways (`left` for the left corners, which grow when dragged left): 0.1
/// to 10 times (Kotlin).
pub fn pic_scale(width: f32, dx: f32, left: bool) -> f32 {
    if width <= 0.0 {
        return 1.0;
    }
    ((width + if left { -dx } else { dx }) / width).clamp(0.1, 10.0)
}

/// The placement after a corner drag: scaled about the opposite corner, the
/// shape kept. `corner` 0..4 is top-left, top-right, bottom-left,
/// bottom-right. `None` for a change under 2 percent.
pub fn pic_resized(rect: crate::backend::PtRect, corner: usize, scale: f32) -> Option<crate::backend::PtRect> {
    if (scale - 1.0).abs() < 0.02 {
        return None;
    }
    let (w, h) = (rect.width() * scale, rect.height() * scale);
    let (x0, x1) = if corner % 2 == 0 { (rect.x1 - w, rect.x1) } else { (rect.x0, rect.x0 + w) };
    let (y0, y1) = if corner < 2 { (rect.y1 - h, rect.y1) } else { (rect.y0, rect.y0 + h) };
    Some(crate::backend::PtRect::new(x0, y0, x1, y1))
}

/// Where a new picture of `px` pixels goes: a third of the page width wide
/// (height by its shape, at most half the page), centred on `at`, kept on the
/// page (Kotlin `addImageAt`).
pub fn new_picture_rect(page: Vec2, at: Vec2, px: (u32, u32)) -> [f32; 4] {
    let aspect = if px.0 == 0 { 1.0 } else { px.1 as f32 / px.0 as f32 };
    let mut w = page.x / 3.0;
    let mut h = w * aspect;
    if h > page.y / 2.0 {
        h = page.y / 2.0;
        w = h / aspect.max(0.01);
    }
    let x0 = (at.x - w / 2.0).clamp(0.0, (page.x - w).max(0.0));
    let y0 = (at.y - h / 2.0).clamp(0.0, (page.y - h).max(0.0));
    [x0, y0, x0 + w, y0 + h]
}

/// The topmost picture whose visible part holds the point (the last listed).
pub fn image_hit(images: &[crate::backend::PageImage], pt: Vec2) -> Option<crate::backend::PageImage> {
    images.iter().rev().find(|i| i.hit(pt.x, pt.y)).copied()
}

/// The picture whose centre is nearest `to` (a picture is found again after
/// its number changed).
pub fn image_near(images: &[crate::backend::PageImage], to: Vec2) -> Option<crate::backend::PageImage> {
    let centre = |i: &crate::backend::PageImage| vec2((i.rect.x0 + i.rect.x1) / 2.0, (i.rect.y0 + i.rect.y1) / 2.0);
    images
        .iter()
        .min_by(|a, b| (centre(a) - to).length().total_cmp(&(centre(b) - to).length()))
        .filter(|i| (centre(i) - to).length() < 60.0)
        .copied()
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
            runs: Vec::new(),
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

    #[test]
    fn lists_apply_and_detect() {
        let t = "one\ntwo\n\nthree";
        let n = ListStyle::Number.apply(t);
        assert_eq!(n, "1. one\n2. two\n\n3. three");
        assert_eq!(ListStyle::of(&n), ListStyle::Number);
        let b = ListStyle::Bullet.apply(&n);
        assert_eq!(b, "\u{2022} one\n\u{2022} two\n\n\u{2022} three");
        assert_eq!(ListStyle::of(&b), ListStyle::Bullet);
        assert_eq!(ListStyle::None.apply(&b), t);
        assert_eq!(ListStyle::of(t), ListStyle::None);
        assert_eq!(ListStyle::Roman.apply("a\nb\nc\nd"), "i. a\nii. b\niii. c\niv. d");
        assert_eq!(ListStyle::of("i. a\nii. b"), ListStyle::Roman);
        assert_eq!(ListStyle::Lower.marker(27), "aa. ");
        assert_eq!(ListStyle::Upper.marker(2), "B. ");
        assert_eq!(ListStyle::of("2. a\n1. b"), ListStyle::None);
    }

    #[test]
    fn runs_follow_typing() {
        let base = Flags::default();
        let mut r = Runs::uniform("one two", base);
        r.set("one two", 4, 7, Which::Bold, true);
        assert!(r.all("one two", 4, 7, Which::Bold));
        assert!(!r.all("one two", 0, 7, Which::Bold));
        r.sync("one two", "one big two", base);
        assert_eq!(r.len(), 11);
        assert!(r.all("one big two", 8, 11, Which::Bold));
        let mut r = Runs::uniform("ab", base);
        r.set("ab", 0, 2, Which::Italic, true);
        r.sync("ab", "aXb", base);
        assert!(r.all("aXb", 0, 3, Which::Italic));
        r.sync("aXb", "ab", base);
        assert_eq!(r.len(), 2);
    }

    #[test]
    fn runs_make_ranges() {
        let base = Flags::default();
        let mut r = Runs::uniform("one two", base);
        assert!(r.is_plain(base));
        assert!(r.ranges("one two", base).is_empty());
        r.set("one two", 4, 7, Which::Bold, true);
        r.set("one two", 4, 7, Which::Underline, true);
        let rg = r.ranges("one two", base);
        assert_eq!(rg.len(), 1);
        assert_eq!((rg[0].start, rg[0].end, rg[0].bold, rg[0].underline), (4, 7, true, true));
        assert_eq!(r.marks("one two"), vec![(0, 4, 0), (4, 7, 5)]);
        let bold = Flags { bold: true, ..base };
        let mut r = Runs::uniform("ab cd", bold);
        r.set("ab cd", 0, 2, Which::Bold, false);
        let rg = r.ranges("ab cd", bold);
        assert_eq!((rg[0].start, rg[0].end, rg[0].bold), (0, 2, false));
        let mut r = Runs::uniform("é x", base);
        r.set("é x", 3, 4, Which::Italic, true);
        assert_eq!(r.ranges("é x", base)[0].start, 3);
    }

    #[test]
    fn runs_from_engine() {
        let base = Flags::default();
        let runs = [StyleRun { start: 6, end: 11, bold: true, italic: false }];
        let r = Runs::from_engine("hello world", base, &runs);
        assert!(r.all("hello world", 6, 11, Which::Bold));
        assert!(!r.all("hello world", 0, 5, Which::Bold));
    }

    #[test]
    fn relist_keeps_word_styles() {
        let base = Flags::default();
        let old = "ab\ncd";
        let mut r = Runs::uniform(old, base);
        r.set(old, 3, 5, Which::Bold, true);
        let new = ListStyle::Number.apply(old);
        r.relist(old, &new, base);
        assert_eq!(r.len(), new.chars().count());
        assert!(r.all(&new, 8, 10, Which::Bold), "{new:?}");
        assert!(!r.all(&new, 0, 5, Which::Bold));
    }

    #[test]
    fn finds_selected_words() {
        assert_eq!(find_words("the quick  brown fox", "quick brown"), Some((4, 16)));
        assert_eq!(find_words("the quick brown", "brown quick"), None);
        assert_eq!(find_words("aquick quick", "quick"), Some((1, 6)));
    }

    #[test]
    fn bold_from_selection_toggles() {
        let mut p = para(3, [10.0, 10.0, 200.0, 40.0], "the quick brown fox");
        let (i, e) = bold_selection(&[p.clone()], "quick brown", vec2(50.0, 20.0)).expect("found");
        assert_eq!(i, 3);
        assert_eq!((e.ranges[0].start, e.ranges[0].end, e.ranges[0].bold), (4, 15, true));
        p.runs = vec![StyleRun { start: 4, end: 15, bold: true, italic: false }];
        let (_, e) = bold_selection(&[p], "quick brown", vec2(50.0, 20.0)).expect("found");
        assert!(e.ranges.is_empty());
        assert!(bold_selection(&[], "x", Vec2::ZERO).is_none());
    }

    #[test]
    fn paper_is_sampled_outside_the_box() {
        let mut rgba = vec![255u8; 10 * 10 * 4];
        // A cream pixel at (2, 2) of a 10 by 10 thumbnail of a 100 pt page.
        let i = (2 * 10 + 2) * 4;
        rgba[i..i + 4].copy_from_slice(&[250, 240, 220, 255]);
        let img = crate::backend::Image { width: 10, height: 10, rgba };
        let r = Rect { min: vec2(30.0, 30.0), max: vec2(60.0, 40.0) };
        assert_eq!(paper_at(&img, vec2(100.0, 100.0), r), Some(0xfaf0dc));
        assert_eq!(paper_at(&img, Vec2::ZERO, r), None);
    }

    #[test]
    fn picture_geometry() {
        use crate::backend::{PageImage, PtRect};
        let r = PtRect::new(100.0, 100.0, 200.0, 150.0);
        let m = pic_moved(r, vec2(20.0, 10.0), 2.0).unwrap();
        assert_eq!((m.x0, m.y0, m.x1, m.y1), (110.0, 105.0, 210.0, 155.0));
        assert!(pic_moved(r, vec2(1.0, 1.0), 1.0).is_none());
        assert_eq!(pic_scale(100.0, 100.0, false), 2.0);
        assert_eq!(pic_scale(100.0, 1000.0, false), 10.0);
        assert_eq!(pic_scale(100.0, -100.0, true), 2.0);
        let b = pic_resized(r, 3, 2.0).unwrap();
        assert_eq!((b.x0, b.y0, b.x1, b.y1), (100.0, 100.0, 300.0, 200.0));
        let tl = pic_resized(r, 0, 2.0).unwrap();
        assert_eq!((tl.x1, tl.y1, tl.x0, tl.y0), (200.0, 150.0, 0.0, 50.0));
        assert!(pic_resized(r, 3, 1.01).is_none());
        let n = new_picture_rect(vec2(600.0, 800.0), vec2(5.0, 5.0), (100, 50));
        assert_eq!(n, [0.0, 0.0, 200.0, 100.0]);
        let tall = new_picture_rect(vec2(600.0, 800.0), vec2(300.0, 400.0), (10, 100));
        assert!(tall[3] - tall[1] <= 400.01);
        let img = |i, x0, x1| PageImage {
            index: i,
            rect: PtRect::new(x0, 0.0, x1, 50.0),
            visible: PtRect::new(x0, 0.0, x1, 50.0),
            form: false,
        };
        let list = [img(1, 0.0, 100.0), img(2, 50.0, 150.0)];
        assert_eq!(image_hit(&list, vec2(70.0, 10.0)).unwrap().index, 2);
        assert_eq!(image_hit(&list, vec2(10.0, 10.0)).unwrap().index, 1);
        assert_eq!(image_near(&list, vec2(100.0, 25.0)).unwrap().index, 2);
        assert!(image_near(&list, vec2(900.0, 900.0)).is_none());
    }
}
