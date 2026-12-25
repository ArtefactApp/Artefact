//! The words of the app in the 12 languages of the Kotlin app.
//!
//! The text comes from the Kotlin app's `res/values*/strings.xml`: the script
//! `rust-app/tools/gen_i18n.py` copies the keys the Rust code asks for into
//! `assets/i18n/<tag>.tsv`, and this module reads them. English is the table
//! of `values/strings.xml`, so a word never translated falls back to it.
//!
//! ```ignore
//! ui.heading(tr("settings_title"));
//! let line = trf("home_delete_files_body", &[&name]);   // %1$s, %s, %d
//! let title = plural("home_delete_files_title", 3);      // "Delete 3 files?"
//! ```
//!
//! The keys are the Kotlin resource names. After adding a key to the code, run
//! `python3 rust-app/tools/gen_i18n.py`; the test `every_key_is_in_the_table`
//! fails until the table has it.

use std::collections::HashMap;
use std::fmt::Display;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The languages, as the Kotlin app lists them (`AppLocale.supportedTags`).
pub const TAGS: [&str; 12] = ["en", "ar", "de", "es", "fr", "it", "pt", "pt-BR", "ru", "tr", "vi", "zh-CN"];

/// Each language's name in itself (`Locale.getDisplayName` of its own tag).
pub const NAMES: [&str; 12] = [
    "English",
    "العربية",
    "Deutsch",
    "Español",
    "Français",
    "Italiano",
    "Português",
    "Português (Brasil)",
    "Русский",
    "Türkçe",
    "Tiếng Việt",
    "简体中文",
];

const FILES: [&str; 12] = [
    include_str!("../assets/i18n/en.tsv"),
    include_str!("../assets/i18n/ar.tsv"),
    include_str!("../assets/i18n/de.tsv"),
    include_str!("../assets/i18n/es.tsv"),
    include_str!("../assets/i18n/fr.tsv"),
    include_str!("../assets/i18n/it.tsv"),
    include_str!("../assets/i18n/pt.tsv"),
    include_str!("../assets/i18n/pt-BR.tsv"),
    include_str!("../assets/i18n/ru.tsv"),
    include_str!("../assets/i18n/tr.tsv"),
    include_str!("../assets/i18n/vi.tsv"),
    include_str!("../assets/i18n/zh-CN.tsv"),
];

type Table = HashMap<&'static str, &'static str>;

static TABLES: [OnceLock<Table>; 12] = [const { OnceLock::new() }; 12];
static CURRENT: AtomicUsize = AtomicUsize::new(0);

/// Reads a table. Lines with an escape get their text leaked once (a table
/// is read once per run), the rest point into the embedded file.
fn parse(text: &'static str) -> Table {
    let mut t = Table::new();
    for line in text.lines() {
        let Some((key, value)) = line.split_once('\t') else { continue };
        let value: &'static str = if value.contains('\\') {
            let mut out = String::with_capacity(value.len());
            let mut chars = value.chars();
            while let Some(c) = chars.next() {
                if c != '\\' {
                    out.push(c);
                    continue;
                }
                match chars.next() {
                    Some('n') => out.push('\n'),
                    Some('t') => out.push('\t'),
                    Some(o) => out.push(o),
                    None => {}
                }
            }
            Box::leak(out.into_boxed_str())
        } else {
            value
        };
        t.insert(key, value);
    }
    t
}

fn table(i: usize) -> &'static Table {
    TABLES[i].get_or_init(|| parse(FILES[i]))
}

/// The index of `tag` (`pt-BR`, `zh-CN`, or a plain language as `de`), or the
/// closest language the app has; none for a language it does not.
pub fn index_of(tag: &str) -> Option<usize> {
    let tag = tag.replace('_', "-");
    if let Some(i) = TAGS.iter().position(|t| t.eq_ignore_ascii_case(&tag)) {
        return Some(i);
    }
    let lang = tag.split('-').next().unwrap_or("").to_ascii_lowercase();
    match lang.as_str() {
        // Kotlin `AppLocale.normalize`: Chinese as written in China, Singapore, Malaysia, or unmarked.
        "zh" => {
            let region = tag.split('-').next_back().unwrap_or("").to_ascii_uppercase();
            let simplified = tag.eq_ignore_ascii_case("zh")
                || tag.to_ascii_lowercase().contains("hans")
                || ["CN", "SG", "MY"].contains(&region.as_str());
            simplified.then_some(11)
        }
        "pt" => Some(if tag.to_ascii_uppercase().ends_with("BR") { 7 } else { 6 }),
        other => TAGS.iter().position(|t| *t == other),
    }
}

