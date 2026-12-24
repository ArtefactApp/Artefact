//! The thumbnails of the grid: which pages to ask the backend for, the
//! textures of the ones that came back, and which to let go of.
//!
//! Only the pages on screen and a margin of rows around them are ever asked
//! for, the nearest first, and each frame's list replaces the last, so a fast
//! scroll leaves no queue of pages that are gone. A thumbnail that arrives
//! fades in over the paper that was waiting for it. After an edit a page keeps
//! showing its old picture until the new one comes, so nothing flashes white.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use rust_glass::prelude::*;

use crate::backend::{Backend, Image, Result, ThumbKey};
use crate::mock::DocId;

/// How many textures are kept, at most.
const KEEP: usize = 64;
/// How long a new picture takes to come in, in seconds.
const FADE: f64 = 0.18;
/// Rows of pages asked for above and below the screen.
pub const MARGIN_ROWS: usize = 2;

struct Tex {
    image: ImageId,
    size: (u32, u32),
    /// When the first picture of this page arrived.
    born: f64,
    /// Drawn for an older version of the document.
    stale: bool,
}

#[derive(Default)]
pub struct Thumbs {
    tex: HashMap<u32, Tex>,
    generation: u64,
    /// Pages the backend failed to draw: not asked for again.
    failed: HashSet<u32>,
    /// What was last posted, so an unchanged list is not posted again.
    posted: Vec<ThumbKey>,
    /// The size asked for, in pixels on the long side.
    max_side: u32,
    /// Pages asked for whose pictures are not here yet.
    pub waiting: usize,
}

impl Thumbs {
    /// Takes in a picture the backend finished.
    pub fn ingest(&mut self, ctx: &mut Context, key: ThumbKey, image: Result<Image>) {
        if key.generation != self.generation || key.max_side != self.max_side {
            return;
        }
        match image {
            Ok(img) if img.width > 0 && img.height > 0 => {
                let (w, h) = (img.width, img.height);
                let id = ctx.add_image(w, h, img.rgba);
                let born = self.tex.get(&key.page).map_or(ctx.time, |t| if t.stale { t.born } else { ctx.time });
                if let Some(old) = self.tex.insert(key.page, Tex { image: id, size: (w, h), born, stale: false }) {
                    ctx.remove_image(old.image);
                }
                self.failed.remove(&key.page);
            }
            _ => {
                self.failed.insert(key.page);
            }
        }
        ctx.request_repaint();
    }

    /// What was last asked for is not known to the backend any more (another
    /// kind of picture took its place): ask again.
    pub fn forget_posted(&mut self) {
        self.posted.clear();
    }

    /// Asks for the pages of `visible` and a margin around them, the
    /// nearest to the middle of the screen first.
    #[allow(clippy::too_many_arguments)]
    pub fn want(
        &mut self,
        ctx: &mut Context,
        backend: &mut dyn Backend,
        doc: DocId,
        generation: u64,
        pages: usize,
        visible: Range<usize>,
        margin: usize,
        max_side: u32,
    ) {
        if generation != self.generation || max_side != self.max_side {
            // A new version of the document: what is here is stale until
            // its page is drawn again.
            for t in self.tex.values_mut() {
                t.stale = true;
            }
            if max_side != self.max_side {
                self.clear(ctx);
            }
            self.generation = generation;
            self.max_side = max_side;
            self.failed.clear();
            self.posted.clear();
        }
        let first = visible.start.saturating_sub(margin);
        let last = (visible.end + margin).min(pages);
        let middle = (visible.start + visible.end) / 2;
        let mut wanted: Vec<u32> = (first..last)
            .filter(|p| self.tex.get(&(*p as u32)).is_none_or(|t| t.stale) && !self.failed.contains(&(*p as u32)))
            .map(|p| p as u32)
            .collect();
        // The visible ones before the margin, the nearest first.
        wanted.sort_by_key(|p| {
            let p = *p as usize;
            let outside = !visible.contains(&p);
            (outside, p.abs_diff(middle))
        });
        let keys: Vec<ThumbKey> =
            wanted.iter().map(|p| ThumbKey { page: *p, max_side: self.max_side, generation }).collect();
        self.waiting = keys.len();
        if keys != self.posted {
            backend.request_thumbnails(doc, &keys);
            self.posted = keys;
        }
        self.trim(ctx, first..last, pages);
    }

    /// Lets go of the textures farthest from `keep` while there are more
    /// than [`KEEP`].
    fn trim(&mut self, ctx: &mut Context, keep: Range<usize>, pages: usize) {
        if self.tex.len() <= KEEP {
            return;
        }
        let middle = (keep.start + keep.end) / 2;
        let mut by_distance: Vec<u32> = self.tex.keys().copied().collect();
        by_distance.sort_by_key(|p| std::cmp::Reverse((*p as usize).abs_diff(middle)));
        for p in by_distance {
            if self.tex.len() <= KEEP {
                break;
            }
            if (p as usize) < keep.start || (p as usize) >= keep.end || p as usize >= pages {
                self.drop_page(ctx, p);
            }
        }
    }

    fn drop_page(&mut self, ctx: &mut Context, page: u32) {
        if let Some(t) = self.tex.remove(&page) {
            ctx.remove_image(t.image);
        }
    }

    /// Frees every texture.
    pub fn clear(&mut self, ctx: &mut Context) {
        for (_, t) in self.tex.drain() {
            ctx.remove_image(t.image);
        }
        self.posted.clear();
    }

    /// The pictures follow their pages when pages move: `map` says where each
    /// old index went, or `None` when the page is gone. A page whose picture
    /// is not right any more (turned) goes with `None` too.
    pub fn follow(&mut self, ctx: &mut Context, map: impl Fn(u32) -> Option<u32>) {
        let old = std::mem::take(&mut self.tex);
        for (p, t) in old {
            match map(p) {
                Some(to) => {
                    self.tex.insert(to, Tex { stale: true, ..t });
                }
                None => ctx.remove_image(t.image),
            }
        }
        self.posted.clear();
    }

    /// The picture of `page`, if it is here, with how far in it has faded
    /// (0 to 1) and its size in pixels.
    pub fn picture(&self, ctx: &Context, page: u32) -> Option<(ImageId, f32, (u32, u32))> {
        let t = self.tex.get(&page)?;
        let k = ((ctx.time - t.born) / FADE).clamp(0.0, 1.0) as f32;
        Some((t.image, k * k * (3.0 - 2.0 * k), t.size))
    }

    /// Whether a picture is still coming in, so frames are asked for.
    pub fn fading(&self, ctx: &Context) -> bool {
        self.tex.values().any(|t| ctx.time - t.born < FADE)
    }

    /// How many textures are held.
    #[cfg(test)]
    pub fn count(&self) -> usize {
        self.tex.len()
    }
}
