//! The page pixels the canvas has: images uploaded from finished tiles, kept
//! in least-recently-used order within a memory budget, and the list of
//! tiles wanted now, which goes to the source only when it changes (so tiles
//! that scrolled away are cancelled there).
//!
//! Levels: a page is drawn from a whole-page "base" image at about the
//! fit-width size, and when zoomed in, from 512 pixel tiles rendered at a
//! power of √2 pixels per point at or above the screen's. A tile not ready
//! yet is covered by any coarser or finer one still cached, then by the
//! base, so a frame never waits and never shows blank paper once a page was
//! seen.

use std::collections::HashMap;

use rust_glass::prelude::*;

use super::source::{Image, PxRect, Scale, TileKey, TileSource};

/// Tile side in device pixels.
pub const TILE: u32 = 512;
/// The most pixels per point anything is rendered at.
pub const MAX_SCALE: f32 = 16.0;
/// The longest side of a base image, in pixels.
pub const MAX_BASE: f32 = 2048.0;

struct Entry {
    image: ImageId,
    bytes: usize,
    /// The frame it was last drawn or wanted in.
    used: u64,
}

/// The images of one document.
pub struct Tiles {
    entries: HashMap<TileKey, Entry>,
    /// Scales cached per page, so fallbacks are found without a scan.
    levels: HashMap<u32, Vec<Scale>>,
    bytes: usize,
    budget: usize,
    /// Wanted this frame, most wanted first (rebuilt every frame, kept for
    /// its allocation).
    wanted: Vec<TileKey>,
    /// The list the source has: what is still wanted and not here.
    sent: Vec<TileKey>,
    failed: Vec<TileKey>,
    inbox: Vec<(TileKey, Option<Image>)>,
    /// Pages are drawn inverted (Night Mode).
    night: bool,
}

impl Tiles {
    pub fn new(budget_bytes: usize) -> Self {
        Self {
            entries: HashMap::new(),
            levels: HashMap::new(),
            bytes: 0,
            budget: budget_bytes,
            wanted: Vec::new(),
            sent: Vec::new(),
            failed: Vec::new(),
            inbox: Vec::new(),
            night: false,
        }
    }

    /// Memory the images take, in bytes.
    pub fn bytes(&self) -> usize {
        self.bytes
    }

    /// How many images are cached.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Tiles wanted and not here yet.
    pub fn pending(&self) -> usize {
        self.sent.len()
    }

    /// Switches Night Mode: every image is dropped and drawn again.
    pub fn set_night(&mut self, ctx: &mut Context, night: bool) {
        if self.night != night {
            self.night = night;
            self.clear(ctx);
        }
    }

    /// Drops every image (an edit, Night Mode).
    pub fn clear(&mut self, ctx: &mut Context) {
        for (_, e) in self.entries.drain() {
            ctx.remove_image(e.image);
        }
        self.levels.clear();
        self.failed.clear();
        self.bytes = 0;
    }

    /// Uploads what the source finished. Returns `true` when anything came.
    pub fn receive(&mut self, ctx: &mut Context, source: &mut dyn TileSource) -> bool {
        source.take_tiles(&mut self.inbox);
        if self.inbox.is_empty() {
            return false;
        }
        let frame = ctx.frame;
        for (key, image) in self.inbox.drain(..) {
            self.sent.retain(|k| *k != key);
            let Some(mut image) = image else {
                self.failed.push(key);
                continue;
            };
            if self.entries.contains_key(&key) || image.width == 0 || image.height == 0 {
                continue;
            }
            if self.night {
                invert(&mut image.rgba);
            }
            let bytes = image.rgba.len();
            let id = ctx.add_dynamic_image(image.width, image.height, image.rgba);
            self.entries.insert(key, Entry { image: id, bytes, used: frame });
            let levels = self.levels.entry(key.page).or_default();
            if !levels.contains(&key.scale) {
                levels.push(key.scale);
            }
            self.bytes += bytes;
        }
        true
    }

    /// The image of `key`, if cached, marked as used this frame.
    pub fn get(&mut self, key: &TileKey, frame: u64) -> Option<ImageId> {
        let e = self.entries.get_mut(key)?;
        e.used = frame;
        Some(e.image)
    }

    pub fn has(&self, key: &TileKey) -> bool {
        self.entries.contains_key(key)
    }

    /// The scales cached for `page`.
    pub fn levels(&self, page: u32) -> &[Scale] {
        self.levels.get(&page).map_or(&[], |v| v.as_slice())
    }

