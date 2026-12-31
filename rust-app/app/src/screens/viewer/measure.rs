//! The Measure tool (Kotlin `Measure.kt`): a distance (two taps), a perimeter
//! or an area (taps, then Done), or the drawing's scale from two points a
//! known distance apart. The engine does the measuring at the page's scale
//! (`measure_*`); this collects the taps, shows the shape and its reading, and
//! adds the measurement when it is complete.

use rust_glass::accessibility::Role;
use rust_glass::path::Path;
use rust_glass::prelude::*;

use super::canvas::{Overlay, PageMap};
use super::toolbar;
use crate::backend::{Backend, Ticket};
use crate::mock::DocId;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MeasureMode {
    #[default]
    Distance,
    Perimeter,
    Area,
    Scale,
}

impl MeasureMode {
    const ALL: [MeasureMode; 4] = [MeasureMode::Distance, MeasureMode::Perimeter, MeasureMode::Area, MeasureMode::Scale];

    fn kind(self) -> &'static str {
        match self {
            MeasureMode::Perimeter => "perimeter",
            MeasureMode::Area => "area",
            _ => "distance",
        }
    }

    /// Points that make a measurement worth saving.
    pub fn enough(self, points: usize) -> bool {
        match self {
            MeasureMode::Distance | MeasureMode::Perimeter => points >= 2,
            MeasureMode::Area => points >= 3,
            MeasureMode::Scale => false,
        }
    }
}

const UNITS: [&str; 5] = ["mm", "cm", "m", "in", "ft"];
const TOMATO: Color = Color::hex(0xF2554B);
const GRAPE: Color = Color::hex(0x8F6CF5);

/// The engine's reading as the eye reads it ("m^2" as "m²").
pub fn reading_label(json: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let label = v.get("reading")?.get("label")?.as_str()?.trim();
    (!label.is_empty()).then(|| label.replace("^2", "\u{b2}").replace("^3", "\u{b3}"))
}

#[derive(Default)]
pub struct Measure {
    pub on: bool,
    mode: MeasureMode,
    /// The page of the first point; the others stay on it.
    page: Option<usize>,
    points: Vec<Vec2>,
    reading: Option<String>,
    /// The live reading asked for.
    asking: Option<Ticket>,
    changed: bool,
    calibrating: bool,
    distance: String,
    unit: usize,
    /// What to send to the engine: the tool and its arguments.
    send: Option<(&'static str, serde_json::Value)>,
}

impl Measure {
    pub fn start(&mut self) {
        self.on = true;
        self.mode = MeasureMode::Distance;
        self.unit = 2;
        self.clear();
    }

    fn clear(&mut self) {
        self.page = None;
        self.points.clear();
        self.reading = None;
        self.asking = None;
        self.changed = false;
        self.calibrating = false;
        self.distance.clear();
    }

    fn pts(&self) -> Vec<[f32; 2]> {
        self.points.iter().map(|p| [p.x, p.y]).collect()
    }

    /// Adds what has been collected as a measurement, if complete; clears it.
    pub fn finish(&mut self) {
        if self.mode.enough(self.points.len())
            && let Some(page) = self.page
        {
            let tool = match self.mode {
                MeasureMode::Perimeter => "measure_perimeter",
                MeasureMode::Area => "measure_area",
                _ => "measure_distance",
            };
            self.send = Some((tool, serde_json::json!({ "page": page + 1, "points": self.pts() })));
        }
        self.clear();
    }

    /// Back or Done: keeps what can be kept and leaves the tool.
    pub fn leave(&mut self) {
        self.finish();
        self.on = false;
    }

    /// A tap at `pt` of `page`.
    fn add(&mut self, page: usize, pt: Vec2) {
        if self.page.is_some_and(|p| p != page) || self.calibrating {
            return;
        }
        self.page = Some(page);
        self.points.push(pt);
        self.changed = true;
        match self.mode {
            MeasureMode::Distance if self.points.len() >= 2 => self.finish(),
            MeasureMode::Scale if self.points.len() >= 2 => self.calibrating = true,
            _ => {}
        }
    }

