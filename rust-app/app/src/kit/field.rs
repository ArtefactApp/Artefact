//! A text field for the editors: the input of rust-glass's `TextEdit` (keys,
//! the soft keyboard, undo, selection, the handles and the system text
//! toolbar) with what a page of writing needs and `TextEdit` does not have:
//!
//! - its own size, weight and colours, drawn straight on the wallpaper;
//! - a height that grows with the text, so the page scrolls, not the field;
//! - Enter that is reported instead of unfocusing, and Backspace on an empty
//!   field that is reported (the rows of a to-do list);
//! - focus asked for from outside, with the caret at the end;
//! - the selection readable and settable (a toolbar acts on it), with the
//!   change kept in the undo history;
//! - light markdown: `# ` lines large and bold, `**bold**` runs, the marks
//!   faint (`Field::markdown`). The text is never changed, only drawn;
//! - a strike through the text (a ticked row).
//!
//! A candidate to move into the library next to `TextEdit`.

use std::rc::Rc;

use rust_glass::accessibility::Role;
use rust_glass::context::{Cursor, HostCommand};
use rust_glass::input::Key;
use rust_glass::prelude::*;
use rust_glass::text::TextLayout;

use super::text::shaded_text;

// ------------------------------------------------------------ markdown

/// How a stretch of text is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Body,
    Bold,
    /// `*italic*`, `~~struck~~` and `` `code` `` words.
    Italic,
    Struck,
    Code,
    /// A `**`, `*`, `~~` or backtick mark.
    Marker,
    /// Text of a `# ` line.
    Head,
    /// The `# ` of a heading line.
    HeadMarker,
    /// A run set by [`Field::marks`]: bit 1 bold, 2 italic, 4 underline.
    Mark(u8),
}

/// Cuts one line (without its newline) into runs, as byte ranges from `off`.
pub fn pieces(line: &str, off: usize) -> Vec<(usize, usize, Kind)> {
    let mut out = Vec::new();
    let heading = line.starts_with("# ");
    let (body, bold, marker) = if heading {
        out.push((off, off + 2, Kind::HeadMarker));
        (Kind::Head, Kind::Head, Kind::HeadMarker)
    } else {
        (Kind::Body, Kind::Bold, Kind::Marker)
    };
    let mut i = if heading { 2 } else { 0 };
    let mut plain = i;
    while i < line.len() {
        let mark = ["`", "**", "~~", "*"].into_iter().find(|m| line[i..].starts_with(m));
        if let Some(m) = mark
            && (m != "*" || !line[..i].ends_with(|c: char| c == '*' || c.is_alphanumeric()))
            && let Some(j) = close_of(line, i + m.len(), m)
        {
            if plain < i {
                out.push((off + plain, off + i, body));
            }
            let kind = match m {
                "**" => bold,
                _ if heading => bold,
                "`" => Kind::Code,
                "~~" => Kind::Struck,
                _ => Kind::Italic,
            };
            out.push((off + i, off + i + m.len(), marker));
            out.push((off + i + m.len(), off + j, kind));
            out.push((off + j, off + j + m.len(), marker));
            i = j + m.len();
            plain = i;
            continue;
        }
        i += line[i..].chars().next().map_or(1, char::len_utf8);
    }
    if plain < line.len() {
        out.push((off + plain, off + line.len(), body));
    }
    out
}

/// Cuts one line into the runs of `marks` (byte ranges of the whole text).
fn mark_pieces(line: &str, off: usize, marks: &[(usize, usize, u8)]) -> Vec<(usize, usize, Kind)> {
    let (lo, hi) = (off, off + line.len());
    let mut out: Vec<(usize, usize, Kind)> = Vec::new();
    let mut at = lo;
    for (a, b, bits) in marks {
        let (a, b) = ((*a).max(at), (*b).min(hi));
        if a < b {
            if a > at {
                out.push((at, a, Kind::Mark(0)));
            }
            out.push((a, b, Kind::Mark(*bits)));
            at = b;
        }
    }
    if at < hi {
        out.push((at, hi, Kind::Mark(0)));
    }
    out
}

/// Where the `mark` closing a run that opened just before `from` starts:
/// at least one character after `from`.
fn close_of(line: &str, from: usize, mark: &str) -> Option<usize> {
    let first = line.get(from..)?.chars().next()?;
    let start = from + first.len_utf8();
    line[start..].find(mark).map(|p| start + p)
}

/// How long a task line's marker is (`- [ ] `), and its circle's size.
const TASK: usize = 6;
const CHECK: f32 = 22.0;

/// The task lines of `text`: where each marker starts and whether it is done.
pub fn tasks(text: &str) -> impl Iterator<Item = (usize, bool)> + '_ {
    let mut off = 0;
    text.split('\n').filter_map(move |line| {
        let start = off;
        off += line.len() + 1;
        let indent = line.len() - line.trim_start_matches(' ').len();
        let mark = line.get(indent..indent + TASK)?.as_bytes();
        let task = matches!(mark[0], b'-' | b'*') && mark[1..3] == *b" [" && mark[4..] == *b"] ";
        (task && matches!(mark[3], b' ' | b'x' | b'X')).then(|| (start + indent, mark[3] != b' '))
    })
}

// ------------------------------------------------------------ the flow

/// A word (and the spaces after it) set in one style.
struct Frag {
    start: usize,
    end: usize,
    x: f32,
    adv: f32,
    /// Bytes of spaces at its end.
    trail: usize,
    kind: Kind,
    layout: Rc<TextLayout>,
}

/// One line as it is shown.
struct VLine {
    start: usize,
    end: usize,
    top: f32,
    h: f32,
    frags: Vec<Frag>,
}

/// The text of a markdown field set line by line: every run has its own
/// style, so a layout of rust-glass (one style) cannot hold it.
struct Flow {
    lines: Vec<VLine>,
    size: Vec2,
    /// How many words are laid out.
    words: usize,
}

/// The styles of a markdown field.
#[derive(Clone, Copy)]
struct Styles {
    body: TextStyle,
    bold: TextStyle,
    head: TextStyle,
    body_h: f32,
    head_h: f32,
    /// A run of [`Field::marks`]: the line height, and the base for its flags.
    marks: bool,
}

