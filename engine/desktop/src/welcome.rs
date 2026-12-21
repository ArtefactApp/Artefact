//! The welcome: four pages, shown once.
use iced::widget::{column, container, row, Space};
use iced::{Alignment, Element, Length};

use crate::theme::*;
use crate::{App, Msg};

const PAGES: [(&str, &str, &str, &str, &str); 4] = [
    ("Welcome to", "Artefact", "", "Read, sign and edit PDFs, open Word, Excel and PowerPoint files, and keep notes, lists, photos and voice memos on one desk.", "sparkles"),
    ("One desk", "Everything you make,", "together.", "PDFs, notes, to-do lists, photos and voice notes live side by side, each on its own card.", "layout-grid"),
    ("Real PDF tools", "Read, sign and", "fill in.", "Highlight, comment, sign, edit text, fill forms, make PDFs and recognise words in scans, all on your Mac.", "signature"),
    ("Our promise", "Yours, and", "only yours.", "Artefact is free and open source, for everyone.\n\u{2713} No ads, ever\n\u{2713} No account to make\n\u{2713} Your files never leave this Mac", "shield-check"),
];

impl App {
    pub fn welcome_view(&self, i: usize) -> Element<'_, Msg> {
        let p = self.p;
        let (eyebrow, title, accent, body, ic) = PAGES[i.min(3)];
        let tone = [ToneKind::Lavender, ToneKind::Sky, ToneKind::Blush, ToneKind::Sage][i.min(3)];
        let tn = p.tone(tone);
        let art = container(icon(ic, 150.0, al(tn.accent, 0.9))).width(360).height(360).center(Length::Fixed(360.0)).style(card(p, tone, 90.0));
        let dots = row((0..4).map(|k| container("").width(if k == i { 26 } else { 9 }).height(9).style(move |_| container::Style { background: Some(iced::Background::Color(if k == i { candy::chip() } else { al(p.hero, 0.45) })), border: iced::Border { radius: 5.0.into(), ..Default::default() }, ..Default::default() }).into())).spacing(7);
        let text = column![
            t::<Msg>(eyebrow.to_uppercase(), 14.0, al(p.hero, 0.85)).font(bold()),
            heading(title, 60.0, p),
            if accent.is_empty() { Element::from(Space::new()) } else { heading(accent, 60.0, p).color(candy::chip()).into() },
            Space::new().height(8),
            t::<Msg>(body, 20.0, al(p.hero, 0.92)),
            Space::new().height(26),
            dots,
            Space::new().height(22),
            row![
                if i < 3 { pad_btn(container(t::<Msg>("Skip", 17.0, p.hero).font(medium())).padding([12, 22]).style(glass(p, 999.0)), 999.0, Msg::Welcome(4)).into() } else { Element::from(Space::new()) },
                pill(if i < 3 { "Continue" } else { "Get started" }, candy::sky(), Msg::Welcome(i + 1)),
            ].spacing(12).align_y(Alignment::Center),
        ]
        .spacing(6)
        .width(520);
        container(row![text, Space::new().width(60), art].align_y(Alignment::Center)).center(Length::Fill).into()
    }
}
