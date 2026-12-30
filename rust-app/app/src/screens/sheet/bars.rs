//! The bars over the grid: the top row (Back, the workbook's name, Find,
//! More), the Find row, the formula bar, the sheet tabs, and the dock of keys
//! with the Done button. All of it is rust-glass: glass capsules, buttons,
//! morph menus, a segmented control.

use rust_glass::accessibility::Role;
use rust_glass::input::ImeState;
use rust_glass::prelude::*;
use rust_glass::widgets::popup::{popup, tooltip};

use super::data::{Book, Command, DocState, Fetch};
use super::icons::{self, Glyph};
use super::{Act, Core, TOP_ROW};
use crate::kit::field::Field;
use crate::kit::fonts::Face;
use crate::kit::glyphs::{self, Glyph as Kit};
use crate::shell::Nav;

const MARGIN: f32 = 12.0;
const GAP: f32 = 8.0;
const FIND_H: f32 = 48.0;
const FORMULA_H: f32 = 48.0;
const TABS_H: f32 = 44.0;
const DOCK_H: f32 = 52.0;
const KEY: f32 = 40.0;

/// Where the bars are this frame.
pub(super) struct Bars {
    /// Where the grid begins: under the top row, Find and the formula bar.
    pub top: f32,
    /// Where it will begin once Find and the formula bar have come or gone.
    pub top_final: f32,
    pub find_p: f32,
    pub formula_p: f32,
    pub dock_top: f32,
    /// The top of what covers the bottom of the grid: the tabs, else the dock.
    pub covered_top: f32,
    pub tabs: bool,
}

/// The fills of the Fill menu: name, colour.
const FILLS: [(&str, Option<u32>); 5] = [
    (crate::i18n::tk("prefs_color_yellow"), Some(0xFFF2A8)),
    (crate::i18n::tk("prefs_color_green"), Some(0xC9F2D0)),
    (crate::i18n::tk("prefs_color_blue"), Some(0xCFE3FF)),
    (crate::i18n::tk("prefs_color_pink"), Some(0xFFD3E0)),
    (crate::i18n::tk("sheet_fill_none"), None),
];

/// A key of the dock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Key {
    Pdf,
    SaveAs,
    Print,
    Share,
    Undo,
    Redo,
    Bold,
    Italic,
    Fill,
    Left,
    Center,
    Right,
    Wrap,
    Percent,
    Comma,
    InsertRow,
    InsertColumn,
    Clear,
}

enum Face2 {
    Lib(Icon),
    Mine(Glyph),
    Kit(Kit),
}

impl Key {
    fn label(self) -> &'static str {
        match self {
            Key::Pdf => crate::i18n::tr("office_export_pdf"),
            Key::SaveAs => crate::i18n::tr("office_save_as"),
            Key::Print => crate::i18n::tr("home_print"),
            Key::Share => crate::i18n::tr("common_share"),
            Key::Undo => crate::i18n::tr("common_undo"),
            Key::Redo => crate::i18n::tr("common_redo"),
            Key::Bold => crate::i18n::tr("word_bold"),
            Key::Italic => crate::i18n::tr("word_italic"),
            Key::Fill => crate::i18n::tr("sheet_fill"),
            Key::Left => crate::i18n::tr("word_align_left"),
            Key::Center => crate::i18n::tr("word_align_center"),
            Key::Right => crate::i18n::tr("word_align_right"),
            Key::Wrap => crate::i18n::tr("sheet_wrap"),
            Key::Percent => crate::i18n::tr("sheet_percent"),
            Key::Comma => crate::i18n::tr("sheet_comma"),
            Key::InsertRow => crate::i18n::tr("sheet_insert_row"),
            Key::InsertColumn => crate::i18n::tr("sheet_insert_column"),
            Key::Clear => crate::i18n::tr("sheet_clear"),
        }
    }

    fn face(self) -> Face2 {
        match self {
            Key::Pdf => Face2::Mine(Glyph::File),
            Key::SaveAs => Face2::Mine(Glyph::SaveAs),
            Key::Print => Face2::Mine(Glyph::Printer),
            Key::Share => Face2::Lib(Icon::Share),
            Key::Undo => Face2::Kit(Kit::Undo),
            Key::Redo => Face2::Kit(Kit::Redo),
            Key::Bold => Face2::Kit(Kit::Bold),
            Key::Italic => Face2::Mine(Glyph::Italic),
            Key::Fill => Face2::Mine(Glyph::Bucket),
            Key::Left => Face2::Mine(Glyph::AlignLeft),
            Key::Center => Face2::Mine(Glyph::AlignCenter),
            Key::Right => Face2::Mine(Glyph::AlignRight),
            Key::Wrap => Face2::Mine(Glyph::Wrap),
            Key::Percent => Face2::Mine(Glyph::Percent),
            Key::Comma => Face2::Mine(Glyph::Hash),
            Key::InsertRow => Face2::Kit(Kit::RowsAdd),
            Key::InsertColumn => Face2::Mine(Glyph::ColumnsAdd),
            Key::Clear => Face2::Lib(Icon::Trash),
        }
    }

    fn act(self) -> Option<Act> {
        Some(match self {
            Key::Pdf => Act::Export("pdf".into()),
            Key::Print => Act::Print,
            Key::Share => Act::Share,
            Key::Undo => Act::Command(Command::Undo),
            Key::Redo => Act::Command(Command::Redo),
            Key::Bold => Act::Command(Command::Bold),
            Key::Italic => Act::Command(Command::Italic),
            Key::Left => Act::Command(Command::AlignLeft),
            Key::Center => Act::Command(Command::AlignCenter),
            Key::Right => Act::Command(Command::AlignRight),
            Key::Wrap => Act::Command(Command::WrapText),
            Key::Percent => Act::Command(Command::Percent),
            Key::Comma => Act::Command(Command::Comma),
            Key::InsertRow => Act::Command(Command::InsertRows),
            Key::InsertColumn => Act::Command(Command::InsertColumns),
            Key::Clear => Act::Command(Command::ClearContents),
            Key::SaveAs | Key::Fill => return None,
        })
    }
}

