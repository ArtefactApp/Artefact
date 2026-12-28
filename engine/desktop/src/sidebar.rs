//! The Mac sidebar: the desk, the library by kind and by folder, tools and settings.
use iced::widget::{column, container, image, row, scrollable, Space};
use iced::{Alignment, Element, Length};

use crate::files::{self, Kind};
use crate::theme::*;
use crate::{App, Msg, Nav};

pub const WIDTH: f32 = 236.0;

impl App {
    fn side_item<'a>(&self, ic: &'static str, label: String, count: Option<usize>, nav: Nav) -> Element<'a, Msg> {
        let p = self.p;
        let on = self.nav == nav;
        let mut r = row![icon(ic, 18.0, if on { candy::sky() } else { p.ink_soft }), t::<Msg>(label, 16.0, if on { p.ink } else { al(p.ink, 0.86) }).font(if on { semibold() } else { medium() }).wrapping(iced::widget::text::Wrapping::None).width(Length::Fill)].spacing(12).align_y(Alignment::Center);
        if let Some(c) = count { r = r.push(t::<Msg>(c.to_string(), 13.0, p.ink_faint)); }
        let inner = container(r).padding([9, 12]).width(Length::Fill).style(move |_| container::Style {
            background: if on { Some(iced::Background::Color(al(p.ink, if p.dark { 0.14 } else { 0.10 }))) } else { None },
            border: iced::Border { radius: 12.0.into(), ..Default::default() },
            ..Default::default()
        });
        pad_btn(inner, 12.0, Msg::Library(nav)).width(Length::Fill).into()
    }

    fn side_title<'a>(&self, s: &'static str) -> Element<'a, Msg> {
        container(t::<Msg>(s.to_uppercase(), 11.5, self.p.ink_faint).font(bold())).padding(iced::Padding { top: 16.0, left: 12.0, bottom: 4.0, right: 0.0 }).into()
    }

    pub fn sidebar_view(&self) -> Element<'_, Msg> {
        let p = self.p;
        let count = |k: Kind| self.kind_counts.get(&k).copied().unwrap_or(0);
        let mut col = column![
            row![image(self.mark.clone()).height(34).filter_method(image::FilterMethod::Linear), t::<Msg>("Artefact", 20.0, p.hero).font(bold())].spacing(10).align_y(Alignment::Center).padding(iced::Padding { top: 0.0, left: 12.0, bottom: 10.0, right: 0.0 }),
            self.side_item("house", "Desk".into(), None, Nav::Desk),
            self.side_item("history", "Recent".into(), None, Nav::Recent),
            self.side_item("star", "Starred".into(), if self.store.settings.starred.is_empty() { None } else { Some(self.store.settings.starred.len()) }, Nav::Starred),
            self.side_title("This Mac"),
            self.side_item("hard-drive", "All files".into(), Some(self.kind_counts.iter().filter(|(k, _)| files::is_document(**k)).map(|(_, c)| *c).sum()), Nav::All),
        ]
        .spacing(2);
        for k in [Kind::Pdf, Kind::Word, Kind::Slides, Kind::Sheets, Kind::Text, Kind::Images] {
            let c = count(k);
            col = col.push(self.side_item(k.icon(), k.label().to_string(), Some(c), Nav::Kind(k)));
        }
        // folders: the home folders that hold documents, then any the user added
        let home = std::env::var("HOME").unwrap_or_default();
        let mut folders: Vec<(String, String, &'static str)> = vec![];
        for (n, ic) in [("Documents", "file-text"), ("Downloads", "download"), ("Desktop", "monitor")] {
            folders.push((n.to_string(), format!("{home}/{n}"), ic));
        }
        folders.push(("iCloud Drive".into(), format!("{home}/Library/Mobile Documents"), "cloud"));
        for f in &self.store.settings.folders {
            if !folders.iter().any(|x| x.1 == *f) { folders.push((f.rsplit('/').next().unwrap_or(f).to_string(), f.clone(), "folder")); }
        }
        col = col.push(self.side_title("Folders"));
        for (name, path, ic) in folders {
            let n = self.folder_counts.get(&path).copied().unwrap_or(0);
            if n == 0 && !self.store.settings.folders.contains(&path) && name == "iCloud Drive" { continue; }
            col = col.push(self.side_item(ic, name, Some(n), Nav::Folder(path)));
        }
        col = col.push(pad_btn(row![icon("folder-plus", 18.0, p.ink_soft), t::<Msg>("Add a folder…", 15.0, p.ink_soft).font(medium())].spacing(12).align_y(Alignment::Center).padding([9, 12]), 12.0, Msg::AddFolder).width(Length::Fill));
        let bottom = column![self.side_item("wrench", "Tools".into(), None, Nav::Tools), self.side_item("settings", "Settings".into(), None, Nav::Settings)].spacing(2);
        let body = column![scrollable(col).style(crate::theme::invisible_scroll).height(Length::Fill), bottom].spacing(8);
        container(body).padding(iced::Padding { top: 44.0, left: 12.0, right: 12.0, bottom: 14.0 }).width(WIDTH).height(Length::Fill).style(move |_| container::Style {
            background: Some(iced::Background::Color(if p.dark { al(rgb(0x0A0B1E), 0.55) } else { al(iced::Color::WHITE, 0.30) })),
            border: iced::Border { color: al(iced::Color::WHITE, if p.dark { 0.10 } else { 0.5 }), width: 0.0, radius: 0.0.into() },
            ..Default::default()
        }).into()
    }
}
