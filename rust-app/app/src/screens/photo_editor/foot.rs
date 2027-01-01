//! The two rows over the mode bar, one pair for each mode: a strip of choices
//! and under it a ruler or the tools. Flat on the ground, no glass.

use rust_glass::prelude::*;

use super::controls::{self, CHIP, DISC, Scale, chip, chip_width, disc, ink};
use super::*;

/// The strip's and the ruler row's rectangles.
#[derive(Clone, Copy)]
pub(super) struct Rows {
    pub strip: Rect,
    pub ruler: Rect,
}

const ADJUST_ICONS: [Line; 12] = [
    Line::Exposure,
    Line::Contrast,
    Line::Highlights,
    Line::Shadows,
    Line::Whites,
    Line::Blacks,
    Line::Vibrance,
    Line::Saturation,
    Line::Clarity,
    Line::Sharpen,
    Line::Vignette,
    Line::Texture,
];

/// A sideways row of flat controls in `rect`, fading at its ends.
fn sideways(ui: &mut Ui, key: &'static str, rect: Rect, spacing: f32, f: impl FnOnce(&mut Ui)) {
    ui.in_rect(key, rect, |ui| {
        ScrollArea::horizontal().id(key).height(rect.height()).hide_bars().fade_sides(24.0, 24.0).show(ui, |ui| {
            ui.spacing = spacing;
            ui.space(16.0);
            f(ui);
            ui.space(16.0);
        });
    });
}

/// The ruler row's own rectangle: in from the sides, as Photos'.
fn ruler_rect(rows: Rows) -> Rect {
    rows.ruler.shrink2(vec2(24.0, 0.0))
}

fn name_of(a: Adj) -> &'static str {
    if a == Adj::Texture { "Texture" } else { a.label() }
}

/// What the chip over the picture names: the setting under the ruler.
pub(super) fn caption(state: &State) -> Option<String> {
    let text = match state.mode {
        ADJUST => {
            let a = ADJ[state.selected];
            name_of(a).to_string()
        }
        CROP if state.angle.abs() >= 0.05 => format!("Straighten {}", degrees(state.angle)),
        CROP => "Straighten".to_string(),
        BLUR => format!("Brush {}", (state.brush * 100.0).round() as i32),
        DRAW => format!("Pen {}", (state.pen_width * 1000.0).round() as i32),
        _ => return None,
    };
    Some(text.to_uppercase())
}

fn degrees(angle: f32) -> String {
    format!("{}{:.1}\u{b0}", if angle < 0.0 { '\u{2212}' } else { '+' }, angle.abs())
}

pub(super) fn show(state: &mut State, ctx: &mut Context, rows: Rows, dim: Dim) {
    region(ctx, "photo foot", rows.strip.union(rows.ruler), |ui| match state.mode {
        ADJUST => adjust(state, ui, rows),
        CROP => crop(state, ui, rows, dim),
        BLUR => blur(state, ui, rows),
        DRAW => draw(state, ui, rows),
        _ => text(state, ui, rows),
    });
    if state.mode == TEXT {
        font_menu(state, ctx);
    }
}

fn adjust(state: &mut State, ui: &mut Ui, rows: Rows) {
    let sel = state.selected;
    let adj = state.adj;
    let mut pick = None;
    sideways(ui, "photo settings", rows.strip, 12.0, |ui| {
        for (i, a) in ADJ.iter().enumerate() {
            let (lo, hi) = a.range();
            let amount = if adj[i] >= 0.0 { adj[i] / hi } else { -(adj[i] / lo) };
            let r = controls::dial_disc(
                ui,
                ADJUST_ICONS[i],
                a.tab(),
                i == sel,
                amount,
                &a.shown(adj[i]),
                rows.strip.height(),
            );
            if r.clicked {
                pick = Some(i);
            }
        }
    });
    if let Some(i) = pick {
        state.selected = i;
        ui.ctx.haptic(Feel::Tick);
    }
    let a = ADJ[state.selected];
    let (lo, hi) = a.range();
    let mut value = state.adj[state.selected];
    controls::ruler(ui, "adjust", ruler_rect(rows), &mut value, Scale::over(lo, hi), name_of(a));
    state.adj[state.selected] = value;
}

