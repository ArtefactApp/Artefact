//! The two pictures on the desk's "Files" and "Pdf" cards, drawn as vector
//! paths with a little glass: a folder whose frosted front lets its sheets
//! show through, and a document with a folded corner and a PDF tag.
//!
//! Each picture is built once, on first use, in a frame of [`W`] by 64
//! points whose top left sits at [`origin`]; a frame draws it with a
//! translation only, so the paths are rasterized once and moved.

use crate::i18n::tr;
use std::f32::consts::{FRAC_PI_2, PI};

use rust_glass::Painter;
use rust_glass::paint::Feather;
use rust_glass::path::{FillRule, LineCap, LineJoin, Path, Stroke, Transform};
use rust_glass::prelude::*;

use crate::kit::fonts::Face;

/// Width of the frame a picture is drawn in; it is 64 points tall.
const W: f32 = 88.0;

/// Where the frame of a card's picture starts: at the card's top right, where
/// the two papers it replaces sat.
fn origin(card: Rect) -> Vec2 {
    vec2(card.max.x - 13.0 - W, card.min.y + 15.0)
}

/// Adds a closed rounded rectangle with circular corners to `p`.
fn push_rrect(p: &mut Path, r: Rect, radius: f32) {
    let k = radius.min(r.width() * 0.5).min(r.height() * 0.5);
    p.move_to(vec2(r.min.x, r.min.y + k))
        .arc(vec2(r.min.x + k, r.min.y + k), k, PI, FRAC_PI_2)
        .arc(vec2(r.max.x - k, r.min.y + k), k, PI * 1.5, FRAC_PI_2)
        .arc(vec2(r.max.x - k, r.max.y - k), k, 0.0, FRAC_PI_2)
        .arc(vec2(r.min.x + k, r.max.y - k), k, FRAC_PI_2, FRAC_PI_2)
        .close();
}

fn rrect(r: Rect, radius: f32) -> Path {
    let mut p = Path::new();
    push_rrect(&mut p, r, radius);
    p
}

fn fill(p: &mut Painter, path: &Path, at: Transform, color: Color) {
    p.fill_path_transformed(path, at, FillRule::NonZero, color);
}

fn hairline() -> Stroke {
    Stroke::new(0.8).join(LineJoin::Round)
}

// ------------------------------------------------------------------ files

/// A sheet in the folder: its outline and text, drawn about its bottom
/// centre and turned and moved into place by `at`.
struct Sheet {
    body: Path,
    text: Path,
    at: Transform,
}

impl Sheet {
    /// A sheet `w` by `h` standing on `pivot`, turned by `angle`, with a
    /// heading of `heading` points and `lines` lines of text.
    fn new(pivot: Vec2, angle: f32, w: f32, h: f32, heading: f32, lines: usize) -> Sheet {
        let left = -w * 0.5;
        let body = rrect(Rect::from_min_size(vec2(left, -h), vec2(w, h)), 4.0);
        let mut text = Path::new();
        let top = -h + 7.0;
        push_rrect(&mut text, Rect::from_min_size(vec2(left + 6.0, top), vec2(heading, 3.4)), 1.7);
        for i in 0..lines {
            let width = if i + 1 == lines { (w - 12.0) * 0.6 } else { w - 12.0 };
            let y = top + 8.0 + i as f32 * 5.4;
            push_rrect(&mut text, Rect::from_min_size(vec2(left + 6.0, y), vec2(width, 2.2)), 1.1);
        }
        Sheet { body, text, at: Transform::rotate(angle).then_translate(pivot) }
    }
}

struct Files {
    /// The tab of the back panel.
    tab: Path,
    /// The back panel's body, and the front panel.
    back: Rect,
    front: Rect,
    /// Where the sheets stand, back to front.
    sheets: [Sheet; 3],
    /// The lit top edge of the front panel, and of the back panel.
    front_edge: Path,
    back_edge: Path,
    pen: Stroke,
    edge_pen: Stroke,
}

const FRONT_RADIUS: f32 = 10.0;

