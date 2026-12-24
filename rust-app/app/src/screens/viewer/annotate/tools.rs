//! The tools and what they remember: colours, opacities, line width, text
//! size, snap to shape, how often each hint was shown, the author's name.
//! The viewer keeps a [`ToolPrefs`] for the session; persisting it is the
//! app's job ([`ToolPrefs`] is plain data).

use std::collections::HashMap;

use super::model::*;

/// The sub-tool of Markup.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MarkupKind {
    Highlight,
    Underline,
    Strike,
}

impl MarkupKind {
    pub fn kind(self) -> Kind {
        match self {
            MarkupKind::Highlight => Kind::Highlight,
            MarkupKind::Underline => Kind::Underline,
            MarkupKind::Strike => Kind::StrikeOut,
        }
    }

    pub fn style(self) -> Style {
        match self {
            MarkupKind::Highlight => Style::Highlight,
            MarkupKind::Underline => Style::Underline,
            MarkupKind::Strike => Style::Strike,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            MarkupKind::Highlight => "Highlight",
            MarkupKind::Underline => "Underline",
            MarkupKind::Strike => "Strikethrough",
        }
    }
}

/// How a note is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CommentMode {
    Text,
    Voice,
}

/// The five tools of the viewer that put marks on pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tool {
    Markup(MarkupKind),
    Draw,
    Comment(CommentMode),
    Text,
    FillSign,
}

impl Tool {
    /// The tool's name in the top bar and for a screen reader.
    pub fn title(self) -> &'static str {
        match self {
            Tool::Markup(m) => m.label(),
            Tool::Draw => "Draw",
            Tool::Comment(_) => "Comment",
            Tool::Text => "Add text",
            Tool::FillSign => "Fill & Sign",
        }
    }

    /// The start hint of the tool.
    pub fn hint(self) -> &'static str {
        match self {
            Tool::Markup(MarkupKind::Highlight) => "Drag across the text to highlight it",
            Tool::Markup(MarkupKind::Underline) => "Drag across the text to underline it",
            Tool::Markup(MarkupKind::Strike) => "Drag across the text to strike it through",
            Tool::Draw => "Draw with one finger, scroll with two",
            Tool::Comment(_) => "Tap where the comment goes",
            Tool::Text => "Tap to add text",
            Tool::FillSign => "Tap where you want to fill in text",
        }
    }
}

/// What has its own colour and opacity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Style {
    Highlight,
    Underline,
    Strike,
    Ink,
    FreeText,
    Note,
}

impl Style {
    pub const ALL: [Style; 6] =
        [Style::Highlight, Style::Underline, Style::Strike, Style::Ink, Style::FreeText, Style::Note];

    pub fn default_color(self) -> Rgb {
        match self {
            Style::Highlight => 0xFFD100,
            Style::Underline => 0xC5FB72,
            Style::Strike | Style::Ink => 0xE52237,
            Style::FreeText => 0x0000FF,
            Style::Note => 0xFFD800,
        }
    }

    /// The title of the colour picker.
    pub fn picker_title(self) -> &'static str {
        match self {
            Style::Highlight => "Highlight color",
            Style::Underline => "Underline color",
            Style::Strike => "Strikethrough color",
            Style::Ink => "Drawing color",
            Style::FreeText => "Text color",
            Style::Note => "Comment color",
        }
    }
}

/// The tools' settings.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolPrefs {
    colors: HashMap<Style, (Rgb, f32)>,
    /// Ink width in points.
    pub ink_width: f32,
    /// The eraser's radius in points, 2 to 24.
    pub eraser_radius: f32,
    /// Words typed into forms before, newest first.
    pub suggestions: Vec<String>,
    /// Text box size in points.
    pub text_size: f32,
    pub snap: bool,
    /// The name on comments; blank sends none.
    pub author: String,
    pub author_asked: bool,
    /// The colour and size of Fill & Sign marks.
    pub fill_color: Rgb,
    pub fill_size: f32,
    hints: HashMap<String, u8>,
    snap_hints: u8,
    /// Start hints are not shown (captures, tests).
    quiet: bool,
}

impl Default for ToolPrefs {
    fn default() -> Self {
        Self {
            colors: HashMap::new(),
            ink_width: 1.0,
            eraser_radius: 8.0,
            suggestions: Vec::new(),
            text_size: 16.0,
            snap: true,
            author: String::new(),
            author_asked: false,
            fill_color: 0x000000,
            fill_size: 12.0,
            hints: HashMap::new(),
            snap_hints: 0,
            quiet: false,
        }
    }
}

impl ToolPrefs {
    /// The colour and opacity of `style`.
    pub fn style(&self, style: Style) -> (Rgb, f32) {
        self.colors.get(&style).copied().unwrap_or((style.default_color(), 1.0))
    }

    pub fn color(&self, style: Style) -> Rgb {
        self.style(style).0
    }

    pub fn opacity(&self, style: Style) -> f32 {
        self.style(style).1
    }

    pub fn set_color(&mut self, style: Style, rgb: Rgb) {
        let (_, o) = self.style(style);
        self.colors.insert(style, (rgb, o));
    }

    /// Opacity is kept between a quarter and 1.
    pub fn set_opacity(&mut self, style: Style, opacity: f32) {
        let (c, _) = self.style(style);
        self.colors.insert(style, (c, opacity.clamp(0.25, 1.0)));
    }

    /// Whether the start hint of `key` shows now (at most 4 times), counting
    /// this time.
    pub fn show_hint(&mut self, key: &str) -> bool {
        if self.quiet {
            return false;
        }
        let n = self.hints.entry(key.to_string()).or_insert(0);
        if *n >= 4 {
            return false;
        }
        *n += 1;
        true
    }

