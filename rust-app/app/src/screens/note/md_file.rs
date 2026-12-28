//! A Markdown file (.md) read as a note (#136): its text cut into a flat list
//! of blocks the page draws one after another (headings, paragraphs, list
//! items with their round task ticks, quotes, code, tables, pictures, rules),
//! and edits that change only the bytes of the block they touch.
//!
//! The same model as the engine's `markdown` module (which is private to the
//! engine crate): nothing is kept between calls. Every edit takes the file's
//! text and gives back the text with its blocks read again, so the screen
//! holds one string. A block's `edit` is its own Markdown (a paragraph's words
//! with their `**`, an item's words after its marker and box, a code block's
//! code); writing it back splices those bytes in place, and everything else in
//! the file stays byte for byte as it was.
//!
//! The reading is line based: ATX and underlined headings, paragraphs, `-`,
//! `*`, `+` and `1.` / `1)` items (nested by indent, `[ ]` / `[x]` tasks),
//! `>` quotes, fenced and indented code, GitHub tables, a picture on a line of
//! its own, rules, HTML and front matter (shown as written). In the words:
//! `**bold**`, `*italic*`, `~~struck~~`, `` `code` ``, `[links](url)`,
//! `<autolinks>` and `\` escapes.

/// What a block is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `#` to `######`, or an underlined title; `level` says which.
    Heading,
    Paragraph,
    /// A list item, a task when `checked` is set.
    Item,
    /// A `>` quote, drawn and written as a whole.
    Quote,
    /// Fenced or indented code; `lang` is the fence's language.
    Code,
    /// A GitHub table: `cells`, `columns`, `aligns`.
    Table,
    /// A paragraph holding one picture only: `src`, `alt`.
    Image,
    /// A thematic break (`---`).
    Rule,
    /// HTML or front matter, shown as it is written.
    Raw,
}

/// A table column's alignment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    None,
    Left,
    Center,
    Right,
}

/// Which way a block reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Ltr,
    Rtl,
}

/// A run of words drawn one way.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Span {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
    pub strike: bool,
    /// Where a link goes.
    pub link: Option<String>,
}

/// One table cell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cell {
    pub row: usize,
    pub col: usize,
    pub header: bool,
    pub spans: Vec<Span>,
}

/// How a block's `edit` goes back into the file.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Write {
    /// Spliced over `edit_at`; continuation lines indented by `indent`. When
    /// `edit_at` is empty: `space` puts a space after a marker that has none,
    /// `before` / `after` a line ending around new code.
    Inline { indent: usize, space: bool, before: bool, after: bool },
    /// The whole lines again, each after `lead` and `> `.
    Quote { lead: String },
    /// The whole lines again, as written, after `indent` spaces.
    Whole { indent: usize },
}

/// The marker of a list item, to write another one like it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Mark {
    /// The spaces before the marker.
    lead: String,
    /// `-`, `*`, `+`, or the number's delimiter (`.` or `)`).
    bullet: char,
    /// A blank line before the item: the list is loose.
    loose: bool,
}

/// One block of the page, in reading order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub kind: Kind,
    /// A heading's level, 1 to 6 (0 for other blocks).
    pub level: u8,
    /// How many lists it sits in: 0 at the left margin (an item of a
    /// top-level list too).
    pub depth: u32,
    /// Which way it reads, when a `<div dir="rtl">` (or `ltr`) wraps it.
    pub dir: Option<Dir>,
    /// What it shows: the words with their styles (code: one span).
    pub spans: Vec<Span>,
    /// A task's box: ticked or not; `None` for anything else.
    pub checked: Option<bool>,
    /// An ordered item's number.
    pub number: Option<u64>,
    pub lang: String,
    /// A picture's path or address and its words.
    pub src: String,
    pub alt: String,
    pub columns: usize,
    pub aligns: Vec<Align>,
    pub cells: Vec<Cell>,
    /// The block's own Markdown as the editor shows it.
    pub edit: String,
    /// The whole lines it covers in the file: the start of the first, the end
    /// of the last (before its line ending).
    pub range: (usize, usize),
    edit_at: (usize, usize),
    write: Write,
    /// The byte of a task's `[`.
    task: Option<usize>,
    mark: Option<Mark>,
}

impl Block {
    fn new(kind: Kind, range: (usize, usize)) -> Block {
        Block {
            kind,
            level: 0,
            depth: 0,
            dir: None,
            spans: Vec::new(),
            checked: None,
            number: None,
            lang: String::new(),
            src: String::new(),
            alt: String::new(),
            columns: 0,
            aligns: Vec::new(),
            cells: Vec::new(),
            edit: String::new(),
            range,
            edit_at: range,
            write: Write::Whole { indent: 0 },
            task: None,
            mark: None,
        }
    }

    /// Its words in reading order, for sharing or a preview.
    pub fn plain(&self) -> String {
        match self.kind {
            Kind::Table => {
                let mut rows: Vec<Vec<&Cell>> = Vec::new();
                for c in &self.cells {
                    while rows.len() <= c.row {
                        rows.push(Vec::new());
                    }
                    rows[c.row].push(c);
                }
                rows.iter()
                    .map(|r| r.iter().map(|c| words(&c.spans)).collect::<Vec<_>>().join("   "))
                    .collect::<Vec<_>>()
                    .join("\n")
            }
            Kind::Image => self.alt.clone(),
            Kind::Rule => String::new(),
            _ => words(&self.spans),
        }
    }

    /// A plain paragraph: the toolbar offers Heading for it.
    pub fn is_paragraph(&self) -> bool {
        self.kind == Kind::Paragraph
    }
}

/// The words of some spans, without their styles.
pub fn words(spans: &[Span]) -> String {
    spans.iter().map(|s| s.text.as_str()).collect()
}

/// A Markdown file read: its text and its blocks. `focus` is the block an
/// edit made or touched.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Doc {
    pub source: String,
    pub blocks: Vec<Block>,
    pub focus: Option<usize>,
}

pub type Result<T> = std::result::Result<T, String>;

// ------------------------------------------------------------------ lines

#[derive(Clone, Copy)]
struct Line<'a> {
    start: usize,
    end: usize,
    text: &'a str,
}

fn lines(src: &str) -> Vec<Line<'_>> {
    let mut out = Vec::new();
    let mut at = if src.starts_with('\u{feff}') { 3 } else { 0 };
    while at <= src.len() {
        let rest = &src[at..];
        let len = rest.find('\n').unwrap_or(rest.len());
        let text = rest[..len].strip_suffix('\r').unwrap_or(&rest[..len]);
        out.push(Line { start: at, end: at + text.len(), text });
        if len == rest.len() {
            break;
        }
        at += len + 1;
    }
    // A file that ends with its line ending has no empty line after it.
    if out.len() > 1 && out.last().is_some_and(|l| l.text.is_empty() && l.start == src.len()) {
        out.pop();
    }
    out
}

fn blank(t: &str) -> bool {
    t.trim().is_empty()
}

