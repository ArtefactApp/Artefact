//! Filling a PDF's own form fields: a tap on a field acts on it (a check box
//! toggles, a radio button sets, a text field opens an editor over the page,
//! a combo box a list), and the editor steps from field to field.

use rust_glass::input::Key;
use rust_glass::prelude::*;
use rust_glass::widgets::dialog::modal;

use super::host::{EditHost, PageMap};
use super::model::*;
use super::suggest;
use super::{Annotator, Chrome, Goto};
use crate::kit::field::Field as TextField;

const BLOCKED: &str = "This tool is not available due to the document's security settings.";

/// A text field being filled.
#[derive(Clone, Debug)]
pub(super) struct FieldEdit {
    pub name: String,
    pub page: usize,
    pub rect: Rect,
    pub text: String,
    pub started_with: String,
    pub multiline: bool,
    pub password: bool,
    pub max_length: Option<usize>,
    pub focus: bool,
}

/// A combo or list field being chosen from.
#[derive(Clone, Debug)]
pub(super) struct Choice {
    pub name: String,
    pub options: Vec<(String, String)>,
    pub value: Option<String>,
}

/// The fields one can fill by typing or choosing, in the document's order.
fn fillable(fields: &[Field]) -> Vec<&Field> {
    fields.iter().filter(|f| f.is_fillable()).collect()
}

impl Annotator {
    /// A tap at the page point `pt` of `page`: does it land on a field? Acts
    /// on it and returns `true` when it does.
    pub(super) fn tap_field_at(&mut self, host: &mut dyn EditHost, page: usize, pt: Vec2) -> bool {
        let fields = host.fields();
        let Some(f) = fields.iter().rev().find(|f| f.page == page && f.rect.expand(2.0).contains(pt)) else {
            return false;
        };
        if f.read_only {
            return true;
        }
        if !host.can_fill_forms() {
            self.toasts.push((Some(Icon::Warning), BLOCKED.to_string()));
            return true;
        }
        self.tap_field(host, f);
        true
    }

    fn tap_field(&mut self, host: &mut dyn EditHost, f: &Field) {
        match f.kind {
            FieldKind::Checkbox => host.set_field(&f.name, FieldValue::On(!f.on)),
            FieldKind::Radio => {
                host.set_field(&f.name, FieldValue::Choice(f.export.clone().unwrap_or_default()))
            }
            FieldKind::Text => self.open_field(f),
            FieldKind::Combo | FieldKind::List => {
                self.choice =
                    Some(Choice { name: f.name.clone(), options: f.options.clone(), value: f.value.clone() });
            }
            FieldKind::Signature => self.sign_field_tapped(f),
            FieldKind::Button => {
                self.toasts.push((
                    Some(Icon::Info),
                    "This button sends the form online, which Artefact doesn't do.".to_string(),
                ));
            }
        }
    }

    fn open_field(&mut self, f: &Field) {
        let text = f.value.clone().unwrap_or_default();
        self.field_edit = Some(FieldEdit {
            name: f.name.clone(),
            page: f.page,
            rect: f.rect,
            started_with: text.clone(),
            text,
            multiline: f.multiline,
            password: f.password,
            max_length: f.max_length,
            focus: true,
        });
    }

    /// Commits the text of the field editor if it changed, and closes it.
    pub(super) fn commit_field(&mut self, host: &mut dyn EditHost) {
        if let Some(e) = self.field_edit.take()
            && e.text != e.started_with
        {
            if self.suggest_on && !e.password {
                self.prefs.remember_suggestion(&e.text);
            }
            host.set_field(&e.name, FieldValue::Text(e.text));
        }
    }

    /// Steps the editor to the next (`1`) or previous (`-1`) field.
    fn step_field(&mut self, host: &mut dyn EditHost, step: isize) {
        let Some(cur) = self.field_edit.as_ref().map(|e| e.name.clone()) else { return };
        self.commit_field(host);
        let fields = host.fields();
        let list = fillable(&fields);
        let Some(i) = list.iter().position(|f| f.name == cur) else { return };
        let j = i as isize + step;
        if j < 0 || j as usize >= list.len() {
            return;
        }
        let f = list[j as usize].clone();
        self.goto = Some(Goto { page: f.page, at: f.rect.min, from_top: 60.0 });
        self.open_field(&f);
    }

