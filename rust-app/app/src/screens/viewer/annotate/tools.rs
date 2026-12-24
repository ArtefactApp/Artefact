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
    fn a_hint_shows_four_times() {
        let mut p = ToolPrefs::default();
        let shown = (0..6).filter(|_| p.show_hint("draw")).count();
        assert_eq!(shown, 4);
        assert!(p.show_hint("text"));
    }
}
