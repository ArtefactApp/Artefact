//! The Add link tool (Kotlin `AddLink.kt`): drag a box over text or a
//! picture, then choose where it goes (a web address or a page of the
//! document); the engine's `link_add` makes the link.
//!
//! Start it with [`State::start`](super::State::start)`(Tool::AddLink)` (or
//! [`State::start_add_link`](super::State::start_add_link)).

use rust_glass::prelude::*;
use rust_glass::widgets::dialog::modal;
use serde_json::json;

use super::host::PageMap;
use super::layers::Ev;
use super::service::{Answer, Job, Purpose};
use super::Annotator;

/// A box dragged out on a page.
#[derive(Clone, Copy, Debug)]
pub(super) struct Drag {
    pub page: usize,
    pub from: Vec2,
    pub to: Vec2,
}

impl Drag {
    /// The box, whichever way it was dragged.
    pub fn rect(&self) -> Rect {
        Rect {
            min: vec2(self.from.x.min(self.to.x), self.from.y.min(self.to.y)),
            max: vec2(self.from.x.max(self.to.x), self.from.y.max(self.to.y)),
        }
    }

    /// Big enough to be a box (2 points each way).
    fn big(&self) -> bool {
        (self.to.x - self.from.x).abs() >= 2.0 && (self.to.y - self.from.y).abs() >= 2.0
    }
}

/// The tool's state.
#[derive(Default)]
pub(super) struct LinkState {
    pub drag: Option<Drag>,
    /// The box is drawn and the dialog asks where it goes.
    pub choosing: bool,
    web: bool,
    url: String,
    page_text: String,
}

impl LinkState {
    pub fn reset(&mut self) {
        self.drag = None;
        self.choosing = false;
        self.url.clear();
        self.page_text.clear();
    }
}

impl Annotator {
    pub(super) fn link_event(&mut self, ev: Ev, map: &dyn PageMap) {
        if self.link.choosing {
            return;
        }
        match ev {
            Ev::Down(at) => {
                if let Some(page) = map.page_at(at) {
                    let p = map.to_page(page, at);
                    self.link.drag = Some(Drag { page, from: p, to: p });
                    self.link.web = true;
                }
            }
            Ev::Move(at) => {
                if let Some(d) = &mut self.link.drag {
                    d.to = map.clamp_to_page(d.page, at);
                }
            }
            Ev::Up(at, _) => {
                if let Some(d) = &mut self.link.drag {
                    d.to = map.clamp_to_page(d.page, at);
                    if d.big() {
                        self.link.choosing = true;
                    } else {
                        self.link.drag = None;
                    }
                }
            }
            Ev::Cancel => self.link.drag = None,
        }
    }

    /// The blue box being dragged.
    pub(super) fn link_live(&mut self, ui: &mut Ui, map: &dyn PageMap) {
        let Some(d) = self.link.drag else { return };
        let r = map.rect_to_screen(d.page, d.rect());
        let blue = Color::hex(0x448AFF);
        let mut p = ui.painter();
        p.fill(r, 0.0, blue.alpha(0.2));
        p.stroke(r, 0.0, 2.0, blue);
    }

