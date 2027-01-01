//! The glass over the canvas: the top bar, the zoom buttons, and the bar at
//! the foot, which is one of three: typing an idea, the tools of the idea that
//! is selected, or the hint with Add idea.
//!
//! Each returns what was asked for as an [`Action`]; the screen does it.

use rust_glass::accessibility::Role;
use rust_glass::geometry::smoothstep;
use rust_glass::path::{FillRule, Path, Transform};
use rust_glass::prelude::*;
use rust_glass::widgets::popup::{popup, popup_progress};
use rust_glass::widgets::press::PressEffect;
use rust_glass::widgets::slider::Stepper;

use super::model::{Direction, MapLayout, PALETTE};
use crate::kit::glyph_button::{GlyphButton, GlyphGroup};
use crate::kit::glyphs::{self, Glyph};
use crate::kit::text;

/// What a bar asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Back,
    Undo,
    Redo,
    Fit,
    /// Look for words in the map.
    Search,
    /// The next (1) or previous (-1) idea found.
    SearchStep(i8),
    SearchClose,
    Style(StyleOp),
    /// The map as an outline.
    Outline,
    Layout(MapLayout),
    Direction(Direction),
    /// Save as: "png", "pdf" or "opml".
    Export(&'static str),
    ZoomIn,
    ZoomOut,
    Child,
    Sibling,
    Edit,
    /// A colour of the palette, or `None` for the branch's own.
    Colour(Option<usize>),
    Fold,
    Delete,
    Done,
    AddIdea,
}

/// A change to how an idea's words are set.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StyleOp {
    Bold,
    Italic,
    Underline,
    Strike,
    Mark,
    Ink(Option<u32>),
    Size(bool),
    Align(i8),
}

/// Space between a bar and the edge of the screen.
pub(super) const MARGIN: f32 = 12.0;

/// The widest the glass over the canvas gets. On a tablet or a desktop window
/// the bars sit in a column in the middle, as on a phone, not stretched from
/// edge to edge; the paper still fills the screen.
pub const COLUMN: f32 = 640.0;

/// The part of `area` the bars use: all of it on a phone, a centred column of
/// [`COLUMN`] points when it is wider.
pub fn column(area: Rect) -> Rect {
    if area.width() <= COLUMN {
        return area;
    }
    Rect {
        min: vec2(area.center().x - COLUMN * 0.5, area.min.y),
        max: vec2(area.center().x + COLUMN * 0.5, area.max.y),
    }
}
/// Space under the bar at the foot.
const FOOT: f32 = 10.0;

/// The id of the Colour tool, which the screen closes when the selection moves.
pub fn colour_tool() -> Id {
    Id::new("mind map colour tool")
}

/// Runs `f` in a layer of its own among the floating bars.
fn on_bar<R>(ctx: &mut Context, name: &str, rect: Rect, f: impl FnOnce(&mut Ui) -> R) -> R {
    let id = Id::new(("mind map bar", name));
    let layer = ctx.layer(id, Order::Bar);
    let mut ui = Ui::new(ctx, layer, id, rect);
    f(&mut ui)
}

// ------------------------------------------------------------------ top

pub struct Top<'a> {
    pub title: &'a str,
    pub can_undo: bool,
    pub can_redo: bool,
    pub layout: MapLayout,
    pub direction: Direction,
}

/// Which list the More menu shows: its own, or the layouts or directions
/// to choose from, which open where it was once it has folded away.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum MenuMode {
    #[default]
    Main,
    Layout,
    Direction,
}

/// What the More menu keeps between frames.
#[derive(Default)]
pub struct MenuState {
    mode: MenuMode,
    /// The list to open next, once the menu is back in its button.
    reopen: Option<MenuMode>,
    id: Option<Id>,
}

/// Back, the name, undo and redo, More; the zoom buttons under them. Returns
/// where the bar ends.
pub fn top(ctx: &mut Context, area: Rect, bar: Top, menu: &mut MenuState, out: &mut Vec<Action>) -> f32 {
    let h = ctx.theme.control_height + 4.0;
    let y = area.min.y + 8.0;
    let (left, right) = (area.min.x + MARGIN, area.max.x - MARGIN);
    let button = ctx.theme.control_height;
    let gap = 8.0;
    let group_w = 2.0 * (h + 4.0);

    let back = Rect::from_min_size(vec2(left, y + (h - button) * 0.5), Vec2::splat(button));
    let more = Rect::from_min_size(vec2(right - button, y + (h - button) * 0.5), Vec2::splat(button));
    let group = Rect::from_min_size(vec2(more.min.x - gap - group_w, y), vec2(group_w, h));
    // On a wide window the zoom buttons join the bar, before undo and redo; a
    // phone keeps them under it.
    let wide = area.width() >= 600.0;
    let (stepper_w, stepper_h) = (92.0, 32.0);
    let stepper = if wide {
        Rect::from_min_size(
            vec2(group.min.x - gap - stepper_w, y + (h - stepper_h) * 0.5),
            vec2(stepper_w, stepper_h),
        )
    } else {
        Rect::from_min_size(vec2(right - stepper_w, y + h + 10.0), vec2(stepper_w, stepper_h))
    };
    let name_end = if wide { stepper.min.x } else { group.min.x } - gap;
    let name =
        Rect { min: vec2(back.max.x + gap, y), max: vec2(name_end.max(back.max.x + gap + 60.0), y + h) };

    on_bar(ctx, "top", Rect { min: vec2(area.min.x, y), max: vec2(area.max.x, y + h) }, |ui| {
        ui.in_rect("back", back, |ui| {
            if ui.add(Button::icon_only(Icon::ChevronLeft).back_beat()).clicked() {
                out.push(Action::Back);
                // The page leaves on the next frame: ask for it now.
                ui.ctx.request_repaint();
                ui.ctx.request_relayout();
            }
        });
        name_capsule(ui, name, bar.title);
        ui.in_rect("history", group, |ui| {
            let items = [(Glyph::Undo, crate::i18n::tr("common_undo"), bar.can_undo), (Glyph::Redo, crate::i18n::tr("common_redo"), bar.can_redo)];
            match GlyphGroup::new(&items).show(ui) {
                Some(0) => out.push(Action::Undo),
                Some(_) => out.push(Action::Redo),
                None => {}
            }
        });
        ui.in_rect("more", more, |ui| more_menu(ui, &bar, menu, out));
    });

    // The zoom buttons: in the bar on a wide window, under it on a phone.
    on_bar(ctx, "zoom", stepper, |ui| {
        let mut step = 0;
        ui.add(Stepper::new(&mut step, -1..=1));
        match step {
            1 => out.push(Action::ZoomIn),
            -1 => out.push(Action::ZoomOut),
            _ => {}
        }
    });
    y + h
}

