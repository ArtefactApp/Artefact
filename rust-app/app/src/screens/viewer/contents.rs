//! The Bookmarks & Table of Contents sheet: Contents (outline, drilling in
//! level by level, "Up a level") and Bookmarks (pages marked from More).

use std::sync::Arc;

use rust_glass::prelude::*;
use rust_glass::widgets::press::flat_press;

use crate::backend::OutlineEntry;

/// Which tab shows.
#[derive(Clone, Copy, Default, PartialEq)]
pub enum Tab {
    #[default]
    Contents,
    Bookmarks,
}

/// The sheet's state.
#[derive(Default)]
pub struct Contents {
    pub open: bool,
    tab: Tab,
    /// Entries drilled into, outermost first (indices into the outline).
    path: Vec<usize>,
    /// The bookmark being renamed, and its text.
    renaming: Option<usize>,
    name: String,
}

/// Where the sheet sends the viewer.
pub enum Out {
    None,
    Page(usize),
}

/// A change to the bookmarks.
pub enum Edit {
    None,
    Remove(usize),
    Rename(usize, String),
}

impl Contents {
    pub fn show(&mut self) {
        self.open = true;
        self.tab = Tab::Contents;
        self.path.clear();
    }

    /// The entries listed under the drilled path: (index, has children).
    fn visible(&self, outline: &[OutlineEntry]) -> Vec<(usize, bool)> {
        let (from, to, level) = match self.path.last() {
            Some(&p) => {
                let base = outline[p].level;
                let end = outline[p + 1..]
                    .iter()
                    .position(|e| e.level <= base)
                    .map_or(outline.len(), |n| p + 1 + n);
                (p + 1, end, base + 1)
            }
            None => (0, outline.len(), outline.first().map_or(0, |e| e.level)),
        };
        let mut out = Vec::new();
        for i in from..to {
            if outline[i].level == level {
                let kids = outline.get(i + 1).is_some_and(|n| n.level > level);
                out.push((i, kids));
            }
        }
        out
    }

    /// `outline` is `None` while it loads. `bookmarks` are 0-based pages;
    /// the second result is a bookmark to remove.
    pub fn ui(
        &mut self,
        ctx: &mut Context,
        outline: Option<&Arc<Vec<OutlineEntry>>>,
        bookmarks: &[(usize, String)],
    ) -> (Out, Edit) {
        let mut out = Out::None;
        let mut edit = Edit::None;
        if !self.open && !ctx.popup_open(Id::new("viewer contents")) {
            return (out, edit);
        }
        let mut open = self.open;
        let w = (ctx.screen.width() - 16.0).min(480.0);
        let h = (ctx.screen.height() * 0.62).min(560.0);
        let empty = Vec::new();
        let list = outline.map_or(&empty, |o| &**o);
        sheet(ctx, Id::new("viewer contents"), &mut open, w, h, |ui| {
            let ink = ui.surface.text_color();
            let sec = ui.surface.secondary_color();
            ui.styled_text(
                "Bookmarks & contents",
                TextStyle::new(17.0).weight(Weight::Semibold),
                ink,
            );
            ui.space(10.0);
            let mut tab = if self.tab == Tab::Contents { 0 } else { 1 };
            ui.add(Segmented::new(&mut tab, &["Contents", "Bookmarks"]).width(ui.available_width()));
            self.tab = if tab == 0 { Tab::Contents } else { Tab::Bookmarks };
            ui.space(8.0);
            let width = ui.available_width();
            let area_h = (ui.max_rect.max.y - ui.next_pos().y).max(80.0);
            let tab_now = self.tab;
            ScrollArea::new().id("viewer contents scroll").height(area_h).hide_bars().fade(14.0, 14.0).show(
                ui,
                |ui| {
                    ui.spacing = 0.0;
                    match tab_now {
                        Tab::Contents => {
                            if outline.is_none() {
                                note(ui, "Loading...", sec);
                            } else if list.is_empty() {
                                note(ui, "This document has no table of contents.", sec);
                            } else {
                                if !self.path.is_empty() && line(ui, width, "Up a level", None, false, true, ink, sec) {
                                    self.path.pop();
                                }
                                let rows = self.visible(list);
                                for (i, kids) in rows {
                                    let e = &list[i];
                                    let page = e.page.map(|p| (p + 1).to_string());
                                    if line(ui, width, &e.title, page.as_deref(), kids, false, ink, sec) {
                                        if kids {
                                            self.path.push(i);
                                        } else if let Some(p) = e.page {
                                            out = Out::Page(p as usize);
                                        }
                                    }
                                }
                            }
                        }
                        Tab::Bookmarks => {
                            if bookmarks.is_empty() {
                                note(ui, "No bookmarks yet. Use More > Add bookmark on a page.", sec);
                            }
                            for (p, name) in bookmarks {
                                let p = *p;
                                if self.renaming == Some(p) {
                                    ui.add(TextEdit::new(&mut self.name).hint("Bookmark name").width(width - 8.0));
                                    ui.space(4.0);
                                    ui.horizontal(|ui| {
                                        if ui.add(Button::new("Save").prominent()).clicked() {
                                            edit = Edit::Rename(p, self.name.trim().to_string());
                                            self.renaming = None;
                                        }
                                        ui.space(8.0);
                                        if ui.add(Button::new("Cancel")).clicked() {
                                            self.renaming = None;
                                        }
                                    });
                                    ui.space(6.0);
                                    continue;
                                }
                                let label =
                                    if name.is_empty() { format!("Page {}", p + 1) } else { format!("{name} (page {})", p + 1) };
                                let (go, ren, del) = bookmark_line(ui, width, &label, ink, sec);
                                if go {
                                    out = Out::Page(p);
                                }
                                if ren {
                                    self.renaming = Some(p);
                                    self.name = name.clone();
                                }
                                if del {
                                    edit = Edit::Remove(p);
                                }
                            }
                        }
                    }
                },
            );
        });
        self.open = open;
        (out, edit)
    }
}