/// How far in a line's text starts, in columns (a tab to the next stop of 4),
/// and in bytes.
fn lead(t: &str) -> (usize, usize) {
    let mut col = 0;
    for (i, c) in t.char_indices() {
        match c {
            ' ' => col += 1,
            '\t' => col += 4 - col % 4,
            _ => return (col, i),
        }
    }
    (col, t.len())
}

/// The bytes of `t` after at most `cols` columns of its leading whitespace.
fn after_cols(t: &str, cols: usize) -> usize {
    let mut col = 0;
    for (i, c) in t.char_indices() {
        if col >= cols {
            return i;
        }
        match c {
            ' ' => col += 1,
            '\t' => col += 4 - col % 4,
            _ => return i,
        }
    }
    t.len()
}

fn eol(src: &str) -> &'static str {
    if src.contains("\r\n") { "\r\n" } else { "\n" }
}

// ------------------------------------------------------------ block starts

/// A fence: its character, its length, its language.
fn fence(t: &str) -> Option<(char, usize, String)> {
    let (col, b) = lead(t);
    if col > 3 {
        return None;
    }
    let rest = &t[b..];
    let c = rest.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let n = rest.chars().take_while(|x| *x == c).count();
    if n < 3 {
        return None;
    }
    let info = rest[n..].trim();
    if c == '`' && info.contains('`') {
        return None;
    }
    Some((c, n, info.split_whitespace().next().unwrap_or("").to_string()))
}

/// An ATX heading: its level and where its words are in `t`.
fn atx(t: &str) -> Option<(u8, usize, usize)> {
    let (col, b) = lead(t);
    if col > 3 {
        return None;
    }
    let rest = &t[b..];
    let n = rest.bytes().take_while(|x| *x == b'#').count();
    if !(1..=6).contains(&n) {
        return None;
    }
    let after = &rest[n..];
    if !(after.is_empty() || after.starts_with(' ') || after.starts_with('\t')) {
        return None;
    }
    let from = b + n + (after.len() - after.trim_start().len());
    // The words end before a closing run of `#` and the spaces round it.
    let mut words = t[from..].trim_end();
    let closing = words.trim_end_matches('#');
    if closing.len() < words.len() && (closing.is_empty() || closing.ends_with(' ') || closing.ends_with('\t')) {
        words = closing.trim_end();
    }
    Some((n as u8, from, from + words.len()))
}

fn is_rule(t: &str) -> bool {
    let (col, b) = lead(t);
    if col > 3 {
        return false;
    }
    let rest: Vec<char> = t[b..].chars().filter(|c| !c.is_whitespace()).collect();
    rest.len() >= 3 && matches!(rest[0], '-' | '*' | '_') && rest.iter().all(|c| *c == rest[0])
}

/// An underline that makes the paragraph above a heading: its level.
fn setext(t: &str) -> Option<u8> {
    let (col, b) = lead(t);
    if col > 3 {
        return None;
    }
    let rest = t[b..].trim_end();
    if !rest.is_empty() && rest.chars().all(|c| c == '=') {
        Some(1)
    } else if !rest.is_empty() && rest.chars().all(|c| c == '-') {
        Some(2)
    } else {
        None
    }
}

fn is_quote(t: &str) -> bool {
    let (col, b) = lead(t);
    col <= 3 && t[b..].starts_with('>')
}

fn is_html(t: &str) -> bool {
    let (col, b) = lead(t);
    if col > 3 {
        return false;
    }
    let rest = &t[b..];
    let mut c = rest.chars();
    c.next() == Some('<') && c.next().is_some_and(|x| x.is_ascii_alphabetic() || x == '/' || x == '!' || x == '?')
}

/// A list item's start.
struct ItemStart {
    /// The marker's column and the column its words start at.
    marker_col: usize,
    content_col: usize,
    /// The bytes of the marker's lead, and where the words start.
    lead: usize,
    text: usize,
    bullet: char,
    number: Option<u64>,
    /// A task's box: ticked, and the byte of its `[`.
    task: Option<(bool, usize)>,
}

fn item(t: &str) -> Option<ItemStart> {
    let (col, b) = lead(t);
    let rest = &t[b..];
    let bytes = rest.as_bytes();
    let (bullet, number, len) = match bytes.first()? {
        b'-' | b'*' | b'+' => (bytes[0] as char, None, 1),
        b'0'..=b'9' => {
            let digits = bytes.iter().take_while(|x| x.is_ascii_digit()).count();
            let d = *bytes.get(digits)?;
            if digits > 9 || !(d == b'.' || d == b')') {
                return None;
            }
            (d as char, rest[..digits].parse::<u64>().ok(), digits + 1)
        }
        _ => return None,
    };
    let after = &rest[len..];
    if !(after.is_empty() || after.starts_with(' ') || after.starts_with('\t')) {
        return None;
    }
    let gap = after.len() - after.trim_start().len();
    // More than four spaces: the words are indented code, one space is the gap.
    let gap = if gap > 4 || after.trim().is_empty() { gap.min(1) } else { gap };
    let mut text = b + len + gap;
    let content_col = col + len + gap.max(1);
    let mut task = None;
    let words = &t[text..];
    let wb = words.as_bytes();
    if wb.len() >= 3
        && wb[0] == b'['
        && matches!(wb[1], b' ' | b'x' | b'X')
        && wb[2] == b']'
        && (wb.len() == 3 || matches!(wb[3], b' ' | b'\t'))
    {
        task = Some((wb[1] != b' ', text));
        text += 3 + usize::from(wb.len() > 3);
    }
    Some(ItemStart { marker_col: col, content_col, lead: b, text, bullet, number, task })
}

/// A table's separator row: the columns' alignments.
fn table_sep(t: &str) -> Option<Vec<Align>> {
    let s = t.trim();
    if !s.contains('-') || !s.chars().all(|c| matches!(c, '|' | ':' | '-' | ' ' | '\t')) {
        return None;
    }
    let cells = row_cells(s);
    if cells.is_empty() {
        return None;
    }
    cells
        .iter()
        .map(|c| {
            let c = c.trim();
            if c.is_empty() || !c.trim_matches(':').chars().all(|x| x == '-') || !c.contains('-') {
                return None;
            }
            Some(match (c.starts_with(':'), c.ends_with(':')) {
                (true, true) => Align::Center,
                (true, false) => Align::Left,
                (false, true) => Align::Right,
                _ => Align::None,
            })
        })
        .collect()
}

/// A table row's cells, without the pipes round it (`\|` and pipes in code
/// stay in their cell).
fn row_cells(row: &str) -> Vec<String> {
    let s = row.trim();
    let s = s.strip_prefix('|').unwrap_or(s);
    let s = if s.ends_with('|') && !s.ends_with("\\|") { &s[..s.len() - 1] } else { s };
    let mut out = vec![String::new()];
    let mut code = false;
    let mut esc = false;
    for c in s.chars() {
        if esc {
            if c != '|' {
                out.last_mut().map(|x| x.push('\\'));
            }
            out.last_mut().map(|x| x.push(c));
            esc = false;
            continue;
        }
        match c {
            '\\' => esc = true,
            '`' => {
                code = !code;
                out.last_mut().map(|x| x.push(c));
            }
            '|' if !code => out.push(String::new()),
            _ => {
                out.last_mut().map(|x| x.push(c));
            }
        }
    }
    out
}

