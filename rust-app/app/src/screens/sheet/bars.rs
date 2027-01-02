//! The bars over the grid, after Numbers on iPhone, on the viewers' shared
//! shell (`kit::doc_shell`).
//!
//! Reading view: Back, the workbook's name, Edit and More on top; the sheet
//! tab and Info, Share, Find at the foot; a slim read-only cell bar while a
//! cell is chosen. Editing view: the tinted Done beside More with Undo and
//! Redo, the cell bar as the formula bar, and Format, Insert and Find at the
//! foot. Find takes the foot, over the keyboard. A range, a row or a column
//! has an edit menu by it.

use rust_glass::accessibility::Role;
use rust_glass::input::ImeState;
use rust_glass::prelude::*;
use rust_glass::widgets::dialog::sheet;
use rust_glass::widgets::popup::{fold_offset, glyph_alpha, hand_over, popup_from, publish_look};
use rust_glass::widgets::press::flat_press;

use super::data::{Book, Command, DocState, Fetch, HAlign, Span};
use super::icons::{self, Glyph};
use super::{Act, Core, input};
use crate::kit::doc_shell::{self as shell, Item, MenuOf, Metrics, Placement, Symbol};
use crate::kit::field::Field;
use crate::kit::find_bar;
use crate::kit::fonts::Face;
use crate::kit::glyphs::{self, Glyph as Kit};
use crate::screens::viewer::icons::Glyph as Bar;
use crate::shell::Nav;

/// Between the top row and what is under it.
const UNDER: f32 = 10.0;
const GAP: f32 = 8.0;
const FORMULA_H: f32 = 44.0;
/// The bottom groups stay this far from the screen's sides (`doc_shell`).
const SIDE: f32 = 28.0;
/// The menus' width.
const MENU_W: f32 = 230.0;
/// An edit menu over the choice: its height, a word's padding.
const STRIP_H: f32 = 44.0;
const WORD_PAD: f32 = 14.0;
/// A tab menu shows this many sheets before "More".
const FEW_SHEETS: usize = 5;

/// Where the bars are this frame.
pub(super) struct Bars {
    /// Where the grid begins: under the top row and the cell bar.
    pub top: f32,
    /// Where it will begin once the cell bar has come or gone.
    pub top_final: f32,
    pub formula_p: f32,
    /// The top of the bottom groups' row.
    pub dock_top: f32,
    /// The top of what covers the bottom of the grid.
    pub covered_top: f32,
}

/// What an item of the bars asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Do {
    Back,
    Edit,
    Done,
    Undo,
    Redo,
    More,
    Info,
    Share,
    Find,
    Format,
    Insert,
    Filter,
}

/// A word of the edit menu.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Choice {
    Cut,
    Copy,
    Clear,
    InsertRow,
    InsertColumn,
    OpenLink,
}

impl Choice {
    fn label(self) -> &'static str {
        match self {
            Choice::Cut => "Cut",
            Choice::Copy => "Copy",
            Choice::Clear => "Clear",
            Choice::InsertRow => "Insert Row",
            Choice::InsertColumn => "Insert Column",
            Choice::OpenLink => "Open Link",
        }
    }
}

