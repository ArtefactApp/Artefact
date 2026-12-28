//! Artefact for the Mac: the Android app's desk, Files, Tools, viewer and notes, in pure Rust.
mod desk;
mod files;
mod files_ui;
mod grid;
mod icon_data;
mod note_ui;
mod settings_ui;
mod sidebar;
mod store;
mod theme;
mod thoughts_data;
mod tools_ui;
mod viewer;
mod voice;
mod welcome;

use std::collections::HashMap;
use std::sync::Arc;

use artefact::MobileSession;
use iced::widget::{container, image, mouse_area, stack};
use iced::{Element, Length, Size, Subscription, Task};

use files::{Entry, Kind as FileKind};
use store::{Kind, Store};
use theme::*;

fn main() -> iced::Result {
    iced::application(App::boot, App::update, App::view)
        .title(App::title)
        .theme(|a: &App| if a.p.dark { iced::Theme::Dark } else { iced::Theme::Light })
        .subscription(App::subscription)
        .font(include_bytes!("../assets/fonts/jakarta.ttf").as_slice())
        .font(include_bytes!("../assets/fonts/jakarta_italic.ttf").as_slice())
        .font(include_bytes!("../assets/fonts/doto.ttf").as_slice())
        .font(include_bytes!("../assets/fonts/dm_serif.ttf").as_slice())
        .font(include_bytes!("../assets/fonts/dm_serif_italic.ttf").as_slice())
        .font(include_bytes!("../assets/fonts/fraunces.ttf").as_slice())
        .default_font(SANS)
        .window(iced::window::Settings {
            size: Size::new(1180.0, 820.0),
            min_size: Some(Size::new(760.0, 560.0)),
            platform_specific: iced::window::settings::PlatformSpecific { title_hidden: true, titlebar_transparent: true, fullsize_content_view: true },
            ..Default::default()
        })
        .run()
}

#[derive(Clone, Debug, PartialEq)]
pub enum Screen {
    Desk,
    Files,
    Tools,
    Settings,
    Viewer,
    Note(String),
    Welcome(usize),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DeskFilter { All, Notes, Todo, Pdfs, Images, Audio }
impl DeskFilter {
    pub const ALL: [DeskFilter; 6] = [DeskFilter::All, DeskFilter::Notes, DeskFilter::Todo, DeskFilter::Pdfs, DeskFilter::Images, DeskFilter::Audio];
    pub fn chip(self) -> &'static str {
        match self { Self::All => "All", Self::Notes => "Notes", Self::Todo => "To-Do", Self::Pdfs => "PDFs", Self::Images => "Images", Self::Audio => "Audio" }
    }
    pub fn title(self) -> &'static str {
        match self { Self::All => "Your Artefacts", Self::Notes => "Your Notes", Self::Todo => "To-Do Lists", Self::Pdfs => "Your PDFs", Self::Images => "Your Images", Self::Audio => "Voice Notes" }
    }
}

/// What the sidebar has chosen.
#[derive(Clone, PartialEq, Debug)]
pub enum Nav { Desk, Recent, Starred, All, Kind(FileKind), Folder(String), Tools, Settings }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FilesTab { Recent, Starred, OnMac }

/// A floating menu.
#[derive(Clone, Debug, PartialEq)]
pub enum Pop {
    Grid,
    Fan,
    FilesMore,
    File(String),
    ViewerMore,
    ViewerShare,
    Sheet(viewer::SheetKind),
}

#[derive(Clone, Debug)]
pub struct MenuItem {
    pub label: String,
    pub icon: &'static str,
    pub msg: Msg,
    pub danger: bool,
    pub checked: bool,
}
impl MenuItem {
    pub fn new(label: impl Into<String>, icon: &'static str, msg: Msg) -> Self {
        MenuItem { label: label.into(), icon, msg, danger: false, checked: false }
    }
    pub fn danger(mut self) -> Self { self.danger = true; self }
    pub fn checked(mut self, c: bool) -> Self { self.checked = c; self }
}

