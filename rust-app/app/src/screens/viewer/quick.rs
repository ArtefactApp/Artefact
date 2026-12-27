//! The bottom dock: the reader's tools as glyphs on one capsule of glass
//! (a button group), and the blue More tools button, whose menu holds every
//! other tool and Customize toolbar. A tapped tool lights up for a moment.

use rust_glass::accessibility::Role;
use rust_glass::context::Cursor;
use rust_glass::motion::glass;
use rust_glass::prelude::*;
use rust_glass::widgets::press::PressEffect;

use super::bars::{self, Action};
use super::icons::{self, Glyph};
use crate::mock::DocKind;

/// A tool of the dock or of More tools.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum QuickTool {
    Edit,
    Comment,
    Highlight,
    Draw,
    FillSign,
    Export,
    Combine,
    Compress,
    Protect,
    Organize,
    Crop,
    Ocr,
    Create,
    Text,
    Scan,
    ReadAloud,
    Present,
    ExportPdf,
    SaveAs,
    Print,
    Measure,
    AddLink,
}

/// The fixed groups of More tools, in the order they show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    EditAndMarkUp,
    Pages,
    Convert,
    Security,
    /// Tools without a group (Read aloud, Print...).
    Other,
}

impl Group {
    pub fn label(self) -> &'static str {
        match self {
            Group::EditAndMarkUp => "Edit and mark up",
            Group::Pages => "Pages",
            Group::Convert => "Convert",
            Group::Security => "Security",
            Group::Other => "",
        }
    }
}

impl QuickTool {
    pub fn group(self) -> Group {
        use QuickTool::*;
        match self {
            Edit | Comment | Highlight | Draw | FillSign | Text | Measure | AddLink => Group::EditAndMarkUp,
            Combine | Organize | Crop | Create | Scan => Group::Pages,
            Export | Compress | Ocr => Group::Convert,
            Protect => Group::Security,
            _ => Group::Other,
        }
    }

    /// The tool's own colour (Kotlin `ToolHues`).
    pub fn hue(self) -> Color {
        use QuickTool::*;
        Color::hex(match self {
            Combine | Protect => 0x8F8CF5,
            Compress | Scan => 0x3CC8C2,
            Organize => 0x9FD848,
            Crop | ReadAloud | Present | Measure => 0x6E9BF2,
            Ocr => 0x5BCB6B,
            Create | Export | ExportPdf | SaveAs | Print => 0xF2615C,
            Text | Comment | Highlight => 0xF2A93B,
            Edit | AddLink => 0xEC5BA6,
            Draw | FillSign => 0x9B7CF2,
        })
    }

    pub fn glyph(self) -> Glyph {
        match self {
            QuickTool::Edit => Glyph::FilePen,
            QuickTool::Comment => Glyph::Comment,
            QuickTool::Highlight => Glyph::Highlighter,
            QuickTool::Draw => Glyph::Pen,
            QuickTool::FillSign => Glyph::Signature,
            QuickTool::Export => Glyph::FileOutput,
            QuickTool::Combine => Glyph::Combine,
            QuickTool::Compress => Glyph::Archive,
            QuickTool::Protect => Glyph::Lock,
            QuickTool::Organize => Glyph::Grid,
            QuickTool::Crop => Glyph::Crop,
            QuickTool::Ocr => Glyph::ScanText,
            QuickTool::Create => Glyph::FilePlus,
            QuickTool::Text => Glyph::Type,
            QuickTool::Scan => Glyph::Camera,
            QuickTool::ReadAloud => Glyph::Speech,
            QuickTool::Present => Glyph::Presentation,
            QuickTool::ExportPdf => Glyph::FileOutput,
            QuickTool::SaveAs => Glyph::SaveAs,
            QuickTool::Print => Glyph::Printer,
            QuickTool::Measure => Glyph::Ruler,
            QuickTool::AddLink => Glyph::Link,
        }
    }