fn crop(state: &mut State, ui: &mut Ui, rows: Rows, dim: Dim) {
    let y = rows.strip.center().y;
    let left = rows.strip.min.x + 16.0;
    let color = ink(ui.ctx.theme.dark);
    let rotate = Rect::from_min_size(vec2(left, y - DISC * 0.5), Vec2::splat(DISC));
    let flip = rotate.translate(vec2(DISC + 10.0, 0.0));
    let mut act = None;
    if disc(ui, rotate, Line::RotateCw, color, "Rotate").clicked {
        act = Some(Act::RotateRight);
    }
    if disc(ui, flip, Line::Flip, color, "Mirror").clicked {
        act = Some(Act::Flip);
    }
    let rest = Rect { min: vec2(flip.max.x + 2.0, rows.strip.min.y), max: rows.strip.max };
    let current = state.shape;
    let mut shape = None;
    sideways(ui, "photo shapes", rest, 8.0, |ui| {
        for (i, (name, _)) in SHAPES.iter().enumerate() {
            let label = crate::i18n::tt(name);
            let w = chip_width(ui, label, false);
            let slot = ui.allocate(vec2(w, rows.strip.height()));
            let at = Rect::from_center_size(slot.center(), vec2(w, CHIP));
            if chip(ui, at, label, None, i == current).clicked {
                shape = Some(i);
            }
        }
    });
    if let Some(a) = act {
        state.act(ui.ctx, a);
    }
    if let Some(i) = shape {
        state.shape = i;
        if let Some(r) = state.aspect() {
            let c = geometry::aspect_crop(state.crop, dim, state.angle.to_radians(), r);
            state.crop = c;
            state.base_crop = c;
        }
        ui.ctx.haptic(Feel::Tick);
    }
    let mut angle = state.angle;
    let scale = Scale { min: -45.0, max: 45.0, tick: 1.0, gap: 9.0, snap: 0.6 };
    if controls::ruler(ui, "straighten", ruler_rect(rows), &mut angle, scale, crate::i18n::tr("photo_straighten")) {
        state.angle = (angle * 10.0).round() / 10.0;
        state.crop = geometry::fit_inside(state.base_crop, dim, state.angle.to_radians());
    }
}

fn blur(state: &mut State, ui: &mut Ui, rows: Rows) {
    let kinds = [
        (SmudgeKind::Blur, "Blur", Line::Blur),
        (SmudgeKind::Pixelate, "Pixelate", Line::Pixelate),
        (SmudgeKind::Erase, "Erase", Line::Eraser),
    ];
    let widths: Vec<f32> = kinds.iter().map(|k| chip_width(ui, k.1, true)).collect();
    let total: f32 = widths.iter().sum::<f32>() + 16.0;
    let mut x = rows.strip.center().x - total * 0.5;
    for ((kind, name, icon), w) in kinds.iter().zip(widths) {
        let at = Rect::from_min_size(vec2(x, rows.strip.center().y - CHIP * 0.5), vec2(w, CHIP));
        if chip(ui, at, name, Some(*icon), state.smudge == *kind).clicked {
            state.smudge = *kind;
            ui.ctx.haptic(Feel::Tick);
        }
        x += w + 8.0;
    }
    controls::ruler(ui, "brush", ruler_rect(rows), &mut state.brush, Scale::over(0.02, 0.16), "Brush");
}

fn draw(state: &mut State, ui: &mut Ui, rows: Rows) {
    let current = state.pen_ink;
    let mut pick = None;
    sideways(ui, "photo inks", rows.strip, 8.0, |ui| {
        for (i, c) in INKS.iter().enumerate() {
            if controls::dot(ui, *c, i == current, rows.strip.height(), i).clicked() {
                pick = Some(i);
            }
        }
    });
    if let Some(i) = pick {
        state.pen_ink = i;
        ui.ctx.haptic(Feel::Tick);
    }
    controls::ruler(ui, "pen", ruler_rect(rows), &mut state.pen_width, Scale::over(0.004, 0.04), "Pen");
}

