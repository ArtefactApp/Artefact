//! Two tools of More tools that work on the page itself: Measure (a distance
//! from two taps, a perimeter or an area from taps and Done, or the page's
//! scale from two points a known distance apart) and Add link (drag a box,
//! then choose a web address or a page). The engine does the measuring and
//! writes the link (`measure_*`, `link_add`); this collects the taps, draws
//! the shape with its reading and asks for the result.

use rust_glass::prelude::*;

use super::bars;
use super::canvas::{Overlay, PageMap};
use crate::backend::{Backend, Ticket};
use crate::mock::DocId;

/// What Measure takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Distance,
    Perimeter,
    Area,
    Scale,
}

impl Mode {
    const ALL: [Mode; 4] = [Mode::Distance, Mode::Perimeter, Mode::Area, Mode::Scale];

    fn label(self) -> &'static str {
        match self {
            Mode::Distance => "Distance",
            Mode::Perimeter => "Perimeter",
            Mode::Area => "Area",
            Mode::Scale => "Scale",
        }
    }

    fn kind(self) -> &'static str {
        match self {
            Mode::Perimeter => "perimeter",
            Mode::Area => "area",
            _ => "distance",
        }
    }
}

/// Which tool is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Measure,
    Link,
}

const UNITS: [&str; 5] = ["mm", "cm", "m", "in", "ft"];

/// The two tools' state; one lives in the viewer.
pub struct Tools {
    tool: Option<Tool>,
    mode: Mode,
    page: Option<usize>,
    points: Vec<Vec2>,
    reading: Option<String>,
    /// Ask the engine for the live reading.
    want_reading: bool,
    /// Add what is collected as a measurement.
    commit: bool,
    /// Leave once the measurement is added.
    leaving: bool,
    ticket: Option<Ticket>,
    calibrating: bool,
    distance: String,
    unit: usize,
    /// Add link: the box being dragged (page, from, to), in page points.
    link: Option<(usize, Vec2, Vec2)>,
    choosing: bool,
    web: bool,
    url: String,
    number: String,
    link_error: bool,
}

impl Default for Tools {
    fn default() -> Self {
        Tools {
            tool: None,
            mode: Mode::Distance,
            page: None,
            points: Vec::new(),
            reading: None,
            want_reading: false,
            commit: false,
            leaving: false,
            ticket: None,
            calibrating: false,
            distance: String::new(),
            unit: 2,
            link: None,
            choosing: false,
            web: true,
            url: String::new(),
            number: String::new(),
            link_error: false,
        }
    }
}

impl Tools {
    pub fn is_on(&self) -> bool {
        self.tool.is_some()
    }

    pub fn start(&mut self, tool: Tool) {
        *self = Tools { tool: Some(tool), ..Tools::default() };
    }

    pub fn leave(&mut self) {
        *self = Tools::default();
    }

    /// Back: closes a dialog, else leaves. True when it took the press.
    pub fn back(&mut self) -> bool {
        if self.tool.is_none() {
            return false;
        }
        if self.choosing {
            self.choosing = false;
            self.link = None;
            return true;
        }
        if self.calibrating {
            self.calibrating = false;
            self.points.clear();
            self.page = None;
            return true;
        }
        self.commit_if_complete();
        if self.commit {
            self.leaving = true;
        } else {
            self.leave();
        }
        true
    }

    fn clear_points(&mut self) {
        self.page = None;
        self.points.clear();
        self.reading = None;
        self.calibrating = false;
    }

    fn complete(&self) -> bool {
        match self.mode {
            Mode::Distance | Mode::Perimeter => self.points.len() >= 2,
            Mode::Area => self.points.len() >= 3,
            Mode::Scale => false,
        }
    }

    fn commit_if_complete(&mut self) {
        if self.tool == Some(Tool::Measure) && self.complete() {
            self.commit = true;
        }
    }

    fn points_json(&self) -> serde_json::Value {
        serde_json::Value::Array(self.points.iter().map(|p| serde_json::json!([p.x, p.y])).collect())
    }