/// Whether the line starts a block of its own (and so ends a paragraph).
fn interrupts(t: &str) -> bool {
    atx(t).is_some() || fence(t).is_some() || is_quote(t) || is_rule(t) || is_html(t) || item(t).is_some_and(|i| i.marker_col <= 3 && !t[i.text..].trim().is_empty() || i.task.is_some())
}

// ------------------------------------------------------------------ reading

/// An open list item: where its words start, its marker, the next number.
struct Open {
    marker_col: usize,
    content_col: usize,
    next: u64,
    bullet: char,
}

/// What a line of nothing but one HTML tag says about the direction of the blocks it wraps:
/// `Some((dir, false))` for `<div dir="rtl">`, `Some((_, true))` for `</div>`; None for
/// anything else, so an ordinary HTML block is left as written.
fn dir_tag(t: &str) -> Option<(Dir, bool)> {
    let (close, rest) = match t.strip_prefix("</") {
        Some(r) => (true, r),
        None => (false, t.strip_prefix('<')?),
    };
    let name_end = rest.find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(rest.len());
    let name = rest.get(..name_end)?.to_ascii_lowercase();
    if !matches!(name.as_str(), "div" | "p" | "section" | "article" | "main" | "blockquote" | "center" | "span" | "font") {
        return None;
    }
    let tail = rest.get(name_end..)?.trim();
    if !tail.ends_with('>') {
        return None;
    }
    if close {
        return (tail == ">").then_some((Dir::Ltr, true));
    }
    let attrs = tail.get(..tail.len() - 1)?.to_ascii_lowercase();
    let mut at = 0;
    while let Some(k) = attrs.get(at..)?.find("dir") {
        let i = at + k;
        let bare = i == 0 || !(attrs.as_bytes()[i - 1].is_ascii_alphanumeric() || attrs.as_bytes()[i - 1] == b'-');
        let r = attrs.get(i + 3..)?.trim_start();
        if bare && let Some(v) = r.strip_prefix('=') {
            let v = v.trim_start().trim_start_matches(['"', '\'']);
            if v.starts_with("rtl") {
                return Some((Dir::Rtl, false));
            }
            if v.starts_with("ltr") {
                return Some((Dir::Ltr, false));
            }
        }
        at = i + 3;
    }
    None
}

/// The direction the tags at `marks` give the block that starts at byte `at`.
fn dir_at(marks: &[(usize, Option<Dir>)], at: usize) -> Option<Dir> {
    let mut open: Vec<Dir> = Vec::new();
    for (start, d) in marks {
        if *start > at {
            break;
        }
        match d {
            Some(d) => open.push(*d),
            None => {
                open.pop();
            }
        }
    }
    open.pop()
}