    /// The editor of a text field, its top bar (Reset, previous and next),
    /// and the list of a combo field.
    pub(super) fn field_ui(
        &mut self,
        ctx: &mut Context,
        info: &Chrome,
        map: &dyn PageMap,
        host: &mut dyn EditHost,
    ) {
        self.field_editor(ctx, info, map, host);
        self.choice_list(ctx, host);
    }

    fn field_editor(&mut self, ctx: &mut Context, info: &Chrome, map: &dyn PageMap, host: &mut dyn EditHost) {
        let Some(mut e) = self.field_edit.clone() else { return };
        let id = Id::new("annotate field editor");
        let layer = ctx.layer(id, Order::Bar);
        // A tap anywhere else commits.
        let catch = ctx.interact(id.with("catch"), Rect::EVERYTHING, Rect::EVERYTHING, layer, Sense::Click);
        // The page may scroll to put the field in view once.
        let r = map.rect_to_screen(e.page, e.rect);
        let usable = ctx.usable_area();
        if e.focus && (r.max.y > usable.max.y - 70.0 || r.min.y < info.area.min.y + 70.0) {
            self.goto = Some(Goto {
                page: e.page,
                at: e.rect.min,
                from_top: usable.height() * 0.12 + info.area.min.y,
            });
        }
        let scale = map.scale(e.page);
        let box_rect =
            Rect { min: r.min, max: vec2(r.max.x.max(r.min.x + 48.0), r.max.y.max(r.min.y + 14.0)) };
        let size =
            if e.multiline { (box_rect.height() * 0.25).min(12.0 * scale) } else { box_rect.height() * 0.6 };
        ctx.interact(id.with("block"), box_rect, Rect::EVERYTHING, layer, Sense::Hover);
        {
            let mut p = ctx.painter(layer, Rect::EVERYTHING);
            p.fill(box_rect, 1.0, Color::WHITE);
            p.stroke(box_rect, 1.0, 1.0, Color::hex(0x6E6E6E));
        }
        let mut ui = Ui::new(
            ctx,
            layer,
            id,
            box_rect.shrink2(vec2(
                4.0,
                if e.multiline { 2.0 } else { (box_rect.height() - size * 1.2).max(0.0) * 0.5 },
            )),
        );
        ui.max_rect.max.y = ui.max_rect.max.y.max(box_rect.max.y);
        let width = ui.available_width();
        let style = TextStyle::new(size.max(6.0));
        if e.password {
            // A TextEdit is a control high: that box, on the middle of the form's.
            let middle = Rect::from_center_size(box_rect.center(), vec2(width, ui.ctx.theme.control_height));
            ui.in_rect("password", middle, |ui| {
                ui.add(TextEdit::new(&mut e.text).password().frameless().width(width));
            });
        } else {
            let mut f = TextField::new(ui.make_id("field"), &mut e.text)
                .style(style)
                .ink(Color::BLACK)
                .caret_color(Color::hex(0x1473E6))
                .width(width)
                .focus(e.focus);
            if e.multiline {
                f = f.newline().min_height(box_rect.height() - 4.0);
            }
            let out = f.show(&mut ui);
            // Enter in a one line field goes to the next.
            if out.enter && !e.multiline {
                self.field_edit = Some(e.clone());
                self.step_field(host, 1);
                return;
            }
        }
        if let Some(max) = e.max_length
            && e.text.chars().count() > max
        {
            e.text = e.text.chars().take(max).collect();
        }
        // Words used in forms before, above the keyboard.
        let field_id = ui.make_id("field");
        let items = if self.suggest_on && !e.password { self.prefs.suggestions_for(&e.text) } else { Vec::new() };
        let bottom = ui.ctx.usable_area().max.y - 8.0;
        if let Some(i) = suggest::bar(ui.ctx, id.with("suggestions"), bottom, &items, Some(field_id)) {
            e.text = items[i].clone();
            let at = e.text.len();
            crate::kit::field::set_selection(ui.ctx, field_id, at, at);
        }
        e.focus = false;
        self.field_edit = Some(e);

        // The top bar: Reset at the left, previous and next at the right.
        let reset;
        let mut step = 0;
        {
            let row = Rect::from_min_size(
                vec2(info.area.min.x + 12.0, info.area.min.y + 6.0),
                vec2(info.area.width() - 24.0, 48.0),
            );
            let bid = id.with("bar");
            let blayer = ctx.layer(bid, Order::Popup);
            let mut g = Glass::new(row, Corner::Capsule, ctx.theme.regular);
            let a = ctx.prepare_glass(bid, &mut g, true);
            ctx.painter(blayer, Rect::EVERYTHING).glass(&g);
            let mut ui = Ui::new(ctx, blayer, bid, row.shrink2(vec2(8.0, 4.0)));
            ui.surface = a.surface();
            let ink = ui.surface.text_color();
            let t = ui.layout_text("Reset", &TextStyle::new(17.0).weight(Weight::Semibold));
            let rr = Rect::from_min_size(row.min + vec2(8.0, 0.0), vec2(t.size.x + 40.0, row.height()));
            let res = ui.interact(bid.with("reset"), rr, Sense::Click);
            ui.painter().text(
                vec2(rr.min.x + 20.0, rr.center().y - t.size.y * 0.5),
                &t,
                ink.fade(if res.held { 0.6 } else { 1.0 }),
            );
            reset = res.clicked;
            let fields = host.fields();
            let list = fillable(&fields);
            let at = list.iter().position(|f| Some(&f.name) == self.field_edit.as_ref().map(|e| &e.name));
            for (k, (icon, label, enabled, s)) in [
                (Icon::ChevronLeft, "Previous field", at.is_some_and(|i| i > 0), -1),
                (Icon::ChevronRight, "Next field", at.is_some_and(|i| i + 1 < list.len()), 1),
            ]
            .into_iter()
            .enumerate()
            {
                let b = Rect::from_center_size(
                    vec2(row.max.x - 30.0 - 46.0 * (1 - k) as f32, row.center().y),
                    Vec2::splat(44.0),
                );
                let res = ui.interact(bid.with(label), b, Sense::Click);
                if res.clicked && enabled {
                    step = s;
                    ui.ctx.haptic(Feel::Tap);
                }
                ui.painter().icon(b.center(), 22.0, icon, ink.fade(if enabled { 1.0 } else { 0.3 }));
            }
        }
        if reset && let Some(e) = &mut self.field_edit {
            e.text.clear();
            e.focus = true;
        }
        if step != 0 {
            self.step_field(host, step);
        } else if catch.clicked || ctx.input.take_key(Key::Escape) {
            self.commit_field(host);
        }
    }

