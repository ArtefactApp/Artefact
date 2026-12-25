//! The pictures on the tiles of the theme, app font and wallpaper pickers.
//! They are drawn with the palette of rust-glass, small enough to read as a
//! hint of what the choice does.

use crate::i18n::tr;
use std::rc::Rc;

use rust_glass::paint::{Feather, Painter};
use rust_glass::prelude::*;
use rust_glass::text::TextLayout;

use crate::kit::tiles::{Height, picker};

/// Which wallpaper sits behind the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Wallpaper {
    #[default]
    Aurora,
    Liquid,
    Gallery,
}

impl Wallpaper {
    pub const ALL: [Wallpaper; 3] = [Wallpaper::Aurora, Wallpaper::Liquid, Wallpaper::Gallery];
    pub fn name(self) -> &'static str {
        match self {
            Wallpaper::Aurora => tr("settings_wallpaper_aurora"),
            Wallpaper::Liquid => tr("settings_wallpaper_liquid"),
            Wallpaper::Gallery => tr("settings_wallpaper_custom"),
        }
    }
}

/// The face of the interface text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum AppFont {
    #[default]
    Outfit,
    Jakarta,
    System,
}

impl AppFont {
    pub const ALL: [AppFont; 3] = [AppFont::Outfit, AppFont::Jakarta, AppFont::System];
    pub fn name(self) -> &'static str {
        match self {
            AppFont::Outfit => "Outfit",
            AppFont::Jakarta => "Plus Jakarta Sans",
            AppFont::System => "System",
        }
    }
}

/// A little desk: a title bar, two cards and a dock, in light or dark.
fn desk(p: &mut Painter, r: Rect, dark: bool) {
    let (top, bottom) = if dark {
        (Color::INDIGO.lerp(Color::BLACK, 0.72), Color::gray(0.07))
    } else {
        (Color::PURPLE.lerp(Color::WHITE, 0.84), Color::BLUE.lerp(Color::WHITE, 0.88))
    };
    p.gradient(r, 0.0, top, bottom, vec2(0.0, 1.0));
    let ink = if dark { Color::WHITE } else { Color::gray(0.12) };
    let (w, h) = (r.width(), r.height());
    let at = |x: f32, y: f32, rw: f32, rh: f32| {
        Rect::from_min_size(r.min + vec2(x * w, y * h), vec2(rw * w, rh * h))
    };
    p.fill(at(0.12, 0.12, 0.5, 0.06), Corner::Capsule, ink.alpha(0.8));
    let (first, second) = if dark {
        (Color::TEAL.lerp(Color::BLACK, 0.55), Color::INDIGO.lerp(Color::BLACK, 0.35))
    } else {
        (Color::GREEN.lerp(Color::WHITE, 0.72), Color::WHITE)
    };
    p.fill(at(0.1, 0.27, 0.38, 0.4), 0.1 * w, first);
    p.fill(at(0.52, 0.27, 0.38, 0.3), 0.1 * w, second);
    p.fill(at(0.3, 0.8, 0.4, 0.1), Corner::Capsule, ink.alpha(if dark { 0.22 } else { 0.14 }));
    let dot = Rect::from_center_size(r.min + vec2(0.42 * w, 0.85 * h), Vec2::splat(0.07 * h));
    p.fill(dot, Corner::Capsule, Color::WHITE);
}

/// The theme tiles: Auto is the light desk with the dark one on its right.
fn theme_picture(p: &mut Painter, r: Rect, i: usize) {
    match i {
        0 => {
            desk(p, r, false);
            let right = Rect { min: vec2(r.center().x, r.min.y), max: r.max };
            let mask = p.add_mask(right, 0.0, false, Feather::default());
            p.with_mask(mask, |p| desk(p, r, true));
        }
        1 => desk(p, r, false),
        _ => desk(p, r, true),
    }
}

