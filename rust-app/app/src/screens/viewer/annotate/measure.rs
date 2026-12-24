//! The Measure tool (Kotlin `Measure.kt`, #159): a distance (two taps), a
//! perimeter or an area (taps, then Finish), or the scale of a page from
//! two points a known distance apart. The engine does the measuring
//! (`measure_info` for the live reading, `measure_distance`, `measure_perimeter`
//! and `measure_area` to add it, `measure_scale` to set the scale); this
//! collects the taps, draws the shape with its reading beside the last
//! point, and asks.
//!
//! Start it with [`State::start`](super::State::start)`(Tool::Measure)` (or
//! [`State::start_measure`](super::State::start_measure)).

use rust_glass::path::{FillRule, Path};
use rust_glass::Painter;
use rust_glass::prelude::*;
use rust_glass::widgets::dialog::modal;
use serde_json::json;

use super::bar::{Face, Item};
use super::glyph::Mark;
use super::host::PageMap;
use super::layers::Ev;
use super::service::{Answer, Job, Purpose, points_json, reading_label};
use super::Annotator;

/// What the Measure tool takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MeasureMode {
    #[default]
    Distance,
    Perimeter,
    Area,
    Scale,
}

impl MeasureMode {
    pub const ALL: [MeasureMode; 4] =
        [MeasureMode::Distance, MeasureMode::Perimeter, MeasureMode::Area, MeasureMode::Scale];

    pub fn label(self) -> &'static str {
        match self {
            MeasureMode::Distance => "Distance",
            MeasureMode::Perimeter => "Perimeter",
            MeasureMode::Area => "Area",
            MeasureMode::Scale => "Scale",
        }
    }

    fn mark(self) -> Mark {
        match self {
            MeasureMode::Distance => Mark::Ruler,
            MeasureMode::Perimeter => Mark::Perimeter,
            MeasureMode::Area => Mark::AreaShape,
            MeasureMode::Scale => Mark::Calibrate,
        }
    }

    /// The engine's name for what is measured.
    fn kind(self) -> &'static str {
        match self {
            MeasureMode::Perimeter => "perimeter",
            MeasureMode::Area => "area",
            _ => "distance",
        }
    }

    /// How many points make a measurement of this kind.
    fn needed(self) -> usize {
        match self {
            MeasureMode::Area => 3,
            _ => 2,
        }
    }

    fn accent(self) -> Color {
        if self == MeasureMode::Scale { Color::hex(0x8E4EC6) } else { Color::hex(0xE5484D) }
    }
}

/// The units of a scale.
const UNITS: [&str; 5] = ["mm", "cm", "m", "in", "ft"];

/// The points being measured, on one page, and the engine's reading.
#[derive(Default)]
pub(super) struct MeasureState {
    pub mode: MeasureMode,
    pub page: Option<usize>,
    pub points: Vec<Vec2>,
    pub reading: Option<String>,
    /// Two points for a scale, waiting for their real distance.
    pub calibrating: bool,
    distance: String,
    unit: usize,
    /// The newest reading asked for; older answers are dropped.
    seq: u64,
}

impl MeasureState {
    pub fn clear(&mut self) {
        self.page = None;
        self.points.clear();
        self.reading = None;
        self.calibrating = false;
        self.distance.clear();
        self.seq += 1;
    }

    /// Whether Finish has something to add (a perimeter or area under way).
    pub fn can_finish(&self) -> bool {
        matches!(self.mode, MeasureMode::Perimeter | MeasureMode::Area) && self.points.len() >= self.mode.needed()
    }
}

/// The sub-toolbar of Measure: the four modes, then Finish.
pub(super) fn items(m: &MeasureState) -> Vec<Item<'static>> {
    let mut v: Vec<Item> = MeasureMode::ALL
        .iter()
        .map(|k| Item::Tool { face: Face::Mark(k.mark()), label: k.label(), on: m.mode == *k })
        .collect();
    v.push(Item::Divider);
    v.push(Item::Tool { face: Face::Mark(Mark::Check), label: "Finish", on: false });
    v
}

impl Annotator {
    /// The finger on the pages while Measure is on: a tap adds a point on the
    /// page of the first one.
    pub(super) fn measure_event(&mut self, ev: Ev, map: &dyn PageMap) {
        if self.measure.calibrating {
            return;
        }
        let Ev::Up(at, false) = ev else { return };
        let Some(page) = map.page_at(at) else { return };
        if self.measure.page.is_some_and(|p| p != page) {
            return;
        }
        self.measure.page = Some(page);
        self.measure.points.push(map.to_page(page, at));
        match self.measure.mode {
            MeasureMode::Distance if self.measure.points.len() >= 2 => self.finish_measure(),
            MeasureMode::Scale if self.measure.points.len() >= 2 => self.measure.calibrating = true,
            _ => self.read_measure(),
        }
    }

