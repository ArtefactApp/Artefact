//! A panel of settings rows: an icon tile, a label with an optional second
//! line, and a chevron or a switch at the end. The tile and the switch are
//! rust-glass's; the row around them is built here because `SettingsRow` has
//! neither a second line, a chevron nor a tappable row.

use std::hash::Hash;

use rust_glass::accessibility::Role;
use rust_glass::context::Cursor;
use rust_glass::prelude::*;

/// The least height of a row, in points.
pub const ROW_MIN: f32 = 52.0;
/// Space at the sides of a row.
pub const PAD: f32 = 16.0;
/// The coloured square that holds a row's icon.
pub const TILE: f32 = 30.0;
/// Where the text of a row starts when it has an icon: the hairlines between
/// rows start there too.
pub const TEXT_AT: f32 = PAD + TILE + 12.0;
/// Width of the switch the library draws.
const SWITCH: Vec2 = Vec2 { x: 60.0, y: 31.0 };
/// Space the chevron takes at the end of a row.
const CHEVRON: f32 = 24.0;
/// Space between the rows and the edge of the panel, above and below.
const PANEL_PAD: f32 = 4.0;
/// Corner radius of the panel.
const RADIUS: f32 = 26.0;

#[derive(Clone, Copy, Default)]
struct Height(f32);

/// Counts the rows of a panel, so the first has no hairline above it.
#[derive(Default)]
pub struct List {
    count: usize,
}

/// What the tile of a row shows: one of the library's icons, or a glyph it
/// has no icon for, drawn here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Glyph {
    Icon(Icon),
    /// A globe: a circle, a meridian and the lines of latitude.
    Globe,
}

impl From<Icon> for Glyph {
    fn from(icon: Icon) -> Self {
        Glyph::Icon(icon)
    }
}

/// What a row shows.
#[derive(Clone, Copy)]
pub struct Row<'a> {
    icon: Option<(Glyph, Color)>,
    label: &'a str,
    note: Option<&'a str>,
    chevron: bool,
    tint: Color,
    muted: bool,
    value: Option<&'a str>,
    checked: bool,
    ink: Option<Color>,
}

impl<'a> Row<'a> {
    pub fn new(label: &'a str) -> Self {
        Self { icon: None, label, note: None, chevron: false, tint: Color::GREEN, muted: false, value: None, checked: false, ink: None }
    }
    /// A white icon on a tile of `color` before the label.
    pub fn icon(mut self, icon: impl Into<Glyph>, color: Color) -> Self {
        self.icon = Some((icon.into(), color));
        self
    }
    /// A white globe on a tile of `color` before the label.
    pub fn globe(mut self, color: Color) -> Self {
        self.icon = Some((Glyph::Globe, color));
        self
    }
    /// A line of small text under the label: a value, or what the row is for.
    pub fn note(mut self, note: &'a str) -> Self {
        self.note = Some(note);
        self
    }
    /// Like [`Self::note`] for an optional line.
    pub fn note_if(mut self, note: Option<&'a str>) -> Self {
        self.note = note.filter(|n| !n.is_empty());
        self
    }
    /// The setting's value, grey at the end of the row (before the chevron).
    pub fn value(mut self, value: &'a str) -> Self {
        self.value = Some(value).filter(|v| !v.is_empty());
        self
    }
    /// The blue tick at the end of the chosen row of a list to pick from.
    pub fn checked(mut self, on: bool) -> Self {
        self.checked = on;
        self
    }
    /// The label in `color`, for a row that is an action (Reset).
    pub fn ink(mut self, color: Color) -> Self {
        self.ink = Some(color);
        self
    }
    /// A chevron at the end: the row opens something.
    pub fn chevron(mut self) -> Self {
        self.chevron = true;
        self
    }
    /// The colour of the switch when on.
    pub fn tint(mut self, color: Color) -> Self {
        self.tint = color;
        self
    }
    /// The label in the secondary colour, for something switched off.
    pub fn muted(mut self, muted: bool) -> Self {
        self.muted = muted;
        self
    }
}

