//! QR codes, the maker (the Kotlin app's code toolkit): pick what the code is
//! for, fill in its details, see the code, check that it reads, save it to the
//! library or as an image. The library lists the saved ones, favourites first.
//!
//! The steps are one page that moves between four views; Back goes one step
//! back, and leaves the page from the first. Files and the share sheet are the
//! platform's (see `my_qr.rs`); here Save image writes beside the app's files.

use rust_glass::geometry::smoothstep;
use rust_glass::prelude::*;
use rust_glass::widgets::dialog::modal;
use rust_glass::widgets::press::flat_press;

use super::payload::Make;
use crate::kit::field::Field;
use crate::kit::header;
use crate::kit::qr::{self, Matrix};
use crate::mock::{Data, SavedQr};
use crate::shell::Nav;

/// Where the page is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Step {
    /// What the code is for.
    #[default]
    Pick,
    /// Its details.
    Details,
    /// The code itself.
    Preview,
    /// The saved codes.
    Library,
}

/// The inks the code can be printed in: all dark enough on the white plate to
/// read (the Kotlin presets: black, blue, green).
const INKS: [(&str, u32); 3] = [("Black", 0x17212B), ("Blue", 0x17477C), ("Green", 0x19523D)];
/// The widest the plate gets.
const PLATE_MAX: f32 = 248.0;

pub struct State {
    step: Step,
    make: Make,
    fields: Vec<String>,
    security: usize,
    error: Option<&'static str>,
    /// What the code on the preview holds, and its matrix.
    content: String,
    code: Option<Matrix>,
    /// Whether the code decodes back to its content (checked on making it).
    reads: bool,
    ink: usize,
    /// The preview was opened from the library: Back returns there.
    library_origin: bool,
    naming: bool,
    name: String,
    focus: u32,
}

impl Default for State {
    fn default() -> Self {
        Self {
            step: Step::Pick,
            make: Make::Link,
            fields: Vec::new(),
            security: 0,
            error: None,
            content: String::new(),
            code: None,
            reads: false,
            ink: 0,
            library_origin: false,
            naming: false,
            name: String::new(),
            focus: 0,
        }
    }
}

impl State {
    pub fn step(&self) -> Step {
        self.step
    }

    /// Whether the code on the preview was checked to read back as made.
    pub fn reads(&self) -> bool {
        self.reads
    }

    fn pick(&mut self, make: Make) {
        self.make = make;
        self.fields = vec![String::new(); make.fields().len()];
        self.security = 0;
        self.error = None;
        self.step = Step::Details;
    }

    /// Shows `content` as a code and checks that a reader gets it back.
    fn preview(&mut self, content: String) {
        self.code = Matrix::encode(&content);
        self.reads = self.code.as_ref().is_some_and(|m| {
            let (w, h, luma) = m.render(4, 4);
            qr::decode_luma(w, h, &luma).as_deref() == Some(content.as_str())
        });
        self.content = content;
        self.step = Step::Preview;
    }

    /// One step back; `true` when there is none and the page should leave.
    fn back(&mut self) -> bool {
        match self.step {
            Step::Pick => return true,
            Step::Details | Step::Library => self.step = Step::Pick,
            Step::Preview => self.step = if self.library_origin { Step::Library } else { Step::Details },
        }
        false
    }
}

fn title(st: &State) -> &'static str {
    match st.step {
        Step::Pick => "QR codes",
        Step::Details => st.make.title(),
        Step::Preview => "Your code",
        Step::Library => "QR library",
    }
}

/// Draws the page into `area`.
pub fn show(st: &mut State, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data) {
    let mut back = false;
    let mut next = None;
    let ppp = ctx.pixels_per_point;
    back |= header::page(ctx, area, "qr codes", title(st), |ui| {
        ui.spacing = 10.0;
        match st.step {
            Step::Pick => next = pick_view(st, ui, data),
            Step::Details => details_view(st, ui),
            Step::Preview => preview_view(st, ui, ppp, data),
            Step::Library => library_view(st, ui, data),
        }
    });
    if let Some(step) = next {
        st.step = step;
    }
    if back && st.back() {
        nav.back();
    }
    name_dialog(st, ctx, data);
}

