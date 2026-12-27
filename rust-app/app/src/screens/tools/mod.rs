//! Tools: every tool as a tile in its own tone in a two column bento of uneven
//! heights, under a title and the chips that filter them. A tile opens its
//! tool: most of the tools start on a file, which a picker would return; the
//! mock takes the newest PDF.

#[cfg(test)]
mod captures;
mod catalog;
mod tile;

use rust_glass::motion::tween;
use rust_glass::prelude::*;
use rust_glass::widgets::press::flat_press;
use rust_glass::widgets::scroll::set_scroll_offset;

use crate::i18n::tt;
use crate::kit::fonts::Face;
use crate::kit::{text, tone};
use crate::mock::{Data, DocId, DocKind, PhotoId};
use crate::shell::{Nav, Route, ToolKind};
use catalog::{Filter, Go, Tool};

/// Space at both sides of the page.
const MARGIN: f32 = 16.0;
/// Space between tiles, across and down.
const GAP: f32 = 12.0;
/// Room under the last tile.
const FOOT: f32 = 40.0;
/// The narrowest a tile column gets, and the widest the page grows.
const MIN_COLUMN: f32 = 170.0;
const CONTENT_MAX: f32 = 1100.0;
/// The widest the Clean list of rows gets.
const CLEAN_MAX: f32 = 640.0;
/// How far the tiles dissolve into the top and the foot of the page. The back
/// button sits this far under the status bar, as in the Kotlin app.
const FADE_TOP: f32 = 16.0;
const FADE_FOOT: f32 = 28.0;

pub struct State {
    pub filter: Filter,
    /// The tiles rise in from here.
    intro_start: f64,
    /// The tool waiting for the file the picker is choosing.
    pending: Option<&'static str>,
}

impl Default for State {
    fn default() -> Self {
        Self { filter: Filter::All, intro_start: f64::NEG_INFINITY, pending: None }
    }
}

impl State {
    /// Starts the rise in of the tiles at `time` (for captures).
    pub fn intro_start_now(&mut self, time: f64) {
        self.intro_start = time;
    }
}

pub fn show(state: &mut State, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data) {
    // The picker answered: the tool opens on the file chosen.
    if let Some(key) = state.pending
        && let Some(files) = crate::host::take_files("tool")
    {
        state.pending = None;
        if key == "photo" {
            // Edit photo: the picture opens in the editor as a copy of its own, and the
            // edited one also goes to Downloads (Kotlin `pickPhotoToEdit`).
            if let Some(path) = files.first() {
                let name = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                match crate::screens::photo_editor::open_file(data, path, &name) {
                    Some(id) => nav.push(Route::PhotoEditor(id)),
                    None => ctx.toast(Some(Icon::Warning), crate::i18n::tr("common_file_unreadable")),
                }
            }
        } else if key == "combine" {
            let ids: Vec<DocId> = files.iter().filter_map(|p| data.backend.add_path(p).ok()).collect();
            if !ids.is_empty() {
                data.backend.rescan();
                data.combine_files = ids;
                if let Some(tool) = catalog::TOOLS.iter().find(|t| t.key == key) {
                    open(tool, nav, data);
                }
            }
        } else if let Some(path) = files.first()
            && let Ok(id) = data.backend.add_path(path)
        {
            data.backend.rescan();
            data.tool_doc = Some(id);
            if let Some(tool) = catalog::TOOLS.iter().find(|t| t.key == key) {
                open(tool, nav, data);
            }
        }
    }
    if state.intro_start == f64::NEG_INFINITY {
        state.intro_start = ctx.time;
    }
    // The page runs from under the status bar to the foot of the screen, so
    // the tiles scroll under both and dissolve into them.
    let page = Rect { min: area.min, max: vec2(area.max.x, ctx.screen.max.y) };
    let bottom = ctx.screen.max.y - area.max.y;
    let mut back = false;
    region(ctx, "tools", page, |ui| {
        let scroll = ScrollArea::new().id("tools").hide_bars();
        scroll.fade(FADE_TOP, FADE_FOOT + bottom).insets(FADE_TOP, FOOT + bottom).show(ui, |ui| {
            ui.spacing = 0.0;
            let clean = data.prefs.clean;
            ui.padded(vec2(MARGIN, 0.0), |ui| back = header(ui, clean));
            chips(state, ui);
            if clean {
                ui.padded(vec2(MARGIN, 0.0), |ui| clean_list(state, ui, nav, data));
            } else {
                ui.padded(vec2(MARGIN, 0.0), |ui| bento(state, ui, nav, data));
            }
        });
    });
    if back {
        nav.back();
    }
}