/// A rounded panel the rows of `f` sit on, edge to edge. The panel is the
/// library's card colour, content and not glass.
pub fn panel<R>(ui: &mut Ui, f: impl FnOnce(&mut Ui, &mut List) -> R) -> R {
    let id = ui.next_id();
    let w = ui.available_width();
    let start = ui.next_pos();
    let memo = id.with("height");
    let h = match ui.ctx.try_get::<Height>(memo) {
        Some(h) => h.0,
        None => {
            ui.ctx.request_relayout();
            0.0
        }
    };
    // Reduce Transparency keeps the tone and drops what shows through.
    let solid = ui.ctx.theme.reduce_transparency;
    let fill = if super::clean::on(ui.ctx) {
        super::tone::paper(ui.surface.darkness() > 0.5)
    } else if ui.surface.darkness() > 0.5 {
        Color::gray(0.13).alpha(if solid { 1.0 } else { 0.88 })
    } else {
        Color::white(if solid { 1.0 } else { 0.86 })
    };
    ui.painter().fill(Rect::from_min_size(start, vec2(w, h)), RADIUS.min(h * 0.5), fill);
    let inner = Rect {
        min: start + vec2(0.0, PANEL_PAD),
        max: vec2(start.x + w, ui.max_rect.max.y.max(start.y + PANEL_PAD)),
    };
    let (out, used) = ui.in_rect_sized(id, inner, |ui| {
        ui.spacing = 0.0;
        f(ui, &mut List::default())
    });
    let total = used.y + 2.0 * PANEL_PAD;
    if (total - h).abs() > 0.5 {
        ui.ctx.set(memo, Height(total));
        ui.ctx.request_relayout();
    }
    ui.allocate(vec2(w, total));
    out
}

/// Rows straight on the page, with no panel behind them.
pub fn plain<R>(ui: &mut Ui, f: impl FnOnce(&mut Ui, &mut List) -> R) -> R {
    ui.spacing = 0.0;
    f(ui, &mut List::default())
}

/// The coloured tile of an icon, as `SettingsRow` draws it.
pub fn icon_tile(ui: &mut Ui, center: Vec2, glyph: impl Into<Glyph>, color: Color) {
    let tile = Rect::from_center_size(center, Vec2::splat(TILE));
    let mut p = ui.painter();
    p.gradient(tile, 8.5, color.lerp(Color::WHITE, 0.14), color, vec2(0.0, 1.0));
    match glyph.into() {
        Glyph::Icon(icon) => p.icon(tile.center(), 17.0, icon, Color::WHITE),
        Glyph::Globe => {
            let c = tile.center();
            let white = Color::WHITE;
            p.stroke(Rect::from_center_size(c, Vec2::splat(14.5)), Corner::Capsule, 1.5, white);
            p.stroke(Rect::from_center_size(c, vec2(6.0, 14.5)), Corner::Capsule, 1.4, white);
            p.line(c - vec2(7.2, 0.0), c + vec2(7.2, 0.0), 1.4, white);
            for y in [-3.7, 3.7] {
                p.line(c + vec2(-6.2, y), c + vec2(6.2, y), 1.3, white);
            }
        }
    }
}

impl List {
    /// A row that opens something or does something when tapped.
    pub fn nav(&mut self, ui: &mut Ui, row: Row) -> Response {
        let trailing = if row.chevron { CHEVRON } else { 0.0 } + if row.checked { CHEVRON } else { 0.0 };
        let r = self.frame(ui, &row, trailing);
        if r.clicked {
            ui.ctx.haptic(Feel::Tap);
        }
        if let Some(n) = ui.access(r.id, Role::Button, r.rect) {
            n.label(row.label);
            if row.checked {
                n.selected(true);
            }
        }
        r
    }

    /// A row with a switch. A tap anywhere on the row flips it. Returns
    /// whether the value changed.
    pub fn toggle(&mut self, ui: &mut Ui, row: Row, on: &mut bool) -> bool {
        let from = ui.ctx.access_nodes().len();
        let r = self.frame(ui, &row, SWITCH.x + 12.0);
        let before = *on;
        if r.clicked {
            *on = !*on;
            ui.ctx.haptic(if *on { Feel::ToggleOn } else { Feel::ToggleOff });
        }
        let at = Rect::from_min_size(
            vec2(r.rect.max.x - PAD - SWITCH.x, r.rect.center().y - SWITCH.y * 0.5),
            SWITCH,
        );
        ui.in_rect(r.id.with("switch"), at, |ui| ui.add(Toggle::new(on)));
        ui.ctx.access_label_since(from, row.label);
        before != *on
    }