    /// What a screen reader says on the dock.
    pub fn label(self) -> &'static str {
        match self {
            QuickTool::Edit => "Edit PDF",
            QuickTool::Comment => "Comment",
            QuickTool::Highlight => "Highlight",
            QuickTool::Draw => "Draw",
            QuickTool::FillSign => "Fill & Sign",
            QuickTool::Export => "Export PDF",
            QuickTool::Combine => "Combine",
            QuickTool::Compress => "Compress",
            QuickTool::Protect => "Encryption",
            QuickTool::Organize => "Organize",
            QuickTool::Crop => "Crop",
            QuickTool::Ocr => "Recognize",
            QuickTool::Create => "Create PDF",
            QuickTool::Text => "Add text",
            QuickTool::Scan => "Scan",
            QuickTool::ReadAloud => "Read aloud",
            QuickTool::Present => "Present",
            QuickTool::ExportPdf => "Export as PDF",
            QuickTool::SaveAs => "Save as",
            QuickTool::Print => "Print",
            QuickTool::Measure => "Measure",
            QuickTool::AddLink => "Add link",
        }
    }

    /// The name in menus.
    pub fn title(self) -> &'static str {
        match self {
            QuickTool::Combine => "Combine files",
            QuickTool::Compress => "Compress PDF",
            QuickTool::Organize => "Organize pages",
            QuickTool::Crop => "Crop pages",
            QuickTool::Ocr => "Recognize text",
            QuickTool::Text => "Text",
            other => other.label(),
        }
    }

    /// The nearest icon of the library, for menu rows.
    pub fn icon(self) -> Icon {
        match self {
            QuickTool::Edit => Icon::Pencil,
            QuickTool::Comment => Icon::Mail,
            QuickTool::Highlight => Icon::Palette,
            QuickTool::Draw => Icon::Pencil,
            QuickTool::FillSign => Icon::Check,
            QuickTool::Export | QuickTool::ExportPdf => Icon::Share,
            QuickTool::Combine => Icon::Copy,
            QuickTool::Compress => Icon::Drop,
            QuickTool::Protect => Icon::Eye,
            QuickTool::Organize => Icon::Grid,
            QuickTool::Crop => Icon::Window,
            QuickTool::Ocr => Icon::Search,
            QuickTool::Create => Icon::Plus,
            QuickTool::Text => Icon::Keyboard,
            QuickTool::Scan => Icon::Camera,
            QuickTool::ReadAloud => Icon::Volume,
            QuickTool::Present => Icon::Play,
            QuickTool::SaveAs => Icon::Folder,
            QuickTool::Print => Icon::Download,
            QuickTool::Measure => Icon::Sliders,
            QuickTool::AddLink => Icon::Link,
        }
    }

    /// An annotation tool: it opens on the page (the annotate module).
    pub fn on_page(self) -> bool {
        matches!(
            self,
            QuickTool::Edit
                | QuickTool::Comment
                | QuickTool::Highlight
                | QuickTool::Draw
                | QuickTool::FillSign
                | QuickTool::Text
        )
    }
}

/// The PDF dock, as the Kotlin app ships it.
pub const PDF_BAR: [QuickTool; 5] =
    [QuickTool::Edit, QuickTool::Comment, QuickTool::Highlight, QuickTool::Draw, QuickTool::FillSign];
/// The rest of the PDF tools, in More tools.
pub const PDF_MORE: [QuickTool; 14] = [
    QuickTool::Export,
    QuickTool::Combine,
    QuickTool::Compress,
    QuickTool::Protect,
    QuickTool::Organize,
    QuickTool::Crop,
    QuickTool::Ocr,
    QuickTool::Create,
    QuickTool::Text,
    QuickTool::Scan,
    QuickTool::ReadAloud,
    QuickTool::Print,
    QuickTool::Measure,
    QuickTool::AddLink,
];
pub const WORD_BAR: [QuickTool; 5] =
    [QuickTool::Edit, QuickTool::ReadAloud, QuickTool::ExportPdf, QuickTool::SaveAs, QuickTool::Print];