/// The map's name on a capsule of glass, with the mind map mark before it.
pub(super) fn name_capsule(ui: &mut Ui, rect: Rect, title: &str) {
    let id = ui.make_id("name capsule");
    // It takes the press, so a tap on it is not a tap on the paper below.
    ui.interact(id, rect, Sense::Hover);
    let material = ui.ctx.theme.regular;
    let surface = ui.glass(id, rect, Corner::Capsule, material, true);
    let words = if title.trim().is_empty() { crate::i18n::tr("mindmap_title") } else { title.trim() };
    let size = ui.ctx.theme.body_size + 1.0;
    let room = (rect.width() - 56.0).max(20.0);
    // Kotlin's ClearType.Title: Outfit 700.
    let layout = ui.layout_text(words, &TextStyle::new(size).weight(Weight::Bold).truncate(room));
    glyphs::draw(ui, vec2(rect.min.x + 26.0, rect.center().y), 18.0, Glyph::MindMap, Color::INDIGO);
    ui.painter().text(
        vec2(rect.min.x + 44.0, rect.center().y - layout.size.y * 0.5),
        &layout,
        surface.text_color(),
    );
    if let Some(n) = ui.access(id, Role::Label, rect) {
        n.label(words);
    }
}

/// The More menu: fit, search, the outline, the layout and direction, and the
/// three ways to save (Kotlin's order). Layout and Direction fold it away and
/// open their own list in its place.
fn more_menu(ui: &mut Ui, bar: &Top, state: &mut MenuState, out: &mut Vec<Action>) {
    if let (Some(next), Some(id)) = (state.reopen, state.id)
        && !ui.ctx.popup_open(id)
        && popup_progress(ui.ctx, id) <= 0.001
    {
        state.reopen = None;
        state.mode = next;
        ui.ctx.set_popup(id, true);
        ui.ctx.haptic(Feel::Rise);
    }
    let was_open = state.id.is_some_and(|id| ui.ctx.popup_open(id));
    let mode = state.mode;
    let mut chosen = None;
    let menu = MenuButton::new("").icon(Icon::Ellipsis).menu_width(250.0).show(ui, |ui| match mode {
        MenuMode::Main => {
            let items: [(&str, Icon, Action); 8] = [
                (crate::i18n::tr("mindmap_fit"), Icon::ChevronsUpDown, Action::Fit),
                (crate::i18n::tr("mindmap_search"), Icon::Search, Action::Search),
                (crate::i18n::tr("mindmap_outline"), Icon::Layers, Action::Outline),
                (crate::i18n::tr("mindmap_layout"), Icon::Grid, Action::Layout(bar.layout)),
                (crate::i18n::tr("mindmap_direction"), Icon::Forward, Action::Direction(bar.direction)),
                (crate::i18n::tr("mindmap_save_image"), Icon::Photo, Action::Export("png")),
                (crate::i18n::tr("mindmap_save_pdf"), Icon::Download, Action::Export("pdf")),
                (crate::i18n::tr("mindmap_save_opml"), Icon::Share, Action::Export("opml")),
            ];
            for (k, (label, icon, a)) in items.into_iter().enumerate() {
                if ui.add(MenuItem::new(label).icon(icon)).clicked() {
                    chosen = Some(match k {
                        3 => None,
                        4 => None,
                        _ => Some(a),
                    });
                    if k == 3 {
                        state.reopen = Some(MenuMode::Layout);
                    } else if k == 4 {
                        state.reopen = Some(MenuMode::Direction);
                    }
                }
            }
        }
        MenuMode::Layout => {
            for l in MapLayout::ALL {
                if ui.add(MenuItem::new(l.name()).checked(l == bar.layout)).clicked() {
                    chosen = Some(Some(Action::Layout(l)));
                }
            }
        }
        MenuMode::Direction => {
            for d in Direction::ALL {
                if ui.add(MenuItem::new(d.name()).checked(d == bar.direction)).clicked() {
                    chosen = Some(Some(Action::Direction(d)));
                }
            }
        }
    });
    state.id = Some(menu.id);
    // Opened from its button: its own list.
    if !was_open && ui.ctx.popup_open(menu.id) && state.reopen.is_none() && menu.clicked {
        state.mode = MenuMode::Main;
    }
    if let Some(a) = chosen {
        ui.ctx.set_popup(menu.id, false);
        if let Some(a) = a {
            out.push(a);
        }
    }
}

