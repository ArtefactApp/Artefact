//! Settings: appearance, the reader, privacy and the credit.
use iced::widget::{column, container, row, scrollable, text_input, toggler, Space};
use iced::{Alignment, Element, Length};

use crate::store::Settings;
use crate::theme::*;
use crate::{App, Msg};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flag { TwoPages, Haptics, Liquid }

pub fn toggle(s: &mut Settings, f: Flag) {
    match f { Flag::TwoPages => s.two_pages = !s.two_pages, Flag::Haptics => s.haptics = !s.haptics, Flag::Liquid => s.liquid = !s.liquid }
}

impl App {
    fn setting_row<'a>(&self, icon_name: &'static str, title: &'a str, sub: impl Into<String>, control: Element<'a, Msg>) -> Element<'a, Msg> {
        let p = self.p;
        let sub: String = sub.into();
        row![
            container(icon(icon_name, 20.0, p.ink)).width(40).height(40).center(Length::Fixed(40.0)).style(move |_| container::Style { background: Some(iced::Background::Color(al(p.ink, 0.07))), border: iced::Border { radius: 12.0.into(), ..Default::default() }, ..Default::default() }),
            column![t::<Msg>(title, 18.0, p.ink).font(semibold()), if sub.is_empty() { Element::from(Space::new()) } else { t::<Msg>(sub, 14.0, p.ink_soft).into() }].spacing(2).width(Length::Fill),
            control,
        ]
        .spacing(16)
        .align_y(Alignment::Center)
        .padding([10, 6])
        .into()
    }

    pub fn settings_view(&self) -> Element<'_, Msg> {
        let p = self.p;
        let s = &self.store.settings;
        let theme_ctl = row![chip(p, "Auto", s.system_theme, Msg::SystemTheme(true)), chip(p, "Light", !s.system_theme && !s.dark, Msg::Theme(false)), chip(p, "Dark", !s.system_theme && s.dark, Msg::Theme(true))].spacing(8);
        let author = text_input("Your name", &s.author).on_input(Msg::Author).size(16).padding([10, 14]).width(220).style(input_style(p));
        let page = column![
            Space::new().height(self.top_pad()),
            self.screen_header(false, None),
            Space::new().height(16),
            heading("Settings", 56.0, p),
            Space::new().height(16),
            section(p, "Appearance", vec![self.setting_row("palette", "Theme", "Follows the Mac, or choose", theme_ctl.into())]),
            Space::new().height(16),
            section(p, "Liquid glass", vec![self.setting_row("droplet", "Liquid wallpaper", "Swap the sky for the flowing wallpaper", toggler(s.liquid).on_toggle(|_| Msg::Toggle(Flag::Liquid)).into())]),
            Space::new().height(16),
            section(p, "Reader", vec![
                self.setting_row("columns-2", "Two pages", "Show pages side by side", toggler(s.two_pages).on_toggle(|_| Msg::Toggle(Flag::TwoPages)).into()),
                self.setting_row("signature", "Author name", "Used for comments and signatures", author.into()),
            ]),
            Space::new().height(16),
            section(p, "Privacy", vec![self.setting_row("shield-check", "Everything stays on this Mac", "No ads, no accounts, no internet: Artefact never connects to the network.", Space::new().into())]),
            Space::new().height(16),
            section(p, "About", vec![
                self.setting_row("info", "Artefact for Mac", format!("Version {} · engine {}", env!("CARGO_PKG_VERSION"), artefact::engine_version()), Space::new().into()),
                self.setting_row("sparkles", "Made by Abhishek Roy", "Mac port of Artefact (Chethan616), MIT OR Apache-2.0", Space::new().into()),
            ]),
            Space::new().height(60),
        ]
        .width(Length::Fixed((self.cw() - 96.0).clamp(320.0, 760.0)));
        scrollable(container(page).center_x(Length::Fill)).style(crate::theme::invisible_scroll).width(Length::Fill).height(Length::Fill).into()
    }
}

fn section<'a>(p: Pal, title: &'static str, rows: Vec<Element<'a, Msg>>) -> Element<'a, Msg> {
    column![t::<Msg>(title.to_uppercase(), 13.0, al(p.hero, 0.9)).font(bold()), container(column(rows).spacing(2)).padding(14).width(Length::Fill).style(glass(p, 28.0))].spacing(8).into()
}
