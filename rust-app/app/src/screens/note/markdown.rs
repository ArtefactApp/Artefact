//! What the Bold and Heading buttons do to the text of a note: they put the
//! marks of light markdown in it, `**` around the selection and `# ` at the
//! start of the line. Pressed again they take the marks out.

/// A new text and the selection (start, end) in it.
pub type Edit = Option<(String, (usize, usize))>;

/// `**` around the selection, or off it when it is already between them.
/// With nothing selected the caret ends between a new pair, so typing goes
/// on in bold.
pub fn toggle_bold(text: &str, (a, b): (usize, usize)) -> Edit {
    let (a, b) = (a.min(text.len()), b.min(text.len()));
    if !text.is_char_boundary(a) || !text.is_char_boundary(b) {
        return None;
    }
    let marked = a >= 2 && text.get(a - 2..a) == Some("**") && text.get(b..b + 2) == Some("**");
    if marked {
        let new = format!("{}{}{}", &text[..a - 2], &text[a..b], &text[b + 2..]);
        Some((new, (a - 2, b - 2)))
    } else {
        let new = format!("{}**{}**{}", &text[..a], &text[a..b], &text[b..]);
        Some((new, (a + 2, b + 2)))
    }
}

/// `# ` at the start of the caret's line, or off it.
pub fn toggle_heading(text: &str, (a, b): (usize, usize)) -> Edit {
    let (a, b) = (a.min(text.len()), b.min(text.len()));
    if !text.is_char_boundary(a) || !text.is_char_boundary(b) {
        return None;
    }
    let line = text[..a].rfind('\n').map_or(0, |p| p + 1);
    if text[line..].starts_with("# ") {
        let new = format!("{}{}", &text[..line], &text[line + 2..]);
        Some((new, (a.saturating_sub(2).max(line), b.saturating_sub(2).max(line))))
    } else {
        let new = format!("{}# {}", &text[..line], &text[line..]);
        Some((new, (a + 2, b + 2)))
    }
}

/// A tick box at the start of the caret's line, or off it.
pub fn toggle_check(text: &str, (a, b): (usize, usize)) -> Edit {
    let (a, b) = (a.min(text.len()), b.min(text.len()));
    if !text.is_char_boundary(a) || !text.is_char_boundary(b) {
        return None;
    }
    let line = text[..a].rfind('\n').map_or(0, |p| p + 1);
    let rest = &text[line..];
    if rest.starts_with("- [ ] ") || rest.starts_with("- [x] ") {
        let new = format!("{}{}", &text[..line], &text[line + 6..]);
        Some((new, (a.saturating_sub(6).max(line), b.saturating_sub(6).max(line))))
    } else {
        let new = format!("{}- [ ] {}", &text[..line], rest);
        Some((new, (a + 6, b + 6)))
    }
}

/// The text of a note as plain text, for sharing: without the marks of bold.
pub fn plain(title: &str, body: &str) -> String {
    let body = body.replace("**", "");
    if title.trim().is_empty() { body } else { format!("{}\n\n{}", title.trim(), body) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bold_wraps_the_selection_and_unwraps_it() {
        let (t, sel) = toggle_bold("make it loud", (8, 12)).unwrap();
        assert_eq!(t, "make it **loud**");
        assert_eq!(sel, (10, 14));
        let (t, sel) = toggle_bold(&t, sel).unwrap();
        assert_eq!(t, "make it loud");
        assert_eq!(sel, (8, 12));
    }

    #[test]
    fn bold_without_a_selection_puts_the_caret_between_the_marks() {
        let (t, sel) = toggle_bold("ab", (1, 1)).unwrap();
        assert_eq!(t, "a****b");
        assert_eq!(sel, (3, 3));
    }

    #[test]
    fn heading_marks_the_line_of_the_caret() {
        let (t, sel) = toggle_heading("one\ntwo", (5, 5)).unwrap();
        assert_eq!(t, "one\n# two");
        assert_eq!(sel, (7, 7));
        let (t, sel) = toggle_heading(&t, sel).unwrap();
        assert_eq!(t, "one\ntwo");
        assert_eq!(sel, (5, 5));
    }

    #[test]
    fn heading_off_never_moves_before_the_line() {
        let (t, sel) = toggle_heading("# two", (1, 1)).unwrap();
        assert_eq!(t, "two");
        assert_eq!(sel, (0, 0));
    }

    #[test]
    fn sharing_drops_the_bold_marks() {
        assert_eq!(plain("Plan", "a **b** c"), "Plan\n\na b c");
        assert_eq!(plain("", "a **b**"), "a b");
    }
}
