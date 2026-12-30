//! QR codes, the maker (the Kotlin app's code toolkit): pick what the code is
//! for, fill in its details, see the code, check that it reads, save it to the
//! library or as an image. The library lists the saved ones, favourites first.
//!
//! The steps are one page that moves between four views; Back goes one step
//! back, and leaves the page from the first. Files and the share sheet are the
//! platform's (see `my_qr.rs`); here Save image writes beside the app's files.

use rust_glass::prelude::*;
use rust_glass::widgets::dialog::modal;
use rust_glass::widgets::press::flat_press;

use super::art::Style;
use super::payload::Make;
use super::{batch, editor};
use crate::kit::field::Field;
use crate::kit::header;
use crate::kit::chips;
use crate::kit::qr::Matrix;
use crate::mock::{Data, SavedQr};
use crate::shell::Nav;

/// Which list the library shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Collection,
    Batch,
}

/// What the name dialog is naming.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum Naming {
    #[default]
    No,
    Code,
    Design,
}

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


pub struct State {
    step: Step,
    make: Make,
    fields: Vec<String>,
    security: usize,
    error: Option<&'static str>,
    /// What the code on the preview holds, and its matrix.
    content: String,
    code: Option<Matrix>,
    ed: editor::Editor,
    tab: Tab,
    batch: batch::Batch,
    /// Choosing a saved design to wear.
    designs_open: bool,
    /// The preview was opened from the library: Back returns there.
    library_origin: bool,
    naming: Naming,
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
            ed: Default::default(),
            tab: Tab::Collection,
            batch: Default::default(),
            designs_open: false,
            library_origin: false,
            naming: Naming::No,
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
        self.ed.reads()
    }

    fn pick(&mut self, make: Make) {
        self.make = make;
        self.fields = vec![String::new(); make.fields().len()];
        self.security = 0;
        self.error = None;
        self.step = Step::Details;
    }

    /// Shows `content` as a code in `style`; the editor checks that a reader gets it back.
    fn preview(&mut self, content: String, style: Style) {
        self.code = Matrix::encode(&content);
        self.ed.open(style);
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
        Step::Pick => crate::i18n::tr("whatsnew_f_qr"),
        Step::Details => st.make.title(),
        Step::Preview => "Your code",
        Step::Library => "QR library",
    }
}

/// Draws the page into `area`.
pub fn show(st: &mut State, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data) {
    let mut back = false;
    let mut next = None;
    back |= header::page(ctx, area, "qr codes", title(st), |ui| {
        ui.spacing = 10.0;
        match st.step {
            Step::Pick => next = pick_view(st, ui, data),
            Step::Details => details_view(st, ui),
            Step::Preview => preview_view(st, ui, data),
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
    design_dialog(st, ctx, data);
    doc_dialog(st, ctx, data);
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
            ui.add(TextEdit::new(text).hint(crate::i18n::tt(hint)).width(w));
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
                st.preview(content, Style::default());
            }
            Ok(_) => st.error = Some("That is too long for a code."),
            Err(e) => {
                st.error = Some(e);
                ui.ctx.haptic(Feel::Reject);
            }
        }
    }
}

/// The code with its editor.
fn preview_view(st: &mut State, ui: &mut Ui, data: &mut Data) {
    if st.code.is_none() {
        ui.secondary("There is no code to show.");
        return;
    }
    let asked = editor::show(&mut st.ed, ui, data, &st.content);
    if asked.save_code {
        st.naming = Naming::Code;
        st.name.clear();
        st.focus = 0;
    } else if asked.save_design {
        st.naming = Naming::Design;
        st.name.clear();
        st.focus = 0;
    }
    if asked.choose_design {
        st.designs_open = true;
    }
}

/// The library: its two tabs.
fn library_view(st: &mut State, ui: &mut Ui, data: &mut Data) {
    ui.spacing = 8.0;
    ui.horizontal(|ui| {
        for (tab, label) in [(Tab::Collection, "Collection"), (Tab::Batch, "Batch")] {
            if chips::add(ui, ui.make_id(("qr tab", label)), label, st.tab == tab, false).clicked {
                st.tab = tab;
            }
        }
    });
    ui.space(4.0);
    ui.spacing = 10.0;
    match st.tab {
        Tab::Collection => collection_view(st, ui, data),
        Tab::Batch => batch::show(&mut st.batch, ui, data),
    }
}

