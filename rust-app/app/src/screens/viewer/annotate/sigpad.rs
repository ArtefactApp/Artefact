//! The signature pad: draw a signature or initials with a finger, keep them
//! to place on forms. The strokes are saved as a [`Scribble`] (vector, so it
//! scales to any size), not a bitmap.

use rust_glass::prelude::*;

use super::fillsign::draw_scribble;
use super::host::EditHost;
use super::ink;
use super::model::*;
use super::screen::{self, Header};
use super::Annotator;

/// The pad being drawn on.
#[derive(Clone, Debug, Default)]
pub(super) struct Pad {
    pub initials: bool,
    pub strokes: Vec<Vec<Vec2>>,
    pub tab: usize,
    pub save: bool,
    pub open: bool,
}

/// What the strokes of the pad make: normalised to a height of 1.
pub fn scribble_of(strokes: &[Vec<Vec2>]) -> Scribble {
    let pts = strokes.iter().filter(|s| s.len() >= 2).flatten();
    let (mut lo, mut hi) = (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY));
    for p in pts {
        lo = lo.min(*p);
        hi = hi.max(*p);
    }
    if lo.x > hi.x {
        return Scribble::default();
    }
    let h = (hi.y - lo.y).max(1.0);
    let aspect = ((hi.x - lo.x) / h).clamp(0.2, 8.0);
    let strokes = strokes
        .iter()
        .filter(|s| s.len() >= 2)
        .map(|s| s.iter().map(|p| (*p - lo) / h).collect())
        .collect();
    Scribble { strokes, aspect }
}

impl Annotator {
    pub(super) fn open_pad(&mut self, initials: bool) {
        self.pad = Some(Pad { initials, save: true, open: true, ..Default::default() });
    }

    /// Opens the pad, for captures.
    pub fn open_pad_for_capture(&mut self) {
        self.open_pad(false);
    }

    pub(super) fn signature_pad(&mut self, ctx: &mut Context, host: &mut dyn EditHost) {
        let Some(mut pad) = self.pad.take() else { return };
        let id = Id::new("annotate signature pad");
        let title = if pad.initials { "Create initials" } else { "Create signature" };
        let ink_color = color_of(self.prefs.fill_color);
        let mut clear = false;
        let header = Header { title, left: "Cancel", right: "Done", right_enabled: true };
        let initials = pad.initials;
        let out = screen::frame(ctx, id, pad.open, &header, |ui| {
            ui.padded(vec2(16.0, 0.0), |ui| {
                // Draw and Image.
                ui.space(8.0);
                let before = pad.tab;
                ui.add(Segmented::new(&mut pad.tab, &["Draw", "Image"]).fit());
                if pad.tab != before && pad.tab == 1 {
                    pad.tab = 0;
                    ui.ctx.toast(Some(Icon::Info), "Photos aren't wired in yet.");
                }
                ui.space(10.0);
                let save_h = 56.0;
                let room = (ui.available_height() - save_h - 8.0).max(120.0);
                let rect = ui.allocate(vec2(ui.available_width(), room));
                // White always, so dark ink shows in the dark theme.
                {
                    let mut p = ui.painter();
                    p.fill(rect, 8.0, Color::WHITE);
                    p.stroke(rect, 8.0, 1.0, Color::black(0.12));
                    let y = rect.min.y + rect.height() * 0.7;
                    p.line(vec2(rect.min.x + 32.0, y), vec2(rect.max.x - 32.0, y), 2.0, Color::hex(0xBBBBBB));
                }
                let empty = pad.strokes.iter().all(|s| s.len() < 2);
                if empty {
                    let t = ui.layout_text(
                        if initials { "Draw your initials here" } else { "Draw your signature here" },
                        &TextStyle::new(17.0),
                    );
                    ui.painter().text(rect.center() - t.size * 0.5, &t, Color::hex(0x8A8A8A));
                }
                // The finger.
                let res = ui.interact(id.with("pad"), rect, Sense::Drag);
                if res.pressed
                    && let Some(p) = res.pointer
                {
                    pad.strokes.push(vec![p]);
                }
                if res.held
                    && !res.pressed
                    && let (Some(p), Some(s)) = (res.pointer, pad.strokes.last_mut())
                    && rect.contains(p)
                    && s.last().is_none_or(|l| (*l - p).length() >= 1.0)
                {
                    s.push(p);
                }
                {
                    let pen = ink::pen(3.0);
                    let mut p = ui.painter();
                    for s in &pad.strokes {
                        p.stroke_path(&ink::smooth(&ink::thin(s, 0.5)), &pen, ink_color);
                    }
                }
                // Clear, top right.
                let accent = ui.ctx.theme.accent;
                let t = ui.layout_text("Clear", &TextStyle::new(16.0).weight(Weight::Medium));
                let cr = Rect::from_min_size(vec2(rect.max.x - t.size.x - 28.0, rect.min.y + 4.0), vec2(t.size.x + 24.0, 40.0));
                let cres = ui.interact(id.with("clear"), cr, Sense::Click);
                ui.painter().text(vec2(cr.min.x + 12.0, cr.center().y - t.size.y * 0.5), &t, accent);
                clear = cres.clicked;
                ui.space(8.0);
                // Save to device.
                ui.horizontal_centered(|ui| {
                    let label = ui.layout_text("Save to device", &TextStyle::new(15.0));
                    let c = ui.surface.text_color();
                    let r = ui.allocate(vec2(ui.available_width() - 76.0, 44.0));
                    ui.painter().text(vec2(r.min.x + 4.0, r.center().y - label.size.y * 0.5), &label, c);
                    ui.add(Toggle::new(&mut pad.save));
                });
            });
        });
        if clear {
            pad.strokes.clear();
        }
        let Some(out) = out else {
            // Gone: nothing to keep.
            return;
        };
        if out.left {
            pad.open = false;
        }
        if out.right {
            let s = scribble_of(&pad.strokes);
            if s.is_empty() {
                let text = if initials { "Draw your initials first" } else { "Draw your signature first" };
                ctx.toast(Some(Icon::Info), text);
            } else {
                pad.open = false;
                if pad.save {
                    host.set_scribble(initials, Some(s.clone()));
                }
                let kind = if initials { FillKind::Initials } else { FillKind::Signature };
                match self.fill.place_at.take() {
                    Some((page, at, _)) => {
                        let size = self.page_size_of(page);
                        self.place_scribble(host, page, at, initials, &s, size);
                    }
                    None => {
                        self.fill.element = kind;
                        self.fill_pending_scribble = Some(s);
                        ctx.toast(
                            Some(Icon::Info),
                            if initials { "Tap where you want to place your initials" } else { "Tap where you want to place your signature" },
                        );
                    }
                }
            }
        }
        // Kept while open or leaving.
        if pad.open || ctx.try_get::<f32>(id.with("rise")).is_some_and(|t| t > 0.004) {
            self.pad = Some(pad);
        }
        let _ = draw_scribble;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scribble_is_one_high_and_keeps_its_shape() {
        let s = scribble_of(&[vec![vec2(100.0, 50.0), vec2(300.0, 150.0)], vec![vec2(120.0, 60.0)]]);
        assert_eq!(s.strokes.len(), 1, "a dot is not a stroke");
        let ys: Vec<f32> = s.strokes[0].iter().map(|p| p.y).collect();
        assert!((ys[1] - ys[0] - 1.0).abs() < 1e-5);
        assert!((s.aspect - 2.0).abs() < 1e-5);
        assert!(scribble_of(&[]).is_empty());
    }
}
