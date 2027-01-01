//! The pages of a real file, drawn by the backend as they come into view.

use std::collections::HashMap;

use rust_glass::prelude::*;

use crate::backend::{Backend, DocId, DocInfo, ThumbKey};

/// How many pages beyond the ones in view keep their pictures.
const KEEP: u32 = 4;

#[derive(Default)]
pub struct Pages {
    held: HashMap<u32, (ImageId, f64)>,
    asked: Vec<ThumbKey>,
}

impl Pages {
    pub fn release(&mut self, ctx: &mut Context) {
        for (_, (image, _)) in self.held.drain() {
            ctx.remove_image(image);
        }
        self.asked.clear();
    }

    /// The pages one under the other, at width `w`.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        backend: &mut dyn Backend,
        doc: DocId,
        info: &DocInfo,
        w: f32,
        paper: Color,
    ) {
        for (key, image) in backend.take_thumbnails(doc) {
            if let Ok(img) = image
                && key.generation == info.generation
            {
                let id = ui.ctx.add_image(img.width, img.height, img.rgba);
                if let Some((old, _)) = self.held.insert(key.page, (id, ui.ctx.time)) {
                    ui.ctx.remove_image(old);
                }
            }
        }
        let mut wanted = Vec::new();
        let (mut first, mut last) = (u32::MAX, 0);
        for (page, p) in info.pages.iter().enumerate() {
            let page = page as u32;
            let h = w * p.height.max(1.0) / p.width.max(1.0);
            let r = ui.allocate(vec2(w, h));
            if !r.intersects(&ui.clip.expand(120.0)) {
                continue;
            }
            (first, last) = (first.min(page), last.max(page));
            ui.painter().shadow(r.translate(vec2(0.0, 2.0)), 6.0, 10.0, Color::black(0.16));
            ui.painter().fill(r, 6.0, paper);
            match self.held.get(&page) {
                Some(&(image, since)) => {
                    let a = ((ui.ctx.time - since) / 0.18).min(1.0) as f32;
                    if a < 1.0 {
                        ui.ctx.request_repaint();
                    }
                    let whole = rust_glass::rect(0.0, 0.0, 1.0, 1.0);
                    ui.painter().image(r, Corner::Radius(6.0), image, whole, Color::WHITE.fade(a));
                }
                None => {
                    let side = (w.max(h) * ui.ctx.pixels_per_point).clamp(128.0, 1536.0) as u32;
                    wanted.push(ThumbKey { page, max_side: side, generation: info.generation });
                }
            }
        }
        // Far pages let their pictures go.
        let ctx = &mut *ui.ctx;
        self.held.retain(|&page, &mut (image, _)| {
            let near = page + KEEP >= first && page <= last.saturating_add(KEEP);
            if !near {
                ctx.remove_image(image);
            }
            near
        });
        if wanted != self.asked {
            backend.request_thumbnails(doc, &wanted);
            self.asked = wanted;
        }
        if !self.asked.is_empty() {
            ui.ctx.request_repaint_after(std::time::Duration::from_millis(32));
        }
    }
}
