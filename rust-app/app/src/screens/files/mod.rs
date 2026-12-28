//! Files: the documents in three tabs (Recent, Starred, On device), a search
//! that stretches out of a button, a ⋯ menu (sort, filter by kind, folders),
//! rows with a star and a file menu, multi-select, and the dialogs of the
//! file actions.
//!
//! The file menu and the dialogs are shared with the Home desk: it calls
//! [`file_menu`] in the rows of a popup and [`overlays`] once a frame.
//!
//! Everything is mock: the documents of `mock::Data`; the folders the On
//! device tab lists are kept in [`State`].

mod actions;
#[cfg(test)]
mod captures;
mod empty;
pub(crate) mod glyphs;
mod menu;
mod model;
mod rows;
mod to_folder;

use rust_glass::animation::Tuning;
use rust_glass::input::Key;
use rust_glass::prelude::*;
use rust_glass::widgets::press::flat_press;

use crate::kit::rows::{self as panel_rows, List};
use crate::kit::text::{self, backdrop_dark, shaded_text};
use crate::mock::{Data, DocId};
use crate::shell::{Nav, Route, ToolKind};
pub use actions::{Act, open_trash, overlays, perform};
use empty::Hero;
use glyphs::{Glyph, Mark};
use menu::Pick;
pub use menu::{doc_menu, file_menu};
pub use model::{Kind, Tab};

/// Space at both sides of the page.
const MARGIN: f32 = 16.0;
/// The widest the lists grow on a wide window; they stay centred.
const COLUMN_MAX: f32 = 760.0;
/// Room under the last row.
const CLEARANCE: f32 = 40.0;
/// How long "Looking for PDFs" shows after the folders changed, in seconds.
const SCAN: f64 = 1.0;

pub struct State {
    tab: Tab,
    query: String,
    search_open: bool,
    sort_by_name: bool,
    reverse: bool,
    kind: Kind,
    /// The folders the On device tab lists.
    folders: Vec<String>,
    scanning_until: f64,
}

impl Default for State {
    fn default() -> Self {
        Self {
            tab: Tab::Recent,
            query: String::new(),
            search_open: false,
            sort_by_name: false,
            reverse: false,
            kind: Kind::All,
            folders: model::FOLDERS.iter().map(|f| f.to_string()).collect(),
            scanning_until: 0.0,
        }
    }
}

impl State {
    /// Shows `tab` the next time the screen is drawn (the desk's Recent and
    /// Files cards, the widgets).
    pub fn open_tab(&mut self, tab: Tab) {
        self.tab = tab;
    }

    /// Opens the search bar and gives it the keyboard (the dock's search
    /// button).
    pub fn focus_search(&mut self) {
        self.search_open = true;
    }
}

/// What "Add files" offers: the documents the app opens.
const ADD_TYPES: &[&str] = &[
    "application/pdf",
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    "application/vnd.openxmlformats-officedocument.presentationml.presentation",
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
    "text/csv",
    "text/plain",
    "text/markdown",
    "image/png",
    "image/jpeg",
];

pub fn show(state: &mut State, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data) {
    prune_copies(data);
    // Documents picked with "Add files": all join the library, none opens.
    if let Some(files) = crate::host::take_files("add-files") {
        let added = files.iter().filter(|p| data.backend.add_path(p).is_ok()).count();
        if added > 0 {
            data.backend.rescan();
            ctx.haptic(Feel::Confirm);
            ctx.toast(Some(Icon::Plus), crate::i18n::plural("files_count", added as i64));
        }
    }
    let groups = model::groups(state, data);
    let ticked = actions::with(ctx, |s| s.selection.clone());
    let selection = ticked.len();
    // The page is the whole screen, so rows scroll under the bars; the
    // content keeps clear of them with the insets.
    let page = Rect { min: vec2(area.min.x, ctx.screen.min.y), max: vec2(area.max.x, ctx.screen.max.y) };
    let top = area.min.y - ctx.screen.min.y;
    let bottom = ctx.screen.max.y - area.max.y;
    region(ctx, "files", page, |ui| {
        ScrollArea::new()
            .id("files")
            .fade(top.clamp(12.0, 40.0), CLEARANCE)
            .hide_bars()
            .insets(0.0, CLEARANCE + bottom)
            .show(ui, |ui| {
                ui.spacing = 0.0;
                ui.space(top + 8.0);
                let margin = MARGIN.max((page.width() - COLUMN_MAX) * 0.5);
                ui.padded(vec2(margin, 0.0), |ui| {
                    if selection > 0 {
                        selection_row(state, ui, nav, data, selection);
                    } else {
                        header_row(state, ui, nav, data);
                        title(ui, model::count(&groups));
                    }
                    controls(state, ui);
                });
                ui.padded(vec2(margin, 0.0), |ui| content(state, ui, nav, data, &groups, &ticked));
            });
    });
    overlays(ctx, data);

    // Back steps out of the selection, then out of the search, then leaves.
    if selection > 0 && ctx.input.take_key(Key::Escape) {
        actions::with(ctx, |s| s.selection.clear());
    } else if (state.search_open || !state.query.is_empty()) && ctx.input.take_key(Key::Escape) {
        state.query.clear();
        state.search_open = false;
    }
    if state.scanning_until > ctx.time {
        ctx.request_repaint();
    }
}

