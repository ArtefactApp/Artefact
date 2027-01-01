//! The four pages of the welcome. Each is drawn at rest in the pager's
//! rectangle; the pager moves and fades it. Titles are on the wallpaper, and
//! each card flies in on its own (see [`super::fly`]).

use crate::i18n::tr;
use rust_glass::prelude::*;

use super::cards;
use super::fly::{self, Fly};
use super::icons::{self, Pic};
use crate::kit::glyphs;
use crate::kit::pager::Page;
use crate::kit::text::shaded_text;
use crate::kit::tone::{self, Tone};
use crate::kit::clean;
use crate::mock::{Data, Stamp};

/// Space at the sides of a title.
const SIDE: f32 = 24.0;

/// The ink of text on the wallpaper, a softer ink, and the accent.
struct Ink {
    text: Color,
    soft: Color,
    accent: Color,
    dark: bool,
}

fn ink(ctx: &mut Context) -> Ink {
    let dark = ctx.theme.dark;
    // Clean: the plain inks, and the accent words in the paper tone's blue.
    if clean::on(ctx) {
        let accent = Tone::Paper.card(dark).accent;
        return Ink { text: tone::ink(dark), soft: tone::ink_soft(dark), accent, dark };
    }
    let s = Surface::Content { dark };
    Ink { text: s.text_color(), soft: s.secondary_color(), accent: ctx.theme.accent, dark }
}

pub fn draw(ctx: &mut Context, page: Page, data: &Data) {
    match page.index {
        0 => hello(ctx, &page, data),
        1 => desk(ctx, &page),
        2 => tools(ctx, &page),
        _ => promise(ctx, &page),
    }
}

// ------------------------------------------------------------ text

/// Text in one colour on the wallpaper with its soft shade, centred across
/// `area`, `y` down the screen. Returns where its bottom is.
fn centred(ui: &mut Ui, area: Rect, y: f32, text: &str, style: TextStyle, color: Color, dark: bool) -> f32 {
    let l = ui.layout_text(text, &style);
    shaded_text(ui, vec2(area.center().x - l.size.x * 0.5, y), &l, color, dark);
    y + l.size.y
}

/// The title block of a page: a small line over a big title that ends in
/// accent words, and a paragraph. Returns where its bottom is.
fn heading(ui: &mut Ui, area: Rect, eyebrow: &str, title: &str, accent: &str, body: &str) -> f32 {
    let c = ink(ui.ctx);
    let width = area.width() - 2.0 * SIDE;
    let x = area.min.x + SIDE;
    let mut y = area.min.y + 4.0;

    let small = ui.ctx.theme.caption_size;
    let e = ui.layout_text(&eyebrow.to_uppercase(), &TextStyle::new(small).weight(Weight::Semibold));
    shaded_text(ui, vec2(x, y), &e, c.soft, c.dark);
    y += e.size.y + 8.0;

    // The title and its accent words flow as one paragraph. It is painted
    // in four pieces, each clipped to where its colour holds.
    let big = ui.ctx.theme.title_size + 20.0;
    let full = format!("{title} {accent}");
    // The lines are evened out: the narrowest width that needs no more of
    // them, so no word is left alone on the last.
    let style = TextStyle::new(big).weight(Weight::Bold);
    let tall = ui.layout_text(&full, &style.clone().wrap(width)).size.y;
    let mut even = width;
    while even > width * 0.6 && ui.layout_text(&full, &style.clone().wrap(even - 8.0)).size.y <= tall {
        even -= 8.0;
    }
    let l = ui.layout_text(&full, &style.wrap(even));
    let (ax, top, height) = l.caret(title.len() + 1);
    let at = vec2(x, y);
    let old = ui.clip;
    let far = 1.0e5;
    let pieces = [
        (Rect { min: vec2(-far, -far), max: vec2(far, at.y + top) }, c.text),
        (Rect { min: vec2(-far, at.y + top), max: vec2(at.x + ax - 0.5, at.y + top + height) }, c.text),
        (Rect { min: vec2(at.x + ax - 0.5, at.y + top), max: vec2(far, at.y + top + height) }, c.accent),
        (Rect { min: vec2(-far, at.y + top + height), max: vec2(far, far) }, c.accent),
    ];
    for (clip, color) in pieces {
        ui.clip = old.intersect(clip);
        shaded_text(ui, at, &l, color, c.dark);
    }
    ui.clip = old;
    y += l.size.y + 10.0;

    let b = ui.layout_text(body, &TextStyle::new(ui.ctx.theme.body_size + 1.0).wrap(width));
    shaded_text(ui, vec2(x, y), &b, c.soft, c.dark);
    y + b.size.y
}

