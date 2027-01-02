//! Fake data for every screen: documents of every kind, notes, to-do lists,
//! mind maps, voice notes, pictures, recents, starred files and a thought of
//! the day. No backend yet; the engine replaces this later.
//!
//! "Now" is fixed (23 Dec 2026, 14:30) so captures do not change from day to
//! day. Dates are kept as minutes ago (`Stamp`).

use std::collections::HashMap;

macro_rules! ids {
    ($($(#[$m:meta])* $name:ident),*) => {$(
        $(#[$m])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
        pub struct $name(pub u32);
    )*};
}

ids! {
    /// A document: PDF, Word, sheet, slides or text file.
    DocId,
    /// A text note, a thought of the day or a voice note.
    NoteId,
    /// A to-do list.
    ListId,
    /// A mind map.
    MapId,
    /// A picture of a note, for the photo editor.
    PhotoId,
    /// A voice note.
    VoiceId
}

// ---------------------------------------------------------------- dates

/// A moment, as minutes before "now".
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
pub struct Stamp(pub u32);


fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y } as i64;
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    ((y + (m <= 2) as i64) as i32, m, d)
}

/// A day as the Kotlin app's medium date shows it ("Jan 23, 2027"), from
/// seconds since 1970 (UTC).
pub fn date_of_secs(secs: u64) -> String {
    let (y, m, d) = civil_from_days((secs / 86_400) as i64);
    crate::i18n::medium_date(y, m, d)
}

use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};

/// The app runs on the wall clock; captures and tests on a fixed "now"
/// (23 Dec 2026, 14:30) so they do not change from day to day.
static REAL_CLOCK: AtomicBool = AtomicBool::new(false);
static OFFSET: AtomicI64 = AtomicI64::new(0);
fn fixed_now() -> i64 {
    days_from_civil(2026, 12, 23) * 1440 + 14 * 60 + 30
}

/// From now on `Stamp`s follow the real clock and the local time zone.
pub fn use_real_clock() {
    let off = chrono::Local::now().offset().local_minus_utc() as i64 / 60;
    OFFSET.store(off, Ordering::Relaxed);
    REAL_CLOCK.store(true, Ordering::Relaxed);
}

/// Unix minutes now.
fn now_minutes() -> i64 {
    if REAL_CLOCK.load(Ordering::Relaxed) {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(fixed_now(), |d| (d.as_secs() / 60) as i64)
    } else {
        fixed_now()
    }
}

fn offset() -> i64 {
    OFFSET.load(Ordering::Relaxed)
}

/// The hour now (local), for the greeting of Today.
pub fn now_hour() -> u32 {
    ((now_minutes() + offset()).rem_euclid(1440) / 60) as u32
}

impl Stamp {
    /// A moment, in minutes since 1970 (UTC).
    pub fn now() -> Stamp {
        Stamp(now_minutes() as u32)
    }
    /// `m` minutes ago.
    pub fn minutes(m: u32) -> Stamp {
        Stamp((now_minutes() - m as i64).max(0) as u32)
    }
    pub fn hours(h: u32) -> Stamp {
        Stamp::minutes(h * 60)
    }
    pub fn days(d: u32) -> Stamp {
        Stamp::minutes(d * 1440)
    }
    /// From unix seconds.
    pub fn from_secs(secs: u64) -> Stamp {
        Stamp((secs / 60).min(u32::MAX as u64) as u32)
    }

    /// Minutes since this moment (0 for the future).
    pub fn age(self) -> i64 {
        (now_minutes() - self.0 as i64).max(0)
    }

    /// Days before today by the calendar (0 today, 1 yesterday).
    pub fn days_ago(self) -> i64 {
        -self.parts().0
    }

    /// Day offset from today (0 today, -1 yesterday) and minute of that day, local.
    fn parts(self) -> (i64, i64) {
        let l = self.0 as i64 + offset();
        (l.div_euclid(1440) - (now_minutes() + offset()).div_euclid(1440), l.rem_euclid(1440))
    }

    fn civil(self) -> (i32, u32, u32) {
        civil_from_days((self.0 as i64 + offset()).div_euclid(1440))
    }

    /// "Dec 23, 2026".
    pub fn short_date(self) -> String {
        let (y, m, d) = self.civil();
        crate::i18n::medium_date(y, m, d)
    }

    /// "14:05".
    pub fn time(self) -> String {
        let minute = self.parts().1;
        format!("{}:{:02}", minute / 60, minute % 60)
    }

    /// "Just now", the time today, "Yesterday", or the date.
    pub fn when_label(self) -> String {
        let age = self.age();
        if age < 1 {
            crate::i18n::tr("home_just_now").into()
        } else if age < 60 {
            format!("{age} min ago")
        } else {
            match self.parts().0 {
                0 => self.time(),
                -1 => crate::i18n::tr("common_yesterday").into(),
                _ => self.short_date(),
            }
        }
    }

    /// "Dec 23, 2026, 14:05".
    pub fn date_time(self) -> String {
        format!("{}, {}", self.short_date(), self.time())
    }

    /// The weekday, "Wednesday".
    pub fn weekday(self) -> &'static str {
        let today = (self.0 as i64 + offset()).div_euclid(1440);
        // 1970-01-01 was a Thursday.
        crate::i18n::weekday_name((today + 3).rem_euclid(7) as usize)
    }

    /// "Dec 23".
    pub fn month_day(self) -> String {
        let (_, m, d) = self.civil();
        crate::i18n::month_day(m, d)
    }

    /// "2026-12-23".
    pub fn date_digits(self) -> String {
        let (y, m, d) = self.civil();
        format!("{y:04}-{m:02}-{d:02}")
    }

    /// Local day number since 1970-01-01 (changes at local midnight).
    pub fn epoch_day(self) -> i64 {
        (self.0 as i64 + offset()).div_euclid(1440)
    }
}

