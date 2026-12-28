//! Colours, type and the shared widget looks. The values are the Android app's `ClearTheme.kt`.
use iced::border::Radius;
use iced::font::{Family, Weight};
use iced::gradient::Linear;
use iced::widget::{button, container, svg, text};
use iced::{Background, Border, Color, Element, Font, Gradient, Length, Radians, Shadow, Vector};

pub fn rgb(h: u32) -> Color {
    Color::from_rgb8((h >> 16) as u8, (h >> 8) as u8, h as u8)
}
pub fn al(c: Color, a: f32) -> Color {
    Color { a, ..c }
}

/// The accents (Apple system hues), the same in both themes.
pub mod candy {
    use super::*;
    pub fn tomato() -> Color { rgb(0xFF5B4F) }
    pub fn tangerine() -> Color { rgb(0xFF9F0A) }
    pub fn lemon() -> Color { rgb(0xFFC21A) }
    pub fn lime() -> Color { rgb(0x34C759) }
    pub fn mint() -> Color { rgb(0x00BFB3) }
    pub fn sky() -> Color { rgb(0x0A84FF) }
    pub fn grape() -> Color { rgb(0x5E5CE6) }
    pub fn bubblegum() -> Color { rgb(0xFF4F8B) }
    pub fn chip() -> Color { rgb(0xEEF27E) }
    pub fn ink_blue() -> Color { rgb(0x2C6DB5) }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ToneKind { Sage, Paper, Lavender, Butter, Orchid, Blush, Sky, Peach }

#[derive(Clone, Copy)]
pub struct Tone { pub top: Color, pub bottom: Color, pub ink: Color, pub accent: Color }

#[derive(Clone, Copy)]
pub struct Pal {
    pub dark: bool,
    pub hero: Color,
    pub ink: Color,
    pub ink_soft: Color,
    pub ink_faint: Color,
    pub line: Color,
    pub glass: Color,
    pub rim: Color,
    pub frost: Color,
    pub desk: Color,
}

impl Pal {
    pub fn light() -> Self {
        let ink = rgb(0x172033);
        Pal { dark: false, hero: Color::WHITE, ink, ink_soft: al(ink, 0.64), ink_faint: al(ink, 0.40), line: al(ink, 0.08),
            glass: al(Color::WHITE, 0.26), rim: al(Color::WHITE, 0.70), frost: al(rgb(0xF3F6FC), 0.985), desk: rgb(0xDCE3EE) }
    }
    pub fn dark() -> Self {
        let ink = rgb(0xEEF1FF);
        Pal { dark: true, hero: Color::WHITE, ink, ink_soft: al(ink, 0.68), ink_faint: al(ink, 0.44), line: al(ink, 0.10),
            glass: al(rgb(0xC9D2FF), 0.11), rim: al(Color::WHITE, 0.26), frost: al(rgb(0x1E1F44), 0.985), desk: rgb(0x090A18) }
    }
    pub fn tone(&self, k: ToneKind) -> Tone {
        let t = |a: u32, b: u32, i: u32, c: u32| Tone { top: rgb(a), bottom: rgb(b), ink: rgb(i), accent: rgb(c) };
        use ToneKind::*;
        if !self.dark {
            match k {
                Sage => t(0x8ED0C1, 0xB2DFD6, 0x12302B, 0x1B6E60),
                Paper => Tone { top: al(Color::WHITE, 0.88), bottom: al(rgb(0xF1F5FC), 0.82), ink: self.ink, accent: candy::ink_blue() },
                Lavender => t(0x9FA5EA, 0xBABDF5, 0xFFFFFF, 0xFFFFFF),
                Butter => t(0xEAE5BC, 0xF4F1DA, 0x3A3420, 0xB0862C),
                Orchid => t(0xE9C1EC, 0xD8AEE7, 0x3B1E3F, 0xC0258A),
                Blush => t(0xF5AFBF, 0xF7C3CF, 0x4A1824, 0xD23B5F),
                Sky => t(0xA8D0F5, 0xC9E3FA, 0x13304F, 0x1C6FD1),
                Peach => t(0xF8C6A3, 0xFBDCC5, 0x4A2512, 0xD9541C),
            }
        } else {
            match k {
                Sage => t(0x22877A, 0x15605A, 0xEAFBF6, 0x7CE3CF),
                Paper => Tone { top: al(rgb(0xCBD5FF), 0.16), bottom: al(rgb(0xCBD5FF), 0.09), ink: self.ink, accent: rgb(0x9DB8FF) },
                Lavender => t(0x5B4FD6, 0x3F34A6, 0xFFFFFF, 0xD9D4FF),
                Butter => t(0xB38A1F, 0x7C5C12, 0xFFF6DA, 0xFFD66B),
                Orchid => t(0x9A3FB5, 0x66257F, 0xFBE9FF, 0xF0A6FF),
                Blush => t(0xC7415F, 0x8F2644, 0xFFE9EE, 0xFF9DB5),
                Sky => t(0x2D79D6, 0x1A4FA0, 0xE8F3FF, 0x9CCBFF),
                Peach => t(0xD2723B, 0x9C4A22, 0xFFF0E4, 0xFFBE91),
            }
        }
    }
}

// ---- type ----
pub const SANS: Font = Font::with_name("Plus Jakarta Sans");
pub const DOTO: Font = Font { family: Family::Name("Doto"), weight: Weight::ExtraBold, ..Font::DEFAULT };
pub const SERIF: Font = Font::with_name("DM Serif Display");
pub const FRAUNCES: Font = Font { family: Family::Name("Fraunces"), weight: Weight::Normal, ..Font::DEFAULT };
pub fn sans(w: Weight) -> Font { Font { weight: w, ..SANS } }
pub fn bold() -> Font { sans(Weight::ExtraBold) }
pub fn semibold() -> Font { sans(Weight::Semibold) }
pub fn medium() -> Font { sans(Weight::Medium) }
pub fn italic() -> Font { Font { style: iced::font::Style::Italic, ..SANS } }

pub fn t<'a, M: 'a>(s: impl text::IntoFragment<'a>, size: f32, c: Color) -> iced::widget::Text<'a> {
    text(s).size(size).color(c).font(SANS)
}

// ---- icons (Lucide, ISC) ----
pub fn icon<'a, M: 'a>(name: &str, size: f32, c: Color) -> Element<'a, M> {
    let h = svg::Handle::from_memory(crate::icon_data::svg_bytes(name));
    svg(h).width(size).height(size).style(move |_, _| svg::Style { color: Some(c) }).into()
}

// ---- looks ----
pub fn vgrad(top: Color, bottom: Color) -> Background {
    Background::Gradient(Gradient::Linear(Linear::new(Radians(std::f32::consts::PI)).add_stop(0.0, top).add_stop(1.0, bottom)))
}

pub fn shadow(c: Color, blur: f32, y: f32) -> Shadow {
    Shadow { color: c, offset: Vector::new(0.0, y), blur_radius: blur }
}

/// The glass of chrome: a wash, a bright rim and a soft shadow.
pub fn glass(p: Pal, radius: f32) -> impl Fn(&iced::Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(if p.dark { p.glass } else { al(Color::WHITE, 0.34) })),
        border: Border { color: p.rim, width: 1.0, radius: Radius::from(radius) },
        shadow: shadow(al(Color::BLACK, if p.dark { 0.25 } else { 0.08 }), 18.0, 6.0),
        ..Default::default()
    }
}