    /// Keeps a typed form value to offer again.
    pub fn remember_suggestion(&mut self, value: &str) {
        let v = value.trim();
        if v.is_empty() || v.len() > 200 || v.contains('\n') {
            return;
        }
        self.suggestions.retain(|s| s != v);
        self.suggestions.insert(0, v.to_string());
        self.suggestions.truncate(200);
    }

    /// Up to three earlier values that begin like `prefix`.
    pub fn suggestions_for(&self, prefix: &str) -> Vec<String> {
        let p = prefix.trim().to_lowercase();
        if p.is_empty() {
            return Vec::new();
        }
        self.suggestions
            .iter()
            .filter(|s| {
                let low = s.to_lowercase();
                low.starts_with(&p) && low != p
            })
            .take(3)
            .cloned()
            .collect()
    }

    /// Writes what is kept between sessions.
    pub fn to_json(&self) -> String {
        let colors: Vec<(usize, Rgb, f32)> = Style::ALL
            .iter()
            .enumerate()
            .filter_map(|(i, s)| self.colors.get(s).map(|(c, o)| (i, *c, *o)))
            .collect();
        let hints: std::collections::BTreeMap<&String, &u8> = self.hints.iter().collect();
        serde_json::json!({
            "colors": colors,
            "ink_width": self.ink_width,
            "eraser_radius": self.eraser_radius,
            "text_size": self.text_size,
            "snap": self.snap,
            "author": self.author,
            "author_asked": self.author_asked,
            "fill_color": self.fill_color,
            "fill_size": self.fill_size,
            "hints": hints,
            "snap_hints": self.snap_hints,
            "suggestions": self.suggestions,
        })
        .to_string()
    }

    /// Takes back what [`Self::to_json`] wrote; what is missing or bad stays
    /// as it was.
    pub fn read_json(&mut self, text: &str) {
        use serde_json::Value;
        let Ok(v) = serde_json::from_str::<Value>(text) else { return };
        let num = |k: &str, to: &mut f32| {
            if let Some(x) = v.get(k).and_then(Value::as_f64) {
                *to = x as f32;
            }
        };
        num("ink_width", &mut self.ink_width);
        num("eraser_radius", &mut self.eraser_radius);
        num("text_size", &mut self.text_size);
        num("fill_size", &mut self.fill_size);
        self.eraser_radius = self.eraser_radius.clamp(2.0, 24.0);
        if let Some(c) = v.get("fill_color").and_then(Value::as_u64) {
            self.fill_color = c as Rgb;
        }
        if let Some(b) = v.get("snap").and_then(Value::as_bool) {
            self.snap = b;
        }
        if let Some(a) = v.get("author").and_then(Value::as_str) {
            self.author = a.to_string();
        }
        if let Some(b) = v.get("author_asked").and_then(Value::as_bool) {
            self.author_asked = b;
        }
        if let Some(n) = v.get("snap_hints").and_then(Value::as_u64) {
            self.snap_hints = n.min(255) as u8;
        }
        if let Some(h) = v.get("hints").and_then(Value::as_object) {
            self.hints = h.iter().filter_map(|(k, n)| Some((k.clone(), n.as_u64()?.min(255) as u8))).collect();
        }
        if let Some(c) = v.get("colors").and_then(Value::as_array) {
            for e in c {
                let (Some(i), Some(rgb), Some(o)) =
                    (e[0].as_u64(), e[1].as_u64(), e[2].as_f64())
                else {
                    continue;
                };
                if let Some(style) = Style::ALL.get(i as usize) {
                    self.colors.insert(*style, (rgb as Rgb, (o as f32).clamp(0.25, 1.0)));
                }
            }
        }
        if let Some(list) = v.get("suggestions").and_then(Value::as_array) {
            self.suggestions = list.iter().filter_map(|s| s.as_str().map(str::to_string)).collect();
        }
    }

    /// Turns the start hints off.
    pub fn hints_off(&mut self) {
        self.quiet = true;
    }

    /// Whether "Snap to shape on" shows now (at most 3 times).
    pub fn show_snap_hint(&mut self) -> bool {
        if self.quiet {
            return false;
        }
        if self.snap_hints >= 3 {
            return false;
        }
        self.snap_hints += 1;
        true
    }

    /// The author for a new comment: `None` when blank.
    pub fn author_name(&self) -> Option<&str> {
        let a = self.author.trim();
        (!a.is_empty()).then_some(a)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_clamps() {
        let mut p = ToolPrefs::default();
        assert_eq!(p.style(Style::Highlight), (0xFFD100, 1.0));
        p.set_opacity(Style::Highlight, 0.1);
        assert_eq!(p.opacity(Style::Highlight), 0.25);
        p.set_color(Style::Highlight, 0x38E5FF);
        assert_eq!(p.style(Style::Highlight), (0x38E5FF, 0.25));
    }

    #[test]
    fn prefs_survive_being_written() {
        let mut p = ToolPrefs::default();
        p.set_color(Style::Ink, 0x123456);
        p.eraser_radius = 14.0;
        p.author = "Ada".into();
        assert!(p.show_hint("Draw"));
        assert!(p.show_snap_hint());
        p.remember_suggestion("42 Glass Road");
        let mut back = ToolPrefs::default();
        back.read_json(&p.to_json());
        assert_eq!(back, p);
        assert_eq!(back.suggestions_for("42"), vec!["42 Glass Road".to_string()]);
        assert!(back.suggestions_for("42 Glass Road").is_empty());
    }

    #[test]
    fn a_hint_shows_four_times() {
        let mut p = ToolPrefs::default();
        let shown = (0..6).filter(|_| p.show_hint("draw")).count();
        assert_eq!(shown, 4);
        assert!(p.show_hint("text"));
    }
}