/// The back button and the big title, spaced as the Kotlin app's `ScreenHeader`
/// and in the face it sets the title in. Returns `true` on the beat after Back
/// was tapped.
fn header(ui: &mut Ui, clean: bool) -> bool {
    // Kotlin's back button is 40 across.
    let usual = std::mem::replace(&mut ui.ctx.theme.control_height, 40.0);
    let back = ui.add(Button::icon_only(Icon::ChevronLeft).back_beat()).clicked();
    ui.ctx.theme.control_height = usual;
    ui.space(18.0);
    ui.padded(vec2(6.0, 0.0), |ui| {
        // Clean appearance sets it in the interface's own face (`ClearType.Display`).
        let face = if clean {
            Face::Outfit(600).at(42.0).line_height(46.0 / 42.0)
        } else {
            Face::FrauncesTools.at(44.0).line_height(55.0 / 44.0)
        };
        text::hero_on_wallpaper(ui, "Tools", face);
    });
    if back {
        ui.ctx.request_repaint();
        ui.ctx.request_relayout();
    }
    back
}

/// The category chips, in a row that scrolls sideways under a fade.
fn chips(state: &mut State, ui: &mut Ui) {
    // With the row's own room, 16 from the title to the chips.
    ui.space(6.0);
    let mut picked = None;
    ScrollArea::horizontal()
        .id("tools chips")
        .height(crate::kit::chips::ROW)
        .fade_sides(28.0, 28.0)
        .hide_bars()
        .show(ui, |ui| {
            ui.spacing = 8.0;
            ui.space(MARGIN + 4.0);
            let mut row = crate::kit::chips::Row::new(ui, "tools");
            for f in Filter::ALL {
                let id = ui.make_id(("tools chip", f as u32));
                if row.add(ui, id, f.label(), f == state.filter, false).clicked() {
                    picked = Some(f);
                }
            }
            row.finish(ui);
            ui.space(MARGIN);
        });
    if let Some(f) = picked
        && f != state.filter
    {
        state.filter = f;
        state.intro_start = ui.ctx.time;
        ui.ctx.haptic(Feel::Tick);
        set_scroll_offset(ui, "tools", Vec2::ZERO);
    }
}

/// How many columns fit in `width`: two on a phone, more on a tablet or a
/// wide window, so a tile is about as wide everywhere.
fn columns(width: f32) -> usize {
    (((width + GAP) / (MIN_COLUMN + GAP)).floor() as usize).clamp(2, 6)
}

fn column_width(width: f32, n: usize) -> f32 {
    ((width - GAP * (n as f32 - 1.0)) / n as f32).floor()
}

/// Where each tile goes: tool `i` of the shown list is in column `i % n`, as
/// tall as the rhythm says. Returns the rectangles and the height of the
/// taller column.
fn masonry(count: usize, width: f32) -> (Vec<Rect>, f32) {
    let n = columns(width);
    let col_w = column_width(width, n);
    let mut col_y = vec![0.0f32; n];
    let mut slots = Vec::with_capacity(count);
    for i in 0..count {
        let col = i % n;
        let h = tile::RHYTHM[(i / n + col * 3) % tile::RHYTHM.len()];
        slots.push(Rect::from_min_size(vec2(col as f32 * (col_w + GAP), col_y[col]), vec2(col_w, h)));
        col_y[col] += h + GAP;
    }
    let total = col_y.iter().cloned().fold(0.0, f32::max) - if count == 0 { 0.0 } else { GAP };
    (slots, total.max(0.0))
}

