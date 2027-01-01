//! Help with typing: a bar of chips over the keyboard (forms: words used
//! before; comments and text boxes: spellings for a misspelt word), and the
//! spell check behind it (the editor's word list, `edit/spell.rs`).

use std::sync::Arc;

use rust_glass::prelude::*;

use crate::kit::field;
use crate::screens::viewer::edit::spell;

/// The misspelt words of `text` as byte ranges, looked up again only when the
/// text changed.
pub fn misspelt(ctx: &mut Context, id: Id, text: &str) -> Arc<Vec<(usize, usize)>> {
    let key = id.with("spelling");
    if let Some((t, r)) = ctx.try_get::<(Arc<str>, Arc<Vec<(usize, usize)>>)>(key)
        && &*t == text
    {
        return r;
    }
    let r = Arc::new(spell::misspelt(text));
    ctx.set(key, (Arc::<str>::from(text), r.clone()));
    r
}

/// The word to offer spellings for: the misspelt one the caret is in or right
/// after, else the last one.
pub fn at_caret(ranges: &[(usize, usize)], caret: usize) -> Option<(usize, usize)> {
    ranges.iter().copied().find(|(a, b)| (*a..=*b).contains(&caret)).or_else(|| ranges.last().copied())
}

/// Shows the chips of `items` in a glass bar whose foot is at `bottom`, and
/// returns the one tapped. It fades in and out. `field` keeps the keyboard.
pub fn bar(ctx: &mut Context, id: Id, bottom: f32, items: &[String], field_id: Option<Id>) -> Option<usize> {
    let open = !items.is_empty();
    let t = ctx.animate_bool(id.with("show"), open, Tuning::new(0.22, 1.0));
    if open {
        ctx.set(id.with("items"), Arc::new(items.to_vec()));
    }
    if t < 0.01 {
        return None;
    }
    let items: Arc<Vec<String>> = ctx.try_get(id.with("items"))?;
    let usable = ctx.usable_area();
    let w = (usable.width() - 24.0).min(560.0);
    let rect = Rect::from_min_size(vec2(usable.center().x - w * 0.5, bottom - 44.0), vec2(w, 44.0));
    if let Some(f) = field_id {
        field::keep_focus(ctx, f, rect);
    }
    let layer = ctx.layer(id, Order::Popup);
    if open {
        ctx.interact(id.with("block"), rect, Rect::EVERYTHING, layer, Sense::Hover);
    }
    let mut g = Glass::new(rect, Corner::Capsule, ctx.theme.regular).presence(t.clamp(0.0, 1.0));
    let a = ctx.prepare_glass(id, &mut g, true);
    ctx.painter(layer, Rect::EVERYTHING).glass(&g);
    let mut ui = Ui::new(ctx, layer, id, rect);
    ui.surface = a.surface();
    ui.opacity = t.clamp(0.0, 1.0);
    let ink = ui.surface.text_color();
    let cell = (w - 16.0) / items.len() as f32;
    let mut picked = None;
    for (i, s) in items.iter().enumerate() {
        let r = Rect::from_min_size(vec2(rect.min.x + 8.0 + cell * i as f32, rect.min.y), vec2(cell, 44.0));
        let res = ui.interact(id.with(i), r, Sense::Click);
        let l = ui.layout_text(s, &TextStyle::new(16.0).truncate((cell - 16.0).max(20.0)));
        ui.painter().text(r.center() - l.size * 0.5, &l, ink.fade(if res.held { 0.55 } else { 1.0 }));
        if let Some(n) = ui.access(res.id, rust_glass::accessibility::Role::Button, r) {
            n.label(s.as_str());
        }
        if res.clicked && open {
            ui.ctx.haptic(Feel::Tap);
            picked = Some(i);
        }
    }
    picked
}

/// Offers spellings for the field `field_id` holding `text`, above `bottom`;
/// a tap replaces the word. Returns the ranges to underline.
pub fn spelling(
    ctx: &mut Context,
    field_id: Id,
    text: &mut String,
    bottom: f32,
    active: bool,
) -> Arc<Vec<(usize, usize)>> {
    let ranges = misspelt(ctx, field_id, text);
    let (_, caret) = field::selection(ctx, field_id);
    let word = at_caret(&ranges, caret).filter(|_| active);
    let mut items = Vec::new();
    if let Some((a, b)) = word {
        let w = &text[a..b];
        let key = field_id.with("spellings");
        let cached: Option<(Arc<str>, Arc<Vec<String>>)> = ctx.try_get(key);
        items = match cached {
            Some((k, v)) if &*k == w => (*v).clone(),
            _ => {
                let v = spell::suggestions(w);
                ctx.set(key, (Arc::<str>::from(w), Arc::new(v.clone())));
                v
            }
        };
    }
    if let Some(i) = bar(ctx, field_id.with("spell bar"), bottom, &items, Some(field_id))
        && let Some((a, b)) = word
    {
        let new = items[i].clone();
        field::apply(ctx, field_id, text, |t, _| {
            let mut s = t.to_string();
            s.replace_range(a..b, &new);
            let at = a + new.len();
            Some((s, (at, at)))
        });
        ctx.request_repaint();
    }
    ranges
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_word_at_the_caret_wins() {
        let r = [(0, 4), (10, 14)];
        assert_eq!(at_caret(&r, 4), Some((0, 4)));
        assert_eq!(at_caret(&r, 7), Some((10, 14)));
        assert_eq!(at_caret(&[], 0), None);
    }
}