/// Where the font button of the text tools is, for its menu.
fn font_button_id() -> Id {
    Id::new("photo font button")
}

fn font_menu_id() -> Id {
    Id::new("photo font menu")
}

fn text(state: &mut State, ui: &mut Ui, rows: Rows) {
    let chosen = state.chosen.filter(|i| *i < state.marks.labels.len());
    let dark = ui.ctx.theme.dark;
    let color = ink(dark);
    let mut ink_pick = None;
    match chosen {
        None => {
            let l = ui.layout_text(
                "Tap the picture to write on it. Drag words to move them, pinch to size them.",
                &TextStyle::new(13.0).wrap(rows.strip.width() - 64.0).align(TextAlign::Center),
            );
            ui.painter().text(rows.strip.center() - l.size * 0.5, &l, color.fade(0.6));
        }
        Some(i) => {
            let current = state.marks.labels[i].ink;
            sideways(ui, "photo text inks", rows.strip, 8.0, |ui| {
                for (k, c) in INKS.iter().enumerate() {
                    if controls::dot(ui, *c, k == current, rows.strip.height(), k).clicked() {
                        ink_pick = Some(k);
                    }
                }
            });
        }
    }
    if let (Some(k), Some(i)) = (ink_pick, chosen) {
        state.marks.labels[i].ink = k;
        state.last_ink = k;
        ui.ctx.haptic(Feel::Tick);
    }

    // The tools, in the middle of the ruler's row.
    let add_w = chip_width(ui, "Add Text", true);
    let total = add_w + if chosen.is_some() { 4.0 * (DISC + 8.0) } else { 0.0 };
    let y = rows.ruler.center().y;
    let mut x = rows.ruler.center().x - total * 0.5;
    let add = Rect::from_min_size(vec2(x, y - CHIP * 0.5), vec2(add_w, CHIP));
    let add_new = chip(ui, add, "Add Text", Some(Line::Plus), false).clicked;
    if let Some(i) = chosen {
        x = add.max.x + 8.0;
        let next = |x: &mut f32| {
            let r = Rect::from_min_size(vec2(*x, y - DISC * 0.5), Vec2::splat(DISC));
            *x += DISC + 8.0;
            r
        };
        let font = next(&mut x);
        font_disc(state, ui, font, i);
        let style = next(&mut x);
        if style_disc(ui, style, state.marks.labels[i].style).clicked {
            let l = &mut state.marks.labels[i];
            l.style = (l.style + 1) % 3;
            state.last_style = l.style;
            ui.ctx.haptic(Feel::Tick);
        }
        if disc(ui, next(&mut x), Line::EditDoc, color, "Edit").clicked {
            start_typing(state, i);
        }
        if disc(ui, next(&mut x), Line::Trash, TOMATO, "Delete").clicked {
            state.marks.labels.remove(i);
            state.chosen = None;
            ui.ctx.haptic(Feel::Fall);
        }
    }
    if add_new {
        // A new word in the middle of the picture, typing at once.
        let l = Label {
            text: String::new(),
            pos: vec2(0.5, 0.5),
            size: 0.07,
            rotation: -state.angle.to_radians(),
            ink: state.last_ink,
            style: state.last_style,
            font: state.last_font,
        };
        state.marks.labels.push(l);
        let i = state.marks.labels.len() - 1;
        start_typing(state, i);
        ui.ctx.haptic(Feel::Tick);
    }
}

