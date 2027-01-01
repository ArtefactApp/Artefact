//! Mock Word documents and slide decks: what the office viewer shows for a
//! document that is not a PDF. Made on first use from the document's name, so
//! each file reads differently; edits are kept in `Data::office`.

use crate::mock::{DocKind, Document};

/// What a paragraph is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ParaStyle {
    #[default]
    Body,
    Heading,
    Bullet,
    Numbered,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

/// One paragraph of a Word or text document.
#[derive(Clone, Debug, PartialEq)]
pub struct Para {
    pub text: String,
    pub style: ParaStyle,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub align: Align,
}

impl Para {
    fn new(style: ParaStyle, text: &str) -> Self {
        Self { text: text.into(), style, bold: false, italic: false, underline: false, align: Align::Left }
    }
}

/// One slide of a deck.
#[derive(Clone, Debug, PartialEq)]
pub struct Slide {
    pub title: String,
    pub bullets: Vec<String>,
    pub notes: String,
}

/// The content of an office document: paragraphs, or slides.
#[derive(Clone, Debug, Default)]
pub struct OfficeDoc {
    pub paras: Vec<Para>,
    pub slides: Vec<Slide>,
    /// How many times the edits were saved.
    pub saved: u32,
}

impl OfficeDoc {
    /// The content of `doc`: slides for a deck, else paragraphs.
    pub fn make(doc: &Document) -> Self {
        let title = doc.title();
        match doc.kind {
            DocKind::Slides => Self { slides: slides(&title, doc.pages.max(3) as usize), ..Self::default() },
            _ => Self {
                paras: paras(&title, doc.pages.max(1) as usize, doc.kind == DocKind::Text),
                ..Self::default()
            },
        }
    }

    /// The text of the document for reading aloud.
    pub fn spoken(&self) -> Vec<String> {
        if self.slides.is_empty() {
            self.paras.iter().map(|p| p.text.clone()).collect()
        } else {
            self.slides
                .iter()
                .flat_map(|s| std::iter::once(s.title.clone()).chain(s.bullets.iter().cloned()))
                .collect()
        }
    }
}

const SECTIONS: [(&str, &str); 6] = [
    (
        "Summary",
        "The team met to review progress against the plan for the quarter. Most items are on track, and the remaining risks are listed below with an owner for each.",
    ),
    (
        "Decisions",
        "We agreed to move the launch review to the first week of January so that the last round of feedback can be included. Nothing else about the schedule changes.",
    ),
    (
        "Open questions",
        "Two questions are still open: who signs off the final copy, and whether the pricing page ships with the release or a week after it.",
    ),
    (
        "Next steps",
        "Each owner updates their section by Friday. The notes are shared with everyone who could not attend, and any objections are raised in the thread before the next meeting.",
    ),
    (
        "Budget",
        "Spending is within five percent of the forecast. The difference comes from travel that moved forward, and it is expected to even out by the end of the quarter.",
    ),
    (
        "Thanks",
        "Thank you to everyone who contributed to this round. The detail in the written updates made the discussion short and the decisions easy.",
    ),
];

fn paras(title: &str, pages: usize, plain: bool) -> Vec<Para> {
    let mut out = vec![Para::new(ParaStyle::Heading, title)];
    out[0].bold = true;
    out.push(Para::new(ParaStyle::Body, "Prepared for the team. Last updated on 23 December 2026."));
    let n = (pages * 3).clamp(4, 14);
    for i in 0..n {
        let (head, body) = SECTIONS[i % SECTIONS.len()];
        if !plain {
            out.push(Para::new(ParaStyle::Heading, &format!("{}. {head}", i + 1)));
        }
        out.push(Para::new(ParaStyle::Body, body));
        if i % 3 == 1 {
            out.push(Para::new(ParaStyle::Bullet, "Owners confirm their section by Friday"));
            out.push(Para::new(ParaStyle::Bullet, "Open items move to the next agenda"));
            out.push(Para::new(ParaStyle::Bullet, "Notes go out the same day"));
        }
        if i % 3 == 2 {
            out.push(Para::new(ParaStyle::Numbered, "Review the draft"));
            out.push(Para::new(ParaStyle::Numbered, "Send comments"));
            out.push(Para::new(ParaStyle::Numbered, "Approve and publish"));
        }
    }
    out
}

const DECK: [(&str, [&str; 3], &str); 9] = [
    (
        "The problem",
        ["Documents live in too many places", "Every tool wants its own app", "People lose time switching"],
        "Open with a story of someone looking for a file. Pause after the second point.",
    ),
    (
        "Our answer",
        ["One calm place for every file", "Read, mark up and sign", "Works offline, on any phone"],
        "This is the sentence to remember. Show the home screen here.",
    ),
    (
        "How it works",
        ["Open a file from anywhere", "Tools sit one tap away", "Everything stays on the device"],
        "Walk through the tools tab for ten seconds, then move on.",
    ),
    (
        "Who it is for",
        ["Students with notes and slides", "Teams that review contracts", "Anyone who signs on the go"],
        "",
    ),
    (
        "Traction",
        ["12,000 weekly readers", "4.8 average rating", "Growing 9% a month"],
        "Numbers are from the last full month. Ask for questions after this slide.",
    ),
    (
        "Roadmap",
        ["Q1: sync between devices", "Q2: shared review", "Q3: plug-ins"],
        "Keep it short; the roadmap changes.",
    ),
    (
        "The team",
        ["Design and engineering in one room", "Ten years of document software", "Backed by early users"],
        "",
    ),
    (
        "What we ask",
        ["Pilot with two teams", "Feedback every other week", "A decision by March"],
        "End with the ask and stop talking.",
    ),
    (
        "Thank you",
        ["Questions are welcome", "hello@example.com", "See you at the demo"],
        "Leave this slide up during questions.",
    ),
];

fn slides(title: &str, count: usize) -> Vec<Slide> {
    let mut out = vec![Slide {
        title: title.to_string(),
        bullets: vec!["A short introduction".into(), "23 December 2026".into()],
        notes: "Welcome everyone and say who you are. Keep the opening under a minute.".into(),
    }];
    for i in 1..count {
        let (t, b, n) = DECK[(i - 1) % DECK.len()];
        let title = if i > DECK.len() { format!("{t} ({})", i / DECK.len() + 1) } else { t.to_string() };
        out.push(Slide { title, bullets: b.iter().map(|s| s.to_string()).collect(), notes: n.to_string() });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock::Data;

    #[test]
    fn a_deck_has_as_many_slides_as_pages_and_a_word_file_has_headings() {
        let data = Data::new();
        let deck = data.doc(crate::mock::DocId(5)).unwrap();
        let d = OfficeDoc::make(deck);
        assert_eq!(d.slides.len(), deck.pages as usize);
        assert!(d.paras.is_empty());
        assert!(d.slides.iter().any(|s| s.notes.is_empty()), "some slides have no notes");
        let word = OfficeDoc::make(data.doc(crate::mock::DocId(3)).unwrap());
        assert!(word.paras.iter().any(|p| p.style == ParaStyle::Heading));
        assert!(word.paras.iter().any(|p| p.style == ParaStyle::Numbered));
        assert!(!word.spoken().is_empty());
    }
}
