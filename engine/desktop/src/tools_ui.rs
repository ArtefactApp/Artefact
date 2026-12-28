//! The Tools screen: every way to bend a PDF, as the Android app's cards.
use iced::widget::{column, container, row, scrollable, text, Space};
use iced::{Alignment, Element, Length, Task};
use serde_json::json;

use crate::theme::*;
use crate::viewer::SheetKind;
use crate::{App, Msg, Screen};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ToolId { Edit, FillSign, Combine, Scan, Comment, ReadAloud, Organize, Crop, Compress, Export, Protect, Recognize, Create, Split, Watermark }

pub struct ToolDef { pub id: ToolId, pub icon: &'static str, pub title: &'static str, pub body: &'static str, pub tone: ToneKind, pub cats: &'static [usize], pub h: f32 }

pub const CATS: [&str; 5] = ["All", "Read", "Create", "Edit", "Convert"];

pub const TOOLS: &[ToolDef] = &[
    ToolDef { id: ToolId::Edit, icon: "file-pen-line", title: "Edit PDF", body: "Change the text and pictures", tone: ToneKind::Blush, cats: &[3], h: 300.0 },
    ToolDef { id: ToolId::FillSign, icon: "signature", title: "Fill & Sign", body: "", tone: ToneKind::Lavender, cats: &[], h: 190.0 },
    ToolDef { id: ToolId::Scan, icon: "camera", title: "New scan", body: "", tone: ToneKind::Peach, cats: &[2], h: 230.0 },
    ToolDef { id: ToolId::Combine, icon: "combine", title: "Combine files", body: "Join several files into one PDF", tone: ToneKind::Sky, cats: &[2, 3], h: 300.0 },
    ToolDef { id: ToolId::Comment, icon: "message-square-text", title: "Add comment", body: "Comment, highlight and draw", tone: ToneKind::Butter, cats: &[3], h: 270.0 },
    ToolDef { id: ToolId::ReadAloud, icon: "audio-lines", title: "Read aloud", body: "", tone: ToneKind::Sage, cats: &[1], h: 230.0 },
    ToolDef { id: ToolId::Organize, icon: "layout-grid", title: "Organize pages", body: "Rotate, delete and reorder", tone: ToneKind::Orchid, cats: &[3], h: 250.0 },
    ToolDef { id: ToolId::Crop, icon: "crop", title: "Crop pages", body: "Trim the margins", tone: ToneKind::Sage, cats: &[3], h: 220.0 },
    ToolDef { id: ToolId::Compress, icon: "file-archive", title: "Compress PDF", body: "A smaller file", tone: ToneKind::Sky, cats: &[4], h: 230.0 },
    ToolDef { id: ToolId::Export, icon: "file-output", title: "Export PDF", body: "To Word, Excel, PowerPoint, HTML", tone: ToneKind::Peach, cats: &[4], h: 270.0 },
    ToolDef { id: ToolId::Protect, icon: "lock", title: "Set password", body: "Save a copy that asks for a password", tone: ToneKind::Lavender, cats: &[3], h: 260.0 },
    ToolDef { id: ToolId::Recognize, icon: "scan-text", title: "Recognize text", body: "Make scans searchable", tone: ToneKind::Butter, cats: &[1, 4], h: 230.0 },
    ToolDef { id: ToolId::Create, icon: "file-plus-2", title: "Create PDF", body: "From pictures, text or documents", tone: ToneKind::Blush, cats: &[2], h: 250.0 },
    ToolDef { id: ToolId::Split, icon: "scissors", title: "Split PDF", body: "Into several files", tone: ToneKind::Orchid, cats: &[3], h: 220.0 },
    ToolDef { id: ToolId::Watermark, icon: "droplet", title: "Watermark", body: "Stamp text on every page", tone: ToneKind::Peach, cats: &[3], h: 220.0 },
];

fn def(id: ToolId) -> &'static ToolDef { TOOLS.iter().find(|t| t.id == id).unwrap_or(&TOOLS[0]) }