/// "Aa" in the word's font: a flat button its menu grows out of.
fn font_disc(state: &State, ui: &mut Ui, rect: Rect, i: usize) {
    let id = font_button_id();
    let menu = font_menu_id();
    let r = ui.interact(id, rect, Sense::Click);
    ui.ctx.access_label(r.id, crate::i18n::tr("photo_font_choose"));
    let sink = rust_glass::widgets::press::flat_press(ui.ctx, &r);
    if r.clicked {
        let open = ui.ctx.popup_open(menu);
        ui.ctx.set_popup(menu, !open);
        ui.ctx.haptic(Feel::Tick);
    }
    let dark = ui.ctx.theme.dark;
    let under = controls::fill(dark);
    let (mut fill_a, mut glyph_a, mut nudge) = (1.0, 1.0, Vec2::ZERO);
    if hand_over(ui.ctx, menu) {
        publish_fill(ui.ctx, menu, under);
        fill_a = fill_alpha(ui.ctx, menu);
        glyph_a = glyph_alpha(ui.ctx, menu, 0.22);
        nudge = fold_offset(ui.ctx, menu);
    }
    let shown = rect.scale_from_center(sink, sink).translate(nudge);
    let font = state.marks.labels[i].font;
    let l = ui.layout_text(crate::i18n::tr("photo_font_sample"), &marks::label_style(font, 17.0));
    rust_glass::widgets::popup::above_morph(ui, menu, |ui| {
        ui.painter().fill(shown, Corner::Capsule, under.fade(fill_a));
        ui.painter().text_centered(shown, &l, ink(dark).fade(glyph_a), 1.0);
    });
    ui.ctx.set(id, Some(rect));
}

/// The button that cycles a word's three styles, drawn as that style's "A".
fn style_disc(ui: &mut Ui, rect: Rect, style: u8) -> Response {
    let r = ui.interact(ui.make_id("photo text style"), rect, Sense::Click);
    ui.ctx.access_label(r.id, "Style");
    let sink = rust_glass::widgets::press::flat_press(ui.ctx, &r);
    let dark = ui.ctx.theme.dark;
    let (color, shown) = (ink(dark), rect.scale_from_center(sink, sink));
    ui.painter().fill(shown, Corner::Capsule, controls::fill(dark));
    let size = if style == 0 { 18.0 } else { 13.0 };
    let weight = if style == 0 { Weight::Black } else { Weight::Bold };
    let a = ui.layout_text("A", &TextStyle::new(size).weight(weight));
    let tag = Rect::from_center_size(shown.center(), vec2(24.0, 20.0));
    match style % 3 {
        0 => ui.painter().text_centered(shown, &a, color, 1.0),
        1 => {
            ui.painter().fill(tag, 6.0, color);
            ui.painter().text_centered(tag, &a, ink(!dark), 1.0);
        }
        _ => {
            ui.painter().stroke(tag, 6.0, 1.5, color);
            ui.painter().text_centered(tag, &a, color, 1.0);
        }
    }
    r
}

/// The list of fonts, each by name, the word's own ticked, and "Add a font".
fn font_menu(state: &mut State, ctx: &mut Context) {
    let menu = font_menu_id();
    let at: Option<Rect> = ctx.get(font_button_id());
    let (Some(at), Some(i)) = (at, state.chosen.filter(|i| *i < state.marks.labels.len())) else {
        ctx.set_popup(menu, false);
        return;
    };
    let mut pick: Option<u8> = None;
    let mut add = false;
    let cur = state.marks.labels[i].font;
    popup_from(ctx, menu, at, at, 240.0, |ui| {
        for k in 0..fonts::count() {
            let name = fonts::name(k);
            if ui.add(MenuItem::new(&name).checked(k == cur)).clicked() {
                pick = Some(k);
            }
        }
        if ui.add(MenuItem::new(crate::i18n::tr("photo_font_add")).icon(Icon::Plus)).clicked() {
            add = true;
        }
    });
    if pick.is_some() || add {
        ctx.set_popup(menu, false);
    }
    if let Some(k) = pick {
        state.marks.labels[i].font = k;
        state.last_font = k;
        ctx.haptic(Feel::Tick);
    }
    if add {
        state.font_for = Some(i);
        crate::host::pick_files(
            ctx,
            "photo-font",
            &["font/ttf", "font/otf", "application/x-font-ttf", "application/octet-stream"],
            false,
        );
    }
}