    /// Starts this frame's list of wanted tiles.
    pub fn begin(&mut self) {
        self.wanted.clear();
    }

    /// Wants `key` (in order of importance). A cached one is kept from
    /// eviction.
    pub fn want(&mut self, key: TileKey, frame: u64) {
        if let Some(e) = self.entries.get_mut(&key) {
            e.used = frame;
            return;
        }
        if !self.failed.contains(&key) && !self.wanted.contains(&key) {
            self.wanted.push(key);
        }
    }

    /// Sends the list to the source if it changed, and evicts what is over
    /// the budget.
    pub fn finish(&mut self, ctx: &mut Context, source: &mut dyn TileSource) {
        // Every frame while anything is wanted (the backend may not take a
        // list before the document is open), and once more when nothing is,
        // which cancels what is left.
        if !self.wanted.is_empty() || !self.sent.is_empty() {
            source.request_tiles(&self.wanted);
            self.sent.clear();
            self.sent.extend_from_slice(&self.wanted);
        }
        if self.bytes > self.budget {
            self.evict(ctx);
        }
    }

    /// Drops the least recently used images until under the budget, never
    /// one used in this frame.
    fn evict(&mut self, ctx: &mut Context) {
        let frame = ctx.frame;
        let mut old: Vec<(u64, TileKey)> =
            self.entries.iter().filter(|(_, e)| e.used + 1 < frame).map(|(k, e)| (e.used, *k)).collect();
        old.sort_unstable_by_key(|(used, _)| *used);
        // A little below the budget, so this does not run every frame.
        let target = self.budget * 9 / 10;
        for (_, key) in old {
            if self.bytes <= target {
                break;
            }
            if let Some(e) = self.entries.remove(&key) {
                ctx.remove_image(e.image);
                self.bytes -= e.bytes;
                let gone = !self.entries.keys().any(|k| k.page == key.page && k.scale == key.scale);
                if gone && let Some(l) = self.levels.get_mut(&key.page) {
                    l.retain(|s| *s != key.scale);
                }
            }
        }
    }
}

/// Night Mode: each pixel becomes the inverse of its grey.
fn invert(rgba: &mut [u8]) {
    for px in rgba.chunks_exact_mut(4) {
        let grey = (px[0] as u32 + px[1] as u32 + px[2] as u32) / 3;
        let v = 255 - grey as u8;
        px[0] = v;
        px[1] = v;
        px[2] = v;
    }
}

/// The scale of the base image of a page `size` points large, shown at
/// `shown` pixels per point (zoom 1, fit width): about the screen's, half
/// when zoomed far out, never more than [`MAX_BASE`] pixels long.
pub fn base_scale(size: Vec2, shown: f32, zoom: f32) -> Scale {
    let f = if zoom < 0.6 { 0.5 } else { 1.0 };
    let longest = size.x.max(size.y).max(1.0);
    Scale::new((shown * f).min(MAX_BASE / longest).min(MAX_SCALE))
}

/// The tile level for a page shown at `px_per_pt` pixels per point: the
/// power of √2 at or above it, or `None` when the base is sharp enough.
pub fn detail_scale(px_per_pt: f32, base: Scale) -> Option<Scale> {
    if px_per_pt <= base.get() * 1.15 {
        return None;
    }
    let level = (px_per_pt.ln() / std::f32::consts::SQRT_2.ln()).ceil();
    let s = std::f32::consts::SQRT_2.powf(level).min(MAX_SCALE);
    Some(Scale::new(s))
}

/// The tiles of a page of `size` points at `scale` that cover `visible` (a
/// rectangle in the page's points), calling `f` with each tile's rectangle
/// in pixels.
pub fn cover(size: Vec2, scale: Scale, visible: Rect, mut f: impl FnMut(PxRect)) {
    let s = scale.get();
    let (w, h) = ((size.x * s).round().max(1.0) as u32, (size.y * s).round().max(1.0) as u32);
    let px = |v: f32, max: u32| ((v * s).max(0.0) as u32).min(max);
    let (x0, x1) = (px(visible.min.x, w) / TILE, px(visible.max.x, w).saturating_sub(1) / TILE);
    let (y0, y1) = (px(visible.min.y, h) / TILE, px(visible.max.y, h).saturating_sub(1) / TILE);
    for ty in y0..=y1 {
        for tx in x0..=x1 {
            let (x, y) = (tx * TILE, ty * TILE);
            if x >= w || y >= h {
                continue;
            }
            f(PxRect { x, y, width: TILE.min(w - x), height: TILE.min(h - y) });
        }
    }
}