    /// The tool's bar, its dialogs, and the engine calls it asked for. Call
    /// once a frame while the pages show. Hides the other bars while on.
    pub fn chrome(&mut self, ctx: &mut Context, area: Rect, backend: &mut dyn Backend, doc: DocId, pages: usize) {
        let Some(tool) = self.tool else { return };
        // The reading that was asked for.
        if let Some(t) = self.ticket
            && let Some(done) = backend.take_done(t)
        {
            self.ticket = None;
            if let Ok(text) = done {
                self.reading = serde_json::from_str::<serde_json::Value>(&text)
                    .ok()
                    .and_then(|v| v.get("reading")?.get("label")?.as_str().map(str::to_string))
                    .filter(|s| !s.trim().is_empty())
                    .map(|s| s.replace("^2", "\u{b2}").replace("^3", "\u{b3}"));
            }
        }
        if self.want_reading && self.ticket.is_none() {
            self.want_reading = false;
            if let (Some(page), true) = (self.page, self.points.len() >= 2 && self.mode != Mode::Scale) {
                let args = serde_json::json!({ "page": page + 1, "points": self.points_json(), "type": self.mode.kind() });
                self.ticket = Some(backend.tool(doc, "measure_info", &args.to_string()));
            } else {
                self.reading = None;
            }
        }
        if self.commit {
            self.commit = false;
            if let (Some(page), true) = (self.page, self.complete()) {
                let args = serde_json::json!({ "page": page + 1, "points": self.points_json() });
                backend.tool(doc, &format!("measure_{}", self.mode.kind()), &args.to_string());
                ctx.toast(Some(Icon::Check), "Measurement added");
            }
            self.clear_points();
        }

        // The bar: Back, the modes (Measure) or the hint (Add link), Done.
        let id = Id::new("viewer extras bar");
        let row = Rect::from_min_size(area.min, vec2(area.width(), bars::TOP_H));
        let layer = ctx.layer(id, Order::Bar);
        let mut ui = Ui::new(ctx, layer, id, row);
        let mut back = false;
        let mut done = false;
        let mut mode = self.mode;
        bars::sized(&mut ui, |ui| {
            let cy = row.center().y;
            let b = Vec2::splat(bars::BUTTON);
            let r = Rect::from_center_size(vec2(row.min.x + bars::SIDE + bars::BUTTON * 0.5, cy), b);
            ui.in_rect("extras back", r, |ui| {
                if ui.add(Button::icon_only(Icon::ChevronLeft).back_beat()).clicked() {
                    back = true;
                }
            });
            let ok = Rect::from_center_size(vec2(row.max.x - bars::SIDE - bars::BUTTON * 0.5, cy), b);
            ui.in_rect("extras done", ok, |ui| {
                if ui.add(Button::icon_only(Icon::Check)).clicked() {
                    done = true;
                }
            });
            let mid = Rect {
                min: vec2(r.max.x + 8.0, cy - 25.0),
                max: vec2(ok.min.x - 8.0, cy + 25.0),
            };
            ui.in_rect("extras mid", mid, |ui| {
                if tool == Tool::Measure {
                    let mut i = Mode::ALL.iter().position(|m| *m == mode).unwrap_or(0);
                    let labels: Vec<&str> = Mode::ALL.iter().map(|m| m.label()).collect();
                    ui.add(Segmented::new(&mut i, &labels).width(mid.width()));
                    mode = Mode::ALL[i];
                } else {
                    let ink = ui.ctx.theme.text_color();
                    ui.styled_text("Drag a box for the link", TextStyle::new(15.0).weight(Weight::Semibold), ink);
                }
            });
        });
        drop(ui);
        if mode != self.mode {
            self.mode = mode;
            self.clear_points();
        }
        if back {
            self.back();
            return;
        }
        if done {
            self.commit_if_complete();
            self.leaving = true;
        }
        if self.leaving && !self.commit {
            self.leave();
            return;
        }

        if self.calibrating {
            self.scale_dialog(ctx, backend, doc);
        }
        if self.choosing {
            self.link_dialog(ctx, backend, doc, pages);
        }
    }