// ------------------------------------------------------------ header

fn header_row(state: &mut State, ui: &mut Ui, nav: &mut Nav, data: &mut Data) {
    let w = ui.available_width();
    let h = ui.ctx.theme.control_height;
    let row = ui.allocate(vec2(w, h + 4.0));
    let cy = row.center().y;
    ui.in_rect("files back", Rect::from_min_size(vec2(row.min.x, cy - h * 0.5), Vec2::splat(h)), |ui| {
        if ui.add(Button::icon_only(Icon::ChevronLeft).back_beat()).clicked() {
            nav.back();
        }
    });
    let at = Rect::from_min_size(vec2(row.max.x - h, cy - h * 0.5), Vec2::splat(h));
    let can_clear = !data.recents.is_empty();
    let mut pick = None;
    ui.in_rect("files more", at, |ui| {
        MenuButton::new("").icon(Icon::Ellipsis).menu_width(268.0).show(ui, |ui| {
            pick = menu::more_rows(
                ui,
                state.tab,
                state.sort_by_name,
                state.reverse,
                state.kind,
                can_clear,
                &state.folders,
            );
        });
    });
    match pick {
        Some(Pick::SortFlip) => state.sort_by_name = !state.sort_by_name,
        Some(Pick::ReverseFlip) => state.reverse = !state.reverse,
        Some(Pick::Kind(k)) => state.kind = k,
        Some(Pick::ClearRecent) => actions::with(ui.ctx, |s| s.ask_clear_recent()),
        Some(Pick::Refresh) => {
            state.scanning_until = ui.ctx.time + SCAN;
            ui.ctx.toast(Some(Icon::Search), "Looking for PDFs\u{2026}");
        }
        Some(Pick::AddFolder) => add_folder(state, ui.ctx),
        Some(Pick::AddFiles) => crate::host::pick_files(ui.ctx, "add-files", ADD_TYPES, true),
        Some(Pick::StopListing(f)) => {
            state.folders.retain(|g| *g != f);
            ui.ctx.toast(Some(Icon::Folder), format!("Stopped listing {f}"));
        }
        None => {}
    }
}

/// What a picker would grant: the next of the phone's folders.
fn add_folder(state: &mut State, ctx: &mut Context) {
    match model::FOLDERS.iter().find(|f| !state.folders.iter().any(|g| g == *f)) {
        Some(f) => {
            state.folders.push(f.to_string());
            state.scanning_until = ctx.time + SCAN;
            ctx.toast(Some(Icon::Folder), format!("Added {f}"));
        }
        None => ctx.toast(Some(Icon::Check), "Every folder is already listed"),
    }
}