    /// Asks for the live reading of the points so far.
    fn read_measure(&mut self) {
        let m = &mut self.measure;
        m.seq += 1;
        let Some(page) = m.page else { return };
        if m.points.len() < 2 || m.mode == MeasureMode::Scale {
            m.reading = None;
            return;
        }
        let args = json!({ "page": page + 1, "points": points_json(&m.points), "type": m.mode.kind() });
        let purpose = Purpose::Reading(m.seq);
        self.jobs.push(Job { tool: "measure_info", args, purpose });
    }

    /// Adds what has been collected as a saved measurement, when it is
    /// complete; clears it either way.
    pub(super) fn finish_measure(&mut self) {
        let (mode, page, points) = (self.measure.mode, self.measure.page, self.measure.points.clone());
        self.measure.clear();
        let Some(page) = page else { return };
        if points.len() < mode.needed() || mode == MeasureMode::Scale {
            return;
        }
        let tool = match mode {
            MeasureMode::Perimeter => "measure_perimeter",
            MeasureMode::Area => "measure_area",
            _ => "measure_distance",
        };
        let mut args = json!({ "page": page + 1, "points": points_json(&points) });
        if let Some(a) = self.prefs.author_name() {
            args["author"] = json!(a);
        }
        self.jobs.push(Job { tool, args, purpose: Purpose::Measured });
    }

    /// The top bar's Undo while measuring takes the last point back.
    pub(super) fn measure_undo_point(&mut self) {
        self.measure.points.pop();
        if self.measure.points.is_empty() {
            self.measure.page = None;
        }
        self.measure.calibrating = false;
        self.read_measure();
        if self.measure.points.len() < 2 {
            self.measure.reading = None;
        }
    }

    /// A tap on a mode of the sub-toolbar (or Finish).
    pub(super) fn measure_bar_tap(&mut self, label: &str) {
        if label == "Finish" {
            if self.measure.can_finish() {
                self.finish_measure();
            }
            return;
        }
        if let Some(mode) = MeasureMode::ALL.iter().find(|m| m.label() == label)
            && *mode != self.measure.mode
        {
            self.measure.clear();
            self.measure.mode = *mode;
        }
    }

    /// What an engine answer means for Measure.
    pub(super) fn measure_answer(&mut self, ctx: &mut Context, a: &Answer) {
        match (a.purpose, &a.result) {
            (Purpose::Reading(n), Ok(v)) => {
                if n == self.measure.seq {
                    self.measure.reading = reading_label(v);
                }
            }
            (Purpose::Reading(_), Err(_)) => {}
            (Purpose::Measured, Ok(_)) => ctx.toast(Some(Icon::Check), "Measurement added"),
            (Purpose::Scaled, Ok(_)) => ctx.toast(Some(Icon::Check), "Scale set for this page"),
            (Purpose::Measured | Purpose::Scaled, Err(e)) => ctx.toast(Some(Icon::Warning), e.clone()),
            _ => {}
        }
    }

    /// The shape so far with its reading beside the last point.
    pub(super) fn measure_live(&mut self, ui: &mut Ui, map: &dyn PageMap) {
        let m = &self.measure;
        let Some(page) = m.page else { return };
        if m.points.is_empty() {
            return;
        }
        let accent = m.mode.accent();
        let pts: Vec<Vec2> = m.points.iter().map(|p| map.to_screen(page, *p)).collect();
        let mut p = ui.painter();
        if m.mode == MeasureMode::Area && pts.len() >= 3 {
            let mut path = Path::new();
            path.move_to(pts[0]);
            for q in &pts[1..] {
                path.line_to(*q);
            }
            path.close();
            p.fill_path_transformed(&path, Default::default(), FillRule::NonZero, accent.alpha(0.16));
        }
        for w in pts.windows(2) {
            if m.mode == MeasureMode::Scale {
                dashed(&mut p, w[0], w[1], accent);
            } else {
                p.line(w[0], w[1], 2.0, accent);
            }
        }
        if m.mode == MeasureMode::Area && pts.len() >= 3 {
            p.line(pts[pts.len() - 1], pts[0], 2.0, accent.alpha(0.5));
        }
        for q in &pts {
            p.fill(Rect::from_center_size(*q, Vec2::splat(12.0)), Corner::Capsule, Color::WHITE);
            p.fill(Rect::from_center_size(*q, Vec2::splat(8.0)), Corner::Capsule, accent);
        }
        if let (Some(label), Some(last)) = (m.reading.clone(), pts.last().copied()) {
            let t = ui.layout_text(&label, &TextStyle::new(15.0).weight(Weight::Semibold));
            let size = t.size + vec2(24.0, 12.0);
            let view = map.view();
            let at = vec2(
                (last.x + 12.0).min(view.max.x - size.x - 6.0).max(view.min.x + 6.0),
                (last.y - 40.0).max(view.min.y + 6.0),
            );
            let r = Rect::from_min_size(at, size);
            let mut p = ui.painter();
            p.fill(r.expand(1.0), Corner::Capsule, Color::black(0.12));
            p.fill(r, Corner::Capsule, Color::white(0.94));
            p.text_centered(r, &t, Color::hex(0x1B1B1F), 1.0);
        }
    }