impl Styles {
    fn new(base: TextStyle, head_size: f32) -> Self {
        Self {
            body: base,
            bold: base.weight(Weight::Bold),
            head: TextStyle::new(head_size).weight(Weight::Bold),
            body_h: (base.size * 1.55).round(),
            head_h: (head_size * 1.4).round(),
            marks: false,
        }
    }
    fn for_marks(base: TextStyle, line: f32) -> Self {
        Self { body_h: line, head_h: line, marks: true, ..Self::new(base, base.size) }
    }
    fn of(&self, kind: Kind) -> TextStyle {
        match kind {
            Kind::Body | Kind::Marker => self.body,
            Kind::Bold => self.bold,
            Kind::Italic => self.body.italic(),
            Kind::Struck => self.body,
            Kind::Code => self.body.mono(),
            Kind::Head | Kind::HeadMarker => self.head,
            Kind::Mark(bits) => {
                let mut st = self.body;
                if bits & 1 != 0 {
                    st = st.weight(Weight::Bold);
                }
                if bits & 2 != 0 {
                    st = st.italic();
                }
                st
            }
        }
    }
}

fn flow(ui: &mut Ui, text: &str, width: f32, st: &Styles, marks: &[(usize, usize, u8)]) -> Flow {
    let mut lines: Vec<VLine> = Vec::new();
    let mut y = 0.0;
    let mut off = 0;
    for logical in text.split('\n') {
        let heading = logical.starts_with("# ");
        let h = if heading { st.head_h } else { st.body_h };
        let mut cur = VLine { start: off, end: off, top: y, h, frags: Vec::new() };
        let mut x = 0.0f32;
        let cut = if st.marks { mark_pieces(logical, off, marks) } else { pieces(logical, off) };
        for (a, b, kind) in cut {
            let style = st.of(kind);
            let run = &text[a..b];
            // Words, each with the spaces after it.
            let mut s = a;
            for word in run.split_inclusive(' ') {
                let word_end = s + word.len();
                let (mut w_text, mut s0) = (word, s);
                loop {
                    let layout = ui.layout_text(w_text, &style);
                    let adv = layout.caret(w_text.len()).0;
                    let trimmed = w_text.trim_end_matches(' ');
                    let trail = w_text.len() - trimmed.len();
                    let vis =
                        if trail == 0 { adv } else { ui.layout_text(trimmed, &style).caret(trimmed.len()).0 };
                    if x > 0.0 && x + vis > width + 0.5 {
                        cur.end = s0;
                        y += h;
                        let next = VLine { start: s0, end: s0, top: y, h, frags: Vec::new() };
                        lines.push(std::mem::replace(&mut cur, next));
                        x = 0.0;
                    }
                    // A word wider than the line is broken where it must.
                    if x == 0.0 && vis > width + 0.5 && w_text.chars().count() > 1 {
                        let mut cut = 0;
                        for (ci, c) in w_text.char_indices() {
                            let to = ci + c.len_utf8();
                            let lw = ui.layout_text(&w_text[..to], &style).caret(to).0;
                            if lw > width && cut > 0 {
                                break;
                            }
                            cut = to;
                        }
                        let head = &w_text[..cut];
                        let hl = ui.layout_text(head, &style);
                        let hadv = hl.caret(head.len()).0;
                        cur.frags.push(Frag {
                            start: s0,
                            end: s0 + cut,
                            x: 0.0,
                            adv: hadv,
                            trail: 0,
                            kind,
                            layout: hl,
                        });
                        cur.end = s0 + cut;
                        y += h;
                        let next = VLine { start: s0 + cut, end: s0 + cut, top: y, h, frags: Vec::new() };
                        lines.push(std::mem::replace(&mut cur, next));
                        w_text = &w_text[cut..];
                        s0 += cut;
                        continue;
                    }
                    cur.frags.push(Frag { start: s0, end: s0 + w_text.len(), x, adv, trail, kind, layout });
                    x += adv;
                    break;
                }
                s = word_end;
            }
        }
        cur.end = off + logical.len();
        lines.push(cur);
        y += h;
        off += logical.len() + 1;
    }
    let words = lines.iter().map(|l| l.frags.len()).sum();
    Flow { lines, size: vec2(width, y), words }
}

impl Flow {
    /// The line the caret before byte `i` is on. A caret where a line was
    /// wrapped belongs to the line that starts there.
    fn line_of(&self, i: usize) -> usize {
        for (k, l) in self.lines.iter().enumerate() {
            let soft = self.lines.get(k + 1).is_some_and(|n| n.start == l.end);
            if i < l.end || (i == l.end && !soft) {
                return k;
            }
        }
        self.lines.len().saturating_sub(1)
    }

    fn x_in(line: &VLine, i: usize) -> f32 {
        match line.frags.iter().rev().find(|f| f.start <= i) {
            Some(f) => f.x + f.layout.caret((i - f.start).min(f.end - f.start)).0,
            None => 0.0,
        }
    }

    fn caret(&self, i: usize) -> (f32, f32, f32) {
        let Some(l) = self.lines.get(self.line_of(i)) else { return (0.0, 0.0, 20.0) };
        (Self::x_in(l, i), l.top, l.h)
    }

    fn hit(&self, p: Vec2) -> usize {
        let k =
            self.lines.iter().position(|l| p.y < l.top + l.h).unwrap_or(self.lines.len().saturating_sub(1));
        let Some(line) = self.lines.get(k) else { return 0 };
        for f in &line.frags {
            if p.x < f.x + f.adv {
                return (f.start + f.layout.hit(vec2(p.x - f.x, 0.0))).min(f.end);
            }
        }
        // Past the last word: the end of the line, before the space it wrapped at.
        let soft = self.lines.get(k + 1).is_some_and(|n| n.start == line.end);
        line.frags.last().map_or(line.start, |f| if soft { f.end - f.trail } else { f.end })
    }

    /// (x0, x1, top, height) of the selection `a..b` on each line.
    fn spans(&self, a: usize, b: usize) -> Vec<(f32, f32, f32, f32)> {
        let mut out = Vec::new();
        for (k, l) in self.lines.iter().enumerate() {
            let soft = self.lines.get(k + 1).is_some_and(|n| n.start == l.end);
            let (s0, s1) = (a.max(l.start), b.min(l.end));
            let newline = !soft && a <= l.end && b > l.end && k + 1 < self.lines.len();
            if s0 >= s1 && !newline {
                continue;
            }
            let x0 = Self::x_in(l, s0.min(l.end));
            let mut x1 = Self::x_in(l, s1.max(s0));
            if newline {
                x1 += 5.0;
            }
            out.push((x0, x1, l.top, l.h));
        }
        out
    }
}

// ------------------------------------------------------------ shaped text

/// The text laid out, plain (one style) or as a flow of runs.
enum Shaped {
    Plain(Rc<TextLayout>),
    Flow(Rc<Flow>),
}

/// The last flow laid out for a field, kept while its text and width stay.
#[derive(Clone, Default)]
struct FlowCache {
    key: u64,
    flow: Option<Rc<Flow>>,
}