impl Files {
    fn new() -> Files {
        let back = Rect::from_min_size(vec2(2.0, 16.0), vec2(84.0, 44.0));
        let front = Rect::from_min_size(vec2(2.0, 32.0), vec2(84.0, 28.0));
        // The tab rises from the back panel's top left and slopes down into
        // its top edge.
        let mut tab = Path::new();
        tab.move_to(vec2(2.0, 20.0))
            .line_to(vec2(2.0, 12.5))
            .arc(vec2(7.5, 12.5), 5.5, PI, FRAC_PI_2)
            .line_to(vec2(24.0, 7.0))
            .cubic_to(vec2(29.5, 7.0), vec2(30.5, 16.0), vec2(36.0, 16.0))
            .line_to(vec2(39.0, 16.0))
            .line_to(vec2(39.0, 20.0))
            .close();
        let mut back_edge = Path::new();
        back_edge
            .move_to(vec2(3.0, 19.0))
            .line_to(vec2(3.0, 12.5))
            .arc(vec2(7.5, 12.5), 4.5, PI, FRAC_PI_2)
            .line_to(vec2(24.0, 8.0))
            .cubic_to(vec2(29.0, 8.0), vec2(31.0, 17.0), vec2(37.0, 17.0))
            .line_to(vec2(77.0, 17.0))
            .arc(vec2(77.0, 25.0), 8.0, -FRAC_PI_2, FRAC_PI_2 * 0.8);
        // The front edge follows the panel's top: the corners, a little way
        // down, and the straight line between.
        let r = FRONT_RADIUS - 0.6;
        let (x0, x1, y) = (front.min.x + 0.6, front.max.x - 0.6, front.min.y + 0.6);
        let mut front_edge = Path::new();
        front_edge.arc(vec2(x0 + r, y + r), r, PI * 1.2, PI * 0.3).line_to(vec2(x1 - r, y)).arc(
            vec2(x1 - r, y + r),
            r,
            PI * 1.5,
            PI * 0.3,
        );
        let deg = PI / 180.0;
        Files {
            tab,
            back,
            front,
            sheets: [
                Sheet::new(vec2(40.0, 57.0), -7.0 * deg, 34.0, 50.0, 11.0, 2),
                Sheet::new(vec2(62.0, 57.0), 7.0 * deg, 34.0, 50.0, 11.0, 2),
                Sheet::new(vec2(51.0, 57.0), -deg, 38.0, 53.0, 15.0, 3),
            ],
            front_edge,
            back_edge,
            pen: hairline(),
            edge_pen: Stroke::new(1.2).cap(LineCap::Round).join(LineJoin::Round),
        }
    }
}

thread_local! {
    static FILES: Files = Files::new();
    static PDF: Pdf = Pdf::new();
}