    /// Two points a known distance apart set the page's scale.
    fn scale_dialog(&mut self, ctx: &mut Context, backend: &mut dyn Backend, doc: DocId) {
        let mut open = true;
        let mut set = false;
        let mut cancel = false;
        let value = self.distance.replace(',', ".").parse::<f64>().ok().filter(|v| *v > 0.0);
        modal(ctx, Id::new("viewer scale"), &mut open, 320.0, |ui| {
            let ink = ui.surface.text_color();
            ui.styled_text("Set the scale", TextStyle::new(17.0).weight(Weight::Semibold), ink);
            let w = ui.available_width();
            ui.styled_text(
                "How far apart are the two points in real life?",
                TextStyle::new(14.0).wrap(w),
                ui.surface.secondary_color(),
            );
            ui.space(6.0);
            let r = ui.add(TextEdit::new(&mut self.distance).hint("Distance").width(w));
            if !r.focused && self.distance.is_empty() {
                ui.ctx.set_focus(Some(r.id));
            }
            self.distance.retain(|c| c.is_ascii_digit() || c == '.' || c == ',');
            ui.space(6.0);
            let mut unit = self.unit;
            ui.add(Segmented::new(&mut unit, &UNITS).width(w));
            self.unit = unit;
            ui.space(6.0);
            let bw = (w - 10.0) * 0.5;
            ui.spacing = 10.0;
            ui.horizontal(|ui| {
                if ui.add(Button::new("Cancel").width(bw)).clicked() {
                    cancel = true;
                }
                let ok = ui.add_enabled(value.is_some(), |ui| ui.add(Button::new("Done").prominent().width(bw)).clicked());
                if ok {
                    set = true;
                }
            });
        });
        if set && let (Some(v), Some(page)) = (value, self.page) {
            let pts: Vec<serde_json::Value> = self.points.iter().take(2).map(|p| serde_json::json!([p.x, p.y])).collect();
            let args = serde_json::json!({
                "page": page + 1, "points": pts, "distance": v, "unit": UNITS[self.unit.min(UNITS.len() - 1)]
            });
            backend.tool(doc, "measure_scale", &args.to_string());
            ctx.toast(Some(Icon::Check), "Scale set");
            self.clear_points();
        } else if cancel || !open {
            self.clear_points();
        }
    }

    /// The box is drawn: a web address or a page of the document.
    fn link_dialog(&mut self, ctx: &mut Context, backend: &mut dyn Backend, doc: DocId, pages: usize) {
        let Some((page, a, b)) = self.link else {
            self.choosing = false;
            return;
        };
        let mut open = true;
        let mut add = false;
        let mut cancel = false;
        let web = self.web;
        let address = web_address(&self.url);
        let target = self.number.parse::<usize>().ok().filter(|n| (1..=pages).contains(n));
        let ready = if web { address.is_some() } else { target.is_some() };
        modal(ctx, Id::new("viewer add link"), &mut open, 320.0, |ui| {
            let ink = ui.surface.text_color();
            ui.styled_text("Add link", TextStyle::new(17.0).weight(Weight::Semibold), ink);
            ui.space(4.0);
            let w = ui.available_width();
            let mut which = if web { 0 } else { 1 };
            ui.add(Segmented::new(&mut which, &["Web address", "Page"]).width(w));
            self.web = which == 0;
            ui.space(4.0);
            if self.web {
                let r = ui.add(TextEdit::new(&mut self.url).hint("Web address").width(w));
                if !r.focused && self.url.is_empty() {
                    ui.ctx.set_focus(Some(r.id));
                }
            } else {
                let hint = format!("Page number (1 - {pages})");
                ui.add(TextEdit::new(&mut self.number).hint(&hint).width(w));
                self.number.retain(|c| c.is_ascii_digit());
                self.number.truncate(6);
            }
            ui.space(6.0);
            let bw = (w - 10.0) * 0.5;
            ui.spacing = 10.0;
            ui.horizontal(|ui| {
                if ui.add(Button::new("Cancel").width(bw)).clicked() {
                    cancel = true;
                }
                if ui.add_enabled(ready, |ui| ui.add(Button::new("Add link").prominent().width(bw)).clicked()) {
                    add = true;
                }
            });
        });
        if add {
            let rect = [a.x.min(b.x), a.y.min(b.y), a.x.max(b.x), a.y.max(b.y)];
            let mut args = serde_json::json!({ "page": page + 1, "rect": rect });
            if self.web {
                args["url"] = serde_json::json!(address.unwrap_or_default());
            } else {
                args["to_page"] = serde_json::json!(target.unwrap_or(1));
            }
            backend.tool(doc, "link_add", &args.to_string());
            ctx.toast(Some(Icon::Check), "Link added");
            self.choosing = false;
            self.link = None;
            self.leave();
        } else if cancel || !open {
            self.choosing = false;
            self.link = None;
        }
    }
}

/// An address the engine can open: with a scheme, or a name with a dot.
fn web_address(text: &str) -> Option<String> {
    let t = text.trim();
    if t.is_empty() || t.contains(char::is_whitespace) {
        return None;
    }
    let lower = t.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("mailto:") {
        return Some(t.to_string());
    }
    t.contains('.').then(|| format!("https://{t}"))
}