/// The kinds, in two columns, and the way to the library.
fn pick_view(st: &mut State, ui: &mut Ui, data: &Data) -> Option<Step> {
    let mut go = None;
    let w = ui.available_width();
    let ink = ui.surface.text_color();
    // The library.
    let row = ui.allocate(vec2(w, 56.0));
    let r = ui.interact(ui.make_id("qr library row"), row, Sense::Click);
    let sink = flat_press(ui.ctx, &r);
    let shown = row.scale_from_center(sink, sink);
    ui.painter().fill(shown, 18.0, ink.fade(0.07));
    ui.painter().icon(shown.min + vec2(28.0, 28.0), 20.0, Icon::Layers, Color::INDIGO);
    let label = ui.layout_text("QR library", &TextStyle::new(16.0).weight(Weight::Medium));
    ui.painter().text(vec2(shown.min.x + 52.0, shown.center().y - label.size.y * 0.5), &label, ink);
    let count = ui.layout_text(&data.qr_library.len().to_string(), &TextStyle::new(15.0));
    let soft = ui.surface.secondary_color();
    ui.painter().text(
        vec2(shown.max.x - 40.0 - count.size.x, shown.center().y - count.size.y * 0.5),
        &count,
        soft,
    );
    ui.painter().icon(vec2(shown.max.x - 22.0, shown.center().y), 14.0, Icon::ChevronRight, ink.fade(0.4));
    if let Some(n) = ui.access(r.id, rust_glass::accessibility::Role::Button, row) {
        n.label("QR library");
    }
    if r.clicked {
        go = Some(Step::Library);
    }
    ui.space(6.0);
    ui.secondary("What is the code for?");
    let gap = 10.0;
    let col = (w - gap) / 2.0;
    for pair in Make::ALL.chunks(2) {
        let y = ui.allocate(vec2(w, 72.0));
        for (i, make) in pair.iter().enumerate() {
            let cell = Rect::from_min_size(vec2(y.min.x + i as f32 * (col + gap), y.min.y), vec2(col, 72.0));
            let tone = tone_of(*make);
            let r = ui.interact(ui.make_id(("qr kind", make.title())), cell, Sense::Click);
            let sink = flat_press(ui.ctx, &r);
            let shown = cell.scale_from_center(sink, sink);
            ui.painter().fill(shown, 20.0, tone.fade(0.14));
            ui.painter().icon(vec2(shown.min.x + 30.0, shown.center().y), 22.0, make.icon(), tone);
            let l = ui
                .layout_text(make.title(), &TextStyle::new(16.0).weight(Weight::Medium).truncate(col - 64.0));
            ui.painter().text(vec2(shown.min.x + 54.0, shown.center().y - l.size.y * 0.5), &l, ink);
            if let Some(n) = ui.access(r.id, rust_glass::accessibility::Role::Button, cell) {
                n.label(make.title());
            }
            if r.clicked {
                st.pick(*make);
                go = Some(Step::Details);
            }
        }
    }
    go
}

fn tone_of(make: Make) -> Color {
    match make {
        Make::Link => Color::BLUE,
        Make::Text => Color::ORANGE,
        Make::Contact => Color::PINK,
        Make::Wifi => Color::GREEN,
        Make::Email => Color::INDIGO,
        Make::Phone => Color::TEAL,
        Make::Sms => Color::PURPLE,
        Make::Location => Color::RED,
        Make::Event => Color::YELLOW,
    }
}

/// The fields of the chosen kind and the button that makes the code.
fn details_view(st: &mut State, ui: &mut Ui) {
    let w = ui.available_width();
    let make = st.make;
    for (i, hint) in make.fields().iter().enumerate() {
        if let Some(text) = st.fields.get_mut(i) {
            ui.add(TextEdit::new(text).hint(hint).width(w));
        }
    }
    if make == Make::Wifi {
        ui.add(Segmented::new(&mut st.security, &["WPA", "WEP", "Open"]).width(w));
    }
    if let Some(err) = st.error {
        let red = Color::RED;
        ui.styled_text(err, TextStyle::new(13.0), red);
    }
    ui.space(6.0);
    if ui.add(Button::new("Create code").prominent().width(w)).clicked {
        let security = ["WPA", "WEP", "nopass"][st.security.min(2)];
        match make.encode(&st.fields, security) {
            Ok(content) if Matrix::encode(&content).is_some() => {
                st.error = None;
                st.library_origin = false;
                st.preview(content);
            }
            Ok(_) => st.error = Some("That is too long for a code."),
            Err(e) => {
                st.error = Some(e);
                ui.ctx.haptic(Feel::Reject);
            }
        }
    }
}