/// The "Files" card's picture: a folder with sheets sticking out of it and a
/// frosted glass front.
pub fn files(ui: &mut Ui, key: &str, card: Rect) {
    let dark = ui.ctx.theme.dark;
    let o = origin(card);
    let at = Transform::translate(o);
    let id = ui.make_id(("desk art", key));
    // The glass of the front: the theme's, bent less since it is small, and
    // tinted like the folder.
    let mut glass = ui.ctx.theme.regular;
    glass.refraction = 3.5;
    glass.depth = 4.0;
    glass.outer_refraction = 0.8;
    glass.outer_depth = 1.2;
    glass.blur = 2.2;
    glass.saturation = 1.3;
    glass.light_range = (0.40, 1.0);
    glass.shadow = 0.0;
    glass.tint = Some(if dark { Color::hex(0xFFAE24).alpha(0.50) } else { Color::hex(0xFFBC3A).alpha(0.50) });
    let (top, bottom) = if dark {
        (Color::hex(0xC99320), Color::hex(0x9B6C12))
    } else {
        (Color::hex(0xF7C95A), Color::hex(0xE3A634))
    };
    // Paper, from the sheet at the back to the one in front.
    let paper = if dark {
        [Color::gray(0.60), Color::gray(0.78), Color::gray(0.95)]
    } else {
        [Color::hex(0xF4E6B6), Color::hex(0xFBF1CE), Color::WHITE]
    };
    let ink = if dark { Color::black(0.16) } else { Color::hex(0x8A6A20).alpha(0.20) };
    FILES.with(|a| {
        let mut p = ui.painter();
        // The folder's shadow on the card, then the back panel.
        p.shadow(
            a.back.translate(o + vec2(0.0, 5.0)),
            9.0,
            9.0,
            Color::hex(if dark { 0x000000 } else { 0x8A5A00 }).alpha(if dark { 0.40 } else { 0.30 }),
        );
        p.gradient(a.back.translate(o), Corner::Circular(9.0), top, bottom, vec2(0.0, 1.0));
        fill(&mut p, &a.tab, at, top);
        p.stroke_path_transformed(
            &a.back_edge,
            at,
            &a.edge_pen,
            Color::white(if dark { 0.22 } else { 0.55 }),
        );
        // The sheets, fanned.
        for (sheet, color) in a.sheets.iter().zip(paper) {
            let t = sheet.at.then_translate(o);
            fill(&mut p, &sheet.body, t, color);
            fill(&mut p, &sheet.text, t, ink);
            p.stroke_path_transformed(&sheet.body, t, &a.pen, Color::black(if dark { 0.25 } else { 0.10 }));
        }
        // The front panel's edge shades what it holds just above it.
        let band = Rect::from_min_size(vec2(a.front.min.x, a.front.min.y - 9.0), vec2(a.front.width(), 10.0));
        p.gradient(
            band.translate(o),
            0.0,
            Color::black(0.0),
            Color::black(if dark { 0.34 } else { 0.16 }),
            vec2(0.0, 1.0),
        );
        // The front panel: frosted glass over all of it.
        let front = a.front.translate(o);
        // Part of the card: kept as it is under Experimental liquid glass.
        ui.glass_element(id, Glass::new(front, Corner::Circular(FRONT_RADIUS), glass).classic(), false);
        let mut p = ui.painter();
        // Bright frosted glass hides what is behind it, so on light the
        // sheets are drawn once more, faintly, inside the panel.
        if !dark {
            let inside = p.add_mask(front, Corner::Circular(FRONT_RADIUS), false, Feather::default());
            p.with_mask(inside, |p| {
                for (sheet, _) in a.sheets.iter().zip(paper) {
                    let t = sheet.at.then_translate(o);
                    fill(p, &sheet.body, t, Color::white(0.26));
                    fill(p, &sheet.text, t, ink.fade(0.5));
                }
            });
        }
        // Lit from above: a pale sheen at the top, a deeper amber at the foot.
        p.gradient(
            front,
            Corner::Circular(FRONT_RADIUS),
            Color::white(if dark { 0.16 } else { 0.34 }),
            Color::hex(if dark { 0xE09A1A } else { 0xF2A71F }).alpha(if dark { 0.34 } else { 0.40 }),
            vec2(0.0, 1.0),
        );
        p.stroke_path_transformed(
            &a.front_edge,
            at,
            &a.edge_pen,
            Color::white(if dark { 0.55 } else { 0.95 }),
        );
        p.stroke(
            front.shrink(0.4),
            Corner::Circular(FRONT_RADIUS),
            0.8,
            Color::black(if dark { 0.30 } else { 0.07 }),
        );
    });
}

// -------------------------------------------------------------------- pdf

struct Pdf {
    /// The front page, with its top right corner cut, and the corner turned
    /// down.
    page: Path,
    page_rect: Rect,
    fold: Path,
    fold_shadow: Path,
    /// The heading bar and the lines of text of the front page.
    heading: Path,
    lines: Path,
    /// The page behind: its body, text, and where it stands.
    back: Path,
    back_rect: Rect,
    back_text: Path,
    back_at: Transform,
    tag: Rect,
    pen: Stroke,
}

impl Pdf {
    fn new() -> Pdf {
        let (px, py, pw, ph, r, f) = (30.0, 2.0, 50.0, 60.0, 6.0, 15.0);
        let mut page = Path::new();
        page.move_to(vec2(px + r, py))
            .line_to(vec2(px + pw - f, py))
            .line_to(vec2(px + pw, py + f))
            .arc(vec2(px + pw - r, py + ph - r), r, 0.0, FRAC_PI_2)
            .arc(vec2(px + r, py + ph - r), r, FRAC_PI_2, FRAC_PI_2)
            .arc(vec2(px + r, py + r), r, PI, FRAC_PI_2)
            .close();
        // The turned corner: a triangle, its square corner softened.
        let (ax, ay) = (px + pw - f, py);
        let mut fold = Path::new();
        fold.move_to(vec2(ax, ay))
            .line_to(vec2(ax, ay + f - 3.0))
            .quad_to(vec2(ax, ay + f), vec2(ax + 3.0, ay + f))
            .line_to(vec2(ax + f, ay + f))
            .close();
        let mut fold_shadow = Path::new();
        fold_shadow
            .move_to(vec2(ax + 1.0, ay + 3.0))
            .line_to(vec2(ax + 1.4, ay + f + 1.4))
            .line_to(vec2(ax + f - 2.0, ay + f + 1.4))
            .close();
        let mut heading = Path::new();
        push_rrect(&mut heading, Rect::from_min_size(vec2(px + 8.0, py + 10.0), vec2(20.0, 4.6)), 2.3);
        let mut lines = Path::new();
        for (i, w) in [34.0, 34.0, 34.0, 19.0].into_iter().enumerate() {
            let y = py + 21.0 + i as f32 * 6.2;
            push_rrect(&mut lines, Rect::from_min_size(vec2(px + 8.0, y), vec2(w, 2.7)), 1.35);
        }
        // The page behind, turned about its middle.
        let back_rect = Rect::from_min_size(vec2(13.0, 6.0), vec2(44.0, 54.0));
        let mut back_text = Path::new();
        push_rrect(&mut back_text, Rect::from_min_size(vec2(13.0 + 7.0, 6.0 + 10.0), vec2(14.0, 4.0)), 2.0);
        for i in 0..4 {
            let y = 6.0 + 19.0 + i as f32 * 6.0;
            push_rrect(&mut back_text, Rect::from_min_size(vec2(13.0 + 7.0, y), vec2(28.0, 2.5)), 1.25);
        }
        Pdf {
            page,
            page_rect: Rect::from_min_size(vec2(px, py), vec2(pw, ph)),
            fold,
            fold_shadow,
            heading,
            lines,
            back: rrect(back_rect, 6.0),
            back_rect,
            back_text,
            back_at: Transform::rotate_about(back_rect.center() + vec2(0.0, 8.0), -9.0 * PI / 180.0),
            tag: Rect::from_min_size(vec2(55.0, 46.0), vec2(30.0, 14.5)),
            pen: hairline(),
        }
    }
}