/// The thirty daily thoughts, matching the Kotlin app's `thought_quotes` and
/// `thought_reflections`.
const THOUGHTS: [(&str, &str); 30] = [
    (
        "Embrace the moment and let your spirit soar.",
        "Every day is a fresh start\u{2014}embrace it with **hope and courage**. Let each moment inspire you to grow and shine **brighter** than before.",
    ),
    (
        "Small steps still take you somewhere.",
        "You don't need the whole staircase today. Take **one small step**, then another, and trust that **progress** adds up.",
    ),
    (
        "Begin where you are.",
        "Perfect conditions rarely arrive. Start with what you have, **right now**, and let the rest **find its way** to you.",
    ),
    (
        "Be gentle with yourself today.",
        "Rest isn't a reward for finishing, it's part of the work. **Breathe slowly**, drink some water, and let today be **enough**.",
    ),
    (
        "Curiosity is a kind of courage.",
        "Ask the question you've been holding back. **Wonder** opens more doors than certainty ever will.",
    ),
    (
        "Do one thing you've been putting off.",
        "That small task weighs more in your head than in your hands. Finish it, and **feel the lightness** that follows.",
    ),
    (
        "Quiet is where ideas grow.",
        "Step away from the noise for a few minutes. Your **best thoughts** often arrive when you stop chasing them.",
    ),
    (
        "You are allowed to change your mind.",
        "Growing means **outgrowing** old plans. Choose again, **without apology**, and keep walking.",
    ),
    (
        "Kindness costs nothing and travels far.",
        "A kind word today may be the **best part of someone's week**. Offer it freely and watch it **come back around**.",
    ),
    (
        "Let go of what you can't carry.",
        "Not every worry deserves a place in your day. Put down what isn't yours and **hold on** to what **matters**.",
    ),
    (
        "Today is a blank page.",
        "Yesterday is written and tomorrow isn't. Fill this page with **something you'll be proud of**, even if it's just a line.",
    ),
    (
        "Focus is a form of freedom.",
        "Choose **one thing** and give it your full attention. The world will wait, and you'll **do it better**.",
    ),
    (
        "Make room for joy.",
        "Joy doesn't need a reason or an occasion. Notice the **small good things**\u{2014}warm light, a laugh, a good song\u{2014}and **stay with them** a moment.",
    ),
    (
        "Your pace is the right pace.",
        "Comparison steals the joy from your own road. Keep going at **the speed you can sustain**, and you'll **get there**.",
    ),
    (
        "Mistakes are proof you're trying.",
        "Each stumble teaches something a smooth path can't. **Learn it**, thank it, and **try again**.",
    ),
    (
        "Listen more than you speak.",
        "Understanding begins with **attention**. Ask, wait, and really hear the answer.",
    ),
    (
        "Gratitude turns enough into plenty.",
        "Name three things you're **thankful for** right now. Notice how the day feels **different** afterwards.",
    ),
    (
        "Write it down before it slips away.",
        "A thought on paper is a thought you can **return to**. Capture it now and **shape it later**.",
    ),
    (
        "Courage is feeling it and going anyway.",
        "Fear is not a stop sign, only a **signal that this matters**. Take the next step **with it beside you**.",
    ),
    (
        "Nothing grows without a little patience.",
        "Seeds don't hurry, and neither must you. **Keep tending** what you care about and **trust the season**.",
    ),
    (
        "Choose progress over perfect.",
        "Done and imperfect beats perfect and unfinished. **Ship the draft**, then make it better.",
    ),
    (
        "The best view comes after the climb.",
        "The hard stretch is **building the strength** for what's ahead. Keep your eyes on **the horizon**.",
    ),
    (
        "Look up from the screen for a moment.",
        "The room, the window, the sky: **they're all still there**. Give your eyes and your mind a **short, real break**.",
    ),
    (
        "You've handled hard days before.",
        "Remember the ones you got through. You are **more capable** than today's worry says, and **tomorrow** is another chance.",
    ),
    (
        "Share what you know.",
        "Your experience is someone else's **shortcut**. Teach, explain, or simply **say it out loud**; it helps you too.",
    ),
    (
        "Spend time on what lasts.",
        "Attention is the **most valuable thing** you have. Give it to **people and work** that will still matter next year.",
    ),
    (
        "Start before you feel ready.",
        "Readiness is usually a **feeling that follows action**, not one that comes before it. **Begin**, and let confidence catch up.",
    ),
    (
        "Let today be simple.",
        "Not everything needs to be optimised. Do **a few things well**, leave space around them, and call that a **good day**.",
    ),
    (
        "Be the calm in the room.",
        "You can't control every wave, but you can **choose how you meet it**. A steady breath is **contagious**.",
    ),
    (
        "Make something, however small.",
        "A sentence, a sketch, a tidy shelf. **Creating** reminds you that you can **change the world around you**, even a little.",
    ),
];

/// The thought for `day` (local epoch day), rotating through all thirty.
pub fn thought_for_day(day: i64) -> Thought {
    let i = day.rem_euclid(THOUGHTS.len() as i64) as usize;
    let (quote, reflection) = crate::screens::audio::thoughts::localized(crate::i18n::language(), i).unwrap_or(THOUGHTS[i]);
    Thought { quote: quote.into(), reflection: reflection.into() }
}


// ---------------------------------------------------------------- documents

/// What a document is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DocKind {
    Pdf,
    Word,
    Sheets,
    Slides,
    Text,
}

impl DocKind {
    pub const ALL: [DocKind; 5] =
        [DocKind::Pdf, DocKind::Word, DocKind::Sheets, DocKind::Slides, DocKind::Text];

    /// The short plural name used on chips: "PDFs", "Docs", "Sheets", "Slides", "Text".
    pub fn short(self) -> &'static str {
        match self {
            DocKind::Pdf => "PDFs",
            DocKind::Word => "Docs",
            DocKind::Sheets => "Sheets",
            DocKind::Slides => "Slides",
            DocKind::Text => "Text",
        }
    }

    /// The file extension.
    pub fn extension(self) -> &'static str {
        match self {
            DocKind::Pdf => "pdf",
            DocKind::Word => "docx",
            DocKind::Sheets => "xlsx",
            DocKind::Slides => "pptx",
            DocKind::Text => "txt",
        }
    }

    /// The badge text of a page thumbnail: "PDF", "DOCX"...
    pub fn badge(self) -> &'static str {
        match self {
            DocKind::Pdf => "PDF",
            DocKind::Word => "DOCX",
            DocKind::Sheets => "XLSX",
            DocKind::Slides => "PPTX",
            DocKind::Text => "TXT",
        }
    }
}

/// A file the app knows about.
#[derive(Clone, Debug)]
pub struct Document {
    pub id: DocId,
    /// With its extension, as on disk: "Q3 report.pdf".
    pub name: String,
    pub kind: DocKind,
    pub pages: u32,
    pub size_kb: u32,
    pub modified: Stamp,
    pub starred: bool,
    /// The folder: "Downloads", "Documents", "Scans"...
    pub folder: String,
}

impl Document {
    /// The name without its extension, underscores as spaces: "Q3 report".
    pub fn title(&self) -> String {
        let stem = self.name.rsplit_once('.').map_or(self.name.as_str(), |(s, _)| s);
        stem.replace('_', " ")
    }

    /// A scan made with the camera: its name starts with "Scan ".
    pub fn is_scan(&self) -> bool {
        self.name.to_ascii_lowercase().starts_with("scan ")
    }

    /// "2.4 MB" or "180 KB".
    pub fn size_label(&self) -> String {
        if self.size_kb >= 1024 {
            format!("{:.1} MB", self.size_kb as f32 / 1024.0)
        } else {
            format!("{} KB", self.size_kb)
        }
    }
}