    fn choice_list(&mut self, ctx: &mut Context, host: &mut dyn EditHost) {
        let id = Id::new("annotate choice list");
        let mut open = self.choice.is_some();
        let mut picked: Option<String> = None;
        let shown = self.choice.clone().or_else(|| ctx.get::<Option<Choice>>(id.with("last")));
        ctx.set(id.with("last"), shown.clone());
        let Some(c) = shown else { return };
        modal(ctx, id, &mut open, 300.0, |ui| {
            ScrollArea::new()
                .id("choice rows")
                .height(ui.available_height().clamp(120.0, 340.0))
                .fade(10.0, 10.0)
                .hide_bars()
                .show(ui, |ui| {
                    for (value, label) in &c.options {
                        let on = c.value.as_deref() == Some(value.as_str());
                        let text = if label.is_empty() { value } else { label };
                        if ui.add(Radio::new(on, text)).clicked {
                            picked = Some(value.clone());
                        }
                    }
                    if c.options.is_empty() {
                        ui.secondary("There is nothing to choose from.");
                    }
                });
        });
        if let Some(v) = picked {
            host.set_field(&c.name, FieldValue::Choice(v));
            self.choice = None;
        } else if !open {
            self.choice = None;
        }
    }

    /// The top bar of the field editor is up: the viewer's bars stay away.
    pub(super) fn editing_field(&self) -> bool {
        self.field_edit.is_some()
    }
}