/// Where the foot of a picture `tall` high comes, standing in the middle of
/// the room between the text (ending at `head`) and the page's foot.
fn middle(head: f32, area: Rect, tall: f32) -> f32 {
    let room = area.max.y - 8.0 - head;
    head + (room + tall).min(2.0 * room) * 0.5
}

// ------------------------------------------------------------ page 1

fn hello(ctx: &mut Context, page: &Page, data: &Data) {
    let area = page.area;
    let w = area.width();
    let c = ink(ctx);

    // The mark, then the greeting.
    // The app's logo, as Kotlin draws it: 72 points.
    let tile = 72.0;
    let logo =
        Rect::from_center_size(vec2(area.center().x, area.min.y + 4.0 + tile * 0.5), Vec2::splat(tile));
    fly::card(ctx, page, "logo", Fly::new(0.0, (0.0, -40.0), 0), |ctx, off, alpha| {
        region(ctx, ("welcome logo", page.index), area, |ui| {
            ui.opacity = alpha;
            glyphs::draw_logo(ui, logo.translate(off));
        });
    });
    let mut bottom = 0.0;
    region(ctx, ("welcome hello", page.index), area, |ui| {
        let small = ui.ctx.theme.caption_size;
        let mut y = logo.max.y + 10.0;
        y = centred(
            ui,
            area,
            y,
            "WELCOME TO",
            TextStyle::new(small + 1.0).weight(Weight::Semibold),
            c.soft,
            c.dark,
        );
        y += 2.0;
        let big = ui.ctx.theme.title_size + 28.0;
        let st = TextStyle::new(big).weight(Weight::Bold);
        y = centred(ui, area, y, tr("welcome_hello_title"), st, c.text, c.dark);
        y = centred(ui, area, y, tr("whatsnew_done_accent"), st, c.accent, c.dark);
        bottom = y + 14.0;
    });

    // Three cards, loosely stacked: the thought, the picture, the day.
    let group = w * 0.845;
    let top = (bottom + 8.0).max(bottom + (area.max.y - bottom - group) * 0.5);
    let note = Rect::from_min_size(vec2(area.min.x + w * 0.056, top), vec2(w * 0.525, w * 0.37));
    let picture = Rect::from_min_size(
        vec2(area.max.x - w * 0.057 - w * 0.418, top + w * 0.13),
        vec2(w * 0.418, w * 0.52),
    );
    let day = Rect::from_min_size(vec2(area.min.x + w * 0.124, top + w * 0.475), vec2(w * 0.497, w * 0.37));
    let (weekday, date) = (Stamp::now().weekday(), Stamp::now().month_day());
    let thought = &data.thought.quote;
    fly::card(ctx, page, "note", Fly::new(-7.0, (-200.0, 60.0), 120), |ctx, off, alpha| {
        region(ctx, ("welcome note", page.index), area, |ui| {
            ui.opacity = alpha;
            cards::thought(ui, note.translate(off), tr("seed_note_title"), &Stamp::now().short_date(), thought);
        });
    });
    fly::card(ctx, page, "picture", Fly::new(6.0, (220.0, 40.0), 220), |ctx, off, alpha| {
        region(ctx, ("welcome picture", page.index), area, |ui| {
            ui.opacity = alpha;
            cards::highlights(ui, picture.translate(off));
        });
    });
    fly::card(ctx, page, "day", Fly::new(-2.0, (0.0, 200.0), 320), |ctx, off, alpha| {
        region(ctx, ("welcome day", page.index), area, |ui| {
            ui.opacity = alpha;
            cards::day(ui, day.translate(off), weekday, &date, tr("welcome_card_overview"));
        });
    });
}