fn read(src: &str) -> Vec<Block> {
    let ls = lines(src);
    let mut out: Vec<Block> = Vec::new();
    let mut open: Vec<Open> = Vec::new();
    let mut after_blank = true;
    let mut i = 0;
    // the `<div dir=…>` tags in the file, by the byte they start at
    let mut marks: Vec<(usize, Option<Dir>)> = Vec::new();

    // Front matter: `---` on the first line to a closing `---` or `...`.
    if ls.first().is_some_and(|l| l.text.trim_end() == "---")
        && let Some(z) = ls.iter().skip(1).position(|l| matches!(l.text.trim_end(), "---" | "..."))
    {
        let last = ls[z + 1];
        let mut b = Block::new(Kind::Raw, (ls[0].start, last.end));
        b.edit = src[ls[0].start..last.end].replace("\r\n", "\n");
        b.spans = vec![Span { text: b.edit.clone(), code: true, ..Span::default() }];
        out.push(b);
        i = z + 2;
    }

    while i < ls.len() {
        let line = ls[i];
        if blank(line.text) {
            after_blank = true;
            i += 1;
            continue;
        }
        let (col, _) = lead(line.text);

        // ---- a list item
        if let Some(it) = item(line.text)
            .filter(|it| it.marker_col <= open.last().map_or(3, |o| o.content_col + 3) && !is_rule(line.text))
        {
            let mut sibling = false;
            while let Some(top) = open.last() {
                if it.marker_col >= top.content_col {
                    break;
                }
                if it.marker_col >= top.marker_col && it.bullet == top.bullet {
                    sibling = true;
                    break;
                }
                open.pop();
            }
            let number = it.number.map(|n| {
                if sibling && let Some(top) = open.last_mut() {
                    let at = top.next;
                    top.next += 1;
                    at
                } else {
                    n
                }
            });
            if sibling && let Some(top) = open.last_mut() {
                top.marker_col = it.marker_col;
                top.content_col = it.content_col;
            } else {
                open.push(Open {
                    marker_col: it.marker_col,
                    content_col: it.content_col,
                    next: it.number.map_or(0, |n| n + 1),
                    bullet: it.bullet,
                });
            }
            let loose = after_blank && sibling;
            // Its words: the rest of the line, and the lines that carry on.
            let mut j = i + 1;
            while j < ls.len() {
                let t = ls[j].text;
                if blank(t) || item(t).is_some() {
                    break;
                }
                let inner = &t[after_cols(t, it.content_col)..];
                if interrupts(inner) || (lead(t).0 < it.content_col && interrupts(t)) {
                    break;
                }
                j += 1;
            }
            let last = ls[j - 1];
            let mut b = Block::new(Kind::Item, (line.start, last.end));
            b.depth = open.len().saturating_sub(1) as u32;
            b.number = number;
            b.checked = it.task.map(|t| t.0);
            b.task = it.task.map(|t| line.start + t.1);
            b.mark = Some(Mark { lead: line.text[..it.lead].to_string(), bullet: it.bullet, loose });
            let from = line.start + it.text.min(line.text.len());
            b.edit_at = (from, last.end);
            b.edit = joined(src, &ls[i..j], from, it.content_col);
            b.write = Write::Inline { indent: it.content_col, space: true, before: false, after: false };
            b.spans = inline(&b.edit);
            out.push(b);
            after_blank = false;
            i = j;
            continue;
        }

        // ---- inside a list item, after a blank line: its next paragraph
        while open.last().is_some_and(|o| col < o.content_col) {
            open.pop();
        }
        let strip = open.last().map_or(0, |o| o.content_col);
        let depth = open.len() as u32;
        let t = &line.text[after_cols(line.text, strip)..];
        let tcol = lead(t).0;

        // ---- fenced code
        if let Some((c, n, lang)) = fence(t) {
            let mut j = i + 1;
            let mut closed = None;
            while j < ls.len() {
                let inner = &ls[j].text[after_cols(ls[j].text, strip)..];
                if let Some((c2, n2, info)) = fence(inner)
                    && c2 == c
                    && n2 >= n
                    && info.is_empty()
                {
                    closed = Some(j);
                    break;
                }
                j += 1;
            }
            let end_line = closed.unwrap_or(ls.len() - 1);
            let mut b = Block::new(Kind::Code, (line.start, ls[end_line].end));
            b.depth = depth;
            b.lang = lang;
            let inner_end = closed.unwrap_or(ls.len());
            let fence_cols = tcol + strip;
            if inner_end > i + 1 {
                let first = ls[i + 1];
                let last = ls[inner_end - 1];
                let from = first.start + after_cols(first.text, fence_cols);
                b.edit_at = (from, last.end);
                b.edit = joined(src, &ls[i + 1..inner_end], from, fence_cols);
                b.write = Write::Inline { indent: fence_cols, space: false, before: false, after: false };
            } else if let Some(z) = closed {
                let at = ls[z].start;
                b.edit_at = (at, at);
                b.write = Write::Inline { indent: fence_cols, space: false, before: false, after: true };
            } else {
                b.edit_at = (line.end, line.end);
                b.write = Write::Inline { indent: fence_cols, space: false, before: true, after: false };
            }
            b.spans = vec![Span { text: b.edit.clone(), code: true, ..Span::default() }];
            out.push(b);
            after_blank = false;
            i = end_line + 1;
            continue;
        }

        // ---- indented code (not under a paragraph)
        if tcol >= 4 && after_blank {
            let mut j = i + 1;
            while j < ls.len() {
                let t = ls[j].text;
                if !blank(t) && lead(&t[after_cols(t, strip)..]).0 < 4 {
                    break;
                }
                j += 1;
            }
            while j > i + 1 && blank(ls[j - 1].text) {
                j -= 1;
            }
            let last = ls[j - 1];
            let mut b = Block::new(Kind::Code, (line.start, last.end));
            b.depth = depth;
            let from = line.start + after_cols(line.text, strip + 4);
            b.edit_at = (from, last.end);
            b.edit = joined(src, &ls[i..j], from, strip + 4);
            b.write = Write::Inline { indent: strip + 4, space: false, before: false, after: false };
            b.spans = vec![Span { text: b.edit.clone(), code: true, ..Span::default() }];
            out.push(b);
            after_blank = false;
            i = j;
            continue;
        }

        // ---- a heading
        if let Some((level, a, z)) = atx(t) {
            let base = line.start + (line.text.len() - t.len());
            let mut b = Block::new(Kind::Heading, (line.start, line.end));
            b.depth = depth;
            b.level = level;
            b.edit_at = (base + a, base + z);
            b.edit = t[a..z].to_string();
            b.write = Write::Inline { indent: 0, space: true, before: false, after: false };
            b.spans = inline(&b.edit);
            out.push(b);
            after_blank = false;
            i += 1;
            continue;
        }

        // ---- a rule
        if is_rule(t) {
            let mut b = Block::new(Kind::Rule, (line.start, line.end));
            b.depth = depth;
            b.edit = t.trim().to_string();
            b.write = Write::Whole { indent: strip };
            out.push(b);
            after_blank = false;
            i += 1;
            continue;
        }

        // ---- a quote
        if is_quote(t) {
            let mut j = i + 1;
            while j < ls.len() && is_quote(&ls[j].text[after_cols(ls[j].text, strip)..]) {
                j += 1;
            }
            let last = ls[j - 1];
            let mut b = Block::new(Kind::Quote, (line.start, last.end));
            b.depth = depth;
            let quoted: Vec<&str> = ls[i..j]
                .iter()
                .map(|l| {
                    let t = &l.text[after_cols(l.text, strip)..];
                    let t = t.trim_start();
                    let t = &t[1..];
                    t.strip_prefix(' ').unwrap_or(t)
                })
                .collect();
            b.edit = quoted.join("\n");
            b.write = Write::Quote { lead: " ".repeat(strip) };
            b.spans = inline(&b.edit);
            out.push(b);
            after_blank = false;
            i = j;
            continue;
        }

        // ---- HTML, as written, to a blank line
        if is_html(t) {
            // a line of nothing but a direction tag wraps the blocks around it: it says which
            // way they read and is not a block of its own
            if let Some((d, close)) = dir_tag(t) {
                if close {
                    marks.push((line.start, None));
                } else {
                    marks.push((line.start, Some(d)));
                }
                after_blank = true;
                i += 1;
                continue;
            }
            let mut j = i + 1;
            while j < ls.len() && !blank(ls[j].text) {
                j += 1;
            }
            let last = ls[j - 1];
            let mut b = Block::new(Kind::Raw, (line.start, last.end));
            b.depth = depth;
            b.edit = joined(src, &ls[i..j], line.start + after_cols(line.text, strip), strip);
            b.write = Write::Whole { indent: strip };
            b.spans = vec![Span { text: b.edit.clone(), code: true, ..Span::default() }];
            out.push(b);
            after_blank = false;
            i = j;
            continue;
        }

        // ---- a table
        if t.contains('|')
            && let Some(next) = ls.get(i + 1)
            && let Some(aligns) = table_sep(&next.text[after_cols(next.text, strip)..])
        {
            let head = row_cells(t);
            if head.len() == aligns.len() {
                let mut j = i + 2;
                while j < ls.len() && !blank(ls[j].text) && ls[j].text.contains('|') {
                    j += 1;
                }
                let last = ls[j - 1];
                let mut b = Block::new(Kind::Table, (line.start, last.end));
                b.depth = depth;
                b.columns = aligns.len();
                b.aligns = aligns;
                for (r, l) in std::iter::once(&line).chain(ls[i + 2..j].iter()).enumerate() {
                    let cells = row_cells(&l.text[after_cols(l.text, strip)..]);
                    for (c, text) in cells.into_iter().take(b.columns).enumerate() {
                        b.cells.push(Cell { row: r, col: c, header: r == 0, spans: inline(text.trim()) });
                    }
                }
                b.edit = joined(src, &ls[i..j], line.start + after_cols(line.text, strip), strip);
                b.write = Write::Whole { indent: strip };
                out.push(b);
                after_blank = false;
                i = j;
                continue;
            }
        }

        // ---- a paragraph (or an underlined heading, or a picture)
        let mut j = i + 1;
        let mut under = None;
        while j < ls.len() {
            let t = ls[j].text;
            if blank(t) {
                break;
            }
            let inner = &t[after_cols(t, strip)..];
            if let Some(level) = setext(inner) {
                under = Some(level);
                break;
            }
            if interrupts(inner) || (lead(t).0 < strip && item(t).is_some()) {
                break;
            }
            j += 1;
        }
        let last = ls[j - 1];
        let from = line.start + (line.text.len() - line.text.trim_start().len());
        let edit = joined(src, &ls[i..j], from, strip);
        let mut b = Block::new(Kind::Paragraph, (line.start, last.end));
        b.depth = depth;
        b.edit_at = (from, last.end);
        b.write = Write::Inline { indent: strip, space: false, before: false, after: false };
        if let Some(level) = under {
            b.kind = Kind::Heading;
            b.level = level;
            b.range.1 = ls[j].end;
            j += 1;
        } else if let Some((alt, src_)) = picture(edit.trim()) {
            b.kind = Kind::Image;
            b.alt = alt;
            b.src = src_;
        }
        b.spans = inline(&edit);
        b.edit = edit;
        out.push(b);
        after_blank = false;
        i = j;
    }
    for b in &mut out {
        b.dir = dir_at(&marks, b.range.0);
    }
    out
}