/// The header while files are ticked: clear, the count, and what to do with
/// them.
fn selection_row(state: &mut State, ui: &mut Ui, nav: &mut Nav, data: &mut Data, n: usize) {
    let w = ui.available_width();
    let h = ui.ctx.theme.control_height;
    let gap = 8.0;
    let combine = n >= 2;
    let remove = state.tab == Tab::Recent;
    let mut items = vec![(Icon::Share, "Share")];
    if combine {
        items.push((Icon::Layers, "Combine files"));
    }
    if remove {
        items.push((Icon::Minus, "Remove from recent"));
    }
    let group_w = (h + 8.0) * items.len() as f32;
    let label = if n == 1 { "1 file selected".to_string() } else { format!("{n} files selected") };
    let x0 = h + gap + 2.0;
    let text_w = (w - x0 - group_w - gap - h - gap).max(60.0);
    let style = TextStyle::new(ui.ctx.theme.title_size).weight(Weight::Bold).wrap(text_w);
    let layout = ui.layout_text(&label, &style);
    let row = ui.allocate(vec2(w, layout.size.y.max(h + 4.0)));
    let cy = row.center().y;
    let dark = backdrop_dark(ui.ctx);
    let ink = if dark { Color::gray(0.97) } else { Color::gray(0.04) };
    shaded_text(ui, vec2(row.min.x + x0, cy - layout.size.y * 0.5), &layout, ink, dark);
    ui.in_rect(
        "files clear selection",
        Rect::from_min_size(vec2(row.min.x, cy - h * 0.5), Vec2::splat(h)),
        |ui| {
            if ui.add(Button::icon_only(Icon::Close)).clicked() {
                actions::with(ui.ctx, |s| s.selection.clear());
            }
        },
    );
    let trash = Rect::from_min_size(vec2(row.max.x - h, cy - h * 0.5), Vec2::splat(h));
    ui.in_rect("files delete selected", trash, |ui| {
        if ui.add(Button::icon_only(Icon::Trash).tinted(Color::RED)).clicked() {
            actions::with(ui.ctx, |s| s.ask_delete_selected());
        }
    });
    let at =
        Rect::from_min_size(vec2(trash.min.x - gap - group_w, cy - (h + 4.0) * 0.5), vec2(group_w, h + 4.0));
    let mut picked = None;
    ui.in_rect("files selection actions", at, |ui| {
        picked = ButtonGroup::new(&items).show(ui);
    });
    if let Some(i) = picked {
        let selected = actions::with(ui.ctx, |s| s.selection.clone());
        match items[i].1 {
            "Share" => crate::host::share_docs(ui.ctx, data, &selected),
            "Combine files" => {
                data.combine_files = selected.clone();
                nav.push(Route::ToolScreen(ToolKind::Merge));
            }
            _ => data.recents.retain(|r| !selected.contains(r)),
        }
        actions::with(ui.ctx, |s| s.selection.clear());
    }
}

/// The count of the rows, small above the big title.
fn title(ui: &mut Ui, count: usize) {
    ui.space(12.0);
    let eyebrow = if count == 1 { "1 file".to_string() } else { format!("{count} files") };
    ui.padded(vec2(6.0, 0.0), |ui| {
        let style = TextStyle::new(ui.ctx.theme.caption_size).weight(Weight::Semibold);
        text::on_wallpaper(ui, &eyebrow.to_uppercase(), style, 0.85);
    });
    ui.space(4.0);
    text::page_title(ui, "Files");
}

// ------------------------------------------------------------ search and tabs

/// The search button, which stretches into a bar over the tabs.
fn controls(state: &mut State, ui: &mut Ui) {
    ui.space(16.0);
    let w = ui.available_width();
    let h = ui.ctx.theme.control_height;
    let row = ui.allocate(vec2(w, h + 4.0));
    let gap = 10.0;
    let x = row.min.x + h + gap;
    let tabs_at = Rect::from_min_size(vec2(x, row.center().y - 17.0), vec2(row.max.x - x, 34.0));
    // The tabs give way to the bar while it is out.
    let shown = ui.ctx.animate_bool(ui.make_id("files tabs shown"), !state.search_open, Tuning::SNAP);
    let mut picked = state.tab.index();
    if shown > 0.01 {
        ui.in_rect("files tabs", tabs_at, |ui| {
            ui.opacity *= shown;
            let labels: Vec<&str> = Tab::ALL.iter().map(|t| t.label()).collect();
            ui.add_enabled(!state.search_open, |ui| {
                ui.add(Segmented::new(&mut picked, &labels).width(tabs_at.width()));
            });
        });
    }
    let bar = Rect::from_min_size(vec2(row.min.x, row.center().y - h * 0.5), vec2(w, h));
    ui.row_in_rect("files search", bar, |ui| {
        SearchButton::new(&mut state.query)
            .hint(crate::i18n::tr("home_search_your_files"))
            .width(w)
            .open(&mut state.search_open)
            .show(ui);
    });
    if picked != state.tab.index() {
        state.tab = Tab::at(picked);
        actions::with(ui.ctx, |s| s.selection.clear());
        if state.tab == Tab::Device {
            state.scanning_until = ui.ctx.time + SCAN * 0.6;
        }
    }
}

// ------------------------------------------------------------ content

fn content(
    state: &mut State,
    ui: &mut Ui,
    nav: &mut Nav,
    data: &mut Data,
    groups: &[model::Group],
    ticked: &[DocId],
) {
    let searching = !state.query.trim().is_empty();
    // What the file menu offers: Remove from recent on Recent and Starred.
    let recent = !searching && state.tab != Tab::Device;
    if groups.is_empty() {
        no_rows(state, ui, data, searching);
    }
    for g in groups {
        match &g.title {
            Some(title) => group_title(ui, title, g.docs.len(), searching),
            None => ui.space(12.0),
        }
        panel_rows::panel(ui, |ui, list| {
            for id in &g.docs {
                let Some(doc) = data.doc(*id).cloned() else { continue };
                rows::file_row(
                    ui,
                    list,
                    nav,
                    data,
                    &doc,
                    rows::Select { on: !ticked.is_empty(), chosen: ticked.contains(id) },
                    recent,
                );
            }
        });
    }
    if state.tab == Tab::Recent && !searching {
        more_places(state, ui);
    }
}