    /// Sends what is due to the engine. The ticket of a change to report as
    /// saved.
    pub fn flush(&mut self, ctx: &mut Context, backend: &mut dyn Backend, doc: DocId) -> Option<Ticket> {
        if let Some(t) = self.asking {
            match backend.take_done(t) {
                Some(Ok(json)) => {
                    self.reading = reading_label(&json);
                    self.asking = None;
                    ctx.request_repaint();
                }
                Some(Err(_)) => self.asking = None,
                None => ctx.request_repaint_after(std::time::Duration::from_millis(30)),
            }
        }
        if self.changed && self.asking.is_none() {
            self.changed = false;
            if self.points.len() >= 2
                && self.mode != MeasureMode::Scale
                && let Some(page) = self.page
            {
                let args = serde_json::json!({ "page": page + 1, "points": self.pts(), "type": self.mode.kind() });
                self.asking = Some(backend.tool(doc, "measure_info", &args.to_string()));
            } else {
                self.reading = None;
            }
        }
        self.send.take().map(|(tool, args)| backend.tool(doc, tool, &args.to_string()))
    }

    /// The tool's bars and the scale dialog. `false` once the tool is left.
    pub fn chrome(&mut self, ctx: &mut Context, area: Rect) {
        let t = toolbar::entrance(ctx, "measure", self.on);
        if t <= 0.004 {
            return;
        }
        if toolbar::top(ctx, area, t, "measure", "Measure") {
            self.leave();
        }
        let mut mode = MeasureMode::ALL.iter().position(|m| *m == self.mode).unwrap_or(0);
        let can_finish = matches!(self.mode, MeasureMode::Perimeter | MeasureMode::Area)
            && self.mode.enough(self.points.len());
        let h = if can_finish { 104.0 } else { 56.0 };
        let mut done = false;
        toolbar::bottom(ctx, area, t, "measure", 360.0, h, |ui| {
            let w = ui.available_width();
            ui.add(Segmented::new(&mut mode, &["Distance", "Perimeter", "Area", "Scale"]).width(w));
            if can_finish {
                ui.space(8.0);
                done = ui.add(Button::new("Add measurement").prominent().width(w)).clicked();
            }
        });
        if MeasureMode::ALL[mode] != self.mode {
            self.mode = MeasureMode::ALL[mode];
            self.clear();
        }
        if done {
            self.finish();
        }
        self.scale_dialog(ctx);
    }

    fn scale_dialog(&mut self, ctx: &mut Context) {
        let id = Id::new("viewer measure scale");
        if !crate::kit::showing(ctx, id, self.calibrating) {
            return;
        }
        let mut open = self.calibrating;
        let mut ok = false;
        let mut cancel = false;
        let value = self.distance.replace(',', ".").parse::<f64>().ok().filter(|v| *v > 0.0);
        modal(ctx, id, &mut open, 320.0, |ui| {
            let ink = ui.surface.text_color();
            let w = ui.available_width();
            ui.styled_text("Set the scale", TextStyle::new(17.0).weight(Weight::Semibold), ink);
            ui.styled_text(
                "How far apart are the two points in real life?",
                TextStyle::new(14.0).wrap(w),
                ui.surface.secondary_color(),
            );
            ui.space(6.0);
            ui.add(TextEdit::new(&mut self.distance).hint("Distance").width(w));
            ui.space(8.0);
            ui.add(Segmented::new(&mut self.unit, &UNITS).width(w));
            ui.space(8.0);
            let bw = (w - 10.0) * 0.5;
            ui.spacing = 10.0;
            ui.horizontal(|ui| {
                cancel = ui.add(Button::new("Cancel").width(bw)).clicked();
                ok = ui.add_enabled(value.is_some(), |ui| ui.add(Button::new("Done").prominent().width(bw)).clicked());
            });
        });
        if ok
            && let (Some(v), Some(page)) = (value, self.page)
        {
            let pts = self.pts();
            self.send = Some((
                "measure_scale",
                serde_json::json!({ "page": page + 1, "points": pts, "distance": v, "unit": UNITS[self.unit] }),
            ));
            ctx.toast(Some(Icon::Check), "Scale set for this page");
            self.clear();
        } else if cancel || (self.calibrating && !open) {
            self.clear();
        }
    }
}

impl Overlay for Measure {
    fn takes_touch(&self) -> bool {
        self.on
    }

