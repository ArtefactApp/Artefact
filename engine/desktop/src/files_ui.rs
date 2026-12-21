//! The Files screen: Recent, Starred and On this Mac, with search, kind chips and a menu per file.
use iced::widget::{column, container, image, row, scrollable, text_input, Space};
use iced::{Alignment, Element, Length, Task};

use crate::files::{self, Entry, Kind};
use crate::store;
use crate::theme::*;
use crate::{App, FilesTab, MenuItem, Msg, Pop, PopAt, Screen};

impl App {
    pub fn files_update(&mut self, msg: Msg) -> Task<Msg> {
        match msg {
            Msg::OpenPick => {
                self.pop = None;
                Task::perform(
                    async { rfd::AsyncFileDialog::new().add_filter("Documents", files::PICK_EXTS).pick_file().await.map(|f| f.path().to_string_lossy().into_owned()) },
                    Msg::Picked,
                )
            }
            Msg::Picked(Some(p)) => Task::done(Msg::OpenPath(p)),
            Msg::Picked(None) => Task::none(),
            Msg::OpenPath(path) => {
                self.pop = None;
                let name = path.rsplit('/').next().unwrap_or("").to_string();
                match files::kind_of(&name) {
                    Kind::Images => return self.open_image_note(&path),
                    Kind::Text => return self.open_text_note(&path),
                    Kind::Maps => { self.toast = Some("Mind maps open in a later version".into()); return Task::none(); }
                    _ => {}
                }
                self.busy = Some(format!("Opening {name}…"));
                self.open_with_password(path, None)
            }
            Msg::Opened(Ok(d)) => {
                self.busy = None;
                if let Some(path) = d.path.clone() { self.store.add_recent(&path); }
                self.begin_viewer(d);
                if !matches!(self.screen(), Screen::Viewer) { self.stack.push(Screen::Viewer); }
                Task::batch([self.want_recent_thumbs(), Task::done(Msg::Viewer(crate::viewer::VMsg::FitWidth))])
            }
            Msg::Opened(Err(e)) => { self.busy = None; self.toast = Some(e); Task::none() }
            Msg::OpenFailed(path, e) => {
                self.busy = None;
                if e.contains("protected by a password") { self.pw = Some((path, String::new())); }
                else if e.contains("password is incorrect") { self.pw = Some((path, String::new())); self.toast = Some(e); }
                else { self.toast = Some(e); }
                Task::none()
            }
            Msg::Thumb(path, Some((w, h, px))) => { self.thumbs.insert(path, Some(image::Handle::from_rgba(w, h, px))); Task::none() }
            Msg::Thumbs(list) => { for (p, r) in list { if let Some((w, h, px)) = r { self.thumbs.insert(p, Some(image::Handle::from_rgba(w, h, px))); } } crate::relieve_memory(); Task::none() }
            Msg::FilesMore => { self.files_limit += 120; Task::none() }
            Msg::FilesScrolled(y) => {
                self.files_scroll = y;
                let start = ((y / 74.0) as usize).saturating_sub(2);
                let paths: Vec<String> = self.visible_paths().into_iter().skip(start).take(14).collect();
                if self.thumbs.len() > 300 { let keep: std::collections::HashSet<String> = paths.iter().cloned().chain(self.store.settings.recents.iter().take(6).map(|r| r.path.clone())).collect(); self.thumbs.retain(|k, _| keep.contains(k)); }
                self.want_thumbs(paths)
            }
            Msg::Thumb(..) => Task::none(),
            Msg::Scanned(list) => { self.scanned = list; self.scanned.shrink_to_fit(); self.scanning = false; self.recount(); crate::relieve_memory(); let paths: Vec<String> = self.visible_paths().into_iter().take(14).collect(); self.want_thumbs(paths) }
            Msg::Rescan => self.rescan(),
            Msg::AllowAccess => {
                for f in files::standard_folders() { if !self.store.settings.folders.contains(&f) { self.store.settings.folders.push(f); } }
                self.store.save_settings();
                self.tab = FilesTab::OnMac;
                self.pop = None;
                self.rescan()
            }
            Msg::AddFolder => {
                self.pop = None;
                Task::perform(async { rfd::AsyncFileDialog::new().pick_folder().await.map(|f| f.path().to_string_lossy().into_owned()) }, Msg::FolderPicked)
            }
            Msg::FolderPicked(Some(f)) => {
                if !self.store.settings.folders.contains(&f) { self.store.settings.folders.push(f); self.store.save_settings(); }
                self.tab = FilesTab::OnMac;
                self.rescan()
            }
            Msg::FolderPicked(None) => Task::none(),
            Msg::RemoveFolder(f) => { self.store.settings.folders.retain(|x| *x != f); self.store.save_settings(); self.pop = None; self.rescan() }
            Msg::FilesTab(t) => { self.tab = t; Task::none() }
            Msg::FilesKind(k) => { self.kind = k; Task::none() }
            Msg::FilesQuery(q) => { self.query = q; Task::none() }
            Msg::SortByName(b) => { self.store.settings.sort_name = b; self.store.save_settings(); self.pop = None; Task::none() }
            Msg::Star(p) => { self.store.toggle_star(&p); self.pop = None; Task::none() }
            Msg::RemoveRecent(p) => { self.store.settings.recents.retain(|r| r.path != p); self.store.save_settings(); self.pop = None; Task::none() }
            Msg::ClearRecent => { self.store.settings.recents.clear(); self.store.save_settings(); self.pop = None; Task::none() }
            Msg::Reveal(p) => { self.pop = None; let _ = std::process::Command::new("open").args(["-R", &p]).spawn(); Task::none() }
            Msg::CopyPath(p) => { self.pop = None; iced::clipboard::write(p) }
            Msg::Trash(p) => {
                self.pop = None;
                let script = format!("tell application \"Finder\" to delete POSIX file \"{}\"", p.replace('"', "\\\""));
                let _ = std::process::Command::new("osascript").args(["-e", &script]).output();
                self.store.settings.recents.retain(|r| r.path != p);
                self.store.save_settings();
                self.rescan()
            }
            _ => Task::none(),
        }
    }