#[derive(Clone, Debug)]
pub enum Msg {
    Go(Screen),
    Library(Nav),
    MenuPoll,
    MenuInit,
    Back,
    SetFilter(DeskFilter),
    Pop(Option<Pop>),
    // files
    OpenPick,
    Picked(Option<String>),
    OpenPath(String),
    Opened(Result<artefact::DocumentInfo, String>),
    OpenFailed(String, String),
    Thumb(String, Option<(u32, u32, Vec<u8>)>),
    Thumbs(Vec<(String, Option<(u32, u32, Vec<u8>)>)>),
    Scanned(Vec<Entry>),
    Rescan,
    AllowAccess,
    AddFolder,
    FolderPicked(Option<String>),
    RemoveFolder(String),
    FilesTab(FilesTab),
    FilesScrolled(f32),
    FilesMore,
    FilesKind(FileKind),
    FilesQuery(String),
    SortByName(bool),
    Star(String),
    RemoveRecent(String),
    ClearRecent,
    Reveal(String),
    CopyPath(String),
    Trash(String),
    // notes
    NewNote(Kind),
    OpenNote(String),
    NoteTitle(String, String),
    NoteBody(String, iced::widget::text_editor::Action),
    ItemText(String, String, String),
    ItemTick(String, String),
    ItemAdd(String),
    ItemDel(String, String),
    DeleteNote(String),
    PinNote(String),
    OpenThought,
    NoteFmt(String, &'static str),
    NoteAddImage(String),
    NoteImage(String, Option<String>),
    // tools
    ToolsFilter(usize),
    Tool(tools_ui::ToolId),
    ToolFile(tools_ui::ToolId, Option<String>),
    ToolDone(Result<String, String>),
    Dismiss,
    // viewer & friends
    Viewer(viewer::VMsg),
    // settings
    Theme(bool),
    SystemTheme(bool),
    Author(String),
    Toggle(settings_ui::Flag),
    Resized(Size),
    Welcome(usize),
    FileDropped(String),
    Noop,
}

pub struct App {
    pub p: Pal,
    pub store: Store,
    pub session: Arc<MobileSession>,
    pub stack: Vec<Screen>,
    pub filter: DeskFilter,
    pub pop: Option<Pop>,
    pub size: Size,
    pub wall_light: image::Handle,
    pub wall_dark: image::Handle,
    pub mark: image::Handle,
    pub thumbs: HashMap<String, Option<image::Handle>>,
    // files
    pub nav: Nav,
    pub files_scroll: f32,
    pub files_limit: usize,
    pub kind_counts: std::collections::HashMap<FileKind, usize>,
    pub folder_counts: std::collections::HashMap<String, usize>,
    pub folder: Option<String>,
    pub toast_ttl: u8,
    pub menu: Option<muda::Menu>,
    pub menu_ids: Vec<(muda::MenuId, Msg)>,
    pub tab: FilesTab,
    pub kind: FileKind,
    pub query: String,
    pub scanned: Vec<Entry>,
    pub scanning: bool,
    // notes
    pub editors: HashMap<String, iced::widget::text_editor::Content>,
    // tools
    pub tools_filter: usize,
    pub toast: Option<String>,
    pub busy: Option<String>,
    // viewer
    pub v: Option<viewer::ViewerState>,
    pub pending: Option<viewer::SheetKind>,
    pub pw: Option<(String, String)>,
    pub rec: Option<voice::Recorder>,
    pub playing: Option<(String, std::process::Child)>,
}

impl App {
    fn boot() -> (Self, Task<Msg>) {
        let store = Store::load();
        let dark = if store.settings.system_theme { system_is_dark() } else { store.settings.dark };
        let mut app = App {
            p: if dark { Pal::dark() } else { Pal::light() },
            store,
            session: MobileSession::new(),
            stack: vec![Screen::Desk],
            filter: DeskFilter::All,
            pop: None,
            size: Size::new(1180.0, 820.0),
            wall_light: image::Handle::from_bytes(include_bytes!("../assets/wallpaper_liquid_light.jpg").as_slice()),
            wall_dark: image::Handle::from_bytes(include_bytes!("../assets/wallpaper_liquid_dark.jpg").as_slice()),
            mark: image::Handle::from_bytes(include_bytes!("../assets/artefact_mark.png").as_slice()),
            thumbs: HashMap::new(),
            nav: Nav::Desk,
            files_scroll: 0.0,
            files_limit: 120,
            kind_counts: Default::default(),
            folder_counts: Default::default(),
            folder: None,
            toast_ttl: 0,
            menu: None,
            menu_ids: vec![],
            tab: FilesTab::OnMac,
            kind: FileKind::All,
            query: String::new(),
            scanned: vec![],
            scanning: false,
            editors: HashMap::new(),
            tools_filter: 0,
            toast: None,
            busy: None,
            v: None,
            pending: None,
            pw: None,
            rec: None,
            playing: None,
        };
        if !app.store.settings.welcomed { app.stack.push(Screen::Welcome(0)); }
        match std::env::var("ARTEFACT_SCREEN").as_deref() {
            Ok("files") => app.stack.push(Screen::Files),
            Ok("tools") => app.stack.push(Screen::Tools),
            Ok("settings") => app.stack.push(Screen::Settings),
            _ => {}
        }
        if std::env::var("ARTEFACT_LIGHT").is_ok() { app.set_dark(false); }
        let mut tasks = vec![app.rescan(), app.want_recent_thumbs(), Task::done(Msg::MenuInit)];
        if let Some(path) = std::env::args().nth(1).and_then(|p| std::fs::canonicalize(p).ok()) {
            tasks.push(Task::done(Msg::OpenPath(path.to_string_lossy().into_owned())));
        }
        (app, Task::batch(tasks))
    }