/// Heavier frost for menus, sheets and dialogs.
pub fn frost(p: Pal, radius: f32) -> impl Fn(&iced::Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.frost)),
        border: Border { color: p.rim, width: 1.0, radius: Radius::from(radius) },
        shadow: shadow(al(Color::BLACK, 0.28), 36.0, 14.0),
        text_color: Some(p.ink),
        ..Default::default()
    }
}

pub fn card(p: Pal, tone: ToneKind, radius: f32) -> impl Fn(&iced::Theme) -> container::Style {
    let tn = p.tone(tone);
    move |_| container::Style {
        background: Some(vgrad(tn.top, tn.bottom)),
        border: Border { color: al(Color::WHITE, if p.dark { 0.16 } else { 0.55 }), width: 1.0, radius: Radius::from(radius) },
        shadow: shadow(al(Color::BLACK, if p.dark { 0.30 } else { 0.10 }), 20.0, 8.0),
        text_color: Some(tn.ink),
        ..Default::default()
    }
}

pub fn flat_button() -> impl Fn(&iced::Theme, button::Status) -> button::Style {
    |_, st| button::Style {
        background: None,
        text_color: Color::WHITE,
        border: Border::default(),
        shadow: Shadow::default(),
        snap: false,
    }
    .with_status(st)
}

trait WithStatus { fn with_status(self, st: button::Status) -> Self; }
impl WithStatus for button::Style {
    fn with_status(mut self, st: button::Status) -> Self {
        if matches!(st, button::Status::Pressed) {
            self.background = Some(Background::Color(al(Color::BLACK, 0.06)));
        }
        self
    }
}