/// Runs `f` in a layer of its own among the floating bars.
fn on_bar<R>(ctx: &mut Context, name: &str, rect: Rect, f: impl FnOnce(&mut Ui) -> R) -> R {
    let id = Id::new(("sheet bar", name));
    let layer = ctx.layer(id, Order::Bar);
    let mut ui = Ui::new(ctx, layer, id, rect);
    f(&mut ui)
}

/// A capsule of glass that comes in with `presence`. Returns the surface for
/// what is drawn on it.
fn glass_bar(ui: &mut Ui, id: Id, rect: Rect, material: Material, presence: f32) -> Surface {
    // It takes the press, so a tap on it is not a tap on the grid below.
    ui.interact(id.with("block"), rect, Sense::Hover);
    let mut g = Glass::new(rect, Corner::Capsule, material);
    g.presence = presence;
    let a = ui.ctx.prepare_glass(id, &mut g, true);
    ui.painter().glass(&g);
    a.surface()
}

/// Glass of several round shapes that fuse where they meet, as the split
/// button's do: a drop that leaves a capsule, or goes back into it.
fn glass_group(ui: &mut Ui, id: Id, shapes: &[Rect], material: Material, presence: f32) -> Surface {
    for (i, r) in shapes.iter().enumerate() {
        ui.interact(id.with(("block", i)), *r, Sense::Hover);
    }
    let parts = shapes.iter().map(|r| GlassShape::new(*r, Corner::Capsule)).collect();
    let mut g = Glass::group(parts, material).fuse(18.0);
    g.presence = presence;
    let a = ui.ctx.prepare_glass(id, &mut g, true);
    ui.painter().glass(&g);
    a.surface()
}

/// Numbers as the formula bar says them: grouped, at most two decimals.
pub(super) fn say(n: f64) -> String {
    let s = format!("{:.2}", n.abs());
    let s = s.trim_end_matches('0').trim_end_matches('.');
    let (int, frac) = s.split_once('.').map_or((s, None), |(i, f)| (i, Some(f)));
    let mut out = String::new();
    for (i, ch) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    if let Some(f) = frac {
        out.push('.');
        out.push_str(f);
    }
    if n < 0.0 && out != "0" { format!("-{out}") } else { out }
}