/// The title of a group, with how many rows it holds.
fn group_title(ui: &mut Ui, title: &str, count: usize, searching: bool) {
    let dark = backdrop_dark(ui.ctx);
    let ink = if dark { Color::gray(0.97) } else { Color::gray(0.04) };
    let size = ui.ctx.theme.title_size - 4.0;
    let name = ui.layout_text(title, &TextStyle::new(size).weight(Weight::Semibold));
    let number = ui.layout_text(&count.to_string(), &TextStyle::new(size + 2.0).weight(Weight::Bold));
    ui.space(20.0);
    let w = ui.available_width();
    let row = ui.allocate(vec2(w, number.size.y.max(name.size.y)));
    let base = row.max.y;
    shaded_text(ui, vec2(row.min.x + 8.0, base - name.size.y), &name, ink, dark);
    if !searching {
        shaded_text(
            ui,
            vec2(row.max.x - 8.0 - number.size.x, base - number.size.y),
            &number,
            ink.fade(0.45),
            dark,
        );
    }
    ui.space(8.0);
}

/// An empty tab, or a search that found nothing.
fn no_rows(state: &mut State, ui: &mut Ui, data: &Data, searching: bool) {
    let _ = data;
    let device = state.tab == Tab::Device;
    let scanning = device && state.scanning_until > ui.ctx.time;
    let hero = if searching {
        Hero {
            mark: Icon::Search.into(),
            title: "No results",
            body: "Check the spelling, or try a shorter name.",
            button: None,
            busy: false,
        }
    } else if state.kind != Kind::All {
        let (title, body) = match state.kind {
            Kind::Pdfs => ("No PDFs here", "No PDF files in this view yet."),
            Kind::Word => ("No Word documents here", "No Word documents in this view yet."),
            Kind::Slides => ("No presentations here", "No presentations in this view yet."),
            Kind::Sheets => ("No spreadsheets here", "No spreadsheets in this view yet."),
            Kind::Text => ("No text files here", "No plain text files in this view yet."),
            Kind::Pictures => ("No pictures here", "No pictures in this view yet."),
            Kind::MindMaps => ("No mind maps here", "No mind maps in this view yet."),
            Kind::All => ("Nothing here", ""),
        };
        Hero {
            mark: state.kind.mark(),
            title,
            body,
            button: Some("Show all types"),
            busy: false,
        }
    } else {
        match state.tab {
            Tab::Recent => Hero {
                mark: Icon::Folder.into(),
                title: "No recent files",
                body: "Files you open will appear here.",
                button: Some("Open file"),
                busy: false,
            },
            Tab::Starred => Hero {
                mark: Icon::Star.into(),
                title: "Nothing starred yet",
                body: "Star a file from its menu and it waits for you here.",
                button: None,
                busy: false,
            },
            Tab::Device if state.folders.is_empty() => Hero {
                mark: Glyph::Smartphone.into(),
                title: "Files on your device",
                body: "Choose folders to list PDFs from, such as Documents or a folder inside Download (Android doesn't let apps list the whole Download folder). Artefact sees only the folders you choose, and files you open from anywhere stay in Recent.",
                button: Some("Add a folder"),
                busy: false,
            },
            Tab::Device if scanning => Hero {
                mark: Icon::Search.into(),
                title: "Looking for PDFs\u{2026}",
                body: "",
                button: None,
                busy: true,
            },
            Tab::Device => Hero {
                mark: Glyph::Smartphone.into(),
                title: "No PDFs in your folders",
                body: "PDFs in the folders you added will appear here.",
                button: Some("Add a folder"),
                busy: false,
            },
        }
    };
    if empty::hero(ui, &hero) {
        if !searching && state.kind != Kind::All {
            state.kind = Kind::All;
        } else {
            match state.tab {
                Tab::Device => add_folder(state, ui.ctx),
                _ => crate::host::pick_documents(ui.ctx),
            }
        }
    }
}