/// What the viewer keeps between sessions. Documents are keyed by their path
/// (or name when they have none).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ViewerPrefs {
    /// Reading Mode's text size, 0 for the default.
    pub reading_size: f32,
    /// Night Mode.
    pub night: bool,
    /// Documents last left in Reading Mode.
    pub reading_docs: Vec<String>,
    /// Read aloud's place per document: page, paragraph, word.
    pub aloud_pos: Vec<(String, [u32; 3])>,
    /// Bookmarks: document, page (0-based), name (empty for "Page N").
    #[serde(default)]
    pub bookmarks: Vec<(String, u32, String)>,
    /// The annotation tools' settings (colours, widths, hint counts) as JSON,
    /// written by `viewer::annotate`.
    #[serde(default)]
    pub tools: String,
    /// Words typed into form fields before, newest first.
    #[serde(default)]
    pub suggestions: Vec<String>,
    /// The window brightness locked while reading, 0.05 to 1 (0: the system's).
    #[serde(default)]
    pub brightness: f32,
    /// Read aloud's speed, an index of `audio::player::SPEEDS` (Kotlin
    /// `readAloud/speed`); `None` for 1.0x.
    #[serde(default)]
    pub aloud_speed: Option<usize>,
}

// ---------------------------------------------------------------- notes

/// A text note. A thought of the day is a note with `thought` set.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Note {
    pub id: NoteId,
    pub title: String,
    /// Markdown-ish: "# " headings and **bold** marks.
    pub body: String,
    pub updated: Stamp,
    pub pinned: bool,
    pub thought: bool,
    pub pictures: Vec<PhotoId>,
    /// Shown on the desk as its title and "Locked" only.
    #[serde(default)]
    pub locked: bool,
}

impl Note {
    /// The title, or the first line of the body, or "Untitled note".
    pub fn display_title(&self) -> String {
        if !self.title.trim().is_empty() {
            return self.title.trim().to_string();
        }
        for line in self.body.lines() {
            let line = line.trim().trim_start_matches("# ").trim();
            if !line.is_empty() {
                return strip_inline_marks(line);
            }
        }
        "Untitled note".into()
    }

    /// The body on one line, without "# " and "**".
    pub fn preview(&self) -> String {
        self.body
            .lines()
            .map(|l| l.trim().trim_start_matches("# "))
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
            .replace("**", "")
    }
}

/// `line` without the Markdown delimiters around `code`, **bold**, ~~struck~~
/// and *italic* words (the Kotlin card's `noteCardTitle`).
pub fn strip_inline_marks(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut i = 0;
    let bytes = line.as_bytes();
    while i < line.len() {
        let rest = &line[i..];
        let mark = ["`", "**", "~~", "*"].into_iter().find(|m| rest.starts_with(m));
        if let Some(m) = mark {
            // A lone `*` inside a word or between spaces is just a star.
            let opens = m != "*"
                || !(i > 0 && (bytes[i - 1] == b'*' || bytes[i - 1].is_ascii_alphanumeric()));
            let from = i + m.len();
            let close = line[from..]
                .char_indices()
                .skip(1)
                .map(|(k, _)| from + k)
                .chain([line.len()])
                .find(|&k| line[k..].starts_with(m));
            if opens && let Some(end) = close.filter(|&e| e < line.len()) {
                out.push_str(&strip_inline_marks(&line[from..end]));
                i = end + m.len();
                continue;
            }
        }
        let c = rest.chars().next().expect("i is inside the line");
        out.push(c);
        i += c.len_utf8();
    }
    out
}

/// A picture attached to a note. The mock draws it from the seed.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct Photo {
    pub id: PhotoId,
    pub note: NoteId,
    /// Set when the photo belongs to a to-do list instead of the note.
    pub list: Option<ListId>,
    pub seed: u32,
}

/// What the photo editor saved for a picture (the mock keeps the recipe, not
/// the pixels).
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PhotoEdit {
    pub adj: [f32; 12],
    pub turns: u8,
    pub mirror: bool,
    pub angle: f32,
    /// x0, y0, x1, y1 of the crop, 0 to 1.
    pub crop: [f32; 4],
    /// How many strokes and words were put on it.
    pub marks: u32,
    /// How many times it was saved.
    pub saved: u32,
}

/// One line of a to-do list.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct TodoItem {
    pub text: String,
    pub done: bool,
    /// When it was ticked; unknown for items ticked before this was kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<Stamp>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct TodoList {
    pub id: ListId,
    pub title: String,
    pub items: Vec<TodoItem>,
    pub updated: Stamp,
    pub pinned: bool,
    /// Photos attached to the list, in order.
    pub pictures: Vec<PhotoId>,
    /// Ticked items cleared away ("Clear ticked items"), newest clear first.
    #[serde(default)]
    pub archived: Vec<TodoItem>,
}

/// A node of a mind map. `parent` is an index into the map's nodes.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct MapNode {
    pub text: String,
    pub parent: Option<usize>,
    /// -1 left of the root, +1 right of it.
    pub side: i8,
    /// 0xRRGGBB.
    pub color: u32,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct MindMap {
    pub id: MapId,
    pub title: String,
    /// The root is node 0.
    pub nodes: Vec<MapNode>,
    pub updated: Stamp,
    pub pinned: bool,
    /// How it is set out and how its ideas look (the mind map screen's).
    #[serde(default)]
    pub look: MapLook,
}

/// How a mind map is set out and what its ideas keep beyond their words: the
/// Kotlin `MindDoc`'s layout and direction, each `MindNode`'s fold, drag
/// offset and text style. `ideas` is one entry a node, in the nodes' order,
/// when it is kept at all (the mind map screen fills it).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MapLook {
    /// Kotlin's key: "both" (or empty), "right", "org", "tree", "timeline", "radial".
    #[serde(default)]
    pub layout: String,
    /// "auto" (or empty), "ltr", "rtl".
    #[serde(default)]
    pub dir: String,
    #[serde(default)]
    pub ideas: Vec<IdeaLook>,
}

/// What one idea of a map keeps beyond its words.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct IdeaLook {
    /// Its branch is folded.
    pub collapsed: bool,
    /// How far it was dragged from where the layout puts it.
    pub dx: f32,
    pub dy: f32,
    /// Its colour was picked, so it does not follow its parent's.
    pub picked: bool,
    /// Bold or not; `None`: the depth's own weight.
    pub bold: Option<bool>,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    /// A step on the depth's size (1: as the map sets it).
    pub size: f32,
    /// The words' colour, 0xRRGGBB; `None`: the map's own.
    pub ink: Option<u32>,
    /// A highlight behind the words, 0xRRGGBB.
    pub mark: Option<u32>,
    /// -1 start, 0 centre (the map's own), 1 end.
    pub align: i8,
}

