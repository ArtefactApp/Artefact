//! Spell check for the text the annotation tools take (the text box, notes):
//! red wavy lines under misspelt words after a pause in the typing, and up to
//! three suggestions on a glass capsule over the box while the caret is in
//! one. The word list and the checking are Edit PDF's
//! ([`crate::screens::viewer::edit::spell`]), like Kotlin `SpellCheck`.
//! Also the capsule of form suggestions (words typed into fields before).

use rust_glass::prelude::*;

use crate::kit::field;
use crate::screens::viewer::edit::spell;

/// How long the typing rests before the words are checked, in seconds.
const PAUSE: f64 = 0.6;

/// What is known of the misspelt words of one text.
#[derive(Default)]
pub(super) struct Speller {
    seen: String,
    changed: f64,
    checked: String,
    ranges: Vec<(usize, usize)>,
    sugg: (String, Vec<String>),
}

impl Speller {
    /// Notes `text` and, after a pause, checks it.
    pub fn track(&mut self, ctx: &mut Context, text: &str) {
        if self.seen != text {
            self.seen.clear();
            self.seen.push_str(text);
            self.changed = ctx.time;
        }
        if self.checked != text {
            if ctx.time - self.changed > PAUSE {
                self.ranges = spell::misspelt(text);
                self.checked = text.to_string();
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(120));
            }
        }
    }

    /// The misspelt words of `text`, as byte ranges (none until checked).
    pub fn ranges(&self, text: &str) -> Vec<(usize, usize)> {
        if self.checked == text { self.ranges.clone() } else { Vec::new() }
    }

    /// The misspelt word the caret is in, with what to put for it.
    fn at(&mut self, caret: usize, text: &str) -> Option<(usize, usize, Vec<String>)> {
        if self.checked != text {
            return None;
        }
        let (s, e) = self.ranges.iter().find(|(s, e)| *s <= caret && caret <= *e).copied()?;
        let word = text[s..e].to_string();
        if self.sugg.0 != word {
            self.sugg = (word.clone(), spell::suggestions(&word));
        }
        (!self.sugg.1.is_empty()).then(|| (s, e, self.sugg.1.clone()))
    }
}

/// After the field `fid` was drawn: checks `text`, and offers the suggestions
/// for the word at the caret over `boxr` (under it when there is no room). A
/// tapped suggestion replaces the word in the field.
pub(super) fn after_field(speller: &mut Speller, ctx: &mut Context, fid: Id, text: &mut String, boxr: Rect) {
    speller.track(ctx, text);
    let (a, b) = field::selection(ctx, fid);
    if a != b {
        return;
    }
    let Some((s, e, list)) = speller.at(a, text) else { return };
    let area = ctx.usable_area();
    let y = if boxr.min.y - 48.0 > area.min.y + 60.0 { boxr.min.y - 48.0 } else { boxr.max.y + 8.0 };
    if let Some(i) = chip_bar(ctx, fid.with("spell chips"), boxr.min.x, y, &list)
        && let Some(new) = list.get(i)
    {
        let full = format!("{}{}{}", &text[..s], new, &text[e..]);
        let at = s + new.len();
        field::apply(ctx, fid, text, |_, _| Some((full, (at, at))));
        ctx.haptic(Feel::Tap);
    }
}

/// Keeps the field `fid` focused when a finger lands on the capsule `bar`
/// (drawn last frame). Call before the field is drawn.
pub(super) fn keep(ctx: &mut Context, fid: Id, bar: Id) {
    if let Some(r) = ctx.try_get::<Rect>(bar.with("rect")) {
        field::keep_focus(ctx, fid, r);
    }
}

/// A capsule of glass with `list` as plain buttons, its left edge at about
/// `x` and its top at `y`, held inside the usable area. The index tapped.
pub(super) fn chip_bar(ctx: &mut Context, id: Id, x: f32, y: f32, list: &[String]) -> Option<usize> {
    let st = TextStyle::new(15.0).weight(Weight::Semibold);
    let widths: Vec<f32> =
        list.iter().map(|w| ctx.text.layout(w, &st).size.x.min(180.0) + 28.0).collect();
    let w: f32 = widths.iter().sum::<f32>() + 8.0;
    let area = ctx.usable_area();
    let h = 44.0;
    let x = x.clamp(area.min.x + 8.0, (area.max.x - 8.0 - w).max(area.min.x + 8.0));
    let y = y.clamp(area.min.y, (area.max.y - h - 4.0).max(area.min.y));
    let bar = Rect::from_min_size(vec2(x, y), vec2(w, h));
    ctx.set(id.with("rect"), bar);
    let alpha = ctx.animate_bool(id, true, Tuning::new(0.18, 1.0));
    let layer = ctx.layer(id, Order::Popup);
    let mut ui = Ui::new(ctx, layer, id, bar);
    ui.opacity = alpha;
    ui.ctx.interact(id.with("block"), bar, Rect::EVERYTHING, layer, Sense::Hover);
    let surface = ui.glass(id.with("glass"), bar, Corner::Capsule, ui.ctx.theme.regular, true);
    ui.surface = surface;
    let mut x = bar.min.x + 4.0;
    let mut chosen = None;
    for (i, word) in list.iter().enumerate() {
        let r = Rect::from_min_size(vec2(x, bar.min.y + 3.0), vec2(widths[i], h - 6.0));
        ui.in_rect(("chip", i), r, |ui| {
            if ui.add(Button::new(word).plain().width(r.width())).clicked {
                chosen = Some(i);
            }
        });
        x += widths[i];
    }
    chosen
}

/// The suggestions of earlier entries for `prefix`: those that start with it
/// (ignoring case) and are not the same, at most three.
pub(super) fn matching(all: &[String], prefix: &str) -> Vec<String> {
    let p = prefix.to_lowercase();
    if p.trim().is_empty() {
        return Vec::new();
    }
    all.iter()
        .filter(|s| {
            let l = s.to_lowercase();
            l.starts_with(&p) && l != p
        })
        .take(3)
        .cloned()
        .collect()
}

/// Puts `value` first in `all` (newest first), at most 200 of up to 200
/// characters each; blank values are not kept.
pub(super) fn remember(all: &mut Vec<String>, value: &str) {
    if value.trim().is_empty() || value.chars().count() > 200 {
        return;
    }
    all.retain(|s| s != value);
    all.insert(0, value.to_string());
    all.truncate(200);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggestions_start_with_what_was_typed() {
        let all: Vec<String> = ["Samantha Lee", "sam@example.com", "Sam", "Other", "Samuel"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(matching(&all, "sam"), vec!["Samantha Lee", "sam@example.com", "Samuel"]);
        assert_eq!(matching(&all, "SAM"), vec!["Samantha Lee", "sam@example.com", "Samuel"]);
        assert!(matching(&all, "  ").is_empty());
        assert!(matching(&all, "zzz").is_empty());
    }

    #[test]
    fn the_newest_entry_is_first_and_not_repeated() {
        let mut all = vec!["a".to_string(), "b".to_string()];
        remember(&mut all, "b");
        assert_eq!(all, vec!["b", "a"]);
        remember(&mut all, "  ");
        assert_eq!(all.len(), 2);
        remember(&mut all, &"x".repeat(201));
        assert_eq!(all.len(), 2);
        for i in 0..300 {
            remember(&mut all, &format!("w{i}"));
        }
        assert_eq!(all.len(), 200);
        assert_eq!(all[0], "w299");
    }
}
