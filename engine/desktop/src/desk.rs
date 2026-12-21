//! The desk (home): header, title, chips, the bento of cards and the create dock.
use iced::widget::{button, column, container, image, row, scrollable, text, Space};
use iced::{Alignment, Element, Length};

use crate::files::Entry;
use crate::store::{self, Kind, Note};
use crate::theme::*;
use crate::{App, DeskFilter, MenuItem, Msg, Nav, Pop, PopAt, Screen};

const GAP: f32 = 16.0;

fn tone_card<'a>(p: Pal, tone: ToneKind, height: f32, content: impl Into<Element<'a, Msg>>, msg: Msg) -> (f32, Element<'a, Msg>) {
    let inner = container(content).padding(20).width(Length::Fill).height(Length::Fixed(height)).style(card(p, tone, 34.0));
    (height, pad_btn(inner, 34.0, msg).width(Length::Fill).into())
}

impl App {
    pub fn top_pad(&self) -> f32 { 30.0 }

    pub fn desk_view(&self) -> Element<'_, Msg> {
        let p = self.p;
        let header = row![
            Space::new().width(Length::Fill),
            pad_btn(row![icon("search", 18.0, p.ink), t::<Msg>("Search files", 15.0, p.ink_soft).font(medium())].spacing(8).align_y(Alignment::Center).padding([10, 18]), 999.0, Msg::Library(Nav::All)),
            circle_btn(p, "plus", Msg::Pop(Some(Pop::Fan))),
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        let chips = row(DeskFilter::ALL.iter().map(|f| chip(p, f.chip(), *f == self.filter, Msg::SetFilter(*f)))).spacing(12);
        let w = (self.cw() - 96.0).clamp(320.0, 1240.0);
        let cols = ((w + GAP) / (290.0 + GAP)).floor().clamp(1.0, 5.0) as usize;
        let cw = (w - GAP * (cols as f32 - 1.0)) / cols as f32;

        let cards = self.desk_cards(cw);
        let mut heights = vec![0.0f32; cols];
        let mut columns: Vec<Vec<Element<'_, Msg>>> = (0..cols).map(|_| vec![]).collect();
        for (h, el) in cards {
            let i = heights.iter().enumerate().min_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal)).map(|x| x.0).unwrap_or(0);
            heights[i] += h + GAP;
            columns[i].push(el);
        }
        let bento = row(columns.into_iter().map(|c| column(c).spacing(GAP).width(Length::Fixed(cw)).into())).spacing(GAP).align_y(Alignment::Start);

        let page = column![
            Space::new().height(self.top_pad()),
            header,
            Space::new().height(6),
            heading(self.filter.title(), 58.0, p).shaping(text::Shaping::Advanced),
            Space::new().height(18),
            scrollable(chips).style(crate::theme::invisible_scroll).direction(scrollable::Direction::Horizontal(scrollable::Scrollbar::new().width(0).scroller_width(0))),
            Space::new().height(22),
            bento,
            Space::new().height(130),
        ]
        .width(Length::Fixed(w));

        let scroll = scrollable(container(page).center_x(Length::Fill)).style(crate::theme::invisible_scroll).width(Length::Fill).height(Length::Fill);
        let dock = container(self.create_dock()).center_x(Length::Fill).align_bottom(Length::Fill).padding(28);
        iced::widget::stack![scroll, dock].into()
    }

    fn create_dock(&self) -> Element<'_, Msg> {
        let p = self.p;
        let plus = pad_btn(
            container(icon("plus", 30.0, rgb(0x172033))).width(64).height(64).center(Length::Fixed(64.0)).style(|_| container::Style {
                background: Some(iced::Background::Color(iced::Color::WHITE)),
                border: iced::Border { radius: 32.0.into(), ..Default::default() },
                shadow: shadow(al(iced::Color::BLACK, 0.18), 14.0, 5.0),
                ..Default::default()
            }),
            32.0,
            Msg::Pop(Some(Pop::Fan)),
        );
        let mic = pad_btn(
            container(icon("mic", 26.0, iced::Color::WHITE)).width(64).height(64).center(Length::Fixed(64.0)).style(move |_| container::Style {
                background: Some(vgrad(al(candy::mint(), 0.9), al(rgb(0x2E8F86), 0.9))),
                border: iced::Border { color: p.rim, width: 1.0, radius: 32.0.into() },
                ..Default::default()
            }),
            32.0,
            Msg::Viewer(crate::viewer::VMsg::RecToggle),
        );
        container(row![plus, mic].spacing(12).align_y(Alignment::Center)).padding(8).style(move |_| container::Style {
            background: Some(iced::Background::Color(if p.dark { al(rgb(0x0B0C22), 0.55) } else { al(rgb(0x26324A), 0.30) })),
            border: iced::Border { color: p.rim, width: 1.0, radius: 44.0.into() },
            shadow: shadow(al(iced::Color::BLACK, 0.25), 24.0, 10.0),
            ..Default::default()
        })
        .into()
    }

    fn desk_cards(&self, cw: f32) -> Vec<(f32, Element<'_, Msg>)> {
        let p = self.p;
        let mut out: Vec<(f32, Element<'_, Msg>)> = vec![];
        let f = self.filter;
        let today = store::today();
        let mut notes: Vec<&Note> = self.store.notes.iter().filter(|n| !n.is_empty() && n.thought != today).collect();
        notes.sort_by(|a, b| b.pinned.cmp(&a.pinned).then(b.updated.cmp(&a.updated)));

        if matches!(f, DeskFilter::All | DeskFilter::Notes) { out.push(self.thought_card()); }
        if matches!(f, DeskFilter::All | DeskFilter::Pdfs) { out.push(self.recent_card()); }
        for n in notes {
            let show = match (f, n.kind) {
                (DeskFilter::All, _) => true,
                (DeskFilter::Notes, Kind::Text | Kind::Map) => true,
                (DeskFilter::Todo, Kind::List) => true,
                (DeskFilter::Audio, Kind::Voice) => true,
                (DeskFilter::Images, _) => !n.images.is_empty(),
                _ => false,
            };
            if !show { continue; }
            out.push(match n.kind {
                Kind::List => self.list_card(n),
                Kind::Voice => self.voice_card(n),
                _ if f == DeskFilter::Images && !n.images.is_empty() => self.image_card(n, cw),
                _ => self.note_card(n),
            });
        }
        if matches!(f, DeskFilter::All | DeskFilter::Pdfs) { out.push(self.files_card()); }
        if f == DeskFilter::Pdfs {
            for e in self.recent_entries().into_iter().take(24) { out.push(self.file_card(&e)); }
        }
        let _ = p;
        out
    }

    fn thought_card(&self) -> (f32, Element<'_, Msg>) {
        let p = self.p;
        let tn = p.tone(ToneKind::Paper);
        let (q, _) = store::thought_for(store::today());
        let c = column![
            text("Thought of the day").size(34).font(sans(iced::font::Weight::ExtraBold)).color(tn.accent).shaping(text::Shaping::Advanced),
            Space::new().height(14),
            t::<Msg>(format!("\u{201C}{q}\u{201D}"), 20.0, p.ink_soft).font(italic()),
            Space::new().height(Length::Fill),
            container(t::<Msg>(store::human_date(store::now_ms()), 15.0, p.ink_faint)).align_right(Length::Fill),
        ];
        tone_card(p, ToneKind::Paper, 250.0, c, Msg::OpenThought)
    }

    fn recent_card(&self) -> (f32, Element<'_, Msg>) {
        let p = self.p;
        let tn = p.tone(ToneKind::Sky);
        let rec = self.store.settings.recents.iter().filter(|r| std::path::Path::new(&r.path).exists()).collect::<Vec<_>>();
        let when = rec.first().map(|r| store::relative(r.opened)).unwrap_or_else(|| "No files yet".into());
        let mut fan: Vec<Element<'_, Msg>> = vec![];
        for (i, r) in rec.iter().take(3).enumerate() {
            if let Some(Some(h)) = self.thumbs.get(&r.path) {
                fan.push(container(image(h.clone()).height(150).filter_method(image::FilterMethod::Linear)).padding(iced::Padding { left: i as f32 * 62.0, top: (i % 2) as f32 * 10.0, ..Default::default() }).into());
            }
        }
        let fan_el: Element<'_, Msg> = if fan.is_empty() { Space::new().height(150).into() } else { iced::widget::stack(fan).into() };
        let more = rec.len().saturating_sub(3);
        let pillc = |s: String| container(t::<Msg>(s, 15.0, tn.ink).font(medium())).padding([8, 18]).style(glass(p, 999.0));
        let c = column![
            t::<Msg>("Recent", 30.0, tn.ink).font(bold()),
            t::<Msg>(when, 15.0, al(tn.ink, 0.6)),
            Space::new().height(14),
            container(fan_el).clip(true).height(Length::Fill),
            row![pillc(format!("+{more}")), pillc("PDFs".into())].spacing(10),
        ];
        tone_card(p, ToneKind::Sky, 350.0, c, Msg::Library(Nav::Recent))
    }

    fn files_card(&self) -> (f32, Element<'_, Msg>) {
        let p = self.p;
        let tn = p.tone(ToneKind::Butter);
        let c = column![
            container(row![icon("file-text", 62.0, al(tn.accent, 0.35)), icon("file-text", 62.0, al(tn.accent, 0.5))].spacing(0)).align_right(Length::Fill),
            Space::new().height(Length::Fill),
            text("Files").font(SERIF).size(84).color(tn.accent),
        ];
        tone_card(p, ToneKind::Butter, 250.0, c, Msg::Library(Nav::All))
    }

    fn file_card(&self, e: &Entry) -> (f32, Element<'_, Msg>) {
        let p = self.p;
        let tn = p.tone(ToneKind::Orchid);
        let th: Element<'_, Msg> = match self.thumbs.get(&e.path) {
            Some(Some(h)) => image(h.clone()).height(190).filter_method(image::FilterMethod::Linear).into(),
            _ => icon("file-text", 64.0, al(tn.accent, 0.5)),
        };
        let c = column![container(th).center_x(Length::Fill).clip(true).height(Length::Fill), t::<Msg>(e.name().to_string(), 16.0, tn.ink).font(semibold()), t::<Msg>(store::human_size(e.size), 13.0, al(tn.ink, 0.6))].spacing(4);
        tone_card(p, ToneKind::Orchid, 290.0, c, Msg::OpenPath(e.path.clone()))
    }

    fn list_card<'a>(&'a self, n: &'a Note) -> (f32, Element<'a, Msg>) {
        let p = self.p;
        let tn = p.tone(ToneKind::Sage);
        let title = if n.title.trim().is_empty() { "To-Do".to_string() } else { n.title.clone() };
        let shown = n.items.iter().filter(|i| !i.text.trim().is_empty()).take(4);
        let mut col = column![
            text(title).font(DOTO).size(30).color(tn.ink).width(Length::Fill).align_x(iced::alignment::Horizontal::Center),
            Space::new().height(10),
        ]
        .spacing(8);
        let total = n.items.iter().filter(|i| !i.text.trim().is_empty()).count();
        let mut count = 0;
        for it in shown {
            count += 1;
            let tick = pad_btn(
                container(if it.done { icon("check", 16.0, rgb(0x1B3B35)) } else { Space::new().into() }).width(28).height(28).center(Length::Fixed(28.0)).style(|_| container::Style {
                    background: Some(iced::Background::Color(iced::Color::WHITE)),
                    border: iced::Border { radius: 14.0.into(), ..Default::default() },
                    ..Default::default()
                }),
                14.0,
                Msg::ItemTick(n.id.clone(), it.id.clone()),
            );
            let pillrow = row![tick, t::<Msg>(it.text.clone(), 17.0, rgb(0xEAFBF6)).font(medium()).wrapping(text::Wrapping::None)].spacing(12).align_y(Alignment::Center);
            col = col.push(container(pillrow).padding([8, 10]).width(Length::Fill).style(move |_| container::Style {
                background: Some(iced::Background::Color(al(rgb(if p.dark { 0x0C3A35 } else { 0x4A7C6F }), 0.85))),
                border: iced::Border { radius: 999.0.into(), ..Default::default() },
                ..Default::default()
            }));
        }
        if total > count { col = col.push(t::<Msg>(format!("+{} more", total - count), 14.0, al(tn.ink, 0.65))); }
        let h = 110.0 + count as f32 * 52.0 + if total > count { 24.0 } else { 0.0 };
        tone_card(p, ToneKind::Sage, h.max(160.0), col, Msg::OpenNote(n.id.clone()))
    }

    fn note_card<'a>(&'a self, n: &'a Note) -> (f32, Element<'a, Msg>) {
        let p = self.p;
        let tn = p.tone(ToneKind::Paper);
        let title = if n.title.trim().is_empty() { n.body.lines().next().unwrap_or("").to_string() } else { n.title.clone() };
        let body: String = if n.title.trim().is_empty() { n.body.lines().skip(1).collect::<Vec<_>>().join("\n") } else { n.body.clone() };
        let c = column![
            text(title).size(24).font(bold()).color(tn.accent).wrapping(text::Wrapping::WordOrGlyph),
            t::<Msg>(body.chars().take(160).collect::<String>(), 15.0, p.ink_soft),
            Space::new().height(Length::Fill),
            container(t::<Msg>(store::human_date(n.updated), 13.0, p.ink_faint)).align_right(Length::Fill),
        ]
        .spacing(8);
        tone_card(p, ToneKind::Paper, if n.body.len() > 120 { 230.0 } else { 180.0 }, c, Msg::OpenNote(n.id.clone()))
    }

    fn image_card<'a>(&'a self, n: &'a Note, _cw: f32) -> (f32, Element<'a, Msg>) {
        let p = self.p;
        let path = store::media_dir().join(&n.images[0]);
        let c = column![
            container(image(image::Handle::from_path(path)).content_fit(iced::ContentFit::Cover).width(Length::Fill).height(Length::Fill)).clip(true).height(Length::Fill).style(|_| container::Style { border: iced::Border { radius: 22.0.into(), ..Default::default() }, ..Default::default() }),
        ];
        tone_card(p, ToneKind::Paper, 260.0, c, Msg::OpenNote(n.id.clone()))
    }

    fn voice_card<'a>(&'a self, n: &'a Note) -> (f32, Element<'a, Msg>) {
        let p = self.p;
        let tn = p.tone(ToneKind::Lavender);
        let name = if n.title.trim().is_empty() { "Voice note".to_string() } else { n.title.clone() };
        let secs = n.duration_ms / 1000;
        let playing = self.is_playing(&n.id);
        let bars: Vec<Element<'_, Msg>> = (0..28)
            .map(|i| {
                let a = n.wave.get(i * n.wave.len().max(1) / 28).copied().unwrap_or(((i as f32 * 0.7).sin().abs() * 0.8 + 0.15).min(1.0));
                container("").width(4).height(8.0 + a * 40.0).style(|_| container::Style { background: Some(iced::Background::Color(iced::Color::WHITE)), border: iced::Border { radius: 2.0.into(), ..Default::default() }, ..Default::default() }).into()
            })
            .collect();
        let head = row![
            button(icon(if playing { "pause" } else { "play" }, 22.0, tn.ink)).on_press(Msg::Viewer(crate::viewer::VMsg::PlayVoice(n.id.clone()))).padding(0).style(|_, _| button::Style::default()),
            t::<Msg>(name, 17.0, tn.ink).font(medium()).width(Length::Fill),
            t::<Msg>(format!("0:{secs:02}"), 14.0, al(tn.ink, 0.8)),
        ]
        .spacing(10)
        .align_y(Alignment::Center);
        let c = column![head, Space::new().height(Length::Fill), container(row(bars).spacing(3).align_y(Alignment::Center)).center_x(Length::Fill)];
        tone_card(p, ToneKind::Lavender, 140.0, c, Msg::OpenNote(n.id.clone()))
    }

    pub fn pop_items(&self, pop: &Pop) -> (Vec<MenuItem>, PopAt) {
        match pop {
            Pop::Grid => (
                vec![
                    MenuItem::new("Files", "folder", Msg::Go(Screen::Files)),
                    MenuItem::new("Tools", "wrench", Msg::Go(Screen::Tools)),
                    MenuItem::new("Open file…", "folder-open", Msg::OpenPick),
                    MenuItem::new("Settings", "settings", Msg::Go(Screen::Settings)),
                ],
                PopAt::TopRight,
            ),
            Pop::Fan => (
                vec![
                    MenuItem::new("New note", "square-pen", Msg::NewNote(Kind::Text)),
                    MenuItem::new("To-do list", "list-checks", Msg::NewNote(Kind::List)),
                    MenuItem::new("Open a file…", "folder-open", Msg::OpenPick),
                    MenuItem::new("Create a PDF", "file-plus-2", Msg::Tool(crate::tools_ui::ToolId::Create)),
                    MenuItem::new("New scan", "camera", Msg::Tool(crate::tools_ui::ToolId::Scan)),
                ],
                PopAt::BottomCenter,
            ),
            Pop::FilesMore => self.files_more_items(),
            Pop::File(path) => self.file_menu_items(path),
            Pop::ViewerMore => self.viewer_more_items(),
            Pop::ViewerShare => self.viewer_share_items(),
            Pop::Sheet(_) => (vec![], PopAt::Center),
        }
    }
}
