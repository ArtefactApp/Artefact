//! The pickers that grow out of the sub-toolbar's buttons: colour (the
//! 18 swatches and opacity), line thickness, text size. They are the contents
//! of a rust-glass morph popup, which drips out of the button that opened it.
//! Also used inside the comment panel.

use rust_glass::prelude::*;
use rust_glass::widgets::press::flat_press;

use super::model::*;

/// How wide the pickers are, in points.
pub const WIDTH: f32 = 304.0;

fn title(ui: &mut Ui, text: &str) {
    let c = ui.surface.text_color();
    let st = TextStyle::new(17.0).weight(Weight::Semibold);
    ui.space(2.0);
    ui.styled_text(text, st, c);
    ui.space(8.0);
}

/// The 18 swatches. Returns the one chosen.
pub fn color_grid(ui: &mut Ui, current: Rgb) -> Option<Rgb> {
    let mut chosen = None;
    let width = ui.available_width();
    // Six across with a little air: smaller where the menu is narrow.
    let swatch = ((width - 12.0) / 6.0 - 9.0).clamp(22.0, 34.0);
    let gap_y = swatch * 0.34;
    let accent = ui.ctx.theme.accent;
    let rect = ui.allocate(vec2(width, swatch * 3.0 + gap_y * 2.0 + 8.0));
    let gap_x = (width - 12.0 - swatch * 6.0) / 5.0;
    for (i, (rgb, name)) in PALETTE.iter().enumerate() {
        let (row, col) = (i / 6, i % 6);
        let r = Rect::from_min_size(
            vec2(
                rect.min.x + 6.0 + col as f32 * (swatch + gap_x),
                rect.min.y + 4.0 + row as f32 * (swatch + gap_y),
            ),
            Vec2::splat(swatch),
        );
        let res = ui.interact(ui.make_id(("swatch", i)), r, Sense::Click);
        ui.ctx.focusable(res.id);
        if res.clicked {
            chosen = Some(*rgb);
            ui.ctx.haptic(Feel::Tap);
        }
        if let Some(n) = ui.access(res.id, rust_glass::accessibility::Role::RadioButton, r) {
            n.label(*name);
            if *rgb == current {
                n.selected(true);
            }
        }
        let k = flat_press(ui.ctx, &res);
        let on = ui.ctx.animate_bool(res.id.with("on"), *rgb == current, Tuning::SMOOTH);
        let col = color_of(*rgb);
        let sw = r.scale_from_center(k, k);
        let mut p = ui.painter();
        p.fill(sw, 7.0, col);
        // Light swatches get a hairline, or they vanish into the glass.
        if col.luma() > 0.8 {
            p.stroke(sw, 7.0, 1.0, Color::black(0.14));
        }
        if on > 0.002 {
            let ring = sw.expand(4.0 + 1.0 * (1.0 - on));
            p.stroke(ring, 10.0, 2.0, accent.fade(on));
            let mark = if col.luma() > 0.5 { Color::BLACK } else { Color::WHITE };
            p.icon(sw.center(), 20.0, Icon::Check, mark.fade(on));
        }
    }
    chosen
}

/// The opacity slider: the chosen colour fading in over a checkerboard.
/// Returns `true` while it changes.
pub fn opacity_slider(ui: &mut Ui, rgb: Rgb, value: &mut f32) -> bool {
    // Inset by the knob's overhang, so it never runs past the panel's edge.
    let w = ui.available_width() - 48.0;
    ui.space(4.0);
    let (label, pct) = {
        let c = ui.surface.text_color();
        let l = ui.layout_text("Opacity", &TextStyle::new(15.0).weight(Weight::Semibold));
        let p = ui.layout_text(&format!("{}%", (*value * 100.0).round() as i32), &TextStyle::new(14.0));
        let r = ui.allocate(vec2(ui.available_width(), l.size.y));
        let sec = ui.surface.secondary_color();
        let mut painter = ui.painter();
        painter.text(vec2(r.min.x + 10.0, r.min.y), &l, c);
        painter.text(vec2(r.max.x - 10.0 - p.size.x, r.min.y), &p, sec);
        (l.size.y, ())
    };
    let _ = (label, pct);
    ui.space(6.0);
    let strip_h = 22.0;
    let at = ui.next_pos();
    let strip = Rect::from_min_size(vec2(at.x + 24.0, at.y), vec2(w, strip_h));
    let col = color_of(rgb);
    {
        let mut p = ui.painter();
        let m = p.add_mask(strip, Corner::Capsule, false, Default::default());
        p.with_mask(m, |p| {
            let sq = 11.0;
            let (a, b) = (Color::hex(0xB9B9B9), Color::hex(0xF1F1F1));
            let cols = (strip.width() / sq).ceil() as i32;
            let rows = (strip.height() / sq).ceil() as i32;
            for r in 0..rows {
                for c in 0..cols {
                    let cell =
                        Rect::from_min_size(strip.min + vec2(c as f32 * sq, r as f32 * sq), Vec2::splat(sq));
                    p.fill(cell, 0.0, if (r + c) % 2 == 0 { a } else { b });
                }
            }
            p.gradient(strip, 0.0, col.alpha(0.25), col, vec2(1.0, 0.0));
        });
    }
    let before = *value;
    ui.in_rect(
        ui.make_id("opacity"),
        Rect::from_min_size(vec2(at.x + 14.0, at.y - 5.0), vec2(w + 20.0, strip_h + 10.0)),
        |ui| {
            ui.add(
                Slider::new(value, 0.25..=1.0)
                    .width(w + 20.0)
                    .tint(Color::TRANSPARENT)
                    .track_color(Color::TRANSPARENT)
                    .thumb_color(col.alpha(1.0)),
            )
        },
    );
    ui.allocate(vec2(1.0, strip_h + 6.0));
    ui.space(2.0);
    before != *value
}

