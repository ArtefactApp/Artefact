//! The Add link tool (Kotlin `AddLink.kt`): drag a box over the text or picture
//! to make clickable, then say where it goes: a web address or a page.

use rust_glass::accessibility::Role;
use rust_glass::prelude::*;

use super::canvas::{Overlay, PageMap};
use super::toolbar;
use crate::backend::{Backend, Ticket};
use crate::mock::DocId;

/// A box this small (page points) is a slip, not a link.
const LEAST: f32 = 2.0;
const BLUE: Color = Color::hex(0x448AFF);

/// The box between two corners, whatever way it was dragged: x0, y0, x1, y1.
pub fn bounds(a: Vec2, b: Vec2) -> [f32; 4] {
    [a.x.min(b.x), a.y.min(b.y), a.x.max(b.x), a.y.max(b.y)]
}

/// A web link the app will make: http or https with a host.
pub fn web_link(text: &str) -> Option<String> {
    let t = text.trim();
    let lower = t.to_ascii_lowercase();
    let rest = lower.strip_prefix("https://").or_else(|| lower.strip_prefix("http://"))?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = authority.rsplit('@').next().unwrap_or("");
    let (host, port) = match host.rsplit_once(':') {
        Some((h, p)) => (h, Some(p)),
        None => (host, None),
    };
    let port_ok = port.is_none_or(|p| p.parse::<u16>().is_ok());
    (!host.is_empty() && !t.contains(char::is_whitespace) && port_ok).then(|| t.to_string())
}

#[derive(Default)]
pub struct LinkTool {
    pub on: bool,
    /// The box being dragged or placed: page, first corner, other corner.
    rect: Option<(usize, Vec2, Vec2)>,
    dragging: bool,
    choosing: bool,
    /// 0 a web page, 1 a page of this file.
    kind: usize,
    url: String,
    number: String,
    send: Option<serde_json::Value>,
}

impl LinkTool {
    pub fn start(&mut self) {
        *self = Self { on: true, ..Default::default() };
    }

    pub fn leave(&mut self) {
        self.on = false;
        self.rect = None;
        self.choosing = false;
    }

    /// The ticket of the link sent to the engine, to report as saved.
    pub fn flush(&mut self, backend: &mut dyn Backend, doc: DocId) -> Option<Ticket> {
        self.send.take().map(|args| backend.tool(doc, "link_add", &args.to_string()))
    }

    pub fn chrome(&mut self, ctx: &mut Context, area: Rect, pages: usize) {
        let t = toolbar::entrance(ctx, "link", self.on);
        if t <= 0.004 {
            return;
        }
        if toolbar::top(ctx, area, t, "link", "Add link") {
            self.leave();
        }
        toolbar::bottom(ctx, area, t, "link", 340.0, 48.0, |ui| {
            let ink = ui.surface.text_color();
            ui.align = Align::Center;
            ui.styled_text("Drag over the text or image to make it clickable.", TextStyle::new(13.0), ink);
        });
        self.dialog(ctx, pages);
    }

    fn dialog(&mut self, ctx: &mut Context, pages: usize) {
        let id = Id::new("viewer add link");
        if !crate::kit::showing(ctx, id, self.choosing) {
            return;
        }
        let mut open = self.choosing;
        let mut ok = false;
        let mut cancel = false;
        let address = web_link(&self.url);
        let page = self.number.parse::<usize>().ok().filter(|n| (1..=pages).contains(n));
        modal(ctx, id, &mut open, 320.0, |ui| {
            let ink = ui.surface.text_color();
            let w = ui.available_width();
            ui.styled_text("Add link", TextStyle::new(17.0).weight(Weight::Semibold), ink);
            ui.space(6.0);
            ui.add(Segmented::new(&mut self.kind, &["Web page", "Page"]).width(w));
            ui.space(8.0);
            if self.kind == 0 {
                ui.add(TextEdit::new(&mut self.url).hint("https://example.com").width(w));
            } else {
                let hint = format!("Page number (1 - {pages})");
                ui.add(TextEdit::new(&mut self.number).hint(&hint).width(w));
                self.number.retain(|c| c.is_ascii_digit());
                self.number.truncate(6);
            }
            ui.space(8.0);
            let ready = if self.kind == 0 { address.is_some() } else { page.is_some() };
            let bw = (w - 10.0) * 0.5;
            ui.spacing = 10.0;
            ui.horizontal(|ui| {
                cancel = ui.add(Button::new("Cancel").width(bw)).clicked();
                ok = ui.add_enabled(ready, |ui| ui.add(Button::new("Add link").prominent().width(bw)).clicked());
            });
        });
        if ok
            && let Some((p, a, b)) = self.rect
        {
            let rect = bounds(a, b);
            let args = match (self.kind, &address, page) {
                (0, Some(u), _) => Some(serde_json::json!({ "url": u, "page": p + 1, "rect": rect })),
                (1, _, Some(n)) => Some(serde_json::json!({ "to_page": n, "page": p + 1, "rect": rect })),
                _ => None,
            };
            if args.is_some() {
                self.send = args;
                self.leave();
            }
        } else if cancel || (self.choosing && !open) {
            self.leave();
        }
    }
}

impl Overlay for LinkTool {
    fn takes_touch(&self) -> bool {
        self.on
    }

    fn show(&mut self, ui: &mut Ui, map: &PageMap) {
        if !self.on {
            return;
        }
        let area = map.area();
        let id = Id::new("viewer link touch");
        if !self.choosing {
            let r = ui.interact(id, area, Sense::Drag);
            if let Some(n) = ui.access(id, Role::Button, area) {
                n.label("Drag a box for the link");
            }
            if ui.ctx.pinching() {
                self.rect = None;
                self.dragging = false;
            } else if r.pressed {
                if let Some((page, pt)) = r.pointer.and_then(|p| map.hit(p)) {
                    self.rect = Some((page, pt, pt));
                    self.dragging = true;
                }
            } else if self.dragging
                && let Some((page, a, b)) = self.rect
            {
                if r.held {
                    let pt = r.pointer.map_or(b, |p| map.to_page(page, p).max(Vec2::ZERO).min(map.page_size(page)));
                    self.rect = Some((page, a, pt));
                } else {
                    self.dragging = false;
                    if (b.x - a.x).abs() >= LEAST && (b.y - a.y).abs() >= LEAST {
                        ui.ctx.haptic(Feel::Tap);
                        self.choosing = true;
                    } else {
                        self.rect = None;
                    }
                }
            }
        }
        if let Some((page, a, b)) = self.rect
            && map.visible().contains(&page)
        {
            let [x0, y0, x1, y1] = bounds(a, b);
            let r = map.rect_to_screen(page, Rect { min: vec2(x0, y0), max: vec2(x1, y1) });
            ui.painter().fill(r, 0.0, BLUE.alpha(0.2));
            ui.painter().stroke(r, 0.0, 2.0, BLUE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_is_the_same_dragged_any_way() {
        assert_eq!(bounds(vec2(5.0, 1.0), vec2(2.0, 4.0)), [2.0, 1.0, 5.0, 4.0]);
    }

    #[test]
    fn only_web_addresses_with_a_host() {
        assert_eq!(web_link(" https://example.com/a?b=1 ").as_deref(), Some("https://example.com/a?b=1"));
        assert!(web_link("example.com").is_none());
        assert!(web_link("https://").is_none());
        assert!(web_link("ftp://example.com").is_none());
        assert!(web_link("http://exa mple.com").is_none());
        assert!(web_link("http://example.com:99999").is_none());
    }
}
