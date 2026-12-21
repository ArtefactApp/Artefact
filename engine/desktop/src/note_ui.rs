//! Notes: text (light Markdown), to-do lists, photos, and the day's thought.
use std::sync::Arc;

use iced::widget::text_editor::{Action, Content, Edit};
use iced::widget::{column, container, image, row, scrollable, text_editor, text_input, Space};
use iced::{Alignment, Element, Length, Task};

use crate::store::{self, Item, Kind, Note};
use crate::theme::*;
use crate::{App, MenuItem, Msg, Pop, PopAt, Screen};

impl App {
    pub fn open_image_note(&mut self, path: &str) -> Task<Msg> {
        let mut n = Note::new(Kind::Text);
        if let Some(name) = self.copy_media(path) {
            n.images.push(name);
            n.title = path.rsplit('/').next().unwrap_or("").to_string();
            let id = n.id.clone();
            self.store.notes.push(n);
            self.store.save_notes();
            return Task::done(Msg::OpenNote(id));
        }
        Task::none()
    }

    pub fn open_text_note(&mut self, path: &str) -> Task<Msg> {
        let body = std::fs::read_to_string(path).unwrap_or_default();
        let mut n = Note::new(Kind::Text);
        n.title = path.rsplit('/').next().unwrap_or("").trim_end_matches(".md").trim_end_matches(".txt").to_string();
        n.body = body;
        let id = n.id.clone();
        self.store.notes.push(n);
        self.store.save_notes();
        Task::done(Msg::OpenNote(id))
    }

    fn copy_media(&self, path: &str) -> Option<String> {
        let ext = crate::files::ext(path);
        let name = format!("{}.{}", store::new_id(), if ext.is_empty() { "jpg".into() } else { ext });
        std::fs::copy(path, store::media_dir().join(&name)).ok()?;
        Some(name)
    }

    pub fn finish_note(&mut self, id: &str) {
        self.editors.remove(id);
        if self.store.note(id).map(|n| n.is_empty()).unwrap_or(false) {
            self.store.notes.retain(|n| n.id != id);
        }
        self.store.save_notes();
    }

    fn touch(&mut self, id: &str) {
        if let Some(n) = self.store.note_mut(id) { n.updated = store::now_ms(); }
        self.store.save_notes();
    }

    pub fn note_update(&mut self, msg: Msg) -> Task<Msg> {
        match msg {
            Msg::NewNote(kind) => {
                self.pop = None;
                let mut n = Note::new(kind);
                if kind == Kind::List { n.items.push(Item { id: store::new_id(), ..Default::default() }); }
                let id = n.id.clone();
                self.store.notes.push(n);
                self.stack.push(Screen::Note(id.clone()));
                self.editors.insert(id, Content::new());
                Task::none()
            }
            Msg::OpenThought => {
                let day = store::today();
                let id = match self.store.notes.iter().find(|n| n.thought == day) {
                    Some(n) => n.id.clone(),
                    None => {
                        let (q, _) = store::thought_for(day);
                        let mut n = Note::new(Kind::Text);
                        n.title = q.to_string();
                        n.thought = day;
                        let id = n.id.clone();
                        self.store.notes.push(n);
                        id
                    }
                };
                Task::done(Msg::OpenNote(id))
            }
            Msg::OpenNote(id) => {
                self.pop = None;
                if let Some(n) = self.store.note(&id) { self.editors.insert(id.clone(), Content::with_text(&n.body)); }
                self.stack.push(Screen::Note(id));
                Task::none()
            }
            Msg::NoteTitle(id, s) => { if let Some(n) = self.store.note_mut(&id) { n.title = s; } self.touch(&id); Task::none() }
            Msg::NoteBody(id, action) => {
                let edit = action.is_edit();
                if let Some(c) = self.editors.get_mut(&id) { c.perform(action); let txt = c.text(); if edit { if let Some(n) = self.store.note_mut(&id) { n.body = txt.trim_end_matches('\n').to_string(); } self.touch(&id); } }
                Task::none()
            }
            Msg::NoteFmt(id, mark) => {
                if let Some(c) = self.editors.get_mut(&id) {
                    let sel = c.selection().unwrap_or_default();
                    let new = match mark {
                        "# " | "- " | "1. " => format!("{mark}{sel}"),
                        m => format!("{m}{sel}{m}"),
                    };
                    c.perform(Action::Edit(Edit::Paste(Arc::new(new))));
                    let txt = c.text();
                    if let Some(n) = self.store.note_mut(&id) { n.body = txt.trim_end_matches('\n').to_string(); }
                    self.touch(&id);
                }
                Task::none()
            }
            Msg::ItemText(id, item, s) => { if let Some(n) = self.store.note_mut(&id) { if let Some(i) = n.items.iter_mut().find(|i| i.id == item) { i.text = s; } } self.touch(&id); Task::none() }
            Msg::ItemTick(id, item) => { if let Some(n) = self.store.note_mut(&id) { if let Some(i) = n.items.iter_mut().find(|i| i.id == item) { i.done = !i.done; } } self.touch(&id); Task::none() }
            Msg::ItemAdd(id) => { if let Some(n) = self.store.note_mut(&id) { n.items.push(Item { id: store::new_id(), ..Default::default() }); } self.touch(&id); Task::none() }
            Msg::ItemDel(id, item) => { if let Some(n) = self.store.note_mut(&id) { n.items.retain(|i| i.id != item); } self.touch(&id); Task::none() }
            Msg::DeleteNote(id) => { self.store.notes.retain(|n| n.id != id); self.store.save_notes(); self.editors.remove(&id); self.pop = None; if self.stack.len() > 1 { self.stack.pop(); } Task::none() }
            Msg::PinNote(id) => { if let Some(n) = self.store.note_mut(&id) { n.pinned = !n.pinned; } self.touch(&id); self.pop = None; Task::none() }
            Msg::NoteAddImage(id) => Task::perform(async { rfd::AsyncFileDialog::new().add_filter("Pictures", &["png", "jpg", "jpeg"]).pick_file().await.map(|f| f.path().to_string_lossy().into_owned()) }, move |p| Msg::NoteImage(id.clone(), p)),
            Msg::NoteImage(id, Some(p)) => { if let Some(name) = self.copy_media(&p) { if let Some(n) = self.store.note_mut(&id) { n.images.push(name); } self.touch(&id); } Task::none() }
            _ => Task::none(),
        }
    }