// ------------------------------------------------------------ page 2

fn desk(ctx: &mut Context, page: &Page) {
    let area = page.area;
    let mut head = area.min.y;
    region(ctx, ("welcome title", page.index), area, |ui| {
        head = heading(
            ui,
            area,
            tr("welcome_desk_eyebrow"),
            tr("welcome_desk_title"),
            tr("welcome_desk_accent"),
            tr("welcome_desk_body"),
        );
    });
    let w = area.width();
    let gap = 12.0;
    let col = (w - 2.0 * 20.0 - gap) / 2.0;
    let floor = middle(head, area, 178.0 + gap + 114.0);
    let (left, right) = (area.min.x + 20.0, area.min.x + 20.0 + col + gap);
    let small = 114.0;
    let files = Rect::from_min_size(vec2(left, floor - small), vec2(col, small));
    let list = Rect::from_min_size(vec2(left, files.min.y - gap - 178.0), vec2(col, 178.0));
    let pdf = Rect::from_min_size(vec2(right, floor - small), vec2(col, small));
    let voice = Rect::from_min_size(vec2(right, pdf.min.y - gap - 132.0), vec2(col, 132.0));
    fly::card(ctx, page, "list", Fly::new(-3.0, (-120.0, 120.0), 80), |ctx, off, alpha| {
        region(ctx, ("welcome list", page.index), area, |ui| {
            ui.opacity = alpha;
            cards::list(
                ui,
                list.translate(off),
                "list",
                tr("seed_list_title"),
                [(tr("seed_list_1"), true), (tr("seed_list_2"), false)],
            );
        });
    });
    fly::card(ctx, page, "files", Fly::new(2.0, (-80.0, 200.0), 180), |ctx, off, alpha| {
        region(ctx, ("welcome files", page.index), area, |ui| {
            ui.opacity = alpha;
            cards::collection(ui, files.translate(off), "files", tr("home_tab_files"), Color::YELLOW);
        });
    });
    fly::card(ctx, page, "voice", Fly::new(4.0, (120.0, 100.0), 140), |ctx, off, alpha| {
        region(ctx, ("welcome voice", page.index), area, |ui| {
            ui.opacity = alpha;
            cards::voice(ui, voice.translate(off), "voice");
        });
    });
    fly::card(ctx, page, "pdf", Fly::new(-4.0, (140.0, 220.0), 240), |ctx, off, alpha| {
        region(ctx, ("welcome pdf", page.index), area, |ui| {
            ui.opacity = alpha;
            cards::collection(ui, pdf.translate(off), "pdf", tr("desk_word_pdf"), Color::PURPLE);
        });
    });
}

// ------------------------------------------------------------ page 3