impl Default for IdeaLook {
    fn default() -> Self {
        Self {
            collapsed: false,
            dx: 0.0,
            dy: 0.0,
            picked: false,
            bold: None,
            italic: false,
            underline: false,
            strike: false,
            size: 1.0,
            ink: None,
            mark: None,
            align: 0,
        }
    }
}

/// A desk card's own size, as the user stretched it: across two columns or
/// not, and its least height in points (0: as tall as its content).
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CardSize {
    pub wide: bool,
    pub height: f32,
}

/// A folder of the desk, made from the dock's New folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct FolderId(pub u32);

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Folder {
    pub id: FolderId,
    pub name: String,
    pub created: Stamp,
    /// One of [`FOLDER_ICONS`] (the Kotlin app's emoji, drawn as a line icon).
    #[serde(default = "folder_icon")]
    pub icon: String,
    /// The notes, lists, maps and voice notes in it, by desk card key ("n-3").
    #[serde(default)]
    pub notes: Vec<String>,
    /// The documents in it, the newest first.
    #[serde(default)]
    pub files: Vec<FolderFile>,
}

/// A document kept in a folder: its name (and path, when it has one) when it went in.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FolderFile {
    pub name: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub size: u64,
}

/// The icons a folder can wear, as the Kotlin app's `FolderIcons.All`.
pub const FOLDER_ICONS: [&str; 16] = [
    "📁", "📚", "📝", "🎓", "🔬", "🧪", "📐", "🧮", "🧠", "💡", "🎨", "🎵", "💼", "🏠", "✈️", "❤️",
];

fn folder_icon() -> String {
    FOLDER_ICONS[0].to_string()
}

/// A code saved in the QR library.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SavedQr {
    pub id: u32,
    pub name: String,
    /// What the code holds (a link, a Wi-Fi network, a vCard...).
    pub content: String,
    pub favorite: bool,
    /// How it looks (the logo is not kept).
    #[serde(default)]
    pub style: crate::screens::qr::Style,
}

/// The QR tools' own saved things: the library, saved designs and the scan
/// history (newest first, at most 100) with whether it is kept.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct QrShelf {
    pub library: Vec<SavedQr>,
    pub designs: Vec<(String, crate::screens::qr::Style)>,
    pub history: Vec<String>,
    pub keep_history: bool,
}

/// What My QR code holds: the details of the owner, saved on the device.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Contact {
    pub name: String,
    pub phone: String,
    pub email: String,
    pub link: String,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Voice {
    pub id: VoiceId,
    pub title: String,
    pub duration_ms: u32,
    pub updated: Stamp,
    pub pinned: bool,
}

// ---------------------------------------------------------------- desk

/// A shelf of the desk, and a category in Settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Category {
    All,
    Notes,
    Todo,
    Pdfs,
    Word,
    Sheets,
    Slides,
    Images,
    Audio,
    /// Folders: a chip only while there are folders (Kotlin `DeskFolders.kt`).
    Folders,
}

impl Category {
    pub const ALL: [Category; 10] = [
        Category::All,
        Category::Notes,
        Category::Todo,
        Category::Pdfs,
        Category::Word,
        Category::Sheets,
        Category::Slides,
        Category::Images,
        Category::Audio,
        Category::Folders,
    ];

    /// The label of its chip.
    pub fn chip(self) -> &'static str {
        match self {
            Category::All => "All",
            Category::Notes => "Notes",
            Category::Todo => "To-Do",
            Category::Pdfs => "PDFs",
            Category::Word => "Docs",
            Category::Sheets => "Sheets",
            Category::Slides => "Slides",
            Category::Images => "Images",
            Category::Audio => "Audio",
            Category::Folders => "Folders",
        }
    }

    /// The big title of the desk.
    pub fn title(self) -> &'static str {
        match self {
            Category::All => "Your Artefacts",
            Category::Notes => "Your Notes",
            Category::Todo => "To-Do Lists",
            Category::Pdfs => "Your PDFs",
            Category::Word => "Your Docs",
            Category::Sheets => "Your Sheets",
            Category::Slides => "Your Slides",
            Category::Images => "Your Images",
            Category::Audio => "Voice Notes",
            Category::Folders => "Your Folders",
        }
    }
}

/// The thought of the day.
#[derive(Clone, Debug)]
pub struct Thought {
    pub quote: String,
    pub reflection: String,
}

/// Light, dark or the system's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeChoice {
    System,
    Light,
    Dark,
}