// ------------------------------------------------------------------ typing

/// Where the parts of the typing bar are, inside its padding.
struct TypingParts {
    field: Rect,
    child: Rect,
    sibling: Rect,
    done: Rect,
}

fn typing_parts(ctx: &Context, inner: Rect, centre: bool) -> TypingParts {
    let button = ctx.theme.control_height;
    let y = inner.center().y - button * 0.5;
    let done = Rect::from_min_size(vec2(inner.max.x - button, y), Vec2::splat(button));
    let mut left = done.min.x - 6.0;
    let sibling = Rect::from_min_size(vec2(left - button, y), Vec2::splat(button));
    if !centre {
        left = sibling.min.x - 6.0;
    }
    let child = Rect::from_min_size(vec2(left - button, y), Vec2::splat(button));
    let field = Rect { min: vec2(inner.min.x - 3.0, y), max: vec2(child.min.x - 8.0, y + button) };
    TypingParts { field, child, sibling, done }
}

/// The typing bar's padding, and how tall it is.
const TYPING_PAD: f32 = 7.0;
const TYPING_H: f32 = 58.0;

fn typing_rect(area: Rect) -> Rect {
    Rect {
        min: vec2(area.min.x + MARGIN, area.max.y - FOOT - TYPING_H),
        max: vec2(area.max.x - MARGIN, area.max.y - FOOT),
    }
}

/// The field, Child, Sibling and Done. Returns whether the field has the
/// keyboard, and the field's id, so the screen can hand it the keyboard.
fn typing_content(
    ui: &mut Ui,
    inner: Rect,
    text: &mut String,
    hint: &str,
    centre: bool,
    out: &mut Vec<Action>,
) -> (bool, Id) {
    let parts = typing_parts(ui.ctx, inner, centre);
    let mut field_state = (false, Id::new("mind map field"));
    ui.in_rect("typing field", parts.field, |ui| {
        let r = ui.add(TextEdit::new(text).hint(hint).frameless().width(parts.field.width()));
        field_state = (r.focused, r.id);
    });
    ui.in_rect("typing child", parts.child, |ui| {
        if ui.add(Button::icon_only(Icon::Plus)).clicked() {
            out.push(Action::Child);
        }
    });
    if !centre {
        ui.in_rect("typing sibling", parts.sibling, |ui| {
            if ui.add(GlyphButton::new(Glyph::RowsAdd, crate::i18n::tr("mindmap_sibling"))).clicked() {
                out.push(Action::Sibling);
            }
        });
    }
    ui.in_rect("typing done", parts.done, |ui| {
        if ui.add(Button::icon_only(Icon::Check).prominent()).clicked() {
            out.push(Action::Done);
        }
    });
    field_state
}

/// The typing bar as it was, drawn still while it fades away.
fn typing_static(ui: &mut Ui, inner: Rect, text: &str, centre: bool) {
    let parts = typing_parts(ui.ctx, inner, centre);
    let ink = ui.surface.text_color();
    let fill = ui.surface.fill_color();
    let size = ui.ctx.theme.body_size;
    let words = ui.layout_text(text, &TextStyle::new(size).truncate(parts.field.width().max(20.0)));
    let accent = ui.ctx.theme.accent;
    let mut p = ui.painter();
    p.text(vec2(parts.field.min.x + 14.0, parts.field.center().y - words.size.y * 0.5), &words, ink);
    p.fill(parts.child, Corner::Capsule, fill);
    p.icon(parts.child.center(), 17.0, Icon::Plus, ink);
    if !centre {
        p.fill(parts.sibling, Corner::Capsule, fill);
    }
    p.fill(parts.done, Corner::Capsule, accent);
    p.icon(parts.done.center(), 17.0, Icon::Check, Color::WHITE);
    if !centre {
        glyphs::draw(ui, parts.sibling.center(), 17.0, Glyph::RowsAdd, ink);
    }
}

// ------------------------------------------------------------------ tools

/// What the tools bar shows of the selected idea.
#[derive(Clone, Debug, PartialEq)]
pub struct Tools {
    pub centre: bool,
    pub has_kids: bool,
    pub folded: bool,
    /// Its colour now, and which of the palette it is, if any.
    pub colour: Color,
    pub palette_slot: Option<usize>,
    /// How its words are set: bold, italic, underline, strike, mark.
    pub set: [bool; 5],
}

#[derive(Clone, Copy, PartialEq)]
enum Tool {
    Child,
    Sibling,
    Edit,
    Style,
    Colour,
    Fold,
    Delete,
}

enum Face {
    Icon(Icon),
    Glyph(Glyph),
}

const CELL: f32 = 60.0;

