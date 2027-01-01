//! The Kotlin app's card tones (`ClearTheme.kt`, LightTones and DarkTones)
//! and the way it paints a card with one (`Cards.kt`, cardPaint): a vertical
//! gradient, a soft white light from one side and a rim that is bright at the
//! top. The Clean appearance makes every tone the same solid paper.

use rust_glass::paint::Feather;
use rust_glass::prelude::*;

/// Clean appearance: the colour of the page (`canvas`).
pub fn canvas(dark: bool) -> Color {
    Color::hex(if dark { 0x111418 } else { 0xF2F4F7 })
}

/// Clean appearance: the solid paper of cards, bars, chips and menus.
pub fn paper(dark: bool) -> Color {
    Color::hex(if dark { 0x20242A } else { 0xFFFFFF })
}

/// The interface's ink (`ClearColors.ink`).
pub fn ink(dark: bool) -> Color {
    Color::hex(if dark { 0xEEF1FF } else { 0x172033 })
}

/// Secondary ink (`ClearColors.inkSoft`).
pub fn ink_soft(dark: bool) -> Color {
    ink(dark).alpha(if dark { 0.68 } else { 0.64 })
}

/// The colours of one card: the gradient, the text and the accent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CardTone {
    pub top: Color,
    pub bottom: Color,
    pub ink: Color,
    pub accent: Color,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Sage,
    Paper,
    Lavender,
    Butter,
    Orchid,
    Blush,
    Sky,
    Peach,
}

fn tone(top: u32, bottom: u32, ink: u32, accent: u32) -> CardTone {
    CardTone { top: Color::hex(top), bottom: Color::hex(bottom), ink: Color::hex(ink), accent: Color::hex(accent) }
}

impl Tone {
    pub fn card(self, dark: bool) -> CardTone {
        if dark {
            match self {
                Tone::Sage => tone(0x22877A, 0x15605A, 0xEAFBF6, 0x7CE3CF),
                Tone::Paper => CardTone {
                    top: Color::hex(0xCBD5FF).alpha(0.16),
                    bottom: Color::hex(0xCBD5FF).alpha(0.09),
                    ink: Color::hex(0xEEF1FF),
                    accent: Color::hex(0x9DB8FF),
                },
                Tone::Lavender => tone(0x5B4FD6, 0x3F34A6, 0xFFFFFF, 0xD9D4FF),
                Tone::Butter => tone(0xB38A1F, 0x7C5C12, 0xFFF6DA, 0xFFD66B),
                Tone::Orchid => tone(0x9A3FB5, 0x66257F, 0xFBE9FF, 0xF0A6FF),
                Tone::Blush => tone(0xC7415F, 0x8F2644, 0xFFE9EE, 0xFF9DB5),
                Tone::Sky => tone(0x2D79D6, 0x1A4FA0, 0xE8F3FF, 0x9CCBFF),
                Tone::Peach => tone(0xD2723B, 0x9C4A22, 0xFFF0E4, 0xFFBE91),
            }
        } else {
            match self {
                Tone::Sage => tone(0x8ED0C1, 0xB2DFD6, 0x12302B, 0x1B6E60),
                Tone::Paper => CardTone {
                    top: Color::WHITE.alpha(0.88),
                    bottom: Color::hex(0xF1F5FC).alpha(0.82),
                    ink: Color::hex(0x172033),
                    accent: Color::hex(0x2C6DB5),
                },
                Tone::Lavender => tone(0x9FA5EA, 0xBABDF5, 0xFFFFFF, 0xFFFFFF),
                Tone::Butter => tone(0xEAE5BC, 0xF4F1DA, 0x3A3420, 0xB0862C),
                Tone::Orchid => tone(0xE9C1EC, 0xD8AEE7, 0x3B1E3F, 0xC0258A),
                Tone::Blush => tone(0xF5AFBF, 0xF7C3CF, 0x4A1824, 0xD23B5F),
                Tone::Sky => tone(0xA8D0F5, 0xC9E3FA, 0x13304F, 0x1C6FD1),
                Tone::Peach => tone(0xF8C6A3, 0xFBDCC5, 0x4A2512, 0xD9541C),
            }
        }
    }
}

/// Side of the picture of the light, in pixels.
const LIGHT: u32 = 96;

/// The light of a card: white that fades evenly from the middle to nothing at
/// the edge of the circle, made once and tinted when drawn.
fn light(ctx: &mut Context) -> ImageId {
    let key = Id::new("artefact card light");
    if let Some(image) = ctx.get::<Option<ImageId>>(key) {
        return image;
    }
    let mut rgba = Vec::with_capacity((LIGHT * LIGHT * 4) as usize);
    let half = LIGHT as f32 * 0.5;
    for y in 0..LIGHT {
        for x in 0..LIGHT {
            let d = vec2(x as f32 + 0.5 - half, y as f32 + 0.5 - half).length() / half;
            rgba.extend_from_slice(&[255, 255, 255, ((1.0 - d).clamp(0.0, 1.0) * 255.0).round() as u8]);
        }
    }
    let image = ctx.add_image(LIGHT, LIGHT, rgba);
    ctx.set(key, Some(image));
    image
}

/// Paints a card in `tone` with corners of `radius`, lit from `glow` (in
/// fractions of the card).
pub fn paint(ui: &mut Ui, rect: Rect, radius: f32, tone: &CardTone, glow: Vec2) {
    let dark = ui.ctx.theme.dark;
    let image = light(ui.ctx);
    let mut p = ui.painter();
    p.gradient(rect, radius, tone.top, tone.bottom, vec2(0.0, 1.0));
    let center = rect.min + vec2(glow.x * rect.width(), glow.y * rect.height());
    let reach = rect.width().max(rect.height()) * 0.75;
    let white = Color::WHITE.alpha(if dark { 0.10 } else { 0.32 });
    let mask = p.add_mask(rect, radius, false, Feather::default());
    p.with_mask(mask, |p| {
        p.image(Rect::from_center_size(center, Vec2::splat(reach * 2.0)), 0.0, image, rust_glass::rect(0.0, 0.0, 1.0, 1.0), white);
    });
    // The rim: one point wide, bright at the top and nearly gone at the foot.
    let line = rect.shrink(0.5);
    p.stroke(line, radius, 1.0, Color::WHITE.alpha(0.05));
    let top = Color::WHITE.alpha(if dark { 0.14 } else { 0.55 });
    let upper = p.add_mask(rect.expand(1.0), 0.0, false, Feather { bottom: rect.height(), ..Feather::default() });
    p.with_mask(upper, |p| p.stroke(line, radius, 1.0, top));
}
