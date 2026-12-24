//! Where the canvas gets its pixels: tiles asked for by key, rendered off the
//! UI thread by the backend, taken back when done. [`TileSource`] is all the
//! canvas needs; [`DocTiles`] gives it one document of `data.backend`.

use std::sync::Arc;

pub use crate::backend::{Image, PxRect, Scale, TileKey};
use crate::backend::Backend;
use crate::mock::DocId;

/// The pixels of one document.
pub trait TileSource {
    /// The tiles wanted now, most wanted first. Replaces the last list:
    /// tiles no longer asked for are skipped (cancelled).
    fn request_tiles(&mut self, wanted: &[TileKey]);
    /// Finished tiles, each given once; `None` for a failed render.
    fn take_tiles(&mut self, out: &mut Vec<(TileKey, Option<Image>)>);
    /// Called from a worker when a tile is done, to wake the frame.
    fn set_waker(&mut self, _wake: Arc<dyn Fn() + Send + Sync>) {}
}

/// One open document of the backend, as a tile source.
pub struct DocTiles<'a> {
    pub backend: &'a mut dyn Backend,
    pub doc: DocId,
}

impl TileSource for DocTiles<'_> {
    fn request_tiles(&mut self, wanted: &[TileKey]) {
        self.backend.request_tiles(self.doc, wanted);
    }

    fn take_tiles(&mut self, out: &mut Vec<(TileKey, Option<Image>)>) {
        out.extend(self.backend.take_tiles(self.doc).into_iter().map(|(k, r)| (k, r.ok())));
    }

    fn set_waker(&mut self, wake: Arc<dyn Fn() + Send + Sync>) {
        self.backend.set_waker(wake);
    }
}