fn bento(state: &mut State, ui: &mut Ui, nav: &mut Nav, data: &mut Data) {
    ui.space(6.0);
    let avail = ui.available_width();
    let width = avail.min(CONTENT_MAX);
    let tools = catalog::shown(state.filter);
    let (slots, total) = masonry(tools.len(), width);
    let mut area = ui.allocate(vec2(avail, total + 6.0));
    area.min.x += (avail - width) * 0.5;
    // One size for every name, whatever the chip: from the whole catalog.
    let col_w = column_width(width, columns(width));
    let name_size = tile::name_size(ui, col_w);
    let now = ui.ctx.time;
    let curve = ui.ctx.theme.motion_curve;
    let multiplier = ui.ctx.theme.motion_duration;
    for (i, tool) in tools.iter().enumerate() {
        let slot = slots[i].translate(area.min);
        // The rise in of the tiles, each a little after the one before.
        let delay = 0.035 * i.min(8) as f64;
        let p = tween((now - state.intro_start - delay) as f32, 0.52, multiplier, &curve);
        if p < 0.999 {
            ui.ctx.request_repaint();
        }
        let rise = vec2(0.0, (1.0 - p) * 28.0);
        let id = ui.make_id(("tool tile hit", tool.key));
        let hit = ui.interact(id, slot.translate(rise), Sense::Click);
        ui.ctx.focusable(id);
        if let Some(n) = ui.access(id, rust_glass::accessibility::Role::Button, slot) {
            n.label(format!("{}. {}", tt(tool.label), tt(tool.about)));
        }
        let sink = flat_press(ui.ctx, &hit);
        let shown = slot.translate(rise).scale_from_center(sink, sink);
        let old = ui.opacity;
        ui.opacity = old * p;
        tile::draw(ui, tool, shown, name_size);
        ui.focus_ring(id, shown, tile::RADIUS);
        ui.opacity = old;
        if hit.clicked {
            tapped(state, ui, tool, nav, data);
        }
    }
}

/// What a tap on a tile does: the picker first for the tools that start on a
/// file, as in the Kotlin app.
fn tapped(state: &mut State, ui: &mut Ui, tool: &'static Tool, nav: &mut Nav, data: &mut Data) {
    ui.ctx.haptic(Feel::Tap);
    if tool.key == "combine" && !cfg!(test) {
        state.pending = Some(tool.key);
        crate::host::pick_files(ui.ctx, "tool", super::tool_screens::combine::COMBINE_TYPES, true);
    } else if tool.key == "photo" && !cfg!(test) {
        state.pending = Some(tool.key);
        crate::host::pick_files(ui.ctx, "tool", &["image/*"], false);
    } else if needs_file(tool) && !cfg!(test) {
        state.pending = Some(tool.key);
        crate::host::pick_files(ui.ctx, "tool", &["application/pdf"], false);
    } else {
        open(tool, nav, data);
    }
}

/// Clean appearance: the tools as plain solid rows with their icon, name and
/// what they do, a column in the middle of a wide screen.
fn clean_list(state: &mut State, ui: &mut Ui, nav: &mut Nav, data: &mut Data) {
    ui.space(6.0);
    let avail = ui.available_width();
    let width = avail.min(CLEAN_MAX);
    let dark = ui.ctx.theme.dark;
    let (ink, soft, paper) = (tone::ink(dark), tone::ink_soft(dark), tone::paper(dark));
    let accent = tone::Tone::Paper.card(dark).accent;
    // Kotlin's BodyStrong and Body: 15 on lines of 22.
    let body = TextStyle::new(15.0).line_height(22.0 / 15.0);
    // The text starts after the padding, the glyph and the gap to it.
    const TEXT_AT: f32 = 16.0 + 22.0 + 14.0;
    for tool in catalog::shown(state.filter) {
        let room = width - TEXT_AT - 16.0;
        let name = ui.layout_text(tt(tool.label), &body.clone().weight(Weight::Semibold).wrap(room));
        let about = ui.layout_text(tt(tool.about), &body.clone().wrap(room));
        let h = 16.0 + name.size.y + about.size.y + 16.0;
        let mut row = ui.allocate(vec2(avail, h + 6.0));
        row.min.x += (avail - width) * 0.5;
        row.max.x = row.min.x + width;
        let row = Rect { min: row.min + vec2(0.0, 3.0), max: row.max - vec2(0.0, 3.0) };
        let id = ui.make_id(("clean tool", tool.key));
        let hit = ui.interact(id, row, Sense::Click);
        ui.ctx.focusable(id);
        if let Some(n) = ui.access(id, rust_glass::accessibility::Role::Button, row) {
            n.label(format!("{}. {}", tt(tool.label), tt(tool.about)));
        }
        let sink = flat_press(ui.ctx, &hit);
        let shown = row.scale_from_center(sink, sink);
        ui.painter().fill(shown, 16.0, paper);
        crate::kit::tool_icons::draw(ui, vec2(shown.min.x + 16.0 + 11.0, shown.center().y), 22.0, tool.glyph, accent);
        let x = shown.min.x + TEXT_AT;
        let top = shown.center().y - (name.size.y + about.size.y) * 0.5;
        {
            let mut p = ui.painter();
            p.text(vec2(x, top), &name, ink);
            p.text(vec2(x, top + name.size.y), &about, soft);
        }
        ui.focus_ring(id, shown, 16.0);
        if hit.clicked {
            tapped(state, ui, tool, nav, data);
        }
    }
}