/// The "Pdf" card's picture: a document with a folded corner and a PDF tag,
/// a second page tucked behind it.
pub fn pdf(ui: &mut Ui, _key: &str, card: Rect) {
    let dark = ui.ctx.theme.dark;
    let o = origin(card);
    let at = Transform::translate(o);
    let tag_text = ui.layout_text(tr("format_pdf"), &Face::Outfit(800).at(8.5));
    let paper = if dark { Color::gray(0.95) } else { Color::WHITE };
    let behind = if dark { Color::gray(0.70) } else { Color::hex(0xF0EAF9) };
    let shade = if dark { Color::gray(0.84) } else { Color::hex(0xECE7F6) };
    let folded = if dark { Color::gray(0.72) } else { Color::hex(0xE2DAF0) };
    let magenta = Color::hex(0xC0258A);
    let ink = if dark { Color::black(0.15) } else { Color::hex(0x4B3F66).alpha(0.16) };
    PDF.with(|a| {
        let mut p = ui.painter();
        let page = a.page_rect.translate(o);
        // Shadows: the page behind, then the front page.
        p.shadow(
            a.back_rect.translate(o + vec2(-1.0, 3.0)),
            7.0,
            8.0,
            Color::black(if dark { 0.30 } else { 0.12 }),
        );
        p.shadow(page.translate(vec2(0.0, 4.0)), 8.0, 11.0, Color::black(if dark { 0.45 } else { 0.22 }));
        // The page behind.
        let t = a.back_at.then_translate(o);
        fill(&mut p, &a.back, t, behind);
        fill(&mut p, &a.back_text, t, ink);
        p.stroke_path_transformed(&a.back, t, &a.pen, Color::black(if dark { 0.25 } else { 0.08 }));
        // The front page: paper that shades a little towards its foot.
        fill(&mut p, &a.page, at, paper);
        let lower = Rect { min: vec2(page.min.x, page.min.y + 15.0), max: page.max };
        p.gradient(lower, Corner::Circular(6.0), paper, shade, vec2(0.0, 1.0));
        p.stroke_path_transformed(&a.page, at, &a.pen, Color::black(if dark { 0.25 } else { 0.09 }));
        // The turned corner, with its small shadow.
        fill(&mut p, &a.fold_shadow, at, Color::black(if dark { 0.20 } else { 0.10 }));
        fill(&mut p, &a.fold, at, folded);
        p.stroke_path_transformed(&a.fold, at, &a.pen, Color::black(if dark { 0.22 } else { 0.10 }));
        // The heading and the lines.
        fill(&mut p, &a.heading, at, magenta.alpha(0.88));
        fill(&mut p, &a.lines, at, ink);
        // The tag on the lower corner, standing off the page a little.
        let tag = a.tag.translate(o);
        p.shadow(tag.translate(vec2(0.0, 2.5)), 4.5, 6.0, magenta.alpha(0.45));
        p.gradient(tag, 4.5, Color::hex(0xD6379F), Color::hex(0xB01E80), vec2(0.0, 1.0));
        p.stroke(tag, 4.5, 0.8, Color::white(0.30));
        p.text_centered(tag, &tag_text, Color::WHITE, 1.0);
    });
}