    pub fn note_view<'a>(&'a self, id: &'a str) -> Element<'a, Msg> {
        let p = self.p;
        let Some(n) = self.store.note(id) else { return self.screen_header(true, None) };
        let tn = p.tone(ToneKind::Paper);
        let more = circle_btn(p, "ellipsis", Msg::Pop(Some(Pop::ViewerMore)));
        let _ = more;
        let menu = pad_btn(container(row![icon("pin", 18.0, if n.pinned { candy::lemon() } else { p.ink }), t::<Msg>(if n.pinned { "Pinned" } else { "Pin" }, 15.0, p.ink).font(medium())].spacing(6).align_y(Alignment::Center)).padding([11, 16]).style(glass(p, 999.0)), 999.0, Msg::PinNote(id.into()));
        let del = pad_btn(container(row![icon("trash-2", 18.0, candy::tomato()), t::<Msg>("Delete", 15.0, candy::tomato()).font(medium())].spacing(6).align_y(Alignment::Center)).padding([11, 16]).style(glass(p, 999.0)), 999.0, Msg::DeleteNote(id.into()));
        let top = self.screen_header(true, Some(row![menu, del].spacing(10).into()));

        let title = text_input(if n.thought != 0 { "Thought" } else { "Title" }, &n.title).on_input({ let id = id.to_string(); move |s| Msg::NoteTitle(id.clone(), s) }).size(36).font(bold()).padding(0).style(move |_, _| text_input::Style {
            background: iced::Background::Color(iced::Color::TRANSPARENT), border: iced::Border::default(), icon: p.ink, placeholder: p.ink_faint, value: tn.accent, selection: al(candy::sky(), 0.35),
        });

        let mut inner = column![title].spacing(16);
        if n.thought != 0 { inner = inner.push(t::<Msg>(store::thought_for(n.thought).1.replace("**", ""), 16.0, p.ink_soft).font(italic())); }
        for img in &n.images {
            inner = inner.push(container(image(image::Handle::from_path(store::media_dir().join(img))).width(Length::Fill).content_fit(iced::ContentFit::Contain)).max_height(420).style(|_| container::Style { border: iced::Border { radius: 20.0.into(), ..Default::default() }, ..Default::default() }).clip(true));
        }
        match n.kind {
            Kind::List => {
                for it in &n.items {
                    let tick = pad_btn(
                        container(if it.done { icon("check", 18.0, iced::Color::WHITE) } else { Space::new().into() }).width(30).height(30).center(Length::Fixed(30.0)).style(move |_| container::Style {
                            background: Some(iced::Background::Color(if it.done { candy::lime() } else { al(p.ink, 0.06) })),
                            border: iced::Border { color: if it.done { candy::lime() } else { p.ink_faint }, width: 1.5, radius: 15.0.into() },
                            ..Default::default()
                        }),
                        15.0,
                        Msg::ItemTick(id.into(), it.id.clone()),
                    );
                    let (nid, iid) = (id.to_string(), it.id.clone());
                    let field = text_input("Item", &it.text).on_input(move |s| Msg::ItemText(nid.clone(), iid.clone(), s)).on_submit(Msg::ItemAdd(id.into())).size(20).padding(6).style(move |_, _| text_input::Style {
                        background: iced::Background::Color(iced::Color::TRANSPARENT), border: iced::Border::default(), icon: p.ink, placeholder: p.ink_faint, value: if it.done { p.ink_faint } else { p.ink }, selection: al(candy::sky(), 0.35),
                    });
                    inner = inner.push(row![tick, field, pad_btn(container(icon("x", 16.0, p.ink_faint)).padding(8), 14.0, Msg::ItemDel(id.into(), it.id.clone()))].spacing(12).align_y(Alignment::Center));
                }
                inner = inner.push(pad_btn(row![icon("plus", 18.0, candy::sky()), t::<Msg>("Add item", 17.0, candy::sky()).font(medium())].spacing(8).padding([8, 4]), 12.0, Msg::ItemAdd(id.into())));
            }
            Kind::Voice => {
                let playing = self.is_playing(id);
                let bars: Vec<Element<'_, Msg>> = n.wave.iter().map(|a| container("").width(5).height(10.0 + a * 70.0).style(move |_| container::Style { background: Some(iced::Background::Color(candy::grape())), border: iced::Border { radius: 3.0.into(), ..Default::default() }, ..Default::default() }).into()).collect();
                inner = inner.push(container(row(bars).spacing(4).align_y(Alignment::Center)).center_x(Length::Fill));
                inner = inner.push(container(pill(if playing { "Pause" } else { "Play" }, candy::grape(), Msg::Viewer(crate::viewer::VMsg::PlayVoice(id.into())))).center_x(Length::Fill));
                inner = inner.push(container(t::<Msg>(format!("{}:{:02}", n.duration_ms / 60000, n.duration_ms / 1000 % 60), 16.0, p.ink_soft)).center_x(Length::Fill));
            }
            _ => {
                if let Some(c) = self.editors.get(id) {
                    let ed = text_editor(c).placeholder("Write here…").on_action({ let id = id.to_string(); move |a| Msg::NoteBody(id.clone(), a) }).size(19).height(Length::Shrink).min_height(260).padding(0).style(move |_, _| text_editor::Style {
                        background: iced::Background::Color(iced::Color::TRANSPARENT), border: iced::Border::default(), placeholder: p.ink_faint, value: p.ink, selection: al(candy::sky(), 0.35),
                    });
                    inner = inner.push(ed);
                }
            }
        }
        let fmt = |label: &'static str, mark: &'static str| pad_btn(container(t::<Msg>(label, 16.0, p.ink).font(bold())).padding([8, 14]).style(glass(p, 999.0)), 999.0, Msg::NoteFmt(id.into(), mark));
        let tools = row![
            fmt("B", "**"), fmt("I", "*"), fmt("H", "# "), fmt("• List", "- "), fmt("1.", "1. "),
            Space::new().width(Length::Fill),
            pad_btn(row![icon("image-plus", 18.0, p.ink), t::<Msg>("Photo", 15.0, p.ink).font(medium())].spacing(6).padding([8, 14]), 999.0, Msg::NoteAddImage(id.into())),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let sheet = container(column![inner, Space::new().height(18), if n.kind == Kind::Text { tools.into() } else { Element::from(Space::new()) }]).padding(30).width(Length::Fill).style(card(p, ToneKind::Paper, 34.0));
        let w = (self.cw() - 96.0).clamp(320.0, 820.0);
        let page = column![Space::new().height(self.top_pad()), top, Space::new().height(20), sheet, Space::new().height(60)].width(Length::Fixed(w));
        let _ = (PopAt::Center, MenuItem::new("", "x", Msg::Noop));
        scrollable(container(page).center_x(Length::Fill)).style(crate::theme::invisible_scroll).width(Length::Fill).height(Length::Fill).into()
    }
}