impl Tools {
    /// The tools shown, in order.
    fn cells(&self) -> Vec<Tool> {
        let mut set = vec![Tool::Child];
        if !self.centre {
            set.push(Tool::Sibling);
        }
        set.push(Tool::Edit);
        set.push(Tool::Style);
        if !self.centre {
            set.push(Tool::Colour);
        }
        if self.has_kids {
            set.push(Tool::Fold);
        }
        if !self.centre {
            set.push(Tool::Delete);
        }
        set
    }
}

const TOOLS_PAD: f32 = 6.0;
const TOOLS_H: f32 = 70.0;

fn tools_rect(area: Rect, t: &Tools) -> Rect {
    // As wide as its tools, but never past the screen: a narrow phone squeezes the cells.
    let w = (CELL * t.cells().len() as f32 + 2.0 * TOOLS_PAD).min((area.width() - 24.0).max(120.0));
    Rect::from_min_size(vec2(area.center().x - w * 0.5, area.max.y - FOOT - TOOLS_H), vec2(w, TOOLS_H))
}

fn face_of(tool: Tool, folded: bool) -> (Face, &'static str) {
    match tool {
        Tool::Child => (Face::Icon(Icon::Plus), crate::i18n::tr("mindmap_child")),
        Tool::Sibling => (Face::Glyph(Glyph::RowsAdd), crate::i18n::tr("mindmap_sibling")),
        Tool::Edit => (Face::Icon(Icon::Pencil), crate::i18n::tr("mindmap_edit")),
        Tool::Colour => (Face::Icon(Icon::Palette), crate::i18n::tr("edit_colour")),
        Tool::Style => (Face::Icon(Icon::Star), crate::i18n::tr("mindmap_style")),
        Tool::Fold if folded => (Face::Icon(Icon::Eye), crate::i18n::tr("mindmap_unfold")),
        Tool::Fold => (Face::Glyph(Glyph::EyeOff), crate::i18n::tr("mindmap_fold")),
        Tool::Delete => (Face::Icon(Icon::Trash), crate::i18n::tr("common_delete")),
    }
}

/// The tools of the selected idea, each in its cell.
fn tools_content(ui: &mut Ui, inner: Rect, t: &Tools, out: &mut Vec<Action>) {
    let cells = t.cells();
    let width = (inner.width() / cells.len() as f32).min(CELL);
    for (k, tool) in cells.iter().enumerate() {
        let cell = Rect::from_min_size(inner.min + vec2(width * k as f32, 0.0), vec2(width, inner.height()));
        let (face, label) = face_of(*tool, t.folded);
        let id = ui.make_id(("tool", k));
        match tool {
            Tool::Colour => colour_cell(ui, cell, label, t, out),
            Tool::Style => style_cell(ui, id, cell, face, label, t, out),
            _ => {
                if cell_button(ui, id, cell, face, label, *tool == Tool::Delete) {
                    out.push(match tool {
                        Tool::Child => Action::Child,
                        Tool::Sibling => Action::Sibling,
                        Tool::Edit => Action::Edit,
                        Tool::Fold => Action::Fold,
                        _ => Action::Delete,
                    });
                }
            }
        }
    }
}

/// The tools as they were, drawn still while they fade away.
fn tools_static(ui: &mut Ui, inner: Rect, t: &Tools) {
    let cells = t.cells();
    let width = (inner.width() / cells.len() as f32).min(CELL);
    for (k, tool) in cells.iter().enumerate() {
        let cell = Rect::from_min_size(inner.min + vec2(width * k as f32, 0.0), vec2(width, inner.height()));
        let (face, label) = face_of(*tool, t.folded);
        let ink = if *tool == Tool::Delete { Color::RED } else { ui.surface.text_color() };
        draw_face(ui, circle_of(cell).center(), 19.0, &face, ink);
        label_of(ui, cell, label, ink.fade(0.85));
    }
}

/// The circle of a tool, in its cell: where its icon goes.
fn circle_of(cell: Rect) -> Rect {
    Rect::from_center_size(vec2(cell.center().x, cell.min.y + 21.0), Vec2::splat(34.0))
}

fn label_of(ui: &mut Ui, cell: Rect, label: &str, color: Color) {
    let size = (ui.ctx.theme.caption_size - 1.0).max(10.0);
    let l = ui.layout_text(label, &TextStyle::new(size).weight(Weight::Medium));
    ui.painter().text(vec2(cell.center().x - l.size.x * 0.5, cell.max.y - l.size.y - 3.0), &l, color);
}

fn draw_face(ui: &mut Ui, at: Vec2, size: f32, face: &Face, color: Color) {
    match face {
        Face::Icon(i) => ui.painter().icon(at, size, *i, color),
        Face::Glyph(g) => glyphs::draw(ui, at, size, *g, color),
    }
}

