//! Fill & Sign: marks placed on a flat form (text, a cross, a tick, a dot,
//! a box, a line), the saved signature and initials, the sign panel, the
//! menu of a selected mark.

use rust_glass::Painter;
use rust_glass::path::{Path, Stroke};
use rust_glass::prelude::*;
use rust_glass::widgets::dialog::sheet;
use rust_glass::widgets::press::flat_press;

use super::bar::{self, Face, Item};
use super::commit::TextPrompt;
use super::glyph::Mark;
use super::host::{EditHost, PageMap};
use super::ink;
use super::layers::Ev;
use super::model::*;
use super::paint;
use super::{Annotator, Chrome};

/// The state of Fill & Sign.
pub(super) struct FillState {
    pub element: FillKind,
    /// The colours of the selected mark are out.
    pub palette: bool,
    pub sign_panel: bool,
    /// Where a signature goes once drawn.
    pub place_at: Option<(usize, Vec2, FillKind)>,
    /// A tap off the fields and marks: where Add Form Item opens (page, page
    /// point, screen point), and whether it is still to be opened.
    pub menu_at: Option<(usize, Vec2, Vec2)>,
    pub menu_ask: bool,
    /// Its More rows are open.
    pub menu_more: bool,
}

impl Default for FillState {
    fn default() -> Self {
        Self {
            element: FillKind::Text,
            palette: false,
            sign_panel: false,
            place_at: None,
            menu_at: None,
            menu_ask: false,
            menu_more: false,
        }
    }
}

/// What Add Form Item chose.
#[derive(Clone, Copy, Debug, PartialEq)]
enum FillPick {
    Mark(FillKind),
    Digital,
    FindFields,
    Signatures,
}

const ADD_MENU_W: f32 = 250.0;

/// The four colours of a selected mark's palette.
const MARK_COLORS: [Rgb; 4] = [0x000000, 0x0000FF, 0xE52237, 0x6AD928];

const ELEMENTS: [(FillKind, &str); 6] = [
    (FillKind::Text, "Add text"),
    (FillKind::Cross, "Add a cross"),
    (FillKind::Check, "Add a checkmark"),
    (FillKind::Dot, "Add a dot"),
    (FillKind::Box, "Add a rounded box"),
    (FillKind::Line, "Add a line"),
];