fn note(ui: &mut Ui, text: &str, color: Color) {
    ui.space(16.0);
    ui.styled_text(text, TextStyle::new(14.0).wrap(ui.available_width() - 8.0), color);
}

/// One row; true when tapped.
fn line(
    ui: &mut Ui,
    width: f32,
    title: &str,
    trail: Option<&str>,
    chevron: bool,
    up: bool,
    ink: Color,
    sec: Color,
) -> bool {
    let id = ui.next_id();
    let rect = ui.allocate(vec2(width, 48.0));
    let res = ui.interact(id, rect, Sense::Click);
    let k = flat_press(ui.ctx, &res);
    let t = ui.layout_text(title, &TextStyle::new(15.0).weight(Weight::Medium).truncate(width - 90.0));
    let back = ui.layout_text("<", &TextStyle::new(15.0));
    let n = trail.map(|s| ui.layout_text(s, &TextStyle::new(13.0)));
    let chev = ui.layout_text(">", &TextStyle::new(15.0));
    let mut p = ui.painter();
    if k > 0.0 {
        p.fill(rect, 10.0, ink.alpha(0.07 * k));
    }
    let x = rect.min.x + if up { 4.0 } else { 8.0 };
    let color = if up { sec } else { ink };
    p.text(vec2(x + if up { 16.0 } else { 0.0 }, rect.center().y - t.size.y * 0.5), &t, color);
    if up {
        p.text(vec2(x, rect.center().y - back.size.y * 0.5), &back, sec);
    }
    if let Some(n) = &n {
        p.text(vec2(rect.max.x - 8.0 - n.size.x - if chevron { 16.0 } else { 0.0 }, rect.center().y - n.size.y * 0.5), &n, sec);
    }
    if chevron {
        p.text(vec2(rect.max.x - 8.0 - chev.size.x, rect.center().y - chev.size.y * 0.5), &chev, sec);
    }
    res.clicked
}

/// A bookmark row: (go, rename, delete).
fn bookmark_line(ui: &mut Ui, width: f32, label: &str, ink: Color, sec: Color) -> (bool, bool, bool) {
    let id = ui.next_id();
    let rect = ui.allocate(vec2(width, 48.0));
    let res = ui.interact(id, rect, Sense::Click);
    let k = flat_press(ui.ctx, &res);
    let del = Rect::from_center_size(vec2(rect.max.x - 36.0, rect.center().y), vec2(64.0, 44.0));
    let ren = Rect::from_center_size(vec2(rect.max.x - 108.0, rect.center().y), vec2(72.0, 44.0));
    let dr = ui.interact(id.with("delete"), del, Sense::Click);
    let rr = ui.interact(id.with("rename"), ren, Sense::Click);
    let t = ui.layout_text(label, &TextStyle::new(15.0).weight(Weight::Medium).truncate(width - 200.0));
    let d = ui.layout_text("Delete", &TextStyle::new(13.0));
    let r = ui.layout_text("Rename", &TextStyle::new(13.0));
    let mut p = ui.painter();
    if k > 0.0 {
        p.fill(rect, 10.0, ink.alpha(0.07 * k));
    }
    p.text(vec2(rect.min.x + 8.0, rect.center().y - t.size.y * 0.5), &t, ink);
    p.text(vec2(del.center().x - d.size.x * 0.5, rect.center().y - d.size.y * 0.5), &d, sec);
    p.text(vec2(ren.center().x - r.size.x * 0.5, rect.center().y - r.size.y * 0.5), &r, sec);
    (res.clicked && !dr.clicked && !rr.clicked, rr.clicked, dr.clicked)
}