/// One tool: an icon over its name. Returns `true` when tapped.
fn cell_button(ui: &mut Ui, id: Id, cell: Rect, face: Face, label: &str, danger: bool) -> bool {
    let circle = circle_of(cell);
    let r = ui.interact(id, cell, Sense::Click);
    let gel = PressEffect::update(ui.ctx, &Response { rect: circle, ..r }, 1.0);
    if r.clicked {
        ui.ctx.haptic(if danger { Feel::Reject } else { Feel::Tap });
    }
    if let Some(n) = ui.access(id, Role::Button, cell) {
        n.label(label);
    }
    ui.ctx.focusable(id);
    let ink = if danger { Color::RED } else { ui.surface.text_color() };
    let fill = ui.surface.fill_color();
    ui.painter().fill(gel.rect, Corner::Capsule, fill.fade(gel.hover * 0.8 + gel.amount.max(0.0)));
    draw_face(ui, circle.center(), 19.0 * gel.scale, &face, ink);
    label_of(ui, cell, label, ink.fade(0.85));
    r.clicked
}

/// The id of the Style tool's panel, which closes when the selection moves.
pub fn style_tool() -> Id {
    Id::new("mind map style tool")
}

/// The Style tool and its panel: marks, size and alignment, text colour.
fn style_cell(ui: &mut Ui, id: Id, cell: Rect, face: Face, label: &str, t: &Tools, out: &mut Vec<Action>) {
    let panel = style_tool();
    if cell_button(ui, id, cell, face, label, false) {
        let open = ui.ctx.popup_open(panel);
        ui.ctx.set_popup(panel, !open);
    }
    let mut pick = None;
    popup(ui.ctx, panel, circle_of(cell), 252.0, |ui| {
        ui.spacing = 6.0;
        let ops = [StyleOp::Bold, StyleOp::Italic, StyleOp::Underline, StyleOp::Strike, StyleOp::Mark];
        ui.horizontal(|ui| {
            for (k, (name, op)) in ["B", "I", "U", "S", "Mark"].into_iter().zip(ops).enumerate() {
                if chip(ui, name, t.set[k]) {
                    pick = Some(op);
                }
            }
        });
        ui.horizontal(|ui| {
            for (name, op) in [
                ("A-", StyleOp::Size(false)),
                ("A+", StyleOp::Size(true)),
                ("Left", StyleOp::Align(-1)),
                ("Mid", StyleOp::Align(0)),
                ("Right", StyleOp::Align(1)),
            ] {
                if chip(ui, name, false) {
                    pick = Some(op);
                }
            }
        });
        ui.horizontal(|ui| {
            if chip(ui, crate::i18n::tr("settings_theme_system"), false) {
                pick = Some(StyleOp::Ink(None));
            }
            for k in [0, 1, 3, 6, 7] {
                if swatch(ui, k + 1, None) {
                    pick = Some(StyleOp::Ink(Some(PALETTE[k].to_hex())));
                }
            }
        });
    });
    if let Some(op) = pick {
        out.push(Action::Style(op));
    }
}

/// A small worded button of the style panel, lit when on.
fn chip(ui: &mut Ui, label: &str, on: bool) -> bool {
    let r = ui.allocate_response(vec2(42.0, 38.0), Sense::Click);
    let gel = PressEffect::update(ui.ctx, &r, 1.0);
    if r.clicked {
        ui.ctx.haptic(Feel::Tick);
    }
    if let Some(n) = ui.access(r.id, Role::Button, r.rect) {
        n.label(label);
    }
    ui.ctx.focusable(r.id);
    let fill = ui.surface.fill_color();
    let accent = ui.ctx.theme.accent;
    let ink = if on { Color::WHITE } else { ui.surface.text_color() };
    ui.painter().fill(gel.rect, Corner::Capsule, if on { accent } else { fill });
    let l = ui.layout_text(label, &TextStyle::new(13.0).weight(Weight::Semibold));
    ui.painter().text(gel.rect.center() - l.size * 0.5, &l, ink);
    r.clicked
}

// ------------------------------------------------------------------ search

/// The search field under the top bar, with the count and the arrows.
pub fn search(
    ctx: &mut Context,
    area: Rect,
    query: &mut String,
    focus: &mut bool,
    found: (usize, usize),
    out: &mut Vec<Action>,
) {
    let area = column(area);
    let y = area.min.y + 8.0 + ctx.theme.control_height + 4.0 + 52.0;
    let rect = Rect { min: vec2(area.min.x + MARGIN, y), max: vec2(area.max.x - MARGIN, y + 48.0) };
    on_bar(ctx, "search", rect, |ui| {
        let id = ui.make_id("search glass");
        ui.interact(id, rect, Sense::Hover);
        let material = ui.ctx.theme.regular;
        let surface = ui.glass(id, rect, Corner::Capsule, material, true);
        ui.surface = surface;
        let b = 36.0;
        let button = |k: f32| Rect::from_min_size(vec2(rect.max.x - 6.0 - b * k - 2.0 * (k - 1.0), rect.min.y + 6.0), Vec2::splat(b));
        let field = Rect { min: vec2(rect.min.x + 12.0, rect.min.y + 6.0), max: vec2(button(3.0).min.x - 68.0, rect.max.y - 6.0) };
        ui.in_rect("search field", field, |ui| {
            let r = ui.add(TextEdit::new(query).hint("Search ideas").frameless().width(field.width()));
            if std::mem::take(focus) {
                ui.ctx.set_focus(Some(r.id));
            }
        });
        if !query.trim().is_empty() {
            let words = match found.1 {
                0 => crate::i18n::tr("mindmap_no_matches").to_string(),
                n => format!("{} of {n}", found.0 + 1),
            };
            let l = ui.layout_text(&words, &TextStyle::new(12.0).weight(Weight::Medium));
            let ink = ui.surface.text_color();
            ui.painter().text(vec2(button(3.0).min.x - 6.0 - l.size.x, rect.center().y - l.size.y * 0.5), &l, ink.fade(0.7));
        }
        for (k, icon, a) in [
            (3.0, Icon::ChevronUp, Action::SearchStep(-1)),
            (2.0, Icon::ChevronDown, Action::SearchStep(1)),
            (1.0, Icon::Close, Action::SearchClose),
        ] {
            ui.in_rect(("search button", k as u32), button(k), |ui| {
                if ui.add(Button::icon_only(icon)).clicked() {
                    out.push(a);
                }
            });
        }
    });
}