fn flow_key(text: &str, width: f32, st: &Styles, marks: &[(usize, usize, u8)]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    marks.hash(&mut h);
    for v in [width, st.body.size, st.head.size, st.body_h, st.head_h] {
        v.to_bits().hash(&mut h);
    }
    st.body.weight.hash(&mut h);
    h.finish()
}

impl Shaped {
    fn size(&self) -> Vec2 {
        match self {
            Shaped::Plain(l) => l.size,
            Shaped::Flow(f) => f.size,
        }
    }
    fn caret(&self, i: usize) -> (f32, f32, f32) {
        match self {
            Shaped::Plain(l) => l.caret(i),
            Shaped::Flow(f) => f.caret(i),
        }
    }
    fn hit(&self, p: Vec2) -> usize {
        match self {
            Shaped::Plain(l) => l.hit(p),
            Shaped::Flow(f) => f.hit(p),
        }
    }
    /// (x0, x1, top, height) of the selection `a..b` on each line.
    fn spans(&self, a: usize, b: usize) -> Vec<(f32, f32, f32, f32)> {
        match self {
            Shaped::Flow(f) => f.spans(a, b),
            Shaped::Plain(l) => {
                if a >= b {
                    return Vec::new();
                }
                let (xa, ya, h) = l.caret(a);
                let (xb, yb, _) = l.caret(b);
                let width = l.size.x.max(xa).max(xb);
                let lines = (((yb - ya) / h.max(1.0)).round() as i32).max(0);
                if lines == 0 {
                    return vec![(xa, xb, ya, h)];
                }
                let mut out = vec![(xa, width, ya, h)];
                for k in 1..lines {
                    out.push((0.0, width, ya + h * k as f32, h));
                }
                out.push((0.0, xb, yb, h));
                out
            }
        }
    }
}

// ------------------------------------------------------------ state

/// What the field remembers between frames.
#[derive(Clone, Copy, Default, Debug)]
struct Edit {
    cursor: usize,
    anchor: usize,
    blink: f64,
    composing: Option<(usize, usize)>,
    press_at: f64,
    long: bool,
    touch_select: bool,
    toolbar: bool,
    handle: u8,
    /// Had focus in the last frame.
    focused: bool,
    /// How far a single line is scrolled sideways.
    scroll: f32,
}

/// Up to this many words of a markdown field get the shade of text on the wallpaper.
const SHADED_WORDS: usize = 150;
const LONG_PRESS: f64 = 0.45;
const HANDLE: f32 = 9.0;
const UNDO_LIMIT: usize = 200;
const UNDO_PAUSE: f64 = 1.2;

impl Edit {
    fn range(&self) -> (usize, usize) {
        (self.cursor.min(self.anchor), self.cursor.max(self.anchor))
    }
    fn clamp(&mut self, s: &str) {
        let fix = |i: usize| {
            let mut i = i.min(s.len());
            while !s.is_char_boundary(i) {
                i -= 1;
            }
            i
        };
        self.cursor = fix(self.cursor);
        self.anchor = fix(self.anchor);
        self.composing = self.composing.map(|(a, b)| (fix(a), fix(b))).filter(|(a, b)| a < b);
    }
    fn replace(&mut self, s: &mut String, with: &str) {
        let (a, b) = self.range();
        s.replace_range(a..b, with);
        self.cursor = a + with.len();
        self.anchor = self.cursor;
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
enum EditKind {
    #[default]
    None,
    Insert,
    Delete,
    Other,
}

#[derive(Clone, Debug)]
struct Snap {
    text: String,
    cursor: usize,
    anchor: usize,
}

#[derive(Clone, Default, Debug)]
struct History {
    undo: Vec<Snap>,
    redo: Vec<Snap>,
    known: Option<String>,
    kind: EditKind,
    at: f64,
    caret: usize,
}

impl History {
    fn record(&mut self, kind: EditKind, text: &str, e: &Edit, now: f64) {
        let merge = kind != EditKind::Other
            && kind == self.kind
            && now - self.at < UNDO_PAUSE
            && e.cursor == self.caret
            && !self.undo.is_empty();
        if !merge {
            self.undo.push(Snap { text: text.to_string(), cursor: e.cursor, anchor: e.anchor });
            if self.undo.len() > UNDO_LIMIT {
                self.undo.remove(0);
            }
        }
        self.redo.clear();
        self.kind = kind;
        self.at = now;
    }

    fn step(&mut self, redo: bool, text: &mut String, e: &mut Edit) -> bool {
        let (from, to) =
            if redo { (&mut self.redo, &mut self.undo) } else { (&mut self.undo, &mut self.redo) };
        let Some(s) = from.pop() else { return false };
        to.push(Snap { text: std::mem::replace(text, s.text), cursor: e.cursor, anchor: e.anchor });
        e.cursor = s.cursor;
        e.anchor = s.anchor;
        self.kind = EditKind::None;
        true
    }
}

fn prev(s: &str, i: usize) -> usize {
    s[..i].char_indices().next_back().map_or(0, |c| c.0)
}
fn next(s: &str, i: usize) -> usize {
    s[i..].chars().next().map_or(s.len(), |c| i + c.len_utf8())
}
fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}
fn prev_word(s: &str, i: usize) -> usize {
    let head = &s[..i];
    let skipped = head.trim_end_matches(|c: char| !is_word(c));
    let word = skipped.trim_end_matches(is_word);
    word.len()
}
fn next_word(s: &str, i: usize) -> usize {
    let tail = &s[i..];
    let rest = tail.trim_start_matches(|c: char| !is_word(c));
    let end = rest.trim_start_matches(is_word);
    s.len() - end.len()
}
/// The word around byte `at`, or an empty range there.
fn word_around(s: &str, at: usize) -> (usize, usize) {
    let a = s[..at].trim_end_matches(is_word).len();
    let b = s.len() - s[at..].trim_start_matches(is_word).len();
    (a, b)
}
fn line_start(s: &str, i: usize) -> usize {
    s[..i].rfind('\n').map_or(0, |p| p + 1)
}
fn line_end(s: &str, i: usize) -> usize {
    s[i..].find('\n').map_or(s.len(), |p| i + p)
}

// ------------------------------------------------------------ public helpers

/// The selection of the field `id` as `(start, end)`, start first.
pub fn selection(ctx: &mut Context, id: Id) -> (usize, usize) {
    let e: Edit = ctx.get(id);
    e.range()
}

/// Whether the field `id` had keyboard focus in the last frame.
pub fn was_focused(ctx: &mut Context, id: Id) -> bool {
    let e: Edit = ctx.get(id);
    e.focused
}

/// Puts the selection of the field `id` from `anchor` to `cursor`.
pub fn set_selection(ctx: &mut Context, id: Id, anchor: usize, cursor: usize) {
    let mut e: Edit = ctx.get(id);
    e.anchor = anchor;
    e.cursor = cursor;
    e.composing = None;
    e.blink = ctx.time;
    ctx.set(id, e);
}

/// Changes the text of the field `id` from outside, as one step of its undo
/// history. `f` gets the text and the selection and returns the new text
/// with the new selection, or `None` to leave it.
pub fn apply(
    ctx: &mut Context,
    id: Id,
    text: &mut String,
    f: impl FnOnce(&str, (usize, usize)) -> Option<(String, (usize, usize))>,
) {
    let mut e: Edit = ctx.get(id);
    e.clamp(text);
    let Some((new, (a, b))) = f(text, e.range()) else { return };
    let now = ctx.time;
    let mut hist: History = ctx.take(id.with("undo"));
    if hist.known.as_deref() != Some(text.as_str()) {
        hist = History { known: Some(text.clone()), ..Default::default() };
    }
    hist.record(EditKind::Other, text, &e, now);
    *text = new;
    e.anchor = a;
    e.cursor = b;
    e.composing = None;
    e.blink = now;
    hist.known = Some(text.clone());
    hist.caret = e.cursor;
    ctx.set(id.with("undo"), hist);
    ctx.set(id, e);
}

/// A press that starts on `over` (a toolbar) must not take the keyboard
/// away from `field`: gives the focus back in the frame the finger goes
/// down. Call it before the field is drawn.
pub fn keep_focus(ctx: &mut Context, field: Id, over: Rect) {
    if ctx.input.pressed && ctx.input.pointer.is_some_and(|p| over.contains(p)) && was_focused(ctx, field) {
        ctx.set_focus(Some(field));
    }
}

// ------------------------------------------------------------ the widget

/// What a field did in this frame.
pub struct Out {
    pub response: Response,
    /// The text changed.
    pub changed: bool,
    /// Enter was pressed in a field that does not take new lines.
    pub enter: bool,
    /// Backspace was pressed in an empty field.
    pub backspace_empty: bool,
    /// Where the caret is, while the field has focus, in points.
    pub caret: Option<Rect>,
    /// A link ([`Field::links`]) that was tapped while the field was not
    /// being written in.
    pub link: Option<usize>,
}

/// A text field. See the module.
pub struct Field<'a> {
    text: &'a mut String,
    id: Id,
    hint: &'a str,
    base: TextStyle,
    ink: Option<Color>,
    hint_ink: Option<Color>,
    caret: Option<Color>,
    newline: bool,
    single_line: bool,
    markdown: Option<f32>,
    min_height: f32,
    centered: bool,
    strike: f32,
    width: Option<f32>,
    focus: bool,
    caret_end: bool,
    shade: bool,
    marks: Option<&'a [(usize, usize, u8)]>,
    squiggles: &'a [(usize, usize)],
    line: f32,
    links: &'a [(usize, usize)],
    checks: bool,
}