impl Core {
    /// Where the bars are, with Find and the formula bar coming and going.
    pub(super) fn measure(&mut self, ctx: &mut Context, area: Rect) -> Bars {
        let find_p = ctx.animate_bool(Id::new("sheet find presence"), self.searching, Tuning::SNAP);
        let formula_p =
            ctx.animate_bool(Id::new("sheet formula presence"), self.grid.sel.is_some(), Tuning::SNAP);
        let top = area.min.y + 6.0 + TOP_ROW + 6.0 + find_p * (FIND_H + GAP) + formula_p * (FORMULA_H + GAP);
        let top_final = area.min.y
            + 6.0
            + TOP_ROW
            + 6.0
            + f32::from(self.searching) * (FIND_H + GAP)
            + f32::from(self.grid.sel.is_some()) * (FORMULA_H + GAP);
        let tabs = self.grid.visible().len() > 1;
        let dock_top = area.max.y - 8.0 - DOCK_H;
        let covered_top = if tabs { dock_top - GAP - TABS_H } else { dock_top };
        Bars { top, top_final, find_p, formula_p, dock_top, covered_top, tabs }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_bars(
        &mut self,
        ctx: &mut Context,
        area: Rect,
        nav: &mut Nav,
        book: &mut dyn Book,
        title: &str,
        bars: &Bars,
        st: &DocState,
    ) {
        let _ = (nav, book);
        let (left, right) = (area.min.x + MARGIN, area.max.x - MARGIN);
        let y = area.min.y + 6.0;
        self.top_row(ctx, left, right, y, title, st);
        if bars.find_p > 0.01 {
            let r = Rect::from_min_size(vec2(left, y + TOP_ROW + 6.0), vec2(right - left, FIND_H));
            self.find_row(ctx, r, bars.find_p);
        }
        if bars.formula_p > 0.01 {
            let at = y + TOP_ROW + 6.0 + bars.find_p * (FIND_H + GAP);
            let r = Rect::from_min_size(vec2(left, at), vec2(right - left, FORMULA_H));
            self.formula_bar(ctx, r, bars.formula_p);
        }
        if bars.tabs {
            let r = Rect::from_min_size(vec2(left, bars.covered_top), vec2(right - left, TABS_H));
            self.tabs(ctx, r);
        }
        self.dock(ctx, left, right, bars.dock_top, st);
    }

    // ------------------------------------------------------------ top row

    fn top_row(&mut self, ctx: &mut Context, left: f32, right: f32, y: f32, title: &str, st: &DocState) {
        let btn = ctx.theme.control_height;
        let cy = y + TOP_ROW * 0.5;
        let at = |x: f32| Rect::from_min_size(vec2(x, cy - btn * 0.5), Vec2::splat(btn));
        let back = at(left);
        let more = at(right - btn);
        let find = at(more.min.x - GAP - btn);
        let name = Rect {
            min: vec2(back.max.x + GAP, y),
            max: vec2((find.min.x - GAP).max(back.max.x + GAP + 60.0), y + TOP_ROW),
        };
        self.rects.back = back;
        self.rects.find = find;
        self.rects.more = more;
        let sheet = self.grid.info().map_or(String::new(), |i| i.name.clone());
        let mut asked = None;
        on_bar(ctx, "top", Rect { min: vec2(0.0, y), max: vec2(right + MARGIN, y + TOP_ROW) }, |ui| {
            ui.in_rect("back", back, |ui| {
                if ui.add(Button::icon_only(Icon::ChevronLeft).back_beat()).clicked() {
                    asked = Some(Act::Back);
                    // The page leaves on the next frame: ask for it now.
                    ui.ctx.request_repaint();
                    ui.ctx.request_relayout();
                }
            });
            name_capsule(ui, name, title, &sheet, st.dirty);
            ui.in_rect("find", find, |ui| {
                let button = if self.searching {
                    Button::icon_only(Icon::Close).tinted(ui.ctx.theme.accent.alpha(0.55))
                } else {
                    Button::icon_only(Icon::Search)
                };
                if ui.add(button).clicked() {
                    self.toggle_find(ui.ctx);
                }
            });
            ui.in_rect("more", more, |ui| {
                let mut chosen = None;
                let menu = MenuButton::new("").icon(Icon::Ellipsis).menu_width(250.0).show(ui, |ui| {
                    more_items(ui, &self.formats, &mut chosen);
                });
                if let Some(a) = chosen {
                    ui.ctx.set_popup(menu.id, false);
                    asked = Some(a);
                }
            });
        });
        if let Some(a) = asked {
            self.actions.push(a);
        }
    }

    pub(super) fn toggle_find(&mut self, ctx: &mut Context) {
        self.searching = !self.searching;
        if self.searching {
            self.find_focus = true;
        } else {
            self.query.clear();
            self.find_key = None;
            self.find_pending = false;
            self.find_done = false;
            self.grid.hits.clear();
            self.grid.hit = 0;
            ctx.set_focus(None);
        }
    }

    // ------------------------------------------------------------ find

    fn find_row(&mut self, ctx: &mut Context, rect: Rect, p: f32) {
        let hits = self.grid.hits.len();
        let none = !self.query.trim().is_empty() && self.find_done && hits == 0;
        let btn = ctx.theme.control_height;
        // The arrows come out of the capsule's end like drops.
        let arrows_p = ctx.animate_bool(Id::new("sheet find arrows"), hits > 1, Tuning::SNAP);
        let arrows = arrows_p * 2.0 * (btn + GAP);
        let field_rect = Rect { min: rect.min, max: vec2(rect.max.x - arrows, rect.max.y) };
        let slide = (1.0 - p) * -8.0;
        let mut asked = None;
        let accent = ctx.theme.accent;
        on_bar(ctx, "find", rect.expand(40.0), |ui| {
            ui.opacity *= p;
            let r = field_rect.translate(vec2(0.0, slide));
            let mut m = ui.ctx.theme.regular;
            if none {
                m = m.tinted(Color::RED.alpha(0.22));
            }
            let id = Id::new("sheet find capsule");
            let drop = |i: f32| {
                let c = vec2(rect.max.x - btn * (0.5 + i), r.center().y);
                Rect::from_center_size(c, Vec2::splat(btn))
            };
            let (up, down) = (drop(1.0).translate(vec2(-GAP, slide)), drop(0.0).translate(vec2(0.0, slide)));
            let mut shapes = vec![r];
            if arrows_p > 0.02 {
                shapes.extend([up, down]);
            }
            let s = glass_group(ui, id, &shapes, m, p);
            let ink = if none { Color::hex(0xFF5B4F) } else { s.text_color() };
            ui.painter().icon(
                vec2(r.min.x + 25.0, r.center().y),
                18.0,
                Icon::Search,
                if none { ink } else { s.secondary_color() },
            );
            // The field, then what it found.
            let status = if none {
                Some((crate::i18n::tr("sheet_not_found").to_string(), ink))
            } else if hits > 0 {
                Some((format!("{}/{}", self.grid.hit + 1, hits), s.secondary_color()))
            } else {
                None
            };
            let status_w = status
                .as_ref()
                .map_or(0.0, |(t, _)| ui.layout_text(t, &Face::Outfit(600).at(12.0)).size.x + 10.0);
            let clear_w = if self.query.is_empty() { 0.0 } else { 30.0 };
            let field = Rect {
                min: vec2(r.min.x + 42.0, r.min.y + 6.0),
                max: vec2(r.max.x - 10.0 - status_w - clear_w, r.max.y - 6.0),
            };
            let fid = ui.make_id("sheet find field");
            ui.in_rect("find field", field, |ui| {
                let out = Field::new(fid, &mut self.query)
                    .hint(crate::i18n::tr("viewer_find_in_document"))
                    .style(Face::Outfit(400).at(15.0))
                    .ink(ink)
                    .caret_color(if none { Color::hex(0xFF5B4F) } else { accent })
                    .focus(std::mem::take(&mut self.find_focus))
                    .caret_at_end(true)
                    .width(field.width())
                    .min_height(field.height())
                    .centered()
                    .show(ui);
                if out.enter {
                    // Enter looks now, or goes to the next hit; the keyboard goes away.
                    if hits > 0 {
                        asked = Some(Act::Hit((self.grid.hit + 1) % hits));
                    } else {
                        self.find_since = Some(f64::NEG_INFINITY);
                    }
                    ui.ctx.set_focus(None);
                }
            });
            if let Some((t, c)) = status {
                let l = ui.layout_text(&t, &Face::Outfit(600).at(12.0));
                let x = r.max.x - 10.0 - clear_w - l.size.x;
                ui.painter().text(vec2(x, r.center().y - l.size.y * 0.5), &l, c);
            }
            if clear_w > 0.0 {
                let c = Rect::from_center_size(vec2(r.max.x - 22.0, r.center().y), Vec2::splat(24.0));
                let cr = ui.interact(Id::new("sheet find clear"), c, Sense::Click);
                ui.painter().icon(
                    c.center(),
                    15.0,
                    Icon::Close,
                    if none { ink } else { s.secondary_color() },
                );
                if let Some(n) = ui.access(cr.id, Role::Button, c) {
                    n.label(crate::i18n::tr("common_clear"));
                }
                if cr.clicked {
                    self.query.clear();
                    self.find_key = None;
                    self.grid.hits.clear();
                    self.find_done = false;
                    ui.ctx.haptic(Feel::Tap);
                }
            }
            if arrows_p > 0.02 {
                for (i, (rect, icon, label)) in
                    [(up, Icon::ChevronUp, crate::i18n::tr("viewer_find_previous")), (down, Icon::ChevronDown, crate::i18n::tr("viewer_find_next"))]
                        .into_iter()
                        .enumerate()
                {
                    let id = ui.make_id(("sheet find arrow", i));
                    let r = ui.interact(id, rect, Sense::Click);
                    if let Some(n) = ui.access(id, Role::Button, rect) {
                        n.label(label);
                    }
                    let hot = ui.ctx.animate_bool(id.with("hot"), r.held || r.hovered, Tuning::SNAP);
                    ui.painter().fill(rect.shrink(3.0), Corner::Capsule, s.fill_color().fade(hot));
                    ui.painter().icon(rect.center(), 18.0, icon, s.text_color().fade(arrows_p));
                    if r.clicked && hits > 1 {
                        ui.ctx.haptic(Feel::Tap);
                        asked = Some(Act::Hit(if i == 0 {
                            (self.grid.hit + hits - 1) % hits
                        } else {
                            (self.grid.hit + 1) % hits
                        }));
                    }
                }
            }
        });
        if let Some(a) = asked {
            self.actions.push(a);
        }
    }

    // ------------------------------------------------------------ formula bar

    fn formula_bar(&mut self, ctx: &mut Context, rect: Rect, p: f32) {
        let Some(sel) = self.grid.sel else { return };
        let single = self.grid.single();
        let slide = (1.0 - p) * -8.0;
        let r = rect.translate(vec2(0.0, slide));
        self.rects.formula = r;
        let name = self.grid.name();
        let link = self
            .grid
            .slot(sel.active.0, sel.active.1)
            .and_then(|s| s.cell.link.clone())
            .filter(|_| single && !self.editing);
        let stats = self.stats.filter(|_| !single);
        let editing = self.editing;
        let accent = ctx.theme.accent;
        let mut asked = None;
        let mut start = false;
        let mut commit = false;
        on_bar(ctx, "formula", rect.expand(40.0), |ui| {
            ui.opacity *= p;
            let id = Id::new("sheet formula capsule");
            let material = ui.ctx.theme.regular;
            let s = glass_bar(ui, id, r, material, p);
            // The name box.
            let style = Face::Outfit(600).at(13.0);
            let l = ui.layout_text(&name, &style);
            let box_ = Rect::from_min_size(
                vec2(r.min.x + 6.0, r.min.y + 6.0),
                vec2((l.size.x + 22.0).max(44.0), r.height() - 12.0),
            );
            self.rects.name_box = box_;
            ui.painter().fill(box_, Corner::Capsule, accent.fade(0.22));
            ui.painter().text_centered(box_, &l, s.text_color(), 1.0);
            if let Some(n) = ui.access(id.with("name"), Role::Label, box_) {
                n.label(&name);
            }
            let mut x = box_.max.x + 8.0;
            let end = r.max.x - 8.0;
            if single {
                if let Some(link) = &link {
                    // Open link: a solid pill.
                    let t = ui.layout_text(crate::i18n::tr("sheet_open_link"), &Face::Outfit(500).at(13.0));
                    let w = t.size.x + 12.0 + 20.0 + 6.0;
                    let pill = Rect::from_min_size(vec2(end - w, r.center().y - 17.0), vec2(w, 34.0));
                    let pr = ui.interact(id.with("link"), pill, Sense::Click);
                    ui.painter().fill(pill, Corner::Capsule, accent);
                    ui.painter().icon(
                        vec2(pill.min.x + 18.0, pill.center().y),
                        15.0,
                        Icon::Link,
                        Color::WHITE,
                    );
                    ui.painter().text(
                        vec2(pill.min.x + 30.0, pill.center().y - t.size.y * 0.5),
                        &t,
                        Color::WHITE,
                    );
                    if pr.clicked {
                        asked = Some(Act::Link(link.clone()));
                    }
                    if let Some(n) = ui.access(pr.id, Role::Button, pill) {
                        n.label(crate::i18n::tr("sheet_open_link"));
                    }
                    let room = Rect { min: vec2(x, r.min.y), max: vec2(pill.min.x - 6.0, r.max.y) };
                    self.input_text(ui, room, false, &mut start);
                } else if editing {
                    // Typing: the field, then Done.
                    let done = Rect::from_center_size(vec2(end - 18.0, r.center().y), Vec2::splat(36.0));
                    let field =
                        Rect { min: vec2(x, r.min.y + 6.0), max: vec2(done.min.x - 4.0, r.max.y - 6.0) };
                    let fid = ui.make_id("sheet formula field");
                    let focus = std::mem::take(&mut self.focus);
                    if focus {
                        ui.ctx.input.ime_edit = Some(ImeState {
                            text: self.text.clone(),
                            selection: (self.text.len(), self.text.len()),
                            composing: None,
                        });
                    }
                    ui.in_rect("field", field, |ui| {
                        let out = Field::new(fid, &mut self.text)
                            .hint(crate::i18n::tr("sheet_tap_to_type"))
                            .style(Face::Outfit(400).at(15.0))
                            .focus(focus)
                            .caret_at_end(true)
                            .width(field.width())
                            .min_height(field.height())
                            .centered()
                            .show(ui);
                        if out.enter {
                            commit = true;
                        }
                    });
                    ui.in_rect("done", done, |ui| {
                        if ui.add(Button::icon_only(Icon::Check).small().prominent()).clicked() {
                            commit = true;
                        }
                    });
                } else {
                    let room = Rect { min: vec2(x, r.min.y), max: vec2(end, r.max.y) };
                    self.input_text(ui, room, true, &mut start);
                }
            } else {
                // A range: what it holds.
                x += 2.0;
                let words = match stats {
                    Some(s) if s.numbers > 0 => {
                        format!(
                            "Sum {} · Average {} · Count {}",
                            say(s.sum),
                            say(s.sum / f64::from(s.numbers)),
                            s.numbers
                        )
                    }
                    Some(s) => format!("Count {}", s.filled),
                    None => String::new(),
                };
                let room = (end - x).max(20.0);
                let l = ui.layout_text(&words, &Face::Outfit(500).at(13.0).truncate(room));
                ui.painter().text(vec2(x, r.center().y - l.size.y * 0.5), &l, s.secondary_color());
            }
        });
        if start {
            self.start_editing(ctx);
        }
        if commit {
            self.leave_text(ctx);
        }
        if let Some(a) = asked {
            self.actions.push(a);
        }
    }

    /// The cell's text in the formula bar when not typing: tap it to type.
    fn input_text(&mut self, ui: &mut Ui, room: Rect, tappable: bool, start: &mut bool) {
        let id = ui.make_id("sheet formula text");
        let ink = ui.surface.text_color();
        let empty = self.text.trim().is_empty();
        let words =
            if empty { crate::i18n::tr("sheet_tap_to_type").to_string() } else { self.text.replace('\n', " ") };
        let l = ui.layout_text(&words, &Face::Outfit(400).at(15.0).truncate((room.width() - 12.0).max(20.0)));
        if tappable {
            let r = ui.interact(id, room, Sense::Click);
            if r.clicked {
                *start = true;
            }
            if let Some(n) = ui.access(id, Role::Button, room) {
                n.label("Edit cell");
            }
        }
        let c = if empty { ui.surface.tertiary_color() } else { ink };
        ui.painter().text(vec2(room.min.x + 6.0, room.center().y - l.size.y * 0.5), &l, c);
    }

    // ------------------------------------------------------------ tabs

    fn tabs(&mut self, ctx: &mut Context, rect: Rect) {
        self.rects.tabs = rect;
        let visible: Vec<(usize, String, Option<u32>)> =
            self.grid.visible().into_iter().map(|(i, s)| (i, s.name.clone(), s.tab_color)).collect();
        let current = visible.iter().position(|(i, ..)| *i == self.grid.current).unwrap_or(0);
        let mut picked = None;
        let accent = ctx.theme.accent;
        if visible.len() <= 4 {
            let labels: Vec<&str> = visible.iter().map(|(_, n, _)| n.as_str()).collect();
            let color = visible.get(current).and_then(|v| v.2).map_or(accent, |c| Color::hex(c & 0xFF_FFFF));
            // The thumb takes the tab's colour, softened so the name reads on it.
            let color =
                if ctx.theme.dark { color.lerp(Color::BLACK, 0.4) } else { color.lerp(Color::WHITE, 0.62) };
            let mut idx = current;
            Panel::new("sheet tabs", rect).corner(Corner::Capsule).padding(5.0).show(ctx, |ui| {
                let w = ui.available_width();
                ui.add(Segmented::new(&mut idx, &labels).width(w).thumb_color(color));
            });
            if idx != current {
                picked = Some(visible[idx].0);
            }
        } else {
            let name = visible.get(current).map_or("", |v| v.1.as_str());
            let label = format!("{name}  {} of {}", current + 1, visible.len());
            let pill =
                Rect::from_min_size(vec2(rect.min.x, rect.min.y + 2.0), vec2(rect.width().min(260.0), 40.0));
            on_bar(ctx, "sheets", rect, |ui| {
                ui.in_rect("pill", pill, |ui| {
                    let mut chosen = None;
                    let menu = MenuButton::new(&label)
                        .icon(Icon::Layers)
                        .chevron()
                        .min_width(pill.width())
                        .max_label_width(pill.width() - 70.0)
                        .menu_width(pill.width())
                        .show(ui, |ui| {
                            for (i, n, _) in &visible {
                                if ui.add(MenuItem::new(n).checked(*i == self.grid.current)).clicked() {
                                    chosen = Some(*i);
                                }
                            }
                        });
                    if let Some(i) = chosen {
                        ui.ctx.set_popup(menu.id, false);
                        picked = Some(i);
                    }
                });
            });
        }
        if let Some(i) = picked
            && i != self.grid.current
        {
            self.leave_text(ctx);
            self.grid.show(i);
            self.stats = None;
            self.find_key = None;
            ctx.haptic(Feel::Tick);
        }
    }

    // ------------------------------------------------------------ dock

    fn dock(&mut self, ctx: &mut Context, left: f32, right: f32, top: f32, st: &DocState) {
        let chosen = self.grid.sel.is_some();
        if chosen != self.dock_chosen {
            self.dock_chosen = chosen;
            self.dock_since = ctx.time;
        }
        // The Done circle grows out of the dock's end.
        let done_p = ctx.animate_bool(Id::new("sheet done presence"), chosen, Tuning::SNAP);
        let done_w = DOCK_H + 10.0;
        let capsule = Rect { min: vec2(left, top), max: vec2(right - done_p * done_w, top + DOCK_H) };
        self.rects.dock = capsule;
        let keys: Vec<(Key, bool)> = if chosen {
            vec![
                (Key::Undo, st.can_undo),
                (Key::Redo, st.can_redo),
                (Key::Bold, true),
                (Key::Italic, true),
                (Key::Fill, true),
                (Key::Left, true),
                (Key::Center, true),
                (Key::Right, true),
                (Key::Wrap, true),
                (Key::Percent, true),
                (Key::Comma, true),
                (Key::InsertRow, true),
                (Key::InsertColumn, true),
                (Key::Clear, true),
            ]
        } else {
            vec![
                (Key::Pdf, true),
                (Key::SaveAs, true),
                (Key::Print, true),
                (Key::Share, true),
                (Key::Undo, st.can_undo),
                (Key::Redo, st.can_redo),
            ]
        };
        // The keys of a new set come in as the old ones are gone.
        let arrive = ((ctx.time - self.dock_since) / 0.14).clamp(0.0, 1.0) as f32;
        if arrive < 1.0 {
            ctx.request_repaint();
        }
        let mut asked = None;
        let mut menu_at: Option<(Key, Rect)> = None;
        let circle =
            Rect::from_center_size(vec2(right - DOCK_H * 0.5, top + DOCK_H * 0.5), Vec2::splat(DOCK_H));
        let mut done = false;
        let accent = ctx.theme.accent;
        on_bar(
            ctx,
            "dock",
            Rect { min: vec2(left, top), max: vec2(right, top + DOCK_H) }.expand(24.0),
            |ui| {
                let material = ui.ctx.theme.regular;
                // The Done circle comes out of the dock's end like a drop, and goes back in.
                let mut shapes = vec![capsule];
                if done_p > 0.02 {
                    shapes.push(circle);
                }
                ui.surface = glass_group(ui, Id::new("sheet dock glass"), &shapes, material, 1.0);
                ui.in_rect("keys", capsule.shrink2(vec2(6.0, 6.0)), |ui| {
                    ui.opacity *= arrive;
                    let h = ui.available_height();
                    ScrollArea::horizontal()
                        .id(if chosen { "sheet dock keys chosen" } else { "sheet dock keys idle" })
                        .height(h)
                        .fade_sides(14.0, 14.0)
                        .hide_bars()
                        .show(ui, |ui| {
                            ui.spacing = 0.0;
                            for (key, enabled) in &keys {
                                let rect = ui.allocate(vec2(KEY, h));
                                let k = Rect::from_center_size(rect.center(), Vec2::splat(KEY));
                                if let Some(a) = dock_key(ui, *key, k, *enabled) {
                                    match a {
                                        Pressed::Act(a) => asked = Some(a),
                                        Pressed::Menu => menu_at = Some((*key, k)),
                                    }
                                }
                            }
                        });
                });
                if done_p > 0.02 {
                    let id = ui.make_id("sheet done");
                    let r = ui.interact(id, circle, Sense::Click);
                    if let Some(n) = ui.access(id, Role::Button, circle) {
                        n.label(crate::i18n::tr("common_done"));
                    }
                    let tint = accent.lerp(Color::WHITE, if r.held { 0.18 } else { 0.0 });
                    let bubble = circle.shrink(4.0);
                    ui.painter().fill(bubble, Corner::Capsule, tint.fade(done_p));
                    ui.painter().icon(bubble.center(), 20.0, Icon::Check, Color::WHITE.fade(done_p));
                    done = r.clicked;
                }
            },
        );
        self.rects.done = if done_p > 0.02 { circle } else { Rect::default() };
        if done {
            self.leave_text(ctx);
            self.grid.sel = None;
            self.stats = None;
            ctx.haptic(Feel::Tap);
        }
        if let Some(a) = asked {
            // What was typed is written before the key does its work.
            self.leave_text(ctx);
            self.actions.push(a);
        }
        // Menus of the keys, morphing out of them.
        let save_id = Id::new("sheet save as menu");
        let fill_id = Id::new("sheet fill menu");
        if let Some((key, rect)) = menu_at {
            let id = if key == Key::SaveAs { save_id } else { fill_id };
            if key == Key::SaveAs {
                self.save_anchor = rect;
            } else {
                self.fill_anchor = rect;
            }
            ctx.set_popup(id, true);
            ctx.haptic(Feel::Rise);
        }
        let formats = self.formats.clone();
        let mut chosen_act = None;
        let a = if self.save_anchor.is_positive() { self.save_anchor } else { capsule };
        popup(ctx, save_id, a, 250.0, |ui| {
            more_items(ui, &formats, &mut chosen_act);
        });
        if chosen_act.is_some() {
            ctx.set_popup(save_id, false);
        }
        let a = if self.fill_anchor.is_positive() { self.fill_anchor } else { capsule };
        let mut fill = None;
        popup(ctx, fill_id, a, 252.0, |ui| {
            fill = fill_swatches(ui);
        });
        if let Some(f) = fill {
            ctx.set_popup(fill_id, false);
            chosen_act = Some(Act::Command(Command::FillColor(f)));
        }
        if let Some(a) = chosen_act {
            self.actions.push(a);
        }
    }
}

enum Pressed {
    Act(Act),
    Menu,
}

/// The workbook's name on a capsule of glass: the file, and under it the
/// sheet, with whether it was edited.
fn name_capsule(ui: &mut Ui, rect: Rect, title: &str, sheet: &str, dirty: bool) {
    let id = ui.make_id("sheet name capsule");
    let material = ui.ctx.theme.regular;
    let s = glass_bar(ui, id, rect, material, 1.0);
    let room = (rect.width() - 32.0).max(20.0);
    let words = if title.trim().is_empty() { "Workbook" } else { title.trim() };
    let top = ui.layout_text(words, &Face::Outfit(600).at(14.5).truncate(room));
    let under = if dirty { format!("{sheet} · edited") } else { sheet.to_string() };
    let bottom = ui.layout_text(&under, &Face::Outfit(400).at(11.5).truncate(room));
    let y = rect.center().y - (top.size.y + bottom.size.y) * 0.5;
    let x = rect.min.x + 16.0;
    let mut p = ui.painter();
    p.text(vec2(x, y), &top, s.text_color());
    p.text(vec2(x, y + top.size.y), &bottom, s.secondary_color());
    if let Some(n) = ui.access(id, Role::Label, rect) {
        n.label(words);
    }
}

/// One key of the dock: a glyph on a round highlight that shows under a
/// finger or the pointer. A key with nothing to do is faint and ignores taps.
fn dock_key(ui: &mut Ui, key: Key, rect: Rect, enabled: bool) -> Option<Pressed> {
    let id = ui.make_id(("sheet key", key as u32));
    let r = ui.interact(id, rect, Sense::Click);
    ui.ctx.focusable(id);
    if let Some(n) = ui.access(id, Role::Button, rect) {
        n.label(key.label());
    }
    let hot = ui.ctx.animate_bool(id.with("hot"), enabled && (r.held || r.hovered), Tuning::SNAP);
    let ink = ui.surface.text_color().fade(if enabled { 1.0 } else { 0.35 });
    let fill = ui.surface.fill_color();
    ui.painter().fill(rect.shrink(2.0), Corner::Capsule, fill.fade(hot * if r.held { 1.0 } else { 0.7 }));
    let c = rect.center();
    match key.face() {
        Face2::Lib(i) => ui.painter().icon(c, 21.0, i, ink),
        Face2::Mine(g) => icons::draw(ui, c, 21.0, g, ink),
        Face2::Kit(g) => glyphs::draw(ui, c, 21.0, g, ink),
    }
    if r.hovered && !ui.ctx.input.touch {
        tooltip(ui.ctx, id, rect, key.label());
    }
    if r.clicked && enabled {
        ui.ctx.haptic(Feel::Tap);
        return Some(match key.act() {
            Some(a) => Pressed::Act(a),
            None => Pressed::Menu,
        });
    }
    None
}

/// The rows of the More menu: PDF, a copy in each other format, Print, Share.
fn more_items(ui: &mut Ui, formats: &[String], out: &mut Option<Act>) {
    if ui.add(MenuItem::new(crate::i18n::tr("office_export_pdf")).icon(Icon::Download)).clicked() {
        *out = Some(Act::Export("pdf".into()));
    }
    for f in formats.iter().filter(|f| f.as_str() != "pdf") {
        let label = format!("Save as {}", f.to_uppercase());
        if ui.add(MenuItem::new(&label).icon(Icon::Copy)).clicked() {
            *out = Some(Act::Export(f.clone()));
        }
    }
    if ui.add(MenuItem::new(crate::i18n::tr("home_print")).icon(Icon::Window)).clicked() {
        *out = Some(Act::Print);
    }
    if ui.add(MenuItem::new(crate::i18n::tr("common_share")).icon(Icon::Share)).clicked() {
        *out = Some(Act::Share);
    }
}

/// The fills as a row of round swatches. Returns the one tapped: `Some(None)`
/// is no fill.
fn fill_swatches(ui: &mut Ui) -> Option<Option<u32>> {
    let mut out = None;
    let w = ui.available_width();
    let row = ui.allocate(vec2(w, 44.0));
    let n = FILLS.len() as f32;
    let size = 34.0;
    let gap = ((row.width() - 24.0 - size * n) / (n - 1.0)).max(4.0);
    let ink = ui.surface.text_color();
    for (i, (name, color)) in FILLS.iter().enumerate() {
        let c = vec2(row.min.x + 12.0 + size * 0.5 + (size + gap) * i as f32, row.center().y);
        let rect = Rect::from_center_size(c, Vec2::splat(size));
        let id = ui.make_id(("sheet fill", i));
        let r = ui.interact(id, rect, Sense::Click);
        if let Some(node) = ui.access(id, Role::Button, rect) {
            node.label(crate::i18n::tt(name));
        }
        let grow = ui.ctx.animate_bool(id.with("hot"), r.hovered || r.held, Tuning::SNAP);
        let shown = rect.expand(1.5 * grow);
        match color {
            Some(hex) => {
                ui.painter().fill(shown, Corner::Capsule, Color::hex(*hex));
                ui.painter().stroke(shown, Corner::Capsule, 1.0, ink.fade(0.18));
            }
            None => {
                ui.painter().stroke(shown, Corner::Capsule, 1.5, ink.fade(0.4));
                let d = size * 0.3;
                ui.painter().line(c + vec2(-d, d), c + vec2(d, -d), 1.6, Color::RED.fade(0.85));
            }
        }
        if r.clicked {
            ui.ctx.haptic(Feel::Tap);
            out = Some(*color);
        }
    }
    out
}

impl Core {
    /// Gives the keyboard back to the grid: typing in the formula bar ends and
    /// is written, Find loses the keyboard.
    pub(super) fn leave_text(&mut self, ctx: &mut Context) {
        if self.editing {
            self.end_typing(ctx, true);
        }
        ctx.set_focus(None);
    }

    pub(super) fn apply_fetch(&mut self, f: Fetch<String>, key: (usize, u32, u32, u32)) {
        match f {
            Fetch::Ready(t) => {
                self.text = t;
                self.text_for = Some(key);
            }
            Fetch::Failed(_) => {
                self.text.clear();
                self.text_for = Some(key);
            }
            Fetch::Pending => {}
        }
    }
}