/// Picks the language of the app by its index in [`TAGS`].
pub fn set_language(i: usize) {
    CURRENT.store(i.min(TAGS.len() - 1), Ordering::Relaxed);
}

/// The language in use, an index in [`TAGS`].
pub fn language() -> usize {
    CURRENT.load(Ordering::Relaxed)
}

/// Picks the language the phone speaks (or the user's choice when there is
/// one: `chosen` is an index in [`TAGS`]). `system` is a language tag such as
/// `de-DE` or a `LANG` value; English when the app has no such language.
pub fn choose(chosen: Option<usize>, system: &str) {
    set_language(chosen.or_else(|| index_of(system)).unwrap_or(0));
}

/// The language tag of the phone: `ARTEFACT_LOCALE` (the Android activity
/// hands it over), else `LC_ALL`, `LC_MESSAGES` or `LANG` as a desktop has them.
pub fn system_tag() -> String {
    for var in ["ARTEFACT_LOCALE", "LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(v) = std::env::var(var) {
            let v = v.split(['.', '@']).next().unwrap_or("").to_string();
            if !v.is_empty() && v != "C" && v != "POSIX" {
                return v;
            }
        }
    }
    "en".into()
}

/// The name (in itself) of the language the phone speaks, when the app has it.
pub fn system_name() -> &'static str {
    static NAME: OnceLock<&'static str> = OnceLock::new();
    NAME.get_or_init(|| index_of(&system_tag()).map_or(NAMES[0], |i| NAMES[i]))
}

/// Whether the language is written right to left.
pub fn rtl() -> bool {
    language() == 1
}

/// The text of `key` in the language in use, in English when it has none,
/// and a question mark when even English does not.
pub fn tr(key: &str) -> &'static str {
    // A key nobody generated shows as a question mark; `every_key_is_in_the_table` finds it.
    tr_in(language(), key).unwrap_or("?")
}

/// The text of `key` when some language table has it.
pub fn tr_opt(key: &str) -> Option<&'static str> {
    tr_in(language(), key)
}

fn tr_in(lang: usize, key: &str) -> Option<&'static str> {
    table(lang).get(key).or_else(|| table(0).get(key)).copied()
}

/// Marks a key kept in a const table; `tt` turns it into text where it is drawn.
pub const fn tk(key: &'static str) -> &'static str {
    key
}

/// The text of a table entry: its translation when it is a key (`tk("key")`),
/// else the entry itself (English with no Kotlin key).
pub fn tt(entry: &'static str) -> &'static str {
    tr_opt(entry).unwrap_or(entry)
}

/// `tr(key)` with the placeholders (`%s`, `%d`, `%1$s`, `%2$d`) filled by `args`.
pub fn trf(key: &str, args: &[&dyn Display]) -> String {
    fill(tr(key), args)
}

/// Fills Android format placeholders: `%s` and `%d` take the next argument,
/// `%1$s` the first, `%%` is a percent sign.
pub fn fill(text: &str, args: &[&dyn Display]) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    let mut next = 0;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        if chars.peek() == Some(&'%') {
            chars.next();
            out.push('%');
            continue;
        }
        // %[n$][flags][width][.precision](s|d|f)
        let mut spec = String::new();
        while let Some(&p) = chars.peek() {
            chars.next();
            if p.is_ascii_alphabetic() {
                spec.push(p);
                break;
            }
            spec.push(p);
        }
        let index = spec.split_once('$').and_then(|(n, _)| n.parse::<usize>().ok());
        let at = index.map_or_else(
            || {
                next += 1;
                next - 1
            },
            |n| n.saturating_sub(1),
        );
        match args.get(at) {
            Some(a) => out.push_str(&a.to_string()),
            None => {
                out.push('%');
                out.push_str(&spec);
            }
        }
    }
    out
}