/// The saved codes, favourites first; a tap opens one, the star and the bin
/// are at the end of the row.
fn collection_view(st: &mut State, ui: &mut Ui, data: &mut Data) {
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
        for (rect, id, label) in [(s, sr.id, "Favourite"), (b, br.id, crate::i18n::tr("common_delete"))] {
            if let Some(n) = ui.access(id, rust_glass::accessibility::Role::Button, rect) {
                n.label(label);
            }
        }
        if sr.clicked {
            star = Some(c.id);
        } else if br.clicked {
            bin = Some(c.id);
        } else if r.clicked {
            open = Some((c.content.clone(), c.style.clone()));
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
    if let Some((content, style)) = open {
        st.library_origin = true;
        st.preview(content, style);
    }
    extras(st, ui, data);
}

/// Saved designs and the scan history, under the collection.
fn extras(st: &mut State, ui: &mut Ui, data: &mut Data) {
    let w = ui.available_width();
    let ink = ui.surface.text_color();
    let soft = ui.surface.secondary_color();
    ui.space(10.0);
    ui.secondary("Designs");
    if data.qr_designs.is_empty() {
        ui.styled_text("Save a design in the editor to reuse its look.", TextStyle::new(13.0), soft);
    }
    let mut remove = None;
    for (i, (name, _)) in data.qr_designs.iter().enumerate() {
        let row = ui.allocate(vec2(w, 48.0));
        ui.painter().fill(row, 16.0, ink.fade(0.07));
        let l = ui.layout_text(name, &TextStyle::new(15.0).truncate(w - 80.0));
        ui.painter().text(vec2(row.min.x + 16.0, row.center().y - l.size.y * 0.5), &l, ink);
        let b = Rect::from_center_size(vec2(row.max.x - 26.0, row.center().y), Vec2::splat(44.0));
        let r = ui.interact(ui.make_id(("qr design bin", i)), b, Sense::Click);
        ui.painter().icon(b.center(), 19.0, Icon::Trash, ink.fade(0.45));
        if let Some(n) = ui.access(r.id, rust_glass::accessibility::Role::Button, b) {
            n.label(crate::i18n::tr("qr_delete_design"));
        }
        if r.clicked {
            remove = Some(i);
        }
    }
    if let Some(i) = remove {
        data.qr_designs.remove(i);
        ui.ctx.haptic(Feel::Fall);
    }
    ui.space(10.0);
    ui.secondary("Scan history");
    let mut keep = data.qr_keep_history;
    ui.horizontal(|ui| {
        ui.add(Toggle::new(&mut keep));
        ui.styled_text("Remember what I scan", TextStyle::new(15.0), ink);
    });
    if keep != data.qr_keep_history {
        data.qr_keep_history = keep;
        ui.ctx.haptic(Feel::Tap);
    }
    let mut open = None;
    for (i, text) in data.qr_history.iter().enumerate() {
        let row = ui.allocate(vec2(w, 48.0));
        let r = ui.interact(ui.make_id(("qr history", i)), row, Sense::Click);
        let sink = flat_press(ui.ctx, &r);
        let shown = row.scale_from_center(sink, sink);
        ui.painter().fill(shown, 16.0, ink.fade(0.07));
        let l = ui.layout_text(&text.replace(['\r', '\n'], " "), &TextStyle::new(14.0).truncate(w - 32.0));
        ui.painter().text(vec2(shown.min.x + 16.0, shown.center().y - l.size.y * 0.5), &l, ink);
        if r.clicked {
            open = Some(text.clone());
        }
    }
    if !data.qr_history.is_empty() && ui.add(Button::new("Clear history").width(w)).clicked {
        data.qr_history.clear();
        ui.ctx.haptic(Feel::Fall);
    }
    if let Some(text) = open {
        st.library_origin = true;
        st.preview(text, Style::default());
    }
}

/// Naming a code to put it in the library.
fn name_dialog(st: &mut State, ctx: &mut Context, data: &mut Data) {
    let mut open = st.naming != Naming::No;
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
            if st.naming == Naming::Design { crate::i18n::tr("qr_save_design") } else { "Save to library" },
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
                .hint(crate::i18n::tr("voice_name_hint"))
                .focus(first)
                .caret_at_end(true)
                .width(width - 28.0)
                .min_height(46.0)
                .centered()
                .show(ui);
            if out.enter && valid {
                answer = Some(true);
            }
        });
        let gap = 10.0;
        let each = (width - gap) / 2.0;
        ui.spacing = gap;
        ui.horizontal(|ui| {
            if ui.add(Button::new(crate::i18n::tr("common_cancel")).width(each)).clicked {
                answer = Some(false);
            }
            if ui.add_enabled(valid, |ui| ui.add(Button::new(crate::i18n::tr("common_save")).prominent().width(each))).clicked {
                answer = Some(true);
            }
        });
    });
    if answer.is_some() {
        open = false;
    }
    if answer == Some(true) {
        let name: String = name.trim().chars().take(100).collect();
        if st.naming == Naming::Design {
            data.qr_designs.retain(|(n, _)| *n != name);
            data.qr_designs.push((name.clone(), st.ed.style.clone()));
            data.qr_designs.sort_by_key(|(n, _)| n.to_lowercase());
            ctx.toast(Some(Icon::Check), "Design saved");
        } else {
            let id = data.new_id();
            data.qr_library.push(SavedQr {
                id,
                name: name.clone(),
                content: st.content.clone(),
                favorite: false,
                style: st.ed.style.clone(),
            });
            ctx.toast(Some(Icon::Check), "Saved to the library");
        }
        ctx.haptic(Feel::Confirm);
        st.name.clear();
    }
    if !open {
        st.naming = Naming::No;
    }
    if answer == Some(true) {
        st.name.clear();
    } else {
        st.name = name;
    }
}