    fn show(&mut self, ui: &mut Ui, map: &PageMap) {
        if !self.on {
            return;
        }
        let area = map.area();
        let id = Id::new("viewer measure touch");
        let r = ui.interact(id, area, Sense::Click);
        if let Some(n) = ui.access(id, Role::Button, area) {
            n.label("Tap points on the page to measure");
        }
        if r.clicked
            && !ui.ctx.pinching()
            && let Some(at) = r.pointer
            && (at - ui.ctx.input.press_origin).length() < 8.0
            && let Some((page, pt)) = map.hit(at)
        {
            ui.ctx.haptic(Feel::Tick);
            self.add(page, pt);
        }
        let Some(page) = self.page else { return };
        if !map.visible().contains(&page) {
            return;
        }
        let accent = if self.mode == MeasureMode::Scale { GRAPE } else { TOMATO };
        let pts: Vec<Vec2> = self.points.iter().map(|p| map.to_screen(page, *p)).collect();
        let area_shape = self.mode == MeasureMode::Area && pts.len() >= 3;
        if area_shape {
            let mut path = Path::new();
            path.move_to(pts[0]);
            for p in &pts[1..] {
                path.line_to(*p);
            }
            path.close();
            ui.painter().fill_path(&path, accent.alpha(0.16));
        }
        for i in 1..pts.len() {
            ui.painter().line(pts[i - 1], pts[i], 2.0, accent);
        }
        if area_shape {
            ui.painter().line(pts[pts.len() - 1], pts[0], 2.0, accent);
        }
        for p in &pts {
            ui.painter().fill(Rect::from_center_size(*p, Vec2::splat(12.0)), Corner::Capsule, Color::WHITE);
            ui.painter().fill(Rect::from_center_size(*p, Vec2::splat(8.0)), Corner::Capsule, accent);
        }
        if let (Some(label), Some(last)) = (&self.reading, pts.last()) {
            let l = ui.layout_text(label, &TextStyle::new(14.0).weight(Weight::Semibold));
            let min = vec2(last.x + 12.0, (last.y - 40.0).max(area.min.y));
            let r = Rect::from_min_size(min, l.size + vec2(24.0, 12.0));
            ui.painter().shadow(r, 14.0, 8.0, Color::black(0.18));
            ui.painter().fill(r, Corner::Capsule, Color::WHITE);
            ui.painter().text(r.min + vec2(12.0, 6.0), &l, Color::BLACK);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reading_reads_like_a_person() {
        assert_eq!(reading_label(r#"{"reading":{"label":"2 m^2"}}"#).as_deref(), Some("2 m\u{b2}"));
        assert_eq!(reading_label(r#"{"reading":{"label":""}}"#), None);
        assert_eq!(reading_label("{}"), None);
    }

    #[test]
    fn distance_finishes_at_its_second_point() {
        let mut m = Measure::default();
        m.start();
        m.add(0, vec2(1.0, 1.0));
        assert!(m.send.is_none());
        m.add(1, vec2(2.0, 2.0));
        assert_eq!(m.points.len(), 1, "another page is ignored");
        m.add(0, vec2(2.0, 2.0));
        assert_eq!(m.send.as_ref().map(|s| s.0), Some("measure_distance"));
        assert!(m.points.is_empty());
    }

    #[test]
    fn an_area_needs_three_points_and_leaving_keeps_it() {
        let mut m = Measure::default();
        m.start();
        m.mode = MeasureMode::Area;
        m.add(0, vec2(0.0, 0.0));
        m.add(0, vec2(1.0, 0.0));
        m.finish();
        assert!(m.send.is_none());
        for p in [vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(1.0, 1.0)] {
            m.add(0, p);
        }
        m.leave();
        assert_eq!(m.send.map(|s| s.0), Some("measure_area"));
        assert!(!m.on);
    }
}