/// The fills of the Fill menu: name, colour.
const FILLS: [(&str, Option<u32>); 5] = [
    (crate::i18n::tk("prefs_color_yellow"), Some(0xFFF2A8)),
    (crate::i18n::tk("prefs_color_green"), Some(0xC9F2D0)),
    (crate::i18n::tk("prefs_color_blue"), Some(0xCFE3FF)),
    (crate::i18n::tk("prefs_color_pink"), Some(0xFFD3E0)),
    (crate::i18n::tk("sheet_fill_none"), None),
];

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
    /// Where the bars are, with the cell bar coming and going.
    pub(super) fn measure(&mut self, ctx: &mut Context, area: Rect) -> Bars {
        let m = Metrics::new(ctx, area);
        let formula_p =
            ctx.animate_bool(Id::new("sheet formula presence"), self.grid.sel.is_some(), Tuning::SNAP);
        let under = m.top + shell::BUTTON + UNDER;
        let top = under + formula_p * (FORMULA_H + GAP);
        let top_final = under + f32::from(self.grid.sel.is_some()) * (FORMULA_H + GAP);
        let dock_top = m.bottom - shell::GROUP_H;
        let covered_top = if self.searching {
            find_bar::rect(ctx, &m, 1.0).min.y - GAP
        } else if self.editing && ctx.keyboard_height > 1.0 {
            ctx.usable_area().max.y - GAP
        } else {
            dock_top - GAP
        };
        Bars { top, top_final, formula_p, dock_top, covered_top }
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
        let m = Metrics::new(ctx, area);
        let turn = ctx.tuning(Tuning::new(0.34, 1.0));
        let edit_t = ctx.animate(Id::new("sheet edit mode"), f32::from(self.editing_view), turn);
        let mut asked = Vec::new();
        self.top_bar(ctx, &m, title, st, edit_t, &mut asked);
        if bars.formula_p > 0.01 {
            let at = m.top + shell::BUTTON + UNDER;
            let r = Rect::from_min_size(
                vec2(m.screen.min.x + m.side, at),
                vec2(m.screen.width() - 2.0 * m.side, FORMULA_H),
            );
            self.formula_bar(ctx, r, bars.formula_p);
        }
        self.edit_menu(ctx, area, bars);
        self.foot(ctx, &m, edit_t, &mut asked);
        self.find(ctx, &m);
        for a in asked {
            self.ask(ctx, a, st);
        }
        self.format_sheet(ctx);
        self.filter_sheet(ctx);
        self.info_sheet(ctx, title);
    }

    fn ask(&mut self, ctx: &mut Context, what: Do, st: &DocState) {
        match what {
            Do::Back => self.actions.push(Act::Back),
            Do::Edit => match st.read_only.as_deref().filter(|w| !w.is_empty()) {
                Some(why) => {
                    ctx.haptic(Feel::Reject);
                    ctx.toast(Some(Icon::Warning), why.to_string());
                }
                None => {
                    self.editing_view = true;
                    self.menu_on = false;
                }
            },
            Do::Done => {
                self.leave_text(ctx);
                self.editing_view = false;
                self.menu_on = false;
                self.format_open = false;
            }
            Do::Undo | Do::Redo => {
                // What was typed is written before the key does its work.
                self.leave_text(ctx);
                let c = if what == Do::Undo { Command::Undo } else { Command::Redo };
                self.actions.push(Act::Command(c));
            }
            Do::Info => self.info_open = true,
            Do::Share => {
                self.leave_text(ctx);
                self.actions.push(Act::Share);
            }
            Do::Find => {
                self.leave_text(ctx);
                self.menu_on = false;
                self.toggle_find(ctx);
            }
            Do::Format => {
                self.leave_text(ctx);
                self.format_open = true;
            }
            Do::Filter => {
                self.leave_text(ctx);
                self.open_filter();
            }
            Do::More | Do::Insert => {}
        }
    }

    // ------------------------------------------------------------ top

    fn top_bar(
        &mut self,
        ctx: &mut Context,
        m: &Metrics,
        title: &str,
        st: &DocState,
        edit_t: f32,
        asked: &mut Vec<Do>,
    ) {
        let back = Item::new(Do::Back, "Back", Symbol::Glyph(Bar::BackBar), Placement::Leading).back();
        let more = Item::new(Do::More, "More", Symbol::More, Placement::Trailing).menu(MENU_W);
        let items = [back, more];
        let mode = Some(shell::Mode {
            t: edit_t,
            button: Item::new(Do::Done, "Done", Symbol::Icon(Icon::Check), Placement::Trailing).active(true),
            undo: Item::new(Do::Undo, "Undo", Symbol::Glyph(Bar::Undo), Placement::Trailing)
                .enabled(st.can_undo),
            redo: Item::new(Do::Redo, "Redo", Symbol::Glyph(Bar::Redo), Placement::Trailing)
                .enabled(st.can_redo),
        });
        let words = if title.trim().is_empty() { "Workbook" } else { title.trim() };
        let top = shell::Top {
            items: &items,
            title: words,
            title_menu: None,
            content: 1.0,
            sidebar: 0.0,
            mode,
            word: (edit_t < 0.999).then_some((Do::Edit, "Edit")),
        };
        let formats = self.formats.clone();
        let mut chosen = None;
        let hit = shell::top_bar(ctx, m, crate::screens::tabs::chrome(), &top, &mut self.swap, &mut |ui, which| {
            if matches!(which, MenuOf::Item(_)) {
                more_items(ui, &formats, &mut chosen);
            }
            chosen.is_some()
        });
        asked.extend(hit);
        if let Some(a) = chosen {
            self.leave_text(ctx);
            self.actions.push(a);
        }
        // Where the captures tap.
        self.rects.back = m.leading(0);
        self.rects.more = m.trailing(0);
        let right = m.trailing(0).min.x - shell::GAP;
        self.rects.edit = Rect::from_min_size(vec2(right - 66.0, m.top), vec2(66.0, shell::BUTTON));
        self.rects.done = if self.editing_view {
            let end = m.trailing(0).max.x;
            let middle = vec2(end - shell::PAIR + 24.0, m.top + shell::BUTTON * 0.5);
            Rect::from_center_size(middle, Vec2::splat(shell::BUTTON))
        } else {
            Rect::default()
        };
    }

    // ------------------------------------------------------------ find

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

    fn find(&mut self, ctx: &mut Context, m: &Metrics) {
        let id = Id::new("sheet find");
        let rise = ctx.animate_bool(id.with("rise"), self.searching, Tuning::new(0.34, 1.0));
        self.find_rise = rise;
        self.rects.find_bar = Rect::default();
        if rise <= 0.002 {
            return;
        }
        let hits = self.grid.hits.len();
        let typed = !self.query.trim().is_empty();
        let none = typed && self.find_done && hits == 0;
        if none {
            self.find_words = crate::i18n::tr("sheet_not_found").to_string();
        } else if typed && hits > 0 {
            self.find_words = format!("{} of {}", self.grid.hit + 1, hits);
        }
        self.rects.find_bar = find_bar::rect(ctx, m, 1.0);
        let mut focus = std::mem::take(&mut self.find_focus);
        let out = find_bar::show(
            ctx,
            m,
            id,
            rise,
            find_bar::Find {
                query: &mut self.query,
                focus: &mut focus,
                hint: "Find",
                count: (typed && (none || hits > 0)).then_some(self.find_words.as_str()),
                none,
                steps: hits > 1,
                options: None,
            },
        );
        self.find_focus = focus;
        if out.changed {
            self.grid.hits.clear();
            self.find_key = None;
            self.find_done = false;
        }
        if let Some(dir) = out.step {
            if hits > 0 {
                let i = (self.grid.hit as i64 + i64::from(dir)).rem_euclid(hits as i64) as usize;
                self.actions.push(Act::Hit(i));
            } else {
                self.find_since = Some(f64::NEG_INFINITY);
            }
        }
        if out.close && self.searching {
            self.toggle_find(ctx);
        }
    }

    // ------------------------------------------------------------ foot

    /// The sheet tab and the groups at the foot.
    fn foot(&mut self, ctx: &mut Context, m: &Metrics, edit_t: f32, asked: &mut Vec<Do>) {
        // Gone while Find or the keyboard has the foot.
        let typing = ctx.animate_bool(
            Id::new("sheet foot away"),
            self.editing && ctx.keyboard_height > 1.0,
            Tuning::SNAP,
        );
        let here = (1.0 - self.find_rise * 2.0).clamp(0.0, 1.0) * (1.0 - typing);
        // The groups leave and come back as the view turns.
        let editing = edit_t > 0.5;
        let shown = here * (2.0 * edit_t - 1.0).abs().min(1.0);
        let trail = Placement::BottomTrailing;
        let find = Item::new(Do::Find, "Find", Symbol::Glyph(Bar::Magnifier), trail);
        let items = if editing {
            vec![
                Item::new(Do::Format, "Format", Symbol::Glyph(Bar::Brush), trail),
                Item::new(Do::Insert, "Insert", Symbol::Icon(Icon::Plus), trail).menu(MENU_W),
                Item::new(Do::Filter, "Filter", Symbol::Glyph(Bar::Funnel), trail),
                find,
            ]
        } else {
            vec![
                Item::new(Do::Info, "Info", Symbol::Glyph(Bar::InfoMark), trail),
                Item::new(Do::Share, "Share", Symbol::Glyph(Bar::ShareBox), trail),
                find,
            ]
        };
        let chosen = self.grid.sel.is_some();
        let mut insert = None;
        let shown = shown * crate::screens::tabs::chrome();
        let out = shell::bottom_bar_as(ctx, "sheet foot", m, shown, &items, 0.0, 0.0, &mut |ui, _| {
            for (label, command) in [
                ("Insert Row Above", Command::InsertRows),
                ("Insert Column Before", Command::InsertColumns),
            ] {
                if ui.add(MenuItem::new(label).icon(Icon::Plus).disabled(!chosen)).clicked() {
                    insert = Some(command);
                }
            }
            insert.is_some()
        });
        asked.extend(out.hit);
        self.rects.dock = out.trail.unwrap_or_default();
        self.rects.find = out.trail.map_or(Rect::default(), |r| {
            Rect::from_center_size(vec2(r.max.x - 26.4, r.center().y), Vec2::splat(44.0))
        });
        if let Some(c) = insert {
            self.leave_text(ctx);
            self.actions.push(Act::Command(c));
        }
        let end = out.trail.map_or(m.screen.max.x - SIDE, |r| r.min.x - 12.0);
        self.tabs(ctx, m, end, shown);
    }

    /// The sheet shown, on a capsule at the leading end: a tap lists them.
    fn tabs(&mut self, ctx: &mut Context, m: &Metrics, end: f32, shown: f32) {
        let visible: Vec<(usize, String, Option<u32>)> =
            self.grid.visible().into_iter().map(|(i, s)| (i, s.name.clone(), s.tab_color)).collect();
        self.rects.tabs = Rect::default();
        if visible.len() < 2 || shown <= 0.01 {
            return;
        }
        let now = visible.iter().find(|v| v.0 == self.grid.current).unwrap_or(&visible[0]);
        let id = Id::new("sheet tab menu");
        let x = m.screen.min.x + SIDE;
        let style = TextStyle::new(16.0).weight(Weight::Semibold);
        let dot = if now.2.is_some() { 16.0 } else { 0.0 };
        let most = (end - x).max(72.0);
        let name = ctx.text.layout(&now.1, &style.truncate((most - 46.0 - dot).max(24.0)));
        let w = (name.size.x + dot + 46.0).min(most);
        let dy = (1.0 - shown) * 80.0;
        let rect = Rect::from_min_size(vec2(x, m.bottom - shell::GROUP_H + dy), vec2(w, shell::GROUP_H));
        self.rects.tabs = rect;
        let current = self.grid.current;
        let menu_w = MENU_W.min(m.screen.width() - 32.0);
        let mut picked = None;
        let mut more: bool = ctx.get(id.with("more"));
        on_bar(ctx, "tabs", rect.expand(24.0), |ui| {
            ui.opacity *= shown;
            let r = ui.interact(id.with("button"), rect, Sense::Click);
            let k = flat_press(ui.ctx, &r);
            ui.ctx.focusable(r.id);
            if let Some(n) = ui.access(r.id, Role::Button, rect) {
                n.label(format!("Sheet {}", now.1));
            }
            if r.clicked && !ui.ctx.popup_open(id) {
                ui.ctx.haptic(Feel::Tap);
                ui.ctx.set_popup(id, true);
            }
            // A glass control hands its look to the menu that grows out of it.
            let home = rect.translate(fold_offset(ui.ctx, id));
            let material = ui.ctx.theme.regular;
            let mut g = Glass::new(home.scale_from_center(k, k), Corner::Capsule, material);
            let a = ui.ctx.prepare_glass(id.with("glass"), &mut g, true);
            ui.ctx.set(id.with("shape"), Some((ui.ctx.frame, home)));
            if hand_over(ui.ctx, id) {
                publish_look(ui.ctx, id, material, &g);
            } else {
                ui.painter().glass(&g);
            }
            let fade = glyph_alpha(ui.ctx, id, 0.22);
            let ink = a.surface().text_color().fade(fade);
            rust_glass::widgets::popup::above_morph(ui, id, |ui| {
                let mut at = home.min.x + 18.0;
                if let Some(c) = now.2 {
                    let d = Rect::from_center_size(vec2(at + 4.0, home.center().y), Vec2::splat(9.0));
                    ui.painter().fill(d, Corner::Capsule, Color::hex(c & 0xFF_FFFF).fade(fade));
                    at += dot;
                }
                ui.painter().text(vec2(at, home.center().y - name.size.y * 0.5), &name, ink);
                let chevron = vec2(home.max.x - 18.0, home.center().y + 1.0);
                ui.painter().icon(chevron, 12.0, Icon::ChevronDown, ink);
            });
            popup_from(ui.ctx, id, rect, rect, menu_w, |ui| {
                let row = |ui: &mut Ui, v: &(usize, String, Option<u32>), picked: &mut Option<usize>| {
                    let res = ui.add(MenuItem::new(&v.1).checked(v.0 == current));
                    if let Some(c) = v.2 {
                        let at = vec2(res.rect.max.x - 46.0, res.rect.center().y);
                        let d = Rect::from_center_size(at, Vec2::splat(9.0));
                        ui.painter().fill(d, Corner::Capsule, Color::hex(c & 0xFF_FFFF));
                    }
                    if res.clicked {
                        *picked = Some(v.0);
                    }
                };
                for v in visible.iter().take(FEW_SHEETS) {
                    row(ui, v, &mut picked);
                }
                if visible.len() > FEW_SHEETS {
                    if ui.add(MenuItem::new("More").expands(more)).clicked {
                        more = !more;
                    }
                    if more {
                        for v in visible.iter().skip(FEW_SHEETS) {
                            row(ui, v, &mut picked);
                        }
                    }
                }
            });
        });
        more &= ctx.popup_open(id);
        ctx.set(id.with("more"), more);
        if let Some(i) = picked {
            ctx.set_popup(id, false);
            if i != current {
                self.leave_text(ctx);
                self.grid.show(i);
                self.stats = None;
                self.find_key = None;
                self.menu_on = false;
                ctx.haptic(Feel::Tick);
            }
        }
    }

    // ------------------------------------------------------------ edit menu

    /// The choice on the screen: what of it each pane shows.
    fn choice_rect(&self, view: Rect) -> Option<Rect> {
        let sel = self.grid.sel?;
        let geo = self.make_geo(view)?;
        let layout = self.grid.layout.as_ref()?;
        let mut out: Option<Rect> = None;
        for pane in geo.panes(layout).iter().filter(|p| !p.is_empty()) {
            let (r0, r1) = (sel.span.row0.max(pane.rows.0), (sel.span.row1 + 1).min(pane.rows.1));
            let (c0, c1) = (sel.span.col0.max(pane.cols.0), (sel.span.col1 + 1).min(pane.cols.1));
            if r0 >= r1 || c0 >= c1 {
                continue;
            }
            let span = Span { row0: r0, col0: c0, row1: r1 - 1, col1: c1 - 1 };
            let r = geo.span_rect(layout, pane, span).intersect(pane.clip);
            if r.is_positive() {
                out = Some(out.map_or(r, |o| o.union(r)));
            }
        }
        out
    }

    /// The text of the choice, cells apart by tabs and rows by new lines
    /// (what is loaded of it).
    fn chosen_text(&self) -> String {
        let (Some(sel), Some(layout)) = (self.grid.sel, self.grid.layout.as_ref()) else {
            return String::new();
        };
        let last_row = sel.span.row1.min(layout.rows.saturating_sub(1)).min(sel.span.row0 + 999);
        let last_col = sel.span.col1.min(layout.cols.saturating_sub(1)).min(sel.span.col0 + 99);
        let mut lines: Vec<String> = (sel.span.row0..=last_row)
            // A filter hides rows, so a copy takes the rows that show, as Excel does.
            .filter(|r| self.grid.shows(*r))
            .map(|r| {
                let cells: Vec<String> = (sel.span.col0..=last_col)
                    .map(|c| self.grid.slot(r, c).map_or(String::new(), |s| s.cell.text.clone()))
                    .collect();
                cells.join("\t").trim_end_matches('\t').to_string()
            })
            .collect();
        while lines.last().is_some_and(String::is_empty) {
            lines.pop();
        }
        lines.join("\n")
    }

    fn edit_menu(&mut self, ctx: &mut Context, area: Rect, bars: &Bars) {
        let id = Id::new("sheet edit menu");
        let still = self.motion.mode == input::Mode::Idle && !self.motion.gliding();
        let want = self.menu_on && !self.editing && !self.searching && still && !self.format_open;
        let p = ctx.animate_bool(id.with("in"), want, Tuning::new(0.22, 1.0)).clamp(0.0, 1.0);
        self.rects.menu = Rect::default();
        if p <= 0.01 {
            return;
        }
        let Some(sel) = self.grid.sel else { return };
        let Some(chosen) = self.choice_rect(self.rects.view) else { return };
        let link = self.grid.slot(sel.active.0, sel.active.1).and_then(|s| s.cell.link.clone());
        let layout = self.grid.layout.as_ref();
        let whole_row = layout.is_some_and(|l| sel.span.col0 == 0 && sel.span.col1 + 1 >= l.cols);
        let whole_col = layout.is_some_and(|l| sel.span.row0 == 0 && sel.span.row1 + 1 >= l.rows);
        let mut choices = Vec::new();
        if self.editing_view {
            choices.extend([Choice::Cut, Choice::Copy, Choice::Clear]);
            if whole_row {
                choices.push(Choice::InsertRow);
            }
            if whole_col {
                choices.push(Choice::InsertColumn);
            }
        } else {
            choices.push(Choice::Copy);
            if link.is_some() && self.grid.single() {
                choices.push(Choice::OpenLink);
            }
        }
        let style = TextStyle::new(15.0).weight(Weight::Medium);
        let words: Vec<_> = choices.iter().map(|c| ctx.text.layout(c.label(), &style)).collect();
        let widths: Vec<f32> = words.iter().map(|w| w.size.x + 2.0 * WORD_PAD).collect();
        let w = widths.iter().sum::<f32>() + 8.0;
        let above = chosen.min.y - 10.0 - STRIP_H;
        let y = if above >= bars.top + 4.0 {
            above
        } else {
            (chosen.max.y + 14.0).min(bars.covered_top - STRIP_H).max(bars.top + 4.0)
        };
        let x = (chosen.center().x - w * 0.5)
            .clamp(area.min.x + 8.0, (area.max.x - w - 8.0).max(area.min.x + 8.0));
        let full = Rect::from_min_size(vec2(x, y), vec2(w, STRIP_H));
        self.rects.menu = full;
        let card = full.scale_from_center(0.9 + 0.1 * p, 0.9 + 0.1 * p);
        let layer = ctx.layer(id, Order::Popup);
        if want {
            ctx.interact(id.with("block"), card, Rect::EVERYTHING, layer, Sense::Hover);
        }
        let mut g = Glass::new(card, Corner::Capsule, ctx.theme.regular).presence(p);
        let a = ctx.prepare_glass(id, &mut g, true);
        ctx.painter(layer, Rect::EVERYTHING).glass(&g);
        let mut ui = Ui::new(ctx, layer, id, full);
        ui.surface = a.surface();
        ui.opacity = p;
        ui.clip = card;
        ui.enabled = want;
        let ink = ui.surface.text_color();
        let mut at = full.min.x + 4.0;
        let mut picked = None;
        for (i, choice) in choices.iter().enumerate() {
            let r = Rect::from_min_size(vec2(at, full.min.y), vec2(widths[i], STRIP_H));
            at += widths[i];
            let res = ui.interact(id.with(i), r, Sense::Click);
            let k = flat_press(ui.ctx, &res);
            let color = if *choice == Choice::Clear { Color::hex(0xE5484D) } else { ink };
            let l = &words[i];
            let shade = if res.held { 0.6 } else { 1.0 };
            ui.painter().text(r.center() - l.size * 0.5 * k, l, color.fade(shade));
            if i + 1 < choices.len() {
                let sep = Rect::from_center_size(vec2(r.max.x, r.center().y), vec2(1.0, 18.0));
                ui.painter().fill(sep, 0.0, ink.fade(0.14));
            }
            if let Some(n) = ui.access(res.id, Role::Button, r) {
                n.label(choice.label());
            }
            if res.clicked && want {
                ui.ctx.haptic(Feel::Tap);
                picked = Some(*choice);
            }
        }
        let Some(choice) = picked else { return };
        self.menu_on = false;
        match choice {
            Choice::Cut | Choice::Copy => {
                ctx.copy_text(self.chosen_text());
                if choice == Choice::Cut {
                    self.actions.push(Act::Command(Command::ClearContents));
                } else {
                    ctx.toast(Some(Icon::Copy), "Copied");
                }
            }
            Choice::Clear => self.actions.push(Act::Command(Command::ClearContents)),
            Choice::InsertRow => self.actions.push(Act::Command(Command::InsertRows)),
            Choice::InsertColumn => self.actions.push(Act::Command(Command::InsertColumns)),
            Choice::OpenLink => {
                if let Some(link) = link {
                    self.actions.push(Act::Link(link));
                }
            }
        }
    }

    // ------------------------------------------------------------ sheets

    /// Format, as Numbers' brush: the text, the cell and the numbers of the
    /// choice.
    fn format_sheet(&mut self, ctx: &mut Context) {
        let id = Id::new("sheet format");
        if !crate::kit::showing(ctx, id, self.format_open) {
            return;
        }
        let mut open = self.format_open;
        let cell = self
            .grid
            .sel
            .and_then(|s| self.grid.slot(s.active.0, s.active.1))
            .map(|s| (s.cell.bold, s.cell.italic, s.cell.align, s.cell.wrap));
        let (bold, italic, align, wrap) = cell.unwrap_or((false, false, HAlign::default(), false));
        let chosen = self.grid.sel.is_some();
        let mut command = None;
        let mut close = false;
        let width = (ctx.screen.width() - 16.0).min(480.0);
        sheet(ctx, id, &mut open, width, 450.0, |ui| {
            close = crate::screens::viewer::sheets::header(ui, "Format", None).close;
            let sec = ui.surface.secondary_color();
            if !chosen {
                ui.styled_text("Select a cell to format it.", TextStyle::new(14.0), sec);
                return;
            }
            let w = ui.available_width();
            label(ui, "TEXT", sec);
            let row = ui.allocate(vec2(w, 44.0));
            let keys: [(Command, &str, bool); 5] = [
                (Command::Bold, "Bold", bold),
                (Command::Italic, "Italic", italic),
                (Command::AlignLeft, "Align left", align == HAlign::Left),
                (Command::AlignCenter, "Align centre", align == HAlign::Center),
                (Command::AlignRight, "Align right", align == HAlign::Right),
            ];
            let step = (row.width() + 6.0) / 5.0;
            for (i, (c, name, on)) in keys.into_iter().enumerate() {
                let r = Rect::from_min_size(row.min + vec2(step * i as f32, 0.0), vec2(step - 6.0, 44.0));
                let tapped = key(ui, r, name, on, |ui, at, ink| match i {
                    0 => glyphs::draw(ui, at, 21.0, Kit::Bold, ink),
                    1 => icons::draw(ui, at, 21.0, Glyph::Italic, ink),
                    2 => icons::draw(ui, at, 21.0, Glyph::AlignLeft, ink),
                    3 => icons::draw(ui, at, 21.0, Glyph::AlignCenter, ink),
                    _ => icons::draw(ui, at, 21.0, Glyph::AlignRight, ink),
                });
                if tapped {
                    command = Some(c);
                }
            }
            ui.space(10.0);
            let mut wrapped = wrap;
            ui.add(Toggle::new(&mut wrapped).label(crate::i18n::tr("sheet_wrap")));
            if wrapped != wrap {
                command = Some(Command::WrapText);
            }
            ui.space(14.0);
            label(ui, "CELL FILL", sec);
            if let Some(f) = fill_swatches(ui) {
                command = Some(Command::FillColor(f));
            }
            ui.space(14.0);
            label(ui, "NUMBER", sec);
            let half = (w - 10.0) * 0.5;
            ui.spacing = 10.0;
            ui.horizontal(|ui| {
                if ui.add(Button::new(crate::i18n::tr("sheet_percent")).width(half)).clicked {
                    command = Some(Command::Percent);
                }
                if ui.add(Button::new(crate::i18n::tr("sheet_comma")).width(half)).clicked {
                    command = Some(Command::Comma);
                }
            });
        });
        self.format_open = open && !close;
        if let Some(c) = command {
            self.actions.push(Act::Command(c));
        }
    }

    /// The filter sheet: the column's values with their ticks, the colours it
    /// uses, and a search that narrows the list. Ticking keeps only what is
    /// ticked, as Excel and Sheets do; the rows left out take no height, so the
    /// row numbers skip them.
    fn filter_sheet(&mut self, ctx: &mut Context) {
        let id = Id::new("sheet filter");
        if !crate::kit::showing(ctx, id, self.filter_open) {
            return;
        }
        let Some(filter) = self.filter.clone() else {
            self.filter_open = false;
            return;
        };
        let mut open = self.filter_open;
        let mut criteria = filter.criteria.clone();
        let values = self.filter_values.clone();
        let mut close = false;
        let mut changed = false;
        let mut ticked: Option<(String, bool)> = None;
        let mut colour: Option<(Option<u32>, bool)> = None;
        let mut clear = false;
        let mut sort = None;
        let width = (ctx.screen.width() - 16.0).min(480.0);
        sheet(ctx, id, &mut open, width, 640.0, |ui| {
            close = crate::screens::viewer::sheets::header(ui, "Filter", None).close;
            let sec = ui.surface.secondary_color();
            let ink = ui.surface.text_color();
            let w = ui.available_width();
            label(ui, &format!("COLUMN {}", super::data::col_name(filter.col)), sec);
            ui.add(TextEdit::new(&mut criteria.text).hint("Search the values").width(w));
            ui.space(8.0);
            // Excel puts the sort in the column's filter menu: the rows move, and
            // the sheet's own row numbers stay in order.
            let half = (w - 10.0) * 0.5;
            ui.spacing = 10.0;
            ui.horizontal(|ui| {
                if ui.add(Button::new("Sort A to Z").width(half)).clicked {
                    sort = Some(super::filter::Order::Ascending);
                }
                if ui.add(Button::new("Sort Z to A").width(half)).clicked {
                    sort = Some(super::filter::Order::Descending);
                }
            });
            ui.space(10.0);
            // The search narrows the list to the values it holds, as Excel's does.
            let needle = super::filter::fold(&criteria.text);
            let list: Vec<super::filter::Choice> = super::filter::checklist(&values, &criteria)
                .into_iter()
                .filter(|c| needle.is_empty() || c.value.to_lowercase().contains(&needle))
                .collect();
            let all: Vec<String> = list.iter().map(|c| c.key.clone()).collect();
            let ring = sec;
            let list_h = (list.len() as f32 * 40.0).clamp(44.0, 210.0);
            ScrollArea::new().id("sheet filter values").height(list_h).show(ui, |ui| {
                for choice in &list {
                    ui.horizontal(|ui| {
                        let mut on = choice.ticked;
                        if crate::kit::tick::check(ui, &mut on, ring).changed {
                            ticked = Some((choice.key.clone(), on));
                        }
                        ui.space(8.0);
                        let words = if choice.value.is_empty() { "(Blanks)".to_string() } else { choice.value.clone() };
                        ui.styled_text(&words, TextStyle::new(15.0), ink);
                        ui.space(8.0);
                        ui.styled_text(&choice.count.to_string(), TextStyle::new(13.0), sec);
                    });
                }
            });
            let _ = all;
            ui.space(12.0);
            label(ui, "COLOURS", sec);
            let colours = super::filter::colours(&values);
            if colours.is_empty() {
                ui.styled_text("No colours in this column.", TextStyle::new(14.0), sec);
            }
            for (fill, count) in colours {
                ui.horizontal(|ui| {
                    let mut on = match fill {
                        Some(f) => criteria.fills.contains(&f),
                        None => criteria.fills_blank,
                    };
                    if crate::kit::tick::check(ui, &mut on, ring).changed {
                        colour = Some((fill, on));
                    }
                    ui.space(8.0);
                    let at = ui.allocate(vec2(22.0, 22.0));
                    match fill {
                        Some(f) => ui.painter().fill(at, Corner::Capsule, Color::hex(f)),
                        None => {
                            ui.painter().stroke(at, Corner::Capsule, 1.2, sec);
                            let (a, b) = (at.min + vec2(3.0, 3.0), at.max - vec2(3.0, 3.0));
                            ui.painter().line(a, b, 1.2, sec);
                        }
                    }
                    ui.space(8.0);
                    if fill.is_none() {
                        ui.styled_text("No fill", TextStyle::new(15.0), ink);
                        ui.space(8.0);
                    }
                    ui.styled_text(&count.to_string(), TextStyle::new(13.0), sec);
                });
            }
            ui.space(14.0);
            if ui.add(Button::new("Clear filter").width(w)).clicked {
                clear = true;
            }
        });
        self.filter_open = open && !close;
        if let Some((key, on)) = ticked {
            let mut set = criteria.values.clone().unwrap_or_else(|| {
                super::filter::checklist(&values, &criteria).iter().map(|c| c.key.clone()).collect()
            });
            if on {
                set.insert(key.clone());
            } else {
                set.remove(&key);
            }
            if key.is_empty() {
                criteria.blanks = on;
            }
            criteria.values = Some(set);
            changed = true;
        }
        if let Some((fill, on)) = colour {
            match fill {
                Some(f) if on => {
                    criteria.fills.insert(f);
                }
                Some(f) => {
                    criteria.fills.remove(&f);
                }
                None => criteria.fills_blank = on,
            }
            changed = true;
        }
        if clear {
            criteria = super::filter::Criteria::default();
            changed = true;
        }
        if let Some(order) = sort
            && let Some(table) = self.filter_table
        {
            self.actions.push(Act::Sort { sheet: self.grid.current, table, col: filter.col, order });
        }
        if changed
            && let Some(f) = &mut self.filter
        {
            f.criteria = criteria;
            self.filter_dirty = true;
        }
    }

    fn info_sheet(&mut self, ctx: &mut Context, title: &str) {
        let id = Id::new("sheet info");
        if !crate::kit::showing(ctx, id, self.info_open) {
            return;
        }
        let mut open = self.info_open;
        let sheets = self.grid.visible().len();
        let name = self.grid.info().map_or(String::new(), |i| i.name.clone());
        let size = self.grid.layout.as_ref().map(|l| format!("{} \u{d7} {}", l.rows, l.cols));
        let rows = [
            ("Name", title.to_string()),
            ("Sheets", sheets.to_string()),
            ("Sheet", name),
            ("Rows \u{d7} columns", size.unwrap_or_default()),
        ];
        let mut close = false;
        let width = (ctx.screen.width() - 16.0).min(480.0);
        sheet(ctx, id, &mut open, width, 310.0, |ui| {
            close = crate::screens::viewer::sheets::header(ui, "Info", None).close;
            ui.space(6.0);
            let ink = ui.surface.text_color();
            let sec = ui.surface.secondary_color();
            let w = ui.available_width();
            let card = ui.allocate(vec2(w, 46.0 * rows.len() as f32));
            ui.painter().fill(card, 18.0, ink.alpha(0.06));
            for (i, (key, value)) in rows.iter().enumerate() {
                let y = card.min.y + 46.0 * i as f32 + 23.0;
                let k = ui.layout_text(key, &TextStyle::new(14.0));
                let v = ui.layout_text(value, &TextStyle::new(14.0).truncate(w * 0.58));
                ui.painter().text(vec2(card.min.x + 16.0, y - k.size.y * 0.5), &k, sec);
                ui.painter().text(vec2(card.max.x - 16.0 - v.size.x, y - v.size.y * 0.5), &v, ink);
                if i > 0 {
                    let line = Rect::from_min_size(vec2(card.min.x + 16.0, y - 23.0), vec2(w - 16.0, 1.0));
                    ui.painter().fill(line, 0.0, ink.alpha(0.08));
                }
            }
        });
        self.info_open = open && !close;
    }

    // ------------------------------------------------------------ formula bar

    fn formula_bar(&mut self, ctx: &mut Context, rect: Rect, p: f32) {
        let Some(sel) = self.grid.sel else { return };
        // Read only while reading: the field is the editing view's.
        let writable = self.editing_view;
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
                    // A flat disc: glass on the bar's glass would cost a pass.
                    let res = ui.interact(id.with("commit"), done, Sense::Click);
                    let k = flat_press(ui.ctx, &res);
                    let disc = done.scale_from_center(0.86 * k, 0.86 * k);
                    let accent = ui.ctx.theme.accent;
                    ui.painter().fill(disc, Corner::Capsule, accent);
                    ui.painter().icon(done.center(), 16.0 * k, Icon::Check, Color::WHITE);
                    if let Some(n) = ui.access(res.id, Role::Button, done) {
                        n.label(crate::i18n::tr("common_done"));
                    }
                    if res.clicked {
                        ui.ctx.haptic(Feel::Tap);
                        commit = true;
                    }
                } else {
                    let room = Rect { min: vec2(x, r.min.y), max: vec2(end, r.max.y) };
                    self.input_text(ui, room, writable, &mut start);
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
}