/// The code on its plate, its check, and what can be done with it.
fn preview_view(st: &mut State, ui: &mut Ui, ppp: f32, data: &mut Data) {
    let w = ui.available_width();
    let ink = ui.surface.text_color();
    let soft = ui.surface.secondary_color();
    let Some(code) = st.code.clone() else {
        ui.secondary("There is no code to show.");
        return;
    };
    let module = code.module_for(PLATE_MAX, 4, ppp);
    let side = (code.size() + 8) as f32 * module;
    let slot = ui.allocate(vec2(w, side));
    let plate = Rect::from_min_size(
        vec2(((slot.center().x - side * 0.5) * ppp).round() / ppp, slot.min.y),
        Vec2::splat(side),
    );
    ui.painter().shadow(plate.translate(vec2(0.0, 2.0)), 22.0, 14.0, Color::black(0.12));
    ui.painter().fill(plate, 22.0, Color::WHITE);
    let rgb = INKS[st.ink.min(INKS.len() - 1)].1;
    let dark = Color::hex(rgb);
    code.paint(&mut ui.painter(), plate.min + Vec2::splat(4.0 * module), module, dark, |_| 1.0);
    // The check: a reader gets the content back.
    ui.space(4.0);
    let (icon, text, c) = if st.reads {
        (Icon::Check, "Reads correctly", Color::GREEN)
    } else {
        (Icon::Warning, "This style may not read. Try another ink.", Color::ORANGE)
    };
    let l = ui.layout_text(text, &TextStyle::new(14.0).weight(Weight::Medium));
    let r = ui.allocate(vec2(w, 22.0));
    let total = 18.0 + 6.0 + l.size.x;
    let x = r.center().x - total * 0.5;
    ui.painter().icon(vec2(x + 9.0, r.center().y), 16.0, icon, c);
    ui.painter().text(vec2(x + 24.0, r.center().y - l.size.y * 0.5), &l, c);
    let held = ui.layout_text(&st.content, &TextStyle::new(13.0).truncate(w));
    let r = ui.allocate(vec2(w, held.size.y + 2.0));
    ui.painter().text(vec2(r.center().x - held.size.x * 0.5, r.min.y), &held, soft);

    // The ink.
    ui.space(4.0);
    let row = ui.allocate(vec2(w, 40.0));
    let dot = 30.0;
    let gap = 18.0;
    let total = INKS.len() as f32 * dot + (INKS.len() - 1) as f32 * gap;
    for (i, (name, hex)) in INKS.iter().enumerate() {
        let c = vec2(row.center().x - total * 0.5 + dot * 0.5 + i as f32 * (dot + gap), row.center().y);
        let cell = Rect::from_center_size(c, Vec2::splat(40.0));
        let r = ui.interact(ui.make_id(("qr ink", i)), cell, Sense::Click);
        let on = ui.ctx.animate_bool(ui.make_id(("qr ink on", i)), st.ink == i, Tuning::new(0.3, 0.9));
        ui.painter().fill(Rect::from_center_size(c, Vec2::splat(dot)), Corner::Capsule, Color::hex(*hex));
        ui.painter().stroke(
            Rect::from_center_size(c, Vec2::splat(dot + 8.0)),
            Corner::Capsule,
            2.0,
            ink.fade(0.55 * smoothstep(0.0, 1.0, on)),
        );
        if let Some(n) = ui.access(r.id, rust_glass::accessibility::Role::Button, cell) {
            n.label(*name);
        }
        if r.clicked {
            st.ink = i;
            ui.ctx.haptic(Feel::Tap);
        }
    }

    // What to do with it.
    ui.space(6.0);
    let gap = 10.0;
    let each = (w - gap) / 2.0;
    ui.spacing = gap;
    let (mut save_image, mut library) = (false, false);
    ui.horizontal(|ui| {
        save_image = ui.add(Button::new("Save image").icon(Icon::Download).width(each)).clicked;
        library = ui.add(Button::new("Save to library").prominent().width(each)).clicked;
    });
    if save_image {
        let png = st.code.as_ref().and_then(|m| m.png(12));
        let written = png.is_some_and(|b| {
            data.data_dir.as_ref().is_some_and(|d| std::fs::write(d.join("qr-code.png"), b).is_ok())
        });
        ui.ctx.haptic(Feel::Confirm);
        ui.ctx.toast(
            Some(Icon::Check),
            if written { "Saved qr-code.png" } else { "The QR image is saved here" },
        );
    }
    if library {
        st.naming = true;
        st.name.clear();
        st.focus = 0;
    }
}