/// Lines `ls` as one text: the first from byte `from`, the others without
/// `cols` columns of their indent, joined with `\n`.
fn joined(src: &str, ls: &[Line<'_>], from: usize, cols: usize) -> String {
    let mut out = String::new();
    for (n, l) in ls.iter().enumerate() {
        if n == 0 {
            out.push_str(&src[from.min(l.end)..l.end]);
        } else {
            out.push('\n');
            out.push_str(&l.text[after_cols(l.text, cols)..]);
        }
    }
    out
}

/// `![alt](src)` alone: its words and where it is.
fn picture(t: &str) -> Option<(String, String)> {
    let rest = t.strip_prefix("![")?;
    let (alt, url, end) = link_at(rest)?;
    (end == rest.len()).then(|| (alt.to_string(), url))
}

// ------------------------------------------------------------------ words

#[derive(Clone, Default)]
struct Style {
    bold: bool,
    italic: bool,
    code: bool,
    strike: bool,
    link: Option<String>,
}

/// The words of a block's Markdown with their styles. A line ending is a
/// space, unless the line ends in two spaces or `\`.
pub fn inline(text: &str) -> Vec<Span> {
    let mut out = Vec::new();
    spans(text, &Style::default(), &mut out);
    if let Some(last) = out.last_mut() {
        let t = last.text.trim_end().len();
        last.text.truncate(t);
    }
    out.retain(|s| !s.text.is_empty());
    out
}

fn push(out: &mut Vec<Span>, text: &str, s: &Style) {
    if text.is_empty() {
        return;
    }
    if let Some(last) = out.last_mut()
        && last.bold == s.bold
        && last.italic == s.italic
        && last.code == s.code
        && last.strike == s.strike
        && last.link == s.link
    {
        last.text.push_str(text);
        return;
    }
    out.push(Span {
        text: text.to_string(),
        bold: s.bold,
        italic: s.italic,
        code: s.code,
        strike: s.strike,
        link: s.link.clone(),
    });
}

/// `[words](url)` from just after the `[`: the words, the address and the
/// byte after the `)`.
fn link_at(s: &str) -> Option<(&str, String, usize)> {
    let mut depth = 0usize;
    let mut close = None;
    let mut esc = false;
    for (i, c) in s.char_indices() {
        if esc {
            esc = false;
            continue;
        }
        match c {
            '\\' => esc = true,
            '[' => depth += 1,
            ']' if depth == 0 => {
                close = Some(i);
                break;
            }
            ']' => depth -= 1,
            _ => {}
        }
    }
    let close = close?;
    let rest = s[close + 1..].strip_prefix('(')?;
    let mut depth = 0usize;
    let mut end = None;
    for (i, c) in rest.char_indices() {
        match c {
            '(' => depth += 1,
            ')' if depth == 0 => {
                end = Some(i);
                break;
            }
            ')' => depth -= 1,
            '\n' => return None,
            _ => {}
        }
    }
    let end = end?;
    let inside = rest[..end].trim();
    let url = if let Some(r) = inside.strip_prefix('<') {
        r.split('>').next().unwrap_or("")
    } else {
        inside.split_whitespace().next().unwrap_or("")
    };
    Some((&s[..close], url.to_string(), close + 2 + end + 1))
}

/// Where the closing `delim` of a run that opened at `from` is: not after a
/// space, and for a single mark not part of a longer run.
fn closing(s: &str, from: usize, delim: &str) -> Option<usize> {
    let ch = delim.as_bytes()[0];
    let b = s.as_bytes();
    let mut i = from;
    while i < s.len() {
        if b[i] == b'\\' {
            i += 2;
            continue;
        }
        if b[i] == b'`' {
            let n = b[i..].iter().take_while(|x| **x == b'`').count();
            let tick = &s[i..i + n];
            match s[i + n..].find(tick) {
                Some(p) => i += n + p + n,
                None => i += n,
            }
            continue;
        }
        if s[i..].starts_with(delim) && i > from && !(b[i - 1] as char).is_whitespace() {
            let run = b[i..].iter().take_while(|x| **x == ch).count();
            let before = b[..i].iter().rev().take_while(|x| **x == ch).count();
            let fits = if delim.len() == 1 { run == 1 && before == 0 } else { run == delim.len() || run >= 3 };
            let word_after = ch == b'_' && s[i + delim.len()..].chars().next().is_some_and(char::is_alphanumeric);
            if fits && !word_after {
                return Some(i);
            }
            i += run;
            continue;
        }
        i += s[i..].chars().next().map_or(1, char::len_utf8);
    }
    None
}

fn spans(s: &str, style: &Style, out: &mut Vec<Span>) {
    let b = s.as_bytes();
    let mut plain = String::new();
    let mut i = 0;
    macro_rules! flush {
        () => {
            push(out, &plain, style);
            plain.clear();
        };
    }
    while i < s.len() {
        let c = b[i];
        // An escape, or a hard line break.
        if c == b'\\' && i + 1 < s.len() {
            let n = b[i + 1];
            if n == b'\n' {
                plain.push('\n');
                i += 2;
                continue;
            }
            if n.is_ascii_punctuation() {
                plain.push(n as char);
                i += 2;
                continue;
            }
        }
        if c == b'\n' {
            // Two spaces before it: a line break; else a space.
            if plain.ends_with("  ") {
                let t = plain.trim_end_matches(' ').len();
                plain.truncate(t);
                plain.push('\n');
            } else {
                let t = plain.trim_end_matches(' ').len();
                plain.truncate(t);
                plain.push(' ');
            }
            i += 1;
            while i < s.len() && (b[i] == b' ' || b[i] == b'\t') {
                i += 1;
            }
            continue;
        }
        if c == b'`' {
            let n = b[i..].iter().take_while(|x| **x == b'`').count();
            let tick = &s[i..i + n];
            if let Some(p) = s[i + n..].find(tick)
                && !s[i + n + p + n..].starts_with('`')
            {
                flush!();
                let inner = s[i + n..i + n + p].replace('\n', " ");
                let inner = if inner.len() > 1 && inner.starts_with(' ') && inner.ends_with(' ') && !inner.trim().is_empty() {
                    inner[1..inner.len() - 1].to_string()
                } else {
                    inner
                };
                push(out, &inner, &Style { code: true, ..style.clone() });
                i += n + p + n;
                continue;
            }
            plain.push_str(tick);
            i += n;
            continue;
        }
        if c == b'!' && s[i + 1..].starts_with('[')
            && let Some((alt, url, end)) = link_at(&s[i + 2..])
        {
            flush!();
            let mut st = style.clone();
            st.link = Some(url);
            spans(alt, &st, out);
            i += 2 + end;
            continue;
        }
        if c == b'['
            && let Some((words, url, end)) = link_at(&s[i + 1..])
        {
            flush!();
            let mut st = style.clone();
            st.link = Some(url);
            spans(words, &st, out);
            i += 1 + end;
            continue;
        }
        if c == b'<'
            && let Some(close) = s[i + 1..].find('>')
        {
            let inner = &s[i + 1..i + 1 + close];
            let scheme = inner.split_once(':').is_some_and(|(sch, _)| sch.len() >= 2 && sch.chars().all(|x| x.is_ascii_alphanumeric() || "+.-".contains(x)));
            let mail = inner.contains('@') && !inner.contains(':');
            if !inner.contains(char::is_whitespace) && (scheme || mail) {
                flush!();
                let url = if mail { format!("mailto:{inner}") } else { inner.to_string() };
                push(out, inner, &Style { link: Some(url), ..style.clone() });
                i += close + 2;
                continue;
            }
        }
        if c == b'~' && s[i..].starts_with("~~") && !s[i + 2..].starts_with(char::is_whitespace)
            && let Some(z) = closing(s, i + 2, "~~")
        {
            flush!();
            spans(&s[i + 2..z], &Style { strike: true, ..style.clone() }, out);
            i = z + 2;
            continue;
        }
        if c == b'*' || c == b'_' {
            let run = b[i..].iter().take_while(|x| **x == c).count();
            let opens = s[i + run..].chars().next().is_some_and(|x| !x.is_whitespace())
                && !(c == b'_' && i > 0 && s[..i].chars().next_back().is_some_and(char::is_alphanumeric));
            if opens {
                let ch = c as char;
                if run >= 3 {
                    let d: String = std::iter::repeat_n(ch, 3).collect();
                    if let Some(z) = closing(s, i + 3, &d) {
                        flush!();
                        spans(&s[i + 3..z], &Style { bold: true, italic: true, ..style.clone() }, out);
                        i = z + 3;
                        continue;
                    }
                }
                if run >= 2 {
                    let d: String = std::iter::repeat_n(ch, 2).collect();
                    if let Some(z) = closing(s, i + 2, &d) {
                        flush!();
                        spans(&s[i + 2..z], &Style { bold: true, ..style.clone() }, out);
                        i = z + 2;
                        continue;
                    }
                }
                if run == 1
                    && let Some(z) = closing(s, i + 1, &ch.to_string())
                {
                    flush!();
                    spans(&s[i + 1..z], &Style { italic: true, ..style.clone() }, out);
                    i = z + 1;
                    continue;
                }
            }
            plain.push_str(&s[i..i + run]);
            i += run;
            continue;
        }
        let ch = s[i..].chars().next().unwrap_or(' ');
        plain.push(ch);
        i += ch.len_utf8();
    }
    push(out, &plain, style);
}

// ------------------------------------------------------------------ edits

fn doc(source: String, focus: Option<usize>) -> Doc {
    let blocks = read(&source);
    Doc { source, blocks, focus }
}

fn block(blocks: &[Block], index: usize) -> Result<&Block> {
    blocks.get(index).ok_or_else(|| format!("the note has no block {index}"))
}

fn splice(src: &str, (a, b): (usize, usize), with: &str) -> Result<String> {
    let (Some(head), Some(tail)) = (src.get(..a), src.get(b..)) else {
        return Err("the edit falls inside a character".into());
    };
    Ok([head, with, tail].concat())
}

/// The editor's `text` as a block's Markdown: the file's line ending,
/// continuation lines after `indent` spaces.
fn written(src: &str, text: &str, indent: usize) -> String {
    let eol = eol(src);
    let pad = " ".repeat(indent);
    let mut out = String::with_capacity(text.len());
    for (n, line) in text.split('\n').enumerate() {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if n > 0 {
            out.push_str(eol);
            if !line.is_empty() {
                out.push_str(&pad);
            }
        }
        out.push_str(line);
    }
    out
}

/// Reads a Markdown file's text into its blocks.
pub fn open(source: String) -> Doc {
    doc(source, None)
}

/// Writes `text` as the Markdown of block `index`: only that block's bytes
/// change. A paragraph, quote, table or picture left empty is taken out.
pub fn set_text(source: String, index: usize, text: &str) -> Result<Doc> {
    let blocks = read(&source);
    let b = block(&blocks, index)?;
    let text = text.replace("\r\n", "\n");
    let text = if b.kind == Kind::Heading {
        text.split('\n').map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ")
    } else {
        text
    };
    if text == b.edit {
        return Ok(doc(source, Some(index)));
    }
    if text.trim().is_empty() && !matches!(b.kind, Kind::Item | Kind::Heading | Kind::Code) {
        return remove(source, index);
    }
    let eol = eol(&source);
    let s = match &b.write {
        Write::Inline { indent, space, before, after } => {
            let mut with = written(&source, &text, *indent);
            let (a, z) = b.edit_at;
            if a == z && !with.is_empty() {
                if *space && source[..a].chars().next_back().is_some_and(|c| !c.is_whitespace()) {
                    with.insert(0, ' ');
                }
                if *after {
                    with.push_str(eol);
                }
                if *before {
                    with.insert_str(0, eol);
                }
            }
            splice(&source, (a, z), &with)?
        }
        Write::Quote { lead } => {
            let with: Vec<String> = text
                .split('\n')
                .map(|l| if l.is_empty() { format!("{lead}>") } else { format!("{lead}> {l}") })
                .collect();
            splice(&source, b.range, &with.join(eol))?
        }
        Write::Whole { indent } => {
            let with = format!("{}{}", " ".repeat(*indent), written(&source, &text, *indent));
            splice(&source, b.range, &with)?
        }
    };
    Ok(doc(s, Some(index)))
}

/// Ticks a task item's box, or unticks it: one byte of the file changes.
pub fn toggle_task(source: String, index: usize) -> Result<Doc> {
    let blocks = read(&source);
    let b = block(&blocks, index)?;
    let Some(at) = b.task else { return Err(format!("block {index} is not a task")) };
    let ticked = source.get(at + 1..at + 2).is_some_and(|c| c != " ");
    let s = splice(&source, (at + 1, at + 2), if ticked { " " } else { "x" })?;
    Ok(doc(s, Some(index)))
}

/// A new item after item `index` (and what is nested in it), with `text`,
/// written as its neighbour is (marker, box, indent). `focus` is the new item.
pub fn add_item(source: String, index: usize, text: &str) -> Result<Doc> {
    let blocks = read(&source);
    let b = block(&blocks, index)?;
    let Some(m) = &b.mark else { return Err(format!("block {index} is not a list item")) };
    let eol = eol(&source);
    let mut at = b.range.1;
    for n in &blocks[index + 1..] {
        if n.depth > b.depth {
            at = n.range.1;
        } else {
            break;
        }
    }
    let bullet = match b.number {
        Some(n) => format!("{}{}", n.saturating_add(1), m.bullet),
        None => m.bullet.to_string(),
    };
    let task = if b.task.is_some() { "[ ] " } else { "" };
    let gap = if m.loose { eol } else { "" };
    let line = format!("{eol}{gap}{}{bullet} {task}{}", m.lead, written(&source, &text.replace('\n', " "), 0));
    let s = splice(&source, (at, at), &line)?;
    let start = at + eol.len() + gap.len();
    let after = read(&s);
    let focus = after.iter().position(|x| x.kind == Kind::Item && x.range.0 == start);
    Ok(Doc { source: s, blocks: after, focus })
}

/// A new paragraph of `text` after block `after`, or at the end of the file
/// when `None`. `focus` is it.
pub fn insert_paragraph(source: String, after: Option<usize>, text: &str) -> Result<Doc> {
    let eol = eol(&source);
    let text = written(&source, text.trim_end_matches(['\n', '\r']), 0);
    if text.trim().is_empty() {
        return Ok(doc(source, None));
    }
    let (s, start) = match after {
        Some(i) => {
            let blocks = read(&source);
            let at = block(&blocks, i)?.range.1;
            let rest = &source[at..];
            let rest = rest.strip_prefix(eol).or_else(|| rest.strip_prefix('\n')).unwrap_or(rest);
            let next_blank = rest.is_empty() || rest.starts_with('\n') || rest.starts_with("\r\n");
            let tail = if next_blank { "" } else { eol };
            (splice(&source, (at, at), &format!("{eol}{eol}{text}{tail}"))?, at + 2 * eol.len())
        }
        None => {
            let base = source.trim_end_matches(['\n', '\r', ' ', '\t']);
            if base.is_empty() || base == "\u{feff}" {
                (format!("{base}{text}{eol}"), base.len())
            } else {
                (format!("{base}{eol}{eol}{text}{eol}"), base.len() + 2 * eol.len())
            }
        }
    };
    let blocks = read(&s);
    let focus = blocks
        .iter()
        .position(|b| b.range.0 == start)
        .or_else(|| blocks.iter().position(|b| b.range.0 <= start && start <= b.range.1));
    Ok(Doc { source: s, blocks, focus })
}

/// Takes block `index` out, and the line ending after it. `focus` is the
/// block before.
pub fn remove(source: String, index: usize) -> Result<Doc> {
    let blocks = read(&source);
    let b = block(&blocks, index)?;
    let (a, mut z) = b.range;
    let rest = &source[z..];
    if rest.starts_with("\r\n") {
        z += 2;
    } else if rest.starts_with('\n') {
        z += 1;
    }
    // A paragraph's blank line after it goes too, so the blocks round it
    // don't drift apart.
    if b.mark.is_none() && a > 0 {
        let rest = &source[z..];
        if rest.starts_with("\r\n") {
            z += 2;
        } else if rest.starts_with('\n') {
            z += 1;
        }
    }
    // Taken from the end: the line ending before it goes instead.
    let a = if z == source.len() && a > 0 && b.mark.is_none() {
        let kept = source[..a].trim_end_matches(['\n', '\r']).len();
        (kept + eol(&source).len()).min(a)
    } else {
        a
    };
    let s = splice(&source, (a, z), "")?;
    Ok(doc(s, index.checked_sub(1)))
}

/// The file's words as plain text, for a share or a preview.
pub fn plain_text(doc: &Doc) -> String {
    doc.blocks.iter().map(Block::plain).filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n\n")
}

// ------------------------------------------------------------- the editor

/// `mark` round the selection (or off it when it is already round it); with
/// nothing selected the caret goes between a new pair.
pub fn wrap_with(text: &str, (a, b): (usize, usize), mark: &str) -> Option<(String, (usize, usize))> {
    let (a, b) = (a.min(text.len()), b.min(text.len()));
    if !text.is_char_boundary(a) || !text.is_char_boundary(b) {
        return None;
    }
    let n = mark.len();
    if a >= n && text.get(a - n..a) == Some(mark) && text.get(b..b + n) == Some(mark) {
        let new = format!("{}{}{}", &text[..a - n], &text[a..b], &text[b + n..]);
        return Some((new, (a - n, b - n)));
    }
    Some((format!("{}{mark}{}{mark}{}", &text[..a], &text[a..b], &text[b..]), (a + n, b + n)))
}

/// `mark` at the start of the text (a paragraph made a heading), or off it.
pub fn start_with(text: &str, (a, b): (usize, usize), mark: &str) -> Option<(String, (usize, usize))> {
    let n = mark.len();
    if let Some(rest) = text.strip_prefix(mark) {
        Some((rest.to_string(), (a.saturating_sub(n), b.saturating_sub(n))))
    } else {
        Some((format!("{mark}{text}"), (a + n, b + n)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTE: &str = "# Trip\n\nPack **light** and *early*.\nSecond line.\n\n- [ ] Tickets\n- [x] Passport\n  - [ ] Copy\n- Socks\n\n1. One\n2. Two\n\n> Be kind\n> always\n\n```rust\nfn main() {}\n```\n\n| A | B |\n|:--|--:|\n| 1 | 2 |\n\n![Map](map.png)\n\n---\n";

    fn kinds(d: &Doc) -> Vec<Kind> {
        d.blocks.iter().map(|b| b.kind).collect()
    }

    #[test]
    fn reads_every_kind_of_block() {
        let d = open(NOTE.into());
        use Kind::*;
        assert_eq!(
            kinds(&d),
            [Heading, Paragraph, Item, Item, Item, Item, Item, Item, Quote, Code, Table, Image, Rule]
        );
        let b = &d.blocks;
        assert_eq!(b[0].level, 1);
        assert_eq!(b[0].edit, "Trip");
        assert_eq!(b[1].edit, "Pack **light** and *early*.\nSecond line.");
        assert_eq!(words(&b[1].spans), "Pack light and early. Second line.");
        assert!(b[1].spans.iter().any(|s| s.bold && s.text == "light"));
        assert!(b[1].spans.iter().any(|s| s.italic && s.text == "early"));
        assert_eq!(b[2].checked, Some(false));
        assert_eq!(b[2].edit, "Tickets");
        assert_eq!(b[3].checked, Some(true));
        assert_eq!(b[4].depth, 1);
        assert_eq!(b[5].checked, None);
        assert_eq!(b[5].depth, 0);
        assert_eq!((b[6].number, b[7].number), (Some(1), Some(2)));
        assert_eq!(b[8].edit, "Be kind\nalways");
        assert_eq!((b[9].lang.as_str(), b[9].edit.as_str()), ("rust", "fn main() {}"));
        assert_eq!(b[10].columns, 2);
        assert_eq!(b[10].aligns, [Align::Left, Align::Right]);
        assert_eq!(b[10].cells.len(), 4);
        assert!(b[10].cells[0].header && !b[10].cells[2].header);
        assert_eq!((b[11].alt.as_str(), b[11].src.as_str()), ("Map", "map.png"));
    }

    #[test]
    fn writing_a_block_changes_only_its_bytes() {
        let d = set_text(NOTE.into(), 1, "New words.").unwrap();
        assert_eq!(d.source, NOTE.replace("Pack **light** and *early*.\nSecond line.", "New words."));
        let d = set_text(NOTE.into(), 2, "Train tickets").unwrap();
        assert!(d.source.contains("- [ ] Train tickets\n- [x] Passport"));
        let d = set_text(NOTE.into(), 8, "One\ntwo").unwrap();
        assert!(d.source.contains("> One\n> two\n"));
        let d = set_text(NOTE.into(), 9, "let a = 1;\nlet b = 2;").unwrap();
        assert!(d.source.contains("```rust\nlet a = 1;\nlet b = 2;\n```"));
        let d = set_text(NOTE.into(), 0, "Trip\nplan").unwrap();
        assert!(d.source.starts_with("# Trip plan\n"));
        // Unchanged text leaves the file alone.
        assert_eq!(set_text(NOTE.into(), 3, "Passport").unwrap().source, NOTE);
    }

    #[test]
    fn an_item_keeps_its_continuation_indented() {
        let d = set_text("- a\n- b\n".into(), 0, "one\ntwo").unwrap();
        assert_eq!(d.source, "- one\n  two\n- b\n");
        assert_eq!(d.blocks[0].edit, "one\ntwo");
        assert_eq!(d.blocks.len(), 2);
    }

    #[test]
    fn a_paragraph_left_empty_is_taken_out() {
        let d = set_text("a\n\nb\n\nc\n".into(), 1, "  ").unwrap();
        assert_eq!(d.source, "a\n\nc\n");
        assert_eq!(d.focus, Some(0));
    }

    #[test]
    fn ticks_flip_one_byte() {
        let d = toggle_task(NOTE.into(), 2).unwrap();
        assert!(d.source.contains("- [x] Tickets"));
        assert_eq!(d.source.len(), NOTE.len());
        let back = toggle_task(d.source, 2).unwrap();
        assert_eq!(back.source, NOTE);
        assert!(toggle_task(NOTE.into(), 5).is_err());
        let up = toggle_task("- [X] done\n".into(), 0).unwrap();
        assert_eq!(up.source, "- [ ] done\n");
    }

    #[test]
    fn a_new_item_follows_its_neighbour_and_what_is_nested_in_it() {
        let d = add_item(NOTE.into(), 3, "Visa").unwrap();
        assert!(d.source.contains("- [x] Passport\n  - [ ] Copy\n- [ ] Visa\n- Socks"));
        let n = d.focus.unwrap();
        assert_eq!(d.blocks[n].edit, "Visa");
        assert_eq!(d.blocks[n].depth, 0);
        let d = add_item(NOTE.into(), 7, "").unwrap();
        assert!(d.source.contains("2. Two\n3. \n"));
        assert_eq!(d.blocks[d.focus.unwrap()].number, Some(3));
    }

    #[test]
    fn an_empty_item_takes_words_after_its_marker() {
        let d = add_item("- [ ] a\n".into(), 0, "").unwrap();
        let n = d.focus.unwrap();
        let d = set_text(d.source, n, "b").unwrap();
        assert_eq!(d.source, "- [ ] a\n- [ ] b\n");
        let d = set_text("-\n".into(), 0, "x").unwrap();
        assert_eq!(d.source, "- x\n");
    }

    #[test]
    fn paragraphs_go_after_a_block_or_at_the_end() {
        let d = insert_paragraph("# T\nNext\n".into(), Some(0), "Hi").unwrap();
        assert_eq!(d.source, "# T\n\nHi\n\nNext\n");
        let d = insert_paragraph("# T\n\nNext\n".into(), Some(0), "Hi").unwrap();
        assert_eq!(d.source, "# T\n\nHi\n\nNext\n");
        let d = insert_paragraph("# T\n".into(), None, "End").unwrap();
        assert_eq!(d.source, "# T\n\nEnd\n");
        assert_eq!(d.blocks[d.focus.unwrap()].edit, "End");
        let d = insert_paragraph(String::new(), None, "- [ ] ").unwrap();
        assert_eq!(d.blocks[d.focus.unwrap()].kind, Kind::Item);
        assert_eq!(d.blocks[0].checked, Some(false));
        // Nothing to write: nothing changes.
        assert_eq!(insert_paragraph("x\n".into(), None, "  ").unwrap().source, "x\n");
    }

    #[test]
    fn removing_closes_the_gap() {
        let d = remove("- a\n- b\n- c\n".into(), 1).unwrap();
        assert_eq!(d.source, "- a\n- c\n");
        assert_eq!(d.focus, Some(0));
        let d = remove("a\n\nb\n".into(), 1).unwrap();
        assert_eq!(d.source, "a\n");
    }

    #[test]
    fn crlf_files_stay_crlf() {
        let src = "# T\r\n\r\n- a\r\n";
        let d = open(src.into());
        assert_eq!(d.blocks[1].edit, "a");
        let d = add_item(src.into(), 1, "b").unwrap();
        assert_eq!(d.source, "# T\r\n\r\n- a\r\n- b\r\n");
        let d = set_text(src.into(), 0, "Top").unwrap();
        assert_eq!(d.source, "# Top\r\n\r\n- a\r\n");
    }

    #[test]
    fn underlined_headings_front_matter_and_html() {
        let d = open("---\ntitle: x\n---\nTitle\n=====\n\n<div>\nhi\n</div>\n".into());
        assert_eq!(kinds(&d), [Kind::Raw, Kind::Heading, Kind::Raw]);
        assert_eq!(d.blocks[1].level, 1);
        let d = set_text(d.source, 1, "New").unwrap();
        assert!(d.source.contains("New\n=====\n"));
    }

    #[test]
    fn words_keep_links_code_and_escapes() {
        let s = inline("see [the site](https://a.b \"t\") and `x*y` \\*not\\* ~~old~~ <https://c.d>");
        assert!(s.iter().any(|x| x.text == "the site" && x.link.as_deref() == Some("https://a.b")));
        assert!(s.iter().any(|x| x.code && x.text == "x*y"));
        assert!(s.iter().any(|x| x.strike && x.text == "old"));
        assert!(s.iter().any(|x| x.text == "https://c.d" && x.link.is_some()));
        assert!(words(&s).contains("*not*"));
        assert_eq!(words(&inline("snake_case_name")), "snake_case_name");
        assert_eq!(words(&inline("a  \nb")), "a\nb");
    }

    #[test]
    fn the_toolbar_marks_wrap_and_unwrap() {
        let (t, sel) = wrap_with("make it loud", (8, 12), "*").unwrap();
        assert_eq!((t.as_str(), sel), ("make it *loud*", (9, 13)));
        let (t, sel) = wrap_with(&t, sel, "*").unwrap();
        assert_eq!((t.as_str(), sel), ("make it loud", (8, 12)));
        let (t, sel) = start_with("Plan", (4, 4), "# ").unwrap();
        assert_eq!((t.as_str(), sel), ("# Plan", (6, 6)));
        let (t, _) = start_with(&t, sel, "# ").unwrap();
        assert_eq!(t, "Plan");
    }

    #[test]
    fn a_paragraph_inside_a_list_item_is_indented_under_it() {
        let d = open("- item\n\n  more words\n\nout\n".into());
        assert_eq!(kinds(&d), [Kind::Item, Kind::Paragraph, Kind::Paragraph]);
        assert_eq!(d.blocks[1].depth, 1);
        assert_eq!(d.blocks[1].edit, "more words");
        assert_eq!(d.blocks[2].depth, 0);
    }
}
