//! "+" of the tab overview: a compact sheet of the documents and pictures
//! there are, to open one more tab. It rises at half height, as iOS's
//! medium detent, and grows to full height when pulled up (the viewer's
//! Info sheet does the same); only there does its list scroll. The one
//! tapped grows out of its picture on the row.

use rust_glass::paint::Feather;
use rust_glass::prelude::*;
use rust_glass::widgets::dialog::sheet_detents;
use rust_glass::widgets::press::TOUCH_SLOP;

use crate::mock::{Data, DocKind};
use crate::screens::photo_editor::thumb::{self, Thumb};
use crate::screens::viewer::sheets::header;
use crate::tabs::{Group, Target};

const ID: &str = "tabs picker";
const ROW: f32 = 52.0;
/// The picture on a row.
const PIC: Vec2 = Vec2 { x: 28.0, y: 36.0 };
/// The two ways to the device's own files: capsules side by side.
const WAY: f32 = 44.0;
const ROUND: f32 = 16.0;

#[derive(Default)]
pub struct Picker {
    pub open: bool,
    /// Each row's picture last frame (captures tap them).
    pub rows: Vec<(Target, Rect)>,
    /// The tile the device's picker was asked from.
    pub from: Rect,
}

/// What was picked, and where its picture was on the screen.
pub struct Picked {
    pub target: Target,
    pub from: Rect,
}

impl Picker {
    /// The sheet, every frame: it keeps its own spring going while it closes,
    /// so the next time it opens it rises again from the foot.
    pub fn ui(&mut self, ctx: &mut Context, data: &mut Data, group: Group) -> Option<Picked> {
        let mut open = self.open;
        let w = (ctx.screen.width() - 16.0).min(480.0);
        let medium = (ctx.screen.height() * 0.5).clamp(340.0, 480.0);
        let mut close = false;
        let mut picked = None;
        let mut browse: Option<(&[&str], Rect)> = None;
        let private = group == Group::Incognito;
        let title = if private { "New Incognito Tab" } else { "New Tab" };
        let mut rows = Vec::new();
        sheet_detents(ctx, Id::new(ID), &mut open, w, medium, |ui, full| {
            close = header(ui, title, None).close;
            ui.space(8.0);
            let width = ui.available_width();
            // What can be opened: the documents, newest first, then the pictures.
            let mut docs: Vec<_> = data.documents.iter().map(|d| (d.id, d.modified)).collect();
            docs.sort_by_key(|d| std::cmp::Reverse(d.1));
            let photos: Vec<_> =
                data.photos.iter().map(|p| p.id).filter(|p| !data.private_photos.contains(p)).collect();
            let mut body = |ui: &mut Ui| {
                ui.spacing = 0.0;
                // From the device itself.
                let gap = 10.0;
                let both = ui.allocate(vec2(width, WAY));
                let each = (width - gap) * 0.5;
                let files = Rect::from_min_size(both.min, vec2(each, WAY));
                let pictures = Rect::from_min_size(both.min + vec2(each + gap, 0.0), vec2(each, WAY));
                if way(ui, files, Icon::Folder, "Files", "Browse files on this device") {
                    browse = Some((crate::host::DOC_TYPES, files));
                }
                if way(ui, pictures, Icon::Photo, "Photos", "Choose a picture from this device") {
                    browse = Some((&["image/*"], pictures));
                }
                if private {
                    let sec = ui.surface.secondary_color();
                    let note = "Not added to Recents and no page remembered.";
                    let l = ui.layout_text(note, &TextStyle::new(12.5).wrap(width - 12.0).align(TextAlign::Center));
                    let r = ui.allocate(vec2(width, l.size.y + 12.0));
                    ui.painter().text(vec2(r.center().x - l.size.x * 0.5, r.min.y + 9.0), &l, sec);
                }
                if !docs.is_empty() {
                    heading(ui, width, "In Artefact");
                    card(ui, width, docs.len());
                    for (n, (id, _)) in docs.iter().enumerate() {
                        let Some(d) = data.doc(*id).cloned() else { continue };
                        let sub = format!("{} \u{b7} {}", d.kind.badge(), size(d.size_kb));
                        let last = n + 1 == docs.len();
                        let (hit, pic) = row(ui, data, width, Target::Doc(d.id), &d.title(), &sub, Some(&d), last);
                        rows.push((Target::Doc(d.id), pic));
                        if let Some(from) = hit {
                            picked = Some(Picked { target: Target::Doc(d.id), from });
                        }
                    }
                }
                if !photos.is_empty() {
                    heading(ui, width, "Pictures");
                    card(ui, width, photos.len());
                    for (n, p) in photos.iter().enumerate() {
                        let name = crate::tabs::title(data, Target::Photo(*p));
                        let last = n + 1 == photos.len();
                        let (hit, pic) = row(ui, data, width, Target::Photo(*p), &name, "Image", None, last);
                        rows.push((Target::Photo(*p), pic));
                        if let Some(from) = hit {
                            picked = Some(Picked { target: Target::Photo(*p), from });
                        }
                    }
                }
                ui.allocate(vec2(width, 10.0));
            };
            let height = (ui.max_rect.max.y - ui.next_pos().y).max(80.0);
            if full {
                ScrollArea::new().id("tabs picker scroll").height(height).hide_bars().fade(10.0, 18.0).show(ui, body);
            } else {
                // Half open, the list is still: it fades at the sheet's foot,
                // and a pull up shows the rest.
                let room = Rect::from_min_size(ui.next_pos(), vec2(width, height));
                let old = ui.mask;
                let feather = Feather { left: 0.0, top: 0.0, right: 0.0, bottom: 26.0 };
                let room = Rect { min: room.min - vec2(24.0, 12.0), max: room.max + vec2(24.0, 0.0) };
                ui.mask = ui.painter().add_mask(room, 0.0, false, feather);
                body(ui);
                ui.mask = old;
            }
        });
        self.rows = rows;
        if let Some((types, from)) = browse {
            self.from = from;
            let tag = if private { "tab-private" } else { "tab" };
            crate::host::pick_files(ctx, tag, types, false);
        }
        if close || picked.is_some() || browse.is_some() {
            open = false;
        }
        self.open = open;
        picked
    }
}