/// Everything the screens show and change.
pub struct Data {
    /// Files and pictures picked from the device into Incognito: in no list,
    /// and deleted with the last Incognito tab.
    pub private: Vec<Document>,
    /// Files were added to the library: its list is to be read again.
    pub pull_library: bool,
    /// Which added folder of the device each of its documents is listed under.
    pub device_files: Vec<(DocId, String)>,
    pub private_photos: Vec<PhotoId>,
    pub documents: Vec<Document>,
    pub notes: Vec<Note>,
    pub todos: Vec<TodoList>,
    pub maps: Vec<MindMap>,
    /// The names of the phone's folders the user added.
    pub phone_folders: Vec<String>,
    /// The Quick to-do panel is out (launcher shortcut or tile) instead of the list page.
    pub quick_todo: bool,
    /// A map shown read-only (a text note seen as a map); dropped when left.
    pub map_preview: Option<MapId>,
    pub voices: Vec<Voice>,
    pub photos: Vec<Photo>,
    /// The last saved edit of each picture, from the photo editor.
    pub photo_edits: HashMap<PhotoId, PhotoEdit>,
    /// Files another app handed over, shown by Quick Preview; its card closes
    /// and expands through the platform when this is set.
    pub preview_external: bool,
    /// The open tabs (documents and pictures, ordinary and Incognito), each
    /// where it was left.
    pub tabs: crate::tabs::TabSet,
    /// Whether a file another app opens shows in the floating card first.
    pub quick_preview: bool,
    /// What Settings keeps (switches, language, name on comments, OCR models).
    pub prefs: SettingsPrefs,
    /// The app's own folder, where the choices are kept (Android).
    pub data_dir: Option<std::path::PathBuf>,
    /// The system is in dark mode (what `ThemeChoice::System` follows).
    pub system_dark: bool,
    /// Shortcut keys waiting for the viewer (`take_viewer_keys`), filled while Keyboard shortcuts is on.
    pub viewer_keys: Vec<ViewerKey>,
    /// The remembered glass settings, put on the theme in the first frame.
    pub pending_look: Option<crate::launch::Look>,
    /// Liquid glass is in Legacy mode: the Kotlin app's Crystal, without what it never had.
    pub glass_legacy: bool,
    /// The content of Word and slide documents, made when first opened.
    pub office: HashMap<DocId, crate::mock_office::OfficeDoc>,
    /// The document the Read aloud screen reads, set by whoever opens it.
    pub read_aloud_doc: Option<DocId>,
    /// The Read aloud screen's place per document: paragraph, word, speed index.
    pub aloud_screen: Vec<(String, [u32; 3])>,
    /// The file the Tools picker chose for the tool screen being opened.
    pub tool_doc: Option<DocId>,
    /// The page (0-based) a page tool opens on (Crop Page from the thumbnails).
    pub tool_page: Option<u32>,
    /// Files Combine starts with (the ticked files of Files, or the picker's).
    pub combine_files: Vec<DocId>,
    /// A viewer tool to start once the viewer opens (Tools: Edit PDF, Fill & Sign, Add comment).
    pub start_tool: Option<crate::screens::viewer::quick::QuickTool>,
    /// The button beside +: 0 voice note, 1 scan a QR code, 2 new note, 3 none.
    pub home_shortcut: usize,
    /// The Saved links page: links and their folders.
    pub saved_links: crate::screens::home::links::LinkLibrary,
    /// Recently opened documents, newest first.
    pub recents: Vec<DocId>,
    pub thought: Thought,
    pub owner_name: String,
    /// The folders made from the dock, newest last.
    pub folders: Vec<Folder>,
    /// The details My QR code holds.
    pub contact: Contact,
    /// The codes saved from the QR screen, in the order they were made.
    pub qr_library: Vec<SavedQr>,
    pub qr_designs: Vec<(String, crate::screens::qr::Style)>,
    pub qr_history: Vec<String>,
    pub qr_keep_history: bool,
    /// What the viewer remembers: Reading Mode and the read-aloud position.
    pub viewer_prefs: ViewerPrefs,
    pub theme: ThemeChoice,
    /// Categories hidden from the desk.
    pub hidden_categories: Vec<Category>,
    /// The order of the filter chips after "All".
    pub category_order: Vec<Category>,
    /// The order the user dragged the desk cards into, per shelf, by card key.
    pub desk_order: HashMap<Category, Vec<String>>,
    /// The desk cards the user resized, by card key.
    pub card_sizes: HashMap<String, CardSize>,
    /// A shelf another page asks the desk to open when it is shown again.
    pub desk_shelf: Option<Category>,
    /// The welcome was finished (or skipped). Off sends the app to Onboarding.
    pub onboarded: bool,
    /// Documents' pages, text, annotations, saving: the mock backend, or the
    /// engine once the app is given one (`backend::start`).
    pub backend: crate::backend::Handle,
    /// The photo files copied into the data dir (names inside its `photos` folder).
    pub photo_files: HashMap<PhotoId, String>,
    pub(crate) next_id: u32,
}

impl Default for Data {
    fn default() -> Self {
        Self::new()
    }
}

impl Data {
    pub fn doc(&self, id: DocId) -> Option<&Document> {
        self.documents.iter().chain(&self.private).find(|d| d.id == id)
    }
    pub fn note(&self, id: NoteId) -> Option<&Note> {
        self.notes.iter().find(|n| n.id == id)
    }
    pub fn note_mut(&mut self, id: NoteId) -> Option<&mut Note> {
        self.notes.iter_mut().find(|n| n.id == id)
    }
    pub fn todo(&self, id: ListId) -> Option<&TodoList> {
        self.todos.iter().find(|n| n.id == id)
    }
    pub fn todo_mut(&mut self, id: ListId) -> Option<&mut TodoList> {
        self.todos.iter_mut().find(|n| n.id == id)
    }
    pub fn map(&self, id: MapId) -> Option<&MindMap> {
        self.maps.iter().find(|n| n.id == id)
    }
    pub fn map_mut(&mut self, id: MapId) -> Option<&mut MindMap> {
        self.maps.iter_mut().find(|n| n.id == id)
    }
    pub fn voice(&self, id: VoiceId) -> Option<&Voice> {
        self.voices.iter().find(|n| n.id == id)
    }
    pub fn photo(&self, id: PhotoId) -> Option<&Photo> {
        self.photos.iter().find(|n| n.id == id)
    }

    /// A file another app handed over: it becomes a document of the app, named
    /// and sized as the file is, its kind from its extension.
    pub fn add_external(&mut self, name: &str, size_kb: u32) -> DocId {
        let ext = name.rsplit_once('.').map_or(String::new(), |(_, e)| e.to_ascii_lowercase());
        let kind = match ext.as_str() {
            "doc" | "docx" | "docm" | "dotx" | "dotm" | "odt" | "ott" | "rtf" => DocKind::Word,
            "ppt" | "pptx" | "pptm" | "pps" | "ppsx" | "pot" | "potx" => DocKind::Slides,
            "xls" | "xlsx" | "xlsm" | "csv" | "ods" => DocKind::Sheets,
            "txt" | "md" | "markdown" => DocKind::Text,
            _ => DocKind::Pdf,
        };
        let id = DocId(self.new_id());
        self.documents.push(Document {
            id,
            name: name.to_string(),
            kind,
            // The page count comes from the engine; a handed file shows what a typical one has.
            pages: if kind == DocKind::Sheets || kind == DocKind::Text { 1 } else { 4 },
            size_kb: size_kb.max(1),
            modified: Stamp::now(),
            starred: false,
            folder: "Opened".into(),
        });
        id
    }

    /// A file the app just wrote (a tool's output, a scan, a copy): registered
    /// with the library, listed at once and, when `recent`, put at the top of
    /// Recent. The whole list is read again from the library next frame
    /// (`pull_library`), so Files, Home and Recent all show it. `None` when
    /// the library can't take it (not a kind the app opens).
    pub fn adopt_file(&mut self, path: &std::path::Path, recent: bool) -> Option<DocId> {
        let id = self.backend.add_path(path).ok()?;
        self.pull_library = true;
        if self.doc(id).is_none() {
            // Shown this frame already; the library's own entry replaces it next frame.
            let listed = self.backend.library().and_then(|l| l.into_iter().find(|d| d.id == id));
            let doc = listed.unwrap_or_else(|| {
                let name = path.file_name().map_or_else(|| "Document".into(), |n| n.to_string_lossy().into_owned());
                let kind = crate::backend::library::kind_of(path).unwrap_or(DocKind::Pdf);
                let kb = std::fs::metadata(path).map_or(1, |m| m.len().div_ceil(1024).min(u32::MAX as u64) as u32);
                let folder = path
                    .parent()
                    .and_then(|p| p.file_name())
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                Document { id, name, kind, pages: 1, size_kb: kb.max(1), modified: Stamp::now(), starred: false, folder }
            });
            let mut doc = doc;
            if self.data_dir.as_ref().is_some_and(|own| path.starts_with(own) && !path.starts_with(own.join("device"))) {
                doc.folder = crate::screens::files::APP_FOLDER.to_string();
            }
            self.documents.insert(0, doc);
        }
        if recent {
            self.touch_recent(id);
            self.backend.touch_recent(id);
        }
        Some(id)
    }