impl Overlay for Tools {
    fn takes_touch(&self) -> bool {
        self.tool.is_some()
    }

    fn show(&mut self, ui: &mut Ui, map: &PageMap) {
        let Some(tool) = self.tool else { return };
        let accent = if self.mode == Mode::Scale { Color::rgb(0.6, 0.35, 0.85) } else { Color::rgb(0.95, 0.35, 0.3) };
        match tool {
            Tool::Measure => {
                let Some(page) = self.page else { return };
                let pts: Vec<Vec2> = self.points.iter().map(|p| map.to_screen(page, *p)).collect();
                let mut p = ui.painter();
                for w in pts.windows(2) {
                    p.line(w[0], w[1], 2.5, accent);
                }
                if self.mode == Mode::Area && pts.len() >= 3 {
                    p.line(pts[pts.len() - 1], pts[0], 2.5, accent.fade(0.5));
                }
                for q in &pts {
                    p.fill(Rect::from_center_size(*q, Vec2::splat(12.0)), Corner::Capsule, Color::WHITE);
                    p.fill(Rect::from_center_size(*q, Vec2::splat(8.0)), Corner::Capsule, accent);
                }
                drop(p);
                if let (Some(label), Some(last)) = (&self.reading, pts.last()) {
                    let l = ui.layout_text(label, &TextStyle::new(14.0).weight(Weight::Semibold));
                    let at = vec2(last.x + 12.0, (last.y - 40.0).max(map.area().min.y + 4.0));
                    let bg = Rect::from_min_size(at, l.size + vec2(24.0, 12.0));
                    ui.painter().fill(bg, Corner::Capsule, Color::black(0.72));
                    ui.painter().text(at + vec2(12.0, 6.0), &l, Color::WHITE);
                }
            }
            Tool::Link => {
                if self.choosing {
                    self.draw_link(ui, map);
                    return;
                }
                let id = Id::new("viewer add link drag");
                let r = ui.interact(id, map.area(), Sense::Drag);
                if r.pressed || r.held {
                    ui.ctx.claim_touch(id);
                }
                let at = r.pointer.or(ui.ctx.input.pointer);
                if r.pressed
                    && let Some(p) = at
                    && let Some((page, pt)) = map.hit(p)
                {
                    self.link = Some((page, pt, pt));
                }
                if let Some((page, a, _)) = self.link
                    && r.held
                    && let Some(p) = at
                {
                    let b = map.to_page(page, p);
                    self.link = Some((page, a, b));
                }
                if r.released
                    && let Some((_, a, b)) = self.link
                {
                    if (b.x - a.x).abs() >= 2.0 && (b.y - a.y).abs() >= 2.0 {
                        self.choosing = true;
                    } else {
                        self.link = None;
                    }
                }
                self.draw_link(ui, map);
            }
        }
    }

    fn tap(&mut self, map: &PageMap, at: Vec2) -> bool {
        match self.tool {
            Some(Tool::Measure) => {
                if self.calibrating {
                    return true;
                }
                let Some((page, pt)) = map.hit(at) else { return true };
                if self.page.is_some_and(|p| p != page) {
                    return true;
                }
                self.page = Some(page);
                self.points.push(pt);
                match self.mode {
                    Mode::Distance if self.points.len() >= 2 => self.commit = true,
                    Mode::Scale if self.points.len() >= 2 => self.calibrating = true,
                    _ => self.want_reading = true,
                }
                true
            }
            Some(Tool::Link) => true,
            None => false,
        }
    }
}

impl Tools {
    fn draw_link(&self, ui: &mut Ui, map: &PageMap) {
        let Some((page, a, b)) = self.link else { return };
        let r = Rect {
            min: map.to_screen(page, vec2(a.x.min(b.x), a.y.min(b.y))),
            max: map.to_screen(page, vec2(a.x.max(b.x), a.y.max(b.y))),
        };
        let blue = Color::rgb(0.27, 0.54, 1.0);
        let mut p = ui.painter();
        p.fill(r, 2.0, blue.fade(0.2));
        p.stroke(r, 2.0, 2.0, blue);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_made_openable() {
        assert_eq!(web_address("example.com").as_deref(), Some("https://example.com"));
        assert_eq!(web_address("http://a.b").as_deref(), Some("http://a.b"));
        assert_eq!(web_address("two words.com"), None);
        assert_eq!(web_address("nodots"), None);
    }
}