/// A tap, not the end of a pull of the sheet.
fn tapped(ui: &Ui, res: &Response) -> bool {
    res.clicked && ui.ctx.input.pointer.is_none_or(|p| (p - ui.ctx.input.press_origin).length() <= TOUCH_SLOP)
}

/// A way to the device's files: its symbol before its name, on a soft capsule.
fn way(ui: &mut Ui, r: Rect, icon: Icon, name: &str, says: &str) -> bool {
    let id = ui.make_id(("tabs picker tile", name));
    let res = ui.interact(id, r, Sense::Click);
    let k = super::super::viewer::sheets::pressed(ui.ctx, &res);
    let ink = ui.surface.text_color();
    let shown = r.scale_from_center(1.0 - 0.03 * k, 1.0 - 0.03 * k);
    ui.painter().fill(shown, Corner::Capsule, ink.alpha(0.07 + 0.05 * k));
    let l = ui.layout_text(name, &TextStyle::new(15.0).weight(Weight::Semibold));
    let w = 20.0 + 8.0 + l.size.x;
    let x = r.center().x - w * 0.5;
    ui.painter().icon(vec2(x + 10.0, r.center().y), 19.0, icon, Color::BLUE);
    ui.painter().text(vec2(x + 28.0, r.center().y - l.size.y * 0.5), &l, ink);
    if let Some(n) = ui.access(id, rust_glass::accessibility::Role::Button, r) {
        n.label(says);
    }
    tapped(ui, &res)
}

fn heading(ui: &mut Ui, width: f32, text: &str) {
    let sec = ui.surface.secondary_color();
    let l = ui.layout_text(text, &TextStyle::new(13.0).weight(Weight::Semibold));
    let r = ui.allocate(vec2(width, 32.0));
    ui.painter().text(vec2(r.min.x + 14.0, r.max.y - l.size.y - 6.0), &l, sec);
}

