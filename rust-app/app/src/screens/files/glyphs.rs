//! The icons of the Files screen that rust-glass's set does not have (a
//! printer, a padlock, a folder with a plus, an outlined star...), drawn from
//! vector paths on the same 24 point grid and with the same round strokes as
//! the library's own, and tinted when drawn. A candidate to move into `Icon`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use rust_glass::prelude::*;
use zeno::{Cap, Join, Mask, Stroke, Transform};

/// An icon of this module.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Glyph {
    StarOutline,
    Print,
    OpenWith,
    EditNote,
    ReadAloud,
    Export,
    Compress,
    Lock,
    RemoveCircle,
    Sort,
    FileText,
    Presentation,
    TextType,
    MindMap,
    Refresh,
    AddFolder,
    Smartphone,
    Combine,
}

/// What an icon slot shows: one of the library's icons, or one of ours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Lib(Icon),
    Own(Glyph),
}

impl From<Icon> for Mark {
    fn from(icon: Icon) -> Self {
        Mark::Lib(icon)
    }
}

impl From<Glyph> for Mark {
    fn from(glyph: Glyph) -> Self {
        Mark::Own(glyph)
    }
}

const FOLDER: &str = "M3 7 C3 5.6 3.6 5 5 5 L8.6 5 C9.4 5 9.9 5.2 10.4 5.8 L11.6 7 L19 7 C20.4 7 21 7.6 21 9 L21 17 C21 18.4 20.4 19 19 19 L5 19 C3.6 19 3 18.4 3 17 Z";

impl Glyph {
    /// The path on the 24 point grid, drawn as a line of the library's weight.
    fn path(self) -> String {
        let own = |d: &str| d.to_string();
        match self {
            Glyph::StarOutline => own(
                "M11.1 3.2 C11.5 2.4 12.5 2.4 12.9 3.2 L15.1 7.8 L20.2 8.5 C21.1 8.6 21.4 9.7 20.8 10.3 L17.1 13.8 L18 18.9 C18.2 19.8 17.3 20.4 16.5 20 L12 17.6 L7.5 20 C6.7 20.4 5.8 19.8 6 18.9 L6.9 13.8 L3.2 10.3 C2.6 9.7 2.9 8.6 3.8 8.5 L8.9 7.8 Z",
            ),
            Glyph::Print => own(
                "M7 9 L7 4 L17 4 L17 9 M7 17 L5.5 17 C4.1 17 3.5 16.4 3.5 15 L3.5 11 C3.5 9.6 4.1 9 5.5 9 L18.5 9 C19.9 9 20.5 9.6 20.5 11 L20.5 15 C20.5 16.4 19.9 17 18.5 17 L17 17 M7 14 L17 14 L17 20 L7 20 Z",
            ),
            Glyph::OpenWith => own(
                "M14 4 L20 4 L20 10 M20 4 L11 13 M18 14 L18 18 C18 19.4 17.4 20 16 20 L6 20 C4.6 20 4 19.4 4 18 L4 8 C4 6.6 4.6 6 6 6 L10 6",
            ),
            Glyph::EditNote => own(
                "M4 7 L15 7 M4 12 L10.5 12 M4 17 L8.5 17 M12.5 18.5 L13.2 15.3 L19 9.5 L21.5 12 L15.7 17.8 Z",
            ),
            Glyph::ReadAloud => own(
                "M9.5 11 A3.2 3.2 0 1 1 9.5 4.6 A3.2 3.2 0 1 1 9.5 11 Z M3.5 19.5 C3.5 16 6 14 9.5 14 C13 14 15.5 16 15.5 19.5 M18 8 C19 9.2 19 10.8 18 12 M20.3 5.8 C22.3 8.2 22.3 11.8 20.3 14.2",
            ),
            Glyph::Export => own(
                "M12 16 L12 5 M7.5 9 L12 4.5 L16.5 9 M5 15 L5 18 C5 19.4 5.6 20 7 20 L17 20 C18.4 20 19 19.4 19 18 L19 15",
            ),
            Glyph::Compress => format!("{FOLDER} M12 10 L12 11 M12 13 L12 14 M12 16 L12 17"),
            Glyph::Lock => own(
                "M6.5 11 L17.5 11 C18.9 11 19.5 11.6 19.5 13 L19.5 18.5 C19.5 19.9 18.9 20.5 17.5 20.5 L6.5 20.5 C5.1 20.5 4.5 19.9 4.5 18.5 L4.5 13 C4.5 11.6 5.1 11 6.5 11 Z M8 11 L8 8 C8 5.8 9.8 4 12 4 C14.2 4 16 5.8 16 8 L16 11 M12 15 L12 16.5",
            ),
            Glyph::RemoveCircle => own("M21 12 A9 9 0 1 1 3 12 A9 9 0 1 1 21 12 Z M8 12 L16 12"),
            Glyph::Sort => {
                own("M8 20 L8 5 M4.5 8.5 L8 5 L11.5 8.5 M16 4 L16 19 M12.5 15.5 L16 19 L19.5 15.5")
            }
            Glyph::FileText => own(
                "M7 3.5 L13.5 3.5 L19 9 L19 19 C19 20.4 18.4 21 17 21 L7 21 C5.6 21 5 20.4 5 19 L5 5.5 C5 4.1 5.6 3.5 7 3.5 Z M13.5 3.5 L13.5 9 L19 9 M8.5 13 L15.5 13 M8.5 16.5 L15.5 16.5",
            ),
            Glyph::Presentation => own(
                "M4 4.5 L20 4.5 M5.5 4.5 L5.5 14.5 C5.5 15.4 6 16 7 16 L17 16 C18 16 18.5 15.4 18.5 14.5 L18.5 4.5 M12 16 L12 20 M8.5 20 L15.5 20",
            ),
            Glyph::TextType => own(
                "M3.5 8 L3.5 5.5 L13.5 5.5 L13.5 8 M8.5 5.5 L8.5 18.5 M6.5 18.5 L10.5 18.5 M14.5 12.5 L14.5 11 L20.5 11 L20.5 12.5 M17.5 11 L17.5 18.5 M16 18.5 L19 18.5",
            ),
            Glyph::MindMap => own(
                "M14.5 12 A2.5 2.5 0 1 1 9.5 12 A2.5 2.5 0 1 1 14.5 12 Z M7 6 A2 2 0 1 1 3 6 A2 2 0 1 1 7 6 Z M7 18 A2 2 0 1 1 3 18 A2 2 0 1 1 7 18 Z M21 12 A2 2 0 1 1 17 12 A2 2 0 1 1 21 12 Z M9.9 10.6 L6.4 7.3 M9.9 13.4 L6.4 16.7 M14.5 12 L17 12",
            ),
            Glyph::Refresh => own(
                "M19.5 12 C19.5 16.1 16.1 19.5 12 19.5 C7.9 19.5 4.5 16.1 4.5 12 C4.5 7.9 7.9 4.5 12 4.5 C14.3 4.5 16.4 5.6 17.8 7.2 M18 3.5 L18 7.5 L14 7.5",
            ),
            Glyph::AddFolder => format!("{FOLDER} M12 10.5 L12 15.5 M9.5 13 L14.5 13"),
            Glyph::Smartphone => own(
                "M8.5 3 L15.5 3 C16.9 3 17.5 3.6 17.5 5 L17.5 19 C17.5 20.4 16.9 21 15.5 21 L8.5 21 C7.1 21 6.5 20.4 6.5 19 L6.5 5 C6.5 3.6 7.1 3 8.5 3 Z M11 18 L13 18",
            ),
            Glyph::Combine => own("M5 19.5 L12 12 M19 19.5 L12 12 M12 12 L12 4 M8.5 7.5 L12 4 L15.5 7.5"),
        }
    }