/// The Colour tool. Lit while its palette is out, which opens out of it as a
/// drop of the idea's colour that melts into glass, as the create menu does
/// out of its +.
fn colour_cell(ui: &mut Ui, cell: Rect, label: &str, t: &Tools, out: &mut Vec<Action>) {
    let id = colour_tool();
    let circle = circle_of(cell);
    let r = ui.interact(id, cell, Sense::Click);
    if r.clicked {
        if ui.ctx.popup_open(id) {
            ui.ctx.set_popup(id, false);
        } else {
            ui.ctx.set_popup(id, true);
            ui.ctx.haptic(Feel::Rise);
            // The palette covers it: no ringing under it.
            PressEffect::settle(ui.ctx, id);
        }
    }
    let expanded = ui.ctx.popup_open(id);
    if let Some(n) = ui.access(id, Role::Button, cell) {
        n.label(label).expanded(expanded);
    }
    ui.ctx.focusable(id);
    let gel = PressEffect::update(ui.ctx, &Response { rect: circle, ..r }, 1.0);
    let progress = popup_progress(ui.ctx, id);
    let lit = ui.ctx.animate_bool(id.with("lit"), expanded, Tuning::SNAP);
    // The drop starts in the idea's colour, and the palette melts out of it.
    ui.ctx.set(id.with("tint"), Some(t.colour));
    let ink = ui.surface.text_color();
    let on_colour = if t.colour.luma() > 0.62 { Color::gray(0.1) } else { Color::WHITE };
    let disc = 1.0 - smoothstep(0.0, 0.3, progress);
    let fill = ui.surface.fill_color();
    ui.painter().fill(gel.rect, Corner::Capsule, fill.fade(gel.hover * 0.8 + gel.amount.max(0.0)));
    ui.painter().fill(gel.rect, Corner::Capsule, t.colour.fade(lit * disc));
    let glyph = ink.lerp(on_colour, lit * disc);
    ui.painter().icon(
        circle.center(),
        19.0 * gel.scale,
        Icon::Palette,
        glyph.fade(1.0 - smoothstep(0.0, 0.22, progress)),
    );
    label_of(ui, cell, label, ink.fade(0.85));

    let mut pick = None;
    let current = t.palette_slot;
    popup(ui.ctx, id, circle, 152.0, |ui| {
        ui.spacing = 8.0;
        for row in 0..3 {
            ui.horizontal(|ui| {
                for col in 0..3 {
                    let k = row * 3 + col;
                    if swatch(ui, k, current) {
                        pick = Some(k);
                    }
                }
            });
        }
    });
    if let Some(k) = pick {
        ui.ctx.set_popup(id, false);
        out.push(Action::Colour(if k == 0 { None } else { Some(k - 1) }));
    }
}

/// One swatch of the palette: slot 0 is the branch's own colour, drawn as the
/// sweep of them all. Returns `true` when tapped.
fn swatch(ui: &mut Ui, k: usize, current: Option<usize>) -> bool {
    let r = ui.allocate_response(Vec2::splat(40.0), Sense::Click);
    let gel = PressEffect::update(ui.ctx, &r, 1.0);
    if r.clicked {
        ui.ctx.haptic(Feel::Tick);
    }
    if let Some(n) = ui.access(r.id, Role::Button, r.rect) {
        n.label(if k == 0 { crate::i18n::tr("mindmap_branch_colour") } else { crate::i18n::tr("edit_colour") });
    }
    ui.ctx.focusable(r.id);
    let on = match current {
        None => k == 0,
        Some(c) => k == c + 1,
    };
    let ink = ui.surface.text_color();
    let disc = gel.rect.shrink(4.0);
    let mut p = ui.painter();
    if k == 0 {
        // The sweep of every colour: a ring of thin wedges, each a little
        // wider than its step so they leave no seam.
        let radius = disc.width() * 0.5;
        let wedges = 48;
        let step = std::f32::consts::TAU / wedges as f32;
        let mut wedge = Path::new();
        wedge.move_to(Vec2::ZERO).arc(Vec2::ZERO, radius, 0.0, step * 1.15).close();
        for i in 0..wedges {
            let t = i as f32 / wedges as f32 * PALETTE.len() as f32;
            let (a, b) = (t.floor() as usize % PALETTE.len(), (t.floor() as usize + 1) % PALETTE.len());
            let colour = PALETTE[a].lerp(PALETTE[b], t.fract());
            let turn = Transform::rotate(step * i as f32).then_translate(disc.center());
            p.fill_path_transformed(&wedge, turn, FillRule::NonZero, colour);
        }
    } else {
        p.fill(disc, Corner::Capsule, PALETTE[k - 1]);
    }
    if on {
        p.stroke(gel.rect.shrink(1.0), Corner::Capsule, 2.0, ink);
    }
    r.clicked
}

