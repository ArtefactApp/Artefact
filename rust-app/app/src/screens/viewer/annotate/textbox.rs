//! The size of a text box, measured the way the engine draws it (Helvetica's
//! widths), so the text never wraps again once placed. A port of the Kotlin
//! app's `FreeTextLayout`.

use rust_glass::prelude::*;

/// Space between the box's edge and its text, in points.
pub const PAD: f32 = 2.0;

/// A character's advance in thousandths of an em.
fn advance(c: char) -> f32 {
    if (c as u32) >= 0x0590 {
        // Marks take no room, spacing marks half an em, wide scripts a full
        // one, the rest three quarters.
        let u = c as u32;
        return if (0x0591..=0x05C7).contains(&u)
            || (0x0300..=0x036F).contains(&u)
            || (0x064B..=0x065F).contains(&u)
        {
            0.0
        } else if (0x3000..=0x9FFF).contains(&u)
            || (0xAC00..=0xD7AF).contains(&u)
            || (0xFF00..=0xFFEF).contains(&u)
        {
            1000.0
        } else if (0x0900..=0x0DFF).contains(&u) && matches!(u & 0x7F, 0x3E..=0x4C) {
            500.0
        } else {
            750.0
        };
    }
    match c {
        ' ' | 'i' | 'j' | 'l' | '\'' | '!' | '|' | '.' | ',' | ':' | ';' | 'I' => 260.0,
        'f' | 't' | 'r' | '(' | ')' | '[' | ']' | '/' | '-' | '"' => 333.0,
        'm' | 'M' => 833.0,
        'w' => 722.0,
        'W' => 944.0,
        'J' | 'c' | 'k' | 's' | 'v' | 'x' | 'y' | 'z' => 500.0,
        '0'..='9' | 'a'..='z' | '$' | '#' | '?' | '_' => 556.0,
        'A'..='Z' => 680.0,
        '@' => 1015.0,
        c if c.is_whitespace() => 260.0,
        _ => 584.0,
    }
}

fn text_width(s: &str, size: f32) -> f32 {
    s.chars().map(advance).sum::<f32>() * size / 1000.0
}

/// A text laid out for a box.
#[derive(Clone, Debug, PartialEq)]
pub struct Laid {
    pub lines: Vec<String>,
    /// The box's size, padding included.
    pub size: Vec2,
}

/// Wraps `text` at `size` points to fit `room` points of width and measures
/// the box: wrapping at spaces, breaking a word that is too long between
/// characters.
pub fn layout(text: &str, size: f32, room: f32) -> Laid {
    let wrap = (room - 2.0 * PAD).max(size);
    let mut lines: Vec<String> = Vec::new();
    for para in text.split('\n') {
        let mut line = String::new();
        let mut line_w = 0.0;
        for word in para.split_inclusive(' ') {
            let w = text_width(word, size);
            if line_w + w <= wrap || line.is_empty() && w <= wrap {
                line.push_str(word);
                line_w += w;
                continue;
            }
            if !line.is_empty() {
                lines.push(std::mem::take(&mut line));
                line_w = 0.0;
            }
            if w <= wrap {
                line.push_str(word);
                line_w = w;
                continue;
            }
            // A word wider than the line: break it between characters.
            for ch in word.chars() {
                let cw = text_width(ch.encode_utf8(&mut [0; 4]), size);
                if line_w + cw > wrap && !line.is_empty() {
                    lines.push(std::mem::take(&mut line));
                    line_w = 0.0;
                }
                line.push(ch);
                line_w += cw;
            }
        }
        lines.push(line);
    }
    let longest = lines.iter().map(|l| text_width(l.trim_end(), size)).fold(0.0, f32::max);
    let width = (longest + 2.0 * PAD + 1.0).max(2.0 * size);
    let height = 2.0 * PAD + 0.9 * size + (lines.len() as f32 - 1.0) * 1.2 * size + 0.3 * size;
    Laid { lines, size: vec2(width, height) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_text_is_one_line() {
        let l = layout("Hello", 12.0, 300.0);
        assert_eq!(l.lines, vec!["Hello"]);
        assert!(l.size.x > 20.0 && l.size.y > 12.0);
    }

    #[test]
    fn long_text_wraps_at_spaces() {
        let l = layout("The quick brown fox jumps over the lazy dog", 12.0, 100.0);
        assert!(l.lines.len() >= 3, "{:?}", l.lines);
        assert!(l.lines.iter().all(|s| text_width(s.trim_end(), 12.0) <= 100.0 - 4.0 + 0.01));
    }

    #[test]
    fn a_long_word_breaks_between_characters() {
        let l = layout("Supercalifragilisticexpialidocious", 12.0, 80.0);
        assert!(l.lines.len() >= 3);
        assert_eq!(l.lines.concat(), "Supercalifragilisticexpialidocious");
    }

    #[test]
    fn new_lines_are_kept() {
        assert_eq!(layout("a\nb", 10.0, 200.0).lines.len(), 2);
    }
}