/// The plural form of `n` in the language `tag`: CLDR's `zero`, `one`, `two`,
/// `few`, `many` or `other`.
pub fn category(tag: &str, n: i64) -> &'static str {
    let n = n.unsigned_abs();
    match tag {
        "ar" => match n {
            0 => "zero",
            1 => "one",
            2 => "two",
            _ => match n % 100 {
                3..=10 => "few",
                11..=99 => "many",
                _ => "other",
            },
        },
        "ru" => match (n % 10, n % 100) {
            (1, r) if r != 11 => "one",
            (2..=4, r) if !(12..=14).contains(&r) => "few",
            _ => "many",
        },
        "fr" | "pt-BR" => {
            if n <= 1 {
                "one"
            } else {
                "other"
            }
        }
        "vi" | "zh-CN" => "other",
        _ => {
            if n == 1 {
                "one"
            } else {
                "other"
            }
        }
    }
}

/// The text of the plural `key` for `n`, with `%d` (or `%1$d`) filled by `n`.
pub fn plural(key: &str, n: i64) -> String {
    let tag = TAGS[language()];
    let want = category(tag, n);
    let find = |lang: usize, q: &str| table(lang).get(format!("{key}#{q}").as_str()).copied();
    let text = find(language(), want)
        .or_else(|| find(language(), "other"))
        .or_else(|| find(0, if n == 1 { "one" } else { "other" }))
        .or_else(|| find(0, "other"))
        .unwrap_or(key);
    fill(text, &[&n])
}

// ----- dates, in the chosen language (CLDR's short months, medium dates) -----