/// A list of things to choose from, in a dialog.
fn pick_dialog(ctx: &mut Context, id: &'static str, title: &str, rows: &[String], empty: &str) -> Option<Option<usize>> {
    let mut open = true;
    let mut out = None;
    modal(ctx, Id::new(id), &mut open, 320.0, |ui| {
        ui.spacing = 8.0;
        let ink = ui.surface.text_color();
        ui.styled_text(title, TextStyle::new(17.0).weight(Weight::Semibold), ink);
        if rows.is_empty() {
            ui.secondary(empty);
        }
        let w = ui.available_width();
        for (i, name) in rows.iter().enumerate().take(12) {
            if ui.add(Button::new(name).width(w)).clicked {
                out = Some(Some(i));
            }
        }
        if ui.add(Button::new(crate::i18n::tr("common_cancel")).width(w)).clicked {
            out = Some(None);
        }
    });
    if !open { Some(None) } else { out }
}

/// Choosing a saved design to wear.
fn design_dialog(st: &mut State, ctx: &mut Context, data: &mut Data) {
    if !st.designs_open {
        return;
    }
    let names: Vec<String> = data.qr_designs.iter().map(|(n, _)| n.clone()).collect();
    match pick_dialog(ctx, "qr design dialog", "Choose design", &names, "No saved designs yet.") {
        Some(Some(i)) => {
            if let Some((_, style)) = data.qr_designs.get(i) {
                let mut style = style.clone();
                style.hydrate();
                st.ed.set_style(style);
            }
            st.designs_open = false;
        }
        Some(None) => st.designs_open = false,
        None => {}
    }
}

/// Choosing the PDF the code goes into.
fn doc_dialog(st: &mut State, ctx: &mut Context, data: &mut Data) {
    if let Some(file) = crate::host::take_files("qr-pdf").and_then(|f| f.into_iter().next()) {
        match data.backend.add_path(&file) {
            Ok(doc) => editor::stamp_into(&mut st.ed, ctx, data, doc, &st.content),
            Err(_) => ctx.toast(Some(Icon::Warning), "Couldn\u{2019}t open that PDF."),
        }
    }
    if !st.ed.choosing_doc {
        return;
    }
    let mut docs = editor::pdfs(data);
    docs.truncate(11);
    let mut names: Vec<String> = docs.iter().map(|d| d.1.clone()).collect();
    names.push("Choose a file\u{2026}".into());
    match pick_dialog(ctx, "qr doc dialog", "Which PDF?", &names, "") {
        Some(Some(i)) if i == docs.len() => {
            st.ed.choosing_doc = false;
            crate::host::pick_files(ctx, "qr-pdf", &["application/pdf"], false);
        }
        Some(Some(i)) => {
            st.ed.choosing_doc = false;
            if let Some((doc, _)) = docs.get(i) {
                editor::stamp_into(&mut st.ed, ctx, data, *doc, &st.content);
            }
        }
        Some(None) => st.ed.choosing_doc = false,
        None => {}
    }
}