fn tools(ctx: &mut Context, page: &Page) {
    let area = page.area;
    let mut head = area.min.y;
    region(ctx, ("welcome title", page.index), area, |ui| {
        head = heading(
            ui,
            area,
            tr("welcome_tools_eyebrow"),
            tr("welcome_tools_title"),
            tr("welcome_tools_accent"),
            tr("welcome_tools_body"),
        );
    });
    let w = area.width();
    let height = 360.0f32.min(area.max.y - head - 24.0);
    let stage = Rect::from_min_size(vec2(area.min.x, middle(head, area, height) - height), vec2(w, height));
    let sheet_w = (w * 0.55).min(240.0);
    let sheet = Rect::from_center_size(stage.center(), vec2(sheet_w, sheet_w * 1.33));
    fly::card(ctx, page, "sheet", Fly::new(-4.0, (0.0, 220.0), 60), |ctx, off, alpha| {
        region(ctx, ("welcome sheet", page.index), area, |ui| {
            ui.opacity = alpha;
            cards::document(ui, sheet.translate(off));
        });
    });
    // The four tools around it.
    let r = 33.0;
    let spots = [
        (
            "sign",
            Pic::Signature,
            Color::INDIGO,
            vec2(stage.min.x + 34.0 + r, stage.min.y + 30.0 + r),
            Fly::new(-8.0, (-160.0, 0.0), 200),
        ),
        (
            "mark",
            Pic::Highlighter,
            Color::ORANGE,
            vec2(stage.max.x - 30.0 - r, stage.min.y + 10.0 + r),
            Fly::new(10.0, (160.0, -30.0), 260),
        ),
        (
            "scan",
            Pic::ScanText,
            Color::TEAL,
            vec2(stage.max.x - 40.0 - r, stage.max.y - 30.0 - r),
            Fly::new(-6.0, (160.0, 80.0), 320),
        ),
        (
            "fill",
            Pic::FilePen,
            Color::PINK,
            vec2(stage.min.x + 28.0 + r, stage.max.y - 60.0 - r),
            Fly::new(7.0, (-160.0, 60.0), 380),
        ),
    ];
    for (key, pic, color, at, f) in spots {
        fly::card(ctx, page, key, f, |ctx, off, alpha| {
            region(ctx, ("welcome tool", page.index, key), area, |ui| {
                ui.opacity = alpha;
                cards::tool(ui, at + off, key, pic, color);
            });
        });
    }
}

// ------------------------------------------------------------ page 4

fn promise(ctx: &mut Context, page: &Page) {
    let area = page.area;
    let mut head = area.min.y;
    region(ctx, ("welcome title", page.index), area, |ui| {
        head = heading(
            ui,
            area,
            tr("welcome_promise_eyebrow"),
            tr("welcome_promise_title"),
            tr("welcome_promise_accent"),
            tr("welcome_promise_body"),
        );
    });
    let w = area.width();
    let side = 24.0;
    let row_h = 58.0;
    let gap = 10.0;
    let floor = middle(head, area, 104.0 + 24.0 + 3.0 * row_h + 2.0 * gap);
    let rows = [
        ("ads", Color::GREEN, tr("welcome_promise_1"), 0usize),
        ("account", Color::BLUE, tr("welcome_promise_2"), 1),
        ("phone", Color::PINK, tr("welcome_promise_3"), 2),
    ];
    let bot = 104.0;
    let first = floor - 3.0 * row_h - 2.0 * gap;
    let star = Rect::from_center_size(vec2(area.center().x, first - 24.0 - bot * 0.5), Vec2::splat(bot));
    fly::card(ctx, page, "star", Fly::new(0.0, (0.0, 160.0), 100), |ctx, off, alpha| {
        region(ctx, ("welcome star", page.index), area, |ui| {
            ui.opacity = alpha;
            let disc = star.translate(off);
            let id = ui.make_id("welcome promise disc");
            let material = ui.ctx.theme.regular;
            let ink = ui.glass(id, disc, Corner::Capsule, material, false).text_color();
            icons::draw(ui, disc.center(), 46.0, Pic::Shield, ink);
        });
    });
    for (key, color, label, i) in rows {
        let y = first + i as f32 * (row_h + gap);
        let rect = Rect::from_min_size(vec2(area.min.x + side, y), vec2(w - 2.0 * side, row_h));
        let delay = 260 + 70 * i as u32;
        fly::card(ctx, page, key, Fly::new(0.0, (0.0, 80.0), delay), |ctx, off, alpha| {
            region(ctx, ("welcome promise", page.index, key), area, |ui| {
                ui.opacity = alpha;
                cards::promise(ui, rect.translate(off), key, color, label, |ui, c| match i {
                    0 => icons::draw(ui, c, 19.0, Pic::Shield, Color::WHITE),
                    1 => ui.painter().icon(c, 18.0, Icon::User, Color::WHITE),
                    _ => icons::draw(ui, c, 19.0, Pic::Sparkles, Color::WHITE),
                });
            });
        });
    }
}