/// The saved codes, favourites first; a tap opens one, the star and the bin
/// are at the end of the row.
fn library_view(st: &mut State, ui: &mut Ui, data: &mut Data) {
    let w = ui.available_width();
    let ink = ui.surface.text_color();
    let soft = ui.surface.secondary_color();
    if data.qr_library.is_empty() {
        ui.space(24.0);
        ui.secondary("Codes you save show up here.");
        return;
    }
    let mut order: Vec<usize> = (0..data.qr_library.len()).collect();
    order.sort_by_key(|i| (!data.qr_library[*i].favorite, std::cmp::Reverse(data.qr_library[*i].id)));
    let (mut star, mut bin, mut open) = (None, None, None);
    for i in order {
        let c = &data.qr_library[i];
        let row = ui.allocate(vec2(w, 64.0));
        let r = ui.interact(ui.make_id(("qr saved", c.id)), row, Sense::Click);
        let sink = flat_press(ui.ctx, &r);
        let shown = row.scale_from_center(sink, sink);
        ui.painter().fill(shown, 18.0, ink.fade(0.07));
        let name = ui.layout_text(&c.name, &TextStyle::new(16.0).weight(Weight::Medium).truncate(w - 150.0));
        let what =
            ui.layout_text(&c.content.replace(['\r', '\n'], " "), &TextStyle::new(13.0).truncate(w - 150.0));
        let top = shown.center().y - (name.size.y + what.size.y) * 0.5;
        ui.painter().text(vec2(shown.min.x + 16.0, top), &name, ink);
        ui.painter().text(vec2(shown.min.x + 16.0, top + name.size.y), &what, soft);
        let s = Rect::from_center_size(vec2(shown.max.x - 70.0, shown.center().y), Vec2::splat(44.0));
        let b = Rect::from_center_size(vec2(shown.max.x - 26.0, shown.center().y), Vec2::splat(44.0));
        let sr = ui.interact(ui.make_id(("qr star", c.id)), s, Sense::Click);
        let br = ui.interact(ui.make_id(("qr bin", c.id)), b, Sense::Click);
        let star_icon = if c.favorite { Color::YELLOW } else { ink.fade(0.35) };
        ui.painter().icon(s.center(), 20.0, Icon::Star, star_icon);
        ui.painter().icon(b.center(), 19.0, Icon::Trash, ink.fade(0.45));
        for (rect, id, label) in [(s, sr.id, "Favourite"), (b, br.id, "Delete")] {
            if let Some(n) = ui.access(id, rust_glass::accessibility::Role::Button, rect) {
                n.label(label);
            }
        }
        if sr.clicked {
            star = Some(c.id);
        } else if br.clicked {
            bin = Some(c.id);
        } else if r.clicked {
            open = Some(c.content.clone());
        }
    }
    if let Some(id) = star
        && let Some(c) = data.qr_library.iter_mut().find(|c| c.id == id)
    {
        c.favorite = !c.favorite;
        ui.ctx.haptic(Feel::Tap);
    }
    if let Some(id) = bin {
        data.qr_library.retain(|c| c.id != id);
        ui.ctx.haptic(Feel::Fall);
        ui.ctx.toast(Some(Icon::Trash), "Removed from the library");
    }
    if let Some(content) = open {
        st.library_origin = true;
        st.preview(content);
    }
}

/// Naming a code to put it in the library.
fn name_dialog(st: &mut State, ctx: &mut Context, data: &mut Data) {
    let mut open = st.naming;
    let mut name = std::mem::take(&mut st.name);
    let first = st.focus < 4;
    if open {
        st.focus += 1;
    }
    let mut answer = None;
    modal(ctx, Id::new("qr name dialog"), &mut open, 320.0, |ui| {
        ui.spacing = 12.0;
        ui.align = Align::Center;
        let ink = ui.surface.text_color();
        ui.styled_text(
            "Save to library",
            TextStyle::new(17.0).weight(Weight::Semibold).align(TextAlign::Center),
            ink,
        );
        ui.align = Align::Start;
        let width = ui.available_width();
        let field = ui.allocate(vec2(width, 46.0));
        ui.painter().fill(field, 14.0, ink.fade(0.08));
        let valid = !name.trim().is_empty();
        ui.in_rect("qr name field", field.shrink2(vec2(14.0, 0.0)), |ui| {
            let id = ui.make_id("qr name");
            let out = Field::new(id, &mut name)
                .style(TextStyle::new(16.0))
                .hint("Name")
                .focus(first)
                .caret_at_end(true)
                .width(width - 28.0)
                .show(ui);
            if out.enter && valid {
                answer = Some(true);
            }
        });
        let gap = 10.0;
        let each = (width - gap) / 2.0;
        ui.spacing = gap;
        ui.horizontal(|ui| {
            if ui.add(Button::new("Cancel").width(each)).clicked {
                answer = Some(false);
            }
            if ui.add_enabled(valid, |ui| ui.add(Button::new("Save").prominent().width(each))).clicked {
                answer = Some(true);
            }
        });
    });
    if answer.is_some() {
        open = false;
    }
    if answer == Some(true) {
        let id = data.new_id();
        data.qr_library.push(SavedQr {
            id,
            name: name.trim().chars().take(100).collect(),
            content: st.content.clone(),
            favorite: false,
        });
        ctx.haptic(Feel::Confirm);
        ctx.toast(Some(Icon::Check), "Saved to the library");
        name.clear();
    }
    st.naming = open;
    st.name = name;
}