fn label(ui: &mut Ui, text: &str, color: Color) {
    ui.styled_text(text, TextStyle::new(11.5).weight(Weight::Bold), color);
    ui.space(6.0);
}

/// A flat key of the Format sheet, lit while the cell has it.
fn key(ui: &mut Ui, r: Rect, name: &str, on: bool, draw: impl FnOnce(&mut Ui, Vec2, Color)) -> bool {
    let id = ui.make_id(("sheet format key", name));
    let res = ui.interact(id, r, Sense::Click);
    let k = flat_press(ui.ctx, &res);
    ui.ctx.focusable(id);
    if let Some(n) = ui.access(id, Role::Button, r) {
        n.label(name);
        if on {
            n.selected(true);
        }
    }
    let lit = ui.ctx.animate_bool(id.with("on"), on, Tuning::SNAP);
    let ink = ui.surface.text_color();
    let shown = r.scale_from_center(k, k);
    ui.painter().fill(shown, 12.0, ink.alpha(0.07));
    if lit > 0.002 {
        let accent = ui.ctx.theme.accent;
        ui.painter().fill(shown, 12.0, accent.fade(lit));
    }
    draw(ui, shown.center(), ink.lerp(Color::WHITE, lit));
    if res.clicked {
        ui.ctx.haptic(Feel::Tap);
    }
    res.clicked
}

/// The rows of More: PDF, a copy in each other format, Print.
fn more_items(ui: &mut Ui, formats: &[String], out: &mut Option<Act>) {
    if ui.add(MenuItem::new("Tabs").icon(Icon::Window)).clicked {
        *out = Some(Act::Tabs);
    }
    if ui.add(MenuItem::new(crate::i18n::tr("office_export_pdf")).icon(Icon::Download)).clicked {
        *out = Some(Act::Export("pdf".into()));
    }
    for f in formats.iter().filter(|f| f.as_str() != "pdf") {
        let label = format!("Save as {}", f.to_uppercase());
        if ui.add(MenuItem::new(&label).icon(Icon::Copy)).clicked {
            *out = Some(Act::Export(f.clone()));
        }
    }
    if ui.add(MenuItem::new(crate::i18n::tr("home_print")).icon(Icon::Window)).clicked {
        *out = Some(Act::Print);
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
