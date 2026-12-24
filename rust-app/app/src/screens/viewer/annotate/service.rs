//! Engine tools the annotation tools call by name (measuring, adding a
//! link, taking the sound out of a voice comment). The tools queue a
//! [`Job`] while they draw; [`State::flush`](super::State::flush) hands the
//! queue to the backend and brings the answers back as [`Answer`]s.

use serde_json::{Value, json};

/// What a job was for, so its answer finds its way back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Purpose {
    /// The live reading of the points so far; the number is the request's.
    Reading(u64),
    /// A measurement was added to the page.
    Measured,
    /// The scale of a page was set.
    Scaled,
    /// A link was added.
    Linked,
    /// The recording of a voice comment was written to a file.
    Sound,
}

/// One call of an engine tool.
#[derive(Clone, Debug)]
pub(super) struct Job {
    pub tool: &'static str,
    pub args: Value,
    pub purpose: Purpose,
}

/// How a job ended.
#[derive(Clone, Debug)]
pub(super) struct Answer {
    pub purpose: Purpose,
    pub result: Result<Value, String>,
}

/// `[[x, y], ...]` of page points.
pub(super) fn points_json(points: &[rust_glass::prelude::Vec2]) -> Value {
    Value::Array(points.iter().map(|p| json!([p.x, p.y])).collect())
}

/// The reading of a `measure_info` answer, as the eye reads it ("m^2" as "m²").
pub(super) fn reading_label(v: &Value) -> Option<String> {
    let label = v.get("reading")?.get("label")?.as_str()?.trim();
    (!label.is_empty()).then(|| label.replace("^2", "\u{B2}").replace("^3", "\u{B3}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reading_reads_squares() {
        let v = json!({"reading": {"label": "12.5 m^2"}});
        assert_eq!(reading_label(&v).as_deref(), Some("12.5 m\u{B2}"));
        assert_eq!(reading_label(&json!({"reading": {"label": " "}})), None);
        assert_eq!(reading_label(&json!({})), None);
    }
}