    fn title(&self) -> String { "Artefact".into() }

    fn subscription(&self) -> Subscription<Msg> {
        let mut subs = vec![
            iced::event::listen_with(|ev, _s, _w| match ev {
                iced::Event::Window(iced::window::Event::FileDropped(p)) => Some(Msg::FileDropped(p.to_string_lossy().into_owned())),
                iced::Event::Window(iced::window::Event::Resized(s)) => Some(Msg::Resized(s)),
                iced::Event::Window(iced::window::Event::Opened { size, .. }) => Some(Msg::Resized(size)),
                _ => None,
            }),
            iced::time::every(std::time::Duration::from_millis(150)).map(|_| Msg::MenuPoll),
            self.viewer_subscription(),
        ];
        if std::env::var("ARTEFACT_AUTOSCROLL").is_ok() { subs.push(iced::time::every(std::time::Duration::from_millis(500)).map(|_| Msg::Viewer(viewer::VMsg::Step(1)))); }
        if self.toast.is_some() { subs.push(iced::time::every(std::time::Duration::from_secs(1)).map(|_| Msg::Dismiss)); }
        Subscription::batch(subs)
    }

    /// Counts for the sidebar, worked out once per scan (not every frame).
    pub fn recount(&mut self) {
        self.kind_counts.clear();
        self.folder_counts.clear();
        let home = std::env::var("HOME").unwrap_or_default();
        let mut roots: Vec<String> = ["Documents", "Downloads", "Desktop"].iter().map(|n| format!("{home}/{n}/")).collect();
        roots.push(format!("{home}/Library/Mobile Documents/"));
        roots.extend(self.store.settings.folders.iter().map(|f| format!("{f}/")));
        for e in &self.scanned {
            *self.kind_counts.entry(files::kind_of(e.name())).or_default() += 1;
            for r in &roots { if e.path.starts_with(r.as_str()) { *self.folder_counts.entry(r.trim_end_matches('/').to_string()).or_default() += 1; } }
        }
    }

