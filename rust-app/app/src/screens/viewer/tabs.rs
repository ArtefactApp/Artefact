//! PDF tabs: the documents open in the viewer, switched from a sheet
//! (Kotlin `PdfTabSheet`). The list lives in `Data::pdf_tabs`.

use rust_glass::prelude::*;
use rust_glass::widgets::press::flat_press;

use crate::mock::{Data, DocId, DocKind};

/// Adds `doc` to the open tabs and records the page it shows.
pub fn track(data: &mut Data, doc: DocId, page: usize) {
    match data.pdf_tabs.iter_mut().find(|t| t.0 == doc) {
        Some(t) => t.1 = page,
        None => data.pdf_tabs.push((doc, page)),
    }
}

/// The sheet's state.
#[derive(Default)]
pub struct Tabs {
    pub open: bool,
    /// Showing the library's PDFs to open one more tab.
    adding: bool,
}

/// What the sheet asks for.
pub enum Out {
    None,
    /// Switch to this tab (and its page).
    Switch(DocId),
    /// Close this tab.
    Close(DocId),
}

impl Tabs {
    pub fn show(&mut self) {
        self.open = true;
        self.adding = false;
    }

    pub fn ui(&mut self, ctx: &mut Context, data: &Data, current: DocId) -> Out {
        let mut out = Out::None;
        if !self.open && !ctx.popup_open(Id::new("viewer tabs")) {
            return out;
        }
        let mut open = self.open;
        let w = (ctx.screen.width() - 16.0).min(480.0);
        let h = (ctx.screen.height() * 0.6).min(540.0);
        sheet(ctx, Id::new("viewer tabs"), &mut open, w, h, |ui| {
            let ink = ui.surface.text_color();
            let sec = ui.surface.secondary_color();
            ui.styled_text(
                if self.adding { "Open a PDF" } else { "PDF tabs" },
                TextStyle::new(17.0).weight(Weight::Semibold),
                ink,
            );
            ui.space(8.0);
            let width = ui.available_width();
            let foot = 64.0;
            let area_h = (ui.max_rect.max.y - ui.next_pos().y - foot).max(80.0);
            ScrollArea::new().id("viewer tabs scroll").height(area_h).hide_bars().fade(12.0, 12.0).show(
                ui,
                |ui| {
                    ui.spacing = 2.0;
                    if self.adding {
                        let mut any = false;
                        for d in data.documents.iter().filter(|d| {
                            d.kind == DocKind::Pdf && !data.pdf_tabs.iter().any(|t| t.0 == d.id)
                        }) {
                            any = true;
                            let sub = format!("{} pages", d.pages);
                            if row(ui, width, &d.title(), &sub, false, ink, sec) {
                                out = Out::Switch(d.id);
                            }
                        }
                        if !any {
                            ui.styled_text("Every PDF in the library is already open.", TextStyle::new(14.0), sec);
                        }
                    } else {
                        let n = data.pdf_tabs.len();
                        for &(id, page) in &data.pdf_tabs {
                            let Some(d) = data.doc(id) else { continue };
                            let sub = format!("Page {} of {}", page + 1, d.pages.max(1));
                            if row(ui, width, &d.title(), &sub, id == current, ink, sec) {
                                out = Out::Switch(id);
                            }
                            let _ = n;
                        }
                    }
                },
            );
            ui.space(8.0);
            let label = if self.adding { "Back to tabs" } else { "Open tab" };
            if ui.add(Button::new(label).prominent().width(width)).clicked() {
                self.adding = !self.adding;
            }
        });
        if matches!(out, Out::Switch(_) | Out::Close(_)) {
            open = false;
        }
        self.open = open;
        out
    }
}

fn row(ui: &mut Ui, width: f32, title: &str, sub: &str, active: bool, ink: Color, sec: Color) -> bool {
    let id = ui.next_id();
    let rect = ui.allocate(vec2(width, 58.0));
    let res = ui.interact(id, rect, Sense::Click);
    let k = flat_press(ui.ctx, &res);
    let t = ui.layout_text(title, &TextStyle::new(15.0).weight(Weight::Semibold).truncate(width - 70.0));
    let s = ui.layout_text(sub, &TextStyle::new(12.0));
    let tick = ui.layout_text("OK", &TextStyle::new(12.0).weight(Weight::Semibold));
    let mut p = ui.painter();
    if active {
        p.fill(rect, 12.0, ink.alpha(0.10));
    } else if k > 0.0 {
        p.fill(rect, 12.0, ink.alpha(0.07 * k));
    }
    let y = rect.center().y - (t.size.y + s.size.y) * 0.5;
    p.text(vec2(rect.min.x + 14.0, y), &t, ink);
    p.text(vec2(rect.min.x + 14.0, y + t.size.y), &s, sec);
    if active {
        p.text(vec2(rect.max.x - 14.0 - tick.size.x, rect.center().y - tick.size.y * 0.5), &tick, ink);
    }
    res.clicked
}