    /// A white mask of the glyph, `scale` pixels per grid point.
    fn rasterize(self, scale: f32) -> (Vec<u8>, u32, u32) {
        let n = (24.0 * scale).ceil() as u32;
        let mut buf = vec![0u8; (n * n) as usize];
        Mask::new(self.path().as_str())
            .size(n, n)
            .transform(Some(Transform::scale(scale, scale)))
            .style(Stroke::new(1.9).cap(Cap::Round).join(Join::Round))
            .render_into(&mut buf, None);
        let mut rgba = Vec::with_capacity(buf.len() * 4);
        for c in buf {
            rgba.extend_from_slice(&[255, 255, 255, c]);
        }
        (rgba, n, n)
    }
}

type Cache = Rc<RefCell<HashMap<Glyph, ImageId>>>;

fn image(ctx: &mut Context, glyph: Glyph) -> ImageId {
    let id = Id::new("files glyphs");
    let cache = match ctx.try_get::<Cache>(id) {
        Some(c) => c,
        None => {
            let c = Cache::default();
            ctx.set(id, c.clone());
            c
        }
    };
    if let Some(i) = cache.borrow().get(&glyph) {
        return *i;
    }
    let (rgba, w, h) = glyph.rasterize(2.5 * ctx.pixels_per_point.max(1.0));
    let image = ctx.add_image(w, h, rgba);
    cache.borrow_mut().insert(glyph, image);
    image
}

/// Draws `mark` `size` points across, centered on `center`, in `color`.
pub fn draw(ui: &mut Ui, center: Vec2, size: f32, mark: impl Into<Mark>, color: Color) {
    match mark.into() {
        Mark::Lib(icon) => ui.painter().icon(center, size, icon, color),
        Mark::Own(glyph) => {
            let img = image(ui.ctx, glyph);
            let rect = Rect::from_center_size(center, Vec2::splat(size));
            ui.painter().image(rect, 0.0, img, rust_glass::rect(0.0, 0.0, 1.0, 1.0), color);
        }
    }
}