    pub fn screen(&self) -> &Screen { self.stack.last().unwrap_or(&Screen::Desk) }

    pub fn rescan(&mut self) -> Task<Msg> {
        let mut roots = self.store.settings.folders.clone();
        roots.retain(|r| std::path::Path::new(r).is_dir());
        self.scanning = true;
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    let mut all = files::scan_spotlight();
                    if !roots.is_empty() {
                        let seen: std::collections::HashSet<String> = all.iter().map(|e| e.path.clone()).collect();
                        all.extend(files::scan(&roots).into_iter().filter(|e| !seen.contains(&e.path)));
                        all.sort_by(|a, b| b.modified.cmp(&a.modified));
                    }
                    all
                })
                .await
                .unwrap_or_default()
            },
            Msg::Scanned,
        )
    }

    /// Ask for the first page of each path not drawn yet: a few small batches, each worked through one
    /// file at a time, so opening many documents never means many open at once.
    pub fn want_thumbs(&mut self, paths: impl IntoIterator<Item = String>) -> Task<Msg> {
        let mut todo: Vec<String> = vec![];
        for path in paths {
            if self.thumbs.contains_key(&path) { continue; }
            self.thumbs.insert(path.clone(), None);
            let name = path.rsplit('/').next().unwrap_or("").to_string();
            let small = std::fs::metadata(&path).map(|m| m.len() <= 30_000_000).unwrap_or(false);
            if files::engine_reads(&name) && small { todo.push(path); }
        }
        let tasks: Vec<Task<Msg>> = todo
            .chunks(6)
            .map(|c| {
                let batch = c.to_vec();
                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            batch.into_iter().map(|p| { let r = artefact::file_thumbnail(p.clone(), 150).ok().map(|i| (i.width, i.height, i.rgba)); (p, r) }).collect::<Vec<_>>()
                        })
                        .await
                        .unwrap_or_default()
                    },
                    Msg::Thumbs,
                )
            })
            .collect();
        Task::batch(tasks)
    }

    pub fn want_recent_thumbs(&mut self) -> Task<Msg> {
        let paths: Vec<String> = self.store.settings.recents.iter().take(30).map(|r| r.path.clone()).filter(|p| std::path::Path::new(p).exists()).collect();
        self.want_thumbs(paths)
    }

    pub fn recent_entries(&self) -> Vec<Entry> {
        self.store.settings.recents.iter().filter_map(|r| Entry::from_path(std::path::Path::new(&r.path)).map(|mut e| { e.modified = r.opened; e })).collect()
    }

    pub fn set_dark(&mut self, d: bool) { self.p = if d { Pal::dark() } else { Pal::light() }; }

    fn update(&mut self, msg: Msg) -> Task<Msg> {
        let t = self.update_inner(msg);
        if self.toast.is_some() && self.toast_ttl == 0 { self.toast_ttl = 4; }
        if self.toast.is_none() { self.toast_ttl = 0; }
        t
    }

    /// The width the screen's content has: the window less the sidebar.
    pub fn cw(&self) -> f32 {
        if self.shows_sidebar() { self.size.width - sidebar::WIDTH } else { self.size.width }
    }
    pub fn shows_sidebar(&self) -> bool { !matches!(self.screen(), Screen::Viewer | Screen::Welcome(_)) }

    fn update_inner(&mut self, msg: Msg) -> Task<Msg> {
        match msg {
            Msg::MenuInit => { self.init_menu(); Task::none() }
            Msg::MenuPoll => self.poll_menu(),
            Msg::Library(n) => self.library(n),
            Msg::Noop => Task::none(),
            Msg::Welcome(i) => {
                if i >= 4 { self.store.settings.welcomed = true; self.store.save_settings(); self.stack = vec![Screen::Desk]; }
                else if let Some(s) = self.stack.last_mut() { *s = Screen::Welcome(i); }
                Task::none()
            }
            Msg::FileDropped(p) => { if files::is_openable(p.rsplit('/').next().unwrap_or("")) { Task::done(Msg::OpenPath(p)) } else { Task::none() } }
            Msg::Resized(s) => {
                self.size = s;
                if matches!(self.screen(), Screen::Viewer) && self.v.as_ref().map(|v| v.fit).unwrap_or(false) { return Task::done(Msg::Viewer(viewer::VMsg::FitWidth)); }
                Task::none()
            }
            Msg::Go(s) => {
                self.pop = None;
                if s == Screen::Desk { self.stack = vec![Screen::Desk]; self.nav = Nav::Desk; }
                else if s == Screen::Files && self.nav == Nav::Desk { self.nav = Nav::All; self.tab = FilesTab::OnMac; self.kind = FileKind::All; self.folder = None; self.stack = vec![Screen::Files]; }
                else if matches!(s, Screen::Tools | Screen::Settings) { self.nav = if s == Screen::Tools { Nav::Tools } else { Nav::Settings }; self.stack = vec![s.clone()]; }
                else { self.stack.push(s.clone()); }
                match s {
                    Screen::Files => { let r = self.rescan(); let t = self.want_recent_thumbs(); Task::batch([r, t]) }
                    _ => Task::none(),
                }
            }
            Msg::Back => {
                self.pop = None;
                if let Some(Screen::Note(id)) = self.stack.last().cloned() { self.finish_note(&id); }
                if matches!(self.stack.last(), Some(Screen::Viewer)) { self.close_viewer(); }
                if self.stack.len() > 1 { self.stack.pop(); }
                Task::none()
            }
            Msg::SetFilter(f) => { self.filter = f; Task::none() }
            Msg::Pop(p) => { self.pop = p; Task::none() }
            Msg::Dismiss => {
                // the timer's tick: counts the toast down; a click elsewhere closes the menu
                if self.toast_ttl > 0 { self.toast_ttl -= 1; if self.toast_ttl == 0 { self.toast = None; } }
                Task::none()
            }
            Msg::Theme(d) => { self.store.settings.dark = d; self.store.settings.system_theme = false; self.store.save_settings(); self.set_dark(d); Task::none() }
            Msg::SystemTheme(s) => {
                self.store.settings.system_theme = s;
                self.store.save_settings();
                if s { self.set_dark(system_is_dark()); } else { let d = self.store.settings.dark; self.set_dark(d); }
                Task::none()
            }
            Msg::Author(a) => { self.store.settings.author = a; self.store.save_settings(); Task::none() }
            Msg::Toggle(f) => { settings_ui::toggle(&mut self.store.settings, f); self.store.save_settings(); Task::none() }
            Msg::Viewer(m) => self.viewer_update(m),
            m @ (Msg::OpenPick | Msg::Picked(_) | Msg::OpenPath(_) | Msg::Opened(_) | Msg::OpenFailed(..) | Msg::Thumb(..) | Msg::Thumbs(_) | Msg::Scanned(_) | Msg::Rescan | Msg::AllowAccess | Msg::AddFolder
            | Msg::FolderPicked(_) | Msg::RemoveFolder(_) | Msg::FilesTab(_) | Msg::FilesScrolled(_) | Msg::FilesMore | Msg::FilesKind(_) | Msg::FilesQuery(_) | Msg::SortByName(_) | Msg::Star(_)
            | Msg::RemoveRecent(_) | Msg::ClearRecent | Msg::Reveal(_) | Msg::CopyPath(_) | Msg::Trash(_)) => self.files_update(m),
            m @ (Msg::NewNote(_) | Msg::OpenNote(_) | Msg::NoteTitle(..) | Msg::NoteBody(..) | Msg::ItemText(..) | Msg::ItemTick(..) | Msg::ItemAdd(_) | Msg::ItemDel(..)
            | Msg::DeleteNote(_) | Msg::PinNote(_) | Msg::OpenThought | Msg::NoteFmt(..) | Msg::NoteAddImage(_) | Msg::NoteImage(..)) => self.note_update(m),
            m @ (Msg::ToolsFilter(_) | Msg::Tool(_) | Msg::ToolFile(..) | Msg::ToolDone(_)) => self.tools_update(m),
        }
    }

    fn view(&self) -> Element<'_, Msg> {
        let wall = if self.p.dark { &self.wall_dark } else { &self.wall_light };
        let backdrop: Element<'_, Msg> = if self.store.settings.liquid {
            image(wall.clone()).width(Length::Fill).height(Length::Fill).content_fit(iced::ContentFit::Cover).into()
        } else {
            let (a, b, c) = if self.p.dark { (rgb(0x0A0B1E), rgb(0x14123A), rgb(0x0B1030)) } else { (rgb(0x9AB4DC), rgb(0xB3C5E8), rgb(0xA8BEE3)) };
            let g = iced::Gradient::Linear(iced::gradient::Linear::new(iced::Radians(std::f32::consts::PI)).add_stop(0.0, a).add_stop(0.5, b).add_stop(1.0, c));
            container("").width(Length::Fill).height(Length::Fill).style(move |_| container::Style { background: Some(iced::Background::Gradient(g)), ..Default::default() }).into()
        };
        let body: Element<'_, Msg> = if self.shows_sidebar() { iced::widget::row![self.sidebar_view(), self.screen_body()].into() } else { self.screen_body() };
        let _unused = || -> Element<'_, Msg> { match self.screen() {
            Screen::Desk => self.desk_view(),
            Screen::Files => self.files_view(),
            Screen::Tools => self.tools_view(),
            Screen::Settings => self.settings_view(),
            Screen::Viewer => self.viewer_view(),
            Screen::Note(id) => self.note_view(id),
            Screen::Welcome(i) => self.welcome_view(*i),
        } };
        let mut layers: Vec<Element<'_, Msg>> = vec![backdrop, body];
        if let Some(pop) = &self.pop {
            layers.push(self.pop_view(pop));
        }
        if let Some(d) = self.pw_dialog() { layers.push(d); }
        if let Some(msg) = &self.toast {
            layers.push(container(container(theme::t::<Msg>(msg.as_str(), 15.0, self.p.ink).font(medium())).padding([12, 20]).style(frost(self.p, 999.0))).center_x(Length::Fill).align_bottom(Length::Fill).padding(110).into());
        }
        stack(layers).width(Length::Fill).height(Length::Fill).into()
    }

    fn screen_body(&self) -> Element<'_, Msg> {
        match self.screen() {
            Screen::Desk => self.desk_view(),
            Screen::Files => self.files_view(),
            Screen::Tools => self.tools_view(),
            Screen::Settings => self.settings_view(),
            Screen::Viewer => self.viewer_view(),
            Screen::Note(id) => self.note_view(id),
            Screen::Welcome(i) => self.welcome_view(*i),
        }
    }

    /// The sidebar chose something: show it.
    fn library(&mut self, n: Nav) -> Task<Msg> {
        self.pop = None;
        self.query.clear();
        self.files_limit = 120;
        self.folder = None;
        match &n {
            Nav::Desk => { self.stack = vec![Screen::Desk]; }
            Nav::Tools => { self.stack = vec![Screen::Tools]; }
            Nav::Settings => { self.stack = vec![Screen::Settings]; }
            Nav::Recent => { self.stack = vec![Screen::Files]; self.tab = FilesTab::Recent; self.kind = FileKind::All; }
            Nav::Starred => { self.stack = vec![Screen::Files]; self.tab = FilesTab::Starred; self.kind = FileKind::All; }
            Nav::All => { self.stack = vec![Screen::Files]; self.tab = FilesTab::OnMac; self.kind = FileKind::All; }
            Nav::Kind(k) => { self.stack = vec![Screen::Files]; self.tab = FilesTab::OnMac; self.kind = *k; }
            Nav::Folder(f) => { self.stack = vec![Screen::Files]; self.tab = FilesTab::OnMac; self.kind = FileKind::All; self.folder = Some(f.clone()); }
        }
        self.nav = n;
        let paths: Vec<String> = self.visible_paths().into_iter().take(40).collect();
        Task::batch([self.want_recent_thumbs(), self.want_thumbs(paths)])
    }

    /// A scrim that closes the open menu, with the menu placed where it belongs.
    fn pop_view<'a>(&'a self, pop: &'a Pop) -> Element<'a, Msg> {
        let scrim = mouse_area(container("").width(Length::Fill).height(Length::Fill)).on_press(Msg::Pop(None));
        let (items, align): (Vec<MenuItem>, PopAt) = self.pop_items(pop);
        let menu = menu_card(self.p, items);
        let placed: Element<'_, Msg> = match align {
            PopAt::TopRight => container(menu).align_right(Length::Fill).padding(iced::Padding { top: 76.0, right: 24.0, bottom: 0.0, left: 0.0 }).into(),
            PopAt::BottomCenter => container(menu).center_x(Length::Fill).align_bottom(Length::Fill).padding(iced::Padding { bottom: 110.0, ..Default::default() }).into(),
            PopAt::Center => container(menu).center(Length::Fill).into(),
        };
        stack![scrim, placed].into()
    }
}