/// The grouped card behind `n` rows that follow.
fn card(ui: &mut Ui, width: f32, n: usize) {
    let r = Rect::from_min_size(ui.next_pos(), vec2(width, ROW * n as f32));
    let ink = ui.surface.text_color();
    ui.painter().fill(r, ROUND, ink.alpha(0.055));
}

fn size(kb: u32) -> String {
    if kb >= 1024 { format!("{:.1} MB", kb as f32 / 1024.0) } else { format!("{kb} KB") }
}

/// One row: its picture, the name and what it is. Returns the picture's
/// rectangle when tapped, and where it is.
fn row(
    ui: &mut Ui,
    data: &mut Data,
    width: f32,
    target: Target,
    title: &str,
    sub: &str,
    doc: Option<&crate::mock::Document>,
    last: bool,
) -> (Option<Rect>, Rect) {
    let id = ui.make_id(("tabs picker row", target));
    let rect = ui.allocate(vec2(width, ROW));
    let res = ui.interact(id, rect, Sense::Click);
    let k = super::super::viewer::sheets::pressed(ui.ctx, &res);
    let ink = ui.surface.text_color();
    let sec = ui.surface.secondary_color();
    if k > 0.0 {
        ui.painter().fill(rect, ROUND, ink.alpha(0.07 * k));
    }
    let pic = Rect::from_center_size(vec2(rect.min.x + 14.0 + PIC.x * 0.5, rect.center().y), PIC);
    picture(ui, data, target, doc, pic);
    let x = pic.max.x + 12.0;
    let room = (rect.max.x - x - 14.0).max(40.0);
    if !last {
        ui.painter().line(vec2(x, rect.max.y), vec2(rect.max.x, rect.max.y), 1.0, ink.alpha(0.09));
    }
    let t = ui.layout_text(title, &TextStyle::new(15.0).weight(Weight::Semibold).truncate(room));
    let s = ui.layout_text(sub, &TextStyle::new(12.0).truncate(room));
    let y = rect.center().y - (t.size.y + s.size.y) * 0.5;
    ui.painter().text(vec2(x, y), &t, ink);
    ui.painter().text(vec2(x, y + t.size.y), &s, sec);
    if let Some(n) = ui.access(id, rust_glass::accessibility::Role::Button, rect) {
        n.label(format!("Open {title} in a new tab"));
    }
    (tapped(ui, &res).then_some(pic), pic)
}

/// A small picture of the file: its first page, or the photo.
pub fn picture(ui: &mut Ui, data: &mut Data, target: Target, doc: Option<&crate::mock::Document>, at: Rect) {
    let mut p = ui.painter();
    p.shadow(at, 3.0, 4.0, Color::black(0.14));
    match target {
        Target::Doc(_) => {
            p.fill(at, 3.0, Color::WHITE);
            drop(p);
            if let Some(d) = doc
                && let Some((img, size)) = crate::screens::files::rows::picture(ui, data, d, at)
            {
                let fit = fit(size, at);
                ui.painter().image(fit, 2.0, img, rust_glass::rect(0.0, 0.0, 1.0, 1.0), Color::WHITE);
            } else if let Some(d) = doc {
                let icon = kind_icon(d.kind);
                ui.painter().icon(at.center(), 16.0, icon, Color::black(0.35));
            }
        }
        Target::Photo(id) => {
            p.fill(at, 3.0, Color::BLACK);
            drop(p);
            if let Some(photo) = data.photo(id).copied() {
                let t = Thumb::of(data, &photo);
                let ready = thumb::prepare(ui.ctx, &t);
                thumb::draw(&mut ui.painter(), at, 3.0, &t, ready);
            }
        }
    }
}

/// `size` fitted inside `r`, centred.
pub fn fit(size: Vec2, r: Rect) -> Rect {
    let k = (r.width() / size.x.max(1.0)).min(r.height() / size.y.max(1.0));
    Rect::from_center_size(r.center(), size * k)
}

/// The library's symbol for a kind of document.
pub fn kind_icon(k: DocKind) -> Icon {
    match k {
        DocKind::Sheets => Icon::Grid,
        DocKind::Slides => Icon::Play,
        _ => Icon::Document,
    }
}