    /// An empty row `height` tall for the caller to draw in: its rectangle,
    /// with the hairline above it, starting `inset` in, and a press response
    /// over all of it.
    pub fn custom(&mut self, ui: &mut Ui, height: f32, id: impl Hash, inset: f32) -> Response {
        let w = ui.available_width();
        let rect = ui.allocate(vec2(w, height));
        let id = ui.make_id(id);
        let r = ui.interact(id, rect, Sense::Click);
        self.hairline(ui, rect, inset);
        self.count += 1;
        r
    }

    /// Counts a block that is not a row (a picker) as one, so the row after
    /// it has its hairline.
    pub fn block(&mut self) {
        self.count += 1;
    }

    fn hairline(&self, ui: &mut Ui, rect: Rect, inset: f32) {
        if self.count > 0 {
            let line = ui.surface.separator_color();
            let top = Rect { min: rect.min + vec2(inset, 0.0), max: vec2(rect.max.x - PAD, rect.min.y + 1.0) };
            ui.painter().fill(top, 0.0, line);
        }
    }

    /// Lays out and draws everything of a row but its trailing control.
    fn frame(&mut self, ui: &mut Ui, row: &Row, trailing: f32) -> Response {
        let w = ui.available_width();
        let lead = if row.icon.is_some() { TEXT_AT } else { PAD };
        let body = ui.ctx.theme.body_size;
        let caption = ui.ctx.theme.caption_size;
        let room = (w - lead - PAD - trailing).max(40.0);
        let value = row.value.map(|v| ui.layout_text(v, &TextStyle::new(body).truncate(room * 0.48)));
        let text_w = (room - value.as_ref().map_or(0.0, |v| v.size.x + 10.0)).max(40.0);
        let label = ui.layout_text(row.label, &TextStyle::new(body).wrap(text_w).max_lines(2));
        let note = row.note.map(|n| ui.layout_text(n, &TextStyle::new(caption).wrap(text_w).max_lines(2)));
        let text_h = label.size.y + note.as_ref().map_or(0.0, |n| n.size.y + 2.0);
        let height = ROW_MIN.max(text_h + 22.0);
        let r = ui.allocate_response(vec2(w, height), Sense::Click);
        ui.ctx.focusable(r.id);
        if r.hovered {
            ui.ctx.cursor = Cursor::Pointer;
        }
        let held = ui.ctx.animate_bool(r.id.with("held"), r.held, Tuning::SNAP);
        let hover = ui.ctx.animate_bool(r.id.with("hover"), r.hovered && !r.held, Tuning::SNAP);
        let (ink, soft, faint) =
            (ui.surface.text_color(), ui.surface.secondary_color(), ui.surface.tertiary_color());
        let fill = ui.surface.fill_color();
        ui.painter().fill(r.rect.shrink2(vec2(6.0, 1.0)), 14.0, fill.fade(held * 1.0 + hover * 0.5));
        self.hairline(ui, r.rect, lead);
        let c = r.rect.center();
        if let Some((icon, color)) = row.icon {
            icon_tile(ui, vec2(r.rect.min.x + PAD + TILE * 0.5, c.y), icon, color);
        }
        let top = c.y - text_h * 0.5;
        let mut p = ui.painter();
        let label_ink = row.ink.unwrap_or(if row.muted { soft } else { ink });
        p.text(vec2(r.rect.min.x + lead, top), &label, label_ink);
        if let Some(v) = &value {
            let right = r.rect.max.x - PAD - trailing;
            p.text(vec2(right - v.size.x, c.y - v.size.y * 0.5), v, soft);
        }
        if row.checked {
            let x = r.rect.max.x - PAD - 8.0 - if row.chevron { CHEVRON } else { 0.0 };
            p.icon(vec2(x, c.y), 18.0, Icon::Check, Color::BLUE);
        }
        if let Some(n) = &note {
            p.text(vec2(r.rect.min.x + lead, top + label.size.y + 2.0), n, soft);
        }
        if row.chevron {
            p.icon(vec2(r.rect.max.x - PAD - 4.0, c.y), 14.0, Icon::ChevronRight, faint);
        }
        ui.focus_ring(r.id, r.rect.shrink2(vec2(6.0, 1.0)), 14.0);
        self.count += 1;
        r
    }
}