    /// The office content of `id`, made on first use.
    pub fn office(&mut self, id: DocId) -> Option<&mut crate::mock_office::OfficeDoc> {
        if !self.office.contains_key(&id) {
            let made = crate::mock_office::OfficeDoc::make(self.doc(id)?);
            self.office.insert(id, made);
        }
        self.office.get_mut(&id)
    }

    /// The recent documents, newest first.
    pub fn recent_docs(&self) -> Vec<&Document> {
        self.recents.iter().filter_map(|id| self.doc(*id)).collect()
    }

    /// The starred documents.
    pub fn starred_docs(&self) -> Vec<&Document> {
        self.documents.iter().filter(|d| d.starred).collect()
    }

    /// Opens a document: it moves to the top of the recents.
    pub fn touch_recent(&mut self, id: DocId) {
        self.recents.retain(|r| *r != id);
        self.recents.insert(0, id);
    }

    /// Ticks or unticks one line of a list.
    pub fn toggle_todo(&mut self, list: ListId, item: usize) {
        if let Some(i) = self.todo_mut(list).and_then(|l| l.items.get_mut(item)) {
            i.done = !i.done;
        }
    }

    /// A fresh id for something new.
    pub fn new_id(&mut self) -> u32 {
        self.next_id += 1;
        self.next_id
    }

    /// Makes a folder called `name` (trimmed, at most 80 characters) and returns
    /// its id, or `None` for a blank name.
    pub fn new_folder(&mut self, name: &str) -> Option<FolderId> {
        let name: String = name.trim().chars().take(80).collect();
        if name.is_empty() {
            return None;
        }
        let id = FolderId(self.new_id());
        self.folders.push(Folder {
            id,
            name,
            created: Stamp::now(),
            icon: folder_icon(),
            notes: Vec::new(),
            files: Vec::new(),
        });
        Some(id)
    }

    pub fn folder(&self, id: FolderId) -> Option<&Folder> {
        self.folders.iter().find(|f| f.id == id)
    }

    pub fn folder_mut(&mut self, id: FolderId) -> Option<&mut Folder> {
        self.folders.iter_mut().find(|f| f.id == id)
    }

    /// The folder the note with desk key `key` is in.
    pub fn folder_holding(&self, key: &str) -> Option<FolderId> {
        self.folders.iter().find(|f| f.notes.iter().any(|k| k == key)).map(|f| f.id)
    }

    /// The folder document `name` is in.
    pub fn folder_holding_file(&self, name: &str) -> Option<FolderId> {
        self.folders.iter().find(|f| f.files.iter().any(|d| d.name == name)).map(|f| f.id)
    }

    /// Puts the note with desk key `key` in folder `to` and out of any other
    /// (a note is in one folder at most); `None` takes it out.
    pub fn put_in_folder(&mut self, key: &str, to: Option<FolderId>) {
        for f in &mut self.folders {
            f.notes.retain(|k| k != key);
        }
        if let Some(f) = to.and_then(|id| self.folder_mut(id)) {
            f.notes.insert(0, key.to_string());
        }
    }

    /// Puts document `file` in folder `to` and out of any other; `None` takes it out.
    pub fn put_file_in_folder(&mut self, file: FolderFile, to: Option<FolderId>) {
        for f in &mut self.folders {
            f.files.retain(|d| d.name != file.name);
        }
        if let Some(f) = to.and_then(|id| self.folder_mut(id)) {
            f.files.insert(0, file);
        }
    }

    /// Renames folder `id` (trimmed, at most 80 characters); false for a blank name.
    pub fn rename_folder(&mut self, id: FolderId, name: &str) -> bool {
        let name: String = name.trim().chars().take(80).collect();
        match self.folder_mut(id) {
            Some(f) if !name.is_empty() => {
                f.name = name;
                true
            }
            _ => false,
        }
    }

    /// Keeps the size card `key` was left at. `own` is the height its content
    /// takes: a card no larger than it would be anyway has no size of its own.
    pub fn set_card_size(&mut self, key: String, size: CardSize, own: f32) {
        // In steps, so cards set to about the same height line up.
        let height = (size.height / 8.0).round() * 8.0;
        let height = if height > own + 4.0 { height } else { 0.0 };
        if size.wide || height > 0.0 {
            self.card_sizes.insert(key, CardSize { wide: size.wide, height });
        } else {
            self.card_sizes.remove(&key);
        }
    }

    /// Forgets the sizes of cards whose note, list, map, voice note or folder
    /// is gone. A document's goes as the document is deleted.
    pub fn prune_card_sizes(&mut self) {
        let mut sizes = std::mem::take(&mut self.card_sizes);
        sizes.retain(|key, _| {
            let Some((kind, id)) = key.split_once('-') else { return true };
            let Ok(id) = id.parse() else { return false };
            match kind {
                "n" | "p" => self.note(NoteId(id)).is_some(),
                "l" => self.todo(ListId(id)).is_some(),
                "m" => self.map(MapId(id)).is_some(),
                "v" => self.voice(VoiceId(id)).is_some(),
                "f" => self.folder(FolderId(id)).is_some(),
                _ => true,
            }
        });
        self.card_sizes = sizes;
    }

    /// Deletes folder `id`; what was in it goes back to the desk.
    pub fn delete_folder(&mut self, id: FolderId) {
        self.folders.retain(|f| f.id != id);
    }

    /// Creates an empty text note and returns its id.
    pub fn new_note(&mut self) -> NoteId {
        let id = NoteId(self.new_id());
        self.notes.push(Note {
            id,
            title: String::new(),
            body: String::new(),
            updated: Stamp::now(),
            pinned: false,
            thought: false,
            pictures: Vec::new(),
            locked: false,
        });
        id
    }

    /// Creates an empty to-do list and returns its id.
    pub fn new_todo(&mut self) -> ListId {
        let id = ListId(self.new_id());
        self.todos.push(TodoList {
            id,
            title: String::new(),
            items: Vec::new(),
            updated: Stamp::now(),
            pinned: false,
            pictures: Vec::new(),
            archived: Vec::new(),
        });
        id
    }

    /// Creates a mind map with a root and returns its id.
    pub fn new_map(&mut self) -> MapId {
        let id = MapId(self.new_id());
        self.maps.push(MindMap {
            id,
            title: String::new(),
            nodes: vec![MapNode { text: "Main idea".into(), parent: None, side: 0, color: 0x1C2433 }],
            updated: Stamp::now(),
            pinned: false,
            look: Default::default(),
        });
        id
    }