pub const SLIDES_BAR: [QuickTool; 5] =
    [QuickTool::Present, QuickTool::ReadAloud, QuickTool::ExportPdf, QuickTool::SaveAs, QuickTool::Print];

/// The dock of a document of `kind`.
pub fn bar_for(kind: DocKind) -> &'static [QuickTool] {
    match kind {
        DocKind::Slides => &SLIDES_BAR,
        DocKind::Word | DocKind::Text => &WORD_BAR,
        _ => &PDF_BAR,
    }
}

/// How many tools fit on the dock at `width` points.
pub fn slots(width: f32) -> usize {
    if width >= 768.0 {
        8
    } else if width >= 460.0 {
        6
    } else {
        5
    }
}

/// The dock's row and its parts.
pub const DOCK_H: f32 = 76.0;
const CAPSULE_H: f32 = 60.0;
const WRENCH: f32 = 52.0;
const DISC: f32 = 42.0;
/// How long a tapped tool stays lit, in seconds.
const LIT: f64 = 0.42;

/// What the dock remembers.
#[derive(Default)]
pub struct Dock {
    /// Names under the icons (Settings: Toolbar labels).
    pub labels: bool,
    lit: Option<(QuickTool, f64)>,
}

/// Draws the dock `shown` (0 away, 1 in place) at the foot of `area`.
pub fn dock(
    ctx: &mut Context,
    area: Rect,
    shown: f32,
    tools: &[QuickTool],
    more: &[QuickTool],
    customize: bool,
    state: &mut Dock,
    out: &mut Vec<Action>,
) {
    if shown <= 0.002 {
        return;
    }
    let row = Rect { min: vec2(area.min.x, area.max.y - DOCK_H), max: area.max };
    let away = (1.0 - shown).max(0.0);
    let over = (shown - 1.0).max(0.0) * 10.0;
    let below = ctx.screen.max.y - area.max.y;
    let offset = vec2(0.0, away * (DOCK_H + below) * 0.8 - over);
    ctx.cached_layer("viewer dock", offset, shown.clamp(0.0, 1.0), |ctx| {
        let id = Id::new("viewer dock");
        let layer = ctx.layer(id, Order::Bar);
        let mut ui = Ui::new(ctx, layer, id, row);
        dock_row(&mut ui, row, tools, more, customize, state, out);
    });
}