/// Whether a tool works on one PDF, which the picker chooses.
fn needs_file(tool: &Tool) -> bool {
    match tool.go {
        Go::Screen(k) => !matches!(
            k,
            ToolKind::Scan
                | ToolKind::Qr
                | ToolKind::Merge
                | ToolKind::Create
                | ToolKind::ImagesToPdf
                | ToolKind::TextToPdf
        ),
        Go::Photo => false,
        _ => true,
    }
}

/// The newest PDF: what a file picker would have returned.
fn picked_pdf(data: &Data) -> Option<DocId> {
    if let Some(id) = data.tool_doc {
        return Some(id);
    }
    data.recent_docs().into_iter().find(|d| d.kind == DocKind::Pdf).map(|d| d.id)
}

/// What a tap on `tool` opens.
fn open(tool: &Tool, nav: &mut Nav, data: &mut Data) {
    match tool.go {
        Go::Screen(kind) => nav.push(Route::ToolScreen(kind)),
        Go::ViewerWith(t) => {
            if let Some(id) = picked_pdf(data) {
                data.tool_doc = None;
                data.start_tool = Some(t);
                crate::launch::open_doc(nav, data, id);
            }
        }
        Go::ReadAloud => {
            data.read_aloud_doc = picked_pdf(data);
            data.tool_doc = None;
            nav.push(Route::ToolScreen(ToolKind::ReadAloud));
        }
        Go::Pages => {
            if let Some(id) = picked_pdf(data) {
                data.tool_doc = None;
                nav.push(Route::Pages(id));
            }
        }
        Go::Photo => nav.push(Route::PhotoEditor(data.photos.first().map_or(PhotoId(1), |p| p.id))),
    }
}

#[cfg(test)]
mod routing {
    use super::*;

    #[test]
    fn read_aloud_hands_over_the_newest_pdf() {
        let mut data = Data::default();
        let tool = catalog::TOOLS.iter().find(|t| t.key == "read").unwrap();
        let mut nav = Nav::new(Route::Tools);
        open(tool, &mut nav, &mut data);
        assert_eq!(nav.current(), Route::ToolScreen(ToolKind::ReadAloud));
        assert_eq!(data.read_aloud_doc, picked_pdf(&data));
        assert!(data.read_aloud_doc.is_some());
    }

    use crate::soft::Soft;

    fn tap_label(s: &mut Soft, label: &str) {
        let r = s.ctx.access_nodes().iter().find(|n| n.label.starts_with(label)).map(|n| n.rect);
        let r = r.unwrap_or_else(|| panic!("no {label} on screen"));
        s.click(r.center());
        s.wait(30);
    }

    #[test]
    fn the_catalog_has_every_kotlin_tool_with_codes_third() {
        let keys: Vec<&str> = catalog::TOOLS.iter().map(|t| t.key).collect();
        assert_eq!(keys.len(), 15);
        assert_eq!(&keys[..4], ["edit", "sign", "codes", "scan"]);
    }

    #[test]
    fn the_codes_tile_opens_the_codes_screen_on_a_wide_window() {
        let mut s = Soft::open_sized(Route::Tools, vec2(1100.0, 800.0));
        s.wait(40);
        tap_label(&mut s, "QR Toolkit");
        assert_eq!(s.route(), Route::ToolScreen(ToolKind::Qr));
    }

    #[test]
    fn clean_appearance_lists_the_tools_as_rows() {
        let mut s = Soft::open_sized(Route::Tools, vec2(900.0, 800.0));
        s.app.data.prefs.clean = true;
        s.wait(40);
        tap_label(&mut s, "QR Toolkit");
        assert_eq!(s.route(), Route::ToolScreen(ToolKind::Qr));
    }

    #[test]
    fn the_edit_tile_asks_the_viewer_to_start_editing() {
        let mut data = Data::default();
        let tool = catalog::TOOLS.iter().find(|t| t.key == "edit").unwrap();
        let mut nav = Nav::new(Route::Tools);
        open(tool, &mut nav, &mut data);
        assert_eq!(data.start_tool, Some(crate::screens::viewer::quick::QuickTool::Edit));
    }
}