    /// The categories shown as chips after "All": in the user's order, minus
    /// the hidden ones.
    pub fn shown_categories(&self) -> Vec<Category> {
        self.category_order.iter().copied().filter(|c| !self.hidden_categories.contains(c)).collect()
    }

    /// The desk's chips after "All": the shown categories, with Folders after
    /// Notes while there is at least one folder (Kotlin shows the chip then).
    pub fn desk_categories(&self) -> Vec<Category> {
        let mut shown: Vec<Category> = self
            .shown_categories()
            .into_iter()
            .filter(|c| *c != Category::All && *c != Category::Folders)
            .collect();
        if !self.folders.is_empty() && !self.hidden_categories.contains(&Category::Folders) {
            let at = shown.iter().position(|c| *c == Category::Notes).map_or(0, |i| i + 1);
            shown.insert(at, Category::Folders);
        }
        shown
    }

    /// The fake data set.
    pub fn new() -> Self {
        let doc = |id: u32,
                   name: &str,
                   kind: DocKind,
                   pages: u32,
                   size_kb: u32,
                   modified: Stamp,
                   starred: bool,
                   folder: &str| Document {
            id: DocId(id),
            name: name.into(),
            kind,
            pages,
            size_kb,
            modified,
            starred,
            folder: folder.into(),
        };
        let documents = vec![
            doc(1, "Q3 report.pdf", DocKind::Pdf, 12, 2480, Stamp::minutes(25), true, "Documents"),
            doc(2, "Scan 2026-12-22 18.04.pdf", DocKind::Pdf, 2, 940, Stamp::hours(20), false, "Scans"),
            doc(3, "Meeting minutes.docx", DocKind::Word, 4, 96, Stamp::hours(3), false, "Documents"),
            doc(4, "Budget 2027.xlsx", DocKind::Sheets, 3, 188, Stamp::days(1), true, "Documents"),
            doc(5, "Pitch deck.pptx", DocKind::Slides, 18, 5320, Stamp::days(2), false, "Downloads"),
            doc(6, "Release notes.txt", DocKind::Text, 1, 6, Stamp::days(3), false, "Downloads"),
            doc(7, "Lease agreement.pdf", DocKind::Pdf, 9, 1310, Stamp::days(4), false, "Documents"),
            doc(8, "Invoice_0042.pdf", DocKind::Pdf, 1, 74, Stamp::days(6), false, "Downloads"),
            doc(9, "Travel plan.docx", DocKind::Word, 2, 58, Stamp::days(8), false, "Documents"),
            doc(10, "Sales by region.xlsx", DocKind::Sheets, 5, 402, Stamp::days(11), false, "Downloads"),
            doc(11, "Scan 2026-12-10 09.12.pdf", DocKind::Pdf, 1, 612, Stamp::days(13), false, "Scans"),
            doc(12, "Onboarding.pptx", DocKind::Slides, 11, 3120, Stamp::days(20), false, "Downloads"),
        ];
        let recents = vec![1, 3, 2, 4, 5, 6, 7, 8].into_iter().map(DocId).collect();

        let notes = vec![
            Note {
                id: NoteId(1),
                title: "Design review".into(),
                body: "Agenda\nThe glass desk needs a softer shadow and the menu a quicker close.".into(),
                updated: Stamp::minutes(40),
                pinned: false,
                thought: false,
                pictures: vec![],
                locked: false,
            },
            Note {
                id: NoteId(2),
                title: "Thought of the day".into(),
                body: "Every day is a fresh start. Embrace it with **hope and courage**, and let each moment inspire you to grow and shine **brighter** than before.".into(),
                updated: Stamp::hours(1),
                pinned: false,
                thought: true,
                pictures: vec![],
                locked: false,
            },
            Note {
                id: NoteId(3),
                title: "Trip to Lisbon".into(),
                body: "# Trip to Lisbon\nBook the tram ride, find the custard tarts, pack the camera.".into(),
                updated: Stamp::days(1),
                pinned: false,
                thought: false,
                pictures: vec![PhotoId(1), PhotoId(2)],
                locked: false,
            },
            Note {
                id: NoteId(4),
                title: String::new(),
                body: "# Ideas for the weekend\nA long walk, the market, and finish the book.".into(),
                updated: Stamp::days(3),
                pinned: false,
                thought: false,
                pictures: vec![PhotoId(3)],
                locked: false,
            },
        ];
        let photos = vec![
            Photo { id: PhotoId(1), note: NoteId(3), list: None, seed: 11 },
            Photo { id: PhotoId(2), note: NoteId(3), list: None, seed: 23 },
            Photo { id: PhotoId(3), note: NoteId(4), list: None, seed: 37 },
        ];
        let item = |t: &str, done: bool| TodoItem { text: t.into(), done, completed_at: None };
        let todos = vec![
            TodoList {
                id: ListId(1),
                title: "Groceries".into(),
                items: vec![
                    item("Milk", true),
                    item("Eggs", false),
                    item("Bread", true),
                    item("Coffee", false),
                    item("Olive oil", false),
                ],
                updated: Stamp::minutes(90),
                pinned: false,
                pictures: Vec::new(),
                archived: Vec::new(),
            },
            // Created last, so the newest: it leads the desk.
            TodoList {
                id: ListId(2),
                title: "Onboarding".into(),
                items: vec![
                    item("Choose a theme", false),
                    item("Customize your toolbar", false),
                    item("Try Quick Look", false),
                ],
                updated: Stamp::minutes(5),
                pinned: false,
                pictures: Vec::new(),
                archived: Vec::new(),
            },
        ];
        let node = |t: &str, parent: Option<usize>, side: i8, color: u32| MapNode {
            text: t.into(),
            parent,
            side,
            color,
        };
        let maps = vec![MindMap {
            id: MapId(1),
            title: "Launch plan".into(),
            nodes: vec![
                node("Launch plan", None, 0, 0x14152B),
                node("Marketing", Some(0), -1, 0xFF4F8B),
                node("Design", Some(0), 1, 0x0A84FF),
                node("Engineering", Some(0), 1, 0x12B886),
                node("Hire", Some(3), 1, 0x8E8E93),
            ],
            updated: Stamp::hours(2),
            pinned: false,
            look: Default::default(),
        }];
        let voices = vec![
            Voice {
                id: VoiceId(1),
                title: "Voice note 1".into(),
                duration_ms: 42_000,
                updated: Stamp::hours(5),
                pinned: false,
            },
            Voice {
                id: VoiceId(2),
                title: "Ideas for the launch".into(),
                duration_ms: 95_000,
                updated: Stamp::days(2),
                pinned: true,
            },
            Voice {
                id: VoiceId(3),
                title: "Shopping list".into(),
                duration_ms: 18_000,
                updated: Stamp::days(6),
                pinned: false,
            },
        ];

        let category_order = vec![
            Category::Notes,
            Category::Todo,
            Category::Pdfs,
            Category::Word,
            Category::Sheets,
            Category::Slides,
            Category::Images,
            Category::Audio,
            Category::Folders,
        ];
        Self {
            backend: Box::new(crate::backend::MockBackend::with_documents(documents.clone())),
            pull_library: false,
            device_files: Vec::new(),
            private: Vec::new(),
            private_photos: Vec::new(),
            documents,
            notes,
            todos,
            maps,
            voices,
            photos,
            photo_edits: HashMap::new(),
            glass_legacy: false,
            pending_look: None,
            preview_external: false,
            map_preview: None,
            quick_todo: false,
            tabs: crate::tabs::TabSet::default(),
            quick_preview: true,
            prefs: SettingsPrefs::default(),
            data_dir: None,
            system_dark: false,
            office: HashMap::new(),
            read_aloud_doc: None,
            aloud_screen: Vec::new(),
            tool_doc: None,
            tool_page: None,
            combine_files: Vec::new(),
            start_tool: None,
            home_shortcut: 0,
            saved_links: Default::default(),
            recents,
            thought: thought_for_day(Stamp::now().epoch_day()),
            owner_name: String::new(),
            folders: Vec::new(),
            contact: Contact::default(),
            qr_designs: Vec::new(),
            qr_history: Vec::new(),
            qr_keep_history: false,
            viewer_prefs: ViewerPrefs::default(),
            viewer_keys: Vec::new(),
            qr_library: vec![
                SavedQr {
                    id: 1,
                    name: "Studio Wi-Fi".into(),
                    content: "WIFI:T:WPA;S:Studio guest;P:artefact-2026;;".into(),
                    favorite: true,
                    style: Default::default(),
                },
                SavedQr {
                    id: 2,
                    name: "Portfolio".into(),
                    content: "https://artefact.app/portfolio".into(),
                    favorite: false,
                    style: Default::default(),
                },
            ],
            theme: ThemeChoice::Light,
            hidden_categories: Vec::new(),
            phone_folders: Vec::new(),
            category_order,
            desk_order: HashMap::new(),
            card_sizes: HashMap::new(),
            desk_shelf: None,
            onboarded: true,
            photo_files: HashMap::new(),
            next_id: 100,
        }
    }
}