    /// The dialog that asks how far apart the two points of a scale are.
    pub(super) fn measure_dialog(&mut self, ctx: &mut Context) {
        let id = Id::new("annotate measure scale");
        let mut open = self.measure.calibrating;
        let mut distance = std::mem::take(&mut self.measure.distance);
        let mut unit = self.measure.unit;
        let (mut done, mut cancel) = (false, false);
        let value = parse_distance(&distance);
        modal(ctx, id, &mut open, 340.0, |ui| {
            ui.align = Align::Center;
            let c = ui.surface.text_color();
            ui.styled_text(
                "Set the scale",
                TextStyle::new(17.0).weight(Weight::Semibold).align(TextAlign::Center),
                c,
            );
            let s = ui.surface.secondary_color();
            ui.styled_text(
                "How far apart are the two points in real life?",
                TextStyle::new(14.0).align(TextAlign::Center),
                s,
            );
            ui.space(6.0);
            ui.text_edit(&mut distance, "Distance");
            ui.space(8.0);
            let gap = 6.0;
            let w = (ui.available_width() - gap * (UNITS.len() as f32 - 1.0)) / UNITS.len() as f32;
            ui.spacing = gap;
            ui.horizontal(|ui| {
                for (i, u) in UNITS.iter().enumerate() {
                    if ui.add(Button::new(u).width(w).selected(i == unit)).clicked {
                        unit = i;
                    }
                }
            });
            ui.space(8.0);
            let bw = (ui.available_width() - 10.0) * 0.5;
            ui.spacing = 10.0;
            ui.horizontal(|ui| {
                cancel = ui.add(Button::new("Cancel").width(bw)).clicked;
                let was = ui.enabled;
                ui.enabled = value.is_some();
                done = ui.add(Button::new("Done").prominent().width(bw)).clicked;
                ui.enabled = was;
            });
        });
        self.measure.distance = distance;
        self.measure.unit = unit;
        if done && let (Some(v), Some(page)) = (parse_distance(&self.measure.distance), self.measure.page) {
            let pts: Vec<Vec2> = self.measure.points.iter().take(2).copied().collect();
            let args = json!({
                "page": page + 1,
                "points": points_json(&pts),
                "distance": v,
                "unit": UNITS[self.measure.unit.min(UNITS.len() - 1)],
            });
            self.measure.clear();
            self.jobs.push(Job { tool: "measure_scale", args, purpose: Purpose::Scaled });
        } else if cancel || (!open && self.measure.calibrating) {
            self.measure.clear();
        }
    }
}

/// The distance typed: a number above zero ("," counts as the point).
pub(super) fn parse_distance(text: &str) -> Option<f64> {
    let v: f64 = text.trim().replace(',', ".").parse().ok()?;
    (v.is_finite() && v > 0.0).then_some(v)
}

fn dashed(p: &mut Painter, a: Vec2, b: Vec2, color: Color) {
    let d = b - a;
    let len = d.length();
    if len < 1.0 {
        return;
    }
    let dir = d / len;
    let (dash, gap) = (10.0, 8.0);
    let mut at = 0.0;
    while at < len {
        let to = (at + dash).min(len);
        p.line(a + dir * at, a + dir * to, 2.0, color);
        at += dash + gap;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distances_read_with_a_comma() {
        assert_eq!(parse_distance("2,5"), Some(2.5));
        assert_eq!(parse_distance(" 10 "), Some(10.0));
        assert_eq!(parse_distance("0"), None);
        assert_eq!(parse_distance("-3"), None);
        assert_eq!(parse_distance("abc"), None);
    }

    #[test]
    fn finish_needs_enough_points() {
        let mut m = MeasureState { mode: MeasureMode::Area, ..Default::default() };
        m.points = vec![Vec2::ZERO, vec2(1.0, 0.0)];
        assert!(!m.can_finish());
        m.points.push(vec2(1.0, 1.0));
        assert!(m.can_finish());
        m.mode = MeasureMode::Distance;
        assert!(!m.can_finish());
    }
}