const fn pack<const N: usize>(s: [&'static str; N]) -> [&'static str; N] {
    s
}

/// Short month names per language, in [`TAGS`] order.
const MONTHS: [[&str; 12]; 12] = [
    pack(["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]),
    pack(["يناير", "فبراير", "مارس", "أبريل", "مايو", "يونيو", "يوليو", "أغسطس", "سبتمبر", "أكتوبر", "نوفمبر", "ديسمبر"]),
    pack(["Jan.", "Feb.", "März", "Apr.", "Mai", "Juni", "Juli", "Aug.", "Sept.", "Okt.", "Nov.", "Dez."]),
    pack(["ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sept", "oct", "nov", "dic"]),
    pack(["janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc."]),
    pack(["gen", "feb", "mar", "apr", "mag", "giu", "lug", "ago", "set", "ott", "nov", "dic"]),
    pack(["jan.", "fev.", "mar.", "abr.", "mai.", "jun.", "jul.", "ago.", "set.", "out.", "nov.", "dez."]),
    pack(["jan.", "fev.", "mar.", "abr.", "mai.", "jun.", "jul.", "ago.", "set.", "out.", "nov.", "dez."]),
    pack(["янв.", "февр.", "мар.", "апр.", "мая", "июн.", "июл.", "авг.", "сент.", "окт.", "нояб.", "дек."]),
    pack(["Oca", "Şub", "Mar", "Nis", "May", "Haz", "Tem", "Ağu", "Eyl", "Eki", "Kas", "Ara"]),
    pack(["thg 1", "thg 2", "thg 3", "thg 4", "thg 5", "thg 6", "thg 7", "thg 8", "thg 9", "thg 10", "thg 11", "thg 12"]),
    pack(["1月", "2月", "3月", "4月", "5月", "6月", "7月", "8月", "9月", "10月", "11月", "12月"]),
];

/// Weekday names per language, Monday first.
const WEEKDAYS: [[&str; 7]; 12] = [
    ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"],
    ["الاثنين", "الثلاثاء", "الأربعاء", "الخميس", "الجمعة", "السبت", "الأحد"],
    ["Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag", "Sonntag"],
    ["lunes", "martes", "miércoles", "jueves", "viernes", "sábado", "domingo"],
    ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"],
    ["lunedì", "martedì", "mercoledì", "giovedì", "venerdì", "sabato", "domenica"],
    ["segunda-feira", "terça-feira", "quarta-feira", "quinta-feira", "sexta-feira", "sábado", "domingo"],
    ["segunda-feira", "terça-feira", "quarta-feira", "quinta-feira", "sexta-feira", "sábado", "domingo"],
    ["понедельник", "вторник", "среда", "четверг", "пятница", "суббота", "воскресенье"],
    ["Pazartesi", "Salı", "Çarşamba", "Perşembe", "Cuma", "Cumartesi", "Pazar"],
    ["Thứ Hai", "Thứ Ba", "Thứ Tư", "Thứ Năm", "Thứ Sáu", "Thứ Bảy", "Chủ Nhật"],
    ["星期一", "星期二", "星期三", "星期四", "星期五", "星期六", "星期日"],
];

/// The weekday (0 = Monday) in the chosen language.
pub fn weekday_name(i: usize) -> &'static str {
    WEEKDAYS[language()][i % 7]
}

/// A day as the chosen language's medium date: "Dec 23, 2026", "23.12.2026",
/// "23 déc. 2026", "2026年12月23日".
pub fn medium_date(y: i32, m: u32, d: u32) -> String {
    let l = language();
    let mon = MONTHS[l][(m as usize + 11) % 12];
    match TAGS[l] {
        "en" => format!("{mon} {d}, {y}"),
        "de" => format!("{d}.{m:02}.{y}"),
        "pt" | "pt-BR" => format!("{d} de {mon} de {y}"),
        "ru" => format!("{d} {mon} {y} г."),
        "vi" => format!("{d} {mon}, {y}"),
        "zh-CN" => format!("{y}年{m}月{d}日"),
        _ => format!("{d} {mon} {y}"),
    }
}

/// The day and month without the year: "Dec 23", "23.12.", "23 déc.".
pub fn month_day(m: u32, d: u32) -> String {
    let l = language();
    let mon = MONTHS[l][(m as usize + 11) % 12];
    match TAGS[l] {
        "en" => format!("{mon} {d}"),
        "de" => format!("{d}.{m:02}."),
        "pt" | "pt-BR" => format!("{d} de {mon}"),
        "zh-CN" => format!("{m}月{d}日"),
        _ => format!("{d} {mon}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every key the code asks for is in the English table.
    #[test]
    fn every_key_is_in_the_table() {
        let call = ["tr(\"", "trf(\"", "plural(\"", "tr_opt(\""];
        let mut missing = Vec::new();
        let mut stack = vec![std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/src"))];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") && !p.ends_with("i18n.rs") {
                    let text = std::fs::read_to_string(&p).unwrap_or_default();
                    for start in call {
                        for (at, _) in text.match_indices(start) {
                            let before = text[..at].chars().next_back();
                            if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                                continue;
                            }
                            let rest = &text[at + start.len()..];
                            let Some(end) = rest.find('"') else { continue };
                            let key = &rest[..end];
                            let plural = format!("{key}#other");
                            if !table(0).contains_key(key) && !table(0).contains_key(plural.as_str()) {
                                missing.push(format!("{key} ({})", p.display()));
                            }
                        }
                    }
                }
            }
        }
        assert!(missing.is_empty(), "run python3 rust-app/tools/gen_i18n.py: missing {missing:?}");
    }

    #[test]
    fn finds_the_language_of_a_tag() {
        assert_eq!(index_of("de-DE"), Some(2));
        assert_eq!(index_of("pt_BR"), Some(7));
        assert_eq!(index_of("pt-PT"), Some(6));
        assert_eq!(index_of("zh-Hans-CN"), Some(11));
        assert_eq!(index_of("zh-TW"), None);
        assert_eq!(index_of("ja"), None);
        assert_eq!(index_of("en_US"), Some(0));
    }

    #[test]
    fn fills_placeholders() {
        assert_eq!(fill("%d files", &[&3]), "3 files");
        assert_eq!(fill("%2$s then %1$s", &[&"a", &"b"]), "b then a");
        assert_eq!(fill("100%% of %s", &[&"x"]), "100% of x");
    }

    #[test]
    fn plural_forms_follow_the_language() {
        assert_eq!(category("en", 1), "one");
        assert_eq!(category("en", 0), "other");
        assert_eq!(category("fr", 0), "one");
        assert_eq!(category("ru", 21), "one");
        assert_eq!(category("ru", 3), "few");
        assert_eq!(category("ru", 11), "many");
        assert_eq!(category("ar", 2), "two");
        assert_eq!(category("ar", 11), "many");
        assert_eq!(category("zh-CN", 1), "other");
    }
}