pub fn pad_btn<'a, M: Clone + 'a>(content: impl Into<Element<'a, M>>, radius: f32, msg: M) -> iced::widget::Button<'a, M> {
    button(content).on_press(msg).padding(0).style(move |_, st| {
        let mut s = button::Style { background: None, border: Border { radius: Radius::from(radius), ..Default::default() }, ..Default::default() };
        if matches!(st, button::Status::Pressed) {
            s.background = Some(Background::Color(al(Color::BLACK, 0.07)));
        }
        s
    })
}

/// A round glass icon button (Back, More…).
pub fn circle_btn<'a, M: Clone + 'a>(p: Pal, name: &str, msg: M) -> Element<'a, M> {
    circle_btn_sz(p, name, 44.0, p.ink, msg)
}

pub fn circle_btn_sz<'a, M: Clone + 'a>(p: Pal, name: &str, size: f32, ink: Color, msg: M) -> Element<'a, M> {
    let inner = container(icon(name, size * 0.46, ink)).width(size).height(size).center(Length::Fixed(size)).style(glass(p, size / 2.0));
    pad_btn(inner, size / 2.0, msg).into()
}

/// A round button on solid frost (over document pages, where a wash of glass would vanish).
pub fn solid_circle<'a, M: Clone + 'a>(p: Pal, name: &str, size: f32, msg: M) -> Element<'a, M> {
    let inner = container(icon(name, size * 0.46, p.ink)).width(size).height(size).center(Length::Fixed(size)).style(frost(p, size / 2.0));
    pad_btn(inner, size / 2.0, msg).into()
}

/// A candy pill (the vivid action).
pub fn pill<'a, M: Clone + 'a>(label: &'a str, tint: Color, msg: M) -> Element<'a, M> {
    let inner = container(t::<M>(label, 16.0, Color::WHITE).font(bold())).padding([11, 22]).style(move |_| container::Style {
        background: Some(Background::Color(tint)),
        border: Border { radius: Radius::from(999.0), ..Default::default() },
        shadow: shadow(al(tint, 0.35), 14.0, 5.0),
        ..Default::default()
    });
    pad_btn(inner, 999.0, msg).into()
}

/// A filter chip: lemon when chosen, glass when not.
pub fn chip<'a, M: Clone + 'a>(p: Pal, label: &'a str, on: bool, msg: M) -> Element<'a, M> {
    let ink = if on { rgb(0x172033) } else { p.ink };
    let inner = container(t::<M>(label, 17.0, ink).font(medium())).padding([12, 24]).style(move |th: &iced::Theme| {
        if on {
            container::Style {
                background: Some(Background::Color(candy::chip())),
                border: Border { color: al(Color::WHITE, 0.8), width: 1.0, radius: Radius::from(999.0) },
                shadow: shadow(al(candy::chip(), 0.45), 12.0, 4.0),
                ..Default::default()
            }
        } else {
            glass(p, 999.0)(th)
        }
    });
    pad_btn(inner, 999.0, msg).into()
}

pub fn input_style(p: Pal) -> impl Fn(&iced::Theme, iced::widget::text_input::Status) -> iced::widget::text_input::Style {
    move |_, st| iced::widget::text_input::Style {
        background: Background::Color(al(p.ink, if p.dark { 0.10 } else { 0.07 })),
        border: Border { color: if matches!(st, iced::widget::text_input::Status::Focused { .. }) { candy::sky() } else { p.line }, width: 1.5, radius: Radius::from(14.0) },
        icon: p.ink,
        placeholder: p.ink_faint,
        value: p.ink,
        selection: al(candy::sky(), 0.35),
    }
}

pub fn heading<'a>(s: impl text::IntoFragment<'a>, size: f32, p: Pal) -> iced::widget::Text<'a> {
    text(s).size(size).font(sans(Weight::ExtraBold)).color(p.hero)
}

/// Scrollbars are never drawn: the content scrolls with the trackpad or wheel, with nothing in the way.
pub fn invisible_scroll(_: &iced::Theme, _: iced::widget::scrollable::Status) -> iced::widget::scrollable::Style {
    use iced::widget::scrollable::{AutoScroll, Rail, Scroller, Style};
    let none = Rail { background: None, border: Border::default(), scroller: Scroller { background: Background::Color(Color::TRANSPARENT), border: Border::default() } };
    Style {
        container: container::Style::default(),
        vertical_rail: none,
        horizontal_rail: none,
        gap: None,
        auto_scroll: AutoScroll { background: Background::Color(Color::TRANSPARENT), border: Border::default(), shadow: Shadow::default(), icon: Color::TRANSPARENT },
    }
}