fn dock_row(
    ui: &mut Ui,
    row: Rect,
    tools: &[QuickTool],
    more: &[QuickTool],
    customize: bool,
    state: &mut Dock,
    out: &mut Vec<Action>,
) {
    let now = ui.ctx.time;
    let cy = row.center().y;
    let slots = slots(ui.ctx.screen.width());
    let shown = &tools[..tools.len().min(slots)];
    let overflow = &tools[shown.len()..];
    let has_more = !overflow.is_empty() || !more.is_empty() || customize;
    let wrench = Rect::from_center_size(vec2(row.max.x - bars::SIDE - WRENCH * 0.5, cy), Vec2::splat(WRENCH));
    let right = if has_more { wrench.min.x - 10.0 } else { row.max.x - bars::SIDE };
    let capsule = Rect {
        min: vec2(row.min.x + bars::SIDE, cy - CAPSULE_H * 0.5),
        max: vec2(right, cy + CAPSULE_H * 0.5),
    };

    // The tools on one capsule: each cell presses on its own, the capsule
    // swells around the pressed one, as the library's button group does.
    let id = ui.make_id("tools");
    let n = shown.len().max(1) as f32;
    let inner = capsule.shrink2(vec2(6.0, 0.0));
    let cell = inner.width() / n;
    let mut bar = capsule;
    let mut press: f32 = 0.0;
    let mut gels = Vec::with_capacity(shown.len());
    for (i, tool) in shown.iter().enumerate() {
        let r =
            Rect::from_min_size(vec2(inner.min.x + cell * i as f32, capsule.min.y), vec2(cell, CAPSULE_H));
        let res = ui.interact(id.with(i), r, Sense::Click);
        if let Some(node) = ui.access(res.id, Role::Button, r) {
            node.label(tool.label());
        }
        ui.ctx.focusable(res.id);
        if res.hovered {
            ui.ctx.cursor = Cursor::Pointer;
        }
        if res.clicked {
            ui.ctx.haptic(Feel::Tap);
            state.lit = Some((*tool, now));
            out.push(Action::Tool(*tool));
        }
        let g = PressEffect::update(ui.ctx, &res, 1.0);
        press = press.max(g.amount);
        if g.amount.abs() > 0.001 {
            bar = bar.union(g.rect.shrink2(vec2(0.0, 1.0)));
        }
        gels.push(g);
    }
    // Clean: Kotlin's floating panel is a rounded rectangle, not a capsule.
    let corner: Corner =
        if crate::kit::clean::on(ui.ctx) { 16.0.into() } else { Corner::Capsule };
    let mut g = Glass::new(bar, corner, ui.ctx.theme.regular);
    let a = ui.ctx.prepare_glass(id, &mut g, true);
    g.brightness = 0.02 * press;
    g.glow = gels.iter().filter_map(|g| g.glow).max_by(|a, b| a.1.total_cmp(&b.1));
    ui.painter().glass(&g);
    let ink = a.surface().text_color();
    let settle = ui.ctx.tuning(glass::settle(&ui.ctx.motion()));
    for (i, tool) in shown.iter().enumerate() {
        let on = state.lit.is_some_and(|(t, at)| t == *tool && now - at < LIT);
        let lit = ui.ctx.animate_bool(id.with(("lit", i)), on, settle);
        let c = gels[i].rect.center();
        if lit > 0.001 {
            ui.painter().fill(
                Rect::from_center_size(c, Vec2::splat(DISC * gels[i].scale)),
                Corner::Capsule,
                Color::BLUE.fade(lit),
            );
        }
        // A held tool's glyph sinks to 0.86, back to full when let go.
        let held = ui.ctx.animate_bool(id.with(("held", i)), gels[i].amount > 0.001, Tuning::new(0.18, 1.0));
        icons::draw(ui, c, 23.0 * gels[i].scale * (1.0 - 0.14 * held), tool.glyph(), ink.lerp(Color::WHITE, lit), 0.0);
    }
    if let Some((_, at)) = state.lit {
        if now - at < LIT {
            ui.ctx.request_repaint_after(std::time::Duration::from_secs_f64(LIT - (now - at) + 0.001));
        } else {
            state.lit = None;
        }
    }

    if has_more {
        ui.in_rect("more tools", wrench, |ui| {
            let saved = ui.ctx.theme.control_height;
            ui.ctx.theme.control_height = WRENCH;
            let mut chosen = None;
            let m = bars::glyph_menu(
                ui,
                Glyph::Wrench,
                Some(Color::BLUE),
                260.0,
                std::f32::consts::FRAC_PI_4,
                |ui| {
                    // In the groups' fixed order, whatever order they are kept in.
                    let mut rows: Vec<QuickTool> = overflow.iter().chain(more.iter()).copied().collect();
                    rows.sort_by_key(|t| t.group());
                    let mut last = None;
                    for t in rows {
                        if last != Some(t.group()) && !t.group().label().is_empty() {
                            let sec = ui.surface.secondary_color();
                            ui.space(4.0);
                            ui.styled_text(t.group().label(), TextStyle::new(12.0).weight(Weight::Semibold), sec);
                        }
                        last = Some(t.group());
                        if ui.add(MenuItem::new(t.title()).icon(t.icon())).clicked() {
                            chosen = Some(Action::Tool(t));
                        }
                    }
                    if customize && ui.add(MenuItem::new("Customize toolbar").icon(Icon::Sliders)).clicked() {
                        chosen = Some(Action::Customize);
                    }
                },
            );
            ui.ctx.theme.control_height = saved;
            if let Some(a) = chosen {
                ui.ctx.set_popup(m.id, false);
                out.push(a);
            }
        });
    }
}