impl Annotator {
    pub(super) fn fill_items(&self, host: &mut dyn EditHost) -> Vec<Item<'static>> {
        let has_fields = host.fields().iter().any(|f| f.is_fillable() || f.kind != FieldKind::Button);
        let signing =
            matches!(self.fill.element, FillKind::Signature | FillKind::Initials) || self.fill.sign_panel;
        let mut items = Vec::new();
        if !has_fields {
            for (kind, label) in ELEMENTS {
                let face = match kind {
                    FillKind::Text => Face::A,
                    FillKind::Cross => Face::Icon(Icon::Close),
                    FillKind::Check => Face::Icon(Icon::Check),
                    FillKind::Dot => Face::Dot,
                    FillKind::Box => Face::Mark(Mark::Box),
                    _ => Face::Icon(Icon::Minus),
                };
                items.push(Item::Tool { face, label, on: self.fill.element == kind && !signing });
            }
            items.push(Item::Tool { face: Face::Mark(Mark::ScanText), label: "Find form fields", on: false });
        }
        items.push(Item::Tool {
            face: Face::Mark(Mark::Signature),
            label: "Sign or add initials",
            on: signing,
        });
        items
    }

    pub(super) fn fill_bar_tap(
        &mut self,
        ctx: &mut Context,
        host: &mut dyn EditHost,
        items: &[Item],
        i: usize,
    ) {
        let Item::Tool { label, .. } = items[i] else { return };
        self.fill.palette = false;
        self.selected = None;
        match label {
            "Sign or add initials" => {
                self.fill.sign_panel = !self.fill.sign_panel;
            }
            "Find form fields" => {
                let n = host.detect_fields();
                let text = if n == 0 {
                    "No places to fill in were found on this document".to_string()
                } else if n == 1 {
                    "1 field found. Tap it to fill it in.".to_string()
                } else {
                    format!("{n} fields found. Tap one to fill it in.")
                };
                ctx.toast(Some(Icon::Info), text);
            }
            _ => {
                if let Some((kind, _)) = ELEMENTS.iter().find(|(_, l)| *l == label) {
                    self.fill.element = *kind;
                    self.fill.sign_panel = false;
                }
            }
        }
    }

    /// A tap on the pages in Fill & Sign, as Preview's form filling: a placed
    /// mark is picked, a field is filled, anywhere else offers Add Form Item
    /// at the finger. Pages scroll under one finger meanwhile.
    pub(super) fn fill_tap(&mut self, map: &dyn PageMap, host: &mut dyn EditHost, at: Vec2) -> bool {
        let Some(page) = map.page_at(at) else {
            self.selected = None;
            return true;
        };
        let pt = map.to_page(page, at);
        let annots = host.annots();
        let hit = paint::on_page(&annots, page)
            .iter()
            .rev()
            .find(|a| a.kind.is_fill() && a.hit(pt, 6.0))
            .map(|a| a.id);
        if let Some(id) = hit {
            self.selected = Some(id);
            self.fill.palette = false;
            return true;
        }
        if self.selected.take().is_some() {
            self.fill.palette = false;
            return true;
        }
        if host.can_fill_forms() && self.tap_field_at(host, page, pt) {
            return true;
        }
        self.fill.menu_at = Some((page, pt, at));
        self.fill.menu_ask = true;
        self.fill.menu_more = false;
        true
    }

    /// Add Form Item to PDF, out of a drop at the finger: Text, a tick and a
    /// cross on top, the signature, initials, a dot and a box, and More with
    /// a line, a digital signature, finding the fields and the saved
    /// signatures.
    pub(super) fn fill_add_menu(&mut self, ctx: &mut Context, map: &dyn PageMap, host: &mut dyn EditHost) {
        use crate::kit::menu::{Art, Cell, Row, cells, menu_divider};
        let id = Id::new("fill add menu");
        if self.tool != Some(super::Tool::FillSign) {
            ctx.set_popup(id, false);
        } else if std::mem::take(&mut self.fill.menu_ask) {
            ctx.set_popup(id, true);
        }
        let Some((page, pt, at)) = self.fill.menu_at else { return };
        let anchor = Rect::from_center_size(at, Vec2::splat(18.0));
        let mut picked = None;
        let mut quick = None;
        let mut more = self.fill.menu_more;
        rust_glass::widgets::popup::popup(ctx, id, anchor, ADD_MENU_W, |ui| {
            let w = ui.available_width();
            let head = ui.allocate(vec2(w, 34.0));
            let l = ui.layout_text("Add Form Item to PDF", &TextStyle::new(15.0));
            let sec = ui.surface.secondary_color();
            ui.painter().text(vec2(head.min.x + 12.0, head.center().y - l.size.y * 0.5), &l, sec);
            let kinds = [FillKind::Text, FillKind::Check, FillKind::Cross];
            let row = [
                Cell { art: Mark::TextBox.into(), label: "Text", name: "Add Text", enabled: true },
                Cell { art: Icon::Check.into(), label: "Tick", name: "Add a Tick", enabled: true },
                Cell { art: Icon::Close.into(), label: "Cross", name: "Add a Cross", enabled: true },
            ];
            if let Some(i) = cells(ui, &row) {
                quick = Some(FillPick::Mark(kinds[i]));
            }
            menu_divider(ui);
            if Row::new("Add Signature", Mark::Signature).show(ui) {
                picked = Some(FillPick::Mark(FillKind::Signature));
            }
            if Row::new("Add Initials", Mark::Type).show(ui) {
                picked = Some(FillPick::Mark(FillKind::Initials));
            }
            if Row::new("Add Dot", Art::Dot).show(ui) {
                picked = Some(FillPick::Mark(FillKind::Dot));
            }
            if Row::new("Add Box", Mark::Box).show(ui) {
                picked = Some(FillPick::Mark(FillKind::Box));
            }
            if Row::new("More", Mark::More).expands(more).show(ui) {
                more = !more;
            }
            if more {
                if Row::new("Add Line", Mark::ShapeLine).show(ui) {
                    picked = Some(FillPick::Mark(FillKind::Line));
                }
                if Row::new("Sign with a Digital ID\u{2026}", Mark::Shield).show(ui) {
                    picked = Some(FillPick::Digital);
                }
                if Row::new("Add or Remove Signature\u{2026}", Mark::Signature).show(ui) {
                    picked = Some(FillPick::Signatures);
                }
                if Row::new("Find Form Fields", Mark::ScanText).show(ui) {
                    picked = Some(FillPick::FindFields);
                }
            }
        });
        self.fill.menu_more = more;
        if quick.is_some() {
            ctx.set_popup(id, false);
        }
        if let Some(p) = quick.or(picked) {
            self.fill_add(ctx, map, host, page, pt, p);
        }
    }

    fn fill_add(
        &mut self,
        ctx: &mut Context,
        map: &dyn PageMap,
        host: &mut dyn EditHost,
        page: usize,
        pt: Vec2,
        pick: FillPick,
    ) {
        let size = map.page_size(page);
        match pick {
            FillPick::Mark(FillKind::Text) => {
                self.text = Some(TextPrompt { page, at: pt });
                self.text_text.clear();
                self.text_focus = true;
                self.text_fill = true;
            }
            FillPick::Mark(kind @ (FillKind::Signature | FillKind::Initials)) => {
                let initials = kind == FillKind::Initials;
                match host.scribble(initials) {
                    Some(s) => self.place_scribble(host, page, pt, initials, &s, size),
                    None => {
                        self.fill.place_at = Some((page, pt, kind));
                        self.open_pad(initials);
                    }
                }
            }
            FillPick::Mark(kind) => self.place_mark(host, page, pt, kind, size),
            FillPick::Digital => self.start_cert_placing(ctx, host),
            FillPick::Signatures => self.fill.sign_panel = true,
            FillPick::FindFields => {
                let n = host.detect_fields();
                let text = match n {
                    0 => "No places to fill in were found on this document".to_string(),
                    1 => "1 field found. Tap it to fill it in.".to_string(),
                    _ => format!("{n} fields found. Tap one to fill it in."),
                };
                ctx.toast(Some(Icon::Info), text);
            }
        }
    }

    /// One touch of the Fill & Sign layer.
    pub(super) fn fill_event(&mut self, ev: Ev, ui: &mut Ui, map: &dyn PageMap, host: &mut dyn EditHost) {
        // Placing the box of a digital signature takes the finger first.
        if self.cert_event(ev, ui, map, host) {
            return;
        }
        let Ev::Up(at, false) = ev else { return };
        let Some(page) = map.page_at(at) else { return };
        let pt = map.to_page(page, at);
        let annots = host.annots();
        // A placed mark within 6 points is selected; another tap deselects.
        let hit = paint::on_page(&annots, page)
            .iter()
            .rev()
            .find(|a| a.kind.is_fill() && a.hit(pt, 6.0))
            .map(|a| a.id);
        if let Some(id) = hit {
            self.selected = Some(id);
            self.fill.palette = false;
            return;
        }
        if self.selected.take().is_some() {
            self.fill.palette = false;
            return;
        }
        let signing = matches!(self.fill.element, FillKind::Signature | FillKind::Initials);
        let fields = host.fields();
        let has_fields = fields.iter().any(|f| f.kind != FieldKind::Button);
        if !signing && self.tap_field_at(host, page, pt) {
            return;
        }
        if has_fields && !signing {
            return;
        }
        let size = map.page_size(page);
        match self.fill.element {
            FillKind::Text => {
                self.text = Some(TextPrompt { page, at: pt });
                self.text_text.clear();
                self.text_focus = true;
                self.text_fill = true;
            }
            FillKind::Signature | FillKind::Initials => {
                let initials = self.fill.element == FillKind::Initials;
                match self.fill_pending_scribble.take().or_else(|| host.scribble(initials)) {
                    Some(s) => {
                        self.place_scribble(host, page, pt, initials, &s, size);
                        // On a form the next tap fills a field again.
                        if has_fields {
                            self.fill.element = FillKind::Text;
                        }
                    }
                    None => {
                        self.fill.place_at = Some((page, pt, self.fill.element));
                        self.open_pad(initials);
                    }
                }
            }
            kind => self.place_mark(host, page, pt, kind, size),
        }
    }

    /// A mark of the kind placed at `at`, its size by the Fill & Sign size.
    pub(super) fn place_mark(
        &mut self,
        host: &mut dyn EditHost,
        page: usize,
        at: Vec2,
        kind: FillKind,
        page_size: Vec2,
    ) {
        let r = self.prefs.fill_size;
        let (w, h) = match kind {
            FillKind::Cross | FillKind::Check | FillKind::Dot => (r * 1.4, r * 1.4),
            FillKind::Line => (r * 5.0, r * 0.8),
            FillKind::Box => (r * 4.0, r * 2.0),
            _ => (r * 4.0, r * 2.0),
        };
        let min = vec2(
            (at.x - w * 0.5).clamp(0.0, (page_size.x - w).max(0.0)),
            (at.y - h * 0.5).clamp(0.0, (page_size.y - h).max(0.0)),
        );
        let mut a = self.base(page, Kind::Fill(kind));
        a.rgb = self.prefs.fill_color;
        a.font_size = r;
        a.rect = Rect::from_min_size(min, vec2(w, h));
        self.add(host, a, self.clock);
    }

    /// A typed text of Fill & Sign.
    pub(super) fn place_fill_text(&mut self, host: &mut dyn EditHost, page: usize, at: Vec2, text: &str) {
        let text = text.trim_end();
        if text.trim().is_empty() {
            return;
        }
        let r = self.prefs.fill_size;
        let laid = super::textbox::layout(text, r, 400.0);
        let mut a = self.base(page, Kind::Fill(FillKind::Text));
        a.rgb = self.prefs.fill_color;
        a.font_size = r;
        a.rect = Rect::from_min_size(at, laid.size);
        a.text = laid.lines.iter().map(|l| l.trim_end()).collect::<Vec<_>>().join("\n");
        self.add(host, a, self.clock);
    }

    /// The saved signature or initials, as a mark centred on `at`.
    pub(super) fn place_scribble(
        &mut self,
        host: &mut dyn EditHost,
        page: usize,
        at: Vec2,
        initials: bool,
        s: &Scribble,
        page_size: Vec2,
    ) {
        let h = if initials { 26.0 } else { 40.0 };
        let w = (s.aspect * h).clamp(h * 0.5, 240.0);
        let min = vec2(
            (at.x - w * 0.5).clamp(0.0, (page_size.x - w).max(0.0)),
            (at.y - h * 0.5).clamp(0.0, (page_size.y - h).max(0.0)),
        );
        let k = w / s.aspect.max(1e-3);
        let mut a =
            self.base(page, Kind::Fill(if initials { FillKind::Initials } else { FillKind::Signature }));
        a.rgb = self.prefs.fill_color;
        a.rect = Rect::from_min_size(min, vec2(w, h));
        a.strokes = s
            .strokes
            .iter()
            .map(|st| st.iter().map(|p| min + vec2(p.x * k, p.y * k.min(h))).collect())
            .collect();
        self.add(host, a, self.clock);
    }

    // ----- the selected mark's menu

    /// The menu over the selected mark: smaller, bigger, colour, delete.
    pub(super) fn fill_menu(
        &mut self,
        ctx: &mut Context,
        map: &dyn PageMap,
        host: &mut dyn EditHost,
        info: &Chrome,
    ) {
        let id = Id::new("annotate fill menu");
        let annots = host.annots();
        let sel = self.selected.and_then(|s| annots.iter().find(|a| a.id == s && a.kind.is_fill())).cloned();
        let show = sel.is_some() && self.tool == Some(super::Tool::FillSign);
        let t = ctx.animate_bool(id.with("show"), show, Tuning::new(0.34, 0.9));
        let shown = sel.or_else(|| ctx.get::<Option<Annot>>(id.with("last")));
        ctx.set(id.with("last"), shown.clone());
        if t < 0.004 {
            return;
        }
        let Some(a) = shown else { return };
        let Some(page) = map.page_rect(a.id.page) else { return };
        let _ = page;
        let el = map.rect_to_screen(a.id.page, a.rect);
        let w = 4.0 * 46.0 + 12.0;
        let x = el.min.x.max(info.area.min.x + 8.0).min(info.area.max.x - w - 8.0);
        let y = (el.min.y - 64.0).max(info.area.min.y + 64.0);
        let rect = Rect::from_min_size(vec2(x, y + (1.0 - t) * 8.0), vec2(w, 46.0));
        let layer = ctx.layer(id, Order::Bar);
        ctx.interact(id.with("block"), rect.expand(4.0), Rect::EVERYTHING, layer, Sense::Hover);
        let mut g = Glass::new(rect, Corner::Capsule, ctx.theme.regular).presence(t.clamp(0.0, 1.0));
        let backdrop = ctx.prepare_glass(id, &mut g, true);
        ctx.painter(layer, Rect::EVERYTHING).glass(&g);
        let mut ui = Ui::new(ctx, layer, id, rect);
        ui.surface = backdrop.surface();
        ui.opacity = t.clamp(0.0, 1.0);
        let ink = ui.surface.text_color();
        let mut act = None;
        let items = [
            (Face::Mark(Mark::Smaller), "Smaller"),
            (Face::Mark(Mark::Bigger), "Bigger"),
            (Face::Icon(Icon::Palette), "Colour"),
            (Face::Icon(Icon::Trash), "Delete"),
        ];
        for (i, (face, label)) in items.iter().enumerate() {
            let r = Rect::from_min_size(rect.min + vec2(6.0 + 46.0 * i as f32, 0.0), vec2(46.0, 46.0));
            let res = ui.interact(id.with(i), r, Sense::Click);
            let k = flat_press(ui.ctx, &res);
            if res.clicked {
                act = Some(i);
                ui.ctx.haptic(Feel::Tap);
            }
            if let Some(n) = ui.access(res.id, rust_glass::accessibility::Role::Button, r) {
                n.label(*label);
            }
            let on = i == 2 && self.fill.palette;
            if on {
                ui.painter().fill(r.shrink(5.0), Corner::Capsule, ink.fade(0.12));
            }
            let color = if i == 3 { Color::hex(0xFF5B4F) } else { ink };
            bar::face_draw(&mut ui, r.center(), 22.0 * k, *face, color);
        }
        match act {
            Some(0) if a.rect.width() / 1.2 >= 3.0 => host.edit(a.id, Edit::Scale(1.0 / 1.2)),
            Some(1) if a.rect.width() * 1.2 <= 2000.0 => host.edit(a.id, Edit::Scale(1.2)),
            Some(2) => self.fill.palette = !self.fill.palette,
            Some(3) => {
                host.delete(a.id);
                self.selected = None;
                self.fill.palette = false;
            }
            _ => {}
        }
        // The colours.
        if self.fill.palette && show {
            let prect =
                Rect::from_min_size(vec2(rect.min.x, rect.max.y + 6.0), vec2(4.0 * 36.0 + 16.0, 44.0));
            let pid = id.with("palette");
            let mut g = Glass::new(prect, Corner::Capsule, ctx.theme.regular);
            let b = ctx.prepare_glass(pid, &mut g, true);
            let pl = ctx.layer(pid, Order::Bar);
            ctx.painter(pl, Rect::EVERYTHING).glass(&g);
            let _ = b;
            let mut chosen = None;
            let mut ui = Ui::new(ctx, pl, pid, prect);
            for (i, c) in MARK_COLORS.iter().enumerate() {
                let r = Rect::from_center_size(
                    vec2(prect.min.x + 26.0 + 36.0 * i as f32, prect.center().y),
                    Vec2::splat(36.0),
                );
                let res = ui.interact(pid.with(i), r, Sense::Click);
                let k = flat_press(ui.ctx, &res);
                if res.clicked {
                    chosen = Some(*c);
                }
                let d = Rect::from_center_size(r.center(), Vec2::splat(26.0 * k));
                let mut p = ui.painter();
                p.fill(d, Corner::Capsule, color_of(*c));
                p.stroke(
                    d,
                    Corner::Capsule,
                    if *c == a.rgb { 2.5 } else { 1.0 },
                    if *c == a.rgb { Color::white(0.95) } else { Color::black(0.15) },
                );
            }
            if let Some(c) = chosen {
                self.prefs.fill_color = c;
                host.edit(a.id, Edit::Color(c));
            }
        }
    }

    // ----- the sign panel

    /// The sheet over the sub-toolbar: the saved signature and initials, and
    /// signing with a digital ID.
    pub(super) fn sign_panel(&mut self, ctx: &mut Context, host: &mut dyn EditHost) {
        let id = Id::new("annotate sign panel");
        let mut open = self.fill.sign_panel && self.tool == Some(super::Tool::FillSign);
        let was = open;
        let sig = host.scribble(false);
        let ini = host.scribble(true);
        let mut act: Option<u8> = None;
        let width = (ctx.screen.width() - 16.0).min(560.0);
        sheet(ctx, id, &mut open, width, 350.0, |ui| {
            let ink = ui.surface.text_color();
            let h = ui.layout_text("Fill & Sign", &TextStyle::new(20.0).weight(Weight::Semibold));
            let r = ui.allocate(h.size);
            ui.painter().text(r.min, &h, ink);
            ui.space(8.0);
            for (n, (label, saved, kind)) in
                [("Add signature", &sig, 0u8), ("Add initials", &ini, 1u8)].into_iter().enumerate()
            {
                let _ = n;
                let rect = ui.allocate(vec2(ui.available_width(), 64.0));
                let res = ui.interact(ui.make_id(("sign box", kind)), rect, Sense::Click);
                let k = flat_press(ui.ctx, &res);
                let b = rect.scale_from_center(k, k);
                let dashed = Stroke::new(1.0).dash(&[5.0, 4.0], 0.0);
                let mut path = Path::new();
                path.rect(b.shrink(1.0));
                ui.painter().stroke_path(&path, &dashed, ink.fade(0.4));
                match saved {
                    Some(s) => {
                        // Always on white, so dark ink shows in the dark theme.
                        let card = Rect::from_min_size(
                            b.min + vec2(8.0, 6.0),
                            vec2((s.aspect * 48.0).clamp(40.0, b.width() - 70.0) + 12.0, 52.0),
                        );
                        ui.painter().fill(card, 4.0, Color::WHITE);
                        draw_scribble(&mut ui.painter(), card.shrink2(vec2(6.0, 2.0)), s, Color::BLACK, 1.6);
                        let tr =
                            Rect::from_center_size(vec2(b.max.x - 28.0, b.center().y), Vec2::splat(40.0));
                        let tres = ui.interact(ui.make_id(("clear sign", kind)), tr, Sense::Click);
                        ui.painter().icon(tr.center(), 20.0, Icon::Trash, Color::hex(0xFF5B4F));
                        if tres.clicked {
                            act = Some(10 + kind);
                        }
                    }
                    None => {
                        let t = ui.layout_text(label, &TextStyle::new(16.0));
                        let mut p = ui.painter();
                        p.text(vec2(b.min.x + 22.0, b.center().y - t.size.y * 0.5), &t, ink);
                        p.icon(vec2(b.max.x - 28.0, b.center().y), 22.0, Icon::Plus, ink);
                    }
                }
                if res.clicked && act.is_none() {
                    act = Some(kind);
                }
                ui.space(8.0);
            }
            ui.space(4.0);
            let row = ui.allocate(vec2(ui.available_width(), 48.0));
            let res = ui.interact(ui.make_id("digital id row"), row, Sense::Click);
            let accent = Color::hex(0x5E5CE6);
            let tile = Rect::from_center_size(vec2(row.min.x + 22.0, row.center().y), Vec2::splat(30.0));
            let t = ui.layout_text("Sign with a digital ID", &TextStyle::new(16.0));
            let mut p = ui.painter();
            p.fill(tile, 9.0, accent);
            p.text(vec2(tile.max.x + 14.0, row.center().y - t.size.y * 0.5), &t, ink);
            p.icon(vec2(row.max.x - 16.0, row.center().y), 19.0, Icon::ChevronRight, ink.fade(0.5));
            glyph_on(ui, tile.center(), 17.0, Mark::Shield, Color::WHITE);
            if res.clicked {
                act = Some(2);
            }
        });
        if was && !open {
            self.fill.sign_panel = false;
        }
        match act {
            Some(k @ 0..=1) => {
                let initials = k == 1;
                self.fill.sign_panel = false;
                if (if initials { &ini } else { &sig }).is_some() {
                    self.fill.element = if initials { FillKind::Initials } else { FillKind::Signature };
                    ctx.toast(
                        Some(Icon::Info),
                        if initials {
                            "Tap where you want to place your initials"
                        } else {
                            "Tap where you want to place your signature"
                        },
                    );
                } else {
                    self.fill.place_at = None;
                    self.open_pad(initials);
                }
            }
            Some(k @ 10..=11) => host.set_scribble(k == 11, None),
            Some(2) => {
                self.fill.sign_panel = false;
                self.start_cert_placing(ctx, host);
            }
            _ => {}
        }
    }
}

fn glyph_on(ui: &mut Ui, c: Vec2, size: f32, mark: Mark, color: Color) {
    super::glyph::draw(ui, c, size, mark, color);
}

/// A saved signature in `r`, scaled to fit it.
pub(super) fn draw_scribble(p: &mut Painter, r: Rect, s: &Scribble, color: Color, width: f32) {
    if s.is_empty() {
        return;
    }
    let k = (r.height()).min(r.width() / s.aspect.max(1e-3));
    let o = r.center() - vec2(s.aspect * k, k) * 0.5;
    let pen = ink::pen(width);
    for st in &s.strokes {
        let pts: Vec<Vec2> = st.iter().map(|q| o + *q * k).collect();
        p.stroke_path(&ink::smooth(&pts), &pen, color);
    }
}

/// Where a mark is on the sub-toolbar's Chrome, for pickers: unused.
#[allow(dead_code)]
fn _chrome(_: &Chrome) {}