/// What Settings keeps between starts. Rows that only the phone can act on
/// (app lock, Recents cards, preferred apps) keep their choice here for the host.
/// A link kept in Saved links (Kotlin `SavedLink`).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SavedLink {
    pub id: String,
    pub url: String,
    pub title: String,
    pub folder: Option<String>,
}

/// A folder of saved links.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LinkFolder {
    pub id: String,
    pub name: String,
}

/// The saved links and their folders, newest link first.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct LinkLibrary {
    pub links: Vec<SavedLink>,
    pub folders: Vec<LinkFolder>,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SettingsPrefs {
    pub night_mode: bool,
    pub keep_copies: bool,
    /// The phone's added folders as chips on Home.
    pub folder_chips: bool,
    pub keep_screen_on: bool,
    pub status_bar: bool,
    pub search_count: bool,
    pub shortcuts: bool,
    pub offer_suggestions: bool,
    pub dock_search: bool,
    /// The + menu's items in the user's order (their keys); empty: the usual one.
    pub create_order: Vec<String>,
    /// The + menu's items the user switched on or off.
    pub create_switched: std::collections::BTreeMap<String, bool>,
    pub open_button: bool,
    pub pdf_recents_cards: bool,
    pub app_lock: bool,
    /// Solid surfaces instead of Liquid Glass.
    pub clean: bool,
    /// The language chosen for the app (index into Settings' list); none: the phone's.
    pub language: Option<usize>,
    /// Read aloud's language tag; none: the phone's.
    pub speech_tag: Option<String>,
    /// Your name on comments.
    pub author: String,
    /// Text recognition: the chosen language file, none for English.
    pub ocr_model: Option<String>,
    /// The language files imported (file names in the app's `ocr/` folder).
    pub ocr_models: Vec<String>,
    /// Apps Quick Preview's Open offers (package names), the host fills it.
    pub preferred_apps: Vec<String>,
    /// The picture chosen for the Gallery wallpaper, in the app's files.
    pub wallpaper_picture: Option<String>,
    /// Which sky sits behind the app.
    pub wallpaper: crate::screens::settings::Wallpaper,
    /// The face of the interface text.
    pub font: crate::screens::settings::AppFont,
}

/// A key of the viewer's keyboard shortcuts (Settings > Keyboard shortcuts),
/// as Kotlin `viewerKey` takes them. `lib.rs` queues them in `Data::viewer_keys`;
/// the viewer drains the queue (`Data::take_viewer_keys`) and acts on them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewerKey {
    NextPage,
    PreviousPage,
    /// The arrow keys: a tenth of the view.
    ScrollDown,
    ScrollUp,
    ScrollRight,
    ScrollLeft,
    Print,
    ZoomIn,
    ZoomOut,
}

impl SettingsPrefs {
    /// In a document the Share button becomes Open, for another file (hold it to share).
    pub fn open_button_in_viewer(&self) -> bool {
        self.open_button
    }
    /// Find shows "3 of 12".
    pub fn search_count(&self) -> bool {
        self.search_count
    }
    /// The status bar shows with the toolbars in documents.
    pub fn status_bar_in_documents(&self) -> bool {
        self.status_bar
    }
    /// The viewer takes keys from a keyboard.
    pub fn keyboard_shortcuts(&self) -> bool {
        self.shortcuts
    }
}

impl Data {
    /// The shortcut keys pressed since the viewer last asked, oldest first.
    pub fn take_viewer_keys(&mut self) -> Vec<ViewerKey> {
        std::mem::take(&mut self.viewer_keys)
    }
}

impl Default for SettingsPrefs {
    fn default() -> Self {
        Self {
            night_mode: false,
            keep_copies: false,
            folder_chips: true,
            keep_screen_on: false,
            status_bar: false,
            search_count: false,
            shortcuts: false,
            offer_suggestions: true,
            dock_search: false,
            create_order: Vec::new(),
            create_switched: Default::default(),
            open_button: false,
            pdf_recents_cards: false,
            app_lock: false,
            clean: false,
            language: None,
            speech_tag: None,
            author: String::new(),
            ocr_model: None,
            ocr_models: Vec::new(),
            preferred_apps: Vec::new(),
            wallpaper_picture: None,
            wallpaper: Default::default(),
            font: Default::default(),
        }
    }
}