    pub fn open_with_password(&self, path: String, password: Option<String>) -> Task<Msg> {
        let s = self.session.clone();
        let p2 = path.clone();
        Task::perform(
            async move { tokio::task::spawn_blocking(move || s.open(path, password).map_err(|e| e.to_string())).await.map_err(|e| e.to_string())? },
            move |r| match r { Ok(d) => Msg::Opened(Ok(d)), Err(e) => Msg::OpenFailed(p2.clone(), e) },
        )
    }

    /// The rows to show (at most `limit`, cloned) and how many there are in all.
    fn files_rows_limited(&self, limit: usize) -> (Vec<Entry>, usize) {
        let q = self.query.trim().to_lowercase();
        let pre = self.folder.as_ref().map(|f| format!("{f}/"));
        let keep = |e: &Entry| -> bool {
            let k = files::kind_of(e.name());
            if self.kind != Kind::All { if k != self.kind { return false; } } else if self.tab == FilesTab::OnMac && !files::is_document(k) { return false; }
            if let Some(p) = &pre { if !e.path.starts_with(p.as_str()) { return false; } }
            q.is_empty() || e.name().to_lowercase().contains(&q) || e.path.to_lowercase().contains(&q)
        };
        let owned: Vec<Entry>;
        let source: Vec<&Entry> = match self.tab {
            FilesTab::OnMac => self.scanned.iter().filter(|e| keep(e)).collect(),
            FilesTab::Recent => { owned = self.recent_entries(); owned.iter().filter(|e| keep(e)).collect() }
            FilesTab::Starred => { owned = self.store.settings.starred.iter().filter_map(|p| Entry::from_path(std::path::Path::new(p))).collect(); owned.iter().filter(|e| keep(e)).collect() }
        };
        let mut source = source;
        if self.store.settings.sort_name { source.sort_by_cached_key(|e| e.name().to_lowercase()); }
        let total = source.len();
        (source.into_iter().take(limit).cloned().collect(), total)
    }