// ------------------------------------------------------------------ hint

/// Where the row of Add idea and Fit is: the shape the bar's glass grows out
/// of, or folds back into.
fn hint_row(ctx: &Context, area: Rect) -> Rect {
    let large = ctx.theme.control_height * 1.36;
    Rect::from_center_size(vec2(area.center().x, area.max.y - FOOT - large * 0.5), vec2(250.0, large))
}

/// Nothing selected: how to start, and Add idea. Faded by `opacity`, and
/// moved down by `drop`.
fn hint_content(ctx: &mut Context, area: Rect, opacity: f32, drop: f32, out: &mut Vec<Action>) {
    let large = ctx.theme.control_height * 1.36;
    let row_y = area.max.y - FOOT - large + drop;
    let caption = ctx.theme.caption_size + 1.0;
    let width = (area.width() - 48.0).max(120.0);
    let text_rect =
        Rect { min: vec2(area.min.x + 24.0, row_y - 66.0), max: vec2(area.max.x - 24.0, row_y - 8.0) };
    on_bar(ctx, "hint", text_rect, |ui| {
        ui.opacity = opacity;
        let words =
            crate::i18n::tr("mindmap_hint");
        let style = TextStyle::new(caption).wrap(width).align(TextAlign::Center);
        ui.space((text_rect.height() - 40.0).max(0.0));
        text::on_wallpaper(ui, words, style, 0.78);
    });
    let rect = Rect { min: vec2(area.min.x, row_y), max: vec2(area.max.x, row_y + large) };
    on_bar(ctx, "add idea", rect, |ui| {
        ui.opacity = opacity;
        ui.horizontal_centered(|ui| {
            ui.spacing = 10.0;
            if ui.add(Button::new(crate::i18n::tr("mindmap_add_idea")).icon(Icon::Plus).prominent().large()).clicked() {
                out.push(Action::AddIdea);
            }
            if ui.add(GlyphButton::new(Glyph::Fit, crate::i18n::tr("mindmap_fit")).large()).clicked() {
                out.push(Action::Fit);
            }
        });
    });
}

// ------------------------------------------------------------------ the foot

/// What the bar at the foot showed, kept to be drawn still while it leaves.
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Hint,
    Tools(Tools),
    Typing { centre: bool, text: String },
}

impl Kind {
    /// Whether the bar looks the same as `other`: a change of what a tool
    /// says, or of the words being typed, is not a new bar.
    pub fn same_shape(&self, other: &Kind) -> bool {
        match (self, other) {
            (Kind::Hint, Kind::Hint) => true,
            (Kind::Tools(a), Kind::Tools(b)) => a.cells() == b.cells(),
            (Kind::Typing { centre: a, .. }, Kind::Typing { centre: b, .. }) => a == b,
            _ => false,
        }
    }

    fn rest(&self, area: Rect) -> Option<Rect> {
        match self {
            Kind::Hint => None,
            Kind::Tools(t) => Some(tools_rect(area, t)),
            Kind::Typing { .. } => Some(typing_rect(area)),
        }
    }
}

/// What the bar at the foot shows now, with what it can change.
pub enum Live<'a> {
    Hint,
    Tools(&'a Tools),
    Typing { text: &'a mut String, hint: &'a str, centre: bool },
}

/// The bar at the foot, and the one it is turning into. `t` runs from 0 to 1
/// while it does: one piece of glass changes width, the old content fades out
/// and rises away, and the new fades in as it rises into place.
pub struct Foot<'a> {
    pub now: Live<'a>,
    pub from: Option<&'a Kind>,
    pub t: f32,
}