/// "More places": the phone, the photos, and other folders.
fn more_places(state: &mut State, ui: &mut Ui) {
    let dark = backdrop_dark(ui.ctx);
    let ink = if dark { Color::gray(0.97) } else { Color::gray(0.04) };
    let size = ui.ctx.theme.title_size - 4.0;
    let name = ui.layout_text("More places", &TextStyle::new(size).weight(Weight::Semibold));
    ui.space(26.0);
    let w = ui.available_width();
    let row = ui.allocate(vec2(w, name.size.y));
    shaded_text(ui, row.min + vec2(8.0, 0.0), &name, ink, dark);
    ui.space(8.0);
    let places: [(&str, Mark, Color); 3] = [
        ("On this device", Glyph::Smartphone.into(), Color::BLUE),
        ("Photos", Icon::Photo.into(), Color::YELLOW),
        ("Look in other folders", Icon::Folder.into(), Color::TEAL),
    ];
    panel_rows::panel(ui, |ui, list| {
        for (i, (label, mark, tint)) in places.into_iter().enumerate() {
            if place_row(ui, list, i, label, mark, tint) {
                match i {
                    0 => {
                        state.tab = Tab::Device;
                        state.scanning_until = ui.ctx.time + SCAN * 0.6;
                    }
                    1 => ui.ctx.toast(Some(Icon::Photo), "The photo picker opens here"),
                    _ => crate::host::pick_documents(ui.ctx),
                }
            }
        }
    });
}

/// A row of "More places": a coloured tile, the label and a chevron.
fn place_row(ui: &mut Ui, list: &mut List, i: usize, label: &str, mark: Mark, tint: Color) -> bool {
    let inset = panel_rows::TEXT_AT;
    let r = list.custom(ui, 54.0, ("files place", i), inset);
    let held = ui.ctx.animate_bool(r.id.with("held"), r.held, Tuning::SNAP);
    let sink = flat_press(ui.ctx, &r);
    let (ink, faint, fill) = (ui.surface.text_color(), ui.surface.tertiary_color(), ui.surface.fill_color());
    let c = r.rect.center();
    let tile = Rect::from_center_size(
        vec2(r.rect.min.x + panel_rows::PAD + panel_rows::TILE * 0.5, c.y),
        Vec2::splat(panel_rows::TILE),
    );
    let name = ui.layout_text(label, &TextStyle::new(ui.ctx.theme.body_size));
    {
        let mut p = ui.painter();
        p.fill(r.rect.shrink2(vec2(6.0, 1.0)), 14.0, fill.fade(held));
        p.gradient(tile, 8.0, tint.lerp(Color::WHITE, 0.14), tint, vec2(0.0, 1.0));
        p.text(vec2(r.rect.min.x + inset, c.y - name.size.y * 0.5), &name, ink);
        p.icon(vec2(r.rect.max.x - panel_rows::PAD - 4.0, c.y), 14.0, Icon::ChevronRight, faint);
    }
    glyphs::draw(ui, tile.center(), 17.0, mark, Color::WHITE);
    let _ = sink;
    if let Some(n) = ui.access(r.id, rust_glass::accessibility::Role::Button, r.rect) {
        n.label(label);
    }
    if r.clicked {
        ui.ctx.haptic(Feel::Tap);
    }
    r.clicked
}

/// Keep copies (Settings) off: the copies of files lent by other apps that are
/// not in Recent, Starred or a folder are deleted, once a run, as the Kotlin
/// app does when it lists its files. They live in `picked/` of the app's files.
fn prune_copies(data: &mut Data) {
    use std::sync::atomic::{AtomicBool, Ordering};
    static DONE: AtomicBool = AtomicBool::new(false);
    if data.prefs.keep_copies || cfg!(test) || DONE.swap(true, Ordering::Relaxed) {
        return;
    }
    let Some(dir) = data.data_dir.as_ref().map(|d| d.join("picked")) else { return };
    let Ok(entries) = std::fs::read_dir(&dir) else { return };
    let mut kept: Vec<std::path::PathBuf> = Vec::new();
    for d in &data.documents {
        let wanted = d.starred || data.recents.contains(&d.id) || data.tool_doc == Some(d.id);
        if wanted && let Some(p) = data.backend.path(d.id) {
            kept.push(p);
        }
    }
    for f in data.folders.iter().flat_map(|f| f.files.iter()).filter(|f| !f.path.is_empty()) {
        kept.push(std::path::PathBuf::from(&f.path));
    }
    let mut removed = false;
    for e in entries.flatten() {
        let p = e.path();
        if p.is_file() && !kept.iter().any(|k| *k == p) {
            removed |= std::fs::remove_file(&p).is_ok();
        }
    }
    if removed {
        data.backend.rescan();
    }
}
