//! Spell check for the editor: a small English word list (`words.txt`), no
//! system checker. A word is a typo when it is not in the list (also with
//! common endings taken off) and a listed word is one edit away (two for
//! long words), so names and rare words that nothing resembles stay clean.
//! Like Kotlin `SpellCheck`: words are letters and apostrophes, at most 200
//! are checked, up to 3 suggestions each.

use std::collections::HashSet;
use std::sync::OnceLock;

const MAX_WORDS: usize = 200;
const MAX_SUGGESTIONS: usize = 3;

fn dictionary() -> &'static HashSet<&'static str> {
    static WORDS: OnceLock<HashSet<&'static str>> = OnceLock::new();
    WORDS.get_or_init(|| include_str!("words.txt").split_whitespace().collect())
}

/// The words of `text` as byte ranges.
pub fn words(text: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut start = None;
    let apostrophe = |c: char| c == '\'' || c == '\u{2019}';
    let mut prev_letter = false;
    for (i, c) in text.char_indices() {
        let inside = c.is_alphabetic() || (apostrophe(c) && prev_letter);
        prev_letter = c.is_alphabetic();
        match (inside, start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                out.push((s, i));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        out.push((s, text.len()));
    }
    // A trailing apostrophe is not part of the word.
    for r in &mut out {
        while text[r.0..r.1].ends_with(apostrophe) {
            r.1 -= text[r.0..r.1].chars().next_back().map_or(1, char::len_utf8);
        }
    }
    out.retain(|r| r.1 > r.0);
    out
}

/// Whether the (lowercased) word is in the list, or its stem is.
fn known(w: &str) -> bool {
    let d = dictionary();
    let w = w.replace('\u{2019}', "'");
    if d.contains(w.as_str()) {
        return true;
    }
    let w = w.strip_suffix("'s").or_else(|| w.strip_suffix("s'")).unwrap_or(&w).to_string();
    if d.contains(w.as_str()) {
        return true;
    }
    for suf in ["s", "es", "ed", "d", "ing", "ly", "er", "ers", "est", "ness", "ment", "ments", "ful", "able", "ion", "ions"] {
        let Some(stem) = w.strip_suffix(suf) else { continue };
        if stem.len() < 2 {
            continue;
        }
        let mut tries = vec![stem.to_string(), format!("{stem}e")];
        if let Some(y) = stem.strip_suffix('i') {
            tries.push(format!("{y}y"));
        }
        // stopped, running: a doubled last letter
        let b = stem.as_bytes();
        if b.len() > 2 && b[b.len() - 1] == b[b.len() - 2] {
            tries.push(stem[..stem.len() - 1].to_string());
        }
        if tries.iter().any(|t| d.contains(t.as_str())) {
            return true;
        }
    }
    false
}

/// Edits (insert, delete, change, swap of neighbours) between two words, up
/// to `limit`; more than that is `limit + 1`.
fn distance(a: &str, b: &str, limit: usize) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.len().abs_diff(b.len()) > limit {
        return limit + 1;
    }
    let mut rows = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in rows.iter_mut().enumerate() {
        row[0] = i;
    }
    for j in 0..=b.len() {
        rows[0][j] = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut v = (rows[i - 1][j] + 1).min(rows[i][j - 1] + 1).min(rows[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                v = v.min(rows[i - 2][j - 2] + 1);
            }
            rows[i][j] = v;
        }
    }
    rows[a.len()][b.len()]
}

fn reach(len: usize) -> usize {
    if len >= 7 { 2 } else { 1 }
}

/// Up to three listed words near `word`, closest first, in the word's case.
pub fn suggestions(word: &str) -> Vec<String> {
    let lower = word.to_lowercase().replace('\u{2019}', "'");
    let limit = reach(lower.chars().count());
    // Closest first; at the same distance the same letters swapped round
    // ("teh" is "the", not "tea"), then the same first letter and length.
    let letters = |w: &str| {
        let mut c: Vec<char> = w.chars().collect();
        c.sort_unstable();
        c
    };
    let (typed, first, len) = (letters(&lower), lower.chars().next(), lower.chars().count());
    let mut found: Vec<((usize, bool, bool, usize), &str)> = dictionary()
        .iter()
        .filter(|d| d.len() >= 2)
        .filter_map(|d| {
            let k = distance(&lower, d, limit);
            (k >= 1 && k <= limit).then(|| {
                let rank = (k, letters(d) != typed, d.chars().next() != first, d.chars().count().abs_diff(len));
                (rank, *d)
            })
        })
        .collect();
    // Among equals, the same letters in another order (a typo) come first.
    let letters = |w: &str| {
        let mut c: Vec<char> = w.chars().collect();
        c.sort_unstable();
        c
    };
    let mine = letters(&lower);
    found.sort_by_key(|(k, w)| (*k, letters(w) != mine, *w));
    let upper = word.chars().next().is_some_and(char::is_uppercase);
    let all_upper = word.chars().count() > 1 && word.chars().all(|c| !c.is_lowercase());
    found
        .into_iter()
        .take(MAX_SUGGESTIONS)
        .map(|(_, w)| {
            if all_upper {
                w.to_uppercase()
            } else if upper {
                let mut c = w.chars();
                c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
            } else {
                w.to_string()
            }
        })
        .collect()
}

/// The misspelt words of `text` as byte ranges.
pub fn misspelt(text: &str) -> Vec<(usize, usize)> {
    words(text)
        .into_iter()
        .take(MAX_WORDS)
        .filter(|(a, b)| {
            let w = &text[*a..*b];
            let n = w.chars().count();
            // Short words, numbers, SHOUTING and CamelCase are left alone.
            if n < 3 || w.chars().skip(1).any(char::is_uppercase) {
                return false;
            }
            let lower = w.to_lowercase();
            !known(&lower) && !suggestions(w).is_empty()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_typos_and_keeps_words() {
        let text = "The quick brown fox jumpd over teh lazy dog and ran home.";
        let bad: Vec<&str> = misspelt(text).iter().map(|(a, b)| &text[*a..*b]).collect();
        assert!(bad.contains(&"teh"), "{bad:?}");
        assert!(!bad.contains(&"The") && !bad.contains(&"ran") && !bad.contains(&"home"), "{bad:?}");
    }

    #[test]
    fn endings_are_known() {
        let text = "We walked and stopped, running quickly with friends.";
        assert!(misspelt(text).is_empty(), "{:?}", misspelt(text));
    }

    #[test]
    fn suggests_in_the_words_case() {
        assert_eq!(suggestions("teh").first().map(String::as_str), Some("the"));
        assert_eq!(suggestions("Teh").first().map(String::as_str), Some("The"));
        assert!(suggestions("zzzzzz").is_empty());
    }

    #[test]
    fn words_are_letters_and_apostrophes() {
        let t = "don't 'quoted' x2 caf\u{e9}";
        let w: Vec<&str> = words(t).iter().map(|(a, b)| &t[*a..*b]).collect();
        assert_eq!(w, vec!["don't", "quoted", "x", "caf\u{e9}"]);
    }
}