impl<'a> Field<'a> {
    /// A field for `text`. Give it an `id` of your own (`ui.make_id(..)`), so
    /// its state follows it when the layout changes.
    pub fn new(id: Id, text: &'a mut String) -> Self {
        Self {
            text,
            id,
            hint: "",
            base: TextStyle::new(14.0),
            ink: None,
            hint_ink: None,
            caret: None,
            newline: false,
            single_line: false,
            markdown: None,
            min_height: 0.0,
            centered: false,
            strike: 0.0,
            width: None,
            focus: false,
            caret_end: false,
            shade: false,
            marks: None,
            squiggles: &[],
            line: 0.0,
            links: &[],
            checks: false,
        }
    }
    /// Draws runs in their own style: byte ranges of the text covering all
    /// of it, with bit 1 bold, 2 italic, 4 underline. `line` is the height of
    /// a line (Edit PDF's editor, which writes in the page's face).
    pub fn marks(mut self, marks: &'a [(usize, usize, u8)], line: f32) -> Self {
        self.marks = Some(marks);
        self.line = line;
        self
    }
    /// Draws the `- [ ] ` and `- [x] ` of task lines as tick circles that a
    /// tap flips. Needs [`Field::markdown`].
    pub fn checks(mut self) -> Self {
        self.checks = true;
        self
    }
    /// Byte ranges that are web links: drawn in blue with a line under
    /// while the field is not focused, and a tap on one is reported in
    /// [`Out::link`] instead of starting to write.
    pub fn links(mut self, ranges: &'a [(usize, usize)]) -> Self {
        self.links = ranges;
        self
    }
    /// Red wavy lines under these byte ranges (misspelt words).
    pub fn squiggles(mut self, ranges: &'a [(usize, usize)]) -> Self {
        self.squiggles = ranges;
        self
    }
    fn styles(&self) -> Option<Styles> {
        match (self.marks, self.markdown) {
            (Some(_), _) => Some(Styles::for_marks(self.base, self.line.max(self.base.size))),
            (None, Some(h)) => Some(Styles::new(self.base, h)),
            _ => None,
        }
    }
    pub fn hint(mut self, hint: &'a str) -> Self {
        self.hint = hint;
        self
    }
    /// The size and weight of the text.
    pub fn style(mut self, style: TextStyle) -> Self {
        self.base = style;
        self
    }
    pub fn ink(mut self, ink: Color) -> Self {
        self.ink = Some(ink);
        self
    }
    pub fn hint_ink(mut self, ink: Color) -> Self {
        self.hint_ink = Some(ink);
        self
    }
    pub fn caret_color(mut self, color: Color) -> Self {
        self.caret = Some(color);
        self
    }
    /// Enter puts a new line in the text. Without it Enter is reported in
    /// [`Out::enter`] and the field keeps its focus.
    pub fn newline(mut self) -> Self {
        self.newline = true;
        self
    }
    /// Never wraps: long text scrolls sideways under the caret.
    pub fn single_line(mut self) -> Self {
        self.single_line = true;
        self
    }
    /// Draws `# ` lines in `head_size` and `**bold**` runs.
    pub fn markdown(mut self, head_size: f32) -> Self {
        self.markdown = Some(head_size);
        self
    }
    /// The field is at least this high.
    pub fn min_height(mut self, h: f32) -> Self {
        self.min_height = h;
        self
    }
    /// Keeps the text, caret and hint in the vertical middle of the field:
    /// for a field filling a box, with [`Self::min_height`] the box's height.
    pub fn centered(mut self) -> Self {
        self.centered = true;
        self
    }
    /// A line through the text, 0 to 1 of the way across.
    pub fn strike(mut self, amount: f32) -> Self {
        self.strike = amount;
        self
    }
    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }
    /// Takes the keyboard focus now.
    pub fn focus(mut self, on: bool) -> Self {
        self.focus = on;
        self
    }
    /// With [`Self::focus`]: the caret goes to the end of the text.
    pub fn caret_at_end(mut self, on: bool) -> Self {
        self.caret_end = on;
        self
    }
    /// Draws the text with the soft shade of text on the wallpaper.
    pub fn shaded(mut self, on: bool) -> Self {
        self.shade = on;
        self
    }

    /// How far below the top of `rect` a [`Self::centered`] field's text starts.
    fn drop_in(&self, rect: Rect, shaped: &Shaped, one_line: f32) -> f32 {
        if self.centered { ((rect.height() - shaped.size().y.max(one_line)) * 0.5).max(0.0) } else { 0.0 }
    }

    fn shape(&self, ui: &mut Ui, shown: &str, width: f32) -> Shaped {
        match self.styles() {
            Some(st) => {
                let marks = self.marks.unwrap_or(&[]);
                let key = flow_key(shown, width, &st, marks);
                let id = self.id.with("flow");
                let mut cache: FlowCache = ui.ctx.take(id);
                let flow = match cache.flow.clone() {
                    Some(f) if cache.key == key => f,
                    _ => {
                        let f = Rc::new(flow(ui, shown, width, &st, marks));
                        cache = FlowCache { key, flow: Some(f.clone()) };
                        f
                    }
                };
                ui.ctx.set(id, cache);
                Shaped::Flow(flow)
            }
            None if self.single_line => Shaped::Plain(ui.layout_text(shown, &self.base)),
            None => Shaped::Plain(ui.layout_text(shown, &self.base.wrap(width))),
        }
    }

    pub fn show(self, ui: &mut Ui) -> Out {
        let id = self.id;
        let surface = ui.surface;
        let ink = self.ink.unwrap_or_else(|| surface.text_color());
        let hint_ink = self.hint_ink.unwrap_or_else(|| surface.tertiary_color());
        let accent = ui.ctx.theme.accent;
        let caret_color = self.caret.unwrap_or(accent);
        let multi = self.newline;
        let width = self.width.unwrap_or_else(|| ui.available_width()).max(40.0);
        let styles = self.styles();

        let mut shaped = self.shape(ui, self.text, width);
        let one_line = styles.map_or_else(|| ui.layout_text("Ag", &self.base).size.y.ceil(), |s| s.body_h);
        let h = shaped.size().y.max(one_line).max(self.min_height).ceil();
        let rect = ui.allocate(vec2(width, h));
        let touch = ui.ctx.input.touch;
        let mut r = ui.interact(id, rect, if touch { Sense::Click } else { Sense::Drag });
        ui.ctx.focusable(id);
        // A tap on a link of a field at rest follows it: the field stays as it is.
        let mut link = None;
        let resting = !self.focus && !was_focused(ui.ctx, id);
        if resting
            && !self.links.is_empty()
            && (if touch { r.clicked } else { r.pressed })
            && let Some(p) = r.pointer.or(ui.ctx.input.pointer)
        {
            let q = p - rect.min - vec2(0.0, self.drop_in(rect, &shaped, one_line));
            let at = shaped.hit(q);
            link = self.links.iter().position(|&(a, b)| {
                shaped.spans(a, b).iter().any(|&(x0, x1, top, h)| q.x >= x0 && q.x <= x1 && q.y >= top && q.y <= top + h)
                    && at >= a
                    && at <= b
            });
        }
        if link.is_some() {
            r.clicked = false;
            r.pressed = false;
            r.held = false;
        }
        if self.focus {
            ui.ctx.set_focus(Some(id));
            r.focused = true;
        }
        let mut e: Edit = ui.ctx.get(id);
        let mut hist: History = ui.ctx.take(id.with("undo"));
        if hist.known.as_deref() != Some(self.text.as_str()) {
            hist = History { known: Some(self.text.clone()), ..Default::default() };
        }
        let now = ui.ctx.time;
        if r.hovered {
            ui.ctx.cursor = Cursor::Text;
        }
        let before = self.text.clone();
        e.clamp(self.text);
        // A tap on a tick circle flips it and leaves the caret where it was.
        if self.checks
            && (if touch { r.clicked } else { r.pressed })
            && let Some(p) = r.pointer.or(ui.ctx.input.pointer)
        {
            let q = p - rect.min - vec2(0.0, self.drop_in(rect, &shaped, one_line));
            let hit = tasks(self.text).find(|&(at, _)| {
                let (x, y, h) = shaped.caret(at);
                q.y >= y && q.y < y + h && q.x >= x - 8.0 && q.x < x + CHECK + 10.0
            });
            if let Some((at, done)) = hit {
                hist.record(EditKind::Other, self.text, &e, now);
                self.text.replace_range(at + 3..at + 4, if done { " " } else { "x" });
                ui.ctx.haptic(if done { Feel::ToggleOff } else { Feel::ToggleOn });
                r.clicked = false;
                r.pressed = false;
                r.held = false;
                r.double_clicked = false;
            }
        }
        if self.focus {
            e.blink = now;
            if self.caret_end {
                e.cursor = self.text.len();
                e.anchor = e.cursor;
            }
        }
        if r.pressed {
            e.press_at = now;
            e.long = false;
            if touch {
                e.toolbar = false;
                e.touch_select = false;
            }
        }
        if if touch { r.clicked } else { r.pressed } {
            ui.ctx.set_focus(Some(id));
            r.focused = true;
            e.blink = now;
        }
        if let Some(v) = ui.ctx.take_access_text(id) {
            hist.record(EditKind::Other, self.text, &e, now);
            *self.text = v;
            e.cursor = self.text.len();
            e.anchor = e.cursor;
        }
        // The soft keyboard edited the field: it holds the whole text.
        let caret_before = (e.anchor, e.cursor);
        let mut from_keyboard = false;
        if r.focused
            && let Some(k) = ui.ctx.input.ime_edit.take()
        {
            if k.text != *self.text {
                let kind = if k.text.len() >= self.text.len() { EditKind::Insert } else { EditKind::Delete };
                hist.record(kind, self.text, &e, now);
                *self.text = k.text;
            }
            (e.anchor, e.cursor) = k.selection;
            e.composing = k.composing;
            e.clamp(self.text);
            e.blink = now;
            from_keyboard = true;
        }
        let mut out_enter = false;
        let mut out_backspace_empty = false;
        let preedit = if r.focused { ui.ctx.input.preedit.clone() } else { None };
        if r.focused && preedit.is_none() {
            let keys = ui.ctx.input.keys.clone();
            let typed: String =
                ui.ctx.input.text.chars().filter(|c| !c.is_control() || (multi && *c == '\n')).collect();
            for (k, m) in keys {
                e.blink = now;
                let word = m.ctrl || m.alt;
                let moved = match k {
                    Key::Left if !m.shift && e.cursor != e.anchor => Some(e.range().0),
                    Key::Right if !m.shift && e.cursor != e.anchor => Some(e.range().1),
                    Key::Left => {
                        Some(if word { prev_word(self.text, e.cursor) } else { prev(self.text, e.cursor) })
                    }
                    Key::Right => {
                        Some(if word { next_word(self.text, e.cursor) } else { next(self.text, e.cursor) })
                    }
                    Key::Up | Key::Down => {
                        let (x, y, lh) = shaped.caret(e.cursor);
                        let y = y + lh * if k == Key::Up { -0.5 } else { 1.5 };
                        Some(if y < 0.0 {
                            0
                        } else if y > shaped.size().y {
                            self.text.len()
                        } else {
                            shaped.hit(vec2(x, y))
                        })
                    }
                    Key::Home => Some(line_start(self.text, e.cursor)),
                    Key::End => Some(line_end(self.text, e.cursor)),
                    _ => None,
                };
                if let Some(to) = moved {
                    e.cursor = to;
                    if !m.shift {
                        e.anchor = to;
                    }
                    continue;
                }
                match k {
                    Key::Backspace | Key::Delete => {
                        if k == Key::Backspace && self.text.is_empty() {
                            out_backspace_empty = true;
                            ui.ctx.input.take_key(Key::Backspace);
                            continue;
                        }
                        if e.cursor == e.anchor {
                            e.anchor = match (k == Key::Backspace, word) {
                                (true, true) => prev_word(self.text, e.cursor),
                                (true, false) => prev(self.text, e.cursor),
                                (false, true) => next_word(self.text, e.cursor),
                                (false, false) => next(self.text, e.cursor),
                            };
                        }
                        if e.cursor != e.anchor {
                            let kind = if e.range().1 - e.range().0 > 4 {
                                EditKind::Other
                            } else {
                                EditKind::Delete
                            };
                            hist.record(kind, self.text, &e, now);
                            e.replace(self.text, "");
                        }
                    }
                    Key::Enter if multi => {
                        hist.record(EditKind::Other, self.text, &e, now);
                        e.replace(self.text, "\n");
                    }
                    Key::Enter => {
                        out_enter = true;
                        ui.ctx.input.take_key(Key::Enter);
                    }
                    Key::Char('a') if m.command => {
                        e.anchor = 0;
                        e.cursor = self.text.len();
                    }
                    Key::Char('z') if m.command => {
                        hist.step(m.shift, self.text, &mut e);
                    }
                    Key::Char('y') if m.command && !cfg!(target_os = "macos") => {
                        hist.step(true, self.text, &mut e);
                    }
                    Key::Char(c @ ('c' | 'x')) if m.command => {
                        let (a, b) = e.range();
                        if a != b {
                            ui.ctx.host_commands.push(HostCommand::Copy(self.text[a..b].to_string()));
                            if c == 'x' {
                                hist.record(EditKind::Other, self.text, &e, now);
                                e.replace(self.text, "");
                            }
                        }
                    }
                    _ => {}
                }
            }
            if !typed.is_empty() {
                let one = typed.chars().count() == 1 && e.cursor == e.anchor;
                let kind = if one { EditKind::Insert } else { EditKind::Other };
                hist.record(kind, self.text, &e, now);
                e.replace(self.text, &typed);
                if typed.chars().all(char::is_whitespace) {
                    hist.kind = EditKind::None;
                }
                e.blink = now;
            }
        }

        // The text changed: set it again for what is drawn now, and ask for
        // the field to be laid out at its new height.
        let changed = *self.text != before;
        let mut shown: String = self.text.clone();
        let (a, b) = e.range();
        let mut caret_at = e.cursor;
        let mut composing = e.composing;
        if let Some(p) = &preedit {
            let at = p.cursor.map_or(p.text.len(), |c| c.1.min(p.text.len()));
            shown = format!("{}{}{}", &self.text[..a], p.text, &self.text[b..]);
            caret_at = a + at;
            composing = Some((a, a + p.text.len()));
        }
        if changed || preedit.is_some() {
            shaped = self.shape(ui, &shown, width);
            ui.ctx.request_relayout();
            ui.ctx.request_repaint();
        }

        // A finger held still selects the word under it.
        let still = r.pointer.is_some_and(|p| (p - ui.ctx.input.press_origin).length() < 8.0);
        let origin = rect.min + vec2(-e.scroll, self.drop_in(rect, &shaped, one_line));
        if touch && r.held && !e.long && still && preedit.is_none() {
            let held = now - e.press_at;
            if held >= LONG_PRESS {
                if let Some(p) = r.pointer {
                    let at = shaped.hit(p - origin).min(self.text.len());
                    let (wa, wb) = word_around(self.text, at);
                    (e.anchor, e.cursor) = (wa, wb);
                }
                e.long = true;
                e.toolbar = true;
                e.touch_select = true;
                ui.ctx.set_focus(Some(id));
                r.focused = true;
                ui.ctx.haptic(Feel::Bloom);
            } else {
                ui.ctx.request_repaint_after(std::time::Duration::from_secs_f64(LONG_PRESS - held + 0.002));
            }
        }
        if r.held
            && preedit.is_none()
            && !(e.long && still)
            && let Some(p) = r.pointer
        {
            e.cursor = shaped.hit(p - origin).min(self.text.len());
            if r.pressed && !ui.ctx.input.modifiers.shift {
                e.anchor = e.cursor;
            }
        }
        if r.double_clicked {
            let (wa, wb) = word_around(self.text, e.cursor.min(self.text.len()));
            (e.anchor, e.cursor) = (wa, wb);
            if touch {
                e.toolbar = true;
                e.touch_select = true;
            }
        }
        if !r.focused || (from_keyboard && changed) || (e.anchor == e.cursor && !e.long) {
            e.toolbar = false;
        }
        if e.anchor == e.cursor || !r.focused {
            e.touch_select = false;
        }
        if !from_keyboard && (changed || (e.anchor, e.cursor) != caret_before) {
            e.composing = None;
        }
        e.focused = r.focused;
        ui.ctx.set(id, e);
        if changed || hist.known.is_none() {
            hist.known = Some(self.text.clone());
        }
        hist.caret = e.cursor;
        ui.ctx.set(id.with("undo"), hist);

        // ---- draw
        let f = ui.ctx.animate_bool(id.with("f"), r.focused, Tuning::SMOOTH);
        let (cx, cy, ch) = shaped.caret(caret_at.min(shown.len()));
        let caret_on = r.focused && (preedit.is_some() || ((now - e.blink) % 1.06) < 0.56);
        if r.focused {
            if r.held {
                ui.ctx.request_repaint();
            } else if preedit.is_none() {
                let phase = (now - e.blink) % 1.06;
                let nxt = if phase < 0.56 { 0.56 - phase } else { 1.06 - phase };
                ui.ctx.request_repaint_after(std::time::Duration::from_secs_f64(nxt.max(0.001)));
            }
            let c = origin + vec2(cx, cy);
            ui.ctx.ime_area = Some(Rect { min: c, max: c + vec2(1.0, ch) });
            ui.ctx.ime_field = Some(rust_glass::input::ImeField {
                state: rust_glass::input::ImeState {
                    text: self.text.clone(),
                    selection: (e.anchor, e.cursor),
                    composing: e.composing,
                },
                multiline: multi,
                password: false,
            });
        }
        // A single line follows its caret; at rest it shows the start.
        e.scroll = if self.single_line && r.focused {
            let room = rect.width() - 2.0;
            e.scroll.min(cx).max(cx - room).min((shaped.size().x - room).max(0.0)).max(0.0)
        } else {
            0.0
        };
        let origin = rect.min + vec2(-e.scroll, self.drop_in(rect, &shaped, one_line));
        let old_clip = ui.clip;
        ui.clip = ui.clip.intersect(rect.expand(3.0));
        let dark = ui.ctx.theme.dark;
        // The selection, the composing word.
        {
            let mut p = ui.painter();
            if preedit.is_none() && a != b && f > 0.01 {
                for (s0, s1, top, height) in shaped.spans(a, b) {
                    let sel = Rect { min: origin + vec2(s0, top), max: origin + vec2(s1, top + height) };
                    p.fill(sel, 3.0, accent.alpha(0.30 * f));
                }
            }
            if let Some((c0, c1)) = composing {
                for (s0, s1, top, height) in shaped.spans(c0.min(shown.len()), c1.min(shown.len())) {
                    let y = top + height - 2.0;
                    p.line(origin + vec2(s0, y), origin + vec2(s1, y), 1.4, ink.fade(0.8));
                }
            }
        }
        // The text.
        if shown.is_empty() && composing.is_none() {
            let hint = ui.layout_text(self.hint, &self.base.wrap(width));
            let top = match (&shaped, styles) {
                (Shaped::Flow(_), Some(s)) => (s.body_h - hint.size.y) * 0.5,
                _ => 0.0,
            };
            let at = origin + vec2(0.0, top);
            if self.shade {
                shaded_text(ui, at, &hint, hint_ink, dark);
            } else {
                ui.painter().text(at, &hint, hint_ink);
            }
        }
        match &shaped {
            Shaped::Plain(l) => {
                if self.shade {
                    shaded_text(ui, origin, l, ink, dark);
                } else {
                    ui.painter().text(origin, l, ink);
                }
            }
            Shaped::Flow(fl) => {
                // The shade is dozens of copies of each word: a long text goes without.
                let shade = self.shade && fl.words <= SHADED_WORDS;
                let boxes: Vec<(usize, bool)> = if self.checks { tasks(&shown).collect() } else { Vec::new() };
                for line in &fl.lines {
                    for fr in &line.frags {
                        // The marker itself is not written: its circle stands there.
                        if boxes.iter().any(|&(at, _)| fr.start >= at && fr.start < at + TASK) {
                            continue;
                        }
                        let done = boxes.iter().any(|&(at, done)| {
                            done && fr.start >= at && !shown[at..fr.start].contains('\n')
                        });
                        let linked = !r.focused
                            && self.links.iter().any(|&(a, b)| fr.start >= a && fr.end - fr.trail <= b);
                        let color = match fr.kind {
                            _ if linked => Color::hex(0x2E9BFF),
                            Kind::Body => ink.fade(0.86),
                            Kind::Bold | Kind::Head | Kind::Italic | Kind::Code | Kind::Mark(_) => ink,
                            Kind::Struck => ink.fade(0.6),
                            Kind::Marker | Kind::HeadMarker => ink.fade(0.30),
                        };
                        let color = if done { color.fade(0.5) } else { color };
                        let at = origin + vec2(fr.x, line.top + (line.h - fr.layout.size.y) * 0.5);
                        if shade {
                            shaded_text(ui, at, &fr.layout, color, dark);
                        } else {
                            ui.painter().text(at, &fr.layout, color);
                        }
                        if fr.kind == Kind::Struck {
                            let w = fr.layout.caret(fr.end - fr.start - fr.trail).0;
                            let y = at.y + fr.layout.size.y * 0.55;
                            ui.painter().line(vec2(at.x, y), vec2(at.x + w, y), 1.4, color);
                        }
                        if let Kind::Mark(bits) = fr.kind
                            && bits & 4 != 0
                        {
                            let shown_len = fr.end - fr.start - fr.trail;
                            let w = fr.layout.caret(shown_len).0;
                            let y = at.y + fr.layout.size.y * 0.9;
                            ui.painter().line(vec2(at.x, y), vec2(at.x + w, y), 1.2, color);
                        }
                    }
                }
            }
        }
        if self.checks {
            let mut p = ui.painter();
            for (at, done) in tasks(&shown) {
                let (x, y, h) = shaped.caret(at);
                let c = Rect::from_center_size(origin + vec2(x + CHECK * 0.5, y + h * 0.5), Vec2::splat(CHECK));
                if done {
                    p.fill(c, Corner::Capsule, accent);
                    let m = c.center();
                    p.line(m + vec2(-4.6, 0.3), m + vec2(-1.4, 3.6), 2.0, Color::WHITE);
                    p.line(m + vec2(-1.4, 3.6), m + vec2(4.8, -3.6), 2.0, Color::WHITE);
                } else {
                    p.stroke(c, Corner::Capsule, 1.5, ink.fade(0.35));
                }
            }
        }
        if !r.focused && !self.links.is_empty() {
            let mut p = ui.painter();
            for &(a, b) in self.links {
                for (s0, s1, top, height) in shaped.spans(a.min(shown.len()), b.min(shown.len())) {
                    let y = top + height - 4.0;
                    p.line(origin + vec2(s0, y), origin + vec2(s1, y), 1.0, Color::hex(0x2E9BFF));
                }
            }
        }
        if !self.squiggles.is_empty() {
            let red = Color::hex(0xE34850);
            let mut p = ui.painter();
            for (a, b) in self.squiggles {
                for (s0, s1, top, height) in shaped.spans((*a).min(shown.len()), (*b).min(shown.len())) {
                    let y = top + height - 1.5;
                    let mut x = s0;
                    let mut up = false;
                    while x < s1 {
                        let nx = (x + 2.0).min(s1);
                        let (y0, y1) = (y - if up { 1.3 } else { 0.0 }, y - if up { 0.0 } else { 1.3 });
                        p.line(origin + vec2(x, y0), origin + vec2(nx, y1), 1.0, red);
                        x = nx;
                        up = !up;
                    }
                }
            }
        }
        if self.strike > 0.01 && !shown.is_empty() {
            let mut p = ui.painter();
            for (s0, s1, top, height) in shaped.spans(0, shown.len()) {
                let y = top + height * 0.52;
                let x1 = s0 + (s1 - s0) * self.strike.min(1.0);
                p.line(origin + vec2(s0, y), origin + vec2(x1, y), 1.6, ink);
            }
        }
        if caret_on {
            let c = origin + vec2(cx, cy);
            // Lines of a flow are set loosely: the caret is as tall as the letters.
            let vis = if styles.is_some() { ch * 0.8 } else { ch - 2.0 };
            let top = (ch - vis) * 0.5;
            ui.painter().fill(
                Rect { min: c + vec2(-1.0, top), max: c + vec2(1.0, top + vis) },
                1.0,
                caret_color,
            );
        }
        ui.clip = old_clip;

        // Handles at both ends of a selection made with a finger.
        if e.touch_select && r.focused && preedit.is_none() {
            let (ra, rb) = e.range();
            let anchor_first = e.anchor <= e.cursor;
            let mut e2 = e;
            for (k, at) in [(1u8, ra), (2u8, rb)] {
                let (hx, hy, hh) = shaped.caret(at.min(shown.len()));
                let mut tip = origin + vec2(hx, hy + hh);
                if self.single_line {
                    tip.x = tip.x.clamp(rect.min.x, rect.max.x);
                }
                let center = tip + vec2(0.0, HANDLE + 1.0);
                let hit = Rect::from_center_size(center, vec2(34.0, 34.0));
                let hd = ui.interact(id.with(("handle", k)), hit, Sense::Drag);
                if hd.held
                    && let Some(p) = hd.pointer
                {
                    e2.handle = k;
                    let q = p - vec2(0.0, HANDLE + 1.0 + hh * 0.5) - origin;
                    let to = shaped.hit(q).min(self.text.len());
                    if (k == 1) == anchor_first {
                        e2.anchor = to;
                    } else {
                        e2.cursor = to;
                    }
                }
                if hd.released {
                    e2.handle = 0;
                    e2.toolbar = true;
                }
                let mut p = ui.painter();
                p.fill(Rect { min: tip - vec2(1.0, 2.0), max: tip + vec2(1.0, HANDLE) }, 1.0, accent);
                p.fill(Rect::from_center_size(center, Vec2::splat(HANDLE * 2.0)), Corner::Capsule, accent);
            }
            e = e2;
        }
        // The system's toolbar floats above the selection.
        if e.toolbar && e.handle == 0 && r.focused && preedit.is_none() {
            let (ra, rb) = e.range();
            let (x0, y0, _) = shaped.caret(ra.min(shown.len()));
            let (x1, y1, h1) = shaped.caret(rb.min(shown.len()));
            let tr = Rect {
                min: origin + vec2(x0.min(x1), y0.min(y1)),
                max: origin + vec2(x0.max(x1).max(x0.min(x1) + 1.0), y0.max(y1) + h1),
            }
            .intersect(rect.expand(4.0));
            ui.ctx.text_toolbar = Some(rust_glass::input::TextToolbar {
                rect: tr,
                selected: self.text[ra..rb].to_string(),
                cut: ra != rb,
                copy: ra != rb,
                paste: true,
                select_all: rb - ra < self.text.len(),
            });
        }
        ui.ctx.set(id, e);

        let role = if multi { Role::MultilineTextInput } else { Role::TextInput };
        if let Some(n) = ui.access(id, role, rect) {
            n.label(self.hint).value(shown.clone());
        }
        r.changed = changed;
        let caret = r.focused.then(|| {
            let c = origin + vec2(cx, cy);
            Rect { min: c, max: c + vec2(1.0, ch) }
        });
        Out { response: r, changed, enter: out_enter, backspace_empty: out_backspace_empty, caret, link }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(line: &str) -> Vec<(&str, Kind)> {
        pieces(line, 0).into_iter().map(|(a, b, k)| (&line[a..b], k)).collect()
    }

    #[test]
    fn plain_line_is_one_run() {
        assert_eq!(kinds("hello world"), vec![("hello world", Kind::Body)]);
    }

    #[test]
    fn task_lines_are_found_with_their_indent() {
        let text = "Trip\n- [ ] Tickets\n  * [x] Pass\n- Socks\n- [] no";
        let found: Vec<_> = tasks(text).collect();
        assert_eq!(found, vec![(5, false), (21, true)]);
    }

    #[test]
    fn bold_run_has_faint_marks() {
        assert_eq!(
            kinds("a **b** c"),
            vec![
                ("a ", Kind::Body),
                ("**", Kind::Marker),
                ("b", Kind::Bold),
                ("**", Kind::Marker),
                (" c", Kind::Body)
            ]
        );
    }

    #[test]
    fn an_open_bold_is_plain() {
        assert_eq!(kinds("a **b"), vec![("a **b", Kind::Body)]);
        assert_eq!(kinds("****"), vec![("****", Kind::Body)]);
    }

    #[test]
    fn heading_line() {
        assert_eq!(kinds("# Agenda"), vec![("# ", Kind::HeadMarker), ("Agenda", Kind::Head)]);
        assert_eq!(kinds("#x"), vec![("#x", Kind::Body)]);
    }

    #[test]
    fn word_steps() {
        let s = "one two  three";
        assert_eq!(next_word(s, 0), 3);
        assert_eq!(next_word(s, 3), 7);
        assert_eq!(prev_word(s, s.len()), 9);
        assert_eq!(prev_word(s, 7), 4);
        assert_eq!(word_around(s, 5), (4, 7));
        assert_eq!(word_around(s, 3), (0, 3));
    }
}
