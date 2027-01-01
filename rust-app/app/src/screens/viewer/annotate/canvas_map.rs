//! The viewer canvas's page map as the tools' [`PageMap`].

use std::ops::Range;

use rust_glass::prelude::*;

use super::host::PageMap;
use crate::screens::viewer::canvas;

impl PageMap for canvas::PageMap<'_> {
    fn page_count(&self) -> usize {
        canvas::PageMap::page_count(self)
    }

    fn page_size(&self, page: usize) -> Vec2 {
        canvas::PageMap::page_size(self, page)
    }

    fn page_rect(&self, page: usize) -> Option<Rect> {
        let r = canvas::PageMap::page_rect(self, page);
        (r.width() > 0.0 && r.height() > 0.0).then_some(r)
    }

    fn visible(&self) -> Range<usize> {
        canvas::PageMap::visible(self)
    }

    fn view(&self) -> Rect {
        self.area()
    }

    fn scale(&self, page: usize) -> f32 {
        canvas::PageMap::scale(self, page)
    }

    fn page_at(&self, p: Vec2) -> Option<usize> {
        self.hit(p).map(|(page, _)| page)
    }

    fn to_screen(&self, page: usize, p: Vec2) -> Vec2 {
        canvas::PageMap::to_screen(self, page, p)
    }

    fn to_page(&self, page: usize, s: Vec2) -> Vec2 {
        canvas::PageMap::to_page(self, page, s)
    }

    fn rect_to_screen(&self, page: usize, r: Rect) -> Rect {
        canvas::PageMap::rect_to_screen(self, page, r)
    }
}