impl App {
    pub fn tools_view(&self) -> Element<'_, Msg> {
        let p = self.p;
        let chips = row(CATS.iter().enumerate().map(|(i, c)| chip(p, c, i == self.tools_filter, Msg::ToolsFilter(i)))).spacing(12);
        let w = (self.cw() - 96.0).clamp(320.0, 1100.0);
        let cols = if w > 760.0 { 3 } else { 2 };
        let gap = 16.0;
        let cw = (w - gap * (cols as f32 - 1.0)) / cols as f32;
        let mut heights = vec![0.0f32; cols];
        let mut columns: Vec<Vec<Element<'_, Msg>>> = (0..cols).map(|_| vec![]).collect();
        for d in TOOLS.iter().filter(|d| self.tools_filter == 0 || d.cats.contains(&self.tools_filter)) {
            let i = heights.iter().enumerate().min_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal)).map(|x| x.0).unwrap_or(0);
            heights[i] += d.h + gap;
            columns[i].push(self.tool_card(d));
        }
        let bento = row(columns.into_iter().map(|c| column(c).spacing(gap).width(Length::Fixed(cw)).into())).spacing(gap).align_y(Alignment::Start);
        let page = column![
            Space::new().height(self.top_pad()),
            self.screen_header(false, None),
            Space::new().height(16),
            text("Tools").font(FRAUNCES).size(64).color(p.hero),
            t::<Msg>("Every way to bend a PDF, in one place.", 17.0, al(p.hero, 0.85)),
            Space::new().height(16),
            scrollable(chips).style(crate::theme::invisible_scroll).direction(scrollable::Direction::Horizontal(scrollable::Scrollbar::new().width(0).scroller_width(0))),
            Space::new().height(20),
            bento,
            Space::new().height(60),
        ]
        .width(Length::Fixed(w));
        scrollable(container(page).center_x(Length::Fill)).style(crate::theme::invisible_scroll).width(Length::Fill).height(Length::Fill).into()
    }

    fn tool_card(&self, d: &'static ToolDef) -> Element<'_, Msg> {
        let p = self.p;
        let tn = p.tone(d.tone);
        let c = iced::widget::stack![
            container(icon(d.icon, 84.0, al(tn.accent, 0.28))).align_right(Length::Fill),
            column![
                Space::new().height(Length::Fill),
                text(d.title).font(SERIF).size(34).color(tn.accent),
                if d.body.is_empty() { Element::from(Space::new()) } else { t::<Msg>(d.body, 15.0, al(tn.ink, 0.62)).into() },
            ]
            .spacing(4)
        ];
        let inner = container(c).padding(22).width(Length::Fill).height(Length::Fixed(d.h)).style(card(p, d.tone, 34.0));
        pad_btn(inner, 34.0, Msg::Tool(d.id)).width(Length::Fill).into()
    }

    pub fn tools_update(&mut self, msg: Msg) -> Task<Msg> {
        match msg {
            Msg::ToolsFilter(i) => { self.tools_filter = i; Task::none() }
            Msg::Tool(id) => {
                self.pop = None;
                let multi = matches!(id, ToolId::Combine | ToolId::Scan | ToolId::Create);
                if multi {
                    let (name, exts): (&str, &[&str]) = if id == ToolId::Scan { ("Pictures", &["png", "jpg", "jpeg", "tif", "tiff", "bmp", "gif"]) } else { ("Files", crate::files::PICK_EXTS) };
                    return Task::perform(
                        async move {
                            let picks = rfd::AsyncFileDialog::new().add_filter(name, exts).pick_files().await.unwrap_or_default();
                            let paths: Vec<String> = picks.iter().map(|f| f.path().to_string_lossy().into_owned()).collect();
                            if paths.is_empty() { return Err("cancelled".to_string()); }
                            let out = rfd::AsyncFileDialog::new().set_file_name("Combined.pdf").add_filter("PDF", &["pdf"]).save_file().await;
                            let Some(out) = out else { return Err("cancelled".to_string()) };
                            Ok((paths, out.path().to_string_lossy().into_owned()))
                        },
                        move |r| match r { Ok((paths, out)) => Msg::ToolFile(id, Some(format!("{}\n{out}", paths.join("\n")))), Err(_) => Msg::ToolFile(id, None) },
                    );
                }
                Task::perform(async { rfd::AsyncFileDialog::new().add_filter("Documents", crate::files::PICK_EXTS).pick_file().await.map(|f| f.path().to_string_lossy().into_owned()) }, move |p| Msg::ToolFile(id, p))
            }
            Msg::ToolFile(_, None) => Task::none(),
            Msg::ToolFile(id, Some(arg)) => {
                if matches!(id, ToolId::Combine | ToolId::Scan | ToolId::Create) {
                    let mut lines: Vec<String> = arg.lines().map(String::from).collect();
                    let out = lines.pop().unwrap_or_default();
                    let s = self.session.clone();
                    self.busy = Some("Making your PDF…".into());
                    return Task::perform(
                        async move {
                            tokio::task::spawn_blocking(move || {
                                let lines_len = lines.len();
                                let args = if lines_len < 2 { json!({ "paths": lines, "mode": "combine", "out": out }) } else { json!({ "paths": lines, "out": out }) }.to_string();
                                s.execute((if lines_len < 2 { "doc_create_multiple" } else { "doc_combine" }).into(), args).map(|_| format!("Saved {}", out.rsplit('/').next().unwrap_or(""))).map_err(|e| e.to_string())
                            })
                            .await
                            .map_err(|e| e.to_string())?
                        },
                        Msg::ToolDone,
                    );
                }
                let d = def(id);
                let _ = d;
                self.pending = Some(match id {
                    ToolId::Edit => SheetKind::Edit,
                    ToolId::FillSign => SheetKind::FillSign,
                    ToolId::Comment => SheetKind::Comment,
                    ToolId::ReadAloud => SheetKind::ReadAloud,
                    ToolId::Organize => SheetKind::Organize,
                    ToolId::Crop => SheetKind::Crop,
                    ToolId::Compress => SheetKind::Compress,
                    ToolId::Export => SheetKind::Export,
                    ToolId::Protect => SheetKind::Protect,
                    ToolId::Recognize => SheetKind::Recognize,
                    ToolId::Split => SheetKind::Split,
                    ToolId::Watermark => SheetKind::Watermark,
                    _ => SheetKind::Pages,
                });
                Task::done(Msg::OpenPath(arg))
            }
            Msg::ToolDone(r) => {
                self.busy = None;
                self.toast = Some(match r { Ok(m) => m, Err(e) => e });
                Task::none()
            }
            _ => Task::none(),
        }
    }
}

pub fn goto_tools() -> Msg { Msg::Go(Screen::Tools) }