/// The wallpaper tiles: Aurora's soft colours, Liquid's waves, and a frame
/// for a picture of the owner's.
fn wallpaper_picture(p: &mut Painter, r: Rect, i: usize, dark: bool, pictures: [Option<(ImageId, Vec2)>; 2]) {
    // A real picture covers the tile, cropped as the wallpaper is.
    if i > 0
        && let Some((id, size)) = pictures[i - 1]
    {
        let k = (r.width() / size.x).max(r.height() / size.y);
        let (sw, sh) = (r.width() / (size.x * k), r.height() / (size.y * k));
        let uv = rust_glass::rect((1.0 - sw) * 0.5, (1.0 - sh) * 0.5, sw, sh);
        p.image(r, 0.0, id, uv, Color::WHITE);
        return;
    }
    let (w, h) = (r.width(), r.height());
    let blob = |p: &mut Painter, x: f32, y: f32, size: f32, color: Color| {
        let c = r.min + vec2(x * w, y * h);
        p.shadow(Rect::from_center_size(c, Vec2::splat(size * w)), Corner::Capsule, size * w * 0.5, color);
    };
    match i {
        0 => {
            let (top, bottom) = if dark {
                (Color::INDIGO.lerp(Color::BLACK, 0.7), Color::gray(0.06))
            } else {
                (Color::PURPLE.lerp(Color::WHITE, 0.8), Color::BLUE.lerp(Color::WHITE, 0.85))
            };
            p.gradient(r, 0.0, top, bottom, vec2(0.0, 1.0));
            blob(p, 0.8, 0.2, 0.7, Color::PURPLE.alpha(0.6));
            blob(p, 0.15, 0.85, 0.7, Color::BLUE.alpha(0.5));
        }
        1 => {
            p.gradient(r, 0.0, Color::TEAL.lerp(Color::BLUE, 0.5), Color::INDIGO, vec2(0.3, 1.0));
            blob(p, 0.2, 0.3, 0.8, Color::WHITE.alpha(0.35));
            blob(p, 0.85, 0.7, 0.9, Color::PINK.alpha(0.35));
            for k in 0..4 {
                let y = r.min.y + h * (0.28 + 0.16 * k as f32);
                p.line(
                    vec2(r.min.x + w * 0.12, y),
                    vec2(r.max.x - w * 0.12, y + h * 0.04),
                    1.5,
                    Color::white(0.4),
                );
            }
        }
        _ => {
            p.fill(r, 0.0, Color::gray(0.5).alpha(0.16));
            p.icon(r.center(), 26.0, Icon::Photo, Color::gray(0.45));
        }
    }
}

/// The three theme tiles. Returns the index tapped.
pub fn theme_tiles(ui: &mut Ui, selected: usize) -> Option<usize> {
    picker(ui, "theme", &[tr("settings_theme_system"), tr("settings_theme_light"), tr("settings_theme_dark")], selected, Height::Aspect(1.2), &theme_picture)
}

/// The three app font tiles: "Aa" in each face.
pub fn font_tiles(ui: &mut Ui, selected: usize) -> Option<usize> {
    let ink = ui.surface.text_color();
    let sample = ui.layout_text(tr("photo_font_sample"), &TextStyle::new(26.0).weight(Weight::Semibold));
    let fill = ui.surface.fill_color();
    let picture = move |p: &mut Painter, r: Rect, _: usize| {
        let layout: &Rc<TextLayout> = &sample;
        p.fill(r, 0.0, fill);
        p.text(r.center() - layout.size * 0.5, layout, ink);
    };
    let names = AppFont::ALL.map(AppFont::name);
    picker(ui, "font", &names, selected, Height::Fixed(62.0), &picture)
}

/// The three wallpaper tiles.
pub fn wallpaper_tiles(ui: &mut Ui, selected: usize, pictures: [Option<(ImageId, Vec2)>; 2]) -> Option<usize> {
    let dark = ui.ctx.theme.dark;
    let picture = move |p: &mut Painter, r: Rect, i: usize| wallpaper_picture(p, r, i, dark, pictures);
    let names = Wallpaper::ALL.map(Wallpaper::name);
    picker(ui, "wallpaper", &names, selected, Height::Aspect(1.45), &picture)
}
