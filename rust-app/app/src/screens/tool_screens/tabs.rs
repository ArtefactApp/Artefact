//! Tabs as the Kotlin tool pages draw them: the labels at the left, each
//! underlined across its own width over a hairline. The line fades between
//! tabs.

use rust_glass::prelude::*;

/// Draws the tabs; the tab tapped this frame.
pub fn show(ui: &mut Ui, id: &str, labels: &[&str], selected: usize) -> usize {
    let width = ui.available_width();
    let rect = ui.allocate(vec2(width, 46.0));
    let (ink, soft) = (ui.surface.text_color(), ui.surface.secondary_color());
    let hair = ui.surface.tertiary_color().fade(0.5);
    ui.painter()
        .fill(Rect::from_min_size(vec2(rect.min.x, rect.max.y - 1.0), vec2(width, 1.0)), 0.0, hair);
    let style = TextStyle::new(ui.ctx.theme.body_size + 1.0).weight(Weight::Semibold);
    let mut x = rect.min.x + 8.0;
    let mut out = selected;
    for (i, label) in labels.iter().enumerate() {
        let t = ui.layout_text(label, &style);
        let at = Rect::from_min_size(vec2(x, rect.min.y), vec2(t.size.x + 16.0, rect.height()));
        let r = ui.interact(ui.make_id((id, i)), at, Sense::Click);
        ui.ctx.focusable(r.id);
        if let Some(n) = ui.access(r.id, rust_glass::accessibility::Role::Button, at) {
            n.label(*label).selected(i == selected);
        }
        let on = ui.ctx.animate_bool(r.id.with("on"), i == selected, Tuning::SMOOTH).clamp(0.0, 1.0);
        let mut p = ui.painter();
        p.text(vec2(x + 8.0, at.center().y - t.size.y * 0.5), &t, soft.lerp(ink, on));
        p.fill(
            Rect::from_min_size(vec2(x + 8.0, rect.max.y - 2.0), vec2(t.size.x, 2.0)),
            1.0,
            ink.fade(on),
        );
        ui.focus_ring(r.id, at, 8.0);
        if r.clicked && i != selected {
            out = i;
            ui.ctx.haptic(Feel::Tick);
        }
        x = at.max.x + 14.0;
    }
    out
}