/// The seven line widths. Returns the one chosen.
pub fn width_row(ui: &mut Ui, current: f32) -> Option<f32> {
    let mut chosen = None;
    let accent = ui.ctx.theme.accent;
    let ink = ui.surface.text_color();
    let cell = 40.0;
    let rect = ui.allocate(vec2(ui.available_width(), 44.0));
    let x0 = rect.center().x - cell * WIDTHS.len() as f32 * 0.5;
    for (i, w) in WIDTHS.iter().enumerate() {
        let r = Rect::from_min_size(vec2(x0 + cell * i as f32, rect.min.y), vec2(cell, 44.0));
        let res = ui.interact(ui.make_id(("width", i)), r, Sense::Click);
        ui.ctx.focusable(res.id);
        if res.clicked {
            chosen = Some(*w);
            ui.ctx.haptic(Feel::Tap);
        }
        if let Some(n) = ui.access(res.id, rust_glass::accessibility::Role::RadioButton, r) {
            n.label(format!("Stroke width {}", *w as i32));
        }
        let k = flat_press(ui.ctx, &res);
        let on = ui.ctx.animate_bool(res.id.with("on"), (*w - current).abs() < 0.01, Tuning::SMOOTH);
        let bar = Rect::from_center_size(r.center(), vec2(26.0, 1.0 + i as f32 * 1.2).max(vec2(26.0, 1.5)))
            .scale_from_center(k, k);
        let mut p = ui.painter();
        p.fill(bar, Corner::Capsule, ink);
        if on > 0.002 {
            p.stroke(Rect::from_center_size(r.center(), vec2(36.0, 30.0)), 8.0, 1.5, accent.fade(on));
        }
    }
    chosen
}

/// The text size: "N pt" and a slider from 6 to 22 in steps of 2. Returns
/// `true` while it changes.
pub fn size_slider(ui: &mut Ui, value: &mut f32) -> bool {
    let before = *value;
    ui.horizontal(|ui| {
        let t = ui.layout_text(
            &format!("{} pt", value.round() as i32),
            &TextStyle::new(15.0).weight(Weight::Medium),
        );
        let r = ui.allocate(vec2(52.0, 32.0));
        let c = ui.surface.text_color();
        ui.painter().text(vec2(r.min.x + 8.0, r.center().y - t.size.y * 0.5), &t, c);
        let w = ui.available_width() - 8.0;
        ui.add(Slider::new(value, 6.0..=22.0).step(2.0).width(w));
    });
    before != *value
}

/// The colour picker's contents: the swatches and, unless `opacity` is
/// `None`, the opacity slider. Returns the colour chosen, and whether the
/// opacity changed.
pub fn color_picker(ui: &mut Ui, heading: &str, rgb: Rgb, opacity: Option<&mut f32>) -> (Option<Rgb>, bool) {
    title(ui, heading);
    let chosen = color_grid(ui, rgb);
    let now = chosen.unwrap_or(rgb);
    let mut changed = false;
    if let Some(o) = opacity {
        ui.space(6.0);
        changed = opacity_slider(ui, now, o);
    }
    ui.space(4.0);
    (chosen, changed)
}

/// The thickness picker's contents.
pub fn width_picker(ui: &mut Ui, current: f32) -> Option<f32> {
    title(ui, "Line thickness");
    let r = width_row(ui, current);
    ui.space(4.0);
    r
}

/// The eraser's radius, 2 to 24 points, with a ring that size.
pub fn eraser_picker(ui: &mut Ui, radius: &mut f32) {
    title(ui, "Eraser size");
    let t = ui.layout_text(&format!("{} pt radius", radius.round() as i32), &TextStyle::new(14.0));
    let r = ui.allocate(vec2(ui.available_width(), t.size.y + 4.0));
    let sec = ui.surface.secondary_color();
    ui.painter().text(r.min + vec2(8.0, 0.0), &t, sec);
    let w = ui.available_width() - 16.0;
    ui.add(Slider::new(radius, 2.0..=24.0).step(1.0).width(w));
    let r = ui.allocate(vec2(ui.available_width(), 56.0));
    let d = (*radius * 2.0).clamp(8.0, 48.0);
    let ring = Rect::from_center_size(r.center(), Vec2::splat(d));
    let mut p = ui.painter();
    p.fill(ring, Corner::Capsule, Color::white(0.13));
    p.stroke(ring, Corner::Capsule, 1.5, Color::hex(0xE52237));
}

/// The text size picker's contents.
pub fn size_picker(ui: &mut Ui, value: &mut f32) -> bool {
    title(ui, "Text size");
    let r = size_slider(ui, value);
    ui.space(2.0);
    r
}
