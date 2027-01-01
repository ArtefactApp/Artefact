//! Pieces shared by the screens, built from rust-glass primitives where the
//! library has no widget of its own. Each is a candidate to move into the
//! library later.

pub mod canvas;
pub mod chips;
pub mod clean;
pub mod doc_shell;
pub mod editor;
pub mod field;
pub mod find_bar;
pub mod float_menu;
pub mod flourish;
pub mod splash;
pub mod tick;
pub mod fonts;
pub mod glyph_button;
pub mod glyphs;
pub mod header;
pub mod leave;
pub mod line_group;
pub mod line_icons;
pub mod markup_palette;
pub mod mascot;
pub mod mascot_bodies;
pub mod menu;
pub mod pager;
pub mod qr;
pub mod rows;
pub mod text;
pub mod thumb_sidebar;
pub mod tiles;
pub mod tone;
pub mod tool_art;
pub mod tool_icons;

/// True while a sheet or dialog is open or still on its way out. Stop drawing
/// it the moment it is shut and it never animates out, and the next time it
/// is opened it is simply there.
pub fn showing(ctx: &mut rust_glass::prelude::Context, id: rust_glass::prelude::Id, open: bool) -> bool {
    let key = id.with("showing");
    if open {
        ctx.set(key, Some(ctx.time));
        return true;
    }
    let seen: Option<f64> = ctx.get(key);
    seen.is_some_and(|at| ctx.time - at < 1.0)
}