    /// The dialog that asks where the link goes.
    pub(super) fn link_dialog(&mut self, ctx: &mut Context) {
        let id = Id::new("annotate add link");
        let mut open = self.link.choosing;
        let pages = self.page_sizes.len();
        let mut web = self.link.web;
        let mut url = std::mem::take(&mut self.link.url);
        let mut number = std::mem::take(&mut self.link.page_text);
        let address = web_link(&url);
        let page = page_number(&number, pages);
        let ok = if web { address.is_some() } else { page.is_some() };
        let (mut add, mut cancel) = (false, false);
        modal(ctx, id, &mut open, 340.0, |ui| {
            ui.align = Align::Center;
            let c = ui.surface.text_color();
            ui.styled_text(
                "Add link",
                TextStyle::new(17.0).weight(Weight::Semibold).align(TextAlign::Center),
                c,
            );
            ui.space(6.0);
            ui.align = Align::Start;
            if ui.add(Radio::new(web, "Web link")).clicked {
                web = true;
            }
            if ui.add(Radio::new(!web, "Page in this PDF")).clicked {
                web = false;
            }
            ui.space(6.0);
            if web {
                ui.text_edit(&mut url, "Web address (https://\u{2026})");
            } else {
                ui.text_edit(&mut number, &format!("Page number (1\u{2013}{pages})"));
            }
            ui.space(8.0);
            let bw = (ui.available_width() - 10.0) * 0.5;
            ui.spacing = 10.0;
            ui.horizontal(|ui| {
                cancel = ui.add(Button::new("Cancel").width(bw)).clicked;
                let was = ui.enabled;
                ui.enabled = ok;
                add = ui.add(Button::new("Add link").prominent().width(bw)).clicked;
                ui.enabled = was;
            });
        });
        self.link.web = web;
        self.link.url = url;
        self.link.page_text = number;
        if add && ok && let Some(d) = self.link.drag {
            let r = d.rect();
            let mut args = json!({ "page": d.page + 1, "rect": [r.min.x, r.min.y, r.max.x, r.max.y] });
            if web {
                args["url"] = json!(address);
            } else {
                args["to_page"] = json!(page);
            }
            self.jobs.push(Job { tool: "link_add", args, purpose: Purpose::Linked });
            self.link.reset();
            self.leave_after_link = true;
        } else if cancel || (!open && self.link.choosing) {
            self.link.reset();
        }
    }

    pub(super) fn link_answer(&mut self, ctx: &mut Context, a: &Answer) {
        if a.purpose != Purpose::Linked {
            return;
        }
        match &a.result {
            Ok(_) => ctx.toast(Some(Icon::Check), "Link added"),
            Err(e) => ctx.toast(Some(Icon::Warning), e.clone()),
        }
    }
}

/// A web address as typed: `https://` is put in front of a bare "example.com";
/// `http`, `https` and `mailto` pass. `None` when it is not an address.
pub(super) fn web_link(text: &str) -> Option<String> {
    let t = text.trim();
    if t.is_empty() || t.contains(char::is_whitespace) {
        return None;
    }
    let lower = t.to_ascii_lowercase();
    if lower.starts_with("mailto:") {
        return t.contains('@').then(|| t.to_string());
    }
    if lower.starts_with("http://") || lower.starts_with("https://") {
        let host = t.split("://").nth(1).unwrap_or("");
        return (host.len() > 2 && host.contains('.')).then(|| t.to_string());
    }
    if t.contains("://") {
        return None;
    }
    // "example.com/page" or "www.example.com"
    let host = t.split('/').next().unwrap_or("");
    (host.contains('.') && !host.starts_with('.') && !host.ends_with('.')).then(|| format!("https://{t}"))
}

/// The page number typed, when it names a page (1 to `pages`).
pub(super) fn page_number(text: &str, pages: usize) -> Option<usize> {
    text.trim().parse::<usize>().ok().filter(|n| (1..=pages).contains(n))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_made_whole() {
        assert_eq!(web_link("example.com").as_deref(), Some("https://example.com"));
        assert_eq!(web_link(" https://a.org/x ").as_deref(), Some("https://a.org/x"));
        assert_eq!(web_link("mailto:me@a.org").as_deref(), Some("mailto:me@a.org"));
        assert_eq!(web_link("two words.com"), None);
        assert_eq!(web_link("ftp://a.org"), None);
        assert_eq!(web_link("nodot"), None);
        assert_eq!(web_link(""), None);
    }

    #[test]
    fn a_page_must_exist() {
        assert_eq!(page_number("3", 5), Some(3));
        assert_eq!(page_number("0", 5), None);
        assert_eq!(page_number("6", 5), None);
        assert_eq!(page_number("x", 5), None);
    }

    #[test]
    fn a_box_goes_whichever_way_it_is_dragged() {
        let d = Drag { page: 0, from: vec2(10.0, 20.0), to: vec2(4.0, 2.0) };
        assert_eq!(d.rect().min, vec2(4.0, 2.0));
        assert_eq!(d.rect().max, vec2(10.0, 20.0));
        assert!(d.big());
    }
}