pub enum PopAt { TopRight, BottomCenter, Center }

pub fn menu_card<'a>(p: Pal, items: Vec<MenuItem>) -> Element<'a, Msg> {
    let mut col = iced::widget::column![].spacing(2).padding(8).width(Length::Fixed(300.0));
    for it in items {
        let ink = if it.danger { candy::tomato() } else { p.ink };
        let right: Element<'_, Msg> = if it.checked { icon("check", 18.0, ink) } else { icon(it.icon, 18.0, al(ink, 0.8)) };
        let row = iced::widget::row![t::<Msg>(it.label, 17.0, ink).font(medium()).width(Length::Fill), right].align_y(iced::Alignment::Center).padding([12, 14]);
        col = col.push(pad_btn(row, 14.0, it.msg).width(Length::Fill));
    }
    container(col).style(frost(p, 26.0)).into()
}

#[cfg(target_os = "macos")]
fn system_is_dark() -> bool {
    std::process::Command::new("defaults").args(["read", "-g", "AppleInterfaceStyle"]).output().map(|o| String::from_utf8_lossy(&o.stdout).contains("Dark")).unwrap_or(false)
}
#[cfg(not(target_os = "macos"))]
fn system_is_dark() -> bool { false }

// ---------------------------------------------------------------- the menu bar
impl App {
    fn init_menu(&mut self) {
        use muda::accelerator::{Accelerator, Code, Modifiers};
        use muda::{Menu, MenuItem as MI, PredefinedMenuItem as P, Submenu};
        let menu = Menu::new();
        let mut ids: Vec<(muda::MenuId, Msg)> = vec![];
        let mut item = |label: &str, acc: Option<Accelerator>, msg: Msg| -> MI { let m = MI::new(label, true, acc); ids.push((m.id().clone(), msg)); m };
        let cmd = |c: Code| Some(Accelerator::new(Some(Modifiers::META), c));
        let cmd_shift = |c: Code| Some(Accelerator::new(Some(Modifiers::META | Modifiers::SHIFT), c));
        let app = Submenu::new("Artefact", true);
        let _ = app.append_items(&[&P::about(None, None), &P::separator(), &P::services(None), &P::separator(), &P::hide(None), &P::hide_others(None), &P::show_all(None), &P::separator(), &P::quit(None)]);
        let file = Submenu::new("File", true);
        let _ = file.append_items(&[
            &item("Open…", cmd(Code::KeyO), Msg::OpenPick),
            &item("Open Folder…", cmd_shift(Code::KeyO), Msg::AddFolder),
            &P::separator(),
            &item("Save", cmd(Code::KeyS), Msg::Viewer(viewer::VMsg::Save)),
            &item("Save a Copy…", cmd_shift(Code::KeyS), Msg::Viewer(viewer::VMsg::SaveCopy)),
            &P::separator(),
            &item("Close Document", cmd(Code::KeyW), Msg::Back),
        ]);
        let edit = Submenu::new("Edit", true);
        let _ = edit.append_items(&[&item("Undo", cmd(Code::KeyZ), Msg::Viewer(viewer::VMsg::Undo)), &item("Redo", cmd_shift(Code::KeyZ), Msg::Viewer(viewer::VMsg::Redo)), &P::separator(), &item("Find…", cmd(Code::KeyF), Msg::Viewer(viewer::VMsg::Sheet(Some(viewer::SheetKind::Search))))]);
        let view = Submenu::new("View", true);
        let _ = view.append_items(&[
            &item("Zoom In", cmd(Code::Equal), Msg::Viewer(viewer::VMsg::Zoom(1.2))),
            &item("Zoom Out", cmd(Code::Minus), Msg::Viewer(viewer::VMsg::Zoom(1.0 / 1.2))),
            &item("Fit to Width", cmd(Code::Digit0), Msg::Viewer(viewer::VMsg::FitWidth)),
            &P::separator(),
            &item("Two Pages", None, Msg::Toggle(settings_ui::Flag::TwoPages)),
            &P::separator(),
            &item("Desk", cmd(Code::Digit1), Msg::Library(Nav::Desk)),
            &item("All Files", cmd(Code::Digit2), Msg::Library(Nav::All)),
            &item("Recent", cmd(Code::Digit3), Msg::Library(Nav::Recent)),
            &item("Tools", cmd(Code::Digit4), Msg::Library(Nav::Tools)),
            &P::separator(),
            &P::fullscreen(None),
        ]);
        let tools = Submenu::new("Tools", true);
        for (label, id) in [("Compress…", tools_ui::ToolId::Compress), ("Combine Files…", tools_ui::ToolId::Combine), ("Split…", tools_ui::ToolId::Split), ("Export…", tools_ui::ToolId::Export), ("Set Password…", tools_ui::ToolId::Protect), ("Recognize Text…", tools_ui::ToolId::Recognize), ("Watermark…", tools_ui::ToolId::Watermark)] {
            let _ = tools.append(&item(label, None, Msg::Tool(id)));
        }
        let window = Submenu::new("Window", true);
        let _ = window.append_items(&[&P::minimize(None), &P::maximize(None), &P::separator(), &P::bring_all_to_front(None)]);
        let _ = menu.append_items(&[&app, &file, &edit, &view, &tools, &window]);
        window.set_as_windows_menu_for_nsapp();
        menu.init_for_nsapp();
        self.menu = Some(menu);
        self.menu_ids = ids;
    }

    fn poll_menu(&mut self) -> Task<Msg> {
        let mut tasks = vec![];
        while let Ok(ev) = muda::MenuEvent::receiver().try_recv() {
            if let Some((_, m)) = self.menu_ids.iter().find(|(id, _)| *id == ev.id) { tasks.push(Task::done(m.clone())); }
        }
        Task::batch(tasks)
    }
}

/// Hand freed memory back to macOS (the allocator keeps big freed blocks otherwise: after a PDF is
/// opened for its thumbnail, or a big page is drawn, the process would stay large).
pub fn relieve_memory() {
    #[cfg(target_os = "macos")]
    {
        unsafe extern "C" { fn malloc_zone_pressure_relief(zone: *mut std::ffi::c_void, goal: usize) -> usize; }
        // SAFETY: a null zone means "all zones"; the call only returns unused pages to the system.
        unsafe { malloc_zone_pressure_relief(std::ptr::null_mut(), 0); }
    }
}