/// Draws the bar at the foot. Returns whether the typing field has the
/// keyboard, and its id.
pub fn foot(ctx: &mut Context, area: Rect, foot: Foot, out: &mut Vec<Action>) -> (bool, Id) {
    let Foot { now, from, t } = foot;
    let moving = from.is_some();
    let t = t.clamp(0.0, 1.0);
    let incoming = if moving { smoothstep(0.35, 1.0, t) } else { 1.0 };
    let outgoing = 1.0 - smoothstep(0.0, 0.55, t);
    let rise = if moving { (1.0 - t) * 10.0 } else { 0.0 };
    let leave = -6.0 * t;

    let to = match &now {
        Live::Hint => None,
        Live::Tools(tools) => Some(tools_rect(area, tools)),
        Live::Typing { .. } => Some(typing_rect(area)),
    };
    let was = from.and_then(|k| k.rest(area));
    let row = hint_row(ctx, area);
    // The glass: from the old bar's shape to the new one's; out of the row of
    // buttons, or back into it, when one of the two has no glass.
    let (glass, presence) = match (was, to, moving) {
        (_, Some(to), false) => (Some(to), 1.0),
        (Some(was), Some(to), true) => (Some(was.lerp(&to, t)), 1.0),
        (None, Some(to), true) => (Some(row.lerp(&to, t)), smoothstep(0.0, 0.6, t)),
        (Some(was), None, true) => (Some(was.lerp(&row, t)), 1.0 - smoothstep(0.35, 1.0, t)),
        _ => (None, 0.0),
    };

    let arriving_hint = matches!(now, Live::Hint);
    let mut field = (false, Id::new("mind map field"));
    if let Some(glass) = glass {
        let id = Id::new(("mind map bar", "foot"));
        let layer = ctx.layer(id, Order::Bar);
        let rect = glass.snap(ctx.pixels_per_point);
        ctx.interact(id.with("block"), rect, Rect::EVERYTHING, layer, Sense::Hover);
        let mut g = Glass::new(rect, Corner::Capsule, ctx.theme.regular).presence(presence);
        let backdrop = ctx.prepare_glass(id, &mut g, false);
        ctx.painter(layer, Rect::EVERYTHING).glass(&g);
        let surface = backdrop.surface();

        // What is leaving, still, fading and rising away.
        if let Some(kind) = from {
            match kind {
                Kind::Tools(old) => {
                    let inner = tools_rect(area, old).shrink(TOOLS_PAD).translate(vec2(0.0, leave));
                    let mut ui = Ui::new(ctx, layer, id.with("old"), inner);
                    ui.surface = surface;
                    ui.opacity = outgoing;
                    ui.clip = rect;
                    tools_static(&mut ui, inner, old);
                }
                Kind::Typing { centre, text } => {
                    let inner = typing_rect(area).shrink(TYPING_PAD).translate(vec2(0.0, leave));
                    let mut ui = Ui::new(ctx, layer, id.with("old"), inner);
                    ui.surface = surface;
                    ui.opacity = outgoing;
                    ui.clip = rect;
                    typing_static(&mut ui, inner, text, *centre);
                }
                Kind::Hint => {}
            }
        }
        // What is arriving, live, fading in as it rises into place.
        match now {
            Live::Tools(tools) => {
                let inner = tools_rect(area, tools).shrink(TOOLS_PAD).translate(vec2(0.0, rise));
                let mut ui = Ui::new(ctx, layer, id.with("tools"), inner);
                ui.surface = surface;
                ui.opacity = incoming;
                ui.clip = rect;
                tools_content(&mut ui, inner, tools, out);
            }
            Live::Typing { text, hint, centre } => {
                let inner = typing_rect(area).shrink(TYPING_PAD).translate(vec2(0.0, rise));
                let mut ui = Ui::new(ctx, layer, id.with("typing"), inner);
                ui.surface = surface;
                ui.opacity = incoming;
                ui.clip = rect;
                field = typing_content(&mut ui, inner, text, hint, centre, out);
            }
            Live::Hint => {}
        }
    }

    // The row of buttons has no glass of its own to morph: it fades.
    match (arriving_hint, from) {
        (true, _) => hint_content(ctx, area, incoming, rise, out),
        (false, Some(Kind::Hint)) => hint_content(ctx, area, outgoing, leave, &mut Vec::new()),
        _ => {}
    }
    field
}

#[cfg(test)]
mod fit_tests {
    use super::*;

    #[test]
    fn the_tools_never_run_past_a_narrow_screen() {
        let t =
            Tools { centre: false, has_kids: true, folded: false, colour: Color::RED, palette_slot: None, set: [false; 5] };
        for w in [298.0, 320.0, 360.0, 412.0] {
            let area = Rect::from_min_size(Vec2::ZERO, vec2(w, 800.0));
            let r = tools_rect(area, &t);
            assert!(r.min.x >= 11.9 && r.max.x <= w - 11.9, "{w}: {r:?}");
        }
    }
}

#[cfg(test)]
mod column_tests {
    use super::*;

    #[test]
    fn a_phone_keeps_all_of_it_and_a_wide_window_gets_a_centred_column() {
        let phone = Rect::from_min_size(Vec2::ZERO, vec2(412.0, 800.0));
        assert_eq!(column(phone), phone);
        let desktop = Rect::from_min_size(vec2(0.0, 0.0), vec2(1600.0, 900.0));
        let c = column(desktop);
        assert_eq!(c.width(), COLUMN);
        assert_eq!(c.center().x, 800.0);
        assert_eq!((c.min.y, c.max.y), (0.0, 900.0));
    }
}

#[cfg(test)]
mod wide_tests {
    use super::*;
    use crate::shell::Route;
    use crate::soft::Soft;
    use rust_glass::accessibility::Role;

    /// On a tablet and a desktop window every button of the glass sits in the
    /// middle column, none at the far edges of the window.
    #[test]
    fn the_bars_keep_to_a_column_on_wide_windows() {
        for (w, h) in [(820.0, 1180.0), (1280.0, 800.0), (1920.0, 1080.0)] {
            let mut s = Soft::open_sized(Route::MindMap(crate::mock::MapId(1)), vec2(w, h));
            s.wait(120);
            let (lo, hi) = (w * 0.5 - COLUMN * 0.5 - 1.0, w * 0.5 + COLUMN * 0.5 + 1.0);
            let buttons: Vec<_> =
                s.ctx.access_nodes().iter().filter(|n| n.role == Role::Button).map(|n| n.rect).collect();
            assert!(buttons.len() >= 5, "{w}: {} buttons", buttons.len());
            for r in &buttons {
                assert!(w <= COLUMN || (r.min.x >= lo && r.max.x <= hi), "{w}x{h}: {r:?}");
            }
        }
    }
}