    fn files_rows(&self) -> Vec<Entry> { self.files_rows_limited(self.files_limit).0 }

    /// The paths the Files list shows first (they get thumbnails; the rest show an icon, to keep memory low).
    pub fn visible_paths(&self) -> Vec<String> { self.files_rows().into_iter().map(|e| e.path).collect() }

    pub fn screen_header<'a>(&self, back: bool, right: Option<Element<'a, Msg>>) -> Element<'a, Msg> {
        let p = self.p;
        let left: Element<'a, Msg> = if back { circle_btn(p, "chevron-left", Msg::Back) } else { Space::new().into() };
        row![left, Space::new().width(Length::Fill), right.unwrap_or_else(|| Space::new().into())].align_y(Alignment::Center).into()
    }

    fn files_title(&self) -> String {
        if let Some(f) = &self.folder { return f.rsplit('/').next().unwrap_or("Folder").to_string(); }
        if self.kind != Kind::All { return self.kind.label().to_string(); }
        match self.tab { FilesTab::Recent => "Recent".into(), FilesTab::Starred => "Starred".into(), FilesTab::OnMac => "All files".into() }
    }

    pub fn files_view(&self) -> Element<'_, Msg> {
        let p = self.p;
        let (rows, total) = self.files_rows_limited(self.files_limit);
        let rows_shown = rows.len();
        let w = (self.cw() - 96.0).clamp(320.0, 1100.0);

        let search = container(
            row![icon("search", 20.0, p.ink_soft), text_input("Search by name or folder", &self.query).on_input(Msg::FilesQuery).size(18).padding(0).style(move |_, _| text_input::Style {
                background: iced::Background::Color(iced::Color::TRANSPARENT),
                border: iced::Border::default(),
                icon: p.ink,
                placeholder: p.ink_faint,
                value: p.ink,
                selection: al(candy::sky(), 0.35),
            })]
            .spacing(12)
            .align_y(Alignment::Center),
        )
        .padding([14, 22])
        .width(Length::Fill)
        .style(glass(p, 999.0));

        let kinds = row(Kind::ALL.iter().map(|k| chip(p, k.short(), *k == self.kind, Msg::FilesKind(*k)))).spacing(10);
        let list: Element<'_, Msg> = if rows.is_empty() { self.files_empty() } else { self.files_list(rows) };
        let status = if self.scanning { "Looking through this Mac…".to_string() } else { format!("{} {}", total, if total == 1 { "file" } else { "files" }) };

        let page = column![
            Space::new().height(self.top_pad()),
            row![
                column![heading(self.files_title(), 48.0, p), t::<Msg>(status, 15.0, al(p.hero, 0.85)).font(medium())].spacing(2).width(Length::Fill),
                circle_btn(p, "ellipsis", Msg::Pop(Some(Pop::FilesMore))),
            ].align_y(Alignment::Center),
            Space::new().height(14),
            search,
            Space::new().height(12),
            scrollable(kinds).style(crate::theme::invisible_scroll).direction(scrollable::Direction::Horizontal(scrollable::Scrollbar::new().width(0).scroller_width(0))),
            Space::new().height(18),
            list,
            if total > rows_shown { container(pill("Show more", candy::sky(), Msg::FilesMore)).center_x(Length::Fill).padding([14, 0]).into() } else { Element::from(Space::new()) },
            Space::new().height(60),
        ]
        .width(Length::Fixed(w));
        scrollable(container(page).center_x(Length::Fill)).style(crate::theme::invisible_scroll).on_scroll(|vp| Msg::FilesScrolled(vp.absolute_offset().y)).width(Length::Fill).height(Length::Fill).into()
    }

    fn files_empty(&self) -> Element<'_, Msg> {
        let p = self.p;
        let (title, body, action): (&str, &str, Option<(&str, Msg)>) = if self.scanning {
            ("Looking through this Mac…", "Your PDFs, Word, PowerPoint and Excel files are being found.", None)
        } else {
            match self.tab {
                FilesTab::Recent => ("No recent files", "Files you open will appear here.", Some(("Open a file", Msg::OpenPick))),
                FilesTab::Starred => ("Nothing starred", "Star a file from its ⋯ menu to keep it here.", None),
                FilesTab::OnMac => ("No documents found", "Nothing matches here. If macOS asked for access to Documents, Downloads or Desktop, allow it in System Settings ▸ Privacy & Security ▸ Files and Folders, or add a folder yourself.", Some(("Add a folder", Msg::AddFolder))),
            }
        };
        let mut col = column![t::<Msg>(title, 24.0, p.ink).font(bold()), t::<Msg>(body, 16.0, p.ink_soft)].spacing(10).align_x(Alignment::Center);
        if let Some((l, m)) = action { col = col.push(Space::new().height(8)).push(pill(l, candy::sky(), m)); }
        container(container(col).padding(32).width(Length::Fill).center_x(Length::Fill)).style(glass(p, 34.0)).width(Length::Fill).into()
    }

    fn files_list(&self, rows: Vec<Entry>) -> Element<'_, Msg> {
        let p = self.p;
        let mut out = column![].spacing(18);
        // grouped by when they changed (or by folder when sorted by name)
        let mut groups: Vec<(String, Vec<Entry>)> = vec![];
        for e in rows {
            let key = if self.store.settings.sort_name { e.folder().to_string() } else { date_group(e.modified) };
            match groups.iter_mut().find(|g| g.0 == key) { Some(g) => g.1.push(e), None => groups.push((key, vec![e])) }
        }
        let mut shown = 0usize;
        for (name, list) in groups {
            if shown > 1000 { break; }
            out = out.push(t::<Msg>(name, 22.0, p.ink).font(bold()));
            let mut col = column![].spacing(2);
            for e in list.into_iter().take(1000) { shown += 1; col = col.push(self.file_row(e)); }
            out = out.push(container(col).padding(8).width(Length::Fill).style(glass(p, 28.0)));
        }
        out.into()
    }

    fn file_row(&self, e: Entry) -> Element<'_, Msg> {
        let p = self.p;
        let thumb: Element<'_, Msg> = match self.thumbs.get(&e.path) {
            Some(Some(h)) => container(image(h.clone()).width(46).height(60).content_fit(iced::ContentFit::Cover).filter_method(image::FilterMethod::Linear)).clip(true).style(|_| container::Style { border: iced::Border { radius: 7.0.into(), color: al(iced::Color::BLACK, 0.1), width: 1.0 }, ..Default::default() }).into(),
            _ => container(icon(files::kind_of(e.name()).icon(), 24.0, p.ink_soft)).width(46).height(60).center(Length::Fixed(46.0)).style(|_| container::Style { background: Some(iced::Background::Color(al(iced::Color::WHITE, 0.6))), border: iced::Border { radius: 7.0.into(), ..Default::default() }, ..Default::default() }).into(),
        };
        let star: Element<'_, Msg> = if self.store.settings.starred.contains(&e.path) { icon("star", 15.0, candy::lemon()) } else { Space::new().into() };
        let home = std::env::var("HOME").unwrap_or_default();
        let nice = e.path.strip_prefix(&home).map(|r| format!("~{r}")).unwrap_or_else(|| e.path.clone());
        let dir = nice.rsplit_once('/').map(|x| x.0.to_string()).unwrap_or_default();
        let info = column![
            row![t::<Msg>(e.name().to_string(), 18.0, p.ink).font(semibold()).wrapping(iced::widget::text::Wrapping::None), star].spacing(8).align_y(Alignment::Center),
            t::<Msg>(format!("{} · {} · {}", store::human_date(e.modified), store::human_size(e.size), dir), 13.5, p.ink_soft).wrapping(iced::widget::text::Wrapping::None),
        ]
        .spacing(3)
        .width(Length::Fill);
        let kind = container(t::<Msg>(files::kind_of(e.name()).short(), 12.5, p.ink_soft).font(medium())).padding([4, 10]).style(move |_| container::Style { background: Some(iced::Background::Color(al(p.ink, 0.07))), border: iced::Border { radius: 999.0.into(), ..Default::default() }, ..Default::default() });
        let more = pad_btn(container(icon("ellipsis", 20.0, p.ink_soft)).padding(10), 20.0, Msg::Pop(Some(Pop::File(e.path.clone()))));
        let r = row![thumb, info, kind, more].spacing(16).align_y(Alignment::Center).padding([6, 10]);
        pad_btn(r, 18.0, Msg::OpenPath(e.path.clone())).width(Length::Fill).into()
    }

    pub fn files_more_items(&self) -> (Vec<MenuItem>, PopAt) {
        let s = &self.store.settings;
        let mut v = vec![
            MenuItem::new(if s.sort_name { "Sort by date" } else { "Sort by name" }, "arrow-up-down", Msg::SortByName(!s.sort_name)),
        ];
        for k in Kind::ALL { v.push(MenuItem::new(k.label(), k.icon(), Msg::FilesKind(k)).checked(k == self.kind)); }
        v.push(MenuItem::new("Refresh", "rotate-cw", Msg::Rescan));
        v.push(MenuItem::new("Add a folder", "folder-plus", Msg::AddFolder));
        if self.tab == FilesTab::OnMac && s.folders.is_empty() { v.push(MenuItem::new("Allow access to my documents", "folder-open", Msg::AllowAccess)); }
        for f in &s.folders {
            let name = f.rsplit('/').next().unwrap_or(f);
            v.push(MenuItem::new(format!("Stop listing {name}"), "folder-open", Msg::RemoveFolder(f.clone())));
        }
        if self.tab == FilesTab::Recent && !s.recents.is_empty() { v.push(MenuItem::new("Clear recent", "brush-cleaning", Msg::ClearRecent)); }
        (v, PopAt::TopRight)
    }

    pub fn file_menu_items(&self, path: &str) -> (Vec<MenuItem>, PopAt) {
        let starred = self.store.settings.starred.iter().any(|p| p == path);
        let mut v = vec![
            MenuItem::new("Open", "file-text", Msg::OpenPath(path.into())),
            MenuItem::new(if starred { "Remove star" } else { "Star" }, "star", Msg::Star(path.into())),
            MenuItem::new("Show in Finder", "folder-open", Msg::Reveal(path.into())),
            MenuItem::new("Copy path", "copy", Msg::CopyPath(path.into())),
        ];
        if self.store.settings.recents.iter().any(|r| r.path == path) { v.push(MenuItem::new("Remove from recent", "x", Msg::RemoveRecent(path.into()))); }
        v.push(MenuItem::new("Move to Trash", "trash-2", Msg::Trash(path.into())).danger());
        (v, PopAt::Center)
    }
}

/// "Today", "Yesterday", "Previous 7 Days", "Previous 30 Days", then the month.
fn date_group(ms: i64) -> String {
    use chrono::{Datelike, TimeZone};
    let Some(d) = chrono::Local.timestamp_millis_opt(ms).single() else { return "Earlier".into() };
    let days = (chrono::Local::now().date_naive() - d.date_naive()).num_days();
    match days {
        i64::MIN..=0 => "Today".into(),
        1 => "Yesterday".into(),
        2..=7 => "Previous 7 Days".into(),
        8..=30 => "Previous 30 Days".into(),
        _ => format!("{} {}", ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"][d.month0() as usize], d.year()),
    }
}
